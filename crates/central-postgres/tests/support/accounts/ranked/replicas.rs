//! Synthetic verified operators and native account sessions, against the migrated runtime role.
use super::{
    AccountStore, DatabaseConnection, Error, Official, Registered, ServerKeys, Token, apart, api,
    enroll, login, verify,
};
use api::replica as r;
use central_api::gateway::GatewayMetadata;
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

mod agreement;
mod alone;
mod clocks;
mod game;
mod participants;
pub(super) mod privacy;
mod recovery;
mod seated;
mod updates;
const BUILD: r::Digest = [0xa1; 32];

/// The suite's identifiers, for more matches than a byte counts.
fn id(number: u16) -> api::Id {
    let [high, low] = number.to_be_bytes();
    let mut id = super::id(low);
    id[14] = high;
    id
}

struct Node {
    id: api::Id,
    origin: &'static str,
    token: Token,
    /// Central's own gateway, which has no credential of its own.
    official: bool,
}

impl Node {
    async fn host(
        &self,
        store: &AccountStore,
        request: r::HostRequest,
    ) -> Result<r::HostResponse, Error> {
        let credential = if self.official {
            Official(self.origin)
        } else {
            Registered(&self.token)
        };
        let response = store
            .ranked_host(credential, api::HostRequest::Replicate { request })
            .await?;
        let api::HostResponse::Replica { response } = response else {
            panic!("expected host replica response")
        };
        Ok(response)
    }

    async fn ready(&self, store: &AccountStore, capacity: u8, compatibility: r::Digest) {
        self.host(
            store,
            r::HostRequest::Ready {
                capacity,
                compatibility,
            },
        )
        .await
        .unwrap();
    }

    async fn register(
        store: &AccountStore,
        db: &DatabaseConnection,
        owner: &Token,
        origin: &'static str,
    ) -> Self {
        let token = Token::generate().unwrap();
        let heartbeat = Token::generate().unwrap();
        let meta = GatewayMetadata {
            name: "Replica fixture".into(),
            version: "fixture-1".into(),
            website: format!("{origin}/status"),
        };
        let id = store
            .register_gateway(owner, origin, &meta, &token, &heartbeat, false)
            .await
            .unwrap();
        verify(db, id, true).await;
        Self {
            id,
            origin,
            token,
            official: false,
        }
    }
}

struct Table<'a> {
    store: &'a AccountStore,
    db: &'a DatabaseConnection,
    seats: [(api::Id, &'a Token); 2],
    observer: &'a Token,
    /// Two accounts that play no match here, to own a gateway each.
    operators: [api::Id; 2],
    office: seated::Office,
    first: Node,
    sibling: Node,
    second: Node,
    outsider: Node,
}

impl Table<'_> {
    async fn seat(&self, token: &Token, request: r::SeatRequest) -> Result<r::SeatResponse, Error> {
        let response = self
            .store
            .ranked(Some(token.into()), api::Request::Replicate { request })
            .await?;
        let api::Response::Replica { response } = response else {
            panic!("expected private seat response")
        };
        Ok(response)
    }

    fn host(&self, id: api::Id) -> &Node {
        [&self.first, &self.sibling, &self.second, &self.outsider]
            .into_iter()
            .find(|node| node.id == id)
            .expect("a known fixture gateway")
    }

    async fn start_pair(&self, key: u16) -> api::Assignment {
        for (offset, (_, token)) in self.seats.iter().enumerate() {
            let offset = u8::try_from(offset).unwrap();
            let response = self
                .seat(
                    token,
                    r::SeatRequest::Join {
                        key: id(key + u16::from(offset)),
                        format: api::Format::Highlander,
                        deck: [offset + 1; 32],
                        ai: api::ai::AiOpponents::None,
                    },
                )
                .await
                .unwrap();
            let r::SeatResponse::Queue { state } = response else {
                panic!("expected upgraded queue")
            };
            if let api::QueueState::Assigned { assignment, .. } = state {
                assert_eq!(offset, 1);
                return assignment;
            }
            assert!(matches!(state, api::QueueState::Waiting { .. }));
        }
        panic!("expected a verified match")
    }

    async fn status(&self, matched: api::Id) -> r::SeatStatus {
        let r::SeatResponse::Status { status } = self
            .seat(
                self.seats[0].1,
                r::SeatRequest::Status { match_id: matched },
            )
            .await
            .unwrap()
        else {
            panic!("seat status")
        };
        status
    }

    /// Whether a match of this suite has been settled.
    async fn rated(&self) -> bool {
        self.db
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT count(*) AS n FROM central_identity.ranked_receipts
                 WHERE account_id=$1 AND format='highlander'",
                [Uuid::from_bytes(self.seats[0].0).into()],
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get::<i64>("", "n")
            .unwrap()
            > 0
    }

    async fn receipt_count(&self, matched: api::Id) -> i64 {
        self.db
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT count(*) AS n FROM central_identity.ranked_receipts WHERE match_id=$1",
                vec![Uuid::from_bytes(matched).into()],
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get("", "n")
            .unwrap()
    }
}

/// The cases are two suites, each with a time limit of its own.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    /// Matches with a host, or with two: votes, clocks, recovery, updates.
    TwoHosts,
    /// Matches that go on with one of their two hosts.
    OneHostLeft,
}

async fn one_host_left(table: &Table<'_>) {
    apart(|| updates::pair(table)).await;
    apart(|| agreement::run(table)).await;
    apart(|| alone::run(table)).await;
}

async fn two_hosts(table: &Table<'_>) {
    table.first.ready(table.store, 2, BUILD).await;
    table.sibling.ready(table.store, 2, BUILD).await;
    table.second.ready(table.store, 2, [0xb2; 32]).await;
    // One operator alone offers this build, so these are single-host tables.
    apart(|| participants::scouted(table)).await;
    let fallback = table.start_pair(100).await;
    apart(|| participants::stored(table, fallback.match_id)).await;
    apart(|| participants::titles(table, fallback.match_id, fallback.seat)).await;
    assert_eq!(
        table.status(fallback.match_id).await.phase,
        r::Phase::Single
    );
    // Arrivals after allocation cannot upgrade the original trust contract.
    table.second.ready(table.store, 2, BUILD).await;
    assert_eq!(
        table.status(fallback.match_id).await.phase,
        r::Phase::Single
    );
    let primary = table.host(fallback.host_id);
    table
        .store
        .ranked_host(
            Registered(&primary.token),
            api::HostRequest::Void {
                match_id: fallback.match_id,
            },
        )
        .await
        .unwrap();
    apart(|| participants::closed(table, fallback.match_id)).await;
    table.sibling.ready(table.store, 0, BUILD).await;
    apart(|| agreement::run(table)).await;
    apart(|| clocks::run(table)).await;
    apart(|| recovery::run(table)).await;
    apart(|| updates::run(table)).await;
}

pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    seats: [(api::Id, &Token); 2],
    part: Part,
) {
    let identity = enroll(store, keys, "ranked-replica-observer", "rankedobserver").await;
    let observer = login(store, keys, identity).await;
    store.confirm_restore(&observer, 1).await.unwrap();
    store
        .close_legacy("ranked-replica-observer", identity)
        .await
        .unwrap();
    let mut operators = [[0; 16]; 2];
    for (account, name) in operators
        .iter_mut()
        .zip(["firstoperator", "secondoperator"])
    {
        *account = enroll(store, keys, name, name).await.account;
    }
    let table = Table {
        store,
        db,
        seats,
        observer: &observer,
        operators,
        office: seated::Office::open(store, db, keys).await,
        first: Node::register(store, db, seats[0].1, "https://ranked-primary.example").await,
        sibling: Node::register(store, db, seats[0].1, "https://ranked-same-owner.example").await,
        second: Node::register(store, db, seats[1].1, "https://ranked-standby.example").await,
        outsider: Node::register(store, db, &observer, "https://ranked-observer.example").await,
    };
    match part {
        Part::TwoHosts => two_hosts(&table).await,
        Part::OneHostLeft => one_host_left(&table).await,
    }
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "DELETE FROM central_identity.accounts WHERE id IN ($1,$2,$3,$4)",
        vec![
            Uuid::from_bytes(operators[0]).into(),
            Uuid::from_bytes(operators[1]).into(),
            Uuid::from_bytes(identity.account).into(),
            Uuid::from_bytes(table.office.account()).into(),
        ],
    ))
    .await
    .unwrap();
}
