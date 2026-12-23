//! A waiting room's changes (`docs/assistant.md` §"Changes in a waiting
//! room"): what the model is told of the room, and its answer read as the
//! closed list of steps of [`central_api::assistant::steps`].
//!
//! The room is numbers. A name is in it only where the host wrote that name
//! in the very words the model reads ([`StepsAsk`]'s check), so what players
//! call themselves, their decks or their tables never arrives here.

use crate::prompt::Fence;
use central_api::assistant::steps::{
    Bans, Cannot, Fate, MAX_CHAIR_DECKS, MAX_START_CARDS, MAX_STEPS, Picture, Step, Steps,
    StepsAsk, freed,
};
use serde_json::{Map, Value, json};
use std::fmt::Write as _;

const SYSTEM: &str = r#"You turn the words of the host of a waiting room in Baylee, a client for Magic: The Gathering, into changes of that room. Answer with exactly one JSON object and nothing else, of this shape: {"steps": [<steps>]}. You change nothing yourself: the host sees every step and accepts or refuses it.

The room is given in numbers. "seat" is a chair's number, from 1, around the table. "who" is nobody, host (the person whose words you read: I, me), person, house_ai or model (a language model). "called" is how the words name whoever has that chair; use it to find them. "team" 0 is no team.
"formats" are all formats there are. "admitted" are those whose decks the room takes by name now; without it the host's deck decides, or in a mixed room every format may come. "bans", and "by" at an admitted format, say whose bans hold, as in ban_list below; a list without a number is one the words do not name. With "one_list_only" only ban_list with by list or none and without format works. "strict" says whether a deck that breaks formats or bans is turned away (true) or only warned about (false).
A seat number in a step always is the number in that data and means who has that chair there, even if another step seats them elsewhere. A list with an entry for each seat has one for every seat of that data, also for chairs another step takes away.

The steps, each one of these shapes; leave out what is marked optional unless the words ask for it:
- {"do": "spread_teams"}: the players of the teams sit by turns around the table: first player of team 1, first of team 2, second of team 1, second of team 2 and so on. Use it whenever teammates shall be spread evenly, alternate or not sit side by side.
- {"do": "seating", "order": [<number>, ...]}: who sits where. One entry for each chair in order: the seat its new occupant has now. Swapping seats 1 and 3 of four is [3, 2, 1, 4]. Everybody keeps their team.
- {"do": "teams", "teams": [<team>, ...]}: one entry for each seat in order, 0 for no team. Give every seat, also those that stay. Who sits where does not change.
- {"do": "fix", "seats": [<seats>], "fixed": true or false}: hold people to their seats, or let them move.
- {"do": "chairs", "count": <2 to 8>}: how many chairs the room has. Chairs it adds have the numbers after the last one, and other steps may name them.
- {"do": "rules", "game": "commander", "duel", "mixed" or "two_headed_giant", "life": <1 to 999>, "mulligans": <free mulligans, 0 to 7>, "loops": "off", "break" or "draw"}: all optional, at least one. commander starts at 40 life, duel at 20, mixed takes decks of every format, two_headed_giant is two teams of two with 30 shared life. Give life only if the words name a number. loops is only for endless loops: off, break (run once, then stop) or draw (the game is a draw).
- {"do": "start", "seats": [<seats>], "life": <1 to 999>, "lands": true, "cards": ["<English card name>"]}: what some players start with beside the rules: their own life, one of each basic land, permanents by name, one entry for each copy. Life, lands and cards are optional, at least one.
- {"do": "clear_start", "seats": [<seats>]}: they start as the rules say.
- {"do": "copy_start", "seats": [<seats>], "from": <seat>}: they start as another one does.
- {"do": "name", "name": "<the room's new name as the words write it>"}
- {"do": "team_name", "team": <team>, "name": "<as the words write it>" or null for its number}
- {"do": "formats", "formats": [<numbers in formats>]}: all formats the room takes by name from then on, up to 8, also those that stay. [] is none by name. "Everything allowed" is rules with game mixed and formats [].
- {"do": "ban_list", "by": "official", "none", "list" or "table", "list": <number in ban_lists>, "format": <number in formats>}: whose bans hold: official is each format's own, none is no bans, list is that list instead and the only one with a number in list. format is optional: the bans of that one format; without it, of every format that has none of its own. table is only for one format: as for the others. One step for each format. It does not change strict.
- {"do": "keep_rules", "must": true or false}: strict. true if the words hold decks to the formats or a list, forbid something or turn decks away, false if they say to only warn; else leave it out.
- {"do": "house", "seats": [<seats>], "level": <number in levels>}: the house AI plays there, or plays at that level. The levels go from the weakest to the strongest. level is optional.
- {"do": "model", "seat": <seat>, "model": <number in models>}: a language model plays there. model is optional.
- {"do": "open", "seats": [<seats>]}: an AI leaves, so that people can sit down.
- {"do": "remove_player", "seat": <seat>}: send that person out of the room, which cannot be undone; one step for each. Only if the words plainly say to kick, throw out or remove that very person, by their name or seat number. Other steps may use the chair as an empty one.
- {"do": "decks", "seats": [<seats>], "named": [<numbers in decks>], "fitting": <number>}: decks of AIs, or the host's own. named are decks the words name; fitting is how many more the client picks by itself out of those that fit the room. Several decks for an AI are drawn from at the start. Both are optional; neither gives an AI back what it plays by itself. The host's own chair takes exactly one.
- {"do": "host", "seat": <seat>}: give the room to that person.
- {"do": "invite"}: copy the invitation.
- {"do": "ready", "ready": true or false}: only the host's own readiness, and only if the words say so.
- {"do": "begin"}: start the game, only if the words tell you to start it.
- {"do": "cannot", "what": "<reason>"}: for each part of the words that no step expresses. The reasons: remove_player (send people away without saying who), player_deck (another person's deck), player_name (rename a person), player_ready (another person's readiness), password (anything about it), clock, spectators, card_details (a starting card's printing or counters), own_model (a model or program the host runs), table_rules (formats, bans of one format or strict with one_list_only), leave (leave or close the room), unclear (you cannot make out a change, or whom it means), other.

What holds:
- Do everything the words ask for and nothing else. Do not repeat what the room already has.
- If a name in the words belongs to no chair, or to more than one, do not guess: use cannot with unclear for that part.
- If the words name a ban list that is not in ban_lists, do not guess a number either: cannot with unclear.
- If the words only ask a question or talk about something else, answer {"steps": [{"do": "cannot", "what": "unclear"}]}.
- Every step that concerns the whole room stands at most once, ban_list once for each format; put all seats that get the same into one step.
Examples:
Four seats, teams 1, 1, 2, 2; "spread the two teams evenly" -> {"steps": [{"do": "spread_teams"}]}
Four seats, 3 and 4 nobody; "fill up with strong AIs, everyone 30 life, and kick Ben", Ben in seat 2 -> {"steps": [{"do": "house", "seats": [3, 4], "level": 4}, {"do": "rules", "life": 30}, {"do": "remove_player", "seat": 2}]}
Formats 1 modern, 2 pauper, 3 commander, modern admitted; "Pauper too, and only warn" -> {"steps": [{"do": "formats", "formats": [1, 2]}, {"do": "keep_rules", "must": false}]}
The same with River as list 1; "forbid what is on River, but Commander as usual" -> {"steps": [{"do": "ban_list", "by": "list", "list": 1}, {"do": "ban_list", "by": "official", "format": 3}, {"do": "keep_rules", "must": true}]}"#;

/// A numbered list of what the words name, as the model reads it.
fn numbered(names: &[String]) -> Value {
    names
        .iter()
        .enumerate()
        .map(|(at, name)| (format!("{}", at + 1), json!(name)))
        .collect::<Map<_, _>>()
        .into()
}

/// The room, with the numbers the steps use.
fn picture(room: &Picture) -> String {
    let mut lines = String::new();
    for (at, chair) in room.chairs.iter().enumerate() {
        let mut one = Map::new();
        one.insert("seat".into(), json!(at + 1));
        one.insert("who".into(), json!(chair.who));
        if let Some(called) = &chair.called {
            one.insert("called".into(), json!(called));
        }
        one.insert("team".into(), json!(chair.team));
        for (name, set) in [
            ("fixed", chair.fixed),
            ("ready", chair.ready),
            ("has_deck", chair.deck),
        ] {
            if set {
                one.insert(name.into(), json!(true));
            }
        }
        if let Some(level) = chair.level {
            one.insert("level".into(), json!(level + 1));
        }
        if let Some(life) = chair.life {
            one.insert("own_life".into(), json!(life));
        }
        if chair.cards > 0 {
            one.insert("starting_cards".into(), json!(chair.cards));
        }
        let _ = writeln!(lines, "{}", Value::Object(one));
    }
    let mut rest = Map::new();
    rest.insert("game".into(), json!(room.game));
    rest.insert("life".into(), json!(room.life));
    rest.insert("free_mulligans".into(), json!(room.mulligans));
    if let Some(loops) = room.loops {
        rest.insert("loops".into(), json!(loops));
    }
    let bans = |by: Bans, list: Option<u8>| {
        let mut one = Map::new();
        one.insert("by".into(), json!(by));
        if let Some(list) = list {
            one.insert("list".into(), json!(list));
        }
        one
    };
    let rules = &room.rules;
    if !rules.full {
        rest.insert("one_list_only".into(), json!(true));
    }
    if !rules.admitted.is_empty() {
        let admitted = rules.admitted.iter().map(|format| {
            let mut one = bans(format.by, format.list);
            one.insert("format".into(), json!(format.format));
            Value::Object(one)
        });
        rest.insert("admitted".into(), admitted.collect());
    }
    rest.insert("bans".into(), bans(rules.by, rules.list).into());
    rest.insert("strict".into(), json!(rules.strict));
    for (name, list) in [
        ("formats", &room.formats),
        ("levels", &room.levels),
        ("decks", &room.decks),
        ("ban_lists", &room.ban_lists),
        ("models", &room.models),
    ] {
        if !list.is_empty() {
            rest.insert(name.into(), numbered(list));
        }
    }
    let _ = write!(lines, "{}", Value::Object(rest));
    lines
}

/// Earlier sentences and what became of the steps they led to.
fn earlier(ask: &StepsAsk) -> Option<(String, String)> {
    let earlier = ask.earlier.as_ref()?;
    let steps = earlier
        .steps
        .iter()
        .map(|past| {
            let fate = match past.fate {
                Fate::Open => "proposed",
                Fate::Refused => "refused by the host",
                Fate::Impossible => "not possible in this room",
            };
            json!({"step": past.step, "fate": fate}).to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some((earlier.prompts.join("\n"), steps))
}

/// Every text that goes into the prompt, for [`Fence::fresh`].
pub(crate) fn data(ask: &StepsAsk) -> Vec<&str> {
    // Other names are parts of the words, and all else is this crate's own.
    let cards = ask.earlier.iter().flat_map(|earlier| {
        earlier.steps.iter().flat_map(|past| match &past.step {
            Step::Start { cards, .. } => cards.as_slice(),
            _ => &[],
        })
    });
    ask.words()
        .chain(
            ask.room
                .levels
                .iter()
                .chain(&ask.room.formats)
                .chain(cards)
                .map(String::as_str),
        )
        .collect()
}

/// The system prompt and the user message.
pub(crate) fn compose(ask: &StepsAsk, fence: &Fence, rule: &str) -> (String, String) {
    let mut user = format!("The room:\n{}", fence.around(&picture(&ask.room)));
    let mut system = format!(
        "{SYSTEM}\nAt most {MAX_STEPS} steps, {MAX_CHAIR_DECKS} decks for one chair and \
         {MAX_START_CARDS} starting permanents."
    );
    if let Some((words, steps)) = earlier(ask) {
        system.push_str(
            "\nThe host goes on from an earlier proposal. Answer with the whole new proposal: keep \
             the earlier steps the new words do not change, leave out what was refused unless the \
             new words ask for it again, and do not repeat what is not possible.",
        );
        let _ = write!(
            user,
            "\nThe host's earlier words:\n{}\nWhat became of the earlier proposal:\n{}",
            fence.around(&words),
            fence.around(&steps)
        );
    }
    let _ = write!(
        user,
        "\nThe host's words now:\n{}",
        fence.around(&ask.prompt)
    );
    (format!("{system}\n\n{rule}"), user)
}

/// Why the words do not carry `step`, if they do not. `sent` are the seats of
/// everybody they send away.
fn unasked(ask: &StepsAsk, sent: &[u8], step: &Step) -> Option<Cannot> {
    Some(match step {
        Step::Begin {} if !ask.asks_to_begin() => Cannot::Start,
        Step::Ready { .. } if !ask.asks_for_ready() => Cannot::Start,
        // Nobody who could be sent away has that chair.
        Step::RemovePlayer { .. } if step.misplaced(&ask.room, &[]).next().is_some() => {
            Cannot::Unclear
        }
        Step::RemovePlayer { seat } if !sent.contains(seat) => Cannot::RemovePlayer,
        _ if step.unknown_to(&ask.room) => Cannot::TableRules,
        Step::Name { name } if !ask.says(name) => Cannot::Unclear,
        Step::TeamName {
            name: Some(name), ..
        } if !ask.says(name) => Cannot::Unclear,
        Step::Start { cards, .. } if !cards.iter().all(|name| ask.knows_card(name)) => {
            Cannot::Unclear
        }
        _ => return None,
    })
}

/// The model's list, without what the words or the room do not carry: a start
/// or a removal nobody asked for, a name nobody wrote, a chair that is not a
/// step's to give away. In its place stands the reason, which the host reads,
/// and the rest stays.
pub(crate) fn read(ask: &StepsAsk, text: &str) -> Option<Steps> {
    let answer: Steps = serde_json::from_str(text).ok()?;
    if answer.steps.len() > MAX_STEPS {
        return None;
    }
    let mut why = Vec::new();
    let mut asked = answer.steps;
    let sent = if freed(&asked).is_empty() {
        Vec::new()
    } else {
        ask.sends_away()
    };
    asked.retain(|step| {
        let what = unasked(ask, &sent, step);
        why.extend(what);
        what.is_none()
    });
    // Only a removal that stands frees a chair for the other steps.
    let free = freed(&asked);
    let mut steps = Vec::with_capacity(asked.len());
    for mut step in asked {
        let not_its: Vec<u8> = step.misplaced(&ask.room, &free).collect();
        if not_its.is_empty() {
            steps.push(step);
            continue;
        }
        why.push(match &step {
            Step::Host { .. } => Cannot::Unclear,
            Step::Decks { .. } => Cannot::PlayerDeck,
            _ => Cannot::RemovePlayer,
        });
        // The other chairs of the same step are still meant.
        if let Step::House { seats, .. } | Step::Open { seats } | Step::Decks { seats, .. } =
            &mut step
        {
            seats.retain(|seat| !not_its.contains(seat));
            if !seats.is_empty() {
                steps.push(step);
            }
        }
    }
    for what in why {
        let told = |step: &Step| matches!(step, Step::Cannot { what: told } if *told == what);
        if steps.len() < MAX_STEPS && !steps.iter().any(told) {
            steps.push(Step::Cannot { what });
        }
    }
    Some(Steps { steps })
}

#[cfg(test)]
mod tests;
