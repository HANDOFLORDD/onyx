//! Onyx V5 Unified Velvet UI — ONE cohesive borderless Velvet Frosted Dark design language
//! (with optional Pure `#000000` OLED shell), crisp GPU-cached 24x24 SVG icons, animated wavy seekbar,
//! synced lyrics, Per-App Audio Mixer, and native Quick Controls panel.

use crate::audio::AudioEngine;
use crate::compositor::{align_center, align_left, align_right, DrawCanvas, FontSet};
use crate::config::{
    bezel_ear_radius, AccentId, CardStyle, NotchScale, OnyxConfig, TabId, ThemeId,
};
use crate::controls::ControlsSnapshot;
use crate::focus::FocusEngine;
use crate::lyrics::LyricsSnapshot;
use crate::media::MediaSnapshot;
use crate::shelf::ShelfItem;
use crate::sport::SportSnapshot;
use crate::svg_icons::SvgIcon;
use crate::system::{InstalledApp, SystemSnapshot};
use crate::theme::{Rgba, ThemePalette};
use crate::ui_pills::{
    draw_compact_dropzone, draw_compact_goal, draw_compact_idle, draw_compact_live_match,
    draw_compact_matchday, draw_compact_media, draw_compact_reminder, draw_compact_star_prompt,
    draw_compact_toast, draw_compact_volume, draw_split_wing_capsule,
};
use crate::updater::UpdateState;
use crate::ui_tabs::{
    draw_clips_tab, draw_focus_tab, draw_notes_tab, draw_settings_tab, draw_shelf_tab,
    draw_sport_tab, draw_system_tab,
};
use crate::vault::VaultEngine;
use chrono::Local;

pub use crate::ui_pills::compute_split_wing_width;
pub use crate::ui_tabs::app_picker_grid;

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
    // Quick Controls Panel (Brightness, Wi-Fi, Bluetooth, Night Light, Mixer shortcut)
    ControlsBrightnessSlider,
    ControlsToggleWifi,
    ControlsOpenWifi,
    ControlsToggleBluetooth,
    ControlsOpenBluetooth,
    ControlsToggleNightLight,
    ControlsOpenMixer,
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
    SportToggleRemind(u8),
    SportDismissReminder,
    // System & Quick Hardware
    QuickAppLaunch(usize),
    QuickAppPick(usize),
    QuickAppSelectInstalled(usize),
    QuickAppBrowseCustom,
    QuickAppClosePicker,
    QuickAppFocusSearch,
    QuickAppClearSearch,
    QuickAppClear(usize),
    QuickMicMute,
    QuickCaffeine,
    QuickSnip,
    // Clips & To-Do
    ClipCopy(usize),
    ClipPin(usize),
    ClipToTodo(usize),
    ClipDelete(usize),
    ClipClear,
    NoteFocusInput,
    NoteSubmitInput,
    NoteAddFromClip,
    NoteToggleDone(usize),
    NoteCopy(usize),
    NoteDelete(usize),
    NoteClearDone,
    // Settings Studio
    SettingsSubPage(u8),
    SetTheme(ThemeId),
    SetAccent(AccentId),
    ToggleSyncWindowsAccent,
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
    ToggleLyrics,
    CheckForUpdates,
    StarPromptOpenGitHub,
    StarPromptDismiss,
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
    StarPrompt,
    DropZone,
    Expanded,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Accent,
    Success,
    Warning,
    Danger,
    Caffeine,
    CaffeineOff,
    MicMuted,
    MicLive,
    Audio,
    Wifi,
    Bluetooth,
    Settings,
    Update,
    Star,
}

pub fn classify_toast(msg: &str) -> ToastKind {
    let low = msg.to_ascii_lowercase();
    if low.contains("microphone") && low.contains("muted") {
        ToastKind::MicMuted
    } else if low.contains("microphone") {
        ToastKind::MicLive
    } else if low.contains("caffeine on") || low.contains("awake on") {
        ToastKind::Caffeine
    } else if low.contains("caffeine off") || low.contains("awake off") {
        ToastKind::CaffeineOff
    } else if low.contains("wi-fi") || low.contains("wifi") {
        ToastKind::Wifi
    } else if low.contains("bluetooth") {
        ToastKind::Bluetooth
    } else if low.contains("audio") || low.contains("volume") || low.contains("unmuted") {
        ToastKind::Audio
    } else if low.contains("thank you") || low.contains("github star") {
        ToastKind::Star
    } else if low.contains("copy some text") || low.contains("need at least") {
        ToastKind::Warning
    } else if low.contains("failed") || low.contains("error") {
        ToastKind::Danger
    } else if low.contains("update")
        || low.contains("downloading")
        || low.contains("installing")
        || low.contains("up to date")
    {
        ToastKind::Update
    } else if low.contains("saved")
        || low.contains("copied")
        || low.contains("pinned")
        || low.contains("added")
        || low.contains("logged")
        || low.contains("following")
        || low.contains("complete")
        || low.contains("parked")
    {
        ToastKind::Success
    } else if low.contains("idle pill")
        || low.contains("theme")
        || low.contains("accent")
        || low.contains("notch")
        || low.contains("split")
        || low.contains("shell")
        || low.contains("border")
        || low.contains("card")
        || low.contains("tab")
        || low.contains("lyrics")
        || low.contains("gaming")
        || low.contains("clock")
        || low.contains("oled")
    {
        ToastKind::Settings
    } else {
        ToastKind::Accent
    }
}

pub(crate) fn toast_visual(kind: ToastKind, pal: &ThemePalette) -> (SvgIcon, Rgba) {
    match kind {
        ToastKind::MicMuted => (SvgIcon::MicOff, pal.danger),
        ToastKind::MicLive => (SvgIcon::Mic, pal.emerald),
        ToastKind::Caffeine => (SvgIcon::CoffeeFilled, pal.amber),
        ToastKind::CaffeineOff => (SvgIcon::Coffee, pal.text_secondary),
        ToastKind::Wifi => (SvgIcon::Wifi, pal.accent),
        ToastKind::Bluetooth => (SvgIcon::Bluetooth, pal.accent),
        ToastKind::Audio => (SvgIcon::Volume2, pal.accent),
        ToastKind::Success => (SvgIcon::Check, pal.emerald),
        ToastKind::Warning => (SvgIcon::Bell, pal.amber),
        ToastKind::Danger => (SvgIcon::Close, pal.danger),
        ToastKind::Settings => (SvgIcon::Settings, pal.accent),
        ToastKind::Update => (SvgIcon::Download, pal.accent),
        ToastKind::Star => (SvgIcon::Star, Rgba::hex(0xF59E56, 1.0)),
        ToastKind::Accent => (SvgIcon::Controls, pal.accent),
    }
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
    pub app_picker_slot: Option<usize>,
    pub app_picker_apps: &'a [InstalledApp],
    pub app_picker_loading: bool,
    pub app_picker_scroll: usize,
    pub app_picker_search_active: bool,
    pub app_picker_search_query: &'a str,
    pub note_input_active: bool,
    pub note_input_text: &'a str,
    pub caret_visible: bool,
    pub pinned: bool,
    pub hover_pos: Option<(f32, f32)>,
    pub pressed_action: Option<UiAction>,
    pub pill_hover_t: f32,
    pub dragging_tab: Option<(TabId, f32)>,
    pub dragging_vol_active: bool,
    pub dragging_bright_active: bool,
    pub dragging_seek_active: bool,
    pub dragging_focus_wheel: bool,
    pub focus_wheel_frac: f32,
    pub focus_pulse: f32,
    pub focus_finish_wave: Option<f32>,
    pub focus_selected_day: Option<usize>,
    pub dragging_app_vol_key: Option<&'a str>,
    pub wave_phase: f32,
    pub cfg: &'a OnyxConfig,
    pub pal: &'a ThemePalette,
    pub media: &'a MediaSnapshot,
    pub lyrics: &'a LyricsSnapshot,
    pub controls: &'a ControlsSnapshot,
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
    pub toast: Option<(&'a str, ToastKind, f32)>,
    pub update_state: &'a UpdateState,
    pub star_prompt_t: f32,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct LayoutMetrics {
    pub scale: NotchScale,
    pub s: f32,
    pub pad: f32,
    pub gap: f32,
    pub hdr_h: f32,
    pub hdr_top: f32,
    pub body_top: f32,
    pub cr: f32,
    pub card_style: CardStyle,
}

impl LayoutMetrics {
    pub(crate) fn from_cfg(cfg: &OnyxConfig) -> Self {
        let scale = cfg.scale;
        let s = scale.ui_scale();
        let pad = match scale {
            NotchScale::Compact => 12.0,
            NotchScale::Standard => 15.0,
            NotchScale::Wide => 18.0,
        };
        let gap = match scale {
            NotchScale::Compact => 8.0,
            NotchScale::Standard => 10.0,
            NotchScale::Wide => 12.0,
        };
        let hdr_top = match scale {
            NotchScale::Compact => 7.0,
            NotchScale::Standard => 8.0,
            NotchScale::Wide => 9.0,
        };
        let hdr_h = match scale {
            NotchScale::Compact => 28.0,
            NotchScale::Standard => 30.0,
            NotchScale::Wide => 32.0,
        };
        let body_top = hdr_top + hdr_h + 6.0;
        let cr = match cfg.card_style {
            CardStyle::Rounded => 15.0,
            CardStyle::Soft => 11.0,
            CardStyle::Sharp => 7.0,
        };
        Self {
            scale,
            s,
            pad,
            gap,
            hdr_h,
            hdr_top,
            body_top,
            cr,
            card_style: cfg.card_style,
        }
    }

    #[inline]
    pub fn is_compact(self) -> bool {
        self.scale == NotchScale::Compact
    }

    #[inline]
    pub fn is_spacious(self) -> bool {
        self.scale == NotchScale::Wide
    }

    #[allow(dead_code)]
    #[inline]
    pub fn ctl_r(self, h: f32) -> f32 {
        self.card_style.control_radius(h).min(h * 0.5)
    }

    #[inline]
    pub fn tile_r(self) -> f32 {
        match self.card_style {
            CardStyle::Rounded => 13.0,
            CardStyle::Soft => 9.5,
            CardStyle::Sharp => 6.0,
        }
    }

    #[inline]
    pub fn art_r(self) -> f32 {
        match self.card_style {
            CardStyle::Rounded => 14.0,
            CardStyle::Soft => 10.0,
            CardStyle::Sharp => 6.0,
        }
    }
}

pub fn mixer_visible_rows(scale: NotchScale) -> usize {
    match scale {
        NotchScale::Compact => 2,
        NotchScale::Standard => 3,
        NotchScale::Wide => 4,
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

#[allow(dead_code)]
pub fn compute_tab_layout(cfg: &OnyxConfig, notch_w: f32) -> (f32, f32, f32) {
    let rects = compute_tab_rects(cfg, notch_w, TabId::Media);
    if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
        let count = rects.len().max(1) as f32;
        let span = (last.1 + last.2 - first.1).max(24.0);
        (first.1, span / count, 0.0)
    } else {
        (16.0, 32.0, 0.0)
    }
}

/// Clean centered PixelPerch-style icon-only header bar geometry (7 focused icons + Settings cog).
pub fn compute_tab_rects(cfg: &OnyxConfig, notch_w: f32, _active: TabId) -> Vec<(TabId, f32, f32)> {
    let m = LayoutMetrics::from_cfg(cfg);
    let enabled = cfg.enabled_feature_tabs();
    let n = enabled.len().max(1);
    let right_reserve = if m.is_compact() { 94.0 } else { 104.0 };
    let left_margin = m.pad;
    let avail_w = (notch_w - left_margin - right_reserve).max(160.0);
    let slot_w = (avail_w / n as f32).clamp(28.0, 44.0);
    let total_w = slot_w * n as f32;
    // Align icon row cleanly with left content optical axis while giving generous breathing room
    let x0 = (left_margin + (avail_w - total_w) * 0.10).max(left_margin);
    enabled
        .iter()
        .enumerate()
        .map(|(i, &t)| (t, x0 + i as f32 * slot_w, slot_w))
        .collect()
}

pub fn compute_tab_rect(cfg: &OnyxConfig, notch_w: f32, target: TabId) -> Option<(f32, f32)> {
    let m = LayoutMetrics::from_cfg(cfg);
    if target == TabId::Settings {
        let btn_sz = 26.0;
        let x = notch_w - m.pad - btn_sz;
        return Some((x, btn_sz));
    }
    compute_tab_rects(cfg, notch_w, target)
        .into_iter()
        .find(|(t, _, _)| *t == target)
        .map(|(_, x, w)| (x, w))
}

#[inline]
pub(crate) fn is_hovered(inp: &UiFrameInput<'_>, r: Rect) -> bool {
    inp.hover_pos.is_some_and(|(hx, hy)| r.contains(hx, hy))
}

#[inline]
pub(crate) fn is_pressed(inp: &UiFrameInput<'_>, action: UiAction) -> bool {
    inp.pressed_action == Some(action)
}

pub(crate) fn tab_svg_icon(tab: TabId) -> SvgIcon {
    match tab {
        TabId::Media => SvgIcon::Music,
        TabId::Controls => SvgIcon::Controls,
        TabId::Focus => SvgIcon::Focus,
        TabId::System => SvgIcon::System,
        TabId::Shelf => SvgIcon::Shelf,
        TabId::Clipboard => SvgIcon::Clips,
        TabId::Notes => SvgIcon::Todo,
        TabId::Sport => SvgIcon::Sport,
        TabId::Settings => SvgIcon::Settings,
    }
}

/// Plush borderless Velvet card (zero wireframe outlines unless border_level == 2 or custom rim).
pub(crate) fn draw_velvet_card(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    r: Rect,
    rad: f32,
    hovered: bool,
    rim_override: Option<Rgba>,
    alpha: f32,
) {
    let bg = if hovered { pal.bg_card_hover } else { pal.bg_card };
    c.fill_rr(r.x, r.y, r.w, r.h, rad, bg.fade(alpha));
    if let Some(rc) = rim_override {
        c.stroke_rr(r.x, r.y, r.w, r.h, rad, 1.0, rc.fade(alpha));
    } else if pal.border_card.a > 0.005 {
        c.stroke_rr(r.x, r.y, r.w, r.h, rad, 1.0, pal.border_card.fade(alpha));
    }
}

/// Soft pill chip button with hover & tactile press response.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_chip(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    r: Rect,
    label: &str,
    active: bool,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
    action: UiAction,
) {
    let pal = inp.pal;
    let hov = is_hovered(inp, r);
    let prs = is_pressed(inp, action);
    let rad = r.h * 0.5;

    let (bg, fg) = if active {
        (
            if prs {
                pal.accent.mix(Rgba::hex(0x000000, 1.0), 0.14)
            } else if hov {
                pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.10)
            } else {
                pal.accent
            },
            pal.text_on_accent,
        )
    } else {
        (
            if prs {
                pal.bg_card_pressed
            } else if hov {
                pal.bg_card_hover
            } else {
                pal.bg_pill_inactive
            },
            if hov { pal.text_primary } else { pal.text_secondary },
        )
    };
    c.fill_rr(r.x, r.y, r.w, r.h, rad, bg.fade(alpha));
    c.draw_text(
        label,
        &f.ui_11,
        r.x + 6.0,
        r.y - 0.5,
        (r.w - 12.0).max(8.0),
        r.h,
        fg.fade(alpha),
        align_center(),
        f.ellipsis_ui_11.as_ref(),
    );
    hits.push(HitTarget { rect: r, action });
}

/// Clean macOS/iOS toggle switch with pure-white knob (or dark knob only on light Silver track).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_mini_toggle(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    on: bool,
    alpha: f32,
) {
    let rad = h * 0.5;
    let track = if on {
        pal.accent.with_alpha(0.92 * alpha)
    } else {
        Rgba::hex(0xFFFFFF, 0.14 * alpha)
    };
    c.fill_rr(x, y, w, h, rad, track);
    let kr = (h * 0.5 - 2.1).max(2.6);
    let kx = if on { x + w - rad } else { x + rad };
    let is_light_track = on && pal.accent.luminance() > 0.78;
    let knob = if is_light_track {
        Rgba::hex(0x0D1017, 0.96)
    } else {
        Rgba::hex(0xFFFFFF, 0.98)
    };
    if !is_light_track {
        c.fill_circle(kx, y + rad + 0.6, kr, Rgba::hex(0x000000, 0.22 * alpha));
    }
    c.fill_circle(kx, y + rad, kr, knob.fade(alpha));
}

pub(crate) fn draw_step_dots(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    cx: f32,
    cy: f32,
    current: usize,
    total: usize,
    alpha: f32,
) {
    if total <= 1 {
        return;
    }
    let gap = 5.5;
    let x0 = cx - (total - 1) as f32 * gap * 0.5;
    for i in 0..total {
        let on = i == current;
        let r = if on { 2.1 } else { 1.4 };
        let col = if on { pal.accent } else { Rgba::hex(0xFFFFFF, 0.24) };
        c.fill_circle(x0 + i as f32 * gap, cy, r, col.fade(alpha));
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_eq_bars(
    c: &DrawCanvas<'_>,
    x: f32,
    cy: f32,
    bw: f32,
    step: f32,
    max_h: f32,
    levels: &[f32],
    color: Rgba,
) {
    for (i, &lv) in levels.iter().enumerate() {
        let bh = (lv.clamp(0.10, 1.0) * max_h).max(2.5);
        c.fill_rr(x + i as f32 * step, cy - bh * 0.5, bw, bh, bw * 0.5, color);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_empty_state(
    c: &DrawCanvas<'_>,
    pal: &ThemePalette,
    f: &FontSet,
    area: Rect,
    icon: SvgIcon,
    title: &str,
    subtitle: &str,
    dashed: bool,
    alpha: f32,
) {
    let rad = 16.0;
    c.fill_rr(area.x, area.y, area.w, area.h, rad, pal.bg_card.fade(0.75 * alpha));
    if dashed {
        let inset = 8.0;
        let ix = area.x + inset;
        let iy = area.y + inset;
        let iw = (area.w - inset * 2.0).max(20.0);
        let ih = (area.h - inset * 2.0).max(20.0);
        let dc = Rgba::hex(0xFFFFFF, 0.14 * alpha);
        let step = 11.0;
        let mut px = ix + 10.0;
        while px + 5.0 < ix + iw - 10.0 {
            c.draw_line(px, iy, px + 5.0, iy, 1.0, dc);
            c.draw_line(px, iy + ih, px + 5.0, iy + ih, 1.0, dc);
            px += step;
        }
        let mut py = iy + 10.0;
        while py + 5.0 < iy + ih - 10.0 {
            c.draw_line(ix, py, ix, py + 5.0, 1.0, dc);
            c.draw_line(ix + iw, py, ix + iw, py + 5.0, 1.0, dc);
            py += step;
        }
    }

    let cx = area.x + area.w * 0.5;
    let cy = area.y + area.h * 0.5;
    c.fill_circle(cx, cy - 22.0, 21.0, pal.plate_bg.fade(alpha));
    c.draw_svg_icon(icon, cx, cy - 22.0, 20.0, pal.text_primary.fade(0.88 * alpha));
    c.draw_text(
        title,
        &f.ui_13_semi,
        area.x + 16.0,
        cy + 4.0,
        area.w - 32.0,
        19.0,
        pal.text_primary.fade(alpha),
        align_center(),
        f.ellipsis_ui_13.as_ref(),
    );
    c.draw_text(
        subtitle,
        &f.ui_11_reg,
        area.x + 22.0,
        cy + 25.0,
        area.w - 44.0,
        16.0,
        pal.text_muted.fade(alpha),
        align_center(),
        f.ellipsis_ui_11.as_ref(),
    );
}

// =============================================================================
// MASTER ENTRYPOINT
// =============================================================================
pub fn render_notch_frame(c: &DrawCanvas<'_>, inp: &UiFrameInput<'_>, hits: &mut Vec<HitTarget>) {
    hits.clear();
    let pal = inp.pal;
    let f = c.fonts.for_scale(inp.cfg.scale);

    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let r = inp.radius.min(w * 0.5).min(h * 0.5);
    let is_bezel = inp.cfg.corner_style.is_bezel_merged();
    let ear = if is_bezel { bezel_ear_radius(h, inp.expand_t) } else { 0.0 };

    // 1. Subtle dual-layer ambient shadow (for opaque OLED or collapsed pills)
    if !pal.uses_gpu_glass && !is_bezel {
        c.fill_rr(x - 1.2, y + 2.2, w + 2.4, h + 2.0, r + 1.2, pal.shadow_col.with_alpha(0.18));
        c.fill_rr(x - 0.5, y + 1.0, w + 1.0, h + 1.0, r + 0.5, pal.shadow_col.with_alpha(0.24));
    }

    // 2. Unified Velvet Frosted / Pure OLED shell body
    let stops = [(0.0, pal.bg_shell_top), (1.0, pal.bg_shell_bot)];
    if is_bezel {
        if pal.oled_black {
            c.fill_bezel_notch(x, y, w, h, r, ear, pal.bg_shell);
        } else {
            c.fill_linear_bezel_notch(x, y, w, h, r, ear, false, &stops);
        }
    } else if pal.oled_black {
        c.fill_rr(x, y, w, h, r, pal.bg_shell);
    } else {
        c.fill_linear_rr(x, y, w, h, r, false, &stops);
    }

    // 2b. Subtle album-art atmospheric blush on Media tab clipped cleanly to the shell silhouette (zero top seam!)
    if inp.expand_t > 0.35 && inp.active_tab == TabId::Media && !inp.media_mixer_open && inp.media.has_session {
        if let Some((ar, ag, ab)) = inp.media.art_tint {
            let glow_a = ((inp.expand_t - 0.35) / 0.65).clamp(0.0, 1.0) * 0.13;
            c.fill_radial_rr(
                x,
                y,
                w,
                h,
                r,
                x + 68.0,
                y + 82.0,
                160.0,
                Rgba::new(ar, ag, ab, glow_a),
                Rgba::new(ar, ag, ab, 0.0),
            );
        }
    }

    // 3. Whisper inset shell rim + subtle collapsed magnetic hover lift (strictly inside glass clip!)
    let hover_rim_boost = if inp.expand_t < 0.08 { inp.pill_hover_t * 0.09 } else { 0.0 };
    if pal.border_outer.a + hover_rim_boost > 0.005 {
        let rim = if hover_rim_boost > 0.01 {
            Rgba::hex(0xFFFFFF, (pal.border_outer.a + hover_rim_boost).min(0.24))
        } else {
            pal.border_outer
        };
        if is_bezel {
            c.stroke_bezel_notch(x, y, w, h, r, ear, pal.border_outer_w, rim);
        } else {
            c.stroke_rr(
                x + 0.5,
                y + 0.5,
                (w - 1.0).max(1.0),
                (h - 1.0).max(1.0),
                (r - 0.5).max(1.0),
                pal.border_outer_w,
                rim,
            );
        }
    }

    // 4. Split Island Wing Capsule (visible when collapsed or absorbing during expansion)
    if let Some(wr) = inp.split_wing_rect {
        if inp.split_vis > 0.02 {
            draw_split_wing_capsule(c, inp, f, wr, inp.split_vis, hits);
        }
    }

    // 5. Cross-fade collapsed capsule <-> expanded Velvet deck
    let compact_alpha = (1.0 - inp.expand_t * 2.4).clamp(0.0, 1.0);
    let expanded_alpha = ((inp.expand_t - 0.28) / 0.72).clamp(0.0, 1.0);

    let toast_t = inp.toast.map_or(0.0, |(_, _, t)| t.clamp(0.0, 1.0));
    let can_compact_takeover = inp.mode != NotchVisualMode::DropZone;

    if compact_alpha > 0.01 {
        // Non-overlapping Dynamic-Island takeover: normal content glides out completely (0..0.44)
        // before the notification fills the pill cleanly (0.36..1.0)!
        let normal_fade = if can_compact_takeover && toast_t > 0.005 {
            (1.0 - (toast_t / 0.44).clamp(0.0, 1.0)).powi(2)
        } else {
            1.0
        };
        let ca = compact_alpha * normal_fade;
        if ca > 0.01 {
            match inp.mode {
                NotchVisualMode::Idle | NotchVisualMode::Expanded => {
                    draw_compact_idle(c, inp, f, ca, hits);
                }
                NotchVisualMode::MediaCompact => {
                    draw_compact_media(c, inp, f, ca, hits);
                }
                NotchVisualMode::LiveMatchCompact => {
                    draw_compact_live_match(c, inp, f, ca, hits);
                }
                NotchVisualMode::MatchdayCompact => {
                    draw_compact_matchday(c, inp, f, ca, hits);
                }
                NotchVisualMode::GoalFlash => {
                    draw_compact_goal(c, inp, f, ca, hits);
                }
                NotchVisualMode::VolumeOsd => {
                    draw_compact_volume(c, inp, f, ca);
                }
                NotchVisualMode::MatchReminder => {
                    draw_compact_reminder(c, inp, f, ca, hits);
                }
                NotchVisualMode::StarPrompt => {
                    draw_compact_star_prompt(c, inp, f, ca, hits);
                }
                NotchVisualMode::DropZone => {
                    draw_compact_dropzone(c, inp, f, ca);
                }
            }
        }

        if can_compact_takeover {
            if let Some((msg, kind, raw_t)) = inp.toast {
                let linear_in = ((raw_t.clamp(0.0, 1.0) - 0.36) / 0.64).clamp(0.0, 1.0);
                let eased = 1.0 - (1.0 - linear_in).powi(2);
                let ta = compact_alpha * eased;
                if ta > 0.01 {
                    draw_compact_toast(c, inp, f, msg, kind, ta, eased);
                }
            }
        }
    }

    if expanded_alpha > 0.01 {
        draw_expanded_deck(c, inp, f, expanded_alpha, hits);

        // 6. Smoothly animated confirmation toast pill when expanded (zero overlap with collapsed pill!)
        if let Some((msg, kind, raw_t)) = inp.toast {
            let eased = 1.0 - (1.0 - raw_t.clamp(0.0, 1.0)).powi(2);
            let ta = expanded_alpha * eased;
            if ta > 0.01 {
                let (ico, tint) = toast_visual(kind, pal);
                let badge_d = 18.0;
                let tw = (c.measure_text_width(msg, &f.ui_11) + badge_d + 28.0)
                    .clamp(112.0, (w - 36.0).max(112.0));
                let th = 26.0;
                let tx = x + (w - tw) * 0.5;
                let slide_y = (1.0 - eased) * 10.0;
                let ty = y + h - th - 10.0 + slide_y;
                c.fill_rr(tx - 1.0, ty + 2.0, tw + 2.0, th + 1.0, th * 0.5 + 1.0, Rgba::hex(0x000000, 0.36 * ta));
                c.fill_rr(tx, ty, tw, th, th * 0.5, pal.toast_bg.fade(ta));
                c.stroke_rr(tx, ty, tw, th, th * 0.5, 1.0, tint.with_alpha(0.36 * ta));
                let icx = tx + 6.0 + badge_d * 0.5;
                let icy = ty + th * 0.5;
                c.fill_circle(icx, icy, badge_d * 0.5, tint.with_alpha(0.20 * ta));
                c.draw_svg_icon(ico, icx, icy, 11.0, tint.fade(ta));
                c.draw_text(
                    msg,
                    &f.ui_11,
                    tx + badge_d + 12.0,
                    ty - 0.5,
                    tw - badge_d - 20.0,
                    th,
                    pal.text_primary.fade(ta),
                    align_left(),
                    f.ellipsis_ui_11.as_ref(),
                );
            }
        }
    }
}

// =============================================================================
// EXPANDED DECK — CLEAN ICON-ONLY HEADER BAR + ACTIVE DOT
// =============================================================================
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
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

    let hdr_y = y + m.hdr_top;
    let ico_sz = if m.is_compact() { 16.0 } else if m.is_spacious() { 18.5 } else { 17.5 };
    let tab_rects = compute_tab_rects(inp.cfg, w, inp.active_tab);

    // 1. Clean icon-only feature tabs (PixelPerch restraint: crisp SVGs + subtle hover halo + active dot!)
    for (tab, rel_x, tw) in &tab_rects {
        let r = Rect::new(x + rel_x, hdr_y, *tw, m.hdr_h);
        let active = inp.active_tab == *tab;
        let hov = is_hovered(inp, r);
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5 - 1.5;

        if hov && !active {
            c.fill_circle(cx, cy, 13.0, Rgba::hex(0xFFFFFF, 0.08 * alpha));
        }
        let col = if active {
            pal.text_primary
        } else if hov {
            Rgba::hex(0xFFFFFF, 0.86)
        } else {
            Rgba::hex(0xFFFFFF, 0.46)
        };
        c.draw_svg_icon(tab_svg_icon(*tab), cx, cy, ico_sz, col.fade(alpha));

        // Live background activity dot (Focus running or Sport live)
        if !active && *tab == TabId::Focus && inp.focus.any_running() {
            let dot_col = if inp.focus.is_break() { pal.emerald } else { pal.accent };
            c.fill_circle(cx + 8.5, cy - 6.5, 2.5, dot_col.fade(alpha));
        } else if !active && *tab == TabId::Sport && inp.sport.live_match.is_some() {
            c.fill_circle(cx + 8.5, cy - 6.5, 2.5, pal.emerald.fade(alpha));
        }

        hits.push(HitTarget {
            rect: r,
            action: UiAction::SelectTab(*tab),
        });
    }

    // 2. Smooth sliding active dot indicator right below active tab (or Settings cog!)
    let dot_cx = x + inp.tab_ind_x + inp.tab_ind_w * 0.5;
    let dot_cy = hdr_y + m.hdr_h - 3.0;
    c.fill_circle(dot_cx, dot_cy, 2.2, pal.text_primary.fade(0.95 * alpha));

    // 3. Right utility cluster: subtle Clock + Pin + Settings Cog
    let btn_sz = 26.0;
    let gear_r = Rect::new(x + w - m.pad - btn_sz, hdr_y + (m.hdr_h - btn_sz) * 0.5 - 1.0, btn_sz, btn_sz);
    let pin_r = Rect::new(gear_r.x - btn_sz - 3.0, gear_r.y, btn_sz, btn_sz);
    let clk_w = if inp.cfg.show_clock_seconds { 54.0 } else { 40.0 };
    let clk_x = pin_r.x - clk_w - 6.0;

    let now = Local::now();
    let clk_fmt = match (inp.cfg.use_24h_clock, inp.cfg.show_clock_seconds) {
        (true, true) => "%H:%M:%S",
        (true, false) => "%H:%M",
        (false, true) => "%I:%M:%S",
        (false, false) => "%I:%M",
    };
    let clk_txt = now.format(clk_fmt).to_string().trim_start_matches('0').to_string();
    c.draw_text(
        &clk_txt,
        &f.mono_11_semi,
        clk_x,
        hdr_y - 1.5,
        clk_w,
        m.hdr_h,
        pal.text_muted.fade(alpha),
        align_right(),
        None,
    );

    let pin_hov = is_hovered(inp, pin_r);
    if pin_hov || inp.pinned {
        c.fill_circle(
            pin_r.x + pin_r.w * 0.5,
            pin_r.y + pin_r.h * 0.5,
            12.0,
            if inp.pinned { pal.accent_soft } else { Rgba::hex(0xFFFFFF, 0.08) }.fade(alpha),
        );
    }
    c.draw_svg_icon(
        if inp.pinned { SvgIcon::PinFilled } else { SvgIcon::Pin },
        pin_r.x + pin_r.w * 0.5,
        pin_r.y + pin_r.h * 0.5,
        14.5,
        if inp.pinned { pal.accent } else if pin_hov { pal.text_primary } else { Rgba::hex(0xFFFFFF, 0.50) }.fade(alpha),
    );
    hits.push(HitTarget { rect: pin_r, action: UiAction::TogglePin });

    let gear_active = inp.active_tab == TabId::Settings;
    let gear_hov = is_hovered(inp, gear_r);
    if gear_hov && !gear_active {
        c.fill_circle(gear_r.x + gear_r.w * 0.5, gear_r.y + gear_r.h * 0.5, 12.5, Rgba::hex(0xFFFFFF, 0.08 * alpha));
    }
    c.draw_svg_icon(
        SvgIcon::Settings,
        gear_r.x + gear_r.w * 0.5,
        gear_r.y + gear_r.h * 0.5,
        ico_sz,
        if gear_active { pal.text_primary } else if gear_hov { Rgba::hex(0xFFFFFF, 0.88) } else { Rgba::hex(0xFFFFFF, 0.50) }.fade(alpha),
    );
    hits.push(HitTarget { rect: gear_r, action: UiAction::ToggleSettings });

    // Drag-reorder ghost preview
    if let Some((drag_tab, drag_x)) = inp.dragging_tab {
        let gw = 34.0;
        let gx = drag_x.clamp(x + 8.0, x + w - gw - 8.0);
        c.fill_circle(gx + gw * 0.5, hdr_y + m.hdr_h * 0.5, 15.0, pal.accent.with_alpha(0.24 * alpha));
        c.draw_svg_icon(tab_svg_icon(drag_tab), gx + gw * 0.5, hdr_y + m.hdr_h * 0.5, ico_sz, pal.text_primary.fade(alpha));
    }

    // 4. Body area with subtle smooth horizontal slide on tab change (`tab_slide_t`: 1.0 -> 0.0 settled)
    let st = inp.tab_slide_t.clamp(0.0, 1.0);
    let slide_dx = st * 14.0 * inp.tab_slide_dir;
    let body = Rect::new(
        x + m.pad + slide_dx,
        y + m.body_top,
        (w - m.pad * 2.0).max(120.0),
        (h - m.body_top - m.pad).max(80.0),
    );
    let content_a = alpha * (1.0 - 0.55 * st);

    c.push_clip(x + 4.0, y + m.body_top - 2.0, (w - 8.0).max(40.0), (h - m.body_top - 4.0).max(40.0));
    match inp.active_tab {
        TabId::Media => {
            if inp.media_mixer_open {
                draw_media_mixer_view(c, inp, f, &m, body, content_a, hits);
            } else {
                draw_media_tab(c, inp, f, &m, body, content_a, hits);
            }
        }
        TabId::Controls => draw_controls_tab(c, inp, f, &m, body, content_a, hits),
        TabId::Focus => draw_focus_tab(c, inp, f, &m, body, content_a, hits),
        TabId::System => draw_system_tab(c, inp, f, &m, body, content_a, hits),
        TabId::Shelf => draw_shelf_tab(c, inp, f, &m, body, content_a, hits),
        TabId::Clipboard => draw_clips_tab(c, inp, f, &m, body, content_a, hits),
        TabId::Notes => draw_notes_tab(c, inp, f, &m, body, content_a, hits),
        TabId::Sport => draw_sport_tab(c, inp, f, &m, body, content_a, hits),
        TabId::Settings => draw_settings_tab(c, inp, f, &m, body, content_a, hits),
    }
    c.pop_clip();
}

// =============================================================================
// TAB 1: MEDIA STUDIO — PixelPerch Wavy Seekbar & Synced Lyrics + Onyx Per-App Mixer
// =============================================================================
fn draw_media_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;

    let art_sz = if m.is_compact() { 64.0 } else if m.is_spacious() { 86.0 } else { 76.0 };
    let art_x = body.x + 2.0;
    let art_y = body.y + 4.0;
    let art_r = m.art_r();

    // 1. Plush Album Art
    if inp.media.has_session && c.draw_rounded_art_rect(art_x, art_y, art_sz, art_sz, art_r, alpha) {
        c.stroke_rr(art_x, art_y, art_sz, art_sz, art_r, 0.9, Rgba::hex(0xFFFFFF, 0.14 * alpha));
    } else {
        c.fill_rr(art_x, art_y, art_sz, art_sz, art_r, pal.bg_card.fade(alpha));
        c.draw_svg_icon(
            SvgIcon::Music,
            art_x + art_sz * 0.5,
            art_y + art_sz * 0.5,
            art_sz * 0.38,
            pal.text_muted.fade(alpha),
        );
    }

    // Crisp multi-source switcher corner badge ONLY when > 1 session exists
    if inp.media.has_session && inp.media.session_count > 1 {
        let bd = 20.0;
        let bx = art_x + art_sz - bd - 3.0;
        let by = art_y + art_sz - bd - 3.0;
        let br = Rect::new(bx, by, bd, bd);
        let bhov = is_hovered(inp, br);
        c.fill_circle(bx + bd * 0.5, by + bd * 0.5, bd * 0.5, Rgba::hex(0x101116, (if bhov { 0.92 } else { 0.78 }) * alpha));
        c.draw_svg_icon(SvgIcon::Swap, bx + bd * 0.5, by + bd * 0.5, 11.5, pal.text_primary.fade(alpha));
        hits.push(HitTarget { rect: br, action: UiAction::MediaCycleSession });
    }

    // 2. Right Transport + Inline Volume + Mixer Cluster (PixelPerch right-aligned layout!)
    let ctrl_w = if m.is_compact() { 142.0 } else if m.is_spacious() { 184.0 } else { 164.0 };
    let ctrl_x = body.x + body.w - ctrl_w;

    // Transport buttons (<<  ||  >>)
    let trans_y = art_y + 4.0;
    let trans_h = 34.0;
    let btn_w = 34.0;
    let t_gap = if m.is_compact() { 8.0 } else { 12.0 };
    let tot_tw = btn_w * 3.0 + t_gap * 2.0;
    let tx0 = ctrl_x + (ctrl_w - tot_tw) * 0.5;

    let r_prev = Rect::new(tx0, trans_y, btn_w, trans_h);
    let r_play = Rect::new(tx0 + btn_w + t_gap, trans_y, btn_w, trans_h);
    let r_next = Rect::new(tx0 + (btn_w + t_gap) * 2.0, trans_y, btn_w, trans_h);

    let active_t = inp.media.has_session;
    let dim_t = if active_t { 1.0 } else { 0.36 };
    for (r, ico, sz, act) in [
        (r_prev, SvgIcon::SkipBack, 19.0, UiAction::MediaPrev),
        (
            r_play,
            if inp.media.is_playing && active_t { SvgIcon::Pause } else { SvgIcon::Play },
            24.0,
            UiAction::MediaPlayPause,
        ),
        (r_next, SvgIcon::SkipForward, 19.0, UiAction::MediaNext),
    ] {
        let hov = active_t && is_hovered(inp, r);
        let prs = active_t && is_pressed(inp, act);
        if hov || prs {
            c.fill_circle(
                r.x + r.w * 0.5,
                r.y + r.h * 0.5,
                16.5,
                Rgba::hex(0xFFFFFF, (if prs { 0.16 } else { 0.10 }) * alpha),
            );
        }
        c.draw_svg_icon(
            ico,
            r.x + r.w * 0.5,
            r.y + r.h * 0.5,
            sz,
            pal.text_primary.fade(alpha * dim_t),
        );
        if active_t {
            hits.push(HitTarget { rect: r, action: act });
        }
    }

    // Inline Volume Slider + 1-Click Mixer Button directly below transport!
    let vol_y = art_y + art_sz - 24.0;
    let vol_h = 24.0;
    let vol_cy = vol_y + vol_h * 0.5;
    let mute_r = Rect::new(ctrl_x, vol_y, 22.0, vol_h);
    let mix_sz = 24.0;
    let mix_r = Rect::new(ctrl_x + ctrl_w - mix_sz, vol_y, mix_sz, mix_sz);
    let sl_x = mute_r.x + mute_r.w + 4.0;
    let sl_w = (mix_r.x - sl_x - 8.0).max(40.0);
    let sl_r = Rect::new(sl_x - 4.0, vol_y, sl_w + 8.0, vol_h);

    let m_hov = is_hovered(inp, mute_r);
    c.draw_svg_icon(
        if inp.audio.muted { SvgIcon::VolumeMute } else { SvgIcon::Volume2 },
        mute_r.x + mute_r.w * 0.5,
        vol_cy,
        14.0,
        if inp.audio.muted { pal.danger } else if m_hov { pal.text_primary } else { pal.text_muted }.fade(alpha),
    );
    hits.push(HitTarget { rect: mute_r, action: UiAction::AudioToggleMute });

    let vol_frac = if inp.audio.muted { 0.0 } else { inp.audio.volume.clamp(0.0, 1.0) };
    c.draw_velvet_slider(
        sl_x,
        vol_cy,
        sl_w,
        vol_frac,
        pal.accent,
        pal.track_bg,
        inp.dragging_vol_active || is_hovered(inp, sl_r),
        alpha,
    );
    hits.push(HitTarget { rect: sl_r, action: UiAction::AudioVolumeSlider });

    let mx_hov = is_hovered(inp, mix_r);
    c.fill_circle(
        mix_r.x + mix_sz * 0.5,
        vol_cy,
        mix_sz * 0.5,
        if mx_hov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha),
    );
    c.draw_svg_icon(
        SvgIcon::Mixer,
        mix_r.x + mix_sz * 0.5,
        vol_cy,
        13.5,
        if mx_hov { pal.accent } else { pal.text_secondary }.fade(alpha),
    );
    hits.push(HitTarget { rect: mix_r, action: UiAction::MediaToggleMixer });

    // 3. Track Title & Accent-Colored Artist (middle column between art and transport)
    let info_x = art_x + art_sz + 14.0;
    let info_w = (ctrl_x - info_x - 10.0).max(80.0);
    if inp.media.has_session {
        let ty = art_y + (art_sz - 40.0) * 0.45;
        c.draw_text(
            &inp.media.title,
            &f.ui_14_bold,
            info_x,
            ty,
            info_w,
            22.0,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_14.as_ref(),
        );
        let sub = if !inp.media.artist.is_empty() {
            inp.media.artist.as_str()
        } else {
            inp.media.source.as_str()
        };
        c.draw_text(
            sub,
            &f.ui_12_reg,
            info_x,
            ty + 23.0,
            info_w,
            18.0,
            pal.accent_ink.fade(0.92 * alpha),
            align_left(),
            f.ellipsis_ui_12.as_ref(),
        );
    } else {
        let ty = art_y + (art_sz - 38.0) * 0.5;
        c.draw_text(
            "No Active Media",
            &f.ui_14_bold,
            info_x,
            ty,
            info_w,
            22.0,
            pal.text_primary.fade(0.88 * alpha),
            align_left(),
            f.ellipsis_ui_14.as_ref(),
        );
        c.draw_text(
            "Play music or video in any app",
            &f.ui_11_reg,
            info_x,
            ty + 22.0,
            info_w,
            16.0,
            pal.text_muted.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    }

    // 4. Signature Animated Wavy Seekbar + Timestamps!
    let seek_cy = art_y + art_sz + if m.is_compact() { 18.0 } else { 22.0 };
    let seek_x = body.x + 4.0;
    let seek_w = (body.w - 8.0).max(100.0);
    let seek_hit = Rect::new(seek_x, seek_cy - 10.0, seek_w, 20.0);

    let pos_secs = inp.media.live_position_secs();
    let dur_secs = inp.media.duration_secs.max(0.0);
    let can_seek = inp.media.has_session && dur_secs > 1.0 && !inp.media.is_live_stream;
    let frac = if inp.media.is_live_stream {
        1.0
    } else if can_seek {
        (pos_secs / dur_secs).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let wave_amp = if inp.media.has_session && inp.media.is_playing && !inp.media.is_live_stream {
        2.7
    } else {
        0.0
    };
    let bar_col = if inp.media.is_live_stream { pal.danger } else { pal.accent };
    c.draw_wavy_seekbar(
        seek_x,
        seek_cy,
        seek_w,
        frac,
        inp.wave_phase,
        wave_amp,
        bar_col,
        pal.track_bg,
        inp.dragging_seek_active || (can_seek && is_hovered(inp, seek_hit)),
        alpha * if inp.media.has_session { 1.0 } else { 0.35 },
    );
    if can_seek {
        hits.push(HitTarget { rect: seek_hit, action: UiAction::MediaSeekBar });
    }

    // Timestamps directly below seekbar (`1:23` and `-2:11`)
    let ts_y = seek_cy + 9.0;
    if inp.media.has_session {
        if inp.media.is_live_stream {
            c.draw_text("● LIVE", &f.mono_10, seek_x, ts_y, 70.0, 14.0, pal.danger.fade(alpha), align_left(), None);
        } else if dur_secs > 1.0 {
            let left_t = fmt_mmss(pos_secs);
            let rem_t = format!("-{}", fmt_mmss((dur_secs - pos_secs).max(0.0)));
            c.draw_text(&left_t, &f.mono_10, seek_x, ts_y, 60.0, 14.0, pal.text_muted.fade(alpha), align_left(), None);
            c.draw_text(&rem_t, &f.mono_10, seek_x + seek_w - 60.0, ts_y, 60.0, 14.0, pal.text_muted.fade(alpha), align_right(), None);
        }
    }

    // 5. Bottom Stage: Centered Synced Lyrics (or quiet Output Switcher pill if no lyrics)
    let lyr_y = ts_y + if m.is_compact() { 14.0 } else { 18.0 };
    let lyr_h = (body.y + body.h - lyr_y).max(20.0);

    let synced_pair = if inp.cfg.show_lyrics && inp.media.has_session {
        inp.lyrics.current_and_next(pos_secs)
    } else {
        None
    };

    if let Some((cur, next)) = synced_pair {
        if !cur.is_empty() {
            c.draw_text(
                cur,
                &f.ui_13_semi,
                body.x + 12.0,
                lyr_y,
                body.w - 24.0,
                19.0,
                pal.text_primary.fade(alpha),
                align_center(),
                f.ellipsis_ui_13.as_ref(),
            );
        }
        if let Some(nx) = next {
            if lyr_h >= 34.0 {
                c.draw_text(
                    nx,
                    &f.ui_11_reg,
                    body.x + 18.0,
                    lyr_y + 21.0,
                    body.w - 36.0,
                    16.0,
                    pal.text_muted.fade(0.85 * alpha),
                    align_center(),
                    f.ellipsis_ui_11.as_ref(),
                );
            }
        }
    } else {
        // Quiet bottom output switcher pill + Mixer count shortcut
        let pill_h = 28.0_f32.min(lyr_h);
        let pill_y = lyr_y + ((lyr_h - pill_h) * 0.5).max(0.0);
        let out_name = if inp.audio.active_output_name.is_empty() {
            "System Audio"
        } else {
            &inp.audio.active_output_name
        };
        let out_w = (c.measure_text_width(out_name, &f.ui_11) + 52.0).clamp(130.0, body.w * 0.62);
        let mix_lbl = format!("Mixer · {}", inp.audio.sessions.len());
        let mix_w = (c.measure_text_width(&mix_lbl, &f.ui_11) + 34.0).clamp(84.0, 120.0);
        let tot_w = out_w + 8.0 + mix_w;
        let ox = body.x + (body.w - tot_w) * 0.5;

        let out_r = Rect::new(ox, pill_y, out_w, pill_h);
        let ohov = is_hovered(inp, out_r);
        c.fill_rr(out_r.x, out_r.y, out_r.w, out_r.h, pill_h * 0.5, if ohov { pal.bg_card_hover } else { pal.bg_card }.fade(alpha));
        c.draw_svg_icon(SvgIcon::Headphones, out_r.x + 15.0, pill_y + pill_h * 0.5, 13.5, pal.accent.fade(alpha));
        c.draw_text(out_name, &f.ui_11, out_r.x + 28.0, pill_y - 0.5, out_w - 46.0, pill_h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
        c.draw_svg_icon(SvgIcon::ChevronRight, out_r.x + out_w - 12.0, pill_y + pill_h * 0.5, 12.0, pal.text_muted.fade(alpha));
        hits.push(HitTarget { rect: out_r, action: UiAction::AudioCycleOutput });

        let mr = Rect::new(ox + out_w + 8.0, pill_y, mix_w, pill_h);
        let mhov = is_hovered(inp, mr);
        c.fill_rr(mr.x, mr.y, mr.w, mr.h, pill_h * 0.5, if mhov { pal.bg_card_hover } else { pal.bg_card }.fade(alpha));
        c.draw_svg_icon(SvgIcon::Mixer, mr.x + 14.0, pill_y + pill_h * 0.5, 13.0, pal.text_secondary.fade(alpha));
        c.draw_text(&mix_lbl, &f.ui_11, mr.x + 25.0, pill_y - 0.5, mix_w - 32.0, pill_h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
        hits.push(HitTarget { rect: mr, action: UiAction::MediaToggleMixer });
    }
}

fn fmt_mmss(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Plush Borderless Per-App Volume Mixer (inside Media tab)
fn draw_media_mixer_view(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let hdr_h = 26.0;
    let hdr_cy = body.y + hdr_h * 0.5;

    c.draw_svg_icon(SvgIcon::Mixer, body.x + 10.0, hdr_cy, 15.0, pal.accent.fade(alpha));
    let title = format!("Per-App Mixer  ·  {}", inp.audio.sessions.len());
    c.draw_text(&title, &f.ui_13_semi, body.x + 24.0, body.y - 0.5, 220.0, hdr_h, pal.text_primary.fade(alpha), align_left(), None);

    // Back to Media pill
    let back_w = 82.0;
    let back_r = Rect::new(body.x + body.w - back_w, body.y, back_w, hdr_h);
    let bhov = is_hovered(inp, back_r);
    c.fill_rr(back_r.x, back_r.y, back_r.w, back_r.h, hdr_h * 0.5, if bhov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha));
    c.draw_svg_icon(SvgIcon::ArrowLeft, back_r.x + 14.0, hdr_cy, 13.0, pal.text_primary.fade(alpha));
    c.draw_text("Media", &f.ui_11, back_r.x + 24.0, body.y - 0.5, back_w - 30.0, hdr_h, pal.text_primary.fade(alpha), align_center(), None);
    hits.push(HitTarget { rect: back_r, action: UiAction::MediaToggleMixer });

    let list_y = body.y + hdr_h + 10.0;
    let list_h = (body.y + body.h - list_y).max(60.0);

    if inp.audio.sessions.is_empty() {
        draw_empty_state(
            c,
            pal,
            f,
            Rect::new(body.x, list_y, body.w, list_h),
            SvgIcon::Mixer,
            "No Active Audio Apps",
            "Play audio in any browser, game, or player to mix levels here.",
            false,
            alpha,
        );
        return;
    }

    let vis = mixer_visible_rows(m.scale);
    let total = inp.audio.sessions.len();
    let start = inp.mixer_scroll.min(total.saturating_sub(vis));
    let row_gap = 8.0;
    let row_h = ((list_h - row_gap * (vis as f32 - 1.0)) / vis as f32).clamp(36.0, 50.0);

    for slot in 0..vis {
        let idx = start + slot;
        let Some(sess) = inp.audio.sessions.get(idx) else {
            break;
        };
        let rr = Rect::new(body.x, list_y + slot as f32 * (row_h + row_gap), body.w, row_h);
        let rhov = is_hovered(inp, rr);
        draw_velvet_card(c, pal, rr, m.tile_r(), rhov, None, alpha);

        let cy = rr.y + rr.h * 0.5;
        let badge_sz = (row_h - 14.0).clamp(24.0, 30.0);
        let bx = rr.x + 10.0;
        let by = cy - badge_sz * 0.5;

        if sess.is_system || sess.key == "__system__" {
            // Crisp modern vector badge instead of Windows Vista's 2007 AudioSrv CRT+note icon!
            c.fill_rr(bx, by, badge_sz, badge_sz, badge_sz * 0.32, pal.plate_bg.fade(alpha));
            c.stroke_rr(bx, by, badge_sz, badge_sz, badge_sz * 0.32, 0.85, Rgba::hex(0xFFFFFF, 0.12 * alpha));
            c.draw_svg_icon(
                SvgIcon::Volume2,
                bx + badge_sz * 0.5,
                cy,
                14.0,
                pal.text_primary.fade(0.88 * alpha),
            );
        } else if !c.draw_app_icon(&sess.key, bx, by, badge_sz, alpha) {
            let bc = Rgba::hex(sess.badge_hex, 1.0);
            c.fill_rr(bx, by, badge_sz, badge_sz, 8.0, bc.with_alpha(0.24 * alpha));
            c.draw_text(&sess.monogram, &f.mono_10, bx, by, badge_sz, badge_sz, bc.mix(Rgba::hex(0xFFFFFF, 1.0), 0.35).fade(alpha), align_center(), None);
        }
        if sess.active && !sess.muted {
            c.fill_circle(bx + badge_sz - 1.5, by + badge_sz - 1.5, 3.2, pal.emerald.fade(alpha));
        }

        let name_x = bx + badge_sz + 10.0;
        let name_w = (rr.w * 0.24).clamp(72.0, 128.0);
        c.draw_text(&sess.name, &f.ui_12, name_x, rr.y - 0.5, name_w, rr.h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());

        let mute_r = Rect::new(name_x + name_w + 6.0, cy - 12.0, 24.0, 24.0);
        let mhov = is_hovered(inp, mute_r);
        c.draw_svg_icon(
            if sess.muted { SvgIcon::VolumeMute } else { SvgIcon::Volume2 },
            mute_r.x + 12.0,
            cy,
            14.5,
            if sess.muted { pal.danger } else if mhov { pal.text_primary } else { pal.text_muted }.fade(alpha),
        );
        hits.push(HitTarget { rect: mute_r, action: UiAction::AudioAppToggleMute(idx) });

        let pct_w = 38.0;
        let sl_x = mute_r.x + mute_r.w + 8.0;
        let sl_w = (rr.x + rr.w - pct_w - 14.0 - sl_x).max(60.0);
        let sl_hit = Rect::new(sl_x - 4.0, rr.y + 4.0, sl_w + 8.0, rr.h - 8.0);
        let dragging_this = inp.dragging_app_vol_key == Some(sess.key.as_str());
        let frac = if sess.muted { 0.0 } else { sess.volume.clamp(0.0, 1.0) };

        c.draw_velvet_slider(
            sl_x,
            cy,
            sl_w,
            frac,
            if sess.muted { pal.danger } else { pal.accent },
            pal.track_bg,
            dragging_this || is_hovered(inp, sl_hit),
            alpha,
        );
        hits.push(HitTarget { rect: sl_hit, action: UiAction::AudioAppVolumeSlider(idx) });

        let pct_txt = if sess.muted {
            "Mute".to_string()
        } else {
            format!("{}%", (sess.volume * 100.0).round() as u32)
        };
        c.draw_text(
            &pct_txt,
            &f.mono_11_semi,
            rr.x + rr.w - pct_w - 10.0,
            rr.y - 0.5,
            pct_w,
            rr.h,
            if sess.muted { pal.danger } else { pal.text_secondary }.fade(alpha),
            align_right(),
            None,
        );
    }
}

// =============================================================================
// TAB 2: QUICK CONTROLS STUDIO — PixelPerch Visual Layout + Native Onyx Power
// =============================================================================
fn draw_controls_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let col_gap = m.gap + 2.0;
    let left_w = (body.w * 0.445).round();
    let right_x = body.x + left_w + col_gap;
    let right_w = (body.w - left_w - col_gap).max(160.0);

    // ---- LEFT COLUMN: Plush Volume Card (57%) + Plush Brightness Card (43%) ----
    let v_gap = m.gap;
    let vol_h = ((body.h - v_gap) * 0.565).round();
    let br_h = (body.h - v_gap - vol_h).max(66.0);
    let vol_r = Rect::new(body.x, body.y, left_w, vol_h);
    let br_r = Rect::new(body.x, body.y + vol_h + v_gap, left_w, br_h);

    // 1. Volume Card
    draw_velvet_card(c, pal, vol_r, m.cr, false, None, alpha);
    let pad = 12.0;
    let ico_d = if m.is_compact() { 24.0 } else { 26.0 };
    let v_ico_r = Rect::new(vol_r.x + pad, vol_r.y + 10.0, ico_d, ico_d);
    let v_hov = is_hovered(inp, v_ico_r);
    c.fill_circle(
        v_ico_r.x + ico_d * 0.5,
        v_ico_r.y + ico_d * 0.5,
        ico_d * 0.5,
        if inp.audio.muted { pal.danger.with_alpha(0.24) } else if v_hov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha),
    );
    c.draw_svg_icon(
        if inp.audio.muted { SvgIcon::VolumeMute } else { SvgIcon::Volume2 },
        v_ico_r.x + ico_d * 0.5,
        v_ico_r.y + ico_d * 0.5,
        13.5,
        if inp.audio.muted { pal.danger } else { pal.text_primary }.fade(alpha),
    );
    hits.push(HitTarget { rect: v_ico_r, action: UiAction::AudioToggleMute });

    c.draw_text(
        "Volume",
        &f.ui_13_semi,
        v_ico_r.x + ico_d + 9.0,
        v_ico_r.y - 0.5,
        90.0,
        ico_d,
        pal.text_primary.fade(alpha),
        align_left(),
        None,
    );
    let v_pct = if inp.audio.muted {
        "Muted".to_string()
    } else {
        format!("{}%", (inp.audio.volume * 100.0).round() as u32)
    };
    c.draw_text(
        &v_pct,
        &f.mono_11_semi,
        vol_r.x + vol_r.w - pad - 44.0,
        v_ico_r.y - 0.5,
        44.0,
        ico_d,
        if inp.audio.muted { pal.danger } else { pal.text_secondary }.fade(alpha),
        align_right(),
        None,
    );

    // Volume Velvet Slider
    let v_sl_cy = v_ico_r.y + ico_d + (if m.is_compact() { 13.0 } else { 16.0 });
    let v_sl_x = vol_r.x + pad;
    let v_sl_w = (vol_r.w - pad * 2.0).max(60.0);
    let v_sl_hit = Rect::new(v_sl_x - 4.0, v_sl_cy - 10.0, v_sl_w + 8.0, 20.0);
    c.draw_velvet_slider(
        v_sl_x,
        v_sl_cy,
        v_sl_w,
        if inp.audio.muted { 0.0 } else { inp.audio.volume.clamp(0.0, 1.0) },
        if inp.audio.muted { pal.danger } else { pal.accent },
        pal.track_bg,
        inp.dragging_vol_active || is_hovered(inp, v_sl_hit),
        alpha,
    );
    hits.push(HitTarget { rect: v_sl_hit, action: UiAction::AudioVolumeSlider });

    // Output Device Pill + Circular Mixer Button (exact bottom row from screenshot!)
    let out_h = if m.is_compact() { 24.0 } else { 27.0 };
    let out_y = vol_r.y + vol_r.h - out_h - 9.0;
    let mix_d = out_h;
    let mix_r = Rect::new(vol_r.x + vol_r.w - pad - mix_d, out_y, mix_d, mix_d);
    let out_r = Rect::new(vol_r.x + pad, out_y, (mix_r.x - (vol_r.x + pad) - 7.0).max(60.0), out_h);

    let o_hov = is_hovered(inp, out_r);
    c.fill_rr(out_r.x, out_r.y, out_r.w, out_r.h, out_h * 0.5, if o_hov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha));
    let out_cy = out_y + out_h * 0.5;
    c.draw_svg_icon(SvgIcon::Headphones, out_r.x + 14.0, out_cy, 13.0, pal.text_secondary.fade(alpha));
    let out_lbl = if inp.audio.active_output_name.is_empty() {
        "Speakers"
    } else {
        &inp.audio.active_output_name
    };
    c.draw_text(
        out_lbl,
        &f.ui_11,
        out_r.x + 25.0,
        out_y - 0.5,
        (out_r.w - 43.0).max(30.0),
        out_h,
        pal.text_secondary.fade(alpha),
        align_left(),
        f.ellipsis_ui_11.as_ref(),
    );
    c.draw_svg_icon(SvgIcon::ChevronRight, out_r.x + out_r.w - 11.0, out_cy, 11.5, pal.text_muted.fade(alpha));
    hits.push(HitTarget { rect: out_r, action: UiAction::AudioCycleOutput });

    let mx_hov = is_hovered(inp, mix_r);
    c.fill_circle(mix_r.x + mix_d * 0.5, out_cy, mix_d * 0.5, if mx_hov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha));
    c.draw_svg_icon(SvgIcon::Mixer, mix_r.x + mix_d * 0.5, out_cy, 13.5, if mx_hov { pal.accent } else { pal.text_secondary }.fade(alpha));
    hits.push(HitTarget { rect: mix_r, action: UiAction::ControlsOpenMixer });

    // 2. Brightness Card
    draw_velvet_card(c, pal, br_r, m.cr, false, None, alpha);
    let b_ico_r = Rect::new(br_r.x + pad, br_r.y + 10.0, ico_d, ico_d);
    c.fill_circle(b_ico_r.x + ico_d * 0.5, b_ico_r.y + ico_d * 0.5, ico_d * 0.5, pal.plate_bg.fade(alpha));
    c.draw_svg_icon(SvgIcon::Sun, b_ico_r.x + ico_d * 0.5, b_ico_r.y + ico_d * 0.5, 14.0, pal.text_primary.fade(alpha));
    c.draw_text("Brightness", &f.ui_13_semi, b_ico_r.x + ico_d + 9.0, b_ico_r.y - 0.5, 100.0, ico_d, pal.text_primary.fade(alpha), align_left(), None);
    let b_lbl = format!("{}%", inp.controls.brightness_pct);
    c.draw_text(&b_lbl, &f.mono_11_semi, br_r.x + br_r.w - pad - 42.0, b_ico_r.y - 0.5, 42.0, ico_d, pal.text_secondary.fade(alpha), align_right(), None);

    let b_sl_cy = br_r.y + br_r.h - (if m.is_compact() { 16.0 } else { 20.0 });
    let b_sl_x = br_r.x + pad;
    let b_sl_w = (br_r.w - pad * 2.0).max(60.0);
    let b_sl_hit = Rect::new(b_sl_x - 4.0, b_sl_cy - 10.0, b_sl_w + 8.0, 20.0);
    c.draw_velvet_slider(
        b_sl_x,
        b_sl_cy,
        b_sl_w,
        inp.controls.brightness_pct as f32 / 100.0,
        pal.accent,
        pal.track_bg,
        inp.dragging_bright_active || is_hovered(inp, b_sl_hit),
        alpha,
    );
    hits.push(HitTarget { rect: b_sl_hit, action: UiAction::ControlsBrightnessSlider });

    // ---- RIGHT COLUMN: 3×2 Plush Square Quick Tiles with Labels Below ----
    let t_gap_x = m.gap;
    let t_gap_y = if m.is_compact() { 8.0 } else { 10.0 };
    let lbl_h = 16.0;
    let cell_w = ((right_w - t_gap_x * 2.0) / 3.0).floor();
    let cell_h = ((body.h - t_gap_y) * 0.5).floor();
    let tile_h = (cell_h - lbl_h - 3.0).max(46.0);
    let tile_r = m.cr;

    struct TileSpec<'a> {
        col: usize,
        row: usize,
        icon: SvgIcon,
        label: &'a str,
        active: bool,
        active_bg: Rgba,
        main_action: UiAction,
        split_action: Option<UiAction>,
    }

    let wifi_lbl = if inp.controls.wifi_on && !inp.controls.wifi_ssid.is_empty() {
        inp.controls.wifi_ssid.as_str()
    } else {
        "Wi-Fi"
    };
    let mic_lbl = if inp.audio.mic_muted { "Muted" } else { "Mic" };

    let tiles = [
        TileSpec {
            col: 0,
            row: 0,
            icon: if inp.controls.wifi_on { SvgIcon::Wifi } else { SvgIcon::WifiOff },
            label: wifi_lbl,
            active: inp.controls.wifi_on,
            active_bg: pal.accent,
            main_action: UiAction::ControlsToggleWifi,
            split_action: Some(UiAction::ControlsOpenWifi),
        },
        TileSpec {
            col: 1,
            row: 0,
            icon: SvgIcon::Bluetooth,
            label: "Bluetooth",
            active: inp.controls.bluetooth_on,
            active_bg: pal.accent,
            main_action: UiAction::ControlsToggleBluetooth,
            split_action: Some(UiAction::ControlsOpenBluetooth),
        },
        TileSpec {
            col: 2,
            row: 0,
            icon: if inp.system.caffeine_on { SvgIcon::CoffeeFilled } else { SvgIcon::Coffee },
            label: "Caffeine",
            active: inp.system.caffeine_on,
            active_bg: pal.amber,
            main_action: UiAction::QuickCaffeine,
            split_action: None,
        },
        TileSpec {
            col: 0,
            row: 1,
            icon: if inp.audio.mic_muted { SvgIcon::MicOff } else { SvgIcon::Mic },
            label: mic_lbl,
            active: inp.audio.mic_muted,
            active_bg: pal.danger,
            main_action: UiAction::QuickMicMute,
            split_action: None,
        },
        TileSpec {
            col: 1,
            row: 1,
            icon: SvgIcon::Crop,
            label: "Snip",
            active: false,
            active_bg: pal.accent,
            main_action: UiAction::QuickSnip,
            split_action: None,
        },
        TileSpec {
            col: 2,
            row: 1,
            icon: SvgIcon::Moon,
            label: "Night light",
            active: inp.controls.night_light_on,
            active_bg: pal.amber,
            main_action: UiAction::ControlsToggleNightLight,
            split_action: None,
        },
    ];

    for t in &tiles {
        let tx = right_x + t.col as f32 * (cell_w + t_gap_x);
        let ty = body.y + t.row as f32 * (cell_h + t_gap_y);
        let tr = Rect::new(tx, ty, cell_w, tile_h);
        let hov = is_hovered(inp, tr);
        let prs = is_pressed(inp, t.main_action);

        let bg = if t.active {
            if prs {
                t.active_bg.mix(Rgba::hex(0x000000, 1.0), 0.14)
            } else if hov {
                t.active_bg.mix(Rgba::hex(0xFFFFFF, 1.0), 0.10)
            } else {
                t.active_bg
            }
        } else if prs {
            pal.bg_card_pressed
        } else if hov {
            pal.bg_card_hover
        } else {
            pal.bg_card
        };
        c.fill_rr(tr.x, tr.y, tr.w, tr.h, tile_r, bg.fade(alpha));

        let fg = if t.active {
            if t.active_bg.luminance() > 0.45 {
                Rgba::hex(0x0A0B0F, 0.96)
            } else {
                Rgba::hex(0xFFFFFF, 0.98)
            }
        } else {
            pal.text_primary
        };

        let cy = tr.y + tr.h * 0.5;
        if let Some(sub_act) = t.split_action {
            let div_x = tr.x + tr.w * 0.60;
            let left_hit = Rect::new(tr.x, tr.y, div_x - tr.x, tr.h);
            let right_hit = Rect::new(div_x, tr.y, tr.x + tr.w - div_x, tr.h);
            let div_col = if t.active {
                fg.with_alpha(0.24 * alpha)
            } else {
                Rgba::hex(0xFFFFFF, 0.12 * alpha)
            };
            c.draw_line(div_x, tr.y + 11.0, div_x, tr.y + tr.h - 11.0, 1.0, div_col);
            c.draw_svg_icon(t.icon, tr.x + (div_x - tr.x) * 0.5, cy, 19.5, fg.fade(alpha));
            c.draw_svg_icon(SvgIcon::ChevronRight, div_x + (tr.x + tr.w - div_x) * 0.5, cy, 15.0, fg.fade(0.85 * alpha));
            hits.push(HitTarget { rect: left_hit, action: t.main_action });
            hits.push(HitTarget { rect: right_hit, action: sub_act });
        } else {
            c.draw_svg_icon(t.icon, tr.x + tr.w * 0.5, cy, 20.0, fg.fade(alpha));
            hits.push(HitTarget { rect: tr, action: t.main_action });
        }

        // Crisp label centered right below the square tile (exact PixelPerch spacing!)
        c.draw_text(
            t.label,
            &f.ui_11,
            tr.x - 2.0,
            tr.y + tr.h + 3.0,
            tr.w + 4.0,
            lbl_h,
            pal.text_secondary.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
    }
}
