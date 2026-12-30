//! The assistant (`docs/website/assistant.md`): a language model behind Central that
//! turns a player's words into something the client fills in itself, a
//! search filter, a table's settings, a deck's rows.
//!
//! The model is never trusted. It answers one closed shape per task, and
//! every shape is held here to bounds and to the ask it answers
//! ([`Answer::check`]): by Central before a job is done, and by the client
//! again before it shows anything. Nothing a model says is run, followed or
//! shown as a link: a filter is a string the search box parses, a table is
//! a form the player still creates, a deck is a list of rows the import
//! shows before anything is kept.
//!
//! What a player types is private content: no type here that holds it
//! implements `Debug`, so none reaches a log by a careless `{:?}`.
use serde::{Deserialize, Serialize};

mod explanation;
pub use explanation::{
    Explanation, ExplanationAsk, ExplanationLine, LogCard, LogFinish, LogMark, MarkKind,
};
pub mod room;
pub mod search;
pub mod settings;
pub mod steps;
pub mod zone;

/// The longest sentence a player may send, in characters.
pub const MAX_PROMPT_CHARS: usize = 400;
/// The longest search filter an ask carries or an answer gives.
pub const MAX_QUERY_CHARS: usize = 300;
/// The longest pasted text a deck ask carries, in characters.
pub const MAX_TEXT_CHARS: usize = 60_000;
/// The longest link a deck ask carries.
pub const MAX_LINK_CHARS: usize = 2_048;
/// The longest note an answer gives.
pub const MAX_NOTE_CHARS: usize = 160;
/// The longest table or deck name an answer gives.
pub const MAX_NAME_CHARS: usize = 60;
/// The most rows a deck answer gives.
pub const MAX_DECK_ROWS: usize = 250;
/// The most copies one deck row says.
pub const MAX_ROW_COUNT: u16 = 250;
/// The longest card name: the longest printed English name has 141
/// characters.
pub const MAX_CARD_NAME_CHARS: usize = 141;
/// The most choices a table ask lists, clocks or house levels.
pub const MAX_CHOICES: usize = 16;
/// The longest choice label a table ask lists.
pub const MAX_CHOICE_CHARS: usize = 40;
/// The longest provider name an offer carries.
pub const MAX_PROVIDER_CHARS: usize = 40;
/// The most seconds a tier may take.
pub const MAX_WITHIN_SECS: u16 = 120;

/// How much thought a request may cost; the operator sets each tier's
/// effort, token cap and time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// The quickest.
    Low,
    /// Between.
    Medium,
    /// The most careful and the slowest.
    High,
}

impl Tier {
    /// Every tier, quickest first.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// The wire word, which the operator's configuration uses too.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// The language the client shows, which the notes are written in. Closed,
/// so no text from the client reaches the prompt this way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// English.
    En,
    /// German.
    De,
}

/// What the assistant does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    /// Words into the deck builder's search filter.
    Search,
    /// Words into a table's settings.
    Table,
    /// A deck list out of pasted text.
    Deck,
    /// A deck list out of a page Central fetches for the player.
    DeckLink,
    /// One reviewable proposal for the host of a waiting room.
    Room,
    /// Capability of the table task. A client opts in on the ask as well.
    TableLoops,
    /// Explain observed events in a visible game log.
    GameLog,
    /// Offer a non-binding second opinion before a bug report.
    BugReview,
    /// Read-only, typed references to visible events and printings.
    LogExplanation,
    /// Changes in a waiting room as a closed list of steps.
    RoomSteps,
    /// Words about the cards of an open zone, answered with marks on them.
    ZoneHelp,
    /// A task a later Central offers that this build does not know; never
    /// asked for, and ignored where it is offered.
    #[serde(other)]
    Other,
}

/// Which search box an ask fills: the language is the same everywhere, what
/// a box can answer differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    /// The deck builder's card pool: rules text, costs, rarity, sets and
    /// formats are all there.
    Pool,
}

/// The assistant's operations, on a native session of a person's account.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// What is offered to this account now.
    Offer {},
    /// Start a job.
    Ask {
        /// How much thought it may cost.
        tier: Tier,
        /// The language of the client, for the answer's note.
        language: Language,
        /// What the player asks.
        ask: Ask,
    },
    /// How a job of this account stands.
    Poll {
        /// The job [`Response::Asked`] named.
        job: [u8; 16],
    },
    /// Drop a job of this account; its answer, if one comes, is thrown away.
    Cancel {
        /// The job [`Response::Asked`] named.
        job: [u8; 16],
    },
}

/// One tier as it is offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierOffer {
    /// The tier.
    pub tier: Tier,
    /// The longest a job of it takes before it fails, 1 to
    /// [`MAX_WITHIN_SECS`] seconds.
    pub within_secs: u16,
}

/// What is offered to the account now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    /// The tasks; empty when nothing is offered (no key, the provider down,
    /// today's budget spent for everyone).
    pub tasks: Vec<Task>,
    /// The tiers, quickest first.
    pub tiers: Vec<TierOffer>,
    /// The provider's name the player is shown (`DeepSeek`, say), at most
    /// [`MAX_PROVIDER_CHARS`] characters; empty when nothing is offered.
    pub provider: String,
    /// Requests the account has left today (UTC).
    pub left: u16,
    /// Requests an account has a day.
    pub daily: u16,
}

impl Offer {
    /// Nothing offered.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            tasks: Vec::new(),
            tiers: Vec::new(),
            provider: String::new(),
            left: 0,
            daily: 0,
        }
    }
}

/// Why a job was not started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Declined {
    /// The task or tier is not offered now ([`Request::Offer`] says what is).
    NotOffered,
    /// A job of this account is still running.
    Running,
    /// The account's requests for today are spent.
    Exhausted,
    /// Everyone's running jobs are at their limit: ask again in a while.
    /// (Today's requests spent for everyone is no offer at all, until the
    /// next UTC day.)
    Busy,
    /// An [`Ask::ZoneHelp`] whose card texts are together more than a model is
    /// given ([`zone::MAX_EVIDENCE_BYTES`]). Nothing counted, and the same ask
    /// with fewer cards may start. Only that task hears it: a client released
    /// before asks a refused log question again on `NotOffered` alone.
    TooLarge,
    /// A reason a later Central adds; read as 'not now'.
    #[serde(other)]
    Other,
}

/// Why a job failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The provider did not answer within the tier's time.
    Timeout,
    /// The model's answer was not the task's shape or out of its bounds.
    Unreadable,
    /// The provider could not be reached or refused.
    Unavailable,
    /// The link is not one Central fetches: not `https`, an address, a port,
    /// an excluded host, a redirect.
    PageRefused,
    /// The site's `robots.txt` disallows the page.
    PageDisallowed,
    /// The page did not answer, or answered with an error.
    PageUnreachable,
    /// The page is larger than Central reads.
    PageTooLarge,
    /// The page asks for a sign-in.
    PageNeedsSignIn,
    /// The text holds no deck list.
    NoDeck,
    /// A cause a later Central adds; read as a failure without a reason.
    #[serde(other)]
    Other,
}

/// The answers to [`Request`].
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Response {
    /// What is offered.
    Offer {
        /// The offer.
        offer: Offer,
    },
    /// A job started.
    Asked {
        /// Its handle, which only this account's session can poll.
        job: [u8; 16],
        /// The longest it takes before it fails.
        within_secs: u16,
    },
    /// No job started.
    Declined {
        /// Why.
        reason: Declined,
    },
    /// No job started, and nothing counted: the catalogue does not have these
    /// cards of an [`Ask::ZoneHelp`], by their place in it. Nothing else is
    /// answered so.
    Unlisted {
        /// Which, in order.
        cards: Vec<u8>,
    },
    /// The job runs.
    Pending {
        /// Seconds since it started.
        secs: u16,
    },
    /// The job's checked answer.
    Done {
        /// It.
        answer: Answer,
        /// Requests the account has left today.
        left: u16,
    },
    /// The job failed.
    Failed {
        /// Why.
        cause: Cause,
    },
    /// No such job of this account: never started, cancelled, or finished
    /// and read or forgotten.
    Gone,
    /// The job is dropped.
    Cancelled,
}

/// What a player asks.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Ask {
    /// Words into the search box's filter.
    Search(SearchAsk),
    /// Words into a table's settings.
    Table(TableAsk),
    /// A waiting-room proposal. No table or account identifier.
    Room(room::RoomAsk),
    /// A deck list out of pasted text or a page.
    Deck(DeckAsk),
    /// Player's question and their visible game events.
    GameLog(LogAsk),
    /// Player's draft and optional visible game events.
    BugReview(LogAsk),
    /// An excerpt with exact printing references.
    LogExplanation(ExplanationAsk),
    /// The host's words and a numbered picture of the waiting room.
    RoomSteps(steps::StepsAsk),
    /// The player's words and the cards of an open zone.
    ZoneHelp(zone::ZoneAsk),
}

/// Private text only. No account data, replay, attachments or chat.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogAsk {
    /// A question (400 characters) or report draft (2000 characters).
    pub prompt: String,
    /// One to 100 visible events, at most 400 characters each and
    /// 12000 combined. A report outside a game may omit events.
    pub lines: Vec<String>,
}

impl LogAsk {
    fn check(&self, review: bool) -> Result<(), Fault> {
        line(
            &self.prompt,
            if review { 2000 } else { MAX_PROMPT_CHARS },
            "prompt",
        )?;
        if self.lines.len() > 100 || (!review && self.lines.is_empty()) {
            return Err(Fault::List("lines"));
        }
        let mut total = 0;
        for event in &self.lines {
            line(event, 400, "event")?;
            total += event.chars().count();
            if total > 12_000 {
                return Err(Fault::List("lines"));
            }
        }
        Ok(())
    }
}

/// Words to turn into a search filter.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchAsk {
    /// The player's words, 1 to [`MAX_PROMPT_CHARS`] characters.
    pub prompt: String,
    /// The box.
    pub surface: Surface,
    /// What the box holds now, which the words may refine; at most
    /// [`MAX_QUERY_CHARS`] characters.
    #[serde(default)]
    pub current: String,
}

/// Words to turn into a table's settings, with the choices this client
/// offers.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableAsk {
    /// The player's words, 1 to [`MAX_PROMPT_CHARS`] characters.
    pub prompt: String,
    /// The clocks as the form lists them, in order; an answer picks one by
    /// position.
    #[serde(default)]
    pub clocks: Vec<String>,
    /// The house AI's levels, weakest first; an answer picks one by
    /// position.
    #[serde(default)]
    pub levels: Vec<String>,
    /// The form can preview a loop rule. Omit for older endpoints and
    /// for seat presets, which cannot change the whole table's policy.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loop_rules: bool,
}

/// Where a deck list is read from.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DeckSource {
    /// Text the player pasted, 1 to [`MAX_TEXT_CHARS`] characters.
    Text {
        /// It.
        text: String,
    },
    /// One page Central fetches for the player (`docs/website/assistant-settings.md` §4).
    Link {
        /// An `https` link of at most [`MAX_LINK_CHARS`] characters.
        url: String,
    },
}

/// A deck list to read.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckAsk {
    /// What the player said about it (which deck of the page, say); may be
    /// empty, at most [`MAX_PROMPT_CHARS`] characters.
    #[serde(default)]
    pub prompt: String,
    /// Where it is.
    pub source: DeckSource,
}

/// The model's answer, by the kind asked.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Answer {
    /// A search filter.
    Search(SearchPlan),
    /// A table's settings.
    Table(TablePlan),
    /// A proposal for a waiting room, never a gateway request.
    Room(room::RoomPlan),
    /// A deck's rows.
    Deck(DeckPlan),
    /// Read-only explanation.
    GameLog(LogAnswer),
    /// Advice only. Never decides whether the player may report.
    BugReview(LogAnswer),
    /// Checked links and ranges. No game actions.
    LogExplanation(Explanation),
    /// Proposed changes in a waiting room, never a gateway request.
    RoomSteps(steps::Steps),
    /// Marks on cards of the ask and plain text. Chooses nothing.
    ZoneHelp(zone::ZoneAnswer),
}

/// Plain text, with no executable action or link.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogAnswer {
    /// One line of at most 1200 characters.
    pub explanation: String,
    /// Only a review may flag a likely rules misunderstanding.
    pub misunderstanding: bool,
}

impl LogAnswer {
    fn check(&self) -> Result<(), Fault> {
        unlinked(Some(&self.explanation), 1200, "explanation")?;
        if inert(&self.explanation) {
            Ok(())
        } else {
            Err(Fault::Line("explanation"))
        }
    }
}

/// A search filter in the search box's language.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchPlan {
    /// The filter, 1 to [`MAX_QUERY_CHARS`] characters, one line.
    pub query: String,
    /// What the model understood, at most [`MAX_NOTE_CHARS`] characters,
    /// never a link.
    #[serde(default)]
    pub note: Option<String>,
}

/// How a table is laid out, as the create form's templates name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableTemplate {
    /// Commander.
    Commander,
    /// A plain game.
    Duel,
    /// One of each basic land in play from the start.
    FiveLand,
    /// Decks of every format at one table.
    Mixed,
}

/// The three loop settings available on the create-table form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableLoops {
    /// No automatic detection.
    Off,
    /// Resolve one iteration, then interrupt the loop.
    Break,
    /// A mandatory infinite loop ends the game in a draw.
    Draw,
}

/// A table's settings. What the words did not say is absent and stays as
/// the form has it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TablePlan {
    /// The template.
    #[serde(default)]
    pub template: Option<TableTemplate>,
    /// Chairs, 2 to 8.
    #[serde(default)]
    pub players: Option<u8>,
    /// Starting life, 1 to 999.
    #[serde(default)]
    pub life: Option<u16>,
    /// Free mulligans, 0 to 7.
    #[serde(default)]
    pub mulligans: Option<u8>,
    /// An explicitly requested rule, only for a form that offered it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loops: Option<TableLoops>,
    /// The clock, by its position in the ask's `clocks`.
    #[serde(default)]
    pub clock: Option<u8>,
    /// Whether people without a chair may watch.
    #[serde(default)]
    pub spectators: Option<bool>,
    /// The table's name, at most [`MAX_NAME_CHARS`] characters.
    #[serde(default)]
    pub name: Option<String>,
    /// Chairs the house AI takes, fewer than `players`.
    #[serde(default)]
    pub house: Option<u8>,
    /// The house AI's level, by its position in the ask's `levels`.
    #[serde(default)]
    pub level: Option<u8>,
    /// What the model understood or could not do (a password, say), at most
    /// [`MAX_NOTE_CHARS`] characters, never a link.
    #[serde(default)]
    pub note: Option<String>,
}

/// Which list of a deck a row is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    /// The deck.
    #[default]
    Main,
    /// The sideboard.
    Side,
    /// A commander.
    Commander,
}

/// One row of a deck as the model read it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckRow {
    /// Copies, 1 to [`MAX_ROW_COUNT`].
    pub count: u16,
    /// The card's name as the text wrote it, 1 to [`MAX_CARD_NAME_CHARS`]
    /// characters.
    pub name: String,
    /// The printing's set code (2 to 6 of `A-Z a-z 0-9`), where the text
    /// named one.
    #[serde(default)]
    pub set: Option<String>,
    /// The printing's collector number (1 to 10 of `A-Z a-z 0-9 -` and
    /// `★`), where the text named one.
    #[serde(default)]
    pub number: Option<String>,
    /// The list.
    #[serde(default)]
    pub section: Section,
}

/// A deck read out of text. It carries no note: a page's words never reach
/// the player through it; the client says what it says about an import.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckPlan {
    /// The deck's name, where the text gave one; at most [`MAX_NAME_CHARS`]
    /// characters.
    #[serde(default)]
    pub name: Option<String>,
    /// The rows, 1 to [`MAX_DECK_ROWS`].
    pub rows: Vec<DeckRow>,
}

/// Why an ask or answer is out of bounds: which field, never its content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A sentence, filter, name or label is empty, too long, or holds a
    /// control character or a line break.
    Line(&'static str),
    /// A note holds something shaped like a link or an address.
    Link,
    /// A number or position is out of its range.
    Range(&'static str),
    /// A list is empty or too long.
    List(&'static str),
    /// A set code or collector number is not one.
    Printing,
    /// The link is not one Central fetches.
    Url,
    /// The answer is of another kind than the ask.
    Kind,
    /// A search filter writes a key the search language does not know
    /// ([`search::KEYS`]).
    SearchKey,
}

/// Whether `text` is 1 to `max` characters on one line: no control
/// character, no line or paragraph separator, not only spaces. A
/// [`format_sign`] may be in it, since a player's pasted words have them; what
/// a model writes is held to more.
#[must_use]
pub fn one_line(text: &str, max: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= max
        && !text
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn line(text: &str, max: usize, field: &'static str) -> Result<(), Fault> {
    if one_line(text, max) {
        Ok(())
    } else {
        Err(Fault::Line(field))
    }
}

fn optional(text: Option<&str>, max: usize, field: &'static str) -> Result<(), Fault> {
    text.map_or(Ok(()), |text| line(text, max, field))
}

/// Whether `c` is one of Unicode's format characters (Cf, Unicode 17), which
/// change how the text around them reads and are mostly not seen: direction
/// signs, zero-width spaces, soft hyphens, tags. The zero-width joiner and
/// non-joiner are none here: emoji sequences and some scripts need them.
#[must_use]
pub const fn format_sign(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'
            | '\u{200e}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

/// `text` as it is seen: without format characters, the joiners among them,
/// and without variation selectors, any of which would part a link's letters
/// for a search and not for a reader.
fn seen(text: &str) -> String {
    let hidden = |c| {
        format_sign(c)
            || matches!(
                c,
                '\u{34f}' | '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}'
            )
    };
    text.chars().filter(|c| !hidden(*c)).collect()
}

/// Whether `seen` holds a scheme, a `www.` name, an `@` or Markdown's `](`.
fn link_marked(seen: &str) -> bool {
    let lower = seen.to_lowercase();
    ["://", "www.", "@", "]("]
        .iter()
        .any(|mark| lower.contains(mark))
}

/// Whether `word` begins as an address without its scheme does:
/// `name.top/`. The last label is of two letters or more in one case, so
/// neither "2.5/3" nor a sentence that lacks the space before the next one
/// ("tot.Kreatur/Artefakt") is an address.
fn address_shaped(word: &str) -> bool {
    word.trim_start_matches(['.', '-', '/'])
        .split_once('/')
        .is_some_and(|(host, _)| {
            let top = host.rsplit('.').next().unwrap_or_default().as_bytes();
            top.len() >= 2
                && (top.iter().all(u8::is_ascii_lowercase)
                    || top.iter().all(u8::is_ascii_uppercase))
                && dns_name(&host.to_ascii_lowercase())
        })
}

/// Whether `text` holds something a player could follow or write to: a
/// scheme, a `www.` name, an `@`, a Markdown link or a domain with a path. A
/// domain alone is none: real cards name some.
#[must_use]
pub fn link_shaped(text: &str) -> bool {
    let seen = seen(text);
    link_marked(&seen)
        || seen
            .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '/')))
            .any(address_shaped)
}

/// Whether `text` holds no angle bracket and no [`format_sign`]: nothing that
/// reads as markup, shows its words in another order or hides in them.
fn inert(text: &str) -> bool {
    !text
        .chars()
        .any(|c| matches!(c, '<' | '>') || format_sign(c))
}

/// A bounded line that is no link and hides nothing: what the model writes and
/// the player reads.
fn unlinked(text: Option<&str>, max: usize, field: &'static str) -> Result<(), Fault> {
    optional(text, max, field)?;
    if text.is_some_and(|text| text.contains(format_sign)) {
        return Err(Fault::Line(field));
    }
    if text.is_some_and(link_shaped) {
        return Err(Fault::Link);
    }
    Ok(())
}

fn note(text: Option<&str>) -> Result<(), Fault> {
    unlinked(text, MAX_NOTE_CHARS, "note")
}

/// Whether `code` may be a set code: 2 to 6 of `A-Z a-z 0-9`.
#[must_use]
pub fn valid_set(code: &str) -> bool {
    (2..=6).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Whether `number` may be a collector number: 1 to 10 of
/// `A-Z a-z 0-9 -` and `★`.
#[must_use]
pub fn valid_number(number: &str) -> bool {
    (1..=10).contains(&number.chars().count())
        && number
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '★')
}

/// Whether `url` has the shape of a link Central fetches: `https://`, a
/// lower-case DNS name with a dot and a top-level name that is not all
/// digits, no user, no port, no fragment, at most [`MAX_LINK_CHARS`]
/// characters of printable ASCII. Whether its host is excluded and where it
/// resolves are Central's to check when it fetches.
#[must_use]
pub fn link_shape(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    if url.len() > MAX_LINK_CHARS || !url.bytes().all(|b| b.is_ascii_graphic()) || url.contains('#')
    {
        return false;
    }
    dns_name(rest.split(['/', '?']).next().unwrap_or_default())
}

/// Whether `host` is a lower-case DNS name with a dot, labels of 1 to 63
/// of `a-z 0-9 -`, and a top-level name that is not all digits: never an
/// address literal, never `localhost`.
#[must_use]
pub fn dns_name(host: &str) -> bool {
    (1..=253).contains(&host.len())
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
        && host.contains('.')
        && !host
            .split('.')
            .any(|label| label.is_empty() || label.len() > 63)
        && host
            .rsplit('.')
            .next()
            .is_some_and(|top| top.bytes().any(|b| b.is_ascii_lowercase()))
}

impl Ask {
    /// The task it is.
    #[must_use]
    pub const fn task(&self) -> Task {
        match self {
            Self::Search(_) => Task::Search,
            Self::Table(_) => Task::Table,
            Self::Room(_) => Task::Room,
            Self::GameLog(_) => Task::GameLog,
            Self::BugReview(_) => Task::BugReview,
            Self::LogExplanation(_) => Task::LogExplanation,
            Self::RoomSteps(_) => Task::RoomSteps,
            Self::ZoneHelp(_) => Task::ZoneHelp,
            Self::Deck(DeckAsk {
                source: DeckSource::Text { .. },
                ..
            }) => Task::Deck,
            Self::Deck(DeckAsk {
                source: DeckSource::Link { .. },
                ..
            }) => Task::DeckLink,
        }
    }

    /// Holds the ask to its bounds.
    ///
    /// # Errors
    /// The first field out of bounds.
    pub fn check(&self) -> Result<(), Fault> {
        match self {
            Self::Search(ask) => {
                line(&ask.prompt, MAX_PROMPT_CHARS, "prompt")?;
                if !ask.current.is_empty() {
                    line(&ask.current, MAX_QUERY_CHARS, "current")?;
                }
                Ok(())
            }
            Self::Room(ask) => ask.check(),
            Self::GameLog(ask) => ask.check(false),
            Self::BugReview(ask) => ask.check(true),
            Self::LogExplanation(ask) => ask.check(),
            Self::RoomSteps(ask) => ask.check(),
            Self::ZoneHelp(ask) => ask.check(),
            Self::Table(ask) => {
                line(&ask.prompt, MAX_PROMPT_CHARS, "prompt")?;
                for list in [&ask.clocks, &ask.levels] {
                    if list.len() > MAX_CHOICES {
                        return Err(Fault::List("choices"));
                    }
                    for choice in list {
                        line(choice, MAX_CHOICE_CHARS, "choice")?;
                    }
                }
                Ok(())
            }
            Self::Deck(ask) => {
                if !ask.prompt.is_empty() {
                    line(&ask.prompt, MAX_PROMPT_CHARS, "prompt")?;
                }
                match &ask.source {
                    DeckSource::Text { text } => {
                        if text.trim().is_empty() || text.chars().count() > MAX_TEXT_CHARS {
                            return Err(Fault::Line("text"));
                        }
                        Ok(())
                    }
                    DeckSource::Link { url } => {
                        if link_shape(url) {
                            Ok(())
                        } else {
                            Err(Fault::Url)
                        }
                    }
                }
            }
        }
    }
}

impl Answer {
    /// Holds the answer to its bounds and to the ask it answers: the same
    /// kind, a clock and a level among those the ask listed, house chairs
    /// fewer than the table's, notes that are no links, rows of a deck's
    /// shape.
    ///
    /// # Errors
    /// The first thing out of bounds.
    pub fn check(&self, ask: &Ask) -> Result<(), Fault> {
        match (self, ask) {
            (Self::Search(plan), Ask::Search(_)) => {
                line(&plan.query, MAX_QUERY_CHARS, "query")?;
                if plan.query.contains(format_sign) {
                    return Err(Fault::Line("query"));
                }
                if !search::keys_known(&plan.query) {
                    return Err(Fault::SearchKey);
                }
                note(plan.note.as_deref())
            }
            (Self::Room(plan), Ask::Room(ask)) => plan.check(ask),
            (Self::GameLog(plan), Ask::GameLog(_)) if !plan.misunderstanding => plan.check(),
            (Self::BugReview(plan), Ask::BugReview(_)) => plan.check(),
            (Self::LogExplanation(plan), Ask::LogExplanation(ask)) => plan.check(ask),
            (Self::RoomSteps(plan), Ask::RoomSteps(ask)) => plan.check(ask),
            (Self::ZoneHelp(plan), Ask::ZoneHelp(ask)) => plan.check(ask),
            (Self::Table(plan), Ask::Table(ask)) => {
                if plan.players.is_some_and(|p| !(2..=8).contains(&p)) {
                    return Err(Fault::Range("players"));
                }
                if plan.life.is_some_and(|l| !(1..=999).contains(&l)) {
                    return Err(Fault::Range("life"));
                }
                if plan.mulligans.is_some_and(|m| m > 7) {
                    return Err(Fault::Range("mulligans"));
                }
                if plan.loops.is_some() && !ask.loop_rules {
                    return Err(Fault::Range("loops"));
                }
                if plan
                    .clock
                    .is_some_and(|c| usize::from(c) >= ask.clocks.len())
                {
                    return Err(Fault::Range("clock"));
                }
                if plan
                    .level
                    .is_some_and(|l| usize::from(l) >= ask.levels.len())
                {
                    return Err(Fault::Range("level"));
                }
                if plan.house.is_some_and(|h| h >= plan.players.unwrap_or(8)) {
                    return Err(Fault::Range("house"));
                }
                unlinked(plan.name.as_deref(), MAX_NAME_CHARS, "name")?;
                note(plan.note.as_deref())
            }
            (Self::Deck(plan), Ask::Deck(_)) => {
                if plan.rows.is_empty() || plan.rows.len() > MAX_DECK_ROWS {
                    return Err(Fault::List("rows"));
                }
                for row in &plan.rows {
                    if !(1..=MAX_ROW_COUNT).contains(&row.count) {
                        return Err(Fault::Range("count"));
                    }
                    unlinked(Some(&row.name), MAX_CARD_NAME_CHARS, "card")?;
                    if row.set.as_deref().is_some_and(|s| !valid_set(s))
                        || row.number.as_deref().is_some_and(|n| !valid_number(n))
                    {
                        return Err(Fault::Printing);
                    }
                }
                unlinked(plan.name.as_deref(), MAX_NAME_CHARS, "name")
            }
            _ => Err(Fault::Kind),
        }
    }
}

#[cfg(test)]
mod tests;
