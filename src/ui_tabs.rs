//! Unified Velvet Frosted Dark expanded tab views:
//! Focus Studio, System Telemetry, File Shelf, Clipboard Vault, To-Do, Sport Matchday, and Settings.

use crate::compositor::{align_center, align_left, align_right, DrawCanvas, FontSet};
use crate::config::{AccentId, CornerStyle, IdleStyle, NotchScale, SplitWingMode, TabId, ThemeId};
use crate::focus::{tag_color_hex, FocusEngine};
use crate::sport::{sport_logo_key, CLUB_PRESETS};
use crate::svg_icons::SvgIcon;
use crate::system::dock_slot_icon_key;
use crate::theme::Rgba;
use crate::ui::{
    clips_visible_rows, draw_chip, draw_empty_state, draw_mini_toggle, draw_step_dots,
    draw_velvet_card, is_hovered, notes_visible_rows, quick_app_visible_slots,
    shelf_grid, tab_svg_icon, HitTarget, LayoutMetrics, Rect, UiAction, UiFrameInput,
};

// =============================================================================
// TAB 3: FOCUS STUDIO
// =============================================================================
pub(crate) fn draw_focus_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let gap = m.gap;
    let left_w = (body.w * 0.585).round();
    let left_r = Rect::new(body.x, body.y, left_w, body.h);
    let right_r = Rect::new(body.x + left_w + gap, body.y, (body.w - left_w - gap).max(120.0), body.h);

    // ---- LEFT CARD: Timer Chronograph ----
    draw_velvet_card(c, pal, left_r, m.cr, false, None, alpha);
    let pad = 12.0;
    let is_brk = inp.focus.is_break();
    let mode_col = if is_brk { pal.emerald } else { pal.accent };

    // Top controls: [Focus | Break] soft capsule + Tag pill + Bar + Bell
    let top_h = 24.0;
    let top_y = left_r.y + 10.0;
    let sw_w = 104.0;
    let sw_r = Rect::new(left_r.x + pad, top_y, sw_w, top_h);
    c.fill_rr(sw_r.x, sw_r.y, sw_r.w, sw_r.h, top_h * 0.5, pal.plate_bg.fade(alpha));

    let seg_w = (sw_w - 4.0) * 0.5;
    for (idx, (lbl, target_brk)) in [("Focus", false), ("Break", true)].iter().enumerate() {
        let sr = Rect::new(sw_r.x + 2.0 + idx as f32 * seg_w, sw_r.y + 2.0, seg_w, top_h - 4.0);
        let on = is_brk == *target_brk;
        if on {
            c.fill_rr(sr.x, sr.y, sr.w, sr.h, sr.h * 0.5, mode_col.fade(alpha));
        }
        c.draw_text(
            lbl,
            &f.ui_10,
            sr.x,
            sr.y - 0.5,
            sr.w,
            sr.h,
            if on { pal.text_on_accent } else { pal.text_secondary }.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget { rect: sr, action: UiAction::FocusSetMode(*target_brk) });
    }

    // Right side of top row: Bell circle + Bar pill + Tag pill
    let bell_r = Rect::new(left_r.x + left_r.w - pad - top_h, top_y, top_h, top_h);
    let bhov = is_hovered(inp, bell_r);
    c.fill_circle(
        bell_r.x + top_h * 0.5,
        bell_r.y + top_h * 0.5,
        top_h * 0.5,
        if bhov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha),
    );
    c.draw_svg_icon(
        if inp.cfg.focus_chime_enabled { SvgIcon::Bell } else { SvgIcon::BellOff },
        bell_r.x + top_h * 0.5,
        bell_r.y + top_h * 0.5,
        12.5,
        if inp.cfg.focus_chime_enabled { pal.text_primary } else { pal.text_muted }.fade(alpha),
    );
    hits.push(HitTarget { rect: bell_r, action: UiAction::FocusToggleChime });

    let mut next_right = bell_r.x - 6.0;
    if !m.is_compact() {
        let bar_w = 38.0;
        let bar_r = Rect::new(next_right - bar_w, top_y, bar_w, top_h);
        let on = inp.cfg.focus_pill_liquid_bar;
        let hov = is_hovered(inp, bar_r);
        c.fill_rr(
            bar_r.x,
            bar_r.y,
            bar_r.w,
            bar_r.h,
            top_h * 0.5,
            if on { mode_col.with_alpha(0.22) } else if hov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha),
        );
        c.draw_text("Bar", &f.ui_10, bar_r.x, bar_r.y - 0.5, bar_r.w, bar_r.h, if on { mode_col } else { pal.text_secondary }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: bar_r, action: UiAction::FocusTogglePillStyle });
        next_right = bar_r.x - 6.0;
    }

    let tag = inp.focus.current_tag();
    let tag_c = Rgba::hex(tag_color_hex(tag), 1.0);
    let tag_w = (c.measure_text_width(tag, &f.ui_10) + 22.0).clamp(52.0, (next_right - (sw_r.x + sw_r.w) - 8.0).max(52.0));
    let tag_r = Rect::new(next_right - tag_w, top_y, tag_w, top_h);
    let thov = is_hovered(inp, tag_r);
    c.fill_rr(tag_r.x, tag_r.y, tag_r.w, tag_r.h, top_h * 0.5, if thov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha));
    c.fill_circle(tag_r.x + 9.0, tag_r.y + top_h * 0.5, 3.0, tag_c.fade(alpha));
    c.draw_text(tag, &f.ui_10, tag_r.x + 15.0, tag_r.y - 0.5, tag_w - 20.0, top_h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_10.as_ref());
    hits.push(HitTarget { rect: tag_r, action: UiAction::FocusCycleTag });

    // Hero countdown + status/ETA
    let time_str = inp.focus.formatted();
    let fmt_hero = if inp.focus.remaining_secs >= 3600 { &f.focus_hero_hms } else { &f.focus_hero };
    let hero_y = top_y + top_h + (if m.is_compact() { 8.0 } else { 14.0 });
    c.draw_text(&time_str, fmt_hero, left_r.x + pad, hero_y, left_r.w - pad * 2.0, 44.0, pal.text_primary.fade(alpha), align_center(), None);

    let sub_txt = if inp.focus.finished {
        format!("Session complete · +{}m logged", inp.focus.duration_mins())
    } else if inp.focus.running {
        format!(
            "{} · Ends {}",
            if is_brk { "On break" } else { tag },
            inp.focus.eta_formatted(inp.cfg.use_24h_clock)
        )
    } else if inp.focus.has_elapsed() {
        format!("Paused · {}m target", inp.focus.duration_mins())
    } else {
        format!("{} · Scroll or drag to adjust", tag)
    };
    c.draw_text(
        &sub_txt,
        &f.ui_11_reg,
        left_r.x + pad,
        hero_y + 44.0,
        left_r.w - pad * 2.0,
        16.0,
        if inp.focus.running { mode_col } else { pal.text_muted }.fade(alpha),
        align_center(),
        f.ellipsis_ui_11.as_ref(),
    );

    // Interactive Duration / Progress Velvet Slider
    let bot_h = 28.0;
    let bot_y = left_r.y + left_r.h - bot_h - 10.0;
    let sl_cy = bot_y - 16.0;
    let sl_x = left_r.x + pad + 2.0;
    let sl_w = (left_r.w - pad * 2.0 - 4.0).max(80.0);
    let sl_hit = Rect::new(sl_x - 4.0, sl_cy - 10.0, sl_w + 8.0, 20.0);
    let sl_frac = if inp.focus.running || inp.focus.has_elapsed() {
        inp.focus.progress()
    } else {
        inp.focus.wheel_fraction()
    };
    c.draw_velvet_slider(
        sl_x,
        sl_cy,
        sl_w,
        sl_frac,
        mode_col,
        pal.track_bg,
        inp.dragging_focus_wheel || (!inp.focus.running && is_hovered(inp, sl_hit)),
        alpha,
    );
    if !inp.focus.running && !inp.focus.has_elapsed() {
        hits.push(HitTarget { rect: sl_hit, action: UiAction::FocusWheelDrag });
    }

    // Bottom Actions Row
    let cta_w = if m.is_compact() { 76.0 } else { 88.0 };
    let cta_r = Rect::new(left_r.x + left_r.w - pad - cta_w, bot_y, cta_w, bot_h);
    let cta_lbl = if inp.focus.finished {
        "Again"
    } else if inp.focus.running {
        "Pause"
    } else if inp.focus.has_elapsed() {
        "Resume"
    } else {
        "Start"
    };
    let cta_act = if inp.focus.finished { UiAction::FocusStartFresh } else { UiAction::FocusToggle };
    draw_chip(c, inp, f, cta_r, cta_lbl, true, alpha, hits, cta_act);

    let left_area_w = (cta_r.x - (left_r.x + pad) - 8.0).max(80.0);
    if inp.focus.running || inp.focus.has_elapsed() || inp.focus.finished {
        let mut btns: Vec<(&str, UiAction)> = vec![("+5m", UiAction::FocusExtend(5))];
        if inp.focus.can_log_early() {
            btns.push(("Save", UiAction::FocusLogEarly));
        }
        btns.push(("Reset", UiAction::FocusReset));
        let bgap = 6.0;
        let bw = ((left_area_w - bgap * (btns.len() as f32 - 1.0)) / btns.len() as f32).min(66.0);
        for (i, (lbl, act)) in btns.iter().enumerate() {
            let br = Rect::new(left_r.x + pad + i as f32 * (bw + bgap), bot_y, bw, bot_h);
            draw_chip(c, inp, f, br, lbl, false, alpha, hits, *act);
        }
    } else {
        let presets = inp.focus.presets();
        let bgap = 5.0;
        let bw = ((left_area_w - bgap * (presets.len() as f32 - 1.0)) / presets.len() as f32).max(28.0);
        let cur_m = inp.focus.duration_mins();
        for (i, &pm) in presets.iter().enumerate() {
            let br = Rect::new(left_r.x + pad + i as f32 * (bw + bgap), bot_y, bw, bot_h);
            let on = cur_m == pm;
            let hov = is_hovered(inp, br);
            c.fill_rr(
                br.x,
                br.y,
                br.w,
                br.h,
                bot_h * 0.5,
                if on { mode_col.with_alpha(0.22) } else if hov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha),
            );
            c.draw_text(
                &format!("{}m", pm),
                &f.ui_10,
                br.x,
                br.y - 0.5,
                br.w,
                br.h,
                if on { mode_col } else { pal.text_secondary }.fade(alpha),
                align_center(),
                None,
            );
            hits.push(HitTarget { rect: br, action: UiAction::FocusPreset(pm) });
        }
    }

    // ---- RIGHT CARD: Today Goal Ring + 7-Day Capsule Bars ----
    draw_velvet_card(c, pal, right_r, m.cr, false, None, alpha);
    let today_sum = inp.focus.today_summary();
    let goal_m = inp.cfg.focus_daily_goal_mins.max(30);
    let goal_pct = (today_sum.total_mins as f32 / goal_m as f32).clamp(0.0, 1.0);
    let streak = inp.focus.streak_days();

    c.draw_text("Today", &f.ui_12, right_r.x + pad, top_y, 70.0, 22.0, pal.text_secondary.fade(alpha), align_left(), None);
    let goal_lbl = format!("Goal {}h", goal_m / 60);
    let goal_w = 56.0;
    let goal_r = Rect::new(right_r.x + right_r.w - pad - goal_w, top_y, goal_w, 22.0);
    draw_chip(c, inp, f, goal_r, &goal_lbl, false, alpha, hits, UiAction::FocusCycleGoal);

    // Compact Today ring + stats
    let ring_r = if m.is_compact() { 18.0 } else { 21.0 };
    let ring_cx = right_r.x + pad + ring_r + 2.0;
    let ring_cy = top_y + 26.0 + ring_r + 2.0;
    c.stroke_circle(ring_cx, ring_cy, ring_r, 3.2, pal.track_bg.fade(alpha));
    if goal_pct > 0.01 {
        let rc = if goal_pct >= 1.0 { pal.emerald } else { pal.accent };
        c.draw_arc_progress(ring_cx, ring_cy, ring_r, goal_pct, 3.4, rc.fade(alpha));
    }
    c.draw_text(
        &format!("{}%", (goal_pct * 100.0).round() as u32),
        &f.mono_10,
        ring_cx - ring_r,
        ring_cy - 8.0,
        ring_r * 2.0,
        16.0,
        pal.text_primary.fade(alpha),
        align_center(),
        None,
    );

    let sx = ring_cx + ring_r + 12.0;
    let sw = (right_r.x + right_r.w - sx - pad).max(60.0);
    let hum = FocusEngine::format_minutes_human(today_sum.total_mins);
    c.draw_text(&hum, &f.ui_14_bold, sx, ring_cy - 18.0, sw, 20.0, pal.text_primary.fade(alpha), align_left(), None);
    let st_lbl = if streak > 0 {
        format!("{}d streak", streak)
    } else {
        format!("{} sprints", today_sum.sessions.len())
    };
    c.draw_text(&st_lbl, &f.ui_11, sx, ring_cy + 3.0, sw, 16.0, if streak > 0 { pal.emerald } else { pal.text_muted }.fade(alpha), align_left(), None);

    // 7-Day Vertical Capsule Bar Chart
    let days = inp.focus.last_7_days();
    let max_m = days.iter().map(|d| d.2).max().unwrap_or(60).max(goal_m);
    let chart_top = ring_cy + ring_r + 16.0;
    let chart_bot = right_r.y + right_r.h - 24.0;
    let chart_h = (chart_bot - chart_top).max(28.0);
    let col_w = (right_r.w - pad * 2.0) / 7.0;
    let bar_w = if m.is_compact() { 9.0 } else { 11.0 };

    // Subtle dashed goal guide
    let goal_y = chart_bot - (goal_m as f32 / max_m as f32).clamp(0.0, 1.0) * chart_h;
    let mut gx = right_r.x + pad;
    while gx + 4.0 < right_r.x + right_r.w - pad {
        c.draw_line(gx, goal_y, gx + 3.5, goal_y, 1.0, Rgba::hex(0xFFFFFF, 0.10 * alpha));
        gx += 8.0;
    }

    for (i, (_, short_d, mins)) in days.iter().enumerate() {
        let cx = right_r.x + pad + (i as f32 + 0.5) * col_w;
        let bx = cx - bar_w * 0.5;
        let is_today = i == 6;
        let met = *mins >= goal_m;
        // Track capsule
        c.fill_rr(bx, chart_top, bar_w, chart_h, bar_w * 0.5, Rgba::hex(0xFFFFFF, 0.055 * alpha));
        if *mins > 0 {
            let bh = ((*mins as f32 / max_m as f32) * chart_h).clamp(bar_w, chart_h);
            let col = if met {
                pal.emerald
            } else if is_today {
                pal.accent
            } else {
                Rgba::hex(0xFFFFFF, 0.34)
            };
            c.fill_rr(bx, chart_bot - bh, bar_w, bh, bar_w * 0.5, col.fade(alpha));
        }
        let d_ch = short_d.chars().next().unwrap_or('D').to_string();
        c.draw_text(
            &d_ch,
            &f.mono_10,
            cx - 10.0,
            chart_bot + 4.0,
            20.0,
            14.0,
            if is_today { pal.text_primary } else { pal.text_muted }.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget {
            rect: Rect::new(cx - col_w * 0.5, chart_top, col_w, chart_h + 18.0),
            action: UiAction::FocusDayBar(i as u8),
        });
    }
}

// =============================================================================
// TAB 4: SYSTEM TELEMETRY — Onyx's Cleaner 4-Gauge Deck in Unified Velvet Craft
// =============================================================================
pub fn app_picker_grid(scale: crate::config::NotchScale) -> (usize, usize) {
    match scale {
        crate::config::NotchScale::Compact => (3, 2),
        crate::config::NotchScale::Standard => (3, 3),
        crate::config::NotchScale::Wide => (4, 3),
    }
}

pub(crate) fn draw_system_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    if let Some(slot_idx) = inp.app_picker_slot {
        draw_app_picker(c, inp, f, m, body, slot_idx, alpha, hits);
        return;
    }

    let pal = inp.pal;
    let gap = m.gap;
    let dock_h = if m.is_compact() { 34.0 } else { 38.0 };
    let gauges_h = (body.h - dock_h - gap).max(96.0);

    let cw = (body.w - gap * 3.0) / 4.0;
    let cpu_col = Rgba::hex(0x7C8BFF, 1.0);
    let mem_col = Rgba::hex(0x22E3F2, 1.0);
    let dsk_col = Rgba::hex(0xF7AB28, 1.0);
    let gpu_col = Rgba::hex(0xB975FF, 1.0);

    let mem_sub = format!("{:.0} / {:.0} GB", inp.system.ram_used_gb, inp.system.ram_total_gb);
    let dsk_sub = format!("{} {:.0} GB", inp.system.disk_drive, inp.system.disk_free_gb);
    let gpu_pct = inp.system.gpu_util_pct.unwrap_or(0) as f32;
    let gpu_sub = match (inp.system.gpu_temp_c, inp.system.gpu_vram_used_gb, inp.system.gpu_vram_total_gb) {
        (Some(tc), Some(u), Some(t)) if t > 0.1 => format!("{}°C · {:.1}/{:.0}G", tc, u, t),
        (Some(tc), _, _) => format!("{}°C", tc),
        _ => "Active".to_string(),
    };

    type GaugeItem<'a> = (&'a str, f32, &'a str, Rgba, SvgIcon, Option<f32>);
    let items: [GaugeItem<'_>; 4] = [
        ("CPU", (inp.sys_rings[0] / 100.0).clamp(0.0, 1.0), "Usage", cpu_col, SvgIcon::Cpu, None),
        ("Memory", (inp.sys_rings[1] / 100.0).clamp(0.0, 1.0), &mem_sub, mem_col, SvgIcon::Memory, None),
        ("Storage", (inp.sys_rings[2] / 100.0).clamp(0.0, 1.0), &dsk_sub, dsk_col, SvgIcon::Drive, None),
        (
            "GPU",
            ((inp.sys_rings[3] / 100.0).max(gpu_pct / 100.0)).clamp(0.0, 1.0),
            &gpu_sub,
            gpu_col,
            SvgIcon::Gpu,
            match (inp.system.gpu_vram_used_gb, inp.system.gpu_vram_total_gb) {
                (Some(u), Some(t)) if t > 0.1 => Some((u / t).clamp(0.0, 1.0)),
                _ => None,
            },
        ),
    ];

    for (i, (title, frac, sub, col, ico, vram_bar)) in items.iter().enumerate() {
        let cr = Rect::new(body.x + i as f32 * (cw + gap), body.y, cw, gauges_h);
        draw_velvet_card(c, pal, cr, m.cr, false, None, alpha);

        let cx = cr.x + cr.w * 0.5;
        c.draw_text(title, &f.ui_11, cr.x + 8.0, cr.y + 8.0, cr.w - 16.0, 16.0, col.fade(alpha), align_center(), None);

        let rad = (gauges_h * 0.24).clamp(21.0, 30.0);
        let rcy = cr.y + gauges_h * 0.51;
        let start_rad = 135.0_f32.to_radians();
        let full_sweep = 270.0_f32.to_radians();
        c.draw_arc_span(cx, rcy, rad, start_rad, full_sweep, 4.0, Rgba::hex(0xFFFFFF, 0.08 * alpha));
        let sweep = (frac.clamp(0.0, 1.0) * full_sweep).max(0.12);
        c.draw_arc_span(cx, rcy, rad, start_rad, sweep, 4.2, col.fade(alpha));

        // Clean percentage centered inside ring + subtle icon whisper above/below
        let pct_txt = format!("{}%", (frac.clamp(0.0, 1.0) * 100.0).round() as u32);
        c.draw_text(&pct_txt, &f.ui_14_bold, cx - rad, rcy - 10.0, rad * 2.0, 20.0, pal.text_primary.fade(alpha), align_center(), None);
        let _ = ico;

        let sub_y = cr.y + gauges_h - (if vram_bar.is_some() { 26.0 } else { 22.0 });
        c.draw_text(sub, &f.ui_10, cr.x + 6.0, sub_y, cr.w - 12.0, 14.0, pal.text_muted.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());

        if let Some(vf) = vram_bar {
            let vx = cr.x + 12.0;
            let vw = (cr.w - 24.0).max(20.0);
            let vy = cr.y + gauges_h - 8.5;
            c.fill_rr(vx, vy, vw, 3.0, 1.5, Rgba::hex(0xFFFFFF, 0.10 * alpha));
            c.fill_rr(vx, vy, (vw * vf).max(4.0), 3.0, 1.5, col.fade(alpha));
        }
    }

    // Bottom Quick-Launch Apps Dock (plush borderless velvet buttons!)
    let dock_y = body.y + gauges_h + gap;
    let slots = quick_app_visible_slots(m.scale);
    let slot_w = (body.w - gap * (slots as f32 - 1.0)) / slots as f32;

    for idx in 0..slots {
        let sr = Rect::new(body.x + idx as f32 * (slot_w + gap), dock_y, slot_w, dock_h);
        let hov = is_hovered(inp, sr);
        let slot = inp.cfg.quick_apps.get(idx);
        let is_empty = slot.is_none_or(|s| s.is_empty());

        draw_velvet_card(c, pal, sr, m.tile_r(), hov, None, alpha);
        let cy = sr.y + sr.h * 0.5;
        if is_empty {
            c.draw_svg_icon(SvgIcon::Plus, sr.x + sr.w * 0.5 - 22.0, cy, 13.0, if hov { pal.accent } else { pal.text_muted }.fade(alpha));
            c.draw_text("Add App", &f.ui_11, sr.x + sr.w * 0.5 - 12.0, sr.y - 0.5, 58.0, sr.h, if hov { pal.text_primary } else { pal.text_muted }.fade(alpha), align_left(), None);
            hits.push(HitTarget { rect: sr, action: UiAction::QuickAppPick(idx) });
        } else {
            let lbl = slot.map(|s| s.name.as_str()).filter(|s| !s.is_empty()).unwrap_or("App");
            let ico_key = dock_slot_icon_key(idx);
            let ico_sz = if m.is_compact() { 16.0 } else { 18.0 };
            let tw = c.measure_text_width(lbl, &f.ui_11).min((sr.w - 38.0).max(20.0));
            let gx = sr.x + (sr.w - (ico_sz + 7.0 + tw)) * 0.5;
            if !c.draw_app_icon(&ico_key, gx, cy - ico_sz * 0.5, ico_sz, alpha) {
                let low = lbl.to_ascii_lowercase();
                let fb = if low.contains("file") || low.contains("explor") {
                    SvgIcon::Folder
                } else if low.contains("term") || low.contains("cmd") || low.contains("power") {
                    SvgIcon::Terminal
                } else {
                    SvgIcon::Controls
                };
                c.draw_svg_icon(fb, gx + ico_sz * 0.5, cy, 15.5, if hov { pal.accent } else { pal.text_secondary }.fade(alpha));
            }
            c.draw_text(
                lbl,
                &f.ui_11,
                gx + ico_sz + 7.0,
                sr.y - 0.5,
                (sr.x + sr.w - (gx + ico_sz + 7.0) - 6.0).max(16.0),
                sr.h,
                pal.text_primary.fade(alpha),
                align_left(),
                f.ellipsis_ui_11.as_ref(),
            );
            hits.push(HitTarget { rect: sr, action: UiAction::QuickAppLaunch(idx) });
        }
    }
}

/// Plush In-Notch Installed Apps Picker (shows Brave, Chrome, Steam, Discord, Spotify, Terminal, etc.
/// with their real full-color logos, live search, scroll, plus optional `.exe` Browse fallback!)
#[allow(clippy::too_many_arguments)]
fn draw_app_picker(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    slot_idx: usize,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let hdr_h = 26.0;
    let hdr_cy = body.y + hdr_h * 0.5;

    // Right buttons: Back + Browse .exe + (optional Clear if slot occupied)
    let back_w = 56.0;
    let back_r = Rect::new(body.x + body.w - back_w, body.y, back_w, hdr_h);
    let browse_w = 82.0;
    let browse_r = Rect::new(back_r.x - browse_w - 6.0, body.y, browse_w, hdr_h);
    let slot_occupied = inp
        .cfg
        .quick_apps
        .get(slot_idx)
        .is_some_and(|s| !s.is_empty());
    let right_limit = if slot_occupied {
        let clr_w = 54.0;
        let clr_r = Rect::new(browse_r.x - clr_w - 6.0, body.y, clr_w, hdr_h);
        draw_chip(c, inp, f, clr_r, "Clear", false, alpha, hits, UiAction::QuickAppClear(slot_idx));
        clr_r.x - 8.0
    } else {
        browse_r.x - 8.0
    };
    draw_chip(c, inp, f, browse_r, "Browse .exe", false, alpha, hits, UiAction::QuickAppBrowseCustom);
    draw_chip(c, inp, f, back_r, "Back", false, alpha, hits, UiAction::QuickAppClosePicker);

    // Search Pill Bar on Left
    let sr_w = (right_limit - body.x).max(110.0);
    let sr_r = Rect::new(body.x, body.y, sr_w, hdr_h);
    let shov = is_hovered(inp, sr_r);
    c.fill_rr(
        sr_r.x,
        sr_r.y,
        sr_r.w,
        sr_r.h,
        hdr_h * 0.5,
        if inp.app_picker_search_active || shov {
            pal.bg_card_hover
        } else {
            pal.bg_card
        }
        .fade(alpha),
    );
    if inp.app_picker_search_active {
        c.stroke_rr(sr_r.x, sr_r.y, sr_r.w, sr_r.h, hdr_h * 0.5, 1.1, pal.accent.with_alpha(0.75 * alpha));
    }
    c.draw_svg_icon(
        SvgIcon::Search,
        sr_r.x + 14.0,
        hdr_cy,
        13.0,
        if inp.app_picker_search_active { pal.accent } else { pal.text_muted }.fade(alpha),
    );

    let has_q = !inp.app_picker_search_query.is_empty();
    let tx = sr_r.x + 26.0;
    let tw = (sr_r.w - if has_q { 48.0 } else { 34.0 }).max(40.0);
    if !has_q && !inp.app_picker_search_active {
        c.draw_text(
            "Search apps (Brave, Steam, Discord...)",
            &f.ui_11,
            tx,
            sr_r.y - 0.5,
            tw,
            hdr_h,
            pal.text_muted.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    } else {
        let disp = if inp.app_picker_search_active && inp.caret_visible {
            format!("{}|", inp.app_picker_search_query)
        } else {
            inp.app_picker_search_query.to_string()
        };
        c.draw_text(
            &disp,
            &f.ui_11,
            tx,
            sr_r.y - 0.5,
            tw,
            hdr_h,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    }
    if has_q {
        let clr_x = Rect::new(sr_r.x + sr_r.w - 22.0, sr_r.y + 3.0, 20.0, 20.0);
        c.draw_svg_icon(SvgIcon::Close, clr_x.x + 10.0, hdr_cy, 11.0, pal.text_muted.fade(alpha));
        hits.push(HitTarget { rect: clr_x, action: UiAction::QuickAppClearSearch });
        hits.push(HitTarget { rect: Rect::new(sr_r.x, sr_r.y, sr_r.w - 24.0, sr_r.h), action: UiAction::QuickAppFocusSearch });
    } else {
        hits.push(HitTarget { rect: sr_r, action: UiAction::QuickAppFocusSearch });
    }

    let area = Rect::new(body.x, body.y + hdr_h + 9.0, body.w, (body.h - hdr_h - 9.0).max(70.0));
    if inp.app_picker_loading && inp.app_picker_apps.is_empty() {
        draw_empty_state(
            c,
            pal,
            f,
            area,
            SvgIcon::Controls,
            "Discovering Installed Apps...",
            "Loading app shortcuts and logos from Windows.",
            false,
            alpha,
        );
        return;
    }

    let q_low = inp.app_picker_search_query.trim().to_ascii_lowercase();
    let filtered: Vec<(usize, &crate::system::InstalledApp)> = inp
        .app_picker_apps
        .iter()
        .enumerate()
        .filter(|(_, a)| q_low.is_empty() || a.name.to_ascii_lowercase().contains(&q_low))
        .collect();

    if filtered.is_empty() {
        draw_empty_state(
            c,
            pal,
            f,
            area,
            SvgIcon::Search,
            "No Matching Apps",
            "Try another name or click Browse .exe to pick any custom program.",
            false,
            alpha,
        );
        return;
    }

    let (cols, rows) = app_picker_grid(m.scale);
    let cap = cols * rows;
    let total = filtered.len();
    let max_start = total.saturating_sub(cap);
    let start = inp.app_picker_scroll.min(max_start);
    let gap = 7.0;
    let cw = (area.w - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = ((area.h - gap * (rows as f32 - 1.0)) / rows as f32).clamp(36.0, 50.0);

    for vis_i in 0..cap {
        let Some(&(real_idx, app)) = filtered.get(start + vis_i) else {
            break;
        };
        let col = vis_i % cols;
        let row = vis_i / cols;
        let r = Rect::new(
            area.x + col as f32 * (cw + gap),
            area.y + row as f32 * (ch + gap),
            cw,
            ch,
        );
        let hov = is_hovered(inp, r);
        draw_velvet_card(c, pal, r, m.tile_r(), hov, if hov { Some(pal.accent.with_alpha(0.38)) } else { None }, alpha);

        let cy = r.y + r.h * 0.5;
        let ico_sz = (ch - 16.0).clamp(20.0, 24.0);
        let ix = r.x + 10.0;
        let iy = cy - ico_sz * 0.5;
        if !c.draw_app_icon(&app.icon_key, ix, iy, ico_sz, alpha) {
            c.fill_rr(ix, iy, ico_sz, ico_sz, 6.0, pal.plate_bg.fade(alpha));
            c.draw_svg_icon(SvgIcon::Controls, ix + ico_sz * 0.5, cy, 13.0, pal.accent.fade(alpha));
        }
        let n_x = ix + ico_sz + 9.0;
        let n_w = (r.x + r.w - n_x - 8.0).max(24.0);
        c.draw_text(
            &app.name,
            &f.ui_11,
            n_x,
            r.y - 0.5,
            n_w,
            r.h,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
        hits.push(HitTarget {
            rect: r,
            action: UiAction::QuickAppSelectInstalled(real_idx),
        });
    }
}

// =============================================================================
// TAB 5: FILE SHELF
// =============================================================================
pub(crate) fn draw_shelf_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let hdr_h = 24.0;
    let cnt = inp.shelf_items.len();
    let hdr_lbl = if cnt == 0 {
        "File Shelf".to_string()
    } else {
        format!("File Shelf  ·  {} parked", cnt)
    };
    c.draw_text(&hdr_lbl, &f.ui_12, body.x + 2.0, body.y, 200.0, hdr_h, pal.text_secondary.fade(alpha), align_left(), None);

    if cnt > 0 {
        let clr_r = Rect::new(body.x + body.w - 56.0, body.y, 56.0, hdr_h);
        let cpy_r = Rect::new(clr_r.x - 74.0, body.y, 68.0, hdr_h);
        let drg_r = Rect::new(cpy_r.x - 74.0, body.y, 68.0, hdr_h);
        draw_chip(c, inp, f, drg_r, "Drag All", true, alpha, hits, UiAction::ShelfDragAll);
        draw_chip(c, inp, f, cpy_r, "Copy All", false, alpha, hits, UiAction::ShelfCopyAll);
        draw_chip(c, inp, f, clr_r, "Clear", false, alpha, hits, UiAction::ShelfClearAll);
    }

    let area = Rect::new(body.x, body.y + hdr_h + 8.0, body.w, (body.h - hdr_h - 8.0).max(60.0));
    if cnt == 0 {
        draw_empty_state(
            c,
            pal,
            f,
            area,
            SvgIcon::Shelf,
            "Drop files or folders onto the notch",
            "Park items safely here while switching apps, then drag them straight back out.",
            true,
            alpha,
        );
        return;
    }

    let (cols, rows) = shelf_grid(m.scale);
    let cap = cols * rows;
    let start = inp.shelf_scroll.min(cnt.saturating_sub(cap));
    let gap = 8.0;
    let cw = (area.w - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = ((area.h - gap * (rows as f32 - 1.0)) / rows as f32).clamp(44.0, 60.0);

    for slot in 0..cap {
        let idx = start + slot;
        let Some(item) = inp.shelf_items.get(idx) else {
            break;
        };
        let col = slot % cols;
        let row = slot / cols;
        let r = Rect::new(area.x + col as f32 * (cw + gap), area.y + row as f32 * (ch + gap), cw, ch);
        let hov = is_hovered(inp, r);
        draw_velvet_card(c, pal, r, m.tile_r(), hov, None, alpha);

        let cy = r.y + r.h * 0.5;
        let bd = 30.0;
        let bx = r.x + 10.0;
        let by = cy - bd * 0.5;
        let ext_up = if item.is_dir {
            "DIR".to_string()
        } else {
            item.ext.trim_start_matches('.').to_ascii_uppercase().chars().take(4).collect()
        };
        let bc = match ext_up.as_str() {
            "PDF" => Rgba::hex(0xF4435E, 1.0),
            "PNG" | "JPG" | "JPEG" | "WEBP" | "SVG" => Rgba::hex(0x28DF95, 1.0),
            "DIR" => Rgba::hex(0xF7AB28, 1.0),
            "ZIP" | "7Z" | "RAR" => Rgba::hex(0xA78BFA, 1.0),
            _ => pal.accent,
        };
        c.fill_circle(bx + bd * 0.5, cy, bd * 0.5, bc.with_alpha(0.18 * alpha));
        c.draw_text(&ext_up, &f.mono_10, bx, by, bd, bd, bc.fade(alpha), align_center(), None);

        let del_r = Rect::new(r.x + r.w - 28.0, cy - 11.0, 22.0, 22.0);
        let dhov = is_hovered(inp, del_r);
        let tx = bx + bd + 10.0;
        let tw = (del_r.x - tx - 4.0).max(30.0);
        c.draw_text(&item.name, &f.ui_12, tx, cy - 15.0, tw, 17.0, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
        let sz_lbl = if item.is_dir { "Folder".to_string() } else { item.formatted_size() };
        c.draw_text(&sz_lbl, &f.ui_10, tx, cy + 2.0, tw, 14.0, pal.text_muted.fade(alpha), align_left(), None);

        if dhov {
            c.fill_circle(del_r.x + 11.0, cy, 10.0, pal.danger.with_alpha(0.20 * alpha));
        }
        c.draw_svg_icon(SvgIcon::Close, del_r.x + 11.0, cy, 12.0, if dhov { pal.danger } else { Rgba::hex(0xFFFFFF, 0.36) }.fade(alpha));
        hits.push(HitTarget { rect: del_r, action: UiAction::ShelfItemRemove(idx) });
        hits.push(HitTarget { rect: Rect::new(r.x, r.y, (del_r.x - r.x).max(20.0), r.h), action: UiAction::ShelfItemDrag(idx) });
    }
}

// =============================================================================
// TAB 6: CLIPBOARD VAULT
// =============================================================================
pub(crate) fn draw_clips_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let hdr_h = 24.0;
    let cnt = inp.vault.clips.len();
    let hdr = if cnt == 0 {
        "Clipboard Vault".to_string()
    } else {
        format!("Clipboard  ·  {} items", cnt)
    };
    c.draw_text(&hdr, &f.ui_12, body.x + 2.0, body.y, 200.0, hdr_h, pal.text_secondary.fade(alpha), align_left(), None);
    if cnt > 0 {
        draw_chip(c, inp, f, Rect::new(body.x + body.w - 56.0, body.y, 56.0, hdr_h), "Clear", false, alpha, hits, UiAction::ClipClear);
    }

    let area = Rect::new(body.x, body.y + hdr_h + 8.0, body.w, (body.h - hdr_h - 8.0).max(60.0));
    if cnt == 0 {
        draw_empty_state(
            c,
            pal,
            f,
            area,
            SvgIcon::Clips,
            "Clipboard Vault Empty",
            "Copy any text or link — it lands here automatically for 1-click paste.",
            false,
            alpha,
        );
        return;
    }

    let vis = clips_visible_rows(m.scale);
    let start = inp.clips_scroll.min(cnt.saturating_sub(vis));
    let gap = 7.0;
    let rh = ((area.h - gap * (vis as f32 - 1.0)) / vis as f32).clamp(32.0, 44.0);

    for slot in 0..vis {
        let idx = start + slot;
        let Some(clip) = inp.vault.clips.get(idx) else {
            break;
        };
        let r = Rect::new(area.x, area.y + slot as f32 * (rh + gap), area.w, rh);
        let hov = is_hovered(inp, r);
        draw_velvet_card(c, pal, r, m.tile_r(), hov, None, alpha);

        let cy = r.y + r.h * 0.5;
        if clip.pinned {
            let bh = (r.h - 14.0).max(10.0);
            c.fill_rr(r.x + 6.0, cy - bh * 0.5, 2.6, bh, 1.3, pal.accent.fade(alpha));
        }

        let tx = r.x + if clip.pinned { 15.0 } else { 12.0 };
        c.draw_text(&clip.time, &f.mono_10, tx, r.y - 0.5, 44.0, r.h, pal.text_muted.fade(alpha), align_left(), None);

        let del_r = Rect::new(r.x + r.w - 28.0, cy - 11.0, 22.0, 22.0);
        let pin_r = Rect::new(del_r.x - 25.0, cy - 11.0, 22.0, 22.0);
        let todo_r = Rect::new(pin_r.x - 25.0, cy - 11.0, 22.0, 22.0);
        let px = tx + 48.0;
        let pw = (todo_r.x - px - 8.0).max(40.0);
        c.draw_text(&clip.preview, &f.ui_12, px, r.y - 0.5, pw, r.h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());

        let thov = is_hovered(inp, todo_r);
        let phov = is_hovered(inp, pin_r);
        let dhov = is_hovered(inp, del_r);
        if thov {
            c.fill_circle(todo_r.x + 11.0, cy, 10.5, pal.accent.with_alpha(0.20 * alpha));
        }
        c.draw_svg_icon(
            SvgIcon::Todo,
            todo_r.x + 11.0,
            cy,
            12.0,
            if thov { pal.accent } else { Rgba::hex(0xFFFFFF, 0.40) }.fade(alpha),
        );
        if phov || clip.pinned {
            c.fill_circle(pin_r.x + 11.0, cy, 10.5, pal.accent.with_alpha((if phov { 0.24 } else { 0.14 }) * alpha));
        }
        c.draw_svg_icon(
            if clip.pinned { SvgIcon::PinFilled } else { SvgIcon::Pin },
            pin_r.x + 11.0,
            cy,
            12.5,
            if clip.pinned || phov { pal.accent } else { Rgba::hex(0xFFFFFF, 0.42) }.fade(alpha),
        );
        if dhov {
            c.fill_circle(del_r.x + 11.0, cy, 10.5, pal.danger.with_alpha(0.20 * alpha));
        }
        c.draw_svg_icon(SvgIcon::Close, del_r.x + 11.0, cy, 12.0, if dhov { pal.danger } else { Rgba::hex(0xFFFFFF, 0.36) }.fade(alpha));

        hits.push(HitTarget { rect: todo_r, action: UiAction::ClipToTodo(idx) });
        hits.push(HitTarget { rect: pin_r, action: UiAction::ClipPin(idx) });
        hits.push(HitTarget { rect: del_r, action: UiAction::ClipDelete(idx) });
        hits.push(HitTarget { rect: Rect::new(r.x, r.y, (todo_r.x - r.x).max(20.0), r.h), action: UiAction::ClipCopy(idx) });
    }
}

// =============================================================================
// TAB 7: TO-DO / QUICK NOTES
// =============================================================================
pub(crate) fn draw_notes_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    let hdr_h = 28.0;
    let hdr_cy = body.y + hdr_h * 0.5;
    let cnt = inp.vault.notes.len();
    let done_cnt = inp.vault.notes.iter().filter(|n| n.done).count();

    // Right actions: "+ Save Clip" (200IQ instant clipboard capture!) + "Clear Done"
    let clr_lbl = if done_cnt > 0 {
        format!("Clear ({})", done_cnt)
    } else {
        "Clear Done".to_string()
    };
    let clr_w = if m.is_compact() { 68.0 } else { 76.0 };
    let clip_w = if m.is_compact() { 76.0 } else { 88.0 };
    let clr_r = Rect::new(body.x + body.w - clr_w, body.y, clr_w, hdr_h);
    let clip_r = Rect::new(clr_r.x - clip_w - 6.0, body.y, clip_w, hdr_h);
    draw_chip(c, inp, f, clip_r, "+ Save Clip", false, alpha, hits, UiAction::NoteAddFromClip);
    draw_chip(c, inp, f, clr_r, &clr_lbl, false, alpha * if done_cnt > 0 { 1.0 } else { 0.55 }, hits, UiAction::NoteClearDone);

    // Left: Plush Inline Manual Task Input Bar (click to type + Enter or click Add!)
    let in_w = (clip_r.x - body.x - 8.0).max(140.0);
    let in_r = Rect::new(body.x, body.y, in_w, hdr_h);
    let in_hov = is_hovered(inp, in_r);
    c.fill_rr(
        in_r.x,
        in_r.y,
        in_r.w,
        in_r.h,
        hdr_h * 0.5,
        if inp.note_input_active || in_hov { pal.bg_card_hover } else { pal.bg_card }.fade(alpha),
    );
    if inp.note_input_active {
        c.stroke_rr(in_r.x, in_r.y, in_r.w, in_r.h, hdr_h * 0.5, 1.15, pal.accent.with_alpha(0.78 * alpha));
    }

    let has_text = !inp.note_input_text.is_empty();
    c.draw_svg_icon(
        SvgIcon::Plus,
        in_r.x + 14.0,
        hdr_cy,
        13.0,
        if inp.note_input_active || has_text { pal.accent } else { pal.text_muted }.fade(alpha),
    );

    let add_btn_w = if has_text { 46.0 } else { 0.0 };
    let tx = in_r.x + 26.0;
    let tw = (in_r.w - 34.0 - add_btn_w).max(50.0);
    if !has_text && !inp.note_input_active {
        c.draw_text(
            "Add a task manually... (click to type)",
            &f.ui_11,
            tx,
            in_r.y - 0.5,
            tw,
            hdr_h,
            pal.text_muted.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    } else {
        let disp = if inp.note_input_active && inp.caret_visible {
            format!("{}|", inp.note_input_text)
        } else {
            inp.note_input_text.to_string()
        };
        c.draw_text(
            &disp,
            &f.ui_11,
            tx,
            in_r.y - 0.5,
            tw,
            hdr_h,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    }

    if has_text {
        let sub_r = Rect::new(in_r.x + in_r.w - add_btn_w - 3.0, in_r.y + 3.0, add_btn_w, hdr_h - 6.0);
        let shov = is_hovered(inp, sub_r);
        c.fill_rr(
            sub_r.x,
            sub_r.y,
            sub_r.w,
            sub_r.h,
            sub_r.h * 0.5,
            if shov { pal.accent.mix(Rgba::hex(0xFFFFFF, 1.0), 0.14) } else { pal.accent }.fade(alpha),
        );
        c.draw_text("Add", &f.ui_11, sub_r.x, sub_r.y - 0.5, sub_r.w, sub_r.h, pal.text_on_accent.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: sub_r, action: UiAction::NoteSubmitInput });
        hits.push(HitTarget { rect: Rect::new(in_r.x, in_r.y, sub_r.x - in_r.x - 2.0, in_r.h), action: UiAction::NoteFocusInput });
    } else {
        hits.push(HitTarget { rect: in_r, action: UiAction::NoteFocusInput });
    }

    let area = Rect::new(body.x, body.y + hdr_h + 8.0, body.w, (body.h - hdr_h - 8.0).max(60.0));
    if cnt == 0 {
        draw_empty_state(
            c,
            pal,
            f,
            area,
            SvgIcon::Todo,
            "No Saved Tasks",
            "Type a task above and press Enter, or click + Save Clip to pin copied text.",
            false,
            alpha,
        );
        return;
    }

    let vis = notes_visible_rows(m.scale);
    let start = inp.notes_scroll.min(cnt.saturating_sub(vis));
    let gap = 7.0;
    let rh = ((area.h - gap * (vis as f32 - 1.0)) / vis as f32).clamp(34.0, 46.0);

    for slot in 0..vis {
        let idx = start + slot;
        let Some(note) = inp.vault.notes.get(idx) else {
            break;
        };
        let r = Rect::new(area.x, area.y + slot as f32 * (rh + gap), area.w, rh);
        let hov = is_hovered(inp, r);
        draw_velvet_card(c, pal, r, m.tile_r(), hov, None, alpha);

        let cy = r.y + r.h * 0.5;
        let chk_sz = 18.0;
        let chk_r = Rect::new(r.x + 12.0, cy - chk_sz * 0.5, chk_sz, chk_sz);
        let chov = is_hovered(inp, chk_r);
        if note.done {
            c.fill_rr(chk_r.x, chk_r.y, chk_sz, chk_sz, 5.5, pal.accent.fade(alpha));
            c.draw_svg_icon(SvgIcon::Check, chk_r.x + chk_sz * 0.5, cy, 12.5, pal.text_on_accent.fade(alpha));
        } else {
            c.fill_rr(chk_r.x, chk_r.y, chk_sz, chk_sz, 5.5, if chov { pal.accent_soft } else { pal.plate_bg }.fade(alpha));
            c.stroke_rr(chk_r.x, chk_r.y, chk_sz, chk_sz, 5.5, 1.2, Rgba::hex(0xFFFFFF, 0.28 * alpha));
        }

        let del_r = Rect::new(r.x + r.w - 28.0, cy - 11.0, 22.0, 22.0);
        let dhov = is_hovered(inp, del_r);
        let date_w = 42.0;
        let tx = chk_r.x + chk_sz + 11.0;
        let tw = (del_r.x - date_w - tx - 8.0).max(40.0);

        let fg = if note.done { pal.text_muted } else { pal.text_primary };
        c.draw_text(&note.text, &f.ui_12, tx, r.y - 0.5, tw, r.h, fg.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
        if note.done {
            let line_w = c.measure_text_width(&note.text, &f.ui_12).min(tw);
            c.draw_line(tx, cy, tx + line_w, cy, 1.1, pal.text_muted.fade(0.70 * alpha));
        }
        c.draw_text(&note.created, &f.mono_10, del_r.x - date_w - 4.0, r.y - 0.5, date_w, r.h, pal.text_muted.fade(alpha), align_right(), None);

        if dhov {
            c.fill_circle(del_r.x + 11.0, cy, 10.5, pal.danger.with_alpha(0.20 * alpha));
        }
        c.draw_svg_icon(SvgIcon::Close, del_r.x + 11.0, cy, 12.0, if dhov { pal.danger } else { Rgba::hex(0xFFFFFF, 0.36) }.fade(alpha));

        hits.push(HitTarget { rect: Rect::new(r.x, r.y, chk_r.x + chk_sz + 6.0 - r.x, r.h), action: UiAction::NoteToggleDone(idx) });
        hits.push(HitTarget { rect: del_r, action: UiAction::NoteDelete(idx) });
        hits.push(HitTarget { rect: Rect::new(tx, r.y, (del_r.x - tx).max(20.0), r.h), action: UiAction::NoteCopy(idx) });
    }
}

// =============================================================================
// TAB 8: SPORT MATCHDAY (Optional Module)
// =============================================================================
pub(crate) fn draw_sport_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;
    if inp.sport_picker_open || !inp.cfg.sport_configured {
        draw_sport_picker(c, inp, f, m, body, alpha, hits);
        return;
    }

    let top_h = 24.0;
    let cy_t = body.y + top_h * 0.5;
    let hdr_txt = if !inp.sport.standing.is_empty() {
        format!("{} · {} ({})", inp.sport.team_name, inp.sport.standing, inp.sport.record)
    } else if !inp.sport.record.is_empty() {
        format!("{} · {}", inp.sport.team_name, inp.sport.record)
    } else {
        inp.sport.team_name.clone()
    };
    c.draw_svg_icon(SvgIcon::Sport, body.x + 9.0, cy_t, 14.5, pal.accent.fade(alpha));
    c.draw_text(&hdr_txt, &f.ui_12, body.x + 22.0, body.y - 0.5, (body.w - 140.0).max(120.0), top_h, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());

    let ref_r = Rect::new(body.x + body.w - 24.0, body.y, 24.0, top_h);
    let chg_r = Rect::new(ref_r.x - 100.0, body.y, 94.0, top_h);
    draw_chip(c, inp, f, chg_r, "Change Team", false, alpha, hits, UiAction::SportOpenPicker);
    let rhov = is_hovered(inp, ref_r);
    c.fill_circle(ref_r.x + 12.0, cy_t, 12.0, if rhov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha));
    c.draw_svg_icon(SvgIcon::Refresh, ref_r.x + 12.0, cy_t, 12.5, if rhov { pal.accent } else { pal.text_secondary }.fade(alpha));
    hits.push(HitTarget { rect: ref_r, action: UiAction::SportRefresh });

    let gap = 8.0;
    let bot_h = if m.is_compact() { 54.0 } else { 64.0 };
    let hero_y = body.y + top_h + gap;
    let hero_h = (body.h - top_h - bot_h - gap * 2.0).max(76.0);
    let hero_r = Rect::new(body.x, hero_y, body.w, hero_h);
    let live_rim = if inp.sport.live_match.is_some() {
        Some(pal.emerald.with_alpha(0.38))
    } else {
        None
    };
    draw_velvet_card(c, pal, hero_r, m.cr, false, live_rim, alpha);

    if let Some(m_info) = inp.sport.live_match.as_ref().or_else(|| inp.sport.upcoming.first()) {
        let is_live = inp.sport.live_match.is_some();
        c.fill_linear_rr_horiz(
            hero_r.x,
            hero_r.y,
            hero_r.w,
            hero_r.h,
            m.cr,
            &[
                (0.0, Rgba::hex(m_info.home_color, 0.14 * alpha)),
                (0.28, Rgba::hex(m_info.home_color, 0.0)),
                (0.72, Rgba::hex(m_info.away_color, 0.0)),
                (1.0, Rgba::hex(m_info.away_color, 0.14 * alpha)),
            ],
        );

        let badge = if is_live {
            format!("LIVE {}  ·  {}", m_info.live_clock_badge(), m_info.league.to_uppercase())
        } else {
            format!("NEXT  ·  {}", m_info.league.to_uppercase())
        };
        if is_live {
            c.fill_circle(hero_r.x + 14.0, hero_r.y + 15.0, 3.2, pal.emerald.fade(alpha));
        }
        c.draw_text(
            &badge,
            &f.mono_10,
            hero_r.x + if is_live { 23.0 } else { 14.0 },
            hero_r.y + 8.0,
            hero_r.w - 36.0,
            14.0,
            if is_live { pal.emerald } else { pal.text_muted }.fade(alpha),
            align_left(),
            f.ellipsis_mono_10.as_ref(),
        );

        let mid_y = hero_r.y + hero_r.h * 0.52;
        let crest_sz = 34.0;
        let h_crest = Rect::new(hero_r.x + 14.0, mid_y - crest_sz * 0.5, crest_sz, crest_sz);
        let a_crest = Rect::new(hero_r.x + hero_r.w - 14.0 - crest_sz, mid_y - crest_sz * 0.5, crest_sz, crest_sz);

        for (cr_r, tid, abbr, col_hex) in [
            (h_crest, &m_info.home_id, &m_info.home_abbr, m_info.home_color),
            (a_crest, &m_info.away_id, &m_info.away_abbr, m_info.away_color),
        ] {
            let lk = sport_logo_key(&inp.sport.league_slug, tid);
            if !c.draw_sport_logo(&lk, cr_r.x, cr_r.y, cr_r.w, alpha) {
                let cc = Rgba::hex(col_hex, 1.0);
                c.fill_rr(cr_r.x, cr_r.y, cr_r.w, cr_r.h, 10.0, cc.with_alpha(0.24 * alpha));
                c.draw_text(abbr, &f.mono_10, cr_r.x, cr_r.y, cr_r.w, cr_r.h, pal.text_primary.fade(alpha), align_center(), None);
            }
        }

        let (score_w, score_h) = if is_live { (104.0, 38.0) } else { (126.0, 42.0) };
        let score_r = Rect::new(
            hero_r.x + (hero_r.w - score_w) * 0.5,
            mid_y - score_h * 0.5,
            score_w,
            score_h,
        );
        c.fill_rr(score_r.x, score_r.y, score_r.w, score_r.h, 12.0, Rgba::hex(0x000000, 0.34 * alpha));
        c.stroke_rr(score_r.x, score_r.y, score_r.w, score_r.h, 12.0, 0.85, Rgba::hex(0xFFFFFF, 0.08 * alpha));
        if is_live {
            let score_txt = format!("{} : {}", m_info.home_score, m_info.away_score);
            c.draw_text(
                &score_txt,
                &f.mono_17_bold,
                score_r.x + 4.0,
                score_r.y - 0.5,
                score_r.w - 8.0,
                score_r.h,
                pal.text_primary.fade(alpha),
                align_center(),
                None,
            );
        } else {
            let (primary_time, sub_date) = m_info.local_kickoff_parts(inp.cfg.use_24h_clock);
            if let Some(date_lbl) = sub_date {
                c.draw_text(
                    &primary_time,
                    &f.ui_13_semi,
                    score_r.x + 6.0,
                    score_r.y + 4.0,
                    score_r.w - 12.0,
                    18.0,
                    pal.text_primary.fade(alpha),
                    align_center(),
                    None,
                );
                c.draw_text(
                    &date_lbl,
                    &f.mono_10,
                    score_r.x + 6.0,
                    score_r.y + 22.0,
                    score_r.w - 12.0,
                    15.0,
                    pal.text_secondary.fade(alpha),
                    align_center(),
                    None,
                );
            } else {
                c.draw_text(
                    &primary_time,
                    &f.ui_12,
                    score_r.x + 6.0,
                    score_r.y - 0.5,
                    score_r.w - 12.0,
                    score_r.h,
                    pal.text_primary.fade(alpha),
                    align_center(),
                    f.ellipsis_ui_12.as_ref(),
                );
            }
        }

        let name_w = (score_r.x - (h_crest.x + crest_sz) - 14.0).max(50.0);
        c.draw_text(&m_info.home_name, &f.ui_12, h_crest.x + crest_sz + 8.0, mid_y - 14.0, name_w, 16.0, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
        c.draw_text("HOME", &f.mono_10, h_crest.x + crest_sz + 8.0, mid_y + 2.0, name_w, 13.0, pal.text_muted.fade(alpha), align_left(), None);

        c.draw_text(&m_info.away_name, &f.ui_12, score_r.x + score_r.w + 6.0, mid_y - 14.0, name_w, 16.0, pal.text_primary.fade(alpha), align_right(), f.ellipsis_ui_12.as_ref());
        c.draw_text("AWAY", &f.mono_10, score_r.x + score_r.w + 6.0, mid_y + 2.0, name_w, 13.0, pal.text_muted.fade(alpha), align_right(), None);

        if !m_info.scorers_summary.is_empty() {
            c.draw_text(&m_info.scorers_summary, &f.ui_10, hero_r.x + 14.0, hero_r.y + hero_r.h - 17.0, hero_r.w - 28.0, 14.0, pal.text_secondary.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
        }
    }

    // Bottom split cards: Upcoming + Last / Alerts
    let by = hero_y + hero_h + gap;
    let bw = (body.w - gap) * 0.5;
    let up_r = Rect::new(body.x, by, bw, bot_h);
    let lt_r = Rect::new(body.x + bw + gap, by, bw, bot_h);
    draw_velvet_card(c, pal, up_r, m.tile_r(), false, None, alpha);
    draw_velvet_card(c, pal, lt_r, m.tile_r(), false, None, alpha);

    c.draw_text("UPCOMING", &f.mono_10, up_r.x + 10.0, up_r.y + 6.0, up_r.w - 20.0, 13.0, pal.text_muted.fade(alpha), align_left(), None);
    for (i, um) in inp.sport.upcoming.iter().take(2).enumerate() {
        let ry = up_r.y + 21.0 + i as f32 * 18.0;
        let pair = format!("{} v {}", um.home_abbr, um.away_abbr);
        c.draw_text(&pair, &f.ui_11, up_r.x + 10.0, ry, 92.0, 16.0, pal.text_primary.fade(alpha), align_left(), None);
        c.draw_text(&um.status_detail, &f.ui_10, up_r.x + 102.0, ry, (up_r.w - 112.0).max(40.0), 16.0, pal.text_muted.fade(alpha), align_right(), f.ellipsis_ui_10.as_ref());
    }

    c.draw_text("ALERTS", &f.mono_10, lt_r.x + 10.0, lt_r.y + 6.0, 60.0, 13.0, pal.text_muted.fade(alpha), align_left(), None);
    if let Some(rm) = inp.sport.recent.first() {
        let res = format!("{} {}-{} {}", rm.home_abbr, rm.home_score, rm.away_score, rm.away_abbr);
        c.draw_text(&res, &f.ui_10, lt_r.x + 64.0, lt_r.y + 6.0, lt_r.w - 74.0, 13.0, pal.text_secondary.fade(alpha), align_right(), f.ellipsis_ui_10.as_ref());
    }
    let ab_y = lt_r.y + lt_r.h - 28.0;
    let ab_w = (lt_r.w - 32.0) / 3.0;
    for (i, (mins, on, lbl)) in [
        (60u8, inp.cfg.sport_remind_60m, "1h"),
        (30u8, inp.cfg.sport_remind_30m, "30m"),
        (15u8, inp.cfg.sport_remind_15m, "15m"),
    ]
    .iter()
    .enumerate()
    {
        let ar = Rect::new(lt_r.x + 10.0 + i as f32 * (ab_w + 6.0), ab_y, ab_w, 21.0);
        let hov = is_hovered(inp, ar);
        c.fill_rr(ar.x, ar.y, ar.w, ar.h, 10.5, if *on { pal.accent.with_alpha(0.22) } else if hov { pal.bg_card_hover } else { pal.plate_bg }.fade(alpha));
        c.draw_text(lbl, &f.ui_10, ar.x, ar.y - 0.5, ar.w, ar.h, if *on { pal.accent } else { pal.text_secondary }.fade(alpha), align_center(), None);
        hits.push(HitTarget { rect: ar, action: UiAction::SportToggleRemind(*mins) });
    }
}

fn draw_sport_picker(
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

    // Left title + subtle plug-and-play badge (zero API key needed!)
    c.draw_text(
        "Follow a Team",
        &f.ui_13_semi,
        body.x + 2.0,
        body.y - 0.5,
        104.0,
        hdr_h,
        pal.text_primary.fade(alpha),
        align_left(),
        None,
    );
    if !m.is_compact() {
        c.draw_text(
            "Free · No API key",
            &f.ui_10,
            body.x + 104.0,
            body.y + 0.5,
            106.0,
            hdr_h,
            pal.text_muted.fade(0.88 * alpha),
            align_left(),
            None,
        );
    }

    // Optional Back button on far right when changing an already-configured club
    let right_limit = if inp.cfg.sport_configured {
        let bk_w = 52.0;
        let bk_r = Rect::new(body.x + body.w - bk_w, body.y, bk_w, hdr_h);
        draw_chip(c, inp, f, bk_r, "Back", false, alpha, hits, UiAction::SportClosePicker);
        bk_r.x - 6.0
    } else {
        body.x + body.w
    };

    let left_end = body.x + if m.is_compact() { 104.0 } else { 206.0 };
    let sr_w = (right_limit - left_end).clamp(150.0, 265.0);
    let sr_r = Rect::new(right_limit - sr_w, body.y, sr_w, hdr_h);
    let shov = is_hovered(inp, sr_r);
    c.fill_rr(
        sr_r.x,
        sr_r.y,
        sr_r.w,
        sr_r.h,
        hdr_h * 0.5,
        if shov || inp.sport_search_active {
            pal.bg_card_hover
        } else {
            pal.bg_card
        }
        .fade(alpha),
    );
    if inp.sport_search_active {
        c.stroke_rr(
            sr_r.x + 0.5,
            sr_r.y + 0.5,
            sr_r.w - 1.0,
            sr_r.h - 1.0,
            hdr_h * 0.5 - 0.5,
            1.0,
            pal.accent.with_alpha(0.70 * alpha),
        );
    }
    c.draw_svg_icon(
        SvgIcon::Search,
        sr_r.x + 14.0,
        hdr_cy,
        13.0,
        if inp.sport_search_active { pal.accent } else { pal.text_muted }.fade(alpha),
    );

    let has_q = !inp.sport_search_query.is_empty();
    let tx = sr_r.x + 26.0;
    let tw = (sr_r.w - if has_q { 48.0 } else { 34.0 }).max(40.0);
    if !has_q && !inp.sport_search_active {
        c.draw_text(
            "Search any club or team...",
            &f.ui_11,
            tx,
            sr_r.y - 0.5,
            tw,
            hdr_h,
            pal.text_muted.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    } else {
        let disp = if inp.sport_search_active && inp.caret_visible {
            format!("{}|", inp.sport_search_query)
        } else {
            inp.sport_search_query.to_string()
        };
        c.draw_text(
            &disp,
            &f.ui_11,
            tx,
            sr_r.y - 0.5,
            tw,
            hdr_h,
            pal.text_primary.fade(alpha),
            align_left(),
            f.ellipsis_ui_11.as_ref(),
        );
    }
    if has_q {
        let clr_x = Rect::new(sr_r.x + sr_r.w - 22.0, sr_r.y + 3.0, 20.0, 20.0);
        c.draw_svg_icon(SvgIcon::Close, clr_x.x + 10.0, hdr_cy, 11.0, pal.text_muted.fade(alpha));
        hits.push(HitTarget { rect: clr_x, action: UiAction::SportClearSearch });
        hits.push(HitTarget {
            rect: Rect::new(sr_r.x, sr_r.y, sr_r.w - 24.0, sr_r.h),
            action: UiAction::SportFocusSearch,
        });
    } else {
        hits.push(HitTarget { rect: sr_r, action: UiAction::SportFocusSearch });
    }

    // League Filter Pills
    let ly = body.y + hdr_h + 7.0;
    let lh = 22.0;
    let leagues = ["Football", "NBA", "NFL", "NHL", "MLB"];
    let lg_w = (body.w - 6.0 * 4.0) / 5.0;
    let searching_live = inp.sport_search_query.trim().len() >= 2;
    for (gi, lbl) in leagues.iter().enumerate() {
        let lr = Rect::new(body.x + gi as f32 * (lg_w + 6.0), ly, lg_w, lh);
        draw_chip(
            c,
            inp,
            f,
            lr,
            lbl,
            !searching_live && inp.sport_league_filter == gi as u8,
            alpha,
            hits,
            UiAction::SportSetFilter(gi as u8),
        );
    }

    // 4×2 Team Grid (live global search results OR curated league presets — ALL with real logos!)
    let gy = ly + lh + 8.0;
    let gh = (body.h - (gy - body.y)).max(70.0);
    let g_gap = 7.0;
    let cw = (body.w - g_gap * 3.0) / 4.0;
    let ch = (gh - g_gap) * 0.5;

    if searching_live {
        if inp.sport.search_loading && inp.sport.search_results.is_empty() {
            draw_empty_state(
                c,
                pal,
                f,
                Rect::new(body.x, gy, body.w, gh),
                SvgIcon::Search,
                "Searching Teams...",
                "Finding clubs and logos across Football, NBA, NFL, NHL & MLB.",
                false,
                alpha,
            );
            return;
        }
        if inp.sport.search_results.is_empty() {
            draw_empty_state(
                c,
                pal,
                f,
                Rect::new(body.x, gy, body.w, gh),
                SvgIcon::Sport,
                "No Matching Teams",
                "Try another club name (e.g. Chelsea, Lakers, Chiefs, Yankees).",
                false,
                alpha,
            );
            return;
        }

        for (idx, res) in inp.sport.search_results.iter().take(8).enumerate() {
            let col = idx % 4;
            let row = idx / 4;
            let tr = Rect::new(
                body.x + col as f32 * (cw + g_gap),
                gy + row as f32 * (ch + g_gap),
                cw,
                ch,
            );
            let hov = is_hovered(inp, tr);
            let sel = inp.cfg.sport_team_id == res.id && inp.cfg.sport_league == res.league_slug;
            draw_velvet_card(
                c,
                pal,
                tr,
                m.tile_r(),
                hov,
                if sel { Some(pal.accent.with_alpha(0.65)) } else { None },
                alpha,
            );

            let bd = if m.is_compact() { 24.0 } else { 28.0 };
            let bx = tr.x + (tr.w - bd) * 0.5;
            let by = tr.y + ((ch - bd - 24.0) * 0.5).max(5.0);
            let lk = sport_logo_key(&res.league_slug, &res.id);
            if !c.draw_sport_logo(&lk, bx, by, bd, alpha) {
                c.fill_rr(bx, by, bd, bd, 8.0, pal.plate_bg.fade(alpha));
                c.draw_text(
                    &res.abbr,
                    &f.mono_10,
                    bx,
                    by,
                    bd,
                    bd,
                    pal.text_secondary.fade(alpha),
                    align_center(),
                    None,
                );
            }
            c.draw_text(
                &res.name,
                &f.ui_11,
                tr.x + 5.0,
                by + bd + 3.0,
                tr.w - 10.0,
                14.0,
                pal.text_primary.fade(alpha),
                align_center(),
                f.ellipsis_ui_11.as_ref(),
            );
            c.draw_text(
                &res.league,
                &f.ui_10,
                tr.x + 5.0,
                by + bd + 16.0,
                tr.w - 10.0,
                12.0,
                pal.text_muted.fade(0.85 * alpha),
                align_center(),
                f.ellipsis_ui_10.as_ref(),
            );
            hits.push(HitTarget {
                rect: tr,
                action: UiAction::SportSelectSearch(idx),
            });
        }
        return;
    }

    let mut shown = 0usize;
    for (idx, preset) in CLUB_PRESETS.iter().enumerate() {
        if preset.group != inp.sport_league_filter {
            continue;
        }
        if shown >= 8 {
            break;
        }
        let col = shown % 4;
        let row = shown / 4;
        let tr = Rect::new(
            body.x + col as f32 * (cw + g_gap),
            gy + row as f32 * (ch + g_gap),
            cw,
            ch,
        );
        let hov = is_hovered(inp, tr);
        let sel = inp.cfg.sport_team_id == preset.id
            && (inp.cfg.sport_league == preset.league_slug
                || (preset.sport_slug == "soccer" && inp.cfg.sport_slug == "soccer"));
        draw_velvet_card(
            c,
            pal,
            tr,
            m.tile_r(),
            hov,
            if sel { Some(pal.accent.with_alpha(0.65)) } else { None },
            alpha,
        );

        let bd = if m.is_compact() { 26.0 } else { 30.0 };
        let bx = tr.x + (tr.w - bd) * 0.5;
        let by = tr.y + ((ch - bd - 18.0) * 0.5).max(6.0);
        let lk = sport_logo_key(preset.league_slug, preset.id);
        if !c.draw_sport_logo(&lk, bx, by, bd, alpha) {
            let cc = Rgba::hex(preset.color_hex, 1.0);
            c.fill_rr(bx, by, bd, bd, 8.0, cc.with_alpha(0.24 * alpha));
            c.draw_text(
                preset.abbr,
                &f.mono_10,
                bx,
                by,
                bd,
                bd,
                cc.mix(Rgba::hex(0xFFFFFF, 1.0), 0.45).fade(alpha),
                align_center(),
                None,
            );
        }
        c.draw_text(
            preset.name,
            &f.ui_11,
            tr.x + 5.0,
            by + bd + 4.0,
            tr.w - 10.0,
            15.0,
            pal.text_primary.fade(alpha),
            align_center(),
            f.ellipsis_ui_11.as_ref(),
        );
        hits.push(HitTarget {
            rect: tr,
            action: UiAction::SportSelectClub(idx),
        });
        shown += 1;
    }
}

// =============================================================================
// TAB 9: SETTINGS STUDIO — Streamlined Single-Theme Velvet Configuration
// =============================================================================
pub(crate) fn draw_settings_tab(
    c: &DrawCanvas<'_>,
    inp: &UiFrameInput<'_>,
    f: &FontSet,
    m: &LayoutMetrics,
    body: Rect,
    alpha: f32,
    hits: &mut Vec<HitTarget>,
) {
    let pal = inp.pal;

    // 1. Clean 4-Segment Sub-Navigation Bar
    let nav_h = 26.0;
    let nav_r = Rect::new(body.x, body.y, body.w, nav_h);
    c.fill_rr(nav_r.x, nav_r.y, nav_r.w, nav_r.h, nav_h * 0.5, pal.bg_card.fade(alpha));

    let seg_w = (nav_r.w - 6.0) / 4.0;
    for (pi, lbl) in ["Appearance", "Idle & Split", "Modules", "Behavior"].iter().enumerate() {
        let sr = Rect::new(nav_r.x + 3.0 + pi as f32 * seg_w, nav_r.y + 3.0, seg_w, nav_h - 6.0);
        let on = inp.settings_page == pi as u8;
        let hov = is_hovered(inp, sr);
        if on {
            c.fill_rr(sr.x, sr.y, sr.w, sr.h, sr.h * 0.5, pal.accent.fade(alpha));
        } else if hov {
            c.fill_rr(sr.x, sr.y, sr.w, sr.h, sr.h * 0.5, Rgba::hex(0xFFFFFF, 0.08 * alpha));
        }
        c.draw_text(
            lbl,
            &f.ui_11,
            sr.x,
            sr.y - 0.5,
            sr.w,
            sr.h,
            if on { pal.text_on_accent } else if hov { pal.text_primary } else { pal.text_secondary }.fade(alpha),
            align_center(),
            None,
        );
        hits.push(HitTarget { rect: sr, action: UiAction::SettingsSubPage(pi as u8) });
    }

    let area = Rect::new(body.x, body.y + nav_h + 10.0, body.w, (body.h - nav_h - 10.0).max(90.0));

    match inp.settings_page {
        // ---- PAGE 0: APPEARANCE (Unified Velvet Glass vs Pure OLED + Accents + Geometry) ----
        0 => {
            let gap = 9.0;
            let surf_h = (area.h * 0.34).clamp(48.0, 66.0);
            let acc_h = 28.0;
            let bot_y = area.y + surf_h + gap + acc_h + gap;
            let bot_h = (area.y + area.h - bot_y).max(46.0);

            // Row 1: Two Surface Mode Cards (Velvet Glass vs Pure OLED Black)
            let sw = (area.w - gap) * 0.5;
            for (ti, th) in ThemeId::ALL.iter().enumerate() {
                let tr = Rect::new(area.x + ti as f32 * (sw + gap), area.y, sw, surf_h);
                let on = inp.cfg.theme == *th;
                let hov = is_hovered(inp, tr);

                if *th == ThemeId::Oled {
                    c.fill_rr(tr.x, tr.y, tr.w, tr.h, m.tile_r(), Rgba::hex(0x000000, 0.94 * alpha));
                } else {
                    c.fill_linear_rr(
                        tr.x,
                        tr.y,
                        tr.w,
                        tr.h,
                        m.tile_r(),
                        false,
                        &[
                            (0.0, Rgba::hex(0x282A36, (if hov { 0.96 } else { 0.88 }) * alpha)),
                            (1.0, Rgba::hex(0x181922, 0.92 * alpha)),
                        ],
                    );
                }
                if on {
                    c.stroke_rr(tr.x, tr.y, tr.w, tr.h, m.tile_r(), 1.6, pal.accent.fade(alpha));
                } else {
                    c.stroke_rr(tr.x, tr.y, tr.w, tr.h, m.tile_r(), 1.0, Rgba::hex(0xFFFFFF, 0.10 * alpha));
                }

                // Mini capsule diorama on left + title/subtitle on right
                let dw = 54.0;
                let dh = 18.0;
                let dx = tr.x + 14.0;
                let dy = tr.y + (tr.h - dh) * 0.5;
                c.fill_rr(
                    dx,
                    dy,
                    dw,
                    dh,
                    dh * 0.5,
                    if *th == ThemeId::Oled { Rgba::hex(0x18181D, alpha) } else { Rgba::hex(0xFFFFFF, 0.12 * alpha) },
                );
                c.fill_circle(dx + 11.0, dy + dh * 0.5, 4.0, pal.accent.fade(alpha));
                c.fill_rr(dx + 20.0, dy + dh * 0.5 - 2.0, 24.0, 4.0, 2.0, Rgba::hex(0xFFFFFF, 0.45 * alpha));

                let tx = dx + dw + 12.0;
                let tw = (tr.x + tr.w - tx - 10.0).max(60.0);
                let cy = tr.y + tr.h * 0.5;
                c.draw_text(th.name(), &f.ui_13_semi, tx, cy - 16.0, tw, 17.0, pal.text_primary.fade(alpha), align_left(), None);
                c.draw_text(
                    th.subtitle(),
                    &f.ui_10,
                    tx,
                    cy + 2.0,
                    tw,
                    14.0,
                    if on { pal.accent_ink } else { pal.text_muted }.fade(alpha),
                    align_left(),
                    None,
                );
                hits.push(HitTarget { rect: tr, action: UiAction::SetTheme(*th) });
            }

            // Row 2: 6 Accent Swatches + Windows Accent Sync Pill
            let acc_y = area.y + surf_h + gap;
            let win_w = 56.0;
            let sw_area_w = area.w - win_w - 6.0;
            let acc_w = (sw_area_w - 6.0 * 5.0) / 6.0;
            for (ai, acc) in AccentId::ALL.iter().enumerate() {
                let ar = Rect::new(area.x + ai as f32 * (acc_w + 6.0), acc_y, acc_w, acc_h);
                let on = !inp.cfg.sync_windows_accent && inp.cfg.accent == *acc;
                let hov = is_hovered(inp, ar);
                let ac = crate::theme::ThemePalette::calibrated_accent(*acc);
                if on {
                    c.fill_rr(ar.x, ar.y, ar.w, ar.h, acc_h * 0.5, ac.fade(alpha));
                } else {
                    c.fill_rr(ar.x, ar.y, ar.w, ar.h, acc_h * 0.5, if hov { pal.bg_card_hover } else { pal.bg_card }.fade(alpha));
                }
                let ink = if on {
                    if ac.luminance() > 0.45 { Rgba::hex(0x0B0C10, 1.0) } else { Rgba::hex(0xFFFFFF, 1.0) }
                } else {
                    pal.text_primary
                };
                if !on {
                    c.fill_circle(ar.x + 11.0, acc_y + acc_h * 0.5, 3.8, ac.fade(alpha));
                    c.draw_text(acc.name(), &f.ui_10, ar.x + 17.0, acc_y - 0.5, ar.w - 20.0, acc_h, ink.fade(alpha), align_center(), None);
                } else {
                    c.draw_text(acc.name(), &f.ui_11, ar.x + 4.0, acc_y - 0.5, ar.w - 8.0, acc_h, ink.fade(alpha), align_center(), None);
                }
                hits.push(HitTarget { rect: ar, action: UiAction::SetAccent(*acc) });
            }
            let win_r = Rect::new(area.x + area.w - win_w, acc_y, win_w, acc_h);
            draw_chip(c, inp, f, win_r, "Win", inp.cfg.sync_windows_accent, alpha, hits, UiAction::ToggleSyncWindowsAccent);

            // Row 3: 3 Cycler Tiles + Direct 3-Segment Notch Size Picker
            let size_w = (area.w * 0.40).clamp(168.0, 240.0);
            let cyc_w = (area.w - size_w - gap * 3.0) / 3.0;
            let corner_i = match inp.cfg.corner_style {
                CornerStyle::Pill => 0,
                CornerStyle::Rounded => 1,
                CornerStyle::Architectural => 2,
                CornerStyle::BezelMerge => 3,
                CornerStyle::SplitDual => 4,
            };
            let card_i = match inp.cfg.card_style {
                crate::config::CardStyle::Rounded => 0,
                crate::config::CardStyle::Soft => 1,
                crate::config::CardStyle::Sharp => 2,
            };
            let rim_lbl = match inp.cfg.border_level {
                0 => "Off",
                1 => "Subtle",
                _ => "Crisp",
            };
            let cyclers = [
                ("SHELL SHAPE", inp.cfg.corner_style.label(), corner_i, 5usize, UiAction::CycleCornerStyle),
                ("CORNERS", inp.cfg.card_style.label(), card_i, 3usize, UiAction::CycleCardStyle),
                ("RIM EDGE", rim_lbl, inp.cfg.border_level as usize, 3usize, UiAction::CycleBorder),
            ];
            for (ci, (k, v, cur, tot, act)) in cyclers.iter().enumerate() {
                let r = Rect::new(area.x + ci as f32 * (cyc_w + gap), bot_y, cyc_w, bot_h);
                let hov = is_hovered(inp, r);
                draw_velvet_card(c, pal, r, m.tile_r(), hov, None, alpha);
                let cy = r.y + r.h * 0.5 - 2.0;
                c.draw_text(k, &f.mono_10, r.x + 6.0, cy - 15.0, r.w - 12.0, 13.0, pal.text_muted.fade(alpha), align_center(), None);
                c.draw_text(v, &f.ui_12, r.x + 6.0, cy, r.w - 12.0, 16.0, pal.text_primary.fade(alpha), align_center(), f.ellipsis_ui_12.as_ref());
                draw_step_dots(c, pal, r.x + r.w * 0.5, r.y + r.h - 7.0, *cur, *tot, alpha);
                hits.push(HitTarget { rect: r, action: *act });
            }

            let sr = Rect::new(area.x + 3.0 * (cyc_w + gap), bot_y, size_w, bot_h);
            draw_velvet_card(c, pal, sr, m.tile_r(), false, None, alpha);
            c.draw_text("NOTCH SIZE", &f.mono_10, sr.x + 8.0, sr.y + 7.0, sr.w - 16.0, 13.0, pal.text_muted.fade(alpha), align_center(), None);
            let seg_bh = 22.0;
            let seg_y = sr.y + 22.0 + ((sr.h - 22.0 - seg_bh) * 0.5).max(0.0);
            let each_w = (sr.w - 20.0) / 3.0;
            for (si, (sc, lbl)) in [
                (NotchScale::Compact, if m.is_compact() { "Cmp" } else { "Compact" }),
                (NotchScale::Standard, if m.is_compact() { "Std" } else { "Standard" }),
                (NotchScale::Wide, if m.is_compact() { "Wide" } else { "Spacious" }),
            ]
            .iter()
            .enumerate()
            {
                let br = Rect::new(sr.x + 6.0 + si as f32 * (each_w + 4.0), seg_y, each_w, seg_bh);
                let on = inp.cfg.scale == *sc;
                let hov = is_hovered(inp, br);
                let bg = if on {
                    pal.accent
                } else if hov {
                    pal.bg_card_hover
                } else {
                    pal.bg_pill_inactive
                };
                let fg = if on {
                    pal.text_on_accent
                } else if hov {
                    pal.text_primary
                } else {
                    pal.text_secondary
                };
                c.fill_rr(br.x, br.y, br.w, br.h, seg_bh * 0.5, bg.fade(alpha));
                c.draw_text(lbl, &f.ui_10, br.x + 2.0, br.y - 0.5, br.w - 4.0, seg_bh, fg.fade(alpha), align_center(), f.ellipsis_ui_10.as_ref());
                hits.push(HitTarget { rect: br, action: UiAction::SetScale(*sc) });
            }
        }

        // ---- PAGE 1: IDLE & SPLIT ----
        1 => {
            let gap = 8.0;
            let cw = (area.w - gap * 3.0) / 4.0;
            let ch = (area.h - gap) * 0.5;
            let idle_i = match inp.cfg.idle_style {
                IdleStyle::Smart => 0,
                IdleStyle::Matchday => 1,
                IdleStyle::NowPlaying => 2,
                IdleStyle::ClockDate => 3,
                IdleStyle::ClockOnly => 4,
                IdleStyle::SystemPulse => 5,
                IdleStyle::MinimalBar => 6,
            };
            let corner_i = match inp.cfg.corner_style {
                CornerStyle::Pill => 0,
                CornerStyle::Rounded => 1,
                CornerStyle::Architectural => 2,
                CornerStyle::BezelMerge => 3,
                CornerStyle::SplitDual => 4,
            };
            let wing_i = match inp.cfg.split_wing_mode {
                SplitWingMode::SmartAuto => 0,
                SplitWingMode::Media => 1,
                SplitWingMode::Focus => 2,
                SplitWingMode::MicAudio => 3,
                SplitWingMode::System => 4,
                SplitWingMode::Sport => 5,
            };
            let gap_i = match inp.cfg.effective_top_margin_px() {
                0 => 0,
                1..=4 => 1,
                5..=7 => 2,
                _ => 3,
            };

            type PillCard<'a> = (&'a str, &'a str, &'a str, Option<bool>, Option<(usize, usize)>, UiAction);
            let cards: [PillCard<'_>; 8] = [
                ("IDLE PILL", inp.cfg.idle_style.label(), "Collapsed view", None, Some((idle_i, 7)), UiAction::CycleIdleStyle),
                ("SHELL SHAPE", inp.cfg.corner_style.label(), "Pill, Bezel, Split", None, Some((corner_i, 5)), UiAction::CycleCornerStyle),
                ("SPLIT WING", inp.cfg.split_wing_mode.label(), if inp.cfg.corner_style.is_split_dual() { "Right-click wing" } else { "Split Island only" }, None, Some((wing_i, 6)), UiAction::CycleSplitWingMode),
                ("FOCUS BAR", if inp.cfg.focus_pill_liquid_bar { "Liquid Bar" } else { "Countdown" }, "Collapsed timer", Some(inp.cfg.focus_pill_liquid_bar), None, UiAction::FocusTogglePillStyle),
                ("DOCK GAP", inp.cfg.top_margin_label(), "Top screen offset", None, Some((gap_i, 4)), UiAction::CycleTopMargin),
                ("LIVE SCORE", if inp.cfg.show_live_score_pill { "Live & Goals" } else { "Hidden" }, "Goal flash on pill", Some(inp.cfg.show_live_score_pill), None, UiAction::ToggleLiveScorePill),
                ("MATCHDAY", if inp.cfg.show_matchday_countdown_pill { "3h Before" } else { "Hidden" }, "Pre-kickoff ticker", Some(inp.cfg.show_matchday_countdown_pill), None, UiAction::ToggleMatchdayCountdownPill),
                ("CLOCK", if inp.cfg.use_24h_clock { "24-Hour" } else { "12-Hour" }, "Time format", Some(inp.cfg.use_24h_clock), None, UiAction::Toggle24hClock),
            ];

            for (i, (k, v, desc, tog, dots, act)) in cards.iter().enumerate() {
                let col = i % 4;
                let row = i / 4;
                let r = Rect::new(area.x + col as f32 * (cw + gap), area.y + row as f32 * (ch + gap), cw, ch);
                let hov = is_hovered(inp, r);
                draw_velvet_card(c, pal, r, m.tile_r(), hov, None, alpha);
                c.draw_text(k, &f.mono_10, r.x + 10.0, r.y + 9.0, r.w - 46.0, 14.0, pal.text_muted.fade(alpha), align_left(), None);
                if let Some(on) = tog {
                    draw_mini_toggle(c, pal, r.x + r.w - 36.0, r.y + 9.0, 26.0, 14.0, *on, alpha);
                }
                let vy = r.y + ch * 0.44;
                c.draw_text(v, &f.ui_12, r.x + 10.0, vy, r.w - 20.0, 17.0, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
                if !m.is_compact() {
                    c.draw_text(desc, &f.ui_10, r.x + 10.0, vy + 18.0, r.w - 20.0, 14.0, pal.text_muted.fade(0.85 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
                }
                if let Some((cur, tot)) = dots {
                    draw_step_dots(c, pal, r.x + r.w * 0.5, r.y + r.h - 7.0, *cur, *tot, alpha);
                }
                hits.push(HitTarget { rect: r, action: *act });
            }
        }

        // ---- PAGE 2: MODULES (All 8 Tabs + Reset Order) ----
        2 => {
            let hdr_h = 20.0;
            c.draw_text("Toggle tabs · Drag top icons to reorder", &f.ui_11_reg, area.x + 2.0, area.y, area.w - 90.0, hdr_h, pal.text_muted.fade(alpha), align_left(), None);
            draw_chip(c, inp, f, Rect::new(area.x + area.w - 82.0, area.y, 82.0, hdr_h), "Reset Order", false, alpha, hits, UiAction::ResetTabOrder);

            let gy = area.y + hdr_h + 8.0;
            let gh = (area.h - hdr_h - 8.0).max(76.0);
            let gap = 8.0;
            let cw = (area.w - gap * 3.0) / 4.0;
            let ch = (gh - gap) * 0.5;

            for (i, &tab) in TabId::FEATURE_TABS.iter().enumerate() {
                let col = i % 4;
                let row = i / 4;
                let r = Rect::new(area.x + col as f32 * (cw + gap), gy + row as f32 * (ch + gap), cw, ch);
                let on = inp.cfg.is_tab_enabled(tab);
                let hov = is_hovered(inp, r);
                draw_velvet_card(c, pal, r, m.tile_r(), hov, None, alpha);
                c.draw_svg_icon(tab_svg_icon(tab), r.x + 18.0, r.y + 17.0, 15.0, if on { pal.accent } else { pal.text_muted }.fade(alpha));
                draw_mini_toggle(c, pal, r.x + r.w - 36.0, r.y + 10.0, 26.0, 14.0, on, alpha);
                c.draw_text(tab.label(), &f.ui_12, r.x + 10.0, r.y + ch - 30.0, r.w - 20.0, 16.0, if on { pal.text_primary } else { pal.text_muted }.fade(alpha), align_left(), None);
                c.draw_text(if on { "Enabled" } else { "Hidden" }, &f.ui_10, r.x + 10.0, r.y + ch - 15.0, r.w - 20.0, 13.0, if on { pal.accent_ink } else { pal.text_muted }.fade(0.85 * alpha), align_left(), None);
                hits.push(HitTarget { rect: r, action: UiAction::ToggleFeatureTab(tab) });
            }
        }

        // ---- PAGE 3: BEHAVIOR & UPDATES ----
        _ => {
            let gap = 8.0;
            let cw = (area.w - gap * 2.0) / 3.0;
            let ch = (area.h - gap) * 0.5;
            let cards = [
                ("GAMING ZERO-MODE", if inp.cfg.gaming_zero_mode { "Hide & Trim RAM" } else { "Always Visible" }, "Auto-hide in fullscreen games", inp.cfg.gaming_zero_mode, UiAction::ToggleGamingZero),
                ("VOLUME HUD", if inp.cfg.volume_osd { "On (Instant)" } else { "Off" }, "Pill bar on hardware vol keys", inp.cfg.volume_osd, UiAction::ToggleVolumeOsd),
                ("SYNCED LYRICS", if inp.cfg.show_lyrics { "Enabled" } else { "Off" }, "Live song lyrics in Media tab", inp.cfg.show_lyrics, UiAction::ToggleLyrics),
                ("CLOCK SECONDS", if inp.cfg.show_clock_seconds { "HH:MM:SS" } else { "Clean HH:MM" }, "Show seconds on clocks", inp.cfg.show_clock_seconds, UiAction::ToggleClockSeconds),
                ("OLED PIXEL SHIFT", if inp.cfg.oled_pixel_shift { "Active (±1px)" } else { "Off" }, "Anti-burn-in drift every 5 min", inp.cfg.oled_pixel_shift, UiAction::ToggleOledShift),
            ];
            for (i, (k, v, desc, on, act)) in cards.iter().enumerate() {
                let col = i % 3;
                let row = i / 3;
                let r = Rect::new(area.x + col as f32 * (cw + gap), area.y + row as f32 * (ch + gap), cw, ch);
                let hov = is_hovered(inp, r);
                draw_velvet_card(c, pal, r, m.tile_r(), hov, None, alpha);
                c.draw_text(k, &f.mono_10, r.x + 11.0, r.y + 10.0, r.w - 48.0, 14.0, pal.text_muted.fade(alpha), align_left(), f.ellipsis_mono_10.as_ref());
                draw_mini_toggle(c, pal, r.x + r.w - 37.0, r.y + 10.0, 26.0, 14.0, *on, alpha);
                let vy = r.y + ch * 0.44;
                c.draw_text(v, &f.ui_12, r.x + 11.0, vy, r.w - 22.0, 17.0, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
                if !m.is_compact() {
                    c.draw_text(desc, &f.ui_10, r.x + 11.0, vy + 18.0, r.w - 22.0, 14.0, pal.text_muted.fade(0.85 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
                }
                hits.push(HitTarget { rect: r, action: *act });
            }

            // 6th Tile: 1-Click Direct Self-Updater Card
            let ur = Rect::new(area.x + 2.0 * (cw + gap), area.y + (ch + gap), cw, ch);
            let uhov = is_hovered(inp, ur);
            let (u_title, u_sub, u_ico, u_tint, u_prog, u_rim) = match inp.update_state {
                crate::updater::UpdateState::Idle => (
                    "Check for Updates".to_string(),
                    "1-click direct update".to_string(),
                    SvgIcon::Download,
                    pal.accent,
                    None,
                    None,
                ),
                crate::updater::UpdateState::Checking => (
                    "Checking GitHub...".to_string(),
                    "Looking for new release".to_string(),
                    SvgIcon::Refresh,
                    pal.accent,
                    None,
                    Some(pal.accent.with_alpha(0.34)),
                ),
                crate::updater::UpdateState::UpToDate { version } => (
                    "Up to Date".to_string(),
                    format!("Latest {version} installed"),
                    SvgIcon::Check,
                    pal.emerald,
                    None,
                    Some(pal.emerald.with_alpha(0.28)),
                ),
                crate::updater::UpdateState::Downloading { version, pct } => (
                    format!("Updating {version}"),
                    format!("{pct}% · Direct install"),
                    SvgIcon::Download,
                    pal.accent,
                    Some((*pct as f32 / 100.0).clamp(0.04, 1.0)),
                    Some(pal.accent.with_alpha(0.45)),
                ),
                crate::updater::UpdateState::Installing { version } => (
                    format!("Installing {version}"),
                    "Restarting RustyNotch...".to_string(),
                    SvgIcon::Download,
                    pal.emerald,
                    Some(1.0),
                    Some(pal.emerald.with_alpha(0.45)),
                ),
                crate::updater::UpdateState::ManualAvailable { version, .. } => (
                    format!("Update {version}"),
                    "Click to open GitHub".to_string(),
                    SvgIcon::Download,
                    pal.amber,
                    None,
                    Some(pal.amber.with_alpha(0.42)),
                ),
                crate::updater::UpdateState::Failed(msg) => (
                    "Retry Update".to_string(),
                    msg.clone(),
                    SvgIcon::Refresh,
                    pal.danger,
                    None,
                    Some(pal.danger.with_alpha(0.32)),
                ),
            };

            draw_velvet_card(c, pal, ur, m.tile_r(), uhov, u_rim, alpha);
            let ver_hdr = format!("UPDATES · v{}", crate::updater::CURRENT_VERSION);
            c.draw_text(&ver_hdr, &f.mono_10, ur.x + 11.0, ur.y + 10.0, ur.w - 38.0, 14.0, pal.text_muted.fade(alpha), align_left(), f.ellipsis_mono_10.as_ref());
            let b_cx = ur.x + ur.w - 19.0;
            let b_cy = ur.y + 17.0;
            c.fill_circle(b_cx, b_cy, 9.5, u_tint.with_alpha((if uhov { 0.26 } else { 0.16 }) * alpha));
            c.draw_svg_icon(u_ico, b_cx, b_cy, 11.5, u_tint.fade(alpha));

            let vy = ur.y + ch * 0.44;
            c.draw_text(&u_title, &f.ui_12, ur.x + 11.0, vy, ur.w - 22.0, 17.0, pal.text_primary.fade(alpha), align_left(), f.ellipsis_ui_12.as_ref());
            if let Some(frac) = u_prog {
                let bx = ur.x + 11.0;
                let bw = (ur.w - 22.0).max(24.0);
                let by = ur.y + ur.h - 11.0;
                c.fill_rr(bx, by, bw, 4.0, 2.0, pal.track_bg.fade(alpha));
                c.fill_rr(bx, by, (bw * frac).max(6.0), 4.0, 2.0, u_tint.fade(alpha));
                if !m.is_compact() {
                    c.draw_text(&u_sub, &f.ui_10, ur.x + 11.0, vy + 16.0, ur.w - 22.0, 13.0, pal.accent_ink.fade(0.9 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
                }
            } else if !m.is_compact() {
                c.draw_text(&u_sub, &f.ui_10, ur.x + 11.0, vy + 18.0, ur.w - 22.0, 14.0, pal.text_muted.fade(0.85 * alpha), align_left(), f.ellipsis_ui_10.as_ref());
            }
            hits.push(HitTarget { rect: ur, action: UiAction::CheckForUpdates });
        }
    }
}
