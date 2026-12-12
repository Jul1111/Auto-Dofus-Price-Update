//! Tes prix : reconnaître TES ventes dans le tableau (pas d'undercut contre toi-même).

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::img::Bgr;
use crate::sync::LockExt;

/// Un prix de vente vu ou posé est oublié après 2 jours.
pub const MY_PRICES_TTL: f64 = 2.0 * 86400.0;

pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Empreinte de l'objet = image binarisée de son nom (même objet -> mêmes pixels), identique à
/// la version Python (`sha1(np.packbits(ink) + str(shape))[:16]`). `None` si rien n'est écrit.
pub fn item_key(img: Option<&Bgr>) -> Option<String> {
    let img = img.filter(|i| !i.is_empty())?;
    let g = img.to_gray();
    let ink: Vec<bool> = g.data.iter().map(|&v| v > 110).collect();
    if ink.iter().filter(|&&b| b).count() < 15 {
        return None;
    }
    let mut bytes: Vec<u8> = ink.chunks(8).map(|c| c.iter().enumerate().fold(0u8, |a, (i, &b)| a | ((b as u8) << (7 - i)))).collect();
    bytes.extend(format!("({}, {})", g.h, g.w).as_bytes());
    use sha1::{Digest, Sha1};
    Some(hex::encode(Sha1::digest(&bytes))[..16].to_string())
}

/// Prix de tes ventes en cours, par objet (empreinte du nom) et par lot.
/// - « sûr » (objet reconnu, vente confirmée ou prix lu) : gardé 2 jours, sur le disque ;
/// - sinon : mémoire courte (OWN_PRICE_TTL), par lot seulement.
pub struct MyPrices {
    pub path: Option<PathBuf>,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    data: Option<BTreeMap<String, BTreeMap<String, f64>>>, // "clé|lot" -> {prix: t}
    short: HashMap<(Option<String>, i64, i64), f64>,
}

impl Inner {
    fn load(&mut self, path: &Option<PathBuf>) -> &mut BTreeMap<String, BTreeMap<String, f64>> {
        if self.data.is_none() {
            let d = path
                .as_ref()
                .filter(|p| p.exists())
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            self.data = Some(d);
        }
        self.data.as_mut().unwrap()
    }

    fn save(&mut self, path: &Option<PathBuf>) {
        let Some(p) = path else { return };
        let t = now();
        let data = self.data.get_or_insert_with(Default::default);
        for v in data.values_mut() {
            v.retain(|_, ts| t - *ts <= MY_PRICES_TTL);
        }
        data.retain(|_, v| !v.is_empty());
        let tmp = p.with_extension("tmp");
        let res = std::fs::write(&tmp, serde_json::to_string(data).unwrap()).and_then(|_| std::fs::rename(&tmp, p));
        if let Err(e) = res {
            eprintln!("[Prix en vente] Sauvegarde impossible : {e}");
        }
    }
}

impl MyPrices {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self { path, inner: Mutex::new(Inner::default()) }
    }

    pub fn has(&self, key: Option<&str>, lot: i64, price: Option<i64>, short_ttl: f64) -> bool {
        let Some(price) = price else { return false };
        let t = now();
        let mut g = self.inner.lock_safe();
        if let Some(k) = key {
            if let Some(ts) = g.load(&self.path).get(&format!("{k}|{lot}")).and_then(|m| m.get(&price.to_string())) {
                if t - ts <= MY_PRICES_TTL {
                    return true;
                }
            }
        }
        // clé None = objet non reconnu à ce moment-là : peut être le même objet (prudence)
        [key.map(String::from), None]
            .into_iter()
            .any(|k| g.short.get(&(k, lot, price)).map_or(false, |ts| t - ts <= short_ttl))
    }

    /// Après un parcours COMPLET de « mes ventes » : seules les ventes vues existent encore.
    pub fn keep_only(&self, listed: &std::collections::HashSet<(String, i64, i64)>) -> usize {
        let mut g = self.inner.lock_safe();
        let mut removed = 0;
        let data = g.load(&self.path);
        for (k, prices) in data.iter_mut() {
            let (key, lot) = k.rsplit_once('|').unwrap_or((k.as_str(), ""));
            let lot: Option<i64> = lot.parse().ok();
            prices.retain(|p, _| {
                let seen = match (lot, p.parse::<i64>().ok()) {
                    (Some(l), Some(p)) => listed.contains(&(key.to_string(), l, p)),
                    _ => false,
                };
                removed += (!seen) as usize;
                seen
            });
        }
        if removed > 0 {
            g.save(&self.path);
        }
        removed
    }

    /// Note une de tes ventes à `price`. `replaces` = son ancien prix (modifiée).
    pub fn add(&self, key: Option<&str>, lot: i64, price: Option<i64>, sure: bool, replaces: Option<i64>) {
        let Some(price) = price else { return };
        let mut g = self.inner.lock_safe();
        g.short.insert((key.map(String::from), lot, price), now());
        let Some(k) = key.filter(|_| sure) else { return };
        let entry = g.load(&self.path).entry(format!("{k}|{lot}")).or_default();
        if let Some(r) = replaces.filter(|&r| r != price) {
            entry.remove(&r.to_string());
        }
        entry.insert(price.to_string(), now());
        g.save(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_prices_short_and_long() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("p.json");
        let m = MyPrices::new(Some(p.clone()));
        m.add(Some("abc"), 10, Some(500), true, None);
        assert!(m.has(Some("abc"), 10, Some(500), 0.0));
        assert!(!m.has(Some("abc"), 1, Some(500), 0.0));
        let m2 = MyPrices::new(Some(p));
        assert!(m2.has(Some("abc"), 10, Some(500), 0.0));
        m2.add(None, 1, Some(42), true, None);
        assert!(m2.has(Some("zzz"), 1, Some(42), 60.0));
        m2.add(Some("abc"), 10, Some(480), true, Some(500));
        assert!(!m2.has(Some("abc"), 10, Some(500), 0.0));
        let listed = [("abc".to_string(), 10, 480)].into_iter().collect();
        assert_eq!(m2.keep_only(&listed), 0);
    }
}
