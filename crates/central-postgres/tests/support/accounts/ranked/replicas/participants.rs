//! Verify the mapping through the authenticated store entry point, including
//! reversed seat assignment and a host credential presented as a player.
use super::super::super::{config, revocation_race::wait_for_runtime_lock};
use super::{Error, Table, Token, api, r};
use central_api::profile;
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DbBackend, Statement, TransactionTrait, prelude::Uuid,
};

type Decks = [r::TableDeck; 2];

fn decks(match_id: api::Id, name: Option<&str>) -> r::SeatRequest {
    r::SeatRequest::TableDecks {
        placement_credit: true,
        match_id,
        title: name.map(str::to_owned),
    }
}

/// The titles at a table by seat: the second account's is "Island".
const TITLES: [&str; 2] = ["Forest", "Island"];

async fn read(table: &Table<'_>, token: &Token, id: api::Id, name: Option<&str>) -> Decks {
    let r::SeatResponse::TableDecks {
        match_id,
        format,
        decks,
    } = table.seat(token, decks(id, name)).await.unwrap()
    else {
        panic!("table decks")
    };
    assert_eq!((match_id, format), (id, api::Format::Highlander));
    decks
}

async fn runtime() -> DatabaseConnection {
    central_postgres::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
        .await
        .unwrap()
}

/// The only statements the runtime may make on the titles, and the bounds the
/// table keeps by itself. An operator's row passes the same bounds, so each
/// refusal below is its own rule's and not a missing match's.
pub(super) async fn stored(table: &Table<'_>, id: api::Id) {
    let matched = Uuid::from_bytes(id);
    let insert = |seat: i16, title: &str| {
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO central_identity.ranked_table_titles(match_id,seat,title) VALUES($1,$2,$3)",
            [matched.into(), seat.into(), title.into()],
        )
    };
    for (seat, title) in [
        (2, "Moon"),
        (-1, "Moon"),
        (0, ""),
        (0, " Moon"),
        (0, "Moon "),
        (0, "Mo\non"),
        (0, "Mo\u{85}on"),
        (0, &"ä".repeat(65)),
    ] {
        assert!(
            table.db.execute_raw(insert(seat, title)).await.is_err(),
            "{seat} {title:?}"
        );
    }
    let runtime = runtime().await;
    // A title drawn with joiners is no control character to the table either.
    runtime
        .execute_raw(insert(0, "Düne \u{1F469}\u{200D}\u{1F680}"))
        .await
        .unwrap();
    for refused in [
        "UPDATE central_identity.ranked_table_titles SET title='Other'",
        "UPDATE central_identity.ranked_table_titles SET seat=1",
        "DELETE FROM central_identity.ranked_table_titles",
        "TRUNCATE central_identity.ranked_table_titles",
    ] {
        assert!(
            runtime.execute_unprepared(refused).await.is_err(),
            "{refused}"
        );
    }
    runtime.close().await.unwrap();
    let removed = table
        .db
        .execute_unprepared("DELETE FROM central_identity.ranked_table_titles")
        .await
        .unwrap();
    assert_eq!(removed.rows_affected(), 1);
}

/// Before the game starts: each seat writes its own title once and reads back
/// that one alone.
pub(super) async fn titles(table: &Table<'_>, id: api::Id, second_seat: u8) {
    let tokens = table.seats.map(|(_, token)| token);
    for stranger in [table.observer, &table.first.token, &table.second.token] {
        for name in [None, Some("Foreign")] {
            assert_eq!(
                table.seat(stranger, decks(id, name)).await,
                Err(Error::Rejected)
            );
        }
    }
    for invalid in ["", "Deck\u{202e}name", &"ä".repeat(65)] {
        assert_eq!(
            table.seat(tokens[0], decks(id, Some(invalid))).await,
            Err(Error::Rejected)
        );
    }
    assert_eq!(read(table, tokens[0], id, None).await, Decks::default());
    // Both participants publish concurrently. No caller-supplied seat, and a
    // second title during a retry cannot feed a stream of messages.
    let (a, b) = tokio::join!(
        table.seat(tokens[0], decks(id, Some(TITLES[0]))),
        table.seat(tokens[1], decks(id, Some(TITLES[1]))),
    );
    a.unwrap();
    b.unwrap();
    for (account, token) in tokens.into_iter().enumerate() {
        let mut own = Decks::default();
        let seat = if account == 1 {
            second_seat
        } else {
            1 - second_seat
        };
        own[usize::from(seat)].title = Some(TITLES[account].into());
        for name in [None, Some("Changed")] {
            assert_eq!(read(table, token, id, name).await, own);
        }
    }
}

/// Once the host has started the game both seats read both titles, and only
/// they do.
pub(super) async fn started(table: &Table<'_>, id: api::Id, second_seat: u8) {
    let mut expected = TITLES.map(|title| Some(title.to_owned()));
    if second_seat == 0 {
        expected.swap(0, 1);
    }
    for (_, token) in table.seats {
        for name in [None, Some("Changed")] {
            let shown = read(table, token, id, name).await;
            assert_eq!(shown.map(|deck| deck.title), expected);
        }
    }
    let rated = table.rated().await;
    super::seated::playing(table, id, TITLES, rated).await;
    assert_eq!(
        table.seat(table.observer, decks(id, None)).await,
        Err(Error::Rejected)
    );
}

/// A player may still leave an assignment for nothing. What they read before
/// that must not tell them whether to: the opponent has written a title, the
/// player sees none, leaves, and the title is gone with the match. Another
/// title that waits for the row while the match ends finds it over.
pub(super) async fn scouted(table: &Table<'_>) {
    let key = 96;
    let assigned = table.start_pair(key).await;
    let id = assigned.match_id;
    let [(_, first), (_, second)] = table.seats;
    read(table, second, id, Some(TITLES[1])).await;
    assert_eq!(read(table, first, id, None).await, Decks::default());
    assert_eq!(kept(table, id).await, 1);

    let ending = table.db.begin().await.unwrap();
    ending
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT id FROM central_identity.ranked_matches WHERE id=$1 FOR NO KEY UPDATE",
            [Uuid::from_bytes(id).into()],
        ))
        .await
        .unwrap();
    // Only the runtime's own login sees what its statements wait for.
    let observer = runtime().await;
    let late = table.seat(first, decks(id, Some(TITLES[0])));
    let end = async {
        wait_for_runtime_lock(&observer, "FROM central_identity.ranked_matches m").await;
        ending
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "UPDATE central_identity.ranked_matches SET state='void',finished_at=clock_timestamp()
                 WHERE id=$1",
                [Uuid::from_bytes(id).into()],
            ))
            .await
            .unwrap();
        ending.commit().await.unwrap();
    };
    let (late, ()) = tokio::join!(late, end);
    observer.close().await.unwrap();
    assert_eq!(late, Err(Error::Rejected));
    closed(table, id).await;
    // The player's own way out of an assignment, unrated.
    let assigned = table.start_pair(key + 2).await;
    read(table, second, assigned.match_id, Some(TITLES[1])).await;
    assert_eq!(
        read(table, first, assigned.match_id, None).await,
        Decks::default()
    );
    let left = super::super::queue(
        table.store,
        first,
        api::Request::Cancel {
            key: super::super::id(key + 2),
        },
    )
    .await
    .unwrap();
    assert_eq!(left, api::QueueState::Idle);
    assert_eq!(table.receipt_count(assigned.match_id).await, 0);
    closed(table, assigned.match_id).await;
}

async fn kept(table: &Table<'_>, id: api::Id) -> i64 {
    table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT count(*) AS n FROM central_identity.ranked_table_titles WHERE match_id=$1",
            [Uuid::from_bytes(id).into()],
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "n")
        .unwrap()
}

/// The host has started the game, and neither deck has finished one before.
pub(super) async fn unrecorded(table: &Table<'_>, id: api::Id) {
    for (_, token) in table.seats {
        let shown = read(table, token, id, None).await;
        assert!(shown.iter().all(|deck| deck.standing.is_none()));
    }
}

/// One account's confirmed deck rating, read beside the operation under test.
async fn rated(table: &Table<'_>, account: api::Id) -> (i32, i32, i32) {
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT elo,wins,losses FROM central_identity.ranked_deck_ratings
             WHERE account_id=$1 AND format='highlander' AND games=1",
            [Uuid::from_bytes(account).into()],
        ))
        .await
        .unwrap()
        .expect("one settled duel");
    let value = |name| row.try_get::<i32>("", name).unwrap();
    (value("elo"), value("wins"), value("losses"))
}

/// The previous match settled with one win and one loss. The accounts keep
/// their own pools even if match allocation reverses their chair order. The
/// first account also owns a better and more recent deck in this format; the
/// host did not confirm that one here, so nobody is shown its record.
pub(super) async fn recorded(table: &Table<'_>, id: api::Id, second_seat: u8) {
    let other = Uuid::from_bytes(table.seats[0].0);
    table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "WITH version AS (
                 INSERT INTO central_identity.ranked_deck_versions
                     (account_id,format,version,cards,copies,elo,initial_pool,first_season)
                 SELECT account_id,format,decode(repeat('5a',32),'hex'),cards,copies,1999,false,first_season
                 FROM central_identity.ranked_deck_versions
                 WHERE account_id=$1 AND format='highlander' RETURNING account_id,first_season)
             INSERT INTO central_identity.ranked_deck_ratings
                 (season_id,account_id,format,version,elo,games,season_games,wins,last_at)
             SELECT first_season,account_id,'highlander',decode(repeat('5a',32),'hex'),1999,7,7,7,
                 clock_timestamp()+interval '1 minute' FROM version",
            [other.into()],
        ))
        .await
        .unwrap();
    let first = read(table, table.seats[0].1, id, None).await;
    assert_eq!(first, read(table, table.seats[1].1, id, None).await);
    let mut wins = 0;
    for (account, (account_id, _)) in table.seats.into_iter().enumerate() {
        let seat = if account == 1 {
            second_seat
        } else {
            1 - second_seat
        };
        let deck = &first[usize::from(seat)];
        assert_eq!(deck.title.as_deref(), Some(TITLES[account]));
        let s = deck
            .standing
            .as_ref()
            .expect("same pool as the settled duel");
        assert_eq!(s.format, api::Format::Highlander);
        assert_eq!(s.track, api::Track::Deck);
        assert!(s.deck.is_none());
        assert_eq!(s.games, 1);
        assert_eq!(s.placement_games, 1);
        let (elo, won, lost) = rated(table, account_id).await;
        assert_eq!(
            (s.elo, i64::from(s.wins), i64::from(s.losses)),
            (elo, won.into(), lost.into())
        );
        wins += s.wins;
    }
    assert_eq!(wins, 1);
    credited_readers(table, id, other, usize::from(1 - second_seat)).await;
    let removed = table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "DELETE FROM central_identity.ranked_deck_versions
             WHERE account_id=$1 AND version=decode(repeat('5a',32),'hex')",
            [other.into()],
        ))
        .await
        .unwrap();
    assert_eq!(removed.rows_affected(), 1);
}

async fn credited_readers(table: &Table<'_>, id: api::Id, account: Uuid, seat: usize) {
    // Change only the synthetic fixture as its owner. The runtime cannot
    // update credit. Restore the fixture before the next host settlement.
    let set_credit = |credit: i16| {
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.ranked_deck_ratings SET placement_credit=$2
         WHERE account_id=$1 AND format='highlander' AND games=1",
            vec![account.into(), credit.into()],
        )
    };
    let token = table.seats[0].1;
    table.db.execute_raw(set_credit(9)).await.unwrap();
    let modern = read(table, token, id, None).await;
    let s = modern[seat].standing.as_ref().unwrap();
    assert_eq!((s.career.games, s.placement_games), (1, 10));
    assert_ne!(s.rank.league, api::League::Unranked);
    let request = r::SeatRequest::TableDecks {
        match_id: id,
        title: None,
        placement_credit: false,
    };
    let encoded = central_api::encode(&request).unwrap();
    assert!(
        !std::str::from_utf8(&encoded)
            .unwrap()
            .contains("placement_credit")
    );
    let r::SeatResponse::TableDecks { decks: old, .. } = table
        .seat(token, central_api::decode(&encoded).unwrap())
        .await
        .unwrap()
    else {
        panic!("legacy table read")
    };
    assert!(old[seat].standing.is_none());
    assert_eq!(old[seat].title, modern[seat].title);
    assert_eq!(old[1 - seat], modern[1 - seat]);
    table.db.execute_raw(set_credit(0)).await.unwrap();

    // A game that counted nothing leaves the progress below the games, which
    // no reader takes. It still gets the title.
    let uncounted = |text: &str| {
        Statement::from_sql_and_values(DbBackend::Postgres, text, vec![account.into()])
    };
    let insert = uncounted(
        "INSERT INTO central_identity.ranked_deck_uncounted(season_id,account_id,format,version,games)
         SELECT season_id,account_id,format,version,1 FROM central_identity.ranked_deck_ratings
         WHERE account_id=$1 AND format='highlander' AND games=1",
    );
    let added = table.db.execute_raw(insert).await.unwrap();
    assert_eq!(added.rows_affected(), 1);
    let below = read(table, token, id, None).await;
    assert!(below[seat].standing.is_none());
    assert_eq!(below[seat].title, modern[seat].title);
    assert_eq!(below[1 - seat], modern[1 - seat]);
    let delete =
        uncounted("DELETE FROM central_identity.ranked_deck_uncounted WHERE account_id=$1");
    table.db.execute_raw(delete).await.unwrap();
}

pub(super) async fn run(table: &Table<'_>, id: api::Id, second_seat: u8) {
    titles(table, id, second_seat).await;
    let mut handles = [None, None];
    let request = r::SeatRequest::Participants { match_id: id };
    for (index, name) in ["Birch", "Laurel"].into_iter().enumerate() {
        let tag = 530_100_001 + i32::try_from(index).unwrap();
        let row = table.db.query_one_raw(Statement::from_sql_and_values(DbBackend::Postgres,
            "UPDATE central_identity.accounts SET display_name=$2, display_name_at=now(), tag=coalesce(tag,$3)
             WHERE id=$1 RETURNING tag",
            vec![Uuid::from_bytes(table.seats[index].0).into(), name.into(), tag.into()]))
            .await.unwrap().unwrap();
        let tag: i32 = row.try_get("", "tag").unwrap();
        let ordinal = if index == 1 {
            second_seat
        } else {
            1 - second_seat
        };
        handles[usize::from(ordinal)] = Some(profile::handle(name, u32::try_from(tag).unwrap()));
    }
    let expected = r::SeatResponse::Participants {
        match_id: id,
        seats: handles.clone(),
        ai: [None, None],
    };
    for (_, seat) in table.seats {
        assert_eq!(table.seat(seat, request.clone()).await.unwrap(), expected);
    }
    table.db.execute_raw(Statement::from_sql_and_values(DbBackend::Postgres,
        "UPDATE central_identity.accounts SET display_name=NULL, display_name_at=NULL WHERE id=$1",
        vec![Uuid::from_bytes(table.seats[1].0).into()]))
        .await.unwrap();
    handles[usize::from(second_seat)] = None;
    assert_eq!(
        table.seat(table.seats[0].1, request.clone()).await.unwrap(),
        r::SeatResponse::Participants {
            match_id: id,
            seats: handles,
            ai: [None, None],
        }
    );
    for stranger in [table.observer, &table.first.token, &table.second.token] {
        assert_eq!(
            table.seat(stranger, request.clone()).await,
            Err(Error::Rejected)
        );
    }
    assert_eq!(
        table
            .seat(
                table.observer,
                r::SeatRequest::Participants {
                    match_id: super::super::id(249),
                }
            )
            .await,
        Err(Error::Rejected)
    );
}

pub(super) async fn closed(table: &Table<'_>, id: api::Id) {
    for (_, seat) in table.seats {
        assert_eq!(
            table.seat(seat, decks(id, Some("Stale"))).await,
            Err(Error::Rejected)
        );
        assert_eq!(
            table.seat(seat, decks(id, None)).await,
            Err(Error::Rejected)
        );
        assert_eq!(
            table
                .seat(seat, r::SeatRequest::Participants { match_id: id })
                .await,
            Err(Error::Rejected)
        );
    }
    assert_eq!(kept(table, id).await, 0);
}
