//! Settlement under the verified host's locked match and its two exclusive seats.
//! All four ratings and both evidence receipts live in the caller's transaction.

use super::rules::{self, Deck, Outcome, Player, Rank};
use super::{Error, api, boards, by_hand, column as get, league, statement, unavailable};
use sea_orm::{
    ConnectionTrait, DatabaseTransaction, QueryResult, Value,
    prelude::{TimeDateTimeWithTimeZone, Uuid},
};

mod decks;
mod players;
pub(super) use decks::{compare, owe, preview, table_version};
pub(super) use players::freeze_decks;

struct Fixture {
    id: Uuid,
    /// The season each seat's result counts in.
    seasons: [Uuid; 2],
    format: String,
    accounts: [Uuid; 2],
    decks: [String; 2],
    now: TimeDateTimeWithTimeZone,
}

impl Fixture {
    fn key(&self, seat: usize) -> Vec<Value> {
        vec![
            self.seasons[seat].into(),
            self.format.as_str().into(),
            self.accounts[seat].into(),
        ]
    }
}

struct Career {
    /// A league AI's: its rank is its rating's from the first game on.
    placed: bool,
    credit: i16,
    /// A deck's games that counted nothing.
    uncounted: i32,
    wins: i32,
    losses: i32,
    draws: i32,
    first: TimeDateTimeWithTimeZone,
    rank: Rank,
    last: TimeDateTimeWithTimeZone,
}

impl Career {
    fn fresh(now: TimeDateTimeWithTimeZone) -> Self {
        Self {
            placed: false,
            credit: 0,
            uncounted: 0,
            wins: 0,
            losses: 0,
            draws: 0,
            first: now,
            last: now,
            rank: Rank {
                league: 0,
                division: 0,
            },
        }
    }

    fn read(row: &QueryResult) -> Result<Self, Error> {
        Ok(Self {
            placed: false,
            credit: 0,
            uncounted: 0,
            wins: get(row, "wins")?,
            losses: get(row, "losses")?,
            draws: get(row, "draws")?,
            first: get(row, "first_at")?,
            last: get(row, "last_at")?,
            rank: Rank {
                league: i32::from(get::<i16>(row, "league")?),
                division: i32::from(get::<i16>(row, "division")?),
            },
        })
    }

    fn deck(row: &QueryResult) -> Result<Self, Error> {
        Ok(Self {
            credit: get(row, "placement_credit")?,
            uncounted: get(row, "uncounted")?,
            ..Self::read(row)?
        })
    }

    fn progress(&self) -> i32 {
        (self.games() - self.uncounted).saturating_add(i32::from(self.credit))
    }

    fn games(&self) -> i32 {
        self.wins + self.losses + self.draws
    }

    fn played(&mut self, mark: i16, elo: i32, now: TimeDateTimeWithTimeZone) -> Result<(), Error> {
        self.games().checked_add(1).ok_or(Error::Unavailable)?;
        match mark {
            1 => self.wins += 1,
            -1 => self.losses += 1,
            0 => self.draws += 1,
            _ => return Err(Error::Unavailable),
        }
        self.rank = if self.placed {
            rules::placed_rank(elo)
        } else {
            rules::rank(elo, self.progress(), (now - self.first).whole_days(), 0)
        };
        self.last = now;
        Ok(())
    }

    fn values(&self) -> Result<Vec<Value>, Error> {
        Ok(vec![
            self.games().into(),
            self.wins.into(),
            self.losses.into(),
            self.draws.into(),
            self.first.into(),
            // Champion is published, never stored with a rating.
            i16::try_from(self.rank.league.clamp(0, 9))
                .map_err(unavailable)?
                .into(),
            i16::try_from(self.rank.division)
                .map_err(unavailable)?
                .into(),
        ])
    }
}

fn public_elo(player: Player) -> i32 {
    rules::rounded(player.score)
}

fn published(
    career: &Career,
    elo: i32,
    now: TimeDateTimeWithTimeZone,
    champion: Option<u8>,
) -> Result<api::Rank, Error> {
    let rank = if career.placed {
        rules::placed_rank(elo)
    } else {
        rules::rank(
            elo,
            career.progress(),
            (now - career.first).whole_days(),
            (now - career.last).whole_days(),
        )
    };
    let league = if champion.is_some() {
        10
    } else {
        i16::try_from(rank.league).map_err(unavailable)?
    };
    boards::wire_rank(
        league,
        i16::try_from(rank.division).map_err(unavailable)?,
        if career.placed {
            rules::PLACED_AFTER
        } else {
            career.progress()
        },
        champion,
    )
}

fn serialized(rank: api::Rank) -> Result<String, Error> {
    String::from_utf8(central_api::encode(&rank).map_err(unavailable)?).map_err(unavailable)
}

/// Read the immutable scores saved with the engine result, even after later matches.
pub(super) async fn receipt(
    tx: &DatabaseTransaction,
    match_id: Uuid,
    account: Uuid,
) -> Result<(i32, i32, api::Rank, api::Rank, api::DeckResult), Error> {
    let row=tx.query_one_raw(statement(
        "SELECT elo,delta,before_rank::text,after_rank::text,deck_result::text FROM central_identity.ranked_receipts
         WHERE match_id=$1 AND account_id=$2",vec![match_id.into(),account.into()],
    )).await.map_err(unavailable)?.ok_or(Error::Unavailable)?;
    let read =
        |name| central_api::decode(get::<String>(&row, name)?.as_bytes()).map_err(unavailable);
    Ok((
        get(&row, "elo")?,
        get(&row, "delta")?,
        read("before_rank")?,
        read("after_rank")?,
        central_api::decode(get::<String>(&row, "deck_result")?.as_bytes()).map_err(unavailable)?,
    ))
}

/// The advisory locks around ratings: one for every settlement together, one
/// for each account. The first number is the one the migrations use
/// (`central_migration`), the second key 3 is free there.
const SETTLEMENTS: (i32, i32) = (1_862_384_219, 3);
const ACCOUNT: i32 = 1_862_384_220;

/// Hold these accounts' ratings until the transaction ends. A settlement
/// reads them, computes and writes: two at once for one account (an AI plays
/// several matches at a time) started from the same rating, and one of the two
/// results was lost. Always in the same order, so that two never wait for
/// each other. Several settlements of other accounts run side by side.
pub(super) async fn hold(tx: &DatabaseTransaction, accounts: &[Uuid]) -> Result<(), Error> {
    let (all, key) = SETTLEMENTS;
    tx.execute_raw(statement(
        "SELECT pg_catalog.pg_advisory_xact_lock_shared($1,$2)",
        vec![all.into(), key.into()],
    ))
    .await
    .map_err(unavailable)?;
    let mut accounts = accounts.to_vec();
    accounts.sort_unstable();
    for account in accounts {
        tx.execute_raw(statement(
            "SELECT pg_catalog.pg_advisory_xact_lock($1,pg_catalog.hashtext($2::uuid::text))",
            vec![ACCOUNT.into(), account.into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(())
}

/// The time now, not when the transaction began. A settlement reads it once it
/// holds its accounts, so the times of one account's results are in the order
/// they were counted in, whichever of two began first.
async fn clock(tx: &DatabaseTransaction) -> Result<TimeDateTimeWithTimeZone, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT pg_catalog.clock_timestamp() AS now",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    get(&row, "now")
}

/// Hold every rating: no settlement runs until the transaction ends.
pub(super) async fn hold_all(tx: &DatabaseTransaction) -> Result<(), Error> {
    let (all, key) = SETTLEMENTS;
    tx.execute_raw(statement(
        "SELECT pg_catalog.pg_advisory_xact_lock($1,$2)",
        vec![all.into(), key.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// The season a result counts in: the one its match began in, unless the
/// account has already played in a later one. Counting on in
/// the closed season made the next one's figures, which are the career less the
/// season before, fall below zero, and no page showed the account any more.
async fn season(
    tx: &DatabaseTransaction,
    begun: Uuid,
    format: &str,
    account: Uuid,
) -> Result<Uuid, Error> {
    let later = tx
        .query_one_raw(statement(
            "SELECT s.id FROM central_identity.ranked_ratings r
             JOIN central_identity.ranked_seasons s ON s.id=r.season_id
             WHERE r.account_id=$1 AND r.format=$2 AND s.starts_at>
                 (SELECT b.starts_at FROM central_identity.ranked_seasons b WHERE b.id=$3)
             ORDER BY s.starts_at DESC LIMIT 1",
            vec![account.into(), format.into(), begun.into()],
        ))
        .await
        .map_err(unavailable)?;
    later.map_or(Ok(begun), |row| get(&row, "id"))
}

/// The outcome as the seat with this mark sees it.
const fn seen_by(mark: i16) -> Outcome {
    match mark {
        1 => Outcome::FirstWin,
        -1 => Outcome::SecondWin,
        _ => Outcome::Draw,
    }
}

/// How far one game moves a seat's player and deck, at most and at least.
#[derive(Clone, Copy)]
struct Limits {
    /// Against a rating that is still a guess: ten points, won or lost.
    guessed: bool,
    /// What a loss costs a person ([`rules::most_lost`]).
    lost: Option<i32>,
    /// For a person's win, how long a row it makes ([`rules::row`]).
    won: Option<u8>,
}

impl Limits {
    /// This seat's, `gap` above the other one, with these games behind the two.
    fn of(
        table: &league::Table,
        accounts: [Uuid; 2],
        seat: usize,
        gap: i32,
        mark: i16,
        recent: &[Vec<players::Prior>; 2],
    ) -> Self {
        let (person, other) = (table.people[seat], 1 - seat);
        let recent = &recent[seat];
        let against = table.people[other].then_some(accounts[other]);
        Self {
            guessed: table.caps(seat),
            lost: if person {
                rules::most_lost(gap, players::level(recent))
            } else {
                None
            },
            won: (person && mark == 1).then(|| players::row(recent, gap, against)),
        }
    }

    /// A player after the game, `after` as the two ratings alone have it.
    fn player(self, before: Player, after: Player) -> Player {
        let after = self.won.map_or(after, |row| rules::won(before, after, row));
        let after = if self.guessed {
            rules::capped(before, after)
        } else {
            after
        };
        self.lost
            .map_or(after, |most| rules::spared(before, after, most))
    }

    /// The first of two decks after the game, as [`rules::deck_after_repeat`].
    fn deck(self, decks: [Deck; 2], pilot_gap: i32, outcome: Outcome, earlier: i32) -> Deck {
        let rule = if self.guessed {
            rules::deck_capped
        } else {
            rules::deck_after_repeat
        };
        let [before, against] = decks;
        let after = rule(before, against, pilot_gap, outcome, earlier);
        if self.won.is_some() {
            return rules::deck_won(before, after);
        }
        self.lost
            .map_or(after, |most| rules::deck_spared(before, after, most))
    }
}

/// The match to settle, its row and both players' held.
async fn fixture(tx: &DatabaseTransaction, match_id: Uuid) -> Result<Fixture, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT season_id,format,account_a,account_b,deck_a::text,deck_b::text
         FROM central_identity.ranked_matches WHERE id=$1 FOR UPDATE",
            vec![match_id.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    let accounts: [Uuid; 2] = [get(&row, "account_a")?, get(&row, "account_b")?];
    hold(tx, &accounts).await?;
    let now = clock(tx).await?;
    let (begun, format): (Uuid, String) = (get(&row, "season_id")?, get(&row, "format")?);
    Ok(Fixture {
        id: match_id,
        seasons: [
            season(tx, begun, &format, accounts[0]).await?,
            season(tx, begun, &format, accounts[1]).await?,
        ],
        format,
        accounts,
        decks: [get(&row, "deck_a")?, get(&row, "deck_b")?],
        now,
    })
}

pub(super) async fn settle(
    tx: &DatabaseTransaction,
    match_id: Uuid,
    outcome: i16,
) -> Result<(), Error> {
    let (result, marks) = match outcome {
        0 => (Outcome::Draw, [0, 0]),
        1 => (Outcome::FirstWin, [1, -1]),
        2 => (Outcome::SecondWin, [-1, 1]),
        _ => return Err(Error::Rejected),
    };
    let fixture = fixture(tx, match_id).await?;
    boards::publish(tx, fixture.seasons[0]).await?;
    if fixture.seasons[1] != fixture.seasons[0] {
        boards::publish(tx, fixture.seasons[1]).await?;
    }
    let mut players = [
        players::load(tx, &fixture, 0).await?,
        players::load(tx, &fixture, 1).await?,
    ];
    let table = league::table(tx, match_id, &fixture.format, fixture.accounts).await?;
    let own = players.each_ref().map(|p| p.player);
    let prior = table.players(own);
    let elos = prior.map(public_elo);
    let gap = elos[0] - elos[1];
    let recent = [
        players::recent(tx, &fixture, 0).await?,
        players::recent(tx, &fixture, 1).await?,
    ];
    let upsets = [
        players::evidence(&recent[0], gap, fixture.accounts[1]),
        players::evidence(&recent[1], -gap, fixture.accounts[0]),
    ];
    let repeats = players::repeats(tx, &fixture).await?;
    let next = rules::settle(prior, result, upsets, repeats);
    let mut decks = [
        decks::load(tx, &fixture, 0).await?,
        decks::load(tx, &fixture, 1).await?,
    ];
    let own_deck = decks.each_ref().map(decks::Standing::deck);
    let old_deck = table.decks(own_deck);
    let earlier = players::games_between(tx, &fixture).await?;
    for seat in 0..2 {
        let other = 1 - seat;
        let seat_gap = elos[seat] - elos[other];
        let mark = marks[seat];
        let taken = table.taken(seat);
        let limits = Limits::of(&table, fixture.accounts, seat, seat_gap, mark, &recent);
        let next_deck = if taken {
            own_deck[seat]
        } else {
            let decks = [old_deck[seat], old_deck[other]];
            limits.deck(decks, seat_gap, seen_by(mark), earlier)
        };
        // A league AI earns no badge, and nothing that follows one.
        by_hand::by_hand(tx, table.league[seat]).await?;
        let deck_result =
            decks::save(tx, &fixture, seat, &mut decks[seat], next_deck, mark).await?;
        let player = &mut players[seat];
        let champion = boards::champion_place(
            tx,
            fixture.seasons[seat],
            &fixture.format,
            fixture.accounts[seat],
        )
        .await?;
        let elo_before = public_elo(own[seat]);
        player.career.placed = table.league[seat];
        let before = published(&player.career, elo_before, fixture.now, champion)?;
        player.player = if taken {
            own[seat].only_counted()
        } else {
            limits.player(prior[seat], next[seat])
        };
        let elo_after = public_elo(player.player);
        player.career.played(mark, elo_after, fixture.now)?;
        players::save(tx, &fixture, seat, player).await?;
        by_hand::by_hand(tx, false).await?;
        let after = published(&player.career, elo_after, fixture.now, champion)?;
        let deck_result = String::from_utf8(central_api::encode(&deck_result)?);
        keep_receipt(
            tx,
            vec![
                fixture.id.into(),
                fixture.accounts[seat].into(),
                fixture.format.as_str().into(),
                fixture.accounts[other].into(),
                (prior[other].games >= rules::PLACEMENT_GAMES).into(),
                seat_gap.into(),
                mark.into(),
                (elo_after - elo_before).into(),
                elo_after.into(),
                serialized(before)?.into(),
                serialized(after)?.into(),
                deck_result.map_err(unavailable)?.into(),
                fixture.now.into(),
            ],
        )
        .await?;
    }
    Ok(())
}

/// Write a seat's receipt, its values in the columns' order.
async fn keep_receipt(tx: &DatabaseTransaction, values: Vec<Value>) -> Result<(), Error> {
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ranked_receipts
            (match_id,account_id,format,opponent_id,opponent_established,elo_gap,outcome,delta,elo,before_rank,after_rank,deck_result,settled_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::jsonb,$11::jsonb,$12::jsonb,$13)",
        values,
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

#[cfg(test)]
mod tests;
