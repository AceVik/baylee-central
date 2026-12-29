//! Real native control plane, browser administration, PostgreSQL, and a
//! loopback HTTP gateway fixture. Seed only the already-assigned AI table
//! (the matchmaking suites separately cover how the ledger creates one).
use super::super::push::{ranked_cookie_refused, ranked_ticket};
use super::{
    AdminAnswer, AdminRequest, AiKind, DatabaseConnection, DbBackend, Desk, GatewayMetadata, Http,
    Response, Runtime, Statement, Uuid, ai_runner_session, bot_account, operated,
};
use central_api::{
    Error,
    ranked::{
        self as api,
        replica::{
            Fence, SeatRequest, SeatResponse,
            relay::{Call, Reply, Secret},
        },
    },
    terms::TermsSubject,
};
use central_client::Session;
use sea_orm::ConnectionTrait;

pub(in crate::support) mod gateway;

fn create_model(desk: &Desk<'_>, http: &Http) -> (Session, api::Id) {
    let identity = bot_account(desk, "KI-Model-Handoff", AiKind::Model);
    let Ok(Response::Admin {
        answer: AdminAnswer::AiRunnerTokenCreated { id, token, .. },
    }) = desk.ask(AdminRequest::CreateAiRunnerToken {
        name: "Model handoff".into(),
        accounts: vec![identity.account],
        days: 1,
    })
    else {
        panic!("approved model runner")
    };
    (
        ai_runner_session(http, &token, identity.account).unwrap(),
        id,
    )
}

fn approve(http: &Http, participant: &Session, fence: Fence) {
    let SeatResponse::Hosts { hosts, .. } = participant
        .replica(
            http,
            SeatRequest::Hosts {
                match_id: fence.match_id,
            },
        )
        .unwrap()
    else {
        panic!("host disclosure")
    };
    participant
        .replica(
            http,
            SeatRequest::ApproveHosts {
                fence,
                hosts: hosts.into_iter().map(|offer| offer.host).collect(),
            },
        )
        .unwrap();
}

fn handle(http: &Http, runner: &Session, fence: Fence, call: Call, key: &str) -> Secret {
    let SeatResponse::Relayed {
        reply: Reply::Http {
            status: 200,
            body: Some(body),
        },
    } = runner
        .replica(http, SeatRequest::Relay { fence, call })
        .unwrap()
    else {
        panic!("expected a scoped relay handle")
    };
    let json: serde_json::Value = serde_json::from_slice(body.as_slice()).unwrap();
    Secret::new(json[key].as_str().unwrap().into()).unwrap()
}

fn assigned(
    http: &Http,
    runtime: &Runtime,
    db: &DatabaseConnection,
    host: &Session,
    origin: &str,
    players: [api::Id; 2],
) -> (api::Assignment, Fence) {
    let gateway = host
        .register_gateway(
            http,
            origin.into(),
            GatewayMetadata {
                name: "Synthetic model seat".into(),
                version: "1".into(),
                website: format!("{origin}/status"),
            },
        )
        .unwrap();
    let host_id = Uuid::from_bytes(gateway.gateway);
    operated(
        runtime,
        db,
        "INSERT INTO central_identity.gateway_approvals(gateway_id,enabled,ranked_verified) VALUES ($1,true,true)",
        vec![host_id.into()],
    );
    central_client::ranked::host(
        http,
        &gateway.credential,
        api::HostRequest::Ready { capacity: 2 },
    )
    .unwrap();
    let result=runtime.block_on(db.query_one_raw(Statement::from_sql_and_values(DbBackend::Postgres,
      "WITH m AS (INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,host_id,ranked_epoch,origin,game_id,
                      state,claimed_a,claimed_b,deck_a,deck_b,start_fingerprint)
       SELECT s.id,'standard',$1,$2,$3,$3,$4,p.ranked_epoch,$5,pg_catalog.uuidv7(),'playing',true,true,'[]','[]',$3
       FROM central_identity.ranked_seasons s JOIN central_identity.gateway_approvals p ON p.gateway_id=$4
       WHERE s.starts_at<=clock_timestamp() AND (s.ends_at IS NULL OR s.ends_at>clock_timestamp()) ORDER BY s.starts_at DESC LIMIT 1 RETURNING id,game_id),
       recorded AS (INSERT INTO central_identity.ai_matches(match_id,arranged,ai_seats) SELECT id,'carousel',3 FROM m)
       SELECT id,game_id FROM m",
      vec![Uuid::from_bytes(players[0]).into(),Uuid::from_bytes(players[1]).into(),vec![1u8;32].into(),host_id.into(),origin.to_owned().into()]))).unwrap().unwrap();
    let id = |column| result.try_get::<Uuid>("", column).unwrap().into_bytes();
    let match_id = id("id");
    (
        api::Assignment {
            match_id,
            host_id: gateway.gateway,
            origin: origin.into(),
            format: api::Format::Standard,
            account: players[0],
            seat: 0,
            deck: [1; 32],
            game: Some(id("game_id")),
            opponent_ai: None,
        },
        Fence {
            match_id,
            generation: 0,
        },
    )
}

fn accept_terms(http: &Http, participants: [&Session; 3]) {
    for participant in participants {
        let terms = participant.terms_status(http).unwrap();
        if let Some(current) = terms.current
            && !terms.accepted
        {
            participant
                .accept_terms(http, TermsSubject::Central, &current)
                .unwrap();
        }
    }
}

/// The host answers that it has no seat in the game. The player learns just
/// that, and the match has five minutes left for a result.
fn without_the_game(
    http: &Http,
    (runtime, db): (&Runtime, &DatabaseConnection),
    player: &Session,
    (fence, game): (Fence, api::Id),
    admitted: &Secret,
    gateway: &gateway::Gateway,
) {
    let matched = || vec![Uuid::from_bytes(fence.match_id).into()];
    operated(
        runtime,
        db,
        "UPDATE central_identity.ranked_matches SET lease_until=clock_timestamp()+interval '12 hours' WHERE id=$1",
        matched(),
    );
    let ending = || {
        runtime
            .block_on(db.query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT lease_until<=clock_timestamp()+interval '5 minutes' AS ending
                 FROM central_identity.ranked_matches WHERE id=$1",
                matched(),
            )))
            .unwrap()
            .unwrap()
            .try_get::<bool>("", "ending")
            .unwrap()
    };
    let reclaim = || {
        let call = Call::Reclaim {
            game,
            bearer: admitted.clone(),
        };
        let SeatResponse::Relayed {
            reply: Reply::Http { status, .. },
        } = player
            .replica(http, SeatRequest::Relay { fence, call })
            .unwrap()
        else {
            panic!("the host's own answer")
        };
        status
    };
    assert_eq!((reclaim(), ending()), (200, false));
    // Something in front of the host may refuse as well. That says nothing of the game.
    gateway.refuse(Some("<h1>403 Forbidden</h1>"));
    assert_eq!((reclaim(), ending()), (403, false));
    gateway.refuse(Some(r#"{"error":"no matching ranked seat"}"#));
    assert_eq!((reclaim(), ending()), (403, true));
    // A seat takes it back.
    gateway.refuse(None);
    assert_eq!((reclaim(), ending()), (200, false));
}

pub(super) fn run(
    http: &Http,
    desk: &Desk<'_>,
    (host, house): (&Session, &Session),
    runtime: &Runtime,
    db: &DatabaseConnection,
) {
    let gateway = gateway::Gateway::start();
    let (model, credential) = create_model(desk, http);
    accept_terms(http, [&model, house, host]);
    let (assignment, fence) = assigned(
        http,
        runtime,
        db,
        host,
        &gateway.origin,
        [model.identity().account, house.identity().account],
    );
    let game = assignment.game.unwrap();
    let dummy = || Secret::new("e".repeat(64)).unwrap();
    let attempted = |who: &Session| {
        who.replica(
            http,
            SeatRequest::Relay {
                fence,
                call: Call::ModelHandoff {
                    game,
                    seat_token: dummy(),
                },
            },
        )
        .err()
    };
    assert_eq!(attempted(&model), Some(Error::Rejected));
    approve(http, &model, fence);
    assert_eq!(attempted(&model), Some(Error::Rejected));
    approve(http, house, fence);
    assert_eq!(attempted(house), Some(Error::Rejected));
    let admitted = handle(http, &model, fence, Call::Admit {}, "token");
    let seat = || {
        handle(
            http,
            &model,
            fence,
            Call::Reclaim {
                game,
                bearer: admitted.clone(),
            },
            "seat_token",
        )
    };
    let store = (runtime, db);
    without_the_game(http, store, &model, (fence, game), &admitted, &gateway);
    let scoped = seat();
    let wrong = Fence {
        generation: 1,
        ..fence
    };
    assert!(
        model
            .model_handoff(http, &assignment, wrong, scoped.clone())
            .is_err()
    );
    let first = model
        .model_handoff(http, &assignment, fence, scoped.clone())
        .unwrap();
    assert!(
        model
            .model_handoff(http, &assignment, fence, scoped)
            .is_err()
    );
    assert_eq!((first.fence, first.game, first.seat), (fence, game, 0));
    ranked_cookie_refused(http);
    let mut playing = ranked_ticket(http, first.ticket.expose());
    playing.model_seat();
    assert_eq!(gateway.sockets(), 1);
    ranked_ticket(http, first.ticket.expose()).ended();
    assert_eq!(gateway.sockets(), 1);
    let withdrawn = model
        .model_handoff(http, &assignment, fence, seat())
        .unwrap();
    desk.done(AdminRequest::RevokeAiRunnerToken { token: credential });
    ranked_ticket(http, withdrawn.ticket.expose()).ended();
    playing.ended();
    assert_eq!(gateway.sockets(), 1);
    assert!(
        model
            .model_handoff(http, &assignment, fence, dummy())
            .is_err()
    );
    operated(
        runtime,
        db,
        "DELETE FROM central_identity.ranked_matches WHERE id=$1",
        vec![Uuid::from_bytes(fence.match_id).into()],
    );
    operated(
        runtime,
        db,
        "DELETE FROM central_identity.gateways WHERE id=$1",
        vec![Uuid::from_bytes(assignment.host_id).into()],
    );
}
