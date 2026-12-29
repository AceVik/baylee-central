//! Pages named by their path, in a text or in code.

use super::titles::quotes;
use super::{Edit, File, Meant, Place, keeps_number, lost, moved, retitled, written};
use crate::finding::{Kind, Lines, Pass, Repair};
use crate::flat::Syntax;
use crate::page;
use crate::path;
use crate::reference::{How, Named, Reference};
use crate::repository::Repository;
use crate::section::{self, Wanted, Went};

impl<'a> File<'a> {
    /// The pages a path may mean, seen from this file: from the top of the
    /// repository, from the file's folder or one above it, or the one page
    /// whose path ends like that.
    fn candidates(&self, named: &str) -> Vec<String> {
        let here = self.here();
        let whole = named.contains('/');
        let mut ways = Vec::new();
        if whole {
            ways.push(path::join("", named));
        }
        let mut folder = path::folder(&self.source.path);
        while !folder.is_empty() {
            ways.push(path::join(folder, named));
            folder = path::folder(folder);
        }
        ways.push(path::join("", named));
        let known = |path: &String| here.pages.contains_key(path) || here.is_moved(path);
        let mut out: Vec<String> = Vec::new();
        for way in ways.into_iter().flatten().filter(known) {
            if !out.contains(&way) {
                out.push(way);
            }
        }
        if out.is_empty() || !whole {
            let tail = format!("/{}", named.trim_start_matches("./"));
            for page in here.named(path::name(named)) {
                if page.ends_with(&tail) && !out.contains(page) {
                    out.push(page.clone());
                }
            }
        }
        out
    }

    pub(super) fn named(&mut self, at: &Reference, named: &Named) -> Meant<'a> {
        let what = written(named, at.section.as_ref());
        if named.path.contains("://") {
            return match self.check.address(&named.path) {
                Place::Elsewhere => Meant::Nothing,
                Place::Unchecked => Meant::Unchecked,
                Place::In(repository, path) => self.at_the_top(at, named, repository, &path, &what),
            };
        }
        if let Some(path) = named.path.strip_prefix("/blob/main/") {
            // Code puts the repository before it, so either may be meant.
            let repositories = [Some(self.here()), self.check.other];
            let found = repositories
                .into_iter()
                .flatten()
                .find(|repository| repository.files.contains(path));
            return match (found, self.check.other) {
                (Some(repository), _) => self.at_the_top(at, named, repository, path, &what),
                (None, None) => Meant::Unchecked,
                (None, Some(_)) => self.at_the_top(at, named, self.here(), path, &what),
            };
        }
        if named.path.starts_with('/') {
            return Meant::Nothing;
        }
        if named
            .mark
            .as_ref()
            .is_some_and(|mark| self.check.is_other(mark))
        {
            return match self.check.other {
                None => Meant::Unchecked,
                Some(other) => self.at_the_top(at, named, other, &named.path, &what),
            };
        }
        let pages = self.candidates(&named.path);
        if pages.is_empty() {
            self.no_page(at, named, &what);
            return Meant::Nothing;
        }
        self.page(at, named, self.here(), pages, &what)
    }

    /// A page named by its whole path from the top of a repository.
    fn at_the_top(
        &mut self,
        at: &Reference,
        named: &Named,
        repository: &'a Repository,
        path: &str,
        what: &str,
    ) -> Meant<'a> {
        if repository.pages.contains_key(path) || repository.is_moved(path) {
            return self.page(at, named, repository, vec![path.to_owned()], what);
        }
        let near = self.near_file(repository, path);
        let name = &repository.config.name;
        self.say(
            at,
            Kind::Page,
            what,
            format!("{name} has no such page; {near}"),
            None,
        );
        Meant::Nothing
    }

    fn no_page(&mut self, at: &Reference, named: &Named, what: &str) {
        let here = self.here();
        if let (Some(other), Some(repository)) = (&here.config.other, self.check.other)
            && let Some(path) = path::join("", &named.path)
            && (repository.pages.contains_key(&path) || repository.is_moved(&path))
        {
            let mark = format!("{}:{path}", other.name);
            // The sign says whose page it is; what follows it stays.
            let start = at.span.start..at.span.start + named.path.len();
            let repair = (named.mark.is_none() && !named.string).then(|| Repair {
                pass: Pass::Mark,
                edits: vec![(start, mark.clone())],
            });
            self.say(
                at,
                Kind::Page,
                what,
                format!("is a page of {}; write {mark}", other.name),
                repair,
            );
            return;
        }
        // A name alone may be any file a program writes; with a folder of ours
        // before it or a section behind it, it is a page.
        let meant = here.has_top(&named.path)
            || at.section.as_ref().is_some_and(|s| s.how != How::Said)
            || named.anchor.is_some()
            || named.lines.is_some();
        if !meant {
            return;
        }
        let near = self.near_file(here, &named.path);
        self.say(
            at,
            Kind::Page,
            what,
            format!("there is no such page; {near}"),
            None,
        );
    }

    fn page(
        &mut self,
        at: &Reference,
        named: &Named,
        repository: &'a Repository,
        pages: Vec<String>,
        what: &str,
    ) -> Meant<'a> {
        let section = at.section.as_ref();
        let wanted = section
            .map(Wanted::Section)
            .or(named.anchor.as_deref().map(Wanted::Anchor));
        let now = match section::follow(repository, &pages[0], wanted) {
            Went::To {
                page,
                heading,
                later,
            } => {
                let title = heading.as_deref();
                let shown = title.map_or(page.clone(), |title| format!("{page} §\"{title}\""));
                let (says, repair) = if named.string {
                    (
                        format!(
                            "is now {shown}; something in the code may read it, so change it by hand"
                        ),
                        None,
                    )
                } else {
                    let repair = self.renamed(at, named, repository, &page, title);
                    (format!("is now {shown}"), repair)
                };
                self.say(at, moved(later), what, says, repair);
                Some(page)
            }
            Went::Lost {
                pages: went,
                several,
            } => self.lost_section(at, named, repository, &pages[0], &went, several, what),
            Went::Nowhere => {
                if let Some(section) = section {
                    self.section(at, repository, &pages, section, what);
                } else if let Some(anchor) = &named.anchor
                    && let Some(found) = repository.pages.get(&pages[0])
                    && found.anchored(anchor).is_none()
                {
                    self.no_anchor(at, repository, &pages[0], anchor, false, what);
                }
                if let Some((line, numbers)) = &named.lines {
                    let under = repository
                        .pages
                        .get(&pages[0])
                        .and_then(|page| page.under(*line))
                        .map_or_else(String::new, |heading| {
                            format!("; today that line stands under §\"{}\"", heading.text)
                        });
                    self.say(
                        at,
                        Kind::Line,
                        what,
                        format!("a line number drifts with every change; name the section{under}"),
                        None,
                    );
                    if std::ptr::eq(repository, self.here())
                        && section.is_none()
                        && let Some(finding) = self.out.findings.last_mut()
                    {
                        finding.lines = Some(Lines {
                            page: pages[0].clone(),
                            numbers: numbers.clone(),
                            span: at.span.clone(),
                        });
                    }
                }
                Some(pages[0].clone())
            }
        };
        Meant::Pages {
            repository,
            pages,
            now,
        }
    }

    /// The page moved and nothing there is called like the section: it is a
    /// sentence of the page, or somebody has to say where it went.
    #[expect(clippy::too_many_arguments, reason = "all of one reference")]
    fn lost_section(
        &mut self,
        at: &Reference,
        named: &Named,
        repository: &'a Repository,
        old: &str,
        went: &[String],
        several: bool,
        what: &str,
    ) -> Option<String> {
        let Some(section) = &at.section else {
            self.say_lost(at, Kind::Anchor, what, lost(old, went, several));
            return None;
        };
        if section.how == How::Said
            && let Some(page) = went
                .iter()
                .find(|page| quotes(repository, page, &section.text))
        {
            let to = format!("{page} \"{}\"", page::blanks(&section.text));
            let repair = (!named.string).then(|| Repair {
                pass: Pass::Moved,
                edits: vec![(at.span.clone(), self.styled(&named.path, page))],
            });
            self.say(at, Kind::Moved, what, format!("is now {to}"), repair);
            return Some(page.clone());
        }
        let near = self.near_title(repository, went, section);
        let says = format!("{}; {near}", lost(old, went, several));
        self.say_lost(at, Kind::Section, what, says);
        None
    }

    /// The new name for a page and section that moved.
    fn renamed(
        &self,
        at: &Reference,
        named: &Named,
        repository: &Repository,
        page: &str,
        heading: Option<&str>,
    ) -> Option<Repair> {
        let path = if named.path.contains("://") {
            format!("{}/blob/main/{page}", repository.config.url)
        } else if named.path.starts_with("/blob/main/") {
            format!("/blob/main/{page}")
        } else {
            let mark = named.mark.as_ref().map(|mark| format!("{mark}:"));
            format!(
                "{}{}",
                mark.unwrap_or_default(),
                self.styled(&named.path, page)
            )
        };
        let anchored = named.anchor.is_some() && at.section.is_none();
        let path = match heading {
            Some(title) if anchored => format!("{path}#{}", page::slug(title)),
            _ => path,
        };
        let mut edits = vec![(at.span.clone(), path)];
        edits.extend(self.section_edits(at, repository, page, heading)?);
        Some(Repair {
            pass: Pass::Moved,
            edits,
        })
    }

    /// The edits that make the section behind a page's name the one called
    /// `heading` in `page`; without a heading the page itself is the section.
    pub(super) fn section_edits(
        &self,
        at: &Reference,
        repository: &Repository,
        page: &str,
        heading: Option<&str>,
    ) -> Option<Vec<Edit>> {
        match (&at.section, heading) {
            (None, _) => Some(Vec::new()),
            (Some(section), None) if keeps_number(repository, page, section) => Some(Vec::new()),
            (Some(_), None) => Some(vec![(self.whole_tail(at)?, String::new())]),
            (Some(section), Some(title)) => retitled(repository, page, section, title),
        }
    }

    /// The new path in the manner of the old one: a name alone stays one where
    /// the page lies beside this one.
    pub(super) fn styled(&self, old: &str, page: &str) -> String {
        let folder = path::folder(&self.source.path);
        if old.starts_with("../") {
            return path::relative(folder, page);
        }
        let beside = !old.contains('/')
            && self.source.syntax == Syntax::Markdown
            && path::folder(page) == folder;
        if beside {
            path::name(page).to_owned()
        } else {
            page.to_owned()
        }
    }

    /// The range from behind a page's name to the end of its section, with the
    /// bracket around the section.
    fn whole_tail(&self, at: &Reference) -> Option<std::ops::Range<usize>> {
        let tail = at.tail.clone()?;
        let text = &self.source.text;
        let opens = text[tail.clone()]
            .split('§')
            .next()
            .is_some_and(|before| before.contains('('));
        if !opens {
            return Some(tail);
        }
        text[tail.end..]
            .starts_with(')')
            .then(|| tail.start..tail.end + 1)
    }
}
