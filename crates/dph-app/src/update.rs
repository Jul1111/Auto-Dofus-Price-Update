//! Mise à jour de l'outil : vérification au démarrage, puis installation en un clic depuis la
//! page « Application » (voir `dph_core::update` pour le téléchargement et l'installation).
//!
//! Événements envoyés à la page :
//! - `update` : `{ state: "available" | "none" | "error", release, message }` ;
//! - `update_progress` : `{ done, total }` pendant le téléchargement ;
//! - `update_failed` : message, si l'installation échoue (l'outil continue normalement).

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use dph_core::paths;
use dph_core::sync::LockExt;
use dph_core::update::{self, InstallKind, Release};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::app::{emit_log, App, VERSION};

/// Délai avant la vérification au démarrage : l'outil s'affiche d'abord.
const STARTUP_DELAY: Duration = Duration::from_secs(4);

pub fn install_kind() -> InstallKind {
    update::install_kind(&paths::app_dir())
}

/// Fichier installable en un clic. Les fichiers publiés (installeur, zip portable) sont ceux
/// de Windows : sous macOS et Linux, la mise à jour se télécharge depuis la page de la release.
fn one_click_asset(r: &Release, kind: InstallKind) -> Option<&dph_core::update::Asset> {
    if cfg!(windows) {
        r.asset(kind)
    } else {
        None
    }
}

/// Au lancement : ménage d'une mise à jour portable, puis vérification (si activée).
pub fn on_startup(h: &AppHandle, check: bool) {
    update::cleanup_old(&paths::app_dir());
    // Version de développement (cargo tauri dev) : pas de vérification.
    if !check || cfg!(debug_assertions) {
        return;
    }
    let h = h.clone();
    std::thread::spawn(move || {
        std::thread::sleep(STARTUP_DELAY);
        check_now(&h, true);
    });
}

/// Interroge GitHub et prévient la page. `quiet` : hors ligne ou à jour, rien n'est affiché.
pub fn check_now(h: &AppHandle, quiet: bool) {
    let app = h.state::<Arc<App>>();
    let msg = match update::fetch_latest() {
        Ok(latest) => match update::newer_release(VERSION, &latest) {
            Some(r) => {
                emit_log(h, "ok", format!("[Version] {} est disponible (vous avez la v{VERSION}).", r.tag));
                *app.update.lock_safe() = Some(r.clone());
                json!({ "state": "available", "release": view(&r) })
            }
            None => {
                *app.update.lock_safe() = None;
                json!({ "state": "none", "message": format!("Vous avez la dernière version (v{VERSION}).") })
            }
        },
        Err(e) => json!({ "state": "error", "message": e }),
    };
    if quiet && msg["state"] != "available" {
        return;
    }
    let _ = h.emit("update", msg);
}

/// Ce que la page affiche d'une release.
pub fn view(r: &Release) -> Value {
    let kind = install_kind();
    let asset = one_click_asset(r, kind);
    json!({
        "tag": r.tag,
        "page_url": r.page_url,
        "notes": r.notes,
        "kind": kind,
        "installable": asset.is_some(),
        "size": asset.map(|a| a.size),
    })
}

/// Télécharge puis installe la version trouvée. Refusé pendant une action (vente, parcours).
pub fn install(h: &AppHandle) -> Result<(), String> {
    let app = h.state::<Arc<App>>();
    if app.busy.load(Ordering::Relaxed) {
        return Err("Une action est en cours : réessayez quand elle est terminée.".into());
    }
    let Some(release) = app.update.lock_safe().clone() else {
        return Err("Aucune mise à jour trouvée : vérifiez d'abord.".into());
    };
    let kind = install_kind();
    let Some(asset) = one_click_asset(&release, kind).cloned() else {
        return Err(format!("{} ne peut pas s'installer en un clic : téléchargez-la depuis sa page.", release.tag));
    };
    let h = h.clone();
    std::thread::spawn(move || {
        let work = std::env::temp_dir().join(format!("dph-maj-{}", release.tag));
        let _ = std::fs::remove_dir_all(&work);
        let mut last = 0u64;
        let result = update::download(&asset, &work, |done, total| {
            // une mise à jour de la barre tous les ~256 Ko
            if done - last >= 1 << 18 || done == total {
                last = done;
                let _ = h.emit("update_progress", json!({ "done": done, "total": total }));
            }
        })
        .and_then(|file| match kind {
            InstallKind::Installer => update::run_installer(&file),
            InstallKind::Portable => {
                let new_dir = update::unpack_portable(&file, &work.join("nouveau"))?;
                let app_dir = paths::app_dir();
                update::replace_portable(&new_dir, &app_dir)?;
                update::relaunch(&app_dir)
            }
        });
        match result {
            Ok(()) => {
                emit_log(&h, "ok", format!("[Version] Installation de {} : redémarrage de l'outil.", release.tag));
                h.exit(0);
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&work);
                emit_log(&h, "error", format!("[Version] Mise à jour impossible : {e}"));
                let _ = h.emit("update_failed", e);
            }
        }
    });
    Ok(())
}
