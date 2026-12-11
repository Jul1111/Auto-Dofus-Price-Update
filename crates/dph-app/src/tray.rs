//! Icône de la zone de notification : afficher / masquer, HUD, quitter.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

use crate::app;

pub fn build(h: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(h, "show", "Afficher la fenêtre", true, None::<&str>)?;
    let hud = MenuItem::with_id(h, "hud", "HUD par-dessus le jeu", true, None::<&str>)?;
    let quit = MenuItem::with_id(h, "quit", "Quitter", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(h)?;
    let menu = Menu::with_items(h, &[&show, &hud, &sep, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Dofus Price Helper")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|h, e| match e.id.as_ref() {
            "show" => app::show_main(h),
            "hud" => {
                let _ = crate::commands::toggle_hud_inner(h);
            }
            "quit" => h.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                app::toggle_main(tray.app_handle());
            }
        });
    if let Some(icon) = h.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(h)?;
    Ok(())
}
