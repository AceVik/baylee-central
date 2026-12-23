//! A waiting room's changes as a closed list of steps (`docs/assistant.md`
//! §"Changes in a waiting room").
//!
//! The ask is the host's words and a numbered picture of the room. A chair is
//! its number; no player's, deck's or model's name is in the picture except as
//! the host wrote it in those very words, and that is checked here
//! ([`StepsAsk::check`]). So a name somebody gave themselves has no way to the
//! model, and nothing it says can become a step.
//!
//! The answer is a list of [`Step`]s. The only text in it is a new name for the
//! room or a team, which is a piece of the host's words, and the names of
//! starting cards, which are in those words or shaped as cards are called
//! ([`StepsAsk::knows_card`]); there is no room for a sentence. Each step is
//! held to the picture it answers, by Central and by the client again. A step is a proposal:
//! the client works out what it would change in the room as it then is, shows
//! that, and sends only what the host accepts through the host's own controls.
//!
//! The enums here are closed on both sides, and a client refuses an answer
//! with a step it does not know. Once clients that ask this are released, a
//! step a later Central wants to propose needs a new ask, as this one was new
//! beside [`super::room`].
use super::{
    Fault, MAX_CHOICE_CHARS, MAX_CHOICES, MAX_NAME_CHARS, MAX_PROMPT_CHARS, TableLoops, line,
    unlinked,
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

mod wish;

use wish::away;

/// The most steps an answer lists, and the most an ask remembers.
pub const MAX_STEPS: usize = 24;
/// The most chairs of a room.
pub const MAX_CHAIRS: u8 = 8;
/// The most earlier sentences an ask remembers.
pub const MAX_EARLIER: usize = 4;
/// The most decks, ban lists or models an ask names, each.
pub const MAX_NAMED: usize = 12;
/// The most formats an ask knows.
pub const MAX_KNOWN_FORMATS: usize = 40;
/// The most formats a room admits by name.
pub const MAX_FORMATS: usize = 8;
/// The most decks one chair without a person draws from.
pub const MAX_CHAIR_DECKS: u8 = 12;
/// The most permanents a chair starts with.
pub const MAX_START_CARDS: usize = 32;
/// The most characters of a starting card's name; the longest name there is
/// has 61.
pub const MAX_START_CARD_CHARS: usize = 80;
/// The most characters of card names an answer holds, and as many again in an
/// earlier proposal: a game log's bound, because both are read by a model.
pub const MAX_STEPS_CARD_CHARS: usize = 12_000;

/// The host's words and the room they are about. No account, address, table
/// identifier or password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepsAsk {
    /// The words, 1 to [`MAX_PROMPT_CHARS`] characters.
    pub prompt: String,
    /// The room as it is.
    pub room: Picture,
    /// What was proposed before and what became of it, where the words go on
    /// from there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<Earlier>,
}

/// A proposal the words refer to. Only its own closed steps, never a model's
/// text, and they are held to the picture again.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Earlier {
    /// The host's words that led to it, oldest first, 1 to [`MAX_EARLIER`].
    pub prompts: Vec<String>,
    /// Its steps.
    pub steps: Vec<Past>,
}

/// One earlier step.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Past {
    /// The step.
    pub step: Step,
    /// What became of it.
    pub fate: Fate,
}

/// What became of an earlier step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    /// Proposed and neither accepted nor refused.
    Open,
    /// The host does not want it.
    Refused,
    /// The room does not allow it.
    Impossible,
}

/// The room in numbers. Seat numbers in steps count from 1, in the order of
/// `chairs`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    /// Its chairs, 2 to [`MAX_CHAIRS`].
    pub chairs: Vec<Chair>,
    /// What is played.
    pub game: GameKind,
    /// Starting life, 1 to 999.
    pub life: u16,
    /// Free mulligans, 0 to 7.
    pub mulligans: u8,
    /// The rule for endless loops, where the room says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loops: Option<TableLoops>,
    /// The formats a room here can admit, by their fixed keys ("modern").
    /// [`Terms`] and steps name them by their place, from 1.
    #[serde(default)]
    pub formats: Vec<String>,
    /// Which decks the room takes.
    pub rules: Terms,
    /// The house AI's levels by their fixed words, weakest first.
    #[serde(default)]
    pub levels: Vec<String>,
    /// Decks the host's words name, as they are written there.
    #[serde(default)]
    pub decks: Vec<String>,
    /// Ban lists the host's words name, as they are written there.
    #[serde(default)]
    pub ban_lists: Vec<String>,
    /// Language models the host's words name, as they are written there.
    #[serde(default)]
    pub models: Vec<String>,
}

/// Which decks a room takes, and what becomes of one that it does not.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    /// Whether the game server knows all of this. An older one has one ban
    /// list for all decks, or none ([`Step::unknown_to`]).
    pub full: bool,
    /// The formats it admits by name, at most [`MAX_FORMATS`]. None where the
    /// host's deck decides, or where a mixed table takes every format.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admitted: Vec<Admitted>,
    /// Whose bans hold for every format without bans of its own.
    pub by: Bans,
    /// The list's number in the picture's `ban_lists`, from 1, only where a
    /// list holds and the host's words name it. Without it the room has a list
    /// whose name nobody here is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list: Option<u8>,
    /// Whether a deck that breaks them is turned away, or only warned about.
    pub strict: bool,
}

/// One format a room admits by name.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Admitted {
    /// Its number in the picture's `formats`, from 1.
    pub format: u8,
    /// Whose bans hold for it.
    pub by: Bans,
    /// As in [`Terms`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list: Option<u8>,
}

/// Whose bans hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bans {
    /// The format's own.
    Official,
    /// Nobody's.
    None,
    /// A list's instead of the format's.
    List,
    /// Of one format only: the same as for the others.
    Table,
}

/// One chair.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chair {
    /// Who has it.
    pub who: Who,
    /// The name the host's words call them by, as it is written there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<String>,
    /// Their team, from 1; 0 without one.
    #[serde(default)]
    pub team: u8,
    /// Whether the seat is fixed.
    #[serde(default)]
    pub fixed: bool,
    /// Whether they are ready.
    #[serde(default)]
    pub ready: bool,
    /// Whether a deck is chosen.
    #[serde(default)]
    pub deck: bool,
    /// The house AI's level, by its position in `levels`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// A starting life of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life: Option<u16>,
    /// How many permanents it starts with.
    #[serde(default)]
    pub cards: u8,
}

/// Who has a chair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    /// Nobody.
    Nobody,
    /// The host, whose words they are.
    Host,
    /// Another person.
    Person,
    /// The house AI.
    HouseAi,
    /// A language model.
    Model,
}

/// What is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameKind {
    /// Commander, 40 life.
    Commander,
    /// A plain game, 20 life.
    Duel,
    /// Decks of every format at one table.
    Mixed,
    /// Two teams of two with shared turns and life.
    TwoHeadedGiant,
}

/// The answer: what is to change, 1 to [`MAX_STEPS`] steps.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steps {
    /// The steps.
    pub steps: Vec<Step>,
}

/// One change. A seat number is always the chair in the picture and means who
/// or what is on it there, also where another step seats them elsewhere.
/// Numbers above the picture's are the chairs a `chairs` step adds.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// Who sits where: for each chair the seat they have now. Everybody keeps
    /// their team.
    Seating {
        /// Every chair once.
        order: Vec<u8>,
    },
    /// The players of the teams by turns around the table.
    SpreadTeams {},
    /// Who plays for which team.
    Teams {
        /// One for each chair, 0 without a team.
        teams: Vec<u8>,
    },
    /// Hold people to their seats, or let them move again.
    Fix {
        /// Which.
        seats: Vec<u8>,
        /// Hold or let go.
        fixed: bool,
    },
    /// The number of chairs, 2 to [`MAX_CHAIRS`].
    Chairs {
        /// It.
        count: u8,
    },
    /// The room's rules; what is absent stays.
    Rules {
        /// What is played.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        game: Option<GameKind>,
        /// Starting life.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        life: Option<u16>,
        /// Free mulligans.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mulligans: Option<u8>,
        /// Endless loops.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        loops: Option<TableLoops>,
    },
    /// What some chairs start with beside the room's rules.
    Start {
        /// Which.
        seats: Vec<u8>,
        /// Their own starting life.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        life: Option<u16>,
        /// One of each basic land.
        #[serde(default)]
        lands: bool,
        /// More permanents by their English names, one for each copy.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cards: Vec<String>,
    },
    /// Some chairs start as the room's rules say and with nothing more.
    ClearStart {
        /// Which.
        seats: Vec<u8>,
    },
    /// Some chairs start as another one does.
    CopyStart {
        /// Which.
        seats: Vec<u8>,
        /// The other one.
        from: u8,
    },
    /// The room's name, out of the host's words.
    Name {
        /// It.
        name: String,
    },
    /// A team's name, out of the host's words, or its number again.
    TeamName {
        /// Which team, from 1.
        team: u8,
        /// It.
        #[serde(default)]
        name: Option<String>,
    },
    /// The formats the room admits by name from then on, all of them: also
    /// those that stay.
    Formats {
        /// Numbers in the picture's `formats`, from 1, at most
        /// [`MAX_FORMATS`]. None: the host's deck decides, or a mixed table
        /// takes every format.
        formats: Vec<u8>,
    },
    /// Whose bans hold, for one format or for every format without bans of its
    /// own. Whether the room admits that format, and whether the list is one
    /// for it, is not held here: the client judges both by the room as it then
    /// is, and shows the reason.
    BanList {
        /// Whose. [`Bans::Table`] only for one format.
        by: Bans,
        /// The list's number in the picture's `ban_lists`, from 1; with
        /// [`Bans::List`] and only there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        list: Option<u8>,
        /// The format's number in the picture's `formats`, from 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<u8>,
    },
    /// Whether a deck that breaks the formats or the bans is turned away.
    KeepRules {
        /// Turned away, or only warned about.
        must: bool,
    },
    /// The house AI on some chairs, or its level there.
    House {
        /// Which.
        seats: Vec<u8>,
        /// The level's number in the picture's `levels`, from 1.
        #[serde(default)]
        level: Option<u8>,
    },
    /// A language model the gateway offers on a chair.
    Model {
        /// Which chair.
        seat: u8,
        /// Its number in the picture's `models`, from 1.
        #[serde(default)]
        model: Option<u8>,
    },
    /// Nobody on some chairs that an AI has, so that people can sit down.
    Open {
        /// Which.
        seats: Vec<u8>,
    },
    /// Send a seated person out of the room, asked for in words that name
    /// them ([`StepsAsk::asks_to_remove`]). One step for each person. Their
    /// chair is empty for the other steps of the answer, whatever the order.
    RemovePlayer {
        /// Whose chair.
        seat: u8,
    },
    /// The decks of chairs nobody plays, or the host's own. Several are a
    /// draw at the start; none at all is what an AI plays by itself.
    Decks {
        /// Which chairs.
        seats: Vec<u8>,
        /// Numbers in the picture's `decks`, from 1.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        named: Vec<u8>,
        /// How many decks that fit the room the client picks besides.
        #[serde(default)]
        fitting: u8,
    },
    /// Give the room to another person.
    Host {
        /// Who.
        seat: u8,
    },
    /// Copy the invitation, for the host to send.
    Invite {},
    /// The host's own readiness, asked for in words.
    Ready {
        /// Ready or not.
        ready: bool,
    },
    /// Start the game, asked for in words.
    Begin {},
    /// Part of the words no step expresses.
    Cannot {
        /// What it asks for.
        what: Cannot,
    },
}

/// What a room's assistant does not do. The client says why, in its own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cannot {
    /// Send a seated person away, or take their chair, where the words do not
    /// plainly say so of that very person. Central puts it for a step it
    /// takes out.
    RemovePlayer,
    /// Choose another person's deck.
    PlayerDeck,
    /// Rename a person.
    PlayerName,
    /// Say that another person is ready.
    PlayerReady,
    /// Set, change, read or remove the password.
    Password,
    /// Change the clock.
    Clock,
    /// Let people watch, or not.
    Spectators,
    /// Choose a starting card's printing or its counters.
    CardDetails,
    /// Seat a model the host runs, or a companion program.
    OwnModel,
    /// Leave or close the room.
    Leave,
    /// No change of the room can be made out.
    Unclear,
    /// Start the game, or be ready, where the words do not plainly say so.
    /// Central puts it for a step it takes out.
    Start,
    /// Choose formats, one format's bans or whether decks are held to them,
    /// where the game server is too old for it. Central puts it for a step it
    /// takes out.
    TableRules,
    /// Anything else.
    #[serde(other)]
    Other,
}

/// A name in one spelling: models write other quotes, spaces and case than
/// the words they read.
fn folded(text: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| match c {
            '’' | '‘' | 'ʼ' | '`' | '´' => '\'',
            '“' | '”' | '„' | '«' | '»' => '"',
            c => c,
        })
        .collect();
    let plain = plain.to_lowercase();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `name` is shaped as cards are called: up to 14 words of letters,
/// digits and the marks in their names, each with a capital letter but the
/// small words between them, of which no three stand in a row. Every English
/// card name up to December 2026 is, and a sentence is not.
fn card_shaped(name: &str) -> bool {
    let mark = |c: char| ",'’‘-—./!?:;&+\"“”_®꞉".contains(c);
    let small = |word: &str| {
        !word
            .chars()
            .any(|c| c.is_uppercase() || c.is_numeric() || c == '_')
            && word.chars().any(char::is_alphabetic)
    };
    let words: Vec<&str> = name.split(' ').collect();
    // An address is no name: two letters or more on both sides of a point.
    let pieces: Vec<&str> = name.split('.').collect();
    let two = |chars: &mut dyn Iterator<Item = char>| {
        chars.take(2).filter(|c| c.is_alphanumeric()).count() == 2
    };
    let dotted = pieces
        .windows(2)
        .any(|near| two(&mut near[0].chars().rev()) && two(&mut near[1].chars()));
    !dotted
        && words.len() <= 14
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || mark(c))
        && words
            .iter()
            .filter(|word| small(word))
            .all(|word| SMALL_WORDS.contains(&word.trim_matches(mark)))
        && !words
            .windows(3)
            .any(|three| three.iter().all(|word| small(word)))
}

/// What stands small in card names.
const SMALL_WORDS: &[&str] = &[
    "a", "a.m", "an", "and", "as", "at", "but", "by", "da", "de", "del", "der", "du", "en", "for",
    "from", "in", "into", "la", "le", "nor", "o", "of", "off", "on", "or", "out", "over", "per",
    "sheet", "than", "the", "to", "up", "upon", "van", "von", "vs", "with", "yae", "yn",
];

/// Holds the card names of all `steps` together to one bound.
fn cards_fit<'a>(steps: impl Iterator<Item = &'a Step>) -> Result<(), Fault> {
    let all = steps.map(Step::card_chars).sum::<usize>();
    if all > MAX_STEPS_CARD_CHARS {
        return Err(Fault::List("cards"));
    }
    Ok(())
}

fn number(
    value: u8,
    range: std::ops::RangeInclusive<u8>,
    field: &'static str,
) -> Result<(), Fault> {
    if range.contains(&value) {
        Ok(())
    } else {
        Err(Fault::Range(field))
    }
}

fn life(value: Option<u16>) -> Result<(), Fault> {
    if value.is_none_or(|life| (1..=999).contains(&life)) {
        Ok(())
    } else {
        Err(Fault::Range("life"))
    }
}

fn mulligans(value: Option<u8>) -> Result<(), Fault> {
    value.map_or(Ok(()), |count| number(count, 0..=7, "mulligans"))
}

impl StepsAsk {
    /// Every sentence of the host's this ask holds.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.earlier
            .iter()
            .flat_map(|earlier| earlier.prompts.iter().map(String::as_str))
            .chain(std::iter::once(self.prompt.as_str()))
    }

    /// Whether the words ask to start the game: the new ones, or the earlier
    /// ones where a start proposed for them still stands.
    #[must_use]
    pub fn asks_to_begin(&self) -> bool {
        self.asks(wish::begin, |step| matches!(step, Step::Begin {}))
    }

    /// Whether the words speak of being ready, in the same way.
    #[must_use]
    pub fn asks_for_ready(&self) -> bool {
        self.asks(wish::ready, |step| matches!(step, Step::Ready { .. }))
    }

    /// Whether the words send away the very person on `seat`
    /// ([`Self::sends_away`]).
    #[must_use]
    pub fn asks_to_remove(&self, seat: u8) -> bool {
        self.sends_away().contains(&seat)
    }

    /// The seats of everybody the words send away, by the name in the picture
    /// or the seat's number: the new ones, or the earlier ones where a removal
    /// proposed for this seat still stands and the new ones do not say that
    /// they stay. Not whether a person sits there ([`Step::misplaced`]).
    #[must_use]
    pub fn sends_away(&self) -> Vec<u8> {
        let mut seats = away::sent(&self.prompt, &self.room);
        if let Some(earlier) = &self.earlier {
            let open = earlier.steps.iter().filter(|past| past.fate == Fate::Open);
            let mut open = freed(open.map(|past| &past.step));
            open.sort_unstable();
            open.dedup();
            open.retain(|seat| {
                !seats.contains(seat) && !away::kept(&self.prompt, &self.room, *seat)
            });
            if !open.is_empty() {
                let said = |words: &String| away::sent(words, &self.room);
                let said: Vec<u8> = earlier.prompts.iter().flat_map(said).collect();
                seats.extend(open.into_iter().filter(|seat| said.contains(seat)));
            }
        }
        seats
    }

    fn asks(&self, wish: fn(&str) -> bool, of: impl Fn(&Step) -> bool) -> bool {
        let wish = |words: &str| wish(&self.unnamed(words));
        wish(&self.prompt)
            || self.earlier.as_ref().is_some_and(|earlier| {
                let open = |past: &Past| past.fate == Fate::Open && of(&past.step);
                earlier.steps.iter().any(open) && earlier.prompts.iter().any(|words| wish(words))
            })
    }

    /// `words` with an "x" for every name in the picture that is more than one
    /// word: what a list, a deck or a person is called is no request ("use the
    /// list Rules and start"). One word alone stays, since "start" may be what
    /// the host means.
    fn unnamed(&self, words: &str) -> String {
        let room = &self.room;
        let people = room.chairs.iter().filter_map(|chair| chair.called.as_ref());
        let things = [&room.decks, &room.ban_lists, &room.models];
        let names = people.chain(things.into_iter().flatten());
        let mut names: Vec<&String> = names
            .filter(|name| !name.chars().all(char::is_alphanumeric))
            .collect();
        names.sort_by_key(|name| Reverse(name.len()));
        names.into_iter().fold(words.to_owned(), |words, name| {
            words.replace(name.as_str(), "x")
        })
    }

    /// Whether `name` is in the host's words, in whatever case and quotes.
    #[must_use]
    pub fn says(&self, name: &str) -> bool {
        let name = folded(name);
        self.words().any(|words| folded(words).contains(&name))
    }

    /// Whether `name` may be a starting card's: one the host wrote, or one
    /// shaped as cards are called.
    #[must_use]
    pub fn knows_card(&self, name: &str) -> bool {
        unlinked(Some(name), MAX_START_CARD_CHARS, "card").is_ok()
            && (self.says(name) || card_shaped(name))
    }

    /// Takes out of the earlier proposal what no longer stands beside the
    /// words and the room: what named a sentence that is no longer told, and
    /// what is over the bounds. A client calls it before it sends.
    pub fn trim(&mut self) {
        let Some(mut earlier) = self.earlier.take() else {
            return;
        };
        let steps = std::mem::take(&mut earlier.steps);
        self.earlier = Some(earlier);
        let told = Told::of(&steps, self);
        let mut chars = 0;
        let mut kept: Vec<Past> = steps
            .into_iter()
            .filter(|past| {
                chars += past.step.card_chars();
                chars <= MAX_STEPS_CARD_CHARS && self.stands(&past.step, &told)
            })
            .take(MAX_STEPS)
            .collect();
        // What went may have added or freed the chair another one is about.
        let told = Told::of(&kept, self);
        kept.retain(|past| self.stands(&past.step, &told));
        if let Some(earlier) = &mut self.earlier {
            earlier.steps = kept;
        }
    }

    /// Whether an earlier step still has its words.
    fn stands(&self, step: &Step, told: &Told) -> bool {
        let said = |wish: fn(&str) -> bool| self.words().any(|words| wish(&self.unnamed(words)));
        step.check(self, &told.whole).is_ok()
            && match step {
                Step::Begin {} => said(wish::begin),
                Step::Ready { .. } => said(wish::ready),
                Step::RemovePlayer { seat } => told.sent.contains(seat),
                _ => true,
            }
    }

    /// A name is only ever what the host wrote.
    fn written(&self, name: &str) -> Result<(), Fault> {
        line(name, MAX_NAME_CHARS, "name")?;
        if self.words().any(|words| words.contains(name)) {
            Ok(())
        } else {
            Err(Fault::Line("name"))
        }
    }

    /// A new name is the host's own words too.
    fn said(&self, name: &str) -> Result<(), Fault> {
        unlinked(Some(name), MAX_NAME_CHARS, "name")?;
        if self.says(name) {
            Ok(())
        } else {
            Err(Fault::Line("name"))
        }
    }

    /// The permanents of one step: few enough, and each called as a card is.
    fn deals(&self, cards: &[String], lands: bool) -> Result<(), Fault> {
        if cards.len() + usize::from(lands) * 5 > MAX_START_CARDS {
            return Err(Fault::List("cards"));
        }
        if !cards.iter().all(|name| self.knows_card(name)) {
            return Err(Fault::Line("card"));
        }
        Ok(())
    }

    pub(super) fn check(&self) -> Result<(), Fault> {
        line(&self.prompt, MAX_PROMPT_CHARS, "prompt")?;
        if let Some(earlier) = &self.earlier {
            if !(1..=MAX_EARLIER).contains(&earlier.prompts.len()) {
                return Err(Fault::List("earlier"));
            }
            for prompt in &earlier.prompts {
                line(prompt, MAX_PROMPT_CHARS, "prompt")?;
            }
        }
        self.room.check(self)?;
        if let Some(earlier) = &self.earlier {
            if earlier.steps.len() > MAX_STEPS {
                return Err(Fault::List("earlier"));
            }
            // A step the host took apart stands here in its parts, so only
            // each of them is held, not one to another. A chair counts as
            // freed whatever became of its removal: the proposal was whole
            // when it was made, and no answer gets a chair from here.
            cards_fit(earlier.steps.iter().map(|past| &past.step))?;
            let told = Told::of(&earlier.steps, self);
            if !earlier
                .steps
                .iter()
                .all(|past| self.stands(&past.step, &told))
            {
                return Err(Fault::List("earlier"));
            }
        }
        Ok(())
    }
}

impl Picture {
    /// How many chairs it has.
    #[must_use]
    pub fn seats(&self) -> u8 {
        u8::try_from(self.chairs.len()).unwrap_or(u8::MAX)
    }

    fn check(&self, ask: &StepsAsk) -> Result<(), Fault> {
        number(self.seats(), 2..=MAX_CHAIRS, "chairs")?;
        life(Some(self.life))?;
        mulligans(Some(self.mulligans))?;
        keys(&self.levels, MAX_CHOICES, "levels")?;
        keys(&self.formats, MAX_KNOWN_FORMATS, "formats")?;
        self.rules.check(self)?;
        for list in [&self.decks, &self.ban_lists, &self.models] {
            if list.len() > MAX_NAMED {
                return Err(Fault::List("named"));
            }
            for name in list {
                ask.written(name)?;
            }
        }
        if self.chairs.iter().filter(|c| c.who == Who::Host).count() > 1 {
            return Err(Fault::List("host"));
        }
        for chair in &self.chairs {
            if let Some(called) = &chair.called {
                ask.written(called)?;
            }
            number(chair.team, 0..=MAX_CHAIRS, "team")?;
            life(chair.life)?;
            if usize::from(chair.cards) > MAX_START_CARDS {
                return Err(Fault::Range("cards"));
            }
            if chair
                .level
                .is_some_and(|level| usize::from(level) >= self.levels.len())
            {
                return Err(Fault::Range("level"));
            }
        }
        Ok(())
    }
}

impl Terms {
    fn check(&self, room: &Picture) -> Result<(), Fault> {
        let formats: Vec<u8> = self.admitted.iter().map(|one| one.format).collect();
        admits(&formats, room)?;
        if self.by == Bans::Table {
            return Err(Fault::Range("ban_list"));
        }
        let whole = std::iter::once((self.by, self.list));
        let each = self.admitted.iter().map(|one| (one.by, one.list));
        whole.chain(each).try_for_each(|(by, list)| {
            if list.is_some() && by != Bans::List {
                return Err(Fault::Range("ban_list"));
            }
            named(list, &room.ban_lists, "ban_list")
        })
    }
}

impl Steps {
    pub(super) fn check(&self, ask: &StepsAsk) -> Result<(), Fault> {
        if self.steps.is_empty() || self.steps.len() > MAX_STEPS {
            return Err(Fault::List("steps"));
        }
        hold(self.steps.iter(), ask)
    }
}

/// What all steps of a proposal make of the room, for each of them to be held
/// to.
struct Whole {
    /// How many chairs there are once they are done.
    count: u8,
    /// Whose persons they send away.
    freed: Vec<u8>,
}

impl Whole {
    fn of<'a>(steps: impl Iterator<Item = &'a Step> + Clone, ask: &StepsAsk) -> Self {
        let count = steps.clone().find_map(|step| match step {
            Step::Chairs { count } => Some(*count),
            _ => None,
        });
        Self {
            count: count.unwrap_or_else(|| ask.room.seats()),
            freed: freed(steps),
        }
    }
}

/// An earlier proposal, and whom any of the words send away.
struct Told {
    whole: Whole,
    sent: Vec<u8>,
}

impl Told {
    fn of(steps: &[Past], ask: &StepsAsk) -> Self {
        let whole = Whole::of(steps.iter().map(|past| &past.step), ask);
        let sent = if whole.freed.is_empty() {
            Vec::new()
        } else {
            let sent = |words| away::sent(words, &ask.room);
            ask.words().flat_map(sent).collect()
        };
        Self { whole, sent }
    }
}

/// The seats whose person `steps` send away. Their chairs count as empty for
/// the other steps of the same answer ([`Step::misplaced`]).
#[must_use]
pub fn freed<'a>(steps: impl IntoIterator<Item = &'a Step>) -> Vec<u8> {
    let steps = steps.into_iter();
    steps
        .filter_map(|step| match step {
            Step::RemovePlayer { seat } => Some(*seat),
            _ => None,
        })
        .collect()
}

/// Holds `steps` to the picture and the words of `ask`, and to each other:
/// what the whole room has once is proposed once, a person is sent away once,
/// and a chair gets no more than it holds from all of them together. Two steps
/// may otherwise be about one chair ("everybody a land, Mira 50 life"); what
/// comes of them the client works out and shows.
fn hold<'a>(steps: impl Iterator<Item = &'a Step> + Clone, ask: &StepsAsk) -> Result<(), Fault> {
    let whole = Whole::of(steps.clone(), ask);
    cards_fit(steps.clone())?;
    distinct(&whole.freed, MAX_CHAIRS, "seats")?;
    let sent = if whole.freed.is_empty() {
        Vec::new()
    } else {
        ask.sends_away()
    };
    let mut once = Vec::new();
    let mut given = [(0, 0); MAX_CHAIRS as usize + 1];
    for step in steps {
        step.check(ask, &whole)?;
        match step {
            Step::Begin {} if !ask.asks_to_begin() => return Err(Fault::Range("start")),
            Step::Ready { .. } if !ask.asks_for_ready() => return Err(Fault::Range("ready")),
            Step::RemovePlayer { seat } if !sent.contains(seat) => {
                return Err(Fault::Range("remove_player"));
            }
            _ => {}
        }
        if let Some(kind) = step.once() {
            if once.contains(&kind) {
                return Err(Fault::List("steps"));
            }
            once.push(kind);
        }
        let (to, cards, decks) = step.gives();
        for seat in to {
            let Some(all) = given.get_mut(usize::from(*seat)) else {
                return Err(Fault::List("seats"));
            };
            all.0 += cards;
            all.1 += decks;
            if all.0 > MAX_START_CARDS || all.1 > usize::from(MAX_CHAIR_DECKS) {
                return Err(Fault::List("seats"));
            }
        }
    }
    Ok(())
}

/// Numbers from 1 to `most`, each at most once.
fn distinct(list: &[u8], most: u8, field: &'static str) -> Result<(), Fault> {
    for (at, value) in list.iter().enumerate() {
        number(*value, 1..=most, field)?;
        if list[..at].contains(value) {
            return Err(Fault::List(field));
        }
    }
    Ok(())
}

/// An entry for every chair of the picture, or for every chair there is
/// after the steps; those it leaves out stay as they are.
fn of_everybody(list: &[u8], room: &Picture, count: u8) -> Result<(), Fault> {
    if list.len() == room.chairs.len() || list.len() == usize::from(count) {
        Ok(())
    } else {
        Err(Fault::List("seats"))
    }
}

/// Fixed words of the client's: small letters, digits and "-".
fn keys(list: &[String], most: usize, field: &'static str) -> Result<(), Fault> {
    if list.len() > most {
        return Err(Fault::List(field));
    }
    let key = |word: &String| {
        (1..=MAX_CHOICE_CHARS).contains(&word.len())
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    if list.iter().all(key) {
        Ok(())
    } else {
        Err(Fault::Line(field))
    }
}

/// Formats a room admits by name: those the picture knows, each once.
fn admits(formats: &[u8], room: &Picture) -> Result<(), Fault> {
    if formats.len() > MAX_FORMATS {
        return Err(Fault::List("formats"));
    }
    let known = u8::try_from(room.formats.len()).unwrap_or(u8::MAX);
    distinct(formats, known, "formats")
}

/// A place in a list of the picture's, from 1, or none.
fn named(at: Option<u8>, list: &[String], field: &'static str) -> Result<(), Fault> {
    at.map_or(Ok(()), |at| {
        number(at, 1..=u8::try_from(list.len()).unwrap_or(u8::MAX), field)
    })
}

impl Step {
    /// What the whole room has once, so that two steps cannot fight over it;
    /// bans it has once for each format, and once for all others (0).
    fn once(&self) -> Option<(&'static str, u8)> {
        let what = match self {
            Self::Seating { .. } | Self::SpreadTeams {} => "seating",
            Self::Teams { .. } => "teams",
            Self::Chairs { .. } => "chairs",
            Self::Rules { .. } => "rules",
            Self::Name { .. } => "name",
            Self::Formats { .. } => "formats",
            Self::BanList { format, .. } => return Some(("ban_list", format.unwrap_or(0))),
            Self::KeepRules { .. } => "keep_rules",
            Self::Host { .. } => "host",
            Self::Invite {} => "invite",
            Self::Ready { .. } => "ready",
            Self::Begin {} => "begin",
            _ => return None,
        };
        Some((what, 0))
    }

    /// Whether it says more of which decks the room takes than its game server
    /// knows ([`Terms::full`]): an older one takes one list for all decks, or
    /// none, and nothing else of [`Self::Formats`], [`Self::BanList`] and
    /// [`Self::KeepRules`].
    #[must_use]
    pub fn unknown_to(&self, room: &Picture) -> bool {
        !room.rules.full
            && match self {
                Self::Formats { .. } | Self::KeepRules { .. } => true,
                Self::BanList { by, format, .. } => {
                    format.is_some() || !matches!(by, Bans::List | Bans::None)
                }
                _ => false,
            }
    }

    /// The bounds of the steps about which decks the room takes.
    fn terms(&self, room: &Picture) -> Result<(), Fault> {
        if self.unknown_to(room) {
            return Err(Fault::Range("rules"));
        }
        match self {
            Self::Formats { formats } => admits(formats, room),
            Self::BanList { by, list, format } => {
                if list.is_some() != (*by == Bans::List) || *by == Bans::Table && format.is_none() {
                    return Err(Fault::Range("ban_list"));
                }
                named(*list, &room.ban_lists, "ban_list")?;
                named(*format, &room.formats, "format")
            }
            _ => Ok(()),
        }
    }

    /// The seats it names that belong to somebody it is not for. `freed` are
    /// the persons' chairs the same answer empties ([`freed`]).
    pub fn misplaced<'a>(
        &'a self,
        room: &'a Picture,
        freed: &'a [u8],
    ) -> impl Iterator<Item = u8> + 'a {
        let seats: &[u8] = match self {
            Self::House { seats, .. } | Self::Open { seats } | Self::Decks { seats, .. } => seats,
            Self::Model { seat, .. } | Self::Host { seat } | Self::RemovePlayer { seat } => {
                std::slice::from_ref(seat)
            }
            _ => &[],
        };
        seats.iter().copied().filter(|seat| {
            // A chair the steps add has nobody yet.
            let chair = seat
                .checked_sub(1)
                .and_then(|at| room.chairs.get(usize::from(at)));
            let who = chair.map_or(Who::Nobody, |chair| chair.who);
            let gone = who == Who::Person && freed.contains(seat);
            match self {
                Self::RemovePlayer { .. } => who != Who::Person,
                Self::Host { .. } => who != Who::Person || gone,
                _ if gone => false,
                Self::Decks { .. } => who == Who::Person,
                _ => matches!(who, Who::Person | Who::Host),
            }
        })
    }

    /// How many characters of card names it holds.
    fn card_chars(&self) -> usize {
        match self {
            Self::Start { cards, .. } => cards.iter().map(|name| name.chars().count()).sum(),
            _ => 0,
        }
    }

    /// The chairs it gives permanents or decks to, and how many of each.
    fn gives(&self) -> (&[u8], usize, usize) {
        match self {
            Self::Start {
                seats,
                lands,
                cards,
                ..
            } => (seats, cards.len() + usize::from(*lands) * 5, 0),
            Self::Decks {
                seats,
                named,
                fitting,
            } => (seats, 0, named.len() + usize::from(*fitting)),
            _ => (&[], 0, 0),
        }
    }

    /// Its own bounds, and who has the chairs in the picture: a person's chair
    /// is not given to an AI unless they are sent away, their deck is theirs,
    /// and only a person becomes the host. What else fits the room the client
    /// works out, which knows it as it is by then, and shows with the reason.
    fn check(&self, ask: &StepsAsk, all: &Whole) -> Result<(), Fault> {
        let room = &ask.room;
        // The seats it may name: those of the picture, and those added.
        let seats = all.count.max(room.seats());
        let whole = |list: &[u8]| of_everybody(list, room, all.count);
        let some = |list: &[u8]| {
            if list.is_empty() {
                return Err(Fault::List("seats"));
            }
            distinct(list, seats, "seats")
        };
        if self.misplaced(room, &all.freed).next().is_some() {
            return Err(Fault::Range("who"));
        }
        match self {
            Self::Seating { order } => {
                whole(order)?;
                distinct(order, u8::try_from(order.len()).unwrap_or(0), "seats")
            }
            // The last two only where the words say so ([`hold`]), and so for
            // the removal below.
            Self::SpreadTeams {}
            | Self::Invite {}
            | Self::Cannot { .. }
            | Self::Ready { .. }
            | Self::Begin {} => Ok(()),
            Self::Teams { teams } => {
                whole(teams)?;
                teams
                    .iter()
                    .try_for_each(|t| number(*t, 0..=MAX_CHAIRS, "team"))
            }
            Self::Fix { seats, .. } | Self::ClearStart { seats } | Self::Open { seats } => {
                some(seats)
            }
            Self::Chairs { count } => number(*count, 2..=MAX_CHAIRS, "chairs"),
            Self::Rules {
                game,
                life: start,
                mulligans: free,
                loops,
            } => {
                if game.is_none() && start.is_none() && free.is_none() && loops.is_none() {
                    return Err(Fault::List("rules"));
                }
                life(*start)?;
                mulligans(*free)
            }
            Self::Start {
                seats: list,
                life: start,
                lands,
                cards,
            } => {
                some(list)?;
                life(*start)?;
                if start.is_none() && !lands && cards.is_empty() {
                    return Err(Fault::List("cards"));
                }
                ask.deals(cards, *lands)
            }
            Self::CopyStart { seats: list, from } => {
                some(list)?;
                number(*from, 1..=seats, "seat")?;
                if list.contains(from) {
                    return Err(Fault::List("seats"));
                }
                Ok(())
            }
            Self::Name { name } => ask.said(name),
            Self::TeamName { team, name } => {
                number(*team, 1..=MAX_CHAIRS, "team")?;
                name.as_deref().map_or(Ok(()), |name| ask.said(name))
            }
            Self::Formats { .. } | Self::BanList { .. } | Self::KeepRules { .. } => {
                self.terms(room)
            }
            Self::House { seats, level } => {
                some(seats)?;
                named(*level, &room.levels, "level")
            }
            Self::Model { seat, model } => {
                number(*seat, 1..=seats, "seat")?;
                named(*model, &room.models, "model")
            }
            Self::Decks {
                seats,
                named: decks,
                fitting,
            } => {
                some(seats)?;
                distinct(
                    decks,
                    u8::try_from(room.decks.len()).unwrap_or(u8::MAX),
                    "decks",
                )?;
                if decks.len() + usize::from(*fitting) > usize::from(MAX_CHAIR_DECKS) {
                    return Err(Fault::List("decks"));
                }
                Ok(())
            }
            Self::Host { seat } | Self::RemovePlayer { seat } => number(*seat, 1..=seats, "seat"),
        }
    }
}

#[cfg(test)]
mod tests;
