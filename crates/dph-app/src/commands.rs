//! Commandes appelées par la page (window.__TAURI__.core.invoke).

use std::sync::atomic::Ordering;
use std::sync::Arc;

use dph_core::config::{default_hotkeys, Config};
use dph_core::hotkeys::parse_combo;
use dph_core::pricing::compute_price;
use dph_core::{history, paths};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::app::{self, App};

type St<'a> = State<'a, Arc<App>>;

#[tauri::command]
pub fn get_state(app: St) -> Value {
    app.snapshot()
}

/// Modifie des réglages (clés JSON du fichier de config, en MAJUSCULES) et enregistre.
/// Les valeurs passent par la même validation qu'au chargement du fichier.
#[tauri::command]
pub fn set_config(app: St, patch: Map<String, Value>) -> Result<Value, String> {
    let hotkeys_changed = patch.contains_key("HOTKEYS");
    let look_changed = ["UI_STYLE", "GLASS_OPACITY"].iter().any(|k| patch.contains_key(*k));
    let hud_changed = patch.contains_key("HUD") || patch.contains_key("HUD_POS");
    let window_changed = patch.contains_key("ALWAYS_ON_TOP") || patch.contains_key("TRAY");
    app.engine.update_config(|c| {
        let Value::Object(mut m) = serde_json::to_value(&*c).unwrap() else { return };
        for (k, v) in patch {
            m.insert(k, v);
        }
        *c = Config::from_map(&m);
    });
    let cfg = app.engine.config();
    if hotkeys_changed {
        app.register_hotkeys();
    }
    if look_changed {
        if let Some(w) = app.handle.get_webview_window("main") {
            app::apply_glass(&w, &cfg);
        }
    }
    if hud_changed {
        app::place_hud(&app.handle, &cfg);
        if let Some(h) = app.handle.get_webview_window("hud") {
            let _ = if cfg.hud { h.show() } else { h.hide() };
        }
    }
    if window_changed {
        app::apply_window_prefs(&app.handle, &cfg);
    }
    let value = serde_json::to_value(&cfg).map_err(|e| e.to_string())?;
    let _ = app.handle.emit("config", &value);
    Ok(value)
}

#[tauri::command]
pub fn run_action(app: St, action: String) {
    app.enqueue(&action, false);
}

#[tauri::command]
pub fn stop(app: St) {
    app.engine.stop_requested.store(true, Ordering::Relaxed);
    app.log("warn", "Arrêt demandé.");
}

#[tauri::command]
pub fn set_paused(app: St, paused: bool) {
    app.engine.paused.store(paused, Ordering::Relaxed);
    app.log("info", if paused { "Raccourcis en pause." } else { "Raccourcis actifs." });
}

/// Profils (multi-compte) : `op` = switch | new | rename | delete.
#[tauri::command]
pub fn profile(app: St, op: String, name: String, new_name: Option<String>) -> Result<Value, String> {
    let mut res = Ok(());
    app.engine.update_config(|c| {
        res = match op.as_str() {
            "switch" => c.switch_profile(&name),
            "new" => c.new_profile(&name),
            "rename" => c.rename_profile(&name, new_name.as_deref().unwrap_or_default()),
            "delete" => c.delete_profile(&name),
            _ => Err(format!("opération inconnue : {op}")),
        };
    });
    res?;
    Ok(app.snapshot())
}

/// Dernières lignes de l'historique des prix (les plus récentes d'abord).
#[tauri::command]
pub fn history(limit: Option<usize>) -> Value {
    let path = paths::history_path();
    let Ok(mut rd) = csv::ReaderBuilder::new().flexible(true).from_path(&path) else { return json!({ "header": [], "rows": [] }) };
    let header: Vec<String> = rd.headers().map(|h| h.iter().map(String::from).collect()).unwrap_or_default();
    let mut rows: Vec<Vec<String>> = rd.records().filter_map(|r| r.ok()).map(|r| r.iter().map(String::from).collect()).collect();
    rows.reverse();
    rows.truncate(limit.unwrap_or(200));
    let _ = history::HISTORY_HEADER;
    json!({ "header": header, "rows": rows })
}

#[tauri::command]
pub fn reset_hotkeys(app: St) -> Result<Value, String> {
    let mut patch = Map::new();
    patch.insert("HOTKEYS".into(), serde_json::to_value(default_hotkeys()).unwrap());
    set_config(app, patch)
}

/// Pendant qu'on choisit une nouvelle touche, les raccourcis globaux sont suspendus ; puis la
/// combinaison est vérifiée (lisible, pas déjà prise) et enregistrée.
#[tauri::command]
pub fn hotkey_capture(app: St, name: String, combo: Option<String>) -> Result<Value, String> {
    let Some(combo) = combo else {
        app.capturing.store(true, Ordering::Relaxed);
        return Ok(Value::Null);
    };
    app.capturing.store(false, Ordering::Relaxed);
    if combo.is_empty() || combo == "esc" {
        return Ok(Value::Null);
    }
    let cfg = app.engine.config();
    if let Some(e) = hotkey_problem(&name, &combo, &cfg.hotkeys) {
        return Err(format!("{} : {e}", combo.to_uppercase()));
    }
    let mut hk = cfg.hotkeys.clone();
    hk.insert(name, combo);
    let mut patch = Map::new();
    patch.insert("HOTKEYS".into(), serde_json::to_value(hk).unwrap());
    set_config(app, patch)
}

pub fn toggle_hud_inner(h: &AppHandle) -> Result<bool, String> {
    let app = h.state::<Arc<App>>();
    let on = !app.engine.config().hud;
    let mut patch = Map::new();
    patch.insert("HUD".into(), Value::Bool(on));
    set_config(app, patch)?;
    Ok(on)
}

#[tauri::command]
pub fn toggle_hud(h: AppHandle) -> Result<bool, String> {
    toggle_hud_inner(&h)
}

#[tauri::command]
pub fn open_data_dir() {
    let dir = paths::ensure_data_dir();
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

/// Aperçu du prix calculé pour un prix concurrent donné, avec les réglages en cours.
#[tauri::command]
pub fn preview_price(app: St, price: i64) -> Option<i64> {
    let c = app.engine.config();
    compute_price(Some(price), &c.undercut_mode, c.undercut_value, &c.rounding, c.min_price)
}

/// La page demande l'effet translucide à appliquer (au chargement).
#[tauri::command]
pub fn set_glass(app: St) -> &'static str {
    match app.handle.get_webview_window("main") {
        Some(w) => app::apply_glass(&w, &app.engine.config()),
        None => "none",
    }
}

/// Pourquoi `combo` ne peut pas devenir le raccourci `name` (None = accepté). Mêmes règles
/// que la version Python.
pub fn hotkey_problem(name: &str, combo: &str, hotkeys: &indexmap::IndexMap<String, String>) -> Option<String> {
    if let Err(e) = parse_combo(combo) {
        return Some(e);
    }
    let parts: Vec<&str> = combo.split('+').collect();
    if ["enter", "backspace", "esc", "end"].contains(parts.last().unwrap()) || combo == "ctrl+v" || combo == "ctrl+a" {
        return Some("touche utilisée par l'outil pour saisir les prix (Entrée, Fin, Retour arrière, Ctrl+V)".into());
    }
    let solo = |k: &str| {
        k.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n))
            || ["insert", "home", "page up", "page down", "pause", "scroll lock"].contains(&k)
    };
    if parts.len() == 1 && !solo(combo) {
        return Some("touche seule trop courante (elle se déclencherait en écrivant) : ajouter Ctrl, Alt ou Maj".into());
    }
    if let Some((other, _)) = hotkeys.iter().find(|(n, c)| n.as_str() != name && c.as_str() == combo) {
        return Some(format!("déjà utilisé par « {other} »"));
    }
    None
}

/// Chiffres du jour pour l'accueil (d'après l'historique) + part des lectures rapides
/// depuis le lancement.
#[tauri::command]
pub fn stats(app: St) -> Value {
    use chrono::{Local, TimeZone};
    use dph_core::ocr::OcrEngine;
    let midnight = Local::now().date_naive().and_hms_opt(0, 0, 0).and_then(|d| Local.from_local_datetime(&d).single());
    let since = midnight.map(|d| d.timestamp() as f64).unwrap_or(0.0);
    let (mut sold, mut relisted, mut kamas) = (0i64, 0i64, 0i64);
    if let Ok(mut rd) = csv::ReaderBuilder::new().flexible(true).from_path(paths::history_path()) {
        let h: Vec<String> = rd.headers().map(|h| h.iter().map(String::from).collect()).unwrap_or_default();
        let col = |n: &str| h.iter().position(|c| c == n);
        let (ts, action, price, status) = (col("ts"), col("action"), col("new_price"), col("status"));
        for r in rd.records().flatten() {
            let get = |i: Option<usize>| i.and_then(|i| r.get(i)).unwrap_or("");
            if get(ts).parse::<f64>().unwrap_or(0.0) < since {
                continue;
            }
            let p = get(price).parse::<f64>().unwrap_or(0.0) as i64;
            match get(action) {
                "sell" | "copy" => {
                    sold += 1;
                    kamas += p;
                }
                "relist" if !["not_validated", "unconfirmed"].contains(&get(status)) => relisted += 1,
                _ => {}
            }
        }
    }
    let ocr = &app.engine.game.ocr;
    let (fast, slow) = (ocr.stats(OcrEngine::Digits), ocr.stats(OcrEngine::Tesseract));
    let pct = if fast + slow > 0 { Some((fast * 100 / (fast + slow)) as i64) } else { None };
    json!({ "sold": sold, "relisted": relisted, "kamas": kamas, "fast_pct": pct })
}

#[tauri::command]
pub fn quit(h: AppHandle) {
    h.exit(0);
}
