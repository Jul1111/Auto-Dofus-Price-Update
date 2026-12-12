<p align="center"><img src="docs/logo.png" width="112" alt="Logo : pièce d'or avec une étiquette de prix"></p>

<h1 align="center">Dofus Price Helper</h1>

<p align="center">
  Assistant de vente pour l'Hôtel de Vente de Dofus : il lit les prix à l'écran, calcule le bon prix et le saisit pour vous.<br>
  <sub>Version Rust (Tauri 2)</sub>
</p>

<p align="center">
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases"><img src="https://img.shields.io/github/downloads/Jul1111/Auto-Dofus-Price-Update/total?label=t%C3%A9l%C3%A9chargements&color=E8A317" alt="Nombre total de téléchargements"></a>
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest"><img src="https://img.shields.io/github/v/release/Jul1111/Auto-Dofus-Price-Update?label=version" alt="Dernière version"></a>
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/actions/workflows/build-rust.yml"><img src="https://img.shields.io/github/actions/workflow/status/Jul1111/Auto-Dofus-Price-Update/build-rust.yml?branch=version-rust&label=build" alt="État de la construction"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6" alt="Windows 10 et 11">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white" alt="Rust et Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-green" alt="Licence MIT"></a>
</p>

<p align="center">
  <a href="#installation"><b>Télécharger</b></a> ·
  <a href="#linterface-en-images"><b>L'interface en images</b></a> ·
  <a href="#raccourcis-par-défaut"><b>Raccourcis</b></a> ·
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions"><b>Discussions</b></a>
</p>

<p align="center"><b>Français</b> · <a href="README.en.md">English</a></p>

> [!NOTE]
> Cette branche contient uniquement la réécriture en Rust ; la version Python reste sur la branche `main`. Les réglages, la calibration et l'historique sont repris tels quels : même format, même dossier.
>
> **Vos retours sont les bienvenus** : un bug, une lecture de prix incorrecte, une idée sur l'interface. Partagez-les dans les [Discussions](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions) ou en ouvrant une [issue](https://github.com/Jul1111/Auto-Dofus-Price-Update/issues).

> [!WARNING]
> Les conditions d'utilisation d'Ankama interdisent en général les logiciels tiers qui interagissent avec le client de jeu. La mise en vente automatique et la mise à jour de toute la liste sont désactivées par défaut. Leur utilisation se fait à vos risques.

<p align="center">
  <img width="860" alt="Accueil en mode OLED : dernier prix posé, état du jeu, aperçu du HUD, chiffres du jour, actions rapides et activité récente" src="docs/img/accueil-oled.png" />
</p>

## Points forts

- **Une touche par vente** : `F1` vend ou met à jour le prix, `F2` revend tout le stock, `Ctrl+F3` met à jour toute votre liste.
- **Prix sûrs** : le champ « Prix du lot » est relu avant chaque validation, un prix plancher protège des vendeurs qui bradent, et les lectures douteuses sont bloquées (copiées seulement, à confirmer d'un second appui).
- **Vos ventes reconnues** : l'outil ne passe jamais sous votre propre prix, même d'une session à l'autre.
- **Calibration en un clic** : l'HDV est détecté à n'importe quelle résolution et échelle d'interface.
- **Rapide et léger** : lecture des chiffres en quelques millisecondes grâce à un modèle appris sur votre écran (Tesseract en secours), dans un exécutable natif.
- **Discret** : un HUD par-dessus le jeu affiche le résultat de chaque action (les clics le traversent), et les profils suivent le personnage en multi-compte.
- **Toujours à jour** : une nouvelle version est annoncée au démarrage et s'installe en un clic, fichier vérifié, sans perdre vos réglages.

## L'interface en images

<sub>Captures de l'interface réelle, avec des données d'exemple.</sub>

<table>
  <tr>
    <td width="50%" valign="top">
      <img alt="Ventes en cours : remettre une vente sous le moins cher, mise à jour de toute la liste, dernières remises" src="docs/img/ventes.png" /><br>
      <sub><b>Ventes en cours.</b> <code>F3</code> remet la vente sélectionnée sous le moins cher ; <code>Ctrl+F3</code> parcourt toute la liste (désactivé par défaut).</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Historique filtrable : ventes posées, remises, prix copiés, refus et ventes non validées" src="docs/img/historique.png" /><br>
      <sub><b>Historique.</b> Tout ce que l'outil a posé, remis ou refusé, avec la raison de chaque refus.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img alt="Lecture de l'écran : quantité sélectionnée, confiance, prix moyen, prix proposé par lot et meilleur lot" src="docs/img/lecture.png" /><br>
      <sub><b>Lire l'écran.</b> Un test de lecture qui ne touche à rien dans le jeu : prix lus, confiance, prix proposé et meilleur lot.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Calibration : calibration automatique et liste des 11 zones de l'HDV avec leurs raccourcis" src="docs/img/calibration.png" /><br>
      <sub><b>Calibration.</b> Automatique en un clic, ou zone par zone avec un schéma de l'HDV.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img alt="Prix et garde-fous : écart, arrondi, prix minimum, plancher, avec un aperçu du calcul en direct" src="docs/img/prix.png" /><br>
      <sub><b>Prix et garde-fous.</b> Chaque réglage est visible dans l'aperçu du calcul, en direct.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Apparence et HUD : rendu OLED ou Translucide, couleur d'accent, taille, et aperçu du HUD" src="docs/img/apparence.png" /><br>
      <sub><b>Apparence et HUD.</b> Rendu OLED ou Translucide, couleur d'accent, taille et forme du HUD.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img alt="Raccourcis : chaque touche globale se change en un clic" src="docs/img/raccourcis.png" /><br>
      <sub><b>Raccourcis.</b> Chaque touche se change en un clic ; les combinaisons déjà prises sont refusées.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Recherche Ctrl+F : les réglages correspondant à « plancher », avec leur valeur actuelle" src="docs/img/search.png" /><br>
      <sub><b>Recherche.</b> <code>Ctrl+F</code> trouve n'importe quel réglage ou page, même sans accents.</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img width="860" alt="Accueil en mode Translucide, avec une lumière d'ambiance teintée par l'arrière-plan" src="docs/img/accueil-translucide.png" /><br>
  <sub><b>Mode Translucide.</b> Windows pose Mica (Windows 11) ou Acrylic (Windows 10) sous la fenêtre ; une lumière d'ambiance reprend la couleur de ce qu'il y a derrière.</sub>
</p>

## Installation

Téléchargez la dernière version (v2.0.0 ou plus) dans les [Releases](https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest) :

- **`DofusPriceHelper-Setup-vX.Y.Z.exe`** (recommandé) : installeur, sans droits administrateur, désinstallable depuis **Paramètres › Applications**.
- **`Portable-DofusPriceHelper-vX.Y.Z.zip`** : version sans installation. Décompressez le zip et lancez `dofus-price-helper.exe`, en gardant les dossiers `tesseract` et `modele_hdv` à côté.

Rien d'autre à installer : Tesseract est inclus. **L'outil se met ensuite à jour en un clic** : quand une version sort, elle est annoncée dans la barre de titre, et le bouton « Mettre à jour » de la page *Application* la télécharge, la vérifie, l'installe et relance l'outil. Vos réglages et votre calibration sont conservés.

Avant la première release Rust, l'installeur et le zip de chaque mise à jour de la branche sont dans l'onglet [Actions](https://github.com/Jul1111/Auto-Dofus-Price-Update/actions/workflows/build-rust.yml) (artefact **DofusPriceHelper-Rust**, connexion GitHub nécessaire).

> [!NOTE]
> L'exécutable n'est pas signé et lit le clavier. Windows SmartScreen peut afficher « Windows a protégé votre PC » : cliquez sur « Informations complémentaires », puis « Exécuter quand même ». Si Dofus est lancé en administrateur, lancez l'outil en administrateur aussi : sinon Windows bloque la saisie (l'outil le signale).

## Démarrage rapide

1. Dans Dofus (fenêtré ou plein écran fenêtré), ouvrez l'HDV sur l'onglet **Vente** et sélectionnez un objet.
2. Lancez l'outil, puis la **calibration automatique** (`Ctrl+Alt+F12`, ou *Outils › Calibration*).
3. Appuyez sur `F1` : l'outil lit le prix le plus bas, calcule un prix juste en dessous et remplit « Prix du lot ». Validez la vente dans le jeu, ou laissez l'outil le faire si la mise en vente automatique est activée.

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

## Pour les développeurs

| Dossier | Rôle |
|---|---|
| `crates/dph-core` | Moteur : capture d'écran, lecture des prix (modèle des chiffres du jeu, Tesseract en secours), calibration automatique, calcul et saisie du prix, raccourcis globaux, historique. Tests sur captures réelles dans `tests/fixtures/`. |
| `crates/dph-app` | Application Tauri 2 : fenêtre principale, HUD par-dessus le jeu, icône dans la zone de notification. |
| `crates/dph-app/ui` | Interface en HTML, CSS et JavaScript sans framework : `index.html` + `app.js` + `style.css` (fenêtre), `hud.*` (HUD), `tokens.css` (jetons de design communs), `fonts/` (IBM Plex Sans et JetBrains Mono, embarquées). |
| `modele_hdv/` | Repères de l'Hôtel de Vente pour la calibration automatique (inclus dans l'installeur). |

Prérequis : Rust stable, [Tesseract](https://github.com/UB-Mannheim/tesseract/wiki) pour les tests, et `cargo install tauri-cli --version "^2"`.

```powershell
cargo fmt --all --check                                 # formatage (rustfmt.toml)
cargo clippy --workspace --all-targets -- -D warnings   # lints, aucun avertissement accepté
cargo test -p dph-core --release                        # tests du moteur, dont OCR sur captures réelles
cargo test -p dph-app --release                         # tests des commandes de l'interface
cd crates/dph-app
cargo tauri dev                                         # lancer l'application
cargo tauri build                                       # installeur NSIS dans target/release/bundle/nsis
```

La CI ([`build-rust.yml`](.github/workflows/build-rust.yml)) vérifie le formatage et clippy, lance les tests, puis construit l'installeur et le zip portable, Tesseract inclus, à chaque push sur `version-rust` et sur chaque pull request vers cette branche.

**Publier une version** : passer `version` à `X.Y.Z` dans `Cargo.toml` (seule source de la version), fusionner dans `version-rust`, puis pousser le tag `vX.Y.Z` (`git tag vX.Y.Z && git push origin vX.Y.Z`). La CI vérifie que le tag correspond à la version, puis publie la release (installeur `DofusPriceHelper-Setup-vX.Y.Z.exe` et zip `Portable-DofusPriceHelper-vX.Y.Z.zip`) : les outils déjà installés la proposent alors en un clic.

## Licence

Distribué sous licence [MIT](LICENSE). Les polices de `crates/dph-app/ui/fonts/` sont sous licence SIL Open Font License 1.1 (textes joints). Projet indépendant, non affilié à Ankama.
