<p align="center"><img src="docs/logo.png" width="112" alt="Logo : pièce d'or avec une étiquette de prix"></p>

<h1 align="center">Dofus Price Helper</h1>

<p align="center">
  Assistant de vente pour l'Hôtel de Vente de Dofus : il lit les prix à l'écran, calcule le bon prix et le saisit pour vous.
</p>

<p align="center">
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases"><img src="https://img.shields.io/github/downloads/Jul1111/Auto-Dofus-Price-Update/total?label=t%C3%A9l%C3%A9chargements&color=E8A317" alt="Nombre total de téléchargements"></a>
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest"><img src="https://img.shields.io/github/v/release/Jul1111/Auto-Dofus-Price-Update?label=version" alt="Dernière version"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-0078D6" alt="Windows, macOS et Linux">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white" alt="Rust et Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-green" alt="Licence MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest"><b>Télécharger</b></a> ·
  <a href="docs/GUIDE.md"><b>Guide d'utilisation</b></a> ·
  <a href="docs/INTERFACE.md"><b>L'interface en images</b></a> ·
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions"><b>Discussions</b></a> ·
  <a href="README.en.md">English</a>
</p>

> [!NOTE]
> Le projet est encore en développement actif. Les fonctionnalités, l'interface, les raccourcis et le format des réglages peuvent évoluer fréquemment d'une version à l'autre. Consultez les [notes de version](https://github.com/Jul1111/Auto-Dofus-Price-Update/releases) avant chaque mise à jour ; vos réglages et votre calibration sont conservés lors des mises à jour.
>
> **Vos retours sont les bienvenus.** Le projet étant en cours de développement, chaque retour aide à l'améliorer : un bug, une lecture de prix incorrecte, une idée ou une suggestion sur l'interface. Partagez-les dans les [Discussions](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions) ou en ouvrant une [issue](https://github.com/Jul1111/Auto-Dofus-Price-Update/issues).

> [!WARNING]
> Les conditions d'utilisation d'Ankama interdisent en général les logiciels tiers qui interagissent avec le client de jeu. La mise en vente automatique et la mise à jour de toute la liste sont désactivées par défaut. Leur utilisation se fait à vos risques.

## Démonstration

<p align="center">
  <img width="800" alt="Fenêtre principale : dernier prix posé, état du jeu, aperçu du HUD, chiffres du jour, actions rapides et activité récente" src="docs/img/accueil-oled.png" />
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <img alt="HUD par-dessus le jeu : nom de l'objet, dernier prix posé et prix précédents" src="docs/img/hud.png" /><br>
      <sub><b>Par-dessus le jeu.</b> Le HUD affiche le résultat de chaque action et le dernier prix posé. Les clics le traversent.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Lecture de l'écran : prix lus, confiance, prix proposé par lot et meilleur lot" src="docs/img/lecture.png" /><br>
      <sub><b>Lire l'écran.</b> Un test de lecture qui ne touche à rien dans le jeu : prix lus, confiance, prix proposé et meilleur lot.</sub>
    </td>
  </tr>
</table>

<p align="center"><a href="docs/INTERFACE.md"><b>Visite de l'interface en images →</b></a></p>

## Points forts

- **Une touche par vente** : `F1` vend ou met à jour le prix, `F2` revend tout le stock, `Ctrl+F3` met à jour toute votre liste.
- **Prix sûrs** : le champ « Prix du lot » est relu avant chaque validation, un prix plancher protège des vendeurs qui bradent, et les lectures douteuses sont bloquées.
- **Vos ventes reconnues** : l'outil ne passe jamais sous votre propre prix, même d'une session à l'autre.
- **Calibration en un clic** : l'HDV est détecté à n'importe quelle résolution et échelle d'interface.
- **Rapide et léger** : lecture des chiffres en quelques millisecondes grâce à un modèle appris sur votre écran, dans un exécutable natif.
- **Discret** : un HUD par-dessus le jeu montre le résultat de chaque action (les clics le traversent), et les profils suivent le personnage en multi-compte.
- **À vos couleurs** : rendu OLED (noir pur) ou Translucide (Mica / Acrylic de Windows, Vibrancy de macOS), et cinq couleurs d'accent.

## Installation

Téléchargez la dernière version dans les [Releases](https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest) :

- **`DofusPriceHelper-Setup-vX.Y.Z.exe`** (recommandé) : installeur, sans droits administrateur, désinstallable depuis **Paramètres › Applications**.
- **`Portable-DofusPriceHelper-vX.Y.Z.zip`** : version sans installation. Décompressez le zip et lancez `dofus-price-helper.exe`, en gardant les dossiers `tesseract` et `modele_hdv` à côté.

Rien d'autre à installer : Tesseract est inclus. L'outil se met ensuite à jour en un clic, sans perdre vos réglages.

> [!NOTE]
> L'exécutable n'est pas signé et lit le clavier. Windows SmartScreen peut afficher « Windows a protégé votre PC » : cliquez sur « Informations complémentaires », puis « Exécuter quand même ». Certains antivirus peuvent aussi le signaler.

### macOS

1. Installez Tesseract : `brew install tesseract` (avec [Homebrew](https://brew.sh)).
2. Téléchargez **`DofusPriceHelper-macOS-vX.Y.Z.dmg`** (Intel et Apple Silicon, macOS 10.15 ou plus) et glissez l'application dans **Applications**.
3. L'application n'est pas signée : au premier lancement, faites un clic droit sur l'application › **Ouvrir**, puis **Ouvrir** (ou lancez `xattr -cr "/Applications/Dofus Price Helper.app"` dans le Terminal).
4. Autorisez-la dans **Réglages Système › Confidentialité et sécurité** : **Enregistrement de l'écran** (pour voir le jeu) et **Accessibilité** (clics, saisie du prix, raccourcis), puis relancez-la. L'outil affiche un bandeau tant qu'une autorisation manque. Si les raccourcis ne réagissent toujours pas, autorisez-la aussi dans **Surveillance de l'entrée**.

Les raccourcis d'édition envoyés au jeu sont ceux de macOS (Cmd+A, Cmd+V) ; dans les réglages, « Windows » désigne la touche Cmd.

### Linux

1. Installez Tesseract : `sudo apt install tesseract-ocr` (ou le paquet `tesseract` de votre distribution).
2. Téléchargez **`DofusPriceHelper-Linux-vX.Y.Z.deb`** (Debian, Ubuntu et dérivées : `sudo apt install ./DofusPriceHelper-Linux-vX.Y.Z.deb`, Tesseract est alors installé avec) ou **`DofusPriceHelper-Linux-vX.Y.Z.AppImage`** (toute distribution récente : `chmod +x`, puis lancez-le).
3. Ouvrez une session **X11 (Xorg)** : sous Wayland, la capture d'écran, les clics et les raccourcis globaux ne sont pas fiables (l'outil le signale par un bandeau).

Sous macOS et Linux, la mise à jour se télécharge depuis la page de la release (pas d'installation en un clic).

## Démarrage rapide

1. Dans Dofus (fenêtré ou plein écran fenêtré), ouvrez l'HDV sur l'onglet **Vente** et sélectionnez un objet.
2. Lancez l'outil, puis la **calibration automatique** (`Ctrl+Alt+F12`, ou page **Calibration** › **Calibrer automatiquement**).
3. Appuyez sur `F1` sur un objet de l'inventaire pour le vendre, ou sur une de vos ventes pour ajuster son prix.

| Touche | Action |
|---|---|
| `F1` | Vendre ou mettre à jour le prix de l'objet sélectionné |
| `F2` | Tout vendre au même prix |
| `Ctrl+F3` | Mettre à jour toute la liste (à activer dans **Saisie et vente**) |
| `Ctrl+Alt+P` | Arrêter le parcours en cours |

La calibration automatique fonctionne avec Dofus 3 en français. Pour les autres cas, la calibration manuelle, les autres raccourcis et tous les réglages sont décrits dans le [guide d'utilisation](docs/GUIDE.md).

## Aide et contribution

- **Un problème ?** Page **Diagnostic** › **Copier le journal**, puis ouvrez une discussion dans [Bugs](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions/categories/bugs) en collant le journal.
- **Une question ou une idée ?** Rendez-vous dans les [Discussions](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions).
- **Envie de contribuer ?** Construction depuis le code source, tests et règles du projet : voir [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

Distribué sous licence [MIT](LICENSE). Les polices de l'interface sont sous licence SIL Open Font License 1.1 (textes joints dans `crates/dph-app/ui/fonts/`). Projet indépendant, non affilié à Ankama.
