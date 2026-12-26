<div align="center">

<img src="assets/onyx-logo.png" width="136" height="136" alt="Onyx logo" />

# ONYX

### The Native Rust Dynamic Island & Desktop Notch for Windows 11
**Think NotchNook + Boring Notch + EarTrumpet + Dropover — rebuilt from scratch in a ~1.8 MB pure-Rust binary**

[![Release](https://img.shields.io/github/v/release/HANDOFLORDD/onyx?color=10b981&label=Download&style=for-the-badge)](https://github.com/HANDOFLORDD/onyx/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/HANDOFLORDD/onyx/ci.yml?branch=main&label=CI&style=for-the-badge)](https://github.com/HANDOFLORDD/onyx/actions)
[![Downloads](https://img.shields.io/github/downloads/HANDOFLORDD/onyx/total?color=0ea5e9&label=Downloads&style=for-the-badge)](https://github.com/HANDOFLORDD/onyx/releases)
[![Binary Size](https://img.shields.io/badge/Binary%20Size-1.8%20MB-06b6d4?style=for-the-badge)](#onyx-vs-electron-notch-apps)
[![Built with Rust](https://img.shields.io/badge/Pure%20Rust-Direct2D%20360Hz-f97316?style=for-the-badge&logo=rust&logoColor=white)](#building-from-source)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-10b981?style=for-the-badge)](LICENSE)

[![Listed on Rustyard](https://rustyard.store/badge.svg)](https://rustyard.store/apps/onyx/)

[Download Latest Release (v4.4.0)](https://github.com/HANDOFLORDD/onyx/releases/latest) · [Rustyard Store](https://rustyard.store/apps/onyx/) · [Showcase](#three-material-worlds) · [Features](#everything-inside-the-notch) · [Comparison](#onyx-vs-electron-notch-apps) · [FAQ](#faq)

<br />

<img src="assets/screenshots/liquid-glass-focus.png" width="88%" alt="Onyx Liquid Glass — macOS-grade frosted glass Focus Studio running natively in Rust Direct2D on Windows 11" />

<br />

<img src="assets/screenshots/pill-status.png" width="460" alt="Onyx collapsed Dynamic Island pill showing Keep Awake, crisp clock, and 1-click crimson Mic-Muted badge" />

<sub><i>Collapsed OLED Pill — 1-click Keep Awake mug, live clock, and unmistakable crimson Mic-Muted badge</i></sub>

</div>

---

## Three Material Worlds

Every theme in Onyx is a **complete architectural material system** — not just a palette swap — with native support for all **5 accent colors**, **5 shell geometries**, and **3 responsive scales**:

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/obsidian-focus.png" width="100%" alt="Onyx Obsidian OLED — Pure #000000 OLED Focus Studio with daily progress ring and 7-day streak rings" />
      <br />
      <b>Obsidian OLED</b> — True <code>#000000</code> stealth with radial watch rings &amp; pixel shift
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/graphite-system.png" width="100%" alt="Onyx Graphite Velvet — Brushed cockpit telemetry with CPU, Memory, Storage, GPU rings and Quick-Launch Dock" />
      <br />
      <b>Graphite Velvet</b> — Brushed hardware telemetry gauges &amp; customizable quick-launch dock
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/liquid-glass-media.png" width="100%" alt="Onyx Liquid Glass Media Studio — Now Playing, 5-band visualizer, Audio Output Device Switcher, and Studio Volume slider" />
      <br />
      <b>Liquid Glass · Media Studio</b> — Real WinRT GPU frosted backdrop, per-app mixer &amp; 1-click output switcher
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/liquid-glass-settings.png" width="100%" alt="Onyx Style Studio — Live customization for Material Worlds, Accents, Shell Shape, Border Rim, and Notch Size" />
      <br />
      <b>Style Studio</b> — Instant live switching for Material Worlds, 5 accents, shell shapes &amp; notch size
    </td>
  </tr>
</table>

---

## Why Onyx?

Most Dynamic Island / Notch apps on Windows wrap an entire Chromium browser (Electron / WebView2), burning **200–500 MB of RAM**, stuttering at 30–60 FPS, blocking mouse clicks underneath, and tanking FPS in fullscreen games.

**Onyx** is engineered from the ground up in **100% pure Rust** on **Direct2D + DirectComposition + DirectWrite + WASAPI** — zero Electron, zero WebView2, zero Node, zero accounts, and zero telemetry.

Hover the top center of your screen (or press `Ctrl + Alt + O`) to smoothly expand a modular desktop command hub — then watch it melt back into a razor-clean pill that **completely vanishes in fullscreen games at ~0% CPU**.

- **~1.8 MB standalone `.exe`** — no runtimes, no browser engine, no background Electron servers.
- **~15–20 MB private RAM** idle & **true 60–360 Hz VSync spring physics** locked to `DwmFlush`.
- **Gaming Zero-Resource Mode** — automatically hides the window, trims working set, and pauses background pollers the instant you enter any fullscreen or borderless game.
- **Exact Dynamic Hitbox (`SetWindowRgn`)** — clicks around or underneath the collapsed pill pass straight through to your desktop and browser tabs.
- **100% Free & Open Source (`GPL-3.0-or-later`)** — zero paywalls, zero sign-ins, zero tracking, works offline with all settings saved locally in `%APPDATA%\Onyx\config.json`.

---

## Quick Install (10 Seconds)

Grab the latest Windows 10/11 (x64) build from [**GitHub Releases**](https://github.com/HANDOFLORDD/onyx/releases/latest):

1. **Windows Installer (Recommended):** Download **`OnyxSetup-v4.4.0-x64.exe`** → Next → Install.
   - Clean per-user install into `%LOCALAPPDATA%\Programs\Onyx` (**no admin rights required**).
   - Optional *"Start Onyx automatically when Windows starts"* checkbox built in.
2. **Rustyard Store:** Install directly from [**Rustyard**](https://rustyard.store/apps/onyx/) (verified GitHub Actions provenance + VirusTotal scanned).
3. **Portable ZIP:** Download **`Onyx-v4.4.0-win64-portable.zip`** → extract anywhere → double-click **`onyx.exe`**.
4. **Scoop (CLI):**
   ```powershell
   scoop bucket add handoflordd https://github.com/HANDOFLORDD/scoop-bucket
   scoop install handoflordd/onyx
   ```

> **SmartScreen note:** Because Onyx is an independent free open-source release without a paid EV code-signing certificate, Windows SmartScreen may show a one-time *"More info → Run anyway"* prompt on first launch. Every official release is built in GitHub Actions with **GitHub Build Provenance Attestation** and `SHA256SUMS.txt`, or you can compile straight from source in under 30 seconds below.

---

## Onyx vs. Electron / WebView2 Notch Apps

| | **Onyx (v4.4)** | Typical Electron / WebView2 Notch Apps |
| --- | --- | --- |
| **Rendering Engine** | **Pure Rust + Direct2D + DirectComposition** | Chromium / Electron / WebView2 |
| **Binary Size** | **~1.8 MB single `.exe`** | 80 – 250 MB |
| **Idle Memory (Private)** | **~15 – 20 MB** | 200 – 500+ MB |
| **Animation Frame Rate** | **Native 60–360 Hz VSync (`DwmFlush`)** | 30–60 FPS web DOM lag |
| **Gaming Mode** | **Auto-hides completely + trims RAM + 0% GPU** | Stays rendered / steals focus or FPS |
| **Click-Through Hitbox** | **Exact dynamic `SetWindowRgn` region** | Invisible overlay blocks browser tabs |
| **Per-App Audio Mixer** | **Native WASAPI mixer + 1-click output switcher** | Master volume only (or broken) |
| **Global Mic-Mute Pill** | **Crimson muted-mic medallion + 1-click unmute** | None |
| **Focus Studio** | **Tactile scrub ruler + Break mode + 7-day insights** | Basic countdown or none |
| **Live Sports Scores** | **Built-in (Football, NBA, NFL, NHL, MLB — zero API key)** | None |
| **License & Privacy** | **100% Free & Open Source (GPL-3.0), zero telemetry** | Paid / freemium / analytics |

---

## Everything Inside the Notch

Every module can be **toggled on/off** and **drag-reordered** (press and hold any tab header to rearrange your dock!):

- **Media Studio + Per-App WASAPI Mixer & Audio Output Switcher:**
  - Native Windows SMTC + WASAPI audio oracle + Browser UI Automation truth verifier tracks YouTube, Spotify, Brave, Chrome, Edge, VLC, mpv, RustyStreams, and more — with crisp artwork, Arabic/RTL title shaping, live 5-band audio visualizer, smooth seek scrubbing, and multi-session switching.
  - **1-Click Audio Output Selector & Per-App Mixer:** Cycle headphones, speakers, and USB DACs right from the Media deck, or toggle into the per-app mixer to adjust volume and mute Discord, Spotify, browsers, and games individually with real Windows app icons.
- **Global Collapsed-Pill Status Badges:**
  - **Instant Mic-Mute Indicator:** Muting your mic pins a crisp, high-contrast crimson medallion on the right side of the collapsed pill (clickable to unmute immediately) so you never talk into a muted mic on a call.
  - **Keep Awake Indicator:** Toggling Awake pins a crisp golden coffee mug on the left side of the collapsed pill (clickable to turn off).
- **Focus Studio (Deep Work + Break Chronograph):**
  - **Precision Scrub Ruler:** Drag directly across the tick ruler (or scroll the mouse wheel) to dial any Focus (`5m–180m`) or Break (`1m–60m`) session with instant end-time preview (`Ends 10:41 PM`).
  - **Focus & Break Modes:** Dedicated Focus/Break switcher, universal activity tags (`Deep Work`, `Code`, `Study`, `Create`, `Read`, `Write`), live draining notch bar or classic countdown inside the collapsed pill, optional gentle completion chime, and 1-click `+5m` / `Save` / `Reset`.
  - **Daily Goals & 7-Day Insights:** Saves completed sprints locally, tracks daily goal percentage and streaks, and adapts visually to each Material World (vertical glass columns in Liquid Glass, radial watch rings in Obsidian OLED).
- **File Shelf (AirDrop / Dropover-Style Drop Zone):**
  - Drag any file, folder, or screenshot straight onto the notch at the top of your screen. It stays parked in the Shelf while you switch windows — then drag it right back out wherever you want.
- **Live Multi-Sport Scores & Matchday Reminders (Zero API Key):**
  - Follow any team across **Football / Soccer, NBA, NFL, NHL, and MLB** with dark-calibrated HD crests, live score & clock pill, goal/score flash alerts, 5-game form strip, upcoming schedule in your local timezone, and optional **1h / 30m / 15m** pre-match alerts.
- **System Telemetry & Customizable Quick-Launch Dock:**
  - Live CPU load, RAM usage, Storage usage, GPU temperature/VRAM (`nvidia-smi` / DXGI), and real-time network sparkline.
  - **Customizable Quick-Launch Slots:** Pin **any `.exe` or `.lnk` on your PC** (Files, Terminal, Discord, Spotify, VS Code, etc.) with automatic Windows icon extraction, alongside 1-click **Mic Mute**, **Keep Awake**, and **Screen Snip** (`Win + Shift + S`).
- **Clipboard Vault & Quick Notes:**
  - Automatic local clipboard history with 1-click copy & pin, plus lightweight scratchpad notes.
- **Style Studio (`Themes & Style`):**
  - **3 Architectural Material Worlds:** **Obsidian OLED** (`#000000` true black + OLED pixel shift), **Liquid Glass** (true GPU `HostBackdropBrush` frosted blur + skylight refraction), and **Graphite Velvet** (brushed cockpit hardware).
  - **5 Accent Colors** (*Silver, Emerald, Ice, Amber, Crimson*) that natively adapt across all 3 material worlds, **5 Shell Shapes** (*Fluid Pill, Soft Round, Sharp Arch, Bezel Notch, Split Island*), **3 Scales** (*Compact, Standard, Spacious*), and **7 Idle Pill Modes**.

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
| Expand / collapse notch | **Hover top-center edge** or press **`Ctrl + Alt + O`** |
| Instant mute toggle | **Middle-click** the collapsed pill |
| Quick settings & theme menu | **Right-click** the collapsed pill or tray icon |
| Toggle Mic Mute / Awake from pill | **Click** the crimson Mic-Muted badge or amber Awake mug directly on the collapsed pill |
| Reorder tabs | **Press, hold & drag** any tab label left or right |
| Dial Focus timer duration | **Drag across the ruler** or **scroll the mouse wheel** |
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
Never. Zero telemetry, zero analytics, zero login. All core features work completely offline, and the only optional outbound requests Onyx ever makes are read-only JSON/crest fetches to ESPN's public endpoints when you have the <b>Sport</b> tab enabled. All settings, focus history, and clipboard vault data stay 100% local under <code>%APPDATA%\Onyx\</code>.
</details>

<details>
<summary><b>Why did Windows SmartScreen warn me on the installer?</b></summary>
<br />
Onyx is a free community open-source project without a paid Authenticode certificate. Every official release is built directly by GitHub Actions with verifiable Build Provenance Attestation and <code>SHA256SUMS.txt</code>, and you can inspect every line of Rust source code and build the exact binary yourself in under 30 seconds.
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
