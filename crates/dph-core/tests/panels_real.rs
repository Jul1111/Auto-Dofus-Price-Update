//! Détections sans OCR sur des captures réelles : barre de défilement de « mes ventes »,
//! boutons du panneau de gauche, fenêtre « Confirmer », empreinte du nom de l'objet.
//! (Tests de la version Python portés en Rust.)

use std::path::PathBuf;
use std::sync::Arc;

use dph_core::config::Config;
use dph_core::game::{detect_panel_in, find_scrollbar, Game, MODEL_ROW_STEP};
use dph_core::img::{Bgr, Gray};
use dph_core::my_prices::item_key;
use dph_core::ocr::Ocr;
use dph_core::platform::NoInput;
use dph_core::screen::ImageScreen;

fn fx(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn gray(name: &str) -> Gray {
    Bgr::load(&fx(name)).unwrap().to_gray()
}

#[test]
fn scrollbar_on_real_captures() {
    // « mes ventes » : 51 ventes, poignée au milieu de sa piste
    let (t0, t1, a, b) = find_scrollbar(&gray("hdv_mesventes.png").crop(600, 140, 98, 540), 20, None, 0).unwrap();
    assert!(a + 5 < t0 && t1 + 5 < b, "{:?}", (t0, t1, a, b));
    // captures du joueur : liste en haut, puis en bas
    let (t0, t1, a, b) = find_scrollbar(&gray("barre_defilement_haut.png"), 20, None, 0).unwrap();
    assert!(t0 <= a + 3 && t1 + 100 < b, "{:?}", (t0, t1, a, b));
    let (t0, t1, a, b) = find_scrollbar(&gray("barre_defilement_bas.png"), 20, None, 0).unwrap();
    assert!(t1 + 2 >= b && t0 > a + 100, "{:?}", (t0, t1, a, b));
    // zone sans barre
    assert_eq!(find_scrollbar(&gray("hdv_mesventes.png").crop(240, 140, 300, 540), 20, None, 0), None);
}

#[test]
fn scrollbar_ignores_bright_scenery_right_of_the_hdv() {
    // Décor du jeu à droite de l'HDV : une tache claire « en bas », sans piste, n'est pas la barre.
    let g = gray("barre_defilement_haut.png");
    let mut wide = Gray::new(g.w + 80, g.h, 33);
    for y in 0..g.h {
        for x in 0..g.w {
            wide.set(x, y, g.at(x, y));
        }
    }
    for y in g.h - 60..g.h {
        for x in g.w + 40..g.w + 48 {
            wide.set(x, y, 200);
        }
    }
    let (_, t1, _, b) = find_scrollbar(&wide, 16, Some(g.w / 2), 150).unwrap();
    assert!(t1 + 100 < b, "la vraie barre (poignée en haut)");
}

#[test]
fn panel_buttons_tell_sell_from_relist() {
    // Ligne des boutons sous « Modifier » calibré en (165, 20) : même découpe que detect_panel.
    let line = |f: &str| detect_panel_in(&Bgr::load(&fx(f)).unwrap().crop(165 - 130, 20 - 3, 125, 7));
    assert_eq!(line("boutons_mesventes.png"), Some("relist"), "« Retirer | Modifier »");
    assert_eq!(line("boutons_vente.png"), Some("sell"), "« Mettre en vente »");
}

#[test]
fn item_keys_are_distinct_and_stable() {
    let names = [
        "nom_b5958d42.png",
        "nom_fd90eefb.png",
        "nom_660bbef6.png",
        "nom_5bd9b7bc.png",
        "nom_33bea070.png",
        "nom_7d72b9f1.png",
        "nom_b75f7ca5.png",
    ];
    let keys: Vec<String> = names.iter().map(|f| item_key(Some(&Bgr::load(&fx(f)).unwrap())).expect(f)).collect();
    let mut unique = keys.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), keys.len(), "une empreinte par objet : {keys:?}");
    let again: Vec<String> = names.iter().map(|f| item_key(Some(&Bgr::load(&fx(f)).unwrap())).unwrap()).collect();
    assert_eq!(keys, again);
}

#[test]
fn confirm_dialog_is_found_on_screen() {
    let model = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modele_hdv");
    let ocr = Arc::new(Ocr::new(Arc::new(ImageScreen::new(Bgr::new(1, 1))), None, None));
    let game = Game::new(ocr, Arc::new(NoInput), Some(model));
    let cfg = Config { relist_step: MODEL_ROW_STEP.round() as i64, ..Default::default() };
    let hdv = Bgr::load(&fx("hdv_echelles/2560x1440_90.png")).unwrap();
    let mut screen = Bgr::new(2560, 1440);
    screen.data.fill(30);
    paste(&mut screen, &hdv, 0, 0);
    assert_eq!(game.find_confirm_dialog(&cfg, Some((&screen, (0, 0)))), None, "HDV seul : pas de fenêtre");
    paste(&mut screen, &Bgr::load(&fx("confirmation_prix.png")).unwrap(), 900, 500);
    let (x, y) = game.find_confirm_dialog(&cfg, Some((&screen, (0, 0)))).expect("fenêtre trouvée");
    assert!((x - 960).abs() <= 3 && (y - 506).abs() <= 3, "{:?}", (x, y));
}

fn paste(dst: &mut Bgr, src: &Bgr, x0: usize, y0: usize) {
    for y in 0..src.h.min(dst.h - y0) {
        let w = src.w.min(dst.w - x0);
        let (d, s) = (((y0 + y) * dst.w + x0) * 3, y * src.w * 3);
        dst.data[d..d + w * 3].copy_from_slice(&src.data[s..s + w * 3]);
    }
}
