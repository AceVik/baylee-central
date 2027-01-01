//! Where a package comes from: a release on GitHub, or a folder an operator
//! brought. Both go through the same checks.

use crate::fail::{During as _, Fail, Result};
use crate::http::Web;
use crate::settings::{Settings, roots_alone};
use crate::state::{replace, synced};
use central_api::Deployment;
use central_package::manifest::{MOST_MANIFEST, MOST_SIGNATURE};
use central_package::{Keys, Names, Signed};
use serde::Deserialize;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// Where to take a package from.
#[derive(Clone, Debug)]
pub enum Source {
    /// The release with this tag.
    Tag(String),
    /// A folder with the package's three files.
    Folder(PathBuf),
}

/// What is read of a release.
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// The tag of the newest published release that has a package. A pre-release and
/// a release still without one (its files are going up, or it is older than the
/// packages) are passed over. Which is newest decides only what is looked at: whether it
/// follows what is installed is the signed manifest's to say.
///
/// # Errors
/// When GitHub does not answer, or not with its list.
pub fn newest(settings: &Settings) -> Result<Option<String>> {
    const LIST: u64 = 4 << 20;
    let list = Web::new(&settings.releases).fetch(&settings.releases, LIST)?;
    newest_of(&list)
}

fn newest_of(list: &[u8]) -> Result<Option<String>> {
    let releases: Vec<Release> = serde_json::from_slice(list).during("the list of releases")?;
    Ok(releases
        .into_iter()
        .filter(|release| !release.draft && !release.prerelease && release.published_at.is_some())
        .filter(|release| {
            Names::of(&release.tag_name).is_ok_and(|names| {
                [&names.manifest, &names.signature, &names.payload]
                    .iter()
                    .all(|name| release.assets.iter().any(|asset| asset.name == **name))
            })
        })
        .max_by(|a, b| a.published_at.cmp(&b.published_at))
        .map(|release| release.tag_name))
}

/// Reads a package's manifest and checks its signature with the server's keys.
///
/// # Errors
/// When it cannot be had, or a check refuses it.
pub fn open(settings: &Settings, source: &Source) -> Result<Signed> {
    let keys = trusted(settings)?;
    let (manifest, signature) = match source {
        Source::Tag(tag) => {
            let names = Names::of(tag).during("the release")?;
            let web = Web::new(&settings.downloads);
            let url = |name: &str| format!("{}/{tag}/{name}", settings.downloads);
            (
                web.fetch(&url(&names.manifest), MOST_MANIFEST)?,
                web.fetch(&url(&names.signature), MOST_SIGNATURE)?,
            )
        }
        Source::Folder(folder) => {
            let manifest = only(folder, ".manifest.json")?;
            let signature = only(folder, ".manifest.json.sig")?;
            (
                bounded(&manifest, MOST_MANIFEST)?,
                bounded(&signature, MOST_SIGNATURE)?,
            )
        }
    };
    let signed = Signed::open(manifest, signature, &keys).during("the package is refused")?;
    permitted(
        settings.deployment,
        signed.manifest.quick(),
        matches!(source, Source::Folder(_)),
    )?;
    if let Source::Tag(tag) = source {
        signed
            .manifest
            .is_of(tag)
            .during("the package is refused")?;
    }
    Ok(signed)
}

fn trusted(settings: &Settings) -> Result<Keys> {
    roots_alone(&settings.keys)?;
    let text = fs::read_to_string(&settings.keys).during("the trusted keys")?;
    Keys::parse(&text).during("the trusted keys")
}

fn permitted(deployment: Deployment, quick: bool, folder: bool) -> Result<()> {
    if quick && deployment != Deployment::Staging {
        return Err(Fail::new(
            "a live server refuses a quick build: it is for staging only",
        ));
    }
    if quick && !folder {
        return Err(Fail::new("a quick build cannot be a release"));
    }
    Ok(())
}

/// Recheck a retained package against the machine's current pins and settings
/// before continuing an interrupted installation.
pub fn retained(
    settings: &Settings,
    folder: &Path,
    tag: &str,
    commit: &str,
) -> Result<central_package::Manifest> {
    roots_alone(folder)?;
    let signed = Signed::open(
        bounded(&folder.join(MANIFEST), MOST_MANIFEST)?,
        bounded(&folder.join(SIGNATURE), MOST_SIGNATURE)?,
        &trusted(settings)?,
    )
    .during("the retained package is refused")?;
    signed
        .manifest
        .is_of(tag)
        .during("the interrupted installation")?;
    signed
        .manifest
        .is_at(commit)
        .during("the interrupted installation")?;
    permitted(settings.deployment, signed.manifest.quick(), true)?;
    Ok(signed.manifest)
}

/// Unpacks a package whose manifest passed below [`Settings::packages`] and
/// says where. It is there only when it is whole: it is unpacked beside and
/// then renamed. A release and a quick build can share a commit, so the
/// commit alone never stands in for checking the payload.
///
/// # Errors
/// When the payload cannot be had, or is not what the manifest names.
pub fn unpack(settings: &Settings, source: &Source, signed: &Signed) -> Result<PathBuf> {
    let packages = settings.packages();
    let there = packages.join(&signed.manifest.commit);
    directory(&packages, 0o755)?;
    directory(&settings.own, 0o700)?;
    let unfinished = packages.join("unfinished");
    let download = settings.own.join("download");
    for (left, what) in [
        (&unfinished, "an old package"),
        (&download, "an old download"),
    ] {
        match fs::metadata(left) {
            Ok(about) if about.is_dir() => fs::remove_dir_all(left).during(what)?,
            Ok(_) => fs::remove_file(left).during(what)?,
            Err(_) => {}
        }
    }
    let named = &signed.manifest.payload;
    let payload = match source {
        Source::Tag(tag) => {
            let url = format!("{}/{tag}/{}", settings.downloads, named.name);
            Web::new(&settings.downloads).store(&url, named.size, &download)?;
            download.clone()
        }
        Source::Folder(folder) => folder.join(&named.name),
    };
    let unpacked = central_package::payload::unpack(&payload, &signed.manifest, &unfinished)
        .during("the package is refused");
    let _ = fs::remove_file(&download);
    unpacked?;
    // The manifest goes in last: a package without it is not whole. Everything
    // is on the disk before the package gets its name, and then the name is.
    replace(&unfinished.join(SIGNATURE), &signed.signature, 0o644)?;
    replace(&unfinished.join(MANIFEST), &signed.bytes, 0o644)?;
    if there.exists() {
        fs::remove_dir_all(&there).during("an unfinished package")?;
    }
    fs::rename(&unfinished, &there)
        .and_then(|()| synced(&there))
        .during("putting the package in place")?;
    Ok(there)
}

/// What a kept package's manifest and signature are called. No file of a
/// package can have these names: it would have to be in the manifest, and
/// [`central_package::manifest::plain_path`] allows no `+`.
pub const MANIFEST: &str = "manifest+.json";
const SIGNATURE: &str = "manifest+.json.sig";

/// Makes a directory with these permissions unless it is there.
///
/// # Errors
/// When it cannot be made.
pub fn directory(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;
    let name = path.display().to_string();
    if path.is_dir() {
        return Ok(());
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(mode)
        .create(path)
        .during(&name)
}

/// The one file in `folder` whose name ends like this.
fn only(folder: &Path, end: &str) -> Result<PathBuf> {
    let mut found = fs::read_dir(folder)
        .during("the folder")?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.to_string_lossy().ends_with(end));
    match (found.next(), found.next()) {
        (Some(path), None) => Ok(path),
        _ => Err(Fail::new(format!("the folder has not one file *{end}"))),
    }
}

/// A file's bytes, at most `most`.
fn bounded(path: &Path, most: u64) -> Result<Vec<u8>> {
    let name = path.display().to_string();
    let mut bytes = Vec::new();
    fs::File::open(path)
        .during(&name)?
        .take(most + 1)
        .read_to_end(&mut bytes)
        .during(&name)?;
    if bytes.len() as u64 > most {
        return Err(Fail::new(format!("{name} is too large")));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_staging_folder_can_offer_a_quick_build() {
        for deployment in [Deployment::Live, Deployment::Staging] {
            for folder in [true, false] {
                assert!(permitted(deployment, false, folder).is_ok());
                let quick = permitted(deployment, true, folder);
                assert_eq!(quick.is_ok(), deployment == Deployment::Staging && folder);
                if deployment == Deployment::Live {
                    assert!(
                        quick
                            .unwrap_err()
                            .to_string()
                            .contains("live server refuses a quick build")
                    );
                }
            }
        }
    }

    fn release(tag: &str, at: &str, files: bool, draft: bool) -> serde_json::Value {
        let names = Names::of("v1.0.0").unwrap();
        let version = tag.trim_start_matches('v');
        let assets: Vec<_> = [names.manifest, names.signature, names.payload]
            .iter()
            .filter(|_| files)
            .map(|name| serde_json::json!({"name": name.replace("1.0.0", version)}))
            .collect();
        serde_json::json!({
            "tag_name": tag, "draft": draft, "published_at": at, "assets": assets, "id": 1
        })
    }

    #[test]
    fn the_newest_release_with_a_package_is_looked_at() {
        let list = |releases: &[serde_json::Value]| {
            newest_of(&serde_json::to_vec(releases).unwrap()).unwrap()
        };
        assert_eq!(list(&[]), None);
        let mut trial = release("v0.6.0", "2027-01-07T00:00:00Z", true, false);
        trial["prerelease"] = true.into();
        assert_eq!(
            list(&[
                release("v0.5.5", "2027-01-02T00:00:00Z", true, false),
                // later, and in the list's order last
                release("v0.5.6", "2027-01-03T00:00:00Z", true, false),
                release("v0.5.7", "2027-01-04T00:00:00Z", false, false),
                release("v0.5.8", "2027-01-05T00:00:00Z", true, true),
                release("central-profiles", "2027-01-06T00:00:00Z", true, false),
                trial,
            ]),
            Some("v0.5.6".into())
        );
        assert!(newest_of(b"{\"message\":\"rate limit\"}").is_err());
    }
}
