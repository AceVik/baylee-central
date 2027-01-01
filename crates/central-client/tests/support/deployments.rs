//! The identity service on a staging database (`docs/operations.md` §"Running
//! staging"): which names it takes, and that no old password, no gateway of live's
//! and no page of live's has any business there, nor staging's with live.
use super::config;
use central_api::{
    Deployment, Endpoint, Error, Token,
    gateway::GatewayMetadata,
    wire::{Discovery, Request, Response},
};
use central_crypto::opaque::server::ServerKeys;
use central_http::DevelopmentServer;
use central_identity::{IdentityService, Presented};
use central_postgres::{AccountStore, LegacyStore};
use sea_orm::{ConnectionTrait as _, DatabaseConnection, DbBackend, Statement};
use std::{
    io::{Read as _, Write as _},
    net::TcpStream,
    sync::Arc,
};
use tokio::{runtime::Runtime, sync::oneshot};

const LIVE: Deployment = Deployment::Live;
const STAGING: Deployment = Deployment::Staging;

/// Hand the fixture's database over to the other deployment, as nothing but this
/// test does: the migration writes the row once.
fn hand_over(runtime: &Runtime, operator: &DatabaseConnection, to: Deployment) {
    let statement = Statement::from_sql_and_values(
        DbBackend::Postgres,
        "UPDATE central_identity.deployment SET name = $1",
        vec![to.name().into()],
    );
    let done = runtime.block_on(operator.execute_raw(statement)).unwrap();
    assert_eq!(done.rows_affected(), 1);
}

fn store(runtime: &Runtime, deployment: Deployment) -> Result<AccountStore, Error> {
    let login = config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD");
    runtime.block_on(AccountStore::connect_dev_for(login, deployment))
}

fn metadata(origin: &str) -> GatewayMetadata {
    GatewayMetadata {
        name: "Synthetic gateway".into(),
        version: "test-1".into(),
        website: format!("{origin}/status"),
    }
}

/// What a service is made of, save for the store and what the test varies.
struct Parts<'a> {
    keys: &'a ServerKeys,
    bridge: &'a Token,
}

impl Parts<'_> {
    fn service(
        &self,
        store: &AccountStore,
        endpoint: &Endpoint,
        gateway: &str,
    ) -> Result<IdentityService, Error> {
        IdentityService::new(
            store.clone(),
            endpoint,
            ServerKeys::from_secret_bytes(&self.keys.to_secret_bytes()).unwrap(),
            self.bridge,
            gateway,
            super::token_keys(),
        )
    }
}

pub(crate) fn run(
    live: &AccountStore,
    keys: &ServerKeys,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let parts = Parts { keys, bridge };
    assert_eq!(live.deployment(), LIVE);
    assert_eq!(store(runtime, STAGING).err(), Some(Error::Conflict));
    hand_over(runtime, operator, STAGING);
    assert_eq!(store(runtime, LIVE).err(), Some(Error::Conflict));
    let staging = store(runtime, STAGING).unwrap();

    // The endpoint, the official gateway and the database are one deployment's.
    for (store, own, other) in [(live, LIVE, STAGING), (&staging, STAGING, LIVE)] {
        let (here, there) = (Endpoint::from(own), Endpoint::from(other));
        assert!(parts.service(store, &here, own.gateway()).is_ok());
        assert!(parts.service(store, &here, other.gateway()).is_err());
        assert!(parts.service(store, &there, other.gateway()).is_err());
        names(&parts, store, own, other, runtime, operator);
        answers_to_its_own_name(&parts, store, &here, &there, runtime);
    }
    no_old_account(&parts, live, &staging, runtime);

    runtime.block_on(staging.close()).unwrap();
    runtime
        .block_on(
            operator.execute_unprepared("DELETE FROM central_identity.gateways WHERE official"),
        )
        .unwrap();
    hand_over(runtime, operator, LIVE);
    let again = store(runtime, LIVE).unwrap();
    runtime.block_on(again.close()).unwrap();
}

fn official_row_at(runtime: &Runtime, operator: &DatabaseConnection, origin: &str) {
    let listed = Statement::from_sql_and_values(
        DbBackend::Postgres,
        "INSERT INTO central_identity.gateways (official, origin, name, version, website)
         VALUES (true, $1, 'Baylee', '0', $2)",
        vec![origin.into(), format!("{origin}/").into()],
    );
    runtime.block_on(async {
        operator
            .execute_unprepared("DELETE FROM central_identity.gateways WHERE official")
            .await
            .unwrap();
        operator.execute_raw(listed).await.unwrap();
        operator
            .execute_unprepared(
                "INSERT INTO central_identity.gateway_approvals (gateway_id)
                 SELECT id FROM central_identity.gateways WHERE official",
            )
            .await
            .unwrap();
    });
}

/// The account listener answers under its deployment's name and refuses the other's.
/// This is what the installer's look at `/health/live` rests on, when its settings and
/// Central's document disagree.
fn answers_to_its_own_name(
    parts: &Parts<'_>,
    store: &AccountStore,
    here: &Endpoint,
    there: &Endpoint,
    runtime: &Runtime,
) {
    let gateway = here.official_origin().unwrap();
    let service = Arc::new(parts.service(store, here, gateway).unwrap());
    let server = runtime
        .block_on(DevelopmentServer::bind(crate::central_policy_config()))
        .unwrap();
    let address = server.local_addr();
    let (stop, stopped) = oneshot::channel::<()>();
    let endpoint = here.clone();
    let serving = runtime.spawn(async move {
        server
            .run_with_identity(&endpoint, service, async {
                let _ = stopped.await;
            })
            .await
    });
    let status = |host: &str| {
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .unwrap();
        write!(
            stream,
            "GET /health/live HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer.split(' ').nth(1).unwrap().to_owned()
    };
    assert_eq!(status(here.host()), "200");
    assert_eq!(status(there.host()), "400");
    let _ = stop.send(());
    runtime
        .block_on(tokio::time::timeout(
            std::time::Duration::from_secs(5),
            serving,
        ))
        .unwrap()
        .unwrap()
        .unwrap();
}

/// A page, a Tower, a registered gateway and the official heartbeat are each the
/// deployment's own, and none of the other's names is anybody's here.
fn names(
    parts: &Parts<'_>,
    store: &AccountStore,
    own: Deployment,
    other: Deployment,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let here = &Endpoint::from(own);
    let service = || parts.service(store, here, own.gateway()).unwrap();
    assert!(service().with_page(Some(own.play())).is_ok());
    assert!(service().with_page(Some(other.play())).is_err());
    assert!(service().with_tower(Some(own.tower())).is_ok());
    assert!(service().with_tower(Some(other.tower())).is_err());

    let nobody = Token::generate().unwrap();
    let register = |origin: &str| {
        let (one, two) = (Token::generate().unwrap(), Token::generate().unwrap());
        let metadata = metadata(origin);
        runtime.block_on(store.register_gateway(&nobody, origin, &metadata, &one, &two, false))
    };
    let owns = |origin: &str| runtime.block_on(store.add_gateway(&nobody, origin, "A name", false));
    for taken in [
        own.gateway(),
        other.gateway(),
        other.central(),
        other.site(),
        other.play(),
        other.tower(),
    ] {
        assert_eq!(register(taken), Err(Error::Conflict), "{taken}");
        assert_eq!(owns(taken).err(), Some(Error::Conflict), "{taken}");
    }
    // Any other address fails on the session alone, which is nobody's.
    assert_eq!(register("https://a.example"), Err(Error::Rejected));

    // The one official row stands at each name in turn, so that what refuses a beat is
    // the deployment and not a missing row.
    let beat = |origins: Vec<String>| {
        official_row_at(runtime, operator, &origins[0]);
        let metadata = metadata(&origins[0]);
        runtime.block_on(store.official_heartbeat(&origins, &metadata, false))
    };
    let theirs = Endpoint::from(other).official_origins();
    assert!(beat(here.official_origins()).is_ok());
    assert!(beat(theirs.clone()).is_err());
    let mixed = [here.official_origins(), theirs].concat();
    assert!(beat(mixed).is_err());
}

fn copied(token: &Token) -> Token {
    serde_json::from_slice(&serde_json::to_vec(token).unwrap()).unwrap()
}

/// Live knows who has not moved yet and says so; staging never sends anybody to an
/// old sign-in, and answers neither the move nor its bridge.
fn no_old_account(
    parts: &Parts<'_>,
    live: &AccountStore,
    staging: &AccountStore,
    runtime: &Runtime,
) {
    let discovered = |store: &AccountStore, deployment: Deployment| {
        let service = parts
            .service(store, &deployment.into(), deployment.gateway())
            .unwrap();
        let request = Request::Discover {
            username: "nobody-here".into(),
        };
        runtime.block_on(service.handle(request, None))
    };
    assert!(matches!(
        discovered(live, LIVE),
        Ok(Response::Discovery {
            discovery: Discovery::Legacy
        })
    ));
    assert_eq!(discovered(staging, STAGING).err(), Some(Error::Rejected));

    let legacy = runtime
        .block_on(LegacyStore::connect_dev(config(
            "central_legacy",
            "CENTRAL_TEST_LEGACY_PASSWORD",
        )))
        .unwrap();
    let service = |store: &AccountStore, deployment: Deployment| {
        parts
            .service(store, &deployment.into(), deployment.gateway())
            .unwrap()
    };
    assert!(service(live, LIVE).with_legacy(legacy.clone()).is_ok());
    assert!(
        service(staging, STAGING)
            .with_legacy(legacy.clone())
            .is_err()
    );
    runtime.block_on(legacy.close()).unwrap();

    // The bridge's own credential opens none of it either; live answers it.
    let status = |store: &AccountStore, deployment: Deployment| {
        let request = Request::LegacyStatus {
            legacy_id: "synthetic-legacy".into(),
        };
        let bearer = Presented::Credential(copied(parts.bridge));
        runtime.block_on(service(store, deployment).handle(request, Some(&bearer)))
    };
    assert!(status(live, LIVE).is_ok());
    let reserve = Request::LegacyReserve {
        legacy_id: "another-legacy".into(),
        username: "another".into(),
        display_name: None,
        tag: None,
    };
    let login: Request = central_api::decode(
        br#"{"operation":"legacy_login","username":"synthetic","password":"an old password"}"#,
    )
    .unwrap();
    assert_eq!(status(staging, STAGING).err(), Some(Error::Rejected));
    for request in [reserve, login, Request::LegacyExport] {
        let bearer = Presented::Credential(copied(parts.bridge));
        let answer = runtime.block_on(service(staging, STAGING).handle(request, Some(&bearer)));
        assert_eq!(answer.err(), Some(Error::Rejected));
    }
}
