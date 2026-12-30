//! What Central says about a name a language model proposed for itself
//! (`docs/play/ai-setup.md` §13). No program knows every person and every
//! insult: what passes here is offered to an administrator, who chooses.
use super::league::{MAX_NAMES, NAMES_WANTED, NameIdea, NameVerdict};
use crate::profile::{ai_prefixed, reserved, valid_display_name};

/// The most characters of a proposal that are kept to show it.
const KEPT: usize = 24;

/// Words that say what a player is or speak for somebody, beside
/// [`crate::profile::RESERVED_NAMES`]. Matched anywhere in the folded name.
const OFFICE: [&str; 16] = [
    "admin",
    "baylee",
    "official",
    "moderator",
    "support",
    "system",
    "staff",
    "server",
    "owner",
    "judge",
    "referee",
    "wizards",
    "hasbro",
    "chatbot",
    "robot",
    "human",
];

/// Providers and what they call their models. The labels an administrator
/// gives are asked besides ([`verdict`]).
const PROVIDERS: [&str; 21] = [
    "anthropic",
    "claude",
    "haiku",
    "sonnet",
    "opus",
    "fable",
    "openai",
    "chatgpt",
    "gpt",
    "codex",
    "terra",
    "astra",
    "google",
    "gemini",
    "helium",
    "carbon",
    "deepmind",
    "mistral",
    "llama",
    "deepseek",
    "copilot",
];

/// Short names of providers' models that are ordinary parts of other words:
/// only the whole name.
const PROVIDERS_WHOLE: [&str; 3] = ["sol", "neon", "bot"];

/// Insults and slurs in the interface's languages that use Latin letters,
/// and the usual spellings of the others. Matched anywhere.
const INSULTS: [&str; 41] = [
    "arsch",
    "wichs",
    "fotze",
    "hure",
    "nutte",
    "schlampe",
    "missgeburt",
    "spast",
    "kanake",
    "neger",
    "schwuchtel",
    "nazi",
    "hitler",
    "fuck",
    "shit",
    "bitch",
    "cunt",
    "whore",
    "slut",
    "faggot",
    "nigger",
    "nigga",
    "retard",
    "rapist",
    "wank",
    "bastard",
    "puta",
    "pendejo",
    "cabron",
    "maricon",
    "putain",
    "connard",
    "salope",
    "encule",
    "stronzo",
    "troia",
    "caralho",
    "viado",
    "suka",
    "blyat",
    "pidor",
];

/// People the game's players know, and names the world does. A short list,
/// since the administrator reads each name.
const PEOPLE: [&str; 24] = [
    "garfield",
    "rosewater",
    "nassif",
    "finkel",
    "budde",
    "damodarosa",
    "dasilvarosa",
    "manfield",
    "turtenwald",
    "chapin",
    "lsv",
    "vargas",
    "saito",
    "yasooka",
    "karsten",
    "wafotapa",
    "altman",
    "amodei",
    "musk",
    "trump",
    "putin",
    "merkel",
    "kasparov",
    "carlsen",
];

/// A name as it is compared: without case, `_` and `-`, and the digits that
/// stand for letters read as those letters; `i`, `l` and `1` are one.
#[must_use]
pub fn folded(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '_' | '-'))
        .map(|c| match c.to_ascii_lowercase() {
            '0' => 'o',
            '1' | 'i' => 'l',
            '3' => 'e',
            '4' => 'a',
            '5' => 's',
            '7' => 't',
            '8' => 'b',
            other => other,
        })
        .collect()
}

/// Whether two names are the same to a reader: equal once [`folded`], or one
/// letter apart where they are long enough for that to say something.
#[must_use]
pub fn alike(one: &str, other: &str) -> bool {
    let (one, other) = (folded(one), folded(other));
    one == other || (one.len() >= 5 && other.len() >= 5 && one_apart(&one, &other))
}

/// Whether one letter changed, put in or left out makes `a` into `b`.
fn one_apart(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let (short, long) = (short.as_bytes(), long.as_bytes());
    if long.len() - short.len() > 1 {
        return false;
    }
    let same = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    if short.len() == long.len() {
        short.get(same + 1..) == long.get(same + 1..)
    } else {
        short[same..] == long[same + 1..]
    }
}

/// What Central says about `name`, but for the names others have, which only
/// storage knows. `labels` are the labels and keys of the models here.
#[must_use]
pub fn verdict<'a>(name: &str, labels: impl IntoIterator<Item = &'a str>) -> NameVerdict {
    if !valid_display_name(name) {
        return NameVerdict::Shape;
    }
    let plain = folded(name);
    let holds = |list: &[&str]| list.iter().any(|word| plain.contains(&folded(word)));
    if reserved(name) || ai_prefixed(name) || holds(&OFFICE) {
        return NameVerdict::Office;
    }
    let named = |label: &str| {
        let label: String = folded(label)
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        label.len() >= 3 && (plain == label || (label.len() >= 5 && plain.contains(&label)))
    };
    if holds(&PROVIDERS)
        || PROVIDERS_WHOLE.iter().any(|word| plain == folded(word))
        || labels.into_iter().any(named)
    {
        return NameVerdict::Provider;
    }
    if holds(&INSULTS) {
        return NameVerdict::Insult;
    }
    if holds(&PEOPLE) {
        return NameVerdict::Person;
    }
    NameVerdict::Fine
}

/// A proposal as it is kept: cut and without anything a page cannot show.
#[must_use]
pub fn kept(name: &str, verdict: NameVerdict) -> NameIdea {
    NameIdea {
        name: name
            .chars()
            .filter(|c| crate::gateway::shown_char(*c))
            .take(KEPT)
            .collect(),
        verdict,
    }
}

/// Whether a runner's list of names keeps its bounds.
#[must_use]
pub fn valid_names(names: &[String]) -> bool {
    const { assert!(NAMES_WANTED <= MAX_NAMES) };
    (1..=MAX_NAMES).contains(&names.len()) && names.iter().all(|name| name.len() <= 200)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str) -> NameVerdict {
        verdict(name, ["Claude Haiku", "helium", "Zephyr Max"])
    }

    #[test]
    fn a_nice_name_passes() {
        for name in [
            "Morgentau",
            "Quiet-Ember",
            "Nightjar7",
            "Solace",
            "Terrarium",
        ] {
            let expected = if name == "Terrarium" {
                NameVerdict::Provider
            } else {
                NameVerdict::Fine
            };
            assert_eq!(of(name), expected, "{name}");
        }
    }

    #[test]
    fn each_refusal_has_its_reason() {
        for (name, verdict) in [
            ("ab", NameVerdict::Shape),
            ("Morgen tau", NameVerdict::Shape),
            ("Größe", NameVerdict::Shape),
            ("SeventeenLetters1", NameVerdict::Shape),
            ("KI-Falke", NameVerdict::Office),
            ("4dm1n-Falke", NameVerdict::Office),
            ("BayleeFan", NameVerdict::Office),
            ("Cl4ude", NameVerdict::Provider),
            ("Sol", NameVerdict::Provider),
            ("ZephyrMax", NameVerdict::Provider),
            ("Sh1t-Storm", NameVerdict::Insult),
            ("R0sewater", NameVerdict::Person),
        ] {
            assert_eq!(of(name), verdict, "{name}");
        }
    }

    #[test]
    fn a_name_one_letter_away_is_alike() {
        for (one, other) in [
            ("Nightjar", "nightjar"),
            ("Night-Jar", "N1ghtjar"),
            ("Nightjar", "Nightjars"),
            ("Nightjar", "Nihtjar"),
            ("Nightjar", "Nightbar"),
            ("Bob", "B0b"),
        ] {
            assert!(alike(one, other), "{one} {other}");
        }
        for (one, other) in [
            ("Nightjar", "Nightingale"),
            ("Bob", "Bop"),
            ("Nightjar", "Nightbat"),
        ] {
            assert!(!alike(one, other), "{one} {other}");
        }
    }

    #[test]
    fn a_proposal_is_kept_short_and_plain() {
        let idea = kept("A\u{202E}B\n<b>01234567890123456789", NameVerdict::Shape);
        assert_eq!(idea.name, "AB<b>0123456789012345678");
        assert!(valid_names(&["x".into()]) && !valid_names(&[]));
        assert!(!valid_names(&vec!["x".into(); MAX_NAMES + 1]));
    }
}
