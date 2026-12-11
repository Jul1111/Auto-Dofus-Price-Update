<p align="center"><img src="docs/logo.png" width="112" alt="Logo : pièce d'or avec une étiquette de prix"></p>

<h1 align="center">Dofus Price Helper (version Rust)</h1>

<p align="center">
  Assistant de vente pour l'Hôtel de Vente de Dofus : il lit les prix à l'écran, calcule le bon prix et le saisit.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6" alt="Windows 10 et 11">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white" alt="Rust et Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-green" alt="Licence MIT"></a>
</p>

> [!NOTE]
> Cette branche contient uniquement la réécriture en Rust. La version Python reste sur la branche `main`.
> Les réglages sont lus au même format JSON et au même emplacement que la version Python.

> [!WARNING]
> Les conditions d'utilisation d'Ankama interdisent en général les logiciels tiers qui interagissent avec le client de jeu. La mise en vente automatique et la mise à jour de toute la liste sont désactivées par défaut. Leur utilisation se fait à vos risques.

## Contenu

| Dossier | Rôle |
|---|---|
| `crates/dph-core` | Moteur : capture d'écran, lecture des prix (modèle des chiffres du jeu, Tesseract en secours), calibration automatique, calcul et saisie du prix, raccourcis globaux, historique. |
| `crates/dph-app` | Application Tauri 2 : fenêtre translucide (Mica ou Acrylic), HUD par-dessus le jeu, icône dans la zone de notification. Interface en HTML/CSS/JS dans `crates/dph-app/ui/`, tokens de design dans `ui/tokens.css`. |
| `modele_hdv/` | Repères de l'Hôtel de Vente pour la calibration automatique (inclus dans l'installeur). |
| `tests/fixtures/` | Captures réelles de l'HDV utilisées par les tests du moteur. |

## Raccourcis par défaut

| Touche | Action |
|---|---|
| `F1` | Vendre, ou mettre à jour le prix de la vente sélectionnée |
| `F2` | Tout vendre au même prix |
| `F3` | Remettre une vente sous le prix le plus bas |
| `F4` | Choisir le lot au meilleur prix par objet |
| `Ctrl+F3` | Mettre à jour toute la liste (désactivé par défaut) |
| `Ctrl+Alt+F12` | Calibration automatique |
| `Ctrl+Alt+P` | Pause |

## Construire

Prérequis : Rust stable, [Tesseract](https://github.com/UB-Mannheim/tesseract/wiki) pour les tests, et `cargo install tauri-cli --version "^2"`.

```powershell
cargo test -p dph-core --release        # tests du moteur, dont OCR sur captures réelles
cd crates/dph-app
cargo tauri dev                          # lancer l'application
cargo tauri build                        # installeur NSIS dans target/release/bundle/nsis
```

La CI (`.github/workflows/build-rust.yml`) lance les tests puis construit l'installeur et un zip portable, Tesseract inclus, à chaque push sur cette branche. Ils sont téléchargeables dans l'onglet **Actions** (artefact « DofusPriceHelper-Rust »).

## Licence

Distribué sous licence [MIT](LICENSE). Projet indépendant, non affilié à Ankama.
