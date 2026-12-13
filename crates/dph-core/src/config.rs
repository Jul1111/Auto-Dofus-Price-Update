//! Réglages : chargement tolérant, enregistrement sûr, profils de calibration.
//!
//! Même fichier JSON que la version Python (`dofus_price_helper_config.json`, clés en
//! MAJUSCULES) : les réglages, la calibration et les profils existants sont repris tels quels.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::paths;
use crate::sync::LockExt;

pub const CONFIG_VERSION: i64 = 7;
pub const DEFAULT_PROFILE: &str = "Principal";

pub const REGION_FIELDS: [&str; 7] =
    ["table_region", "qty_region", "avg_region", "count_region", "mine_region", "anchor_region", "name_region"];
pub const POINT_FIELDS: [&str; 4] = ["price_field", "sell_button", "modify_button", "relist_row"];

/// Ambiances valides du thème sombre.
pub const AMBIENCE_KEYS: [&str; 15] = [
    "night",
    "amber",
    "forest",
    "ocean",
    "dofus_standard",
    "dofus_azur",
    "dofus_pourpre",
    "dofus_cendre",
    "dofus_terre",
    "dofus_lavande",
    "dofus_orchidee",
    "dofus_jade",
    "dofus_lagon",
    "dofus_sylve",
    "dofus_braise",
];

pub fn default_hotkeys() -> IndexMap<String, String> {
    [
        ("sell", "f1"),
        ("sell_all", "f2"),
        ("optimize", "f4"),
        ("calibrate_table", "ctrl+alt+f1"),
        ("calibrate_qty", "ctrl+alt+f2"),
        ("calibrate_field", "ctrl+alt+f3"),
        ("calibrate_button", "ctrl+alt+f4"),
        ("calibrate_avg", "ctrl+alt+f5"),
        ("calibrate_count", "ctrl+alt+f6"),
        ("relist", "f3"),
        ("relist_all", "ctrl+f3"),
        ("calibrate_mine", "ctrl+alt+f7"),
        ("calibrate_modify", "ctrl+alt+f8"),
        ("calibrate_rows", "ctrl+alt+f9"),
        ("calibrate_anchor", "ctrl+alt+f10"),
        ("calibrate_name", "ctrl+alt+f11"),
        ("calibrate_auto", "ctrl+alt+f12"),
        ("show_zones", "ctrl+alt+v"),
        ("pause", "ctrl+alt+p"),
        ("cheatsheet", "ctrl+alt+h"),
        ("hud", "ctrl+alt+u"),
        ("toggle_window", "ctrl+alt+o"),
        ("quit", "ctrl+alt+q"),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}

pub type Rect = Option<Vec<i32>>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE", default)]
pub struct Config {
    pub config_version: i64,
    pub tesseract_cmd: String,
    pub lots: Vec<i64>,

    // Zones (coordonnées écran)
    pub table_region: Rect,
    pub qty_region: Rect,
    pub price_field: Rect,
    pub sell_button: Rect,
    pub avg_region: Rect,
    pub count_region: Rect,
    pub anchor_region: Rect,
    pub name_region: Rect,
    pub mine_region: Rect,
    pub modify_button: Rect,
    pub relist_row: Rect,
    pub relist_step: i64,
    pub table_split: f64,
    pub scale: i64,
    pub fast_digits: bool,

    // Prix
    pub undercut_mode: String,
    pub undercut_value: f64,
    pub min_price: i64,
    pub rounding: String,
    pub tie_tolerance: f64,

    // Garde-fous
    pub min_confidence: f64,
    pub max_ratio: f64,
    pub confirm_window: f64,
    pub own_price_ttl: f64,
    pub min_avg_ratio: f64,
    pub floor_mode: String,
    pub floor_ratio: f64,

    // « Tout vendre » (F2)
    pub sell_all_max: i64,
    pub sell_all_delay: f64,
    pub verify_count: bool,

    // « Mettre à jour mes ventes » (F3 / Ctrl+F3)
    pub relist_auto: bool,
    pub relist_rows: i64,
    pub relist_scroll_max: i64,
    pub relist_scroll_page: f64,
    pub relist_max: i64,
    pub relist_delay: f64,
    pub relist_confirm_enter: bool,
    pub relist_force_suspect: bool,
    pub auto_recalibrate: bool,

    // Saisie
    pub auto_paste: bool,
    pub click_field: bool,
    pub input_method: String,
    pub clear_method: String,
    pub auto_validate: bool,
    pub verify_before_enter: bool,
    pub smart_f1: bool,
    pub always_on_top: bool,
    pub check_updates: bool,
    pub validate_method: String,
    pub restore_clipboard: bool,

    // Confort
    pub window_process: String,
    pub window_title: String,
    pub require_focus: bool,
    pub sound: bool,
    pub calib_countdown: i64,
    pub ui_scale: f64,
    pub ui_style: String,
    pub glass_opacity: f64,
    pub window_geometry: String,
    pub notify: bool,
    pub first_steps: Vec<String>,
    pub sound_volume: f64,
    pub theme: String,
    pub accent: String,
    pub ambience: String,
    pub animations: bool,
    pub tray: bool,
    pub tray_minimize: bool,
    pub calib_window: Rect,
    pub cheatsheet_pos: Rect,
    pub auto_profile: bool,
    pub character_profiles: IndexMap<String, String>,
    pub hud: bool,
    pub hud_pos: Rect,
    pub hud_size: String,
    pub hud_shape: String,
    pub hud_opacity: f64,
    pub hud_content: String,
    pub hud_history: bool,
    pub hud_autohide: i64,
    pub hud_alt: bool,
    pub profile_colors: IndexMap<String, String>,
    pub last_seen_version: String,
    pub tour_done: bool,

    pub hotkeys: IndexMap<String, String>,

    /// Profil actif ; les champs de zone ci-dessus sont ceux de ce profil.
    pub profile: String,
    /// Tous les profils : nom -> {champ (minuscules) -> valeur}.
    pub profiles: IndexMap<String, Map<String, Value>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            // ailleurs que sous Windows : cherché dans le PATH et les dossiers de brew / apt
            tesseract_cmd: if cfg!(windows) { r"C:\Program Files\Tesseract-OCR\tesseract.exe" } else { "" }.into(),
            lots: vec![1, 10, 100, 1000],
            table_region: None,
            qty_region: None,
            price_field: None,
            sell_button: None,
            avg_region: None,
            count_region: None,
            anchor_region: None,
            name_region: None,
            mine_region: None,
            modify_button: None,
            relist_row: None,
            relist_step: 0,
            table_split: 0.45,
            scale: 2,
            fast_digits: true,
            undercut_mode: "fixed".into(),
            undercut_value: 1.0,
            min_price: 1,
            rounding: "none".into(),
            tie_tolerance: 0.01,
            min_confidence: 60.0,
            max_ratio: 5.0,
            confirm_window: 3.0,
            own_price_ttl: 1800.0,
            min_avg_ratio: 0.5,
            floor_mode: "floor".into(),
            floor_ratio: 0.7,
            sell_all_max: 20,
            sell_all_delay: 0.6,
            verify_count: true,
            relist_auto: false,
            relist_rows: 10,
            relist_scroll_max: 40,
            relist_scroll_page: 0.5,
            relist_max: 400,
            relist_delay: 0.5,
            relist_confirm_enter: true,
            relist_force_suspect: false,
            auto_recalibrate: true,
            auto_paste: false,
            click_field: false,
            input_method: "paste".into(),
            clear_method: "backspace".into(),
            auto_validate: false,
            verify_before_enter: true,
            smart_f1: true,
            always_on_top: true,
            check_updates: true,
            validate_method: "enter".into(),
            restore_clipboard: true,
            window_process: "dofus".into(),
            window_title: " - Release".into(),
            require_focus: true,
            sound: true,
            calib_countdown: 3,
            ui_scale: 1.0,
            ui_style: "classic".into(), // rendu OLED (opaque) ; "glass" = Translucide
            glass_opacity: 0.6,
            window_geometry: String::new(),
            notify: true,
            first_steps: Vec::new(),
            sound_volume: 0.5,
            theme: "dark".into(), // "dark" = toujours sombre ; "auto" = clair si le fond derrière est clair (Translucide)
            accent: "amber".into(), // or des kamas
            ambience: "night".into(),
            animations: true,
            tray: true,
            tray_minimize: true,
            calib_window: None,
            cheatsheet_pos: None,
            auto_profile: true,
            character_profiles: IndexMap::new(),
            hud: true,
            hud_pos: None,
            hud_size: "normal".into(),
            hud_shape: "card".into(),
            hud_opacity: 0.9,
            hud_content: "both".into(),
            hud_history: false,
            hud_autohide: 0,
            hud_alt: true,
            profile_colors: IndexMap::new(),
            last_seen_version: String::new(),
            tour_done: false,
            hotkeys: default_hotkeys(),
            profile: DEFAULT_PROFILE.into(),
            profiles: IndexMap::new(),
        }
    }
}

static CONFIG_LOCK: Mutex<()> = Mutex::new(());

/// Champs d'un profil de calibration (zones, points, hauteur de ligne, fenêtre du jeu).
pub fn profile_fields() -> Vec<&'static str> {
    let mut v: Vec<&str> = REGION_FIELDS.to_vec();
    v.extend(POINT_FIELDS);
    v.extend(["relist_step", "calib_window"]);
    v
}

/// Pourquoi `name` ne peut pas être un nouveau profil (`None` = accepté).
pub fn profile_name_problem(name: &str, existing: &[String]) -> Option<String> {
    if name.is_empty() {
        return Some("le profil doit avoir un nom".into());
    }
    if name.chars().count() > 30 {
        return Some("nom trop long (30 caractères au plus)".into());
    }
    let lower = name.to_lowercase();
    if existing.iter().any(|n| n.to_lowercase() == lower) {
        return Some(format!("le profil « {name} » existe déjà"));
    }
    None
}

/// Copie d'un fichier de réglages illisible (« …illisible-20261127-153000.json »).
pub fn keep_unreadable(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_string_lossy();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let keep = path.with_file_name(format!("{stem}.illisible-{}{ext}", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    fs::copy(path, &keep).ok().map(|_| keep)
}

/// Valeur « vraie » au sens de Python (`bool(value)`).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `int(value)` de Python. `None` si impossible.
fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(*b as i64),
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f.trunc() as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// `float(value)` de Python. `None` si impossible.
fn py_float(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(*b as i64 as f64),
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

impl Config {
    /// Chemin du fichier de réglages par défaut.
    pub fn default_path() -> PathBuf {
        paths::data_dir().join("dofus_price_helper_config.json")
    }

    /// Charge les réglages ; jamais d'erreur : valeur invalide = valeur par défaut.
    pub fn load(path: &Path) -> Config {
        let defaults = Config::default();
        if !path.exists() {
            return defaults;
        }
        let parsed: Result<Map<String, Value>, String> =
            fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| match serde_json::from_str::<Value>(&t) {
                Ok(Value::Object(m)) => Ok(m),
                Ok(Value::Null) => Ok(Map::new()),
                Ok(_) => Err("contenu inattendu".into()),
                Err(e) => Err(e.to_string()),
            });
        let data = match parsed {
            Ok(d) => d,
            Err(e) => {
                // Valeurs par défaut… qui seraient enregistrées par-dessus : le fichier est gardé.
                let keep = keep_unreadable(path);
                eprintln!(
                    "[Config] Lecture impossible ({e}), valeurs par défaut.{}",
                    keep.map(|k| format!(" Ancien fichier gardé : {}.", k.file_name().unwrap().to_string_lossy())).unwrap_or_default()
                );
                return defaults;
            }
        };
        Self::from_map(&data)
    }

    /// Réglages depuis le contenu JSON (même logique que `Config.load` de la version Python).
    pub fn from_map(data: &Map<String, Value>) -> Config {
        let file_version = data.get("CONFIG_VERSION").and_then(py_int).unwrap_or(1);
        let old = file_version < 2; // v1 : raccourcis par lot, incompatibles
        let Value::Object(mut merged) = serde_json::to_value(Config::default()).unwrap() else { unreachable!() };
        let keys: Vec<String> = merged.keys().cloned().collect();
        for key in keys {
            let Some(value) = data.get(&key) else { continue };
            if key == "CONFIG_VERSION" || (old && key == "HOTKEYS") {
                continue;
            }
            let default = &merged[&key];
            let coerced = match default {
                Value::Bool(_) => Some(Value::Bool(truthy(value))),
                Value::Number(n) if n.is_i64() => py_int(value).map(Value::from),
                Value::Number(_) => py_float(value).and_then(|f| serde_json::Number::from_f64(f).map(Value::Number)),
                _ => Some(value.clone()),
            };
            match coerced {
                Some(v) => {
                    merged.insert(key, v);
                }
                None => eprintln!("[Config] Valeur invalide pour {key}: {value}, ignorée."),
            }
        }
        // Champs de forme inattendue (fichier modifié à la main) : remis par défaut, un par un.
        let mut cfg: Config = loop {
            match serde_json::from_value::<Config>(Value::Object(merged.clone())) {
                Ok(c) => break c,
                Err(e) => {
                    let msg = e.to_string();
                    let Value::Object(def) = serde_json::to_value(Config::default()).unwrap() else { unreachable!() };
                    let bad = def.keys().find(|k| {
                        let mut one = def.clone();
                        one.insert((*k).clone(), merged[*k].clone());
                        serde_json::from_value::<Config>(Value::Object(one)).is_err()
                    });
                    match bad {
                        Some(k) => {
                            eprintln!("[Config] Valeur invalide pour {k} ({msg}), ignorée.");
                            merged.insert(k.clone(), def[k].clone());
                        }
                        None => break Config::default(),
                    }
                }
            }
        };

        let mut hk = default_hotkeys();
        for (k, v) in cfg.hotkeys.iter() {
            hk.insert(k.clone(), v.clone());
        }
        cfg.hotkeys = hk;
        let mut lots: Vec<i64> = cfg.lots.iter().copied().filter(|&l| l > 0).collect();
        lots.sort_unstable();
        lots.dedup();
        cfg.lots = if lots.is_empty() { Config::default().lots } else { lots };
        if !data.contains_key("WINDOW_PROCESS") && cfg.window_title == "Dofus" {
            cfg.window_title = Config::default().window_title; // ancien défaut v1, faux
        }
        if file_version < 4 {
            // v4 : frappe chiffre par chiffre fausse en AZERTY -> collage Ctrl+V.
            cfg.input_method = "paste".into();
            cfg.clear_method = "backspace".into();
        }
        if file_version < 5 && cfg.relist_max == 120 {
            cfg.relist_max = Config::default().relist_max;
        }
        if file_version < 6 {
            cfg.hud = true;
        }
        if file_version < 7 {
            cfg.tour_done = true;
        }
        if ![0, 10, 30, 60].contains(&cfg.hud_autohide) {
            cfg.hud_autohide = 0;
        }
        if !["state", "action", "both", "dot"].contains(&cfg.hud_content.as_str()) {
            cfg.hud_content = "both".into();
        }
        if !AMBIENCE_KEYS.contains(&cfg.ambience.as_str()) {
            cfg.ambience = "night".into();
        }
        if !["card", "pill", "minimal"].contains(&cfg.hud_shape.as_str()) {
            cfg.hud_shape = "card".into();
        }
        cfg.character_profiles.retain(|k, _| !k.trim().is_empty());
        if cfg.profile.trim().is_empty() {
            cfg.profile = DEFAULT_PROFILE.into();
        }
        cfg.config_version = CONFIG_VERSION;
        cfg
    }

    /// Enregistrement atomique (fichier temporaire puis remplacement), un à la fois.
    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        let _guard = CONFIG_LOCK.lock_safe();
        let data = self.profile_data();
        let name = self.profile.clone();
        self.profiles.insert(name, data);
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let tmp = path.with_file_name(format!("{stem}.{}.tmp", std::process::id()));
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&tmp, text)?;
        for attempt in 0..5 {
            // antivirus / indexation : fichier ouvert un instant
            match fs::rename(&tmp, path) {
                Ok(()) => return Ok(()),
                Err(e) if attempt == 4 => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------ profils

    fn field_value(&self, f: &str) -> Value {
        let Value::Object(m) = serde_json::to_value(self).unwrap() else { unreachable!() };
        m.get(&f.to_uppercase()).cloned().unwrap_or(Value::Null)
    }

    fn set_field_value(&mut self, f: &str, v: Value) {
        let Value::Object(mut m) = serde_json::to_value(&*self).unwrap() else { unreachable!() };
        m.insert(f.to_uppercase(), v);
        if let Ok(c) = serde_json::from_value::<Config>(Value::Object(m)) {
            *self = c;
        }
    }

    /// Zones et points du profil actif (clés en minuscules, comme la version Python).
    pub fn profile_data(&self) -> Map<String, Value> {
        let Value::Object(m) = serde_json::to_value(self).unwrap() else { unreachable!() };
        profile_fields().into_iter().map(|f| (f.to_string(), m[&f.to_uppercase()].clone())).collect()
    }

    pub fn profile_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.profiles.keys().cloned().collect();
        if !names.contains(&self.profile) {
            names.push(self.profile.clone());
        }
        names.sort_by_key(|n| (n != DEFAULT_PROFILE, n.to_lowercase()));
        names
    }

    /// Active le profil `name` (le profil actuel est gardé tel quel).
    pub fn switch_profile(&mut self, name: &str) -> Result<(), String> {
        if name == self.profile {
            return Ok(());
        }
        let Some(data) = self.profiles.get(name).cloned() else {
            return Err(format!("profil inconnu : {name}"));
        };
        let cur = self.profile_data();
        self.profiles.insert(self.profile.clone(), cur);
        let defaults = Config::default();
        for f in profile_fields() {
            let v = data.get(f).cloned().unwrap_or_else(|| defaults.field_value(f));
            self.set_field_value(f, v);
        }
        self.profile = name.to_string();
        Ok(())
    }

    /// Nouveau profil = copie du profil actuel, activé.
    pub fn new_profile(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if let Some(p) = profile_name_problem(name, &self.profile_names()) {
            return Err(p);
        }
        let src = anchor_path(self, None);
        let data = self.profile_data();
        self.profiles.insert(self.profile.clone(), data.clone());
        self.profiles.insert(name.to_string(), data);
        self.profile = name.to_string();
        if src.exists() {
            let _ = fs::copy(&src, anchor_path(self, None));
        }
        Ok(())
    }

    /// Renomme un profil : zones, repère, personnages associés et couleur suivent.
    pub fn rename_profile(&mut self, old: &str, new: &str) -> Result<(), String> {
        let new = new.trim();
        if !self.profile_names().iter().any(|n| n == old) {
            return Err(format!("profil inconnu : {old}"));
        }
        if new == old {
            return Ok(());
        }
        let others: Vec<String> = self.profile_names().into_iter().filter(|n| n != old).collect();
        if let Some(p) = profile_name_problem(new, &others) {
            return Err(p);
        }
        let (src, dst) = (anchor_path(self, Some(old)), anchor_path(self, Some(new)));
        let cur = self.profile_data();
        self.profiles.insert(self.profile.clone(), cur);
        if let Some(d) = self.profiles.shift_remove(old) {
            self.profiles.insert(new.to_string(), d);
        }
        if self.profile == old {
            self.profile = new.to_string();
        }
        for p in self.character_profiles.values_mut() {
            if p == old {
                *p = new.to_string();
            }
        }
        if let Some(c) = self.profile_colors.shift_remove(old) {
            self.profile_colors.insert(new.to_string(), c);
        }
        if src.exists() && src != dst {
            let _ = fs::remove_file(&dst);
            let _ = fs::rename(&src, &dst);
        }
        Ok(())
    }

    pub fn delete_profile(&mut self, name: &str) -> Result<(), String> {
        if name == self.profile {
            return Err("le profil actif ne peut pas être supprimé : activer d'abord un autre profil".into());
        }
        if !self.profiles.contains_key(name) {
            return Err(format!("profil inconnu : {name}"));
        }
        self.character_profiles.retain(|_, p| p != name);
        self.profile_colors.shift_remove(name);
        let path = anchor_path(self, Some(name));
        self.profiles.shift_remove(name);
        if name != DEFAULT_PROFILE {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }

    /// Décale toutes les zones et tous les points (l'HDV a bougé).
    pub fn shift_zones(&mut self, dx: i32, dy: i32) {
        for v in self.regions_mut().into_iter().flatten() {
            if v.len() >= 2 {
                v[0] += dx;
                v[1] += dy;
            }
        }
    }

    fn regions_mut(&mut self) -> [&mut Rect; 11] {
        [
            &mut self.table_region,
            &mut self.qty_region,
            &mut self.avg_region,
            &mut self.count_region,
            &mut self.mine_region,
            &mut self.anchor_region,
            &mut self.name_region,
            &mut self.price_field,
            &mut self.sell_button,
            &mut self.modify_button,
            &mut self.relist_row,
        ]
    }
}

/// Zone (x, y, l, h) d'un champ `Rect`.
pub fn region(r: &Rect) -> Option<crate::img::Region> {
    r.as_ref().filter(|v| v.len() >= 4).map(|v| (v[0], v[1], v[2], v[3]))
}

/// Point (x, y) d'un champ `Rect`.
pub fn point(r: &Rect) -> Option<crate::img::Point> {
    r.as_ref().filter(|v| v.len() >= 2).map(|v| (v[0], v[1]))
}

/// Image du repère « Hôtel de vente » du profil (hdv_anchor.png pour « Principal »).
pub fn anchor_path(cfg: &Config, profile: Option<&str>) -> PathBuf {
    anchor_path_in(&paths::data_dir(), profile.unwrap_or(&cfg.profile))
}

pub fn anchor_path_in(dir: &Path, name: &str) -> PathBuf {
    if name == DEFAULT_PROFILE {
        return dir.join("hdv_anchor.png");
    }
    use sha1::{Digest, Sha1};
    let re = regex::Regex::new(r"[^A-Za-z0-9_-]+").unwrap();
    let slug: String = re.replace_all(name, "_").trim_matches('_').chars().take(20).collect();
    let slug = if slug.is_empty() { "profil".to_string() } else { slug };
    let h = hex::encode(Sha1::digest(name.as_bytes()));
    dir.join(format!("hdv_anchor_{slug}_{}.png", &h[..6]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn load_json(v: Value) -> Config {
        let Value::Object(m) = v else { panic!() };
        Config::from_map(&m)
    }

    #[test]
    fn v1_hotkeys_reset_and_types_coerced() {
        let c = load_json(json!({"HOTKEYS": {"sell": "x"}, "MIN_PRICE": "5", "SOUND": 0, "UNDERCUT_VALUE": 2}));
        assert_eq!(c.hotkeys["sell"], "f1");
        assert_eq!(c.min_price, 5);
        assert!(!c.sound);
        assert_eq!(c.undercut_value, 2.0);
        assert!(c.tour_done);
    }

    #[test]
    fn invalid_values_are_ignored() {
        let c = load_json(json!({"CONFIG_VERSION": 7, "MIN_PRICE": "abc", "LOTS": [10, "x", -1, 10, 1],
            "TABLE_REGION": "oops", "HOTKEYS": {"sell": "f6"}, "HUD_SHAPE": "blob"}));
        assert_eq!(c.min_price, 1);
        assert_eq!(c.table_region, None);
        assert_eq!(c.hotkeys["sell"], "f6");
        assert_eq!(c.hotkeys["quit"], "ctrl+alt+q");
        assert_eq!(c.hud_shape, "card");
        assert!(!c.tour_done);
        // liste avec une valeur invalide : défaut (la version Python ignorait seulement « x »)
        assert!(!c.lots.is_empty());
    }

    #[test]
    fn save_then_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("c.json");
        let mut c = Config { table_region: Some(vec![1, 2, 3, 4]), min_price: 7, ..Default::default() };
        c.save(&p).unwrap();
        let back = Config::load(&p);
        assert_eq!(back.table_region, Some(vec![1, 2, 3, 4]));
        assert_eq!(back.min_price, 7);
        assert_eq!(back.profiles["Principal"]["table_region"], json!([1, 2, 3, 4]));
    }

    #[test]
    fn unreadable_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("c.json");
        fs::write(&p, "{ cassé").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        assert!(fs::read_dir(dir.path()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("illisible")));
    }

    #[test]
    fn profiles_switch_keep_their_zones() {
        let mut c = Config { table_region: Some(vec![1, 1, 1, 1]), ..Default::default() };
        c.new_profile("Alt").unwrap();
        c.table_region = Some(vec![9, 9, 9, 9]);
        c.switch_profile("Principal").unwrap();
        assert_eq!(c.table_region, Some(vec![1, 1, 1, 1]));
        c.switch_profile("Alt").unwrap();
        assert_eq!(c.table_region, Some(vec![9, 9, 9, 9]));
        assert!(c.new_profile("alt").is_err());
        c.rename_profile("Alt", "Bis").unwrap();
        assert_eq!(c.profile, "Bis");
        assert!(c.delete_profile("Bis").is_err());
    }

    #[test]
    fn anchor_names_match_python() {
        let d = Path::new("/x");
        assert_eq!(anchor_path_in(d, "Principal"), d.join("hdv_anchor.png"));
        let p = anchor_path_in(d, "Mon perso!");
        let n = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(n.starts_with("hdv_anchor_Mon_perso_") && n.ends_with(".png"), "{n}");
    }
}
