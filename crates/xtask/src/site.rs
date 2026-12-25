//! `cargo xtask site`: the website's assets (`docs/proposals/frontend-rewrite.md`
//! §3), written to `target/site/` for `central-web` to serve:
//!
//! - the islands' two WebAssembly modules (`central-web-islands`,
//!   `--profile islands`, paths remapped; [`MODULES`]): the public one, and
//!   the administration's, which only its pages load; each with its
//!   wasm-bindgen glue (the pinned CLI of `wasm`) and its bootstrap;
//! - the stylesheets (`crates/central-web/style/`, joined as its
//!   `bundles.txt` says: one for every page, one more per kind of page), the
//!   scripts (`crates/central-web/js/`), the fonts and pictures
//!   (`crates/central-web/assets/`);
//! - every file under a content-hashed name (`/assets/<name>.<hash>.<ext>`)
//!   with a Subresource Integrity value, in `manifest.json`; a stylesheet's
//!   `url("/assets/<name>")` is rewritten to the hashed name;
//! - Brotli and gzip copies of text files where `brotli` and `gzip` exist;
//! - `notices.txt`: the licences of everything the browser receives;
//! - with `BAYLEE_SRC` (a Baylee checkout, as the deploy hook has), the
//!   client's screenshots and a fallback card status, which carry Wizards'
//!   material and so never enter this repository.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha384};

use crate::fail::{Fail, OrFail, Result};
use crate::{process, random, wasm, workspace};

/// The stylesheets' folder in `crates/central-web`, and its list of what is
/// joined into which served sheet.
const BUNDLES: &str = "style/bundles.txt";

/// The scripts served under hashed names.
const SCRIPTS: [&str; 10] = [
    "boot.js",
    "nav.js",
    "pwa.js",
    "hint.js",
    "clouds.js",
    "pow-worker.js",
    "home.js",
    "directory.js",
    "badges.js",
    "security.js",
];

const TARGET: &str = "wasm32-unknown-unknown";
const PROFILE: &str = "islands";

/// The islands' modules: the logical name of each (`<name>.wasm`, its glue
/// `<name>-glue.js`, its bootstrap `<name>.js`) and the features
/// `central-web-islands` is built with. The public module goes to every
/// page with islands; the administration's (`admin`) only to
/// `/{lang}/account/admin…` (`central-web`'s `shell::islands_script`). Each
/// is a cargo run of its own: in one run the features would meet, and the
/// public module would carry the administration again.
pub const MODULES: [(&str, &[&str]); 2] = [
    ("islands", &[]),
    ("admin-islands", &["--features", "admin"]),
];

/// What only the administration's code writes into a module: the class of
/// a figure's link to its work and one of a report's page. The public module holding
/// either, or the administration's lacking one, fails the build: an island
/// of the public module reached into the administration, or the marks no
/// longer say anything.
const ADMIN_ONLY: [&str; 2] = ["admin-figure-go", "fb-legend"];
const WEB: &str = "crates/central-web";

/// Builds the site into `target/site`.
///
/// # Errors
/// The first step that fails.
pub(crate) fn run(root: &Path) -> Result<()> {
    let target = wasm::target_dir(root);
    let out = target.join("site");
    if out.exists() {
        fs::remove_dir_all(&out).or_fail("target/site could not be cleared")?;
    }
    fs::create_dir_all(out.join("assets")).or_fail("target/site could not be made")?;
    let mut site = Site {
        out: out.clone(),
        files: BTreeMap::new(),
    };

    let web = root.join(WEB);
    copy_tree(&mut site, &web.join("assets/fonts"), "fonts")?;
    copy_tree(&mut site, &web.join("assets/img"), "img")?;
    copy_tree(&mut site, &web.join("assets/ranks"), "ranks")?;
    if let Some(baylee) = std::env::var_os("BAYLEE_SRC") {
        content(&mut site, Path::new(&baylee))?;
    }
    for name in SCRIPTS {
        let bytes = fs::read(web.join("js").join(name)).or_fail("a script is missing")?;
        let bytes = if name == "badges.js" {
            rank_pictures(&bytes, &site.files)?
        } else {
            bytes
        };
        site.add(name, &bytes)?;
    }
    islands(root, &target, &mut site)?;
    crypto(root, &target, &mut site)?;
    let languages = languages(&web)?;
    let list =
        fs::read_to_string(web.join(BUNDLES)).or_fail("the list of stylesheets is missing")?;
    for (name, parts) in bundles(&list)? {
        let mut css = String::new();
        for part in parts {
            css.push_str(&lean_css(
                &fs::read_to_string(web.join("style").join(format!("{part}.css")))
                    .or_fail("a stylesheet is missing")?,
            )?);
        }
        if name == "site" {
            css.push_str(&new_tab_rules(&web, &languages)?);
        }
        let css = site.rewrite(&css)?;
        site.add(&format!("{name}.css"), css.as_bytes())?;
    }

    for name in ["favicon.ico", "icon-192.png", "apple-touch-icon.png"] {
        fs::copy(web.join("assets").join(name), out.join(name))
            .or_fail("a root file is missing")?;
    }
    // The BIMI mark at its fixed address, byte for byte (`BIMI_SHA256`):
    // mail providers fetch it by that name and its profile is strict.
    let mark = fs::read(web.join("assets").join(BIMI)).or_fail("the BIMI mark is missing")?;
    if random::to_hex(&Sha256::digest(&mark)) != BIMI_SHA256 {
        return Err(Fail::new(
            "the BIMI mark is not the approved file: its bytes must not change",
        ));
    }
    fs::create_dir_all(out.join("bimi")).or_fail("target/site/bimi could not be made")?;
    fs::write(out.join(BIMI), &mark).or_fail("the BIMI mark could not be written")?;
    let worker = service_worker(&web.join("js/sw.js"), &site.files, &languages)?;
    fs::write(out.join("sw.js"), worker).or_fail("sw.js could not be written")?;
    fs::write(out.join("notices.txt"), notices(root)?)
        .or_fail("notices.txt could not be written")?;
    stage_security_audio(&web, &out, &languages)?;
    compress(&out)?;
    let manifest = json!({ "files": site.files, "build": build(root, &site.files) });
    fs::write(out.join("manifest.json"), format!("{manifest:#}\n"))
        .or_fail("manifest.json could not be written")?;
    println!(
        "Site built into {} ({} assets).",
        out.display(),
        site.files.len()
    );
    Ok(())
}

/// `badges.js` with every rank picture's address in this build, by its name
/// under `assets/ranks/`: the script fetches those a page shows.
fn rank_pictures(source: &[u8], files: &BTreeMap<String, Value>) -> Result<Vec<u8>> {
    const PLACE: &str = "/* the rank pictures */ {}";
    let text = std::str::from_utf8(source).or_fail("badges.js is not text")?;
    let ranks: BTreeMap<&str, &str> = files
        .iter()
        .filter_map(|(name, file)| Some((name.strip_prefix("ranks/")?, file["url"].as_str()?)))
        .collect();
    let map = serde_json::to_string(&ranks).or_fail("the rank pictures could not be written")?;
    let stamped = text.replacen(PLACE, &map, 1);
    if stamped == text {
        return Err(Fail::new("js/badges.js has no place for the rank pictures"));
    }
    Ok(stamped.into_bytes())
}

/// The served stylesheets of `style/bundles.txt`, each with the names of the
/// files joined into it: `name: part part …`, `#` a comment.
///
/// # Errors
/// A line of another shape.
pub fn bundles(list: &str) -> Result<Vec<(&str, Vec<&str>)>> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (name, parts) = line
                .split_once(':')
                .or_fail("a line of style/bundles.txt has no name")?;
            let parts: Vec<&str> = parts.split_whitespace().collect();
            if parts.is_empty() {
                return Err(Fail::new(format!(
                    "style/bundles.txt: {name} joins nothing"
                )));
            }
            Ok((name.trim(), parts))
        })
        .collect()
}

/// The BIMI mark (`/bimi/baylee.svg`): SVG Tiny PS, approved by the owner on
/// 12.11.2026 and served exactly as approved.
const BIMI: &str = "bimi/baylee.svg";
/// Its SHA-256: a tool that re-encodes it (an optimiser, an editor) breaks
/// the profile, and the certificate compares the mark.
const BIMI_SHA256: &str = "0a52483ccd21b5e32c852ce5d17df563ed347c160a70fc11b7966a3ec1e1f17b";

struct Site {
    out: PathBuf,
    files: BTreeMap<String, Value>,
}

impl Site {
    /// Writes `bytes` as `logical` under its hashed name and records it.
    fn add(&mut self, logical: &str, bytes: &[u8]) -> Result<String> {
        let hash = random::to_hex(&Sha256::digest(bytes));
        let (stem, extension) = logical
            .rsplit_once('.')
            .or_fail("an asset has no extension")?;
        let hashed = format!("{stem}.{}.{extension}", &hash[..12]);
        let path = self.out.join("assets").join(&hashed);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).or_fail("an asset folder could not be made")?;
        }
        fs::write(&path, bytes).or_fail("an asset could not be written")?;
        let url = format!("/assets/{hashed}");
        let integrity = format!("sha384-{}", base64(&Sha384::digest(bytes)));
        self.files.insert(
            logical.to_owned(),
            json!({ "url": url, "integrity": integrity }),
        );
        Ok(url)
    }

    /// `url("/assets/<logical>")` in a stylesheet, pointed at the hashed file.
    fn rewrite(&self, css: &str) -> Result<String> {
        let mut out = String::with_capacity(css.len());
        let mut rest = css;
        while let Some(at) = rest.find("url(\"/assets/") {
            out.push_str(&rest[..at]);
            let after = &rest[at + "url(\"/assets/".len()..];
            let end = after
                .find("\")")
                .or_fail("a stylesheet has an unclosed url()")?;
            let logical = &after[..end];
            let url = self
                .files
                .get(logical)
                .and_then(|entry| entry["url"].as_str())
                .ok_or_else(|| {
                    Fail::new(format!("the stylesheet names a missing asset: {logical}"))
                })?;
            let _ = write!(out, "url(\"{url}\")");
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        Ok(out)
    }
}

/// A build's stamp: the digest of every asset's address, shortened.
fn stamp(files: &BTreeMap<String, Value>) -> String {
    let every: String = files
        .values()
        .filter_map(|f| f.get("url").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n");
    random::to_hex(&Sha256::digest(every.as_bytes()))[..16].to_owned()
}

/// What this build is called, for the manifest and the footer's last line:
/// its stamp, and from the checkout the newest release tag the commit
/// descends from, how far past it the commit is, the commit and its day.
/// Whatever git cannot say (a build outside a checkout, a checkout without
/// tags) is left out; the site is built all the same. Nothing of the clock
/// goes in, so the same commit gives the same manifest.
fn build(root: &Path, files: &BTreeMap<String, Value>) -> Value {
    let git = |args: &[&str]| -> Option<String> {
        let output = process::capture(
            Command::new("git").arg("-C").arg(root).args(args),
            "git could not be run",
        )
        .ok()?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        (output.status.success() && !text.is_empty()).then_some(text)
    };
    // Only a release's tag names the version: `central-profiles`, the
    // pre-release that holds the build profiles (`.github/workflows/profile.yml`),
    // tags a commit on main too.
    let version = git(&["describe", "--tags", "--abbrev=0", "--match", "v*"]);
    let ahead = version
        .as_deref()
        .and_then(|tag| git(&["rev-list", "--count", &format!("{tag}..HEAD")]))
        .and_then(|count| count.parse::<u32>().ok())
        .unwrap_or(0);
    json!({
        "id": stamp(files),
        "version": version,
        "ahead": ahead,
        "commit": git(&["rev-parse", "HEAD"]),
        "date": git(&["log", "-1", "--format=%cs"]),
    })
}

/// The service worker with this build's stamp and the files the offline
/// page needs: the stylesheet, the scripts every page loads, the fonts and
/// the header's icon in both sizes. The stamp is the digest of every
/// asset's address, so a build that changes any file installs as a new
/// service worker.
fn service_worker(
    source: &Path,
    files: &BTreeMap<String, Value>,
    languages: &[String],
) -> Result<String> {
    let text = fs::read_to_string(source).or_fail("the service worker is missing")?;
    let url = |name: &str| -> Result<String> {
        files
            .get(name)
            .and_then(|f| f.get("url"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_fail("an asset the offline page needs is missing")
    };
    let mut offline = vec![
        url("site.css")?,
        url("boot.js")?,
        url("pwa.js")?,
        url("img/icon-192.webp")?,
        url("img/icon-96.webp")?,
    ];
    // The upright faces of the two scripts the fonts cover; the rarer
    // letters' files and the italics are kept as a page first asks for them.
    for name in [
        "fonts/Inter-latin.woff2",
        "fonts/Literata-latin.woff2",
        "fonts/Inter-cyrillic.woff2",
        "fonts/Literata-cyrillic.woff2",
    ] {
        offline.push(url(name)?);
    }
    let build = stamp(files);
    let assets =
        serde_json::to_string(&offline).or_fail("the offline list could not be written")?;
    let codes = serde_json::to_string(languages).or_fail("the languages could not be written")?;
    let stamped = text
        .replacen("\"__BUILD__\"", &format!("\"{build}\""), 1)
        .replacen(
            "/* the offline page's files */ []",
            &format!("/* the offline page's files */ {assets}"),
            1,
        )
        .replacen(
            "/* the site's languages */ [\"en\"]",
            &format!("/* the site's languages */ {codes}"),
            1,
        );
    if stamped.contains("__BUILD__") || !stamped.contains(&assets) || !stamped.contains(&codes) {
        return Err(Fail::new("the service worker's placeholders changed"));
    }
    Ok(stamped)
}

/// Reads every `*.ftl` file in a locale folder sorted by file name and joins
/// them with blank lines.
fn read_locale_dir(dir: &Path) -> Result<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).or_fail("a language's words are missing")? {
        let path = entry
            .or_fail("a language's words could not be read")?
            .path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "ftl") {
            files.push(path);
        }
    }
    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    if files.is_empty() {
        return Err(Fail::new("a language's words are missing"));
    }
    let mut parts = Vec::with_capacity(files.len());
    for file in files {
        parts.push(fs::read_to_string(&file).or_fail("a language's words are missing")?);
    }
    Ok(parts.join("\n\n"))
}

/// The site's languages: the folders of its words
/// (`crates/central-web/locales/<code>/*.ftl`, which `central-web`'s
/// build script holds to its own list), English first.
fn languages(web: &Path) -> Result<Vec<String>> {
    let mut codes = Vec::new();
    for entry in fs::read_dir(web.join("locales")).or_fail("the words' folders are missing")? {
        let entry = entry.or_fail("a words' folder could not be read")?;
        let path = entry.path();
        let has_ftl = path.is_dir()
            && fs::read_dir(&path).is_ok_and(|mut entries| {
                entries.any(|file| {
                    file.is_ok_and(|file| {
                        let file = file.path();
                        file.is_file() && file.extension().is_some_and(|ext| ext == "ftl")
                    })
                })
            });
        if has_ftl {
            codes.push(
                entry
                    .file_name()
                    .into_string()
                    .ok()
                    .or_fail("a words' folder has no plain name")?,
            );
        }
    }
    codes.sort_by_key(|code| (code != "en", code.clone()));
    if codes.first().map(String::as_str) != Some("en") {
        return Err(Fail::new("the English words are missing"));
    }
    Ok(codes)
}

/// A language's tag as `lang=` and `:lang()` write it, from its folder's
/// name: `pt-br` is `pt-BR`, `zh-hans` is `zh-Hans`.
fn language_tag(code: &str) -> String {
    code.split('-')
        .enumerate()
        .map(|(at, part)| match (at, part.len()) {
            (0, _) => part.to_owned(),
            (_, 2) => part.to_ascii_uppercase(),
            (_, 4) => {
                let (first, rest) = part.split_at(1);
                format!("{}{rest}", first.to_ascii_uppercase())
            }
            _ => part.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// A message of one line from a language's words, as plain text for a
/// stylesheet's string: nothing a string or a message could be closed or
/// opened with.
fn word(web: &Path, code: &str, id: &str) -> Result<String> {
    let text = read_locale_dir(&web.join("locales").join(code))?;
    text.lines()
        .find_map(|line| {
            let value = line.strip_prefix(id)?.trim_start().strip_prefix('=')?;
            Some(value.trim().to_owned())
        })
        .filter(|value| {
            !value.is_empty() && !value.contains(['{', '}', '<', '>', '"', '\\', '\'', ';'])
        })
        .or_fail("a language lacks a plain word the stylesheet needs")
}

/// What a screen reader hears after a link that leaves the site, in every
/// language but English (whose words `layout.css` carries): the arrow's
/// spoken text, from each language's `new-tab`.
fn new_tab_rules(web: &Path, languages: &[String]) -> Result<String> {
    let mut rules = String::new();
    for code in languages.iter().filter(|code| *code != "en") {
        let _ = writeln!(
            rules,
            ":lang({}) :where(p, li, dd, blockquote) > a[target=\"_blank\"]:not([class])::after{{content:\"\\2197\" / \" ({})\"}}",
            language_tag(code),
            word(web, code, "new-tab")?
        );
    }
    Ok(rules)
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                let index = usize::try_from((n >> (18 - 6 * i)) & 63).unwrap_or(0);
                out.push(char::from(ALPHABET[index]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Every file under `dir`, as `<prefix>/<relative path>`.
fn copy_tree(site: &mut Site, dir: &Path, prefix: &str) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .or_fail("an asset folder is missing")?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .or_fail("an asset name is not text")?;
        let logical = format!("{prefix}/{name}");
        if path.is_dir() {
            copy_tree(site, &path, &logical)?;
        } else {
            let bytes = fs::read(&path).or_fail("an asset could not be read")?;
            site.add(&logical, &bytes)?;
        }
    }
    Ok(())
}

/// Which of a Baylee checkout's `web/site/img/` files are the site's
/// recordings, each with its logical name: `shot-<name>.webp` is a still
/// (the poster), `shot-<name>.avif` a still or a loop of four to eight
/// seconds, both at 1200 px and, as `shot-<name>-640.*`, at 640. An AVIF is
/// taken only beside its poster of the same name and width, so no page
/// offers a loop that a reader who asked for less motion could not swap for
/// a still; `shot-<name>-still.avif` is a still of its own and needs none.
/// Sorted by file name, so the build is the same on every system.
fn shot_files(names: &[String]) -> Vec<(String, String)> {
    let plain = |stem: &str| {
        !stem.is_empty()
            && stem
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-' || b.is_ascii_digit())
    };
    let mut taken: Vec<(String, String)> = names
        .iter()
        .filter_map(|name| {
            let base = name.strip_prefix("shot-")?;
            let (stem, extension) = base.rsplit_once('.')?;
            if !matches!(extension, "avif" | "webp") || !plain(stem) {
                return None;
            }
            let still = stem.trim_end_matches("-640").ends_with("-still");
            if extension == "avif" && !still && !names.contains(&format!("shot-{stem}.webp")) {
                println!("Skipped {name}: no WebP poster beside it (shot-{stem}.webp).");
                return None;
            }
            let logical = match stem.strip_suffix("-640") {
                Some(stem) => format!("media/shot-{stem}-640.{extension}"),
                None => format!("media/shot-{stem}-1200.{extension}"),
            };
            Some((name.clone(), logical))
        })
        .collect();
    taken.sort();
    taken
}

/// The card status of Baylee's `sets.json` as the site reads it
/// (`central_web::data::CardStatus`): the totals and every set's counts,
/// those the file leaves out as none.
fn card_status(sets: &Value, tag: &str) -> Value {
    let count = |of: &Value, key: &str| of[key].as_u64().unwrap_or(0);
    let totals = &sets["totals"];
    let rows: Vec<Value> = sets["sets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|set| {
            json!({
                "code": set["code"].as_str().unwrap_or(""),
                "name": set["name"].as_str().unwrap_or(""),
                "released": set["released"].as_str().unwrap_or(""),
                "implemented": count(set, "implemented"),
                "generated": count(set, "generated"),
                "partial": count(set, "partial"),
                "never": count(set, "never"),
                "total": count(set, "total"),
            })
        })
        .collect();
    json!({
        "stats": {
            "implemented": count(totals, "implemented"),
            "generated": count(totals, "generated"),
            "partial": count(totals, "partial"),
            "total": count(sets, "corpus"),
        },
        "tag": tag,
        "date": sets["generated_at"].as_str().and_then(|d| d.get(..10)).unwrap_or(""),
        "sets": rows,
    })
}

/// The client's screenshots and a fallback card status from a Baylee
/// checkout (`web/site/img/shot-*`, `web/site/data/sets.json`).
fn content(site: &mut Site, baylee: &Path) -> Result<()> {
    let img = baylee.join("web/site/img");
    let names: Vec<String> = fs::read_dir(&img)
        .or_fail("BAYLEE_SRC has no web/site/img")?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let mut shots = 0;
    for (name, logical) in shot_files(&names) {
        site.add(
            &logical,
            &fs::read(img.join(&name)).or_fail("a screenshot could not be read")?,
        )?;
        shots += 1;
    }
    let sets: Value = serde_json::from_str(
        &fs::read_to_string(baylee.join("web/site/data/sets.json"))
            .or_fail("BAYLEE_SRC has no card status")?,
    )
    .or_fail("Baylee's sets.json is malformed")?;
    let tag = process::capture(
        Command::new("git")
            .arg("-C")
            .arg(baylee)
            // a release's tag alone: Baylee tags its servers' commits too
            // (`server/v…`)
            .args(["describe", "--tags", "--abbrev=0", "--match", "v*"]),
        "git describe failed in BAYLEE_SRC",
    )
    .map_or_default(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned());
    let cards = card_status(&sets, &tag);
    let fallback = site.out.join("fallback");
    fs::create_dir_all(&fallback).or_fail("target/site/fallback could not be made")?;
    fs::write(fallback.join("cards.json"), format!("{cards:#}\n"))
        .or_fail("cards.json could not be written")?;
    println!("Content from BAYLEE_SRC: {shots} screenshots and the card status.");
    Ok(())
}

/// A stylesheet without its comments, blank lines and indentation: a
/// fifth less to send before the first paint. Strings are kept as written
/// (a comment's opening inside one is text); a string broken over a line
/// is refused, since its indentation would be part of it.
fn lean_css(css: &str) -> Result<String> {
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                out.push(c);
                if c == '\\' {
                    match chars.next() {
                        Some('\n') | None => {
                            return Err(Fail::new("a stylesheet's string runs over a line"));
                        }
                        Some(next) => out.push(next),
                    }
                } else if c == '\n' {
                    return Err(Fail::new("a stylesheet's string is not closed"));
                } else if c == q {
                    quote = None;
                }
            }
            None if c == '/' && chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = '\0';
                loop {
                    match chars.next() {
                        Some('/') if last == '*' => break,
                        Some(next) => last = next,
                        None => return Err(Fail::new("a stylesheet's comment is not closed")),
                    }
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                }
                out.push(c);
            }
        }
    }
    let mut lean = String::with_capacity(out.len());
    for line in out.lines().map(str::trim).filter(|line| !line.is_empty()) {
        lean.push_str(line);
        lean.push('\n');
    }
    Ok(lean)
}

/// The islands' modules ([`MODULES`]), each with its glue and its
/// bootstrap (`js/islands.js` with the module's hashed addresses written
/// in), and the check that only the administration's module holds the
/// administration ([`ADMIN_ONLY`]).
fn islands(root: &Path, target: &Path, site: &mut Site) -> Result<()> {
    let bindgen = wasm::cli(target)?;
    let home = wasm::cargo_home()?;
    let template = fs::read_to_string(root.join(WEB).join("js/islands.js"))
        .or_fail("js/islands.js is missing")?;
    for (name, features) in MODULES {
        let (module, glue) = module(root, target, &bindgen, &home, name, features)?;
        let administration = features.contains(&"admin");
        for mark in ADMIN_ONLY {
            if wasm::contains(&module, mark.as_bytes()) != administration {
                return Err(Fail::new(format!(
                    "{name}.wasm {} the administration's {mark}",
                    if administration { "lacks" } else { "carries" }
                )));
            }
        }
        let wasm_url = site.add(&format!("{name}.wasm"), &module)?;
        let glue_url = site.add(&format!("{name}-glue.js"), &glue)?;
        let boot = bootstrap(&template, &glue_url, &wasm_url)?;
        site.add(&format!("{name}.js"), boot.as_bytes())?;
    }
    Ok(())
}

/// `js/islands.js` loading the glue at `glue_url` and the module at
/// `wasm_url`.
fn bootstrap(template: &str, glue_url: &str, wasm_url: &str) -> Result<String> {
    let boot = template
        .replace("./islands-glue.js", glue_url)
        .replace("./islands.wasm", wasm_url);
    if boot == template {
        return Err(Fail::new(
            "js/islands.js names neither ./islands-glue.js nor ./islands.wasm",
        ));
    }
    Ok(boot)
}

/// `CARGO_ENCODED_RUSTFLAGS` for `central-web-islands`: remaps local paths and
/// names the browser WebAssembly features the islands use (`bulk-memory`,
/// `mutable-globals`, `nontrapping-fptoint`, `sign-ext`), and `simd128` off:
/// with it browsers before Safari 16.4 cannot run the islands, for 1 % in
/// size (docs/xtask.md, the site's assets). Kept separate from
/// `central-web-crypto` so `cargo xtask wasm --check` stays byte-locked.
fn islands_rustflags(root: &Path, home: &Path) -> OsString {
    let mut flags = wasm::remap_flags(root, home);
    flags.push("\u{1f}-C\u{1f}target-feature=+bulk-memory,+mutable-globals,+nontrapping-fptoint,+sign-ext,-simd128");
    flags
}

/// Binaryen `wasm-opt` arguments for maximum size + runtime convergence.
fn wasm_opt_args(input: &Path, output: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "-Oz",
        "--converge",
        "--enable-bulk-memory",
        "--enable-mutable-globals",
        "--enable-nontrapping-float-to-int",
        "--enable-sign-ext",
        "--enable-reference-types",
        "--strip-debug",
        "--strip-producers",
        "--strip-dwarf",
        "-o",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.push(output.as_os_str().to_os_string());
    args.push(input.as_os_str().to_os_string());
    args
}

/// Runs `wasm-opt` when installed (mandatory if `CENTRAL_REQUIRE_WASM_OPT=1`).
fn optimize_wasm(name: &str, path: &Path) -> Result<()> {
    let required = std::env::var("CENTRAL_REQUIRE_WASM_OPT").is_ok_and(|v| v == "1");
    let available = Command::new("wasm-opt")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !available {
        if required {
            return Err(Fail::new(
                "wasm-opt is required (CENTRAL_REQUIRE_WASM_OPT=1) but missing from PATH",
            ));
        }
        return Ok(());
    }
    let before = fs::metadata(path)
        .or_fail("the islands' module is missing")?
        .len();
    let optimized = path.with_extension("opt.wasm");
    process::succeed(
        Command::new("wasm-opt").args(wasm_opt_args(path, &optimized)),
        "wasm-opt failed for the islands",
    )?;
    fs::rename(&optimized, path)
        .or_fail("optimized islands module could not be moved into place")?;
    let after = fs::metadata(path)
        .or_fail("optimized islands module missing")?
        .len();
    let pct = if before > 0 && after <= before {
        ((before - after) * 100) / before
    } else {
        0
    };
    println!(
        "wasm-opt {name}: {} KiB -> {} KiB (-{pct}%)",
        before / 1024,
        after / 1024
    );
    Ok(())
}

/// `central-web-islands` built with `features` in a cargo run of its own,
/// then through wasm-bindgen as `name`: the module and its glue.
fn module(
    root: &Path,
    target: &Path,
    bindgen: &Path,
    home: &Path,
    name: &str,
    features: &[&str],
) -> Result<(Vec<u8>, Vec<u8>)> {
    process::succeed(
        Command::new(workspace::cargo())
            .args([
                "build",
                "--locked",
                "-p",
                "central-web-islands",
                "--lib",
                "--target",
                TARGET,
                "--profile",
                PROFILE,
            ])
            .args(features)
            .env("CARGO_ENCODED_RUSTFLAGS", islands_rustflags(root, home))
            .current_dir(root),
        "the islands' WebAssembly build failed",
    )?;
    // the next run writes the same file, so the glue is made from it now
    let built = target
        .join(TARGET)
        .join(PROFILE)
        .join("central_web_islands.wasm");
    let glue = target.join("site-bindgen").join(name);
    if glue.exists() {
        fs::remove_dir_all(&glue).or_fail("the glue folder could not be cleared")?;
    }
    process::succeed(
        Command::new(bindgen)
            .args([
                "--target",
                "web",
                "--remove-name-section",
                "--remove-producers-section",
                "--out-name",
                name,
                "--out-dir",
            ])
            .arg(&glue)
            .arg(&built),
        "wasm-bindgen failed for the islands",
    )?;
    let wasm_path = glue.join(format!("{name}_bg.wasm"));
    optimize_wasm(name, &wasm_path)?;
    let module = fs::read(&wasm_path).or_fail("the islands' module is missing")?;
    for local in [root, home] {
        if wasm::contains(&module, local.to_string_lossy().as_bytes()) {
            return Err(Fail::new(format!("{name}.wasm names a local path")));
        }
    }
    let glue = fs::read(glue.join(format!("{name}.js"))).or_fail("the islands' glue is missing")?;
    Ok((module, glue))
}

/// The browser crypto (`crates/central-web/crypto`, checked against its
/// `SHA256SUMS` in production, or built with `--features dev-endpoint` when
/// `BAYLEE_CENTRAL_DEV_ENDPOINT` names a strict loopback HTTP origin), and
/// the Worker that loads it.
fn crypto(root: &Path, target: &Path, site: &mut Site) -> Result<()> {
    let (glue, module) = match std::env::var_os("BAYLEE_CENTRAL_DEV_ENDPOINT") {
        Some(raw) => {
            let endpoint = raw
                .to_str()
                .ok_or_else(|| Fail::new("BAYLEE_CENTRAL_DEV_ENDPOINT must be valid UTF-8"))?;
            dev_crypto(root, target, endpoint)?
        }
        None => committed_crypto(root)?,
    };
    let glue_url = site.add("crypto-glue.js", &glue)?;
    let module_url = site.add("crypto.wasm", &module)?;
    let template = fs::read_to_string(root.join(WEB).join("js/crypto-worker.js"))
        .or_fail("js/crypto-worker.js is missing")?;
    let worker = template
        .replace("\"./central_web_crypto.js\"", &format!("\"{glue_url}\""))
        .replace(
            "\"./central_web_crypto_bg.wasm\"",
            &format!("\"{module_url}\""),
        );
    if worker == template {
        return Err(Fail::new("js/crypto-worker.js names neither crypto file"));
    }
    site.add("crypto-worker.js", worker.as_bytes())?;
    Ok(())
}

fn committed_crypto(root: &Path) -> Result<(Vec<u8>, Vec<u8>)> {
    let dir = root.join(wasm::OUTPUT);
    let sums =
        fs::read_to_string(dir.join(wasm::SUMS)).or_fail("the crypto's SHA256SUMS is missing")?;
    let read = |name: &str| -> Result<Vec<u8>> {
        let bytes = fs::read(dir.join(name)).or_fail("a crypto file is missing")?;
        let want = sums
            .lines()
            .find_map(|line| line.strip_suffix(name).map(str::trim))
            .or_fail("SHA256SUMS does not name a crypto file")?;
        if random::to_hex(&Sha256::digest(&bytes)) != want {
            return Err(Fail::new(format!("{name} does not match SHA256SUMS")));
        }
        Ok(bytes)
    };
    Ok((
        read("central_web_crypto.js")?,
        read("central_web_crypto_bg.wasm")?,
    ))
}

fn dev_crypto(root: &Path, target: &Path, endpoint: &str) -> Result<(Vec<u8>, Vec<u8>)> {
    let endpoint = loopback_dev_origin(endpoint)
        .ok_or_else(|| Fail::new("BAYLEE_CENTRAL_DEV_ENDPOINT must be http://<loopback>:<port>"))?;
    let gateway = match std::env::var_os("BAYLEE_CENTRAL_DEV_GATEWAY") {
        Some(raw) => {
            let text = raw
                .to_str()
                .ok_or_else(|| Fail::new("BAYLEE_CENTRAL_DEV_GATEWAY must be valid UTF-8"))?;
            Some(loopback_dev_origin(text).ok_or_else(|| {
                Fail::new("BAYLEE_CENTRAL_DEV_GATEWAY must be http://<loopback>:<port>")
            })?)
        }
        None => None,
    };
    let bindgen = wasm::cli(target)?;
    let home = wasm::cargo_home()?;
    let mut cargo_cmd = Command::new(workspace::cargo());
    cargo_cmd
        .args([
            "build",
            "--locked",
            "-p",
            "central-web-crypto",
            "--target",
            TARGET,
            "--profile",
            "wasm",
            "--features",
            "dev-endpoint",
        ])
        .env("CARGO_ENCODED_RUSTFLAGS", wasm::remap_flags(root, &home))
        .env("BAYLEE_CENTRAL_DEV_ENDPOINT", &endpoint)
        .current_dir(root);
    if let Some(gw) = &gateway {
        cargo_cmd.env("BAYLEE_CENTRAL_DEV_GATEWAY", gw);
    } else {
        cargo_cmd.env_remove("BAYLEE_CENTRAL_DEV_GATEWAY");
    }
    process::succeed(
        &mut cargo_cmd,
        "the development crypto WebAssembly build failed",
    )?;

    let built = target
        .join(TARGET)
        .join("wasm")
        .join("central_web_crypto.wasm");
    let glue_dir = target.join("site-bindgen").join("dev-crypto");
    if glue_dir.exists() {
        fs::remove_dir_all(&glue_dir).or_fail("the dev-crypto glue folder could not be cleared")?;
    }
    process::succeed(
        Command::new(bindgen)
            .args([
                "--target",
                "web",
                "--remove-name-section",
                "--remove-producers-section",
                "--out-dir",
            ])
            .arg(&glue_dir)
            .arg(&built),
        "wasm-bindgen failed for development crypto",
    )?;
    let module = fs::read(glue_dir.join("central_web_crypto_bg.wasm"))
        .or_fail("the development crypto module is missing")?;
    for local in [root, &home] {
        if wasm::contains(&module, local.to_string_lossy().as_bytes()) {
            return Err(Fail::new("development crypto.wasm names a local path"));
        }
    }
    let glue = fs::read(glue_dir.join("central_web_crypto.js"))
        .or_fail("the development crypto glue is missing")?;
    Ok((glue, module))
}

fn loopback_dev_origin(value: &str) -> Option<String> {
    let rest = value.strip_prefix("http://")?;
    let address: std::net::SocketAddr = rest.parse().ok()?;
    if !address.ip().is_loopback() || address.port() == 0 {
        return None;
    }
    Some(format!("http://{address}"))
}

/// Copies generated `/static/audio/security/{lang}/*` assets into `target/site`
/// and writes lightweight `available: false` `cues.json` stubs where audio has
/// not been synthesized yet so browsers never receive 404 console errors.
fn stage_security_audio(web: &Path, out: &Path, languages: &[String]) -> Result<()> {
    let source_root = web.join("static/audio/security");
    let target_root = out.join("static/audio/security");
    for code in languages {
        let lang_target = target_root.join(code);
        fs::create_dir_all(&lang_target)
            .or_fail("target/site/static/audio/security could not be made")?;
        let lang_source = source_root.join(code);
        if lang_source.is_dir() {
            for entry in fs::read_dir(&lang_source)
                .or_fail("static/audio/security could not be read")?
                .flatten()
            {
                let path = entry.path();
                if path.is_file()
                    && let Some(name) = path.file_name().and_then(|n| n.to_str())
                    && (name == "cues.json"
                        || Path::new(name)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("opus")))
                {
                    fs::copy(&path, lang_target.join(name))
                        .or_fail("a security audio file could not be copied")?;
                }
            }
        }
        let cues_target = lang_target.join("cues.json");
        if !cues_target.exists() {
            fs::write(&cues_target, b"{\"available\":false,\"parts\":{}}\n")
                .or_fail("placeholder cues.json could not be written")?;
        }
    }
    Ok(())
}

/// Brotli and gzip copies of the text files, where the tools exist; a
/// missing tool is no failure (Caddy compresses then).
fn compress(out: &Path) -> Result<()> {
    let have = |tool: &str| {
        Command::new(tool)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let (brotli, gzip) = (have("brotli"), have("gzip"));
    let mut stack = vec![out.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)
            .or_fail("target/site could not be read")?
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let text = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                matches!(e, "css" | "js" | "wasm" | "svg" | "txt" | "json" | "ico")
            });
            if !text || path.file_name().is_some_and(|n| n == "manifest.json") {
                continue;
            }
            if brotli {
                process::succeed(
                    Command::new("brotli")
                        .args(["-q", "11", "-k", "-f"])
                        .arg(&path),
                    "brotli failed",
                )?;
            }
            if gzip {
                process::succeed(
                    Command::new("gzip")
                        .args(["-9", "-k", "-f", "-n"])
                        .arg(&path),
                    "gzip failed",
                )?;
            }
        }
    }
    Ok(())
}

/// The licences of everything the browser receives: the fonts, the icons,
/// and every crate in the islands' module, each with its own licence files.
fn notices(root: &Path) -> Result<String> {
    let mut text = String::from(
        "baylee.app: third-party notices\n\
         ================================\n\n\
         Fonts: Inter (Copyright 2016 The Inter Project Authors) and Literata (Copyright 2017\n\
         The Literata Project Authors), SIL Open Font License 1.1; the licence texts are served\n\
         beside the fonts.\n\n\
         Icons: Lucide (lucide-static 1.60.0), ISC License, Copyright (c) 2026 Lucide Icons and\n\
         Contributors; parts derived from Feather, MIT License, Copyright (c) 2013-2023 Cole Bemis.\n\
         The marks of Windows, Apple and Linux: Font Awesome Free 7.3.1 by Fonticons, Inc.,\n\
         CC BY 4.0 (https://fontawesome.com/license/free), unchanged.\n\n\
         The interactive parts are Rust compiled to WebAssembly from these crates:\n\n",
    );
    let output = process::capture(
        Command::new(workspace::cargo())
            .args([
                "metadata",
                "--format-version",
                "1",
                "--locked",
                "--offline",
                "--filter-platform",
                TARGET,
            ])
            .current_dir(root),
        "cargo metadata failed",
    )?;
    // Offline on purpose: a build reaches for nothing. A cache that lacks a
    // locked package (a job that built only this site) ends here, not at a
    // parser that is handed nothing.
    if !output.status.success() {
        return Err(Fail::new(
            "cargo metadata failed offline: run `cargo fetch --locked` first",
        ));
    }
    let metadata: Value =
        serde_json::from_slice(&output.stdout).or_fail("cargo metadata is malformed")?;
    let reachable = islands_graph(&metadata);
    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for package in metadata["packages"].as_array().into_iter().flatten() {
        let id = package["id"].as_str().unwrap_or("");
        if !reachable.contains(id) || package["source"].is_null() {
            continue;
        }
        let name = format!(
            "{} {}",
            package["name"].as_str().unwrap_or(""),
            package["version"].as_str().unwrap_or("")
        );
        let _ = writeln!(
            text,
            "- {name}: {}",
            package["license"]
                .as_str()
                .unwrap_or("see its licence files")
        );
        let dir = Path::new(package["manifest_path"].as_str().unwrap_or(""))
            .parent()
            .map(Path::to_path_buf);
        for entry in dir
            .and_then(|dir| fs::read_dir(dir).ok())
            .into_iter()
            .flatten()
            .flatten()
        {
            let file = entry.file_name().to_string_lossy().to_uppercase();
            let licence = ["LICENSE", "LICENCE", "COPYING", "NOTICE"]
                .iter()
                .any(|start| file.starts_with(start));
            if licence && let Ok(body) = fs::read_to_string(entry.path()) {
                texts.entry(body).or_default().push(name.clone());
            }
        }
    }
    let assets = root.join(WEB).join("assets");
    for (title, file) in [
        ("Inter", "fonts/OFL-Inter.txt"),
        ("Literata", "fonts/OFL-Literata.txt"),
        ("Lucide", "LICENSE-lucide.txt"),
        ("Font Awesome Free", "LICENSE-fontawesome.txt"),
    ] {
        let body = fs::read_to_string(assets.join(file)).or_fail("a licence text is missing")?;
        let _ = write!(
            text,
            "\n----------------------------------------------------------------\n{title}\n\n{body}\n"
        );
    }
    text.push_str(
        "\nThe crates' licence texts follow, each once, with the crates it belongs to.\n",
    );
    for (body, owners) in texts {
        let _ = write!(
            text,
            "\n----------------------------------------------------------------\n{}\n\n{body}\n",
            owners.join(", ")
        );
    }
    Ok(text)
}

/// The ids of every package `central-web-islands` reaches through normal
/// dependencies on the browser's target.
fn islands_graph(metadata: &Value) -> std::collections::BTreeSet<String> {
    let nodes = metadata["resolve"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let start = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|package| package["name"] == "central-web-islands")
        .and_then(|package| package["id"].as_str())
        .unwrap_or("")
        .to_owned();
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![start];
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(node) = nodes.iter().find(|node| node["id"] == id.as_str()) else {
            continue;
        };
        for dependency in node["deps"].as_array().into_iter().flatten() {
            let normal = dependency["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|kind| kind["kind"].is_null());
            if normal && let Some(pkg) = dependency["pkg"].as_str() {
                stack.push(pkg.to_owned());
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use sha2::{Digest as _, Sha256};

    use super::{
        ADMIN_ONLY, BIMI, BIMI_SHA256, MODULES, WEB, bootstrap, language_tag, languages, lean_css,
        new_tab_rules, read_locale_dir, word,
    };
    use crate::{random, workspace};

    #[test]
    fn a_loop_is_taken_only_beside_its_poster() {
        let names: Vec<String> = [
            "shot-hero.avif",
            "shot-hero.webp",
            "shot-hero-640.avif",
            "shot-hero-640.webp",
            "shot-adventure.avif",
            "shot-adventure-640.webp",
            "shot-table-duel-still.avif",
            "shot-table-duel-still-640.avif",
            "shot-Bad.webp",
            "shot-.webp",
            "shot-x.png",
            "og.jpg",
        ]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
        let taken = super::shot_files(&names);
        let logical: Vec<&str> = taken.iter().map(|(_, logical)| logical.as_str()).collect();
        assert_eq!(
            logical,
            [
                "media/shot-adventure-640.webp",
                "media/shot-hero-640.avif",
                "media/shot-hero-640.webp",
                "media/shot-hero-1200.avif",
                "media/shot-hero-1200.webp",
                "media/shot-table-duel-still-640.avif",
                "media/shot-table-duel-still-1200.avif",
            ]
        );
    }

    /// What the site shows of the cards until GitHub has answered: the
    /// checkout's own numbers, every set's with them, so the cards page has
    /// its table from the first request on.
    #[test]
    fn the_fallback_card_status_is_the_checkout_s() {
        let sets = serde_json::json!({
            "corpus": 34240,
            "generated_at": "2026-12-19T07:49:22Z",
            "totals": {"implemented": 3, "generated": 2, "partial": 1, "absent": 9},
            "sets": [{
                "code": "lea", "name": "Limited Edition Alpha", "released": "1993-08-05",
                "implemented": 286, "never": 4, "total": 290, "position": 0
            }],
        });
        assert_eq!(
            super::card_status(&sets, "v0.4.4-beta.o1"),
            serde_json::json!({
                "stats": {"implemented": 3, "generated": 2, "partial": 1, "total": 34240},
                "tag": "v0.4.4-beta.o1",
                "date": "2026-12-19",
                "sets": [{
                    "code": "lea", "name": "Limited Edition Alpha", "released": "1993-08-05",
                    "implemented": 286, "generated": 0, "partial": 0, "never": 4, "total": 290
                }],
            })
        );
    }

    /// Two modules, each its own names: the public one built without
    /// features, the administration's with `admin` alone; the bootstrap of
    /// each is `js/islands.js` with that module's addresses, and a template
    /// that names neither is refused. The marks the build checks the split
    /// by are written in the administration's code and nowhere else.
    #[test]
    fn the_islands_are_two_modules_with_one_bootstrap() {
        let names: Vec<&str> = MODULES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["islands", "admin-islands"]);
        assert_eq!(
            MODULES[0].1,
            &[] as &[&str],
            "the public module: no feature"
        );
        assert_eq!(MODULES[1].1, ["--features", "admin"]);
        let web = workspace::root().expect("root").join(WEB);
        let template = std::fs::read_to_string(web.join("js/islands.js")).expect("bootstrap");
        let boot = bootstrap(
            &template,
            "/assets/admin-islands-glue.0123456789ab.js",
            "/assets/admin-islands.0123456789ab.wasm",
        )
        .expect("bootstrap");
        assert!(boot.contains("import(\"/assets/admin-islands-glue.0123456789ab.js\")"));
        assert!(boot.contains("\"/assets/admin-islands.0123456789ab.wasm\""));
        assert!(!boot.contains("./islands"));
        assert!(bootstrap("export {};", "/a.js", "/a.wasm").is_err());
        let islands = web.join("src/islands");
        for mark in ADMIN_ONLY {
            let mut found = Vec::new();
            let mut stack = vec![islands.clone()];
            while let Some(dir) = stack.pop() {
                for entry in std::fs::read_dir(dir).expect("folder").flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else if std::fs::read_to_string(&path)
                        .expect("source")
                        .contains(mark)
                    {
                        found.push(path);
                    }
                }
            }
            assert!(!found.is_empty(), "{mark}");
            for path in found {
                let part = path.strip_prefix(&islands).expect("inside");
                assert!(
                    part.starts_with("admin") || part.starts_with("feedback"),
                    "{mark} in {}",
                    part.display()
                );
            }
        }
    }

    /// The BIMI mark is the file the owner approved, byte for byte, and
    /// holds nothing that runs or loads: no script, no handler, no link or
    /// image of another file (its `url(#…)` name its own gradients).
    #[test]
    fn the_bimi_mark_is_the_approved_file_and_inert() {
        let path = workspace::root()
            .expect("root")
            .join(WEB)
            .join("assets")
            .join(BIMI);
        let bytes = std::fs::read(path).expect("the BIMI mark");
        assert_eq!(random::to_hex(&Sha256::digest(&bytes)), BIMI_SHA256);
        let text = std::str::from_utf8(&bytes).expect("text");
        assert!(text.starts_with(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.2\" baseProfile=\"tiny-ps\""
        ));
        let lower = text.to_ascii_lowercase();
        for forbidden in [
            "<script",
            "javascript:",
            "<foreignobject",
            "<image",
            "href=",
            "@import",
        ] {
            assert!(!lower.contains(forbidden), "{forbidden}");
        }
        // no event handler: an attribute named on… anywhere
        for (at, _) in lower.match_indices(" on") {
            let name: String = lower[at + 3..]
                .chars()
                .take_while(char::is_ascii_alphabetic)
                .collect();
            let after = lower[at + 3 + name.len()..].trim_start();
            assert!(name.is_empty() || !after.starts_with('='), "on{name}");
        }
        for reference in lower.match_indices("url(").map(|(at, _)| &lower[at..]) {
            assert!(
                reference.starts_with("url(#"),
                "{}",
                &reference[..20.min(reference.len())]
            );
        }
    }

    #[test]
    fn a_lean_stylesheet_keeps_rules_and_strings() {
        let css = "/* a note\n   on two lines */\n.a {\n  content: \"/* not a comment */\";\n  color: red; /* why */\n}\n\n\n.b{quotes:'\\'' '\\''}\n";
        assert_eq!(
            lean_css(css).expect("lean"),
            ".a {\ncontent: \"/* not a comment */\";\ncolor: red;\n}\n.b{quotes:'\\'' '\\''}\n"
        );
        assert_eq!(lean_css("/*/ still */.c{}").expect("lean"), ".c{}\n");
        assert!(lean_css(".a{content:\"x\\\ny\"}").is_err());
        assert!(lean_css(".a{content:\"x\n\"}").is_err());
        assert!(lean_css(".a{} /* open").is_err());
    }
    #[test]
    fn a_language_s_tag_from_its_folder() {
        for (code, tag) in [
            ("en", "en"),
            ("pt-br", "pt-BR"),
            ("zh-hans", "zh-Hans"),
            ("zh-hant", "zh-Hant"),
            ("ru", "ru"),
        ] {
            assert_eq!(language_tag(code), tag);
        }
    }

    #[test]
    fn every_language_has_its_words_for_the_stylesheet() {
        let web = workspace::root().expect("root").join(WEB);
        let languages = languages(&web).expect("languages");
        assert_eq!(languages.first().map(String::as_str), Some("en"));
        assert!(languages.len() >= 11, "{languages:?}");
        let rules = new_tab_rules(&web, &languages).expect("rules");
        assert_eq!(rules.lines().count(), languages.len() - 1);
        assert!(rules.contains(":lang(zh-Hant) ") && rules.contains(":lang(de) "));
        assert!(!rules.contains(":lang(en) "));
        // a word that could close the string or the rule is refused
        assert!(word(&web, "en", "new-tab").is_ok());
        assert!(word(&web, "en", "no-such-word").is_err());
        assert!(
            word(&web, "en", "foot-colophon").is_err(),
            "a message with tags"
        );
    }

    /// A language whose file is still the English one must not go out as a
    /// language of its own: names and technical words may match, the text
    /// may not.
    #[test]
    fn no_language_is_english_under_another_name() {
        let web = workspace::root().expect("root").join(WEB);
        let read = |code: &str| {
            read_locale_dir(&web.join("locales").join(code)).expect("a language's words")
        };
        let english = read("en");
        let english: std::collections::BTreeSet<&str> = english
            .lines()
            .filter(|line| line.contains(" = ") && !line.starts_with('#'))
            .collect();
        for code in languages(&web).expect("languages") {
            if code == "en" {
                continue;
            }
            let own = read(&code);
            let lines: Vec<&str> = own
                .lines()
                .filter(|line| line.contains(" = ") && !line.starts_with('#'))
                .collect();
            let same = lines.iter().filter(|line| english.contains(**line)).count();
            assert!(lines.len() > 600, "{code}: {} messages", lines.len());
            assert!(
                same * 100 < lines.len() * 12,
                "{code}: {same} of {} messages are the English ones",
                lines.len()
            );
        }
    }

    #[test]
    fn loopback_dev_origin_accepts_only_loopback_http_with_nonzero_port() {
        assert_eq!(
            super::loopback_dev_origin("http://127.0.0.1:28790").as_deref(),
            Some("http://127.0.0.1:28790")
        );
        assert_eq!(
            super::loopback_dev_origin("http://[::1]:28790").as_deref(),
            Some("http://[::1]:28790")
        );
        for bad in [
            "https://baylee.app",
            "https://central.baylee.app",
            "https://127.0.0.1:28790",
            "http://localhost:28790",
            "http://192.168.0.53:28790",
            "http://127.0.0.1:0",
            "http://127.0.0.1:28790/",
            "http://127.0.0.1:28790/v1",
            "http://[[::1]]:28790",
            "http://::1:28790",
            "http://[127.0.0.1]:28790",
            "http://127.0.0.1:28790?host=example.com",
            "http://127.0.0.1:28790#fragment",
            "http://user@127.0.0.1:28790",
            "http://127.0.0.1:65536",
            "http://[::ffff:127.0.0.1]:28790",
        ] {
            assert_eq!(super::loopback_dev_origin(bad), None, "{bad}");
        }
    }

    #[test]
    fn islands_rustflags_keep_simd_off_without_breaking_remap() {
        let flags = super::islands_rustflags(
            std::path::Path::new("/work/repo"),
            std::path::Path::new("/work/home"),
        )
        .to_string_lossy()
        .into_owned();
        let parts: Vec<&str> = flags.split('\u{1f}').collect();
        assert_eq!(parts[0], "--remap-path-prefix=/work/home=/cargo");
        assert_eq!(parts[1], "--remap-path-prefix=/work/repo=/central");
        assert_eq!(parts[2], "-C");
        assert!(parts[3].starts_with("target-feature="));
        assert!(parts[3].contains("+bulk-memory"));
        assert!(parts[3].ends_with(",-simd128"));
        assert!(!parts[3].contains("+simd128"));
    }

    #[test]
    fn wasm_opt_args_enable_size_convergence_and_stripping_but_no_simd() {
        let args = super::wasm_opt_args(
            std::path::Path::new("in.wasm"),
            std::path::Path::new("out.wasm"),
        );
        let strs: Vec<String> = args
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert!(strs.contains(&"-Oz".to_owned()));
        assert!(strs.contains(&"--converge".to_owned()));
        assert!(!strs.contains(&"--enable-simd".to_owned()));
        assert!(strs.contains(&"--strip-debug".to_owned()));
        assert_eq!(strs.last().map(String::as_str), Some("in.wasm"));
    }
}
