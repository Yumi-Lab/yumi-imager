<h1 align="center">Yumi Imager</h1>
<p align="center"><strong>Flash Yumi Lab images to SD cards — simple, fast, cross-platform</strong></p>

<p align="center">
  <img alt="License" src="https://img.shields.io/badge/license-GPL--3.0-blue">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey">
</p>

---

Yumi Imager is a lightweight desktop application that downloads and flashes Yumi Lab OS images (RetroMi, YumiOS, SmartPi-armbian) directly to SD cards. Select brand, board, image, target disks — flash.

---

## Features

| Feature | Details |
|---------|---------|
| **Board catalog** | Select brand → board → OS image from built-in catalog |
| **Custom images** | Browse for local `.img`, `.img.xz`, `.img.gz`, `.zip` files |
| **Multi-disk parallel flash** | Select multiple SD cards, flash them simultaneously |
| **Streaming download+extract** | Downloads `.xz`/`.gz` images and decompresses on-the-fly |
| **Post-write verification** | SHA256 hash comparison between source image and written disk |
| **Real-time progress** | Download speed, write speed, ETA per disk |
| **macOS privilege elevation** | Native password dialog via `sudo -A` with askpass |
| **Full Disk Access check** | Detects FDA and opens System Settings if needed |
| **i18n** | English / French |
| **Lightweight** | ~10 MB binary (Tauri 2, not Electron) |

---

## Supported images

| Image | Board | Description |
|-------|-------|-------------|
| **YumiOS** | SmartPi One (H3) | Klipper 3D printing OS |
| **Armbian Bookworm** | SmartPi One (H3) | Desktop + Server variants |
| **Armbian Noble** | SmartPi One (H3) | Desktop + Server variants |
| **Custom .img** | Any SBC / Raspberry Pi | Drag & drop any image file |

---

## Tech stack

| Layer | Technology |
|-------|-----------|
| **Framework** | [Tauri 2](https://v2.tauri.app/) |
| **Backend** | Rust (3 crates: yumi-core, yumi-tauri, yumi-writer) |
| **Frontend** | React + TypeScript + Tailwind CSS |
| **Build/CI** | GitHub Actions (Linux, macOS ARM64, Windows) |

---

## Architecture

```
yumi-imager/
├── crates/
│   ├── yumi-core/      # Core library: catalog, disk detection, download, extract, verify
│   ├── yumi-tauri/     # Tauri app: commands, window, events
│   └── yumi-writer/    # Elevated sidecar for raw disk writing (Linux/Windows)
├── src/                # React frontend
│   ├── components/     # BoardSelector, ImageSelector, DiskSelector, FlashProgress, Timeline
│   ├── i18n/           # en.json, fr.json
│   └── App.tsx         # Main wizard flow
├── catalog.json        # Board + OS image definitions (embedded at compile time)
└── public/             # Static assets (board icons, fonts)
```

On macOS, flash uses `sudo dd` directly (not the sidecar) due to Full Disk Access requirements.

---

## Development

```bash
# Prerequisites: Rust toolchain, Node.js 20+, Tauri CLI
npm install
bash scripts/dev.sh
```

---

## Known Issues

### Flash events & progress system

The multi-disk flash system has architectural limitations:

- **Single global state** — One `flashState` for all disks. When one disk enters "verifying", the global state changes for all
- **Progress overlap** — SIGINFO signals to `dd` can mix between disks during parallel writes
- **Cancel per disk** — Uses `lsof` to find the dd PID for a specific device, which may not always work. Global cancel (`killall dd`) kills all dd processes
- **Skip verification** — Button only works reliably for one disk at a time
- **No progress during preparation** — TCC copy to `/tmp`, disk unmount, and password prompt show "Preparing..." without progress bar
- **Cached download** — If image is already cached, download step completes instantly with no feedback

### Planned fix

Refactor to a **per-disk state machine** where each disk independently tracks its own state (preparing → writing → verifying → completed/failed/cancelled) with dedicated process tracking (PID storage per device for targeted kill).

---

## CI/CD

GitHub Actions builds for:
- Linux x86_64 (.deb, .AppImage)
- macOS ARM64 (.dmg)
- Windows x64 (.msi)

Triggered on tag push (`v*`). Quality checks run on PRs.

---

## License

GPL-3.0

---

<p align="center">Made by <a href="https://github.com/Yumi-Lab">Yumi Lab</a></p>
