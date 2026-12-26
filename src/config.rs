use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ThemeId {
    /// Unified Velvet Frosted Dark surface (default — soft dark acrylic over live GPU backdrop)
    #[serde(alias = "LiquidGlass", alias = "GraphiteVelvet")]
    Velvet,
    /// Pure `#000000` OLED Black surface (same unified Velvet design language, true-black shell for OLEDs)
    #[serde(alias = "ObsidianOled", alias = "TitaniumCeramic")]
    Oled,
}

impl ThemeId {
    pub const ALL: [ThemeId; 2] = [ThemeId::Velvet, ThemeId::Oled];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Velvet => "Velvet Glass",
            ThemeId::Oled => "Pure OLED",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            ThemeId::Velvet => "Frosted Dark Acrylic",
            ThemeId::Oled => "True #000000 Stealth",
        }
    }

    #[allow(dead_code)]
    pub fn is_oled(self) -> bool {
        matches!(self, ThemeId::Oled)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CornerStyle {
    Pill,
    Rounded,
    Architectural,
    BezelMerge,
    SplitDual,
}

impl CornerStyle {
    #[allow(dead_code)]
    pub const ALL: [CornerStyle; 5] = [
        CornerStyle::Pill,
        CornerStyle::Rounded,
        CornerStyle::Architectural,
        CornerStyle::BezelMerge,
        CornerStyle::SplitDual,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::Pill => Self::Rounded,
            Self::Rounded => Self::Architectural,
            Self::Architectural => Self::BezelMerge,
            Self::BezelMerge => Self::SplitDual,
            Self::SplitDual => Self::Pill,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Pill => "Fluid Pill",
            Self::Rounded => "Soft Round",
            Self::Architectural => "Sharp Arch",
            Self::BezelMerge => "Bezel Notch",
            Self::SplitDual => "Split Island",
        }
    }

    pub fn is_bezel_merged(self) -> bool {
        matches!(self, Self::BezelMerge)
    }

    pub fn is_split_dual(self) -> bool {
        matches!(self, Self::SplitDual)
    }

    pub fn expanded_radius(self) -> f32 {
        match self {
            Self::Pill | Self::SplitDual => 24.0,
            Self::Rounded => 18.0,
            Self::Architectural => 12.0,
            Self::BezelMerge => 22.0,
        }
    }

    pub fn collapsed_radius(self, height: f32) -> f32 {
        match self {
            Self::Pill | Self::SplitDual => height * 0.5,
            Self::Rounded => (height * 0.38).min(13.0),
            Self::Architectural => 7.0,
            Self::BezelMerge => (height * 0.48).min(14.0),
        }
    }
}

/// Shared concave bezel-ear radius formula used identically across Win32 `SetWindowRgn`,
/// WinRT GPU `CompositionPathGeometry` blur clipping, and Direct2D vector silhouette rendering.
pub fn bezel_ear_radius(h: f32, expand_t: f32) -> f32 {
    let t = expand_t.clamp(0.0, 1.0);
    let raw = (9.0 + 5.0 * t).min(h * 0.42);
    if h >= 14.0 {
        raw.max(5.0)
    } else {
        raw.max(2.5)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum SplitWingMode {
    #[default]
    SmartAuto,
    Media,
    Focus,
    MicAudio,
    System,
    Sport,
}

impl SplitWingMode {
    pub fn next(self) -> Self {
        match self {
            Self::SmartAuto => Self::Media,
            Self::Media => Self::Focus,
            Self::Focus => Self::MicAudio,
            Self::MicAudio => Self::System,
            Self::System => Self::Sport,
            Self::Sport => Self::SmartAuto,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::SmartAuto => Self::Sport,
            Self::Media => Self::SmartAuto,
            Self::Focus => Self::Media,
            Self::MicAudio => Self::Focus,
            Self::System => Self::MicAudio,
            Self::Sport => Self::System,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::SmartAuto => "Smart Auto",
            Self::Media => "Media Deck",
            Self::Focus => "Focus Ring",
            Self::MicAudio => "Mic & Audio",
            Self::System => "System Pulse",
            Self::Sport => "Matchday",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CardStyle {
    Rounded,
    Soft,
    Sharp,
}

impl CardStyle {
    pub fn next(self) -> Self {
        match self {
            Self::Rounded => Self::Soft,
            Self::Soft => Self::Sharp,
            Self::Sharp => Self::Rounded,
        }
    }
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Rounded => "Rounded",
            Self::Soft => "Soft Square",
            Self::Sharp => "Crisp Square",
        }
    }
    #[allow(dead_code)]
    pub fn radius(self) -> f32 {
        match self {
            Self::Rounded => 13.0,
            Self::Soft => 10.0,
            Self::Sharp => 6.0,
        }
    }

    #[allow(dead_code)]
    pub fn control_radius(self, height: f32) -> f32 {
        match self {
            Self::Rounded => (height * 0.5).min(14.0),
            Self::Soft => 7.0_f32.min(height * 0.36),
            Self::Sharp => 4.5_f32.min(height * 0.32),
        }
    }

    #[allow(dead_code)]
    pub fn tile_radius(self) -> f32 {
        match self {
            Self::Rounded => 11.0,
            Self::Soft => 8.0,
            Self::Sharp => 5.0,
        }
    }

    #[allow(dead_code)]
    pub fn art_radius(self) -> f32 {
        match self {
            Self::Rounded => 10.0,
            Self::Soft => 7.0,
            Self::Sharp => 4.5,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum NotchScale {
    Compact,
    Standard,
    Wide,
}

impl NotchScale {
    pub fn next(self) -> Self {
        match self {
            Self::Compact => Self::Standard,
            Self::Standard => Self::Wide,
            Self::Wide => Self::Compact,
        }
    }
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Standard => "Standard",
            Self::Wide => "Spacious",
        }
    }
    #[allow(dead_code)]
    pub fn density_subtitle(self) -> &'static str {
        match self {
            Self::Compact => "Glance",
            Self::Standard => "Balanced",
            Self::Wide => "Command",
        }
    }
    pub fn expanded_size(self) -> (f32, f32) {
        match self {
            Self::Compact => (476.0, 240.0),
            Self::Standard => (552.0, 278.0),
            Self::Wide => (652.0, 328.0),
        }
    }
    pub fn ui_scale(self) -> f32 {
        match self {
            Self::Compact => 0.92,
            Self::Standard => 1.00,
            Self::Wide => 1.03,
        }
    }
    pub fn idle_width_factor(self) -> f32 {
        match self {
            Self::Compact => 0.90,
            Self::Standard => 1.00,
            Self::Wide => 1.18,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum AccentId {
    Cyan,
    IceBlue,
    Emerald,
    #[serde(alias = "RoyalGold")]
    Amber,
    Crimson,
    Silver,
}

impl AccentId {
    pub const ALL: [AccentId; 6] = [
        AccentId::Cyan,
        AccentId::IceBlue,
        AccentId::Emerald,
        AccentId::Amber,
        AccentId::Crimson,
        AccentId::Silver,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AccentId::Cyan => "Cyan",
            AccentId::IceBlue => "Ice",
            AccentId::Emerald => "Emerald",
            AccentId::Amber => "Amber",
            AccentId::Crimson => "Crimson",
            AccentId::Silver => "Silver",
        }
    }

    #[allow(dead_code)]
    pub fn rgb(self) -> (f32, f32, f32) {
        match self {
            AccentId::Cyan => (0.12, 0.90, 0.94),
            AccentId::IceBlue => (0.28, 0.68, 0.99),
            AccentId::Emerald => (0.16, 0.84, 0.56),
            AccentId::Amber => (0.97, 0.62, 0.16),
            AccentId::Crimson => (0.93, 0.24, 0.31),
            AccentId::Silver => (0.91, 0.93, 0.96),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum IdleStyle {
    Smart,
    Matchday,
    NowPlaying,
    ClockDate,
    ClockOnly,
    SystemPulse,
    MinimalBar,
}

impl IdleStyle {
    pub fn next(self) -> Self {
        match self {
            Self::Smart => Self::Matchday,
            Self::Matchday => Self::NowPlaying,
            Self::NowPlaying => Self::ClockDate,
            Self::ClockDate => Self::ClockOnly,
            Self::ClockOnly => Self::SystemPulse,
            Self::SystemPulse => Self::MinimalBar,
            Self::MinimalBar => Self::Smart,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Smart => "Smart Auto",
            Self::Matchday => "Matchday Score",
            Self::NowPlaying => "Media Focus",
            Self::ClockDate => "Clock & Date",
            Self::ClockOnly => "Clock Only",
            Self::SystemPulse => "System Pulse",
            Self::MinimalBar => "Stealth Line",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum TabId {
    Media,
    Controls,
    Focus,
    System,
    Shelf,
    Clipboard,
    Notes,
    Sport,
    Settings,
}

impl TabId {
    pub const FEATURE_TABS: [TabId; 8] = [
        TabId::Media,
        TabId::Controls,
        TabId::Focus,
        TabId::System,
        TabId::Shelf,
        TabId::Clipboard,
        TabId::Notes,
        TabId::Sport,
    ];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            TabId::Media => "Media",
            TabId::Controls => "Controls",
            TabId::Focus => "Focus",
            TabId::System => "System",
            TabId::Shelf => "Shelf",
            TabId::Clipboard => "Clips",
            TabId::Notes => "To-Do",
            TabId::Sport => "Sport",
            TabId::Settings => "Settings",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct QuickAppSlot {
    pub name: String,
    pub path: String,
}

impl QuickAppSlot {
    pub fn is_empty(&self) -> bool {
        self.path.trim().is_empty()
    }
}

pub const QUICK_APP_SLOTS: usize = 6;

fn default_quick_apps() -> Vec<QuickAppSlot> {
    let terminal_path = std::env::var_os("LOCALAPPDATA")
        .map(|l| {
            let wt = PathBuf::from(l)
                .join("Microsoft")
                .join("WindowsApps")
                .join("wt.exe");
            if wt.exists() {
                wt.to_string_lossy().into_owned()
            } else {
                r"C:\Windows\System32\cmd.exe".to_string()
            }
        })
        .unwrap_or_else(|| r"C:\Windows\System32\cmd.exe".to_string());

    vec![
        QuickAppSlot {
            name: "Files".to_string(),
            path: r"C:\Windows\explorer.exe".to_string(),
        },
        QuickAppSlot {
            name: "Terminal".to_string(),
            path: terminal_path,
        },
        QuickAppSlot::default(),
        QuickAppSlot::default(),
        QuickAppSlot::default(),
        QuickAppSlot::default(),
    ]
}

fn default_sport_slug() -> String {
    "soccer".to_string()
}

fn default_sport_league() -> String {
    "all".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct OnyxConfig {
    pub theme: ThemeId,
    pub corner_style: CornerStyle,
    pub card_style: CardStyle,
    pub scale: NotchScale,
    pub accent: AccentId,
    pub border_level: u8, // 0=Off, 1=Subtle, 2=Crisp
    pub idle_style: IdleStyle,
    #[serde(default)]
    pub split_wing_mode: SplitWingMode,
    pub use_24h_clock: bool,
    pub show_clock_seconds: bool,
    pub top_margin_px: i32,

    // Modular feature tab toggles + user-customizable tab order
    pub tab_media: bool,
    #[serde(default = "default_true")]
    pub tab_controls: bool,
    pub tab_shelf: bool,
    pub tab_focus: bool,
    pub tab_sport: bool,
    pub tab_system: bool,
    pub tab_clipboard: bool,
    pub tab_notes: bool,
    #[serde(default = "default_tab_order")]
    pub tab_order: Vec<TabId>,

    // Behavior toggles
    pub gaming_zero_mode: bool,
    pub volume_osd: bool,
    pub show_live_score_pill: bool,
    pub show_matchday_countdown_pill: bool,
    pub oled_pixel_shift: bool,
    #[serde(default = "default_true")]
    pub show_lyrics: bool,
    #[serde(default)]
    pub sync_windows_accent: bool,

    // Sport (Multi-Sport: Football, NBA, NFL, NHL, MLB) settings
    pub sport_configured: bool,
    #[serde(default = "default_sport_slug")]
    pub sport_slug: String,
    #[serde(default = "default_sport_league")]
    pub sport_league: String,
    pub sport_team_id: String,
    pub sport_team_name: String,
    pub sport_remind_60m: bool,
    pub sport_remind_30m: bool,
    pub sport_remind_15m: bool,

    // System tab customizable quick-launch app slots (4 slots)
    #[serde(default = "default_quick_apps")]
    pub quick_apps: Vec<QuickAppSlot>,

    // Focus Studio settings
    #[serde(default = "default_focus_daily_goal_mins")]
    pub focus_daily_goal_mins: u32,
    #[serde(default = "default_true")]
    pub focus_pill_liquid_bar: bool, // true = draining color notch bar; false = numeric countdown
    #[serde(default = "default_true")]
    pub focus_chime_enabled: bool,

    // Strictly local, zero-telemetry GitHub Star reminder state
    #[serde(default)]
    pub star_prompt_starred: bool,
    #[serde(default)]
    pub star_prompt_next_at_unix: u64,
}

fn default_focus_daily_goal_mins() -> u32 {
    120
}

fn default_true() -> bool {
    true
}

fn default_tab_order() -> Vec<TabId> {
    TabId::FEATURE_TABS.to_vec()
}

impl Default for OnyxConfig {
    fn default() -> Self {
        Self {
            theme: ThemeId::Velvet,
            corner_style: CornerStyle::SplitDual,
            card_style: CardStyle::Rounded,
            scale: NotchScale::Standard,
            accent: AccentId::Cyan,
            border_level: 0,
            idle_style: IdleStyle::Smart,
            split_wing_mode: SplitWingMode::SmartAuto,
            use_24h_clock: false,
            show_clock_seconds: false,
            top_margin_px: 6,

            tab_media: true,
            tab_controls: true,
            tab_shelf: true,
            tab_focus: true,
            tab_sport: true,
            tab_system: true,
            tab_clipboard: true,
            tab_notes: true,
            tab_order: default_tab_order(),

            gaming_zero_mode: true,
            volume_osd: true,
            show_live_score_pill: true,
            show_matchday_countdown_pill: true,
            oled_pixel_shift: true,
            show_lyrics: true,
            sync_windows_accent: false,

            sport_configured: false,
            sport_slug: default_sport_slug(),
            sport_league: default_sport_league(),
            sport_team_id: String::new(),
            sport_team_name: String::new(),
            sport_remind_60m: true,
            sport_remind_30m: true,
            sport_remind_15m: true,

            quick_apps: default_quick_apps(),
            focus_daily_goal_mins: default_focus_daily_goal_mins(),
            focus_pill_liquid_bar: true,
            focus_chime_enabled: true,
            star_prompt_starred: false,
            star_prompt_next_at_unix: 0,
        }
    }
}

/// Returns current Unix timestamp in whole seconds (0 if system clock predates epoch).
pub fn current_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Computes the next eligible Unix timestamp for the GitHub Star reminder, randomized
/// uniformly between 4 hours (`14_400s`) and 5 hours (`18_000s`) from `now_unix`.
pub fn next_star_prompt_unix(now_unix: u64, entropy_seed: u64) -> u64 {
    const MIN_COOLDOWN_SECS: u64 = 4 * 3600;
    const SPAN_SECS: u64 = 3600 + 1; // 14_400..=18_000 inclusive
    // SplitMix64 mixing so consecutive timestamps/PIDs spread uniformly across the hour
    let mut z = entropy_seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    now_unix.saturating_add(MIN_COOLDOWN_SECS + (z % SPAN_SECS))
}

/// Returns true only when the user has not starred yet, at least 60 seconds of calm active
/// non-gaming usage have elapsed in the current cycle, and any 4–5h wall-clock cooldown has passed.
pub fn is_star_prompt_due(
    starred: bool,
    next_at_unix: u64,
    now_unix: u64,
    active_cycle_secs: f32,
) -> bool {
    if starred || active_cycle_secs < 60.0 {
        return false;
    }
    next_at_unix == 0 || now_unix >= next_at_unix
}

impl OnyxConfig {
    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("RustyNotch");
        let legacy = base.join("Onyx");
        if !dir.join("config.json").exists() && legacy.join("config.json").exists() {
            let _ = fs::create_dir_all(&dir);
            for fname in ["config.json", "vault.json", "focus_stats.json"] {
                let src = legacy.join(fname);
                let dst = dir.join(fname);
                if src.exists() && !dst.exists() {
                    let _ = fs::copy(&src, &dst);
                }
            }
            let legacy_logos = legacy.join("cache").join("logos_v2");
            let new_logos = dir.join("cache").join("logos_v2");
            if legacy_logos.is_dir() && fs::create_dir_all(&new_logos).is_ok() {
                if let Ok(rd) = fs::read_dir(&legacy_logos) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            if let Some(name) = p.file_name() {
                                let dst = new_logos.join(name);
                                if !dst.exists() {
                                    let _ = fs::copy(&p, &dst);
                                }
                            }
                        }
                    }
                }
            }
        }
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            let clean = raw.trim_start_matches('\u{feff}');
            if let Ok(mut cfg) = serde_json::from_str::<OnyxConfig>(clean) {
                // Auto-migrate broken legacy ESPN preset IDs if stored
                if cfg.sport_team_id == "928" {
                    cfg.sport_team_id = "817".to_string();
                } else if cfg.sport_team_id == "930" {
                    cfg.sport_team_id = "2276".to_string();
                }
                if cfg.sport_slug.trim().is_empty() {
                    cfg.sport_slug = default_sport_slug();
                }
                if cfg.sport_league.trim().is_empty() {
                    cfg.sport_league = default_sport_league();
                }
                // Place new Controls tab right after Media for upgraded v4 configs
                if !cfg.tab_order.contains(&TabId::Controls) {
                    let pos = cfg
                        .tab_order
                        .iter()
                        .position(|&t| t == TabId::Media)
                        .map(|i| i + 1)
                        .unwrap_or(0);
                    cfg.tab_order.insert(pos.min(cfg.tab_order.len()), TabId::Controls);
                }
                cfg.normalize_quick_apps();
                cfg.normalize_tab_order();
                return cfg;
            }
        }
        let def = Self::default();
        def.save();
        def
    }

    pub fn save(&self) {
        let path = Self::config_path();
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn effective_top_margin_px(&self) -> i32 {
        if self.corner_style.is_bezel_merged() {
            0
        } else {
            self.top_margin_px.clamp(0, 16)
        }
    }

    pub fn cycle_top_margin(&mut self) {
        self.top_margin_px = match self.top_margin_px {
            0..=1 => 4,
            2..=4 => 6,
            5..=7 => 10,
            _ => 0,
        };
    }

    pub fn top_margin_label(&self) -> &'static str {
        if self.corner_style.is_bezel_merged() {
            return "Flush 0px";
        }
        match self.top_margin_px {
            0 => "Flush 0px",
            1..=4 => "Tight 4px",
            5..=7 => "Float 6px",
            _ => "Airy 10px",
        }
    }

    pub fn cycle_focus_daily_goal(&mut self) {
        self.focus_daily_goal_mins = match self.focus_daily_goal_mins {
            0..=59 => 60,
            60..=89 => 90,
            90..=119 => 120,
            120..=179 => 180,
            180..=239 => 240,
            _ => 60,
        };
    }

    pub fn normalize_quick_apps(&mut self) {
        if self.quick_apps.len() > QUICK_APP_SLOTS {
            self.quick_apps.truncate(QUICK_APP_SLOTS);
        }
        while self.quick_apps.len() < QUICK_APP_SLOTS {
            self.quick_apps.push(QuickAppSlot::default());
        }
    }

    pub fn normalize_tab_order(&mut self) {
        let mut clean = Vec::with_capacity(TabId::FEATURE_TABS.len());
        for &t in &self.tab_order {
            if t != TabId::Settings && !clean.contains(&t) {
                clean.push(t);
            }
        }
        for &t in &TabId::FEATURE_TABS {
            if !clean.contains(&t) {
                clean.push(t);
            }
        }
        self.tab_order = clean;
    }

    pub fn reset_tab_order(&mut self) {
        self.tab_order = default_tab_order();
    }

    /// Moves `drag_tab` to `target_enabled_idx` among currently enabled tabs,
    /// preserving disabled tabs' relative positions cleanly. Returns `true` if order changed.
    pub fn move_enabled_tab(&mut self, drag_tab: TabId, target_enabled_idx: usize) -> bool {
        self.normalize_tab_order();
        let enabled = self.enabled_feature_tabs();
        let Some(cur_idx) = enabled.iter().position(|&t| t == drag_tab) else {
            return false;
        };
        let target_idx = target_enabled_idx.min(enabled.len().saturating_sub(1));
        if cur_idx == target_idx {
            return false;
        }
        let target_tab = enabled[target_idx];
        let Some(from_pos) = self.tab_order.iter().position(|&t| t == drag_tab) else {
            return false;
        };
        self.tab_order.remove(from_pos);
        let Some(anchor_pos) = self.tab_order.iter().position(|&t| t == target_tab) else {
            self.tab_order.push(drag_tab);
            return true;
        };
        let insert_pos = if cur_idx < target_idx {
            anchor_pos + 1
        } else {
            anchor_pos
        };
        self.tab_order.insert(insert_pos.min(self.tab_order.len()), drag_tab);
        true
    }

    pub fn enabled_feature_tabs(&self) -> Vec<TabId> {
        let mut out = Vec::with_capacity(7);
        for &t in &self.tab_order {
            if t != TabId::Settings && self.is_tab_enabled(t) && !out.contains(&t) {
                out.push(t);
            }
        }
        for &t in &TabId::FEATURE_TABS {
            if self.is_tab_enabled(t) && !out.contains(&t) {
                out.push(t);
            }
        }
        if out.is_empty() {
            out.push(TabId::Media);
        }
        out
    }

    pub fn is_tab_enabled(&self, tab: TabId) -> bool {
        match tab {
            TabId::Media => self.tab_media,
            TabId::Controls => self.tab_controls,
            TabId::Shelf => self.tab_shelf,
            TabId::Focus => self.tab_focus,
            TabId::Sport => self.tab_sport,
            TabId::System => self.tab_system,
            TabId::Clipboard => self.tab_clipboard,
            TabId::Notes => self.tab_notes,
            TabId::Settings => true,
        }
    }

    pub fn toggle_tab(&mut self, tab: TabId) {
        let count = self.enabled_feature_tabs().len();
        if count <= 1 && self.is_tab_enabled(tab) {
            return;
        }
        match tab {
            TabId::Media => self.tab_media = !self.tab_media,
            TabId::Controls => self.tab_controls = !self.tab_controls,
            TabId::Shelf => self.tab_shelf = !self.tab_shelf,
            TabId::Focus => self.tab_focus = !self.tab_focus,
            TabId::Sport => self.tab_sport = !self.tab_sport,
            TabId::System => self.tab_system = !self.tab_system,
            TabId::Clipboard => self.tab_clipboard = !self.tab_clipboard,
            TabId::Notes => self.tab_notes = !self.tab_notes,
            TabId::Settings => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_star_prompt_due, next_star_prompt_unix};

    #[test]
    fn star_prompt_first_run_waits_60s_then_repeats_every_4_to_5_hours() {
        let t0 = 1_800_000_000u64;
        // First run ever: wait 60s of active non-gaming use
        assert!(!is_star_prompt_due(false, 0, t0, 59.5));
        assert!(is_star_prompt_due(false, 0, t0, 60.0));

        // Next schedule must always fall within [4h, 5h] and vary across seeds
        let mut distinct = std::collections::HashSet::new();
        for seed in 0..40u64 {
            let next = next_star_prompt_unix(t0, seed);
            let delta = next - t0;
            assert!((14_400..=18_000).contains(&delta), "delta out of 4-5h range: {delta}");
            distinct.insert(delta);
        }
        assert!(distinct.len() > 20, "cooldown should randomize across 4-5h window");

        // After showing: persists across app restart (e.g. 2h later) -> stays quiet!
        let next = next_star_prompt_unix(t0, 42);
        assert!(!is_star_prompt_due(false, next, t0 + 7200, 300.0));

        // After PC reboot 6h later: waits 60s calm warmup, then eligible
        assert!(!is_star_prompt_due(false, next, t0 + 21_600, 25.0));
        assert!(is_star_prompt_due(false, next, t0 + 21_600, 60.0));

        // Once user clicks Star on GitHub: never prompts again!
        assert!(!is_star_prompt_due(true, 0, t0 + 99_999, 600.0));
        assert!(!is_star_prompt_due(true, next, t0 + 99_999, 600.0));
    }
}
