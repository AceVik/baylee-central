//! Only server-generated names below a private directory. No recursive deletion.
use super::{Error, IdentityService, Media, unavailable};
use central_api::picture::hex;
use central_postgres::{AccountStore, media::Space};
use std::time::{Duration, Instant};
use std::{
    fs::{self, File, ReadDir},
    io,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn private(path: &Path) -> bool {
    let Ok(data) = fs::symlink_metadata(path) else {
        return false;
    };
    if !data.is_dir() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if data.mode() & 0o7777 != 0o700 {
            return false;
        }
    }
    true
}

#[derive(Default)]
pub(super) struct Samples(Option<(Instant, Result<Space, Error>)>);

impl Samples {
    fn recent(&self, now: Instant) -> Option<Result<Space, Error>> {
        self.0
            .filter(|(at, _)| now.duration_since(*at) < Duration::from_secs(1))
            .map(|(_, sample)| sample)
    }
}

impl Media {
    pub(super) async fn available(&self, store: &AccountStore) -> Result<Space, Error> {
        let mut samples = self.samples.clone().lock_owned().await;
        if let Some(sample) = samples.recent(Instant::now()) {
            return sample;
        }
        // Release the query's connection before starting the disk check.
        let (stored, published) = store.media_space().await?;
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || {
            let at = Instant::now();
            let result = available(&root).map(|free| Space {
                free,
                stored,
                published,
            });
            samples.0 = Some((at, result));
            result
        })
        .await
        .map_err(unavailable)?
    }
}

fn available(root: &Path) -> Result<u64, Error> {
    // PLATFORM(Linux): same byte count as the deployment check.
    let output = Command::new("/usr/bin/df")
        .env_clear()
        .args(["--output=avail", "-B1", "--"])
        .arg(root)
        .output()
        .map_err(unavailable)?;
    if !output.status.success() {
        return Err(Error::Unavailable);
    }
    std::str::from_utf8(&output.stdout)
        .ok()
        .and_then(|s| s.lines().last())
        .and_then(|s| s.trim().parse().ok())
        .ok_or(Error::Unavailable)
}

pub(super) fn path(root: &Path, id: [u8; 16]) -> PathBuf {
    let name = hex(&id);
    // Use random bits of UUIDv7, away from the timestamp.
    root.join(&name[29..30]).join(&name[30..]).join(name)
}

pub(super) fn create(root: &Path, id: [u8; 16]) -> io::Result<File> {
    let target = path(root, id);
    let mut folder = root.to_owned();
    for segment in target
        .strip_prefix(root)
        .map_err(io::Error::other)?
        .iter()
        .take(2)
    {
        folder.push(segment);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&folder) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
        if !private(&folder) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    if target.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let temporary = target.with_extension("part");
    let mut options = File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.write(true).create_new(true).open(&temporary)?;
    file.try_lock().map_err(io::Error::from)?;
    Ok(file)
}

fn remove(path: &Path) -> bool {
    match fs::remove_file(path) {
        Ok(()) => true,
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

type Entry = ([u8; 16], PathBuf);

#[derive(Default)]
pub(super) struct Scan {
    after: Option<[u8; 16]>,
    stack: Vec<ReadDir>,
}

fn entry(root: &Path, item: PathBuf) -> Option<Entry> {
    let name = item.file_stem()?.to_str()?;
    if name.len() != 32 || !name.is_ascii() {
        return None;
    }
    let mut id = [0; 16];
    for (n, value) in id.iter_mut().enumerate() {
        *value = u8::from_str_radix(&name[n * 2..n * 2 + 2], 16).ok()?;
    }
    let expected = path(root, id);
    (id[6] >> 4 == 7 && (item == expected || item == expected.with_extension("part")))
        .then_some((id, item))
}

impl Scan {
    fn next(&mut self, root: &Path) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        if self.stack.is_empty() {
            self.stack.push(fs::read_dir(root)?);
        }
        for _ in 0..256 {
            let depth = self.stack.len();
            let Some(dir) = self.stack.last_mut() else {
                break;
            };
            let Some(item) = dir.next() else {
                self.stack.pop();
                continue;
            };
            let item = item?;
            let ty = item.file_type()?;
            if depth < 3
                && ty.is_dir()
                && item
                    .file_name()
                    .to_str()
                    .is_some_and(|s| s.len() == depth && s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                self.stack.push(fs::read_dir(item.path())?);
            } else if depth == 3
                && ty.is_file()
                && let Some(file) = entry(root, item.path())
            {
                entries.push(file);
            }
        }
        Ok(entries)
    }
}

impl IdentityService {
    pub(crate) async fn unlink(&self, ids: Vec<[u8; 16]>) -> Result<(), Error> {
        if ids.is_empty() {
            return Ok(());
        }
        let root = self.media()?.root.clone();
        let gone = tokio::task::spawn_blocking(move || {
            ids.into_iter()
                .filter(|id| remove(&path(&root, *id)))
                .collect::<Vec<_>>()
        })
        .await
        .map_err(unavailable)?;
        if !gone.is_empty() {
            self.store.media_unlinked(gone).await?;
        }
        Ok(())
    }

    /// One bounded pass over expiry, queued withdrawals and both sides of storage.
    ///
    /// # Errors
    /// A failed read leaves the other side alone.
    pub async fn sweep_media(&self) -> Result<(), Error> {
        let media = self.media()?;
        let mut cursor = media.scan.lock().await;
        let after = cursor.after;
        let ids = self.store.media_sweep(after).await?;
        let root = media.root.clone();
        let (after, missing) = tokio::task::spawn_blocking(move || {
            if !private(&root) {
                return Err(Error::Unavailable);
            }
            let after = ids.last().copied();
            let missing = ids
                .into_iter()
                .filter(|id| matches!(path(&root, *id).try_exists(), Ok(false)))
                .collect();
            Ok((after, missing))
        })
        .await
        .map_err(unavailable)??;
        self.unlink(self.store.media_missing(missing).await?)
            .await?;
        let mut scan = std::mem::take(&mut *cursor);
        scan.after = after;
        let root = media.root.clone();
        let (scan, entries) = tokio::task::spawn_blocking(move || {
            let entries = scan.next(&root);
            (scan, entries)
        })
        .await
        .map_err(unavailable)?;
        *cursor = scan;
        let entries = entries.map_err(unavailable)?;
        if !entries.is_empty() {
            let kept = self
                .store
                .media_kept(entries.iter().map(|(id, _)| *id).collect())
                .await?;
            tokio::task::spawn_blocking(move || {
                for (id, file) in entries {
                    if !kept.contains(&id)
                        && let Ok(handle) = File::open(&file)
                        && handle.try_lock().is_ok()
                    {
                        remove(&file);
                    }
                }
            })
            .await
            .map_err(unavailable)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_disk_sample_covers_the_second_including_a_failed_read() {
        let at = Instant::now();
        for sample in [
            Ok(Space {
                free: 4096,
                stored: 12,
                published: 12,
            }),
            Err(Error::Unavailable),
        ] {
            let cache = Samples(Some((at, sample)));
            assert_eq!(
                cache
                    .recent(at + Duration::from_millis(999))
                    .unwrap()
                    .map(|s| s.free),
                sample.map(|s| s.free)
            );
            assert!(cache.recent(at + Duration::from_secs(1)).is_none());
        }
    }
}
