//! App-owned JSON files (docs/ARCHITECTURE.md → App storage).
//!
//! - Atomic writes: write a temp file in the same directory, then rename over the target.
//! - A missing file yields `T::default()`.
//! - A corrupt file is moved aside to `<name>.corrupt` and defaults are used, so the app still starts.
//!
//! These files hold *only* app preferences and history, never uv state (uv is the source of truth).

use std::io::Write;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct JsonStore<T> {
    path: PathBuf,
    _marker: PhantomData<fn() -> T>,
}

impl<T> JsonStore<T>
where
    T: Serialize + DeserializeOwned + Default,
{
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            _marker: PhantomData,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> T {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return T::default(),
            Err(e) => {
                tracing::warn!(path = %self.path.display(), error = %e, "could not read store; using defaults");
                return T::default();
            }
        };
        match serde_json::from_slice(&bytes) {
            Ok(value) => value,
            Err(e) => {
                let aside = self.path.with_extension("json.corrupt");
                tracing::warn!(path = %self.path.display(), error = %e, "corrupt store moved aside");
                let _ = std::fs::rename(&self.path, aside);
                T::default()
            }
        }
    }

    pub fn save(&self, value: &T) -> AppResult<()> {
        let dir = self.path.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(dir).map_err(|e| AppError::io(Some(dir), &e))?;

        let json = serde_json::to_vec_pretty(value).map_err(|e| AppError::Io {
            path: Some(self.path.display().to_string()),
            message: e.to_string(),
        })?;

        write_atomic(&self.path, &json)
    }
}

/// Write `bytes` to `path` atomically: a temp file in the same directory, flushed, then renamed over the target.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!("{name}.tmp-{}", std::process::id()));
    {
        let mut file = std::fs::File::create(&tmp).map_err(|e| AppError::io(Some(&tmp), &e))?;
        file.write_all(bytes)
            .map_err(|e| AppError::io(Some(&tmp), &e))?;
        file.sync_all().map_err(|e| AppError::io(Some(&tmp), &e))?;
    }
    // `rename` replaces the destination atomically on both Windows (MoveFileEx) and Unix.
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        AppError::io(Some(path), &e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Prefs {
        version: u32,
        name: String,
        items: Vec<String>,
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonStore::<Prefs>::new(dir.path().join("prefs.json"));
        assert_eq!(store.load(), Prefs::default());
    }

    #[test]
    fn round_trips_and_creates_parent_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonStore::<Prefs>::new(dir.path().join("nested").join("prefs.json"));
        let value = Prefs {
            version: 1,
            name: "x".into(),
            items: vec!["a".into()],
        };
        store.save(&value).unwrap();
        store.save(&value).unwrap(); // overwrite works
        assert_eq!(store.load(), value);
        // No temp files left behind.
        let leftovers: Vec<_> = std::fs::read_dir(dir.path().join("nested"))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn corrupt_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        std::fs::write(&path, b"{ not json").unwrap();
        let store = JsonStore::<Prefs>::new(&path);
        assert_eq!(store.load(), Prefs::default());
        assert!(dir.path().join("prefs.json.corrupt").exists());
        assert!(!path.exists());
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        std::fs::write(&path, br#"{"name":"kept","future_field":true}"#).unwrap();
        let loaded = JsonStore::<Prefs>::new(&path).load();
        assert_eq!(loaded.name, "kept");
        assert!(loaded.items.is_empty());
    }
}
