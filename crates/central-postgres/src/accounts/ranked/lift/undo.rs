//! Taking the lift back.

use super::super::{column, rules, scoring, statement, unavailable};
use super::{Change, DeckLifts, Error, Stored, Tally, begin, earlier, end, stored, write};
use sea_orm::{ConnectionTrait, DatabaseConnection, DatabaseTransaction, prelude::Uuid};
use std::collections::{BTreeMap, BTreeSet};

/// Take the lift back: each lifted deck loses the points it was given and
/// keeps what it won or lost since. One its owner has built a new list from
/// stays, because that list has started from those points; the report counts
/// them. Without `apply` nothing is written.
///
/// # Errors
/// As for [`lift_decks`](super::lift_decks).
pub async fn unlift_decks(db: &DatabaseConnection, apply: bool) -> Result<DeckLifts, Error> {
    let txn = begin(db, apply).await?;
    let mut lifts = DeckLifts {
        earlier: earlier(&txn).await?,
        ..DeckLifts::default()
    };
    for (format, accounts) in stored(&txn).await? {
        let mut tally = Tally::default();
        for (account, decks) in &accounts {
            let kept = kept(&txn, *account, &format).await?;
            let built_on = built_on(&txn, *account, &format, decks, &kept).await?;
            for deck in decks {
                let stays = built_on.contains(&deck.version);
                tally.report.built_on += u32::from(stays);
                let change = kept
                    .get(&deck.version)
                    .filter(|_| !stays)
                    .map(|kept| kept.back(deck));
                tally.count(deck, None, change.as_ref());
                if let (Some(change), true) = (change, apply) {
                    write(&txn, *account, &format, deck, &change).await?;
                    forget(&txn, *account, &format, deck).await?;
                }
            }
        }
        lifts.formats.insert(format, tally.report());
    }
    end(txn, apply).await?;
    Ok(lifts)
}

/// What a deck was before the lift and what the lift made of it.
struct Kept {
    elo: [i32; 2],
    owed: [i32; 2],
    anchor: [Option<i32>; 2],
    /// When it was lifted, in microseconds.
    at: i64,
}

impl Kept {
    /// What the deck goes back to: without the points it was given, with those
    /// it won or lost since. What it owes and its reference follow in the same way.
    fn back(&self, deck: &Stored) -> Change {
        let given = self.elo[1] - self.elo[0];
        let elo = (deck.deck.elo - given).max(rules::DECK_FLOOR);
        let whole = deck.deck.elo + deck.deck.owed - given - (self.owed[1] - self.owed[0]);
        let anchor = if deck.anchor == self.anchor[1] {
            self.anchor[0]
        } else {
            deck.anchor
                .map(|anchor| (anchor - given).max(rules::DECK_FLOOR))
        };
        Change {
            elo,
            owed: (whole - elo).max(0),
            anchor,
        }
    }
}

/// The account's lifted decks, by version.
async fn kept(
    txn: &DatabaseTransaction,
    account: Uuid,
    format: &str,
) -> Result<BTreeMap<Vec<u8>, Kept>, Error> {
    txn.query_all_raw(statement(
        "SELECT version,elo_before,elo_after,owed_before,owed_after,anchor_before,anchor_after,
             (EXTRACT(EPOCH FROM lifted_at)*1000000)::bigint AS at
         FROM central_identity.ranked_deck_lifts WHERE account_id=$1 AND format=$2",
        vec![account.into(), format.into()],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        let kept = Kept {
            elo: [column(row, "elo_before")?, column(row, "elo_after")?],
            owed: [column(row, "owed_before")?, column(row, "owed_after")?],
            anchor: [column(row, "anchor_before")?, column(row, "anchor_after")?],
            at: column(row, "at")?,
        };
        Ok((column(row, "version")?, kept))
    })
    .collect()
}

/// The lifted decks that are the same deck as a list first played since.
async fn built_on(
    txn: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    decks: &[Stored],
    kept: &BTreeMap<Vec<u8>, Kept>,
) -> Result<BTreeSet<Vec<u8>>, Error> {
    let mut found = BTreeSet::new();
    let Some(at) = kept.values().map(|kept| kept.at).min() else {
        return Ok(found);
    };
    for new in decks.iter().filter(|deck| deck.began > at) {
        let compared = scoring::compare(txn, account, format, &new.cards).await?;
        found.extend(
            compared
                .into_iter()
                .filter(|(version, (shared, copies))| {
                    kept.contains_key(version) && rules::same_deck(*shared, *copies)
                })
                .map(|(version, _)| version),
        );
    }
    Ok(found)
}

async fn forget(
    txn: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    deck: &Stored,
) -> Result<(), Error> {
    txn.execute_raw(statement(
        "DELETE FROM central_identity.ranked_deck_lifts
         WHERE account_id=$1 AND format=$2 AND version=$3",
        vec![account.into(), format.into(), deck.version.clone().into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::prelude::TimeDateTimeWithTimeZone;

    fn stored(elo: i32, owed: i32, anchor: Option<i32>) -> Stored {
        Stored {
            version: vec![1],
            cards: String::new(),
            deck: rules::Deck {
                elo,
                owed,
                progress: 10,
            },
            anchor,
            games: 10,
            first: TimeDateTimeWithTimeZone::UNIX_EPOCH,
            last: TimeDateTimeWithTimeZone::UNIX_EPOCH,
            running: true,
            began: 0,
            lasts: vec![0],
        }
    }

    /// An edit that stood at 300 and owed 40, lifted to 1400 and 350.
    fn kept() -> Kept {
        Kept {
            elo: [300, 1400],
            owed: [40, 350],
            anchor: [None, Some(1400)],
            at: 0,
        }
    }

    fn back(elo: i32, owed: i32, anchor: Option<i32>) -> (i32, i32, Option<i32>) {
        let change = kept().back(&stored(elo, owed, anchor));
        (change.elo, change.owed, change.anchor)
    }

    #[test]
    fn an_untouched_deck_goes_back_to_what_it_was() {
        assert_eq!(back(1400, 350, Some(1400)), (300, 40, None));
    }

    #[test]
    fn a_deck_played_since_keeps_what_it_won_and_what_it_paid_off() {
        // It won 30 points and thirteen of the deduction back.
        assert_eq!(back(1430, 337, Some(1400)), (330, 27, None));
        // It owes nothing any more, and its reference was frozen since.
        assert_eq!(back(1800, 0, Some(1790)), (700, 0, Some(690)));
        // Nothing falls below the floor.
        assert_eq!(back(1200, 340, Some(1200)), (150, 0, Some(150)));
    }
}
