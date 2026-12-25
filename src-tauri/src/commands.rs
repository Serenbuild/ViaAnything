use tauri::{AppHandle, State};
use crate::{
    error::{AppError, ErrorCode},
    launch::{launch, LaunchResult},
    model::{AppEntry, AppState, ProxyProfile, validate_app, validate_profile},
    proxy::{address, check_proxy, ProxyCheck},
    store::{AppStore, ResetResult},
};

#[tauri::command]
pub fn load_state(store: State<'_, AppStore>) -> Result<AppState, AppError> {
    store.load()
}

#[tauri::command]
pub fn reset_settings(store: State<'_, AppStore>) -> Result<ResetResult, AppError> {
    store.reset()
}

#[tauri::command]
pub fn save_profile(profile: ProxyProfile, store: State<'_, AppStore>) -> Result<AppState, AppError> {
    validate_profile(&profile)?;
    store.update(|state| {
        if let Some(existing) = state.profiles.iter_mut().find(|p| p.id == profile.id) {
            *existing = profile;
        } else {
            state.profiles.push(profile);
        }
        Ok(())
    })
}

#[tauri::command]
pub fn delete_profile(id: String, store: State<'_, AppStore>) -> Result<AppState, AppError> {
    store.update(|state| remove_profile(state, &id))
}

fn remove_profile(state: &mut AppState, id: &str) -> Result<(), AppError> {
    if state.apps.iter().any(|app| app.profile_id == id) {
        return Err(ErrorCode::ProfileInUse.into());
    }
    if state.profiles.len() <= 1 {
        return Err(ErrorCode::LastProfile.into());
    }
    state.profiles.retain(|profile| profile.id != id);
    Ok(())
}

#[tauri::command]
pub fn save_app(entry: AppEntry, store: State<'_, AppStore>) -> Result<AppState, AppError> {
    validate_app(&entry)?;
    if !std::path::Path::new(&entry.app_path).is_dir() {
        return Err(ErrorCode::BundleMissing.into());
    }
    store.update(|state| {
        if !state.profiles.iter().any(|profile| profile.id == entry.profile_id) {
            return Err(ErrorCode::ProfileMissing.into());
        }
        if let Some(existing) = state.apps.iter_mut().find(|app| app.id == entry.id) {
            *existing = entry;
        } else {
            state.apps.push(entry);
        }
        Ok(())
    })
}

#[tauri::command]
pub fn delete_app(id: String, store: State<'_, AppStore>) -> Result<AppState, AppError> {
    store.update(|state| {
        state.apps.retain(|entry| entry.id != id);
        Ok(())
    })
}

#[tauri::command]
pub fn test_proxy(profile: ProxyProfile) -> Result<ProxyCheck, AppError> {
    check_proxy(&profile)
}

#[tauri::command]
pub fn launch_app(id: String, app: AppHandle, store: State<'_, AppStore>) -> Result<LaunchResult, AppError> {
    let snapshot = store.snapshot()?;
    let entry = snapshot.apps.iter().find(|item| item.id == id)
        .ok_or(ErrorCode::AppMissing)?;
    let profile = snapshot.profiles.iter().find(|item| item.id == entry.profile_id)
        .ok_or(ErrorCode::ProfileMissing)?;
    // Fail closed if the configured proxy port is unreachable.
    let check = check_proxy(profile)?;
    if !check.reachable {
        return Err(ErrorCode::ProxyUnreachable.with(address(profile)));
    }
    launch(&app, entry, profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LaunchMode;

    #[test]
    fn a_proxy_in_use_or_the_last_one_cannot_be_deleted() {
        let mut state = AppState::default();
        let used = state.profiles[0].id.clone();
        assert_eq!(remove_profile(&mut state, &used).unwrap_err().code, ErrorCode::LastProfile);

        state.profiles.push(ProxyProfile { id: "spare".into(), ..state.profiles[0].clone() });
        state.apps.push(AppEntry {
            id: "a".into(), name: "App".into(), app_path: "/Applications/App.app".into(),
            profile_id: used.clone(), mode: LaunchMode::Environment,
        });
        assert_eq!(remove_profile(&mut state, &used).unwrap_err().code, ErrorCode::ProfileInUse);
        assert_eq!(state.profiles.len(), 2);

        remove_profile(&mut state, "spare").unwrap();
        assert_eq!(state.profiles.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [used.as_str()]);
    }
}
