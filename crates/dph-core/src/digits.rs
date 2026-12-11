//! Lecture rapide des chiffres Dofus (sans Tesseract).
//!
//! La police du jeu ne change pas : chaque chiffre est une tache noire (image binarisée par
//! `ocr::preprocess`) que l'on compare à des modèles 0-9 appris sur l'écran de l'utilisateur
//! quand Tesseract lit un nombre avec une très bonne confiance. Les modèles sont rangés dans
//! `digit_templates.npz`, au même format que la version Python (repris tels quels).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::img::{components as cc, resize_area_f, Gray, GrayF};
use crate::tesseract::{OcrData, OcrWord};

pub const NORM_H: usize = 24;
pub const NORM_W: usize = 20;
pub const MIN_SCORE: f64 = 0.80;
pub const MIN_MARGIN: f64 = 0.04;
pub const LEARN_CONF: f64 = 90.0;
pub const MIN_SAMPLES: usize = 2;
pub const MAX_SAMPLES: usize = 12;

pub type Vec480 = Vec<f32>;

/// Boîte d'une tache : x, y, largeur, hauteur.
pub type BoxXYWH = (usize, usize, usize, usize);

/// Masque d'un glyphe (vrai = encre).
#[derive(Clone, Debug)]
pub struct Glyph {
    pub w: usize,
    pub h: usize,
    pub ink: Vec<bool>,
}

impl Glyph {
    /// `binary[y:y+h, x:x+w] < 128`
    pub fn from_binary(b: &Gray, (x, y, w, h): BoxXYWH) -> Glyph {
        let mut ink = Vec::with_capacity(w * h);
        for yy in y..y + h {
            for xx in x..x + w {
                ink.push(b.at(xx, yy) < 128);
            }
        }
        Glyph { w, h, ink }
    }

    fn col_sums(&self) -> Vec<usize> {
        (0..self.w).map(|x| (0..self.h).filter(|&y| self.ink[y * self.w + x]).count()).collect()
    }

    fn sub(&self, x0: usize, x1: usize) -> Glyph {
        let w = x1 - x0;
        let mut ink = Vec::with_capacity(w * self.h);
        for y in 0..self.h {
            ink.extend_from_slice(&self.ink[y * self.w + x0..y * self.w + x1]);
        }
        Glyph { w, h: self.h, ink }
    }

    /// Recadrage sur l'encre. `None` si vide.
    fn trim(&self) -> Option<(Glyph, usize)> {
        let cols: Vec<usize> = (0..self.w).filter(|&x| (0..self.h).any(|y| self.ink[y * self.w + x])).collect();
        if cols.is_empty() {
            return None;
        }
        let rows: Vec<usize> = (0..self.h).filter(|&y| (0..self.w).any(|x| self.ink[y * self.w + x])).collect();
        let (c0, c1, r0, r1) = (cols[0], *cols.last().unwrap(), rows[0], *rows.last().unwrap());
        let mut ink = Vec::new();
        for y in r0..=r1 {
            ink.extend_from_slice(&self.ink[y * self.w + c0..y * self.w + c1 + 1]);
        }
        Some((Glyph { w: c1 - c0 + 1, h: r1 - r0 + 1, ink }, r1 - r0 + 1))
    }
}

/// Tache -> image 24×20, hauteur normalisée, proportions gardées, centrée, centrée-réduite.
pub fn normalize(g: &Glyph) -> Vec480 {
    let nw = ((g.w as f64 * NORM_H as f64 / g.h.max(1) as f64).round_ties_even() as usize).clamp(1, NORM_W);
    let r = resize_area_f(&GrayF::from_mask(&g.ink, g.w, g.h), nw, NORM_H);
    let mut out = vec![0f32; NORM_H * NORM_W];
    let x0 = (NORM_W - nw) / 2;
    for y in 0..NORM_H {
        out[y * NORM_W + x0..y * NORM_W + x0 + nw].copy_from_slice(&r.data[y * nw..(y + 1) * nw]);
    }
    let mean = out.iter().map(|&v| v as f64).sum::<f64>() / out.len() as f64;
    for v in out.iter_mut() {
        *v -= mean as f32;
    }
    let n = out.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>().sqrt();
    if n > 0.0 {
        for v in out.iter_mut() {
            *v = (*v as f64 / n) as f32;
        }
    }
    out
}

#[inline]
fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (*x as f64) * (*y as f64)).sum()
}

/// Taches d'encre (texte noir sur fond blanc) -> boîtes, dans l'ordre d'OpenCV.
pub fn components(binary: &Gray) -> Vec<BoxXYWH> {
    let (blobs, _) = cc(&binary.ink(), binary.w, binary.h, false);
    blobs.into_iter().map(|b| (b.x, b.y, b.w, b.h)).collect()
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn center_y(c: &BoxXYWH) -> f64 {
    c.1 as f64 + c.3 as f64 / 2.0
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Résultat de la comparaison d'une tache aux modèles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Digit(u8),
    /// Bruit connu (flèche du menu, coin de cadre…).
    Noise,
    Unknown,
}

/// Modèles de chiffres pré-appris sur les captures de tests/fixtures (régénérés par
/// `cargo test -p dph-core --test ocr_real -- --ignored generate_base_digits`). Ils
/// permettent la lecture rapide dès le premier lancement, avant tout apprentissage.
pub const BASE_NPZ: &[u8] = include_bytes!("../assets/digits_base.npz");

pub struct DigitReader {
    pub path: Option<PathBuf>,
    pub samples: [Vec<Vec480>; 10],
    pub noise: Vec<Vec480>,
    dirty: usize,
    /// Les modèles fournis ont été contredits par Tesseract : on ne les remet plus.
    base_refused: bool,
}

impl DigitReader {
    pub fn new(path: Option<PathBuf>) -> Self {
        let mut r = Self { path, samples: Default::default(), noise: Vec::new(), dirty: 0, base_refused: false };
        r.load();
        r
    }

    pub fn ready(&self) -> bool {
        self.samples.iter().all(|v| v.len() >= MIN_SAMPLES)
    }

    pub fn known(&self) -> Vec<u8> {
        (0..10u8).filter(|&d| self.samples[d as usize].len() >= MIN_SAMPLES).collect()
    }

    pub fn load(&mut self) {
        let Some(path) = self.path.clone().filter(|p| p.exists()) else { return };
        match read_npz(&path) {
            Ok(arrays) => {
                for (name, list) in arrays {
                    if name == "noise" {
                        self.noise = list.into_iter().take(4 * MAX_SAMPLES).collect();
                    } else if let Some(d) = name.strip_prefix('d').and_then(|d| d.parse::<usize>().ok()).filter(|&d| d < 10) {
                        self.samples[d] = list.into_iter().take(MAX_SAMPLES).collect();
                    }
                }
            }
            Err(e) => {
                eprintln!("[Chiffres] Modèles illisibles ({e}), réapprentissage.");
                return;
            }
        }
        if self.purge() > 0 {
            self.save();
        }
    }

    /// (ressemblance max à son chiffre, ressemblance max aux autres chiffres).
    fn sims(&self, v: &[f32], digit: usize, skip: Option<usize>) -> (f64, f64) {
        let own = self.samples[digit]
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != skip)
            .map(|(_, s)| dot(v, s))
            .fold(-1.0, f64::max);
        let other = (0..10)
            .filter(|&d| d != digit)
            .flat_map(|d| self.samples[d].iter())
            .map(|s| dot(v, s))
            .fold(-1.0, f64::max);
        (own, other)
    }

    /// Retire les modèles qui ressemblent plus à un AUTRE chiffre qu'au leur, le pire d'abord.
    pub fn purge(&mut self) -> usize {
        let mut removed = 0;
        loop {
            let mut worst: Option<(usize, usize)> = None;
            let mut gap = 0.0;
            for d in 0..10 {
                if self.samples[d].len() < 2 {
                    continue;
                }
                for i in 0..self.samples[d].len() {
                    let (own, other) = self.sims(&self.samples[d][i], d, Some(i));
                    if other - own > gap {
                        worst = Some((d, i));
                        gap = other - own;
                    }
                }
            }
            let Some((d, i)) = worst else { break };
            self.samples[d].remove(i);
            removed += 1;
        }
        if removed > 0 {
            eprintln!("[Chiffres] {removed} modèle(s) mal appris retiré(s).");
        }
        removed
    }

    pub fn save(&mut self) {
        let Some(path) = self.path.clone() else { return };
        let mut arrays: Vec<(String, &Vec<Vec480>)> = Vec::new();
        for d in 0..10 {
            if !self.samples[d].is_empty() {
                arrays.push((format!("d{d}"), &self.samples[d]));
            }
        }
        if !self.noise.is_empty() {
            arrays.push(("noise".into(), &self.noise));
        }
        self.dirty = 0;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let tmp = path.with_file_name(format!("{stem}_tmp.npz"));
        let res = write_npz(&tmp, &arrays).and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = res {
            eprintln!("[Chiffres] Sauvegarde impossible : {e}");
        }
    }

    /// `sure=false` (lecture Tesseract) : refusé s'il ressemble plus à un autre chiffre.
    pub fn add(&mut self, digit: u8, glyph: &Glyph, sure: bool) {
        let v = normalize(glyph);
        let d = digit as usize;
        if self.samples[d].iter().any(|s| dot(&v, s) > 0.97) {
            return;
        }
        if !sure && !self.samples[d].is_empty() {
            let (own, other) = self.sims(&v, d, None);
            if other >= 0.75 && other > own + 0.02 {
                return;
            }
        }
        self.samples[d].push(v);
        if self.samples[d].len() > MAX_SAMPLES {
            self.samples[d].remove(0);
        }
        self.dirty += 1;
    }

    /// Image d'UN nombre dont on connaît la vraie valeur alors que la lecture rapide s'est
    /// trompée : retire les modèles d'autres chiffres qui ont gagné, apprend les bons.
    pub fn correct(&mut self, binary: &Gray, text: &str) -> usize {
        let comps: Vec<BoxXYWH> = components(binary).into_iter().filter(|c| c.3 >= 8).collect();
        if comps.is_empty() {
            return 0;
        }
        let text_h = median(&mut comps.iter().map(|c| c.3 as f64).collect::<Vec<_>>());
        let mut glyphs: Vec<BoxXYWH> =
            comps.into_iter().filter(|c| 0.8 * text_h <= c.3 as f64 && c.3 as f64 <= 1.3 * text_h).collect();
        glyphs.sort();
        if glyphs.len() != text.chars().count() || !is_digits(text) {
            return 0;
        }
        let mut removed = 0;
        for (b, t) in glyphs.iter().zip(text.chars()) {
            let g = Glyph::from_binary(binary, *b);
            let v = normalize(&g);
            let t = t.to_digit(10).unwrap() as usize;
            let own = self.samples[t].iter().map(|s| dot(&v, s)).fold(-1.0, f64::max);
            for d in 0..10 {
                if d == t {
                    continue;
                }
                let before = self.samples[d].len();
                self.samples[d].retain(|s| dot(&v, s) < own.max(MIN_SCORE));
                removed += before - self.samples[d].len();
            }
            self.add(t as u8, &g, true);
        }
        if removed > 0 {
            self.dirty += 1;
            self.save();
        }
        removed
    }

    /// Complète les chiffres pas encore appris avec les modèles fournis (BASE_NPZ).
    /// Ce qui a été appris sur l'écran du joueur reste prioritaire. Renvoie le nombre de
    /// chiffres complétés.
    pub fn load_base(&mut self) -> usize {
        if self.base_refused {
            return 0;
        }
        let arrays = match read_npz_bytes(BASE_NPZ) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("[Chiffres] Modèles fournis illisibles : {e}");
                return 0;
            }
        };
        let mut filled = 0;
        for (name, list) in arrays {
            if name == "noise" {
                for v in list {
                    if self.noise.len() < 4 * MAX_SAMPLES && !self.noise.iter().any(|s| dot(&v, s) > 0.97) {
                        self.noise.push(v);
                    }
                }
            } else if let Some(d) = name.strip_prefix('d').and_then(|d| d.parse::<usize>().ok()).filter(|&d| d < 10) {
                if self.samples[d].len() < MIN_SAMPLES {
                    let room = MAX_SAMPLES.saturating_sub(self.samples[d].len());
                    self.samples[d].extend(list.into_iter().take(room));
                    filled += 1;
                }
            }
        }
        if filled > 0 {
            self.purge();
        }
        filled
    }

    pub fn reset(&mut self) {
        self.base_refused = true;
        self.samples = Default::default();
        self.noise.clear();
        self.dirty = 1;
        self.save();
    }

    pub fn add_noise(&mut self, glyph: &Glyph) {
        let v = normalize(glyph);
        if self.noise.iter().any(|s| dot(&v, s) > 0.97) {
            return;
        }
        if self.samples.iter().flatten().any(|s| dot(&v, s) > 0.75) {
            return; // ressemble à un chiffre : jamais ignoré
        }
        self.noise.push(v);
        if self.noise.len() > 4 * MAX_SAMPLES {
            self.noise.remove(0);
        }
        self.dirty += 1;
    }

    /// Apprend depuis un résultat Tesseract sur la MÊME image binaire.
    pub fn learn(&mut self, binary: &Gray, data: &OcrData, bounds: Option<&[(usize, usize)]>) -> usize {
        let comps = components(binary);
        let mut added = 0;
        for w in data {
            let txt = w.text.trim();
            if !is_digits(txt) || w.conf < LEARN_CONF {
                continue;
            }
            let (x, y, ww, h) = (w.left as i64, w.top as i64, w.width as i64, w.height as i64);
            let mut inside: Vec<BoxXYWH> = comps
                .iter()
                .copied()
                .filter(|c| {
                    let (cx, cy, cw, ch) = (c.0 as i64, c.1 as i64, c.2 as i64, c.3 as i64);
                    cx >= x - 2 && cx + cw <= x + ww + 2 && cy >= y - 3 && cy + ch <= y + h + 3 && ch as f64 >= 0.5 * h as f64
                })
                .collect();
            if inside.len() != txt.chars().count() {
                continue;
            }
            inside.sort();
            for (b, d) in inside.iter().zip(txt.chars()) {
                let g = Glyph::from_binary(binary, *b);
                self.add(d.to_digit(10).unwrap() as u8, &g, false);
                added += 1;
            }
        }
        // Taches de hauteur « chiffre » hors de tout mot bien lu : ce ne sont pas des chiffres.
        let words: Vec<&OcrWord> = data.iter().filter(|w| !w.text.trim().is_empty() && w.conf >= 60.0).collect();
        if words.len() >= 3 {
            let whole = [(0usize, binary.h)];
            for &(y0, y1) in bounds.unwrap_or(&whole) {
                let seg: Vec<BoxXYWH> =
                    comps.iter().copied().filter(|c| y0 as f64 <= center_y(c) && center_y(c) < y1 as f64).collect();
                let mut tall: Vec<f64> = seg.iter().filter(|c| c.3 >= 8).map(|c| c.3 as f64).collect();
                if tall.is_empty() {
                    continue;
                }
                let text_h = median(&mut tall);
                for c in seg {
                    let ch = c.3 as f64;
                    if !(0.8 * text_h <= ch && ch <= 1.3 * text_h) {
                        continue;
                    }
                    let (cx, cy, cw, chh) = (c.0 as i64, c.1 as i64, c.2 as i64, c.3 as i64);
                    let overlaps = words.iter().any(|w| {
                        let (x, y, ww, h) = (w.left as i64, w.top as i64, w.width as i64, w.height as i64);
                        cx + cw > x - 3 && cx < x + ww + 3 && cy + chh > y - 3 && cy < y + h + 3
                    });
                    if overlaps {
                        continue;
                    }
                    self.add_noise(&Glyph::from_binary(binary, c));
                }
            }
        }
        if self.dirty >= 5 {
            self.save();
        }
        added
    }

    /// Chiffre le plus ressemblant, ou bruit connu, ou inconnu ; avec le score.
    pub fn classify(&self, glyph: &Glyph) -> (Class, f64) {
        let v = normalize(glyph);
        let noise = self.noise.iter().map(|s| dot(&v, s)).fold(-1.0, f64::max);
        let mut scores: Vec<(f64, u8)> = (0..10u8)
            .filter(|&d| !self.samples[d as usize].is_empty())
            .map(|d| (self.samples[d as usize].iter().map(|s| dot(&v, s)).fold(f64::NEG_INFINITY, f64::max), d))
            .collect();
        if scores.is_empty() {
            return (Class::Unknown, 0.0);
        }
        // tri décroissant (score, chiffre) comme `sort(reverse=True)` en Python
        scores.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let (best, d) = scores[0];
        let second = scores.get(1).map_or(-1.0, |s| s.0);
        if noise >= 0.9 && noise > best + MIN_MARGIN {
            return (Class::Noise, noise);
        }
        if best < MIN_SCORE || best - second < MIN_MARGIN {
            return (Class::Unknown, best);
        }
        (Class::Digit(d), best)
    }

    /// Chiffres COLLÉS (« 77 » sur le prix surligné) : essaie les coupes aux colonnes les
    /// moins encrées, garde la plus sûre. `None` si pas sûr.
    pub fn split_classify(&self, glyph: &Glyph, text_h: f64, depth: usize) -> Option<Vec<(u8, f64)>> {
        let w = glyph.w;
        if depth > 2 || (w as f64) < 0.75 * text_h {
            return None;
        }
        let ink = glyph.col_sums();
        let (lo, hi) = ((w as f64 * 0.25) as usize, (w as f64 * 0.75) as usize);
        if hi <= lo {
            return None;
        }
        let m = *ink[lo..hi].iter().min().unwrap();
        let mut best: Option<Vec<(u8, f64)>> = None;
        for cut in lo..=hi {
            if ink[cut.min(w - 1)] > m + 1 && ink[cut - 1] > m + 1 {
                continue;
            }
            let mut res: Option<Vec<(u8, f64)>> = Some(Vec::new());
            for part in [glyph.sub(0, cut), glyph.sub(cut, w)] {
                let Some((part, ph)) = part.trim() else {
                    res = None;
                    break;
                };
                if (ph as f64) < 0.8 * text_h {
                    res = None;
                    break;
                }
                match self.classify(&part) {
                    (Class::Digit(d), sc) => res.as_mut().unwrap().push((d, sc)),
                    _ => match self.split_classify(&part, text_h, depth + 1) {
                        Some(sub) => res.as_mut().unwrap().extend(sub),
                        None => {
                            res = None;
                            break;
                        }
                    },
                }
            }
            let min_sc = |r: &Vec<(u8, f64)>| r.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
            if let Some(r) = res.filter(|r| !r.is_empty()) {
                if best.as_ref().map_or(true, |b| min_sc(&r) > min_sc(b)) {
                    best = Some(r);
                }
            }
        }
        best
    }

    /// Image binaire -> mots (format Tesseract), ou `None` si un chiffre n'est pas reconnu de
    /// façon sûre (-> Tesseract). `bounds` = bandes verticales de l'image composite.
    pub fn read_data(&self, binary: &Gray, bounds: Option<&[(usize, usize)]>) -> Option<OcrData> {
        if !self.ready() {
            return None;
        }
        let comps = components(binary);
        let mut out = Vec::new();
        let whole = [(0usize, binary.h)];
        let mut line_no = 0;
        for &(y0, y1) in bounds.unwrap_or(&whole) {
            let seg: Vec<BoxXYWH> =
                comps.iter().copied().filter(|c| y0 as f64 <= center_y(c) && center_y(c) < y1 as f64).collect();
            let mut tall: Vec<f64> = seg.iter().filter(|c| c.3 >= 8).map(|c| c.3 as f64).collect();
            if tall.is_empty() {
                continue;
            }
            let text_h = median(&mut tall);
            let mut glyphs: Vec<BoxXYWH> =
                seg.into_iter().filter(|c| 0.8 * text_h <= c.3 as f64 && c.3 as f64 <= 1.3 * text_h).collect();
            glyphs.sort_by(|a, b| (center_y(a), a.0).partial_cmp(&(center_y(b), b.0)).unwrap());
            let mut lines: Vec<Vec<BoxXYWH>> = Vec::new();
            for c in glyphs {
                let cy = center_y(&c);
                if let Some(last) = lines.last_mut() {
                    let center = last.iter().map(center_y).sum::<f64>() / last.len() as f64;
                    if (cy - center).abs() <= 0.5 * text_h {
                        last.push(c);
                        continue;
                    }
                }
                lines.push(vec![c]);
            }
            for mut line in lines {
                line_no += 1;
                line.sort();
                if !self.read_line(binary, &line, text_h, line_no, &mut out) {
                    return None;
                }
            }
        }
        Some(out)
    }

    fn read_line(&self, binary: &Gray, line: &[BoxXYWH], text_h: f64, ln: i32, out: &mut OcrData) -> bool {
        let mut words: Vec<Vec<BoxXYWH>> = vec![vec![line[0]]];
        for &c in &line[1..] {
            let prev = *words.last().unwrap().last().unwrap();
            if c.0 as f64 - (prev.0 + prev.2) as f64 > 0.45 * text_h {
                words.push(vec![c]);
            } else {
                words.last_mut().unwrap().push(c);
            }
        }
        for (wn, word) in words.iter().enumerate() {
            let mut digits = String::new();
            let mut scores: Vec<f64> = Vec::new();
            for &b in word {
                let g = Glyph::from_binary(binary, b);
                match self.classify(&g) {
                    (Class::Unknown, _) => match self.split_classify(&g, text_h, 0) {
                        Some(split) => {
                            for (d, sc) in split {
                                digits.push(char::from(b'0' + d));
                                scores.push(sc);
                            }
                        }
                        None => return false, // inconnu : Tesseract
                    },
                    (Class::Noise, _) => {
                        if word.len() > 1 {
                            return false; // bruit collé à des chiffres : prudence
                        }
                        break; // bruit connu isolé : ignoré
                    }
                    (Class::Digit(d), s) => {
                        digits.push(char::from(b'0' + d));
                        scores.push(s);
                    }
                }
            }
            if digits.is_empty() {
                continue;
            }
            let x0 = word.iter().map(|c| c.0).min().unwrap();
            let y0 = word.iter().map(|c| c.1).min().unwrap();
            let x1 = word.iter().map(|c| c.0 + c.2).max().unwrap();
            let y1 = word.iter().map(|c| c.1 + c.3).max().unwrap();
            let min = scores.iter().copied().fold(f64::INFINITY, f64::min);
            out.push(OcrWord {
                text: digits,
                left: x0 as i32,
                top: y0 as i32,
                width: (x1 - x0) as i32,
                height: (y1 - y0) as i32,
                conf: (1000.0 * min).round() / 10.0,
                block_num: 1,
                par_num: 1,
                line_num: ln,
                word_num: wn as i32 + 1,
            });
        }
        true
    }
}

// --------------------------------------------------------------------------------------------
// Fichier .npz (numpy) : zip de tableaux .npy float32 de forme (n, 24, 20)
// --------------------------------------------------------------------------------------------

fn read_npy(bytes: &[u8]) -> Result<Vec<Vec480>, String> {
    if bytes.len() < 10 || &bytes[..6] != b"\x93NUMPY" {
        return Err("pas un fichier .npy".into());
    }
    let (hlen, start) = match bytes[6] {
        1 => (u16::from_le_bytes([bytes[8], bytes[9]]) as usize, 10),
        _ => (u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize, 12),
    };
    let header = std::str::from_utf8(&bytes[start..start + hlen]).map_err(|e| e.to_string())?;
    if !header.contains("'<f4'") || header.contains("'fortran_order': True") {
        return Err(format!("format inattendu : {header}"));
    }
    let re = regex::Regex::new(r"'shape':\s*\(([^)]*)\)").unwrap();
    let shape: Vec<usize> = re
        .captures(header)
        .ok_or("forme absente")?[1]
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    if shape.len() != 3 || shape[1] != NORM_H || shape[2] != NORM_W {
        return Err(format!("forme inattendue : {shape:?}"));
    }
    let data = &bytes[start + hlen..];
    let n = NORM_H * NORM_W;
    if data.len() < shape[0] * n * 4 {
        return Err("fichier tronqué".into());
    }
    Ok((0..shape[0])
        .map(|k| {
            (0..n)
                .map(|i| {
                    let o = (k * n + i) * 4;
                    f32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
                })
                .collect()
        })
        .collect())
}

fn write_npy(list: &[Vec480]) -> Vec<u8> {
    let mut header = format!("{{'descr': '<f4', 'fortran_order': False, 'shape': ({}, {NORM_H}, {NORM_W}), }}", list.len());
    // en-tête complété par des espaces : longueur totale multiple de 64 (comme numpy)
    while (10 + header.len() + 1) % 64 != 0 {
        header.push(' ');
    }
    header.push('\n');
    let mut out = b"\x93NUMPY\x01\x00".to_vec();
    out.extend((header.len() as u16).to_le_bytes());
    out.extend(header.as_bytes());
    for v in list {
        for f in v {
            out.extend(f.to_le_bytes());
        }
    }
    out
}

pub fn read_npz(path: &Path) -> Result<Vec<(String, Vec<Vec480>)>, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    read_npz_from(f)
}

pub fn read_npz_bytes(bytes: &[u8]) -> Result<Vec<(String, Vec<Vec480>)>, String> {
    read_npz_from(std::io::Cursor::new(bytes))
}

fn read_npz_from<R: std::io::Read + std::io::Seek>(r: R) -> Result<Vec<(String, Vec<Vec480>)>, String> {
    let mut z = zip::ZipArchive::new(r).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().trim_end_matches(".npy").to_string();
        let mut buf = Vec::new();
        e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        out.push((name, read_npy(&buf)?));
    }
    Ok(out)
}

pub fn write_npz(path: &Path, arrays: &[(String, &Vec<Vec480>)]) -> std::io::Result<()> {
    let f = std::fs::File::create(path)?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, list) in arrays {
        z.start_file(format!("{name}.npy"), opt).map_err(std::io::Error::other)?;
        z.write_all(&write_npy(list))?;
    }
    z.finish().map_err(std::io::Error::other)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(w: usize, h: usize) -> Glyph {
        Glyph { w, h, ink: vec![true; w * h] }
    }

    #[test]
    fn normalize_is_unit_norm() {
        let mut g = bar(6, 20);
        g.ink[0] = false;
        let v = normalize(&g);
        let n: f64 = v.iter().map(|&x| (x as f64).powi(2)).sum();
        assert!((n - 1.0).abs() < 1e-4);
    }

    #[test]
    fn npz_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("d.npz");
        let a: Vec<Vec480> = vec![(0..480).map(|i| i as f32 / 7.0).collect(), vec![0.5; 480]];
        write_npz(&p, &[("d3".into(), &a)]).unwrap();
        let back = read_npz(&p).unwrap();
        assert_eq!(back[0].0, "d3");
        assert_eq!(back[0].1, a);
    }
}
