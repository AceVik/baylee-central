//! The carousel's search window (owner, 29.11.2026: "Für die KIs sollten die
//! gleichen Bedingungen sein wie für die Menschen"; `docs/play/ai-matches.md`
//! section 7). An AI that asks waits as a person's ticket waits: its search
//! begins with its first ask that may wait, and each pair is judged by the
//! queue's own [`preference`], the window widening with the older search's
//! wait, the newcomer guard and the variety rule included. A partner that
//! has not asked (the house levels) has just begun. Only the AI asking
//! writes its own row (`ai_searches`); a search ends with the first match
//! made for the AI in its format after it began (an AI with free slots goes
//! on searching in its other formats) and lapses after [`LAPSE_SECONDS`]
//! without an ask, and both are read, never written by anyone else, so no
//! transaction waits on another AI's row.
use super::super::fill_in::policy::Candidate;
use super::super::matchmaking::{Seat, preference};
use super::super::{Error, column, statement, unavailable};
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};
use std::collections::BTreeMap;

/// A search the AI has not asked about for this long has lapsed, as a
/// ticket nobody polls does. Longer than a runner's longest wait between
/// two asks (`later` doubles from 30 s to ten minutes, jittered by up to a
/// quarter: 12.5 minutes), so a runner that keeps asking keeps its search.
pub(super) const LAPSE_SECONDS: i32 = 900;

/// The search `s` is still on: asked within the lapse (`$3` seconds), and no
/// match made for its AI in its format, in either seat, since it began.
const LIVE: &str =
    "s.asked_at > pg_catalog.clock_timestamp() - pg_catalog.make_interval(secs => $3)
    AND NOT EXISTS (SELECT 1 FROM central_identity.ranked_matches m
      WHERE m.account_a = s.account_id AND m.format = s.format AND m.created_at >= s.since)
    AND NOT EXISTS (SELECT 1 FROM central_identity.ranked_matches m
      WHERE m.account_b = s.account_id AND m.format = s.format AND m.created_at >= s.since)";

/// Begin or go on with the search of `me` in `format`: the Unix second it
/// began. One that ended or lapsed begins anew now, and so does one that
/// would begin after now (a clock set back), so the row's order holds.
pub(super) async fn begin(db: &DatabaseTransaction, me: Uuid, format: &str) -> Result<i64, Error> {
    let row = db
        .query_one_raw(statement(
            &format!(
                "INSERT INTO central_identity.ai_searches AS s (account_id, format, since, asked_at)
                 SELECT $1, $2, c.at, c.at FROM (SELECT pg_catalog.clock_timestamp() AS at) c
                 ON CONFLICT (account_id, format) DO UPDATE SET
                   since = CASE WHEN {LIVE} AND s.since <= EXCLUDED.asked_at
                     THEN s.since ELSE EXCLUDED.since END,
                   asked_at = EXCLUDED.asked_at
                 RETURNING floor(extract(epoch FROM since))::bigint AS at"
            ),
            vec![me.into(), format.into(), LAPSE_SECONDS.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    column(&row, "at")
}

/// The candidates the people's rule admits for `me` (queue Elo `elo`,
/// searching since `since`) in `format`, in their order.
pub(super) async fn admitted(
    db: &DatabaseTransaction,
    (me, since, elo): (Uuid, i64, i32),
    format: &str,
    candidates: Vec<Candidate>,
) -> Result<Vec<Candidate>, Error> {
    if candidates.is_empty() {
        return Ok(candidates);
    }
    let field = db
        .query_one_raw(statement(
            "SELECT floor(extract(epoch FROM pg_catalog.clock_timestamp()))::bigint AS clock,
               (SELECT count(*) FROM (SELECT 1 FROM central_identity.ai_searches
                 WHERE format = $1 AND since > pg_catalog.clock_timestamp() - interval '2 minutes'
                 LIMIT 7) a) <= 6 AS sparse",
            vec![format.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    let ids: Vec<Uuid> = candidates.iter().map(|c| c.id).collect();
    let rows = db
        .query_all_raw(statement(
            &format!(
                "SELECT s.account_id, floor(extract(epoch FROM s.since))::bigint AS at
                 FROM central_identity.ai_searches s
                 WHERE s.account_id = ANY($1) AND s.format = $2 AND {LIVE}"
            ),
            vec![ids.into(), format.into(), LAPSE_SECONDS.into()],
        ))
        .await
        .map_err(unavailable)?;
    let mut begun = BTreeMap::new();
    for row in rows {
        begun.insert(
            column::<Uuid>(&row, "account_id")?,
            column::<i64>(&row, "at")?,
        );
    }
    let me = Seat {
        id: me,
        at: since,
        elo,
    };
    Ok(admit(
        me,
        candidates,
        &begun,
        column(&field, "clock")?,
        column(&field, "sparse")?,
    ))
}

/// The candidates [`preference`] admits beside `me` at Unix second `now`,
/// each at its own search's beginning in `begun`, or `now` when it has none.
/// The repeat cost is the order's (`policy::order`), not the window's.
pub(super) fn admit(
    me: Seat,
    candidates: Vec<Candidate>,
    begun: &BTreeMap<Uuid, i64>,
    now: i64,
    sparse: bool,
) -> Vec<Candidate> {
    candidates
        .into_iter()
        .filter(|candidate| {
            let other = Seat {
                id: candidate.id,
                at: begun.get(&candidate.id).copied().unwrap_or(now).min(now),
                elo: candidate.elo,
            };
            preference(me, other, now, sparse, candidate.meetings).is_some()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::ranked::ai::AiKind;

    fn asking(at: i64, elo: i32) -> Seat {
        Seat {
            id: Uuid::from_u128(1),
            at,
            elo,
        }
    }

    fn house(id: u128, elo: i32) -> Candidate {
        Candidate {
            id: Uuid::from_u128(id),
            kind: AiKind::House,
            league: false,
            elo,
            meetings: 0,
            live: 0,
            free: true,
        }
    }

    fn ids(admitted: &[Candidate]) -> Vec<u128> {
        admitted.iter().map(|c| c.id.as_u128()).collect()
    }

    #[test]
    fn a_fresh_search_takes_only_the_near_and_its_wait_opens_the_rest() {
        let field = [house(2, 1550), house(3, 1750), house(4, 2000)];
        let none = BTreeMap::new();
        // Just begun: within 100 only, as a person's new ticket.
        assert_eq!(
            ids(&admit(asking(0, 1500), field.to_vec(), &none, 0, false)),
            vec![2]
        );
        // A busy field: 350 after 45 seconds, 600 after 75.
        assert_eq!(
            ids(&admit(asking(0, 1500), field.to_vec(), &none, 45, false)),
            vec![2, 3]
        );
        // A gap above 350 waits for the older to have waited two minutes,
        // while the house, which never asks, has always just begun.
        assert_eq!(
            ids(&admit(asking(0, 1500), field.to_vec(), &none, 119, false)),
            vec![2, 3]
        );
        assert_eq!(
            ids(&admit(asking(0, 1500), field.to_vec(), &none, 120, false)),
            vec![2, 3, 4]
        );
        // A sparse field opens sooner, but the guard is the same.
        assert_eq!(
            ids(&admit(asking(0, 1500), field.to_vec(), &none, 60, true)),
            vec![2, 3]
        );
    }

    #[test]
    fn a_partner_that_has_searched_long_sets_the_window() {
        let far = house(2, 2000);
        // The partner has asked for 130 seconds: the older search decides,
        // so even a fresh ask takes the wide gap, as between two tickets.
        let begun = BTreeMap::from([(far.id, 0)]);
        assert_eq!(
            ids(&admit(asking(130, 1500), vec![far], &begun, 130, false)),
            vec![2]
        );
        // Its search 60 seconds old: open by its wait, but too young for 500.
        let begun = BTreeMap::from([(far.id, 70)]);
        assert!(admit(asking(130, 1500), vec![far], &begun, 130, true).is_empty());
        // A beginning in the future (clock skew between statements) is now.
        let begun = BTreeMap::from([(far.id, 500)]);
        assert!(admit(asking(130, 1500), vec![far], &begun, 130, false).is_empty());
    }

    #[test]
    fn waiting_only_ever_widens_and_every_gap_plays() {
        for gap in [0, 100, 101, 300, 351, 600, 601, 5000] {
            for sparse in [false, true] {
                let mut open = false;
                for now in 0..=150 {
                    let found = !admit(
                        asking(0, 1500),
                        vec![house(2, 1500 + gap)],
                        &BTreeMap::new(),
                        now,
                        sparse,
                    )
                    .is_empty();
                    assert!(found || !open, "{gap} closes again at {now}");
                    open = found;
                }
                assert!(open, "{gap} never plays");
            }
        }
    }
}
