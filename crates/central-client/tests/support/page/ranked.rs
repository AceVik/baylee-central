//! A ranked seat from Baylee's own page: queued, its hosts approved, admitted
//! and seated through Central's relay, whose socket the page opens with the
//! relay's own ticket. No gateway is dialled by the page. And the account's one
//! place between its two clients: whoever queued first has it, and the other is
//! told.
use super::{Fixture, PLAY, Page, Person, refused};
use crate::support::{ai_runner::handoff::gateway::Gateway, push};
use central_api::{
    Error,
    gateway::GatewayMetadata,
    page::RANKED_SOCKET_PATH,
    ranked::{
        self as api,
        replica::{
            Fence, HostRequest, SeatRequest, SeatResponse,
            relay::{Call, Reply, Secret},
        },
    },
};
use central_client::{Session, Transport, ranked};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

/// One of a table's two people: their session and where it is spoken.
struct Seat<'a, T> {
    session: &'a Session,
    transport: &'a T,
}

impl<T: Transport> Seat<'_, T> {
    fn ask(&self, request: SeatRequest) -> Result<SeatResponse, Error> {
        self.session.replica(self.transport, request)
    }

    /// Its place asked for: the request's id and what became of it.
    fn join(&self, f: &Fixture<'_>, deck: u8) -> Result<(api::Id, api::QueueState), Error> {
        let key: api::Id = f
            .runtime
            .block_on(f.operator.query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT pg_catalog.uuidv7() AS id",
            )))
            .unwrap()
            .unwrap()
            .try_get::<Uuid>("", "id")
            .unwrap()
            .into_bytes();
        match self.ask(SeatRequest::Join {
            key,
            format: api::Format::Commander,
            deck: [deck; 32],
            ai: api::ai::AiOpponents::None,
        })? {
            SeatResponse::Queue { state } => Ok((key, state)),
            _ => panic!("the queue's answer"),
        }
    }

    fn elsewhere(&self) -> Option<api::Elsewhere> {
        self.session.ranked_elsewhere(self.transport).unwrap()
    }

    /// Every ranked move of this one is refused while the other has the place.
    fn shut_out(&self, f: &Fixture<'_>) {
        assert_eq!(refused(self.join(f, 9)), Error::Conflict);
    }

    fn approve(&self, fence: Fence) {
        let SeatResponse::Hosts { hosts, .. } = self
            .ask(SeatRequest::Hosts {
                match_id: fence.match_id,
            })
            .unwrap()
        else {
            panic!("the hosts to approve")
        };
        self.ask(SeatRequest::ApproveHosts {
            fence,
            hosts: hosts.into_iter().map(|offer| offer.host).collect(),
        })
        .unwrap();
    }

    fn relayed(&self, fence: Fence, call: Call) -> Result<Reply, Error> {
        match self.ask(SeatRequest::Relay { fence, call })? {
            SeatResponse::Relayed { reply } => Ok(reply),
            _ => panic!("the relay's answer"),
        }
    }

    fn handle(&self, fence: Fence, call: Call, key: &str) -> Secret {
        let Ok(Reply::Http {
            status: 200,
            body: Some(body),
        }) = self.relayed(fence, call)
        else {
            panic!("a handle from the host")
        };
        let json: serde_json::Value = serde_json::from_slice(body.as_slice()).unwrap();
        Secret::new(json[key].as_str().unwrap().into()).unwrap()
    }
}

pub(super) fn run(f: &Fixture<'_>, person: &Person, opponent: &Person) {
    let gateways = [Gateway::start(), Gateway::start()];
    let mut hosts = Vec::new();
    for (gateway, owner) in gateways.iter().zip([person, opponent]) {
        let node = owner
            .native
            .register_gateway(
                f.http,
                gateway.origin.clone(),
                GatewayMetadata {
                    name: "Synthetic ranked host".into(),
                    version: "1".into(),
                    website: format!("{}/status", gateway.origin),
                },
            )
            .unwrap();
        assert_eq!(
            f.sql(
                "INSERT INTO central_identity.gateway_approvals(gateway_id,enabled,ranked_verified)
                 VALUES ($1,true,true)",
                node.gateway,
            ),
            1
        );
        ranked::replica_host(
            f.http,
            &node.credential,
            HostRequest::Ready {
                capacity: 2,
                compatibility: [92; 32],
            },
        )
        .unwrap();
        hosts.push(node.gateway);
    }
    let session = f.signed_in(person);
    let page = Seat {
        session: &session,
        transport: f.page,
    };
    let desktop = Seat {
        session: &person.native,
        transport: f.http,
    };
    let other = Seat {
        session: &opponent.native,
        transport: f.http,
    };

    // The installed client first: the page is told, and has it afterwards.
    let Ok((key, api::QueueState::Waiting { .. })) = desktop.join(f, 1) else {
        panic!("a place in the queue")
    };
    let held = |client, assigned| {
        Some(api::Elsewhere {
            client,
            format: api::Format::Commander,
            assigned,
        })
    };
    assert_eq!(page.elsewhere(), held(api::Client::Installed, false));
    assert_eq!(desktop.elsewhere(), None);
    page.shut_out(f);
    desktop
        .session
        .ranked(f.http, api::Request::Cancel { key })
        .unwrap();
    assert_eq!(page.elsewhere(), None);

    // Now the page, and against somebody at the installed client.
    assert!(matches!(
        page.join(f, 2),
        Ok((_, api::QueueState::Waiting { .. }))
    ));
    assert_eq!(desktop.elsewhere(), held(api::Client::Page, false));
    desktop.shut_out(f);
    let Ok((_, api::QueueState::Assigned { assignment, .. })) = other.join(f, 3) else {
        panic!("a table for two")
    };
    assert_eq!(desktop.elsewhere(), held(api::Client::Page, true));
    desktop.shut_out(f);
    let table = gateways
        .iter()
        .find(|gateway| gateway.origin == assignment.origin)
        .unwrap();
    seated(f, &page, &desktop, &other, &assignment, table);
    session.logout(f.page).unwrap();
    for host in hosts {
        f.sql("DELETE FROM central_identity.gateways WHERE id=$1", host);
    }
}

/// From the hosts' approval to a socket with the game's bytes on it.
fn seated(
    f: &Fixture<'_>,
    page: &Seat<'_, Page>,
    desktop: &Seat<'_, crate::support::Http>,
    other: &Seat<'_, crate::support::Http>,
    assignment: &api::Assignment,
    table: &Gateway,
) {
    let match_id = assignment.match_id;
    let Ok(SeatResponse::Status { status }) = page.ask(SeatRequest::Status { match_id }) else {
        panic!("the page's own match")
    };
    let fence = status.fence;
    assert_eq!(
        refused(page.relayed(fence, Call::Admit {})),
        Error::Rejected,
        "nobody approved the hosts"
    );
    page.approve(fence);
    other.approve(fence);
    // The same account's other client does not take the seat.
    assert!(desktop.relayed(fence, Call::Admit {}).is_err());
    let admitted = page.handle(fence, Call::Admit {}, "token");
    // The assignment is the opponent's.
    table.seats(1 - assignment.seat);
    // The game the host would have reported.
    f.sql(
        "UPDATE central_identity.ranked_matches SET state='playing',claimed_a=true,claimed_b=true,
         deck_a='[]',deck_b='[]',start_fingerprint=commitment_a,
         game_id=pg_catalog.uuidv7(),lease_until=clock_timestamp()+interval '1 hour' WHERE id=$1",
        match_id,
    );
    let game = f
        .runtime
        .block_on(f.operator.query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT game_id FROM central_identity.ranked_matches WHERE id=$1",
            [Uuid::from_bytes(match_id).into()],
        )))
        .unwrap()
        .unwrap()
        .try_get::<Uuid>("", "game_id")
        .unwrap()
        .into_bytes();
    // A seat's handle is good for one ticket, so each is asked for anew.
    let ticket = || {
        let seat_token = page.handle(
            fence,
            Call::Reclaim {
                bearer: admitted.clone(),
                game,
            },
            "seat_token",
        );
        let Ok(Reply::Socket { ticket }) =
            page.relayed(fence, Call::SocketTicket { game, seat_token })
        else {
            panic!("a ticket for the relay")
        };
        ticket
    };
    let dial = |ticket: &Secret, extra: &str| {
        push::page_socket(
            f.page.address,
            RANKED_SOCKET_PATH,
            PLAY,
            extra,
            ticket.expose(),
        )
    };
    let first = ticket();
    // Cookies the browser adds change nothing (`page.rs`, `without_cookies`).
    let mut playing = dial(&first, "Cookie: a=b\r\n").unwrap();
    playing.model_seat();
    assert_eq!(table.sockets(), 1);
    dial(&first, "").unwrap().ended();
    // Not at the installed client's listener: its relay never gave this one.
    push::ranked_ticket(f.http, ticket().expose()).ended();
    // The page session's end is the seat's connection's.
    desktop.session.end_page_session(f.http).unwrap();
    playing.ended();
    assert_eq!(table.sockets(), 1);
}
