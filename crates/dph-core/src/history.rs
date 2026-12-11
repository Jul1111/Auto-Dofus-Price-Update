//! Historique des prix (CSV, même format que la version Python).

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;

use crate::config::Config;
use crate::ocr::Reading;

pub const HISTORY_HEADER: [&str; 13] = [
    "ts", "datetime", "action", "lot", "selected_qty", "read_price", "confidence", "new_price", "status", "mode", "value",
    "rounding", "item",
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
pub fn log_history(path: &Path, action: &str, lot: Option<i64>, selected: Option<i64>, reading: Option<&Reading>, new_price: Option<i64>, status: &str, cfg: &Config) {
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
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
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

#[cfg(test)]
mod tests {
    use super::*;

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
