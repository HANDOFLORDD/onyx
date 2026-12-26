# Changelog

All notable changes to **Onyx** are documented here.

## [4.4.0] — 2026-12-26

### Three Distinct Material Worlds & Visual Craft Overhaul
- **Liquid Glass:** Complete macOS-grade optical frosted glass architecture backed by WinRT `HostBackdropBrush`, GPU-clipped internal skylight refraction (`fill_radial_rr`), flush crystal meniscus rim, and deep sapphire glass calibration that stays crisp over dark application titlebars.
- **Obsidian OLED:** True `#000000` OLED stealth redesign with radial Focus daily/7-day watch rings and ultra-clean hairline borders.
- **Graphite Velvet:** Brushed cockpit hardware shell with 4 live telemetry gauge cards (`CPU`, `MEMORY`, `STORAGE`, `GPU`) and an integrated bottom quick-launch & utility dock.
- **Unified Native Accents:** All 5 accents (*Silver, Emerald, Ice, Amber, Crimson*) natively harmonize across all 3 material worlds.

### Collapsed Pill, Focus Studio & Media Upgrades
- **Crisp Collapsed Pill Status Badges:** Upgraded the global **Mic-Muted** crimson medallion (with SF-Symbols-grade diagonal slash cutout) and **Keep Awake** amber coffee mug for razor-sharp 96 DPI legibility, automatic pill width expansion when active, and 1-click toggle directly on the collapsed pill.
- **Focus Studio Rework:** Replaced the legacy dial with a precision scrub ruler, live end-time readout, daily goals, streaks, optional draining notch bar mode, completion chime, and theme-native 7-day Insights.
- **Redesigned Media Audio Output Switcher:** 1-click WASAPI output device selector paired with a dedicated Studio Volume card and per-app audio mixer.
- **Expanded Floating Shadow & Region Fix:** Refined `SetWindowRgn` margins so floating expanded shells preserve full rounded corners and drop shadows without clipping, while collapsed pills keep tight click-through boundaries.
- **Headless Direct2D Snapshot Renderer (`--snapshot`):** Built-in offscreen GPU preview generator for deterministic 1×/2× HiDPI visual testing.

## [4.3.2] — 2026-12-24

- **Browser Media Truth Verifier:** Defeats Chromium/Brave + YouTube inline hover-preview and multi-tab SMTC poisoning via Windows UI Automation (`IUIAutomation`), automatically rejecting fake hovered titles/thumbnails/LIVE badges and recovering the true YouTube channel & crisp 16:9 thumbnail via keyless `oEmbed`.
- **Media UI Fix:** Dynamically measures `LIVE STREAM` label width so live badges never clip on narrower notch widths.
- **Security & Supply-Chain Hardening (Rustyard Review):**
  - Strictly allowlists HTTPS `*.espncdn.com` / `*.espn.com` hosts for team crest downloads in `src/sport.rs` and `www.youtube.com` / `i.ytimg.com` in `src/browser_truth.rs`.
  - Adds `--help` and `--version` CLI flags that print and exit immediately without spawning threads, windows, or network calls.
  - Pins all GitHub Actions in CI & Release workflows to full commit SHAs and removes unpinned `choco` installs.

## [4.3.1] — 2026-12-24

- **Verified GitHub Actions Releases:** Automated Windows x64 builds, Inno Setup packaging, `SHA256SUMS.txt`, and GitHub Build Provenance Attestation (`actions/attest-build-provenance`) directly from source.

## [4.3.0] — 2026-12-24

### Focus Studio Overhaul
- **Interactive Chronograph Wheel:** Upgraded to a razor-sharp 96-segment GPU arc with 24 radial bezel ticks, soft ambient glow halo, recessed inner watch face, and a glowing specular indicator orb you can **grab and drag directly** around the dial to set your session duration.
- **Built-in Break Mode:** Added dedicated **Focus** (`25m / 45m / 60m / 90m`) and **Break** (`5m / 10m / 15m / 20m`) modes with independent duration memory, amber break tinting in the collapsed pill, and a 1-click **`5m Break`** prompt when a Focus sprint finishes.
- **Universal Activity Tags:** Replaced niche defaults with clean universal tags (`Deep Work`, `Code`, `Study`, `Create`, `Read`, `Write`) inside a refined tag selector pill.
- **Cleaner Typography & Controls:** Auto-fitted `MM:SS` / `H:MM:SS` center display with live status readout (`READY`, `FOCUSING`, `BREAK`, `PAUSED`, `COMPLETE`, `DRAG DIAL`), symmetrical flanking `−` / `+` steppers, and contextual bottom actions.
- **Focus Activity & Hoverable 7-Day Insights:** Redesigned Today & Yesterday cards with human-readable totals (`1h 25m`), session breakdowns, streak indicator, and an interactive 7-day bar chart that displays exact day totals as you hover each bar.

## [4.2.0] — 2026-12-24

- **Customizable System Quick-Launch Dock:** Pin any `.exe` or `.lnk` into 4 quick-launch slots with automatic Windows icon extraction, alongside Mic Mute, Keep Awake, and Screen Snip.
- **Keyless Multi-Sport Live Scores:** Expanded from football to **Football / Soccer, NBA, NFL, NHL, and MLB** via ESPN's free public endpoints with 40 presets and live cross-sport team search.
- **First Public Open-Source Release (GPL-3.0-or-later):** Per-user Windows installer (`OnyxSetup`) and portable ZIP build.
