//! How an administrator sets an AI player up at Central, as its runner
//! reads it (`docs/ai-players.md` §11): its decks, the prompt for a language
//! model and what such a model may change in its own decks; and what the
//! runner reports back. A runner built before this never asks and plays the
//! decks on its machine, as before.
use super::list::{DeckCard, valid_card_name, valid_cards, valid_deck_name};
use crate::assistant::one_line;
use crate::ranked::{Format, Id};
use serde::{Deserialize, Serialize};

/// Most decks an AI keeps in one format, those out of the draw among them.
pub const MAX_DECKS: usize = 16;
/// Most characters in the prompt for a language model.
pub const MAX_GUIDANCE_CHARS: usize = 4_000;
/// Most cards a day a language model may be allowed to change.
pub const MAX_CARDS_PER_DAY: u8 = 20;
/// Most sets and most forbidden cards the rules for its changes name.
pub const MAX_NAMED: usize = 64;
/// Most characters in a model's note on a change.
pub const MAX_NOTE_CHARS: usize = 600;
/// Most problems a runner reports for one deck, and characters in each.
pub const MAX_PROBLEMS: usize = 8;
/// Most characters in one reported problem.
pub const MAX_PROBLEM_CHARS: usize = 200;
/// Most minds one runner announces.
pub const MAX_MINDS: usize = 64;
/// Most ready-made decks in one report.
pub const MAX_TEMPLATES_A_REPORT: usize = 8;
/// Most ready-made decks Central keeps in one format.
pub const MAX_TEMPLATES: usize = 256;
/// The house levels every runner can play (`docs/house-ai.md` of Baylee);
/// the level that sees hidden cards is none of them.
pub const HOUSE_MINDS: [&str; 5] = [
    "house:novice",
    "house:casual",
    "house:steady",
    "house:sharp",
    "house:expert",
];

/// What a language model may change in its own decks. No rules is no change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckChanges {
    /// Cards a UTC day, over all of its decks; one swap is one card.
    pub cards_per_day: u8,
    /// The colours a card that comes in may have, of `WUBRG` in that order;
    /// none for any. A colourless card is always inside.
    #[serde(default)]
    pub colours: Option<String>,
    /// The sets a card that comes in must have been printed in, by code;
    /// empty for any.
    #[serde(default)]
    pub sets: Vec<String>,
    /// Cards no deck of its may ever hold, by name.
    #[serde(default)]
    pub forbidden: Vec<String>,
}

impl DeckChanges {
    /// Whether every value is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        let named = |list: &[String]| {
            let mut seen = std::collections::BTreeSet::new();
            list.len() <= MAX_NAMED && list.iter().all(|entry| seen.insert(entry.as_str()))
        };
        (1..=MAX_CARDS_PER_DAY).contains(&self.cards_per_day)
            && self.colours.as_deref().is_none_or(valid_colours)
            && named(&self.sets)
            && self.sets.iter().all(|set| {
                crate::assistant::valid_set(set) && !set.bytes().any(|b| b.is_ascii_uppercase())
            })
            && named(&self.forbidden)
            && self.forbidden.iter().all(|card| valid_card_name(card))
    }

    /// Whether `cards` holds none of the forbidden cards. A card with two
    /// faces is found by either face's name too.
    #[must_use]
    pub fn allows(&self, cards: &[DeckCard]) -> bool {
        !cards.iter().any(|card| {
            self.forbidden.iter().any(|name| {
                card.name.eq_ignore_ascii_case(name)
                    || card
                        .name
                        .split(" // ")
                        .any(|face| face.eq_ignore_ascii_case(name))
            })
        })
    }
}

/// Whether `colours` is one to five of `WUBRG`, each once, in that order.
#[must_use]
pub fn valid_colours(colours: &str) -> bool {
    let mut rest = "WUBRG".chars();
    !colours.is_empty() && colours.chars().all(|c| rest.any(|known| known == c))
}

/// Whether `text` may be the prompt of a language model: 1 to
/// [`MAX_GUIDANCE_CHARS`] characters, with line breaks and no other control
/// character or invisible direction mark.
#[must_use]
pub fn valid_guidance(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= MAX_GUIDANCE_CHARS
        && text
            .chars()
            .all(|c| c == '\n' || crate::gateway::shown_char(c))
}

/// One deck of an AI's setup, without its cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupDeck {
    /// The deck's ID; a change keeps it.
    pub id: Id,
    /// The version in force, from 1.
    pub version: u32,
    /// Its format.
    pub format: Format,
    /// Its name.
    pub name: String,
}

/// An AI account's setup, as [`super::Request::Setup`] is answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Raised by every change of the setup: an equal one is the same setup.
    pub revision: i64,
    /// Whether Central holds this AI's decks. If not, the runner plays those
    /// on its machine; if so, `decks` is all it plays, also when empty.
    pub decks_here: bool,
    /// The decks in the draw.
    pub decks: Vec<SetupDeck>,
    /// The prompt, for a language model alone. It adds to the seat's own
    /// rules and never replaces one.
    #[serde(default)]
    pub guidance: Option<String>,
    /// What the model may change in its decks, and how many cards of today
    /// are left; none where it may not.
    #[serde(default)]
    pub changes: Option<Allowance>,
}

/// The rules for a model's own deck changes and what is left of today.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allowance {
    /// The rules.
    pub rules: DeckChanges,
    /// Cards it may still change today (UTC).
    pub left_today: u8,
}

/// One version of a deck with its cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckList {
    /// The deck and the version.
    pub deck: SetupDeck,
    /// Its rows.
    pub cards: Vec<DeckCard>,
}

/// What the host's own check, run by the runner, says about one version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Verdict {
    /// A host seats it, under this commitment.
    Passed {
        /// The frozen deck's commitment, as in an offer.
        commitment: [u8; 32],
    },
    /// A host would refuse it.
    Refused {
        /// Why, one line each, 1 to [`MAX_PROBLEMS`]: a runner's words,
        /// shown as text and never followed.
        problems: Vec<String>,
    },
}

/// The check of one version of a deck.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckCheck {
    /// The deck.
    pub deck: Id,
    /// The version checked.
    pub version: u32,
    /// The result.
    pub verdict: Verdict,
}

impl DeckCheck {
    /// Whether the report is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        match &self.verdict {
            Verdict::Passed { .. } => true,
            Verdict::Refused { problems } => {
                (1..=MAX_PROBLEMS).contains(&problems.len())
                    && problems
                        .iter()
                        .all(|line| shown_line(line, MAX_PROBLEM_CHARS))
            }
        }
    }
}

/// One line of at most `max` characters, none of them invisible.
fn shown_line(text: &str, max: usize) -> bool {
    one_line(text, max) && text.chars().all(crate::gateway::shown_char)
}

/// The decks an AI offers in one format; Central draws one for each match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckOffer {
    /// Competitive format.
    pub format: Format,
    /// Commitments to the frozen decks, 1 to [`MAX_DECKS`], each once.
    pub decks: Vec<[u8; 32]>,
}

impl DeckOffer {
    /// Whether these are offers Central takes: a format once each, decks
    /// once each and as many as an AI keeps.
    #[must_use]
    pub fn all_valid(offers: &[Self]) -> bool {
        let mut formats = std::collections::BTreeSet::new();
        offers.len() <= super::MAX_OFFERS
            && offers.iter().all(|offer| {
                let decks: std::collections::BTreeSet<_> = offer.decks.iter().collect();
                formats.insert(offer.format)
                    && (1..=MAX_DECKS).contains(&offer.decks.len())
                    && decks.len() == offer.decks.len()
            })
    }
}

/// Where a ready-made deck comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateSource {
    /// A deck the house plays.
    House,
    /// A template people choose from too.
    Template,
}

impl TemplateSource {
    /// Stable storage key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::House => "house",
            Self::Template => "template",
        }
    }

    /// The source a stored key names.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "house" => Some(Self::House),
            "template" => Some(Self::Template),
            _ => None,
        }
    }
}

/// A ready-made deck of the runner's build that passed the host's check, so
/// the administration's choice holds what an AI can really play.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    /// Where it comes from.
    pub source: TemplateSource,
    /// Its stable key in the build, 1 to 64 of `a-z 0-9 - _ .`.
    pub key: String,
    /// The format it passed for.
    pub format: Format,
    /// Its name.
    pub name: String,
    /// Its rows.
    pub cards: Vec<DeckCard>,
}

impl Template {
    /// Whether the report is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        (1..=64).contains(&self.key.len())
            && self.key.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.')
            })
            && valid_deck_name(&self.name)
            && valid_cards(&self.cards)
    }
}

/// Why a runner makes no offers for an AI that is switched on: a closed
/// list, so nothing of the machine reaches the page. A word a later runner
/// adds reads as [`Self::Other`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// The runner flies another mind than the account's.
    WrongMind,
    /// The mind cannot take a game now: its model is limited, down or has
    /// no key on the machine.
    MindNotReady,
    /// The host's legality facts could not be read.
    NoFacts,
    /// It holds no deck that passed.
    NoDeck,
    /// It is being stopped.
    Stopping,
    /// Something this build has no word for.
    #[serde(other)]
    Other,
}

impl Problem {
    /// Stable storage key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WrongMind => "wrong_mind",
            Self::MindNotReady => "mind_not_ready",
            Self::NoFacts => "no_facts",
            Self::NoDeck => "no_deck",
            Self::Stopping => "stopping",
            Self::Other => "other",
        }
    }

    /// The problem a stored key names.
    #[must_use]
    pub fn from_key(key: &str) -> Self {
        match key {
            "wrong_mind" => Self::WrongMind,
            "mind_not_ready" => Self::MindNotReady,
            "no_facts" => Self::NoFacts,
            "no_deck" => Self::NoDeck,
            "stopping" => Self::Stopping,
            _ => Self::Other,
        }
    }
}

/// Whether `minds` is a list of profiles a runner may announce: each one
/// that may play Ranked, once, at most [`MAX_MINDS`].
#[must_use]
pub fn valid_minds(minds: &[String]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    minds.len() <= MAX_MINDS
        && minds.iter().all(|mind| {
            super::ranked_profile(mind)
                && super::AiKind::of_profile(mind).is_some()
                && seen.insert(mind.as_str())
        })
}

/// Whether a model's note on its change may be kept: one line, no link.
#[must_use]
pub fn valid_note(note: &str) -> bool {
    shown_line(note, MAX_NOTE_CHARS) && !crate::assistant::link_shaped(note)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::Section;

    fn rules() -> DeckChanges {
        DeckChanges {
            cards_per_day: 4,
            colours: Some("UR".into()),
            sets: vec!["m11".into()],
            forbidden: vec!["Fire".into(), "Sol Ring".into()],
        }
    }

    #[test]
    fn the_rules_for_changes_keep_their_bounds() {
        assert!(rules().valid());
        let with = |change: fn(&mut DeckChanges)| {
            let mut rules = rules();
            change(&mut rules);
            rules.valid()
        };
        assert!(with(|r| r.colours = None));
        assert!(!with(|r| r.cards_per_day = 0));
        assert!(!with(|r| r.cards_per_day = MAX_CARDS_PER_DAY + 1));
        assert!(!with(|r| r.colours = Some(String::new())));
        assert!(!with(|r| r.colours = Some("RU".into())));
        assert!(!with(|r| r.colours = Some("UU".into())));
        assert!(!with(|r| r.sets = vec!["M11".into()]));
        assert!(!with(|r| r.sets = vec!["m11".into(), "m11".into()]));
        assert!(!with(|r| r.forbidden = vec![" Sol Ring".into()]));
        assert!(!with(|r| r.forbidden = vec!["Sol\u{200B} Ring".into()]));
        assert!(!with(|r| r.forbidden = vec!["x".into(); MAX_NAMED + 1]));
    }

    #[test]
    fn a_forbidden_card_is_found_by_either_face_and_without_case() {
        let deck = |name: &str| {
            [DeckCard {
                count: 1,
                name: name.into(),
                section: Section::Side,
            }]
        };
        assert!(rules().allows(&deck("Fireball")));
        for held in ["sol ring", "Fire // Ice", "Fire"] {
            assert!(!rules().allows(&deck(held)), "{held}");
        }
    }

    #[test]
    fn a_prompt_has_lines_and_no_hidden_marks() {
        assert!(valid_guidance("Spiele fair.\nKeine Kombos."));
        assert!(valid_guidance(&"ü".repeat(MAX_GUIDANCE_CHARS)));
        for wrong in [
            String::new(),
            " \n ".into(),
            "a\u{7}b".into(),
            "a\u{202E}b".into(),
            "x".repeat(MAX_GUIDANCE_CHARS + 1),
        ] {
            assert!(!valid_guidance(&wrong), "{wrong:?}");
        }
    }

    #[test]
    fn what_a_runner_reports_is_bounded() {
        let check = |problems: Vec<String>| DeckCheck {
            deck: [1; 16],
            version: 1,
            verdict: Verdict::Refused { problems },
        };
        assert!(check(vec!["«Counterspell» is banned in standard".into()]).valid());
        for wrong in [
            vec![],
            vec!["a\nb".into()],
            vec!["x".repeat(MAX_PROBLEM_CHARS + 1)],
            vec!["x".into(); MAX_PROBLEMS + 1],
        ] {
            assert!(!check(wrong).valid());
        }
        assert!(valid_minds(&[
            "house:expert".into(),
            "model:haiku-high".into(),
            "net:sample".into()
        ]));
        for wrong in ["house:seer", "tower:x", "House:expert"] {
            assert!(!valid_minds(&[wrong.into()]), "{wrong}");
        }
        assert!(!valid_minds(&["net:a".into(), "net:a".into()]));
        assert!(valid_note("Mehr Länder nach drei Niederlagen."));
        assert!(!valid_note("see https://example.org") && !valid_note("a\nb"));
        let problem: Problem = serde_json::from_str("\"on_fire\"").unwrap();
        assert_eq!(problem, Problem::Other);
        for problem in [
            Problem::WrongMind,
            Problem::MindNotReady,
            Problem::NoFacts,
            Problem::NoDeck,
            Problem::Stopping,
            Problem::Other,
        ] {
            assert_eq!(Problem::from_key(problem.as_str()), problem);
        }
    }

    #[test]
    fn an_offer_names_a_format_and_a_deck_once() {
        let offer = |format, decks: Vec<[u8; 32]>| DeckOffer { format, decks };
        assert!(DeckOffer::all_valid(&[]));
        assert!(DeckOffer::all_valid(&[
            offer(Format::Standard, vec![[1; 32], [2; 32]]),
            offer(Format::Commander, vec![[1; 32]]),
        ]));
        for wrong in [
            vec![offer(Format::Standard, vec![])],
            vec![offer(Format::Standard, vec![[1; 32], [1; 32]])],
            vec![
                offer(Format::Standard, vec![[1; 32]]),
                offer(Format::Standard, vec![[2; 32]]),
            ],
            vec![offer(Format::Standard, (0..=16).map(|n| [n; 32]).collect())],
        ] {
            assert!(!DeckOffer::all_valid(&wrong));
        }
    }
}
