mod commands;
mod error;
mod runtime;

use runtime::AppRuntime;
use std::{sync::{Arc, atomic::Ordering}};
use tauri::Manager;

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let runtime = AppRuntime::new(app.path().app_data_dir()?);
            app.manage(runtime.clone());
            runtime.launch(app.handle().clone())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot, commands::get_models, commands::get_devices,
            commands::import_model, commands::select_model, commands::update_model,
            commands::delete_model, commands::move_model, commands::attach_index,
            commands::remove_index, commands::set_model_icon, commands::remove_model_icon,
            commands::get_model_icon, commands::start_engine, commands::stop_engine,
            commands::patch_settings, commands::set_route, commands::download_resources,
            commands::import_resource, commands::get_logs, commands::get_storage,
            commands::reset_data, commands::clear_cache, commands::open_data_folder,
            commands::get_licenses,
        ])
        .build(tauri::generate_context!())
        .expect("KikyoVoice 无法创建桌面窗口");

    app.run(|app, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            let Some(runtime) = app.try_state::<Arc<AppRuntime>>() else { return };
            if runtime.shutdown_complete.load(Ordering::Acquire) { return; }
            api.prevent_exit();
            if !runtime.closing.swap(true, Ordering::AcqRel) {
                let runtime = runtime.inner().clone();
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    runtime.shutdown();
                    app.exit(0);
                });
            }
        }
    });
}
