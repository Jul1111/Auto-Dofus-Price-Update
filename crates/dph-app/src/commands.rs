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
    let mut linked = None;
    app.engine.update_config(|c| {
        res = match op.as_str() {
            "switch" => c.switch_profile(&name),
            "new" => c.new_profile(&name),
            "rename" => c.rename_profile(&name, new_name.as_deref().unwrap_or_default()),
            "delete" => c.delete_profile(&name),
            _ => Err(format!("opération inconnue : {op}")),
        };
        // Choisi ou créé à la main : devient le profil du personnage en cours (profil auto).
        if res.is_ok() && (op == "switch" || op == "new") {
            linked = app.engine.link_character(c);
        }
    });
    res?;
    if let Some(ch) = linked {
        app.log("cal", format!("[Profil] « {} » utilisé désormais pour {ch}.", app.engine.config().profile));
    }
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
        app.capturing.begin(std::time::Instant::now());
        return Ok(Value::Null);
    };
    app.capturing.end();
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
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener).arg(dir).spawn();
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

/// Largeur (px) des bandes mesurées autour de la fenêtre principale.
const BACKDROP_BAND: i32 = 48;

/// Ce qu'il y a derrière la fenêtre, pour le mode Translucide : couleur moyenne, luminance et
/// contraste des bandes juste à l'extérieur des bords de la fenêtre (la fenêtre elle-même
/// masquerait le fond). `None` si la fenêtre est cachée ou couvre tout l'écran.
#[tauri::command]
pub fn backdrop_sample(app: St) -> Option<Value> {
    let w = app.handle.get_webview_window("main")?;
    if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
        return None;
    }
    let (pos, size) = (w.outer_position().ok()?, w.outer_size().ok()?);
    let screen = app.engine.game.ocr.screen.clone();
    #[cfg(not(target_os = "macos"))]
    let win = (pos.x, pos.y, size.width as i32, size.height as i32);
    // macOS : la capture est en points, la fenêtre en pixels physiques.
    #[cfg(target_os = "macos")]
    let win = {
        let s = w.scale_factor().unwrap_or(1.0);
        let (p, z) = (pos.to_logical::<f64>(s), size.to_logical::<f64>(s));
        (p.x.round() as i32, p.y.round() as i32, z.width.round() as i32, z.height.round() as i32)
    };
    let imgs: Vec<_> = bands_around(win, screen.bounds(), BACKDROP_BAND).into_iter().filter_map(|r| screen.grab(r).ok()).collect();
    backdrop_stats(&imgs)
}

/// Bandes de `band` px autour de `win`, rognées aux limites de l'écran (vides retirées).
fn bands_around(win: dph_core::img::Region, bounds: dph_core::img::Region, band: i32) -> Vec<dph_core::img::Region> {
    let (x, y, w, h) = win;
    let (bx, by, bw, bh) = bounds;
    let clip = |(rx, ry, rw, rh): dph_core::img::Region| {
        let (x0, y0) = (rx.max(bx), ry.max(by));
        let (x1, y1) = ((rx + rw).min(bx + bw), (ry + rh).min(by + bh));
        (x0, y0, x1 - x0, y1 - y0)
    };
    [(x - band, y, band, h), (x + w, y, band, h), (x, y - band, w, band), (x, y + h, w, band)]
        .into_iter()
        .map(clip)
        .filter(|r| r.2 > 0 && r.3 > 0)
        .collect()
}

/// Moyenne RGB, luminance relative moyenne (0–1) et écart-type de la luminance d'images BGR
/// (un pixel sur trois dans chaque sens suffit).
fn backdrop_stats(imgs: &[dph_core::img::Bgr]) -> Option<Value> {
    let lin = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (mut r, mut g, mut b, mut lums) = (0.0, 0.0, 0.0, Vec::new());
    for img in imgs {
        for y in (0..img.h).step_by(3) {
            for x in (0..img.w).step_by(3) {
                let [pb, pg, pr] = img.px(x, y);
                r += pr as f64;
                g += pg as f64;
                b += pb as f64;
                lums.push(0.2126 * lin(pr) + 0.7152 * lin(pg) + 0.0722 * lin(pb));
            }
        }
    }
    if lums.is_empty() {
        return None;
    }
    let n = lums.len() as f64;
    let lum = lums.iter().sum::<f64>() / n;
    let sd = (lums.iter().map(|l| (l - lum).powi(2)).sum::<f64>() / n).sqrt();
    Some(json!({ "r": (r / n).round(), "g": (g / n).round(), "b": (b / n).round(), "lum": lum, "sd": sd }))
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
    let day = history::day_stats(&paths::history_path(), since);
    let ocr = &app.engine.game.ocr;
    let (fast, slow) = (ocr.stats(OcrEngine::Digits), ocr.stats(OcrEngine::Tesseract));
    let pct = (fast * 100).checked_div(fast + slow).map(|p| p as i64);
    json!({ "sold": day.sold, "relisted": day.relisted, "kamas": day.kamas, "fast_pct": pct })
}

#[tauri::command]
pub fn quit(h: AppHandle) {
    h.exit(0);
}

/// « Vérifier maintenant » : la réponse arrive par l'événement `update`.
#[tauri::command]
pub fn update_check(h: AppHandle) {
    std::thread::spawn(move || crate::update::check_now(&h, false));
}

/// « Mettre à jour » : téléchargement, vérification, installation puis redémarrage.
#[tauri::command]
pub fn update_install(h: AppHandle) -> Result<(), String> {
    crate::update::install(&h)
}

/// Ouvre la page d'une release dans le navigateur (seulement celles du dépôt de l'outil).
#[tauri::command]
pub fn open_release_page(url: String) -> Result<(), String> {
    let prefix = format!("https://github.com/{}/releases", dph_core::update::REPO);
    if !url.starts_with(&prefix) {
        return Err("adresse refusée".into());
    }
    std::process::Command::new("explorer").arg(&url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dph_core::img::Bgr;

    #[test]
    fn bands_are_clipped_to_the_screen() {
        // Fenêtre collée en haut à gauche : pas de bande à gauche ni au-dessus.
        let b = bands_around((0, 0, 100, 50), (0, 0, 1920, 1080), 48);
        assert_eq!(b, vec![(100, 0, 48, 50), (0, 50, 100, 48)]);
        // Fenêtre plein écran : rien à mesurer.
        assert!(bands_around((0, 0, 1920, 1080), (0, 0, 1920, 1080), 48).is_empty());
    }

    #[test]
    fn stats_of_flat_colours() {
        let mut white = Bgr::new(6, 6);
        white.data.iter_mut().for_each(|v| *v = 255);
        let s = backdrop_stats(&[white]).unwrap();
        assert_eq!(s["r"], 255.0);
        assert!((s["lum"].as_f64().unwrap() - 1.0).abs() < 1e-9);
        assert!(s["sd"].as_f64().unwrap() < 1e-9);

        let black = Bgr::new(6, 6);
        let s = backdrop_stats(&[black]).unwrap();
        assert_eq!(s["lum"].as_f64().unwrap(), 0.0);
        assert!(backdrop_stats(&[]).is_none());
    }
}
