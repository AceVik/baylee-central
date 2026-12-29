# The documentation check

**What this is.** The tool that finds references to pages and sections that do
not exist, and rewrites them when something moves. **For** whoever changes a
document, or renames a section that code names.

**In short.** `cargo xtask docs check` here, `cargo tools docs check` in
Baylee. It stops at every new reference to nothing and says what the nearest
thing is. To move a page, move it, write one rule into `docs/moved.toml` and
run `docs fix` in the same commit. Faults from before the check came stand in
`docs/check-known.txt`, which only gets shorter.

## What it reads

Every Markdown page, and the comments and strings of the source files git
knows. These all count as naming something:

<!-- docs-check: example -->
| Written | Means |
| --- | --- |
| `[x](ranked.md#limits)`, `<img src="…">` | a file and its anchor |
| `docs/ranked.md §"Limits"` | a page and a section |
| `docs/ranked.md §3`, `section "Limits"` | the same |
| `§"Limits"` | a section of the page named before it, or of this page |
| `baylee:docs/legal.md` | a page of the other repository |

A reference may run over several lines of a comment. In the code of Baylee's
client a section without a page is one of `baylee:docs/client.md`; such habits
stand in `docs/check.toml`.

## What it finds

A finding is one line: the file and line, its kind, what stands there, and what
to do.

<!-- docs-check: example -->
```text
docs/mail.md:12: [section] docs/ranked.md §"Limit": docs/ranked.md has no
such section; nearest: §"Limits" (docs/ranked.md:40)
```

These stop the gate:

- **link**, **anchor**: a link to no file, or to no place in it.
- **page**, **section**: a page or section named in words that does not exist.
- **inexact**: a section named by a part of its title. It is found today and
  lost when a second title begins like it.
- **line**: a page named with a line number, which is wrong after the next
  change.
- **moved**: the old name of something `docs/moved.toml` moved. Where no page
  it became has the section, it is a **section** that does not exist.
- **rule**, **read**: `docs/moved.toml` or `docs/check.toml` says something that
  is not so.

These are advice and stop nothing: **waiting** (an old name a rule still
allows), **unnamed** (a number like §3 with no page to it), and what the style
guide asks of a page: **opening**, **length**, **date**, **alone**.

`docs check --all` prints everything, `--kind section` one kind, `--under
docs/ranked` one place.

## Nothing personal

`cargo xtask docs check` also reads every tracked text file and fails on a path
into a person's home directory (`/home/…`, `/Users/…`, but for CI's runners
and the invented people of tests) and on an address at a private mail provider
(`crates/xtask/src/docs/personal.rs`). It names nobody, and says where a finding
is without repeating it. Write `~/…`, `<user>@<server>` and addresses at
`example.org` instead.

## When something moves

1. Move the text.
2. Add a rule to `docs/moved.toml`.
3. Run `docs fix --dry-run`, then `docs fix`, and read the diff.
4. Commit the text, the rule and the references together.

<!-- docs-check: example -->
```toml
# A page that was split. The first one takes the references to the page as a
# whole; a section is looked for in all of them.
[[moved]]
from = "docs/ranked.md"
to = ["docs/ranked/README.md", "docs/ranked/limits.md"]

# One section, with a new title.
[[moved]]
from = "docs/mail.md"
section = "Limits"
to = "docs/ranked/limits.md"
heading = "How many mails a day"
```

`to` may be a folder (`"docs/ranked/"`). A section that only gets another title
has the same page in `from` and `to`. With `later = true` the old name is still
accepted, for a move whose references are rewritten in a later commit; without
it, it stops the gate.

`docs fix` leaves two things to you and names them: text in quotes in code,
because a program may read it, and generated files, which change through their
generator.

It can do more when asked:

- `--exact` gives a section its whole title. Where the title ends in a date or
  a number in brackets, shorten the title instead.
- `--mark` writes `baylee:` before a page of the other repository.
- `--lines` turns a line number into the section that stood there when the
  reference was written. It asks git for that.

## What was wrong before

`docs/check-known.txt` lists what was wrong when the check came, one fault a
line, without line numbers. Put one right, run `docs known`, and it is struck.
The check compares the file with the one where the branch left `main` and
refuses one that has more in it. In the gate and in CI it runs with
`--strict`: there a list that is missing, or cannot be compared, is a failure.
CI has no history to look in and compares with the commit before (`--since
HEAD^1`), which for a pull request is `main`. Text that moves takes its faults along.

## Made-up names

A test or an example may name a page that does not exist. Write `docs-check:
example` into a comment above it: that covers the line below, or a whole code
block or table. `docs-check: examples from here on` covers the rest of a file. A date
that belongs on a page has `docs-check: date` on its line.

## The other repository

Baylee's references into Central are checked against the revision Baylee is
pinned to. Central's into Baylee are counted and not checked, because its gate
has no Baylee checkout; `--other <path>` checks them.

## What a repository says about itself

`docs/check.toml` is read by the check and by nothing else:

- `skip`: not read. Links into it are checked.
- `generated`: files that are checked and never rewritten, because a generator
  writes them or they are kept word for word. `generated_lines` knows such a
  file by how one of its lines starts.
- `described`, `undescribed`: where the style guide's rules hold, and where not.
- `[[other]]`: the other repository's name and address.
- `[[home]]`: which pages a section without a page means, in which folders.
- `[[read]]`: a page a program reads, and the program. When the page or the
  section goes, the check says who will miss it.

The code is `crates/central-docs-check`. It uses nothing but the standard
library, and no server is built with it.
