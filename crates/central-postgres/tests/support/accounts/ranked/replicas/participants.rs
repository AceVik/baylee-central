//! Verify the mapping through the authenticated store entry point, including
//! reversed seat assignment and a host credential presented as a player.
use super::{Error, Table, api, r};
use central_api::profile;
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

fn decks(match_id: api::Id, name: Option<&str>) -> r::SeatRequest {
    r::SeatRequest::TableDecks {
        match_id,
        title: name.map(str::to_owned),
    }
}

pub(super) async fn titles(table: &Table<'_>, id: api::Id, second_seat: u8) {
    let tokens = [table.seats[0].1, table.seats[1].1];
    for stranger in [table.observer, &table.first.token, &table.second.token] {
        assert_eq!(
            table.seat(stranger, decks(id, Some("Foreign"))).await,
            Err(Error::Rejected)
        );
    }
    for invalid in ["", "Deck\u{202e}name", &"ä".repeat(65)] {
        assert_eq!(
            table.seat(tokens[0], decks(id, Some(invalid))).await,
            Err(Error::Rejected)
        );
    }
    let empty = r::SeatResponse::TableDecks {
        match_id: id,
        format: api::Format::Highlander,
        decks: Default::default(),
    };
    assert_eq!(table.seat(tokens[0], decks(id, None)).await.unwrap(), empty);
    // Both participants publish concurrently. No caller-supplied seat, and a
    // second title during a retry cannot feed a stream of messages.
    let (a, b) = tokio::join!(
        table.seat(tokens[0], decks(id, Some("Forest"))),
        table.seat(tokens[1], decks(id, Some("Island"))),
    );
    a.unwrap();
    b.unwrap();
    let mut expected = [r::TableDeck::default(), r::TableDeck::default()];
    expected[usize::from(second_seat)].title = Some("Island".into());
    expected[usize::from(1 - second_seat)].title = Some("Forest".into());
    let both = r::SeatResponse::TableDecks {
        match_id: id,
        format: api::Format::Highlander,
        decks: expected,
    };
    for token in tokens {
        for request in [decks(id, None), decks(id, Some("Changed"))] {
            assert_eq!(table.seat(token, request).await.unwrap(), both);
        }
    }
}

/// The previous match settled with one win and one loss. The accounts keep
/// their own pools even if match allocation reverses their chair order.
pub(super) async fn recorded(table: &Table<'_>, id: api::Id) {
    let first = table.seat(table.seats[0].1, decks(id, None)).await.unwrap();
    assert_eq!(
        first,
        table.seat(table.seats[1].1, decks(id, None)).await.unwrap()
    );
    let r::SeatResponse::TableDecks { decks, .. } = first else {
        panic!("table records")
    };
    let mut wins = 0;
    for deck in decks {
        let s = deck.standing.expect("same pool as the settled duel");
        assert_eq!(s.format, api::Format::Highlander);
        assert_eq!(s.track, api::Track::Deck);
        assert!(s.deck.is_none());
        assert_eq!(s.games, 1);
        assert_eq!(s.placement_games, 1);
        assert_eq!(s.wins + s.losses, 1);
        wins += s.wins;
    }
    assert_eq!(wins, 1);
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
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT title_a IS NULL AND title_b IS NULL AS clean
         FROM central_identity.ranked_matches WHERE id=$1",
            [Uuid::from_bytes(id).into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert!(row.try_get::<bool>("", "clean").unwrap());
}
