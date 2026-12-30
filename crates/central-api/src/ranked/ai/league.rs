//! League AIs (`docs/play/ai-setup.md` §13): language models that hold a place in
//! one of the upper leagues. An administrator says which models there are, how
//! many AIs a league has and what may be spent; the runner reads it with its
//! setup and says which of the ways to its model work. Keys and sign-ins stay
//! beside the runner: none of this has a place for one.
use crate::ranked::{League, ai::valid_label};
use serde::{Deserialize, Serialize};

/// The leagues that have places for AIs, lowest first.
pub const LEAGUES: [League; 5] = [
    League::Platinum,
    League::Diamond,
    League::Master,
    League::Grandmaster,
    League::Champion,
];
/// Most AIs one league has places for.
pub const MAX_LEAGUE_PLAYERS: u8 = 8;
/// Most models Central keeps.
pub const MAX_MODELS: usize = 32;
/// The names a model is asked for, and the most Central takes at once.
pub const NAMES_WANTED: usize = 5;
/// Most names of one AI that Central keeps.
pub const MAX_NAMES: usize = 8;
/// Most cards after a loss and after a fall.
pub const MAX_AFTER_LOSS: u8 = 1;
/// See [`MAX_AFTER_LOSS`].
pub const MAX_AFTER_DROP: u8 = 3;

/// Who serves a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Anthropic: Claude.
    Anthropic,
    /// `OpenAI`: GPT.
    Openai,
    /// Google: Gemini.
    Google,
    /// `DeepSeek`.
    Deepseek,
    /// Mistral.
    Mistral,
}

impl Provider {
    /// Every provider.
    pub const ALL: [Self; 5] = [
        Self::Anthropic,
        Self::Openai,
        Self::Google,
        Self::Deepseek,
        Self::Mistral,
    ];

    /// Its key in storage and in words.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Openai => "openai",
            Self::Google => "google",
            Self::Deepseek => "deepseek",
            Self::Mistral => "mistral",
        }
    }

    /// The provider with this key.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == key)
    }
}

/// A way to reach a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Path {
    /// The provider's own program under the subscription it is signed in to.
    Subscription,
    /// The provider's interface under an API key, paid by the token.
    Key,
}

impl Path {
    /// Its key in storage.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Subscription => "subscription",
            Self::Key => "key",
        }
    }

    /// The way with this key.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Subscription, Self::Key]
            .into_iter()
            .find(|p| p.as_str() == key)
    }
}

/// How hard a model thinks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    /// Briefly.
    Low,
    /// Moderately.
    Medium,
    /// Long.
    High,
}

impl Effort {
    /// Every effort, least first.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// Its key in storage, and what every provider calls it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    /// The effort with this key.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.as_str() == key)
    }
}

/// Whether a league has places for AIs.
#[must_use]
pub fn upper(league: League) -> bool {
    LEAGUES.contains(&league)
}

fn identifier(text: &str, max: usize) -> bool {
    (1..=max).contains(&text.len())
        && text.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
        })
}

/// A language model league AIs may play with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    /// Its key here, which never changes.
    pub key: String,
    /// Who serves it.
    pub provider: Provider,
    /// The exact ID its provider knows it by.
    pub model: String,
    /// What people read beside the AI's name.
    pub label: String,
    /// The lowest league it plays in.
    pub from: League,
    /// The ways to reach it, tried in this order.
    pub paths: Vec<Path>,
    /// Whether new AIs may take it.
    pub plays: bool,
    /// Its turn to finish another AI's match when that one's own model has no
    /// way left, from 1; none never does.
    #[serde(default)]
    pub substitute: Option<u8>,
}

impl Model {
    /// Whether every value keeps its bounds; only Anthropic and `OpenAI` have
    /// a subscription a program may use.
    #[must_use]
    pub fn valid(&self) -> bool {
        let once = self.paths.len() < 2 || self.paths[0] != self.paths[1];
        identifier(&self.key, 40)
            && identifier(&self.model, 64)
            && valid_label(&self.label)
            && upper(self.from)
            && (1..=2).contains(&self.paths.len())
            && once
            && self
                .substitute
                .is_none_or(|turn| (1..=MAX_MODELS).contains(&usize::from(turn)))
            && (matches!(self.provider, Provider::Anthropic | Provider::Openai)
                || !self.paths.contains(&Path::Subscription))
    }
}

/// What an administrator wants in one league.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaguePlan {
    /// The league.
    pub league: League,
    /// How many AIs it is to have.
    pub players: u8,
    /// How hard a model thinks there.
    pub effort: Effort,
}

impl LeaguePlan {
    /// Whether every value keeps its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        upper(self.league) && self.players <= MAX_LEAGUE_PLAYERS
    }
}

/// What one provider may be used for. The runner keeps to it. An empty field
/// is no limit here: then the provider's own is the only one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// The provider.
    pub provider: Provider,
    /// Matches a UTC day under the subscription, over all AIs.
    #[serde(default)]
    pub subscription_daily: Option<u16>,
    /// Matches at once under the subscription: what one sign-in bears.
    pub subscription_at_once: u8,
    /// US cents for a UTC month under the API key, over all AIs.
    #[serde(default)]
    pub month_cents: Option<u32>,
    /// US cents for one AI in a UTC day under the API key.
    #[serde(default)]
    pub day_cents: Option<u32>,
}

impl Limits {
    /// Whether every value keeps its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.subscription_daily
            .is_none_or(|games| (1..=500).contains(&games))
            && (1..=16).contains(&self.subscription_at_once)
            && self
                .month_cents
                .is_none_or(|cents| (1..=1_000_000).contains(&cents))
            && self
                .day_cents
                .is_none_or(|cents| (1..=100_000).contains(&cents))
    }
}

/// How a way to a model stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathState {
    /// It works.
    Working,
    /// The runner has no key or no sign-in for it.
    Missing,
    /// The subscription's quota is used up.
    QuotaUsed,
    /// The provider refused the sign-in or the key.
    SignInRefused,
    /// A limit set at Central is reached.
    SpendLimit,
    /// The provider does not answer.
    NotReachable,
    /// A state a later runner names.
    #[serde(other)]
    Other,
}

impl PathState {
    /// Every state this build can name.
    pub const ALL: [Self; 7] = [
        Self::Working,
        Self::Missing,
        Self::QuotaUsed,
        Self::SignInRefused,
        Self::SpendLimit,
        Self::NotReachable,
        Self::Other,
    ];

    /// Its key in storage.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Missing => "missing",
            Self::QuotaUsed => "quota_used",
            Self::SignInRefused => "sign_in_refused",
            Self::SpendLimit => "spend_limit",
            Self::NotReachable => "not_reachable",
            Self::Other => "other",
        }
    }

    /// The state with this key.
    #[must_use]
    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|state| state.as_str() == key)
            .unwrap_or(Self::Other)
    }
}

/// What a runner says about one way to its AI's model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathReport {
    /// The way.
    pub path: Path,
    /// How it stands.
    pub state: PathState,
    /// The Unix second from which it is tried again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// The provider's matches under it today, over all AIs of this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub games_today: Option<u32>,
    /// The provider's US cents under it this month, over all AIs of this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month_cents: Option<u32>,
}

/// Whether a runner's word about its ways keeps its bounds: each once.
#[must_use]
pub fn valid_paths(paths: &[PathReport]) -> bool {
    paths.len() <= 2
        && (paths.len() < 2 || paths[0].path != paths[1].path)
        && paths.iter().all(|p| {
            p.until.is_none_or(|at| (0..=253_402_300_799).contains(&at))
                && p.games_today.is_none_or(|games| games <= 1_000_000)
                && p.month_cents.is_none_or(|cents| cents <= 1_000_000_000)
        })
}

/// A model as a runner flies it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mind {
    /// Who serves it.
    pub provider: Provider,
    /// Its exact ID.
    pub model: String,
    /// How hard it thinks.
    pub effort: Effort,
    /// The ways to reach it, tried in this order.
    pub paths: Vec<Path>,
}

impl Mind {
    fn valid(&self) -> bool {
        let ways = match self.paths.as_slice() {
            [_] => true,
            [one, two] => one != two,
            _ => false,
        };
        ways && identifier(&self.model, 64)
    }
}

/// What a league AI plays with, as its runner reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    /// Its league.
    pub league: League,
    /// Its own model.
    pub mind: Mind,
    /// The models that may finish a match it began, in this order; after
    /// them the house does.
    pub substitutes: Vec<Mind>,
    /// What each of these providers may be used for.
    pub limits: Vec<Limits>,
}

impl Seat {
    /// Whether a runner may play by it.
    #[must_use]
    pub fn valid(&self) -> bool {
        upper(self.league)
            && self.mind.valid()
            && self.substitutes.len() <= MAX_MODELS
            && self.substitutes.iter().all(Mind::valid)
            && self.limits.iter().all(Limits::valid)
    }
}

/// What Central says about a name a model proposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameVerdict {
    /// An administrator may choose it.
    Fine,
    /// Not three to sixteen letters, digits, `_` or `-`.
    Shape,
    /// A word of office, or one that says what the player is.
    Office,
    /// A provider's or a model's name.
    Provider,
    /// An insult.
    Insult,
    /// A real person's name.
    Person,
    /// Too close to a name that somebody has.
    Taken,
    /// A verdict a later Central gives.
    #[serde(other)]
    Other,
}

/// A name a model proposed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameIdea {
    /// The name, cut to what a page can show.
    pub name: String,
    /// What Central says about it.
    pub verdict: NameVerdict,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        Model {
            key: "terra".into(),
            provider: Provider::Openai,
            model: "gpt-6.1-terra".into(),
            label: "GPT Terra".into(),
            from: League::Platinum,
            paths: vec![Path::Subscription, Path::Key],
            plays: true,
            substitute: None,
        }
    }

    #[test]
    fn a_model_keeps_its_bounds() {
        assert!(model().valid());
        let with = |change: fn(&mut Model)| {
            let mut model = model();
            change(&mut model);
            model.valid()
        };
        assert!(with(|m| m.paths = vec![Path::Key]));
        assert!(!with(|m| m.paths = vec![]));
        assert!(!with(|m| m.paths = vec![Path::Key, Path::Key]));
        assert!(!with(|m| m.from = League::Gold));
        assert!(!with(|m| m.model = "https://example.org".into()));
        assert!(!with(|m| m.model = "GPT Terra".into()));
        assert!(!with(|m| m.key = String::new()));
        assert!(!with(|m| m.label = " GPT".into()));
        assert!(with(|m| m.substitute = Some(1)));
        assert!(!with(|m| m.substitute = Some(0)));
        // Gemini has only its key.
        assert!(!with(|m| m.provider = Provider::Google));
        assert!(with(|m| {
            m.provider = Provider::Google;
            m.paths = vec![Path::Key];
        }));
    }

    #[test]
    fn an_empty_field_is_no_limit() {
        let read: Limits =
            serde_json::from_str(r#"{"provider":"openai","subscription_at_once":1}"#).unwrap();
        assert!(read.valid());
        assert_eq!((read.month_cents, read.day_cents), (None, None));
        assert_eq!(read.subscription_daily, None);
        assert!(
            !Limits {
                month_cents: Some(0),
                ..read
            }
            .valid()
        );
        assert!(
            !Limits {
                subscription_at_once: 0,
                ..read
            }
            .valid()
        );
    }

    #[test]
    fn the_keys_name_themselves() {
        for provider in Provider::ALL {
            assert_eq!(Provider::from_key(provider.as_str()), Some(provider));
        }
        for effort in Effort::ALL {
            assert_eq!(Effort::from_key(effort.as_str()), Some(effort));
        }
        for state in PathState::ALL {
            assert_eq!(PathState::from_key(state.as_str()), state);
            let wire = serde_json::to_string(&state).unwrap();
            assert_eq!(wire, format!("\"{}\"", state.as_str()));
        }
        assert_eq!(PathState::from_key("on_holiday"), PathState::Other);
    }

    #[test]
    fn a_runner_names_each_way_once() {
        let report = |path| PathReport {
            path,
            state: PathState::Working,
            until: None,
            games_today: Some(3),
            month_cents: None,
        };
        assert!(valid_paths(&[]));
        assert!(valid_paths(&[
            report(Path::Subscription),
            report(Path::Key)
        ]));
        assert!(!valid_paths(&[report(Path::Key), report(Path::Key)]));
        assert!(!valid_paths(&[PathReport {
            until: Some(-1),
            ..report(Path::Key)
        }]));
    }
}
