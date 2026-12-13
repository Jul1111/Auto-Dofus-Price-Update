//! Fenêtre du jeu, souris, presse-papier, saisie, défilement de la liste « mes ventes ».

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::sleep;

use crate::config::{point, region, Config, POINT_FIELDS, REGION_FIELDS};
use crate::error::{Error, Result};
use crate::img::{gaussian_blur, half_area, resize_area, Bgr, Gray, Point, Region, TemplateMatcher};
use crate::ocr::{mine_regions, secs, Ocr};
use crate::platform::{Input, Key};
use crate::sync::LockExt;

// --------------------------------------------------------------------------------------------
// Fenêtre du jeu, profils par personnage (fonctions pures)
// --------------------------------------------------------------------------------------------

/// Pourquoi la calibration semble décalée (`None` = rien à signaler).
pub fn calib_drift(saved: Option<&[i32]>, current: Option<Region>, has_anchor: bool, tol: i32) -> Option<String> {
    let s = saved.filter(|s| s.len() == 4)?;
    let (cx, cy, cw, ch) = current?;
    let (sx, sy, sw, sh) = (s[0], s[1], s[2], s[3]);
    if (sw - cw).abs() > tol || (sh - ch).abs() > tol {
        return Some(format!("la fenêtre du jeu a changé de taille ({sw}×{sh} → {cw}×{ch})"));
    }
    if ((sx - cx).abs() > tol || (sy - cy).abs() > tol) && !has_anchor {
        return Some(format!(
            "la fenêtre du jeu a bougé de ({:+}, {:+}) px et il n'y a pas de repère « Hôtel de vente » pour que les zones suivent",
            cx - sx,
            cy - sy
        ));
    }
    None
}

/// Zones / points calibrés qui sortent de l'écran (écran débranché, résolution changée).
pub fn zones_off_screen(cfg: &Config, (bx, by, bw, bh): Region) -> Vec<String> {
    let v = serde_json::to_value(cfg).unwrap();
    let mut out = Vec::new();
    for f in REGION_FIELDS {
        if let Some(r) = v[f.to_uppercase()].as_array().filter(|a| a.len() == 4) {
            let r: Vec<i64> = r.iter().map(|x| x.as_i64().unwrap_or(0)).collect();
            let (bx, by, bw, bh) = (bx as i64, by as i64, bw as i64, bh as i64);
            if !(bx <= r[0] && by <= r[1] && r[0] + r[2] <= bx + bw && r[1] + r[3] <= by + bh) {
                out.push(f.trim_end_matches("_region").to_string());
            }
        }
    }
    for f in POINT_FIELDS {
        if let Some(p) = v[f.to_uppercase()].as_array().filter(|a| a.len() == 2) {
            let (x, y) = (p[0].as_i64().unwrap_or(0) as i32, p[1].as_i64().unwrap_or(0) as i32);
            if !(bx <= x && x < bx + bw && by <= y && y < by + bh) {
                out.push(f.to_string());
            }
        }
    }
    out
}

/// Nom du personnage d'après le titre de la fenêtre : « Perso - Classe - 3.x - Release » -> « Perso ».
pub fn character_from_title(title: &str) -> Option<String> {
    let parts: Vec<&str> = title.split(" - ").map(str::trim).collect();
    if parts.len() < 3 || parts[0].is_empty() || parts[0].chars().count() > 40 {
        return None;
    }
    Some(parts[0].to_string())
}

/// Profil à utiliser pour ce personnage : celui qui lui est associé, sinon un profil qui porte
/// son nom (sans tenir compte des majuscules).
pub fn profile_for_character(character: Option<&str>, mapping: &indexmap::IndexMap<String, String>, names: &[String]) -> Option<String> {
    let key = character?.to_lowercase();
    for (c, prof) in mapping {
        if c.to_lowercase() == key && names.contains(prof) {
            return Some(prof.clone());
        }
    }
    names.iter().find(|n| n.to_lowercase() == key).cloned()
}

/// Fenêtre de l'outil lui-même (version Rust ou Python, fenêtre principale ou HUD) : son exe
/// contient « dofus », elle était prise pour le jeu (« Jeu détecté » jeu fermé, et raccourcis
/// acceptés quand l'outil était au premier plan).
pub fn is_tool_window(title: &str, exe: &str) -> bool {
    let exe = exe.to_lowercase();
    exe.starts_with("dofus-price-helper")
        || exe.starts_with("dofuspricehelper")
        || exe.starts_with("dofus price helper")
        || title.starts_with("Dofus Price Helper")
}

/// Fenêtre du jeu si le nom de l'exe OU le titre correspond (jamais celle de l'outil).
pub fn is_game_window(title: &str, exe: &str, cfg: &Config) -> bool {
    if is_tool_window(title, exe) {
        return false;
    }
    (!cfg.window_process.is_empty() && exe.to_lowercase().contains(&cfg.window_process.to_lowercase()))
        || (!cfg.window_title.is_empty() && title.to_lowercase().contains(&cfg.window_title.to_lowercase()))
}

/// Ce que [`Game::input_price`] a fait.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// « copié », « saisi », « saisi + mis en vente », « saisi, PAS validé (…) »…
    pub text: String,
    /// Le prix est dans le presse-papier.
    pub copied: bool,
    /// Mis en vente par l'outil (validé).
    pub listed: bool,
    /// Relecture du champ fausse : PAS validé.
    pub refused: bool,
}

impl Entry {
    /// Fin du message « SUSPECT » : le prix a-t-il bien été copié ?
    pub fn copy_note(&self) -> &'static str {
        if self.copied {
            "Copié seulement."
        } else {
            "Rien copié (presse-papier inaccessible)."
        }
    }
}

/// Saisie et lecture du jeu : écran (via l'OCR) + souris / clavier / presse-papier.
pub struct Game {
    pub ocr: Arc<Ocr>,
    pub input: Arc<dyn Input>,
    clip: Arc<Mutex<ClipState>>,
    confirm_tpl: Option<Gray>,
    confirm_scale: Mutex<Option<f64>>,
    pub debug_dir: PathBuf,
}

#[derive(Default)]
struct ClipState {
    /// Presse-papier de l'utilisateur, à remettre.
    saved: Option<String>,
    /// Numéro de la restauration en attente (0 = aucune).
    pending: u64,
    counter: u64,
}

pub const FIELD_TRIES: usize = 5;
pub const FIELD_RETRY_DELAY: f64 = 0.12;
pub const CONFIRM_MIN: f32 = 0.88;
pub const MODEL_ROW_STEP: f64 = 49.6;
pub const SCROLL_HOVER: f64 = 0.04;
pub const SCROLL_RETRY_WAIT: f64 = 0.3;
pub const SCROLL_ZEROS: usize = 3;
pub const SCROLLBAR_SETTLE: f64 = 0.6;
pub const SCROLLBAR_BRIGHT: i32 = 90;

impl Game {
    pub fn new(ocr: Arc<Ocr>, input: Arc<dyn Input>, model_dir: Option<PathBuf>) -> Self {
        let confirm_tpl = model_dir.and_then(|d| Gray::load(&d.join("confirmation_titre.png")).ok());
        Self {
            ocr,
            input,
            clip: Arc::new(Mutex::new(ClipState::default())),
            confirm_tpl,
            confirm_scale: Mutex::new(None),
            debug_dir: crate::paths::data_dir().join("captures"),
        }
    }

    pub fn game_has_focus(&self, cfg: &Config) -> bool {
        if !cfg.require_focus || (cfg.window_process.is_empty() && cfg.window_title.is_empty()) {
            return true;
        }
        match self.input.foreground() {
            None => true, // hors Windows : pas de vérification possible
            Some((title, exe)) => is_game_window(&title, &exe, cfg),
        }
    }

    /// Rectangle de la fenêtre du jeu (la plus grande). `None` si introuvable.
    pub fn game_window_rect(&self, cfg: &Config) -> Option<Region> {
        if cfg.window_process.is_empty() && cfg.window_title.is_empty() {
            return None;
        }
        self.input.windows().into_iter().filter(|(t, e, _)| is_game_window(t, e, cfg)).map(|w| w.2).max_by_key(|r| r.2 * r.3)
    }

    pub fn mouse_position(&self) -> Point {
        self.input.mouse_position()
    }

    // ------------------------------------------------------------------ presse-papier

    /// Annule la restauration en attente ; mémorise le presse-papier de l'utilisateur.
    fn take_clipboard(&self, restore: bool) {
        let mut c = self.clip.lock_safe();
        if c.pending != 0 {
            c.pending = 0; // restauration en attente : garder l'ancien texte
        } else if restore {
            c.saved = self.input.clipboard_get();
        }
    }

    fn schedule_restore(&self, delay: f64) {
        let mut c = self.clip.lock_safe();
        if c.saved.is_none() {
            return;
        }
        c.counter += 1;
        let id = c.counter;
        c.pending = id;
        drop(c);
        let (clip, input) = (self.clip.clone(), self.input.clone());
        std::thread::spawn(move || {
            sleep(secs(delay));
            let mut c = clip.lock_safe();
            if c.pending == id {
                if let Some(t) = c.saved.take() {
                    input.clipboard_set(&t);
                }
                c.pending = 0;
            }
        });
    }

    /// Met `text` dans le presse-papier puis vérifie qu'il y est bien.
    fn set_clipboard(&self, text: &str) -> bool {
        for _ in 0..3 {
            if self.input.clipboard_set("") && self.input.clipboard_set(text) && self.input.clipboard_get().as_deref() == Some(text) {
                return true;
            }
            sleep(secs(0.05));
        }
        false
    }

    // ------------------------------------------------------------------ saisie

    pub fn can_verify(&self, cfg: &Config) -> bool {
        cfg.verify_before_enter && !mine_regions(cfg).is_empty()
    }

    /// `paste=false` : copie seulement le prix. `paste=true` : clic sur « Prix du lot »
    /// (option) -> vidage -> saisie -> (mise en vente).
    pub fn input_price(&self, value: i64, cfg: &Config, paste: bool, validate: bool) -> Result<Entry> {
        let text = value.to_string();
        if !paste {
            self.take_clipboard(false);
            let copied = self.set_clipboard(&text);
            let note = if copied { "copié" } else { "presse-papier inaccessible : rien copié" };
            return Ok(Entry { text: note.into(), copied, ..Entry::default() });
        }
        let use_clip = cfg.input_method == "paste";
        if use_clip {
            self.take_clipboard(cfg.restore_clipboard);
            if !self.set_clipboard(&text) {
                self.schedule_restore(0.0);
                return Err(Error::Other("presse-papier inaccessible : rien n'a été collé".into()));
            }
        }
        self.input.take_blocked(); // repart de zéro
        let mut restore_mouse = None;
        if let (true, Some(pf)) = (cfg.click_field, point(&cfg.price_field)) {
            restore_mouse = Some(self.input.mouse_position());
            self.input.click(pf);
            sleep(secs(0.08));
        }
        // Le jeu pré-remplit « Prix du lot » : sans vidage, on obtiendrait "353" + "34".
        if cfg.clear_method == "ctrl_a" {
            self.input.press(Key::CtrlA);
        } else {
            self.input.press(Key::End);
            for _ in 0..12 {
                self.input.press(Key::Backspace);
                sleep(secs(0.005));
            }
        }
        sleep(secs(0.04));
        if use_clip {
            self.input.press(Key::CtrlV);
        } else {
            for ch in text.chars() {
                self.input.press(Key::Char(ch));
                sleep(secs(0.01));
            }
        }
        if self.input.take_blocked() {
            // Windows refuse d'envoyer clics et touches à une fenêtre lancée en administrateur.
            if let Some(m) = restore_mouse {
                self.input.move_to(m);
            }
            if use_clip {
                self.schedule_restore(0.0);
            }
            return Err(Error::Other(
                "Windows a bloqué la saisie (Dofus lancé en administrateur ? lancer l'outil en administrateur aussi)".into(),
            ));
        }
        let mut entry = Entry { text: "saisi".into(), copied: use_clip, ..Entry::default() };
        let mut validate = validate;
        if validate && self.can_verify(cfg) {
            sleep(secs(0.06));
            let (ok, got) = self.field_check(cfg, value, FIELD_TRIES)?;
            if !ok {
                validate = false; // mauvais collage : on ne vend PAS
                entry.refused = true;
                entry.text = format!("saisi, PAS validé (champ lu : {} au lieu de {value})", got.map_or("?".into(), |g| g.to_string()));
            }
        }
        if validate {
            sleep(secs(if self.can_verify(cfg) { 0.03 } else { 0.15 }));
            match (cfg.validate_method.as_str(), point(&cfg.sell_button)) {
                ("click", Some(b)) => {
                    restore_mouse = restore_mouse.or(Some(self.input.mouse_position()));
                    self.input.click(b);
                }
                _ => self.input.press(Key::Enter),
            }
            entry.listed = true;
            entry.text = "saisi + mis en vente".into();
        }
        if let Some(m) = restore_mouse {
            self.input.move_to(m);
        }
        if use_clip {
            self.schedule_restore(1.0); // laisser le jeu lire le presse-papier
        }
        Ok(entry)
    }

    /// Le champ « Prix du lot » affiche-t-il bien `expected` ? Relu sur ~0,5 s (le curseur
    /// clignote), puis 2e avis de Tesseract seul. Toujours différent : refus, image gardée.
    pub fn field_check(&self, cfg: &Config, expected: i64, tries: usize) -> Result<(bool, Option<i64>)> {
        let mut got = None;
        for i in 0..tries {
            got = self.ocr.read_mine_default(cfg)?.value;
            if got == Some(expected) {
                return Ok((true, got));
            }
            if i + 1 < tries {
                sleep(secs(FIELD_RETRY_DELAY));
            }
        }
        if cfg.fast_digits {
            let second = self.ocr.read_mine(cfg, true, 4, true)?;
            if second.value == Some(expected) && second.confidence >= 80.0 {
                eprintln!("[Champ] Lecture rapide {got:?} corrigée par Tesseract : {expected}.");
                if let Some(img) = self.ocr.mine_field_image(cfg, 4)? {
                    let n = self.ocr.digits.lock_safe().correct(&img, &expected.to_string());
                    if n > 0 {
                        eprintln!("[Chiffres] {n} modèle(s) faux retiré(s) (ils faisaient lire {got:?}).");
                    }
                }
                return Ok((true, Some(expected)));
            }
        }
        self.save_field_debug(cfg, &format!("attendu{expected}_lu{}", got.map_or("None".into(), |g| g.to_string())));
        Ok((false, got))
    }

    /// Image du champ « Prix du lot » quand la relecture refuse un prix (diagnostic).
    pub fn save_field_debug(&self, cfg: &Config, tag: &str) {
        let Some(r) = mine_regions(cfg).into_iter().next() else { return };
        let Ok(img) = self.ocr.grab(r) else { return };
        let _ = std::fs::create_dir_all(&self.debug_dir);
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let path = self.debug_dir.join(format!("champ_refuse_{ms}_{tag}.png"));
        if img.save_png(&path).is_ok() {
            eprintln!("[Champ] Prix refusé : image du champ enregistrée dans {} (dossier captures).", path.display());
        }
    }

    /// Remet en vente au prix déjà affiché. Avec `expected` : vérifie d'abord le champ.
    pub fn press_validate(&self, cfg: &Config, expected: Option<i64>) -> Result<bool> {
        if let Some(e) = expected {
            if self.can_verify(cfg) && !self.field_check(cfg, e, FIELD_TRIES)?.0 {
                return Ok(false);
            }
        }
        match (cfg.validate_method.as_str(), point(&cfg.sell_button)) {
            ("click", Some(b)) => {
                let back = self.input.mouse_position();
                self.input.click(b);
                self.input.move_to(back);
            }
            _ => self.input.press(Key::Enter),
        }
        Ok(true)
    }

    /// Valide la modification : clic sur « Modifier » si calibré, sinon Entrée.
    pub fn press_modify(&self, cfg: &Config) {
        match point(&cfg.modify_button) {
            Some(b) => {
                let back = self.input.mouse_position();
                self.input.click(b);
                self.input.move_to(back);
            }
            None => self.input.press(Key::Enter),
        }
    }

    pub fn press_enter(&self) {
        self.input.press(Key::Enter);
    }

    pub fn click_at(&self, p: Point) {
        self.input.click(p);
    }

    pub fn move_to(&self, p: Point) {
        self.input.move_to(p);
    }

    /// Que montre le panneau de gauche ? « Retirer | Modifier » (une de tes ventes) -> "relist" ;
    /// un seul bouton « Mettre en vente » -> "sell" ; rien / pas calibré -> `None`.
    pub fn detect_panel(&self, cfg: &Config) -> Option<&'static str> {
        let (mx, my) = point(&cfg.modify_button)?;
        let img = self.ocr.grab((mx - 130, my - 3, 125, 7)).ok().filter(|i| !i.is_empty())?;
        detect_panel_in(&img)
    }

    /// Écran (moniteur) qui contient l'HDV ; tous les écrans si inconnu.
    pub fn hdv_monitor(&self, cfg: &Config) -> Region {
        if let Some(r) = region(&cfg.table_region).or(region(&cfg.anchor_region)) {
            let (cx, cy) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
            for m in self.input.monitors() {
                if m.0 <= cx && cx < m.0 + m.2 && m.1 <= cy && cy < m.1 + m.3 {
                    return m;
                }
            }
        }
        self.ocr.screen.bounds()
    }

    /// Coin haut-gauche du bandeau « Confirmer la mise en vente » à l'écran, ou `None`.
    pub fn find_confirm_dialog(&self, cfg: &Config, screen: Option<(&Bgr, (i32, i32))>) -> Option<Point> {
        let base = self.confirm_tpl.as_ref()?;
        let grabbed;
        let (img, origin) = match screen {
            Some(s) => s,
            None => {
                let m = self.hdv_monitor(cfg);
                grabbed = self.ocr.grab(m).ok()?;
                (&grabbed, (m.0, m.1))
            }
        };
        let small = gaussian_blur(&half_area(&img.to_gray()), 1.0);
        let matcher = TemplateMatcher::new(&small);
        let hint = if cfg.relist_step > 0 { cfg.relist_step as f64 / MODEL_ROW_STEP } else { 1.0 };
        let mut scales: Vec<f64> = self.confirm_scale.lock_safe().iter().copied().collect();
        scales.extend([1.0, 0.95, 1.05, 0.9, 1.1].iter().map(|f| hint * f));
        for sc in scales {
            let (w, h) = crate::img::scaled_size(base.w, base.h, sc / 2.0);
            let t = gaussian_blur(&resize_area(base, w, h), 1.0);
            if t.w.min(t.h) < 4 || t.h >= small.h || t.w >= small.w {
                continue;
            }
            let (score, (x, y)) = matcher.best(&t);
            if score >= CONFIRM_MIN {
                *self.confirm_scale.lock_safe() = Some(sc);
                return Some((origin.0 + 2 * x as i32, origin.1 + 2 * y as i32));
            }
        }
        None
    }

    /// Molette vers le bas de `notches` crans sur la liste.
    pub fn scroll_at(&self, (x, y): Point, notches: i32) {
        // Le jeu doit « voir » la souris sur la liste avant la molette.
        self.input.move_to((x, y + 3));
        self.input.move_to((x, y));
        sleep(secs(SCROLL_HOVER));
        self.input.scroll_down(notches);
    }

    /// Barre de défilement de la liste « mes ventes », `None` si absente.
    fn scrollbar(&self, cfg: &Config) -> Option<(usize, usize, usize, usize)> {
        let (x0, y0) = point(&cfg.relist_row)?;
        let step = cfg.relist_step as i32;
        if step <= 0 {
            return None;
        }
        let r = (x0 + 2 * step, y0 - step, 4 * step, step * (cfg.relist_rows as i32 + 2));
        // La poignée glisse avec un léger retard sur la liste : attendre qu'elle soit immobile.
        self.ocr.wait_still(r, SCROLLBAR_SETTLE, 0.05);
        let img = self.ocr.grab(r).ok()?;
        find_scrollbar(&img.to_gray(), (step as usize / 3).max(8), Some(2 * step as usize), 3 * step as usize)
    }

    /// Poignée en haut de sa piste (liste pas défilée) ? `None` = barre introuvable.
    pub fn scrollbar_at_top(&self, cfg: &Config) -> Option<bool> {
        self.scrollbar(cfg).map(|sb| sb.0 <= sb.2 + 2)
    }

    /// Poignée en bas de sa piste ? `None` = barre introuvable.
    pub fn scrollbar_at_bottom(&self, cfg: &Config) -> Option<bool> {
        let (_, t1, _, b) = self.scrollbar(cfg)?;
        Some(t1 + 2 >= b)
    }
}

/// Ligne des boutons (image de 7 px de haut) -> "relist" | "sell" | `None`.
pub fn detect_panel_in(img: &Bgr) -> Option<&'static str> {
    let g = img.to_gray();
    let line: Vec<f64> = (0..g.w).map(|x| (0..g.h).map(|y| g.at(x, y) as f64).sum::<f64>() / g.h as f64).collect();
    let mean = line.iter().sum::<f64>() / line.len() as f64;
    if mean < 48.0 {
        return None; // tout sombre : panneau vide
    }
    let dark: Vec<bool> = line.iter().map(|&v| v < 48.0).collect();
    let mut runs = Vec::new();
    let mut start = None;
    for i in 0..=dark.len() {
        let d = i < dark.len() && dark[i];
        match (d, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                runs.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    let maxf = |a: usize, b: usize| line[a..b.min(line.len())].iter().copied().fold(f64::MIN, f64::max);
    for (a, b) in runs {
        // bords du creux : 2 px de tolérance (image adoucie quand le jeu est mis à l'échelle)
        if (2..=15).contains(&(b - a)) && a > 0 && b < line.len() && maxf(a.saturating_sub(2), a) >= 55.0 && maxf(b, b + 2) >= 55.0 {
            return Some("relist");
        }
    }
    Some("sell")
}

/// Barre de défilement verticale : (haut poignée, bas poignée, haut piste, bas piste) en px,
/// ou `None` (la liste tient sur une page). Poignée = bande claire de 3 à 14 px de large, la
/// plus proche de `expect_x`, avec une piste d'au moins `min_track` px.
pub fn find_scrollbar(g: &Gray, min_len: usize, expect_x: Option<usize>, min_track: usize) -> Option<(usize, usize, usize, usize)> {
    let (w, h) = (g.w, g.h);
    let px = |x: usize, y: usize| g.at(x, y) as i32;
    let mut runs: Vec<(usize, usize, usize)> = Vec::new(); // (x, début, fin) du plus long segment clair
    for x in 0..w {
        let mut best: Option<(usize, usize)> = None;
        let mut start = None;
        for y in 0..=h {
            let b = y < h && px(x, y) > SCROLLBAR_BRIGHT;
            match (b, start) {
                (true, None) => start = Some(y),
                (false, Some(s)) => {
                    if best.is_none_or(|(a, e)| (y - 1 - s) > (e - a)) {
                        best = Some((s, y - 1));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        if let Some((s, e)) = best.filter(|(s, e)| e - s + 1 >= min_len) {
            runs.push((x, s, e));
        }
    }
    let mut bands: Vec<Vec<(usize, usize, usize)>> = Vec::new();
    for r in runs {
        if let Some(cur) = bands.last_mut() {
            let (lx, s0, e0) = (cur.last().unwrap().0, cur[0].1, cur[0].2);
            if r.0 == lx + 1 && r.1.abs_diff(s0) <= 2 && r.2.abs_diff(e0) <= 2 {
                cur.push(r);
                continue;
            }
        }
        bands.push(vec![r]);
    }
    let mut found: Vec<(usize, (usize, usize, usize, usize))> = Vec::new();
    for band in bands {
        if !(3..=14).contains(&band.len()) {
            continue;
        }
        let xc = band[band.len() / 2].0;
        let (t0, t1) = (band[0].1, band[0].2);
        let ox = (band.last().unwrap().0 + 2).min(w - 1); // fond juste à droite de la barre
        let track = |y: usize| px(xc, y) - px(ox, y) >= 5 || px(xc, y) > SCROLLBAR_BRIGHT;
        let (mut a, mut b) = (t0, t1);
        while a > 0 && track(a - 1) {
            a -= 1;
        }
        while b < h - 1 && track(b + 1) {
            b += 1;
        }
        if b - a + 1 >= min_track.max(t1 - t0 + 1) {
            found.push((xc, (t0, t1, a, b)));
        }
    }
    match expect_x {
        _ if found.is_empty() => None,
        None => found.last().map(|f| f.1),
        Some(ex) => found.iter().min_by_key(|f| f.0.abs_diff(ex)).map(|f| f.1),
    }
}

/// Déplacement vers le haut (px) du contenu de la liste entre deux captures. `None` =
/// introuvable (défilé de plus de ~6 lignes d'un coup).
pub fn measure_shift(before: &Bgr, after: &Bgr, step: usize, expected: Option<f64>) -> Option<i64> {
    let (a, b) = (before.to_gray(), after.to_gray());
    if a.w != b.w || a.h != b.h {
        return None;
    }
    let diff: f64 = a.data.iter().zip(&b.data).map(|(x, y)| (*x as i32 - *y as i32).abs() as f64).sum::<f64>() / a.data.len().max(1) as f64;
    if diff < 0.5 {
        return Some(0);
    }
    let h = a.h;
    let band_h = (2 * step).min(h.saturating_sub(step + 1));
    if band_h < step / 2 || band_h == 0 {
        return None;
    }
    let band = b.crop(0, step as i64, b.w as i64, band_h as i64);
    let hay = a.crop(0, step as i64, a.w as i64, (h - step) as i64);
    let (rw, _, res) = TemplateMatcher::new(&hay).match_tpl(&band);
    if rw == 0 {
        return None;
    }
    let col: Vec<f32> = res; // largeur identique : une seule colonne
    let best = col.iter().copied().fold(f32::MIN, f32::max);
    if best < 0.8 {
        return None;
    }
    let cands: Vec<usize> = (0..col.len()).filter(|&i| col[i] >= best - 0.03).collect();
    let mut peaks: Vec<Vec<usize>> = vec![vec![cands[0]]];
    for &c in &cands[1..] {
        if c - peaks.last().unwrap().last().unwrap() <= 2 {
            peaks.last_mut().unwrap().push(c);
        } else {
            peaks.push(vec![c]);
        }
    }
    let ds: Vec<i64> =
        peaks.iter().map(|p| *p.iter().max_by(|&&i, &&j| col[i].partial_cmp(&col[j]).unwrap().then(j.cmp(&i))).unwrap() as i64).collect();
    match expected.filter(|e| *e != 0.0) {
        Some(e) => ds.into_iter().min_by(|x, y| ((*x as f64 - e).abs(), *x).partial_cmp(&((*y as f64 - e).abs(), *y)).unwrap()),
        None => ds.into_iter().min(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_is_never_taken_for_the_game() {
        let cfg = Config::default(); // WINDOW_PROCESS = « dofus »
        assert!(is_game_window("Perso - Iop - 3.1 - Release", "Dofus.exe", &cfg));
        assert!(!is_game_window("Dofus Price Helper", "dofus-price-helper.exe", &cfg));
        assert!(!is_game_window("Dofus Price Helper - HUD", "dofus-price-helper.exe", &cfg));
        assert!(!is_game_window("Dofus Price Helper v1.13.0", "DofusPriceHelper.exe", &cfg));
        assert!(!is_game_window("Explorateur", "explorer.exe", &cfg));
    }

    #[test]
    fn character_and_profiles() {
        assert_eq!(character_from_title("Perso - Iop - 3.1 - Release").as_deref(), Some("Perso"));
        assert_eq!(character_from_title("Dofus"), None);
        let mut map = indexmap::IndexMap::new();
        map.insert("PERSO".to_string(), "Alt".to_string());
        let names = vec!["Principal".to_string(), "Alt".to_string(), "Autre".to_string()];
        assert_eq!(profile_for_character(Some("perso"), &map, &names).as_deref(), Some("Alt"));
        assert_eq!(profile_for_character(Some("autre"), &map, &names).as_deref(), Some("Autre"));
        assert_eq!(profile_for_character(None, &map, &names), None);
    }

    #[test]
    fn drift_and_off_screen() {
        assert!(calib_drift(Some(&[0, 0, 100, 100]), Some((0, 0, 120, 100)), true, 4).unwrap().contains("taille"));
        assert!(calib_drift(Some(&[0, 0, 100, 100]), Some((50, 0, 100, 100)), true, 4).is_none());
        assert!(calib_drift(Some(&[0, 0, 100, 100]), Some((50, 0, 100, 100)), false, 4).is_some());
        let cfg = Config { table_region: Some(vec![1900, 0, 100, 10]), price_field: Some(vec![5, 5]), ..Default::default() };
        assert_eq!(zones_off_screen(&cfg, (0, 0, 1920, 1080)), vec!["table".to_string()]);
    }

    #[test]
    fn measure_shift_finds_scroll() {
        let mut full = Bgr::new(60, 400);
        let mut seed = 5u32;
        for v in full.data.iter_mut() {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            *v = (seed >> 24) as u8;
        }
        let before = full.crop(0, 0, 60, 200);
        let after = full.crop(0, 37, 60, 200);
        assert_eq!(measure_shift(&before, &after, 30, None), Some(37));
        assert_eq!(measure_shift(&before, &before, 30, None), Some(0));
    }
}
