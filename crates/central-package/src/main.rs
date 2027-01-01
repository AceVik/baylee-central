//! The release pipeline's side of a package's signature. The job that has the
//! secret checks out nothing and compiles nothing: it gets this program and the
//! package from the job before it.
//!
//! - `central-package sign <folder> <tag> <commit>` signs the one manifest in
//!   `folder` with the secret on standard input, once it is this tag's at this
//!   commit, the payload is the one it names and the secret's public half is
//!   among the recorded keys.
//! - `central-package check <folder>` checks signature, payload and every file
//!   as a server does, with the recorded keys.
//! - `central-package new-key <file>` makes a key: the secret goes into a new
//!   file nobody else may read, the public half to standard output.
#![forbid(unsafe_code)]

use central_package::manifest::{MOST_MANIFEST, MOST_SIGNATURE};
use central_package::{Keys, Manifest, Names, Refused, Signed, keys, payload};
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::ExitCode;
use zeroize::Zeroizing;

const USAGE: &str =
    "usage: central-package sign <folder> <tag> <commit> | check <folder> | new-key <file>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["sign", folder, tag, commit] => sign(Path::new(folder), tag, commit),
        ["check", folder] => check(Path::new(folder)),
        ["new-key", file] => new_key(Path::new(file)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("central-package: {why}");
            ExitCode::FAILURE
        }
    }
}

fn io(what: &str) -> impl Fn(std::io::Error) -> Refused + '_ {
    move |error| Refused::Io(format!("{what}: {error}"))
}

/// The bytes of the one manifest in `folder`, and the names it goes by.
fn manifest(folder: &Path) -> Result<(Vec<u8>, Names), Refused> {
    let mut found = None;
    for entry in fs::read_dir(folder).map_err(io("the folder"))? {
        let name = entry.map_err(io("the folder"))?.file_name();
        let name = name.to_string_lossy().into_owned();
        if name.ends_with(".manifest.json") && found.replace(name).is_some() {
            return Err(Refused::Io("the folder has two manifests".into()));
        }
    }
    let name = found.ok_or_else(|| Refused::Io("the folder has no manifest".into()))?;
    let bytes = read(&folder.join(&name), MOST_MANIFEST)?;
    let read: Manifest = serde_json::from_slice(&bytes)
        .map_err(|error| Refused::MalformedManifest(error.to_string()))?;
    let names = Names::of(&read.tag)?;
    if names.manifest == name {
        Ok((bytes, names))
    } else {
        Err(Refused::Io(
            "the manifest is not named after its tag".into(),
        ))
    }
}

fn read(path: &Path, most: u64) -> Result<Vec<u8>, Refused> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(most).read_to_end(&mut bytes))
        .map_err(io(&path.display().to_string()))?;
    Ok(bytes)
}

fn sign(folder: &Path, tag: &str, commit: &str) -> Result<String, Refused> {
    let mut secret = Zeroizing::new(String::new());
    std::io::stdin()
        .take(256)
        .read_to_string(&mut secret)
        .map_err(|_| Refused::Io("no secret on standard input".into()))?;
    let key = keys::signing_key(&secret)
        .ok_or_else(|| Refused::Io("standard input holds no signing key".into()))?;
    let (bytes, names) = manifest(folder)?;
    let signature = keys::sign_release(&key, &bytes, tag, commit)?.into_bytes();
    // As the server will see it, before anything is written: also that this
    // secret is the one whose public half the repository records.
    let whole = Signed::open(bytes, signature, &Keys::parse(keys::RECORDED)?)?;
    whole.manifest.is_of(tag)?;
    whole.manifest.is_at(commit)?;
    let meant = &whole.manifest.payload;
    let (sha256, size) = fs::File::open(folder.join(&names.payload))
        .and_then(payload::digest)
        .map_err(io("the payload"))?;
    if (sha256, size) != (meant.sha256.clone(), meant.size) {
        return Err(Refused::PayloadDigest);
    }
    fs::write(folder.join(&names.signature), &whole.signature).map_err(io("the signature"))?;
    Ok(format!("signed {}", whole.manifest.tag))
}

fn check(folder: &Path) -> Result<String, Refused> {
    let (bytes, names) = manifest(folder)?;
    let signature = read(&folder.join(&names.signature), MOST_SIGNATURE)?;
    let signed = Signed::open(bytes, signature, &Keys::parse(keys::RECORDED)?)?;
    let out = folder.join("checked");
    payload::unpack(&folder.join(&names.payload), &signed.manifest, &out)?;
    fs::remove_dir_all(&out).map_err(io("clearing up"))?;
    let manifest = signed.manifest;
    Ok(format!(
        "{} of {} is whole: {} files, {} commits, {} migrations",
        manifest.tag,
        manifest.commit,
        manifest.files.len(),
        manifest.contains.len(),
        manifest.migrations.len()
    ))
}

fn new_key(file: &Path) -> Result<String, Refused> {
    let secret = keys::new_secret()?;
    let public = keys::signing_key(&secret)
        .map(|key| keys::public_text(&key))
        .ok_or_else(|| Refused::Io("the new key does not read".into()))?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(file)
        .and_then(|mut file| {
            file.write_all(secret.as_bytes())?;
            file.sync_all()
        })
        .map_err(io("the secret's file"))?;
    Ok(public)
}
