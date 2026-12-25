//! `cargo xtask pictures [name…]`: the site's pictures from their originals
//! (`crates/central-web/pictures.json`), so that every picture gets the same
//! treatment (owner, 24.12.2026):
//!
//! - AVIF at a constant quality, not at a fixed size: a quiet sky costs
//!   little, a crowded tavern what it needs. Ten bits a channel, so skies
//!   and dark wood show no bands. The quality is chosen per picture by
//!   looking at it, and the lowest score (SSIMULACRA2) its files may have
//!   stands beside it: a file under it fails the task.
//! - several widths of each, so a phone gets no more than it can show, and
//!   one WebP for a browser without AVIF.
//!
//! The originals are Baylee's own paintings, read from a Baylee checkout
//! (`BAYLEE_SRC`) at the commit the list names, or pictures of the running
//! client that this repository keeps (`crates/central-web/pictures/`, without
//! a commit). Each is compared with the digest the list names, so a
//! derivative always comes from the lossless original and never from
//! another derivative. The files it
//! writes are committed (`crates/central-web/assets/img/`); a build needs
//! none of this.
//!
//! It calls `git`, `ffmpeg` (cropping and scaling at 16 bits, the WebP) and
//! `avifenc`; `ssimulacra2` and `avifdec` measure where they are installed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::fail::{Fail, OrFail, Result};
use crate::{process, random};

const LIST: &str = "crates/central-web/pictures.json";
const TO: &str = "crates/central-web/assets/img";

/// One picture of the list.
struct Picture {
    name: String,
    /// The Baylee commit the original is read at; none for one kept here.
    commit: Option<String>,
    path: String,
    sha256: String,
    /// `width:height:x:y` of the part of the original that is shown.
    crop: Option<String>,
    /// Width by height, the shape every file has.
    shape: (u64, u64),
    widths: Vec<u64>,
    quality: u64,
    /// The quality of the alpha channel, where the picture has one.
    alpha: Option<u64>,
    score: f64,
    fallback: (u64, u64),
}

impl Picture {
    fn height(&self, width: u64) -> u64 {
        (width * self.shape.1 + self.shape.0 / 2) / self.shape.0
    }
}

fn pair(value: &Value) -> Option<(u64, u64)> {
    Some((value.get(0)?.as_u64()?, value.get(1)?.as_u64()?))
}

fn read(value: &Value) -> Option<Picture> {
    let text = |name: &str| value.get(name)?.as_str().map(str::to_owned);
    Some(Picture {
        name: text("name")?,
        commit: text("commit"),
        path: text("path")?,
        sha256: text("sha256")?,
        crop: text("crop"),
        shape: pair(value.get("shape")?)?,
        widths: value
            .get("widths")?
            .as_array()?
            .iter()
            .map(Value::as_u64)
            .collect::<Option<_>>()?,
        quality: value.get("quality")?.as_u64()?,
        alpha: value.get("alpha").and_then(Value::as_u64),
        score: value.get("score")?.as_f64()?,
        fallback: pair(value.get("webp")?)?,
    })
}

/// Makes the pictures named, or all of the list.
///
/// # Errors
/// A missing tool or original, an original that is not the one the list
/// names, or a file under its picture's score.
pub(crate) fn run(root: &Path, names: &[String]) -> Result<()> {
    let list = fs::read_to_string(root.join(LIST)).or_fail("the list of pictures is missing")?;
    let list: Value = serde_json::from_str(&list).or_fail("the list of pictures is not JSON")?;
    let pictures = list["pictures"]
        .as_array()
        .or_fail("the list of pictures has none")?
        .iter()
        .map(|value| read(value).or_fail("a picture of the list lacks a field"))
        .collect::<Result<Vec<_>>>()?;
    if let Some(name) = names
        .iter()
        .find(|name| !pictures.iter().any(|picture| picture.name == **name))
    {
        return Err(Fail::new(format!("the list has no picture {name}")));
    }
    let baylee = std::env::var_os("BAYLEE_SRC").map(PathBuf::from);
    let work = root.join("target/pictures");
    fs::create_dir_all(&work).or_fail("target/pictures could not be made")?;
    for picture in pictures
        .iter()
        .filter(|picture| names.is_empty() || names.contains(&picture.name))
    {
        make(
            picture,
            &original(root, picture, baylee.as_deref())?,
            &work,
            &root.join(TO),
        )?;
    }
    Ok(())
}

/// A picture's original, which must be the one the list names.
fn original(root: &Path, picture: &Picture, baylee: Option<&Path>) -> Result<Vec<u8>> {
    let original = match &picture.commit {
        Some(commit) => {
            let baylee =
                baylee.or_fail("set BAYLEE_SRC to a Baylee checkout: the paintings are there")?;
            process::capture(
                Command::new("git")
                    .arg("-C")
                    .arg(baylee)
                    .arg("show")
                    .arg(format!("{commit}:{}", picture.path)),
                "git could not be run",
            )?
            .stdout
        }
        None => fs::read(root.join(&picture.path)).or_fail("an original is missing")?,
    };
    if random::to_hex(&Sha256::digest(&original)) != picture.sha256 {
        return Err(Fail::new(format!(
            "{}: the original is missing or not the one the list names",
            picture.name
        )));
    }
    Ok(original)
}

fn make(picture: &Picture, original: &[u8], work: &Path, to: &Path) -> Result<()> {
    let source = work.join(format!("{}.png", picture.name));
    fs::write(&source, original).or_fail("an original could not be written")?;
    for &width in &picture.widths {
        let scaled = work.join(format!("{}-{width}.png", picture.name));
        scale(picture, &source, width, &scaled)?;
        let file = to.join(format!("{}-{width}.avif", picture.name));
        let mut encode = Command::new("avifenc");
        encode
            .args([
                "--speed", "2", "--jobs", "4", "--depth", "10", "--yuv", "444",
            ])
            .args(["--cicp", "1/13/6", "--range", "full"])
            .args(["--ignore-exif", "--ignore-xmp", "--ignore-icc"])
            .args(["--qcolor", &picture.quality.to_string()]);
        if let Some(alpha) = picture.alpha {
            encode.args(["--qalpha", &alpha.to_string()]);
        }
        let encoded = process::capture(encode.arg(&scaled).arg(&file), "avifenc could not be run")?;
        if !encoded.status.success() {
            return Err(Fail::new(format!(
                "{}-{width}: avifenc failed",
                picture.name
            )));
        }
        let score = score(work, &scaled, &file);
        let bytes = fs::metadata(&file).map_or(0, |meta| meta.len());
        println!(
            "{}-{width}.avif {bytes} bytes, score {}",
            picture.name,
            score.map_or_else(|| "not measured".to_owned(), |score| format!("{score:.1}"))
        );
        if score.is_some_and(|score| score < picture.score) {
            return Err(Fail::new(format!(
                "{}-{width} scores under {}: raise its quality",
                picture.name, picture.score
            )));
        }
    }
    let (width, quality) = picture.fallback;
    let file = to.join(format!("{}-{width}.webp", picture.name));
    process::succeed(
        Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(&source)
            .args(["-vf", &filter(picture, width)])
            .args([
                "-frames:v",
                "1",
                "-c:v",
                "libwebp",
                "-compression_level",
                "6",
            ])
            .args(["-quality", &quality.to_string(), "-map_metadata", "-1"])
            .arg(&file),
        "ffmpeg could not write a WebP",
    )
}

fn filter(picture: &Picture, width: u64) -> String {
    let crop = picture
        .crop
        .as_ref()
        .map_or_else(String::new, |crop| format!("crop={crop},"));
    format!(
        "{crop}scale={width}:{}:flags=lanczos+accurate_rnd+full_chroma_int",
        picture.height(width)
    )
}

/// The original cropped and scaled to `width`, at 16 bits a channel: the
/// ten bits of the AVIF are then the picture's own and not a guess from
/// eight.
fn scale(picture: &Picture, source: &Path, width: u64, to: &Path) -> Result<()> {
    let format = if picture.alpha.is_some() {
        "rgba64be"
    } else {
        "rgb48be"
    };
    process::succeed(
        Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(source)
            .args(["-vf", &filter(picture, width)])
            .args(["-frames:v", "1", "-pix_fmt", format])
            .arg(to),
        "ffmpeg could not scale a picture",
    )
}

/// How close `file` is to the picture it was made from (SSIMULACRA2: 100 is
/// the same, 90 not told apart side by side, 70 high quality); `None` where
/// the tools for it are not installed.
fn score(work: &Path, scaled: &Path, file: &Path) -> Option<f64> {
    let decoded = work.join("decoded.png");
    let done = Command::new("avifdec")
        .args(["--depth", "16"])
        .arg(file)
        .arg(&decoded)
        .output()
        .ok()?;
    if !done.status.success() {
        return None;
    }
    let said = Command::new("ssimulacra2")
        .arg(scaled)
        .arg(&decoded)
        .output()
        .ok()?;
    String::from_utf8_lossy(&said.stdout)
        .split_whitespace()
        .find_map(|word| word.parse().ok())
}
