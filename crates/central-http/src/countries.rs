//! Where an address is, by country, for the monthly counts of registrations
//! and password sign-ins alone (`docs/administration.md` §"Countries (18
//! December 2026)"). The table is DB-IP's "IP to Country Lite" (CC BY 4.0),
//! a CSV file the operator downloads each month and names in the service's
//! settings (`docs/operations.md` §"Countries"). It is read once, at the
//! start, into two sorted lists of ranges, and looked up by binary search;
//! without a file, or with one that cannot be read, every address is in
//! `ZZ` and the service starts all the same.
//!
//! The listener looks the country up and hands the account service its two
//! letters and nothing else: no address leaves this crate for the counts,
//! and none is logged.
use super::in_flight::Client;
use central_api::admin::countries::Country;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

/// The largest file read, in bytes: DB-IP's is about a tenth of this.
pub const MAX_BYTES: u64 = 256 * 1024 * 1024;

/// The most ranges kept, of either family.
pub const MAX_RANGES: usize = 4_000_000;

/// The columns DB-IP's format page names, taken as a first line.
const HEADER: &str = "ip_start,ip_end,country";

/// Why a file was not taken. The service starts without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// It could not be opened or read, or it is larger than [`MAX_BYTES`].
    File,
    /// A line is no `start,end,XX` of one address family with
    /// `start <= end`, on this numbered line.
    Line(usize),
    /// Two ranges overlap, the second on this numbered line.
    Overlap(usize),
    /// It holds more than [`MAX_RANGES`] ranges, or none.
    Size,
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File => f.write_str("the file cannot be read"),
            Self::Line(line) => write!(f, "line {line} is no range of one family and a country"),
            Self::Overlap(line) => write!(f, "the range on line {line} overlaps the one before"),
            Self::Size => f.write_str("the file holds no ranges, or too many"),
        }
    }
}

/// The ranges of one address family, sorted by their start, none
/// overlapping another.
struct Ranges<T> {
    starts: Vec<T>,
    ends: Vec<T>,
    countries: Vec<Country>,
}

impl<T: Copy + Ord> Ranges<T> {
    const fn new() -> Self {
        Self {
            starts: Vec::new(),
            ends: Vec::new(),
            countries: Vec::new(),
        }
    }

    fn push(&mut self, start: T, end: T, country: Country) {
        self.starts.push(start);
        self.ends.push(end);
        self.countries.push(country);
    }

    /// Sorted by start, and no range beginning before the one before it
    /// ends; `lines` says which line each range came from.
    fn sorted(mut self, lines: &[usize]) -> Result<Self, Unread> {
        let mut order: Vec<usize> = (0..self.starts.len()).collect();
        order.sort_by_key(|&i| self.starts[i]);
        let take = |values: &[T]| order.iter().map(|&i| values[i]).collect::<Vec<_>>();
        let (starts, ends) = (take(&self.starts), take(&self.ends));
        let countries = order.iter().map(|&i| self.countries[i]).collect();
        for pair in 1..starts.len() {
            if starts[pair] <= ends[pair - 1] {
                return Err(Unread::Overlap(lines[order[pair]]));
            }
        }
        self.starts = starts;
        self.ends = ends;
        self.countries = countries;
        Ok(self)
    }

    /// The country of `address`: of the last range starting at or before
    /// it, if it ends at or after it.
    fn find(&self, address: T) -> Option<Country> {
        let at = self.starts.partition_point(|&start| start <= address);
        let range = at.checked_sub(1)?;
        (self.ends[range] >= address).then(|| self.countries[range])
    }
}

/// The table of countries, empty or read from a file.
pub struct Countries {
    v4: Ranges<u32>,
    v6: Ranges<u128>,
}

impl Default for Countries {
    fn default() -> Self {
        Self::empty()
    }
}

impl Countries {
    /// No table: every address is in `ZZ`.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            v4: Ranges::new(),
            v6: Ranges::new(),
        }
    }

    /// How many ranges it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.v4.starts.len() + self.v6.starts.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The table in the file at `path`.
    ///
    /// # Errors
    /// Why it was not taken ([`Unread`]).
    pub fn read(path: &Path) -> Result<Self, Unread> {
        use std::io::Read as _;
        let file = std::fs::File::open(path).map_err(|_| Unread::File)?;
        let mut text = String::new();
        file.take(MAX_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|_| Unread::File)?;
        if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_BYTES {
            return Err(Unread::File);
        }
        Self::parse(&text)
    }

    /// The table in `text`: one range a line, `start,end,XX` (fields may
    /// stand in double quotes, as RFC 4180 allows), IPv4 and IPv6 mixed;
    /// empty lines are skipped.
    ///
    /// # Errors
    /// Why it was not taken ([`Unread`]).
    pub fn parse(text: &str) -> Result<Self, Unread> {
        let mut v4 = Ranges::new();
        let mut v6 = Ranges::new();
        let (mut v4_lines, mut v6_lines) = (Vec::new(), Vec::new());
        for (index, line) in text.lines().enumerate() {
            let number = index + 1;
            let line = line.trim_end_matches('\r');
            // an empty line, and the header the format's page names
            if line.trim().is_empty() || (number == 1 && line == HEADER) {
                continue;
            }
            if v4_lines.len() + v6_lines.len() >= MAX_RANGES {
                return Err(Unread::Size);
            }
            let (start, end, country) = fields(line).ok_or(Unread::Line(number))?;
            match (start, end) {
                (IpAddr::V4(start), IpAddr::V4(end)) if start <= end => {
                    v4.push(u32::from(start), u32::from(end), country);
                    v4_lines.push(number);
                }
                (IpAddr::V6(start), IpAddr::V6(end)) if start <= end => {
                    v6.push(u128::from(start), u128::from(end), country);
                    v6_lines.push(number);
                }
                _ => return Err(Unread::Line(number)),
            }
        }
        if v4_lines.is_empty() && v6_lines.is_empty() {
            return Err(Unread::Size);
        }
        Ok(Self {
            v4: v4.sorted(&v4_lines)?,
            v6: v6.sorted(&v6_lines)?,
        })
    }

    /// The country `address` is in; `ZZ` where no range holds it. An IPv4
    /// address written in IPv6 is looked up as IPv4.
    #[must_use]
    pub fn of(&self, address: IpAddr) -> Country {
        match address.to_canonical() {
            IpAddr::V4(address) => self.v4.find(u32::from(address)),
            IpAddr::V6(address) => self.v6.find(u128::from(address)),
        }
        .unwrap_or(Country::UNKNOWN)
    }

    /// The country of a client as the listener counts it: an IPv4 address
    /// whole, an IPv6 address by its /64 (whose country is its own).
    #[must_use]
    pub(crate) fn of_client(&self, client: Client) -> Country {
        match client {
            Client::V4(octets) => self.of(IpAddr::V4(Ipv4Addr::from(octets))),
            Client::V6(prefix) => {
                let mut octets = [0; 16];
                octets[..8].copy_from_slice(&prefix);
                self.of(IpAddr::V6(Ipv6Addr::from(octets)))
            }
        }
    }
}

/// One line's three fields: two addresses and a country, each perhaps in
/// double quotes.
fn fields(line: &str) -> Option<(IpAddr, IpAddr, Country)> {
    let mut parts = line.split(',').map(unquoted);
    let start = parts.next()?.parse().ok()?;
    let end = parts.next()?.parse().ok()?;
    let code: [u8; 2] = parts.next()?.as_bytes().try_into().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((start, end, Country::from_code(code)?))
}

/// A field without its spaces and the double quotes around it, if any.
fn unquoted(part: &str) -> &str {
    let part = part.trim();
    part.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
1.0.0.0,1.0.0.255,AU\r
\"8.8.8.0\",\"8.8.8.255\",\"US\"
5.0.0.0,5.0.0.0,DE

2001:200::,2001:200:ffff:ffff:ffff:ffff:ffff:ffff,JP
2a00:1450::,2a00:1450:ffff:ffff:ffff:ffff:ffff:ffff,IE
10.0.0.0,10.255.255.255,ZZ
";

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn code(countries: &Countries, text: &str) -> String {
        countries.of(ip(text)).as_str().to_owned()
    }

    #[test]
    fn an_address_is_in_the_range_that_holds_it_or_in_zz() {
        let countries = Countries::parse(SAMPLE).unwrap();
        assert_eq!(countries.len(), 6);
        for (address, country) in [
            ("1.0.0.0", "AU"),
            ("1.0.0.255", "AU"),
            ("1.0.1.0", "ZZ"),
            ("0.255.255.255", "ZZ"),
            ("8.8.8.8", "US"),
            ("5.0.0.0", "DE"),
            ("5.0.0.1", "ZZ"),
            ("10.1.2.3", "ZZ"),
            ("255.255.255.255", "ZZ"),
            ("::ffff:8.8.8.8", "US"),
            ("2001:200:1::5", "JP"),
            ("2001:1ff:ffff::", "ZZ"),
            ("2a00:1450:4001:80b::200e", "IE"),
            ("::1", "ZZ"),
        ] {
            assert_eq!(code(&countries, address), country, "{address}");
        }
        // a client counts an IPv6 address by its /64
        let client = Client::from(ip("2a00:1450:4001:80b::200e"));
        assert_eq!(countries.of_client(client).as_str(), "IE");
        assert_eq!(
            countries.of_client(Client::from(ip("8.8.8.1"))).as_str(),
            "US"
        );
        // no table: everything is unknown
        assert_eq!(code(&Countries::empty(), "8.8.8.8"), "ZZ");
        assert!(Countries::empty().is_empty());
    }

    #[test]
    fn the_ranges_are_found_in_any_order_of_the_file() {
        let mut lines: Vec<&str> = SAMPLE.lines().collect();
        lines.reverse();
        let reversed = lines.join("\n");
        let countries = Countries::parse(&reversed).unwrap();
        assert_eq!(code(&countries, "1.0.0.7"), "AU");
        assert_eq!(code(&countries, "2001:200::9"), "JP");
    }

    #[test]
    fn a_file_that_is_no_table_is_refused_by_its_line() {
        for (text, unread) in [
            ("1.0.0.0,1.0.0.255,AU\nnot,a,range\n", Unread::Line(2)),
            ("1.0.0.0,1.0.0.255,au\n", Unread::Line(1)),
            ("1.0.0.0,1.0.0.255,AUS\n", Unread::Line(1)),
            ("1.0.0.0,1.0.0.255\n", Unread::Line(1)),
            ("1.0.0.0,1.0.0.255,AU,x\n", Unread::Line(1)),
            ("1.0.0.9,1.0.0.1,AU\n", Unread::Line(1)),
            ("1.0.0.0,2001:200::,AU\n", Unread::Line(1)),
            ("ip_start,ip_end,country\n", Unread::Size),
            (
                "1.0.0.0,1.0.0.255,AU\nip_start,ip_end,country\n",
                Unread::Line(2),
            ),
            (
                "1.0.0.0,1.0.0.255,AU\n1.0.0.255,1.0.1.0,NZ\n",
                Unread::Overlap(2),
            ),
            ("\n\n", Unread::Size),
            ("", Unread::Size),
        ] {
            assert_eq!(Countries::parse(text).err(), Some(unread), "{text:?}");
        }
        let missing = Path::new("/nonexistent/claude-central-countries.csv");
        assert_eq!(Countries::read(missing).err(), Some(Unread::File));
    }
}
