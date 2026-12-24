//! The Advent award is derived: from the doors recorded for an account and
//! from nothing else.
use super::{DAY, Fixture, Player, YEAR, api, material, player};
use central_api::{
    Error,
    awards::{Medal, MedalKind},
    profile::handle,
};
use central_postgres::Session;
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value};

async fn sql(f: &Fixture<'_>, text: &str, values: Vec<Value>) {
    f.db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        text,
        values,
    ))
    .await
    .unwrap();
}

/// The Advent medal in the player's own answer.
async fn medal(f: &Fixture<'_>, player: &Player) -> Medal {
    let own = f
        .store
        .own_awards(Session::Native(&player.session))
        .await
        .unwrap();
    let found: Vec<_> = own
        .medals
        .iter()
        .filter(|medal| medal.kind == MedalKind::Advent)
        .copied()
        .collect();
    assert_eq!(found.len(), 1, "one medal, earned or not");
    found[0]
}

async fn attested(f: &Fixture<'_>, player: &Player, door: u8) {
    f.store
        .advent_official_complete(api::GatewayComplete {
            account_id: player.identity.account,
            year: YEAR,
            door,
        })
        .await
        .unwrap();
}

/// Twenty-three doors are no year, the last one makes it, and nothing done
/// to a door afterwards counts again or takes it away.
async fn one_year(f: &Fixture<'_>, player: &Player) {
    assert_eq!(medal(f, player).await, Medal::advent(0));
    // 24 December: every door but one, half of them by either way in.
    f.elapsed(23 * DAY).await;
    for door in 1..api::DOORS {
        if door % 2 == 0 {
            attested(f, player, door).await;
        } else {
            f.grant(player, door, 1).await;
        }
    }
    assert_eq!(medal(f, player).await, Medal::advent(0));
    // The last hours of 6 January still count for the campaign's year.
    f.elapsed(37 * DAY - 600).await;
    attested(f, player, api::DOORS).await;
    assert_eq!(medal(f, player).await, Medal::advent(1));
    // The same doors again, by the other way in.
    for door in 1..=api::DOORS {
        attested(f, player, door).await;
        f.grant(player, door, 1).await;
    }
    assert_eq!(medal(f, player).await, Medal::advent(1));
    // The campaign closes, and an operator corrects a door's content.
    f.elapsed(37 * DAY).await;
    let corrected = central_api::encode(&material::board(9)).unwrap();
    sql(
        f,
        "UPDATE central_identity.advent_doors SET puzzle=$2,hint1_en='Corrected' WHERE year=$1 AND door=3",
        vec![
            i16::try_from(YEAR).unwrap().into(),
            String::from_utf8(corrected).unwrap().into(),
        ],
    )
    .await;
    assert_eq!(medal(f, player).await, Medal::advent(1));
    // Somebody else's doors are somebody else's.
    assert_eq!(medal(f, &f.observer).await, Medal::advent(0));
}

/// A campaign of its own in `year` with its first `doors` doors.
async fn campaign(f: &Fixture<'_>, year: i16, doors: i16) {
    sql(
        f,
        "INSERT INTO central_identity.advent_campaigns(year,starts_at,closes_at,hero_id)
         SELECT $1,starts_at,closes_at,hero_id FROM central_identity.advent_campaigns WHERE year=$2",
        vec![year.into(), i16::try_from(YEAR).unwrap().into()],
    )
    .await;
    sql(
        f,
        "INSERT INTO central_identity.advent_doors(year,door,puzzle,hint1_de,hint1_en,hint2_de,hint2_en,art_id)
         SELECT $1,door,puzzle,hint1_de,hint1_en,hint2_de,hint2_en,art_id
         FROM central_identity.advent_doors WHERE year=$2 AND door<=$3",
        vec![
            year.into(),
            i16::try_from(YEAR).unwrap().into(),
            doors.into(),
        ],
    )
    .await;
}

async fn solve_all(f: &Fixture<'_>, player: &Player, year: i16) {
    sql(
        f,
        "INSERT INTO central_identity.advent_solutions(account_id,year,door)
         SELECT $1,year,door FROM central_identity.advent_doors WHERE year=$2",
        vec![player.account.into(), year.into()],
    )
    .await;
}

/// Only 24 doors make a year: a door a campaign never had cannot be
/// recorded, so a calendar that lacks one stays open for everybody.
async fn further_years(f: &Fixture<'_>, player: &Player) {
    campaign(f, 2111, 23).await;
    solve_all(f, player, 2111).await;
    assert!(
        f.db.execute_unprepared(&format!(
            "INSERT INTO central_identity.advent_solutions(account_id,year,door)
             VALUES('{}',2111,24)",
            player.account
        ))
        .await
        .is_err()
    );
    assert_eq!(medal(f, player).await, Medal::advent(1));
    campaign(f, 2112, 24).await;
    solve_all(f, player, 2112).await;
    let two = medal(f, player).await;
    assert_eq!(two, Medal::advent(2));
    assert_eq!((two.count, two.next), (2, Some(3)));
}

/// The award is as public as the player's other medals, and gone with the
/// account.
async fn shown_and_deleted(f: &Fixture<'_>, player: &Player) {
    let me = Session::Native(&player.session);
    let tag = 7;
    sql(
        f,
        "UPDATE central_identity.accounts
         SET display_name='Doorkeeper',tag=7,display_name_at=now() WHERE id=$1",
        vec![player.account.into()],
    )
    .await;
    let name = handle("Doorkeeper", tag);
    f.store.show_profile(me, true).await.unwrap();
    let shown = f.store.player_awards(&name).await.unwrap();
    assert_eq!(
        (shown.display_name.as_str(), shown.tag),
        ("Doorkeeper", tag)
    );
    assert_eq!(shown.awards, f.store.own_awards(me).await.unwrap());
    assert!(shown.awards.medals.contains(&Medal::advent(2)));
    f.store.show_profile(me, false).await.unwrap();
    assert_eq!(f.store.player_awards(&name).await, Err(Error::Rejected));
    f.store.show_profile(me, true).await.unwrap();
    sql(
        f,
        "DELETE FROM central_identity.accounts WHERE id=$1",
        vec![player.account.into()],
    )
    .await;
    assert_eq!(f.store.player_awards(&name).await, Err(Error::Rejected));
    assert_eq!(f.store.own_awards(me).await, Err(Error::Rejected));
    let left =
        f.db.query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT count(*) AS n FROM central_identity.advent_solutions WHERE account_id=$1",
            [player.account.into()],
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get::<i64>("", "n")
        .unwrap();
    assert_eq!(left, 0);
}

pub(super) async fn run(f: &Fixture<'_>, keys: &super::ServerKeys) {
    let keeper = player(f.store, keys, "adventdoorkeeper").await;
    one_year(f, &keeper).await;
    further_years(f, &keeper).await;
    shown_and_deleted(f, &keeper).await;
    f.db.execute_unprepared(
        "DELETE FROM central_identity.advent_doors WHERE year IN (2111,2112);
         DELETE FROM central_identity.advent_campaigns WHERE year IN (2111,2112);",
    )
    .await
    .unwrap();
}
