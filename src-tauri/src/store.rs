use std::{fs, path::{Path, PathBuf}, sync::{Mutex, MutexGuard}, time::{SystemTime, UNIX_EPOCH}};

use serde::{Deserialize, Serialize};

use crate::{error::{AppError, ErrorCode}, model::AppState};

/// Bundle identifier used before the rename; its settings are copied once, never changed.
const LEGACY_IDENTIFIER: &str = "dev.serenbuild.launchanything";

fn migrate_legacy_settings(config_dir: &Path) -> Result<(), AppError> {
    let target = config_dir.join("state.json");
    let Some(root) = config_dir.parent() else { return Ok(()) };
    let source = root.join(LEGACY_IDENTIFIER).join("state.json");
    if target.exists() || !source.is_file() {
        return Ok(());
    }
    let fail = |e: std::io::Error| ErrorCode::MigrationFailed.with(e).at(config_dir);
    fs::create_dir_all(config_dir).map_err(fail)?;
    let temp = config_dir.join("state.json.tmp");
    fs::copy(&source, &temp).map_err(fail)?;
    fs::rename(&temp, &target).map_err(fail)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaVersion { schema_version: u32 }

/// Reads the settings, or the defaults when none were saved yet. Never writes to an existing file.
fn load(config_dir: &Path) -> Result<AppState, AppError> {
    migrate_legacy_settings(config_dir)?;
    let path = config_dir.join("state.json");
    if !path.exists() {
        return Ok(AppState::default());
    }
    let raw = fs::read(&path).map_err(|e| ErrorCode::SettingsUnreadable.with(e).at(&path))?;
    let damaged = |e: serde_json::Error| ErrorCode::SettingsDamaged.with(e).at(&path);
    // The version first: a newer format may not fit the current structure at all.
    let version: SchemaVersion = serde_json::from_slice(&raw).map_err(damaged)?;
    if version.schema_version != 1 {
        return Err(ErrorCode::SettingsUnsupported.with(format!("schemaVersion {}", version.schema_version)).at(&path));
    }
    let loaded = serde_json::from_slice(&raw).map_err(damaged)?;
    Ok(loaded)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetResult {
    pub state: AppState,
    /// Where the unreadable file was copied; `None` when there was no file to keep.
    pub backup: Option<String>,
}

pub struct AppStore {
    config_dir: PathBuf,
    /// A load error is kept here so the window can open and explain it. Until it is resolved,
    /// nothing is written, so the file on disk stays as it was.
    state: Mutex<Result<AppState, AppError>>,
}

impl AppStore {
    pub fn open(config_dir: PathBuf) -> Self {
        let state = Mutex::new(load(&config_dir));
        Self { config_dir, state }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Result<AppState, AppError>>, AppError> {
        self.state.lock().map_err(|e| ErrorCode::Internal.with(e))
    }

    pub fn snapshot(&self) -> Result<AppState, AppError> {
        self.lock()?.clone()
    }

    /// Like `snapshot`, but reads the file again if it could not be loaded before.
    pub fn load(&self) -> Result<AppState, AppError> {
        let mut guard = self.lock()?;
        if guard.is_err() {
            *guard = load(&self.config_dir);
        }
        guard.clone()
    }

    pub fn update(&self, edit: impl FnOnce(&mut AppState) -> Result<(), AppError>) -> Result<AppState, AppError> {
        let mut guard = self.lock()?;
        let mut next = guard.clone()?;
        edit(&mut next)?;
        self.write(&next)?;
        *guard = Ok(next.clone());
        Ok(next)
    }

    /// Replaces settings that cannot be loaded with the defaults, after copying them aside.
    pub fn reset(&self) -> Result<ResetResult, AppError> {
        let mut guard = self.lock()?;
        if guard.is_ok() {
            return Err(ErrorCode::SettingsHealthy.into());
        }
        let backup = self.back_up().map_err(|e| ErrorCode::SettingsNotBackedUp.with(e).at(&self.file()))?;
        let state = AppState::default();
        self.write(&state)?;
        *guard = Ok(state.clone());
        Ok(ResetResult { state, backup: backup.map(|path| path.display().to_string()) })
    }

    fn file(&self) -> PathBuf {
        self.config_dir.join("state.json")
    }

    fn back_up(&self) -> std::io::Result<Option<PathBuf>> {
        let path = self.file();
        if !path.exists() {
            return Ok(None);
        }
        let mut stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        let backup = loop {
            let candidate = self.config_dir.join(format!("state.damaged-{stamp}.json"));
            if !candidate.exists() { break candidate; }
            stamp += 1;
        };
        fs::copy(&path, &backup)?;
        Ok(Some(backup))
    }

    fn write(&self, state: &AppState) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(state).map_err(|e| ErrorCode::Internal.with(e))?;
        let fail = |e: std::io::Error| ErrorCode::SettingsNotSaved.with(e).at(&self.file());
        fs::create_dir_all(&self.config_dir).map_err(fail)?;
        let temp = self.config_dir.join("state.json.tmp");
        fs::write(&temp, &bytes).map_err(fail)?;
        fs::rename(&temp, self.file()).map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("viaanything-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(LEGACY_IDENTIFIER)).unwrap();
        root
    }

    #[test]
    fn copies_settings_from_the_old_identifier_and_keeps_the_original() {
        let root = config_root("copy");
        let old = root.join(LEGACY_IDENTIFIER).join("state.json");
        fs::write(&old, r#"{"schemaVersion":1,"profiles":[],"apps":[]}"#).unwrap();
        let dir = root.join("dev.serenbuild.viaanything");

        migrate_legacy_settings(&dir).unwrap();

        assert_eq!(fs::read(dir.join("state.json")).unwrap(), fs::read(&old).unwrap());
        assert!(AppStore::open(dir).snapshot().unwrap().profiles.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn never_overwrites_settings_that_already_exist() {
        let root = config_root("keep");
        fs::write(root.join(LEGACY_IDENTIFIER).join("state.json"), "old").unwrap();
        let dir = root.join("dev.serenbuild.viaanything");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.json"), "new").unwrap();

        migrate_legacy_settings(&dir).unwrap();

        assert_eq!(fs::read_to_string(dir.join("state.json")).unwrap(), "new");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn does_nothing_without_old_settings() {
        let root = config_root("fresh");
        let dir = root.join("dev.serenbuild.viaanything");

        migrate_legacy_settings(&dir).unwrap();

        assert!(!dir.join("state.json").exists());
        fs::remove_dir_all(root).unwrap();
    }

    const DAMAGED: &str = "{ \"schemaVersion\": 1, \"profiles\": [";
    const NEWER: &str = r#"{"schemaVersion":2,"workspaces":[]}"#;
    const REPAIRED: &str = r#"{"schemaVersion":1,"profiles":[],"apps":[]}"#;

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn unreadable_settings_open_with_an_error_and_block_every_write() {
        for (name, raw, code) in [
            ("damaged", DAMAGED, ErrorCode::SettingsDamaged),
            ("empty", "", ErrorCode::SettingsDamaged),
            ("newer", NEWER, ErrorCode::SettingsUnsupported),
        ] {
            let dir = config_root(name).join("app");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("state.json"), raw).unwrap();

            let store = AppStore::open(dir.clone());

            let error = store.snapshot().unwrap_err();
            assert_eq!((error.code, error.path), (code, Some(dir.join("state.json").display().to_string())));
            assert_eq!(store.load().unwrap_err().code, code);
            assert!(store.update(|_| panic!("must not edit unloaded settings")).is_err());
            assert_eq!(fs::read_to_string(dir.join("state.json")).unwrap(), raw);
            assert_eq!(files(&dir), ["state.json"]);
            fs::remove_dir_all(dir.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn loading_again_picks_up_a_repaired_file() {
        let dir = config_root("repair").join("app");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.json"), DAMAGED).unwrap();
        let store = AppStore::open(dir.clone());
        fs::write(dir.join("state.json"), REPAIRED).unwrap();

        assert!(store.load().unwrap().profiles.is_empty());
        assert!(store.update(|_| Ok(())).is_ok());
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn reset_keeps_the_original_bytes_and_every_earlier_backup() {
        let dir = config_root("reset").join("app");
        fs::create_dir_all(&dir).unwrap();
        let mut backups = Vec::new();
        for raw in [DAMAGED, NEWER] {
            fs::write(dir.join("state.json"), raw).unwrap();
            let store = AppStore::open(dir.clone());
            let result = store.reset().unwrap();
            assert_eq!(result.state.profiles.len(), 1);
            backups.push((PathBuf::from(result.backup.unwrap()), raw));
            assert!(store.update(|_| Ok(())).is_ok());
        }
        assert_ne!(backups[0].0, backups[1].0);
        for (backup, raw) in backups {
            assert_eq!(fs::read_to_string(backup).unwrap(), raw);
        }
        assert_eq!(AppStore::open(dir.clone()).snapshot().unwrap().profiles.len(), 1);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn reset_is_refused_for_settings_that_loaded() {
        let dir = config_root("healthy").join("app");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.json"), REPAIRED).unwrap();

        assert_eq!(AppStore::open(dir.clone()).reset().unwrap_err().code, ErrorCode::SettingsHealthy);

        assert_eq!(fs::read_to_string(dir.join("state.json")).unwrap(), REPAIRED);
        assert_eq!(files(&dir), ["state.json"]);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_failed_backup_leaves_the_settings_alone() {
        let dir = config_root("no-backup").join("app");
        // A directory in place of the file can be neither read nor copied.
        fs::create_dir_all(dir.join("state.json")).unwrap();
        let store = AppStore::open(dir.clone());

        assert_eq!(store.reset().unwrap_err().code, ErrorCode::SettingsNotBackedUp);

        assert!(dir.join("state.json").is_dir());
        assert_eq!(store.snapshot().unwrap_err().code, ErrorCode::SettingsUnreadable);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_failed_migration_is_reported_instead_of_stopping_the_app() {
        let root = config_root("blocked");
        let old = root.join(LEGACY_IDENTIFIER).join("state.json");
        fs::write(&old, REPAIRED).unwrap();
        let dir = root.join("app");
        fs::write(&dir, "a file where the directory belongs").unwrap();

        let store = AppStore::open(dir.clone());
        let error = store.snapshot().unwrap_err();
        assert_eq!((error.code, error.path), (ErrorCode::MigrationFailed, Some(dir.display().to_string())));

        fs::remove_file(&dir).unwrap();
        assert!(store.load().unwrap().profiles.is_empty());
        assert_eq!(fs::read_to_string(&old).unwrap(), REPAIRED);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failed_save_is_reported_and_keeps_the_previous_state() {
        let dir = config_root("unwritable").join("app");
        fs::create_dir_all(&dir).unwrap();
        let store = AppStore::open(dir.clone());
        // A directory in place of the temporary file blocks the write.
        fs::create_dir(dir.join("state.json.tmp")).unwrap();

        let result = store.update(|state| { state.profiles.clear(); Ok(()) });

        let error = result.unwrap_err();
        assert_eq!((error.code, error.path), (ErrorCode::SettingsNotSaved, Some(dir.join("state.json").display().to_string())));
        assert_eq!(store.snapshot().unwrap().profiles.len(), 1);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
