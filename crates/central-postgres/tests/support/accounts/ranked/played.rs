//! What the official gateway is told of a person's own finished matches: by
//! the session it was shown, its own matches alone, and nothing to others.
use super::{
    AccountStore, DatabaseConnection, Error, HostRequest, HostResponse, Official, Registered,
    ServerKeys, Token, enroll, login,
};
use central_api::{
    ranked::{self as api, PLAYED_PAGE, PlayedMatch, ai::AiKind},
    wire::GatewayPurpose,
};
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value, prelude::Uuid};

mod public;

const HOST: &str = "https://ranked-played.example";
/// Another address of the same gateway, as it has since it moved.
const ALIAS: &str = "https://ranked-played-alias.example";

async fn sql(db: &DatabaseConnection, text: &str, values: Vec<Value>) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        text,
        values,
    ))
    .await
    .unwrap();
}

async fn made(db: &DatabaseConnection, text: &str, values: Vec<Value>) -> Uuid {
    db.query_one_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        text,
        values,
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "made")
    .unwrap()
}

/// How many rows of any of Central's tables hold a session's id.
pub(super) async fn rows_naming(db: &DatabaseConnection, sid: [u8; 16]) -> i64 {
    db.query_one_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "SELECT sum((xpath('/row/n/text()', query_to_xml(format(
             'SELECT count(*) AS n FROM %I.%I t WHERE strpos(t::text, %L) > 0',
             schemaname, tablename, encode($1, 'hex')), false, true, '')))[1]::text::bigint)::bigint AS rows
         FROM pg_tables WHERE schemaname='central_identity'",
        vec![sid.to_vec().into()],
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "rows")
    .unwrap()
}

type Answer = (Vec<PlayedMatch>, bool);

async fn ask(
    store: &AccountStore,
    sid: [u8; 16],
    before: Option<api::Id>,
) -> Result<Answer, Error> {
    let request = HostRequest::Played {
        proof: api::SeatProof::from_bytes(sid),
        before,
    };
    match store.ranked_host(Official(HOST), request).await? {
        HostResponse::Played { matches, more } => Ok((matches, more)),
        _ => panic!("the played matches answer the question"),
    }
}

/// A finished match with `seats` at `host`, by its game.
async fn finished(db: &DatabaseConnection, season: Uuid, host: Uuid, seats: [Uuid; 2]) -> api::Id {
    made(
        db,
        "INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,
           claimed_a,claimed_b,start_fingerprint,host_id,ranked_epoch,origin,state,game_id,outcome,finished_at)
         SELECT $1,'standard',$2,$3,$4,$4,true,true,$4,g.id,0,g.origin,'finished',pg_catalog.uuidv7(),1,now()
         FROM central_identity.gateways g WHERE g.id=$5 RETURNING game_id AS made",
        vec![
            season.into(),
            seats[0].into(),
            seats[1].into(),
            vec![0x11u8; 32].into(),
            host.into(),
        ],
    )
    .await
    .into_bytes()
}

/// Matches that are never named: one still played, one that came to nothing.
async fn unfinished(db: &DatabaseConnection, season: Uuid, host: Uuid, seats: [Uuid; 2]) {
    for (state, over) in [("playing", false), ("void", true)] {
        sql(
            db,
            "INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,
               claimed_a,claimed_b,deck_a,deck_b,start_fingerprint,host_id,ranked_epoch,origin,state,game_id,finished_at)
             SELECT $1,'standard',$2,$3,$4,$4,true,true,CASE WHEN $7 THEN NULL ELSE '[]'::jsonb END,
               CASE WHEN $7 THEN NULL ELSE '[]'::jsonb END,$4,g.id,0,g.origin,$6,
               pg_catalog.uuidv7(),CASE WHEN $7 THEN now() END
             FROM central_identity.gateways g WHERE g.id=$5",
            vec![
                season.into(),
                seats[0].into(),
                seats[1].into(),
                vec![0x11u8; 32].into(),
                host.into(),
                state.into(),
                over.into(),
            ],
        )
        .await;
    }
}

struct Person {
    account: Uuid,
    session: Token,
    sid: [u8; 16],
}

/// Signed in at the official gateway through its other address: the grant is
/// one for the gateway, whichever address the client knows.
async fn person(store: &AccountStore, keys: &ServerKeys, name: &str, nth: u8) -> Person {
    // Not one byte sixteen times over: other fixtures' keys look like that.
    let mut sid = *b"replay list of #";
    sid[15] = nth;
    let identity = enroll(store, keys, name, name).await;
    let session = login(store, keys, identity).await;
    store.confirm_restore(&session, 1).await.unwrap();
    store.close_legacy(name, identity).await.unwrap();
    let grant = store
        .gateway_grant(&session, &[HOST, ALIAS], false, GatewayPurpose::Admit, sid)
        .await
        .unwrap();
    Person {
        account: Uuid::from_bytes(identity.account),
        session,
        sid: grant.sid,
    }
}

pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    elsewhere: api::Id,
    foreign: &Token,
) {
    let host = made(
        db,
        "INSERT INTO central_identity.gateways (official,origin,name,version,website)
         VALUES (true,$1,'Synthetic official host','1',$1||'/') RETURNING id AS made",
        vec![HOST.into()],
    )
    .await;
    super::verify(db, host.into_bytes(), true).await;
    let season = made(
        db,
        "INSERT INTO central_identity.ranked_seasons(starts_at,ends_at,name)
         VALUES ('2005-01-01 UTC','2006-01-01 UTC','Played era') RETURNING id AS made",
        vec![],
    )
    .await;
    let me = person(store, keys, "played-one", 0xa1).await;
    let rival = person(store, keys, "played-two", 0xa2).await;
    let third = person(store, keys, "played-three", 0xa3).await;

    let first = finished(db, season, host, [me.account, rival.account]).await;
    let second = finished(db, season, host, [rival.account, me.account]).await;
    unfinished(db, season, host, [me.account, rival.account]).await;
    // One another host ran: it is not this host's to name.
    finished(
        db,
        season,
        Uuid::from_bytes(elsewhere),
        [me.account, rival.account],
    )
    .await;

    let held = rows_naming(db, me.sid).await;
    own_matches_alone(store, [&me, &rival, &third], [first, second]).await;
    assert_eq!(held, 1, "the session's own row");
    assert_eq!(rows_naming(db, me.sid).await, held, "asking writes nothing");
    only_the_official_host_and_a_home_session(store, db, host, foreign, &me).await;
    public::visibility(
        store,
        db,
        season,
        [&me, &rival, &third],
        [first, second],
        foreign,
    )
    .await;
    an_ai_is_named_as_one(store, db, &me, &rival).await;
    pages(store, db, season, host, [&me, &rival], second).await;
    an_ended_session_has_none(store, db, [&me, &rival]).await;
    public::pages(store, db, season, &me, [first, second]).await;
    names_after_signout(store, db, &me).await;

    for person in [&me, &rival, &third] {
        sql(
            db,
            "DELETE FROM central_identity.accounts WHERE id=$1",
            vec![person.account.into()],
        )
        .await;
    }
    sql(
        db,
        "DELETE FROM central_identity.gateways WHERE id=$1",
        vec![host.into()],
    )
    .await;
}

/// Each player is told both games, newest first, with their own seat and the
/// other's name; somebody who played neither is told nothing.
async fn own_matches_alone(
    store: &AccountStore,
    [me, rival, third]: [&Person; 3],
    [first, second]: [api::Id; 2],
) {
    for (person, seats) in [(me, [1, 0]), (rival, [0, 1])] {
        let (matches, more) = ask(store, person.sid, None).await.unwrap();
        assert!(!more);
        assert_eq!(
            matches.iter().map(|m| (m.game, m.seat)).collect::<Vec<_>>(),
            [(second, seats[0]), (first, seats[1])]
        );
    }
    assert_eq!(
        ask(store, third.sid, None).await.unwrap(),
        (Vec::new(), false)
    );
    let (older, more) = ask(store, me.sid, Some(second)).await.unwrap();
    assert_eq!(
        (older.iter().map(|m| m.game).collect::<Vec<_>>(), more),
        (vec![first], false)
    );
}

async fn only_the_official_host_and_a_home_session(
    store: &AccountStore,
    db: &DatabaseConnection,
    host: Uuid,
    foreign: &Token,
    me: &Person,
) {
    let request = HostRequest::Played {
        proof: api::SeatProof::from_bytes(me.sid),
        before: None,
    };
    assert_eq!(
        store.ranked_host(Registered(foreign), request).await,
        Err(Error::Rejected),
        "a registered host asks for nobody"
    );
    let none = (Vec::new(), false);
    assert_eq!(ask(store, [0xaf; 16], None).await.unwrap(), none);
    // An administrator's session at the same gateway is no home session.
    let purpose = |purpose: &'static str| {
        sql(
            db,
            "UPDATE central_identity.gateway_sids SET purpose=$2 WHERE sid=$1",
            vec![me.sid.to_vec().into(), purpose.into()],
        )
    };
    purpose("admin").await;
    assert_eq!(ask(store, me.sid, None).await.unwrap(), none);
    purpose("admit").await;
    // A browser's play session there is one, at this gateway alone.
    sql(
        db,
        "INSERT INTO central_identity.play_sessions(sid,account_id,credential_revision,gateway_id,stream,audience,
           proven_at,expires_at)
         SELECT $1,a.id,a.credential_revision,$3,$4,$4,now()-interval '1 minute',now()+interval '1 hour'
         FROM central_identity.accounts a WHERE a.id=$2",
        vec![
            vec![0xa9u8; 16].into(),
            me.account.into(),
            host.into(),
            HOST.into(),
        ],
    )
    .await;
    assert_eq!(ask(store, [0xa9; 16], None).await.unwrap().0.len(), 2);
    sql(
        db,
        "DELETE FROM central_identity.play_sessions WHERE account_id=$1",
        vec![me.account.into()],
    )
    .await;
    assert_eq!(ask(store, [0xa9; 16], None).await.unwrap(), none);
}

async fn an_ai_is_named_as_one(
    store: &AccountStore,
    db: &DatabaseConnection,
    me: &Person,
    rival: &Person,
) {
    let (people, _) = ask(store, me.sid, None).await.unwrap();
    assert!(people.iter().all(|m| m.opponent.ai.is_none()));
    sql(
        db,
        "INSERT INTO central_identity.ai_players(account_id,kind,profile,label,daily_games)
         VALUES ($1,'model','model:synthetic','Synthetic',1)",
        vec![rival.account.into()],
    )
    .await;
    let (matches, _) = ask(store, me.sid, None).await.unwrap();
    assert_eq!(matches.len(), 2);
    assert!(matches.iter().all(|m| m.opponent.ai == Some(AiKind::Model)));
    public::ai(store).await;
    sql(
        db,
        "DELETE FROM central_identity.ai_players WHERE account_id=$1",
        vec![rival.account.into()],
    )
    .await;
}

/// More than one answer holds: every match once, newest first.
async fn pages(
    store: &AccountStore,
    db: &DatabaseConnection,
    season: Uuid,
    host: Uuid,
    [me, rival]: [&Person; 2],
    newest_so_far: api::Id,
) {
    sql(
        db,
        "INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,
           claimed_a,claimed_b,start_fingerprint,host_id,ranked_epoch,origin,state,game_id,outcome,finished_at)
         SELECT $1,'standard',$2,$3,$4,$4,true,true,$4,$5,0,$6,'finished',pg_catalog.uuidv7(),0,now()
         FROM generate_series(1,$7)",
        vec![
            season.into(),
            rival.account.into(),
            me.account.into(),
            vec![0x11u8; 32].into(),
            host.into(),
            HOST.into(),
            i32::try_from(PLAYED_PAGE).unwrap().into(),
        ],
    )
    .await;
    let (newest, more) = ask(store, me.sid, None).await.unwrap();
    assert_eq!((newest.len(), more), (PLAYED_PAGE, true));
    assert!(newest.windows(2).all(|pair| pair[0].game > pair[1].game));
    let last = newest.last().unwrap().game;
    assert!(last > newest_so_far);
    let (rest, more) = ask(store, me.sid, Some(last)).await.unwrap();
    assert_eq!((rest.len(), more), (2, false));
    assert_eq!(rest[0].game, newest_so_far);
}

// A finished game still establishes this host's connection to a public player.
async fn names_after_signout(store: &AccountStore, db: &DatabaseConnection, me: &Person) {
    sql(
        db,
        "UPDATE central_identity.accounts SET display_name='SyntheticSeat',display_name_at=now(),
        tag=654321,public_profile=true WHERE id=$1",
        vec![me.account.into()],
    )
    .await;
    let ids = [me.account.into_bytes()];
    let names = store
        .gateway_players(None, &[HOST.into(), ALIAS.into()], &ids)
        .await
        .unwrap();
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].account, ids[0]);
    assert!(
        store
            .gateway_players(None, &["https://absent.example".into()], &ids)
            .await
            .unwrap()
            .is_empty()
    );
    sql(
        db,
        "UPDATE central_identity.accounts SET public_profile=false WHERE id=$1",
        vec![me.account.into()],
    )
    .await;
    assert!(
        store
            .gateway_players(None, &[HOST.into()], &ids)
            .await
            .unwrap()
            .is_empty()
    );
}

/// The answer ends with the session: signed out, or run out.
async fn an_ended_session_has_none(
    store: &AccountStore,
    db: &DatabaseConnection,
    [me, rival]: [&Person; 2],
) {
    for person in [me, rival] {
        assert_ne!(ask(store, person.sid, None).await.unwrap().0.len(), 0);
    }
    store.logout(&me.session).await.unwrap();
    sql(
        db,
        "UPDATE central_identity.sessions
         SET created_at=created_at-interval '1 hour',
             expires_at=pg_catalog.clock_timestamp()-interval '1 second'
         WHERE digest=$1",
        vec![rival.session.digest().to_vec().into()],
    )
    .await;
    for person in [me, rival] {
        assert_eq!(
            ask(store, person.sid, None).await.unwrap(),
            (Vec::new(), false)
        );
    }
}
