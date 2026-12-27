<div align="center">

<img src="assets/rustynotch-logo.png" width="136" height="136" alt="RustyNotch logo" />

# RUSTYNOTCH

### The Ultra-Lightweight Native Rust Dynamic Island & Desktop Notch for Windows 11
**Formerly Onyx — rebuilt in v5.0 from the ground up in a ~1.9 MB pure-Rust Direct2D binary**

[![Release](https://img.shields.io/github/v/release/HANDOFLORDD/rustynotch?color=e87a35&label=Download%20Beta&style=for-the-badge)](https://github.com/HANDOFLORDD/rustynotch/releases/latest)
[![Status](https://img.shields.io/badge/Status-Public%20Beta-f59e0b?style=for-the-badge)](#public-beta--contributing)
[![Build](https://img.shields.io/github/actions/workflow/status/HANDOFLORDD/rustynotch/ci.yml?branch=main&label=CI&style=for-the-badge)](https://github.com/HANDOFLORDD/rustynotch/actions)
[![Downloads](https://img.shields.io/github/downloads/HANDOFLORDD/rustynotch/total?color=0ea5e9&label=Downloads&style=for-the-badge)](https://github.com/HANDOFLORDD/rustynotch/releases)
[![Binary Size](https://img.shields.io/badge/Binary%20Size-1.9%20MB-06b6d4?style=for-the-badge)](#rustynotch-vs-electron-notch-apps)
[![Built with Rust](https://img.shields.io/badge/Pure%20Rust-Direct2D%2060--360Hz-f97316?style=for-the-badge&logo=rust&logoColor=white)](#building-from-source)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-10b981?style=for-the-badge)](LICENSE)

[![Listed on Rustyard](https://rustyard.store/badge.svg)](https://rustyard.store/apps/onyx/)

[Website](https://handoflordd.github.io/#rustynotch) · [Download Latest Beta (v5.0.0)](https://github.com/HANDOFLORDD/rustynotch/releases/latest) · [Rustyard Store](https://rustyard.store/apps/onyx/) · [Showcase](#unified-velvet-glass--pure-oled) · [Engineering Blog](https://handoflordd.github.io/blog/pure-rust-windows-apps.html) · [FAQ](#faq)

<br />

<img src="assets/screenshots/velvet-media.png" width="88%" alt="RustyNotch Velvet Glass Media Studio — Wavy seekbar, synced lyrics, artwork & studio volume running natively in Rust Direct2D on Windows 11" />

<br />

<img src="assets/screenshots/split-pill-idle.png" width="460" alt="RustyNotch Split Island default pill — live clock plus 1-click Mic Mute and Caffeine companion wing" />

<sub><i>Default Split Island Pill — crisp clock paired with 1-click Mic Mute &amp; Caffeine companion wing</i></sub>

</div>

---

> [!NOTE]
> **Public Beta — Actively Developed:** **RustyNotch v5.0** is a full visual and architectural rework currently in **public beta**. We are actively testing, polishing, and shipping updates every week. If you run into any bug, have an idea to make it better, or want to contribute code, please open an [Issue](https://github.com/HANDOFLORDD/rustynotch/issues) or submit a Pull Request!

---

## Unified Velvet Glass & Pure OLED

RustyNotch v5 replaces cluttered theme presets with **one refined, borderless design language** available in **Velvet Glass** (real WinRT GPU frosted dark acrylic) and **Pure OLED** (true `#000000` stealth with built-in OLED pixel shift) — paired with **6 native accents** (plus Windows accent sync), **5 shell geometries**, and **3 responsive scales**:

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/velvet-controls.png" width="100%" alt="RustyNotch Quick Controls — Native Volume, Output Switcher, DDC Brightness, Wi-Fi, Bluetooth, Caffeine, Mic, Snip, and Night Light" />
      <br />
      <b>Quick Controls Studio</b> — Volume, output switcher, hardware DDC/LCD brightness, Wi-Fi, Bluetooth, Caffeine &amp; Night Light
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/velvet-system.png" width="100%" alt="RustyNotch System Telemetry — CPU, Memory, Storage, GPU rings and customizable Quick-Launch dock" />
      <br />
      <b>System Telemetry &amp; Smart App Dock</b> — Live CPU, Memory, Storage, GPU gauges &amp; searchable Installed Apps picker
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/oled-focus.png" width="100%" alt="RustyNotch Pure OLED Focus Studio — True #000000 OLED Focus timer with scrub ruler, daily goal ring, and 7-day streak chart" />
      <br />
      <b>Pure OLED · Focus Studio</b> — True <code>#000000</code> stealth, scrub ruler, Break mode, daily goal &amp; 7-day streaks
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/velvet-settings.png" width="100%" alt="RustyNotch Style Studio — Live switching for Velvet Glass, Pure OLED, accents, shell geometry, and notch size" />
      <br />
      <b>Style Studio &amp; 1-Click Updates</b> — Live surface, accent, shell shape, scale, and built-in GitHub self-updater
    </td>
  </tr>
</table>

---

## Why RustyNotch?

Most Dynamic Island / Notch apps on Windows wrap Chromium (Electron / WebView2), burning **200–500 MB of RAM**, lagging at 30–60 FPS, blocking mouse clicks underneath, and hurting FPS in fullscreen games.

**RustyNotch** is built from scratch in **100% pure Rust** on **Direct2D + DirectComposition + DirectWrite + WASAPI** — zero Electron, zero WebView2, zero Node, zero accounts, and zero telemetry.

Hover the top center of your monitor (or press `Ctrl + Alt + O`) to smoothly glide open a modular desktop command hub — then watch it melt back into a whisper-clean Split Island pill that **completely vanishes in fullscreen games at ~0% CPU**.

- **~1.9 MB single `.exe`** — zero runtimes, zero browser engine, native Windows icon baked directly into the binary.
- **~15 MB private RAM idle & ~0.0% idle CPU** — measured live on `2560×1440 @ 360 Hz`.
- **Adaptive 60–360 Hz VSync** — automatically adapts to every monitor's native resolution, DPI, and maximum refresh rate via `DwmFlush`.
- **Gaming Zero-Resource Mode** — automatically hides the window, trims working set, and pauses background pollers the instant you launch any fullscreen or borderless game.
- **Exact Dynamic Click-Through Hitbox (`SetWindowRgn`)** — clicks around or outside the collapsed pill pass straight through to your desktop and browser tabs.
- **1-Click Built-In Self-Updater** — check and install future releases straight from *Settings → Behavior* or the tray menu over HTTPS with automatic SHA-256 checksum verification.
- **100% Free & Open Source (`GPL-3.0-or-later`)** — zero paywalls, zero sign-ins, zero tracking, works offline with all settings stored locally in `%APPDATA%\RustyNotch\config.json` (automatically migrates existing `%APPDATA%\Onyx\` configs!).

---

## Quick Install (10 Seconds)

Grab the latest Windows 10/11 (x64) build from [**GitHub Releases**](https://github.com/HANDOFLORDD/rustynotch/releases/latest):

1. **Windows Installer (Recommended):** Download **`RustyNotchSetup-v5.0.0-x64.exe`** → Next → Install.
   - Clean per-user install (**no admin rights required**), seamlessly upgrades existing Onyx installs.
   - Optional *"Start RustyNotch automatically when Windows starts"* checkbox built in.
2. **Rustyard Store:** Install directly from [**Rustyard**](https://rustyard.store/apps/onyx/) (verified GitHub Actions provenance + VirusTotal scanned).
3. **Portable ZIP:** Download **`Onyx-v5.0.0-win64-portable.zip`** → extract anywhere → double-click **`onyx.exe`**.
4. **Standalone EXE:** Download **`RustyNotch-v5.0.0-x64.exe`** and run directly — future updates work in 1 click from inside the app.
5. **Scoop (CLI):**
   ```powershell
   scoop bucket add handoflordd https://github.com/HANDOFLORDD/scoop-bucket
   scoop install handoflordd/rustynotch
   ```

> **SmartScreen note:** Because RustyNotch is an independent free open-source project without a paid EV code-signing certificate, Windows SmartScreen may show a one-time *"More info → Run anyway"* prompt on first launch. Every official release is built in GitHub Actions with **GitHub Build Provenance Attestation** and `SHA256SUMS.txt`, or you can compile straight from source in under 30 seconds below.

---

## RustyNotch vs. Electron / WebView2 Notch Apps

| | **RustyNotch (v5.0 Beta)** | Typical Electron / WebView2 Notch Apps |
| --- | --- | --- |
| **Rendering Engine** | **Pure Rust + Direct2D + DirectComposition** | Chromium / Electron / WebView2 |
| **Binary Size** | **~1.9 MB single `.exe`** | 80 – 250 MB |
| **Idle Memory (Private)** | **~15 MB** | 200 – 500+ MB |
| **Refresh Rate & DPI** | **Adaptive 60–360 Hz VSync (`DwmFlush`)** | 30–60 FPS web DOM lag |
| **Gaming Mode** | **Auto-hides completely + trims RAM + 0% GPU** | Stays rendered / steals focus or FPS |
| **Click-Through Hitbox** | **Exact dynamic `SetWindowRgn` region** | Invisible overlay blocks browser tabs |
| **Quick Controls** | **Native DDC/LCD brightness, Wi-Fi, Bluetooth, Night Light** | Limited or missing |
| **Per-App Audio Mixer** | **Native WASAPI mixer + 1-click output switcher** | Master volume only (or broken) |
| **Split Island Companion** | **1-click Mic Mute & Caffeine + animated status pill** | None |
| **Live Sports Scores** | **Built-in (Football, NBA, NFL, NHL, MLB — zero API key)** | None |
| **License & Privacy** | **100% Free & Open Source (GPL-3.0), zero telemetry** | Paid / freemium / analytics |

---

## Everything Inside the Notch

Every module can be **toggled on/off** and **drag-reordered** (press and hold any tab icon to rearrange your dock!):

- **Media Studio + Wavy Seekbar, Synced Lyrics & Per-App WASAPI Mixer:**
  - Native Windows SMTC + WASAPI audio oracle + Browser UI Automation truth verifier tracks YouTube, Spotify, Brave, Chrome, Edge, VLC, mpv, RustyStreams, and more — with crisp artwork, Arabic/RTL title shaping, smooth wavy seek scrubbing, optional live synced lyrics (`lrclib.net`), and multi-session switching.
  - **1-Click Audio Output Selector & Per-App Mixer:** Switch headphones, speakers, and USB DACs right from Media or Quick Controls, or open the per-app mixer to adjust volume and mute Discord, Spotify, browsers, and games individually with crisp Windows icons.
- **Quick Controls Studio:**
  - Instant master volume + audio output switcher, hardware **Monitor Brightness** slider (laptop LCD IOCTL + desktop DDC/CI), **Wi-Fi** SSID & toggle, **Bluetooth** toggle, **Caffeine** (Keep Awake), **Global Mic Mute**, **Screen Snip** (`Win + Shift + S`), and **Night Light**.
- **Split Island Default Pill & Animated Notifications:**
  - Displays a clean clock (or live media / focus / score) on the main pill with a companion right wing for 1-click **Mic Mute** and **Caffeine**. Changing any setting smoothly animates a full-pill confirmation banner with zero overlap.
- **Focus Studio (Deep Work + Break Chronograph):**
  - Precision scrub ruler (`5m–180m` Focus / `1m–60m` Break) with instant end-time preview, universal tags (`Deep Work`, `Code`, `Study`, `Create`, `Read`, `Write`), live draining notch bar or countdown in the collapsed pill, optional gentle completion chime, daily goals, and 7-day streak insights.
- **System Telemetry & Smart Installed Apps Picker:**
  - Live CPU, Memory, Storage, and GPU temperature/VRAM gauges (`nvidia-smi` / DXGI).
  - **In-Notch Installed Apps Picker:** Click `+ Add App` to browse and search installed apps on your PC (Brave, Chrome, Steam, Discord, Spotify, Terminal, VS Code, etc.) with real full-color logos — or browse for any `.exe` / `.lnk`.
- **File Shelf (AirDrop / Dropover-Style Drop Zone):**
  - Drag any file, folder, or screenshot straight onto the notch at the top of your screen, switch windows, and drag it right back out wherever you need it.
- **Clipboard Vault & To-Do List:**
  - Local clipboard history with 1-click copy & pin, plus a fast To-Do list supporting **direct manual typing** *and* **1-click `+ Save Clip`** from your clipboard.
- **Live Multi-Sport Scores & Matchday Reminders (Zero API Key):**
  - Follow any team across **Football / Soccer, NBA, NFL, NHL, and MLB** with dark-calibrated HD crests, live score & clock pill, goal/score flash alerts, 5-game form strip, upcoming schedule in your local timezone, and optional **1h / 30m / 15m** pre-match alerts. *(Turning off the Sport module makes zero sports network requests.)*

---

## Controls & Shortcuts

| Action | Gesture / Shortcut |
| --- | --- |
| Expand / collapse notch | **Hover top-center edge** or press **`Ctrl + Alt + O`** |
| Instant mute toggle | **Middle-click** the collapsed pill |
| Quick settings, surface & update menu | **Right-click** the collapsed pill or tray icon |
| Toggle Mic Mute / Caffeine | **Click** the right-hand Split Island wing directly |
| Reorder tabs | **Press, hold & drag** any tab icon left or right |
| Dial Focus timer duration | **Drag across the scrub bar** or **scroll the mouse wheel** |
| Customize System app slots | **Click `+ Add App`** or **right-click** any quick-launch slot |

---

## FAQ

<details>
<summary><b>Does RustyNotch affect gaming FPS or trigger anti-cheat?</b></summary>
<br />
No. RustyNotch runs purely in standard user-mode (no kernel drivers, no DLL injection, no game hooks). When <b>Gaming Zero-Resource Mode</b> is enabled (on by default), RustyNotch detects fullscreen/borderless games, hides its window completely, pauses background pollers, and trims its working set to ~0% CPU / 0% GPU.
</details>

<details>
<summary><b>Is RustyNotch safe for OLED monitors?</b></summary>
<br />
Yes. Switch to <b>Pure OLED</b> in Style Studio for true <code>#000000</code> pixels, subtle dim typography, and built-in <b>OLED Pixel Shift</b> that gently shifts the idle pill every 5 minutes to prevent static burn-in.
</details>

<details>
<summary><b>Does RustyNotch send any telemetry or require an account?</b></summary>
<br />
Never. Zero telemetry, zero analytics, zero login. All core features work completely offline. Optional outbound HTTPS requests occur only for features you enable or trigger: ESPN public read-only sports endpoints (when <b>Sport</b> is enabled), <code>lrclib.net</code> (when <b>Synced Lyrics</b> is enabled), and GitHub Releases (only when you explicitly click <b>Check for Updates</b>). All settings, focus history, and clipboard data stay 100% local under <code>%APPDATA%\RustyNotch\</code>.
</details>

<details>
<summary><b>What happened to my old Onyx settings when upgrading to RustyNotch v5.0?</b></summary>
<br />
They migrate automatically on first launch — RustyNotch copies your existing <code>config.json</code>, <code>vault.json</code>, <code>focus_stats.json</code>, and cached club crests from <code>%APPDATA%\Onyx\</code> to <code>%APPDATA%\RustyNotch\</code> without touching the old folder.
</details>

---

## Building From Source

Requires Windows 10/11 (x64) and [Rust](https://rustup.rs/) (stable MSVC toolchain — zero external C++ libraries or vcpkg required):

```powershell
git clone https://github.com/HANDOFLORDD/rustynotch.git
cd rustynotch
cargo build --release --locked
.\target\release\onyx.exe
```

All user preferences, focus history, and caches are stored locally under `%APPDATA%\RustyNotch\`.

---

## Public Beta & Contributing

**RustyNotch v5.0 is currently in active public beta!** We are actively testing and improving every module.

- **Found a bug or weird edge case?** Open a [GitHub Issue](https://github.com/HANDOFLORDD/rustynotch/issues) with your Windows version and monitor setup.
- **Have a feature idea or UX tweak?** Tell us in [Issues](https://github.com/HANDOFLORDD/rustynotch/issues) — community feedback shapes every release.
- **Want to contribute?** Pull requests for fixes, polish, and new integrations are always welcome!
- **Enjoying RustyNotch?** Drop a **⭐ Star on GitHub** to help more Windows users discover lightweight native Rust apps!

---

## More Pure-Rust Windows Apps (The Rusty Suite)

Replacing gigabytes of bloated Electron &amp; vendor suites with tiny, zero-telemetry GPL-3.0 Rust apps — see all three at [**handoflordd.github.io**](https://handoflordd.github.io/):

| App | What It Replaces | Highlights |
| --- | --- | --- |
| **[LumenRGB](https://github.com/HANDOFLORDD/lumenrgb)** | SignalRGB · Corsair iCUE · Armoury Crate · Synapse | **~2–5 MB tray RAM**, **708+ native USB HID devices** &amp; 4 DDR4/DDR5 RAM families via anti-cheat safe **PawnIO**, 60 FPS Oklab shaders, zero subscriptions |
| **[RustyStreams](https://github.com/HANDOFLORDD/rustystreams)** | Official Stremio Desktop (Electron / WebView2) | Pure Rust + Slint + lazy `libmpv` — **3–4× faster launch (~0.2s)**, **~92% less idle RAM**, zero login wall, 1-click offline Stremio migration &amp; OLED UI |

### License

RustyNotch is licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [`LICENSE`](LICENSE).

- Free to download, inspect, fork, modify, and contribute pull requests.
- Strong copyleft: any modified or redistributed version **must** remain free and open source under GPL-3.0.
