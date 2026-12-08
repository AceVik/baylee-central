use super::{AccountConfig, form};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
#[test]
fn rfc7636_vector_and_strict_form_budgets() {
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    assert_eq!(form::proof(verifier), form::challenge(challenge));
    for invalid in [
        String::new(),
        "x".repeat(42),
        "x".repeat(129),
        "/".repeat(43),
    ] {
        assert!(form::proof(&invalid).is_none());
    }
    assert!(form::challenge(&format!("{challenge}=")).is_none());
    assert!(form::challenge(&URL_SAFE_NO_PAD.encode([0; 31])).is_none());
    for invalid in [
        "client_id=a&client_id=b",
        "client_id=a&client%5fid=b",
        "a=%ff",
        "a=&=b",
    ] {
        assert!(form::Form::parse(invalid.as_bytes()).is_none());
    }
}
#[test]
fn registration_requires_exact_callback_and_display_safe_client() {
    let mut config = AccountConfig {
        client_id: "desktop".into(),
        client_name: "Baylee Local".into(),
        redirect_uri: String::new(),
        website: String::new(),
    };
    for uri in [
        "http://localhost:3000/callback",
        "http://example.org/cb",
        "https://u@client.invalid/cb",
        "https://client.invalid/cb?extra=1",
        "https://client.invalid/cb#x",
        "ftp://client.invalid/cb",
    ] {
        config.redirect_uri = uri.into();
        assert!(config.validate().is_err());
    }
    for uri in [
        "http://127.0.0.1:10442/callback",
        "http://[::1]:10442/callback",
        "https://client.invalid/callback",
    ] {
        config.redirect_uri = uri.into();
        assert!(config.validate().is_ok());
    }
    config.client_name = "<button>".into();
    assert!(config.validate().is_err());
}
