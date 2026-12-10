//! Local atomic JSON persistence adapter for equation history and snippets.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use openmath_app::{AppError, HistoryRepositoryPort, SnippetRepositoryPort};
use openmath_domain::{AppPreferences, HistoryEntry, Snippet};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const MAX_HISTORY_ITEMS: usize = 200;

#[derive(Debug, Default, Serialize, Deserialize)]
struct PersistedStore {
    history: Vec<HistoryEntry>,
    snippets: Vec<Snippet>,
}

/// Thread-safe local JSON storage with cross-platform atomic temp-file replacement.
pub struct JsonFileStorage {
    path: PathBuf,
    lock: Mutex<()>,
}

impl JsonFileStorage {
    /// Opens or initializes storage in the OS-appropriate application data directory
    /// (`%APPDATA%\OpenMathWord\store.json` on Windows, `~/Library/Application Support/OpenMathWord/store.json`
    /// on `macOS`, and `$XDG_DATA_HOME/OpenMathWord/store.json` on Linux).
    #[must_use]
    pub fn open_default() -> Self {
        let base = resolve_base_dir(
            std::env::consts::OS,
            std::env::var_os("APPDATA").map(PathBuf::from),
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
            std::env::var_os("HOME").map(PathBuf::from),
            std::env::temp_dir(),
        );
        Self::new(base.join("OpenMathWord").join("store.json"))
    }

    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn preferences_path(&self) -> PathBuf {
        self.path.with_file_name("preferences.json")
    }

    fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> Result<T, AppError> {
        if !path.exists() {
            return Ok(T::default());
        }

        let raw = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Ok(T::default());
            }
            Err(err) if err.kind() == io::ErrorKind::InvalidData => {
                quarantine_corrupt_file(path);
                return Ok(T::default());
            }
            Err(err) => return Err(io_err(&err)),
        };

        if raw.trim().is_empty() {
            return Ok(T::default());
        }

        if let Ok(parsed) = serde_json::from_str(&raw) {
            Ok(parsed)
        } else {
            quarantine_corrupt_file(path);
            Ok(T::default())
        }
    }

    fn write_json_atomically<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| io_err(&e))?;
        }
        let json = serde_json::to_string_pretty(value)
            .map_err(|e| AppError::StorageError(e.to_string()))?;
        let tmp_path = sibling_with_suffix(path, ".tmp");

        let write_result = (|| -> io::Result<()> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();
        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(io_err(&err));
        }

        replace_file_atomically(&tmp_path, path).map_err(|e| io_err(&e))?;
        Ok(())
    }

    fn read_store(&self) -> Result<PersistedStore, AppError> {
        Self::read_json_or_default(&self.path)
    }

    fn write_store(&self, store: &PersistedStore) -> Result<(), AppError> {
        Self::write_json_atomically(&self.path, store)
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

    fn load_preferences(&self) -> Result<AppPreferences, AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let prefs_path = self.preferences_path();
        Self::read_json_or_default(&prefs_path)
    }

    fn save_preferences(&self, prefs: &AppPreferences) -> Result<(), AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let prefs_path = self.preferences_path();
        Self::write_json_atomically(&prefs_path, prefs)
    }
}

fn replace_file_atomically(tmp: &Path, dst: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        replace_with_backup_swap(tmp, dst)
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, dst)
    }
}

#[cfg(any(windows, test))]
fn replace_with_backup_swap(tmp: &Path, dst: &Path) -> io::Result<()> {
    if !dst.exists() {
        return fs::rename(tmp, dst);
    }

    let backup = sibling_with_suffix(dst, ".bak");
    if backup.exists() {
        let _ = fs::remove_file(&backup);
    }

    match fs::rename(dst, &backup) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return fs::rename(tmp, dst);
        }
        Err(err) => {
            let _ = fs::remove_file(tmp);
            return Err(err);
        }
    }

    if let Err(err) = fs::rename(tmp, dst) {
        // Restore the original file if promoting the temp file fails.
        let _ = fs::rename(&backup, dst);
        let _ = fs::remove_file(tmp);
        return Err(err);
    }

    let _ = fs::remove_file(&backup);
    Ok(())
}

fn quarantine_corrupt_file(path: &Path) {
    let corrupt_path = sibling_with_suffix(path, ".corrupt");
    if corrupt_path.exists() {
        let _ = fs::remove_file(&corrupt_path);
    }
    let _ = fs::rename(path, &corrupt_path);
}

fn resolve_base_dir(
    os: &str,
    appdata: Option<PathBuf>,
    xdg_data_home: Option<PathBuf>,
    home: Option<PathBuf>,
    temp_dir: PathBuf,
) -> PathBuf {
    match os {
        "windows" => appdata.unwrap_or(temp_dir),
        "macos" => home.map_or(temp_dir, |h| h.join("Library").join("Application Support")),
        _ => xdg_data_home
            .or_else(|| home.map(|h| h.join(".local").join("share")))
            .unwrap_or(temp_dir),
    }
}

fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn io_err(err: &io::Error) -> AppError {
    AppError::StorageError(err.to_string())
}

#[cfg(test)]
mod tests {
    use openmath_domain::InsertMode;

    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "openmathword_storage_{}_{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn stores_deduplicated_history_and_snippets_atomically() -> Result<(), AppError> {
        let dir = test_dir("dedup");
        let store_file = dir.join("store.json");

        let storage = JsonFileStorage::new(store_file.clone());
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

        // No leftover temp or backup files after atomic replacement.
        assert!(!sibling_with_suffix(&store_file, ".tmp").exists());
        assert!(!sibling_with_suffix(&store_file, ".bak").exists());

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn replaces_existing_file_and_rolls_back_on_swap_failure() -> Result<(), AppError> {
        let dir = test_dir("swap_rollback");
        fs::create_dir_all(&dir).map_err(|e| io_err(&e))?;

        let dst = dir.join("store.json");
        let tmp = sibling_with_suffix(&dst, ".tmp");
        let bak = sibling_with_suffix(&dst, ".bak");

        fs::write(&dst, b"original-content").map_err(|e| io_err(&e))?;
        fs::write(&tmp, b"updated-content").map_err(|e| io_err(&e))?;

        replace_with_backup_swap(&tmp, &dst).map_err(|e| io_err(&e))?;
        let after_swap = fs::read_to_string(&dst).map_err(|e| io_err(&e))?;
        assert_eq!(after_swap, "updated-content");
        assert!(!tmp.exists());
        assert!(!bak.exists());

        // Now simulate Step 2 failure (missing tmp): dst must be rolled back intact.
        let missing_tmp = dir.join("does_not_exist.tmp");
        let err = replace_with_backup_swap(&missing_tmp, &dst);
        assert!(err.is_err());
        let after_rollback = fs::read_to_string(&dst).map_err(|e| io_err(&e))?;
        assert_eq!(after_rollback, "updated-content");
        assert!(!bak.exists());

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn recovers_from_corrupt_json_by_quarantining_file() -> Result<(), AppError> {
        let dir = test_dir("corrupt_json");
        fs::create_dir_all(&dir).map_err(|e| io_err(&e))?;

        let store_file = dir.join("store.json");
        let corrupt_file = sibling_with_suffix(&store_file, ".corrupt");
        fs::write(&store_file, b"{corrupt json ::: [").map_err(|e| io_err(&e))?;

        let storage = JsonFileStorage::new(store_file.clone());
        let history = storage.list_recent(10)?;
        assert_eq!(history, Vec::new());
        assert!(!store_file.exists());
        assert!(corrupt_file.exists());

        // Subsequent writes recover cleanly and create a valid store.json.
        storage.save(&Snippet {
            id: "recovered".into(),
            title: "Phục hồi".into(),
            latex: "a^2 + b^2 = c^2".into(),
            shortcut: None,
        })?;
        assert!(store_file.exists());
        assert_eq!(storage.list_all()?.len(), 1);

        // Corrupting again when store.json.corrupt already exists also recovers cleanly.
        fs::write(&store_file, [0xFF, 0xFE, 0x00, 0x80]).map_err(|e| io_err(&e))?;
        assert_eq!(storage.list_all()?, Vec::new());
        assert!(corrupt_file.exists());

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn resolves_platform_data_directories() {
        let tmp = PathBuf::from("/tmp");

        assert_eq!(
            resolve_base_dir(
                "windows",
                Some(PathBuf::from(r"C:\Users\nam\AppData\Roaming")),
                None,
                None,
                tmp.clone(),
            ),
            PathBuf::from(r"C:\Users\nam\AppData\Roaming")
        );

        assert_eq!(
            resolve_base_dir(
                "macos",
                None,
                None,
                Some(PathBuf::from("/Users/nam")),
                tmp.clone(),
            ),
            PathBuf::from("/Users/nam")
                .join("Library")
                .join("Application Support")
        );

        assert_eq!(
            resolve_base_dir(
                "linux",
                None,
                Some(PathBuf::from("/home/nam/.xdg")),
                Some(PathBuf::from("/home/nam")),
                tmp.clone(),
            ),
            PathBuf::from("/home/nam/.xdg")
        );

        assert_eq!(
            resolve_base_dir(
                "linux",
                None,
                None,
                Some(PathBuf::from("/home/nam")),
                tmp.clone(),
            ),
            PathBuf::from("/home/nam").join(".local").join("share")
        );

        assert_eq!(
            resolve_base_dir("macos", None, None, None, tmp.clone()),
            tmp
        );
    }

    #[test]
    fn persists_app_preferences_atomically_across_restarts() -> Result<(), AppError> {
        let dir = test_dir("preferences_roundtrip");
        let store_file = dir.join("store.json");
        let prefs_file = dir.join("preferences.json");

        let storage = JsonFileStorage::new(store_file.clone());
        assert_eq!(storage.load_preferences()?, AppPreferences::default());

        let custom = AppPreferences {
            locale: "en".to_string(),
            theme_mode: "hc".to_string(),
            math_font: openmath_domain::MathFontChoice::CambriaMath,
            editor_align: "center".to_string(),
            editor_valign: "bottom".to_string(),
            show_eq_number: false,
            vertical_rail_visible: false,
            office_target: openmath_domain::OfficeTarget::PowerPoint,
        };
        storage.save_preferences(&custom)?;
        assert!(prefs_file.exists());
        assert!(!sibling_with_suffix(&prefs_file, ".tmp").exists());
        assert!(!sibling_with_suffix(&prefs_file, ".bak").exists());

        // Simulate app restart with a fresh JsonFileStorage instance.
        let restarted = JsonFileStorage::new(store_file);
        assert_eq!(restarted.load_preferences()?, custom);

        // Partial JSON fills missing fields cleanly via #[serde(default)].
        fs::write(&prefs_file, r#"{"locale":"en","show_eq_number":false}"#)
            .map_err(|e| io_err(&e))?;
        let partial = restarted.load_preferences()?;
        assert_eq!(partial.locale, "en");
        assert!(!partial.show_eq_number);
        assert_eq!(partial.theme_mode, AppPreferences::default().theme_mode);
        assert_eq!(partial.math_font, AppPreferences::default().math_font);

        // Corrupt JSON is quarantined and falls back to defaults.
        fs::write(&prefs_file, b"{broken preferences").map_err(|e| io_err(&e))?;
        assert_eq!(restarted.load_preferences()?, AppPreferences::default());
        assert!(sibling_with_suffix(&prefs_file, ".corrupt").exists());

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
