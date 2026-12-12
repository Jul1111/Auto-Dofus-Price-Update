//! Moteur : lecture -> contrôles -> saisie (F1, F3, Tout vendre, Toute la liste).
//!
//! Utilisé par l'interface et la ligne de commande. Un seul traitement à la fois.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::Instant;

use serde::Serialize;

use crate::anchor::{anchor_score, find_anchor, load_anchor, save_anchor, ANCHOR_OK};
use crate::autocal::{self, AutoCal, Model};
use crate::config::{anchor_path, point, region, Config};
use crate::game::{character_from_title, is_game_window, measure_shift, profile_for_character, Game, SCROLL_RETRY_WAIT, SCROLL_ZEROS};
use crate::history::log_history;
use crate::img::{rect_from_points, Bgr, Point, Region};
use crate::my_prices::{item_key, now, MyPrices};
use crate::ocr::{
    detect_rows, mine_regions, same_row, secs, surer, vote_mine, OcrEngine, Reading, ScreenRead, MINE_SURE, RELIST_READ_TRIES,
};
use crate::pricing::{check_coherence, compute_price, derive_price, floor_price, fmt0, pick_best_lot};
use crate::sync::LockExt;

pub const AUTO_RECAL_RETRY: f64 = 30.0;
pub const CONFIRM_CLOSE_WAIT: f64 = 1.0;
pub const RELIST_CONFIRM_WAIT: f64 = 2.0;
pub const TIMING_STAGES: [&str; 5] = ["clic", "lecture", "saisie", "validation", "défilement"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Warn,
    Error,
}

/// Une ligne du résumé de Ctrl+F3 : prix modifié, ou ligne laissée telle quelle (douteuse).
#[derive(Clone, Debug, Serialize)]
pub struct RowChange {
    pub row: usize,
    pub lot: Option<i64>,
    pub old: Option<i64>,
    pub new: Option<i64>,
    pub modified: bool,
    pub note: String,
    #[serde(skip)]
    pub img: Option<Bgr>,
}

/// Nombre avec espaces entre les milliers (« 1 234 567 »).
pub fn spaced(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// `f"{x:.0%}"` de Python.
pub fn pct0(x: f64) -> String {
    format!("{}%", fmt0(x * 100.0))
}

impl RowChange {
    pub fn text(&self) -> String {
        let lot = self.lot.map_or("lot ?".to_string(), |l| format!("lot {l}"));
        match (self.modified, self.old, self.new) {
            (true, Some(o), Some(n)) if o != 0 => {
                let pct = (n - o) as f64 / o as f64 * 100.0;
                format!("ligne {} · {lot} : {} → {} ({:+.1}%)", self.row, spaced(o), spaced(n), pct).replace('.', ",")
            }
            _ => format!("ligne {} · {lot} : NON modifiée ({})", self.row, self.note),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Summary {
    pub seen: usize,
    pub changed: usize,
    pub same: usize,
    pub bad: usize,
    pub stop: String,
    pub complete: bool,
    pub seconds: f64,
}

/// Ce que l'action a fait, pour les boucles (Ctrl+F3, Tout vendre) : elles décident sur ce
/// champ, jamais sur le texte du message (qu'on peut reformuler sans rien casser).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// Rien de particulier (lecture, rien à faire, erreur…).
    #[default]
    None,
    /// Prix d'une de tes ventes modifié.
    Modified,
    /// Objet mis en vente (validé par l'outil).
    Listed,
    /// Prix suspect : copié seulement, en attente d'un 2e appui.
    Suspect,
    /// Modification ou vente non confirmée par le jeu : les boucles s'arrêtent.
    Unconfirmed,
}

/// Résultat d'une action (affiché dans le journal et le HUD).
#[derive(Clone, Debug, Serialize)]
pub struct ActionResult {
    pub lot: Option<i64>,
    pub level: Level,
    pub outcome: Outcome,
    pub message: String,
    #[serde(skip)]
    pub screen: ScreenRead,
    pub new_price: Option<i64>,
    /// Texte court pour le HUD.
    pub hint: String,
    /// Prix concurrent ignoré car sous le plancher.
    pub floored_top: Option<i64>,
    /// Mes ventes : ton prix avant la mise à jour.
    pub old_price: Option<i64>,
    #[serde(skip)]
    pub item_img: Option<Bgr>,
    pub changes: Vec<RowChange>,
    pub summary: Option<Summary>,
}

impl ActionResult {
    pub fn new(lot: Option<i64>, level: Level, message: impl Into<String>) -> Self {
        Self {
            lot,
            level,
            outcome: Outcome::None,
            message: message.into(),
            screen: ScreenRead::default(),
            new_price: None,
            hint: String::new(),
            floored_top: None,
            old_price: None,
            item_img: None,
            changes: Vec::new(),
            summary: None,
        }
    }

    fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = h.into();
        self
    }

    fn screen(mut self, sr: &ScreenRead) -> Self {
        self.screen = sr.clone();
        self
    }

    fn price(mut self, p: Option<i64>) -> Self {
        self.new_price = p;
        self
    }

    fn floored(mut self, p: Option<i64>) -> Self {
        self.floored_top = p;
        self
    }

    fn outcome(mut self, o: Outcome) -> Self {
        self.outcome = o;
        self
    }
}

/// « durée 1 min 05 s, 0,9 s/ligne (clic 0,15 · lecture 0,30 · …) » : où part le temps.
pub fn timing_text(total: f64, rows: usize, timing: &HashMap<String, f64>) -> String {
    let t = total.round_ties_even() as i64;
    let (m, s) = (t / 60, t % 60);
    let mut out = if m > 0 { format!("durée {m} min {s:02} s") } else { format!("durée {total:.1} s").replace('.', ",") };
    if rows == 0 {
        return out;
    }
    let r = rows as f64;
    let mut parts: Vec<String> = TIMING_STAGES
        .iter()
        .filter_map(|k| timing.get(*k).filter(|v| **v != 0.0).map(|v| format!("{k} {:.2}", v / r).replace('.', ",")))
        .collect();
    let other = total - TIMING_STAGES.iter().map(|k| timing.get(*k).copied().unwrap_or(0.0)).sum::<f64>();
    if other > 0.05 * total {
        parts.push(format!("autre {:.2}", other / r).replace('.', ","));
    }
    out += &format!(", {:.2} s/ligne", total / r).replace('.', ",");
    if !parts.is_empty() {
        out += &format!(" ({})", parts.join(" · "));
    }
    out
}

/// Avancement de Ctrl+F3 (journal en direct, barre de progression).
#[derive(Clone, Debug, Serialize)]
pub struct LoopProgress {
    pub row: Option<usize>,
    pub done: usize,
    pub changed: usize,
    pub bad: usize,
    pub total: Option<i64>,
    pub finished: bool,
}

type ResultCb = Box<dyn Fn(&ActionResult) + Send + Sync>;
type LoopCb = Box<dyn Fn(&LoopProgress) + Send + Sync>;

#[derive(Default)]
struct RowCtx {
    old: Option<i64>,
    img: Option<Bgr>,
    key: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialog {
    Ok,
    Open,
}

/// Fin anticipée d'une boucle (pause, arrêt, ligne douteuse…).
struct Stop;

pub struct PriceEngine {
    pub cfg: Arc<Mutex<Config>>,
    pub cfg_path: Option<PathBuf>,
    pub game: Game,
    pub debug_dir: Option<PathBuf>,
    pub history_path: PathBuf,
    pub paused: AtomicBool,
    pub stop_requested: AtomicBool,
    pub my_prices: MyPrices,
    pub progress: Mutex<Option<ResultCb>>,
    pub on_loop_progress: Mutex<Option<LoopCb>>,
    /// Dernier message du repère HDV (lu puis vidé par l'interface).
    pub last_anchor_msg: Mutex<String>,
    busy: Mutex<()>,
    pending: Mutex<Option<(i64, i64, f64)>>,
    dialog: Mutex<Option<Dialog>>,
    first_point: Mutex<HashMap<String, (Point, Instant)>>,
    autocal_failed: Mutex<f64>,
    timing: Mutex<HashMap<String, f64>>,
    row_ctx: Mutex<RowCtx>,
    model_dir: PathBuf,
    model: Mutex<Option<Arc<Model>>>,
    /// Dernier personnage vu au premier plan (profil automatique).
    character: Mutex<Option<String>>,
}

fn opt(v: Option<i64>) -> String {
    v.map_or("?".to_string(), |v| v.to_string())
}

impl PriceEngine {
    pub fn new(cfg: Config, cfg_path: Option<PathBuf>, game: Game) -> Self {
        Self {
            cfg: Arc::new(Mutex::new(cfg)),
            cfg_path,
            game,
            debug_dir: None,
            history_path: crate::paths::history_path(),
            paused: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
            my_prices: MyPrices::new(Some(crate::paths::my_prices_path())),
            progress: Mutex::new(None),
            on_loop_progress: Mutex::new(None),
            last_anchor_msg: Mutex::new(String::new()),
            busy: Mutex::new(()),
            pending: Mutex::new(None),
            dialog: Mutex::new(None),
            first_point: Mutex::new(HashMap::new()),
            autocal_failed: Mutex::new(0.0),
            timing: Mutex::new(HashMap::new()),
            row_ctx: Mutex::new(RowCtx::default()),
            model_dir: autocal::model_dir(),
            model: Mutex::new(None),
            character: Mutex::new(None),
        }
    }

    pub fn with_paths(mut self, history: PathBuf, my_prices: Option<PathBuf>, model_dir: Option<PathBuf>) -> Self {
        self.history_path = history;
        self.my_prices = MyPrices::new(my_prices);
        if let Some(d) = model_dir {
            self.model_dir = d;
        }
        self
    }

    /// Copie des réglages actuels.
    pub fn config(&self) -> Config {
        self.cfg.lock_safe().clone()
    }

    /// Modifie les réglages et les enregistre.
    pub fn update_config(&self, f: impl FnOnce(&mut Config)) {
        let mut c = self.cfg.lock_safe();
        f(&mut c);
        self.save_locked(&mut c);
    }

    fn save_locked(&self, c: &mut Config) {
        if let Some(p) = &self.cfg_path {
            if let Err(e) = c.save(p) {
                eprintln!("[Config] Enregistrement impossible : {e}");
            }
        }
    }

    fn try_busy(&self) -> Option<MutexGuard<'_, ()>> {
        self.busy.try_lock_safe()
    }

    #[allow(clippy::too_many_arguments)]
    fn log(&self, action: &str, lot: Option<i64>, sel: Option<i64>, r: Option<&Reading>, new_p: Option<i64>, status: &str, cfg: &Config) {
        log_history(&self.history_path, action, lot, sel, r, new_p, status, cfg);
    }

    fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    fn is_stopped(&self) -> bool {
        self.stop_requested.load(Ordering::Relaxed)
    }

    fn tick(&self, stage: &str, t0: Instant) -> Instant {
        let n = Instant::now();
        *self.timing.lock_safe().entry(stage.to_string()).or_default() += n.duration_since(t0).as_secs_f64();
        n
    }

    fn model(&self) -> crate::Result<Arc<Model>> {
        let mut m = self.model.lock_safe();
        if m.is_none() {
            *m = Some(Arc::new(Model::load(&self.model_dir)?));
        }
        Ok(m.as_ref().unwrap().clone())
    }

    fn grab_name(&self, cfg: &Config) -> Option<Bgr> {
        let r = region(&cfg.name_region).or_else(|| point(&cfg.price_field).map(|(x, y)| (x - 12, y - 104, 175, 48)))?;
        self.game.ocr.grab(r).ok().filter(|i| !i.is_empty())
    }

    fn read_screen(&self, cfg: &Config, with_mine: bool) -> crate::Result<ScreenRead> {
        self.game.ocr.read_screen(cfg, self.debug_dir.as_deref(), with_mine, false)
    }

    // ---------------------------------------------------------------- calibration

    /// Zone en 2 appuis (`name` = "table", "qty", "avg", "count", "anchor"…).
    /// Retourne ("first", point) puis ("done", zone).
    pub fn calibrate_rect(&self, name: &str, pos: Option<Point>) -> (&'static str, Region) {
        let p = pos.unwrap_or_else(|| self.game.mouse_position());
        let mut fp = self.first_point.lock_safe();
        match fp.get(name) {
            Some(&(first, t)) if t.elapsed().as_secs_f64() <= 30.0 => {
                fp.remove(name);
                drop(fp);
                let r = rect_from_points(first, p);
                self.update_config(|c| {
                    let serde_json::Value::Object(mut m) = serde_json::to_value(&*c).unwrap() else { unreachable!() };
                    m.insert(format!("{}_REGION", name.to_uppercase()), serde_json::json!([r.0, r.1, r.2, r.3]));
                    if let Ok(n) = serde_json::from_value(serde_json::Value::Object(m)) {
                        *c = n;
                    }
                });
                if name == "anchor" {
                    if let Ok(img) = self.game.ocr.grab(r) {
                        let _ = save_anchor(&img, &anchor_path(&self.config(), None));
                    }
                }
                ("done", r)
            }
            _ => {
                fp.insert(name.to_string(), (p, Instant::now()));
                ("first", (p.0, p.1, 0, 0))
            }
        }
    }

    /// Point en 1 appui (`price_field`, `sell_button`, `modify_button`).
    pub fn calibrate_point(&self, name: &str, pos: Option<Point>) -> Point {
        let p = pos.unwrap_or_else(|| self.game.mouse_position());
        self.update_config(|c| {
            let v = Some(vec![p.0, p.1]);
            match name {
                "price_field" => {
                    c.price_field = v;
                    c.click_field = true;
                }
                "sell_button" => c.sell_button = v,
                "modify_button" => c.modify_button = v,
                _ => {}
            }
        });
        p
    }

    /// 2 appuis : centre de la 1re ligne visible puis de la 2e -> position + hauteur de ligne.
    pub fn calibrate_rows(&self, pos: Option<Point>) -> Result<(&'static str, Point, i32), String> {
        let p = pos.unwrap_or_else(|| self.game.mouse_position());
        let mut fp = self.first_point.lock_safe();
        match fp.get("rows") {
            Some(&(first, t)) if t.elapsed().as_secs_f64() <= 30.0 => {
                fp.remove("rows");
                drop(fp);
                let step = (p.1 - first.1).abs();
                if step < 10 {
                    return Err("les 2 lignes sont trop proches : viser la 1re ligne, puis la 2e".into());
                }
                self.update_config(|c| {
                    c.relist_row = Some(vec![first.0, first.1]);
                    c.relist_step = step as i64;
                });
                Ok(("done", first, step))
            }
            _ => {
                fp.insert("rows".into(), (p, Instant::now()));
                Ok(("first", p, 0))
            }
        }
    }

    /// Trouve l'HDV à l'écran et place TOUTES les zones du profil actif.
    pub fn calibrate_auto(&self) -> crate::Result<AutoCal> {
        let _g = self.busy.lock_safe();
        self.autocal_now()
    }

    fn autocal_now(&self) -> crate::Result<AutoCal> {
        let b = self.game.ocr.screen.bounds();
        let screen = self.game.ocr.grab(b)?;
        let res = autocal::locate(&screen, (b.0, b.1), &*self.model()?);
        if res.ok {
            let mut c = self.cfg.lock_safe();
            let anchor = anchor_path(&c, None);
            autocal::apply(&mut c, &res, &screen, (b.0, b.1), Some(&anchor))?;
            if let Some(w) = self.game.game_window_rect(&c) {
                c.calib_window = Some(vec![w.0, w.1, w.2, w.3]);
            }
            self.save_locked(&mut c);
            *self.autocal_failed.lock_safe() = 0.0;
        }
        Ok(res)
    }

    /// Repère introuvable ou fenêtre du jeu redimensionnée : calibration automatique (~1 s).
    /// Échec : rien ne change, nouvel essai dans 30 s au plus tôt.
    fn auto_recalibrate(&self) -> bool {
        if !self.config().auto_recalibrate || now() - *self.autocal_failed.lock_safe() < AUTO_RECAL_RETRY {
            return false;
        }
        match self.autocal_now() {
            Ok(res) if res.ok => {
                *self.last_anchor_msg.lock_safe() =
                    format!("Taille de l'HDV changée : calibration automatique refaite (taille ×{:.2}), zones recalées.", res.scale);
                true
            }
            _ => {
                *self.autocal_failed.lock_safe() = now();
                false
            }
        }
    }

    /// L'HDV a bougé -> toutes les zones suivent. Nouveauté : la fenêtre du jeu a changé de
    /// TAILLE depuis la calibration -> calibration automatique tout de suite (le repère, à
    /// l'ancienne taille, ne serait plus retrouvé).
    fn reanchor(&self) -> Option<(i32, i32)> {
        let cfg = self.config();
        if let (Some(saved), Some(cur)) = (cfg.calib_window.as_ref().filter(|s| s.len() == 4), self.game.game_window_rect(&cfg)) {
            if ((saved[2] - cur.2).abs() > 4 || (saved[3] - cur.3).abs() > 4) && self.auto_recalibrate() {
                return None;
            }
        }
        let a = region(&cfg.anchor_region)?;
        let tpl = load_anchor(&anchor_path(&cfg, None))?;
        let found = match self.game.ocr.grab(a) {
            Ok(img) if anchor_score(&img, &tpl) >= ANCHOR_OK => return None, // pas bougé (~1 ms)
            Ok(_) => find_anchor(&*self.game.ocr.screen, &tpl),
            Err(e) => Err(e),
        };
        let found = match found {
            Ok(f) => f,
            Err(e) => {
                *self.last_anchor_msg.lock_safe() = format!("Repère HDV : erreur ({e})");
                return None;
            }
        };
        let Some((fx, fy)) = found else {
            if !self.auto_recalibrate() {
                *self.last_anchor_msg.lock_safe() = "Repère HDV introuvable : HDV fermé ou caché ? Zones inchangées.".into();
            }
            return None;
        };
        let (dx, dy) = (fx - a.0, fy - a.1);
        if dx == 0 && dy == 0 {
            return None;
        }
        self.update_config(|c| {
            c.shift_zones(dx, dy);
            let cur = self.game.game_window_rect(c);
            if let (Some(w), Some(cur)) = (c.calib_window.as_mut().filter(|s| s.len() == 4), cur) {
                *w = vec![cur.0, cur.1, cur.2, cur.3];
            }
        });
        *self.last_anchor_msg.lock_safe() = format!("HDV déplacé de ({dx:+}, {dy:+}) px : zones recalées.");
        Some((dx, dy))
    }

    // ---------------------------------------------------------------- profil automatique

    /// Dernier personnage vu au premier plan (titre de la fenêtre du jeu).
    pub fn character(&self) -> Option<String> {
        self.character.lock_safe().clone()
    }

    /// Le jeu au premier plan montre un personnage qui a un autre profil (associé, ou qui porte
    /// son nom) : ce profil est activé. Jamais pendant une action. Le personnage est mémorisé
    /// même si le profil automatique est désactivé. Retourne le message à afficher.
    pub fn auto_profile(&self) -> Option<String> {
        let (title, exe) = self.game.input.foreground()?;
        let cfg = self.config();
        if !is_game_window(&title, &exe, &cfg) {
            return None;
        }
        let ch = character_from_title(&title)?;
        *self.character.lock_safe() = Some(ch.clone());
        if !cfg.auto_profile {
            return None;
        }
        let target = profile_for_character(Some(&ch), &cfg.character_profiles, &cfg.profile_names())?;
        if target == cfg.profile {
            return None;
        }
        let _g = self.try_busy()?;
        let mut res = Ok(());
        self.update_config(|c| {
            res = c.switch_profile(&target);
            if res.is_ok() {
                c.character_profiles.insert(ch.clone(), target.clone());
            }
        });
        res.ok()?;
        Some(format!("[Profil] « {target} » activé pour {ch}."))
    }

    /// Profil choisi ou créé à la main avec le profil automatique : il devient celui du
    /// personnage en cours (sinon le profil automatique remettrait aussitôt l'autre).
    pub fn link_character(&self, c: &mut Config) -> Option<String> {
        let ch = self.character().filter(|_| c.auto_profile)?;
        c.character_profiles.insert(ch.clone(), c.profile.clone());
        Some(ch)
    }

    // ---------------------------------------------------------------- F1

    /// F1 : une de tes ventes sélectionnée -> mise à jour (comme F3) ; sinon vente.
    pub fn smart(&self) -> ActionResult {
        // Un seul recalage du repère (dans `guarded`), puis lecture du panneau.
        self.guarded(|| {
            if self.config().smart_f1 && self.game.detect_panel(&self.config()) == Some("relist") {
                self.relist_one(false)
            } else {
                self.sell_inner(false, false, None)
            }
        })
    }

    fn guarded(&self, f: impl FnOnce() -> crate::Result<ActionResult>) -> ActionResult {
        let Some(_g) = self.try_busy() else {
            return ActionResult::new(None, Level::Warn, "Lecture déjà en cours, ignoré.");
        };
        self.reanchor();
        match f() {
            Ok(r) => r,
            Err(e) => ActionResult::new(None, Level::Error, format!("Erreur: {e}")).hint("Erreur"),
        }
    }

    pub fn relist(&self) -> ActionResult {
        self.guarded(|| self.relist_one(false))
    }

    pub fn relist_all(&self) -> ActionResult {
        self.guarded(|| self.relist_all_inner())
    }

    pub fn sell(&self, optimize: bool) -> ActionResult {
        self.guarded(|| self.sell_inner(optimize, false, None))
    }

    pub fn sell_all(&self) -> ActionResult {
        self.guarded(|| self.sell_all_inner())
    }

    // ---------------------------------------------------------------- mes ventes (F3)

    fn relist_one(&self, auto: bool) -> crate::Result<ActionResult> {
        *self.row_ctx.lock_safe() = RowCtx::default();
        let mut res = self.relist_row(auto)?;
        let ctx = self.row_ctx.lock_safe();
        res.old_price = ctx.old;
        res.item_img = ctx.img.clone();
        Ok(res)
    }

    fn relist_row(&self, auto: bool) -> crate::Result<ActionResult> {
        let cfg = self.config();
        let ocr = &self.game.ocr;
        let tag = "MAJ";
        let mut t0 = Instant::now();
        if cfg.table_region.is_none() || cfg.qty_region.is_none() {
            return Ok(ActionResult::new(None, Level::Error, format!("[{tag}] Tableau et quantité à calibrer d'abord."))
                .hint("Calibration manquante"));
        }
        if mine_regions(&cfg).is_empty() {
            return Ok(ActionResult::new(
                None,
                Level::Error,
                format!("[{tag}] Champ « Prix du lot » non calibré ({}).", cfg.hotkeys["calibrate_field"]),
            )
            .hint("Prix du lot à calibrer"));
        }
        // Juste après un clic, quantité ou tableau peuvent être encore illisibles.
        let mut sr = ScreenRead::default();
        for attempt in 0..RELIST_READ_TRIES {
            sr = self.read_screen(&cfg, true)?;
            if sr.selected.is_some_and(|s| sr.prices.contains_key(&s)) {
                break;
            }
            if attempt + 1 < RELIST_READ_TRIES {
                sleep(secs(0.12));
            }
        }
        let name_img = self.grab_name(&cfg); // avant « Modifier » : le panneau se vide ensuite
        let key = item_key(name_img.as_ref());
        {
            let mut ctx = self.row_ctx.lock_safe();
            ctx.img = name_img;
            ctx.key = key.clone();
        }
        let mut mine = match &sr.mine_r {
            Some(m) if m.value.is_some() && m.confidence >= MINE_SURE => m.clone(),
            m => surer(m.as_ref(), Some(&ocr.read_mine_default(&cfg)?)),
        };
        let _ = self.tick("lecture", t0);
        let Some(lot) = sr.selected else {
            return Ok(ActionResult::new(None, Level::Error, format!("[{tag}] Quantité illisible (lu : {:?}).", sr.selected_raw))
                .screen(&sr)
                .hint("Quantité illisible"));
        };
        let Some(mine_v) = mine.value else {
            return Ok(ActionResult::new(
                Some(lot),
                Level::Error,
                format!("[{tag}] Prix actuel illisible (zone {}).", cfg.hotkeys["calibrate_mine"]),
            )
            .screen(&sr)
            .hint("Prix actuel illisible"));
        };
        let Some(top) = sr.prices.get(&lot).filter(|t| t.value.is_some()).cloned() else {
            return Ok(ActionResult::new(Some(lot), Level::Error, format!("[{tag}] Lot {lot} : aucun prix lu dans le tableau."))
                .screen(&sr)
                .hint("Aucun prix lu"));
        };
        let top_v = top.value.unwrap();
        let mut mine_v = mine_v;
        if top_v < mine_v {
            // Une modification va suivre : « ton prix » relu deux autres fois, vote à la majorité.
            let (voted, detail) = vote_mine(&mine, &ocr.mine_second_opinions(&cfg)?, cfg.min_confidence);
            let Some(voted) = voted else {
                return Ok(ActionResult::new(
                    Some(lot),
                    Level::Warn,
                    format!("[{tag}] Lot {lot} | prix actuel douteux (lectures : {detail}), ligne passée"),
                )
                .screen(&sr)
                .hint("Prix actuel douteux"));
            };
            if voted != mine_v {
                eprintln!("[Champ] Prix actuel relu : {voted} (lecture rapide {mine_v} ; lectures : {detail}).");
                if cfg.fast_digits {
                    if let Some(img) = ocr.mine_field_image(&cfg, 4)? {
                        ocr.digits.lock_safe().correct(&img, &voted.to_string());
                    }
                }
                mine = Reading::new(Some(voted), mine.confidence.max(cfg.min_confidence));
                mine_v = voted;
            }
        }
        let head = format!("[{tag}] Lot {lot} | prix actuel {mine_v} | moins cher {top_v}");
        self.row_ctx.lock_safe().old = Some(mine_v);
        if key.is_some() && mine.confidence >= cfg.min_confidence {
            self.my_prices.add(key.as_deref(), lot, Some(mine_v), true, None); // une de tes ventes est à ce prix
        }
        if top_v >= mine_v {
            let msg = if top_v == mine_v { "déjà le moins cher" } else { "le prix actuel est déjà plus bas" };
            self.log("observe", Some(lot), Some(lot), Some(&top), Some(mine_v), "cheapest", &cfg);
            return Ok(ActionResult::new(Some(lot), Level::Ok, format!("{head} | {msg}, rien à faire"))
                .screen(&sr)
                .price(Some(mine_v))
                .hint("Déjà le moins cher"));
        }
        let own = self.my_prices.has(key.as_deref(), lot, Some(top_v), cfg.own_price_ttl);
        let mut new_p = if own {
            top_v
        } else {
            compute_price(Some(top_v), &cfg.undercut_mode, cfg.undercut_value, &cfg.rounding, cfg.min_price).unwrap()
        };
        // ---- plancher : un concurrent qui brade ne fait pas baisser sous FLOOR_RATIO × prix moyen
        let fp = if cfg.floor_mode != "stop" { floor_price(lot, sr.avg, cfg.floor_ratio) } else { None };
        let floored = fp.is_some_and(|f| new_p < f);
        if floored {
            let fp = fp.unwrap();
            if cfg.floor_mode == "keep" {
                self.log("observe", Some(lot), Some(lot), Some(&top), Some(mine_v), "floor_keep", &cfg);
                return Ok(ActionResult::new(
                    Some(lot),
                    Level::Ok,
                    format!("{head} | sous le plancher ({fp}) : prix actuel conservé, rien à faire"),
                )
                .screen(&sr)
                .price(Some(mine_v))
                .hint("Plancher : prix gardé")
                .floored(Some(top_v)));
            }
            new_p = fp;
            if mine_v <= new_p {
                self.log("observe", Some(lot), Some(lot), Some(&top), Some(mine_v), "at_floor", &cfg);
                return Ok(ActionResult::new(Some(lot), Level::Ok, format!("{head} | déjà au plancher ({fp}), rien à faire"))
                    .screen(&sr)
                    .price(Some(mine_v))
                    .hint("Déjà au plancher")
                    .floored(Some(top_v)));
            }
        }
        let mut problems: Vec<String> = Vec::new();
        for (name, r) in [("tableau", &top), ("prix actuel", &mine)] {
            if r.confidence < cfg.min_confidence {
                problems.push(format!("confiance OCR {name} {} < {}", fmt0(r.confidence), fmt0(cfg.min_confidence)));
            }
        }
        if let Some(i) = check_coherence(lot, &sr.values(), cfg.max_ratio) {
            problems.push(i);
        }
        let unit = new_p as f64 / lot as f64;
        if let Some(avg) = sr.avg.filter(|_| cfg.floor_mode == "stop" && cfg.min_avg_ratio > 0.0) {
            if unit < avg as f64 * cfg.min_avg_ratio {
                problems.push(format!("{}/u < {} du prix moyen ({avg}/u)", fmt0(unit), pct0(cfg.min_avg_ratio)));
            }
        }
        if (new_p as f64) < mine_v as f64 / cfg.max_ratio {
            problems.push(format!("baisse énorme : {mine_v} -> {new_p}"));
        }
        if floored {
            problems.retain(|p| !p.starts_with("prix unitaire"));
        }
        let mut prefix = format!(
            "{head} -> {new_p}{}{}",
            if own { " (aligné sur l'autre vente en cours)" } else { "" },
            if floored { format!(" (plancher {} du prix moyen {})", pct0(cfg.floor_ratio), opt(sr.avg)) } else { String::new() }
        );
        if !problems.is_empty() && cfg.relist_force_suspect && !problems.iter().any(|p| p.starts_with("confiance OCR")) {
            // Seuls les doutes sur le PRIX sont levés, et seulement si une 2e lecture
            // indépendante redonne exactement le même prix.
            let sr2 = ocr.table_second_read(&cfg, sr.engine)?;
            let top2 = sr2.prices.get(&lot);
            if sr2.selected == Some(lot) && top2.is_some_and(|t| t.value == Some(top_v)) {
                prefix += &format!(" [suspect accepté : {}]", problems.join("; "));
                problems.clear();
            } else {
                problems.push(format!("2e lecture différente ({})", top2.map_or("?".into(), |t| opt(t.value))));
            }
        }
        let t_now = now();
        let forced = !auto && self.pending.lock_safe().is_some_and(|(l, p, t)| (l, p) == (-lot, new_p) && t_now - t <= cfg.confirm_window);
        if !problems.is_empty() && !forced {
            *self.pending.lock_safe() = Some((-lot, new_p, t_now)); // lot négatif : pas F1
            let copy = self.game.input_price(new_p, &cfg, false, false)?;
            self.log("read", Some(lot), Some(lot), Some(&top), Some(new_p), "relist_suspect", &cfg);
            let more =
                if auto { String::new() } else { format!(" Appuyer à nouveau dans les {} s pour forcer.", fmt0(cfg.confirm_window)) };
            return Ok(ActionResult::new(
                Some(lot),
                Level::Warn,
                format!("{prefix} | SUSPECT ({}). {}{more}", problems.join("; "), copy.copy_note()),
            )
            .screen(&sr)
            .price(Some(new_p))
            .hint("Suspect")
            .outcome(Outcome::Suspect));
        }
        *self.pending.lock_safe() = None;
        t0 = Instant::now();
        self.game.input_price(new_p, &cfg, true, false)?;
        sleep(secs(0.06));
        let check0 = if self.game.can_verify(&cfg) { Some(self.game.field_check(&cfg, new_p, crate::game::FIELD_TRIES)?) } else { None };
        t0 = self.tick("saisie", t0);
        if let Some((false, got)) = check0 {
            self.log("relist", Some(lot), Some(lot), Some(&top), Some(new_p), "not_validated", &cfg);
            return Ok(ActionResult::new(
                Some(lot),
                Level::Warn,
                format!("{prefix} | collé mais PAS modifié : le champ affiche {} au lieu de {new_p}", opt(got)),
            )
            .screen(&sr)
            .price(Some(new_p))
            .hint("Prix collé incorrect"));
        }
        let mine_box = mine_regions(&cfg)[0];
        let before = ocr.grab(mine_box)?;
        self.game.press_modify(&cfg);
        self.my_prices.add(key.as_deref(), lot, Some(new_p), false, None); // sûr une fois confirmé
        ocr.wait_change(Some(mine_box), Some(&before), cfg.relist_delay, 0.05);
        // Après « Modifier », le jeu désélectionne la vente : panneau vide = modification acceptée.
        *self.dialog.lock_safe() = None;
        let mut check = self.await_new_price(&cfg, Some(mine_v), Some(new_p))?;
        if self.dialog_state().is_none() && check.value.is_some() {
            self.confirm_dialog(&cfg); // panneau pas vidé : fenêtre apparue entre-temps ?
        }
        if self.dialog_state() == Some(Dialog::Open) {
            self.log("relist", Some(lot), Some(lot), Some(&top), Some(new_p), "unconfirmed", &cfg);
            return Ok(ActionResult::new(
                Some(lot),
                Level::Warn,
                format!("{prefix} | fenêtre « Confirmer la mise en vente » toujours ouverte après Entrée : validation manuelle nécessaire"),
            )
            .screen(&sr)
            .price(Some(new_p))
            .hint("Confirmation bloquée")
            .outcome(Outcome::Unconfirmed));
        }
        let mut confirmed = if self.dialog_state() == Some(Dialog::Ok) { " (confirmation validée)" } else { "" };
        if self.dialog_state().is_none() && check.value.is_some() && check.confidence >= cfg.min_confidence && cfg.relist_confirm_enter {
            // Panneau pas vidé : souvent la fenêtre de confirmation du changement de prix.
            let before = ocr.grab(mine_box)?;
            self.game.press_enter();
            ocr.wait_change(Some(mine_box), Some(&before), cfg.relist_delay, 0.05);
            check = self.await_new_price(&cfg, Some(mine_v), None)?;
            confirmed = if self.dialog_state().is_none() { " (Entrée de secours)" } else { " (confirmation validée)" };
        }
        self.tick("validation", t0);
        let status = if forced { "forced" } else { "modified" };
        let done_msg = format!("{prefix} | modifié{}{confirmed}", if forced { " (forcé)" } else { "" });
        if check.value.is_none() || check.confidence < cfg.min_confidence {
            self.my_prices.add(key.as_deref(), lot, Some(new_p), true, Some(mine_v));
            self.log("relist", Some(lot), Some(lot), Some(&top), Some(new_p), status, &cfg);
            return Ok(ActionResult::new(Some(lot), Level::Ok, done_msg)
                .screen(&sr)
                .price(Some(new_p))
                .hint(format!("Modifié : {new_p}"))
                .outcome(Outcome::Modified));
        }
        if check.value != Some(new_p) {
            self.log("relist", Some(lot), Some(lot), Some(&top), Some(new_p), "unconfirmed", &cfg);
            return Ok(ActionResult::new(
                Some(lot),
                Level::Warn,
                format!("{prefix} | modification NON confirmée (lu ensuite : {})", opt(check.value)),
            )
            .screen(&sr)
            .price(Some(new_p))
            .hint("Modif. non confirmée")
            .outcome(Outcome::Unconfirmed));
        }
        self.my_prices.add(key.as_deref(), lot, Some(new_p), true, Some(mine_v));
        self.log("relist", Some(lot), Some(lot), Some(&top), Some(new_p), status, &cfg);
        Ok(ActionResult::new(Some(lot), Level::Ok, done_msg)
            .screen(&sr)
            .price(Some(new_p))
            .hint(format!("Modifié : {new_p}"))
            .outcome(Outcome::Modified))
    }

    fn dialog_state(&self) -> Option<Dialog> {
        *self.dialog.lock_safe()
    }

    /// Champ « Prix du lot » après « Modifier » : tant que l'ancien (ou le nouveau) prix est
    /// lu, on relit, jusqu'à RELIST_CONFIRM_WAIT ; une fenêtre de confirmation est validée.
    fn await_new_price(&self, cfg: &Config, old: Option<i64>, new: Option<i64>) -> crate::Result<Reading> {
        let mut check = self.game.ocr.read_mine_default(cfg)?;
        let mut end = Instant::now() + secs(RELIST_CONFIRM_WAIT);
        let shown: Vec<i64> = [old, new].into_iter().flatten().collect();
        while check.value.is_some_and(|v| shown.contains(&v))
            && check.confidence >= cfg.min_confidence
            && Instant::now() < end
            && self.dialog_state() != Some(Dialog::Open)
        {
            if self.confirm_dialog(cfg).is_some() {
                end = Instant::now() + secs(RELIST_CONFIRM_WAIT);
            } else {
                sleep(secs(0.1));
            }
            check = self.game.ocr.read_mine_default(cfg)?;
        }
        Ok(check)
    }

    /// Fenêtre « Confirmer la mise en vente » ouverte -> Entrée (deux essais).
    fn confirm_dialog(&self, cfg: &Config) -> Option<Dialog> {
        if !cfg.relist_confirm_enter || self.game.find_confirm_dialog(cfg, None).is_none() {
            return None;
        }
        for _ in 0..2 {
            self.game.press_enter();
            let end = Instant::now() + secs(CONFIRM_CLOSE_WAIT);
            while Instant::now() < end {
                sleep(secs(0.1));
                if self.game.find_confirm_dialog(cfg, None).is_none() {
                    *self.dialog.lock_safe() = Some(Dialog::Ok);
                    return Some(Dialog::Ok);
                }
            }
        }
        *self.dialog.lock_safe() = Some(Dialog::Open);
        Some(Dialog::Open)
    }

    // ---------------------------------------------------------------- Ctrl+F3

    /// Lignes à cliquer : détectées à l'écran si possible, sinon calculées.
    fn page_rows(&self, cfg: &Config, shift: i64, base: i32) -> Vec<(i32, i64)> {
        let (x0, y0) = point(&cfg.relist_row).unwrap();
        let step = cfg.relist_step as i32;
        let top = y0 - step / 2 - step / 3;
        let ys = self
            .game
            .ocr
            .grab((x0 - 60, top, 240, step * cfg.relist_rows as i32 + 2 * (step / 3)))
            .map(|s| detect_rows(&s, top, step))
            .unwrap_or_default();
        if ys.len() >= 2 && ys.windows(2).all(|w| ((w[1] - w[0]) - step).abs() as f64 <= 0.25 * step as f64) {
            return ys
                .iter()
                .map(|&y| (y, ((y - base) as f64 + shift as f64) / step as f64))
                .map(|(y, g)| (y, g.round_ties_even() as i64))
                .collect();
        }
        self.visible_rows(cfg, shift + (y0 - base) as i64)
    }

    /// Lignes cliquables après un défilement de `shift` px depuis le haut.
    fn visible_rows(&self, cfg: &Config, shift: i64) -> Vec<(i32, i64)> {
        let (_, y0) = point(&cfg.relist_row).unwrap();
        let step = cfg.relist_step;
        let offset = shift.rem_euclid(step);
        let mut y = (y0 as i64 - offset) as f64;
        if offset as f64 > 0.35 * step as f64 {
            y += step as f64;
        }
        // En bas de la liste, la dernière ligne est laissée ~0,32 ligne plus bas.
        let y_max = y0 as f64 + (cfg.relist_rows - 1) as f64 * step as f64 + 0.4 * step as f64;
        let mut rows = Vec::new();
        while y <= y_max {
            rows.push((y as i32, ((y - y0 as f64 + shift as f64) / step as f64).round_ties_even() as i64));
            y += step as f64;
        }
        rows
    }

    /// Molette cran par cran en MESURANT le déplacement réel, jusqu'à `target` px.
    fn scroll_page(&self, cfg: &Config, bx: Region, target: i64) -> (i64, Option<String>) {
        let ocr = &self.game.ocr;
        let (x0, y0) = point(&cfg.relist_row).unwrap();
        let anchor = (x0, y0 + cfg.relist_step as i32);
        let step = cfg.relist_step as usize;
        let Ok(mut prev) = ocr.grab(bx) else { return (0, Some("capture impossible".into())) };
        let (mut total, mut zeros, mut per_notch, mut notches): (i64, usize, Option<f64>, i64) = (0, 0, None, 0);
        let max_jump = 5.0 * cfg.relist_step as f64;
        while notches < cfg.relist_scroll_max {
            let mut n: i64 = 1;
            if let Some(p) = per_notch {
                n = 1.max((((target - total) as f64 / p).floor() as i64).min((max_jump / p).floor() as i64));
            }
            self.game.scroll_at(anchor, n as i32);
            notches += n;
            sleep(secs(0.12));
            let Ok(img) = ocr.grab(bx) else { break };
            let Some(d) = measure_shift(&prev, &img, step, per_notch.map(|p| p * n as f64)) else {
                return (total, Some("défilement non suivi (liste méconnaissable entre deux crans)".into()));
            };
            prev = img;
            if d == 0 {
                zeros += 1;
                if zeros >= SCROLL_ZEROS {
                    break;
                }
                sleep(secs(SCROLL_RETRY_WAIT));
                if let Ok(p) = ocr.grab(bx) {
                    prev = p;
                }
                continue;
            }
            zeros = 0;
            total += d;
            per_notch = per_notch.or(Some(d as f64 / n as f64));
            if total >= target {
                break;
            }
        }
        ocr.wait_still(bx, cfg.relist_delay, 0.05);
        let Ok(img) = ocr.grab(bx) else { return (total, None) };
        match measure_shift(&prev, &img, step, None) {
            Some(d) => (total + d, None),
            None => (total, Some("défilement non suivi (animation)".into())),
        }
    }

    /// Ventes restant à voir d'après le compteur (0 si inconnu ou presque fini).
    fn rows_left(&self, cfg: &Config, seen: i64, total: Option<i64>) -> i64 {
        let total = total.or_else(|| self.game.ocr.read_counter(cfg).ok().flatten().map(|c| c.0));
        let Some(total) = total.filter(|&t| t != 0) else { return 0 };
        let left = total - (seen + 1);
        if left > 2 {
            left
        } else {
            0
        }
    }

    fn report(&self, p: LoopProgress) {
        if let Some(cb) = self.on_loop_progress.lock_safe().as_ref() {
            cb(&p);
        }
    }

    /// Parcourt la liste « mes ventes » : clic sur chaque ligne visible, mise à jour, puis
    /// défilement mesuré et lignes suivantes.
    fn relist_all_inner(&self) -> crate::Result<ActionResult> {
        let cfg = self.config();
        let ocr = self.game.ocr.clone();
        if !cfg.relist_auto {
            return Ok(ActionResult::new(
                None,
                Level::Warn,
                format!(
                    "[MAJ] Mode boucle désactivé (interrupteur « toute la liste » ou RELIST_AUTO). Utiliser {} ligne par ligne.",
                    cfg.hotkeys["relist"]
                ),
            )
            .hint("Boucle désactivée"));
        }
        let Some((x0, y0)) = point(&cfg.relist_row).filter(|_| cfg.relist_step > 0) else {
            return Ok(ActionResult::new(
                None,
                Level::Error,
                format!("[MAJ] Lignes non calibrées ({} ×2).", cfg.hotkeys["calibrate_rows"]),
            )
            .hint("Lignes à calibrer"));
        };
        let step = cfg.relist_step as i32;
        let bx = (x0 - 80, y0 - step / 2, 260, step * cfg.relist_rows as i32);
        let back = self.game.mouse_position();
        let (mut done, mut changed, mut same, mut pages, mut shift, mut skipped) = (0usize, 0usize, 0usize, 0usize, 0i64, 0usize);
        let mut seen: i64 = -1;
        let first = self.page_rows(&cfg, 0, y0);
        let base = first.first().map_or(y0, |r| r.0);
        let rows0 = self.page_rows(&cfg, 0, base);
        let (mx, my) = back;
        let mut start_note = String::new();
        if let (Some(f), Some(l)) = (rows0.first(), rows0.last()) {
            if x0 - 150 <= mx && mx <= x0 + 420 && f.0 - step / 2 <= my && my <= l.0 + step / 2 {
                let (_, g_s) = *rows0.iter().min_by_key(|r| (r.0 - my).abs()).unwrap();
                seen = g_s - 1;
                start_note = ", départ ligne sous la souris".into();
            }
        }
        let mut last_click: Option<Point> = None;
        let mut page_last_y: Option<i32> = None;
        let mut swept = false;
        let mut ok_rows: Vec<Bgr> = Vec::new();
        let mut bad: Vec<String> = Vec::new();
        let mut fails = 0;
        /// (ligne, lot, ancien prix, nouveau prix) de la dernière modification.
        type RowMod = (i64, Option<i64>, Option<i64>, Option<i64>);
        let mut last_mod: Option<RowMod> = None;
        let mine_box = mine_regions(&cfg).first().copied();
        let stats0 = (ocr.stats(OcrEngine::Digits), ocr.stats(OcrEngine::Tesseract));
        let mut changes: Vec<RowChange> = Vec::new();
        self.timing.lock_safe().clear();
        let t_start = Instant::now();
        let mut stop = "fin de la liste".to_string();
        self.stop_requested.store(false, Ordering::Relaxed);
        let mut total: Option<i64> = None;
        // Liste déjà défilée au départ : le compteur ne dit rien de ce qui reste.
        let from_top = self.game.scrollbar_at_top(&cfg) != Some(false);
        if !from_top {
            start_note += ", liste déjà défilée au départ";
        }
        let mut listed: HashSet<(String, i64, i64)> = HashSet::new();
        let mut listed_ok = from_top && seen < 0;
        if cfg.count_region.is_some() && from_top && self.on_loop_progress.lock_safe().is_some() {
            total = ocr.read_counter(&cfg).ok().flatten().map(|c| c.0);
        }
        let outcome: Result<(), Stop> = (|| {
            loop {
                let mut restart = true;
                let mut rows: Vec<(i32, i64)> = Vec::new();
                while restart {
                    restart = false;
                    rows = self.page_rows(&cfg, shift, base);
                    for &(y, g) in &rows {
                        if g <= seen {
                            continue;
                        }
                        if self.is_paused() || self.is_stopped() {
                            stop = if self.is_paused() { "pause".into() } else { "arrêt demandé".into() };
                            return Err(Stop);
                        }
                        self.report(LoopProgress {
                            row: Some(g as usize + 1),
                            done: done + skipped,
                            changed,
                            bad: bad.len(),
                            total,
                            finished: false,
                        });
                        if done as i64 >= cfg.relist_max {
                            stop = format!("limite {} lignes", cfg.relist_max);
                            return Err(Stop);
                        }
                        // Ligne identique à une ligne déjà au bon prix : pas de clic ni de lecture.
                        let row_img = ocr.grab((x0 - 90, y - step / 2 + 4, 430, step - 8)).unwrap_or_else(|_| Bgr::new(0, 0));
                        if ok_rows.iter().any(|r| same_row(&row_img, r)) {
                            same += 1;
                            skipped += 1;
                            seen = seen.max(g);
                            page_last_y = Some(y);
                            continue;
                        }
                        let t0 = Instant::now();
                        let before = mine_box.and_then(|b| ocr.grab(b).ok());
                        self.game.click_at((x0, y));
                        last_click = Some((x0, y));
                        page_last_y = Some(y);
                        ocr.wait_change(mine_box, before.as_ref(), cfg.relist_delay, 0.05);
                        self.tick("clic", t0);
                        let mut res =
                            self.relist_one(true).unwrap_or_else(|e| ActionResult::new(None, Level::Error, format!("Erreur: {e}")));
                        let blocked = res.outcome == Outcome::Unconfirmed;
                        if res.level != Level::Ok && !blocked {
                            sleep(secs(0.15)); // lecture douteuse : on relit une fois
                            res = self.relist_one(true).unwrap_or_else(|e| ActionResult::new(None, Level::Error, format!("Erreur: {e}")));
                        }
                        done += 1;
                        listed_ok = listed_ok && self.note_listed(&mut listed, &res);
                        if let Some(cb) = self.progress.lock_safe().as_ref() {
                            cb(&res);
                        }
                        if res.level != Level::Ok {
                            if res.outcome == Outcome::Unconfirmed {
                                stop = format!("ligne {} : {}", g + 1, res.message); // sécurité : arrêt
                                return Err(Stop);
                            }
                            bad.push(format!("ligne {} : {}", g + 1, res.message));
                            let note = if res.hint.is_empty() { format!("{:?}", res.level).to_lowercase() } else { res.hint.clone() };
                            changes.push(RowChange {
                                row: g as usize + 1,
                                lot: res.lot,
                                old: res.old_price,
                                new: res.new_price,
                                modified: false,
                                note,
                                img: res.item_img.clone(),
                            });
                            // prix SUSPECT : décision voulue, pas un souci de lecture.
                            if res.outcome != Outcome::Suspect {
                                fails += 1;
                            }
                            seen = seen.max(g);
                            if fails >= 3 {
                                stop = format!("3 lignes douteuses de suite (calibration ?) : {}", res.message);
                                return Err(Stop);
                            }
                            continue;
                        }
                        fails = 0;
                        let m = (g, res.lot, res.old_price, res.new_price);
                        let modified = res.outcome == Outcome::Modified;
                        if modified && Some(m) == last_mod {
                            // Même ligne, même modification qu'à l'instant : sans effet.
                            bad.push(format!("ligne {} : modification répétée sans effet : {}", g + 1, res.message));
                            changes.push(RowChange {
                                row: g as usize + 1,
                                lot: res.lot,
                                old: res.old_price,
                                new: res.new_price,
                                modified: false,
                                note: "Modif. sans effet".into(),
                                img: res.item_img.clone(),
                            });
                            last_mod = None;
                            listed_ok = false;
                            seen = seen.max(g);
                            continue;
                        }
                        if modified {
                            last_mod = Some(m);
                            // La ligne modifiée change de place : on reprend À CETTE POSITION.
                            changed += 1;
                            changes.push(RowChange {
                                row: g as usize + 1,
                                lot: res.lot,
                                old: res.old_price,
                                new: res.new_price,
                                modified: true,
                                note: String::new(),
                                img: res.item_img.clone(),
                            });
                            seen = g - 1;
                            restart = true;
                            break;
                        }
                        same += 1;
                        seen = seen.max(g);
                        if ok_rows.len() < 200 {
                            ok_rows.push(row_img);
                        }
                    }
                }
                // Défilement d'une demi-page et relecture de la dernière ligne traitée.
                let target = (step as i64).max(((rows.len() as f64 * cfg.relist_scroll_page) as i64) * step as i64);
                let t0 = Instant::now();
                let (mut moved, err) = self.scroll_page(&cfg, bx, target);
                self.tick("défilement", t0);
                if let Some(e) = err {
                    stop = e;
                    return Ok(());
                }
                if moved <= 0 {
                    // La liste ne bouge plus : en bas… sauf si le compteur dit qu'il reste des
                    // ventes. La barre de défilement (si visible) tranche.
                    let at_bottom = self.game.scrollbar_at_bottom(&cfg);
                    let mut left = if at_bottom == Some(true) || !from_top { 0 } else { self.rows_left(&cfg, seen, total) };
                    if at_bottom == Some(false) && left == 0 {
                        left = -1;
                    }
                    if left != 0 {
                        sleep(secs(0.5));
                        let t0 = Instant::now();
                        let (m2, err) = self.scroll_page(&cfg, bx, target);
                        moved = m2;
                        self.tick("défilement", t0);
                        if let Some(e) = err {
                            stop = e;
                            return Ok(());
                        }
                    }
                    if moved <= 0 && left != 0 && self.game.scrollbar_at_bottom(&cfg) == Some(true) {
                        left = 0;
                    }
                    if moved <= 0 {
                        if left != 0 {
                            let more = if left > 0 {
                                format!("encore ~{left} vente(s) après la dernière ligne vue")
                            } else {
                                "la barre de défilement n'est pas en bas".into()
                            };
                            stop = format!(
                                "défilement bloqué : la liste ne descend plus, {more}. relancer Ctrl+F3 avec la souris sur la dernière ligne traitée"
                            );
                            return Ok(());
                        }
                        // Vraie fin : lignes SOUS la dernière traitée = pas encore traitées.
                        if swept {
                            return Ok(());
                        }
                        swept = true;
                        let r = page_last_y.unwrap_or(i32::MIN / 2);
                        let below: Vec<i64> =
                            self.page_rows(&cfg, shift, base).into_iter().filter(|(y, _)| *y > r + step / 2).map(|(_, g)| g).collect();
                        if below.is_empty() {
                            return Ok(());
                        }
                        eprintln!("[MAJ TOUT] Fin de la liste : {} ligne(s) sous la dernière traitée, revue(s).", below.len());
                        seen = below.iter().min().unwrap() - 1;
                        continue;
                    }
                }
                shift += moved;
                page_last_y = None;
                seen -= 1;
                pages += 1;
            }
        })();
        let _ = outcome;
        self.report(LoopProgress { row: None, done: done + skipped, changed, bad: bad.len(), total, finished: true });
        // Arrêt en cours de route : souris laissée sur la dernière ligne traitée (reprise).
        match (stop == "fin de la liste", last_click) {
            (false, Some(p)) => self.game.move_to(p),
            _ => self.game.move_to(back),
        }
        if stop == "fin de la liste" && listed_ok && !listed.is_empty() {
            let n = self.my_prices.keep_only(&listed);
            if n > 0 {
                eprintln!("[MAJ TOUT] {n} prix de ventes terminées oubliés (plus dans la liste).");
            }
        }
        let level = if stop == "fin de la liste" && bad.is_empty() { Level::Ok } else { Level::Warn };
        let fast_n = ocr.stats(OcrEngine::Digits) - stats0.0;
        let tess_n = ocr.stats(OcrEngine::Tesseract) - stats0.1;
        let mut detail = if fast_n + tess_n > 0 { format!(" | lecture rapide {fast_n}/{}", fast_n + tess_n) } else { String::new() };
        let secs_total = t_start.elapsed().as_secs_f64();
        detail += &format!(" | {}", timing_text(secs_total, done, &self.timing.lock_safe()));
        if !bad.is_empty() {
            detail += &format!(
                " | {} ligne(s) douteuse(s) NON modifiée(s), à faire avec F3 : {}",
                bad.len(),
                bad.iter().take(5).cloned().collect::<Vec<_>>().join(" / ")
            );
        }
        let complete = stop == "fin de la liste";
        let summary = Summary {
            seen: done + skipped,
            changed,
            same,
            bad: bad.len(),
            stop: stop.clone(),
            complete,
            seconds: (secs_total * 10.0).round() / 10.0,
        };
        let mut r = ActionResult::new(
            None,
            level,
            format!(
                "[MAJ TOUT] {} lignes vues ({} pages, {skipped} identiques sautées{start_note}) : {changed} modifiées, {same} déjà au bon prix | arrêt : {stop}{detail}",
                done + skipped,
                pages + 1
            ),
        )
        .hint(format!("{changed} modifiées"));
        r.changes = changes;
        r.summary = Some(summary);
        Ok(r)
    }

    /// Note la vente de cette ligne (clé, lot, prix actuel). Faux si on ne le sait pas.
    fn note_listed(&self, listed: &mut HashSet<(String, i64, i64)>, res: &ActionResult) -> bool {
        let key = self.row_ctx.lock_safe().key.clone();
        let modified = res.outcome == Outcome::Modified;
        let price = if modified { res.new_price } else { res.old_price };
        match (key, res.lot, price) {
            (Some(k), Some(l), Some(p)) => {
                listed.insert((k, l, p));
                true
            }
            _ => false,
        }
    }

    // ---------------------------------------------------------------- vente (F1 / F2)

    fn sell_all_inner(&self) -> crate::Result<ActionResult> {
        let cfg = self.config();
        let ocr = self.game.ocr.clone();
        let check = cfg.verify_count && cfg.count_region.is_some();
        let base = if check { ocr.read_counter(&cfg)? } else { None };
        if let Some((n, mx)) = base.filter(|b| b.0 >= b.1) {
            return Ok(ActionResult::new(None, Level::Error, format!("[TOUT] Plus de place : {n}/{mx} lots en vente.")).hint("HDV plein"));
        }
        self.stop_requested.store(false, Ordering::Relaxed);
        let watch: Vec<Region> = [&cfg.count_region, &cfg.qty_region, &cfg.table_region].into_iter().filter_map(region).collect();
        let snap = || watch.iter().map(|r| ocr.grab(*r).unwrap_or_else(|_| Bgr::new(0, 0))).collect::<Vec<_>>();
        let mut before = snap();
        let first = self.sell_inner(false, true, None)?;
        if first.outcome != Outcome::Listed {
            return Ok(first); // lecture suspecte / erreur : on ne boucle pas
        }
        let (mut lot, mut price, mut dumper) = (first.lot.unwrap(), first.new_price.unwrap(), first.floored_top);
        let mut segments: Vec<(i64, i64, usize)> = vec![(lot, price, 1)];
        let (mut n, mut stop) = (1usize, "limite atteinte".to_string());
        let mut sr = first.screen.clone();
        let (mut unverified, mut unconfirmed) = (false, false);
        loop {
            ocr.wait_any_change(&watch, &before, cfg.sell_all_delay, 0.08);
            if let Some(b) = base {
                let (err, full) = self.check_counter(&cfg, b, n);
                if let Some(e) = err {
                    stop = e;
                    unconfirmed = true;
                    break;
                }
                if full {
                    stop = format!("plus de place ({}/{} lots)", b.0 + n as i64, b.1);
                    break;
                }
            } else if check {
                unverified = true;
            }
            if n as i64 >= cfg.sell_all_max {
                break;
            }
            if self.is_paused() || self.is_stopped() {
                stop = if self.is_paused() { "pause".into() } else { "arrêt demandé".into() };
                break;
            }
            sr = self.read_screen(&cfg, false)?;
            let Some(sel) = sr.selected else {
                stop = "stock épuisé".into();
                break;
            };
            let top = sr.prices.get(&lot);
            if top.is_none_or(|t| t.value != Some(price) && (t.value.is_none() || t.value != dumper)) {
                // ta dernière vente n'est plus en tête de son lot : autre objet ou concurrent
                stop = format!("prix en tête du lot {lot} : {} ≠ {price}", top.map_or("?".into(), |t| opt(t.value)));
                break;
            }
            if sel == lot {
                before = snap();
                if !self.game.press_validate(&cfg, Some(price))? {
                    stop = format!("le champ « Prix du lot » n'affiche plus {price} : pas validé");
                    break;
                }
                let key = item_key(self.grab_name(&cfg).as_ref());
                self.my_prices.add(key.as_deref(), lot, Some(price), true, None);
                self.log("sell", Some(lot), Some(sel), top, Some(price), "sell_all", &cfg);
                segments.last_mut().unwrap().2 += 1;
                n += 1;
                continue;
            }
            if sel > lot {
                stop = format!("quantité passée à {sel}"); // jamais vers un lot plus grand
                break;
            }
            // Quantité plus petite : nouveau prix, mêmes garde-fous.
            before = snap();
            let res = self.sell_inner(false, true, Some(sr.clone()))?;
            if res.outcome != Outcome::Listed {
                stop = format!("lot {sel} non vendu ({})", res.message);
                break;
            }
            (lot, price, dumper) = (res.lot.unwrap(), res.new_price.unwrap(), res.floored_top);
            segments.push((lot, price, 1));
            n += 1;
        }
        let mut detail = segments.iter().map(|(l, p, c)| format!("{c}×{l} à {p}")).collect::<Vec<_>>().join(" + ");
        if let Some(b) = base {
            if !unconfirmed {
                detail += &format!(" | compteur {}→{} ✓", b.0, b.0 + n as i64);
            }
        } else if unverified {
            detail += " | compteur illisible, ventes non vérifiées";
        }
        let (level, outcome) = if unconfirmed { (Level::Warn, Outcome::Unconfirmed) } else { (Level::Ok, Outcome::Listed) };
        Ok(ActionResult::new(Some(lot), level, format!("[TOUT] {detail} | arrêt : {stop}"))
            .screen(&sr)
            .price(Some(price))
            .hint(format!("{n} lot{} mis en vente", if n > 1 { "s" } else { "" }))
            .outcome(outcome))
    }

    /// Après n ventes, le compteur doit valoir EXACTEMENT base + n. Retourne (erreur, plein).
    fn check_counter(&self, cfg: &Config, base: (i64, i64), n: usize) -> (Option<String>, bool) {
        let expected = base.0 + n as i64;
        let mut c = None;
        for attempt in 0..2 {
            c = self.game.ocr.read_counter(cfg).ok().flatten();
            if let Some((v, mx)) = c {
                if v == expected && mx == base.1 {
                    return (None, v >= mx);
                }
            }
            if attempt == 0 {
                sleep(secs(0.3f64.max(cfg.sell_all_delay)));
            }
        }
        let got = c.map_or("illisible".to_string(), |(a, b)| format!("{a}/{b}"));
        (Some(format!("vente non confirmée (compteur {got}, attendu {expected}/{})", base.1)), false)
    }

    /// Lecture discrète pour le HUD : rien n'est cliqué ni tapé, aucune recalibration.
    pub fn peek(&self) -> Option<ScreenRead> {
        let cfg = self.config();
        cfg.table_region.as_ref()?;
        let _g = self.try_busy()?;
        if let Some(a) = region(&cfg.anchor_region) {
            if let Some(tpl) = load_anchor(&anchor_path(&cfg, None)) {
                if self.game.ocr.grab(a).map_or(true, |img| anchor_score(&img, &tpl) < ANCHOR_OK) {
                    return None; // HDV fermé, caché ou déplacé : on n'invente rien
                }
            }
        }
        self.read_screen(&cfg, false).ok()
    }

    /// Test de lecture (bouton « Lire ») : tableau, quantité, compteur, ton prix.
    pub fn read_only(&self) -> crate::Result<ScreenRead> {
        let _g = self.busy.lock_safe();
        self.reanchor();
        let cfg = self.config();
        let mut sr = self.read_screen(&cfg, false)?;
        sr.listed = self.game.ocr.read_counter(&cfg).ok().flatten();
        sr.mine = if mine_regions(&cfg).is_empty() { None } else { self.game.ocr.read_mine_default(&cfg)?.value };
        Ok(sr)
    }

    fn sell_inner(&self, optimize: bool, force_validate: bool, screen: Option<ScreenRead>) -> crate::Result<ActionResult> {
        let cfg = self.config();
        let tag = if optimize { "OPT" } else { "VENTE" };
        if cfg.table_region.is_none() {
            return Ok(ActionResult::new(None, Level::Error, format!("Tableau non calibré ({} ×2).", cfg.hotkeys["calibrate_table"]))
                .hint("Tableau à calibrer"));
        }
        let sr = match screen {
            Some(s) => s,
            None => self.read_screen(&cfg, false)?,
        };
        let key = item_key(self.grab_name(&cfg).as_ref());
        let prices = sr.values();
        let sel = sr.selected;

        // ---- lot visé
        let lot = if optimize {
            // Le jeu affiche par défaut le plus grand lot possible avec ton stock.
            let possible = prices.iter().filter(|(&l, _)| sel.is_none_or(|s| l <= s)).map(|(&l, &p)| (l, p)).collect();
            let Some(lot) = pick_best_lot(&possible, cfg.tie_tolerance).or(sel) else {
                return Ok(ActionResult::new(None, Level::Error, format!("[{tag}] Aucun prix lu dans le tableau."))
                    .screen(&sr)
                    .hint("Aucun prix lu"));
            };
            if let Some(s) = sel.filter(|&s| s != lot) {
                let new_p = compute_price(
                    prices.get(&lot).copied().flatten(),
                    &cfg.undercut_mode,
                    cfg.undercut_value,
                    &cfg.rounding,
                    cfg.min_price,
                );
                return Ok(ActionResult::new(
                    Some(lot),
                    Level::Warn,
                    format!("[{tag}] Meilleur lot : {lot} (quantité affichée : {s}). Sélectionner cette quantité, puis appuyer à nouveau."),
                )
                .screen(&sr)
                .price(new_p)
                .hint(format!("Quantité {lot} à sélectionner")));
            }
            lot
        } else {
            if cfg.qty_region.is_none() {
                return Ok(ActionResult::new(
                    None,
                    Level::Error,
                    format!("Zone Quantité non calibrée ({} ×2).", cfg.hotkeys["calibrate_qty"]),
                )
                .screen(&sr)
                .hint("Quantité à calibrer"));
            }
            let Some(s) = sel else {
                return Ok(ActionResult::new(None, Level::Error, format!("[{tag}] Quantité illisible (lu : {:?}).", sr.selected_raw))
                    .screen(&sr)
                    .hint("Quantité illisible"));
            };
            s
        };

        // ---- prix de référence
        let mut problems: Vec<String> = Vec::new();
        let r = match sr.prices.get(&lot).filter(|r| r.value.is_some()) {
            Some(r) => r.clone(),
            None => {
                let Some(est) = derive_price(lot, &prices) else {
                    self.log("read", Some(lot), sel, None, None, "no_price", &cfg);
                    return Ok(ActionResult::new(Some(lot), Level::Error, format!("[{tag}] Aucun prix en vente."))
                        .screen(&sr)
                        .hint("Aucun prix"));
                };
                let conf = sr.prices.values().map(|x| x.confidence).fold(f64::INFINITY, f64::min);
                problems.push(format!("personne ne vend le lot {lot}, prix estimé depuis les autres lots"));
                Reading { value: Some(est), confidence: if conf.is_finite() { conf } else { -1.0 }, raw: "estimé".into() }
            }
        };
        let rv = r.value.unwrap();
        let estimated = r.raw == "estimé";
        let own = !estimated && self.my_prices.has(key.as_deref(), lot, Some(rv), cfg.own_price_ttl);
        let mut new_p = if own {
            rv // le moins cher, c'est toi : on garde ton prix
        } else {
            compute_price(Some(rv), &cfg.undercut_mode, cfg.undercut_value, &cfg.rounding, cfg.min_price).unwrap()
        };

        // ---- garde-fous
        if r.confidence < cfg.min_confidence {
            problems.push(format!("confiance OCR {} < {}", fmt0(r.confidence), fmt0(cfg.min_confidence)));
        }
        if !estimated {
            if let Some(i) = check_coherence(lot, &prices, cfg.max_ratio) {
                problems.push(i);
            }
        }
        if sel.is_none() {
            problems.push("quantité non vérifiée".into());
        }
        let fp = if cfg.floor_mode != "stop" { floor_price(lot, sr.avg, cfg.floor_ratio) } else { None };
        let floored = fp.is_some_and(|f| new_p < f);
        if floored {
            new_p = fp.unwrap(); // concurrent qui brade : on vend au plancher
            problems.retain(|p| !p.starts_with("prix unitaire"));
        }
        let unit = new_p as f64 / lot as f64;
        if let Some(avg) = sr.avg.filter(|_| cfg.floor_mode == "stop" && cfg.min_avg_ratio > 0.0) {
            if unit < avg as f64 * cfg.min_avg_ratio {
                problems.push(format!("{}/u < {} du prix moyen ({avg}/u)", fmt0(unit), pct0(cfg.min_avg_ratio)));
            }
        }
        let prefix = format!(
            "[{tag}] Lot {lot} | Lu: {rv} -> {new_p}{}{}",
            if own { " (prix déjà en vente)" } else { "" },
            if floored { format!(" (plancher {} du prix moyen {})", pct0(cfg.floor_ratio), opt(sr.avg)) } else { String::new() }
        );
        let t_now = now();
        let forced = self.pending.lock_safe().is_some_and(|(l, p, t)| (l, p) == (lot, new_p) && t_now - t <= cfg.confirm_window);
        if !problems.is_empty() && !forced {
            *self.pending.lock_safe() = Some((lot, new_p, t_now));
            let copy = self.game.input_price(new_p, &cfg, false, false)?;
            self.log("read", Some(lot), sel, Some(&r), Some(new_p), "suspect", &cfg);
            return Ok(ActionResult::new(
                Some(lot),
                Level::Warn,
                format!(
                    "{prefix} | SUSPECT ({}). {} Appuyer à nouveau dans les {} s pour forcer.",
                    problems.join("; "),
                    copy.copy_note(),
                    fmt0(cfg.confirm_window)
                ),
            )
            .screen(&sr)
            .price(Some(new_p))
            .hint("Suspect : appuyer à nouveau pour forcer")
            .outcome(Outcome::Suspect));
        }
        *self.pending.lock_safe() = None;
        let paste = cfg.auto_paste || forced || force_validate;
        let validate = (cfg.auto_validate || force_validate) && !forced && problems.is_empty();
        let entry = self.game.input_price(new_p, &cfg, paste, validate)?;
        let (done, refused) = (entry.text.clone(), entry.refused);
        if paste && !refused {
            // mise en vente faite par l'outil : sûre ; simple collage : mémoire courte
            self.my_prices.add(key.as_deref(), lot, Some(new_p), entry.listed, None);
        }
        self.log(if paste { "sell" } else { "copy" }, Some(lot), sel, Some(&r), Some(new_p), if forced { "forced" } else { &done }, &cfg);
        let mut hint = done.clone();
        if let Some(f) = hint.get_mut(0..1) {
            f.make_ascii_uppercase();
        }
        Ok(ActionResult::new(
            Some(lot),
            if refused { Level::Warn } else { Level::Ok },
            format!("{prefix} | {done}{}", if forced { " (forcé)" } else { "" }),
        )
        .screen(&sr)
        .price(Some(new_p))
        .hint(if refused { "Prix collé incorrect".to_string() } else { hint })
        .floored(if floored { Some(rv) } else { None })
        .outcome(if entry.listed { Outcome::Listed } else { Outcome::None }))
    }

    /// Chemin du dossier de diagnostic (captures OCR) ; `None` = désactivé.
    pub fn set_debug_dir(&mut self, d: Option<&Path>) {
        self.debug_dir = d.map(Path::to_path_buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(spaced(1234567), "1 234 567");
        assert_eq!(spaced(999), "999");
        assert_eq!(pct0(0.7), "70%");
        let c = RowChange { row: 3, lot: Some(10), old: Some(1000), new: Some(990), modified: true, note: String::new(), img: None };
        assert_eq!(c.text(), "ligne 3 · lot 10 : 1 000 → 990 (-1,0%)");
        let mut t = HashMap::new();
        t.insert("clic".to_string(), 1.5);
        assert_eq!(timing_text(65.0, 10, &t), "durée 1 min 05 s, 6,50 s/ligne (clic 0,15 · autre 6,35)");
        assert_eq!(timing_text(4.25, 0, &t), "durée 4,2 s");
    }
}
