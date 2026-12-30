//! A browser's sign-in at a gateway (migration 000072, `docs/accounts/pairing.md`
//! §"Signing in at a gateway from the browser"): which gateways take part, what a
//! code is good for and how it ends, who may renew and end a play session, and that
//! every end reaches the gateway as a numbered revocation. `ends.rs` holds the ends,
//! `races.rs` what happens at once.
use super::{
    AccountStore, Error, Identity, ServerKeys, Token,
    deletion::{count, id, moved, sql},
    enroll, login,
    profiles::{browser, registration},
    terms::{texts, version},
};
use central_postgres::{PLAY_CODES_PER_ACCOUNT, PlayAt, PlayGrant, Session, sweep};
use sea_orm::{ConnectionTrait, DatabaseConnection, prelude::Uuid};

mod ends;
mod races;

/// Two approved gateways and one that waits, none official.
const ONE: &str = "https://play-one.invalid";
const TWO: &str = "https://play-two.invalid";
const PENDING: &str = "https://play-pending.invalid";
/// The official gateway's origins, canonical first.
const OFFICIAL: [&str; 2] = ["https://official-play.invalid", "https://old-play.invalid"];

/// A verifier's challenge, as the page makes it.
const CHALLENGE: [u8; 32] = [0x5c; 32];

/// A gateway's origins as the service hands them to the store.
struct Origins {
    set: Vec<String>,
    official: bool,
}

impl Origins {
    fn of(origin: &str) -> Self {
        Self {
            set: vec![origin.to_owned()],
            official: false,
        }
    }

    fn official() -> Self {
        Self {
            set: OFFICIAL.map(str::to_owned).to_vec(),
            official: true,
        }
    }

    fn at(&self) -> PlayAt<'_> {
        PlayAt {
            origins: &self.set,
            official: self.official,
        }
    }
}

fn sid() -> [u8; 16] {
    Token::generate().unwrap().digest()[..16]
        .try_into()
        .unwrap()
}

/// The store with what most of these tests need of it.
struct Play<'a> {
    store: &'a AccountStore,
    operator: &'a DatabaseConnection,
    keys: &'a ServerKeys,
    one: Origins,
    two: Origins,
}

impl Play<'_> {
    /// A registered account signed in on the website, which never ran the client.
    async fn player(&self, name: &str) -> (Identity, Token) {
        let identity = registration(self.store, self.keys, name, Some("Player")).await;
        (identity, browser(self.store, identity).await)
    }

    async fn code(&self, cookie: &Token, at: &Origins) -> Token {
        let code = Token::generate().unwrap();
        self.store
            .approve_play(cookie, at.at(), None, &CHALLENGE, &code)
            .await
            .unwrap();
        code
    }

    async fn redeem(&self, at: &Origins, code: &Token) -> Result<PlayGrant, Error> {
        self.store
            .redeem_play(at.at(), code, Some(&CHALLENGE), None, sid())
            .await
    }

    /// A play session of `cookie` at `at`.
    async fn begin(&self, cookie: &Token, at: &Origins) -> [u8; 16] {
        let code = self.code(cookie, at).await;
        self.redeem(at, &code).await.unwrap().grant.sid
    }

    async fn refresh(&self, at: &Origins, sid: [u8; 16]) -> Result<PlayGrant, Error> {
        self.store.refresh_play(at.at(), sid, None).await
    }

    /// The gateway's revocations after `after`, as it reads them.
    async fn revoked(&self, at: &Origins, after: u64) -> Vec<[u8; 16]> {
        self.store
            .revocation_page(&at.set[0], after)
            .await
            .unwrap()
            .sids
    }

    async fn last(&self, at: &Origins) -> u64 {
        self.store.last_revocation(&at.set[0]).await.unwrap()
    }

    /// Codes and play sessions of `identity`.
    async fn held(&self, identity: Identity) -> (i64, i64) {
        let of = |table: &'static str| {
            count(
                self.operator,
                match table {
                    "codes" => {
                        "SELECT count(*) AS n FROM central_identity.play_codes WHERE account_id = $1"
                    }
                    _ => {
                        "SELECT count(*) AS n FROM central_identity.play_sessions WHERE account_id = $1"
                    }
                },
                vec![id(identity)],
            )
        };
        (of("codes").await, of("sessions").await)
    }

    /// Move a website session's password sign-in `ago` into the past, keeping it live.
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
}

fn refused<T>(answer: Result<T, Error>) -> Option<Error> {
    answer.err()
}

/// Register `origin` for the website session's account on the website, with a live
/// `sso` token, approved unless `pending`.
async fn gateway(
    store: &AccountStore,
    operator: &DatabaseConnection,
    owner: &Token,
    origin: &str,
    pending: bool,
) -> [u8; 16] {
    let gateway = store
        .add_gateway(owner, origin, "A gateway", false)
        .await
        .unwrap();
    store
        .create_gateway_token(
            owner,
            gateway,
            "Main",
            central_api::owner::GatewayScopes {
                sso: true,
                listing: false,
                ranked: false,
            },
            30,
            &Token::generate().unwrap(),
        )
        .await
        .unwrap();
    if !pending {
        approve(operator, gateway, true).await;
    }
    gateway
}

/// As an administrator's decision writes it.
async fn approve(operator: &DatabaseConnection, gateway: [u8; 16], enabled: bool) {
    sql(
        operator,
        "INSERT INTO central_identity.gateway_approvals (gateway_id, enabled) VALUES ($1, $2)
         ON CONFLICT (gateway_id) DO UPDATE SET enabled = EXCLUDED.enabled",
        vec![Uuid::from_bytes(gateway).into(), enabled.into()],
    )
    .await;
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let (_, owner) = {
        let identity = registration(store, keys, "play-owner", None).await;
        (identity, browser(store, identity).await)
    };
    let first = gateway(store, operator, &owner, ONE, false).await;
    let second = gateway(store, operator, &owner, TWO, false).await;
    let pending = gateway(store, operator, &owner, PENDING, true).await;
    let play = Play {
        store,
        operator,
        keys,
        one: Origins::of(ONE),
        two: Origins::of(TWO),
    };
    only_approved_gateways_are_targets(&play, first, pending).await;
    the_accounts_that_may_play(&play).await;
    a_code_gives_one_session(&play).await;
    a_code_is_spent_by_every_redeem(&play).await;
    a_code_lasts_a_minute_and_few_are_open(&play).await;
    twelve_hours_count_from_the_password(&play).await;
    terms_stand_before_both(&play).await;
    the_official_gateway_answers_for_its_old_address(&play).await;
    one_gateway_never_reaches_another_s(&play).await;
    only_digests_are_kept(&play).await;
    ends::run(&play, first, second).await;
    races::run(&play, first).await;
}

/// Every origin that is not a registered, approved and enabled gateway able to sign
/// players in is refused with the same word, at the question and at the approval.
async fn only_approved_gateways_are_targets(play: &Play<'_>, first: [u8; 16], pending: [u8; 16]) {
    let (identity, cookie) = play.player("play-target").await;
    let target = play
        .store
        .play_target(&cookie, play.one.at())
        .await
        .unwrap();
    assert_eq!(
        (target.origin.as_str(), target.name.as_str()),
        (ONE, "A gateway")
    );
    assert!(target.terms_accepted, "none published");
    // Its version is the one its heartbeat named, not the one it was registered with.
    assert_eq!(target.version, None);
    let beat = async |version: &str, seen: &str| {
        sql(
            play.operator,
            &format!("UPDATE central_identity.gateways SET version = $2, last_seen = {seen} WHERE origin = $1"),
            vec![ONE.into(), version.into()],
        )
        .await;
        let target = play.store.play_target(&cookie, play.one.at()).await;
        target.unwrap().version
    };
    let named = beat("0.5.5-beta.o1", "pg_catalog.clock_timestamp()").await;
    assert_eq!(named.as_deref(), Some("0.5.5-beta.o1"));
    assert_eq!(beat("1", "NULL").await, None);
    let refuse = async |at: &Origins, why: &str| {
        assert_eq!(
            refused(play.store.play_target(&cookie, at.at()).await),
            Some(Error::Rejected),
            "{why}"
        );
        let code = Token::generate().unwrap();
        assert_eq!(
            refused(
                play.store
                    .approve_play(&cookie, at.at(), None, &CHALLENGE, &code)
                    .await
            ),
            Some(Error::Rejected),
            "{why}"
        );
    };
    refuse(&Origins::of(PENDING), "waits for approval").await;
    refuse(
        &Origins::of("https://nobody.invalid"),
        "registered by nobody",
    )
    .await;
    refuse(
        &Origins::of("https://play-one.invalid/"),
        "another spelling",
    )
    .await;
    refuse(&Origins::of("HTTPS://PLAY-ONE.INVALID"), "another case").await;
    // The official gateway is a row of its own; a registered one is never taken for it.
    refuse(&Origins::official(), "the official gateway is not listed").await;
    let posing = Origins {
        set: vec![ONE.to_owned()],
        official: true,
    };
    refuse(&posing, "a registered gateway is not the official one").await;
    approve(play.operator, first, false).await;
    refuse(&play.one, "disabled").await;
    approve(play.operator, first, true).await;
    // Approved, and nothing with which it could redeem.
    approve(play.operator, pending, true).await;
    play.store
        .play_target(&cookie, Origins::of(PENDING).at())
        .await
        .unwrap();
    sql(
        play.operator,
        "UPDATE central_identity.gateway_tokens SET revoked_at = pg_catalog.clock_timestamp()
         WHERE gateway_id = $1",
        vec![Uuid::from_bytes(pending).into()],
    )
    .await;
    refuse(&Origins::of(PENDING), "no live token signs players in").await;
    sql(
        play.operator,
        "DELETE FROM central_identity.gateway_approvals WHERE gateway_id = $1",
        vec![Uuid::from_bytes(pending).into()],
    )
    .await;
    assert_eq!(
        play.held(identity).await,
        (0, 0),
        "a refusal stores nothing"
    );
}

/// A website session of an account that can sign in and whose move is over. One that
/// never ran the client plays too.
async fn the_accounts_that_may_play(play: &Play<'_>) {
    let one = play.one.at();
    // A native bearer is no website session, nor is a made-up cookie.
    let open = enroll(play.store, play.keys, "play-open", "play-open").await;
    let native = login(play.store, play.keys, open).await;
    let unfinished = browser(play.store, open).await;
    for session in [&native, &Token::generate().unwrap(), &unfinished] {
        assert_eq!(
            refused(play.store.play_target(session, one).await),
            Some(Error::Rejected)
        );
        assert_eq!(
            refused(
                play.store
                    .approve_play(session, one, None, &CHALLENGE, &Token::generate().unwrap())
                    .await
            ),
            Some(Error::Rejected)
        );
    }
    // The same account once its move is closed.
    play.store.confirm_restore(&native, 1).await.unwrap();
    play.store.close_legacy("play-open", open).await.unwrap();
    play.begin(&unfinished, &play.one).await;
    // A website session past its end approves nothing.
    sql(
        play.operator,
        "UPDATE central_identity.sessions SET created_at = created_at - interval '1 hour',
             expires_at = pg_catalog.clock_timestamp() - interval '1 second'
         WHERE account_id = $1 AND kind = 'browser'",
        vec![id(open)],
    )
    .await;
    assert_eq!(
        refused(play.store.play_target(&unfinished, one).await),
        Some(Error::Rejected)
    );
}

/// The whole way: a code, a play session of an ordinary gateway token's facts, and
/// renewals of the same `sid`.
async fn a_code_gives_one_session(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-once").await;
    let code = Token::generate().unwrap();
    let (origin, ends) = play
        .store
        .approve_play(&cookie, play.one.at(), None, &CHALLENGE, &code)
        .await
        .unwrap();
    let now = count(
        play.operator,
        "SELECT floor(extract(epoch FROM pg_catalog.clock_timestamp()))::bigint AS n",
        vec![],
    )
    .await;
    assert_eq!(origin, ONE, "the registry's");
    assert!((now + 57..=now + 60).contains(&ends), "60 seconds");
    let fresh = sid();
    let begun = play
        .store
        .redeem_play(play.one.at(), &code, Some(&CHALLENGE), None, fresh)
        .await
        .unwrap();
    assert_eq!(begun.audience, ONE);
    assert_eq!(begun.grant.sid, fresh);
    assert_eq!(begun.grant.account, identity.account);
    assert_eq!(begun.grant.display_name.as_deref(), Some("Player"));
    assert!(begun.grant.tag.is_some());
    assert!(begun.grant.legacy_id.is_none() && begun.grant.ranked_match.is_none());
    let cap = now + 12 * 3600;
    assert!((cap - 30..=cap).contains(&begun.grant.cap), "12 hours");
    // Once.
    assert_eq!(
        refused(play.redeem(&play.one, &code).await),
        Some(Error::Rejected)
    );
    // Renewed: the same session, the same end, 30 minutes from now.
    sql(
        play.operator,
        "UPDATE central_identity.play_sessions SET expires_at = pg_catalog.clock_timestamp() + interval '1 minute'
         WHERE sid = $1",
        vec![fresh.to_vec().into()],
    )
    .await;
    let renewed = play.refresh(&play.one, fresh).await.unwrap();
    assert_eq!(
        (renewed.grant.sid, renewed.grant.cap),
        (fresh, begun.grant.cap)
    );
    assert_eq!(renewed.audience, ONE);
    assert_eq!(
        count(
            play.operator,
            "SELECT count(*) AS n FROM central_identity.play_sessions WHERE sid = $1
             AND expires_at > pg_catalog.clock_timestamp() + interval '29 minutes'",
            vec![fresh.to_vec().into()],
        )
        .await,
        1
    );
    // The client's session is another matter: neither ends the other.
    let credential = play.store.credential(identity).await.unwrap().unwrap();
    let client = Token::generate().unwrap();
    play.store
        .issue_session(&credential, &client)
        .await
        .unwrap();
    play.refresh(&play.one, fresh).await.unwrap();
    play.store.logout(&client).await.unwrap();
    play.refresh(&play.one, fresh).await.unwrap();
    // A second approval replaces it, and the gateway learns that.
    let before = play.last(&play.one).await;
    let second = play.begin(&cookie, &play.one).await;
    assert_eq!(play.revoked(&play.one, before).await, [fresh]);
    assert_eq!(
        refused(play.refresh(&play.one, fresh).await),
        Some(Error::Rejected)
    );
    play.refresh(&play.one, second).await.unwrap();
    assert_eq!(play.held(identity).await, (0, 1));
    // Not renewed for 30 minutes, it lapses.
    sql(
        play.operator,
        "UPDATE central_identity.play_sessions SET created_at = created_at - interval '31 minutes',
             proven_at = proven_at - interval '31 minutes', expires_at = pg_catalog.clock_timestamp() - interval '1 second'
         WHERE sid = $1",
        vec![second.to_vec().into()],
    )
    .await;
    assert_eq!(
        refused(play.refresh(&play.one, second).await),
        Some(Error::Rejected)
    );
    // The sweep takes it, and the gateway hears of that too.
    let before = play.last(&play.one).await;
    assert!(sweep(play.operator).await.unwrap().plays >= 1);
    assert_eq!(play.revoked(&play.one, before).await, [second]);
}

/// The first redeem that names a code deletes it, whatever else is wrong.
async fn a_code_is_spent_by_every_redeem(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-spent").await;
    for (why, at, challenge) in [
        ("another verifier", &play.one, Some([0x5d; 32])),
        ("a malformed verifier", &play.one, None),
        ("another gateway", &play.two, Some(CHALLENGE)),
    ] {
        let code = play.code(&cookie, &play.one).await;
        assert_eq!(
            refused(
                play.store
                    .redeem_play(at.at(), &code, challenge.as_ref(), None, sid())
                    .await
            ),
            Some(Error::Rejected),
            "{why}"
        );
        assert_eq!(
            play.held(identity).await,
            (0, 0),
            "{why}: gone, and no session"
        );
        assert_eq!(
            refused(play.redeem(&play.one, &code).await),
            Some(Error::Rejected),
            "{why}: the right redeem comes too late"
        );
    }
    // A code nobody was given changes nothing.
    let held = play.code(&cookie, &play.one).await;
    assert_eq!(
        refused(play.redeem(&play.one, &Token::generate().unwrap()).await),
        Some(Error::Rejected)
    );
    assert_eq!(play.held(identity).await, (1, 0));
    play.redeem(&play.one, &held).await.unwrap();
}

async fn a_code_lasts_a_minute_and_few_are_open(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-minute").await;
    let late = play.code(&cookie, &play.one).await;
    let age = async |seconds: u8| {
        sql(
            play.operator,
            &format!(
                "UPDATE central_identity.play_codes SET created_at = created_at - interval '{seconds} seconds',
                     proven_at = proven_at - interval '{seconds} seconds',
                     expires_at = expires_at - interval '{seconds} seconds' WHERE account_id = $1"
            ),
            vec![id(identity)],
        )
        .await;
    };
    age(61).await;
    assert_eq!(
        refused(play.redeem(&play.one, &late).await),
        Some(Error::Rejected),
        "61 seconds old"
    );
    assert_eq!(play.held(identity).await, (0, 0));
    for _ in 0..PLAY_CODES_PER_ACCOUNT {
        play.code(&cookie, &play.one).await;
    }
    assert_eq!(
        refused(
            play.store
                .approve_play(
                    &cookie,
                    play.two.at(),
                    None,
                    &CHALLENGE,
                    &Token::generate().unwrap()
                )
                .await
        ),
        Some(Error::Busy),
        "whichever gateway"
    );
    // Those past their end count no more: the next approval deletes them.
    age(61).await;
    play.code(&cookie, &play.two).await;
    assert_eq!(play.held(identity).await, (1, 0));
    // The table itself holds the 60 seconds.
    assert!(
        play.operator
            .execute_unprepared(
                "UPDATE central_identity.play_codes SET expires_at = created_at + interval '61 seconds'"
            )
            .await
            .is_err()
    );
}

/// The 12 hours count from the password on the website, whenever the code was made.
async fn twelve_hours_count_from_the_password(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-hours").await;
    play.aged(identity, "11 hours 50 minutes").await;
    let code = play.code(&cookie, &play.one).await;
    let begun = play.redeem(&play.one, &code).await.unwrap();
    let left = count(
        play.operator,
        "SELECT floor(extract(epoch FROM expires_at - pg_catalog.clock_timestamp()))::bigint AS n
         FROM central_identity.play_sessions WHERE sid = $1",
        vec![begun.grant.sid.to_vec().into()],
    )
    .await;
    assert!(
        (590..=600).contains(&left),
        "ten minutes, not thirty: {left}"
    );
    play.refresh(&play.one, begun.grant.sid).await.unwrap();
    // Older, and no code is made: the page asks for the password again.
    let waiting = play.code(&cookie, &play.two).await;
    play.aged(identity, "10 minutes").await;
    assert_eq!(
        refused(
            play.store
                .approve_play(
                    &cookie,
                    play.one.at(),
                    None,
                    &CHALLENGE,
                    &Token::generate().unwrap()
                )
                .await
        ),
        Some(Error::Conflict)
    );
    // A code made just before carries the old proof, and gives no session of an
    // empty time.
    sql(
        play.operator,
        "UPDATE central_identity.play_codes SET proven_at = proven_at - interval '10 minutes' WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
    assert_eq!(
        refused(play.redeem(&play.two, &waiting).await),
        Some(Error::Rejected)
    );
    assert!(
        play.operator
            .execute_unprepared(
                "UPDATE central_identity.play_sessions SET expires_at = proven_at + interval '12 hours 1 second'"
            )
            .await
            .is_err(),
        "the table holds the 12 hours"
    );
}

/// The gateway's open terms stand before a code, Central's before a session and
/// before every renewal.
async fn terms_stand_before_both(play: &Play<'_>) {
    let (_, cookie) = play.player("play-terms").await;
    let published = texts("Play terms");
    let current = version("play-1", &published);
    play.store
        .publish_gateway_terms(TWO, &current, &published)
        .await
        .unwrap();
    let approve = async || {
        let code = Token::generate().unwrap();
        play.store
            .approve_play(&cookie, play.two.at(), None, &CHALLENGE, &code)
            .await
            .map(|_| code)
    };
    assert!(
        !play
            .store
            .play_target(&cookie, play.two.at())
            .await
            .unwrap()
            .terms_accepted
    );
    assert_eq!(refused(approve().await), Some(Error::TermsRequired));
    play.store
        .accept_gateway_terms(Session::Browser(&cookie), TWO, &current)
        .await
        .unwrap();
    let code = approve().await.unwrap();
    // Central's, as they changed between the code and the redeem.
    let central = version("central-play", &published);
    assert_eq!(
        refused(
            play.store
                .redeem_play(
                    play.two.at(),
                    &code,
                    Some(&CHALLENGE),
                    Some(&central),
                    sid()
                )
                .await
        ),
        Some(Error::TermsRequired)
    );
    assert_eq!(
        refused(play.redeem(&play.two, &code).await),
        Some(Error::Rejected),
        "spent all the same"
    );
    let code = approve().await.unwrap();
    let begun = play.redeem(&play.two, &code).await.unwrap();
    assert_eq!(
        begun.grant.terms.as_ref(),
        Some(&current),
        "the token says which of its terms the account accepted"
    );
    assert_eq!(
        refused(
            play.store
                .refresh_play(play.two.at(), begun.grant.sid, Some(&central))
                .await
        ),
        Some(Error::TermsRequired)
    );
    play.store
        .accept_central_terms(Session::Browser(&cookie), &central)
        .await
        .unwrap();
    play.store
        .refresh_play(play.two.at(), begun.grant.sid, Some(&central))
        .await
        .unwrap();
    // None in force again for the players that follow.
    sql(
        play.operator,
        "DELETE FROM central_identity.gateway_terms WHERE audience = $1",
        vec![TWO.into()],
    )
    .await;
}

/// The official gateway, by either address: one row, one stream, and the spelling
/// asked for in the token. Only its token names a moved account's old id.
async fn the_official_gateway_answers_for_its_old_address(play: &Play<'_>) {
    sql(
        play.operator,
        "INSERT INTO central_identity.gateways (official, origin, name, version, website)
         VALUES (true, $1, 'Official', '0', $1 || '/')",
        vec![OFFICIAL[0].into()],
    )
    .await;
    sql(
        play.operator,
        "INSERT INTO central_identity.gateway_approvals (gateway_id, enabled)
         SELECT id, true FROM central_identity.gateways WHERE official",
        vec![],
    )
    .await;
    let official = Origins::official();
    let (identity, _) = moved(play.store, play.keys, "play-moved").await;
    let cookie = browser(play.store, identity).await;
    let code = Token::generate().unwrap();
    let (origin, _) = play
        .store
        .approve_play(&cookie, official.at(), Some(OFFICIAL[1]), &CHALLENGE, &code)
        .await
        .unwrap();
    assert_eq!(origin, OFFICIAL[1]);
    let begun = play.redeem(&official, &code).await.unwrap();
    assert_eq!(begun.audience, OFFICIAL[1]);
    assert_eq!(begun.grant.legacy_id.as_deref(), Some("play-moved"));
    assert_eq!(
        play.refresh(&official, begun.grant.sid)
            .await
            .unwrap()
            .audience,
        OFFICIAL[1]
    );
    // A registered gateway learns no old id, and its credential nothing of this one.
    let elsewhere = play.begin(&cookie, &play.one).await;
    let other = play.refresh(&play.one, elsewhere).await.unwrap();
    assert_eq!(other.grant.legacy_id, None);
    assert_eq!(
        refused(play.refresh(&play.one, begun.grant.sid).await),
        Some(Error::Rejected)
    );
    let before = play.last(&official).await;
    sql(
        play.operator,
        "DELETE FROM central_identity.gateways WHERE official",
        vec![],
    )
    .await;
    assert_eq!(
        play.revoked(&official, before).await,
        [begun.grant.sid],
        "under the canonical origin, whatever address the page used"
    );
}

/// A gateway renews and ends its own play sessions and no other's, and is told
/// nothing of them.
async fn one_gateway_never_reaches_another_s(play: &Play<'_>) {
    let (_, cookie) = play.player("play-apart").await;
    let held = play.begin(&cookie, &play.one).await;
    assert_eq!(
        refused(play.refresh(&play.two, held).await),
        Some(Error::Rejected)
    );
    let (one, two) = (play.last(&play.one).await, play.last(&play.two).await);
    // The end is `Done` whoever asks about whatever. It only reads: a transaction that
    // writes or locks a row takes the next transaction number, and none was taken. (The
    // server's own analysis may take one meanwhile, so one quiet round of a few proves it;
    // an end that wrote would take one in each.)
    let next = async || {
        count(
            play.operator,
            "SELECT pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text::bigint AS n",
            vec![],
        )
        .await
    };
    let mut quiet = false;
    for _ in 0..5 {
        let before = next().await;
        for named in [held, sid()] {
            play.store.end_play(play.two.at(), named).await.unwrap();
        }
        play.store.end_play(play.one.at(), sid()).await.unwrap();
        quiet |= next().await == before;
    }
    assert!(
        quiet,
        "an end of a session that is not there writes nothing"
    );
    assert_eq!(
        (play.last(&play.one).await, play.last(&play.two).await),
        (one, two)
    );
    play.refresh(&play.one, held).await.unwrap();
    // A gateway that is not approved gets no answer to any of the three, so it never
    // offers the sign-in.
    let pending = Origins::of(PENDING);
    assert_eq!(
        refused(play.store.end_play(pending.at(), sid()).await),
        Some(Error::Rejected)
    );
    assert_eq!(
        refused(play.refresh(&pending, held).await),
        Some(Error::Rejected)
    );
    // Its own end, and again.
    play.store.end_play(play.one.at(), held).await.unwrap();
    assert_eq!(play.revoked(&play.one, one).await, [held]);
    play.store.end_play(play.one.at(), held).await.unwrap();
    assert_eq!(play.last(&play.one).await, one + 1, "ended once");
}

/// The database holds a code's digest and nothing that could be presented: no code,
/// no verifier, in no column of either table, and no word of either in the audit.
async fn only_digests_are_kept(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-digest").await;
    let code = play.code(&cookie, &play.one).await;
    let dumped = count(
        play.operator,
        "SELECT (SELECT count(*) FROM central_identity.play_codes c
             WHERE strpos(to_jsonb(c)::text, encode($1, 'hex')) > 0)
           + (SELECT count(*) FROM central_identity.audit_events e
             WHERE strpos(to_jsonb(e)::text, encode($1, 'hex')) > 0) AS n",
        vec![code.to_secret_bytes().to_vec().into()],
    )
    .await;
    assert_eq!(dumped, 0);
    assert_eq!(
        count(
            play.operator,
            "SELECT count(*) AS n FROM central_identity.play_codes WHERE digest = $1",
            vec![code.digest().to_vec().into()],
        )
        .await,
        1
    );
    play.redeem(&play.one, &code).await.unwrap();
    // What the account page reads names a session by an id of its own.
    let listed = play
        .store
        .owner_play_sessions(Session::Browser(&cookie))
        .await
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].origin.as_str(), listed[0].official),
        (ONE, false)
    );
    assert_eq!(
        count(
            play.operator,
            "SELECT count(*) AS n FROM central_identity.play_sessions WHERE account_id = $1 AND sid = $2",
            vec![id(identity), listed[0].id.to_vec().into()],
        )
        .await,
        0,
        "not by its sid"
    );
}
