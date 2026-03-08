<h1 align="center">Yumi Imager</h1>
<p align="center"><strong>Flash Yumi Lab images to SD cards — simple, fast, cross-platform</strong></p>

<p align="center">
  <img alt="License" src="https://img.shields.io/badge/license-GPL--3.0-blue">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey">
</p>

---

Yumi Imager is a lightweight desktop application that downloads and flashes Yumi Lab OS images (RetroMi, YumiOS, SmartPi-armbian) directly to SD cards. No terminal, no manual extraction — just select, flash, done.

---

## Features

| Feature | Details |
|---------|---------|
| **Image catalog** | Auto-fetches available images from Yumi Lab GitHub releases |
| **One-click flash** | Download → extract → write in a single operation |
| **Split archive support** | Handles `.7z.001 + .002` split files transparently |
| **SD card detection** | Auto-detects removable drives, shows name + size |
| **Progress tracking** | Real-time progress bar for download, extraction, and flash |
| **Checksum verify** | SHA256 verification after flash (optional) |
| **Cross-platform** | Windows, macOS, Linux — native performance |
| **Lightweight** | ~10 MB binary (vs 150 MB Electron apps) |

---

## Supported images

| Image | Board | Description |
|-------|-------|-------------|
| **RetroMi** | SmartPi One (H3) | Retrogaming station — EmulationStation + 80 emulators |
| **YumiOS** | SmartPi One (H3) | Klipper 3D printing OS |
| **SmartPi-armbian** | SmartPi One (H3) | Base Armbian Bookworm server |
| *Future* | SmartPi 4 (H618) | arm64 variants |

---

## Tech stack

| Layer | Technology | Why |
|-------|-----------|-----|
| **Framework** | [Tauri 2](https://v2.tauri.app/) | Native performance, ~10 MB binary, Rust backend |
| **Backend** | Rust | Disk I/O, 7z extraction, SHA256, GitHub API |
| **Frontend** | React + TypeScript | Simple 3-step wizard UI |
| **Styling** | Tailwind CSS | Fast, consistent, dark mode |
| **Build/CI** | GitHub Actions | Auto-build Win/Mac/Linux on tag push |

### Key Rust crates

| Crate | Purpose |
|-------|---------|
| `reqwest` | HTTP client — download images from GitHub releases |
| `sevenz-rust` | Extract .7z split archives natively |
| `sha2` | SHA256 checksum verification |
| `sysinfo` | Detect removable drives (SD cards) |
| `tokio` | Async runtime for non-blocking I/O |

---

## Architecture

```
┌─────────────────────────────────────────────┐
│                 Yumi Imager                  │
│                                             │
│  ┌─────────────────────────────────────┐    │
│  │         React Frontend (UI)         │    │
│  │                                     │    │
│  │  ┌───────┐ ┌──────┐ ┌───────────┐  │    │
│  │  │Select │→│Select│→│  Flash +  │  │    │
│  │  │ Image │ │  SD  │ │ Progress  │  │    │
│  │  └───────┘ └──────┘ └───────────┘  │    │
│  └──────────────┬──────────────────────┘    │
│                 │ Tauri IPC (invoke)         │
│  ┌──────────────▼──────────────────────┐    │
│  │        Rust Backend (Tauri)         │    │
│  │                                     │    │
│  │  catalog.rs   → GitHub API fetch    │    │
│  │  download.rs  → HTTP + progress     │    │
│  │  extract.rs   → 7z split handling   │    │
│  │  disk.rs      → SD detect + write   │    │
│  │  verify.rs    → SHA256 check        │    │
│  └─────────────────────────────────────┘    │
└─────────────────────────────────────────────┘
```

---

## User flow

```
1. Launch Yumi Imager
2. See list of available images (fetched from GitHub)
   ├── RetroMi v1.0.5 — Retrogaming (2.5 GB)
   ├── YumiOS v2.1.0 — Klipper 3D printing (1.8 GB)
   └── SmartPi-armbian v1.6.0 — Base server (0.9 GB)
3. Select an image
4. Select target SD card (auto-detected, shows /dev/sdX + size)
5. Click "Flash"
   ├── Downloading... ████████░░ 80%
   ├── Extracting...  ██████████ 100%
   ├── Flashing...    ██████░░░░ 60%
   └── Verifying...   ██████████ Done ✓
6. Done — eject SD and boot
```

---

## Project structure

```
yumi-imager/
├── src-tauri/                # Rust backend
│   ├── src/
│   │   ├── main.rs           # Tauri app entry point
│   │   ├── catalog.rs        # Fetch image list from GitHub API
│   │   ├── download.rs       # Download with progress + resume
│   │   ├── extract.rs        # 7z split extraction
│   │   ├── disk.rs           # SD card detection + raw write
│   │   └── verify.rs         # SHA256 post-flash verification
│   ├── Cargo.toml
│   └── tauri.conf.json       # Tauri config (app name, window, permissions)
├── src/                      # React frontend
│   ├── App.tsx               # Main wizard layout
│   ├── components/
│   │   ├── ImageSelector.tsx  # Step 1: choose image
│   │   ├── DiskSelector.tsx   # Step 2: choose SD card
│   │   └── FlashProgress.tsx  # Step 3: flash + progress
│   ├── hooks/
│   │   └── useTauri.ts       # Tauri IPC wrapper
│   ├── main.tsx
│   └── index.css             # Tailwind
├── public/
│   └── yumi-imager-icon.png  # App icon
├── .github/
│   └── workflows/
│       └── release.yml       # Build Win/Mac/Linux on tag
├── package.json
├── tailwind.config.js
├── tsconfig.json
├── LICENSE                   # GPL-3.0
└── README.md
```

---

## Roadmap

### v1.0 — MVP
- [ ] Image catalog from GitHub releases API
- [ ] SD card detection (Linux, macOS, Windows)
- [ ] Download with progress bar
- [ ] 7z split extraction
- [ ] Raw disk write with progress
- [ ] SHA256 verification
- [ ] GitHub Actions CI (build 3 platforms)

### v1.1 — Polish
- [ ] Auto-update (Tauri updater)
- [ ] Download resume on network failure
- [ ] Image cache (don't re-download)
- [ ] Dark/light theme toggle
- [ ] Localization (FR/EN)

### v2.0 — Advanced
- [ ] Wi-Fi pre-configuration (write config to SD before first boot)
- [ ] Custom hostname input
- [ ] Flash multiple SD cards sequentially
- [ ] Image changelog display

---

## Development

```bash
# Prerequisites
# - Rust (rustup.rs)
# - Node.js 20+
# - Tauri CLI: cargo install tauri-cli

# Install dependencies
npm install

# Dev mode (hot reload)
cargo tauri dev

# Build release
cargo tauri build
```

---

## Why not Balena Etcher / rpi-imager?

| | Yumi Imager | Balena Etcher | rpi-imager |
|---|---|---|---|
| Binary size | ~10 MB | ~150 MB | ~50 MB |
| Image catalog | Yumi Lab images | None (manual select) | Raspberry Pi only |
| Split 7z support | Native | No | No |
| Branding | Yumi Lab | Balena | Raspberry Pi |
| Allwinner H3 compat | Validated | Known issues | Not tested |

Balena Etcher is known to produce **non-bootable** images on AllWinner H3 boards. Yumi Imager handles the specific requirements of SmartPi hardware.

---

## License

GPL-3.0 — see [LICENSE](LICENSE).

---

<p align="center">Made by <a href="https://github.com/Yumi-Lab">Yumi Lab</a></p>
