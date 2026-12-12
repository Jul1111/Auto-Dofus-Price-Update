//! Moteur de bout en bout sur des captures réelles, souris et clavier simulés.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use dph_core::config::Config;
use dph_core::engine::{Level, Outcome, PriceEngine};
use dph_core::game::Game;
use dph_core::img::{Bgr, Point};
use dph_core::ocr::Ocr;
use dph_core::platform::{Input, Key};
use dph_core::screen::ImageScreen;
use dph_core::tesseract::Tesseract;

#[derive(Default)]
struct FakeInput {
    events: Mutex<Vec<String>>,
    clip: Mutex<Option<String>>,
    /// Simule Windows qui refuse les entrées (jeu lancé en administrateur).
    blocked: AtomicBool,
    /// Fenêtre au premier plan (titre, exe).
    fg: Mutex<Option<(String, String)>>,
}

impl Input for FakeInput {
    fn mouse_position(&self) -> Point {
        (5, 5)
    }
    fn move_to(&self, p: Point) {
        self.events.lock().unwrap().push(format!("move {p:?}"));
    }
    fn click(&self, p: Point) {
        self.events.lock().unwrap().push(format!("click {p:?}"));
    }
    fn scroll_down(&self, n: i32) {
        self.events.lock().unwrap().push(format!("scroll {n}"));
    }
    fn press(&self, k: Key) {
        self.events.lock().unwrap().push(format!("{k:?}"));
    }
    fn clipboard_get(&self) -> Option<String> {
        self.clip.lock().unwrap().clone()
    }
    fn clipboard_set(&self, t: &str) -> bool {
        *self.clip.lock().unwrap() = Some(t.to_string());
        true
    }
    fn foreground(&self) -> Option<(String, String)> {
        self.fg.lock().unwrap().clone()
    }
    fn take_blocked(&self) -> bool {
        self.blocked.load(Ordering::Relaxed)
    }
}

fn fx(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn engine(name: &str, cfg: Config) -> Option<(PriceEngine, Arc<FakeInput>, tempfile::TempDir)> {
    let Ok((t, _)) = Tesseract::setup(&Config::default().tesseract_cmd, None) else {
        eprintln!("tesseract absent, test ignoré");
        return None;
    };
    let ocr = Arc::new(Ocr::new(Arc::new(ImageScreen::new(Bgr::load(&fx(name)).unwrap())), Some(t), None));
    let input = Arc::new(FakeInput::default());
    let mut game = Game::new(ocr, input.clone(), None);
    let dir = tempfile::tempdir().unwrap();
    game.debug_dir = dir.path().join("captures");
    let e = PriceEngine::new(cfg, None, game).with_paths(dir.path().join("h.csv"), Some(dir.path().join("p.json")), None);
    Some((e, input, dir))
}

#[test]
fn sell_pastes_undercut_price() {
    let cfg = Config {
        table_region: Some(vec![48, 242, 144, 138]),
        qty_region: Some(vec![18, 12, 82, 24]),
        auto_paste: true,
        fast_digits: false,
        ..Default::default()
    };
    let Some((e, input, dir)) = engine("hdv_vente.png", cfg) else { return };
    let r = e.sell(false);
    assert_eq!(r.level, Level::Ok, "{}", r.message);
    assert_eq!((r.lot, r.new_price), (Some(1), Some(34)));
    assert_eq!(r.outcome, Outcome::None, "collé seulement : pas « mis en vente »");
    assert!(r.message.contains("Lu: 35 -> 34"), "{}", r.message);
    let ev = input.events.lock().unwrap().clone();
    assert_eq!(ev.first().map(String::as_str), Some("End"));
    assert_eq!(ev.last().map(String::as_str), Some("CtrlV"));
    assert!(!ev.contains(&"Enter".to_string()), "jamais validé sans auto_validate");
    let hist = std::fs::read_to_string(dir.path().join("h.csv")).unwrap();
    assert!(hist.lines().nth(1).unwrap().contains(",sell,1,1,35,"), "{hist}");
}

#[test]
fn second_press_on_own_price_keeps_it() {
    let cfg = Config {
        table_region: Some(vec![48, 242, 144, 138]),
        qty_region: Some(vec![18, 12, 82, 24]),
        fast_digits: false,
        ..Default::default()
    };
    let Some((e, _input, _dir)) = engine("hdv_vente.png", cfg) else { return };
    // 35 est une de tes ventes (même lot, objet non reconnu : mémoire courte)
    e.my_prices.add(None, 1, Some(35), true, None);
    let r = e.sell(false);
    assert_eq!(r.new_price, Some(35), "{}", r.message);
    assert!(r.message.contains("(prix déjà en vente)"));
}

#[test]
fn relist_never_validates_a_wrong_field() {
    // Le champ affiche toujours 774 (capture figée) : le prix collé (759) n'est pas relu,
    // « Modifier » ne doit JAMAIS être pressé.
    let cfg = Config {
        table_region: Some(vec![30, 462, 180, 128]),
        qty_region: Some(vec![16, 229, 90, 22]),
        avg_region: Some(vec![14, 331, 60, 20]),
        mine_region: Some(vec![16, 172, 125, 22]),
        modify_button: Some(vec![300, 380]),
        floor_ratio: 0.0,
        fast_digits: false,
        ..Default::default()
    };
    let Some((e, input, _dir)) = engine("hdv_mesventes.png", cfg) else { return };
    let r = e.relist();
    assert_eq!(r.level, Level::Warn, "{}", r.message);
    assert!(r.message.contains("prix actuel 774 | moins cher 760 -> 759"), "{}", r.message);
    assert!(r.message.contains("PAS modifié"), "{}", r.message);
    assert_ne!(r.outcome, Outcome::Modified);
    assert!(!input.events.lock().unwrap().iter().any(|e| e == "click (300, 380)"));
}

#[test]
fn missing_calibration_is_explained() {
    let Some((e, _i, _d)) = engine("hdv_vente.png", Config::default()) else { return };
    let r = e.sell(false);
    assert_eq!(r.level, Level::Error);
    assert_eq!(r.hint, "Tableau à calibrer");
}

fn sell_cfg() -> Config {
    Config {
        table_region: Some(vec![48, 242, 144, 138]),
        qty_region: Some(vec![18, 12, 82, 24]),
        auto_paste: true,
        fast_digits: false,
        ..Default::default()
    }
}

#[test]
fn auto_validate_reports_listed() {
    let Some((e, input, _dir)) = engine("hdv_vente.png", Config { auto_validate: true, ..sell_cfg() }) else { return };
    let r = e.sell(false);
    assert_eq!(r.level, Level::Ok, "{}", r.message);
    assert_eq!(r.outcome, Outcome::Listed, "{}", r.message);
    assert_eq!(input.events.lock().unwrap().last().map(String::as_str), Some("Enter"));
}

#[test]
fn suspect_price_is_copied_only() {
    // Confiance exigée impossible : prix suspect, rien n'est collé ni validé.
    let Some((e, input, _dir)) = engine("hdv_vente.png", Config { min_confidence: 101.0, auto_validate: true, ..sell_cfg() }) else {
        return;
    };
    let r = e.sell(false);
    assert_eq!(r.outcome, Outcome::Suspect, "{}", r.message);
    assert!(r.message.contains("Copié seulement."), "{}", r.message);
    assert!(input.events.lock().unwrap().is_empty(), "aucune touche envoyée");
}

#[test]
fn blocked_input_is_reported_and_never_validated() {
    let Some((e, input, _dir)) = engine("hdv_vente.png", Config { auto_validate: true, ..sell_cfg() }) else { return };
    input.blocked.store(true, Ordering::Relaxed);
    let r = e.sell(false);
    assert_eq!(r.level, Level::Error, "{}", r.message);
    assert!(r.message.contains("administrateur"), "{}", r.message);
    assert_ne!(r.outcome, Outcome::Listed);
    assert!(!input.events.lock().unwrap().contains(&"Enter".to_string()));
}

#[test]
fn auto_profile_follows_the_character_in_front() {
    let mut cfg = Config { auto_profile: true, ..Default::default() };
    let data = cfg.profile_data();
    cfg.profiles.insert("Mule".into(), data.clone());
    cfg.profiles.insert("Principal".into(), data);
    let Some((e, input, _dir)) = engine("hdv_vente.png", cfg) else { return };
    let set_fg = |title: &str, exe: &str| *input.fg.lock().unwrap() = Some((title.into(), exe.into()));

    // L'outil lui-même au premier plan : rien.
    set_fg("Dofus Price Helper", "dofus-price-helper.exe");
    assert_eq!(e.auto_profile(), None);
    // Personnage « Mule » : le profil du même nom est activé et associé.
    set_fg("Mule - Cra - 3.1 - Release", "Dofus.exe");
    assert_eq!(e.auto_profile().as_deref(), Some("[Profil] « Mule » activé pour Mule."));
    let c = e.config();
    assert_eq!((c.profile.as_str(), c.character_profiles.get("Mule").map(String::as_str)), ("Mule", Some("Mule")));
    assert_eq!(e.auto_profile(), None, "déjà actif : rien à faire");
    // Autre personnage associé à « Principal ».
    e.update_config(|c| {
        c.character_profiles.insert("Perso".into(), "Principal".into());
    });
    set_fg("Perso - Iop - 3.1 - Release", "Dofus.exe");
    assert!(e.auto_profile().is_some());
    assert_eq!(e.config().profile, "Principal");
    // Choix à la main : associé au personnage en cours.
    let mut c = e.config();
    c.switch_profile("Mule").unwrap();
    assert_eq!(e.link_character(&mut c).as_deref(), Some("Perso"));
    assert_eq!(c.character_profiles.get("Perso").map(String::as_str), Some("Mule"));
    // Désactivé : le personnage est noté, le profil ne change pas.
    e.update_config(|c| c.auto_profile = false);
    set_fg("Mule - Cra - 3.1 - Release", "Dofus.exe");
    assert_eq!(e.auto_profile(), None);
    assert_eq!((e.config().profile.as_str(), e.character().as_deref()), ("Principal", Some("Mule")));
}
