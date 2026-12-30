//! The official host reads the profile and both seats in the same statement.
use super::{
    AccountStore, DatabaseConnection, Error, HOST, HostRequest, HostResponse, Official,
    PLAYED_PAGE, Person, Registered, Token, Uuid, api, sql,
};
use api::{PublicPlayedMatch, export::Verdict};

const PLAYER: &str = "SyntheticOne#51abcd";
const OTHER: &str = "SyntheticTwo#51abce";

fn request(handle: &str, before: Option<api::Id>) -> HostRequest {
    HostRequest::PublicPlayed {
        handle: handle.into(),
        before,
    }
}

async fn ask(
    store: &AccountStore,
    handle: &str,
    before: Option<api::Id>,
) -> (Vec<PublicPlayedMatch>, bool) {
    let response = store
        .ranked_host(Official(HOST), request(handle, before))
        .await
        .unwrap();
    let HostResponse::PublicPlayed { matches, more } = response else {
        panic!("expected the public page")
    };
    (matches, more)
}

// Give even the foreign, playing and void matches receipts. An inconsistent
// receipt alone must never suffice. Each receipt is from its seat's side.
async fn receipts(db: &DatabaseConnection, season: Uuid) {
    sql(db,
        "INSERT INTO central_identity.ranked_receipts(match_id,account_id,format,opponent_id,
           settled_at,opponent_established,elo_gap,outcome,delta,elo,before_rank,after_rank,deck_result)
         SELECT m.id,s.account,m.format,s.other,'2005-04-03 23:59:59 UTC',true,700,
                s.mark,s.mark*17,1700+s.mark*17,'{}','{}','{}'
         FROM central_identity.ranked_matches m
         CROSS JOIN LATERAL (SELECT CASE WHEN m.outcome=0 THEN 0 ELSE 1 END AS result) a
         CROSS JOIN LATERAL (VALUES (m.account_a,m.account_b,a.result),(m.account_b,m.account_a,-a.result)) s(account,other,mark)
         WHERE m.season_id=$1 ON CONFLICT DO NOTHING",
        vec![season.into()]).await;
}

async fn show(db: &DatabaseConnection, person: &Person, shown: bool) {
    sql(
        db,
        "UPDATE central_identity.accounts SET public_profile=$2 WHERE id=$1",
        vec![person.account.into(), shown.into()],
    )
    .await;
}

pub(super) async fn visibility(
    store: &AccountStore,
    db: &DatabaseConnection,
    season: Uuid,
    [me, rival, third]: [&Person; 3],
    [first, second]: [api::Id; 2],
    foreign: &Token,
) {
    for (person, name, tag) in [
        (me, "SyntheticOne", 0x51_abcd_i32),
        (rival, "SyntheticTwo", 0x51_abce),
        (third, "SyntheticThree", 0x51_abcf),
    ] {
        sql(
            db,
            "UPDATE central_identity.accounts SET display_name=$2,tag=$3,display_name_at=now(),
            public_profile=true WHERE id=$1",
            vec![person.account.into(), name.into(), tag.into()],
        )
        .await;
    }
    let empty = (Vec::new(), false);
    assert_eq!(ask(store, PLAYER, None).await, empty, "no receipts yet");
    receipts(db, season).await;
    assert_eq!(
        store
            .ranked_host(Registered(foreign), request(PLAYER, None))
            .await,
        Err(Error::Rejected)
    );
    for bad in [
        "SyntheticOne#51ABCD",
        "SyntheticOne",
        "",
        "SyntheticOne#051abcd",
    ] {
        assert_eq!(
            store.ranked_host(Official(HOST), request(bad, None)).await,
            Err(Error::Rejected)
        );
    }
    show(db, me, false).await;
    assert!(matches!(
        store.public_profile(PLAYER).await,
        Err(Error::Rejected)
    ));
    for name in [PLAYER, "SyntheticThree#51abcf", "Missing#51abcd"] {
        assert_eq!(ask(store, name, None).await, empty);
        assert_eq!(ask(store, name, Some(second)).await, empty);
    }
    show(db, me, true).await;
    for (name, opponent, seats) in [(PLAYER, OTHER, [1, 0]), (OTHER, PLAYER, [0, 1])] {
        let (games, more) = ask(store, name, None).await;
        assert!(!more);
        assert_eq!(
            games.iter().map(|g| (g.game, g.seat)).collect::<Vec<_>>(),
            [(second, seats[0]), (first, seats[1])]
        );
        let history = store.player_games(name, None).await.unwrap();
        for g in &games {
            assert_eq!(g.opponent.handle.as_deref(), Some(opponent));
            assert!(!g.opponent.ai);
            assert_eq!(
                g.result,
                if g.seat == 0 {
                    Verdict::Won
                } else {
                    Verdict::Lost
                }
            );
            let receipt = history
                .page
                .games
                .iter()
                .find(|r| r.result == g.result)
                .unwrap();
            assert_eq!(
                (g.day, g.format, g.delta, g.elo),
                (receipt.day, receipt.format, receipt.delta, receipt.elo)
            );
        }
        assert_eq!(
            ask(store, name, Some(second)).await,
            (games[1..].to_vec(), false)
        );
    }
    show(db, rival, false).await;
    let (hidden, more) = ask(store, PLAYER, None).await;
    assert_eq!((hidden.len(), more), (2, false));
    assert!(
        hidden
            .iter()
            .all(|g| g.opponent.handle.is_none() && !g.opponent.ai)
    );
    assert_eq!(ask(store, OTHER, None).await, empty);
}

pub(super) async fn ai(store: &AccountStore) {
    // The person's switch was off. An AI profile is always public.
    let (games, _) = ask(store, PLAYER, None).await;
    assert_eq!(games.len(), 2);
    assert!(
        games
            .iter()
            .all(|g| g.opponent.ai && g.opponent.handle.as_deref() == Some(OTHER))
    );
    assert_eq!(ask(store, OTHER, None).await.0.len(), 2);
}

pub(super) async fn pages(
    store: &AccountStore,
    db: &DatabaseConnection,
    season: Uuid,
    me: &Person,
    [first, second]: [api::Id; 2],
) {
    receipts(db, season).await;
    let (newest, more) = ask(store, PLAYER, None).await;
    assert_eq!((newest.len(), more), (PLAYED_PAGE, true));
    assert!(
        newest
            .iter()
            .all(|g| g.result == Verdict::Drawn && g.delta == 0)
    );
    assert!(newest.windows(2).all(|p| p[0].game > p[1].game));
    let last = newest.last().unwrap().game;
    assert!(last > second);
    show(db, me, false).await;
    assert_eq!(ask(store, PLAYER, Some(last)).await, (vec![], false));
    show(db, me, true).await;
    let (rest, more) = ask(store, PLAYER, Some(last)).await;
    assert!(!more);
    assert_eq!(
        rest.iter().map(|g| g.game).collect::<Vec<_>>(),
        [second, first]
    );
    assert_eq!(ask(store, PLAYER, Some(first)).await, (vec![], false));
}
