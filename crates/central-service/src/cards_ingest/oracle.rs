//! Server-owned snapshot built from the same local Scryfall JSONL as card search.
//! No request can select the file or trigger a network operation.
use super::{RawCard, art_policy, open_bulk_stream, parse_uuid, supported_lang};
use central_api::{
    assistant::{LogCard, LogFinish},
    social::{FINISH_ETCHED, FINISH_FOIL, FINISH_NONFOIL},
};
use central_assistant::{Catalog, Printing};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read},
    path::PathBuf,
    sync::{Arc, OnceLock},
};

type Id = [u8; 16];

struct Edition {
    oracle: Id,
    finishes: u8,
    image: bool,
}

#[derive(Default)]
struct Index {
    prints: HashMap<Id, Edition>,
    english: HashMap<Id, (String, String)>,
}

impl Index {
    fn insert(&mut self, card: RawCard) -> Option<()> {
        if card.digital
            || supported_lang(&card.lang).is_none()
            || matches!(
                card.layout.as_str(),
                "token" | "double_faced_token" | "emblem" | "art_series" | "memorabilia"
            )
            || card.set.trim().is_empty()
            || card.collector_number.trim().is_empty()
            || card.name.trim().is_empty()
        {
            return Some(());
        }
        let Some(oracle) = card.oracle_id.as_deref().and_then(parse_uuid) else {
            return Some(());
        };
        let id = parse_uuid(&card.id)?;
        let (restricted, present) = art_policy(&card);
        let finishes = card.finishes.iter().fold(0, |bits, f| {
            bits | match f.as_str() {
                "nonfoil" => FINISH_NONFOIL,
                "foil" => FINISH_FOIL,
                "etched" => FINISH_ETCHED,
                _ => 0,
            }
        });
        if self.prints.len() >= 2_000_000
            || self
                .prints
                .insert(
                    id,
                    Edition {
                        oracle,
                        finishes,
                        image: !restricted && present,
                    },
                )
                .is_some()
        {
            return None;
        }
        if card.lang == "en" && !self.english.contains_key(&oracle) {
            let text = card.oracle_text.or_else(|| {
                let faces = card
                    .card_faces
                    .iter()
                    .filter_map(|f| f.oracle_text.as_deref())
                    .collect::<Vec<_>>();
                (!faces.is_empty()).then(|| faces.join("\n//\n"))
            });
            if let Some(text) = text
                && text.len() <= 8192
                && card.name.len() <= 512
            {
                self.english.insert(oracle, (card.name, text));
            }
        }
        Some(())
    }

    fn load(mut stream: impl BufRead) -> Option<Self> {
        const LIMIT: usize = 1024 * 1024;
        let mut line = Vec::new();
        let mut index = Self::default();
        loop {
            line.clear();
            let n = stream
                .by_ref()
                .take(LIMIT as u64)
                .read_until(b'\n', &mut line)
                .ok()?;
            if n == 0 {
                break;
            }
            if n >= LIMIT {
                return None;
            }
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            index.insert(serde_json::from_slice(&line).ok()?)?;
        }
        (!index.english.is_empty()).then_some(index)
    }
}

#[derive(Default)]
struct Snapshot(OnceLock<Index>);

impl Catalog for Snapshot {
    fn ready(&self) -> bool {
        self.0.get().is_some()
    }
    fn resolve(&self, link: &LogCard) -> Option<Printing<'_>> {
        let index = self.0.get()?;
        let entry = index.prints.get(&parse_uuid(&link.printing_id)?)?;
        let bit = match link.finish {
            LogFinish::Nonfoil => FINISH_NONFOIL,
            LogFinish::Foil => FINISH_FOIL,
            LogFinish::Etched => FINISH_ETCHED,
        };
        if entry.oracle != parse_uuid(&link.oracle_id)? || bit & entry.finishes == 0 {
            return None;
        }
        let (name, oracle_text) = index.english.get(&entry.oracle)?;
        Some(Printing {
            name,
            oracle_text,
            image: entry.image,
        })
    }
}

pub(crate) fn configured() -> Option<Arc<dyn Catalog>> {
    let path = PathBuf::from(std::env::var_os("CENTRAL_ASSISTANT_CARDS_PATH")?);
    let snapshot = Arc::new(Snapshot::default());
    let writer = Arc::clone(&snapshot);
    std::thread::Builder::new()
        .name("assistant-catalog".into())
        .spawn(move || {
            if path.is_absolute()
                && path.is_file()
                && let Ok(stream) = open_bulk_stream(Some(&path))
                && let Some(index) = Index::load(BufReader::with_capacity(256 * 1024, stream))
            {
                let _ = writer.0.set(index);
                eprintln!("central: assistant card catalog ready");
            } else {
                eprintln!(
                    "central: assistant card catalog unavailable; structured explanations and help with a zone's cards disabled"
                );
            }
        })
        .ok()?;
    Some(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_finish_and_english_faces_and_all_restricted_indicators() {
        let mut link = LogCard {
            oracle_id: "00000000-0000-0000-0000-000000000001".into(),
            printing_id: "00000000-0000-0000-0000-000000000002".into(),
            finish: LogFinish::Foil,
        };
        for (set, stamp, promo, allowed) in [
            ("abc", "", "", true),
            ("ltr", "", "", false),
            ("abc", "triangle", "", false),
            ("abc", "", "UniversesBeyond", false),
        ] {
            let row = serde_json::json!({
                "id":link.printing_id,"oracle_id":link.oracle_id,"name":"A // B",
                "set":set,"collector_number":"3","security_stamp":stamp,
                "promo_types":[promo],"lang":"en","finishes":["foil"],"image_uris":{},
                "card_faces":[{"oracle_text":"First"},{"oracle_text":"Second"}]
            })
            .to_string();
            let catalog = Snapshot(OnceLock::from(Index::load(row.as_bytes()).unwrap()));
            let entry = catalog.resolve(&link).unwrap();
            assert_eq!(entry.image, allowed);
            assert_eq!(entry.oracle_text, "First\n//\nSecond");
            link.finish = LogFinish::Etched;
            assert!(catalog.resolve(&link).is_none());
            link.finish = LogFinish::Foil;
            let mut other = link.clone();
            other.oracle_id.clone_from(&link.printing_id);
            assert!(catalog.resolve(&other).is_none());
            other.printing_id.clone_from(&link.oracle_id);
            assert!(catalog.resolve(&other).is_none());
            assert!(Index::load(format!("{row}\n{row}\n").as_bytes()).is_none());
        }
    }
}
