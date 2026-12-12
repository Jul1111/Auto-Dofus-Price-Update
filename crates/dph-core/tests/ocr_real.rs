//! OCR de bout en bout sur des captures réelles de l'HDV (tests/fixtures), avec le vrai
//! Tesseract. Mêmes cas et mêmes valeurs attendues que tests/test_ocr_real.py.
//! Ignoré (avec un message) si Tesseract n'est pas installé.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use dph_core::config::Config;
use dph_core::img::{rect_from_points, Bgr, Region};
use dph_core::ocr::{self, parse_number, preprocess, Ocr, OcrEngine};
use dph_core::screen::ImageScreen;
use dph_core::tesseract::{ocr_args, Tesseract};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures").join(name)
}

fn tesseract() -> Option<Tesseract> {
    match Tesseract::setup(&Config::default().tesseract_cmd, None) {
        Ok((t, _)) => Some(t),
        Err(e) => {
            eprintln!("tesseract absent, test ignoré : {e}");
            None
        }
    }
}

fn ocr_on(name: &str) -> Option<(Ocr, usize, usize)> {
    let t = tesseract()?;
    let img = Bgr::load(&fixture(name)).unwrap();
    let (w, h) = (img.w, img.h);
    Some((Ocr::new(Arc::new(ImageScreen::new(img)), Some(t), None), w, h))
}

fn v(r: Region) -> Option<Vec<i32>> {
    Some(vec![r.0, r.1, r.2, r.3])
}

fn prices(p: &[(i64, i64)]) -> BTreeMap<i64, Option<i64>> {
    p.iter().map(|&(l, v)| (l, Some(v))).collect()
}

const QTY: ((i32, i32), (i32, i32)) = ((18, 12), (100, 36));

#[test]
fn reads_real_hdv_table() {
    let cases = [
        ((48, 242), (192, 380)), // précis : colonnes Lot + Prix, sans icônes
        ((48, 242), (208, 380)), // inclut les icônes kamas
        ((10, 242), (192, 380)), // inclut les icônes objet
        ((8, 236), (215, 384)),  // large partout
        ((48, 230), (192, 372)), // décalé vers le haut
    ];
    let Some((o, ..)) = ocr_on("hdv_vente.png") else { return };
    for (p1, p2) in cases {
        let cfg = Config {
            table_region: v(rect_from_points(p1, p2)),
            qty_region: v(rect_from_points(QTY.0, QTY.1)),
            fast_digits: false,
            ..Default::default()
        };
        let sr = o.read_screen(&cfg, None, false, false).unwrap();
        assert_eq!(sr.values(), prices(&[(1, 35), (10, 184), (100, 1789), (1000, 17875)]), "{p1:?} {p2:?}");
        assert_eq!(sr.selected, Some(1));
        assert!(sr.prices.values().all(|r| r.confidence >= cfg.min_confidence));
    }
}

#[test]
fn missing_row_does_not_shift() {
    let Some((o, ..)) = ocr_on("hdv_vente.png") else { return };
    let cfg = Config { table_region: v(rect_from_points((48, 242), (192, 345))), fast_digits: false, ..Default::default() };
    assert_eq!(o.read_screen(&cfg, None, false, false).unwrap().values(), prices(&[(1, 35), (10, 184), (100, 1789)]));
}

#[test]
fn reads_table_with_item_icons() {
    let Some((o, ..)) = ocr_on("hdv_corne.png") else { return };
    for (p1, p2) in [((50, 242), (195, 380)), ((10, 235), (227, 385)), ((5, 230), (234, 389))] {
        let cfg = Config { table_region: v(rect_from_points(p1, p2)), fast_digits: false, ..Default::default() };
        assert_eq!(
            o.read_screen(&cfg, None, false, false).unwrap().values(),
            prices(&[(1, 27), (10, 248), (100, 2390), (1000, 28570)]),
            "{p1:?} {p2:?}"
        );
    }
}

const SMALL: [(&str, (i64, i64), i64); 4] =
    [("bois", (12, 98), 16), ("scalp", (12, 100), 967), ("cuir", (17, 100), 81), ("corne", (21, 100), 18)];

#[test]
fn reads_real_counter_and_avg() {
    for (item, counter, avg) in SMALL {
        let Some((o, w, h)) = ocr_on(&format!("compteur_{item}.png")) else { return };
        let cfg = Config { count_region: Some(vec![0, 0, w as i32, h as i32]), ..Default::default() };
        assert_eq!(o.read_counter(&cfg).unwrap(), Some(counter), "compteur {item}");

        let (o, w, h) = ocr_on(&format!("prixmoyen_{item}.png")).unwrap();
        let r = Some(vec![0, 0, w as i32, h as i32]);
        let cfg = Config { table_region: r.clone(), avg_region: r, fast_digits: false, ..Default::default() };
        assert_eq!(o.read_screen(&cfg, None, false, false).unwrap().avg, Some(avg), "prix moyen {item}");
    }
}

#[test]
fn reads_real_own_price_highlighted() {
    let Some((o, w, h)) = ocr_on("tonprix_laine.png") else { return };
    let cfg = Config { mine_region: Some(vec![0, 0, w as i32, h as i32]), ..Default::default() };
    let r = o.read_mine_default(&cfg).unwrap();
    assert_eq!(r.value, Some(774));
    assert!(r.confidence >= 60.0);
    assert_eq!(o.mine_second_opinions(&cfg).unwrap()[0].value, Some(774));
}

#[test]
fn reads_quantity_with_dropdown_frame() {
    for (name, allowed) in [("quantite_grisee.png", vec![Some(1)]), ("quantite_vente.png", vec![Some(1), None])] {
        let Some(t) = tesseract() else { return };
        let img = Bgr::load(&fixture(name)).unwrap();
        let q = preprocess(&img, 2);
        let d = t.image_to_data(&q, &ocr_args()).unwrap();
        assert!(allowed.contains(&parse_number(&d, (0, q.h)).value), "{name}");
    }
}

#[test]
fn reads_own_price_in_same_ocr_call() {
    let Some((o, ..)) = ocr_on("hdv_mesventes.png") else { return };
    let cfg = Config {
        table_region: Some(vec![30, 462, 180, 128]),
        qty_region: Some(vec![16, 229, 90, 22]),
        avg_region: Some(vec![14, 331, 60, 20]),
        mine_region: Some(vec![16, 172, 125, 22]),
        fast_digits: false,
        ..Default::default()
    };
    let sr = o.read_screen(&cfg, None, true, false).unwrap();
    assert_eq!(sr.mine_r.as_ref().unwrap().value, Some(774));
    assert_eq!((sr.selected, sr.avg, sr.values()[&1]), (Some(1), Some(1189), Some(760)));
}

#[test]
fn reads_table_with_pale_item_icons() {
    let Some((o, w, h)) = ocr_on("tableau_laine_celeste.png") else { return };
    let cfg = Config { table_region: Some(vec![0, 0, w as i32, h as i32]), fast_digits: false, ..Default::default() };
    assert_eq!(o.read_screen(&cfg, None, false, false).unwrap().values(), prices(&[(1, 149), (10, 1499), (100, 22294)]));
}

#[test]
fn reads_field_with_text_caret() {
    let Some((o, ..)) = ocr_on("champ_curseur.png") else { return };
    let cfg = Config { price_field: Some(vec![145, 35]), ..Default::default() };
    assert_eq!(o.read_mine_default(&cfg).unwrap().value, Some(496));
    assert_eq!(o.mine_second_opinions(&cfg).unwrap()[0].value, Some(496));
}

#[test]
fn second_readings_still_read_real_captures() {
    let Some((o, ..)) = ocr_on("hdv_mesventes.png") else { return };
    let cfg = Config {
        table_region: Some(vec![30, 462, 180, 128]),
        qty_region: Some(vec![16, 229, 90, 22]),
        mine_region: Some(vec![16, 172, 125, 22]),
        fast_digits: false,
        ..Default::default()
    };
    let sr = o.table_second_read(&cfg, OcrEngine::Tesseract).unwrap();
    assert_eq!(sr.values(), prices(&[(1, 760), (10, 6999), (100, 83199), (1000, 844000)]));
    assert_eq!(sr.selected, Some(1));
    assert_eq!(o.mine_second_opinions(&cfg).unwrap()[0].value, Some(774));
}

// --- Lecture rapide des chiffres (apprise sur Tesseract)

struct Panel {
    name: &'static str,
    regions: [[i32; 4]; 4], // table, qty, avg, mine
    table: &'static [(i64, i64)],
    qty: i64,
    avg: i64,
    mine: i64,
}

const PANELS: [Panel; 4] = [
    Panel {
        name: "hdv_mesventes.png",
        regions: [[30, 462, 180, 128], [16, 229, 90, 22], [14, 331, 60, 20], [16, 172, 125, 22]],
        table: &[(1, 760), (10, 6999), (100, 83199), (1000, 844000)],
        qty: 1,
        avg: 1189,
        mine: 774,
    },
    Panel {
        name: "hdv_mesventes_celeste.png",
        regions: [[16, 466, 215, 138], [20, 238, 110, 24], [18, 342, 60, 20], [20, 182, 130, 26]],
        table: &[(1, 149), (10, 1499), (100, 22294)],
        qty: 10,
        avg: 282,
        mine: 1662,
    },
    Panel {
        name: "hdv_mesventes_cuir.png",
        regions: [[38, 466, 215, 138], [42, 238, 90, 24], [40, 342, 60, 20], [40, 180, 130, 26]],
        table: &[(1, 49), (10, 738), (100, 8989), (1000, 89999)],
        qty: 1,
        avg: 81,
        mine: 49,
    },
    Panel {
        name: "hdv_mesventes_cuivre.png",
        regions: [[32, 475, 216, 138], [42, 243, 108, 23], [36, 342, 60, 22], [40, 169, 667, 513]],
        table: &[(1, 76), (10, 629), (100, 4367), (1000, 43677)],
        qty: 1,
        avg: 51,
        mine: 76,
    },
];

/// Plusieurs captures lues avec le MÊME lecteur de chiffres (comme l'outil).
struct Session {
    t: Tesseract,
    reader: Option<dph_core::digits::DigitReader>,
}

impl Session {
    fn read(&mut self, name: &str, cfg: &Config, with_mine: bool) -> ocr::ScreenRead {
        let img = Bgr::load(&fixture(name)).unwrap();
        let o = Ocr::new(Arc::new(ImageScreen::new(img)), Some(self.t.clone()), None);
        *o.digits.lock().unwrap() = self.reader.take().unwrap();
        let sr = o.read_screen(cfg, None, with_mine, false).unwrap();
        self.reader = Some(o.digits.into_inner().unwrap());
        sr
    }

    fn panel(&mut self, p: &Panel) -> ocr::ScreenRead {
        let r = |i: usize| Some(p.regions[i].to_vec());
        let cfg = Config { table_region: r(0), qty_region: r(1), avg_region: r(2), mine_region: r(3), ..Default::default() };
        self.read(p.name, &cfg, true)
    }

    fn train_extra(&mut self) {
        for (name, p1, p2) in [("hdv_vente.png", (48, 242), (192, 380)), ("hdv_corne.png", (50, 242), (195, 380))] {
            self.read(name, &Config { table_region: v(rect_from_points(p1, p2)), ..Default::default() }, false);
        }
    }
}

fn check(p: &Panel, sr: &ocr::ScreenRead) {
    assert_eq!(sr.values(), prices(p.table), "{}", p.name);
    assert_eq!((sr.selected, sr.avg, sr.mine_r.as_ref().unwrap().value), (Some(p.qty), Some(p.avg), Some(p.mine)), "{}", p.name);
}

#[test]
fn fast_digits_learn_then_read() {
    let Some(t) = tesseract() else { return };
    let mut s = Session { t, reader: Some(dph_core::digits::DigitReader::new(None)) };
    for _ in 0..2 {
        s.train_extra();
        for p in &PANELS {
            s.panel(p);
        }
    }
    assert!(s.reader.as_ref().unwrap().ready(), "chiffres appris : {:?}", s.reader.as_ref().unwrap().known());
    let mut fast = 0;
    for p in &PANELS {
        let sr = s.panel(p);
        fast += (sr.engine == OcrEngine::Digits) as usize;
        check(p, &sr);
    }
    assert!(fast >= PANELS.len() - 1, "lectures rapides : {fast}");
}

#[test]
#[allow(clippy::needless_range_loop)] // held_out sert aussi à comparer les indices
fn fast_digits_never_wrong_on_unseen_panel() {
    let Some(t) = tesseract() else { return };
    for held_out in 0..PANELS.len() {
        let mut s = Session { t: t.clone(), reader: Some(dph_core::digits::DigitReader::new(None)) };
        for _ in 0..2 {
            s.train_extra();
            for (i, p) in PANELS.iter().enumerate() {
                if i != held_out {
                    s.panel(p);
                }
            }
        }
        let sr = s.panel(&PANELS[held_out]);
        check(&PANELS[held_out], &sr);
    }
}

/// Régénère assets/digits_base.npz (modèles fournis avec l'outil) depuis les captures.
/// `cargo test -p dph-core --release --test ocr_real -- --ignored generate_base_digits`
#[test]
#[ignore]
fn generate_base_digits() {
    let t = tesseract().expect("tesseract requis");
    let mut s = Session { t, reader: Some(dph_core::digits::DigitReader::new(None)) };
    for _ in 0..3 {
        s.train_extra();
        for p in &PANELS {
            s.panel(p);
        }
    }
    let mut r = s.reader.take().unwrap();
    assert!(r.ready(), "chiffres appris : {:?}", r.known());
    r.path = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/digits_base.npz"));
    r.save();
    eprintln!("modèles : {:?}, bruit : {}", r.samples.iter().map(Vec::len).collect::<Vec<_>>(), r.noise.len());
}

#[test]
fn base_digits_read_every_panel() {
    let Some(t) = tesseract() else { return };
    let mut r = dph_core::digits::DigitReader::new(None);
    assert!(r.load_base() == 10 && r.ready(), "modèles fournis incomplets : {:?}", r.known());
    let mut s = Session { t, reader: Some(r) };
    let mut fast = 0;
    for p in &PANELS {
        let sr = s.panel(p);
        fast += (sr.engine == OcrEngine::Digits) as usize;
        check(p, &sr);
    }
    assert_eq!(fast, PANELS.len(), "lectures rapides dès le départ");
}
