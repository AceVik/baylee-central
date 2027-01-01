//! The module as staging's page loads it. What a page says binds the whole process, so
//! this is a test program of its own; `flow.rs` beside it is live's.
#![forbid(unsafe_code)]
#![cfg(not(feature = "dev-endpoint"))]

use central_api::{Deployment, Endpoint};
use central_crypto::{
    Context,
    opaque::{Login, server::ServerKeys},
    vault::ObjectContext,
};
use central_web_crypto::flow::{
    self, DOCUMENT, enrollment_finish, enrollment_start, login_finish, login_start,
};

const ACCOUNT: [u8; 16] = [
    0x01, 0x92, 0xd0, 0xc5, 0x7b, 0x3e, 0x7a, 0x1f, 0x8c, 0x2d, 0x3e, 0x4f, 0x5a, 0x6b, 0x7c, 0x8d,
];
const PASSWORD: &str = "synthetic test-only password";

#[test]
fn staging_s_page_binds_every_step_to_staging_s_central_for_good() {
    assert_eq!(
        flow::endpoint(),
        Endpoint::live(),
        "until the page has said"
    );
    flow::from_page("https://staging.home.baylee.app");
    assert_eq!(flow::endpoint(), Endpoint::staging());
    flow::from_page("https://baylee.app");
    assert_eq!(
        flow::endpoint(),
        Endpoint::staging(),
        "the first word stands"
    );

    // An account made here is staging's: a sign-in bound to live's Central does not
    // open it, and its document names staging's gateway alone.
    let server = ServerKeys::generate();
    let context = |endpoint: Endpoint| Context::new(endpoint.issuer(), ACCOUNT, 1).unwrap();
    let staging = context(Endpoint::staging());
    let (state, request) = enrollment_start(PASSWORD.into(), &ACCOUNT, 1).unwrap();
    let response = server.enrollment_response(staging, &request).unwrap();
    let registered = enrollment_finish(state, &response).unwrap();
    let record = ServerKeys::enrollment_record(&registered.record).unwrap();

    let (login, ke1) = login_start(PASSWORD.into(), &ACCOUNT, 1).unwrap();
    let (attempt, ke2) = server.start_login(staging, Some(&record), &ke1).unwrap();
    let (_, ke3) = login_finish(login, &ke2).unwrap();
    attempt.finish(&ke3).unwrap();
    let (login, ke1) = Login::start(PASSWORD.into(), staging).unwrap();
    let (_, ke2) = server.start_login(staging, Some(&record), &ke1).unwrap();
    let master = login
        .finish(&ke2)
        .unwrap()
        .wrapping_key
        .unwrap(&registered.wrapped_master)
        .unwrap();
    let object = ObjectContext::new(staging, ACCOUNT, 1).unwrap();
    assert_eq!(
        &**master.open_object(object, &registered.document).unwrap(),
        &*flow::document_of(Deployment::Staging)
    );

    let live = context(Endpoint::live());
    let (login, ke1) = Login::start(PASSWORD.into(), live).unwrap();
    let (_, ke2) = server.start_login(live, Some(&record), &ke1).unwrap();
    assert!(login.finish(&ke2).is_err());
}

/// The page's exact address decides, and everything that is not staging's is live's.
#[test]
fn only_staging_s_own_page_is_staging_s() {
    assert_eq!(
        flow::deployment_of("https://staging.home.baylee.app"),
        Deployment::Staging
    );
    for other in [
        "https://baylee.app",
        "https://www.baylee.app",
        "https://staging.home.baylee.app/",
        "https://staging.home.baylee.app:443",
        "http://staging.home.baylee.app",
        "https://staging.home.baylee.app.example.org",
        "https://play-staging.home.baylee.app",
        "http://127.0.0.1:5173",
        "null",
        "",
    ] {
        assert_eq!(flow::deployment_of(other), Deployment::Live, "{other}");
    }
}

#[test]
fn a_new_account_s_document_lists_its_deployment_s_gateway() {
    assert_eq!(&*flow::document_of(Deployment::Live), DOCUMENT);
    assert_eq!(
        std::str::from_utf8(&flow::document_of(Deployment::Staging)).unwrap(),
        r#"{"version":1,"gateways":["https://gateway-staging.home.baylee.app"],"preferences":{},"legacy":null,"chat":{"devices":[],"installations":[]}}"#
    );
}
