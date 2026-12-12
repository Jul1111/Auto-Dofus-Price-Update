//! Dofus Price Helper : interface Tauri 2 (fenêtre translucide, HUD par-dessus le jeu,
//! icône de notification) au-dessus du moteur `dph-core`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod commands;
mod tray;
mod update;

use std::sync::Arc;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|tauri_app| {
            let handle = tauri_app.handle().clone();
            let state = Arc::new(app::App::start(handle.clone()));
            tauri_app.manage(state.clone());
            tray::build(&handle)?;
            update::on_startup(&handle, state.engine.config().check_updates);
            app::apply_window_prefs(&handle, &state.engine.config());
            if let Some(main) = tauri_app.get_webview_window("main") {
                app::apply_glass(&main, &state.engine.config());
                let _ = main.show();
            }
            if let Some(hud) = tauri_app.get_webview_window("hud") {
                let _ = hud.set_ignore_cursor_events(true);
                app::place_hud(&handle, &state.engine.config());
                if state.engine.config().hud {
                    let _ = hud.show();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let state = window.app_handle().state::<Arc<app::App>>();
                    let cfg = state.engine.config();
                    if cfg.tray && cfg.tray_minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::set_config,
            commands::run_action,
            commands::stop,
            commands::set_paused,
            commands::profile,
            commands::history,
            commands::reset_hotkeys,
            commands::hotkey_capture,
            commands::toggle_hud,
            commands::open_data_dir,
            commands::preview_price,
            commands::set_glass,
            commands::backdrop_sample,
            commands::stats,
            commands::quit,
            commands::update_check,
            commands::update_install,
            commands::open_release_page,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de lancer l'interface");
}
