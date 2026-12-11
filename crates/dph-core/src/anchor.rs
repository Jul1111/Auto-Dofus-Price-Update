//! Repère HDV : les zones suivent la fenêtre de l'Hôtel de vente.

use std::path::Path;

use crate::error::Result;
use crate::img::{components, half_area, Bgr, Gray, Point, Region, TemplateMatcher};
use crate::ocr::{preprocess, BORDER};
use crate::screen::Screen;

/// Score au même endroit : pas bougé.
pub const ANCHOR_OK: f32 = 0.90;
/// Score mini pour accepter une nouvelle position.
pub const ANCHOR_FOUND: f32 = 0.80;

pub fn save_anchor(img: &Bgr, path: &Path) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    img.save_png(path)?;
    Ok(())
}

pub fn load_anchor(path: &Path) -> Option<Bgr> {
    path.exists().then(|| Bgr::load(path).ok()).flatten()
}

/// Ressemblance de deux images de même taille (TM_CCOEFF_NORMED).
pub fn anchor_score(img: &Bgr, tpl: &Bgr) -> f32 {
    if img.w != tpl.w || img.h != tpl.h || img.is_empty() {
        return 0.0;
    }
    TemplateMatcher::new(&img.to_gray()).best(&tpl.to_gray()).0
}

/// Cherche le titre de l'HDV sur tout l'écran : d'abord en demi-résolution (rapide), puis
/// précisément autour du meilleur endroit. Retourne le coin haut-gauche, ou `None`.
pub fn find_anchor(screen: &dyn Screen, tpl: &Bgr) -> Result<Option<Point>> {
    let (sx, sy, sw, sh) = screen.bounds();
    let full = screen.grab((sx, sy, sw, sh))?.to_gray();
    Ok(find_in(&full, &tpl.to_gray()).map(|(x, y)| (sx + x as i32, sy + y as i32)))
}

/// Même recherche dans une image déjà capturée (coordonnées de l'image).
pub fn find_in(full: &Gray, t: &Gray) -> Option<(usize, usize)> {
    if t.h >= full.h || t.w >= full.w {
        return None;
    }
    let small = half_area(full);
    let ts = half_area(t);
    let (best, (lx, ly)) = TemplateMatcher::new(&small).best(&ts);
    if best < ANCHOR_FOUND - 0.1 {
        // image très détaillée : la demi-résolution la brouille -> recherche pleine résolution
        let (best, loc) = TemplateMatcher::new(full).best(t);
        return (best >= ANCHOR_FOUND).then_some(loc);
    }
    let (cx, cy) = (lx * 2, ly * 2);
    let (x0, y0) = (cx.saturating_sub(6), cy.saturating_sub(6));
    let win = full.crop(x0 as i64, y0 as i64, (t.w + 12) as i64, (t.h + 12) as i64);
    if win.h < t.h || win.w < t.w {
        return None;
    }
    let (best, (x, y)) = TemplateMatcher::new(&win).best(t);
    (best >= ANCHOR_FOUND).then_some((x0 + x, y0 + y))
}

/// Conseil si une zone calibrée semble mal taillée (trop serrée = chiffres coupés).
pub fn zone_hint(name: &str, r: Region) -> Option<String> {
    let (_, _, w, h) = r;
    if ["qty", "avg", "count", "mine"].contains(&name) && h < 18 {
        return Some(format!(
            "zone haute de {h} px seulement : les chiffres risquent d'être coupés : prévoir de la marge en haut et en bas"
        ));
    }
    if ["avg", "count"].contains(&name) && w < 40 {
        return Some(format!("zone large de {w} px seulement : la zone doit contenir tout le nombre, avec de la marge"));
    }
    if name == "count" && w < 70 {
        return Some("la zone doit contenir toute la ligne « 21/100 lots en vente »".into());
    }
    if name == "anchor" && (w < 80 || h < 14) {
        return Some("la zone doit contenir tout le titre « Hôtel de vente » (et un peu de la barre autour)".into());
    }
    if name == "table" && h < 60 {
        return Some("le tableau doit couvrir les 4 lignes (lot 1 à lot 1000)".into());
    }
    None
}

/// Petites zones de texte : un chiffre coupé y est fréquent.
pub const CUT_CHECK_ZONES: [&str; 3] = ["qty", "avg", "count"];

/// Du texte touche le HAUT ou le BAS de la zone : chiffres probablement coupés.
pub fn text_touches_edge(img: &Bgr, scale: usize) -> bool {
    let th = preprocess(img, scale);
    let inner = th.crop(BORDER as i64, BORDER as i64, (th.w - 2 * BORDER) as i64, (th.h - 2 * BORDER) as i64);
    let ink = inner.ink();
    let (blobs, _) = components(&ink, inner.w, inner.h, false);
    blobs.iter().any(|b| {
        let dust = b.area < 4 * scale * scale || b.w > 16 * scale || b.h < 3 * scale;
        !dust && (b.y == 0 || b.y + b.h >= inner.h)
    })
}

/// Conseil si le texte de la zone calibrée touche son bord.
pub fn cut_text_hint(screen: &dyn Screen, name: &str, r: Option<Region>) -> Option<String> {
    let r = r.filter(|_| CUT_CHECK_ZONES.contains(&name))?;
    let img = screen.grab(r).ok()?;
    text_touches_edge(&img, 2).then(|| {
        "le texte touche le bord haut ou bas de la zone (chiffre coupé ?) : recalibre en \
         laissant 3-4 px de marge au-dessus et en dessous"
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_shifted_patch() {
        let mut img = Gray::new(400, 240, 0);
        let mut seed = 99u32;
        for v in img.data.iter_mut() {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            *v = (seed >> 24) as u8;
        }
        // zone lisse (comme un titre) pour que la demi-résolution reste ressemblante
        for y in 100..130 {
            for x in 150..270 {
                img.set(x, y, (((x / 6) + (y / 5)) % 2 * 200) as u8);
            }
        }
        let tpl = img.crop(150, 100, 120, 30);
        assert_eq!(find_in(&img, &tpl), Some((150, 100)));
    }
}
