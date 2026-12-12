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

<p align="center"><b>Français</b> · <a href="README.en.md">English</a></p>

> [!NOTE]
> Cette branche contient uniquement la réécriture en Rust. La version Python reste sur la branche `main`.
> Les réglages sont lus au même format JSON et au même emplacement que la version Python.

> [!WARNING]
> Les conditions d'utilisation d'Ankama interdisent en général les logiciels tiers qui interagissent avec le client de jeu. La mise en vente automatique et la mise à jour de toute la liste sont désactivées par défaut. Leur utilisation se fait à vos risques.

<p align="center"><img src="docs/interface-oled.png" width="860" alt="Accueil de l'outil en mode OLED : dernier prix posé, état du jeu, aperçu du HUD, chiffres du jour, actions rapides et activité récente"></p>
<p align="center"><sub>Accueil en mode OLED (données d'exemple).</sub></p>

## Fonctionnement

1. Ouvrir l'Hôtel de Vente dans le jeu, onglet Vente, et sélectionner un objet.
2. Appuyer sur `F1` : l'outil lit le prix le plus bas, calcule un prix juste en dessous et remplit « Prix du lot ».
3. Valider la vente dans le jeu (ou laisser l'outil le faire si la mise en vente automatique est activée).

La première fois, lancer la calibration automatique (`Ctrl+Alt+F12`, HDV ouvert sur l'onglet Vente) pour que l'outil sache où se trouvent les éléments de l'HDV.

## L'interface

- **Barre latérale en trois sections.**
  - *Général* : Accueil, Ventes en cours, Historique.
  - *Outils* : Calibration, Raccourcis, Diagnostic.
  - *Réglages* : Prix et garde-fous, Saisie et vente, Apparence et HUD, Application.

  En bas de la barre, les interrupteurs **HUD** et **Pause** (la pause fait ignorer `F1` à `F4`), puis le **profil** actif : un clic ouvre le menu pour changer, créer, renommer ou supprimer un profil. Quand la fenêtre est étroite, la barre se replie en icônes.
- **Barre du haut.** La recherche `Ctrl+F` trouve n'importe quel réglage ou page, même sans accents ; `Entrée` ouvre le réglage et le met en surbrillance. Le bouton **Lire l'écran** fait un test de lecture de l'HDV sans rien toucher dans le jeu : prix lus, confiance, prix proposé par lot et meilleur lot.
- **Deux rendus**, à choisir dans la barre de titre ou dans *Apparence et HUD* :
  - **OLED** (par défaut) : noir pur, un seul accent. C'est le rendu le plus lisible et le plus léger.
  - **Translucide** : Windows pose Mica (Windows 11) ou Acrylic (Windows 10) sous la fenêtre. Une lumière d'ambiance reprend la couleur de ce qu'il y a autour de la fenêtre. Avec *Couleurs de la fenêtre : Automatique*, la fenêtre passe en clair quand le fond derrière est clair.
- **HUD** par-dessus le jeu : dernier prix posé, action en cours, pause. Les clics le traversent. Taille, forme, contenu, opacité, masquage automatique et derniers prix se règlent dans *Apparence et HUD*.

<p align="center"><img src="docs/interface-translucide.png" width="860" alt="Accueil de l'outil en mode Translucide, avec une lumière d'ambiance teintée par l'arrière-plan"></p>
<p align="center"><sub>Mode Translucide (données d'exemple ; dans l'application, le fond Mica ou Acrylic de Windows apparaît sous le voile).</sub></p>

## Raccourcis par défaut

| Touche | Action |
|---|---|
| `F1` | Vendre, ou mettre à jour le prix de la vente sélectionnée |
| `F2` | Tout vendre au même prix |
| `F3` | Remettre une vente sous le prix le plus bas |
| `F4` | Choisir le lot au meilleur prix par objet |
| `Ctrl+F3` | Mettre à jour toute la liste (désactivé par défaut) |
| `Ctrl+Alt+F12` | Calibration automatique |
| `Ctrl+Alt+P` | Arrêter le parcours en cours (`F2`, `Ctrl+F3`) |
| `Ctrl+Alt+U` | Afficher ou masquer le HUD |
| `Ctrl+Alt+O` | Afficher ou masquer la fenêtre |

Tous les raccourcis se changent dans *Outils › Raccourcis*. Dans la fenêtre, `Ctrl+F` ouvre la recherche et `Ctrl+1` à `Ctrl+9` changent de page.

## Contenu

| Dossier | Rôle |
|---|---|
| `crates/dph-core` | Moteur : capture d'écran, lecture des prix (modèle des chiffres du jeu, Tesseract en secours), calibration automatique, calcul et saisie du prix, raccourcis globaux, historique. |
| `crates/dph-app` | Application Tauri 2 : fenêtre principale, HUD par-dessus le jeu, icône dans la zone de notification. |
| `crates/dph-app/ui` | Interface en HTML, CSS et JavaScript sans framework : `index.html` + `app.js` + `style.css` (fenêtre), `hud.*` (HUD), `tokens.css` (jetons de design communs), `fonts/` (IBM Plex Sans et JetBrains Mono, licence SIL OFL, embarquées). |
| `modele_hdv/` | Repères de l'Hôtel de Vente pour la calibration automatique (inclus dans l'installeur). |
| `tests/fixtures/` | Captures réelles de l'HDV utilisées par les tests du moteur. |

## Construire

Prérequis : Rust stable, [Tesseract](https://github.com/UB-Mannheim/tesseract/wiki) pour les tests, et `cargo install tauri-cli --version "^2"`.

```powershell
cargo test -p dph-core --release        # tests du moteur, dont OCR sur captures réelles
cargo test -p dph-app --release         # tests des commandes de l'interface
cd crates/dph-app
cargo tauri dev                          # lancer l'application
cargo tauri build                        # installeur NSIS dans target/release/bundle/nsis
```

La CI (`.github/workflows/build-rust.yml`) lance les tests puis construit l'installeur et un zip portable, Tesseract inclus, à chaque push sur cette branche. Ils sont téléchargeables dans l'onglet **Actions** (artefact « DofusPriceHelper-Rust »).

## Licence

Distribué sous licence [MIT](LICENSE). Les polices de `crates/dph-app/ui/fonts/` sont sous licence SIL Open Font License 1.1 (textes joints). Projet indépendant, non affilié à Ankama.
