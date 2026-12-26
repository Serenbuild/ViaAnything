use std::{
    fs::{self, File, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{error::{AppError, ErrorCode}, model::AppState};

/// Bundle identifier used before the rename; its settings are copied once, never changed.
const LEGACY_IDENTIFIER: &str = "dev.serenbuild.launchanything";

/// Another copy of the app holds the lock for one save only. Waiting blocks the window, so not for long.
const LOCK_LIMIT: Duration = Duration::from_secs(3);

fn migrate_legacy_settings(config_dir: &Path) -> Result<(), AppError> {
    let target = config_dir.join("state.json");
    let Some(root) = config_dir.parent() else { return Ok(()) };
    let source = root.join(LEGACY_IDENTIFIER).join("state.json");
    if target.exists() || !source.is_file() {
        return Ok(());
    }
    let copy = || {
        fs::create_dir_all(config_dir)?;
        replace(&target, &fs::read(&source)?)
    };
    copy().map_err(|e: io::Error| ErrorCode::MigrationFailed.with(e).at(config_dir))
}

/// Puts complete, flushed content in place of the file, or leaves the file as it is.
fn replace(target: &Path, content: &[u8]) -> io::Result<()> {
    let temp = temporary(target);
    let write = || {
        let mut file = File::create(&temp)?;
        file.write_all(content)?;
        file.sync_all()?;
        fs::rename(&temp, target)
    };
    let result = write();
    if result.is_err() { let _ = fs::remove_file(&temp); }
    result
}

/// Has the process ID in its name, so that two copies of the app never write to the same one.
fn temporary(target: &Path) -> PathBuf {
    target.with_extension(format!("{}.tmp", std::process::id()))
}

/// Keeps other copies of the app from saving until the returned file is dropped.
fn lock_file(path: &Path, limit: Duration) -> io::Result<File> {
    let file = File::options().create(true).truncate(false).write(true).open(path)?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if started.elapsed() < limit => sleep(Duration::from_millis(10)),
            // Some network folders have no locks. Saving there is no worse than without this one.
            Err(TryLockError::Error(e)) if e.kind() == io::ErrorKind::Unsupported => return Ok(file),
            Err(e) => return Err(e.into()),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaVersion { schema_version: u32 }

/// Reads the settings, or the defaults when none were saved yet. Never writes to an existing file.
fn load(config_dir: &Path) -> Result<AppState, AppError> {
    migrate_legacy_settings(config_dir)?;
    Ok(read(&config_dir.join("state.json"))?.unwrap_or_default())
}

/// `None` when there is no file.
fn read(path: &Path) -> Result<Option<AppState>, AppError> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read(path).map_err(|e| ErrorCode::SettingsUnreadable.with(e).at(path))?;
    let damaged = |e: serde_json::Error| ErrorCode::SettingsDamaged.with(e).at(path);
    // The version first: a newer format may not fit the current structure at all.
    let version: SchemaVersion = serde_json::from_slice(&raw).map_err(damaged)?;
    if version.schema_version != 1 {
        return Err(ErrorCode::SettingsUnsupported.with(format!("schemaVersion {}", version.schema_version)).at(path));
    }
    let loaded: AppState = serde_json::from_slice(&raw).map_err(damaged)?;
    Ok(Some(loaded.with_unique_ids()))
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

    pub fn launch_snapshot(&self) -> Result<AppState, AppError> {
        let mut guard = self.lock()?;
        let _alone = self.exclude_others()?;
        *guard = read(&self.file()).map(Option::unwrap_or_default);
        guard.clone()
    }

    #[cfg(test)]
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

    /// Applies the change to what is on disk now, which another copy of the app may have changed.
    pub fn update(&self, edit: impl FnOnce(&mut AppState) -> Result<(), AppError>) -> Result<AppState, AppError> {
        let mut guard = self.lock()?;
        let known = guard.clone()?;
        let _alone = self.exclude_others()?;
        *guard = read(&self.file()).map(|saved| saved.unwrap_or(known));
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
        let _alone = self.exclude_others()?;
        // Repaired since, by hand or by another copy of the app.
        if let Ok(Some(_)) = read(&self.file()) {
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

    fn not_saved(&self, error: io::Error) -> AppError {
        ErrorCode::SettingsNotSaved.with(error).at(&self.file())
    }

    fn exclude_others(&self) -> Result<File, AppError> {
        fs::create_dir_all(&self.config_dir)
            .and_then(|()| lock_file(&self.config_dir.join("state.lock"), LOCK_LIMIT))
            .map_err(|e| self.not_saved(e))
    }

    fn back_up(&self) -> io::Result<Option<PathBuf>> {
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
        replace(&self.file(), &bytes).map_err(|e| self.not_saved(e))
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

    const DUPLICATES: &str = r#"{"schemaVersion":1,"profiles":[
        {"id":"p","name":"First","scheme":"http","host":"127.0.0.1","port":1},
        {"id":"p","name":"Second","scheme":"http","host":"127.0.0.1","port":2},
        {"id":"q","name":"Third","scheme":"http","host":"127.0.0.1","port":3}],
      "apps":[
        {"id":"a","name":"One","appPath":"/Applications/One.app","profileId":"p","mode":"environment"},
        {"id":"a","name":"Two","appPath":"/Applications/Two.app","profileId":"q","mode":"environment"}]}"#;

    fn ports(state: &AppState) -> Vec<u16> {
        state.profiles.iter().map(|profile| profile.port).collect()
    }

    #[test]
    fn duplicated_ids_are_separated_without_losing_or_guessing_anything() {
        let dir = config_root("duplicates").join("app");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.json"), DUPLICATES).unwrap();
        let store = AppStore::open(dir.clone());

        let state = store.load().unwrap();

        assert_eq!(ports(&state), [1, 2, 3]);
        assert_ne!(state.profiles[0].id, state.profiles[1].id);
        assert_eq!(state.profiles[2].id, "q");
        assert_ne!(state.apps[0].id, state.apps[1].id);
        // Either "p" could have been meant, so the first application has to be given a proxy again.
        assert!(state.profiles.iter().all(|profile| profile.id != state.apps[0].profile_id));
        assert_eq!(state.apps[1].profile_id, "q");
        assert_eq!(fs::read_to_string(dir.join("state.json")).unwrap(), DUPLICATES);

        let first = state.profiles[0].id.clone();
        let next = store.update(|state| { state.profiles.retain(|profile| profile.id != first); Ok(()) }).unwrap();
        assert_eq!(ports(&next), [2, 3]);
        let reopened = AppStore::open(dir.clone()).snapshot().unwrap();
        assert_eq!(reopened.profiles[0].id, state.profiles[1].id);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn copies_of_the_app_keep_each_others_changes() {
        let dir = config_root("shared").join("app");
        let add = |store: &AppStore, id: String| store.update(|state| {
            state.profiles.push(crate::model::ProxyProfile { id, ..state.profiles[0].clone() });
            Ok(())
        }).unwrap();
        let stores = [AppStore::open(dir.clone()), AppStore::open(dir.clone())];

        std::thread::scope(|scope| for (number, store) in stores.iter().enumerate() {
            scope.spawn(move || for round in 0..10 { add(store, format!("{number}-{round}")); });
        });

        assert_eq!(AppStore::open(dir.clone()).snapshot().unwrap().profiles.len(), 21);
        // A change also shows what the other copy has saved since.
        assert_eq!(add(&stores[0], "last".into()).profiles.len(), 22);
        assert_eq!(add(&stores[1], "very last".into()).profiles.len(), 23);
        assert!(files(&dir).iter().all(|name| !name.ends_with(".tmp")));
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn launch_refreshes_before_contacting_a_proxy() {
        let dir = config_root("launch-refresh").join("app");
        let ours = AppStore::open(dir.clone());
        let theirs = AppStore::open(dir.clone());
        theirs.update(|state| { state.profiles[0].port = 1080; Ok(()) }).unwrap();
        assert_eq!(ours.launch_snapshot().unwrap().profiles[0].port, 1080);
        fs::write(dir.join("state.json"), "{").unwrap();
        assert!(ours.launch_snapshot().is_err());
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_refused_change_still_picks_up_what_another_copy_saved() {
        let dir = config_root("refused").join("app");
        let [ours, theirs] = [AppStore::open(dir.clone()), AppStore::open(dir.clone())];
        theirs.update(|state| { state.profiles[0].port = 1080; Ok(()) }).unwrap();

        assert!(ours.update(|_| Err(ErrorCode::LastProfile.into())).is_err());

        assert_eq!(ports(&ours.load().unwrap()), [1080]);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_file_damaged_while_the_app_runs_is_not_replaced() {
        let dir = config_root("damaged-later").join("app");
        let store = AppStore::open(dir.clone());
        store.update(|_| Ok(())).unwrap();
        fs::write(dir.join("state.json"), DAMAGED).unwrap();

        assert_eq!(store.update(|_| Ok(())).unwrap_err().code, ErrorCode::SettingsDamaged);

        assert_eq!(fs::read_to_string(dir.join("state.json")).unwrap(), DAMAGED);
        assert_eq!(store.load().unwrap_err().code, ErrorCode::SettingsDamaged);
        assert_eq!(fs::read_to_string(store.reset().unwrap().backup.unwrap()).unwrap(), DAMAGED);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_file_deleted_while_the_app_runs_is_saved_again() {
        let dir = config_root("deleted").join("app");
        let store = AppStore::open(dir.clone());
        store.update(|state| { state.profiles[0].port = 1080; Ok(()) }).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        store.update(|_| Ok(())).unwrap();

        assert_eq!(ports(&AppStore::open(dir.clone()).snapshot().unwrap()), [1080]);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn reset_leaves_a_file_alone_that_was_repaired_meanwhile() {
        let dir = config_root("repaired-reset").join("app");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.json"), DAMAGED).unwrap();
        let store = AppStore::open(dir.clone());
        fs::write(dir.join("state.json"), REPAIRED).unwrap();

        assert_eq!(store.reset().unwrap_err().code, ErrorCode::SettingsHealthy);

        assert_eq!(fs::read_to_string(dir.join("state.json")).unwrap(), REPAIRED);
        assert!(store.load().unwrap().profiles.is_empty());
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
    fn a_lock_that_is_never_released_does_not_block_the_window_for_ever() {
        let path = config_root("locked").join("state.lock");
        let limit = Duration::from_millis(50);
        let held = lock_file(&path, limit).unwrap();
        assert_eq!(lock_file(&path, limit).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        drop(held);
        assert!(lock_file(&path, limit).is_ok());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_failed_save_is_reported_and_keeps_the_previous_state() {
        let dir = config_root("unwritable").join("app");
        fs::create_dir_all(&dir).unwrap();
        let store = AppStore::open(dir.clone());
        // A directory in place of the temporary file blocks the write.
        fs::create_dir(temporary(&dir.join("state.json"))).unwrap();

        let result = store.update(|state| { state.profiles.clear(); Ok(()) });

        let error = result.unwrap_err();
        assert_eq!((error.code, error.path), (ErrorCode::SettingsNotSaved, Some(dir.join("state.json").display().to_string())));
        assert_eq!(store.snapshot().unwrap().profiles.len(), 1);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
