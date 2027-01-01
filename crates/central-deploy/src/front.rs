//! What stands before the website, and whether it passes on what `/authorize`
//! rests on (`docs/accounts/pairing.md`): the browser's word of where a
//! visit came from, and the website's answer to it.

use crate::fail::{Fail, Result};
use crate::http::{Web, loopback};
use crate::server::bare;
use crate::settings::Settings;
use central_api::Deployment;
use std::net::SocketAddr;

/// `front`: asks the website over its public address, as a browser does.
///
/// # Errors
/// When it does not answer, or a word is not passed on.
pub fn ask() -> Result<()> {
    let deployment = Settings::load()?.deployment;
    asked(deployment.site(), deployment)
}

/// The same as a part of `check`, where it counts: once Central here lets people
/// sign in at a gateway from the browser. What is to be told, whenever it was not
/// asked or did not answer: neither holds up an installation.
///
/// # Errors
/// When a word is not passed on.
pub fn check(settings: &Settings) -> Result<Option<String>> {
    let here = format!("http://{}", settings.web_listen);
    look(
        settings.browser_listen,
        &here,
        settings.deployment.site(),
        settings.deployment,
    )
}

fn asked(site: &str, deployment: Deployment) -> Result<()> {
    Web::new(site).hands_on(site, bare(deployment.site()))
}

fn look(
    central: SocketAddr,
    here: &str,
    site: &str,
    deployment: Deployment,
) -> Result<Option<String>> {
    if let Err(why) = served(central, deployment) {
        return Ok(Some(format!("the front is not asked: {why}")));
    }
    // The website that runs may be older than this word: the release that brings
    // it has to get in.
    if let Err(why) = asked(here, deployment) {
        return Ok(Some(format!("the front is not asked: {why}")));
    }
    match asked(site, deployment) {
        Ok(()) => Ok(None),
        Err(why) if why.passing => Ok(Some(format!("the front was not reached: {why}"))),
        Err(why) => Err(why),
    }
}

/// Whether people sign in at a gateway from the browser (`web_play`), asked as the
/// website asks Central: over loopback, at the listener that serves the website.
/// Central's configuration would say so too, but holds its secrets, and this program
/// never reads it.
///
/// # Errors
/// When they do not, or Central does not say.
fn served(central: SocketAddr, deployment: Deployment) -> Result<()> {
    let (origin, host) = (deployment.site(), bare(deployment.site()));
    let head = format!(
        "POST /api/v1 HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\
         X-Baylee-Central: 1\r\nX-Forwarded-For: 127.0.0.1\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n",
        SERVED.len()
    );
    match loopback(central, &head, SERVED)?.0 {
        200 => Ok(()),
        401 => Err(Fail::new(
            "nobody signs in at a gateway from the browser here",
        )),
        status => Err(Fail::new(format!("Central answers {status}"))),
    }
}

const SERVED: &str = r#"{"operation":"web_play_served"}"#;

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::wire::Request;
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const LIVE: Deployment = Deployment::Live;

    /// A server of this test's own: what it answers to a request's head, and how
    /// often it was asked.
    struct Here(SocketAddr, Arc<AtomicUsize>);

    impl Here {
        fn says(answer: impl Fn(&str) -> String + Send + 'static) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let here = Self(listener.local_addr().unwrap(), Arc::default());
            let times = Arc::clone(&here.1);
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let mut asked = Vec::new();
                    let mut byte = [0];
                    while !asked.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
                        asked.push(byte[0]);
                    }
                    let asked = String::from_utf8(asked).unwrap().to_lowercase();
                    let long = asked
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "));
                    let mut body = vec![0; long.map_or(0, |long| long.parse().unwrap())];
                    stream.read_exact(&mut body).unwrap();
                    times.fetch_add(1, Ordering::SeqCst);
                    stream.write_all(answer(&asked).as_bytes()).unwrap();
                }
            });
            here
        }

        /// Central, with an answer of this status.
        fn central(status: u16) -> Self {
            Self::says(move |asked| {
                assert!(asked.starts_with("post /api/v1 http/1.1\r\nhost: baylee.app\r\n"));
                assert!(asked.contains("\r\norigin: https://baylee.app\r\n"));
                format!("HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            })
        }

        /// The website, which `passes` the word on or does not.
        fn website(status: u16, passes: bool) -> Self {
            Self::says(move |asked| {
                assert!(asked.contains("\r\nhost: baylee.app\r\n"), "{asked}");
                let word = asked
                    .lines()
                    .find_map(|line| line.strip_prefix("sec-fetch-site: "));
                let word = word.filter(|_| passes).map_or_else(String::new, |word| {
                    format!("Server-Timing: came;desc=\"{word}\"\r\n")
                });
                format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n{word}\r\n"
                )
            })
        }

        fn site(&self) -> String {
            format!("http://{}", self.0)
        }

        fn times(&self) -> usize {
            self.1.load(Ordering::SeqCst)
        }
    }

    #[test]
    fn central_s_question_is_one_it_knows() {
        let request: Request = serde_json::from_str(SERVED).unwrap();
        assert!(matches!(request, Request::WebPlayServed {}));
    }

    #[test]
    fn the_front_is_asked_where_browsers_sign_in_at_gateways() {
        let (central, here) = (Here::central(200), Here::website(200, true));
        let front = Here::website(200, true);
        assert_eq!(look(central.0, &here.site(), &front.site(), LIVE), Ok(None));
        assert_eq!((here.times(), front.times()), (2, 2));

        let front = Here::website(200, false);
        let why = look(central.0, &here.site(), &front.site(), LIVE).unwrap_err();
        assert!(why.to_string().contains("must pass both on"), "{why}");
    }

    #[test]
    fn it_is_not_asked_where_nothing_rests_on_it() {
        let front = Here::website(200, false);
        let here = Here::website(200, true);
        // they do not sign in there; Central does not say, or stands still
        let still = SocketAddr::from(([127, 0, 0, 1], 1));
        for (central, why) in [
            (Here::central(401).0, "nobody signs in"),
            (Here::central(503).0, "Central answers 503"),
            (still, "connecting"),
        ] {
            let told = look(central, &here.site(), &front.site(), LIVE)
                .unwrap()
                .unwrap();
            let wanted = format!("the front is not asked: {why}");
            assert!(told.starts_with(&wanted), "{told}");
        }
        assert_eq!(here.times(), 0);
        // the website here is older than the word
        let older = Here::website(200, false);
        let told = look(Here::central(200).0, &older.site(), &front.site(), LIVE).unwrap();
        assert!(told.unwrap().starts_with("the front is not asked: "));
        assert_eq!(front.times(), 0);
    }

    #[test]
    fn a_front_that_does_not_answer_holds_nothing_up() {
        let (central, here) = (Here::central(200), Here::website(200, true));
        let front = Here::website(502, true);
        let told = look(central.0, &here.site(), &front.site(), LIVE).unwrap();
        assert!(told.unwrap().starts_with("the front was not reached: "));
        // by hand it is a failure all the same
        assert!(asked(&front.site(), LIVE).is_err());
    }

    /// Staging's Central and website are asked by staging's names, which are the only
    /// ones they answer to.
    #[test]
    fn staging_s_front_is_asked_by_staging_s_names() {
        let answer = |asked: &str| {
            assert!(
                asked.contains("\r\nhost: staging.home.baylee.app\r\n"),
                "{asked}"
            );
            let word = asked
                .lines()
                .find_map(|line| line.strip_prefix("sec-fetch-site: "));
            let word = word.map_or_else(String::new, |word| {
                format!("Server-Timing: came;desc=\"{word}\"\r\n")
            });
            format!("HTTP/1.1 200 X\r\nContent-Length: 0\r\nConnection: close\r\n{word}\r\n")
        };
        let central = Here::says(move |asked| {
            assert!(asked.contains("\r\norigin: https://staging.home.baylee.app\r\n"));
            answer(asked)
        });
        let (here, front) = (Here::says(answer), Here::says(answer));
        let staging = Deployment::Staging;
        assert_eq!(
            look(central.0, &here.site(), &front.site(), staging),
            Ok(None)
        );
        assert_eq!((here.times(), front.times()), (2, 2));
    }
}
