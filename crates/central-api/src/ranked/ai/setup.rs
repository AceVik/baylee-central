//! How an administrator sets an AI player up at Central, as its runner
//! reads it (`docs/play/ai-setup.md` §11): its decks, the prompt for a language
//! model and what such a model may change in its own decks; and what the
//! runner reports back. A runner built before this never asks and plays the
//! decks on its machine, as before.
use super::league::{MAX_AFTER_DROP, MAX_AFTER_LOSS, Seat};
use super::list::{DeckCard, valid_card_name, valid_cards, valid_deck_name};
use crate::assistant::one_line;
use crate::ranked::{Format, Id};
use serde::{Deserialize, Serialize};

/// Most decks an AI keeps in one format, those out of the draw among them.
pub const MAX_DECKS: usize = 16;
/// Most characters in the prompt for a language model.
pub const MAX_GUIDANCE_CHARS: usize = 4_000;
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
/// The house levels every runner can play (`baylee:docs/house-ai.md` of Baylee);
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
    /// Cards in a deck after a match it lost; one swap is one card.
    pub after_loss: u8,
    /// Cards instead, where by that match the AI fell a division or a league.
    pub after_drop: u8,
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
        self.after_loss <= MAX_AFTER_LOSS
            && self.after_drop <= MAX_AFTER_DROP
            && self.after_loss + self.after_drop > 0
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
    /// Cards the model may exchange in it now: what its last match earned it,
    /// less what it changed since. It ends when the next match with the deck
    /// begins, so nothing adds up.
    #[serde(default, skip_serializing_if = "none")]
    pub exchanges: u8,
}

// What only a league AI has is left out where there is none, so that a runner
// from before reads the setup of any other AI.
#[allow(clippy::trivially_copy_pass_by_ref)] // serde hands a reference
const fn none(count: &u8) -> bool {
    *count == 0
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
    /// What the model may change in its decks; none where it may not.
    #[serde(default)]
    pub changes: Option<DeckChanges>,
    /// What it plays with, for a league AI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Box<Seat>>,
    /// Whether the model is to be asked for [`super::league::NAMES_WANTED`]
    /// names of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_wanted: bool,
}

/// One version of a deck with its cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckList {
    /// The deck and the version.
    pub deck: SetupDeck,
    /// Its rows.
    pub cards: Vec<DeckCard>,
    /// The cards the model may put in; empty leaves it to the rules.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reserve: Vec<DeckCard>,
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

/// How often in a row a model may repair one deck: after that an administrator
/// changes it, or it stays out of the draw.
pub const MAX_REPAIRS: i64 = 2;

/// Most rows of the cards a model may put into a deck.
pub const MAX_RESERVE: usize = 64;

/// Whether a deck's reserve keeps its bounds.
#[must_use]
pub fn valid_reserve(cards: &[DeckCard]) -> bool {
    cards.len() <= MAX_RESERVE && valid_cards(cards)
}

/// The reserve after a change of the deck from `before` to `after`: what came
/// in leaves it, what went out joins it, but for the `banned` cards. None
/// where a card came in that the reserve does not hold, and where nothing would
/// be left of it: a deck without a reserve takes any card, so one that has a
/// reserve keeps it.
#[must_use]
pub fn reserve_after(
    reserve: &[DeckCard],
    before: &[DeckCard],
    after: &[DeckCard],
    banned: &[String],
) -> Option<Vec<DeckCard>> {
    let [out, come] = totals(before, after);
    let mut left = reserve.to_vec();
    for (name, count) in come {
        let held = left
            .iter_mut()
            .find(|c| c.name == name && c.count >= count)?;
        held.count -= count;
    }
    left.retain(|card| card.count > 0);
    for (name, count) in out {
        if banned.iter().any(|b| b.eq_ignore_ascii_case(&name)) {
            continue;
        }
        if let Some(held) = left.iter_mut().find(|c| c.name == name) {
            held.count = held.count.saturating_add(count);
        } else if left.len() < MAX_RESERVE {
            left.push(DeckCard {
                count,
                name,
                section: crate::assistant::Section::Main,
            });
        }
    }
    (!left.is_empty()).then_some(left)
}

/// Whether a change only takes the `banned` cards out, all of them, and puts
/// as many others in: a repair.
#[must_use]
pub fn repairs(before: &[DeckCard], after: &[DeckCard], banned: &[String]) -> bool {
    let is = |name: &str| banned.iter().any(|b| b.eq_ignore_ascii_case(name));
    let [out, come] = totals(before, after);
    let sum = |rows: &[(String, u16)]| rows.iter().map(|(_, n)| u32::from(*n)).sum::<u32>();
    !out.is_empty()
        && out.iter().all(|(name, _)| is(name))
        && !after.iter().any(|card| is(&card.name))
        && sum(&out) == sum(&come)
}

/// What left a deck and what came into it, by name over every section.
fn totals(before: &[DeckCard], after: &[DeckCard]) -> [Vec<(String, u16)>; 2] {
    let mut change = std::collections::BTreeMap::<&str, i32>::new();
    for card in before {
        *change.entry(&card.name).or_default() -= i32::from(card.count);
    }
    for card in after {
        *change.entry(&card.name).or_default() += i32::from(card.count);
    }
    let side = |sign: i32| {
        change
            .iter()
            .filter_map(|(name, n)| {
                u16::try_from(n * sign)
                    .ok()
                    .filter(|n| *n > 0)
                    .map(|n| ((*name).to_owned(), n))
            })
            .collect()
    };
    [side(-1), side(1)]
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
            after_loss: 1,
            after_drop: 3,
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
        assert!(with(|r| r.after_loss = 0));
        assert!(with(|r| r.after_drop = 0));
        assert!(!with(|r| (r.after_loss, r.after_drop) = (0, 0)));
        assert!(!with(|r| r.after_loss = MAX_AFTER_LOSS + 1));
        assert!(!with(|r| r.after_drop = MAX_AFTER_DROP + 1));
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

    fn cards(rows: &[(u16, &str)]) -> Vec<DeckCard> {
        rows.iter()
            .map(|(count, name)| DeckCard {
                count: *count,
                name: (*name).into(),
                section: Section::Main,
            })
            .collect()
    }

    #[test]
    fn an_exchange_goes_through_the_reserve() {
        let (before, reserve) = (
            cards(&[(4, "Shock"), (20, "Mountain")]),
            cards(&[(2, "Lava Spike"), (1, "Opt")]),
        );
        let after = cards(&[(3, "Shock"), (20, "Mountain"), (1, "Lava Spike")]);
        assert_eq!(
            reserve_after(&reserve, &before, &after, &[]),
            Some(cards(&[(1, "Lava Spike"), (1, "Opt"), (1, "Shock")]))
        );
        // Not in the reserve, or not that often.
        let after = cards(&[(3, "Shock"), (20, "Mountain"), (1, "Bolt")]);
        assert_eq!(reserve_after(&reserve, &before, &after, &[]), None);
        let after = cards(&[(2, "Shock"), (20, "Mountain"), (2, "Opt")]);
        assert_eq!(reserve_after(&reserve, &before, &after, &[]), None);
        assert!(valid_reserve(&reserve) && !valid_reserve(&[]));
    }

    #[test]
    fn a_setup_without_a_league_reads_as_before_leagues() {
        let deck = SetupDeck {
            id: [1; 16],
            version: 2,
            format: Format::Standard,
            name: "Azure".into(),
            exchanges: 0,
        };
        let list = DeckList {
            deck: deck.clone(),
            cards: vec![],
            reserve: vec![],
        };
        let setup = Setup {
            revision: 3,
            decks_here: true,
            decks: vec![deck],
            guidance: None,
            changes: None,
            seat: None,
            name_wanted: false,
        };
        let keys = |value: &serde_json::Value| -> Vec<String> {
            let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        };
        let setup = serde_json::to_value(setup).unwrap();
        assert_eq!(
            keys(&setup),
            ["changes", "decks", "decks_here", "guidance", "revision"]
        );
        assert_eq!(
            keys(&setup["decks"][0]),
            ["format", "id", "name", "version"]
        );
        assert_eq!(
            keys(&serde_json::to_value(list).unwrap()),
            ["cards", "deck"]
        );
    }

    #[test]
    fn a_repair_takes_only_the_banned_cards() {
        let before = cards(&[(4, "Shock"), (2, "Opt"), (20, "Mountain")]);
        let banned = ["shock".to_owned()];
        let good = cards(&[(2, "Opt"), (20, "Mountain"), (4, "Lava Spike")]);
        assert!(repairs(&before, &good, &banned));
        // A banned card does not join the reserve, and its last card stays:
        // without one the deck would take any card.
        let reserve = |spikes| cards(&[(spikes, "Lava Spike")]);
        assert_eq!(
            reserve_after(&reserve(5), &before, &good, &banned),
            Some(reserve(1))
        );
        assert_eq!(reserve_after(&reserve(4), &before, &good, &banned), None);
        for bad in [
            // one stays
            cards(&[
                (1, "Shock"),
                (2, "Opt"),
                (20, "Mountain"),
                (3, "Lava Spike"),
            ]),
            // another card goes as well
            cards(&[(1, "Opt"), (20, "Mountain"), (5, "Lava Spike")]),
            // fewer come in
            cards(&[(2, "Opt"), (20, "Mountain"), (3, "Lava Spike")]),
        ] {
            assert!(!repairs(&before, &bad, &banned));
        }
        assert!(!repairs(&before, &before, &banned));
    }
}
