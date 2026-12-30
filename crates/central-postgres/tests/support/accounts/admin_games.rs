//! Ranked games in the administration (`docs/administration.md`
//! §"Ranked games (18 December 2026)"): an administrator reads one
//! account's finished games and every finished game of a period, a page of
//! 50 at a time by the match id, filtered by format and by who sat at the
//! table; nobody else reads either. Reserved, playing and void matches are
//! never listed, and no answer carries a commitment, a deck, a start
//! fingerprint, a receipt's ranks or deck result, a login name or an AI's
//! profile, however distinctive the rows holding them. A deleted player's
//! matches go with its account, from the survivor's list too.
//!
//! The rows are written as the operator, with distinctive secrets, at times
//! no other suite's matches have (a thousand and two thousand days ago), so
//! the global list's pages are exactly this suite's.
use super::admin::browser;
use super::{AccountStore, DatabaseConnection, Error, ServerKeys, enroll};
use central_api::admin::games::{AdminGame, GameArranged, GameFilter, GameResult, GameSeats, SCAN};
use central_api::admin::{AdminAnswer, AiPlayerSettings};
use central_api::ranked::Format;
use central_api::ranked::ai::AiKind;
use central_api::wire::Identity;
use central_postgres::{Appointed, appoint_admin};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

const ORIGIN: &str = "https://games-host.example";
/// Bytes no answer may carry, each as JSON writes an array of them.
const COMMITMENT: u8 = 0xC3;
const FINGERPRINT: u8 = 0xF7;
const HOST: u8 = 0xA9;
/// Words no answer may carry.
const SECRETS: [&str; 8] = [
    "DECK-RESULT-SECRET",
    "RANK-BEFORE-SECRET",
    "RANK-AFTER-SECRET",
    "PLAYING-DECK-SECRET",
    "model:synthetic-model-7",
    "house:expert",
    "games-ada",
    "games-cleo",
];

fn statement(sql: &str, values: Vec<sea_orm::Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Postgres, sql, values)
}

async fn sql(db: &DatabaseConnection, text: &str, values: Vec<sea_orm::Value>) {
    db.execute_raw(statement(text, values)).await.unwrap();
}

async fn number(db: &DatabaseConnection, text: &str, values: Vec<sea_orm::Value>) -> i64 {
    db.query_one_raw(statement(text, values))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "n")
        .unwrap()
}

fn uuid(account: [u8; 16]) -> Uuid {
    Uuid::from_bytes(account)
}

/// A display name and a tag no account holds, for a person this suite made.
async fn named(db: &DatabaseConnection, identity: Identity, name: &str) -> [u8; 16] {
    sql(
        db,
        "UPDATE central_identity.accounts SET display_name = $2, display_name_at = pg_catalog.clock_timestamp(),
             tag = (SELECT min(t) FROM pg_catalog.generate_series(24576, 65535) t
                    WHERE NOT EXISTS (SELECT 1 FROM central_identity.accounts WHERE tag = t))
         WHERE id = $1",
        vec![uuid(identity.account).into(), name.into()],
    )
    .await;
    identity.account
}

/// What a row of the suite's matches holds beyond its players.
struct Made {
    /// `finished`, `playing`, `reserved` or `void`.
    state: &'static str,
    format: Format,
    /// 0 a draw, 1 the first seat won, 2 the second.
    outcome: i16,
    /// When it was made, as an interval from now.
    age: String,
    /// How long it took, in seconds.
    took: i64,
    /// How a match with an AI was made: `fill_in`, `carousel` or none.
    arranged: Option<&'static str>,
}

/// A match between `a` and `b` as `made` says, with its receipts when it is
/// finished, every secret column filled with what no answer may carry.
async fn made(db: &DatabaseConnection, a: [u8; 16], b: [u8; 16], made: &Made) -> [u8; 16] {
    let finished = matches!(made.state, "finished" | "void");
    let row = db
        .query_one_raw(statement(
            "WITH n AS (SELECT pg_catalog.uuidv7($1::interval) AS id)
             INSERT INTO central_identity.ranked_matches
                 (id, season_id, format, account_a, account_b, commitment_a, commitment_b,
                  claimed_a, claimed_b, deck_a, deck_b, start_fingerprint, host_id, ranked_epoch,
                  origin, state, game_id, outcome, created_at, finished_at)
             SELECT n.id, (SELECT id FROM central_identity.ranked_seasons ORDER BY starts_at LIMIT 1),
                 $2::text, $3::uuid, $4::uuid, $5::bytea, $5::bytea, true, true,
                 CASE WHEN $6::text = 'playing' THEN '[\"PLAYING-DECK-SECRET\"]'::jsonb END,
                 CASE WHEN $6::text = 'playing' THEN '[\"PLAYING-DECK-SECRET\"]'::jsonb END,
                 CASE WHEN $6::text <> 'reserved' THEN $7::bytea END, $8::uuid, 1, $9::text, $6::text,
                 CASE WHEN $6::text <> 'reserved' THEN pg_catalog.uuidv7() END,
                 CASE WHEN $6::text = 'finished' THEN $10::smallint END,
                 pg_catalog.uuid_extract_timestamp(n.id),
                 CASE WHEN $11::boolean THEN pg_catalog.uuid_extract_timestamp(n.id)
                     + pg_catalog.make_interval(secs => $12::double precision) END
             FROM n RETURNING id",
            vec![
                made.age.as_str().into(),
                made.format.as_str().into(),
                uuid(a).into(),
                uuid(b).into(),
                vec![COMMITMENT; 32].into(),
                made.state.into(),
                vec![FINGERPRINT; 32].into(),
                Uuid::from_bytes([HOST; 16]).into(),
                ORIGIN.into(),
                made.outcome.into(),
                finished.into(),
                made.took.into(),
            ],
        ))
        .await
        .unwrap()
        .unwrap();
    let id: Uuid = row.try_get("", "id").unwrap();
    if made.state == "finished" {
        sql(
            db,
            "INSERT INTO central_identity.ranked_receipts
                 (match_id, account_id, format, opponent_id, opponent_established, elo_gap,
                  outcome, elo, delta, before_rank, after_rank, deck_result)
             SELECT m.id, s.account, m.format, s.opponent, true, 0, s.mark, 1500 + s.mark * 9,
                 s.mark * 9, '{\"RANK-BEFORE-SECRET\":1}'::jsonb, '{\"RANK-AFTER-SECRET\":1}'::jsonb,
                 '{\"DECK-RESULT-SECRET\":1}'::jsonb
             FROM central_identity.ranked_matches m,
                 LATERAL (VALUES
                     (m.account_a, m.account_b, CASE m.outcome WHEN 1 THEN 1 WHEN 2 THEN -1 ELSE 0 END),
                     (m.account_b, m.account_a, CASE m.outcome WHEN 2 THEN 1 WHEN 1 THEN -1 ELSE 0 END))
                     AS s(account, opponent, mark)
             WHERE m.id = $1",
            vec![id.into()],
        )
        .await;
    }
    if let Some(arranged) = made.arranged {
        sql(
            db,
            "INSERT INTO central_identity.ai_matches (match_id, arranged, ai_seats)
             SELECT m.id, $2::text,
                 CASE WHEN EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id = m.account_a)
                     THEN 1 ELSE 0 END
                 + CASE WHEN EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id = m.account_b)
                     THEN 2 ELSE 0 END
             FROM central_identity.ranked_matches m WHERE m.id = $1",
            vec![id.into(), arranged.into()],
        )
        .await;
    }
    *id.as_bytes()
}

fn finished(format: Format, outcome: i16, age: impl Into<String>) -> Made {
    Made {
        state: "finished",
        format,
        outcome,
        age: age.into(),
        took: 754,
        arranged: None,
    }
}

/// The answer as JSON, with none of the bytes and words it may not carry.
fn clean(games: &[AdminGame], next: Option<[u8; 16]>) -> String {
    let text = String::from_utf8(
        central_api::encode(&AdminAnswer::Games {
            games: games.to_vec(),
            next,
        })
        .unwrap(),
    )
    .unwrap();
    for byte in [COMMITMENT, FINGERPRINT, HOST] {
        let run = vec![byte.to_string(); 8].join(",");
        assert!(!text.contains(&run), "{byte} leaked: {text}");
    }
    for secret in SECRETS {
        assert!(!text.contains(secret), "{secret} leaked");
    }
    for key in [
        "deck",
        "commitment",
        "fingerprint",
        "seed",
        "username",
        "profile",
        "host_id",
        "game_id",
        "rank",
    ] {
        assert!(!text.contains(&format!("\"{key}")), "{key} named");
    }
    text
}

fn ids(games: &[AdminGame]) -> Vec<[u8; 16]> {
    games.iter().map(|game| game.id).collect()
}

fn period(from: i64, until: i64) -> GameFilter {
    GameFilter {
        format: None,
        seats: GameSeats::Everyone,
        from,
        until,
    }
}

/// Unix seconds `days` ago, a moment the suite's matches surround.
async fn ago(db: &DatabaseConnection, days: i64) -> i64 {
    number(
        db,
        "SELECT floor(extract(epoch FROM pg_catalog.clock_timestamp()
             - pg_catalog.make_interval(days => $1::integer)))::bigint AS n",
        vec![days.into()],
    )
    .await
}

fn ai(kind: AiKind, profile: &str, label: &str, name: &str) -> AiPlayerSettings {
    AiPlayerSettings {
        kind,
        profile: profile.into(),
        label: label.into(),
        max_games: 2,
        daily_games: Some(100),
        display_name: name.into(),
    }
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let admin = enroll(store, keys, "games-admin", "games-admin").await;
    assert_eq!(
        appoint_admin(operator, "games-admin").await,
        Ok(Appointed::Appointed)
    );
    let cookie = browser(store, admin).await;
    let outsider = enroll(store, keys, "games-outsider", "games-outsider").await;
    let stranger = browser(store, outsider).await;
    let ada = named(
        operator,
        enroll(store, keys, "games-ada", "games-ada").await,
        "AdaSpiel",
    )
    .await;
    let ben = named(
        operator,
        enroll(store, keys, "games-ben", "games-ben").await,
        "BenSpiel",
    )
    .await;
    let cleo = named(
        operator,
        enroll(store, keys, "games-cleo", "games-cleo").await,
        "CleoSpiel",
    )
    .await;
    let dan = named(
        operator,
        enroll(store, keys, "games-dan", "games-dan").await,
        "DanSpiel",
    )
    .await;
    let (house, _) = store
        .create_ai_player(
            &cookie,
            &ai(
                AiKind::House,
                "house:expert",
                "Haus-KI · Expert",
                "HausSpieler",
            ),
            None,
        )
        .await
        .unwrap();
    let (model, _) = store
        .create_ai_player(
            &cookie,
            &ai(
                AiKind::Model,
                "model:synthetic-model-7",
                "Modell-KI",
                "ModellSpieler",
            ),
            None,
        )
        .await
        .unwrap();

    one_account(store, operator, &cookie, &stranger, ada, ben).await;
    let cleo_dan = every_game(
        store,
        operator,
        &cookie,
        &stranger,
        [cleo, dan, house, model],
    )
    .await;
    carousel_pages(store, operator, &cookie, cleo, dan, house, model).await;
    scan_bound(store, operator, &cookie, [cleo, dan, house, model]).await;
    cascade(store, operator, &cookie, cleo, dan, cleo_dan).await;

    let accounts: Vec<Uuid> = [
        admin.account,
        outsider.account,
        ada,
        ben,
        cleo,
        house,
        model,
    ]
    .into_iter()
    .map(uuid)
    .collect();
    sql(
        operator,
        "DELETE FROM central_identity.accounts WHERE id = ANY($1)",
        vec![accounts.into()],
    )
    .await;
}

/// One account's games: 101 against one opponent, from both seats in turn,
/// read in pages of 50, 50 and 1 by the last id of the page before; a
/// reserved, a playing and a void match among them are never listed; only an
/// administrator reads them.
async fn one_account(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &central_api::Token,
    stranger: &central_api::Token,
    ada: [u8; 16],
    ben: [u8; 16],
) {
    let mut expected = Vec::new();
    for turn in 0..101_i64 {
        let (a, b) = if turn % 2 == 0 {
            (ada, ben)
        } else {
            (ben, ada)
        };
        // Each a minute after the last, the newest made a minute ago.
        let outcome = i16::try_from(turn % 3).unwrap();
        let offset = format!("-{} minutes", 102 - turn);
        expected.push(made(operator, a, b, &finished(Format::Standard, outcome, offset)).await);
        if turn == 50 {
            for state in ["reserved", "playing", "void"] {
                made(
                    operator,
                    ada,
                    ben,
                    &Made {
                        state,
                        ..finished(Format::Standard, 0, "-50 minutes")
                    },
                )
                .await;
            }
        }
    }
    expected.reverse();
    let mut seen = Vec::new();
    let mut before = None;
    for (size, more) in [(50, true), (50, true), (1, false)] {
        let (games, next) = store
            .admin_account_games(cookie, ada, before)
            .await
            .unwrap();
        assert_eq!((games.len(), next.is_some()), (size, more));
        // A page that has a next ends where the next begins.
        assert!(next.is_none() || next == games.last().map(|game| game.id));
        clean(&games, next);
        for game in &games {
            assert_eq!(game.origin, ORIGIN);
            assert_eq!(game.format, Format::Standard);
            assert_eq!(game.arranged, None);
            assert_eq!(game.seconds, 754);
            let mine = game.players.iter().position(|p| p.account == ada).unwrap();
            let theirs = &game.players[1 - mine];
            assert_eq!(theirs.account, ben);
            assert_eq!(theirs.display_name.as_deref(), Some("BenSpiel"));
            assert!(theirs.tag.is_some() && theirs.ai.is_none());
            // Results and Elo changes from the receipts, one seat's the
            // mirror of the other's.
            let pair = (game.players[0].result, game.players[1].result);
            assert!(matches!(
                pair,
                (GameResult::Win, GameResult::Loss)
                    | (GameResult::Loss, GameResult::Win)
                    | (GameResult::Draw, GameResult::Draw)
            ));
            for player in &game.players {
                let delta = match player.result {
                    GameResult::Win => 9,
                    GameResult::Loss => -9,
                    GameResult::Draw => 0,
                };
                assert_eq!(player.delta, Some(delta));
            }
        }
        before = next;
        seen.extend(ids(&games));
    }
    assert_eq!(seen, expected, "newest first, each once, nothing skipped");
    // The other player's list holds the same games.
    let (games, _) = store.admin_account_games(cookie, ben, None).await.unwrap();
    assert_eq!(ids(&games), expected[..50]);
    // A page from the middle starts below its cursor.
    let (games, next) = store
        .admin_account_games(cookie, ada, Some(expected[99]))
        .await
        .unwrap();
    assert_eq!((ids(&games), next), (vec![expected[100]], None));
    // An unknown account has none; nobody but an administrator reads any.
    assert_eq!(
        store.admin_account_games(cookie, [7; 16], None).await,
        Ok((Vec::new(), None))
    );
    assert_eq!(
        store.admin_account_games(stranger, ada, None).await,
        Err(Error::Rejected)
    );
    assert_eq!(
        store
            .admin_account_games(&central_api::Token::generate().unwrap(), ada, None)
            .await,
        Err(Error::Rejected)
    );
}

/// The finished games of a period a thousand days ago, an hour apart, the
/// people's the oldest.
#[derive(Clone, Copy)]
struct Thousand {
    /// Cleo and Dan, standard.
    people: [u8; 16],
    /// Cleo and the house AI, highlander, filled in.
    filled: [u8; 16],
    /// The house AI and the model, standard, the carousel's.
    carousel: [u8; 16],
    /// The model and Dan, commander, filled in.
    commander: [u8; 16],
}

/// Every game of a period a thousand days ago: by format and by who sat at
/// the table, with the AI players' badges and how their matches were made,
/// bounded by the period to the second. Answers the people's match.
async fn every_game(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &central_api::Token,
    stranger: &central_api::Token,
    [cleo, dan, house, model]: [[u8; 16]; 4],
) -> [u8; 16] {
    let people = made(
        operator,
        cleo,
        dan,
        &finished(Format::Standard, 1, "-1000 days -4 hours"),
    )
    .await;
    let filled = made(
        operator,
        cleo,
        house,
        &Made {
            arranged: Some("fill_in"),
            ..finished(Format::Highlander, 2, "-1000 days -3 hours")
        },
    )
    .await;
    let carousel = made(
        operator,
        house,
        model,
        &Made {
            arranged: Some("carousel"),
            ..finished(Format::Standard, 0, "-1000 days -2 hours")
        },
    )
    .await;
    let commander = made(
        operator,
        model,
        dan,
        &Made {
            arranged: Some("fill_in"),
            ..finished(Format::Commander, 1, "-1000 days -1 hours")
        },
    )
    .await;
    for state in ["reserved", "playing", "void"] {
        made(
            operator,
            cleo,
            dan,
            &Made {
                state,
                ..finished(Format::Standard, 0, "-1000 days -210 minutes")
            },
        )
        .await;
    }
    let games = Thousand {
        people,
        filled,
        carousel,
        commander,
    };
    let center = ago(operator, 1000).await;
    let around = period(center - 86_400, center + 86_400);
    filtered(store, operator, cookie, games, around).await;
    described(store, cookie, games, around, [house, model]).await;
    bounded(store, cookie, stranger, around).await;
    people
}

/// The list of every game by format, seats, cursor and period, each alone
/// and together.
async fn filtered(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &central_api::Token,
    games: Thousand,
    around: GameFilter,
) {
    let Thousand {
        people,
        filled,
        carousel,
        commander,
    } = games;
    let list = |filter: GameFilter, before| async move {
        let (games, next) = store.admin_games(cookie, &filter, before).await.unwrap();
        assert_eq!(next, None);
        clean(&games, next);
        ids(&games)
    };
    assert_eq!(
        list(around, None).await,
        [commander, carousel, filled, people],
        "the finished ones, newest first"
    );
    let seats = |seats| GameFilter { seats, ..around };
    assert_eq!(list(seats(GameSeats::People), None).await, [people]);
    assert_eq!(
        list(seats(GameSeats::Mixed), None).await,
        [commander, filled]
    );
    assert_eq!(list(seats(GameSeats::Ai), None).await, [carousel]);
    let format = |format| GameFilter {
        format: Some(format),
        ..around
    };
    assert_eq!(list(format(Format::Commander), None).await, [commander]);
    assert_eq!(list(format(Format::Highlander), None).await, [filled]);
    assert_eq!(
        list(
            GameFilter {
                seats: GameSeats::Mixed,
                ..format(Format::Standard)
            },
            None
        )
        .await,
        Vec::<[u8; 16]>::new()
    );
    // The cursor and the filter together.
    assert_eq!(list(around, Some(carousel)).await, [filled, people]);
    assert_eq!(
        list(seats(GameSeats::Mixed), Some(commander)).await,
        [filled]
    );
    // The period goes by when a match was made, to the second: from is in,
    // until is out.
    let second = number(
        operator,
        "SELECT floor(extract(epoch FROM pg_catalog.uuid_extract_timestamp($1)))::bigint AS n",
        vec![uuid(carousel).into()],
    )
    .await;
    assert_eq!(list(period(second, second + 1), None).await, [carousel]);
    assert_eq!(
        list(period(second - 1800, second), None).await,
        Vec::<[u8; 16]>::new()
    );
    assert_eq!(
        list(period(second, second + 3900), None).await,
        [commander, carousel]
    );
}

/// What a game says of its players and how it was made.
async fn described(
    store: &AccountStore,
    cookie: &central_api::Token,
    made: Thousand,
    around: GameFilter,
    [house, model]: [[u8; 16]; 2],
) {
    let Thousand {
        people,
        filled,
        carousel,
        ..
    } = made;
    let (games, _) = store.admin_games(cookie, &around, None).await.unwrap();
    let text = clean(&games, None);
    assert!(text.contains(r#""label":"Haus-KI · Expert""#));
    let by_id = |id| games.iter().find(|game| game.id == id).unwrap();
    let game = by_id(carousel);
    assert_eq!(game.arranged, Some(GameArranged::Carousel));
    assert_eq!(
        game.players
            .each_ref()
            .map(|p| (p.account, p.ai.as_ref().map(|b| b.kind), p.result)),
        [
            (house, Some(AiKind::House), GameResult::Draw),
            (model, Some(AiKind::Model), GameResult::Draw)
        ]
    );
    assert_eq!(
        game.players[1].ai.as_ref().map(|b| b.label.as_str()),
        Some("Modell-KI")
    );
    assert_eq!(
        game.players[1].display_name.as_deref(),
        Some("ModellSpieler")
    );
    let game = by_id(filled);
    assert_eq!(
        (
            game.format,
            game.arranged,
            game.players[0].result,
            game.players[1].result
        ),
        (
            Format::Highlander,
            Some(GameArranged::FillIn),
            GameResult::Loss,
            GameResult::Win
        )
    );
    assert_eq!(game.players[0].display_name.as_deref(), Some("CleoSpiel"));
    assert!(game.players[0].ai.is_none());
    assert_eq!(by_id(people).arranged, None);
    assert_eq!(
        (
            by_id(people).players[0].delta,
            by_id(people).players[1].delta
        ),
        (Some(9), Some(-9))
    );
}

/// No period longer than 366 days, none empty or reversed; nobody but an
/// administrator reads any.
async fn bounded(
    store: &AccountStore,
    cookie: &central_api::Token,
    stranger: &central_api::Token,
    around: GameFilter,
) {
    let center = around.from + 86_400;
    for filter in [
        period(center - 366 * 86_400 - 1, center),
        period(center, center),
        period(center, center - 1),
        period(-1, 86_400),
    ] {
        assert_eq!(
            store.admin_games(cookie, &filter, None).await,
            Err(Error::Rejected)
        );
    }
    assert!(
        store
            .admin_games(cookie, &period(center - 366 * 86_400, center), None)
            .await
            .is_ok()
    );
    assert_eq!(
        store.admin_games(stranger, &around, None).await,
        Err(Error::Rejected)
    );
}

/// A page's end in the list of every game: 51 carousel matches and one
/// between people in a period two thousand days ago read as 50 and 1 with
/// the carousel's filter, and the people's one alone with theirs.
async fn carousel_pages(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &central_api::Token,
    cleo: [u8; 16],
    dan: [u8; 16],
    house: [u8; 16],
    model: [u8; 16],
) {
    let mut carousel = Vec::new();
    for turn in 0..51_i64 {
        let offset = format!("-2000 days -{} minutes", 60 - turn);
        carousel.push(
            made(
                operator,
                house,
                model,
                &Made {
                    arranged: Some("carousel"),
                    ..finished(Format::Standard, 1, offset)
                },
            )
            .await,
        );
    }
    carousel.reverse();
    let people = made(
        operator,
        cleo,
        dan,
        &finished(Format::Standard, 2, "-2000 days -30 minutes -30 seconds"),
    )
    .await;
    let center = ago(operator, 2000).await;
    let filter = GameFilter {
        seats: GameSeats::Ai,
        ..period(center - 86_400, center + 86_400)
    };
    let (first, next) = store.admin_games(cookie, &filter, None).await.unwrap();
    assert_eq!(
        (ids(&first), next),
        (carousel[..50].to_vec(), Some(carousel[49]))
    );
    let (second, next) = store.admin_games(cookie, &filter, next).await.unwrap();
    assert_eq!((ids(&second), next), (carousel[50..].to_vec(), None));
    let (all, next) = store
        .admin_games(
            cookie,
            &GameFilter {
                seats: GameSeats::Everyone,
                ..filter
            },
            None,
        )
        .await
        .unwrap();
    assert!(next.is_some() && all.len() == 50 && all.iter().any(|game| game.id == people));
    let (theirs, next) = store
        .admin_games(
            cookie,
            &GameFilter {
                seats: GameSeats::People,
                ..filter
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!((ids(&theirs), next), (vec![people], None));
}

/// A deleted player takes its matches with it, from the survivor's list and
/// the list of every game: the read still answers, without them, and the
/// survivor's ratings, which counted them, stay as they were.
async fn cascade(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &central_api::Token,
    cleo: [u8; 16],
    dan: [u8; 16],
    cleo_dan: [u8; 16],
) {
    sql(
        operator,
        "INSERT INTO central_identity.ranked_ratings (season_id, format, account_id, games, wins, losses)
         SELECT id, 'standard', $1, 2, 1, 1 FROM central_identity.ranked_seasons
         ORDER BY starts_at LIMIT 1",
        vec![uuid(cleo).into()],
    )
    .await;
    let (before, _) = store.admin_account_games(cookie, cleo, None).await.unwrap();
    assert!(before.iter().any(|game| game.id == cleo_dan));
    sql(
        operator,
        "DELETE FROM central_identity.accounts WHERE id = $1",
        vec![uuid(dan).into()],
    )
    .await;
    let (after, _) = store.admin_account_games(cookie, cleo, None).await.unwrap();
    assert!(after.iter().all(|game| game.id != cleo_dan));
    assert!(
        after
            .iter()
            .all(|game| game.players.iter().all(|p| p.account != dan))
    );
    assert_eq!(
        after.len(),
        before.len() - 3,
        "the three finished games with Dan"
    );
    assert_eq!(
        store.admin_account_games(cookie, dan, None).await,
        Ok((Vec::new(), None))
    );
    let center = ago(operator, 1000).await;
    let (games, _) = store
        .admin_games(
            cookie,
            &GameFilter {
                seats: GameSeats::People,
                ..period(center - 86_400, center + 86_400)
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!(games, Vec::<AdminGame>::new());
    assert_eq!(
        number(
            operator,
            "SELECT count(*)::bigint AS n FROM central_identity.ranked_receipts WHERE match_id = $1",
            vec![uuid(cleo_dan).into()],
        )
        .await,
        0
    );
    assert_eq!(
        number(
            operator,
            "SELECT sum(games)::bigint AS n FROM central_identity.ranked_ratings WHERE account_id = $1",
            vec![uuid(cleo).into()],
        )
        .await,
        2
    );
}

/// One request reads at most `SCAN` matches: 10,000 carousel matches three
/// thousand days ago above one between people answer the people's filter
/// with an empty page that has a next, and the next page with the people's
/// game and no next; the list of every game reads a full page at once.
async fn scan_bound(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &central_api::Token,
    [cleo, dan, house, model]: [[u8; 16]; 4],
) {
    let people = made(
        operator,
        cleo,
        dan,
        &finished(Format::Standard, 1, "-3000 days -4 hours"),
    )
    .await;
    sql(
        operator,
        "INSERT INTO central_identity.ranked_matches
             (id, season_id, format, account_a, account_b, commitment_a, commitment_b,
              claimed_a, claimed_b, start_fingerprint, host_id, ranked_epoch, origin, state,
              game_id, outcome, created_at, finished_at)
         SELECT s.id, (SELECT id FROM central_identity.ranked_seasons ORDER BY starts_at LIMIT 1),
             'standard', $1::uuid, $2::uuid, $3::bytea, $3::bytea, true, true, $4::bytea, $5::uuid, 1,
             $6::text, 'finished', pg_catalog.uuidv7(), 1, pg_catalog.uuid_extract_timestamp(s.id),
             pg_catalog.uuid_extract_timestamp(s.id) + interval '10 minutes'
         FROM (SELECT pg_catalog.uuidv7(pg_catalog.make_interval(
                   days => -3000, secs => -(g::double precision))) AS id
               FROM pg_catalog.generate_series(1, $7::integer) g) s",
        vec![
            uuid(house).into(),
            uuid(model).into(),
            vec![COMMITMENT; 32].into(),
            vec![FINGERPRINT; 32].into(),
            Uuid::from_bytes([HOST; 16]).into(),
            ORIGIN.into(),
            i32::try_from(SCAN).unwrap().into(),
        ],
    )
    .await;
    let center = ago(operator, 3000).await;
    let filter = GameFilter {
        seats: GameSeats::People,
        ..period(center - 86_400, center + 86_400)
    };
    let (first, next) = store.admin_games(cookie, &filter, None).await.unwrap();
    assert!(first.is_empty() && next.is_some(), "{next:?}");
    let (second, next) = store.admin_games(cookie, &filter, next).await.unwrap();
    assert_eq!((ids(&second), next), (vec![people], None));
    let (all, next) = store
        .admin_games(
            cookie,
            &GameFilter {
                seats: GameSeats::Everyone,
                ..filter
            },
            None,
        )
        .await
        .unwrap();
    clean(&all, next);
    assert_eq!((all.len(), next), (50, all.last().map(|game| game.id)));
}
