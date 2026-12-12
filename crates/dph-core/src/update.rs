//! Mise à jour en un clic, comme la version Python.
//!
//! La dernière version publiée (GitHub Releases, `/releases/latest`) est comparée à la nôtre.
//! Son fichier est téléchargé puis vérifié (taille et empreinte SHA-256 données par GitHub) :
//! - version installée (un `uninstall.exe` à côté de l'exe) : l'installeur est lancé en mode
//!   passif (`/P /UPDATE /R`) ; il ferme l'outil, remplace ses fichiers et le relance ;
//! - version portable : le zip est décompressé à part, l'exe en cours est renommé en `.old`
//!   (Windows interdit de le supprimer, pas de le renommer), les nouveaux fichiers sont copiés
//!   à la place et l'outil redémarre. Le `.old` est supprimé au lancement suivant.
//!
//! Réglages, calibration et historique sont dans le dossier de données : jamais touchés.
//!
//! Les releases antérieures à [`FIRST_RUST`] sont celles de la version Python : ignorées.
//! Le zip portable ne commence pas par « DofusPriceHelper » : l'outil Python, qui cherche un
//! `DofusPriceHelper*.zip`, ne tente donc pas de l'installer et ouvre la page de la release.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const REPO: &str = "Jul1111/Auto-Dofus-Price-Update";
pub const RELEASES_PAGE: &str = "https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest";
const LATEST_API: &str = "https://api.github.com/repos/Jul1111/Auto-Dofus-Price-Update/releases/latest";
const USER_AGENT: &str = "DofusPriceHelper";

/// Première version Rust : les releases plus anciennes sont celles de la version Python.
pub const FIRST_RUST: Version = (2, 0, 0);
/// Nom de l'exe dans le zip portable et dans le dossier d'installation.
pub const EXE_NAME: &str = "dofus-price-helper.exe";

pub type Version = (u64, u64, u64);

/// « v2.1.0 » ou « 2.1.0 » -> (2, 1, 0). Autre chose (suffixe, nombre de parties) : `None`.
pub fn parse_version(s: &str) -> Option<Version> {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut it = s.split('.').map(|p| p.parse::<u64>().ok());
    let v = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() {
        return None;
    }
    Some(v)
}

pub fn installer_name(tag: &str) -> String {
    format!("DofusPriceHelper-Setup-{tag}.exe")
}

pub fn portable_name(tag: &str) -> String {
    format!("Portable-DofusPriceHelper-{tag}.zip")
}

/// Un fichier publié avec la release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Empreinte donnée par GitHub (vide si absente).
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Release {
    pub tag: String,
    pub page_url: String,
    /// Notes de version (Markdown de GitHub).
    pub notes: String,
    pub installer: Option<Asset>,
    pub portable: Option<Asset>,
}

/// Comment l'outil a été installé (donc comment le mettre à jour).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallKind {
    Installer,
    Portable,
}

/// Installeur NSIS : il laisse un `uninstall.exe` à côté de l'exe.
pub fn install_kind(app_dir: &Path) -> InstallKind {
    if app_dir.join("uninstall.exe").is_file() {
        InstallKind::Installer
    } else {
        InstallKind::Portable
    }
}

impl Release {
    /// Fichier à télécharger pour ce type d'installation (`None` : pas installable en un clic).
    pub fn asset(&self, kind: InstallKind) -> Option<&Asset> {
        match kind {
            InstallKind::Installer => self.installer.as_ref(),
            InstallKind::Portable => self.portable.as_ref(),
        }
    }
}

/// Release plus récente que `current` d'après la réponse de GitHub (`/releases/latest`),
/// sinon `None` (même version, plus ancienne, version Python, brouillon, pré-version).
pub fn newer_release(current: &str, latest: &Value) -> Option<Release> {
    let cur = parse_version(current)?;
    let tag = latest.get("tag_name")?.as_str()?.to_string();
    let v = parse_version(&tag)?;
    let flag = |k: &str| latest.get(k).and_then(Value::as_bool).unwrap_or(false);
    if v <= cur || v < FIRST_RUST || flag("draft") || flag("prerelease") {
        return None;
    }
    let assets = latest.get("assets").and_then(Value::as_array).cloned().unwrap_or_default();
    let find = |name: &str| {
        assets.iter().find(|a| a.get("name").and_then(Value::as_str) == Some(name)).map(|a| Asset {
            name: name.to_string(),
            url: a.get("browser_download_url").and_then(Value::as_str).unwrap_or_default().to_string(),
            size: a.get("size").and_then(Value::as_u64).unwrap_or(0),
            sha256: a
                .get("digest")
                .and_then(Value::as_str)
                .and_then(|d| d.strip_prefix("sha256:"))
                .unwrap_or_default()
                .to_ascii_lowercase(),
        })
    };
    let str_of = |k: &str| latest.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let page = str_of("html_url");
    Some(Release {
        installer: find(&installer_name(&tag)).filter(|a| !a.url.is_empty()),
        portable: find(&portable_name(&tag)).filter(|a| !a.url.is_empty()),
        page_url: if page.is_empty() { RELEASES_PAGE.to_string() } else { page },
        notes: str_of("body"),
        tag,
    })
}

// ------------------------------------------------------------------ réseau

fn agent(timeout: Duration) -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| format!("connexion sécurisée impossible : {e}"))?;
    Ok(ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(5)).timeout(timeout).tls_connector(tls.into()).build())
}

/// Réponse de GitHub pour la dernière release. Hors ligne : erreur (à ignorer sans bruit).
pub fn fetch_latest() -> Result<Value, String> {
    let resp = agent(Duration::from_secs(8))?
        .get(LATEST_API)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub injoignable : {e}"))?;
    serde_json::from_reader(resp.into_reader()).map_err(|e| format!("réponse de GitHub illisible : {e}"))
}

/// Télécharge `asset` dans `dir` et vérifie taille et empreinte. `progress(reçu, total)`.
pub fn download(asset: &Asset, dir: &Path, progress: impl FnMut(u64, u64)) -> Result<PathBuf, String> {
    let resp = agent(Duration::from_secs(600))?
        .get(&asset.url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("téléchargement impossible : {e}"))?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let out = dir.join(&asset.name);
    let file = fs::File::create(&out).map_err(|e| format!("{} : {e}", out.display()))?;
    if let Err(e) = copy_verified(resp.into_reader(), file, asset, progress) {
        let _ = fs::remove_file(&out);
        return Err(e);
    }
    Ok(out)
}

/// Copie `src` dans `dst` en calculant l'empreinte, puis compare taille et SHA-256 à `asset`.
pub fn copy_verified(mut src: impl Read, mut dst: impl Write, asset: &Asset, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut done: u64 = 0;
    loop {
        let n = src.read(&mut buf).map_err(|e| format!("téléchargement interrompu : {e}"))?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n]).map_err(|e| format!("écriture impossible : {e}"))?;
        hasher.update(&buf[..n]);
        done += n as u64;
        progress(done, asset.size);
    }
    dst.flush().map_err(|e| e.to_string())?;
    if asset.size != 0 && done != asset.size {
        return Err(format!("téléchargement incomplet ({done} octets sur {})", asset.size));
    }
    if !asset.sha256.is_empty() && hex::encode(hasher.finalize()) != asset.sha256 {
        return Err("fichier téléchargé corrompu (empreinte SHA-256 différente)".into());
    }
    Ok(())
}

// ------------------------------------------------------------------ installation

/// Version installée : lance l'installeur en mode passif (barre de progression, aucune
/// question). Il ferme l'outil s'il tourne encore, installe et le relance (`/R`).
/// L'appelant doit quitter juste après.
pub fn run_installer(installer: &Path) -> Result<(), String> {
    std::process::Command::new(installer)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("lancement de l'installeur impossible : {e}"))
}

/// Version portable : décompresse le zip dans `dest` et vérifie qu'il contient l'outil.
/// Un chemin qui sortirait de `dest` fait refuser le zip.
pub fn unpack_portable(zip_path: &Path, dest: &Path) -> Result<PathBuf, String> {
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(file).map_err(|e| format!("zip illisible : {e}"))?;
    for i in 0..z.len() {
        let mut entry = z.by_index(i).map_err(|e| format!("zip illisible : {e}"))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!("zip refusé (chemin suspect : {})", entry.name()));
        };
        let target = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = fs::File::create(&target).map_err(|e| format!("{} : {e}", target.display()))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| format!("décompression impossible : {e}"))?;
    }
    if !dest.join(EXE_NAME).is_file() {
        return Err(format!("zip inattendu : {EXE_NAME} introuvable"));
    }
    Ok(dest.to_path_buf())
}

fn old_exe(app_dir: &Path) -> PathBuf {
    app_dir.join(format!("{EXE_NAME}.old"))
}

/// Version portable : remplace les fichiers de `app_dir` par ceux de `new_dir`. L'exe en
/// cours est renommé en `.old` d'abord ; en cas d'échec, il est remis en place.
pub fn replace_portable(new_dir: &Path, app_dir: &Path) -> Result<(), String> {
    let (exe, old) = (app_dir.join(EXE_NAME), old_exe(app_dir));
    let _ = fs::remove_file(&old);
    if exe.exists() {
        fs::rename(&exe, &old).map_err(|e| format!("l'exe ne peut pas être remplacé : {e}"))?;
    }
    if let Err(e) = copy_tree(new_dir, app_dir) {
        if old.exists() {
            let _ = fs::remove_file(&exe);
            let _ = fs::rename(&old, &exe);
        }
        return Err(format!("copie des nouveaux fichiers impossible ({e}) : ancienne version remise en place"));
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Au lancement : supprime l'exe `.old` laissé par une mise à jour portable.
pub fn cleanup_old(app_dir: &Path) {
    let _ = fs::remove_file(old_exe(app_dir));
}

/// Relance l'outil (version portable, après remplacement). L'appelant quitte ensuite.
pub fn relaunch(app_dir: &Path) -> Result<(), String> {
    std::process::Command::new(app_dir.join(EXE_NAME)).spawn().map(|_| ()).map_err(|e| format!("relance impossible : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, assets: Value) -> Value {
        json!({ "tag_name": tag, "html_url": format!("https://github.com/{REPO}/releases/tag/{tag}"), "body": "notes", "assets": assets })
    }

    fn asset_json(name: &str) -> Value {
        json!({ "name": name, "browser_download_url": format!("https://example.invalid/{name}"), "size": 42, "digest": "sha256:ABCDEF" })
    }

    // Réseau réel : `cargo test -p dph-core --lib live_github -- --ignored`.
    #[test]
    #[ignore]
    fn live_github() {
        let latest = fetch_latest().unwrap();
        assert!(latest.get("tag_name").and_then(Value::as_str).is_some(), "{latest}");
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("v2.1.0"), Some((2, 1, 0)));
        assert_eq!(parse_version("2.10.3"), Some((2, 10, 3)));
        assert_eq!(parse_version("v2.1"), None);
        assert_eq!(parse_version("v2.1.0-beta"), None);
        assert_eq!(parse_version("v2.1.0.4"), None);
    }

    #[test]
    fn newer_release_picks_rust_assets() {
        let r = newer_release(
            "2.0.0",
            &release(
                "v2.1.0",
                json!([
                    asset_json("DofusPriceHelper-Setup-v2.1.0.exe"),
                    asset_json("Portable-DofusPriceHelper-v2.1.0.zip"),
                    asset_json("autre.zip")
                ]),
            ),
        )
        .unwrap();
        assert_eq!(r.tag, "v2.1.0");
        let inst = r.asset(InstallKind::Installer).unwrap();
        assert_eq!((inst.size, inst.sha256.as_str()), (42, "abcdef"));
        assert_eq!(r.asset(InstallKind::Portable).unwrap().name, "Portable-DofusPriceHelper-v2.1.0.zip");
    }

    #[test]
    fn python_same_older_and_prereleases_are_ignored() {
        // Releases de la version Python (v1.x), même avec une version Rust « 0.1.0 ».
        assert_eq!(newer_release("0.1.0", &release("v1.13.0", json!([asset_json("DofusPriceHelper-v1.13.0.zip")]))), None);
        assert_eq!(newer_release("2.1.0", &release("v2.1.0", json!([]))), None);
        assert_eq!(newer_release("2.2.0", &release("v2.1.0", json!([]))), None);
        let mut pre = release("v2.3.0", json!([]));
        pre["prerelease"] = json!(true);
        assert_eq!(newer_release("2.0.0", &pre), None);
        assert_eq!(newer_release("2.0.0", &json!({ "message": "Not Found" })), None);
    }

    #[test]
    fn release_without_files_is_not_installable() {
        let r = newer_release("2.0.0", &release("v2.0.1", json!([]))).unwrap();
        assert_eq!((r.installer, r.portable), (None, None));
        assert!(r.page_url.ends_with("/v2.0.1"));
    }

    fn asset_for(data: &[u8]) -> Asset {
        Asset { name: "f".into(), url: String::new(), size: data.len() as u64, sha256: hex::encode(Sha256::digest(data)) }
    }

    #[test]
    fn download_is_checked() {
        let data = b"contenu du fichier".to_vec();
        let mut out = Vec::new();
        let mut seen = 0;
        copy_verified(&data[..], &mut out, &asset_for(&data), |d, _| seen = d).unwrap();
        assert_eq!((out, seen), (data.clone(), data.len() as u64));
        let short = &data[..5];
        assert!(copy_verified(short, Vec::new(), &asset_for(&data), |_, _| {}).unwrap_err().contains("incomplet"));
        let mut bad = asset_for(&data);
        bad.sha256 = "00".repeat(32);
        assert!(copy_verified(&data[..], Vec::new(), &bad, |_, _| {}).unwrap_err().contains("corrompu"));
    }

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, data) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn portable_update_replaces_files_and_keeps_old_exe() {
        let dir = tempfile::tempdir().unwrap();
        let (app, zip_path, new) = (dir.path().join("app"), dir.path().join("p.zip"), dir.path().join("new"));
        fs::create_dir_all(app.join("tesseract")).unwrap();
        fs::write(app.join(EXE_NAME), b"ancien").unwrap();
        fs::write(app.join("tesseract/t.exe"), b"ancien").unwrap();
        make_zip(&zip_path, &[(EXE_NAME, b"nouveau"), ("tesseract/t.exe", b"nouveau"), ("modele_hdv/m.png", b"m")]);
        let unpacked = unpack_portable(&zip_path, &new).unwrap();
        replace_portable(&unpacked, &app).unwrap();
        assert_eq!(fs::read(app.join(EXE_NAME)).unwrap(), b"nouveau");
        assert_eq!(fs::read(app.join("tesseract/t.exe")).unwrap(), b"nouveau");
        assert_eq!(fs::read(app.join("modele_hdv/m.png")).unwrap(), b"m");
        assert_eq!(fs::read(old_exe(&app)).unwrap(), b"ancien", "ancien exe gardé jusqu'au prochain lancement");
        cleanup_old(&app);
        assert!(!old_exe(&app).exists());
        assert_eq!(install_kind(&app), InstallKind::Portable);
        fs::write(app.join("uninstall.exe"), b"").unwrap();
        assert_eq!(install_kind(&app), InstallKind::Installer);
    }

    #[test]
    fn unexpected_or_malicious_zip_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("p.zip");
        make_zip(&zip_path, &[("autre.exe", b"x")]);
        assert!(unpack_portable(&zip_path, &dir.path().join("a")).unwrap_err().contains("introuvable"));
        make_zip(&zip_path, &[("../evil.txt", b"x"), (EXE_NAME, b"x")]);
        assert!(unpack_portable(&zip_path, &dir.path().join("b")).unwrap_err().contains("suspect"));
        assert!(!dir.path().join("evil.txt").exists());
    }
}
