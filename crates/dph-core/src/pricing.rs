//! Calcul du prix (fonctions pures).

use std::collections::BTreeMap;

/// Prix lus par lot (`None` = rien lu pour ce lot).
pub type Prices = BTreeMap<i64, Option<i64>>;

/// Prix plancher du lot = ratio × prix moyen (par objet) × lot, arrondi au-dessus.
pub fn floor_price(lot: i64, avg: Option<i64>, ratio: f64) -> Option<i64> {
    let avg = avg.filter(|&a| a != 0)?;
    if ratio <= 0.0 {
        return None;
    }
    // arrondi à 6 décimales d'abord : 3 × 0,8 × 10 = 24,000000000000004 en flottant -> 25
    let v = round_to(avg as f64 * ratio * lot as f64, 6).ceil() as i64;
    Some(v.max(1))
}

fn round_to(v: f64, digits: i32) -> f64 {
    let m = 10f64.powi(digits);
    (v * m).round_ties_even() / m
}

/// Mode d'arrondi : toujours VERS LE BAS (ne doit jamais remonter le prix).
pub fn smart_round(p: i64, mode: &str) -> i64 {
    match mode {
        "down_10" => p.div_euclid(10) * 10,
        "down_100" => p.div_euclid(100) * 100,
        "end_9" => {
            if p.rem_euclid(10) == 9 {
                p
            } else {
                p - p.rem_euclid(10) - 1
            }
        }
        _ => p,
    }
}

/// Prix d'undercut. Garantit nouveau < prix (sauf si on bute sur `min_price`).
pub fn compute_price(price: Option<i64>, mode: &str, value: f64, rounding: &str, min_price: i64) -> Option<i64> {
    let price = price?;
    let mut new_p = if mode == "percent" {
        let v = if value.is_finite() { value } else { 1.0 };
        (price as f64 * (1.0 - v / 100.0)).trunc() as i64
    } else {
        let v = if value.is_finite() { value.trunc() as i64 } else { 1 };
        price - v
    };
    new_p = smart_round(new_p, rounding);
    if new_p >= price {
        new_p = price - 1;
    }
    Some(new_p.max(min_price))
}

/// Lot au meilleur prix unitaire. Ex aequo (± tolérance) -> plus petit lot.
pub fn pick_best_lot(prices: &Prices, tolerance: f64) -> Option<i64> {
    let unit: Vec<(i64, f64)> =
        prices.iter().filter_map(|(&l, p)| p.filter(|&p| p != 0).map(|p| (l, p as f64 / l as f64))).collect();
    let best = unit.iter().map(|u| u.1).fold(f64::NAN, f64::max);
    if unit.is_empty() {
        return None;
    }
    unit.iter().filter(|u| u.1 >= best * (1.0 - tolerance)).map(|u| u.0).min()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Écart du prix unitaire du lot vs les autres lots (chiffre perdu ou ajouté).
pub fn check_coherence(lot: i64, prices: &Prices, max_ratio: f64) -> Option<String> {
    let p = prices.get(&lot).copied().flatten().filter(|&p| p != 0)?;
    let others: Vec<f64> = prices
        .iter()
        .filter(|(&l, q)| l != lot && q.map_or(false, |q| q != 0))
        .map(|(&l, q)| q.unwrap() as f64 / l as f64)
        .collect();
    if others.is_empty() {
        return None;
    }
    let u = p as f64 / lot as f64;
    let reference = median(others);
    if reference <= 0.0 {
        return None;
    }
    let ratio = u / reference;
    if ratio > max_ratio || ratio < 1.0 / max_ratio {
        return Some(format!(
            "prix unitaire {} vs {} pour les autres lots (x{:.1})",
            fmt0(u),
            fmt0(reference),
            ratio
        ));
    }
    None
}

/// `f"{x:.0f}"` de Python (arrondi au pair).
pub fn fmt0(x: f64) -> String {
    format!("{}", x.round_ties_even() as i64)
}

/// Personne ne vend ce lot : estimation = plus bas prix unitaire des autres lots × lot.
pub fn derive_price(lot: i64, prices: &Prices) -> Option<i64> {
    let m = prices
        .iter()
        .filter(|(&l, p)| l != lot && p.map_or(false, |p| p != 0))
        .map(|(&l, p)| p.unwrap() as f64 / l as f64)
        .fold(f64::INFINITY, f64::min);
    if !m.is_finite() {
        return None;
    }
    Some(((m * lot as f64) as i64).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(v: &[(i64, Option<i64>)]) -> Prices {
        v.iter().copied().collect()
    }

    #[test]
    fn rounding_never_goes_up() {
        assert_eq!(smart_round(1234, "down_10"), 1230);
        assert_eq!(smart_round(1234, "down_100"), 1200);
        assert_eq!(smart_round(1234, "end_9"), 1229);
        assert_eq!(smart_round(1239, "end_9"), 1239);
        assert_eq!(smart_round(1234, "none"), 1234);
    }

    #[test]
    fn compute_price_undercuts() {
        assert_eq!(compute_price(Some(100), "fixed", 1.0, "none", 1), Some(99));
        assert_eq!(compute_price(Some(100), "percent", 5.0, "none", 1), Some(95));
        assert_eq!(compute_price(Some(1000), "fixed", 1.0, "down_100", 1), Some(900));
        assert_eq!(compute_price(Some(10), "fixed", 0.0, "none", 1), Some(9));
        assert_eq!(compute_price(Some(2), "fixed", 5.0, "none", 1), Some(1));
        assert_eq!(compute_price(None, "fixed", 1.0, "none", 1), None);
    }

    #[test]
    fn floor_price_rounds_float_noise() {
        assert_eq!(floor_price(10, Some(3), 0.8), Some(24));
        assert_eq!(floor_price(1, None, 0.7), None);
        assert_eq!(floor_price(1, Some(10), 0.0), None);
    }

    #[test]
    fn best_lot_and_coherence() {
        let prices = p(&[(1, Some(35)), (10, Some(184)), (100, Some(1789)), (1000, Some(17875))]);
        assert_eq!(pick_best_lot(&prices, 0.01), Some(1));
        assert!(check_coherence(1, &prices, 5.0).is_none());
        let bad = p(&[(1, Some(35)), (10, Some(18)), (100, Some(1789))]);
        assert!(check_coherence(10, &bad, 5.0).unwrap().starts_with("prix unitaire 2 vs"));
        assert_eq!(derive_price(1000, &prices), Some(17890));
    }
}
