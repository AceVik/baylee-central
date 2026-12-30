//! A player's finished ranked games from the receipts, a bounded page at a
//! time (`docs/accounts/browser.md` §"Ranked games of a player"). A receipt is
//! written with a confirmed result and for nothing else, so no private or
//! casual game, no open one and no void one is here. The statement names its
//! columns and reads none of a deck, a rank, a gateway or a game's id; the
//! name of an opponent the reader may not know does not leave the database.
use super::{Error, column, statement, unavailable};
use crate::accounts::{ai, profiles};
use central_api::{
    games::{GAMES_PAGE, Game, GameCursor, GamePage, Opponent},
    ranked::{Format, export::Verdict},
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

/// Who reads the list, which decides the opponents' names and nothing else.
#[derive(Clone, Copy)]
pub(in crate::accounts) enum Reader {
    /// The player: every opponent who has a name.
    Player,
    /// Anyone: people whose own profile is public, and AI players.
    Anyone,
}

pub(super) const DAY: i64 = 86_400;

/// One page of `account`'s games after `after`. The caller has checked that
/// `reader` may see the list, in the same snapshot.
pub(in crate::accounts) async fn page(
    db: &DatabaseTransaction,
    account: Uuid,
    after: Option<GameCursor>,
    reader: Reader,
) -> Result<GamePage, Error> {
    // The newest page is the one before a day that never comes, so the bound
    // is always there and the index begins at it, however old the page is.
    let after = after.unwrap_or(GameCursor {
        day: GameCursor::LAST_DAY,
        left: 0,
    });
    if !after.valid() {
        return Err(Error::Rejected);
    }
    // `ranked_evidence` orders one format's receipts, so each format gives
    // its newest and the page is the newest of those, whatever the career
    // is long. The cursor's own day is read from its beginning.
    let formats = formats();
    let (badge, seats, public) = (ai::SEAT_BADGE, ai::SEAT_JOINS, profiles::PUBLIC);
    let rows = db
        .query_all_raw(statement(
            &format!(
                "WITH page AS (
                   SELECT * FROM (
                     (SELECT r.* FROM unnest(ARRAY[{formats}]) f(format) CROSS JOIN LATERAL (
                        SELECT match_id,format,opponent_id,settled_at,outcome,delta,elo
                        FROM central_identity.ranked_receipts
                        WHERE account_id=$1 AND format=f.format AND settled_at<to_timestamp($2::bigint)
                        ORDER BY settled_at DESC,match_id DESC LIMIT $4) r)
                     UNION ALL
                     (SELECT match_id,format,opponent_id,settled_at,outcome,delta,elo
                      FROM central_identity.ranked_receipts
                      WHERE account_id=$1 AND format IN ({formats})
                        AND settled_at>=to_timestamp($2::bigint) AND settled_at<to_timestamp($2::bigint+{DAY})
                      ORDER BY settled_at,match_id LIMIT $3)) both_parts
                   ORDER BY settled_at DESC,match_id DESC LIMIT $4)
                 SELECT page.match_id,page.format,page.outcome,page.delta,page.elo,
                   floor(extract(epoch FROM page.settled_at)/{DAY})::bigint AS day,
                   COALESCE(s.name,to_char(s.starts_at AT TIME ZONE 'UTC','YYYY-MM-DD')) AS season,
                   CASE WHEN n.told THEN a.display_name END AS display_name,
                   CASE WHEN n.told THEN a.tag END AS tag,
                   {badge}
                 FROM page
                 JOIN central_identity.ranked_matches m ON m.id=page.match_id
                 JOIN central_identity.ranked_seasons s ON s.id=m.season_id
                 JOIN central_identity.accounts a ON a.id=page.opponent_id
                 LEFT JOIN central_identity.ai_players p ON p.account_id=a.id {seats}
                 CROSS JOIN LATERAL (SELECT $5::boolean OR p.account_id IS NOT NULL OR ({public}) AS told) n
                 ORDER BY page.settled_at DESC,page.match_id DESC"
            ),
            vec![
                account.into(),
                (after.day * DAY).into(),
                i64::from(after.left).into(),
                i64::try_from(GAMES_PAGE + 1).map_err(unavailable)?.into(),
                matches!(reader, Reader::Player).into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    let games = rows
        .iter()
        .take(GAMES_PAGE)
        .map(game)
        .collect::<Result<Vec<_>, _>>()?;
    // One row past the page says whether older ones follow.
    let next = match (rows.get(GAMES_PAGE - 1), games.last()) {
        (Some(last), Some(game)) if rows.len() > GAMES_PAGE => Some(GameCursor {
            day: game.day,
            left: earlier_that_day(db, account, column(last, "match_id")?, game.day).await?,
        }),
        _ => None,
    };
    Ok(GamePage { games, next })
}

/// The formats as SQL text: with each named, `ranked_evidence` finds a span
/// of days without reading the career.
fn formats() -> String {
    Format::ALL
        .map(|format| format!("'{}'", format.as_str()))
        .join(",")
}

/// How many games `account` finished on `day` before the one of `matched`, as
/// far as a cursor counts.
async fn earlier_that_day(
    db: &DatabaseTransaction,
    account: Uuid,
    matched: Uuid,
    day: i64,
) -> Result<u32, Error> {
    let row = db
        .query_one_raw(statement(
            &format!(
                "SELECT count(*) AS n FROM (
                   SELECT 1 FROM central_identity.ranked_receipts last
                   JOIN central_identity.ranked_receipts r ON r.account_id=last.account_id
                     AND r.format IN ({}) AND r.settled_at>=to_timestamp($3::bigint)
                     AND (r.settled_at,r.match_id)<(last.settled_at,last.match_id)
                   WHERE last.match_id=$2 AND last.account_id=$1 LIMIT {}) earlier",
                formats(),
                GameCursor::MOST_LEFT
            ),
            vec![account.into(), matched.into(), (day * DAY).into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    u32::try_from(column::<i64>(&row, "n")?).map_err(unavailable)
}

fn game(row: &QueryResult) -> Result<Game, Error> {
    let (name, tag) = profiles::columns(row)?;
    let opponent = match (ai::badge_of(row)?, name.zip(tag)) {
        (Some(badge), Some((name, tag))) => Opponent::Ai { name, tag, badge },
        // An AI is created with its name and never loses it.
        (Some(_), None) => return Err(Error::Unavailable),
        (None, Some((name, tag))) => Opponent::Person { name, tag },
        (None, None) => Opponent::Unnamed,
    };
    Ok(Game {
        day: column(row, "day")?,
        format: column::<String>(row, "format")?
            .parse()
            .map_err(unavailable)?,
        season: column(row, "season")?,
        result: verdict(row)?,
        delta: column(row, "delta")?,
        elo: column(row, "elo")?,
        opponent,
    })
}

/// The result on this player's receipt, independent of seat order.
pub(super) fn verdict(row: &QueryResult) -> Result<Verdict, Error> {
    match column::<i16>(row, "outcome")? {
        1 => Ok(Verdict::Won),
        0 => Ok(Verdict::Drawn),
        -1 => Ok(Verdict::Lost),
        _ => Err(Error::Unavailable),
    }
}
