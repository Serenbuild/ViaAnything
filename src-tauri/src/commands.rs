use std::{process::Command, sync::{Mutex, PoisonError}};

use tauri::{AppHandle, Manager, State};
use crate::{
    error::{AppError, ErrorCode},
    launch::{launch, LaunchResult},
    model::{AppEntry, AppState, ProxyProfile, validate_app, validate_profile},
    proxy::{address, check_proxy, ProxyCheck},
    store::{AppStore, ResetResult},
};

/// Runs slow work away from the main thread, which has to keep the window responsive.
async fn in_background<T: Send + 'static>(work: impl FnOnce() -> Result<T, AppError> + Send + 'static) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| ErrorCode::Internal.with(e))?
}

/// Two launches at once could both find that the app is not running, and start it twice.
fn one_at_a_time<T>(launch: impl FnOnce() -> T) -> T {
    static LAUNCHING: Mutex<()> = Mutex::new(());
    let _turn = LAUNCHING.lock().unwrap_or_else(PoisonError::into_inner);
    launch()
}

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
pub async fn test_proxy(profile: ProxyProfile) -> Result<ProxyCheck, AppError> {
    in_background(move || check_proxy(&profile)).await
}

#[tauri::command]
pub async fn launch_app(id: String, app: AppHandle) -> Result<LaunchResult, AppError> {
    in_background(move || one_at_a_time(|| launch_saved(&id, &app))).await
}

fn launch_saved(id: &str, app: &AppHandle) -> Result<LaunchResult, AppError> {
    let snapshot = app.state::<AppStore>().launch_snapshot()?;
    let entry = snapshot.apps.iter().find(|item| item.id == id)
        .ok_or(ErrorCode::AppMissing)?;
    let profile = snapshot.profiles.iter().find(|item| item.id == entry.profile_id)
        .ok_or(ErrorCode::ProfileMissing)?;
    // Fail closed if the configured proxy port is unreachable.
    let check = check_proxy(profile)?;
    if !check.reachable {
        return Err(ErrorCode::ProxyUnreachable.with(address(profile)));
    }
    launch(app, entry, profile)
}

/// Fixed here, so that the page can never choose what is opened.
const PROJECT_PAGE: &str = "https://github.com/Serenbuild/ViaAnything";

#[tauri::command]
pub async fn open_project_page() -> Result<(), AppError> {
    in_background(|| open_page(&mut Command::new("/usr/bin/open"))).await
}

fn open_page(opener: &mut Command) -> Result<(), AppError> {
    match opener.arg(PROJECT_PAGE).status() {
        Ok(status) if status.success() => Ok(()),
        // The address instead of the reason: with it, the user can open the page without us.
        _ => Err(ErrorCode::LinkNotOpened.with(PROJECT_PAGE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LaunchMode;
    use std::{sync::atomic::{AtomicUsize, Ordering}, thread, time::Duration};

    #[test]
    fn background_work_leaves_the_calling_thread() {
        let caller = thread::current().id();
        let worker = tauri::async_runtime::block_on(in_background(|| Ok(thread::current().id()))).unwrap();
        assert_ne!(worker, caller);
        let error = tauri::async_runtime::block_on(in_background::<()>(|| Err(ErrorCode::AppMissing.into()))).unwrap_err();
        assert_eq!(error.code, ErrorCode::AppMissing);
    }

    #[test]
    #[cfg(unix)]
    fn the_project_page_is_opened_or_its_address_reported() {
        let mut opener = Command::new("/bin/sh");
        opener.args(["-c", r#"[ "$#" = 1 ] && [ "$1" = https://github.com/Serenbuild/ViaAnything ]"#, "open"]);
        assert_eq!(open_page(&mut opener), Ok(()));
        for broken in ["/usr/bin/false", "/nonexistent"] {
            let error = open_page(&mut Command::new(broken)).unwrap_err();
            assert_eq!((error.code, error.detail.as_deref()), (ErrorCode::LinkNotOpened, Some(PROJECT_PAGE)));
        }
    }

    #[test]
    fn launches_never_overlap() {
        static ACTIVE: AtomicUsize = AtomicUsize::new(0);
        let overlaps = |_| thread::spawn(|| one_at_a_time(|| {
            let others = ACTIVE.fetch_add(1, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(20));
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            others
        }));
        let launches: Vec<_> = (0..8).map(overlaps).collect();
        assert!(launches.into_iter().all(|launch| launch.join().unwrap() == 0));
    }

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
