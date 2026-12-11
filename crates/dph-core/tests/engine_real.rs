//! Moteur de bout en bout sur des captures réelles, souris et clavier simulés.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use dph_core::config::Config;
use dph_core::engine::{Level, PriceEngine};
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
        None
    }
}

fn fx(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures").join(name)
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
    let cfg = Config { table_region: Some(vec![48, 242, 144, 138]), qty_region: Some(vec![18, 12, 82, 24]), fast_digits: false, ..Default::default() };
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
    assert!(!input.events.lock().unwrap().iter().any(|e| e == "click (300, 380)"));
}

#[test]
fn missing_calibration_is_explained() {
    let Some((e, _i, _d)) = engine("hdv_vente.png", Config::default()) else { return };
    let r = e.sell(false);
    assert_eq!(r.level, Level::Error);
    assert_eq!(r.hint, "Tableau à calibrer");
}
