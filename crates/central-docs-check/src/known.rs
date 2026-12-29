//! The faults that were there when the check came (`docs/check-known.txt`).
//!
//! They do not stop the gate, new ones do, and the list may only get shorter.
//! One fault a line, sorted, without line numbers: a change above it moves a
//! fault and does not make it a new one, and branches that each strike a few
//! merge without a conflict.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use crate::finding::{Finding, Kind};
use crate::{Fault, Outcome};

pub(crate) const KNOWN: &str = "docs/check-known.txt";

const HEAD: &str = "\
# What the documentation check found when it came and what is still so: file,
# kind and what the file names, one a line. These do not stop the gate, new
# ones do. The list only gets shorter: put one right, then run `docs known`,
# which strikes what is gone. Nothing is added by hand.
";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Entry {
    pub(crate) file: String,
    pub(crate) kind: String,
    pub(crate) what: String,
}

impl Entry {
    fn of(finding: &Finding) -> Self {
        Self {
            file: finding.file.clone(),
            kind: finding.kind.name().to_owned(),
            what: finding.what.replace(['\t', '\n'], " "),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Known(BTreeSet<Entry>);

impl Known {
    pub(crate) fn parse(text: &str) -> Outcome<Self> {
        let mut entries = BTreeSet::new();
        for (at, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(3, '\t');
            let entry = parts.next().zip(parts.next()).zip(parts.next());
            let Some(((file, kind), what)) = entry else {
                return Err(Fault::new(format!(
                    "{KNOWN}: line {}: expected file, kind and name with tabs between them",
                    at + 1
                )));
            };
            if !Kind::ALL.iter().any(|known| known.name() == kind) {
                return Err(Fault::new(format!(
                    "{KNOWN}: line {}: no kind is called `{kind}`",
                    at + 1
                )));
            }
            entries.insert(Entry {
                file: file.to_owned(),
                kind: kind.to_owned(),
                what: what.to_owned(),
            });
        }
        Ok(Self(entries))
    }

    /// The list on the disk; `None` where the repository has none yet.
    pub(crate) fn read(root: &Path) -> Outcome<Option<Self>> {
        match std::fs::read_to_string(root.join(KNOWN)) {
            Ok(text) => Self::parse(&text).map(Some),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Fault::new(format!("{KNOWN}: {error}"))),
        }
    }

    pub(crate) fn from(findings: &[Finding]) -> Self {
        Self(
            findings
                .iter()
                .filter(|finding| finding.kind.stops())
                .map(Entry::of)
                .collect(),
        )
    }

    pub(crate) fn text(&self) -> String {
        let mut text = HEAD.to_owned();
        for Entry { file, kind, what } in &self.0 {
            text.extend([file, "\t", kind, "\t", what, "\n"]);
        }
        text
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// The entry a finding is known by: its own, or the same one of a file
    /// that is gone, because a page that is moved takes its faults along.
    fn entry(&self, finding: &Entry, exists: &impl Fn(&str) -> bool) -> Option<&Entry> {
        self.0.get(finding).or_else(|| {
            self.0.iter().find(|entry| {
                entry.kind == finding.kind && entry.what == finding.what && !exists(&entry.file)
            })
        })
    }

    /// Splits what stops the gate into new and known, and names the entries
    /// that are not needed any more.
    pub(crate) fn split<'f>(
        &self,
        findings: &'f [Finding],
        exists: impl Fn(&str) -> bool,
    ) -> Split<'f> {
        let mut used = BTreeSet::new();
        let mut split = Split::default();
        for finding in findings.iter().filter(|finding| finding.kind.stops()) {
            match self.entry(&Entry::of(finding), &exists) {
                Some(entry) => {
                    used.insert(entry.clone());
                    split.known += 1;
                }
                None => split.new.push(finding),
            }
        }
        split.gone = self.0.difference(&used).cloned().collect();
        split
    }

    /// The list with what is gone struck, and with a moved page's faults under
    /// its new name.
    pub(crate) fn struck(&self, findings: &[Finding], exists: impl Fn(&str) -> bool) -> Self {
        Self(
            findings
                .iter()
                .filter(|finding| finding.kind.stops())
                .map(Entry::of)
                .filter(|entry| self.entry(entry, &exists).is_some())
                .collect(),
        )
    }

    /// What this list has more than an earlier one.
    pub(crate) fn added(&self, earlier: &Self, exists: impl Fn(&str) -> bool) -> Vec<Entry> {
        self.0
            .iter()
            .filter(|entry| earlier.entry(entry, &exists).is_none())
            .cloned()
            .collect()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Split<'f> {
    pub(crate) new: Vec<&'f Finding>,
    pub(crate) known: usize,
    pub(crate) gone: Vec<Entry>,
}

/// The list where this branch left `main`; `None` where `main` has none.
pub(crate) fn on_main(root: &Path) -> Outcome<Option<Known>> {
    let git = |args: &[&str]| -> Outcome<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|error| Fault::new(format!("git could not be started: {error}")))?;
        if !out.status.success() {
            return Err(Fault::new(format!(
                "git {}: {}",
                args[0],
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let base = git(&["merge-base", "HEAD", "origin/main"])?;
    let base = base.trim();
    if git(&["ls-tree", "--name-only", base, "--", KNOWN])?.is_empty() {
        return Ok(None);
    }
    Known::parse(&git(&["show", &format!("{base}:{KNOWN}")])?).map(Some)
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    fn finding(file: &str, kind: Kind, what: &str) -> Finding {
        Finding {
            file: file.to_owned(),
            line: 1,
            kind,
            what: what.to_owned(),
            says: String::new(),
            repair: None,
            lines: None,
        }
    }

    #[test]
    fn new_faults_are_told_from_known_and_gone_ones() {
        let first = [
            finding("docs/a.md", Kind::Section, "§\"X\""),
            finding("docs/a.md", Kind::Link, "gone.md"),
            finding("docs/a.md", Kind::Date, "advice is not kept"),
        ];
        let known = Known::from(&first);
        assert_eq!(known.len(), 2);
        assert_eq!(Known::parse(&known.text()).as_ref(), Ok(&known));

        let now = [
            finding("docs/a.md", Kind::Section, "§\"X\""),
            finding("docs/a.md", Kind::Section, "§\"Y\""),
        ];
        let split = known.split(&now, |_| true);
        assert_eq!(split.known, 1);
        assert_eq!(split.new.len(), 1);
        assert_eq!(split.new[0].what, "§\"Y\"");
        assert_eq!(split.gone.len(), 1);
        let struck = known.struck(&now, |_| true);
        assert_eq!(struck.len(), 1);
        assert_eq!(struck.added(&known, |_| true), []);
        assert_eq!(Known::from(&now).added(&known, |_| true).len(), 1);
    }

    #[test]
    fn a_moved_page_takes_its_faults_along() {
        let known = Known::from(&[finding("docs/a.md", Kind::Link, "gone.md")]);
        let now = [finding("docs/b/a.md", Kind::Link, "gone.md")];
        let exists = |file: &str| file == "docs/b/a.md";
        let split = known.split(&now, exists);
        assert_eq!((split.known, split.new.len(), split.gone.len()), (1, 0, 0));
        let struck = known.struck(&now, exists);
        assert_eq!(struck, Known::from(&now));
        assert_eq!(struck.added(&known, exists), []);
        // While the old page is there, the same fault elsewhere is a new one.
        assert_eq!(known.split(&now, |_| true).new.len(), 1);
    }

    #[test]
    fn a_line_that_is_none_is_refused() {
        assert!(Known::parse("# head\n\ndocs/a.md\tlink\tb.md\n").is_ok());
        assert!(Known::parse("docs/a.md link b.md\n").is_err());
        assert!(Known::parse("docs/a.md\tlnk\tb.md\n").is_err());
    }
}
