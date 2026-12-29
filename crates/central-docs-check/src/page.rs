//! A Markdown page as the check sees it: what each line is, the headings with
//! the anchors GitHub makes of them, the numbers sections go by, and the
//! anchors written by hand.

use std::collections::{BTreeMap, BTreeSet};

/// What a line of Markdown is, as far as it matters here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineKind {
    Blank,
    Heading,
    /// The fence of a code block or a line inside it.
    Code,
    /// A line that stands for itself: a row of a table, or a link's target
    /// given apart from it (`[label]: page.md`).
    Row,
    /// The first line of a list item.
    Item,
    /// Text: a paragraph, or a list item's further lines.
    Text,
    /// The block between `---` lines a file may begin with, and comments that
    /// fill whole lines.
    Hidden,
}

/// One line: where it is in the file and what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) start: usize,
    /// Without the line end.
    pub(crate) end: usize,
    pub(crate) kind: LineKind,
}

/// Splits a page into its lines and says what each one is.
pub(crate) fn lines(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    let mut hidden = false;
    let mut start = 0;
    for (number, whole) in text.split_inclusive('\n').enumerate() {
        let line = whole.trim_end_matches(['\n', '\r']);
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let kind = if let Some((mark, length)) = fence {
            if run(trimmed, mark) >= length && trimmed.trim_end().bytes().all(|b| b == mark) {
                fence = None;
            }
            LineKind::Code
        } else if hidden {
            hidden =
                !(trimmed.trim_end().ends_with("-->") || (out_is_front(&out) && line == "---"));
            LineKind::Hidden
        } else if number == 0 && line == "---" {
            hidden = true;
            LineKind::Hidden
        } else if trimmed.is_empty() {
            LineKind::Blank
        } else if let Some(mark) = b"`~".iter().copied().find(|m| run(trimmed, *m) >= 3) {
            fence = Some((mark, run(trimmed, mark)));
            LineKind::Code
        } else if trimmed.starts_with("<!--") {
            hidden = !trimmed.contains("-->");
            LineKind::Hidden
        } else if indent < 4 && heading_level(trimmed).is_some() {
            LineKind::Heading
        } else if trimmed.starts_with('|') || definition(trimmed) {
            LineKind::Row
        } else if item(trimmed) {
            LineKind::Item
        } else {
            LineKind::Text
        };
        out.push(Line {
            start,
            end: start + line.len(),
            kind,
        });
        start += whole.len();
    }
    out
}

/// The hidden lines so far are the block a file begins with, not a comment.
fn out_is_front(lines: &[Line]) -> bool {
    lines
        .first()
        .is_some_and(|line| line.kind == LineKind::Hidden && line.end - line.start == 3)
}

fn run(text: &str, mark: u8) -> usize {
    text.bytes().take_while(|b| *b == mark).count()
}

fn heading_level(trimmed: &str) -> Option<usize> {
    let level = run(trimmed, b'#');
    let after = trimmed.as_bytes().get(level);
    ((1..=6).contains(&level) && after.is_none_or(|b| matches!(b, b' ' | b'\t'))).then_some(level)
}

fn definition(trimmed: &str) -> bool {
    trimmed
        .strip_prefix('[')
        .and_then(|rest| rest.split_once("]: "))
        .is_some_and(|(label, target)| {
            !label.contains(['[', ']']) && !target.trim().is_empty() && !target.trim().contains(' ')
        })
}

fn item(trimmed: &str) -> bool {
    let rest = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
    let marked = if rest.len() < trimmed.len() {
        rest.strip_prefix(['.', ')'])
    } else {
        trimmed.strip_prefix(['-', '*', '+'])
    };
    marked.is_some_and(|rest| rest.starts_with([' ', '\t']))
}

/// One heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heading {
    /// As a reader sees it: without backticks, asterisks and link targets.
    pub(crate) text: String,
    pub(crate) level: usize,
    /// From 1.
    pub(crate) line: usize,
    /// GitHub's anchor.
    pub(crate) slug: String,
}

/// A Markdown page.
#[derive(Debug, Clone, Default)]
pub(crate) struct Page {
    pub(crate) headings: Vec<Heading>,
    /// `3`, `2.1`, `6a`, `E8`: the number a heading or a numbered paragraph
    /// starts with, and the line it stands on.
    pub(crate) labels: BTreeMap<String, usize>,
    /// Anchors written by hand (`<a id="…">`).
    pub(crate) anchors: BTreeSet<String>,
    /// Words in bold that a paragraph or list item starts with, and their
    /// line: titles to a reader, but no sections.
    bold: Vec<(String, usize)>,
    /// How many lines the page has.
    pub(crate) length: usize,
}

/// What an anchor of a page names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anchored {
    /// The heading at this position.
    Heading(usize),
    /// A place marked by hand (`<a id="…">`).
    ByHand,
}

impl Page {
    pub(crate) fn parse(text: &str) -> Self {
        let mut page = Self::default();
        let mut slugs: BTreeMap<String, usize> = BTreeMap::new();
        let mut paragraphs: Vec<(String, usize)> = Vec::new();
        // The number of the section a list stands in: `2.3` is its third item.
        let mut within: Option<String> = None;
        let mut before: Option<Line> = None;
        let all = lines(text);
        for (at, line) in all.iter().copied().enumerate() {
            page.length = at + 1;
            let words = &text[line.start..line.end];
            for name in ["id=\"", "name=\""] {
                if words.contains("<a ")
                    && let Some((_, rest)) = words.split_once(name)
                    && let Some((anchor, _)) = rest.split_once('"')
                {
                    page.anchors.insert(anchor.to_owned());
                }
            }
            let title = match line.kind {
                LineKind::Heading => {
                    let trimmed = words.trim_start();
                    let level = run(trimmed, b'#');
                    let title = trimmed[level..].trim();
                    // `## Title ##` closes with hashes that are not shown.
                    let open = title.trim_end_matches('#');
                    let closed = open.is_empty() || open.ends_with([' ', '\t']);
                    Some((level, if closed { open.trim_end() } else { title }, at + 1))
                }
                // `Title` over a line of `=`.
                LineKind::Text if words.len() >= 3 && words.bytes().all(|b| b == b'=') => before
                    .filter(|line| line.kind == LineKind::Text)
                    .map(|line| (1, text[line.start..line.end].trim(), at)),
                LineKind::Text | LineKind::Item => {
                    if words.starts_with(|c: char| c.is_ascii_digit())
                        && words.contains(". ")
                        && let Some(label) = label(words)
                        && words[label.len()..].starts_with(". ")
                    {
                        if let Some(section) = &within {
                            paragraphs.push((format!("{section}.{label}"), at + 1));
                        }
                        paragraphs.push((label, at + 1));
                    }
                    let starts = line.kind == LineKind::Item
                        || before.is_none_or(|line| line.kind != LineKind::Text);
                    if starts && let Some(title) = bold(text, line, all.get(at + 1)) {
                        page.bold.push((title, at + 1));
                    }
                    None
                }
                _ => None,
            };
            if let Some((level, title, line)) = title {
                within = label(&plain(title));
                page.head(level, title, line, &mut slugs);
            }
            before = Some(line);
        }
        // A heading's number beats a paragraph's, and of two paragraphs with
        // one number the first counts.
        for (label, line) in paragraphs {
            page.labels.entry(label).or_insert(line);
        }
        page
    }

    fn head(
        &mut self,
        level: usize,
        title: &str,
        line: usize,
        slugs: &mut BTreeMap<String, usize>,
    ) {
        let text = plain(title);
        let base = slug(&text);
        let seen = slugs.entry(base.clone()).or_default();
        let slug = if *seen == 0 {
            base
        } else {
            format!("{base}-{seen}")
        };
        *seen += 1;
        if let Some(label) = label(&text) {
            self.labels.entry(label).or_insert(line);
        }
        self.headings.push(Heading {
            text,
            level,
            line,
            slug,
        });
    }

    /// What an anchor names.
    pub(crate) fn anchored(&self, anchor: &str) -> Option<Anchored> {
        let heading = self.headings.iter().position(|h| h.slug == anchor);
        heading
            .map(Anchored::Heading)
            .or_else(|| self.anchors.contains(anchor).then_some(Anchored::ByHand))
    }

    /// The line where a paragraph starts with this title in bold.
    pub(crate) fn bold(&self, title: &str) -> Option<usize> {
        let title = title.trim_end_matches(['.', ':', '\u{2026}']);
        self.bold
            .iter()
            .find(|(bold, _)| bold == title)
            .map(|(_, line)| *line)
    }

    /// The heading a line stands under.
    pub(crate) fn under(&self, line: usize) -> Option<&Heading> {
        self.headings.iter().rev().find(|h| h.line <= line)
    }
}

/// The words in bold a line starts with; they may end in the next one.
fn bold(text: &str, line: Line, next: Option<&Line>) -> Option<String> {
    let rest = text[line.start..line.end]
        .trim_start_matches(|c: char| c.is_whitespace() || c.is_ascii_digit() || "-.)>".contains(c))
        .trim_start_matches("* ")
        .strip_prefix("**")?;
    let words = match (rest.split_once("**"), next) {
        (Some((words, _)), _) => plain(words),
        (None, Some(next)) if next.kind == LineKind::Text => {
            let (more, _) = text[next.start..next.end].split_once("**")?;
            plain(&format!("{rest} {more}"))
        }
        _ => return None,
    };
    Some(words.trim_end_matches(['.', ':']).to_owned())
}

/// The number a title or a paragraph starts with: `3.`, `2.1`, `6a`, `E8.`
/// A bare word is none, so a single capital needs its dot (`A. Costs`).
fn label(text: &str) -> Option<String> {
    let text = text.strip_prefix('§').unwrap_or(text).trim_start();
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .unwrap_or(text.len());
    let (word, rest) = text.split_at(end);
    let dotted = word.ends_with(['.', ')']) || rest.starts_with([')', ':']);
    let word = word.trim_end_matches('.');
    let digits = word.bytes().any(|b| b.is_ascii_digit());
    (is_label(word) && (digits || dotted) && (rest.is_empty() || !rest.starts_with(['-', '/'])))
        .then(|| word.to_owned())
}

/// `3`, `2.1`, `6a`, `A`, `E8`, `C2b`: what a section may be numbered.
pub(crate) fn is_label(word: &str) -> bool {
    let rest = word
        .strip_prefix(|c: char| c.is_ascii_uppercase())
        .unwrap_or(word);
    let lettered = rest.len() < word.len();
    let body = rest
        .strip_suffix(|c: char| c.is_ascii_lowercase())
        .unwrap_or(rest);
    if body.is_empty() {
        // A letter alone, not `Ab` and not `b`.
        return lettered && rest.is_empty();
    }
    body.len() <= 7
        && body.split('.').all(|part| {
            !part.is_empty() && part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit())
        })
}

/// GitHub's anchor for a heading: lower case, punctuation gone, blanks to
/// hyphens. Repeats get `-1`, `-2` where the page is read.
pub(crate) fn slug(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            ' ' => Some(' '),
            '-' | '_' => Some(c),
            // `is_alphanumeric` also takes `²` and `½`, which GitHub drops.
            c if c.is_alphanumeric() && (c.is_alphabetic() || c.is_ascii_digit()) => Some(c),
            _ => None,
        })
        .flat_map(char::to_lowercase)
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// Markdown as a reader sees it: no backticks, asterisks, tags, link targets
/// or backslashes, and single blanks.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut code = false;
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let next = at + c.len_utf8();
        let mut step = next;
        match c {
            '`' => code = !code,
            _ if code => out.push(c),
            '*' if touches(bytes, at) => {}
            '_' if edge(bytes, at) => {}
            '\\' if bytes.get(next).is_some_and(u8::is_ascii_punctuation) => {
                out.push(char::from(bytes[next]));
                step = next + 1;
            }
            '<' if bytes
                .get(next)
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'/')
                && text[next..].contains('>') =>
            {
                step = next + text[next..].find('>').unwrap_or(0) + 1;
            }
            '!' if bytes.get(next) == Some(&b'[') && link(&text[next..]).is_some() => {
                step = next + link(&text[next..]).map_or(0, |(_, length)| length);
            }
            '[' => match link(&text[at..]) {
                Some((words, length)) => {
                    out.push_str(&plain(words));
                    step = at + length;
                }
                None => out.push(c),
            },
            '&' => match ["&amp;", "&lt;", "&gt;", "&quot;"]
                .iter()
                .position(|entity| text[at..].starts_with(entity))
            {
                Some(which) => {
                    out.push(['&', '<', '>', '"'][which]);
                    step = at + ["&amp;", "&lt;", "&gt;", "&quot;"][which].len();
                }
                None => out.push(c),
            },
            c => out.push(c),
        }
        at = step;
    }
    blanks(&out)
}

/// An asterisk that marks emphasis stands next to a word on at least one side.
fn touches(bytes: &[u8], at: usize) -> bool {
    let blank = |b: Option<&u8>| b.is_none_or(u8::is_ascii_whitespace);
    !(blank(at.checked_sub(1).and_then(|i| bytes.get(i))) && blank(bytes.get(at + 1)))
}

/// An underscore that marks emphasis stands at the edge of a word.
fn edge(bytes: &[u8], at: usize) -> bool {
    let word = |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || !b.is_ascii());
    word(at.checked_sub(1).and_then(|i| bytes.get(i))) != word(bytes.get(at + 1))
}

/// `[words](target)` at the start of `text`: the words, and how long it is.
fn link(text: &str) -> Option<(&str, usize)> {
    let mut depth = 0_usize;
    for (at, b) in text.bytes().enumerate() {
        match b {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    let target = text[at + 1..].strip_prefix('(')?;
                    let end = target.find(')')?;
                    return Some((&text[1..at], at + 2 + end + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// Single blanks, straight quotes: how titles are compared.
pub(crate) fn blanks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.extend(word.chars().map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' | '\u{201e}' => '"',
            c => c,
        }));
    }
    out
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    fn slugs(text: &str) -> Vec<String> {
        Page::parse(text)
            .headings
            .into_iter()
            .map(|h| h.slug)
            .collect()
    }

    #[test]
    fn anchors_are_the_ones_github_makes() {
        assert_eq!(
            slugs(
                "# The `cargo dev` tool\n## Limits\n### Limits\n## Limits\n\
                 ## Ein eigenes Gateway betreiben\n## Größe & Maß\n## What's *new*?\n\
                 ## CR 605.3a — mana\n## [Rooms](x.md) and `snake_case`\n## Area in m²\n"
            ),
            [
                "the-cargo-dev-tool",
                "limits",
                "limits-1",
                "limits-2",
                "ein-eigenes-gateway-betreiben",
                "größe--maß",
                "whats-new",
                "cr-6053a--mana",
                "rooms-and-snake_case",
                "area-in-m",
            ]
        );
    }

    #[test]
    fn code_blocks_comments_and_front_matter_hold_no_headings() {
        let page = Page::parse(
            "---\nname: x\n# not one\n---\n# One\n```sh\n# a comment\n```\n~~~~\n# no\n~~~\n# no\n~~~~\n\
             <!--\n# hidden\n-->\n<!-- one line -->\n## Two ##\n#hash\n    # indented\nThree\n=====\n",
        );
        let titles: Vec<_> = page
            .headings
            .iter()
            .map(|h| (h.text.as_str(), h.level, h.line))
            .collect();
        assert_eq!(titles, [("One", 1, 5), ("Two", 2, 18), ("Three", 1, 21)]);
        assert_eq!(page.length, 22);
        assert_eq!(page.under(17).map(|h| h.line), Some(5));
        assert_eq!(page.under(2), None);
    }

    #[test]
    fn a_section_goes_by_the_number_it_starts_with() {
        let page = Page::parse(
            "# Rules\n## 1. One\n### 2.1 Two\n## 6a. Six\n## E8. Order\n## A. Costs\n## A word\n\
             ## 2026-12-09 entry\n\n3. **Three.** text\n   3. nested\n54 cards\n",
        );
        let labels: Vec<_> = page
            .labels
            .iter()
            .map(|(name, line)| (name.as_str(), *line))
            .collect();
        assert_eq!(
            labels,
            [
                ("1", 2),
                ("2.1", 3),
                ("3", 10),
                ("6a", 4),
                ("A", 6),
                ("E8", 5),
            ]
        );
        for (word, is) in [
            ("3", true),
            ("7.10", true),
            ("C2b", true),
            ("Q1", true),
            ("A", true),
            ("Rooms", false),
            ("b", false),
            ("", false),
            ("2026.1", false),
            ("1.", false),
        ] {
            assert_eq!(is_label(word), is, "{word}");
        }
    }

    #[test]
    fn a_title_in_bold_is_known_as_one() {
        let page = Page::parse(
            "# T\n**Where it `comes`\nfrom.** text\nand **not this**\n\n- **A list's.** x\n2. **Two** y\n",
        );
        assert_eq!(page.bold("Where it comes from"), Some(2));
        assert_eq!(page.bold("A list's"), Some(6));
        assert_eq!(page.bold("Two."), Some(7));
        assert_eq!(page.bold("not this"), None);
    }

    #[test]
    fn an_item_of_a_numbered_section_has_both_numbers() {
        let page = Page::parse("# L\n## 2. What you may do\n1. **Read.** All of it.\n2. Build.\n");
        assert_eq!(page.labels.get("2.2"), Some(&4));
        assert_eq!(page.labels.get("2"), Some(&2));
        assert_eq!(page.labels.get("2.3"), None);
    }

    #[test]
    fn anchors_by_hand_are_known() {
        let page = Page::parse("# T\n<a id=\"old-name\"></a>\n## New name\n");
        assert_eq!(page.anchored("old-name"), Some(Anchored::ByHand));
        assert_eq!(page.anchored("new-name"), Some(Anchored::Heading(1)));
        assert_eq!(page.anchored("nothing"), None);
    }

    #[test]
    fn titles_are_compared_as_they_are_read() {
        assert_eq!(
            plain("The **`dev`** tool’s  \\*star\\* <kbd>Esc</kbd> 2 * 3 &amp; _so_ on_it"),
            "The dev tool's *star* Esc 2 * 3 & so on_it"
        );
        assert_eq!(plain("a ![logo](x.png)[b [c]](d.md) [e]"), "a b [c] [e]");
    }
}
