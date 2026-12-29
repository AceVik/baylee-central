use crate::manifest::{MOST_BYTES, Step, glibc, lacks, plain_path};
use crate::pack::{About, pack};
use crate::payload::unpack;
use crate::{Keys, Manifest, Names, Refused, Signed, hex, keys};
use ed25519_dalek::SigningKey;
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const NEW: &str = "cccccccccccccccccccccccccccccccccccccccc";
const OLD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const FIRST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const V3: &str = "fpu sse4_2 avx avx2 bmi1 bmi2 f16c fma abm movbe xsave";

/// A directory of this test's own, gone when it ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let at = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("central-package-{}-{at}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn about() -> About {
    About {
        tag: "v0.5.5".into(),
        run: "https://github.invalid/run/1".into(),
        rustc: "rustc 1.100.0".into(),
        glibc: "2.43".into(),
        migrations: vec!["m20261028_000001_a".into(), "m20261029_000002_b".into()],
        back_to: Some(OLD.into()),
        pictures: None,
        contains: vec![NEW.into(), OLD.into(), FIRST.into()],
    }
}

/// A packed release: its scratch directory, its names and its manifest.
fn packed() -> (Scratch, Names, Manifest) {
    let scratch = Scratch::new();
    let folder = scratch.at("in");
    fs::create_dir_all(folder.join("site/assets")).unwrap();
    for (path, text) in [
        ("central-service", "service"),
        ("central-web", "web"),
        ("central-picture-worker", "worker"),
        ("central-deploy", "installer"),
        ("grants.sql", "GRANT;"),
        ("no-rights.sql", "REVOKE;"),
        ("site/manifest.json", "{}"),
        ("site/assets/app.css", "body{}"),
        ("site/assets/empty.txt", ""),
    ] {
        fs::write(folder.join(path), text).unwrap();
    }
    let (names, manifest) = pack(&folder, about(), &scratch.0).unwrap();
    (scratch, names, manifest)
}

/// Puts `payload` in the place of the packed one and names it in the manifest,
/// as a signer that made a mistake would.
fn instead(scratch: &Scratch, names: &Names, manifest: &mut Manifest, payload: &[u8]) {
    fs::write(scratch.at(&names.payload), payload).unwrap();
    manifest.payload.sha256 = hex(&Sha256::digest(payload));
    manifest.payload.size = payload.len() as u64;
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut stream = GzEncoder::new(Vec::new(), Compression::fast());
    stream.write_all(bytes).unwrap();
    stream.finish().unwrap()
}

/// The packed files' bytes, one after the other.
fn contents(scratch: &Scratch, manifest: &Manifest) -> Vec<u8> {
    manifest
        .files
        .iter()
        .flat_map(|file| fs::read(scratch.at("in").join(&file.path)).unwrap())
        .collect()
}

#[test]
fn a_package_comes_out_as_it_went_in() {
    let (scratch, names, manifest) = packed();
    let text = fs::read(scratch.at(&names.manifest)).unwrap();
    let signature = keys::sign(&key(1), &text).into_bytes();
    let signed = Signed::open(text, signature, &Keys::of(&key(1))).unwrap();
    assert_eq!(signed.manifest, manifest);
    signed.manifest.is_of("v0.5.5").unwrap();
    assert!(signed.manifest.is_of("v0.5.4").is_err());
    signed.manifest.is_at(NEW).unwrap();
    assert!(signed.manifest.is_at(OLD).is_err());

    let out = scratch.at("out");
    unpack(&scratch.at(&names.payload), &manifest, &out).unwrap();
    for file in &manifest.files {
        assert_eq!(
            fs::read(out.join(&file.path)).unwrap(),
            fs::read(scratch.at("in").join(&file.path)).unwrap(),
            "{}",
            file.path
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(out.join(&file.path))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111 != 0, file.run, "{}", file.path);
            assert_eq!(mode & 0o022, 0, "{}", file.path);
        }
    }
    // The same files give the same bytes.
    let again = scratch.at("again");
    fs::create_dir(&again).unwrap();
    pack(&scratch.at("in"), about(), &again).unwrap();
    assert_eq!(
        fs::read(again.join(&names.payload)).unwrap(),
        fs::read(scratch.at(&names.payload)).unwrap()
    );
}

#[test]
fn only_a_trusted_key_opens_a_manifest_and_only_unchanged() {
    let (scratch, names, _) = packed();
    let text = fs::read(scratch.at(&names.manifest)).unwrap();
    let good = keys::sign(&key(1), &text).into_bytes();
    let trusted = Keys::of(&key(1));
    let open = |text: &[u8], signature: &[u8], keys: &Keys| {
        Signed::open(text.to_vec(), signature.to_vec(), keys).unwrap_err()
    };
    assert_eq!(
        open(&text, &good, &Keys::of(&key(2))),
        Refused::BadSignature
    );
    let mut changed = text.clone();
    let at = changed.len() / 2;
    changed[at] ^= 1;
    assert_eq!(open(&changed, &good, &trusted), Refused::BadSignature);
    // Nothing unsigned is parsed: rubbish is a bad signature, not bad JSON.
    assert_eq!(open(b"{", &good, &trusted), Refused::BadSignature);
    for wrong in [
        &b""[..],
        b"\n",
        b"AAAA\n",
        b"no base64",
        b"\xff",
        &good[1..],
    ] {
        assert_eq!(open(&text, wrong, &trusted), Refused::MalformedSignature);
    }
    let rubbish = keys::sign(&key(1), b"{").into_bytes();
    assert!(matches!(
        open(b"{", &rubbish, &trusted),
        Refused::MalformedManifest(_)
    ));
}

#[test]
fn a_key_file_holds_keys_and_comments_and_nothing_else() {
    let (one, two) = (keys::public_text(&key(1)), keys::public_text(&key(2)));
    let both = Keys::parse(&format!("# trusted\n\n{one}\n  {two}  \n")).unwrap();
    for seed in [1, 2] {
        both.check(b"x", keys::sign(&key(seed), b"x").as_bytes())
            .unwrap();
    }
    assert!(
        both.check(b"x", keys::sign(&key(3), b"x").as_bytes())
            .is_err()
    );
    assert_eq!(Keys::parse("# none\n").unwrap_err(), Refused::NoKeys);
    assert_eq!(
        Keys::parse(&format!("{one}\nrubbish\n")).unwrap_err(),
        Refused::KeyLine(2)
    );
    // The neutral element: everything would be signed by it.
    let weak = "AQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    assert_eq!(Keys::parse(weak).unwrap_err(), Refused::KeyLine(1));
    let many = format!("{one}\n").repeat(9);
    assert_eq!(Keys::parse(&many).unwrap_err(), Refused::KeyLine(9));
}

#[test]
fn a_new_secret_signs_and_no_other_text_is_one() {
    let secret = keys::new_secret().unwrap();
    let pair = keys::signing_key(&format!("{}\n", secret.as_str())).unwrap();
    let trusted = Keys::parse(&keys::public_text(&pair)).unwrap();
    trusted
        .check(b"x", keys::sign(&pair, b"x").as_bytes())
        .unwrap();
    assert_ne!(*secret, *keys::new_secret().unwrap());
    for wrong in ["", "AAAA", "not base64 at all"] {
        assert!(keys::signing_key(wrong).is_none());
    }
}

#[test]
fn the_recorded_keys_are_none_or_readable() {
    match Keys::parse(keys::RECORDED) {
        Ok(_) | Err(Refused::NoKeys) => {}
        Err(other) => panic!("{other}"),
    }
}

#[test]
fn a_payload_is_the_manifests_files_and_not_a_byte_else() {
    let (scratch, names, good) = packed();
    let payload = scratch.at(&names.payload);
    let whole = contents(&scratch, &good);
    let out = scratch.at("out");

    // Not the file the manifest names: refused before a byte is unpacked.
    let mut other = good.clone();
    other.payload.size += 1;
    assert!(matches!(
        unpack(&payload, &other, &out),
        Err(Refused::PayloadSize { .. })
    ));
    let mut bytes = fs::read(&payload).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&payload, &bytes).unwrap();
    assert_eq!(unpack(&payload, &good, &out), Err(Refused::PayloadDigest));

    // Named by the manifest and still not its files.
    let refused = |payload_bytes: &[u8]| {
        let mut manifest = good.clone();
        instead(&scratch, &names, &mut manifest, payload_bytes);
        let refused = unpack(&payload, &manifest, &out).unwrap_err();
        assert!(!out.exists(), "a refused package leaves nothing behind");
        refused
    };
    assert_eq!(
        refused(&gzip(&whole[..whole.len() - 1])),
        Refused::Short("site/manifest.json".into())
    );
    let mut more = whole.clone();
    more.push(b'x');
    assert_eq!(refused(&gzip(&more)), Refused::Trailing);
    let mut second = gzip(&whole);
    second.extend(gzip(b""));
    assert_eq!(refused(&second), Refused::Trailing);
    let mut trailing = gzip(&whole);
    trailing.push(0);
    assert_eq!(refused(&trailing), Refused::Trailing);
    let mut cut = gzip(&whole);
    cut.truncate(cut.len() - 4);
    assert_eq!(refused(&cut), Refused::Short("its end".into()));
    assert!(matches!(refused(b"no gzip"), Refused::Short(_)));
    let mut swapped = whole.clone();
    swapped[0] ^= 1;
    assert_eq!(
        refused(&gzip(&swapped)),
        Refused::FileDigest(good.files[0].path.clone())
    );
}

#[test]
fn an_unpack_never_touches_what_is_there_already() {
    let (scratch, names, manifest) = packed();
    let out = scratch.at("out");
    fs::create_dir(&out).unwrap();
    fs::write(out.join("mine"), "kept").unwrap();
    assert!(matches!(
        unpack(&scratch.at(&names.payload), &manifest, &out),
        Err(Refused::Io(_))
    ));
    assert_eq!(fs::read(out.join("mine")).unwrap(), b"kept");
}

#[test]
fn a_manifest_that_makes_no_sense_is_refused() {
    let (_scratch, _, good) = packed();
    let refused = |change: &dyn Fn(&mut Manifest)| {
        let mut manifest = good.clone();
        change(&mut manifest);
        manifest.check().unwrap_err()
    };
    let field = |change: &dyn Fn(&mut Manifest)| match refused(change) {
        Refused::Field { field, .. } => field,
        other => panic!("{other}"),
    };
    good.check().unwrap();
    assert_eq!(field(&|m| m.kind = "baylee-server-package".into()), "kind");
    assert_eq!(field(&|m| m.schema = 2), "schema");
    assert_eq!(field(&|m| m.repository = "A/b".into()), "repository");
    assert_eq!(field(&|m| m.target = "aarch64".into()), "target");
    assert_eq!(field(&|m| m.cpu = "x86-64-v4".into()), "cpu");
    assert_eq!(field(&|m| m.tag = "0.5.5".into()), "tag");
    assert_eq!(field(&|m| m.tag = "v0.5.5/..".into()), "tag");
    assert_eq!(field(&|m| m.tag = "v0.5.6".into()), "payload");
    assert_eq!(field(&|m| m.payload.name = "../x".into()), "payload");
    assert_eq!(field(&|m| m.payload.sha256 = "x".into()), "payload");
    assert_eq!(field(&|m| m.payload.size = MOST_BYTES + 1), "payload");
    assert_eq!(field(&|m| m.glibc = "new".into()), "glibc");
    assert_eq!(field(&|m| m.commit = "c0ffee".into()), "commit");
    assert_eq!(field(&|m| m.contains.clear()), "contains");
    assert_eq!(field(&|m| m.contains.swap(0, 1)), "contains");
    assert_eq!(field(&|m| m.contains.push(OLD.into())), "contains");
    assert_eq!(field(&|m| m.contains.push("HEAD".into())), "contains");
    assert_eq!(field(&|m| m.back_to = Some(NEW.into())), "back_to");
    assert_eq!(field(&|m| m.back_to = Some("d".repeat(40))), "back_to");
    assert_eq!(field(&|m| m.migrations.swap(0, 1)), "migrations");
    assert_eq!(field(&|m| m.migrations.push("a b".into())), "migrations");
    assert_eq!(field(&|m| m.files[0].sha256 = "x".into()), "files");
    assert_eq!(field(&|m| m.files[0].size = u64::MAX), "files");

    let missing = |path: &'static str| {
        assert_eq!(
            refused(&|m| m.files.retain(|file| file.path != path)),
            Refused::Missing(path)
        );
    };
    missing("central-service");
    missing("central-deploy");
    missing("grants.sql");
    missing("site/manifest.json");
    assert_eq!(
        refused(&|m| m.files.iter_mut().for_each(|file| file.run = false)),
        Refused::Missing("central-service")
    );
}

#[test]
fn no_path_leads_out_of_the_package_or_onto_another() {
    let (_scratch, _, good) = packed();
    for path in [
        "",
        "/etc/passwd",
        "..",
        "../x",
        "site/../../x",
        "site/./x",
        "site//x",
        "site/",
        ".hidden",
        "site/.hidden",
        "a\\b",
        "a b",
        "a\nb",
        "ä",
        "a:b",
        "a/b/c/d/e/f/g/h/i",
        // there already, or a file where a directory has to be and the other way round
        "grants.sql",
        "grants.sql/x",
        "site",
        "site/assets",
    ] {
        let mut manifest = good.clone();
        let mut file = manifest.files[0].clone();
        file.path = path.into();
        manifest.files.push(file);
        assert!(
            matches!(manifest.check(), Err(Refused::Path(_))),
            "{path:?}"
        );
    }
    assert!(!plain_path(&"a".repeat(129)));
    assert!(plain_path("site/assets/app-1_2.css.br"));
}

#[test]
#[cfg(unix)]
fn a_link_is_not_packed() {
    let (scratch, _, _) = packed();
    std::os::unix::fs::symlink("/etc/hosts", scratch.at("in/site/hosts")).unwrap();
    let out = scratch.at("again");
    fs::create_dir(&out).unwrap();
    assert_eq!(
        pack(&scratch.at("in"), about(), &out).unwrap_err(),
        Refused::Path("site/hosts".into())
    );
}

#[test]
fn a_package_says_what_it_needs_and_what_it_follows() {
    let (_scratch, _, manifest) = packed();
    manifest.runs_on("glibc 2.43\n", V3).unwrap();
    manifest.runs_on("2.44", V3).unwrap();
    assert!(manifest.runs_on("2.42", V3).is_err());
    assert!(manifest.runs_on("", V3).is_err());
    assert!(manifest.runs_on("2.43", "avx avx2").is_err());
    assert_eq!(lacks(&V3.replace("avx2 ", "")), Some("avx2"));
    assert_eq!(glibc("glibc 2.43"), Some((2, 43)));
    assert_eq!(glibc("2.43.1"), None);

    assert_eq!(manifest.step_from(NEW), Step::Same);
    assert_eq!(manifest.step_from(FIRST), Step::Newer);
    assert_eq!(manifest.step_from(&"d".repeat(40)), Step::NotAfter);
    assert_eq!(manifest.step_from(""), Step::NotAfter);
}

#[test]
fn an_unknown_field_is_passed_over() {
    let (scratch, names, _) = packed();
    let text = fs::read_to_string(scratch.at(&names.manifest)).unwrap();
    let later = text.replacen('{', "{\n  \"later\": 1,", 1).into_bytes();
    let signature = keys::sign(&key(1), &later).into_bytes();
    Signed::open(later, signature, &Keys::of(&key(1))).unwrap();
}
