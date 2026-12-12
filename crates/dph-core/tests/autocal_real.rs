//! Calibration automatique sur de vraies captures de l'HDV à plusieurs tailles
//! (mêmes cas que tests/test_autocal.py), puis lecture des zones trouvées.

use std::path::PathBuf;
use std::sync::Arc;

use dph_core::autocal::{self, Model};
use dph_core::config::{region, Config};
use dph_core::img::Bgr;
use dph_core::my_prices::item_key;
use dph_core::ocr::Ocr;
use dph_core::screen::ImageScreen;
use dph_core::tesseract::Tesseract;

fn fx(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures").join(name)
}

const OFFSET: (usize, usize) = (700, 300);

fn fake_screen(name: &str) -> Bgr {
    let img = Bgr::load(&fx(name)).unwrap();
    let mut s = Bgr::new(2560, 1440);
    let mut seed = 1u32;
    for v in s.data.iter_mut() {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        *v = ((seed >> 16) % 60) as u8;
    }
    for y in 0..img.h {
        let d = ((y + OFFSET.1) * s.w + OFFSET.0) * 3;
        s.data[d..d + img.w * 3].copy_from_slice(&img.data[y * img.w * 3..(y + 1) * img.w * 3]);
    }
    s
}

fn model() -> Model {
    Model::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modele_hdv")).unwrap()
}

#[test]
fn item_keys_match_python() {
    let keys: Vec<Option<String>> =
        ["nom_b5958d42.png", "nom_fd90eefb.png", "nom_660bbef6.png"].iter().map(|f| item_key(Some(&Bgr::load(&fx(f)).unwrap()))).collect();
    assert_eq!(keys.iter().map(|k| k.as_deref().unwrap()).collect::<Vec<_>>(), PY_KEYS);
}

const PY_KEYS: [&str; 3] = ["7863d1c727208700", "839621cfbeddce28", "734d0c67a9d1924a"];

#[test]
fn reference_capture_gives_manual_calibration() {
    let m = model();
    let res = autocal::locate(&fake_screen("hdv_echelles/2560x1440_90.png"), (0, 0), &m);
    assert!(res.ok, "{}", res.message);
    assert!((res.scale - 1.0).abs() < 0.03);
    let (x, y) = (OFFSET.0 as i32, OFFSET.1 as i32);
    let f = &res.fields;
    assert_eq!(f["anchor_region"], vec![x + 303, y + 18, 149, 16]);
    assert_eq!(f["price_field"], vec![x + 79, y + 195]);
    assert_eq!(f["modify_button"], vec![x + 178, y + 387]);
    assert_eq!(f["table_region"], vec![x + 62, y + 480, 155, 125]);
    assert!((f["relist_row"][1] - (y + 190)).abs() <= 2);
    assert!([49, 50].contains(&f["relist_step"][0]));
}

#[test]
fn nothing_found_on_empty_screen() {
    let mut s = Bgr::new(1920, 1080);
    let mut seed = 2u32;
    for v in s.data.iter_mut() {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        *v = ((seed >> 16) % 80) as u8;
    }
    let res = autocal::locate(&s, (0, 0), &model());
    assert!(!res.ok && res.message.contains("français"));
}

#[test]
fn finds_all_scales_and_zones_read_correctly() {
    let tess = Tesseract::setup(&Config::default().tesseract_cmd, None).ok().map(|t| t.0);
    let m = model();
    let sale: &[(i64, i64)] = &[(1, 1989), (10, 39999), (100, 159996), (1000, 1599960)];
    // (capture, échelle, ventes, position du titre, prix lu, prix moyen)
    type Case = (&'static str, f64, &'static [(i64, i64)], (i64, i64), i64, i64);
    let cases: [Case; 6] = [
        ("hdv_echelles/2560x1440_90.png", 1.0, sale, (113, 210), 1989, 2092),
        ("hdv_echelles/2560x1440_80.png", 0.876, sale, (106, 210), 1989, 2092),
        ("hdv_echelles/2560x1440_100.png", 1.124, sale, (106, 210), 1989, 2092),
        ("hdv_echelles/1920x1080_90.png", 1.0, sale, (113, 210), 1989, 2092),
        ("hdv_echelles/1920x1200_90.png", 0.90, sale, (108, 210), 1989, 2092),
        ("hdv_mesventes.png", 1.0, &[(1, 760), (10, 6999), (100, 83199), (1000, 844000)], (51, 104), 774, 1189),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (name, scale, values, counter, mine, avg) in cases {
        let screen = fake_screen(name);
        let t0 = std::time::Instant::now();
        let res = autocal::locate(&screen, (0, 0), &m);
        eprintln!("{name}: {:.2} s", t0.elapsed().as_secs_f64());
        assert!(res.ok, "{name}: {}", res.message);
        assert!((res.scale - scale).abs() <= 0.03, "{name}: échelle {}", res.scale);
        assert!(res.found.len() >= 4, "{name}");
        let mut cfg = Config { mine_region: Some(vec![1, 2, 3, 4]), ..Default::default() };
        let anchor = dir.path().join("a.png");
        autocal::apply(&mut cfg, &res, &screen, (0, 0), Some(&anchor)).unwrap();
        assert_eq!(cfg.mine_region, None);
        let a = region(&cfg.anchor_region).unwrap();
        let tpl = Bgr::load(&anchor).unwrap();
        assert!(dph_core::anchor::anchor_score(&screen.crop(a.0 as i64, a.1 as i64, a.2 as i64, a.3 as i64), &tpl) > 0.99);
        let Some(t) = tess.clone() else { continue };
        let o = Ocr::new(Arc::new(ImageScreen::new(screen)), Some(t), None);
        let cfg = Config { fast_digits: false, ..cfg };
        let sr = o.read_screen(&cfg, None, true, false).unwrap();
        let exp: std::collections::BTreeMap<i64, Option<i64>> = values.iter().map(|&(l, v)| (l, Some(v))).collect();
        assert_eq!(sr.values(), exp, "{name}");
        assert_eq!((sr.selected, sr.avg), (Some(1), Some(avg)), "{name}");
        let mut got = sr.mine_r.clone().unwrap();
        if got.value.is_none() || got.confidence < dph_core::ocr::MINE_SURE {
            got = dph_core::ocr::surer(Some(&got), Some(&o.read_mine_default(&cfg).unwrap()));
        }
        assert_eq!(got.value, Some(mine), "{name}");
        assert_eq!(o.read_mine_default(&cfg).unwrap().value, Some(mine), "{name}");
        assert_eq!(o.read_counter(&cfg).unwrap(), Some(counter), "{name}");
    }
}
