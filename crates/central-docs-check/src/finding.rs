//! What the check says about a place, and how it can be put right.

use std::ops::Range;

/// What is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// A link to a file that does not exist.
    Link,
    /// A link to a place in a page that the page does not have.
    Anchor,
    /// A page named by its path that does not exist.
    Page,
    /// A section that no page it may mean has.
    Section,
    /// A section named by a part of its title, or in other letters.
    Inexact,
    /// A page and a line number.
    Line,
    /// A page or section that `docs/moved.toml` says went elsewhere.
    Moved,
    /// A page or section that code reads and that is gone.
    Read,
    /// `docs/moved.toml` itself is wrong.
    Rule,
    /// The same as `Moved`, where the rule says the references come later.
    Waiting,
    /// A section of something that is no page here.
    Unnamed,
    /// A page that does not begin the way the style guide asks.
    Opening,
    /// A page or section over its length, or close to it.
    Length,
    /// A date in a page that says how things are.
    Date,
    /// A page nothing leads to.
    Alone,
}

impl Kind {
    pub(crate) const ALL: [Self; 15] = [
        Self::Link,
        Self::Anchor,
        Self::Page,
        Self::Section,
        Self::Inexact,
        Self::Line,
        Self::Moved,
        Self::Read,
        Self::Rule,
        Self::Waiting,
        Self::Unnamed,
        Self::Opening,
        Self::Length,
        Self::Date,
        Self::Alone,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Anchor => "anchor",
            Self::Page => "page",
            Self::Section => "section",
            Self::Inexact => "inexact",
            Self::Line => "line",
            Self::Moved => "moved",
            Self::Read => "read",
            Self::Rule => "rule",
            Self::Waiting => "waiting",
            Self::Unnamed => "unnamed",
            Self::Opening => "opening",
            Self::Length => "length",
            Self::Date => "date",
            Self::Alone => "alone",
        }
    }

    pub(crate) fn about(self) -> &'static str {
        match self {
            Self::Link => "links to a file that does not exist",
            Self::Anchor => "links to a place its page does not have",
            Self::Page => "pages named by path that do not exist here",
            Self::Section => "sections that do not exist",
            Self::Inexact => "sections named by a part of their title",
            Self::Line => "pages named with a line number, which drifts",
            Self::Moved => "old names of what moved",
            Self::Read => "pages or sections that code reads and that are gone",
            Self::Rule => "wrong lines of docs/moved.toml",
            Self::Waiting => "old names that are still accepted",
            Self::Unnamed => "sections of something that is no page here",
            Self::Opening => "pages without the opening of the style guide",
            Self::Length => "pages and sections too long, or close to it",
            Self::Date => "dates in pages that say how things are",
            Self::Alone => "pages nothing leads to",
        }
    }

    /// Whether it stops the gate. The others are advice.
    pub(crate) fn stops(self) -> bool {
        self < Self::Waiting
    }
}

/// Which pass of `fix` a repair belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    /// What `docs/moved.toml` knows.
    Moved,
    /// A part of a title becomes the whole title.
    Exact,
    /// A page of the other repository gets its mark.
    Mark,
    /// A line number becomes the section it stood in.
    Lines,
}

/// A change to a file that puts a finding right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Repair {
    pub(crate) pass: Pass,
    /// Byte ranges of the file and what comes in their place.
    pub(crate) edits: Vec<(Range<usize>, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) kind: Kind,
    /// What the place names, as it is written there.
    pub(crate) what: String,
    /// What is wrong with it, and the nearest thing that exists.
    pub(crate) says: String,
    pub(crate) repair: Option<Repair>,
    /// The page and the lines of it a `Line` names, to find their sections.
    pub(crate) lines: Option<Lines>,
    /// A section of a page that moved, which is in none of the pages it became.
    pub(crate) lost: bool,
}

/// A page named with line numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lines {
    /// The page, from the top of this repository.
    pub(crate) page: String,
    /// As written: `:12-14, :20`.
    pub(crate) numbers: String,
    /// Where the reference stands in the file, its numbers included.
    pub(crate) span: Range<usize>,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}: [{}] {}: {}",
            self.file,
            self.line,
            self.kind.name(),
            self.what,
            self.says
        )
    }
}
