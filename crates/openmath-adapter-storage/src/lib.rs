//! Local atomic JSON persistence adapter for equation history and snippets.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use openmath_app::{AppError, HistoryRepositoryPort, SnippetRepositoryPort};
use openmath_domain::{HistoryEntry, Snippet};
use serde::{Deserialize, Serialize};

const MAX_HISTORY_ITEMS: usize = 200;

#[derive(Debug, Default, Serialize, Deserialize)]
struct PersistedStore {
    history: Vec<HistoryEntry>,
    snippets: Vec<Snippet>,
}

/// Thread-safe local JSON storage with atomic temp-file replacement.
pub struct JsonFileStorage {
    path: PathBuf,
    lock: Mutex<()>,
}

impl JsonFileStorage {
    /// Opens or initializes storage at `%APPDATA%\OpenMathWord\store.json` (or temp fallback).
    #[must_use]
    pub fn open_default() -> Self {
        let base = std::env::var_os("APPDATA")
            .map_or_else(std::env::temp_dir, PathBuf::from);
        Self::new(base.join("OpenMathWord").join("store.json"))
    }

    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn read_store(&self) -> Result<PersistedStore, AppError> {
        if !self.path.exists() {
            return Ok(PersistedStore::default());
        }
        let raw = fs::read_to_string(&self.path).map_err(|e| io_err(&e))?;
        if raw.trim().is_empty() {
            return Ok(PersistedStore::default());
        }
        serde_json::from_str(&raw).map_err(|e| AppError::StorageError(e.to_string()))
    }

    fn write_store(&self, store: &PersistedStore) -> Result<(), AppError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| io_err(&e))?;
        }
        let json = serde_json::to_string_pretty(store)
            .map_err(|e| AppError::StorageError(e.to_string()))?;
        let tmp_path = temp_sibling(&self.path);
        fs::write(&tmp_path, json.as_bytes()).map_err(|e| io_err(&e))?;
        fs::rename(&tmp_path, &self.path).map_err(|e| io_err(&e))?;
        Ok(())
    }
}

impl HistoryRepositoryPort for JsonFileStorage {
    fn record(&self, entry: &HistoryEntry) -> Result<(), AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let mut store = self.read_store()?;
        store.history.retain(|item| item.latex != entry.latex);
        store.history.push(entry.clone());
        if store.history.len() > MAX_HISTORY_ITEMS {
            let excess = store.history.len() - MAX_HISTORY_ITEMS;
            store.history.drain(0..excess);
        }
        self.write_store(&store)
    }

    fn list_recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let store = self.read_store()?;
        Ok(store.history.into_iter().rev().take(limit).collect())
    }
}

impl SnippetRepositoryPort for JsonFileStorage {
    fn list_all(&self) -> Result<Vec<Snippet>, AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let store = self.read_store()?;
        Ok(store.snippets)
    }

    fn save(&self, snippet: &Snippet) -> Result<(), AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let mut store = self.read_store()?;
        store.snippets.retain(|item| item.id != snippet.id);
        store.snippets.push(snippet.clone());
        self.write_store(&store)
    }

    fn delete(&self, id: &str) -> Result<(), AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let mut store = self.read_store()?;
        store.snippets.retain(|item| item.id != id);
        self.write_store(&store)
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

fn io_err(err: &std::io::Error) -> AppError {
    AppError::StorageError(err.to_string())
}

#[cfg(test)]
mod tests {
    use openmath_domain::InsertMode;

    use super::*;

    #[test]
    fn stores_deduplicated_history_and_snippets_atomically() -> Result<(), AppError> {
        let dir = std::env::temp_dir().join(format!("openmathword_test_{}", std::process::id()));
        let store_file = dir.join("store.json");
        let _ = fs::remove_dir_all(&dir);

        let storage = JsonFileStorage::new(store_file);
        storage.record(&HistoryEntry {
            id: "1".into(),
            latex: "x^2".into(),
            mode: InsertMode::Inline,
            timestamp_unix_secs: 10,
        })?;
        storage.record(&HistoryEntry {
            id: "2".into(),
            latex: "x^2".into(),
            mode: InsertMode::Display,
            timestamp_unix_secs: 20,
        })?;

        let recent = storage.list_recent(5)?;
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].id, "2");

        storage.save(&Snippet {
            id: "s1".into(),
            title: "Bậc hai".into(),
            latex: "ax^2 + bx + c = 0".into(),
            shortcut: None,
        })?;
        assert_eq!(storage.list_all()?.len(), 1);
        storage.delete("s1")?;
        assert_eq!(storage.list_all()?, Vec::new());

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
