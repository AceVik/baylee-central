//! The pipeline's side: a folder becomes a payload and a manifest.

use crate::manifest::{CPU, KIND, MOST_MANIFEST, PROGRAMS, REPOSITORY, SCHEMA, TARGET, plain_path};
use crate::payload::{digest, pour};
use crate::{Manifest, Names, Refused, hex};
use flate2::{Compression, GzBuilder};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Write as _;
use std::path::Path;

/// What the pipeline knows about a release and its folder cannot say.
#[derive(Clone, Debug, Default)]
pub struct About {
    /// The release's tag.
    pub tag: String,
    /// The workflow run.
    pub run: String,
    /// The compiler.
    pub rustc: String,
    /// The C library of the machine that built it.
    pub glibc: String,
    /// The service's migrations.
    pub migrations: Vec<String>,
    /// The release it was tried to go back to.
    pub back_to: Option<String>,
    /// The commit of Baylee the website's pictures are from.
    pub pictures: Option<String>,
    /// Every commit it holds, its own first.
    pub contains: Vec<String>,
}

/// Packs the files under `folder` into `out`, which gets the payload and the
/// manifest under the release's names. What [`Manifest::check`] would refuse on
/// the server is refused here.
///
/// # Errors
/// The first [`Refused`]: a link or a special file, a path no package may hold,
/// a file every package needs and this one lacks, or a failed read or write.
pub fn pack(folder: &Path, about: About, out: &Path) -> Result<(Names, Manifest), Refused> {
    let names = Names::package(&about.tag)?;
    let mut paths = Vec::new();
    walk(folder, "", &mut paths)?;
    paths.sort_unstable();

    let target = out.join(&names.payload);
    let packed = fs::File::create_new(&target).map_err(Refused::io("writing the payload"))?;
    // No name and no time in gzip's header: the same files give the same bytes.
    let level = if about.tag.contains("+quick.") {
        Compression::fast()
    } else {
        Compression::best()
    };
    let mut stream = GzBuilder::new().write(packed, level);
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let from = fs::File::open(folder.join(&path)).map_err(Refused::io("reading a file"))?;
        let mut sha = Sha256::new();
        let size = pour(from, |bytes| {
            sha.update(bytes);
            stream.write_all(bytes)
        })
        .map_err(Refused::io("packing a file"))?;
        files.push(crate::manifest::File {
            sha256: hex(&sha.finalize()),
            size,
            run: PROGRAMS.contains(&path.as_str()),
            path,
        });
    }
    stream
        .finish()
        .and_then(|file| file.sync_all())
        .map_err(Refused::io("writing the payload"))?;

    let (sha256, size) = fs::File::open(&target)
        .and_then(digest)
        .map_err(Refused::io("reading the payload"))?;
    let manifest = Manifest {
        kind: KIND.into(),
        schema: SCHEMA,
        repository: REPOSITORY.into(),
        tag: about.tag,
        commit: about.contains.first().cloned().unwrap_or_default(),
        run: about.run,
        rustc: about.rustc,
        target: TARGET.into(),
        cpu: CPU.into(),
        glibc: about.glibc,
        payload: crate::manifest::Blob {
            name: names.payload.clone(),
            sha256,
            size,
        },
        files,
        migrations: about.migrations,
        back_to: about.back_to,
        pictures: about.pictures,
        contains: about.contains,
    };
    manifest.check()?;
    let mut text = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| Refused::MalformedManifest(error.to_string()))?;
    text.push(b'\n');
    if text.len() as u64 > MOST_MANIFEST {
        return Err(Refused::MalformedManifest("too large".into()));
    }
    fs::write(out.join(&names.manifest), text).map_err(Refused::io("writing the manifest"))?;
    Ok((names, manifest))
}

/// Every plain file below `folder`, by its path from there.
fn walk(folder: &Path, below: &str, found: &mut Vec<String>) -> Result<(), Refused> {
    for entry in fs::read_dir(folder.join(below)).map_err(Refused::io("reading the folder"))? {
        let entry = entry.map_err(Refused::io("reading the folder"))?;
        let name = entry.file_name();
        let path = match (below, name.to_str()) {
            (_, None) => return Err(Refused::Path(name.to_string_lossy().into_owned())),
            ("", Some(name)) => name.to_owned(),
            (_, Some(name)) => format!("{below}/{name}"),
        };
        let kind = entry
            .file_type()
            .map_err(Refused::io("reading the folder"))?;
        if !plain_path(&path) || !(kind.is_dir() || kind.is_file()) {
            return Err(Refused::Path(path));
        }
        if kind.is_dir() {
            walk(folder, &path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}
