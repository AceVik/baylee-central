//! The gateways Baylee's own page may reach, for its content policy
//! (`docs/operations.md` §"Baylee's own page"). Reads only.
use super::production::{Database, parse, read_settings};
use central_api::{OFFICIAL_ORIGIN, gateway::validate_origin};
use central_postgres::{connect_server, page_gateways};
use serde::Deserialize;
use std::process::ExitCode;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The migration's document, as the daily sweep reads it.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Settings {
    database: Database,
}

/// One line on standard output: each gateway's `https` and `wss` origin, apart
/// by a space, to stand in a `connect-src`. How many there are is said on
/// standard error.
pub(super) async fn run() -> ExitCode {
    let Ok(origins) = read().await else {
        eprintln!("central: the page's gateways were not read; keep the list there is");
        return ExitCode::FAILURE;
    };
    let gateways = listed(&origins);
    println!("{}", sources(&gateways));
    eprintln!("central: {} gateways the page may reach", gateways.len());
    ExitCode::SUCCESS
}

async fn read() -> Result<Vec<String>, ()> {
    let bytes = read_settings()?;
    let mut settings: Settings = parse(&bytes)?;
    drop(bytes);
    let database = settings.database.server()?;
    drop(settings);
    let db = connect_server(database).await.map_err(|_| ())?;
    let read = page_gateways(&db).await.map_err(|_| ());
    let closed = db.close().await.map_err(|_| ());
    let origins = read?;
    closed?;
    Ok(origins)
}

/// The official gateway, which needs no approval, and then the approved ones.
/// The line ends up in a header, where `*`, `;` and `,` mean something and which a
/// host may hold by the rules of addresses, so each is held to a narrower rule
/// here ([`plain`]) than in the registry. One that is not plain is left out: the
/// page then cannot reach that gateway, and the installed client still can.
fn listed(origins: &[String]) -> Vec<&str> {
    let approved = origins
        .iter()
        .map(String::as_str)
        .filter(|origin| *origin != OFFICIAL_ORIGIN && plain(origin));
    std::iter::once(OFFICIAL_ORIGIN).chain(approved).collect()
}

/// A canonical `https` origin of a host's own letters, digits, dots and hyphens
/// (or a bracketed IPv6 address) and perhaps a port.
fn plain(origin: &str) -> bool {
    validate_origin(origin, false).is_ok()
        && origin.strip_prefix("https://").is_some_and(|authority| {
            authority
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-:[]".contains(&b))
        })
}

fn sources(gateways: &[&str]) -> String {
    let each = gateways.iter().map(|origin| {
        let host = origin.strip_prefix("https://").unwrap_or(origin);
        format!("https://{host} wss://{host}")
    });
    each.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_official_gateway_and_each_approved_one_twice() {
        let origins = |all: &[&str]| all.iter().map(|&o| o.to_owned()).collect::<Vec<_>>();
        assert_eq!(
            sources(&listed(&[])),
            "https://gateway.baylee.app wss://gateway.baylee.app"
        );
        let rows = origins(&[
            "https://a.example:8443",
            "https://gateway.baylee.app",
            "https://b.example",
        ]);
        assert_eq!(
            sources(&listed(&rows)),
            "https://gateway.baylee.app wss://gateway.baylee.app \
             https://a.example:8443 wss://a.example:8443 https://b.example wss://b.example"
        );
    }

    #[test]
    fn nothing_gets_into_the_header_that_is_no_origin() {
        for bad in [
            "https://a.example; script-src *",
            "https://a.example\r\nSet-Cookie: a=b",
            "https://a.example https://b.example",
            "https://*.example",
            "https://a.example;report-uri",
            "https://a.example,b.example",
            "https://'self'",
            "https://a.example/path",
            "http://a.example",
            "*",
            "",
        ] {
            assert_eq!(listed(&[bad.to_owned()]), [OFFICIAL_ORIGIN], "{bad}");
        }
    }
}
