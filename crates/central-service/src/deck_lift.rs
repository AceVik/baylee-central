//! `--lift-decks-stdin`: the one-time lift of the decks that began at 150
//! (`docs/ranked.md` §"The lift of the decks that began at 150"), under the
//! migrator login. It takes the migration document; `"apply": true` writes,
//! without it nothing is (a dry run); `"undo": true` takes the lift back
//! instead. Standard output has the counts by format and no name or ID.
use super::production::{Database, parse, read_settings};
use central_postgres::{DeckLift, DeckLifts, connect_server, lift_decks, unlift_decks};
use serde::Deserialize;
use std::{fmt::Write as _, io::Write as _, process::ExitCode};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Lifting {
    database: Database,
    #[serde(default)]
    #[zeroize(skip)]
    apply: bool,
    #[serde(default)]
    #[zeroize(skip)]
    undo: bool,
}

const LEAGUES: [&str; 12] = [
    "Unranked",
    "Paper",
    "Wood",
    "Iron",
    "Bronze",
    "Silver",
    "Gold",
    "Platinum",
    "Diamond",
    "Master",
    "Grandmaster",
    "Champion",
];

pub(super) async fn run() -> ExitCode {
    let Ok((lifts, apply, undo)) = lifted().await else {
        eprintln!("central: the deck lift rejected configuration or failed; nothing written");
        return ExitCode::FAILURE;
    };
    let mut text = String::new();
    for (format, lift) in &lifts.formats {
        text.push_str(&table(format, lift));
    }
    let mut stdout = std::io::stdout().lock();
    if stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        eprintln!("central: the deck lift's output failed");
        return ExitCode::FAILURE;
    }
    eprintln!("central: {}", verdict(&lifts, apply, undo));
    ExitCode::SUCCESS
}

fn verdict(lifts: &DeckLifts, apply: bool, undo: bool) -> String {
    let decks: u32 = lifts.formats.values().map(|lift| lift.lifted).sum();
    if !undo && lifts.earlier > 0 {
        return format!(
            "an earlier run lifted {} decks; the lift is done once, nothing written",
            lifts.earlier
        );
    }
    format!(
        "{decks} decks {}; {}",
        if undo { "go back" } else { "rise" },
        if apply {
            "written"
        } else {
            "dry run, nothing written"
        }
    )
}

fn table(format: &str, lift: &DeckLift) -> String {
    let mut text = format!(
        "{format}: {} decks, {} began too low, {} change ({} of them began above 300 for their basic lands), {} of their games left out\n",
        lift.decks, lift.meant, lift.lifted, lift.shared_lands, lift.missing_games
    );
    // Writing to a String cannot fail.
    let _ = writeln!(
        text,
        "  change of a deck: median {:+}, largest {:+}",
        lift.median, lift.largest
    );
    text.push_str("  decks by league, before and after:\n");
    for ((league, before), after) in LEAGUES.iter().zip(lift.before).zip(lift.after) {
        if before > 0 || after > 0 {
            let _ = writeln!(text, "    {league:<12}{before:>6}{after:>6}");
        }
    }
    text.push_str("  the season's first 20, place before and after:");
    for (before, after) in lift.top.iter().enumerate() {
        let _ = write!(text, " {}>{after}", before + 1);
    }
    text.push_str("\n  changed decks above 2000 Elo, before and after:");
    for [before, after] in &lift.high {
        let _ = write!(text, " {before}>{after}");
    }
    text.push('\n');
    text
}

async fn lifted() -> Result<(DeckLifts, bool, bool), ()> {
    let bytes = read_settings()?;
    let mut settings: Lifting = parse(&bytes)?;
    drop(bytes);
    let (apply, undo) = (settings.apply, settings.undo);
    let database = settings.database.server()?;
    drop(settings);
    let db = connect_server(database).await.map_err(|_| ())?;
    let lifts = if undo {
        unlift_decks(&db, apply).await
    } else {
        lift_decks(&db, apply).await
    };
    let closed = db.close().await.map_err(|_| ());
    let lifts = lifts.map_err(|_| ())?;
    closed?;
    Ok((lifts, apply, undo))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn the_report_counts_and_names_nobody() {
        let mut lift = DeckLift {
            decks: 9,
            meant: 4,
            lifted: 3,
            shared_lands: 1,
            missing_games: 2,
            median: 1510,
            largest: 1702,
            top: vec![2, 3, 1],
            high: vec![[340, 2042]],
            ..DeckLift::default()
        };
        (lift.before[1], lift.after[6], lift.after[8]) = (3, 2, 1);
        assert_eq!(
            table("standard", &lift),
            "standard: 9 decks, 4 began too low, 3 change (1 of them began above 300 for their basic lands), 2 of their games left out
  change of a deck: median +1510, largest +1702
  decks by league, before and after:
    Paper            3     0
    Gold             0     2
    Diamond          0     1
  the season's first 20, place before and after: 1>2 2>3 3>1
  changed decks above 2000 Elo, before and after: 340>2042
"
        );
        let mut lifts = DeckLifts {
            formats: BTreeMap::from([("standard".to_owned(), lift)]),
            earlier: 0,
        };
        assert_eq!(
            verdict(&lifts, false, false),
            "3 decks rise; dry run, nothing written"
        );
        assert_eq!(verdict(&lifts, true, true), "3 decks go back; written");
        lifts.earlier = 3;
        assert_eq!(
            verdict(&lifts, true, false),
            "an earlier run lifted 3 decks; the lift is done once, nothing written"
        );
    }
}
