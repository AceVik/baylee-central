//! The one-time lift of the decks that stand low only because every deck but
//! an account's first began at 150 before 22.12.2026 (owner, that day). The
//! settled matches of a format are played again in their order, and each such
//! deck moves from its start under the present rule ([`replay`]).
//!
//! No deck is lowered, and no player's rating, receipt, match or past season
//! is touched. The rank of a lifted deck in the running season follows its
//! Elo, and the badge triggers grant what it reaches, as a settlement would.
//! What it was before is kept, so the lift can be taken back.

use super::rules::{self, Deck, Outcome};
use super::{api, column, placement, scoring, statement, unavailable};
use central_api::Error;
use replay::{Account, Game, Replayed, Side, Version};
use sea_orm::{
    AccessMode, ConnectionTrait, DatabaseConnection, DatabaseTransaction, IsolationLevel,
    QueryResult, TransactionTrait,
    prelude::{TimeDateTimeWithTimeZone, Uuid},
};
use std::collections::{BTreeMap, BTreeSet};

mod replay;
mod undo;
pub use undo::unlift_decks;

/// A start above this was no residue of a complete replacement. Decks of one
/// colour began higher because their basic lands counted as shared.
const RESIDUE: i32 = 300;

/// From this migration on a game counts by the ones before it in its week.
/// Nothing is settled between it and the start of its service, and after a
/// rollback no lift is run (`docs/operations.md`).
const REPEATS_SINCE: &str = "m20261223_000079_deck_lines";

/// How many places a report follows at the head of a format's deck table.
const TOP: usize = 20;
/// A deck that ends above this is reported by its Elo.
const HIGH: i32 = 2000;

/// What a lift does, or did, to the decks of one format. It names no account
/// and no deck.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckLift {
    /// Every rated deck of the format.
    pub decks: u32,
    /// Those that began too low.
    pub meant: u32,
    /// Those of them that rise (or, taken back, fall).
    pub lifted: u32,
    /// Those of the lifted that began above 300, for their basic lands.
    pub shared_lands: u32,
    /// Those of the lifted with games the replay could not find: their receipt
    /// went with an erased opponent, or it does not tell which deck played.
    pub incomplete: u32,
    /// Those games. Each counts as lost.
    pub missing_games: u32,
    /// Taking back only: lifted decks that stay, because their owner has since
    /// played a list that started from what the lift gave them.
    pub built_on: u32,
    /// Decks by league before: Unranked, then Paper to Champion.
    pub before: [u32; 12],
    /// The same after.
    pub after: [u32; 12],
    /// The median change of the changed decks.
    pub median: i32,
    /// The largest one.
    pub largest: i32,
    /// Where the first twenty of the running season's table stand after it.
    pub top: Vec<u32>,
    /// Elo before and after of the changed decks that end above 2,000.
    pub high: Vec<[i32; 2]>,
}

/// The report by format, and whether an earlier run already lifted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckLifts {
    /// By the format's storage key.
    pub formats: BTreeMap<String, DeckLift>,
    /// Decks an earlier run lifted. The lift is done once: with any, this one
    /// changes nothing.
    pub earlier: u32,
}

/// One stored deck.
struct Stored {
    version: Vec<u8>,
    cards: String,
    deck: Deck,
    anchor: Option<i32>,
    games: i32,
    /// Its record in the season it was last played in.
    first: TimeDateTimeWithTimeZone,
    last: TimeDateTimeWithTimeZone,
    /// Whether that is the running season.
    running: bool,
    /// The first settlement and the last of each season, in microseconds.
    began: i64,
    lasts: Vec<i64>,
}

/// The decks of every format, by account.
type Formats = BTreeMap<String, BTreeMap<Uuid, Vec<Stored>>>;

impl Stored {
    fn rank(&self, elo: i32) -> rules::Rank {
        rules::rank(
            elo,
            self.deck.progress,
            (self.last - self.first).whole_days(),
            0,
        )
    }

    fn league(&self, elo: i32) -> usize {
        usize::try_from(self.rank(elo).league + 1).unwrap_or(0)
    }
}

/// What a deck becomes.
struct Change {
    elo: i32,
    owed: i32,
    anchor: Option<i32>,
}

/// Lift the decks that began too low; settlements wait until it is done.
/// Without `apply` nothing is written and nobody waits (a dry run).
///
/// # Errors
/// [`Error::Unavailable`] when the database fails. Without `apply` nothing is
/// written then; with it the answer to the commit may be what was lost, and a
/// dry run tells.
pub async fn lift_decks(db: &DatabaseConnection, apply: bool) -> Result<DeckLifts, Error> {
    let txn = begin(db, apply).await?;
    let mut lifts = DeckLifts {
        earlier: earlier(&txn).await?,
        ..DeckLifts::default()
    };
    for (format, accounts) in stored(&txn).await? {
        let replays = if lifts.earlier == 0 {
            play_again(&txn, &format, &accounts).await?
        } else {
            Vec::new()
        };
        let mut replays = replays.into_iter().flatten();
        let mut tally = Tally::default();
        for (account, decks) in &accounts {
            for deck in decks {
                let replayed = replays
                    .next()
                    .flatten()
                    .filter(|r| r.meant)
                    .map(|r| r.with_lost(deck.games - r.games));
                let change = replayed
                    .filter(|r| r.deck.elo > deck.deck.elo)
                    .map(|r| Change {
                        elo: r.deck.elo,
                        owed: r.deck.owed,
                        anchor: deck.anchor.max(r.anchor),
                    });
                tally.count(deck, replayed, change.as_ref());
                if let (Some(change), true) = (change, apply) {
                    keep(&txn, *account, &format, deck, &change).await?;
                    write(&txn, *account, &format, deck, &change).await?;
                }
            }
        }
        lifts.formats.insert(format, tally.report());
    }
    end(txn, apply).await?;
    Ok(lifts)
}

/// The counts of one format so far.
#[derive(Default)]
struct Tally {
    report: DeckLift,
    /// Elo before and after of every changed deck.
    changed: Vec<[i32; 2]>,
    /// The same of every deck in the running season's table.
    table: Vec<[i32; 2]>,
}

impl Tally {
    fn count(&mut self, deck: &Stored, meant: Option<Replayed>, change: Option<&Change>) {
        let report = &mut self.report;
        let elo = [deck.deck.elo, change.map_or(deck.deck.elo, |c| c.elo)];
        report.decks += 1;
        report.before[deck.league(elo[0])] += 1;
        report.after[deck.league(elo[1])] += 1;
        report.meant += u32::from(meant.is_some());
        if deck.running && deck.league(elo[0]) > 0 {
            self.table.push(elo);
        }
        if change.is_none() {
            return;
        }
        self.changed.push(elo);
        report.lifted += 1;
        if let Some(replayed) = meant {
            report.shared_lands += u32::from(replayed.began > RESIDUE);
            let missing = u32::try_from(deck.games - replayed.games).unwrap_or(0);
            report.incomplete += u32::from(missing > 0);
            report.missing_games += missing;
        }
        if elo[1] > HIGH {
            report.high.push(elo);
        }
    }

    fn report(self) -> DeckLift {
        let mut moves: Vec<_> = self.changed.iter().map(|elo| elo[1] - elo[0]).collect();
        moves.sort_unstable_by_key(|by| by.abs());
        let mut high = self.report.high;
        high.sort_unstable_by_key(|elo| std::cmp::Reverse(elo[1]));
        DeckLift {
            median: moves.get(moves.len() / 2).copied().unwrap_or(0),
            largest: moves.last().copied().unwrap_or(0),
            top: places(&self.table),
            high,
            ..self.report
        }
    }
}

/// Where the first [`TOP`] of a table stand once every deck in it has its
/// second Elo. Equal ones keep the order they are listed in.
fn places(table: &[[i32; 2]]) -> Vec<u32> {
    let order = |side: usize| {
        let mut order: Vec<_> = (0..table.len()).collect();
        order.sort_by_key(|&at| std::cmp::Reverse(table[at][side]));
        order
    };
    let after = order(1);
    order(0)
        .iter()
        .take(TOP)
        .filter_map(|deck| (1..).zip(&after).find(|(_, at)| *at == deck))
        .map(|(place, _)| place)
        .collect()
}

/// A run that writes holds every rating. One that only reads sees the store as
/// it stands at this moment and holds nothing up.
async fn begin(db: &DatabaseConnection, apply: bool) -> Result<DatabaseTransaction, Error> {
    if !apply {
        return db
            .begin_with_config(
                Some(IsolationLevel::RepeatableRead),
                Some(AccessMode::ReadOnly),
            )
            .await
            .map_err(unavailable);
    }
    let txn = db.begin().await.map_err(unavailable)?;
    scoring::hold_all(&txn).await?;
    Ok(txn)
}

async fn end(txn: DatabaseTransaction, apply: bool) -> Result<(), Error> {
    let ended = if apply {
        txn.commit().await
    } else {
        txn.rollback().await
    };
    ended.map_err(unavailable)
}

async fn earlier(txn: &DatabaseTransaction) -> Result<u32, Error> {
    let row = txn
        .query_one_raw(statement(
            "SELECT COUNT(*)::integer AS n FROM central_identity.ranked_deck_lifts",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    u32::try_from(column::<i32>(&row, "n")?).map_err(unavailable)
}

/// Every rated deck, with its record in the season it was last played in.
async fn stored(txn: &DatabaseTransaction) -> Result<Formats, Error> {
    let progress = placement::progress("d");
    let rows = txn
        .query_all_raw(statement(
            &format!("SELECT v.format,v.account_id,v.version,v.cards::text AS cards,v.elo,COALESCE(o.owed,0) AS owed,v.anchor,d.games,
                 LEAST(10,{progress})::integer AS progress,d.first_at,d.last_at,
                 (EXTRACT(EPOCH FROM d.first_at)*1000000)::bigint AS began,
                 (EXTRACT(EPOCH FROM d.last_at)*1000000)::bigint AS played,
                 (s.starts_at<=transaction_timestamp() AND
                  (s.ends_at IS NULL OR s.ends_at>transaction_timestamp())) AS running
             FROM central_identity.ranked_deck_versions v
             JOIN central_identity.ranked_deck_ratings d USING (account_id,format,version)
             LEFT JOIN central_identity.ranked_deck_deductions o USING (account_id,format,version)
             JOIN central_identity.ranked_seasons s ON s.id=d.season_id
             ORDER BY v.format,v.account_id,v.version,d.last_at,d.season_id"),
            vec![],
        ))
        .await
        .map_err(unavailable)?;
    let mut formats = Formats::new();
    for row in &rows {
        let decks = formats
            .entry(column(row, "format")?)
            .or_default()
            .entry(column(row, "account_id")?)
            .or_default();
        let version: Vec<u8> = column(row, "version")?;
        // One row a season, the last one last: its record is the deck's.
        let mut lasts = decks
            .pop_if(|deck: &mut Stored| deck.version == version)
            .map_or_else(Vec::new, |deck| deck.lasts);
        lasts.push(column(row, "played")?);
        decks.push(Stored {
            version,
            cards: column(row, "cards")?,
            deck: Deck {
                elo: column(row, "elo")?,
                owed: column(row, "owed")?,
                progress: column(row, "progress")?,
            },
            anchor: column(row, "anchor")?,
            games: column(row, "games")?,
            first: column(row, "first_at")?,
            last: column(row, "last_at")?,
            running: column(row, "running")?,
            began: column(row, "began")?,
            lasts,
        });
    }
    Ok(formats)
}

/// Every deck of the format after the replay, in the order of `accounts`.
async fn play_again(
    txn: &DatabaseTransaction,
    format: &str,
    accounts: &BTreeMap<Uuid, Vec<Stored>>,
) -> Result<Vec<Vec<Option<Replayed>>>, Error> {
    let machines: BTreeSet<Uuid> = txn
        .query_all_raw(statement(
            "SELECT account_id FROM central_identity.ai_players",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| column(row, "account_id"))
        .collect::<Result<_, _>>()?;
    let mut books = Vec::with_capacity(accounts.len());
    for (account, decks) in accounts {
        let mut versions = Vec::with_capacity(decks.len());
        for deck in decks {
            let compared = if decks.len() > 1 {
                scoring::compare(txn, *account, format, &deck.cards).await?
            } else {
                BTreeMap::new()
            };
            versions.push(Version {
                first: deck.began,
                lasts: deck.lasts.clone(),
                compared: decks
                    .iter()
                    .enumerate()
                    .filter_map(|(at, other)| Some((at, *compared.get(&other.version)?)))
                    .collect(),
            });
        }
        books.push(Account {
            versions,
            machine: machines.contains(account),
        });
    }
    let places: BTreeMap<_, _> = accounts.keys().copied().zip(0..).collect();
    // Two matches settled in the same microsecond go by their game's ID.
    let games = txn
        .query_all_raw(statement(
            "SELECT (EXTRACT(EPOCH FROM a.settled_at)*1000000)::bigint AS at,
                 (EXTRACT(EPOCH FROM s.starts_at)*1000000)::bigint AS season,
                 m.account_a,m.account_b,m.commitment_a,m.commitment_b,a.elo_gap,a.outcome,
                 CASE WHEN a.settled_at>=(SELECT to_timestamp(applied_at) FROM public.seaql_migrations WHERE version=$2)
                 THEN (SELECT COUNT(*) FROM (SELECT 1 FROM central_identity.ranked_receipts e
                     WHERE e.account_id=a.account_id AND e.opponent_id=a.opponent_id AND e.settled_at<a.settled_at
                     AND e.settled_at>=date_trunc('week',a.settled_at,'UTC') LIMIT $3) week)
                 ELSE 0 END::integer AS earlier,
                 a.deck_result::text AS deck_a,b.deck_result::text AS deck_b
             FROM central_identity.ranked_matches m
             JOIN central_identity.ranked_seasons s ON s.id=m.season_id
             JOIN central_identity.ranked_receipts a ON a.match_id=m.id AND a.account_id=m.account_a
             JOIN central_identity.ranked_receipts b ON b.match_id=m.id AND b.account_id=m.account_b
             WHERE m.format=$1 ORDER BY a.settled_at,m.game_id",
            vec![
                format.into(),
                REPEATS_SINCE.into(),
                rules::REPEATS_COUNTED.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| game(row, &places))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(replay::replay(&books, &games))
}

fn game(row: &QueryResult, places: &BTreeMap<Uuid, usize>) -> Result<Game, Error> {
    let earlier = column(row, "earlier")?;
    let side = |account, commitment, deck| -> Result<Side, Error> {
        let result: api::DeckResult =
            central_api::decode(column::<String>(row, deck)?.as_bytes()).map_err(unavailable)?;
        Ok(Side {
            account: *places
                .get(&column::<Uuid>(row, account)?)
                .ok_or(Error::Unavailable)?,
            commitment: column(row, commitment)?,
            before: Deck {
                elo: result.elo - result.delta,
                // A receipt keeps no deduction; a match before this rule had none.
                owed: 0,
                progress: if result.before.league == api::League::Unranked {
                    i32::from(result.placement_games) - rules::placement_step(earlier)
                } else {
                    rules::PLACED_AFTER
                },
            },
            after: result.elo,
        })
    };
    Ok(Game {
        at: column(row, "at")?,
        season: column(row, "season")?,
        sides: [
            side("account_a", "commitment_a", "deck_a")?,
            side("account_b", "commitment_b", "deck_b")?,
        ],
        gap: column(row, "elo_gap")?,
        outcome: match column::<i16>(row, "outcome")? {
            1 => Outcome::FirstWin,
            -1 => Outcome::SecondWin,
            _ => Outcome::Draw,
        },
        earlier,
    })
}

/// Remember what the deck was.
async fn keep(
    txn: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    deck: &Stored,
    change: &Change,
) -> Result<(), Error> {
    txn.execute_raw(statement(
        "INSERT INTO central_identity.ranked_deck_lifts
         (account_id,format,version,elo_before,elo_after,owed_before,owed_after,anchor_before,anchor_after)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        vec![
            account.into(),
            format.into(),
            deck.version.clone().into(),
            deck.deck.elo.into(),
            change.elo.into(),
            deck.deck.owed.into(),
            change.owed.into(),
            deck.anchor.into(),
            change.anchor.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// The deck itself, and its row of the running season if it has one. A past
/// season keeps the Elo and rank it closed with.
async fn write(
    txn: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    deck: &Stored,
    change: &Change,
) -> Result<(), Error> {
    let key = |mut values: Vec<sea_orm::Value>| {
        values.extend([account.into(), format.into(), deck.version.clone().into()]);
        values
    };
    txn.execute_raw(statement(
        "UPDATE central_identity.ranked_deck_versions SET elo=$1,anchor=$2
         WHERE account_id=$3 AND format=$4 AND version=$5",
        key(vec![change.elo.into(), change.anchor.into()]),
    ))
    .await
    .map_err(unavailable)?;
    if change.owed != deck.deck.owed {
        scoring::owe(txn, account, format, &deck.version, change.owed).await?;
    }
    let rank = deck.rank(change.elo);
    txn.execute_raw(statement(
        "UPDATE central_identity.ranked_deck_ratings SET elo=$1,league=$2,division=$3
         WHERE account_id=$4 AND format=$5 AND version=$6 AND season_id=(
             SELECT s.id FROM central_identity.ranked_seasons s
             WHERE s.starts_at<=transaction_timestamp()
             AND (s.ends_at IS NULL OR s.ends_at>transaction_timestamp()))",
        key(vec![
            change.elo.into(),
            i16::try_from(rank.league.max(0))
                .map_err(unavailable)?
                .into(),
            i16::try_from(rank.division).map_err(unavailable)?.into(),
        ]),
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}
