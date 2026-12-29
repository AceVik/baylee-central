//! What a code is worth to whom: once, for a minute, for the page it was made
//! for and the verifier it was asked with; what a stolen website cookie can do
//! with one; and what somebody gets who began a request that a person approves
//! by mistake.
use super::{Consent, Fixture, PLAY, Person, SITE, copy, refused, service};
use central_api::{
    Error, Token,
    page::request_digest,
    wire::{Request, Response},
};
use central_client::{
    Transport,
    page::{PageSignIn, spend},
};
use central_crypto::pairing::ClientPairing;

/// A page's half that keeps what the SDK's consumes, to ask twice with it.
struct Raw {
    client: ClientPairing,
    state: Token,
}

impl Raw {
    fn new() -> Self {
        Self {
            client: ClientPairing::generate().unwrap(),
            state: Token::generate().unwrap(),
        }
    }

    fn address(&self) -> String {
        let hex = |bytes: &[u8; 32]| {
            Token::from_secret_bytes(zeroize::Zeroizing::new(*bytes))
                .hex()
                .as_str()
                .to_owned()
        };
        format!(
            "{SITE}/authorize-page?request={}#key={}&challenge={}&state={}",
            request_digest(
                self.client.public_key(),
                &self.client.challenge(),
                &self.state.to_secret_bytes()
            ),
            hex(self.client.public_key()),
            hex(&self.client.challenge()),
            self.state.hex().as_str()
        )
    }

    fn redeem(&self, code: &Token) -> Request {
        Request::PageRedeem {
            code: copy(code),
            verifier: self.client.verifier().to_vec(),
        }
    }
}

/// A code is good once, for a minute, for the page it was made for.
pub(super) fn good_once(f: &Fixture<'_>, person: &Person, other: &Person) {
    let account = person.account.identity.account;
    let approved = |raw: &Raw| {
        let consent = f.started(person, &raw.address());
        f.asked(person, &consent.approval(person)).unwrap();
        consent.code
    };
    let gone = |request: &Request| {
        assert_eq!(refused(f.page.exchange(request, None)), Error::Rejected);
    };

    // Twice: the second is refused, and the session of the first lives.
    let raw = Raw::new();
    let code = approved(&raw);
    let Ok(Response::PageSession { token, .. }) = f.page.exchange(&raw.redeem(&code), None) else {
        panic!("a page session");
    };
    gone(&raw.redeem(&code));
    assert!(
        f.page
            .exchange(&Request::SessionStatus, Some((&token).into()))
            .is_ok()
    );
    f.page
        .exchange(&Request::Logout, Some((&token).into()))
        .unwrap();

    // Without the verifier, and then with it: the first try spent the code.
    for wrong in [vec![0; 32], vec![0; 31], Vec::new()] {
        let raw = Raw::new();
        let code = approved(&raw);
        gone(&Request::PageRedeem {
            code: copy(&code),
            verifier: wrong,
        });
        gone(&raw.redeem(&code));
    }

    // Not approved, cancelled, and late.
    let raw = Raw::new();
    let consent = f.started(person, &raw.address());
    gone(&raw.redeem(&consent.code));
    assert_eq!(
        refused(f.asked(person, &consent.approval(person))),
        Error::Rejected,
        "that spent it"
    );
    let raw = Raw::new();
    let consent = f.started(person, &raw.address());
    let cancel = |consent: &Consent| Request::PageCancel {
        code: copy(&consent.code),
    };
    f.asked(person, &cancel(&consent)).unwrap();
    assert_eq!(
        refused(f.asked(person, &consent.approval(person))),
        Error::Rejected
    );
    let late = "UPDATE central_identity.page_codes SET created_at=created_at-interval '61 seconds',
                proven_at=proven_at-interval '61 seconds',expires_at=expires_at-interval '61 seconds'
                WHERE account_id=$1";
    let raw = Raw::new();
    let code = approved(&raw);
    assert_eq!(f.sql(late, account), 1);
    gone(&raw.redeem(&code));

    // For a page the operator has since put elsewhere; it is spent there too.
    let raw = Raw::new();
    let code = approved(&raw);
    let moved = service(
        f.store,
        f.http.endpoint(),
        f.keys,
        f.bridge,
        Some("http://127.0.0.1:28799"),
    );
    assert_eq!(
        refused(
            f.runtime
                .block_on(moved.handle_page(raw.redeem(&code), None, None))
        ),
        Error::Rejected
    );
    gone(&raw.redeem(&code));

    // Another account's website can neither approve nor cancel it, and its
    // own approval of the same question is another code's.
    let raw = Raw::new();
    let consent = f.started(person, &raw.address());
    assert_eq!(
        refused(f.asked(other, &consent.approval(other))),
        Error::Rejected
    );
    let _ = f.asked(other, &cancel(&consent));
    f.asked(person, &consent.approval(person)).unwrap();
    let Ok(Response::PageSession {
        token, identity, ..
    }) = f.page.exchange(&raw.redeem(&consent.code), None)
    else {
        panic!("the code still stood");
    };
    assert_eq!(identity.account, account);
    f.page
        .exchange(&Request::Logout, Some((&token).into()))
        .unwrap();
    assert_eq!(f.page_sessions(person), 0);

    // No page: nothing of it is known.
    let without = service(f.store, f.http.endpoint(), f.keys, f.bridge, None);
    for request in [Request::PublicPopulation {}, raw.redeem(&code)] {
        assert_eq!(
            refused(f.runtime.block_on(without.handle_page(request, None, None))),
            Error::Rejected
        );
    }
}

/// A stolen website cookie approves nothing: it has no master key to prove, or
/// to seal.
pub(super) fn not_the_accounts(f: &Fixture<'_>, person: &Person, other: &Person) {
    let raw = Raw::new();
    let consent = f.started(person, &raw.address());
    let Request::PageApprove { sealed, proof, .. } = consent.approval(person) else {
        unreachable!()
    };
    let approve = |sealed: Vec<u8>, proof: Vec<u8>| Request::PageApprove {
        code: copy(&consent.code),
        sealed,
        proof,
        sign_out: false,
    };
    let Request::PageApprove {
        sealed: another,
        proof: anothers,
        ..
    } = consent.approval(other)
    else {
        unreachable!()
    };
    for (request, why) in [
        (
            approve(another.clone(), anothers),
            "another master key's proof",
        ),
        (approve(another, proof.clone()), "another seal"),
        (approve(sealed[1..].to_vec(), proof.clone()), "a short seal"),
        (
            approve(sealed.clone(), proof[1..].to_vec()),
            "a short proof",
        ),
    ] {
        assert_eq!(refused(f.asked(person, &request)), Error::Rejected, "{why}");
    }
    f.asked(person, &approve(sealed.clone(), proof.clone()))
        .unwrap();
    assert_eq!(
        refused(f.asked(person, &approve(sealed, proof))),
        Error::Rejected,
        "once"
    );
    // The seal opens for the page's key with the secret the browser carried;
    // for the wrong secret, which is all Central could try, it does not.
    let sign_in = PageSignIn::begin(f.page.endpoint()).unwrap();
    let fragment = f.consent(person, &sign_in.address());
    let secret = fragment.split('&').nth(1).unwrap();
    let wrong = fragment.replace(secret, &format!("secret={}", "0".repeat(64)));
    assert_eq!(refused(sign_in.redeem(f.page, &wrong)), Error::Rejected);
    assert_eq!(f.page_sessions(person), 0, "and its session is ended");
}

/// Nobody was signed in on the website before the consent page asked for the
/// password: its session ends with the approval, the cookies go with that one
/// answer, and the page is signed in all the same.
pub(super) fn outlives_a_website_that_only_asked(f: &Fixture<'_>) {
    let person = f.person("page-only-asked", "198.51.100.94");
    let sign_in = PageSignIn::begin(f.page.endpoint()).unwrap();
    let consent = f.started(&person, &sign_in.address());
    // A refused approval ends nothing.
    let Request::PageApprove { code, sealed, .. } = consent.approval_and(&person, true) else {
        unreachable!()
    };
    let unproven = Request::PageApprove {
        code,
        sealed,
        proof: vec![0; 32],
        sign_out: true,
    };
    assert_eq!(refused(f.asked(&person, &unproven)), Error::Rejected);
    assert!(f.asked(&person, &Request::SessionStatus).is_ok());

    f.asked(&person, &consent.approval_and(&person, true))
        .unwrap();
    assert_eq!(
        refused(f.asked(&person, &Request::SessionStatus)),
        Error::Rejected,
        "signed out here"
    );
    let (session, _) = sign_in.redeem(f.page, &consent.fragment()).unwrap();
    assert!(session.page_session(f.page).unwrap().is_some());
    session.logout(f.page).unwrap();
    person.native.check_active(f.http).unwrap();
}

/// Somebody sends a person a link to the consent page with values of their own,
/// and the person types the password and approves. The one who began it has the
/// private key, the verifier and the state, and gets nothing: the code and the
/// seal's secret go to the configured page in the person's own browser, no
/// request names or lists a code, and the page there never asked this question.
pub(super) fn begun_by_somebody_else(f: &Fixture<'_>, person: &Person, stranger: &Person) {
    let begun = Raw::new();
    let own = f.signed_in(stranger);
    let consent = f.started(person, &begun.address());
    let Ok(Response::PageApproved { return_to }) = f.asked(person, &consent.approval(person))
    else {
        panic!("approved by mistake");
    };
    // Where it goes was in no word of the link.
    assert_eq!(return_to, format!("{PLAY}/"));
    let fragment = consent.fragment();

    // The person's page: it has a question of its own, or takes up an older
    // one. Either way this answers another: nobody is signed in, and the code is
    // spent at once, so that whoever reads it in an address comes too late.
    let theirs = PageSignIn::begin(f.page.endpoint()).unwrap();
    assert_eq!(refused(theirs.redeem(f.page, &fragment)), Error::Rejected);
    assert_eq!(f.page_sessions(person), 0);
    assert_eq!(
        refused(f.page.exchange(&begun.redeem(&consent.code), None)),
        Error::Rejected,
        "with the right verifier, and spent"
    );
    // A page that asked nothing spends it as well.
    let another = f.started(person, &begun.address());
    f.asked(person, &another.approval(person)).unwrap();
    spend(f.page, &another.fragment()).unwrap();
    assert_eq!(
        refused(f.page.exchange(&begun.redeem(&another.code), None)),
        Error::Rejected
    );

    // The one who began it asks with all they have, as a stranger and signed
    // in to an account of their own, at each listener.
    let guesses = [
        begun.redeem(&Token::generate().unwrap()),
        begun.redeem(&Token::from_secret_bytes(zeroize::Zeroizing::new(
            *begun.client.public_key(),
        ))),
        begun.redeem(&Token::from_secret_bytes(zeroize::Zeroizing::new(
            begun.client.challenge(),
        ))),
        begun.redeem(&begun.state),
    ];
    for guess in &guesses {
        assert_eq!(refused(f.page.exchange(guess, None)), Error::Rejected);
        assert_eq!(refused(f.http.exchange(guess, None)), Error::Rejected);
        assert!(f.browser.refused(guess, Some(&stranger.cookie)));
    }
    // The same question again from their own website: a code of their own
    // account, which opens that account alone.
    let again = f.started(stranger, &begun.address());
    f.asked(stranger, &again.approval(stranger)).unwrap();
    let Ok(Response::PageSession { identity, .. }) =
        f.page.exchange(&begun.redeem(&again.code), None)
    else {
        panic!("their own account");
    };
    assert_eq!(identity.account, stranger.account.identity.account);
    drop(own);

    // Nothing came of it for the person.
    assert_eq!((f.page_sessions(person), f.listed(person)), (0, None));
    stranger.native.end_page_session(f.http).unwrap();
}
