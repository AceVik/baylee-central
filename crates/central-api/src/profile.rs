//! Display names and tags: what other players see of an account, drawn as
//! the Baylee client draws them (`Alice#0007`; `docs/accounts/web-accounts.md`
//! §"Display name and tag"). The name is not unique; the tag is, and it never
//! changes once an account holds it, because chat on a gateway is keyed by it.
use crate::Error;
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// The lowest tag a registered account draws. Accounts moved from the
/// official gateway keep that gateway's tags, which stay below it (its
/// highest was 13 on 23.10.2026, and it makes no local accounts once bound
/// to Central). Migration 000011 draws from the same floor.
pub const REGISTERED_TAG_FLOOR: u32 = 0x1000;

/// The highest tag: a gateway keeps tags in a signed 32-bit column.
pub const MAX_TAG: u32 = 0x7fff_ffff;

/// Names a person may not choose, compared without case, `_` and `-`
/// ([`reserved`]). A name carried from the official gateway is kept as it is.
pub const RESERVED_NAMES: [&str; 8] = [
    "admin",
    "administrator",
    "baylee",
    "central",
    "moderator",
    "official",
    "support",
    "system",
];

/// The gateway's rule exactly (Baylee `crates/baylee-gateway/src/auth.rs`
/// `valid_display_name`): 3 to 16 ASCII letters and digits, with `_` and `-`
/// only between them; case is kept. Migration 000011's CHECK holds the same
/// rule, and both repositories test the same table of cases.
#[must_use]
pub fn valid_display_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let plain = |b: Option<&u8>| b.is_some_and(u8::is_ascii_alphanumeric);
    (3..=16).contains(&bytes.len())
        && plain(bytes.first())
        && plain(bytes.last())
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
}

/// Whether `name` is one of [`RESERVED_NAMES`], read without case, `_` and `-`.
#[must_use]
pub fn reserved(name: &str) -> bool {
    let plain: String = name
        .chars()
        .filter(|c| *c != '_' && *c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    RESERVED_NAMES.contains(&plain.as_str())
}

/// The prefixes that say a name is an AI player's, read without case
/// (`docs/play/ai-matches.md` section 6). No person may choose them; an AI may
/// carry one and need not ([`ai_name`]).
pub const AI_PREFIXES: [&str; 2] = ["ki-", "ai-"];

/// Whether `name` begins with an AI prefix, read as [`reserved`] reads a
/// name: without case, and `_` as `-`, so that `KI_Bot` does not pass for
/// an AI on a page that shows only the name.
#[must_use]
pub fn ai_prefixed(name: &str) -> bool {
    AI_PREFIXES.iter().any(|prefix| {
        name.get(..prefix.len()).is_some_and(|start| {
            start
                .bytes()
                .map(|byte| {
                    if byte == b'_' {
                        b'-'
                    } else {
                        byte.to_ascii_lowercase()
                    }
                })
                .eq(prefix.bytes())
        })
    })
}

/// A name an administrator may give an AI player: [`valid_display_name`]
/// and not [`reserved`]. It need not say that it is an AI's (owner,
/// 04.12.2026): the badge beside the name says so wherever the name stands
/// (`docs/play/ai-matches.md` section 6). The prefixes of [`AI_PREFIXES`] stay
/// an AI's alone, so a name that carries one is still no person's.
#[must_use]
pub fn ai_name(name: &str) -> bool {
    valid_display_name(name) && !reserved(name)
}

/// A name a person may choose: [`valid_display_name`], not [`reserved`] and
/// without an AI prefix.
#[must_use]
pub fn choosable(name: &str) -> bool {
    valid_display_name(name) && !reserved(name) && !ai_prefixed(name)
}

/// A tag is positive and fits a gateway's column.
#[must_use]
pub const fn valid_tag(tag: u32) -> bool {
    tag >= 1 && tag <= MAX_TAG
}

/// A tag as a player reads it: lowercase hex, at least four digits, as
/// Baylee's `handle.rs` draws it (`7` is `0007`, `0x10000` is `10000`).
#[must_use]
pub fn tag_text(tag: u32) -> String {
    format!("{tag:04x}")
}

/// The whole handle, `Alice#0007`.
#[must_use]
pub fn handle(name: &str, tag: u32) -> String {
    format!("{name}#{}", tag_text(tag))
}

/// Parse a full public handle (`Name#tag`, case-insensitive hex tag of 4–8
/// digits matching canonical formatting).
///
/// # Errors
/// `Rejected` when the name or tag shape is invalid.
pub fn parse_handle(value: &str) -> Result<(&str, u32), Error> {
    let (name, tag) = value.rsplit_once('#').ok_or(Error::Rejected)?;
    if !valid_display_name(name)
        || !(4..=8).contains(&tag.len())
        || !tag.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(Error::Rejected);
    }
    let parsed = u32::from_str_radix(tag, 16).map_err(|_| Error::Rejected)?;
    if !valid_tag(parsed) || tag_text(parsed).len() != tag.len() {
        return Err(Error::Rejected);
    }
    Ok((name, parsed))
}

/// Parse a public handle exactly as [`handle`] writes it.
///
/// # Errors
/// Rejects malformed handles and noncanonical tag spelling.
pub fn parse_canonical_handle(value: &str) -> Result<(&str, u32), Error> {
    let (name, tag) = parse_handle(value)?;
    if handle(name, tag) != value {
        return Err(Error::Rejected);
    }
    Ok((name, tag))
}

/// Maximum length of an optional first or last name in Unicode scalar values.
pub const MAX_PERSON_NAME: usize = 80;
/// Minimum required age in years when supplying a birth date: the age from
/// which an account may be opened (owner, 25.11.2026), as the terms, the
/// registration and the database say.
pub const MIN_BIRTH_AGE_YEARS: i32 = 13;

/// Validate an optional personal name (`first_name` or `last_name`): trimmed,
/// blank treated as `None`, at most [`MAX_PERSON_NAME`] characters and free of
/// control or directional formatting characters.
///
/// # Errors
/// `Rejected` for overlong text or forbidden formatting/control characters.
pub fn validate_person_name(value: Option<&str>) -> Result<Option<String>, Error> {
    let Some(raw) = value else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_PERSON_NAME
        || trimmed.len() > MAX_PERSON_NAME * 4
        || !trimmed.chars().all(crate::gateway::shown_char)
    {
        return Err(Error::Rejected);
    }
    Ok(Some(trimmed.to_owned()))
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Number of days in `month` (1..=12) of `year`.
#[must_use]
pub const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parse an ISO calendar date (`YYYY-MM-DD`) and check Gregorian month lengths,
/// rejecting dates before 1900-01-01. Does not check minimum age on its own
/// (`is_at_least_age`).
///
/// # Errors
/// `Rejected` for malformed syntax or impossible calendar dates.
pub fn parse_iso_date(value: &str) -> Result<(i32, u8, u8), Error> {
    let trimmed = value.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err(Error::Rejected);
    }
    let year: i32 = trimmed[..4].parse().map_err(|_| Error::Rejected)?;
    let month: u8 = trimmed[5..7].parse().map_err(|_| Error::Rejected)?;
    let day: u8 = trimmed[8..10].parse().map_err(|_| Error::Rejected)?;
    if !(1900..=2100).contains(&year) || !(1..=12).contains(&month) {
        return Err(Error::Rejected);
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        return Err(Error::Rejected);
    }
    Ok((year, month, day))
}

/// Whether `birth` `(year, month, day)` is at least `min_years` old relative to
/// `today` `(year, month, day)`. Handles leap-day birthdays (`02-29` turns older on `02-28`/`03-01` by calendar comparison `month/day`).
#[must_use]
pub const fn is_at_least_age(birth: (i32, u8, u8), today: (i32, u8, u8), min_years: i32) -> bool {
    let cutoff_year = today.0 - min_years;
    if birth.0 < cutoff_year {
        return true;
    }
    if birth.0 > cutoff_year {
        return false;
    }
    birth.1 < today.1 || (birth.1 == today.1 && birth.2 <= today.2)
}

/// Validate an optional ISO `YYYY-MM-DD` birth date against `today`
/// (enforcing at least [`MIN_BIRTH_AGE_YEARS`] years old).
///
/// # Errors
/// `Rejected` for invalid syntax/date or age under [`MIN_BIRTH_AGE_YEARS`].
pub fn validate_birth_date(
    value: Option<&str>,
    today: (i32, u8, u8),
) -> Result<Option<String>, Error> {
    let Some(raw) = value else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed = parse_iso_date(trimmed)?;
    if !is_at_least_age(parsed, today, MIN_BIRTH_AGE_YEARS) {
        return Err(Error::Rejected);
    }
    Ok(Some(format!(
        "{:04}-{:02}-{:02}",
        parsed.0, parsed.1, parsed.2
    )))
}

/// Convert Unix seconds to UTC `(year, month, day)` using Howard Hinnant's
/// civil-from-days algorithm (zero external crate dependencies).
#[must_use]
pub fn utc_date_from_unix_secs(secs: i64) -> (i32, u8, u8) {
    let days = secs.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    let year = i32::try_from(year).unwrap_or(if year < 0 { i32::MIN } else { i32::MAX });
    (
        year,
        u8::try_from(m).unwrap_or(1),
        u8::try_from(d).unwrap_or(1),
    )
}

/// Optional personal profile details and public profile toggle for the account
/// owner (`docs/accounts/web-accounts.md`). Personal fields are private and never public.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileDetails {
    /// Optional given name (owner-only).
    pub first_name: Option<String>,
    /// Optional family name (owner-only).
    pub last_name: Option<String>,
    /// Optional ISO `YYYY-MM-DD` birth date (owner-only).
    pub birth_date: Option<String>,
    /// Whether `/{lang}/player/{Name}-{tag}` is publicly accessible.
    pub public_profile: bool,
}

/// Picture metadata for a public player profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicPicture {
    /// Random 16-byte picture key (`/api/v1/pictures/{key}`).
    pub key: crate::picture::PictureKey,
    /// Whether `{key}.sequence.avif` is available.
    pub moving: bool,
}

/// Clients accepting newer social badges opt in on profile reads. Older
/// clients reject an entire profile when they see an unfamiliar badge kind.
pub const BADGES_HEADER: &str = "x-baylee-badges";
/// Version 2 adds the Bughunter counter to the original Recruiter track.
pub const BADGES_VERSION: &str = "2";

/// Ranked and permanent badge showcase shared by overview and public profiles.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicBadges {
    /// Active ranked season metadata, if any.
    pub ranked_season: Option<crate::ranked::Season>,
    /// Standings in the active season across formats and tracks.
    pub ranked_standings: Vec<crate::ranked::Standing>,
    /// Historical/peak ranked awards.
    pub ranked_awards: Vec<crate::ranked::Award>,
    /// Highest current-season player rank.
    pub best_rank: Option<crate::ranked::Rank>,
    /// Daily/Weekly/Tactician challenge badges.
    pub challenge_badges: Vec<crate::challenges::Badge>,
    /// Legacy 5-floor Tower badges.
    pub tower_badges: Vec<crate::tower::Badge>,
    /// Tower Echoes permanent badges.
    pub echoes_badges: Vec<crate::tower_awards::Badge>,
    /// Permanent social/referral achievements (such as Recruiter).
    #[serde(default)]
    pub social_badges: Vec<crate::social::SocialBadge>,
}

/// Public player showcase served at `/{lang}/player/{Name}-{tag}` when opted in
/// (enabled by default). Never contains `username`, email, private details or presence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicProfile {
    /// Public display name.
    pub display_name: String,
    /// Immutable positive discriminator.
    pub tag: u32,
    /// Uploaded profile picture metadata, if any.
    pub picture: Option<PublicPicture>,
    /// Ranked standings and permanent badges.
    pub badges: PublicBadges,
    /// The AI badge of an AI account; protocol 3 only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<crate::ranked::ai::AiBadge>,
}

/// The range a registered account's tag is drawn from first, and each one
/// after it: `[f, 16f - 1]` from `floor`, sixteen times wider each time, the
/// last ending at [`MAX_TAG`]. From [`REGISTERED_TAG_FLOOR`] these are the
/// tags of four hex digits, then of five, and so on. Empty for a floor of 0
/// or above [`MAX_TAG`].
#[must_use]
pub fn tag_ranges(floor: u32) -> Vec<RangeInclusive<u32>> {
    let mut ranges = Vec::new();
    let mut low = u64::from(floor);
    while low >= 1 && low <= u64::from(MAX_TAG) {
        let high = (low * 16 - 1).min(u64::from(MAX_TAG));
        // Both ends are at most MAX_TAG here.
        ranges.push(u32::try_from(low).unwrap_or(MAX_TAG)..=u32::try_from(high).unwrap_or(MAX_TAG));
        low = high + 1;
    }
    ranges
}

/// A tag drawn uniformly from `range` with operating-system randomness.
/// Tags are public, so this hides only how many accounts exist.
///
/// # Errors
/// `Rejected` for an empty range; `Unavailable` when randomness is.
pub fn draw_tag(range: &RangeInclusive<u32>) -> Result<u32, Error> {
    let (low, high) = (*range.start(), *range.end());
    if low > high {
        return Err(Error::Rejected);
    }
    let span = u64::from(high - low) + 1;
    // Rejection sampling: no value of the range is likelier than another.
    let limit = (1u64 << 32) - (1u64 << 32) % span;
    loop {
        let mut bytes = [0; 4];
        getrandom::fill(&mut bytes).map_err(|_| Error::Unavailable)?;
        let value = u64::from(u32::from_le_bytes(bytes));
        if value < limit {
            // `value % span` is below `span`, so the sum is at most `high`.
            return u32::try_from(u64::from(low) + value % span).map_err(|_| Error::Rejected);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gateway's table of cases (Baylee `auth.rs`, `display_name_validation`),
    /// which Baylee's tests hold against this function too.
    const NAMES: [(&str, bool); 13] = [
        ("Alice", true),
        ("player_one-99", true),
        ("ab", false),
        ("has space", false),
        ("emoji🎉", false),
        ("sixteen_chars_yz", true),
        ("seventeen_chars_x", false),
        ("alice@example.com", false),
        ("Alice#af03", false),
        ("_Alice", false),
        ("Alice-", false),
        ("abc", true),
        ("a_-b", true),
    ];

    /// The age the terms, the registration and the database name (owner, 25.11.2026).
    #[test]
    fn a_birth_date_is_taken_from_the_thirteenth_birthday_on() {
        let today = (2027, 1, 2);
        for (birth, taken) in [
            ("2014-01-02", true),
            ("2014-01-03", false),
            ("2013-12-31", true),
            ("2027-01-02", false),
        ] {
            let read = validate_birth_date(Some(birth), today);
            assert_eq!(read.is_ok(), taken, "{birth}");
        }
    }

    #[test]
    fn a_display_name_keeps_the_gateways_rule() {
        for (name, valid) in NAMES {
            assert_eq!(valid_display_name(name), valid, "{name}");
        }
        // Case is kept, and every ASCII letter and digit counts.
        assert!(valid_display_name("ZZ9"));
        assert!(valid_display_name("0-9"));
        // Non-ASCII letters are no letters here, even at sixteen bytes or fewer.
        assert!(!valid_display_name("Zoë"));
        assert!(!valid_display_name("Ǆab"));
        assert!(!valid_display_name(""));
        assert!(!valid_display_name("-"));
        assert!(!valid_display_name("abc\n"));
    }

    #[test]
    fn reserved_names_are_read_without_case_underscores_and_hyphens() {
        for name in [
            "admin",
            "Admin",
            "ADMINISTRATOR",
            "Bay-lee",
            "b_a_y_l_e_e",
            "Central",
            "moder-ator",
            "Official",
            "SUPPORT",
            "sys_tem",
        ] {
            assert!(reserved(name), "{name}");
            assert!(!choosable(name), "{name}");
        }
        for name in ["admins", "Admin1", "Baylee2", "centrally", "Alice"] {
            assert!(!reserved(name), "{name}");
            assert!(choosable(name), "{name}");
        }
        assert!(
            !choosable("_admin"),
            "a malformed name is not choosable either"
        );
    }

    /// People cannot take a name that reads as an AI's, with either
    /// separator and in any case; an AI's own name may begin with a prefix
    /// and need not, and is never a reserved one.
    #[test]
    fn ai_prefixes_are_reserved_from_people() {
        for name in ["KI-Bot", "ki-bot", "KI_Bot", "ki_Haus", "AI-Bot", "Ai_Bot"] {
            assert!(ai_prefixed(name), "{name}");
            assert!(!choosable(name), "{name}");
        }
        for name in ["Kiwi", "Aimee", "KIBot", "Bot-KI", "Ki"] {
            assert!(!ai_prefixed(name), "{name}");
        }
        for name in [
            "KI-Haus-Expert",
            "KI_Haus-Expert",
            "AI-Haus-Expert",
            "Haus-Expert",
            "Astra",
        ] {
            assert!(ai_name(name), "{name}");
        }
        for name in [
            "Admin",
            "sys-tem",
            "Ki",
            "KI-",
            "KI Haus",
            "KI-DeepSeek-Flash",
        ] {
            assert!(!ai_name(name), "{name}");
        }
    }

    #[test]
    fn a_tag_reads_as_the_client_draws_it() {
        assert_eq!(tag_text(7), "0007");
        assert_eq!(tag_text(0x3fa2), "3fa2");
        assert_eq!(tag_text(0xffff), "ffff");
        assert_eq!(tag_text(0x10000), "10000");
        assert_eq!(tag_text(MAX_TAG), "7fffffff");
        assert_eq!(handle("Alice", 7), "Alice#0007");
        assert!(!valid_tag(0));
        assert!(valid_tag(1));
        assert!(valid_tag(MAX_TAG));
        assert!(!valid_tag(MAX_TAG + 1));
    }

    #[test]
    fn registered_tags_widen_by_a_hex_digit_at_a_time() {
        let ranges = tag_ranges(REGISTERED_TAG_FLOOR);
        assert_eq!(ranges[0], 0x1000..=0xffff);
        assert_eq!(ranges[1], 0x1_0000..=0xf_ffff);
        assert_eq!(ranges.last(), Some(&(0x1000_0000..=MAX_TAG)));
        assert_eq!(ranges.len(), 5);
        for pair in ranges.windows(2) {
            assert_eq!(*pair[0].end() + 1, *pair[1].start());
        }
        assert_eq!(tag_ranges(1)[..2], [1..=15, 16..=255]);
        assert_eq!(tag_ranges(0x2000)[0], 0x2000..=0x1_ffff);
        assert_eq!(tag_ranges(0).len(), 0);
        assert_eq!(tag_ranges(MAX_TAG + 1).len(), 0);
        let last = tag_ranges(MAX_TAG);
        assert_eq!((last.len(), last.first()), (1, Some(&(MAX_TAG..=MAX_TAG))));
    }

    #[test]
    fn a_draw_stays_in_its_range() {
        for range in [
            1..=1,
            1..=2,
            0x1000..=0xffff,
            MAX_TAG - 3..=MAX_TAG,
            0..=u32::MAX,
        ] {
            for _ in 0..64 {
                assert!(range.contains(&draw_tag(&range).unwrap()), "{range:?}");
            }
        }
        let mut seen = [false; 4];
        for _ in 0..256 {
            seen[usize::try_from(draw_tag(&(10..=13)).unwrap() - 10).unwrap()] = true;
        }
        assert!(
            seen.iter().all(|s| *s),
            "every tag of a small range is drawn"
        );
        assert_eq!(draw_tag(&RangeInclusive::new(5, 4)), Err(Error::Rejected));
    }
}
