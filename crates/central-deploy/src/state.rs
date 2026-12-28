//! What this program remembers between two runs: `state.json`, root's alone.

use crate::fail::{During as _, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write as _;
use std::path::Path;

/// How far an installation got. Written before the step it names begins, so
/// that a run cut off by a power cut or a reboot is ended by the next one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Central stops and is dumped. The database is as it was.
    Dumping,
    /// The new programs go in, migrate, get their rights and start.
    Changing,
    /// The old programs get theirs back.
    Back,
    /// Central is through; the website follows.
    Website,
}

/// An installation under way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Under {
    pub tag: String,
    pub commit: String,
    pub phase: Phase,
    /// Why it goes back, once it does.
    #[serde(default)]
    pub why: String,
}

/// A release that did not make it. It is not tried again until a person says
/// so or a newer one is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failed {
    pub tag: String,
    pub commit: String,
    pub why: String,
    /// Central stands still: the release before cannot run any more.
    pub down: bool,
    /// A person said to try it again.
    #[serde(default)]
    pub again: bool,
}

/// Waiting for the moment to install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// Since when, in seconds of the Unix clock.
    pub since: u64,
    pub why: String,
    /// How many mails said so.
    #[serde(default)]
    pub told: u64,
}

/// A release that was refused before anything changed: a signature that does
/// not fit, a machine it does not run on, a download that breaks off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub tag: String,
    /// How many runs in a row.
    pub times: u32,
}

/// Everything remembered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// How many migrations the database had when the installed release ran on
    /// it. More than that in it means that a release that failed migrated.
    #[serde(default)]
    pub history: Option<u64>,
    /// The commit of the programs kept to go back to.
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub under: Option<Under>,
    #[serde(default)]
    pub failed: Option<Failed>,
    #[serde(default)]
    pub waiting: Option<Waiting>,
    #[serde(default)]
    pub refused: Option<Refusal>,
    /// When GitHub was last asked, in seconds of the Unix clock.
    #[serde(default)]
    pub asked: u64,
}

impl State {
    /// What was remembered, or nothing yet.
    ///
    /// # Errors
    /// When the file is there and does not read. It is not replaced: what it
    /// said about an installation under way would be lost.
    pub fn load(own: &Path) -> Result<Self> {
        match fs::read(own.join("state.json")) {
            Ok(text) => serde_json::from_slice(&text).during("state.json"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).during("state.json"),
        }
    }

    /// Remembers it, whole or not at all.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn save(&self, own: &Path) -> Result<()> {
        let text = serde_json::to_vec_pretty(self).during("state.json")?;
        replace(&own.join("state.json"), &text, 0o600)
    }
}

/// Writes a file beside `path`, onto the disk, and renames it over: whoever
/// reads `path` sees the old text or the new one, also after a power cut.
///
/// # Errors
/// When it cannot be written.
pub fn replace(path: &Path, text: &[u8], mode: u32) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let name = path.display().to_string();
    let beside = path.with_extension("new");
    let write = || {
        // Left by a run that was cut off; its permissions would stay.
        match fs::remove_file(&beside) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&beside)?;
        file.write_all(text)?;
        file.sync_all()?;
        fs::rename(&beside, path)?;
        synced(path)
    };
    write().during(&name)
}

/// Puts a rename onto the disk.
pub fn synced(path: &Path) -> std::io::Result<()> {
    path.parent()
        .map_or(Ok(()), |parent| fs::File::open(parent)?.sync_all())
}
