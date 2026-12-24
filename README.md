<div align="center">

<img src="assets/onyx-logo.png" width="136" height="136" alt="Onyx logo" />

# ONYX

### The Native Rust Dynamic Island & Desktop Notch for Windows 11
**1.3 MB standalone binary · ~20 MB private RAM · 360 Hz GPU Direct2D · Zero Electron · Auto-Hides in Games**

[![Release](https://img.shields.io/github/v/release/HANDOFLORDD/onyx?color=10b981&label=Download&style=for-the-badge)](https://github.com/HANDOFLORDD/onyx/releases/latest)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-10b981?style=for-the-badge)](LICENSE)
[![Binary Size](https://img.shields.io/badge/Binary%20Size-1.3%20MB-06b6d4?style=for-the-badge)](#onyx-vs-electron-notch-apps)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20Direct2D-f97316?style=for-the-badge&logo=rust&logoColor=white)](#building-from-source)
[![Windows 11](https://img.shields.io/badge/Platform-Windows%2011%20x64-0ea5e9?style=for-the-badge)](#quick-install-10-seconds)

[Download Latest Release](https://github.com/HANDOFLORDD/onyx/releases/latest) · [Features](#everything-inside-the-notch) · [Multi-Sport Live Scores](#live-multi-sport-scores-zero-api-key-needed) · [Build from Source](#building-from-source)

<br />

<img src="assets/onyx-hero.jpg" width="100%" alt="Onyx Dynamic Island floating cleanly at the top of a Windows 11 OLED monitor" />

</div>

---

## What Is Onyx?

**Onyx** brings a buttery-smooth, macOS-style **Dynamic Island / Notch** to Windows 11 — written **100% in pure Rust** on top of **Direct2D + DirectComposition + DirectWrite**, with **zero Electron, zero Chromium, zero WebView2, and zero bloat**.

Hover the top center of your screen (or press `Alt + Space`) to smoothly expand a modular desktop command hub: control **Media & Per-App Audio Mixing**, drop files onto a **Drag-and-Drop File Shelf**, track **Live Multi-Sport Scores**, run a **Focus Timer**, monitor **CPU / GPU / RAM**, launch **your own pinned apps**, and browse **Clipboard History** — then watch it melt back into a razor-clean pill that **completely vanishes in fullscreen games at ~0% CPU**.

- **1.3 MB single native `.exe`** — no runtimes, no browser engine, no background Node/Electron servers.
- **~20 MB private RAM** idle & **true 360 Hz / VSync spring physics** locked to `DwmFlush`.
- **Gaming Zero-Resource Mode** — automatically hides the window, trims working set, and pauses background pollers the instant you launch any fullscreen or borderless game.
- **Zero accounts, zero telemetry, 100% open source (GPL-3.0).**

---

## Quick Install (10 Seconds)

Download the latest Windows x64 release from [**GitHub Releases**](https://github.com/HANDOFLORDD/onyx/releases/latest):

1. **Windows Installer (Recommended):** Download **`OnyxSetup-v4.2.0-x64.exe`** → Next → Install.
   - Per-user install into `%LOCALAPPDATA%\Programs\Onyx` (**no admin rights required**).
   - Optional *"Start Onyx automatically with Windows"* checkbox built in.
2. **Portable ZIP:** Download **`Onyx-v4.2.0-win64-portable.zip`** → extract anywhere → double-click **`onyx.exe`**.

> **First-run note:** Release binaries are currently unsigned (free indie open-source project), so Windows SmartScreen may show a one-time *"More info → Run anyway"* prompt. Verify downloads via `SHA256SUMS.txt` or build straight from source below.

---

## Onyx vs. Electron / WebView2 Notch Apps

| | **Onyx (v4.2)** | Typical Electron / WebView2 Notch Apps |
| --- | --- | --- |
| **Rendering Engine** | **Pure Rust + Direct2D + DirectComposition** | Chromium / Electron / WebView2 |
| **Installer / Binary Size** | **~1.3 MB single `.exe`** | 80 – 250 MB |
| **Idle Memory (Private)** | **~20 MB** | 200 – 500+ MB |
| **Animation Smoothness** | **Native 60–360 Hz VSync (`DwmFlush`)** | 30–60 FPS web DOM lag |
| **Gaming Mode** | **Auto-hides completely + trims RAM + 0% GPU** | Stays rendered / steals focus or FPS |
| **Hitbox Footprint** | **Exact dynamic window region (`SetWindowRgn`)** — clicks underneath pass straight through | Invisible overlay blocks clicks |
| **Per-App Audio Mixer** | **Built-in native WASAPI mixer with real app icons** | Master volume only (or broken) |
| **Multi-Sport Live Scores** | **Built-in (Football, NBA, NFL, NHL, MLB — zero API key)** | None |
| **Price & Telemetry** | **100% Free & Open Source (GPL-3.0), zero tracking** | Paid / freemium / analytics |

---

## Everything Inside the Notch

Every tab can be **toggled on/off** and **drag-reordered** (press and hold any tab header to rearrange!):

- **Media + Per-App Studio Audio Mixer:**
  - Native Windows SMTC + WASAPI audio oracle tracks YouTube, Spotify, Brave, Chrome, VLC, mpv, RustyStreams, and more — with crisp full-bleed artwork, Arabic/RTL title shaping, live 5-band audio visualizer, smooth seek bar, and multi-session switcher.
  - **1-Click Per-App Mixer:** Adjust volume or mute Discord, Spotify, your browser, and games individually right inside the notch — complete with real Windows app icons and a 1-click **Audio Output Device Switcher**.
- **File Shelf (AirDrop-Style Drop Zone):**
  - Drag any file, folder, or screenshot straight onto the notch at the top of your screen. It stays parked in the Shelf while you switch windows or folders — then drag it right back out wherever you want.
- **Live Multi-Sport Scores & Matchday Reminders:**
  - Follow any team across **Football / Soccer, NBA, NFL, NHL, and MLB** with dark-calibrated HD crests, live score & clock pill, goal flash alerts, 5-game form strip, upcoming schedule in your local timezone, and optional **1h / 30m / 15m** pre-match alerts.
- **Focus Timer (Persistent History):**
  - Pomodoro & custom focus sessions (`25m / 45m / 60m`) with live countdown right inside the collapsed idle pill and persistent daily session history saved locally.
- **System Telemetry & Customizable Quick-Launch Dock:**
  - Real-time CPU load, GPU temperature/VRAM (`nvidia-smi` / DXGI), RAM usage, and live network download/upload sparkline.
  - **4 Customizable App Slots:** Click **`+ Add App`** (or hover the corner edit button / right-click any slot) to pin **any `.exe` or `.lnk` on your PC** (Discord, Spotify, Steam, VS Code, Terminal, Lumen, etc.) — Onyx automatically extracts its real Windows icon!
  - Built-in **Mic Mute**, **Keep Awake** (prevents display/PC sleep while toggled on), and **Screen Snip** (`Win + Shift + S`).
- **Clipboard Vault & Quick Notes:**
  - Automatic local clipboard history with 1-click copy & pin, plus lightweight scratchpad notes.
- **4 Hand-Crafted Themes & Full Customization (`Style` Tab):**
  - **Obsidian OLED** (`#000000` true black + OLED pixel shift), **Liquid Glass** (GPU frosted blur), **Titanium Ceramic**, and **Graphite Velvet**.
  - 6 accent colors, 5 notch shapes (*Fluid Pill, Soft Round, Sharp Arch, Bezel Notch, Split Island*), 3 scales (*Compact, Standard, Spacious*), and 7 idle pill modes.

---

## Live Multi-Sport Scores (Zero API Key Needed)

**No sign-up, no API keys, and no configuration files required!**  
Onyx pulls live scores, fixtures, standings, and dark-mode team crests directly from ESPN's free public sports endpoints (`site.api.espn.com`) across:

- **Football / Soccer** — La Liga, Premier League, Champions League, Serie A, Bundesliga, Ligue 1, Saudi Pro League, MLS, and clubs worldwide
- **NBA** (Basketball) · **NFL** (American Football) · **NHL** (Hockey) · **MLB** (Baseball)

Just open the **Sport** tab, pick a sport filter (**Football / NBA / NFL / NHL / MLB**) or type any team name in the search box, and click your team. Everything updates automatically in your local timezone.

*(Note: Live scores use ESPN's public read-only JSON feeds and only connect when the Sport tab is enabled; turning the Sport tab off makes zero sports network requests.)*

---

## Controls & Shortcuts

- **Hover top-center edge** — Smoothly expands the notch (smart hover-intent prevents accidental triggers).
- **`Alt + Space`** — Global toggle expand/collapse from anywhere.
- **Middle-click collapsed pill** — Instant system mute toggle.
- **Right-click collapsed pill or tray icon** — Quick theme, idle-pill, pin, and gaming-mode menu.
- **Drag any tab label** — Press, hold briefly, and drag left/right to reorder your tabs.
- **Right-click any System app slot** — Choose a new app (`.exe` / `.lnk`) or clear the slot.

---

## Building From Source

Requires Windows 10/11 (x64) and [Rust](https://rustup.rs/) (stable MSVC toolchain — zero external C++ libraries or vcpkg needed):

```powershell
git clone https://github.com/HANDOFLORDD/onyx.git
cd onyx
cargo build --release
.\target\release\onyx.exe
```

All user preferences, focus history, and caches are stored locally under `%APPDATA%\Onyx\`.

---

## Contributing & License

Pull requests, bug reports, new themes, and feature ideas are welcome!

Onyx is licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [`LICENSE`](LICENSE).

- Free to download, inspect, fork, modify, and contribute pull requests.
- Strong copyleft: nobody can take Onyx closed-source or lock forks behind a paywall — any modified or redistributed version **must** remain free and open source under GPL-3.0.
