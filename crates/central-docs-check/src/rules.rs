//! What the style guide asks of a page (`baylee:docs/dev/style.md`), and
//! whether `docs/moved.toml` and `docs/check.toml` tell the truth.

use std::collections::BTreeSet;

use crate::finding::{Finding, Kind};
use crate::flat::Syntax;
use crate::page::{self, LineKind, Page};
use crate::path;
use crate::repository::{CONFIG, MOVED, Repository, Source, starts_with_any};

/// The longest section.
const SECTION: usize = 120;
/// What a page says before its first section.
const OPENING: [&str; 3] = ["**What this is.**", "**For**", "**In short.**"];
/// Longer than this, a page that moved away was not cut down to a pointer.
const POINTER: usize = 60;

/// The most lines a page may have.
fn limit(page: &str) -> usize {
    if path::name(page).starts_with("README.") || page.starts_with("docs/overview/") {
        150
    } else if page.starts_with("docs/guide/") {
        350
    } else {
        600
    }
}

fn finding(file: &str, line: usize, kind: Kind, what: &str, says: String) -> Finding {
    Finding {
        file: file.to_owned(),
        line,
        kind,
        what: what.to_owned(),
        says,
        repair: None,
        lines: None,
        lost: false,
    }
}

/// The advice about every page that says how things are. `led` are the pages
/// another page leads to.
pub(crate) fn pages(repository: &Repository, led: &BTreeSet<String>) -> Vec<Finding> {
    let config = &repository.config;
    let mut out = Vec::new();
    for source in &repository.sources {
        let name = &source.path;
        if source.syntax != Syntax::Markdown
            || !starts_with_any(name, &config.described)
            || starts_with_any(name, &config.undescribed)
            || repository.is_moved(name)
        {
            continue;
        }
        let Some(page) = repository.pages.get(name) else {
            continue;
        };
        out.extend(opening(source, page));
        out.extend(length(name, page));
        out.extend(dates(source));
        if !led.contains(name) {
            out.push(finding(
                name,
                1,
                Kind::Alone,
                name,
                "no other page links to it or names it".to_owned(),
            ));
        }
    }
    out
}

fn opening(source: &Source, page: &Page) -> Option<Finding> {
    // The front door sorts readers, and German pages have their own words.
    let front =
        path::name(&source.path).starts_with("README.") && path::folder(&source.path) == "docs";
    if front || source.path.ends_with(".de.md") {
        return None;
    }
    let first = page
        .headings
        .iter()
        .find(|heading| heading.level > 1)
        .map_or(page.length, |heading| heading.line - 1);
    let head: Vec<&str> = source.text.lines().take(first).collect();
    let missing: Vec<&str> = OPENING
        .into_iter()
        .filter(|words| !head.iter().any(|line| line.contains(words)))
        .collect();
    (!missing.is_empty()).then(|| {
        finding(
            &source.path,
            1,
            Kind::Opening,
            &source.path,
            format!("does not begin with {}", missing.join(", ")),
        )
    })
}

fn length(name: &str, page: &Page) -> Vec<Finding> {
    let mut out = Vec::new();
    let most = limit(name);
    if page.length * 10 >= most * 9 {
        let over = if page.length > most {
            "over"
        } else {
            "close to"
        };
        out.push(finding(
            name,
            1,
            Kind::Length,
            name,
            format!("has {} lines, {over} its limit of {most}", page.length),
        ));
    }
    let ends = page
        .headings
        .iter()
        .skip(1)
        .map(|heading| heading.line)
        .chain([page.length + 1]);
    let long: Vec<(usize, &page::Heading)> = page
        .headings
        .iter()
        .zip(ends)
        .map(|(heading, end)| (end - heading.line, heading))
        .filter(|(lines, _)| *lines > SECTION)
        .collect();
    if let Some((lines, heading)) = long.iter().max_by_key(|(lines, _)| *lines) {
        out.push(finding(
            name,
            heading.line,
            Kind::Length,
            &format!("sections of {name}"),
            format!(
                "{} over the limit of {SECTION} lines; the longest is §\"{}\" with {lines}",
                long.len(),
                heading.text
            ),
        ));
    }
    out
}

/// One finding for a page's dates, which name the past where the page should
/// say how things are. A line that says `docs-check: date` means its date.
fn dates(source: &Source) -> Option<Finding> {
    let lines: Vec<usize> = page::lines(&source.text)
        .into_iter()
        .enumerate()
        .filter(|(_, line)| !matches!(line.kind, LineKind::Code | LineKind::Hidden))
        .filter(|(_, line)| {
            let words = &source.text[line.start..line.end];
            has_date(words) && !words.contains("docs-check: date")
        })
        .map(|(at, _)| at + 1)
        .collect();
    let first = lines.first()?;
    Some(finding(
        &source.path,
        *first,
        Kind::Date,
        &source.path,
        format!(
            "{} lines with a date; how it came to be belongs in the commit or in docs/history/",
            lines.len()
        ),
    ))
}

/// `16.12.2026`, `2026-12-16`, `16 December 2026`; not the date in a path.
fn has_date(line: &str) -> bool {
    line.match_indices("20").any(|(at, _)| {
        let bytes = line.as_bytes();
        let digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
        if !(digit(at + 2) && digit(at + 3)) || digit(at + 4) {
            return false;
        }
        let before = &line[..at];
        let after = &bytes[at + 4..];
        let in_path = |b: Option<&u8>| {
            b.is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_'))
        };
        let iso = after.len() >= 6
            && after[0] == b'-'
            && after[3] == b'-'
            && [1, 2, 4, 5].iter().all(|i| after[*i].is_ascii_digit());
        if iso {
            return !in_path(before.as_bytes().last()) && !in_path(after.get(6));
        }
        if in_path(after.first()) {
            return false;
        }
        if let Some(rest) = before.strip_suffix('.') {
            let month = rest.bytes().rev().take_while(u8::is_ascii_digit).count();
            let rest = &rest[..rest.len() - month];
            return (1..=2).contains(&month)
                && rest
                    .strip_suffix('.')
                    .is_some_and(|rest| rest.ends_with(|c: char| c.is_ascii_digit()));
        }
        let word = before.trim_end().rsplit(' ').next().unwrap_or_default();
        before.ends_with(' ')
            && MONTHS
                .iter()
                .any(|month| word.trim_end_matches(',').eq_ignore_ascii_case(month))
    })
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Whether what the two files say about this repository is so.
pub(crate) fn files(repository: &Repository) -> Vec<Finding> {
    let mut out = Vec::new();
    for rule in &repository.moves {
        let mut wrong = |says: String| {
            out.push(finding(MOVED, rule.line, Kind::Rule, &rule.from, says));
        };
        for to in &rule.to {
            let there = if to.ends_with('/') {
                repository.folders.contains(to.trim_end_matches('/'))
            } else {
                repository.pages.contains_key(to) || repository.is_moved(to)
            };
            if !there {
                wrong(format!("went to {to}, which does not exist"));
            } else if let Some(title) = &rule.heading
                && let Some(page) = repository.pages.get(to)
                && !page.headings.iter().any(|heading| heading.text == *title)
            {
                wrong(format!("{to} has no section \"{title}\""));
            }
        }
        let old = repository.pages.get(&rule.from);
        match (&rule.section, old) {
            (None, Some(page)) if page.length > POINTER && !rule.to.contains(&rule.from) => {
                wrong(format!(
                    "the page moved and still has {} lines there; leave a pointer or nothing",
                    page.length
                ));
            }
            (Some(title), Some(page)) if page.headings.iter().any(|h| h.text == *title) => {
                wrong(format!("the section \"{title}\" is still there"));
            }
            _ => {}
        }
    }
    for read in &repository.config.reads {
        let what = read.section.as_ref().map_or_else(
            || read.page.clone(),
            |title| format!("{} §\"{title}\"", read.page),
        );
        let mut gone = |says: String| {
            out.push(finding(CONFIG, read.line, Kind::Read, &what, says));
        };
        if !repository.files.contains(&read.page) {
            gone(format!("{} reads this file, and it is gone", read.by));
        } else if repository.is_moved(&read.page) {
            // What stays behind is a pointer, not what the program reads.
            gone(format!("{} reads this page, and {MOVED} moves it", read.by));
        } else if let Some(title) = &read.section
            && !repository
                .pages
                .get(&read.page)
                .is_some_and(|page| page.headings.iter().any(|heading| heading.text == *title))
        {
            gone(format!("{} reads this section, and it is gone", read.by));
        }
        // The other way round: a reader that no longer names what it reads.
        let reader = repository
            .sources
            .iter()
            .find(|source| source.path == read.by);
        let wanted = read
            .section
            .as_deref()
            .unwrap_or_else(|| path::name(&read.page));
        if reader.is_none_or(|source| !source.text.contains(wanted)) {
            gone(format!("{} does not name it any more", read.by));
        }
    }
    out
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    fn said(files: &[(&str, &str)]) -> Vec<String> {
        let files = files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), Some((*text).to_owned())));
        let repository = Repository::assemble(std::path::Path::new("/"), files).expect("files");
        super::files(&repository)
            .iter()
            .chain(&pages(&repository, &BTreeSet::new()))
            .map(|finding| {
                format!(
                    "{}:{} {} {}",
                    finding.file,
                    finding.line,
                    finding.kind.name(),
                    finding.says
                )
            })
            .collect()
    }

    #[test]
    fn rules_that_are_not_so_are_named() {
        let read = "[[read]]\npage = \"docs/a.md\"\nsection = \"Kept\"\nby = \"a.rs\"\n\
                    [[read]]\npage = \"docs/gone.json\"\nby = \"a.rs\"\n\
                    [[read]]\npage = \"docs/c.md\"\nby = \"b.rs\"\n";
        let moved = "[[moved]]\nfrom = \"docs/a.md\"\nsection = \"Kept\"\nto = \"docs/b.md\"\n\
                     [[moved]]\nfrom = \"docs/c.md\"\nto = \"docs/none.md\"\n\
                     [[moved]]\nfrom = \"docs/c.md\"\nsection = \"X\"\nto = \"docs/b.md\"\n\
                     heading = \"Y\"\n";
        assert_eq!(
            said(&[
                ("a.rs", "split(\"Kept\")"),
                ("docs/a.md", "# A\n## Kept\n"),
                ("b.rs", "read(\"docs/c.md\")"),
                ("docs/b.md", "# B\n"),
                ("docs/c.md", "# C\n\nIt moved.\n"),
                ("docs/check.toml", read),
                ("docs/moved.toml", moved),
            ]),
            [
                "docs/moved.toml:1 rule the section \"Kept\" is still there",
                "docs/moved.toml:5 rule went to docs/none.md, which does not exist",
                "docs/moved.toml:8 rule docs/b.md has no section \"Y\"",
                "docs/check.toml:5 read a.rs reads this file, and it is gone",
                "docs/check.toml:5 read a.rs does not name it any more",
                "docs/check.toml:8 read b.rs reads this page, and docs/moved.toml moves it",
            ]
        );
    }

    #[test]
    fn a_page_is_measured_against_the_style_guide() {
        let long = format!(
            "# Long\n\n**What this is.** x\n\n## S\n{}",
            "Text.\n".repeat(560)
        );
        let good = "# Good\n\n**What this is.** It. **For** you.\n\n**In short.** Yes.\n\n\
                    Since 16.12.2026.\n\nFor good: 2026-12-16 <!-- docs-check: date -->\n";
        assert_eq!(
            said(&[
                (
                    "docs/check.toml",
                    "described = [\"docs/\"]\nundescribed = [\"docs/p/\"]\n"
                ),
                ("docs/good.md", good),
                ("docs/long.md", &long),
                ("docs/p/free.md", "# Free, 16.12.2026\n"),
            ]),
            [
                "docs/good.md:7 date 1 lines with a date; how it came to be belongs in the commit \
                 or in docs/history/",
                "docs/good.md:1 alone no other page links to it or names it",
                "docs/long.md:1 opening does not begin with **For**, **In short.**",
                "docs/long.md:1 length has 565 lines, close to its limit of 600",
                "docs/long.md:5 length 1 over the limit of 120 lines; the longest is §\"S\" with \
                 561",
                "docs/long.md:1 alone no other page links to it or names it",
            ]
        );
    }

    #[test]
    fn a_date_is_told_from_a_path_and_a_number() {
        for (line, is) in [
            ("since 16.12.2026.", true),
            ("on 2026-12-16, then", true),
            ("(16 December 2026)", true),
            ("December 16, 2026", false),
            ("docs/history/CLAUDE-2026-09-24.md", false),
            ("docs/perf-2026-10-06/a.jpg", false),
            ("version 1.2026", false),
            ("2026 games", false),
            ("20261216", false),
        ] {
            assert_eq!(has_date(line), is, "{line}");
        }
    }
}
