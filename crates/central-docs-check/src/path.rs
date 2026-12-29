//! Paths of a repository, as text with `/`.

/// The folder of a file; empty at the top.
pub(crate) fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Whether a path names a Markdown page.
pub(crate) fn is_page(path: &str) -> bool {
    matches!(path.rsplit_once('.'), Some((_, "md")))
}

/// The last part of a path.
pub(crate) fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `path` seen from `folder`, without `.` and `..`; `None` above the top.
pub(crate) fn join(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The way from a folder to a file: `../legal.md`.
pub(crate) fn relative(folder: &str, to: &str) -> String {
    let from: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let to: Vec<&str> = to.split('/').collect();
    let shared = from
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts = vec![".."; from.len() - shared];
    parts.extend(&to[shared..]);
    parts.join("/")
}

/// `%20` and its like as the characters they stand for.
pub(crate) fn decoded(path: &str) -> String {
    if !path.contains('%') {
        return path.to_owned();
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%')
            .then(|| path.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_followed_and_led_back() {
        for (from, path, to) in [
            ("docs/guide", "../legal.md", Some("docs/legal.md")),
            ("docs", "./a/../b.md", Some("docs/b.md")),
            ("", "docs/a.md", Some("docs/a.md")),
            ("docs", "../../issues", None),
        ] {
            assert_eq!(join(from, path).as_deref(), to, "{path}");
        }
        for (from, to, way) in [
            ("docs/guide", "docs/legal.md", "../legal.md"),
            ("docs", "docs/protocol/README.md", "protocol/README.md"),
            ("", "docs/a.md", "docs/a.md"),
            ("docs/a/b", "docs/c/d.md", "../../c/d.md"),
        ] {
            assert_eq!(relative(from, to), way);
            assert_eq!(join(from, way).as_deref(), Some(to));
        }
        assert_eq!(decoded("a%20b%C3%A4%zz"), "a bä%zz");
        assert_eq!((folder("a/b.md"), name("a/b.md")), ("a", "b.md"));
        assert_eq!((folder("b.md"), name("b.md")), ("", "b.md"));
    }
}
