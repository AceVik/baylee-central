//! One repository: which files it has, its pages, what `docs/check.toml` says
//! about it and where `docs/moved.toml` says its pages went.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, thread};

use crate::flat::Syntax;
use crate::page::{self, Page};
use crate::path;
use crate::toml::{self, Table};
use crate::{Fault, Outcome};

/// What the check needs to know about a repository.
pub(crate) const CONFIG: &str = "docs/check.toml";
/// Where pages and sections went.
pub(crate) const MOVED: &str = "docs/moved.toml";
/// Larger files are data, whatever they are called.
const LARGEST: u64 = 8 << 20;

/// The other of the two repositories.
#[derive(Debug, Clone, Default)]
pub(crate) struct Other {
    /// `central`, as in `central:docs/ranked.md`.
    pub(crate) name: String,
    pub(crate) url: String,
}

/// Where a bare `§"…"` in some folders points.
#[derive(Debug, Clone, Default)]
pub(crate) struct Home {
    pub(crate) under: Vec<String>,
    /// Pages, or folders of pages (`docs/client/`).
    pub(crate) pages: Vec<String>,
}

/// A page or a section that a program reads, so a move changes what it does.
#[derive(Debug, Clone, Default)]
pub(crate) struct Read {
    pub(crate) line: usize,
    pub(crate) page: String,
    pub(crate) section: Option<String>,
    /// The file that reads it.
    pub(crate) by: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Config {
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) other: Option<Other>,
    /// Not read: kept as it was written, reviewed word by word, or generated.
    /// What points into them is checked all the same.
    pub(crate) skip: Vec<String>,
    /// Checked, and never rewritten: a generator writes these files, though
    /// they do not say so.
    pub(crate) generated: Vec<String>,
    /// Where the style guide's rules about a page hold, and where not.
    pub(crate) described: Vec<String>,
    pub(crate) undescribed: Vec<String>,
    pub(crate) homes: Vec<Home>,
    pub(crate) reads: Vec<Read>,
}

impl Config {
    fn parse(text: &str) -> Outcome<Self> {
        let mut config = Self::default();
        for mut table in toml::read(text)? {
            match table.name.as_str() {
                "" => {
                    config.name = table.text("name")?.unwrap_or_default();
                    config.url = table.text("url")?.unwrap_or_default();
                    config.skip = table.texts("skip")?;
                    config.generated = table.texts("generated")?;
                    config.described = table.texts("described")?;
                    config.undescribed = table.texts("undescribed")?;
                }
                "other" => {
                    config.other = Some(Other {
                        name: table.needed("name")?,
                        url: table.needed("url")?,
                    });
                }
                "home" => config.homes.push(Home {
                    under: table.texts("under")?,
                    pages: table.texts("pages")?,
                }),
                "read" => config.reads.push(Read {
                    line: table.line,
                    page: table.needed("page")?,
                    section: table.text("section")?,
                    by: table.needed("by")?,
                }),
                _ => return Err(unknown(&table)),
            }
            table.finish()?;
        }
        Ok(config)
    }
}

fn unknown(table: &Table) -> Fault {
    Fault::new(format!(
        "line {}: no table is called `{}`",
        table.line, table.name
    ))
}

/// One line of `docs/moved.toml`: a page, or one section of it, went away.
#[derive(Debug, Clone, Default)]
pub(crate) struct Move {
    pub(crate) line: usize,
    pub(crate) from: String,
    /// The section that went; none where the whole page did.
    pub(crate) section: Option<String>,
    /// Where to. For a page that was split, every page it became, or their
    /// folder; the first one takes the references to the page as a whole.
    pub(crate) to: Vec<String>,
    /// What the section is called now, where that changed.
    pub(crate) heading: Option<String>,
    /// The old name is still accepted: the references are rewritten later.
    pub(crate) later: bool,
}

fn moves(text: &str) -> Outcome<Vec<Move>> {
    let mut out = Vec::new();
    for mut table in toml::read(text)? {
        match table.name.as_str() {
            "" => {}
            "moved" => {
                let one = Move {
                    line: table.line,
                    from: table.needed("from")?,
                    section: table.text("section")?.map(|title| page::plain(&title)),
                    to: table.texts("to")?,
                    heading: table.text("heading")?.map(|title| page::plain(&title)),
                    later: table.flag("later")?,
                };
                if one.to.is_empty() {
                    return Err(Fault::new(format!("line {}: `to` is missing", one.line)));
                }
                if one.section.is_some() && one.to.len() > 1 {
                    return Err(Fault::new(format!(
                        "line {}: a section goes to one page",
                        one.line
                    )));
                }
                out.push(one);
            }
            _ => return Err(unknown(&table)),
        }
        table.finish()?;
    }
    Ok(out)
}

/// A file that names something, with its text.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    pub(crate) path: String,
    pub(crate) text: String,
    pub(crate) syntax: Syntax,
}

#[derive(Debug, Default)]
pub(crate) struct Repository {
    pub(crate) root: PathBuf,
    pub(crate) config: Config,
    pub(crate) moves: Vec<Move>,
    pub(crate) files: BTreeSet<String>,
    pub(crate) folders: BTreeSet<String>,
    pub(crate) pages: BTreeMap<String, Page>,
    /// The files to check, by path.
    pub(crate) sources: Vec<Source>,
    /// How many files were read for that.
    pub(crate) read: usize,
    by_name: BTreeMap<String, Vec<String>>,
    titles: BTreeMap<String, Vec<(String, usize)>>,
}

impl Repository {
    /// Reads the checkout at `root`: its pages, and with `sources` every file
    /// that may name one.
    pub(crate) fn load(root: &Path, sources: bool) -> Outcome<Self> {
        let paths = listed(root)?;
        let texts = read_all(root, &paths, sources);
        // git lists a file that was deleted and not yet staged.
        let files: Vec<String> = paths
            .into_iter()
            .zip(&texts)
            .filter(|(_, text)| !matches!(text, Text::Gone))
            .map(|(path, _)| path)
            .collect();
        let read = texts
            .iter()
            .filter(|text| !matches!(text, Text::Gone | Text::Unread))
            .count();
        let texts = texts.into_iter().filter_map(|text| match text {
            Text::Gone => None,
            Text::Unread | Text::Nothing => Some(None),
            Text::Kept(text) => Some(Some(text)),
        });
        let mut repository = Self::assemble(root, files.into_iter().zip(texts))?;
        repository.read = read;
        if !sources {
            repository.sources.clear();
        }
        Ok(repository)
    }

    /// Puts a repository together from its files; those without a text exist
    /// and name nothing.
    pub(crate) fn assemble(
        root: &Path,
        files: impl IntoIterator<Item = (String, Option<String>)>,
    ) -> Outcome<Self> {
        let mut repository = Self {
            root: root.to_owned(),
            ..Self::default()
        };
        for (path, text) in files {
            let mut folder = path.as_str();
            while let Some((parent, _)) = folder.rsplit_once('/') {
                if !repository.folders.insert(parent.to_owned()) {
                    break;
                }
                folder = parent;
            }
            if let Some(text) = text {
                let inside = |fault: Fault| Fault::new(format!("{path}: {fault}"));
                if path == CONFIG {
                    repository.config = Config::parse(&text).map_err(inside)?;
                } else if path == MOVED {
                    repository.moves = moves(&text).map_err(inside)?;
                } else if let Some(syntax) = Syntax::of(&path) {
                    if syntax == Syntax::Markdown {
                        repository.pages.insert(path.clone(), Page::parse(&text));
                    }
                    repository.sources.push(Source {
                        path: path.clone(),
                        text,
                        syntax,
                    });
                }
            }
            repository.files.insert(path);
        }
        let skip = std::mem::take(&mut repository.config.skip);
        repository
            .sources
            .retain(|source| !starts_with_any(&source.path, &skip));
        repository.config.skip = skip;
        for (path, page) in &repository.pages {
            let name = path.rsplit('/').next().unwrap_or(path);
            repository
                .by_name
                .entry(name.to_owned())
                .or_default()
                .push(path.clone());
            for heading in &page.headings {
                repository
                    .titles
                    .entry(heading.text.clone())
                    .or_default()
                    .push((path.clone(), heading.line));
            }
        }
        Ok(repository)
    }

    /// Every page a folder or a path names; a folder ends in `/`.
    pub(crate) fn expand<'a>(&'a self, names: &'a [String]) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        for name in names {
            if name.ends_with('/') {
                let inside = self
                    .pages
                    .keys()
                    .map(String::as_str)
                    .filter(|page| page.starts_with(name.as_str()));
                for page in inside {
                    if !out.contains(&page) {
                        out.push(page);
                    }
                }
            } else if !out.contains(&name.as_str()) {
                out.push(name);
            }
        }
        out
    }

    /// Whether `docs/moved.toml` says the whole page went somewhere.
    pub(crate) fn is_moved(&self, page: &str) -> bool {
        self.moves
            .iter()
            .any(|one| one.section.is_none() && one.from == page)
    }

    /// Whether a generator writes this file: `docs/check.toml` says so, or a
    /// comment in its first lines.
    pub(crate) fn is_generated(&self, file: &str) -> bool {
        let says = |text: &str| {
            text.lines().take(3).any(|line| {
                let comment = ["// ", "# ", "-- ", "/* ", "<!-- "]
                    .iter()
                    .any(|sign| line.starts_with(sign));
                let words = ["GENERATED", "@generated", "generated by `"];
                comment && words.iter().any(|words| line.contains(words))
            })
        };
        starts_with_any(file, &self.config.generated)
            || self
                .sources
                .binary_search_by(|source| source.path.as_str().cmp(file))
                .is_ok_and(|at| says(&self.sources[at].text))
    }

    /// The pages of that file name.
    pub(crate) fn named(&self, name: &str) -> &[String] {
        self.by_name.get(name).map_or(&[], Vec::as_slice)
    }

    /// Where a title stands, page and line.
    pub(crate) fn titled(&self, title: &str) -> &[(String, usize)] {
        self.titles.get(title).map_or(&[], Vec::as_slice)
    }

    /// Every title with the page and line it stands on.
    pub(crate) fn titles(&self) -> impl Iterator<Item = (&str, &str, usize)> {
        self.titles.iter().flat_map(|(title, places)| {
            places
                .iter()
                .map(move |(page, line)| (title.as_str(), page.as_str(), *line))
        })
    }

    /// Whether the first part of a path is a folder at the top of this
    /// repository, so that the path is meant from there.
    pub(crate) fn has_top(&self, path: &str) -> bool {
        path.split_once('/')
            .is_some_and(|(top, _)| self.folders.contains(top))
    }
}

pub(crate) fn starts_with_any(path: &str, prefixes: &[String]) -> bool {
    prefixes
        .iter()
        .any(|prefix| path.starts_with(prefix.as_str()))
}

/// The files git knows or would add, by path.
fn listed(root: &Path) -> Outcome<Vec<String>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .map_err(|error| Fault::new(format!("git could not be started: {error}")))?;
    if !out.status.success() {
        return Err(Fault::new(format!(
            "git cannot list the files of {}: {}",
            root.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let paths: BTreeSet<&str> = text.split('\0').filter(|path| !path.is_empty()).collect();
    Ok(paths.into_iter().map(str::to_owned).collect())
}

enum Text {
    /// Not on the disk.
    Gone,
    /// No text, or not asked for.
    Unread,
    /// Names nothing.
    Nothing,
    Kept(String),
}

/// Reads the files on as many threads as the machine has, and keeps the texts
/// that may name a page.
fn read_all(root: &Path, paths: &[String], sources: bool) -> Vec<Text> {
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism()
        .map_or(4, usize::from)
        .min(16);
    let mut found: Vec<(usize, Text)> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(at) else {
                            return mine;
                        };
                        mine.push((at, read(root, path, sources)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| match worker.join() {
                Ok(mine) => mine,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    found.sort_unstable_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, text)| text).collect()
}

fn read(root: &Path, path: &str, sources: bool) -> Text {
    let file = root.join(path);
    let page = path::is_page(path);
    let ours = path == CONFIG || path == MOVED;
    if !(page || ours || (sources && Syntax::of(path).is_some())) {
        // Whether it is there matters for links alone.
        return if fs::symlink_metadata(file).is_ok() {
            Text::Unread
        } else {
            Text::Gone
        };
    }
    let Ok(about) = fs::metadata(&file) else {
        return if fs::symlink_metadata(file).is_ok() {
            Text::Unread
        } else {
            Text::Gone
        };
    };
    if !about.is_file() || about.len() > LARGEST {
        return Text::Unread;
    }
    match fs::read(&file).map(String::from_utf8) {
        Ok(Ok(text)) if page || ours || text.contains(".md") || text.contains('§') => {
            Text::Kept(text)
        }
        Ok(Ok(_)) => Text::Nothing,
        Ok(Err(_)) => Text::Unread,
        Err(_) => Text::Gone,
    }
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_files_say_what_they_mean_or_are_refused() {
        let config = Config::parse(
            "name = \"baylee\"\nurl = \"https://x/baylee\"\nskip = [\"docs/history/\"]\n\n\
             [[other]]\nname = \"central\"\nurl = \"https://x/central\"\n\n\
             [[home]]\nunder = [\"crates/client/\"]\npages = [\"docs/client.md\"]\n\n\
             [[read]]\npage = \"docs/a.md\"\nby = \"src/a.rs\"\n",
        )
        .expect("a well-formed file");
        assert_eq!(
            config.other.map(|other| other.name).as_deref(),
            Some("central")
        );
        assert_eq!(config.homes[0].pages, ["docs/client.md"]);
        assert_eq!(
            (config.reads[0].line, config.reads[0].by.as_str()),
            (13, "src/a.rs")
        );
        assert!(Config::parse("[[hme]]\n").is_err());

        let moved = moves(
            "[[moved]]\nfrom = \"docs/a.md\"\nto = [\"docs/a/\"]\n\n\
             [[moved]]\nfrom = \"docs/a.md\"\nsection = \"The `x`\"\nto = \"docs/b.md\"\nlater = true\n",
        )
        .expect("a well-formed file");
        assert_eq!(moved[1].section.as_deref(), Some("The x"));
        assert!(moved[1].later && !moved[0].later);
        for wrong in [
            "[[moved]]\nfrom = \"a\"\n",
            "[[moved]]\nto = \"a\"\n",
            "[[moved]]\nfrom = \"a\"\nsection = \"s\"\nto = [\"b\", \"c\"]\n",
            "[[moved]]\nfrom = \"a\"\nto = \"b\"\nsoon = true\n",
        ] {
            assert!(moves(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn files_make_folders_pages_and_titles() {
        let repository = Repository::assemble(
            Path::new("."),
            [
                ("docs/a/b.md".to_owned(), Some("# B\n## Two\n".to_owned())),
                ("docs/a/c.md".to_owned(), Some("# C\n".to_owned())),
                ("src/x.png".to_owned(), None),
            ],
        )
        .expect("no files of ours to refuse");
        assert!(repository.folders.contains("docs/a") && repository.folders.contains("src"));
        assert_eq!(repository.titled("Two"), [("docs/a/b.md".to_owned(), 2)]);
        assert_eq!(
            repository.expand(&["docs/a/".to_owned(), "docs/a/c.md".to_owned()]),
            ["docs/a/b.md", "docs/a/c.md"]
        );
        assert!(repository.has_top("src/y") && !repository.has_top("lib/y"));
    }
}
