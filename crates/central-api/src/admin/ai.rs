//! How an administrator sets AI players up (`docs/play/ai-setup.md` §11 and
//! §12): their decks, a rating set by hand, the prompt for a language model
//! and what such a model may change in its own decks. One family under
//! [`super::AdminRequest::Ai`]; the AI itself, its switch and its limits stay
//! with the requests beside it.
use super::AiPlayerSettings;
use crate::ranked::ai::league::NameIdea;
use crate::ranked::ai::list::{DeckCard, valid_cards, valid_deck_name};
use crate::ranked::ai::setup::{
    DeckChanges, MAX_DECKS, Problem, Template, TemplateSource, valid_guidance, valid_reserve,
};
use crate::ranked::{Format, Id, Rank};
use serde::{Deserialize, Serialize};

pub mod draft;
pub mod league;

/// The lowest rating an administrator sets by hand.
pub const MIN_HAND_ELO: i32 = 500;
/// The highest one: the last point below Master, which is only played for.
pub const MAX_HAND_ELO: i32 = 2_239;
/// The highest a league AI can be set to: Champion, and some above.
pub const MAX_LEAGUE_ELO: i32 = 2_700;
/// An AI's first games since its rating, model or effort was set: until they
/// are played, nobody wins or loses more than ten points against it.
pub const FIRST_GAMES: u32 = 30;
/// Versions, rating changes and prompts shown at once, newest first.
pub const HISTORY: usize = 50;

/// An administrator's request about how an AI plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum AiAdmin {
    /// Every AI's decks, ratings, rules and what its runner reports.
    /// Answered with [`AiAdminAnswer::Setups`].
    Setups,
    /// One AI's prompts and the ratings set by hand. Answered with
    /// [`AiAdminAnswer::History`].
    History {
        /// The AI's account.
        account: Id,
    },
    /// The minds the runners announced and the ready-made decks they checked.
    /// Answered with [`AiAdminAnswer::Choices`].
    Choices,
    /// One ready-made deck with its cards, or [`AiAdminAnswer::Gone`].
    Template {
        /// Its format.
        format: Format,
        /// Where it comes from.
        source: TemplateSource,
        /// Its key.
        key: String,
    },
    /// Where a rating would stand on today's ladder. Answered with
    /// [`AiAdminAnswer::Standing`].
    Standing {
        /// The format.
        format: Format,
        /// The rating, within the bounds of one set by hand.
        elo: i32,
    },
    /// Every version of a deck with its cards, newest first. Answered with
    /// [`AiAdminAnswer::Deck`], or [`AiAdminAnswer::Gone`].
    Deck {
        /// The deck.
        deck: Id,
    },
    /// Create an AI with everything it needs, switched off, in one step.
    /// Answered with [`AiAdminAnswer::Created`].
    Create {
        /// The AI.
        plan: Box<NewAi>,
    },
    /// Set an AI's rating by hand: only for an AI player that is switched off
    /// and in no match, never for a person. `Conflict` while it plays or is
    /// switched on. Its games, results and deck ratings stay.
    SetRating {
        /// The AI's account.
        account: Id,
        /// The format.
        format: Format,
        /// The rating, [`MIN_HAND_ELO`] to [`MAX_HAND_ELO`].
        elo: i32,
    },
    /// Give an AI another deck; `Conflict` at [`MAX_DECKS`] in its format.
    AddDeck {
        /// The AI's account.
        account: Id,
        /// The deck.
        deck: NewDeck,
    },
    /// Replace a deck's name and cards, as a new version when the cards
    /// differ. `Conflict` when `base` is no longer the version in force.
    ChangeDeck {
        /// The deck.
        deck: Id,
        /// The version the change began from.
        base: u32,
        /// Its name.
        name: String,
        /// All of its cards.
        cards: Vec<DeckCard>,
    },
    /// Bring an older version back, as a new one. `Conflict` as above.
    RestoreDeck {
        /// The deck.
        deck: Id,
        /// The version in force.
        base: u32,
        /// The version to bring back.
        version: u32,
    },
    /// Put a deck into the draw or let it rest.
    SetDeckInDraw {
        /// The deck.
        deck: Id,
        /// Whether matches may draw it.
        in_draw: bool,
    },
    /// Take a deck away for good. Its history stays readable for a match
    /// under way.
    RemoveDeck {
        /// The deck.
        deck: Id,
    },
    /// The prompt for a language model, as a new version. `Conflict` when
    /// `base` is no longer the newest.
    SetGuidance {
        /// The AI's account.
        account: Id,
        /// The newest version the change began from, 0 for none.
        base: u32,
        /// The prompt, or none.
        text: Option<String>,
    },
    /// What a language model may change in its decks, or nothing.
    SetDeckChanges {
        /// The AI's account.
        account: Id,
        /// The rules, or none.
        rules: Option<DeckChanges>,
    },
    /// Say what a model may put into a deck; empty leaves it to the rules.
    SetReserve {
        /// The deck.
        deck: Id,
        /// The cards.
        cards: Vec<DeckCard>,
    },
    /// Ask a language model for names of its own.
    AskNames {
        /// The AI's account.
        account: Id,
    },
    /// Give an AI a name: one its model proposed, or another.
    SetName {
        /// The AI's account.
        account: Id,
        /// The name.
        name: String,
    },
    /// Everything about league AIs.
    League(league::LeagueAdmin),
}

impl AiAdmin {
    /// Whether the request changes anything. Each change needs a sign-in less
    /// than 30 minutes old and is audited.
    #[must_use]
    pub const fn changes(&self) -> bool {
        match self {
            Self::Setups
            | Self::History { .. }
            | Self::Choices
            | Self::Template { .. }
            | Self::Standing { .. }
            | Self::Deck { .. } => false,
            Self::Create { .. }
            | Self::SetRating { .. }
            | Self::AddDeck { .. }
            | Self::ChangeDeck { .. }
            | Self::RestoreDeck { .. }
            | Self::SetDeckInDraw { .. }
            | Self::RemoveDeck { .. }
            | Self::SetGuidance { .. }
            | Self::SetDeckChanges { .. }
            | Self::SetReserve { .. }
            | Self::AskNames { .. }
            | Self::SetName { .. } => true,
            Self::League(request) => request.changes(),
        }
    }

    /// Whether every value is in its bounds; the store refuses others.
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Setups
            | Self::History { .. }
            | Self::Choices
            | Self::Template { .. }
            | Self::Deck { .. }
            | Self::SetDeckInDraw { .. }
            | Self::RemoveDeck { .. }
            | Self::AskNames { .. } => true,
            Self::Standing { elo, .. } | Self::SetRating { elo, .. } => valid_hand_elo(*elo),
            Self::Create { plan } => plan.valid(),
            Self::AddDeck { deck, .. } => deck.valid(),
            Self::ChangeDeck { name, cards, .. } => valid_deck_name(name) && valid_cards(cards),
            Self::RestoreDeck { version, base, .. } => *version > 0 && version < base,
            Self::SetGuidance { text, .. } => text.as_deref().is_none_or(valid_guidance),
            Self::SetDeckChanges { rules, .. } => rules.as_ref().is_none_or(DeckChanges::valid),
            Self::SetReserve { cards, .. } => cards.is_empty() || valid_reserve(cards),
            Self::SetName { name, .. } => crate::profile::ai_name(name),
            Self::League(request) => request.valid(),
        }
    }
}

/// Whether an administrator may set this rating: above [`MAX_HAND_ELO`] only
/// a league AI's, which the store knows.
#[must_use]
pub const fn valid_hand_elo(elo: i32) -> bool {
    elo >= MIN_HAND_ELO && elo <= league::MAX_LEAGUE_ELO
}

/// Whether an AI without a place in a league may start at this rating.
#[must_use]
pub const fn valid_start_elo(elo: i32) -> bool {
    elo >= MIN_HAND_ELO && elo <= MAX_HAND_ELO
}

/// A deck to give an AI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewDeck {
    /// Its format.
    pub format: Format,
    /// Its name; none takes the source's.
    #[serde(default)]
    pub name: Option<String>,
    /// Where its cards come from.
    pub source: DeckSource,
}

impl NewDeck {
    /// Whether the deck is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.name.as_deref().is_none_or(valid_deck_name)
            && match &self.source {
                DeckSource::List { cards } => self.name.is_some() && valid_cards(cards),
                DeckSource::Template { .. } | DeckSource::Copy { .. } => true,
            }
    }
}

/// Where a new deck's cards come from. A copy is its own deck afterwards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum DeckSource {
    /// An own list; the deck then needs a name.
    List {
        /// Its cards.
        cards: Vec<DeckCard>,
    },
    /// A ready-made deck.
    Template {
        /// Where it comes from.
        source: TemplateSource,
        /// Its key.
        key: String,
    },
    /// The version in force of another AI's deck.
    Copy {
        /// The deck.
        deck: Id,
    },
}

/// A new AI with everything it needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAi {
    /// Its settings; kind and profile are fixed from here on.
    pub settings: AiPlayerSettings,
    /// Its tag, or none to draw one.
    #[serde(default)]
    pub tag: Option<u32>,
    /// The ratings it starts with; a format not named starts as a person does.
    #[serde(default)]
    pub ratings: Vec<StartRating>,
    /// Its decks.
    #[serde(default)]
    pub decks: Vec<NewDeck>,
    /// The prompt, for a language model alone.
    #[serde(default)]
    pub guidance: Option<String>,
    /// What it may change in its decks, for a language model alone.
    #[serde(default)]
    pub changes: Option<DeckChanges>,
}

impl NewAi {
    /// Whether every part is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        let mut formats = std::collections::BTreeSet::new();
        let model = self.settings.kind == crate::ranked::ai::AiKind::Model;
        self.settings.valid()
            && self.tag.is_none_or(crate::profile::valid_tag)
            && self
                .ratings
                .iter()
                .all(|start| formats.insert(start.format) && valid_start_elo(start.elo))
            && self.decks.iter().all(NewDeck::valid)
            && Format::ALL.iter().all(|format| {
                self.decks.iter().filter(|d| d.format == *format).count() <= MAX_DECKS
            })
            && self.guidance.as_deref().is_none_or(valid_guidance)
            && self.changes.as_ref().is_none_or(DeckChanges::valid)
            && (model || (self.guidance.is_none() && self.changes.is_none()))
    }
}

/// The rating an AI starts with in one format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartRating {
    /// The format.
    pub format: Format,
    /// The rating.
    pub elo: i32,
}

/// What an [`AiAdmin`] request is answered with; a change without an answer
/// of its own is `Done`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AiAdminAnswer {
    /// Every AI's setup, in the order of [`super::AdminAnswer::AiPlayers`].
    Setups {
        /// The setups.
        setups: Vec<AiSetup>,
    },
    /// One AI's history.
    History {
        /// The prompts, newest first; the first is in force.
        guidance: Vec<GuidanceVersion>,
        /// The ratings set by hand, newest first.
        ratings: Vec<RatingChange>,
    },
    /// What a new AI or deck can be made from.
    Choices {
        /// The minds, by profile.
        minds: Vec<Mind>,
        /// The ready-made decks, without their cards.
        templates: Vec<TemplateLine>,
    },
    /// One ready-made deck.
    Template {
        /// The deck.
        template: Template,
    },
    /// Where a rating stands.
    Standing {
        /// Its rank, once placed.
        rank: Rank,
        /// The place among the placed players of the format, from 1.
        place: u32,
        /// How many of them there are.
        players: u32,
    },
    /// A deck's versions.
    Deck {
        /// Newest first, at most [`HISTORY`]; the first is in force.
        versions: Vec<DeckVersion>,
        /// The cards its model may put in.
        reserve: Vec<DeckCard>,
    },
    /// The new AI.
    Created {
        /// Its account.
        account: Id,
        /// Its tag.
        tag: u32,
    },
    /// The leagues, models and providers.
    League {
        /// All of it.
        board: Box<league::Board>,
    },
    /// What [`league::LeagueAdmin::Fill`] did.
    Filled {
        /// AIs created.
        created: u32,
        /// Decks dealt.
        decks: u32,
    },
    /// What was asked for is not there any more.
    Gone,
}

/// One AI's setup and what its runner reports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiSetup {
    /// Its account.
    pub account: Id,
    /// Its decks, by format and then oldest first. None: the runner plays the
    /// decks on its machine.
    pub decks: Vec<DeckLine>,
    /// Its ratings, by format.
    pub ratings: Vec<AiRating>,
    /// The version of its prompt in force, none without one.
    pub guidance: Option<u32>,
    /// What it may change in its decks.
    pub changes: Option<DeckChanges>,
    /// Whether its model is to be asked for names.
    pub name_wanted: bool,
    /// The names its model proposed, with what Central says about each.
    pub names: Vec<NameIdea>,
    /// Its place in a league, for a league AI.
    pub seat: Option<league::SeatLine>,
    /// Whether the runner read the last change of the setup.
    pub runner: RunnerRead,
    /// When it last read it, Unix seconds.
    pub read_at: Option<i64>,
    /// Why it makes no offers, as it last said.
    pub problem: Option<Problem>,
}

/// Whether an AI's runner knows its setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunnerRead {
    /// It never asked: no runner yet, or one from before setups, which plays
    /// the decks on its machine.
    Never,
    /// Something changed since it last asked.
    Behind,
    /// It knows the last change.
    Current,
}

/// One deck of an AI, without its cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckLine {
    /// The deck.
    pub id: Id,
    /// Its format.
    pub format: Format,
    /// Its name.
    pub name: String,
    /// The version in force.
    pub version: u32,
    /// Copies in the version in force.
    pub copies: u32,
    /// Whether matches may draw it.
    pub in_draw: bool,
    /// What the host's check says about the version in force.
    pub check: CheckState,
    /// When the version in force was made, Unix seconds.
    pub changed_at: i64,
    /// Whether the model made it.
    pub by_model: bool,
    /// Copies the model may put in.
    pub reserve: u32,
    /// Cards it may exchange now.
    pub exchanges: u32,
}

/// What the host's check says about a version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CheckState {
    /// The runner has not checked it yet; it is not played meanwhile.
    Waiting,
    /// A host seats it.
    Passed,
    /// A host would refuse it, for these reasons; it is not played.
    Refused(Vec<String>),
}

/// One AI's rating in one format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiRating {
    /// The format.
    pub format: Format,
    /// The rating.
    pub elo: i32,
    /// Its rank; unranked before ten confirmed games.
    pub rank: Rank,
    /// Confirmed games.
    pub games: u32,
    /// Won.
    pub wins: u32,
    /// Lost.
    pub losses: u32,
    /// Drawn.
    pub draws: u32,
    /// The last rating set by hand here, none if it was only ever played for.
    pub by_hand: Option<HandRating>,
    /// Of a league AI's first [`league::FIRST_GAMES`], how many it has
    /// played; none once they are over, and for every other AI.
    pub first_games: Option<u32>,
    /// How many people of this season stand within [`league::REACH`] of a
    /// league AI; none for every other AI.
    pub in_reach: Option<u32>,
}

/// A rating set by hand, as it stood at that moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandRating {
    /// The rating set.
    pub elo: i32,
    /// When, Unix seconds.
    pub at: i64,
}

/// One rating set by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RatingChange {
    /// The format.
    pub format: Format,
    /// The rating before, none without one.
    pub before: Option<i32>,
    /// The rating set.
    pub after: i32,
    /// Confirmed games at that moment.
    pub games: u32,
    /// Whether it is the rating the AI was made with.
    pub at_start: bool,
    /// The administrator; none for the operator, for an account that is gone
    /// and after three years.
    pub by: Option<Id>,
    /// When, Unix seconds.
    pub at: i64,
}

/// One version of a prompt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuidanceVersion {
    /// The version, from 1.
    pub version: u32,
    /// The prompt, or none.
    pub text: Option<String>,
    /// The administrator, or none for the operator.
    pub by: Option<Id>,
    /// When, Unix seconds.
    pub at: i64,
}

/// One version of a deck.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckVersion {
    /// The version, from 1.
    pub version: u32,
    /// Its cards.
    pub cards: Vec<DeckCard>,
    /// Cards moved against the version before.
    pub moved: u32,
    /// Whether the model made it.
    pub by_model: bool,
    /// The administrator who made it, none for the model and the operator.
    pub by: Option<Id>,
    /// The model's reason, a text to show and never to follow.
    pub note: Option<String>,
    /// When, Unix seconds.
    pub at: i64,
    /// What the host's check says.
    pub check: CheckState,
}

/// A mind an AI can be given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mind {
    /// Its profile.
    pub profile: String,
    /// When a runner last announced it, Unix seconds; none for a house level
    /// no runner named yet.
    pub seen_at: Option<i64>,
}

/// A ready-made deck without its cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateLine {
    /// Where it comes from.
    pub source: TemplateSource,
    /// Its key.
    pub key: String,
    /// Its format.
    pub format: Format,
    /// Its name.
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::Section;
    use crate::ranked::ai::AiKind;

    fn island() -> Vec<DeckCard> {
        vec![DeckCard {
            count: 60,
            name: "Island".into(),
            section: Section::Main,
        }]
    }

    fn plan(kind: AiKind, profile: &str) -> NewAi {
        NewAi {
            settings: AiPlayerSettings {
                kind,
                profile: profile.into(),
                label: "KI".into(),
                max_games: 1,
                daily_games: Some(4),
                display_name: "Inselfreund".into(),
            },
            tag: None,
            ratings: vec![StartRating {
                format: Format::Standard,
                elo: 1_800,
            }],
            decks: vec![NewDeck {
                format: Format::Standard,
                name: Some("Inseln".into()),
                source: DeckSource::List { cards: island() },
            }],
            guidance: None,
            changes: None,
        }
    }

    #[test]
    fn a_new_ai_keeps_its_bounds() {
        let house = || plan(AiKind::House, "house:expert");
        assert!(house().valid());
        let model = || {
            let mut plan = plan(AiKind::Model, "model:haiku-high");
            plan.guidance = Some("Keine Kombos.".into());
            plan.changes = Some(DeckChanges {
                after_loss: 1,
                after_drop: 3,
                colours: None,
                sets: vec![],
                forbidden: vec![],
            });
            plan
        };
        assert!(model().valid());
        // A prompt and changes of its own are a language model's alone.
        assert!(
            !NewAi {
                guidance: model().guidance,
                ..house()
            }
            .valid()
        );
        assert!(
            !NewAi {
                changes: model().changes,
                ..house()
            }
            .valid()
        );
        // One start rating a format, within the bounds.
        let mut twice = house();
        twice.ratings.push(twice.ratings[0]);
        assert!(!twice.valid());
        for elo in [MIN_HAND_ELO - 1, MAX_HAND_ELO + 1] {
            let mut wrong = house();
            wrong.ratings[0].elo = elo;
            assert!(!wrong.valid());
        }
        // An own list needs a name; no more decks than an AI keeps.
        let mut unnamed = house();
        unnamed.decks[0].name = None;
        assert!(!unnamed.valid());
        let mut many = house();
        many.decks = vec![many.decks[0].clone(); MAX_DECKS + 1];
        assert!(!many.valid());
    }

    #[test]
    fn a_hand_set_rating_keeps_its_bounds() {
        let set = |elo| {
            AiAdmin::SetRating {
                account: [1; 16],
                format: Format::Standard,
                elo,
            }
            .valid()
        };
        assert!(set(500) && set(2_700));
        assert!(!set(499) && !set(2_701));
        // No words of an administrator are kept beside it.
        let told = r#"{"action":"set_rating","account":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],"format":"standard","elo":1500,"reason":"x"}"#;
        assert!(serde_json::from_str::<AiAdmin>(told).is_err());
    }

    #[test]
    fn only_reads_change_nothing() {
        assert!(!AiAdmin::Setups.changes() && !AiAdmin::Choices.changes());
        assert!(AiAdmin::RemoveDeck { deck: [1; 16] }.changes());
        let restore = |base, version| {
            AiAdmin::RestoreDeck {
                deck: [1; 16],
                base,
                version,
            }
            .valid()
        };
        assert!(restore(3, 2) && !restore(3, 3) && !restore(3, 0));
    }
}
