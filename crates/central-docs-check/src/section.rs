//! Looks a section up in a page, and follows `docs/moved.toml` to where a
//! page or section went.

use crate::page::{self, Anchored, Page};
use crate::reference::{How, Section};
use crate::repository::Repository;

/// What a page has for a section a reference names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hit {
    /// The section, by its full title or its number. The heading's position,
    /// or none for a numbered paragraph.
    Exact(Option<usize>),
    /// One heading it can only mean, named by a part of the title or in other
    /// letters.
    Inexact(usize),
    /// Several of those.
    Unclear(Vec<usize>),
    Nothing,
}

/// What is looked for in a page.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Wanted<'a> {
    Section(&'a Section),
    Anchor(&'a str),
}

impl Wanted<'_> {
    pub(crate) fn find(self, page: &Page) -> Hit {
        match self {
            Self::Anchor(anchor) => match page.anchored(anchor) {
                Some(Anchored::Heading(at)) => Hit::Exact(Some(at)),
                Some(Anchored::ByHand) => Hit::Exact(None),
                None => Hit::Nothing,
            },
            Self::Section(section) => match section.how {
                How::Quoted | How::Said => titled(page, section),
                How::Bare => bare(page, section),
            },
        }
    }

    /// Whether a rule of `docs/moved.toml` is about this section.
    fn is(self, title: &str) -> bool {
        match self {
            Self::Anchor(anchor) => page::slug(title) == anchor,
            Self::Section(section) => match section.how {
                How::Quoted | How::Said => title_of(section).0 == title,
                How::Bare => {
                    title.split([' ', '.']).next() == Some(section.text.as_str())
                        || begins(&page::plain(&section.rest), title)
                }
            },
        }
    }
}

/// The title a reference quotes, and whether it says that it is cut off.
fn title_of(section: &Section) -> (String, bool) {
    let title = page::plain(&section.text);
    let whole = title.trim_end_matches(['\u{2026}', '.', ' ']);
    let cut = title.ends_with('\u{2026}') || title.ends_with("...");
    if cut {
        (whole.to_owned(), true)
    } else {
        (title, false)
    }
}

fn titled(page: &Page, section: &Section) -> Hit {
    let (title, _) = title_of(section);
    if let Some(at) = page.headings.iter().position(|h| h.text == title) {
        return Hit::Exact(Some(at));
    }
    // A title that holds a quote ends a quotation too early.
    let rest = page::plain(&section.rest);
    let quoting = page.headings.iter().position(|heading| {
        heading.text.contains('"')
            && rest
                .strip_prefix(heading.text.as_str())
                .is_some_and(|after| after.starts_with(['"', '\\']))
    });
    if let Some(at) = quoting {
        return Hit::Exact(Some(at));
    }
    let wanted = title.to_lowercase();
    if wanted.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
        return Hit::Nothing;
    }
    let close = |heading: &page::Heading| {
        let text = heading.text.to_lowercase();
        // `Order` for `E8. Order`, and `Rooms` for `Rooms (beta.8)`.
        begins(&text, &wanted)
            || text.split_once(' ').is_some_and(|(label, rest)| {
                page::is_label(heading.text[..label.len()].trim_end_matches(['.', ')']))
                    && begins(rest, &wanted)
            })
    };
    choose(page, close)
}

fn choose(page: &Page, close: impl Fn(&page::Heading) -> bool) -> Hit {
    let mut found: Vec<usize> = page
        .headings
        .iter()
        .enumerate()
        .filter(|(_, heading)| close(heading))
        .map(|(at, _)| at)
        .collect();
    // A section is meant before the page that is called alike.
    if found.len() > 1 {
        found.retain(|at| page.headings[*at].level > 1);
    }
    match found.as_slice() {
        [] => Hit::Nothing,
        [one] => Hit::Inexact(*one),
        _ => Hit::Unclear(found),
    }
}

fn bare(page: &Page, section: &Section) -> Hit {
    if let Some(line) = page.labels.get(&section.text) {
        return Hit::Exact(page.headings.iter().position(|h| h.line == *line));
    }
    let rest = page::plain(&section.rest);
    let longest = page
        .headings
        .iter()
        .enumerate()
        .filter(|(_, heading)| begins(&rest, &heading.text))
        .max_by_key(|(_, heading)| heading.text.len());
    if let Some((at, _)) = longest {
        return Hit::Exact(Some(at));
    }
    if page::is_label(&section.text) {
        return Hit::Nothing;
    }
    let word = section.text.to_lowercase();
    choose(page, |heading| begins(&heading.text.to_lowercase(), &word))
}

/// `text` starts with `with`, which ends where a word does.
pub(crate) fn begins(text: &str, with: &str) -> bool {
    !with.is_empty()
        && text
            .strip_prefix(with)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
}

/// Where a page or a section is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Went {
    /// No rule is about it.
    Nowhere,
    To {
        page: String,
        /// The section's title there; none where the page is the section.
        heading: Option<String>,
        later: bool,
    },
    /// The rule says where the page went, and none of these pages has the
    /// section, or several sections there may be meant.
    Lost {
        pages: Vec<String>,
        several: bool,
        later: bool,
    },
}

/// Follows the rules from a page, or a section of it, to where it is now.
pub(crate) fn follow(repository: &Repository, page: &str, wanted: Option<Wanted>) -> Went {
    let mut went = step(repository, page, wanted);
    // A page may have moved again since.
    for _ in 0..8 {
        let Went::To {
            page: at,
            heading,
            later,
        } = &went
        else {
            return went;
        };
        let title = heading.as_ref().map(|title| Section {
            how: How::Quoted,
            text: title.clone(),
            rest: title.clone(),
            inside: 0..0,
            whole: 0..0,
        });
        if at == page {
            return went;
        }
        match step(repository, at, title.as_ref().map(Wanted::Section)) {
            Went::Nowhere => return went,
            Went::To {
                page,
                heading,
                later: also,
            } => {
                went = Went::To {
                    page,
                    heading,
                    later: *later || also,
                };
            }
            lost @ Went::Lost { .. } => return lost,
        }
    }
    went
}

fn step(repository: &Repository, page: &str, wanted: Option<Wanted>) -> Went {
    let rules = || repository.moves.iter().filter(|one| one.from == page);
    let title_in = |page: &str, title: &str| {
        repository
            .pages
            .get(page)
            .and_then(|page| page.headings.iter().find(|h| h.text == title))
            .is_some_and(|heading| heading.level > 1)
            .then(|| title.to_owned())
    };
    if let Some(wanted) = wanted
        && let Some(rule) = rules().find(|one| one.section.as_ref().is_some_and(|s| wanted.is(s)))
        && let Some(to) = rule.to.first()
    {
        let heading = rule
            .heading
            .clone()
            .or_else(|| rule.section.as_ref().and_then(|title| title_in(to, title)));
        return Went::To {
            page: to.clone(),
            heading,
            later: rule.later,
        };
    }
    let Some(rule) = rules().find(|one| one.section.is_none()) else {
        return Went::Nowhere;
    };
    let pages = repository.expand(&rule.to);
    let later = rule.later;
    let to = |page: &str, heading: Option<usize>| {
        let title = repository
            .pages
            .get(page)
            .and_then(|page| heading.and_then(|at| page.headings.get(at)))
            .filter(|heading| heading.level > 1)
            .map(|heading| heading.text.clone());
        Went::To {
            page: page.to_owned(),
            heading: title,
            later,
        }
    };
    let Some(wanted) = wanted else {
        return pages.first().map_or(Went::Nowhere, |page| to(page, None));
    };
    let hits: Vec<(&str, Hit)> = pages
        .iter()
        .filter_map(|page| Some((*page, wanted.find(repository.pages.get(*page)?))))
        .collect();
    let exact: Vec<_> = hits
        .iter()
        .filter_map(|(page, hit)| match hit {
            Hit::Exact(heading) => Some((*page, *heading)),
            _ => None,
        })
        .collect();
    let close: Vec<_> = hits
        .iter()
        .filter_map(|(page, hit)| match hit {
            Hit::Inexact(heading) => Some((*page, Some(*heading))),
            _ => None,
        })
        .collect();
    let lost = |several| Went::Lost {
        pages: pages.iter().map(|page| (*page).to_owned()).collect(),
        several,
        later,
    };
    let unclear = hits.iter().any(|(_, hit)| matches!(hit, Hit::Unclear(_)));
    match (exact.as_slice(), close.as_slice()) {
        ([(page, heading)], _) => to(page, *heading),
        ([], [(page, heading)]) if !unclear => to(page, *heading),
        ([], []) => lost(unclear),
        _ => lost(true),
    }
}

/// The pages whose text may have come from a page that moved: `page` is one
/// of those the rule names.
pub(crate) fn came_from<'a>(repository: &'a Repository, page: &str) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for rule in &repository.moves {
        let here = rule
            .to
            .iter()
            .any(|to| to == page || (to.ends_with('/') && page.starts_with(to.as_str())));
        if here && rule.from != page && !out.contains(&rule.from.as_str()) {
            out.push(&rule.from);
        }
    }
    out
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn repository(files: &[(&str, &str)]) -> Repository {
        let files = files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), Some((*text).to_owned())));
        Repository::assemble(Path::new("/"), files).expect("a repository")
    }

    fn section(how: How, text: &str) -> Section {
        Section {
            how,
            text: text.to_owned(),
            rest: text.to_owned(),
            inside: 0..0,
            whole: 0..0,
        }
    }

    fn hit(page: &str, how: How, text: &str) -> Hit {
        Wanted::Section(&section(how, text)).find(&Page::parse(page))
    }

    #[test]
    fn a_title_is_exact_a_part_of_one_or_unclear() {
        let page = "# Rooms and seats\n## Rooms (beta.8)\n## E8. Order\n## Limits, by day\n\
                    ## Limits, by hour\n## 3 Seats\n";
        assert_eq!(
            hit(page, How::Quoted, "Rooms (beta.8)"),
            Hit::Exact(Some(1))
        );
        assert_eq!(hit(page, How::Quoted, "Rooms"), Hit::Inexact(1));
        assert_eq!(hit(page, How::Quoted, "Rooms and\u{2026}"), Hit::Inexact(0));
        assert_eq!(hit(page, How::Quoted, "Order"), Hit::Inexact(2));
        assert_eq!(hit(page, How::Quoted, "Limits"), Hit::Unclear(vec![3, 4]));
        assert_eq!(hit(page, How::Quoted, "Room"), Hit::Nothing);
        assert_eq!(hit(page, How::Bare, "3"), Hit::Exact(Some(5)));
        assert_eq!(hit(page, How::Bare, "E8"), Hit::Exact(Some(2)));
        assert_eq!(hit(page, How::Bare, "4"), Hit::Nothing);
    }

    #[test]
    fn a_page_that_moved_twice_is_followed_to_its_end() {
        let repository = repository(&[
            (
                "docs/moved.toml",
                "[[moved]]\nfrom = \"docs/a.md\"\nto = \"docs/b.md\"\nlater = true\n\
                 [[moved]]\nfrom = \"docs/b.md\"\nsection = \"Old\"\nto = \"docs/c.md\"\n\
                 heading = \"New\"\n\
                 [[moved]]\nfrom = \"docs/c.md\"\nsection = \"Here\"\nto = \"docs/c.md\"\n\
                 heading = \"There\"\n",
            ),
            ("docs/b.md", "# B\n## Old\n"),
            ("docs/c.md", "# C\n## New\n## There\n"),
        ]);
        let went = |page, title| {
            let section = section(How::Quoted, title);
            follow(&repository, page, Some(Wanted::Section(&section)))
        };
        let to = |heading: &str, later| Went::To {
            page: "docs/c.md".to_owned(),
            heading: Some(heading.to_owned()),
            later,
        };
        assert_eq!(went("docs/a.md", "Old"), to("New", true));
        // A section may be called something else and stay where it is.
        assert_eq!(went("docs/c.md", "Here"), to("There", false));
        assert_eq!(went("docs/c.md", "New"), Went::Nowhere);
        assert_eq!(
            went("docs/a.md", "Gone"),
            Went::Lost {
                pages: vec!["docs/b.md".to_owned()],
                several: false,
                later: true
            }
        );
        assert_eq!(came_from(&repository, "docs/b.md"), ["docs/a.md"]);
    }
}
