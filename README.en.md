<p align="center"><img src="docs/logo.png" width="112" alt="Logo: gold coin with a price tag"></p>

<h1 align="center">Dofus Price Helper (Rust version)</h1>

<p align="center">
  A selling assistant for the Dofus Auction House: it reads prices on screen, works out the right price and types it in.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white" alt="Rust and Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license"></a>
</p>

<p align="center"><a href="README.md">Français</a> · <b>English</b></p>

> [!NOTE]
> This branch only contains the Rust rewrite. The Python version stays on the `main` branch.
> Settings are read in the same JSON format and from the same location as the Python version.
> The interface itself is in French.

> [!WARNING]
> Ankama's terms of use generally forbid third-party software that interacts with the game client. Automatic listing and updating the whole list are off by default. Use them at your own risk.

<p align="center"><img src="docs/interface-oled.png" width="860" alt="Home page in OLED mode: last price set, game status, HUD preview, today's figures, quick actions and recent activity"></p>
<p align="center"><sub>Home page in OLED mode (sample data).</sub></p>

## How it works

1. Open the Auction House in game, on the Sell tab, and select an item.
2. Press `F1`: the tool reads the lowest price, works out a price just below it and fills in the lot price field.
3. Confirm the sale in game (or let the tool do it if automatic listing is on).

The first time, run the automatic calibration (`Ctrl+Alt+F12`, Auction House open on the Sell tab) so the tool knows where the Auction House elements are on screen.

## The interface

- **Sidebar in three sections.**
  - *Général* (General): Home, Current sales, History.
  - *Outils* (Tools): Calibration, Shortcuts, Diagnostics.
  - *Réglages* (Settings): Price and safeguards, Input and selling, Appearance and HUD, Application.

  At the bottom of the sidebar are the **HUD** and **Pause** switches (pause makes the tool ignore `F1` to `F4`), then the active **profile**: click it to switch, create, rename or delete a profile. When the window is narrow, the sidebar folds into icons.
- **Top bar.** `Ctrl+F` search finds any setting or page, accents optional; `Enter` opens the setting and highlights it. The **Lire l'écran** (Read the screen) button runs a read test of the Auction House without touching anything in game: prices read, confidence, proposed price per lot and best lot.
- **Two looks**, chosen in the title bar or in *Appearance and HUD*:
  - **OLED** (default): pure black with a single accent colour. It is the most readable and lightest option.
  - **Translucide** (Translucent): Windows places Mica (Windows 11) or Acrylic (Windows 10) under the window. An ambient light takes the colour of what is around the window. With *Window colours: Automatic*, the window switches to a light tone when the background behind it is light.
- **HUD** over the game: last price set, current action, pause. Clicks pass through it. Size, shape, content, opacity, auto-hide and recent prices are set in *Appearance and HUD*.

<p align="center"><img src="docs/interface-translucide.png" width="860" alt="Home page in Translucent mode, with an ambient light tinted by the background"></p>
<p align="center"><sub>Translucent mode (sample data; in the app, Windows' Mica or Acrylic backdrop shows under the veil).</sub></p>

## Default shortcuts

| Key | Action |
|---|---|
| `F1` | Sell, or update the price of the selected sale |
| `F2` | Sell everything at the same price |
| `F3` | Put a sale back under the lowest price |
| `F4` | Pick the lot with the best price per item |
| `Ctrl+F3` | Update the whole list (off by default) |
| `Ctrl+Alt+F12` | Automatic calibration |
| `Ctrl+Alt+P` | Stop the current run (`F2`, `Ctrl+F3`) |
| `Ctrl+Alt+U` | Show or hide the HUD |
| `Ctrl+Alt+O` | Show or hide the window |

Every shortcut can be changed in *Outils › Raccourcis*. Inside the window, `Ctrl+F` opens the search and `Ctrl+1` to `Ctrl+9` switch pages.

## Contents

| Folder | Role |
|---|---|
| `crates/dph-core` | Engine: screen capture, price reading (game digit model, Tesseract as a fallback), automatic calibration, price calculation and input, global shortcuts, history. |
| `crates/dph-app` | Tauri 2 app: main window, HUD over the game, notification area icon. |
| `crates/dph-app/ui` | Interface in plain HTML, CSS and JavaScript: `index.html` + `app.js` + `style.css` (window), `hud.*` (HUD), `tokens.css` (shared design tokens), `fonts/` (IBM Plex Sans and JetBrains Mono, SIL OFL, bundled). |
| `modele_hdv/` | Auction House landmarks for automatic calibration (shipped with the installer). |
| `tests/fixtures/` | Real Auction House screenshots used by the engine tests. |

## Building

Requirements: stable Rust, [Tesseract](https://github.com/UB-Mannheim/tesseract/wiki) for the tests, and `cargo install tauri-cli --version "^2"`.

```powershell
cargo test -p dph-core --release        # engine tests, including OCR on real screenshots
cargo test -p dph-app --release         # interface command tests
cd crates/dph-app
cargo tauri dev                          # run the app
cargo tauri build                        # NSIS installer in target/release/bundle/nsis
```

CI (`.github/workflows/build-rust.yml`) runs the tests, then builds the installer and a portable zip, Tesseract included, on every push to this branch. Both can be downloaded from the **Actions** tab (artifact "DofusPriceHelper-Rust").

## License

Released under the [MIT](LICENSE) license. The fonts in `crates/dph-app/ui/fonts/` are under the SIL Open Font License 1.1 (license texts included). Independent project, not affiliated with Ankama.
