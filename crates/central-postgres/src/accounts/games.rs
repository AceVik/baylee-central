//! Ranked games in the administration (`AdminRequest::AccountGames` and
//! `AdminRequest::Games`, `docs/administration.md` §"Ranked games (18
//! December 2026)"): an administrator's reads of Central's own record of
//! finished ranked matches, each in one transaction that checks the role
//! first, then one statement per page that names its columns.
//!
//! The statements read a match's format, origin, outcome and times, each
//! player's display name and tag, an AI player's kind and public label, each
//! player's Elo change and how a match with an AI was made. They never read
//! a commitment, a deck, a start fingerprint, a game id, a receipt's ranks
//! or deck result, a replica, a command, a login name, an AI's profile or
//! anything of a session; only finished matches are listed. A deleted
//! account's matches went with it (both seats' foreign keys cascade), so a
//! survivor's list no longer shows them, though its ratings still count them.
use super::admin::{limit, page};
use super::{AccountStore, AdminSession, Error, statement};
use central_api::admin::PAGE;
use central_api::admin::games::{
    AdminGame, GameArranged, GameFilter, GamePlayer, GameResult, SCAN,
};
use central_api::ranked::Format;
use central_api::ranked::ai::{AiBadge, AiKind};
use sea_orm::{ConnectionTrait, QueryResult, TransactionTrait, prelude::Uuid};

/// The columns of an [`AdminGame`], from `ranked_matches m` with [`GAME_JOINS`].
const GAME_COLUMNS: &str = "m.id, m.format, m.origin, m.outcome, x.arranged,
    floor(extract(epoch FROM m.finished_at))::bigint AS finished_at,
    GREATEST(0, floor(extract(epoch FROM m.finished_at - m.created_at)))::bigint AS seconds,
    m.account_a, a.display_name AS a_name, a.tag AS a_tag, pa.kind AS a_kind, pa.label AS a_label,
    ra.delta AS a_delta,
    m.account_b, b.display_name AS b_name, b.tag AS b_tag, pb.kind AS b_kind, pb.label AS b_label,
    rb.delta AS b_delta";

/// The joins under [`GAME_COLUMNS`]: both players' accounts (always there:
/// a deleted account takes its matches with it), their AI rows and receipts
/// if any, and how a match with an AI was made.
const GAME_JOINS: &str = "JOIN central_identity.accounts a ON a.id = m.account_a
    JOIN central_identity.accounts b ON b.id = m.account_b
    LEFT JOIN central_identity.ai_players pa ON pa.account_id = m.account_a
    LEFT JOIN central_identity.ai_players pb ON pb.account_id = m.account_b
    LEFT JOIN central_identity.ranked_receipts ra ON ra.match_id = m.id AND ra.account_id = m.account_a
    LEFT JOIN central_identity.ranked_receipts rb ON rb.match_id = m.id AND rb.account_id = m.account_b
    LEFT JOIN central_identity.ai_matches x ON x.match_id = m.id";

fn get<T: sea_orm::TryGetable>(row: &QueryResult, column: &str) -> Result<T, Error> {
    row.try_get("", column).map_err(|_| Error::Unavailable)
}

/// The smallest version 7 UUID a match made at `seconds` (Unix) can have: its first
/// 48 bits are the milliseconds, then the version and the variant, then
/// zeros. Every id made at or after that moment sorts at or above it, and
/// every one made before sorts below, so a period of making is a range of
/// the primary key.
pub(super) fn earliest_id(seconds: i64) -> Uuid {
    let millis = u64::try_from(seconds).unwrap_or(0).saturating_mul(1000);
    let mut bytes = [0; 16];
    bytes[..6].copy_from_slice(&millis.to_be_bytes()[2..]);
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    Uuid::from_bytes(bytes)
}

/// Who has the seat `a` or `b` of the row: the account, its display name and
/// its tag, and the badge of an AI player.
pub(super) type Sits = ([u8; 16], Option<String>, Option<u32>, Option<AiBadge>);

/// See [`Sits`], from the columns `account_a`, `a_name`, `a_tag`, `a_kind` and
/// `a_label`.
pub(super) fn sits(row: &QueryResult, seat: &str) -> Result<Sits, Error> {
    let account: Uuid = get(row, &format!("account_{seat}"))?;
    let tag: Option<i32> = get(row, &format!("{seat}_tag"))?;
    let ai = match get::<Option<String>>(row, &format!("{seat}_kind"))? {
        Some(kind) => Some(AiBadge {
            kind: AiKind::from_key(&kind).ok_or(Error::Unavailable)?,
            label: get(row, &format!("{seat}_label"))?,
        }),
        None => None,
    };
    Ok((
        *account.as_bytes(),
        get(row, &format!("{seat}_name"))?,
        tag.map(u32::try_from)
            .transpose()
            .map_err(|_| Error::Unavailable)?,
        ai,
    ))
}

/// One player of the row, `seat` being `a` or `b`, and `mine` the outcome
/// that names this seat as the winner (the match's outcome is 1 when the
/// first seat won, 2 when the second did, 0 for a draw).
fn player(row: &QueryResult, seat: &str, outcome: i16, mine: i16) -> Result<GamePlayer, Error> {
    let (account, display_name, tag, ai) = sits(row, seat)?;
    Ok(GamePlayer {
        account,
        display_name,
        tag,
        ai,
        result: match outcome {
            0 => GameResult::Draw,
            o if o == mine => GameResult::Win,
            1 | 2 => GameResult::Loss,
            _ => return Err(Error::Unavailable),
        },
        delta: get(row, &format!("{seat}_delta"))?,
    })
}

fn game(row: &QueryResult) -> Result<AdminGame, Error> {
    let id: Uuid = get(row, "id")?;
    let outcome: i16 = get(row, "outcome")?;
    let format: String = get(row, "format")?;
    let seconds: i64 = get(row, "seconds")?;
    Ok(AdminGame {
        id: *id.as_bytes(),
        format: format.parse::<Format>().map_err(|_| Error::Unavailable)?,
        finished_at: get(row, "finished_at")?,
        seconds: u32::try_from(seconds).unwrap_or(u32::MAX),
        origin: get(row, "origin")?,
        arranged: match get::<Option<String>>(row, "arranged")?.as_deref() {
            None => None,
            Some("fill_in") => Some(GameArranged::FillIn),
            Some("carousel") => Some(GameArranged::Carousel),
            Some(_) => return Err(Error::Unavailable),
        },
        players: [player(row, "a", outcome, 1)?, player(row, "b", outcome, 2)?],
    })
}

impl AccountStore {
    /// A page of `account`'s finished ranked games, from either seat, newest
    /// first, for the administrator behind `session`, starting below
    /// `before`, with where the next page starts. An unknown account has
    /// none.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage
    /// failure.
    pub async fn admin_account_games(
        &self,
        session: impl Into<AdminSession<'_>>,
        account: [u8; 16],
        before: Option<[u8; 16]>,
    ) -> Result<(Vec<AdminGame>, Option<[u8; 16]>), Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        // Each seat's newest finished matches below the cursor, then the
        // newest of both: the planner reads each seat by the primary key
        // backwards for an account in many games (an AI in the carousel) and
        // by the seat's index for one in few (`docs/administration.md`).
        // The cursor is always bound, so it is a condition of either scan.
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "WITH page AS (
                         (SELECT id FROM central_identity.ranked_matches
                          WHERE account_a = $1 AND state = 'finished' AND id < $2
                          ORDER BY id DESC LIMIT $3)
                         UNION ALL
                         (SELECT id FROM central_identity.ranked_matches
                          WHERE account_b = $1 AND state = 'finished' AND id < $2
                          ORDER BY id DESC LIMIT $3))
                     SELECT {GAME_COLUMNS} FROM page
                     JOIN central_identity.ranked_matches m ON m.id = page.id {GAME_JOINS}
                     WHERE m.state = 'finished'
                     ORDER BY m.id DESC LIMIT $3"
                ),
                vec![
                    Uuid::from_bytes(account).into(),
                    before.map_or(Uuid::max(), Uuid::from_bytes).into(),
                    limit(PAGE + 1),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let (games, more) = page(&rows, game)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        let next = if more {
            games.last().map(|game| game.id)
        } else {
            None
        };
        Ok((games, next))
    }

    /// A page of every finished ranked game begun in the filter's period,
    /// newest first, of its format and seats, for the administrator behind
    /// `session`, starting below `before`, with where the next page starts.
    /// It reads at most [`SCAN`] matches: a filter that finds few among them
    /// answers a short page, or an empty one, that has a next.
    ///
    /// # Errors
    /// `Rejected` for a period that is no real one or without an
    /// administrator's live session; storage failure.
    pub async fn admin_games(
        &self,
        session: impl Into<AdminSession<'_>>,
        filter: &GameFilter,
        before: Option<[u8; 16]>,
    ) -> Result<(Vec<AdminGame>, Option<[u8; 16]>), Error> {
        if !filter.valid() {
            return Err(Error::Rejected);
        }
        // The period is a range of the primary key. The floor is the
        // SCAN-th id below the cursor, read from the key alone; none when
        // fewer remain in the period. The page is the newest finished games
        // the filter keeps from the cursor down to the floor, read by the key
        // backwards and stopping at a page's end. One row always comes back,
        // the floor beside a game or beside nothing.
        let until = earliest_id(filter.until);
        let upper = before.map_or(until, |before| until.min(Uuid::from_bytes(before)));
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "WITH edge AS (
                         SELECT (SELECT id FROM central_identity.ranked_matches
                             WHERE id >= $1 AND id < $2 ORDER BY id DESC OFFSET $6 LIMIT 1) AS floor),
                     page AS (
                         SELECT {GAME_COLUMNS} FROM central_identity.ranked_matches m {GAME_JOINS}
                         WHERE m.state = 'finished' AND m.id < $2
                         AND m.id >= COALESCE((SELECT floor FROM edge), $1)
                         AND ($3::text IS NULL OR m.format = $3)
                         AND ($4::integer IS NULL OR
                             (pa.account_id IS NOT NULL)::integer
                             + (pb.account_id IS NOT NULL)::integer = $4)
                         ORDER BY m.id DESC LIMIT $5)
                     SELECT page.*, edge.floor FROM edge LEFT JOIN page ON true
                     ORDER BY page.id DESC"
                ),
                vec![
                    earliest_id(filter.from).into(),
                    upper.into(),
                    filter.format.map(Format::as_str).into(),
                    filter.seats.ai_seats().map(i32::from).into(),
                    limit(PAGE + 1),
                    limit(SCAN - 1),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let floor: Option<Uuid> = get(rows.first().ok_or(Error::Unavailable)?, "floor")?;
        let mut found = Vec::new();
        for row in &rows {
            if get::<Option<Uuid>>(row, "id")?.is_some() {
                found.push(row);
            }
        }
        let games = found
            .iter()
            .take(PAGE)
            .map(|row| game(row))
            .collect::<Result<Vec<_>, _>>()?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        // A full page goes on below its last game; a short one that met the
        // floor goes on below the floor, which it read.
        let next = if found.len() > PAGE {
            games.last().map(|game| game.id)
        } else {
            floor.map(|id| *id.as_bytes())
        };
        Ok((games, next))
    }
}

#[cfg(test)]
mod tests {
    use super::earliest_id;

    #[test]
    fn a_moment_is_the_floor_of_the_ids_made_from_it() {
        let id = earliest_id(1_800_000_000);
        assert_eq!(id.get_version_num(), 7);
        assert_eq!(
            id.get_timestamp().map(|t| t.to_unix()),
            Some((1_800_000_000, 0))
        );
        assert_eq!(&id.as_bytes()[8..], &[0x80, 0, 0, 0, 0, 0, 0, 0]);
        // One millisecond before sorts below, the moment itself at or above.
        assert!(earliest_id(1_799_999_999) < id);
        assert!(id < earliest_id(1_800_000_001));
        assert_eq!(earliest_id(-5), earliest_id(0));
        assert_eq!(
            earliest_id(central_api::admin::games::LATEST).as_bytes()[..6],
            (253_402_300_799_000_u64).to_be_bytes()[2..]
        );
    }
}
