<p align="center"><img src="docs/logo.png" width="112" alt="Logo: gold coin with a price tag"></p>

<h1 align="center">Dofus Price Helper</h1>

<p align="center">
  A selling assistant for the Dofus Auction House: it reads prices on screen, works out the right price and types it in for you.
</p>

<p align="center">
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases"><img src="https://img.shields.io/github/downloads/Jul1111/Auto-Dofus-Price-Update/total?label=downloads&color=E8A317" alt="Total downloads"></a>
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest"><img src="https://img.shields.io/github/v/release/Jul1111/Auto-Dofus-Price-Update?label=version" alt="Latest version"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-0078D6" alt="Windows, macOS and Linux">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white" alt="Rust and Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest"><b>Download</b></a> ·
  <a href="docs/GUIDE.md"><b>User guide</b></a> (fr) ·
  <a href="docs/INTERFACE.md"><b>The interface in pictures</b></a> (fr) ·
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions"><b>Discussions</b></a> ·
  <a href="README.md">Français</a>
</p>

> [!NOTE]
> The project is still under active development. Features, interface, shortcuts and the settings format may change often from one version to the next. Check the [release notes](https://github.com/Jul1111/Auto-Dofus-Price-Update/releases) before each update; your settings and calibration are kept across updates. The interface itself is in French.
>
> **Feedback is welcome.** As the project is still being developed, every piece of feedback helps: a bug, a wrong price reading, an idea or a suggestion about the interface. Share it in the [Discussions](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions) or open an [issue](https://github.com/Jul1111/Auto-Dofus-Price-Update/issues).

> [!WARNING]
> Ankama's terms of use generally forbid third-party software that interacts with the game client. Automatic listing and updating the whole list are off by default. Use them at your own risk.

## Demo

<p align="center">
  <img width="800" alt="Main window: last price set, status, HUD preview, today's figures, quick actions and recent activity" src="docs/img/accueil-oled.png" />
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <img alt="HUD over the game: item name, last price set and previous prices" src="docs/img/hud.png" /><br>
      <sub><b>Over the game.</b> The HUD shows the result of each action and the last price set. Clicks pass through it.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Screen reading: prices read, confidence, proposed price per lot and best lot" src="docs/img/lecture.png" /><br>
      <sub><b>Read the screen.</b> A read test that touches nothing in game: prices read, confidence, proposed price and best lot.</sub>
    </td>
  </tr>
</table>

<p align="center"><a href="docs/INTERFACE.md"><b>Tour of the interface in pictures (fr) →</b></a></p>

## Highlights

- **One key per sale**: `F1` sells or updates the price, `F2` sells the whole stock, `Ctrl+F3` updates your whole list.
- **Safe prices**: the lot price field is read back before every confirmation, a floor price protects you from sellers who undercut heavily, and doubtful readings are blocked.
- **Your own sales recognised**: the tool never goes below your own price, even from one session to the next.
- **One-click calibration**: the Auction House is found at any resolution and interface scale.
- **Fast and light**: digits are read in a few milliseconds thanks to a model learned on your screen, in a native executable.
- **Unobtrusive**: a HUD over the game shows the result of each action (clicks pass through it), and profiles follow the character when playing several accounts.
- **Your colours**: OLED (pure black) or Translucent (Windows Mica / Acrylic, macOS Vibrancy) look, and five accent colours.

## Installation

Download the latest version from the [Releases](https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest):

- **`DofusPriceHelper-Setup-vX.Y.Z.exe`** (recommended): installer, no administrator rights needed, can be uninstalled from **Settings › Apps**.
- **`Portable-DofusPriceHelper-vX.Y.Z.zip`**: no installation. Unzip it and run `dofus-price-helper.exe`, keeping the `tesseract` and `modele_hdv` folders next to it.

Nothing else to install: Tesseract is included. The tool then updates itself in one click, without losing your settings.

> [!NOTE]
> The executable is not signed and reads the keyboard. Windows SmartScreen may show "Windows protected your PC": click "More info", then "Run anyway". Some antivirus software may also flag it.

### macOS

1. Install Tesseract: `brew install tesseract` (with [Homebrew](https://brew.sh)).
2. Download **`DofusPriceHelper-macOS-vX.Y.Z.dmg`** (Intel and Apple Silicon, macOS 10.15 or later) and drag the app into **Applications**.
3. The app is not signed: on first launch, right-click the app › **Open**, then **Open** (or run `xattr -cr "/Applications/Dofus Price Helper.app"` in Terminal).
4. Allow it in **System Settings › Privacy & Security**: **Screen Recording** (to see the game) and **Accessibility** (clicks, price entry, hotkeys), then restart it. The tool shows a banner while a permission is missing. If hotkeys still don't respond, also allow it under **Input Monitoring**.

The editing shortcuts sent to the game are the macOS ones (Cmd+A, Cmd+V); in the settings, "Windows" means the Cmd key.

### Linux

1. Install Tesseract: `sudo apt install tesseract-ocr` (or your distribution's `tesseract` package).
2. Download **`DofusPriceHelper-Linux-vX.Y.Z.deb`** (Debian, Ubuntu and derivatives: `sudo apt install ./DofusPriceHelper-Linux-vX.Y.Z.deb`, which also installs Tesseract) or **`DofusPriceHelper-Linux-vX.Y.Z.AppImage`** (any recent distribution: `chmod +x`, then run it).
3. Log into an **X11 (Xorg)** session: under Wayland, screen capture, clicks and global hotkeys are not reliable (the tool shows a banner).

On macOS and Linux, updates are downloaded from the release page (no one-click install).

## Quick start

1. In Dofus (windowed or borderless), open the Auction House on the **Sell** tab and select an item.
2. Start the tool, then run the **automatic calibration** (`Ctrl+Alt+F12`, or **Calibration** page › **Calibrer automatiquement**).
3. Press `F1` on an item from your inventory to sell it, or on one of your sales to adjust its price.

| Key | Action |
|---|---|
| `F1` | Sell, or update the price of the selected item |
| `F2` | Sell everything at the same price |
| `Ctrl+F3` | Update the whole list (to turn on in **Saisie et vente**) |
| `Ctrl+Alt+P` | Stop the current run |

Automatic calibration works with Dofus 3 in French. For other cases, manual calibration, the other shortcuts and every setting are described in the [user guide](docs/GUIDE.md) (in French).

## Help and contributing

- **A problem?** **Diagnostic** page › **Copier le journal** (copy the log), then open a discussion in [Bugs](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions/categories/bugs) and paste the log.
- **A question or an idea?** Head to the [Discussions](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions).
- **Want to contribute?** Building from source, tests and project rules: see [CONTRIBUTING.md](CONTRIBUTING.md) (in French).

## License

Released under the [MIT](LICENSE) license. The interface fonts are under the SIL Open Font License 1.1 (license texts in `crates/dph-app/ui/fonts/`). Independent project, not affiliated with Ankama.
