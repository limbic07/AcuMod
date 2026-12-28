<div align="center">
  <img src="src-tauri/icons/128x128.png" alt="Acumod Logo" width="88" height="88" />
  <h1>Acumen MOD Manager (Acumod)</h1>
  <p>A modern desktop MOD manager for Monster Hunter: World — Iceborne</p>
  <p>
    <a href="README.md">简体中文</a> · <strong>English</strong>
  </p>
  <p>
    <a href="https://github.com/limbic07/AcuMod/releases"><img src="https://img.shields.io/github/v/release/limbic07/AcuMod?display_name=tag&style=flat-square" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square&logo=windows" alt="Windows x64" />
    <img src="https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
    <img src="https://img.shields.io/badge/Vue-3-4FC08D?style=flat-square&logo=vuedotjs&logoColor=white" alt="Vue 3" />
    <img src="https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust" alt="Rust" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-green?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

---

**Acumen MOD Manager (Acumod)** is a desktop MOD manager for **Monster Hunter: World: Iceborne (MHW:IB)** built with **Tauri 2, Vue 3, and Rust**.

It manages game files with a safe **read-only local copy + copy-on-enable + manifest-tracked cleanup** architecture, featuring a unified MOD import engine, global conflict priority ordering, model recognition and live remapping, an in-game visual preview capture plugin, full English/Chinese UI & game text support, and an optional AcuAI assistant.

## Key Features

### Unified MOD Import Engine
- **Multi-Format & Drag-and-Drop**: Drag in folders or `.zip` / `.7z` / `.rar` archives (powered by bundled 7-Zip, no external unpacker required), with multi-selection and nested archive extraction.
- **Transparent Confirmation Modal**: Automatically recognizes standard `nativePC`, Stracker's Loader, SharpPluginLoader (SPL), and AsteraLoader structures. Non-standard or extra files are clearly categorized and selectable—**nothing is silently discarded**.
- **Pre-Import Editing**: Rename MODs, assign or create categories, and import multi-variant packs either as a variant group or as standalone MODs directly in the import dialog.
- **Shouji MOD Box Migration**: Read-only scan and batch import from legacy Shouji MOD Box folders, automatically verifying actual enabled states against your game directory without modifying game files.

### MOD Library & Daily Management
- **List & Icon Grid Views**: Switch between a high-density management table and an HD cover icon grid with lazy-loaded portraits and a "Covers first" sort toggle.
- **Safe Toggle & Clean Game Restore**: Enable, disable, batch-operate, uninstall, or restore a clean game in one click. Overwriting untracked files in the game directory always requires explicit confirmation.
- **Variant Groups & Auto-Grouping**: Collapse alternate styles/colors of the same MOD into variant groups, or auto-detect highly overlapping MODs to group them in one step.
- **Presets & Two-Level Categories**: Save and switch entire enabled MOD loadouts (optionally including model remaps), organize with two-level categories, and search/filter across multiple dimensions.

### Global Conflict Priority Manager
- **Global Priority List**: View every enabled MOD involved in file conflicts in one ordered list. Drag and drop, move up/down, or pin to top (higher rows win and overwrite lower rows).
- **File-Level Conflict Breakdown**: Inspect exact conflicting file paths and their active winning MOD; applying a new order incrementally updates only files whose winner changed.

### Model Recognition & Live Model Remapping
- **Built-In MHW:IB `15.10.00` Index**: Automatically identifies weapons, armor/layered armor, hairstyles, Palico gear, kinsects, pendants, NPCs, slingers, hunter voices, weapon SFX, VFX scope, and plugins.
- **Safe Model Remapping**: Remap weapons, armor, Palico armor, slingers, and hairstyles to other in-game slots (armor targets follow the in-game layered menu order with an option to filter occupied slots), automatically rewriting `.mrl3` texture paths and `.evam` slinger bindings.
- **Hot Remap While Enabled**: Remap an already-enabled MOD directly—Acumod automatically cleans the old slot, applies the remap, and redeploys it to the new target.

### In-Game Appearance Gallery & Auto Cover Capture (Stracker's Loader)
- **Dedicated Appearance Gallery**: Browse captured armor MOD portraits in a clean gallery view, open full-size previews, and toggle MODs directly from the lightbox.
- **Native In-Game Auto Studio**: Powered by a zero-dependency Rust native plugin (`acumod_studio.dll` from `mhw-studio-plugin/`). While MHW is on the **Select Save Data** screen, Acumod swaps runtime armor visuals in memory and captures cropped HD covers—supporting both **single capture** and **fully automated batch capture** with stance locking, save-select screen safety verification, and automatic rollback on abort or error.
- **Zero Save-File Risk**: Only modifies runtime rendering memory; **never reads or writes `SAVEDATA1000`**. Original character appearance is restored automatically after capture.

### Full English / Chinese UI & Official Game Text
- **Bilingual Interface**: Switch the entire UI (including AcuAI replies) between `简体中文` and `English` instantly in Settings.
- **Official Multi-Language Game Text**: Independently switch MHW item, weapon, armor, layered armor, and monster names among `简体中文`, `繁體中文`, and `English` (7,114 official English entries bundled; search works across languages).

### Optional Lightweight AcuAI Assistant (DeepSeek V4)
- The core MOD manager is **100% standalone** and requires no AI or internet connection.
- When configured with a DeepSeek API key (stored securely in Windows Credential Manager), AcuAI can inspect your local MODs, conflicts, and remap targets, search online MOD pages, and propose **confirmation-gated action plans** executed through Acumod's standard Rust services.

---

## Download & Getting Started

1. Download the latest Windows x64 installer (e.g. `Acumod_x.x.x_x64-setup.exe`) from [Releases](https://github.com/limbic07/AcuMod/releases).
2. Open **Settings → Game Directory** and click **Auto-detect** or browse to your `Monster Hunter World` root folder.
3. Drag and drop any MOD folder or `.zip` / `.7z` / `.rar` archive into the window, or click **Import MOD** in the sidebar.

> **Windows SmartScreen Notice**: Current releases are not code-signed, so Windows SmartScreen may show an "Unknown publisher" warning. Verify the download is from this repository's official Releases page before proceeding.
>
> **In-Game Cover Capture Requirement**: [Stracker's Loader](https://www.nexusmods.com/monsterhunterworld/mods/1982) is only required if you want to use automated in-game cover capture. Install the preview plugin in the **Appearance Preview** tab, launch MHW, stay on the **Select Save Data** screen (where your hunter is visible on the right), and start batch capture.

## Safety & Privacy Guarantees

- **Immutable Originals**: Imported MODs are stored in `AcumodData/mods/installed/<mod_id>/content/` and are never mutated during remapping or deployment.
- **Manifest-Driven Cleanup**: Disabling, uninstalling, and "Restore Clean Game" strictly delete only files recorded in `deployedFiles` inside `manifest.json`—never blindly deleting base game or untracked files.
- **Portable-First Storage**: Runtime data (`AcumodData/`) is stored alongside the executable when writable, falling back to `%LOCALAPPDATA%\Acumod\AcumodData`. Small app settings live in `AppData/config.json`.
- **Credential Protection**: DeepSeek API keys are stored solely in Windows Credential Manager via Rust—never saved in plaintext JSON, never returned to the frontend, and never logged.

---

## Building from Source

### Prerequisites
- Windows 10 / 11 (x64)
- [Node.js](https://nodejs.org/) 20+ and npm
- [Rust](https://rustup.rs/) (toolchain pinned in `rust-toolchain.toml`) and MSVC Build Tools
- Tauri 2 Windows prerequisites (WebView2)

### Commands

```powershell
# Install frontend dependencies
npm install

# Run Tauri desktop app in dev mode
npm run tauri:dev

# Type-check and build frontend
npm run build

# Build release installer
npm run tauri:build
```

Rust backend checks & unit tests:

```powershell
Set-Location src-tauri
cargo fmt --check
cargo check
cargo test --lib
```

Building the native preview plugin (optional; a prebuilt `acumod_studio.dll` is bundled under `src-tauri/resources/plugins/`):

```powershell
Set-Location mhw-studio-plugin
cargo build --release
Copy-Item -Force .\target\release\acumod_studio.dll ..\src-tauri\resources\plugins\acumod_studio.dll
```

For detailed architecture, directory conventions, and security boundaries (currently written in Chinese), see [docs/README.md](docs/README.md).

---

## Data Sources & Acknowledgements

- **[7-Zip](https://www.7-zip.org/)**: Bundled CLI unpacker for `.zip` / `.7z` / `.rar` archives (licensed under GNU LGPL + unRAR restriction; see [`src-tauri/resources/unpackers/7zip/License.txt`](src-tauri/resources/unpackers/7zip/License.txt)).
- **[Synthlight/MHW-Editor](https://github.com/Synthlight/MHW-Editor)**: Paired official localization text source used to generate Traditional Chinese and English game name mappings.
- **[MHW Voice Changer](https://github.com/NathanCruz98/MHWVoiceChanger)** (MIT): Reference for hunter voice slot mappings.
- **MHW Modding Community & Stracker's Loader**: Model asset conventions and native plugin loader ecosystem.

## License & Disclaimer

- Source code in this repository is licensed under the [MIT License](LICENSE). Bundled third-party binaries and derived game text mappings remain subject to their respective licenses and rights holders.
- This is an unofficial fan-made open-source project and is not affiliated with or endorsed by Capcom Co., Ltd. *Monster Hunter: World* and all related trademarks, names, and assets are the property of Capcom Co., Ltd.
