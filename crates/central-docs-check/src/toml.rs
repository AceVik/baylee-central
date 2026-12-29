//! The part of TOML that `check.toml` and `moved.toml` are written in:
//! `key = value` with a string, a truth value or a list of strings, tables in
//! a list (`[[moved]]`), and comments. Anything else is refused with its line,
//! so a slip in the file is never read as something it does not say. A whole
//! TOML parser would be a new dependency in one repository or the other.

use crate::{Fault, Outcome};

/// What stands on the right of a `=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    One(String),
    Many(Vec<String>),
    Flag(bool),
}

/// One table: the keys before the first `[[…]]`, or those below one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Table {
    /// The name in the double brackets; empty for the top of the file.
    pub(crate) name: String,
    /// Where it starts, for messages.
    pub(crate) line: usize,
    entries: Vec<(String, Value)>,
}

impl Table {
    fn take(&mut self, key: &str) -> Option<Value> {
        let at = self.entries.iter().position(|(name, _)| name == key)?;
        Some(self.entries.remove(at).1)
    }

    /// The text of `key`, or none where the table does not say it.
    pub(crate) fn text(&mut self, key: &str) -> Outcome<Option<String>> {
        match self.take(key) {
            None => Ok(None),
            Some(Value::One(text)) => Ok(Some(text)),
            Some(_) => Err(self.wrong(key, "one string")),
        }
    }

    /// The text of `key`, which the table must have.
    pub(crate) fn needed(&mut self, key: &str) -> Outcome<String> {
        self.text(key)?
            .ok_or_else(|| Fault::new(format!("line {}: `{key}` is missing", self.line)))
    }

    /// The strings of `key`, one or many; none where it is absent.
    pub(crate) fn texts(&mut self, key: &str) -> Outcome<Vec<String>> {
        match self.take(key) {
            None => Ok(Vec::new()),
            Some(Value::One(text)) => Ok(vec![text]),
            Some(Value::Many(texts)) => Ok(texts),
            Some(Value::Flag(_)) => Err(self.wrong(key, "a string or a list of strings")),
        }
    }

    /// Whether `key` is set to `true`.
    pub(crate) fn flag(&mut self, key: &str) -> Outcome<bool> {
        match self.take(key) {
            None => Ok(false),
            Some(Value::Flag(flag)) => Ok(flag),
            Some(_) => Err(self.wrong(key, "true or false")),
        }
    }

    fn wrong(&self, key: &str, wanted: &str) -> Fault {
        Fault::new(format!(
            "the table at line {}: `{key}` must be {wanted}",
            self.line.max(1)
        ))
    }

    /// Refuses keys nobody asked for: they are misspelled ones.
    pub(crate) fn finish(self) -> Outcome<()> {
        match self.entries.first() {
            None => Ok(()),
            Some((key, _)) => Err(Fault::new(format!(
                "the table at line {}: nothing is called `{key}`",
                self.line.max(1)
            ))),
        }
    }
}

/// Reads a file into its tables; the first one holds the keys at the top.
pub(crate) fn read(text: &str) -> Outcome<Vec<Table>> {
    let mut tables = vec![Table::default()];
    let mut lines = text.lines().enumerate();
    while let Some((at, line)) = lines.next() {
        let number = at + 1;
        let refused = |what: &str| Fault::new(format!("line {number}: {what}"));
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("[[") {
            let (name, after) = rest
                .split_once("]]")
                .ok_or_else(|| refused("`]]` is missing"))?;
            only_a_comment(after).ok_or_else(|| refused("something follows the table's name"))?;
            tables.push(Table {
                name: name.trim().to_owned(),
                line: number,
                entries: Vec::new(),
            });
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| refused("expected `key = value` or `[[table]]`"))?;
        let key = key.trim();
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(refused("a key is made of letters, digits, `_` and `-`"));
        }
        // A list may run over several lines.
        let mut value = value.trim().to_owned();
        let parsed = loop {
            if let Some(parsed) = self::value(&value).map_err(&refused)? {
                break parsed;
            }
            let (_, next) = lines.next().ok_or_else(|| refused("the list has no end"))?;
            value.push('\n');
            value.push_str(next);
        };
        let Some(table) = tables.last_mut() else {
            return Err(refused("no table"));
        };
        if table.entries.iter().any(|(name, _)| name == key) {
            return Err(refused("the key is set twice"));
        }
        table.entries.push((key.to_owned(), parsed));
    }
    Ok(tables)
}

fn only_a_comment(rest: &str) -> Option<()> {
    let rest = rest.trim_start();
    (rest.is_empty() || rest.starts_with('#')).then_some(())
}

/// One value; `None` where a list goes on in the next line.
fn value(text: &str) -> Result<Option<Value>, &'static str> {
    let trailing = "something follows the value";
    if let Some(mut rest) = text.strip_prefix('[') {
        let mut texts = Vec::new();
        loop {
            rest = skip_blank(rest);
            if rest.is_empty() {
                return Ok(None);
            }
            if let Some(after) = rest.strip_prefix(']') {
                only_a_comment(after).ok_or(trailing)?;
                return Ok(Some(Value::Many(texts)));
            }
            let (one, after) = string(rest)?;
            texts.push(one);
            rest = skip_blank(after);
            match rest.strip_prefix(',') {
                Some(after) => rest = after,
                None if rest.is_empty() || rest.starts_with(']') => {}
                None => return Err("expected `,` or `]`"),
            }
        }
    }
    for (word, flag) in [("true", true), ("false", false)] {
        if let Some(after) = text.strip_prefix(word) {
            only_a_comment(after).ok_or(trailing)?;
            return Ok(Some(Value::Flag(flag)));
        }
    }
    let (one, after) = string(text)?;
    only_a_comment(after).ok_or(trailing)?;
    Ok(Some(Value::One(one)))
}

/// Skips blanks, line ends and comments inside a list.
fn skip_blank(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        if !text.starts_with('#') {
            return text;
        }
        text = text.split_once('\n').map_or("", |(_, rest)| rest);
    }
}

fn string(text: &str) -> Result<(String, &str), &'static str> {
    if let Some(rest) = text.strip_prefix('\'') {
        let (one, after) = rest.split_once('\'').ok_or("a string has no end")?;
        if one.contains('\n') {
            return Err("a string has no end");
        }
        return Ok((one.to_owned(), after));
    }
    let rest = text
        .strip_prefix('"')
        .ok_or("expected a string, true, false or a list of strings")?;
    let mut one = String::new();
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Ok((one, &rest[at + 1..])),
            '\n' => break,
            '\\' => match chars.next() {
                Some((_, c @ ('"' | '\\'))) => one.push(c),
                _ => return Err("only `\\\"` and `\\\\` are known after a backslash"),
            },
            c => one.push(c),
        }
    }
    Err("a string has no end")
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_into_its_tables() {
        let mut tables = read(
            "# a comment\nname = \"one\" # why\nskip = [\n  \"a/\", # first\n  'b/',\n]\n\n\
             [[moved]]\nfrom = \"docs/a.md\"\nto = \"docs/b.md\"\nlater = true\n",
        )
        .expect("a well-formed file");
        let mut moved = tables.pop().expect("two tables");
        assert_eq!((moved.name.as_str(), moved.line), ("moved", 8));
        assert_eq!(moved.needed("from").as_deref(), Ok("docs/a.md"));
        assert_eq!(moved.texts("to"), Ok(vec!["docs/b.md".to_owned()]));
        assert_eq!(moved.flag("later"), Ok(true));
        assert_eq!(moved.finish(), Ok(()));
        let mut top = tables.pop().expect("the top");
        assert_eq!(top.text("name"), Ok(Some("one".to_owned())));
        assert_eq!(
            top.texts("skip"),
            Ok(vec!["a/".to_owned(), "b/".to_owned()])
        );
        assert_eq!(top.text("absent"), Ok(None));
    }

    #[test]
    fn a_slip_is_refused_with_its_line() {
        for (text, line) in [
            ("\nkey", "line 2"),
            ("key = value", "line 1"),
            ("key = \"open", "line 1"),
            ("key = \"a\" b", "line 1"),
            ("key = [\"a\" \"b\"]", "line 1"),
            ("a = 'x'\na = 'y'", "line 2"),
            ("list = [\n'a',", "line 1"),
            ("[[name]", "line 1"),
            ("k y = 'x'", "line 1"),
            ("key = 12", "line 1"),
            ("key = \"\\n\"", "line 1"),
        ] {
            let fault = read(text).expect_err(text);
            assert!(fault.to_string().starts_with(line), "{text}: {fault}");
        }
        let mut tables = read("[[moved]]\nform = 'x'").expect("reads");
        let table = tables.pop().expect("a table");
        assert!(
            table.finish().is_err(),
            "a misspelled key is said, not ignored"
        );
    }
}
