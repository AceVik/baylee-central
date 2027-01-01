//! Which deployment a document makes of this host, and that nothing in it can name
//! the other one's addresses (`docs/operations.md` §"Running staging").
use super::*;
use crate::{
    advent_import, ai_players, cards_ingest, deck_lift, legacy, page_gateways, reports_import,
    restore,
};

const STAGING: &str = r#","deployment":"staging""#;

fn on_staging(extra: &str) -> Result<(), ()> {
    configured(service(&format!("{STAGING}{extra}")).as_bytes())
}

/// Without the key a service is live's, with every name the one it has always had.
#[test]
fn a_document_that_does_not_say_is_live() {
    let settings: Service = parse(service("").as_bytes()).unwrap();
    assert_eq!(settings.deployment, Deployment::Live);
    let endpoint = placed(&settings).unwrap();
    assert_eq!(endpoint, Endpoint::live());
    assert_eq!(endpoint.origin(), "https://central.baylee.app");
    assert_eq!(settings.deployment.gateway(), "https://gateway.baylee.app");
    assert_eq!(
        BrowserOrigin::of(settings.deployment).origin(),
        "https://baylee.app"
    );
}

#[test]
fn a_staging_document_gets_every_name_from_staging() {
    let settings: Service = parse(service(STAGING).as_bytes()).unwrap();
    let endpoint = placed(&settings).unwrap();
    assert_eq!(endpoint, Endpoint::staging());
    assert_eq!(endpoint.origin(), "https://central-staging.home.baylee.app");
    assert_eq!(
        settings.deployment.gateway(),
        "https://gateway-staging.home.baylee.app"
    );
    assert_eq!(
        BrowserOrigin::of(settings.deployment).origin(),
        "https://staging.home.baylee.app"
    );
    assert!(on_staging("").is_ok());
}

/// Only the one word is an answer, in every document that has the key. `null`,
/// another spelling and live's own name stop the program, for a typing mistake
/// must not turn staging into live.
#[test]
fn a_document_says_staging_or_nothing() {
    fn takes<T: serde::de::DeserializeOwned>(what: &str, document: impl Fn(&str) -> String) {
        assert!(parse::<T>(document("").as_bytes()).is_ok(), "{what}");
        assert!(parse::<T>(document(STAGING).as_bytes()).is_ok(), "{what}");
        for wrong in ["null", "\"live\"", "\"Staging\"", "\"\"", "true", "[]"] {
            let key = format!(r#","deployment":{wrong}"#);
            assert!(
                parse::<T>(document(&key).as_bytes()).is_err(),
                "{what}: {wrong}"
            );
        }
        let twice = format!("{STAGING}{STAGING}");
        assert!(parse::<T>(document(&twice).as_bytes()).is_err(), "{what}");
    }
    let with = |more: &str| {
        let more = more.to_owned();
        move |key: &str| format!(r#"{{"database":{}{more}{key}}}"#, database())
    };
    takes::<Service>("service", service);
    takes::<Migration>("migration", with(""));
    let logins = format!(r#","legacy":{}"#, database());
    takes::<CheckDatabase>("check", with(&logins));
    takes::<Appoint>("appointment", with(r#","username":"somebody""#));
    takes::<Reranking>("reranking", with(""));
    takes::<deck_lift::Lifting>("deck lift", with(""));
    takes::<page_gateways::Settings>("page gateways", with(""));
    takes::<restore::AfterRestore>("after a restore", with(""));
    takes::<restore::Erase>("erasure", with(r#","accounts":[]"#));
    takes::<ai_players::Input>("AI players", with(""));
    let tls = |more: &str| {
        let more = more.to_owned();
        move |key: &str| format!(r#"{{"database":{{"tls":{}}}{more}{key}}}"#, database())
    };
    takes::<cards_ingest::Settings>("cards", tls(""));
    takes::<advent_import::Settings>("campaign", tls(r#","pack_root":"/nowhere""#));
    takes::<advent_import::bughunter::Operator>("bughunter", tls(""));
}

/// The old accounts are live's, and so is the service the reports were copied
/// from: these documents have no place to say staging.
#[test]
fn what_only_live_has_takes_no_deployment() {
    for (key, read) in [("", true), (STAGING, false)] {
        let document = format!(r#"{{"database":{}{key}}}"#, database());
        let document = document.as_bytes();
        assert_eq!(parse::<legacy::Operator>(document).is_ok(), read);
        assert_eq!(parse::<legacy::Deadline>(document).is_ok(), read);
        assert_eq!(parse::<reports_import::Operator>(document).is_ok(), read);
    }
}

/// Staging has nobody's old account and asks for no old password: a document that
/// brings the legacy store is a mistake and not a service.
#[test]
fn a_staging_service_with_a_legacy_store_does_not_start() {
    let legacy = format!(r#","legacy":{{"database":{}}}"#, database());
    assert!(configured(service(&legacy).as_bytes()).is_ok());
    assert!(on_staging(&legacy).is_err());
}

/// The addresses an operator does name are the deployment's own.
#[test]
fn neither_deployment_takes_the_other_s_addresses() {
    let token = "01234567".repeat(8);
    let tower = |origin: &str| format!(r#","tower_origin":"{origin}""#);
    let page =
        |origin: &str| format!(r#","page":{{"listen":"127.0.0.1:28796","origin":"{origin}"}}"#);
    let mail = |site: &str| {
        format!(
            r#","mail":{{"endpoint":"http://127.0.0.1:28795","site":"{site}","token":"{token}"}}"#
        )
    };
    let (live, staging) = (Deployment::Live, Deployment::Staging);
    for (own, other) in [
        (tower(live.tower()), tower(staging.tower())),
        (page(live.play()), page(staging.play())),
        (mail(live.site()), mail(staging.site())),
    ] {
        assert!(configured(service(&own).as_bytes()).is_ok(), "{own}");
        assert!(configured(service(&other).as_bytes()).is_err(), "{other}");
        assert!(on_staging(&other).is_ok(), "{other}");
        assert!(on_staging(&own).is_err(), "{own}");
    }
    // Staging's are the compiled ones alone; live's Tower and mail stay the
    // operator's to name.
    assert!(on_staging(&tower("https://tower.example.invalid")).is_err());
    assert!(on_staging(&mail("https://site.example.invalid")).is_err());
}
