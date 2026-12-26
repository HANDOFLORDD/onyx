//! Collapsed Dynamic Island capsule & Split Island right-wing renderers (`CornerStyle::SplitDual`).
//! Preserves Onyx's signature compact capsule ergonomics under the unified Velvet / OLED design system.

use crate::audio::AudioEngine;
use crate::compositor::{align_center, align_left, align_right, DrawCanvas, FontSet};
use crate::config::{NotchScale, OnyxConfig, SplitWingMode, TabId};
use crate::focus::FocusEngine;
use crate::media::MediaSnapshot;
use crate::sport::{sport_logo_key, SportSnapshot};
use crate::svg_icons::SvgIcon;
use crate::system::SystemSnapshot;
use crate::theme::Rgba;
use crate::ui::{
    draw_eq_bars, is_hovered, is_pressed, toast_visual, NotchVisualMode, Rect, ToastKind,
    UiAction, UiFrameInput,
};
use chrono::Local;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SplitWingResolved {
    MicMuted,
    MediaTransport,
    MediaPlayEq,
    FocusTimer,
    SportLive,
    CaffeineActive,
    SystemPulse,
    ShelfBadge,
    IdleDualUtility,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_split_wing_kind(
    cfg: &OnyxConfig,
    mode: NotchVisualMode,
    media: &MediaSnapshot,
    audio: &AudioEngine,
    focus: &FocusEngine,
    sport: &SportSnapshot,
    _system: &SystemSnapshot,
    shelf_count: usize,
) -> SplitWingResolved {
    match cfg.split_wing_mode {
        SplitWingMode::Media => {
            if mode == NotchVisualMode::MediaCompact {
                SplitWingResolved::MediaTransport
            } else {
                SplitWingResolved::MediaPlayEq
            }
        }
        SplitWingMode::Focus => SplitWingResolved::FocusTimer,
        SplitWingMode::MicAudio => {
            if audio.mic_muted {
                SplitWingResolved::MicMuted
            } else {
                SplitWingResolved::IdleDualUtility
            }
        }
        SplitWingMode::System => SplitWingResolved::SystemPulse,
        SplitWingMode::Sport => SplitWingResolved::SportLive,
        SplitWingMode::SmartAuto => {
            if audio.mic_muted {
                SplitWingResolved::MicMuted
            } else if mode == NotchVisualMode::MediaCompact {
                if focus.any_running() {
                    SplitWingResolved::FocusTimer
                } else {
                    SplitWingResolved::MediaTransport
                }
            } else if media.has_session && media.is_playing {
                SplitWingResolved::MediaPlayEq
            } else if focus.any_running() {
                SplitWingResolved::FocusTimer
            } else if cfg.tab_sport && sport.live_match.is_some() && mode != NotchVisualMode::LiveMatchCompact {
                SplitWingResolved::SportLive
            } else if _system.caffeine_on {
                SplitWingResolved::CaffeineActive
            } else if shelf_count > 0 {
                SplitWingResolved::ShelfBadge
            } else {
                SplitWingResolved::IdleDualUtility
            }
        }
    }
}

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
    match resolve_split_wing_kind(cfg, mode, media, audio, focus, sport, system, shelf_count) {
        SplitWingResolved::MicMuted => 84.0,
        SplitWingResolved::MediaTransport => 90.0,
        SplitWingResolved::MediaPlayEq => 68.0,
        SplitWingResolved::FocusTimer => 76.0,
        SplitWingResolved::SportLive => 78.0,
        SplitWingResolved::CaffeineActive => 92.0,
        SplitWingResolved::SystemPulse => 78.0,
        SplitWingResolved::ShelfBadge => 62.0,
        SplitWingResolved::IdleDualUtility => 74.0,
    }
}

/// Interactive Split Island right-wing capsule (`CornerStyle::SplitDual`).
pub(crate) fn draw_split_wing_capsule(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    wr: Rect,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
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

    // Subtle dual-layer contact shadow when opaque OLED
    if !pal.uses_gpu_glass {
        c.fill_rr(wr.x - 1.0, wr.y + 1.8, wr.w + 2.0, wr.h + 1.6, r + 1.0, pal.shadow_col.with_alpha(0.16 * alpha));
        c.fill_rr(wr.x - 0.5, wr.y + 0.9, wr.w + 1.0, wr.h + 0.9, r + 0.5, pal.shadow_col.with_alpha(0.22 * alpha));
    }

    // Unified Velvet / OLED capsule body
    c.fill_linear_rr(
        wr.x,
        wr.y,
        wr.w,
        wr.h,
        r,
        false,
        &[
            (0.0, pal.bg_shell_top.fade(alpha)),
            (1.0, pal.bg_shell_bot.fade(alpha)),
        ],
    );

    if kind == SplitWingResolved::CaffeineActive {
        c.fill_rr(
            wr.x + 0.5,
            wr.y + 0.5,
            (wr.w - 1.0).max(1.0),
            (wr.h - 1.0).max(1.0),
            (r - 0.5).max(2.0),
            pal.amber.with_alpha(0.13 * alpha),
        );
    }

    // Crisp inset hairline strictly inside the capsule silhouette (zero overhang / zero blurry color ring!)
    let (rim_col, rim_w) = match kind {
        SplitWingResolved::SportLive => (pal.emerald.with_alpha(0.32 * alpha), 0.85),
        SplitWingResolved::CaffeineActive => (pal.amber.with_alpha(0.28 * alpha), 0.85),
        SplitWingResolved::MicMuted => (pal.danger.with_alpha(0.24 * alpha), 0.85),
        _ => {
            let base = if pal.border_outer.a > 0.01 {
                pal.border_outer
            } else {
                Rgba::hex(0xFFFFFF, 0.085)
            };
            let boosted = if wing_hov {
                Rgba::hex(0xFFFFFF, (base.a + 0.06).min(0.22))
            } else {
                base
            };
            (boosted.fade(alpha), 0.85)
        }
    };
    if rim_col.a > 0.005 {
        c.stroke_rr(
            wr.x + 0.5,
            wr.y + 0.5,
            (wr.w - 1.0).max(1.0),
            (wr.h - 1.0).max(1.0),
            (r - 0.5).max(1.0),
            rim_w,
            rim_col,
        );
    }

    let cy = wr.y + wr.h * 0.5;
    match kind {
        SplitWingResolved::MicMuted => {
            let badge_d = (wr.h - 7.0).clamp(18.0, 24.0);
            let badge_r = badge_d * 0.5;
            let ico_cx = (wr.x + 5.0 + badge_r).round();
            let ico_cy = cy.round();
            let core_bg = if wing_hov {
                Rgba::hex(0x4C1120, 0.96 * alpha)
            } else {
                Rgba::hex(0x360C16, 0.95 * alpha)
            };
            c.fill_circle(ico_cx, ico_cy, badge_r, core_bg);
            c.stroke_circle(ico_cx, ico_cy, badge_r, 0.85, pal.danger.with_alpha(0.32 * alpha));
            c.draw_svg_icon(SvgIcon::MicOff, ico_cx, ico_cy, 12.5, pal.danger.fade(alpha));
            let lbl_x = ico_cx + badge_r + 3.0;
            let lbl_w = (wr.x + wr.w - lbl_x - 6.0).max(24.0);
            c.draw_text("MUTED", &f.mono_10, lbl_x, wr.y - 0.5, lbl_w, wr.h, pal.text_primary.fade(0.95 * alpha), align_center(), None);
            hits.push(HitTargetAlias { rect: wr, action: UiAction::QuickMicMute });
        }

        SplitWingResolved::MediaTransport => {
            let third = wr.w / 3.0;
            let r_prev = Rect::new(wr.x, wr.y, third, wr.h);
            let r_play = Rect::new(wr.x + third, wr.y, third, wr.h);
            let r_next = Rect::new(wr.x + third * 2.0, wr.y, third, wr.h);

            let prev_hov = is_hovered(inp, r_prev);
            let play_hov = is_hovered(inp, r_play);
            let next_hov = is_hovered(inp, r_next);

            let c_prev = if prev_hov { pal.text_primary } else { pal.text_secondary };
            let c_play = if play_hov { pal.text_primary } else { pal.accent };
            let c_next = if next_hov { pal.text_primary } else { pal.text_secondary };

            let play_cx = r_play.x + r_play.w * 0.5;
            let back_r = ((wr.h - 9.0) * 0.5).clamp(8.5, 11.5);
            c.fill_circle(
                play_cx,
                cy,
                back_r,
                pal.accent.with_alpha((if play_hov { 0.28 } else { 0.14 }) * alpha),
            );

            c.draw_svg_icon(SvgIcon::SkipBack, r_prev.x + r_prev.w * 0.54, cy, 11.5, c_prev.fade(alpha));
            c.draw_svg_icon(
                if inp.media.is_playing { SvgIcon::Pause } else { SvgIcon::Play },
                play_cx + if inp.media.is_playing { 0.0 } else { 0.6 },
                cy,
                12.0,
                c_play.fade(alpha),
            );
            c.draw_svg_icon(SvgIcon::SkipForward, r_next.x + r_next.w * 0.46, cy, 11.5, c_next.fade(alpha));

            hits.push(HitTargetAlias { rect: r_prev, action: UiAction::MediaPrev });
            hits.push(HitTargetAlias { rect: r_play, action: UiAction::MediaPlayPause });
            hits.push(HitTargetAlias { rect: r_next, action: UiAction::MediaNext });
        }

        SplitWingResolved::MediaPlayEq => {
            let split_x = wr.x + wr.w * 0.45;
            let left_r = Rect::new(wr.x, wr.y, split_x - wr.x, wr.h);
            let right_r = Rect::new(split_x, wr.y, wr.x + wr.w - split_x, wr.h);
            let l_hov = is_hovered(inp, left_r);
            c.draw_svg_icon(
                if inp.media.is_playing { SvgIcon::Pause } else { SvgIcon::Play },
                left_r.x + left_r.w * 0.55,
                cy,
                12.0,
                if l_hov { pal.accent } else { pal.text_primary }.fade(alpha),
            );
            c.draw_line(split_x, wr.y + 8.0, split_x, wr.y + wr.h - 8.0, 1.0, Rgba::hex(0xFFFFFF, 0.11 * alpha));

            let lvls = if inp.media.is_playing && !inp.media.is_app_muted {
                [inp.audio.eq_bars[0], inp.audio.eq_bars[2], inp.audio.eq_bars[4]]
            } else {
                [0.14; 3]
            };
            let eq_col = if inp.media.is_app_muted { pal.danger } else { pal.accent };
            draw_eq_bars(c, right_r.x + (right_r.w - 13.0) * 0.45, cy, 2.4, 4.6, 12.0, &lvls, eq_col.fade(alpha));
            hits.push(HitTargetAlias { rect: left_r, action: UiAction::MediaPlayPause });
            hits.push(HitTargetAlias { rect: right_r, action: UiAction::ExpandToTab(TabId::Media) });
        }

        SplitWingResolved::FocusTimer => {
            let ring_cx = wr.x + 15.0;
            let ring_r = 6.2;
            let is_brk = inp.focus.pill_view().map_or(inp.focus.is_break(), |pv| pv.is_break);
            let f_col = if is_brk { pal.emerald } else { pal.accent };
            let prog = inp.focus.pill_view().map_or(inp.focus.progress(), |pv| pv.progress()).clamp(0.0, 1.0);
            c.stroke_circle(ring_cx, cy, ring_r, 1.8, Rgba::hex(0xFFFFFF, 0.16 * alpha));
            if prog > 0.01 {
                c.draw_arc_progress(ring_cx, cy, ring_r, prog, 2.0, f_col.fade(alpha));
            } else {
                c.fill_circle(ring_cx, cy, 2.1, f_col.fade(alpha));
            }
            let lbl = if let Some(pv) = inp.focus.pill_view() {
                pv.formatted()
            } else {
                format!("{}m", inp.focus.duration_mins())
            };
            c.draw_text(&lbl, &f.mono_11_semi, ring_cx + 10.0, wr.y - 0.5, wr.w - 28.0, wr.h, pal.text_primary.fade(alpha), align_left(), None);
            hits.push(HitTargetAlias { rect: wr, action: UiAction::ExpandToTab(TabId::Focus) });
        }

        SplitWingResolved::SportLive => {
            let txt = if let Some(ref lv) = inp.sport.live_match {
                format!("{}-{}", lv.home_score, lv.away_score)
            } else {
                "SPORT".to_string()
            };
            let dot_col = if inp.sport.live_match.is_some() { pal.emerald } else { pal.text_muted };
            c.fill_circle(wr.x + 13.0, cy, 3.0, dot_col.fade(alpha));
            c.draw_text(&txt, &f.mono_11_semi, wr.x + 20.0, wr.y - 0.5, wr.w - 26.0, wr.h, pal.text_primary.fade(alpha), align_center(), None);
            hits.push(HitTargetAlias { rect: wr, action: UiAction::ExpandToTab(TabId::Sport) });
        }

        SplitWingResolved::CaffeineActive => {
            c.draw_svg_icon(SvgIcon::CoffeeFilled, wr.x + 15.0, cy, 13.5, pal.amber.fade(alpha));
            c.draw_text("CAFFEINE", &f.mono_10, wr.x + 23.0, wr.y - 0.5, wr.w - 28.0, wr.h, pal.amber.fade(0.96 * alpha), align_center(), None);
            hits.push(HitTargetAlias { rect: wr, action: UiAction::QuickCaffeine });
        }

        SplitWingResolved::SystemPulse => {
            let cpu = inp.system.cpu_pct.round().clamp(0.0, 99.0) as u32;
            let ring_cx = wr.x + 15.0;
            c.stroke_circle(ring_cx, cy, 6.0, 1.8, Rgba::hex(0xFFFFFF, 0.16 * alpha));
            c.draw_arc_progress(ring_cx, cy, 6.0, cpu as f32 / 100.0, 2.0, pal.accent.fade(alpha));
            c.draw_text(&format!("{}%", cpu), &f.mono_11_semi, ring_cx + 10.0, wr.y - 0.5, wr.w - 28.0, wr.h, pal.text_primary.fade(alpha), align_left(), None);
            hits.push(HitTargetAlias { rect: wr, action: UiAction::ExpandToTab(TabId::System) });
        }

        SplitWingResolved::ShelfBadge => {
            c.draw_svg_icon(SvgIcon::Shelf, wr.x + 18.0, cy, 13.5, pal.accent.fade(alpha));
            c.draw_text(&format!("{}", inp.shelf_items.len()), &f.mono_11_semi, wr.x + 28.0, wr.y - 0.5, wr.w - 34.0, wr.h, pal.text_primary.fade(alpha), align_center(), None);
            hits.push(HitTargetAlias { rect: wr, action: UiAction::ExpandToTab(TabId::Shelf) });
        }

        SplitWingResolved::IdleDualUtility => {
            let half = wr.w * 0.5;
            let hit_l = Rect::new(wr.x, wr.y, half, wr.h);
            let hit_r = Rect::new(wr.x + half, wr.y, half, wr.h);
            let hov_l = is_hovered(inp, hit_l);
            let hov_r = is_hovered(inp, hit_r);

            let l_cx = (hit_l.x + hit_l.w * 0.5 + 1.5).round();
            let r_cx = (hit_r.x + hit_r.w * 0.5 - 1.5).round();
            let icy = cy.round();

            let mic_col = if inp.audio.mic_muted {
                pal.danger
            } else if hov_l {
                pal.text_primary
            } else {
                Rgba::hex(0xFFFFFF, 0.72)
            };
            let caf_col = if inp.system.caffeine_on {
                pal.amber
            } else if hov_r {
                pal.text_primary
            } else {
                Rgba::hex(0xFFFFFF, 0.72)
            };

            if hov_l {
                c.fill_circle(l_cx, icy, 10.5, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            if hov_r {
                c.fill_circle(r_cx, icy, 10.5, Rgba::hex(0xFFFFFF, 0.08 * alpha));
            }
            c.draw_svg_icon(
                if inp.audio.mic_muted { SvgIcon::MicOff } else { SvgIcon::Mic },
                l_cx,
                icy,
                13.5,
                mic_col.fade(alpha),
            );
            c.draw_line(
                wr.x + half,
                wr.y + 8.5,
                wr.x + half,
                wr.y + wr.h - 8.5,
                1.0,
                Rgba::hex(0xFFFFFF, 0.12 * alpha),
            );
            c.draw_svg_icon(
                if inp.system.caffeine_on { SvgIcon::CoffeeFilled } else { SvgIcon::Coffee },
                r_cx,
                icy,
                13.5,
                caf_col.fade(alpha),
            );

            hits.push(HitTargetAlias { rect: hit_l, action: UiAction::QuickMicMute });
            hits.push(HitTargetAlias { rect: hit_r, action: UiAction::QuickCaffeine });
        }
    }
}

pub(crate) type HitTargetAlias = crate::ui::HitTarget;

pub(crate) fn draw_compact_idle(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let cy = y + h * 0.5;

    // 1. Focus Liquid Bar mode (smooth satin fill!)
    if let Some(pv) = inp.focus.pill_view() {
        let f_col = if pv.is_break { pal.emerald } else { pal.accent };
        if inp.cfg.focus_pill_liquid_bar && !pv.finished {
            let prog = pv.remaining_fraction().clamp(0.0, 1.0);
            let pad = 3.0;
            let ix = x + pad;
            let iy = inp.notch_y + pad;
            let iw = (w - pad * 2.0).max(8.0);
            let ih = (inp.notch_h - pad * 2.0).max(6.0);
            let ir = (inp.radius - pad).max(3.0).min(ih * 0.5);

            c.fill_rr(ix, iy, iw, ih, ir, Rgba::hex(0xFFFFFF, 0.07 * alpha));
            let fill_w = (iw * prog).max(0.0);
            if fill_w > 1.0 {
                c.push_clip(ix, iy, fill_w, ih);
                c.fill_linear_rr(
                    ix,
                    iy,
                    iw,
                    ih,
                    ir,
                    false,
                    &[
                        (0.0, f_col.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14).fade(alpha)),
                        (1.0, f_col.mix(Rgba::hex(0x000000, 1.0), 0.10).fade(alpha)),
                    ],
                );
                c.pop_clip();
                if prog > 0.04 && prog < 0.96 {
                    c.draw_line(
                        ix + fill_w,
                        iy + 1.5,
                        ix + fill_w,
                        iy + ih - 1.5,
                        1.2,
                        Rgba::hex(0xFFFFFF, 0.55 * alpha),
                    );
                }
            }
        } else {
            let lbl = if pv.finished {
                format!("DONE · +{}M", pv.duration_mins())
            } else {
                pv.formatted()
            };
            c.fill_circle(x + 15.0, cy, 3.2, f_col.fade(alpha));
            c.draw_text(&lbl, &f.mono_12_semi, x + 22.0, y - 0.5, w - 34.0, h, pal.text_primary.fade(alpha), align_center(), None);
        }
        hits.push(HitTargetAlias {
            rect: Rect::new(x, inp.notch_y, w, inp.notch_h),
            action: UiAction::ExpandToTab(TabId::Focus),
        });
        return;
    }

    // 3. Minimal stealth line
    if inp.cfg.idle_style == crate::config::IdleStyle::MinimalBar {
        let bar_w = (w * 0.42).clamp(24.0, 56.0);
        c.fill_rr(x + (w - bar_w) * 0.5, cy - 1.5, bar_w, 3.0, 1.5, Rgba::hex(0xFFFFFF, 0.34 * alpha));
        hits.push(HitTargetAlias {
            rect: Rect::new(x, inp.notch_y, w, inp.notch_h),
            action: UiAction::ExpandToTab(inp.active_tab),
        });
        return;
    }

    // 4. Split Dual mode handles Awake/Mic badges in the right wing; single pill shows them on the flanks
    let show_flank_badges = !inp.cfg.corner_style.is_split_dual();
    let show_caf = show_flank_badges && inp.system.caffeine_on;
    let show_mic = show_flank_badges && inp.audio.mic_muted;

    if show_caf {
        let cr = Rect::new(x + 5.0, y + 3.0, h - 6.0, h - 6.0);
        let hov = is_hovered(inp, cr);
        if hov {
            c.fill_circle(cr.x + cr.w * 0.5, cy, (cr.w * 0.5).max(9.0), pal.amber.with_alpha(0.18 * alpha));
        }
        c.draw_svg_icon(SvgIcon::CoffeeFilled, cr.x + cr.w * 0.5, cy, 13.5, pal.amber.fade(alpha));
        hits.push(HitTargetAlias { rect: cr, action: UiAction::QuickCaffeine });
    }

    if show_mic {
        let bd = (h - 6.0).clamp(18.0, 24.0);
        let br = bd * 0.5;
        let mx = x + w - 5.0 - bd;
        let mr = Rect::new(mx, cy - br, bd, bd);
        let hov = is_hovered(inp, mr);
        let core = if hov {
            Rgba::hex(0x4E1222, 0.96 * alpha)
        } else {
            Rgba::hex(0x360C16, 0.95 * alpha)
        };
        c.fill_circle(mx + br, cy, br, core);
        c.stroke_circle(mx + br, cy, br, 0.85, pal.danger.with_alpha(0.35 * alpha));
        c.draw_svg_icon(SvgIcon::MicOff, mx + br, cy, 12.0, pal.danger.fade(alpha));
        hits.push(HitTargetAlias { rect: mr, action: UiAction::QuickMicMute });
    }

    let left_pad = if show_caf { h + 2.0 } else { 10.0 };
    let right_pad = if show_mic { h + 2.0 } else { 10.0 };
    let tx = x + left_pad;
    let tw = (w - left_pad - right_pad).max(36.0);

    match inp.cfg.idle_style {
        crate::config::IdleStyle::SystemPulse => {
            let txt = format!("CPU {:.0}%  ·  RAM {:.0}%", inp.system.cpu_pct, inp.system.ram_pct);
            c.draw_text(&txt, &f.mono_11_semi, tx, y - 0.5, tw, h, pal.text_primary.fade(alpha), align_center(), None);
        }
        crate::config::IdleStyle::ClockDate => {
            let now = Local::now();
            let fmt = if inp.cfg.use_24h_clock { "%H:%M  %a %d %b" } else { "%I:%M %p  %a %d %b" };
            let txt = now.format(fmt).to_string().trim_start_matches('0').to_string();
            c.draw_text(&txt, &f.mono_11_semi, tx, y - 0.5, tw, h, pal.text_primary.fade(alpha), align_center(), None);
        }
        _ => {
            let now = Local::now();
            let fmt = match (inp.cfg.use_24h_clock, inp.cfg.show_clock_seconds) {
                (true, true) => "%H:%M:%S",
                (true, false) => "%H:%M",
                (false, true) => "%I:%M:%S",
                (false, false) => "%I:%M",
            };
            let txt = now.format(fmt).to_string().trim_start_matches('0').to_string();
            c.draw_text(&txt, &f.mono_12_semi, tx, y - 0.5, tw, h, pal.text_primary.fade(alpha), align_center(), None);
        }
    }

    hits.push(HitTargetAlias {
        rect: Rect::new(x, inp.notch_y, w, inp.notch_h),
        action: UiAction::ExpandToTab(inp.active_tab),
    });
}

pub(crate) fn draw_compact_media(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let dim = if inp.media.is_playing { 1.0 } else { 0.65 };

    // Subtle album-art ambient glow clipped strictly inside the rounded pill
    if let Some((r, g, b)) = inp.media.art_tint {
        let glow_a = if inp.media.is_playing { 0.22 } else { 0.10 };
        c.fill_radial_rr(
            x,
            inp.notch_y,
            w,
            inp.notch_h,
            inp.radius,
            x + 18.0,
            y + h * 0.5,
            52.0,
            Rgba::new(r, g, b, glow_a * alpha),
            Rgba::new(r, g, b, 0.0),
        );
    }

    // Concentric album art thumbnail
    let art_sz = (h - 10.0).clamp(18.0, 22.0).round();
    let art_pad = ((h - art_sz) * 0.5).round();
    let art_x = x + (art_pad + 1.5).max(5.5);
    let art_y = y + art_pad;
    let art_r = if inp.cfg.corner_style.is_bezel_merged() {
        (art_sz * 0.28).clamp(4.0, 6.0)
    } else {
        (inp.radius - art_pad).clamp(5.0, art_sz * 0.5)
    };
    let art_rect = Rect::new(art_x, art_y, art_sz, art_sz);
    let art_hov = is_hovered(inp, art_rect);

    if !c.draw_rounded_art_rect(art_x, art_y, art_sz, art_sz, art_r, alpha) {
        c.fill_rr(art_x, art_y, art_sz, art_sz, art_r, pal.bg_card.fade(alpha));
        c.draw_svg_icon(SvgIcon::Music, art_x + art_sz * 0.5, art_y + art_sz * 0.5, 11.0, pal.accent.fade(alpha));
    }
    c.stroke_rr(art_x, art_y, art_sz, art_sz, art_r, 0.8, Rgba::hex(0xFFFFFF, 0.16 * alpha));
    if art_hov {
        c.fill_rr(art_x, art_y, art_sz, art_sz, art_r, Rgba::hex(0x000000, 0.55 * alpha));
        c.draw_svg_icon(
            if inp.media.is_playing { SvgIcon::Pause } else { SvgIcon::Play },
            art_x + art_sz * 0.5,
            art_y + art_sz * 0.5,
            10.5,
            Rgba::hex(0xFFFFFF, 0.96 * alpha),
        );
    }
    hits.push(HitTargetAlias { rect: art_rect, action: UiAction::MediaPlayPause });

    // Right EQ bars
    let is_compact = inp.cfg.scale == NotchScale::Compact;
    let eq_w = if is_compact { 14.0 } else { 23.0 };
    let eq_x = x + w - eq_w - 11.0;
    let bar_col = if inp.media.is_app_muted {
        pal.danger.fade(alpha)
    } else {
        pal.accent.fade(alpha * dim)
    };
    if inp.media.is_live_stream && inp.media.is_playing {
        c.fill_circle(eq_x + eq_w * 0.5, y + h * 0.5, 3.4, pal.danger.fade(alpha));
    } else if is_compact {
        let lvls = if inp.media.is_playing && !inp.media.is_app_muted {
            [inp.audio.eq_bars[0], inp.audio.eq_bars[2], inp.audio.eq_bars[4]]
        } else {
            [0.10; 3]
        };
        draw_eq_bars(c, eq_x, y + h * 0.5, 2.3, 4.6, 12.0, &lvls, bar_col);
    } else {
        let lvls = if inp.media.is_playing && !inp.media.is_app_muted {
            inp.audio.eq_bars
        } else {
            [0.10; 5]
        };
        draw_eq_bars(c, eq_x, y + h * 0.5, 2.3, 4.5, 13.0, &lvls, bar_col);
    }

    let has_prog = !inp.media.is_live_stream && inp.media.duration_secs > 1.0;
    let title_x = art_x + art_sz + 8.5;
    let title_w = (eq_x - title_x - 8.5).max(20.0);
    let title_y = if has_prog { y - 2.0 } else { y - 0.5 };
    if inp.cfg.scale == NotchScale::Wide && !inp.media.artist.is_empty() {
        let combined = format!("{}  ·  {}", inp.media.title, inp.media.artist);
        c.draw_text(&combined, &f.ui_12, title_x, title_y, title_w, h, pal.text_primary.fade(alpha * dim), align_left(), f.ellipsis_ui_12.as_ref());
    } else {
        c.draw_text(&inp.media.title, &f.ui_12, title_x, title_y, title_w, h, pal.text_primary.fade(alpha * dim), align_left(), f.ellipsis_ui_12.as_ref());
    }

    // Floated 1.5px track progress filament strictly under title
    if has_prog {
        let prog = (inp.media.live_position_secs() / inp.media.duration_secs).clamp(0.0, 1.0) as f32;
        let by = inp.notch_y + inp.notch_h - 4.6;
        c.fill_rr(title_x, by, title_w, 1.5, 0.75, Rgba::hex(0xFFFFFF, 0.11 * alpha));
        if prog > 0.005 {
            c.fill_rr(title_x, by, (title_w * prog).max(3.0), 1.5, 0.75, bar_col.with_alpha(0.82 * alpha));
        }
    }

    hits.push(HitTargetAlias {
        rect: Rect::new(x, inp.notch_y, w, inp.notch_h),
        action: UiAction::ExpandToTab(TabId::Media),
    });
}

pub(crate) fn draw_compact_live_match(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let cy = y + h * 0.5;
    if let Some(ref lv) = inp.sport.live_match {
        c.fill_circle(x + 13.0, cy, 3.2, pal.emerald.fade(alpha));
        let score = format!("{}  {} - {}  {}", lv.home_abbr, lv.home_score, lv.away_score, lv.away_abbr);
        c.draw_text(&score, &f.mono_11_semi, x + 20.0, y - 0.5, w - 58.0, h, pal.text_primary.fade(alpha), align_center(), None);
        let clk = lv.live_clock_badge();
        c.draw_text(&clk, &f.mono_10, x + w - 38.0, y - 0.5, 30.0, h, pal.emerald.fade(alpha), align_right(), None);
    }
    hits.push(HitTargetAlias { rect: Rect::new(x, y, w, h), action: UiAction::ExpandToTab(TabId::Sport) });
}

pub(crate) fn draw_compact_matchday(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let cy = y + h * 0.5;
    if let Some(nm) = inp.sport.upcoming.first() {
        let key = sport_logo_key(&inp.sport.league_slug, &nm.home_id);
        if !c.draw_sport_logo(&key, x + 9.0, cy - 8.0, 16.0, alpha) {
            c.draw_svg_icon(SvgIcon::Sport, x + 16.0, cy, 13.0, pal.accent.fade(alpha));
        }
        let txt = nm.compact_matchday_pill(inp.cfg.use_24h_clock);
        c.draw_text(&txt, &f.ui_11, x + 28.0, y - 0.5, w - 38.0, h, pal.text_primary.fade(alpha), align_center(), f.ellipsis_ui_11.as_ref());
    }
    hits.push(HitTargetAlias { rect: Rect::new(x, y, w, h), action: UiAction::ExpandToTab(TabId::Sport) });
}

pub(crate) fn draw_compact_goal(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    c.fill_rr(x + 1.0, y + 1.0, (w - 2.0).max(1.0), (h - 2.0).max(1.0), (inp.radius - 1.0).max(2.0), pal.emerald.with_alpha(0.22 * alpha));
    let txt = inp.sport.goal_flash.as_deref().unwrap_or("GOAL!");
    c.draw_text(txt, &f.ui_12, x + 12.0, y - 0.5, w - 24.0, h, pal.text_primary.fade(alpha), align_center(), f.ellipsis_ui_12.as_ref());
    hits.push(HitTargetAlias { rect: Rect::new(x, y, w, h), action: UiAction::ExpandToTab(TabId::Sport) });
}

pub(crate) fn draw_compact_volume(c: &DrawCanvas<'_>, inp: &UiFrameInput<'_>, f: &FontSet, alpha: f32) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let cy = y + h * 0.5;
    let muted = inp.audio.muted;
    let ico = if muted { SvgIcon::VolumeMute } else { SvgIcon::Volume2 };
    let ico_col = if muted { pal.danger } else { pal.text_primary };
    c.draw_svg_icon(ico, x + 17.0, cy, 14.5, ico_col.fade(alpha));

    let pct = if muted { 0.0 } else { inp.audio.volume.clamp(0.0, 1.0) };
    let bar_x = x + 32.0;
    let bar_w = (w - 76.0).max(40.0);
    let bh = 5.0;
    c.fill_rr(bar_x, cy - bh * 0.5, bar_w, bh, bh * 0.5, pal.track_bg.fade(alpha));
    if pct > 0.005 {
        c.fill_rr(bar_x, cy - bh * 0.5, (bar_w * pct).max(bh), bh, bh * 0.5, pal.accent.fade(alpha));
    }

    let lbl = if muted {
        "MUTE".to_string()
    } else {
        format!("{}%", (pct * 100.0).round() as u32)
    };
    c.draw_text(&lbl, &f.mono_11_semi, bar_x + bar_w + 6.0, y - 0.5, 34.0, h, pal.text_secondary.fade(alpha), align_right(), None);
}

pub(crate) fn draw_compact_reminder(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    let cy = y + h * 0.5;
    c.fill_rr(x + 1.0, y + 1.0, (w - 2.0).max(1.0), (h - 2.0).max(1.0), (inp.radius - 1.0).max(2.0), pal.amber.with_alpha(0.14 * alpha));
    c.draw_svg_icon(SvgIcon::Bell, x + 16.0, cy, 13.0, pal.amber.fade(alpha));
    let txt = inp.sport.active_reminder.as_deref().unwrap_or("Match starting soon");
    c.draw_text(txt, &f.ui_11, x + 28.0, y - 0.5, w - 58.0, h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_11.as_ref());
    let close_r = Rect::new(x + w - 28.0, y + 4.0, 22.0, h - 8.0);
    let c_hov = is_hovered(inp, close_r);
    let c_prs = is_pressed(inp, UiAction::SportDismissReminder);
    if c_hov || c_prs {
        c.fill_circle(close_r.x + close_r.w * 0.5, cy, 9.0, Rgba::hex(0xFFFFFF, 0.12 * alpha));
    }
    c.draw_svg_icon(SvgIcon::Close, close_r.x + close_r.w * 0.5, cy, 11.0, pal.text_secondary.fade(alpha));
    hits.push(HitTargetAlias { rect: close_r, action: UiAction::SportDismissReminder });
    hits.push(HitTargetAlias { rect: Rect::new(x, y, w - 30.0, h), action: UiAction::ExpandToTab(TabId::Sport) });
}

pub(crate) fn draw_compact_dropzone(c: &DrawCanvas<'_>, inp: &UiFrameInput<'_>, f: &FontSet, alpha: f32) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let y = inp.notch_y;
    let w = inp.notch_w;
    let h = inp.notch_h;
    c.fill_rr(x + 2.0, y + 2.0, (w - 4.0).max(1.0), (h - 4.0).max(1.0), (inp.radius - 2.0).max(2.0), pal.accent.with_alpha(0.16 * alpha));
    c.draw_svg_icon(SvgIcon::Shelf, x + 22.0, y + h * 0.5, 15.0, pal.accent.fade(alpha));
    c.draw_text("Drop files onto RustyNotch Shelf", &f.ui_12, x + 36.0, y - 0.5, w - 46.0, h, pal.text_primary.fade(alpha), align_center(), None);
}

/// Non-intrusive, one-time 60-second GitHub Star prompt banner inside the collapsed Dynamic Island pill.
/// Strictly local, zero telemetry, smooth vertical glide-in, warm brushed-copper accents matching the logo.
pub(crate) fn draw_compact_star_prompt(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    alpha: f32,
    hits: &mut Vec<HitTargetAlias>,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let is_bezel = inp.cfg.corner_style.is_bezel_merged();
    let ear = if is_bezel {
        crate::config::bezel_ear_radius(inp.notch_h, inp.expand_t)
    } else {
        0.0
    };

    let t = inp.star_prompt_t.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(2);
    let a = alpha * eased;
    if a <= 0.01 {
        return;
    }

    // Warm brushed-copper brand signature glow (harmonizes with Option 2 Chiseled Notch Horizon icon)
    let copper = Rgba::hex(0xE87A35, 1.0);
    let copper_hi = Rgba::hex(0xF59E56, 1.0);
    if is_bezel {
        c.fill_bezel_notch(x, inp.notch_y, w, inp.notch_h, inp.radius, ear, copper.with_alpha(0.11 * a));
        c.stroke_bezel_notch(x, inp.notch_y, w, inp.notch_h, inp.radius, ear, 0.9, copper_hi.with_alpha(0.36 * a));
    } else {
        c.fill_rr(
            x + 0.5,
            inp.notch_y + 0.5,
            (w - 1.0).max(1.0),
            (inp.notch_h - 1.0).max(1.0),
            (inp.radius - 0.5).max(2.0),
            copper.with_alpha(0.11 * a),
        );
        c.stroke_rr(
            x + 0.5,
            inp.notch_y + 0.5,
            (w - 1.0).max(1.0),
            (inp.notch_h - 1.0).max(1.0),
            (inp.radius - 0.5).max(1.0),
            0.9,
            copper_hi.with_alpha(0.36 * a),
        );
    }

    c.push_clip(x + 2.0, inp.notch_y + 1.0, (w - 4.0).max(1.0), (inp.notch_h - 2.0).max(1.0));
    let slide_dy = (1.0 - eased) * 6.0;
    let cy = y + h * 0.5 + slide_dy;

    // Left luminous copper star badge
    let badge_r = ((h - 10.0) * 0.5).clamp(9.0, 11.5);
    let icx = (x + 8.0 + badge_r).round();
    let icy = cy.round();
    c.fill_circle(icx, icy, badge_r, copper.with_alpha(0.22 * a));
    c.stroke_circle(icx, icy, badge_r, 0.85, copper_hi.with_alpha(0.42 * a));
    c.draw_svg_icon(SvgIcon::Star, icx, icy - 0.3, 12.0, copper_hi.fade(a));

    // Far-right dismiss button
    let close_sz = 22.0;
    let close_r = Rect::new(x + w - close_sz - 7.0, cy - close_sz * 0.5, close_sz, close_sz);
    let c_hov = is_hovered(inp, close_r);
    let c_prs = is_pressed(inp, UiAction::StarPromptDismiss);
    if c_hov || c_prs {
        c.fill_circle(close_r.x + close_r.w * 0.5, cy, 9.5, Rgba::hex(0xFFFFFF, 0.13 * a));
    }
    c.draw_svg_icon(
        SvgIcon::Close,
        close_r.x + close_r.w * 0.5,
        cy,
        10.5,
        if c_hov { pal.text_primary } else { pal.text_secondary }.fade(a),
    );
    hits.push(HitTargetAlias {
        rect: close_r,
        action: UiAction::StarPromptDismiss,
    });

    // Primary CTA pill: "Star on GitHub"
    let cta_w = 114.0;
    let cta_h = (h - 10.0).clamp(22.0, 24.0);
    let cta_r = Rect::new(close_r.x - cta_w - 6.0, cy - cta_h * 0.5, cta_w, cta_h);
    let b_hov = is_hovered(inp, cta_r);
    let b_prs = is_pressed(inp, UiAction::StarPromptOpenGitHub);
    let btn_bg = if b_prs {
        copper
    } else if b_hov {
        copper_hi
    } else {
        Rgba::hex(0xED8740, 1.0)
    };
    c.fill_rr(cta_r.x, cta_r.y, cta_r.w, cta_r.h, cta_h * 0.5, btn_bg.fade(a));
    let btn_ink = Rgba::hex(0x0B0C10, 1.0);
    c.draw_svg_icon(SvgIcon::Star, cta_r.x + 14.0, cy - 0.3, 11.0, btn_ink.fade(a));
    c.draw_text(
        "Star on GitHub",
        &f.ui_11,
        cta_r.x + 22.0,
        cta_r.y - 0.5,
        cta_r.w - 26.0,
        cta_r.h,
        btn_ink.fade(a),
        align_center(),
        None,
    );
    hits.push(HitTargetAlias {
        rect: cta_r,
        action: UiAction::StarPromptOpenGitHub,
    });

    // Clean friendly message in the middle
    let msg_x = icx + badge_r + 8.0;
    let msg_w = (cta_r.x - msg_x - 8.0).max(40.0);
    c.draw_text(
        "Enjoying RustyNotch?",
        &f.ui_12,
        msg_x,
        y + slide_dy - 0.5,
        msg_w,
        h,
        pal.text_primary.fade(a),
        align_left(),
        f.ellipsis_ui_12.as_ref(),
    );

    c.pop_clip();
}

/// Universal Animated Dynamic-Island Notification Takeover:
/// Fills the entire collapsed pill cleanly (semantic icon badge + crisp message + subtle rim glow)
/// with smooth vertical glide & zero overlap against clock, media, or system pulse content.
pub(crate) fn draw_compact_toast(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    msg: &str,
    kind: ToastKind,
    alpha: f32,
    glide_t: f32,
) {
    let pal = inp.pal;
    let x = inp.notch_x;
    let opt_dy = if inp.cfg.corner_style.is_bezel_merged() { 1.0 } else { 0.0 };
    let y = inp.notch_y + opt_dy;
    let w = inp.notch_w;
    let h = inp.notch_h - opt_dy;
    let is_bezel = inp.cfg.corner_style.is_bezel_merged();
    let ear = if is_bezel {
        crate::config::bezel_ear_radius(inp.notch_h, inp.expand_t)
    } else {
        0.0
    };

    let (ico, tint) = toast_visual(kind, pal);

    // Subtle full-capsule ambient tint wash (clipped strictly to the pill silhouette)
    if is_bezel {
        c.fill_bezel_notch(x, inp.notch_y, w, inp.notch_h, inp.radius, ear, tint.with_alpha(0.11 * alpha));
        c.stroke_bezel_notch(x, inp.notch_y, w, inp.notch_h, inp.radius, ear, 0.9, tint.with_alpha(0.32 * alpha));
    } else {
        c.fill_rr(x + 0.5, inp.notch_y + 0.5, (w - 1.0).max(1.0), (inp.notch_h - 1.0).max(1.0), (inp.radius - 0.5).max(2.0), tint.with_alpha(0.11 * alpha));
        c.stroke_rr(x + 0.5, inp.notch_y + 0.5, (w - 1.0).max(1.0), (inp.notch_h - 1.0).max(1.0), (inp.radius - 0.5).max(1.0), 0.9, tint.with_alpha(0.32 * alpha));
    }

    // Smooth vertical micro-glide into place (clipped to pill bounds so entry/exit is silky!)
    c.push_clip(x + 2.0, inp.notch_y + 1.0, (w - 4.0).max(1.0), (inp.notch_h - 2.0).max(1.0));
    let slide_dy = (1.0 - glide_t.clamp(0.0, 1.0)) * 5.0;
    let cy = y + h * 0.5 + slide_dy;

    let badge_d = (h - 9.0).clamp(18.0, 22.0);
    let badge_r = badge_d * 0.5;
    let gap = 7.5;
    let max_tw = (w - badge_d - gap - 22.0).max(30.0);
    let measured_tw = c.measure_text_width(msg, &f.ui_12).min(max_tw);
    let group_w = badge_d + gap + measured_tw;
    let gx = x + ((w - group_w) * 0.5).max(10.0);

    let icx = (gx + badge_r).round();
    let icy = cy.round();
    c.fill_circle(icx, icy, badge_r, tint.with_alpha(0.22 * alpha));
    c.stroke_circle(icx, icy, badge_r, 0.85, tint.with_alpha(0.38 * alpha));
    c.draw_svg_icon(ico, icx, icy, 12.0, tint.fade(alpha));

    c.draw_text(
        msg,
        &f.ui_12,
        gx + badge_d + gap,
        y + slide_dy - 0.5,
        max_tw,
        h,
        pal.text_primary.fade(alpha),
        align_left(),
        f.ellipsis_ui_12.as_ref(),
    );
    c.pop_clip();
}
