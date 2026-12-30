//! League AIs in Ranked (`docs/play/ai-setup.md` §13): the rank of their rating
//! from the first game on, never a numbered place, what a person may win or
//! lose against one whose rating is still a guess, the season's start, and
//! who else finished one of their matches.
use super::rules::{self, Deck, Player};
use super::{Error, by_hand, column, statement, unavailable};
use central_api::admin::ai::league::FIRST_GAMES;
use central_api::ranked::ai::league::Path;
use central_api::ranked::ai::setup::{DeckChanges, HOUSE_MINDS};
use central_api::ranked::{Format, Rank, ai::Response};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

/// How many of the AI `lp`'s first games in the format `{format}` it has
/// played, counted up to [`FIRST_GAMES`]: since its rating, its model or its
/// effort was last set.
pub(super) fn first_games(format: &str) -> String {
    format!(
        "(SELECT count(*)::integer FROM (SELECT 1 FROM central_identity.ranked_receipts f
           WHERE f.account_id = lp.account_id AND f.format = {format}
             AND f.settled_at > GREATEST(lp.joined_at,
               (SELECT max(c.changed_at) FROM central_identity.ai_mind_changes c
                 WHERE c.account_id = lp.account_id),
               (SELECT max(c.changed_at) FROM central_identity.ai_rating_changes c
                 WHERE c.account_id = lp.account_id AND c.format = {format}))
           LIMIT {FIRST_GAMES}) x)"
    )
}

/// What settlement asks about the seats of a match.
pub(super) struct Table {
    /// Whether each seat is a person's.
    pub(super) people: [bool; 2],
    /// Whether each seat is a league AI's.
    pub(super) league: [bool; 2],
    /// Whether what the other seat wins or loses is capped: against a league
    /// AI in its first games, and against a model that only stood in.
    pub(super) capped: [bool; 2],
    /// The seat the house finished in, and the house's rating.
    pub(super) house: Option<(usize, i32)>,
}

impl Table {
    /// Whether the house finished in this seat.
    pub(super) fn taken(&self, seat: usize) -> bool {
        self.house.is_some_and(|(house, _)| house == seat)
    }

    /// The two players as the match counts them. One the house finished is one
    /// against the house: at its rating, and with a deck nobody knows
    /// ([`Self::decks`]). The AI's own ratings stay.
    pub(super) fn players(&self, mut own: [Player; 2]) -> [Player; 2] {
        if let Some((seat, elo)) = self.house {
            own[seat] = house_player(elo);
        }
        own
    }

    /// The two decks, as [`Self::players`].
    pub(super) fn decks(&self, mut own: [Deck; 2]) -> [Deck; 2] {
        if let Some((seat, _)) = self.house {
            own[seat] = house_deck();
        }
        own
    }

    /// Whether what this seat wins or loses is capped. Also where the house
    /// finished: nobody chose to play a match that changed hands.
    pub(super) fn caps(&self, seat: usize) -> bool {
        (self.capped[1 - seat] || self.taken(1 - seat)) && !self.league[seat]
    }
}

pub(super) async fn table(
    tx: &DatabaseTransaction,
    match_id: Uuid,
    format: &str,
    accounts: [Uuid; 2],
) -> Result<Table, Error> {
    let ai = super::host::ai_seats(tx, accounts).await?;
    let mut table = Table {
        people: [ai & 1 == 0, ai & 2 == 0],
        league: [false; 2],
        capped: [false; 2],
        house: None,
    };
    let Some(row) = tx
        .query_one_raw(statement(
            "SELECT m.ai_seats, h.elo AS house_elo, EXISTS (SELECT 1
               FROM central_identity.ai_match_substitutes s WHERE s.match_id = m.match_id) AS other
             FROM central_identity.ai_matches m
             LEFT JOIN central_identity.ai_match_houses h ON h.match_id = m.match_id
             WHERE m.match_id = $1",
            vec![match_id.into()],
        ))
        .await
        .map_err(unavailable)?
    else {
        return Ok(table);
    };
    let seats: i16 = column(&row, "ai_seats")?;
    let other: bool = column(&row, "other")?;
    for (seat, account) in accounts.into_iter().enumerate() {
        if seats & (1 << seat) == 0 {
            continue;
        }
        let first = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT {} AS games FROM central_identity.ai_league_players lp
                     WHERE lp.account_id = $1",
                    first_games("$2")
                ),
                vec![account.into(), format.into()],
            ))
            .await
            .map_err(unavailable)?
            .map(|row| column::<i32>(&row, "games"))
            .transpose()?;
        table.league[seat] = first.is_some();
        table.capped[seat] =
            other || first.is_some_and(|games| i64::from(games) < i64::from(FIRST_GAMES));
    }
    // Only a match with one AI seat can be taken over by the house.
    if let Some(elo) = column::<Option<i32>>(&row, "house_elo")? {
        table.house = Some((usize::from(seats == 2), elo));
    }
    Ok(table)
}

/// The house as an opponent: a settled player at its rating.
fn house_player(elo: i32) -> Player {
    Player {
        score: f64::from(elo),
        placement: f64::from(elo),
        allowance: 0.0,
        games: rules::PLACEMENT_GAMES,
    }
}

/// The deck the house finished with, to its opponent: one nobody knows.
const fn house_deck() -> Deck {
    Deck {
        elo: rules::UNRANKED_DECK,
        owed: 0,
        progress: 0,
    }
}

/// Whether the match between a person and this league AI is live. A match
/// against another AI is none of these, and no other AI hands one over.
/// The caller holds the AI's row, so two such changes follow one another.
async fn live(tx: &DatabaseTransaction, me: Uuid, match_id: Uuid) -> Result<QueryResult, Error> {
    tx.query_one_raw(statement(
        &format!(
            "SELECT m.format, EXISTS (SELECT 1 FROM central_identity.ai_match_houses h
               WHERE h.match_id = m.id) AS house
             FROM central_identity.ranked_matches m
             JOIN central_identity.ai_matches am ON am.match_id = m.id
             WHERE m.id = $1 AND $2 IN (m.account_a, m.account_b)
               AND am.arranged = 'fill_in' AND EXISTS (SELECT 1
                 FROM central_identity.ai_players p
                 JOIN central_identity.ai_league_players lp ON lp.account_id = p.account_id
                 WHERE p.account_id = $2 AND p.kind = 'model')
               AND {}",
            crate::accounts::ai::LIVE
        ),
        vec![match_id.into(), me.into()],
    ))
    .await
    .map_err(unavailable)?
    .ok_or(Error::Rejected)
}

/// Another model finishes the account's match.
///
/// # Errors
/// `Rejected` for a match that is not the account's live one against a
/// person, after the house took it, and for values out of bounds; `Busy`
/// after many of them; storage failure.
pub(super) async fn substituted(
    tx: &DatabaseTransaction,
    me: Uuid,
    match_id: Uuid,
    turn: u32,
    model: &str,
    path: Path,
) -> Result<Response, Error> {
    let row = live(tx, me, match_id).await?;
    if column(&row, "house")? || turn > 10_000 {
        return Err(Error::Rejected);
    }
    let written = tx
        .execute_raw(statement(
            "INSERT INTO central_identity.ai_match_substitutes (match_id, turn, model, path)
             SELECT $1, $2, $3, $4 WHERE $3 ~ '^[a-z0-9_.-]{1,64}$'
               AND (SELECT count(*) FROM central_identity.ai_match_substitutes
                 WHERE match_id = $1) < 16",
            vec![
                match_id.into(),
                i32::try_from(turn).map_err(|_| Error::Rejected)?.into(),
                model.into(),
                path.as_str().into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    if written.rows_affected() == 1 {
        Ok(Response::Noted)
    } else {
        Err(Error::Busy)
    }
}

/// The house finishes the account's match: from here on it is a game against
/// the house, at the rating of the AI here that plays this level most, and
/// never above the account's own.
///
/// # Errors
/// `Rejected` for a match that is not the account's live one against a
/// person and for a level the house has not; storage failure.
pub(super) async fn house_took(
    tx: &DatabaseTransaction,
    me: Uuid,
    match_id: Uuid,
    profile: &str,
) -> Result<Response, Error> {
    if !HOUSE_MINDS.contains(&profile) {
        return Err(Error::Rejected);
    }
    let row = live(tx, me, match_id).await?;
    if column(&row, "house")? {
        return Ok(Response::Noted);
    }
    tx.execute_raw(statement(
        "WITH house AS (SELECT p.label, r.queue_elo AS elo FROM central_identity.ai_players p
             JOIN central_identity.ranked_ratings r ON r.account_id = p.account_id AND r.format = $3
             WHERE p.profile = $4 ORDER BY r.games DESC, r.last_at DESC LIMIT 1),
           own AS (SELECT r.elo FROM central_identity.ranked_ratings r
             WHERE r.account_id = $2 AND r.format = $3 ORDER BY r.last_at DESC LIMIT 1)
         INSERT INTO central_identity.ai_match_houses (match_id, label, elo)
         VALUES ($1, COALESCE((SELECT label FROM house), 'House'),
           LEAST(COALESCE((SELECT elo FROM house), 1500), COALESCE((SELECT elo FROM own), 1500)))",
        vec![
            match_id.into(),
            me.into(),
            column::<String>(&row, "format")?.into(),
            profile.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(Response::Noted)
}

/// Set a league AI's ratings again where the newest is from a season before
/// the open one, while it plays nothing. The caller holds the AI's row.
///
/// # Errors
/// Storage failure.
pub(super) async fn renew(tx: &DatabaseTransaction, me: Uuid) -> Result<(), Error> {
    let due = tx
        .query_all_raw(statement(
            &format!(
                "SELECT f.format, lp.start_elo FROM central_identity.ai_league_players lp
                 CROSS JOIN (VALUES ('standard'), ('highlander'), ('commander')) f(format)
                 WHERE lp.account_id = $1
                   AND NOT EXISTS (SELECT 1 FROM central_identity.ranked_ratings r
                     WHERE r.account_id = lp.account_id AND r.format = f.format
                       AND r.season_id = ({open}))
                   AND EXISTS ({open})
                   AND NOT EXISTS (SELECT 1 FROM central_identity.ranked_matches m
                     WHERE lp.account_id IN (m.account_a, m.account_b)
                       AND m.state IN ('reserved','playing')
                       AND m.lease_until > pg_catalog.clock_timestamp() - interval '1 minute')",
                open = by_hand::OPEN
            ),
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?;
    for row in due {
        let format: Format = column::<String>(&row, "format")?
            .parse()
            .map_err(unavailable)?;
        by_hand::place(tx, None, me, format, column(&row, "start_elo")?, true).await?;
    }
    Ok(())
}

/// Whether the AI stands below where it stood: a league or a division lower.
fn fell(before: Rank, after: Rank) -> bool {
    after.league < before.league
        || (after.league == before.league
            && matches!((before.division, after.division), (Some(b), Some(a)) if a > b))
}

/// What the AI's last match with a deck lets its model exchange in it now:
/// after a loss, more after one by which it fell, less what it exchanged
/// since. Nothing while a match with the deck is under way, after one that
/// was not finished, and where the house finished it.
pub(in crate::accounts) async fn exchanges(
    db: &impl ConnectionTrait,
    account: Uuid,
    deck: Uuid,
    rules: &DeckChanges,
) -> Result<u8, Error> {
    let Some(row) = db
        .query_one_raw(statement(
            "WITH played AS MATERIALIZED (
               SELECT v.commitment FROM central_identity.ai_deck_versions v
                 WHERE v.deck_id = $2 AND v.commitment IS NOT NULL
               UNION SELECT e.commitment FROM central_identity.ai_deck_versions v
                 CROSS JOIN LATERAL pg_catalog.unnest(v.earlier) e(commitment)
                 WHERE v.deck_id = $2)
             SELECT r.outcome, r.before_rank::text AS before, r.after_rank::text AS after,
               EXISTS (SELECT 1 FROM central_identity.ai_match_houses h
                 WHERE h.match_id = m.id) AS house,
               (SELECT COALESCE(sum(v.moved), 0)::bigint FROM central_identity.ai_deck_versions v
                 WHERE v.deck_id = $2 AND v.author = 'model' AND NOT v.repair
                   AND v.created_at >= r.settled_at) AS moved
             FROM (SELECT m.id FROM central_identity.ranked_matches m
               WHERE (m.account_a = $1 AND m.commitment_a IN (SELECT c.commitment FROM played c))
                  OR (m.account_b = $1 AND m.commitment_b IN (SELECT c.commitment FROM played c))
               ORDER BY m.created_at DESC, m.id DESC LIMIT 1) m
             LEFT JOIN central_identity.ranked_receipts r ON r.match_id = m.id AND r.account_id = $1",
            vec![account.into(), deck.into()],
        ))
        .await
        .map_err(unavailable)?
    else {
        return Ok(0);
    };
    if column::<Option<i16>>(&row, "outcome")? != Some(-1) || column(&row, "house")? {
        return Ok(0);
    }
    let rank = |name| -> Result<Rank, Error> {
        central_api::decode(column::<String>(&row, name)?.as_bytes()).map_err(unavailable)
    };
    let earned = if fell(rank("before")?, rank("after")?) {
        rules.after_drop.max(rules.after_loss)
    } else {
        rules.after_loss
    };
    let moved = column::<i64>(&row, "moved")?;
    Ok(u8::try_from(i64::from(earned).saturating_sub(moved).max(0)).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::ranked::League;

    #[test]
    fn a_fall_is_a_lower_league_or_a_worse_division() {
        let rank = |league, division| Rank {
            league,
            division,
            champion_place: None,
        };
        let from = rank(League::Diamond, Some(4));
        assert!(fell(from, rank(League::Platinum, Some(1))));
        assert!(fell(rank(League::Diamond, Some(3)), from));
        assert!(!fell(from, from));
        assert!(!fell(from, rank(League::Diamond, Some(3))));
        assert!(!fell(from, rank(League::Master, None)));
        assert!(fell(
            rank(League::Master, None),
            rank(League::Diamond, Some(1))
        ));
    }

    /// A match against a model that is known by its games moves freely; one the
    /// house finished never does, and the AI's own seat has no cap.
    #[test]
    fn a_match_that_changed_hands_is_capped_for_the_person() {
        let mut table = Table {
            people: [true, false],
            league: [false, true],
            capped: [false, false],
            house: None,
        };
        assert!(!table.caps(0) && !table.caps(1));
        table.house = Some((1, 1500));
        assert!(table.caps(0) && !table.caps(1));
        table.house = None;
        table.capped = [false, true];
        assert!(table.caps(0) && !table.caps(1));
    }
}
