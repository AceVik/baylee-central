//! Writes the repairs of findings into the files.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use std::process::Command;

use crate::finding::{Finding, Lines, Pass, Repair};
use crate::flat::Syntax;
use crate::page::{self, LineKind, Page};
use crate::repository::Repository;

/// A file's new text and how many of its references changed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Rewritten {
    pub(crate) text: String,
    pub(crate) references: usize,
}

/// Applies the repairs to a file's text. Two that touch the same words cannot
/// both be made; the later one waits for the next round.
pub(crate) fn rewrite(text: &str, syntax: Syntax, repairs: &[&Repair]) -> Rewritten {
    let mut edits: Vec<(Range<usize>, &str)> = Vec::new();
    let mut references = 0;
    for repair in repairs {
        let free = repair.edits.iter().all(|(range, _)| {
            edits
                .iter()
                .all(|(taken, _)| range.end <= taken.start || range.start >= taken.end)
        });
        if free && !repair.edits.is_empty() {
            references += 1;
            edits.extend(
                repair
                    .edits
                    .iter()
                    .map(|(range, new)| (range.clone(), new.as_str())),
            );
        }
    }
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = String::with_capacity(text.len() + 256);
    let mut grown: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    for (range, new) in edits {
        out.push_str(&text[at..range.start]);
        out.push_str(new);
        at = range.end;
        let start = text[..range.start].rfind('\n').map_or(0, |end| end + 1);
        let end = text[range.start..]
            .find('\n')
            .map_or(text.len(), |length| range.start + length);
        // A line that was too long before stays as somebody left it.
        if text[start..end].chars().count() <= width(syntax) {
            let width = habit(text, start, syntax);
            grown.push((out.matches('\n').count(), width));
        }
    }
    out.push_str(&text[at..]);
    grown.dedup();
    Rewritten {
        text: wrap(&out, syntax, &grown),
        references,
    }
}

/// The longest a line may be.
fn width(syntax: Syntax) -> usize {
    if syntax == Syntax::Markdown { 80 } else { 100 }
}

/// How wide the paragraph around the line at `start` was written: a comment
/// broken at 80 should not get one line of 100.
fn habit(text: &str, start: usize, syntax: Syntax) -> usize {
    let words =
        |line: &&str| lead(line, syntax).is_some_and(|(_, words)| !line[words..].trim().is_empty());
    let above = text[..start].lines().rev().take_while(words);
    let below = text[start..].lines().take_while(words);
    let most = width(syntax);
    above
        .chain(below)
        .map(|line| line.chars().count())
        .filter(|length| *length <= most)
        .max()
        .unwrap_or(most)
        .clamp(72, most)
}

/// Breaks the named lines where they grew too long, and lets the rest of a
/// sentence run into the line below, as an editor would.
fn wrap(text: &str, syntax: Syntax, grown: &[(usize, usize)]) -> String {
    let kinds: Vec<LineKind> = if syntax == Syntax::Markdown {
        page::lines(text)
            .into_iter()
            .map(|line| line.kind)
            .collect()
    } else {
        Vec::new()
    };
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    for (start, width) in grown.iter().rev() {
        let mut at = *start;
        while let Some(line) = lines.get(at) {
            let flows = kinds.is_empty()
                || matches!(kinds.get(*start), Some(LineKind::Text | LineKind::Item));
            let Some((prefix, words)) = flows.then(|| lead(line, syntax)).flatten() else {
                break;
            };
            let Some(cut) = cut(line, words, *width) else {
                break;
            };
            let rest = line[cut..].trim_start().to_owned();
            let short = line[..cut].trim_end().to_owned();
            lines[at] = short;
            at += 1;
            let below = lines.get(at).and_then(|below| {
                let (_, words) = lead(below, syntax)?;
                let blank = below[..words].chars().count() == prefix.chars().count();
                (blank && !below[words..].is_empty() && !starts_block(&below[words..]))
                    .then(|| below[words..].to_owned())
            });
            match below {
                Some(below) => lines[at] = format!("{prefix}{rest} {below}"),
                None => lines.insert(at, format!("{prefix}{rest}")),
            }
        }
    }
    lines.join("\n")
}

/// What a line that goes on this one starts with, and where this one's words
/// start; `None` for a line that is not running text.
fn lead(line: &str, syntax: Syntax) -> Option<(String, usize)> {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    let words = match syntax {
        Syntax::Markdown => {
            let quote = trimmed.len() - trimmed.trim_start_matches(['>', ' ']).len();
            indent + quote
        }
        _ => indent + syntax.words(trimmed)?,
    };
    let shown = &line[words..];
    let marker = if starts_block(shown) {
        let digits = shown.len() - shown.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let list = digits > 0 || shown.starts_with(['-', '*', '+']);
        list.then(|| shown[digits..].find(' ').map(|blank| digits + blank + 1))??
    } else {
        0
    };
    Some((format!("{}{}", &line[..words], " ".repeat(marker)), words))
}

/// A list item, a heading, a table or a code block starts with these words.
fn starts_block(words: &str) -> bool {
    let digits = words.trim_start_matches(|c: char| c.is_ascii_digit());
    ["- ", "* ", "+ ", "#", "|", "```", "~~~", ">", "<"]
        .iter()
        .any(|start| words.starts_with(start))
        || (digits.len() < words.len() && digits.starts_with([')', '.']))
}

/// The last blank a line may be broken at so that it fits.
fn cut(line: &str, words: usize, width: usize) -> Option<usize> {
    if line.chars().count() <= width {
        return None;
    }
    // The line may begin inside a code span that was opened above it.
    [false, true]
        .into_iter()
        .find_map(|code| cut_outside(line, words, width, code))
}

fn cut_outside(line: &str, words: usize, width: usize, mut code: bool) -> Option<usize> {
    let mut best = None;
    for (count, (at, c)) in line.char_indices().enumerate() {
        if count > width {
            break;
        }
        match c {
            '`' => code = !code,
            ' ' if !code && at > words && !starts_block(line[at..].trim_start()) => best = Some(at),
            _ => {}
        }
    }
    // Not right behind a list's marker.
    best.filter(|at| {
        line[words..*at]
            .trim_matches(['-', '*', '+', ' ', '.'])
            .len()
            > 2
    })
}

/// Turns the line numbers of findings into the sections they stood in when
/// the reference was written: git knows that commit, and the page as it was.
pub(crate) fn lines(repository: &Repository, findings: &mut [Finding]) {
    let mut pages: BTreeMap<(String, String), Option<Page>> = BTreeMap::new();
    let mut written: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for finding in findings {
        let Some(lines) = &finding.lines else {
            continue;
        };
        let commits = written
            .entry(finding.file.clone())
            .or_insert_with(|| blame(&repository.root, &finding.file));
        let Some(commit) = commits.get(finding.line - 1) else {
            continue;
        };
        let page = pages
            .entry((commit.clone(), lines.page.clone()))
            .or_insert_with(|| page_at(repository, commit, &lines.page));
        let Some(titles) = page
            .as_ref()
            .and_then(|then| titles(then, repository.pages.get(&lines.page)?, lines))
        else {
            continue;
        };
        let from = lines.span.end - lines.numbers.len();
        finding.repair = Some(Repair {
            pass: Pass::Lines,
            edits: vec![(from..lines.span.end, format!(" {titles}"))],
        });
    }
}

/// The sections of the lines, one behind the other, where every one stood under a section that
/// is still there.
fn titles(then: &Page, now: &Page, lines: &Lines) -> Option<String> {
    let mut titles: Vec<String> = Vec::new();
    for part in lines.numbers.split(',') {
        let first = part.trim().trim_start_matches(':');
        let first: usize = first.split('-').next()?.parse().ok()?;
        let heading = then.under(first).filter(|heading| heading.level > 1)?;
        if heading.text.contains('"') || !now.headings.iter().any(|h| h.text == heading.text) {
            return None;
        }
        let title = format!("§\"{}\"", heading.text);
        if !titles.contains(&title) {
            titles.push(title);
        }
    }
    (!titles.is_empty()).then(|| titles.join(", "))
}

fn page_at(repository: &Repository, commit: &str, page: &str) -> Option<Page> {
    if commit.bytes().all(|b| b == b'0') {
        // Not committed yet: the page is the one on the disk.
        return repository.pages.get(page).cloned();
    }
    let text = git(&repository.root, &["show", &format!("{commit}:{page}")])?;
    Some(Page::parse(&text))
}

/// The commit that wrote each line of a file.
fn blame(root: &Path, file: &str) -> Vec<String> {
    git(root, &["blame", "--line-porcelain", "--", file])
        .unwrap_or_default()
        .split_inclusive('\n')
        .filter_map(|line| {
            let (commit, rest) = line.split_once(' ')?;
            let is_one = commit.len() == 40
                && commit.bytes().all(|b| b.is_ascii_hexdigit())
                && rest.starts_with(|c: char| c.is_ascii_digit());
            is_one.then(|| commit.to_owned())
        })
        .collect()
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    fn edited(text: &str, syntax: Syntax, old: &str, new: &str) -> String {
        let at = text.find(old).expect("the words to change");
        let repair = Repair {
            pass: Pass::Moved,
            edits: vec![(at..at + old.len(), new.to_owned())],
        };
        rewrite(text, syntax, &[&repair]).text
    }

    #[test]
    fn a_line_that_grows_too_long_runs_into_the_next() {
        let text = "/// The table keeps its rows in order, as `docs/a.md` says it should, and so do the\n\
                    /// piles below it.\n/// - a list\nfn a() {}\n";
        assert_eq!(
            edited(
                text,
                Syntax::Slashes,
                "docs/a.md",
                "docs/protocol/hosting-a-table.md"
            ),
            "/// The table keeps its rows in order, as `docs/protocol/hosting-a-table.md` says\n\
             /// it should, and so do the piles below it.\n/// - a list\nfn a() {}\n"
        );
    }

    #[test]
    fn a_paragraph_keeps_its_width_and_a_code_span_its_words() {
        let text = "/// The table keeps its rows in order, as `docs/a.md` says, and\n\
                    /// the piles below it too, one after the other.\n";
        assert_eq!(
            edited(text, Syntax::Slashes, "docs/a.md", "docs/protocol/rooms.md"),
            "/// The table keeps its rows in order, as `docs/protocol/rooms.md` says,\n\
             /// and the piles below it too, one after the other.\n"
        );
        let text = "/// Sent to `POST\n/// /client/reports`, as docs/a.md says, and to nobody else at all.\n";
        assert_eq!(
            edited(text, Syntax::Slashes, "docs/a.md", "docs/protocol/rooms.md"),
            "/// Sent to `POST\n/// /client/reports`, as docs/protocol/rooms.md says, and to nobody else\n\
             /// at all.\n"
        );
    }

    #[test]
    fn a_list_keeps_its_indent_and_a_table_its_line() {
        let long = "docs/protocol/hosting-a-table-of-friends.md";
        let text = "- One item that names docs/a.md and goes on for a while, but not\n- another\n";
        assert_eq!(
            edited(text, Syntax::Markdown, "docs/a.md", long),
            "- One item that names docs/protocol/hosting-a-table-of-friends.md and\n  \
             goes on for a while, but not\n- another\n"
        );
        let row = "| One row that names docs/a.md | and has a second cell, which is long |\n";
        assert_eq!(
            edited(row, Syntax::Markdown, "docs/a.md", long),
            row.replace("docs/a.md", long)
        );
        let code = "    let page = \"docs/a.md\"; // a line of code that is nearly as long as it may be, yes\n";
        assert_eq!(
            edited(code, Syntax::Slashes, "docs/a.md", long),
            code.replace("docs/a.md", long)
        );
    }

    #[test]
    fn repairs_of_the_same_words_do_not_mix() {
        let one = Repair {
            pass: Pass::Moved,
            edits: vec![(0..1, "x".to_owned()), (4..5, "y".to_owned())],
        };
        let two = Repair {
            pass: Pass::Moved,
            edits: vec![(2..3, "z".to_owned()), (4..5, "no".to_owned())],
        };
        let done = rewrite("a b c", Syntax::Plain, &[&one, &two]);
        assert_eq!((done.text.as_str(), done.references), ("x b y", 1));
    }
}
