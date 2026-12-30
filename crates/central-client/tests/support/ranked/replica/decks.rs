//! The decks at a ranked table behind the operator's switch. Off, as every
//! deployment is until the privacy notice names them, a client that sends
//! its title all the same gets the answer of a Central from before the
//! operation, and the title reaches no table. On, over the same database and
//! with nothing changed but the setting, the same request works.
use super::{Fixture, Http, r};
use crate::support::{self, config};
use central_api::{Bearer, Endpoint, Error, Token, ranked as api, wire};
use central_client::Transport;
use central_crypto::opaque::server::ServerKeys;
use central_identity::IdentityService;
use central_postgres::AccountStore;
use sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait};
use tokio::runtime::Runtime;

/// No other text of the fixtures contains it.
const TITLE: &str = "Quagmire lantern 7391";

/// Sends the request twice: as it is, and with an operation that no release
/// knows in its place, as this one is to a Central from before it.
struct Compared<'a>(&'a Http);

impl Transport for Compared<'_> {
    fn endpoint(&self) -> &Endpoint {
        self.0.endpoint()
    }
    fn exchange(
        &self,
        request: &wire::Request,
        bearer: Option<Bearer<'_>>,
    ) -> Result<wire::Response, Error> {
        let sent = String::from_utf8(central_api::encode(request)?).unwrap();
        assert!(sent.contains(r#""table_decks""#));
        let unknown = sent.replace(r#""table_decks""#, r#""table_decks_unheard_of""#);
        let header = bearer.ok_or(Error::Rejected)?.header();
        let protocol = central_api::PROTOCOL_VERSION.to_string();
        let answered = |body: &str| {
            let (status, head, body) = self.0.raw(
                "POST /v1/native",
                &[
                    ("Content-Type", "application/json"),
                    (central_api::PROTOCOL_HEADER, &protocol),
                    ("Authorization", header.as_str()),
                ],
                body.as_bytes(),
            );
            let head: Vec<String> = head
                .lines()
                .filter(|line| !line.to_lowercase().starts_with("date:"))
                .map(str::to_owned)
                .collect();
            (status, head, body)
        };
        let refusal = answered(&sent);
        assert_eq!(refusal, answered(&unknown));
        assert!(refusal.0 >= 400);
        self.0.exchange(request, bearer)
    }
}

/// The same signed session, answered by a service with the switch on.
struct On<'a> {
    http: &'a Http,
    service: &'a IdentityService,
    runtime: &'a Runtime,
}

impl Transport for On<'_> {
    fn endpoint(&self) -> &Endpoint {
        self.http.endpoint()
    }
    fn exchange(
        &self,
        request: &wire::Request,
        bearer: Option<Bearer<'_>>,
    ) -> Result<wire::Response, Error> {
        let header = bearer.ok_or(Error::Rejected)?.header();
        let presented = self.service.present(&header, None)?;
        let request = central_api::decode(&central_api::encode(request)?)?;
        self.runtime
            .block_on(self.service.handle(request, Some(&presented)))
    }
}

impl Fixture<'_> {
    /// Whether the title stands anywhere in Central's schema, as text or
    /// inside any column of bytes: matches, replicas, journals, the audit.
    fn written(&self) -> bool {
        self.runtime.block_on(async {
            let db = self.db.begin().await.unwrap();
            db.execute_unprepared("SET LOCAL bytea_output TO hex")
                .await
                .unwrap();
            let tables = db
                .query_all_raw(Statement::from_string(
                    DbBackend::Postgres,
                    "SELECT format('%I.%I',schemaname,tablename) AS name FROM pg_catalog.pg_tables
                     WHERE schemaname='central_identity' ORDER BY tablename",
                ))
                .await
                .unwrap();
            assert!(!tables.is_empty());
            let mut found = false;
            for table in tables {
                let name: String = table.try_get("", "name").unwrap();
                found |= db
                    .query_one_raw(Statement::from_sql_and_values(
                        DbBackend::Postgres,
                        format!(
                            "SELECT EXISTS (SELECT 1 FROM (SELECT lower(t::text) AS x FROM {name} t) all_rows
                             WHERE strpos(x,lower($1))>0
                                OR strpos(x,encode(convert_to($1,'UTF8'),'hex'))>0) AS found"
                        ),
                        [TITLE.into()],
                    ))
                    .await
                    .unwrap()
                    .unwrap()
                    .try_get::<bool>("", "found")
                    .unwrap();
            }
            db.rollback().await.unwrap();
            found
        })
    }
}

fn asked(match_id: api::Id, title: Option<&str>) -> r::SeatRequest {
    r::SeatRequest::TableDecks {
        placement_credit: true,
        match_id,
        title: title.map(Into::into),
    }
}

pub(super) fn run(fixture: &Fixture<'_>, bridge: &Token) {
    let Fixture { http, runtime, .. } = *fixture;
    let assigned = fixture.assign();
    let id = assigned.match_id;
    for player in fixture.players {
        for title in [Some(TITLE), None] {
            assert_eq!(
                player.replica(&Compared(http), asked(id, title)),
                Err(Error::Rejected)
            );
        }
    }
    // The refusal cost the player nothing else.
    assert!(
        fixture.players[0]
            .replica(http, r::SeatRequest::Participants { match_id: id })
            .is_ok()
    );
    assert!(!fixture.written());

    let store = runtime
        .block_on(AccountStore::connect_dev(config(
            "central_runtime",
            "CENTRAL_TEST_RUNTIME_PASSWORD",
        )))
        .unwrap();
    let service = IdentityService::new(
        store.clone(),
        http.endpoint(),
        ServerKeys::generate(),
        bridge,
        "http://127.0.0.1:28766",
        support::token_keys(),
    )
    .unwrap()
    .with_terms(Some(support::terms::central_document()))
    .with_table_decks(true);
    let on = On {
        http,
        service: &service,
        runtime,
    };
    let expected = |title: Option<&str>| {
        let mut decks = [r::TableDeck::default(), r::TableDeck::default()];
        decks[usize::from(assigned.seat)].title = title.map(Into::into);
        Ok(r::SeatResponse::TableDecks {
            match_id: id,
            format: api::Format::Commander,
            decks,
        })
    };
    let [first, second] = fixture.players;
    assert_eq!(
        second.replica(&on, asked(id, Some(TITLE))),
        expected(Some(TITLE))
    );
    // The game has not started: the opponent does not see it yet.
    assert_eq!(first.replica(&on, asked(id, None)), expected(None));
    assert!(fixture.written(), "the search finds a title that is there");
    // The listener, switched off, still answers as before over that row.
    assert_eq!(
        second.replica(&Compared(http), asked(id, None)),
        Err(Error::Rejected)
    );
    fixture.expire(id);
    assert!(!fixture.written());
    assert_eq!(second.replica(&on, asked(id, None)), Err(Error::Rejected));
    runtime.block_on(store.close()).unwrap();
}
