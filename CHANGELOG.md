# Changelog

All notable changes to **Onyx** are documented here.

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
