//! Whoever is seated in a ranked match administers no gateway from the moment it is
//! reserved: what says so ends in the transaction that makes the match, at every gateway,
//! and each gateway is told.
use super::super::revocation_race::one_behind_the_other;
use super::{
    AccountStore, DatabaseConnection, Error, GatewayMetadata, HostRequest, QueueState, Registered,
    Request, ServerKeys, Token, ai, api, id, join, login, queue, ready, verify,
};
use central_api::wire::{
    GatewayPurpose::{Admin, Admit},
    Identity,
};

const ONE: &str = "https://administered-one.example";
const TWO: &str = "https://administered-two.example";

/// A gateway `people` administer, enabled and no host of ranked matches.
pub(super) async fn gateway(
    store: &AccountStore,
    db: &DatabaseConnection,
    owner: &Token,
    origin: &str,
    people: &[api::Id],
) {
    let metadata = GatewayMetadata {
        name: "Administered fixture".into(),
        version: "1".into(),
        website: format!("{origin}/"),
    };
    let gateway = store
        .register_gateway(
            owner,
            origin,
            &metadata,
            &Token::generate().unwrap(),
            &Token::generate().unwrap(),
            false,
        )
        .await
        .unwrap();
    verify(db, gateway, false).await;
    store
        .set_gateway_admins(owner, gateway, 1, people)
        .await
        .unwrap();
}

/// The `sid` of an `admin` token at `origin`: `fresh`, when the session has none there.
pub(super) async fn admin(
    store: &AccountStore,
    session: &Token,
    origin: &str,
    fresh: u8,
) -> Result<api::Id, Error> {
    store
        .gateway_grant(session, &[origin], true, Admin, id(fresh))
        .await
        .map(|grant| grant.sid)
}

/// Whether an act on some game that is no ranked match's is granted at `origin`.
async fn act(store: &AccountStore, session: &Token, origin: &str) -> Result<api::Id, Error> {
    store
        .gateway_act_grant(session, &[origin], true, id(0xcf))
        .await
        .map(|grant| grant.sid)
}

/// The `sid`s `origin` was told of after `before`, in a certain order.
pub(super) async fn told(store: &AccountStore, origin: &str, before: u64) -> Vec<api::Id> {
    let mut sids = store.revocation_page(origin, before).await.unwrap().sids;
    sids.sort_unstable();
    sids
}

struct Cast<'a> {
    credential: &'a Token,
    judge: Token,
    rival: Token,
}

impl Cast<'_> {
    async fn room(&self, store: &AccountStore, capacity: u8) {
        store
            .ranked_host(Registered(self.credential), ready(capacity))
            .await
            .unwrap();
    }

    /// Make an end of the match, so that both can search again.
    async fn over(&self, store: &AccountStore, state: QueueState) {
        let QueueState::Assigned { assignment, .. } = state else {
            panic!("the two are seated")
        };
        store
            .ranked_host(
                Registered(self.credential),
                HostRequest::Void {
                    match_id: assignment.match_id,
                },
            )
            .await
            .unwrap();
        for session in [&self.judge, &self.rival] {
            assert_eq!(
                queue(store, session, Request::Status).await.unwrap(),
                QueueState::Idle
            );
        }
    }
}

pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    credential: &Token,
) {
    let (owner, owner_id, _) = ai::person(store, keys, "seated-owner").await;
    let (judge, judge_id, _) = ai::person(store, keys, "seated-judge").await;
    let (rival, rival_id, identity) = ai::person(store, keys, "seated-rival").await;
    for origin in [ONE, TWO] {
        gateway(store, db, &owner, origin, &[judge_id, rival_id]).await;
    }
    let mut cast = Cast {
        credential,
        judge,
        rival,
    };
    a_match_ends_what_its_people_administer(store, &cast).await;
    a_grant_beside_a_reservation_is_seen_or_waits(store, db, &cast).await;
    a_sign_in_beside_a_reservation_waits(store, db, keys, &mut cast, identity).await;
    ai::forget(db, &[owner_id, judge_id, rival_id]).await;
}

async fn a_match_ends_what_its_people_administer(store: &AccountStore, cast: &Cast<'_>) {
    let playing = store
        .gateway_grant(&cast.judge, &[ONE], true, Admit, id(0xb0))
        .await
        .unwrap();
    for (session, origin, fresh) in [
        (&cast.judge, ONE, 0xb1),
        (&cast.judge, TWO, 0xb2),
        (&cast.rival, TWO, 0xb3),
    ] {
        assert_eq!(admin(store, session, origin, fresh).await, Ok(id(fresh)));
    }
    let before = [
        store.last_revocation(ONE).await.unwrap(),
        store.last_revocation(TWO).await.unwrap(),
    ];
    // A search takes nothing away, nor does a pair for whom there is no host.
    cast.room(store, 0).await;
    for (session, key) in [(&cast.judge, 0xb8), (&cast.rival, 0xb9)] {
        assert!(matches!(
            queue(store, session, join(key, 1)).await.unwrap(),
            QueueState::Waiting { .. }
        ));
    }
    assert_eq!(act(store, &cast.judge, ONE).await, Ok(id(0xb1)));
    assert_eq!(act(store, &cast.judge, TWO).await, Ok(id(0xb2)));
    assert_eq!(act(store, &cast.rival, TWO).await, Ok(id(0xb3)));

    cast.room(store, 1).await;
    let seated = queue(store, &cast.rival, Request::Status).await.unwrap();
    assert!(matches!(seated, QueueState::Assigned { .. }));
    assert_eq!(told(store, ONE, before[0]).await, [id(0xb1)]);
    assert_eq!(told(store, TWO, before[1]).await, [id(0xb2), id(0xb3)]);
    // Playing at a gateway is another session there, and goes on.
    let still = store
        .gateway_grant(&cast.judge, &[ONE], true, Admit, id(0xb4))
        .await
        .unwrap();
    assert_eq!(still.sid, playing.sid);
    for origin in [ONE, TWO] {
        for session in [&cast.judge, &cast.rival] {
            assert_eq!(
                admin(store, session, origin, 0xb5).await,
                Err(Error::Conflict)
            );
            assert_eq!(act(store, session, origin).await, Err(Error::Conflict));
        }
    }
    // The right was never gone, so the match's end gives a session of its own again.
    cast.over(store, seated).await;
    assert_eq!(act(store, &cast.judge, ONE).await, Err(Error::Rejected));
    assert_eq!(admin(store, &cast.judge, ONE, 0xb6).await, Ok(id(0xb6)));
}

/// A token begun beside the reservation: the match is made in any case, and no `admin`
/// `sid` of its people is left.
async fn a_grant_beside_a_reservation_is_seen_or_waits(
    store: &AccountStore,
    db: &DatabaseConnection,
    cast: &Cast<'_>,
) {
    // The reservation first: at the stream it ends the first `sid` on, it holds the
    // session, and a grant for another gateway waits for it and finds the match.
    let before = store.last_revocation(ONE).await.unwrap();
    queue(store, &cast.judge, join(0xba, 1)).await.unwrap();
    let (seated, (granted, acted)) = one_behind_the_other(
        db,
        ONE,
        Box::pin(queue(store, &cast.rival, join(0xbb, 2))),
        Box::pin(async {
            tokio::join!(
                admin(store, &cast.judge, TWO, 0xb7),
                act(store, &cast.judge, ONE)
            )
        }),
    )
    .await;
    assert_eq!(granted, Err(Error::Conflict));
    assert_eq!(acted, Err(Error::Conflict));
    assert_eq!(told(store, ONE, before).await, [id(0xb6)]);
    cast.over(store, seated.unwrap()).await;

    // The grant first: the reservation waits for it and ends the `sid` it made.
    let before = store.last_revocation(TWO).await.unwrap();
    queue(store, &cast.judge, join(0xbc, 1)).await.unwrap();
    let (granted, seated) = one_behind_the_other(
        db,
        TWO,
        Box::pin(admin(store, &cast.judge, TWO, 0xbd)),
        Box::pin(queue(store, &cast.rival, join(0xbe, 2))),
    )
    .await;
    assert_eq!(granted, Ok(id(0xbd)));
    assert_eq!(told(store, TWO, before).await, [id(0xbd)]);
    cast.over(store, seated.unwrap()).await;
}

/// Somebody who searched and signed out is matched, and signs in again beside that: the
/// sign-in waits for the reservation, and the new session finds the match.
async fn a_sign_in_beside_a_reservation_waits(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    cast: &mut Cast<'_>,
    rival: Identity,
) {
    assert_eq!(admin(store, &cast.judge, ONE, 0xc0).await, Ok(id(0xc0)));
    let before = store.last_revocation(ONE).await.unwrap();
    queue(store, &cast.rival, join(0xc1, 1)).await.unwrap();
    store.logout(&cast.rival).await.unwrap();
    let (seated, (session, granted)) = one_behind_the_other(
        db,
        ONE,
        Box::pin(queue(store, &cast.judge, join(0xc2, 2))),
        Box::pin(async {
            let session = login(store, keys, rival).await;
            let granted = admin(store, &session, TWO, 0xc3).await;
            (session, granted)
        }),
    )
    .await;
    assert_eq!(granted, Err(Error::Conflict));
    assert_eq!(told(store, ONE, before).await, [id(0xc0)]);
    cast.rival = session;
    cast.over(store, seated.unwrap()).await;
}
