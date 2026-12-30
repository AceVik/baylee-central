//! Signing in from Baylee's own page (migration 000084, `docs/accounts/page-sign-in.md`):
//! who may start, approve and end a code, that a code is spent by the first
//! redeem that names it, what the page session it gives is and is not, that the
//! half kept with it ends with it, and the one-use tickets of its sockets. Which of an account's two clients has its
//! ranked place is `ranked/elsewhere.rs`'s.
use super::{
    AccountStore, Error, Identity, ServerKeys, Token,
    deletion::{count, id, sql},
    login,
    password::upload,
    profiles::{browser, registration},
};
use central_api::{
    page::{IDLE_MINUTES, PageSocket, TOTAL_HOURS},
    reset_code::ResetCode,
    wire::{GatewayPurpose, ResetVault},
};
use central_postgres::{
    PAGE_CODES_PER_ACCOUNT, PageRedeemed, SOCKET_TICKETS_PER_SESSION, Session, SessionOf,
    appoint_admin, page_gateways, sweep,
};
use sea_orm::DatabaseConnection;

/// The page's origin, and one that is not.
const HERE: &str = "https://page.invalid";
const THERE: &str = "https://another-page.invalid";
/// What the page sent with its request.
const KEY: [u8; 32] = [0x41; 32];
const CHALLENGE: [u8; 32] = [0x42; 32];
const SEALED: [u8; 80] = [0x43; 80];
/// What the service keeps with the page session, sealed by it.
const HALF: [u8; 73] = [0x44; 73];
/// The origins two kinds of socket open.
const PUSH: &str = "https://push.invalid";
const TOWER: &str = "https://tower.invalid";

/// A page session of `identity`, by the website's approval, for other tests.
pub(super) async fn page_session(store: &AccountStore, identity: Identity) -> Token {
    let cookie = browser(store, identity).await;
    // Set once for an account.
    let _ = store
        .set_key_check(Session::Browser(&cookie), &[7; 32])
        .await;
    let (code, page) = (Token::generate().unwrap(), Token::generate().unwrap());
    store
        .start_page_code(&cookie, HERE, &code, &KEY, &CHALLENGE)
        .await
        .unwrap();
    store
        .approve_page_code(&cookie, HERE, &code, &SEALED, false)
        .await
        .unwrap();
    store
        .redeem_page_code(&code, HERE, Some(&CHALLENGE), &page, &HALF)
        .await
        .unwrap();
    page
}

struct Page<'a> {
    store: &'a AccountStore,
    operator: &'a DatabaseConnection,
    keys: &'a ServerKeys,
}

impl Page<'_> {
    /// An account with a key check, signed in on the website just now.
    async fn player(&self, name: &str) -> (Identity, Token) {
        let identity = registration(self.store, self.keys, name, Some("Player")).await;
        let cookie = browser(self.store, identity).await;
        self.store
            .set_key_check(Session::Browser(&cookie), &[7; 32])
            .await
            .unwrap();
        (identity, cookie)
    }

    async fn start(&self, cookie: &Token) -> Result<Token, Error> {
        let code = Token::generate().unwrap();
        self.store
            .start_page_code(cookie, HERE, &code, &KEY, &CHALLENGE)
            .await
            .map(|_| code)
    }

    /// A code the website approved.
    async fn approved(&self, cookie: &Token) -> Token {
        let code = self.start(cookie).await.unwrap();
        self.store
            .approve_page_code(cookie, HERE, &code, &SEALED, false)
            .await
            .unwrap();
        code
    }

    /// Not to be had with `bearer` any more, and in no row of the account.
    async fn half_is_gone(&self, identity: Identity, bearer: &Token) {
        assert_eq!(
            self.store.page_half(bearer).await.err(),
            Some(Error::Rejected)
        );
        let kept = count(
            self.operator,
            "SELECT count(*) AS n FROM central_identity.sessions
             WHERE account_id = $1 AND page_half IS NOT NULL",
            vec![id(identity)],
        );
        assert_eq!(kept.await, 0, "deleted, not only refused");
    }

    async fn redeem(&self, code: &Token) -> Result<(Token, PageRedeemed), Error> {
        let page = Token::generate().unwrap();
        self.store
            .redeem_page_code(code, HERE, Some(&CHALLENGE), &page, &HALF)
            .await
            .map(|redeemed| (page, redeemed))
    }

    async fn signed_in(&self, cookie: &Token) -> Token {
        let code = self.approved(cookie).await;
        self.redeem(&code).await.unwrap().0
    }

    async fn codes(&self, identity: Identity) -> i64 {
        count(
            self.operator,
            "SELECT count(*) AS n FROM central_identity.page_codes WHERE account_id = $1",
            vec![id(identity)],
        )
        .await
    }

    /// The live and ended sessions of `kind`.
    async fn sessions(&self, identity: Identity, kind: &str) -> i64 {
        count(
            self.operator,
            "SELECT count(*) AS n FROM central_identity.sessions
             WHERE account_id = $1 AND kind = $2",
            vec![id(identity), kind.into()],
        )
        .await
    }

    async fn tickets(&self, page: &Token) -> i64 {
        count(
            self.operator,
            "SELECT count(*) AS n FROM central_identity.socket_tickets WHERE session_digest = $1",
            vec![Session::Page(page).digest().to_vec().into()],
        )
        .await
    }

    /// Move the website's password proof `ago` into the past, its session live.
    async fn aged(&self, identity: Identity, ago: &str) {
        sql(
            self.operator,
            &format!(
                "UPDATE central_identity.sessions SET created_at = created_at - interval '{ago}'
                 WHERE account_id = $1 AND kind = 'browser'"
            ),
            vec![id(identity)],
        )
        .await;
    }

    async fn stands(&self, session: Session<'_>) -> bool {
        match self.store.session_account(session).await {
            Ok(found) => found.is_some(),
            Err(error) => panic!("the store answers: {error:?}"),
        }
    }
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let page = Page {
        store,
        operator,
        keys,
    };
    who_may_start(&page).await;
    only_its_own_website_session_approves(&page).await;
    a_code_gives_one_page_session(&page).await;
    every_redeem_spends_the_code(&page).await;
    what_ends_a_code(&page).await;
    an_approval_may_end_the_website_s_session(&page).await;
    one_code_at_once_gives_one_session(&page).await;
    a_page_session_is_no_other_kind(&page).await;
    its_time_counts_from_the_password(&page).await;
    it_never_administers(&page).await;
    what_ends_a_page_session(&page).await;
    a_new_password_a_reset_and_a_deletion_end_it(&page).await;
    what_ran_out_is_deleted(&page).await;
    a_ticket_opens_one_socket_once(&page).await;
    which_gateways_it_may_reach(&page).await;
}

/// Approved, enabled and there: every other gateway stays out of the list.
async fn which_gateways_it_may_reach(page: &Page<'_>) {
    let (owner, _) = page.player("page-gateways").await;
    let before = page_gateways(page.operator).await.unwrap();
    for (name, approved, gone) in [
        ("b-reached", Some(true), false),
        ("a-reached", Some(true), false),
        ("switched-off", Some(false), false),
        ("waiting", None, false),
        ("deleted", Some(true), true),
    ] {
        let origin = format!("https://{name}.example");
        sql(
            page.operator,
            "INSERT INTO central_identity.gateways (owner_id,origin,name,version,website,deleted_at)
             VALUES ($1,$2,'Page gateway','1',$2||'/',CASE WHEN $3 THEN clock_timestamp() END)",
            vec![id(owner), origin.clone().into(), gone.into()],
        )
        .await;
        if let Some(enabled) = approved {
            sql(
                page.operator,
                "INSERT INTO central_identity.gateway_approvals (gateway_id,enabled)
                 SELECT id,$2 FROM central_identity.gateways WHERE origin=$1",
                vec![origin.into(), enabled.into()],
            )
            .await;
        }
    }
    let mut expected = before;
    expected.extend([
        "https://a-reached.example".into(),
        "https://b-reached.example".into(),
    ]);
    expected.sort();
    assert_eq!(page_gateways(page.operator).await.unwrap(), expected);
}

/// A fresh password on the website and a key check, few at a time.
async fn who_may_start(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-start").await;
    let native = login(page.store, page.keys, identity).await;
    for stranger in [&native, &Token::generate().unwrap()] {
        assert_eq!(page.start(stranger).await.err(), Some(Error::Rejected));
    }
    let bare = registration(page.store, page.keys, "page-no-check", None).await;
    let without = browser(page.store, bare).await;
    assert_eq!(
        page.start(&without).await.err(),
        Some(Error::Rejected),
        "no key check, no way to prove the key"
    );
    for _ in 0..PAGE_CODES_PER_ACCOUNT {
        page.start(&cookie).await.unwrap();
    }
    assert_eq!(page.start(&cookie).await.err(), Some(Error::Busy));
    // Ended ones make room.
    sql(
        page.operator,
        "UPDATE central_identity.page_codes SET created_at = created_at - interval '61 seconds',
             expires_at = expires_at - interval '61 seconds', proven_at = proven_at - interval '61 seconds'
         WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
    page.start(&cookie).await.unwrap();
    assert_eq!(page.codes(identity).await, 1, "the ended ones are swept");
    page.aged(identity, "11 minutes").await;
    assert_eq!(
        page.start(&cookie).await.err(),
        Some(Error::Conflict),
        "the password first"
    );
}

/// Another account's or another session's website cannot approve, look at or end
/// a code, and one approval is all there is.
async fn only_its_own_website_session_approves(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-approve").await;
    let (_, other) = page.player("page-approve-other").await;
    let code = page.start(&cookie).await.unwrap();
    let read = |cookie, origin| page.store.page_code_for_approval(cookie, origin, &code);
    assert_eq!(read(&other, HERE).await.err(), Some(Error::Rejected));
    assert_eq!(read(&cookie, THERE).await.err(), Some(Error::Rejected));
    let approval = read(&cookie, HERE).await.unwrap();
    assert_eq!(
        (approval.key_check, approval.public_key, approval.challenge),
        ([7; 32], KEY, CHALLENGE)
    );
    let approve = |cookie, origin| {
        page.store
            .approve_page_code(cookie, origin, &code, &SEALED, false)
    };
    assert_eq!(approve(&other, HERE).await, Err(Error::Rejected));
    assert_eq!(approve(&cookie, THERE).await, Err(Error::Rejected));
    page.store.cancel_page_code(&other, &code).await.unwrap();
    assert_eq!(
        page.codes(identity).await,
        1,
        "another's cancel ends nothing"
    );
    assert_eq!(approve(&cookie, HERE).await, Ok(()));
    assert_eq!(approve(&cookie, HERE).await, Err(Error::Rejected), "once");
    assert_eq!(read(&cookie, HERE).await.err(), Some(Error::Rejected));
    page.store.cancel_page_code(&cookie, &code).await.unwrap();
    assert_eq!(page.redeem(&code).await.err(), Some(Error::Rejected));
}

/// The page gets the account, the seal and its session; a second redeem gets
/// nothing and disturbs nothing.
async fn a_code_gives_one_page_session(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-redeem").await;
    let native = login(page.store, page.keys, identity).await;
    let code = page.approved(&cookie).await;
    assert_eq!(
        count(
            page.operator,
            "SELECT count(*) AS n FROM central_identity.page_codes
             WHERE digest = $1 AND account_id = $2",
            vec![code.digest().to_vec().into(), id(identity)],
        )
        .await,
        1,
        "the code itself is not kept, its digest is"
    );
    let (first, redeemed) = page.redeem(&code).await.unwrap();
    assert_eq!(
        (redeemed.identity.account, redeemed.identity.epoch),
        (identity.account, identity.epoch)
    );
    assert_eq!(redeemed.username, "page-redeem");
    assert_eq!(redeemed.display_name.as_deref(), Some("Player"));
    assert!(redeemed.tag.is_some());
    assert_eq!(redeemed.sealed, SEALED);
    // Half an hour from now and twelve hours from the password, which was just now.
    let between = i64::from(TOTAL_HOURS * 60 - IDLE_MINUTES) * 60;
    assert!((between - (redeemed.ends_at - redeemed.expires_at)).abs() < 30);
    assert_eq!(page.codes(identity).await, 0);
    assert_eq!(page.redeem(&code).await.err(), Some(Error::Rejected));
    assert!(page.stands(Session::Page(&first)).await);
    // The half is the page's alone, and the same as often as it asks.
    for _ in 0..2 {
        assert_eq!(page.store.page_half(&first).await.unwrap(), HALF);
    }
    for other in [&native, &cookie, &Token::generate().unwrap()] {
        assert_eq!(
            page.store.page_half(other).await.err(),
            Some(Error::Rejected)
        );
    }
    // Beside the installed client's and the website's, and one at a time.
    let second = page.signed_in(&cookie).await;
    assert!(!page.stands(Session::Page(&first)).await);
    assert!(page.stands(Session::Page(&second)).await);
    assert!(page.stands(Session::Native(&native)).await);
    assert!(page.stands(Session::Browser(&cookie)).await);
    for kind in ["native", "browser", "page"] {
        assert_eq!(page.sessions(identity, kind).await, 1, "{kind}");
    }
}

/// Not approved, another verifier, none, another origin, too late: refused alike,
/// and the code is gone.
async fn every_redeem_spends_the_code(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-spent").await;
    let fresh = Token::generate().unwrap();
    let waiting = page.start(&cookie).await.unwrap();
    assert_eq!(page.redeem(&waiting).await.err(), Some(Error::Rejected));
    assert_eq!(
        page.store
            .approve_page_code(&cookie, HERE, &waiting, &SEALED, false)
            .await,
        Err(Error::Rejected),
        "asked for before it was approved, it is never approved"
    );
    for (origin, challenge) in [
        (HERE, Some([0; 32])),
        (HERE, None),
        (THERE, Some(CHALLENGE)),
    ] {
        let code = page.approved(&cookie).await;
        assert_eq!(
            page.store
                .redeem_page_code(&code, origin, challenge.as_ref(), &fresh, &HALF)
                .await
                .err(),
            Some(Error::Rejected)
        );
        assert_eq!(page.redeem(&code).await.err(), Some(Error::Rejected));
    }
    let late = page.approved(&cookie).await;
    sql(
        page.operator,
        "UPDATE central_identity.page_codes SET created_at = created_at - interval '60 seconds',
             expires_at = expires_at - interval '60 seconds', proven_at = proven_at - interval '60 seconds'
         WHERE digest = $1",
        vec![late.digest().to_vec().into()],
    )
    .await;
    assert_eq!(page.redeem(&late).await.err(), Some(Error::Rejected));
    assert_eq!(page.codes(identity).await, 0);
    assert_eq!(page.sessions(identity, "page").await, 0, "none gave any");
}

/// The website's sign-out and a new password end a code that waits to be
/// redeemed.
async fn what_ends_a_code(page: &Page<'_>) {
    let (_, cookie) = page.player("page-signed-out").await;
    let code = page.approved(&cookie).await;
    page.store.logout(Session::Browser(&cookie)).await.unwrap();
    assert_eq!(page.redeem(&code).await.err(), Some(Error::Rejected));

    let (identity, cookie) = page.player("page-moved-on").await;
    for column in ["credential_revision", "vault_epoch"] {
        let code = page.approved(&cookie).await;
        let moved = |by: &str| {
            format!("UPDATE central_identity.accounts SET {column} = {column} {by} WHERE id = $1")
        };
        sql(page.operator, &moved("+ 1"), vec![id(identity)]).await;
        assert_eq!(page.redeem(&code).await.err(), Some(Error::Rejected));
        sql(page.operator, &moved("- 1"), vec![id(identity)]).await;
    }
    assert_eq!(page.sessions(identity, "page").await, 0);
}

/// The consent page signed the person in only to ask: the website's session ends
/// with the approval, and this one code outlives it.
async fn an_approval_may_end_the_website_s_session(page: &Page<'_>) {
    let approve = |cookie, origin, code| {
        page.store
            .approve_page_code(cookie, origin, code, &SEALED, true)
    };
    let (identity, cookie) = page.player("page-only-asked").await;
    let native = login(page.store, page.keys, identity).await;
    let (code, waiting) = (
        page.start(&cookie).await.unwrap(),
        page.start(&cookie).await.unwrap(),
    );
    assert_eq!(
        approve(&cookie, THERE, &code).await,
        Err(Error::Rejected),
        "refused, it ends nothing"
    );
    assert!(page.stands(Session::Browser(&cookie)).await);
    assert_eq!(approve(&cookie, HERE, &code).await, Ok(()));
    assert!(!page.stands(Session::Browser(&cookie)).await);
    assert_eq!(page.sessions(identity, "browser").await, 0);
    assert!(page.stands(Session::Native(&native)).await);
    assert_eq!(
        page.codes(identity).await,
        1,
        "what was not approved went with the session"
    );
    assert_eq!(page.redeem(&waiting).await.err(), Some(Error::Rejected));
    let (bearer, _) = page.redeem(&code).await.unwrap();
    assert!(page.stands(Session::Page(&bearer)).await);

    // Nor does it outlive what ends every code: a new password.
    let cookie = browser(page.store, identity).await;
    let code = page.start(&cookie).await.unwrap();
    approve(&cookie, HERE, &code).await.unwrap();
    let credential = page
        .store
        .password_credential(Session::Native(&native))
        .await
        .unwrap();
    let ((record, wrapped), next) = (upload(page.keys, identity), Token::generate().unwrap());
    page.store
        .change_password(
            Session::Native(&native),
            &credential,
            &record,
            &wrapped,
            Session::Native(&next),
        )
        .await
        .unwrap();
    assert_eq!(page.redeem(&code).await.err(), Some(Error::Rejected));
    assert_eq!(page.sessions(identity, "page").await, 0);
}

/// A code the website approved whose approval ended the website's session: nothing
/// but time, a new password and an administrator's sign-out ends it.
pub(super) async fn approved_code(store: &AccountStore, identity: Identity) -> Token {
    let cookie = browser(store, identity).await;
    let _ = store
        .set_key_check(Session::Browser(&cookie), &[7; 32])
        .await;
    let code = Token::generate().unwrap();
    store
        .start_page_code(&cookie, HERE, &code, &KEY, &CHALLENGE)
        .await
        .unwrap();
    store
        .approve_page_code(&cookie, HERE, &code, &SEALED, true)
        .await
        .unwrap();
    code
}

/// What `code` opens.
pub(super) async fn opened(store: &AccountStore, code: &Token) -> Result<Token, Error> {
    let page = Token::generate().unwrap();
    store
        .redeem_page_code(code, HERE, Some(&CHALLENGE), &page, &HALF)
        .await
        .map(|_| page)
}

/// Four redeems at once: one session, three refusals, nothing hangs.
async fn one_code_at_once_gives_one_session(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-race").await;
    let code = page.approved(&cookie).await;
    let (a, b, c, d) = tokio::join!(
        page.redeem(&code),
        page.redeem(&code),
        page.redeem(&code),
        page.redeem(&code),
    );
    let answers = [a, b, c, d].map(|answer| answer.map(|_| ()));
    assert_eq!(answers.iter().filter(|answer| answer.is_ok()).count(), 1);
    assert!(
        answers
            .iter()
            .all(|answer| matches!(answer, Ok(()) | Err(Error::Rejected)))
    );
    assert_eq!(page.sessions(identity, "page").await, 1);
}

/// The page's bearer finds no installed client's and no website's session, nor
/// theirs the page's, and a password sign-in never makes one.
async fn a_page_session_is_no_other_kind(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-kind").await;
    let native = login(page.store, page.keys, identity).await;
    let bearer = page.signed_in(&cookie).await;
    for wrong in [
        Session::Native(&bearer),
        Session::Browser(&bearer),
        Session::Page(&native),
        Session::Page(&cookie),
    ] {
        assert!(!page.stands(wrong).await);
        assert_eq!(
            page.store.session_status(wrong).await.err(),
            Some(Error::Rejected)
        );
        assert_eq!(
            page.store.document(wrong).await.err(),
            Some(Error::Rejected)
        );
    }
    let credential = page.store.credential(identity).await.unwrap().unwrap();
    assert_eq!(
        page.store
            .issue_session(&credential, Session::Page(&Token::generate().unwrap()))
            .await
            .err(),
        Some(Error::Rejected)
    );
    // What a client does, it does.
    let page_session = Session::Page(&bearer);
    let (revision, document) = page.store.document(page_session).await.unwrap();
    page.store
        .write_document(page_session, revision, &document)
        .await
        .unwrap();
    assert_eq!(
        page.store.document(&native).await.unwrap().0,
        revision + 1,
        "the same document"
    );
    page.store
        .confirm_restore(page_session, revision + 1)
        .await
        .unwrap();
    page.store
        .gateway_grant(
            page_session,
            &["official"],
            false,
            GatewayPurpose::Admit,
            [0x84; 16],
        )
        .await
        .unwrap();
}

/// Renewals reach half an hour ahead and never past twelve hours from the
/// password.
async fn its_time_counts_from_the_password(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-time").await;
    page.aged(identity, "9 minutes").await;
    let code = page.approved(&cookie).await;
    let (bearer, redeemed) = page.redeem(&code).await.unwrap();
    let proof = count(
        page.operator,
        "SELECT floor(extract(epoch FROM created_at))::bigint AS n
         FROM central_identity.sessions WHERE account_id = $1 AND kind = 'browser'",
        vec![id(identity)],
    )
    .await;
    assert!(
        (redeemed.ends_at - proof - i64::from(TOTAL_HOURS) * 3600).abs() <= 1,
        "from the password, not from the redeem"
    );
    // The page has been open for eleven and three quarter hours.
    let moved = |ago: &str| {
        format!(
            "UPDATE central_identity.sessions SET created_at = created_at - interval '{ago}',
                 proven_at = proven_at - interval '{ago}',
                 expires_at = pg_catalog.clock_timestamp() + interval '1 minute',
                 absolute_expires_at = absolute_expires_at - interval '{ago}'
             WHERE account_id = $1 AND kind = 'page'"
        )
    };
    sql(
        page.operator,
        &moved("11 hours 36 minutes"),
        vec![id(identity)],
    )
    .await;
    let renewed = page
        .store
        .renew_session(Session::Page(&bearer))
        .await
        .unwrap();
    assert!(
        (renewed - (redeemed.ends_at - (11 * 60 + 36) * 60)).abs() <= 1,
        "a renewal stops at the end"
    );
    sql(
        page.operator,
        "UPDATE central_identity.sessions
         SET expires_at = pg_catalog.clock_timestamp() - interval '1 second'
         WHERE account_id = $1 AND kind = 'page'",
        vec![id(identity)],
    )
    .await;
    assert!(
        page.store
            .renew_session(Session::Page(&bearer))
            .await
            .is_err(),
        "an idle one is over"
    );
    assert!(!page.stands(Session::Page(&bearer)).await);
}

/// An administrator's page session administers nothing: neither Central nor a
/// gateway.
async fn it_never_administers(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-admin").await;
    appoint_admin(page.operator, "page-admin").await.unwrap();
    let native = login(page.store, page.keys, identity).await;
    page.store.confirm_restore(&native, 1).await.unwrap();
    let bearer = page.signed_in(&cookie).await;
    let ask = |session, sid| {
        page.store
            .gateway_grant(session, &["official"], false, GatewayPurpose::Admin, sid)
    };
    ask(Session::Native(&native), [0x85; 16])
        .await
        .expect("the installed client's may");
    assert_eq!(
        ask(Session::Page(&bearer), [0x86; 16]).await.err(),
        Some(Error::Rejected)
    );
    // the administration's own fixture counts its administrators: this one goes
    sql(
        page.operator,
        "DELETE FROM central_identity.account_roles WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
}

/// Its own sign-out, the website's and the installed client's word, a new
/// password; and the website's sign-out leaves it.
async fn what_ends_a_page_session(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-ends").await;
    let native = login(page.store, page.keys, identity).await;

    let bearer = page.signed_in(&cookie).await;
    page.store.logout(Session::Page(&bearer)).await.unwrap();
    assert!(!page.stands(Session::Page(&bearer)).await);
    page.half_is_gone(identity, &bearer).await;
    assert!(page.stands(Session::Native(&native)).await);

    for asked_by in [Session::Browser(&cookie), Session::Native(&native)] {
        let bearer = page.signed_in(&cookie).await;
        let listed = page
            .store
            .owner_page_session(asked_by)
            .await
            .unwrap()
            .unwrap();
        assert!(!listed.current && listed.ends_at > listed.expires_at);
        let own = page
            .store
            .owner_page_session(Session::Page(&bearer))
            .await
            .unwrap();
        assert!(own.is_some_and(|own| own.current));
        assert_eq!(
            page.store.owner_sessions(asked_by).await.unwrap().len(),
            2,
            "an older client's list names only kinds it knows"
        );
        page.store
            .end_session_of(asked_by, SessionOf::Page)
            .await
            .unwrap();
        assert!(!page.stands(Session::Page(&bearer)).await);
        page.half_is_gone(identity, &bearer).await;
        assert!(
            page.store
                .owner_page_session(asked_by)
                .await
                .unwrap()
                .is_none()
        );
    }
    let bearer = page.signed_in(&cookie).await;
    assert_eq!(
        page.store
            .end_session_of(Session::Page(&bearer), SessionOf::Page)
            .await
            .err(),
        Some(Error::Rejected),
        "its own ends with a sign-out"
    );
    page.store.logout(Session::Browser(&cookie)).await.unwrap();
    assert!(
        page.stands(Session::Page(&bearer)).await,
        "the website's sign-out is the website's"
    );
    sql(
        page.operator,
        "UPDATE central_identity.accounts SET credential_revision = credential_revision + 1
         WHERE id = $1",
        vec![id(identity)],
    )
    .await;
    assert!(
        !page.stands(Session::Page(&bearer)).await,
        "it is worth nothing under another password"
    );
    assert_eq!(
        page.store.page_half(&bearer).await.err(),
        Some(Error::Rejected)
    );
}

/// The three that end every session of an account, each as the service does it:
/// the page session goes, and the half with it.
async fn a_new_password_a_reset_and_a_deletion_end_it(page: &Page<'_>) {
    let store = page.store;
    // A new password, set on the website.
    let (identity, cookie) = page.player("page-every-end").await;
    let bearer = page.signed_in(&cookie).await;
    let credential = store
        .password_credential(Session::Browser(&cookie))
        .await
        .unwrap();
    let ((record, wrapped), next) = (upload(page.keys, identity), Token::generate().unwrap());
    store
        .change_password(
            Session::Browser(&cookie),
            &credential,
            &record,
            &wrapped,
            Session::Browser(&next),
        )
        .await
        .unwrap();
    assert!(page.stands(Session::Browser(&next)).await);
    assert!(!page.stands(Session::Page(&bearer)).await);
    page.half_is_gone(identity, &bearer).await;

    // A reset with an administrator's code.
    let bearer = page.signed_in(&next).await;
    let (admin, admin_cookie) = page.player("page-resets").await;
    appoint_admin(page.operator, "page-resets").await.unwrap();
    let code = ResetCode::generate().unwrap().digest();
    store
        .issue_reset(&admin_cookie, identity.account, &code)
        .await
        .unwrap();
    assert!(
        page.stands(Session::Page(&bearer)).await,
        "a code alone ends nothing"
    );
    let (credential, _) = store
        .reset_credential("page-every-end", &code)
        .await
        .unwrap();
    let (record, wrapped) = upload(page.keys, identity);
    store
        .finish_reset(&credential, &code, &record, &wrapped, &ResetVault::Keep)
        .await
        .unwrap();
    assert!(!page.stands(Session::Page(&bearer)).await);
    page.half_is_gone(identity, &bearer).await;
    // the administration's own fixture counts its administrators: this one goes
    sql(
        page.operator,
        "DELETE FROM central_identity.account_roles WHERE account_id = $1",
        vec![id(admin)],
    )
    .await;

    // The account's deletion.
    let cookie = browser(store, identity).await;
    let bearer = page.signed_in(&cookie).await;
    let (credential, _) = store
        .deletion_start(Session::Browser(&cookie))
        .await
        .unwrap();
    store
        .delete_account(Session::Browser(&cookie), &credential)
        .await
        .unwrap();
    assert!(!page.stands(Session::Page(&bearer)).await);
    page.half_is_gone(identity, &bearer).await;
}

/// A session that ran out gives its half to nobody from that moment, and the
/// daily sweep deletes both; a live one stays.
async fn what_ran_out_is_deleted(page: &Page<'_>) {
    let (over, cookie) = page.player("page-ran-out").await;
    let ended = page.signed_in(&cookie).await;
    let (_, cookie) = page.player("page-runs").await;
    let live = page.signed_in(&cookie).await;
    sql(
        page.operator,
        "UPDATE central_identity.sessions SET created_at = created_at - interval '31 minutes',
             proven_at = proven_at - interval '31 minutes',
             expires_at = expires_at - interval '31 minutes'
         WHERE account_id = $1 AND kind = 'page'",
        vec![id(over)],
    )
    .await;
    assert_eq!(
        page.store.page_half(&ended).await.err(),
        Some(Error::Rejected)
    );
    assert_eq!(page.sessions(over, "page").await, 1);
    assert!(sweep(page.operator).await.unwrap().pages >= 1);
    assert_eq!(page.sessions(over, "page").await, 0);
    page.half_is_gone(over, &ended).await;
    assert_eq!(page.store.page_half(&live).await.unwrap(), HALF);
}

/// One socket, one kind, one origin, thirty seconds, and never past its session.
async fn a_ticket_opens_one_socket_once(page: &Page<'_>) {
    let (identity, cookie) = page.player("page-ticket").await;
    let native = login(page.store, page.keys, identity).await;
    page.store.confirm_restore(&native, 1).await.unwrap();
    let bearer = page.signed_in(&cookie).await;
    let ticket = async |page_token: &Token, socket, origin: &str| {
        let ticket = Token::generate().unwrap();
        page.store
            .issue_socket_ticket(page_token, socket, origin, &ticket)
            .await
            .map(|_| ticket)
    };
    let spend = async |ticket: &Token, socket, origin: &str| {
        page.store
            .redeem_socket_ticket(ticket, socket, origin)
            .await
    };
    for stranger in [&native, &cookie] {
        assert_eq!(
            ticket(stranger, PageSocket::Push, PUSH).await.err(),
            Some(Error::Rejected)
        );
    }
    let digest = Session::Page(&bearer).digest();
    let good = ticket(&bearer, PageSocket::Push, PUSH).await.unwrap();
    assert_eq!(spend(&good, PageSocket::Push, PUSH).await, Ok(digest));
    assert_eq!(
        spend(&good, PageSocket::Push, PUSH).await,
        Err(Error::Rejected),
        "once"
    );
    for (socket, origin) in [(PageSocket::Tower, PUSH), (PageSocket::Push, TOWER)] {
        let wrong = ticket(&bearer, PageSocket::Push, PUSH).await.unwrap();
        assert_eq!(spend(&wrong, socket, origin).await, Err(Error::Rejected));
        assert_eq!(
            spend(&wrong, PageSocket::Push, PUSH).await,
            Err(Error::Rejected),
            "shown at the wrong place, it is gone"
        );
    }
    // The Tower service gets the token it gets from an installed client.
    let access = ticket(&bearer, PageSocket::Tower, TOWER).await.unwrap();
    let fresh = Token::generate().unwrap();
    page.store
        .redeem_tower_ticket(&access, TOWER, &fresh)
        .await
        .unwrap();
    assert_eq!(
        page.store
            .tower_identity(&fresh, TOWER, None)
            .await
            .unwrap()
            .account,
        identity.account
    );
    let late = ticket(&bearer, PageSocket::Push, PUSH).await.unwrap();
    sql(
        page.operator,
        "UPDATE central_identity.socket_tickets SET created_at = created_at - interval '30 seconds',
             expires_at = expires_at - interval '30 seconds' WHERE digest = $1",
        vec![late.digest().to_vec().into()],
    )
    .await;
    assert_eq!(
        spend(&late, PageSocket::Push, PUSH).await,
        Err(Error::Rejected)
    );
    for _ in 0..SOCKET_TICKETS_PER_SESSION {
        ticket(&bearer, PageSocket::Push, PUSH).await.unwrap();
    }
    assert_eq!(
        ticket(&bearer, PageSocket::Push, PUSH).await.err(),
        Some(Error::Busy)
    );
    assert_eq!(page.tickets(&bearer).await, SOCKET_TICKETS_PER_SESSION);
    page.store.logout(Session::Page(&bearer)).await.unwrap();
    assert_eq!(page.tickets(&bearer).await, 0, "they go with the session");
    assert!(
        page.store
            .tower_identity(&fresh, TOWER, None)
            .await
            .is_err(),
        "and so does the Tower's token"
    );
}
