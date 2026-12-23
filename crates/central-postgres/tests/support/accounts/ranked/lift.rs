//! The one-time lift of the decks that began at 150 (22.12.2026): the dry run
//! writes nothing, the run writes what the dry run counted and nothing else,
//! a second run changes nothing, and it can be taken back.
use super::DatabaseConnection;
use central_api::ranked::{DeckResult, League, Rank};
use central_postgres::{DeckLift, lift_decks, unlift_decks};
use sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait, Value};
use std::time::Duration;

const FIRST: [u8; 32] = [0xd1; 32];
const SECOND: [u8; 32] = [0xd2; 32];
/// An edit of the first deck that lost half its cards and stands low for it.
const REBUILT: [u8; 32] = [0xd3; 32];
/// A list first played after the lift.
const LATER: [u8; 32] = [0xd5; 32];
/// A list first played in the second week, and the same with another sideboard.
const WEEKLY: [u8; 32] = [0xd4; 32];
const SIDED: [u8; 32] = [0xd6; 32];
/// The other account's only deck.
const OTHER: [u8; 32] = [0xdd; 32];
/// The two accounts' tags.
const LIFTED: i32 = 600_000_301;
const RIVAL: i32 = 600_000_302;

async fn execute(db: &DatabaseConnection, sql: &str, values: Vec<Value>) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        values,
    ))
    .await
    .unwrap();
}

async fn text(db: &DatabaseConnection, sql: &str) -> String {
    db.query_one_raw(Statement::from_string(DbBackend::Postgres, sql))
        .await
        .unwrap()
        .unwrap()
        .try_get_by_index(0)
        .unwrap()
}

/// One settled game of the lifted account's deck against a placed 1500 one.
#[derive(Clone, Copy)]
struct Game {
    minute: i32,
    deck: [u8; 32],
    /// Its Elo before and after, and its placement games after.
    elo: [i32; 2],
    games: u8,
    won: bool,
}

fn receipt(elo: [i32; 2], games: u8, placed: bool) -> String {
    let rank = |placed| Rank {
        league: if placed {
            League::Paper
        } else {
            League::Unranked
        },
        division: None,
        champion_place: None,
    };
    let result = DeckResult {
        before: rank(placed),
        after: rank(games == 10),
        elo: elo[1],
        delta: elo[1] - elo[0],
        placement_games: games,
    };
    String::from_utf8(central_api::encode(&result).unwrap()).unwrap()
}

async fn play(db: &DatabaseConnection, game: Game) {
    play_in(db, "standard", game).await;
}

async fn play_in(db: &DatabaseConnection, format: &str, game: Game) {
    let mark: i16 = if game.won { 1 } else { -1 };
    execute(
        db,
        "WITH played AS (
           INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,
             claimed_a,claimed_b,start_fingerprint,host_id,ranked_epoch,origin,state,game_id,outcome,finished_at)
           SELECT s.id,$6,a.id,b.id,$1,decode(repeat('dd',32),'hex'),true,true,decode(repeat('00',32),'hex'),
             pg_catalog.uuidv7(),1,'https://lift.test','finished',pg_catalog.uuidv7(),CASE WHEN $2=1 THEN 1 ELSE 2 END,now()
           FROM central_identity.ranked_seasons s,central_identity.accounts a,central_identity.accounts b
           WHERE s.ends_at IS NULL AND a.tag=600000301 AND b.tag=600000302 RETURNING id,account_a,account_b)
         INSERT INTO central_identity.ranked_receipts(match_id,account_id,format,opponent_id,settled_at,
           opponent_established,elo_gap,outcome,elo,delta,before_rank,after_rank,deck_result)
         SELECT p.id,seat.me,$6,seat.other,'2026-01-05 10:00 UTC'::timestamptz+$3*interval '1 minute',
           true,0,seat.mark,1500,0,'{}','{}',seat.deck::jsonb
         FROM played p CROSS JOIN LATERAL (VALUES
           (p.account_a,p.account_b,$2::smallint,$4::text),(p.account_b,p.account_a,-$2::smallint,$5::text)) seat(me,other,mark,deck)",
        vec![
            game.deck.to_vec().into(),
            mark.into(),
            game.minute.into(),
            receipt(game.elo, game.games, false).into(),
            receipt([1500, 1500], 10, true).into(),
            format.into(),
        ],
    )
    .await;
}

async fn deck(db: &DatabaseConnection, tag: i32, key: [u8; 32], card: &str, elo: i32) {
    let first = [FIRST, OTHER].contains(&key);
    execute(
        db,
        "INSERT INTO central_identity.ranked_deck_versions
           (account_id,format,version,cards,copies,elo,initial_pool,anchor,first_season)
         SELECT a.id,'standard',$1,$2::jsonb,60,$3,$4,CASE WHEN $4 THEN $3 END,s.id
         FROM central_identity.accounts a,central_identity.ranked_seasons s
         WHERE a.tag=$5 AND s.ends_at IS NULL",
        vec![
            key.to_vec().into(),
            card.into(),
            elo.into(),
            first.into(),
            tag.into(),
        ],
    )
    .await;
}

/// A deck's row of a season: its games are the minutes `from` to `to`.
async fn record(db: &DatabaseConnection, key: [u8; 32], open: bool, elo: i32, minutes: [i32; 2]) {
    let tag = if key == OTHER { RIVAL } else { LIFTED };
    execute(
        db,
        "INSERT INTO central_identity.ranked_deck_ratings
           (season_id,account_id,format,version,elo,games,season_games,wins,first_at,last_at)
         SELECT s.id,a.id,'standard',$1,$2,$4-$3+1,$4-$3+1,$4-$3+1,
           '2026-01-05 10:00 UTC'::timestamptz+$3*interval '1 minute',
           '2026-01-05 10:00 UTC'::timestamptz+$4*interval '1 minute'
         FROM central_identity.accounts a,central_identity.ranked_seasons s
         WHERE a.tag=$6 AND CASE WHEN $5 THEN s.ends_at IS NULL ELSE s.name='Lift era' END",
        vec![
            key.to_vec().into(),
            elo.into(),
            minutes[0].into(),
            minutes[1].into(),
            open.into(),
            tag.into(),
        ],
    )
    .await;
}

async fn fixture(db: &DatabaseConnection) {
    // Decks of other suites have no receipts to play again.
    db.execute_unprepared(
        "DELETE FROM central_identity.ranked_deck_versions;
         INSERT INTO central_identity.ranked_seasons(starts_at,ends_at,name)
         VALUES ('1990-01-01 UTC','1991-01-01 UTC','Lift era');
         INSERT INTO central_identity.accounts(legacy_id,username_key,display_name,display_name_at,tag)
         SELECT 'liftfixture'||i,'liftfixture'||i,'Lifted',now(),600000300+i FROM generate_series(1,2)i;
         INSERT INTO central_identity.ranked_ratings(season_id,format,account_id,elo,games,wins)
         SELECT s.id,'standard',a.id,1621,14,14 FROM central_identity.accounts a,central_identity.ranked_seasons s
         WHERE a.tag=600000301 AND s.ends_at IS NULL",
    )
    .await
    .unwrap();
    let cards = |parts: &[(u8, u16)]| {
        let list: Vec<_> = parts
            .iter()
            .map(|(card, copies)| format!("\"{}\":{copies}", format!("{card:02x}").repeat(32)))
            .collect();
        format!("{{{}}}", list.join(","))
    };
    deck(db, LIFTED, FIRST, &cards(&[(0xa1, 60)]), 1480).await;
    record(db, FIRST, true, 1480, [1, 1]).await;
    play(
        db,
        Game {
            minute: 1,
            deck: FIRST,
            elo: [1500, 1480],
            games: 1,
            won: false,
        },
    )
    .await;
    // Ten games of the second deck as the earlier rule settled them.
    deck(db, LIFTED, SECOND, &cards(&[(0xa2, 60)]), 350).await;
    record(db, SECOND, true, 350, [2, 11]).await;
    record(db, SECOND, false, 333, [2, 6]).await;
    let mut elo = 150;
    for game in 0..10_u8 {
        let won = game % 2 == 0;
        let next = if won { elo + 40 } else { elo };
        play(
            db,
            Game {
                minute: 2 + i32::from(game),
                deck: SECOND,
                elo: [elo, next],
                games: game + 1,
                won,
            },
        )
        .await;
        elo = next;
    }
    assert_eq!(elo, 350);
    deck(db, LIFTED, REBUILT, &cards(&[(0xa1, 30), (0xa3, 30)]), 1063).await;
    record(db, REBUILT, true, 1063, [12, 12]).await;
    deck(db, RIVAL, OTHER, &cards(&[(0xa4, 60)]), 1500).await;
    record(db, OTHER, true, 1500, [1, 12]).await;
    play(
        db,
        Game {
            minute: 12,
            deck: REBUILT,
            elo: [1081, 1063],
            games: 2,
            won: false,
        },
    )
    .await;
}

const STATE: &str = "SELECT string_agg(concat_ws(' ',encode(substr(v.version,1,1),'hex'),v.elo,COALESCE(o.owed,0),v.anchor,
     d.elo,d.league,d.division,d.games),E'\\n' ORDER BY v.version,s.starts_at)
   FROM central_identity.ranked_deck_versions v JOIN central_identity.ranked_deck_ratings d USING (account_id,format,version)
   LEFT JOIN central_identity.ranked_deck_deductions o USING (account_id,format,version)
   JOIN central_identity.ranked_seasons s ON s.id=d.season_id";
/// All a lift must leave alone.
const REST: &str = "SELECT md5(concat(
     (SELECT string_agg(r::text,'|' ORDER BY r.match_id,r.account_id) FROM central_identity.ranked_receipts r),
     (SELECT string_agg(m::text,'|' ORDER BY m.id) FROM central_identity.ranked_matches m),
     (SELECT string_agg(p::text,'|' ORDER BY p.account_id,p.season_id,p.format) FROM central_identity.ranked_ratings p),
     (SELECT string_agg(d::text,'|' ORDER BY d.account_id,d.version) FROM central_identity.ranked_deck_ratings d
      JOIN central_identity.ranked_seasons s ON s.id=d.season_id WHERE s.ends_at IS NOT NULL)))";

/// Three more games on the second deck's record than there are receipts for:
/// they count as lost, twelve points each.
async fn incomplete(db: &DatabaseConnection) {
    let add = |games: i32| {
        format!(
            "UPDATE central_identity.ranked_deck_ratings SET games=games+({games}),losses=losses+({games})
             WHERE elo=350 AND games+losses>0"
        )
    };
    let whole = lift_decks(db, false).await.unwrap().formats["standard"].clone();
    db.execute_unprepared(&add(3)).await.unwrap();
    let less = lift_decks(db, false).await.unwrap().formats["standard"].clone();
    db.execute_unprepared(&add(-3)).await.unwrap();
    assert_eq!((whole.incomplete, whole.missing_games), (0, 0));
    assert_eq!((less.incomplete, less.missing_games), (1, 3));
    assert_eq!(less.largest, whole.largest - 36);
}

/// Had the weekly count held for these games already, the deck's last one
/// would be the eleventh between the two accounts and its loss half.
async fn counted(db: &DatabaseConnection) {
    let turn = "UPDATE public.seaql_migrations SET applied_at=-applied_at
         WHERE version='m20261223_000079_deck_lines'";
    let largest = async || lift_decks(db, false).await.unwrap().formats["standard"].largest;
    let whole = largest().await;
    db.execute_unprepared(turn).await.unwrap();
    let half = largest().await;
    db.execute_unprepared(turn).await.unwrap();
    assert_eq!((whole, half), (1293, 1307));
}

/// A list first played since the lift that shares a quarter with the lifted
/// deck started from its new Elo: the deck then stays when the lift is taken
/// back. An unrelated one does not hold it.
async fn built_on(db: &DatabaseConnection) {
    let list = |shared: u16| {
        format!(
            r#"{{"{}":{shared},"{}":{}}}"#,
            "a2".repeat(32),
            "a5".repeat(32),
            60 - shared
        )
    };
    deck(db, LIFTED, LATER, &list(15), 900).await;
    execute(
        db,
        "INSERT INTO central_identity.ranked_deck_ratings
           (season_id,account_id,format,version,elo,games,season_games,wins,first_at,last_at)
         SELECT s.id,a.id,'standard',$1,900,1,1,1,clock_timestamp(),clock_timestamp()
         FROM central_identity.accounts a,central_identity.ranked_seasons s
         WHERE a.tag=$2 AND s.ends_at IS NULL",
        vec![LATER.to_vec().into(), LIFTED.into()],
    )
    .await;
    let state = text(db, STATE).await;
    let back = unlift_decks(db, true).await.unwrap();
    let standard = &back.formats["standard"];
    assert_eq!(
        (back.earlier, standard.built_on, standard.lifted),
        (1, 1, 0)
    );
    assert_eq!(text(db, STATE).await, state);
    execute(
        db,
        "UPDATE central_identity.ranked_deck_versions SET cards=$1::jsonb WHERE version=$2",
        vec![list(14).into(), LATER.to_vec().into()],
    )
    .await;
    let back = unlift_decks(db, false).await.unwrap();
    let standard = &back.formats["standard"];
    assert_eq!(
        (back.earlier, standard.built_on, standard.lifted),
        (1, 0, 1)
    );
    execute(
        db,
        "DELETE FROM central_identity.ranked_deck_versions WHERE version=$1",
        vec![LATER.to_vec().into()],
    )
    .await;
}

/// A deck in placement whose first game was the thirtieth of a week between
/// the two accounts, in two formats together, and its second the first that
/// counted nothing. Its third came after the next Monday and counts in full.
async fn a_full_week(db: &DatabaseConnection) {
    // Monday 12.01.2026, 00:00 UTC, in minutes from the first game's hour.
    const MONDAY: i32 = 6 * 1440 + 14 * 60;
    let turn = "UPDATE public.seaql_migrations SET applied_at=-applied_at
         WHERE version='m20261223_000079_deck_lines'";
    let filler = |minute: i32| Game {
        minute,
        deck: FIRST,
        elo: [1480, 1480],
        games: 1,
        won: true,
    };
    // One on Sunday at 23:59, then 29 from Monday 00:00 on.
    for minute in MONDAY - 1..MONDAY + 29 {
        let format = if minute % 9 == 0 {
            "standard"
        } else {
            "highlander"
        };
        play_in(db, format, filler(minute)).await;
    }
    let minutes = [MONDAY + 29, MONDAY + 30, MONDAY + 7 * 1440];
    // As they were settled: a quarter, nothing, and in full.
    let settled = [
        (WEEKLY, [150, 160], 1),
        (SIDED, [160, 160], 1),
        (WEEKLY, [160, 200], 2),
    ];
    for (minute, (deck, elo, games)) in minutes.into_iter().zip(settled) {
        let game = Game {
            minute,
            deck,
            elo,
            games,
            won: true,
        };
        play(db, game).await;
    }
    let cards = format!("{{\"{}\":60}}", "a5".repeat(32));
    deck(db, LIFTED, WEEKLY, &cards, 200).await;
    record(db, WEEKLY, true, 200, [minutes[0], minutes[0] + 2]).await;
    execute(
        db,
        "UPDATE central_identity.ranked_deck_ratings
         SET last_at='2026-01-05 10:00 UTC'::timestamptz+$1*interval '1 minute' WHERE version=$2",
        vec![minutes[2].into(), WEEKLY.to_vec().into()],
    )
    .await;
    db.execute_unprepared(turn).await.unwrap();
    let report = lift_decks(db, false).await.unwrap().formats["standard"].clone();
    db.execute_unprepared(turn).await.unwrap();
    // Every game is found, the second by its Elo and placement alone: from
    // 1750 to 1752, 1752 and 1760.
    assert_eq!(
        (report.meant, report.lifted, report.incomplete),
        (2, 2, 0),
        "{report:?}"
    );
    assert_eq!(report.largest, 1760 - 200);
}

pub(super) async fn run(db: &DatabaseConnection) {
    fixture(db).await;
    let (before, rest) = (text(db, STATE).await, text(db, REST).await);
    assert_eq!(
        before,
        "d1 1480 0 1480 1480 0 0 1\nd2 350 0 333 0 0 5\nd2 350 0 350 0 0 10\nd3 1063 0 1063 0 0 1\ndd 1500 0 1500 1500 0 0 12"
    );

    incomplete(db).await;
    counted(db).await;
    // A settlement is under way; a dry run neither waits for it nor holds it up.
    let settling = db.begin().await.unwrap();
    settling
        .execute_unprepared("SELECT pg_catalog.pg_advisory_xact_lock_shared(1862384219,3)")
        .await
        .unwrap();
    let dry = tokio::time::timeout(Duration::from_secs(30), lift_decks(db, false))
        .await
        .expect("a dry run waits for nobody")
        .unwrap();
    settling.rollback().await.unwrap();
    assert_eq!(text(db, STATE).await, before, "a dry run writes nothing");
    let mut expected = DeckLift {
        decks: 4,
        meant: 1,
        lifted: 1,
        median: 1293,
        largest: 1293,
        // The other account's 1500 led the table and now stands second.
        top: vec![2, 1],
        ..DeckLift::default()
    };
    // Two decks in placement, one in Bronze, and one from Paper to Silver.
    (expected.before[0], expected.after[0]) = (2, 2);
    (expected.before[1], expected.after[5]) = (1, 1);
    (expected.before[4], expected.after[4]) = (1, 1);
    assert_eq!(dry.formats["standard"], expected);
    assert_eq!(dry.earlier, 0);

    assert_eq!(lift_decks(db, true).await.unwrap(), dry);
    // Its Elo, its reference and its row of the running season; the closed
    // season's row, the first deck and the rebuilt one stand as they did.
    let lifted = "d1 1480 0 1480 1480 0 0 1\nd2 1643 0 1643 333 0 0 5\nd2 1643 0 1643 1643 4 1 10\nd3 1063 0 1063 0 0 1\ndd 1500 0 1500 1500 0 0 12";
    assert_eq!(text(db, STATE).await, lifted);
    assert_eq!(text(db, REST).await, rest);

    let again = lift_decks(db, true).await.unwrap();
    assert_eq!((again.earlier, again.formats["standard"].lifted), (1, 0));
    assert_eq!(text(db, STATE).await, lifted, "it is done once");
    built_on(db).await;
    assert_eq!(text(db, STATE).await, lifted);

    // Taken back after the deck won seven points more: those it keeps.
    db.execute_unprepared(
        "UPDATE central_identity.ranked_deck_versions SET elo=elo+7 WHERE elo=1643;
         UPDATE central_identity.ranked_deck_ratings SET elo=elo+7 WHERE elo=1643;",
    )
    .await
    .unwrap();
    let dry = unlift_decks(db, false).await.unwrap();
    let back = &dry.formats["standard"];
    assert_eq!((back.lifted, back.median, back.after[1]), (1, -1293, 1));
    assert_eq!(
        text(db, STATE).await,
        lifted
            .replace("1643 0 1643", "1650 0 1643")
            .replace("1643 4", "1650 4")
    );
    assert_eq!(unlift_decks(db, true).await.unwrap(), dry);
    assert_eq!(
        text(db, STATE).await,
        before
            .replace("d2 350 0 333", "d2 357 0 333")
            .replace("d2 350 0 350", "d2 357 0 357")
    );
    assert_eq!(text(db, REST).await, rest);
    assert_eq!(
        unlift_decks(db, true).await.unwrap().formats["standard"].lifted,
        0
    );
    a_full_week(db).await;
    db.execute_unprepared(
        "DELETE FROM central_identity.accounts WHERE legacy_id LIKE 'liftfixture%';
         DELETE FROM central_identity.ranked_seasons WHERE name='Lift era';",
    )
    .await
    .unwrap();
}
