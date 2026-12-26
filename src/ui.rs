use crate::audio::AudioEngine;
use crate::compositor::{align_center, align_left, align_right, DrawCanvas, FontSet};
use crate::config::{
    bezel_ear_radius, AccentId, CardStyle, CornerStyle, IdleStyle, NotchScale, OnyxConfig,
    SplitWingMode, TabId, ThemeId,
};
use crate::focus::FocusEngine;
use crate::media::MediaSnapshot;
use crate::shelf::ShelfItem;
use crate::sport::{sport_logo_key, SportSnapshot, CLUB_PRESETS};
use crate::system::{dock_slot_icon_key, SystemSnapshot};
use crate::theme::{Rgba, ThemeMaterial, ThemePalette};
use crate::vault::VaultEngine;
use chrono::Local;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(self, px: f32, py: f32) -> bool {
        self.w > 0.0
            && self.h > 0.0
            && px >= self.x
            && px <= self.x + self.w
            && py >= self.y
            && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum UiAction {
    ExpandToTab(TabId),
    SelectTab(TabId),
    TogglePin,
    ToggleSettings,
    // Media & Studio Per-App Audio Mixer
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    MediaCycleSession,
    MediaTogglePin,
    MediaUnmuteApp,
    MediaSeekBar,
    MediaToggleMixer,
    AudioToggleMute,
    AudioVolumeDial,
    AudioVolumeSlider,
    AudioCycleOutput,
    AudioAppToggleMute(usize),
    AudioAppVolumeSlider(usize),
    // Shelf
    ShelfDragAll,
    ShelfCopyAll,
    ShelfClearAll,
    ShelfItemDrag(usize),
    ShelfItemRemove(usize),
    // Focus
    FocusPreset(u32),
    FocusAdjust(i32),
    FocusCycleTag,
    FocusSelectTag(usize),
    FocusToggleMode,
    FocusSetMode(bool),
    FocusTogglePillStyle,
    FocusToggleChime,
    FocusExtend(u32),
    FocusCycleGoal,
    FocusClearDaySelection,
    FocusStartBreak,
    FocusStartFresh,
    FocusWheelDrag,
    FocusToggle,
    FocusReset,
    FocusLogEarly,
    FocusDayBar(u8),
    // Sport
    SportOpenPicker,
    SportClosePicker,
    SportFocusSearch,
    SportClearSearch,
    SportSetFilter(u8),
    SportSelectClub(usize),
    SportSelectSearch(usize),
    SportRefresh,
    SportToggleRemind(u8), // 60, 30, 15
    SportDismissReminder,
    // System
    QuickAppLaunch(usize),
    QuickAppPick(usize),
    QuickAppClear(usize),
    QuickMicMute,
    QuickCaffeine,
    QuickSnip,
    // Clips & Notes
    ClipCopy(usize),
    ClipPin(usize),
    ClipDelete(usize),
    ClipClear,
    NoteAddFromClip,
    NoteToggleDone(usize),
    NoteCopy(usize),
    NoteDelete(usize),
    NoteClearDone,
    // Settings Studio
    SettingsSubPage(u8), // 0=Style, 1=Idle Pill, 2=Modules, 3=Behavior
    SetTheme(ThemeId),
    SetAccent(AccentId),
    CycleCornerStyle,
    CycleSplitWingMode,
    CycleCardStyle,
    CycleScale,
    SetScale(NotchScale),
    CycleBorder,
    CycleTopMargin,
    ToggleFeatureTab(TabId),
    ResetTabOrder,
    ToggleGamingZero,
    CycleIdleStyle,
    ToggleVolumeOsd,
    ToggleLiveScorePill,
    ToggleMatchdayCountdownPill,
    Toggle24hClock,
    ToggleClockSeconds,
    ToggleOledShift,
}

#[derive(Clone, Copy, Debug)]
pub struct HitTarget {
    pub rect: Rect,
    pub action: UiAction,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotchVisualMode {
    Idle,
    MediaCompact,
    LiveMatchCompact,
    MatchdayCompact,
    GoalFlash,
    VolumeOsd,
    MatchReminder,
    DropZone,
    Expanded,
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct UiFrameInput<'a> {
    pub canvas_w: f32,
    pub notch_x: f32,
    pub notch_y: f32,
    pub notch_w: f32,
    pub notch_h: f32,
    pub radius: f32,
    pub expand_t: f32,
    pub split_wing_rect: Option<Rect>,
    pub split_vis: f32,
    pub size_morphing: bool,
    pub tab_ind_x: f32,
    pub tab_ind_w: f32,
    pub tab_slide_t: f32,
    pub tab_slide_dir: f32,
    pub mode: NotchVisualMode,
    pub active_tab: TabId,
    pub media_mixer_open: bool,
    pub mixer_scroll: usize,
    pub settings_page: u8,
    pub sport_picker_open: bool,
    pub sport_league_filter: u8,
    pub sport_search_active: bool,
    pub sport_search_query: &'a str,
    pub pinned: bool,
    pub hover_pos: Option<(f32, f32)>,
    pub dragging_tab: Option<(TabId, f32)>,
    pub dragging_vol_active: bool,
    pub dragging_seek_active: bool,
    pub dragging_focus_wheel: bool,
    pub focus_wheel_frac: f32,
    pub focus_pulse: f32,
    pub focus_finish_wave: Option<f32>,
    pub focus_selected_day: Option<usize>,
    pub dragging_app_vol_key: Option<&'a str>,
    pub cfg: &'a OnyxConfig,
    pub pal: &'a ThemePalette,
    pub media: &'a MediaSnapshot,
    pub audio: &'a AudioEngine,
    pub shelf_items: &'a [ShelfItem],
    pub shelf_scroll: usize,
    pub focus: &'a FocusEngine,
    pub sport: &'a SportSnapshot,
    pub system: &'a SystemSnapshot,
    pub sys_rings: [f32; 4],
    pub vault: &'a VaultEngine,
    pub clips_scroll: usize,
    pub notes_scroll: usize,
    pub toast: Option<&'a str>,
}

/// Adaptive density layout metrics driven by `NotchScale` (`Compact` / `Standard` / `Spacious`).
/// Decouples real workspace capacity (+36% in Spacious) from optical chrome scale (`0.92 / 1.00 / 1.03`),
/// and enforces strict concentric nesting (`R_inner = R_outer - pad`) so cards never exceed shell corners!
#[derive(Clone, Copy, Debug)]
struct LayoutMetrics {
    scale: NotchScale,
    s: f32,
    pad: f32,
    gap: f32,
    hdr_h: f32,
    hdr_top: f32,
    sep_y_off: f32,
    body_top: f32,
    ctl_sz: f32,
    clk_w: f32,
    cr: f32,
    card_style: CardStyle,
}

impl LayoutMetrics {
    fn from_cfg(cfg: &OnyxConfig) -> Self {
        let s = cfg.scale.ui_scale();
        let (pad, gap, hdr_top, hdr_h, ctl_sz, clk_w) = match cfg.scale {
            NotchScale::Compact => (10.0, 7.0, 6.0, 24.0, 22.0, 42.0),
            NotchScale::Standard => (12.0, 8.0, 7.0, 26.0, 24.0, 46.0),
            NotchScale::Wide => (13.0, 9.0, 8.0, 27.0, 25.0, 78.0),
        };
        let sep_y_off = hdr_top + hdr_h + 6.0;
        let body_top = sep_y_off + 8.0;
        // Strict concentric outer-card radius cap: never exceeds (shell_r - pad)!
        let shell_r = cfg.corner_style.expanded_radius();
        let max_concentric = (shell_r - pad).max(5.0);
        let raw_cr = cfg.card_style.radius();
        let cr = match cfg.card_style {
            CardStyle::Sharp => raw_cr.min(max_concentric.max(5.0)),
            CardStyle::Soft => raw_cr.min(max_concentric.max(8.0)),
            CardStyle::Rounded => raw_cr.min(max_concentric.max(9.0)),
        };
        Self {
            scale: cfg.scale,
            s,
            pad,
            gap,
            hdr_h,
            hdr_top,
            sep_y_off,
            body_top,
            ctl_sz,
            clk_w,
            cr,
            card_style: cfg.card_style,
        }
    }

    #[inline]
    fn is_compact(&self) -> bool {
        self.scale == NotchScale::Compact
    }

    #[inline]
    fn is_spacious(&self) -> bool {
        self.scale == NotchScale::Wide
    }

    #[inline]
    fn nested_r(&self, outer_r: f32, inset_px: f32) -> f32 {
        let floor = if self.card_style == CardStyle::Sharp { 3.0 } else { 4.0 };
        (outer_r - inset_px).max(floor)
    }

    fn ctl_r(&self, h: f32) -> f32 {
        self.card_style.control_radius(h).min(h * 0.5)
    }

    fn tile_r(&self) -> f32 {
        self.card_style.tile_radius().min(self.cr)
    }

    fn art_r(&self) -> f32 {
        self.card_style.art_radius().min(self.cr)
    }

    fn right_controls_w(&self) -> f32 {
        let ctl_gap = (4.0 * self.s).round();
        self.ctl_sz * 2.0 + ctl_gap + self.clk_w + 18.0
    }
}

/// Shared adaptive visible capacities (consumed identically by `ui.rs` rendering AND `main.rs` scroll logic!).
pub fn mixer_visible_rows(scale: NotchScale) -> usize {
    match scale {
        NotchScale::Compact => 3,
        NotchScale::Standard => 4,
        NotchScale::Wide => 5,
    }
}

pub fn shelf_grid(scale: NotchScale) -> (usize, usize) {
    match scale {
        NotchScale::Compact => (2, 2),
        NotchScale::Standard => (2, 3),
        NotchScale::Wide => (3, 3),
    }
}

pub fn clips_visible_rows(scale: NotchScale) -> usize {
    match scale {
        NotchScale::Compact => 3,
        NotchScale::Standard => 4,
        NotchScale::Wide => 5,
    }
}

pub fn notes_visible_rows(scale: NotchScale) -> usize {
    match scale {
        NotchScale::Compact => 3,
        NotchScale::Standard => 4,
        NotchScale::Wide => 5,
    }
}

pub fn quick_app_visible_slots(scale: NotchScale) -> usize {
    match scale {
        NotchScale::Compact => 4,
        NotchScale::Standard => 4,
        NotchScale::Wide => 6,
    }
}

/// Adaptive header tab layout: base start_x + fallback slot width & gap.
pub fn compute_tab_layout(cfg: &OnyxConfig, notch_w: f32) -> (f32, f32, f32) {
    let m = LayoutMetrics::from_cfg(cfg);
    let enabled = cfg.enabled_feature_tabs();
    let count = enabled.len().max(1);
    let avail = (notch_w - m.pad * 2.0 - m.right_controls_w() - 6.0).max(110.0);
    let gap = if count <= 3 {
        6.0 * m.s
    } else if count <= 5 {
        4.5 * m.s
    } else {
        3.0 * m.s
    };
    let raw_w = (avail - gap * (count.saturating_sub(1)) as f32) / count as f32;
    let tab_w = raw_w.clamp(36.0 * m.s, 96.0 * m.s);
    (m.pad, tab_w, gap)
}

/// Exact header tab rects `(tab, local_x_from_notch_left, width)`:
/// - Liquid Glass: Sapphire expanding `[Icon + Label]` bar with true square circular inactive icon orbs!
/// - Obsidian & Graphite: Content-proportioned widths (weighted by label visual length so `"System"` NEVER clips
///   even on Compact 476px, and `"Sport"`/`"Clips"` never swim in uneven voids; Spacious reserves room for micro-icons!).
pub fn compute_tab_rects(cfg: &OnyxConfig, notch_w: f32, active: TabId) -> Vec<(TabId, f32, f32)> {
    let enabled = cfg.enabled_feature_tabs();
    let m = LayoutMetrics::from_cfg(cfg);
    let count = enabled.len().max(1);
    let avail = (notch_w - m.pad * 2.0 - m.right_controls_w() - 8.0).max(110.0);

    if cfg.theme == ThemeId::LiquidGlass {
        let gap = (4.0 * m.s).round().clamp(3.0, 5.0);
        let has_active = active != TabId::Settings && enabled.contains(&active);
        let desired_active_w = if has_active {
            let lbl_chars = active.label().len() as f32;
            ((24.0 + lbl_chars * 6.9 + 15.0) * m.s)
                .round()
                .clamp(72.0 * m.s, 102.0 * m.s)
        } else {
            0.0
        };
        // Exact square orb width matching hdr_h so inactive Liquid Glass hover is a crisp true circle!
        let desired_icon_w = m.hdr_h.round().clamp(23.0, 28.0);
        let inactive_count = if has_active {
            count.saturating_sub(1)
        } else {
            count
        };
        let gaps_total = gap * count.saturating_sub(1) as f32;
        let needed = desired_active_w + inactive_count as f32 * desired_icon_w + gaps_total;
        let (active_w, icon_w) = if needed <= avail {
            (desired_active_w, desired_icon_w)
        } else {
            let scale = ((avail - gaps_total).max(60.0)
                / (desired_active_w + inactive_count as f32 * desired_icon_w).max(1.0))
            .clamp(0.68, 1.0);
            (
                (desired_active_w * scale).round().max(56.0),
                (desired_icon_w * scale).round().max(20.0),
            )
        };
        let mut out = Vec::with_capacity(enabled.len());
        let mut cx = m.pad;
        for &t in &enabled {
            let w = if has_active && t == active {
                active_w
            } else {
                icon_w
            };
            out.push((t, cx, w));
            cx += w + gap;
        }
        return out;
    }

    // Content-proportioned widths for Obsidian & Graphite!
    let gap = if count <= 4 {
        6.0
    } else if m.is_compact() {
        2.0
    } else {
        4.0
    };
    let icon_bonus = if m.is_spacious() && count <= 7 { 14.0 } else { 0.0 };
    let h_pad = if m.is_compact() { 11.0 } else if m.is_spacious() { 15.0 } else { 14.0 };
    let mut desired: Vec<f32> = enabled
        .iter()
        .map(|&t| {
            let char_w = if m.is_compact() { 6.2 } else { 6.7 };
            (t.label().len() as f32 * char_w + h_pad + icon_bonus).round()
        })
        .collect();
    let gaps_total = gap * count.saturating_sub(1) as f32;
    let sum_w: f32 = desired.iter().sum();
    let budget = (avail - gaps_total).max(80.0);
    if sum_w > budget {
        let ratio = budget / sum_w;
        for w in &mut desired {
            *w = (*w * ratio).floor().max(32.0);
        }
    } else if count <= 4 {
        // Gently breathe when few tabs are enabled (capped so tabs never look absurdly wide)
        let extra = ((budget - sum_w) / count as f32).min(18.0);
        for w in &mut desired {
            *w = (*w + extra).round();
        }
    }
    let mut out = Vec::with_capacity(enabled.len());
    let mut cx = m.pad;
    for (&t, tw) in enabled.iter().zip(desired.into_iter()) {
        out.push((t, cx, tw));
        cx += tw + gap;
    }
    out
}

/// Exact header tab `(local_x_from_notch_left, width)` so `main.rs` can spring-glide the accent pill!
pub fn compute_tab_rect(cfg: &OnyxConfig, notch_w: f32, target: TabId) -> Option<(f32, f32)> {
    if target == TabId::Settings {
        return None;
    }
    compute_tab_rects(cfg, notch_w, target)
        .into_iter()
        .find(|(t, _, _)| *t == target)
        .map(|(_, lx, w)| (lx, w))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SplitWingResolved {
    MicMuted,
    FocusPlayPauseTime,
    FocusRingTime,
    MediaTransport,
    MediaPlayEq,
    SportLive,
    SportNext,
    ShelfBadge,
    CaffeineActive,
    SystemCompact,
    MicAudioPair,
    IdleDualUtility,
}

fn resolve_split_wing_kind(
    cfg: &OnyxConfig,
    mode: NotchVisualMode,
    media: &MediaSnapshot,
    audio: &AudioEngine,
    focus: &FocusEngine,
    sport: &SportSnapshot,
    system: &SystemSnapshot,
    shelf_count: usize,
) -> SplitWingResolved {
    match cfg.split_wing_mode {
        SplitWingMode::Media => {
            if mode == NotchVisualMode::MediaCompact || media.has_session {
                SplitWingResolved::MediaTransport
            } else {
                SplitWingResolved::MediaPlayEq
            }
        }
        SplitWingMode::Focus => SplitWingResolved::FocusRingTime,
        SplitWingMode::MicAudio => SplitWingResolved::MicAudioPair,
        SplitWingMode::System => SplitWingResolved::SystemCompact,
        SplitWingMode::Sport => {
            if sport.live_match.is_some() || sport.recent_ft_match.is_some() {
                SplitWingResolved::SportLive
            } else {
                SplitWingResolved::SportNext
            }
        }
        SplitWingMode::SmartAuto => {
            // P0: Mic Muted (highest-urgency live privacy override — 1-click instant unmute!)
            if audio.mic_muted && mode != NotchVisualMode::GoalFlash {
                return SplitWingResolved::MicMuted;
            }
            // P1: Focus Active/Paused — NEVER duplicate the left pill!
            if focus.pill_view().is_some() {
                if cfg.focus_pill_liquid_bar {
                    if cfg.tab_media && media.has_session && media.is_playing {
                        return SplitWingResolved::MediaPlayEq;
                    }
                    return SplitWingResolved::FocusPlayPauseTime;
                }
                if cfg.tab_media && media.has_session {
                    return SplitWingResolved::MediaTransport;
                }
                return SplitWingResolved::MicAudioPair;
            }
            // P2: Active Media — if left pill is MediaCompact, become tactile `[Prev | Play | Next]` transport wing!
            if cfg.tab_media && media.has_session && media.is_playing {
                if mode == NotchVisualMode::MediaCompact {
                    return SplitWingResolved::MediaTransport;
                }
                return SplitWingResolved::MediaPlayEq;
            }
            // P3: Live Match / Matchday (< 3h) when left pill is NOT already Sport
            if cfg.tab_sport
                && !matches!(
                    mode,
                    NotchVisualMode::LiveMatchCompact
                        | NotchVisualMode::MatchdayCompact
                        | NotchVisualMode::GoalFlash
                )
            {
                if sport.live_match.is_some() {
                    return SplitWingResolved::SportLive;
                }
                if let Some(next) = sport.upcoming.first() {
                    if next.minutes_until_kickoff().map_or(false, |m| (-20..=180).contains(&m)) {
                        return SplitWingResolved::SportNext;
                    }
                }
            }
            // P4: Parked Shelf items (when left pill isn't showing Shelf)
            if cfg.tab_shelf && shelf_count > 0 && cfg.idle_style != crate::config::IdleStyle::Smart {
                return SplitWingResolved::ShelfBadge;
            }
            // P5: Caffeine / Awake Active
            if system.caffeine_on {
                return SplitWingResolved::CaffeineActive;
            }
            // P6: Calm Desktop Idle -> Functional Dual Utility Capsule (`[Mic Toggle | Play/Sport/Awake]`)!
            SplitWingResolved::IdleDualUtility
        }
    }
}

/// Target DIP width for the interactive right Split Wing capsule (drives `wing_w_spring` in `main.rs`).
#[allow(clippy::too_many_arguments)]
pub fn compute_split_wing_width(
    cfg: &OnyxConfig,
    mode: NotchVisualMode,
    media: &MediaSnapshot,
    audio: &AudioEngine,
    focus: &FocusEngine,
    sport: &SportSnapshot,
    system: &SystemSnapshot,
    shelf_count: usize,
) -> f32 {
    let kind = resolve_split_wing_kind(cfg, mode, media, audio, focus, sport, system, shelf_count);
    let base: f32 = match kind {
        SplitWingResolved::MicMuted => 78.0,
        SplitWingResolved::FocusPlayPauseTime => 82.0,
        SplitWingResolved::FocusRingTime => 80.0,
        SplitWingResolved::MediaTransport => 86.0,
        SplitWingResolved::MediaPlayEq => 64.0,
        SplitWingResolved::SportLive => 94.0,
        SplitWingResolved::SportNext => 86.0,
        SplitWingResolved::ShelfBadge => 56.0,
        SplitWingResolved::CaffeineActive => 68.0,
        SplitWingResolved::SystemCompact => 106.0,
        SplitWingResolved::MicAudioPair => 82.0,
        SplitWingResolved::IdleDualUtility => 68.0,
    };
    (base * cfg.scale.idle_width_factor().clamp(0.92, 1.12)).round()
}

/// Unified 3-World Card Surface Shader — renders genuinely distinct physical architecture per ThemeMaterial,
/// obeys RIM BORDER (`0 = Off / frameless`, `1 = Subtle 1px`, `2 = Crisp 1.45px framed`) unmistakably,
/// and casts live visionOS / macOS Tahoe cursor-reactive specular rim lighting in Liquid Glass!
fn draw_surface_card(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    r: Rect,
    rad: f32,
    hov: bool,
    accent_rim: Option<Rgba>,
    alpha: f32,
) {
    if alpha <= 0.005 || r.w <= 1.0 || r.h <= 1.0 {
        return;
    }
    let rad = rad.min(r.w * 0.5).min(r.h * 0.5);
    let inset = (rad * 0.85).clamp(2.5, (r.w * 0.35).max(2.5));
    let bl = pal.border_level;

    match pal.material {
        ThemeMaterial::ObsidianBento => {
            let (top, bot) = if hov {
                (pal.bg_card_hover_top, pal.bg_card_hover_bot)
            } else {
                (pal.bg_card_top, pal.bg_card_bot)
            };
            c.fill_linear_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                false,
                &[(0.0, top.fade(alpha)), (1.0, bot.fade(alpha))],
            );
            // Architectural 3-tier rim: Off = pure borderless monolith; Subtle = crisp 1px;
            // Crisp = dual-layer 1px high-contrast rim + 1px inner top catch-light!
            if bl > 0 && r.w > inset * 2.0 + 4.0 {
                let top_a = if bl == 2 {
                    if hov { 0.34 } else { 0.26 }
                } else if hov {
                    0.12
                } else {
                    0.06
                };
                c.draw_line(
                    r.x + inset,
                    r.y + 1.5,
                    r.x + r.w - inset,
                    r.y + 1.5,
                    1.0,
                    Rgba::hex(0xFFFFFF, top_a * alpha),
                );
            }
            if bl > 0 {
                let sw = pal.border_card_w;
                let bd = if let Some(col) = accent_rim {
                    if bl == 2 {
                        col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.16)
                            .with_alpha((col.a * 1.7).clamp(0.42, 0.78) * alpha)
                    } else {
                        col.fade(alpha)
                    }
                } else if hov {
                    pal.accent_border
                        .with_alpha((if bl == 2 { 0.72 } else { 0.44 }) * alpha)
                } else {
                    pal.border_card.fade(alpha)
                };
                if bd.a > 0.008 {
                    c.stroke_rr(r.x, r.y, r.w, r.h, rad, sw, bd);
                }
            }
        }

        ThemeMaterial::LiquidGlass => {
            // Sapphire MaterialChartPalette translucent glass card:
            // Whisper-clean satiny white base + subtle 135-deg diagonal tonal accent/category tint
            let (top, bot) = if hov {
                (pal.bg_card_hover_top, pal.bg_card_hover_bot)
            } else {
                (pal.bg_card_top, pal.bg_card_bot)
            };
            c.fill_linear_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                false,
                &[(0.0, top.fade(alpha)), (1.0, bot.fade(alpha))],
            );
            let wash_tint = accent_rim.or_else(|| {
                if hov && pal.is_chromatic_accent {
                    Some(pal.accent)
                } else {
                    None
                }
            });
            if let Some(col) = wash_tint {
                let hi_a = if hov { 0.15 } else { 0.11 };
                let lo_a = if hov { 0.035 } else { 0.018 };
                c.fill_linear_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    rad,
                    true,
                    &[
                        (0.0, col.with_alpha(hi_a * alpha)),
                        (1.0, col.with_alpha(lo_a * alpha)),
                    ],
                );
            }
            // Crisp fading top optical catch-light meniscus (suppressed on Border Off so Off is truly frameless!)
            if bl > 0 && r.w > inset * 2.0 + 6.0 {
                let men_a = if bl == 2 {
                    if hov { 0.52 } else { 0.36 }
                } else if hov {
                    0.30
                } else {
                    0.18
                };
                c.draw_fading_hline(
                    r.x + inset * 0.5,
                    r.y + 1.5,
                    r.w - inset,
                    1.0,
                    Rgba::hex(0xFFFFFF, men_a * alpha),
                );
            }
            // Pixel-snapped 1.0px Sapphire hairline rim strictly obeying Off (0px) / Subtle / Crisp!
            if bl > 0 {
                let sw = pal.border_card_w;
                if let Some(col) = accent_rim {
                    let top_a = if bl == 2 { 0.54 } else { 0.24 };
                    let mid_a = if bl == 2 { 0.20 } else { 0.08 };
                    let bot_a = if bl == 2 { 0.34 } else { 0.14 };
                    c.stroke_linear_rr(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        rad,
                        sw,
                        true,
                        &[
                            (0.0, col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.42).with_alpha(top_a * alpha)),
                            (0.5, col.with_alpha(mid_a * alpha)),
                            (1.0, Rgba::hex(0xFFFFFF, bot_a * alpha)),
                        ],
                    );
                } else {
                    let hi_col = if hov {
                        pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.55)
                    } else {
                        Rgba::hex(0xFFFFFF, 1.0)
                    };
                    let (a0, a1, a2) = if bl == 2 {
                        (if hov { 0.58 } else { 0.46 }, 0.16, if hov { 0.34 } else { 0.26 })
                    } else {
                        (if hov { 0.28 } else { 0.16 }, 0.06, if hov { 0.16 } else { 0.10 })
                    };
                    c.stroke_linear_rr(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        rad,
                        sw,
                        true,
                        &[
                            (0.0, hi_col.with_alpha(a0 * alpha)),
                            (0.48, Rgba::hex(0xFFFFFF, a1 * alpha)),
                            (1.0, Rgba::hex(0xFFFFFF, a2 * alpha)),
                        ],
                    );
                }
            }
        }

        ThemeMaterial::GraphiteConsole => {
            // Porsche / B&O Recessed CNC Jet-Black OLED Cavity (`#0A0C10 -> #101319`) inside Brushed Gunmetal Chassis!
            let (top, bot) = if hov {
                (pal.bg_card_hover_top, pal.bg_card_hover_bot)
            } else {
                (pal.bg_card_top, pal.bg_card_bot)
            };
            c.fill_linear_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                false,
                &[(0.0, top.fade(alpha)), (1.0, bot.fade(alpha))],
            );
            // TRUE physically recessed 3D cavity shading: dark top inner-lip shadow + machined bottom catch-light!
            if bl > 0 && r.w > inset * 2.0 + 4.0 {
                c.draw_line(
                    r.x + inset,
                    r.y + 1.0,
                    r.x + r.w - inset,
                    r.y + 1.0,
                    1.0,
                    Rgba::hex(0x000000, 0.54 * alpha),
                );
                let bot_hi = if bl == 2 {
                    if hov { 0.20 } else { 0.14 }
                } else if hov {
                    0.12
                } else {
                    0.075
                };
                c.draw_line(
                    r.x + inset,
                    r.y + r.h - 1.0,
                    r.x + r.w - inset,
                    r.y + r.h - 1.0,
                    1.0,
                    Rgba::hex(0xE8EEF8, bot_hi * alpha),
                );
            }
            if bl > 0 {
                let sw = pal.border_card_w;
                let bd = if let Some(col) = accent_rim {
                    if bl == 2 {
                        col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14)
                            .with_alpha((col.a * 1.65).clamp(0.42, 0.80) * alpha)
                    } else {
                        col.fade(alpha)
                    }
                } else if hov {
                    pal.accent_border
                        .with_alpha((if bl == 2 { 0.66 } else { 0.36 }) * alpha)
                } else {
                    pal.border_card.fade(alpha)
                };
                if bd.a > 0.008 {
                    c.stroke_rr(r.x, r.y, r.w, r.h, rad, sw, bd);
                }
            }
        }
    }
}

/// Unified 3-World Active Capsule / Keycap Shader — faithfully honors `rad` (from SQUARES!) and returns optimal fg!
/// - ObsidianBento: Apple Dynamic Island translucent tinted capsule + vivid accent ink
/// - LiquidGlass: Native macOS Tahoe luminous domed optical glass lens + bright Fresnel rim + cursor glare
/// - GraphiteConsole: Raised CNC-chamfered gunmetal physical keycap + glowing bottom phosphor LED strip!
fn draw_active_pill(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    r: Rect,
    rad: f32,
    alpha: f32,
) -> Rgba {
    let rad = rad.min(r.w * 0.5).min(r.h * 0.5);
    let inset = (rad * 0.85).clamp(2.5, (r.w * 0.35).max(2.5));

    match pal.material {
        ThemeMaterial::ObsidianBento => {
            if pal.is_chromatic_accent {
                let top = pal.accent.with_alpha(0.24 * alpha);
                let bot = pal.accent.with_alpha(0.14 * alpha);
                c.fill_linear_rr(r.x, r.y, r.w, r.h, rad, false, &[(0.0, top), (1.0, bot)]);
                if r.w > inset * 2.0 + 2.0 {
                    c.draw_line(
                        r.x + inset,
                        r.y + 1.0,
                        r.x + r.w - inset,
                        r.y + 1.0,
                        1.0,
                        pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.45).with_alpha(0.32 * alpha),
                    );
                }
                if pal.border_level > 0 {
                    c.stroke_rr(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        rad,
                        1.0,
                        pal.accent.with_alpha(0.52 * alpha),
                    );
                }
                pal.accent_ink
            } else {
                // Stealth frosted platinum capsule on #000000 OLED
                c.fill_linear_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    rad,
                    false,
                    &[
                        (0.0, Rgba::hex(0xFFFFFF, 0.19 * alpha)),
                        (1.0, Rgba::hex(0xFFFFFF, 0.11 * alpha)),
                    ],
                );
                if r.w > inset * 2.0 + 2.0 {
                    c.draw_line(
                        r.x + inset,
                        r.y + 1.0,
                        r.x + r.w - inset,
                        r.y + 1.0,
                        1.0,
                        Rgba::hex(0xFFFFFF, 0.34 * alpha),
                    );
                }
                if pal.border_level > 0 {
                    c.stroke_rr(r.x, r.y, r.w, r.h, rad, 1.0, Rgba::hex(0xFFFFFF, 0.32 * alpha));
                }
                Rgba::hex(0xFFFFFF, 1.0)
            }
        }

        ThemeMaterial::LiquidGlass => {
            // Crisp floating macOS Tahoe glossy crystal lens pill
            c.fill_rr(r.x, r.y + 1.0, r.w, r.h, rad, Rgba::hex(0x000000, 0.18 * alpha));
            let (top, bot) = if pal.is_chromatic_accent {
                (
                    pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.36).with_alpha(0.54 * alpha),
                    pal.accent.with_alpha(0.28 * alpha),
                )
            } else {
                (
                    Rgba::hex(0xFFFFFF, 0.30 * alpha),
                    Rgba::hex(0xFFFFFF, 0.15 * alpha),
                )
            };
            c.fill_linear_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                false,
                &[(0.0, top), (1.0, bot)],
            );
            if r.w > inset * 1.2 + 4.0 {
                c.draw_fading_hline(
                    r.x + inset * 0.45,
                    r.y + 1.0,
                    r.w - inset * 0.9,
                    1.0,
                    Rgba::hex(0xFFFFFF, 0.72 * alpha),
                );
            }
            if pal.border_level > 0 {
                c.stroke_linear_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    rad,
                    1.0,
                    true,
                    &[
                        (0.0, Rgba::hex(0xFFFFFF, 0.68 * alpha)),
                        (0.5, pal.accent.with_alpha(0.28 * alpha)),
                        (1.0, Rgba::hex(0xFFFFFF, 0.34 * alpha)),
                    ],
                );
            }
            Rgba::hex(0xFFFFFF, 1.0)
        }

        ThemeMaterial::GraphiteConsole => {
            // Sculpted brushed metallic pill (`accent -> metallic shade`) with crisp dark ink!
            c.fill_rr(r.x, r.y + 1.5, r.w, r.h, rad, Rgba::hex(0x000000, 0.42 * alpha));
            let top = pal.accent;
            let bot = if pal.is_chromatic_accent {
                pal.accent.mix(Rgba::hex(0x000000, 1.0), 0.14)
            } else {
                Rgba::hex(0xCFD5DF, 1.0)
            };
            c.fill_linear_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                false,
                &[(0.0, top.fade(alpha)), (1.0, bot.fade(alpha))],
            );
            if r.w > inset * 2.0 + 2.0 {
                c.draw_line(
                    r.x + inset,
                    r.y + 1.0,
                    r.x + r.w - inset,
                    r.y + 1.0,
                    1.0,
                    Rgba::hex(0xFFFFFF, 0.45 * alpha),
                );
            }
            pal.text_on_accent
        }
    }
}

/// Bespoke Header Active-Tab Architecture (ZERO generic grey outlined pills across all 3 worlds!):
/// - ObsidianBento: Weightless OLED editorial typography + gliding glowing 2.0px laser underline seated flush on sep_y
/// - LiquidGlass: Sleek low-profile borderless floating frosted crystal lens with pure top-only specular catch-light
/// - GraphiteConsole: Sharp 3px-chamfered sunken jet-black OLED display cutout + left glowing hardware status LED dot!
fn draw_header_active_tab(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    r: Rect,
    hdr_top_y: f32,
    sep_y: f32,
    alpha: f32,
) -> Rgba {
    match pal.material {
        ThemeMaterial::ObsidianBento => {
            // Pure weightless OLED luminance: NO grey pill box, NO border ring!
            // Gliding razor-sharp 2.0px laser indicator seated seamlessly onto the header hairline + upward OLED glow!
            let bar_w = (r.w * 0.54).clamp(18.0, 42.0);
            let bar_x = r.x + (r.w - bar_w) * 0.5;
            let bar_col = if pal.is_chromatic_accent {
                pal.accent
            } else {
                Rgba::hex(0xFFFFFF, 1.0)
            };
            // Soft upward OLED aurora bloom strictly clipped above sep_y (never bleeds into tab body!)
            c.push_clip(r.x - 10.0, r.y - 4.0, r.w + 20.0, (sep_y - (r.y - 4.0)).max(2.0));
            c.fill_radial_circle(
                r.x + r.w * 0.5,
                sep_y + 1.0,
                (bar_w * 0.92).clamp(18.0, 38.0),
                bar_col.with_alpha((if pal.is_chromatic_accent { 0.22 } else { 0.14 }) * alpha),
                bar_col.with_alpha(0.0),
            );
            c.pop_clip();
            c.fill_rr(bar_x, sep_y - 2.0, bar_w, 2.0, 1.0, bar_col.fade(alpha));
            Rgba::hex(0xFFFFFF, 1.0)
        }
        ThemeMaterial::LiquidGlass => {
            // Sapphire HUD Satin expanding active `[Icon + Label]` capsule!
            let vpad = 1.5_f32;
            let lr = Rect::new(r.x, r.y + vpad, r.w.max(20.0), (r.h - vpad * 2.0).max(16.0));
            let rad = (lr.h * 0.5).min(lr.w * 0.5);
            let (top, bot, rim_col) = if pal.is_chromatic_accent {
                (
                    pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.24).with_alpha(0.36 * alpha),
                    pal.accent.with_alpha(0.18 * alpha),
                    pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.22).with_alpha(0.50 * alpha),
                )
            } else {
                (
                    Rgba::hex(0xFFFFFF, 0.23 * alpha),
                    Rgba::hex(0xFFFFFF, 0.13 * alpha),
                    Rgba::hex(0xFFFFFF, 0.28 * alpha),
                )
            };
            c.fill_linear_rr(lr.x, lr.y, lr.w, lr.h, rad, false, &[(0.0, top), (1.0, bot)]);
            // Crisp Sapphire satin top catch-light meniscus
            let hi_inset = (rad * 0.72).clamp(4.0, (lr.w * 0.30).max(4.0));
            if lr.w > hi_inset * 2.0 + 4.0 {
                c.draw_fading_hline(
                    lr.x + hi_inset,
                    lr.y + 0.9,
                    lr.w - hi_inset * 2.0,
                    1.0,
                    Rgba::hex(0xFFFFFF, 0.48 * alpha),
                );
            }
            if pal.border_level > 0 {
                c.stroke_rr(lr.x, lr.y, lr.w, lr.h, rad, 1.0, rim_col);
            }
            Rgba::hex(0xFFFFFF, 1.0)
        }
        ThemeMaterial::GraphiteConsole => {
            // Porsche / B&O Top-Edge Illuminated Cockpit Blade seated cleanly below the shell rim (`hdr_top_y + 3.0`)!
            let blade_col = pal.accent;
            let band_top = hdr_top_y + 2.5;
            let band_h = (sep_y - band_top).max(16.0);
            c.push_clip(r.x, band_top, r.w, band_h);
            c.fill_linear_rr(
                r.x,
                band_top,
                r.w,
                band_h,
                0.0,
                false,
                &[
                    (0.00, blade_col.with_alpha((if pal.is_chromatic_accent { 0.19 } else { 0.16 }) * alpha)),
                    (0.90, blade_col.with_alpha(0.0)),
                ],
            );
            c.fill_radial_circle(
                r.x + r.w * 0.5,
                band_top + 1.0,
                (r.w * 0.55).clamp(18.0, 42.0),
                blade_col.with_alpha(0.24 * alpha),
                blade_col.with_alpha(0.0),
            );
            c.pop_clip();
            // Razor-crisp 2.0px illuminated metallic top blade clear of outer rim & clip rect!
            let blade_inset = (r.w * 0.14).clamp(4.0, 9.0);
            let blade_w = (r.w - blade_inset * 2.0).max(14.0);
            c.fill_rr(
                r.x + (r.w - blade_w) * 0.5,
                band_top,
                blade_w,
                2.0,
                1.0,
                blade_col.fade(alpha),
            );
            Rgba::hex(0xFFFFFF, 1.0)
        }
    }
}

/// Unified 3-World Horizontal Slider / Fader:
/// - ObsidianBento: Sleek minimal bar + glowing accent dot
/// - LiquidGlass: Native macOS Control Center thick frosted glass pill track + sculpted white circular glass knob
/// - GraphiteConsole: Teenage Engineering / SSL recessed fader channel + scale ticks + notched rectangular fader cap!
#[allow(clippy::too_many_arguments)]
fn draw_theme_slider(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    x: f32,
    cy: f32,
    w: f32,
    base_h: f32,
    frac: f32,
    peak_frac: Option<f32>,
    fill_col: Rgba,
    show_thumb: bool,
    hovered: bool,
    dragging: bool,
    s: f32,
    alpha: f32,
) {
    let frac = frac.clamp(0.0, 1.0);
    let knob_x = x + w * frac;

    match pal.material {
        ThemeMaterial::LiquidGlass => {
            // Sapphire sleek frosted capsule slider (seek bar & per-app mixer)
            let th = ((base_h + 1.8) * if dragging { 1.12 } else { 1.0 }).clamp(5.6, 8.8);
            let ty = cy - th * 0.5;
            let tr = th * 0.5;
            c.fill_linear_rr(
                x,
                ty,
                w,
                th,
                tr,
                false,
                &[
                    (0.0, Rgba::hex(0x000000, 0.22 * alpha)),
                    (1.0, Rgba::hex(0xFFFFFF, 0.11 * alpha)),
                ],
            );
            if pal.border_level > 0 {
                c.stroke_rr(x, ty, w, th, tr, 0.8, Rgba::hex(0xFFFFFF, 0.16 * alpha));
            }

            if let Some(pk) = peak_frac {
                if pk > 0.02 && w > 1.0 {
                    let pk_w = (w * pk.clamp(0.0, 1.0)).clamp(th.min(w), w);
                    c.fill_rr(x, ty, pk_w, th, tr, pal.emerald.with_alpha(0.32 * alpha));
                }
            }
            if frac > 0.005 {
                let fw = (w * frac).max(th).min(w);
                let (c0, c1) = if pal.is_chromatic_accent {
                    (fill_col.with_alpha(0.84), fill_col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.22))
                } else {
                    (Rgba::hex(0xDCE8FA, 0.82), Rgba::hex(0xFFFFFF, 0.98))
                };
                c.fill_linear_rr_horiz(
                    x,
                    ty,
                    fw,
                    th,
                    tr,
                    &[(0.0, c0.fade(alpha)), (1.0, c1.fade(alpha))],
                );
            }
            if show_thumb && (hovered || dragging) {
                let kr = ((if dragging { 6.0 } else { 5.2 }) * s).clamp(4.4, 7.0);
                c.fill_circle(knob_x, cy + 1.0, kr + 0.5, Rgba::hex(0x000000, 0.28 * alpha));
                c.fill_circle(knob_x, cy, kr, Rgba::hex(0xFFFFFF, 0.98 * alpha));
            }
        }

        ThemeMaterial::GraphiteConsole => {
            // Sleek B&O / Porsche razor-thin 3.2px brushed metallic track + luminous fill + crisp white bead!
            let th = (base_h * 0.58).clamp(3.0, 4.2);
            let ty = cy - th * 0.5;
            let tr = th * 0.5;
            c.fill_rr(x, ty, w, th, tr, Rgba::hex(0xFFFFFF, 0.13 * alpha));

            if let Some(pk) = peak_frac {
                if pk > 0.02 && w > 1.0 {
                    let pk_w = (w * pk.clamp(0.0, 1.0)).clamp(th.min(w), w);
                    c.fill_rr(x, ty, pk_w, th, tr, pal.emerald.with_alpha(0.32 * alpha));
                }
            }
            if frac > 0.005 {
                let fw = (w * frac).clamp(th.min(w), w);
                c.fill_rr(x, ty, fw, th, tr, fill_col.fade(alpha));
            }
            if show_thumb && (hovered || dragging) {
                let kr = ((if dragging { 5.2 } else { 4.4 }) * s).clamp(3.6, 6.0);
                c.fill_radial_circle(knob_x, cy, kr * 2.0, fill_col.with_alpha(0.36 * alpha), fill_col.with_alpha(0.0));
                c.fill_circle(knob_x, cy, kr, Rgba::hex(0xFFFFFF, 0.98 * alpha));
            } else if show_thumb && frac > 0.01 {
                let kr = (3.4 * s).clamp(2.8, 4.2);
                c.fill_circle(knob_x, cy, kr, Rgba::hex(0xFFFFFF, 0.94 * alpha));
            }
        }

        ThemeMaterial::ObsidianBento => {
            let th = base_h;
            let ty = cy - th * 0.5;
            c.fill_rr(x, ty, w, th, th * 0.5, pal.track_bg.fade(alpha));
            if let Some(pk) = peak_frac {
                if pk > 0.02 && w > 1.0 {
                    let pk_w = (w * pk.clamp(0.0, 1.0)).clamp(3.0_f32.min(w), w);
                    c.fill_rr(x, ty, pk_w, th, th * 0.5, pal.emerald.with_alpha(0.32 * alpha));
                }
            }
            if frac > 0.005 {
                c.fill_rr(x, ty, (w * frac).max(th), th, th * 0.5, fill_col.fade(alpha));
            }
            if show_thumb {
                let kr = ((if dragging { 5.8 } else if hovered { 5.2 } else { 4.4 }) * s).clamp(3.4, 7.0);
                c.fill_circle(knob_x, cy, kr + 2.0, fill_col.with_alpha(if hovered || dragging { 0.44 } else { 0.28 } * alpha));
                c.fill_circle(knob_x, cy, kr, pal.text_primary.fade(alpha));
            }
        }
    }
}

/// Unified 3-World Live Audio Equalizer Visualizer:
/// - GraphiteConsole: Discrete stacked LED VU meter blocks (TE / studio hardware!)
/// - LiquidGlass: Luminous frosted glass equalizer capsules
/// - ObsidianBento: Smooth rounded OLED bars
fn draw_theme_eq_bars(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    x: f32,
    cy: f32,
    bar_w: f32,
    step: f32,
    max_h: f32,
    levels: &[f32],
    col: Rgba,
) {
    match pal.material {
        ThemeMaterial::GraphiteConsole => {
            // B&O Smooth Vertical Gradient Spectrum Bars (`accent` top -> subtle metallic fade at base!)
            let mh = max_h.max(2.6);
            let bot_y = cy + mh * 0.5;
            for (i, &lvl) in levels.iter().enumerate() {
                let bh = (lvl.clamp(0.0, 1.0) * mh).clamp(2.8, mh);
                let bx = x + i as f32 * step;
                let by = bot_y - bh;
                c.fill_linear_rr(
                    bx,
                    by,
                    bar_w,
                    bh,
                    bar_w * 0.5,
                    false,
                    &[
                        (0.0, col),
                        (1.0, Rgba::hex(0xFFFFFF, 0.12 * col.a)),
                    ],
                );
            }
        }
        ThemeMaterial::LiquidGlass => {
            let mh = max_h.max(2.4);
            for (i, &lvl) in levels.iter().enumerate() {
                let bh = (lvl * mh).clamp(2.4, mh);
                let bx = x + i as f32 * step;
                let by = cy - bh * 0.5;
                if lvl > 0.25 {
                    c.fill_rr(bx - 0.8, by - 0.8, bar_w + 1.6, bh + 1.6, (bar_w + 1.6) * 0.5, col.with_alpha(col.a * 0.26));
                }
                c.fill_rr(bx, by, bar_w, bh, bar_w * 0.5, col);
            }
        }
        ThemeMaterial::ObsidianBento => {
            let mh = max_h.max(2.2);
            for (i, &lvl) in levels.iter().enumerate() {
                let bh = (lvl * mh).clamp(2.2, mh);
                let bx = x + i as f32 * step;
                let by = cy - bh * 0.5;
                c.fill_rr(bx, by, bar_w, bh, bar_w * 0.5, col);
            }
        }
    }
}

/// Secondary media transport button surface calibrated per theme + SQUARES corner geometry (Prev / Next).
fn draw_theme_transport_btn(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    r: Rect,
    rad: f32,
    hov: bool,
    alpha: f32,
) {
    let rad = rad.min(r.w * 0.5).min(r.h * 0.5);
    match pal.material {
        ThemeMaterial::LiquidGlass => {
            c.fill_linear_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                false,
                &[
                    (0.0, Rgba::hex(0xFFFFFF, (if hov { 0.24 } else { 0.12 }) * alpha)),
                    (1.0, Rgba::hex(0xFFFFFF, (if hov { 0.12 } else { 0.055 }) * alpha)),
                ],
            );
            if pal.border_level > 0 {
                c.stroke_linear_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    rad,
                    1.0,
                    true,
                    &[
                        (0.0, Rgba::hex(0xFFFFFF, (if hov { 0.56 } else { 0.30 }) * alpha)),
                        (1.0, Rgba::hex(0xFFFFFF, 0.14 * alpha)),
                    ],
                );
            }
        }
        ThemeMaterial::GraphiteConsole => {
            c.fill_rr(r.x, r.y + 1.0, r.w, r.h, rad, Rgba::hex(0x000000, 0.48 * alpha));
            c.fill_linear_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                false,
                &[
                    (0.0, Rgba::hex(if hov { 0x394052 } else { 0x2A2F3D }, 1.0).fade(alpha)),
                    (1.0, Rgba::hex(if hov { 0x252A36 } else { 0x1D212C }, 1.0).fade(alpha)),
                ],
            );
            if pal.border_level > 0 {
                c.stroke_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    rad,
                    1.0,
                    if hov { pal.accent_border.with_alpha(0.58 * alpha) } else { Rgba::hex(0x06080C, 0.76 * alpha) },
                );
            }
        }
        ThemeMaterial::ObsidianBento => {
            c.fill_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                rad,
                if hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
            );
            if pal.border_level > 0 {
                c.stroke_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    rad,
                    1.0,
                    if hov { pal.accent_border.with_alpha(0.50 * alpha) } else { pal.border_card.with_alpha(0.70 * alpha) },
                );
            }
        }
    }
}

pub fn render_notch_frame(c: &DrawCanvas<'_>, inp: &UiFrameInput<'_>, hits: &mut Vec<HitTarget>) {
    hits.clear();
    let pal = inp.pal;
    let f = c.fonts.for_scale(inp.cfg.scale);
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let r = inp.radius.min(h * 0.5).min(w * 0.5);
    let bl = pal.border_level;

    let is_bezel = inp.cfg.corner_style.is_bezel_merged();
    let ear = if is_bezel { bezel_ear_radius(h, inp.expand_t) } else { 0.0 };

    // 1. Material-calibrated soft ambient drop shadow
    // (Sapphire optical rule: NEVER paint a dark fill directly behind Liquid Glass,
    // or it bleeds through the translucent backdrop as a muddy dark smudge!)
    if !pal.uses_gpu_glass {
        if inp.expand_t > 0.04 {
            let sa = 0.25 * inp.expand_t;
            if is_bezel {
                c.fill_bezel_notch(x - 2.0, y, w + 4.0, h + 4.0, r + 2.0, ear + 1.0, pal.shadow_col.with_alpha(sa * 0.55));
            } else {
                c.fill_rr(x - 3.0, y + 3.0, w + 6.0, h + 5.0, r + 3.0, pal.shadow_col.with_alpha(sa * 0.42));
                c.fill_rr(x - 1.0, y + 1.5, w + 2.0, h + 2.0, r + 1.0, pal.shadow_col.with_alpha(sa * 0.65));
            }
        } else if !is_bezel && h > 12.0 {
            c.fill_rr(x - 1.0, y + 1.5, w + 2.0, h + 2.0, r + 1.0, pal.shadow_col.with_alpha(0.30));
        }
    }

    // 2. Main Notch Shell Body (3 Completely Distinct Design Worlds!)
    let shell_stops = [(0.0, pal.bg_shell_top), (1.0, pal.bg_shell_bot)];
    match pal.material {
        ThemeMaterial::ObsidianBento => {
            if is_bezel {
                c.fill_bezel_notch(x, y, w, h, r, ear, pal.bg_shell);
            } else {
                c.fill_rr(x, y, w, h, r, pal.bg_shell);
            }
        }
        ThemeMaterial::LiquidGlass => {
            // Sapphire HUD Satin (macOS Dock glass — pure optical ice on Silver, NEVER pink/violet leaks!):
            let pill_t = (1.0 - inp.expand_t * 1.4).clamp(0.0, 1.0);
            let top_col = pal.bg_shell_top.mix(Rgba::hex(0xD8E6FA, 0.22), pill_t);
            let mid_col = pal.bg_shell.mix(Rgba::hex(0x141C2B, 0.22), pill_t);
            let bot_col = pal.bg_shell_bot.mix(Rgba::hex(0x0E1522, 0.28), pill_t);
            let glass_stops = [
                (0.00, top_col),
                (0.48, mid_col),
                (1.00, bot_col),
            ];
            let disp_col = if pal.is_chromatic_accent {
                pal.accent
            } else {
                Rgba::hex(0xDCEBFF, 1.0)
            };
            if is_bezel {
                c.fill_linear_bezel_notch(x, y, w, h, r, ear, false, &glass_stops);
                // Top bezel lip depth shadow so translucent glass physically emerges underneath the monitor bezel!
                c.fill_linear_bezel_notch(
                    x,
                    y,
                    w,
                    h,
                    r,
                    ear,
                    false,
                    &[
                        (0.00, Rgba::hex(0x000000, 0.24)),
                        (0.16, Rgba::hex(0x000000, 0.0)),
                    ],
                );
                if pill_t > 0.05 {
                    c.fill_linear_bezel_notch(
                        x,
                        y,
                        w,
                        h,
                        r,
                        ear,
                        true,
                        &[
                            (0.00, Rgba::hex(0xFFFFFF, 0.20 * pill_t)),
                            (0.32, Rgba::hex(0xDCEBFF, 0.05 * pill_t)),
                            (1.00, disp_col.with_alpha(0.065 * pill_t)),
                        ],
                    );
                } else {
                    c.fill_linear_bezel_notch(
                        x,
                        y,
                        w,
                        h,
                        r,
                        ear,
                        false,
                        &[
                            (0.00, Rgba::hex(0xFFFFFF, 0.12)),
                            (0.22, Rgba::hex(0xFFFFFF, 0.02)),
                            (0.76, Rgba::hex(0xFFFFFF, 0.0)),
                            (1.00, disp_col.with_alpha(0.055)),
                        ],
                    );
                }
            } else {
                c.fill_linear_rr(x, y, w, h, r, false, &glass_stops);
                if pill_t > 0.05 {
                    c.fill_linear_rr(
                        x,
                        y,
                        w,
                        h,
                        r,
                        true,
                        &[
                            (0.00, Rgba::hex(0xFFFFFF, 0.22 * pill_t)),
                            (0.30, Rgba::hex(0xDCEBFF, 0.05 * pill_t)),
                            (0.70, Rgba::hex(0xFFFFFF, 0.0)),
                            (1.00, disp_col.with_alpha(0.07 * pill_t)),
                        ],
                    );
                    if bl > 0 && w > 36.0 && h > 16.0 {
                        c.stroke_linear_rr(
                            x + 1.0,
                            y + 1.0,
                            (w - 2.0).max(1.0),
                            (h - 2.0).max(1.0),
                            (r - 1.0).max(2.0),
                            1.0,
                            true,
                            &[
                                (0.00, Rgba::hex(0xFFFFFF, 0.18 * pill_t)),
                                (0.50, Rgba::hex(0xDCEBFF, 0.04 * pill_t)),
                                (1.00, disp_col.with_alpha(0.09 * pill_t)),
                            ],
                        );
                    }
                } else {
                    // Tight top crystal meniscus sheen (concentrated in upper 10% so glass stays deep jewel-clear
                    // instead of turning dusty slate-gray over dark Windows browser/IDE titlebars!)
                    c.fill_linear_rr(
                        x,
                        y,
                        w,
                        h,
                        r,
                        false,
                        &[
                            (0.00, Rgba::hex(0xFFFFFF, 0.15)),
                            (0.09, Rgba::hex(0xE6F2FF, 0.042)),
                            (0.32, Rgba::hex(0xFFFFFF, 0.0)),
                            (1.00, disp_col.with_alpha(0.075)),
                        ],
                    );
                }
            }
            if inp.expand_t > 0.35 && w > 120.0 && h > 80.0 {
                let aura_t = ((inp.expand_t - 0.35) / 0.65).clamp(0.0, 1.0);
                let aura_col = if pal.is_chromatic_accent {
                    pal.accent
                } else {
                    Rgba::hex(0x60A5FA, 1.0)
                };
                let warm_caustic = if pal.is_chromatic_accent {
                    pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.45)
                } else {
                    Rgba::hex(0xDCEBFF, 1.0)
                };
                // Dual-lobe optical skylight refraction clipped strictly to the rounded shell
                // (ZERO square-corner bleed!) so LiquidGlass gleams even over dark app windows!
                c.fill_radial_rr(
                    x,
                    y,
                    w,
                    h,
                    r,
                    x + w * 0.28,
                    y + h * 0.16,
                    (w * 0.46).clamp(110.0, 290.0),
                    aura_col.with_alpha((if pal.is_chromatic_accent { 0.16 } else { 0.11 }) * aura_t),
                    aura_col.with_alpha(0.0),
                );
                c.fill_radial_rr(
                    x,
                    y,
                    w,
                    h,
                    r,
                    x + w * 0.78,
                    y + h * 0.12,
                    (w * 0.36).clamp(90.0, 220.0),
                    warm_caustic.with_alpha(0.075 * aura_t),
                    warm_caustic.with_alpha(0.0),
                );
            }
        }
        ThemeMaterial::GraphiteConsole => {
            // Satin Brushed Anodized Gunmetal Cockpit Chassis (titanium sweep flows continuously into concave ears!)
            let sweep_stops = [
                (0.00, Rgba::hex(0xFFFFFF, 0.014)),
                (0.24, Rgba::hex(0xE8EEF8, 0.072)),
                (0.52, Rgba::hex(0xFFFFFF, 0.008)),
                (0.78, Rgba::hex(0xE8EEF8, 0.054)),
                (1.00, Rgba::hex(0xFFFFFF, 0.012)),
            ];
            if is_bezel {
                c.fill_linear_bezel_notch(x, y, w, h, r, ear, false, &shell_stops);
                c.fill_linear_bezel_notch_horiz(x, y, w, h, r, ear, &sweep_stops);
            } else {
                c.fill_linear_rr(x, y, w, h, r, false, &shell_stops);
                c.fill_linear_rr_horiz(x, y, w, h, r, &sweep_stops);
            }
            if w > 50.0 && h > 14.0 {
                c.push_clip(x + 1.0, y + 1.0, (w - 2.0).max(1.0), (h - 2.0).max(1.0));
                // Ultra-fine procedural brushed metal horizontal micro-grain (skipped mid-morph for silky 360Hz WARP!)
                if !c.is_morphing && inp.expand_t > 0.45 && w > 180.0 && h > 80.0 {
                    let grain_a = ((inp.expand_t - 0.45) / 0.55).clamp(0.0, 1.0) * 0.015;
                    let mut gy = y + 3.0;
                    let max_y = y + h - 3.0;
                    while gy < max_y {
                        c.draw_line(x + 2.0, gy, x + w - 2.0, gy, 1.0, Rgba::hex(0xFFFFFF, grain_a));
                        gy += 4.0;
                    }
                }
                // Collapsed Idle Smart Pill: Signature Porsche/B&O top-center luminous hairline blade!
                let pill_t = (1.0 - inp.expand_t * 2.2).clamp(0.0, 1.0);
                if pill_t > 0.02 && w >= 60.0 && h >= 18.0 {
                    let blade_w = (w * 0.44).clamp(32.0, 110.0);
                    let blade_y = if is_bezel { y + h - 1.5 } else { y + 1.0 };
                    c.draw_fading_hline(
                        x + (w - blade_w) * 0.5,
                        blade_y,
                        blade_w,
                        1.6,
                        pal.accent.with_alpha(0.88 * pill_t),
                    );
                }
                c.pop_clip();
            }
        }
    }

    // Subtle expressive accent atmospheric wash inside shell (Obsidian stays pure #000000 with 0.0 wash!)
    if pal.is_chromatic_accent {
        let wash_a = pal.accent_wash.a * (0.45 + 0.55 * inp.expand_t);
        if wash_a > 0.004 {
            if is_bezel {
                c.fill_bezel_notch(x, y, w, h, r, ear, pal.accent.with_alpha(wash_a));
            } else {
                c.fill_rr(
                    x + 1.0,
                    y + 1.0,
                    (w - 2.0).max(1.0),
                    (h - 2.0).max(1.0),
                    (r - 1.0).max(2.0),
                    pal.accent.with_alpha(wash_a),
                );
            }
        }
    } else if inp.expand_t > 0.35 && inp.active_tab == TabId::Media && inp.media.has_session {
        if let Some((tr, tg, tb)) = inp.media.art_tint {
            let wash_alpha = if pal.uses_gpu_glass { 0.085 } else { 0.042 } * inp.expand_t;
            if is_bezel {
                c.fill_bezel_notch(x, y, w, h, r, ear, Rgba::new(tr, tg, tb, wash_alpha));
            } else {
                c.fill_rr(
                    x + 1.0,
                    y + 1.0,
                    (w - 2.0).max(1.0),
                    (h - 2.0).max(1.0),
                    (r - 1.0).max(2.0),
                    Rgba::new(tr, tg, tb, wash_alpha),
                );
            }
        }
    }

    // Material-specific inner optical meniscus / CNC machined bevels (works on BOTH Floating AND Bezel Notch!)
    if w > 30.0 && h > 14.0 && bl > 0 {
        match pal.material {
            ThemeMaterial::LiquidGlass => {
                let m_top = if bl == 2 { 0.56 } else { 0.24 };
                let m_bot = if bl == 2 { 0.28 } else { 0.10 };
                if is_bezel {
                    c.stroke_linear_bezel_notch(
                        x + 1.0,
                        y,
                        (w - 2.0).max(1.0),
                        (h - 1.0).max(1.0),
                        (r - 1.0).max(2.0),
                        (ear - 1.0).max(2.0),
                        1.0,
                        false,
                        &[
                            (0.00, Rgba::hex(0xFFFFFF, 0.0)),
                            (0.18, Rgba::hex(0xFFFFFF, m_top * 0.60)),
                            (0.55, Rgba::hex(0xFFFFFF, 0.03)),
                            (1.00, Rgba::hex(0xDCEBFF, m_bot)),
                        ],
                    );
                } else {
                    c.stroke_linear_rr(
                        x + 1.0,
                        y + 1.0,
                        (w - 2.0).max(1.0),
                        (h - 2.0).max(1.0),
                        (r - 1.0).max(2.0),
                        1.0,
                        false,
                        &[
                            (0.0, Rgba::hex(0xFFFFFF, m_top * 0.88)),
                            (0.42, Rgba::hex(0xFFFFFF, 0.025)),
                            (1.0, Rgba::hex(0xDCEBFF, m_bot)),
                        ],
                    );
                }
            }
            ThemeMaterial::GraphiteConsole => {
                if is_bezel {
                    c.stroke_linear_bezel_notch(
                        x + 2.0,
                        y,
                        (w - 4.0).max(1.0),
                        (h - 2.0).max(1.0),
                        (r - 2.0).max(2.0),
                        (ear - 1.5).max(2.0),
                        1.0,
                        false,
                        &[
                            (0.00, Rgba::hex(0xE8EEF8, 0.0)),
                            (0.20, Rgba::hex(0xE8EEF8, if bl == 2 { 0.24 } else { 0.11 })),
                            (0.60, Rgba::hex(0xFFFFFF, 0.02)),
                            (1.00, Rgba::hex(0x000000, 0.36)),
                        ],
                    );
                } else {
                    c.stroke_linear_rr(
                        x + 2.0,
                        y + 2.0,
                        (w - 4.0).max(1.0),
                        (h - 4.0).max(1.0),
                        (r - 2.0).max(2.0),
                        1.0,
                        false,
                        &[
                            (0.0, Rgba::hex(0xE8EEF8, if bl == 2 { 0.28 } else { 0.12 })),
                            (0.5, Rgba::hex(0xFFFFFF, 0.015)),
                            (1.0, Rgba::hex(0x000000, 0.42)),
                        ],
                    );
                }
            }
            ThemeMaterial::ObsidianBento => {
                if bl == 2 {
                    let inner_col = if pal.is_chromatic_accent {
                        pal.accent.with_alpha(0.26)
                    } else {
                        Rgba::hex(0xFFFFFF, 0.18)
                    };
                    if is_bezel {
                        c.stroke_linear_bezel_notch(
                            x + 2.0,
                            y,
                            (w - 4.0).max(1.0),
                            (h - 2.0).max(1.0),
                            (r - 2.0).max(2.0),
                            (ear - 1.5).max(2.0),
                            1.0,
                            false,
                            &[
                                (0.00, inner_col.with_alpha(0.0)),
                                (0.16, inner_col),
                                (1.00, inner_col),
                            ],
                        );
                    } else {
                        c.stroke_rr(
                            x + 2.0,
                            y + 2.0,
                            (w - 4.0).max(1.0),
                            (h - 4.0).max(1.0),
                            (r - 2.0).max(2.0),
                            1.0,
                            inner_col,
                        );
                    }
                }
            }
        }
    }

    // Crisp top specular highlight bar (strictly honors RIM BORDER Off/Subtle/Crisp!)
    if w > 40.0 && h > 14.0 && !is_bezel {
        let inset = r.max(10.0);
        if w > inset * 2.0 + 4.0 {
            let spec = pal.specular_top;
            if spec.a > 0.01 {
                if pal.material == ThemeMaterial::LiquidGlass {
                    c.draw_fading_hline(x + inset * 0.6, y + 1.0, w - inset * 1.2, 1.0, spec);
                } else {
                    c.draw_line(x + inset, y + 1.0, x + w - inset, y + 1.0, 1.0, spec);
                }
            }
        }
    }

    // Outer Architectural Rim — DRAMATICALLY distinct across Off (0px) / Subtle (1.0px) / Crisp (2.0px)!
    // In BezelMerge, rim alpha ramps smoothly from 0.0 at y=0 so concave ear tips melt invisibly into the monitor bezel!
    let special_border: Option<Rgba> = if inp.mode == NotchVisualMode::GoalFlash && inp.expand_t < 0.2 {
        Some(pal.emerald.with_alpha(0.92))
    } else if let Some(wt) = inp.focus_finish_wave {
        let env = (1.0 - wt).clamp(0.0, 1.0);
        let wave = (wt * std::f32::consts::TAU * 2.0).sin().abs();
        let col = if inp.focus.is_break() { pal.amber } else { pal.emerald };
        Some(pal.border_outer.mix(col.with_alpha(0.94), (0.35 + 0.60 * wave) * env))
    } else {
        None
    };

    if let Some(border_col) = special_border {
        if border_col.a > 0.01 {
            let sw = if bl == 2 { 2.0 } else { 1.0 };
            if is_bezel {
                c.stroke_linear_bezel_notch(
                    x,
                    y,
                    w,
                    h,
                    r,
                    ear,
                    sw,
                    false,
                    &[
                        (0.00, border_col.with_alpha(0.0)),
                        (0.14, border_col),
                        (1.00, border_col),
                    ],
                );
            } else {
                c.stroke_rr(x, y, w, h, r, sw, border_col);
            }
        }
    } else if bl > 0 && pal.border_outer.a > 0.01 {
        let sw = pal.border_outer_w;
        if pal.material == ThemeMaterial::LiquidGlass {
            let hi = if pal.is_chromatic_accent {
                Rgba::hex(0xFFFFFF, 1.0).mix(pal.accent, 0.26)
            } else {
                Rgba::hex(0xFFFFFF, 1.0)
            };
            let bounce = if pal.is_chromatic_accent {
                Rgba::hex(0xDCEBFF, 1.0).mix(pal.accent, 0.24)
            } else {
                Rgba::hex(0xDCEBFF, 1.0)
            };
            let (a_top, a_side, a_bot) = if bl == 2 {
                (0.86, 0.28, 0.62)
            } else {
                (0.46, 0.14, 0.30)
            };
            if is_bezel {
                c.stroke_linear_bezel_notch(
                    x,
                    y,
                    w,
                    h,
                    r,
                    ear,
                    sw,
                    false,
                    &[
                        (0.00, hi.with_alpha(0.0)),
                        (0.14, hi.with_alpha(a_top * 0.72)),
                        (0.46, Rgba::hex(0xFFFFFF, a_side)),
                        (1.00, bounce.with_alpha(a_bot)),
                    ],
                );
            } else {
                c.stroke_linear_rr(
                    x,
                    y,
                    w,
                    h,
                    r,
                    sw,
                    false,
                    &[
                        (0.00, hi.with_alpha(a_top)),
                        (0.30, Rgba::hex(0xFFFFFF, a_side)),
                        (0.72, Rgba::hex(0xFFFFFF, a_side)),
                        (1.00, bounce.with_alpha(a_bot)),
                    ],
                );
            }
        } else if is_bezel {
            let rim_top = pal
                .border_outer
                .mix(Rgba::hex(0xFFFFFF, 1.0), if bl == 2 { 0.22 } else { 0.12 });
            c.stroke_linear_bezel_notch(
                x,
                y,
                w,
                h,
                r,
                ear,
                sw,
                false,
                &[
                    (0.00, rim_top.with_alpha(0.0)),
                    (0.14, rim_top),
                    (0.60, pal.border_outer),
                    (1.00, pal.border_outer.mix(Rgba::hex(0xFFFFFF, 1.0), 0.10)),
                ],
            );
        } else if pal.material == ThemeMaterial::GraphiteConsole {
            c.stroke_linear_rr(
                x,
                y,
                w,
                h,
                r,
                sw,
                false,
                &[
                    (0.0, pal.border_outer.mix(Rgba::hex(0xFFFFFF, 1.0), if bl == 2 { 0.28 } else { 0.16 })),
                    (0.55, pal.border_outer),
                    (1.0, pal.border_outer.mix(Rgba::hex(0x000000, 1.0), if bl == 2 { 0.16 } else { 0.34 })),
                ],
            );
        } else {
            // Obsidian directional OLED rim (crisp architectural bevel!)
            c.stroke_linear_rr(
                x,
                y,
                w,
                h,
                r,
                sw,
                false,
                &[
                    (0.0, pal.border_outer.mix(Rgba::hex(0xFFFFFF, 1.0), if bl == 2 { 0.18 } else { 0.10 })),
                    (1.0, pal.border_outer.fade(if bl == 2 { 0.62 } else { 0.56 })),
                ],
            );
        }
    }

    // Subtle macOS Bezel Notch hover-peek handle along bottom edge when collapsed & hovered!
    if is_bezel && inp.expand_t < 0.08 && h >= 18.0 {
        let pill_rect = Rect::new(x - ear, y, w + ear * 2.0, h);
        if is_hovered(inp, pill_rect) {
            let cue_w = (w * 0.22).clamp(18.0, 32.0);
            c.fill_rr(
                x + (w - cue_w) * 0.5,
                y + h - 3.0,
                cue_w,
                1.8,
                0.9,
                pal.accent.with_alpha(0.65 * (1.0 - inp.expand_t * 10.0).clamp(0.0, 1.0)),
            );
        }
    }

    // Interactive Multi-Mode Split Island Right Wing Capsule (unified split_vis + genuine GPU blur in Liquid Glass!)
    let compact_alpha = (1.0 - inp.expand_t * 2.4).clamp(0.0, 1.0);
    if let Some(wr) = inp.split_wing_rect {
        if inp.split_vis > 0.02 {
            draw_split_wing_capsule(c, inp, f, wr, inp.split_vis, hits);
        }
    }

    // Clip interior cleanly so nothing overflows during fast 360Hz spring morphs
    c.push_clip(x + 1.0, y + 1.0, (w - 2.0).max(1.0), (h - 2.0).max(1.0));

    if inp.mode == NotchVisualMode::DropZone {
        draw_drop_zone(c, inp, f);
    } else {
        let expanded_alpha = ((inp.expand_t - 0.22) / 0.78).clamp(0.0, 1.0);

        if compact_alpha > 0.01 {
            let cf = f;
            match inp.mode {
                NotchVisualMode::VolumeOsd => draw_compact_volume(c, inp, cf, compact_alpha),
                NotchVisualMode::GoalFlash => {
                    draw_compact_goal_flash(c, inp, cf, compact_alpha, hits)
                }
                NotchVisualMode::MatchReminder => {
                    draw_compact_reminder(c, inp, cf, compact_alpha, hits)
                }
                NotchVisualMode::LiveMatchCompact => {
                    draw_compact_live_match(c, inp, cf, compact_alpha, hits)
                }
                NotchVisualMode::MatchdayCompact => {
                    draw_compact_matchday(c, inp, cf, compact_alpha, hits)
                }
                NotchVisualMode::MediaCompact => {
                    draw_compact_media(c, inp, cf, compact_alpha, hits)
                }
                _ => draw_compact_idle(c, inp, cf, compact_alpha, hits),
            }
        }
        if expanded_alpha > 0.01 {
            let (target_ew, target_eh) = inp.cfg.scale.expanded_size();
            let use_scale_morph = inp.size_morphing
                && inp.expand_t > 0.92
                && target_ew > 1.0
                && target_eh > 1.0
                && ((w - target_ew).abs() > 0.15 || (h - target_eh).abs() > 0.15);

            if use_scale_morph {
                let cx = x + w * 0.5;
                let sx = (w / target_ew).clamp(0.5, 1.6);
                let sy = (h / target_eh).clamp(0.5, 1.6);
                let target_x = cx - target_ew * 0.5;
                let inv_hover = inp
                    .hover_pos
                    .map(|(mx, my)| (cx + (mx - cx) / sx, y + (my - y) / sy));
                let scaled_inp = UiFrameInput {
                    notch_x: target_x,
                    notch_y: y,
                    notch_w: target_ew,
                    notch_h: target_eh,
                    hover_pos: inv_hover,
                    ..*inp
                };
                let hits_start = hits.len();
                c.set_scale_about(cx, y, sx, sy);
                draw_expanded_deck(c, &scaled_inp, f, expanded_alpha, hits);
                c.reset_transform();
                for h_item in &mut hits[hits_start..] {
                    h_item.rect.x = cx + (h_item.rect.x - cx) * sx;
                    h_item.rect.y = y + (h_item.rect.y - y) * sy;
                    h_item.rect.w *= sx;
                    h_item.rect.h *= sy;
                }
            } else {
                draw_expanded_deck(c, inp, f, expanded_alpha, hits);
            }
        }
    }

    // Transient bottom toast pill
    if let Some(msg) = inp.toast {
        if inp.expand_t > 0.5 && w > 80.0 {
            let th = (22.0 * inp.cfg.scale.ui_scale()).round();
            let hi = (w - 32.0).max(48.0);
            let tw = (c.measure_text_width(msg, &f.ui_11) + 28.0).clamp(120.0_f32.min(hi), hi);
            let tx = x + (w - tw) * 0.5;
            let ty = y + h - th - 9.0;
            c.fill_rr(tx, ty, tw, th, th * 0.5, pal.toast_bg);
            c.stroke_rr(tx, ty, tw, th, th * 0.5, 1.0, pal.accent.with_alpha(0.75));
            c.draw_text(
                msg,
                &f.ui_11,
                tx + 8.0,
                ty,
                tw - 16.0,
                th,
                Rgba::hex(0xFFFFFF, 1.0),
                align_center(),
                f.ellipsis_ui_11.as_ref(),
            );
        }
    }

    c.pop_clip();
}

fn format_clock(use_24h: bool, show_seconds: bool) -> String {
    let now = Local::now();
    if use_24h {
        if show_seconds {
            now.format("%H:%M:%S").to_string()
        } else {
            now.format("%H:%M").to_string()
        }
    } else {
        let raw = if show_seconds {
            now.format("%I:%M:%S").to_string()
        } else {
            now.format("%I:%M").to_string()
        };
        raw.strip_prefix('0').unwrap_or(&raw).to_string()
    }
}

/// Truly Multi-Functional Interactive Split Island Right Wing Capsule (`CornerStyle::SplitDual`)!
/// - Genuine GPU Gaussian blur in Liquid Glass (via `CompositionPathGeometry` dual-pill clip!)
/// - Anti-redundancy SmartAuto cascade + 5 manual lock modes (right-click or scroll wheel to cycle!)
/// - Full interactive hit targets (hovering wing does NOT auto-expand main notch!)
fn draw_split_wing_capsule(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    wr: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let bl = pal.border_level;
    let r = (wr.h * 0.5).min(wr.w * 0.5);
    let kind = resolve_split_wing_kind(
        inp.cfg,
        inp.mode,
        inp.media,
        inp.audio,
        inp.focus,
        inp.sport,
        inp.system,
        inp.shelf_items.len(),
    );
    let wing_hov = is_hovered(inp, wr);

    // 1. Subtle drop shadow for non-glass themes
    if !pal.uses_gpu_glass {
        c.fill_rr(
            wr.x - 1.0,
            wr.y + 1.5,
            wr.w + 2.0,
            wr.h + 2.0,
            r + 1.0,
            pal.shadow_col.with_alpha(0.28 * alpha),
        );
    }

    // 2. Material-native wing shell body (exact match to main pill!)
    match pal.material {
        ThemeMaterial::ObsidianBento => {
            c.fill_rr(wr.x, wr.y, wr.w, wr.h, r, pal.bg_shell.fade(alpha));
        }
        ThemeMaterial::LiquidGlass => {
            // Live GPU vibrancy blur shines directly behind this capsule — apply delicate Tahoe satin tint!
            let top_col = pal.bg_shell_top.mix(Rgba::hex(0xD8E6FA, 0.22), 1.0).fade(alpha);
            let bot_col = pal.bg_shell_bot.mix(Rgba::hex(0x0E1522, 0.28), 1.0).fade(alpha);
            c.fill_linear_rr(wr.x, wr.y, wr.w, wr.h, r, false, &[(0.0, top_col), (1.0, bot_col)]);
            c.fill_linear_rr(
                wr.x,
                wr.y,
                wr.w,
                wr.h,
                r,
                true,
                &[
                    (0.0, Rgba::hex(0xFFFFFF, (if wing_hov { 0.28 } else { 0.20 }) * alpha)),
                    (1.0, Rgba::hex(0xDCEBFF, 0.06 * alpha)),
                ],
            );
        }
        ThemeMaterial::GraphiteConsole => {
            c.fill_linear_rr(
                wr.x,
                wr.y,
                wr.w,
                wr.h,
                r,
                false,
                &[(0.0, pal.bg_shell_top.fade(alpha)), (1.0, pal.bg_shell_bot.fade(alpha))],
            );
            c.fill_linear_rr_horiz(
                wr.x,
                wr.y,
                wr.w,
                wr.h,
                r,
                &[
                    (0.0, Rgba::hex(0xFFFFFF, 0.015 * alpha)),
                    (0.45, Rgba::hex(0xE8EEF8, 0.065 * alpha)),
                    (1.0, Rgba::hex(0xFFFFFF, 0.015 * alpha)),
                ],
            );
            // Signature top-center hairline cockpit blade on Graphite wing
            let bw = (wr.w * 0.42).clamp(16.0, 38.0);
            let b_col = if kind == SplitWingResolved::MicMuted { pal.danger } else { pal.accent };
            c.draw_fading_hline(wr.x + (wr.w - bw) * 0.5, wr.y + 1.0, bw, 1.4, b_col.with_alpha(0.84 * alpha));
        }
    }

    // 3. Semantic interior tint (subtle only — NO muddy crimson wash on MicMuted!)
    if kind == SplitWingResolved::CaffeineActive {
        c.fill_rr(wr.x + 1.0, wr.y + 1.0, (wr.w - 2.0).max(1.0), (wr.h - 2.0).max(1.0), (r - 1.0).max(2.0), pal.amber.with_alpha(0.10 * alpha));
    }

    // 4. Architectural Rim honoring BorderLevel (0/1/2) — ZERO harsh red outline on MicMuted!
    let special_rim = match kind {
        SplitWingResolved::SportLive => Some(pal.emerald.with_alpha(0.76 * alpha)),
        SplitWingResolved::CaffeineActive => Some(pal.amber.with_alpha(0.68 * alpha)),
        _ => None,
    };
    if let Some(rc) = special_rim {
        c.stroke_rr(wr.x, wr.y, wr.w, wr.h, r, if bl == 2 { 2.0 } else { 1.0 }, rc);
    } else if bl > 0 && pal.border_outer.a > 0.01 {
        let sw = pal.border_outer_w;
        if pal.material == ThemeMaterial::LiquidGlass {
            let (a0, a1, a2) = if bl == 2 { (0.84, 0.26, 0.58) } else { (0.44, 0.14, 0.28) };
            c.stroke_linear_rr(
                wr.x,
                wr.y,
                wr.w,
                wr.h,
                r,
                sw,
                false,
                &[
                    (0.0, Rgba::hex(0xFFFFFF, a0 * alpha)),
                    (0.5, Rgba::hex(0xFFFFFF, a1 * alpha)),
                    (1.0, Rgba::hex(0xDCEBFF, a2 * alpha)),
                ],
            );
        } else {
            let rim_col = if wing_hov {
                pal.accent_border.with_alpha((if bl == 2 { 0.85 } else { 0.55 }) * alpha)
            } else {
                pal.border_outer.fade(alpha)
            };
            c.stroke_rr(wr.x, wr.y, wr.w, wr.h, r, sw, rim_col);
        }
    }

    // 5. Render Interactive Wing Module Content & Register Real Full-Height Flush HitTargets!
    let cy = wr.y + wr.h * 0.5;
    let btn_pad = 3.0;
    let btn_h = (wr.h - btn_pad * 2.0).max(16.0);
    let btn_r = inp.cfg.card_style.control_radius(btn_h).min(btn_h * 0.5);

    c.push_clip(wr.x + 1.0, wr.y + 1.0, (wr.w - 2.0).max(1.0), (wr.h - 2.0).max(1.0));
    match kind {
        SplitWingResolved::MicMuted => {
            if wing_hov {
                c.fill_rr(wr.x + 2.0, wr.y + 2.0, wr.w - 4.0, wr.h - 4.0, (r - 2.0).max(2.0), Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            // Refined Apple Dynamic Island muted indicator: clean glowing red emblem strictly behind icon + crisp white MUTED!
            let ico_cx = wr.x + 14.5;
            let badge_r = (wr.h * 0.34).clamp(7.5, 9.5);
            c.fill_circle(ico_cx, cy, badge_r, pal.danger.with_alpha((if wing_hov { 0.30 } else { 0.22 }) * alpha));
            draw_mic_icon(c, ico_cx, cy, 0.68, true, pal.danger.fade(alpha));
            c.draw_tracked_label(
                "MUTED",
                &f.focus_label,
                wr.x + 25.0,
                wr.y,
                (wr.w - 31.0).max(20.0),
                wr.h,
                Rgba::hex(0xFFFFFF, 0.94 * alpha),
                align_center(),
                0.7,
                None,
            );
            hits.push(HitTarget {
                rect: wr,
                action: UiAction::QuickMicMute,
            });
        }

        SplitWingResolved::MediaTransport => {
            // 3 independent hoverable hardware transport controls: [Prev | Play/Pause | Next]!
            let slot_w = (wr.w / 3.0).max(18.0);
            let bw = ((wr.w - btn_pad * 2.0) / 3.0).max(18.0);
            let slots = [
                (0, UiAction::MediaPrev),
                (1, UiAction::MediaPlayPause),
                (2, UiAction::MediaNext),
            ];
            for (i, act) in slots {
                let hit_r = Rect::new(wr.x + i as f32 * slot_w, wr.y, slot_w, wr.h);
                let br = Rect::new(wr.x + btn_pad + i as f32 * bw, wr.y + btn_pad, bw, btn_h);
                let hov = is_hovered(inp, hit_r);
                if hov {
                    c.fill_rr(br.x, br.y, br.w, br.h, btn_r, Rgba::hex(0xFFFFFF, 0.14 * alpha));
                }
                let bx = br.x + br.w * 0.5;
                let col = if i == 1 && inp.media.is_playing {
                    pal.accent
                } else if hov {
                    pal.text_primary
                } else {
                    pal.text_secondary
                }
                .fade(alpha);
                match i {
                    0 => draw_prev_icon(c, bx, cy, 0.72, col),
                    1 => draw_play_pause_icon(c, bx, cy, 0.76, inp.media.is_playing, col),
                    _ => draw_next_icon(c, bx, cy, 0.72, col),
                }
                hits.push(HitTarget { rect: hit_r, action: act });
            }
        }

        SplitWingResolved::MediaPlayEq => {
            let split_x = wr.x + (wr.w * 0.46).max(24.0);
            let hit_l = Rect::new(wr.x, wr.y, (split_x - wr.x).max(20.0), wr.h);
            let hit_r = Rect::new(split_x, wr.y, (wr.x + wr.w - split_x).max(20.0), wr.h);
            let left_r = Rect::new(wr.x + btn_pad, wr.y + btn_pad, (hit_l.w - btn_pad).max(18.0), btn_h);
            let right_r = Rect::new(split_x, wr.y + btn_pad, (hit_r.w - btn_pad).max(18.0), btn_h);
            if is_hovered(inp, hit_l) {
                c.fill_rr(left_r.x, left_r.y, left_r.w, left_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.14 * alpha));
            }
            if is_hovered(inp, hit_r) {
                c.fill_rr(right_r.x, right_r.y, right_r.w, right_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            draw_play_pause_icon(
                c,
                left_r.x + left_r.w * 0.5,
                cy,
                0.72,
                inp.media.is_playing,
                pal.text_primary.fade(alpha),
            );
            let eq_lvls = if inp.media.is_playing && !inp.media.is_app_muted {
                [inp.audio.eq_bars[0], inp.audio.eq_bars[2], inp.audio.eq_bars[4]]
            } else {
                [0.14; 3]
            };
            draw_theme_eq_bars(
                c,
                pal,
                right_r.x + (right_r.w - 13.0) * 0.5,
                cy,
                2.2,
                4.5,
                11.0,
                &eq_lvls,
                pal.accent.fade(alpha),
            );
            hits.push(HitTarget { rect: hit_l, action: UiAction::MediaPlayPause });
            hits.push(HitTarget { rect: hit_r, action: UiAction::ExpandToTab(TabId::Media) });
        }

        SplitWingResolved::FocusPlayPauseTime | SplitWingResolved::FocusRingTime => {
            let left_w = (wr.h - 2.0).clamp(24.0, 28.0);
            let split_x = wr.x + left_w;
            let hit_l = Rect::new(wr.x, wr.y, left_w, wr.h);
            let hit_r = Rect::new(split_x, wr.y, (wr.x + wr.w - split_x).max(26.0), wr.h);
            let left_r = Rect::new(wr.x + btn_pad, wr.y + btn_pad, (left_w - btn_pad).max(18.0), btn_h);
            let right_r = Rect::new(split_x, wr.y + btn_pad, (hit_r.w - btn_pad).max(24.0), btn_h);
            if is_hovered(inp, hit_l) {
                c.fill_rr(left_r.x, left_r.y, left_r.w, left_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.14 * alpha));
            }
            if is_hovered(inp, hit_r) {
                c.fill_rr(right_r.x, right_r.y, right_r.w, right_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            let lcx = left_r.x + left_r.w * 0.5;
            if let Some(pv) = inp.focus.pill_view() {
                let col = if pv.is_break { pal.amber } else { pal.accent };
                if kind == SplitWingResolved::FocusPlayPauseTime {
                    draw_play_pause_icon(c, lcx, cy, 0.68, pv.running, col.fade(alpha));
                } else {
                    let ring_r = (btn_h * 0.36).clamp(6.0, 8.5);
                    c.stroke_circle(lcx, cy, ring_r, 1.8, pal.track_bg.fade(alpha));
                    c.draw_arc_progress(lcx, cy, ring_r, pv.progress(), 1.8, col.fade(alpha));
                }
                c.draw_text(
                    &pv.formatted(),
                    &f.mono_11_semi,
                    right_r.x,
                    wr.y,
                    right_r.w - 3.0,
                    wr.h,
                    if pv.running { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                    align_center(),
                    None,
                );
            } else {
                let ring_r = (btn_h * 0.36).clamp(6.0, 8.5);
                c.stroke_circle(lcx, cy, ring_r, 1.6, pal.accent.with_alpha(0.55 * alpha));
                draw_play_pause_icon(c, lcx + 0.5, cy, 0.45, false, pal.accent.fade(alpha));
                let mins_lbl = format!("{}m", inp.focus.duration_mins());
                c.draw_text(
                    &mins_lbl,
                    &f.mono_11_semi,
                    right_r.x,
                    wr.y,
                    right_r.w - 3.0,
                    wr.h,
                    pal.text_secondary.fade(alpha),
                    align_center(),
                    None,
                );
            }
            hits.push(HitTarget { rect: hit_l, action: UiAction::FocusToggle });
            hits.push(HitTarget { rect: hit_r, action: UiAction::ExpandToTab(TabId::Focus) });
        }

        SplitWingResolved::SportLive | SplitWingResolved::SportNext => {
            if wing_hov {
                c.fill_rr(wr.x + 2.0, wr.y + 2.0, wr.w - 4.0, wr.h - 4.0, (r - 2.0).max(2.0), Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            let ico_sz = (wr.h - 10.0).clamp(15.0, 19.0).round();
            draw_club_crest_or_badge(
                c,
                pal,
                f,
                &sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id),
                &inp.sport.team_abbr,
                0x3B4254,
                wr.x + 7.0,
                cy - ico_sz * 0.5,
                ico_sz,
                alpha,
            );
            let txt = if let Some(ref lv) = inp.sport.live_match {
                format!("{}-{} {}", lv.home_score, lv.away_score, lv.live_clock_badge())
            } else if let Some(ref ft) = inp.sport.recent_ft_match {
                format!("{}-{} FT", ft.home_score, ft.away_score)
            } else if let Some(next) = inp.sport.upcoming.first() {
                next.short_local_date(inp.cfg.use_24h_clock)
            } else {
                "Sport".to_string()
            };
            let tc = if inp.sport.live_match.is_some() { pal.emerald } else { pal.text_primary };
            c.draw_text(
                &txt,
                &f.mono_10,
                wr.x + ico_sz + 10.0,
                wr.y,
                (wr.w - ico_sz - 16.0).max(20.0),
                wr.h,
                tc.fade(alpha),
                align_center(),
                f.ellipsis_mono_10.as_ref(),
            );
            hits.push(HitTarget { rect: wr, action: UiAction::ExpandToTab(TabId::Sport) });
        }

        SplitWingResolved::ShelfBadge => {
            if wing_hov {
                c.fill_rr(wr.x + 2.0, wr.y + 2.0, wr.w - 4.0, wr.h - 4.0, (r - 2.0).max(2.0), pal.accent_soft.fade(alpha));
            }
            draw_tab_icon(c, TabId::Shelf, wr.x + 17.0, cy, 0.85, pal.accent.fade(alpha));
            let cnt = format!("{}", inp.shelf_items.len());
            c.draw_text(&cnt, &f.mono_11_semi, wr.x + 25.0, wr.y, wr.w - 31.0, wr.h, pal.text_primary.fade(alpha), align_center(), None);
            hits.push(HitTarget { rect: wr, action: UiAction::ExpandToTab(TabId::Shelf) });
        }

        SplitWingResolved::CaffeineActive => {
            if wing_hov {
                c.fill_rr(wr.x + 2.0, wr.y + 2.0, wr.w - 4.0, wr.h - 4.0, (r - 2.0).max(2.0), pal.amber.with_alpha(0.14 * alpha));
            }
            draw_coffee_mug_icon(c, wr.x + 17.0, cy, 0.74, true, pal.amber.fade(alpha));
            c.draw_tracked_label("AWAKE", &f.focus_label, wr.x + 25.0, wr.y, wr.w - 31.0, wr.h, pal.amber.fade(alpha), align_center(), 0.5, None);
            hits.push(HitTarget { rect: wr, action: UiAction::QuickCaffeine });
        }

        SplitWingResolved::SystemCompact => {
            let mug_w = 27.0;
            let split_x = (wr.x + wr.w - mug_w).max(wr.x + 48.0);
            let hit_l = Rect::new(wr.x, wr.y, (split_x - wr.x).max(44.0), wr.h);
            let hit_m = Rect::new(split_x, wr.y, (wr.x + wr.w - split_x).max(22.0), wr.h);
            let left_r = Rect::new(wr.x + btn_pad, wr.y + btn_pad, (hit_l.w - btn_pad).max(40.0), btn_h);
            let mug_r = Rect::new(split_x, wr.y + btn_pad, (hit_m.w - btn_pad).max(18.0), btn_h);
            if is_hovered(inp, hit_l) {
                c.fill_rr(left_r.x, left_r.y, left_r.w, left_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            if is_hovered(inp, hit_m) {
                c.fill_rr(mug_r.x, mug_r.y, mug_r.w, mug_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.14 * alpha));
            }
            let txt = format!("{:.0}% · {:.0}%", inp.system.cpu_pct, inp.system.ram_pct);
            c.draw_text(&txt, &f.mono_10, left_r.x + 2.0, wr.y, left_r.w - 4.0, wr.h, pal.text_primary.fade(alpha), align_center(), None);
            c.draw_line(mug_r.x, cy - 5.5, mug_r.x, cy + 5.5, 1.0, Rgba::hex(0xFFFFFF, 0.12 * alpha));
            draw_coffee_mug_icon(
                c,
                mug_r.x + mug_r.w * 0.5 + 1.0,
                cy,
                0.68,
                inp.system.caffeine_on,
                if inp.system.caffeine_on { pal.amber } else { pal.text_muted }.fade(alpha),
            );
            hits.push(HitTarget { rect: hit_m, action: UiAction::QuickCaffeine });
            hits.push(HitTarget { rect: hit_l, action: UiAction::ExpandToTab(TabId::System) });
        }

        SplitWingResolved::MicAudioPair => {
            let mid = wr.x + wr.w * 0.42;
            let hit_mic = Rect::new(wr.x, wr.y, (mid - wr.x).max(22.0), wr.h);
            let hit_vol = Rect::new(mid, wr.y, (wr.x + wr.w - mid).max(28.0), wr.h);
            let mic_r = Rect::new(wr.x + btn_pad, wr.y + btn_pad, (hit_mic.w - btn_pad).max(18.0), btn_h);
            let vol_r = Rect::new(mid + 1.0, wr.y + btn_pad, (hit_vol.w - btn_pad - 1.0).max(24.0), btn_h);
            if is_hovered(inp, hit_mic) {
                c.fill_rr(mic_r.x, mic_r.y, mic_r.w, mic_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.12 * alpha));
            }
            if is_hovered(inp, hit_vol) {
                c.fill_rr(vol_r.x, vol_r.y, vol_r.w, vol_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.12 * alpha));
            }
            draw_mic_icon(
                c,
                mic_r.x + mic_r.w * 0.5,
                cy,
                0.70,
                inp.audio.mic_muted,
                if inp.audio.mic_muted { pal.danger } else { pal.text_primary }.fade(alpha),
            );
            c.draw_line(mid, cy - 5.5, mid, cy + 5.5, 1.0, Rgba::hex(0xFFFFFF, 0.13 * alpha));
            let pct = if inp.audio.muted {
                "MUTE".to_string()
            } else {
                format!("{}%", (inp.audio.volume * 100.0).round() as i32)
            };
            c.draw_text(
                &pct,
                &f.mono_10,
                vol_r.x,
                wr.y,
                vol_r.w,
                wr.h,
                if inp.audio.muted { pal.danger } else { pal.text_secondary }.fade(alpha),
                align_center(),
                None,
            );
            hits.push(HitTarget { rect: hit_mic, action: UiAction::QuickMicMute });
            hits.push(HitTarget { rect: hit_vol, action: UiAction::AudioToggleMute });
        }

        SplitWingResolved::IdleDualUtility => {
            // Calm Desktop Dual Utility Capsule: Left = 1-Click Mic Mute | Right = Smart Quick Slot (Media Play / Sport Crest / Awake Mug)!
            // Full-height flush HitTargets eliminate the 3px dead gutter so clicking ANYWHERE on the left half toggles Mic Mute reliably!
            let mid = wr.x + wr.w * 0.5;
            let hit_l = Rect::new(wr.x, wr.y, wr.w * 0.5, wr.h);
            let hit_r = Rect::new(mid, wr.y, wr.w * 0.5, wr.h);
            let half = (wr.w - btn_pad * 2.0 - 1.0) * 0.5;
            let left_r = Rect::new(wr.x + btn_pad, wr.y + btn_pad, half, btn_h);
            let right_r = Rect::new(left_r.x + half + 1.0, wr.y + btn_pad, half, btn_h);
            let l_hov = is_hovered(inp, hit_l);
            let r_hov = is_hovered(inp, hit_r);
            if l_hov {
                c.fill_rr(left_r.x, left_r.y, left_r.w, left_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.13 * alpha));
            }
            if r_hov {
                c.fill_rr(right_r.x, right_r.y, right_r.w, right_r.h, btn_r, Rgba::hex(0xFFFFFF, 0.13 * alpha));
            }
            draw_mic_icon(
                c,
                left_r.x + left_r.w * 0.5,
                cy,
                0.70,
                inp.audio.mic_muted,
                if inp.audio.mic_muted {
                    pal.danger
                } else if l_hov {
                    pal.text_primary
                } else {
                    pal.text_secondary
                }
                .fade(alpha),
            );
            c.draw_line(
                mid,
                cy - 5.5,
                mid,
                cy + 5.5,
                1.0,
                Rgba::hex(0xFFFFFF, 0.13 * alpha),
            );
            let rcx = right_r.x + right_r.w * 0.5;
            let right_act = if inp.cfg.tab_media && inp.media.has_session {
                draw_play_pause_icon(
                    c,
                    rcx,
                    cy,
                    0.70,
                    inp.media.is_playing,
                    if r_hov { pal.accent } else { pal.text_secondary }.fade(alpha),
                );
                UiAction::MediaPlayPause
            } else if inp.cfg.tab_sport
                && !inp.sport.team_id.is_empty()
                && c.sport_logo_avg_lum(&sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id)).is_some()
            {
                let ico_sz = (btn_h - 4.0).clamp(14.0, 18.0).round();
                draw_club_crest_or_badge(
                    c,
                    pal,
                    f,
                    &sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id),
                    &inp.sport.team_abbr,
                    0x3B4254,
                    rcx - ico_sz * 0.5,
                    cy - ico_sz * 0.5,
                    ico_sz,
                    alpha,
                );
                UiAction::ExpandToTab(TabId::Sport)
            } else {
                draw_coffee_mug_icon(
                    c,
                    rcx,
                    cy,
                    0.70,
                    inp.system.caffeine_on,
                    if inp.system.caffeine_on {
                        pal.amber
                    } else if r_hov {
                        pal.text_primary
                    } else {
                        pal.text_secondary
                    }
                    .fade(alpha),
                );
                UiAction::QuickCaffeine
            };
            hits.push(HitTarget { rect: hit_l, action: UiAction::QuickMicMute });
            hits.push(HitTarget { rect: hit_r, action: right_act });
        }
    }
    c.pop_clip();
}

/// Helper: draws a crisp concentric right-side Mic-Muted medallion across collapsed pill modes
/// whenever Mic is muted and NOT already handled by the Split Island wing! Returns remaining right width consumed.
fn draw_collapsed_mic_badge(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) -> f32 {
    if !inp.audio.mic_muted || inp.split_wing_rect.is_some() {
        return 0.0;
    }
    let pad = if h >= 33.0 {
        5.0
    } else if h >= 30.0 {
        4.5
    } else {
        4.0
    };
    let badge_d = (h - pad * 2.0).clamp(19.0, 24.0).round();
    let bx = (x + w - badge_d - pad).round();
    let by = (y + (h - badge_d) * 0.5).round();
    let br = Rect::new(bx, by, badge_d, badge_d);
    let hov = is_hovered(inp, br);
    let rad = badge_d * 0.5;
    // Deep matte ruby recess matching the showcase pill on BOTH Obsidian OLED and Liquid Glass
    let core_bg = if inp.pal.uses_gpu_glass {
        Rgba::hex(0x2E0A14, (if hov { 0.72 } else { 0.56 }) * alpha)
    } else {
        Rgba::hex(0x360C16, (if hov { 0.92 } else { 0.78 }) * alpha)
    };
    c.fill_rr(bx, by, badge_d, badge_d, rad, core_bg);
    if hov {
        c.stroke_rr(
            bx + 0.4,
            by + 0.4,
            badge_d - 0.8,
            badge_d - 0.8,
            rad - 0.4,
            0.85,
            inp.pal.danger.with_alpha(0.48 * alpha),
        );
    } else if inp.pal.uses_gpu_glass {
        c.stroke_rr(
            bx + 0.4,
            by + 0.4,
            badge_d - 0.8,
            badge_d - 0.8,
            rad - 0.4,
            0.7,
            inp.pal.danger.with_alpha(0.20 * alpha),
        );
    }
    let mic_s = (badge_d / 22.0 * 0.92).clamp(0.82, 1.02);
    let knockout_bg = core_bg.with_alpha(0.96 * alpha);
    draw_mic_icon_crisp(
        c,
        (bx + badge_d * 0.5).round(),
        (by + badge_d * 0.5).round(),
        mic_s,
        true,
        inp.pal.danger.mix(Rgba::hex(0xFFFFFF, 1.0), 0.08).fade(alpha),
        Some(knockout_bg),
    );
    hits.push(HitTarget {
        rect: br,
        action: UiAction::QuickMicMute,
    });
    badge_d + pad + 4.0
}

/// Helper: draws a crisp, generously proportioned Awake (Caffeinate) mug on the left cap of the collapsed pill.
/// At rest, renders pure glowing amber coffee silhouette (zero heavy box); on hover, reveals soft amber feedback & 1-click toggle.
fn draw_collapsed_caffeine_mug(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    cx: f32,
    cy: f32,
    h: f32,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pad = (h * 0.13).round().clamp(3.0, 4.5);
    let hit_d = (h - pad * 2.0).clamp(20.0, 26.0).round();
    let hr = Rect::new((cx - hit_d * 0.5).round(), (cy - hit_d * 0.5).round(), hit_d, hit_d);
    let hov = is_hovered(inp, hr);
    if hov {
        c.fill_rr(
            hr.x,
            hr.y,
            hr.w,
            hr.h,
            hit_d * 0.5,
            inp.pal.amber.with_alpha(0.22 * alpha),
        );
    }
    let mug_s = (h / 30.0 * 0.96).clamp(0.86, 1.12);
    let col = if hov {
        inp.pal.amber.mix(Rgba::hex(0xFFFFFF, 1.0), 0.16)
    } else {
        inp.pal.amber
    };
    draw_coffee_mug_icon(c, cx.round(), (cy - 0.35 * mug_s).round(), mug_s, true, col.fade(alpha));
    hits.push(HitTarget {
        rect: hr,
        action: UiAction::QuickCaffeine,
    });
}

fn draw_compact_idle(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;

    // 0. Stealth Line (`MinimalBar`) stays ultra-stealth EVEN when Focus or Media is active!
    if inp.cfg.idle_style == crate::config::IdleStyle::MinimalBar {
        let pill_r = Rect::new(inp.notch_x, inp.notch_y, w, inp.notch_h);
        let hov = is_hovered(inp, pill_r);
        let bar_w = if hov { (w * 0.58).clamp(34.0, 52.0) } else { (w * 0.44).clamp(26.0, 42.0) };
        let bx = x + (w - bar_w) * 0.5;
        let by = inp.notch_y + (inp.notch_h - 2.4) * 0.5;
        if let Some(pv) = inp.focus.pill_view() {
            let rem = pv.remaining_fraction().clamp(0.0, 1.0);
            let fcol = if pv.is_break { pal.amber } else { pal.accent };
            c.fill_rr(bx, by, bar_w, 2.4, 1.2, pal.track_bg.with_alpha(0.55 * alpha));
            if rem > 0.01 {
                c.fill_rr(bx, by, (bar_w * rem).max(3.0), 2.4, 1.2, fcol.fade(alpha));
            }
        } else if inp.cfg.tab_media && inp.media.has_session && inp.media.is_playing {
            draw_theme_eq_bars(
                c,
                pal,
                x + (w - 22.0) * 0.5,
                inp.notch_y + inp.notch_h * 0.5,
                2.2,
                4.8,
                6.0,
                &inp.audio.eq_bars,
                pal.accent.fade(alpha),
            );
        } else {
            let col = if inp.audio.mic_muted { pal.danger } else { pal.accent };
            c.fill_rr(bx, by, bar_w, 2.4, 1.2, col.with_alpha((if hov { 0.96 } else { 0.78 }) * alpha));
        }
        hits.push(HitTarget {
            rect: pill_r,
            action: UiAction::ExpandToTab(inp.active_tab),
        });
        return;
    }

    if let Some(pv) = inp.focus.pill_view() {
        let is_paused = !pv.running && !pv.finished && pv.has_elapsed;
        let is_break = pv.is_break;
        let fill_col = if is_break { pal.amber } else { pal.accent };

        // 1. COMPLETION CELEBRATION WAVE
        if pv.finished {
            let done_col = if is_break { pal.amber } else { pal.emerald };
            if let Some(wt) = inp.focus_finish_wave {
                let env = (1.0 - wt).clamp(0.0, 1.0);
                for ring_i in 0..2 {
                    let phase = (wt * 2.1 - ring_i as f32 * 0.36).clamp(0.0, 1.0);
                    if phase > 0.0 && phase < 1.0 {
                        let rad = (w * 0.65) * phase;
                        let a = (1.0 - phase) * 0.42 * env * alpha;
                        c.fill_radial_circle(
                            x + w * 0.5,
                            y + h * 0.5,
                            rad.max(4.0),
                            done_col.with_alpha(a),
                            done_col.with_alpha(0.0),
                        );
                    }
                }
                let wash_a = (0.16 + 0.14 * (wt * std::f32::consts::TAU * 2.0).sin().abs()) * env * alpha;
                c.fill_rr(x + 2.0, inp.notch_y + 2.0, (w - 4.0).max(2.0), (inp.notch_h - 4.0).max(2.0), (inp.radius - 2.0).max(3.0), done_col.with_alpha(wash_a));
            } else {
                c.fill_rr(x + 2.0, inp.notch_y + 2.0, (w - 4.0).max(2.0), (inp.notch_h - 4.0).max(2.0), (inp.radius - 2.0).max(3.0), done_col.with_alpha(0.14 * alpha));
            }
            let done_lbl = if is_break {
                "BREAK DONE".to_string()
            } else {
                format!("DONE · +{}M", pv.duration_mins())
            };
            c.draw_tracked_label(
                &done_lbl,
                &f.focus_label,
                x + 6.0,
                y,
                (w - 12.0).max(20.0),
                h,
                done_col.mix(pal.text_primary, 0.35).fade(alpha),
                align_center(),
                0.75,
                None,
            );
            hits.push(HitTarget {
                rect: Rect::new(x, inp.notch_y, w, inp.notch_h),
                action: UiAction::ExpandToTab(TabId::Focus),
            });
            return;
        }

        // 2. SIGNATURE DRAINING NOTCH BAR + Hover MM:SS Time-Peek!
        if inp.cfg.focus_pill_liquid_bar {
            let pill_r = Rect::new(x, inp.notch_y, w, inp.notch_h);
            let hov = is_hovered(inp, pill_r);
            let inset = 3.0;
            let ix = x + inset;
            let iy = inp.notch_y + inset;
            let iw = (w - inset * 2.0).max(8.0);
            let ih = (inp.notch_h - inset * 2.0).max(6.0);
            let ir_hi = (ih * 0.5).max(1.0);
            let ir = (inp.radius - inset).clamp(3.0_f32.min(ir_hi), ir_hi);
            let rem = pv.remaining_fraction().clamp(0.0, 1.0);

            c.fill_rr(ix, iy, iw, ih, ir, pal.track_bg.with_alpha(0.32 * alpha));

            let fill_w = (iw * rem).clamp(0.0, iw.max(0.0));
            if fill_w > 0.5 {
                let bar_alpha = if is_paused {
                    0.28 * alpha
                } else if hov {
                    0.55 * alpha
                } else {
                    0.94 * alpha
                };
                c.push_clip(ix, iy, fill_w, ih);
                c.fill_rr(ix, iy, iw, ih, ir, fill_col.with_alpha(bar_alpha));
                if !is_paused {
                    c.fill_rr(ix, iy, iw, (ih * 0.42).max(2.0), ir, Rgba::hex(0xFFFFFF, 0.16 * alpha));
                }
                c.pop_clip();

                if !is_paused && fill_w > 4.0 && fill_w < iw - 2.0 {
                    c.draw_line(
                        ix + fill_w - 0.5,
                        iy + 2.5,
                        ix + fill_w - 0.5,
                        iy + ih - 2.5,
                        1.4,
                        Rgba::hex(0xFFFFFF, 0.62 * alpha),
                    );
                }
            }

            if hov {
                // Hovering draining bar smoothly peeks exact remaining time over subtle scrim!
                let txt = pv.formatted();
                let scrim_w = 50.0;
                c.fill_rr(
                    x + (w - scrim_w) * 0.5,
                    iy + 1.0,
                    scrim_w,
                    (ih - 2.0).max(10.0),
                    (ih - 2.0) * 0.5,
                    Rgba::hex(0x000000, 0.52 * alpha),
                );
                c.draw_text(&txt, &f.mono_11_semi, x, y, w, h, Rgba::hex(0xFFFFFF, 0.96 * alpha), align_center(), None);
            } else if is_paused {
                let pcx = (x + w * 0.5).round();
                let pcy = (y + h * 0.5).round();
                let bh = 8.0;
                let bw = 2.2;
                let gap = 3.2;
                c.fill_rr(pcx - bw - gap * 0.5, pcy - bh * 0.5, bw, bh, 1.0, pal.text_primary.with_alpha(0.92 * alpha));
                c.fill_rr(pcx + gap * 0.5, pcy - bh * 0.5, bw, bh, 1.0, pal.text_primary.with_alpha(0.92 * alpha));
            }

            hits.push(HitTarget {
                rect: pill_r,
                action: UiAction::ExpandToTab(TabId::Focus),
            });
            return;
        }

        // 3. CLASSIC DIGITS MODE (uses theme EQ bars + Spacious unlocks tag chip + global Mic badge!)
        let mic_extra = draw_collapsed_mic_badge(c, inp, x, y, w, h, alpha, hits);
        let eff_w = (w - mic_extra).max(60.0);
        let dot_col = if is_paused { pal.text_secondary } else { fill_col };
        let with_eq =
            inp.cfg.tab_media && inp.media.has_session && inp.media.is_playing && eff_w > 128.0;

        let bar_inset = (inp.radius * 0.72).clamp(12.0, 20.0);
        let bar_w = (eff_w - bar_inset * 2.0).max(20.0);
        let rem = pv.remaining_fraction().clamp(0.0, 1.0);
        c.fill_rr(x + bar_inset, inp.notch_y + inp.notch_h - 3.2, bar_w, 1.5, 0.75, pal.track_bg.with_alpha(0.45 * alpha));
        if rem > 0.005 {
            c.fill_rr(
                x + bar_inset,
                inp.notch_y + inp.notch_h - 3.2,
                (bar_w * rem).max(3.0),
                1.5,
                0.75,
                dot_col.fade(if is_paused { alpha * 0.55 } else { alpha }),
            );
        }

        let txt = if inp.cfg.scale == NotchScale::Wide && !is_break {
            let short_tag = inp.focus.current_tag().split_whitespace().next().unwrap_or("Focus");
            format!("{} · {}", short_tag, pv.formatted())
        } else {
            pv.formatted()
        };
        let txt_col = if is_paused { pal.text_secondary } else { pal.text_primary };
        let cy_opt = (y + h * 0.5).round();
        if with_eq {
            if is_paused {
                c.fill_rr(x + 13.0, cy_opt - 4.0, 2.0, 8.0, 0.9, dot_col.fade(alpha));
                c.fill_rr(x + 16.5, cy_opt - 4.0, 2.0, 8.0, 0.9, dot_col.fade(alpha));
            } else {
                c.fill_circle(x + 15.5, cy_opt, 3.0, dot_col.fade(alpha));
            }
            let eq_x = x + eff_w - 25.0;
            c.draw_text(
                &txt,
                &f.mono_12_semi,
                x + 25.0,
                y - 0.5,
                (eq_x - x - 29.0).max(40.0),
                h,
                txt_col.fade(alpha),
                align_left(),
                f.ellipsis_ui_12.as_ref(),
            );
            draw_theme_eq_bars(
                c,
                pal,
                eq_x,
                cy_opt,
                2.4,
                4.5,
                11.0,
                &[inp.audio.eq_bars[1], inp.audio.eq_bars[2], inp.audio.eq_bars[3]],
                pal.accent.fade(alpha),
            );
        } else {
            let tw = c.measure_text_width(&txt, &f.mono_12_semi);
            let icon_w = 6.0;
            let gap_x = 7.0;
            let group_w = icon_w + gap_x + tw;
            let start_x = (x + (eff_w - group_w) * 0.5).round();
            if is_paused {
                c.fill_rr(start_x, cy_opt - 4.0, 2.0, 8.0, 0.9, dot_col.fade(alpha));
                c.fill_rr(start_x + 3.6, cy_opt - 4.0, 2.0, 8.0, 0.9, dot_col.fade(alpha));
            } else {
                c.fill_circle(start_x + 3.0, cy_opt, 3.0, dot_col.fade(alpha));
            }
            c.draw_text(
                &txt,
                &f.mono_12_semi,
                start_x + icon_w + gap_x,
                y - 0.5,
                tw + 8.0,
                h,
                txt_col.fade(alpha),
                align_left(),
                None,
            );
        }
        hits.push(HitTarget {
            rect: Rect::new(x, inp.notch_y, eff_w, inp.notch_h),
            action: UiAction::ExpandToTab(TabId::Focus),
        });
        return;
    }

    let mic_extra = draw_collapsed_mic_badge(c, inp, x, y, w, h, alpha, hits);
    let eff_w = (w - mic_extra).max(60.0);
    let cy = y + h * 0.5;

    if inp.cfg.idle_style == crate::config::IdleStyle::SystemPulse {
        let cpu_col = if inp.system.cpu_pct > 75.0 {
            pal.danger
        } else if inp.system.cpu_pct > 45.0 {
            pal.amber
        } else {
            Rgba::hex(0x818CF8, 1.0)
        };
        let ram_col = Rgba::hex(0x22D3EE, 1.0);
        let is_wide = inp.cfg.scale == NotchScale::Wide && eff_w >= 230.0;
        let is_cmp = inp.cfg.scale == NotchScale::Compact;

        let cpu_s = if is_cmp {
            format!("{:.0}%", inp.system.cpu_pct)
        } else {
            format!("CPU {:.0}%", inp.system.cpu_pct)
        };
        let ram_s = if is_cmp {
            format!("{:.0}%", inp.system.ram_pct)
        } else {
            format!("RAM {:.0}%", inp.system.ram_pct)
        };

        let left_pad = 12.0;
        let segs = if is_wide { 3.0 } else { 2.0 };
        let seg_w = ((eff_w - left_pad * 2.0) / segs).max(48.0);

        // Segment 1: CPU icon + value + 2px micro-bar
        let s1x = x + left_pad;
        draw_cpu_chip_icon(c, s1x + 6.0, cy - 1.0, 0.72, cpu_col.fade(alpha));
        c.draw_text(&cpu_s, &f.mono_10, s1x + 15.0, y - 1.5, seg_w - 18.0, h - 2.0, pal.text_primary.fade(alpha), align_left(), None);
        let bw1 = (seg_w - 22.0).max(20.0);
        c.fill_rr(s1x + 15.0, y + h - 5.0, bw1, 2.0, 1.0, pal.track_bg.with_alpha(0.55 * alpha));
        c.fill_rr(s1x + 15.0, y + h - 5.0, bw1 * (inp.system.cpu_pct / 100.0).clamp(0.06, 1.0), 2.0, 1.0, cpu_col.fade(alpha));

        // Segment 2: RAM icon + value + 2px micro-bar
        let s2x = s1x + seg_w;
        c.draw_line(s2x - 3.0, cy - 5.5, s2x - 3.0, cy + 5.5, 1.0, Rgba::hex(0xFFFFFF, 0.12 * alpha));
        draw_ram_stick_icon(c, s2x + 8.0, cy - 1.0, 0.72, ram_col.fade(alpha));
        c.draw_text(&ram_s, &f.mono_10, s2x + 17.0, y - 1.5, seg_w - 20.0, h - 2.0, pal.text_primary.fade(alpha), align_left(), None);
        let bw2 = (seg_w - 24.0).max(20.0);
        c.fill_rr(s2x + 17.0, y + h - 5.0, bw2, 2.0, 1.0, pal.track_bg.with_alpha(0.55 * alpha));
        c.fill_rr(s2x + 17.0, y + h - 5.0, bw2 * (inp.system.ram_pct / 100.0).clamp(0.06, 1.0), 2.0, 1.0, ram_col.fade(alpha));

        // Segment 3 (Spacious only!): GPU temp OR Disk %
        if is_wide {
            let s3x = s2x + seg_w;
            c.draw_line(s3x - 3.0, cy - 5.5, s3x - 3.0, cy + 5.5, 1.0, Rgba::hex(0xFFFFFF, 0.12 * alpha));
            if let Some(temp) = inp.system.gpu_temp_c {
                let gcol = Rgba::hex(0xA78BFA, 1.0);
                draw_gpu_card_icon(c, s3x + 8.0, cy - 1.0, 0.72, gcol.fade(alpha));
                let gs = format!("{}°C", temp);
                c.draw_text(&gs, &f.mono_10, s3x + 17.0, y - 0.5, seg_w - 18.0, h, pal.text_primary.fade(alpha), align_left(), None);
            } else {
                let dcol = Rgba::hex(0xF59E0B, 1.0);
                draw_storage_drive_icon(c, s3x + 8.0, cy - 1.0, 0.72, dcol.fade(alpha));
                let ds = format!("{:.0}%", inp.system.disk_used_pct);
                c.draw_text(&ds, &f.mono_10, s3x + 17.0, y - 1.5, seg_w - 18.0, h - 2.0, pal.text_primary.fade(alpha), align_left(), None);
                let bw3 = (seg_w - 24.0).max(20.0);
                c.fill_rr(s3x + 17.0, y + h - 5.0, bw3, 2.0, 1.0, pal.track_bg.with_alpha(0.55 * alpha));
                c.fill_rr(s3x + 17.0, y + h - 5.0, bw3 * (inp.system.disk_used_pct / 100.0).clamp(0.06, 1.0), 2.0, 1.0, dcol.fade(alpha));
            }
        }
        hits.push(HitTarget {
            rect: Rect::new(x, inp.notch_y, eff_w, inp.notch_h),
            action: UiAction::ExpandToTab(TabId::System),
        });
        return;
    }

    let clk = format_clock(inp.cfg.use_24h_clock, inp.cfg.show_clock_seconds);
    let show_caffeine = inp.system.caffeine_on && inp.split_wing_rect.is_none();

    // Two-tier editorial Clock & Date (used in ClockDate AND Spacious Smart Idle!)
    let is_spacious_smart_date = inp.cfg.scale == NotchScale::Wide
        && inp.cfg.idle_style == crate::config::IdleStyle::Smart
        && inp.shelf_items.is_empty();
    if inp.cfg.idle_style == crate::config::IdleStyle::ClockDate || is_spacious_smart_date {
        let date_s = Local::now().format("%a %b %d").to_string();
        let clk_w = c.measure_text_width(&clk, &f.mono_12_semi);
        let date_w = c.measure_text_width(&date_s, &f.ui_11_reg);
        let div_gap = 13.0;
        let left_in = if show_caffeine {
            let mug_cx = x + h * 0.5 + 2.0;
            draw_collapsed_caffeine_mug(c, inp, mug_cx, cy, h, alpha, hits);
            h + 2.0
        } else {
            10.0
        };
        let avail_w = (eff_w - left_in - 8.0).max(40.0);
        let grp_w = clk_w + div_gap + date_w;
        let tx = (x + left_in + ((avail_w - grp_w) * 0.5).max(0.0)).round();
        c.draw_text(&clk, &f.mono_12_semi, tx, y, clk_w + 4.0, h, pal.text_primary.fade(alpha), align_left(), None);
        let div_x = tx + clk_w + div_gap * 0.5;
        c.draw_line(div_x, cy - 5.0, div_x, cy + 5.0, 1.0, Rgba::hex(0xFFFFFF, 0.16 * alpha));
        c.draw_text(
            &date_s,
            &f.ui_11_reg,
            div_x + div_gap * 0.5,
            y,
            (x + eff_w - (div_x + div_gap * 0.5) - 8.0).max(20.0),
            h,
            pal.text_secondary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
        return;
    }

    let shelf_cnt = inp.shelf_items.len();
    if shelf_cnt > 0
        && inp.cfg.tab_shelf
        && inp.cfg.idle_style == crate::config::IdleStyle::Smart
    {
        c.draw_text(&clk, &f.mono_12_semi, x + 13.0, y, 64.0, h, pal.text_primary.fade(alpha), align_left(), None);
        let compact_badge = inp.cfg.scale == NotchScale::Compact;
        let badge = if compact_badge {
            format!("{}", shelf_cnt)
        } else {
            format!("{} files", shelf_cnt)
        };
        let bw = if compact_badge { 26.0 } else { 54.0 };
        let bh = 17.0;
        let bx = x + eff_w - bw - 9.0;
        let by = y + (h - bh) * 0.5;
        c.fill_rr(bx, by, bw, bh, bh * 0.5, pal.accent_soft.fade(alpha));
        c.draw_text(&badge, &f.ui_10, bx, by, bw, bh, pal.accent_ink.fade(alpha), align_center(), None);
        hits.push(HitTarget {
            rect: Rect::new(x, inp.notch_y, eff_w, inp.notch_h),
            action: UiAction::ExpandToTab(TabId::Shelf),
        });
    } else {
        // Symmetric refined ClockOnly / Smart Idle (optically centered between side badges!)
        let left_in = if show_caffeine {
            let mug_cx = x + h * 0.5 + 2.0;
            draw_collapsed_caffeine_mug(c, inp, mug_cx, cy, h, alpha, hits);
            h + 2.0
        } else if mic_extra > 0.0 {
            10.0
        } else {
            0.0
        };
        let right_in = if mic_extra > 0.0 {
            mic_extra + 2.0
        } else if inp.audio.muted {
            26.0
        } else if show_caffeine {
            10.0
        } else {
            0.0
        };
        let clk_span = (w - left_in - right_in).max(36.0);
        let clk_fmt = if h >= 30.0 { &f.ui_13_semi } else { &f.mono_12_semi };
        c.draw_text(
            &clk,
            clk_fmt,
            x + left_in,
            y,
            clk_span,
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        if inp.audio.muted && mic_extra <= 0.0 {
            draw_speaker_icon(c, x + eff_w - 15.0, cy, 0.68, true, 0.0, pal.danger.fade(alpha));
        }
    }
}

fn draw_compact_media(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let dim = if inp.media.is_playing { 1.0 } else { 0.72 };

    let mic_extra = draw_collapsed_mic_badge(c, inp, x, y, w, h, alpha, hits);
    let eff_w = (w - mic_extra).max(110.0);

    // Subtle interior ambient tint glow behind album art (macOS Dynamic Island / Alcove signature!)
    if let Some((tr, tg, tb)) = inp.media.art_tint {
        if inp.media.is_playing {
            c.fill_radial_circle(
                x + 22.0,
                y + h * 0.5,
                28.0,
                Rgba::new(tr, tg, tb, 0.22 * alpha),
                Rgba::new(tr, tg, tb, 0.0),
            );
        }
    }

    let art_h = (h - 7.0).clamp(18.0, 25.0);
    let art_w = if inp.media.art_aspect >= 1.3 {
        (art_h * 1.42).clamp(24.0, 36.0)
    } else {
        art_h
    };
    let art_x = x + 8.0;
    let art_y = y + (h - art_h) * 0.5;
    let art_rad = match inp.cfg.card_style {
        CardStyle::Sharp => 3.5,
        CardStyle::Soft => 5.5,
        CardStyle::Rounded => 6.5,
    };
    let art_rect = Rect::new(art_x, art_y, art_w, art_h);
    let art_hov = is_hovered(inp, art_rect);

    if !c.draw_rounded_art_rect(art_x, art_y, art_w, art_h, art_rad, alpha * dim) {
        if !c.draw_app_icon(&inp.media.source_key, art_x + (art_w - art_h) * 0.5, art_y, art_h, alpha * dim) {
            c.fill_rr(art_x, art_y, art_w, art_h, art_rad, pal.bg_card.fade(alpha));
            c.fill_circle(art_x + art_w * 0.5, art_y + art_h * 0.5, 4.0, pal.accent.with_alpha(alpha * 0.85));
        }
    }
    // Hovering collapsed album art overlays crisp direct Play/Pause toggle!
    if art_hov {
        c.fill_rr(art_x, art_y, art_w, art_h, art_rad, Rgba::hex(0x000000, 0.56 * alpha));
        draw_play_pause_icon(c, art_x + art_w * 0.5, art_y + art_h * 0.5, 0.62, inp.media.is_playing, Rgba::hex(0xFFFFFF, 0.96 * alpha));
    }
    hits.push(HitTarget {
        rect: art_rect,
        action: UiAction::MediaPlayPause,
    });

    let is_compact = inp.cfg.scale == NotchScale::Compact;
    let eq_bars_n = if is_compact { 3 } else { 5 };
    let eq_w = if is_compact { 14.0 } else { 23.0 };
    let eq_x = x + eff_w - eq_w - 9.0;
    let bar_col = if inp.media.is_app_muted {
        pal.danger.fade(alpha)
    } else if pal.is_chromatic_accent {
        pal.accent.fade(alpha * dim)
    } else {
        inp.media
            .art_tint
            .map(|(r, g, b)| Rgba::new(r.max(0.48), g.max(0.48), b.max(0.48), alpha * dim))
            .unwrap_or_else(|| pal.accent.fade(alpha * dim))
    };
    if inp.media.is_live_stream && inp.media.is_playing {
        c.fill_circle(eq_x + eq_w * 0.5, y + h * 0.5, 3.4, pal.danger.fade(alpha));
    } else if is_compact {
        let lvls = if inp.media.is_playing && !inp.media.is_app_muted {
            [inp.audio.eq_bars[0], inp.audio.eq_bars[2], inp.audio.eq_bars[4]]
        } else {
            [0.10; 3]
        };
        draw_theme_eq_bars(c, pal, eq_x, y + h * 0.5, 2.3, 4.6, 12.0, &lvls, bar_col);
    } else {
        let lvls = if inp.media.is_playing && !inp.media.is_app_muted {
            inp.audio.eq_bars
        } else {
            [0.10; 5]
        };
        let _ = eq_bars_n;
        draw_theme_eq_bars(c, pal, eq_x, y + h * 0.5, 2.3, 4.5, 13.5, &lvls, bar_col);
    }

    let title_x = art_x + art_w + 8.0;
    let title_w = (eq_x - title_x - 8.0).max(20.0);
    if inp.cfg.scale == NotchScale::Wide && !inp.media.artist.is_empty() {
        // Spacious Media pill unlocks crisp `Title · Artist` inline metadata!
        let combined = format!("{}  ·  {}", inp.media.title, inp.media.artist);
        c.draw_text(&combined, &f.ui_12, title_x, y - 0.5, title_w, h, pal.text_primary.fade(alpha * dim), align_left(), f.ellipsis_ui_12.as_ref());
    } else {
        c.draw_text(&inp.media.title, &f.ui_12, title_x, y - 0.5, title_w, h, pal.text_primary.fade(alpha * dim), align_left(), f.ellipsis_ui_12.as_ref());
    }

    // Whisper 1.5px bottom track-progress filament hugging the pill bottom edge!
    if !inp.media.is_live_stream && inp.media.duration_secs > 1.0 {
        let prog = (inp.media.live_position_secs() / inp.media.duration_secs).clamp(0.0, 1.0) as f32;
        let bar_inset = (inp.radius * 0.72).clamp(12.0, 20.0);
        let bw = (eff_w - bar_inset * 2.0).max(20.0);
        let by = inp.notch_y + inp.notch_h - 2.6;
        c.fill_rr(x + bar_inset, by, bw, 1.4, 0.7, Rgba::hex(0xFFFFFF, 0.10 * alpha));
        if prog > 0.005 {
            c.fill_rr(x + bar_inset, by, (bw * prog).max(3.0), 1.4, 0.7, bar_col.with_alpha(0.72 * alpha));
        }
    }

    hits.push(HitTarget {
        rect: Rect::new(x, inp.notch_y, eff_w, inp.notch_h),
        action: UiAction::ExpandToTab(TabId::Media),
    });
}

fn draw_compact_live_match(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let mic_extra = draw_collapsed_mic_badge(c, inp, x, y, w, h, alpha, hits);
    let eff_w = (w - mic_extra).max(110.0);

    let (m_opt, is_ft) = if let Some(ref lv) = inp.sport.live_match {
        (Some(lv), false)
    } else if let Some(ref ft) = inp.sport.recent_ft_match {
        (Some(ft), true)
    } else {
        (None, false)
    };

    if let Some(m) = m_opt {
        let logo_sz = (h - 10.0).clamp(16.0, 20.0).round();
        let ly = y + (h - logo_sz) * 0.5;
        let dot_col = if is_ft {
            match m.favorite_result {
                'W' => pal.emerald,
                'D' => pal.amber,
                'L' => pal.danger,
                _ => pal.text_secondary,
            }
        } else if m.live_clock_badge() == "HT" {
            pal.amber
        } else {
            pal.emerald
        };

        c.fill_circle(x + 9.0, y + h * 0.5, 2.8, dot_col.fade(alpha));
        let hkey = sport_logo_key(&inp.sport.league_slug, &m.home_id);
        let akey = sport_logo_key(&inp.sport.league_slug, &m.away_id);
        draw_club_crest_or_badge(c, pal, f, &hkey, &m.home_abbr, m.home_color, x + 16.0, ly, logo_sz, alpha);
        draw_club_crest_or_badge(c, pal, f, &akey, &m.away_abbr, m.away_color, x + eff_w - logo_sz - 10.0, ly, logo_sz, alpha);

        let pad_l = 16.0 + logo_sz + 5.0;
        let pad_r = logo_sz + 14.0;
        let txt = if is_ft {
            format!("{} {}-{} {} · {}", m.home_abbr, m.home_score, m.away_score, m.away_abbr, m.post_status_tag())
        } else {
            m.compact_live_pill()
        };
        c.draw_text(
            &txt,
            &f.mono_11_semi,
            x + pad_l,
            y,
            (eff_w - pad_l - pad_r).max(40.0),
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
    } else {
        c.fill_circle(x + 14.0, y + h * 0.5, 3.4, pal.emerald.fade(alpha));
        c.draw_text("LIVE", &f.mono_12_semi, x + 24.0, y, eff_w - 34.0, h, pal.text_primary.fade(alpha), align_center(), None);
    }
    hits.push(HitTarget {
        rect: Rect::new(x, inp.notch_y, eff_w, inp.notch_h),
        action: UiAction::ExpandToTab(TabId::Sport),
    });
}

fn draw_compact_matchday(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let mic_extra = draw_collapsed_mic_badge(c, inp, x, y, w, h, alpha, hits);
    let eff_w = (w - mic_extra).max(110.0);

    if let Some(m) = inp.sport.upcoming.first() {
        let logo_sz = (h - 10.0).clamp(16.0, 20.0).round();
        let ly = y + (h - logo_sz) * 0.5;
        let hkey = sport_logo_key(&inp.sport.league_slug, &m.home_id);
        let akey = sport_logo_key(&inp.sport.league_slug, &m.away_id);
        draw_club_crest_or_badge(c, pal, f, &hkey, &m.home_abbr, m.home_color, x + 10.0, ly, logo_sz, alpha);
        draw_club_crest_or_badge(c, pal, f, &akey, &m.away_abbr, m.away_color, x + eff_w - logo_sz - 10.0, ly, logo_sz, alpha);

        let pad_l = 10.0 + logo_sz + 5.0;
        let pad_r = 10.0 + logo_sz + 5.0;
        let txt = m.compact_matchday_pill(inp.cfg.use_24h_clock);
        c.draw_text(
            &txt,
            &f.mono_11_semi,
            x + pad_l,
            y,
            (eff_w - pad_l - pad_r).max(40.0),
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
    }
    hits.push(HitTarget {
        rect: Rect::new(x, inp.notch_y, eff_w, inp.notch_h),
        action: UiAction::ExpandToTab(TabId::Sport),
    });
}

fn draw_compact_goal_flash(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

    c.fill_rr(x + 1.0, y + 1.0, (w - 2.0).max(1.0), (h - 2.0).max(1.0), inp.radius, pal.emerald.with_alpha(0.16 * alpha));
    let logo_sz = (h - 12.0).clamp(16.0, 20.0).round();
    draw_club_crest_or_badge(
        c,
        pal,
        f,
        &sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id),
        &inp.sport.team_abbr,
        0x2FD695,
        x + 10.0,
        y + (h - logo_sz) * 0.5,
        logo_sz,
        alpha,
    );
    let msg = inp.sport.goal_flash.as_deref().unwrap_or("GOAL!");
    c.draw_text(msg, &f.mono_12_semi, x + 16.0 + logo_sz, y, (w - logo_sz - 28.0).max(60.0), h, pal.emerald.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
    hits.push(HitTarget {
        rect: Rect::new(x, y, w, h),
        action: UiAction::SportDismissReminder,
    });
}

fn draw_compact_reminder(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

    let logo_sz = (h - 12.0).clamp(16.0, 20.0).round();
    draw_club_crest_or_badge(
        c,
        pal,
        f,
        &sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id),
        &inp.sport.team_abbr,
        0x3B4254,
        x + 10.0,
        y + (h - logo_sz) * 0.5,
        logo_sz,
        alpha,
    );
    let msg = inp.sport.active_reminder.as_deref().unwrap_or("Match starting soon");
    c.draw_text(msg, &f.ui_12, x + 16.0 + logo_sz, y, (w - logo_sz - 28.0).max(60.0), h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
    hits.push(HitTarget {
        rect: Rect::new(x, y, w, h),
        action: UiAction::SportDismissReminder,
    });
}

fn draw_compact_volume(c: &DrawCanvas<'_>, inp: &UiFrameInput<'_>, f: &FontSet, alpha: f32) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let vol = if inp.audio.muted { 0.0 } else { inp.audio.volume };
    let is_high = !inp.audio.muted && vol > 0.80;

    let icon_col = if inp.audio.muted {
        pal.danger
    } else if is_high {
        pal.amber
    } else {
        pal.text_primary
    }
    .fade(alpha);
    draw_speaker_icon(c, x + 17.0, y + h * 0.5, 0.92, inp.audio.muted, inp.audio.volume, icon_col);

    let dev_extra = if inp.cfg.scale == NotchScale::Wide {
        let dev = inp.audio.short_active_output();
        c.draw_text(&dev, &f.ui_10, x + 31.0, y, 66.0, h, pal.text_secondary.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
        68.0
    } else {
        0.0
    };

    let bar_x = x + 34.0 + dev_extra;
    let bar_w = (w - 82.0 - dev_extra).max(56.0);
    let bar_h = 5.5;
    let bar_y = y + (h - bar_h) * 0.5;
    c.fill_rr(bar_x, bar_y, bar_w, bar_h, bar_h * 0.5, pal.track_bg.fade(alpha));

    // Alcove >80% amber->coral safety glow on high volume!
    let fill_col = if inp.audio.muted {
        pal.danger
    } else if vol > 0.92 {
        Rgba::hex(0xFF453A, 1.0)
    } else if vol > 0.80 {
        pal.accent.mix(pal.amber, ((vol - 0.80) / 0.12).clamp(0.0, 1.0))
    } else {
        pal.accent
    }
    .fade(alpha);
    if vol > 0.004 {
        let fill_w = (bar_w * vol).max(bar_h);
        c.fill_rr(bar_x, bar_y, fill_w, bar_h, bar_h * 0.5, fill_col);
        if is_high {
            c.fill_radial_circle(bar_x + fill_w, y + h * 0.5, 9.0, fill_col.with_alpha(0.35 * alpha), fill_col.with_alpha(0.0));
        }
    } else if inp.audio.muted && inp.audio.volume > 0.04 {
        // Pre-mute ghost pip so you see where volume will restore!
        let gx = bar_x + bar_w * inp.audio.volume.clamp(0.0, 1.0);
        c.fill_rr(gx - 1.0, bar_y - 1.5, 2.0, bar_h + 3.0, 1.0, Rgba::hex(0xFFFFFF, 0.34 * alpha));
    }

    let pct_str = if inp.audio.muted {
        "MUTE".to_string()
    } else {
        format!("{}%", (inp.audio.volume * 100.0).round() as i32)
    };
    c.draw_text(
        &pct_str,
        &f.mono_11_semi,
        x + w - 46.0,
        y,
        36.0,
        h,
        if inp.audio.muted { pal.danger } else { pal.text_secondary }.fade(alpha),
        align_right(),
        None,
    );
}

fn draw_drop_zone(c: &DrawCanvas<'_>, inp: &UiFrameInput<'_>, f: &FontSet) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let inner_r = (inp.radius - 10.0).clamp(5.0, 16.0);

    c.fill_rr(x + 10.0, y + 10.0, w - 20.0, h - 20.0, inner_r, pal.accent_soft);
    c.stroke_rr(x + 10.0, y + 10.0, w - 20.0, h - 20.0, inner_r, 1.0, pal.accent.with_alpha(0.75));

    let cx = x + w * 0.5;
    let ico_cy = y + 29.0;
    c.fill_circle(cx, ico_cy, 12.0, pal.accent.with_alpha(0.16));
    draw_tab_icon(c, TabId::Shelf, cx, ico_cy, 1.05, pal.accent);

    c.draw_text(
        "Drop Files to Park on Shelf",
        &f.ui_13_semi,
        x + 16.0,
        y + 44.0,
        w - 32.0,
        18.0,
        pal.text_primary,
        align_center(),
        None,
    );
    let sub = if inp.shelf_items.is_empty() {
        "Drag them back out anytime into any folder or app".to_string()
    } else {
        format!("{} item(s) parked on Shelf", inp.shelf_items.len())
    };
    c.draw_text(&sub, &f.ui_10, x + 16.0, y + 62.0, w - 32.0, 15.0, pal.text_secondary, align_center(), None);
}

fn is_hovered(inp: &UiFrameInput<'_>, r: Rect) -> bool {
    inp.hover_pos.map_or(false, |(hx, hy)| r.contains(hx, hy))
}

fn draw_chip(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    r: Rect,
    label: &str,
    active: bool,
    accent_active: bool,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
    action: UiAction,
) {
    let pal = inp.pal;
    let hov = is_hovered(inp, r);
    let rad = inp.cfg.card_style.control_radius(r.h).min(r.w * 0.5).min(r.h * 0.5);
    let fg = if active && (accent_active || pal.is_chromatic_accent) {
        draw_active_pill(c, pal, r, rad, alpha)
    } else if active {
        draw_active_pill(c, pal, r, rad, alpha)
    } else {
        match pal.material {
            ThemeMaterial::LiquidGlass => {
                let (top, bot) = if hov {
                    (Rgba::hex(0xFFFFFF, 0.22), Rgba::hex(0xFFFFFF, 0.11))
                } else {
                    (Rgba::hex(0xFFFFFF, 0.11), Rgba::hex(0xFFFFFF, 0.05))
                };
                c.fill_linear_rr(r.x, r.y, r.w, r.h, rad, false, &[(0.0, top.fade(alpha)), (1.0, bot.fade(alpha))]);
                if pal.border_level > 0 {
                    c.stroke_linear_rr(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        rad,
                        pal.border_card_w.min(1.3),
                        true,
                        &[
                            (0.0, Rgba::hex(0xFFFFFF, (if hov { 0.52 } else if pal.border_level == 2 { 0.48 } else { 0.24 }) * alpha)),
                            (1.0, Rgba::hex(0xFFFFFF, (if hov { 0.22 } else if pal.border_level == 2 { 0.24 } else { 0.10 }) * alpha)),
                        ],
                    );
                }
            }
            ThemeMaterial::GraphiteConsole => {
                let (top, bot) = if hov {
                    (Rgba::hex(0x222630, 1.0), Rgba::hex(0x181B22, 1.0))
                } else {
                    (Rgba::hex(0x171A21, 1.0), Rgba::hex(0x111419, 1.0))
                };
                c.fill_linear_rr(r.x, r.y, r.w, r.h, rad, false, &[(0.0, top.fade(alpha)), (1.0, bot.fade(alpha))]);
                if pal.border_level > 0 {
                    c.stroke_rr(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        rad,
                        pal.border_card_w.min(1.2),
                        if hov { pal.accent_border.with_alpha(0.45 * alpha) } else { pal.border_card.fade(alpha) },
                    );
                }
            }
            ThemeMaterial::ObsidianBento => {
                let bg = if hov {
                    pal.bg_card_hover
                } else {
                    pal.bg_pill_inactive
                };
                c.fill_rr(r.x, r.y, r.w, r.h, rad, bg.with_alpha(bg.a * alpha));
                if pal.border_level > 0 {
                    let bc = if hov {
                        pal.accent_border.with_alpha(0.50 * alpha)
                    } else {
                        pal.border_card.with_alpha(pal.border_card.a * alpha)
                    };
                    if bc.a > 0.01 {
                        c.stroke_rr(r.x, r.y, r.w, r.h, rad, pal.border_card_w.min(1.3), bc);
                    }
                }
            }
        }
        if hov {
            pal.text_primary
        } else {
            pal.text_secondary
        }
    };
    c.draw_text(
        label,
        &f.ui_11,
        r.x + 4.0,
        r.y,
        r.w - 8.0,
        r.h,
        fg.fade(alpha),
        align_center(),
        f.ellipsis_ui_11.as_ref(),
    );
    hits.push(HitTarget { rect: r, action });
}

fn draw_expanded_deck(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let m = LayoutMetrics::from_cfg(inp.cfg);
    let x = inp.notch_x;
    let rise_y = (1.0 - alpha) * -5.0;
    let y = inp.notch_y + rise_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

    // -------------------------------------------------------------------------
    // HEADER BAR: 3 Bespoke Anti-Generic Navigation Architectures!
    // - Obsidian: Weightless OLED editorial typography + gliding glowing laser underline on sep_y
    // - Liquid Glass: Borderless floating frosted crystal lens directly on open live glass
    // - Graphite: Machined dot-matrix index strip with vertical engraved ticks + sunken OLED selector + LED dot!
    // -------------------------------------------------------------------------
    let hdr_y = y + m.hdr_top;
    let hdr_h = m.hdr_h;
    let sep_y = y + m.sep_y_off;

    let (start_x, tab_w, _tab_gap) = compute_tab_layout(inp.cfg, w);
    let tab_rects = compute_tab_rects(inp.cfg, w, inp.active_tab);
    let drag_info = inp.dragging_tab;
    let total_tabs_w = tab_rects
        .last()
        .map(|(_, lx, tw)| (lx + tw - start_x).max(tab_w))
        .unwrap_or(tab_w);
    let max_tab_w = tab_rects
        .iter()
        .map(|(_, _, tw)| *tw)
        .fold(tab_w, f32::max);

    // 3 Distinct Material Header Separators (drawn BEFORE Obsidian's gliding laser bar so the beam seats cleanly on top!)
    match pal.material {
        ThemeMaterial::LiquidGlass => {
            c.draw_fading_hline(
                x + m.pad,
                sep_y,
                w - m.pad * 2.0,
                1.0,
                Rgba::hex(0xFFFFFF, (if pal.border_level == 2 { 0.24 } else { 0.12 }) * alpha),
            );
        }
        ThemeMaterial::GraphiteConsole => {
            // Recessed Dark Cockpit Header Band strictly following top rounded shell / concave bezel ears (ZERO corner bleed!)
            let band_h = (sep_y - y).max(20.0);
            let is_bezel = inp.cfg.corner_style.is_bezel_merged();
            let ear = if is_bezel { bezel_ear_radius(h, inp.expand_t) } else { 0.0 };
            c.push_clip(x + 1.5, y + 1.5, (w - 3.0).max(1.0), (band_h - 1.5).max(1.0));
            if is_bezel {
                c.fill_bezel_notch(x + 1.5, y, (w - 3.0).max(1.0), band_h + 12.0, 0.0, ear, Rgba::hex(0x11141A, 0.84 * alpha));
            } else {
                let top_r = (inp.radius - 1.5).max(4.0);
                c.fill_rr(x + 1.5, y + 1.5, (w - 3.0).max(1.0), band_h + top_r, top_r, Rgba::hex(0x11141A, 0.84 * alpha));
            }
            c.pop_clip();
            c.draw_line(
                x + m.pad * 0.5,
                sep_y,
                x + w - m.pad * 0.5,
                sep_y,
                1.0,
                Rgba::hex(0xFFFFFF, (if pal.border_level == 2 { 0.16 } else { 0.085 }) * alpha),
            );
        }
        ThemeMaterial::ObsidianBento => {
            c.draw_line(
                x + m.pad,
                sep_y,
                x + w - m.pad,
                sep_y,
                1.0,
                Rgba::hex(0xFFFFFF, (if pal.border_level == 2 { 0.16 } else { 0.085 }) * alpha),
            );
        }
    }

    // Draw gliding spring-animated active tab architecture!
    let mut active_tab_fg = Rgba::hex(0xFFFFFF, 1.0);
    if inp.active_tab != TabId::Settings && drag_info.is_none() {
        let ind_x = x + inp.tab_ind_x;
        let ind_w = inp.tab_ind_w.clamp(28.0, (max_tab_w + 18.0).max(36.0));
        active_tab_fg = draw_header_active_tab(c, pal, Rect::new(ind_x, hdr_y, ind_w, hdr_h), y, sep_y, alpha);
    }

    // Crisp typographic weight hierarchy: Active = refined SemiBold/Medium, Inactive = lighter Regular
    let tab_font_active = if m.is_spacious() { &f.ui_12 } else { &f.ui_11 };
    let tab_font_inactive = if m.is_spacious() { &f.ui_12_reg } else { &f.ui_11_reg };
    let show_spacious_icons = m.is_spacious() && pal.material != ThemeMaterial::LiquidGlass;

    for (tab_i, &(tab, lx, tw)) in tab_rects.iter().enumerate() {
        let r = Rect::new(x + lx, hdr_y, tw, hdr_h);
        let is_dragged = drag_info.map_or(false, |(dt, _)| dt == tab);

        // Subtle engraved vertical dividers between Graphite cockpit tabs
        if pal.material == ThemeMaterial::GraphiteConsole && tab_i > 0 {
            let div_x = r.x - 1.5;
            let mid_y = hdr_y + hdr_h * 0.5;
            c.draw_line(div_x, mid_y - 4.0, div_x, mid_y + 4.0, 1.0, Rgba::hex(0xFFFFFF, 0.075 * alpha));
        }

        if is_dragged {
            let drag_r = match pal.material {
                ThemeMaterial::GraphiteConsole => m.ctl_r(hdr_h).min(5.0),
                ThemeMaterial::LiquidGlass => (hdr_h - 3.0) * 0.5,
                ThemeMaterial::ObsidianBento => m.ctl_r(hdr_h),
            };
            c.fill_rr(
                r.x + 1.5,
                r.y + 1.5,
                (r.w - 3.0).max(8.0),
                (r.h - 3.0).max(8.0),
                drag_r,
                pal.accent_soft.with_alpha(0.28 * alpha),
            );
            c.stroke_rr(
                r.x + 1.5,
                r.y + 1.5,
                (r.w - 3.0).max(8.0),
                (r.h - 3.0).max(8.0),
                drag_r,
                1.0,
                pal.accent.with_alpha(0.55 * alpha),
            );
        } else {
            let active = inp.active_tab == tab && drag_info.is_none();
            let hov = drag_info.is_none() && is_hovered(inp, r);
            if !active && hov {
                match pal.material {
                    ThemeMaterial::LiquidGlass => {
                        let d = (r.w.min(r.h) - 2.0).max(16.0);
                        let hx = r.x + (r.w - d) * 0.5;
                        let hy = r.y + (r.h - d) * 0.5;
                        c.fill_rr(hx, hy, d, d, d * 0.5, Rgba::hex(0xFFFFFF, 0.13 * alpha));
                    }
                    ThemeMaterial::GraphiteConsole => {
                        let band_top = y + 2.5;
                        let band_h = (sep_y - band_top).max(16.0);
                        c.fill_linear_rr(
                            r.x,
                            band_top,
                            r.w,
                            band_h,
                            0.0,
                            false,
                            &[
                                (0.0, Rgba::hex(0xFFFFFF, 0.055 * alpha)),
                                (1.0, Rgba::hex(0xFFFFFF, 0.0)),
                            ],
                        );
                    }
                    ThemeMaterial::ObsidianBento => {
                        let bw = (r.w * 0.36).clamp(12.0, 26.0);
                        c.fill_rr(r.x + (r.w - bw) * 0.5, sep_y - 1.5, bw, 1.5, 0.75, Rgba::hex(0xFFFFFF, 0.24 * alpha));
                    }
                }
            }
            let dim = if drag_info.is_some() { 0.78 } else { 1.0 };
            let tc = if active {
                active_tab_fg
            } else if hov {
                match pal.material {
                    ThemeMaterial::LiquidGlass => Rgba::hex(0xFFFFFF, 0.96),
                    ThemeMaterial::ObsidianBento => Rgba::hex(0xDCE3EE, 1.0),
                    ThemeMaterial::GraphiteConsole => Rgba::hex(0xF0F4FA, 1.0),
                }
            } else {
                match pal.material {
                    ThemeMaterial::LiquidGlass => Rgba::hex(0xFFFFFF, 0.64),
                    ThemeMaterial::ObsidianBento => Rgba::hex(0x747C8B, 1.0),
                    ThemeMaterial::GraphiteConsole => Rgba::hex(0xFFFFFF, 0.48),
                }
            };
            if pal.material == ThemeMaterial::LiquidGlass {
                let cy = r.y + r.h * 0.5;
                if active {
                    let ico_cx = r.x + (14.0 * m.s).clamp(11.0, 17.0);
                    draw_tab_icon(c, tab, ico_cx, cy, m.s * 0.94, tc.fade(alpha * dim));
                    let lbl_x = r.x + (23.5 * m.s).clamp(18.0, 27.0);
                    let lbl_w = (r.w - (lbl_x - r.x) - 5.0 * m.s).max(12.0);
                    c.push_clip(r.x + 2.0, r.y, (r.w - 4.0).max(4.0), r.h);
                    c.draw_text(tab.label(), &f.ui_11, lbl_x, r.y, lbl_w, r.h, tc.fade(alpha * dim), align_left(), None);
                    c.pop_clip();
                } else {
                    draw_tab_icon(c, tab, r.x + r.w * 0.5, cy, m.s * 0.94, tc.fade(alpha * dim));
                }
            } else if show_spacious_icons && r.w >= 52.0 {
                // Spacious Obsidian & Graphite tabs unlock crisp inline micro-icon + label!
                let font_use = if active { tab_font_active } else { tab_font_inactive };
                let lbl_w = c.measure_text_width(tab.label(), font_use);
                let ico_sz = 11.0;
                let grp_w = ico_sz + 4.5 + lbl_w;
                let gx = (r.x + (r.w - grp_w) * 0.5).max(r.x + 3.0);
                let ico_col = if active { pal.accent } else { tc };
                draw_tab_icon(c, tab, gx + ico_sz * 0.5, r.y + r.h * 0.5, 0.78, ico_col.fade(alpha * dim));
                c.draw_text(
                    tab.label(),
                    font_use,
                    gx + ico_sz + 4.5,
                    r.y,
                    (r.x + r.w - (gx + ico_sz + 4.5) - 2.0).max(16.0),
                    r.h,
                    tc.fade(alpha * dim),
                    align_left(),
                    None,
                );
            } else {
                c.draw_text(
                    tab.label(),
                    if active { tab_font_active } else { tab_font_inactive },
                    r.x + 2.0,
                    r.y,
                    r.w - 4.0,
                    r.h,
                    tc.fade(alpha * dim),
                    align_center(),
                    None,
                );
            }

            if !active {
                let dot_r = (2.0 * m.s).clamp(1.8, 2.4);
                let dot_dx = if pal.material == ThemeMaterial::LiquidGlass { 4.8 } else { 5.5 };
                if tab == TabId::Focus && inp.focus.any_running() {
                    c.fill_circle(r.x + r.w - dot_dx, r.y + 5.0, dot_r, pal.accent.fade(alpha * dim));
                } else if tab == TabId::Sport && inp.sport.live_match.is_some() {
                    c.fill_circle(r.x + r.w - dot_dx, r.y + 5.0, dot_r, pal.emerald.fade(alpha * dim));
                } else if tab == TabId::Shelf && !inp.shelf_items.is_empty() {
                    c.fill_circle(r.x + r.w - dot_dx, r.y + 5.0, dot_r, pal.accent.fade(alpha * dim));
                }
            }
        }
        hits.push(HitTarget {
            rect: r,
            action: UiAction::SelectTab(tab),
        });
    }

    // Floating dragged tab drawn crisp & elevated on top of the tab bar!
    if let Some((drag_tab, cursor_x)) = drag_info {
        let drag_w = tab_rects
            .iter()
            .find(|(t, _, _)| *t == drag_tab)
            .map(|(_, _, tw)| *tw)
            .unwrap_or(tab_w)
            .max(if pal.material == ThemeMaterial::LiquidGlass { 76.0 * m.s } else { tab_w });
        let min_x = x + start_x;
        let max_x = (x + start_x + total_tabs_w - drag_w).max(min_x);
        let fx = (cursor_x - drag_w * 0.5).clamp(min_x, max_x);
        let fy = hdr_y - 1.5;
        let drag_rad = match pal.material {
            ThemeMaterial::GraphiteConsole => m.ctl_r(hdr_h).min(5.0),
            ThemeMaterial::LiquidGlass => hdr_h * 0.5,
            ThemeMaterial::ObsidianBento => m.ctl_r(hdr_h),
        };
        c.fill_rr(fx - 1.5, fy - 1.0, drag_w + 3.0, hdr_h + 2.5, drag_rad + 1.0, pal.accent.with_alpha(0.24 * alpha));
        let drag_fg = draw_active_pill(c, pal, Rect::new(fx, fy, drag_w, hdr_h), drag_rad, alpha);
        if pal.material == ThemeMaterial::LiquidGlass {
            let ico_cx = fx + (14.0 * m.s).clamp(11.0, 17.0);
            draw_tab_icon(c, drag_tab, ico_cx, fy + hdr_h * 0.5, m.s * 0.94, drag_fg.fade(alpha));
            let lbl_x = fx + (23.5 * m.s).clamp(18.0, 27.0);
            c.draw_text(drag_tab.label(), &f.ui_11, lbl_x, fy, (drag_w - (lbl_x - fx) - 5.0 * m.s).max(12.0), hdr_h, drag_fg.fade(alpha), align_left(), None);
        } else {
            let gx = fx + 6.0;
            let gcy = fy + hdr_h * 0.5;
            c.fill_circle(gx, gcy - 2.2, 1.05, drag_fg.with_alpha(0.65 * alpha));
            c.fill_circle(gx, gcy + 2.2, 1.05, drag_fg.with_alpha(0.65 * alpha));
            c.draw_text(drag_tab.label(), tab_font_active, fx + 7.0, fy, drag_w - 10.0, hdr_h, drag_fg.fade(alpha), align_center(), None);
        }
    }

    // Right Header Controls: Exact square `ctl_sz x ctl_sz` Settings Gear + Pin + Hairline Divider + Adaptive Clock!
    let ctl_y = hdr_y + (hdr_h - m.ctl_sz) * 0.5;
    let ctl_gap = (4.0 * m.s).round();
    let gear_r = Rect::new(x + w - m.pad - m.ctl_sz, ctl_y, m.ctl_sz, m.ctl_sz);
    let gear_active = inp.active_tab == TabId::Settings;
    let ctl_r = match pal.material {
        ThemeMaterial::LiquidGlass => m.ctl_sz * 0.5,
        ThemeMaterial::GraphiteConsole | ThemeMaterial::ObsidianBento => m.ctl_r(m.ctl_sz),
    };
    let gear_hov = is_hovered(inp, gear_r);
    let gear_fg = match pal.material {
        ThemeMaterial::ObsidianBento => {
            if gear_active {
                let bar_col = if pal.is_chromatic_accent { pal.accent } else { Rgba::hex(0xFFFFFF, 1.0) };
                let bw = 12.0 * m.s;
                c.fill_rr(gear_r.x + (gear_r.w - bw) * 0.5, sep_y - 2.0, bw, 2.0, 1.0, bar_col.fade(alpha));
                bar_col
            } else {
                if gear_hov {
                    c.fill_rr(gear_r.x, gear_r.y, gear_r.w, gear_r.h, ctl_r, Rgba::hex(0xFFFFFF, 0.09 * alpha));
                }
                if gear_hov { Rgba::hex(0xFFFFFF, 1.0) } else { Rgba::hex(0x7C8598, 1.0) }
            }
        }
        ThemeMaterial::LiquidGlass => {
            if gear_active {
                let top = if pal.is_chromatic_accent { pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.24).with_alpha(0.38 * alpha) } else { Rgba::hex(0xFFFFFF, 0.24 * alpha) };
                let bot = if pal.is_chromatic_accent { pal.accent.with_alpha(0.18 * alpha) } else { Rgba::hex(0xFFFFFF, 0.13 * alpha) };
                c.fill_linear_rr(gear_r.x, gear_r.y, gear_r.w, gear_r.h, ctl_r, false, &[(0.0, top), (1.0, bot)]);
                if pal.border_level > 0 {
                    let rim = if pal.is_chromatic_accent { pal.accent.with_alpha(0.50 * alpha) } else { Rgba::hex(0xFFFFFF, 0.28 * alpha) };
                    c.stroke_rr(gear_r.x, gear_r.y, gear_r.w, gear_r.h, ctl_r, 1.0, rim);
                }
                Rgba::hex(0xFFFFFF, 1.0)
            } else {
                if gear_hov {
                    c.fill_rr(gear_r.x, gear_r.y, gear_r.w, gear_r.h, ctl_r, Rgba::hex(0xFFFFFF, 0.13 * alpha));
                }
                if gear_hov { Rgba::hex(0xFFFFFF, 1.0) } else { Rgba::hex(0xFFFFFF, 0.66) }
            }
        }
        ThemeMaterial::GraphiteConsole => {
            if gear_active {
                let bw = (gear_r.w * 0.62).clamp(10.0, 18.0);
                c.fill_rr(gear_r.x + (gear_r.w - bw) * 0.5, y + 2.5, bw, 2.0, 1.0, pal.accent.fade(alpha));
                Rgba::hex(0xFFFFFF, 1.0)
            } else {
                if gear_hov {
                    c.fill_rr(gear_r.x, gear_r.y, gear_r.w, gear_r.h, ctl_r, Rgba::hex(0xFFFFFF, 0.08 * alpha));
                }
                if gear_hov { Rgba::hex(0xFFFFFF, 1.0) } else { Rgba::hex(0xFFFFFF, 0.50) }
            }
        }
    };
    draw_gear_icon(c, gear_r.x + gear_r.w * 0.5, gear_r.y + gear_r.h * 0.5, m.s, gear_fg.fade(alpha));
    hits.push(HitTarget {
        rect: gear_r,
        action: UiAction::ToggleSettings,
    });

    let pin_r = Rect::new(gear_r.x - m.ctl_sz - ctl_gap, ctl_y, m.ctl_sz, m.ctl_sz);
    let pin_hov = is_hovered(inp, pin_r);
    let pin_fg = match pal.material {
        ThemeMaterial::ObsidianBento => {
            if inp.pinned {
                let col = if pal.is_chromatic_accent { pal.accent } else { Rgba::hex(0xFFFFFF, 1.0) };
                c.fill_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, col.with_alpha(0.15 * alpha));
                col
            } else {
                if pin_hov {
                    c.fill_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, Rgba::hex(0xFFFFFF, 0.09 * alpha));
                }
                if pin_hov { Rgba::hex(0xFFFFFF, 1.0) } else { Rgba::hex(0x747C8B, 1.0) }
            }
        }
        ThemeMaterial::LiquidGlass => {
            if inp.pinned {
                let top = if pal.is_chromatic_accent { pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.24).with_alpha(0.38 * alpha) } else { Rgba::hex(0xFFFFFF, 0.24 * alpha) };
                let bot = if pal.is_chromatic_accent { pal.accent.with_alpha(0.18 * alpha) } else { Rgba::hex(0xFFFFFF, 0.13 * alpha) };
                c.fill_linear_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, false, &[(0.0, top), (1.0, bot)]);
                if pal.border_level > 0 {
                    let rim = if pal.is_chromatic_accent { pal.accent.with_alpha(0.50 * alpha) } else { Rgba::hex(0xFFFFFF, 0.28 * alpha) };
                    c.stroke_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, 1.0, rim);
                }
                Rgba::hex(0xFFFFFF, 1.0)
            } else {
                if pin_hov {
                    c.fill_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, Rgba::hex(0xFFFFFF, 0.13 * alpha));
                }
                if pin_hov { Rgba::hex(0xFFFFFF, 1.0) } else { Rgba::hex(0xFFFFFF, 0.62) }
            }
        }
        ThemeMaterial::GraphiteConsole => {
            if inp.pinned {
                c.fill_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, pal.accent.with_alpha(0.16 * alpha));
                pal.accent
            } else {
                if pin_hov {
                    c.fill_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, Rgba::hex(0xFFFFFF, 0.08 * alpha));
                }
                if pin_hov { Rgba::hex(0xFFFFFF, 1.0) } else { Rgba::hex(0xFFFFFF, 0.50) }
            }
        }
    };
    draw_pin_icon(c, pin_r.x + pin_r.w * 0.5, pin_r.y + pin_r.h * 0.5, m.s, inp.pinned, pin_fg.fade(alpha));
    hits.push(HitTarget {
        rect: pin_r,
        action: UiAction::TogglePin,
    });

    // Crisp vertical utility divider separating Clock from Pin/Settings
    let div_x = pin_r.x - 5.0;
    let div_cy = hdr_y + hdr_h * 0.5;
    c.draw_line(div_x, div_cy - 6.0, div_x, div_cy + 6.0, 1.0, Rgba::hex(0xFFFFFF, 0.12 * alpha));

    // Adaptive Clock: Spacious unlocks `"Thu 26 · 11:24"` (or live Focus countdown when on another tab!)
    let clk_str = if m.is_spacious() {
        if inp.active_tab != TabId::Focus {
            if let Some(pv) = inp.focus.pill_view() {
                if pv.running {
                    format!("{} · {}", pv.formatted(), format_clock(inp.cfg.use_24h_clock, false))
                } else {
                    format!("{} · {}", Local::now().format("%a %d"), format_clock(inp.cfg.use_24h_clock, false))
                }
            } else {
                format!("{} · {}", Local::now().format("%a %d"), format_clock(inp.cfg.use_24h_clock, false))
            }
        } else {
            format!("{} · {}", Local::now().format("%a %d"), format_clock(inp.cfg.use_24h_clock, false))
        }
    } else {
        format_clock(inp.cfg.use_24h_clock, false)
    };
    c.draw_text(
        &clk_str,
        &f.mono_11_semi,
        div_x - m.clk_w - 5.0,
        hdr_y,
        m.clk_w,
        hdr_h,
        pal.text_secondary.fade(alpha),
        align_right(),
        None,
    );

    let tab_alpha = alpha * (1.0 - inp.tab_slide_t * 0.72).clamp(0.0, 1.0);
    let slide_dx = inp.tab_slide_dir * inp.tab_slide_t * 14.0;
    let body = Rect::new(
        x + m.pad + slide_dx,
        y + m.body_top,
        w - m.pad * 2.0,
        h - m.body_top - m.pad,
    );

    match inp.active_tab {
        TabId::Media => draw_tab_media(c, inp, f, m, body, tab_alpha, hits),
        TabId::Shelf => draw_tab_shelf(c, inp, f, m, body, tab_alpha, hits),
        TabId::Focus => draw_tab_focus(c, inp, f, m, body, tab_alpha, hits),
        TabId::Sport => draw_tab_sport(c, inp, f, m, body, tab_alpha, hits),
        TabId::System => draw_tab_system(c, inp, f, m, body, tab_alpha, hits),
        TabId::Clipboard => draw_tab_clips(c, inp, f, m, body, tab_alpha, hits),
        TabId::Notes => draw_tab_notes(c, inp, f, m, body, tab_alpha, hits),
        TabId::Settings => draw_tab_settings(c, inp, f, m, body, tab_alpha, hits),
    }
}

// =============================================================================
// TAB 1: MEDIA & STUDIO PER-APP AUDIO MIXER
// =============================================================================
fn fmt_volume_db(vol: f32, muted: bool) -> String {
    if muted || vol <= 0.004 {
        "-∞ dB".to_string()
    } else if vol >= 0.995 {
        "0.0 dB".to_string()
    } else {
        format!("{:.1} dB", 20.0 * vol.clamp(0.005, 1.0).log10())
    }
}

/// Compact inline Live Quick-App Audio Mini-Mixer unlocked in Spacious (`NotchScale::Wide`) Media mode!
/// Uses live WASAPI `audio.sessions` already in memory (ZERO extra threads/RAM!).
fn draw_spacious_quick_mix_panel(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    r: Rect,
    max_rows: usize,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let pad = 9.0;
    let hdr_h = 15.0;

    c.draw_tracked_label(
        "APP MIXER",
        &f.focus_label,
        r.x + pad,
        r.y + pad - 1.0,
        r.w - pad * 2.0 - 36.0,
        hdr_h,
        pal.text_muted.fade(alpha),
        align_left(),
        0.75,
        None,
    );
    let all_r = Rect::new(r.x + r.w - pad - 38.0, r.y + pad - 2.0, 38.0, hdr_h + 2.0);
    let all_hov = is_hovered(inp, all_r);
    c.draw_text(
        "All ›",
        &f.ui_10,
        all_r.x,
        all_r.y,
        all_r.w,
        all_r.h,
        if all_hov { pal.accent } else { pal.text_secondary }.fade(alpha),
        align_right(),
        None,
    );
    hits.push(HitTarget {
        rect: all_r,
        action: UiAction::MediaToggleMixer,
    });

    let list_y = r.y + pad + hdr_h + 5.0;
    let list_h = (r.y + r.h - pad - list_y).max(24.0);
    let apps: Vec<(usize, &crate::audio::AppAudioSession)> = inp
        .audio
        .sessions
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_system)
        .take(max_rows)
        .collect();

    if apps.is_empty() {
        c.draw_text_wrapped(
            "Active app volume controls appear here automatically",
            &f.ui_10,
            r.x + pad,
            list_y,
            r.w - pad * 2.0,
            list_h,
            pal.text_muted.fade(alpha),
            align_center(),
            true,
            f.ellipsis_ui_10.as_ref(),
        );
        return;
    }

    let row_gap = 5.0;
    let row_h = ((list_h - row_gap * (max_rows.saturating_sub(1)) as f32) / max_rows.max(1) as f32)
        .clamp(22.0, 36.0);

    for (slot_i, &(orig_idx, sess)) in apps.iter().enumerate() {
        let ry = list_y + slot_i as f32 * (row_h + row_gap);
        let row_r = Rect::new(r.x + pad, ry, r.w - pad * 2.0, row_h);
        let ico_sz = (row_h - 8.0).clamp(15.0, 20.0).round();
        let ico_r = Rect::new(row_r.x, ry + (row_h - ico_sz) * 0.5, ico_sz, ico_sz);
        let ico_hov = is_hovered(inp, ico_r);
        let ico_rad = m.ctl_r(ico_sz).min(5.0);
        if sess.muted {
            c.fill_rr(ico_r.x - 1.0, ico_r.y - 1.0, ico_sz + 2.0, ico_sz + 2.0, ico_rad, pal.danger.with_alpha(0.24 * alpha));
        } else if ico_hov {
            c.fill_rr(ico_r.x - 1.0, ico_r.y - 1.0, ico_sz + 2.0, ico_sz + 2.0, ico_rad, Rgba::hex(0xFFFFFF, 0.12 * alpha));
        }
        if !c.draw_app_icon(&sess.key, ico_r.x, ico_r.y, ico_sz, alpha * if sess.muted { 0.45 } else { 1.0 }) {
            c.fill_rr(ico_r.x, ico_r.y, ico_sz, ico_sz, ico_rad, Rgba::hex(sess.badge_hex, 0.85 * alpha));
            c.draw_text(&sess.monogram, &f.mono_10, ico_r.x, ico_r.y, ico_sz, ico_sz, Rgba::hex(0xFFFFFF, alpha), align_center(), None);
        }
        hits.push(HitTarget {
            rect: ico_r,
            action: UiAction::AudioAppToggleMute(orig_idx),
        });

        let content_x = ico_r.x + ico_sz + 7.0;
        let content_w = (row_r.x + row_r.w - content_x).max(40.0);
        let top_h = (row_h * 0.50).max(11.0);
        let pct_str = if sess.muted {
            "MUTE".to_string()
        } else {
            format!("{}%", (sess.volume * 100.0).round() as i32)
        };
        c.draw_text(
            &sess.name,
            &f.ui_10,
            content_x,
            ry,
            (content_w - 30.0).max(24.0),
            top_h,
            if sess.muted { pal.text_muted } else { pal.text_primary }.fade(alpha),
            align_left(),
            f.ellipsis_ui_10.as_ref(),
        );
        c.draw_text(
            &pct_str,
            &f.mono_10,
            content_x + content_w - 30.0,
            ry,
            30.0,
            top_h,
            if sess.muted { pal.danger } else { pal.text_secondary }.fade(alpha),
            align_right(),
            None,
        );

        let bar_cy = ry + top_h + (row_h - top_h) * 0.48;
        let sl_hit = Rect::new(content_x - 3.0, ry + top_h - 2.0, content_w + 6.0, (row_h - top_h + 5.0).max(12.0));
        let is_drag = inp.dragging_app_vol_key == Some(sess.key.as_str());
        let sl_hov = is_hovered(inp, sl_hit) || is_drag;
        let v_frac = if sess.muted { 0.0 } else { sess.volume.clamp(0.0, 1.0) };
        let bar_h = if sl_hov { 4.2 } else { 3.2 };
        c.fill_rr(content_x, bar_cy - bar_h * 0.5, content_w, bar_h, bar_h * 0.5, pal.track_bg.fade(alpha));
        if sess.peak > 0.02 && !sess.muted {
            c.fill_rr(content_x, bar_cy - bar_h * 0.5, (content_w * sess.peak.clamp(0.0, 1.0)).max(bar_h), bar_h, bar_h * 0.5, pal.emerald.with_alpha(0.32 * alpha));
        }
        if v_frac > 0.005 {
            let fw = (content_w * v_frac).max(bar_h);
            c.fill_rr(content_x, bar_cy - bar_h * 0.5, fw, bar_h, bar_h * 0.5, pal.accent.fade(alpha));
            if sl_hov {
                c.fill_circle(content_x + fw, bar_cy, 3.6, Rgba::hex(0xFFFFFF, 0.96 * alpha));
            }
        }
        hits.push(HitTarget {
            rect: sl_hit,
            action: UiAction::AudioAppVolumeSlider(orig_idx),
        });
    }
}

fn draw_tab_media(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    if inp.pal.material == ThemeMaterial::LiquidGlass {
        draw_tab_media_liquid_glass(c, inp, f, m, body, alpha, hits);
        return;
    }
    if inp.pal.material == ThemeMaterial::GraphiteConsole {
        draw_tab_media_graphite(c, inp, f, m, body, alpha, hits);
        return;
    }
    let pal = inp.pal;
    let cr = m.cr;
    let gap = m.gap;
    let audio_strip_h = if m.is_compact() {
        56.0
    } else if m.is_spacious() {
        66.0
    } else {
        62.0
    };
    let hero_h = (body.h - audio_strip_h - gap).max(106.0);

    // Upper Hero Workspace: Spacious unlocks inline Quick-App Mini-Mixer beside Now Playing!
    if inp.media_mixer_open {
        let hero = Rect::new(body.x, body.y, body.w, hero_h);
        let hero_rim = if pal.is_chromatic_accent {
            Some(pal.accent_border.with_alpha(0.42))
        } else {
            None
        };
        draw_surface_card(c, pal, hero, cr, false, hero_rim, alpha);
        draw_media_per_app_mixer(c, inp, f, m, hero, alpha, hits);
    } else if m.is_spacious() && body.w >= 540.0 {
        let np_w = ((body.w - gap) * 0.67).round();
        let qm_x = body.x + np_w + gap;
        let qm_w = (body.w - np_w - gap).max(150.0);
        let hero = Rect::new(body.x, body.y, np_w, hero_h);
        let qm_r = Rect::new(qm_x, body.y, qm_w, hero_h);
        let hero_rim = if inp.media.is_playing && pal.is_chromatic_accent {
            Some(pal.accent_border.with_alpha(0.42))
        } else {
            None
        };
        draw_surface_card(c, pal, hero, cr, false, hero_rim, alpha);
        draw_media_now_playing(c, inp, f, m, hero, alpha, hits);
        draw_surface_card(c, pal, qm_r, cr, false, None, alpha);
        draw_spacious_quick_mix_panel(c, inp, f, m, qm_r, 3, alpha, hits);
    } else {
        let hero = Rect::new(body.x, body.y, body.w, hero_h);
        let hero_rim = if inp.media.is_playing && pal.is_chromatic_accent {
            Some(pal.accent_border.with_alpha(0.42))
        } else {
            None
        };
        draw_surface_card(c, pal, hero, cr, false, hero_rim, alpha);
        draw_media_now_playing(c, inp, f, m, hero, alpha, hits);
    }

    // Bottom Strip: Obsidian Signature OLED Micro-Dial + 20-Segment Level Bar (Left) | Stealth Output Capsule (Right)
    let strip_y = body.y + hero_h + gap;
    let vol_card_w = ((body.w - gap) * 0.58).round();
    let out_card_x = body.x + vol_card_w + gap;
    let out_card_w = (body.w - vol_card_w - gap).max(140.0);
    let vol_card = Rect::new(body.x, strip_y, vol_card_w, audio_strip_h);

    draw_surface_card(
        c,
        pal,
        vol_card,
        cr,
        false,
        if inp.audio.muted {
            Some(pal.danger.with_alpha(0.54))
        } else {
            None
        },
        alpha,
    );

    // LEFT: Obsidian OLED 270° Rotary Micro-Dial + Center Mute Cap
    let dial_r = (audio_strip_h * 0.30).clamp(15.0, 19.5);
    let dial_cx = vol_card.x + dial_r + 12.0;
    let dial_cy = vol_card.y + audio_strip_h * 0.5 + 0.5;
    let v_frac = if inp.audio.muted { 0.0 } else { inp.audio.volume.clamp(0.0, 1.0) };
    let v_col = if inp.audio.muted {
        pal.danger
    } else if v_frac > 0.92 {
        Rgba::hex(0xFF453A, 1.0)
    } else if v_frac > 0.80 {
        pal.accent.mix(pal.amber, ((v_frac - 0.80) / 0.12).clamp(0.0, 1.0))
    } else {
        pal.accent
    };
    let dial_hit = Rect::new(dial_cx - dial_r - 5.0, dial_cy - dial_r - 5.0, (dial_r + 5.0) * 2.0, (dial_r + 5.0) * 2.0);
    let dial_hov = is_hovered(inp, dial_hit) || inp.dragging_vol_active;
    let mute_r = Rect::new(dial_cx - 11.0, dial_cy - 11.0, 22.0, 22.0);
    let mute_hov = is_hovered(inp, mute_r);

    // 13 crisp radial detent micro-ticks around outer perimeter
    for ti in 0..13usize {
        let tf = ti as f32 / 12.0;
        let ang = 2.356_194_5 + tf * 4.712_389;
        let t_in = dial_r + 2.6;
        let t_out = dial_r + if ti % 4 == 0 { 5.0 } else { 4.0 };
        let lit = !inp.audio.muted && tf <= v_frac + 0.02;
        c.draw_line(
            dial_cx + ang.cos() * t_in,
            dial_cy + ang.sin() * t_in,
            dial_cx + ang.cos() * t_out,
            dial_cy + ang.sin() * t_out,
            1.0,
            if lit { v_col.with_alpha(0.76 * alpha) } else { Rgba::hex(0xFFFFFF, 0.13 * alpha) },
        );
    }
    // 270° OLED track + active luminous sweep + tip spark
    c.draw_arc_span(dial_cx, dial_cy, dial_r, 2.356_194_5, 4.712_389, 2.6, Rgba::hex(0x1E2028, alpha));
    if v_frac > 0.008 {
        let sweep = 4.712_389 * v_frac;
        if dial_hov {
            c.draw_arc_span(dial_cx, dial_cy, dial_r, 2.356_194_5, sweep, 4.8, v_col.with_alpha(0.22 * alpha));
        }
        c.draw_arc_span(dial_cx, dial_cy, dial_r, 2.356_194_5, sweep, 2.6, v_col.fade(alpha));
        let tip_a = 2.356_194_5 + sweep;
        c.fill_circle(dial_cx + tip_a.cos() * dial_r, dial_cy + tip_a.sin() * dial_r, 1.8, Rgba::hex(0xFFFFFF, 0.96 * alpha));
    }
    // Center recessed stealth Mute disc
    let cap_r = (dial_r * 0.64).clamp(10.0, 12.5);
    c.fill_circle(
        dial_cx,
        dial_cy,
        cap_r,
        if inp.audio.muted {
            pal.danger.with_alpha(0.22 * alpha)
        } else if mute_hov {
            Rgba::hex(0x1E2028, alpha)
        } else {
            Rgba::hex(0x07080B, alpha)
        },
    );
    if pal.border_level > 0 || inp.audio.muted {
        c.stroke_circle(
            dial_cx,
            dial_cy,
            cap_r,
            1.0,
            if inp.audio.muted {
                pal.danger.with_alpha(0.75 * alpha)
            } else {
                Rgba::hex(0xFFFFFF, (if mute_hov { 0.28 } else { 0.12 }) * alpha)
            },
        );
    }
    draw_speaker_icon(
        c,
        dial_cx,
        dial_cy,
        0.70,
        inp.audio.muted,
        inp.audio.volume,
        if inp.audio.muted { pal.danger } else { pal.text_primary }.fade(alpha),
    );
    // Push center Mute BEFORE outer rotary dial!
    hits.push(HitTarget { rect: mute_r, action: UiAction::AudioToggleMute });
    hits.push(HitTarget { rect: dial_hit, action: UiAction::AudioVolumeDial });

    // RIGHT: Precision 20-Segment OLED Level Bar + Live dB & % Readout
    let seg_x = dial_cx + dial_r + 13.0;
    let seg_w = (vol_card.x + vol_card.w - seg_x - 11.0).max(76.0);
    let hdr_y = vol_card.y + (audio_strip_h * 0.16).round();
    let hdr_h = 15.0;

    c.draw_tracked_label(
        "MASTER",
        &f.focus_label,
        seg_x,
        hdr_y,
        52.0,
        hdr_h,
        pal.text_muted.fade(alpha),
        align_left(),
        0.85,
        None,
    );
    if !m.is_compact() {
        let db_s = fmt_volume_db(inp.audio.volume, inp.audio.muted);
        c.draw_text(
            &db_s,
            &f.mono_10,
            seg_x + 54.0,
            hdr_y,
            52.0,
            hdr_h,
            pal.text_muted.with_alpha(0.72 * alpha),
            align_left(),
            None,
        );
    }
    let vol_txt = if inp.audio.muted {
        "MUTED".to_string()
    } else {
        format!("{}%", (inp.audio.volume * 100.0).round() as i32)
    };
    c.draw_text(
        &vol_txt,
        &f.mono_12_semi,
        seg_x + seg_w - 48.0,
        hdr_y - 1.0,
        48.0,
        hdr_h + 2.0,
        if inp.audio.muted { pal.danger } else if inp.dragging_vol_active { v_col } else { pal.text_primary }.fade(alpha),
        align_right(),
        None,
    );

    let bar_h = 9.0;
    let bar_y = vol_card.y + audio_strip_h - 11.0 - bar_h;
    let vol_hit_r = Rect::new(seg_x - 4.0, bar_y - 8.0, seg_w + 8.0, bar_h + 16.0);
    let seg_hov = is_hovered(inp, vol_hit_r) || inp.dragging_vol_active;
    let segs = if m.is_compact() { 16usize } else { 20usize };
    let seg_gap = 2.4;
    let one_w = ((seg_w - seg_gap * (segs - 1) as f32) / segs as f32).max(2.5);
    let peak = if inp.audio.muted { 0.0 } else { inp.audio.live_peak.clamp(0.0, 1.0) };
    for si in 0..segs {
        let sf = (si as f32 + 0.5) / segs as f32;
        let sx = seg_x + si as f32 * (one_w + seg_gap);
        let col = if !inp.audio.muted && sf <= v_frac + 0.015 {
            let tip_boost = if (v_frac - sf).abs() < 0.08 { 0.16 } else { 0.0 };
            v_col.mix(Rgba::hex(0xFFFFFF, 1.0), tip_boost).with_alpha(0.94 * alpha)
        } else if peak > 0.03 && sf <= peak {
            pal.emerald.with_alpha(0.32 * alpha)
        } else {
            Rgba::hex(0x1B1C22, alpha)
        };
        c.fill_rr(sx, bar_y, one_w, bar_h, 1.6, col);
    }
    // Pre-mute ghost pip or hover/drag laser caliper needle
    if inp.audio.muted && inp.audio.volume > 0.04 {
        let gx = seg_x + seg_w * inp.audio.volume.clamp(0.0, 1.0);
        c.fill_rr(gx - 1.0, bar_y - 2.0, 2.0, bar_h + 4.0, 1.0, Rgba::hex(0xFFFFFF, 0.34 * alpha));
    } else if seg_hov {
        let kx = (seg_x + seg_w * v_frac).clamp(seg_x + 1.0, seg_x + seg_w - 1.0);
        c.fill_radial_circle(kx, bar_y + bar_h * 0.5, 9.0, v_col.with_alpha(0.32 * alpha), v_col.with_alpha(0.0));
        c.fill_rr(kx - 1.2, bar_y - 2.5, 2.4, bar_h + 5.0, 1.2, Rgba::hex(0xFFFFFF, 0.98 * alpha));
    }
    hits.push(HitTarget {
        rect: vol_hit_r,
        action: UiAction::AudioVolumeSlider,
    });

    // RIGHT: Refined Obsidian Stealth Audio Output Capsule
    let out_r = Rect::new(out_card_x, strip_y, out_card_w, audio_strip_h);
    let out_hov = is_hovered(inp, out_r);
    draw_surface_card(
        c,
        pal,
        out_r,
        cr,
        out_hov,
        if out_hov { Some(pal.accent_border.with_alpha(0.55)) } else { None },
        alpha,
    );

    let out_name = inp.audio.short_active_output();
    let out_kind = inp.audio.active_output_kind();
    let total_outs = inp.audio.outputs.len();
    let active_out_idx = inp.audio.outputs.iter().position(|o| o.is_default).unwrap_or(0);
    let is_headset = matches!(out_kind, "Headset" | "Bluetooth" | "Virtual");

    let med_d = (audio_strip_h * 0.55).clamp(28.0, 35.0).round();
    let dev_cx = out_r.x + 10.0 + med_d * 0.5;
    let dev_cy = out_r.y + audio_strip_h * 0.5;
    c.fill_circle(dev_cx, dev_cy, med_d * 0.5, Rgba::hex(if out_hov { 0x16181F } else { 0x08090D }, alpha));
    if pal.border_level > 0 || out_hov {
        c.stroke_circle(
            dev_cx,
            dev_cy,
            med_d * 0.5,
            1.0,
            if out_hov { pal.accent_border.with_alpha(0.58 * alpha) } else { Rgba::hex(0xFFFFFF, 0.11 * alpha) },
        );
    }
    let ico_col = if out_hov { pal.accent } else { pal.text_primary.with_alpha(0.88) }.fade(alpha);
    if is_headset {
        draw_headphones_icon(c, dev_cx, dev_cy, 0.86, ico_col);
    } else {
        draw_speaker_icon(c, dev_cx, dev_cy, 0.76, false, 0.8, ico_col);
    }
    // Live emerald/amber hardware routing beacon pinned cleanly to bottom-right of medallion
    let led_x = dev_cx + med_d * 0.34;
    let led_y = dev_cy + med_d * 0.34;
    let led_col = if inp.audio.is_virtual_cable { pal.amber } else { pal.emerald };
    c.fill_circle(led_x, led_y, 3.8, Rgba::hex(0x0D0E11, alpha));
    c.fill_circle(led_x, led_y, 2.5, led_col.fade(alpha));

    // Right tactile double-chevron pill
    let chev_w = if total_outs > 1 { 22.0 } else { 8.0 };
    if total_outs > 1 {
        let cr_box = Rect::new(out_r.x + out_r.w - 26.0, dev_cy - 13.0, 18.0, 26.0);
        if out_hov {
            c.fill_rr(cr_box.x, cr_box.y, cr_box.w, cr_box.h, m.ctl_r(cr_box.h), Rgba::hex(0xFFFFFF, 0.08 * alpha));
        }
        let cx = cr_box.x + cr_box.w * 0.5;
        let cc = if out_hov { pal.accent } else { pal.text_muted.with_alpha(0.68) }.fade(alpha);
        c.draw_line(cx - 2.6, dev_cy - 2.2, cx, dev_cy - 4.5, 1.3, cc);
        c.draw_line(cx, dev_cy - 4.5, cx + 2.6, dev_cy - 2.2, 1.3, cc);
        c.draw_line(cx - 2.6, dev_cy + 2.2, cx, dev_cy + 4.5, 1.3, cc);
        c.draw_line(cx, dev_cy + 4.5, cx + 2.6, dev_cy + 2.2, 1.3, cc);
    }

    let text_x = out_r.x + 10.0 + med_d + 9.0;
    let text_w = (out_r.x + out_r.w - text_x - chev_w - 6.0).max(50.0);
    let r1_h = 12.0;
    let r2_h = 17.0;
    let r3_h = 12.0;
    let show_meta = audio_strip_h >= 60.0;
    let blk_h = r1_h + 2.0 + r2_h + if show_meta { r3_h } else { 0.0 };
    let y1 = out_r.y + ((audio_strip_h - blk_h) * 0.5).round();

    c.draw_tracked_label("OUTPUT", &f.focus_label, text_x, y1, 52.0, r1_h, pal.text_muted.fade(alpha), align_left(), 0.85, None);
    if total_outs > 1 {
        let pip_cy = y1 + r1_h * 0.5;
        if total_outs <= 6 {
            let dot_d = 2.6;
            let act_w = 8.0;
            let pip_gap = 3.0;
            let pw = act_w + (total_outs - 1) as f32 * (dot_d + pip_gap);
            let mut px = text_x + text_w - pw;
            for i in 0..total_outs {
                if i == active_out_idx {
                    c.fill_rr(px, pip_cy - dot_d * 0.5, act_w, dot_d, dot_d * 0.5, pal.accent.fade(alpha));
                    px += act_w + pip_gap;
                } else {
                    c.fill_rr(px, pip_cy - dot_d * 0.5, dot_d, dot_d, dot_d * 0.5, Rgba::hex(0xFFFFFF, 0.24 * alpha));
                    px += dot_d + pip_gap;
                }
            }
        } else {
            let idx_lbl = format!("{}/{}", active_out_idx + 1, total_outs);
            c.draw_text(&idx_lbl, &f.mono_10, text_x + text_w - 28.0, y1, 28.0, r1_h, pal.text_muted.fade(alpha), align_right(), None);
        }
    }
    c.draw_text(&out_name, &f.ui_12, text_x, y1 + r1_h + 2.0, text_w, r2_h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
    if show_meta {
        let meta = if total_outs > 1 {
            format!("{} · {}/{}", out_kind, active_out_idx + 1, total_outs)
        } else {
            format!("{} · Active", out_kind)
        };
        c.draw_text(&meta, &f.ui_10, text_x, y1 + r1_h + 2.0 + r2_h, text_w, r3_h, pal.text_muted.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
    }
    hits.push(HitTarget {
        rect: out_r,
        action: UiAction::AudioCycleOutput,
    });
}

/// Bespoke #5 Graphite Cockpit Blade Media Tab — Machined B&O / Porsche 270° Rotary Volume Dial + Balanced Console!
/// - Top Hero Stage: Larger album art (`up to 76px`), adaptive B&O stereo spectrum (`8 / 12 / 16` bars),
///   Spacious unlocks inline Live Quick-App Mini-Mixer, plus razor-thin metallic seek rail.
/// - Bottom Asymmetric 3-Pod Switchboard (`79px` Standard): Output Capsule | Circular Machined Transport | 270° Rotary Volume Dial!
fn draw_tab_media_graphite(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;
    let gap = m.gap;
    let switch_h = if m.is_compact() {
        66.0
    } else if m.is_spacious() {
        86.0
    } else {
        79.0
    };
    let hero_h = (body.h - switch_h - gap).max(106.0);
    let hero_accent = pal.accent;
    let hero_accent2 = if pal.is_chromatic_accent {
        hero_accent.mix(Rgba::hex(0x000000, 1.0), 0.14)
    } else {
        Rgba::hex(0xCFD5DF, 1.0)
    };
    let hero_ink = pal.text_on_accent;

    // 1. TOP NOW PLAYING STAGE (Spacious unlocks side-by-side Live Quick-App Mini-Mixer!)
    let show_qm = m.is_spacious() && !inp.media_mixer_open && body.w >= 540.0;
    let hero_w = if show_qm { ((body.w - gap) * 0.68).round() } else { body.w };
    let hero = Rect::new(body.x, body.y, hero_w, hero_h);
    let hero_rim = if (inp.media.is_playing || inp.media_mixer_open) && pal.is_chromatic_accent {
        Some(pal.accent_border.with_alpha(0.36))
    } else {
        None
    };
    draw_surface_card(c, pal, hero, cr, false, hero_rim, alpha);

    if show_qm {
        let qm_r = Rect::new(hero.x + hero.w + gap, body.y, (body.w - hero_w - gap).max(150.0), hero_h);
        draw_surface_card(c, pal, qm_r, cr, false, None, alpha);
        draw_spacious_quick_mix_panel(c, inp, f, m, qm_r, 3, alpha, hits);
    }

    if inp.media_mixer_open {
        draw_media_per_app_mixer(c, inp, f, m, hero, alpha, hits);
    } else {
        let pad = 11.0;
        let seek_h = 12.0;
        let seek_cy = hero.y + hero.h - pad - seek_h * 0.5 + 2.0;
        let upper_h = (seek_cy - (hero.y + pad) - 8.0).max(52.0);

        // Discreet right-side Per-App Mixer square button
        let mix_sz = 26.0;
        let mix_r = Rect::new(
            hero.x + hero.w - pad - mix_sz,
            hero.y + pad + (upper_h - mix_sz) * 0.5,
            mix_sz,
            mix_sz,
        );
        let mix_rad = m.ctl_r(mix_sz);
        let mix_hov = is_hovered(inp, mix_r);
        c.fill_rr(mix_r.x, mix_r.y, mix_r.w, mix_r.h, mix_rad, Rgba::hex(0xFFFFFF, (if mix_hov { 0.12 } else { 0.05 }) * alpha));
        if pal.border_level > 0 || mix_hov {
            c.stroke_rr(mix_r.x, mix_r.y, mix_r.w, mix_r.h, mix_rad, 1.0, Rgba::hex(0xFFFFFF, (if mix_hov { 0.28 } else { 0.10 }) * alpha));
        }
        draw_mixer_sliders_icon(
            c,
            mix_r.x + mix_r.w * 0.5,
            mix_r.y + mix_r.h * 0.5,
            0.84,
            Rgba::hex(0xFFFFFF, (if mix_hov { 0.98 } else { 0.68 }) * alpha),
        );
        hits.push(HitTarget {
            rect: mix_r,
            action: UiAction::MediaToggleMixer,
        });

        // Adaptive B&O Stereo Spectrum Visualizer (8 bars Compact | 12 Standard | 14 Spacious next to Quick-Mixer!)
        let eq_bars: usize = if m.is_compact() { 8 } else if show_qm { 10 } else if m.is_spacious() { 16 } else { 12 };
        let bar_w = 2.8;
        let bar_gap = 2.8;
        let eq_w = eq_bars as f32 * bar_w + (eq_bars as f32 - 1.0) * bar_gap;
        let eq_x = mix_r.x - eq_w - 11.0;
        let eq_h = (upper_h * 0.62).clamp(32.0, 52.0);
        let eq_bot = hero.y + pad + (upper_h + eq_h) * 0.5;
        let shape_weights: [f32; 16] = [
            0.36, 0.62, 0.88, 0.72, 1.00, 0.56, 0.80, 0.94,
            0.60, 0.44, 0.74, 0.48, 0.84, 0.66, 0.52, 0.38,
        ];
        let live_play = inp.media.has_session && inp.media.is_playing && !inp.media.is_app_muted;
        for bi in 0..eq_bars {
            let src_i = (bi * 5) / eq_bars;
            let raw_lvl = inp.audio.eq_bars[src_i.min(4)].clamp(0.15, 1.0);
            let lvl = if live_play {
                (0.26 + raw_lvl * 0.74 * shape_weights[bi % 16]).clamp(0.16, 1.0)
            } else {
                0.16
            };
            let bh = (lvl * eq_h).clamp(4.0, eq_h);
            let bx = eq_x + bi as f32 * (bar_w + bar_gap);
            let by = eq_bot - bh;
            c.fill_linear_rr(
                bx,
                by,
                bar_w,
                bh,
                bar_w * 0.5,
                false,
                &[(0.0, hero_accent.fade(alpha)), (1.0, Rgba::hex(0xFFFFFF, 0.12 * alpha))],
            );
        }

        // Left: Larger sculpted Album Art (fills hero cleanly — zero empty vertical void!)
        let art_sz = upper_h.min(if m.is_compact() { 58.0 } else if m.is_spacious() { 82.0 } else { 72.0 }).clamp(48.0, 84.0);
        let art_x = hero.x + pad;
        let art_y = hero.y + pad + ((upper_h - art_sz) * 0.5).max(0.0);
        let art_r = m.nested_r(cr, pad * 0.45).min(art_sz * 0.24);

        if !inp.media.has_session || !c.draw_rounded_art_rect(art_x, art_y, art_sz, art_sz, art_r, alpha) {
            c.fill_linear_rr(
                art_x,
                art_y,
                art_sz,
                art_sz,
                art_r,
                true,
                &[
                    (0.0, Rgba::hex(0x20242E, alpha)),
                    (1.0, Rgba::hex(0x11141B, alpha)),
                ],
            );
            let ico_sz = (art_sz * 0.46).clamp(22.0, 34.0).round();
            if !inp.media.has_session
                || !c.draw_app_icon(
                    &inp.media.source_key,
                    art_x + (art_sz - ico_sz) * 0.5,
                    art_y + (art_sz - ico_sz) * 0.5,
                    ico_sz,
                    alpha,
                )
            {
                let acx = art_x + art_sz * 0.5;
                let acy = art_y + art_sz * 0.5;
                c.stroke_circle(acx, acy, art_sz * 0.34, 1.0, Rgba::hex(0xFFFFFF, 0.08 * alpha));
                c.stroke_circle(acx, acy, art_sz * 0.24, 1.0, Rgba::hex(0xFFFFFF, 0.06 * alpha));
                draw_tab_icon(c, TabId::Media, acx, acy, 1.15, Rgba::hex(0xFFFFFF, 0.72 * alpha));
            }
        }
        if pal.border_level > 0 {
            c.stroke_rr(art_x, art_y, art_sz, art_sz, art_r, 1.0, Rgba::hex(0xFFFFFF, 0.14 * alpha));
        }

        if inp.media.has_session && inp.media.session_count > 1 {
            let bd = 17.0;
            let bx = art_x + art_sz - bd - 2.0;
            let by = art_y + art_sz - bd - 2.0;
            let br = Rect::new(bx, by, bd, bd);
            c.fill_circle(bx + bd * 0.5, by + bd * 0.5, bd * 0.5, Rgba::hex(0x090B10, 0.84 * alpha));
            c.stroke_circle(bx + bd * 0.5, by + bd * 0.5, bd * 0.5, 1.0, Rgba::hex(0xFFFFFF, 0.28 * alpha));
            let ch = format!("{}", inp.media.session_index + 1);
            c.draw_text(&ch, &f.mono_10, bx, by, bd, bd, hero_accent.fade(alpha), align_center(), None);
            hits.push(HitTarget { rect: br, action: UiAction::MediaCycleSession });
        }

        let info_x = art_x + art_sz + 12.0;
        let info_w = (eq_x - info_x - 10.0).max(80.0);

        if inp.media.has_session {
            let t_h = 20.0;
            let a_h = 15.0;
            let tm_h = 14.0;
            let blk_h = t_h + a_h + tm_h + 4.0;
            let iy = art_y + ((art_sz - blk_h) * 0.5).max(0.0);

            c.draw_text(
                &inp.media.title,
                &f.ui_14_bold,
                info_x,
                iy,
                info_w,
                t_h,
                pal.text_primary.fade(alpha),
                align_left(),
                f.ellipsis_ui_14.as_ref(),
            );
            let sub_txt = if !inp.media.artist.is_empty() && !inp.media.source.is_empty() {
                if inp.media.session_count > 1 {
                    format!("{} · {} ({}/{})", inp.media.artist, inp.media.source, inp.media.session_index + 1, inp.media.session_count)
                } else {
                    format!("{} · {}", inp.media.artist, inp.media.source)
                }
            } else if !inp.media.artist.is_empty() {
                inp.media.artist.clone()
            } else {
                inp.media.source.clone()
            };
            let sub_r = Rect::new(info_x, iy + t_h + 1.0, info_w, a_h);
            c.draw_text(&sub_txt, &f.ui_11_reg, sub_r.x, sub_r.y, sub_r.w, sub_r.h, pal.text_secondary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
            if inp.media.session_count > 1 {
                hits.push(HitTarget { rect: sub_r, action: UiAction::MediaCycleSession });
            }

            let time_txt = if inp.media.is_live_stream {
                "LIVE STREAM".to_string()
            } else if inp.media.duration_secs > 1.0 {
                format!("{} / {}", fmt_media_time(inp.media.live_position_secs()), fmt_media_time(inp.media.duration_secs))
            } else if inp.media.is_playing {
                "Playing".to_string()
            } else {
                "Paused".to_string()
            };
            c.draw_text(
                &time_txt,
                &f.mono_10,
                info_x,
                sub_r.y + a_h + 2.0,
                info_w,
                tm_h,
                if inp.media.is_live_stream { pal.danger } else { pal.text_muted }.fade(alpha),
                align_left(),
                None,
            );
        } else {
            let cy = art_y + art_sz * 0.5;
            c.draw_text("No Active Media", &f.ui_13_semi, info_x, cy - 16.0, info_w, 18.0, pal.text_primary.fade(alpha), align_left(), None);
            c.draw_text("Play Spotify, YouTube or media", &f.ui_11_reg, info_x, cy + 3.0, info_w, 15.0, pal.text_muted.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
        }

        // Bottom of Hero: Razor-thin metallic seek rail
        let sx = hero.x + pad;
        let sw = (hero.w - pad * 2.0).max(40.0);
        let seek_hit = Rect::new(sx - 2.0, seek_cy - 8.0, sw + 4.0, 16.0);
        let can_seek = inp.media.has_session && inp.media.can_seek && inp.media.duration_secs > 1.0 && !inp.media.is_live_stream;
        let seek_hov = can_seek && (is_hovered(inp, seek_hit) || inp.dragging_seek_active);
        let th = if seek_hov { 4.2 } else { 3.2 };
        let ty = seek_cy - th * 0.5;
        let frac = if inp.media.is_live_stream {
            1.0
        } else if inp.media.has_session && inp.media.duration_secs > 1.0 {
            inp.media.progress_fraction().clamp(0.0, 1.0)
        } else {
            0.0
        };
        c.fill_rr(sx, ty, sw, th, th * 0.5, Rgba::hex(0xFFFFFF, 0.12 * alpha));
        if frac > 0.004 {
            let fw = (sw * frac).clamp(th.min(sw), sw);
            let bar_col = if inp.media.is_live_stream { pal.danger } else { hero_accent };
            c.fill_rr(sx, ty, fw, th, th * 0.5, bar_col.fade(alpha));
            if seek_hov || inp.media.is_playing {
                let kx = (sx + fw).clamp(sx + 2.0, sx + sw - 2.0);
                let kr = if seek_hov { 4.8 } else { 3.4 };
                c.fill_radial_circle(kx, seek_cy, kr * 2.1, bar_col.with_alpha(0.38 * alpha), bar_col.with_alpha(0.0));
                c.fill_circle(kx, seek_cy, kr, Rgba::hex(0xFFFFFF, 0.98 * alpha));
            }
        }
        if can_seek {
            hits.push(HitTarget { rect: seek_hit, action: UiAction::MediaSeekBar });
        }
    }

    // 2. BOTTOM ASYMMETRIC 3-POD COCKPIT SWITCHBOARD (`37%` Output | `29%` Transport | `34%` 270° Rotary Volume Dial!)
    let sw_y = body.y + hero_h + gap;
    let pods_avail = body.w - gap * 2.0;
    let pod1_w = (pods_avail * 0.37).round();
    let pod2_w = (pods_avail * 0.29).round();
    let pod3_w = (pods_avail - pod1_w - pod2_w).max(120.0);
    let pod1_r = Rect::new(body.x, sw_y, pod1_w, switch_h);
    let pod2_r = Rect::new(pod1_r.x + pod1_w + gap, sw_y, pod2_w, switch_h);
    let pod3_r = Rect::new(pod2_r.x + pod2_w + gap, sw_y, pod3_w, switch_h);

    // POD 1: REFINED GRAPHITE AUDIO OUTPUT CAPSULE
    let out_hov = is_hovered(inp, pod1_r);
    draw_surface_card(
        c,
        pal,
        pod1_r,
        cr,
        out_hov,
        if out_hov { Some(pal.accent_border.with_alpha(0.45)) } else { None },
        alpha,
    );
    let opad = 10.0;
    let out_name = inp.audio.short_active_output();
    let out_kind = inp.audio.active_output_kind();
    let total_outs = inp.audio.outputs.len();
    let active_out_idx = inp.audio.outputs.iter().position(|o| o.is_default).unwrap_or(0);
    let is_headset = matches!(out_kind, "Headset" | "Bluetooth" | "Virtual");

    // Top row: live status LED + tracked OUTPUT + clean hardware index pips
    let ohdr_y = pod1_r.y + 8.0;
    let ohdr_h = 12.0;
    let led_col = if inp.audio.is_virtual_cable { pal.amber } else { pal.emerald };
    c.fill_circle(pod1_r.x + opad + 2.5, ohdr_y + ohdr_h * 0.5, 2.5, led_col.fade(alpha));
    c.draw_tracked_label("OUTPUT", &f.focus_label, pod1_r.x + opad + 9.0, ohdr_y, 54.0, ohdr_h, pal.text_muted.fade(alpha), align_left(), 0.85, None);
    if total_outs > 1 {
        let pcy = ohdr_y + ohdr_h * 0.5;
        if total_outs <= 6 {
            let dd = 2.6;
            let aw = 8.5;
            let pg = 3.0;
            let pw = aw + (total_outs - 1) as f32 * (dd + pg);
            let mut px = pod1_r.x + pod1_r.w - opad - pw;
            for i in 0..total_outs {
                if i == active_out_idx {
                    c.fill_rr(px, pcy - dd * 0.5, aw, dd, dd * 0.5, hero_accent.fade(alpha));
                    px += aw + pg;
                } else {
                    c.fill_rr(px, pcy - dd * 0.5, dd, dd, dd * 0.5, Rgba::hex(0xFFFFFF, 0.22 * alpha));
                    px += dd + pg;
                }
            }
        } else {
            let lbl = format!("{}/{}", active_out_idx + 1, total_outs);
            c.draw_text(&lbl, &f.mono_10, pod1_r.x + pod1_r.w - opad - 28.0, ohdr_y, 28.0, ohdr_h, pal.text_muted.fade(alpha), align_right(), None);
        }
    }

    // Bottom row: CNC recessed icon plate + Device Name + clean route metadata + ⌃⌄ chevron capsule
    let obody_y = ohdr_y + ohdr_h + 6.0;
    let obody_h = (pod1_r.y + pod1_r.h - 9.0 - obody_y).max(28.0);
    let plate_sz = (obody_h * 0.82).clamp(26.0, 32.0).round();
    let plate_r = Rect::new(pod1_r.x + opad, obody_y + (obody_h - plate_sz) * 0.5, plate_sz, plate_sz);
    let plate_rad = m.ctl_r(plate_sz);
    c.fill_rr(plate_r.x, plate_r.y, plate_r.w, plate_r.h, plate_rad, Rgba::hex(0x07090D, alpha));
    if pal.border_level > 0 || out_hov {
        c.stroke_rr(plate_r.x, plate_r.y, plate_r.w, plate_r.h, plate_rad, 1.0, if out_hov { pal.accent_border.with_alpha(0.55 * alpha) } else { Rgba::hex(0xFFFFFF, 0.11 * alpha) });
    }
    let dev_col = if out_hov { hero_accent } else { pal.text_primary.with_alpha(0.88) }.fade(alpha);
    if is_headset {
        draw_headphones_icon(c, plate_r.x + plate_sz * 0.5, plate_r.y + plate_sz * 0.5, 0.84, dev_col);
    } else {
        draw_speaker_icon(c, plate_r.x + plate_sz * 0.5, plate_r.y + plate_sz * 0.5, 0.74, false, 0.8, dev_col);
    }

    let chev_w = if total_outs > 1 { 18.0 } else { 4.0 };
    if total_outs > 1 {
        let cbox = Rect::new(pod1_r.x + pod1_r.w - opad - 16.0, plate_r.y + 2.0, 16.0, (plate_sz - 4.0).max(18.0));
        if out_hov {
            c.fill_rr(cbox.x, cbox.y, cbox.w, cbox.h, m.ctl_r(cbox.h), Rgba::hex(0xFFFFFF, 0.08 * alpha));
        }
        let cx = cbox.x + cbox.w * 0.5;
        let cy = cbox.y + cbox.h * 0.5;
        let cc = if out_hov { hero_accent } else { pal.text_muted }.fade(alpha);
        c.draw_line(cx - 2.4, cy - 2.0, cx, cy - 4.2, 1.25, cc);
        c.draw_line(cx, cy - 4.2, cx + 2.4, cy - 2.0, 1.25, cc);
        c.draw_line(cx - 2.4, cy + 2.0, cx, cy + 4.2, 1.25, cc);
        c.draw_line(cx, cy + 4.2, cx + 2.4, cy + 2.0, 1.25, cc);
    }

    let tx1 = plate_r.x + plate_sz + 8.0;
    let tw1 = (pod1_r.x + pod1_r.w - opad - chev_w - tx1).max(40.0);
    let r1_h = 16.0;
    let r2_h = 13.0;
    let ty1 = plate_r.y + (plate_sz - r1_h - r2_h) * 0.5;
    c.draw_text(&out_name, &f.ui_12, tx1, ty1, tw1, r1_h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
    let sub1 = if total_outs > 1 {
        format!("{} · {}/{}", out_kind, active_out_idx + 1, total_outs)
    } else {
        format!("{} · Active", out_kind)
    };
    c.draw_text(&sub1, &f.ui_10, tx1, ty1 + r1_h, tw1, r2_h, pal.text_muted.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
    hits.push(HitTarget { rect: pod1_r, action: UiAction::AudioCycleOutput });

    // POD 2: MACHINED METALLIC TRANSPORT CLUSTER (Circular Hardware Keys + 38px Play Wheel!)
    draw_surface_card(c, pal, pod2_r, cr, false, None, alpha);
    let p_d = if m.is_compact() { 34.0 } else if m.is_spacious() { 42.0 } else { 38.0 };
    let side_sz = if m.is_compact() { 26.0 } else { 30.0 };
    let side_gap = if m.is_compact() { 8.0 } else { 11.0 };
    let p_cx = pod2_r.x + pod2_r.w * 0.5;
    let p_cy = pod2_r.y + switch_h * 0.5;
    let play_r = Rect::new(p_cx - p_d * 0.5, p_cy - p_d * 0.5, p_d, p_d);
    let prev_r = Rect::new(play_r.x - side_gap - side_sz, p_cy - side_sz * 0.5, side_sz, side_sz);
    let next_r = Rect::new(play_r.x + p_d + side_gap, p_cy - side_sz * 0.5, side_sz, side_sz);

    let prev_en = inp.media.has_session && (inp.media.can_prev || inp.media.is_fallback);
    let prev_hov = prev_en && is_hovered(inp, prev_r);
    c.fill_linear_rr(
        prev_r.x, prev_r.y, side_sz, side_sz, side_sz * 0.5, false,
        &[
            (0.0, Rgba::hex(if prev_hov { 0x242A37 } else { 0x181C24 }, alpha)),
            (1.0, Rgba::hex(if prev_hov { 0x161A22 } else { 0x101319 }, alpha)),
        ],
    );
    if pal.border_level > 0 || prev_hov {
        c.stroke_circle(prev_r.x + side_sz * 0.5, p_cy, side_sz * 0.5, 1.0, if prev_hov { pal.accent_border.with_alpha(0.55 * alpha) } else { Rgba::hex(0xFFFFFF, 0.10 * alpha) });
    }
    draw_prev_icon(c, prev_r.x + side_sz * 0.5, p_cy, 0.86, Rgba::hex(0xFFFFFF, (if !prev_en { 0.28 } else if prev_hov { 1.0 } else { 0.78 }) * alpha));
    if prev_en {
        hits.push(HitTarget { rect: prev_r, action: UiAction::MediaPrev });
    }

    let play_en = inp.media.has_session || inp.media.is_fallback;
    let play_hov = play_en && is_hovered(inp, play_r);
    if play_en {
        c.fill_radial_circle(p_cx, p_cy, p_d * 0.78, hero_accent.with_alpha((if play_hov { 0.34 } else { 0.20 }) * alpha), hero_accent.with_alpha(0.0));
    }
    c.fill_circle(p_cx, p_cy + 1.5, p_d * 0.5, Rgba::hex(0x000000, 0.45 * alpha));
    c.fill_linear_rr(
        play_r.x, play_r.y, p_d, p_d, p_d * 0.5, true,
        &[
            (0.0, if play_hov { hero_accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14) } else { hero_accent }.fade(if play_en { alpha } else { alpha * 0.48 })),
            (1.0, hero_accent2.fade(if play_en { alpha } else { alpha * 0.48 })),
        ],
    );
    if inp.media.is_playing {
        draw_pause_icon(c, p_cx, p_cy, 0.94, hero_ink.fade(alpha));
    } else {
        draw_play_icon(c, p_cx + 1.0, p_cy, 0.94, hero_ink.fade(alpha));
    }
    hits.push(HitTarget { rect: play_r, action: UiAction::MediaPlayPause });

    let next_en = inp.media.has_session && (inp.media.can_next || inp.media.is_fallback);
    let next_hov = next_en && is_hovered(inp, next_r);
    c.fill_linear_rr(
        next_r.x, next_r.y, side_sz, side_sz, side_sz * 0.5, false,
        &[
            (0.0, Rgba::hex(if next_hov { 0x242A37 } else { 0x181C24 }, alpha)),
            (1.0, Rgba::hex(if next_hov { 0x161A22 } else { 0x101319 }, alpha)),
        ],
    );
    if pal.border_level > 0 || next_hov {
        c.stroke_circle(next_r.x + side_sz * 0.5, p_cy, side_sz * 0.5, 1.0, if next_hov { pal.accent_border.with_alpha(0.55 * alpha) } else { Rgba::hex(0xFFFFFF, 0.10 * alpha) });
    }
    draw_next_icon(c, next_r.x + side_sz * 0.5, p_cy, 0.86, Rgba::hex(0xFFFFFF, (if !next_en { 0.28 } else if next_hov { 1.0 } else { 0.78 }) * alpha));
    if next_en {
        hits.push(HitTarget { rect: next_r, action: UiAction::MediaNext });
    }

    // POD 3: SIGNATURE PORSCHE / B&O 270° MACHINED ALUMINUM ROTARY VOLUME DIAL!
    let dial_hov_card = is_hovered(inp, pod3_r) || inp.dragging_vol_active;
    draw_surface_card(
        c,
        pal,
        pod3_r,
        cr,
        dial_hov_card,
        if inp.audio.muted { Some(pal.danger.with_alpha(0.54)) } else { None },
        alpha,
    );
    let v_frac = if inp.audio.muted { 0.0 } else { inp.audio.volume.clamp(0.0, 1.0) };
    let v_col = if inp.audio.muted {
        pal.danger
    } else if v_frac > 0.92 {
        Rgba::hex(0xFF453A, 1.0)
    } else if v_frac > 0.80 {
        hero_accent.mix(pal.amber, ((v_frac - 0.80) / 0.12).clamp(0.0, 1.0))
    } else {
        hero_accent
    };
    let r_arc = (switch_h * 0.33).clamp(20.0, 27.5);
    let r_knob = (r_arc * 0.67).clamp(13.5, 18.5);
    let d_cx = pod3_r.x + r_arc + 15.0;
    let d_cy = pod3_r.y + switch_h * 0.5 + 1.0;

    // 1. 21 Radial Precision Detent Ticks (`135°..405°`, every 5th tick longer)
    for ti in 0..21usize {
        let tf = ti as f32 / 20.0;
        let ang = 2.356_194_5 + tf * 4.712_389;
        let major = ti % 5 == 0;
        let t_in = r_arc + 3.0;
        let t_out = r_arc + if major { 6.2 } else { 4.8 };
        let lit = !inp.audio.muted && tf <= v_frac + 0.02;
        c.draw_line(
            d_cx + ang.cos() * t_in,
            d_cy + ang.sin() * t_in,
            d_cx + ang.cos() * t_out,
            d_cy + ang.sin() * t_out,
            if major { 1.2 } else { 0.95 },
            if lit { v_col.with_alpha(0.82 * alpha) } else { Rgba::hex(0xFFFFFF, (if major { 0.20 } else { 0.12 }) * alpha) },
        );
    }
    // 2. 270° Recessed Arc Groove + Live Peak Shimmer + Active Luminous Sweep
    c.draw_arc_span(d_cx, d_cy, r_arc, 2.356_194_5, 4.712_389, 2.8, Rgba::hex(0xFFFFFF, 0.10 * alpha));
    if inp.audio.live_peak > 0.02 && !inp.audio.muted {
        c.draw_arc_span(d_cx, d_cy, r_arc, 2.356_194_5, 4.712_389 * inp.audio.live_peak.clamp(0.0, 1.0), 2.8, pal.emerald.with_alpha(0.32 * alpha));
    }
    if v_frac > 0.008 {
        let sweep = 4.712_389 * v_frac;
        c.draw_arc_span(d_cx, d_cy, r_arc, 2.356_194_5, sweep, 5.2, v_col.with_alpha(0.20 * alpha));
        c.draw_arc_span(d_cx, d_cy, r_arc, 2.356_194_5, sweep, 2.8, v_col.fade(alpha));
    }
    // 3. Machined Brushed Aluminum Cap + Recessed Inner Dish + Rotating Indicator Pointer!
    let mute_r = Rect::new(d_cx - r_knob * 0.72, d_cy - r_knob * 0.72, r_knob * 1.44, r_knob * 1.44);
    let mute_hov = is_hovered(inp, mute_r);
    c.fill_circle(d_cx, d_cy + 1.5, r_knob, Rgba::hex(0x000000, 0.58 * alpha));
    c.fill_linear_rr(
        d_cx - r_knob,
        d_cy - r_knob,
        r_knob * 2.0,
        r_knob * 2.0,
        r_knob,
        false,
        &[
            (0.0, Rgba::hex(if dial_hov_card { 0x3C4354 } else { 0x303644 }, alpha)),
            (1.0, Rgba::hex(if dial_hov_card { 0x1E232E } else { 0x171B23 }, alpha)),
        ],
    );
    c.stroke_circle(d_cx, d_cy, r_knob, 1.0, Rgba::hex(0xFFFFFF, (if dial_hov_card { 0.26 } else { 0.16 }) * alpha));
    c.fill_circle(d_cx, d_cy, r_knob * 0.68, Rgba::hex(if inp.audio.muted { 0x221015 } else if mute_hov { 0x181C24 } else { 0x0E1117 }, alpha));

    // Rotating physical knurled pointer needle
    let theta = 2.356_194_5 + 4.712_389 * v_frac;
    let p_col = if inp.audio.muted { pal.danger } else { Rgba::hex(0xFFFFFF, 0.96) }.fade(alpha);
    c.draw_line(
        d_cx + theta.cos() * (r_knob * 0.52),
        d_cy + theta.sin() * (r_knob * 0.52),
        d_cx + theta.cos() * (r_knob * 0.92),
        d_cy + theta.sin() * (r_knob * 0.92),
        1.8,
        p_col,
    );
    // Center speaker mute glyph inside knob dish
    draw_speaker_icon(
        c,
        d_cx,
        d_cy,
        0.58,
        inp.audio.muted,
        inp.audio.volume,
        if inp.audio.muted { pal.danger } else if mute_hov { Rgba::hex(0xFFFFFF, 1.0) } else { pal.text_secondary }.fade(alpha),
    );
    // Push Center Mute BEFORE outer Rotary Dial HitTarget (strictly centered on (d_cx, d_cy) for accurate polar angle drag!)
    hits.push(HitTarget { rect: mute_r, action: UiAction::AudioToggleMute });
    let dial_hit_r = (r_arc + 8.0).min((pod3_r.h - 4.0) * 0.5);
    hits.push(HitTarget {
        rect: Rect::new(
            d_cx - dial_hit_r,
            d_cy - dial_hit_r,
            dial_hit_r * 2.0,
            dial_hit_r * 2.0,
        ),
        action: UiAction::AudioVolumeDial,
    });

    // 4. Right Telemetry Stack (`VOLUME` / `74%` / `-2.6 dB`)
    let rx = d_cx + r_arc + 12.0;
    let rw = (pod3_r.x + pod3_r.w - rx - 8.0).max(46.0);
    let l1_h = 12.0;
    let l2_h = 22.0;
    let l3_h = 12.0;
    let total_r_h = l1_h + l2_h + l3_h + 2.0;
    let ry0 = pod3_r.y + ((switch_h - total_r_h) * 0.5).round();
    c.draw_tracked_label("VOLUME", &f.focus_label, rx, ry0, rw, l1_h, pal.text_muted.fade(alpha), align_left(), 0.85, None);
    let pct_txt = if inp.audio.muted {
        "MUTE".to_string()
    } else {
        format!("{}%", (inp.audio.volume * 100.0).round() as i32)
    };
    c.draw_text(
        &pct_txt,
        if inp.audio.muted { &f.mono_12_semi } else { &f.focus_metric },
        rx,
        ry0 + l1_h,
        rw,
        l2_h,
        if inp.audio.muted { pal.danger } else if inp.dragging_vol_active { v_col } else { pal.text_primary }.fade(alpha),
        align_left(),
        None,
    );
    let db_txt = fmt_volume_db(inp.audio.volume, inp.audio.muted);
    c.draw_text(&db_txt, &f.mono_10, rx, ry0 + l1_h + l2_h + 1.0, rw, l3_h, pal.text_muted.fade(alpha), align_left(), None);
}

/// Bespoke #1 Sapphire HUD Satin Media Tab (Preserves Prototype #1 58.5/41.5 Bento + Fixed Split, Separate Mute Orb & Spacious 3-Stack!)
fn draw_tab_media_liquid_glass(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;
    let gap = m.gap;

    // Full-width Per-App Mixer view when Mixer orb is toggled on
    if inp.media_mixer_open {
        let mix_tint = if pal.is_chromatic_accent {
            Some(pal.accent)
        } else {
            Some(Rgba::hex(0xDCEBFF, 1.0))
        };
        draw_surface_card(c, pal, body, cr, false, mix_tint, alpha);
        draw_media_per_app_mixer(c, inp, f, m, body, alpha, hits);
        return;
    }

    let hero_accent = if pal.is_chromatic_accent {
        pal.accent
    } else {
        Rgba::hex(0xFFFFFF, 1.0)
    };
    let hero_ink = if pal.is_chromatic_accent {
        pal.text_on_accent
    } else {
        Rgba::hex(0x090B10, 1.0)
    };

    let left_ratio = if m.is_spacious() { 0.56 } else { 0.585 };
    let left_w = ((body.w - gap) * left_ratio).round();
    let right_x = body.x + left_w + gap;
    let right_w = (body.w - left_w - gap).max(140.0);
    let left_r = Rect::new(body.x, body.y, left_w, body.h);

    // =========================================================================
    // LEFT CARD: FULL-HEIGHT SAPPHIRE NOW PLAYING CARD (PURE OPTICAL CRYSTAL ON SILVER!)
    // =========================================================================
    let np_tint = if pal.is_chromatic_accent {
        Some(pal.accent)
    } else if let Some((tr, tg, tb)) = inp.media.art_tint {
        Some(Rgba::new(tr.max(0.35), tg.max(0.35), tb.max(0.45), 1.0))
    } else {
        Some(Rgba::hex(0xDCEBFF, 1.0))
    };
    draw_surface_card(c, pal, left_r, cr, false, np_tint, alpha);

    let pad = 12.0;

    // Quiet top header aligned with OUTPUT card baseline (eliminates dead upper space & artist truncation!)
    let hdr_y = left_r.y + 9.0;
    let hdr_h = 16.0;
    let src_dot_col = if inp.media.has_session && inp.media.is_playing && !inp.media.is_app_muted {
        hero_accent
    } else if inp.media.is_app_muted {
        pal.danger
    } else {
        Rgba::hex(0xFFFFFF, 0.36)
    };
    c.fill_circle(left_r.x + pad + 2.8, hdr_y + hdr_h * 0.5, 2.6, src_dot_col.fade(alpha));
    let hdr_lbl = if inp.media.has_session {
        let src = if inp.media.source.is_empty() { "NOW PLAYING" } else { inp.media.source.as_str() };
        if inp.media.session_count > 1 {
            format!("{} · {}/{}", src.to_ascii_uppercase(), inp.media.session_index + 1, inp.media.session_count)
        } else {
            src.to_ascii_uppercase()
        }
    } else {
        "NOW PLAYING".to_string()
    };

    // Discreet top-right circular Mixer orb aligned cleanly on the header row
    let mix_sz = 20.0;
    let mix_r = Rect::new(left_r.x + left_r.w - pad - mix_sz, hdr_y + (hdr_h - mix_sz) * 0.5, mix_sz, mix_sz);
    let hdr_r = Rect::new(left_r.x + pad + 9.5, hdr_y, (mix_r.x - (left_r.x + pad + 9.5) - 6.0).max(60.0), hdr_h);
    c.draw_tracked_label(&hdr_lbl, &f.focus_label, hdr_r.x, hdr_r.y, hdr_r.w, hdr_r.h, Rgba::hex(0xFFFFFF, 0.64 * alpha), align_left(), 0.85, f.ellipsis_mono_10.as_ref());
    if inp.media.has_session && inp.media.session_count > 1 {
        hits.push(HitTarget { rect: hdr_r, action: UiAction::MediaCycleSession });
    }

    let mix_hov = is_hovered(inp, mix_r);
    c.fill_circle(mix_r.x + mix_sz * 0.5, mix_r.y + mix_sz * 0.5, mix_sz * 0.5, Rgba::hex(0xFFFFFF, (if mix_hov { 0.20 } else { 0.095 }) * alpha));
    if pal.border_level > 0 || mix_hov {
        c.stroke_circle(mix_r.x + mix_sz * 0.5, mix_r.y + mix_sz * 0.5, mix_sz * 0.5, 0.9, Rgba::hex(0xFFFFFF, (if mix_hov { 0.34 } else { 0.14 }) * alpha));
    }
    draw_mixer_sliders_icon(c, mix_r.x + mix_sz * 0.5, mix_r.y + mix_sz * 0.5, 0.76, Rgba::hex(0xFFFFFF, (if mix_hov { 1.0 } else { 0.74 }) * alpha));
    hits.push(HitTarget { rect: mix_r, action: UiAction::MediaToggleMixer });

    // Transport button geometry anchored cleanly near bottom of Left Card
    let play_d = if m.is_compact() { 34.0 } else if m.is_spacious() { 42.0 } else { 38.0 };
    let side_d = if m.is_compact() { 28.0 } else if m.is_spacious() { 34.0 } else { 31.0 };
    let play_y = left_r.y + left_r.h - pad - play_d;
    let side_y = play_y + (play_d - side_d) * 0.5;
    let content_top = hdr_y + hdr_h + 10.0;
    let upper_h = (play_y - content_top - 10.0).max(54.0);

    let art_sz = upper_h.min(if m.is_compact() { 58.0 } else if m.is_spacious() { 86.0 } else { 76.0 }).clamp(52.0, 88.0);
    let art_x = left_r.x + pad;
    let art_y = content_top + ((upper_h - art_sz) * 0.5).max(0.0);
    let art_r = m.nested_r(cr, pad * 0.45).min(art_sz * 0.28);

    c.fill_rr(art_x, art_y + 2.5, art_sz, art_sz, art_r, Rgba::hex(0x000000, 0.28 * alpha));
    if !inp.media.has_session || !c.draw_rounded_art_rect(art_x, art_y, art_sz, art_sz, art_r, alpha) {
        c.fill_linear_rr(
            art_x, art_y, art_sz, art_sz, art_r, true,
            &[
                (0.0, Rgba::hex(0xFFFFFF, 0.16 * alpha)),
                (0.55, Rgba::hex(0xDCEBFF, 0.10 * alpha)),
                (1.0, Rgba::hex(0x0F172A, 0.34 * alpha)),
            ],
        );
        let ico_sz = (art_sz * 0.46).clamp(24.0, 36.0).round();
        if !inp.media.has_session
            || !c.draw_app_icon(&inp.media.source_key, art_x + (art_sz - ico_sz) * 0.5, art_y + (art_sz - ico_sz) * 0.5, ico_sz, alpha)
        {
            draw_tab_icon(c, TabId::Media, art_x + art_sz * 0.5, art_y + art_sz * 0.5, 1.4, Rgba::hex(0xFFFFFF, 0.86 * alpha));
        }
    }
    if pal.border_level > 0 {
        c.stroke_rr(art_x, art_y, art_sz, art_sz, art_r, 1.0, Rgba::hex(0xFFFFFF, 0.22 * alpha));
    }

    if inp.media.has_session {
        let b_d = 18.0;
        let bx = art_x + art_sz - b_d - 3.0;
        let by = art_y + art_sz - b_d - 3.0;
        let b_r = Rect::new(bx, by, b_d, b_d);
        let b_hov = inp.media.session_count > 1 && is_hovered(inp, b_r);
        c.fill_circle(bx + b_d * 0.5, by + b_d * 0.5, b_d * 0.5, Rgba::hex(0x090C12, (if b_hov { 0.86 } else { 0.68 }) * alpha));
        c.stroke_circle(bx + b_d * 0.5, by + b_d * 0.5, b_d * 0.5, 0.9, Rgba::hex(0xFFFFFF, (if b_hov { 0.50 } else { 0.22 }) * alpha));
        let has_ico = !inp.media.source_key.is_empty()
            && (c.media_source_icon_key == inp.media.source_key && c.media_source_icon_bmp.is_some()
                || c.app_icon_bitmaps.contains_key(&inp.media.source_key));
        if has_ico {
            let isz = (b_d - 5.0).max(9.0);
            c.draw_app_icon(&inp.media.source_key, bx + (b_d - isz) * 0.5, by + (b_d - isz) * 0.5, isz, alpha);
        } else {
            let ch = inp.media.source.chars().next().unwrap_or('M').to_ascii_uppercase().to_string();
            c.draw_text(&ch, &f.mono_10, bx, by, b_d, b_d, Rgba::hex(0xFFFFFF, 0.92 * alpha), align_center(), None);
        }
        if inp.media.session_count > 1 {
            hits.push(HitTarget { rect: b_r, action: UiAction::MediaCycleSession });
        }
    }

    let info_x = art_x + art_sz + 11.0;
    let info_w = (left_r.x + left_r.w - info_x - pad).max(80.0);
    let title_w = info_w;

    if inp.media.has_session {
        let title_h = 20.0;
        let sub_h = 15.0;
        let eq_row_h = 15.0;
        let total_info_h = title_h + 2.0 + sub_h + 10.0 + eq_row_h;
        let iy = art_y + ((art_sz - total_info_h) * 0.5).max(0.0);

        c.draw_text(&inp.media.title, &f.ui_13_semi, info_x, iy, title_w, title_h, Rgba::hex(0xFFFFFF, alpha), align_left(), f.ellipsis_ui_13.as_ref());

        // Source is already cleanly displayed in the top header row — keep artist subtitle crisp & untruncated!
        let sub_txt = if !inp.media.artist.is_empty() {
            inp.media.artist.clone()
        } else {
            inp.media.source.clone()
        };
        let sub_r = Rect::new(info_x, iy + title_h + 2.0, info_w, sub_h);
        c.draw_text(&sub_txt, &f.ui_11_reg, sub_r.x, sub_r.y, sub_r.w, sub_r.h, Rgba::hex(0xFFFFFF, 0.72 * alpha), align_left(), f.ellipsis_ui_11.as_ref());
        if inp.media.session_count > 1 {
            hits.push(HitTarget { rect: sub_r, action: UiAction::MediaCycleSession });
        }

        let eq_row_y = sub_r.y + sub_h + 10.0;
        let eq_cy = eq_row_y + eq_row_h * 0.5;
        let eq_bar_w = 2.4;
        let eq_gap = 2.0;
        let eq_max_h = 11.5;
        let eq_col = if inp.media.is_app_muted { pal.danger.with_alpha(0.55 * alpha) } else { hero_accent.fade(alpha) };
        let lvls = if inp.media.is_playing && !inp.media.is_app_muted {
            inp.audio.eq_bars
        } else {
            [0.24, 0.45, 0.30, 0.52, 0.28]
        };
        for (bi, &lv) in lvls.iter().take(4).enumerate() {
            let bh = (lv.clamp(0.14, 1.0) * eq_max_h).max(3.0);
            let bx_eq = info_x + bi as f32 * (eq_bar_w + eq_gap);
            c.fill_rr(bx_eq, eq_cy + eq_max_h * 0.5 - bh, eq_bar_w, bh, eq_bar_w * 0.5, eq_col);
        }
        let eq_total_w = 4.0 * eq_bar_w + 3.0 * eq_gap;
        let scrub_x = info_x + eq_total_w + 7.0;

        if inp.media.is_live_stream {
            let lw = 34.0;
            let bar_w = (info_x + info_w - scrub_x - lw - 6.0).max(20.0);
            c.fill_rr(scrub_x, eq_cy - 2.0, bar_w, 4.0, 2.0, pal.danger.with_alpha(0.65 * alpha));
            c.draw_text("LIVE", &f.mono_10, info_x + info_w - lw, eq_row_y, lw, eq_row_h, pal.danger.fade(alpha), align_right(), None);
        } else if inp.media.duration_secs > 1.0 {
            let pos = inp.media.live_position_secs();
            let dur = inp.media.duration_secs;
            let time_txt = format!("{} / {}", fmt_media_time(pos), fmt_media_time(dur));
            let tw_txt = (c.measure_text_width(&time_txt, &f.mono_10) + 4.0).clamp(48.0, 96.0);
            let bar_w = (info_x + info_w - scrub_x - tw_txt - 7.0).max(26.0);
            let seek_hit = Rect::new(scrub_x - 3.0, eq_row_y - 5.0, bar_w + 6.0, eq_row_h + 10.0);
            let seek_hov = inp.media.can_seek && (is_hovered(inp, seek_hit) || inp.dragging_seek_active);
            let bh = if seek_hov { 5.2 } else { 4.2 };
            let by_bar = eq_cy - bh * 0.5;
            let frac = inp.media.progress_fraction().clamp(0.0, 1.0);
            c.fill_rr(scrub_x, by_bar, bar_w, bh, bh * 0.5, Rgba::hex(0xFFFFFF, 0.16 * alpha));
            if frac > 0.004 {
                let fw = (bar_w * frac).clamp(bh.min(bar_w), bar_w);
                c.fill_rr(scrub_x, by_bar, fw, bh, bh * 0.5, hero_accent.fade(alpha));
            }
            if seek_hov {
                let kx = (scrub_x + bar_w * frac).clamp(scrub_x, scrub_x + bar_w);
                c.fill_circle(kx, eq_cy, 4.4, Rgba::hex(0xFFFFFF, 0.98 * alpha));
            }
            c.draw_text(&time_txt, &f.mono_10, info_x + info_w - tw_txt, eq_row_y, tw_txt, eq_row_h, if inp.dragging_seek_active { hero_accent } else { Rgba::hex(0xFFFFFF, 0.62) }.fade(alpha), align_right(), None);
            if inp.media.can_seek {
                hits.push(HitTarget { rect: seek_hit, action: UiAction::MediaSeekBar });
            }
        } else {
            let st_txt = if inp.media.is_playing { "Playing" } else { "Paused" };
            c.draw_text(st_txt, &f.mono_10, scrub_x, eq_row_y, (info_x + info_w - scrub_x).max(30.0), eq_row_h, Rgba::hex(0xFFFFFF, 0.58 * alpha), align_left(), None);
        }
    } else {
        let cy = art_y + art_sz * 0.5;
        c.draw_text("No Active Media", &f.ui_13_semi, info_x, cy - 16.0, title_w, 18.0, Rgba::hex(0xFFFFFF, 0.92 * alpha), align_left(), None);
        c.draw_text("Play Spotify, YouTube or media", &f.ui_11_reg, info_x, cy + 2.0, info_w, 16.0, Rgba::hex(0xFFFFFF, 0.56 * alpha), align_left(), f.ellipsis_ui_11.as_ref());
    }

    // Centered Tactile macOS Circular Transport Controls
    let tr_gap = 12.0;
    let tr_total = side_d + tr_gap + play_d + tr_gap + side_d;
    let tr_x = left_r.x + (left_r.w - tr_total) * 0.5;
    let prev_r = Rect::new(tr_x, side_y, side_d, side_d);
    let play_r = Rect::new(prev_r.x + side_d + tr_gap, play_y, play_d, play_d);
    let next_r = Rect::new(play_r.x + play_d + tr_gap, side_y, side_d, side_d);

    let prev_en = inp.media.has_session && (inp.media.can_prev || inp.media.is_fallback);
    let prev_hov = prev_en && is_hovered(inp, prev_r);
    let prev_a = (if prev_en { 1.0 } else { 0.36 }) * alpha;
    c.fill_circle(prev_r.x + side_d * 0.5, prev_r.y + side_d * 0.5, side_d * 0.5, Rgba::hex(0xFFFFFF, (if prev_hov { 0.20 } else { 0.10 }) * prev_a));
    if pal.border_level > 0 || prev_hov {
        c.stroke_circle(prev_r.x + side_d * 0.5, prev_r.y + side_d * 0.5, side_d * 0.5, 0.9, Rgba::hex(0xFFFFFF, (if prev_hov { 0.32 } else { 0.14 }) * prev_a));
    }
    draw_prev_icon(c, prev_r.x + side_d * 0.5, prev_r.y + side_d * 0.5, 0.90, Rgba::hex(0xFFFFFF, 0.90 * prev_a));
    if prev_en {
        hits.push(HitTarget { rect: prev_r, action: UiAction::MediaPrev });
    }

    let play_en = inp.media.has_session || inp.media.is_fallback;
    let play_hov = play_en && is_hovered(inp, play_r);
    let play_a = (if play_en { 1.0 } else { 0.45 }) * alpha;
    let play_cx = play_r.x + play_d * 0.5;
    let play_cy = play_r.y + play_d * 0.5;
    c.fill_circle(play_cx, play_cy + 1.8, play_d * 0.5, Rgba::hex(0x000000, 0.30 * play_a));
    let play_bg = if play_hov { hero_accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14) } else { hero_accent };
    c.fill_circle(play_cx, play_cy, play_d * 0.5, play_bg.fade(play_a));
    if inp.media.is_playing {
        draw_pause_icon(c, play_cx, play_cy, 1.02, hero_ink.fade(play_a));
    } else {
        draw_play_icon(c, play_cx + 1.2, play_cy, 1.02, hero_ink.fade(play_a));
    }
    hits.push(HitTarget { rect: play_r, action: UiAction::MediaPlayPause });

    let next_en = inp.media.has_session && (inp.media.can_next || inp.media.is_fallback);
    let next_hov = next_en && is_hovered(inp, next_r);
    let next_a = (if next_en { 1.0 } else { 0.36 }) * alpha;
    c.fill_circle(next_r.x + side_d * 0.5, next_r.y + side_d * 0.5, side_d * 0.5, Rgba::hex(0xFFFFFF, (if next_hov { 0.20 } else { 0.10 }) * next_a));
    if pal.border_level > 0 || next_hov {
        c.stroke_circle(next_r.x + side_d * 0.5, next_r.y + side_d * 0.5, side_d * 0.5, 0.9, Rgba::hex(0xFFFFFF, (if next_hov { 0.32 } else { 0.14 }) * next_a));
    }
    draw_next_icon(c, next_r.x + side_d * 0.5, next_r.y + side_d * 0.5, 0.90, Rgba::hex(0xFFFFFF, 0.90 * next_a));
    if next_en {
        hits.push(HitTarget { rect: next_r, action: UiAction::MediaNext });
    }

    if inp.media.has_session && inp.media.is_app_muted {
        let mr = Rect::new(left_r.x + pad, side_y + (side_d - 18.0) * 0.5, 48.0, 18.0);
        c.fill_rr(mr.x, mr.y, mr.w, mr.h, mr.h * 0.5, pal.danger.with_alpha(0.24 * alpha));
        c.stroke_rr(mr.x, mr.y, mr.w, mr.h, mr.h * 0.5, 0.9, pal.danger.with_alpha(0.60 * alpha));
        c.draw_text("MUTED", &f.mono_10, mr.x, mr.y, mr.w, mr.h, pal.danger.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: mr, action: UiAction::MediaUnmuteApp });
    }

    // =========================================================================
    // RIGHT COLUMN: BALANCED OUTPUT + CALIBRATED BOLDPILLSLIDER (+ LIVE APP MIXER ON SPACIOUS!)
    // =========================================================================
    let show_spacious_apps = m.is_spacious() && body.h >= 245.0;
    let (out_r, vol_r, apps_r_opt) = if show_spacious_apps {
        let out_h = 78.0;
        let vol_h = 88.0;
        let app_h = (body.h - out_h - vol_h - gap * 2.0).max(74.0);
        (
            Rect::new(right_x, body.y, right_w, out_h),
            Rect::new(right_x, body.y + out_h + gap, right_w, vol_h),
            Some(Rect::new(right_x, body.y + out_h + vol_h + gap * 2.0, right_w, app_h)),
        )
    } else {
        let out_h = ((body.h - gap) * 0.44).round().clamp(80.0, 102.0);
        let vol_h = (body.h - out_h - gap).max(94.0);
        (
            Rect::new(right_x, body.y, right_w, out_h),
            Rect::new(right_x, body.y + out_h + gap, right_w, vol_h),
            None,
        )
    };

    // 1. Top-Right Output Device Capsule (kills "4 devices · click" & dead glass air!)
    let out_hov = is_hovered(inp, out_r);
    draw_surface_card(
        c,
        pal,
        out_r,
        cr,
        out_hov,
        if out_hov { Some(hero_accent.with_alpha(0.50)) } else { None },
        alpha,
    );

    let opad = 11.0;
    let total_outs = inp.audio.outputs.len();
    let active_out_idx = inp.audio.outputs.iter().position(|o| o.is_default).unwrap_or(0);
    let out_name = inp.audio.short_active_output();
    let out_kind = inp.audio.active_output_kind();
    let is_headset = matches!(out_kind, "Headset" | "Bluetooth" | "Virtual");

    let ohdr_h = 13.0;
    let ohdr_y = out_r.y + 9.0;
    let led_col = if inp.audio.is_virtual_cable { pal.amber } else { pal.emerald };
    c.fill_circle(out_r.x + opad + 2.8, ohdr_y + ohdr_h * 0.5, 2.6, led_col.fade(alpha));
    c.draw_tracked_label("OUTPUT", &f.focus_label, out_r.x + opad + 9.5, ohdr_y, 56.0, ohdr_h, Rgba::hex(0xFFFFFF, 0.62 * alpha), align_left(), 0.85, None);
    if total_outs > 1 {
        let pip_cy = ohdr_y + ohdr_h * 0.5;
        if total_outs <= 6 {
            let dot_d = 3.0;
            let act_w = 9.5;
            let pip_gap = 3.2;
            let total_pw = act_w + (total_outs - 1) as f32 * (dot_d + pip_gap);
            let mut px = out_r.x + out_r.w - opad - total_pw;
            for i in 0..total_outs {
                if i == active_out_idx {
                    c.fill_rr(px, pip_cy - dot_d * 0.5, act_w, dot_d, dot_d * 0.5, hero_accent.fade(alpha));
                    px += act_w + pip_gap;
                } else {
                    c.fill_rr(px, pip_cy - dot_d * 0.5, dot_d, dot_d, dot_d * 0.5, Rgba::hex(0xFFFFFF, 0.28 * alpha));
                    px += dot_d + pip_gap;
                }
            }
        } else {
            let lbl = format!("{}/{}", active_out_idx + 1, total_outs);
            c.draw_text(&lbl, &f.mono_10, out_r.x + out_r.w - opad - 32.0, ohdr_y, 32.0, ohdr_h, Rgba::hex(0xFFFFFF, 0.68 * alpha), align_right(), None);
        }
    }

    let body_top = ohdr_y + ohdr_h + 5.0;
    let body_rem_h = (out_r.y + out_r.h - 9.0 - body_top).max(28.0);
    let badge_d = (body_rem_h * 0.68).clamp(26.0, 30.0).round();
    let badge_cx = out_r.x + opad + badge_d * 0.5;
    let badge_cy = body_top + body_rem_h * 0.5;
    c.fill_circle(
        badge_cx,
        badge_cy,
        badge_d * 0.5,
        if pal.is_chromatic_accent {
            pal.accent.with_alpha((if out_hov { 0.28 } else { 0.20 }) * alpha)
        } else {
            Rgba::hex(0xFFFFFF, (if out_hov { 0.22 } else { 0.13 }) * alpha)
        },
    );
    if pal.border_level > 0 || out_hov {
        c.stroke_circle(badge_cx, badge_cy, badge_d * 0.5, 0.9, Rgba::hex(0xFFFFFF, (if out_hov { 0.34 } else { 0.16 }) * alpha));
    }
    let dev_ico_col = if pal.is_chromatic_accent {
        pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.35)
    } else {
        Rgba::hex(0xFFFFFF, 0.96)
    }
    .fade(alpha);
    if is_headset {
        draw_headphones_icon(c, badge_cx, badge_cy, 0.90, dev_ico_col);
    } else {
        draw_speaker_icon(c, badge_cx, badge_cy, 0.78, false, 0.8, dev_ico_col);
    }

    let chev_w = if total_outs > 1 { 22.0 } else { 0.0 };
    if total_outs > 1 {
        let orb_d = 20.0;
        let ox = out_r.x + out_r.w - opad - orb_d * 0.5;
        c.fill_circle(ox, badge_cy, orb_d * 0.5, Rgba::hex(0xFFFFFF, (if out_hov { 0.18 } else { 0.08 }) * alpha));
        let cc = Rgba::hex(0xFFFFFF, (if out_hov { 0.96 } else { 0.56 }) * alpha);
        c.draw_line(ox - 2.4, badge_cy - 1.8, ox, badge_cy - 4.0, 1.25, cc);
        c.draw_line(ox, badge_cy - 4.0, ox + 2.4, badge_cy - 1.8, 1.25, cc);
        c.draw_line(ox - 2.4, badge_cy + 1.8, ox, badge_cy + 4.0, 1.25, cc);
        c.draw_line(ox, badge_cy + 4.0, ox + 2.4, badge_cy + 1.8, 1.25, cc);
    }

    let dt_x = out_r.x + opad + badge_d + 9.0;
    let dt_w = (out_r.x + out_r.w - opad - chev_w - dt_x).max(40.0);
    let dn_h = 17.0;
    let ds_h = 13.0;
    let dn_y = badge_cy - (dn_h + ds_h + 1.0) * 0.5;
    c.draw_text(&out_name, &f.ui_12, dt_x, dn_y, dt_w, dn_h, Rgba::hex(0xFFFFFF, alpha), align_left(), f.ellipsis_ui_12.as_ref());
    let out_sub = if total_outs > 1 {
        format!("{} · {} of {}", out_kind, active_out_idx + 1, total_outs)
    } else {
        format!("{} · Active", out_kind)
    };
    c.draw_text(&out_sub, &f.ui_10, dt_x, dn_y + dn_h + 1.0, dt_w, ds_h, Rgba::hex(0xFFFFFF, 0.58 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
    hits.push(HitTarget { rect: out_r, action: UiAction::AudioCycleOutput });

    // 2. Floating Mercury Glass Inset Volume Card (Approved Prototype #10: 30px smoked-glass well + 3px air-gap + floating luminous mercury pill!)
    draw_surface_card(
        c,
        pal,
        vol_r,
        cr,
        false,
        if inp.audio.muted { Some(pal.danger.with_alpha(0.42)) } else { None },
        alpha,
    );

    let vpad = 11.0;
    let vhdr_y = vol_r.y + 8.5;
    let mute_d = 22.0;
    let mute_r = Rect::new(vol_r.x + vol_r.w - vpad - mute_d, vhdr_y - 3.0, mute_d, mute_d);
    let mute_hov = is_hovered(inp, mute_r);

    // Header Left: quiet tracked VOLUME + tabular dB
    c.draw_tracked_label(
        "VOLUME",
        &f.focus_label,
        vol_r.x + vpad,
        vhdr_y,
        52.0,
        16.0,
        Rgba::hex(0xFFFFFF, 0.56 * alpha),
        align_left(),
        0.85,
        None,
    );
    let db_s = fmt_volume_db(inp.audio.volume, inp.audio.muted);
    let pct_box_w = if inp.audio.muted { 44.0 } else { 40.0 };
    let pct_x = mute_r.x - 7.0 - pct_box_w;
    let db_x = vol_r.x + vpad + 52.0;
    let db_w = (pct_x - db_x - 4.0).max(0.0);
    if db_w >= 34.0 {
        c.draw_text(
            &db_s,
            &f.mono_10,
            db_x,
            vhdr_y,
            db_w,
            16.0,
            Rgba::hex(0xFFFFFF, 0.38 * alpha),
            align_left(),
            None,
        );
    }

    // Header Right: crisp tabular percentage + dedicated circular frosted glass Mute Orb (zero overlap with slider!)
    let pct_txt = if inp.audio.muted {
        "Muted".to_string()
    } else {
        format!("{}%", (inp.audio.volume * 100.0).round() as i32)
    };
    c.draw_text(
        &pct_txt,
        &f.mono_12_semi,
        pct_x,
        vhdr_y - 1.0,
        pct_box_w,
        18.0,
        if inp.audio.muted {
            pal.danger
        } else {
            Rgba::hex(0xFFFFFF, 0.96)
        }
        .fade(alpha),
        align_right(),
        None,
    );

    c.fill_circle(
        mute_r.x + mute_d * 0.5,
        mute_r.y + mute_d * 0.5,
        mute_d * 0.5,
        if inp.audio.muted {
            pal.danger.with_alpha((if mute_hov { 0.30 } else { 0.22 }) * alpha)
        } else {
            Rgba::hex(0xFFFFFF, (if mute_hov { 0.20 } else { 0.10 }) * alpha)
        },
    );
    if pal.border_level > 0 || inp.audio.muted || mute_hov {
        c.stroke_circle(
            mute_r.x + mute_d * 0.5,
            mute_r.y + mute_d * 0.5,
            mute_d * 0.5,
            0.9,
            if inp.audio.muted {
                pal.danger.with_alpha(0.55 * alpha)
            } else {
                Rgba::hex(0xFFFFFF, (if mute_hov { 0.34 } else { 0.16 }) * alpha)
            },
        );
    }
    draw_speaker_icon(
        c,
        mute_r.x + mute_d * 0.5,
        mute_r.y + mute_d * 0.5,
        0.70,
        inp.audio.muted,
        inp.audio.volume,
        if inp.audio.muted {
            pal.danger
        } else {
            Rgba::hex(0xFFFFFF, 0.94)
        }
        .fade(alpha),
    );
    hits.push(HitTarget {
        rect: mute_r,
        action: UiAction::AudioToggleMute,
    });

    // Outer 30px Recessed Smoked-Glass Well + 3px Air-Gap Framing Floating Luminous Mercury Inner Pill!
    let well_x = vol_r.x + vpad;
    let well_w = (vol_r.w - vpad * 2.0).max(60.0);
    let show_footer = vol_r.h >= 94.0;
    let footer_h = if show_footer { 15.0 } else { 0.0 };
    let well_h = (if vol_r.h >= 84.0 { 30.0_f32 } else { 26.0_f32 })
        .min((vol_r.h - 34.0 - footer_h).max(24.0));
    let stage_top = vhdr_y + 20.0;
    let stage_bot = vol_r.y + vol_r.h - if show_footer { 22.0 } else { 9.0 };
    let well_y = (stage_top + ((stage_bot - stage_top - well_h) * 0.5).max(0.0)).round();
    let well_rad = well_h * 0.5;

    let inset = 3.0_f32;
    let in_x = well_x + inset;
    let in_y = well_y + inset;
    let in_w = (well_w - inset * 2.0).max(24.0);
    let in_h = (well_h - inset * 2.0).max(16.0);
    let in_rad = in_h * 0.5;

    // Pad by ±4px around inner mercury travel [in_x .. in_x + in_w] so main.rs:1925 strips back 1:1!
    let vol_hit_r = Rect::new(in_x - 4.0, well_y - 4.0, in_w + 8.0, well_h + 8.0);
    let vol_hov = is_hovered(inp, vol_hit_r) || inp.dragging_vol_active;
    let v_frac = if inp.audio.muted {
        0.0
    } else {
        inp.audio.volume.clamp(0.0, 1.0)
    };

    // Deep smoked-glass recessed trough fill
    c.fill_linear_rr(
        well_x,
        well_y,
        well_w,
        well_h,
        well_rad,
        false,
        &[
            (0.00, Rgba::hex(0x000000, 0.44 * alpha)),
            (0.55, Rgba::hex(0x050810, 0.35 * alpha)),
            (1.00, Rgba::hex(0x0F1522, 0.28 * alpha)),
        ],
    );
    // Subtle top inner depth crease & bottom glass catchlight on the outer well
    c.draw_fading_hline(
        well_x + well_rad * 0.6,
        well_y + 1.0,
        (well_w - well_rad * 1.2).max(8.0),
        1.0,
        Rgba::hex(0x000000, 0.32 * alpha),
    );
    c.draw_fading_hline(
        well_x + well_rad * 0.6,
        well_y + well_h + 0.5,
        (well_w - well_rad * 1.2).max(8.0),
        1.0,
        Rgba::hex(0xFFFFFF, 0.11 * alpha),
    );

    // Subtle live audio peak breath inside inner stage when audio is active
    if inp.audio.live_peak > 0.025 && !inp.audio.muted && in_w > 4.0 {
        let pk_w = (in_h + (in_w - in_h) * inp.audio.live_peak.clamp(0.0, 1.0)).min(in_w);
        let pk_col = if pal.is_chromatic_accent {
            pal.accent.with_alpha(0.14 * alpha)
        } else {
            Rgba::hex(0xFFFFFF, 0.08 * alpha)
        };
        c.fill_rr(in_x, in_y, pk_w, in_h, in_rad, pk_col);
    }

    if !inp.audio.muted && v_frac > 0.003 {
        // Floating Mercury Inner Pill: minimum width = in_h (perfect floating mercury sphere at 1%), scaling cleanly to 100%!
        let merc_w = (in_h + (in_w - in_h) * v_frac).min(in_w);
        let (f_left, f_right, glow_col) = if pal.is_chromatic_accent {
            (
                pal.accent.with_alpha((if inp.dragging_vol_active { 0.84 } else { 0.78 }) * alpha),
                pal.accent
                    .mix(Rgba::hex(0xFFFFFF, 1.0), if inp.dragging_vol_active { 0.20 } else { 0.14 })
                    .with_alpha(0.99 * alpha),
                pal.accent.with_alpha((if vol_hov { 0.22 } else { 0.13 }) * alpha),
            )
        } else {
            (
                Rgba::hex(0xE8EEF8, (if inp.dragging_vol_active { 0.92 } else { 0.86 }) * alpha),
                Rgba::hex(0xFFFFFF, 0.99 * alpha),
                Rgba::hex(0xFFFFFF, (if vol_hov { 0.18 } else { 0.10 }) * alpha),
            )
        };

        // Delicate floating optical aura inside the 3px air-gap
        c.fill_rr(
            in_x - 1.0,
            in_y - 1.0,
            merc_w + 2.0,
            in_h + 2.0,
            in_rad + 1.0,
            glow_col,
        );
        // Pure satin floating mercury capsule (NO washed-out orange gradient!)
        c.fill_linear_rr_horiz(in_x, in_y, merc_w, in_h, in_rad, &[(0.0, f_left), (1.0, f_right)]);

        // Liquid glass top specular meniscus & subtle bottom curve shadow
        if merc_w > in_rad * 1.3 {
            c.draw_fading_hline(
                in_x + in_rad * 0.55,
                in_y + 1.0,
                (merc_w - in_rad * 1.1).max(4.0),
                1.0,
                Rgba::hex(0xFFFFFF, 0.76 * alpha),
            );
            c.draw_fading_hline(
                in_x + in_rad * 0.55,
                in_y + in_h - 1.0,
                (merc_w - in_rad * 1.1).max(4.0),
                1.0,
                Rgba::hex(0x000000, 0.14 * alpha),
            );
        }

        // Signature micro tactile pearl dimple centered inside the right cap!
        let dimple_cx = in_x + merc_w - in_rad;
        let dimple_cy = in_y + in_h * 0.5;
        let dimple_r = if vol_hov { 2.6 } else { 2.3 };
        let dimple_col = if !pal.is_chromatic_accent || pal.accent.luminance() > 0.46 {
            Rgba::hex(0x0B0E14, (if vol_hov { 0.38 } else { 0.28 }) * alpha)
        } else {
            Rgba::hex(0xFFFFFF, (if vol_hov { 0.78 } else { 0.58 }) * alpha)
        };
        c.fill_circle(dimple_cx, dimple_cy, dimple_r, dimple_col);
    } else if inp.audio.muted {
        // Clean muted state inside the 3px air-gap with ghost volume memory marker
        c.fill_rr(in_x, in_y, in_w, in_h, in_rad, pal.danger.with_alpha(0.15 * alpha));
        if inp.audio.volume > 0.03 {
            let gx = in_x + in_w * inp.audio.volume.clamp(0.0, 1.0);
            c.fill_rr(
                (gx - 1.0).clamp(in_x + 3.0, in_x + in_w - 5.0),
                in_y + 4.0,
                2.0,
                (in_h - 8.0).max(6.0),
                1.0,
                Rgba::hex(0xFFFFFF, 0.38 * alpha),
            );
        }
    }

    // Outer smoked-glass well specular border
    c.stroke_rr(
        well_x,
        well_y,
        well_w,
        well_h,
        well_rad,
        0.95,
        if inp.audio.muted {
            pal.danger.with_alpha(0.46 * alpha)
        } else if inp.dragging_vol_active {
            Rgba::hex(0xFFFFFF, 0.36 * alpha)
        } else if vol_hov {
            Rgba::hex(0xFFFFFF, 0.26 * alpha)
        } else {
            Rgba::hex(0xFFFFFF, 0.15 * alpha)
        },
    );
    hits.push(HitTarget {
        rect: vol_hit_r,
        action: UiAction::AudioVolumeSlider,
    });

    // Clean quiet footer caption on Standard/Spacious cards (anchored harmoniously with zero visual clutter!)
    if show_footer {
        let fy = vol_r.y + vol_r.h - 19.0;
        let left_cap = if inp.audio.muted { "Audio Muted" } else { "Master Output" };
        c.draw_text(
            left_cap,
            &f.ui_10,
            well_x + 2.0,
            fy,
            (well_w * 0.58).max(60.0),
            13.0,
            Rgba::hex(0xFFFFFF, 0.38 * alpha),
            align_left(),
            None,
        );
        let right_cap = if inp.audio.muted {
            format!("Saved {}%", (inp.audio.volume * 100.0).round() as i32)
        } else {
            out_kind.to_string()
        };
        c.draw_text(
            &right_cap,
            &f.ui_10,
            well_x + well_w - 76.0,
            fy,
            74.0,
            13.0,
            Rgba::hex(0xFFFFFF, 0.34 * alpha),
            align_right(),
            None,
        );
    }

    // 3. Spacious 3rd Glass Module: Live Top-2 App Mini-Mixer!
    if let Some(apps_r) = apps_r_opt {
        draw_surface_card(c, pal, apps_r, cr, false, None, alpha);
        draw_spacious_quick_mix_panel(c, inp, f, m, apps_r, 2, alpha, hits);
    }
}

fn draw_media_now_playing(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    hero: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let pad = (11.0 * m.s).round();
    let max_art_h = (hero.h - pad * 2.0).max(76.0);

    let aspect = if inp.media.has_session {
        inp.media.art_aspect.clamp(0.66, 1.82)
    } else {
        1.0
    };
    let (art_w, art_h) = if aspect >= 1.25 {
        let max_w = (hero.w * 0.405).max(134.0 * m.s);
        let ah = (max_art_h * 0.94).min(max_w / aspect);
        let aw = (ah * aspect).min(max_w);
        (aw.round(), ah.round())
    } else {
        let max_aw = (hero.w * 0.34).max(24.0);
        let ah = max_art_h.min(max_aw);
        let aw = (ah * aspect).clamp((56.0 * m.s).min(max_aw), max_aw);
        (aw.round(), ah.round())
    };

    let art_x = hero.x + pad;
    let art_y = hero.y + (hero.h - art_h) * 0.5;
    let art_r = m.art_r();

    if !inp.media.has_session || !c.draw_rounded_art_rect(art_x, art_y, art_w, art_h, art_r, alpha) {
        c.fill_rr(art_x, art_y, art_w, art_h, art_r, pal.bg_pill_inactive.fade(alpha));
        let ico_sz = (art_h * 0.46).clamp(28.0, 44.0).round();
        if !inp.media.has_session
            || !c.draw_app_icon(
                &inp.media.source_key,
                art_x + (art_w - ico_sz) * 0.5,
                art_y + (art_h - ico_sz) * 0.5,
                ico_sz,
                alpha,
            )
        {
            let acx = art_x + art_w * 0.5;
            let acy = art_y + art_h * 0.5;
            let mr = art_h.min(art_w);
            c.stroke_circle(acx, acy, mr * 0.34, 1.0, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            c.stroke_circle(acx, acy, mr * 0.24, 1.0, Rgba::hex(0xFFFFFF, 0.06 * alpha));
            draw_tab_icon(c, TabId::Media, acx, acy, 1.25, pal.text_secondary.fade(alpha));
        }
    }
    let art_border = if pal.is_chromatic_accent {
        pal.accent.with_alpha(0.42 * alpha)
    } else if let Some((tr, tg, tb)) = inp.media.art_tint {
        Rgba::new(tr, tg, tb, 0.48 * alpha)
    } else {
        pal.border_card.fade(alpha)
    };
    if inp.media.has_session && pal.border_level > 0 {
        c.stroke_rr(art_x, art_y, art_w, art_h, art_r, 1.0, art_border);
    }

    let info_x = art_x + art_w + (13.0 * m.s).round();
    let info_w = (hero.x + hero.w - info_x - pad).max(120.0);

    let app_cnt = inp.audio.sessions.iter().filter(|s| !s.is_system).count();
    let mixer_lbl = if m.is_compact() {
        if app_cnt > 0 { format!("{}", app_cnt) } else { String::new() }
    } else if app_cnt > 0 {
        format!("Mixer · {}", app_cnt)
    } else {
        "Mixer".to_string()
    };
    let mix_h = 21.0;
    let mix_ico_pad = 15.0;
    let mix_w = if mixer_lbl.is_empty() {
        24.0
    } else {
        (c.measure_text_width(&mixer_lbl, &f.ui_10) + mix_ico_pad + 14.0).clamp(36.0, 108.0)
    };
    let mix_r = Rect::new(hero.x + hero.w - pad - mix_w, hero.y + pad - 1.0, mix_w, mix_h);
    let mix_hov = is_hovered(inp, mix_r);
    let mix_rad = m.ctl_r(mix_h);
    c.fill_rr(
        mix_r.x,
        mix_r.y,
        mix_r.w,
        mix_r.h,
        mix_rad,
        if mix_hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
    );
    if pal.border_level > 0 || mix_hov {
        c.stroke_rr(
            mix_r.x,
            mix_r.y,
            mix_r.w,
            mix_r.h,
            mix_rad,
            1.0,
            if mix_hov {
                pal.accent_border.with_alpha(0.55 * alpha)
            } else {
                pal.border_card.with_alpha(pal.border_card.a * alpha)
            },
        );
    }
    let mix_fg = if mix_hov { pal.text_primary } else { pal.text_secondary };
    draw_mixer_sliders_icon(
        c,
        if mixer_lbl.is_empty() { mix_r.x + mix_r.w * 0.5 } else { mix_r.x + 10.5 },
        mix_r.y + mix_r.h * 0.5,
        0.85,
        if mix_hov { pal.accent } else { mix_fg }.fade(alpha),
    );
    if !mixer_lbl.is_empty() {
        c.draw_text(
            &mixer_lbl,
            &f.ui_10,
            mix_r.x + mix_ico_pad + 3.0,
            mix_r.y,
            mix_r.w - mix_ico_pad - 8.0,
            mix_r.h,
            mix_fg.fade(alpha),
            align_left(),
            None,
        );
    }
    hits.push(HitTarget {
        rect: mix_r,
        action: UiAction::MediaToggleMixer,
    });

    if inp.media.has_session {
        let src_label = if inp.media.session_count > 1 {
            format!("{} ({}/{})", inp.media.source, inp.media.session_index + 1, inp.media.session_count)
        } else {
            inp.media.source.clone()
        };
        let has_src_icon = !inp.media.source_key.is_empty()
            && (c.media_source_icon_key == inp.media.source_key && c.media_source_icon_bmp.is_some()
                || c.app_icon_bitmaps.contains_key(&inp.media.source_key));
        let src_ico_sz = (13.0 * m.s).clamp(12.0, 16.0).round();
        let src_ico_extra = if has_src_icon { src_ico_sz + 5.0 } else { 0.0 };
        let switch_ico_extra = if inp.media.session_count > 1 { 13.0 * m.s } else { 0.0 };
        let eq_total_w = 27.0 * m.s;
        let live_badge_w = if inp.media.is_live_stream { 46.0 * m.s } else { 0.0 };
        let muted_badge_w = if inp.media.is_app_muted { 50.0 * m.s } else { 0.0 };
        let max_src_w = (mix_r.x - info_x - eq_total_w - live_badge_w - muted_badge_w - 14.0).max(58.0);
        let src_w = (c.measure_text_width(&src_label, &f.ui_10) + 14.0 + src_ico_extra + switch_ico_extra)
            .clamp(52.0, max_src_w);
        let src_r = Rect::new(info_x, hero.y + pad - 1.0, src_w, mix_h);
        let src_hov = is_hovered(inp, src_r);
        c.fill_rr(
            src_r.x,
            src_r.y,
            src_r.w,
            src_r.h,
            mix_h * 0.5,
            if src_hov && inp.media.session_count > 1 {
                pal.accent.with_alpha(0.24 * alpha)
            } else {
                pal.accent_soft.fade(alpha)
            },
        );
        if inp.media.is_pinned {
            c.stroke_rr(src_r.x, src_r.y, src_r.w, src_r.h, mix_h * 0.5, 1.0, pal.accent.with_alpha(0.75 * alpha));
        }
        let mut cursor_x = src_r.x + 6.0;
        if has_src_icon {
            c.draw_app_icon(
                &inp.media.source_key,
                cursor_x,
                src_r.y + (src_r.h - src_ico_sz) * 0.5,
                src_ico_sz,
                alpha,
            );
            cursor_x += src_ico_sz + 5.0;
        }
        let text_avail = (src_r.x + src_r.w - cursor_x - switch_ico_extra - 5.0).max(16.0);
        c.draw_text(
            &src_label,
            &f.ui_10,
            cursor_x,
            src_r.y,
            text_avail,
            src_r.h,
            pal.accent.fade(alpha),
            align_left(),
            f.ellipsis_ui_10.as_ref(),
        );
        if inp.media.session_count > 1 {
            draw_swap_icon(
                c,
                src_r.x + src_r.w - 9.0 * m.s,
                src_r.y + src_r.h * 0.5,
                m.s * 0.72,
                pal.accent.fade(alpha),
            );
            hits.push(HitTarget {
                rect: src_r,
                action: UiAction::MediaCycleSession,
            });
        } else if inp.media.is_pinned {
            hits.push(HitTarget {
                rect: src_r,
                action: UiAction::MediaTogglePin,
            });
        }

        let mut badge_x = src_r.x + src_r.w + 5.0;
        if inp.media.is_live_stream {
            let lr = Rect::new(badge_x, src_r.y, 42.0 * m.s, mix_h);
            c.fill_rr(lr.x, lr.y, lr.w, lr.h, mix_h * 0.5, pal.danger.with_alpha(0.20 * alpha));
            c.fill_circle(lr.x + 8.0 * m.s, lr.y + lr.h * 0.5, 2.7, pal.danger.fade(alpha));
            c.draw_text("LIVE", &f.mono_10, lr.x + 13.0 * m.s, lr.y, lr.w - 15.0 * m.s, lr.h, pal.danger.fade(alpha), align_left(), None);
            badge_x += lr.w + 5.0;
        }
        if inp.media.is_app_muted {
            let mr = Rect::new(badge_x, src_r.y, 46.0 * m.s, mix_h);
            c.fill_rr(mr.x, mr.y, mr.w, mr.h, mix_h * 0.5, pal.danger.with_alpha(0.24 * alpha));
            c.stroke_rr(mr.x, mr.y, mr.w, mr.h, mix_h * 0.5, 1.0, pal.danger.with_alpha(0.60 * alpha));
            c.draw_text("MUTED", &f.mono_10, mr.x + 2.0, mr.y, mr.w - 4.0, mr.h, pal.danger.fade(alpha), align_center(), None);
            hits.push(HitTarget { rect: mr, action: UiAction::MediaUnmuteApp });
        }

        let eq_x = mix_r.x - eq_total_w - 6.0;
        let eq_col = if inp.media.is_app_muted {
            pal.danger.with_alpha(0.45 * alpha)
        } else if pal.is_chromatic_accent {
            pal.accent.fade(alpha)
        } else {
            inp.media
                .art_tint
                .map(|(r, g, b)| {
                    if pal.is_light {
                        Rgba::new(r.min(0.55), g.min(0.55), b.min(0.55), alpha)
                    } else {
                        Rgba::new(r.max(0.45), g.max(0.45), b.max(0.45), alpha)
                    }
                })
                .unwrap_or_else(|| pal.accent.fade(alpha))
        };
        let max_bh = (14.0 * m.s).clamp(12.0, 17.0);
        let lvls = if inp.media.is_playing && !inp.media.is_app_muted {
            inp.audio.eq_bars
        } else {
            [0.08; 5]
        };
        draw_theme_eq_bars(
            c,
            pal,
            eq_x,
            hero.y + pad + mix_h * 0.5 - 1.0,
            2.5 * m.s.min(1.08),
            4.8 * m.s,
            max_bh,
            &lvls,
            eq_col,
        );

        let play_h = (28.0 * m.s).round();
        let play_w = (44.0 * m.s).round();
        let side_h = (24.0 * m.s).round();
        let side_w = (32.0 * m.s).round();
        let play_y = hero.y + hero.h - pad - play_h + 2.0;
        let side_y = play_y + (play_h - side_h) * 0.5;

        let bar_row_h = (15.0 * m.s).round();
        let bar_row_y = play_y - bar_row_h - (7.0 * m.s).round();

        let text_top = hero.y + pad + mix_h + (5.0 * m.s).round();
        let text_zone_h = (bar_row_y - text_top - 4.0).max(24.0);
        if inp.media.artist.is_empty() {
            c.draw_text_wrapped(
                &inp.media.title,
                &f.ui_13_semi,
                info_x,
                text_top,
                info_w,
                text_zone_h,
                pal.text_primary.fade(alpha),
                align_left(),
                true,
                f.ellipsis_ui_13.as_ref(),
            );
        } else {
            let title_h = (21.0 * m.s).round();
            let artist_h = (16.0 * m.s).round();
            let block_y = text_top + ((text_zone_h - (title_h + artist_h + 1.0)) * 0.45).max(0.0);
            c.draw_text(
                &inp.media.title,
                &f.ui_14_bold,
                info_x,
                block_y,
                info_w,
                title_h,
                pal.text_primary.fade(alpha),
                align_left(),
                f.ellipsis_ui_14.as_ref(),
            );
            c.draw_text(
                &inp.media.artist,
                &f.ui_11_reg,
                info_x,
                block_y + title_h + 1.0,
                info_w,
                artist_h,
                pal.text_secondary.fade(alpha),
                align_left(),
                f.ellipsis_ui_11.as_ref(),
            );
        }

        if inp.media.is_live_stream {
            let bar_h = (4.0 * m.s).clamp(3.6, 5.0);
            let bar_y = bar_row_y + (bar_row_h - bar_h) * 0.5;
            let live_label = "LIVE STREAM";
            let live_w = (c.measure_text_width(live_label, &f.mono_10) + 6.0).max(68.0 * m.s);
            let live_bar_w = (info_w - live_w - 8.0).max(24.0);
            c.fill_rr(info_x, bar_y, live_bar_w, bar_h, bar_h * 0.5, pal.danger.with_alpha(0.55 * alpha));
            c.draw_text(
                live_label,
                &f.mono_10,
                info_x + info_w - live_w,
                bar_row_y,
                live_w,
                bar_row_h,
                pal.danger.fade(alpha),
                align_right(),
                None,
            );
        } else if inp.media.duration_secs > 1.0 {
            let pos = inp.media.live_position_secs();
            let dur = inp.media.duration_secs;
            let pos_str = fmt_media_time(pos);
            let dur_str = if (inp.media.playback_rate - 1.0).abs() > 0.05 {
                format!("{} · {:.2}×", fmt_media_time(dur), inp.media.playback_rate)
            } else {
                fmt_media_time(dur)
            };
            let left_w = if dur >= 3600.0 { (46.0 * m.s).round() } else { (34.0 * m.s).round() };
            let right_w = (c.measure_text_width(&dur_str, &f.mono_10) + 4.0).max(left_w);

            let bar_x = info_x + left_w + 6.0;
            let bar_w = (info_w - left_w - right_w - 12.0).max(36.0);
            let seek_hit_r = Rect::new(bar_x - 4.0, bar_row_y - 5.0, bar_w + 8.0, bar_row_h + 10.0);
            let seek_hov = inp.media.can_seek && (is_hovered(inp, seek_hit_r) || inp.dragging_seek_active);
            let bar_h = ((if seek_hov { 5.4 } else { 4.6 }) * m.s).clamp(4.0, 6.4);

            c.draw_text(
                &pos_str,
                &f.mono_10,
                info_x,
                bar_row_y,
                left_w,
                bar_row_h,
                if inp.dragging_seek_active { pal.accent } else { pal.text_secondary }.fade(alpha),
                align_left(),
                None,
            );
            c.draw_text(&dur_str, &f.mono_10, bar_x + bar_w + 6.0, bar_row_y, right_w, bar_row_h, pal.text_muted.fade(alpha), align_right(), None);

            let frac = inp.media.progress_fraction();
            draw_theme_slider(
                c,
                pal,
                bar_x,
                bar_row_y + bar_row_h * 0.5,
                bar_w,
                bar_h,
                frac,
                None,
                pal.accent,
                inp.media.can_seek && seek_hov,
                seek_hov,
                inp.dragging_seek_active,
                m.s * 0.85,
                alpha,
            );
            if inp.media.can_seek {
                hits.push(HitTarget {
                    rect: seek_hit_r,
                    action: UiAction::MediaSeekBar,
                });
            }
        }

        let prev_r = Rect::new(info_x, side_y, side_w, side_h);
        let play_r = Rect::new(prev_r.x + side_w + (8.0 * m.s).round(), play_y, play_w, play_h);
        let next_r = Rect::new(play_r.x + play_w + (8.0 * m.s).round(), side_y, side_w, side_h);

        let prev_en = inp.media.can_prev || inp.media.is_fallback;
        let prev_a = if prev_en { 1.0 } else { 0.34 } * alpha;
        let prev_hov = prev_en && is_hovered(inp, prev_r);
        let side_rad = m.ctl_r(side_h);
        draw_theme_transport_btn(c, pal, prev_r, side_rad, prev_hov, prev_a);
        draw_prev_icon(c, prev_r.x + prev_r.w * 0.5, prev_r.y + prev_r.h * 0.5, m.s * 0.90, pal.text_primary.fade(prev_a));
        if prev_en {
            hits.push(HitTarget { rect: prev_r, action: UiAction::MediaPrev });
        }

        let play_hov = is_hovered(inp, play_r);
        let play_rad = m.ctl_r(play_h);
        let play_fg = draw_active_pill(c, pal, play_r, play_rad, alpha);
        if play_hov {
            c.fill_rr(
                play_r.x,
                play_r.y,
                play_r.w,
                play_r.h,
                play_rad,
                Rgba::hex(0xFFFFFF, 0.10 * alpha),
            );
        }
        if inp.media.is_playing {
            draw_pause_icon(c, play_r.x + play_r.w * 0.5, play_r.y + play_r.h * 0.5, m.s, play_fg.fade(alpha));
        } else {
            draw_play_icon(c, play_r.x + play_r.w * 0.5 + 1.0, play_r.y + play_r.h * 0.5, m.s, play_fg.fade(alpha));
        }
        hits.push(HitTarget { rect: play_r, action: UiAction::MediaPlayPause });

        let next_en = inp.media.can_next || inp.media.is_fallback;
        let next_a = if next_en { 1.0 } else { 0.34 } * alpha;
        let next_hov = next_en && is_hovered(inp, next_r);
        draw_theme_transport_btn(c, pal, next_r, side_rad, next_hov, next_a);
        draw_next_icon(c, next_r.x + next_r.w * 0.5, next_r.y + next_r.h * 0.5, m.s * 0.90, pal.text_primary.fade(next_a));
        if next_en {
            hits.push(HitTarget { rect: next_r, action: UiAction::MediaNext });
        }

        let st_txt = if inp.media.is_pinned {
            "Pinned · Auto"
        } else if inp.media.is_app_muted {
            "App Muted"
        } else if inp.media.is_playing && inp.media.is_audible {
            if inp.media.is_video { "Watching" } else { "Playing" }
        } else if inp.media.is_playing {
            "Buffering"
        } else {
            "Paused"
        };
        let st_col = if inp.media.is_app_muted {
            pal.danger
        } else if inp.media.is_pinned || inp.media.is_playing {
            pal.accent
        } else {
            pal.text_muted
        };
        if !m.is_compact() {
            let st_r = Rect::new(hero.x + hero.w - pad - 82.0 * m.s, side_y, 82.0 * m.s, side_h);
            c.draw_text(st_txt, &f.ui_10, st_r.x, st_r.y, st_r.w, st_r.h, st_col.fade(alpha), align_right(), None);
            if inp.media.is_pinned {
                hits.push(HitTarget { rect: st_r, action: UiAction::MediaTogglePin });
            }
        }
    } else {
        let cy = hero.y + hero.h * 0.5;
        c.draw_text(
            "No Active Media",
            &f.ui_14_bold,
            info_x,
            cy - 24.0 * m.s,
            info_w,
            22.0 * m.s,
            pal.text_primary.fade(alpha),
            align_left(),
            None,
        );
        c.draw_text_wrapped(
            "Play video or music in Brave, YouTube, Spotify, RustyStreams, VLC, or mpv — or open Mixer for per-app audio.",
            &f.ui_11_reg,
            info_x,
            cy,
            info_w,
            40.0 * m.s,
            pal.text_muted.fade(alpha),
            align_left(),
            false,
            f.ellipsis_ui_11.as_ref(),
        );
    }
}

/// Studio Per-App WASAPI Audio Mixer inside the Media card: real native app logos, live peak meters, independent volume & mute!
fn draw_media_per_app_mixer(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    hero: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let pad = (10.0 * m.s).round();
    let top_h = (22.0 * m.s).round();
    let vis_rows = mixer_visible_rows(inp.cfg.scale);

    // Header: crisp sliders icon + tracked title + optional scroll range
    draw_mixer_sliders_icon(
        c,
        hero.x + pad + 6.0,
        hero.y + pad - 2.0 + top_h * 0.5,
        m.s * 0.9,
        pal.accent.fade(alpha),
    );
    let total_sessions = inp.audio.sessions.len();
    let title_str = if total_sessions > vis_rows {
        let s0 = inp.mixer_scroll.min(total_sessions.saturating_sub(vis_rows)) + 1;
        let s1 = (s0 + vis_rows - 1).min(total_sessions);
        format!("PER-APP MIXER · {}-{} OF {}", s0, s1, total_sessions)
    } else if m.is_compact() {
        format!("APP MIXER · {}", total_sessions)
    } else {
        format!("PER-APP MIXER · {}", total_sessions)
    };
    c.draw_tracked_label(
        &title_str,
        &f.mono_10,
        hero.x + pad + (18.0 * m.s).round(),
        hero.y + pad - 2.0,
        hero.w * 0.62,
        top_h,
        pal.accent.fade(alpha),
        align_left(),
        0.45,
        f.ellipsis_mono_10.as_ref(),
    );

    // 1-click return to Now Playing (with perfectly centered vector back-arrow + "Media")
    let back_w = (72.0 * m.s).round();
    let back_r = Rect::new(hero.x + hero.w - pad - back_w, hero.y + pad - 2.0, back_w, top_h);
    let back_hov = is_hovered(inp, back_r);
    let btn_rad = m.ctl_r(top_h);
    let back_fg = draw_active_pill(c, pal, back_r, btn_rad, alpha);
    if back_hov {
        c.fill_rr(back_r.x, back_r.y, back_r.w, back_r.h, btn_rad, Rgba::hex(0xFFFFFF, 0.09 * alpha));
    }
    let lbl_w = c.measure_text_width("Media", &f.ui_11);
    let grp_w = 11.0 * m.s + 4.0 + lbl_w;
    let grp_x = back_r.x + (back_r.w - grp_w) * 0.5;
    draw_back_arrow_icon(
        c,
        grp_x + 4.5 * m.s,
        back_r.y + back_r.h * 0.5,
        m.s * 0.85,
        back_fg.fade(alpha),
    );
    c.draw_text(
        "Media",
        &f.ui_11,
        grp_x + 11.0 * m.s + 4.0,
        back_r.y,
        lbl_w + 4.0,
        back_r.h,
        back_fg.fade(alpha),
        align_left(),
        None,
    );
    hits.push(HitTarget {
        rect: back_r,
        action: UiAction::MediaToggleMixer,
    });

    if inp.media.has_session {
        let pp_w = (26.0 * m.s).round();
        let pp_r = Rect::new(back_r.x - pp_w - 6.0, hero.y + pad - 2.0, pp_w, top_h);
        let pp_hov = is_hovered(inp, pp_r);
        let pp_bg = match pal.material {
            ThemeMaterial::LiquidGlass => Rgba::hex(0xFFFFFF, if pp_hov { 0.16 } else { 0.08 }),
            ThemeMaterial::GraphiteConsole => Rgba::hex(0xFFFFFF, if pp_hov { 0.12 } else { 0.05 }),
            ThemeMaterial::ObsidianBento => if pp_hov { pal.bg_card_hover } else { pal.bg_pill_inactive },
        };
        c.fill_rr(pp_r.x, pp_r.y, pp_r.w, pp_r.h, btn_rad, pp_bg.fade(alpha));
        if pp_hov || pal.border_level > 0 {
            c.stroke_rr(
                pp_r.x,
                pp_r.y,
                pp_r.w,
                pp_r.h,
                btn_rad,
                1.0,
                if pp_hov {
                    pal.accent_border.with_alpha(0.55 * alpha)
                } else {
                    pal.border_card.with_alpha(pal.border_card.a * alpha)
                },
            );
        }
        let pp_col = if pp_hov { pal.text_primary } else { pal.text_secondary }.fade(alpha);
        if inp.media.is_playing {
            draw_pause_icon(c, pp_r.x + pp_r.w * 0.5, pp_r.y + pp_r.h * 0.5, m.s * 0.70, pp_col);
        } else {
            draw_play_icon(c, pp_r.x + pp_r.w * 0.5 + 1.0, pp_r.y + pp_r.h * 0.5, m.s * 0.70, pp_col);
        }
        hits.push(HitTarget {
            rect: pp_r,
            action: UiAction::MediaPlayPause,
        });
    }

    let list_y = hero.y + pad + top_h + (6.0 * m.s).round();
    let list_h = (hero.y + hero.h - list_y - pad + 2.0).max(60.0);

    if inp.audio.sessions.is_empty() {
        c.draw_text(
            "No active audio apps yet — play audio in any browser, player, or game.",
            &f.ui_11,
            hero.x + pad,
            list_y,
            hero.w - pad * 2.0,
            list_h,
            pal.text_muted.fade(alpha),
            align_center(),
            None,
        );
        return;
    }

    let has_scroll = total_sessions > vis_rows;
    let rail_reserve = if has_scroll { 8.0 } else { 0.0 };
    let row_gap = (5.0 * m.s).round();
    let actual_rows = total_sessions.min(vis_rows).max(1);
    let max_rh = (if m.is_spacious() { 38.0 } else { 35.0 } * m.s).round();
    let row_h = ((list_h - row_gap * (actual_rows as f32 - 1.0)) / actual_rows as f32).min(max_rh);
    let total_used = row_h * actual_rows as f32 + row_gap * (actual_rows as f32 - 1.0);
    let start_y = list_y + ((list_h - total_used) * 0.5).max(0.0);

    let start_idx = inp.mixer_scroll.min(total_sessions.saturating_sub(vis_rows));
    let row_r = m.nested_r(m.cr, 3.0);

    for slot in 0..actual_rows {
        let idx = start_idx + slot;
        let Some(sess) = inp.audio.sessions.get(idx) else {
            break;
        };
        let r = Rect::new(
            hero.x + pad,
            start_y + slot as f32 * (row_h + row_gap),
            hero.w - pad * 2.0 - rail_reserve,
            row_h,
        );
        let hov = is_hovered(inp, r);

        match pal.material {
            ThemeMaterial::GraphiteConsole => {
                c.fill_linear_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    row_r,
                    false,
                    &[
                        (0.0, Rgba::hex(if hov { 0x12151C } else { 0x0A0C10 }, 0.94 * alpha)),
                        (1.0, Rgba::hex(if hov { 0x171B24 } else { 0x101319 }, 0.94 * alpha)),
                    ],
                );
            }
            ThemeMaterial::LiquidGlass => {
                c.fill_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    row_r,
                    Rgba::hex(0xFFFFFF, (if hov { 0.11 } else { 0.055 }) * alpha),
                );
                if row_r < r.w * 0.4 {
                    c.draw_fading_hline(r.x + row_r, r.y + 0.5, (r.w - row_r * 2.0).max(8.0), 1.0, Rgba::hex(0xFFFFFF, 0.14 * alpha));
                }
            }
            ThemeMaterial::ObsidianBento => {
                let bg = if hov { pal.bg_card_hover } else { Rgba::hex(0x0B0C0F, 0.96) };
                c.fill_rr(r.x, r.y, r.w, r.h, row_r, bg.with_alpha(bg.a * alpha));
            }
        }
        if sess.muted || hov || pal.border_level > 0 {
            c.stroke_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                row_r,
                1.0,
                if sess.muted {
                    pal.danger.with_alpha(0.36 * alpha)
                } else if hov {
                    pal.accent_border.with_alpha(0.42 * alpha)
                } else {
                    pal.border_card.with_alpha(0.65 * alpha)
                },
            );
        }

        // REAL NATIVE APP LOGO (48x48 extracted from executable / WASAPI icon path)!
        let plate_sz = (row_h - 6.0).clamp(22.0, 28.0);
        let bx = r.x + 6.0;
        let by = r.y + (r.h - plate_sz) * 0.5;
        let ico_sz = (plate_sz - 4.0).clamp(18.0, 24.0);
        let ix = bx + (plate_sz - ico_sz) * 0.5;
        let iy = by + (plate_sz - ico_sz) * 0.5;
        let plate_r = m.nested_r(row_r, 2.0).min(plate_sz * 0.34);

        c.fill_rr(bx, by, plate_sz, plate_sz, plate_r, pal.plate_bg.fade(alpha));

        let drew_real_icon = if sess.is_system {
            draw_system_wave_icon(
                c,
                bx + plate_sz * 0.5,
                by + plate_sz * 0.5,
                m.s * 0.92,
                if sess.muted { pal.text_muted } else { pal.accent }.fade(alpha),
            );
            true
        } else {
            c.draw_app_icon(
                &sess.key,
                ix,
                iy,
                ico_sz,
                if sess.muted { 0.42 } else { 1.0 } * alpha,
            )
        };

        if !drew_real_icon {
            let bcol = Rgba::hex(sess.badge_hex, 1.0);
            c.fill_rr(bx, by, plate_sz, plate_sz, plate_r, bcol.with_alpha(0.20 * alpha));
            c.draw_text(
                &sess.monogram,
                &f.mono_10,
                bx,
                by,
                plate_sz,
                plate_sz,
                bcol.fade(alpha),
                align_center(),
                None,
            );
        }

        // Live emerald activity beacon on bottom-right of app logo when actively outputting sound
        if sess.active && !sess.muted && !inp.audio.muted {
            c.fill_circle(bx + plate_sz - 1.5, by + plate_sz - 1.5, 3.5, pal.bg_card.fade(alpha));
            c.fill_circle(bx + plate_sz - 1.5, by + plate_sz - 1.5, 2.3, pal.emerald.fade(alpha));
        }

        // App name
        let name_x = bx + plate_sz + (8.0 * m.s).round();
        let name_w = (r.w * if m.is_spacious() { 0.27 } else { 0.25 }).clamp(74.0, 148.0);
        c.draw_text(
            &sess.name,
            &f.ui_12,
            name_x,
            r.y,
            name_w,
            r.h,
            if sess.muted { pal.text_muted } else { pal.text_primary }.fade(alpha),
            align_left(),
            f.ellipsis_ui_12.as_ref(),
        );

        // Per-App Mute Button
        let mbtn_sz = (row_h - 6.0).clamp(20.0, 26.0);
        let mbtn_r = Rect::new(
            name_x + name_w + 4.0,
            r.y + (r.h - mbtn_sz) * 0.5,
            mbtn_sz,
            mbtn_sz,
        );
        let mbtn_hov = is_hovered(inp, mbtn_r);
        let mbtn_rad = m.ctl_r(mbtn_sz).min(mbtn_sz * 0.5);
        if sess.muted {
            c.fill_rr(mbtn_r.x, mbtn_r.y, mbtn_r.w, mbtn_r.h, mbtn_rad, pal.danger.with_alpha(0.22 * alpha));
        } else if mbtn_hov {
            c.fill_rr(mbtn_r.x, mbtn_r.y, mbtn_r.w, mbtn_r.h, mbtn_rad, Rgba::hex(0xFFFFFF, 0.10 * alpha));
        }
        draw_speaker_icon(
            c,
            mbtn_r.x + mbtn_r.w * 0.5,
            mbtn_r.y + mbtn_r.h * 0.5,
            m.s * 0.78,
            sess.muted,
            sess.volume,
            if sess.muted {
                pal.danger
            } else if mbtn_hov {
                pal.text_primary
            } else {
                pal.text_secondary
            }
            .fade(alpha),
        );
        hits.push(HitTarget {
            rect: mbtn_r,
            action: UiAction::AudioAppToggleMute(idx),
        });

        // Per-App Draggable Volume Slider + live 30Hz peak shimmer!
        let pct_w = (38.0 * m.s).round();
        let sl_x = mbtn_r.x + mbtn_r.w + (8.0 * m.s).round();
        let sl_w = (r.x + r.w - pct_w - 8.0 - sl_x).max(52.0);
        let sl_hit_r = Rect::new(sl_x - 3.0, r.y + 1.0, sl_w + 6.0, r.h - 2.0);
        let app_dragging = inp.dragging_app_vol_key == Some(sess.key.as_str());
        let sl_hov = is_hovered(inp, sl_hit_r) || app_dragging;
        let tr_h = ((if app_dragging { 5.4 } else { 4.6 }) * m.s).clamp(4.2, 6.2);
        let frac = if sess.muted { 0.0 } else { sess.volume };
        let scol = if sess.muted { pal.danger } else { pal.accent };
        let pk_opt = if sess.peak > 0.02 && !sess.muted && !inp.audio.muted {
            Some(sess.peak)
        } else {
            None
        };
        draw_theme_slider(
            c,
            pal,
            sl_x,
            r.y + r.h * 0.5,
            sl_w,
            tr_h,
            frac,
            pk_opt,
            scol,
            true,
            sl_hov,
            app_dragging,
            m.s * 0.86,
            alpha,
        );
        hits.push(HitTarget {
            rect: sl_hit_r,
            action: UiAction::AudioAppVolumeSlider(idx),
        });

        // Percentage readout
        let ptxt = if sess.muted {
            "MUTE".to_string()
        } else {
            format!("{}%", (sess.volume * 100.0).round() as i32)
        };
        c.draw_text(
            &ptxt,
            &f.mono_10,
            r.x + r.w - pct_w - 6.0,
            r.y,
            pct_w,
            r.h,
            if sess.muted { pal.danger } else { pal.text_secondary }.fade(alpha),
            align_right(),
            None,
        );
    }

    if has_scroll {
        draw_scroll_thumb(
            c,
            pal,
            hero.x + hero.w - pad - 2.5,
            start_y,
            total_used,
            start_idx,
            vis_rows,
            total_sessions,
            alpha,
        );
    }
}

// =============================================================================
// TAB 2: FILE SHELF
// =============================================================================
fn draw_tab_shelf(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;

    let top_h = 24.0;
    let cnt = inp.shelf_items.len();
    let (cols, rows) = shelf_grid(m.scale);
    let page_cap = cols * rows;
    let start = inp.shelf_scroll.min(cnt.saturating_sub(page_cap));

    let hdr = if cnt > page_cap {
        let end = (start + page_cap).min(cnt);
        format!("FILE SHELF · {}-{} OF {}", start + 1, end, cnt)
    } else if cnt > 0 {
        format!("FILE SHELF · {} PARKED", cnt)
    } else {
        "FILE SHELF".to_string()
    };
    c.draw_tracked_label(
        &hdr,
        &f.focus_label,
        body.x + 2.0,
        body.y,
        (body.w * 0.50).max(120.0),
        top_h,
        pal.text_muted.fade(alpha),
        align_left(),
        0.85,
        f.ellipsis_ui_10.as_ref(),
    );

    if cnt > 0 {
        let ch_h = 22.0;
        let (drag_lbl, copy_lbl, clear_lbl) = if m.is_compact() {
            ("Drag", "Copy", "Clear")
        } else {
            ("Drag All", "Copy All", "Clear")
        };
        let clear_w = (c.measure_text_width(clear_lbl, &f.ui_11) + 18.0).clamp(44.0, 60.0);
        let copy_w = (c.measure_text_width(copy_lbl, &f.ui_11) + 18.0).clamp(50.0, 74.0);
        let drag_w = (c.measure_text_width(drag_lbl, &f.ui_11) + 18.0).clamp(52.0, 78.0);
        let clear_r = Rect::new(body.x + body.w - clear_w, body.y + 1.0, clear_w, ch_h);
        let copy_r = Rect::new(clear_r.x - copy_w - 6.0, body.y + 1.0, copy_w, ch_h);
        let drag_r = Rect::new(copy_r.x - drag_w - 6.0, body.y + 1.0, drag_w, ch_h);

        draw_chip(c, inp, f, drag_r, drag_lbl, true, true, alpha, hits, UiAction::ShelfDragAll);
        draw_chip(c, inp, f, copy_r, copy_lbl, false, false, alpha, hits, UiAction::ShelfCopyAll);
        draw_chip(c, inp, f, clear_r, clear_lbl, false, false, alpha, hits, UiAction::ShelfClearAll);
    }

    let area = Rect::new(body.x, body.y + top_h + m.gap * 0.75, body.w, body.h - top_h - m.gap * 0.75);
    if inp.shelf_items.is_empty() {
        draw_surface_card(c, pal, area, cr, false, None, alpha);
        let cx = area.x + area.w * 0.5;
        let cy = area.y + area.h * 0.5;
        // Soft circular medallion with vector Shelf tray glyph
        c.fill_circle(cx, cy - 26.0, 17.0, pal.accent_soft.fade(alpha));
        if pal.border_level > 0 {
            c.stroke_circle(cx, cy - 26.0, 17.0, 1.0, pal.accent.with_alpha(0.26 * alpha));
        }
        draw_tab_icon(c, TabId::Shelf, cx, cy - 26.0, 1.15, pal.accent.fade(alpha));
        c.draw_text(
            "Drop files or folders onto the notch",
            &f.ui_13_semi,
            area.x + 16.0,
            cy - 2.0,
            area.w - 32.0,
            20.0,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        c.draw_text_wrapped(
            "Park items safely here while switching apps, then drag them straight back out.",
            &f.ui_11_reg,
            area.x + 28.0,
            cy + 20.0,
            area.w - 56.0,
            32.0,
            pal.text_muted.fade(alpha),
            align_center(),
            false,
            f.ellipsis_ui_11.as_ref(),
        );
        return;
    }

    let show_rail = cnt > page_cap;
    let rail_w = if show_rail { 7.0 } else { 0.0 };
    let grid_w = (area.w - rail_w).max(160.0);
    let gap_x = m.gap;
    let gap_y = (m.gap - 1.0).max(6.0);
    let cell_w = (grid_w - gap_x * (cols as f32 - 1.0)) / cols as f32;
    let cell_h = (area.h - gap_y * (rows as f32 - 1.0)) / rows as f32;

    for slot in 0..page_cap {
        let idx = start + slot;
        let Some(item) = inp.shelf_items.get(idx) else {
            break;
        };
        let col = slot % cols;
        let row = slot / cols;
        let r = Rect::new(
            area.x + col as f32 * (cell_w + gap_x),
            area.y + row as f32 * (cell_h + gap_y),
            cell_w,
            cell_h,
        );
        let hov = is_hovered(inp, r);
        draw_surface_card(
            c,
            pal,
            r,
            m.tile_r(),
            hov,
            if hov { Some(pal.accent.with_alpha(0.55)) } else { None },
            alpha,
        );

        let shelf_ico_key = format!("shelf:{}", item.path);
        let bw = (r.h * 0.56).clamp(24.0, 32.0).round();
        let ix = r.x + 9.0;
        let iy = r.y + (r.h - bw) * 0.5;
        if !c.draw_app_icon(&shelf_ico_key, ix, iy, bw, alpha) {
            let badge_col = match item.ext.as_str() {
                "DIR" => pal.amber,
                "PDF" => pal.danger,
                "PNG" | "JPG" | "JPEG" | "WEBP" => pal.emerald,
                _ => pal.accent,
            };
            let ext_r = m.ctl_r(bw);
            c.fill_rr(ix, iy, bw, bw, ext_r, badge_col.with_alpha(0.18 * alpha));
            c.draw_text(&item.ext, &f.mono_10, ix, iy, bw, bw, badge_col.fade(alpha), align_center(), None);
        }

        let tx = ix + bw + 9.0;
        let tw = (r.x + r.w - tx - 26.0).max(30.0);
        let l1_h = 17.0;
        let l2_h = 14.0;
        let ty = r.y + ((r.h - l1_h - l2_h - 1.0) * 0.5).round();
        c.draw_text(
            &item.name,
            &f.ui_12,
            tx,
            ty,
            tw,
            l1_h,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_12.as_ref(),
        );
        let sub = if hov {
            "Drag out ↗".to_string()
        } else if m.is_spacious() {
            if let Some(parent) = std::path::Path::new(&item.path)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
            {
                format!("{} · {}", parent, item.formatted_size())
            } else {
                item.formatted_size()
            }
        } else {
            item.formatted_size()
        };
        c.draw_text(
            &sub,
            &f.mono_10,
            tx,
            ty + l1_h + 1.0,
            tw,
            l2_h,
            if hov { pal.accent } else { pal.text_muted }.fade(alpha),
            align_left(),
            f.ellipsis_mono_10.as_ref(),
        );

        // Crisp vector close button inside subtle circular hover backdrop (replaces raw Unicode ×!)
        let rm_sz = 18.0;
        let rm_r = Rect::new(r.x + r.w - rm_sz - 6.0, r.y + (r.h - rm_sz) * 0.5, rm_sz, rm_sz);
        let rm_hov = is_hovered(inp, rm_r);
        if rm_hov {
            c.fill_circle(rm_r.x + rm_sz * 0.5, rm_r.y + rm_sz * 0.5, rm_sz * 0.5, pal.danger.with_alpha(0.22 * alpha));
        }
        draw_close_x_icon(
            c,
            rm_r.x + rm_sz * 0.5,
            rm_r.y + rm_sz * 0.5,
            0.78,
            if rm_hov { pal.danger } else { pal.text_muted.with_alpha(0.75) }.fade(alpha),
        );

        hits.push(HitTarget { rect: rm_r, action: UiAction::ShelfItemRemove(idx) });
        hits.push(HitTarget {
            rect: Rect::new(r.x, r.y, (r.w - rm_sz - 8.0).max(20.0), r.h),
            action: UiAction::ShelfItemDrag(idx),
        });
    }

    // Sleek 2.5px vertical scroll thumb when more items exist than fit on page
    if show_rail {
        let rx = area.x + area.w - 3.0;
        c.fill_rr(rx, area.y + 4.0, 2.5, (area.h - 8.0).max(16.0), 1.25, Rgba::hex(0xFFFFFF, 0.08 * alpha));
        let frac_vis = (page_cap as f32 / cnt as f32).clamp(0.18, 1.0);
        let track_h = (area.h - 8.0).max(16.0);
        let thumb_h = (track_h * frac_vis).max(18.0);
        let max_sc = cnt.saturating_sub(page_cap).max(1) as f32;
        let thumb_y = area.y + 4.0 + (track_h - thumb_h) * (start as f32 / max_sc).clamp(0.0, 1.0);
        c.fill_rr(rx, thumb_y, 2.5, thumb_h, 1.25, pal.accent.with_alpha(0.58 * alpha));
    }
}

/// Compact 1-click Focus Tag Selector Row unlocked in Spacious (`NotchScale::Wide`) Focus Studio!
fn draw_spacious_focus_tag_row(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    lx: f32,
    y: f32,
    lw: f32,
    h: f32,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cur_tag = inp.focus.current_tag();
    let tags = &crate::focus::FOCUS_TAGS[..5.min(crate::focus::FOCUS_TAGS.len())];
    let gap = 5.0;
    let slot_w = ((lw - gap * (tags.len() as f32 - 1.0)) / tags.len() as f32).max(40.0);
    let rad = if pal.material == ThemeMaterial::LiquidGlass {
        h * 0.5
    } else {
        m.ctl_r(h)
    };
    for (ti, &tag) in tags.iter().enumerate() {
        let tr = Rect::new(lx + ti as f32 * (slot_w + gap), y, slot_w, h);
        let active = tag == cur_tag;
        let hov = !active && is_hovered(inp, tr);
        let tdot = Rgba::hex(crate::focus::tag_color_hex(tag), 1.0);
        let bg = if active {
            tdot.with_alpha(0.18 * alpha)
        } else if hov {
            Rgba::hex(0xFFFFFF, 0.08 * alpha)
        } else {
            Rgba::hex(0xFFFFFF, 0.03 * alpha)
        };
        c.fill_rr(tr.x, tr.y, tr.w, tr.h, rad, bg);
        if active || (pal.border_level > 0 && hov) {
            c.stroke_rr(
                tr.x,
                tr.y,
                tr.w,
                tr.h,
                rad,
                1.0,
                if active { tdot.with_alpha(0.62 * alpha) } else { Rgba::hex(0xFFFFFF, 0.16 * alpha) },
            );
        }
        let short_lbl = if tag == "Deep Work" { "Deep" } else { tag };
        c.fill_circle(tr.x + 8.0, tr.y + h * 0.5, 2.3, tdot.with_alpha((if active { 1.0 } else { 0.72 }) * alpha));
        c.draw_text(
            short_lbl,
            if active { &f.ui_10 } else { &f.ui_10 },
            tr.x + 13.0,
            tr.y,
            (tr.w - 16.0).max(16.0),
            h,
            if active { pal.text_primary } else if hov { pal.text_secondary } else { pal.text_muted }.fade(alpha),
            align_left(),
            f.ellipsis_ui_10.as_ref(),
        );
        hits.push(HitTarget {
            rect: tr,
            action: UiAction::FocusSelectTag(ti),
        });
    }
}

/// Shared mini bell glyph helper for Focus top bar (crisp 1.2px vector).
fn draw_focus_bell_glyph(c: &DrawCanvas<'_>, cx: f32, cy: f32, enabled: bool, col: Rgba, muted_col: Rgba) {
    c.draw_arc_span(cx, cy - 0.5, 3.3, std::f32::consts::PI, std::f32::consts::PI, 1.25, col);
    c.draw_line(cx - 3.3, cy - 0.5, cx - 4.0, cy + 2.3, 1.15, col);
    c.draw_line(cx + 3.3, cy - 0.5, cx + 4.0, cy + 2.3, 1.15, col);
    c.draw_line(cx - 4.4, cy + 2.3, cx + 4.4, cy + 2.3, 1.2, col);
    c.fill_circle(cx, cy + 3.8, 1.05, col);
    if !enabled {
        c.draw_line(cx - 4.6, cy - 3.8, cx + 4.6, cy + 4.0, 1.25, muted_col);
    }
}

// =============================================================================
// TAB 3: FOCUS STUDIO — 3 Distinct World-Class Focus Instruments!
// - Obsidian: Dual Carbon Bento + Optical Unclipped Hero + Smooth OLED Goal Ring + 7-Day Rhythm Mini-Rings
// - Graphite: B&O/Porsche Cockpit Chamber + 24-Segment Sport Chrono Goal Ring + Compact Machined Rhythm Columns
// - Liquid Glass: Sapphire HUD Satin + Fluid Glass Liquid Tubes (Prototype #1 Fidelity + Polished Insights)
// =============================================================================
fn draw_tab_focus(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    if inp.pal.material == ThemeMaterial::LiquidGlass {
        draw_tab_focus_liquid_glass(c, inp, f, m, body, alpha, hits);
        return;
    }
    if inp.pal.material == ThemeMaterial::GraphiteConsole {
        draw_tab_focus_graphite(c, inp, f, m, body, alpha, hits);
        return;
    }
    let pal = inp.pal;
    let cr = m.cr;
    let gap = m.gap;
    let pad = if m.is_compact() { 10.0 } else { 12.0 };
    let is_break = inp.focus.is_break();
    let accent_col = if inp.focus.finished {
        if is_break { pal.amber } else { pal.emerald }
    } else if is_break {
        pal.amber
    } else {
        pal.accent
    };
    let can_dial = !inp.focus.running && !inp.focus.has_elapsed() && !inp.focus.finished;
    let pulse = if inp.focus.running { inp.focus_pulse } else { 0.0 };

    // TWO SCULPTED OBSIDIAN CARBON BENTO CARDS (pure #000000 OLED channel between them!)
    let left_ratio = if m.is_compact() { 0.61 } else if m.is_spacious() { 0.55 } else { 0.585 };
    let left_w = ((body.w - gap) * left_ratio).round();
    let right_x = body.x + left_w + gap;
    let right_w = (body.w - left_w - gap).max(148.0);
    let left_r = Rect::new(body.x, body.y, left_w, body.h);
    let right_r = Rect::new(right_x, body.y, right_w, body.h);

    let focus_rim = if let Some(wt) = inp.focus_finish_wave {
        let env = (1.0 - wt).clamp(0.0, 1.0);
        Some(accent_col.with_alpha(0.35 + 0.55 * env))
    } else if inp.focus.running {
        Some(accent_col.with_alpha(0.28 + 0.14 * pulse))
    } else {
        None
    };
    draw_surface_card(c, pal, left_r, cr, false, focus_rim, alpha);
    draw_surface_card(c, pal, right_r, cr, false, None, alpha);

    let lx = left_r.x + pad;
    let lw = (left_r.w - pad * 2.0).max(150.0);
    let top_y = left_r.y + pad - 1.0;
    let top_h = 22.0;
    let ctl_rad = m.ctl_r(top_h);

    // 1. TOP BAR: Recessed #07080B Segmented Focus | Break Switch + Tag Pill + Bar/Time + Bell
    let seg_w = if m.is_compact() { 96.0 } else { 106.0 };
    let seg_r = Rect::new(lx, top_y, seg_w, top_h);
    c.fill_rr(seg_r.x, seg_r.y, seg_r.w, seg_r.h, ctl_rad, Rgba::hex(0x07080A, alpha));
    if pal.border_level > 0 {
        c.stroke_rr(seg_r.x, seg_r.y, seg_r.w, seg_r.h, ctl_rad, 1.0, Rgba::hex(0xFFFFFF, 0.08 * alpha));
    }
    let seg_pad = 2.0;
    let half_w = (seg_r.w - seg_pad * 2.0) * 0.5;
    for (idx, (lbl, seg_is_break, seg_mode)) in [
        ("Focus", false, crate::focus::FocusMode::Focus),
        ("Break", true, crate::focus::FocusMode::Break),
    ]
    .iter()
    .enumerate()
    {
        let sr = Rect::new(seg_r.x + seg_pad + idx as f32 * half_w, seg_r.y + seg_pad, half_w, top_h - seg_pad * 2.0);
        let active = is_break == *seg_is_break;
        let bg_running = !active && inp.focus.mode_running(*seg_mode);
        let hov = !active && is_hovered(inp, sr);
        let srad = m.nested_r(ctl_rad, seg_pad);
        if active {
            let sc = if *seg_is_break { pal.amber } else { Rgba::hex(0x1E2028, 1.0) };
            let fg = if *seg_is_break { Rgba::hex(0x090A0E, 1.0) } else { pal.text_primary };
            c.fill_rr(sr.x, sr.y, sr.w, sr.h, srad, sc.fade(alpha));
            if !*seg_is_break {
                c.draw_line(sr.x + 3.0, sr.y + 0.5, sr.x + sr.w - 3.0, sr.y + 0.5, 1.0, Rgba::hex(0xFFFFFF, 0.14 * alpha));
            }
            c.draw_text(lbl, &f.ui_10, sr.x, sr.y, sr.w, sr.h, fg.fade(alpha), align_center(), None);
        } else {
            if hov {
                c.fill_rr(sr.x, sr.y, sr.w, sr.h, srad, Rgba::hex(0xFFFFFF, 0.06 * alpha));
            }
            c.draw_text(lbl, &f.ui_10, sr.x, sr.y, sr.w, sr.h, if hov { pal.text_secondary } else { pal.text_muted }.fade(alpha), align_center(), None);
            if bg_running {
                let dcol = if *seg_is_break { pal.amber } else { pal.accent };
                c.fill_circle(sr.x + 5.5, sr.y + sr.h * 0.5, 2.0, dcol.fade(alpha));
            }
        }
        hits.push(HitTarget { rect: sr, action: UiAction::FocusSetMode(*seg_is_break) });
    }

    // Right controls: Bell + Bar/Time (hidden on Compact to prevent crowding!) + Tag Pill (Standard/Compact)
    let bell_r = Rect::new(lx + lw - top_h, top_y, top_h, top_h);
    let bell_hov = is_hovered(inp, bell_r);
    c.fill_rr(bell_r.x, bell_r.y, bell_r.w, bell_r.h, ctl_rad, Rgba::hex(0xFFFFFF, (if bell_hov { 0.10 } else { 0.04 }) * alpha));
    draw_focus_bell_glyph(
        c,
        bell_r.x + top_h * 0.5,
        bell_r.y + top_h * 0.5,
        inp.cfg.focus_chime_enabled,
        if inp.cfg.focus_chime_enabled {
            if bell_hov { pal.text_primary } else { pal.text_secondary }
        } else {
            pal.text_muted.with_alpha(0.55)
        }
        .fade(alpha),
        pal.text_muted.fade(alpha),
    );
    hits.push(HitTarget { rect: bell_r, action: UiAction::FocusToggleChime });

    let mut right_edge = bell_r.x - 5.0;
    if !m.is_compact() {
        let pill_lbl = if inp.cfg.focus_pill_liquid_bar { "Bar" } else { "Time" };
        let pw = (c.measure_text_width(pill_lbl, &f.ui_10) + 14.0).clamp(34.0, 48.0);
        let pr = Rect::new(right_edge - pw, top_y, pw, top_h);
        let phov = is_hovered(inp, pr);
        let on = inp.cfg.focus_pill_liquid_bar;
        c.fill_rr(
            pr.x,
            pr.y,
            pr.w,
            pr.h,
            ctl_rad,
            if on { accent_col.with_alpha((if phov { 0.22 } else { 0.14 }) * alpha) } else { Rgba::hex(0xFFFFFF, (if phov { 0.10 } else { 0.04 }) * alpha) },
        );
        c.draw_text(pill_lbl, &f.ui_10, pr.x, pr.y, pr.w, pr.h, if on { pal.accent_ink } else if phov { pal.text_primary } else { pal.text_muted }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: pr, action: UiAction::FocusTogglePillStyle });
        right_edge = pr.x - 5.0;
    }

    if !is_break && !m.is_spacious() {
        let tag_lbl = inp.focus.current_tag();
        let short_tag = if m.is_compact() {
            tag_lbl.split_whitespace().next().unwrap_or(tag_lbl)
        } else {
            tag_lbl
        };
        let avail_tag = (right_edge - (seg_r.x + seg_r.w) - 6.0).max(38.0);
        let tw = (c.measure_text_width(short_tag, &f.ui_10) + 20.0).min(avail_tag);
        let tr = Rect::new(right_edge - tw, top_y, tw, top_h);
        let thov = is_hovered(inp, tr);
        c.fill_rr(tr.x, tr.y, tr.w, tr.h, ctl_rad, Rgba::hex(0xFFFFFF, (if thov { 0.09 } else { 0.04 }) * alpha));
        let tdot = Rgba::hex(crate::focus::tag_color_hex(tag_lbl), 1.0);
        c.fill_circle(tr.x + 8.0, tr.y + top_h * 0.5, 2.5, tdot.fade(alpha));
        c.draw_text(short_tag, &f.ui_10, tr.x + 14.0, tr.y, (tr.w - 17.0).max(16.0), top_h, if thov { pal.text_primary } else { pal.text_secondary }.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
        hits.push(HitTarget { rect: tr, action: UiAction::FocusCycleTag });
    }

    // 2. BOTTOM ACTION BAR + VERNIER SCRUB BAR GEOMETRY
    let bot_h = 26.0;
    let bot_y = left_r.y + left_r.h - pad - bot_h;
    let vernier_h = 21.0;
    let tag_row_h = if m.is_spacious() && !is_break { 22.0 } else { 0.0 };
    let vernier_y = bot_y - vernier_h - 10.0 - if tag_row_h > 0.0 { tag_row_h + 8.0 } else { 0.0 };

    if tag_row_h > 0.0 {
        draw_spacious_focus_tag_row(c, inp, f, m, lx, bot_y - tag_row_h - 8.0, lw, tag_row_h, alpha, hits);
    }

    // 3. UNCLIPPED OPTICAL HERO CLOCK (Segoe UI Variable Display SemiLight, -0.6px tracking!)
    let stage_top = top_y + top_h + 4.0;
    let stage_h = (vernier_y - stage_top).max(46.0);
    let time_str = inp.focus.formatted();
    let hero_fmt = if time_str.len() > 5 { &f.focus_hero_hms } else { &f.focus_hero };
    let num_box_h = if m.is_compact() { 40.0 } else if m.is_spacious() { 52.0 } else { 46.0 };
    let has_sub = inp.focus.running || inp.focus.has_elapsed() || inp.focus.finished || inp.dragging_focus_wheel;
    let clock_y = if has_sub {
        stage_top + ((stage_h - num_box_h - 14.0) * 0.44).max(0.0)
    } else {
        stage_top + ((stage_h - num_box_h) * 0.50).max(0.0)
    };
    if inp.focus.running {
        c.fill_radial_circle(
            lx + lw * 0.5,
            clock_y + num_box_h * 0.5,
            (lw * 0.34).clamp(50.0, 96.0),
            accent_col.with_alpha((0.10 + 0.06 * pulse) * alpha),
            accent_col.with_alpha(0.0),
        );
    }
    c.draw_tracked_label(
        &time_str,
        hero_fmt,
        lx,
        clock_y,
        lw,
        num_box_h,
        pal.text_primary.fade(alpha),
        align_center(),
        -0.6,
        None,
    );
    if has_sub {
        let (sub_txt, sub_col) = if inp.focus.finished {
            (if is_break { "BREAK COMPLETE" } else { "SESSION COMPLETE" }.to_string(), accent_col)
        } else if inp.focus.running {
            (
                format!("{} · ENDS {}", if is_break { "BREAK" } else { "FOCUSING" }, inp.focus.eta_formatted(inp.cfg.use_24h_clock).to_uppercase()),
                accent_col.with_alpha(0.90),
            )
        } else if inp.focus.has_elapsed() {
            ("PAUSED".to_string(), pal.text_secondary)
        } else {
            ("DRAG TO DIAL".to_string(), accent_col)
        };
        c.draw_tracked_label(&sub_txt, &f.focus_label, lx, clock_y + num_box_h - 2.0, lw, 14.0, sub_col.fade(alpha), align_center(), 0.85, None);
    }

    // 4. PRECISION OLED VERNIER SCRUB BAR + 24-TICK CALIPER SCALE
    let vernier_hit = Rect::new(lx - 4.0, vernier_y - 7.0, lw + 8.0, vernier_h + 12.0);
    let vernier_hov = can_dial && (is_hovered(inp, vernier_hit) || inp.dragging_focus_wheel);
    let frac = inp.focus_wheel_frac.clamp(0.0, 1.0);
    let bar_h = if vernier_hov { 6.2 } else { 5.2 };
    let bar_y = vernier_y + 1.0;
    let bar_rad = bar_h * 0.5;

    c.fill_rr(lx, bar_y, lw, bar_h, bar_rad, Rgba::hex(0x060709, alpha));
    if pal.border_level > 0 {
        c.stroke_rr(lx, bar_y, lw, bar_h, bar_rad, 0.8, if vernier_hov { accent_col.with_alpha(0.48 * alpha) } else { Rgba::hex(0xFFFFFF, 0.08 * alpha) });
    }
    let fill_w = (lw * frac).clamp(0.0, lw);
    if fill_w > 1.0 {
        c.fill_rr(lx, bar_y, fill_w.max(bar_h), bar_h, bar_rad, accent_col.with_alpha((0.90 + 0.10 * pulse) * alpha));
        let tip_x = (lx + fill_w).clamp(lx + 2.0, lx + lw - 2.0);
        let tip_cy = bar_y + bar_h * 0.5;
        if can_dial {
            let kr = if vernier_hov { 4.8 } else { 3.4 };
            if vernier_hov {
                c.fill_radial_circle(tip_x, tip_cy, 10.0, accent_col.with_alpha(0.38 * alpha), accent_col.with_alpha(0.0));
            }
            c.fill_circle(tip_x, tip_cy, kr, Rgba::hex(0xFFFFFF, 0.98 * alpha));
        }
    }
    let tick_y = bar_y + bar_h + 4.5;
    for i in 0..=24usize {
        let tf = i as f32 / 24.0;
        let tx = lx + tf * lw;
        let is_major = i % 6 == 0;
        let is_mid = i % 3 == 0;
        let th = if is_major { 6.0 } else if is_mid { 4.0 } else { 2.5 };
        let lit = tf <= frac + 0.008;
        let tcol = if lit {
            accent_col.with_alpha((if is_major { 0.76 } else if is_mid { 0.44 } else { 0.24 }) * alpha)
        } else {
            pal.text_muted.with_alpha((if is_major { 0.34 } else if is_mid { 0.20 } else { 0.12 }) * alpha)
        };
        c.draw_line(tx, tick_y, tx, tick_y + th, if is_major { 1.15 } else { 0.85 }, tcol);
    }
    if can_dial {
        hits.push(HitTarget { rect: vernier_hit, action: UiAction::FocusWheelDrag });
    }

    // 5. BOTTOM ACTION ROW: Sculpted Presets (3 Compact / 4 Standard / 5 Spacious) + High-Contrast Primary CTA!
    let (cta_lbl, cta_act, cta_is_pause) = if inp.focus.finished {
        if is_break { ("Focus", UiAction::FocusStartFresh, false) } else { ("5m Break", UiAction::FocusStartBreak, false) }
    } else if inp.focus.running {
        ("Pause", UiAction::FocusToggle, true)
    } else if inp.focus.has_elapsed() {
        ("Resume", UiAction::FocusToggle, false)
    } else {
        ("Start", UiAction::FocusToggle, false)
    };
    let cta_w = (c.measure_text_width(cta_lbl, &f.ui_11) + 34.0).clamp(72.0, 96.0);
    let cta_r = Rect::new(lx + lw - cta_w, bot_y, cta_w, bot_h);
    let cta_rad = m.ctl_r(bot_h);
    let cta_hov = is_hovered(inp, cta_r);

    // High-contrast Luminous Primary CTA Pill (Platinum #F4F6FA on Silver, vivid accent on Chromatic!)
    let cta_bg = if pal.is_chromatic_accent || is_break || inp.focus.finished {
        if cta_hov { accent_col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.12) } else { accent_col }
    } else if cta_hov {
        Rgba::hex(0xFFFFFF, 1.0)
    } else {
        Rgba::hex(0xEFF2F7, 1.0)
    };
    let cta_ink = if cta_bg.luminance() > 0.46 { Rgba::hex(0x090A0E, 1.0) } else { Rgba::hex(0xFFFFFF, 1.0) };
    c.fill_rr(cta_r.x, cta_r.y, cta_r.w, cta_r.h, cta_rad, cta_bg.fade(alpha));
    let icx = cta_r.x + 15.0;
    let icy = cta_r.y + bot_h * 0.5;
    if cta_is_pause {
        draw_pause_icon(c, icx, icy, 0.74, cta_ink.fade(alpha));
    } else {
        draw_play_icon(c, icx + 0.7, icy, 0.74, cta_ink.fade(alpha));
    }
    c.draw_text(cta_lbl, &f.ui_11, cta_r.x + 22.0, cta_r.y, (cta_r.w - 28.0).max(24.0), bot_h, cta_ink.fade(alpha), align_center(), None);
    hits.push(HitTarget { rect: cta_r, action: cta_act });

    let left_strip_w = (cta_r.x - lx - 8.0).max(74.0);
    let cg = 4.5;
    if can_dial {
        let presets: &[u32] = if is_break {
            if m.is_compact() { &[5, 10, 15] } else { &[5, 10, 15, 20] }
        } else if m.is_compact() {
            &[15, 25, 45]
        } else if m.is_spacious() {
            &[15, 25, 45, 60, 90]
        } else {
            &[25, 45, 60, 90]
        };
        let n = presets.len() as f32;
        let cw = ((left_strip_w - cg * (n - 1.0)) / n).clamp(28.0, 44.0);
        for (i, &mins) in presets.iter().enumerate() {
            let pr = Rect::new(lx + i as f32 * (cw + cg), bot_y, cw, bot_h);
            let active = inp.focus.duration_secs == mins * 60;
            let hov = !active && is_hovered(inp, pr);
            c.fill_rr(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                cta_rad,
                if active { accent_col.with_alpha(0.16 * alpha) } else { Rgba::hex(0xFFFFFF, (if hov { 0.09 } else { 0.035 }) * alpha) },
            );
            if active || (pal.border_level > 0 && hov) {
                c.stroke_rr(pr.x, pr.y, pr.w, pr.h, cta_rad, 1.0, if active { accent_col.with_alpha(0.56 * alpha) } else { Rgba::hex(0xFFFFFF, 0.16 * alpha) });
            }
            c.draw_text(
                &format!("{}m", mins),
                &f.ui_10,
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                if active { pal.accent_ink } else if hov { pal.text_primary } else { pal.text_muted }.fade(alpha),
                align_center(),
                None,
            );
            hits.push(HitTarget { rect: pr, action: UiAction::FocusPreset(mins) });
        }
    } else if inp.focus.finished {
        let rr = Rect::new(lx, bot_y, 66.0, bot_h);
        let hov = is_hovered(inp, rr);
        c.fill_rr(rr.x, rr.y, rr.w, rr.h, cta_rad, Rgba::hex(0xFFFFFF, (if hov { 0.10 } else { 0.04 }) * alpha));
        c.draw_text(if is_break { "Reset" } else { "Restart" }, &f.ui_10, rr.x, rr.y, rr.w, rr.h, pal.text_primary.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: rr, action: if is_break { UiAction::FocusReset } else { UiAction::FocusToggle } });
    } else {
        let ext_mins: u32 = if is_break { 1 } else { 5 };
        let items: Vec<(String, UiAction, bool)> = if is_break {
            vec![(format!("+{}m", ext_mins), UiAction::FocusExtend(ext_mins), true), ("Reset".to_string(), UiAction::FocusReset, true)]
        } else {
            vec![
                (format!("+{}m", ext_mins), UiAction::FocusExtend(ext_mins), true),
                ("Save".to_string(), UiAction::FocusLogEarly, inp.focus.can_log_early()),
                ("Reset".to_string(), UiAction::FocusReset, true),
            ]
        };
        let n = items.len() as f32;
        let sw = ((left_strip_w - cg * (n - 1.0)) / n).clamp(34.0, 58.0);
        for (i, (lbl, act, en)) in items.into_iter().enumerate() {
            let ar = Rect::new(lx + i as f32 * (sw + cg), bot_y, sw, bot_h);
            let hov = en && is_hovered(inp, ar);
            c.fill_rr(ar.x, ar.y, ar.w, ar.h, cta_rad, Rgba::hex(0xFFFFFF, (if !en { 0.02 } else if hov { 0.10 } else { 0.045 }) * alpha));
            c.draw_text(&lbl, &f.ui_10, ar.x, ar.y, ar.w, ar.h, if !en { pal.text_muted.with_alpha(0.4) } else if hov { pal.text_primary } else { pal.text_secondary }.fade(alpha), align_center(), None);
            if en {
                hits.push(HitTarget { rect: ar, action: act });
            }
        }
    }

    // =========================================================================
    // RIGHT CARBON CARD: SMOOTH OLED GOAL RING + 7-DAY RHYTHM MINI-RINGS (+ SPACIOUS SESSION LOG!)
    // =========================================================================
    let rx = right_r.x + pad;
    let rw = (right_r.w - pad * 2.0).max(110.0);
    let today = inp.focus.today_summary();
    let streak = inp.focus.streak_days();
    let days = inp.focus.last_7_days();
    let week_total: u32 = days.iter().map(|(_, _, mins)| *mins).sum();
    let goal_mins = inp.cfg.focus_daily_goal_mins.max(30);
    let goal_frac = (today.total_mins as f32 / goal_mins as f32).clamp(0.0, 1.0);
    let goal_hit = today.total_mins >= goal_mins;

    let show_spacious_log = m.is_spacious() && inp.focus_selected_day.is_none() && right_r.h >= 245.0;
    let zone1_h = if show_spacious_log { 88.0 } else { ((right_r.h - pad * 2.0) * 0.50).clamp(80.0, 110.0) };

    if let Some(sel_idx) = inp.focus_selected_day {
        // DAY SESSION INSPECTOR
        let day = inp.focus.day_summary_for_chart_index(sel_idx);
        let hdr_lbl = format!("{} · {}", day.label.to_uppercase(), FocusEngine::format_minutes_human(day.total_mins));
        c.draw_tracked_label(&hdr_lbl, &f.focus_label, rx, top_y, rw - 52.0, 18.0, pal.accent.fade(alpha), align_left(), 0.75, f.ellipsis_ui_10.as_ref());
        let back_r = Rect::new(rx + rw - 48.0, top_y, 48.0, 18.0);
        let back_hov = is_hovered(inp, back_r);
        c.fill_rr(back_r.x, back_r.y, back_r.w, back_r.h, m.ctl_r(18.0), Rgba::hex(0xFFFFFF, (if back_hov { 0.12 } else { 0.05 }) * alpha));
        c.draw_text("Today", &f.ui_10, back_r.x, back_r.y, back_r.w, back_r.h, if back_hov { pal.text_primary } else { pal.text_secondary }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: back_r, action: UiAction::FocusClearDaySelection });

        let ly = top_y + 24.0;
        if day.sessions.is_empty() {
            c.draw_text("No completed sprints", &f.ui_11_reg, rx, ly + 12.0, rw, 18.0, pal.text_muted.fade(alpha), align_left(), None);
        } else {
            let max_rows = if m.is_spacious() { 3 } else { 2 };
            let rh = 20.0;
            for (ri, (mins, tag, ended_at)) in day.sessions.iter().rev().take(max_rows).enumerate() {
                let ry = ly + ri as f32 * rh;
                let tcol = Rgba::hex(crate::focus::tag_color_hex(tag), 1.0);
                c.fill_circle(rx + 3.5, ry + rh * 0.5, 2.4, tcol.fade(alpha));
                let item_txt = if tag.is_empty() { format!("{}m", mins) } else { format!("{}m  {}", mins, tag) };
                c.draw_text(&item_txt, &f.ui_11_reg, rx + 11.0, ry, (rw - 48.0).max(40.0), rh, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
                c.draw_text(ended_at, &f.mono_10, rx + rw - 36.0, ry, 36.0, rh, pal.text_muted.fade(alpha), align_right(), None);
            }
        }
    } else {
        // ZONE 1: TODAY + CLICKABLE `Goal 2h` PILL + SMOOTH OLED RADIAL RING + METRIC STACK
        c.draw_tracked_label("TODAY", &f.focus_label, rx, top_y, 52.0, 18.0, pal.text_muted.fade(alpha), align_left(), 0.90, None);
        let goal_lbl = format!("Goal {}", FocusEngine::format_minutes_human(goal_mins));
        let gw = (c.measure_text_width(&goal_lbl, &f.ui_10) + 14.0).clamp(50.0, 74.0);
        let goal_r = Rect::new(rx + rw - gw, top_y, gw, 18.0);
        let goal_hov = is_hovered(inp, goal_r);
        let grad = m.ctl_r(18.0);
        c.fill_rr(goal_r.x, goal_r.y, goal_r.w, goal_r.h, grad, Rgba::hex(0xFFFFFF, (if goal_hov { 0.12 } else { 0.05 }) * alpha));
        if pal.border_level > 0 || goal_hov {
            c.stroke_rr(goal_r.x, goal_r.y, goal_r.w, goal_r.h, grad, 1.0, if goal_hov { pal.accent_border.with_alpha(0.55 * alpha) } else { Rgba::hex(0xFFFFFF, 0.09 * alpha) });
        }
        c.draw_text(&goal_lbl, &f.ui_10, goal_r.x, goal_r.y, goal_r.w, goal_r.h, if goal_hov { pal.text_primary } else { pal.text_secondary }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: goal_r, action: UiAction::FocusCycleGoal });

        let stage_y = top_y + 22.0;
        let stage_h = (zone1_h - 24.0).max(46.0);
        let ring_r = (stage_h * 0.42).clamp(19.0, 24.0);
        let ring_cx = rx + ring_r + 3.0;
        let ring_cy = stage_y + stage_h * 0.5;
        let ring_col = if goal_hit { pal.emerald } else { accent_col };

        c.stroke_circle(ring_cx, ring_cy, ring_r, 3.2, Rgba::hex(0x1B1D24, alpha));
        if goal_frac > 0.005 {
            c.draw_arc_progress(ring_cx, ring_cy, ring_r, goal_frac, 6.0, ring_col.with_alpha(0.18 * alpha));
            c.draw_arc_progress(ring_cx, ring_cy, ring_r, goal_frac, 3.2, ring_col.fade(alpha));
        }
        let pct_s = format!("{}%", (goal_frac * 100.0).round() as u32);
        c.draw_text(&pct_s, &f.mono_10, ring_cx - ring_r, ring_cy - 8.0, ring_r * 2.0, 16.0, if goal_hit { pal.emerald } else { pal.text_primary }.fade(alpha), align_center(), None);

        let mx = ring_cx + ring_r + 12.0;
        let mw = (rx + rw - mx).max(52.0);
        let my = ring_cy - 23.0;
        let today_str = FocusEngine::format_minutes_human(today.total_mins);
        c.draw_text(&today_str, &f.focus_metric, mx, my, mw, 22.0, pal.text_primary.fade(alpha), align_left(), None);
        let sp_n = today.sessions.len();
        let sp_s = if sp_n > 0 {
            format!("{} {}", sp_n, if sp_n == 1 { "sprint" } else { "sprints" })
        } else {
            "Ready to focus".to_string()
        };
        c.draw_text(&sp_s, &f.ui_11_reg, mx, my + 21.0, mw, 14.0, pal.text_secondary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
        let meta_s = if streak > 0 {
            if m.is_spacious() {
                if let Some(d) = inp.focus.delta_vs_yesterday() {
                    let sign = if d >= 0 { "+" } else { "−" };
                    format!("{}d streak · {}{}m", streak, sign, d.unsigned_abs())
                } else {
                    format!("{}d streak", streak)
                }
            } else {
                format!("{}d streak", streak)
            }
        } else if let Some(d) = inp.focus.delta_vs_yesterday() {
            if d > 0 { format!("+{}m vs yest", d) } else if d < 0 { format!("−{}m vs yest", -d) } else { "Even vs yest".to_string() }
        } else {
            inp.focus.current_tag().to_string()
        };
        c.draw_text(&meta_s, &f.ui_10, mx, my + 35.0, mw, 13.0, if streak > 0 { pal.emerald } else { pal.text_muted }.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
    }

    // Subtle fading OLED hairline divider
    let div_y = top_y + zone1_h;
    c.draw_fading_hline(rx, div_y, rw, 1.0, Rgba::hex(0xFFFFFF, 0.09 * alpha));

    // ZONE 2: 7-DAY APPLE-WATCH-STYLE OLED RHYTHM MINI-RINGS (ZERO UGLY EMPTY BARS!)
    let z2_y = div_y + 8.0;
    let z2_hdr_h = 14.0;
    let col_w = rw / 7.0;
    let rings_y = z2_y + z2_hdr_h + 7.0;
    let ring_d = (col_w * 0.72).clamp(15.0, 21.0);
    let ring_rad = ring_d * 0.5;
    let lbl_y = rings_y + ring_d + 4.0;
    let z2_hit_h = ring_d + 20.0;

    let mut hovered_day: Option<usize> = None;
    for i in 0..7 {
        if is_hovered(inp, Rect::new(rx + i as f32 * col_w, rings_y - 3.0, col_w, z2_hit_h)) {
            hovered_day = Some(i);
        }
    }

    c.draw_tracked_label("7 DAYS", &f.focus_label, rx, z2_y, 54.0, z2_hdr_h, pal.text_muted.fade(alpha), align_left(), 0.85, None);
    let stat_idx = hovered_day.or(inp.focus_selected_day);
    let (r_stat, r_col) = if let Some(hi) = stat_idx {
        let (_, ref short_day, mins) = days[hi];
        let dlbl = if hi == 6 { "Today" } else { short_day.as_str() };
        (format!("{} · {}", dlbl, FocusEngine::format_minutes_human(mins)), if mins >= goal_mins { pal.emerald } else { pal.accent })
    } else {
        (FocusEngine::format_minutes_human(week_total), pal.text_secondary)
    };
    c.draw_text(&r_stat, &f.mono_10, rx + rw - 88.0, z2_y, 88.0, z2_hdr_h, r_col.fade(alpha), align_right(), None);

    for (i, (lbl, _, mins)) in days.iter().enumerate() {
        let bx = rx + i as f32 * col_w;
        let col_r = Rect::new(bx, rings_y - 3.0, col_w, z2_hit_h);
        let is_hov = hovered_day == Some(i);
        let is_sel = inp.focus_selected_day == Some(i);
        let is_today = i == 6;
        let hit_goal = *mins >= goal_mins;
        let d_frac = (*mins as f32 / goal_mins as f32).clamp(0.0, 1.0);
        let cx = bx + col_w * 0.5;
        let cy = rings_y + ring_rad;

        // Today / Selected concentric subtle halo
        if is_today || is_sel || is_hov {
            c.stroke_circle(cx, cy, ring_rad + 2.2, 1.0, (if is_sel || is_hov { pal.accent } else { Rgba::hex(0xFFFFFF, 0.24) }).with_alpha(0.55 * alpha));
        }

        if hit_goal {
            // Goal Met: Solid luminous emerald disc + crisp bright core dot!
            c.fill_circle(cx, cy, ring_rad, pal.emerald.with_alpha(0.88 * alpha));
            c.fill_circle(cx, cy, 2.2, Rgba::hex(0xFFFFFF, 0.96 * alpha));
        } else if *mins > 0 {
            // Partial Progress: Dim OLED ring + glowing radial sweep arc!
            c.stroke_circle(cx, cy, ring_rad - 1.2, 2.2, Rgba::hex(0x20222A, alpha));
            c.draw_arc_progress(cx, cy, ring_rad - 1.2, d_frac.max(0.10), 2.2, accent_col.fade(alpha));
            c.fill_circle(cx, cy, 1.6, accent_col.with_alpha(0.80 * alpha));
        } else {
            // Empty day: Calm intentional hollow OLED ring (looks sculpted even at 0m!)
            c.stroke_circle(
                cx,
                cy,
                ring_rad - 1.2,
                1.4,
                Rgba::hex(0xFFFFFF, (if is_today || is_hov { 0.24 } else { 0.13 }) * alpha),
            );
        }

        c.draw_text(
            lbl,
            if is_today || is_sel { &f.ui_10 } else { &f.focus_label },
            bx,
            lbl_y,
            col_w,
            13.0,
            if is_today || is_sel || is_hov { pal.text_primary } else { pal.text_muted }.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget { rect: col_r, action: UiAction::FocusDayBar(i as u8) });
    }

    // ZONE 3 (SPACIOUS ONLY): LIVE TODAY'S SESSION LOG!
    if show_spacious_log {
        let z3_div = lbl_y + 18.0;
        let z3_rem = (right_r.y + right_r.h - pad - z3_div).max(0.0);
        if z3_rem >= 42.0 {
            c.draw_fading_hline(rx, z3_div, rw, 1.0, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            c.draw_tracked_label("SESSIONS", &f.focus_label, rx, z3_div + 5.0, rw, 13.0, pal.text_muted.fade(alpha), align_left(), 0.85, None);
            let sy = z3_div + 20.0;
            if today.sessions.is_empty() {
                c.draw_text("Complete a sprint to log it here", &f.ui_10, rx, sy + 4.0, rw, 16.0, pal.text_muted.with_alpha(0.75 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
            } else {
                for (ri, (mins, tag, ended_at)) in today.sessions.iter().rev().take(2).enumerate() {
                    let ry = sy + ri as f32 * 18.0;
                    let tcol = Rgba::hex(crate::focus::tag_color_hex(tag), 1.0);
                    c.fill_circle(rx + 3.5, ry + 8.5, 2.2, tcol.fade(alpha));
                    let row_s = if tag.is_empty() { format!("{}m sprint", mins) } else { format!("{}m  {}", mins, tag) };
                    c.draw_text(&row_s, &f.ui_10, rx + 11.0, ry, (rw - 46.0).max(40.0), 17.0, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
                    c.draw_text(ended_at, &f.mono_10, rx + rw - 34.0, ry, 34.0, 17.0, pal.text_muted.fade(alpha), align_right(), None);
                }
            }
        }
    }
}

/// Bespoke #5 Graphite Cockpit Blade Focus Tab — Unclipped Chrono Chamber + Porsche Sport Chrono Telemetry Bay!
/// - Left Bay: Recessed Focus/Break switch + Bell + Bar/Time, Unclipped optical hero clock + clickable Tag Pill,
///   etched metallic scrub rail (17 ticks + 5m/60m/120m numerals), Spacious 1-click Tag Row, brushed metallic Start pill.
/// - Right Bay (COMPLETELY REBUILT — KILLS the 7 ugly 136px empty black trenches!):
///   Top = `TODAY` + clickable `Goal 2h` pill + 24-Segment Porsche Chrono Radial Ring + hero metric + sprints + streak
///   (flips to live Day Session Inspector on click!); Bottom = sleek compact 7-Day Machined Rhythm Columns (`34px`)
///   with calm resting baseline ticks + Spacious live Session Log!
fn draw_tab_focus_graphite(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;
    let gap = m.gap;
    let pad = if m.is_compact() { 10.0 } else { 12.0 };
    let is_break = inp.focus.is_break();
    let hero_accent = if inp.focus.finished {
        if is_break { pal.amber } else { pal.emerald }
    } else if is_break {
        pal.amber
    } else {
        pal.accent
    };
    let hero_accent2 = if is_break || pal.is_chromatic_accent || inp.focus.finished {
        hero_accent.mix(Rgba::hex(0x000000, 1.0), 0.14)
    } else {
        Rgba::hex(0xCFD5DF, 1.0)
    };
    let hero_ink = if hero_accent.luminance() > 0.46 {
        Rgba::hex(0x0B0D12, 1.0)
    } else {
        Rgba::hex(0xFFFFFF, 1.0)
    };
    let can_dial = !inp.focus.running && !inp.focus.has_elapsed() && !inp.focus.finished;
    let pulse = if inp.focus.running { inp.focus_pulse } else { 0.0 };

    let left_ratio = if m.is_compact() { 0.60 } else if m.is_spacious() { 0.55 } else { 0.58 };
    let left_w = ((body.w - gap) * left_ratio).round();
    let right_x = body.x + left_w + gap;
    let right_w = (body.w - left_w - gap).max(152.0);
    let left_r = Rect::new(body.x, body.y, left_w, body.h);
    let right_r = Rect::new(right_x, body.y, right_w, body.h);

    // =========================================================================
    // LEFT BAY: CALM SCULPTED B&O FOCUS CHAMBER
    // =========================================================================
    let left_rim = if let Some(wt) = inp.focus_finish_wave {
        let env = (1.0 - wt).clamp(0.0, 1.0);
        Some(hero_accent.with_alpha(0.35 + 0.50 * env))
    } else if inp.focus.running {
        Some(hero_accent.with_alpha(0.28 + 0.14 * pulse))
    } else {
        None
    };
    draw_surface_card(c, pal, left_r, cr, false, left_rim, alpha);
    draw_surface_card(c, pal, right_r, cr, false, None, alpha);

    let lx = left_r.x + pad;
    let lw = (left_r.w - pad * 2.0).max(140.0);
    let top_y = left_r.y + pad - 1.0;
    let top_h = 22.0;
    let ctl_rad = m.ctl_r(top_h);

    // ROW 1: Recessed Focus | Break Switch (left) + Bell & Bar/Time (right)
    let seg_w = if m.is_compact() { 96.0 } else { 108.0 };
    let seg_r = Rect::new(lx, top_y, seg_w, top_h);
    c.fill_rr(seg_r.x, seg_r.y, seg_r.w, seg_r.h, ctl_rad, Rgba::hex(0x040508, 0.62 * alpha));
    if pal.border_level > 0 {
        c.stroke_rr(seg_r.x, seg_r.y, seg_r.w, seg_r.h, ctl_rad, 0.9, Rgba::hex(0xFFFFFF, 0.08 * alpha));
    }
    let seg_pad = 2.0;
    let half_w = (seg_r.w - seg_pad * 2.0) * 0.5;
    for (idx, (lbl, seg_is_break, seg_mode)) in [
        ("Focus", false, crate::focus::FocusMode::Focus),
        ("Break", true, crate::focus::FocusMode::Break),
    ]
    .iter()
    .enumerate()
    {
        let sr = Rect::new(seg_r.x + seg_pad + idx as f32 * half_w, seg_r.y + seg_pad, half_w, top_h - seg_pad * 2.0);
        let active = is_break == *seg_is_break;
        let bg_running = !active && inp.focus.mode_running(*seg_mode);
        let hov = !active && is_hovered(inp, sr);
        let srad = m.nested_r(ctl_rad, seg_pad);
        if active {
            let sc = if *seg_is_break { pal.amber } else { pal.accent };
            let sf = if sc.luminance() > 0.46 { Rgba::hex(0x0B0D12, 1.0) } else { Rgba::hex(0xFFFFFF, 1.0) };
            c.fill_rr(sr.x, sr.y, sr.w, sr.h, srad, sc.fade(alpha));
            c.draw_text(lbl, &f.ui_10, sr.x, sr.y, sr.w, sr.h, sf.fade(alpha), align_center(), None);
        } else {
            if hov {
                c.fill_rr(sr.x, sr.y, sr.w, sr.h, srad, Rgba::hex(0xFFFFFF, 0.06 * alpha));
            }
            c.draw_text(lbl, &f.ui_10, sr.x, sr.y, sr.w, sr.h, Rgba::hex(0xFFFFFF, (if hov { 0.88 } else { 0.50 }) * alpha), align_center(), None);
            if bg_running {
                let dcol = if *seg_is_break { pal.amber } else { pal.emerald };
                c.fill_circle(sr.x + 6.0, sr.y + sr.h * 0.5, 2.0, dcol.fade(alpha));
            }
        }
        hits.push(HitTarget { rect: sr, action: UiAction::FocusSetMode(*seg_is_break) });
    }

    // Right of Top Row: `Bar` / `Time` (Standard/Spacious) + Bell button
    let mut right_edge = lx + lw;
    if !m.is_compact() {
        let fp_lbl = if inp.cfg.focus_pill_liquid_bar { "Bar" } else { "Time" };
        let fp_w = (c.measure_text_width(fp_lbl, &f.ui_10) + 16.0).clamp(36.0, 50.0);
        let fp_r = Rect::new(right_edge - fp_w, top_y, fp_w, top_h);
        let fp_hov = is_hovered(inp, fp_r);
        let fp_on = inp.cfg.focus_pill_liquid_bar;
        c.fill_rr(
            fp_r.x,
            fp_r.y,
            fp_r.w,
            fp_r.h,
            ctl_rad,
            if fp_on { hero_accent.with_alpha((if fp_hov { 0.22 } else { 0.16 }) * alpha) } else { Rgba::hex(0xFFFFFF, (if fp_hov { 0.10 } else { 0.04 }) * alpha) },
        );
        if pal.border_level > 0 || fp_on {
            c.stroke_rr(fp_r.x, fp_r.y, fp_r.w, fp_r.h, ctl_rad, 0.9, if fp_on { hero_accent.with_alpha(0.36 * alpha) } else { Rgba::hex(0xFFFFFF, 0.10 * alpha) });
        }
        c.draw_text(fp_lbl, &f.ui_10, fp_r.x, fp_r.y, fp_r.w, fp_r.h, if fp_on { hero_accent } else { pal.text_muted }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: fp_r, action: UiAction::FocusTogglePillStyle });
        right_edge = fp_r.x - 5.0;
    }

    let bell_r = Rect::new(right_edge - top_h, top_y, top_h, top_h);
    let bell_hov = is_hovered(inp, bell_r);
    c.fill_rr(bell_r.x, bell_r.y, bell_r.w, bell_r.h, ctl_rad, Rgba::hex(0xFFFFFF, (if bell_hov { 0.11 } else if inp.cfg.focus_chime_enabled { 0.05 } else { 0.025 }) * alpha));
    if pal.border_level > 0 || bell_hov {
        c.stroke_rr(bell_r.x, bell_r.y, bell_r.w, bell_r.h, ctl_rad, 0.9, Rgba::hex(0xFFFFFF, (if bell_hov { 0.24 } else { 0.10 }) * alpha));
    }
    draw_focus_bell_glyph(
        c,
        bell_r.x + top_h * 0.5,
        bell_r.y + top_h * 0.5,
        inp.cfg.focus_chime_enabled,
        if inp.cfg.focus_chime_enabled { Rgba::hex(0xFFFFFF, (if bell_hov { 1.0 } else { 0.88 }) * alpha) } else { Rgba::hex(0xFFFFFF, 0.34 * alpha) },
        Rgba::hex(0xFFFFFF, 0.50 * alpha),
    );
    hits.push(HitTarget { rect: bell_r, action: UiAction::FocusToggleChime });

    // Bottom Row Geometry
    let bot_h = 26.0;
    let bot_y = left_r.y + left_r.h - pad - bot_h;
    let tag_row_h = if m.is_spacious() && !is_break { 22.0 } else { 0.0 };
    if tag_row_h > 0.0 {
        draw_spacious_focus_tag_row(c, inp, f, m, lx, bot_y - tag_row_h - 8.0, lw, tag_row_h, alpha, hits);
    }

    // ROW 2: UNCLIPPED OPTICAL TIMER + CLICKABLE TAG PILL + ETCHED METALLIC SCRUB BAR
    let mid_top = top_y + top_h + 7.0;
    let avail_mid_bot = bot_y - 10.0 - if tag_row_h > 0.0 { tag_row_h + 8.0 } else { 0.0 };
    let num_h = if m.is_compact() { 40.0 } else if m.is_spacious() { 50.0 } else { 46.0 };
    let scrub_zone_h = 24.0;
    let track_y = (avail_mid_bot - scrub_zone_h).max(mid_top + num_h + 4.0);
    let num_y = mid_top + ((track_y - mid_top - num_h - 4.0) * 0.45).max(0.0);

    let time_str = inp.focus.formatted();
    let hero_fmt = if time_str.len() > 5 { &f.focus_hero_hms } else { &f.focus_hero };
    c.draw_tracked_label(
        &time_str,
        hero_fmt,
        lx,
        num_y,
        (lw * 0.58).max(106.0),
        num_h,
        pal.text_primary.fade(alpha),
        align_left(),
        -0.6,
        None,
    );

    // Right of Timer: Tactile Clickable Tag Pill (clean, no redundant "25 min"!) + ETA when running
    let right_zone_x = lx + (lw * 0.56).max(108.0);
    let right_zone_w = (lx + lw - right_zone_x).max(66.0);
    if !is_break && !m.is_spacious() {
        let tag_lbl = inp.focus.current_tag();
        let pill_h = 20.0;
        let pill_w = (c.measure_text_width(tag_lbl, &f.ui_10) + 22.0).min(right_zone_w);
        let pill_r = Rect::new(lx + lw - pill_w, num_y + (num_h - pill_h) * 0.5 - if inp.focus.running { 7.0 } else { 0.0 }, pill_w, pill_h);
        let phov = can_dial && is_hovered(inp, pill_r);
        let prad = m.ctl_r(pill_h);
        c.fill_rr(pill_r.x, pill_r.y, pill_r.w, pill_r.h, prad, Rgba::hex(0xFFFFFF, (if phov { 0.11 } else { 0.05 }) * alpha));
        if pal.border_level > 0 || phov {
            c.stroke_rr(pill_r.x, pill_r.y, pill_r.w, pill_r.h, prad, 0.9, Rgba::hex(0xFFFFFF, (if phov { 0.26 } else { 0.10 }) * alpha));
        }
        let tdot = Rgba::hex(crate::focus::tag_color_hex(tag_lbl), 1.0);
        c.fill_circle(pill_r.x + 8.5, pill_r.y + pill_h * 0.5, 2.5, tdot.fade(alpha));
        c.draw_text(tag_lbl, &f.ui_10, pill_r.x + 15.0, pill_r.y, (pill_r.w - 18.0).max(20.0), pill_h, if phov { pal.text_primary } else { pal.text_secondary }.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
        if can_dial {
            hits.push(HitTarget { rect: pill_r, action: UiAction::FocusCycleTag });
        }
        if inp.focus.running {
            let eta_s = format!("Ends {}", inp.focus.eta_formatted(inp.cfg.use_24h_clock));
            c.draw_text(&eta_s, &f.mono_10, right_zone_x, pill_r.y + pill_h + 2.0, right_zone_w, 13.0, hero_accent.fade(alpha), align_right(), None);
        } else if inp.focus.has_elapsed() {
            c.draw_text("Paused", &f.mono_10, right_zone_x, pill_r.y + pill_h + 2.0, right_zone_w, 13.0, pal.text_secondary.fade(alpha), align_right(), None);
        }
    } else if inp.focus.running || inp.focus.has_elapsed() || inp.focus.finished {
        let (st_txt, st_col) = if inp.focus.finished {
            (if is_break { "Break done" } else { "Complete" }.to_string(), hero_accent)
        } else if inp.focus.running {
            (format!("Ends {}", inp.focus.eta_formatted(inp.cfg.use_24h_clock)), hero_accent)
        } else {
            ("Paused".to_string(), pal.text_secondary)
        };
        c.draw_text(&st_txt, &f.mono_10, right_zone_x, num_y + num_h * 0.5 - 7.0, right_zone_w, 14.0, st_col.fade(alpha), align_right(), None);
    } else if is_break {
        c.draw_text("Recovery", &f.ui_10, right_zone_x, num_y + num_h * 0.5 - 7.0, right_zone_w, 14.0, pal.amber.with_alpha(0.75 * alpha), align_right(), None);
    }

    // Sleek Horizontal Metallic Scrub Bar + Vertical White Caliper + 17 Etched Scale Ticks + 5m/60m/120m Numerals!
    let scrub_hit = Rect::new(lx - 3.0, track_y - 7.0, lw + 6.0, 24.0);
    let scrub_hov = can_dial && (is_hovered(inp, scrub_hit) || inp.dragging_focus_wheel);
    let frac = inp.focus_wheel_frac.clamp(0.0, 1.0);
    let th = if scrub_hov { 4.8 } else { 4.0 };
    let tr = th * 0.5;
    c.fill_rr(lx, track_y, lw, th, tr, Rgba::hex(0xFFFFFF, 0.11 * alpha));

    let fill_w = (lw * frac).clamp(0.0, lw);
    if fill_w > 1.0 {
        c.fill_rr(lx, track_y, fill_w.max(th), th, tr, hero_accent.with_alpha((0.88 + 0.12 * pulse) * alpha));
        let tip_x = (lx + fill_w).clamp(lx + 2.0, lx + lw - 2.0);
        let tip_cy = track_y + th * 0.5;
        let cap_w = 3.0;
        let cap_h = if scrub_hov { 14.5 } else { 12.0 };
        c.fill_radial_circle(tip_x, tip_cy, cap_h * 0.85, hero_accent.with_alpha(0.32 * alpha), hero_accent.with_alpha(0.0));
        c.fill_rr(tip_x - cap_w * 0.5, tip_cy - cap_h * 0.5, cap_w, cap_h, cap_w * 0.5, Rgba::hex(0xFFFFFF, 0.98 * alpha));
    }
    let tick_y0 = track_y + th + 4.5;
    let ticks = 17usize;
    for ti in 0..ticks {
        let tx = lx + (ti as f32 / (ticks - 1) as f32) * lw;
        let major = ti % 4 == 0;
        let tick_h = if major { 5.0 } else { 3.0 };
        let col = if major { Rgba::hex(0xFFFFFF, 0.28 * alpha) } else { Rgba::hex(0xFFFFFF, 0.11 * alpha) };
        c.draw_line(tx, tick_y0, tx, tick_y0 + tick_h, 1.0, col);
    }
    if !m.is_compact() && !is_break {
        let ny_lbl = tick_y0 + 5.0;
        let nc = Rgba::hex(0xFFFFFF, 0.26 * alpha);
        c.draw_text("5m", &f.mono_10, lx, ny_lbl, 26.0, 11.0, nc, align_left(), None);
        c.draw_text("60m", &f.mono_10, lx + lw * 0.5 - 16.0, ny_lbl, 32.0, 11.0, nc, align_center(), None);
        c.draw_text("120m", &f.mono_10, lx + lw - 34.0, ny_lbl, 34.0, 11.0, nc, align_right(), None);
    }
    if can_dial {
        hits.push(HitTarget { rect: scrub_hit, action: UiAction::FocusWheelDrag });
    }

    // ROW 3: BOTTOM ACTION BAR — Adaptive Hairline Chips | Sculpted Brushed Metallic Start/Pause Pill
    let (cta_lbl, cta_act, cta_is_pause) = if inp.focus.finished {
        if is_break { ("Focus", UiAction::FocusStartFresh, false) } else { ("5m Break", UiAction::FocusStartBreak, false) }
    } else if inp.focus.running {
        ("Pause", UiAction::FocusToggle, true)
    } else if inp.focus.has_elapsed() {
        ("Resume", UiAction::FocusToggle, false)
    } else {
        ("Start", UiAction::FocusToggle, false)
    };
    let cta_w = (c.measure_text_width(cta_lbl, &f.ui_11) + 32.0).clamp(68.0, 96.0);
    let cta_r = Rect::new(lx + lw - cta_w, bot_y, cta_w, bot_h);
    let cta_rad = m.ctl_r(bot_h);
    let cta_hov = is_hovered(inp, cta_r);
    c.fill_rr(cta_r.x, cta_r.y + 1.5, cta_r.w, cta_r.h, cta_rad, Rgba::hex(0x000000, 0.42 * alpha));
    c.fill_linear_rr(
        cta_r.x,
        cta_r.y,
        cta_r.w,
        cta_r.h,
        cta_rad,
        false,
        &[
            (0.0, if cta_hov { hero_accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.12) } else { hero_accent }.fade(alpha)),
            (1.0, hero_accent2.fade(alpha)),
        ],
    );
    if cta_r.w > cta_rad * 2.0 {
        c.draw_line(cta_r.x + cta_rad, cta_r.y + 1.0, cta_r.x + cta_r.w - cta_rad, cta_r.y + 1.0, 1.0, Rgba::hex(0xFFFFFF, 0.45 * alpha));
    }
    let icx = cta_r.x + 14.5;
    let icy = cta_r.y + bot_h * 0.5;
    if cta_is_pause {
        draw_pause_icon(c, icx, icy, 0.72, hero_ink.fade(alpha));
    } else {
        draw_play_icon(c, icx + 0.7, icy, 0.72, hero_ink.fade(alpha));
    }
    c.draw_text(cta_lbl, &f.ui_11, cta_r.x + 21.0, cta_r.y, (cta_r.w - 26.0).max(24.0), bot_h, hero_ink.fade(alpha), align_center(), None);
    hits.push(HitTarget { rect: cta_r, action: cta_act });

    let chips_avail_w = (cta_r.x - lx - 8.0).max(74.0);
    let cg = 4.5;
    if can_dial {
        let presets: &[u32] = if is_break {
            if m.is_compact() { &[5, 10, 15] } else { &[5, 10, 15, 20] }
        } else if m.is_compact() {
            &[15, 25, 45]
        } else if m.is_spacious() {
            &[15, 25, 45, 60, 90]
        } else {
            &[25, 45, 60, 90]
        };
        let n = presets.len() as f32;
        let cw = ((chips_avail_w - cg * (n - 1.0)) / n).clamp(28.0, 44.0);
        let cur_m = inp.focus.duration_mins();
        for (i, mins) in presets.iter().enumerate() {
            let pr = Rect::new(lx + i as f32 * (cw + cg), bot_y, cw, bot_h);
            let on = cur_m == *mins;
            let hov = is_hovered(inp, pr);
            c.fill_rr(pr.x, pr.y, pr.w, pr.h, cta_rad, if on { hero_accent.with_alpha(0.16 * alpha) } else { Rgba::hex(0xFFFFFF, (if hov { 0.08 } else { 0.03 }) * alpha) });
            if on || pal.border_level > 0 || hov {
                c.stroke_rr(pr.x, pr.y, pr.w, pr.h, cta_rad, 0.9, if on { hero_accent.with_alpha(0.75 * alpha) } else { Rgba::hex(0xFFFFFF, (if hov { 0.24 } else { 0.10 }) * alpha) });
            }
            c.draw_text(&format!("{}m", mins), &f.ui_10, pr.x, pr.y, pr.w, pr.h, if on { hero_accent } else { Rgba::hex(0xFFFFFF, if hov { 0.88 } else { 0.52 }) }.fade(alpha), align_center(), None);
            hits.push(HitTarget { rect: pr, action: UiAction::FocusPreset(*mins) });
        }
    } else if inp.focus.finished {
        let rr = Rect::new(lx, bot_y, 70.0_f32.min(chips_avail_w), bot_h);
        let hov = is_hovered(inp, rr);
        c.fill_rr(rr.x, rr.y, rr.w, rr.h, cta_rad, Rgba::hex(0xFFFFFF, (if hov { 0.10 } else { 0.04 }) * alpha));
        c.draw_text(if is_break { "Reset" } else { "Restart" }, &f.ui_10, rr.x, rr.y, rr.w, rr.h, Rgba::hex(0xFFFFFF, 0.88 * alpha), align_center(), None);
        hits.push(HitTarget { rect: rr, action: if is_break { UiAction::FocusReset } else { UiAction::FocusToggle } });
    } else {
        let ext_mins: u32 = if is_break { 1 } else { 5 };
        let items: Vec<(String, UiAction, bool)> = if is_break {
            vec![(format!("+{}m", ext_mins), UiAction::FocusExtend(ext_mins), true), ("Reset".to_string(), UiAction::FocusReset, true)]
        } else {
            vec![
                (format!("+{}m", ext_mins), UiAction::FocusExtend(ext_mins), true),
                ("Save".to_string(), UiAction::FocusLogEarly, inp.focus.can_log_early()),
                ("Reset".to_string(), UiAction::FocusReset, true),
            ]
        };
        let n = items.len().max(1) as f32;
        let slot_w = ((chips_avail_w - cg * (n - 1.0)) / n).clamp(34.0, 62.0);
        for (i, (lbl, act, enabled)) in items.into_iter().enumerate() {
            let ar = Rect::new(lx + i as f32 * (slot_w + cg), bot_y, slot_w, bot_h);
            let hov = enabled && is_hovered(inp, ar);
            c.fill_rr(ar.x, ar.y, ar.w, ar.h, cta_rad, Rgba::hex(0xFFFFFF, (if !enabled { 0.02 } else if hov { 0.10 } else { 0.04 }) * alpha));
            if pal.border_level > 0 || hov {
                c.stroke_rr(ar.x, ar.y, ar.w, ar.h, cta_rad, 0.9, Rgba::hex(0xFFFFFF, (if !enabled { 0.05 } else if hov { 0.24 } else { 0.10 }) * alpha));
            }
            c.draw_text(&lbl, &f.ui_10, ar.x, ar.y, ar.w, ar.h, Rgba::hex(0xFFFFFF, (if !enabled { 0.30 } else if hov { 0.96 } else { 0.74 }) * alpha), align_center(), None);
            if enabled {
                hits.push(HitTarget { rect: ar, action: act });
            }
        }
    }

    // =========================================================================
    // RIGHT BAY: PORSCHE SPORT CHRONO TELEMETRY BAY (24-SEGMENT GOAL RING + COMPACT 7-DAY RHYTHM!)
    // =========================================================================
    let rx = right_r.x + pad;
    let rw = (right_r.w - pad * 2.0).max(116.0);
    let today = inp.focus.today_summary();
    let streak = inp.focus.streak_days();
    let days = inp.focus.last_7_days();
    let week_total: u32 = days.iter().map(|(_, _, mins)| *mins).sum();
    let goal_mins = inp.cfg.focus_daily_goal_mins.max(30);
    let goal_frac = (today.total_mins as f32 / goal_mins as f32).clamp(0.0, 1.0);
    let goal_hit = today.total_mins >= goal_mins;

    let show_spacious_log = m.is_spacious() && inp.focus_selected_day.is_none() && right_r.h >= 245.0;
    let zone1_h = if show_spacious_log { 90.0 } else { ((right_r.h - pad * 2.0) * 0.50).clamp(80.0, 112.0) };

    if let Some(sel_idx) = inp.focus_selected_day {
        // DAY SESSION INSPECTOR
        let day = inp.focus.day_summary_for_chart_index(sel_idx);
        let hdr_lbl = format!("{} · {}", day.label.to_uppercase(), FocusEngine::format_minutes_human(day.total_mins));
        c.draw_tracked_label(&hdr_lbl, &f.focus_label, rx, top_y, rw - 52.0, 18.0, hero_accent.fade(alpha), align_left(), 0.75, f.ellipsis_ui_10.as_ref());
        let back_r = Rect::new(rx + rw - 48.0, top_y, 48.0, 18.0);
        let back_hov = is_hovered(inp, back_r);
        c.fill_rr(back_r.x, back_r.y, back_r.w, back_r.h, m.ctl_r(18.0), Rgba::hex(0xFFFFFF, (if back_hov { 0.12 } else { 0.05 }) * alpha));
        c.draw_text("Today", &f.ui_10, back_r.x, back_r.y, back_r.w, back_r.h, if back_hov { pal.text_primary } else { pal.text_secondary }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: back_r, action: UiAction::FocusClearDaySelection });

        let ly = top_y + 24.0;
        if day.sessions.is_empty() {
            c.draw_text("No completed sprints", &f.ui_11_reg, rx, ly + 12.0, rw, 18.0, pal.text_muted.fade(alpha), align_left(), None);
        } else {
            let max_rows = if m.is_spacious() { 3 } else { 2 };
            let rh = 20.0;
            for (ri, (mins, tag, ended_at)) in day.sessions.iter().rev().take(max_rows).enumerate() {
                let ry = ly + ri as f32 * rh;
                let tcol = Rgba::hex(crate::focus::tag_color_hex(tag), 1.0);
                c.fill_circle(rx + 3.5, ry + rh * 0.5, 2.4, tcol.fade(alpha));
                let item_txt = if tag.is_empty() { format!("{}m", mins) } else { format!("{}m  {}", mins, tag) };
                c.draw_text(&item_txt, &f.ui_11_reg, rx + 11.0, ry, (rw - 48.0).max(40.0), rh, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
                c.draw_text(ended_at, &f.mono_10, rx + rw - 36.0, ry, 36.0, rh, pal.text_muted.fade(alpha), align_right(), None);
            }
        }
    } else {
        // ZONE 1: TODAY + CLICKABLE MACHINED `Goal 2h` CHIP + 24-SEGMENT CHRONO GOAL RING!
        c.draw_tracked_label("TODAY", &f.focus_label, rx, top_y, 52.0, 18.0, pal.text_muted.fade(alpha), align_left(), 0.90, None);
        let goal_lbl = format!("Goal {}", FocusEngine::format_minutes_human(goal_mins));
        let gw = (c.measure_text_width(&goal_lbl, &f.ui_10) + 14.0).clamp(50.0, 76.0);
        let goal_r = Rect::new(rx + rw - gw, top_y, gw, 18.0);
        let goal_hov = is_hovered(inp, goal_r);
        let grad = m.ctl_r(18.0);
        c.fill_rr(goal_r.x, goal_r.y, goal_r.w, goal_r.h, grad, Rgba::hex(0xFFFFFF, (if goal_hov { 0.12 } else { 0.05 }) * alpha));
        if pal.border_level > 0 || goal_hov {
            c.stroke_rr(goal_r.x, goal_r.y, goal_r.w, goal_r.h, grad, 0.9, if goal_hov { hero_accent.with_alpha(0.65 * alpha) } else { Rgba::hex(0xFFFFFF, 0.11 * alpha) });
        }
        c.draw_text(&goal_lbl, &f.ui_10, goal_r.x, goal_r.y, goal_r.w, goal_r.h, if goal_hov { hero_accent } else { pal.text_secondary }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: goal_r, action: UiAction::FocusCycleGoal });

        let stage_y = top_y + 22.0;
        let stage_h = (zone1_h - 24.0).max(46.0);
        let ring_r = (stage_h * 0.43).clamp(19.0, 24.5);
        let ring_cx = rx + ring_r + 3.0;
        let ring_cy = stage_y + stage_h * 0.5;
        let ring_col = if goal_hit { pal.emerald } else { hero_accent };

        // Recessed inner chronograph dial dish + 24-segment LED radial gauge!
        c.fill_circle(ring_cx, ring_cy, ring_r - 3.5, Rgba::hex(0x07090D, alpha));
        c.draw_segmented_ring(
            ring_cx,
            ring_cy,
            ring_r,
            24,
            goal_frac * 100.0,
            2.4,
            ring_col.fade(alpha),
            Rgba::hex(0xFFFFFF, 0.11 * alpha),
            ring_col.with_alpha(0.20 * alpha),
        );
        let pct_s = format!("{}%", (goal_frac * 100.0).round() as u32);
        c.draw_text(&pct_s, &f.mono_10, ring_cx - ring_r, ring_cy - 8.0, ring_r * 2.0, 16.0, if goal_hit { pal.emerald } else { pal.text_primary }.fade(alpha), align_center(), None);

        let mx = ring_cx + ring_r + 12.0;
        let mw = (rx + rw - mx).max(52.0);
        let my = ring_cy - 23.0;
        let today_str = FocusEngine::format_minutes_human(today.total_mins);
        c.draw_text(&today_str, &f.focus_metric, mx, my, mw, 22.0, pal.text_primary.fade(alpha), align_left(), None);
        let sp_n = today.sessions.len();
        let sp_s = if sp_n > 0 {
            format!("{} {}", sp_n, if sp_n == 1 { "sprint" } else { "sprints" })
        } else {
            "Ready to focus".to_string()
        };
        c.draw_text(&sp_s, &f.ui_11_reg, mx, my + 21.0, mw, 14.0, pal.text_secondary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
        let meta_s = if streak > 0 {
            if m.is_spacious() {
                if let Some(d) = inp.focus.delta_vs_yesterday() {
                    let sign = if d >= 0 { "+" } else { "−" };
                    format!("{}d streak · {}{}m", streak, sign, d.unsigned_abs())
                } else {
                    format!("{}d streak", streak)
                }
            } else {
                format!("{}d streak", streak)
            }
        } else if let Some(d) = inp.focus.delta_vs_yesterday() {
            if d > 0 { format!("+{}m vs yest", d) } else if d < 0 { format!("−{}m vs yest", -d) } else { "Even vs yest".to_string() }
        } else {
            inp.focus.current_tag().to_string()
        };
        c.draw_text(&meta_s, &f.ui_10, mx, my + 35.0, mw, 13.0, if streak > 0 { pal.emerald } else { pal.text_muted }.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
    }

    // Machined double bevel divider
    let div_y = top_y + zone1_h;
    c.draw_line(rx, div_y, rx + rw, div_y, 1.0, Rgba::hex(0x000000, 0.50 * alpha));
    c.draw_line(rx, div_y + 1.0, rx + rw, div_y + 1.0, 1.0, Rgba::hex(0xFFFFFF, 0.07 * alpha));

    // ZONE 2: COMPACT 7-DAY MACHINED RHYTHM STRIP (NO 136px EMPTY BLACK TRENCHES!)
    let z2_y = div_y + 8.0;
    let z2_hdr_h = 14.0;
    let bar_top = z2_y + z2_hdr_h + 6.0;
    let day_lbl_h = 14.0;
    let bar_area_h = if show_spacious_log {
        36.0
    } else {
        (right_r.y + right_r.h - pad - day_lbl_h - 5.0 - bar_top).clamp(26.0, 44.0)
    };
    let base_y = bar_top + bar_area_h;
    let col_w = rw / 7.0;
    let max_m = days.iter().map(|(_, _, v)| *v).max().unwrap_or(0).max(goal_mins).max(45) as f32;

    let mut hovered_day: Option<usize> = None;
    for i in 0..7 {
        if is_hovered(inp, Rect::new(rx + i as f32 * col_w, bar_top - 3.0, col_w, bar_area_h + day_lbl_h + 8.0)) {
            hovered_day = Some(i);
        }
    }

    c.draw_tracked_label("7 DAYS", &f.focus_label, rx, z2_y, 54.0, z2_hdr_h, pal.text_muted.fade(alpha), align_left(), 0.85, None);
    let stat_idx = hovered_day.or(inp.focus_selected_day);
    let (r_stat, r_col) = if let Some(hi) = stat_idx {
        let (_, ref short_day, mins) = days[hi];
        let dlbl = if hi == 6 { "Today" } else { short_day.as_str() };
        (format!("{} · {}", dlbl, FocusEngine::format_minutes_human(mins)), if mins >= goal_mins { pal.emerald } else { hero_accent })
    } else {
        (FocusEngine::format_minutes_human(week_total), pal.text_secondary)
    };
    c.draw_text(&r_stat, &f.mono_10, rx + rw - 88.0, z2_y, 88.0, z2_hdr_h, r_col.fade(alpha), align_right(), None);

    // Clean baseline hairline + subtle dashed daily goal line
    c.draw_line(rx, base_y, rx + rw, base_y, 1.0, Rgba::hex(0xFFFFFF, 0.11 * alpha));
    let goal_ratio = (goal_mins as f32 / max_m).clamp(0.22, 0.92);
    let goal_y = bar_top + bar_area_h * (1.0 - goal_ratio);
    c.draw_dashed_line(rx, goal_y, rx + rw, goal_y, 3.0, 3.5, 1.0, Rgba::hex(0xFFFFFF, 0.13 * alpha));

    let bar_w = (col_w * 0.44).clamp(8.5, 12.0);
    for (i, (lbl, _, mins)) in days.iter().enumerate() {
        let bx = rx + i as f32 * col_w;
        let col_hit = Rect::new(bx, bar_top - 3.0, col_w, bar_area_h + day_lbl_h + 8.0);
        let is_hov = hovered_day == Some(i);
        let is_sel = inp.focus_selected_day == Some(i);
        let is_today = i == 6;
        let hit_goal = *mins >= goal_mins;
        let bar_x = (bx + (col_w - bar_w) * 0.5).round();

        if is_hov || is_sel {
            c.fill_rr(bx + 1.5, bar_top - 2.0, col_w - 3.0, bar_area_h + day_lbl_h + 5.0, 5.0, Rgba::hex(0xFFFFFF, 0.05 * alpha));
        }

        if *mins > 0 {
            let bh = ((*mins as f32 / max_m).clamp(0.0, 1.0) * bar_area_h).clamp(6.0, bar_area_h);
            let by_col = base_y - bh;
            let (top_c, bot_c, cap_c) = if hit_goal {
                (pal.emerald.with_alpha(0.92 * alpha), pal.emerald.with_alpha(0.28 * alpha), Rgba::hex(0xFFFFFF, 0.90 * alpha))
            } else if is_today || is_sel || is_hov {
                (hero_accent.with_alpha(0.92 * alpha), hero_accent.with_alpha(0.28 * alpha), Rgba::hex(0xFFFFFF, 0.96 * alpha))
            } else {
                (Rgba::hex(0xD2DAE8, 0.62 * alpha), Rgba::hex(0xD2DAE8, 0.16 * alpha), Rgba::hex(0xFFFFFF, 0.72 * alpha))
            };
            c.fill_linear_rr(bar_x, by_col, bar_w, bh, 2.5, false, &[(0.0, top_c), (1.0, bot_c)]);
            c.fill_rr(bar_x, by_col, bar_w, 1.8, 0.9, cap_c);
        } else {
            // Calm, intentional 10x3px resting machined metallic baseline tick (ZERO giant hollow cages!)
            let tick_c = if is_today || is_sel || is_hov {
                hero_accent.with_alpha(0.52 * alpha)
            } else {
                Rgba::hex(0xFFFFFF, 0.16 * alpha)
            };
            c.fill_rr(bar_x, base_y - 3.0, bar_w, 3.0, 1.5, tick_c);
        }

        // Day initial below; Today/Selected gets crisp rounded highlight cap!
        let ly = base_y + 4.0;
        if is_today || is_sel {
            let cap_w = 16.0_f32.min(col_w - 2.0);
            c.fill_rr(bx + (col_w - cap_w) * 0.5, ly, cap_w, day_lbl_h, 4.0, hero_accent.with_alpha(0.20 * alpha));
        }
        c.draw_text(
            lbl,
            if is_today || is_sel { &f.ui_10 } else { &f.focus_label },
            bx,
            ly,
            col_w,
            day_lbl_h,
            if is_today || is_sel || is_hov { Rgba::hex(0xFFFFFF, alpha) } else { pal.text_muted.fade(alpha) },
            align_center(),
            None,
        );
        hits.push(HitTarget { rect: col_hit, action: UiAction::FocusDayBar(i as u8) });
    }

    // ZONE 3 (SPACIOUS ONLY): LIVE TODAY'S SESSION LOG!
    if show_spacious_log {
        let z3_div = base_y + day_lbl_h + 10.0;
        let z3_rem = (right_r.y + right_r.h - pad - z3_div).max(0.0);
        if z3_rem >= 42.0 {
            c.draw_line(rx, z3_div, rx + rw, z3_div, 1.0, Rgba::hex(0x000000, 0.48 * alpha));
            c.draw_line(rx, z3_div + 1.0, rx + rw, z3_div + 1.0, 1.0, Rgba::hex(0xFFFFFF, 0.07 * alpha));
            c.draw_tracked_label("SESSIONS", &f.focus_label, rx, z3_div + 6.0, rw, 13.0, pal.text_muted.fade(alpha), align_left(), 0.85, None);
            let sy = z3_div + 21.0;
            if today.sessions.is_empty() {
                c.draw_text("Complete a sprint to log it here", &f.ui_10, rx, sy + 4.0, rw, 16.0, pal.text_muted.with_alpha(0.75 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
            } else {
                for (ri, (mins, tag, ended_at)) in today.sessions.iter().rev().take(2).enumerate() {
                    let ry = sy + ri as f32 * 18.0;
                    let tcol = Rgba::hex(crate::focus::tag_color_hex(tag), 1.0);
                    c.fill_circle(rx + 3.5, ry + 8.5, 2.2, tcol.fade(alpha));
                    let row_s = if tag.is_empty() { format!("{}m sprint", mins) } else { format!("{}m  {}", mins, tag) };
                    c.draw_text(&row_s, &f.ui_10, rx + 11.0, ry, (rw - 46.0).max(40.0), 17.0, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
                    c.draw_text(ended_at, &f.mono_10, rx + rw - 34.0, ry, 34.0, 17.0, pal.text_muted.fade(alpha), align_right(), None);
                }
            }
        }
    }
}

/// Bespoke #1 Sapphire HUD Satin Focus Tab (Preserves Prototype #1 Fluid Glass Tubes + Unclipped Hero + Polished Insights!)
fn draw_tab_focus_liquid_glass(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;
    let gap = m.gap;
    let pad = if m.is_compact() { 10.0 } else { 12.0 };
    let is_break = inp.focus.is_break();
    let hero_accent = if inp.focus.finished {
        if is_break { pal.amber } else { pal.emerald }
    } else if is_break {
        pal.amber
    } else if pal.is_chromatic_accent {
        pal.accent
    } else {
        Rgba::hex(0xFFFFFF, 1.0)
    };
    let hero_ink = if hero_accent.luminance() > 0.46 {
        Rgba::hex(0x090B10, 1.0)
    } else {
        Rgba::hex(0xFFFFFF, 1.0)
    };
    let can_dial = !inp.focus.running && !inp.focus.has_elapsed() && !inp.focus.finished;
    let pulse = if inp.focus.running { inp.focus_pulse } else { 0.0 };

    let left_ratio = if m.is_compact() { 0.60 } else if m.is_spacious() { 0.55 } else { 0.585 };
    let left_w = ((body.w - gap) * left_ratio).round();
    let right_x = body.x + left_w + gap;
    let right_w = (body.w - left_w - gap).max(140.0);
    let left_r = Rect::new(body.x, body.y, left_w, body.h);
    let right_r = Rect::new(right_x, body.y, right_w, body.h);

    let left_tint = if let Some(wt) = inp.focus_finish_wave {
        let env = (1.0 - wt).clamp(0.0, 1.0);
        Some(hero_accent.with_alpha(0.35 + 0.55 * env))
    } else if is_break {
        Some(pal.amber)
    } else if pal.is_chromatic_accent {
        Some(pal.accent)
    } else if inp.focus.running {
        Some(Rgba::hex(0xDCEBFF, 1.0))
    } else {
        None
    };
    draw_surface_card(c, pal, left_r, cr, false, left_tint, alpha);
    draw_surface_card(c, pal, right_r, cr, false, None, alpha);

    let lx = left_r.x + pad;
    let lw = (left_r.w - pad * 2.0).max(130.0);
    let top_y = left_r.y + pad - 1.0;
    let top_h = 23.0;

    // ROW 1: Frosted Segmented Pill (`Focus` | `Break`) + Circular Bell Orb + `Bar` / `Time` capsule
    let seg_w = if m.is_compact() { 98.0 } else { 106.0 };
    let seg_r = Rect::new(lx, top_y, seg_w, top_h);
    let seg_rad = top_h * 0.5;
    c.fill_rr(seg_r.x, seg_r.y, seg_r.w, seg_r.h, seg_rad, Rgba::hex(0xFFFFFF, 0.105 * alpha));
    if pal.border_level > 0 {
        c.stroke_rr(seg_r.x, seg_r.y, seg_r.w, seg_r.h, seg_rad, 0.85, Rgba::hex(0xFFFFFF, 0.12 * alpha));
    }

    let seg_pad = 2.0;
    let half_w = (seg_r.w - seg_pad * 2.0) * 0.5;
    for (idx, (lbl, seg_is_break, seg_mode)) in [
        ("Focus", false, crate::focus::FocusMode::Focus),
        ("Break", true, crate::focus::FocusMode::Break),
    ]
    .iter()
    .enumerate()
    {
        let sr = Rect::new(seg_r.x + seg_pad + idx as f32 * half_w, seg_r.y + seg_pad, half_w, top_h - seg_pad * 2.0);
        let active = is_break == *seg_is_break;
        let bg_running = !active && inp.focus.mode_running(*seg_mode);
        let hov = !active && is_hovered(inp, sr);
        if active {
            let pill_col = if *seg_is_break { pal.amber } else if pal.is_chromatic_accent { pal.accent } else { Rgba::hex(0xFFFFFF, 1.0) };
            let pill_fg = if pill_col.luminance() > 0.46 { Rgba::hex(0x090B10, 1.0) } else { Rgba::hex(0xFFFFFF, 1.0) };
            c.fill_rr(sr.x, sr.y, sr.w, sr.h, sr.h * 0.5, pill_col.fade(alpha));
            c.draw_text(lbl, &f.ui_10, sr.x, sr.y, sr.w, sr.h, pill_fg.fade(alpha), align_center(), None);
        } else {
            if hov {
                c.fill_rr(sr.x, sr.y, sr.w, sr.h, sr.h * 0.5, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            c.draw_text(lbl, &f.ui_10, sr.x, sr.y, sr.w, sr.h, Rgba::hex(0xFFFFFF, (if hov { 0.94 } else { 0.66 }) * alpha), align_center(), None);
            if bg_running {
                let dcol = if *seg_is_break { pal.amber } else { hero_accent };
                c.fill_circle(sr.x + sr.w - 5.0, sr.y + 4.5, 2.0, dcol.fade(alpha));
            }
        }
        hits.push(HitTarget { rect: sr, action: UiAction::FocusSetMode(*seg_is_break) });
    }

    let mut right_edge = lx + lw;
    if !m.is_compact() {
        let fp_lbl = if inp.cfg.focus_pill_liquid_bar { "Bar" } else { "Time" };
        let fp_w = (c.measure_text_width(fp_lbl, &f.ui_10) + 16.0).clamp(38.0, 52.0);
        let fp_r = Rect::new(right_edge - fp_w, top_y, fp_w, top_h);
        let fp_hov = is_hovered(inp, fp_r);
        let fp_on = inp.cfg.focus_pill_liquid_bar;
        c.fill_rr(
            fp_r.x,
            fp_r.y,
            fp_r.w,
            fp_r.h,
            fp_r.h * 0.5,
            if fp_on {
                if pal.is_chromatic_accent { pal.accent.with_alpha((if fp_hov { 0.28 } else { 0.20 }) * alpha) } else { Rgba::hex(0xFFFFFF, (if fp_hov { 0.24 } else { 0.16 }) * alpha) }
            } else {
                Rgba::hex(0xFFFFFF, (if fp_hov { 0.16 } else { 0.095 }) * alpha)
            },
        );
        if pal.border_level > 0 || fp_hov {
            c.stroke_rr(fp_r.x, fp_r.y, fp_r.w, fp_r.h, fp_r.h * 0.5, 0.85, Rgba::hex(0xFFFFFF, (if fp_on || fp_hov { 0.24 } else { 0.12 }) * alpha));
        }
        c.draw_text(fp_lbl, &f.ui_10, fp_r.x, fp_r.y, fp_r.w, fp_r.h, Rgba::hex(0xFFFFFF, (if fp_on || fp_hov { 0.96 } else { 0.74 }) * alpha), align_center(), None);
        hits.push(HitTarget { rect: fp_r, action: UiAction::FocusTogglePillStyle });
        right_edge = fp_r.x - 6.0;
    }

    let bell_d = top_h;
    let chime_r = Rect::new(right_edge - bell_d, top_y, bell_d, bell_d);
    let chime_hov = is_hovered(inp, chime_r);
    c.fill_circle(chime_r.x + bell_d * 0.5, chime_r.y + bell_d * 0.5, bell_d * 0.5, Rgba::hex(0xFFFFFF, (if chime_hov { 0.19 } else { 0.10 }) * alpha));
    if pal.border_level > 0 || chime_hov {
        c.stroke_circle(chime_r.x + bell_d * 0.5, chime_r.y + bell_d * 0.5, bell_d * 0.5, 0.85, Rgba::hex(0xFFFFFF, (if chime_hov { 0.28 } else { 0.12 }) * alpha));
    }
    draw_focus_bell_glyph(
        c,
        chime_r.x + bell_d * 0.5,
        chime_r.y + bell_d * 0.5,
        inp.cfg.focus_chime_enabled,
        if inp.cfg.focus_chime_enabled { Rgba::hex(0xFFFFFF, (if chime_hov { 1.0 } else { 0.86 }) * alpha) } else { Rgba::hex(0xFFFFFF, 0.42 * alpha) },
        Rgba::hex(0xFFFFFF, 0.58 * alpha),
    );
    hits.push(HitTarget { rect: chime_r, action: UiAction::FocusToggleChime });

    // Bottom Presets / Vernier / Spacious Tag Row Geometry
    let preset_h = 24.0;
    let preset_y = left_r.y + left_r.h - pad - preset_h;
    let tag_row_h = if m.is_spacious() && !is_break { 22.0 } else { 0.0 };
    if tag_row_h > 0.0 {
        draw_spacious_focus_tag_row(c, inp, f, m, lx, preset_y - tag_row_h - 7.0, lw, tag_row_h, alpha, hits);
    }
    let vernier_h = 15.0;
    let vernier_y = preset_y - vernier_h - 9.0 - if tag_row_h > 0.0 { tag_row_h + 7.0 } else { 0.0 };
    let vernier_hit = Rect::new(lx - 4.0, vernier_y - 6.0, lw + 8.0, vernier_h + 10.0);
    let vernier_hov = can_dial && (is_hovered(inp, vernier_hit) || inp.dragging_focus_wheel);

    // ROW 2: HORIZONTAL HERO STAGE (Unclipped Optical Timer + Refined Tag Subtitle | Pure White/Accent Pill CTA!)
    let stage_top = top_y + top_h + 5.0;
    let stage_h = (vernier_y - stage_top - 5.0).max(50.0);
    let stage_cy = stage_top + stage_h * 0.5;

    let (cta_lbl, cta_act, cta_is_pause) = if inp.focus.finished {
        if is_break { ("Focus", UiAction::FocusStartFresh, false) } else { ("5m Break", UiAction::FocusStartBreak, false) }
    } else if inp.focus.running {
        ("Pause", UiAction::FocusToggle, true)
    } else if inp.focus.has_elapsed() {
        ("Resume", UiAction::FocusToggle, false)
    } else {
        ("Start", UiAction::FocusToggle, false)
    };
    let cta_h = if m.is_compact() { 30.0 } else { 34.0 };
    let cta_w = (c.measure_text_width(cta_lbl, &f.ui_12) + 36.0).clamp(76.0, 104.0);
    let cta_r = Rect::new(lx + lw - cta_w, stage_cy - cta_h * 0.5, cta_w, cta_h);
    let cta_rad = cta_h * 0.5;
    let cta_hov = is_hovered(inp, cta_r);

    c.fill_rr(cta_r.x, cta_r.y + 2.0, cta_r.w, cta_r.h, cta_rad, Rgba::hex(0x000000, 0.28 * alpha));
    let cta_bg = if cta_hov { hero_accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14) } else { hero_accent };
    c.fill_rr(cta_r.x, cta_r.y, cta_r.w, cta_r.h, cta_rad, cta_bg.fade(alpha));
    if cta_r.w > cta_rad * 1.4 {
        c.draw_fading_hline(cta_r.x + cta_rad * 0.55, cta_r.y + 1.0, cta_r.w - cta_rad * 1.1, 1.0, Rgba::hex(0xFFFFFF, 0.52 * alpha));
    }
    let ico_cx = cta_r.x + 16.0;
    let ico_cy = cta_r.y + cta_h * 0.5;
    if cta_is_pause {
        draw_pause_icon(c, ico_cx, ico_cy, 0.78, hero_ink.fade(alpha));
    } else {
        draw_play_icon(c, ico_cx + 0.8, ico_cy, 0.78, hero_ink.fade(alpha));
    }
    c.draw_text(cta_lbl, &f.ui_12, cta_r.x + 24.0, cta_r.y, (cta_r.w - 30.0).max(24.0), cta_h, hero_ink.fade(alpha), align_center(), None);
    hits.push(HitTarget { rect: cta_r, action: cta_act });

    let timer_w = (cta_r.x - lx - 10.0).max(86.0);
    let time_str = inp.focus.formatted();
    let hero_fmt = if time_str.len() > 5 { &f.focus_hero_hms } else { &f.focus_hero };
    let num_h = if m.is_compact() { 40.0 } else if m.is_spacious() { 50.0 } else { 44.0 };
    let sub_h = 15.0;
    let num_y = stage_cy - (num_h + sub_h) * 0.5;
    c.draw_tracked_label(&time_str, hero_fmt, lx, num_y, timer_w, num_h, Rgba::hex(0xFFFFFF, alpha), align_left(), -0.6, None);

    // Clean, human subtitle (kills "VERNIER SCRUB" jargon — shows Tag dot + Tag name, or "Drag to dial" while scrubbing!)
    let sub_r = Rect::new(lx, num_y + num_h - 1.0, timer_w, sub_h);
    let sub_hov = !is_break && can_dial && is_hovered(inp, sub_r);
    if inp.focus.finished {
        c.draw_text(if is_break { "Break complete" } else { "Session complete" }, &f.ui_11_reg, sub_r.x, sub_r.y, sub_r.w, sub_r.h, hero_accent.fade(alpha), align_left(), None);
    } else if inp.focus.running {
        let s = format!("{} · Ends {}", if is_break { "Break" } else { inp.focus.current_tag() }, inp.focus.eta_formatted(inp.cfg.use_24h_clock));
        c.draw_text(&s, &f.ui_11_reg, sub_r.x, sub_r.y, sub_r.w, sub_r.h, hero_accent.with_alpha(0.90 * alpha), align_left(), f.ellipsis_ui_11.as_ref());
    } else if inp.focus.has_elapsed() {
        c.draw_text("Paused", &f.ui_11_reg, sub_r.x, sub_r.y, sub_r.w, sub_r.h, Rgba::hex(0xFFFFFF, 0.74 * alpha), align_left(), None);
    } else if vernier_hov {
        c.draw_text("Drag to adjust duration", &f.ui_11_reg, sub_r.x, sub_r.y, sub_r.w, sub_r.h, hero_accent.fade(alpha), align_left(), None);
    } else if is_break {
        c.draw_text("Recovery break", &f.ui_11_reg, sub_r.x, sub_r.y, sub_r.w, sub_r.h, pal.amber.with_alpha(0.84 * alpha), align_left(), None);
    } else {
        let tag = inp.focus.current_tag();
        let tdot = Rgba::hex(crate::focus::tag_color_hex(tag), 1.0);
        c.fill_circle(sub_r.x + 3.5, sub_r.y + sub_h * 0.5, 2.5, tdot.fade(alpha));
        c.draw_text(tag, &f.ui_11_reg, sub_r.x + 11.0, sub_r.y, (sub_r.w - 11.0).max(30.0), sub_r.h, Rgba::hex(0xFFFFFF, (if sub_hov { 0.96 } else { 0.74 }) * alpha), align_left(), f.ellipsis_ui_11.as_ref());
        hits.push(HitTarget { rect: sub_r, action: UiAction::FocusCycleTag });
    }

    // ROW 3: EXACT PROTOTYPE 25-TICK PURE VERNIER CALIPER STRIP
    let frac = inp.focus_wheel_frac.clamp(0.0, 1.0);
    let tick_base_y = vernier_y + vernier_h;
    let tick_w = 1.6;
    for i in 0..=24usize {
        let tf = i as f32 / 24.0;
        let tx = lx + tf * lw;
        let is_major = i % 6 == 0;
        let is_mid = i % 3 == 0;
        let th = if is_major { 12.0 } else if is_mid { 7.5 } else { 4.2 };
        let lit = tf <= frac + 0.008;
        let tcol = if lit {
            hero_accent.with_alpha((if is_major { 0.96 } else if is_mid { 0.80 } else { 0.62 } + 0.04 * pulse).min(1.0) * alpha)
        } else {
            Rgba::hex(0xFFFFFF, (if is_major { 0.34 } else if is_mid { 0.24 } else { 0.16 }) * alpha)
        };
        c.fill_rr(tx - tick_w * 0.5, tick_base_y - th, tick_w, th, tick_w * 0.5, tcol);
    }
    if vernier_hov {
        let kx = (lx + lw * frac).clamp(lx, lx + lw);
        c.fill_radial_circle(kx, tick_base_y - 6.0, 9.0, hero_accent.with_alpha(0.32 * alpha), hero_accent.with_alpha(0.0));
        c.fill_circle(kx, tick_base_y - 6.0, 3.4, Rgba::hex(0xFFFFFF, 0.98 * alpha));
    }
    if can_dial {
        hits.push(HitTarget { rect: vernier_hit, action: UiAction::FocusWheelDrag });
    }

    // ROW 4: ADAPTIVE CAPSULE PRESET PILLS (`3 Compact / 4 Standard / 5 Spacious`)
    let p_gap = 6.0;
    if can_dial {
        let presets: &[u32] = if is_break {
            if m.is_compact() { &[5, 10, 15] } else { &[5, 10, 15, 20] }
        } else if m.is_compact() {
            &[15, 25, 45]
        } else if m.is_spacious() {
            &[15, 25, 45, 60, 90]
        } else {
            &[25, 45, 60, 90]
        };
        let n = presets.len() as f32;
        let slot_w = (lw - p_gap * (n - 1.0)) / n;
        for (i, &mins) in presets.iter().enumerate() {
            let pr = Rect::new(lx + i as f32 * (slot_w + p_gap), preset_y, slot_w, preset_h);
            let active = inp.focus.duration_secs == mins * 60;
            let hov = !active && is_hovered(inp, pr);
            let prad = pr.h * 0.5;
            let bg = if active {
                if pal.is_chromatic_accent || is_break { hero_accent.with_alpha(0.26 * alpha) } else { Rgba::hex(0xFFFFFF, 0.22 * alpha) }
            } else if hov {
                Rgba::hex(0xFFFFFF, 0.16 * alpha)
            } else {
                Rgba::hex(0xFFFFFF, 0.095 * alpha)
            };
            c.fill_rr(pr.x, pr.y, pr.w, pr.h, prad, bg);
            if active && pal.border_level > 0 {
                c.stroke_rr(pr.x, pr.y, pr.w, pr.h, prad, 1.0, hero_accent.with_alpha(0.52 * alpha));
            }
            c.draw_text(&format!("{}m", mins), if active { &f.ui_11 } else { &f.ui_11_reg }, pr.x, pr.y, pr.w, pr.h, Rgba::hex(0xFFFFFF, (if active { 1.0 } else if hov { 0.94 } else { 0.74 }) * alpha), align_center(), None);
            hits.push(HitTarget { rect: pr, action: UiAction::FocusPreset(mins) });
        }
    } else if inp.focus.finished {
        let rr = Rect::new(lx, preset_y, 78.0, preset_h);
        let hov = is_hovered(inp, rr);
        c.fill_rr(rr.x, rr.y, rr.w, rr.h, rr.h * 0.5, Rgba::hex(0xFFFFFF, (if hov { 0.18 } else { 0.10 }) * alpha));
        c.draw_text(if is_break { "Reset" } else { "Restart" }, &f.ui_11, rr.x, rr.y, rr.w, rr.h, Rgba::hex(0xFFFFFF, 0.92 * alpha), align_center(), None);
        hits.push(HitTarget { rect: rr, action: if is_break { UiAction::FocusReset } else { UiAction::FocusToggle } });
    } else {
        let ext_mins: u32 = if is_break { 1 } else { 5 };
        let items: Vec<(String, UiAction, bool)> = if is_break {
            vec![(format!("+{}m", ext_mins), UiAction::FocusExtend(ext_mins), true), ("Reset".to_string(), UiAction::FocusReset, true)]
        } else {
            vec![
                (format!("+{}m", ext_mins), UiAction::FocusExtend(ext_mins), true),
                ("Save".to_string(), UiAction::FocusLogEarly, inp.focus.can_log_early()),
                ("Reset".to_string(), UiAction::FocusReset, true),
            ]
        };
        let n = items.len().max(1) as f32;
        let slot_w = (lw - p_gap * (n - 1.0)) / n;
        for (i, (lbl, act, enabled)) in items.into_iter().enumerate() {
            let ar = Rect::new(lx + i as f32 * (slot_w + p_gap), preset_y, slot_w, preset_h);
            let hov = enabled && is_hovered(inp, ar);
            c.fill_rr(ar.x, ar.y, ar.w, ar.h, ar.h * 0.5, Rgba::hex(0xFFFFFF, (if !enabled { 0.05 } else if hov { 0.18 } else { 0.10 }) * alpha));
            c.draw_text(&lbl, &f.ui_11_reg, ar.x, ar.y, ar.w, ar.h, Rgba::hex(0xFFFFFF, (if !enabled { 0.36 } else if hov { 1.0 } else { 0.84 }) * alpha), align_center(), None);
            if enabled {
                hits.push(HitTarget { rect: ar, action: act });
            }
        }
    }

    // =========================================================================
    // RIGHT CARD: SAPPHIRE FOCUS INSIGHTS (Visible Goal Pill + Goal Hairline + 7 Fluid Glass Tubes!)
    // =========================================================================
    let rx = right_r.x + pad;
    let rw = (right_r.w - pad * 2.0).max(100.0);
    let today = inp.focus.today_summary();
    let streak = inp.focus.streak_days();
    let days = inp.focus.last_7_days();
    let week_total: u32 = days.iter().map(|(_, _, mins)| *mins).sum();
    let goal_mins = inp.cfg.focus_daily_goal_mins.max(30);
    let goal_frac = (today.total_mins as f32 / goal_mins as f32).clamp(0.0, 1.0);
    let goal_hit = today.total_mins >= goal_mins;

    // Row 1: Tracked `INSIGHTS` left + visible clickable frosted `Goal 2h` pill right!
    let ihdr_h = 18.0;
    c.draw_tracked_label("INSIGHTS", &f.focus_label, rx, top_y, 64.0, ihdr_h, Rgba::hex(0xFFFFFF, 0.64 * alpha), align_left(), 0.85, None);
    let goal_lbl = format!("Goal {}", FocusEngine::format_minutes_human(goal_mins));
    let gw = (c.measure_text_width(&goal_lbl, &f.ui_10) + 14.0).clamp(50.0, 76.0);
    let goal_r = Rect::new(rx + rw - gw, top_y, gw, ihdr_h);
    let goal_hov = is_hovered(inp, goal_r);
    c.fill_rr(goal_r.x, goal_r.y, goal_r.w, goal_r.h, ihdr_h * 0.5, Rgba::hex(0xFFFFFF, (if goal_hov { 0.18 } else { 0.095 }) * alpha));
    if pal.border_level > 0 || goal_hov {
        c.stroke_rr(goal_r.x, goal_r.y, goal_r.w, goal_r.h, ihdr_h * 0.5, 0.85, Rgba::hex(0xFFFFFF, (if goal_hov { 0.34 } else { 0.14 }) * alpha));
    }
    c.draw_text(&goal_lbl, &f.ui_10, goal_r.x, goal_r.y, goal_r.w, goal_r.h, if goal_hov { Rgba::hex(0xFFFFFF, alpha) } else { hero_accent.with_alpha(0.90 * alpha) }, align_center(), None);
    hits.push(HitTarget { rect: goal_r, action: UiAction::FocusCycleGoal });

    // Row 2: Inset Sapphire `surfaceContainer` Summary Sub-Card + 2.5px Daily Goal Hairline!
    let sub_y = top_y + ihdr_h + 7.0;
    let sub_h = 46.0;
    let sub_r = Rect::new(rx, sub_y, rw, sub_h);
    let sub_rad = m.nested_r(cr, 4.0);
    c.fill_rr(sub_r.x, sub_r.y, sub_r.w, sub_r.h, sub_rad, Rgba::hex(0xFFFFFF, 0.058 * alpha));
    if pal.border_level > 0 {
        c.stroke_rr(sub_r.x, sub_r.y, sub_r.w, sub_r.h, sub_rad, 0.9, Rgba::hex(0xFFFFFF, 0.10 * alpha));
    }

    let sp = 9.0;
    if let Some(sel_idx) = inp.focus_selected_day {
        let day = inp.focus.day_summary_for_chart_index(sel_idx);
        let l1 = format!("{} · {}", day.label, FocusEngine::format_minutes_human(day.total_mins));
        let l2 = FocusEngine::format_day_detail(&day, sel_idx == 6);
        let back_w = 42.0;
        let back_r = Rect::new(sub_r.x + sub_r.w - sp - back_w, sub_r.y + 4.0, back_w, 16.0);
        let back_hov = is_hovered(inp, back_r);
        c.draw_text(&l1, &f.ui_11, sub_r.x + sp, sub_r.y + 5.0, (sub_r.w - sp * 2.0 - back_w - 4.0).max(40.0), 15.0, Rgba::hex(0xFFFFFF, 0.98 * alpha), align_left(), f.ellipsis_ui_11.as_ref());
        c.draw_text("Today", &f.ui_10, back_r.x, back_r.y, back_r.w, back_r.h, if back_hov { Rgba::hex(0xFFFFFF, alpha) } else { hero_accent.with_alpha(0.88 * alpha) }, align_right(), None);
        c.draw_text(&l2, &f.ui_10, sub_r.x + sp, sub_r.y + 22.0, (sub_r.w - sp * 2.0).max(40.0), 14.0, Rgba::hex(0xFFFFFF, 0.62 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
        hits.push(HitTarget { rect: back_r, action: UiAction::FocusClearDaySelection });
    } else {
        let sp_n = today.sessions.len();
        let l1_left = format!("Today · {}", FocusEngine::format_minutes_human(today.total_mins));
        let l1_right = if streak > 0 {
            format!("{}d streak", streak)
        } else if sp_n > 0 {
            format!("{} {}", sp_n, if sp_n == 1 { "sprint" } else { "sprints" })
        } else {
            "0 sprints".to_string()
        };
        let l2_left = if week_total > 0 {
            format!("7d · {}", FocusEngine::format_minutes_human(week_total))
        } else {
            "Ready to focus".to_string()
        };
        let l2_right = format!("{}%", (goal_frac * 100.0).round() as u32);
        c.draw_text(&l1_left, &f.ui_11, sub_r.x + sp, sub_r.y + 5.0, (sub_r.w * 0.56).max(40.0), 15.0, Rgba::hex(0xFFFFFF, 0.98 * alpha), align_left(), f.ellipsis_ui_11.as_ref());
        c.draw_text(&l1_right, &f.ui_10, sub_r.x + sub_r.w - sp - 68.0, sub_r.y + 5.0, 68.0, 15.0, if streak > 0 { pal.emerald } else { Rgba::hex(0xFFFFFF, 0.66) }.fade(alpha), align_right(), None);
        c.draw_text(&l2_left, &f.ui_10, sub_r.x + sp, sub_r.y + 21.0, (sub_r.w * 0.68).max(40.0), 14.0, Rgba::hex(0xFFFFFF, 0.62 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
        c.draw_text(&l2_right, &f.mono_10, sub_r.x + sub_r.w - sp - 38.0, sub_r.y + 21.0, 38.0, 14.0, if goal_hit { pal.emerald } else { hero_accent }.fade(alpha), align_right(), None);
    }
    // 2.5px luminous frosted daily-goal hairline anchored cleanly at bottom of sub-card!
    let gl_w = (sub_r.w - sp * 2.0).max(20.0);
    let gl_y = sub_r.y + sub_r.h - 5.5;
    c.fill_rr(sub_r.x + sp, gl_y, gl_w, 2.4, 1.2, Rgba::hex(0xFFFFFF, 0.12 * alpha));
    if goal_frac > 0.005 {
        let gcol = if goal_hit { pal.emerald } else { hero_accent };
        c.fill_rr(sub_r.x + sp, gl_y, (gl_w * goal_frac).max(4.0), 2.4, 1.2, gcol.fade(alpha));
    }

    // Row 3: 7 TALL FLUID ROUNDED-CAPSULE GLASS TUBES (Prototype #1 Signature + Subtle Goal Reference Line!)
    let show_spacious_log = m.is_spacious() && inp.focus_selected_day.is_none() && right_r.h >= 245.0;
    let bars_y = sub_r.y + sub_r.h + 10.0;
    let lbl_h = 13.0;
    let bottom_reserve = if show_spacious_log { 52.0 } else { 0.0 };
    let tube_h = (right_r.y + right_r.h - pad - lbl_h - 4.0 - bottom_reserve - bars_y).clamp(32.0, 110.0);
    let base_y = bars_y + tube_h;
    let peak_day = days.iter().map(|(_, _, mins)| *mins).max().unwrap_or(0);
    let scale_max = peak_day.max(goal_mins).max(60) as f32;
    let col_w = rw / 7.0;
    let tube_w = (col_w * 0.54).clamp(11.0, 16.0);
    let tube_r = tube_w * 0.5;

    // Whisper dashed goal reference line behind the 7 fluid glass tubes
    let goal_ratio = (goal_mins as f32 / scale_max).clamp(0.18, 0.92);
    let goal_line_y = bars_y + tube_h * (1.0 - goal_ratio);
    c.draw_dashed_line(rx, goal_line_y, rx + rw, goal_line_y, 3.0, 3.5, 1.0, Rgba::hex(0xFFFFFF, 0.13 * alpha));

    for (i, (lbl, _, mins)) in days.iter().enumerate() {
        let bx = rx + i as f32 * col_w;
        let col_r = Rect::new(bx, bars_y - 3.0, col_w, tube_h + lbl_h + 6.0);
        let is_hov = is_hovered(inp, col_r);
        let is_sel = inp.focus_selected_day == Some(i);
        let is_today = i == 6;
        let hit_goal = *mins >= goal_mins;
        let tube_x = (bx + (col_w - tube_w) * 0.5).round();

        c.fill_linear_rr(
            tube_x,
            bars_y,
            tube_w,
            tube_h,
            tube_r,
            false,
            &[
                (0.0, Rgba::hex(0x000000, (if is_hov || is_sel { 0.14 } else { 0.18 }) * alpha)),
                (1.0, Rgba::hex(0xFFFFFF, (if is_hov || is_sel { 0.16 } else { 0.11 }) * alpha)),
            ],
        );

        if *mins > 0 {
            let bh = ((*mins as f32 / scale_max).clamp(0.0, 1.0) * tube_h).clamp(tube_w.min(tube_h), tube_h);
            let by_liq = base_y - bh;
            let strong = is_today || is_sel || is_hov || hit_goal;
            let fill_col = if hit_goal { pal.emerald } else if strong { hero_accent } else { Rgba::hex(0xFFFFFF, 1.0) };
            let top_liq = fill_col.mix(Rgba::hex(0xFFFFFF, 1.0), if strong { 0.24 } else { 0.10 }).with_alpha((if strong { 0.98 } else { 0.44 }) * alpha);
            let bot_liq = fill_col.with_alpha((if strong { 0.78 } else { 0.28 }) * alpha);
            if strong {
                c.fill_radial_circle(tube_x + tube_w * 0.5, by_liq + bh * 0.5, (tube_w * 1.1).clamp(10.0, 18.0), fill_col.with_alpha(0.18 * alpha), fill_col.with_alpha(0.0));
            }
            c.fill_linear_rr(tube_x, by_liq, tube_w, bh, tube_r, false, &[(0.0, top_liq), (1.0, bot_liq)]);
            if bh >= tube_w * 0.9 {
                c.fill_circle(tube_x + tube_w * 0.5, by_liq + tube_r * 0.58, (tube_w * 0.18).clamp(1.6, 2.6), Rgba::hex(0xFFFFFF, (if strong { 0.55 } else { 0.25 }) * alpha));
            }
        } else if is_today || is_sel || is_hov {
            let puddle_h = (tube_w * 0.42).clamp(4.0, 6.0);
            c.fill_rr(tube_x + 1.0, base_y - puddle_h, (tube_w - 2.0).max(2.0), puddle_h, puddle_h * 0.5, hero_accent.with_alpha((if is_sel || is_hov { 0.65 } else { 0.36 }) * alpha));
        }

        if pal.border_level > 0 || is_sel || is_hov {
            c.stroke_rr(
                tube_x,
                bars_y,
                tube_w,
                tube_h,
                tube_r,
                0.85,
                if is_sel || is_hov { hero_accent.with_alpha(0.58 * alpha) } else if is_today { Rgba::hex(0xFFFFFF, 0.24 * alpha) } else { Rgba::hex(0xFFFFFF, 0.11 * alpha) },
            );
        }
        c.draw_text(lbl, if is_today || is_sel { &f.ui_10 } else { &f.focus_label }, bx, base_y + 3.5, col_w, lbl_h, Rgba::hex(0xFFFFFF, (if is_today || is_sel || is_hov { 0.98 } else { 0.54 }) * alpha), align_center(), None);
        hits.push(HitTarget { rect: col_r, action: UiAction::FocusDayBar(i as u8) });
    }

    // Spacious Liquid Glass Session Log footer
    if show_spacious_log {
        let z3_y = base_y + lbl_h + 8.0;
        c.draw_fading_hline(rx, z3_y, rw, 1.0, Rgba::hex(0xFFFFFF, 0.12 * alpha));
        let sy = z3_y + 6.0;
        if today.sessions.is_empty() {
            c.draw_text("Completed sprints appear here", &f.ui_10, rx, sy + 6.0, rw, 16.0, Rgba::hex(0xFFFFFF, 0.50 * alpha), align_left(), None);
        } else {
            for (ri, (mins, tag, ended_at)) in today.sessions.iter().rev().take(2).enumerate() {
                let ry = sy + ri as f32 * 17.0;
                let tcol = Rgba::hex(crate::focus::tag_color_hex(tag), 1.0);
                c.fill_circle(rx + 3.5, ry + 8.0, 2.2, tcol.fade(alpha));
                let row_s = if tag.is_empty() { format!("{}m sprint", mins) } else { format!("{}m  {}", mins, tag) };
                c.draw_text(&row_s, &f.ui_10, rx + 11.0, ry, (rw - 46.0).max(40.0), 16.0, Rgba::hex(0xFFFFFF, 0.92 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
                c.draw_text(ended_at, &f.mono_10, rx + rw - 34.0, ry, 34.0, 16.0, Rgba::hex(0xFFFFFF, 0.54 * alpha), align_right(), None);
            }
        }
    }
}

// =============================================================================
// TAB 4: SPORT (Dark-Calibrated Dual-Mip Crests, Live Scorers, Form Strip & Universal Club Search)
// =============================================================================
fn draw_club_crest_or_badge(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    f: &FontSet,
    team_id: &str,
    abbr: &str,
    team_color_hex: u32,
    x: f32,
    y: f32,
    size: f32,
    alpha: f32,
) {
    if let Some(lum) = c.sport_logo_avg_lum(team_id) {
        if !pal.is_light && lum < 56 {
            let halo_pad = (size * 0.10).clamp(1.5, 4.0);
            c.fill_circle(
                x + size * 0.5,
                y + size * 0.5,
                size * 0.5 + halo_pad,
                Rgba::hex(0xFFFFFF, 0.14 * alpha),
            );
        } else if pal.is_light && lum > 205 {
            let halo_pad = (size * 0.10).clamp(1.5, 4.0);
            c.fill_circle(
                x + size * 0.5,
                y + size * 0.5,
                size * 0.5 + halo_pad,
                Rgba::hex(0x0F172A, 0.10 * alpha),
            );
        }
        if c.draw_sport_logo(team_id, x, y, size, alpha) {
            return;
        }
    }

    let club_col = if team_color_hex > 0x1A1A1A {
        Rgba::hex(team_color_hex, 1.0)
    } else {
        pal.accent
    };
    let rad = if size < 24.0 { size * 0.5 } else { (size * 0.28).min(10.0) };
    c.fill_rr(x, y, size, size, rad, club_col.with_alpha(0.28 * alpha));
    c.stroke_rr(x, y, size, size, rad, 1.0, club_col.with_alpha(0.75 * alpha));
    let txt: String = if size < 24.0 {
        abbr.chars().take(1).collect()
    } else {
        abbr.chars().take(3).collect()
    };
    c.draw_text(
        &txt,
        &f.mono_10,
        x,
        y,
        size,
        size,
        pal.text_primary.fade(alpha),
        align_center(),
        None,
    );
}

fn draw_tab_sport(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    if inp.pal.material == ThemeMaterial::GraphiteConsole {
        draw_tab_sport_graphite(c, inp, f, m, body, alpha, hits);
        return;
    }
    let pal = inp.pal;
    let cr = m.cr;
    let is_glass = pal.material == ThemeMaterial::LiquidGlass;

    if inp.sport_picker_open {
        draw_sport_team_picker(c, inp, f, m, body, alpha, hits);
        return;
    }

    let top_h = (24.0 * m.s).round();
    let hdr_logo_sz = (20.0 * m.s).round();
    let fav_lkey = sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id);
    draw_club_crest_or_badge(
        c,
        pal,
        f,
        &fav_lkey,
        &inp.sport.team_abbr,
        0x3B4254,
        body.x + 1.0,
        body.y + (top_h - hdr_logo_sz) * 0.5,
        hdr_logo_sz,
        alpha,
    );

    let ref_w = (24.0 * m.s).round();
    let sw_lbl = if m.is_compact() { "Team" } else { "Change Team" };
    let sw_w = (if m.is_compact() { 48.0 } else { 82.0 } * m.s).round();
    let ch_h = (22.0 * m.s).round();
    let ref_r = Rect::new(body.x + body.w - ref_w, body.y + (top_h - ch_h) * 0.5, ref_w, ch_h);
    let sw_r = Rect::new(ref_r.x - sw_w - 6.0, body.y + (top_h - ch_h) * 0.5, sw_w, ch_h);

    // Compact drops 5-dot form strip so club title & standing breathe cleanly!
    let form_cnt = if m.is_compact() { 0 } else { inp.sport.recent.len().min(5) };
    let form_dot = (14.0 * m.s).round();
    let form_gap = 2.5;
    let form_w = if form_cnt > 0 {
        form_cnt as f32 * (form_dot + form_gap) + 6.0
    } else {
        0.0
    };
    let upd_w = if m.is_spacious() && !inp.sport.last_updated_str.is_empty() {
        (68.0 * m.s).round()
    } else {
        0.0
    };
    if form_cnt > 0 {
        let fx0 = sw_r.x - form_w - 2.0;
        let fy = body.y + (top_h - form_dot) * 0.5;
        let dot_r = if m.card_style == CardStyle::Sharp { 2.0 } else { 3.5 };
        for (i, rec) in inp.sport.recent.iter().take(5).rev().enumerate() {
            let fc = match rec.favorite_result {
                'W' => pal.emerald,
                'D' => pal.amber,
                'L' => pal.danger,
                _ => pal.text_muted,
            };
            let fx = fx0 + i as f32 * (form_dot + form_gap);
            c.fill_rr(fx, fy, form_dot, form_dot, dot_r, fc.with_alpha(0.20 * alpha));
            c.draw_text(
                &rec.favorite_result.to_string(),
                &f.mono_10,
                fx,
                fy,
                form_dot,
                form_dot,
                fc.fade(alpha),
                align_center(),
                None,
            );
        }
    }
    if upd_w > 0.0 {
        let ux = sw_r.x - form_w - upd_w - 6.0;
        let ulbl = format!("Upd {}", inp.sport.last_updated_str);
        c.draw_text(
            &ulbl,
            &f.mono_10,
            ux,
            body.y,
            upd_w,
            top_h,
            pal.text_muted.with_alpha(0.68 * alpha),
            align_right(),
            None,
        );
    }

    let club_title = if !inp.sport.standing.is_empty() && !inp.sport.record.is_empty() {
        format!("{} · {} ({})", inp.sport.team_name, inp.sport.standing, inp.sport.record)
    } else if !inp.sport.standing.is_empty() {
        format!("{} · {}", inp.sport.team_name, inp.sport.standing)
    } else {
        inp.sport.team_name.clone()
    };
    let tx = body.x + hdr_logo_sz + 8.0;
    c.draw_text(
        &club_title,
        &f.ui_13_semi,
        tx,
        body.y,
        (sw_r.x - form_w - upd_w - tx - 10.0).max(70.0),
        top_h,
        pal.text_primary.fade(alpha),
        align_left(),
        f.ellipsis_ui_13.as_ref(),
    );

    draw_chip(c, inp, f, sw_r, sw_lbl, false, false, alpha, hits, UiAction::SportOpenPicker);

    let ref_hov = is_hovered(inp, ref_r);
    let ref_rad = if is_glass { ref_r.h * 0.5 } else { m.ctl_r(ref_r.h) };
    let ref_bg = if is_glass {
        Rgba::hex(0xFFFFFF, if ref_hov { 0.16 } else { 0.08 })
    } else if ref_hov {
        pal.bg_card_hover
    } else {
        pal.bg_pill_inactive
    };
    c.fill_rr(ref_r.x, ref_r.y, ref_r.w, ref_r.h, ref_rad, ref_bg.fade(alpha));
    if ref_hov || pal.border_level > 0 {
        c.stroke_rr(
            ref_r.x,
            ref_r.y,
            ref_r.w,
            ref_r.h,
            ref_rad,
            1.0,
            if ref_hov {
                pal.accent_border.with_alpha(0.55 * alpha)
            } else {
                pal.border_card.with_alpha(pal.border_card.a * alpha)
            },
        );
    }
    draw_refresh_icon(
        c,
        ref_r.x + ref_r.w * 0.5,
        ref_r.y + ref_r.h * 0.5,
        m.s * 0.88,
        if ref_hov { pal.accent } else { pal.text_secondary }.fade(alpha),
    );
    hits.push(HitTarget {
        rect: ref_r,
        action: UiAction::SportRefresh,
    });

    // Adaptive height allocation: Spacious unlocks taller lower wells for 3 upcoming + 2 recent results!
    let bot_h = if m.is_spacious() {
        (100.0 * m.s).round()
    } else if m.is_compact() {
        (56.0 * m.s).round()
    } else {
        (76.0 * m.s).round()
    };
    let hero_y = body.y + top_h + m.gap * 0.85;
    let hero_h = (body.h - top_h - bot_h - m.gap * 1.85).max(86.0);
    let hero_r = Rect::new(body.x, hero_y, body.w, hero_h);
    let sport_hero_rim = if inp.sport.live_match.is_some() {
        Some(pal.emerald.with_alpha(0.68))
    } else if pal.is_chromatic_accent {
        Some(pal.accent_border.with_alpha(0.38))
    } else {
        None
    };
    draw_surface_card(c, pal, hero_r, cr, false, sport_hero_rim, alpha);

    // Broadcast-grade subtle Home/Away team-color edge ambient wash inside hero stage!
    let team_cols: Option<(u32, u32)> = if let Some(ref lv) = inp.sport.live_match {
        Some((lv.home_color, lv.away_color))
    } else {
        inp.sport.upcoming.first().map(|nm| (nm.home_color, nm.away_color))
    };
    if let Some((hc, ac)) = team_cols {
        let wash_a = if is_glass { 0.13 } else { 0.11 };
        c.fill_linear_rr_horiz(
            hero_r.x + 1.0,
            hero_r.y + 1.0,
            (hero_r.w - 2.0).max(10.0),
            (hero_r.h - 2.0).max(10.0),
            (cr - 1.0).max(2.0),
            &[
                (0.00, Rgba::hex(hc, wash_a * alpha)),
                (0.24, Rgba::hex(hc, 0.0)),
                (0.76, Rgba::hex(ac, 0.0)),
                (1.00, Rgba::hex(ac, wash_a * alpha)),
            ],
        );
    }

    let pad = (11.0 * m.s).round();
    let hero_crest = (hero_h * 0.42).clamp(30.0, if m.is_spacious() { 48.0 } else { 42.0 }).round();
    let sb_w = (body.w * if m.is_spacious() { 0.22 } else { 0.25 }).clamp(96.0, 146.0);
    let sb_h = (if m.is_spacious() { 40.0 } else { 36.0 } * m.s).round();
    let sb_x = body.x + (body.w - sb_w) * 0.5;
    let sb_rad = if is_glass { sb_h * 0.42 } else { m.nested_r(cr, 3.0) };

    if let Some(ref live) = inp.sport.live_match {
        let clk_tag = live.live_clock_badge();
        let dot_col = if clk_tag == "HT" { pal.amber } else { pal.emerald };
        let hdr_y = hero_y + (6.0 * m.s).round();
        let hdr_h = (15.0 * m.s).round();
        let dot_cy = hdr_y + hdr_h * 0.5;
        c.fill_radial_circle(body.x + pad + 4.0, dot_cy, 7.5, dot_col.with_alpha(0.32 * alpha), dot_col.with_alpha(0.0));
        c.fill_circle(body.x + pad + 4.0, dot_cy, 3.2, dot_col.fade(alpha));
        let badge = format!("LIVE {}  ·  {}", clk_tag, live.league.to_uppercase());
        c.draw_tracked_label(
            &badge,
            &f.mono_10,
            body.x + pad + 13.0,
            hdr_y,
            body.w - pad * 2.0 - 16.0,
            hdr_h,
            dot_col.fade(alpha),
            align_left(),
            0.45,
            f.ellipsis_mono_10.as_ref(),
        );

        let mid_y = hero_y + hero_h * if m.is_spacious() && !live.scorers_summary.is_empty() && !live.venue.is_empty() { 0.47 } else { 0.51 };
        let sb_y = mid_y - sb_h * 0.5;

        draw_club_crest_or_badge(
            c,
            pal,
            f,
            &sport_logo_key(&inp.sport.league_slug, &live.home_id),
            &live.home_abbr,
            live.home_color,
            body.x + pad + 2.0,
            mid_y - hero_crest * 0.5,
            hero_crest,
            alpha,
        );
        let home_nx = body.x + pad + hero_crest + 10.0;
        let home_nw = (sb_x - home_nx - 8.0).max(40.0);
        c.draw_text(
            &live.home_name,
            &f.ui_13_semi,
            home_nx,
            mid_y - 13.0 * m.s,
            home_nw,
            17.0 * m.s,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_13.as_ref(),
        );
        c.draw_tracked_label("HOME", &f.focus_label, home_nx, mid_y + 3.0 * m.s, home_nw, 11.0 * m.s, pal.text_muted.with_alpha(0.65 * alpha), align_left(), 0.55, None);

        // Sculpted Center Scoreboard Pod
        let sb_bg = if is_glass { Rgba::hex(0xFFFFFF, 0.085) } else { Rgba::hex(0x050608, 0.88) };
        c.fill_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, sb_bg.fade(alpha));
        if is_glass {
            c.draw_fading_hline(sb_x + sb_rad * 0.7, sb_y + 0.5, (sb_w - sb_rad * 1.4).max(10.0), 1.0, Rgba::hex(0xFFFFFF, 0.24 * alpha));
        }
        if pal.border_level > 0 || is_glass {
            c.stroke_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, 1.0, Rgba::hex(0xFFFFFF, (if is_glass { 0.16 } else { 0.09 }) * alpha));
        }
        let score_str = format!("{} : {}", live.home_score, live.away_score);
        c.draw_text(
            &score_str,
            &f.mono_22_bold,
            sb_x,
            sb_y + 1.0,
            sb_w,
            sb_h - 2.0,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        if !live.shootout_note.is_empty() {
            c.draw_text(
                &live.shootout_note,
                &f.mono_10,
                sb_x,
                sb_y + sb_h + 1.5,
                sb_w,
                12.0 * m.s,
                pal.amber.fade(alpha),
                align_center(),
                None,
            );
        }

        let away_cx = body.x + body.w - pad - 2.0 - hero_crest;
        draw_club_crest_or_badge(
            c,
            pal,
            f,
            &sport_logo_key(&inp.sport.league_slug, &live.away_id),
            &live.away_abbr,
            live.away_color,
            away_cx,
            mid_y - hero_crest * 0.5,
            hero_crest,
            alpha,
        );
        let away_nx = sb_x + sb_w + 8.0;
        let away_nw = (away_cx - away_nx - 10.0).max(40.0);
        c.draw_text(
            &live.away_name,
            &f.ui_13_semi,
            away_nx,
            mid_y - 13.0 * m.s,
            away_nw,
            17.0 * m.s,
            pal.text_primary.fade(alpha),
            align_right(),
            f.ellipsis_ui_13.as_ref(),
        );
        c.draw_tracked_label("AWAY", &f.focus_label, away_nx, mid_y + 3.0 * m.s, away_nw, 11.0 * m.s, pal.text_muted.with_alpha(0.65 * alpha), align_right(), 0.55, None);

        // Spacious shows dual-line Scorers + Venue when both exist; Compact/Standard shows primary line!
        if m.is_spacious() && !live.scorers_summary.is_empty() && !live.venue.is_empty() {
            c.draw_text(
                &live.scorers_summary,
                &f.ui_10,
                body.x + pad,
                hero_y + hero_h - 27.0 * m.s,
                body.w - pad * 2.0,
                13.0 * m.s,
                pal.text_secondary.fade(alpha),
                align_center(),
                f.ellipsis_ui_10.as_ref(),
            );
            c.draw_text(
                &live.venue,
                &f.mono_10,
                body.x + pad,
                hero_y + hero_h - 14.0 * m.s,
                body.w - pad * 2.0,
                12.0 * m.s,
                pal.text_muted.with_alpha(0.76 * alpha),
                align_center(),
                f.ellipsis_mono_10.as_ref(),
            );
        } else {
            let foot = if !live.scorers_summary.is_empty() {
                live.scorers_summary.as_str()
            } else {
                live.venue.as_str()
            };
            if !foot.is_empty() {
                c.draw_text(
                    foot,
                    &f.ui_10,
                    body.x + pad,
                    hero_y + hero_h - 16.0 * m.s,
                    body.w - pad * 2.0,
                    14.0 * m.s,
                    if !live.scorers_summary.is_empty() { pal.text_secondary } else { pal.text_muted }.fade(alpha),
                    align_center(),
                    f.ellipsis_ui_10.as_ref(),
                );
            }
        }
    } else if let Some(next_m) = inp.sport.upcoming.first() {
        let comp_lbl = format!("NEXT MATCH  ·  {}", next_m.league.to_uppercase());
        c.draw_tracked_label(
            &comp_lbl,
            &f.mono_10,
            body.x + pad,
            hero_y + 6.0 * m.s,
            body.w * 0.64,
            15.0 * m.s,
            pal.accent.fade(alpha),
            align_left(),
            0.45,
            f.ellipsis_mono_10.as_ref(),
        );
        let cd = next_m.countdown_label();
        c.draw_text(
            &cd,
            &f.mono_11_semi,
            body.x + body.w - pad - 118.0 * m.s,
            hero_y + 6.0 * m.s,
            118.0 * m.s,
            15.0 * m.s,
            pal.accent.fade(alpha),
            align_right(),
            None,
        );

        let mid_y = hero_y + hero_h * 0.51;
        let sb_y = mid_y - sb_h * 0.5;
        draw_club_crest_or_badge(
            c,
            pal,
            f,
            &sport_logo_key(&inp.sport.league_slug, &next_m.home_id),
            &next_m.home_abbr,
            next_m.home_color,
            body.x + pad + 2.0,
            mid_y - hero_crest * 0.5,
            hero_crest,
            alpha,
        );
        let left_name_x = body.x + pad + hero_crest + 10.0;
        let left_name_w = (sb_x - left_name_x - 8.0).max(42.0);
        c.draw_text(
            &next_m.home_name,
            &f.ui_13_semi,
            left_name_x,
            mid_y - 13.0 * m.s,
            left_name_w,
            17.0 * m.s,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_13.as_ref(),
        );
        c.draw_tracked_label("HOME", &f.focus_label, left_name_x, mid_y + 3.0 * m.s, left_name_w, 11.0 * m.s, pal.text_muted.with_alpha(0.65 * alpha), align_left(), 0.55, None);

        // Sculpted Center VS + Local Kickoff Pod
        let sb_bg = if is_glass { Rgba::hex(0xFFFFFF, 0.085) } else { Rgba::hex(0x050608, 0.88) };
        c.fill_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, sb_bg.fade(alpha));
        if is_glass {
            c.draw_fading_hline(sb_x + sb_rad * 0.7, sb_y + 0.5, (sb_w - sb_rad * 1.4).max(10.0), 1.0, Rgba::hex(0xFFFFFF, 0.24 * alpha));
        }
        if pal.border_level > 0 || is_glass {
            c.stroke_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, 1.0, Rgba::hex(0xFFFFFF, (if is_glass { 0.16 } else { 0.09 }) * alpha));
        }
        c.draw_tracked_label(
            "VS",
            &f.mono_11_semi,
            sb_x,
            sb_y + 3.0,
            sb_w,
            14.0 * m.s,
            pal.accent.fade(alpha),
            align_center(),
            0.9,
            None,
        );
        c.draw_text(
            &next_m.local_kickoff_label(inp.cfg.use_24h_clock),
            &f.mono_10,
            sb_x + 4.0,
            sb_y + 18.0 * m.s,
            sb_w - 8.0,
            14.0 * m.s,
            pal.text_secondary.fade(alpha),
            align_center(),
            f.ellipsis_mono_10.as_ref(),
        );

        let away_crest_x = body.x + body.w - pad - 2.0 - hero_crest;
        draw_club_crest_or_badge(
            c,
            pal,
            f,
            &sport_logo_key(&inp.sport.league_slug, &next_m.away_id),
            &next_m.away_abbr,
            next_m.away_color,
            away_crest_x,
            mid_y - hero_crest * 0.5,
            hero_crest,
            alpha,
        );
        let right_name_x = sb_x + sb_w + 8.0;
        let right_name_w = (away_crest_x - right_name_x - 10.0).max(42.0);
        c.draw_text(
            &next_m.away_name,
            &f.ui_13_semi,
            right_name_x,
            mid_y - 13.0 * m.s,
            right_name_w,
            17.0 * m.s,
            pal.text_primary.fade(alpha),
            align_right(),
            f.ellipsis_ui_13.as_ref(),
        );
        c.draw_tracked_label("AWAY", &f.focus_label, right_name_x, mid_y + 3.0 * m.s, right_name_w, 11.0 * m.s, pal.text_muted.with_alpha(0.65 * alpha), align_right(), 0.55, None);

        if !next_m.venue.is_empty() {
            c.draw_text(
                &next_m.venue,
                &f.ui_10,
                body.x + pad,
                hero_y + hero_h - 16.0 * m.s,
                body.w - pad * 2.0,
                14.0 * m.s,
                pal.text_muted.fade(alpha),
                align_center(),
                f.ellipsis_ui_10.as_ref(),
            );
        }
    } else {
        let msg = if inp.sport.loading {
            format!("Fetching {} fixtures…", inp.sport.team_name)
        } else if !inp.sport.last_error.is_empty() {
            format!("{} — click Refresh to retry", inp.sport.last_error)
        } else {
            "No upcoming fixtures scheduled".to_string()
        };
        c.draw_text(
            &msg,
            &f.ui_12,
            body.x + pad,
            hero_y,
            body.w - pad * 2.0,
            hero_h,
            pal.text_secondary.fade(alpha),
            align_center(),
            None,
        );
    }

    let bot_y = hero_y + hero_h + m.gap;
    let bot_h_act = (body.y + body.h - bot_y).max(52.0);
    let left_w = ((body.w - m.gap) * 0.54).round();
    let right_x = body.x + left_w + m.gap;
    let right_w = (body.w - left_w - m.gap).max(120.0);

    // Lower Left: Upcoming Fixtures (Compact: 1 | Standard: 2 | Spacious: 3, Date-First!)
    draw_surface_card(c, pal, Rect::new(body.x, bot_y, left_w, bot_h_act), cr, false, None, alpha);
    c.draw_tracked_label("UPCOMING", &f.mono_10, body.x + pad, bot_y + 5.0 * m.s, 100.0, 14.0 * m.s, pal.text_muted.fade(alpha), align_left(), 0.45, None);

    let up_cap = if m.is_spacious() { 3usize } else if m.is_compact() { 1usize } else { 2usize };
    let skip_first = if inp.sport.live_match.is_none() { 1 } else { 0 };
    let mini_sz = (15.0 * m.s).clamp(13.0, 17.0).round();
    let row_area_y = bot_y + 19.0 * m.s;
    let row_area_h = (bot_h_act - 23.0 * m.s).max(24.0);
    let row_step = row_area_h / up_cap as f32;
    for (row_i, mt) in inp.sport.upcoming.iter().skip(skip_first).take(up_cap).enumerate() {
        let ry = row_area_y + row_i as f32 * row_step;
        let ly = ry + (row_step - mini_sz) * 0.5;
        let mut cx_u = body.x + pad;
        let uh = sport_logo_key(&inp.sport.league_slug, &mt.home_id);
        let ua = sport_logo_key(&inp.sport.league_slug, &mt.away_id);
        draw_club_crest_or_badge(c, pal, f, &uh, &mt.home_abbr, mt.home_color, cx_u, ly, mini_sz, alpha);
        cx_u += mini_sz + 5.0;
        let abbr_w = (27.0 * m.s).round();
        c.draw_text(&mt.home_abbr, &f.mono_10, cx_u, ry, abbr_w, row_step, pal.text_primary.fade(alpha), align_left(), None);
        cx_u += abbr_w;
        c.draw_text("v", &f.ui_10, cx_u, ry, 10.0, row_step, pal.text_muted.fade(alpha), align_center(), None);
        cx_u += 11.0;
        draw_club_crest_or_badge(c, pal, f, &ua, &mt.away_abbr, mt.away_color, cx_u, ly, mini_sz, alpha);
        cx_u += mini_sz + 5.0;
        c.draw_text(&mt.away_abbr, &f.mono_10, cx_u, ry, abbr_w, row_step, pal.text_primary.fade(alpha), align_left(), None);
        let dt_x = cx_u + abbr_w + 4.0;
        let dt_w = (body.x + left_w - pad - dt_x).max(40.0);
        // Date FIRST so kickoff date/time is NEVER cut off behind long competition titles!
        let date_str = mt.short_local_date(inp.cfg.use_24h_clock);
        let date_and_comp = if m.is_compact() {
            date_str
        } else {
            format!("{} · {}", date_str, mt.league)
        };
        c.draw_text(
            &date_and_comp,
            &f.ui_10,
            dt_x,
            ry,
            dt_w,
            row_step,
            pal.text_secondary.fade(alpha),
            align_right(),
            f.ellipsis_ui_10.as_ref(),
        );
    }

    // Lower Right: Recent Results (Spacious shows 2 recent results; Compact/Standard shows 1) + Kickoff Alerts
    draw_surface_card(c, pal, Rect::new(right_x, bot_y, right_w, bot_h_act), cr, false, None, alpha);
    let last_hdr = if m.is_spacious() && inp.sport.recent.len() >= 2 {
        "RECENT RESULTS".to_string()
    } else {
        inp.sport
            .recent
            .first()
            .map(|l| format!("LAST · {} ({})", l.league.to_uppercase(), l.post_status_tag()))
            .unwrap_or_else(|| "LAST RESULT".to_string())
    };
    c.draw_tracked_label(
        &last_hdr,
        &f.mono_10,
        right_x + pad,
        bot_y + 5.0 * m.s,
        right_w - pad * 2.0,
        14.0 * m.s,
        pal.text_muted.fade(alpha),
        align_left(),
        0.4,
        f.ellipsis_mono_10.as_ref(),
    );

    let rem_h_chip = (20.0 * m.s).round();
    let rem_y = bot_y + bot_h_act - rem_h_chip - 6.0 * m.s;
    let res_cap = if m.is_spacious() { 2usize } else { 1usize };
    let res_area_y = bot_y + 19.0 * m.s;
    let res_area_h = (rem_y - res_area_y - 4.0).max(18.0);
    let res_step = res_area_h / res_cap as f32;
    let pill_sz = (17.0 * m.s).round();
    let pill_r = if m.card_style == CardStyle::Sharp { 3.0 } else { 5.0 };

    for (ri, last) in inp.sport.recent.iter().take(res_cap).enumerate() {
        let rc = match last.favorite_result {
            'W' => pal.emerald,
            'D' => pal.amber,
            'L' => pal.danger,
            _ => pal.text_secondary,
        };
        let res_y = res_area_y + ri as f32 * res_step;
        let ly = res_y + (res_step - mini_sz) * 0.5;
        let pill_x = right_x + right_w - pad - pill_sz;

        let lh = sport_logo_key(&inp.sport.league_slug, &last.home_id);
        let la = sport_logo_key(&inp.sport.league_slug, &last.away_id);
        let mut rx = right_x + pad;
        draw_club_crest_or_badge(c, pal, f, &lh, &last.home_abbr, last.home_color, rx, ly, mini_sz, alpha);
        rx += mini_sz + 5.0;
        let res_txt = if last.shootout_note.is_empty() {
            format!("{} {}-{} {}", last.home_abbr, last.home_score, last.away_score, last.away_abbr)
        } else {
            format!("{} {}-{} {} {}", last.home_abbr, last.home_score, last.away_score, last.away_abbr, last.shootout_note)
        };
        let max_tw = (pill_x - rx - mini_sz - 12.0).max(40.0);
        let tw = (c.measure_text_width(&res_txt, &f.mono_11_semi) + 2.0).min(max_tw);
        c.draw_text(
            &res_txt,
            &f.mono_11_semi,
            rx,
            res_y,
            tw,
            res_step,
            (if ri == 0 { pal.text_primary } else { pal.text_secondary }).fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
        rx += tw + 5.0;
        draw_club_crest_or_badge(c, pal, f, &la, &last.away_abbr, last.away_color, rx, ly, mini_sz, alpha);

        let py = res_y + (res_step - pill_sz) * 0.5;
        c.fill_rr(pill_x, py, pill_sz, pill_sz, pill_r, rc.with_alpha(0.20 * alpha));
        c.draw_text(
            &last.favorite_result.to_string(),
            &f.mono_10,
            pill_x,
            py,
            pill_sz,
            pill_sz,
            rc.fade(alpha),
            align_center(),
            None,
        );
    }

    let lbl_w = (38.0 * m.s).round();
    c.draw_tracked_label("ALERT", &f.mono_10, right_x + pad, rem_y, lbl_w, rem_h_chip, pal.text_muted.fade(alpha), align_left(), 0.4, None);
    let chip_x0 = right_x + pad + lbl_w + 4.0;
    let chip_w = ((right_x + right_w - pad - chip_x0 - 8.0) / 3.0).max(30.0);
    let reminders = [
        (60u8, "1h", inp.cfg.sport_remind_60m),
        (30u8, "30m", inp.cfg.sport_remind_30m),
        (15u8, "15m", inp.cfg.sport_remind_15m),
    ];
    for (i, (mins, lbl, on)) in reminders.iter().enumerate() {
        let r = Rect::new(chip_x0 + i as f32 * (chip_w + 4.0), rem_y, chip_w, rem_h_chip);
        let hov = is_hovered(inp, r);
        let rad = if is_glass { r.h * 0.5 } else { m.ctl_r(r.h) };
        let bg = if *on {
            pal.accent_soft
        } else if is_glass {
            Rgba::hex(0xFFFFFF, if hov { 0.14 } else { 0.06 })
        } else if hov {
            pal.bg_card_hover
        } else {
            pal.bg_pill_inactive
        };
        c.fill_rr(r.x, r.y, r.w, r.h, rad, bg.with_alpha(bg.a * alpha));
        if *on || hov || pal.border_level > 0 {
            let bd = if *on {
                pal.accent.with_alpha(0.68 * alpha)
            } else if hov {
                pal.accent_border.with_alpha(0.45 * alpha)
            } else {
                pal.border_card.with_alpha(pal.border_card.a * alpha)
            };
            c.stroke_rr(r.x, r.y, r.w, r.h, rad, 1.0, bd);
        }
        c.draw_text(
            lbl,
            &f.ui_11,
            r.x + 2.0,
            r.y,
            r.w - 4.0,
            r.h,
            if *on { pal.accent } else if hov { pal.text_primary } else { pal.text_muted }.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget {
            rect: r,
            action: UiAction::SportToggleRemind(*mins),
        });
    }
}

/// Bespoke #5 Graphite Cockpit Blade Sport Tab (Approved Broadcast-Grade Club Matchday — 100% functional!):
/// - Club Identity Header Rail (Club Crest + Name + Standing/Record + 5-match Form Strip + Club Picker + Refresh)
/// - Broadcast-Grade Hero Matchday Stage (Home/Away team-color ambient edge washes + symmetric crests +
///   sculpted dark scoreboard block for Live Score OR Next Match VS/Countdown + live scorers/venue)
/// - Dual Lower Instrument Wells: Left Upcoming Fixtures (adaptive 1/2/3 matches w/ mini crests, date-first) |
///   Right Recent Results (1 or 2 on Spacious) + 1h/30m/15m Alert Chips
fn draw_tab_sport_graphite(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;

    if inp.sport_picker_open {
        draw_sport_team_picker(c, inp, f, m, body, alpha, hits);
        return;
    }

    let gap = (7.0 * m.s).round();
    let pad = (11.0 * m.s).round();
    let top_h = (22.0 * m.s).round();

    // 1. TOP CLUB IDENTITY & FORM RAIL
    let hdr_logo_sz = (19.0 * m.s).round();
    let fav_lkey = sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id);
    draw_club_crest_or_badge(
        c,
        pal,
        f,
        &fav_lkey,
        &inp.sport.team_abbr,
        0x3B4254,
        body.x + 1.0,
        body.y + (top_h - hdr_logo_sz) * 0.5,
        hdr_logo_sz,
        alpha,
    );

    let ref_sz = (20.0 * m.s).round();
    let sw_lbl = if m.is_compact() { "Team" } else { "Change Team" };
    let sw_w = (if m.is_compact() { 46.0 } else { 76.0 } * m.s).round();
    let ref_r = Rect::new(body.x + body.w - ref_sz, body.y + (top_h - ref_sz) * 0.5, ref_sz, ref_sz);
    let sw_r = Rect::new(ref_r.x - sw_w - 5.0, body.y + (top_h - ref_sz) * 0.5, sw_w, ref_sz);

    let sw_hov = is_hovered(inp, sw_r);
    let btn_rad = m.ctl_r(ref_sz).min(7.0);
    c.fill_rr(sw_r.x, sw_r.y, sw_r.w, sw_r.h, btn_rad, Rgba::hex(0xFFFFFF, (if sw_hov { 0.11 } else { 0.045 }) * alpha));
    if sw_hov || pal.border_level > 0 {
        c.stroke_rr(sw_r.x, sw_r.y, sw_r.w, sw_r.h, btn_rad, 1.0, Rgba::hex(0xFFFFFF, (if sw_hov { 0.25 } else { 0.10 }) * alpha));
    }
    c.draw_text(sw_lbl, &f.ui_10, sw_r.x + 2.0, sw_r.y, sw_r.w - 4.0, sw_r.h, Rgba::hex(0xFFFFFF, (if sw_hov { 0.96 } else { 0.74 }) * alpha), align_center(), None);
    hits.push(HitTarget { rect: sw_r, action: UiAction::SportOpenPicker });

    let ref_hov = is_hovered(inp, ref_r);
    c.fill_rr(ref_r.x, ref_r.y, ref_r.w, ref_r.h, btn_rad, Rgba::hex(0xFFFFFF, (if ref_hov { 0.11 } else { 0.045 }) * alpha));
    if ref_hov || pal.border_level > 0 {
        c.stroke_rr(ref_r.x, ref_r.y, ref_r.w, ref_r.h, btn_rad, 1.0, Rgba::hex(0xFFFFFF, (if ref_hov { 0.25 } else { 0.10 }) * alpha));
    }
    draw_refresh_icon(
        c,
        ref_r.x + ref_r.w * 0.5,
        ref_r.y + ref_r.h * 0.5,
        m.s * 0.82,
        if ref_hov { pal.accent } else { Rgba::hex(0xFFFFFF, 0.68) }.fade(alpha),
    );
    hits.push(HitTarget { rect: ref_r, action: UiAction::SportRefresh });

    // 5-Match Minimal Form Strip tucked right before `Change Team` (hidden on Compact for room)
    let form_cnt = if m.is_compact() { 0 } else { inp.sport.recent.len().min(5) };
    let form_dot = (14.0 * m.s).round();
    let form_gap = 2.5;
    let form_w = if form_cnt > 0 { form_cnt as f32 * (form_dot + form_gap) + 8.0 } else { 0.0 };
    let upd_w = if m.is_spacious() && !inp.sport.last_updated_str.is_empty() { (64.0 * m.s).round() } else { 0.0 };
    if form_cnt > 0 {
        let fx0 = sw_r.x - form_w - 2.0;
        let fy = body.y + (top_h - form_dot) * 0.5;
        let dot_r = if m.card_style == CardStyle::Sharp { 2.0 } else { 3.0 };
        for (i, rec) in inp.sport.recent.iter().take(5).rev().enumerate() {
            let fc = match rec.favorite_result {
                'W' => pal.emerald,
                'D' => pal.amber,
                'L' => pal.danger,
                _ => pal.text_muted,
            };
            let fx = fx0 + i as f32 * (form_dot + form_gap);
            c.fill_rr(fx, fy, form_dot, form_dot, dot_r, fc.with_alpha(0.18 * alpha));
            c.draw_text(&rec.favorite_result.to_string(), &f.mono_10, fx, fy, form_dot, form_dot, fc.fade(alpha), align_center(), None);
        }
    }
    if upd_w > 0.0 {
        let ux = sw_r.x - form_w - upd_w - 6.0;
        let ulbl = format!("Upd {}", inp.sport.last_updated_str);
        c.draw_text(&ulbl, &f.mono_10, ux, body.y, upd_w, top_h, Rgba::hex(0xFFFFFF, 0.42 * alpha), align_right(), None);
    }

    // Club Name + Standing · Record
    let tx = body.x + hdr_logo_sz + 7.0;
    let title_avail = (sw_r.x - form_w - upd_w - tx - 8.0).max(70.0);
    let club_title = if !inp.sport.standing.is_empty() && !inp.sport.record.is_empty() {
        format!("{} · {} ({})", inp.sport.team_name, inp.sport.standing, inp.sport.record)
    } else if !inp.sport.standing.is_empty() {
        format!("{} · {}", inp.sport.team_name, inp.sport.standing)
    } else {
        inp.sport.team_name.clone()
    };
    c.draw_text(
        &club_title,
        &f.ui_12,
        tx,
        body.y,
        title_avail,
        top_h,
        Rgba::hex(0xFFFFFF, 0.96 * alpha),
        align_left(),
        f.ellipsis_ui_12.as_ref(),
    );

    // 2. BROADCAST-GRADE HERO MATCHDAY STAGE (adaptive bottom well height!)
    let bot_h = if m.is_spacious() {
        (92.0 * m.s).round()
    } else if m.is_compact() {
        (50.0 * m.s).round()
    } else {
        (58.0 * m.s).round()
    };
    let hero_y = body.y + top_h + gap;
    let hero_h = (body.h - top_h - bot_h - gap * 2.0).max(74.0);
    let hero_r = Rect::new(body.x, hero_y, body.w, hero_h);
    let hero_rim = if inp.sport.live_match.is_some() {
        Some(pal.emerald.with_alpha(0.48))
    } else {
        None
    };
    draw_surface_card(c, pal, hero_r, cr, false, hero_rim, alpha);

    // Subtle left/right team-color ambient edge glow clipped inside hero well
    let team_cols: Option<(u32, u32)> = if let Some(ref lv) = inp.sport.live_match {
        Some((lv.home_color, lv.away_color))
    } else {
        inp.sport.upcoming.first().map(|nm| (nm.home_color, nm.away_color))
    };
    if let Some((hc, ac)) = team_cols {
        c.fill_linear_rr_horiz(
            hero_r.x + 1.0,
            hero_r.y + 1.0,
            (hero_r.w - 2.0).max(10.0),
            (hero_r.h - 2.0).max(10.0),
            (cr - 1.0).max(2.0),
            &[
                (0.00, Rgba::hex(hc, 0.13 * alpha)),
                (0.26, Rgba::hex(hc, 0.0)),
                (0.74, Rgba::hex(ac, 0.0)),
                (1.00, Rgba::hex(ac, 0.13 * alpha)),
            ],
        );
    }

    let hero_crest = (hero_h * 0.42).clamp(28.0, if m.is_spacious() { 44.0 } else { 38.0 }).round();
    let sb_w = (98.0 * m.s).round().clamp(84.0, 124.0);
    let sb_h = (34.0 * m.s).round().clamp(28.0, 40.0);
    let sb_x = body.x + (body.w - sb_w) * 0.5;
    let sb_rad = m.ctl_r(sb_h).min(9.0);

    if let Some(ref live) = inp.sport.live_match {
        let clk_tag = live.live_clock_badge();
        let dot_col = if clk_tag == "HT" { pal.amber } else { pal.emerald };
        let hdr_y = hero_y + (6.0 * m.s).round();
        let hdr_h = (13.0 * m.s).round();
        let dot_cy = hdr_y + hdr_h * 0.5;
        c.fill_radial_circle(body.x + pad + 4.0, dot_cy, 7.0, dot_col.with_alpha(0.32 * alpha), dot_col.with_alpha(0.0));
        c.fill_circle(body.x + pad + 4.0, dot_cy, 3.0, dot_col.fade(alpha));
        let badge = format!("LIVE {} · {}", clk_tag, live.league.to_uppercase());
        c.draw_tracked_label(&badge, &f.mono_10, body.x + pad + 12.0, hdr_y, body.w * 0.68, hdr_h, dot_col.fade(alpha), align_left(), 0.4, f.ellipsis_mono_10.as_ref());
        c.draw_text("Matchday", &f.mono_10, body.x + body.w - pad - 72.0 * m.s, hdr_y, 72.0 * m.s, hdr_h, Rgba::hex(0xFFFFFF, 0.45 * alpha), align_right(), None);

        let mid_y = hero_y + hero_h * if m.is_spacious() && !live.scorers_summary.is_empty() && !live.venue.is_empty() { 0.47 } else { 0.51 };
        let sb_y = mid_y - sb_h * 0.5;

        // Home Crest + Name & `HOME`
        draw_club_crest_or_badge(c, pal, f, &sport_logo_key(&inp.sport.league_slug, &live.home_id), &live.home_abbr, live.home_color, body.x + pad, mid_y - hero_crest * 0.5, hero_crest, alpha);
        let hnx = body.x + pad + hero_crest + 9.0;
        let hnw = (sb_x - hnx - 8.0).max(40.0);
        c.draw_text(&live.home_name, &f.ui_12, hnx, mid_y - 13.0 * m.s, hnw, 16.0 * m.s, Rgba::hex(0xFFFFFF, 0.98 * alpha), align_left(), f.ellipsis_ui_12.as_ref());
        c.draw_tracked_label("HOME", &f.focus_label, hnx, mid_y + 2.0 * m.s, hnw, 11.0 * m.s, Rgba::hex(0xFFFFFF, 0.38 * alpha), align_left(), 0.55, None);

        // Sculpted Recessed Center Scoreboard Block
        c.fill_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, Rgba::hex(0x040508, 0.72 * alpha));
        if pal.border_level > 0 {
            c.stroke_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, 1.0, Rgba::hex(0xFFFFFF, 0.09 * alpha));
        }
        let score_str = format!("{} : {}", live.home_score, live.away_score);
        c.draw_text(&score_str, &f.mono_22_bold, sb_x, sb_y + 1.0, sb_w, sb_h - 2.0, Rgba::hex(0xFFFFFF, 1.0 * alpha), align_center(), None);
        if !live.shootout_note.is_empty() {
            c.draw_text(&live.shootout_note, &f.mono_10, sb_x, sb_y + sb_h + 1.5, sb_w, 12.0 * m.s, pal.amber.fade(alpha), align_center(), None);
        }

        // Away Name & `AWAY` + Away Crest
        let acx = body.x + body.w - pad - hero_crest;
        draw_club_crest_or_badge(c, pal, f, &sport_logo_key(&inp.sport.league_slug, &live.away_id), &live.away_abbr, live.away_color, acx, mid_y - hero_crest * 0.5, hero_crest, alpha);
        let anx = sb_x + sb_w + 8.0;
        let anw = (acx - anx - 9.0).max(40.0);
        c.draw_text(&live.away_name, &f.ui_12, anx, mid_y - 13.0 * m.s, anw, 16.0 * m.s, Rgba::hex(0xFFFFFF, 0.98 * alpha), align_right(), f.ellipsis_ui_12.as_ref());
        c.draw_tracked_label("AWAY", &f.focus_label, anx, mid_y + 2.0 * m.s, anw, 11.0 * m.s, Rgba::hex(0xFFFFFF, 0.38 * alpha), align_right(), 0.55, None);

        if m.is_spacious() && !live.scorers_summary.is_empty() && !live.venue.is_empty() {
            c.draw_text(&live.scorers_summary, &f.ui_10, body.x + pad, hero_y + hero_h - 26.0 * m.s, body.w - pad * 2.0, 12.0 * m.s, Rgba::hex(0xFFFFFF, 0.62 * alpha), align_center(), f.ellipsis_ui_10.as_ref());
            c.draw_text(&live.venue, &f.mono_10, body.x + pad, hero_y + hero_h - 13.5 * m.s, body.w - pad * 2.0, 11.5 * m.s, Rgba::hex(0xFFFFFF, 0.42 * alpha), align_center(), f.ellipsis_mono_10.as_ref());
        } else {
            let foot = if !live.scorers_summary.is_empty() { live.scorers_summary.as_str() } else { live.venue.as_str() };
            if !foot.is_empty() {
                c.draw_text(foot, &f.ui_10, body.x + pad, hero_y + hero_h - 15.0 * m.s, body.w - pad * 2.0, 13.0 * m.s, Rgba::hex(0xFFFFFF, 0.52 * alpha), align_center(), f.ellipsis_ui_10.as_ref());
            }
        }
    } else if let Some(next_m) = inp.sport.upcoming.first() {
        let hdr_y = hero_y + (6.0 * m.s).round();
        let comp_lbl = format!("NEXT MATCH · {}", next_m.league.to_uppercase());
        c.draw_tracked_label(&comp_lbl, &f.mono_10, body.x + pad, hdr_y, body.w * 0.65, 13.0 * m.s, Rgba::hex(0xFFFFFF, 0.55 * alpha), align_left(), 0.4, f.ellipsis_mono_10.as_ref());
        let cd = next_m.countdown_label();
        c.draw_text(&cd, &f.mono_10, body.x + body.w - pad - 104.0 * m.s, hdr_y, 104.0 * m.s, 13.0 * m.s, pal.accent.fade(alpha), align_right(), None);

        let mid_y = hero_y + hero_h * 0.52;
        let sb_y = mid_y - sb_h * 0.5;

        // Home Crest + Name
        draw_club_crest_or_badge(c, pal, f, &sport_logo_key(&inp.sport.league_slug, &next_m.home_id), &next_m.home_abbr, next_m.home_color, body.x + pad, mid_y - hero_crest * 0.5, hero_crest, alpha);
        let hnx = body.x + pad + hero_crest + 9.0;
        let hnw = (sb_x - hnx - 8.0).max(40.0);
        c.draw_text(&next_m.home_name, &f.ui_12, hnx, mid_y - 13.0 * m.s, hnw, 16.0 * m.s, Rgba::hex(0xFFFFFF, 0.98 * alpha), align_left(), f.ellipsis_ui_12.as_ref());
        c.draw_tracked_label("HOME", &f.focus_label, hnx, mid_y + 2.0 * m.s, hnw, 11.0 * m.s, Rgba::hex(0xFFFFFF, 0.38 * alpha), align_left(), 0.55, None);

        // Sculpted Center VS + Kickoff Block
        c.fill_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, Rgba::hex(0x040508, 0.72 * alpha));
        if pal.border_level > 0 {
            c.stroke_rr(sb_x, sb_y, sb_w, sb_h, sb_rad, 1.0, Rgba::hex(0xFFFFFF, 0.09 * alpha));
        }
        c.draw_tracked_label("VS", &f.mono_11_semi, sb_x, sb_y + 3.0, sb_w, 14.0 * m.s, pal.accent.fade(alpha), align_center(), 0.9, None);
        c.draw_text(&next_m.local_kickoff_label(inp.cfg.use_24h_clock), &f.mono_10, sb_x + 3.0, sb_y + 17.0 * m.s, sb_w - 6.0, 13.0 * m.s, Rgba::hex(0xFFFFFF, 0.72 * alpha), align_center(), f.ellipsis_mono_10.as_ref());

        // Away Name + Crest
        let acx = body.x + body.w - pad - hero_crest;
        draw_club_crest_or_badge(c, pal, f, &sport_logo_key(&inp.sport.league_slug, &next_m.away_id), &next_m.away_abbr, next_m.away_color, acx, mid_y - hero_crest * 0.5, hero_crest, alpha);
        let anx = sb_x + sb_w + 8.0;
        let anw = (acx - anx - 9.0).max(40.0);
        c.draw_text(&next_m.away_name, &f.ui_12, anx, mid_y - 13.0 * m.s, anw, 16.0 * m.s, Rgba::hex(0xFFFFFF, 0.98 * alpha), align_right(), f.ellipsis_ui_12.as_ref());
        c.draw_tracked_label("AWAY", &f.focus_label, anx, mid_y + 2.0 * m.s, anw, 11.0 * m.s, Rgba::hex(0xFFFFFF, 0.38 * alpha), align_right(), 0.55, None);

        if !next_m.venue.is_empty() {
            c.draw_text(&next_m.venue, &f.ui_10, body.x + pad, hero_y + hero_h - 15.0 * m.s, body.w - pad * 2.0, 13.0 * m.s, Rgba::hex(0xFFFFFF, 0.45 * alpha), align_center(), f.ellipsis_ui_10.as_ref());
        }
    } else {
        let msg = if inp.sport.loading {
            format!("Fetching {} fixtures…", inp.sport.team_name)
        } else if !inp.sport.last_error.is_empty() {
            format!("{} — click Refresh to retry", inp.sport.last_error)
        } else {
            "No upcoming fixtures scheduled".to_string()
        };
        c.draw_text(&msg, &f.ui_11_reg, body.x + pad, hero_y, body.w - pad * 2.0, hero_h, Rgba::hex(0xFFFFFF, 0.58 * alpha), align_center(), None);
    }

    // 3. DUAL LOWER INSTRUMENT WELLS: UPCOMING (56%) | RECENT RESULTS + ALERTS (44%)
    let bot_y = hero_y + hero_h + gap;
    let left_w = ((body.w - gap) * 0.56).round();
    let right_x = body.x + left_w + gap;
    let right_w = (body.w - left_w - gap).max(120.0);

    // Left: Upcoming Fixtures (with cached mini club crests & date-first formatting!)
    draw_surface_card(c, pal, Rect::new(body.x, bot_y, left_w, bot_h), cr, false, None, alpha);
    c.draw_tracked_label("UPCOMING", &f.focus_label, body.x + pad, bot_y + 5.0 * m.s, 84.0 * m.s, 12.0 * m.s, Rgba::hex(0xFFFFFF, 0.42 * alpha), align_left(), 0.65, None);

    let up_cap = if m.is_spacious() { 3usize } else if m.is_compact() { 1usize } else { 2usize };
    let skip_first = if inp.sport.live_match.is_none() { 1 } else { 0 };
    let row_y0 = bot_y + 18.0 * m.s;
    let row_step = ((bot_h - 22.0 * m.s) / up_cap as f32).max(15.0);
    let mini_sz = (row_step - 4.0).clamp(12.0, 15.0).round();
    for (ri, mt) in inp.sport.upcoming.iter().skip(skip_first).take(up_cap).enumerate() {
        let ry = row_y0 + ri as f32 * row_step;
        let ly = ry + (row_step - mini_sz) * 0.5;
        let mut ux = body.x + pad;
        let uh = sport_logo_key(&inp.sport.league_slug, &mt.home_id);
        let ua = sport_logo_key(&inp.sport.league_slug, &mt.away_id);
        draw_club_crest_or_badge(c, pal, f, &uh, &mt.home_abbr, mt.home_color, ux, ly, mini_sz, alpha);
        ux += mini_sz + 4.0;
        let aw = (26.0 * m.s).round();
        c.draw_text(&mt.home_abbr, &f.mono_10, ux, ry, aw, row_step, Rgba::hex(0xFFFFFF, 0.92 * alpha), align_left(), None);
        ux += aw;
        c.draw_text("v", &f.ui_10, ux, ry, 10.0, row_step, Rgba::hex(0xFFFFFF, 0.34 * alpha), align_center(), None);
        ux += 11.0;
        draw_club_crest_or_badge(c, pal, f, &ua, &mt.away_abbr, mt.away_color, ux, ly, mini_sz, alpha);
        ux += mini_sz + 4.0;
        c.draw_text(&mt.away_abbr, &f.mono_10, ux, ry, aw, row_step, Rgba::hex(0xFFFFFF, 0.92 * alpha), align_left(), None);
        let dt_x = ux + aw + 4.0;
        let dt_w = (body.x + left_w - pad - dt_x).max(42.0);
        let dstr = mt.short_local_date(inp.cfg.use_24h_clock);
        let meta = if m.is_compact() { dstr } else { format!("{} · {}", dstr, mt.league) };
        c.draw_text(&meta, &f.ui_10, dt_x, ry, dt_w, row_step, Rgba::hex(0xFFFFFF, 0.50 * alpha), align_right(), f.ellipsis_ui_10.as_ref());
    }

    // Right: Recent Result(s) + Interactive Kickoff Alerts (`1h` / `30m` / `15m`)
    draw_surface_card(c, pal, Rect::new(right_x, bot_y, right_w, bot_h), cr, false, None, alpha);
    let rem_h = (19.0 * m.s).round();
    let rem_y = bot_y + bot_h - rem_h - 6.0 * m.s;

    if m.is_spacious() {
        c.draw_tracked_label("RECENT", &f.focus_label, right_x + pad, bot_y + 5.0 * m.s, 72.0 * m.s, 12.0 * m.s, Rgba::hex(0xFFFFFF, 0.42 * alpha), align_left(), 0.65, None);
        let res_y0 = bot_y + 18.0 * m.s;
        let res_step = ((rem_y - res_y0 - 4.0) * 0.5).max(16.0);
        let bsz = (15.0 * m.s).round();
        let brad = if m.card_style == CardStyle::Sharp { 2.0 } else { 3.5 };
        for (ri, last) in inp.sport.recent.iter().take(2).enumerate() {
            let ry = res_y0 + ri as f32 * res_step;
            let rc = match last.favorite_result {
                'W' => pal.emerald,
                'D' => pal.amber,
                'L' => pal.danger,
                _ => pal.text_secondary,
            };
            let bx = right_x + right_w - pad - bsz;
            let by = ry + (res_step - bsz) * 0.5;
            c.fill_rr(bx, by, bsz, bsz, brad, rc.with_alpha(0.22 * alpha));
            c.draw_text(&last.favorite_result.to_string(), &f.mono_10, bx, by, bsz, bsz, rc.fade(alpha), align_center(), None);
            let res_txt = format!("{} {}-{} {}", last.home_abbr, last.home_score, last.away_score, last.away_abbr);
            c.draw_text(&res_txt, &f.mono_10, right_x + pad, ry, (bx - right_x - pad - 6.0).max(40.0), res_step, Rgba::hex(0xFFFFFF, (if ri == 0 { 0.94 } else { 0.62 }) * alpha), align_left(), f.ellipsis_mono_10.as_ref());
        }
    } else {
        let top_res_y = bot_y + 5.5 * m.s;
        let res_h = (18.0 * m.s).round();
        c.draw_tracked_label("LAST", &f.focus_label, right_x + pad, top_res_y, 30.0 * m.s, res_h, Rgba::hex(0xFFFFFF, 0.40 * alpha), align_left(), 0.5, None);
        if let Some(last) = inp.sport.recent.first() {
            let rc = match last.favorite_result {
                'W' => pal.emerald,
                'D' => pal.amber,
                'L' => pal.danger,
                _ => pal.text_secondary,
            };
            let bsz = (16.0 * m.s).round();
            let bx = right_x + right_w - pad - bsz;
            let by = top_res_y + (res_h - bsz) * 0.5;
            let brad = if m.card_style == CardStyle::Sharp { 2.0 } else { 3.5 };
            c.fill_rr(bx, by, bsz, bsz, brad, rc.with_alpha(0.22 * alpha));
            c.draw_text(&last.favorite_result.to_string(), &f.mono_10, bx, by, bsz, bsz, rc.fade(alpha), align_center(), None);

            let res_txt = format!("{} {}-{} {}", last.home_abbr, last.home_score, last.away_score, last.away_abbr);
            c.draw_text(&res_txt, &f.mono_10, right_x + pad + 32.0 * m.s, top_res_y, (bx - (right_x + pad + 36.0 * m.s)).max(40.0), res_h, Rgba::hex(0xFFFFFF, 0.92 * alpha), align_left(), f.ellipsis_mono_10.as_ref());
        }
    }

    let lbl_w = (36.0 * m.s).round();
    c.draw_tracked_label("ALERT", &f.focus_label, right_x + pad, rem_y, lbl_w, rem_h, Rgba::hex(0xFFFFFF, 0.40 * alpha), align_left(), 0.5, None);
    let chip_x0 = right_x + pad + lbl_w + 4.0;
    let chip_w = ((right_x + right_w - pad - chip_x0 - 8.0) / 3.0).max(28.0);
    let chip_rad = m.ctl_r(rem_h).min(6.0);
    let reminders = [
        (60u8, "1h", inp.cfg.sport_remind_60m),
        (30u8, "30m", inp.cfg.sport_remind_30m),
        (15u8, "15m", inp.cfg.sport_remind_15m),
    ];
    for (i, (mins, lbl, on)) in reminders.iter().enumerate() {
        let r = Rect::new(chip_x0 + i as f32 * (chip_w + 4.0), rem_y, chip_w, rem_h);
        let hov = is_hovered(inp, r);
        c.fill_rr(
            r.x,
            r.y,
            r.w,
            r.h,
            chip_rad,
            if *on {
                pal.accent.with_alpha(0.16 * alpha)
            } else {
                Rgba::hex(0xFFFFFF, (if hov { 0.08 } else { 0.03 }) * alpha)
            },
        );
        if *on || hov || pal.border_level > 0 {
            c.stroke_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                chip_rad,
                1.0,
                if *on {
                    pal.accent.with_alpha(0.80 * alpha)
                } else {
                    Rgba::hex(0xFFFFFF, (if hov { 0.24 } else { 0.10 }) * alpha)
                },
            );
        }
        c.draw_text(
            lbl,
            &f.mono_10,
            r.x,
            r.y,
            r.w,
            r.h,
            if *on { pal.accent } else { Rgba::hex(0xFFFFFF, if hov { 0.88 } else { 0.44 }) }.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget {
            rect: r,
            action: UiAction::SportToggleRemind(*mins),
        });
    }
}

fn draw_sport_team_picker(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;

    let hdr_h = (23.0 * m.s).round();
    let done_w = if inp.cfg.sport_configured { (54.0 * m.s).round() } else { 0.0 };
    let search_w = (body.w * if m.is_compact() { 0.50 } else { 0.44 }).clamp(150.0, 260.0);
    let search_x = body.x + body.w - done_w - (if done_w > 0.0 { 6.0 } else { 0.0 }) - search_w;

    c.draw_text(
        if m.is_compact() { "Follow a Team" } else { "Follow a Team · Live Matchday" },
        &f.ui_13_semi,
        body.x + 2.0,
        body.y,
        (search_x - body.x - 10.0).max(86.0),
        hdr_h,
        pal.text_primary.fade(alpha),
        align_left(),
        f.ellipsis_ui_13.as_ref(),
    );

    let sr = Rect::new(search_x, body.y, search_w, hdr_h);
    let sr_rad = m.ctl_r(hdr_h);
    draw_surface_card(
        c,
        pal,
        sr,
        sr_rad,
        inp.sport_search_active,
        if inp.sport_search_active { Some(pal.accent.with_alpha(0.85)) } else { None },
        alpha,
    );
    draw_search_icon(
        c,
        sr.x + 11.0,
        sr.y + sr.h * 0.5,
        m.s * 0.80,
        (if inp.sport_search_active { pal.accent } else { pal.text_muted }).fade(alpha),
    );
    let has_q = !inp.sport_search_query.is_empty();
    let q_disp = if inp.sport_search_active {
        format!("{}|", inp.sport_search_query)
    } else if has_q {
        inp.sport_search_query.to_string()
    } else {
        "Search Football, NBA, NFL, NHL, MLB…".to_string()
    };
    c.draw_text(
        &q_disp,
        &f.ui_11_reg,
        sr.x + 22.0,
        sr.y,
        sr.w - if has_q { 42.0 } else { 28.0 },
        sr.h,
        if has_q || inp.sport_search_active { pal.text_primary } else { pal.text_muted }.fade(alpha),
        align_left(),
        f.ellipsis_ui_11.as_ref(),
    );
    if has_q {
        let clr_r = Rect::new(sr.x + sr.w - 20.0, sr.y, 18.0, sr.h);
        draw_close_x_icon(c, clr_r.x + clr_r.w * 0.5, clr_r.y + clr_r.h * 0.5, m.s * 0.72, pal.text_muted.fade(alpha));
        hits.push(HitTarget { rect: clr_r, action: UiAction::SportClearSearch });
        hits.push(HitTarget { rect: Rect::new(sr.x, sr.y, sr.w - 20.0, sr.h), action: UiAction::SportFocusSearch });
    } else {
        hits.push(HitTarget { rect: sr, action: UiAction::SportFocusSearch });
    }

    if inp.cfg.sport_configured {
        let back_r = Rect::new(body.x + body.w - done_w, body.y, done_w, hdr_h);
        draw_chip(c, inp, f, back_r, "Done", false, false, alpha, hits, UiAction::SportClosePicker);
    }

    let filt_y = body.y + hdr_h + 6.0 * m.s;
    let filt_h = (22.0 * m.s).round();
    let filters = [
        (0u8, "Football"),
        (1, "NBA"),
        (2, "NFL"),
        (3, "NHL"),
        (4, "MLB"),
    ];
    let fg = (6.0 * m.s).round();
    let fw = (body.w - 4.0 * fg) / 5.0;
    for (i, (fid, lbl)) in filters.iter().enumerate() {
        let r = Rect::new(body.x + i as f32 * (fw + fg), filt_y, fw, filt_h);
        draw_chip(
            c,
            inp,
            f,
            r,
            lbl,
            !has_q && inp.sport_league_filter == *fid,
            true,
            alpha,
            hits,
            UiAction::SportSetFilter(*fid),
        );
    }

    let grid_y = filt_y + filt_h + m.gap;
    let grid_h = (body.y + body.h - grid_y).max(80.0);
    let cols = 4usize;
    let gx = m.gap;
    let gy = m.gap;
    let cw = (body.w - gx * (cols as f32 - 1.0)) / cols as f32;
    let tile_rad = m.tile_r();

    if has_q && inp.sport_search_query.trim().len() >= 2 {
        if inp.sport.search_loading {
            c.draw_text("Searching teams across all sports…", &f.ui_12, body.x, grid_y, body.w, grid_h, pal.text_secondary.fade(alpha), align_center(), None);
            return;
        }
        if inp.sport.search_results.is_empty() {
            c.draw_text("No teams matched — try another spelling", &f.ui_12, body.x, grid_y, body.w, grid_h, pal.text_muted.fade(alpha), align_center(), None);
            return;
        }
        let rows = if inp.sport.search_results.len() <= cols { 1usize } else { 2usize };
        let ch = if rows == 1 { (grid_h * 0.68).clamp(62.0 * m.s, 96.0 * m.s) } else { (grid_h - gy) * 0.5 };
        let row_y0 = if rows == 1 { grid_y + (grid_h - ch) * 0.5 } else { grid_y };
        for (slot, res) in inp.sport.search_results.iter().take(cols * rows).enumerate() {
            let col = slot % cols;
            let row = slot / cols;
            let r = Rect::new(body.x + col as f32 * (cw + gx), row_y0 + row as f32 * (ch + gy), cw, ch);
            let selected = inp.cfg.sport_configured
                && inp.cfg.sport_team_id == res.id
                && inp.cfg.sport_league == res.league_slug;
            let hov = is_hovered(inp, r);
            draw_surface_card(
                c,
                pal,
                r,
                tile_rad,
                hov,
                if selected { Some(pal.accent) } else if hov { Some(pal.accent_border) } else { None },
                alpha,
            );
            if selected {
                c.fill_rr(r.x + 1.0, r.y + 1.0, (r.w - 2.0).max(2.0), (r.h - 2.0).max(2.0), (tile_rad - 1.0).max(2.0), pal.accent_soft.with_alpha(0.55 * alpha));
            }

            let logo_sz = (ch * 0.42).clamp(22.0, 38.0).round();
            let name_h = (15.0 * m.s).round();
            let sub_h = if m.is_spacious() { (12.0 * m.s).round() } else { 0.0 };
            let block_h = logo_sz + 4.0 + name_h + sub_h;
            let lx = r.x + (r.w - logo_sz) * 0.5;
            let ly = r.y + (r.h - block_h) * 0.5;
            let skey = sport_logo_key(&res.league_slug, &res.id);
            draw_club_crest_or_badge(c, pal, f, &skey, &res.abbr, 0x3B4254, lx, ly, logo_sz, alpha);
            c.draw_text(
                &res.name,
                &f.ui_11,
                r.x + 4.0,
                ly + logo_sz + 4.0,
                r.w - 8.0,
                name_h,
                if selected { pal.accent } else { pal.text_primary }.fade(alpha),
                align_center(),
                f.ellipsis_ui_11.as_ref(),
            );
            if m.is_spacious() {
                c.draw_text(
                    &res.abbr,
                    &f.mono_10,
                    r.x + 4.0,
                    ly + logo_sz + 4.0 + name_h,
                    r.w - 8.0,
                    sub_h,
                    pal.text_muted.fade(alpha),
                    align_center(),
                    None,
                );
            }
            hits.push(HitTarget { rect: r, action: UiAction::SportSelectSearch(slot) });
        }
        return;
    }

    let g = inp.sport_league_filter.min(4);
    let matching: Vec<(usize, &crate::sport::ClubPreset)> = CLUB_PRESETS
        .iter()
        .enumerate()
        .filter(|(_, club)| club.group == g)
        .take(8)
        .collect();

    let rows = if matching.len() <= cols { 1usize } else { 2usize };
    let ch = if rows == 1 {
        (grid_h * 0.66).clamp(62.0 * m.s, 96.0 * m.s)
    } else {
        (grid_h - gy) * 0.5
    };
    let row_y0 = if rows == 1 { grid_y + (grid_h - ch) * 0.5 } else { grid_y };

    for (slot, (preset_idx, club)) in matching.into_iter().take(cols * rows).enumerate() {
        let col = slot % cols;
        let row = slot / cols;
        let r = Rect::new(body.x + col as f32 * (cw + gx), row_y0 + row as f32 * (ch + gy), cw, ch);
        let selected = inp.cfg.sport_configured
            && inp.cfg.sport_team_id == club.id
            && inp.cfg.sport_league == club.league_slug;
        let hov = is_hovered(inp, r);

        draw_surface_card(
            c,
            pal,
            r,
            tile_rad,
            hov,
            if selected { Some(pal.accent) } else if hov { Some(pal.accent_border) } else { None },
            alpha,
        );
        if selected {
            c.fill_rr(r.x + 1.0, r.y + 1.0, (r.w - 2.0).max(2.0), (r.h - 2.0).max(2.0), (tile_rad - 1.0).max(2.0), pal.accent_soft.with_alpha(0.55 * alpha));
        }

        let logo_sz = (ch * 0.44).clamp(22.0, 42.0).round();
        let name_h = (16.0 * m.s).round();
        let sub_h = if m.is_spacious() { (12.0 * m.s).round() } else { 0.0 };
        let block_h = logo_sz + 4.0 + name_h + sub_h;
        let lx = r.x + (r.w - logo_sz) * 0.5;
        let ly = r.y + (r.h - block_h) * 0.5;

        let pkey = sport_logo_key(club.league_slug, club.id);
        draw_club_crest_or_badge(c, pal, f, &pkey, club.abbr, 0x3B4254, lx, ly, logo_sz, alpha);
        c.draw_text(
            club.name,
            &f.ui_11,
            r.x + 4.0,
            ly + logo_sz + 4.0,
            r.w - 8.0,
            name_h,
            if selected { pal.accent } else { pal.text_primary }.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
        if m.is_spacious() {
            c.draw_text(
                club.abbr,
                &f.mono_10,
                r.x + 4.0,
                ly + logo_sz + 4.0 + name_h,
                r.w - 8.0,
                sub_h,
                pal.text_muted.fade(alpha),
                align_center(),
                None,
            );
        }
        hits.push(HitTarget { rect: r, action: UiAction::SportSelectClub(preset_idx) });
    }
}

// =============================================================================
// TAB 5: SYSTEM TELEMETRY & QUICK PC INTEGRATIONS
// =============================================================================
#[derive(Clone, Copy)]
enum SysTileIcon {
    Cpu,
    Ram,
    Storage,
    Gpu,
}

fn draw_sys_ring_tile(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    f: &FontSet,
    m: LayoutMetrics,
    r: Rect,
    cr: f32,
    title: &str,
    corner_badge: Option<(&str, Rgba)>,
    color: Rgba,
    icon: SysTileIcon,
    pct: f32,
    pct_text: &str,
    sub_text: &str,
    vram_bar: Option<f32>,
    sparkline: Option<&[u8]>,
    alpha: f32,
) {
    let tile_rim = match pal.border_level {
        0 if pal.material == ThemeMaterial::LiquidGlass => Some(color.with_alpha(0.18)),
        0 => None,
        1 => Some(color.with_alpha(0.18)),
        _ => Some(color.with_alpha(0.54)),
    };
    draw_surface_card(c, pal, r, cr, false, tile_rim, alpha);

    // Subtle colored top-edge specular whisper (ties each tile's signature hue into the rim)
    if pal.border_level > 0 {
        let glint_inset = cr.min(r.w * 0.22);
        c.draw_line(
            r.x + glint_inset,
            r.y + 1.0,
            r.x + r.w - glint_inset,
            r.y + 1.0,
            1.0,
            color.with_alpha(if pal.border_level == 2 { 0.36 } else { 0.16 } * alpha),
        );
    }

    let pad_x = (13.0 * m.s).round();
    let pad_top = (6.5 * m.s).round();
    let hdr_h = (15.0 * m.s).round();

    // Confident domain title (top-left) — tracked uppercase on Graphite, crisp SemiBold elsewhere
    let badge_w = if corner_badge.is_some() { 68.0 * m.s } else { 0.0 };
    if pal.material == ThemeMaterial::GraphiteConsole {
        let up = title.to_ascii_uppercase();
        c.draw_tracked_label(
            &up,
            &f.focus_label,
            r.x + pad_x,
            r.y + pad_top,
            (r.w - pad_x * 2.0 - badge_w).max(40.0),
            hdr_h,
            color.fade(alpha),
            align_left(),
            0.75,
            None,
        );
    } else {
        c.draw_text(
            title,
            &f.ui_12,
            r.x + pad_x,
            r.y + pad_top,
            (r.w - pad_x * 2.0 - badge_w).max(40.0),
            hdr_h,
            color.fade(alpha),
            align_left(),
            None,
        );
    }
    if let Some((btxt, bcol)) = corner_badge {
        c.draw_text(
            btxt,
            &f.focus_label,
            r.x + r.w - pad_x - badge_w,
            r.y + pad_top + 0.5,
            badge_w,
            hdr_h,
            bcol.fade(alpha),
            align_right(),
            None,
        );
    }

    // Lower gauge + hero readout band — distinct theme-native dial materiality!
    let band_y = r.y + pad_top + hdr_h + (1.0 * m.s).round();
    let band_h = (r.y + r.h - band_y - (6.0 * m.s).round()).max(36.0);
    let max_ring_r = if m.is_spacious() { 26.0 } else { 22.0 };
    let ring_r = (band_h * 0.42).clamp(15.5, max_ring_r);
    let ring_sw = (3.9 * m.s).clamp(3.3, 4.7);
    let ring_cx = r.x + pad_x + ring_r + 1.0;
    let ring_cy = band_y + band_h * 0.5;
    let clamped_pct = pct.clamp(0.0, 100.0);
    let track_a = if pal.is_light { 0.16 } else { 0.20 };
    let inner_r = (ring_r - ring_sw * 0.5).max(4.0);

    match pal.material {
        ThemeMaterial::GraphiteConsole => {
            c.fill_circle(ring_cx, ring_cy, inner_r, Rgba::hex(0x06080C, 0.92 * alpha));
            c.stroke_circle(ring_cx, ring_cy, inner_r, 0.85, Rgba::hex(0xE8EEF8, 0.10 * alpha));
            c.draw_segmented_ring(
                ring_cx,
                ring_cy,
                ring_r,
                24,
                clamped_pct,
                (ring_sw * 0.88).clamp(2.8, 4.0),
                color.fade(alpha),
                color.with_alpha(0.14 * alpha),
                color.with_alpha(0.18 * alpha),
            );
        }
        ThemeMaterial::LiquidGlass => {
            c.fill_radial_circle(
                ring_cx,
                ring_cy,
                ring_r * 1.65,
                color.with_alpha(0.13 * alpha),
                color.with_alpha(0.0),
            );
            c.fill_circle(ring_cx, ring_cy, inner_r, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            c.draw_arc_span(
                ring_cx,
                ring_cy,
                (inner_r - 1.4).max(3.0),
                -std::f32::consts::PI * 0.82,
                std::f32::consts::PI * 0.55,
                1.1,
                Rgba::hex(0xFFFFFF, 0.34 * alpha),
            );
            c.stroke_circle(ring_cx, ring_cy, ring_r, ring_sw, Rgba::hex(0xFFFFFF, 0.16 * alpha));
            if clamped_pct >= 99.5 {
                c.stroke_circle(ring_cx, ring_cy, ring_r, ring_sw + 2.6, color.with_alpha(0.22 * alpha));
                c.stroke_circle(ring_cx, ring_cy, ring_r, ring_sw, color.fade(alpha));
            } else if clamped_pct >= 0.35 {
                let sweep = (clamped_pct / 100.0).clamp(0.02, 0.999) * std::f32::consts::TAU;
                let start = -std::f32::consts::FRAC_PI_2;
                c.draw_arc_span(ring_cx, ring_cy, ring_r, start, sweep, ring_sw + 2.6, color.with_alpha(0.22 * alpha));
                c.draw_arc_span(ring_cx, ring_cy, ring_r, start, sweep, ring_sw, color.fade(alpha));
                if clamped_pct >= 3.0 {
                    let end_a = start + sweep;
                    let tip_x = ring_cx + ring_r * end_a.cos();
                    let tip_y = ring_cy + ring_r * end_a.sin();
                    c.fill_circle(tip_x, tip_y, (ring_sw * 0.38).clamp(1.2, 1.8), Rgba::hex(0xFFFFFF, 0.88 * alpha));
                }
            }
        }
        ThemeMaterial::ObsidianBento => {
            c.fill_radial_circle(
                ring_cx,
                ring_cy,
                ring_r * 1.72,
                color.with_alpha(0.11 * alpha),
                color.with_alpha(0.0),
            );
            c.fill_circle(ring_cx, ring_cy, inner_r, color.with_alpha(0.065 * alpha));
            c.stroke_circle(ring_cx, ring_cy, ring_r, ring_sw, color.with_alpha(track_a * alpha));

            if clamped_pct >= 99.5 {
                c.stroke_circle(ring_cx, ring_cy, ring_r, ring_sw + 2.6, color.with_alpha(0.18 * alpha));
                c.stroke_circle(ring_cx, ring_cy, ring_r, ring_sw, color.fade(alpha));
            } else if clamped_pct >= 0.35 {
                let sweep = (clamped_pct / 100.0).clamp(0.02, 0.999) * std::f32::consts::TAU;
                let start = -std::f32::consts::FRAC_PI_2;
                c.draw_arc_span(ring_cx, ring_cy, ring_r, start, sweep, ring_sw + 2.6, color.with_alpha(0.17 * alpha));
                c.draw_arc_span(ring_cx, ring_cy, ring_r, start, sweep, ring_sw, color.fade(alpha));
                if clamped_pct >= 3.0 {
                    let end_a = start + sweep;
                    let tip_x = ring_cx + ring_r * end_a.cos();
                    let tip_y = ring_cy + ring_r * end_a.sin();
                    let tip_col = color.mix(Rgba::hex(0xFFFFFF, 1.0), 0.42);
                    c.fill_circle(tip_x, tip_y, (ring_sw * 0.34).clamp(1.1, 1.6), tip_col.with_alpha(0.85 * alpha));
                }
            }
        }
    }

    // Centered crisp custom hardware icon inside the ring
    let ico_s = (ring_r / 20.0).clamp(0.78, 1.22);
    let ico_col = color.fade(alpha);
    match icon {
        SysTileIcon::Cpu => draw_cpu_chip_icon(c, ring_cx, ring_cy, ico_s, ico_col),
        SysTileIcon::Ram => draw_ram_stick_icon(c, ring_cx, ring_cy, ico_s, ico_col),
        SysTileIcon::Storage => draw_storage_drive_icon(c, ring_cx, ring_cy, ico_s, ico_col),
        SysTileIcon::Gpu => draw_gpu_card_icon(c, ring_cx, ring_cy, ico_s, ico_col),
    }

    // Right metric block (Unified bold hero % + detail subtitle + optional micro-bar OR Spacious live sparkline!)
    let val_x = ring_cx + ring_r + (13.0 * m.s).round();
    let val_w = (r.x + r.w - val_x - pad_x).max(40.0);
    let hero_font = if m.s < 0.97 { &f.mono_17_bold } else { &f.mono_22_bold };

    if let Some(samples) = sparkline.filter(|s| s.len() >= 2) {
        let pct_h = (22.0 * m.s).round();
        let sub_h = (12.0 * m.s).round();
        let sp_gap = (4.0 * m.s).round();
        let sp_h = (13.0 * m.s).round();
        let blk_h = pct_h + sub_h + sp_gap + sp_h;
        let py = (ring_cy - blk_h * 0.5 - 0.5).round();
        let sy = py + pct_h;
        let sp_y = sy + sub_h + sp_gap;

        c.draw_text(pct_text, hero_font, val_x, py, val_w, pct_h, pal.text_primary.fade(alpha), align_left(), None);
        c.draw_text(sub_text, &f.mono_10, val_x, sy, val_w, sub_h, pal.text_secondary.fade(alpha), align_left(), f.ellipsis_mono_10.as_ref());

        // Delicate 16-sample live CPU telemetry sparkline!
        let bw = (val_w - 2.0).max(44.0);
        c.draw_line(val_x, sp_y + sp_h, val_x + bw, sp_y + sp_h, 1.0, color.with_alpha(0.14 * alpha));
        let n = samples.len();
        let dx = bw / (n - 1).max(1) as f32;
        for i in 0..(n - 1) {
            let x0 = val_x + i as f32 * dx;
            let x1 = val_x + (i + 1) as f32 * dx;
            let y0 = sp_y + sp_h - (samples[i].min(100) as f32 / 100.0) * (sp_h - 1.5) - 0.8;
            let y1 = sp_y + sp_h - (samples[i + 1].min(100) as f32 / 100.0) * (sp_h - 1.5) - 0.8;
            let seg_a = (0.35 + 0.65 * (i as f32 / (n - 1) as f32)) * alpha;
            c.draw_line(x0, y0, x1, y1, 1.45, color.with_alpha(seg_a));
        }
        let last_y = sp_y + sp_h - (samples[n - 1].min(100) as f32 / 100.0) * (sp_h - 1.5) - 0.8;
        c.fill_circle(val_x + bw, last_y, 2.0, color.mix(Rgba::hex(0xFFFFFF, 1.0), 0.35).fade(alpha));
    } else if let Some(vram_frac) = vram_bar {
        let pct_h = (if m.s < 0.97 { 19.0 } else { 23.0 } * m.s).round();
        let sub_h = (13.0 * m.s).round();
        let bar_gap = (2.5 * m.s).round();
        let bar_h = (3.0 * m.s).clamp(2.5, 3.6);
        let blk_h = pct_h + sub_h + bar_gap + bar_h;
        let py = (ring_cy - blk_h * 0.5 - 0.5).round();
        let sy = py + pct_h;
        let by = sy + sub_h + bar_gap;

        c.draw_text(
            pct_text,
            hero_font,
            val_x,
            py,
            val_w,
            pct_h,
            pal.text_primary.fade(alpha),
            align_left(),
            None,
        );
        c.draw_text(
            sub_text,
            &f.mono_10,
            val_x,
            sy,
            val_w,
            sub_h,
            pal.text_secondary.fade(alpha),
            align_left(),
            f.ellipsis_mono_10.as_ref(),
        );
        let bw = (val_w - 2.0).max(36.0);
        c.fill_rr(val_x, by, bw, bar_h, bar_h * 0.5, color.with_alpha(track_a * alpha));
        let fill_w = (bw * vram_frac.clamp(0.0, 1.0)).clamp(0.0, bw.max(0.0));
        if fill_w > 0.5 {
            let fw = fill_w.max(bar_h);
            c.fill_rr(val_x, by, fw, bar_h, bar_h * 0.5, color.with_alpha(0.94 * alpha));
            let cap_col = color.mix(Rgba::hex(0xFFFFFF, 1.0), 0.38);
            c.fill_circle(val_x + fw - bar_h * 0.5, by + bar_h * 0.5, bar_h * 0.35, cap_col.with_alpha(0.75 * alpha));
        }
    } else {
        let pct_h = (if m.s < 0.97 { 20.0 } else { 25.0 } * m.s).round();
        let sub_h = (14.0 * m.s).round();
        let blk_h = pct_h + sub_h;
        let py = (ring_cy - blk_h * 0.5 - 1.0).round();
        let sy = py + pct_h;

        c.draw_text(
            pct_text,
            hero_font,
            val_x,
            py,
            val_w,
            pct_h,
            pal.text_primary.fade(alpha),
            align_left(),
            None,
        );
        c.draw_text(
            sub_text,
            &f.ui_11_reg,
            val_x,
            sy,
            val_w,
            sub_h,
            pal.text_secondary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    }
}

fn draw_tab_system(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    if inp.pal.material == ThemeMaterial::GraphiteConsole {
        draw_tab_system_graphite(c, inp, f, m, body, alpha, hits);
        return;
    }
    let pal = inp.pal;
    let dock_h = (42.0 * m.s).round();
    let dock_gap = (7.0 * m.s).round();
    let grid_gap = (7.0 * m.s).round();
    let grid_h = (body.h - dock_h - dock_gap).max(112.0);
    let tw = (body.w - grid_gap) * 0.5;
    let th = (grid_h - grid_gap) * 0.5;
    let tile_cr = m.tile_r();

    let col_cpu = Rgba::hex(0x7C84FF, 1.0);
    let col_mem = Rgba::hex(0x22D3EE, 1.0);
    let col_disk = Rgba::hex(0xF59E0B, 1.0);
    let col_gpu = Rgba::hex(0xA855F7, 1.0);

    // 1. Top-Left: CPU (Spacious unlocks live 16-sample sparkline + quiet Uptime whisper!)
    let r_cpu = Rect::new(body.x, body.y, tw, th);
    let cpu_pct_txt = format!("{:.0}%", inp.system.cpu_pct.clamp(0.0, 100.0));
    let uptime_owned = if m.is_spacious() && inp.system.uptime_secs > 0 {
        Some(inp.system.format_uptime())
    } else {
        None
    };
    let cpu_badge = uptime_owned.as_deref().map(|s| (s, pal.text_muted.with_alpha(0.68)));
    let cpu_spark = if m.is_spacious() && inp.system.cpu_history_len >= 2 {
        Some(&inp.system.cpu_history[..inp.system.cpu_history_len as usize])
    } else {
        None
    };
    draw_sys_ring_tile(
        c,
        pal,
        f,
        m,
        r_cpu,
        tile_cr,
        "CPU",
        cpu_badge,
        col_cpu,
        SysTileIcon::Cpu,
        inp.sys_rings[0],
        &cpu_pct_txt,
        "Usage",
        None,
        cpu_spark,
        alpha,
    );

    // 2. Top-Right: Memory (Spacious adds sleek matching micro-bar!)
    let r_mem = Rect::new(body.x + tw + grid_gap, body.y, tw, th);
    let mem_pct_txt = format!("{:.0}%", inp.system.ram_pct.clamp(0.0, 100.0));
    let mem_sub = if inp.system.ram_used_gb < 10.0 {
        format!("{:.1} / {:.0} GB", inp.system.ram_used_gb, inp.system.ram_total_gb)
    } else {
        format!("{:.0} / {:.0} GB", inp.system.ram_used_gb, inp.system.ram_total_gb)
    };
    let mem_bar = m.is_spacious().then_some((inp.system.ram_pct / 100.0).clamp(0.0, 1.0));
    draw_sys_ring_tile(
        c,
        pal,
        f,
        m,
        r_mem,
        tile_cr,
        "Memory",
        None,
        col_mem,
        SysTileIcon::Ram,
        inp.sys_rings[1],
        &mem_pct_txt,
        &mem_sub,
        mem_bar,
        None,
        alpha,
    );

    // 3. Bottom-Left: Storage (Spacious adds sleek matching micro-bar!)
    let r_disk = Rect::new(body.x, body.y + th + grid_gap, tw, th);
    let disk_pct_txt = if inp.system.disk_total_gb > 0.0 {
        format!("{:.0}%", inp.system.disk_used_pct.clamp(0.0, 100.0))
    } else {
        "—".to_string()
    };
    let disk_sub = if inp.system.disk_total_gb <= 0.0 {
        "Scanning…".to_string()
    } else if inp.system.disk_free_gb >= 1000.0 {
        format!("{:.1} TB free", inp.system.disk_free_gb / 1024.0)
    } else {
        format!("{:.0} GB free", inp.system.disk_free_gb)
    };
    let drive_badge = (!inp.system.disk_drive.is_empty())
        .then_some((inp.system.disk_drive.as_str(), pal.text_muted.with_alpha(0.68)));
    let disk_bar = (m.is_spacious() && inp.system.disk_total_gb > 0.0)
        .then_some((inp.system.disk_used_pct / 100.0).clamp(0.0, 1.0));
    draw_sys_ring_tile(
        c,
        pal,
        f,
        m,
        r_disk,
        tile_cr,
        "Storage",
        drive_badge,
        col_disk,
        SysTileIcon::Storage,
        inp.sys_rings[2],
        &disk_pct_txt,
        &disk_sub,
        disk_bar,
        None,
        alpha,
    );

    // 4. Bottom-Right: GPU (circular usage ring + dedicated VRAM readout & micro-bar below)
    let r_gpu = Rect::new(body.x + tw + grid_gap, body.y + th + grid_gap, tw, th);
    let gpu_pct_txt = inp
        .system
        .gpu_util_pct
        .map(|u| format!("{}%", u))
        .unwrap_or_else(|| "0%".to_string());
    let temp_owned = inp.system.gpu_temp_c.map(|t| format!("{}°C", t));
    let temp_col = match inp.system.gpu_temp_c {
        Some(t) if t >= 78 => pal.danger,
        Some(t) if t >= 66 => pal.amber,
        _ => pal.text_muted.with_alpha(0.75),
    };
    let gpu_badge = temp_owned.as_deref().map(|s| (s, temp_col));
    let (vram_sub, vram_frac) = match (inp.system.gpu_vram_used_gb, inp.system.gpu_vram_total_gb) {
        (Some(vu), Some(vt)) if vt > 0.05 => {
            let lbl = if (vt - vt.round()).abs() < 0.08 {
                format!("VRAM {:.1} / {:.0} GB", vu, vt.round())
            } else {
                format!("VRAM {:.1} / {:.1} GB", vu, vt)
            };
            (lbl, (vu / vt).clamp(0.0, 1.0))
        }
        _ => ("VRAM —".to_string(), 0.0),
    };
    draw_sys_ring_tile(
        c,
        pal,
        f,
        m,
        r_gpu,
        tile_cr,
        "GPU",
        gpu_badge,
        col_gpu,
        SysTileIcon::Gpu,
        inp.sys_rings[3],
        &gpu_pct_txt,
        &vram_sub,
        Some(vram_frac),
        None,
        alpha,
    );

    // Bottom Quick-Action Dock: 4 (Compact/Standard) or 6 (Spacious) User-Customizable App Slots | Mic + Caffeinate + Snip
    let app_slots = quick_app_visible_slots(m.scale);
    let total_tiles = app_slots + 3;
    let dy = body.y + grid_h + dock_gap;
    let dg = (5.0 * m.s).round();
    let sep_gap = (11.0 * m.s).round();
    let dw = (body.w - dg * (total_tiles as f32 - 2.0) - sep_gap) / total_tiles as f32;
    let dock_rad = m.tile_r();

    for slot_idx in 0..app_slots {
        let r = Rect::new(body.x + slot_idx as f32 * (dw + dg), dy, dw, dock_h);
        let hov = is_hovered(inp, r);
        let slot = inp.cfg.quick_apps.get(slot_idx);
        let is_empty = slot.map_or(true, |s| s.is_empty());

        draw_surface_card(
            c,
            pal,
            r,
            dock_rad,
            hov,
            if hov { Some(pal.accent_border.with_alpha(0.55)) } else { None },
            alpha,
        );

        let ico_sz = (16.0 * m.s).clamp(14.0, 19.0);
        let ico_cx = r.x + r.w * 0.5;
        let ico_y = r.y + (r.h * 0.34 - ico_sz * 0.5).max(4.0);
        let cy_ico = ico_y + ico_sz * 0.5;

        if is_empty {
            let plus_col = if hov { pal.accent } else { pal.text_muted }.fade(alpha);
            if hov {
                c.fill_radial_circle(
                    ico_cx,
                    cy_ico,
                    11.0 * m.s,
                    pal.accent.with_alpha(0.14 * alpha),
                    pal.accent.with_alpha(0.0),
                );
            }
            let arm = 4.4 * m.s;
            c.draw_line(ico_cx - arm, cy_ico, ico_cx + arm, cy_ico, 1.4 * m.s, plus_col);
            c.draw_line(ico_cx, cy_ico - arm, ico_cx, cy_ico + arm, 1.4 * m.s, plus_col);
            c.draw_text(
                "Add App",
                &f.ui_10,
                r.x + 2.0,
                r.y + r.h - (16.0 * m.s).round(),
                r.w - 4.0,
                (14.0 * m.s).round(),
                if hov { pal.text_primary } else { pal.text_muted.with_alpha(0.84) }.fade(alpha),
                align_center(),
                None,
            );
            hits.push(HitTarget {
                rect: r,
                action: UiAction::QuickAppPick(slot_idx),
            });
        } else {
            let icon_key = dock_slot_icon_key(slot_idx);
            let drew_bitmap = c.draw_app_icon(&icon_key, ico_cx - ico_sz * 0.5, ico_y, ico_sz, alpha);
            if !drew_bitmap {
                c.fill_circle(
                    ico_cx,
                    cy_ico,
                    4.0 * m.s,
                    if hov { pal.accent } else { pal.text_secondary }.fade(alpha),
                );
            }
            let lbl = slot
                .map(|s| s.name.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("App");
            c.draw_text(
                lbl,
                &f.ui_10,
                r.x + 2.0,
                r.y + r.h - (16.0 * m.s).round(),
                r.w - 4.0,
                (14.0 * m.s).round(),
                if hov { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                align_center(),
                f.ellipsis_ui_10.as_ref(),
            );
            let edit_sz = (14.0 * m.s).round();
            let edit_r = Rect::new(r.x + r.w - edit_sz - 2.0, r.y + 2.0, edit_sz, edit_sz);
            if hov {
                let edit_hov = is_hovered(inp, edit_r);
                c.fill_rr(
                    edit_r.x,
                    edit_r.y,
                    edit_r.w,
                    edit_r.h,
                    edit_sz * 0.5,
                    if edit_hov { pal.accent } else { pal.bg_pill_inactive }.fade(alpha),
                );
                let dot_c = if edit_hov { pal.bg_shell } else { pal.text_primary }.fade(alpha);
                let ex = edit_r.x + edit_r.w * 0.5;
                let ey = edit_r.y + edit_r.h * 0.5;
                c.draw_line(ex - 2.3, ey + 2.3, ex + 2.3, ey - 2.3, 1.35, dot_c);
                hits.push(HitTarget {
                    rect: edit_r,
                    action: UiAction::QuickAppPick(slot_idx),
                });
            }
            hits.push(HitTarget {
                rect: r,
                action: UiAction::QuickAppLaunch(slot_idx),
            });
        }
    }

    // Subtle vertical hairline dividing Quick Apps from System Controls
    let apps_end_x = body.x + app_slots as f32 * dw + (app_slots as f32 - 1.0) * dg;
    let sep_x = apps_end_x + sep_gap * 0.5;
    c.draw_line(
        sep_x,
        dy + (8.0 * m.s).round(),
        sep_x,
        dy + dock_h - (8.0 * m.s).round(),
        1.0,
        pal.border_card.with_alpha(0.75 * alpha),
    );
    let ctl_start_x = apps_end_x + sep_gap;

    // Built-in System Controls (Mic Mute, Caffeinate Coffee Mug, Screen Snip)
    let builtins: [(&str, u8, bool, UiAction); 3] = [
        (if inp.audio.mic_muted { "Muted" } else { "Mic" }, 2, inp.audio.mic_muted, UiAction::QuickMicMute),
        ("Caffeinate", 3, inp.system.caffeine_on, UiAction::QuickCaffeine),
        ("Snip", 4, false, UiAction::QuickSnip),
    ];
    for (offset, (lbl, icon_kind, active, act)) in builtins.iter().enumerate() {
        let r = Rect::new(ctl_start_x + offset as f32 * (dw + dg), dy, dw, dock_h);
        let hov = is_hovered(inp, r);
        let is_danger = *active && matches!(act, UiAction::QuickMicMute);
        let is_caffeine = *active && matches!(act, UiAction::QuickCaffeine);
        let caf_col = pal.amber;

        if is_danger {
            c.fill_rr(r.x, r.y, r.w, r.h, dock_rad, pal.danger.with_alpha(0.18 * alpha));
            if pal.border_level > 0 || hov {
                c.draw_line(
                    r.x + dock_rad,
                    r.y + 1.0,
                    r.x + r.w - dock_rad,
                    r.y + 1.0,
                    1.0,
                    pal.danger.mix(Rgba::hex(0xFFFFFF, 1.0), 0.35).with_alpha(0.32 * alpha),
                );
                c.stroke_rr(r.x, r.y, r.w, r.h, dock_rad, 1.0, pal.danger.with_alpha(0.68 * alpha));
            }
            c.fill_circle(r.x + r.w - 6.0 * m.s, r.y + 6.0 * m.s, 1.9 * m.s, pal.danger.fade(alpha));
        } else if is_caffeine {
            c.fill_rr(r.x, r.y, r.w, r.h, dock_rad, caf_col.with_alpha(0.18 * alpha));
            if pal.border_level > 0 || hov {
                c.draw_line(
                    r.x + dock_rad,
                    r.y + 1.0,
                    r.x + r.w - dock_rad,
                    r.y + 1.0,
                    1.0,
                    caf_col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.35).with_alpha(0.34 * alpha),
                );
                c.stroke_rr(r.x, r.y, r.w, r.h, dock_rad, 1.0, caf_col.with_alpha(0.68 * alpha));
            }
            c.fill_circle(r.x + r.w - 6.0 * m.s, r.y + 6.0 * m.s, 1.9 * m.s, caf_col.fade(alpha));
        } else {
            draw_surface_card(
                c,
                pal,
                r,
                dock_rad,
                hov,
                if hov { Some(pal.accent_border.with_alpha(0.50)) } else { None },
                alpha,
            );
        }

        let ico_sz = (16.0 * m.s).clamp(14.0, 19.0);
        let ico_cx = r.x + r.w * 0.5;
        let ico_y = r.y + (r.h * 0.34 - ico_sz * 0.5).max(4.0);
        let cy_ico = ico_y + ico_sz * 0.5;
        if is_caffeine {
            c.fill_radial_circle(ico_cx, cy_ico, 13.0 * m.s, caf_col.with_alpha(0.18 * alpha), caf_col.with_alpha(0.0));
        } else if is_danger {
            c.fill_radial_circle(ico_cx, cy_ico, 13.0 * m.s, pal.danger.with_alpha(0.18 * alpha), pal.danger.with_alpha(0.0));
        }
        let ico_col = if is_danger {
            pal.danger
        } else if is_caffeine {
            caf_col
        } else if hov {
            pal.text_primary
        } else {
            pal.text_secondary
        }
        .fade(alpha);

        match icon_kind {
            2 => draw_mic_icon(c, ico_cx, cy_ico, m.s * 0.85, inp.audio.mic_muted, ico_col),
            3 => draw_coffee_mug_icon(c, ico_cx, cy_ico + 0.5 * m.s, m.s * 0.88, inp.system.caffeine_on, ico_col),
            _ => draw_crop_icon(c, ico_cx, cy_ico, m.s * 0.85, ico_col),
        }

        let lbl_col = if is_danger {
            pal.danger
        } else if is_caffeine {
            caf_col
        } else if hov {
            pal.text_primary
        } else {
            pal.text_secondary
        };
        c.draw_text(
            lbl,
            &f.ui_10,
            r.x + 2.0,
            r.y + r.h - (16.0 * m.s).round(),
            r.w - 4.0,
            (14.0 * m.s).round(),
            lbl_col.fade(alpha),
            align_center(),
            f.ellipsis_ui_10.as_ref(),
        );
        hits.push(HitTarget { rect: r, action: *act });
    }
}

/// Bespoke #5 Graphite Cockpit Blade System Tab (exact Locked 5.2 — 4-Across Panoramic Virtual Cockpit Cluster!):
/// - Top Panoramic Row: 4 equal vertical `cockpit-well` dial pods (CPU Indigo, Memory Cyan, Storage Amber, GPU Violet)
///   with Spacious live CPU sparkline, RAM/Storage micro-bars, and raised dial ceiling!
/// - Bottom Brushed Switchboard Dock: 4 (or 6 on Spacious) Quick-App slots + inline `Mic` / `Awake` / `Snip` pills!
fn draw_tab_system_graphite(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;
    let gap = (7.0 * m.s).round();
    let dock_h = (32.0 * m.s).round().clamp(28.0, 36.0);
    let cluster_h = (body.h - dock_h - gap).max(110.0);
    let pod_w = ((body.w - gap * 3.0) / 4.0).floor();

    let col_cpu = Rgba::hex(0x818CF8, 1.0);
    let col_mem = Rgba::hex(0x22D3EE, 1.0);
    let col_disk = Rgba::hex(0xF59E0B, 1.0);
    let col_gpu = Rgba::hex(0xA78BFA, 1.0);

    let cpu_pct = format!("{:.0}%", inp.system.cpu_pct.clamp(0.0, 100.0));
    let cpu_sub = if m.is_spacious() && inp.system.uptime_secs > 0 {
        inp.system.format_uptime()
    } else {
        "Usage".to_string()
    };
    let mem_pct = format!("{:.0}%", inp.system.ram_pct.clamp(0.0, 100.0));
    let mem_sub = if inp.system.ram_used_gb < 10.0 {
        format!("{:.1}/{:.0} GB", inp.system.ram_used_gb, inp.system.ram_total_gb)
    } else {
        format!("{:.0}/{:.0} GB", inp.system.ram_used_gb, inp.system.ram_total_gb)
    };
    let disk_pct = if inp.system.disk_total_gb > 0.0 {
        format!("{:.0}%", inp.system.disk_used_pct.clamp(0.0, 100.0))
    } else {
        "—".to_string()
    };
    let disk_sub = if inp.system.disk_total_gb <= 0.0 {
        "Scanning…".to_string()
    } else {
        let drv = if inp.system.disk_drive.is_empty() { "C:" } else { inp.system.disk_drive.as_str() };
        if inp.system.disk_free_gb >= 1000.0 {
            format!("{} {:.1}T free", drv, inp.system.disk_free_gb / 1024.0)
        } else {
            format!("{} {:.0} GB", drv, inp.system.disk_free_gb)
        }
    };
    let gpu_pct = inp.system.gpu_util_pct.map(|u| format!("{}%", u)).unwrap_or_else(|| "0%".to_string());
    let (gpu_sub, vram_frac) = match (inp.system.gpu_vram_used_gb, inp.system.gpu_vram_total_gb) {
        (Some(vu), Some(vt)) if vt > 0.05 => {
            let vtxt = format!("{:.1}/{:.0}G", vu, vt.round());
            let sub = if let Some(tc) = inp.system.gpu_temp_c {
                format!("{}°C · {}", tc, vtxt)
            } else {
                format!("VRAM {}", vtxt)
            };
            (sub, Some((vu / vt).clamp(0.0, 1.0)))
        }
        _ => (
            inp.system.gpu_temp_c.map(|tc| format!("{}°C", tc)).unwrap_or_else(|| "VRAM —".to_string()),
            Some(0.0),
        ),
    };

    let mem_bar = m.is_spacious().then_some((inp.system.ram_pct / 100.0).clamp(0.0, 1.0));
    let disk_bar = (m.is_spacious() && inp.system.disk_total_gb > 0.0)
        .then_some((inp.system.disk_used_pct / 100.0).clamp(0.0, 1.0));

    let pods: [(&str, Rgba, f32, String, String, Option<f32>); 4] = [
        ("CPU", col_cpu, inp.sys_rings[0], cpu_pct, cpu_sub, None),
        ("MEMORY", col_mem, inp.sys_rings[1], mem_pct, mem_sub, mem_bar),
        ("STORAGE", col_disk, inp.sys_rings[2], disk_pct, disk_sub, disk_bar),
        ("GPU", col_gpu, inp.sys_rings[3], gpu_pct, gpu_sub, vram_frac),
    ];

    let start_angle = std::f32::consts::FRAC_PI_4 * 3.0; // 135° (open-bottom Porsche Sport Chrono 270° sweep!)
    let full_sweep = std::f32::consts::FRAC_PI_2 * 3.0;  // 270°
    let pad_y = (9.0 * m.s).round();
    let lbl_h = (13.0 * m.s).round();
    let sub_h = (12.0 * m.s).round();
    let bar_h = (3.0 * m.s).clamp(2.5, 3.6);
    let max_dial_r = if m.is_spacious() { 35.0 } else { 30.0 };

    for (idx, (name, col, ring_val, pct_txt, sub_txt, bar_opt)) in pods.iter().enumerate() {
        let px = body.x + idx as f32 * (pod_w + gap);
        let pw = if idx == 3 { (body.x + body.w - px).max(pod_w) } else { pod_w };
        let r = Rect::new(px, body.y, pw, cluster_h);
        draw_surface_card(c, pal, r, cr, false, None, alpha);

        // Top Domain Label
        c.draw_tracked_label(
            name,
            &f.focus_label,
            r.x + 4.0,
            r.y + pad_y,
            r.w - 8.0,
            lbl_h,
            col.fade(alpha),
            align_center(),
            0.75,
            None,
        );

        // Centered 270° Open-Bottom Virtual Cockpit Dial
        let spark_reserve = if idx == 0 && m.is_spacious() && inp.system.cpu_history_len >= 2 { 11.0 } else { 0.0 };
        let bot_reserve = pad_y + sub_h + bar_h + 6.0 + spark_reserve;
        let dial_top = r.y + pad_y + lbl_h + 3.0;
        let dial_avail_h = (r.y + r.h - bot_reserve - dial_top).max(36.0);
        let dial_r = (dial_avail_h.min(r.w - 22.0) * 0.46).clamp(18.0, max_dial_r);
        let cx = r.x + r.w * 0.5;
        let cy = dial_top + dial_avail_h * 0.52;
        let sw = (3.6 * m.s).clamp(3.0, 4.4);
        let pct_clamped = ring_val.clamp(0.0, 100.0);

        c.draw_arc_span(cx, cy, dial_r, start_angle, full_sweep, sw, Rgba::hex(0xFFFFFF, 0.095 * alpha));
        if pct_clamped > 0.5 {
            let sweep = (pct_clamped / 100.0).clamp(0.02, 1.0) * full_sweep;
            c.draw_arc_span(cx, cy, dial_r, start_angle, sweep, sw + 2.4, col.with_alpha(0.18 * alpha));
            c.draw_arc_span(cx, cy, dial_r, start_angle, sweep, sw, col.fade(alpha));
        }

        // Bold Centered Percentage Numeral Inside the 270° Dial
        let pct_font = if m.s < 0.97 { &f.mono_12_semi } else { &f.ui_13_semi };
        c.draw_text(
            pct_txt,
            pct_font,
            cx - dial_r + 2.0,
            cy - 9.0 * m.s,
            (dial_r - 2.0) * 2.0,
            18.0 * m.s,
            Rgba::hex(0xFFFFFF, 0.98 * alpha),
            align_center(),
            None,
        );

        // Bottom Detail + Optional Micro-Bar OR Spacious CPU Sparkline
        let sy = r.y + r.h - pad_y - bar_h - 4.0 - sub_h - spark_reserve * 0.6;
        c.draw_text(
            sub_txt,
            &f.mono_10,
            r.x + 6.0,
            sy,
            r.w - 12.0,
            sub_h,
            Rgba::hex(0xFFFFFF, 0.54 * alpha),
            align_center(),
            f.ellipsis_mono_10.as_ref(),
        );
        if idx == 0 && m.is_spacious() && inp.system.cpu_history_len >= 2 {
            let samples = &inp.system.cpu_history[..inp.system.cpu_history_len as usize];
            let bx = r.x + (10.0 * m.s).round();
            let bw = (r.w - (20.0 * m.s).round()).max(24.0);
            let sp_h = 11.0;
            let sp_y = r.y + r.h - pad_y - sp_h;
            c.draw_line(bx, sp_y + sp_h, bx + bw, sp_y + sp_h, 1.0, col.with_alpha(0.16 * alpha));
            let n = samples.len();
            let dx = bw / (n - 1).max(1) as f32;
            for i in 0..(n - 1) {
                let x0 = bx + i as f32 * dx;
                let x1 = bx + (i + 1) as f32 * dx;
                let y0 = sp_y + sp_h - (samples[i].min(100) as f32 / 100.0) * (sp_h - 1.5) - 0.6;
                let y1 = sp_y + sp_h - (samples[i + 1].min(100) as f32 / 100.0) * (sp_h - 1.5) - 0.6;
                let seg_a = (0.35 + 0.65 * (i as f32 / (n - 1) as f32)) * alpha;
                c.draw_line(x0, y0, x1, y1, 1.35, col.with_alpha(seg_a));
            }
        } else if let Some(vf) = bar_opt {
            let bx = r.x + (10.0 * m.s).round();
            let bw = (r.w - (20.0 * m.s).round()).max(20.0);
            let by = r.y + r.h - pad_y - bar_h;
            c.fill_rr(bx, by, bw, bar_h, bar_h * 0.5, Rgba::hex(0xFFFFFF, 0.11 * alpha));
            if *vf > 0.01 {
                let fw = (bw * vf.clamp(0.0, 1.0)).clamp(bar_h.min(bw), bw);
                c.fill_rr(bx, by, fw, bar_h, bar_h * 0.5, col.fade(alpha));
            }
        }
    }

    // BOTTOM BRUSHED COCKPIT SWITCHBOARD DOCK (honors CardStyle::Sharp + 6 slots on Spacious!)
    let dy = body.y + cluster_h + gap;
    let btn_rad = m.ctl_r(dock_h).min(9.0);
    let dg = (5.0 * m.s).round();

    let mic_lbl = if inp.audio.mic_muted { "Muted" } else { "Mic" };
    let w_snip = (58.0 * m.s).round();
    let w_caf = (72.0 * m.s).round();
    let w_mic = (if inp.audio.mic_muted { 68.0 } else { 58.0 } * m.s).round();

    let snip_r = Rect::new(body.x + body.w - w_snip, dy, w_snip, dock_h);
    let caf_r = Rect::new(snip_r.x - dg - w_caf, dy, w_caf, dock_h);
    let mic_r = Rect::new(caf_r.x - dg - w_mic, dy, w_mic, dock_h);

    let app_slots = quick_app_visible_slots(m.scale);
    let apps_max_w = (mic_r.x - body.x - (14.0 * m.s).round()).max(120.0);
    let slot_w = ((apps_max_w - dg * (app_slots as f32 - 1.0)) / app_slots as f32).clamp(32.0 * m.s, 78.0 * m.s);
    for slot_idx in 0..app_slots {
        let sr = Rect::new(body.x + slot_idx as f32 * (slot_w + dg), dy, slot_w, dock_h);
        let hov = is_hovered(inp, sr);
        let slot = inp.cfg.quick_apps.get(slot_idx);
        let is_empty = slot.map_or(true, |s| s.is_empty());

        draw_surface_card(
            c,
            pal,
            sr,
            btn_rad,
            hov,
            if hov { Some(pal.accent_border.with_alpha(0.45)) } else { None },
            alpha,
        );
        if is_empty {
            let lbl = format!("+{}", slot_idx + 1);
            c.draw_text(
                &lbl,
                &f.mono_10,
                sr.x,
                sr.y,
                sr.w,
                sr.h,
                if hov { pal.accent } else { Rgba::hex(0xFFFFFF, 0.58) }.fade(alpha),
                align_center(),
                None,
            );
            hits.push(HitTarget {
                rect: sr,
                action: UiAction::QuickAppPick(slot_idx),
            });
        } else {
            let ico_sz = (14.0 * m.s).clamp(12.0, 16.0);
            let icon_key = dock_slot_icon_key(slot_idx);
            let show_lbl = sr.w >= 54.0 * m.s;
            let lbl = slot.map(|s| s.name.as_str()).filter(|s| !s.is_empty()).unwrap_or("App");
            let has_ico = c.app_icon_bitmaps.contains_key(&icon_key);
            let visual_ico_w = if has_ico { ico_sz } else { 7.0 * m.s };
            let (ix, tx, tw_avail) = if show_lbl {
                let gap = 5.0 * m.s;
                let max_tw = (sr.w - visual_ico_w - gap - 12.0).max(14.0);
                let tw = c.measure_text_width(lbl, &f.ui_10).min(max_tw);
                let grp_w = visual_ico_w + gap + tw;
                let gx = (sr.x + (sr.w - grp_w) * 0.5).max(sr.x + 6.0);
                (gx, gx + visual_ico_w + gap, (sr.x + sr.w - (gx + visual_ico_w + gap) - 5.0).max(14.0))
            } else {
                (sr.x + (sr.w - visual_ico_w) * 0.5, sr.x, 0.0)
            };
            let iy = sr.y + (sr.h - ico_sz) * 0.5;
            if !c.draw_app_icon(&icon_key, ix, iy, ico_sz, alpha) {
                c.fill_circle(ix + visual_ico_w * 0.5, sr.y + sr.h * 0.5, 3.2 * m.s, pal.accent.fade(alpha));
            }
            if show_lbl {
                c.draw_text(
                    lbl,
                    &f.ui_10,
                    tx,
                    sr.y,
                    tw_avail,
                    sr.h,
                    Rgba::hex(0xFFFFFF, (if hov { 0.98 } else { 0.80 }) * alpha),
                    align_left(),
                    f.ellipsis_ui_10.as_ref(),
                );
            }
            if hov {
                let esz = (13.0 * m.s).round();
                let er = Rect::new(sr.x + sr.w - esz - 2.0, sr.y + 2.0, esz, esz);
                let ehov = is_hovered(inp, er);
                c.fill_rr(er.x, er.y, er.w, er.h, esz * 0.5, if ehov { pal.accent } else { Rgba::hex(0x1E222A, 0.95) }.fade(alpha));
                let dc = if ehov { pal.text_on_accent } else { Rgba::hex(0xFFFFFF, 0.90) }.fade(alpha);
                c.draw_line(er.x + 3.5, er.y + er.h - 3.5, er.x + er.w - 3.5, er.y + 3.5, 1.2, dc);
                hits.push(HitTarget {
                    rect: er,
                    action: UiAction::QuickAppPick(slot_idx),
                });
            }
            hits.push(HitTarget {
                rect: sr,
                action: UiAction::QuickAppLaunch(slot_idx),
            });
        }
    }

    // Draw Inline Control Pills: Mic | Awake | Snip (respects Border Off cleanly!)
    let ctl_specs: [(Rect, &str, u8, bool, UiAction); 3] = [
        (mic_r, mic_lbl, 0, inp.audio.mic_muted, UiAction::QuickMicMute),
        (caf_r, "Awake", 1, inp.system.caffeine_on, UiAction::QuickCaffeine),
        (snip_r, "Snip", 2, false, UiAction::QuickSnip),
    ];
    for (r, lbl, kind, active, act) in ctl_specs {
        let hov = is_hovered(inp, r);
        let fg_col = if active && kind == 0 {
            c.fill_rr(r.x, r.y, r.w, r.h, btn_rad, pal.danger.fade(alpha));
            if pal.border_level > 0 || hov {
                c.stroke_rr(r.x, r.y, r.w, r.h, btn_rad, 1.0, Rgba::hex(0xFB7185, 0.85 * alpha));
            }
            Rgba::hex(0xFFFFFF, 1.0)
        } else if active && kind == 1 {
            c.fill_rr(r.x, r.y, r.w, r.h, btn_rad, pal.accent.fade(alpha));
            pal.text_on_accent
        } else {
            c.fill_rr(r.x, r.y, r.w, r.h, btn_rad, Rgba::hex(0xFFFFFF, (if hov { 0.11 } else { 0.055 }) * alpha));
            if pal.border_level > 0 || hov {
                c.stroke_rr(r.x, r.y, r.w, r.h, btn_rad, 1.0, Rgba::hex(0xFFFFFF, (if hov { 0.26 } else { 0.10 }) * alpha));
            }
            Rgba::hex(0xFFFFFF, if hov { 0.98 } else { 0.80 })
        };
        let icx = r.x + (13.0 * m.s).round();
        let icy = r.y + r.h * 0.5;
        match kind {
            0 => draw_mic_icon(c, icx, icy, m.s * 0.72, inp.audio.mic_muted, fg_col.fade(alpha)),
            1 => draw_coffee_mug_icon(c, icx, icy + 0.5 * m.s, m.s * 0.76, inp.system.caffeine_on, fg_col.fade(alpha)),
            _ => draw_crop_icon(c, icx, icy, m.s * 0.72, fg_col.fade(alpha)),
        }
        let lx = r.x + (22.0 * m.s).round();
        c.draw_text(
            lbl,
            &f.ui_10,
            lx,
            r.y,
            (r.x + r.w - lx - 4.0).max(20.0),
            r.h,
            fg_col.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget { rect: r, action: act });
    }
}

// =============================================================================
// TAB 6: CLIPBOARD HISTORY
// =============================================================================
fn draw_tab_clips(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;

    let top_h = (23.0 * m.s).round();
    let rows = clips_visible_rows(m.scale);
    let cnt = inp.vault.clips.len();
    let start = inp.clips_scroll.min(cnt.saturating_sub(rows));
    let hdr = if cnt > rows {
        let end = (start + rows).min(cnt);
        format!("CLIPBOARD · {}-{} OF {}", start + 1, end, cnt)
    } else if cnt > 0 {
        format!("CLIPBOARD · {} ITEMS", cnt)
    } else {
        "CLIPBOARD VAULT".to_string()
    };
    c.draw_tracked_label(
        &hdr,
        &f.mono_10,
        body.x + 2.0,
        body.y,
        body.w - 72.0 * m.s,
        top_h,
        pal.text_muted.fade(alpha),
        align_left(),
        0.55,
        None,
    );
    if !inp.vault.clips.is_empty() {
        let cw = (54.0 * m.s).round();
        let clr = Rect::new(body.x + body.w - cw, body.y, cw, (21.0 * m.s).round());
        draw_chip(c, inp, f, clr, "Clear", false, false, alpha, hits, UiAction::ClipClear);
    }

    let area = Rect::new(body.x, body.y + top_h + 6.0 * m.s, body.w, body.h - top_h - 6.0 * m.s);
    if inp.vault.clips.is_empty() {
        draw_surface_card(c, pal, area, cr, false, None, alpha);
        let cx = area.x + area.w * 0.5;
        let cy = area.y + area.h * 0.5 - 12.0 * m.s;
        c.fill_circle(cx, cy, 18.0 * m.s, pal.accent_soft.with_alpha(0.55 * alpha));
        draw_tab_icon(c, TabId::Clipboard, cx, cy, m.s * 1.15, pal.accent.fade(alpha));
        c.draw_text(
            "Clipboard Vault Empty",
            &f.ui_12,
            area.x + 12.0,
            cy + 22.0 * m.s,
            area.w - 24.0,
            16.0 * m.s,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        c.draw_text(
            "Copy any text or link — it lands here automatically for 1-click paste.",
            &f.ui_10,
            area.x + 16.0,
            cy + 38.0 * m.s,
            area.w - 32.0,
            14.0 * m.s,
            pal.text_muted.fade(alpha),
            align_center(),
            f.ellipsis_ui_10.as_ref(),
        );
        return;
    }

    let has_scroll = cnt > rows;
    let rail_reserve = if has_scroll { 8.0 } else { 0.0 };
    let gap = (6.0 * m.s).round();
    let rh = (area.h - gap * (rows as f32 - 1.0)) / rows as f32;
    let row_rad = m.tile_r();

    for slot in 0..rows {
        let idx = start + slot;
        let Some(clip) = inp.vault.clips.get(idx) else {
            break;
        };
        let r = Rect::new(area.x, area.y + slot as f32 * (rh + gap), area.w - rail_reserve, rh);
        let hov = is_hovered(inp, r);
        let rim = if clip.pinned {
            Some(pal.accent.with_alpha(0.45))
        } else if hov {
            Some(pal.accent_border.with_alpha(0.50))
        } else {
            None
        };
        draw_surface_card(c, pal, r, row_rad, hov, rim, alpha);

        // Pinned accent rail on left interior edge
        if clip.pinned {
            let bar_h = (r.h - 12.0).max(10.0);
            c.fill_rr(r.x + 4.0, r.y + (r.h - bar_h) * 0.5, 2.5, bar_h, 1.25, pal.accent.fade(alpha));
        }

        let tw = (42.0 * m.s).round();
        let time_x = r.x + if clip.pinned { 12.0 } else { 10.0 } * m.s;
        c.draw_text(&clip.time, &f.mono_10, time_x, r.y, tw, r.h, pal.text_muted.fade(alpha), align_left(), None);

        let btn_sz = (20.0 * m.s).round();
        let del_r = Rect::new(r.x + r.w - btn_sz - 6.0 * m.s, r.y + (r.h - btn_sz) * 0.5, btn_sz, btn_sz);
        let pin_r = Rect::new(del_r.x - btn_sz - 4.0 * m.s, r.y + (r.h - btn_sz) * 0.5, btn_sz, btn_sz);

        // Spacious unlocks crisp metadata badge (URL / lines / chars)!
        let meta_w = if m.is_spacious() { (48.0 * m.s).round() } else { 0.0 };
        if meta_w > 0.0 {
            let meta_lbl = if clip.text.starts_with("http://") || clip.text.starts_with("https://") {
                "URL".to_string()
            } else {
                let ln = clip.text.lines().count();
                if ln > 1 {
                    format!("{} ln", ln)
                } else {
                    format!("{} ch", clip.text.chars().count())
                }
            };
            let mx = pin_r.x - meta_w - 6.0;
            let mh = (16.0 * m.s).round();
            let my = r.y + (r.h - mh) * 0.5;
            c.fill_rr(mx, my, meta_w, mh, m.ctl_r(mh), Rgba::hex(0xFFFFFF, 0.055 * alpha));
            c.draw_text(&meta_lbl, &f.mono_10, mx, my, meta_w, mh, pal.text_muted.fade(alpha), align_center(), None);
        }

        let prev_x = time_x + tw + 6.0;
        let prev_right = pin_r.x - meta_w - if meta_w > 0.0 { 12.0 } else { 6.0 };
        c.draw_text(
            &clip.preview,
            &f.ui_12,
            prev_x,
            r.y,
            (prev_right - prev_x).max(40.0),
            r.h,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_12.as_ref(),
        );

        let pin_hov = is_hovered(inp, pin_r);
        let del_hov = is_hovered(inp, del_r);
        if pin_hov || clip.pinned {
            c.fill_rr(
                pin_r.x,
                pin_r.y,
                pin_r.w,
                pin_r.h,
                m.ctl_r(pin_r.h),
                pal.accent.with_alpha((if pin_hov { 0.22 } else { 0.12 }) * alpha),
            );
        }
        if del_hov {
            c.fill_rr(del_r.x, del_r.y, del_r.w, del_r.h, m.ctl_r(del_r.h), pal.danger.with_alpha(0.18 * alpha));
        }
        draw_pin_icon(
            c,
            pin_r.x + pin_r.w * 0.5,
            pin_r.y + pin_r.h * 0.5,
            m.s * 0.85,
            clip.pinned,
            if clip.pinned || pin_hov { pal.accent } else { pal.text_muted }.fade(alpha),
        );
        draw_close_x_icon(
            c,
            del_r.x + del_r.w * 0.5,
            del_r.y + del_r.h * 0.5,
            m.s * 0.78,
            if del_hov { pal.danger } else { pal.text_muted }.fade(alpha),
        );

        hits.push(HitTarget { rect: del_r, action: UiAction::ClipDelete(idx) });
        hits.push(HitTarget { rect: pin_r, action: UiAction::ClipPin(idx) });
        hits.push(HitTarget {
            rect: Rect::new(r.x, r.y, (pin_r.x - r.x - 2.0).max(40.0), r.h),
            action: UiAction::ClipCopy(idx),
        });
    }

    if has_scroll {
        draw_scroll_thumb(c, pal, area.x + area.w - 2.5, area.y, area.h, start, rows, cnt, alpha);
    }
}

// =============================================================================
// TAB 7: QUICK NOTES (Optional, toggleable off in Settings)
// =============================================================================
fn draw_tab_notes(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let cr = m.cr;

    let top_h = (23.0 * m.s).round();
    let rows = notes_visible_rows(m.scale);
    let cnt = inp.vault.notes.len();
    let start = inp.notes_scroll.min(cnt.saturating_sub(rows));
    let done_cnt = inp.vault.notes.iter().filter(|n| n.done).count();

    let hdr = if cnt > rows {
        let end = (start + rows).min(cnt);
        format!("QUICK NOTES · {}-{} OF {}", start + 1, end, cnt)
    } else if cnt > 0 {
        format!("QUICK NOTES · {} SAVED", cnt)
    } else {
        "QUICK NOTES".to_string()
    };
    c.draw_tracked_label(
        &hdr,
        &f.mono_10,
        body.x + 2.0,
        body.y,
        180.0 * m.s,
        top_h,
        pal.text_muted.fade(alpha),
        align_left(),
        0.55,
        None,
    );
    let ch_h = (21.0 * m.s).round();
    let clr_lbl = if done_cnt > 0 { format!("Clear ({})", done_cnt) } else { "Clear Done".to_string() };
    let clr_w = (74.0 * m.s).round();
    let add_w = (94.0 * m.s).round();
    let clr_r = Rect::new(body.x + body.w - clr_w, body.y, clr_w, ch_h);
    let add_r = Rect::new(clr_r.x - add_w - 6.0, body.y, add_w, ch_h);
    draw_chip(c, inp, f, add_r, "+ Save Clip", true, true, alpha, hits, UiAction::NoteAddFromClip);
    draw_chip(c, inp, f, clr_r, &clr_lbl, false, false, alpha * if done_cnt > 0 { 1.0 } else { 0.48 }, hits, UiAction::NoteClearDone);

    let area = Rect::new(body.x, body.y + top_h + 6.0 * m.s, body.w, body.h - top_h - 6.0 * m.s);
    if inp.vault.notes.is_empty() {
        draw_surface_card(c, pal, area, cr, false, None, alpha);
        let cx = area.x + area.w * 0.5;
        let cy = area.y + area.h * 0.5 - 12.0 * m.s;
        c.fill_circle(cx, cy, 18.0 * m.s, pal.accent_soft.with_alpha(0.55 * alpha));
        draw_tab_icon(c, TabId::Notes, cx, cy, m.s * 1.15, pal.accent.fade(alpha));
        c.draw_text(
            "No Saved Notes",
            &f.ui_12,
            area.x + 12.0,
            cy + 22.0 * m.s,
            area.w - 24.0,
            16.0 * m.s,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        c.draw_text(
            "Copy any reminder or snippet, then click '+ Save Clip' to pin it here.",
            &f.ui_10,
            area.x + 16.0,
            cy + 38.0 * m.s,
            area.w - 32.0,
            14.0 * m.s,
            pal.text_muted.fade(alpha),
            align_center(),
            f.ellipsis_ui_10.as_ref(),
        );
        return;
    }

    let has_scroll = cnt > rows;
    let rail_reserve = if has_scroll { 8.0 } else { 0.0 };
    let gap = (6.0 * m.s).round();
    let rh = (area.h - gap * (rows as f32 - 1.0)) / rows as f32;
    let row_rad = m.tile_r();

    for slot in 0..rows {
        let idx = start + slot;
        let Some(note) = inp.vault.notes.get(idx) else {
            break;
        };
        let r = Rect::new(area.x, area.y + slot as f32 * (rh + gap), area.w - rail_reserve, rh);
        let hov = is_hovered(inp, r);
        draw_surface_card(
            c,
            pal,
            r,
            row_rad,
            hov,
            if hov { Some(pal.accent_border.with_alpha(0.45)) } else { None },
            alpha,
        );

        let csz = (18.0 * m.s).round();
        let chk_r = Rect::new(r.x + 8.0 * m.s, r.y + (r.h - csz) * 0.5, csz, csz);
        let chk_hov = is_hovered(inp, chk_r);
        let chk_rad = if m.card_style == CardStyle::Sharp { 2.5 } else { 5.0 };
        if note.done {
            c.fill_rr(chk_r.x, chk_r.y, chk_r.w, chk_r.h, chk_rad, pal.accent.fade(alpha));
            draw_check_icon(c, chk_r.x + chk_r.w * 0.5, chk_r.y + chk_r.h * 0.5, m.s * 0.85, pal.text_on_accent.fade(alpha));
        } else {
            if chk_hov {
                c.fill_rr(chk_r.x, chk_r.y, chk_r.w, chk_r.h, chk_rad, pal.accent_soft.with_alpha(0.55 * alpha));
            }
            c.stroke_rr(
                chk_r.x + 1.0,
                chk_r.y + 1.0,
                chk_r.w - 2.0,
                chk_r.h - 2.0,
                chk_rad,
                1.2,
                if chk_hov { pal.accent } else { pal.text_muted }.fade(alpha),
            );
        }

        let btn_sz = (20.0 * m.s).round();
        let del_r = Rect::new(r.x + r.w - btn_sz - 6.0 * m.s, r.y + (r.h - btn_sz) * 0.5, btn_sz, btn_sz);
        let del_hov = is_hovered(inp, del_r);
        if del_hov {
            c.fill_rr(del_r.x, del_r.y, del_r.w, del_r.h, m.ctl_r(del_r.h), pal.danger.with_alpha(0.18 * alpha));
        }
        draw_close_x_icon(
            c,
            del_r.x + del_r.w * 0.5,
            del_r.y + del_r.h * 0.5,
            m.s * 0.78,
            if del_hov { pal.danger } else { pal.text_muted }.fade(alpha),
        );

        // Render subtle created timestamp on Standard & Spacious when non-empty!
        let ts_w = if !m.is_compact() && !note.created.is_empty() { (54.0 * m.s).round() } else { 0.0 };
        if ts_w > 0.0 {
            c.draw_text(
                &note.created,
                &f.mono_10,
                del_r.x - ts_w - 6.0,
                r.y,
                ts_w,
                r.h,
                pal.text_muted.with_alpha(0.72 * alpha),
                align_right(),
                f.ellipsis_mono_10.as_ref(),
            );
        }

        let txt_x = chk_r.x + csz + 8.0;
        let txt_w = (del_r.x - ts_w - if ts_w > 0.0 { 12.0 } else { 6.0 } - txt_x).max(40.0);
        let txt_col = if note.done { pal.text_muted.with_alpha(0.72) } else { pal.text_primary };
        c.draw_text(&note.text, &f.ui_12, txt_x, r.y, txt_w, r.h, txt_col.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
        if note.done {
            let sw = c.measure_text_width(&note.text, &f.ui_12).min(txt_w);
            if sw > 4.0 {
                let sy = (r.y + r.h * 0.5 + 0.5).floor() + 0.5;
                c.draw_line(txt_x, sy, txt_x + sw, sy, 1.0, pal.text_muted.with_alpha(0.55 * alpha));
            }
        }

        hits.push(HitTarget { rect: chk_r, action: UiAction::NoteToggleDone(idx) });
        hits.push(HitTarget { rect: del_r, action: UiAction::NoteDelete(idx) });
        hits.push(HitTarget {
            rect: Rect::new(chk_r.x + csz + 4.0, r.y, (del_r.x - chk_r.x - csz - 6.0).max(40.0), r.h),
            action: UiAction::NoteCopy(idx),
        });
    }

    if has_scroll {
        draw_scroll_thumb(c, pal, area.x + area.w - 2.5, area.y, area.h, start, rows, cnt, alpha);
    }
}

// =============================================================================
// TAB 8: CUSTOMIZER STUDIO (4 Sub-Pages: Style | Idle Pill | Modules | Behavior)
// =============================================================================
fn draw_tab_settings(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;

    // Unified theme-native segmented control for the 4 Settings sub-pages!
    let sub_h = (26.0 * m.s).round();
    let rail_r = Rect::new(body.x, body.y, body.w, sub_h);
    let rail_rad = m.ctl_r(sub_h);
    let rail_bg = match pal.material {
        ThemeMaterial::GraphiteConsole => Rgba::hex(0x0A0C10, 0.92),
        ThemeMaterial::LiquidGlass => Rgba::hex(0xFFFFFF, 0.065),
        ThemeMaterial::ObsidianBento => Rgba::hex(0x0E0F13, 0.96),
    };
    c.fill_rr(rail_r.x, rail_r.y, rail_r.w, rail_r.h, rail_rad, rail_bg.fade(alpha));
    if pal.border_level > 0 || pal.material == ThemeMaterial::LiquidGlass {
        c.stroke_rr(rail_r.x, rail_r.y, rail_r.w, rail_r.h, rail_rad, 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));
    }

    let pages = [(0u8, "Themes & Style"), (1, "Idle & Split"), (2, "Modules"), (3, "Behavior")];
    let seg_pad = 2.5;
    let seg_w = (rail_r.w - seg_pad * 2.0) / 4.0;
    let seg_h = rail_r.h - seg_pad * 2.0;
    let seg_rad = (rail_rad - 2.0).max(2.0);
    for (i, (id, lbl)) in pages.iter().enumerate() {
        let r = Rect::new(rail_r.x + seg_pad + i as f32 * seg_w, rail_r.y + seg_pad, seg_w, seg_h);
        let active = inp.settings_page == *id;
        let hov = is_hovered(inp, r);
        let fg = if active {
            draw_active_pill(c, pal, r, seg_rad, alpha)
        } else {
            if hov {
                c.fill_rr(r.x, r.y, r.w, r.h, seg_rad, Rgba::hex(0xFFFFFF, 0.065 * alpha));
            }
            if hov { pal.text_primary } else { pal.text_secondary }
        };
        c.draw_text(lbl, &f.ui_11, r.x + 4.0, r.y, r.w - 8.0, r.h, fg.fade(alpha), align_center(), f.ellipsis_ui_11.as_ref());
        hits.push(HitTarget { rect: r, action: UiAction::SettingsSubPage(*id) });
    }

    let area = Rect::new(body.x, body.y + sub_h + m.gap, body.w, body.h - sub_h - m.gap);

    if inp.settings_page == 0 {
        let rg = m.gap;
        let usable_h = (area.h - rg * 2.0).max(100.0);
        let th = (usable_h * 0.39).round();
        let acc_h = (usable_h * 0.20).clamp(24.0, 32.0).round();
        let gh = (usable_h - th - acc_h).max(42.0);

        let cg = (7.0 * m.s).round();
        // 3 Wide Architectural Theme Showcase Cards (Obsidian / Liquid Glass / Graphite!)
        let theme_cnt = ThemeId::ALL.len() as f32;
        let tw = (area.w - cg * (theme_cnt - 1.0)) / theme_cnt;
        let card_rad = m.tile_r();
        for (i, tid) in ThemeId::ALL.iter().enumerate() {
            let r = Rect::new(area.x + i as f32 * (tw + cg), area.y, tw, th);
            let active = inp.cfg.theme == *tid;
            let hov = is_hovered(inp, r);
            let preview_acc = ThemePalette::calibrated_accent(inp.cfg.accent, *tid);
            let mp_w = (r.w * 0.58).clamp(64.0, 106.0);
            let mp_h = (15.0 * m.s).clamp(13.0, 17.0);
            let mp_x = r.x + (r.w - mp_w) * 0.5;
            let mp_y = r.y + (8.0 * m.s).round();
            let mp_rad = m.ctl_r(mp_h);

            // 3 Bespoke Miniature Design-World Dioramas (live-react to all 5 Accents + SQUARES!)
            match tid {
                ThemeId::ObsidianOled => {
                    c.fill_rr(r.x, r.y, r.w, r.h, card_rad, Rgba::hex(0x000000, 1.0).fade(alpha));
                    c.fill_linear_rr(
                        mp_x,
                        mp_y,
                        mp_w,
                        mp_h,
                        mp_rad,
                        false,
                        &[
                            (0.0, Rgba::hex(0x161720, 1.0).fade(alpha)),
                            (1.0, Rgba::hex(0x0C0D13, 1.0).fade(alpha)),
                        ],
                    );
                    c.stroke_rr(mp_x, mp_y, mp_w, mp_h, mp_rad, 1.0, Rgba::hex(0xFFFFFF, 0.11 * alpha));
                    let cap_w = (mp_w * 0.44).max(18.0);
                    let cap_r = (mp_rad - 1.5).max(1.5);
                    c.fill_rr(mp_x + 2.5, mp_y + 2.5, cap_w, mp_h - 5.0, cap_r, preview_acc.with_alpha(0.28 * alpha));
                    c.fill_rr(mp_x + 6.0, mp_y + mp_h * 0.5 - 1.0, cap_w - 7.0, 2.0, 1.0, preview_acc.fade(alpha));
                    c.fill_rr(mp_x + cap_w + 6.0, mp_y + mp_h * 0.5 - 1.0, (mp_w - cap_w - 11.0).max(6.0), 2.0, 1.0, Rgba::hex(0xFFFFFF, 0.35 * alpha));
                }
                ThemeId::LiquidGlass => {
                    c.fill_linear_rr(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        card_rad,
                        false,
                        &[
                            (0.0, Rgba::hex(0x182133, 0.96).mix(preview_acc, 0.10).fade(alpha)),
                            (1.0, Rgba::hex(0x0B0E16, 0.98).fade(alpha)),
                        ],
                    );
                    c.push_clip(r.x + 1.0, r.y + 1.0, (r.w - 2.0).max(1.0), (r.h - 2.0).max(1.0));
                    c.fill_radial_circle(r.x + r.w * 0.28, r.y + r.h * 0.25, r.w * 0.42, Rgba::hex(0x38BDF8, 0.24 * alpha), Rgba::hex(0x38BDF8, 0.0));
                    c.fill_radial_circle(r.x + r.w * 0.78, r.y + r.h * 0.75, r.w * 0.36, preview_acc.with_alpha(0.20 * alpha), preview_acc.with_alpha(0.0));
                    c.pop_clip();
                    c.draw_fading_hline(r.x + card_rad, r.y + 1.0, (r.w - card_rad * 2.0).max(8.0), 1.0, Rgba::hex(0xFFFFFF, 0.42 * alpha));
                    let pill_w = (mp_w * 0.44).clamp(28.0, 56.0);
                    let lr = mp_h * 0.5;
                    c.fill_linear_rr(
                        mp_x,
                        mp_y,
                        pill_w,
                        mp_h,
                        lr,
                        false,
                        &[
                            (0.0, preview_acc.mix(Rgba::hex(0xFFFFFF, 1.0), 0.28).with_alpha(0.42 * alpha)),
                            (1.0, preview_acc.with_alpha(0.20 * alpha)),
                        ],
                    );
                    c.stroke_rr(mp_x, mp_y, pill_w, mp_h, lr, 1.0, preview_acc.mix(Rgba::hex(0xFFFFFF, 1.0), 0.30).with_alpha(0.55 * alpha));
                    c.fill_circle(mp_x + lr, mp_y + lr, 2.2, Rgba::hex(0xFFFFFF, 0.92 * alpha));
                    c.fill_rr(mp_x + lr + 4.5, mp_y + lr - 1.0, (pill_w - lr - 9.0).max(6.0), 2.0, 1.0, Rgba::hex(0xFFFFFF, 0.88 * alpha));
                    let mut ix = mp_x + pill_w + 5.0;
                    for _ in 0..3 {
                        if ix + mp_h * 0.7 <= mp_x + mp_w {
                            c.fill_circle(ix + mp_h * 0.45, mp_y + lr, mp_h * 0.36, Rgba::hex(0xFFFFFF, 0.12 * alpha));
                            c.fill_circle(ix + mp_h * 0.45, mp_y + lr, 1.6, Rgba::hex(0xFFFFFF, 0.52 * alpha));
                            ix += mp_h * 0.92 + 3.5;
                        }
                    }
                }
                ThemeId::GraphiteVelvet => {
                    c.fill_linear_rr(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        card_rad,
                        false,
                        &[
                            (0.0, Rgba::hex(0x252A33, 1.0).fade(alpha)),
                            (1.0, Rgba::hex(0x161920, 1.0).fade(alpha)),
                        ],
                    );
                    c.fill_linear_rr_horiz(
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        card_rad,
                        &[
                            (0.00, Rgba::hex(0xFFFFFF, 0.0)),
                            (0.28, Rgba::hex(0xE8EEF8, 0.08 * alpha)),
                            (0.56, Rgba::hex(0xFFFFFF, 0.01 * alpha)),
                            (0.84, Rgba::hex(0xE8EEF8, 0.055 * alpha)),
                            (1.00, Rgba::hex(0xFFFFFF, 0.0)),
                        ],
                    );
                    let bay_rad = (mp_rad * 0.65).clamp(2.5, 8.0);
                    c.fill_linear_rr(
                        mp_x,
                        mp_y,
                        mp_w,
                        mp_h,
                        bay_rad,
                        false,
                        &[
                            (0.0, Rgba::hex(0x0A0C10, 1.0).fade(alpha)),
                            (1.0, Rgba::hex(0x11141B, 1.0).fade(alpha)),
                        ],
                    );
                    c.stroke_rr(mp_x, mp_y, mp_w, mp_h, bay_rad, 1.0, Rgba::hex(0xFFFFFF, 0.11 * alpha));
                    let blade_w = (mp_w * 0.44).clamp(14.0, 44.0);
                    let blade_x = mp_x + (mp_w - blade_w) * 0.5;
                    c.fill_radial_circle(
                        mp_x + mp_w * 0.5,
                        mp_y + 2.0,
                        blade_w * 0.62,
                        preview_acc.with_alpha(0.26 * alpha),
                        preview_acc.with_alpha(0.0),
                    );
                    c.fill_rr(blade_x, mp_y + 1.0, blade_w, 2.0, 1.0, preview_acc.fade(alpha));
                    // Properly bounded spectrum bars scaled to diorama interior height (zero overflow!)
                    let max_bar_h = (mp_h - 6.0).max(3.0);
                    let bar_y_bot = mp_y + mp_h - 2.5;
                    for (bi, ratio) in [0.42_f32, 0.78, 0.58, 0.94, 0.48].iter().enumerate() {
                        let bh = (max_bar_h * *ratio).max(2.0);
                        let bx = mp_x + mp_w * 0.5 - 12.0 + bi as f32 * 5.5;
                        c.fill_rr(bx, bar_y_bot - bh, 2.6, bh, 1.3, preview_acc.with_alpha(0.80 * alpha));
                    }
                }
            }

            let border_sw = if active {
                2.0
            } else if pal.border_level == 2 {
                1.0
            } else {
                1.0
            };
            if active || hov || pal.border_level > 0 {
                c.stroke_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    card_rad,
                    border_sw,
                    if active {
                        pal.accent
                    } else if hov {
                        pal.text_secondary
                    } else if matches!(tid, ThemeId::LiquidGlass) {
                        Rgba::hex(0xFFFFFF, if pal.border_level == 2 { 0.65 } else { 0.36 })
                    } else {
                        pal.border_card
                    }
                    .fade(alpha),
                );
            }

            let title_col = Rgba::hex(0xF8FAFC, 1.0);
            let sub_col = if active { preview_acc } else { Rgba::hex(0xB4C0D4, 1.0) };
            let txt_top = mp_y + mp_h + (4.5 * m.s).round();
            c.draw_text(tid.name(), &f.ui_12, r.x + 6.0, txt_top, r.w - 12.0, 17.0 * m.s, title_col.fade(alpha), align_center(), f.ellipsis_ui_12.as_ref());
            c.draw_text(
                tid.subtitle(),
                &f.mono_10,
                r.x + 6.0,
                txt_top + 16.0 * m.s,
                r.w - 12.0,
                14.0 * m.s,
                sub_col.fade(alpha),
                align_center(),
                f.ellipsis_mono_10.as_ref(),
            );
            hits.push(HitTarget { rect: r, action: UiAction::SetTheme(*tid) });
        }

        // Accent Swatches (theme-calibrated, hover-responsive, stable dot alignment!)
        let acc_y = area.y + th + rg;
        let lbl_w = (54.0 * m.s).round();
        c.draw_tracked_label("ACCENT", &f.mono_10, area.x + 2.0, acc_y, lbl_w, acc_h, pal.text_muted.fade(alpha), align_left(), 0.45, None);
        let acc_cnt = AccentId::ALL.len() as f32;
        let acg = (6.0 * m.s).round();
        let sw_w = (area.w - lbl_w - 4.0 - (acc_cnt - 1.0) * acg) / acc_cnt;
        let srad = m.ctl_r(acc_h);
        let show_dot = sw_w >= 64.0;
        for (i, acc) in AccentId::ALL.iter().enumerate() {
            let r = Rect::new(area.x + lbl_w + 4.0 + i as f32 * (sw_w + acg), acc_y, sw_w, acc_h);
            let active = inp.cfg.accent == *acc;
            let hov = is_hovered(inp, r);
            let col = ThemePalette::calibrated_accent(*acc, inp.cfg.theme);
            let txt_on = if col.luminance() > 0.56 {
                Rgba::hex(0x090A0E, 1.0)
            } else {
                Rgba::hex(0xFFFFFF, 1.0)
            };
            if active {
                c.fill_linear_rr(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    srad,
                    false,
                    &[
                        (0.0, col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14).fade(alpha)),
                        (1.0, col.fade(alpha)),
                    ],
                );
                if pal.material == ThemeMaterial::LiquidGlass || pal.border_level == 2 {
                    c.stroke_rr(r.x, r.y, r.w, r.h, srad, 1.0, Rgba::hex(0xFFFFFF, 0.55 * alpha));
                }
                if show_dot {
                    let dot_r = 3.0;
                    let gap_d = 5.5;
                    let tw = c.measure_text_width(acc.name(), &f.ui_10).min((r.w - dot_r * 2.0 - gap_d - 10.0).max(16.0));
                    let grp_w = dot_r * 2.0 + gap_d + tw;
                    let gx = r.x + (r.w - grp_w) * 0.5;
                    c.fill_circle(gx + dot_r, r.y + r.h * 0.5, dot_r, txt_on.with_alpha(0.85 * alpha));
                    c.draw_text(acc.name(), &f.ui_10, gx + dot_r * 2.0 + gap_d, r.y, tw + 4.0, r.h, txt_on.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
                } else {
                    c.draw_text(acc.name(), &f.ui_10, r.x + 3.0, r.y, r.w - 6.0, r.h, txt_on.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
                }
            } else {
                let fill_a = if hov {
                    if pal.uses_gpu_glass { 0.28 } else { 0.24 }
                } else if pal.uses_gpu_glass {
                    0.16
                } else {
                    0.13
                };
                let rim_a = if hov { 0.68 } else if pal.uses_gpu_glass { 0.44 } else { 0.36 };
                c.fill_rr(r.x, r.y, r.w, r.h, srad, col.with_alpha(fill_a * alpha));
                if hov || pal.border_level > 0 {
                    c.stroke_rr(r.x, r.y, r.w, r.h, srad, 1.0, col.with_alpha(rim_a * alpha));
                }
                if show_dot {
                    let dot_r = 3.1;
                    let gap_d = 5.5;
                    let tw = c.measure_text_width(acc.name(), &f.ui_10).min((r.w - dot_r * 2.0 - gap_d - 10.0).max(16.0));
                    let grp_w = dot_r * 2.0 + gap_d + tw;
                    let gx = r.x + (r.w - grp_w) * 0.5;
                    c.fill_circle(gx + dot_r, r.y + r.h * 0.5, dot_r, col.fade(alpha));
                    c.draw_text(acc.name(), &f.ui_10, gx + dot_r * 2.0 + gap_d, r.y, tw + 4.0, r.h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
                } else {
                    let lbl_col = col.mix(pal.text_primary, 0.35);
                    c.draw_text(acc.name(), &f.ui_10, r.x + 3.0, r.y, r.w - 6.0, r.h, lbl_col.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
                }
            }
            hits.push(HitTarget { rect: r, action: UiAction::SetAccent(*acc) });
        }

        // Bottom Geometry Row: 3 Cycler Tiles (with Step Dots!) + 1 Wider Direct 3-Segment NOTCH SIZE Picker!
        let geo_y = acc_y + acc_h + rg;
        let gcg = (6.0 * m.s).round();
        let size_w = ((area.w - gcg * 3.0) * 0.37).round();
        let cycler_w = ((area.w - gcg * 3.0 - size_w) / 3.0).floor();
        let geo_rad = m.tile_r();

        let corner_idx = match inp.cfg.corner_style {
            CornerStyle::Pill => 0usize,
            CornerStyle::Rounded => 1,
            CornerStyle::Architectural => 2,
            CornerStyle::BezelMerge => 3,
            CornerStyle::SplitDual => 4,
        };
        let card_idx = match inp.cfg.card_style {
            CardStyle::Sharp => 0usize,
            CardStyle::Soft => 1,
            CardStyle::Rounded => 2,
        };
        let border_idx = inp.cfg.border_level.min(2) as usize;
        let border_lbl = match inp.cfg.border_level {
            0 => "Off",
            1 => "Subtle",
            _ => "Crisp",
        };
        let cyclers: [(&str, &str, usize, usize, UiAction); 3] = [
            ("SHELL SHAPE", inp.cfg.corner_style.label(), corner_idx, 5, UiAction::CycleCornerStyle),
            ("SQUARES", inp.cfg.card_style.label(), card_idx, 3, UiAction::CycleCardStyle),
            ("RIM BORDER", border_lbl, border_idx, 3, UiAction::CycleBorder),
        ];
        for (i, (k, v, cur, total, act)) in cyclers.iter().enumerate() {
            let r = Rect::new(area.x + i as f32 * (cycler_w + gcg), geo_y, cycler_w, gh);
            let hov = is_hovered(inp, r);
            draw_surface_card(
                c,
                pal,
                r,
                geo_rad,
                hov,
                if hov { Some(pal.accent_border.with_alpha(0.55)) } else { None },
                alpha,
            );
            let cy = r.y + r.h * 0.5 - 2.5;
            c.draw_tracked_label(k, &f.mono_10, r.x + 5.0, cy - 14.0 * m.s, r.w - 10.0, 14.0 * m.s, pal.text_muted.fade(alpha), align_center(), 0.4, f.ellipsis_mono_10.as_ref());
            c.draw_text(v, &f.ui_12, r.x + 5.0, cy + 0.5, r.w - 10.0, 16.0 * m.s, pal.text_primary.fade(alpha), align_center(), f.ellipsis_ui_12.as_ref());
            draw_step_dots(c, pal, r.x + r.w * 0.5, r.y + r.h - 6.5, *cur, *total, alpha);
            hits.push(HitTarget { rect: r, action: *act });
        }

        // Direct 3-Segment NOTCH SIZE Selector (`Compact | Standard | Spacious` -> `UiAction::SetScale`)
        let sx = area.x + 3.0 * (cycler_w + gcg);
        let sw_act = (area.x + area.w - sx).max(size_w);
        let sr = Rect::new(sx, geo_y, sw_act, gh);
        draw_surface_card(c, pal, sr, geo_rad, false, None, alpha);
        let shdr_y = sr.y + (8.0 * m.s).round();
        let shdr_txt = if m.is_spacious() {
            format!("NOTCH SIZE · {}", inp.cfg.scale.density_subtitle().to_uppercase())
        } else {
            "NOTCH SIZE".to_string()
        };
        c.draw_tracked_label(&shdr_txt, &f.mono_10, sr.x + 7.0, shdr_y, sr.w - 14.0, 13.0 * m.s, pal.text_muted.fade(alpha), align_center(), 0.4, f.ellipsis_mono_10.as_ref());

        let seg_y = shdr_y + (16.0 * m.s).round();
        let seg_bh = (sr.y + sr.h - seg_y - 8.0).clamp(18.0, 24.0);
        let seg_x0 = sr.x + 7.0;
        let seg_tot_w = (sr.w - 14.0).max(60.0);
        let seg_gap = 4.0;
        let each_w = (seg_tot_w - seg_gap * 2.0) / 3.0;
        let seg_cr = m.ctl_r(seg_bh);
        let scales = [
            (NotchScale::Compact, if m.is_compact() { "Cmp" } else { "Compact" }),
            (NotchScale::Standard, if m.is_compact() { "Std" } else { "Standard" }),
            (NotchScale::Wide, if m.is_compact() { "Wide" } else { "Spacious" }),
        ];
        for (si, (sc, lbl)) in scales.iter().enumerate() {
            let br = Rect::new(seg_x0 + si as f32 * (each_w + seg_gap), seg_y, each_w, seg_bh);
            let on = inp.cfg.scale == *sc;
            let hov = is_hovered(inp, br);
            let fg = if on {
                draw_active_pill(c, pal, br, seg_cr, alpha)
            } else {
                c.fill_rr(br.x, br.y, br.w, br.h, seg_cr, Rgba::hex(0xFFFFFF, (if hov { 0.10 } else { 0.045 }) * alpha));
                if hov { pal.text_primary } else { pal.text_secondary }
            };
            c.draw_text(lbl, &f.ui_10, br.x + 2.0, br.y, br.w - 4.0, br.h, fg.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
            hits.push(HitTarget { rect: br, action: UiAction::SetScale(*sc) });
        }
    } else if inp.settings_page == 1 {
        // 4×2 Idle Pill & Split Island Studio Grid (with mini toggle switches, step dots, and Spacious helper copy!)
        let cols = 4usize;
        let gx = m.gap;
        let gy = m.gap;
        let cw = (area.w - gx * 3.0) / 4.0;
        let ch = (area.h - gy) * 0.5;
        let split_active = inp.cfg.corner_style.is_split_dual();

        let idle_idx = match inp.cfg.idle_style {
            IdleStyle::Smart => 0usize,
            IdleStyle::Matchday => 1,
            IdleStyle::NowPlaying => 2,
            IdleStyle::ClockDate => 3,
            IdleStyle::ClockOnly => 4,
            IdleStyle::SystemPulse => 5,
            IdleStyle::MinimalBar => 6,
        };
        let corner_idx = match inp.cfg.corner_style {
            CornerStyle::Pill => 0usize,
            CornerStyle::Rounded => 1,
            CornerStyle::Architectural => 2,
            CornerStyle::BezelMerge => 3,
            CornerStyle::SplitDual => 4,
        };
        let wing_idx = match inp.cfg.split_wing_mode {
            SplitWingMode::SmartAuto => 0usize,
            SplitWingMode::Media => 1,
            SplitWingMode::Focus => 2,
            SplitWingMode::MicAudio => 3,
            SplitWingMode::System => 4,
            SplitWingMode::Sport => 5,
        };

        enum TileKind {
            Cycler(usize, usize),
            Toggle(bool),
        }

        let items: [(&str, String, &str, TileKind, UiAction); 8] = [
            (
                "IDLE PILL",
                inp.cfg.idle_style.label().to_string(),
                "Collapsed bar view",
                TileKind::Cycler(idle_idx, 7),
                UiAction::CycleIdleStyle,
            ),
            (
                "SHELL SHAPE",
                inp.cfg.corner_style.label().to_string(),
                "Pill, Bezel, or Split",
                TileKind::Cycler(corner_idx, 5),
                UiAction::CycleCornerStyle,
            ),
            (
                "SPLIT WING",
                if split_active {
                    inp.cfg.split_wing_mode.label().to_string()
                } else {
                    format!("{} · Split", inp.cfg.split_wing_mode.label())
                },
                "Right wing widget",
                TileKind::Cycler(wing_idx, 6),
                UiAction::CycleSplitWingMode,
            ),
            (
                "FOCUS BAR",
                if inp.cfg.focus_pill_liquid_bar { "Liquid Bar".into() } else { "Compact Badge".into() },
                "Collapsed timer style",
                TileKind::Toggle(inp.cfg.focus_pill_liquid_bar),
                UiAction::FocusTogglePillStyle,
            ),
            (
                "DOCK GAP",
                inp.cfg.top_margin_label().to_string(),
                "Top screen offset",
                TileKind::Cycler(
                    match inp.cfg.top_margin_px {
                        0 => 0,
                        4 => 1,
                        8 => 2,
                        _ => 3,
                    },
                    4,
                ),
                UiAction::CycleTopMargin,
            ),
            (
                "LIVE SCORE",
                if inp.cfg.show_live_score_pill { "Live & Goals".into() } else { "Sport Tab Only".into() },
                "Goal flash on pill",
                TileKind::Toggle(inp.cfg.show_live_score_pill),
                UiAction::ToggleLiveScorePill,
            ),
            (
                "MATCHDAY",
                if inp.cfg.show_matchday_countdown_pill { "3h Before".into() } else { "Off".into() },
                "Pre-kickoff ticker",
                TileKind::Toggle(inp.cfg.show_matchday_countdown_pill),
                UiAction::ToggleMatchdayCountdownPill,
            ),
            (
                "CLOCK",
                if inp.cfg.use_24h_clock { "24-Hour".into() } else { "12-Hour".into() },
                "Time display format",
                TileKind::Toggle(inp.cfg.use_24h_clock),
                UiAction::Toggle24hClock,
            ),
        ];

        for (i, (k, v, desc, kind, act)) in items.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::new(area.x + col as f32 * (cw + gx), area.y + row as f32 * (ch + gy), cw, ch);
            let hov = is_hovered(inp, r);
            let is_on = match kind {
                TileKind::Toggle(b) => *b,
                TileKind::Cycler(_, _) => i != 2 || split_active,
            };
            draw_surface_card(
                c,
                pal,
                r,
                m.tile_r(),
                hov,
                if matches!(kind, TileKind::Toggle(true)) {
                    Some(pal.accent.with_alpha(0.55))
                } else if hov {
                    Some(pal.accent_border.with_alpha(0.50))
                } else {
                    None
                },
                alpha,
            );
            let cy = r.y + r.h * 0.5 - if m.is_spacious() { 4.0 } else { 2.0 };
            c.draw_tracked_label(k, &f.mono_10, r.x + 8.0, r.y + 8.0, r.w - 36.0, 13.0 * m.s, pal.text_muted.fade(alpha), align_left(), 0.35, f.ellipsis_mono_10.as_ref());
            c.draw_text(
                v,
                &f.ui_12,
                r.x + 8.0,
                cy,
                r.w - 16.0,
                17.0 * m.s,
                if is_on { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                align_left(),
                f.ellipsis_ui_12.as_ref(),
            );
            if m.is_spacious() {
                c.draw_text(desc, &f.ui_10, r.x + 8.0, cy + 17.0 * m.s, r.w - 16.0, 13.0 * m.s, pal.text_muted.with_alpha(0.76 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
            }
            match kind {
                TileKind::Toggle(on) => {
                    draw_mini_toggle(c, pal, r.x + r.w - 28.0, r.y + 9.0, 20.0, 11.0, *on, alpha);
                }
                TileKind::Cycler(cur, tot) => {
                    draw_step_dots(c, pal, r.x + r.w * 0.5, r.y + r.h - 7.0, *cur, *tot, alpha);
                }
            }
            hits.push(HitTarget { rect: r, action: *act });
        }
    } else if inp.settings_page == 2 {
        let info_h = (17.0 * m.s).round();
        c.draw_text(
            "Toggle modules · Hold & drag top tabs to rearrange order:",
            &f.ui_11_reg,
            area.x + 2.0,
            area.y,
            area.w,
            info_h,
            pal.text_secondary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
        let cols = 4usize;
        let gx = m.gap;
        let gy = m.gap;
        let cw = (area.w - gx * 3.0) / 4.0;
        let grid_y = area.y + info_h + (6.0 * m.s).round();
        let ch = ((area.y + area.h - grid_y - gy) * 0.5).max(46.0);
        let tile_rad = m.tile_r();

        for (i, tab) in inp.cfg.tab_order.iter().enumerate().take(7) {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::new(area.x + col as f32 * (cw + gx), grid_y + row as f32 * (ch + gy), cw, ch);
            let on = inp.cfg.is_tab_enabled(*tab);
            let hov = is_hovered(inp, r);

            draw_surface_card(
                c,
                pal,
                r,
                tile_rad,
                hov,
                if on { Some(pal.accent.with_alpha(0.62)) } else if hov { Some(pal.accent_border.with_alpha(0.45)) } else { None },
                alpha,
            );
            if on {
                c.fill_rr(r.x + 1.0, r.y + 1.0, (r.w - 2.0).max(2.0), (r.h - 2.0).max(2.0), (tile_rad - 1.0).max(2.0), pal.accent_soft.with_alpha(0.38 * alpha));
            }

            // Tab vector icon (top-left) + hardware toggle switch (top-right)!
            draw_tab_icon(
                c,
                *tab,
                r.x + 15.0,
                r.y + 14.0,
                m.s * 0.90,
                if on { pal.accent } else { pal.text_muted }.fade(alpha),
            );
            draw_mini_toggle(c, pal, r.x + r.w - 28.0, r.y + 9.0, 20.0, 11.0, on, alpha);

            let lbl_y = r.y + if m.is_spacious() { r.h * 0.44 } else { r.h * 0.48 };
            c.draw_text(
                tab.label(),
                &f.ui_12,
                r.x + 9.0,
                lbl_y,
                r.w - 18.0,
                16.0 * m.s,
                if on { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                align_left(),
                None,
            );
            if m.is_spacious() {
                let desc = match tab {
                    TabId::Media => "Now Playing & Mixer",
                    TabId::Shelf => "Drag & Drop Parking",
                    TabId::Focus => "Timer & 7-Day Rhythm",
                    TabId::Sport => "Live Scores & Alerts",
                    TabId::System => "CPU · RAM · GPU · Apps",
                    TabId::Clipboard => "Auto Clipboard Vault",
                    TabId::Notes => "Pinned Quick Notes",
                    TabId::Settings => "Preferences",
                };
                c.draw_text(desc, &f.ui_10, r.x + 9.0, lbl_y + 16.0 * m.s, r.w - 18.0, 13.0 * m.s, pal.text_muted.with_alpha(0.76 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
            } else {
                c.draw_tracked_label(
                    if on { "ENABLED" } else { "HIDDEN" },
                    &f.mono_10,
                    r.x + 9.0,
                    lbl_y + 15.0 * m.s,
                    r.w - 18.0,
                    13.0 * m.s,
                    if on { pal.accent } else { pal.text_muted }.fade(alpha),
                    align_left(),
                    0.4,
                    None,
                );
            }
            hits.push(HitTarget { rect: r, action: UiAction::ToggleFeatureTab(*tab) });
        }

        // 8th symmetrical tile: 1-click Reset Tab Order with crisp refresh icon
        let rr = Rect::new(area.x + 3.0 * (cw + gx), grid_y + ch + gy, cw, ch);
        let rhov = is_hovered(inp, rr);
        draw_surface_card(
            c,
            pal,
            rr,
            tile_rad,
            rhov,
            if rhov { Some(pal.accent_border.with_alpha(0.55)) } else { None },
            alpha,
        );
        draw_refresh_icon(
            c,
            rr.x + 15.0,
            rr.y + 14.0,
            m.s * 0.90,
            if rhov { pal.accent } else { pal.text_secondary }.fade(alpha),
        );
        let rly = rr.y + if m.is_spacious() { rr.h * 0.44 } else { rr.h * 0.48 };
        c.draw_text("Tab Order", &f.ui_12, rr.x + 9.0, rly, rr.w - 18.0, 16.0 * m.s, pal.text_primary.fade(alpha), align_left(), None);
        c.draw_tracked_label(
            if m.is_spacious() { "Restore Default" } else { "RESET" },
            &f.mono_10,
            rr.x + 9.0,
            rly + 16.0 * m.s,
            rr.w - 18.0,
            13.0 * m.s,
            if rhov { pal.accent } else { pal.text_muted }.fade(alpha),
            align_left(),
            0.35,
            None,
        );
        hits.push(HitTarget { rect: rr, action: UiAction::ResetTabOrder });
    } else {
        // Page 3: Behavior (4 spacious cards with hardware mini toggles & clear helper descriptions!)
        let cols = 2usize;
        let gx = m.gap;
        let gy = m.gap;
        let cw = (area.w - gx) * 0.5;
        let ch = (area.h - gy) * 0.5;
        let items: [(&str, String, &str, bool, UiAction); 4] = [
            (
                "GAMING ZERO-MODE",
                if inp.cfg.gaming_zero_mode { "Hide & Trim RAM".into() } else { "Always Visible".into() },
                "Auto-hide & trim memory in fullscreen games",
                inp.cfg.gaming_zero_mode,
                UiAction::ToggleGamingZero,
            ),
            (
                "VOLUME HUD",
                if inp.cfg.volume_osd { "On (Instant)".into() } else { "Off".into() },
                "Show pill volume bar on hardware volume keys",
                inp.cfg.volume_osd,
                UiAction::ToggleVolumeOsd,
            ),
            (
                "CLOCK SECONDS",
                if inp.cfg.show_clock_seconds { "Show HH:MM:SS".into() } else { "Clean HH:MM".into() },
                "Display live seconds on header & idle clocks",
                inp.cfg.show_clock_seconds,
                UiAction::ToggleClockSeconds,
            ),
            (
                "OLED PIXEL SHIFT",
                if inp.cfg.oled_pixel_shift { "Active (±1px)".into() } else { "Off".into() },
                "Subtle ±1px anti-burn-in drift every 60s",
                inp.cfg.oled_pixel_shift,
                UiAction::ToggleOledShift,
            ),
        ];
        for (i, (k, v, desc, on, act)) in items.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::new(area.x + col as f32 * (cw + gx), area.y + row as f32 * (ch + gy), cw, ch);
            let hov = is_hovered(inp, r);
            draw_surface_card(
                c,
                pal,
                r,
                m.tile_r(),
                hov,
                if *on { Some(pal.accent.with_alpha(0.55)) } else if hov { Some(pal.accent_border.with_alpha(0.45)) } else { None },
                alpha,
            );
            c.draw_tracked_label(k, &f.mono_10, r.x + 12.0, r.y + 10.0, r.w - 48.0, 14.0 * m.s, pal.text_muted.fade(alpha), align_left(), 0.45, None);
            draw_mini_toggle(c, pal, r.x + r.w - 34.0, r.y + 11.0, 22.0, 12.0, *on, alpha);
            let vy = r.y + r.h * 0.5 - if m.is_compact() { 4.0 } else { 8.0 };
            c.draw_text(
                v,
                &f.ui_12,
                r.x + 12.0,
                vy,
                r.w - 24.0,
                18.0 * m.s,
                if *on { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                align_left(),
                None,
            );
            if !m.is_compact() {
                c.draw_text(desc, &f.ui_10, r.x + 12.0, vy + 18.0 * m.s, r.w - 24.0, 14.0 * m.s, pal.text_muted.with_alpha(0.76 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
            }
            hits.push(HitTarget { rect: r, action: *act });
        }
    }
}

/// Crisp hardware mini toggle switch (works even when Rim Border is Off!).
fn draw_mini_toggle(c: &DrawCanvas<'_>, pal: &ThemePalette, x: f32, y: f32, w: f32, h: f32, on: bool, alpha: f32) {
    let rad = h * 0.5;
    let track = if on {
        pal.accent.with_alpha(0.88 * alpha)
    } else {
        Rgba::hex(0xFFFFFF, 0.12 * alpha)
    };
    c.fill_rr(x, y, w, h, rad, track);
    if !on {
        c.stroke_rr(x, y, w, h, rad, 1.0, Rgba::hex(0xFFFFFF, 0.16 * alpha));
    }
    let kr = (h * 0.5 - 2.0).max(2.5);
    let kx = if on { x + w - rad } else { x + rad };
    let knob_col = if on && pal.accent.luminance() > 0.62 {
        Rgba::hex(0x0A0B0E, 1.0)
    } else {
        Rgba::hex(0xFFFFFF, 0.96)
    };
    c.fill_circle(kx, y + rad, kr, knob_col.fade(alpha));
}

/// Subtle cycle step indicator dots (`• ○ ○`) so multi-option tiles show state at a glance.
fn draw_step_dots(c: &DrawCanvas<'_>, pal: &ThemePalette, cx: f32, cy: f32, current: usize, total: usize, alpha: f32) {
    if total <= 1 {
        return;
    }
    let gap = 5.5;
    let tot_w = (total - 1) as f32 * gap;
    let x0 = cx - tot_w * 0.5;
    for i in 0..total {
        let on = i == current;
        let r = if on { 2.0 } else { 1.35 };
        let col = if on { pal.accent } else { Rgba::hex(0xFFFFFF, 0.24) };
        c.fill_circle(x0 + i as f32 * gap, cy, r, col.fade(alpha));
    }
}

/// Delicate 2.5px vertical scroll thumb rail for scrollable lists (Mixer, Clips, Notes).
fn draw_scroll_thumb(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    x: f32,
    y: f32,
    h: f32,
    start: usize,
    visible: usize,
    total: usize,
    alpha: f32,
) {
    if total <= visible || h <= 16.0 {
        return;
    }
    c.fill_rr(x, y, 2.5, h, 1.25, Rgba::hex(0xFFFFFF, 0.08 * alpha));
    let thumb_h = (h * (visible as f32 / total as f32)).clamp(16.0, h * 0.72);
    let max_off = (total - visible).max(1) as f32;
    let t = (start as f32 / max_off).clamp(0.0, 1.0);
    let ty = y + (h - thumb_h) * t;
    c.fill_rr(x, ty, 2.5, thumb_h, 1.25, pal.accent.with_alpha(0.70 * alpha));
}

fn draw_search_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let r = 3.5 * s;
    c.stroke_circle(cx - 1.0 * s, cy - 1.0 * s, r, 1.35 * s, col);
    c.draw_line(cx + 1.6 * s, cy + 1.6 * s, cx + 4.4 * s, cy + 4.4 * s, 1.5 * s, col);
}

// =============================================================================
// SCALE-AWARE HAND-DRAWN DIRECT2D VECTOR ICONS
// =============================================================================
fn draw_play_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.fill_poly(
        &[
            (cx - 4.5 * s, cy - 6.0 * s),
            (cx + 6.5 * s, cy),
            (cx - 4.5 * s, cy + 6.0 * s),
        ],
        col,
    );
}

fn draw_pause_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.fill_rr(cx - 5.0 * s, cy - 5.5 * s, 3.2 * s, 11.0 * s, 1.2 * s, col);
    c.fill_rr(cx + 1.8 * s, cy - 5.5 * s, 3.2 * s, 11.0 * s, 1.2 * s, col);
}

fn draw_play_pause_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, is_playing: bool, col: Rgba) {
    if is_playing {
        draw_pause_icon(c, cx, cy, s, col);
    } else {
        draw_play_icon(c, cx + 0.6 * s, cy, s, col);
    }
}

fn draw_prev_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.fill_rr(cx - 6.0 * s, cy - 5.0 * s, 2.0 * s, 10.0 * s, 1.0 * s, col);
    c.fill_poly(
        &[
            (cx + 5.0 * s, cy - 5.0 * s),
            (cx - 3.5 * s, cy),
            (cx + 5.0 * s, cy + 5.0 * s),
        ],
        col,
    );
}

fn draw_next_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.fill_poly(
        &[
            (cx - 5.0 * s, cy - 5.0 * s),
            (cx + 3.5 * s, cy),
            (cx - 5.0 * s, cy + 5.0 * s),
        ],
        col,
    );
    c.fill_rr(cx + 4.0 * s, cy - 5.0 * s, 2.0 * s, 10.0 * s, 1.0 * s, col);
}

fn draw_speaker_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, muted: bool, vol: f32, col: Rgba) {
    c.fill_poly(
        &[
            (cx - 6.8 * s, cy - 2.4 * s),
            (cx - 2.8 * s, cy - 2.4 * s),
            (cx + 1.2 * s, cy - 5.8 * s),
            (cx + 1.2 * s, cy + 5.8 * s),
            (cx - 2.8 * s, cy + 2.4 * s),
            (cx - 6.8 * s, cy + 2.4 * s),
        ],
        col,
    );
    if muted {
        c.draw_line(cx + 3.6 * s, cy - 2.8 * s, cx + 8.2 * s, cy + 2.8 * s, 1.55 * s, col);
        c.draw_line(cx + 8.2 * s, cy - 2.8 * s, cx + 3.6 * s, cy + 2.8 * s, 1.55 * s, col);
    } else {
        let wave_x = cx + 1.6 * s;
        if vol > 0.04 {
            c.draw_arc_span(wave_x, cy, 3.4 * s, -0.78, 1.56, 1.45 * s, col);
        }
        if vol > 0.45 {
            c.draw_arc_span(wave_x, cy, 6.2 * s, -0.84, 1.68, 1.45 * s, col);
        }
    }
}

fn draw_gear_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.stroke_circle(cx, cy, 4.4 * s, 1.45 * s, col);
    c.fill_circle(cx, cy, 1.5 * s, col);
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::FRAC_PI_3;
        c.draw_line(
            cx + 4.6 * s * a.cos(),
            cy + 4.6 * s * a.sin(),
            cx + 6.4 * s * a.cos(),
            cy + 6.4 * s * a.sin(),
            1.55 * s,
            col,
        );
    }
}

fn draw_pin_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, pinned: bool, col: Rgba) {
    // Sleek angled architectural thumbtack (45 deg) instead of lollipop
    if pinned {
        c.fill_poly(
            &[
                (cx + 0.5 * s, cy - 5.2 * s),
                (cx + 5.2 * s, cy - 0.5 * s),
                (cx + 2.0 * s, cy + 2.0 * s),
                (cx - 2.0 * s, cy - 2.0 * s),
            ],
            col,
        );
        c.draw_line(cx - 0.4 * s, cy + 0.4 * s, cx - 4.8 * s, cy + 4.8 * s, 1.6 * s, col);
    } else {
        c.draw_line(cx + 0.6 * s, cy - 4.8 * s, cx + 4.8 * s, cy - 0.6 * s, 1.5 * s, col);
        c.draw_line(cx + 1.4 * s, cy - 3.6 * s, cx - 1.6 * s, cy - 0.6 * s, 1.35 * s, col);
        c.draw_line(cx + 3.6 * s, cy - 1.4 * s, cx + 0.6 * s, cy + 1.6 * s, 1.35 * s, col);
        c.draw_line(cx - 2.2 * s, cy - 1.0 * s, cx + 1.0 * s, cy + 2.2 * s, 1.45 * s, col);
        c.draw_line(cx - 0.6 * s, cy + 0.6 * s, cx - 4.6 * s, cy + 4.6 * s, 1.5 * s, col);
    }
}

fn draw_mixer_sliders_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let ys = [cy - 3.6 * s, cy, cy + 3.6 * s];
    let ks = [cx - 2.0 * s, cx + 2.4 * s, cx - 0.6 * s];
    for i in 0..3 {
        c.draw_line(cx - 5.2 * s, ys[i], cx + 5.2 * s, ys[i], 1.25 * s, col.with_alpha(col.a * 0.72));
        c.fill_circle(ks[i], ys[i], 1.75 * s, col);
    }
}

fn draw_back_arrow_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.draw_line(cx - 3.8 * s, cy, cx + 4.2 * s, cy, 1.6 * s, col);
    c.draw_line(cx - 3.8 * s, cy, cx - 0.4 * s, cy - 3.3 * s, 1.6 * s, col);
    c.draw_line(cx - 3.8 * s, cy, cx - 0.4 * s, cy + 3.3 * s, 1.6 * s, col);
}

fn draw_swap_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.draw_line(cx - 4.2 * s, cy - 2.0 * s, cx + 4.2 * s, cy - 2.0 * s, 1.3 * s, col);
    c.draw_line(cx + 1.8 * s, cy - 4.2 * s, cx + 4.2 * s, cy - 2.0 * s, 1.3 * s, col);
    c.draw_line(cx - 4.2 * s, cy + 2.0 * s, cx + 4.2 * s, cy + 2.0 * s, 1.3 * s, col);
    c.draw_line(cx - 1.8 * s, cy + 4.2 * s, cx - 4.2 * s, cy + 2.0 * s, 1.3 * s, col);
}

fn draw_close_x_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let r = 3.8 * s;
    c.draw_line(cx - r, cy - r, cx + r, cy + r, 1.45 * s, col);
    c.draw_line(cx + r, cy - r, cx - r, cy + r, 1.45 * s, col);
}

fn draw_check_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.draw_line(cx - 3.8 * s, cy + 0.2 * s, cx - 1.0 * s, cy + 3.0 * s, 1.6 * s, col);
    c.draw_line(cx - 1.0 * s, cy + 3.0 * s, cx + 4.2 * s, cy - 2.8 * s, 1.6 * s, col);
}

fn draw_refresh_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let r = 4.5 * s;
    c.draw_arc_span(cx, cy, r, -2.5, 4.9, 1.45 * s, col);
    let ax = cx + r * (-2.5_f32 + 4.9).cos();
    let ay = cy + r * (-2.5_f32 + 4.9).sin();
    c.draw_line(ax, ay, ax - 3.0 * s, ay - 0.5 * s, 1.45 * s, col);
    c.draw_line(ax, ay, ax + 0.4 * s, ay - 3.0 * s, 1.45 * s, col);
}

fn draw_headphones_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    // Sleek sculpted headband arc + slim rounded ear-cups, optically centered on (cx, cy)
    let r = 5.6 * s;
    c.draw_arc_span(cx, cy + 0.8 * s, r, std::f32::consts::PI, std::f32::consts::PI, 1.35 * s, col);
    // Left & right slim ear-cups with subtle inner cushion accent
    c.fill_rr(cx - r - 1.2 * s, cy + 0.2 * s, 2.6 * s, 5.2 * s, 1.3 * s, col);
    c.fill_rr(cx + r - 1.4 * s, cy + 0.2 * s, 2.6 * s, 5.2 * s, 1.3 * s, col);
}

fn draw_system_wave_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let hs = [4.0 * s, 8.5 * s, 12.0 * s, 7.0 * s, 4.0 * s];
    for (i, &h) in hs.iter().enumerate() {
        let bx = cx - 6.4 * s + i as f32 * 2.9 * s;
        c.fill_rr(bx, cy - h * 0.5, 1.9 * s, h, 0.95 * s, col);
    }
}

fn draw_mic_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, muted: bool, col: Rgba) {
    draw_mic_icon_crisp(c, cx, cy, s, muted, col, None);
}

fn draw_mic_icon_crisp(
    c: &DrawCanvas<'_>,
    cx: f32,
    cy: f32,
    s: f32,
    muted: bool,
    col: Rgba,
    slash_knockout: Option<Rgba>,
) {
    let st = (1.35 * s).max(1.2);
    c.fill_rr(cx - 2.25 * s, cy - 5.9 * s, 4.5 * s, 7.1 * s, 2.25 * s, col);
    c.draw_arc_span(cx, cy - 0.55 * s, 4.65 * s, 0.14, std::f32::consts::PI - 0.28, st, col);
    c.draw_line(cx, cy + 4.1 * s, cx, cy + 6.35 * s, st, col);
    c.draw_line(cx - 2.6 * s, cy + 6.35 * s, cx + 2.6 * s, cy + 6.35 * s, st, col);
    if muted {
        let sx0 = cx - 5.3 * s;
        let sy0 = cy - 4.9 * s;
        let sx1 = cx + 5.3 * s;
        let sy1 = cy + 4.9 * s;
        if let Some(bg) = slash_knockout {
            // SF-Symbols-style clean cutout tucked inside mic silhouette (zero outer wing artifacts!)
            let kx0 = cx - 4.4 * s;
            let ky0 = cy - 4.05 * s;
            let kx1 = cx + 4.4 * s;
            let ky1 = cy + 4.05 * s;
            c.draw_line(kx0, ky0, kx1, ky1, (2.75 * s).max(2.6), bg);
        }
        c.draw_line(sx0, sy0, sx1, sy1, (1.65 * s).max(1.5), col);
    }
}

fn draw_cpu_chip_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let half = 4.3 * s;
    let pin_out = 6.2 * s;
    let st = 1.25 * s;
    c.stroke_rr(cx - half, cy - half, half * 2.0, half * 2.0, 1.6 * s, st, col);
    c.fill_rr(cx - 1.8 * s, cy - 1.8 * s, 3.6 * s, 3.6 * s, 0.7 * s, col.with_alpha(col.a * 0.85));
    for &off in &[-2.1 * s, 0.0, 2.1 * s] {
        // Top & bottom pins
        c.draw_line(cx + off, cy - half, cx + off, cy - pin_out, 1.15 * s, col);
        c.draw_line(cx + off, cy + half, cx + off, cy + pin_out, 1.15 * s, col);
        // Left & right pins
        c.draw_line(cx - half, cy + off, cx - pin_out, cy + off, 1.15 * s, col);
        c.draw_line(cx + half, cy + off, cx + pin_out, cy + off, 1.15 * s, col);
    }
}

fn draw_ram_stick_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let w = 12.6 * s;
    let h = 6.0 * s;
    let top_y = cy - h * 0.5 - 0.8 * s;
    c.stroke_rr(cx - w * 0.5, top_y, w, h, 1.2 * s, 1.25 * s, col);
    // 3 miniature silicon memory packages centered cleanly inside stick
    for &dx in &[-3.4 * s, 0.0, 3.4 * s] {
        c.fill_rr(cx + dx - 1.05 * s, top_y + 1.65 * s, 2.1 * s, 2.7 * s, 0.5 * s, col);
    }
    // Bottom DIMM contact pins optically balanced around cy
    let py0 = top_y + h;
    let py1 = py0 + 1.8 * s;
    for &dx in &[-4.0 * s, -1.6 * s, 1.6 * s, 4.0 * s] {
        c.draw_line(cx + dx, py0, cx + dx, py1, 1.15 * s, col);
    }
}

fn draw_storage_drive_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let st = 1.25 * s;
    // Lower front bay rectangle
    c.stroke_rr(cx - 5.7 * s, cy - 0.3 * s, 11.4 * s, 4.6 * s, 1.3 * s, st, col);
    // Seamlessly joined angled upper chassis lid
    c.draw_line(cx - 5.4 * s, cy + 0.1 * s, cx - 3.8 * s, cy - 3.9 * s, st, col);
    c.draw_line(cx - 3.8 * s, cy - 3.9 * s, cx + 3.8 * s, cy - 3.9 * s, st, col);
    c.draw_line(cx + 3.8 * s, cy - 3.9 * s, cx + 5.4 * s, cy + 0.1 * s, st, col);
    // Front activity slot + status LED dot
    c.draw_line(cx - 3.4 * s, cy + 2.0 * s, cx - 0.5 * s, cy + 2.0 * s, 1.15 * s, col);
    c.fill_circle(cx + 3.0 * s, cy + 2.0 * s, 0.95 * s, col);
}

fn draw_gpu_card_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let st = 1.25 * s;
    // Optically centered GPU shroud + left PCIe bracket
    let bx = cx - 4.7 * s;
    c.stroke_rr(bx, cy - 3.2 * s, 10.9 * s, 6.4 * s, 1.4 * s, st, col);
    c.draw_line(bx, cy - 4.5 * s, bx, cy + 4.2 * s, st, col);
    c.draw_line(bx - 1.5 * s, cy - 4.5 * s, bx, cy - 4.5 * s, st, col);
    // Dual cooler fan rings + hubs
    let f1 = bx + 3.4 * s;
    let f2 = bx + 7.7 * s;
    c.stroke_circle(f1, cy, 1.8 * s, 1.1 * s, col);
    c.fill_circle(f1, cy, 0.65 * s, col);
    c.stroke_circle(f2, cy, 1.8 * s, 1.1 * s, col);
    c.fill_circle(f2, cy, 0.65 * s, col);
    // Bottom PCIe connector bar
    c.draw_line(bx + 2.4 * s, cy + 4.4 * s, bx + 7.4 * s, cy + 4.4 * s, 1.2 * s, col);
}

fn draw_coffee_mug_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, active: bool, col: Rgba) {
    // Sculpted MacBook Caffeinate coffee mug (flat open top rim, smooth U-cup, crisp open D-handle & rising steam)
    let cup_w = 8.4 * s;
    let cup_h = 6.6 * s;
    let cup_x = cx - 5.0 * s;
    let cup_y = cy - 1.1 * s;
    let st = (1.35 * s).max(1.2);

    if active {
        // Filled ceramic mug with flat top lip & softly rounded bottom
        c.fill_rr(cup_x, cup_y, cup_w, cup_h, 2.4 * s, col);
        c.fill_rr(cup_x, cup_y, cup_w, 2.2 * s, 0.5 * s, col);
        // 2 crisp rising steam plumes above the rim (never subpixel!)
        let steam_col = col.with_alpha(col.a * 0.90);
        let steam_st = (1.22 * s).max(1.15);
        let s1_x = cup_x + cup_w * 0.30;
        let s2_x = cup_x + cup_w * 0.69;
        c.draw_arc_span(s1_x + 0.95 * s, cup_y - 2.85 * s, 1.95 * s, 2.35, 1.75, steam_st, steam_col);
        c.draw_arc_span(s2_x + 0.95 * s, cup_y - 3.15 * s, 1.95 * s, 2.35, 1.75, steam_st, steam_col);
    } else {
        // Crisp minimalist open-rim hollow mug (flat top line + rounded U-bottom walls)
        let r = 2.0 * s;
        c.draw_line(cup_x, cup_y, cup_x + cup_w, cup_y, st, col);
        c.draw_line(cup_x, cup_y, cup_x, cup_y + cup_h - r, st, col);
        c.draw_line(cup_x + cup_w, cup_y, cup_x + cup_w, cup_y + cup_h - r, st, col);
        c.draw_arc_span(cup_x + r, cup_y + cup_h - r, r, std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, st, col);
        c.draw_arc_span(cup_x + cup_w - r, cup_y + cup_h - r, r, 0.0, std::f32::consts::FRAC_PI_2, st, col);
        c.draw_line(cup_x + r, cup_y + cup_h, cup_x + cup_w - r, cup_y + cup_h, st, col);
    }

    // D-shaped mug handle cleanly anchored to the right wall
    c.draw_arc_span(
        cup_x + cup_w - 0.1 * s,
        cup_y + cup_h * 0.45,
        2.45 * s,
        -std::f32::consts::FRAC_PI_2,
        std::f32::consts::PI,
        st,
        col,
    );

    // Subtle saucer/coaster line underneath
    let sy = cup_y + cup_h + 1.85 * s;
    c.draw_line(
        cup_x - 0.7 * s,
        sy,
        cup_x + cup_w + 1.3 * s,
        sy,
        (1.25 * s).max(1.15),
        col.with_alpha(col.a * 0.80),
    );
}

fn draw_crop_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.draw_line(cx - 5.4 * s, cy - 3.2 * s, cx + 3.2 * s, cy - 3.2 * s, 1.45 * s, col);
    c.draw_line(cx + 3.2 * s, cy - 3.2 * s, cx + 3.2 * s, cy + 5.4 * s, 1.45 * s, col);
    c.draw_line(cx - 3.2 * s, cy - 5.4 * s, cx - 3.2 * s, cy + 3.2 * s, 1.45 * s, col);
    c.draw_line(cx - 3.2 * s, cy + 3.2 * s, cx + 5.4 * s, cy + 3.2 * s, 1.45 * s, col);
}

/// Crisp Apple SF-Symbols-grade vector icons for Liquid Glass's Sapphire expanding `[Icon + Label]` header!
fn draw_tab_icon(c: &DrawCanvas<'_>, tab: TabId, cx: f32, cy: f32, s: f32, col: Rgba) {
    let st = (1.32 * s).clamp(1.15, 1.65);
    match tab {
        TabId::Media => {
            // Clean beamed double eighth-note
            let x1 = cx - 2.6 * s;
            let x2 = cx + 3.4 * s;
            let y_top = cy - 4.4 * s;
            let y_bot = cy + 3.2 * s;
            c.draw_line(x1 + 1.1 * s, y_bot, x1 + 1.1 * s, y_top + 0.9 * s, st, col);
            c.draw_line(x2 + 1.1 * s, y_bot - 1.0 * s, x2 + 1.1 * s, y_top, st, col);
            c.draw_line(x1 + 1.1 * s, y_top + 0.9 * s, x2 + 1.1 * s, y_top, st * 1.15, col);
            c.fill_circle(x1 - 0.1 * s, y_bot + 0.3 * s, 1.65 * s, col);
            c.fill_circle(x2 - 0.1 * s, y_bot - 0.7 * s, 1.65 * s, col);
        }
        TabId::Shelf => {
            // Minimal macOS inbox tray
            let w = 10.4 * s;
            let h = 8.4 * s;
            let x0 = cx - w * 0.5;
            let y0 = cy - h * 0.5;
            c.stroke_rr(x0, y0, w, h, 2.0 * s, st, col);
            let mid_y = cy + 0.4 * s;
            c.draw_line(x0 + 0.6 * s, mid_y, cx - 2.0 * s, mid_y, st, col);
            c.draw_line(cx - 2.0 * s, mid_y, cx - 1.1 * s, mid_y + 1.7 * s, st, col);
            c.draw_line(cx - 1.1 * s, mid_y + 1.7 * s, cx + 1.1 * s, mid_y + 1.7 * s, st, col);
            c.draw_line(cx + 1.1 * s, mid_y + 1.7 * s, cx + 2.0 * s, mid_y, st, col);
            c.draw_line(cx + 2.0 * s, mid_y, x0 + w - 0.6 * s, mid_y, st, col);
        }
        TabId::Focus => {
            // Minimal Braun/Apple stopwatch dial
            let r = 4.3 * s;
            let dy = cy + 0.7 * s;
            c.stroke_circle(cx, dy, r, st, col);
            c.draw_line(cx - 1.8 * s, dy - r - 1.8 * s, cx + 1.8 * s, dy - r - 1.8 * s, st, col);
            c.draw_line(cx, dy, cx, dy - 2.3 * s, st, col);
            c.draw_line(cx, dy, cx + 1.9 * s, dy + 1.1 * s, st, col);
        }
        TabId::Sport => {
            // Crisp circular football / badge emblem
            let r = 4.7 * s;
            c.stroke_circle(cx, cy, r, st, col);
            c.stroke_circle(cx, cy, 1.75 * s, st * 0.9, col);
            for k in 0..5 {
                let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 5.0;
                c.draw_line(
                    cx + 1.8 * s * a.cos(),
                    cy + 1.8 * s * a.sin(),
                    cx + r * a.cos(),
                    cy + r * a.sin(),
                    st * 0.78,
                    col,
                );
            }
        }
        TabId::System => {
            // Clean miniature CPU chip glyph
            draw_cpu_chip_icon(c, cx, cy, s * 0.88, col);
        }
        TabId::Clipboard => {
            // Crisp macOS clipboard
            let w = 8.4 * s;
            let h = 9.8 * s;
            let x0 = cx - w * 0.5;
            let y0 = cy - h * 0.5 + 0.8 * s;
            c.stroke_rr(x0, y0, w, h - 0.8 * s, 1.8 * s, st, col);
            c.fill_rr(cx - 2.2 * s, y0 - 1.5 * s, 4.4 * s, 2.3 * s, 0.9 * s, col);
            c.draw_line(cx - 2.2 * s, cy + 0.4 * s, cx + 2.2 * s, cy + 0.4 * s, st * 0.9, col);
            c.draw_line(cx - 2.2 * s, cy + 2.8 * s, cx + 1.2 * s, cy + 2.8 * s, st * 0.9, col);
        }
        TabId::Notes => {
            // Minimal folded-corner document + text strokes
            let w = 8.4 * s;
            let h = 9.8 * s;
            let x0 = cx - w * 0.5;
            let y0 = cy - h * 0.5;
            c.stroke_rr(x0, y0, w, h, 1.6 * s, st, col);
            c.draw_line(cx - 2.2 * s, cy - 1.4 * s, cx + 2.2 * s, cy - 1.4 * s, st * 0.9, col);
            c.draw_line(cx - 2.2 * s, cy + 1.0 * s, cx + 2.2 * s, cy + 1.0 * s, st * 0.9, col);
            c.draw_line(cx - 2.2 * s, cy + 3.2 * s, cx + 0.8 * s, cy + 3.2 * s, st * 0.9, col);
        }
        TabId::Settings => {
            draw_gear_icon(c, cx, cy, s * 0.9, col);
        }
    }
}

/// Formats playback time cleanly: `H:MM:SS` for >= 1 hour (e.g. `2:31:41`), `M:SS` under 1 hour.
fn fmt_media_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}
