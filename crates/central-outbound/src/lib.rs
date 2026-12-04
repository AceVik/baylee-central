//! Central's outbound HTTPS. Every destination comes from outside, so every call is held
//! to one rule: HTTPS only, to public addresses only, with no proxy, no redirect and short
//! time limits.
//!
//! The address is checked and pinned in one step. A [`Resolver`]'s answer is exactly what
//! the connector dials, so there is no second lookup a name could answer differently, and
//! one private address among a name's answers refuses the whole name.
//!
//! There are two exceptions, and each is a named one. A [`Pin`] gives one exact host one
//! address on this machine or its network, set by the operator. The URL, the name sent in TLS
//! and the certificate check stay what they were, so it is the same verified HTTPS to another
//! address. No other name of an [`agent`] reaches a private address, with or without a pin.
//!
//! A [`local_agent`] is the mirror image, for the assistant's model server where an
//! administrator names one on this machine or a network it reaches privately (LM Studio,
//! llama.cpp, a host across a VPN): plain HTTP is allowed, and only such addresses are dialled,
//! never a public one and never a link-local one, however a name answers.
#![forbid(unsafe_code)]
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
pub use ureq::{Agent, Error, Timeout};
use ureq::{
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};

/// One exact host, and the one address it is reached at.
#[derive(Clone, Debug)]
pub struct Pin {
    host: String,
    address: SocketAddr,
}

impl Pin {
    /// Reach `host`, and no name like it, at `address`.
    ///
    /// # Errors
    /// Refuses an address that is not loopback or private: a public address needs no pin, and
    /// a link-local one is where a cloud host answers about itself. Refuses an empty host.
    pub fn new(host: &str, address: SocketAddr) -> Result<Self, PinRefused> {
        if host.is_empty() || !local(address.ip()) {
            return Err(PinRefused);
        }
        Ok(Self {
            host: host.to_owned(),
            address,
        })
    }
}

/// The address cannot be pinned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PinRefused;

/// Loopback, or private to this network, however it is spelled.
fn local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00,
    }
}

/// Whether a [`local_agent`] dials an address: one of this machine or a network it reaches
/// privately (loopback, private, the shared space `100.64/10` VPNs number their peers in,
/// unique local IPv6), however it is spelled. Never link-local, where a cloud host answers
/// about itself, nor unspecified, multicast or public.
#[must_use]
pub fn reachable_locally(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            local(ip) || (a == 100 && (64..=127).contains(&b))
        }
        IpAddr::V6(_) => local(ip),
    }
}

/// The limits of one kind of call.
#[derive(Clone)]
pub struct Limits {
    /// The only port allowed, or `None` for the port the URL names.
    pub port: Option<u16>,
    /// The whole call's limit.
    pub total: Duration,
    /// The connection's limit.
    pub connect: Duration,
    /// The one host reached at a set address, if any.
    pub pin: Option<Pin>,
}

/// Which addresses an agent dials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Reach {
    /// Public ones only ([`public`]).
    Public,
    /// This machine's and its private networks' only ([`reachable_locally`]).
    Local,
}

#[derive(Debug)]
struct HeldResolver<R> {
    inner: R,
    port: Option<u16>,
    pin: Option<Pin>,
    reach: Reach,
}

impl<R: Resolver> Resolver for HeldResolver<R> {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        if let Some(pin) = &self.pin
            && uri.host() == Some(pin.host.as_str())
        {
            let mut addresses = self.inner.empty();
            addresses.push(pin.address);
            return Ok(addresses);
        }
        let reachable = match self.reach {
            Reach::Public => public,
            Reach::Local => reachable_locally,
        };
        let addresses = self.inner.resolve(uri, config, timeout)?;
        if addresses.is_empty()
            || addresses
                .iter()
                .any(|a| !reachable(a.ip()) || self.port.is_some_and(|port| a.port() != port))
        {
            return Err(Error::HostNotFound);
        }
        Ok(addresses)
    }
}

/// Whether an address is reachable on the public internet: never a private, loopback,
/// link-local, multicast, reserved or documentation one, however it is spelled.
#[must_use]
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192
                    && (b == 168 || (b == 0 && (c == 0 || c == 2)) || (b == 88 && c == 99)))
                || (a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4_mapped() {
                return public(IpAddr::V4(v4));
            }
            let s = ip.segments();
            s[0] & 0xe000 == 0x2000
                && s[0] != 0x2002
                && !(s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8))
        }
    }
}

/// An agent held to the rule, within `limits`.
#[must_use]
pub fn agent(limits: Limits) -> Agent {
    held(limits, Reach::Public)
}

/// An agent for a server an administrator named on this machine or a network it reaches
/// privately, within `limits`: plain HTTP is allowed, and only [`reachable_locally`]
/// addresses are dialled, so no name reaches the public internet or a link-local address
/// through it. No proxy and no redirect, as for every agent.
#[must_use]
pub fn local_agent(limits: Limits) -> Agent {
    held(limits, Reach::Local)
}

fn held(limits: Limits, reach: Reach) -> Agent {
    let config = Agent::config_builder()
        .https_only(reach == Reach::Public)
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(limits.total))
        .timeout_connect(Some(limits.connect))
        .max_response_header_size(8192)
        .http_status_as_error(false)
        .build();
    Agent::with_parts(
        config,
        DefaultConnector::default(),
        HeldResolver {
            inner: DefaultResolver::default(),
            port: limits.port,
            pin: limits.pin,
            reach,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use ureq::unversioned::transport::NextTimeout;

    /// A name server that answers what a hostile name would.
    #[derive(Debug)]
    struct Answers(Vec<SocketAddr>);

    impl Resolver for Answers {
        fn resolve(
            &self,
            _: &Uri,
            _: &Config,
            _: NextTimeout,
        ) -> Result<ResolvedSocketAddrs, Error> {
            let mut addresses = self.empty();
            for address in &self.0 {
                addresses.push(*address);
            }
            Ok(addresses)
        }
    }

    fn answered(
        url: &str,
        answers: &[&str],
        port: Option<u16>,
        pin: Option<Pin>,
    ) -> Result<Vec<SocketAddr>, Error> {
        answered_within(Reach::Public, url, answers, port, pin)
    }

    fn answered_within(
        reach: Reach,
        url: &str,
        answers: &[&str],
        port: Option<u16>,
        pin: Option<Pin>,
    ) -> Result<Vec<SocketAddr>, Error> {
        let resolver = HeldResolver {
            inner: Answers(answers.iter().map(|a| a.parse().unwrap()).collect()),
            port,
            pin,
            reach,
        };
        let uri: Uri = url.parse().unwrap();
        let config = Agent::config_builder().build();
        resolver
            .resolve(&uri, &config, NextTimeout::default())
            .map(|addresses| addresses.iter().copied().collect())
    }

    fn resolve(answers: &[&str], port: Option<u16>) -> Result<usize, Error> {
        answered("https://gateway.example/x", answers, port, None).map(|found| found.len())
    }

    fn pin() -> Pin {
        Pin::new("gateway.example", "127.0.0.1:443".parse().unwrap()).unwrap()
    }

    #[test]
    fn refuses_private_mapped_link_local_and_documentation_addresses() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
            "fe80::1",
            "fc00::1",
            "fd00::1",
            "ff02::1",
            "2001:db8::1",
            "2002:7f00:1::",
            "64:ff9b::7f00:1",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn a_name_with_one_private_answer_is_refused_whole() {
        assert_eq!(resolve(&["8.8.8.8:443"], None).unwrap(), 1);
        assert!(resolve(&["10.0.0.1:443"], None).is_err());
        // The rebinding shape: a public answer beside the private one it hopes to reach.
        assert!(resolve(&["8.8.8.8:443", "127.0.0.1:443"], None).is_err());
        assert!(resolve(&["[::ffff:192.168.0.1]:443", "8.8.8.8:443"], None).is_err());
    }

    #[test]
    fn no_answer_is_a_refusal() {
        assert!(resolve(&[], None).is_err());
    }

    #[test]
    fn a_fixed_port_refuses_any_other() {
        assert_eq!(resolve(&["8.8.8.8:443"], Some(443)).unwrap(), 1);
        assert!(resolve(&["8.8.8.8:8443"], Some(443)).is_err());
        assert_eq!(resolve(&["8.8.8.8:8443"], None).unwrap(), 1);
    }

    #[test]
    fn the_pinned_host_goes_to_its_address_and_asks_no_name_server() {
        // Whatever a name server would say about it, the operator's address is what is dialled.
        let found = answered(
            "https://gateway.example/auth/central/invalidate",
            &["8.8.8.8:443", "10.9.9.9:443"],
            None,
            Some(pin()),
        )
        .unwrap();
        assert_eq!(found, vec!["127.0.0.1:443".parse().unwrap()]);
    }

    #[test]
    fn a_pin_opens_no_other_name() {
        for url in [
            "https://evil.example/x",
            "https://gateway.example.evil.example/x",
            "https://evil-gateway.example/x",
            "https://sub.gateway.example/x",
            "https://gateway.exampl/x",
        ] {
            // Each still answers to the rule, so a private answer still refuses the name.
            assert!(
                answered(url, &["127.0.0.1:443"], None, Some(pin())).is_err(),
                "{url}"
            );
            assert!(
                answered(url, &["10.0.0.1:443"], None, Some(pin())).is_err(),
                "{url}"
            );
        }
    }

    #[test]
    fn only_loopback_and_private_addresses_can_be_pinned() {
        for address in [
            "127.0.0.1:443",
            "127.8.8.8:443",
            "10.0.0.5:443",
            "172.16.0.5:443",
            "192.168.1.5:8443",
            "[::1]:443",
            "[fd00::5]:443",
            "[::ffff:127.0.0.1]:443",
        ] {
            assert!(
                Pin::new("gateway.example", address.parse().unwrap()).is_ok(),
                "{address}"
            );
        }
        for address in [
            "8.8.8.8:443",
            "169.254.169.254:80",
            "0.0.0.0:443",
            "224.0.0.1:443",
            "100.64.0.1:443",
            "[::]:443",
            "[fe80::1]:443",
            "[ff02::1]:443",
            "[2606:4700:4700::1111]:443",
            "[::ffff:169.254.169.254]:80",
            "[::ffff:8.8.8.8]:443",
        ] {
            assert_eq!(
                Pin::new("gateway.example", address.parse().unwrap()).err(),
                Some(PinRefused),
                "{address}"
            );
        }
        assert!(Pin::new("", "127.0.0.1:443".parse().unwrap()).is_err());
    }

    #[test]
    fn an_agent_refuses_plain_http_and_a_literal_private_address_without_connecting() {
        let agent = agent(Limits {
            port: None,
            total: Duration::from_secs(2),
            connect: Duration::from_secs(1),
            pin: None,
        });
        for url in ["http://8.8.8.8/x", "https://127.0.0.1/x", "https://[::1]/x"] {
            assert!(agent.post(url).send("x").is_err(), "{url}");
        }
    }

    #[test]
    fn every_refused_range_ends_exactly_at_its_border() {
        // First and last address of each range, with the neighbours outside it.
        for (before, first, last, after) in [
            ("", "0.0.0.0", "0.255.255.255", "1.0.0.0"),
            ("9.255.255.255", "10.0.0.0", "10.255.255.255", "11.0.0.0"),
            (
                "100.63.255.255",
                "100.64.0.0",
                "100.127.255.255",
                "100.128.0.0",
            ),
            (
                "126.255.255.255",
                "127.0.0.0",
                "127.255.255.255",
                "128.0.0.0",
            ),
            (
                "169.253.255.255",
                "169.254.0.0",
                "169.254.255.255",
                "169.255.0.0",
            ),
            (
                "172.15.255.255",
                "172.16.0.0",
                "172.31.255.255",
                "172.32.0.0",
            ),
            ("191.255.255.255", "192.0.0.0", "192.0.0.255", "192.0.1.0"),
            ("192.0.1.255", "192.0.2.0", "192.0.2.255", "192.0.3.0"),
            (
                "192.88.98.255",
                "192.88.99.0",
                "192.88.99.255",
                "192.88.100.0",
            ),
            (
                "192.167.255.255",
                "192.168.0.0",
                "192.168.255.255",
                "192.169.0.0",
            ),
            (
                "198.17.255.255",
                "198.18.0.0",
                "198.19.255.255",
                "198.20.0.0",
            ),
            (
                "198.51.99.255",
                "198.51.100.0",
                "198.51.100.255",
                "198.51.101.0",
            ),
            (
                "203.0.112.255",
                "203.0.113.0",
                "203.0.113.255",
                "203.0.114.0",
            ),
            ("223.255.255.255", "224.0.0.0", "255.255.255.255", ""),
            (
                "",
                "::",
                "1fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
                "2000::",
            ),
            ("2000:ffff::", "2001::", "2001:1ff:ffff::", "2001:200::"),
            (
                "2001:db7:ffff::",
                "2001:db8::",
                "2001:db8:ffff::",
                "2001:db9::",
            ),
            ("2001:ffff::", "2002::", "2002:ffff::", "2003::"),
            ("3ffe:ffff::", "4000::", "ffff::", ""),
        ] {
            for ip in [first, last] {
                assert!(!public(ip.parse().unwrap()), "{ip} is reachable");
                // The same address written as a mapped one is refused with it.
                if let Ok(v4) = ip.parse::<std::net::Ipv4Addr>() {
                    assert!(!public(v4.to_ipv6_mapped().into()), "mapped {ip}");
                    assert!(!public(v4.to_ipv6_compatible().into()), "compatible {ip}");
                }
            }
            for ip in [before, after].into_iter().filter(|ip| !ip.is_empty()) {
                assert!(public(ip.parse().unwrap()), "{ip} is refused");
            }
        }
    }

    #[test]
    fn a_private_answer_refuses_the_name_at_any_place_among_public_ones() {
        let public = "8.8.8.8:443";
        for private in ["127.0.0.1:443", "[::1]:443", "169.254.169.254:443"] {
            for place in 0..4 {
                let mut answers = [public; 4];
                answers[place] = private;
                assert!(resolve(&answers, None).is_err(), "{private} at {place}");
            }
        }
        assert_eq!(resolve(&[public; 4], None).unwrap(), 4);
        // One answer on another port is as foreign as one on another network.
        assert!(resolve(&[public, "8.8.4.4:22"], Some(443)).is_err());
    }

    #[test]
    fn a_pin_is_bound_to_the_host_of_the_url_as_it_is_written() {
        for url in [
            "https://gateway.example@evil.example/x",
            "https://evil.example/gateway.example",
            "https://evil.example/?gateway.example",
            "https://GATEWAY.example/x",
            "https://gateway.example./x",
        ] {
            assert!(
                answered(url, &["10.0.0.1:443"], None, Some(pin())).is_err(),
                "{url}"
            );
            let found = answered(url, &["8.8.8.8:443"], None, Some(pin())).unwrap();
            assert_eq!(found, vec!["8.8.8.8:443".parse().unwrap()], "{url}");
        }
        // Credentials in front of the pinned host change nothing about it.
        let found = answered("https://user@gateway.example/x", &[], None, Some(pin())).unwrap();
        assert_eq!(found, vec!["127.0.0.1:443".parse().unwrap()]);
    }

    #[test]
    fn an_agent_never_connects_to_this_machine_however_it_is_spelled() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        for pin in [None, Some(pin())] {
            let agent = agent(Limits {
                port: None,
                total: Duration::from_secs(5),
                connect: Duration::from_secs(5),
                pin,
            });
            for (scheme, host) in [
                ("https", "127.0.0.1"),
                ("https", "127.1"),
                ("https", "2130706433"),
                ("https", "0x7f000001"),
                ("https", "localhost"),
                ("https", "[::ffff:127.0.0.1]"),
                ("https", "[::ffff:7f00:1]"),
                ("https", "user@127.0.0.1"),
                ("http", "127.0.0.1"),
            ] {
                let url = format!("{scheme}://{host}:{port}/x");
                assert!(agent.post(&url).send("x").is_err(), "{url}");
                assert_eq!(
                    listener.accept().unwrap_err().kind(),
                    std::io::ErrorKind::WouldBlock,
                    "{url} reached this machine"
                );
            }
        }
    }

    #[test]
    fn the_pinned_host_is_dialled_over_https_alone() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let agent = agent(Limits {
            port: None,
            total: Duration::from_millis(300),
            connect: Duration::from_millis(300),
            pin: Some(Pin::new("gateway.example", address).unwrap()),
        });
        assert!(agent.post("http://gateway.example/x").send("x").is_err());
        assert!(listener.accept().is_err(), "plain HTTP was dialled");
        // The same host over HTTPS is dialled, so the refusal above is the scheme's.
        assert!(agent.post("https://gateway.example/x").send("x").is_err());
        let (_, from) = listener.accept().expect("HTTPS reaches the pinned address");
        assert!(from.ip().is_loopback());
    }

    #[test]
    fn a_local_agent_dials_this_machine_and_private_networks_alone() {
        for ip in [
            "127.0.0.1",
            "127.255.255.254",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.178.20",
            "100.64.0.0",
            "100.127.255.255",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.0.1",
            "fc00::1",
            "fd7a:115c:a1e0::1",
        ] {
            assert!(reachable_locally(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "8.8.8.8",
            "100.63.255.255",
            "100.128.0.0",
            "172.15.255.255",
            "172.32.0.0",
            "169.254.169.254",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "fe80::1",
            "ff02::1",
            "::ffff:169.254.169.254",
            "::ffff:8.8.8.8",
            "2606:4700:4700::1111",
        ] {
            assert!(!reachable_locally(ip.parse().unwrap()), "{ip}");
        }
        let local = |answers: &[&str]| {
            answered_within(
                Reach::Local,
                "http://localhost:1234/v1",
                answers,
                None,
                None,
            )
        };
        assert_eq!(local(&["127.0.0.1:1234", "[::1]:1234"]).unwrap().len(), 2);
        // A public or a link-local answer refuses the whole name, wherever it stands.
        assert!(local(&["127.0.0.1:1234", "8.8.8.8:1234"]).is_err());
        assert!(local(&["169.254.169.254:80"]).is_err());
        assert!(local(&[]).is_err());
        // And a public agent still refuses what a local one dials.
        assert!(answered("https://llm.example/v1", &["192.168.0.2:443"], None, None).is_err());
    }

    #[test]
    fn a_local_agent_speaks_plain_http_to_this_machine_and_never_dials_out() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut seen = [0_u8; 1024];
            let read = stream.read(&mut seen).unwrap();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok")
                .unwrap();
            String::from_utf8_lossy(&seen[..read]).into_owned()
        });
        let agent = local_agent(Limits {
            port: None,
            total: Duration::from_secs(5),
            connect: Duration::from_secs(5),
            pin: None,
        });
        let mut response = agent
            .post(&format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .send("x")
            .unwrap();
        assert_eq!(response.status().as_u16(), 200);
        assert_eq!(response.body_mut().read_to_string().unwrap(), "ok");
        assert!(
            server
                .join()
                .unwrap()
                .starts_with("POST /v1/chat/completions ")
        );
        // Refused before any connection: public and link-local literals.
        for url in [
            "http://8.8.8.8:1234/v1",
            "https://8.8.8.8/v1",
            "http://169.254.169.254/latest",
            "http://[fe80::1]:1234/v1",
            "http://0.0.0.0:1234/v1",
        ] {
            assert!(
                matches!(agent.post(url).send("x"), Err(Error::HostNotFound)),
                "{url}"
            );
        }
    }
}
