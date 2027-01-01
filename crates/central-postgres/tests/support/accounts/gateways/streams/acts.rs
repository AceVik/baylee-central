//! A token for one act of an administrator on one game: who gets one, which session and
//! which ranked match it names, and that a match's own players get none for it.
use super::super::super::revocation_race::one_behind_the_other;
use super::{
    AccountStore, Admin, Admit, DatabaseConnection, Error, ServerKeys, Token, account, approval,
    enroll, login, metadata, sid,
};
use central_api::wire::{GatewayOrder, OrderName};
use central_postgres::ORDERS_A_MINUTE;
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value, prelude::Uuid};

const OWN: &str = "http://127.0.0.1:29108";
const OTHER: &str = "http://127.0.0.1:29109";
const OFFICIAL: &str = "https://official-acts.example";
const ALIAS: &str = "https://official-acts-before.example";
const SET: [&str; 2] = [OFFICIAL, ALIAS];
/// A game that is no ranked match's.
const CASUAL: [u8; 16] = [
    1, 0x9a, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0xac, 0x75,
];
/// Every way a match can stand: before its game has an id, with a live lease and past
/// it, and after.
const STATES: [&str; 6] = [
    "reserved", "overdue", "playing", "expired", "finished", "void",
];

/// The accounts and gateways of these tests. Both gateways list the same two
/// administrators: one who plays ranked matches here and one who plays none.
struct Cast {
    owner: Token,
    owner_id: [u8; 16],
    judge: Token,
    judge_id: [u8; 16],
    player: Token,
    player_id: [u8; 16],
    guest: Token,
    guest_id: [u8; 16],
    own: [u8; 16],
    other: [u8; 16],
}

async fn gateway(
    store: &AccountStore,
    operator: &DatabaseConnection,
    owner: &Token,
    origin: &str,
) -> [u8; 16] {
    let gateway = store
        .register_gateway(
            owner,
            origin,
            &metadata(origin),
            &Token::generate().unwrap(),
            &Token::generate().unwrap(),
            true,
        )
        .await
        .unwrap();
    approval(operator, gateway, true).await;
    gateway
}

async fn operated(operator: &DatabaseConnection, sql: &str, values: Vec<Value>) {
    operator
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            values,
        ))
        .await
        .unwrap();
}

/// The match a token for an act on `game` would name.
async fn act(
    store: &AccountStore,
    session: &Token,
    set: &[&str],
    registered: bool,
    game: [u8; 16],
) -> Result<Option<[u8; 16]>, Error> {
    store
        .gateway_act_grant(session, set, registered, game)
        .await
        .map(|grant| grant.ranked_match)
}

/// A ranked match being played at `host` by these two: its id and its game's.
async fn ranked(
    operator: &DatabaseConnection,
    host: [u8; 16],
    origin: &str,
    players: [[u8; 16]; 2],
) -> ([u8; 16], [u8; 16]) {
    let row = operator
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO central_identity.ranked_matches(season_id, format, account_a, account_b,
                 commitment_a, commitment_b, claimed_a, claimed_b, deck_a, deck_b, host_id,
                 ranked_epoch, origin, state, game_id, start_fingerprint)
             SELECT s.id, 'standard', $1, $2, decode(repeat('00', 32), 'hex'),
                 decode(repeat('01', 32), 'hex'), true, true, '[]', '[]', $3, 0, $4, 'playing',
                 pg_catalog.uuidv7(), decode(repeat('02', 32), 'hex')
             FROM central_identity.ranked_seasons s ORDER BY s.starts_at DESC LIMIT 1
             RETURNING id, game_id",
            vec![
                Uuid::from_bytes(players[0]).into(),
                Uuid::from_bytes(players[1]).into(),
                Uuid::from_bytes(host).into(),
                origin.into(),
            ],
        ))
        .await
        .unwrap()
        .unwrap();
    let id = |column| row.try_get::<Uuid>("", column).unwrap().into_bytes();
    (id("id"), id("game_id"))
}

/// Bring the match to one of [`STATES`], which it goes through in their order. `game` is
/// its game's id, which it has from `playing` on.
async fn stands(operator: &DatabaseConnection, (matched, game): ([u8; 16], [u8; 16]), state: &str) {
    let change = match state {
        "reserved" => {
            "state = 'reserved', deck_a = NULL, deck_b = NULL,
             lease_until = pg_catalog.clock_timestamp() + interval '1 hour'"
        }
        "playing" => {
            "state = 'playing', deck_a = '[]', deck_b = '[]',
             lease_until = pg_catalog.clock_timestamp() + interval '1 hour'"
        }
        "overdue" | "expired" => "lease_until = pg_catalog.clock_timestamp() - interval '1 minute'",
        "finished" => {
            "state = 'finished', outcome = 1, deck_a = NULL, deck_b = NULL,
             finished_at = pg_catalog.clock_timestamp()"
        }
        "void" => {
            "state = 'void', outcome = NULL, deck_a = NULL, deck_b = NULL,
             finished_at = pg_catalog.clock_timestamp()"
        }
        _ => panic!("no such state: {state}"),
    };
    operated(
        operator,
        &format!(
            "UPDATE central_identity.ranked_matches SET {change},
                 game_id = CASE WHEN $2 THEN NULL ELSE $3::uuid END WHERE id = $1"
        ),
        vec![
            Uuid::from_bytes(matched).into(),
            unnamed(state).into(),
            Uuid::from_bytes(game).into(),
        ],
    )
    .await;
}

/// Whether a match's game has no id yet.
fn unnamed(state: &str) -> bool {
    matches!(state, "reserved" | "overdue")
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let (owner, owner_id) = account(store, keys, "act-owner").await;
    let (judge, judge_id) = account(store, keys, "act-judge").await;
    let (player, player_id) = account(store, keys, "act-player").await;
    let (guest, guest_id) = account(store, keys, "act-guest").await;
    let own = gateway(store, operator, &owner, OWN).await;
    let other = gateway(store, operator, &owner, OTHER).await;
    for gateway in [own, other] {
        store
            .set_gateway_admins(&owner, gateway, 1, &[judge_id, player_id])
            .await
            .unwrap();
    }
    let cast = Cast {
        owner,
        owner_id,
        judge,
        judge_id,
        player,
        player_id,
        guest,
        guest_id,
        own,
        other,
    };
    an_act_names_the_session_that_administers(store, operator, &cast).await;
    a_player_gets_none_for_their_own_match(store, operator, &cast).await;
    a_match_is_its_hosts_alone(store, operator, &cast).await;
    the_official_gateway_asks_for_centrals_role(store, operator, &cast).await;
    the_right_is_asked_for_each_act(store, operator, &cast).await;
    a_grant_beside_a_removal_is_seen_or_waits(store, operator, &cast).await;
    a_sign_in_beside_a_removal_waits(store, operator, keys, &cast).await;
    an_origin_registered_anew_has_no_old_match(store, operator, &cast).await;
    operator
        .execute_unprepared(
            "DELETE FROM central_identity.ranked_matches
             WHERE commitment_a = decode(repeat('00', 32), 'hex') AND ranked_epoch = 0
             AND account_a IN (SELECT id FROM central_identity.accounts
                 WHERE legacy_id LIKE 'act-%')",
        )
        .await
        .unwrap();
    // The session's end is the end of every act.
    let before = store.last_revocation(OTHER).await.unwrap();
    store.logout(&cast.judge).await.unwrap();
    assert_eq!(
        act(store, &cast.judge, &[OTHER], true, CASUAL).await,
        Err(Error::Rejected)
    );
    let page = store.revocation_page(OTHER, before).await.unwrap();
    assert_eq!(page.sids, vec![sid(0x72)], "what its acts named");
    for session in [cast.owner, cast.player, cast.guest] {
        store.logout(&session).await.unwrap();
    }
}

/// The right is the `admin` token's, and so is the `sid`: none is made for an act.
async fn an_act_names_the_session_that_administers(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
) {
    // Neither owning the gateway nor playing there administers it, and a bearer nobody
    // issued is nobody.
    let nobody = Token::generate().unwrap();
    for session in [&cast.owner, &cast.guest, &nobody] {
        assert_eq!(
            act(store, session, &[OWN], true, CASUAL).await,
            Err(Error::Rejected)
        );
    }
    // An administrator, but with no session there that administers: not even one that plays.
    let playing = store
        .gateway_grant(&cast.judge, &[OWN], true, Admit, sid(0x70))
        .await
        .unwrap();
    assert_eq!(
        act(store, &cast.judge, &[OWN], true, CASUAL).await,
        Err(Error::Rejected)
    );
    let mut administering = Vec::new();
    for (session, origin, fresh) in [
        (&cast.judge, OWN, 0x71),
        (&cast.judge, OTHER, 0x72),
        (&cast.player, OWN, 0x73),
        (&cast.player, OTHER, 0x74),
    ] {
        administering.push(
            store
                .gateway_grant(session, &[origin], true, Admin, sid(fresh))
                .await
                .unwrap(),
        );
    }
    let held = || async {
        let row = operator
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT count(*) AS held FROM central_identity.gateway_sids",
            ))
            .await
            .unwrap()
            .unwrap();
        row.try_get::<i64>("", "held").unwrap()
    };
    let before = held().await;
    for _ in 0..2 {
        let grant = store
            .gateway_act_grant(&cast.judge, &[OWN], true, CASUAL)
            .await
            .unwrap();
        assert_eq!(grant.sid, administering[0].sid);
        assert_ne!(grant.sid, playing.sid);
        assert_eq!(grant.account, cast.judge_id);
        assert_eq!(grant.cap, administering[0].cap);
        assert_eq!(grant.ranked_match, None);
    }
    assert_eq!(held().await, before, "nothing is recorded for an act");
    // Another gateway: another session there, and none where Central knows nobody, nor
    // where the asker is no administrator of Central's.
    let elsewhere = store
        .gateway_act_grant(&cast.judge, &[OTHER], true, CASUAL)
        .await
        .unwrap();
    assert_eq!(elsewhere.sid, sid(0x72));
    for (origin, registered) in [("https://nobody.example", true), (OWN, false)] {
        assert_eq!(
            act(store, &cast.judge, &[origin], registered, CASUAL).await,
            Err(Error::Rejected)
        );
    }
    // A game is named by a UUIDv7 or not at all.
    let mut random = CASUAL;
    random[6] = 0x40;
    let mut variant = CASUAL;
    variant[8] = 0xc0;
    for game in [[0; 16], random, variant] {
        assert_eq!(
            act(store, &cast.judge, &[OWN], true, game).await,
            Err(Error::Rejected)
        );
    }
}

/// On either side of the table, in every state and whatever the lease: the player is
/// refused for that game, and for no other once the match is over. The administrator who
/// is no player of it gets the match named.
async fn a_player_gets_none_for_their_own_match(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
) {
    for players in [
        [cast.player_id, cast.guest_id],
        [cast.guest_id, cast.player_id],
    ] {
        let (matched, game) = ranked(operator, cast.own, OWN, players).await;
        for state in STATES {
            stands(operator, (matched, game), state).await;
            for origin in [OWN, OTHER] {
                assert_eq!(
                    act(store, &cast.player, &[origin], true, game).await,
                    Err(Error::Conflict),
                    "{state} at {origin}"
                );
            }
            assert_eq!(
                act(store, &cast.player, &[OWN], true, CASUAL).await,
                if state == "playing" || unnamed(state) {
                    Err(Error::Conflict)
                } else {
                    Ok(None)
                },
                "another game while theirs is {state}"
            );
            assert_eq!(
                act(store, &cast.judge, &[OWN], true, game).await,
                Ok((!unnamed(state)).then_some(matched)),
                "{state}"
            );
            assert_eq!(
                act(store, &cast.judge, &[OWN], true, CASUAL).await,
                Ok(None),
                "a game that is no ranked match's, {state}"
            );
        }
        // The other player administers nothing, here or elsewhere.
        assert_eq!(
            act(store, &cast.guest, &[OWN], true, game).await,
            Err(Error::Rejected)
        );
    }
}

/// A match is named to the gateway that runs it. Its standby and its former host are
/// answered like any other gateway, until and once the match is handed over.
async fn a_match_is_its_hosts_alone(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
) {
    let (matched, game) = ranked(operator, cast.own, OWN, [cast.player_id, cast.guest_id]).await;
    stands(operator, (matched, game), "expired").await;
    operated(
        operator,
        "INSERT INTO central_identity.ranked_replicas(match_id, compatibility, standby_id,
             standby_epoch) VALUES ($1, decode(repeat('03', 32), 'hex'), $2, 0)",
        vec![
            Uuid::from_bytes(matched).into(),
            Uuid::from_bytes(cast.other).into(),
        ],
    )
    .await;
    let hosted = |host: [u8; 16], origin: &'static str| {
        operated(
            operator,
            "UPDATE central_identity.ranked_matches SET host_id = $2, origin = $3 WHERE id = $1",
            vec![
                Uuid::from_bytes(matched).into(),
                Uuid::from_bytes(host).into(),
                origin.into(),
            ],
        )
    };
    // (host, origin) as the match has them, and what each of the two gateways is told.
    for (host, origin, at_own, at_other) in [
        (cast.own, OWN, Ok(Some(matched)), Err(Error::Conflict)),
        (cast.other, OTHER, Err(Error::Conflict), Ok(Some(matched))),
        // A host and an origin that are not one gateway's are nobody's.
        (cast.own, OTHER, Err(Error::Conflict), Err(Error::Conflict)),
        (cast.other, OWN, Err(Error::Conflict), Err(Error::Conflict)),
    ] {
        hosted(host, origin).await;
        assert_eq!(act(store, &cast.judge, &[OWN], true, game).await, at_own);
        assert_eq!(
            act(store, &cast.judge, &[OTHER], true, game).await,
            at_other
        );
        for origin in [OWN, OTHER] {
            assert_eq!(
                act(store, &cast.player, &[origin], true, game).await,
                Err(Error::Conflict)
            );
        }
    }
}

/// The official gateway answers at several origins and keeps no list: Central's role is
/// what is asked for, and a match of any of its origins is its own.
async fn the_official_gateway_asks_for_centrals_role(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
) {
    let row = operator
        .query_one_raw(Statement::from_string(
            DbBackend::Postgres,
            format!(
                "INSERT INTO central_identity.gateways (official, origin, name, version, website)
                 VALUES (true, '{OFFICIAL}', 'Synthetic', '0', '{OFFICIAL}/') RETURNING id"
            ),
        ))
        .await
        .unwrap()
        .unwrap();
    let official = row.try_get::<Uuid>("", "id").unwrap().into_bytes();
    approval(operator, official, true).await;
    assert_eq!(
        act(store, &cast.judge, &SET, false, CASUAL).await,
        Err(Error::Rejected)
    );
    for (name, session, fresh) in [
        ("act-judge", &cast.judge, 0x75),
        ("act-player", &cast.player, 0x76),
    ] {
        central_postgres::appoint_admin(operator, name)
            .await
            .unwrap();
        assert_eq!(
            act(store, session, &SET, false, CASUAL).await,
            Err(Error::Rejected),
            "no session administers there yet"
        );
        store
            .gateway_grant(session, &SET, false, Admin, sid(fresh))
            .await
            .unwrap();
    }
    let grant = store
        .gateway_act_grant(&cast.judge, &SET, false, CASUAL)
        .await
        .unwrap();
    assert_eq!((grant.sid, grant.ranked_match), (sid(0x75), None));
    orders_leave_a_line(store, operator, cast, official).await;
    let (matched, game) = ranked(
        operator,
        official,
        OFFICIAL,
        [cast.guest_id, cast.player_id],
    )
    .await;
    stands(operator, (matched, game), "finished").await;
    for origin in SET {
        operated(
            operator,
            "UPDATE central_identity.ranked_matches SET origin = $2 WHERE id = $1",
            vec![Uuid::from_bytes(matched).into(), origin.into()],
        )
        .await;
        assert_eq!(
            act(store, &cast.judge, &SET, false, game).await,
            Ok(Some(matched)),
            "{origin}"
        );
        assert_eq!(
            act(store, &cast.player, &SET, false, game).await,
            Err(Error::Conflict)
        );
        assert_eq!(
            act(store, &cast.judge, &[OWN], true, game).await,
            Err(Error::Conflict),
            "a registered gateway does not run it"
        );
    }
    // The role is asked for at each act, not remembered with the session.
    operator
        .execute_unprepared(
            "DELETE FROM central_identity.account_roles WHERE account_id IN (
                 SELECT id FROM central_identity.accounts
                 WHERE legacy_id IN ('act-judge', 'act-player'))",
        )
        .await
        .unwrap();
    assert_eq!(
        act(store, &cast.judge, &SET, false, game).await,
        Err(Error::Rejected)
    );
    // Gone again, for the fixtures after this one.
    operator
        .execute_unprepared("DELETE FROM central_identity.gateways WHERE official")
        .await
        .unwrap();
}

/// The audit's lines of orders signed for the official gateway: who, where and what.
async fn lines(operator: &DatabaseConnection) -> Vec<(Uuid, Option<Uuid>, bool, String)> {
    operator
        .query_all_raw(Statement::from_string(
            DbBackend::Postgres,
            "SELECT actor_account, gateway_id, account_id IS NULL AS nobody, detail::text AS detail
             FROM central_identity.audit_events WHERE action = 'gateway.order_signed'
             ORDER BY id",
        ))
        .await
        .unwrap()
        .iter()
        .map(|row| {
            (
                row.try_get("", "actor_account").unwrap(),
                row.try_get("", "gateway_id").unwrap(),
                row.try_get("", "nobody").unwrap(),
                row.try_get("", "detail").unwrap(),
            )
        })
        .collect()
}

async fn player_orders(store: &AccountStore, operator: &DatabaseConnection, cast: &Cast) -> usize {
    let account = cast.guest_id;
    let orders = [
        GatewayOrder::SignOutPlayer { account },
        GatewayOrder::TellPlayer {
            account,
            text: "example message".into(),
        },
        GatewayOrder::PlanMaintenance {
            begins_at: 1_900_000_000,
            minutes: 20,
            ends_games: false,
            text: "example message".into(),
        },
        GatewayOrder::PlanMaintenance {
            begins_at: 1_900_000_000,
            minutes: 20,
            ends_games: true,
            text: "example message".into(),
        },
        GatewayOrder::DropPlan { plan: account },
        GatewayOrder::SetSignIn {
            mode: central_api::wire::SignInMode::Central,
        },
        GatewayOrder::DeletePlayer { account },
        GatewayOrder::StopGame { game: CASUAL },
    ];
    let stranger = Token::generate().unwrap();
    let before = lines(operator).await.len();
    for order in &orders {
        for caller in [&cast.guest, &stranger] {
            assert!(matches!(
                store.gateway_order_grant(caller, &SET, false, order).await,
                Err(Error::Rejected)
            ));
        }
        if order.fresh() {
            assert!(
                store
                    .gateway_order_grant(&cast.judge, &SET, false, order)
                    .await
                    .unwrap()
                    .is_none()
            );
        }
    }
    assert_eq!(lines(operator).await.len(), before);
    operated(
        operator,
        "UPDATE central_identity.sessions SET proven_at=NULL WHERE account_id=$1",
        vec![Uuid::from_bytes(cast.judge_id).into()],
    )
    .await;
    for order in &orders {
        assert!(
            store
                .gateway_order_grant(&cast.judge, &SET, false, order)
                .await
                .unwrap()
                .is_some()
        );
        let events = lines(operator).await;
        let detail = &events.last().unwrap().3;
        assert!(
            !detail.contains("example message")
                && !detail.contains("account")
                && !detail.contains("text")
        );
        assert!(detail.contains("order"));
    }
    assert_eq!(lines(operator).await.len(), before + orders.len());
    orders.len()
}

/// An order for the official gateway is signed with its line in the audit, or not at all.
/// Nothing that changes nothing has one, nor an act on a game, nor an order for a
/// registered gateway.
async fn orders_leave_a_line(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
    official: [u8; 16],
) {
    let limit = GatewayOrder::SetLimit {
        limit: OrderName::new("tables").unwrap(),
        to: 40,
    };
    let ban = GatewayOrder::Ban {
        account: cast.guest_id,
    };
    let signed = |session, set, registered, order| async move {
        store
            .gateway_order_grant(session, set, registered, order)
            .await
            .map(|grant| grant.is_some())
    };
    assert_eq!(signed(&cast.judge, &SET[..], false, &limit).await, Ok(true));
    assert_eq!(signed(&cast.judge, &SET[..], false, &ban).await, Ok(true));
    let (judge, official) = (Uuid::from_bytes(cast.judge_id), Uuid::from_bytes(official));
    let expected = [
        r#"{"to": 40, "limit": "tables", "order": "set_limit"}"#,
        r#"{"order": "ban"}"#,
    ]
    .map(|detail| (judge, Some(official), true, detail.to_owned()));
    assert_eq!(lines(operator).await, expected);

    let look = GatewayOrder::LookForUpdate {};
    assert_eq!(signed(&cast.judge, &SET[..], false, &look).await, Ok(true));
    act(store, &cast.judge, &SET, false, CASUAL).await.unwrap();
    assert_eq!(signed(&cast.judge, &[OWN], true, &limit).await, Ok(true));
    for (session, set, registered) in [
        (&cast.guest, &SET[..], false),
        (&cast.owner, &[OWN][..], true),
        (&cast.judge, &["https://nobody.example"][..], true),
    ] {
        let refused = signed(session, set, registered, &limit).await;
        assert_eq!(refused, Err(Error::Rejected));
    }
    let of = || vec![judge.into()];
    operated(
        operator,
        "UPDATE central_identity.sessions
         SET proven_at = pg_catalog.clock_timestamp() - interval '31 minutes'
         WHERE account_id = $1",
        of(),
    )
    .await;
    assert_eq!(
        signed(&cast.judge, &SET[..], false, &limit).await,
        Ok(false)
    );
    assert_eq!(
        signed(&cast.guest, &SET[..], false, &limit).await,
        Err(Error::Rejected)
    );
    assert_eq!(lines(operator).await, expected, "none of these");

    let more = player_orders(store, operator, cast).await;
    // Past the bound nothing is signed, and nothing more is written.
    let announce = GatewayOrder::Announce {};
    let most = usize::try_from(ORDERS_A_MINUTE).unwrap();
    for _ in expected.len() + more..most {
        assert_eq!(
            signed(&cast.judge, &SET[..], false, &announce).await,
            Ok(true)
        );
    }
    assert_eq!(
        signed(&cast.judge, &SET[..], false, &announce).await,
        Err(Error::Busy)
    );
    assert_eq!(lines(operator).await.len(), most);
    for sql in [
        "DELETE FROM central_identity.audit_events
         WHERE action = 'gateway.order_signed' AND actor_account = $1",
        "UPDATE central_identity.sessions SET proven_at = NULL WHERE account_id = $1",
    ] {
        operated(operator, sql, of()).await;
    }
}

/// Whoever leaves the list gets no act, and the `sid` their acts named is revoked. Back on
/// it they administer from a session of its own, never from the one that ended.
async fn the_right_is_asked_for_each_act(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
) {
    let before = store.last_revocation(OWN).await.unwrap();
    store
        .set_gateway_admins(&cast.owner, cast.own, 2, &[cast.player_id])
        .await
        .unwrap();
    assert_eq!(
        act(store, &cast.judge, &[OWN], true, CASUAL).await,
        Err(Error::Rejected)
    );
    let page = store.revocation_page(OWN, before).await.unwrap();
    assert_eq!(page.sids, vec![sid(0x71)]);
    assert_eq!(
        act(store, &cast.judge, &[OTHER], true, CASUAL).await,
        Ok(None),
        "another gateway's list is its own"
    );
    store
        .set_gateway_admins(&cast.owner, cast.own, 3, &[cast.player_id, cast.judge_id])
        .await
        .unwrap();
    assert_eq!(
        act(store, &cast.judge, &[OWN], true, CASUAL).await,
        Err(Error::Rejected),
        "an act revives no session"
    );
    store
        .gateway_grant(&cast.judge, &[OWN], true, Admin, sid(0x77))
        .await
        .unwrap();
    let grant = store
        .gateway_act_grant(&cast.judge, &[OWN], true, CASUAL)
        .await
        .unwrap();
    assert_eq!(grant.sid, sid(0x77));
    // A gateway an administrator of Central disabled takes no act.
    approval(operator, cast.own, false).await;
    assert_eq!(
        act(store, &cast.judge, &[OWN], true, CASUAL).await,
        Err(Error::Rejected)
    );
    approval(operator, cast.own, true).await;
}

/// The end of a right and a token for it, begun together: whichever is first, nothing
/// that says the right is left, and the gateway hears of what there was.
async fn a_grant_beside_a_removal_is_seen_or_waits(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
) {
    let list = |revision, people: Vec<[u8; 16]>| async move {
        store
            .set_gateway_admins(&cast.owner, cast.own, revision, &people)
            .await
    };
    let admin = |fresh| async move {
        store
            .gateway_grant(&cast.judge, &[OWN], true, Admin, sid(fresh))
            .await
            .map(|grant| grant.sid)
    };
    // The removal first: the grant waits for it and finds the new list.
    let before = store.last_revocation(OWN).await.unwrap();
    let (removed, (granted, acted)) =
        one_behind_the_other(operator, OWN, list(4, vec![cast.player_id]), async {
            tokio::join!(admin(0x78), act(store, &cast.judge, &[OWN], true, CASUAL))
        })
        .await;
    assert_eq!(removed, Ok(5));
    assert_eq!(granted, Err(Error::Rejected));
    assert_eq!(acted, Err(Error::Rejected));
    let page = store.revocation_page(OWN, before).await.unwrap();
    assert_eq!(page.sids, vec![sid(0x77)]);

    // The grant first: the removal waits for it and ends the `sid` it made.
    list(5, vec![cast.player_id, cast.judge_id]).await.unwrap();
    let before = store.last_revocation(OWN).await.unwrap();
    let (granted, removed) =
        one_behind_the_other(operator, OWN, admin(0x79), list(6, vec![cast.player_id])).await;
    assert_eq!(granted, Ok(sid(0x79)));
    assert_eq!(removed, Ok(7));
    let page = store.revocation_page(OWN, before).await.unwrap();
    assert_eq!(page.sids, vec![sid(0x79)]);
    assert_eq!(admin(0x7a).await, Err(Error::Rejected));

    // The owner takes themself off the list, under the session that administers.
    list(7, vec![cast.owner_id]).await.unwrap();
    let before = store.last_revocation(OWN).await.unwrap();
    store
        .gateway_grant(&cast.owner, &[OWN], true, Admin, sid(0x7b))
        .await
        .unwrap();
    list(8, vec![cast.player_id, cast.judge_id]).await.unwrap();
    let page = store.revocation_page(OWN, before).await.unwrap();
    assert_eq!(page.sids, vec![sid(0x7b)]);
    admin(0x7c).await.unwrap();
}

/// Somebody on the list who has no session signs in beside their removal: the sign-in
/// waits for it, and the new session finds the new list.
async fn a_sign_in_beside_a_removal_waits(
    store: &AccountStore,
    operator: &DatabaseConnection,
    keys: &ServerKeys,
    cast: &Cast,
) {
    let away = enroll(store, keys, "act-away", "act-away").await;
    let session = login(store, keys, away).await;
    store.confirm_restore(&session, 1).await.unwrap();
    store.close_legacy("act-away", away).await.unwrap();
    store.logout(&session).await.unwrap();
    let list = |revision, people: Vec<[u8; 16]>| async move {
        store
            .set_gateway_admins(&cast.owner, cast.own, revision, &people)
            .await
    };
    list(9, vec![cast.judge_id, away.account]).await.unwrap();
    let before = store.last_revocation(OWN).await.unwrap();
    let (removed, granted) = one_behind_the_other(
        operator,
        OWN,
        list(10, vec![cast.player_id]),
        Box::pin(async {
            let session = login(store, keys, away).await;
            store
                .gateway_grant(&session, &[OWN], true, Admin, sid(0x7d))
                .await
                .map(|grant| grant.sid)
        }),
    )
    .await;
    assert_eq!(removed, Ok(11));
    assert_eq!(granted, Err(Error::Rejected));
    let page = store.revocation_page(OWN, before).await.unwrap();
    assert_eq!(page.sids, vec![sid(0x7c)]);
    list(11, vec![cast.player_id, cast.judge_id]).await.unwrap();
    store
        .gateway_grant(&cast.judge, &[OWN], true, Admin, sid(0x7e))
        .await
        .unwrap();
}

/// An origin whose gateway was deleted can be registered again. The new gateway did not
/// run the old one's matches.
async fn an_origin_registered_anew_has_no_old_match(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cast: &Cast,
) {
    let (matched, game) = ranked(operator, cast.own, OWN, [cast.player_id, cast.guest_id]).await;
    stands(operator, (matched, game), "finished").await;
    assert_eq!(
        act(store, &cast.judge, &[OWN], true, game).await,
        Ok(Some(matched))
    );
    operated(
        operator,
        "UPDATE central_identity.gateways SET deleted_at = pg_catalog.clock_timestamp()
         WHERE id = $1",
        vec![Uuid::from_bytes(cast.own).into()],
    )
    .await;
    let anew = gateway(store, operator, &cast.owner, OWN).await;
    store
        .set_gateway_admins(&cast.owner, anew, 1, &[cast.judge_id])
        .await
        .unwrap();
    assert_eq!(
        act(store, &cast.judge, &[OWN], true, CASUAL).await,
        Ok(None)
    );
    assert_eq!(
        act(store, &cast.judge, &[OWN], true, game).await,
        Err(Error::Conflict)
    );
    // Gone altogether, for the fixtures after this one, which count every row.
    operated(
        operator,
        "DELETE FROM central_identity.gateways WHERE id = $1",
        vec![Uuid::from_bytes(cast.own).into()],
    )
    .await;
}
