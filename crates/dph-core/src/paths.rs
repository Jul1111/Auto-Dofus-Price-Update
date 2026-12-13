//! Dossiers de l'outil.

use std::path::PathBuf;

/// Où ranger réglages, calibration, chiffres appris, historique.
///
/// Windows : même dossier que la version exe Python (`%APPDATA%\Dofus Price Helper`), les
/// réglages existants sont repris. macOS : `~/Library/Application Support/Dofus Price Helper`.
/// Linux : `~/.config/Dofus Price Helper`. `DPH_DATA_DIR` le remplace (tests, version portable).
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("DPH_DATA_DIR") {
        return PathBuf::from(d);
    }
    #[cfg(target_os = "macos")]
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join("Library/Application Support/Dofus Price Helper");
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Dofus Price Helper")
}

/// Crée le dossier de données s'il manque et le retourne.
pub fn ensure_data_dir() -> PathBuf {
    let d = data_dir();
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Dossier de l'exécutable (fichiers livrés avec l'outil : Tesseract inclus, modèle HDV).
pub fn app_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

/// Dossiers où chercher les fichiers livrés avec l'outil (`modele_hdv`…) : à côté de l'exe
/// (Windows, version portable), dans `Contents/Resources` (application macOS), dans
/// `/usr/lib/Dofus Price Helper` (paquet .deb, AppImage).
pub fn resource_dirs() -> Vec<PathBuf> {
    let app = app_dir();
    let mut dirs = vec![app.clone()];
    if let Some(parent) = app.parent() {
        dirs.push(parent.join("Resources"));
        dirs.push(parent.join("lib").join("Dofus Price Helper"));
    }
    dirs
}

pub fn digits_path() -> PathBuf {
    data_dir().join("digit_templates.npz")
}

pub fn history_path() -> PathBuf {
    data_dir().join("dofus_price_history.csv")
}

pub fn my_prices_path() -> PathBuf {
    data_dir().join("dofus_my_prices.json")
}
