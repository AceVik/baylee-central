//! Whether words say to send a seated person away, and whom.
//!
//! A removal is not undone, so it is only read out of a part of the sentence
//! that is such a request and nothing else: a verb for it, the person by the
//! name or the seat number the words give, and words of politeness. "Throw Ben
//! out" is one; "swap Ben and me", "remove Ben's starting life", "Ben is out of
//! town" and "kick off" are none. A sentence that says "not", "if" or "later"
//! anywhere sends nobody away, nor does one where the names may belong to
//! something else ("remove Ben and Mira's lands"). What is not read here the
//! host does by hand.
//!
//! Every name the picture knows is blanked before anything is read, so what
//! somebody is called is never taken for an order or a number.
use super::super::{MAX_CHAIRS, Picture, folded};
use std::cmp::Reverse;
use tongues::{TONGUES, Tongue};

mod tongues;

/// What stands in the words for the person on each chair.
const NAMES: [char; MAX_CHAIRS as usize] = [
    '\u{E001}', '\u{E002}', '\u{E003}', '\u{E004}', '\u{E005}', '\u{E006}', '\u{E007}', '\u{E008}',
];
/// What stands in the words for anything that is no part of a request.
const OTHER: char = '\u{FFFD}';

/// The seats of those `words` send away. Whether a person has the chair is
/// not said here.
pub(in super::super) fn sent(words: &str, room: &Picture) -> Vec<u8> {
    let all = sentences(&masked(words, room));
    let mut seats = Vec::new();
    for (at, sentence) in all.iter().enumerate() {
        // Some verbs are in several languages, and what turns the sentence
        // round is in one of them.
        let mut here = Vec::new();
        let mut doubted = false;
        for tongue in &TONGUES {
            let words = tongue.spelled(&sentence.words);
            let words = tongue.answered(&words);
            let found = tongue.requests(words, sentence.asked);
            if found.is_empty() {
                continue;
            }
            here.extend(found);
            let next = all.get(at + 1).map(|next| tongue.spelled(&next.words));
            let mut later = words.split([',', ';']).skip(1).chain(next.as_deref());
            doubted |=
                tongue.holds(tongue.doubts, words) || later.any(|part| tongue.takes_back(part));
        }
        if !doubted {
            here.retain(|seat| !sentence.repeats(*seat));
            seats.append(&mut here);
        }
    }
    seats.sort_unstable();
    seats.dedup();
    seats
}

/// Whether `words` may say that the person on `seat` stays.
pub(in super::super) fn kept(words: &str, room: &Picture, seat: u8) -> bool {
    sentences(&masked(words, room)).iter().any(|sentence| {
        TONGUES.iter().any(|tongue| {
            let words = tongue.spelled(&sentence.words);
            (tongue.holds(tongue.doubts, &words) || tongue.holds(tongue.keeps, &words))
                && tongue
                    .places(&words)
                    .filter_map(|(_, rest)| tongue.person(rest))
                    .any(|named| named.seat == seat)
        })
    })
}

/// Whether these letters are written without spaces between words.
const fn unspaced(c: char) -> bool {
    matches!(
        c,
        '\u{3005}'
            | '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
    )
}

/// Whether a word may end between the two.
fn apart(before: Option<char>, after: Option<char>) -> bool {
    match (before, after) {
        (Some(a), Some(b)) if a.is_alphanumeric() && b.is_alphanumeric() => {
            unspaced(a) || unspaced(b)
        }
        _ => true,
    }
}

/// The words in one spelling, with [`NAMES`] for the people they name and
/// [`OTHER`] for decks, ban lists, models and a name that two have.
fn masked(words: &str, room: &Picture) -> String {
    let people = room.chairs.iter().zip(NAMES);
    let people = people.filter_map(|(chair, name)| Some((chair.called.as_deref()?, name)));
    let things = [&room.decks, &room.ban_lists, &room.models];
    let things = things
        .into_iter()
        .flatten()
        .map(|name| (name.as_str(), OTHER));
    let mut names: Vec<(String, char)> = Vec::new();
    for (name, mark) in people.chain(things) {
        let name = folded(name);
        if let Some(known) = names.iter_mut().find(|(known, _)| *known == name) {
            known.1 = OTHER;
        } else if !name.is_empty() {
            names.push((name, mark));
        }
    }
    // "Big Ben" before "Ben".
    names.sort_by_key(|(name, _)| Reverse(name.len()));

    let plain = folded(words).replace(NAMES, "\u{FFFD}");
    let mut text = String::with_capacity(plain.len());
    let mut before = None;
    let mut rest = plain.as_str();
    while let Some(next) = rest.chars().next() {
        let found = names.iter().find_map(|(name, mark)| {
            let left = rest.strip_prefix(name.as_str())?;
            let whole = apart(before, name.chars().next())
                && apart(name.chars().next_back(), left.chars().next());
            whole.then_some((name, *mark, left))
        });
        if let Some((name, mark, left)) = found {
            text.push(mark);
            before = name.chars().next_back();
            rest = left;
        } else {
            text.push(next);
            before = Some(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    text
}

/// A sentence: letters, digits, [`NAMES`] and spaces, `,` where a list or a
/// wish ends, `;` where only a wish does, and [`OTHER`].
#[derive(Default)]
struct Sentence {
    words: String,
    /// Whether it ends as a question.
    asked: bool,
}

impl Sentence {
    /// Whether it says more of this person than one request does: "take Ben
    /// out and put Ben on seat 3". Not where something of theirs is named:
    /// "Ben's seat".
    fn repeats(&self, seat: u8) -> bool {
        let name = usize::from(seat).checked_sub(1);
        name.and_then(|at| NAMES.get(at)).is_some_and(|name| {
            let after = self.words.split(*name).skip(1);
            after.filter(|rest| !rest.starts_with(OTHER)).count() > 1
        })
    }
}

fn sentences(text: &str) -> Vec<Sentence> {
    let chars: Vec<char> = text.chars().collect();
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let name = |c: Option<char>| c.is_some_and(|c| NAMES.contains(&c));
    let mut all = vec![Sentence::default()];
    for (at, c) in chars.iter().copied().enumerate() {
        let before = at.checked_sub(1).map(|at| chars[at]);
        let after = chars.get(at + 1).copied();
        // "Ben's" and "Ben-Deck" are not Ben.
        let within = letter(before) && letter(after);
        let bound = (letter(before) || name(before)) && (letter(after) || name(after));
        let quoted = name(after) && !letter(before) || name(before) && !letter(after);
        let put = match c {
            '\'' if within => continue,
            '\'' | '"' | '「' | '」' | '『' | '』' if quoted => continue,
            '-' | '‐' if within => ' ',
            '\'' | '-' | '‐' | '.' if bound => OTHER,
            '¿' | '¡' => ' ',
            ',' | '，' | '、' | '-' | '–' | '—' => ',',
            ';' | '；' | '(' | ')' | '（' | '）' => ';',
            '&' | '+' => '&',
            '.' | '。' | '!' | '！' | '…' | '?' | '？' => {
                let mut said = all.iter_mut().rev();
                if let Some(last) = said.find(|one| !one.words.trim().is_empty()) {
                    last.asked |= matches!(c, '?' | '？');
                }
                all.push(Sentence::default());
                continue;
            }
            '０'..='９' => char::from_digit(u32::from(c) - u32::from('０'), 10).unwrap_or(OTHER),
            c if c.is_alphanumeric() || c == ' ' || NAMES.contains(&c) => c,
            _ => OTHER,
        };
        if let Some(last) = all.last_mut() {
            last.words.push(put);
        }
    }
    all.retain(|one| !one.words.trim().is_empty());
    all
}

/// Somebody the words name.
struct Named<'a> {
    seat: u8,
    /// By the number of their seat, or of them.
    counted: bool,
    /// By the seat alone, which could be the chair.
    chair: bool,
    /// Whether "and" stands before.
    joined: bool,
    rest: &'a str,
}

/// What stands before a number.
#[derive(Default)]
struct Nouns {
    who: bool,
    seat: bool,
    at: bool,
}

/// What may stand beside the verb and whom it is about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aside {
    /// Where to: "out", "from the table".
    Out,
    /// "Can you".
    Asks,
    /// "Please".
    Plea,
}

/// The end of a request.
struct End<'a> {
    out: bool,
    asks: bool,
    /// Whether the verb stands here and is said of things too.
    things: bool,
    rest: &'a str,
}

/// Whom a request is about, and whether it is put as a question.
struct Request {
    seats: Vec<u8>,
    asks: bool,
}

/// Where in a sentence a request begins.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    First,
    /// After a comma or "then".
    Later,
    /// After "and", which may join two names as well.
    Joined,
}

impl Tongue {
    /// The words as this language writes them.
    fn spelled(&self, words: &str) -> String {
        if self.spaced {
            words.trim().to_owned()
        } else {
            words.replace(' ', "")
        }
    }

    /// What is left of `rest` after the longest phrase of `lists` it begins
    /// with.
    fn eat<'a>(&self, lists: &[&str], rest: &'a str) -> Option<&'a str> {
        let begins = |phrase: &&str| {
            let head = rest.as_bytes().get(..phrase.len());
            !phrase.is_empty()
                && head.is_some_and(|head| {
                    let mut pairs = head.iter().zip(phrase.bytes());
                    pairs.all(|(a, b)| *a == b || (*a, b) == (b' ', b'_'))
                })
                && !(self.spaced && rest[phrase.len()..].starts_with(char::is_alphanumeric))
        };
        let phrases = lists.iter().flat_map(|list| list.split(' '));
        let longest = phrases.filter(begins).map(str::len).max()?;
        Some(rest[longest..].trim_start())
    }

    fn skip<'a>(&self, lists: &[&str], mut rest: &'a str) -> &'a str {
        while let Some(left) = self.eat(lists, rest) {
            rest = left;
        }
        rest
    }

    /// Where a word may begin: what stands before it, and from it on.
    fn places<'a>(&self, words: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
        let spaced = self.spaced;
        words
            .char_indices()
            .map(move |(at, _)| words.split_at(at))
            .filter(move |(before, rest)| {
                let within = char::is_alphanumeric;
                !(spaced && before.ends_with(within) && rest.starts_with(within))
            })
    }

    /// Whether `words` hold a phrase of `list` that is not part of a longer
    /// one which means nothing by it ("would you").
    fn holds(&self, list: &str, words: &str) -> bool {
        let mut rest = words;
        while let Some(next) = rest.chars().next() {
            let harmless = self.eat(&[self.beside, self.asks, self.then], rest);
            let found = self.eat(&[list], rest);
            if found.is_some_and(|left| harmless.is_none_or(|more| left.len() <= more.len())) {
                return true;
            }
            rest = harmless.unwrap_or_else(|| {
                let word = |c: char| self.spaced && c.is_alphanumeric();
                rest[next.len_utf8()..]
                    .trim_start_matches(word)
                    .trim_start()
            });
        }
        false
    }

    /// The words after an answer they begin with: "No, kick Ben".
    fn answered<'a>(&self, words: &'a str) -> &'a str {
        self.skip(&[self.back, self.beside], words)
            .strip_prefix([',', ';'])
            .map_or(words, str::trim_start)
    }

    /// Whether these words only take back what was said: "no, wait".
    fn takes_back(&self, words: &str) -> bool {
        self.eat(&[self.back], words.trim_start())
            .is_some_and(|left| self.end(left).is_some())
    }

    /// Everybody the requests of a sentence are about.
    fn requests(&self, words: &str, asked: bool) -> Vec<u8> {
        let mut starts = vec![(words, Start::First)];
        for (_, rest) in self.places(words) {
            if let Some(left) = rest.strip_prefix([',', ';']) {
                starts.push((left.trim_start(), Start::Later));
            } else if let Some(left) = self.eat(&[self.then], rest) {
                let and = self.eat(&[self.and], rest) == Some(left);
                starts.push((left, if and { Start::Joined } else { Start::Later }));
            }
        }
        starts
            .into_iter()
            .filter_map(|(mut rest, start)| {
                let mut asks = false;
                while let Some((what, left)) = self.plea(rest) {
                    asks |= what == Aside::Asks;
                    rest = left;
                }
                let found = self
                    .verb_first(rest)
                    .or_else(|| self.verb_last(rest, start))?;
                (!asked || asks || found.asks).then_some(found.seats)
            })
            .flatten()
            .collect()
    }

    /// "Kick Ben", "throw Ben and Mira out".
    fn verb_first(&self, rest: &str) -> Option<Request> {
        let alone = self.eat(&[self.before], rest);
        let mut left = alone.or_else(|| self.eat(&[self.opens], rest))?;
        let things = self.eat(&[self.things], rest) == Some(left);
        let mut out = alone.is_some();
        let mut asks = false;
        while let Some((what, next)) = self.aside(left) {
            out |= what == Aside::Out;
            asks |= what == Aside::Asks;
            left = next;
        }
        let mut people = self.people(left, NAMES.len());
        let mut last = people.last()?;
        let mut end = self.end(last.rest);
        if end.is_none() && !last.joined {
            // "Kick Ben, Mira is the host": Mira is none of them.
            people.pop();
            last = people.last()?;
            end = self.end(last.rest);
        }
        let end = end?;
        let things = things || end.things;
        let closed = end.rest.len() != last.rest.len();
        let comma = end.rest.starts_with(',');
        let and = self.eat(&[self.and], end.rest).is_some();
        let clear = closed || !(comma || and) || self.orders(end.rest);
        // "Remove Ben and my lands" may be about Ben's lands.
        if !(out || end.out) || things && and && !clear {
            return None;
        }
        // Later names may begin the next wish: "kick Ben and Mira and Theo
        // together get 30 life".
        let whole = clear || comma && last.joined;
        Some(Request {
            seats: about(if whole { &people } else { &people[..1] }, things),
            asks: asks || end.asks,
        })
    }

    /// "Ben rauswerfen". A list counts only where nothing stands before it:
    /// "die Karten von Theo, Ben und Mira raus" is about cards.
    fn verb_last(&self, rest: &str, start: Start) -> Option<Request> {
        let most = match start {
            _ if self.after.is_empty() => return None,
            Start::First => NAMES.len(),
            Start::Later => 1,
            Start::Joined => return None,
        };
        let people = self.people(rest, most);
        let last = people.last()?;
        if people.len() > 1 && !last.joined {
            return None;
        }
        let mut left = last.rest;
        let mut asks = false;
        let verb = loop {
            if let Some(verb) = self.eat(&[self.after], left) {
                break verb;
            }
            let (what, next) = self.aside(left)?;
            asks |= what == Aside::Asks;
            left = next;
        };
        let things = self.eat(&[self.things], left) == Some(verb);
        let end = self.end(verb)?;
        Some(Request {
            seats: about(&people, things),
            asks: asks || end.asks,
        })
    }

    fn plea<'a>(&self, rest: &'a str) -> Option<(Aside, &'a str)> {
        let asks = self.eat(&[self.asks], rest).map(|left| (Aside::Asks, left));
        asks.or_else(|| {
            self.eat(&[self.beside], rest)
                .map(|left| (Aside::Plea, left))
        })
    }

    fn aside<'a>(&self, rest: &'a str) -> Option<(Aside, &'a str)> {
        let from = self.eat(&[self.from], rest);
        let from = from.and_then(|left| self.eat(&[self.room], self.skip(&[self.the], left)));
        let out = from.or_else(|| self.eat(&[self.out], rest));
        out.map(|left| (Aside::Out, left))
            .or_else(|| self.plea(rest))
    }

    /// What closes a request, unless it goes on in the same breath.
    fn end<'a>(&self, rest: &'a str) -> Option<End<'a>> {
        let mut end = End {
            out: false,
            asks: false,
            things: false,
            rest,
        };
        while let Some((what, left)) = self.aside(end.rest) {
            end.asks |= what == Aside::Asks;
            if what == Aside::Out {
                end.out = true;
                end.things |= !self.spaced && self.eat(&[self.things], end.rest) == Some(left);
            }
            end.rest = left;
        }
        let over = end.rest.is_empty()
            || end.rest.starts_with([',', ';'])
            || self.eat(&[self.then], end.rest).is_some();
        over.then_some(end)
    }

    /// Whether the next wish begins as an order, so nobody named before is
    /// in it.
    fn orders(&self, rest: &str) -> bool {
        let rest = rest.trim_start_matches(',').trim_start();
        let orders = [self.next, self.before, self.opens];
        self.eat(&orders, self.skip(&[self.then], rest)).is_some()
    }

    /// Everybody named one after another, and nobody where that is more than
    /// `most`.
    fn people<'a>(&self, mut rest: &'a str, most: usize) -> Vec<Named<'a>> {
        let mut all: Vec<Named<'a>> = Vec::new();
        let mut joined = false;
        loop {
            // "Seats 2 and 3".
            let more = |last: &Named| {
                let (seat, rest) = self.number(rest)?;
                last.counted.then_some(Named {
                    seat,
                    counted: true,
                    chair: last.chair,
                    joined: false,
                    rest,
                })
            };
            let named = self.person(rest).or_else(|| all.last().and_then(more));
            let Some(named) = named else {
                return all;
            };
            if all.len() == most {
                return Vec::new();
            }
            rest = named.rest;
            all.push(Named { joined, ..named });
            let comma = rest.strip_prefix(',').map(str::trim_start);
            let and = self.eat(&[self.and], comma.unwrap_or(rest));
            joined = and.is_some();
            let Some(left) = and.or(comma) else {
                return all;
            };
            rest = left;
        }
    }

    /// "Ben", "the player Ben", "player 2".
    fn person<'a>(&self, rest: &'a str) -> Option<Named<'a>> {
        let (nouns, left) = self.nouns(rest);
        let named = (1..)
            .zip(NAMES)
            .find_map(|(seat, name)| Some((seat, left.strip_prefix(name)?)));
        let Some((seat, left)) = named else {
            return self.numbered(rest);
        };
        // "Ben's seat" is not Ben.
        if nouns.seat || nouns.at || self.spaced && left.starts_with(char::is_alphanumeric) {
            return None;
        }
        let mut rest = left.trim_start();
        if !self.spaced {
            rest = self.skip(&[self.the], rest);
        }
        Some(Named {
            seat,
            counted: false,
            chair: false,
            joined: false,
            rest,
        })
    }

    /// "Player 3", "the player on seat 3", "3号位的玩家". A number before what
    /// it counts ("3 players") is none.
    fn numbered<'a>(&self, rest: &'a str) -> Option<Named<'a>> {
        let (mut nouns, left) = self.nouns(rest);
        let (seat, mut rest) = self.number(left)?;
        if let Some(left) = self.eat(&[self.nth], rest) {
            nouns.seat = true;
            rest = left;
        }
        if !self.spaced && (nouns.who || nouns.seat) {
            let (more, left) = self.nouns(rest);
            nouns.who |= more.who;
            rest = left;
        }
        (nouns.who || nouns.seat).then_some(Named {
            seat,
            counted: true,
            chair: !nouns.who,
            joined: false,
            rest,
        })
    }

    fn nouns<'a>(&self, mut rest: &'a str) -> (Nouns, &'a str) {
        let mut nouns = Nouns::default();
        // As many as "the player on the seat number" and some more, so that
        // no words take long to read.
        for _ in 0..8 {
            rest = if let Some(left) = self.eat(&[self.who], rest) {
                nouns.who = true;
                left
            } else if let Some(left) = self.eat(&[self.seat], rest) {
                nouns.seat = true;
                left
            } else if let Some(left) = self.eat(&[self.the], rest) {
                left
            } else if (nouns.who || !self.spaced)
                && let Some(left) = self.eat(&[self.at], rest)
            {
                nouns.at = true;
                left
            } else {
                break;
            };
        }
        (nouns, rest)
    }

    fn number<'a>(&self, rest: &'a str) -> Option<(u8, &'a str)> {
        let end = rest.find(|c: char| !c.is_ascii_digit());
        let (digits, left) = rest.split_at(end.unwrap_or(rest.len()));
        let seat = digits.parse().ok()?;
        let whole = !(self.spaced && left.starts_with(char::is_alphanumeric));
        (whole && (1..=MAX_CHAIRS).contains(&seat)).then(|| (seat, left.trim_start()))
    }
}

/// The seats of `list`. A verb that is said of things as well means the chair
/// where it names nothing but the seat.
fn about(list: &[Named], things: bool) -> Vec<u8> {
    list.iter()
        .filter(|named| !(things && named.chair))
        .map(|named| named.seat)
        .collect()
}

#[cfg(test)]
mod tests;
