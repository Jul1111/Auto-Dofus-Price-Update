//! Lecture de l'écran : prétraitement, Tesseract, lecteur de chiffres, champ « ton prix ».

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use indexmap::IndexMap;

use crate::config::{point, region, Config};
use crate::digits::DigitReader;
use crate::error::Result;
use crate::img::{self, components, dilate3, median_u8, otsu_threshold, resize_cubic, Bgr, Gray, Region};
use crate::pricing::Prices;
use crate::screen::Screen;
use crate::sync::LockExt;
use crate::tesseract::{count_args, ocr_args, OcrData, Tesseract};

pub const BORDER: usize = 10;
/// F3 : relectures max si le tableau n'est pas encore chargé (~1 s).
pub const RELIST_READ_TRIES: usize = 8;
/// 1 lecture rapide sur 25 est recontrôlée par Tesseract.
pub const CROSS_CHECK_EVERY: usize = 25;
/// Confiance (%) sous laquelle ton prix est relu autrement (niveaux de gris).
pub const MINE_SURE: f64 = 90.0;
/// « Ton prix » relu plus grand : pas la même image que la 1re lecture.
pub const SECOND_OPINION_SCALE: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub value: Option<i64>,
    /// 0-100, -1 si rien lu.
    pub confidence: f64,
    pub raw: String,
}

impl Reading {
    pub fn none() -> Self {
        Self { value: None, confidence: -1.0, raw: String::new() }
    }

    pub fn new(value: Option<i64>, confidence: f64) -> Self {
        Self { value, confidence, raw: String::new() }
    }
}

/// Moteur de lecture utilisé (statistiques, journal).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum OcrEngine {
    #[default]
    None,
    /// Lecture rapide (chiffres appris).
    Digits,
    Tesseract,
}

impl OcrEngine {
    pub fn label(self) -> &'static str {
        match self {
            OcrEngine::None => "",
            OcrEngine::Digits => "chiffres",
            OcrEngine::Tesseract => "tesseract",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScreenRead {
    pub prices: BTreeMap<i64, Reading>,
    /// Quantité sélectionnée (`None` = non lue).
    pub selected: Option<i64>,
    pub selected_raw: String,
    /// « Prix moyen » (par objet).
    pub avg: Option<i64>,
    /// Compteur (n, max), rempli par le test de lecture.
    pub listed: Option<(i64, i64)>,
    /// Ton prix (mes ventes), rempli par le test de lecture.
    pub mine: Option<i64>,
    /// Ton prix lu dans le même appel OCR (mes ventes).
    pub mine_r: Option<Reading>,
    pub engine: OcrEngine,
}

impl ScreenRead {
    pub fn values(&self) -> Prices {
        self.prices.iter().map(|(&l, r)| (l, r.value)).collect()
    }
}

// --------------------------------------------------------------------------------------------
// Prétraitement
// --------------------------------------------------------------------------------------------

/// Niveaux de gris, agrandissement, binarisation Otsu, texte NOIR sur BLANC, bordure blanche.
pub fn preprocess(src: &Bgr, scale: usize) -> Gray {
    let mut gray = src.to_gray();
    // Texte Dofus = blanc/gris (peu saturé). Icônes kamas (jaune) et objets (couleurs) :
    // remplacées par le fond, sinon l'icône kamas est lue comme un « 4 ».
    let (s, v) = src.sat_val();
    let colored: Vec<bool> = s.iter().zip(&v).map(|(&s, &v)| s > 80 && v > 60).collect();
    // Points colorés isolés (bruit, bords de chiffres sur une capture dégradée) : ce ne sont
    // pas des icônes, et les effacer rongerait les chiffres.
    let colored = drop_small(&colored, src.w, src.h, 12);
    // + contour gris des icônes (anticrénelage)
    let colored = dilate3(&colored, src.w, src.h);
    if colored.iter().any(|&c| c) && colored.iter().any(|&c| !c) {
        let m = median_u8(gray.data.iter().zip(&colored).filter(|(_, &c)| !c).map(|(g, _)| g)).unwrap();
        for (g, &c) in gray.data.iter_mut().zip(&colored) {
            if c {
                *g = m;
            }
        }
    }
    let up = resize_cubic(&gray, gray.w * scale, gray.h * scale);
    let (t, mut th) = up.otsu();
    if th.mean() > 255.0 * 0.3 {
        // Otsu a séparé le fond d'un CADRE gris au lieu du texte : 2e seuil parmi les pixels clairs.
        let bright: Vec<u8> = up.data.iter().copied().filter(|&p| p as f64 > t).collect();
        if !bright.is_empty() {
            let t2 = otsu_threshold(&bright) as f64;
            let th2 = up.threshold(t2);
            let m = th2.mean() / 255.0;
            if 0.002 < m && m < 0.3 {
                th = th2;
            }
        }
    }
    if th.mean() < 127.0 {
        th = th.inverted(); // fond sombre majoritaire
    }
    let th = drop_big_blobs(th, scale);
    let th = drop_specks(th, scale);
    th.with_border(BORDER, 255)
}

/// Ne garde que les taches d'au moins `min_area` pixels.
fn drop_small(mask: &[bool], w: usize, h: usize, min_area: usize) -> Vec<bool> {
    let (blobs, labels) = components(mask, w, h, true);
    if blobs.iter().all(|b| b.area >= min_area) {
        return mask.to_vec();
    }
    labels.iter().map(|&l| l > 0 && blobs[l as usize - 1].area >= min_area).collect()
}

/// Efface les points d'encre isolés (bruit) : bien plus petits que le point d'un chiffre.
fn drop_specks(mut th: Gray, scale: usize) -> Gray {
    let ink: Vec<bool> = th.data.iter().map(|&v| v == 0).collect();
    let keep = drop_small(&ink, th.w, th.h, (scale * scale).max(4));
    for (p, (&i, &k)) in th.data.iter_mut().zip(ink.iter().zip(&keep)) {
        if i && !k {
            *p = 255;
        }
    }
    th
}

/// Efface les taches noires trop grandes pour être un chiffre (icônes pâles, traits).
fn drop_big_blobs(mut th: Gray, scale: usize) -> Gray {
    let ink: Vec<bool> = th.data.iter().map(|&v| v == 0).collect();
    let (blobs, labels) = components(&ink, th.w, th.h, true);
    let big: Vec<bool> = blobs.iter().map(|b| b.h > 16 * scale || b.w > 24 * scale).collect();
    if !big.iter().any(|&b| b) {
        return th;
    }
    for (p, &l) in th.data.iter_mut().zip(&labels) {
        if l > 0 && big[l as usize - 1] {
            *p = 255;
        }
    }
    th
}

/// Empile verticalement des images binaires. Retourne l'image et les bornes y de chaque segment.
pub fn stack_images(imgs: &[Gray], gap: usize) -> (Gray, Vec<(usize, usize)>) {
    let width = imgs.iter().map(|i| i.w).max().unwrap_or(0);
    let height = imgs.iter().map(|i| i.h).sum::<usize>() + gap * imgs.len().saturating_sub(1);
    let mut out = Gray::new(width, height, 255);
    let mut bounds = Vec::new();
    let mut y = 0;
    for im in imgs {
        for r in 0..im.h {
            out.data[(y + r) * width..(y + r) * width + im.w].copy_from_slice(&im.data[r * im.w..(r + 1) * im.w]);
        }
        bounds.push((y, y + im.h));
        y += im.h + gap;
    }
    (out, bounds)
}

// --------------------------------------------------------------------------------------------
// Analyse des mots lus
// --------------------------------------------------------------------------------------------

/// Mots contenant des chiffres dont le centre vertical est dans [y0, y1).
fn words(data: &OcrData, (y0, y1): (usize, usize)) -> impl Iterator<Item = (usize, String)> + '_ {
    data.iter().enumerate().filter_map(move |(i, w)| {
        let digits: String = w.text.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        let cy = w.top as f64 + w.height as f64 / 2.0;
        (y0 as f64 <= cy && cy < y1 as f64).then_some((i, digits))
    })
}

/// Lignes du tableau -> {lot: Reading}. Colonne Lot à gauche de `split`, Prix à droite.
/// Un lot illisible est déduit de l'ordre des lignes quand un seul lot est possible.
pub fn parse_table(data: &OcrData, bounds: (usize, usize), inner_width: usize, split: f64, lots: &[i64]) -> BTreeMap<i64, Reading> {
    struct W {
        left: i32,
        digits: String,
        conf: f64,
        is_lot: bool,
        top: i32,
    }
    let mut rows: IndexMap<(i32, i32, i32), Vec<W>> = IndexMap::new();
    for (i, digits) in words(data, bounds) {
        let w = &data[i];
        let cx = (w.left as f64 + w.width as f64 / 2.0 - BORDER as f64) / inner_width.max(1) as f64;
        rows.entry((w.block_num, w.par_num, w.line_num)).or_default().push(W {
            left: w.left,
            digits,
            conf: w.conf,
            is_lot: cx < split,
            top: w.top,
        });
    }
    let mut parsed: Vec<(i32, Option<i64>, Reading)> = Vec::new();
    for (_, mut ws) in rows {
        ws.sort_by(|a, b| {
            (a.left, &a.digits).cmp(&(b.left, &b.digits)).then(a.conf.partial_cmp(&b.conf).unwrap())
        });
        let price_w: Vec<&W> = ws.iter().filter(|w| !w.is_lot).collect();
        if price_w.is_empty() {
            continue;
        }
        let lot_txt: String = ws.iter().filter(|w| w.is_lot).map(|w| w.digits.as_str()).collect();
        let lot = if lot_txt.is_empty() {
            None // illisible -> déduit de l'ordre
        } else {
            match lot_txt.parse::<i64>() {
                Ok(l) if lots.contains(&l) => Some(l),
                _ => continue, // lot lu mais impossible : ligne ignorée, jamais déduite
            }
        };
        let joined: String = price_w.iter().map(|w| w.digits.as_str()).collect();
        let Ok(value) = joined.parse::<i64>() else { continue };
        let conf = price_w.iter().map(|w| w.conf).fold(f64::INFINITY, f64::min);
        let raw = price_w.iter().map(|w| w.digits.as_str()).collect::<Vec<_>>().join(" ");
        let top = ws.iter().map(|w| w.top).min().unwrap();
        parsed.push((top, lot, Reading { value: Some(value), confidence: conf, raw }));
    }
    parsed.sort_by_key(|t| t.0); // tri stable, comme Python
    let known: Vec<i64> = parsed.iter().filter_map(|t| t.1).collect();
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < parsed.len() {
        if let Some(lot) = parsed[i].1 {
            out.entry(lot).or_insert_with(|| parsed[i].2.clone());
            i += 1;
            continue;
        }
        // bloc de lignes consécutives au lot illisible, entre deux lots connus
        let mut j = i;
        while j < parsed.len() && parsed[j].1.is_none() {
            j += 1;
        }
        let lo = parsed[..i].iter().rev().find_map(|t| t.1).unwrap_or(0);
        let hi = if j < parsed.len() { parsed[j].1.unwrap() } else { i64::MAX };
        let cands: Vec<i64> = lots.iter().copied().filter(|&l| lo < l && l < hi && !known.contains(&l)).collect();
        if cands.len() == j - i {
            for (t, l) in parsed[i..j].iter().zip(cands) {
                out.entry(l).or_insert_with(|| t.2.clone());
            }
        }
        i = j;
    }
    out
}

/// Nombre lu dans la bande [y0, y1).
pub fn parse_number(data: &OcrData, bounds: (usize, usize)) -> Reading {
    let mut ws: Vec<(i32, String, f64)> = words(data, bounds).map(|(i, d)| (data[i].left, d, data[i].conf)).collect();
    if ws.is_empty() {
        return Reading::none();
    }
    ws.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)).then(a.2.partial_cmp(&b.2).unwrap()));
    let joined: String = ws.iter().map(|w| w.1.as_str()).collect();
    let conf = ws.iter().map(|w| w.2).fold(f64::INFINITY, f64::min);
    let raw = ws.iter().map(|w| w.1.as_str()).collect::<Vec<_>>().join(" ");
    match joined.parse::<i64>() {
        Ok(v) => Reading { value: Some(v), confidence: conf, raw },
        Err(_) => Reading { value: None, confidence: -1.0, raw },
    }
}

/// « 21/100 lots en vente » -> (21, 100). `None` si illisible ou incohérent.
pub fn parse_counter(text: &str) -> Option<(i64, i64)> {
    let re = regex::Regex::new(r"(\d+)\s*/\s*(\d+)").unwrap();
    let c = re.captures(text)?;
    let (n, mx): (i64, i64) = (c[1].parse().ok()?, c[2].parse().ok()?);
    (0 <= n && n <= mx && mx > 0).then_some((n, mx))
}

/// Les deux lectures « rapide » et Tesseract diffèrent sur un nombre bien lu par Tesseract.
fn digits_disagree(a: &OcrData, b: &OcrData, bounds: &[(usize, usize)]) -> bool {
    bounds.iter().any(|&bd| {
        let (ra, rb) = (parse_number(a, bd), parse_number(b, bd));
        rb.confidence >= 90.0 && ra.value != rb.value
    })
}

// --------------------------------------------------------------------------------------------
// Liste « mes ventes »
// --------------------------------------------------------------------------------------------

fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let pos = (sorted.len() - 1) as f64 * q / 100.0;
    let (lo, hi) = (pos.floor() as usize, pos.ceil() as usize);
    sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo as f64)
}

/// Centres (y écran) des lignes ENTIÈREMENT visibles de la liste « mes ventes ».
pub fn detect_rows(strip: &Bgr, top: i32, step: i32) -> Vec<i32> {
    if strip.is_empty() {
        return Vec::new();
    }
    let gray = strip.to_gray();
    let prof: Vec<f64> = (0..gray.h)
        .map(|y| {
            let mut row: Vec<u8> = gray.data[y * gray.w..(y + 1) * gray.w].to_vec();
            row.sort_unstable();
            let n = row.len();
            if n % 2 == 1 {
                row[n / 2] as f64
            } else {
                (row[n / 2 - 1] as f64 + row[n / 2] as f64) / 2.0
            }
        })
        .collect();
    let mut sorted = prof.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let level = percentile(&sorted, 75.0);
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for i in 0..=prof.len() {
        let r = i < prof.len() && prof[i] > level - 12.0;
        match (r, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                let n = (i - s) as f64;
                // ligne complète : ni coupée en haut/bas, ni fusionnée avec la voisine
                if 0.6 * step as f64 <= n && n <= 1.3 * step as f64 && s > 0 && i < prof.len() {
                    out.push(top + ((s + i - 1) / 2) as i32);
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Deux lignes de la liste STRICTEMENT identiques (même objet, même prix, même durée).
pub fn same_row(a: &Bgr, b: &Bgr) -> bool {
    if a.w != b.w || a.h != b.h {
        return false;
    }
    let (ga, gb) = (a.to_gray(), b.to_gray());
    ga.data.iter().zip(&gb.data).filter(|(x, y)| (**x as i16 - **y as i16).abs() > 40).count() <= 6
}

// --------------------------------------------------------------------------------------------
// Champ « Prix du lot »
// --------------------------------------------------------------------------------------------

/// Dans une zone trop large, isole le champ « Prix du lot » : rectangle presque NOIR.
pub fn find_field(src: &Bgr) -> Option<Bgr> {
    if src.is_empty() {
        return None;
    }
    if src.w < 220 && src.h < 60 {
        return Some(src.clone()); // zone déjà ajustée au champ
    }
    let mx = src.max_channel();
    // champ sélectionné : ~8 ; champ non sélectionné : ~27 (panneau ~40)
    for limit in [20u8, 33] {
        let dark: Vec<bool> = mx.iter().map(|&v| v < limit).collect();
        let (blobs, _) = components(&dark, src.w, src.h, false);
        let best = blobs
            .iter()
            .filter(|b| (60..=400).contains(&b.w) && (12..=60).contains(&b.h) && b.w >= 3 * b.h && b.area as f64 >= 0.6 * (b.w * b.h) as f64)
            .fold(None::<&img::Blob>, |acc, b| match acc {
                Some(a) if a.area >= b.area => Some(a),
                _ => Some(b),
            });
        if let Some(b) = best {
            return Some(src.crop(b.x as i64, b.y as i64, b.w as i64, b.h as i64));
        }
    }
    None // pas de champ (vente désélectionnée) : ne pas lire toute la zone
}

/// Champ « Prix du lot » binarisé (texte souvent SÉLECTIONNÉ : fond bleu).
pub fn preprocess_field(src: &Bgr, scale: usize) -> Option<Gray> {
    let f = find_field(src)?;
    let hl: Vec<bool> = f.data.chunks_exact(3).map(|p| p[0] > 110 && p[0] as i32 > p[2] as i32 + 40).collect();
    if hl.iter().filter(|&&b| b).count() < 20 {
        return Some(drop_caret(&preprocess(&f, (scale / 2).max(2))));
    }
    // plus grande tache bleue = le surlignage
    let (blobs, _) = components(&hl, f.w, f.h, false);
    let b = blobs.iter().fold(&blobs[0], |a, b| if b.area > a.area { b } else { a });
    let sub = pad_with_highlight(&f.crop(b.x as i64, b.y as i64, b.w as i64, b.h as i64), &hl, f.w, b);
    let gray = sub.to_gray();
    let up = resize_cubic(&gray, gray.w * scale, gray.h * scale);
    let (_, mut th) = up.otsu();
    if th.mean() < 127.0 {
        th = th.inverted();
    }
    Some(th.with_border(BORDER, 255))
}

/// Marge autour du surlignage, remplie de SA couleur : sur une capture floue le surlignage
/// rétrécit et coupe le dernier chiffre au bord, que Tesseract ignore alors.
fn pad_with_highlight(sub: &Bgr, hl: &[bool], fw: usize, b: &img::Blob) -> Bgr {
    let mut col = [Vec::new(), Vec::new(), Vec::new()];
    for y in 0..sub.h {
        for x in 0..sub.w {
            if hl[(b.y + y) * fw + b.x + x] {
                let p = sub.px(x, y);
                for c in 0..3 {
                    col[c].push(p[c]);
                }
            }
        }
    }
    let med: Vec<u8> = col.iter().map(|v| median_u8(v.iter()).unwrap_or(0)).collect();
    let pad = (sub.h / 4).max(2);
    let mut out = Bgr::new(sub.w + 2 * pad, sub.h + 2 * pad);
    for p in out.data.chunks_exact_mut(3) {
        p.copy_from_slice(&med);
    }
    for y in 0..sub.h {
        let (s, d) = (y * sub.w * 3, ((y + pad) * out.w + pad) * 3);
        out.data[d..d + sub.w * 3].copy_from_slice(&sub.data[s..s + sub.w * 3]);
    }
    out
}

/// Efface le curseur de saisie : barre verticale fine qui dépasse au-dessus et en dessous.
pub fn drop_caret(th: &Gray) -> Gray {
    let (w, h) = (th.w, th.h);
    let ink = th.ink();
    let per_row: Vec<usize> = (0..h).map(|y| ink[y * w..(y + 1) * w].iter().filter(|&&b| b).count()).collect();
    let mx = per_row.iter().copied().max().unwrap_or(0);
    if mx == 0 {
        return th.clone();
    }
    let band: Vec<usize> = (0..h).filter(|&y| per_row[y] as f64 > 0.25 * mx as f64).collect();
    if band.len() < 3 {
        return th.clone();
    }
    let (top, bot) = (band[0], *band.last().unwrap());
    let col_any = |y0: usize, y1: usize, x: usize| (y0..y1.min(h)).any(|y| ink[y * w + x]);
    let cand: Vec<usize> = (0..w)
        .filter(|&x| col_any(0, top.saturating_sub(1), x) && col_any(bot + 2, h, x) && col_any(top, bot + 1, x))
        .collect();
    let mut out = th.clone();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &c in &cand {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == c => r.1 = c,
            _ => runs.push((c, c)),
        }
    }
    for (a, b) in runs {
        if b - a + 1 > 8 {
            continue; // barre fine seulement
        }
        for x in a..=b {
            for y in 0..h {
                out.set(x, y, 255);
            }
        }
        // bords anticrénelés : effacés seulement HORS de la ligne de texte
        for c in [a as i64 - 1, b as i64 + 1] {
            if c >= 0 && (c as usize) < w {
                for y in (0..top.saturating_sub(1)).chain(bot + 2..h) {
                    out.set(c as usize, y, 255);
                }
            }
        }
    }
    out
}

/// Champ « Prix du lot » en NIVEAUX DE GRIS (texte foncé sur fond clair), curseur effacé.
pub fn field_gray_image(src: &Bgr, scale: usize) -> Option<Gray> {
    let f = find_field(src)?;
    if f.is_empty() {
        return None;
    }
    let gray = f.to_gray();
    let up = resize_cubic(&gray, gray.w * scale, gray.h * scale);
    let mut inv = up.normalize_minmax().inverted();
    let (_, th) = inv.otsu();
    let dropped = drop_caret(&th);
    let caret: Vec<bool> = (0..th.w).map(|x| (0..th.h).any(|y| dropped.at(x, y) != th.at(x, y))).collect();
    for x in 0..inv.w {
        if caret[x] {
            for y in 0..inv.h {
                inv.set(x, y, 255);
            }
        }
    }
    Some(inv.with_border(BORDER, 255))
}

/// Valeur lue par au moins 2 lectures sur 3 (`None` si aucune majorité) + détail.
pub fn vote_mine(first: &Reading, others: &[Reading], min_conf: f64) -> (Option<i64>, String) {
    let mut vals = vec![first.value];
    vals.extend(others.iter().filter(|r| r.value.is_some() && r.confidence >= min_conf).map(|r| r.value));
    let detail = vals.iter().map(|v| v.map_or("None".to_string(), |v| v.to_string())).collect::<Vec<_>>().join(" / ");
    for v in vals.iter().flatten() {
        if vals.iter().filter(|x| **x == Some(*v)).count() >= 2 {
            return (Some(*v), detail);
        }
    }
    (if others.is_empty() { first.value } else { None }, detail)
}

/// La lecture la plus sûre des deux (une valeur vaut mieux que rien).
pub fn surer(a: Option<&Reading>, b: Option<&Reading>) -> Reading {
    let mut best: Option<&Reading> = None;
    for r in [a, b].into_iter().flatten() {
        let key = |r: &Reading| (r.value.is_some(), r.confidence);
        if best.map_or(true, |x| key(r).partial_cmp(&key(x)) == Some(std::cmp::Ordering::Greater)) {
            best = Some(r);
        }
    }
    best.cloned().unwrap_or_else(Reading::none)
}

/// Où chercher le champ « Prix du lot » : autour du point calibré, puis la zone « Ton prix ».
pub fn mine_regions(cfg: &Config) -> Vec<Region> {
    let mut out = Vec::new();
    if let Some((x, y)) = point(&cfg.price_field) {
        out.push(((x - 140).max(0), (y - 30).max(0), 280, 60));
    }
    if let Some(r) = region(&cfg.mine_region) {
        out.push(r);
    }
    out
}

// --------------------------------------------------------------------------------------------
// Lecteur (écran + Tesseract + chiffres appris)
// --------------------------------------------------------------------------------------------

pub struct Ocr {
    pub screen: Arc<dyn Screen>,
    pub tesseract: Option<Tesseract>,
    pub digits: Mutex<DigitReader>,
    fast_count: AtomicUsize,
    pub engine_stats: Mutex<HashMap<OcrEngine, usize>>,
}

impl Ocr {
    pub fn new(screen: Arc<dyn Screen>, tesseract: Option<Tesseract>, digits_path: Option<PathBuf>) -> Self {
        Self {
            screen,
            tesseract,
            digits: Mutex::new(DigitReader::new(digits_path)),
            fast_count: AtomicUsize::new(0),
            engine_stats: Mutex::new(HashMap::new()),
        }
    }

    /// Lecture rapide possible dès le premier lancement (modèles de chiffres fournis).
    pub fn with_base_digits(self) -> Self {
        self.digits.lock_safe().load_base();
        self
    }

    pub fn grab(&self, r: Region) -> Result<Bgr> {
        self.screen.grab(r)
    }

    fn tess(&self) -> Result<&Tesseract> {
        self.tesseract
            .as_ref()
            .ok_or_else(|| crate::Error::Tesseract("Tesseract introuvable : installer la version 5 ou plus".into()))
    }

    pub fn stats(&self, e: OcrEngine) -> usize {
        self.engine_stats.lock_safe().get(&e).copied().unwrap_or(0)
    }

    /// Lecture rapide si les chiffres sont appris et tous reconnus avec certitude ; sinon
    /// Tesseract (qui sert aussi à apprendre). Contrôle croisé régulier.
    fn ocr(&self, comp: &Gray, bounds: &[(usize, usize)], cfg: &Config, force_tesseract: bool) -> Result<(OcrData, OcrEngine)> {
        let fast = if cfg.fast_digits && !force_tesseract {
            self.digits.lock_safe().read_data(comp, Some(bounds))
        } else {
            None
        };
        if let Some(f) = &fast {
            let n = self.fast_count.fetch_add(1, Ordering::Relaxed) + 1;
            if n % CROSS_CHECK_EVERY != 0 {
                return Ok((f.clone(), OcrEngine::Digits));
            }
        }
        let data = self.tess()?.image_to_data(comp, &ocr_args())?;
        if cfg.fast_digits {
            let mut dr = self.digits.lock_safe();
            if let Some(f) = &fast {
                if digits_disagree(f, &data, bounds) {
                    eprintln!("[Chiffres] Contrôle : désaccord avec Tesseract, modèles réinitialisés.");
                    dr.reset();
                }
            }
            dr.learn(comp, &data, Some(bounds));
        }
        Ok((data, OcrEngine::Tesseract))
    }

    /// Tableau + quantité (+ prix moyen, + ton prix) en UN appel Tesseract.
    pub fn read_screen(&self, cfg: &Config, debug_dir: Option<&Path>, with_mine: bool, tesseract_only: bool) -> Result<ScreenRead> {
        let Some(table) = region(&cfg.table_region) else { return Ok(ScreenRead::default()) };
        let mut regions = vec![table];
        regions.extend(region(&cfg.qty_region));
        regions.extend(region(&cfg.avg_region));
        let scale = cfg.scale.max(1) as usize;
        let mut imgs = Vec::new();
        for r in &regions {
            imgs.push(preprocess(&self.grab(*r)?, scale));
        }
        let mut has_mine = false;
        if with_mine {
            // même échelle que le reste : à ×4 le texte est trop grand pour cet appel groupé
            if let Some(m) = self.mine_field_image(cfg, scale)? {
                imgs.push(m);
                has_mine = true;
            }
        }
        let (comp, bounds) = stack_images(&imgs, 30);
        if let Some(d) = debug_dir {
            let _ = std::fs::create_dir_all(d);
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
            let _ = comp.save_png(&d.join(format!("ocr_{ms}.png")));
        }
        let inner_w = imgs[0].w - 2 * BORDER;
        let (mut data, mut engine) = self.ocr(&comp, &bounds, cfg, tesseract_only)?;
        let mut res = parse_screen(&data, &bounds, inner_w, cfg, regions.len(), has_mine);
        if engine == OcrEngine::Digits && (res.prices.is_empty() || (cfg.qty_region.is_some() && res.selected.is_none())) {
            // Lecture rapide incomplète : Tesseract tranche.
            (data, engine) = self.ocr(&comp, &bounds, cfg, true)?;
            res = parse_screen(&data, &bounds, inner_w, cfg, regions.len(), has_mine);
        }
        res.engine = engine;
        *self.engine_stats.lock_safe().entry(engine).or_default() += 1;
        Ok(res)
    }

    /// 2e lecture du tableau, Tesseract seul, pour contrôler la 1re. 1re lecture déjà faite
    /// par Tesseract : l'image est agrandie autrement (sinon même erreur, « confirmée »).
    pub fn table_second_read(&self, cfg: &Config, first_engine: OcrEngine) -> Result<ScreenRead> {
        if first_engine != OcrEngine::Digits {
            let c = Config { scale: cfg.scale + 1, ..cfg.clone() };
            return self.read_screen(&c, None, false, true);
        }
        self.read_screen(cfg, None, false, true)
    }

    pub fn mine_field_image(&self, cfg: &Config, scale: usize) -> Result<Option<Gray>> {
        for r in mine_regions(cfg) {
            if let Some(img) = preprocess_field(&self.grab(r)?, scale) {
                return Ok(Some(img));
            }
        }
        Ok(None)
    }

    /// Ton prix actuel (champ « Prix du lot » de la vente sélectionnée).
    pub fn read_mine(&self, cfg: &Config, tesseract_only: bool, scale: usize, gray_fallback: bool) -> Result<Reading> {
        let Some(img) = self.mine_field_image(cfg, scale)? else { return Ok(Reading::none()) };
        let band = (0, img.h);
        if cfg.fast_digits && !tesseract_only {
            if let Some(fast) = self.digits.lock_safe().read_data(&img, Some(&[band])) {
                let r = parse_number(&fast, band);
                if r.value.is_some() {
                    return Ok(r);
                }
            }
        }
        let data = self.tess()?.image_to_data(&img, &ocr_args())?;
        let mut r = parse_number(&data, band);
        if gray_fallback && (r.value.is_none() || r.confidence < MINE_SURE) {
            r = surer(Some(&r), Some(&self.read_mine_gray(cfg)?));
        }
        Ok(r)
    }

    /// Ton prix, lecture par défaut (×4, secours en niveaux de gris).
    pub fn read_mine_default(&self, cfg: &Config) -> Result<Reading> {
        self.read_mine(cfg, false, 4, true)
    }

    /// 2e avis sur ton prix : le champ lu en niveaux de gris.
    pub fn read_mine_gray(&self, cfg: &Config) -> Result<Reading> {
        for r in mine_regions(cfg) {
            if let Some(img) = field_gray_image(&self.grab(r)?, 4) {
                let data = self.tess()?.image_to_data(&img, &ocr_args())?;
                return Ok(parse_number(&data, (0, img.h)));
            }
        }
        Ok(Reading::none())
    }

    /// Deux autres lectures de « ton prix », chacune sur une image DIFFÉRENTE de la 1re.
    pub fn mine_second_opinions(&self, cfg: &Config) -> Result<Vec<Reading>> {
        Ok(vec![self.read_mine(cfg, true, SECOND_OPINION_SCALE, false)?, self.read_mine_gray(cfg)?])
    }

    /// Compteur de lots en vente (n, max). `None` si non calibré ou illisible.
    pub fn read_counter(&self, cfg: &Config) -> Result<Option<(i64, i64)>> {
        let Some(r) = region(&cfg.count_region) else { return Ok(None) };
        let img = preprocess(&self.grab(r)?, cfg.scale.max(1) as usize);
        Ok(parse_counter(&self.tess()?.image_to_string(&img, &count_args())?))
    }

    // ------------------------------------------------------------ attentes à l'écran

    /// Attend qu'UNE des zones change (au plus `timeout`). Vrai si changement vu.
    pub fn wait_any_change(&self, regions: &[Region], befores: &[Bgr], timeout: f64, settle: f64) -> bool {
        let end = Instant::now() + secs(timeout);
        std::thread::sleep(secs(0.04));
        while !regions.is_empty() && Instant::now() < end {
            for (r, b) in regions.iter().zip(befores) {
                if self.grab(*r).map_or(false, |img| &img != b) {
                    std::thread::sleep(secs(settle));
                    return true;
                }
            }
            std::thread::sleep(secs(0.03));
        }
        if regions.is_empty() {
            std::thread::sleep(secs((timeout - 0.04).max(0.0)));
        }
        false
    }

    /// Attend que la zone change à l'écran, au plus `timeout`.
    pub fn wait_change(&self, region: Option<Region>, before: Option<&Bgr>, timeout: f64, min_wait: f64) {
        std::thread::sleep(secs(min_wait));
        let (Some(r), Some(b)) = (region, before) else {
            std::thread::sleep(secs((timeout - min_wait).max(0.0)));
            return;
        };
        let end = Instant::now() + secs((timeout - min_wait).max(0.0));
        while Instant::now() < end {
            if self.grab(r).map_or(false, |img| &img != b) {
                std::thread::sleep(secs(0.03));
                return;
            }
            std::thread::sleep(secs(0.03));
        }
    }

    /// Attend que la zone ne bouge plus (deux captures identiques à `step` d'écart).
    pub fn wait_still(&self, region: Region, timeout: f64, step: f64) {
        let end = Instant::now() + secs(timeout);
        let Ok(mut prev) = self.grab(region) else { return };
        while Instant::now() < end {
            std::thread::sleep(secs(step));
            let Ok(cur) = self.grab(region) else { return };
            if cur == prev {
                return;
            }
            prev = cur;
        }
    }
}

pub fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s.max(0.0))
}

fn parse_screen(data: &OcrData, bounds: &[(usize, usize)], inner_w: usize, cfg: &Config, n_regions: usize, with_mine: bool) -> ScreenRead {
    let mut res = ScreenRead { prices: parse_table(data, bounds[0], inner_w, cfg.table_split, &cfg.lots), ..Default::default() };
    if cfg.qty_region.is_some() {
        let q = parse_number(data, bounds[1]);
        res.selected_raw = q.raw.clone();
        res.selected = q.value.filter(|v| cfg.lots.contains(v));
    }
    if cfg.avg_region.is_some() {
        let a = parse_number(data, bounds[n_regions - 1]);
        res.avg = a.value.filter(|&v| v != 0 && a.confidence >= cfg.min_confidence);
    }
    if with_mine {
        res.mine_r = Some(parse_number(data, *bounds.last().unwrap()));
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tesseract::OcrWord;

    fn w(text: &str, left: i32, top: i32, line: i32, conf: f64) -> OcrWord {
        OcrWord { text: text.into(), left, top, width: 20, height: 14, conf, block_num: 1, par_num: 1, line_num: line, word_num: 1 }
    }

    #[test]
    fn table_rows_and_deduced_lot() {
        // inner width 200, split 0.45 : lot à gauche (x < 100)
        let data = vec![
            w("1", 20, 10, 1, 95.0), w("35", 150, 10, 1, 96.0),
            w("184", 150, 40, 2, 92.0), // lot illisible : déduit = 10
            w("100", 20, 70, 3, 95.0), w("1", 140, 70, 3, 90.0), w("789", 160, 70, 3, 91.0),
        ];
        let t = parse_table(&data, (0, 200), 200, 0.45, &[1, 10, 100, 1000]);
        assert_eq!(t[&1].value, Some(35));
        assert_eq!(t[&10].value, Some(184));
        assert_eq!(t[&100].value, Some(1789));
        assert_eq!(t[&100].raw, "1 789");
        assert_eq!(t[&100].confidence, 90.0);
    }

    #[test]
    fn counter_and_vote() {
        assert_eq!(parse_counter("21/100 lots"), Some((21, 100)));
        assert_eq!(parse_counter("121/100"), None);
        let r = |v: i64| Reading::new(Some(v), 95.0);
        assert_eq!(vote_mine(&r(459), &[r(489), r(489)], 60.0).0, Some(489));
        assert_eq!(vote_mine(&r(459), &[r(1), r(2)], 60.0).0, None);
        assert_eq!(vote_mine(&r(459), &[], 60.0).0, Some(459));
        assert_eq!(surer(Some(&Reading::none()), Some(&r(3))).value, Some(3));
    }
}
