//! When the password behind a session was proven: the one place that says so.
//!
//! A password is proven by a sign-in, a new password or a reset. A session handed
//! on by the website (a pairing, the page) keeps the proof it came of. A session
//! a device made with its own key (`devices.rs`) has none, ever: it opens the
//! account and nothing that asks for the password again. The table says so too
//! (`session_device_unproven`, migration 000087): such a session's proof is the
//! first second of 1970, so a reading that went round this file would find it old
//! and not young.
//!
//! Every statement below names the session `s`. No other file reads the columns;
//! a test here fails for one that does, and the table of
//! `docs/accounts/device-sign-in.md` §"What still asks for the password" has a
//! row for every use of [`fresh`].

/// When the password behind the session `s` was proven, never null. For a
/// session of a device's: the first second of 1970, so in Unix seconds 0.
pub(super) const PROVEN: &str =
    "CASE WHEN s.device IS NULL THEN COALESCE(s.proven_at, s.created_at)
     ELSE timestamptz '1970-01-01 00:00:00+00' END";

/// When the session `s` began, which its hours count from: with its password's
/// proof, or when its device made it. Never a proof of anything.
pub(super) const BEGAN: &str = "CASE WHEN s.device IS NULL THEN COALESCE(s.proven_at, s.created_at)
     ELSE s.created_at END";

/// Whether the password behind the session `s` was proven in the last `minutes`:
/// true or false, never null, and false for every session of a device's.
pub(super) fn fresh(minutes: i32) -> String {
    format!(
        "(s.device IS NULL AND {PROVEN}
             > pg_catalog.clock_timestamp() - pg_catalog.make_interval(mins => {minutes}))"
    )
}

/// Whether a password was ever proven for the session `s`, however long ago: false for
/// every session of a device's. For what a password's session may do at any age and a
/// device's never.
pub(super) const BY_PASSWORD: &str = "(s.device IS NULL)";

/// The end no renewal moves of a session `s` a player plays with. A page's carries
/// its own; the table keeps the column empty for an installed client's, whose
/// twelve hours count from [`BEGAN`].
pub(super) const PLAY_END: &str = "COALESCE(s.absolute_expires_at,
     CASE WHEN s.device IS NULL THEN COALESCE(s.proven_at, s.created_at)
          ELSE s.created_at END + interval '12 hours')";

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
    };

    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                found.push(path);
            }
        }
    }

    /// The string literals of `source`, as written; comments and character
    /// literals are passed over.
    fn literals(source: &str) -> Vec<&str> {
        let bytes = source.as_bytes();
        let (mut found, mut at) = (Vec::new(), 0);
        while at < bytes.len() {
            if bytes[at..].starts_with(b"//") {
                at += source[at..].find('\n').unwrap_or(source.len() - at);
            } else if bytes[at..].starts_with(b"'\"'") {
                at += 3;
            } else if bytes[at..].starts_with(b"r#\"") {
                let end = source[at + 3..].find("\"#").unwrap();
                found.push(&source[at + 3..at + 3 + end]);
                at += end + 5;
            } else if bytes[at] == b'"' {
                let start = at + 1;
                at = start;
                while bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                found.push(&source[start..at]);
                at += 1;
            } else {
                at += 1;
            }
        }
        found
    }

    /// Every line of a statement over the sessions that names a time a session
    /// began or was proven at, by file.
    fn readings(name: &str, source: &str, found: &mut BTreeMap<(String, String), usize>) {
        for literal in literals(source) {
            // The name of a column alone is no statement; a piece of one counts.
            if literal == "proven_at" || literal == "created_at" {
                continue;
            }
            if !literal.contains("central_identity.sessions")
                && !literal.contains("s.created_at")
                && !literal.contains("proven_at")
            {
                continue;
            }
            for line in literal.lines().map(str::trim) {
                if line.contains("created_at") || line.contains("proven_at") {
                    *found.entry((name.to_owned(), line.to_owned())).or_default() += 1;
                }
            }
        }
    }

    /// What other files may say of those times: how a session or a code is written,
    /// a code's own column, and how long a browser stays signed in. A new line here
    /// is a decision: it must not let a device's session count as one whose password
    /// was just proven.
    const ELSEWHERE: &[(&str, &str)] = &[
        // Another table's time in a statement that names the sessions too, an order, and the export's list.
        (
            "accounts/ai_runner.rs",
            "ORDER BY created_at DESC, digest DESC FOR UPDATE",
        ),
        (
            "accounts/export.rs",
            "SELECT kind, floor(extract(epoch FROM created_at))::bigint AS created_at,",
        ),
        (
            "accounts/export.rs",
            "floor(extract(epoch FROM a.created_at))::bigint AS created_at,",
        ),
        (
            "accounts/mcp_oauth.rs",
            "(session_digest,phase,digest,resource,client_id,redirect_uri,challenge,client_state,created_at,expires_at)",
        ),
        (
            "accounts/mcp_oauth.rs",
            "(session_digest,phase,digest,resource,client_id,redirect_uri,redeemed_proof,created_at,expires_at)",
        ),
        (
            "accounts/mcp_oauth.rs",
            "{UPSERT} RETURNING floor(extract(epoch FROM expires_at-created_at))::bigint AS seconds)",
        ),
        (
            "accounts/ranked/mod.rs",
            "AND (NOT $3 OR m.lease_until<m.created_at+interval '12 hours')",
        ),
        (
            "accounts/ranked/mod.rs",
            "SET lease_until=CASE WHEN $3 THEN m.created_at+interval '12 hours'",
        ),
        (
            "accounts/ranked/replication/routing/offers.rs",
            "ORDER BY s.account_id,k.created_at DESC,k.sid)",
        ),
        // Access metadata shown after the administrator check. No proof decision.
        (
            "accounts/management.rs",
            "SELECT kind, extract(epoch FROM created_at)::bigint AS made,",
        ),
        (
            "accounts/management.rs",
            "extract(epoch FROM proven_at)::bigint AS proven",
        ),
        (
            "accounts/management.rs",
            "SELECT 'play', extract(epoch FROM created_at)::bigint,",
        ),
        (
            "accounts/management.rs",
            "extract(epoch FROM proven_at)::bigint",
        ),
        // How a session or a code is written, and a code's own column.
        (
            "accounts/ai_runner.rs",
            "(digest, account_id, credential_revision, kind, created_at, expires_at, runner_token)",
        ),
        (
            "accounts/devices.rs",
            "(digest, account_id, credential_revision, kind, device, created_at, proven_at,",
        ),
        (
            "accounts/page.rs",
            "(digest, account_id, credential_revision, kind, created_at, proven_at,",
        ),
        ("accounts/page.rs", "c.sealed, c.proven_at,"),
        (
            "accounts/page.rs",
            "public_key, challenge, proven_at, created_at, expires_at)",
        ),
        ("accounts/page.rs", "{PROVEN} AS proven_at,"),
        (
            "accounts/pairing.rs",
            "(digest, account_id, credential_revision, kind, created_at, proven_at, expires_at)",
        ),
        (
            "accounts/pairing.rs",
            "(digest, account_id, session_digest, epoch, proven_at, created_at, expires_at)",
        ),
        (
            "accounts/pairing.rs",
            "RETURNING account_id, epoch, challenge, sealed, proven_at",
        ),
        (
            "accounts/password.rs",
            "(digest, account_id, credential_revision, kind, created_at, expires_at,",
        ),
        (
            "accounts/sessions.rs",
            "(digest, account_id, credential_revision, kind, created_at, expires_at,",
        ),
        (
            "accounts/web_play.rs",
            "challenge, credential_revision, session_digest, proven_at",
        ),
        (
            "accounts/web_play.rs",
            "challenge, proven_at, created_at, expires_at)",
        ),
        ("accounts/web_play.rs", "proven_at, created_at, expires_at)"),
        ("accounts/web_play.rs", "{PROVEN} AS proven_at,"),
        // How long a browser stays signed in, and a play session's twelve hours.
        (
            "accounts/sessions.rs",
            "AND COALESCE(s.absolute_expires_at, s.created_at + interval '30 days')",
        ),
        (
            "accounts/sessions.rs",
            "COALESCE(absolute_expires_at, created_at + interval '30 days'))",
        ),
        (
            "accounts/sessions.rs",
            "COALESCE(absolute_expires_at, created_at + interval '30 days')),",
        ),
        (
            "accounts/sessions.rs",
            "COALESCE(s.absolute_expires_at, s.created_at + interval '30 days'))",
        ),
        (
            "accounts/web_play.rs",
            "RETURNING floor(extract(epoch FROM proven_at + interval '12 hours'))::bigint AS cap",
        ),
        (
            "accounts/web_play.rs",
            "floor(extract(epoch FROM p.created_at))::bigint AS started_at,",
        ),
        (
            "accounts/web_play.rs",
            "floor(extract(epoch FROM p.proven_at + interval '12 hours'))::bigint AS cap",
        ),
        (
            "accounts/web_play.rs",
            "floor(extract(epoch FROM p.proven_at + interval '12 hours'))::bigint AS ends_at",
        ),
        (
            "accounts/web_play.rs",
            "pg_catalog.clock_timestamp() + interval '30 minutes', proven_at + interval '12 hours')",
        ),
    ];

    #[test]
    fn no_other_statement_asks_when_a_password_was_proven() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let (mut files, mut found) = (Vec::new(), BTreeMap::new());
        sources(&folder, &mut files);
        assert!(files.len() > 40, "the crate's sources");
        for path in files {
            let name = path.strip_prefix(&folder).unwrap().to_str().unwrap();
            if name != "accounts/proof.rs" {
                readings(name, &fs::read_to_string(&path).unwrap(), &mut found);
            }
        }
        let allowed: BTreeMap<_, _> = ELSEWHERE
            .iter()
            .map(|(file, line)| (((*file).to_owned(), (*line).to_owned()), 1))
            .collect();
        assert_eq!(found, allowed);
    }

    /// The scan sees what it is there for.
    #[test]
    fn the_scan_finds_a_statement_that_goes_round() {
        let finds = |source: &str| {
            let mut found = BTreeMap::new();
            readings("x.rs", source, &mut found);
            !found.is_empty()
        };
        for round in [
            "f(\"SELECT 1 FROM central_identity.sessions s\n WHERE s.created_at > now()\")",
            "f(\"SELECT 1 FROM central_identity.sessions\n WHERE created_at > now()\")",
            "f(\"SELECT 1 FROM central_identity.sessions x WHERE x.proven_at > now()\")",
            "const AGE: &str = \"COALESCE(s.proven_at, s.created_at)\";",
            "const AGE: &str = \"\\\"s\\\", s.created_at\";",
            "const AGE: &str = r#\"s.created_at\"#;",
        ] {
            assert!(finds(round), "{round}");
        }
        for other in [
            "// s.created_at\nf(\"SELECT 1 FROM central_identity.sessions s\")",
            "f('\"', \"SELECT created_at FROM central_identity.accounts\")",
        ] {
            assert!(!finds(other), "{other}");
        }
    }

    /// Every use of [`super::fresh`] in this crate, by file: each has its row in
    /// `docs/accounts/device-sign-in.md` §"What still asks for the password" and
    /// is asked with a device's session in `tests/support/accounts/devices.rs`.
    #[test]
    fn every_step_up_is_in_the_table() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&folder, &mut files);
        let mut found = BTreeMap::new();
        for path in files {
            let name = path.strip_prefix(&folder).unwrap().to_str().unwrap();
            let source = fs::read_to_string(&path).unwrap();
            if name == "accounts/proof.rs" || !source.contains("proof::") {
                continue;
            }
            let uses = source
                .match_indices("fresh(")
                .filter(|(at, _)| {
                    let before = source[..*at].chars().next_back();
                    !before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':'))
                })
                .count();
            if uses > 0 {
                found.insert(name.to_owned(), uses);
            }
        }
        let table = [
            ("accounts/about.rs", 1),
            ("accounts/admin.rs", 1),
            ("accounts/devices.rs", 1),
            ("accounts/email.rs", 3),
            ("accounts/export.rs", 1),
            ("accounts/page.rs", 1),
            ("accounts/pairing.rs", 1),
            ("accounts/profiles.rs", 1),
            ("accounts/recovery.rs", 1),
            ("accounts/streams.rs", 1),
            ("accounts/tokens.rs", 1),
        ];
        assert_eq!(
            found,
            table.map(|(file, uses)| (file.to_owned(), uses)).into()
        );
    }
}
