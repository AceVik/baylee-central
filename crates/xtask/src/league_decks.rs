//! `cargo xtask league-decks <directory>`: the decks of the upper leagues'
//! AIs as plans for `central-service --ai-players-stdin`
//! (docs/operations.md, "AI players"), one a league, since a plan takes
//! 128 KiB. The directory holds `<league>-<format>-<any>.txt`, each a deck
//! list with its name in a line `# name: …`, and beside it, where the deck has
//! one, its reserve as `<league>-<format>-<any>.reserve.txt`.

use crate::fail::{Fail, OrFail as _, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// What a plan may weigh.
const MOST: usize = 128 * 1024;

/// A list without its comments.
fn rows(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The plans, by league, of the decks `files` holds by their names.
fn plans(files: &BTreeMap<String, String>) -> Result<BTreeMap<String, Value>> {
    let mut leagues: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (file, text) in files {
        let Some(stem) = file
            .strip_suffix(".txt")
            .filter(|stem| !stem.ends_with(".reserve"))
        else {
            continue;
        };
        let mut words = stem.splitn(3, '-');
        let (Some(league), Some(format), Some(_)) = (words.next(), words.next(), words.next())
        else {
            return Err(Fail::new(format!(
                "{file}: a deck's file is <league>-<format>-<any>.txt"
            )));
        };
        let name = text
            .lines()
            .find_map(|line| line.strip_prefix("# name:"))
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| Fail::new(format!("{file}: no line `# name: …`")))?;
        let reserve = files
            .get(&format!("{stem}.reserve.txt"))
            .map(|text| rows(text))
            .unwrap_or_default();
        leagues.entry(league.to_owned()).or_default().push(json!({
            "league": league,
            "format": format,
            "name": name,
            "cards": rows(text),
            "reserve": reserve,
        }));
    }
    Ok(leagues
        .into_iter()
        .map(|(league, decks)| (league, json!({ "league_decks": decks })))
        .collect())
}

/// Writes the plans to `target/league-decks/<league>.json`.
///
/// # Errors
/// A file that cannot be read or is no deck, or a plan over the limit.
pub fn run(root: &Path, from: &str) -> Result<()> {
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(from).or_fail("The directory cannot be read")? {
        let entry = entry.or_fail("The directory cannot be read")?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if Path::new(&name).extension().is_some_and(|ext| ext == "txt") {
            let text = std::fs::read_to_string(entry.path()).or_fail("A deck cannot be read")?;
            files.insert(name, text);
        }
    }
    let to = root.join("target/league-decks");
    std::fs::create_dir_all(&to).or_fail("target/league-decks cannot be made")?;
    for (league, plan) in plans(&files)? {
        let decks = plan["league_decks"].as_array().map_or(0, Vec::len);
        let text = serde_json::to_string_pretty(&plan).or_fail("A plan cannot be written")?;
        if text.len() > MOST {
            return Err(Fail::new(format!(
                "{league}: {} bytes, and a plan takes {MOST}",
                text.len()
            )));
        }
        let file = to.join(format!("{league}.json"));
        std::fs::write(&file, text).or_fail("A plan cannot be written")?;
        println!("{league}: {decks} decks, {}", file.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_holds_a_leagues_decks_with_their_reserves() {
        let files = BTreeMap::from(
            [
                (
                    "platinum-standard-a-b.txt",
                    "# export\n# name: Forest Walk\n60 Forest\n",
                ),
                (
                    "platinum-standard-a-b.reserve.txt",
                    "# r\n1 Plains\n\n1 Swamp\n",
                ),
                (
                    "master-commander-c.txt",
                    "# name: Bears\nCMD: 1 Bear\n99 Forest",
                ),
                ("notes.md", "nothing"),
            ]
            .map(|(name, text)| (name.to_owned(), text.to_owned())),
        );
        let plans = plans(&files).unwrap();
        assert_eq!(plans.keys().collect::<Vec<_>>(), ["master", "platinum"]);
        assert_eq!(
            plans["platinum"]["league_decks"],
            json!([{
                "league": "platinum", "format": "standard", "name": "Forest Walk",
                "cards": "60 Forest", "reserve": "1 Plains\n1 Swamp",
            }])
        );
        assert_eq!(plans["master"]["league_decks"][0]["reserve"], "");
        for (name, text) in [("platinum.txt", "# name: A\n1 B"), ("a-b-c.txt", "1 B")] {
            let files = BTreeMap::from([(name.to_owned(), text.to_owned())]);
            assert!(super::plans(&files).is_err(), "{name}");
        }
    }
}
