//! Bounded legacy save loading. Durable writes and migrations are Chronicle work.
use anyhow::{bail, Context, Result};
use serde::de::DeserializeOwned;
use std::{
    fs::File,
    io::{ErrorKind, Read},
    path::Path,
};

const MAX_SAVE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_MARKER_BYTES: u64 = 1024;

fn open_optional(path: &Path) -> Result<Option<File>> {
    match File::open(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("open {}", path.display())),
    }
}

fn read_bounded(file: File, limit: u64) -> Result<Vec<u8>> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > limit {
        bail!("save input is not a bounded regular file");
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        bail!("save input exceeded its size limit");
    }
    Ok(bytes)
}

pub fn load_legacy<T: DeserializeOwned>(
    save: &Path,
    marker: &Path,
    version: &str,
) -> Result<Option<T>> {
    let save_file = open_optional(save)?;
    let marker_file = open_optional(marker)?;
    let pair = match (save_file, marker_file) {
        (None, None) => return Ok(None),
        (Some(save_file), Some(marker_file)) => (save_file, marker_file),
        _ => bail!("legacy save and schema marker are not both present"),
    };
    let schema = read_bounded(pair.1, MAX_MARKER_BYTES).context("read save schema")?;
    if std::str::from_utf8(&schema)?.trim() != version {
        bail!("unsupported save schema");
    }
    let data = read_bounded(pair.0, MAX_SAVE_BYTES).context("read ecosystem save")?;
    serde_json::from_slice(&data)
        .map(Some)
        .context("decode ecosystem save")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            loop {
                let n = NEXT.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir()
                    .join(format!("symbiote-save-fixture-{}-{n}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("could not create isolated fixture: {e}"),
                }
            }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["save.json", "schema.txt"] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn absent_save_is_distinct_from_corruption_or_partial_save() {
        let fixture = Fixture::new();
        let save = fixture.0.join("save.json");
        let marker = fixture.0.join("schema.txt");
        let load = || load_legacy::<u32>(&save, &marker, "v1");

        assert_eq!(load().unwrap(), None);
        fs::write(&save, b"bad json").unwrap();
        assert!(load().is_err());
        fs::write(&marker, b"v1").unwrap();
        assert!(load().is_err());
        assert_eq!(fs::read(&save).unwrap(), b"bad json");
        fs::write(&save, b"42").unwrap();
        assert_eq!(load().unwrap(), Some(42));
        fs::write(&marker, b"v0").unwrap();
        assert!(load().is_err());
    }

    #[test]
    fn size_limit_rejects_data_before_json_decoding() {
        let fixture = Fixture::new();
        let save = fixture.0.join("save.json");
        let marker = fixture.0.join("schema.txt");
        fs::write(&marker, b"v1").unwrap();
        File::create(&save)
            .unwrap()
            .set_len(MAX_SAVE_BYTES + 1)
            .unwrap();
        let error = load_legacy::<u32>(&save, &marker, "v1").unwrap_err();
        assert!(format!("{error:#}").contains("bounded regular file"));
        assert_eq!(fs::metadata(&save).unwrap().len(), MAX_SAVE_BYTES + 1);
    }
}
