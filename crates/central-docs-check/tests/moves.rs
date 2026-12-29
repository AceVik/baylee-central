//! A small repository on the disk: what is wrong in it is found, what moves is
//! rewritten, and the list of known faults only gets shorter.
// docs-check: examples from here on
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use central_docs_check::{Call, run};

const CONFIG: &str = "\
name = \"here\"
url = \"https://github.com/somebody/here\"
generated = [\"cards/\"]
generated_lines = [\"// GENERATED\"]

[[other]]
name = \"there\"
url = \"https://github.com/somebody/there\"
";

const PROTOCOL: &str = "\
# Protocol

## Rules revision

Both sides say it.

## Rooms (since the second version)

See [the revision](#rules-revision), and §\"Seats\" for who sits there.

## Seats

As in `docs/guide.md` §\"How to host\".
";

const GUIDE: &str = "\
# Guide

[Rooms](protocol.md#rooms-since-the-second-version) are in the
[protocol](protocol.md), `protocol.md` §\"Seats\" and §\"Rules revision\".
Its [last part](protocol.md) §\"Seats\" says `protocol.md`, \"both sides say it\".

## How to host

Nothing yet.
";

const CODE: &str = "\
/// Refuses a game of another revision (`docs/protocol.md`
/// §\"Rules revision\"), before the seats are dealt: §\"Seats\" says who.
fn a() {}
// docs/protocol.md §\"Rooms\"
const PAGE: &str = \"docs/protocol.md\";
";

/// The generator's line need not be the first: a card's text stands above it.
const MADE: &str = "\
//! A card
//! that says
//! a lot
//! more.
// GENERATED STUB, see docs/protocol.md.
";

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&root);
        let fixture = Self(root);
        for (path, text) in files {
            fixture.write(path, text);
        }
        fixture.git(&["init", "--quiet"]);
        fixture
    }

    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(&self.0)
            .args(args)
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?}");
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
        fs::write(path, text).expect("the file is written");
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).expect("the file is read")
    }

    fn remove(&self, path: &str) {
        fs::remove_file(self.0.join(path)).expect("the file is removed");
    }

    fn run(&self, line: &str) -> Result<(), String> {
        let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        run(&Call {
            command: "docs",
            root: &self.0,
            other: None,
            args: &args,
        })
        .map_err(|fault| fault.to_string())
    }
}

#[test]
fn a_page_is_split_and_everything_that_names_it_follows() {
    let repository = Fixture::new(
        "split",
        &[
            ("docs/check.toml", CONFIG),
            ("docs/protocol.md", PROTOCOL),
            ("docs/guide.md", GUIDE),
            ("src/lib.rs", CODE),
            ("cards/one.rs", "// docs/protocol.md §\"Seats\"\n"),
            ("src/made.rs", MADE),
        ],
    );
    // A report stops nothing; the list starts with the one section that is
    // named by a part of its title.
    assert_eq!(repository.run("check"), Ok(()));
    assert_eq!(repository.run("known --first"), Ok(()));
    let known = repository.read("docs/check-known.txt");
    assert!(
        known.ends_with("src/lib.rs\tinexact\tdocs/protocol.md §\"Rooms\"\n"),
        "{known}"
    );
    assert_eq!(repository.run("check"), Ok(()));

    // The page becomes two, and one of the sections gets another title.
    repository.remove("docs/protocol.md");
    repository.write(
        "docs/protocol/README.md",
        "# Protocol\n\n## Which rules a game has\n\nBoth sides say it.\n",
    );
    repository.write(
        "docs/protocol/rooms.md",
        "# Rooms and seats\n\n## Rooms (since the second version)\n\nSee [the \
         revision](#rules-revision), and §\"Seats\" for who sits there.\n\n## Seats\n\n\
         As in `docs/guide.md` §\"How to host\".\n",
    );
    repository.write(
        "docs/moved.toml",
        "[[moved]]\nfrom = \"docs/protocol.md\"\nsection = \"Rules revision\"\n\
         to = \"docs/protocol/README.md\"\nheading = \"Which rules a game has\"\n\n\
         [[moved]]\nfrom = \"docs/protocol.md\"\n\
         to = [\"docs/protocol/README.md\", \"docs/protocol/rooms.md\"]\n",
    );
    let refused = repository
        .run("check")
        .expect_err("the old names are found");
    assert!(
        refused.contains("`docs fix` rewrites what moved"),
        "{refused}"
    );

    assert_eq!(repository.run("fix --dry-run"), Ok(()));
    assert_eq!(repository.read("docs/guide.md"), GUIDE);
    assert_eq!(repository.run("fix"), Ok(()));
    assert_eq!(
        repository.read("docs/guide.md"),
        "# Guide\n\n[Rooms](protocol/rooms.md#rooms-since-the-second-version) are in the\n\
         [protocol](protocol/README.md), `docs/protocol/rooms.md` §\"Seats\" and\n\
         `docs/protocol/README.md` §\"Which rules a game has\". Its [last\n\
         part](protocol/rooms.md) §\"Seats\" says `docs/protocol/README.md`, \"both sides\n\
         say it\".\n\n## How to host\n\nNothing yet.\n"
    );
    assert_eq!(
        repository.read("src/lib.rs"),
        "/// Refuses a game of another revision (`docs/protocol/README.md`\n\
         /// §\"Which rules a game has\"), before the seats are dealt:\n\
         /// `docs/protocol/rooms.md` §\"Seats\" says who.\nfn a() {}\n// docs/protocol/rooms.md §\"Rooms (since the second version)\"\n\
         const PAGE: &str = \"docs/protocol.md\";\n"
    );
    assert!(
        repository
            .read("docs/protocol/rooms.md")
            .contains("[the revision](README.md#which-rules-a-game-has)")
    );
    // What a generator or a program reads is left, and still stops the gate.
    assert_eq!(
        repository.read("cards/one.rs"),
        "// docs/protocol.md §\"Seats\"\n"
    );
    let refused = repository.run("check").expect_err("three are left");
    assert!(refused.starts_with("3 new"), "{refused}");

    assert_eq!(repository.read("src/made.rs"), MADE);
    repository.write("cards/one.rs", "// docs/protocol/rooms.md §\"Seats\"\n");
    repository.remove("src/made.rs");
    repository.write(
        "src/lib.rs",
        &repository
            .read("src/lib.rs")
            .replace("\"docs/protocol.md\"", "\"docs/protocol/README.md\""),
    );
    assert_eq!(repository.run("check"), Ok(()));
    let before = repository.read("src/lib.rs");
    assert_eq!(repository.run("fix --exact"), Ok(()));
    assert_eq!(repository.read("src/lib.rs"), before);

    // The one known fault went with the move, and the list may forget it.
    assert_eq!(repository.run("known"), Ok(()));
    assert!(!repository.read("docs/check-known.txt").contains("lib.rs"));
    assert!(repository.run("known --first").is_err());
}

#[test]
fn a_new_fault_stops_and_the_list_does_not_grow() {
    let repository = Fixture::new(
        "grows",
        &[
            ("docs/check.toml", CONFIG),
            ("docs/a.md", "# A\n\n[gone](gone.md)\n"),
            (
                "docs/b.md",
                "# B\n\n<!-- docs-check: example -->\n[x](gone.md)\n",
            ),
        ],
    );
    assert_eq!(repository.run("known --first"), Ok(()));
    repository.git(&["add", "."]);
    repository.git(&[
        "-c",
        "user.name=a",
        "-c",
        "user.email=a@example.org",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "--quiet",
        "--message",
        "first",
    ]);
    repository.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert_eq!(repository.run("check"), Ok(()));

    // The same fault on another line is the known one; another one is new.
    repository.write("docs/a.md", "# A\n\nText.\n\n[gone](gone.md)\n");
    assert_eq!(repository.run("check"), Ok(()));
    repository.write("docs/a.md", "# A\n\n[gone](gone.md), [too](lost.md)\n");
    let refused = repository.run("check").expect_err("a link that is new");
    assert!(refused.starts_with("1 new"), "{refused}");
    assert_eq!(repository.run("known"), Ok(()));
    assert!(!repository.read("docs/check-known.txt").contains("lost.md"));

    // Written in by hand, it is refused as well.
    let list = repository.read("docs/check-known.txt") + "docs/a.md\tlink\tlost.md\n";
    repository.write("docs/check-known.txt", &list);
    let refused = repository.run("check").expect_err("a list that grew");
    assert!(
        refused.contains("more in it than before: 1 new"),
        "{refused}"
    );

    // The gate is not satisfied where it cannot compare, or has no list.
    assert!(repository.run("check --strict --since HEAD").is_err());
    repository.git(&["checkout", "--quiet", "docs"]);
    assert_eq!(repository.run("check --strict"), Ok(()));
    assert_eq!(repository.run("check --strict --since HEAD"), Ok(()));
    repository.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    assert_eq!(repository.run("check"), Ok(()));
    let refused = repository
        .run("check --strict")
        .expect_err("nothing to compare with");
    assert!(refused.contains("nobody can say"), "{refused}");
    repository.remove("docs/check-known.txt");
    assert_eq!(repository.run("check"), Ok(()));
    let refused = repository.run("check --strict").expect_err("no list");
    assert!(refused.contains("is missing"), "{refused}");
}
