mod commands;
mod deadline;
mod error;
mod launch;
mod model;
mod proxy;
mod store;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            // An error returned from here would abort the app before it could show anything.
            app.manage(store::AppStore::open(dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_state,
            commands::reset_settings,
            commands::save_profile,
            commands::delete_profile,
            commands::save_app,
            commands::delete_app,
            commands::test_proxy,
            commands::launch_app,
            commands::open_project_page,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ViaAnything");
}
