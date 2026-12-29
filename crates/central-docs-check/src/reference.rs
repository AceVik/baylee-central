// docs-check: examples from here on
//! Finds what a file names: Markdown links, pages by their path, and sections
//! by their title or number.
//!
//! | Written | Read as |
//! | --- | --- |
//! | `[x](protocol.md#replays)`, `<img src="…">` | a link |
//! | `docs/protocol.md`, `central:docs/ranked.md` | a page |
//! | `docs/protocol.md §"Replays"`, `… §3`, `… §Rooms` | a page and its section |
//! | `docs/ranked.md, "Limits"`, `… section "Limits"` | the same, said in words |
//! | `docs/ranked.md:12-14` | a page and lines, which drift |
//! | `§"Replays"`, `§3` | a section of the page named last, or of this one |

use std::ops::Range;

use crate::flat::{BLOCK, Flat, PARAGRAPH, Syntax};
use crate::page;

/// The longest title a reference may quote, in bytes.
const TITLE: usize = 300;

/// How a section is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum How {
    /// `§"Title"`
    Quoted,
    /// `"Title"` without the sign: it may as well be a quotation.
    Said,
    /// `§3` or `§Rooms`
    Bare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Section {
    pub(crate) how: How,
    /// Between the quotes, or the word after the sign.
    pub(crate) text: String,
    /// What follows the opening quote or the sign, up to the paragraph's end:
    /// a title may hold a quote itself, and an unquoted one several words.
    pub(crate) rest: String,
    /// `text` in the file.
    pub(crate) inside: Range<usize>,
    /// The sign, the quotes and the text in the file.
    pub(crate) whole: Range<usize>,
}

/// A page named by its path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Named {
    pub(crate) path: String,
    /// `central` in `central:docs/x.md`.
    pub(crate) mark: Option<String>,
    pub(crate) anchor: Option<String>,
    /// The first line of `:12-14`, and the text of all of it.
    pub(crate) lines: Option<(usize, String)>,
    /// The path is a whole string of the code (`"docs/x.md"`): something may
    /// read the file.
    pub(crate) string: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    Link(String),
    Page(Named),
    /// A section with no page before it.
    Here,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reference {
    /// Where it starts in the file, from 1.
    pub(crate) line: usize,
    pub(crate) target: Target,
    /// The link's target, or the path with its mark, anchor and lines.
    pub(crate) span: Range<usize>,
    pub(crate) section: Option<Section>,
    /// From the end of the page's name to the end of the section: what goes
    /// when only the page stays.
    pub(crate) tail: Option<Range<usize>>,
    /// The reference before it in the same comment or paragraph that names a
    /// page.
    pub(crate) before: Option<usize>,
    /// Nothing but `,`, `and` or `/` stands between it and that one.
    pub(crate) chained: bool,
    /// What stands before the sign and is no page of ours: `DESIGN-v8 §2`,
    /// `AGPL §13`, `` `base.css` §"stillness" ``.
    pub(crate) nickname: Option<String>,
}

/// Every reference of a file, in order.
pub(crate) fn scan(text: &str, syntax: Syntax) -> Vec<Reference> {
    let flat = Flat::of(text, syntax);
    let links = if syntax == Syntax::Markdown {
        links(&flat)
    } else {
        Vec::new()
    };
    let mut scan = Scan {
        flat: &flat,
        breaks: text.match_indices('\n').map(|(at, _)| at).collect(),
        out: Vec::new(),
        end: 0,
        before: None,
        outside: false,
    };
    let mut starts: Vec<(usize, Start)> = links
        .iter()
        .map(|link| (link.from, Start::Link(link.clone())))
        .collect();
    let inside_link = |at: usize| {
        let after = links.partition_point(|link| link.from <= at);
        after > 0 && at < links[after - 1].to
    };
    starts.extend(
        flat.text
            .match_indices(".md")
            .filter(|(at, _)| !inside_link(*at))
            .filter_map(|(at, _)| {
                let path = path(&flat.text, at)?;
                Some((path.from, Start::Path(path)))
            }),
    );
    starts.extend(
        flat.text
            .match_indices('§')
            .map(|(at, _)| (at, Start::Sign)),
    );
    starts.sort_by_key(|(at, _)| *at);
    for (at, start) in starts {
        scan.take(at, start);
    }
    let made_up = examples(text);
    scan.out
        .into_iter()
        // Kept as empty ones, so that `before` still counts right.
        .map(|mut reference| {
            if made_up.iter().any(|lines| lines.contains(&reference.line)) {
                reference.target = Target::Link(String::new());
                reference.section = None;
            }
            reference
        })
        .collect()
}

/// The lines whose references are made up: a line that says `docs-check:
/// example` and the one below it, with all of a code block or a table that
/// starts there; after `docs-check: examples from here on`, the rest of the file.
fn examples(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if !text.contains("docs-check: example") {
        return out;
    }
    let lines: Vec<&str> = text.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        let Some((_, rest)) = line.split_once("docs-check: example") else {
            continue;
        };
        if rest.starts_with("s from here on") {
            out.push(at + 1..usize::MAX);
            break;
        }
        let below = &lines[at + 1..];
        let starts = |line: &&str, with| line.trim().starts_with(with);
        let length = if below.first().is_some_and(|line| starts(line, "```")) {
            below[1..]
                .iter()
                .position(|line| starts(line, "```"))
                .map_or(below.len(), |length| length + 2)
        } else {
            below
                .iter()
                .take_while(|line| starts(line, "|"))
                .count()
                .max(1)
        };
        let end = at + 1 + length;
        out.push(at + 1..end + 1);
    }
    out
}

#[derive(Debug, Clone)]
enum Start {
    Link(Href),
    Path(Path),
    Sign,
}

/// A link's target in the joined text, and where the text goes on.
#[derive(Debug, Clone)]
struct Href {
    from: usize,
    to: usize,
    after: usize,
}

/// A path in the joined text.
#[derive(Debug, Clone)]
struct Path {
    from: usize,
    to: usize,
    named: Named,
}

struct Scan<'a> {
    flat: &'a Flat,
    /// The file's line ends.
    breaks: Vec<usize>,
    out: Vec<Reference>,
    /// How far the joined text is read.
    end: usize,
    before: Option<usize>,
    /// The last link led to something that is no page.
    outside: bool,
}

impl Scan<'_> {
    fn take(&mut self, at: usize, start: Start) {
        if at < self.end {
            return;
        }
        let text = self.flat.text.as_str();
        let gap = &text[self.end..at];
        if gap.contains(BLOCK) {
            self.before = None;
        }
        let outside = std::mem::take(&mut self.outside);
        match start {
            Start::Link(href) => {
                let target = text[href.from..href.to].to_owned();
                let names_page = target.split('#').next().is_some_and(has_page_extension);
                let section = names_page
                    .then(|| after_page(text, href.after, false))
                    .flatten();
                self.page(
                    Target::Link(target),
                    href.from..href.to,
                    href.after,
                    section,
                );
                if !names_page {
                    // `[terms](https://…) §4` is a section of those terms.
                    self.outside = true;
                    self.before = self.out.last().and_then(|last| last.before);
                }
            }
            Start::Path(path) => {
                let section = after_page(text, path.to, path.named.string);
                self.page(
                    Target::Page(path.named),
                    path.from..path.to,
                    path.to,
                    section,
                );
            }
            Start::Sign => {
                let Some(section) = sign(text, at) else {
                    return;
                };
                if outside && is_joint(gap) {
                    self.outside = true;
                    self.end = section.whole.1;
                    return;
                }
                if let Some(path) = page_after(text, section.whole.1) {
                    let (from, to) = (path.from, path.to);
                    self.page(Target::Page(path.named), from..to, to, None);
                    let section = self.section(&section);
                    if let Some(last) = self.out.last_mut() {
                        last.section = Some(section);
                    }
                    return;
                }
                let chained = self.before.is_some() && is_joint(gap);
                let place = self.flat.place(at);
                self.out.push(Reference {
                    line: self.line(place),
                    target: Target::Here,
                    span: place..place,
                    tail: None,
                    before: self.before,
                    chained,
                    nickname: nickname(&text[..at]),
                    section: Some(self.section(&section)),
                });
                self.end = section.whole.1;
            }
        }
    }

    fn page(
        &mut self,
        target: Target,
        joined: Range<usize>,
        after: usize,
        section: Option<(usize, Found)>,
    ) {
        let span = self.flat.span(joined.start, joined.end);
        self.end = section.as_ref().map_or(after, |(_, found)| found.whole.1);
        self.out.push(Reference {
            line: self.line(span.start),
            target,
            span,
            tail: section
                .as_ref()
                .map(|(from, found)| self.flat.span(*from, found.whole.1)),
            section: section.map(|(_, found)| self.section(&found)),
            before: self.before,
            chained: false,
            nickname: None,
        });
        self.before = Some(self.out.len() - 1);
    }

    fn section(&self, found: &Found) -> Section {
        let text = &self.flat.text;
        Section {
            how: found.how,
            text: text[found.inside.0..found.inside.1].to_owned(),
            rest: text[found.inside.0..found.rest].to_owned(),
            inside: self.flat.span(found.inside.0, found.inside.1),
            whole: self.flat.span(found.whole.0, found.whole.1),
        }
    }

    fn line(&self, place: usize) -> usize {
        self.breaks.partition_point(|end| *end < place) + 1
    }
}

/// A section in the joined text.
#[derive(Debug)]
struct Found {
    how: How,
    inside: (usize, usize),
    whole: (usize, usize),
    rest: usize,
}

pub(crate) fn has_page_extension(path: &str) -> bool {
    path.strip_suffix(".md")
        .is_some_and(|stem| !stem.is_empty())
}

fn skip_blanks(text: &str, at: usize) -> usize {
    let rest = &text[at..];
    let blank = |c: char| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}' | '\u{2009}');
    at + (rest.len() - rest.trim_start_matches(blank).len())
}

/// The end of the paragraph, at most a title's length away.
fn paragraph(text: &str, from: usize) -> usize {
    let end = text[from..]
        .find([PARAGRAPH, BLOCK])
        .map_or(text.len(), |length| from + length);
    let mut end = end.min(from + TITLE);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}

/// The text between quotes that open at `at`.
fn quoted(text: &str, at: usize, how: How, sign: usize) -> Option<Found> {
    const QUOTES: [(&str, &str); 4] = [
        ("\\\"", "\\\""),
        ("\"", "\""),
        ("\u{201c}", "\u{201d}"),
        ("\u{201e}", "\u{201c}"),
    ];
    let (open, close) = QUOTES
        .iter()
        .find(|(open, _)| text[at..].starts_with(open))?;
    let from = at + open.len();
    let rest = paragraph(text, from);
    let to = from + text[from..rest].find(close)?;
    (to > from).then_some(Found {
        how,
        inside: (from, to),
        whole: (sign, to + close.len()),
        rest,
    })
}

/// The section a `§` at `at` names.
fn sign(text: &str, at: usize) -> Option<Found> {
    let rest = &text[at..];
    let signs = rest.len() - rest.trim_start_matches('§').len();
    let from = skip_blanks(text, at + signs);
    if let Some(found) = quoted(text, from, How::Quoted, at) {
        return Some(found);
    }
    let end = text[from..]
        .find(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '_')))
        .map_or(text.len(), |length| from + length);
    let word = text[from..end].trim_end_matches(['.', '-']);
    // `§3-5` is a range: its first number counts.
    let word = match word.split_once('-') {
        Some((first, _)) if page::is_label(first) => first,
        _ => word,
    };
    if word.is_empty() {
        return None;
    }
    let to = from + word.len();
    let end = paragraph(text, from);
    let rest = text[from..end]
        .find([')', ']', '|', '`', '"', ';'])
        .map_or(end, |length| from + length);
    Some(Found {
        how: How::Bare,
        inside: (from, to),
        whole: (at, to),
        rest: rest.max(to),
    })
}

/// The section named right after a page's path or link, and where the page's
/// own name ends (behind a closing backtick or bracket).
fn after_page(text: &str, at: usize, string: bool) -> Option<(usize, Found)> {
    let mut end = at;
    loop {
        let rest = &text[end..];
        let closer = ["`", "*", ")", "]", "'s", "\u{2019}s", "_", "'"]
            .iter()
            .find(|closer| rest.starts_with(**closer));
        match closer {
            Some(closer) => end += closer.len(),
            None => break,
        }
    }
    if string {
        // `"docs/a.md", "docs/b.md"` is a list, not a page and its section.
        return None;
    }
    let mut next = skip_blanks(text, end);
    if let Some(mark) = [",", ":", "("]
        .iter()
        .find(|m| text[next..].starts_with(**m))
    {
        next = skip_blanks(text, next + mark.len());
    }
    let separate = next > end;
    for word in ["section ", "sections ", "under "] {
        if text[next..].starts_with(word) {
            next = skip_blanks(text, next + word.len());
            break;
        }
    }
    let found = if text[next..].starts_with('§') {
        sign(text, next)?
    } else if separate {
        quoted(text, next, How::Said, next)?
    } else {
        return None;
    };
    Some((end, found))
}

/// The page a section is said to be in: `§"Limits" in docs/ranked.md`.
fn page_after(text: &str, at: usize) -> Option<Path> {
    let rest = &text[at..];
    let from = [" in ", " of "]
        .iter()
        .find(|word| rest.starts_with(**word))?
        .len();
    let shown = rest[from..].trim_start_matches('`');
    let start = at + rest.len() - shown.len();
    let length = shown.find(".md")?;
    path(text, start + length).filter(|path| path.from == start)
}

/// Only what joins two sections stands between them: `§3, §4 and §5`.
fn is_joint(gap: &str) -> bool {
    gap.len() < 12
        && gap
            .split([
                ' ', ',', '/', '&', '`', ')', ']', '(', ';', '\u{2013}', '-', '+',
            ])
            .all(|word| matches!(word, "" | "and" | "or" | "to" | "und"))
}

/// The word before a sign, where it is the name of something else.
fn nickname(before: &str) -> Option<String> {
    let before = before.trim_end_matches([' ', '\u{a0}', '`', '*']);
    let from = before
        .rfind(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '/')))
        .map_or(0, |at| {
            at + before[at..].chars().next().map_or(1, char::len_utf8)
        });
    let word = before[from..].trim_end_matches('.');
    let capitals = word.bytes().filter(u8::is_ascii_uppercase).count();
    let digits = word.bytes().any(|b| b.is_ascii_digit()) && word.contains('-');
    let file = word.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty() && extension != "md" && extension.bytes().all(|b| b.is_ascii_lowercase())
    });
    (capitals >= 2 || (digits && capitals + 1 > 0 && word.starts_with(char::is_alphabetic)) || file)
        .then(|| word.to_owned())
}

/// The path that ends in the `.md` at `at`.
fn path(text: &str, at: usize) -> Option<Path> {
    let to = at + 3;
    let bytes = text.as_bytes();
    if bytes
        .get(to)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        return None;
    }
    let in_path =
        |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/' | b'%' | b'~');
    let from = at - bytes[..at].iter().rev().take_while(|b| in_path(b)).count();
    let word = &text[from..to];
    if !has_page_extension(word.rsplit('/').next().unwrap_or(word)) {
        return None;
    }
    let before = text[..from].chars().next_back();
    let ours = word.starts_with("/blob/main/");
    // `docs/*.md`, `{name}.md` and `<name>.md` name no one page.
    if !ours && before.is_some_and(|c| matches!(c, '*' | '}' | '>' | '$' | '<' | '{')) {
        return None;
    }
    let mut named = Named {
        path: word.to_owned(),
        ..Named::default()
    };
    let mut start = from;
    if before == Some(':') {
        let name = bytes[..from - 1]
            .iter()
            .rev()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'-')
            .count();
        let name = &text[from - 1 - name..from - 1];
        if !name.is_empty() {
            if word.starts_with("//") {
                named.path = format!("{name}:{word}");
            } else {
                named.mark = Some(name.to_owned());
            }
            start = from - 1 - name.len();
        }
    }
    let quote = |at: Option<&u8>| at == Some(&b'"');
    named.string = quote(start.checked_sub(1).and_then(|i| bytes.get(i)))
        && (quote(bytes.get(to)) || text[to..].starts_with("\\\""));
    let mut end = to;
    if let Some(rest) = text[to..].strip_prefix('#') {
        let length = rest
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_')))
            .unwrap_or(rest.len());
        if length > 0 {
            named.anchor = Some(rest[..length].to_owned());
            end = to + 1 + length;
        }
    } else if let Some(length) = line_numbers(&text[to..]) {
        let first = text[to + 1..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        named.lines = Some((
            text[to + 1..=to + first].parse().unwrap_or(0),
            text[to..to + length].to_owned(),
        ));
        end = to + length;
    }
    Some(Path {
        from: start,
        to: end,
        named,
    })
}

/// How long `:12`, `:12-14` or `:12-14, :20` is.
fn line_numbers(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let digits = |at: usize| {
        bytes[at.min(bytes.len())..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let one = |at: usize| -> Option<usize> {
        if bytes.get(at) != Some(&b':') {
            return None;
        }
        let first = digits(at + 1);
        if first == 0 {
            return None;
        }
        let end = at + 1 + first;
        let second = if bytes.get(end) == Some(&b'-') {
            digits(end + 1)
        } else {
            0
        };
        Some(if second > 0 { end + 1 + second } else { end })
    };
    let mut end = one(0)?;
    loop {
        let next = if text[end..].starts_with(", ") {
            one(end + 2)
        } else if text[end..].starts_with(',') {
            one(end + 1)
        } else {
            None
        };
        match next {
            Some(next) => end = next,
            None => return Some(end),
        }
    }
}

/// The targets of every link and picture outside code.
fn links(flat: &Flat) -> Vec<Href> {
    let text = flat.text.as_str();
    let mut out = Vec::new();
    let mut from = 0;
    for block in text.split(BLOCK) {
        if !flat.in_code(from) {
            block_links(block, from, &mut out);
        }
        from += block.len() + BLOCK.len_utf8();
    }
    out
}

fn block_links(text: &str, offset: usize, out: &mut Vec<Href>) {
    let bytes = text.as_bytes();
    let mut push = |from: usize, to: usize, after: usize| {
        out.push(Href {
            from: offset + from,
            to: offset + to,
            after: offset + after,
        });
    };
    // `[label]: target`
    if let Some(rest) = text.strip_prefix('[')
        && let Some((label, target)) = rest.split_once("]: ")
        && !label.contains(['[', ']'])
        && !target.trim().contains(' ')
    {
        let from = label.len() + 4;
        push(from, from + target.trim_end().len(), text.len());
        return;
    }
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'`' => {
                let length = bytes[at..].iter().take_while(|b| **b == b'`').count();
                at = code_end(bytes, at + length, length).unwrap_or(at + length);
            }
            b']' if bytes.get(at + 1) == Some(&b'(') => match target(text, at + 2) {
                Some((from, to, after)) => {
                    push(from, to, after);
                    at = after;
                }
                None => at += 2,
            },
            b'<' if bytes.get(at + 1).is_some_and(u8::is_ascii_alphabetic) => {
                let end = text[at..]
                    .find('>')
                    .map_or(bytes.len(), |length| at + length);
                for (name, many) in [("src=\"", false), ("href=\"", false), ("srcset=\"", true)] {
                    let Some(found) = text[at..end].find(name) else {
                        continue;
                    };
                    let mut from = at + found + name.len();
                    let close = text[from..].find('"').map_or(end, |length| from + length);
                    if !many {
                        push(from, close, close);
                        continue;
                    }
                    for part in text[from..close].split(',') {
                        let shown = part.trim_start();
                        let start = from + part.len() - shown.len();
                        let length = shown.find(' ').unwrap_or(shown.len());
                        push(start, start + length, start + length);
                        from += part.len() + 1;
                    }
                }
                at = end + 1;
            }
            _ => at += 1,
        }
    }
    out.sort_by_key(|href| href.from);
}

/// Where a code span that opened with `length` backticks ends.
fn code_end(bytes: &[u8], mut at: usize, length: usize) -> Option<usize> {
    while at < bytes.len() {
        if bytes[at] == b'`' {
            let run = bytes[at..].iter().take_while(|b| **b == b'`').count();
            if run == length {
                return Some(at + run);
            }
            at += run;
        } else {
            at += 1;
        }
    }
    None
}

/// The target of `](target "title")` from behind the bracket: its start, its
/// end, and where the text goes on.
fn target(text: &str, at: usize) -> Option<(usize, usize, usize)> {
    let start = skip_blanks(text, at);
    let (from, to, mut end) = if text[start..].starts_with('<') {
        let to = start + text[start..].find('>')?;
        (start + 1, to, to + 1)
    } else {
        let mut depth = 0_usize;
        let length = text[start..].find(|c| match c {
            '(' => {
                depth += 1;
                false
            }
            ')' if depth > 0 => {
                depth -= 1;
                false
            }
            ')' | ' ' => true,
            _ => false,
        })?;
        (start, start + length, start + length)
    };
    end = skip_blanks(text, end);
    if let Some(quote) = text[end..]
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\''))
    {
        end = end + 1 + text[end + 1..].find(quote)? + 1;
        end = skip_blanks(text, end);
    }
    text[end..].starts_with(')').then_some((from, to, end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What was found, each as `line target | section`.
    fn found(text: &str, syntax: Syntax) -> Vec<String> {
        scan(text, syntax)
            .into_iter()
            .map(|r| {
                let target = match &r.target {
                    Target::Link(href) => format!("({href})"),
                    Target::Here => "here".to_owned(),
                    Target::Page(named) => {
                        let mark = named.mark.as_ref().map(|m| format!("{m}:"));
                        let anchor = named.anchor.as_ref().map(|a| format!("#{a}"));
                        let lines = named.lines.as_ref().map(|(_, text)| text.clone());
                        format!(
                            "{}{}{}{}",
                            mark.unwrap_or_default(),
                            named.path,
                            anchor.unwrap_or_default(),
                            lines.unwrap_or_default()
                        )
                    }
                };
                let section = r.section.map_or(String::new(), |s| {
                    let how = match s.how {
                        How::Quoted => "§",
                        How::Said => "said ",
                        How::Bare => "bare ",
                    };
                    format!(" {how}{}", s.text)
                });
                format!("{} {target}{section}", r.line)
            })
            .collect()
    }

    #[test]
    fn a_page_and_its_section_in_a_comment() {
        assert_eq!(
            found(
                "/// See `docs/protocol.md` §\"Signing in from the\n/// website\", and §\"Rooms\".\n\
                 //! (`docs/cards.md`\n//! §\"Where a card compiles\")\n\
                 // docs/legal.md §3, `docs/a.md`, \"Limits\" and docs/b.md section \"One\"\n\
                 // docs/c.md §Rooms and docs/d.md §2.1.\n",
                Syntax::Slashes
            ),
            [
                "1 docs/protocol.md §Signing in from the website",
                "2 here §Rooms",
                "3 docs/cards.md §Where a card compiles",
                "5 docs/legal.md bare 3",
                "5 docs/a.md said Limits",
                "5 docs/b.md said One",
                "6 docs/c.md bare Rooms",
                "6 docs/d.md bare 2.1",
            ]
        );
    }

    #[test]
    fn paths_with_anchors_lines_and_marks() {
        assert_eq!(
            found(
                "| docs/web-accounts.md:52-55, :90 | baylee:docs/proposals/deep-links.md:413 |\n\n\
                 See docs/x.md#a-b, https://github.com/a/b/blob/main/docs/y.md#c and docs/*.md, <n>.md.\n",
                Syntax::Markdown
            ),
            [
                "1 docs/web-accounts.md:52-55, :90",
                "1 baylee:docs/proposals/deep-links.md:413",
                "3 docs/x.md#a-b",
                "3 https://github.com/a/b/blob/main/docs/y.md#c",
            ]
        );
    }

    #[test]
    fn strings_of_code_are_not_a_page_and_its_section() {
        let text = "const A: [&str; 2] = [\"docs/a.md\", \"docs/b.md\"];\nlet a = \"docs/c.md §\\\"The end\\\"\";\n";
        let all = scan(text, Syntax::Slashes);
        assert_eq!(
            found(text, Syntax::Slashes),
            ["1 docs/a.md", "1 docs/b.md", "2 docs/c.md §The end"]
        );
        assert!(matches!(&all[0].target, Target::Page(named) if named.string));
        assert!(matches!(&all[2].target, Target::Page(named) if !named.string));
    }

    #[test]
    fn links_of_a_page_but_not_those_in_its_code() {
        assert_eq!(
            found(
                "[a](b.md#c) and `[no](no.txt)` ![p](<p q.png> \"t\") [x](y_(z).md \"t\"),\n\
                 \"Limits\"\n\n```\n[no](no.txt)\n```\n<a href=\"d.md\"><img src=\"e.png\"></a>\n\
                 <source srcset=\"f.svg 1x, g.svg 2x\">\n\n[label]: h.md\n[a] \\](no.txt)\n",
                Syntax::Markdown
            ),
            [
                "1 (b.md#c)",
                "1 (p q.png)",
                "1 (y_(z).md) said Limits",
                "7 (d.md)",
                "7 (e.png)",
                "8 (f.svg)",
                "8 (g.svg)",
                "10 (h.md)",
            ]
        );
    }

    #[test]
    fn a_section_knows_the_page_named_before_it() {
        let all = scan(
            "// docs/a.md §1, §2\n//\n// then §3\n\nfn a() {}\n// §4\n",
            Syntax::Slashes,
        );
        let before: Vec<_> = all.iter().map(|r| (r.before, r.chained)).collect();
        assert_eq!(
            before,
            [
                (None, false),
                (Some(0), true),
                (Some(0), false),
                (None, false)
            ]
        );
    }

    #[test]
    fn a_name_before_the_sign_that_is_no_page() {
        for (text, name) in [
            ("DESIGN-v8 §1.2", Some("DESIGN-v8")),
            ("the AGPL's §13", None),
            ("AGPL §13", Some("AGPL")),
            ("`base.css` §\"still\"", Some("base.css")),
            ("windows-b6 §A.3", Some("windows-b6")),
            ("as §7 says", None),
            ("(§7)", None),
        ] {
            let all = scan(text, Syntax::Plain);
            assert_eq!(all[0].nickname.as_deref(), name, "{text}");
        }
    }

    #[test]
    fn a_section_may_stand_before_its_page_or_belong_to_somebody_else() {
        assert_eq!(
            found(
                "§\"Server deploys\" in `docs/releasing.md`, [terms](https://x.y/z) §4.4 and 5, §6, then §7.\n",
                Syntax::Markdown
            ),
            [
                "1 docs/releasing.md §Server deploys",
                "1 (https://x.y/z)",
                "1 here bare 6",
                "1 here bare 7",
            ]
        );
    }

    #[test]
    fn a_checkout_with_windows_line_ends_reads_the_same() {
        let text = "See `docs/protocol.md`\n§\"Signing in from\nthe website\" and §\"Rooms\".\n\n\
                    <!-- docs-check: example -->\n```\ndocs/b.md\n```\n- [a\n  b](c.md)\n";
        assert_eq!(
            found(&text.replace('\n', "\r\n"), Syntax::Markdown),
            found(text, Syntax::Markdown)
        );
        let code = "/// `docs/protocol.md`\n/// §\"Signing in from\n/// the website\"\nfn a() {}\n";
        assert_eq!(
            found(&code.replace('\n', "\r\n"), Syntax::Slashes),
            found(code, Syntax::Slashes)
        );
    }

    #[test]
    fn made_up_references_are_left_alone() {
        let text = "docs/a.md\n<!-- docs-check: example -->\n```\ndocs/b.md\n\ndocs/c.md\n```\ndocs/d.md\n\
                    <!-- docs-check: example -->\n| docs/f.md |\n| docs/g.md |\ndocs/h.md\n\
                    <!-- docs-check: examples from here on -->\ndocs/e.md\n";
        assert_eq!(
            found(text, Syntax::Markdown),
            [
                "1 docs/a.md",
                "4 ()",
                "6 ()",
                "8 docs/d.md",
                "10 ()",
                "11 ()",
                "12 docs/h.md",
                "14 ()"
            ]
        );
    }

    #[test]
    fn a_reference_knows_what_to_rewrite() {
        let text = "/// (`docs/a.md`\n/// §\"The end\"). More\n";
        let all = scan(text, Syntax::Slashes);
        let section = all[0].section.as_ref().expect("a section");
        assert_eq!(&text[all[0].span.clone()], "docs/a.md");
        assert_eq!(&text[section.inside.clone()], "The end");
        assert_eq!(&text[section.whole.clone()], "§\"The end\"");
        assert_eq!(
            &text[all[0].tail.clone().expect("a tail")],
            "\n/// §\"The end\""
        );
    }
}
