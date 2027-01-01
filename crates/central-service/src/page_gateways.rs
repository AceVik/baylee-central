//! The gateways Baylee's own page may reach, for its content policy
//! (`docs/operations.md` §"Baylee's own page"). Reads only.
use super::opening::open;
use super::production::{Database, parse, read_settings};
use central_api::{Deployment, Endpoint, gateway::validate_origin};
use central_postgres::page_gateways;
use serde::Deserialize;
use std::process::ExitCode;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The migration's document, as the daily sweep reads it.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    database: Database,
    /// Whose database this is; absent means live.
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    #[zeroize(skip)]
    deployment: Deployment,
}

/// One line on standard output: each gateway's `https` and `wss` origin, apart
/// by a space, to stand in a `connect-src`. How many there are is said on
/// standard error.
pub(super) async fn run() -> ExitCode {
    let Ok((origins, deployment)) = read().await else {
        eprintln!("central: the page's gateways were not read; keep the list there is");
        return ExitCode::FAILURE;
    };
    let gateways = listed(&origins, deployment);
    println!("{}", sources(&gateways));
    eprintln!("central: {} gateways the page may reach", gateways.len());
    ExitCode::SUCCESS
}

async fn read() -> Result<(Vec<String>, Deployment), ()> {
    let bytes = read_settings()?;
    let mut settings: Settings = parse(&bytes)?;
    drop(bytes);
    let database = settings.database.server()?;
    let deployment = settings.deployment;
    drop(settings);
    let db = open(database, deployment).await.map_err(|_| ())?;
    let read = page_gateways(&db).await.map_err(|_| ());
    let closed = db.close().await.map_err(|_| ());
    let origins = read?;
    closed?;
    Ok((origins, deployment))
}

/// The official gateway, which needs no approval, and then the approved ones.
/// The line ends up in a header, where `*`, `;` and `,` mean something and which a
/// host may hold by the rules of addresses, so each is held to a narrower rule
/// here ([`plain`]) than in the registry. One that is not plain is left out: the
/// page then cannot reach that gateway, and the installed client still can. A name
/// of the other deployment is left out too: nothing registers one, and this page
/// has no business there.
fn listed(origins: &[String], deployment: Deployment) -> Vec<&str> {
    let (official, endpoint) = (deployment.gateway(), Endpoint::from(deployment));
    let approved = origins
        .iter()
        .map(String::as_str)
        .filter(|origin| *origin != official && plain(origin) && !endpoint.is_foreign(origin));
    std::iter::once(official).chain(approved).collect()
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
            sources(&listed(&[], Deployment::Live)),
            "https://gateway.baylee.app wss://gateway.baylee.app"
        );
        let rows = origins(&[
            "https://a.example:8443",
            "https://gateway.baylee.app",
            "https://b.example",
        ]);
        assert_eq!(
            sources(&listed(&rows, Deployment::Live)),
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
            assert_eq!(
                listed(&[bad.to_owned()], Deployment::Live),
                ["https://gateway.baylee.app"],
                "{bad}"
            );
        }
    }

    /// Staging's page reaches staging's gateway first and never one of live's names,
    /// and live's page none of staging's.
    #[test]
    fn a_page_s_header_names_only_its_own_deployment() {
        let rows = |all: [&str; 2]| all.map(str::to_owned);
        let others = rows(["https://gateway.baylee.app", "https://a.example"]);
        assert_eq!(
            listed(&others, Deployment::Staging),
            [
                "https://gateway-staging.home.baylee.app",
                "https://a.example"
            ]
        );
        let others = rows([
            "https://gateway-staging.home.baylee.app",
            "https://a.example",
        ]);
        assert_eq!(
            listed(&others, Deployment::Live),
            ["https://gateway.baylee.app", "https://a.example"]
        );
    }
}
