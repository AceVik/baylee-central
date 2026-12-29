//! Sections, named with a page or alone.

use super::{File, Meant, keeps_number, moved, retitled, sign, some_of};
use crate::finding::{Kind, Pass, Repair};
use crate::flat::Syntax;
use crate::near;
use crate::page;
use crate::reference::{How, Reference, Section};
use crate::repository::{Repository, starts_with_any};
use crate::section::{self, Hit, Wanted, Went};

/// The best a list of pages has for a section.
enum Best {
    Found,
    Close(String, String),
    Unclear(String, Vec<String>),
    Nothing,
}

fn find(repository: &Repository, pages: &[String], section: &Section) -> Best {
    let mut best = Best::Nothing;
    for name in pages {
        let Some(page) = repository.pages.get(name) else {
            continue;
        };
        let title = |at: &usize| page.headings[*at].text.clone();
        match Wanted::Section(section).find(page) {
            Hit::Exact(_) => return Best::Found,
            Hit::Inexact(at) if !matches!(best, Best::Close(..)) => {
                best = Best::Close(name.clone(), title(&at));
            }
            Hit::Unclear(found) if matches!(best, Best::Nothing) => {
                best = Best::Unclear(name.clone(), found.iter().map(title).collect());
            }
            _ => {}
        }
    }
    best
}

/// Where a section alone was looked for.
#[derive(Default)]
struct Search<'a> {
    /// The first that comes close.
    close: Option<(&'a Repository, Best)>,
    /// The pages of this repository that do not have it.
    tried: Vec<String>,
}

impl<'a> Search<'a> {
    /// Whether one of the pages has the section.
    fn look(&mut self, repository: &'a Repository, pages: &[String], section: &Section) -> bool {
        match find(repository, pages, section) {
            Best::Found => return true,
            Best::Nothing => {}
            close if self.close.is_none() => self.close = Some((repository, close)),
            _ => {}
        }
        false
    }
}

/// The names of the sections of laws and licences, which are no pages.
fn is_law(name: &str) -> bool {
    const LAWS: [&str; 18] = [
        "AGPL", "GPL", "LGPL", "MPL", "OFL", "CR", "RFC", "GDPR", "DSGVO", "BGB", "DDG", "TDDDG",
        "MStV", "UrhG", "HGB", "UWG", "CC", "LICENSE",
    ];
    let word = name.split(['-', '_', '.']).next().unwrap_or(name);
    LAWS.contains(&word)
}

/// Whether the page says these words somewhere.
pub(super) fn quotes(repository: &Repository, page: &str, words: &str) -> bool {
    let Ok(at) = repository
        .sources
        .binary_search_by(|source| source.path.as_str().cmp(page))
    else {
        // A page that is not read cannot be held against its quotation.
        return true;
    };
    let squeezed = |text: &str| page::blanks(&text.replace(['*', '`'], "")).to_lowercase();
    squeezed(&repository.sources[at].text).contains(&squeezed(words))
}

impl<'a> File<'a> {
    /// Checks a section against the pages it may be in.
    pub(super) fn section(
        &mut self,
        at: &Reference,
        repository: &'a Repository,
        pages: &[String],
        section: &Section,
        what: &str,
    ) {
        match find(repository, pages, section) {
            Best::Found => {}
            Best::Close(page, title) => self.inexact(at, repository, &page, section, &title, what),
            Best::Unclear(page, titles) => self.unclear(at, &page, &titles, what),
            Best::Nothing => {
                // Said without the sign, it may be a sentence of the page.
                if section.how == How::Said && quotes(repository, &pages[0], &section.text) {
                    return;
                }
                let near = self.near_title(repository, pages, section);
                self.say(
                    at,
                    Kind::Section,
                    what,
                    format!("{} has no such section; {near}", pages[0]),
                    None,
                );
            }
        }
    }

    fn inexact(
        &mut self,
        at: &Reference,
        repository: &Repository,
        page: &str,
        section: &Section,
        title: &str,
        what: &str,
    ) {
        let repair = retitled(repository, page, section, title).map(|edits| Repair {
            pass: Pass::Exact,
            edits,
        });
        self.say(
            at,
            Kind::Inexact,
            what,
            format!("the whole title is §\"{title}\" in {page}"),
            repair,
        );
    }

    fn unclear(&mut self, at: &Reference, page: &str, titles: &[String], what: &str) {
        let titles: Vec<String> = titles.iter().map(|title| format!("§\"{title}\"")).collect();
        self.say(
            at,
            Kind::Inexact,
            what,
            format!("{page} has several like it: {}", some_of(&titles)),
            None,
        );
    }

    /// The nearest title: the same one in another page, one like it in the
    /// pages meant, one like it anywhere.
    pub(super) fn near_title(
        &self,
        repository: &Repository,
        pages: &[String],
        section: &Section,
    ) -> String {
        let title = page::plain(&section.text);
        let elsewhere = |repository: &Repository| {
            repository
                .titled(&title)
                .iter()
                .find(|(page, _)| !starts_with_any(page, &repository.config.skip))
                .map(|(page, line)| format!("{page}:{line}"))
        };
        if section.how != How::Bare {
            // Many pages set a paragraph's title in bold: it reads like a
            // section and has no anchor.
            let bold = |page: &String| {
                let line = repository.pages.get(page)?.bold(&title)?;
                Some(format!(
                    "{page}:{line} has it in bold, which is no section; make it a heading"
                ))
            };
            if let Some(says) = pages.iter().find_map(bold) {
                return says;
            }
            if let Some(place) = elsewhere(repository) {
                return format!("{place} has it");
            }
            if let Some(other) = self.check.other
                && !std::ptr::eq(other, repository)
                && let Some(place) = elsewhere(other)
            {
                return format!("{}:{place} has it", other.config.name);
            }
        }
        let among = pages.iter().filter_map(|page| {
            let found = repository.pages.get(page)?;
            Some(
                found
                    .headings
                    .iter()
                    .map(move |h| (h.text.as_str(), (page.as_str(), h.line))),
            )
        });
        let near = near::nearest(&title, among.flatten(), 0.45).or_else(|| {
            let all = repository
                .titles()
                .filter(|(_, page, _)| !starts_with_any(page, &repository.config.skip))
                .map(|(title, page, line)| (title, (page, line)));
            near::nearest(&title, all, 0.6)
        });
        near.map_or_else(
            || "nothing is called like it".to_owned(),
            |(title, (page, line))| format!("nearest: §\"{title}\" ({page}:{line})"),
        )
    }

    /// A section with no page before it.
    pub(super) fn alone(&mut self, at: &Reference, references: &[Reference], meant: &[Meant<'a>]) {
        let Some(section) = &at.section else {
            return;
        };
        // In code, a title that is only a placeholder stands for any section.
        let any = section.text.starts_with('{') && section.text.ends_with('}');
        if any || !section.text.contains(char::is_alphanumeric) {
            return;
        }
        let what = sign(section);
        if let Some(name) = &at.nickname {
            if !is_law(name) {
                let what = format!("{name} {what}");
                self.say(
                    at,
                    Kind::Unnamed,
                    what,
                    "no page here goes by that name",
                    None,
                );
            }
            return;
        }
        let mut search = Search::default();
        let last = at.before.and_then(|before| meant.get(before));
        if self.in_the_last_page(at, section, last, &mut search)
            || self.in_this_page(at, section, &mut search)
        {
            return;
        }
        if section.how == How::Bare {
            // A number says nothing about whose it is.
            let says = "no page is named with it, so nobody can look it up";
            self.say(at, Kind::Unnamed, what, says, None);
            return;
        }
        self.in_likely_pages(at, section, references, meant, search);
    }

    /// Looks in the page the text named last. True: all is said.
    fn in_the_last_page(
        &mut self,
        at: &Reference,
        section: &Section,
        last: Option<&Meant<'a>>,
        search: &mut Search<'a>,
    ) -> bool {
        let (repository, pages, now) = match last {
            Some(Meant::Pages {
                repository,
                pages,
                now,
            }) => (*repository, pages, now),
            Some(Meant::Unchecked) => {
                self.out.unchecked += 1;
                return true;
            }
            Some(Meant::Nothing) | None => return false,
        };
        let went = section::follow(repository, &pages[0], Some(Wanted::Section(section)));
        if let Went::To {
            page,
            heading,
            later,
        } = went
        {
            self.elsewhere(
                at,
                section,
                now.as_deref(),
                &page,
                heading.as_deref(),
                later,
            );
            return true;
        }
        if search.look(repository, pages, section) {
            return true;
        }
        if at.chained && section.how == How::Bare {
            self.settle(at, repository, pages, section, std::mem::take(search).close);
            return true;
        }
        if std::ptr::eq(repository, self.here()) {
            search.tried.clone_from(pages);
        }
        false
    }

    /// Looks in this page, and in the ones its text came from.
    fn in_this_page(&mut self, at: &Reference, section: &Section, search: &mut Search<'a>) -> bool {
        if self.source.syntax != Syntax::Markdown {
            return false;
        }
        let here = self.here();
        let own = &self.source.path;
        if search.look(here, std::slice::from_ref(own), section) {
            return true;
        }
        for old in section::came_from(here, own) {
            if let Went::To {
                page,
                heading,
                later,
            } = section::follow(here, old, Some(Wanted::Section(section)))
            {
                self.elsewhere(at, section, Some(own), &page, heading.as_deref(), later);
                return true;
            }
        }
        search.tried.push(own.clone());
        false
    }

    /// Looks in the pages this folder's files mean, then, in code, in every
    /// page the file names: its head often says which one is meant below.
    fn in_likely_pages(
        &mut self,
        at: &Reference,
        section: &Section,
        references: &[Reference],
        meant: &[Meant<'a>],
        mut search: Search<'a>,
    ) {
        let here = self.here();
        let mut likely = std::mem::take(&mut search.tried);
        for home in &here.config.homes {
            if starts_with_any(&self.source.path, &home.under) {
                likely.extend(here.expand(&home.pages).into_iter().map(str::to_owned));
            }
        }
        if self.source.syntax != Syntax::Markdown {
            for (reference, one) in references.iter().zip(meant) {
                if let Meant::Pages {
                    repository, pages, ..
                } = one
                    && std::ptr::eq(*repository, here)
                    && reference.nickname.is_none()
                {
                    likely.extend(pages.iter().cloned());
                }
            }
        }
        for page in likely {
            if search.tried.contains(&page) {
                continue;
            }
            // Nothing here says the old name, so nothing has to change.
            let went = section::follow(here, &page, Some(Wanted::Section(section)));
            if matches!(went, Went::To { .. })
                || search.look(here, std::slice::from_ref(&page), section)
            {
                return;
            }
            search.tried.push(page);
        }
        self.settle(at, here, &search.tried, section, search.close);
    }

    /// Says what is left when no page had the section as it is named.
    fn settle(
        &mut self,
        at: &Reference,
        repository: &'a Repository,
        pages: &[String],
        section: &Section,
        close: Option<(&'a Repository, Best)>,
    ) {
        let what = sign(section);
        match close {
            Some((repository, Best::Close(page, title))) => {
                self.inexact(at, repository, &page, section, &title, &what);
            }
            Some((_, Best::Unclear(page, titles))) => self.unclear(at, &page, &titles, &what),
            _ => {
                let near = self.near_title(repository, pages, section);
                let says = if pages.is_empty() {
                    format!("names no page, and nothing here says which one is meant; {near}")
                } else {
                    format!("not in {}; {near}", some_of(pages))
                };
                self.say(at, Kind::Section, what, says, None);
            }
        }
    }

    /// A section alone that went to another page than the one it stands with:
    /// it needs that page's name before it.
    fn elsewhere(
        &mut self,
        at: &Reference,
        section: &Section,
        with: Option<&str>,
        page: &str,
        heading: Option<&str>,
        later: bool,
    ) {
        let here = self.here();
        let whole = section.whole.clone();
        let named = self.styled("", page);
        let mut edits = Vec::new();
        match heading {
            None if keeps_number(here, page, section) => {
                if with != Some(page) {
                    edits.push((whole.start..whole.start, format!("`{named}` ")));
                }
            }
            None => edits.push((whole, format!("`{named}`"))),
            Some(title) => {
                if with != Some(page) {
                    edits.push((whole.start..whole.start, format!("`{named}` ")));
                }
                match retitled(here, page, section, title) {
                    Some(more) => edits.extend(more),
                    None => edits.clear(),
                }
            }
        }
        if edits.is_empty() && with == Some(page) {
            return;
        }
        let repair = (!edits.is_empty()).then_some(Repair {
            pass: Pass::Moved,
            edits,
        });
        let shown = heading.map_or(named.clone(), |title| format!("{named} §\"{title}\""));
        self.say(
            at,
            moved(later),
            sign(section),
            format!("is now {shown}"),
            repair,
        );
    }
}
