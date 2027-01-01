//! `--lift-decks-stdin`: the one-time lift of the decks that began at 150
//! (`docs/gateways/ranked.md` §"The lift of the decks that began at 150"), under the
//! migrator login. It takes the migration document; `"apply": true` writes,
//! without it nothing is (a dry run); `"undo": true` takes the lift back
//! instead. Standard output has the counts by format and no name or ID.
use super::opening::open;
use super::production::{Database, parse, read_settings};
use central_api::Deployment;
use central_postgres::{DeckLift, DeckLifts, lift_decks, unlift_decks};
use serde::Deserialize;
use std::{fmt::Write as _, io::Write as _, process::ExitCode};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub(super) struct Lifting {
    database: Database,
    /// Whose database this is; absent means live.
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    #[zeroize(skip)]
    deployment: Deployment,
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
    let (lifts, apply, undo) = match lifted().await {
        Ok(lifted) => lifted,
        Err(failure) => {
            eprintln!("central: {}", failure.text());
            return ExitCode::FAILURE;
        }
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

/// Why there is no report.
#[derive(Clone, Copy)]
enum Failure {
    Configuration,
    /// Before anything could be written, or in a dry run.
    Read,
    /// In a run that writes. The answer to its commit may be what was lost.
    Write,
}

impl Failure {
    const fn text(self) -> &'static str {
        match self {
            Self::Configuration => "the deck lift rejected its configuration; nothing written",
            Self::Read => "the deck lift failed; nothing written",
            Self::Write => "the deck lift failed; a dry run tells whether it was written",
        }
    }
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
        "{format}: {} decks, {} began too low, {} change ({} of them began above 300 for their basic lands)\n",
        lift.decks, lift.meant, lift.lifted, lift.shared_lands
    );
    // Writing to a String cannot fail.
    if lift.incomplete > 0 {
        let _ = writeln!(
            text,
            "  decks with games that no receipt ties to them: {}, games: {}, each counted as lost",
            lift.incomplete, lift.missing_games
        );
    }
    if lift.built_on > 0 {
        let _ = writeln!(
            text,
            "  lifted decks that stay, because a list was built from them since: {}",
            lift.built_on
        );
    }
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

async fn lifted() -> Result<(DeckLifts, bool, bool), Failure> {
    let rejected = |()| Failure::Configuration;
    let bytes = read_settings().map_err(rejected)?;
    let mut settings: Lifting = parse(&bytes).map_err(rejected)?;
    drop(bytes);
    let (apply, undo, deployment) = (settings.apply, settings.undo, settings.deployment);
    let database = settings.database.server().map_err(rejected)?;
    drop(settings);
    let db = open(database, deployment)
        .await
        .map_err(|_| Failure::Read)?;
    let lifts = if undo {
        unlift_decks(&db, apply).await
    } else {
        lift_decks(&db, apply).await
    };
    // The run is over: what it wrote stands whether or not this succeeds.
    let _ = db.close().await;
    let failure = if apply { Failure::Write } else { Failure::Read };
    Ok((lifts.map_err(|_| failure)?, apply, undo))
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
            incomplete: 1,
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
            "standard: 9 decks, 4 began too low, 3 change (1 of them began above 300 for their basic lands)
  decks with games that no receipt ties to them: 1, games: 2, each counted as lost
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
        let back = DeckLift {
            decks: 1,
            built_on: 1,
            ..DeckLift::default()
        };
        assert!(
            table("modern", &back).contains(
                "\n  lifted decks that stay, because a list was built from them since: 1\n"
            )
        );
        lifts.earlier = 3;
        assert_eq!(
            verdict(&lifts, true, false),
            "an earlier run lifted 3 decks; the lift is done once, nothing written"
        );
    }
}
