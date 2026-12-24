use std::{fs, path::{Path, PathBuf}, sync::Mutex};

use crate::model::AppState;

/// Bundle identifier used before the rename; its settings are copied once, never changed.
const LEGACY_IDENTIFIER: &str = "dev.serenbuild.launchanything";

pub fn migrate_legacy_settings(config_dir: &Path) -> Result<(), String> {
    let target = config_dir.join("state.json");
    let Some(root) = config_dir.parent() else { return Ok(()) };
    let source = root.join(LEGACY_IDENTIFIER).join("state.json");
    if target.exists() || !source.is_file() {
        return Ok(());
    }
    let fail = |e: std::io::Error| format!("Cannot migrate settings; the originals are untouched: {e}");
    fs::create_dir_all(config_dir).map_err(fail)?;
    let temp = config_dir.join("state.json.tmp");
    fs::copy(&source, &temp).map_err(fail)?;
    fs::rename(&temp, &target).map_err(fail)
}

pub struct AppStore {
    path: PathBuf,
    state: Mutex<AppState>,
}

impl AppStore {
    pub fn new(config_dir: PathBuf) -> Result<Self, String> {
        let path = config_dir.join("state.json");
        let state = if path.exists() {
            let raw = fs::read_to_string(&path).map_err(|e| format!("Cannot read settings: {e}"))?;
            let loaded: AppState = serde_json::from_str(&raw)
                .map_err(|e| format!("Settings are damaged; original file was preserved: {e}"))?;
            if loaded.schema_version != 1 {
                return Err("Unsupported settings format. Your settings were not changed.".into());
            }
            loaded
        } else {
            AppState::default()
        };
        Ok(Self { path, state: Mutex::new(state) })
    }

    pub fn snapshot(&self) -> Result<AppState, String> {
        self.state.lock().map(|guard| guard.clone()).map_err(|_| "Settings lock failed.".into())
    }

    pub fn update(&self, edit: impl FnOnce(&mut AppState) -> Result<(), String>) -> Result<AppState, String> {
        let mut guard = self.state.lock().map_err(|_| "Settings lock failed.".to_string())?;
        let mut next = guard.clone();
        edit(&mut next)?;
        let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Cannot create settings directory: {e}"))?;
        }
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, &bytes).map_err(|e| format!("Cannot save settings: {e}"))?;
        fs::rename(&temp, &self.path).map_err(|e| format!("Cannot commit settings: {e}"))?;
        *guard = next.clone();
        Ok(next)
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
        assert!(AppStore::new(dir).unwrap().snapshot().unwrap().profiles.is_empty());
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
}
