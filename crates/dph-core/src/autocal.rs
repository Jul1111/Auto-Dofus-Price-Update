//! Calibration automatique : trouve l'Hôtel de vente à l'écran et en déduit toutes les zones.
//!
//! L'HDV s'agrandit ou rapetisse d'un bloc (résolution, échelle de l'interface) : un modèle
//! mesuré une fois (`modele_hdv/`) suffit.
//! 1. le bandeau du haut (titre + onglets) est cherché à plusieurs tailles -> position, échelle ;
//! 2. chaque zone est placée à l'échelle, puis recalée sur le texte fixe le plus proche ;
//! 3. la hauteur des lignes de « mes ventes » est mesurée à l'écran.
//!
//! Limite : le modèle vient de Dofus 3 en FRANÇAIS.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::Deserialize;

use crate::config::{anchor_path, Config};
use crate::error::{Error, Result};
use crate::img::{resize_area, resize_cubic, Bgr, Gray, TemplateMatcher};

pub const SCALES: (f64, f64) = (0.45, 2.2);
pub const HEADER_MIN: f32 = 0.55;
pub const LANDMARK_MIN: f32 = 0.55;
pub const LANDMARKS_NEEDED: usize = 3;

#[derive(Deserialize)]
struct RawPart {
    file: String,
    at: [f64; 2],
    #[serde(default)]
    search: [f64; 2],
}

#[derive(Deserialize)]
struct RawZone {
    value: Vec<f64>,
    x: Option<String>,
    y: Option<String>,
}

#[derive(Deserialize)]
struct RawModel {
    header: RawPart,
    row_step: f64,
    landmarks: IndexMap<String, RawPart>,
    zones: IndexMap<String, RawZone>,
}

pub struct Part {
    pub img: Gray,
    pub at: [f64; 2],
    pub search: [f64; 2],
}

pub struct Zone {
    pub value: Vec<f64>,
    pub x: Option<String>,
    pub y: Option<String>,
}

/// Modèle de l'HDV (`modele_hdv/modele.json` + images).
pub struct Model {
    pub header: Part,
    pub row_step: f64,
    pub landmarks: IndexMap<String, Part>,
    pub zones: IndexMap<String, Zone>,
}

/// Dossier du modèle livré avec l'outil (à côté de l'exe, sinon dossier du projet).
pub fn model_dir() -> PathBuf {
    for dir in crate::paths::resource_dirs() {
        let beside = dir.join("modele_hdv");
        if beside.join("modele.json").exists() {
            return beside;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modele_hdv")
}

impl Model {
    pub fn load(dir: &Path) -> Result<Model> {
        let raw: RawModel = serde_json::from_str(&std::fs::read_to_string(dir.join("modele.json"))?)
            .map_err(|e| Error::Other(format!("modèle de l'HDV illisible : {e}")))?;
        let part = |p: RawPart| -> Result<Part> { Ok(Part { img: Gray::load(&dir.join(&p.file))?, at: p.at, search: p.search }) };
        let mut landmarks = IndexMap::new();
        for (k, v) in raw.landmarks {
            landmarks.insert(k, part(v)?);
        }
        Ok(Model {
            header: part(raw.header)?,
            row_step: raw.row_step,
            landmarks,
            zones: raw.zones.into_iter().map(|(k, z)| (k, Zone { value: z.value, x: z.x, y: z.y })).collect(),
        })
    }
}

/// Résultat de la calibration automatique.
#[derive(Clone, Debug, Default)]
pub struct AutoCal {
    pub ok: bool,
    pub message: String,
    pub scale: f64,
    pub score: f64,
    /// Champs de Config à écrire (`table_region` -> [x, y, l, h], `relist_step` -> [n]…).
    pub fields: BTreeMap<String, Vec<i32>>,
    pub found: Vec<String>,
    pub missing: Vec<String>,
}

fn resize(img: &Gray, s: f64) -> Gray {
    let w = ((img.w as f64 * s).round_ties_even() as usize).max(1);
    let h = ((img.h as f64 * s).round_ties_even() as usize).max(1);
    if s < 1.0 {
        resize_area(img, w, h)
    } else {
        resize_cubic(img, w, h)
    }
}

fn match_in(img: &Gray, tpl: &Gray) -> (f32, (usize, usize)) {
    if tpl.h > img.h || tpl.w > img.w || tpl.is_empty() {
        return (-1.0, (0, 0));
    }
    TemplateMatcher::new(img).best(tpl)
}

fn geomspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    (0..n).map(|i| (a.ln() + (b.ln() - a.ln()) * i as f64 / (n - 1) as f64).exp()).collect()
}

fn linspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    (0..n).map(|i| a + (b - a) * i as f64 / (n - 1) as f64).collect()
}

/// Bandeau du haut -> (x, y, échelle, score) dans l'écran (gris), ou `None`.
pub fn find_header(screen: &Gray, model: &Model) -> Option<(f64, f64, f64, f64)> {
    let tpl = &model.header.img;
    let f = 0.5;
    let small = resize(screen, f);
    let matcher = TemplateMatcher::new(&small);
    let mut best = (-1.0f32, 1.0f64, (0usize, 0usize));
    for s in geomspace(SCALES.0, SCALES.1, 80) {
        let t = resize(tpl, s * f);
        if t.w < 24 || t.w > small.w || t.h > small.h {
            continue;
        }
        let (v, loc) = matcher.best(&t);
        if v > best.0 {
            best = (v, s, loc);
        }
    }
    if best.0 < HEADER_MIN - 0.15 {
        return None;
    }
    let (_, s0, (lx, ly)) = best;
    let (cx, cy) = (lx as f64 / f, ly as f64 / f);
    let m = (12.0 + 6.0 * s0).trunc();
    let mut fine = (-1.0f32, s0, (0.0f64, 0.0f64));
    for s in linspace(0.97, 1.03, 49).into_iter().map(|k| k * s0) {
        let t = resize(tpl, s);
        let (x0, y0) = ((cx - m).max(0.0).trunc(), (cy - m).max(0.0).trunc());
        let x1 = (cx + t.w as f64 + m).trunc();
        let y1 = (cy + t.h as f64 + m).trunc();
        let win = screen.crop(x0 as i64, y0 as i64, (x1 - x0) as i64, (y1 - y0) as i64);
        let (v, (x, y)) = match_in(&win, &t);
        if v > fine.0 {
            fine = (v, s, (x0 + x as f64, y0 + y as f64));
        }
    }
    let (v, s, (x, y)) = fine;
    (v >= HEADER_MIN).then_some((x, y, s, v as f64))
}

/// Texte fixe -> (écart x, écart y, score) entre la place prévue et la place réelle.
pub fn find_landmarks(screen: &Gray, model: &Model, ax: f64, ay: f64, s: f64, slack: f64) -> IndexMap<String, (f64, f64, f64)> {
    let mut out = IndexMap::new();
    for (name, lm) in &model.landmarks {
        let t = resize(&lm.img, s);
        let [u, v] = lm.at;
        let (px, py) = (ax + u * s, ay + v * s);
        let mx = lm.search[0] * s + 2.0 + slack * u.abs() * s;
        let my = lm.search[1] * s + 2.0 + slack * v.abs() * s;
        let (x0, y0) = ((px - mx).max(0.0).trunc(), (py - my).max(0.0).trunc());
        let x1 = (px + t.w as f64 + mx).trunc();
        let y1 = (py + t.h as f64 + my).trunc();
        let win = screen.crop(x0 as i64, y0 as i64, (x1 - x0) as i64, (y1 - y0) as i64);
        let (score, (lx, ly)) = match_in(&win, &t);
        if score >= LANDMARK_MIN {
            out.insert(name.clone(), (x0 + lx as f64 - px, y0 + ly as f64 - py, score as f64));
        }
    }
    out
}

/// Moindres carrés pour x = (ax, ay, s) : A x ≈ b, A de 3 colonnes.
fn lstsq3(a: &[[f64; 3]], b: &[f64]) -> [f64; 3] {
    let mut m = [[0f64; 4]; 3];
    for (row, &bv) in a.iter().zip(b) {
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            m[i][3] += row[i] * bv;
        }
    }
    // élimination de Gauss avec pivot
    for c in 0..3 {
        let p = (c..3).max_by(|&i, &j| m[i][c].abs().partial_cmp(&m[j][c].abs()).unwrap()).unwrap();
        m.swap(c, p);
        if m[c][c].abs() < 1e-12 {
            continue;
        }
        for r in 0..3 {
            if r != c {
                let f = m[r][c] / m[c][c];
                for k in c..4 {
                    m[r][k] -= f * m[c][k];
                }
            }
        }
    }
    [0, 1, 2].map(|i| if m[i][i].abs() < 1e-12 { 0.0 } else { m[i][3] / m[i][i] })
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Cadre ajusté : (x, y) du coin du modèle, échelle, et position + échelle de chaque texte fixe.
pub type Frame = (f64, f64, f64, IndexMap<String, (f64, f64, f64)>);

/// Position du titre et échelle ajustées sur tous les textes fixes (moindres carrés).
pub fn fit_frame(screen: &Gray, model: &Model, hx: f64, hy: f64, s0: f64) -> Frame {
    let [hu, hv] = model.header.at;
    let (mut ax, mut ay, mut s) = (hx - hu * s0, hy - hv * s0, s0);
    let mut slack = 0.05;
    for _ in 0..3 {
        let lms = find_landmarks(screen, model, ax, ay, s, slack);
        // (coordonnée modèle, coordonnée écran, axe)
        let mut pts: Vec<(f64, f64, usize)> = vec![(hu, hx, 0), (hv, hy, 1)];
        for (name, &(dx, dy, _)) in &lms {
            let lm = &model.landmarks[name];
            let [u, v] = lm.at;
            if lm.search[0] <= 20.0 {
                pts.push((u, ax + u * s + dx, 0)); // x fiable (pas « lots en vente »)
            }
            pts.push((v, ay + v * s + dy, 1));
        }
        let mut sol = [ax, ay, s];
        for _ in 0..2 {
            let a: Vec<[f64; 3]> = pts.iter().map(|&(m, _, k)| [1.0 - k as f64, k as f64, m]).collect();
            let b: Vec<f64> = pts.iter().map(|p| p.1).collect();
            sol = lstsq3(&a, &b);
            let res: Vec<f64> = a.iter().zip(&b).map(|(r, &bv)| (r[0] * sol[0] + r[1] * sol[1] + r[2] * sol[2] - bv).abs()).collect();
            let lim = 3.0f64.max(2.5 * median(res.clone()));
            let keep: Vec<bool> = res.iter().map(|&r| r <= lim).collect();
            let nkeep = keep.iter().filter(|&&k| k).count();
            if nkeep == keep.len() || nkeep < 4 {
                break;
            }
            pts = pts.into_iter().zip(&keep).filter(|(_, &k)| k).map(|(p, _)| p).collect();
        }
        (ax, ay, s) = (sol[0], sol[1], sol[2]);
        slack = 0.01;
    }
    let lms = find_landmarks(screen, model, ax, ay, s, 0.0);
    (ax, ay, s, lms)
}

/// Hauteur des lignes de « mes ventes » mesurée à l'écran, autour de la 1re ligne (x, y).
pub fn measure_row_step(screen: &Gray, x: i64, y: i64, guess: f64) -> Option<f64> {
    let top = (y as f64 - guess).trunc() as i64;
    let y1 = (y as f64 + 9.0 * guess).trunc() as i64;
    let strip = screen.crop((x - 40).max(0), top.max(0), x + 40 - (x - 40).max(0), y1 - top.max(0));
    if (strip.h as f64) < 4.0 * guess || strip.w < 20 {
        return None;
    }
    let prof: Vec<f64> = (0..strip.h)
        .map(|r| {
            let mut row = strip.data[r * strip.w..(r + 1) * strip.w].to_vec();
            row.sort_unstable();
            let n = row.len();
            if n % 2 == 1 {
                row[n / 2] as f64
            } else {
                (row[n / 2 - 1] as f64 + row[n / 2] as f64) / 2.0
            }
        })
        .collect();
    let (mn, mx) = prof.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let is_row: Vec<bool> = prof.iter().map(|&p| p > (mn + mx) / 2.0).collect();
    let starts: Vec<usize> = (1..is_row.len()).filter(|&i| is_row[i] && !is_row[i - 1]).collect();
    let ok = |a: usize, b: usize| 0.8 * guess <= (b - a) as f64 && (b - a) as f64 <= 1.2 * guess;
    let pairs: Vec<(usize, usize)> = starts.windows(2).map(|w| (w[0], w[1])).filter(|&(a, b)| ok(a, b)).collect();
    if pairs.len() < 3 {
        return None;
    }
    let span = (pairs.last().unwrap().0 - pairs[0].0) + (pairs.last().unwrap().1 - pairs.last().unwrap().0);
    Some(span as f64 / pairs.len() as f64)
}

/// Calcule toutes les zones à partir d'une capture d'écran (`origin` = coin haut-gauche de la
/// capture en coordonnées écran). Ne modifie rien.
pub fn locate(screen_bgr: &Bgr, origin: (i32, i32), model: &Model) -> AutoCal {
    let screen = screen_bgr.to_gray();
    let Some((hx, hy, s, score)) = find_header(&screen, model) else {
        return AutoCal {
            message: "HDV introuvable à l'écran : ouvrir l'Hôtel de vente sur l'onglet « Vente », bien visible \
                      (rien par-dessus). Fonctionne avec Dofus 3 en français."
                .into(),
            ..Default::default()
        };
    };
    let (ax, ay, s, lms) = fit_frame(&screen, model, hx, hy, s);
    let missing: Vec<String> = model.landmarks.keys().filter(|n| !lms.contains_key(*n)).cloned().collect();
    let found: Vec<String> = lms.keys().cloned().collect();
    if lms.len() < LANDMARKS_NEEDED {
        return AutoCal {
            message: format!(
                "HDV reconnu (taille ×{s:.2}) mais ses textes ne correspondent pas ({}/{} retrouvés). La \
                 calibration automatique ne marche qu'avec la même version du jeu, en français, onglet « Vente » \
                 avec un objet sélectionné. Sinon : calibration manuelle.",
                lms.len(),
                model.landmarks.len()
            ),
            scale: s,
            score,
            found,
            missing,
            ..Default::default()
        };
    }
    let (ox, oy) = origin;
    let mut fields = BTreeMap::new();
    for (name, z) in &model.zones {
        let v = &z.value;
        let dx = z.x.as_ref().and_then(|n| lms.get(n)).map_or(0.0, |l| l.0);
        let dy = z.y.as_ref().and_then(|n| lms.get(n)).map_or(0.0, |l| l.1);
        let x = (ax + v[0] * s + dx).round_ties_even() as i32 + ox;
        let y = (ay + v[1] * s + dy).round_ties_even() as i32 + oy;
        let val = if v.len() == 4 {
            vec![x, y, ((v[2] * s).round_ties_even() as i32).max(1), ((v[3] * s).round_ties_even() as i32).max(1)]
        } else {
            vec![x, y]
        };
        fields.insert(name.clone(), val);
    }
    let guess = model.row_step * s;
    let rr = &fields["relist_row"];
    let (rx, ry) = ((rr[0] - ox) as i64, (rr[1] - oy) as i64);
    let step = measure_row_step(&screen, rx, ry, guess).unwrap_or(guess);
    fields.insert("relist_step".into(), vec![step.round_ties_even() as i32]);
    let message = format!(
        "HDV trouvé (taille ×{s:.2} par rapport au modèle, {}/{} textes fixes retrouvés) : toutes les zones sont placées.",
        lms.len(),
        model.landmarks.len()
    );
    AutoCal { ok: true, message, scale: s, score, fields, found, missing }
}

/// Écrit les zones dans le profil actif et enregistre l'image du repère à cette taille.
pub fn apply(cfg: &mut Config, res: &AutoCal, screen: &Bgr, origin: (i32, i32), anchor_file: Option<&Path>) -> Result<()> {
    let serde_json::Value::Object(mut m) = serde_json::to_value(&*cfg).unwrap() else { unreachable!() };
    for (name, v) in &res.fields {
        let val = if name == "relist_step" { serde_json::json!(v[0]) } else { serde_json::json!(v) };
        m.insert(name.to_uppercase(), val);
    }
    *cfg = serde_json::from_value(serde_json::Value::Object(m)).map_err(|e| Error::Other(e.to_string()))?;
    cfg.mine_region = None; // ton prix : lu dans le champ « Prix du lot »
    cfg.click_field = true;
    let a = &res.fields["anchor_region"];
    let crop = screen.crop((a[0] - origin.0) as i64, (a[1] - origin.1) as i64, a[2] as i64, a[3] as i64);
    if !crop.is_empty() {
        let path = anchor_file.map(Path::to_path_buf).unwrap_or_else(|| anchor_path(cfg, None));
        crate::anchor::save_anchor(&crop, &path)?;
    }
    Ok(())
}
