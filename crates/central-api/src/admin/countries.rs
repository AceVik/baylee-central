//! Countries in the administration (`docs/administration.md` §"Countries
//! (18 December 2026)"): how many registrations and password sign-ins came
//! from each country in a month, counted by the country of the address a
//! request came from. Central's listener looks the country up and lets only
//! its two letters in; no address reaches the account service or the
//! database, and no count names an account. A count of one to four is never
//! answered as such ([`Tally`]), and no count is kept for a day.
use serde::{Deserialize, Serialize};

/// A country as ISO 3166-1 alpha-2 writes it, two capital letters; `ZZ`
/// where the address is in no country the lookup knows (or there is no
/// lookup).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Country([u8; 2]);

impl Country {
    /// Unknown: no country, or no lookup.
    pub const UNKNOWN: Self = Self(*b"ZZ");

    /// The country `code` names: two ASCII capital letters, nothing else.
    #[must_use]
    pub const fn from_code(code: [u8; 2]) -> Option<Self> {
        if code[0].is_ascii_uppercase() && code[1].is_ascii_uppercase() {
            Some(Self(code))
        } else {
            None
        }
    }

    /// Its two letters.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // two ASCII capitals, by construction
        std::str::from_utf8(&self.0).unwrap_or("ZZ")
    }
}

impl Default for Country {
    fn default() -> Self {
        Self::UNKNOWN
    }
}

impl TryFrom<String> for Country {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.as_bytes() {
            [a, b] => Self::from_code([*a, *b]).ok_or("not a country"),
            _ => Err("not a country"),
        }
    }
}

impl From<Country> for String {
    fn from(country: Country) -> Self {
        country.as_str().to_owned()
    }
}

/// What a country's count counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountryEvent {
    /// A new account registered on the website.
    Registration,
    /// A password sign-in, on either listener.
    SignIn,
}

impl CountryEvent {
    /// Stable storage key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Registration => "registration",
            Self::SignIn => "sign_in",
        }
    }

    /// The event a stored key names.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "registration" => Some(Self::Registration),
            "sign_in" => Some(Self::SignIn),
            _ => None,
        }
    }
}

/// The fewest a count shows as a number: below it, only that it is fewer.
pub const SHOWN_FROM: u32 = 5;

/// A count of at least one: its number from [`SHOWN_FROM`] on, and below
/// that only "fewer than five". On the wire a number, or `null` for fewer
/// than five; a number below five is refused, so none is ever answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Option<u32>", into = "Option<u32>")]
pub struct Tally(Option<u32>);

impl Tally {
    /// The tally of `count` events: fewer than five keep no number.
    #[must_use]
    pub fn of(count: u64) -> Self {
        match u32::try_from(count) {
            Ok(count) if count < SHOWN_FROM => Self(None),
            Ok(count) => Self(Some(count)),
            Err(_) => Self(Some(u32::MAX)),
        }
    }

    /// Its number, none where it is fewer than five.
    #[must_use]
    pub const fn shown(self) -> Option<u32> {
        self.0
    }
}

impl TryFrom<Option<u32>> for Tally {
    type Error = &'static str;

    fn try_from(count: Option<u32>) -> Result<Self, Self::Error> {
        match count {
            Some(count) if count < SHOWN_FROM => Err("a count below five is not shown"),
            count => Ok(Self(count)),
        }
    }
}

impl From<Tally> for Option<u32> {
    fn from(tally: Tally) -> Self {
        tally.0
    }
}

/// One month's count of one event from one country.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountryCount {
    /// The month's first day, days since 1970-01-01 (UTC).
    pub month: i64,
    /// Where from.
    pub country: Country,
    /// What.
    pub event: CountryEvent,
    /// How many.
    pub count: Tally,
}

/// How many months the counts are kept, the running one among them.
pub const MONTHS: u8 = 25;

/// The words and link DB-IP's licence (CC BY 4.0) asks of every page that
/// shows what its lookup found.
pub const ATTRIBUTION: (&str, &str) = ("IP Geolocation by DB-IP", "https://db-ip.com");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_country_is_two_capitals() {
        assert_eq!(
            Country::from_code(*b"DE").map(|c| c.as_str().to_owned()),
            Some("DE".into())
        );
        assert_eq!(Country::default(), Country::UNKNOWN);
        for bad in [*b"de", *b"D1", *b"  ", [0xc3, 0x84]] {
            assert_eq!(Country::from_code(bad), None);
        }
        assert_eq!(crate::encode(&Country::UNKNOWN).unwrap(), br#""ZZ""#);
        for bad in [r#""D""#, r#""DEU""#, r#""de""#, "7"] {
            assert!(crate::decode::<Country>(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_counts_are_asked_for_without_a_word_and_answered_by_month() {
        use crate::admin::{AdminAnswer, AdminRequest};
        let request: AdminRequest = crate::decode(br#"{"action":"countries"}"#).unwrap();
        assert!(
            matches!(request, AdminRequest::Countries) && !request.changes() && !request.fresh()
        );
        let answer = AdminAnswer::Countries {
            counts: vec![
                CountryCount {
                    month: 20_788,
                    country: Country::from_code(*b"DE").unwrap(),
                    event: CountryEvent::SignIn,
                    count: Tally::of(12),
                },
                CountryCount {
                    month: 20_788,
                    country: Country::UNKNOWN,
                    event: CountryEvent::Registration,
                    count: Tally::of(2),
                },
            ],
        };
        let text = String::from_utf8(crate::encode(&answer).unwrap()).unwrap();
        assert_eq!(
            text,
            r#"{"answer":"countries","counts":[{"month":20788,"country":"DE","event":"sign_in","count":12},{"month":20788,"country":"ZZ","event":"registration","count":null}]}"#
        );
        for bad in [
            text.replacen(r#""count":null"#, r#""count":2"#, 1),
            text.replacen(r#""count":12"#, r#""count":12,"ip":"1.2.3.4""#, 1),
            text.replacen(r#""event":"sign_in""#, r#""event":"visit""#, 1),
        ] {
            assert!(
                crate::decode::<AdminAnswer>(bad.as_bytes()).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn fewer_than_five_never_shows_its_number() {
        assert_eq!(Tally::of(1).shown(), None);
        assert_eq!(Tally::of(4).shown(), None);
        assert_eq!(Tally::of(5).shown(), Some(5));
        assert_eq!(Tally::of(u64::MAX).shown(), Some(u32::MAX));
        assert_eq!(crate::encode(&Tally::of(3)).unwrap(), b"null");
        assert_eq!(crate::encode(&Tally::of(12)).unwrap(), b"12");
        for few in ["0", "1", "4"] {
            assert!(crate::decode::<Tally>(few.as_bytes()).is_err(), "{few}");
        }
        assert_eq!(crate::decode::<Tally>(b"null").unwrap().shown(), None);
        assert_eq!(crate::decode::<Tally>(b"5").unwrap().shown(), Some(5));
    }
}
