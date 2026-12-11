//! Recoverable, append-only save publication. The unsuffixed legacy save is
//! retained permanently; two committed generations are retained for rotation.

use anyhow::{anyhow, bail, Context, Result};
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
const KEEP_GENERATIONS: usize = 2;
pub(crate) const MAX_SAVE_BYTES: u64 = 32 * 1024 * 1024;

pub(crate) struct Loaded<T> {
    pub value: T,
    pub source: PathBuf,
    pub warnings: Vec<String>,
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn prefix(path: &Path) -> Result<String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow!("save path requires a UTF-8 filename"))?;
    Ok(format!("{name}.gen-"))
}

fn generations(path: &Path) -> Result<Vec<(u128, PathBuf)>> {
    let prefix = prefix(path)?;
    let entries = match fs::read_dir(parent(path)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(suffix) = name.strip_prefix(&prefix) else {
            continue;
        };
        // Stage files are intentionally invisible until publication succeeds.
        let Some(stem) = suffix.strip_suffix(".save") else {
            continue;
        };
        let Some((generation, identity)) = stem.split_once('-') else {
            continue;
        };
        if generation.len() != 39
            || identity.is_empty()
            || !identity.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        {
            continue;
        }
        if let Ok(generation) = generation.parse::<u128>() {
            found.push((generation, entry.path()));
        }
    }
    found.sort_unstable_by(|a, b| b.cmp(a));
    Ok(found)
}

fn candidates(path: &Path, generations: &[(u128, PathBuf)]) -> Result<Vec<PathBuf>> {
    let mut out: Vec<_> = generations.iter().map(|(_, p)| p.clone()).collect();
    match fs::symlink_metadata(path) {
        Ok(_) => out.push(path.to_owned()),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok(out)
}

pub(crate) fn read<T>(path: &Path, decode: &impl Fn(&[u8]) -> Result<T>) -> Result<T> {
    // Do not follow a substitute symlink or block reading a pipe/device.
    let meta = fs::symlink_metadata(path)
        .with_context(|| format!("could not inspect {}", path.display()))?;
    if !meta.file_type().is_file() {
        bail!("save is not a regular file: {}", path.display());
    }
    if meta.len() > MAX_SAVE_BYTES {
        bail!("save exceeds the 32 MiB limit: {}", path.display());
    }
    let file =
        fs::File::open(path).with_context(|| format!("could not open {}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(MAX_SAVE_BYTES + 1)
        .read_to_end(&mut bytes)
        .with_context(|| format!("could not read {}", path.display()))?;
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        bail!("save exceeds the 32 MiB limit: {}", path.display());
    }
    decode(&bytes).with_context(|| format!("invalid save {}", path.display()))
}

pub(crate) fn load<T>(
    path: &Path,
    decode: impl Fn(&[u8]) -> Result<T>,
) -> Result<Option<Loaded<T>>> {
    let files = generations(path)?;
    let mut warnings = Vec::new();
    for source in candidates(path, &files)? {
        match read(&source, &decode) {
            Ok(value) => {
                return Ok(Some(Loaded {
                    value,
                    source,
                    warnings,
                }));
            }
            Err(error) => warnings.push(format!("{error:#}")),
        }
    }
    if warnings.is_empty() {
        Ok(None)
    } else {
        bail!("no valid save generation: {}", warnings.join("; "))
    }
}

/// Publish only complete, flushed and validated bytes. A hard link creates
/// the final directory entry atomically without replacing any existing save.
/// Unsupported filesystems fail closed. On Unix also flush the directory.
/// Rotation is best effort after commit; a crash may leave extra old files.
pub(crate) fn save(
    path: &Path,
    bytes: &[u8],
    validate: impl Fn(&[u8]) -> Result<()>,
) -> Result<PathBuf> {
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        bail!("refusing to publish a save exceeding the 32 MiB limit");
    }
    validate(bytes).context("refusing to publish an invalid save")?;
    fs::create_dir_all(parent(path))?;
    let prior = generations(path)?;
    if let Some(current) = candidates(path, &prior)?.first() {
        read(current, &validate).context("refusing to rotate an unreadable current save")?;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let generation = match prior.first() {
        Some((latest, _)) => now.max(
            latest
                .checked_add(1)
                .ok_or_else(|| anyhow!("save generation number exhausted"))?,
        ),
        None => now,
    };
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!(
        "{}{generation:039}-{}-{id}",
        prefix(path)?,
        std::process::id()
    );
    let stage = parent(path).join(format!("{name}.stage"));
    let final_path = parent(path).join(format!("{name}.save"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&stage)?;
    let publication = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        read(&stage, &validate)?;
        fs::hard_link(&stage, &final_path).context("save publication failed")?;
        sync_directory(parent(path))?;
        Ok(())
    })();
    let _ = fs::remove_file(&stage);
    publication?;
    for (_, old) in prior.iter().skip(KEEP_GENERATIONS - 1) {
        let _ = fs::remove_file(old);
    }
    Ok(final_path)
}

#[cfg(unix)]
pub(crate) fn sync_directory(dir: &Path) -> Result<()> {
    fs::File::open(dir)?
        .sync_all()
        .context("save directory flush failed")
}

#[cfg(not(unix))]
pub(crate) fn sync_directory(_dir: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = std::env::temp_dir()
                .join(format!("symbiote-store-{}-{time}-{id}", std::process::id()));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn decode(bytes: &[u8]) -> Result<u32> {
        Ok(std::str::from_utf8(bytes)?.parse()?)
    }
    fn validate(bytes: &[u8]) -> Result<()> {
        decode(bytes).map(|_| ())
    }

    #[test]
    fn ignores_partial_stage_and_keeps_previous_committed_save() {
        let tmp = Temp::new();
        let path = tmp.0.join("world.json");
        assert!(load(&path, decode).unwrap().is_none());
        let old = save(&path, b"1", validate).unwrap();
        let stage = old.with_extension("stage");
        fs::write(stage, b"partial").unwrap();
        assert_eq!(load(&path, decode).unwrap().unwrap().value, 1);
        let current = save(&path, b"2", validate).unwrap();
        fs::write(&current, b"corrupt").unwrap();
        let recovered = load(&path, decode).unwrap().unwrap();
        assert_eq!(recovered.value, 1);
        assert_eq!(recovered.source, old);
        assert_eq!(recovered.warnings.len(), 1);
        assert!(save(&path, b"3", validate).is_err());
        assert_eq!(fs::read(current).unwrap(), b"corrupt");
    }

    #[test]
    fn rotates_only_managed_generations_and_preserves_legacy() {
        let tmp = Temp::new();
        let path = tmp.0.join("world.json");
        fs::write(&path, b"10").unwrap();
        assert_eq!(load(&path, decode).unwrap().unwrap().value, 10);
        for value in [b"20", b"30", b"40"] {
            save(&path, value, validate).unwrap();
        }
        assert_eq!(generations(&path).unwrap().len(), 2);
        assert_eq!(fs::read(&path).unwrap(), b"10");
        assert_eq!(load(&path, decode).unwrap().unwrap().value, 40);
    }

    #[test]
    fn rejects_oversize_before_decoding_or_publishing() {
        let tmp = Temp::new();
        let path = tmp.0.join("world.json");
        let file = fs::File::create(&path).unwrap();
        file.set_len(MAX_SAVE_BYTES + 1).unwrap();
        drop(file);
        let result = load::<()>(&path, |_| panic!("oversize save reached decoder"));
        assert!(result.err().unwrap().to_string().contains("32 MiB"));

        let oversized = vec![0; MAX_SAVE_BYTES as usize + 1];
        assert!(save(&path, &oversized, |_| panic!(
            "oversize bytes reached validator"
        ))
        .is_err());
        assert_eq!(fs::metadata(&path).unwrap().len(), MAX_SAVE_BYTES + 1);
        assert!(generations(&path).unwrap().is_empty());
    }

    #[test]
    fn refuses_to_replace_invalid_legacy_or_publish_invalid_bytes() {
        let tmp = Temp::new();
        let path = tmp.0.join("world.json");
        assert!(save(&path, b"oops", validate).is_err());
        assert!(load(&path, decode).unwrap().is_none());
        fs::write(&path, b"bad").unwrap();
        assert!(load(&path, decode).is_err());
        assert!(save(&path, b"1", validate).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"bad");
        assert!(generations(&path).unwrap().is_empty());
    }
}
