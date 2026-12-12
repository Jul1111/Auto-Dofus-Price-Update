//! Historique des prix (CSV, même format que la version Python).

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;

use crate::config::Config;
use crate::ocr::Reading;
use crate::sync::LockExt;

pub const HISTORY_HEADER: [&str; 13] = [
    "ts",
    "datetime",
    "action",
    "lot",
    "selected_qty",
    "read_price",
    "confidence",
    "new_price",
    "status",
    "mode",
    "value",
    "rounding",
    "item",
];

static LOCK: Mutex<()> = Mutex::new(());

fn py_float(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e16 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

/// Une ligne d'historique (colonne « item » laissée vide : gardée pour la compatibilité).
#[allow(clippy::too_many_arguments)]
pub fn log_history(
    path: &Path,
    action: &str,
    lot: Option<i64>,
    selected: Option<i64>,
    reading: Option<&Reading>,
    new_price: Option<i64>,
    status: &str,
    cfg: &Config,
) {
    let now = chrono::Local::now();
    let opt = |v: Option<i64>| v.filter(|&v| v != 0).map(|v| v.to_string()).unwrap_or_default();
    let row = vec![
        now.timestamp().to_string(),
        now.format("%Y-%m-%d %H:%M:%S").to_string(),
        action.to_string(),
        opt(lot),
        opt(selected),
        reading.and_then(|r| r.value).map(|v| v.to_string()).unwrap_or_default(),
        reading.map(|r| crate::pricing::fmt0(r.confidence)).unwrap_or_default(),
        new_price.map(|v| v.to_string()).unwrap_or_default(),
        status.to_string(),
        cfg.undercut_mode.clone(),
        py_float(cfg.undercut_value),
        cfg.rounding.clone(),
        String::new(),
    ];
    if let Err(e) = write_row(path, &row) {
        eprintln!("[Historique] Écriture impossible: {e}");
    }
}

fn write_row(path: &Path, row: &[String]) -> std::io::Result<()> {
    let _g = LOCK.lock_safe();
    if path.exists() {
        let mut rd = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_path(path)?;
        let header: Option<Vec<String>> = rd.records().next().and_then(|r| r.ok()).map(|r| r.iter().map(String::from).collect());
        let expected: Vec<String> = HISTORY_HEADER.iter().map(|s| s.to_string()).collect();
        if let Some(h) = header {
            if h == expected[..12] {
                // ancien format sans « item » : on ajoute la colonne, rien n'est perdu
                let mut rd = csv::ReaderBuilder::new().has_headers(true).flexible(true).from_path(path)?;
                let tmp = path.with_extension("tmp");
                {
                    let mut w = csv::Writer::from_path(&tmp)?;
                    w.write_record(HISTORY_HEADER)?;
                    for r in rd.records() {
                        let mut r: Vec<String> = r?.iter().map(String::from).collect();
                        r.push(String::new());
                        w.write_record(&r)?;
                    }
                    w.flush()?;
                }
                std::fs::rename(&tmp, path)?;
            } else if h != expected {
                let ts = chrono::Local::now().timestamp();
                let stem = path.file_stem().unwrap().to_string_lossy();
                std::fs::rename(path, path.with_file_name(format!("{stem}_old_{ts}.csv")))?;
            }
        }
    }
    let new_file = !path.exists();
    let f = OpenOptions::new().create(true).append(true).open(path)?;
    let mut w = csv::WriterBuilder::new().has_headers(false).from_writer(f);
    if new_file {
        w.write_record(HISTORY_HEADER)?;
    }
    w.write_record(row)?;
    w.flush()
}

/// Chiffres de l'accueil, d'après l'historique.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DayStats {
    /// Prix collés ou mis en vente par l'outil (pas les simples copies, ni les saisies refusées).
    pub sold: i64,
    /// Ventes remises sous le moins cher (modification confirmée).
    pub relisted: i64,
    /// Total des prix de `sold`.
    pub kamas: i64,
}

/// Statistiques des lignes de l'historique datées de `since` (horodatage Unix) ou après.
pub fn day_stats(path: &Path, since: f64) -> DayStats {
    let mut s = DayStats::default();
    let Ok(mut rd) = csv::ReaderBuilder::new().flexible(true).from_path(path) else { return s };
    let h: Vec<String> = rd.headers().map(|h| h.iter().map(String::from).collect()).unwrap_or_default();
    let col = |n: &str| h.iter().position(|c| c == n);
    let (ts, action, price, status) = (col("ts"), col("action"), col("new_price"), col("status"));
    for r in rd.records().flatten() {
        let get = |i: Option<usize>| i.and_then(|i| r.get(i)).unwrap_or("");
        if get(ts).parse::<f64>().unwrap_or(0.0) < since {
            continue;
        }
        match get(action) {
            // « copy » : prix seulement copié ; « PAS validé » : relecture du champ fausse.
            "sell" if !get(status).contains("PAS validé") => {
                s.sold += 1;
                s.kamas += get(price).parse::<f64>().unwrap_or(0.0) as i64;
            }
            "relist" if !["not_validated", "unconfirmed"].contains(&get(status)) => s.relisted += 1,
            _ => {}
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_stats_skip_copies_refusals_and_older_rows() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("h.csv");
        let rows = [
            "50,d,sell,1,1,35,95,34,saisi + mis en vente,fixed,1.0,none,",
            "100,d,sell,1,1,35,95,34,saisi + mis en vente,fixed,1.0,none,",
            "100,d,sell,1,1,35,95,20,sell_all,fixed,1.0,none,",
            "100,d,copy,1,1,35,95,34,copié,fixed,1.0,none,",
            "100,d,sell,1,1,35,95,34,\"saisi, PAS validé (champ lu : 3 au lieu de 34)\",fixed,1.0,none,",
            "100,d,relist,1,1,35,95,34,modified,fixed,1.0,none,",
            "100,d,relist,1,1,35,95,34,unconfirmed,fixed,1.0,none,",
        ];
        std::fs::write(
            &p,
            format!(
                "{}
{}
",
                HISTORY_HEADER.join(","),
                rows.join(
                    "
"
                )
            ),
        )
        .unwrap();
        assert_eq!(day_stats(&p, 100.0), DayStats { sold: 2, relisted: 1, kamas: 54 });
        assert_eq!(day_stats(&dir.path().join("absent.csv"), 0.0), DayStats::default());
    }

    #[test]
    fn writes_and_upgrades_old_format() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("h.csv");
        std::fs::write(&p, format!("{}\n1,2,a,1,1,5,90,4,ok,fixed,1.0,none\n", HISTORY_HEADER[..12].join(","))).unwrap();
        log_history(&p, "sell", Some(1), Some(1), Some(&Reading::new(Some(5), 95.4)), Some(4), "pasted", &Config::default());
        let t = std::fs::read_to_string(&p).unwrap();
        let lines: Vec<&str> = t.lines().collect();
        assert_eq!(lines[0], HISTORY_HEADER.join(","));
        assert!(lines[1].ends_with("none,"));
        assert!(lines[2].contains(",sell,1,1,5,95,4,pasted,fixed,1.0,none,"));
    }
}
