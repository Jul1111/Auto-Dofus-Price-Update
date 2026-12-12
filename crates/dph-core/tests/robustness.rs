//! Lecture sur des captures DÉGRADÉES (flou, bruit, autre échelle d'interface, luminosité),
//! pour vérifier que le prétraitement tient le coup : soit la valeur lue est la bonne,
//! soit la lecture est refusée (jamais un faux prix).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use dph_core::config::Config;
use dph_core::digits::DigitReader;
use dph_core::img::{gaussian_blur, resize_cubic, Bgr, Gray};
use dph_core::ocr::{surer, vote_mine, Ocr, OcrEngine, ScreenRead, MINE_SURE};
use dph_core::screen::ImageScreen;
use dph_core::tesseract::Tesseract;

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

// --- Dégradations (sur chaque canal BGR)

fn per_channel(img: &Bgr, f: impl Fn(&Gray) -> Gray) -> Bgr {
    let chans: Vec<Gray> =
        (0..3).map(|c| f(&Gray { w: img.w, h: img.h, data: img.data.iter().skip(c).step_by(3).copied().collect() })).collect();
    let (w, h) = (chans[0].w, chans[0].h);
    let mut out = Bgr::new(w, h);
    for i in 0..w * h {
        for c in 0..3 {
            out.data[i * 3 + c] = chans[c].data[i];
        }
    }
    out
}

fn blur(img: &Bgr, sigma: f64) -> Bgr {
    per_channel(img, |g| gaussian_blur(g, sigma))
}

fn noise(img: &Bgr, amp: i32) -> Bgr {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut out = img.clone();
    for v in out.data.iter_mut() {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let n = ((s >> 33) % (2 * amp as u64 + 1)) as i32 - amp;
        *v = (*v as i32 + n).clamp(0, 255) as u8;
    }
    out
}

fn levels(img: &Bgr, gain: f64, offset: f64) -> Bgr {
    let mut out = img.clone();
    for v in out.data.iter_mut() {
        *v = (*v as f64 * gain + offset).round().clamp(0.0, 255.0) as u8;
    }
    out
}

fn scaled(img: &Bgr, k: f64) -> Bgr {
    let (w, h) = ((img.w as f64 * k).round() as usize, (img.h as f64 * k).round() as usize);
    per_channel(img, |g| resize_cubic(g, w, h))
}

fn scale_region(r: &[i32; 4], k: f64) -> Vec<i32> {
    r.iter().map(|&v| (v as f64 * k).round() as i32).collect()
}

struct Case {
    label: &'static str,
    k: f64,
    apply: fn(&Bgr) -> Bgr,
}

const CASES: &[Case] = &[
    Case { label: "flou léger", k: 1.0, apply: |i| blur(i, 0.6) },
    Case { label: "bruit ±12", k: 1.0, apply: |i| noise(i, 12) },
    Case { label: "plus sombre", k: 1.0, apply: |i| levels(i, 0.75, 0.0) },
    Case { label: "contraste réduit", k: 1.0, apply: |i| levels(i, 0.7, 30.0) },
    Case { label: "échelle 125 %", k: 1.25, apply: |i| scaled(i, 1.25) },
    Case { label: "échelle 150 %", k: 1.5, apply: |i| scaled(i, 1.5) },
    Case { label: "échelle 90 %", k: 0.9, apply: |i| scaled(i, 0.9) },
];

struct Outcome {
    sr: ScreenRead,
    /// « Ton prix » comme le moteur le retient avant une modification : 1re lecture (ou
    /// relecture si peu sûre), puis vote à 2 contre 1 avec deux autres lectures.
    mine: Option<i64>,
}

fn read(t: &Tesseract, reader: Option<DigitReader>, img: Bgr, p: &Panel, k: f64, tesseract_only: bool) -> Outcome {
    let o = Ocr::new(Arc::new(ImageScreen::new(img)), Some(t.clone()), None);
    if let Some(r) = reader {
        *o.digits.lock().unwrap() = r;
    }
    let r = |i: usize| Some(scale_region(&p.regions[i], k));
    let cfg = Config {
        table_region: r(0),
        qty_region: r(1),
        avg_region: r(2),
        mine_region: r(3),
        fast_digits: !tesseract_only,
        ..Default::default()
    };
    let sr = o.read_screen(&cfg, None, true, tesseract_only).unwrap();
    let first = match &sr.mine_r {
        Some(m) if m.value.is_some() && m.confidence >= MINE_SURE => m.clone(),
        m => surer(m.as_ref(), Some(&o.read_mine_default(&cfg).unwrap())),
    };
    let (mine, _) = vote_mine(&first, &o.mine_second_opinions(&cfg).unwrap(), cfg.min_confidence);
    Outcome { sr, mine }
}

type Values = (BTreeMap<i64, Option<i64>>, Option<i64>, Option<i64>, Option<i64>);

fn expected(p: &Panel) -> Values {
    (p.table.iter().map(|&(l, v)| (l, Some(v))).collect(), Some(p.qty), Some(p.avg), Some(p.mine))
}

fn got(o: &Outcome) -> Values {
    (o.sr.values(), o.sr.selected, o.sr.avg, o.mine)
}

/// Une valeur fausse est un échec ; une valeur refusée (None) est tolérée pour le prix moyen
/// et « ton prix » (le moteur passe alors la ligne), jamais pour le tableau ni la quantité.
fn verdict(g: &Values, e: &Values) -> Result<bool, ()> {
    let wrong = |a: Option<i64>, b: Option<i64>| a.is_some() && a != b;
    if g.0 != e.0 || g.1 != e.1 || wrong(g.2, e.2) || wrong(g.3, e.3) {
        return Err(());
    }
    Ok(g == e)
}

fn run(t: &Tesseract, fast: bool) {
    let mut fails = Vec::new();
    let (mut full, mut quick, mut total) = (0, 0, 0);
    for c in CASES {
        for p in &PANELS {
            let reader = fast.then(|| {
                let mut r = DigitReader::new(None);
                r.load_base();
                r
            });
            let img = (c.apply)(&Bgr::load(&fixture(p.name)).unwrap());
            let o = read(t, reader, img, p, c.k, !fast);
            total += 1;
            quick += (o.sr.engine == OcrEngine::Digits) as usize;
            match verdict(&got(&o), &expected(p)) {
                Ok(all) => full += all as usize,
                Err(()) => {
                    fails.push(format!("{} / {} ({:?}) : lu {:?}, attendu {:?}", c.label, p.name, o.sr.engine, got(&o), expected(p)))
                }
            }
        }
    }
    eprintln!("lues entièrement : {full}/{total}, lectures rapides : {quick}/{total}");
    assert!(fails.is_empty(), "{} échec(s) :\n{}", fails.len(), fails.join("\n"));
}

/// Tesseract seul, sur chaque capture dégradée.
#[test]
fn tesseract_reads_degraded_captures() {
    let Some(t) = tesseract() else { return };
    run(&t, false);
}

/// Lecture rapide avec les modèles fournis : une lecture rapide douteuse doit retomber sur
/// Tesseract, jamais donner un faux prix.
#[test]
fn base_digits_never_wrong_on_degraded_captures() {
    let Some(t) = tesseract() else { return };
    run(&t, true);
}
