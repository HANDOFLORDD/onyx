<div align="center">

<img src="assets/onyx-logo.png" width="136" height="136" alt="Onyx logo" />

# ONYX

### The Native Rust Dynamic Island & Desktop Notch for Windows 11
**Think NotchNook + Boring Notch + EarTrumpet + Dropover — rebuilt from scratch in a 1.3 MB pure-Rust binary**

[![Release](https://img.shields.io/github/v/release/HANDOFLORDD/onyx?color=10b981&label=Download&style=for-the-badge)](https://github.com/HANDOFLORDD/onyx/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/HANDOFLORDD/onyx/ci.yml?branch=main&label=CI&style=for-the-badge)](https://github.com/HANDOFLORDD/onyx/actions)
[![Downloads](https://img.shields.io/github/downloads/HANDOFLORDD/onyx/total?color=0ea5e9&label=Downloads&style=for-the-badge)](https://github.com/HANDOFLORDD/onyx/releases)
[![Binary Size](https://img.shields.io/badge/Binary%20Size-1.3%20MB-06b6d4?style=for-the-badge)](#onyx-vs-electron-notch-apps)
[![Built with Rust](https://img.shields.io/badge/Pure%20Rust-Direct2D%20360Hz-f97316?style=for-the-badge&logo=rust&logoColor=white)](#building-from-source)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-10b981?style=for-the-badge)](LICENSE)

[![Listed on Rustyard](https://rustyard.store/badge.svg)](https://rustyard.store/apps/onyx/)

[Download Latest Release (v4.3.2)](https://github.com/HANDOFLORDD/onyx/releases/latest) · [Rustyard Store](https://rustyard.store/apps/onyx/) · [Features](#everything-inside-the-notch) · [Comparison](#onyx-vs-electron-notch-apps) · [FAQ](#faq) · [Build from Source](#building-from-source)

<br />

<img src="assets/onyx-hero.jpg" width="100%" alt="Onyx Dynamic Island floating cleanly at the top of a Windows 11 OLED monitor" />

</div>

---

## Why Onyx?

Most Dynamic Island / Notch apps on Windows wrap an entire Chromium browser (Electron / WebView2), burning **200–500 MB of RAM**, stuttering at 30–60 FPS, blocking mouse clicks underneath, and tanking FPS in fullscreen games.

**Onyx** is engineered from the ground up in **100% pure Rust** on **Direct2D + DirectComposition + DirectWrite + WASAPI** — zero Electron, zero WebView2, zero Node, zero accounts, and zero telemetry.

Hover the top center of your screen (or press `Alt + Space`) to smoothly expand a modular desktop command hub — then watch it melt back into a razor-clean OLED pill that **completely vanishes in fullscreen games at ~0% CPU**.

- **1.3 MB standalone `.exe`** — no runtimes, no browser engine, no background Electron servers.
- **~15–20 MB private RAM** idle & **true 60–360 Hz VSync spring physics** locked to `DwmFlush`.
- **Gaming Zero-Resource Mode** — automatically hides the window, trims working set, and pauses background pollers the instant you enter any fullscreen or borderless game.
- **Exact Dynamic Hitbox (`SetWindowRgn`)** — clicks around or underneath the collapsed pill pass straight through to your desktop and browser tabs.
- **100% Free & Open Source (`GPL-3.0-or-later`)** — zero paywalls, zero sign-ins, zero tracking.

---

## Quick Install (10 Seconds)

Grab the latest Windows 10/11 (x64) build from [**GitHub Releases**](https://github.com/HANDOFLORDD/onyx/releases/latest):

1. **Windows Installer (Recommended):** Download **`OnyxSetup-v4.3.2-x64.exe`** → Next → Install.
   - Clean per-user install into `%LOCALAPPDATA%\Programs\Onyx` (**no admin rights required**).
   - Optional *"Start Onyx automatically when Windows starts"* checkbox built in.
2. **Rustyard Store:** Install directly from [**Rustyard**](https://rustyard.store/apps/onyx/) (verified GitHub Actions provenance + VirusTotal scanned).
3. **Portable ZIP:** Download **`Onyx-v4.3.2-win64-portable.zip`** → extract anywhere → double-click **`onyx.exe`**.
4. **Scoop (CLI):**
   ```powershell
   scoop bucket add handoflordd https://github.com/HANDOFLORDD/scoop-bucket
   scoop install handoflordd/onyx
   ```

> **SmartScreen note:** Because Onyx is an independent free open-source release without a paid EV code-signing certificate, Windows SmartScreen may show a one-time *"More info → Run anyway"* prompt on first launch. You can verify every download against `SHA256SUMS.txt` or compile straight from source in under 30 seconds below.

---

## Onyx vs. Electron / WebView2 Notch Apps

| | **Onyx (v4.3)** | Typical Electron / WebView2 Notch Apps |
| --- | --- | --- |
| **Rendering Engine** | **Pure Rust + Direct2D + DirectComposition** | Chromium / Electron / WebView2 |
| **Binary Size** | **~1.3 MB single `.exe`** | 80 – 250 MB |
| **Idle Memory (Private)** | **~15 – 20 MB** | 200 – 500+ MB |
| **Animation Frame Rate** | **Native 60–360 Hz VSync (`DwmFlush`)** | 30–60 FPS web DOM lag |
| **Gaming Mode** | **Auto-hides completely + trims RAM + 0% GPU** | Stays rendered / steals focus or FPS |
| **Click-Through Hitbox** | **Exact dynamic `SetWindowRgn` region** | Invisible overlay blocks browser tabs |
| **Per-App Audio Mixer** | **Native WASAPI mixer + real Windows app icons** | Master volume only (or broken) |
| **Focus Timer** | **Interactive chronograph dial + Break mode + 7-day insights** | Basic countdown or none |
| **Live Sports Scores** | **Built-in (Football, NBA, NFL, NHL, MLB — zero API key)** | None |
| **License & Privacy** | **100% Free & Open Source (GPL-3.0), zero telemetry** | Paid / freemium / analytics |

---

## Everything Inside the Notch

Every module can be **toggled on/off** and **drag-reordered** (press and hold any tab header to rearrange your dock!):

- **Media + Per-App Studio Audio Mixer:**
  - Native Windows SMTC + WASAPI audio oracle tracks YouTube, Spotify, Brave, Chrome, Edge, VLC, mpv, RustyStreams, and more — with crisp full-bleed artwork, Arabic/RTL title shaping, live 5-band audio visualizer, smooth seek scrubbing, and multi-session switching.
  - **1-Click Per-App Mixer:** Adjust volume or mute Discord, Spotify, your browser, and games individually right inside the notch — complete with real Windows app icons and a 1-click **Audio Output Device Switcher**.
- **Interactive Focus Studio (Pomodoro + Deep Work Chronograph):**
  - **Tactile Chronograph Wheel:** Grab and drag directly around the 96-segment GPU ring (or scroll the mouse wheel / click `−` `+`) to dial any Focus (`5m–180m`) or Break (`1m–60m`) session.
  - **Focus & Break Modes:** One-click presets (`25m / 45m / 60m / 90m` Focus · `5m / 10m / 15m / 20m` Break), universal activity tags (`Deep Work`, `Code`, `Study`, `Create`, `Read`, `Write`), live countdown inside the collapsed idle pill, and a 1-click `5m Break` prompt when your sprint finishes.
  - **Persistent Daily & 7-Day Insights:** Saves completed sessions locally, tracks daily streaks, breaks down Today and Yesterday's sessions, and lets you hover any bar in the 7-day chart for exact daily totals.
- **File Shelf (AirDrop / Dropover-Style Drop Zone):**
  - Drag any file, folder, or screenshot straight onto the notch at the top of your screen. It stays parked in the Shelf while you switch windows — then drag it right back out wherever you want.
- **Live Multi-Sport Scores & Matchday Reminders (Zero API Key):**
  - Follow any team across **Football / Soccer, NBA, NFL, NHL, and MLB** with dark-calibrated HD crests, live score & clock pill, goal/score flash alerts, 5-game form strip, upcoming schedule in your local timezone, and optional **1h / 30m / 15m** pre-match alerts.
- **System Telemetry & Customizable Quick-Launch Dock:**
  - Live CPU load, GPU temperature/VRAM (`nvidia-smi` / DXGI), RAM usage, and real-time network download/upload sparkline.
  - **4 Customizable App Slots:** Click **`+ Add App`** (or hover the edit corner / right-click any slot) to pin **any `.exe` or `.lnk` on your PC** (Discord, Spotify, Steam, VS Code, Terminal, etc.) — Onyx automatically extracts its real Windows icon.
  - Built-in **Mic Mute**, **Keep Awake** (prevents display/PC sleep while toggled on), and **Screen Snip** (`Win + Shift + S`).
- **Clipboard Vault & Quick Notes:**
  - Automatic local clipboard history with 1-click copy & pin, plus lightweight scratchpad notes.
- **4 Hand-Crafted Themes & Deep Customization (`Style` Tab):**
  - **Obsidian OLED** (`#000000` true black + OLED pixel shift), **Liquid Glass** (GPU frosted blur), **Titanium Ceramic**, and **Graphite Velvet**.
  - 6 accent colors, 5 notch shapes (*Fluid Pill, Soft Round, Sharp Arch, Bezel Notch, Split Island*), 3 scales (*Compact, Standard, Spacious*), and 7 idle pill modes.

---

## Live Multi-Sport Scores (Zero API Key Needed)

**No sign-up, no API keys, and no config files required!**  
Onyx pulls live scores, fixtures, standings, and dark-mode team crests directly from ESPN's free public read-only sports endpoints (`site.api.espn.com`) across:

- **Football / Soccer** — La Liga, Premier League, Champions League, Serie A, Bundesliga, Ligue 1, Saudi Pro League, MLS, and clubs worldwide
- **NBA** (Basketball) · **NFL** (American Football) · **NHL** (Hockey) · **MLB** (Baseball)

Just open the **Sport** tab, pick a league filter (**Football / NBA / NFL / NHL / MLB**) or type any team name in the search box, and click your team. Everything converts automatically to your local timezone.

*(Turning off the Sport module makes zero sports network requests.)*

---

## Controls & Shortcuts

| Action | Gesture / Shortcut |
| --- | --- |
| Expand / collapse notch | **Hover top-center edge** or press **`Alt + Space`** |
| Instant mute toggle | **Middle-click** the collapsed pill |
| Quick settings & theme menu | **Right-click** the collapsed pill or tray icon |
| Reorder tabs | **Press, hold & drag** any tab label left or right |
| Dial Focus timer duration | **Drag around the chronograph wheel**, scroll mouse wheel, or click `−` / `+` |
| Customize System app slots | **Click `+ Add App`** or **right-click** any quick-launch slot |

---

## FAQ

<details>
<summary><b>Does Onyx affect gaming FPS or trigger anti-cheat?</b></summary>
<br />
No. Onyx runs purely in standard user-mode (no kernel drivers, no DLL injection, no game hooks). When <b>Gaming Zero-Resource Mode</b> is enabled (on by default), Onyx detects fullscreen/borderless games, hides its window completely, pauses background pollers, and trims its working set to ~0% CPU / 0% GPU.
</details>

<details>
<summary><b>Is Onyx safe for OLED monitors?</b></summary>
<br />
Yes. The default <b>Obsidian OLED</b> theme uses true <code>#000000</code> pixels, subtle dim typography, and optional built-in <b>OLED Pixel Shift</b> that gently shifts the idle pill to prevent static burn-in.
</details>

<details>
<summary><b>Does Onyx send any telemetry or require an account?</b></summary>
<br />
Never. Zero telemetry, zero analytics, zero login. The only optional outbound requests Onyx ever makes are read-only JSON/crest fetches to ESPN's public endpoints when you have the <b>Sport</b> tab enabled. All settings, focus history, and clipboard vault data stay 100% local under <code>%APPDATA%\Onyx\</code>.
</details>

<details>
<summary><b>Why did Windows SmartScreen warn me on the installer?</b></summary>
<br />
Onyx is a free community open-source project without a paid Authenticode certificate. Every release includes <code>SHA256SUMS.txt</code>, and you can inspect every line of Rust source code and build the exact binary yourself in under 30 seconds.
</details>

---

## Building From Source

Requires Windows 10/11 (x64) and [Rust](https://rustup.rs/) (stable MSVC toolchain — zero external C++ libraries or vcpkg required):

```powershell
git clone https://github.com/HANDOFLORDD/onyx.git
cd onyx
cargo build --release
.\target\release\onyx.exe
```

All user preferences, focus history, and caches are stored locally under `%APPDATA%\Onyx\`.

---

## Support & Contributing

If Onyx replaced a 300 MB Electron utility on your desktop, **drop a star ⭐ on this repo** so more Windows users can find it!  
Pull requests, bug reports, new themes, and feature ideas are always welcome via [GitHub Issues](https://github.com/HANDOFLORDD/onyx/issues).

### License

Onyx is licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [`LICENSE`](LICENSE).

- Free to download, inspect, fork, modify, and contribute pull requests.
- Strong copyleft: nobody can take Onyx closed-source or lock forks behind a paywall — any modified or redistributed version **must** remain free and open source under GPL-3.0.
