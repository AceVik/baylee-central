//! A rating an administrator sets by hand, only ever for an AI player that is
//! switched off (`docs/play/ai-setup.md` §12). It sets the four numbers the
//! ladder and the search read and the rank that follows from them; confirmed
//! games, results, receipts and deck ratings stay, and so does what every
//! opponent won or lost.
use super::boards::wire_rank;
use super::rules::{self, Player};
use super::scoring;
use super::{Error, column, league, statement, unavailable};
use central_api::admin::ai::league::{FIRST_GAMES, MAX_LEAGUE_ELO, REACH};
use central_api::admin::ai::{
    AiRating, HISTORY, HandRating, MAX_HAND_ELO, MIN_HAND_ELO, RatingChange, valid_hand_elo,
};
use central_api::ranked::{Format, Rank};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

/// The season that is open now.
pub(super) const OPEN: &str = "SELECT s.id FROM central_identity.ranked_seasons s
    WHERE s.starts_at <= pg_catalog.clock_timestamp()
      AND (s.ends_at IS NULL OR s.ends_at > pg_catalog.clock_timestamp())
    ORDER BY s.starts_at DESC LIMIT 1";

/// The rank `elo` is stored with after `games` confirmed games. Only a
/// league AI's rating, which is `placed`, goes to Master and above; Champion
/// is published and never stored.
fn rank(elo: i32, games: i32, placed: bool) -> Result<(i16, i16), Error> {
    let rank = if placed {
        rules::placed_rank(elo)
    } else {
        rules::rank(elo, games, 0, 0)
    };
    Ok((
        i16::try_from(rank.league.clamp(0, 9)).map_err(unavailable)?,
        i16::try_from(rank.division).map_err(unavailable)?,
    ))
}

/// Set the AI `account`'s rating in `format` in `tx`, whose AI row the caller
/// locked, switched off and in no match. The change stands beside it;
/// `at_start` marks the rating the AI is made with. A new season's first row
/// carries the career over as its first
/// match would (`scoring::players::load`), and badges are not earned by it.
///
/// # Errors
/// `Rejected` for a rating out of bounds (above [`MAX_HAND_ELO`] for all but
/// a league AI), for an account that is no AI player or is switched on, and
/// while no season is open; storage failure.
pub(in crate::accounts) async fn set(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    format: Format,
    elo: i32,
    at_start: bool,
) -> Result<Option<i32>, Error> {
    tx.query_one_raw(statement(
        "SELECT 1 AS one FROM central_identity.ai_players WHERE account_id = $1 AND NOT enabled",
        vec![account.into()],
    ))
    .await
    .map_err(unavailable)?
    .ok_or(Error::Rejected)?;
    place(tx, actor, account, format, elo, at_start).await
}

/// [`set`] for an AI that may be switched on: a league AI's season begins.
/// The caller holds its row and knows that it plays nothing.
///
/// # Errors
/// As [`set`], but for the switch.
pub(super) async fn place(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    format: Format,
    elo: i32,
    at_start: bool,
) -> Result<Option<i32>, Error> {
    if !valid_hand_elo(elo) {
        return Err(Error::Rejected);
    }
    // Asked here as well as by every caller: no path sets a person's rating.
    let row = tx
        .query_one_raw(statement(
            &format!(
                "SELECT ({OPEN}) AS season, lp.account_id IS NOT NULL AS placed
                 FROM central_identity.ai_players p
                 LEFT JOIN central_identity.ai_league_players lp ON lp.account_id = p.account_id
                 WHERE p.account_id = $1"
            ),
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    let season = column::<Option<Uuid>>(&row, "season")?.ok_or(Error::Rejected)?;
    let placed: bool = column(&row, "placed")?;
    if elo > MAX_HAND_ELO && !placed {
        return Err(Error::Rejected);
    }
    // No match of its is under way (the caller asked); this waits for one that
    // is settled past its lease, and for the operator's lift of deck ratings.
    scoring::hold(tx, &[account]).await?;
    let format = format.as_str();
    let held = tx
        .query_one_raw(statement(
            "SELECT season_id, elo, games FROM central_identity.ranked_ratings
             WHERE account_id = $1 AND format = $2 ORDER BY last_at DESC, season_id DESC LIMIT 1",
            vec![account.into(), format.into()],
        ))
        .await
        .map_err(unavailable)?;
    let (before, games) = match &held {
        Some(row) => (Some(column::<i32>(row, "elo")?), column(row, "games")?),
        None => (None, 0),
    };
    let (league, division) = rank(elo, games, placed)?;
    let score = f64::from(elo);
    // What the search reads follows from the same numbers, as after a match.
    let queue = rules::queue_elo(Player {
        score,
        placement: score,
        allowance: 0.0,
        games,
    });
    by_hand(tx, true).await?;
    let from = held
        .as_ref()
        .map(|row| column::<Uuid>(row, "season_id"))
        .transpose()?;
    let mut values = vec![
        season.into(),
        format.into(),
        account.into(),
        elo.into(),
        queue.into(),
        score.into(),
        league.into(),
        division.into(),
    ];
    let text = match from {
        Some(from) if from == season => {
            "UPDATE central_identity.ranked_ratings SET elo = $4, queue_elo = $5, score = $6,
               placement = $6, allowance = 0, league = $7, division = $8
             WHERE season_id = $1 AND format = $2 AND account_id = $3"
        }
        Some(from) => {
            scoring::freeze_decks(tx, account, format, from).await?;
            values.push(from.into());
            // A moment later than the row it carries, so that every reader
            // that takes the newest row takes this one.
            "INSERT INTO central_identity.ranked_ratings
               (season_id, format, account_id, elo, queue_elo, score, placement, allowance,
                league, division, games, wins, losses, draws, first_at, last_at)
             SELECT $1, $2, $3, $4, $5, $6, $6, 0, $7, $8, r.games, r.wins, r.losses, r.draws,
                r.first_at, r.last_at + interval '1 microsecond'
             FROM central_identity.ranked_ratings r
             WHERE r.season_id = $9 AND r.format = $2 AND r.account_id = $3"
        }
        None => {
            "INSERT INTO central_identity.ranked_ratings
               (season_id, format, account_id, elo, queue_elo, score, placement, allowance,
                league, division)
             VALUES ($1, $2, $3, $4, $5, $6, $6, 0, $7, $8)"
        }
    };
    let done = tx
        .execute_raw(statement(text, values))
        .await
        .map_err(unavailable)?;
    if done.rows_affected() != 1 {
        return Err(Error::Unavailable);
    }
    by_hand(tx, false).await?;
    let kept = Kept {
        season,
        before,
        games,
        at_start,
    };
    record(tx, actor, account, (format, elo), &kept).await?;
    Ok(before)
}

/// What stood when a rating was set.
struct Kept {
    season: Uuid,
    before: Option<i32>,
    games: i32,
    at_start: bool,
}

/// Write the change beside the rating. The table refers to the AI's row, so
/// the database refuses a person too.
async fn record(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    (format, elo): (&str, i32),
    kept: &Kept,
) -> Result<(), Error> {
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ai_rating_changes
           (account_id, season_id, format, before_elo, after_elo, games, at_start, changed_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        vec![
            account.into(),
            kept.season.into(),
            format.into(),
            kept.before.into(),
            elo.into(),
            kept.games.into(),
            kept.at_start.into(),
            actor.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Tell the badge trigger that a rating written now was not played for.
pub(super) async fn by_hand(tx: &DatabaseTransaction, on: bool) -> Result<(), Error> {
    tx.execute_raw(statement(
        "SELECT pg_catalog.set_config('central.rating_by_hand', $1, true)",
        vec![if on { "on" } else { "off" }.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Every AI's rating by format, with the last one set by hand.
pub(in crate::accounts) async fn ratings(
    db: &impl ConnectionTrait,
) -> Result<Vec<(Uuid, AiRating)>, Error> {
    db.query_all_raw(statement(
        &format!(
            "SELECT p.account_id, r.format, r.elo, r.games, r.wins, r.losses, r.draws,
           floor(extract(epoch FROM pg_catalog.clock_timestamp() - r.first_at) / 86400)::bigint AS age,
           floor(extract(epoch FROM pg_catalog.clock_timestamp() - r.last_at) / 86400)::bigint AS idle,
           h.after_elo AS hand_elo, floor(extract(epoch FROM h.changed_at))::bigint AS hand_at,
           lp.account_id IS NOT NULL AS placed,
           CASE WHEN lp.account_id IS NOT NULL THEN {} END AS first_games,
           CASE WHEN lp.account_id IS NOT NULL THEN (SELECT count(*)::integer
             FROM central_identity.ranked_ratings o
             WHERE o.season_id = ({OPEN}) AND o.format = f.format
               AND o.queue_elo BETWEEN r.queue_elo - {REACH} AND r.queue_elo + {REACH}
               AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players q
                 WHERE q.account_id = o.account_id)) END AS in_reach
         FROM central_identity.ai_players p
         LEFT JOIN central_identity.ai_league_players lp ON lp.account_id = p.account_id
         CROSS JOIN (VALUES ('standard'), ('highlander'), ('commander')) f(format)
         CROSS JOIN LATERAL (SELECT x.* FROM central_identity.ranked_ratings x
           WHERE x.account_id = p.account_id AND x.format = f.format
           ORDER BY x.last_at DESC, x.season_id DESC LIMIT 1) r
         LEFT JOIN LATERAL (SELECT c.after_elo, c.changed_at
           FROM central_identity.ai_rating_changes c
           WHERE c.account_id = p.account_id AND c.format = f.format
           ORDER BY c.id DESC LIMIT 1) h ON true",
            league::first_games("f.format")
        ),
        vec![],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| Ok((column(row, "account_id")?, rating(row)?)))
    .collect()
}

fn count(row: &QueryResult, name: &str) -> Result<u32, Error> {
    u32::try_from(column::<i32>(row, name)?).map_err(unavailable)
}

/// Every rank a rating set by hand can hold once placed, with the lowest
/// rating that holds it, lowest first: read off the ladder's own rule.
///
/// # Errors
/// Only if the rule named a rank the wire has no word for.
pub(in crate::accounts) fn ladder() -> Result<Vec<(Rank, i32)>, Error> {
    let mut ladder: Vec<(Rank, i32)> = Vec::new();
    for elo in MIN_HAND_ELO..=MAX_LEAGUE_ELO {
        let rank = placed(elo)?;
        if ladder.last().is_none_or(|(last, _)| *last != rank) {
            ladder.push((rank, elo));
        }
    }
    Ok(ladder)
}

/// The rank a league AI shows at `elo`.
fn placed(elo: i32) -> Result<Rank, Error> {
    let rank = rules::placed_rank(elo);
    wire_rank(
        i16::try_from(rank.league).map_err(unavailable)?,
        i16::try_from(rank.division).map_err(unavailable)?,
        rules::PLACED_AFTER,
        None,
    )
}

/// The rank a profile shows for these numbers, a Champion's place left out.
fn shown(elo: i32, games: i32, age: i64, idle: i64) -> Result<Rank, Error> {
    let rank = rules::rank(elo, games, age, idle);
    wire_rank(
        i16::try_from(rank.league.max(0)).map_err(unavailable)?,
        i16::try_from(rank.division).map_err(unavailable)?,
        games,
        None,
    )
}

fn rating(row: &QueryResult) -> Result<AiRating, Error> {
    let elo = column(row, "elo")?;
    let by_hand = match column::<Option<i32>>(row, "hand_elo")? {
        Some(elo) => Some(HandRating {
            elo,
            at: column(row, "hand_at")?,
        }),
        None => None,
    };
    Ok(AiRating {
        format: column::<String>(row, "format")?
            .parse()
            .map_err(unavailable)?,
        elo,
        rank: if column(row, "placed")? {
            placed(elo)?
        } else {
            shown(
                elo,
                column(row, "games")?,
                column(row, "age")?,
                column(row, "idle")?,
            )?
        },
        games: count(row, "games")?,
        wins: count(row, "wins")?,
        losses: count(row, "losses")?,
        draws: count(row, "draws")?,
        by_hand,
        first_games: column::<Option<i32>>(row, "first_games")?
            .map(u32::try_from)
            .transpose()
            .map_err(unavailable)?
            .filter(|games| *games < FIRST_GAMES),
        in_reach: column::<Option<i32>>(row, "in_reach")?
            .map(u32::try_from)
            .transpose()
            .map_err(unavailable)?,
    })
}

/// The ratings set by hand for one AI, newest first.
pub(in crate::accounts) async fn history(
    db: &impl ConnectionTrait,
    account: Uuid,
) -> Result<Vec<RatingChange>, Error> {
    db.query_all_raw(statement(
        "SELECT format, before_elo, after_elo, games, at_start, changed_by,
           floor(extract(epoch FROM changed_at))::bigint AS at
         FROM central_identity.ai_rating_changes WHERE account_id = $1
         ORDER BY id DESC LIMIT $2",
        vec![
            account.into(),
            i64::try_from(HISTORY).map_err(unavailable)?.into(),
        ],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        Ok(RatingChange {
            format: column::<String>(row, "format")?
                .parse()
                .map_err(unavailable)?,
            before: column(row, "before_elo")?,
            after: column(row, "after_elo")?,
            games: count(row, "games")?,
            at_start: column(row, "at_start")?,
            by: column::<Option<Uuid>>(row, "changed_by")?.map(Uuid::into_bytes),
            at: column(row, "at")?,
        })
    })
    .collect()
}

/// Where `elo` would stand in `format` once placed: its rank, its place among
/// the placed players of the open season, and how many those are.
pub(in crate::accounts) async fn standing(
    db: &impl ConnectionTrait,
    format: Format,
    elo: i32,
) -> Result<(Rank, u32, u32), Error> {
    let row = db
        .query_one_raw(statement(
            &format!(
                "SELECT count(*) AS players, count(*) FILTER (WHERE r.elo > $2) + 1 AS place
                 FROM central_identity.ranked_ratings r
                 WHERE r.season_id = ({OPEN}) AND r.format = $1 AND r.games >= $3"
            ),
            vec![
                format.as_str().into(),
                elo.into(),
                rules::PLACED_AFTER.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    let number = |name| u32::try_from(column::<i64>(&row, name)?).map_err(unavailable);
    Ok((placed(elo)?, number("place")?, number("players")?))
}
