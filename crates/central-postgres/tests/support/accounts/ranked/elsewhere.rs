//! One place, two clients (`docs/gateways/ranked.md`): whoever queues first has it, the
//! other is told and gets nothing of the ticket or the match, and takes it over
//! only once the first is signed in no more.
use super::{
    AccountStore, DatabaseConnection, Error, Format, ORIGIN, QueueState, Registered, Request,
    ServerKeys, Token, api, id, join,
};
use crate::support::accounts::{deletion::moved, page::page_session};
use central_api::{
    ranked::{
        Client,
        replica::{Fence, SeatRequest},
    },
    wire::GatewayPurpose,
};
use central_postgres::Session;

async fn queue(
    store: &AccountStore,
    session: Session<'_>,
    request: Request,
) -> Result<QueueState, Error> {
    match store.ranked(Some(session), request).await? {
        api::Response::Queue { state }
        | api::Response::Replica {
            response: api::replica::SeatResponse::Queue { state },
        } => Ok(state),
        _ => panic!("ranked queue returned a public response"),
    }
}

async fn told(store: &AccountStore, session: Session<'_>) -> Option<api::Elsewhere> {
    match store.ranked(Some(session), Request::Elsewhere).await {
        Ok(api::Response::Elsewhere { held }) => held,
        _ => panic!("the question is answered"),
    }
}

const fn held(client: Client, assigned: bool) -> api::Elsewhere {
    api::Elsewhere {
        client,
        format: Format::Standard,
        assigned,
    }
}

fn waits(state: &QueueState) -> bool {
    matches!(state, QueueState::Waiting { .. })
}

pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    credential: &Token,
) {
    let (identity, native) = moved(store, keys, "ranked-place-one").await;
    let (_, rival) = moved(store, keys, "ranked-place-two").await;
    let page = page_session(store, identity).await;
    let (installed, web) = (Session::Native(&native), Session::Page(&page));
    store
        .ranked_host(Registered(credential), super::ready(1))
        .await
        .unwrap();

    // Each in turn is first, and the other neither joins, leaves nor sees it.
    for (first, second, client, key) in [
        (web, installed, Client::Page, 201),
        (installed, web, Client::Installed, 202),
    ] {
        assert!(waits(&queue(store, first, join(key, 1)).await.unwrap()));
        assert_eq!(told(store, first).await, None, "nobody is in its way");
        assert_eq!(told(store, second).await, Some(held(client, false)));
        assert_eq!(
            queue(store, second, Request::Status).await,
            Ok(QueueState::Idle)
        );
        for request in [join(203, 1), join(key, 1), Request::Cancel { key: id(key) }] {
            assert_eq!(
                queue(store, second, request).await.err(),
                Some(Error::Conflict)
            );
        }
        assert!(waits(&queue(store, first, Request::Status).await.unwrap()));
        // The same client again is the same ticket.
        assert!(waits(&queue(store, first, join(key, 1)).await.unwrap()));
        queue(store, first, Request::Cancel { key: id(key) })
            .await
            .unwrap();
        assert_eq!(told(store, second).await, None, "free again");
    }

    a_match(store, (&native, &page), &rival, identity).await;
    db_is_clean(db).await;
}

/// The page is assigned a match: the installed client cannot ask for its seat,
/// answer for it or cancel it, until the page signs out.
async fn a_match(
    store: &AccountStore,
    (native, page): (&Token, &Token),
    rival: &Token,
    identity: central_api::wire::Identity,
) {
    let (installed, web) = (Session::Native(native), Session::Page(page));
    assert!(waits(&queue(store, web, join(204, 1)).await.unwrap()));
    let QueueState::Assigned { .. } = queue(store, rival.into(), join(205, 2)).await.unwrap()
    else {
        panic!("the second arrival reserves a table")
    };
    let QueueState::Assigned { assignment, .. } = queue(store, web, Request::Status).await.unwrap()
    else {
        panic!("the page has a match")
    };
    let match_id = assignment.match_id;
    let fence = Fence {
        match_id,
        generation: 0,
    };
    assert_eq!(told(store, installed).await, Some(held(Client::Page, true)));
    for request in [
        Request::Cancel { key: id(204) },
        Request::Replicate {
            request: SeatRequest::Hosts { match_id },
        },
        Request::Replicate {
            request: SeatRequest::Status { match_id },
        },
        Request::Replicate {
            request: SeatRequest::RelayRoute { fence },
        },
    ] {
        assert_eq!(
            store.ranked(Some(installed), request).await.err(),
            Some(Error::Conflict)
        );
    }
    let grant = |session| {
        store.gateway_grant_scoped(
            session,
            &[ORIGIN],
            true,
            GatewayPurpose::Ranked,
            id(206),
            Some(fence),
        )
    };
    // Without this proof the host seats nobody, and what it says of a seat
    // (`ranked_seat_answered`) counts only for the session that has one.
    assert_eq!(grant(installed).await.err(), Some(Error::Conflict));
    let hosts = Request::Replicate {
        request: SeatRequest::Hosts { match_id },
    };
    store.ranked(Some(web), hosts.clone()).await.unwrap();

    // Signing in anew on the same kind goes on with it.
    let again = page_session(store, identity).await;
    let web = Session::Page(&again);
    assert_eq!(told(store, web).await, None);
    assert_eq!(told(store, installed).await, Some(held(Client::Page, true)));
    store.ranked(Some(web), hosts.clone()).await.unwrap();

    // The page is gone: the installed client has the match, and keeps it.
    store.logout(web).await.unwrap();
    assert_eq!(told(store, installed).await, None);
    store.ranked(Some(installed), hosts.clone()).await.unwrap();
    let third = page_session(store, identity).await;
    let web = Session::Page(&third);
    assert_eq!(told(store, web).await, Some(held(Client::Installed, true)));
    assert_eq!(
        store.ranked(Some(web), hosts).await.err(),
        Some(Error::Conflict)
    );
}

/// The two accounts of this test go, with their tickets and their match.
async fn db_is_clean(db: &DatabaseConnection) {
    use sea_orm::ConnectionTrait;
    db.execute_unprepared(
        "UPDATE central_identity.ranked_matches SET lease_until = now() - interval '1 second'
         WHERE id IN (SELECT t.match_id FROM central_identity.ranked_tickets t
             JOIN central_identity.accounts a ON a.id = t.account_id
             WHERE a.username_key IN ('ranked-place-one', 'ranked-place-two'))",
    )
    .await
    .unwrap();
}
