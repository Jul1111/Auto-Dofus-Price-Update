//! État de l'application : moteur, file des actions, raccourcis globaux, surveillance du jeu.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dph_core::config::{region, Config};
use dph_core::engine::{ActionResult, Level, PriceEngine};
use dph_core::game::Game;
use dph_core::hotkeys::{CaptureState, HotkeyPoller};
use dph_core::ocr::Ocr;
use dph_core::pricing::{compute_price, floor_price};
use dph_core::sync::LockExt;
use dph_core::tesseract::Tesseract;
use dph_core::{anchor, autocal, paths, platform};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};

/// Touche appuyée pendant une autre action (F2, Ctrl+F3) : ignorée passé ce délai.
pub const STALE_JOB_S: f64 = 1.5;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Job {
    action: String,
    at: Instant,
    from_hotkey: bool,
}

pub struct App {
    pub handle: AppHandle,
    pub engine: Arc<PriceEngine>,
    pub cfg_path: PathBuf,
    pub hotkeys: Arc<HotkeyPoller>,
    pub tesseract_warn: Option<String>,
    /// Autorisations manquantes (macOS), session Wayland (Linux) : bandeau dans la page.
    pub system_warn: Vec<String>,
    pub tesseract_ok: bool,
    jobs: Mutex<Sender<Job>>,
    pub busy: Arc<AtomicBool>,
    /// Changement de raccourci en cours : les raccourcis globaux sont suspendus (20 s au plus).
    pub capturing: Arc<CaptureState>,
    /// Dernier état du jeu envoyé par la surveillance (aussi dans `snapshot` : une page qui
    /// s'ouvre après le premier envoi l'a tout de suite, sans attendre un changement).
    pub status: Arc<Mutex<Value>>,
    /// Version plus récente trouvée sur GitHub (voir `update`).
    pub update: Mutex<Option<dph_core::update::Release>>,
}

#[derive(Clone, Serialize)]
pub struct LogLine {
    pub at: String,
    pub level: String,
    pub text: String,
}

pub fn now_hms() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

impl App {
    pub fn start(handle: AppHandle) -> App {
        paths::ensure_data_dir();
        let cfg_path = Config::default_path();
        let cfg = Config::load(&cfg_path);
        let (input, screen) = platform::native();
        let bundled = paths::app_dir().join("tesseract").join(if cfg!(windows) { "tesseract.exe" } else { "tesseract" });
        let (tess, warn, ok) = match Tesseract::setup(&cfg.tesseract_cmd, Some(&bundled)) {
            Ok((t, w)) => (Some(t), w, true),
            Err(e) => (None, Some(e), false),
        };
        let ocr = Ocr::new(screen, tess, Some(paths::digits_path())).with_base_digits();
        let model_dir = autocal::model_dir();
        let game = Game::new(Arc::new(ocr), input, Some(model_dir.clone()));
        let engine = Arc::new(PriceEngine::new(cfg, Some(cfg_path.clone()), game).with_paths(
            paths::history_path(),
            Some(paths::my_prices_path()),
            Some(model_dir),
        ));
        {
            let h = handle.clone();
            *engine.progress.lock_safe() = Some(Box::new(move |r: &ActionResult| {
                let _ = h.emit("row", r);
            }));
            let h = handle.clone();
            *engine.on_loop_progress.lock_safe() = Some(Box::new(move |p| {
                let _ = h.emit("loop", p);
            }));
        }
        let (tx, rx) = mpsc::channel();
        let app = App {
            handle: handle.clone(),
            engine: engine.clone(),
            cfg_path,
            hotkeys: HotkeyPoller::new(platform::native_key_state()),
            tesseract_warn: warn,
            system_warn: platform::setup_problems(),
            tesseract_ok: ok,
            jobs: Mutex::new(tx),
            busy: Arc::new(AtomicBool::new(false)),
            capturing: Arc::new(CaptureState::default()),
            status: Arc::new(Mutex::new(Value::Null)),
            update: Mutex::new(None),
        };
        spawn_worker(handle.clone(), engine.clone(), app.busy.clone(), rx);
        spawn_watcher(handle, engine, app.status.clone());
        app.register_hotkeys();
        app.hotkeys.start();
        app
    }

    pub fn log(&self, level: &str, text: impl Into<String>) {
        emit_log(&self.handle, level, text);
    }

    pub fn enqueue(&self, action: &str, from_hotkey: bool) {
        let _ = self.jobs.lock_safe().send(Job { action: action.to_string(), at: Instant::now(), from_hotkey });
    }

    /// (Ré)enregistre tous les raccourcis globaux depuis la configuration.
    pub fn register_hotkeys(&self) {
        self.hotkeys.clear();
        let cfg = self.engine.config();
        let mut errors = Vec::new();
        for (name, combo) in &cfg.hotkeys {
            if combo.trim().is_empty() {
                continue;
            }
            let name = name.clone();
            let h = self.handle.clone();
            let capturing = self.capturing.clone();
            let res = self.hotkeys.add(combo, move || {
                if !capturing.active(Instant::now()) {
                    on_hotkey(&h, &name);
                }
            });
            if let Err(e) = res {
                errors.push(format!("{combo} : {e}"));
            }
        }
        for e in errors {
            self.log("error", format!("[Raccourcis] {e}"));
        }
    }

    /// Tout l'état utile à l'interface.
    pub fn snapshot(&self) -> Value {
        let cfg = self.engine.config();
        json!({
            "version": VERSION,
            "config": serde_json::to_value(&cfg).unwrap_or(Value::Null),
            "profiles": cfg.profile_names(),
            "profile": cfg.profile,
            "tesseract": { "ok": self.tesseract_ok, "warn": self.tesseract_warn },
            "system_warn": self.system_warn,
            "busy": self.busy.load(Ordering::Relaxed),
            "paused": self.engine.paused.load(Ordering::Relaxed),
            "calibrated": calibrated(&cfg),
            "data_dir": paths::data_dir(),
            "config_path": self.cfg_path,
            "update": self.update.lock_safe().as_ref().map(crate::update::view),
            "install_kind": crate::update::install_kind(),
            "status": self.status.lock_safe().clone(),
        })
    }
}

fn calibrated(cfg: &Config) -> Value {
    json!({
        "table": cfg.table_region.is_some(),
        "qty": cfg.qty_region.is_some(),
        "avg": cfg.avg_region.is_some(),
        "count": cfg.count_region.is_some(),
        "mine": cfg.mine_region.is_some(),
        "anchor": cfg.anchor_region.is_some(),
        "name": cfg.name_region.is_some(),
        "price_field": cfg.price_field.is_some(),
        "sell_button": cfg.sell_button.is_some(),
        "modify_button": cfg.modify_button.is_some(),
        "rows": cfg.relist_row.is_some(),
    })
}

pub fn emit_log(h: &AppHandle, level: &str, text: impl Into<String>) {
    let _ = h.emit("log", LogLine { at: now_hms(), level: level.into(), text: text.into() });
}

fn state(h: &AppHandle) -> Arc<App> {
    h.state::<Arc<App>>().inner().clone()
}

/// Appelé depuis le fil des raccourcis : rien de long ici (les actions vont dans la file).
fn on_hotkey(h: &AppHandle, name: &str) {
    let app = state(h);
    let engine = &app.engine;
    match name {
        "pause" => {
            engine.stop_requested.store(true, Ordering::Relaxed);
            emit_log(h, "warn", "[Raccourcis] Arrêt demandé.");
        }
        "hud" => {
            let _ = crate::commands::toggle_hud_inner(h);
        }
        "toggle_window" => toggle_main(h),
        "quit" => h.exit(0),
        "cheatsheet" | "show_zones" => {
            show_main(h);
            let _ = h.emit("nav", if name == "cheatsheet" { "shortcuts" } else { "calibration" });
        }
        "sell" | "optimize" | "sell_all" | "relist" | "relist_all" => {
            if engine.paused.load(Ordering::Relaxed) {
                return;
            }
            let cfg = engine.config();
            if !engine.game.game_has_focus(&cfg) {
                let fg = engine.game.input.foreground().map(|f| f.1).unwrap_or_else(|| "?".into());
                emit_log(h, "info", format!("[Focus] Ignoré : la fenêtre active est « {fg} », pas le jeu."));
                return;
            }
            app.enqueue(name, true);
        }
        n if n.starts_with("calibrate_") => app.enqueue(n, true),
        _ => {}
    }
}

pub fn show_main(h: &AppHandle) {
    if let Some(w) = h.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn toggle_main(h: &AppHandle) {
    if let Some(w) = h.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show_main(h);
        }
    }
}

// ------------------------------------------------------------------ file des actions

fn spawn_worker(h: AppHandle, engine: Arc<PriceEngine>, busy: Arc<AtomicBool>, rx: Receiver<Job>) {
    std::thread::Builder::new()
        .name("actions".into())
        .spawn(move || {
            for job in rx {
                if job.from_hotkey && job.at.elapsed().as_secs_f64() > STALE_JOB_S {
                    emit_log(&h, "info", "[Raccourcis] Raccourci ignoré (appuyé pendant une autre action).");
                    continue;
                }
                // Personnage changé depuis la dernière vérification : son profil avant d'agir.
                apply_auto_profile(&h, &engine);
                busy.store(true, Ordering::Relaxed);
                let _ = h.emit("busy", json!({ "busy": true, "action": job.action }));
                engine.stop_requested.store(false, Ordering::Relaxed);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_job(&h, &engine, &job.action)));
                if out.is_err() {
                    emit_log(&h, "error", format!("[Erreur] L'action « {} » a échoué de façon inattendue.", job.action));
                }
                busy.store(false, Ordering::Relaxed);
                let _ = h.emit("busy", json!({ "busy": false, "action": job.action }));
            }
        })
        .expect("fil des actions");
}

fn emit_result(h: &AppHandle, engine: &PriceEngine, action: &str, r: &ActionResult) {
    let anchor_msg = std::mem::take(&mut *engine.last_anchor_msg.lock_safe());
    if !anchor_msg.is_empty() {
        emit_log(h, "info", format!("[Repère] {anchor_msg}"));
    }
    let _ = h.emit("result", json!({ "action": action, "at": now_hms(), "result": r }));
    let _ = h.emit("config", serde_json::to_value(engine.config()).unwrap_or(Value::Null));
}

fn run_job(h: &AppHandle, engine: &PriceEngine, action: &str) {
    let rect = |name: &str| {
        let (st, r) = engine.calibrate_rect(name, None);
        let label = zone_label(name);
        if st == "first" {
            emit_log(
                h,
                "cal",
                format!(
                    "[Calibration] {label} : coin 1 = ({}, {}). Placer la souris sur le coin opposé, puis appuyer à nouveau.",
                    r.0, r.1
                ),
            );
        } else {
            emit_log(h, "ok", format!("[Calibration] {label} = {} × {} à ({}, {}).", r.2, r.3, r.0, r.1));
            let hint = anchor::zone_hint(name, r).or_else(|| anchor::cut_text_hint(engine.game.ocr.screen.as_ref(), name, Some(r)));
            if let Some(hint) = hint {
                emit_log(h, "warn", format!("[Calibration] Attention : {hint}"));
            }
            let _ = h.emit("config", serde_json::to_value(engine.config()).unwrap_or(Value::Null));
        }
    };
    let point = |name: &str| {
        let p = engine.calibrate_point(name, None);
        emit_log(h, "ok", format!("[Calibration] {} = ({}, {}).", zone_label(name), p.0, p.1));
        let _ = h.emit("config", serde_json::to_value(engine.config()).unwrap_or(Value::Null));
    };
    match action {
        "sell" => {
            let r = if engine.config().smart_f1 { engine.smart() } else { engine.sell(false) };
            emit_result(h, engine, action, &r);
        }
        "optimize" => emit_result(h, engine, action, &engine.sell(true)),
        "sell_all" => emit_result(h, engine, action, &engine.sell_all()),
        "relist" => emit_result(h, engine, action, &engine.relist()),
        "relist_all" => emit_result(h, engine, action, &engine.relist_all()),
        "read_test" => match engine.read_only() {
            Ok(sr) => {
                let cfg = engine.config();
                let rows: Vec<Value> = sr
                    .prices
                    .iter()
                    .map(|(&lot, r)| {
                        let new_p = compute_price(r.value, &cfg.undercut_mode, cfg.undercut_value, &cfg.rounding, cfg.min_price);
                        let fp = if cfg.floor_mode != "stop" { floor_price(lot, sr.avg, cfg.floor_ratio) } else { None };
                        json!({ "lot": lot, "value": r.value, "confidence": r.confidence, "new": new_p,
                                "floor": fp.filter(|&f| new_p.is_some_and(|n| n < f)) })
                    })
                    .collect();
                let _ = h.emit(
                    "reading",
                    json!({ "at": now_hms(), "rows": rows, "selected": sr.selected, "selected_raw": sr.selected_raw,
                            "avg": sr.avg, "listed": sr.listed, "mine": sr.mine, "engine": sr.engine.label() }),
                );
            }
            Err(e) => emit_log(h, "error", format!("[Lecture] {e}")),
        },
        "calibrate_auto" => match engine.calibrate_auto() {
            Ok(res) => {
                let level = if res.ok { "ok" } else { "error" };
                emit_log(h, level, format!("[Calibration auto] {}", res.message));
                let _ = h.emit(
                    "calibration",
                    json!({ "ok": res.ok, "message": res.message, "scale": res.scale, "score": res.score,
                            "found": res.found, "missing": res.missing }),
                );
                let _ = h.emit("config", serde_json::to_value(engine.config()).unwrap_or(Value::Null));
            }
            Err(e) => emit_log(h, "error", format!("[Calibration auto] {e}")),
        },
        "calibrate_table" => rect("table"),
        "calibrate_qty" => rect("qty"),
        "calibrate_avg" => rect("avg"),
        "calibrate_count" => rect("count"),
        "calibrate_mine" => rect("mine"),
        "calibrate_anchor" => rect("anchor"),
        "calibrate_name" => rect("name"),
        "calibrate_field" => point("price_field"),
        "calibrate_button" => point("sell_button"),
        "calibrate_modify" => point("modify_button"),
        "calibrate_rows" => match engine.calibrate_rows(None) {
            Ok(("first", p, _)) => emit_log(
                h,
                "cal",
                format!(
                    "[Calibration] Lignes : 1re ligne en ({}, {}). Placer la souris sur la 2e ligne, puis appuyer à nouveau.",
                    p.0, p.1
                ),
            ),
            Ok((_, p, step)) => {
                emit_log(h, "ok", format!("[Calibration] Lignes : 1re en ({}, {}), hauteur {step} px.", p.0, p.1));
                let _ = h.emit("config", serde_json::to_value(engine.config()).unwrap_or(Value::Null));
            }
            Err(e) => emit_log(h, "error", format!("[Calibration] Lignes : {e}")),
        },
        other => {
            let r = ActionResult::new(None, Level::Error, format!("Action inconnue : {other}"));
            emit_result(h, engine, other, &r);
        }
    }
}

pub fn zone_label(name: &str) -> &'static str {
    match name {
        "table" => "Tableau",
        "qty" => "Quantité",
        "avg" => "Prix moyen",
        "count" => "Compteur",
        "mine" => "Prix actuel",
        "anchor" => "Repère HDV",
        "name" => "Nom",
        "price_field" => "Champ « Prix du lot »",
        "sell_button" => "Bouton « Mettre en vente »",
        "modify_button" => "Bouton « Modifier »",
        _ => "Zone",
    }
}

// ------------------------------------------------------------------ surveillance du jeu

/// Profil automatique : le personnage au premier plan a un autre profil -> il est activé.
fn apply_auto_profile(h: &AppHandle, engine: &PriceEngine) {
    if let Some(msg) = engine.auto_profile() {
        emit_log(h, "cal", msg);
        let _ = h.emit("config", serde_json::to_value(engine.config()).unwrap_or(Value::Null));
    }
}

/// Toutes les 1,5 s : fenêtre du jeu trouvée ? au premier plan ? panneau de l'HDV ouvert ?
fn spawn_watcher(h: AppHandle, engine: Arc<PriceEngine>, status: Arc<Mutex<Value>>) {
    std::thread::Builder::new()
        .name("surveillance".into())
        .spawn(move || {
            let mut last = Value::Null;
            loop {
                apply_auto_profile(&h, &engine);
                let cfg = engine.config();
                let rect = engine.game.game_window_rect(&cfg);
                let watched = !(cfg.window_process.is_empty() && cfg.window_title.is_empty());
                let panel =
                    if region(&cfg.anchor_region).is_some() || cfg.table_region.is_some() { engine.game.detect_panel(&cfg) } else { None };
                let now = json!({
                    "watched": watched,
                    "found": rect.is_some(),
                    "focus": engine.game.game_has_focus(&cfg),
                    "panel": panel,
                    "paused": engine.paused.load(Ordering::Relaxed),
                    "character": engine.character(),
                });
                if now != last {
                    *status.lock_safe() = now.clone();
                    let _ = h.emit("status", &now);
                    last = now;
                }
                std::thread::sleep(Duration::from_millis(1500));
            }
        })
        .expect("fil de surveillance");
}

// ------------------------------------------------------------------ apparence

/// Effet translucide du système : Mica (Windows 11), sinon Acrylic (Windows 10), Vibrancy
/// (macOS), sinon fond opaque (géré par la page, qui reçoit la classe `no-os-glass`).
pub fn apply_glass(w: &WebviewWindow, cfg: &Config) -> &'static str {
    let mode = glass_mode(w, cfg);
    let _ = w.emit("glass", mode);
    mode
}

#[cfg(windows)]
fn glass_mode(w: &WebviewWindow, cfg: &Config) -> &'static str {
    use window_vibrancy::{apply_acrylic, apply_mica, clear_acrylic, clear_mica};
    let _ = clear_mica(w);
    let _ = clear_acrylic(w);
    if cfg.ui_style != "glass" {
        return "none";
    }
    // interface uniquement sombre
    if apply_mica(w, Some(true)).is_ok() {
        return "mica";
    }
    let tint = (14, 15, 22, 110);
    if apply_acrylic(w, Some(tint)).is_ok() {
        return "acrylic";
    }
    "none"
}

#[cfg(target_os = "macos")]
fn glass_mode(w: &WebviewWindow, cfg: &Config) -> &'static str {
    use window_vibrancy::{apply_vibrancy, clear_vibrancy, NSVisualEffectMaterial, NSVisualEffectState};
    let _ = clear_vibrancy(w);
    if cfg.ui_style != "glass" {
        return "none";
    }
    // fenêtre sans bord : coins arrondis comme ceux de la page
    match apply_vibrancy(w, NSVisualEffectMaterial::HudWindow, Some(NSVisualEffectState::Active), Some(12.0)) {
        Ok(()) => "vibrancy",
        Err(_) => "none",
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn glass_mode(_: &WebviewWindow, _: &Config) -> &'static str {
    "none"
}

/// HUD en haut à droite de l'écran du jeu (ou à la position enregistrée).
pub fn place_hud(h: &AppHandle, cfg: &Config) {
    let Some(hud) = h.get_webview_window("hud") else { return };
    if let Some(p) = cfg.hud_pos.as_ref().filter(|p| p.len() >= 2) {
        // Position enregistrée sur un écran débranché depuis : HUD invisible, on l'ignore.
        let on_screen = hud.available_monitors().is_ok_and(|ms| {
            ms.iter().any(|m| {
                let (o, s) = (m.position(), m.size());
                o.x <= p[0] && p[0] < o.x + s.width as i32 && o.y <= p[1] && p[1] < o.y + s.height as i32
            })
        });
        if on_screen {
            let _ = hud.set_position(PhysicalPosition::new(p[0], p[1]));
            return;
        }
    }
    if let Ok(Some(m)) = hud.primary_monitor() {
        let size = hud.outer_size().map(|s| s.width as i32).unwrap_or(300);
        let x = m.position().x + m.size().width as i32 - size - 24;
        let _ = hud.set_position(PhysicalPosition::new(x, m.position().y + 24));
    }
}

/// Toujours au premier plan, icône de notification visible ou non.
pub fn apply_window_prefs(h: &AppHandle, cfg: &Config) {
    if let Some(w) = h.get_webview_window("main") {
        let _ = w.set_always_on_top(cfg.always_on_top);
    }
    if let Some(t) = h.tray_by_id("main") {
        let _ = t.set_visible(cfg.tray);
    }
}
