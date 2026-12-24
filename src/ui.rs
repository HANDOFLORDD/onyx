use crate::audio::AudioEngine;
use crate::compositor::{align_center, align_left, align_right, DrawCanvas, FontSet};
use crate::config::{AccentId, OnyxConfig, TabId, ThemeId};
use crate::focus::FocusEngine;
use crate::media::MediaSnapshot;
use crate::shelf::ShelfItem;
use crate::sport::{sport_logo_key, SportSnapshot, CLUB_PRESETS};
use crate::system::{dock_slot_icon_key, format_net_speed, SystemSnapshot};
use crate::theme::{Rgba, ThemePalette};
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
    FocusToggleMode,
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
    CycleCardStyle,
    CycleScale,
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

#[allow(dead_code)]
pub struct UiFrameInput<'a> {
    pub canvas_w: f32,
    pub notch_x: f32,
    pub notch_y: f32,
    pub notch_w: f32,
    pub notch_h: f32,
    pub radius: f32,
    pub expand_t: f32,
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
    pub vault: &'a VaultEngine,
    pub clips_scroll: usize,
    pub notes_scroll: usize,
    pub toast: Option<&'a str>,
}

/// Proportional layout metrics driven cleanly by `NotchScale` (Compact 0.90 / Standard 1.00 / Spacious 1.14).
/// Every card, header, button, crest, gap, and icon scales organically — zero empty dead voids!
#[derive(Clone, Copy, Debug)]
struct LayoutMetrics {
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
}

impl LayoutMetrics {
    fn from_cfg(cfg: &OnyxConfig) -> Self {
        let s = cfg.scale.ui_scale();
        let pad = (12.0 * s).round();
        let gap = (8.0 * s).round();
        let hdr_h = (25.0 * s).round();
        let hdr_top = (8.0 * s).round();
        let sep_y_off = hdr_top + hdr_h + (6.0 * s).round();
        let body_top = sep_y_off + (6.0 * s).round();
        let ctl_sz = (24.0 * s).round();
        let clk_w = (46.0 * s).round();
        let cr = (cfg.card_style.radius() * (0.94 + 0.06 * s)).round();
        Self {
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
        }
    }

    fn right_controls_w(&self) -> f32 {
        self.ctl_sz * 2.0 + 5.0 + self.clk_w + 10.0
    }
}

/// Adaptive header tab layout: as tabs are removed, remaining tabs smoothly expand & redistribute!
pub fn compute_tab_layout(cfg: &OnyxConfig, notch_w: f32) -> (f32, f32, f32) {
    let m = LayoutMetrics::from_cfg(cfg);
    let enabled = cfg.enabled_feature_tabs();
    let count = enabled.len().max(1);
    let avail = (notch_w - m.pad * 2.0 - m.right_controls_w() - 6.0).max(110.0);
    let gap = if count <= 2 {
        8.0 * m.s
    } else if count <= 4 {
        6.5 * m.s
    } else {
        4.5 * m.s
    };
    let max_cap = match count {
        1 => 148.0 * m.s,
        2 => 138.0 * m.s,
        3 => 122.0 * m.s,
        4 => 106.0 * m.s,
        5 => 94.0 * m.s,
        _ => 84.0 * m.s,
    };
    let raw_w = (avail - gap * (count.saturating_sub(1)) as f32) / count as f32;
    let tab_w = raw_w.clamp(40.0 * m.s, max_cap);
    (m.pad, tab_w, gap)
}

/// Shared visible-row count for the Per-App Audio Mixer (used by both `ui.rs` and `main.rs` scroll logic).
pub fn mixer_visible_rows(scale: crate::config::NotchScale) -> usize {
    match scale {
        crate::config::NotchScale::Compact => 3,
        crate::config::NotchScale::Standard | crate::config::NotchScale::Wide => 4,
    }
}

/// Exact header tab `(local_x_from_notch_left, width)` so `main.rs` can spring-glide the accent pill!
pub fn compute_tab_rect(cfg: &OnyxConfig, notch_w: f32, target: TabId) -> Option<(f32, f32)> {
    if target == TabId::Settings {
        return None;
    }
    let enabled = cfg.enabled_feature_tabs();
    let idx = enabled.iter().position(|&t| t == target)?;
    let (start_x, tab_w, gap) = compute_tab_layout(cfg, notch_w);
    let local_x = start_x + idx as f32 * (tab_w + gap);
    Some((local_x, tab_w))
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

    let is_bezel = inp.cfg.corner_style.is_bezel_merged();
    let ear = if is_bezel { (8.0 + 2.0 * inp.expand_t).round() } else { 0.0 };

    // Subtle soft ambient drop shadow
    if inp.expand_t > 0.04 {
        let sa = 0.24 * inp.expand_t;
        if is_bezel {
            c.fill_bezel_notch(x - 2.0, y, w + 4.0, h + 4.0, r + 2.0, ear + 1.0, Rgba::new(0.0, 0.0, 0.0, sa * 0.55));
        } else {
            c.fill_rr(x - 3.0, y + 3.0, w + 6.0, h + 5.0, r + 3.0, Rgba::new(0.0, 0.0, 0.0, sa * 0.42));
            c.fill_rr(x - 1.0, y + 1.5, w + 2.0, h + 2.0, r + 1.0, Rgba::new(0.0, 0.0, 0.0, sa * 0.65));
        }
    } else if !is_bezel && h > 12.0 {
        c.fill_rr(x - 1.0, y + 1.5, w + 2.0, h + 2.0, r + 1.0, Rgba::new(0.0, 0.0, 0.0, 0.30));
    }

    // Main Notch Shell Body (Bezel Notch concave hardware silhouette OR Floating Pill/Arch!)
    if is_bezel {
        c.fill_bezel_notch(x, y, w, h, r, ear, pal.bg_shell);
    } else {
        c.fill_rr(x, y, w, h, r, pal.bg_shell);
    }

    // Subtle expressive accent atmospheric wash inside shell
    if pal.is_chromatic_accent && !is_bezel {
        let wash_a = pal.accent_wash.a * (0.45 + 0.55 * inp.expand_t);
        c.fill_rr(
            x + 1.0,
            y + 1.0,
            (w - 2.0).max(1.0),
            (h - 2.0).max(1.0),
            (r - 1.0).max(2.0),
            pal.accent.with_alpha(wash_a),
        );
    } else if inp.expand_t > 0.35 && inp.active_tab == TabId::Media && inp.media.has_session && !is_bezel {
        if let Some((tr, tg, tb)) = inp.media.art_tint {
            let wash_alpha = if pal.uses_gpu_glass { 0.09 } else { 0.055 } * inp.expand_t;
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

    // Refractive inner glass highlight (Liquid Glass)
    if pal.uses_gpu_glass && w > 30.0 && !is_bezel {
        c.stroke_rr(
            x + 1.5,
            y + 1.5,
            (w - 3.0).max(1.0),
            (h - 3.0).max(1.0),
            (r - 1.0).max(2.0),
            1.0,
            Rgba::hex(0xFFFFFF, 0.13),
        );
    }

    // Crisp top specular highlight bar (skipped when merged into physical top bezel or ultra-slim stealth)
    if pal.specular_top.a > 0.01 && w > 40.0 && h > 14.0 && !is_bezel {
        let inset = r.max(10.0);
        if w > inset * 2.0 + 4.0 {
            c.draw_line(x + inset, y + 1.0, x + w - inset, y + 1.0, 1.0, pal.specular_top);
        }
    }

    // Architectural outer border (or glowing emerald border during Goal Flash!)
    let border_col = if inp.mode == NotchVisualMode::GoalFlash && inp.expand_t < 0.2 {
        pal.emerald.with_alpha(0.92)
    } else {
        pal.border_outer
    };
    if border_col.a > 0.01 {
        if is_bezel {
            c.stroke_bezel_notch(x + 0.5, y, w - 1.0, h - 0.5, r, ear, 1.0, border_col);
        } else {
            c.stroke_rr(x, y, w, h, r, 1.0, border_col);
        }
    }

    // Split Island Detached Satellite Bubble (when collapsed & CornerStyle::SplitDual!)
    let compact_alpha = (1.0 - inp.expand_t * 2.4).clamp(0.0, 1.0);
    if compact_alpha > 0.02
        && inp.cfg.corner_style.is_split_dual()
        && !matches!(inp.mode, NotchVisualMode::DropZone | NotchVisualMode::VolumeOsd)
        && !(inp.mode == NotchVisualMode::Idle && inp.cfg.idle_style == crate::config::IdleStyle::MinimalBar)
    {
        draw_split_satellite_bubble(c, inp, f, x + w + 6.0, y, h, compact_alpha);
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
            draw_expanded_deck(c, inp, f, expanded_alpha, hits);
        }
    }

    // Transient bottom toast pill
    if let Some(msg) = inp.toast {
        if inp.expand_t > 0.5 {
            let th = (22.0 * inp.cfg.scale.ui_scale()).round();
            let tw = (c.measure_text_width(msg, &f.ui_11) + 28.0).clamp(120.0, w - 32.0);
            let tx = x + (w - tw) * 0.5;
            let ty = y + h - th - 9.0;
            c.fill_rr(tx, ty, tw, th, th * 0.5, Rgba::hex(0x090A0E, 0.96));
            c.stroke_rr(tx, ty, tw, th, th * 0.5, 1.0, pal.accent.with_alpha(0.75));
            c.draw_text(
                msg,
                &f.ui_11,
                tx + 8.0,
                ty,
                tw - 16.0,
                th,
                pal.text_primary,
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

/// Detached right-side Dynamic Island satellite circle for `CornerStyle::SplitDual`!
fn draw_split_satellite_bubble(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    bx: f32,
    by: f32,
    bh: f32,
    alpha: f32,
) {
    let pal = inp.pal;
    let r = bh * 0.5;
    c.fill_rr(bx, by, bh, bh, r, pal.bg_shell.fade(alpha));
    let rim = if inp.mode == NotchVisualMode::GoalFlash || inp.sport.live_match.is_some() {
        pal.emerald.with_alpha(0.65 * alpha)
    } else {
        pal.border_outer.fade(alpha)
    };
    if rim.a > 0.01 {
        c.stroke_rr(bx, by, bh, bh, r, 1.0, rim);
    }

    let cx = bx + r;
    let cy = by + r;
    let ico_sz = (bh - 10.0).clamp(15.0, 20.0).round();
    if inp.focus.running || inp.focus.finished {
        let dot_col = if inp.focus.finished || inp.focus.is_break() { pal.amber } else { pal.accent };
        c.stroke_circle(cx, cy, r - 5.5, 1.8, pal.track_bg.fade(alpha));
        c.draw_arc_progress(cx, cy, r - 5.5, inp.focus.progress(), 1.8, dot_col.fade(alpha));
        c.fill_circle(cx, cy, 2.2, dot_col.fade(alpha));
    } else if matches!(
        inp.mode,
        NotchVisualMode::LiveMatchCompact | NotchVisualMode::MatchdayCompact | NotchVisualMode::GoalFlash
    ) {
        draw_club_crest_or_badge(
            c,
            pal,
            f,
            &sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id),
            &inp.sport.team_abbr,
            0x3B4254,
            cx - ico_sz * 0.5,
            cy - ico_sz * 0.5,
            ico_sz,
            alpha,
        );
    } else if inp.mode == NotchVisualMode::MediaCompact && inp.media.has_session {
        if !c.draw_app_icon(&inp.media.source_key, cx - ico_sz * 0.5, cy - ico_sz * 0.5, ico_sz, alpha) {
            c.fill_circle(cx, cy, 3.6, pal.accent.fade(alpha));
        }
    } else if inp.audio.muted {
        draw_speaker_icon(c, cx, cy, 0.72, true, 0.0, pal.danger.fade(alpha));
    } else if inp.cfg.tab_sport
        && !inp.sport.team_id.is_empty()
        && c.sport_logo_avg_lum(&sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id)).is_some()
    {
        draw_club_crest_or_badge(
            c,
            pal,
            f,
            &sport_logo_key(&inp.sport.league_slug, &inp.sport.team_id),
            &inp.sport.team_abbr,
            0x3B4254,
            cx - ico_sz * 0.5,
            cy - ico_sz * 0.5,
            ico_sz,
            alpha,
        );
    } else {
        c.fill_circle(cx, cy, 3.2, pal.accent.with_alpha(0.85 * alpha));
    }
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
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

    if inp.focus.running || inp.focus.finished {
        let dot_col = if inp.focus.finished || inp.focus.is_break() { pal.amber } else { pal.accent };
        let with_eq =
            inp.cfg.tab_media && inp.media.has_session && inp.media.is_playing && w > 128.0;

        let bar_inset = (inp.radius * 0.65).clamp(10.0, 18.0);
        let bar_w = (w - bar_inset * 2.0).max(20.0);
        let prog = inp.focus.progress().clamp(0.0, 1.0);
        c.fill_rr(
            x + bar_inset,
            y + h - 3.0,
            bar_w,
            1.8,
            0.9,
            pal.track_bg.with_alpha(0.55 * alpha),
        );
        if prog > 0.005 {
            c.fill_rr(
                x + bar_inset,
                y + h - 3.0,
                (bar_w * prog).max(3.0),
                1.8,
                0.9,
                dot_col.fade(alpha),
            );
        }

        if with_eq {
            c.fill_circle(x + 15.0, y + h * 0.5 - 0.5, 3.2, dot_col.fade(alpha));
            c.draw_text(
                &inp.focus.formatted(),
                &f.mono_12_semi,
                x + 24.0,
                y - 0.5,
                68.0,
                h,
                pal.text_primary.fade(alpha),
                align_left(),
                None,
            );
            let eq_x = x + w - 25.0;
            for i in 0..3 {
                let lvl = inp.audio.eq_bars[i + 1];
                let bh = (lvl * 11.0).clamp(2.5, 11.0);
                c.fill_rr(
                    eq_x + i as f32 * 4.5,
                    y + (h - bh) * 0.5 - 0.5,
                    2.4,
                    bh,
                    1.2,
                    pal.accent.fade(alpha),
                );
            }
        } else {
            let txt = inp.focus.formatted();
            let tw = c.measure_text_width(&txt, &f.mono_12_semi);
            let group_w = 12.0 + tw;
            let start_x = x + (w - group_w) * 0.5;
            c.fill_circle(start_x + 3.0, y + h * 0.5 - 0.5, 3.2, dot_col.fade(alpha));
            c.draw_text(
                &txt,
                &f.mono_12_semi,
                start_x + 11.0,
                y - 0.5,
                tw + 8.0,
                h,
                pal.text_primary.fade(alpha),
                align_left(),
                None,
            );
        }
        hits.push(HitTarget {
            rect: Rect::new(x, y, w, h),
            action: UiAction::ExpandToTab(TabId::Focus),
        });
        return;
    }

    if inp.cfg.idle_style == crate::config::IdleStyle::MinimalBar {
        let bar_w = (w * 0.44).clamp(24.0, 40.0);
        c.fill_rr(
            x + (w - bar_w) * 0.5,
            y + (h - 2.4) * 0.5,
            bar_w,
            2.4,
            1.2,
            if inp.audio.muted { pal.danger } else { pal.accent }.with_alpha(0.72 * alpha),
        );
        return;
    }

    if inp.cfg.idle_style == crate::config::IdleStyle::SystemPulse {
        let dot_col = if inp.system.cpu_pct > 75.0 {
            pal.danger
        } else if inp.system.cpu_pct > 45.0 {
            pal.amber
        } else {
            pal.emerald
        };
        let txt = format!("CPU {:.0}%  ·  RAM {:.0}%", inp.system.cpu_pct, inp.system.ram_pct);
        c.fill_circle(x + 14.0, y + h * 0.5, 3.0, dot_col.fade(alpha));
        c.draw_text(
            &txt,
            &f.mono_11_semi,
            x + 22.0,
            y,
            w - 30.0,
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            f.ellipsis_mono_10.as_ref(),
        );
        hits.push(HitTarget {
            rect: Rect::new(x, y, w, h),
            action: UiAction::ExpandToTab(TabId::System),
        });
        return;
    }

    let clk = format_clock(inp.cfg.use_24h_clock, inp.cfg.show_clock_seconds);

    if inp.cfg.idle_style == crate::config::IdleStyle::ClockDate {
        let date_s = Local::now().format("%a %b %d").to_string();
        let full = format!("{}  ·  {}", clk, date_s);
        c.draw_text(
            &full,
            &f.mono_11_semi,
            x + 10.0,
            y,
            w - 20.0,
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
        return;
    }

    let shelf_cnt = inp.shelf_items.len();
    if shelf_cnt > 0
        && inp.cfg.tab_shelf
        && inp.cfg.idle_style == crate::config::IdleStyle::Smart
    {
        c.draw_text(
            &clk,
            &f.mono_12_semi,
            x + 14.0,
            y,
            66.0,
            h,
            pal.text_primary.fade(alpha),
            align_left(),
            None,
        );
        let badge = format!("{} files", shelf_cnt);
        let bw = 56.0;
        c.fill_rr(
            x + w - bw - 10.0,
            y + (h - 17.0) * 0.5,
            bw,
            17.0,
            8.5,
            pal.accent_soft.fade(alpha),
        );
        c.draw_text(
            &badge,
            &f.ui_10,
            x + w - bw - 10.0,
            y + (h - 17.0) * 0.5,
            bw,
            17.0,
            pal.accent.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget {
            rect: Rect::new(x, y, w, h),
            action: UiAction::ExpandToTab(TabId::Shelf),
        });
    } else {
        c.draw_text(
            &clk,
            &f.mono_12_semi,
            x,
            y,
            w,
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        if inp.audio.muted {
            c.fill_circle(x + w - 13.0, y + h * 0.5, 3.0, pal.danger.fade(alpha));
        } else if pal.is_chromatic_accent {
            c.fill_circle(x + 13.0, y + h * 0.5, 2.3, pal.accent.with_alpha(0.85 * alpha));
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
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let dim = if inp.media.is_playing { 1.0 } else { 0.72 };

    let art_h = (h - 7.0).clamp(18.0, 25.0);
    let art_w = if inp.media.art_aspect >= 1.3 {
        (art_h * 1.45).clamp(24.0, 36.0)
    } else {
        art_h
    };
    let art_x = x + 8.0;
    let art_y = y + (h - art_h) * 0.5;
    if !c.draw_rounded_art_rect(art_x, art_y, art_w, art_h, 6.0, alpha * dim) {
        if !c.draw_app_icon(&inp.media.source_key, art_x + (art_w - art_h) * 0.5, art_y, art_h, alpha * dim) {
            c.fill_rr(art_x, art_y, art_w, art_h, 6.0, pal.bg_card.fade(alpha));
            c.fill_circle(
                art_x + art_w * 0.5,
                art_y + art_h * 0.5,
                4.0,
                pal.accent.with_alpha(alpha * 0.85),
            );
        }
    }

    let eq_w = 24.0;
    let eq_x = x + w - eq_w - 10.0;
    let bar_col = if inp.media.is_app_muted {
        pal.danger.fade(alpha)
    } else if pal.is_chromatic_accent {
        pal.accent.fade(alpha * dim)
    } else {
        inp.media
            .art_tint
            .map(|(r, g, b)| Rgba::new(r.max(0.45), g.max(0.45), b.max(0.45), alpha * dim))
            .unwrap_or_else(|| pal.accent.fade(alpha * dim))
    };
    if inp.media.is_live_stream && inp.media.is_playing {
        c.fill_circle(eq_x + 12.0, y + h * 0.5, 3.6, pal.danger.fade(alpha));
    } else {
        for i in 0..5 {
            let lvl = if inp.media.is_playing && !inp.media.is_app_muted {
                inp.audio.eq_bars[i]
            } else {
                0.10
            };
            let bh = (lvl * 14.0).clamp(2.4, 14.0);
            let bx = eq_x + i as f32 * 4.5;
            let by = y + (h - bh) * 0.5;
            c.fill_rr(bx, by, 2.4, bh, 1.2, bar_col);
        }
    }

    let title_x = art_x + art_w + 8.0;
    let title_w = (eq_x - title_x - 8.0).max(20.0);
    c.draw_text(
        &inp.media.title,
        &f.ui_12,
        title_x,
        y,
        title_w,
        h,
        pal.text_primary.fade(alpha * dim),
        align_left(),
        f.ellipsis_ui_12.as_ref(),
    );
    hits.push(HitTarget {
        rect: Rect::new(x, y, w, h),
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
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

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
        draw_club_crest_or_badge(c, pal, f, &akey, &m.away_abbr, m.away_color, x + w - logo_sz - 10.0, ly, logo_sz, alpha);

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
            (w - pad_l - pad_r).max(40.0),
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
    } else {
        c.fill_circle(x + 14.0, y + h * 0.5, 3.4, pal.emerald.fade(alpha));
        c.draw_text(
            "LIVE",
            &f.mono_12_semi,
            x + 24.0,
            y,
            w - 34.0,
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
    }
    hits.push(HitTarget {
        rect: Rect::new(x, y, w, h),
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
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

    if let Some(m) = inp.sport.upcoming.first() {
        let logo_sz = (h - 10.0).clamp(16.0, 20.0).round();
        let ly = y + (h - logo_sz) * 0.5;
        let hkey = sport_logo_key(&inp.sport.league_slug, &m.home_id);
        let akey = sport_logo_key(&inp.sport.league_slug, &m.away_id);
        draw_club_crest_or_badge(c, pal, f, &hkey, &m.home_abbr, m.home_color, x + 10.0, ly, logo_sz, alpha);
        draw_club_crest_or_badge(c, pal, f, &akey, &m.away_abbr, m.away_color, x + w - logo_sz - 10.0, ly, logo_sz, alpha);

        let pad_l = 10.0 + logo_sz + 5.0;
        let pad_r = 10.0 + logo_sz + 5.0;
        let txt = m.compact_matchday_pill(inp.cfg.use_24h_clock);
        c.draw_text(
            &txt,
            &f.mono_11_semi,
            x + pad_l,
            y,
            (w - pad_l - pad_r).max(40.0),
            h,
            pal.text_primary.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
    }
    hits.push(HitTarget {
        rect: Rect::new(x, y, w, h),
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
    c.draw_text(
        msg,
        &f.mono_12_semi,
        x + 16.0 + logo_sz,
        y,
        (w - logo_sz - 28.0).max(60.0),
        h,
        pal.emerald.fade(alpha),
        align_left(),
        f.ellipsis_ui_12.as_ref(),
    );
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
    let msg = inp
        .sport
        .active_reminder
        .as_deref()
        .unwrap_or("Match starting soon");
    c.draw_text(
        msg,
        &f.ui_12,
        x + 16.0 + logo_sz,
        y,
        (w - logo_sz - 28.0).max(60.0),
        h,
        pal.text_primary.fade(alpha),
        align_left(),
        f.ellipsis_ui_12.as_ref(),
    );
    hits.push(HitTarget {
        rect: Rect::new(x, y, w, h),
        action: UiAction::SportDismissReminder,
    });
}

fn draw_compact_volume(c: &DrawCanvas<'_>, inp: &UiFrameInput<'_>, f: &FontSet, alpha: f32) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;

    let icon_col = if inp.audio.muted { pal.danger } else { pal.text_primary }.fade(alpha);
    draw_speaker_icon(c, x + 16.0, y + h * 0.5, 0.95, inp.audio.muted, inp.audio.volume, icon_col);

    let bar_x = x + 36.0;
    let bar_w = w - 86.0;
    let bar_h = 5.0;
    let bar_y = y + (h - bar_h) * 0.5;
    c.fill_rr(bar_x, bar_y, bar_w, bar_h, 2.5, pal.track_bg.fade(alpha));
    let fill_col = if inp.audio.muted { pal.danger } else { pal.accent }.fade(alpha);
    let vol = if inp.audio.muted { 0.0 } else { inp.audio.volume };
    if vol > 0.004 {
        let fill_w = (bar_w * vol).max(4.0);
        c.fill_rr(bar_x, bar_y, fill_w, bar_h, 2.5, fill_col);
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
        38.0,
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
    let cr = inp.cfg.card_style.radius();

    c.fill_rr(x + 12.0, y + 12.0, w - 24.0, h - 24.0, cr, pal.accent_soft);
    c.stroke_rr(
        x + 12.0,
        y + 12.0,
        w - 24.0,
        h - 24.0,
        cr,
        1.5,
        pal.accent.with_alpha(0.85),
    );

    let cx = x + w * 0.5;
    let ay = y + 27.0;
    c.draw_line(cx, ay - 7.0, cx, ay + 5.0, 2.0, pal.accent);
    c.draw_line(cx - 5.0, ay + 1.0, cx, ay + 6.0, 2.0, pal.accent);
    c.draw_line(cx + 5.0, ay + 1.0, cx, ay + 6.0, 2.0, pal.accent);

    c.draw_text(
        "Drop Files to Park on Onyx Shelf",
        &f.ui_13_semi,
        x + 16.0,
        y + 39.0,
        w - 32.0,
        20.0,
        pal.text_primary,
        align_center(),
        None,
    );
    let sub = if inp.shelf_items.is_empty() {
        "Drag them back out anytime into any folder or app".to_string()
    } else {
        format!("{} item(s) already parked on Shelf", inp.shelf_items.len())
    };
    c.draw_text(
        &sub,
        &f.ui_10,
        x + 16.0,
        y + 57.0,
        w - 32.0,
        16.0,
        pal.text_secondary,
        align_center(),
        None,
    );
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
    let rad = (inp.cfg.card_style.radius() * 0.65).min(r.h * 0.5);
    let bg = if active {
        if accent_active || pal.is_chromatic_accent {
            pal.accent
        } else {
            pal.bg_pill_active
        }
    } else if hov {
        pal.bg_card_hover
    } else {
        pal.bg_pill_inactive
    };
    let fg = if active {
        pal.text_on_accent
    } else if hov {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    c.fill_rr(r.x, r.y, r.w, r.h, rad, bg.with_alpha(bg.a * alpha));
    if !active {
        let bc = if hov {
            pal.accent_border.with_alpha(0.45 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        };
        if bc.a > 0.01 {
            c.stroke_rr(r.x, r.y, r.w, r.h, rad, 1.0, bc);
        }
    }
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
    // HEADER BAR: Adaptive Expanding Tabs + Gliding Accent Pill + Clock / Pin / Settings
    // -------------------------------------------------------------------------
    let hdr_y = y + m.hdr_top;
    let hdr_h = m.hdr_h;
    let pill_r = (m.cr * 0.72).min(hdr_h * 0.5);

    let enabled_tabs = inp.cfg.enabled_feature_tabs();
    let (start_x, tab_w, tab_gap) = compute_tab_layout(inp.cfg, w);
    let drag_info = inp.dragging_tab;

    // Draw gliding spring-animated active tab pill behind the active tab (hidden while floating-dragging a tab)
    if inp.active_tab != TabId::Settings && drag_info.is_none() {
        let ind_x = x + inp.tab_ind_x;
        let ind_w = inp.tab_ind_w.clamp(36.0, tab_w + 18.0);
        c.fill_rr(ind_x, hdr_y, ind_w, hdr_h, pill_r, pal.accent.fade(alpha));
    }

    // Use slightly richer font when tabs expand wider (fewer tabs or Spacious scale!)
    let tab_font = if tab_w >= 86.0 { &f.ui_12 } else { &f.ui_11 };
    let total_tabs_w = enabled_tabs.len() as f32 * tab_w
        + enabled_tabs.len().saturating_sub(1) as f32 * tab_gap;

    let mut tx = x + start_x;
    for tab in &enabled_tabs {
        let tab = *tab;
        let r = Rect::new(tx, hdr_y, tab_w, hdr_h);
        let is_dragged = drag_info.map_or(false, |(dt, _)| dt == tab);

        if is_dragged {
            // Subtle recessed target slot showing exactly where the held tab will drop
            c.fill_rr(
                r.x + 1.0,
                r.y + 1.0,
                r.w - 2.0,
                r.h - 2.0,
                pill_r,
                pal.accent_soft.with_alpha(0.32 * alpha),
            );
            c.stroke_rr(
                r.x + 1.0,
                r.y + 1.0,
                r.w - 2.0,
                r.h - 2.0,
                pill_r,
                1.0,
                pal.accent.with_alpha(0.55 * alpha),
            );
        } else {
            let active = inp.active_tab == tab && drag_info.is_none();
            let hov = drag_info.is_none() && is_hovered(inp, r);
            if !active && hov {
                c.fill_rr(r.x, r.y, r.w, r.h, pill_r, pal.bg_card_hover.fade(alpha));
            }
            let dim = if drag_info.is_some() { 0.78 } else { 1.0 };
            let tc = if active {
                pal.text_on_accent
            } else if hov {
                pal.text_primary
            } else {
                pal.text_secondary
            };
            c.draw_text(
                tab.label(),
                tab_font,
                r.x + 4.0,
                r.y,
                r.w - 8.0,
                r.h,
                tc.fade(alpha * dim),
                align_center(),
                None,
            );

            if !active {
                let dot_r = (2.5 * m.s).clamp(2.2, 3.2);
                if tab == TabId::Focus && inp.focus.running {
                    c.fill_circle(r.x + r.w - 7.0, r.y + 6.0, dot_r, pal.accent.fade(alpha * dim));
                } else if tab == TabId::Sport && inp.sport.live_match.is_some() {
                    c.fill_circle(r.x + r.w - 7.0, r.y + 6.0, dot_r, pal.emerald.fade(alpha * dim));
                } else if tab == TabId::Shelf && !inp.shelf_items.is_empty() {
                    c.fill_circle(r.x + r.w - 7.0, r.y + 6.0, dot_r, pal.accent.fade(alpha * dim));
                }
            }
        }
        hits.push(HitTarget {
            rect: r,
            action: UiAction::SelectTab(tab),
        });
        tx += tab_w + tab_gap;
    }

    // Floating dragged tab pill drawn crisp & elevated on top of the tab bar!
    if let Some((drag_tab, cursor_x)) = drag_info {
        let min_x = x + start_x;
        let max_x = (x + start_x + total_tabs_w - tab_w).max(min_x);
        let fx = (cursor_x - tab_w * 0.5).clamp(min_x, max_x);
        let fy = hdr_y - 1.5;
        // Soft accent elevation halo
        c.fill_rr(
            fx - 1.5,
            fy - 1.0,
            tab_w + 3.0,
            hdr_h + 2.5,
            pill_r + 1.0,
            pal.accent.with_alpha(0.28 * alpha),
        );
        c.fill_rr(fx, fy, tab_w, hdr_h, pill_r, pal.accent.fade(alpha));
        c.stroke_rr(
            fx,
            fy,
            tab_w,
            hdr_h,
            pill_r,
            1.0,
            Rgba::hex(0xFFFFFF, 0.35 * alpha),
        );
        // Subtle 2-dot drag grip on left edge
        let gx = fx + 6.0;
        let gcy = fy + hdr_h * 0.5;
        c.fill_circle(gx, gcy - 2.2, 1.05, pal.text_on_accent.with_alpha(0.65 * alpha));
        c.fill_circle(gx, gcy + 2.2, 1.05, pal.text_on_accent.with_alpha(0.65 * alpha));
        c.draw_text(
            drag_tab.label(),
            tab_font,
            fx + 7.0,
            fy,
            tab_w - 10.0,
            hdr_h,
            pal.text_on_accent.fade(alpha),
            align_center(),
            None,
        );
    }

    // Right Header Controls: Settings Gear + Pin + Local Clock (scaled proportionally!)
    let gear_r = Rect::new(x + w - m.pad - m.ctl_sz, hdr_y, m.ctl_sz, hdr_h);
    let gear_active = inp.active_tab == TabId::Settings;
    let ctl_r = (8.0 * m.s).min(hdr_h * 0.4);
    if gear_active {
        c.fill_rr(gear_r.x, gear_r.y, gear_r.w, gear_r.h, ctl_r, pal.accent.fade(alpha));
    } else if is_hovered(inp, gear_r) {
        c.fill_rr(gear_r.x, gear_r.y, gear_r.w, gear_r.h, ctl_r, pal.bg_card_hover.fade(alpha));
    }
    draw_gear_icon(
        c,
        gear_r.x + gear_r.w * 0.5,
        gear_r.y + gear_r.h * 0.5,
        m.s,
        if gear_active {
            pal.text_on_accent
        } else {
            pal.text_secondary
        }
        .fade(alpha),
    );
    hits.push(HitTarget {
        rect: gear_r,
        action: UiAction::ToggleSettings,
    });

    let pin_r = Rect::new(gear_r.x - m.ctl_sz - 5.0, hdr_y, m.ctl_sz, hdr_h);
    if inp.pinned {
        c.fill_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, pal.accent_soft.fade(alpha));
        c.stroke_rr(
            pin_r.x,
            pin_r.y,
            pin_r.w,
            pin_r.h,
            ctl_r,
            1.0,
            pal.accent_border.fade(alpha),
        );
    } else if is_hovered(inp, pin_r) {
        c.fill_rr(pin_r.x, pin_r.y, pin_r.w, pin_r.h, ctl_r, pal.bg_card_hover.fade(alpha));
    }
    draw_pin_icon(
        c,
        pin_r.x + pin_r.w * 0.5,
        pin_r.y + pin_r.h * 0.5,
        m.s,
        inp.pinned,
        if inp.pinned {
            pal.accent
        } else {
            pal.text_muted
        }
        .fade(alpha),
    );
    hits.push(HitTarget {
        rect: pin_r,
        action: UiAction::TogglePin,
    });

    let clk = format_clock(inp.cfg.use_24h_clock, false);
    c.draw_text(
        &clk,
        &f.mono_11_semi,
        pin_r.x - m.clk_w - 6.0,
        hdr_y,
        m.clk_w,
        hdr_h,
        pal.text_secondary.fade(alpha),
        align_right(),
        None,
    );

    // Hairline separator under header
    c.draw_line(
        x + m.pad,
        y + m.sep_y_off,
        x + w - m.pad,
        y + m.sep_y_off,
        1.0,
        pal.border_card.with_alpha(0.70 * alpha),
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
fn draw_tab_media(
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
    let audio_strip_h = (52.0 * m.s).round();
    let gap = m.gap;
    let hero = Rect::new(body.x, body.y, body.w, (body.h - audio_strip_h - gap).max(106.0));

    // Upper Hero Card Shell (Now Playing OR Live Per-App Audio Mixer!)
    c.fill_rr(hero.x, hero.y, hero.w, hero.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(
        hero.x,
        hero.y,
        hero.w,
        hero.h,
        cr,
        1.0,
        if (inp.media.is_playing || inp.media_mixer_open) && pal.is_chromatic_accent {
            pal.accent_border.with_alpha(0.42 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        },
    );

    if inp.media_mixer_open {
        draw_media_per_app_mixer(c, inp, f, m, hero, alpha, hits);
    } else {
        draw_media_now_playing(c, inp, f, m, hero, alpha, hits);
    }

    // Bottom Strip: Master Volume + Working Mute (Left) + Output Device Switcher (Right)
    let strip_y = hero.y + hero.h + gap;
    let vol_card_w = body.w * 0.59 - gap * 0.5;
    let out_card_x = body.x + vol_card_w + gap;
    let out_card_w = body.w - vol_card_w - gap;

    c.fill_rr(body.x, strip_y, vol_card_w, audio_strip_h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(
        body.x,
        strip_y,
        vol_card_w,
        audio_strip_h,
        cr,
        1.0,
        if inp.audio.muted {
            pal.danger.with_alpha(0.50 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        },
    );

    let mute_sz = (32.0 * m.s).round();
    let mute_r = Rect::new(
        body.x + (8.0 * m.s).round(),
        strip_y + (audio_strip_h - mute_sz) * 0.5,
        mute_sz,
        mute_sz,
    );
    let mute_rad = (9.0 * m.s).min(mute_sz * 0.4);
    if inp.audio.muted {
        c.fill_rr(mute_r.x, mute_r.y, mute_r.w, mute_r.h, mute_rad, pal.danger.with_alpha(0.22 * alpha));
    } else if is_hovered(inp, mute_r) {
        c.fill_rr(mute_r.x, mute_r.y, mute_r.w, mute_r.h, mute_rad, pal.bg_card_hover.fade(alpha));
    }
    draw_speaker_icon(
        c,
        mute_r.x + mute_r.w * 0.5,
        mute_r.y + mute_r.h * 0.5,
        m.s,
        inp.audio.muted,
        inp.audio.volume,
        if inp.audio.muted { pal.danger } else { pal.text_primary }.fade(alpha),
    );
    hits.push(HitTarget {
        rect: mute_r,
        action: UiAction::AudioToggleMute,
    });

    let pct_w = (40.0 * m.s).round();
    let sl_x = mute_r.x + mute_r.w + (8.0 * m.s).round();
    let sl_w = (vol_card_w - (sl_x - body.x) - pct_w - (10.0 * m.s).round()).max(50.0);
    let vol_hit_r = Rect::new(sl_x - 4.0, strip_y + 4.0, sl_w + 8.0, audio_strip_h - 8.0);
    let vol_hov = is_hovered(inp, vol_hit_r) || inp.dragging_vol_active;
    let track_h = ((if inp.dragging_vol_active { 6.8 } else { 6.0 }) * m.s).clamp(5.0, 8.2);
    let sl_y = strip_y + (audio_strip_h - track_h) * 0.5;
    c.fill_rr(sl_x, sl_y, sl_w, track_h, track_h * 0.5, pal.track_bg.fade(alpha));
    // Live master audio peak shimmer inside slider track
    if inp.audio.live_peak > 0.02 && !inp.audio.muted {
        let pk_w = (sl_w * inp.audio.live_peak).clamp(3.0, sl_w);
        c.fill_rr(sl_x, sl_y, pk_w, track_h, track_h * 0.5, pal.emerald.with_alpha(0.28 * alpha));
    }
    let v_frac = if inp.audio.muted { 0.0 } else { inp.audio.volume };
    let v_col = if inp.audio.muted { pal.danger } else { pal.accent };
    if v_frac > 0.005 {
        c.fill_rr(sl_x, sl_y, (sl_w * v_frac).max(track_h), track_h, track_h * 0.5, v_col.fade(alpha));
    }
    let knob_r = (if inp.dragging_vol_active { 6.3 } else if vol_hov { 5.8 } else { 4.9 } * m.s).clamp(4.4, 7.2);
    c.fill_circle(sl_x + sl_w * v_frac, sl_y + track_h * 0.5, knob_r + 2.2, v_col.with_alpha(if vol_hov { 0.45 } else { 0.28 } * alpha));
    c.fill_circle(sl_x + sl_w * v_frac, sl_y + track_h * 0.5, knob_r, pal.text_primary.fade(alpha));
    hits.push(HitTarget {
        rect: vol_hit_r,
        action: UiAction::AudioVolumeSlider,
    });

    let vol_txt = if inp.audio.muted {
        "MUTE".to_string()
    } else {
        format!("{}%", (inp.audio.volume * 100.0).round() as i32)
    };
    c.draw_text(
        &vol_txt,
        &f.mono_11_semi,
        body.x + vol_card_w - pct_w - (8.0 * m.s).round(),
        strip_y,
        pct_w,
        audio_strip_h,
        if inp.audio.muted { pal.danger } else if inp.dragging_vol_active { pal.accent } else { pal.text_secondary }.fade(alpha),
        align_right(),
        None,
    );

    // Output Device Switcher Card (universal Windows playback device cycler)
    let out_r = Rect::new(out_card_x, strip_y, out_card_w, audio_strip_h);
    let out_hov = is_hovered(inp, out_r);
    let out_bg = if out_hov { pal.bg_card_hover } else { pal.bg_card };
    c.fill_rr(out_r.x, out_r.y, out_r.w, out_r.h, cr, out_bg.with_alpha(out_bg.a * alpha));
    c.stroke_rr(
        out_r.x,
        out_r.y,
        out_r.w,
        out_r.h,
        cr,
        1.0,
        if out_hov {
            pal.accent_border.with_alpha(0.55 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        },
    );

    let op = (10.0 * m.s).round();
    let out_name = inp.audio.short_active_output();
    let l1_h = audio_strip_h * 0.28;
    let l2_h = audio_strip_h * 0.36;
    let l3_h = audio_strip_h * 0.28;
    let y0 = out_r.y + audio_strip_h * 0.06;

    // Subtle device icon badge on left of Output card
    let dev_ico_sz = (24.0 * m.s).round();
    let dev_ico_x = out_r.x + op - 1.0;
    let dev_ico_y = out_r.y + (audio_strip_h - dev_ico_sz) * 0.5;
    let out_low = out_name.to_ascii_lowercase();
    let is_headset = out_low.contains("headphone")
        || out_low.contains("headset")
        || out_low.contains("earbud")
        || out_low.contains("airpod")
        || out_low.contains("buds")
        || out_low.contains("crusher")
        || inp.audio.is_virtual_cable;
    c.fill_rr(
        dev_ico_x,
        dev_ico_y,
        dev_ico_sz,
        dev_ico_sz,
        (7.0 * m.s).min(dev_ico_sz * 0.35),
        pal.bg_pill_inactive.fade(alpha),
    );
    if is_headset {
        draw_headphones_icon(
            c,
            dev_ico_x + dev_ico_sz * 0.5,
            dev_ico_y + dev_ico_sz * 0.5,
            m.s * 0.85,
            if out_hov { pal.accent } else { pal.text_secondary }.fade(alpha),
        );
    } else {
        draw_speaker_icon(
            c,
            dev_ico_x + dev_ico_sz * 0.5,
            dev_ico_y + dev_ico_sz * 0.5,
            m.s * 0.72,
            false,
            0.8,
            if out_hov { pal.accent } else { pal.text_secondary }.fade(alpha),
        );
    }

    let text_x = dev_ico_x + dev_ico_sz + (8.0 * m.s).round();
    let text_w = (out_r.x + out_r.w - text_x - op).max(50.0);

    c.draw_tracked_label(
        "AUDIO OUTPUT",
        &f.mono_10,
        text_x,
        y0,
        text_w - 16.0,
        l1_h,
        pal.text_muted.fade(alpha),
        align_left(),
        0.45,
        None,
    );
    draw_swap_icon(
        c,
        out_r.x + out_r.w - op - 7.0,
        y0 + l1_h * 0.5,
        m.s * 0.82,
        if out_hov { pal.accent } else { pal.text_muted }.fade(alpha),
    );
    c.draw_text(
        &out_name,
        &f.ui_12,
        text_x,
        y0 + l1_h - 1.0,
        text_w,
        l2_h,
        pal.text_primary.fade(alpha),
        align_left(),
        f.ellipsis_ui_12.as_ref(),
    );
    let sub_line = if inp.audio.outputs.len() > 1 {
        format!("{} outputs · click to switch", inp.audio.outputs.len())
    } else {
        "Active playback device".to_string()
    };
    c.draw_text(
        &sub_line,
        &f.mono_10,
        text_x,
        y0 + l1_h + l2_h - 2.0,
        text_w,
        l3_h,
        pal.text_secondary.fade(alpha),
        align_left(),
        f.ellipsis_mono_10.as_ref(),
    );
    hits.push(HitTarget {
        rect: out_r,
        action: UiAction::AudioCycleOutput,
    });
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
        let ah = max_art_h.min(hero.w * 0.34);
        let aw = (ah * aspect).clamp(56.0 * m.s, hero.w * 0.34);
        (aw.round(), ah.round())
    };

    let art_x = hero.x + pad;
    let art_y = hero.y + (hero.h - art_h) * 0.5;
    let art_r = (m.cr * 0.80).clamp(8.0, 14.0);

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
            c.stroke_circle(
                art_x + art_w * 0.5,
                art_y + art_h * 0.5,
                art_h.min(art_w) * 0.27,
                1.5,
                pal.accent.with_alpha(0.35 * alpha),
            );
            c.fill_circle(
                art_x + art_w * 0.5,
                art_y + art_h * 0.5,
                4.8 * m.s,
                pal.accent.with_alpha(0.85 * alpha),
            );
        }
    }
    let art_border = if pal.is_chromatic_accent {
        pal.accent.with_alpha(0.42 * alpha)
    } else if let Some((tr, tg, tb)) = inp.media.art_tint {
        Rgba::new(tr, tg, tb, 0.48 * alpha)
    } else {
        pal.border_card.fade(alpha)
    };
    if inp.media.has_session {
        c.stroke_rr(art_x, art_y, art_w, art_h, art_r, 1.0, art_border);
    }

    let info_x = art_x + art_w + (13.0 * m.s).round();
    let info_w = (hero.x + hero.w - info_x - pad).max(120.0);

    let app_cnt = inp.audio.sessions.iter().filter(|s| !s.is_system).count();
    let mixer_lbl = if app_cnt > 0 {
        format!("Mixer · {}", app_cnt)
    } else {
        "Mixer".to_string()
    };
    let mix_h = (21.0 * m.s).round();
    let mix_ico_pad = (15.0 * m.s).round();
    let mix_w = (c.measure_text_width(&mixer_lbl, &f.ui_10) + mix_ico_pad + 18.0 * m.s)
        .clamp(68.0 * m.s, 112.0 * m.s);
    let mix_r = Rect::new(hero.x + hero.w - pad - mix_w, hero.y + pad - 1.0, mix_w, mix_h);
    let mix_hov = is_hovered(inp, mix_r);
    let mix_rad = (inp.cfg.card_style.radius() * 0.65).min(mix_h * 0.5);
    c.fill_rr(
        mix_r.x,
        mix_r.y,
        mix_r.w,
        mix_r.h,
        mix_rad,
        if mix_hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
    );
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
    let mix_fg = if mix_hov { pal.text_primary } else { pal.text_secondary };
    draw_mixer_sliders_icon(
        c,
        mix_r.x + (10.5 * m.s).round(),
        mix_r.y + mix_r.h * 0.5,
        m.s * 0.85,
        if mix_hov { pal.accent } else { mix_fg }.fade(alpha),
    );
    c.draw_text(
        &mixer_lbl,
        &f.ui_10,
        mix_r.x + mix_ico_pad + 4.0,
        mix_r.y,
        mix_r.w - mix_ico_pad - 10.0,
        mix_r.h,
        mix_fg.fade(alpha),
        align_left(),
        None,
    );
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
                .map(|(r, g, b)| Rgba::new(r.max(0.45), g.max(0.45), b.max(0.45), alpha))
                .unwrap_or_else(|| pal.accent.fade(alpha))
        };
        for i in 0..5 {
            let lvl = if inp.media.is_playing && !inp.media.is_app_muted {
                inp.audio.eq_bars[i]
            } else {
                0.08
            };
            let max_bh = (14.0 * m.s).clamp(12.0, 17.0);
            let bh = (lvl * max_bh).clamp(2.2, max_bh);
            c.fill_rr(
                eq_x + i as f32 * (4.8 * m.s),
                hero.y + pad + (mix_h - bh) * 0.5 - 1.0,
                2.5 * m.s.min(1.08),
                bh,
                1.25,
                eq_col,
            );
        }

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
            let bar_h = ((if seek_hov { 5.6 } else { 4.8 }) * m.s).clamp(4.0, 6.6);
            let bar_y = bar_row_y + (bar_row_h - bar_h) * 0.5;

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

            c.fill_rr(bar_x, bar_y, bar_w, bar_h, bar_h * 0.5, pal.track_bg.fade(alpha));
            let frac = inp.media.progress_fraction();
            c.fill_rr(bar_x, bar_y, (bar_w * frac).max(bar_h), bar_h, bar_h * 0.5, pal.accent.fade(alpha));
            if inp.media.can_seek {
                let knob_x = bar_x + bar_w * frac;
                let knob_y = bar_y + bar_h * 0.5;
                let kr = ((if inp.dragging_seek_active { 5.2 } else if seek_hov { 4.5 } else { 3.6 }) * m.s).clamp(3.2, 6.0);
                c.fill_circle(knob_x, knob_y, kr + 1.8, pal.accent.with_alpha(if seek_hov { 0.45 } else { 0.35 } * alpha));
                c.fill_circle(knob_x, knob_y, kr, pal.text_primary.fade(alpha));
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
        c.fill_rr(
            prev_r.x,
            prev_r.y,
            prev_r.w,
            prev_r.h,
            side_h * 0.45,
            if prev_hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(prev_a),
        );
        c.stroke_rr(
            prev_r.x,
            prev_r.y,
            prev_r.w,
            prev_r.h,
            side_h * 0.45,
            1.0,
            if prev_hov { pal.accent_border.with_alpha(0.45 * prev_a) } else { pal.border_card.with_alpha(0.65 * prev_a) },
        );
        draw_prev_icon(c, prev_r.x + prev_r.w * 0.5, prev_r.y + prev_r.h * 0.5, m.s * 0.90, pal.text_primary.fade(prev_a));
        if prev_en {
            hits.push(HitTarget { rect: prev_r, action: UiAction::MediaPrev });
        }

        let play_bg = if is_hovered(inp, play_r) {
            pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14)
        } else {
            pal.accent
        };
        c.fill_rr(play_r.x, play_r.y, play_r.w, play_r.h, play_h * 0.5, play_bg.fade(alpha));
        if inp.media.is_playing {
            draw_pause_icon(c, play_r.x + play_r.w * 0.5, play_r.y + play_r.h * 0.5, m.s, pal.text_on_accent.fade(alpha));
        } else {
            draw_play_icon(c, play_r.x + play_r.w * 0.5 + 1.0, play_r.y + play_r.h * 0.5, m.s, pal.text_on_accent.fade(alpha));
        }
        hits.push(HitTarget { rect: play_r, action: UiAction::MediaPlayPause });

        let next_en = inp.media.can_next || inp.media.is_fallback;
        let next_a = if next_en { 1.0 } else { 0.34 } * alpha;
        let next_hov = next_en && is_hovered(inp, next_r);
        c.fill_rr(
            next_r.x,
            next_r.y,
            next_r.w,
            next_r.h,
            side_h * 0.45,
            if next_hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(next_a),
        );
        c.stroke_rr(
            next_r.x,
            next_r.y,
            next_r.w,
            next_r.h,
            side_h * 0.45,
            1.0,
            if next_hov { pal.accent_border.with_alpha(0.45 * next_a) } else { pal.border_card.with_alpha(0.65 * next_a) },
        );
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
        let st_r = Rect::new(hero.x + hero.w - pad - 82.0 * m.s, side_y, 82.0 * m.s, side_h);
        c.draw_text(st_txt, &f.ui_10, st_r.x, st_r.y, st_r.w, st_r.h, st_col.fade(alpha), align_right(), None);
        if inp.media.is_pinned {
            hits.push(HitTarget { rect: st_r, action: UiAction::MediaTogglePin });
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

    // Header: crisp sliders icon + title + optional scroll indicator
    draw_mixer_sliders_icon(
        c,
        hero.x + pad + 6.0,
        hero.y + pad - 2.0 + top_h * 0.5,
        m.s * 0.9,
        pal.accent.fade(alpha),
    );
    let title_str = if inp.audio.sessions.len() > vis_rows {
        let s0 = inp.mixer_scroll.min(inp.audio.sessions.len().saturating_sub(vis_rows)) + 1;
        let s1 = (s0 + vis_rows - 1).min(inp.audio.sessions.len());
        format!(
            "PER-APP MIXER  ·  {}–{} of {}  (scroll)",
            s0,
            s1,
            inp.audio.sessions.len()
        )
    } else {
        format!("PER-APP AUDIO MIXER  ·  {}", inp.audio.sessions.len())
    };
    c.draw_text(
        &title_str,
        &f.mono_10,
        hero.x + pad + (18.0 * m.s).round(),
        hero.y + pad - 2.0,
        hero.w * 0.64,
        top_h,
        pal.accent.fade(alpha),
        align_left(),
        None,
    );

    // 1-click return to Now Playing (with perfectly centered vector back-arrow + "Media")
    let back_w = (74.0 * m.s).round();
    let back_r = Rect::new(hero.x + hero.w - pad - back_w, hero.y + pad - 2.0, back_w, top_h);
    let back_hov = is_hovered(inp, back_r);
    let btn_rad = (inp.cfg.card_style.radius() * 0.65).min(top_h * 0.5);
    let back_bg = if back_hov {
        pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.12)
    } else {
        pal.accent
    };
    c.fill_rr(back_r.x, back_r.y, back_r.w, back_r.h, btn_rad, back_bg.fade(alpha));
    let lbl_w = c.measure_text_width("Media", &f.ui_11);
    let grp_w = 11.0 * m.s + 4.0 + lbl_w;
    let grp_x = back_r.x + (back_r.w - grp_w) * 0.5;
    draw_back_arrow_icon(
        c,
        grp_x + 4.5 * m.s,
        back_r.y + back_r.h * 0.5,
        m.s * 0.85,
        pal.text_on_accent.fade(alpha),
    );
    c.draw_text(
        "Media",
        &f.ui_11,
        grp_x + 11.0 * m.s + 4.0,
        back_r.y,
        lbl_w + 4.0,
        back_r.h,
        pal.text_on_accent.fade(alpha),
        align_left(),
        None,
    );
    hits.push(HitTarget {
        rect: back_r,
        action: UiAction::MediaToggleMixer,
    });

    if inp.media.has_session {
        let pp_w = (28.0 * m.s).round();
        let pp_r = Rect::new(back_r.x - pp_w - 6.0, hero.y + pad - 2.0, pp_w, top_h);
        let pp_hov = is_hovered(inp, pp_r);
        c.fill_rr(
            pp_r.x,
            pp_r.y,
            pp_r.w,
            pp_r.h,
            btn_rad,
            if pp_hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
        );
        c.stroke_rr(
            pp_r.x,
            pp_r.y,
            pp_r.w,
            pp_r.h,
            btn_rad,
            1.0,
            if pp_hov {
                pal.accent_border.with_alpha(0.50 * alpha)
            } else {
                pal.border_card.with_alpha(pal.border_card.a * alpha)
            },
        );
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
            "No active audio apps yet — play audio in Brave, Discord, Stremio, or a game.",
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

    let row_gap = (5.0 * m.s).round();
    let actual_rows = inp.audio.sessions.len().min(vis_rows).max(1);
    let max_rh = (36.0 * m.s).round();
    let row_h = ((list_h - row_gap * (actual_rows as f32 - 1.0)) / actual_rows as f32).min(max_rh);
    let total_used = row_h * actual_rows as f32 + row_gap * (actual_rows as f32 - 1.0);
    let start_y = list_y + ((list_h - total_used) * 0.5).max(0.0);

    let start_idx = inp
        .mixer_scroll
        .min(inp.audio.sessions.len().saturating_sub(vis_rows));

    for slot in 0..actual_rows {
        let idx = start_idx + slot;
        let Some(sess) = inp.audio.sessions.get(idx) else {
            break;
        };
        let r = Rect::new(
            hero.x + pad,
            start_y + slot as f32 * (row_h + row_gap),
            hero.w - pad * 2.0,
            row_h,
        );
        let row_r = (m.cr * 0.68).clamp(6.0, 10.0);
        let hov = is_hovered(inp, r);
        let bg = if hov {
            pal.bg_card_hover
        } else {
            pal.bg_pill_inactive
        };
        c.fill_rr(r.x, r.y, r.w, r.h, row_r, bg.with_alpha(bg.a * alpha));
        c.stroke_rr(
            r.x,
            r.y,
            r.w,
            r.h,
            row_r,
            1.0,
            if sess.muted {
                pal.danger.with_alpha(0.32 * alpha)
            } else if hov {
                pal.accent_border.with_alpha(0.38 * alpha)
            } else {
                pal.border_card.with_alpha(0.55 * alpha)
            },
        );

        // REAL NATIVE APP LOGO (48x48 extracted from executable / WASAPI icon path)!
        let plate_sz = (row_h - 6.0).clamp(22.0, 28.0);
        let bx = r.x + 6.0;
        let by = r.y + (r.h - plate_sz) * 0.5;
        let ico_sz = (plate_sz - 4.0).clamp(18.0, 24.0);
        let ix = bx + (plate_sz - ico_sz) * 0.5;
        let iy = by + (plate_sz - ico_sz) * 0.5;

        let plate_bg = if pal.uses_gpu_glass {
            Rgba::hex(0xFFFFFF, 0.08 * alpha)
        } else {
            Rgba::hex(0xFFFFFF, 0.045 * alpha)
        };
        c.fill_rr(bx, by, plate_sz, plate_sz, (7.0 * m.s).min(plate_sz * 0.34), plate_bg);

        let drew_real_icon = if sess.is_system {
            // Crisp modern 5-bar Direct2D audio-waveform glyph (cleaner than legacy Vista AudioSrv CRT icon!)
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
            c.fill_rr(bx, by, plate_sz, plate_sz, 7.0, bcol.with_alpha(0.20 * alpha));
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
            c.fill_circle(bx + plate_sz - 1.5, by + plate_sz - 1.5, 3.6, pal.bg_card.fade(alpha));
            c.fill_circle(bx + plate_sz - 1.5, by + plate_sz - 1.5, 2.4, pal.emerald.fade(alpha));
        }

        // App name
        let name_x = bx + plate_sz + (8.0 * m.s).round();
        let name_w = (r.w * 0.25).clamp(76.0, 130.0);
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
        if sess.muted {
            c.fill_rr(mbtn_r.x, mbtn_r.y, mbtn_r.w, mbtn_r.h, 6.0, pal.danger.with_alpha(0.22 * alpha));
        } else if mbtn_hov {
            c.fill_rr(mbtn_r.x, mbtn_r.y, mbtn_r.w, mbtn_r.h, 6.0, pal.bg_card.fade(alpha));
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
        let tr_h = ((if app_dragging { 5.8 } else { 5.0 }) * m.s).clamp(4.5, 6.8);
        let sl_y = r.y + (r.h - tr_h) * 0.5;

        c.fill_rr(sl_x, sl_y, sl_w, tr_h, tr_h * 0.5, pal.track_bg.fade(alpha));

        // Live per-app peak activity glow inside slider track
        if sess.peak > 0.02 && !sess.muted && !inp.audio.muted {
            let pk_w = (sl_w * sess.peak).clamp(3.0, sl_w);
            c.fill_rr(sl_x, sl_y, pk_w, tr_h, tr_h * 0.5, pal.emerald.with_alpha(0.36 * alpha));
        }

        let frac = if sess.muted { 0.0 } else { sess.volume };
        let scol = if sess.muted { pal.danger } else { pal.accent };
        if frac > 0.005 {
            c.fill_rr(sl_x, sl_y, (sl_w * frac).max(tr_h), tr_h, tr_h * 0.5, scol.fade(alpha));
        }
        let kr = (if sl_hov { 4.9 } else { 4.1 } * m.s).clamp(3.6, 5.8);
        if sl_hov {
            c.fill_circle(sl_x + sl_w * frac, sl_y + tr_h * 0.5, kr + 2.0, scol.with_alpha(0.34 * alpha));
        }
        c.fill_circle(sl_x + sl_w * frac, sl_y + tr_h * 0.5, kr, pal.text_primary.fade(alpha));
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

    let top_h = (25.0 * m.s).round();
    let cnt = inp.shelf_items.len();
    let hdr = format!("FILE SHELF · {} PARKED", cnt);
    c.draw_text(
        &hdr,
        &f.mono_10,
        body.x + 2.0,
        body.y,
        200.0 * m.s,
        top_h,
        pal.text_muted.fade(alpha),
        align_left(),
        None,
    );

    if cnt > 0 {
        let ch_h = (22.0 * m.s).round();
        let clear_w = (50.0 * m.s).round();
        let copy_w = (62.0 * m.s).round();
        let drag_w = (70.0 * m.s).round();
        let clear_r = Rect::new(body.x + body.w - clear_w, body.y + 1.0, clear_w, ch_h);
        let copy_r = Rect::new(clear_r.x - copy_w - 6.0, body.y + 1.0, copy_w, ch_h);
        let drag_r = Rect::new(copy_r.x - drag_w - 6.0, body.y + 1.0, drag_w, ch_h);

        draw_chip(c, inp, f, drag_r, "Drag All", true, true, alpha, hits, UiAction::ShelfDragAll);
        draw_chip(c, inp, f, copy_r, "Copy All", false, false, alpha, hits, UiAction::ShelfCopyAll);
        draw_chip(c, inp, f, clear_r, "Clear", false, false, alpha, hits, UiAction::ShelfClearAll);
    }

    let area = Rect::new(body.x, body.y + top_h + m.gap * 0.75, body.w, body.h - top_h - m.gap * 0.75);
    if inp.shelf_items.is_empty() {
        c.fill_rr(area.x, area.y, area.w, area.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
        c.stroke_rr(
            area.x,
            area.y,
            area.w,
            area.h,
            cr,
            1.0,
            pal.border_card.with_alpha(pal.border_card.a * alpha),
        );
        c.draw_text(
            "Drag any files or folders onto the notch",
            &f.ui_13_semi,
            area.x + 16.0,
            area.y + area.h * 0.5 - 22.0 * m.s,
            area.w - 32.0,
            22.0 * m.s,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        c.draw_text_wrapped(
            "They stay safely parked here while you switch folders or apps — then drag them right back out.",
            &f.ui_11_reg,
            area.x + 24.0,
            area.y + area.h * 0.5 + 2.0,
            area.w - 48.0,
            36.0 * m.s,
            pal.text_muted.fade(alpha),
            align_center(),
            false,
            f.ellipsis_ui_11.as_ref(),
        );
        return;
    }

    let cols = 2usize;
    let rows = 3usize;
    let gap_x = m.gap;
    let gap_y = (7.0 * m.s).round();
    let cell_w = (area.w - gap_x) * 0.5;
    let cell_h = (area.h - gap_y * (rows as f32 - 1.0)) / rows as f32;
    let start = inp.shelf_scroll.min(inp.shelf_items.len().saturating_sub(cols * rows));

    for slot in 0..(cols * rows) {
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
        let bg = if hov { pal.bg_card_hover } else { pal.bg_card };
        c.fill_rr(r.x, r.y, r.w, r.h, (cr * 0.8).max(4.0), bg.with_alpha(bg.a * alpha));
        c.stroke_rr(
            r.x,
            r.y,
            r.w,
            r.h,
            (cr * 0.8).max(4.0),
            1.0,
            if hov {
                pal.accent.with_alpha(0.65 * alpha)
            } else {
                pal.border_card.with_alpha(pal.border_card.a * alpha)
            },
        );

        // Authentic Windows Shell file/folder icon (with styled ext fallback)
        let shelf_ico_key = format!("shelf:{}", item.path);
        let bw = (30.0 * m.s).round().min(r.h - 10.0);
        let bh = bw;
        let ix = r.x + 8.0 * m.s;
        let iy = r.y + (r.h - bh) * 0.5;
        if !c.draw_app_icon(&shelf_ico_key, ix, iy, bw, alpha) {
            let badge_col = match item.ext.as_str() {
                "DIR" => pal.amber,
                "PDF" => pal.danger,
                "PNG" | "JPG" | "JPEG" | "WEBP" => pal.emerald,
                _ => pal.accent,
            };
            c.fill_rr(ix, iy, bw, bh, 6.0, badge_col.with_alpha(0.18 * alpha));
            c.draw_text(
                &item.ext,
                &f.mono_10,
                ix,
                iy,
                bw,
                bh,
                badge_col.fade(alpha),
                align_center(),
                None,
            );
        }

        let tx = ix + bw + 8.0 * m.s;
        let tw = (r.x + r.w - tx - 26.0 * m.s).max(30.0);
        let mid = r.y + r.h * 0.5;
        c.draw_text(
            &item.name,
            &f.ui_12,
            tx,
            mid - 18.0 * m.s,
            tw,
            18.0 * m.s,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_12.as_ref(),
        );
        let sub = if hov {
            "Hold & drag out ↗".to_string()
        } else {
            item.formatted_size()
        };
        c.draw_text(
            &sub,
            &f.mono_10,
            tx,
            mid + 1.0,
            tw,
            15.0 * m.s,
            if hov { pal.accent } else { pal.text_muted }.fade(alpha),
            align_left(),
            None,
        );

        let rm_r = Rect::new(r.x + r.w - 24.0 * m.s, r.y + (r.h - 20.0 * m.s) * 0.5, 18.0 * m.s, 20.0 * m.s);
        let rm_col = if is_hovered(inp, rm_r) {
            pal.danger
        } else {
            pal.text_muted
        };
        c.draw_text(
            "×",
            &f.ui_13_semi,
            rm_r.x,
            rm_r.y,
            rm_r.w,
            rm_r.h,
            rm_col.fade(alpha),
            align_center(),
            None,
        );

        hits.push(HitTarget { rect: rm_r, action: UiAction::ShelfItemRemove(idx) });
        hits.push(HitTarget {
            rect: Rect::new(r.x, r.y, r.w - 26.0 * m.s, r.h),
            action: UiAction::ShelfItemDrag(idx),
        });
    }
}

// =============================================================================
// TAB 3: FOCUS STUDIO (Interactive Chronograph Wheel + Focus/Break + 7-Day Insights)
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
    let pal = inp.pal;
    let cr = m.cr;
    let pad = (10.0 * m.s).round();
    let left_w = (body.w * 0.46 - m.gap * 0.5).round();
    let right_x = body.x + left_w + m.gap;
    let right_w = body.w - left_w - m.gap;

    let is_break = inp.focus.is_break();
    let wheel_col = if inp.focus.finished || is_break {
        pal.amber
    } else {
        pal.accent
    };
    let can_dial = !inp.focus.running && !inp.focus.has_elapsed() && !inp.focus.finished;

    // LEFT CARD: Chronograph Wheel & Controls
    c.fill_rr(body.x, body.y, left_w, body.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(
        body.x,
        body.y,
        left_w,
        body.h,
        cr,
        1.0,
        if inp.focus.running {
            wheel_col.with_alpha(0.50 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        },
    );

    // Top row: Category tag selector (left) + Focus/Break mode switch (right)
    let top_h = (21.0 * m.s).round();
    let top_y = body.y + pad - 1.0;
    let mode_w = (58.0 * m.s).round();
    let mode_r = Rect::new(body.x + left_w - pad - mode_w, top_y, mode_w, top_h);
    let tag_w = (mode_r.x - (body.x + pad) - 6.0).max(74.0);
    let tag_r = Rect::new(body.x + pad, top_y, tag_w, top_h);

    // Custom sleek category pill with colored dot + chevron
    let tag_hov = !is_break && is_hovered(inp, tag_r);
    let pill_rad = (cr * 0.65).min(top_h * 0.5);
    c.fill_rr(
        tag_r.x,
        tag_r.y,
        tag_r.w,
        tag_r.h,
        pill_rad,
        if tag_hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
    );
    c.stroke_rr(
        tag_r.x,
        tag_r.y,
        tag_r.w,
        tag_r.h,
        pill_rad,
        1.0,
        if tag_hov {
            pal.accent_border.with_alpha(0.48 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        },
    );
    c.fill_circle(
        tag_r.x + 9.0 * m.s,
        tag_r.y + tag_r.h * 0.5,
        2.6 * m.s,
        wheel_col.fade(alpha),
    );
    let tag_label = if is_break {
        "Short Break"
    } else {
        inp.focus.current_tag()
    };
    c.draw_text(
        tag_label,
        &f.ui_11,
        tag_r.x + 15.5 * m.s,
        tag_r.y,
        tag_r.w - (if is_break { 20.0 } else { 28.0 }) * m.s,
        tag_r.h,
        if tag_hov { pal.text_primary } else { pal.text_secondary }.fade(alpha),
        align_left(),
        f.ellipsis_ui_11.as_ref(),
    );
    if !is_break {
        // Subtle right chevron hinting click-to-cycle
        let chx = tag_r.x + tag_r.w - 9.0 * m.s;
        let chy = tag_r.y + tag_r.h * 0.5;
        let chs = 2.6 * m.s;
        let ch_col = if tag_hov { pal.text_primary } else { pal.text_muted }.fade(alpha);
        c.draw_line(chx - chs * 0.5, chy - chs, chx + chs * 0.5, chy, 1.2 * m.s, ch_col);
        c.draw_line(chx + chs * 0.5, chy, chx - chs * 0.5, chy + chs, 1.2 * m.s, ch_col);
        hits.push(HitTarget {
            rect: tag_r,
            action: UiAction::FocusCycleTag,
        });
    }

    // Focus / Break mode switch pill
    let mode_lbl = if is_break { "Focus" } else { "Break" };
    draw_chip(
        c,
        inp,
        f,
        mode_r,
        mode_lbl,
        is_break,
        false,
        alpha,
        hits,
        UiAction::FocusToggleMode,
    );

    // Bottom rows geometry
    let act_h = (25.0 * m.s).round();
    let preset_h = (20.0 * m.s).round();
    let by = body.y + body.h - pad - act_h;
    let py = by - preset_h - (5.0 * m.s).round();

    // Precision Chronograph Wheel geometry
    let ring_space_top = top_y + top_h + (4.0 * m.s).round();
    let ring_space_h = (py - ring_space_top - (4.0 * m.s).round()).max(66.0);
    let step_btn_sz = (20.0 * m.s).round();
    let max_r_by_h = ring_space_h * 0.425;
    let max_r_by_w = (left_w - pad * 2.0 - step_btn_sz * 2.0 - 22.0 * m.s) * 0.5;
    let ring_r = max_r_by_h.min(max_r_by_w).clamp(30.0, 58.0);
    let cx = (body.x + left_w * 0.5).round();
    let cy = (ring_space_top + ring_space_h * 0.5).round();

    let wheel_hit = Rect::new(
        cx - ring_r - 8.0 * m.s,
        cy - ring_r - 8.0 * m.s,
        (ring_r + 8.0 * m.s) * 2.0,
        (ring_r + 8.0 * m.s) * 2.0,
    );
    let wheel_hov = can_dial && (is_hovered(inp, wheel_hit) || inp.dragging_focus_wheel);
    let frac = inp.focus.wheel_fraction();

    // 1. Subtle 24-tick radial chronograph bezel
    let tick_count = 24usize;
    for i in 0..tick_count {
        let tf = i as f32 / tick_count as f32;
        let ang = -std::f32::consts::FRAC_PI_2 + tf * std::f32::consts::TAU;
        let is_cardinal = i % 6 == 0;
        let r0 = ring_r + 3.8 * m.s;
        let r1 = ring_r + (if is_cardinal { 7.0 } else { 5.4 }) * m.s;
        let lit = tf <= frac + 0.005;
        let tcol = if lit {
            wheel_col.with_alpha((if is_cardinal { 0.72 } else { 0.42 }) * alpha)
        } else {
            pal.text_muted.with_alpha((if is_cardinal { 0.34 } else { 0.18 }) * alpha)
        };
        c.draw_line(
            cx + r0 * ang.cos(),
            cy + r0 * ang.sin(),
            cx + r1 * ang.cos(),
            cy + r1 * ang.sin(),
            (if is_cardinal { 1.35 } else { 0.95 }) * m.s,
            tcol,
        );
    }

    // 2. Recessed inner watch-face disc + hairline inner ring
    c.fill_circle(
        cx,
        cy,
        (ring_r - 2.2 * m.s).max(16.0),
        pal.bg_shell.with_alpha(0.72 * alpha),
    );
    c.stroke_circle(
        cx,
        cy,
        (ring_r - 5.4 * m.s).max(14.0),
        0.85,
        pal.border_card.with_alpha(0.42 * alpha),
    );

    // 3. Base track + soft ambient glow halo + razor-sharp 96-segment active arc
    let track_w = (4.4 * m.s).clamp(3.6, 5.6);
    c.stroke_circle(cx, cy, ring_r, track_w, pal.track_bg.fade(alpha));
    let halo_alpha = if inp.focus.running || wheel_hov { 0.22 } else { 0.13 };
    c.draw_arc_progress(
        cx,
        cy,
        ring_r,
        frac,
        track_w * 2.15,
        wheel_col.with_alpha(halo_alpha * alpha),
    );
    c.draw_arc_progress(
        cx,
        cy,
        ring_r,
        frac,
        track_w,
        wheel_col.fade(alpha),
    );

    // 4. Glowing specular orb at arc head (enlarges smoothly on hover/drag!)
    if frac > 0.01 {
        let tip_ang = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU;
        let tx = cx + ring_r * tip_ang.cos();
        let ty = cy + ring_r * tip_ang.sin();
        let orb_r = if inp.dragging_focus_wheel {
            5.0 * m.s
        } else if wheel_hov {
            4.3 * m.s
        } else {
            3.4 * m.s
        };
        c.fill_circle(tx, ty, orb_r + 2.6 * m.s, wheel_col.with_alpha(0.28 * alpha));
        c.fill_circle(tx, ty, orb_r, wheel_col.fade(alpha));
        c.fill_circle(
            tx,
            ty,
            (orb_r * 0.44).max(1.4),
            Rgba::hex(0xFFFFFF, 0.92 * alpha),
        );
    }

    // 5. Refined Center Typography (auto-sized for MM:SS vs H:MM:SS + crisp status sub-label)
    let time_str = inp.focus.formatted();
    let time_fmt = if time_str.len() > 5 {
        &f.ui_14_bold
    } else {
        &f.mono_22_bold
    };
    let inner_w = (ring_r * 1.72).max(48.0);
    c.draw_text(
        &time_str,
        time_fmt,
        cx - inner_w * 0.5,
        cy - 15.5 * m.s,
        inner_w,
        24.0 * m.s,
        pal.text_primary.fade(alpha),
        align_center(),
        None,
    );

    let (status_txt, status_col) = if inp.focus.finished {
        ("COMPLETE".to_string(), pal.amber)
    } else if inp.focus.running {
        (
            if is_break { "BREAK" } else { "FOCUSING" }.to_string(),
            wheel_col,
        )
    } else if inp.focus.has_elapsed() {
        ("PAUSED".to_string(), pal.text_secondary)
    } else if inp.dragging_focus_wheel || wheel_hov {
        ("DRAG DIAL".to_string(), wheel_col)
    } else {
        (format!("{} MIN", inp.focus.duration_mins()), pal.text_muted)
    };
    c.draw_text(
        &status_txt,
        &f.ui_10,
        cx - inner_w * 0.5,
        cy + 7.5 * m.s,
        inner_w,
        14.0 * m.s,
        status_col.fade(alpha),
        align_center(),
        None,
    );

    if can_dial {
        // Symmetrical flanking circular − / + stepper buttons (pushed before wheel_hit so they always win clicks)
        let minus_r = Rect::new(body.x + pad, cy - step_btn_sz * 0.5, step_btn_sz, step_btn_sz);
        let plus_r = Rect::new(
            body.x + left_w - pad - step_btn_sz,
            cy - step_btn_sz * 0.5,
            step_btn_sz,
            step_btn_sz,
        );
        for (btn_r, sym, delta) in [(minus_r, "−", -1i32), (plus_r, "+", 1i32)] {
            let bhov = is_hovered(inp, btn_r);
            let br = btn_r.h * 0.5;
            c.fill_rr(
                btn_r.x,
                btn_r.y,
                btn_r.w,
                btn_r.h,
                br,
                if bhov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
            );
            c.stroke_rr(
                btn_r.x,
                btn_r.y,
                btn_r.w,
                btn_r.h,
                br,
                1.0,
                if bhov {
                    pal.accent_border.with_alpha(0.50 * alpha)
                } else {
                    pal.border_card.with_alpha(pal.border_card.a * alpha)
                },
            );
            c.draw_text(
                sym,
                &f.ui_12,
                btn_r.x,
                btn_r.y - 0.5,
                btn_r.w,
                btn_r.h,
                if bhov { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                align_center(),
                None,
            );
            hits.push(HitTarget {
                rect: btn_r,
                action: UiAction::FocusAdjust(delta),
            });
        }

        hits.push(HitTarget {
            rect: wheel_hit,
            action: UiAction::FocusWheelDrag,
        });
    }

    // Presets Row (Focus: 25/45/60/90m | Break: 5/10/15/20m)
    let presets = inp.focus.presets();
    let pw = (left_w - pad * 2.0 - 12.0) / 4.0;
    for (i, &mins) in presets.iter().enumerate() {
        let r = Rect::new(body.x + pad + i as f32 * (pw + 4.0), py, pw, preset_h);
        let active = !inp.focus.running && !inp.focus.has_elapsed() && inp.focus.duration_secs == mins * 60;
        draw_chip(
            c,
            inp,
            f,
            r,
            &format!("{}m", mins),
            active,
            true,
            alpha,
            hits,
            UiAction::FocusPreset(mins),
        );
    }

    // Contextual Bottom Action Row
    let row_w = left_w - pad * 2.0;
    if inp.focus.finished {
        let pri_w = (row_w - 5.0) * 0.58;
        let sec_w = row_w - 5.0 - pri_w;
        let pri_r = Rect::new(body.x + pad, by, pri_w, act_h);
        let sec_r = Rect::new(pri_r.x + pri_w + 5.0, by, sec_w, act_h);
        if is_break {
            draw_chip(c, inp, f, pri_r, "Start Focus", true, true, alpha, hits, UiAction::FocusStartFresh);
            draw_chip(c, inp, f, sec_r, "Reset", false, false, alpha, hits, UiAction::FocusReset);
        } else {
            draw_chip(c, inp, f, pri_r, "5m Break", true, true, alpha, hits, UiAction::FocusStartBreak);
            draw_chip(c, inp, f, sec_r, "Restart", false, false, alpha, hits, UiAction::FocusToggle);
        }
    } else if !inp.focus.running && !inp.focus.has_elapsed() {
        let start_r = Rect::new(body.x + pad, by, row_w, act_h);
        let lbl = if is_break { "Start Break" } else { "Start Focus" };
        draw_chip(c, inp, f, start_r, lbl, true, true, alpha, hits, UiAction::FocusToggle);
    } else if is_break {
        let pri_w = (row_w - 5.0) * 0.56;
        let sec_w = row_w - 5.0 - pri_w;
        let pri_r = Rect::new(body.x + pad, by, pri_w, act_h);
        let rst_r = Rect::new(pri_r.x + pri_w + 5.0, by, sec_w, act_h);
        let lbl = if inp.focus.running { "Pause" } else { "Resume" };
        draw_chip(c, inp, f, pri_r, lbl, true, true, alpha, hits, UiAction::FocusToggle);
        draw_chip(c, inp, f, rst_r, "Reset", false, false, alpha, hits, UiAction::FocusReset);
    } else {
        let start_w = row_w * 0.46;
        let rem_w = row_w - start_w - 8.0;
        let half_rem = rem_w * 0.5;
        let start_r = Rect::new(body.x + pad, by, start_w, act_h);
        let log_r = Rect::new(start_r.x + start_w + 4.0, by, half_rem, act_h);
        let rst_r = Rect::new(log_r.x + half_rem + 4.0, by, half_rem, act_h);
        let lbl = if inp.focus.running { "Pause" } else { "Resume" };
        draw_chip(c, inp, f, start_r, lbl, true, true, alpha, hits, UiAction::FocusToggle);
        draw_chip(
            c,
            inp,
            f,
            log_r,
            "Save",
            false,
            false,
            if inp.focus.can_log_early() { alpha } else { alpha * 0.55 },
            hits,
            UiAction::FocusLogEarly,
        );
        draw_chip(c, inp, f, rst_r, "Reset", false, false, alpha, hits, UiAction::FocusReset);
    }

    // =========================================================================
    // RIGHT CARD: Focus Activity Summary + Interactive 7-Day Activity Chart
    // =========================================================================
    c.fill_rr(right_x, body.y, right_w, body.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(right_x, body.y, right_w, body.h, cr, 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));

    let today = inp.focus.today_summary();
    let yest = inp.focus.yesterday_summary();
    let streak = inp.focus.streak_days();
    let days = inp.focus.last_7_days();
    let week_total: u32 = days.iter().map(|(_, _, mins)| *mins).sum();

    let hdr_h = (16.0 * m.s).round();
    c.draw_text(
        "FOCUS ACTIVITY",
        &f.ui_10,
        right_x + pad,
        body.y + pad - 1.0,
        120.0 * m.s,
        hdr_h,
        pal.text_muted.fade(alpha),
        align_left(),
        None,
    );

    if streak > 0 {
        let st_txt = format!("{}d streak", streak);
        let st_w = c.measure_text_width(&st_txt, &f.mono_10);
        let badge_x = right_x + right_w - pad - st_w;
        c.fill_circle(
            badge_x - 7.0 * m.s,
            body.y + pad - 1.0 + hdr_h * 0.5,
            2.6 * m.s,
            pal.accent.fade(alpha),
        );
        c.draw_text(
            &st_txt,
            &f.mono_10,
            badge_x - 2.0,
            body.y + pad - 1.0,
            st_w + 4.0,
            hdr_h,
            pal.accent.fade(alpha),
            align_right(),
            None,
        );
    } else {
        let st_txt = if week_total > 0 {
            format!("7d · {}", FocusEngine::format_minutes_human(week_total))
        } else {
            "Saved locally".to_string()
        };
        c.draw_text(
            &st_txt,
            &f.mono_10,
            right_x + right_w - pad - 110.0 * m.s,
            body.y + pad - 1.0,
            110.0 * m.s,
            hdr_h,
            pal.text_muted.fade(alpha),
            align_right(),
            None,
        );
    }

    let inner_y = body.y + pad + hdr_h + (5.0 * m.s).round();
    let inner_h = (body.y + body.h - inner_y - pad).max(96.0);
    let box_gap = (6.0 * m.s).round();
    let box_h = (inner_h * 0.275).clamp(36.0, 54.0);
    let sub_r = (cr * 0.65).max(5.0);
    let card_pad = (9.0 * m.s).round();

    // TODAY CARD
    let today_box = Rect::new(right_x + pad, inner_y, right_w - pad * 2.0, box_h);
    c.fill_rr(today_box.x, today_box.y, today_box.w, today_box.h, sub_r, pal.bg_pill_inactive.fade(alpha));
    c.stroke_rr(
        today_box.x,
        today_box.y,
        today_box.w,
        today_box.h,
        sub_r,
        1.0,
        if today.total_mins > 0 {
            pal.accent_border.with_alpha(0.32 * alpha)
        } else {
            pal.border_card.with_alpha(0.55 * alpha)
        },
    );
    if today.total_mins > 0 {
        c.fill_rr(
            today_box.x + 1.5,
            today_box.y + 6.0 * m.s,
            2.5 * m.s,
            (today_box.h - 12.0 * m.s).max(10.0),
            1.25,
            pal.accent.fade(alpha),
        );
    }
    let today_val = FocusEngine::format_minutes_human(today.total_mins);
    c.draw_text(
        "TODAY",
        &f.ui_10,
        today_box.x + card_pad,
        today_box.y + box_h * 0.11,
        80.0 * m.s,
        box_h * 0.34,
        pal.accent.fade(alpha),
        align_left(),
        None,
    );
    c.draw_text(
        &today_val,
        &f.mono_11_semi,
        today_box.x + today_box.w - card_pad - 72.0 * m.s,
        today_box.y + box_h * 0.09,
        72.0 * m.s,
        box_h * 0.38,
        if today.total_mins > 0 { pal.text_primary } else { pal.text_muted }.fade(alpha),
        align_right(),
        None,
    );
    c.draw_text(
        &FocusEngine::format_day_detail(&today, true),
        &f.ui_11_reg,
        today_box.x + card_pad,
        today_box.y + box_h * 0.46,
        today_box.w - card_pad * 2.0,
        box_h * 0.46,
        if today.sessions.is_empty() { pal.text_muted } else { pal.text_secondary }.fade(alpha),
        align_left(),
        f.ellipsis_ui_11.as_ref(),
    );

    // YESTERDAY CARD
    let yest_box = Rect::new(right_x + pad, today_box.y + box_h + box_gap, right_w - pad * 2.0, box_h);
    c.fill_rr(yest_box.x, yest_box.y, yest_box.w, yest_box.h, sub_r, pal.bg_pill_inactive.fade(alpha));
    c.stroke_rr(
        yest_box.x,
        yest_box.y,
        yest_box.w,
        yest_box.h,
        sub_r,
        1.0,
        pal.border_card.with_alpha(0.55 * alpha),
    );
    let yest_val = if yest.total_mins > 0 {
        FocusEngine::format_minutes_human(yest.total_mins)
    } else {
        "—".to_string()
    };
    c.draw_text(
        "YESTERDAY",
        &f.ui_10,
        yest_box.x + card_pad,
        yest_box.y + box_h * 0.11,
        96.0 * m.s,
        box_h * 0.34,
        pal.text_secondary.fade(alpha),
        align_left(),
        None,
    );
    c.draw_text(
        &yest_val,
        &f.mono_11_semi,
        yest_box.x + yest_box.w - card_pad - 72.0 * m.s,
        yest_box.y + box_h * 0.09,
        72.0 * m.s,
        box_h * 0.38,
        if yest.total_mins > 0 { pal.text_primary } else { pal.text_muted }.fade(alpha),
        align_right(),
        None,
    );
    c.draw_text(
        &FocusEngine::format_day_detail(&yest, false),
        &f.ui_11_reg,
        yest_box.x + card_pad,
        yest_box.y + box_h * 0.46,
        yest_box.w - card_pad * 2.0,
        box_h * 0.46,
        if yest.sessions.is_empty() { pal.text_muted } else { pal.text_secondary }.fade(alpha),
        align_left(),
        f.ellipsis_ui_11.as_ref(),
    );

    // 7-DAY BAR CHART WITH LIVE HOVER READOUT
    let chart_hdr_y = yest_box.y + box_h + box_gap + 1.0;
    let chart_hdr_h = (13.0 * m.s).round();
    let bars_y = chart_hdr_y + chart_hdr_h + 3.0;
    let bars_total_h = (body.y + body.h - bars_y - pad + 2.0).max(28.0);
    let lbl_h = (14.0 * m.s).round();
    let bar_max_h = (bars_total_h - lbl_h - 2.0).max(12.0);
    let max_m = days.iter().map(|(_, _, mins)| *mins).max().unwrap_or(45).max(45) as f32;
    let col_w = (right_w - pad * 2.0) / 7.0;

    // Detect hovered bar first so micro-header displays exact hovered day stats
    let mut hovered_day: Option<usize> = None;
    for i in 0..7 {
        let bx = right_x + pad + i as f32 * col_w;
        let col_r = Rect::new(bx, bars_y, col_w, bars_total_h);
        if is_hovered(inp, col_r) {
            hovered_day = Some(i);
        }
    }

    c.draw_text(
        "LAST 7 DAYS",
        &f.ui_10,
        right_x + pad,
        chart_hdr_y,
        96.0 * m.s,
        chart_hdr_h,
        pal.text_muted.fade(alpha),
        align_left(),
        None,
    );
    let (chart_stat, chart_stat_col) = if let Some(hi) = hovered_day {
        let (_, ref short_day, mins) = days[hi];
        let day_lbl = if hi == 6 { "Today" } else { short_day.as_str() };
        (
            format!("{} · {}", day_lbl, FocusEngine::format_minutes_human(mins)),
            pal.accent,
        )
    } else {
        (
            format!("{} total", FocusEngine::format_minutes_human(week_total)),
            pal.text_muted,
        )
    };
    c.draw_text(
        &chart_stat,
        &f.mono_10,
        right_x + right_w - pad - 115.0 * m.s,
        chart_hdr_y,
        115.0 * m.s,
        chart_hdr_h,
        chart_stat_col.fade(alpha),
        align_right(),
        None,
    );

    for (i, (lbl, _, mins)) in days.iter().enumerate() {
        let bx = right_x + pad + i as f32 * col_w;
        let col_r = Rect::new(bx, bars_y, col_w, bars_total_h);
        let is_hov = hovered_day == Some(i);
        let bar_w = (col_w * 0.44).clamp(6.0, 14.0);
        let bar_x = bx + (col_w - bar_w) * 0.5;
        let bar_rad = (bar_w * 0.45).min(4.0);

        // Architectural background slot behind every bar
        c.fill_rr(
            bar_x,
            bars_y,
            bar_w,
            bar_max_h,
            bar_rad,
            pal.track_bg.with_alpha((if is_hov { 0.65 } else { 0.34 }) * alpha),
        );

        let frac_bar = (*mins as f32 / max_m).clamp(0.0, 1.0);
        let bh = if *mins > 0 {
            (frac_bar * bar_max_h).max(4.5)
        } else {
            3.0
        };
        let by_bar = bars_y + (bar_max_h - bh);
        let col = if is_hov {
            pal.accent
        } else if i == 6 {
            if *mins > 0 { pal.accent } else { pal.accent.with_alpha(0.45) }
        } else if *mins > 0 {
            pal.accent.with_alpha(0.58)
        } else {
            pal.track_bg.with_alpha(0.65)
        };
        c.fill_rr(bar_x, by_bar, bar_w, bh, bar_rad, col.fade(alpha));

        c.draw_text(
            lbl,
            &f.mono_10,
            bx,
            bars_y + bar_max_h + 2.0,
            col_w,
            lbl_h,
            if is_hov {
                pal.accent
            } else if i == 6 {
                pal.text_primary
            } else {
                pal.text_muted
            }
            .fade(alpha),
            align_center(),
            None,
        );

        hits.push(HitTarget {
            rect: col_r,
            action: UiAction::FocusDayBar(i as u8),
        });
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
        if lum < 56 {
            let halo_pad = (size * 0.10).clamp(1.5, 4.0);
            c.fill_circle(
                x + size * 0.5,
                y + size * 0.5,
                size * 0.5 + halo_pad,
                Rgba::hex(0xFFFFFF, 0.14 * alpha),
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
    let pal = inp.pal;
    let cr = m.cr;

    if inp.sport_picker_open {
        draw_sport_team_picker(c, inp, f, m, body, alpha, hits);
        return;
    }

    let top_h = (25.0 * m.s).round();
    let hdr_logo_sz = (21.0 * m.s).round();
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

    let ref_w = (26.0 * m.s).round();
    let sw_w = (82.0 * m.s).round();
    let ch_h = (22.0 * m.s).round();
    let ref_r = Rect::new(body.x + body.w - ref_w, body.y + (top_h - ch_h) * 0.5, ref_w, ch_h);
    let sw_r = Rect::new(ref_r.x - sw_w - 6.0, body.y + (top_h - ch_h) * 0.5, sw_w, ch_h);

    let form_cnt = inp.sport.recent.len().min(5);
    let form_dot = (14.0 * m.s).round();
    let form_gap = 2.5;
    let form_w = if form_cnt > 0 {
        form_cnt as f32 * (form_dot + form_gap) + 6.0
    } else {
        0.0
    };
    if form_cnt > 0 {
        let fx0 = sw_r.x - form_w - 2.0;
        let fy = body.y + (top_h - form_dot) * 0.5;
        for (i, rec) in inp.sport.recent.iter().take(5).rev().enumerate() {
            let fc = match rec.favorite_result {
                'W' => pal.emerald,
                'D' => pal.amber,
                'L' => pal.danger,
                _ => pal.text_muted,
            };
            let fx = fx0 + i as f32 * (form_dot + form_gap);
            c.fill_rr(fx, fy, form_dot, form_dot, 3.5, fc.with_alpha(0.22 * alpha));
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
        (sw_r.x - form_w - tx - 8.0).max(70.0),
        top_h,
        pal.text_primary.fade(alpha),
        align_left(),
        f.ellipsis_ui_13.as_ref(),
    );

    draw_chip(c, inp, f, sw_r, "Change Team", false, false, alpha, hits, UiAction::SportOpenPicker);

    let ref_hov = is_hovered(inp, ref_r);
    let ref_rad = (inp.cfg.card_style.radius() * 0.65).min(ref_r.h * 0.5);
    c.fill_rr(
        ref_r.x,
        ref_r.y,
        ref_r.w,
        ref_r.h,
        ref_rad,
        if ref_hov { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
    );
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
    draw_refresh_icon(
        c,
        ref_r.x + ref_r.w * 0.5,
        ref_r.y + ref_r.h * 0.5,
        m.s * 0.9,
        if ref_hov { pal.accent } else { pal.text_secondary }.fade(alpha),
    );
    hits.push(HitTarget {
        rect: ref_r,
        action: UiAction::SportRefresh,
    });

    let rem_h = (body.h - top_h - m.gap * 2.0).max(120.0);
    let hero_y = body.y + top_h + m.gap * 0.85;
    let hero_h = (rem_h * 0.55).round();
    c.fill_rr(body.x, hero_y, body.w, hero_h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(
        body.x,
        hero_y,
        body.w,
        hero_h,
        cr,
        1.0,
        if inp.sport.live_match.is_some() {
            pal.emerald.with_alpha(0.75 * alpha)
        } else if pal.is_chromatic_accent {
            pal.accent_border.with_alpha(0.45 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        },
    );

    let pad = (11.0 * m.s).round();
    let hero_crest = (hero_h * 0.44).clamp(32.0, 52.0).round();

    if let Some(ref live) = inp.sport.live_match {
        let clk_tag = live.live_clock_badge();
        let dot_col = if clk_tag == "HT" { pal.amber } else { pal.emerald };
        c.fill_circle(body.x + pad + 4.0, hero_y + pad + 2.0, 3.6, dot_col.fade(alpha));
        let badge = format!("LIVE {}  ·  {}", clk_tag, live.league.to_uppercase());
        c.draw_tracked_label(
            &badge,
            &f.mono_10,
            body.x + pad + 13.0,
            hero_y + pad - 5.0,
            body.w - pad * 2.0 - 16.0,
            15.0 * m.s,
            dot_col.fade(alpha),
            align_left(),
            0.4,
            None,
        );

        let mid_y = hero_y + hero_h * 0.52;
        let ctr_w = (body.w * 0.28).clamp(96.0, 146.0);
        let ctr_x = body.x + (body.w - ctr_w) * 0.5;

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
        let home_nw = (ctr_x - home_nx - 6.0).max(40.0);
        c.draw_text(
            &live.home_name,
            &f.ui_13_semi,
            home_nx,
            mid_y - 11.0 * m.s,
            home_nw,
            22.0 * m.s,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_13.as_ref(),
        );

        let score_str = format!("{} — {}", live.home_score, live.away_score);
        c.draw_text(
            &score_str,
            &f.mono_22_bold,
            ctr_x,
            mid_y - 15.0 * m.s,
            ctr_w,
            28.0 * m.s,
            pal.text_primary.fade(alpha),
            align_center(),
            None,
        );
        if !live.shootout_note.is_empty() {
            c.draw_text(
                &live.shootout_note,
                &f.mono_10,
                ctr_x,
                mid_y + 12.0 * m.s,
                ctr_w,
                13.0 * m.s,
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
        let away_nx = ctr_x + ctr_w + 6.0;
        let away_nw = (away_cx - away_nx - 10.0).max(40.0);
        c.draw_text(
            &live.away_name,
            &f.ui_13_semi,
            away_nx,
            mid_y - 11.0 * m.s,
            away_nw,
            22.0 * m.s,
            pal.text_primary.fade(alpha),
            align_right(),
            f.ellipsis_ui_13.as_ref(),
        );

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
            0.4,
            f.ellipsis_mono_10.as_ref(),
        );
        let cd = next_m.countdown_label();
        c.draw_text(
            &cd,
            &f.mono_11_semi,
            body.x + body.w - pad - 116.0 * m.s,
            hero_y + 6.0 * m.s,
            116.0 * m.s,
            15.0 * m.s,
            pal.accent.fade(alpha),
            align_right(),
            None,
        );

        let mid_y = hero_y + hero_h * 0.51;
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
        let ctr_w = (body.w * 0.30).clamp(118.0, 174.0);
        let ctr_x = body.x + (body.w - ctr_w) * 0.5;
        let left_name_x = body.x + pad + hero_crest + 10.0;
        let left_name_w = (ctr_x - left_name_x - 6.0).max(42.0);
        c.draw_text(
            &next_m.home_name,
            &f.ui_13_semi,
            left_name_x,
            mid_y - 11.0 * m.s,
            left_name_w,
            22.0 * m.s,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_13.as_ref(),
        );

        let vs_w = (32.0 * m.s).round();
        let vs_h = (16.0 * m.s).round();
        c.fill_rr(
            ctr_x + (ctr_w - vs_w) * 0.5,
            mid_y - vs_h - 1.0,
            vs_w,
            vs_h,
            vs_h * 0.5,
            pal.accent_soft.fade(alpha),
        );
        c.draw_text(
            "VS",
            &f.mono_10,
            ctr_x + (ctr_w - vs_w) * 0.5,
            mid_y - vs_h - 1.0,
            vs_w,
            vs_h,
            pal.accent.fade(alpha),
            align_center(),
            None,
        );
        c.draw_text(
            &next_m.local_kickoff_label(inp.cfg.use_24h_clock),
            &f.mono_10,
            ctr_x,
            mid_y + 2.0,
            ctr_w,
            15.0 * m.s,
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
        let right_name_x = ctr_x + ctr_w + 6.0;
        let right_name_w = (away_crest_x - right_name_x - 10.0).max(42.0);
        c.draw_text(
            &next_m.away_name,
            &f.ui_13_semi,
            right_name_x,
            mid_y - 11.0 * m.s,
            right_name_w,
            22.0 * m.s,
            pal.text_primary.fade(alpha),
            align_right(),
            f.ellipsis_ui_13.as_ref(),
        );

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
            format!("Fetching {} fixtures...", inp.sport.team_name)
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
    let bot_h = (body.y + body.h - bot_y).max(58.0);
    let left_w = body.w * 0.54 - m.gap * 0.5;
    let right_x = body.x + left_w + m.gap;
    let right_w = body.w - left_w - m.gap;

    c.fill_rr(body.x, bot_y, left_w, bot_h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(body.x, bot_y, left_w, bot_h, cr, 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));
    c.draw_tracked_label("UPCOMING", &f.mono_10, body.x + pad, bot_y + 5.0 * m.s, 100.0, 14.0 * m.s, pal.text_muted.fade(alpha), align_left(), 0.45, None);

    let skip_first = if inp.sport.live_match.is_none() { 1 } else { 0 };
    let mini_sz = (15.0 * m.s).clamp(14.0, 18.0).round();
    let row_area_y = bot_y + 20.0 * m.s;
    let row_area_h = (bot_h - 24.0 * m.s).max(32.0);
    let row_step = row_area_h * 0.5;
    for (row_i, mt) in inp.sport.upcoming.iter().skip(skip_first).take(2).enumerate() {
        let ry = row_area_y + row_i as f32 * row_step;
        let ly = ry + (row_step - mini_sz) * 0.5;
        let mut cx_u = body.x + pad;
        let uh = sport_logo_key(&inp.sport.league_slug, &mt.home_id);
        let ua = sport_logo_key(&inp.sport.league_slug, &mt.away_id);
        draw_club_crest_or_badge(c, pal, f, &uh, &mt.home_abbr, mt.home_color, cx_u, ly, mini_sz, alpha);
        cx_u += mini_sz + 5.0;
        let abbr_w = (28.0 * m.s).round();
        c.draw_text(&mt.home_abbr, &f.mono_10, cx_u, ry, abbr_w, row_step, pal.text_primary.fade(alpha), align_left(), None);
        cx_u += abbr_w + 1.0;
        c.draw_text("v", &f.ui_10, cx_u, ry, 10.0, row_step, pal.text_muted.fade(alpha), align_center(), None);
        cx_u += 12.0;
        draw_club_crest_or_badge(c, pal, f, &ua, &mt.away_abbr, mt.away_color, cx_u, ly, mini_sz, alpha);
        cx_u += mini_sz + 5.0;
        c.draw_text(&mt.away_abbr, &f.mono_10, cx_u, ry, abbr_w, row_step, pal.text_primary.fade(alpha), align_left(), None);
        let dt_x = cx_u + abbr_w + 4.0;
        let dt_w = (body.x + left_w - pad - dt_x).max(40.0);
        let date_and_comp = format!("{} · {}", mt.league, mt.short_local_date(inp.cfg.use_24h_clock));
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

    c.fill_rr(right_x, bot_y, right_w, bot_h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(right_x, bot_y, right_w, bot_h, cr, 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));
    let last_hdr = inp
        .sport
        .recent
        .first()
        .map(|l| format!("LAST · {} ({})", l.league.to_uppercase(), l.post_status_tag()))
        .unwrap_or_else(|| "LAST RESULT".to_string());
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

    if let Some(last) = inp.sport.recent.first() {
        let rc = match last.favorite_result {
            'W' => pal.emerald,
            'D' => pal.amber,
            'L' => pal.danger,
            _ => pal.text_secondary,
        };
        let res_y = bot_y + 20.0 * m.s;
        let res_h = (20.0 * m.s).round();
        let ly = res_y + (res_h - mini_sz) * 0.5;
        let pill_sz = (18.0 * m.s).round();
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
            res_h,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
        rx += tw + 5.0;
        draw_club_crest_or_badge(c, pal, f, &la, &last.away_abbr, last.away_color, rx, ly, mini_sz, alpha);

        let py = res_y + (res_h - pill_sz) * 0.5;
        c.fill_rr(pill_x, py, pill_sz, pill_sz, 5.0, rc.with_alpha(0.20 * alpha));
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

    let rem_h_chip = (20.0 * m.s).round();
    let rem_y = bot_y + bot_h - rem_h_chip - 5.0 * m.s;
    let lbl_w = (40.0 * m.s).round();
    c.draw_tracked_label("ALERT", &f.mono_10, right_x + pad, rem_y, lbl_w, rem_h_chip, pal.text_muted.fade(alpha), align_left(), 0.4, None);
    let chip_x0 = right_x + pad + lbl_w + 4.0;
    let chip_w = ((right_x + right_w - pad - chip_x0 - 8.0) / 3.0).max(32.0);
    let reminders = [
        (60u8, "1h", inp.cfg.sport_remind_60m),
        (30u8, "30m", inp.cfg.sport_remind_30m),
        (15u8, "15m", inp.cfg.sport_remind_15m),
    ];
    for (i, (mins, lbl, on)) in reminders.iter().enumerate() {
        let r = Rect::new(chip_x0 + i as f32 * (chip_w + 4.0), rem_y, chip_w, rem_h_chip);
        let hov = is_hovered(inp, r);
        let rad = (inp.cfg.card_style.radius() * 0.65).min(r.h * 0.5);
        let bg = if *on {
            pal.accent_soft
        } else if hov {
            pal.bg_card_hover
        } else {
            pal.bg_pill_inactive
        };
        let bd = if *on {
            pal.accent.with_alpha(0.68 * alpha)
        } else if hov {
            pal.accent_border.with_alpha(0.45 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        };
        c.fill_rr(r.x, r.y, r.w, r.h, rad, bg.with_alpha(bg.a * alpha));
        c.stroke_rr(r.x, r.y, r.w, r.h, rad, 1.0, bd);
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
    let cr = m.cr;

    let hdr_h = (23.0 * m.s).round();
    let done_w = if inp.cfg.sport_configured { (56.0 * m.s).round() } else { 0.0 };
    let search_w = (body.w * 0.44).clamp(150.0, 236.0);
    let search_x = body.x + body.w - done_w - (if done_w > 0.0 { 6.0 } else { 0.0 }) - search_w;

    c.draw_text(
        "Pick your team · No API key needed",
        &f.ui_13_semi,
        body.x + 2.0,
        body.y,
        (search_x - body.x - 10.0).max(90.0),
        hdr_h,
        pal.text_primary.fade(alpha),
        align_left(),
        f.ellipsis_ui_13.as_ref(),
    );

    let sr = Rect::new(search_x, body.y, search_w, hdr_h);
    let sr_rad = (inp.cfg.card_style.radius() * 0.65).min(hdr_h * 0.5);
    c.fill_rr(
        sr.x,
        sr.y,
        sr.w,
        sr.h,
        sr_rad,
        if inp.sport_search_active { pal.bg_card_hover } else { pal.bg_pill_inactive }.fade(alpha),
    );
    c.stroke_rr(
        sr.x,
        sr.y,
        sr.w,
        sr.h,
        sr_rad,
        1.0,
        if inp.sport_search_active {
            pal.accent.with_alpha(0.85 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        },
    );
    let has_q = !inp.sport_search_query.is_empty();
    let q_disp = if inp.sport_search_active {
        format!("{}|", inp.sport_search_query)
    } else if has_q {
        inp.sport_search_query.to_string()
    } else {
        "Search Football, NBA, NFL, NHL, MLB...".to_string()
    };
    c.draw_text(
        &q_disp,
        &f.ui_11_reg,
        sr.x + 9.0,
        sr.y,
        sr.w - if has_q { 28.0 } else { 16.0 },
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

    if has_q && inp.sport_search_query.trim().len() >= 2 {
        if inp.sport.search_loading {
            c.draw_text("Searching teams across all sports...", &f.ui_12, body.x, grid_y, body.w, grid_h, pal.text_secondary.fade(alpha), align_center(), None);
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
            let bg = if selected { pal.accent_soft } else if hov { pal.bg_card_hover } else { pal.bg_card };
            let bd = if selected { pal.accent } else if hov { pal.accent_border } else { pal.border_card };
            c.fill_rr(r.x, r.y, r.w, r.h, (cr * 0.8).max(6.0), bg.with_alpha(bg.a * alpha));
            c.stroke_rr(r.x, r.y, r.w, r.h, (cr * 0.8).max(6.0), if selected { 1.4 } else { 1.0 }, bd.with_alpha(bd.a * alpha));

            let logo_sz = (ch * 0.44).clamp(24.0, 38.0).round();
            let name_h = (16.0 * m.s).round();
            let block_h = logo_sz + 4.0 + name_h;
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
        let bg = if selected { pal.accent_soft } else if hov { pal.bg_card_hover } else { pal.bg_card };
        let border = if selected { pal.accent } else if hov { pal.accent_border } else { pal.border_card };

        c.fill_rr(r.x, r.y, r.w, r.h, (cr * 0.8).max(6.0), bg.with_alpha(bg.a * alpha));
        c.stroke_rr(
            r.x,
            r.y,
            r.w,
            r.h,
            (cr * 0.8).max(6.0),
            if selected { 1.4 } else { 1.0 },
            border.with_alpha(border.a * alpha),
        );

        let logo_sz = (ch * 0.48).clamp(24.0, 42.0).round();
        let name_h = (17.0 * m.s).round();
        let block_h = logo_sz + 4.0 + name_h;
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
        hits.push(HitTarget { rect: r, action: UiAction::SportSelectClub(preset_idx) });
    }
}

// =============================================================================
// TAB 5: SYSTEM TELEMETRY & QUICK PC INTEGRATIONS
// =============================================================================
fn draw_tab_system(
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
    let pad = (11.0 * m.s).round();
    let dock_h = (42.0 * m.s).round();
    let gap = m.gap;
    let cards_h = (body.h - dock_h - gap).max(90.0);
    let cw = (body.w - gap * 2.0) / 3.0;

    // Card 1: CPU + 24-bar sparkline
    let c1 = Rect::new(body.x, body.y, cw, cards_h);
    c.fill_rr(c1.x, c1.y, c1.w, c1.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(c1.x, c1.y, c1.w, c1.h, cr, 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));
    c.draw_text("CPU LOAD", &f.mono_10, c1.x + pad, c1.y + pad * 0.8, c1.w - pad * 2.0, 14.0 * m.s, pal.text_muted.fade(alpha), align_left(), None);
    c.draw_text(&format!("{:.0}%", inp.system.cpu_pct), &f.mono_22_bold, c1.x + pad, c1.y + 23.0 * m.s, c1.w - pad * 2.0, 28.0 * m.s, pal.text_primary.fade(alpha), align_left(), None);

    let sp_x = c1.x + pad;
    let sp_w = c1.w - pad * 2.0;
    let sp_h = (c1.h - 62.0 * m.s).max(20.0);
    let sp_y = c1.y + c1.h - sp_h - pad * 0.9;
    let bw = sp_w / 24.0;
    for (i, &val) in inp.system.cpu_history.iter().enumerate() {
        let bh = ((val / 100.0).clamp(0.0, 1.0) * sp_h).max(2.0);
        c.fill_rr(
            sp_x + i as f32 * bw,
            sp_y + sp_h - bh,
            (bw - 1.5).max(1.5),
            bh,
            1.0,
            pal.accent.with_alpha((0.35 + 0.65 * (i as f32 / 23.0)) * alpha),
        );
    }

    // Card 2: RTX GPU (Temp + VRAM + 24-bar live GPU sparkline — zero dead void!)
    let c2 = Rect::new(c1.x + cw + gap, body.y, cw, cards_h);
    c.fill_rr(c2.x, c2.y, c2.w, c2.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(c2.x, c2.y, c2.w, c2.h, cr, 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));
    c.draw_text("RTX GPU", &f.mono_10, c2.x + pad, c2.y + pad * 0.8, c2.w * 0.45, 14.0 * m.s, pal.text_muted.fade(alpha), align_left(), None);
    let util = inp.system.gpu_util_pct.unwrap_or(0);
    c.draw_text(
        &format!("{}% load", util),
        &f.mono_10,
        c2.x + c2.w * 0.42,
        c2.y + pad * 0.8,
        c2.w * 0.58 - pad,
        14.0 * m.s,
        pal.accent.fade(alpha),
        align_right(),
        None,
    );
    let temp_str = inp.system.gpu_temp_c.map(|t| format!("{}°C", t)).unwrap_or_else(|| "Idle".to_string());
    let temp_col = match inp.system.gpu_temp_c {
        Some(t) if t >= 78 => pal.danger,
        Some(t) if t >= 66 => pal.amber,
        _ => pal.text_primary,
    };
    c.draw_text(&temp_str, &f.mono_22_bold, c2.x + pad, c2.y + 23.0 * m.s, c2.w * 0.52, 28.0 * m.s, temp_col.fade(alpha), align_left(), None);
    if let (Some(vu), Some(vt)) = (inp.system.gpu_vram_used_gb, inp.system.gpu_vram_total_gb) {
        c.draw_text(
            &format!("{:.1}/{:.0}G", vu, vt),
            &f.mono_10,
            c2.x + c2.w * 0.46,
            c2.y + 31.0 * m.s,
            c2.w * 0.54 - pad,
            15.0 * m.s,
            pal.text_secondary.fade(alpha),
            align_right(),
            None,
        );
    }
    let gsp_x = c2.x + pad;
    let gsp_w = c2.w - pad * 2.0;
    let gsp_h = (c2.h - 62.0 * m.s).max(20.0);
    let gsp_y = c2.y + c2.h - gsp_h - pad * 0.9;
    let gbw = gsp_w / 24.0;
    for (i, &val) in inp.system.gpu_history.iter().enumerate() {
        let bh = ((val / 100.0).clamp(0.0, 1.0) * gsp_h).max(2.0);
        let col = if val >= 85.0 { pal.amber } else { pal.emerald };
        c.fill_rr(
            gsp_x + i as f32 * gbw,
            gsp_y + gsp_h - bh,
            (gbw - 1.5).max(1.5),
            bh,
            1.0,
            col.with_alpha((0.32 + 0.68 * (i as f32 / 23.0)) * alpha),
        );
    }

    // Card 3: MEMORY & LIVE NETWORK THROUGHPUT SPARKLINE
    let c3 = Rect::new(c2.x + cw + gap, body.y, cw, cards_h);
    c.fill_rr(c3.x, c3.y, c3.w, c3.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
    c.stroke_rr(c3.x, c3.y, c3.w, c3.h, cr, 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));
    c.draw_text("MEMORY", &f.mono_10, c3.x + pad, c3.y + pad * 0.8, c3.w * 0.48, 14.0 * m.s, pal.text_muted.fade(alpha), align_left(), None);
    c.draw_text(
        &format!("{:.0}% / {:.0}G", inp.system.ram_pct, inp.system.ram_total_gb),
        &f.mono_10,
        c3.x + c3.w * 0.42,
        c3.y + pad * 0.8,
        c3.w * 0.58 - pad,
        14.0 * m.s,
        pal.text_secondary.fade(alpha),
        align_right(),
        None,
    );
    c.draw_text(&format!("{:.1} GB", inp.system.ram_used_gb), &f.mono_22_bold, c3.x + pad, c3.y + 23.0 * m.s, c3.w - pad * 2.0, 28.0 * m.s, pal.text_primary.fade(alpha), align_left(), None);
    let bar_h = (5.0 * m.s).clamp(4.5, 6.2);
    c.fill_rr(c3.x + pad, c3.y + 55.0 * m.s, c3.w - pad * 2.0, bar_h, bar_h * 0.5, pal.track_bg.fade(alpha));
    c.fill_rr(c3.x + pad, c3.y + 55.0 * m.s, ((c3.w - pad * 2.0) * (inp.system.ram_pct / 100.0)).max(3.0), bar_h, bar_h * 0.5, pal.accent.fade(alpha));

    // Mini 20-bar live Network activity sparkline right above net speed footer
    let nsp_x = c3.x + pad;
    let nsp_w = c3.w - pad * 2.0;
    let nsp_top = c3.y + 66.0 * m.s;
    let nsp_bot = c3.y + c3.h - 27.0 * m.s;
    let nsp_h = (nsp_bot - nsp_top).max(14.0);
    let nmax = inp
        .system
        .net_history
        .iter()
        .copied()
        .fold(128.0_f32, f32::max);
    let nbw = nsp_w / 20.0;
    for (i, &val) in inp.system.net_history.iter().enumerate() {
        let frac = (val / nmax).clamp(0.0, 1.0);
        let bh = (frac * nsp_h).max(2.0);
        c.fill_rr(
            nsp_x + i as f32 * nbw,
            nsp_top + nsp_h - bh,
            (nbw - 1.5).max(1.5),
            bh,
            1.0,
            pal.accent.with_alpha((0.22 + 0.58 * (i as f32 / 19.0)) * alpha),
        );
    }

    let net_line = format!(
        "↓ {}  ↑ {}",
        format_net_speed(inp.system.net_down_kbps),
        format_net_speed(inp.system.net_up_kbps)
    );
    c.draw_text(&net_line, &f.mono_10, c3.x + pad, c3.y + c3.h - 23.0 * m.s, c3.w - pad * 2.0, 16.0 * m.s, pal.text_secondary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());

    // Bottom Quick-Action Dock: 4 User-Customizable App Slots + Mic + Awake + Snip
    let dy = body.y + cards_h + gap;
    let dg = (6.0 * m.s).round();
    let dw = (body.w - dg * 6.0) / 7.0;
    let dock_rad = (cr * 0.72).clamp(6.0, 11.0);

    // 0..4: User-customizable quick-launch app slots (click to launch/add, hover corner dot or right-click to change/clear!)
    for slot_idx in 0..4usize {
        let r = Rect::new(body.x + slot_idx as f32 * (dw + dg), dy, dw, dock_h);
        let hov = is_hovered(inp, r);
        let slot = inp.cfg.quick_apps.get(slot_idx);
        let is_empty = slot.map_or(true, |s| s.is_empty());

        let bg = if hov { pal.bg_card_hover } else { pal.bg_card };
        let bd = if hov {
            pal.accent_border.with_alpha(0.55 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        };
        c.fill_rr(r.x, r.y, r.w, r.h, dock_rad, bg.with_alpha(bg.a * alpha));
        c.stroke_rr(r.x, r.y, r.w, r.h, dock_rad, 1.0, bd);

        let ico_sz = (16.0 * m.s).clamp(14.0, 19.0);
        let ico_cx = r.x + r.w * 0.5;
        let ico_y = r.y + (r.h * 0.34 - ico_sz * 0.5).max(4.0);
        let cy_ico = ico_y + ico_sz * 0.5;

        if is_empty {
            let plus_col = if hov { pal.accent } else { pal.text_muted }.fade(alpha);
            let arm = 4.6 * m.s;
            c.draw_line(ico_cx - arm, cy_ico, ico_cx + arm, cy_ico, 1.45 * m.s, plus_col);
            c.draw_line(ico_cx, cy_ico - arm, ico_cx, cy_ico + arm, 1.45 * m.s, plus_col);
            c.draw_text(
                "Add App",
                &f.ui_10,
                r.x + 2.0,
                r.y + r.h - (16.0 * m.s).round(),
                r.w - 4.0,
                (14.0 * m.s).round(),
                if hov { pal.text_primary } else { pal.text_muted }.fade(alpha),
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
            // Subtle top-right edit button on hover so users can swap the app without needing right-click!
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

    // 4, 5, 6: Built-in System Controls (Mic Mute, Keep Awake, Screen Snip)
    let builtins: [(&str, u8, bool, UiAction); 3] = [
        (if inp.audio.mic_muted { "Muted" } else { "Mic" }, 2, inp.audio.mic_muted, UiAction::QuickMicMute),
        ("Awake", 3, inp.system.caffeine_on, UiAction::QuickCaffeine),
        ("Snip", 4, false, UiAction::QuickSnip),
    ];
    for (offset, (lbl, icon_kind, active, act)) in builtins.iter().enumerate() {
        let i = 4 + offset;
        let r = Rect::new(body.x + i as f32 * (dw + dg), dy, dw, dock_h);
        let hov = is_hovered(inp, r);
        let is_danger = *active && matches!(act, UiAction::QuickMicMute);
        let bg = if is_danger {
            pal.danger.with_alpha(0.20)
        } else if *active {
            pal.accent_soft
        } else if hov {
            pal.bg_card_hover
        } else {
            pal.bg_card
        };
        let bd = if is_danger {
            pal.danger.with_alpha(0.68 * alpha)
        } else if *active {
            pal.accent.with_alpha(0.68 * alpha)
        } else if hov {
            pal.accent_border.with_alpha(0.50 * alpha)
        } else {
            pal.border_card.with_alpha(pal.border_card.a * alpha)
        };
        c.fill_rr(r.x, r.y, r.w, r.h, dock_rad, bg.with_alpha(bg.a * alpha));
        c.stroke_rr(r.x, r.y, r.w, r.h, dock_rad, 1.0, bd);

        let ico_sz = (16.0 * m.s).clamp(14.0, 19.0);
        let ico_cx = r.x + r.w * 0.5;
        let ico_y = r.y + (r.h * 0.34 - ico_sz * 0.5).max(4.0);
        let cy_ico = ico_y + ico_sz * 0.5;
        let ico_col = if is_danger {
            pal.danger
        } else if *active {
            pal.accent
        } else if hov {
            pal.text_primary
        } else {
            pal.text_secondary
        }
        .fade(alpha);

        match icon_kind {
            2 => draw_mic_icon(c, ico_cx, cy_ico, m.s * 0.85, inp.audio.mic_muted, ico_col),
            3 => draw_sun_icon(c, ico_cx, cy_ico, m.s * 0.85, ico_col),
            _ => draw_crop_icon(c, ico_cx, cy_ico, m.s * 0.85, ico_col),
        }

        let lbl_col = if is_danger {
            pal.danger
        } else if *active {
            pal.accent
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
            None,
        );
        hits.push(HitTarget { rect: r, action: *act });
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

    let top_h = (24.0 * m.s).round();
    c.draw_text(
        &format!("CLIPBOARD VAULT · {} ITEMS (CLICK TO COPY)", inp.vault.clips.len()),
        &f.mono_10,
        body.x + 2.0,
        body.y,
        body.w - 84.0 * m.s,
        top_h,
        pal.text_muted.fade(alpha),
        align_left(),
        None,
    );
    if !inp.vault.clips.is_empty() {
        let cw = (68.0 * m.s).round();
        let clr = Rect::new(body.x + body.w - cw, body.y, cw, (22.0 * m.s).round());
        draw_chip(c, inp, f, clr, "Clear All", false, false, alpha, hits, UiAction::ClipClear);
    }

    let area = Rect::new(body.x, body.y + top_h + 6.0 * m.s, body.w, body.h - top_h - 6.0 * m.s);
    if inp.vault.clips.is_empty() {
        c.fill_rr(area.x, area.y, area.w, area.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
        c.draw_text(
            "Copy any text or link — it appears here automatically.",
            &f.ui_12,
            area.x,
            area.y,
            area.w,
            area.h,
            pal.text_muted.fade(alpha),
            align_center(),
            None,
        );
        return;
    }

    let rows = 4usize;
    let gap = (6.0 * m.s).round();
    let rh = (area.h - gap * (rows as f32 - 1.0)) / rows as f32;
    let start = inp.clips_scroll.min(inp.vault.clips.len().saturating_sub(rows));

    for slot in 0..rows {
        let idx = start + slot;
        let Some(clip) = inp.vault.clips.get(idx) else {
            break;
        };
        let r = Rect::new(area.x, area.y + slot as f32 * (rh + gap), area.w, rh);
        let hov = is_hovered(inp, r);
        let bg = if hov { pal.bg_card_hover } else { pal.bg_card };
        c.fill_rr(r.x, r.y, r.w, r.h, (cr * 0.75).max(4.0), bg.with_alpha(bg.a * alpha));
        c.stroke_rr(
            r.x,
            r.y,
            r.w,
            r.h,
            (cr * 0.75).max(4.0),
            1.0,
            if hov {
                pal.accent_border.with_alpha(0.50 * alpha)
            } else {
                pal.border_card.with_alpha(pal.border_card.a * alpha)
            },
        );

        let tw = (44.0 * m.s).round();
        c.draw_text(&clip.time, &f.mono_10, r.x + 10.0 * m.s, r.y, tw, r.h, pal.text_muted.fade(alpha), align_left(), None);
        c.draw_text(&clip.preview, &f.ui_12, r.x + tw + 14.0 * m.s, r.y, r.w - tw - 76.0 * m.s, r.h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());

        let del_r = Rect::new(r.x + r.w - 25.0 * m.s, r.y + (r.h - 20.0 * m.s) * 0.5, 20.0 * m.s, 20.0 * m.s);
        let pin_r = Rect::new(del_r.x - 26.0 * m.s, r.y + (r.h - 20.0 * m.s) * 0.5, 22.0 * m.s, 20.0 * m.s);
        draw_pin_icon(
            c,
            pin_r.x + pin_r.w * 0.5,
            pin_r.y + pin_r.h * 0.5,
            m.s * 0.9,
            clip.pinned,
            if clip.pinned { pal.accent } else { pal.text_muted }.fade(alpha),
        );
        draw_close_x_icon(
            c,
            del_r.x + del_r.w * 0.5,
            del_r.y + del_r.h * 0.5,
            m.s * 0.8,
            if is_hovered(inp, del_r) { pal.danger } else { pal.text_muted }.fade(alpha),
        );

        hits.push(HitTarget { rect: del_r, action: UiAction::ClipDelete(idx) });
        hits.push(HitTarget { rect: pin_r, action: UiAction::ClipPin(idx) });
        hits.push(HitTarget {
            rect: Rect::new(r.x, r.y, r.w - 54.0 * m.s, r.h),
            action: UiAction::ClipCopy(idx),
        });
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

    let top_h = (24.0 * m.s).round();
    c.draw_text(
        &format!("QUICK NOTES · {} SAVED", inp.vault.notes.len()),
        &f.mono_10,
        body.x + 2.0,
        body.y,
        180.0 * m.s,
        top_h,
        pal.text_muted.fade(alpha),
        align_left(),
        None,
    );
    let ch_h = (22.0 * m.s).round();
    let clr_w = (76.0 * m.s).round();
    let add_w = (98.0 * m.s).round();
    let clr_r = Rect::new(body.x + body.w - clr_w, body.y, clr_w, ch_h);
    let add_r = Rect::new(clr_r.x - add_w - 6.0, body.y, add_w, ch_h);
    draw_chip(c, inp, f, add_r, "+ Save Clip", true, true, alpha, hits, UiAction::NoteAddFromClip);
    draw_chip(c, inp, f, clr_r, "Clear Done", false, false, alpha, hits, UiAction::NoteClearDone);

    let area = Rect::new(body.x, body.y + top_h + 6.0 * m.s, body.w, body.h - top_h - 6.0 * m.s);
    if inp.vault.notes.is_empty() {
        c.fill_rr(area.x, area.y, area.w, area.h, cr, pal.bg_card.with_alpha(pal.bg_card.a * alpha));
        c.draw_text(
            "Copy any note or reminder and click '+ Save Clip' to pin it here.",
            &f.ui_12,
            area.x + 12.0,
            area.y,
            area.w - 24.0,
            area.h,
            pal.text_muted.fade(alpha),
            align_center(),
            None,
        );
        return;
    }

    let rows = 4usize;
    let gap = (6.0 * m.s).round();
    let rh = (area.h - gap * (rows as f32 - 1.0)) / rows as f32;
    let start = inp.notes_scroll.min(inp.vault.notes.len().saturating_sub(rows));

    for slot in 0..rows {
        let idx = start + slot;
        let Some(note) = inp.vault.notes.get(idx) else {
            break;
        };
        let r = Rect::new(area.x, area.y + slot as f32 * (rh + gap), area.w, rh);
        let hov = is_hovered(inp, r);
        let bg = if hov { pal.bg_card_hover } else { pal.bg_card };
        c.fill_rr(r.x, r.y, r.w, r.h, (cr * 0.75).max(4.0), bg.with_alpha(bg.a * alpha));
        c.stroke_rr(r.x, r.y, r.w, r.h, (cr * 0.75).max(4.0), 1.0, pal.border_card.with_alpha(pal.border_card.a * alpha));

        let csz = (18.0 * m.s).round();
        let chk_r = Rect::new(r.x + 8.0 * m.s, r.y + (r.h - csz) * 0.5, csz, csz);
        if note.done {
            c.fill_rr(chk_r.x, chk_r.y, chk_r.w, chk_r.h, 5.0, pal.accent.fade(alpha));
            draw_check_icon(c, chk_r.x + chk_r.w * 0.5, chk_r.y + chk_r.h * 0.5, m.s * 0.85, pal.text_on_accent.fade(alpha));
        } else {
            c.stroke_rr(chk_r.x + 1.0, chk_r.y + 1.0, chk_r.w - 2.0, chk_r.h - 2.0, 5.0, 1.2, pal.text_muted.fade(alpha));
        }

        let txt_col = if note.done { pal.text_muted } else { pal.text_primary };
        c.draw_text(&note.text, &f.ui_12, chk_r.x + csz + 8.0, r.y, r.w - csz - 44.0 * m.s, r.h, txt_col.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());

        let del_r = Rect::new(r.x + r.w - 24.0 * m.s, r.y + (r.h - 20.0 * m.s) * 0.5, 20.0 * m.s, 20.0 * m.s);
        draw_close_x_icon(
            c,
            del_r.x + del_r.w * 0.5,
            del_r.y + del_r.h * 0.5,
            m.s * 0.8,
            if is_hovered(inp, del_r) { pal.danger } else { pal.text_muted }.fade(alpha),
        );

        hits.push(HitTarget { rect: chk_r, action: UiAction::NoteToggleDone(idx) });
        hits.push(HitTarget { rect: del_r, action: UiAction::NoteDelete(idx) });
        hits.push(HitTarget {
            rect: Rect::new(chk_r.x + csz + 4.0, r.y, r.w - csz - 36.0 * m.s, r.h),
            action: UiAction::NoteCopy(idx),
        });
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
    let cr = m.cr;

    let sub_h = (24.0 * m.s).round();
    let pages = [(0u8, "Themes & Style"), (1, "Idle Pill"), (2, "Modules"), (3, "Behavior")];
    let pg = (6.0 * m.s).round();
    let pw = (body.w - pg * 3.0) / 4.0;
    for (i, (id, lbl)) in pages.iter().enumerate() {
        let r = Rect::new(body.x + i as f32 * (pw + pg), body.y, pw, sub_h);
        draw_chip(c, inp, f, r, lbl, inp.settings_page == *id, true, alpha, hits, UiAction::SettingsSubPage(*id));
    }

    let area = Rect::new(body.x, body.y + sub_h + m.gap, body.w, body.h - sub_h - m.gap);

    if inp.settings_page == 0 {
        let rg = m.gap;
        let usable_h = (area.h - rg * 2.0).max(100.0);
        let th = (usable_h * 0.40).round();
        let acc_h = (usable_h * 0.21).clamp(24.0, 34.0).round();
        let gh = (usable_h - th - acc_h).max(40.0);

        let cg = (6.0 * m.s).round();
        let tw = (area.w - cg * 3.0) / 4.0;
        for (i, tid) in ThemeId::ALL.iter().enumerate() {
            let r = Rect::new(area.x + i as f32 * (tw + cg), area.y, tw, th);
            let active = inp.cfg.theme == *tid;
            let hov = is_hovered(inp, r);
            let (preview_bg, preview_rim, preview_dot) = match tid {
                ThemeId::ObsidianOled => (Rgba::hex(0x000000, 1.0), Rgba::hex(0x2F313D, 0.9), Rgba::hex(0xE8ECF4, 0.9)),
                ThemeId::LiquidGlass => (Rgba::hex(0x16243A, 0.85), Rgba::hex(0xFFFFFF, 0.42), Rgba::hex(0x60A5FA, 1.0)),
                ThemeId::TitaniumCeramic => (Rgba::hex(0x262C37, 1.0), Rgba::hex(0x6C778C, 0.9), Rgba::hex(0xF06A35, 1.0)),
                ThemeId::GraphiteVelvet => (Rgba::hex(0x231A20, 1.0), Rgba::hex(0x6B5662, 0.9), Rgba::hex(0xE2C17A, 1.0)),
            };
            c.fill_rr(r.x, r.y, r.w, r.h, cr * 0.8, preview_bg.fade(alpha));
            c.stroke_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                cr * 0.8,
                if active { 1.6 } else { 1.0 },
                if active { pal.accent } else if hov { pal.text_secondary } else { pal.border_card }.fade(alpha),
            );
            let mp_w = (r.w * 0.48).clamp(44.0, 68.0);
            let mp_h = (11.0 * m.s).clamp(9.0, 13.0);
            let mp_x = r.x + (r.w - mp_w) * 0.5;
            let mp_y = r.y + (8.0 * m.s).round();
            c.fill_rr(mp_x, mp_y, mp_w, mp_h, mp_h * 0.5, preview_bg.mix(Rgba::hex(0xFFFFFF, 1.0), 0.08).fade(alpha));
            c.stroke_rr(mp_x, mp_y, mp_w, mp_h, mp_h * 0.5, 1.0, preview_rim.fade(alpha));
            c.fill_circle(mp_x + 7.0, mp_y + mp_h * 0.5, 2.1, preview_dot.fade(alpha));
            c.fill_rr(mp_x + 13.0, mp_y + mp_h * 0.5 - 1.2, mp_w - 20.0, 2.4, 1.2, Rgba::hex(0xFFFFFF, 0.45 * alpha));

            let txt_top = mp_y + mp_h + (4.0 * m.s).round();
            c.draw_text(tid.name(), &f.ui_12, r.x + 6.0, txt_top, r.w - 12.0, 17.0 * m.s, pal.text_primary.fade(alpha), align_center(), f.ellipsis_ui_12.as_ref());
            c.draw_text(
                tid.subtitle(),
                &f.mono_10,
                r.x + 6.0,
                txt_top + 16.0 * m.s,
                r.w - 12.0,
                14.0 * m.s,
                if active { pal.accent } else { pal.text_muted }.fade(alpha),
                align_center(),
                f.ellipsis_mono_10.as_ref(),
            );
            hits.push(HitTarget { rect: r, action: UiAction::SetTheme(*tid) });
        }

        let acc_y = area.y + th + rg;
        let lbl_w = (54.0 * m.s).round();
        c.draw_tracked_label("ACCENT", &f.mono_10, area.x + 2.0, acc_y, lbl_w, acc_h, pal.text_muted.fade(alpha), align_left(), 0.4, None);
        let sw_w = (area.w - lbl_w - 4.0 - 5.0 * cg) / 6.0;
        for (i, acc) in AccentId::ALL.iter().enumerate() {
            let r = Rect::new(area.x + lbl_w + 4.0 + i as f32 * (sw_w + cg), acc_y, sw_w, acc_h);
            let (rr, gg, bb) = acc.rgb();
            let active = inp.cfg.accent == *acc;
            let col = Rgba::new(rr, gg, bb, 1.0);
            let txt_on = if col.luminance() > 0.46 {
                Rgba::hex(0x090A0E, 1.0)
            } else {
                Rgba::hex(0xFFFFFF, 1.0)
            };
            let srad = (8.0 * m.s).min(acc_h * 0.42);
            if active {
                c.fill_rr(r.x, r.y, r.w, r.h, srad, col.fade(alpha));
                c.draw_text(acc.name(), &f.ui_10, r.x + 3.0, r.y, r.w - 6.0, r.h, txt_on.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
            } else {
                c.fill_rr(r.x, r.y, r.w, r.h, srad, col.with_alpha(0.14 * alpha));
                c.stroke_rr(r.x, r.y, r.w, r.h, srad, 1.0, col.with_alpha(0.40 * alpha));
                if sw_w >= 64.0 {
                    c.fill_circle(r.x + 9.0, r.y + r.h * 0.5, 3.2, col.fade(alpha));
                    c.draw_text(acc.name(), &f.ui_10, r.x + 15.0, r.y, r.w - 18.0, r.h, pal.text_primary.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
                } else {
                    c.draw_text(acc.name(), &f.ui_10, r.x + 3.0, r.y, r.w - 6.0, r.h, col.mix(pal.text_primary, 0.35).fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
                }
            }
            hits.push(HitTarget { rect: r, action: UiAction::SetAccent(*acc) });
        }

        let geo_y = acc_y + acc_h + rg;
        let border_lbl = match inp.cfg.border_level {
            0 => "Off",
            1 => "Subtle",
            _ => "Crisp",
        };
        let geom_items = [
            ("SHELL SHAPE", inp.cfg.corner_style.label(), UiAction::CycleCornerStyle),
            ("SQUARES", inp.cfg.card_style.label(), UiAction::CycleCardStyle),
            ("NOTCH SIZE", inp.cfg.scale.label(), UiAction::CycleScale),
            ("RIM BORDER", border_lbl, UiAction::CycleBorder),
        ];
        for (i, (k, v, act)) in geom_items.iter().enumerate() {
            let r = Rect::new(area.x + i as f32 * (tw + cg), geo_y, tw, gh);
            let hov = is_hovered(inp, r);
            let bg = if hov { pal.bg_card_hover } else { pal.bg_card };
            c.fill_rr(r.x, r.y, r.w, r.h, cr * 0.8, bg.with_alpha(bg.a * alpha));
            c.stroke_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                cr * 0.8,
                1.0,
                if hov { pal.accent_border.with_alpha(0.55 * alpha) } else { pal.border_card.with_alpha(pal.border_card.a * alpha) },
            );
            let cy = r.y + r.h * 0.5;
            c.draw_tracked_label(k, &f.mono_10, r.x + 6.0, cy - 16.0 * m.s, r.w - 12.0, 15.0 * m.s, pal.text_muted.fade(alpha), align_center(), 0.4, None);
            c.draw_text(v, &f.ui_12, r.x + 6.0, cy + 1.0, r.w - 12.0, 18.0 * m.s, pal.text_primary.fade(alpha), align_center(), f.ellipsis_ui_12.as_ref());
            hits.push(HitTarget { rect: r, action: *act });
        }
    } else if inp.settings_page == 1 {
        let cols = 3usize;
        let gx = m.gap;
        let gy = m.gap;
        let cw = (area.w - gx * 2.0) / 3.0;
        let ch = (area.h - gy) * 0.5;
        let items: [(&str, String, bool, UiAction); 6] = [
            (
                "IDLE PILL MODE",
                inp.cfg.idle_style.label().to_string(),
                true,
                UiAction::CycleIdleStyle,
            ),
            (
                "SHELL SHAPE",
                inp.cfg.corner_style.label().to_string(),
                true,
                UiAction::CycleCornerStyle,
            ),
            (
                "DOCK POSITION",
                inp.cfg.top_margin_label().to_string(),
                true,
                UiAction::CycleTopMargin,
            ),
            (
                "LIVE SCORE PILL",
                if inp.cfg.show_live_score_pill { "Live & Goal Flash".into() } else { "Sport Tab Only".into() },
                inp.cfg.show_live_score_pill,
                UiAction::ToggleLiveScorePill,
            ),
            (
                "MATCHDAY COUNTDOWN",
                if inp.cfg.show_matchday_countdown_pill { "On (3h Before)".into() } else { "Off".into() },
                inp.cfg.show_matchday_countdown_pill,
                UiAction::ToggleMatchdayCountdownPill,
            ),
            (
                "CLOCK FORMAT",
                format!(
                    "{} · {}",
                    if inp.cfg.use_24h_clock { "24h" } else { "12h" },
                    if inp.cfg.show_clock_seconds { "Sec" } else { "Min" }
                ),
                inp.cfg.use_24h_clock || inp.cfg.show_clock_seconds,
                UiAction::Toggle24hClock,
            ),
        ];
        for (i, (k, v, on, act)) in items.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::new(area.x + col as f32 * (cw + gx), area.y + row as f32 * (ch + gy), cw, ch);
            let hov = is_hovered(inp, r);
            let bg = if hov { pal.bg_card_hover } else { pal.bg_card };
            c.fill_rr(r.x, r.y, r.w, r.h, cr * 0.8, bg.with_alpha(bg.a * alpha));
            c.stroke_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                cr * 0.8,
                1.0,
                if *on { pal.accent.with_alpha(0.55 * alpha) } else { pal.border_card.with_alpha(pal.border_card.a * alpha) },
            );
            let cy = r.y + r.h * 0.5;
            c.draw_tracked_label(k, &f.mono_10, r.x + 8.0, cy - 16.0 * m.s, r.w - 16.0, 15.0 * m.s, pal.text_muted.fade(alpha), align_center(), 0.35, f.ellipsis_mono_10.as_ref());
            c.draw_text(
                v,
                &f.ui_12,
                r.x + 8.0,
                cy + 2.0,
                r.w - 16.0,
                18.0 * m.s,
                if *on { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                align_center(),
                f.ellipsis_ui_12.as_ref(),
            );
            hits.push(HitTarget { rect: r, action: *act });
        }
    } else if inp.settings_page == 2 {
        let info_h = (18.0 * m.s).round();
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
        for (i, tab) in inp.cfg.tab_order.iter().enumerate().take(7) {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::new(area.x + col as f32 * (cw + gx), grid_y + row as f32 * (ch + gy), cw, ch);
            let on = inp.cfg.is_tab_enabled(*tab);
            let bg = if on { pal.accent_soft } else { pal.bg_card };
            c.fill_rr(r.x, r.y, r.w, r.h, cr * 0.8, bg.with_alpha(bg.a * alpha));
            c.stroke_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                cr * 0.8,
                if on { 1.3 } else { 1.0 },
                if on { pal.accent.with_alpha(0.75 * alpha) } else { pal.border_card.with_alpha(pal.border_card.a * alpha) },
            );
            let cy = r.y + r.h * 0.5;
            c.draw_text(tab.label(), &f.ui_12, r.x + 8.0, cy - 16.0 * m.s, r.w - 16.0, 18.0 * m.s, pal.text_primary.fade(alpha), align_center(), None);
            c.draw_tracked_label(
                if on { "ENABLED" } else { "HIDDEN" },
                &f.mono_10,
                r.x + 8.0,
                cy + 2.0,
                r.w - 16.0,
                16.0 * m.s,
                if on { pal.accent } else { pal.text_muted }.fade(alpha),
                align_center(),
                0.4,
                None,
            );
            hits.push(HitTarget { rect: r, action: UiAction::ToggleFeatureTab(*tab) });
        }
        // 8th symmetrical tile: 1-click Reset Tab Order
        let rr = Rect::new(area.x + 3.0 * (cw + gx), grid_y + ch + gy, cw, ch);
        let rhov = is_hovered(inp, rr);
        c.fill_rr(
            rr.x,
            rr.y,
            rr.w,
            rr.h,
            cr * 0.8,
            if rhov { pal.bg_card_hover } else { pal.bg_card }.with_alpha(pal.bg_card.a * alpha),
        );
        c.stroke_rr(
            rr.x,
            rr.y,
            rr.w,
            rr.h,
            cr * 0.8,
            1.0,
            if rhov { pal.accent_border.with_alpha(0.55 * alpha) } else { pal.border_card.with_alpha(pal.border_card.a * alpha) },
        );
        let rcy = rr.y + rr.h * 0.5;
        c.draw_text("Tab Order", &f.ui_12, rr.x + 8.0, rcy - 16.0 * m.s, rr.w - 16.0, 18.0 * m.s, pal.text_primary.fade(alpha), align_center(), None);
        c.draw_tracked_label(
            "RESET",
            &f.mono_10,
            rr.x + 8.0,
            rcy + 2.0,
            rr.w - 16.0,
            16.0 * m.s,
            if rhov { pal.accent } else { pal.text_muted }.fade(alpha),
            align_center(),
            0.4,
            None,
        );
        hits.push(HitTarget { rect: rr, action: UiAction::ResetTabOrder });
    } else {
        let cols = 2usize;
        let gx = m.gap;
        let gy = m.gap;
        let cw = (area.w - gx) * 0.5;
        let ch = (area.h - gy) * 0.5;
        let items: [(&str, String, bool, UiAction); 4] = [
            (
                "GAMING ZERO-MODE",
                if inp.cfg.gaming_zero_mode { "Hide & Trim RAM".into() } else { "Always Visible".into() },
                inp.cfg.gaming_zero_mode,
                UiAction::ToggleGamingZero,
            ),
            (
                "VOLUME HUD",
                if inp.cfg.volume_osd { "On (Instant)".into() } else { "Off".into() },
                inp.cfg.volume_osd,
                UiAction::ToggleVolumeOsd,
            ),
            (
                "CLOCK SECONDS",
                if inp.cfg.show_clock_seconds { "Show HH:MM:SS".into() } else { "Clean HH:MM".into() },
                inp.cfg.show_clock_seconds,
                UiAction::ToggleClockSeconds,
            ),
            (
                "OLED PIXEL SHIFT",
                if inp.cfg.oled_pixel_shift { "Active (±1px)".into() } else { "Off".into() },
                inp.cfg.oled_pixel_shift,
                UiAction::ToggleOledShift,
            ),
        ];
        for (i, (k, v, on, act)) in items.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::new(area.x + col as f32 * (cw + gx), area.y + row as f32 * (ch + gy), cw, ch);
            let bg = if is_hovered(inp, r) { pal.bg_card_hover } else { pal.bg_card };
            c.fill_rr(r.x, r.y, r.w, r.h, cr * 0.8, bg.with_alpha(bg.a * alpha));
            c.stroke_rr(
                r.x,
                r.y,
                r.w,
                r.h,
                cr * 0.8,
                1.0,
                if *on { pal.accent.with_alpha(0.55 * alpha) } else { pal.border_card.with_alpha(pal.border_card.a * alpha) },
            );
            let cy = r.y + r.h * 0.5;
            c.draw_tracked_label(k, &f.mono_10, r.x + 8.0, cy - 16.0 * m.s, r.w - 16.0, 15.0 * m.s, pal.text_muted.fade(alpha), align_center(), 0.4, None);
            c.draw_text(
                v,
                &f.ui_12,
                r.x + 8.0,
                cy + 2.0,
                r.w - 16.0,
                18.0 * m.s,
                if *on { pal.text_primary } else { pal.text_secondary }.fade(alpha),
                align_center(),
                None,
            );
            hits.push(HitTarget { rect: r, action: *act });
        }
    }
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
    c.draw_arc_span(cx, cy + 0.5 * s, 5.2 * s, std::f32::consts::PI, std::f32::consts::PI, 1.55 * s, col);
    c.fill_rr(cx - 6.4 * s, cy + 0.2 * s, 2.5 * s, 5.2 * s, 1.2 * s, col);
    c.fill_rr(cx + 3.9 * s, cy + 0.2 * s, 2.5 * s, 5.2 * s, 1.2 * s, col);
}

fn draw_system_wave_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    let hs = [4.0 * s, 8.5 * s, 12.0 * s, 7.0 * s, 4.0 * s];
    for (i, &h) in hs.iter().enumerate() {
        let bx = cx - 6.4 * s + i as f32 * 2.9 * s;
        c.fill_rr(bx, cy - h * 0.5, 1.9 * s, h, 0.95 * s, col);
    }
}

fn draw_mic_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, muted: bool, col: Rgba) {
    c.fill_rr(cx - 2.3 * s, cy - 5.8 * s, 4.6 * s, 7.2 * s, 2.3 * s, col);
    c.draw_arc_span(cx, cy - 0.5 * s, 4.4 * s, 0.15, std::f32::consts::PI - 0.3, 1.35 * s, col);
    c.draw_line(cx, cy + 3.9 * s, cx, cy + 6.2 * s, 1.35 * s, col);
    c.draw_line(cx - 2.5 * s, cy + 6.2 * s, cx + 2.5 * s, cy + 6.2 * s, 1.35 * s, col);
    if muted {
        c.draw_line(cx - 5.5 * s, cy - 5.2 * s, cx + 5.5 * s, cy + 5.2 * s, 1.65 * s, col);
    }
}

fn draw_sun_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.fill_circle(cx, cy, 2.8 * s, col);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        c.draw_line(
            cx + 4.3 * s * a.cos(),
            cy + 4.3 * s * a.sin(),
            cx + 6.1 * s * a.cos(),
            cy + 6.1 * s * a.sin(),
            1.35 * s,
            col,
        );
    }
}

fn draw_crop_icon(c: &DrawCanvas<'_>, cx: f32, cy: f32, s: f32, col: Rgba) {
    c.draw_line(cx - 5.4 * s, cy - 3.2 * s, cx + 3.2 * s, cy - 3.2 * s, 1.45 * s, col);
    c.draw_line(cx + 3.2 * s, cy - 3.2 * s, cx + 3.2 * s, cy + 5.4 * s, 1.45 * s, col);
    c.draw_line(cx - 3.2 * s, cy - 5.4 * s, cx - 3.2 * s, cy + 3.2 * s, 1.45 * s, col);
    c.draw_line(cx - 3.2 * s, cy + 3.2 * s, cx + 5.4 * s, cy + 3.2 * s, 1.45 * s, col);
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
