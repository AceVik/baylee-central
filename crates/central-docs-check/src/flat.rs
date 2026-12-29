//! A file's text with its line breaks taken out where a sentence runs on.
//!
//! A reference is often broken over two lines, and in code the second one
//! starts with the marks of a comment again. So the text is joined: the marks
//! go, a sentence that runs on is held together by a blank, and every place
//! in the joined text still knows where it stands in the file, which is what
//! a rewrite needs.

use crate::page::{self, LineKind};

/// A sentence runs on in the next line.
const ON: char = ' ';
/// A paragraph ends, and the comment it stands in goes on.
pub(crate) const PARAGRAPH: char = '\n';
/// Whatever was being talked about ends here.
pub(crate) const BLOCK: char = '\u{c}';

/// How a kind of file marks its comments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Syntax {
    Markdown,
    /// `//`, `///`, `//!` and `/* … */`.
    Slashes,
    /// `#`.
    Hash,
    /// `--`.
    Dashes,
    /// `;`.
    Semicolon,
    /// No marks known.
    Plain,
}

/// Files whose content is data or not text at all.
const NOT_TEXT: [&str; 42] = [
    "png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "ico", "icns", "svg", "wav", "mp3", "opus",
    "ogg", "flac", "mp4", "webm", "bin", "wasm", "ttf", "otf", "woff", "woff2", "glb", "gz", "zst",
    "zip", "ivf", "json", "jsonl", "tsv", "csv", "lock", "txt", "snap", "tune", "bmn", "arr",
    "dck", "patch", "der", "pem",
];

impl Syntax {
    /// How the file at `path` is read; `None` where it is not.
    pub(crate) fn of(path: &str) -> Option<Self> {
        let name = path.rsplit('/').next().unwrap_or(path);
        let extension = match name.rsplit_once('.') {
            Some((before, extension)) if !before.is_empty() => extension,
            // `.gitignore`, `Dockerfile`, `deploy-hook`
            _ => return Some(Self::Hash),
        };
        if NOT_TEXT.contains(&extension) {
            return None;
        }
        Some(match extension {
            "md" => Self::Markdown,
            "rs" | "ts" | "tsx" | "js" | "mjs" | "jsx" | "css" | "wgsl" | "wesl" | "proto"
            | "swift" | "kt" | "kts" | "java" | "gradle" | "mm" => Self::Slashes,
            "toml" | "yml" | "yaml" | "py" | "sh" | "ftl" | "service" | "socket" | "timer"
            | "conf" | "caddy" | "nft" | "example" | "sudoers" | "sed" => Self::Hash,
            "sql" => Self::Dashes,
            "iss" => Self::Semicolon,
            _ => Self::Plain,
        })
    }

    /// Where the words of a comment line start; `None` where `line`, which
    /// has no blanks before it, is no comment.
    pub(crate) fn words(self, line: &str) -> Option<usize> {
        let marks: &[&str] = match self {
            Self::Slashes => &["//!", "///", "//", "/**", "/*!", "/*", "*/", "* ", "*"],
            Self::Hash if line.starts_with("#[") || line.starts_with("#!") => return None,
            Self::Hash => &["#"],
            Self::Dashes => &["--"],
            Self::Semicolon => &[";"],
            Self::Markdown | Self::Plain => return None,
        };
        let mark = marks.iter().find(|mark| line.starts_with(**mark))?;
        let mut at = mark.len();
        if self == Self::Hash {
            at = line.bytes().take_while(|b| *b == b'#').count();
        }
        Some(at + (line.len() - at - line[at..].trim_start().len()))
    }

    /// A line of code that ends in a comment, which the next line may go on.
    fn trails(self, line: &str) -> bool {
        match self {
            Self::Slashes => line
                .match_indices("//")
                .any(|(at, _)| !line[..at].ends_with(':')),
            Self::Hash => line.contains(" # "),
            Self::Dashes => line.contains(" -- "),
            Self::Semicolon | Self::Markdown | Self::Plain => false,
        }
    }
}

/// The joined text and the way back into the file.
#[derive(Debug, Default)]
pub(crate) struct Flat {
    pub(crate) text: String,
    /// Where each piece starts, in the joined text and in the file.
    pieces: Vec<(usize, usize)>,
    /// The joined text's offsets that lie in a Markdown code block.
    code: Vec<(usize, usize)>,
}

impl Flat {
    pub(crate) fn of(text: &str, syntax: Syntax) -> Self {
        let mut flat = Self {
            text: String::with_capacity(text.len()),
            ..Self::default()
        };
        if syntax == Syntax::Markdown {
            flat.markdown(text);
        } else {
            flat.source(text, syntax);
        }
        flat
    }

    fn push(&mut self, before: char, words: &str, at: usize) {
        if !self.pieces.is_empty() {
            self.text.push(before);
        }
        self.pieces.push((self.text.len(), at));
        self.text.push_str(words);
    }

    fn markdown(&mut self, text: &str) {
        let mut before = LineKind::Blank;
        for line in page::lines(text) {
            if line.kind != LineKind::Blank {
                let whole = &text[line.start..line.end];
                let quoted = if line.kind == LineKind::Code {
                    whole
                } else {
                    whole.trim_start_matches([' ', '\t', '>'])
                };
                let words = quoted.trim();
                let at = line.start
                    + (whole.len() - quoted.len())
                    + (quoted.len() - quoted.trim_start().len());
                let on = line.kind == LineKind::Text
                    && matches!(before, LineKind::Text | LineKind::Item);
                let within = line.kind == before && line.kind == LineKind::Hidden;
                self.push(if on || within { ON } else { BLOCK }, words, at);
                if line.kind == LineKind::Code {
                    self.code
                        .push((self.text.len() - words.len(), self.text.len()));
                }
            }
            before = line.kind;
        }
    }

    fn source(&mut self, text: &str, syntax: Syntax) {
        #[derive(PartialEq)]
        enum Before {
            Nothing,
            Comment,
            /// A comment with nothing on the line.
            Empty,
            Code,
            /// Code that ends in a comment.
            Trailing,
            /// A string that goes on in the next line.
            Open,
        }
        let mut before = Before::Nothing;
        let mut start = 0;
        for whole in text.split_inclusive('\n') {
            let line = whole.trim_end();
            let trimmed = line.trim_start();
            let at = start + line.len() - trimmed.len();
            start += whole.len();
            if trimmed.is_empty() {
                before = Before::Nothing;
                continue;
            }
            let words = syntax.words(trimmed);
            // A string over several lines: `"… \n\` or `"… \`.
            let open = trimmed.ends_with('\\');
            let shown = trimmed[words.unwrap_or(0)..]
                .trim_end_matches('\\')
                .trim_end_matches(if open { "\\n" } else { "\0" })
                .trim_end();
            if words.is_some() && shown.is_empty() {
                before = match before {
                    Before::Comment | Before::Empty => Before::Empty,
                    _ => Before::Nothing,
                };
                continue;
            }
            let joint = match (&before, words) {
                (Before::Comment | Before::Trailing, Some(_)) | (Before::Open, _) => ON,
                (Before::Empty, Some(_)) => PARAGRAPH,
                _ => BLOCK,
            };
            self.push(joint, shown, at + words.unwrap_or(0));
            before = match words {
                _ if open => Before::Open,
                Some(_) => Before::Comment,
                None if syntax.trails(trimmed) => Before::Trailing,
                None => Before::Code,
            };
        }
    }

    /// Where the character at `at` of the joined text stands in the file.
    pub(crate) fn place(&self, at: usize) -> usize {
        let piece = self
            .pieces
            .partition_point(|(start, _)| *start <= at)
            .saturating_sub(1);
        self.pieces
            .get(piece)
            .map_or(at, |(start, file)| file + (at - start))
    }

    /// The bytes of the file a range of the joined text covers.
    pub(crate) fn span(&self, from: usize, to: usize) -> std::ops::Range<usize> {
        if to <= from {
            let at = self.place(from);
            return at..at;
        }
        self.place(from)..self.place(to - 1) + 1
    }

    /// Whether `at` lies in a Markdown code block.
    pub(crate) fn in_code(&self, at: usize) -> bool {
        let after = self.code.partition_point(|(start, _)| *start <= at);
        after > 0 && at < self.code[after - 1].1
    }
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    fn joined(text: &str, syntax: Syntax) -> String {
        Flat::of(text, syntax)
            .text
            .replace(BLOCK, "|")
            .replace(PARAGRAPH, "¶")
    }

    #[test]
    fn a_comment_runs_on_and_code_ends_it() {
        assert_eq!(
            joined(
                "//! One\n//! two\n//!\n//! three\n\nfn a() {} // four\n    // five\nlet b;\n/* six\n * seven\n */\n",
                Syntax::Slashes
            ),
            "One two¶three|fn a() {} // four five|let b;|six seven"
        );
        assert_eq!(
            joined("# a\n#   b\nkey = 1 # c\n# d\n", Syntax::Hash),
            "a b|key = 1 # c d"
        );
        assert_eq!(
            joined("-- a\n-- b\nSELECT 1;\n", Syntax::Dashes),
            "a b|SELECT 1;"
        );
    }

    #[test]
    fn a_string_over_several_lines_runs_on() {
        assert_eq!(
            joined(
                "let a = \"//! in (`docs/a.md`\\n\\\n         //! §\\\"B\\\").\\n\\\n         \";\n",
                Syntax::Slashes
            ),
            "let a = \"//! in (`docs/a.md` §\\\"B\\\"). \";"
        );
    }

    #[test]
    fn markdown_joins_paragraphs_and_nothing_else() {
        assert_eq!(
            joined(
                "# T\na\nb\n\nc\n- d\n  e\n- f\n| g |\n| h |\n> i\n> j\n```\nk\n```\n",
                Syntax::Markdown
            ),
            "# T|a b|c|- d e|- f|| g ||| h ||i j|```|k|```"
        );
    }

    #[test]
    fn every_place_leads_back_into_the_file() {
        let text = "  /// one `ä`\n  /// two\n";
        let flat = Flat::of(text, Syntax::Slashes);
        assert_eq!(flat.text, "one `ä` two");
        let two = flat.text.find("two").expect("joined");
        assert_eq!(&text[flat.span(two, two + 3)], "two");
        let all = flat.span(0, flat.text.len());
        assert_eq!(&text[all], "one `ä`\n  /// two");
        let umlaut = flat.text.find('ä').expect("joined");
        assert_eq!(&text[flat.span(umlaut, umlaut + 2)], "ä");
    }

    #[test]
    fn the_file_s_kind_decides_what_is_read() {
        assert_eq!(Syntax::of("a/b.rs"), Some(Syntax::Slashes));
        assert_eq!(Syntax::of("docs/a.md"), Some(Syntax::Markdown));
        assert_eq!(Syntax::of(".gitignore"), Some(Syntax::Hash));
        assert_eq!(Syntax::of("ops/deploy-hook"), Some(Syntax::Hash));
        assert_eq!(Syntax::of("NOTICE"), Some(Syntax::Hash));
        assert_eq!(Syntax::of("a.b/c.png"), None);
        assert_eq!(Syntax::of("x.html"), Some(Syntax::Plain));
    }
}
