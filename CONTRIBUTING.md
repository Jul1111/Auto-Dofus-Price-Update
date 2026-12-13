# Participer à Dofus Price Helper

Merci de votre intérêt pour le projet ! Il y a plusieurs façons d'aider, et toutes ne demandent pas de savoir coder.

## Où poster quoi

| Vous voulez… | Rendez-vous dans |
|---|---|
| Signaler un problème | [Discussions › Bugs](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions/categories/bugs) |
| Poser une question (installation, calibration, réglages) | [Discussions › Q&A](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions/categories/q-a) |
| Proposer une idée | [Discussions › Ideas](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions/categories/ideas) |
| Partager votre retour d'utilisation | [Discussions › Show and tell](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions/categories/show-and-tell) |
| Proposer du code | Une [pull request](#proposer-du-code) |

Chaque catégorie a un petit formulaire : remplissez-le, il contient tout ce qu'il faut pour comprendre le problème du premier coup.

## Signaler un problème

1. Dans l'outil : page **Diagnostic**. Vérifiez la version et l'état de Tesseract, puis **Copier le journal**.
2. Ouvrez une discussion dans **Bugs**, décrivez ce qui s'est passé et collez le journal. Si un prix saisi a été refusé, l'image du champ se trouve dans le dossier `captures` des données (**Ouvrir le dossier des données**).

Les discussions sont publiques : relisez ce que vous publiez.

## Aider sans coder

- **Tester** les versions de test : chaque pull request construit un installeur et un zip portable, téléchargeables dans l'onglet **Actions** (artefact « DofusPriceHelper-Rust »). Un retour « ça marche chez moi » est déjà utile.
- **Dire sur quelle configuration la calibration automatique fonctionne** (résolution, échelle de l'interface), dans **Show and tell**.
- **Envoyer des captures de l'HDV** quand la lecture d'un prix échoue : elles servent à enrichir les tests OCR (`crates/dph-core/tests/fixtures`).
- **Voter** 👍 pour les idées qui vous intéressent, pour aider à choisir quoi faire en premier.

## Proposer du code

### Mise en place

Windows 10 ou 11, macOS ou Linux, [Rust](https://rustup.rs) stable, [Tesseract OCR](https://github.com/UB-Mannheim/tesseract/wiki) 5+ (pour les tests) et l'outil de construction de Tauri. Sous Linux, les bibliothèques de développement listées dans le job `linux` de [build-rust.yml](.github/workflows/build-rust.yml) (WebKitGTK, PipeWire, xkbcommon…).

```bash
git clone https://github.com/Jul1111/Auto-Dofus-Price-Update
cd Auto-Dofus-Price-Update
git checkout version-rust
cargo install tauri-cli --version "^2" --locked
cargo test --workspace
```

Lancement :

```bash
cd crates/dph-app
cargo tauri dev        # l'outil, avec rechargement de l'interface
```

Si Tesseract n'est pas dans `C:\Program Files\Tesseract-OCR\`, indiquez son chemin dans `TESSERACT_CMD` (fichier de configuration). Le dossier des données peut être changé avec la variable d'environnement `DPH_DATA_DIR` (tests, version portable).

### Où se trouve quoi

| Fichier | Rôle |
|---|---|
| `crates/dph-core/` | Moteur, sans interface ; utilisé par l'application |
| `crates/dph-core/src/engine.rs` | Moteur : F1, F2, F3, F4, Toute la liste ; résultat typé (`Outcome`) |
| `crates/dph-core/src/config.rs` | Réglages, profils, enregistrement sûr |
| `crates/dph-core/src/anchor.rs` | Repère HDV : les zones suivent la fenêtre de l'Hôtel de vente |
| `crates/dph-core/src/autocal.rs` | Calibration automatique |
| `crates/dph-core/src/ocr.rs`, `digits.rs`, `tesseract.rs` | Lecture de l'écran : chiffres rapides, Tesseract en secours (avec délai maximal) |
| `crates/dph-core/src/img.rs`, `screen.rs` | Traitement d'image, capture d'écran |
| `crates/dph-core/src/pricing.rs` | Calcul du prix |
| `crates/dph-core/src/game.rs` | Fenêtre du jeu, saisie, presse-papier, défilement de « Mes ventes » |
| `crates/dph-core/src/platform.rs` | Accès au système (souris, clavier, fenêtres, écrans) derrière les traits `Input` et `KeyState` : API Windows, et `xcap` / `enigo` / `device_query` sous macOS et Linux (X11) |
| `crates/dph-core/src/hotkeys.rs` | Raccourcis globaux (lecture de l'état du clavier) |
| `crates/dph-core/src/history.rs`, `my_prices.rs` | Historique des prix, mémoire de vos ventes |
| `crates/dph-core/src/update.rs` | Mise à jour en un clic (releases GitHub, vérification, installation) |
| `crates/dph-core/src/sync.rs`, `paths.rs`, `error.rs` | Verrous qui survivent à une panique, dossiers, erreurs |
| `crates/dph-core/tests/` | Tests sur captures réelles de l'HDV (`fixtures/`), dont captures dégradées |
| `crates/dph-app/src/` | Application Tauri 2 : état, file des actions, commandes de la page, HUD, icône, mise à jour |
| `crates/dph-app/ui/` | Interface en HTML, CSS et JavaScript sans framework : `index.html` + `app.js` + `style.css` (fenêtre), `hud.*` (HUD), `tokens.css` (jetons de design), `fonts/` |
| `modele_hdv/` | Modèle de l'HDV pour la calibration automatique (inclus dans l'installeur) |
| `.github/workflows/build-rust.yml` | Formatage, clippy, tests, construction et publication automatiques |
| `docs/` | Guide d'utilisation, visite de l'interface (`INTERFACE.md`) et captures d'écran (`img/`) |
| `tools/readme_shots/` | Génère les captures de `docs/img` (`shots.sh` : interface réelle, données d'exemple, sans toucher au jeu) |

Fichiers créés à l'utilisation (dans `%APPDATA%\Dofus Price Helper`, jamais dans le dépôt) : `dofus_price_helper_config.json`, `dofus_price_history.csv`, `digit_templates.npz`, `hdv_anchor*.png`, `dofus_my_prices.json`.

### Étapes

1. Pour un changement important, ouvrez d'abord une discussion dans **Ideas**, pour valider l'approche avant d'y consacrer du temps.
2. Créez une branche à partir de `version-rust`.
3. Gardez chaque pull request centrée sur un seul sujet.
4. Ajoutez ou adaptez les tests, puis vérifiez :
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
5. Ouvrez la pull request vers `version-rust` en expliquant le problème réglé et la façon dont vous avez testé. Les mêmes vérifications, puis la construction de l'installeur et du zip, se lancent automatiquement.

### Règles du projet

- **Sécurité des prix d'abord** : tout changement doit garder les protections existantes (relecture du champ « Prix du lot », prix plancher, blocage des lectures douteuses). En cas de doute, l'outil doit s'abstenir plutôt que valider un mauvais prix.
- **Fonctions automatiques désactivées par défaut** : la mise en vente automatique et `Ctrl+F3` restent des options à activer soi-même.
- **Les tests ne touchent jamais la vraie souris ni le vrai clavier** : ils passent par une fausse implémentation de `Input` (voir `crates/dph-core/tests/engine_real.rs`).
- **Aucun avertissement** : `cargo fmt` et `cargo clippy -D warnings` doivent passer.
- **Interface et messages en français**, en phrases courtes et claires.
- Pas de nouvelle dépendance sans en avoir parlé avant.

## Construire et publier une version

Chaque pull request vers `version-rust` vérifie le formatage et clippy, lance les tests et construit l'installeur et le zip portable, téléchargeables dans l'onglet **Actions** de l'exécution.

Publication dans les Releases (mainteneur) : passer `version` à `X.Y.Z` dans `Cargo.toml` (seule source de la version), fusionner dans `version-rust`, puis :

```bash
git tag vX.Y.Z
git push origin vX.Y.Z
```

La CI vérifie que le tag correspond à la version, puis publie la release avec `DofusPriceHelper-Setup-vX.Y.Z.exe` et `Portable-DofusPriceHelper-vX.Y.Z.zip` (Windows), `DofusPriceHelper-macOS-vX.Y.Z.dmg` et `DofusPriceHelper-Linux-vX.Y.Z.deb` / `.AppImage`. Les outils Windows déjà installés la proposent alors en un clic.

Construction locale :

```bash
cd crates/dph-app
cargo tauri build                                              # Windows : installeur NSIS (target/release/bundle/nsis)
cargo tauri build --target universal-apple-darwin --bundles app,dmg   # macOS
cargo tauri build --bundles deb,appimage                       # Linux
```

## Comportement

Ce projet suit un [code de conduite](CODE_OF_CONDUCT.md). Merci de rester respectueux et bienveillant, en particulier avec les débutants.

Projet indépendant, non affilié à Ankama.
