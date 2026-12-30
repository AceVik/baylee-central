//! A fault of the program that an AI noticed in its match, as its runner
//! hands it on (`docs/play/ai-setup.md` §14). It becomes an ordinary report.
//! What the model wrote is data: nothing reads it as an instruction, and it
//! says "the opponent" where the opponent's name would stand.
use super::list::valid_card_name;
use crate::ranked::{Format, Id};
use crate::reports::shown;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Most cards one report names.
pub const MAX_CARDS: usize = 4;
/// Most characters of each of a report's texts.
pub const MAX_TEXT: usize = 1_500;
/// Most characters of the question's key, the model and the version.
const MAX_WORD: usize = 64;
/// Reports an AI may make about one match.
pub const PER_MATCH: u32 = 25;
/// Reports an AI may make in a UTC day.
pub const PER_DAY: u32 = 50;
/// Reports all AIs together may make in a UTC day.
pub const PER_DAY_ALL: u32 = 300;
/// How many reports of one fault are kept whole; of later ones only that
/// they were made.
pub const KEPT_WHOLE: u32 = 5;
/// The label every report of an AI carries.
pub const LABEL: &str = "ai";
/// The label of a report that turned out to be a misread rule.
pub const MISREAD: &str = "misread";

/// Where in the program a fault showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A card or a rule did something else than it says.
    Rules,
    /// Something that should be allowed was not offered.
    NotOffered,
    /// Something was offered that is not allowed.
    WronglyOffered,
    /// A question or a text was wrong or could not be understood.
    Wording,
    /// Anything else.
    #[serde(other)]
    Other,
}

impl Kind {
    /// Its key in words and labels.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rules => "rules",
            Self::NotOffered => "not-offered",
            Self::WronglyOffered => "wrongly-offered",
            Self::Wording => "wording",
            Self::Other => "other",
        }
    }
}

/// One fault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fault {
    /// The AI's match, under way or finished in the last day.
    pub match_id: Id,
    /// The turn, as the table counts it.
    pub turn: u32,
    /// Where it showed.
    pub kind: Kind,
    /// What the seat was asked, by the question's own key.
    pub question: String,
    /// The cards it is about, by their English names.
    #[serde(default)]
    pub cards: Vec<String>,
    /// What should have happened.
    pub expected: String,
    /// The sentence or the number of the rule that says so.
    pub rule: String,
    /// What did happen.
    pub happened: String,
    /// Whether one of the cards is marked as untested.
    #[serde(default)]
    pub untested: bool,
    /// The model that noticed it, by its exact ID.
    pub model: String,
    /// The version of the program the seat runs.
    pub version: String,
}

impl Fault {
    /// Whether every value keeps its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        let text = |text: &str| !text.trim().is_empty() && shown(text, MAX_TEXT, true);
        let word = |word: &str| {
            (1..=MAX_WORD).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_graphic())
        };
        self.turn <= 10_000
            && self.cards.len() <= MAX_CARDS
            && self.cards.iter().all(|card| valid_card_name(card))
            && word(&self.question)
            && word(&self.model)
            && word(&self.version)
            && text(&self.expected)
            && text(&self.rule)
            && text(&self.happened)
    }

    /// What makes two reports one fault: the cards and the question they are
    /// about; without a card, the rule and where it showed.
    #[must_use]
    pub fn signature(&self) -> String {
        let mut cards: Vec<String> = self
            .cards
            .iter()
            .map(|card| card.to_ascii_lowercase())
            .collect();
        cards.sort_unstable();
        cards.dedup();
        let about = if cards.is_empty() {
            let rule: String = self
                .rule
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|c| c.to_ascii_lowercase())
                .take(60)
                .collect();
            format!("{rule}\0{}", self.kind.as_str())
        } else {
            format!("{}\0{}", cards.join("\n"), self.question)
        };
        let digest = Sha256::digest(format!("ai\0{about}").as_bytes());
        crate::reports::hex(&digest[..16])
    }

    /// The fault with both handles of the match said as what they are wherever
    /// they stand, so that no name is kept.
    #[must_use]
    pub fn nameless(&self, own: &str, opponent: &str) -> Self {
        let plain = |text: &str| without(&without(text, opponent, "[opponent]"), own, "[this AI]");
        let word = |text: &str| plain(text).chars().take(MAX_WORD).collect::<String>();
        Self {
            question: word(&self.question),
            cards: self.cards.iter().map(|card| plain(card)).collect(),
            expected: plain(&self.expected),
            rule: plain(&self.rule),
            happened: plain(&self.happened),
            model: word(&self.model),
            version: word(&self.version),
            ..self.clone()
        }
    }

    /// The report's text; of a [`Self::nameless`] fault, where it is kept.
    #[must_use]
    pub fn text(&self, format: Format) -> String {
        let cards = if self.cards.is_empty() {
            "-".to_owned()
        } else {
            self.cards.join(", ")
        };
        format!(
            "Turn {}, {}. Question: {}. Kind: {}.\nCards: {cards}{}\n\nExpected:\n{}\n\nRule:\n{}\n\nHappened:\n{}\n\nModel: {}, version {}",
            self.turn,
            format.as_str(),
            self.question,
            self.kind.as_str(),
            if self.untested { " (untested)" } else { "" },
            self.expected,
            self.rule,
            self.happened,
            self.model,
            self.version,
        )
    }
}

/// `text` with every `name` in it, read without case, said as `said`.
fn without(text: &str, name: &str, said: &str) -> String {
    if name.is_empty() {
        return text.to_owned();
    }
    let (low, name) = (text.to_ascii_lowercase(), name.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(at) = low[from..].find(&name) {
        out.push_str(&text[from..from + at]);
        out.push_str(said);
        from += at + name.len();
    }
    out.push_str(&text[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fault() -> Fault {
        Fault {
            match_id: [1; 16],
            turn: 7,
            kind: Kind::Rules,
            question: "choose_target".into(),
            cards: vec!["Sol Ring".into(), "Clone".into()],
            expected: "NachtFalke loses 2 life.".into(),
            rule: "CR 119.3".into(),
            happened: "nachtfalke lost none, Morgentau did.".into(),
            untested: true,
            model: "gpt-6.1-terra".into(),
            version: "0.5.0".into(),
        }
    }

    #[test]
    fn a_fault_keeps_its_bounds() {
        assert!(fault().valid());
        let with = |change: fn(&mut Fault)| {
            let mut fault = fault();
            change(&mut fault);
            fault.valid()
        };
        assert!(with(|f| f.cards = vec![]));
        assert!(!with(|f| f.cards = vec!["Sol Ring".into(); MAX_CARDS + 1]));
        assert!(!with(|f| f.rule = "  ".into()));
        assert!(!with(|f| f.expected = "x".repeat(MAX_TEXT + 1)));
        assert!(!with(|f| f.happened = "a\u{202E}b".into()));
        assert!(!with(|f| f.question = "two words".into()));
        assert!(!with(|f| f.version = String::new()));
    }

    #[test]
    fn the_same_cards_and_question_are_one_fault() {
        let with = |change: fn(&mut Fault)| {
            let mut fault = fault();
            change(&mut fault);
            fault.signature()
        };
        let one = fault().signature();
        assert_eq!(one.len(), 32);
        assert_eq!(
            one,
            with(|f| f.cards = vec!["clone".into(), "Sol Ring".into()])
        );
        assert_eq!(one, with(|f| f.expected = "Something else.".into()));
        assert_ne!(one, with(|f| f.question = "attack".into()));
        assert_ne!(one, with(|f| f.cards = vec!["Clone".into()]));
        // Without a card the rule and the kind decide.
        let bare = with(|f| f.cards = vec![]);
        assert_ne!(one, bare);
        assert_ne!(
            bare,
            with(|f| {
                f.cards = vec![];
                f.kind = Kind::Wording;
            })
        );
    }

    #[test]
    fn no_name_of_a_player_is_kept() {
        let text = fault()
            .nameless("Morgentau", "NachtFalke")
            .text(Format::Standard);
        assert!(!text.to_ascii_lowercase().contains("nachtfalke"), "{text}");
        assert!(!text.contains("Morgentau"), "{text}");
        assert!(
            text.contains("[opponent] lost none, [this AI] did."),
            "{text}"
        );
        assert!(text.contains("Sol Ring, Clone (untested)"), "{text}");
        assert!(shown(&text, crate::reports::MAX_TEXT, true));
        // Nor where a card or a word belongs.
        let kept = Fault {
            cards: vec!["NachtFalke".into()],
            question: "ask_nachtfalke".into(),
            model: "NachtFalke".into(),
            version: "nachtfalke".into(),
            ..fault()
        }
        .nameless("Morgentau", "NachtFalke");
        assert_eq!((&*kept.model, &*kept.version), ("[opponent]", "[opponent]"));
        let text = kept.text(Format::Standard);
        assert!(!text.to_ascii_lowercase().contains("nachtfalke"), "{text}");
    }
}
