use super::{
    Career, ConnectionTrait, DatabaseTransaction, Error, Fixture, Player, get, public_elo, rules,
    statement, unavailable,
};
use sea_orm::prelude::Uuid;

pub(super) struct Standing {
    pub(super) player: Player,
    pub(super) career: Career,
}

/// Freeze every 40-game version once at this account's season cut, from the
/// season it played last. Later edits compare directly to these references
/// until the next cut.
pub(in super::super) async fn freeze_decks(
    tx: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    played: Uuid,
) -> Result<(), Error> {
    tx.execute_raw(statement(
        "UPDATE central_identity.ranked_deck_versions v SET anchor=v.elo
         FROM central_identity.ranked_deck_ratings d WHERE d.season_id=$1 AND d.format=$2
         AND d.account_id=$3 AND d.season_games>=40 AND
         (v.account_id,v.format,v.version)=(d.account_id,d.format,d.version)",
        vec![played.into(), format.into(), account.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

pub(super) async fn load(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
) -> Result<Standing, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT * FROM central_identity.ranked_ratings WHERE format=$1 AND account_id=$2
         ORDER BY last_at DESC,season_id DESC LIMIT 1",
            vec![game.format.as_str().into(), game.accounts[seat].into()],
        ))
        .await
        .map_err(unavailable)?;
    let Some(row) = row else {
        return Ok(Standing {
            player: Player {
                score: 1500.0,
                placement: 1500.0,
                allowance: 0.0,
                games: 0,
            },
            career: Career::fresh(game.now),
        });
    };
    let season = get::<Uuid>(&row, "season_id")?;
    if season != game.seasons[seat] {
        freeze_decks(tx, game.accounts[seat], &game.format, season).await?;
    }
    Ok(Standing {
        player: Player {
            score: get(&row, "score")?,
            placement: get(&row, "placement")?,
            allowance: get(&row, "allowance")?,
            games: get(&row, "games")?,
        },
        career: Career::read(&row)?,
    })
}

pub(super) async fn repeats(tx: &DatabaseTransaction, game: &Fixture) -> Result<i32, Error> {
    let row=tx.query_one_raw(statement(
        "SELECT COUNT(*)::integer AS n FROM (SELECT 1 FROM central_identity.ranked_receipts
         WHERE account_id=$1 AND opponent_id=$2 AND settled_at >= transaction_timestamp() - interval '6 hours'
         LIMIT 4) recent", vec![game.accounts[0].into(),game.accounts[1].into()]
    )).await.map_err(unavailable)?.ok_or(Error::Unavailable)?;
    get(&row, "n")
}

/// How many games the two accounts have settled against each other in this week
/// ([`rules::week_start`]), in any format as [`repeats`] does, up to
/// [`rules::REPEATS_COUNTED`].
pub(super) async fn games_between(tx: &DatabaseTransaction, game: &Fixture) -> Result<i32, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT COUNT(*)::integer AS n FROM (SELECT 1 FROM central_identity.ranked_receipts
             WHERE account_id=$1 AND opponent_id=$2 AND settled_at >= to_timestamp($3::bigint)
             LIMIT $4) recent",
            vec![
                game.accounts[0].into(),
                game.accounts[1].into(),
                rules::week_start(game.now.unix_timestamp()).into(),
                rules::REPEATS_COUNTED.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    get(&row, "n")
}

/// The account's latest games of the format, the newest first: twelve at most
/// and none older than fourteen days.
pub(super) async fn recent(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
) -> Result<Vec<Prior>, Error> {
    let rows=tx.query_all_raw(statement(
        "SELECT opponent_id,opponent_established,elo_gap,outcome,
         NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=r.opponent_id) AS person
         FROM central_identity.ranked_receipts r WHERE account_id=$1 AND format=$2 AND settled_at>=transaction_timestamp()-interval '14 days'
         ORDER BY settled_at DESC,match_id DESC LIMIT 12",
         vec![game.accounts[seat].into(),game.format.as_str().into()],
    )).await.map_err(unavailable)?;
    rows.iter()
        .map(|row| {
            Ok(Prior {
                opponent: get(row, "opponent_id")?,
                person: get(row, "person")?,
                established: get(row, "opponent_established")?,
                gap: get(row, "elo_gap")?,
                result: get(row, "outcome")?,
            })
        })
        .collect()
}

/// The upsets behind an account in the role `gap` puts it in, as
/// [`rules::settle`] asks for them.
pub(super) fn evidence(recent: &[Prior], gap: i32, current: Uuid) -> u8 {
    if gap.abs() < rules::EVIDENCE_GAP {
        return 0;
    }
    streak(recent, gap, current)
}

/// How far repeated losses to lower rated opponents have brought an account.
pub(super) fn level(recent: &[Prior]) -> u8 {
    rules::level(results(recent))
}

/// The wins over lower rated opponents in a row an account has with this one,
/// `gap` above its opponent, who is named if a person.
pub(super) fn row(recent: &[Prior], gap: i32, person: Option<Uuid>) -> u8 {
    rules::row(results(recent).chain([(gap, 1, person)]))
}

/// The recent games as the two rules above read them, the oldest first.
fn results(recent: &[Prior]) -> impl Iterator<Item = (i32, i16, Option<Uuid>)> {
    recent.iter().rev().map(|prior| {
        let person = prior.person.then_some(prior.opponent);
        (prior.gap, prior.result, person)
    })
}

/// One settled match of an account.
#[derive(Clone, Copy)]
pub(super) struct Prior {
    pub(super) opponent: Uuid,
    /// Whether the opponent is a person and not an AI player.
    pub(super) person: bool,
    pub(super) established: bool,
    /// Its Elo before the match less the opponent's.
    pub(super) gap: i32,
    /// 1 won, 0 drawn, -1 lost.
    pub(super) result: i16,
}

/// Distinct established opponents of the running streak of upsets in the role
/// `gap` puts the account in, without the current one, at most three.
///
/// A normal win by a favourite (or a normal loss by an underdog) ends that
/// role's streak, also one against the current opponent, who is left out only
/// of the evidence.
fn streak(history: &[Prior], gap: i32, current: Uuid) -> u8 {
    let mut opponents = Vec::with_capacity(3);
    for prior in history {
        if !prior.established
            || prior.gap.abs() < rules::EVIDENCE_GAP
            || prior.gap.signum() != gap.signum()
            || prior.result == 0
        {
            continue;
        }
        if i32::from(prior.result).signum() == gap.signum() {
            break;
        }
        if prior.opponent != current && !opponents.contains(&prior.opponent) {
            opponents.push(prior.opponent);
        }
        if opponents.len() == 3 {
            return 3;
        }
    }
    u8::try_from(opponents.len()).unwrap_or(3)
}

#[test]
fn a_streak_counts_three_opponents_beside_the_current_one() {
    let upset = |opponent| Prior {
        opponent: Uuid::from_u128(opponent),
        person: true,
        established: true,
        gap: -400,
        result: 1,
    };
    let current = Uuid::from_u128(1);
    // The current opponent is among the last three: a fourth still counts.
    let history = [upset(2), upset(1), upset(3), upset(2), upset(4)];
    assert_eq!(streak(&history, -300, current), 3);
    assert_eq!(streak(&history[..4], -300, current), 2);
    // A normal result ends it, also against the current opponent.
    let normal = Prior {
        result: -1,
        ..upset(1)
    };
    assert_eq!(streak(&[upset(2), normal, upset(3)], -300, current), 1);
    // Draws, small gaps and unplaced opponents neither count nor end it.
    let passed_over = [
        Prior {
            result: 0,
            ..upset(5)
        },
        Prior {
            gap: -249,
            ..upset(6)
        },
        Prior {
            established: false,
            ..upset(7)
        },
    ];
    let history: Vec<_> = passed_over.into_iter().chain([upset(2)]).collect();
    assert_eq!(streak(&history, -300, current), 1);
}

pub(super) async fn save(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
    p: &Standing,
) -> Result<(), Error> {
    let mut values = game.key(seat);
    values.extend(p.career.values()?);
    values.extend([
        public_elo(p.player).into(),
        rules::queue_elo(p.player).into(),
        p.player.score.into(),
        p.player.placement.into(),
        p.player.allowance.into(),
        p.career.last.into(),
    ]);
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ranked_ratings
         (season_id,format,account_id,games,wins,losses,draws,first_at,league,division,elo,queue_elo,score,placement,allowance,last_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)
         ON CONFLICT(season_id,format,account_id) DO UPDATE SET games=EXCLUDED.games,
         wins=EXCLUDED.wins,losses=EXCLUDED.losses,draws=EXCLUDED.draws,
         league=EXCLUDED.league,division=EXCLUDED.division,
         elo=EXCLUDED.elo,queue_elo=EXCLUDED.queue_elo,score=EXCLUDED.score,
         placement=EXCLUDED.placement,allowance=EXCLUDED.allowance,last_at=EXCLUDED.last_at",
         values,
    )).await.map_err(unavailable)?;
    Ok(())
}
