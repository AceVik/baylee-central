//! Optional account answers. No private answer implements Debug.
use crate::admin::{AdminAccount, countries::Tally};
use serde::{Deserialize, Serialize};

/// The only sources a visitor can select.
pub const SOURCES: [&str; 14] = [
    "youtube",
    "twitch",
    "search",
    "reddit",
    "discord",
    "tiktok",
    "instagram",
    "x",
    "friend",
    "forum",
    "news",
    "github",
    "event",
    "other",
];

/// A language tag small enough for an account. No lists, weights or wildcards.
#[must_use]
pub fn language(tag: &str) -> bool {
    let mut parts = tag.split('-');
    tag.len() <= 16
        && parts.next().is_some_and(|s| {
            (1..=8).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphabetic())
        })
        && parts.all(|s| (1..=8).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric()))
}

/// A campaign word, never a URL.
#[must_use]
pub fn campaign(word: &str) -> bool {
    (1..=32).contains(&word.len())
        && word
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Only canonical DNS names. Exclude IP literals, credentials, ports and paths.
#[must_use]
pub fn host(name: &str) -> bool {
    name.len() <= 253
        && name.contains('.')
        && name.split('.').all(|s| {
            (1..=63).contains(&s.len())
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
        && matches!(url::Host::parse(name), Ok(url::Host::Domain(d)) if d==name)
}

/// Outcome of checking an optional date against today's UTC date.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Age {
    /// Accepted.
    Valid,
    /// Malformed or out of range.
    Invalid,
    /// Fewer than thirteen birthdays.
    TooYoung,
}

/// Validate an ISO civil date and compare completed birthdays.
#[must_use]
pub fn age(date: &str, today: &str) -> Age {
    use crate::profile::{MIN_BIRTH_AGE_YEARS, is_at_least_age, parse_iso_date};
    let (Ok(birth), Ok(now)) = (parse_iso_date(date), parse_iso_date(today)) else {
        return Age::Invalid;
    };
    if date != date.trim() || birth > now {
        Age::Invalid
    } else if is_at_least_age(birth, now, MIN_BIRTH_AGE_YEARS) {
        Age::Valid
    } else {
        Age::TooYoung
    }
}

/// Voluntary answers, replaced together. Empty answers withdraw consent.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answers {
    /// Chosen discovery channel.
    pub source: Option<String>,
    /// One line of plain text.
    pub words: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Civil date in YYYY-MM-DD form, for the account holder and one account's page alone.
    pub birth: Option<String>,
}

impl Answers {
    /// Reject controls before trimming. Return a refusal without echoing any input.
    pub fn check(&mut self, today: &str) -> Age {
        if self
            .source
            .as_deref()
            .is_some_and(|s| !SOURCES.contains(&s))
        {
            return Age::Invalid;
        }
        if let Some(words) = self.words.take() {
            if words
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
                || words.trim().chars().count() > 120
            {
                return Age::Invalid;
            }
            // A keyboard may add direction marks nobody typed: they go, the answer stays.
            let words: String = words
                .chars()
                .filter(|c| !crate::reports::invisible(*c))
                .collect();
            self.words = (!words.trim().is_empty()).then(|| words.trim().to_owned());
        }
        self.birth
            .as_deref()
            .map_or(Age::Valid, |date| age(date, today))
    }
}

/// From the first page and the registration page, without persistent storage.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visit {
    /// Language of the registration form.
    pub page_language: Option<String>,
    /// DNS name alone.
    pub referring_host: Option<String>,
    /// First page’s campaign word.
    pub campaign: Option<String>,
    /// Current voluntary answers.
    pub answers: Answers,
}

/// Reported by the installed game. The system and machine are closed sets.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientInfo {
    /// Language tag.
    pub language: String,
    /// Operating system family.
    pub system: String,
    /// Device class.
    pub machine: String,
    /// Game release.
    pub version: String,
}

impl ClientInfo {
    /// Whether this report uses only supported values and a bounded version.
    #[must_use]
    pub fn valid(&self) -> bool {
        language(&self.language)
            && matches!(
                self.system.as_str(),
                "linux" | "windows" | "macos" | "android" | "ios" | "other"
            )
            && matches!(
                self.machine.as_str(),
                "desktop" | "phone" | "tablet" | "console" | "other"
            )
            && self.version.len() <= 32
            && self
                .version
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_digit)
            && self
                .version
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'+'))
    }
}

/// One account only.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Details {
    /// Registration page and answers.
    pub visit: Visit,
    /// Registration surface.
    pub registered_by: Option<String>,
    /// Country at registration.
    pub country: Option<String>,
    /// First requested language at registration.
    pub browser_language: Option<String>,
    /// Country at the latest password sign-in.
    pub last_country: Option<String>,
    /// Latest sign-in surface.
    pub signed_in_by: Option<String>,
    /// First observed sign-in, Unix seconds.
    pub first_sign_in: Option<i64>,
    /// Latest client report.
    pub client: Option<ClientInfo>,
    /// Active UTC dates, oldest first.
    pub days: Vec<String>,
}

/// Ordering with a stable id tie breaker.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    /// Latest creation first.
    #[default]
    Newest,
    /// Earliest creation first.
    Oldest,
    /// Alphabetical display names.
    Name,
    /// Most recent sign-in first.
    Recent,
}

/// Account list criteria. No free answer or date of birth.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    /// Account name or tag.
    pub query: Option<String>,
    /// Country at registration.
    pub country: Option<String>,
    /// Language tag.
    pub language: Option<String>,
    /// Chosen discovery channel.
    pub source: Option<String>,
    /// Registration surface.
    pub registered_by: Option<String>,
    /// Seen within this many UTC days.
    pub active: Option<u16>,
    /// No later day observed since registration.
    pub never_returned: bool,
    /// Only administrators.
    pub admin: bool,
    /// Only active Ranked bars when filtering, current bar state in results.
    pub barred: bool,
    /// List order.
    pub sort: Sort,
    /// Rows to skip.
    pub offset: u32,
}

/// The closed list and CSV projection.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    /// Standard administrator row.
    pub account: AdminAccount,
    /// Country at registration.
    pub country: Option<String>,
    /// Language tag.
    pub language: Option<String>,
    /// Chosen discovery channel.
    pub source: Option<String>,
    /// Registration surface.
    pub registered_by: Option<String>,
    /// Most recent active UTC date.
    pub last_active: Option<String>,
    /// Only active Ranked bars when filtering, current bar state in results.
    pub barred: bool,
}

/// A registration breakdown, cohort or milestone.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// Breakdown or milestone.
    pub dimension: String,
    /// Grouping key, absent for unknown.
    pub value: Option<String>,
    /// People, suppressed below five.
    pub count: Tally,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn birthdays() {
        for bad in [
            "1900-02-29",
            "1899-12-31",
            "2014-04-31",
            "2027-03-02",
            "0000-00-00",
            "202a-02-03",
            "2014-2-03",
        ] {
            assert_eq!(age(bad, "2027-03-01"), Age::Invalid);
        }
        assert_eq!(age("2000-02-29", "2013-02-28"), Age::TooYoung);
        assert_eq!(age("2000-02-29", "2013-03-01"), Age::Valid);
        assert_eq!(age("2014-03-01", "2027-03-01"), Age::Valid);
        assert_eq!(age("2014-03-02", "2027-03-01"), Age::TooYoung);
    }
    #[test]
    fn bounded_answers() {
        for invalid in ["\na", "b\u{2028}c", "a\t", "z\u{0}", &"字".repeat(121)] {
            let mut a = Answers {
                words: Some(invalid.into()),
                ..Answers::default()
            };
            assert_eq!(a.check("2027-01-01"), Age::Invalid);
        }
        let mut a = Answers {
            words: Some("  <a>  ".into()),
            ..Answers::default()
        };
        assert_eq!(a.check("2027-01-01"), Age::Valid);
        assert_eq!(a.words.as_deref(), Some("<a>"));
        for (given, kept) in [
            ("a\u{202E}b\u{200F} ", Some("ab")),
            ("\u{2067} \u{FEFF}", None),
        ] {
            a.words = Some(given.into());
            assert_eq!(a.check("2027-01-01"), Age::Valid);
            assert_eq!(a.words.as_deref(), kept);
        }
        assert!(host("example.test") && campaign("a-1") && language("zh-Hant-TW"));
        for bad in [
            "https://example.test",
            "example.test/a",
            "x@example.test",
            "example.test:80",
            "127.1",
            "127.0.0.1",
            "a.test?q",
        ] {
            assert!(!host(bad));
        }
        for bad in ["", "de,en", "en;", "*", "e--a", "aaaaaaaa-bbbbbbbb"] {
            assert!(!language(bad));
        }
    }
}
