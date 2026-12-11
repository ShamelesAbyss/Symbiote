//! Named ecosystem slots and explicit, non-overwriting portable transfers.

use crate::archive_store::{self, Loaded};
use anyhow::{anyhow, bail, Context, Result};
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const SLOT_PREFIX: &str = "world-";
static NEXT_EXPORT: AtomicU64 = AtomicU64::new(0);

fn valid_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    let alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    (1..=64).contains(&bytes.len())
        && alnum(bytes[0])
        && alnum(bytes[bytes.len() - 1])
        && bytes.iter().all(|&b| alnum(b) || b == b'-')
}

fn slot(root: &Path, label: &str) -> Result<PathBuf> {
    if !valid_label(label) {
        bail!("archive label must be 1–64 lowercase letters, digits or hyphens, with alphanumeric ends");
    }
    Ok(root.join(format!("{SLOT_PREFIX}{label}")))
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn directory(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_dir() => Ok(true),
        Ok(_) => bail!("expected an archive directory: {}", path.display()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// List reserved archive names in deterministic order. Health is determined
/// by load, not by name discovery; recovery does not write to any slot.
pub(crate) fn list(root: &Path) -> Result<Vec<String>> {
    if !directory(root)? {
        return Ok(Vec::new());
    }
    let mut labels = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        if let Some(label) = name
            .to_str()
            .and_then(|n| n.strip_prefix(SLOT_PREFIX))
            .filter(|s| valid_label(s))
        {
            labels.push(label.to_owned());
        }
    }
    labels.sort_unstable();
    Ok(labels)
}

/// Create an independent archive. The slot reservation prevents concurrent
/// imports or snapshots from replacing an existing named ecosystem.
pub(crate) fn create(
    root: &Path,
    label: &str,
    bytes: &[u8],
    validate: impl Fn(&[u8]) -> Result<()>,
) -> Result<PathBuf> {
    let dir = slot(root, label)?;
    if bytes.len() as u64 > archive_store::MAX_SAVE_BYTES {
        bail!("archive exceeds the 32 MiB limit");
    }
    validate(bytes).context("refusing to create an invalid archive")?;
    if !directory(root)? {
        fs::create_dir_all(root)?;
    }
    fs::create_dir(&dir).with_context(|| {
        format!("could not reserve archive {label}; existing slots are never replaced")
    })?;
    let result = archive_store::save(&dir.join("ecosystem.json"), bytes, validate);
    if result.is_err() {
        // Remove only our own empty reservation. Never remove a committed or
        // partial generation here; preserve it for explicit inspection.
        let _ = fs::remove_dir(&dir);
    }
    result
}

pub(crate) fn load<T>(
    root: &Path,
    label: &str,
    decode: impl Fn(&[u8]) -> Result<T>,
) -> Result<Option<Loaded<T>>> {
    let dir = slot(root, label)?;
    if !directory(root)? || !directory(&dir)? {
        return Ok(None);
    }
    archive_store::load(&dir.join("ecosystem.json"), decode)
}

pub(crate) fn import(
    root: &Path,
    label: &str,
    source: &Path,
    validate: impl Fn(&[u8]) -> Result<()>,
) -> Result<PathBuf> {
    let bytes = archive_store::read(source, &|bytes| {
        validate(bytes)?;
        Ok(bytes.to_vec())
    })?;
    create(root, label, &bytes, validate)
}

pub(crate) fn export(
    root: &Path,
    label: &str,
    destination: &Path,
    validate: impl Fn(&[u8]) -> Result<()>,
) -> Result<()> {
    let archive = load(root, label, |bytes| {
        validate(bytes)?;
        Ok(bytes.to_vec())
    })?
    .ok_or_else(|| anyhow!("archive not found: {label}"))?;
    if !archive.warnings.is_empty() {
        bail!(
            "archive requires explicit recovery before export: {}",
            archive.warnings.join("; ")
        );
    }
    publish_export(destination, &archive.value)
}

pub(crate) fn publish_export(destination: &Path, bytes: &[u8]) -> Result<()> {
    let filename = destination
        .file_name()
        .ok_or_else(|| anyhow!("destination must be a file path"))?;
    let id = NEXT_EXPORT.fetch_add(1, Ordering::Relaxed);
    let mut stage_name = filename.to_os_string();
    stage_name.push(format!(".export-{}-{id}.stage", std::process::id()));
    let dir = parent(destination);
    let stage = dir.join(stage_name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&stage)?;
    let result = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::hard_link(&stage, destination)
            .context("could not publish export; existing files are never replaced")?;
        archive_store::sync_directory(dir)?;
        Ok(())
    })();
    let _ = fs::remove_file(stage);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let id = NEXT_EXPORT.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!(
                "symbiote-archives-{}-{now}-{id}",
                std::process::id()
            ));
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
    fn named_round_trip_and_no_overwrites() {
        let temp = Temp::new();
        let root = temp.0.join("archives");
        assert!(list(&root).unwrap().is_empty());
        create(&root, "reef-2", b"42", validate).unwrap();
        assert!(create(&root, "reef-2", b"19", validate).is_err());
        let out = temp.0.join("transfer.json");
        export(&root, "reef-2", &out, validate).unwrap();
        assert!(export(&root, "reef-2", &out, validate).is_err());
        assert_eq!(fs::read(&out).unwrap(), b"42");
        import(&root, "reef-1", &out, validate).unwrap();
        assert!(import(&root, "reef-1", &out, validate).is_err());
        assert_eq!(list(&root).unwrap(), vec!["reef-1", "reef-2"]);
        assert_eq!(load(&root, "reef-1", decode).unwrap().unwrap().value, 42);
    }

    #[test]
    fn rejects_traversal_and_invalid_or_oversized_import() {
        let temp = Temp::new();
        let root = temp.0.join("archives");
        for bad in ["", "..", "a/b", "a\\b", "a.", "a:b", "A", "-reef", "reef-"] {
            assert!(create(&root, bad, b"1", validate).is_err());
        }
        let source = temp.0.join("input.json");
        fs::write(&source, b"not an ecosystem").unwrap();
        assert!(import(&root, "reef", &source, validate).is_err());
        fs::OpenOptions::new()
            .write(true)
            .open(&source)
            .unwrap()
            .set_len(archive_store::MAX_SAVE_BYTES + 1)
            .unwrap();
        assert!(import(&root, "reef", &source, |_| panic!(
            "oversized input decoded"
        ))
        .is_err());
        assert!(list(&root).unwrap().is_empty());
    }

    #[test]
    fn preserves_existing_export_and_refuses_silent_recovery_export() {
        let temp = Temp::new();
        let root = temp.0.join("archives");
        let original = create(&root, "reef", b"1", validate).unwrap();
        let world = original.parent().unwrap().join("ecosystem.json");
        let newest = archive_store::save(&world, b"2", validate).unwrap();
        fs::write(&newest, b"bad").unwrap();
        let recovered = load(&root, "reef", decode).unwrap().unwrap();
        assert_eq!(recovered.value, 1);
        assert!(!recovered.warnings.is_empty());
        let out = temp.0.join("transfer.json");
        fs::write(&out, b"99").unwrap();
        assert!(export(&root, "reef", &out, validate).is_err());
        assert_eq!(fs::read(out).unwrap(), b"99");
    }
}
