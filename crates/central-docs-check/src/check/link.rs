//! Links, and the files they lead to.

use super::{Check, File, Meant, Place, lost, moved, sign, some_of};
use crate::finding::{Kind, Pass, Repair};
use crate::near;
use crate::page;
use crate::path;
use crate::reference::Reference;
use crate::repository::Repository;
use crate::section::{self, Wanted, Went};

/// Where a link leads.
enum Led<'a> {
    Nowhere,
    Unchecked,
    To(Link<'a>),
}

struct Link<'a> {
    repository: &'a Repository,
    target: String,
    /// Written as an address of GitHub.
    far: bool,
}

impl Link<'_> {
    fn exists(&self, target: &str) -> bool {
        self.repository.files.contains(target) || self.repository.folders.contains(target)
    }
}

/// The repair that writes a link's new target over the old one.
fn instead(at: &Reference, to: String) -> Repair {
    Repair {
        pass: Pass::Moved,
        edits: vec![(at.span.clone(), to)],
    }
}

/// Splits `a.md?plain=1#b` into the path and the anchor.
fn parts(href: &str) -> (&str, Option<&str>) {
    let (path, anchor) = match href.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (href, None),
    };
    let path = path.split_once('?').map_or(path, |(path, _)| path);
    let anchor = anchor.filter(|anchor| {
        let line = anchor
            .strip_prefix('L')
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
        !(anchor.is_empty() || line || *anchor == "top")
    });
    (path, anchor)
}

fn has_scheme(href: &str) -> bool {
    href.starts_with("//")
        || href.split_once(':').is_some_and(|(scheme, _)| {
            !scheme.is_empty()
                && scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+')
        })
}

impl<'a> Check<'a> {
    /// The repository an address of GitHub names, and the path in it.
    pub(super) fn address(self, url: &str) -> Place<'a> {
        let inside = |url: &str, base: &str| {
            let rest = url.strip_prefix(base)?.strip_prefix('/')?;
            let rest = rest
                .strip_prefix("blob/main/")
                .or_else(|| rest.strip_prefix("tree/main/"))?;
            (!base.is_empty()).then(|| rest.trim_end_matches('/').to_owned())
        };
        if let Some(path) = inside(url, &self.here.config.url) {
            return Place::In(self.here, path);
        }
        let Some(other) = &self.here.config.other else {
            return Place::Elsewhere;
        };
        match (inside(url, &other.url), self.other) {
            (Some(path), Some(repository)) => Place::In(repository, path),
            (Some(_), None) => Place::Unchecked,
            (None, _) => Place::Elsewhere,
        }
    }
}

impl<'a> File<'a> {
    pub(super) fn link(&mut self, at: &Reference, href: &str) -> Meant<'a> {
        let (path, anchor) = parts(href);
        let mut link = match self.led(href, path) {
            Led::Nowhere => return Meant::Nothing,
            Led::Unchecked => return Meant::Unchecked,
            Led::To(link) => link,
        };
        let misplaced = self.misplaced(&link, path);
        if let Some((_, there)) = &misplaced {
            link.target.clone_from(there);
        }
        // A link with a section behind it is about that section, too.
        let section = at.section.as_ref().filter(|_| anchor.is_none());
        let wanted = anchor.map(Wanted::Anchor).or(section.map(Wanted::Section));
        let went = section::follow(link.repository, &link.target, wanted);
        if went != Went::Nowhere {
            return self.link_moved(at, href, link, went);
        }
        if let Some((old, there)) = misplaced {
            let mut to = self.way(&link, &there, None);
            if let Some(anchor) = anchor {
                to = format!("{to}#{anchor}");
            }
            let says = format!("is written as if this page were still {old}; from here it is {to}");
            self.say(at, Kind::Moved, href, says, Some(instead(at, to)));
        } else if !link.exists(&link.target) {
            let near = self.near_file(link.repository, &link.target);
            let says = format!("there is no {}; {near}", link.target);
            self.say(at, Kind::Link, href, says, None);
            return Meant::Nothing;
        }
        let Link {
            repository, target, ..
        } = link;
        let page = if repository.folders.contains(&target) {
            format!("{target}/README.md")
        } else {
            target
        };
        if let Some(anchor) = anchor
            && let Some(found) = repository.pages.get(&page)
            && found.anchored(anchor).is_none()
        {
            self.no_anchor(at, repository, &page, anchor, path.is_empty(), href);
        }
        if let Some(section) = &at.section {
            let what = format!("{href} {}", sign(section));
            self.section(at, repository, std::slice::from_ref(&page), section, &what);
        }
        Meant::Pages {
            repository,
            pages: vec![page.clone()],
            now: Some(page),
        }
    }

    /// Where a link leads as it is written.
    fn led(&self, href: &str, path: &str) -> Led<'a> {
        if has_scheme(href) {
            return match self.check.address(path) {
                Place::Elsewhere => Led::Nowhere,
                Place::Unchecked => Led::Unchecked,
                Place::In(repository, target) => Led::To(Link {
                    repository,
                    target,
                    far: true,
                }),
            };
        }
        let target = if path.is_empty() {
            Some(self.source.path.clone())
        } else {
            let folder = if path.starts_with('/') {
                ""
            } else {
                path::folder(&self.source.path)
            };
            // Above the top lie GitHub's own pages (`../../issues`).
            path::join(folder, &path::decoded(path)).filter(|target| !target.is_empty())
        };
        target.map_or(Led::Nowhere, |target| {
            Led::To(Link {
                repository: self.here(),
                target,
                far: false,
            })
        })
    }

    /// The page was moved and its links were written for the old place: that
    /// place, and what the link meant there.
    fn misplaced(&self, link: &Link<'a>, path: &str) -> Option<(&'a str, String)> {
        let known = |target: &str| link.exists(target) || link.repository.is_moved(target);
        if link.far || known(&link.target) {
            return None;
        }
        section::came_from(link.repository, &self.source.path)
            .into_iter()
            .find_map(|old| {
                let there = path::join(path::folder(old), &path::decoded(path))?;
                known(&there).then_some((old, there))
            })
    }

    /// How this file links to a page, or a section of it.
    fn way(&self, link: &Link, page: &str, heading: Option<&str>) -> String {
        let way = if link.far {
            format!("{}/blob/main/{page}", link.repository.config.url)
        } else {
            path::relative(path::folder(&self.source.path), page)
        };
        heading.map_or(way.clone(), |title| format!("{way}#{}", page::slug(title)))
    }

    fn link_moved(&mut self, at: &Reference, href: &str, link: Link<'a>, went: Went) -> Meant<'a> {
        let now = match went {
            Went::To {
                page,
                heading,
                later,
            } => {
                let title = heading.as_deref();
                let apart = at.section.is_some() && !href.contains('#');
                let to = self.way(&link, &page, title.filter(|_| !apart));
                let mut repair = Some(instead(at, to.clone()));
                let mut says = format!("is now {to}");
                if apart {
                    if let Some(title) = title {
                        says = format!("{says} §\"{title}\"");
                    }
                    let more = self.section_edits(at, link.repository, &page, title);
                    repair = repair.zip(more).map(|(mut repair, more)| {
                        repair.edits.extend(more);
                        repair
                    });
                }
                self.say(at, moved(later), href, says, repair);
                Some(page)
            }
            Went::Lost { pages, several } => {
                let says = lost(&link.target, &pages, several);
                self.say_lost(at, Kind::Anchor, href, says);
                None
            }
            Went::Nowhere => Some(link.target.clone()),
        };
        Meant::Pages {
            repository: link.repository,
            pages: vec![link.target],
            now,
        }
    }

    pub(super) fn no_anchor(
        &mut self,
        at: &Reference,
        repository: &'a Repository,
        page: &str,
        anchor: &str,
        own: bool,
        what: &str,
    ) {
        if own {
            // A split page still links to sections that went to its sisters.
            for old in section::came_from(repository, page) {
                if let Went::To {
                    page: to, heading, ..
                } = section::follow(repository, old, Some(Wanted::Anchor(anchor)))
                {
                    let mut way = path::relative(path::folder(page), &to);
                    if let Some(title) = heading {
                        way = format!("{way}#{}", page::slug(&title));
                    }
                    let repair = Repair {
                        pass: Pass::Moved,
                        edits: vec![(at.span.clone(), way.clone())],
                    };
                    self.say(at, Kind::Moved, what, format!("is now {way}"), Some(repair));
                    return;
                }
            }
        }
        let headings = repository
            .pages
            .get(page)
            .map_or(&[][..], |page| page.headings.as_slice());
        let near = near::nearest(
            anchor,
            headings.iter().map(|h| (h.slug.as_str(), h.line)),
            0.45,
        )
        .map_or_else(
            || "nothing there is called like it".to_owned(),
            |(slug, line)| format!("nearest: #{slug} (line {line})"),
        );
        self.say(
            at,
            Kind::Anchor,
            what,
            format!("{page} has no #{anchor}; {near}"),
            None,
        );
    }

    pub(super) fn near_file(&self, repository: &Repository, target: &str) -> String {
        let name = path::name(target);
        let same: Vec<String> = if path::is_page(name) {
            repository.named(name).to_vec()
        } else {
            repository
                .files
                .iter()
                .filter(|file| path::name(file) == name)
                .cloned()
                .collect()
        };
        if !same.is_empty() && name != "README.md" {
            return format!("that name is at {}", some_of(&same));
        }
        if let Some(other) = self.check.other
            && std::ptr::eq(repository, self.here())
        {
            if other.files.contains(target) || other.folders.contains(target) {
                return format!("{} has it", other.config.name);
            }
            if let [page] = other.named(name) {
                return format!("that name is at {}:{page}", other.config.name);
            }
        }
        let stem = target.trim_end_matches(".md");
        let found = if path::is_page(name) {
            let pages = repository.pages.keys().map(String::as_str);
            near::nearest(stem, pages.map(|p| (p, ())), 0.6)
        } else {
            let folder = path::folder(target);
            let beside = repository
                .files
                .iter()
                .map(String::as_str)
                .filter(|file| path::folder(file) == folder);
            near::nearest(target, beside.map(|file| (file, ())), 0.7)
        };
        found.map_or_else(
            || "nothing is called like it".to_owned(),
            |(file, ())| format!("nearest: {file}"),
        )
    }
}
