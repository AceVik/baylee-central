//! Decides what every reference of a file means and whether it exists.

mod link;
mod named;
mod titles;

use crate::finding::{Finding, Kind, Repair};
use crate::page;
use crate::reference::{self, How, Named, Reference, Section, Target};
use crate::repository::{MOVED, Repository, Source};
use crate::section;

/// The repository that is checked and, where a checkout of it is at hand, the
/// other one.
#[derive(Clone, Copy)]
pub(crate) struct Check<'a> {
    pub(crate) here: &'a Repository,
    pub(crate) other: Option<&'a Repository>,
}

/// Words to write over a part of a file.
type Edit = (std::ops::Range<usize>, String);

/// What a file's references came to.
#[derive(Debug, Default)]
pub(crate) struct Checked {
    pub(crate) findings: Vec<Finding>,
    /// Pages of this repository the file leads to.
    pub(crate) leads: Vec<String>,
    /// How many references there were.
    pub(crate) references: usize,
    /// How many name the other repository, which is not at hand.
    pub(crate) unchecked: usize,
}

/// The page or pages a reference means.
enum Meant<'a> {
    Nothing,
    Unchecked,
    Pages {
        repository: &'a Repository,
        /// The likeliest first.
        pages: Vec<String>,
        /// Where the reference points after its repair.
        now: Option<String>,
    },
}

/// Where in the repositories a link or an address points.
enum Place<'a> {
    Elsewhere,
    Unchecked,
    In(&'a Repository, String),
}

struct File<'a> {
    check: Check<'a>,
    source: &'a Source,
    out: Checked,
}

impl<'a> Check<'a> {
    pub(crate) fn file(self, source: &'a Source) -> Checked {
        let references = reference::scan(&source.text, source.syntax);
        let mut file = File {
            check: self,
            source,
            out: Checked::default(),
        };
        let mut meant: Vec<Meant> = Vec::with_capacity(references.len());
        for reference in &references {
            let one = match &reference.target {
                Target::Link(href) if href.is_empty() => Meant::Nothing,
                Target::Link(href) => file.link(reference, href),
                Target::Page(named) => file.named(reference, named),
                Target::Here => {
                    file.alone(reference, &references, &meant);
                    Meant::Nothing
                }
            };
            if let Meant::Pages {
                repository, pages, ..
            } = &one
                && std::ptr::eq(*repository, self.here)
            {
                file.out.leads.extend(pages.first().cloned());
            }
            file.out.unchecked += usize::from(matches!(one, Meant::Unchecked));
            file.out.references += 1;
            meant.push(one);
        }
        file.out
    }

    /// How the other repository's pages are marked: `central:`.
    fn is_other(self, mark: &str) -> bool {
        self.here
            .config
            .other
            .as_ref()
            .is_some_and(|other| mark == other.name || other.url.rsplit('/').next() == Some(mark))
    }
}

/// A list for a message, not longer than a line.
fn some_of(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(4).map(String::as_str).collect();
    let more = names.len().saturating_sub(shown.len());
    let shown = shown.join(", ");
    if more > 0 {
        format!("{shown} and {more} more")
    } else {
        shown
    }
}

impl<'a> File<'a> {
    fn here(&self) -> &'a Repository {
        self.check.here
    }

    fn say(
        &mut self,
        at: &Reference,
        kind: Kind,
        what: impl Into<String>,
        says: impl Into<String>,
        repair: Option<Repair>,
    ) {
        self.out.findings.push(Finding {
            file: self.source.path.clone(),
            line: at.line,
            kind,
            what: what.into(),
            says: says.into(),
            repair,
            lines: None,
            lost: false,
        });
    }

    /// Says that a section did not arrive where its page went.
    fn say_lost(&mut self, at: &Reference, kind: Kind, what: &str, says: String) {
        self.say(at, kind, what, says, None);
        if let Some(finding) = self.out.findings.last_mut() {
            finding.lost = true;
        }
    }
}

fn moved(later: bool) -> Kind {
    if later { Kind::Waiting } else { Kind::Moved }
}

fn lost(page: &str, went: &[String], several: bool) -> String {
    let to = some_of(went);
    if several {
        format!(
            "{page} became {to}, and more than one section there may be meant; {MOVED} must say which"
        )
    } else {
        format!(
            "{page} became {to}, and none of them has that section; {MOVED} must say where it went"
        )
    }
}

/// A reference as it is written, on one line.
fn written(named: &Named, section: Option<&Section>) -> String {
    let mut out = String::new();
    if let Some(mark) = &named.mark {
        out.push_str(mark);
        out.push(':');
    }
    out.push_str(&named.path);
    if let Some(anchor) = &named.anchor {
        out.push('#');
        out.push_str(anchor);
    }
    if let Some((_, lines)) = &named.lines {
        out.push_str(lines);
    }
    if let Some(section) = section {
        out.push(' ');
        out.push_str(&sign(section));
    }
    out
}

fn sign(section: &Section) -> String {
    let text = page::blanks(&section.text);
    match section.how {
        How::Quoted => format!("§\"{text}\""),
        How::Said => format!("\"{text}\""),
        How::Bare => format!("§{text}"),
    }
}

/// A number that still finds its section in the page it went to.
fn keeps_number(repository: &Repository, page: &str, section: &Section) -> bool {
    section.how == How::Bare
        && repository
            .pages
            .get(page)
            .is_some_and(|page| page.labels.contains_key(&section.text))
}

/// The edits that give a section its whole title; `None` where it cannot be
/// quoted.
fn retitled(
    repository: &Repository,
    page: &str,
    section: &Section,
    title: &str,
) -> Option<Vec<Edit>> {
    if section.how == How::Bare {
        if keeps_number(repository, page, section) || section::begins(&section.rest, title) {
            return Some(Vec::new());
        }
        return (!title.contains('"'))
            .then(|| vec![(section.whole.clone(), format!("§\"{title}\""))]);
    }
    if page::plain(&section.text) == title {
        return Some(Vec::new());
    }
    (!title.contains('"')).then(|| vec![(section.inside.clone(), title.to_owned())])
}
