//! The page's half against a website and a Central made here: what leaves in an
//! address, what an answer must be before anything is sent, and what the two
//! forms put away give back. The same steps over the real listeners are in
//! `tests/support/page.rs`.
use super::*;
use central_crypto::vault::ObjectContext;
use std::cell::{Cell, RefCell};

const LISTENER: &str = "http://127.0.0.1:41002";
const SITE: &str = "http://127.0.0.1:41003";
const ACCOUNT: Identity = Identity {
    account: [1, 0x9a, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 1],
    epoch: 3,
};
const SEAL_UNTIL: i64 = 1_900_000_000;
const TOKEN: &str = "page.session.token";
const SETTINGS: &[u8] = br#"{"version":1}"#;

fn endpoint() -> Endpoint {
    Endpoint::development("http://127.0.0.1:41001")
        .unwrap()
        .with_page(LISTENER, SITE)
        .unwrap()
}

/// Central, as far as a page asks it, and the website's crypto Worker.
struct Central {
    endpoint: Endpoint,
    master: MasterKey,
    /// The seal the redeem answers with.
    sealed: RefCell<Vec<u8>>,
    /// What every request of the session is refused with, if it is.
    refuses: Cell<Option<Error>>,
    asked: RefCell<Vec<&'static str>>,
}

impl Central {
    fn new() -> Self {
        Self {
            endpoint: endpoint(),
            master: MasterKey::generate().unwrap(),
            sealed: RefCell::default(),
            refuses: Cell::new(None),
            asked: RefCell::default(),
        }
    }

    /// The website's consent for the `address` a page went to: the fragment the
    /// browser comes back with.
    fn consent(&self, address: &str) -> String {
        let fields = address
            .strip_prefix("http://127.0.0.1:41003/authorize-page#")
            .expect("the website's consent page");
        let field = |name: &str| {
            fields
                .split('&')
                .find_map(|field| field.strip_prefix(name)?.strip_prefix('='))
                .unwrap()
        };
        let key = Token::from_hex(field("key")).unwrap().to_secret_bytes();
        let (code, secret) = (
            Token::generate().unwrap(),
            PairingSecret::generate().unwrap(),
        );
        *self.sealed.borrow_mut() = self.seal(&code, &secret, &key);
        format!(
            "#code={}&secret={}&state={}",
            code.hex().as_str(),
            hex(secret.as_bytes()).as_str(),
            field("state")
        )
    }

    fn seal(&self, code: &Token, secret: &PairingSecret, key: &[u8; 32]) -> Vec<u8> {
        let binding = SealBinding {
            context: context(&self.endpoint, ACCOUNT).unwrap(),
            handle: *code.to_secret_bytes(),
            expires_at: SEAL_UNTIL,
        };
        self.master
            .seal_for_pairing(secret, key, &binding)
            .unwrap()
            .to_vec()
    }

    fn asked(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.asked.borrow_mut())
    }
}

impl Transport for Central {
    fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    fn exchange(&self, request: &Request, bearer: Option<Bearer<'_>>) -> Result<Response, Error> {
        let (name, answer) = match request {
            Request::PageRedeem { verifier, .. } => {
                assert!(bearer.is_none() && verifier.len() == 32);
                (
                    "redeem",
                    Response::PageSession {
                        token: SignedToken::new(Zeroizing::new(TOKEN.to_owned())).unwrap(),
                        identity: ACCOUNT,
                        username: "person".into(),
                        display_name: Some("Person".into()),
                        tag: Some(7),
                        sealed: self.sealed.borrow().clone(),
                        seal_until: SEAL_UNTIL,
                        expires_at: SEAL_UNTIL + 1,
                        ends_at: SEAL_UNTIL + 2,
                    },
                )
            }
            Request::ReadDocument => {
                assert_eq!(bearer.unwrap().header().as_str(), format!("Bearer {TOKEN}"));
                let object =
                    ObjectContext::new(context(&self.endpoint, ACCOUNT)?, ACCOUNT.account, 1)
                        .unwrap();
                (
                    "read",
                    Response::Document {
                        revision: 1,
                        document: self.master.seal_object(object, SETTINGS).unwrap(),
                    },
                )
            }
            Request::Logout => ("logout", Response::Done),
            _ => panic!("a page asks for no more here"),
        };
        self.asked.borrow_mut().push(name);
        match self.refuses.get() {
            Some(error) if bearer.is_some() => Err(error),
            _ => Ok(answer),
        }
    }
}

/// The error of an answer that must be one; a session has no `Debug`.
fn refused<T>(answer: Result<T, Error>) -> Error {
    answer.err().expect("this is refused")
}

#[test]
fn the_address_names_the_public_halves_and_nothing_else() {
    let sign_in = PageSignIn::begin(&endpoint()).unwrap();
    let address = sign_in.address();
    assert_eq!(
        address,
        format!(
            "{SITE}/authorize-page#key={}&challenge={}&state={}",
            hex(sign_in.client.public_key()).as_str(),
            hex(&sign_in.client.challenge()).as_str(),
            hex(&sign_in.state).as_str()
        )
    );
    let away = sign_in.put_away();
    for secret in [&away[65..97], &away[97..129]] {
        let secret: &[u8; 32] = secret.try_into().unwrap();
        assert!(!address.contains(hex(secret).as_str()));
    }
    assert_ne!(
        PageSignIn::begin(&endpoint()).unwrap().address(),
        address,
        "each its own"
    );
    assert_eq!(format!("{sign_in:?}"), "PageSignIn([REDACTED])");
    assert!(
        PageSignIn::begin(&Endpoint::live())
            .unwrap()
            .address()
            .starts_with("https://baylee.app/authorize-page#key=")
    );
}

/// Away and back: another process of the page takes the sign-in up, redeems,
/// and signs nobody in twice.
#[test]
fn the_page_leaves_comes_back_and_is_signed_in() {
    let central = Central::new();
    let sign_in = PageSignIn::begin(central.endpoint()).unwrap();
    let away = sign_in.put_away();
    let fragment = central.consent(&sign_in.address());
    drop(sign_in);
    let sign_in = PageSignIn::take_up(central.endpoint(), &away).unwrap();
    let (session, account) = sign_in.redeem(&central, &fragment).unwrap();
    assert_eq!(central.asked(), ["redeem", "read"]);
    assert_eq!(
        (account.username.as_str(), account.tag),
        ("person", Some(7))
    );
    assert_eq!(session.document(), SETTINGS);

    // A reload.
    let bytes = session.put_away().unwrap();
    assert_eq!(bytes.len(), SESSION + TOKEN.len());
    drop(session);
    let again = Session::take_up(&central, &bytes).unwrap();
    assert_eq!(central.asked(), ["read"], "Central is asked at once");
    assert_eq!(again.document(), SETTINGS);
    assert_eq!(again.identity().account, ACCOUNT.account);
    assert_eq!(*again.put_away().unwrap(), *bytes);
}

/// Nothing is sent for a fragment that does not answer this question.
#[test]
fn an_answer_to_another_question_is_dropped_unsent() {
    let central = Central::new();
    let begun = PageSignIn::begin(central.endpoint()).unwrap();
    let away = begun.put_away();
    let own = central.consent(&begun.address());
    let other = central.consent(&PageSignIn::begin(central.endpoint()).unwrap().address());
    let fields: Vec<&str> = own[1..].split('&').collect();
    let (code, secret, state) = (fields[0], fields[1], fields[2]);
    for fragment in [
        other.as_str(),
        "",
        "#",
        &format!("{code}&{secret}"),
        &format!("{code}&{state}"),
        &format!("{secret}&{state}"),
        &format!("{code}&{code}&{secret}&{state}"),
        &format!("{code}&{secret}&{state}&{state}"),
        &format!("{code}&{secret}&{state}&more=1"),
        &format!("{code}&{secret}&{state}&"),
        &format!("{code}&{secret}&state={}", "0".repeat(64)),
        &format!("{code}&{secret}&{}", state.to_uppercase()),
        &format!("{code}0&{secret}&{state}"),
    ] {
        let sign_in = PageSignIn::take_up(central.endpoint(), &away).unwrap();
        assert_eq!(
            refused(sign_in.redeem(&central, fragment)),
            Error::Rejected,
            "{fragment}"
        );
    }
    assert_eq!(central.asked(), Vec::<&str>::new());
}

/// A key Central, or whoever writes its database, sealed to the page: Central
/// knows the page's public key and the code, and not the secret.
#[test]
fn a_seal_the_website_did_not_make_signs_nobody_in() {
    let central = Central::new();
    let sign_in = PageSignIn::begin(central.endpoint()).unwrap();
    let fragment = central.consent(&sign_in.address());
    let code = Token::from_hex(&fragment[6..70]).unwrap();
    *central.sealed.borrow_mut() = central.seal(
        &code,
        &PairingSecret::generate().unwrap(),
        sign_in.client.public_key(),
    );
    assert_eq!(
        refused(sign_in.redeem(&central, &fragment)),
        Error::Rejected
    );
    assert_eq!(central.asked(), ["redeem", "logout"]);
}

/// Bytes of another version, length or Central are taken up by nobody, and
/// whether a session is over or only out of reach stays apart.
#[test]
fn what_was_put_away_is_taken_up_only_where_it_belongs() {
    let central = Central::new();
    let sign_in = PageSignIn::begin(central.endpoint()).unwrap();
    let away = sign_in.put_away();
    let fragment = central.consent(&sign_in.address());
    let (session, _) = sign_in.redeem(&central, &fragment).unwrap();
    let bytes = session.put_away().unwrap();
    central.asked();

    let elsewhere = Endpoint::development("http://127.0.0.1:41009").unwrap();
    assert_eq!(
        refused(PageSignIn::take_up(&elsewhere, &away)),
        Error::Rejected
    );
    let mut stranger = Central::new();
    stranger.endpoint = elsewhere;
    assert_eq!(
        refused(Session::take_up(&stranger, &bytes)),
        Error::Rejected
    );
    let mut newer = away.to_vec();
    newer[0] = 2;
    for wrong in [&newer[..], &away[..128], &[], &bytes] {
        assert_eq!(
            refused(PageSignIn::take_up(central.endpoint(), wrong)),
            Error::Rejected
        );
    }
    let mut newer = bytes.to_vec();
    newer[0] = 2;
    for wrong in [&newer[..], &bytes[..SESSION], &bytes[..40], &[], &away] {
        assert_eq!(refused(Session::take_up(&central, wrong)), Error::Rejected);
    }
    assert_eq!(central.asked(), Vec::<&str>::new());

    for error in [Error::Unavailable, Error::Busy, Error::Rejected] {
        central.refuses.set(Some(error));
        assert_eq!(refused(Session::take_up(&central, &bytes)), error);
        assert_eq!(central.asked(), ["read"], "nothing is ended for it");
    }
}
