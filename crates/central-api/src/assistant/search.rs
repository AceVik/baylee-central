//! The keys of Baylee's search language, which a search filter the model
//! writes may use (`docs/website/assistant-settings.md` §3).
//!
//! The client's parser (`baylee-client-core`'s `cardquery`) is the
//! authority: it never fails, and it keeps a key it does not know as a term
//! that matches nothing. A filter with such a key would show the player an
//! empty pool and say nothing, so Central refuses an answer that uses one,
//! and the client, which checks the same answer with the same code, too.
//!
//! The words are split here as the client splits them: whitespace and
//! brackets end a word outside quotes, a quote runs to the next quote (or
//! to the end), a leading `-` negates, `or` joins, a leading `!` is an exact
//! name, and a word's key is what stands before its first operator (`:`,
//! `=`, `!=`, `<`, `<=`, `>`, `>=`) outside quotes. A word with no key is a
//! loose word, which is always allowed. Values are not held here: the
//! client reads every value it knows and ignores none.

/// Every key the client's search language knows, lower-case; a written key
/// is compared without regard to ASCII case. `not` is the client's spelling
/// of a negated `is`.
pub const KEYS: [&str; 36] = [
    "name",
    "o",
    "oracle",
    "t",
    "type",
    "c",
    "color",
    "colour",
    "id",
    "ci",
    "identity",
    "m",
    "mana",
    "mv",
    "cmc",
    "manavalue",
    "pow",
    "power",
    "tou",
    "toughness",
    "loy",
    "loyalty",
    "is",
    "not",
    "r",
    "rarity",
    "s",
    "set",
    "e",
    "edition",
    "f",
    "format",
    "legal",
    "banned",
    "restricted",
    "list",
];

/// The words of a written filter, with their quotes, as the client's
/// tokenizer cuts them; negations, brackets and `or` are left out.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    let bytes = text.as_bytes();
    while at < bytes.len() {
        let Some(c) = text[at..].chars().next() else {
            break;
        };
        if c.is_whitespace() || matches!(c, '(' | ')' | '-') {
            at += c.len_utf8();
            continue;
        }
        let start = at;
        let mut quoted = false;
        while let Some(c) = text[at..].chars().next() {
            match c {
                '"' => quoted = !quoted,
                '(' | ')' if !quoted => break,
                c if c.is_whitespace() && !quoted => break,
                _ => {}
            }
            at += c.len_utf8();
        }
        let word = &text[start..at];
        if !word.eq_ignore_ascii_case("or") {
            out.push(word);
        }
    }
    out
}

/// The key written in front of `word`'s first operator outside quotes, if
/// it has one; an exact name (`!…`) and a word that starts with its
/// operator have none.
fn key(word: &str) -> Option<&str> {
    if word.starts_with('!') {
        return None;
    }
    let mut quoted = false;
    for (at, b) in word.bytes().enumerate() {
        match b {
            b'"' => quoted = !quoted,
            _ if quoted => {}
            b':' | b'=' | b'<' | b'>' => return (at > 0).then(|| &word[..at]),
            b'!' => {
                // `!=` is an operator; a lone `!` inside a word is not, and
                // the client reads such a word as a loose one.
                return (at > 0 && word.as_bytes().get(at + 1) == Some(&b'=')).then(|| &word[..at]);
            }
            _ => {}
        }
    }
    None
}

/// Whether every key `query` writes is one of [`KEYS`].
#[must_use]
pub fn keys_known(query: &str) -> bool {
    words(query)
        .into_iter()
        .filter_map(key)
        .all(|key| KEYS.iter().any(|known| known.eq_ignore_ascii_case(key)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_cut_as_the_client_cuts_them() {
        assert_eq!(
            words(r#"-(t:creature or t:artifact) mv<=3 -c:w o:"draw a card" "Fire // Ice""#),
            [
                "t:creature",
                "t:artifact",
                "mv<=3",
                "c:w",
                r#"o:"draw a card""#,
                r#""Fire // Ice""#
            ]
        );
        // an unclosed quote runs to the end, brackets and spaces included
        assert_eq!(words(r#"o:"a (b) c"#), [r#"o:"a (b) c"#]);
        assert_eq!(words("  "), [] as [&str; 0]);
        assert_eq!(words("ÄÖü-x"), ["ÄÖü-x"]);
    }

    #[test]
    fn a_key_stands_before_the_first_operator_outside_quotes() {
        assert_eq!(key("t:creature"), Some("t"));
        assert_eq!(key("pow>=4"), Some("pow"));
        assert_eq!(key("mv!=3"), Some("mv"));
        assert_eq!(key(r#"o:"a:b""#), Some("o"));
        assert_eq!(key(r#""a:b""#), None);
        assert_eq!(key(":loose"), None);
        assert_eq!(key("!\"Lightning Bolt\""), None);
        assert_eq!(key("bang!word"), None);
        assert_eq!(key("dragon"), None);
    }

    #[test]
    fn every_key_the_client_knows_passes_and_no_other() {
        for known in KEYS {
            assert!(keys_known(&format!("{known}:x")), "{known}");
            assert!(
                keys_known(&format!("-{}<3", known.to_uppercase())),
                "{known}"
            );
        }
        assert!(keys_known(
            r#"(t:creature or t:artifact) mv<=3 -c:w o:"deal 3:damage" not:reprint !"Fire // Ice" goblin"#
        ));
        assert!(keys_known(""));
        for unknown in [
            "kw:flying",
            "keyword:flying",
            "usd<1",
            "art:x",
            r#"t:goblin fo:"x""#,
        ] {
            assert!(!keys_known(unknown), "{unknown}");
        }
    }
}
