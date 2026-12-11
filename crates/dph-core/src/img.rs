//! Traitement d'image minimal, sans OpenCV.
//!
//! Chaque fonction reproduit le comportement de la fonction OpenCV utilisée par la version
//! Python (mêmes arrondis, mêmes bords), pour que les lectures et les modèles de chiffres déjà
//! appris (`digit_templates.npz`) restent valables.

use std::path::Path;

/// Zone de l'écran : x, y, largeur, hauteur.
pub type Region = (i32, i32, i32, i32);
/// Point de l'écran : x, y.
pub type Point = (i32, i32);

/// Rectangle entre deux points (coins dans n'importe quel ordre), au moins 1×1.
pub fn rect_from_points(p1: Point, p2: Point) -> Region {
    let (x1, x2) = (p1.0.min(p2.0), p1.0.max(p2.0));
    let (y1, y2) = (p1.1.min(p2.1), p1.1.max(p2.1));
    (x1, y1, (x2 - x1).max(1), (y2 - y1).max(1))
}

/// Image couleur, 3 octets par pixel dans l'ordre **B, G, R** (comme OpenCV / mss).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bgr {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

/// Image en niveaux de gris, 1 octet par pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

/// Image à valeurs flottantes (modèles de chiffres).
#[derive(Clone, Debug, PartialEq)]
pub struct GrayF {
    pub w: usize,
    pub h: usize,
    pub data: Vec<f32>,
}

impl Bgr {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, data: vec![0; w * h * 3] }
    }

    pub fn is_empty(&self) -> bool {
        self.w == 0 || self.h == 0
    }

    #[inline]
    pub fn px(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    /// Lit un PNG / JPEG (converti en BGR).
    pub fn load(path: &Path) -> Result<Self, image::ImageError> {
        let rgb = image::open(path)?.to_rgb8();
        Ok(Self::from_rgb(rgb.width() as usize, rgb.height() as usize, rgb.as_raw()))
    }

    pub fn from_rgb(w: usize, h: usize, rgb: &[u8]) -> Self {
        let mut data = Vec::with_capacity(w * h * 3);
        for p in rgb.chunks_exact(3) {
            data.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        Self { w, h, data }
    }

    /// Depuis BGRA (format des captures Windows).
    pub fn from_bgra(w: usize, h: usize, bgra: &[u8]) -> Self {
        let mut data = Vec::with_capacity(w * h * 3);
        for p in bgra.chunks_exact(4) {
            data.extend_from_slice(&p[..3]);
        }
        Self { w, h, data }
    }

    pub fn save_png(&self, path: &Path) -> Result<(), image::ImageError> {
        let mut rgb = Vec::with_capacity(self.data.len());
        for p in self.data.chunks_exact(3) {
            rgb.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        image::save_buffer(path, &rgb, self.w as u32, self.h as u32, image::ColorType::Rgb8)
    }

    /// Découpe comme un slicing numpy `img[y:y+h, x:x+w]` (bornes ramenées dans l'image).
    pub fn crop(&self, x: i64, y: i64, w: i64, h: i64) -> Bgr {
        let (x0, x1) = clamp_span(x, w, self.w);
        let (y0, y1) = clamp_span(y, h, self.h);
        let mut out = Bgr::new(x1 - x0, y1 - y0);
        for yy in y0..y1 {
            let src = &self.data[(yy * self.w + x0) * 3..(yy * self.w + x1) * 3];
            let d = (yy - y0) * out.w * 3;
            out.data[d..d + src.len()].copy_from_slice(src);
        }
        out
    }

    /// cv2.cvtColor(BGR2GRAY) : Y = 0,299 R + 0,587 G + 0,114 B en virgule fixe (14 bits).
    pub fn to_gray(&self) -> Gray {
        let data = self
            .data
            .chunks_exact(3)
            .map(|p| ((p[0] as u32 * 1868 + p[1] as u32 * 9617 + p[2] as u32 * 4899 + 8192) >> 14) as u8)
            .collect();
        Gray { w: self.w, h: self.h, data }
    }

    /// Saturation et valeur (HSV d'OpenCV, 8 bits) de chaque pixel.
    pub fn sat_val(&self) -> (Vec<u8>, Vec<u8>) {
        let mut s = Vec::with_capacity(self.w * self.h);
        let mut v = Vec::with_capacity(self.w * self.h);
        for p in self.data.chunks_exact(3) {
            let mx = p[0].max(p[1]).max(p[2]) as i32;
            let mn = p[0].min(p[1]).min(p[2]) as i32;
            let diff = mx - mn;
            // table d'OpenCV : sdiv_table[i] = round(255 * 4096 / i)
            let sdiv = if mx == 0 { 0 } else { ((255.0 * 4096.0) / mx as f64).round() as i32 };
            s.push(((diff * sdiv + (1 << 11)) >> 12) as u8);
            v.push(mx as u8);
        }
        (s, v)
    }

    /// Valeur max des 3 canaux de chaque pixel (`img.max(axis=2)`).
    pub fn max_channel(&self) -> Vec<u8> {
        self.data.chunks_exact(3).map(|p| p[0].max(p[1]).max(p[2])).collect()
    }
}

fn clamp_span(start: i64, len: i64, size: usize) -> (usize, usize) {
    let a = start.clamp(0, size as i64) as usize;
    let b = (start + len.max(0)).clamp(0, size as i64) as usize;
    (a, b.max(a))
}

impl Gray {
    pub fn new(w: usize, h: usize, fill: u8) -> Self {
        Self { w, h, data: vec![fill; w * h] }
    }

    pub fn is_empty(&self) -> bool {
        self.w == 0 || self.h == 0
    }

    #[inline]
    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.data[y * self.w + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, v: u8) {
        self.data[y * self.w + x] = v;
    }

    pub fn load(path: &Path) -> Result<Self, image::ImageError> {
        let g = image::open(path)?.to_luma8();
        Ok(Self { w: g.width() as usize, h: g.height() as usize, data: g.into_raw() })
    }

    pub fn save_png(&self, path: &Path) -> Result<(), image::ImageError> {
        image::save_buffer(path, &self.data, self.w as u32, self.h as u32, image::ColorType::L8)
    }

    /// Encodage PNG en mémoire (envoi à Tesseract).
    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        image::ImageEncoder::write_image(enc, &self.data, self.w as u32, self.h as u32, image::ExtendedColorType::L8)
            .expect("encodage PNG en mémoire");
        out
    }

    pub fn crop(&self, x: i64, y: i64, w: i64, h: i64) -> Gray {
        let (x0, x1) = clamp_span(x, w, self.w);
        let (y0, y1) = clamp_span(y, h, self.h);
        let mut out = Gray::new(x1 - x0, y1 - y0, 0);
        for yy in y0..y1 {
            out.data[(yy - y0) * out.w..(yy - y0 + 1) * out.w]
                .copy_from_slice(&self.data[yy * self.w + x0..yy * self.w + x1]);
        }
        out
    }

    /// Moyenne des pixels (`np.mean`).
    pub fn mean(&self) -> f64 {
        if self.data.is_empty() {
            return 0.0;
        }
        self.data.iter().map(|&v| v as u64).sum::<u64>() as f64 / self.data.len() as f64
    }

    /// cv2.copyMakeBorder(BORDER_CONSTANT).
    pub fn with_border(&self, b: usize, value: u8) -> Gray {
        let mut out = Gray::new(self.w + 2 * b, self.h + 2 * b, value);
        for y in 0..self.h {
            let d = (y + b) * out.w + b;
            out.data[d..d + self.w].copy_from_slice(&self.data[y * self.w..(y + 1) * self.w]);
        }
        out
    }

    /// Inverse (cv2.bitwise_not).
    pub fn inverted(&self) -> Gray {
        Gray { w: self.w, h: self.h, data: self.data.iter().map(|v| 255 - v).collect() }
    }

    /// Seuil binaire : `v > t` -> 255, sinon 0 (cv2.THRESH_BINARY).
    pub fn threshold(&self, t: f64) -> Gray {
        Gray { w: self.w, h: self.h, data: self.data.iter().map(|&v| if v as f64 > t { 255 } else { 0 }).collect() }
    }

    /// Seuil d'Otsu puis binarisation (cv2.THRESH_BINARY + cv2.THRESH_OTSU).
    pub fn otsu(&self) -> (f64, Gray) {
        let t = otsu_threshold(&self.data) as f64;
        (t, self.threshold(t))
    }

    /// Encre (pixel noir) : `v < 128`.
    pub fn ink(&self) -> Vec<bool> {
        self.data.iter().map(|&v| v < 128).collect()
    }

    pub fn to_f32(&self) -> GrayF {
        GrayF { w: self.w, h: self.h, data: self.data.iter().map(|&v| v as f32).collect() }
    }

    /// cv2.normalize(NORM_MINMAX, 0..255).
    pub fn normalize_minmax(&self) -> Gray {
        let (mn, mx) = self.data.iter().fold((255u8, 0u8), |(a, b), &v| (a.min(v), b.max(v)));
        if mx <= mn {
            return Gray::new(self.w, self.h, 0);
        }
        let scale = 255.0 / (mx - mn) as f64;
        let shift = -(mn as f64) * scale;
        Gray {
            w: self.w,
            h: self.h,
            data: self.data.iter().map(|&v| sat_u8((v as f64 * scale + shift).round_ties_even())).collect(),
        }
    }
}

#[inline]
fn sat_u8(v: f64) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

impl GrayF {
    pub fn zeros(w: usize, h: usize) -> Self {
        Self { w, h, data: vec![0.0; w * h] }
    }

    pub fn from_mask(mask: &[bool], w: usize, h: usize) -> Self {
        Self { w, h, data: mask.iter().map(|&b| if b { 1.0 } else { 0.0 }).collect() }
    }

    pub fn to_gray_rounded(&self) -> Gray {
        Gray { w: self.w, h: self.h, data: self.data.iter().map(|&v| sat_u8((v as f64).round_ties_even())).collect() }
    }
}

/// Seuil d'Otsu, algorithme exact d'OpenCV (getThreshVal_Otsu_8u).
pub fn otsu_threshold(px: &[u8]) -> u8 {
    let mut hist = [0u64; 256];
    for &v in px {
        hist[v as usize] += 1;
    }
    let n = px.len().max(1) as f64;
    let scale = 1.0 / n;
    let mu: f64 = hist.iter().enumerate().map(|(i, &c)| i as f64 * c as f64).sum::<f64>() * scale;
    let (mut mu1, mut q1, mut max_sigma, mut max_val) = (0.0f64, 0.0f64, 0.0f64, 0u8);
    let eps = f32::EPSILON as f64;
    for (i, &c) in hist.iter().enumerate() {
        let p_i = c as f64 * scale;
        mu1 *= q1;
        q1 += p_i;
        let q2 = 1.0 - q1;
        if q1.min(q2) < eps || q1.max(q2) > 1.0 - eps {
            continue;
        }
        mu1 = (mu1 + i as f64 * p_i) / q1;
        let mu2 = (mu - q1 * mu1) / q2;
        let sigma = q1 * q2 * (mu1 - mu2) * (mu1 - mu2);
        if sigma > max_sigma {
            max_sigma = sigma;
            max_val = i as u8;
        }
    }
    max_val
}

/// Médiane façon `np.median` puis `int()` (moyenne des 2 du milieu, tronquée).
pub fn median_u8<'a>(values: impl Iterator<Item = &'a u8>) -> Option<u8> {
    let mut hist = [0usize; 256];
    let mut n = 0usize;
    for &v in values {
        hist[v as usize] += 1;
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let kth = |k: usize| {
        let mut acc = 0;
        for (i, &c) in hist.iter().enumerate() {
            acc += c;
            if acc > k {
                return i;
            }
        }
        255
    };
    let m = if n % 2 == 1 { kth(n / 2) as f64 } else { (kth(n / 2 - 1) + kth(n / 2)) as f64 / 2.0 };
    Some(m as u8)
}

/// Dilatation 3×3 d'un masque (cv2.dilate, noyau plein).
pub fn dilate3(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut out = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if !mask[y * w + x] {
                continue;
            }
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    out[yy * w + xx] = true;
                }
            }
        }
    }
    out
}

// --------------------------------------------------------------------------------------------
// Redimensionnement
// --------------------------------------------------------------------------------------------

fn cubic_coeffs(x: f32) -> [f32; 4] {
    const A: f32 = -0.75;
    let c0 = ((A * (x + 1.0) - 5.0 * A) * (x + 1.0) + 8.0 * A) * (x + 1.0) - 4.0 * A;
    let c1 = ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0;
    let c2 = ((A + 2.0) * (1.0 - x) - (A + 3.0)) * (1.0 - x) * (1.0 - x) + 1.0;
    [c0, c1, c2, 1.0 - c0 - c1 - c2]
}

/// Pour chaque pixel de destination : indices source (bords répétés) et coefficients entiers
/// (×2048), comme cv::resize en INTER_CUBIC pour des images 8 bits.
fn cubic_tab(src: usize, dst: usize) -> Vec<([usize; 4], [i32; 4])> {
    let scale = src as f64 / dst as f64;
    (0..dst)
        .map(|d| {
            let f = ((d as f64 + 0.5) * scale - 0.5) as f32;
            let s = f.floor();
            let fx = f - s;
            let s = s as i64;
            let c = cubic_coeffs(fx);
            let mut idx = [0usize; 4];
            let mut co = [0i32; 4];
            for k in 0..4 {
                idx[k] = (s - 1 + k as i64).clamp(0, src as i64 - 1) as usize;
                co[k] = (c[k] * 2048.0).round_ties_even() as i32;
            }
            (idx, co)
        })
        .collect()
}

/// cv2.resize(INTER_CUBIC) pour une image 8 bits.
pub fn resize_cubic(src: &Gray, nw: usize, nh: usize) -> Gray {
    if src.is_empty() || nw == 0 || nh == 0 {
        return Gray::new(nw, nh, 0);
    }
    let xt = cubic_tab(src.w, nw);
    let yt = cubic_tab(src.h, nh);
    // passe horizontale (entiers ×2048), lignes source mises en cache
    let mut rows: Vec<Option<Vec<i32>>> = vec![None; src.h];
    let mut out = Gray::new(nw, nh, 0);
    for (dy, (yi, yc)) in yt.iter().enumerate() {
        for &sy in yi {
            if rows[sy].is_none() {
                let line = &src.data[sy * src.w..(sy + 1) * src.w];
                rows[sy] = Some(
                    xt.iter()
                        .map(|(xi, xc)| (0..4).map(|k| line[xi[k]] as i32 * xc[k]).sum())
                        .collect(),
                );
            }
        }
        for dx in 0..nw {
            let mut v: i64 = 0;
            for k in 0..4 {
                v += rows[yi[k]].as_ref().unwrap()[dx] as i64 * yc[k] as i64;
            }
            let v = (v + (1 << 21)) >> 22;
            out.data[dy * nw + dx] = v.clamp(0, 255) as u8;
        }
    }
    out
}

/// Poids de la réduction par moyenne de surface (computeResizeAreaTab d'OpenCV).
fn area_tab(src: usize, dst: usize) -> Vec<Vec<(usize, f64)>> {
    let scale = src as f64 / dst as f64;
    (0..dst)
        .map(|dx| {
            let mut tab = Vec::new();
            let fsx1 = dx as f64 * scale;
            let fsx2 = fsx1 + scale;
            let cell = scale.min(src as f64 - fsx1);
            let mut sx2 = fsx2.floor() as i64;
            sx2 = sx2.min(src as i64 - 1);
            let sx1 = (fsx1.ceil() as i64).min(sx2);
            if sx1 as f64 - fsx1 > 1e-3 {
                tab.push(((sx1 - 1) as usize, (sx1 as f64 - fsx1) / cell));
            }
            for sx in sx1..sx2 {
                tab.push((sx as usize, 1.0 / cell));
            }
            if fsx2 - sx2 as f64 > 1e-3 {
                tab.push((sx2 as usize, (fsx2 - sx2 as f64).min(1.0).min(cell) / cell));
            }
            tab
        })
        .collect()
}

/// Agrandissement en INTER_AREA : interpolation linéaire aux coefficients particuliers d'OpenCV.
fn area_up_tab(src: usize, dst: usize) -> Vec<(usize, usize, f32)> {
    let scale = src as f64 / dst as f64;
    let inv = dst as f64 / src as f64;
    (0..dst)
        .map(|d| {
            let mut sx = (d as f64 * scale).floor() as i64;
            let mut fx = ((d + 1) as f64 - (sx + 1) as f64 * inv) as f32;
            fx = if fx <= 0.0 { 0.0 } else { fx - fx.floor() };
            if sx < 0 {
                fx = 0.0;
                sx = 0;
            }
            if sx >= src as i64 - 1 {
                fx = 0.0;
                sx = src as i64 - 1;
            }
            let s = sx as usize;
            (s, (s + 1).min(src - 1), fx)
        })
        .collect()
}

/// cv2.resize(INTER_AREA) sur une image flottante.
pub fn resize_area_f(src: &GrayF, nw: usize, nh: usize) -> GrayF {
    let mut out = GrayF::zeros(nw, nh);
    if src.w == 0 || src.h == 0 || nw == 0 || nh == 0 {
        return out;
    }
    if src.w >= nw && src.h >= nh {
        let xt = area_tab(src.w, nw);
        let yt = area_tab(src.h, nh);
        for (dy, ys) in yt.iter().enumerate() {
            for (dx, xs) in xt.iter().enumerate() {
                let mut acc = 0.0f64;
                for &(sy, wy) in ys {
                    let row = &src.data[sy * src.w..];
                    let mut r = 0.0f64;
                    for &(sx, wx) in xs {
                        r += row[sx] as f64 * wx;
                    }
                    acc += r * wy;
                }
                out.data[dy * nw + dx] = acc as f32;
            }
        }
    } else {
        let xt = area_up_tab(src.w, nw);
        let yt = area_up_tab(src.h, nh);
        for (dy, &(y0, y1, fy)) in yt.iter().enumerate() {
            for (dx, &(x0, x1, fx)) in xt.iter().enumerate() {
                let r0 = src.data[y0 * src.w + x0] * (1.0 - fx) + src.data[y0 * src.w + x1] * fx;
                let r1 = src.data[y1 * src.w + x0] * (1.0 - fx) + src.data[y1 * src.w + x1] * fx;
                out.data[dy * nw + dx] = r0 * (1.0 - fy) + r1 * fy;
            }
        }
    }
    out
}

/// cv2.resize(INTER_AREA) pour une image 8 bits.
pub fn resize_area(src: &Gray, nw: usize, nh: usize) -> Gray {
    resize_area_f(&src.to_f32(), nw, nh).to_gray_rounded()
}

/// Taille de sortie de `cv2.resize(img, None, fx=f, fy=f)`.
pub fn scaled_size(w: usize, h: usize, f: f64) -> (usize, usize) {
    (((w as f64 * f).round_ties_even() as usize).max(1), ((h as f64 * f).round_ties_even() as usize).max(1))
}

/// `cv2.resize(img, None, fx=0.5, fy=0.5, interpolation=INTER_AREA)` : moyenne 2×2.
pub fn half_area(src: &Gray) -> Gray {
    let (nw, nh) = scaled_size(src.w, src.h, 0.5);
    let mut out = Gray::new(nw, nh, 0);
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = 0u32;
            let mut n = 0u32;
            for yy in 2 * y..(2 * y + 2).min(src.h) {
                for xx in 2 * x..(2 * x + 2).min(src.w) {
                    sum += src.at(xx, yy) as u32;
                    n += 1;
                }
            }
            out.data[y * nw + x] = ((sum as f64 / n.max(1) as f64).round_ties_even()) as u8;
        }
    }
    out
}

/// Flou gaussien (cv2.GaussianBlur, noyau automatique, bords en miroir).
pub fn gaussian_blur(src: &Gray, sigma: f64) -> Gray {
    let k = (((sigma * 3.0 * 2.0 + 1.0).round() as usize) | 1).max(1);
    let r = (k / 2) as i64;
    let mut ker: Vec<f64> = (-r..=r).map(|i| (-(i * i) as f64 / (2.0 * sigma * sigma)).exp()).collect();
    let s: f64 = ker.iter().sum();
    ker.iter_mut().for_each(|v| *v /= s);
    let refl = |i: i64, n: usize| -> usize {
        let n = n as i64;
        if n == 1 {
            return 0;
        }
        let mut i = i;
        while i < 0 || i >= n {
            i = if i < 0 { -i } else { 2 * n - 2 - i };
        }
        i as usize
    };
    let mut tmp = vec![0f64; src.w * src.h];
    for y in 0..src.h {
        for x in 0..src.w {
            tmp[y * src.w + x] =
                ker.iter().enumerate().map(|(j, k)| k * src.at(refl(x as i64 + j as i64 - r, src.w), y) as f64).sum();
        }
    }
    let mut out = Gray::new(src.w, src.h, 0);
    for y in 0..src.h {
        for x in 0..src.w {
            let v: f64 =
                ker.iter().enumerate().map(|(j, k)| k * tmp[refl(y as i64 + j as i64 - r, src.h) * src.w + x]).sum();
            out.data[y * src.w + x] = v.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

// --------------------------------------------------------------------------------------------
// Composantes connexes
// --------------------------------------------------------------------------------------------

/// Boîte d'une tache : x, y, largeur, hauteur, surface (cv2.connectedComponentsWithStats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Blob {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub area: usize,
}

/// Taches 8-connexes d'un masque, dans l'ordre d'OpenCV (1er pixel de chaque tache en balayage).
/// `labels` (si demandé) : 0 = fond, k = tache k-1.
pub fn components(mask: &[bool], w: usize, h: usize, want_labels: bool) -> (Vec<Blob>, Vec<u32>) {
    let mut labels = vec![0u32; w * h];
    let mut blobs = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !mask[start] || labels[start] != 0 {
            continue;
        }
        let id = blobs.len() as u32 + 1;
        let (mut x0, mut y0, mut x1, mut y1, mut area) = (usize::MAX, usize::MAX, 0, 0, 0);
        labels[start] = id;
        stack.push(start);
        while let Some(p) = stack.pop() {
            let (x, y) = (p % w, p / w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            area += 1;
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    let q = yy * w + xx;
                    if mask[q] && labels[q] == 0 {
                        labels[q] = id;
                        stack.push(q);
                    }
                }
            }
        }
        blobs.push(Blob { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1, area });
    }
    if !want_labels {
        labels.clear();
    }
    (blobs, labels)
}

// --------------------------------------------------------------------------------------------
// Recherche de motif
// --------------------------------------------------------------------------------------------

/// cv2.matchTemplate(TM_CCOEFF_NORMED). Retourne (largeur, hauteur, scores).
pub fn match_template(img: &Gray, tpl: &Gray) -> (usize, usize, Vec<f32>) {
    TemplateMatcher::new(img).match_tpl(tpl)
}

/// Recherche d'un ou plusieurs motifs dans la même image (TM_CCOEFF_NORMED).
/// Grandes images : corrélation par FFT (transformée de l'image calculée une seule fois).
pub struct TemplateMatcher<'a> {
    img: &'a Gray,
    s1: Vec<f64>,
    s2: Vec<f64>,
    fft: std::cell::RefCell<Option<Spectrum>>,
}

type C64 = rustfft::num_complex::Complex<f64>;

/// Transformée 2D réelle de l'image (lignes : réelle -> complexe ; colonnes : complexe),
/// rangée par colonne (`cols` colonnes de `h` valeurs), avec les plans de calcul.
struct Spectrum {
    w: usize,
    h: usize,
    cols: usize,
    data: Vec<C64>,
    r2c: std::sync::Arc<dyn realfft::RealToComplex<f64>>,
    c2r: std::sync::Arc<dyn realfft::ComplexToReal<f64>>,
    fwd: std::sync::Arc<dyn rustfft::Fft<f64>>,
    inv: std::sync::Arc<dyn rustfft::Fft<f64>>,
}

impl Spectrum {
    fn new(w: usize, h: usize) -> Self {
        let mut rp = realfft::RealFftPlanner::<f64>::new();
        let mut cp = rustfft::FftPlanner::<f64>::new();
        Self {
            w,
            h,
            cols: w / 2 + 1,
            data: Vec::new(),
            r2c: rp.plan_fft_forward(w),
            c2r: rp.plan_fft_inverse(w),
            fwd: cp.plan_fft_forward(h),
            inv: cp.plan_fft_inverse(h),
        }
    }

    /// Transformée d'une image réelle `src` (largeur sw, hauteur sh), complétée de zéros.
    fn forward(&self, src: &[f64], sw: usize, sh: usize) -> Vec<C64> {
        let mut out = vec![C64::new(0.0, 0.0); self.cols * self.h];
        let mut row = vec![0f64; self.w];
        let mut spec = vec![C64::new(0.0, 0.0); self.cols];
        for y in 0..sh {
            row.iter_mut().for_each(|v| *v = 0.0);
            row[..sw].copy_from_slice(&src[y * sw..(y + 1) * sw]);
            self.r2c.process(&mut row, &mut spec).unwrap();
            for c in 0..self.cols {
                out[c * self.h + y] = spec[c];
            }
        }
        for col in out.chunks_exact_mut(self.h) {
            self.fwd.process(col);
        }
        out
    }

    /// Inverse : lignes `0..rh`, colonnes `0..rw` du résultat réel.
    fn inverse(&self, mut data: Vec<C64>, rw: usize, rh: usize) -> Vec<f64> {
        for col in data.chunks_exact_mut(self.h) {
            self.inv.process(col);
        }
        let norm = (self.w * self.h) as f64;
        let mut out = vec![0f64; rw * rh];
        let mut spec = vec![C64::new(0.0, 0.0); self.cols];
        let mut row = vec![0f64; self.w];
        for y in 0..rh {
            for c in 0..self.cols {
                spec[c] = data[c * self.h + y];
            }
            // composantes réelles imposées par la symétrie (sinon realfft refuse)
            spec[0].im = 0.0;
            if self.w % 2 == 0 {
                spec[self.cols - 1].im = 0.0;
            }
            self.c2r.process(&mut spec, &mut row).unwrap();
            for x in 0..rw {
                out[y * rw + x] = row[x] / norm;
            }
        }
        out
    }
}

impl<'a> TemplateMatcher<'a> {
    pub fn new(img: &'a Gray) -> Self {
        let iw = img.w + 1;
        let mut s1 = vec![0f64; iw * (img.h + 1)];
        let mut s2 = vec![0f64; iw * (img.h + 1)];
        for y in 0..img.h {
            let (mut r1, mut r2) = (0f64, 0f64);
            for x in 0..img.w {
                let v = img.data[y * img.w + x] as f64;
                r1 += v;
                r2 += v * v;
                s1[(y + 1) * iw + x + 1] = s1[y * iw + x + 1] + r1;
                s2[(y + 1) * iw + x + 1] = s2[y * iw + x + 1] + r2;
            }
        }
        Self { img, s1, s2, fft: std::cell::RefCell::new(None) }
    }

    /// Somme de I×(T - moyenne T) pour chaque position valide.
    fn correlate(&self, tz: &[f64], tw: usize, th: usize, rw: usize, rh: usize) -> Vec<f64> {
        let img = self.img;
        if (rw * rh) as f64 * (tw * th) as f64 <= 4.0e7 {
            let mut out = vec![0f64; rw * rh];
            for y in 0..rh {
                for x in 0..rw {
                    let mut num = 0f64;
                    for ty in 0..th {
                        let row = &img.data[(y + ty) * img.w + x..(y + ty) * img.w + x + tw];
                        let trow = &tz[ty * tw..(ty + 1) * tw];
                        for (a, b) in row.iter().zip(trow) {
                            num += *a as f64 * b;
                        }
                    }
                    out[y * rw + x] = num;
                }
            }
            return out;
        }
        let mut cache = self.fft.borrow_mut();
        if cache.is_none() {
            let sp = Spectrum::new(img.w, img.h);
            let src: Vec<f64> = img.data.iter().map(|&v| v as f64).collect();
            let data = sp.forward(&src, img.w, img.h);
            *cache = Some(Spectrum { data, ..sp });
        }
        let sp = cache.as_ref().unwrap();
        let mut t = sp.forward(tz, tw, th);
        for (b, i) in t.iter_mut().zip(&sp.data) {
            *b = i * b.conj();
        }
        sp.inverse(t, rw, rh)
    }

    pub fn match_tpl(&self, tpl: &Gray) -> (usize, usize, Vec<f32>) {
        let img = self.img;
        if tpl.w > img.w || tpl.h > img.h || tpl.is_empty() {
            return (0, 0, Vec::new());
        }
        let (rw, rh) = (img.w - tpl.w + 1, img.h - tpl.h + 1);
        let n = (tpl.w * tpl.h) as f64;
        let t_mean = tpl.data.iter().map(|&v| v as f64).sum::<f64>() / n;
        let tz: Vec<f64> = tpl.data.iter().map(|&v| v as f64 - t_mean).collect();
        let t_norm = tz.iter().map(|v| v * v).sum::<f64>().sqrt();
        let nums = self.correlate(&tz, tpl.w, tpl.h, rw, rh);
        let iw = img.w + 1;
        let rect = |s: &[f64], x: usize, y: usize| {
            s[(y + tpl.h) * iw + x + tpl.w] - s[y * iw + x + tpl.w] - s[(y + tpl.h) * iw + x] + s[y * iw + x]
        };
        let mut out = vec![0f32; rw * rh];
        for y in 0..rh {
            for x in 0..rw {
                let num = nums[y * rw + x];
                let sum = rect(&self.s1, x, y);
                let sq = rect(&self.s2, x, y);
                let t = (sq - sum * sum / n).max(0.0).sqrt() * t_norm;
                let r = if num.abs() < t {
                    num / t
                } else if num.abs() < t * 1.125 {
                    num.signum()
                } else {
                    0.0
                };
                out[y * rw + x] = r as f32;
            }
        }
        (rw, rh, out)
    }

    /// Meilleur score et sa position, ou -1 si le motif ne rentre pas.
    pub fn best(&self, tpl: &Gray) -> (f32, (usize, usize)) {
        let (rw, _, s) = self.match_tpl(tpl);
        match max_loc(rw, &s) {
            Some((v, x, y)) => (v, (x, y)),
            None => (-1.0, (0, 0)),
        }
    }
}

/// Meilleur score et sa position (cv2.minMaxLoc, 1er maximum en balayage).
pub fn max_loc(w: usize, scores: &[f32]) -> Option<(f32, usize, usize)> {
    let mut best: Option<(f32, usize)> = None;
    for (i, &s) in scores.iter().enumerate() {
        if best.map_or(true, |(b, _)| s > b) {
            best = Some((s, i));
        }
    }
    best.map(|(s, i)| (s, i % w, i / w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn otsu_splits_two_levels() {
        let mut px = vec![10u8; 50];
        px.extend(vec![200u8; 50]);
        let t = otsu_threshold(&px);
        assert!((10..200).contains(&t));
    }

    #[test]
    fn median_even_truncates() {
        assert_eq!(median_u8([1u8, 4].iter()), Some(2));
        assert_eq!(median_u8([3u8, 1, 2].iter()), Some(2));
    }

    #[test]
    fn components_in_scan_order() {
        // deux taches : la 2e commence plus haut mais plus à droite
        let w = 5;
        let m: Vec<bool> = [0, 0, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 0, 0, 0].iter().map(|&v| v == 1).collect();
        let (b, _) = components(&m, w, 3, false);
        assert_eq!(b.len(), 2);
        assert_eq!((b[0].x, b[0].y), (3, 0));
        assert_eq!((b[1].x, b[1].y, b[1].h), (0, 1, 2));
    }

    #[test]
    fn match_template_finds_patch() {
        let mut img = Gray::new(20, 10, 0);
        let mut seed = 12345u32;
        for v in img.data.iter_mut() {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            *v = (seed >> 16) as u8;
        }
        let tpl = img.crop(7, 3, 5, 4);
        let (rw, _, s) = match_template(&img, &tpl);
        let (best, x, y) = max_loc(rw, &s).unwrap();
        assert!((best - 1.0).abs() < 1e-5);
        assert_eq!((x, y), (7, 3));
    }

    #[test]
    fn fft_matches_direct() {
        let mut img = Gray::new(700, 300, 0);
        let mut seed = 7u32;
        for v in img.data.iter_mut() {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            *v = (seed >> 16) as u8;
        }
        let tpl = img.crop(410, 120, 160, 40); // assez grand pour passer par la FFT
        let m = TemplateMatcher::new(&img);
        let (best, (x, y)) = m.best(&tpl);
        assert!((best - 1.0).abs() < 1e-4, "{best}");
        assert_eq!((x, y), (410, 120));
    }

    #[test]
    fn cubic_identity_scale() {
        let g = Gray { w: 3, h: 2, data: vec![0, 100, 200, 50, 150, 250] };
        assert_eq!(resize_cubic(&g, 3, 2), g);
    }
}
