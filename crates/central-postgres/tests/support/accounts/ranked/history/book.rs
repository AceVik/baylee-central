//! A public read, a simultaneous withdrawal, and the next read.
use super::{Fixture, Person, Token, sql, statement};
use central_api::{
    Error,
    book::{Cover, DeckCover},
};
use central_postgres::Session;
use sea_orm::{ConnectionTrait, TransactionTrait};

fn cover() -> DeckCover {
    DeckCover {
        id: "0195f1d0-0102-7000-8000-0123456789ab".into(),
        fingerprint: Some("01".repeat(32)),
        cover: Cover {
            name: "Synthetic cover".into(),
            format: "commander".into(),
            colours: 21,
            commanders: vec!["00000000-0000-4000-8000-000000000001".into()],
            printing: Some("00000000-0000-4000-8000-000000000002".into()),
            last_played: Some(12_112),
        },
    }
}

fn selection() -> Vec<DeckCover> {
    let mut entries = vec![cover()];
    for (n, format) in [
        "commander",
        "commander",
        "legacy",
        "next-2",
        "none",
        "standard",
    ]
    .into_iter()
    .enumerate()
    {
        let mut copy = cover();
        copy.id = format!("0195f1d0-0102-7000-8000-0123456789a{n}");
        copy.cover.name = format!("Copy {n}");
        copy.cover.format = format.into();
        if n > 0 && format != "standard" {
            copy.fingerprint = None;
        }
        entries.push(copy);
    }
    entries
}

async fn ratings(f: &Fixture<'_>, me: &Person) {
    for (i, id) in f.seasons.iter().enumerate() {
        let games = if i == 0 { 10_i32 } else { 12 };
        sql(f.db,
            "INSERT INTO central_identity.ranked_ratings
             (season_id,format,account_id,elo,games,wins,league,division,first_at,last_at)
             SELECT id,'commander',$2,1720,$3,$3,5,2,starts_at,starts_at FROM central_identity.ranked_seasons WHERE id=$1",
            vec![(*id).into(),me.account.into(),games.into()]).await;
    }
    sql(f.db,
        "WITH versions AS (
           INSERT INTO central_identity.ranked_deck_versions
             (account_id,format,version,cards,copies,elo,initial_pool,first_season)
           SELECT $1,'commander',decode(repeat(lpad(to_hex(i),2,'0'),32),'hex'),'{}',60,1800-i,false,$2
           FROM generate_series(1,11) i RETURNING *)
         INSERT INTO central_identity.ranked_deck_ratings
           (season_id,account_id,format,version,elo,games,season_games,wins,league,division)
         SELECT first_season,account_id,format,version,elo,10,10,10,5,2 FROM versions",
        vec![me.account.into(),f.seasons[1].into()]).await;
}

// Exercise the migration independently of the wire validator. The first
// cover has a version, the third has none.
async fn constraints(f: &Fixture<'_>, me: &Person) {
    for (position, format) in [
        (1_i16, "modern"),
        (3, "Legacy"),
        (3, ""),
        (3, "0123456789-abcdefghijklmn"),
        (3, "key\n"),
    ] {
        let changed = f.db.execute_raw(statement(
            "UPDATE central_identity.deck_covers SET format=$3 WHERE account_id=$1 AND position=$2",
            vec![me.account.into(), position.into(), format.into()],
        )).await;
        assert!(changed.is_err());
    }
}

pub(super) async fn exercise(f: &Fixture<'_>, me: &Person, other: &Person, token: &Token) {
    let store = f.store;
    let session = Session::Native(token);
    let handle = me.handle();
    let first = store.own_deck_covers(session).await.unwrap();
    let input = selection();
    let put = || store.put_deck_covers(session, first.revision, &input);
    let (a, b) = tokio::join!(put(), put());
    let saved = first.revision + 1;
    assert!(
        (a, b) == (Ok(saved), Err(Error::Conflict)) || (b, a) == (Ok(saved), Err(Error::Conflict))
    );
    constraints(f, me).await;
    let mut invalid = selection();
    invalid[3].fingerprint = cover().fingerprint;
    assert_eq!(
        store.put_deck_covers(session, saved, &invalid).await,
        Err(Error::Rejected)
    );
    let mine = store.own_deck_covers(session).await.unwrap();
    assert!(mine.revision == saved && mine.covers == input);
    let mut invalid = cover();
    invalid.cover.last_played = Some(2_932_896);
    assert_eq!(
        store.put_deck_covers(session, saved, &[invalid]).await,
        Err(Error::Rejected)
    );
    assert!(
        store
            .player_decks(&other.handle())
            .await
            .unwrap()
            .covers
            .is_empty()
    );
    assert!(
        store
            .player_seasons(&handle)
            .await
            .unwrap()
            .seasons
            .is_empty()
    );
    assert!(
        store.player_decks(&handle).await.unwrap().covers[0]
            .deck
            .is_none()
    );
    ratings(f, me).await;
    public_records(f, &handle).await;
    withdraw(f, me, token).await;
    let empty = store.own_deck_covers(session).await.unwrap();
    assert!(empty.covers.is_empty() && empty.revision > saved);
    for name in [&handle, "invalid", "NobodyHere#1fff"] {
        assert!(matches!(
            store.player_decks(name).await,
            Err(Error::Rejected)
        ));
        assert!(matches!(
            store.player_seasons(name).await,
            Err(Error::Rejected)
        ));
    }
    assert_eq!(
        store.put_deck_covers(session, empty.revision, &input).await,
        Err(Error::Rejected)
    );
    store.show_profile(session, true).await.unwrap();
    assert_eq!(
        store.put_deck_covers(session, saved, &input).await,
        Err(Error::Conflict)
    );
    let new = store
        .put_deck_covers(session, empty.revision, &input)
        .await
        .unwrap();
    store.put_deck_covers(session, new, &[]).await.unwrap();
    assert!(store.player_decks(&handle).await.unwrap().covers.is_empty());
    store
        .put_deck_covers(session, new + 1, &input)
        .await
        .unwrap();
    current(f, me, other).await;
}

async fn current(f: &Fixture<'_>, me: &Person, other: &Person) {
    for (account, elo) in [(me.account, 1740_i32), (other.account, 1710)] {
        sql(
            f.db,
            "INSERT INTO central_identity.ranked_ratings
             (season_id,format,account_id,elo,games,wins,league,division)
             SELECT id,'commander',$1,$2,13,13,5,2 FROM central_identity.ranked_seasons
             WHERE starts_at<=now() AND (ends_at IS NULL OR ends_at>now())",
            vec![account.into(), elo.into()],
        )
        .await;
    }
    let ours = f.store.player_seasons(&me.handle()).await.unwrap();
    let theirs = f.store.player_seasons(&other.handle()).await.unwrap();
    assert_eq!(ours.seasons.len(), 3);
    let player = &ours.seasons[0].formats[0];
    assert_eq!(player.player.games, 1);
    let rival = &theirs.seasons[0].formats[0];
    assert!(player.place.unwrap() < rival.place.unwrap());
    assert_eq!(player.players, rival.players);
    assert!(player.players.unwrap() >= 2);
}

async fn public_records(f: &Fixture<'_>, handle: &str) {
    let store = f.store;
    let page = store.player_decks(handle).await.unwrap();
    let deck = page.covers[0].deck.unwrap();
    assert_ne!(deck, [1; 32]);
    assert_eq!(page.covers.len(), selection().len());
    assert_eq!(page.covers[1].deck, Some(deck));
    assert!(page.covers[2..].iter().all(|c| c.deck.is_none()));
    assert!(
        page.covers
            .iter()
            .zip(selection())
            .all(|(entry, source)| entry.cover == source.cover)
    );
    let read = store.player_seasons(handle).await.unwrap();
    for bytes in [
        central_api::encode(&page).unwrap(),
        central_api::encode(&read).unwrap(),
    ] {
        let text = String::from_utf8(bytes).unwrap();
        for secret in [
            "fingerprint",
            "version",
            "cards",
            &cover().id,
            cover().fingerprint.as_deref().unwrap(),
        ] {
            assert!(!text.contains(secret));
        }
    }
    assert_eq!(read.seasons.len(), 2);
    let last = &read.seasons[0];
    assert_eq!(last.season.id, f.seasons[1].into_bytes());
    let format = &last.formats[0];
    assert_eq!(
        (
            format.player.games,
            format.player.wins,
            format.players,
            format.place
        ),
        (2, 2, None, None)
    );
    assert_eq!(format.best, Some(format.player.rank));
    assert_eq!(format.decks.len(), 10);
    assert_eq!(format.decks[0].standing.deck, Some(deck));
    assert!(format.decks[0].cover.as_ref() == Some(&cover().cover));
    assert!(format.decks[1..].iter().all(|d| d.cover.is_none()));
    assert_eq!(read.seasons[1].formats[0].player.games, 10);
    assert!(read.seasons[1].formats[0].decks.is_empty());
}

// Hold the season query after the shared profile check. The read sees one
// complete pre-withdrawal snapshot, even as the writer deletes the list.
async fn withdraw(f: &Fixture<'_>, me: &Person, token: &Token) {
    let lock = f.db.begin().await.unwrap();
    lock.execute_unprepared("LOCK TABLE central_identity.ranked_seasons IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let handle = me.handle();
    let write = async {
        let mut waiting = false;
        for _ in 0..200 {
            let row = lock.query_one_raw(statement(
                "SELECT EXISTS (SELECT FROM pg_catalog.pg_locks WHERE relation='central_identity.ranked_seasons'::regclass
                 AND NOT granted AND mode='AccessShareLock') AS waiting",vec![])).await.unwrap().unwrap();
            waiting = row.try_get::<bool>("", "waiting").unwrap();
            if waiting {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert!(waiting);
        f.store
            .show_profile(Session::Native(token), false)
            .await
            .unwrap();
        lock.commit().await.unwrap();
    };
    let (before, ()) = tokio::join!(f.store.player_seasons(&handle), write);
    assert!(
        before.unwrap().seasons[0].formats[0].decks[0]
            .cover
            .is_some()
    );
}

pub(super) async fn deleted(f: &Fixture<'_>, me: &Person) {
    let row =
        f.db.query_one_raw(statement(
            "SELECT NOT EXISTS(SELECT FROM central_identity.deck_cover_lists WHERE account_id=$1)
           AND NOT EXISTS(SELECT FROM central_identity.deck_covers WHERE account_id=$1) AS gone",
            vec![me.account.into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert!(row.try_get::<bool>("", "gone").unwrap());
    assert!(matches!(
        f.store.player_decks(&me.handle()).await,
        Err(Error::Rejected)
    ));
}
