<p align="center"><img src="docs/logo.png" width="112" alt="Logo: gold coin with a price tag"></p>

<h1 align="center">Dofus Price Helper</h1>

<p align="center">
  A selling assistant for the Dofus Auction House: it reads prices on screen, works out the right price and types it in for you.<br>
  <sub>Rust version (Tauri 2)</sub>
</p>

<p align="center">
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases"><img src="https://img.shields.io/github/downloads/Jul1111/Auto-Dofus-Price-Update/total?label=downloads&color=E8A317" alt="Total downloads"></a>
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest"><img src="https://img.shields.io/github/v/release/Jul1111/Auto-Dofus-Price-Update?label=version" alt="Latest version"></a>
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/actions/workflows/build-rust.yml"><img src="https://img.shields.io/github/actions/workflow/status/Jul1111/Auto-Dofus-Price-Update/build-rust.yml?branch=version-rust&label=build" alt="Build status"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white" alt="Rust and Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license"></a>
</p>

<p align="center">
  <a href="#installation"><b>Download</b></a> ·
  <a href="#the-interface-in-pictures"><b>The interface in pictures</b></a> ·
  <a href="#default-shortcuts"><b>Shortcuts</b></a> ·
  <a href="https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions"><b>Discussions</b></a>
</p>

<p align="center"><a href="README.md">Français</a> · <b>English</b></p>

> [!NOTE]
> This branch only contains the Rust rewrite; the Python version stays on the `main` branch. Settings, calibration and history are reused as they are: same format, same folder. The interface itself is in French.
>
> **Feedback is welcome**: a bug, a wrong price reading, an idea about the interface. Share it in the [Discussions](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions) or open an [issue](https://github.com/Jul1111/Auto-Dofus-Price-Update/issues).

> [!WARNING]
> Ankama's terms of use generally forbid third-party software that interacts with the game client. Automatic listing and updating the whole list are off by default. Use them at your own risk.

<p align="center">
  <img width="860" alt="Home page in OLED mode: last price set, game status, HUD preview, today's figures, quick actions and recent activity" src="docs/img/accueil-oled.png" />
</p>

## Highlights

- **One key per sale**: `F1` sells or updates the price, `F2` sells the whole stock, `Ctrl+F3` updates your whole list.
- **Safe prices**: the lot price field is read back before every confirmation, a floor price protects you from sellers who undercut heavily, and doubtful readings are blocked (only copied, confirm with a second press).
- **Your own sales recognised**: the tool never goes below your own price, even from one session to the next.
- **One-click calibration**: the Auction House is found at any resolution and interface scale.
- **Fast and light**: digits are read in a few milliseconds thanks to a model learned on your screen (Tesseract as a fallback), in a native executable.
- **Unobtrusive**: a HUD over the game shows the result of each action (clicks pass through it), and profiles follow the character when playing several accounts.
- **Always up to date**: a new version is announced at startup and installs in one click, file checked, without losing your settings.

## The interface in pictures

<sub>Screenshots of the real interface, with sample data.</sub>

<table>
  <tr>
    <td width="50%" valign="top">
      <img alt="Current sales: put a sale back under the cheapest, update the whole list, latest updates" src="docs/img/ventes.png" /><br>
      <sub><b>Current sales.</b> <code>F3</code> puts the selected sale back under the cheapest; <code>Ctrl+F3</code> goes through the whole list (off by default).</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Filterable history: sales set, updates, copied prices, refusals and unconfirmed sales" src="docs/img/historique.png" /><br>
      <sub><b>History.</b> Everything the tool set, updated or refused, with the reason for each refusal.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img alt="Screen reading: selected quantity, confidence, average price, proposed price per lot and best lot" src="docs/img/lecture.png" /><br>
      <sub><b>Read the screen.</b> A read test that touches nothing in game: prices read, confidence, proposed price and best lot.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Calibration: automatic calibration and the 11 Auction House areas with their shortcuts" src="docs/img/calibration.png" /><br>
      <sub><b>Calibration.</b> Automatic in one click, or area by area with a diagram of the Auction House.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img alt="Price and safeguards: undercut, rounding, minimum price, floor, with a live preview of the calculation" src="docs/img/prix.png" /><br>
      <sub><b>Price and safeguards.</b> Every setting shows up in the live preview of the calculation.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Appearance and HUD: OLED or Translucent look, accent colour, size, and a HUD preview" src="docs/img/apparence.png" /><br>
      <sub><b>Appearance and HUD.</b> OLED or Translucent look, accent colour, HUD size and shape.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img alt="Shortcuts: each global key can be changed in one click" src="docs/img/raccourcis.png" /><br>
      <sub><b>Shortcuts.</b> Each key can be changed in one click; combinations already in use are refused.</sub>
    </td>
    <td width="50%" valign="top">
      <img alt="Ctrl+F search: the settings matching « plancher » (floor), with their current value" src="docs/img/search.png" /><br>
      <sub><b>Search.</b> <code>Ctrl+F</code> finds any setting or page, accents optional.</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img width="860" alt="Home page in Translucent mode, with an ambient light tinted by the background" src="docs/img/accueil-translucide.png" /><br>
  <sub><b>Translucent mode.</b> Windows places Mica (Windows 11) or Acrylic (Windows 10) under the window; an ambient light takes the colour of what is behind it.</sub>
</p>

## Installation

Download the latest version (v2.0.0 or later) from the [Releases](https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/latest):

- **`DofusPriceHelper-Setup-vX.Y.Z.exe`** (recommended): installer, no administrator rights needed, can be uninstalled from **Settings › Apps**.
- **`Portable-DofusPriceHelper-vX.Y.Z.zip`**: no installation. Unzip it and run `dofus-price-helper.exe`, keeping the `tesseract` and `modele_hdv` folders next to it.

Nothing else to install: Tesseract is included. **The tool then updates itself in one click**: when a version comes out, it is announced in the title bar, and the "Mettre à jour" (Update) button on the *Application* page downloads it, checks it, installs it and restarts the tool. Your settings and calibration are kept.

Before the first Rust release, the installer and zip of every update of the branch are in the [Actions](https://github.com/Jul1111/Auto-Dofus-Price-Update/actions/workflows/build-rust.yml) tab (**DofusPriceHelper-Rust** artifact, GitHub sign-in required).

> [!NOTE]
> The executable is not signed and reads the keyboard. Windows SmartScreen may show "Windows protected your PC": click "More info", then "Run anyway". If Dofus runs as administrator, run the tool as administrator too: otherwise Windows blocks the input (the tool tells you).

## Quick start

1. In Dofus (windowed or borderless), open the Auction House on the **Sell** tab and select an item.
2. Start the tool, then run the **automatic calibration** (`Ctrl+Alt+F12`, or *Outils › Calibration*).
3. Press `F1`: the tool reads the lowest price, works out a price just below it and fills in the lot price field. Confirm the sale in game, or let the tool do it if automatic listing is on.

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

## For developers

| Folder | Role |
|---|---|
| `crates/dph-core` | Engine: screen capture, price reading (game digit model, Tesseract as a fallback), automatic calibration, price calculation and input, global shortcuts, history. Tests on real screenshots in `tests/fixtures/`. |
| `crates/dph-app` | Tauri 2 app: main window, HUD over the game, notification area icon. |
| `crates/dph-app/ui` | Interface in plain HTML, CSS and JavaScript: `index.html` + `app.js` + `style.css` (window), `hud.*` (HUD), `tokens.css` (shared design tokens), `fonts/` (IBM Plex Sans and JetBrains Mono, bundled). |
| `modele_hdv/` | Auction House landmarks for automatic calibration (shipped with the installer). |

Requirements: stable Rust, [Tesseract](https://github.com/UB-Mannheim/tesseract/wiki) for the tests, and `cargo install tauri-cli --version "^2"`.

```powershell
cargo fmt --all --check                                 # formatting (rustfmt.toml)
cargo clippy --workspace --all-targets -- -D warnings   # lints, no warning accepted
cargo test -p dph-core --release                        # engine tests, including OCR on real screenshots
cargo test -p dph-app --release                         # interface command tests
cd crates/dph-app
cargo tauri dev                                         # run the app
cargo tauri build                                       # NSIS installer in target/release/bundle/nsis
```

CI ([`build-rust.yml`](.github/workflows/build-rust.yml)) checks formatting and clippy, runs the tests, then builds the installer and the portable zip, Tesseract included, on every push to `version-rust` and on every pull request to that branch.

**Publishing a version**: set `version` to `X.Y.Z` in `Cargo.toml` (the only source of the version), merge into `version-rust`, then push the tag `vX.Y.Z` (`git tag vX.Y.Z && git push origin vX.Y.Z`). CI checks that the tag matches the version, then publishes the release (installer `DofusPriceHelper-Setup-vX.Y.Z.exe` and zip `Portable-DofusPriceHelper-vX.Y.Z.zip`): installed copies of the tool then offer it in one click.

## License

Released under the [MIT](LICENSE) license. The fonts in `crates/dph-app/ui/fonts/` are under the SIL Open Font License 1.1 (license texts included). Independent project, not affiliated with Ankama.
