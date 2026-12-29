//! The payload: a package's files, one after the other in the manifest's
//! order, as one gzip member. It carries no name, link or mode, so there is
//! nothing in it to be misled by: how many bytes belong to which file, and
//! which file may run, is the signed manifest's word alone.

use crate::{Manifest, Refused, hex};
use flate2::bufread::GzDecoder;
use sha2::{Digest as _, Sha256};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek as _, Write};
use std::path::Path;

/// A file's SHA-256 in hexadecimal digits, and its size.
///
/// # Errors
/// The read's.
pub fn digest(from: impl Read) -> io::Result<(String, u64)> {
    let mut sha = Sha256::new();
    let size = pour(from, |bytes| {
        sha.update(bytes);
        Ok(())
    })?;
    Ok((hex(&sha.finalize()), size))
}

/// Reads `from` to its end and gives each piece to `into`; how much it was.
pub(crate) fn pour(
    mut from: impl Read,
    mut into: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<u64> {
    let mut buffer = vec![0; 256 << 10];
    let mut size = 0;
    loop {
        match from.read(&mut buffer) {
            Ok(0) => return Ok(size),
            Ok(read) => {
                into(&buffer[..read])?;
                size += read as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// Unpacks `payload` into `dest`, which must not exist yet.
///
/// The payload's size and hash are held to the manifest before a byte of it is
/// unpacked, on the open file that is then read, so that its name cannot be
/// pointed elsewhere in between. Then each file is written as it comes and
/// held to its own size and hash. Reading stops at what the manifest names:
/// one byte less, one more, a second gzip member or anything behind the first
/// refuses the package.
///
/// # Errors
/// The first [`Refused`]; `dest` is then removed again.
pub fn unpack(payload: &Path, manifest: &Manifest, dest: &Path) -> Result<(), Refused> {
    let done = write_out(payload, manifest, dest);
    // What was there before is not this unpack's to remove.
    if let Err(refused) = &done
        && !matches!(refused, Refused::Io(why) if why.starts_with(MAKING))
    {
        let _ = fs::remove_dir_all(dest);
    }
    done
}

/// What a failure to make `dest` begins with.
const MAKING: &str = "making the package's directory";

fn write_out(payload: &Path, manifest: &Manifest, dest: &Path) -> Result<(), Refused> {
    let mut file = fs::File::open(payload).map_err(Refused::io("opening the payload"))?;
    let size = file
        .metadata()
        .map_err(Refused::io("reading the payload"))?
        .len();
    if size != manifest.payload.size {
        return Err(Refused::PayloadSize {
            found: size,
            named: manifest.payload.size,
        });
    }
    let (sha256, _) = digest((&mut file).take(size)).map_err(Refused::io("reading the payload"))?;
    if sha256 != manifest.payload.sha256 {
        return Err(Refused::PayloadDigest);
    }
    file.rewind().map_err(Refused::io("reading the payload"))?;

    directory(dest).map_err(Refused::io(MAKING))?;
    read_files(BufReader::new(file.take(size)), manifest, dest)
}

/// The files out of the compressed stream.
fn read_files(from: impl BufRead, manifest: &Manifest, dest: &Path) -> Result<(), Refused> {
    let mut stream = GzDecoder::new(from);
    for file in &manifest.files {
        let out = dest.join(&file.path);
        // Only directories of this unpack lie on the way: `dest` was new, and
        // what was written into it since are plain files and directories.
        if let Some(parent) = out.parent()
            && parent != dest
        {
            fs::create_dir_all(parent).map_err(Refused::io("making a directory"))?;
        }
        let mut written = create(&out, file.run).map_err(Refused::io("writing a file"))?;
        let mut sha = Sha256::new();
        let mut unwritten = None;
        let size = pour((&mut stream).take(file.size), |bytes| {
            sha.update(bytes);
            written.write_all(bytes).inspect_err(|error| {
                unwritten = Some(format!("writing {}: {error}", file.path));
            })
        });
        if let Some(why) = unwritten {
            return Err(Refused::Io(why));
        }
        if size.ok() != Some(file.size) {
            return Err(Refused::Short(file.path.clone()));
        }
        if hex(&sha.finalize()) != file.sha256 {
            return Err(Refused::FileDigest(file.path.clone()));
        }
        written.sync_all().map_err(Refused::io("writing a file"))?;
    }
    // The stream has to end here: reading on also checks gzip's own trailer.
    match stream.read(&mut [0]) {
        Ok(0) => {}
        Ok(_) => return Err(Refused::Trailing),
        Err(_) => return Err(Refused::Short("its end".into())),
    }
    let mut rest = stream.into_inner();
    let left = rest
        .fill_buf()
        .map_err(Refused::io("reading the payload"))?;
    if left.is_empty() {
        Ok(())
    } else {
        Err(Refused::Trailing)
    }
}

/// A new directory everybody may enter; one that is there already is an error.
fn directory(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o755);
    builder.create(path)
}

/// A new file, a program or not, that only its owner may write.
fn create(path: &Path, run: bool) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, if run { 0o755 } else { 0o644 });
    #[cfg(not(unix))]
    let _ = run;
    options.open(path)
}
