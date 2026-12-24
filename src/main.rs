#![windows_subsystem = "windows"]

mod audio;
mod browser_truth;
mod compositor;
mod config;
mod focus;
mod gaming;
mod icons;
mod media;
mod shelf;
mod sport;
mod system;
mod theme;
mod ui;
mod vault;

use crate::audio::AudioEngine;
use crate::compositor::GpuCompositor;
use crate::config::{IdleStyle, NotchScale, OnyxConfig, QuickAppSlot, TabId, ThemeId};
use crate::focus::{FocusEngine, FocusMode};
use crate::gaming::{detect_foreground_context, trim_working_set};
use crate::icons::IconBuffer;
use crate::media::{spawn_media_worker, MediaCmd, MediaSnapshot, SharedMediaPeak};
use crate::shelf::ShelfManager;
use crate::sport::{spawn_sport_worker, SportCmd, SportSnapshot, CLUB_PRESETS};
use crate::system::{
    dock_slot_icon_key, extract_quick_app_icon, launch_quick_app, load_dock_app_icons,
    pick_quick_app_dialog, set_caffeine, spawn_system_worker, trigger_snip, SystemSnapshot,
};
use crate::theme::ThemePalette;
use crate::ui::{
    compute_tab_layout, compute_tab_rect, mixer_visible_rows, render_notch_frame, HitTarget,
    NotchVisualMode, Rect, UiAction, UiFrameInput,
};
use crate::vault::VaultEngine;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MonitorFromPoint, ScreenToClient,
    SetWindowRgn, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey,
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, KillTimer, LoadCursorW, LoadIconW, PeekMessageW,
    PostQuitMessage, RegisterClassW, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos,
    ShowWindow, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HTCLIENT, HTTRANSPARENT,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_SIZEWE, IDI_APPLICATION, MF_CHECKED, MF_SEPARATOR,
    MF_STRING,
    MF_UNCHECKED, MSG, PM_REMOVE, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RETURNCMD, WM_CAPTURECHANGED, WM_CHAR, WM_CLIPBOARDUPDATE, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_RBUTTONUP, WM_SETCURSOR,
    WM_TIMER, WM_USER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const WM_TRAYICON: u32 = WM_USER + 42;
const WM_ONYX_CTL: u32 = WM_USER + 88;
const HOTKEY_TOGGLE_NOTCH: i32 = 1;

const TIMER_FAST: usize = 1; // ~45ms (~22Hz) when audio EQ or mixer active (sleek & low CPU!)
const TIMER_SLOW: usize = 2; // 280ms media/focus/audio/shelf sync
const TIMER_FG_CHECK: usize = 3; // 900ms gaming check (1500ms while hidden in game!)
const TIMER_HOVER: usize = 4; // 8ms hover-intent timer (ONLY active during hover/leave grace!)

const CANVAS_W_DIP: f32 = 684.0;
const CANVAS_H_DIP: f32 = 352.0;

#[derive(Clone, Copy, Debug)]
struct Spring {
    val: f32,
    vel: f32,
    target: f32,
}

impl Spring {
    fn new(v: f32) -> Self {
        Self { val: v, vel: 0.0, target: v }
    }

    fn snap(&mut self, v: f32) {
        self.val = v;
        self.vel = 0.0;
        self.target = v;
    }

    fn step_tuned(&mut self, dt: f32, omega: f32, zeta: f32, eps_x: f32, eps_v: f32) -> bool {
        let dt = dt.clamp(0.0004, 0.025);
        let x0 = self.val - self.target;
        let v0 = self.vel;

        if x0.abs() < eps_x && v0.abs() < eps_v {
            self.val = self.target;
            self.vel = 0.0;
            return false;
        }

        if zeta >= 0.999 {
            let exp = (-omega * dt).exp();
            let c2 = v0 + omega * x0;
            let nx = (x0 + c2 * dt) * exp;
            let nv = (v0 - c2 * omega * dt) * exp;
            self.val = self.target + nx;
            self.vel = nv;
        } else {
            let wd = omega * (1.0 - zeta * zeta).sqrt();
            let exp = (-zeta * omega * dt).exp();
            let cos_t = (wd * dt).cos();
            let sin_t = (wd * dt).sin();
            let b = (v0 + zeta * omega * x0) / wd;
            let nx = exp * (x0 * cos_t + b * sin_t);
            let nv = exp
                * ((b * wd - zeta * omega * x0) * cos_t - (x0 * wd + zeta * omega * b) * sin_t);
            self.val = self.target + nx;
            self.vel = nv;
        }

        if (self.val - self.target).abs() < eps_x && self.vel.abs() < eps_v {
            self.val = self.target;
            self.vel = 0.0;
            false
        } else {
            true
        }
    }

    fn is_active(&self, eps_x: f32, eps_v: f32) -> bool {
        (self.val - self.target).abs() > eps_x || self.vel.abs() > eps_v
    }
}

#[derive(Clone, Copy, Debug)]
struct TabDragState {
    tab: TabId,
    press_at: Instant,
    press_x: f32,
    cursor_x: f32,
    reordering: bool,
    moved: bool,
}

struct App {
    hwnd: HWND,
    dpi: f32,
    cfg: OnyxConfig,
    pal: ThemePalette,
    gpu: GpuCompositor,

    // Core hardware & feature engines
    audio: AudioEngine,
    media_shared: Arc<Mutex<MediaSnapshot>>,
    media_peak: SharedMediaPeak,
    media_tx: mpsc::Sender<MediaCmd>,
    media_cache: MediaSnapshot,
    last_seek_sent: Instant,

    shelf: ShelfManager,
    shelf_scroll: usize,
    focus: FocusEngine,

    sport_shared: Arc<Mutex<SportSnapshot>>,
    sport_tx: mpsc::Sender<SportCmd>,
    sport_cache: SportSnapshot,
    sport_picker_open: bool,
    sport_league_filter: u8, // 0=Popular, 1=LaLiga, 2=Premier, 3=Europe, 4=Saudi+
    sport_search_active: bool,
    sport_search_query: String,
    sport_search_dirty_at: Option<Instant>,

    system_shared: Arc<Mutex<SystemSnapshot>>,
    system_active_flag: Arc<AtomicBool>,
    system_pulse_flag: Arc<AtomicBool>,
    system_wake_tx: mpsc::Sender<()>,
    system_cache: SystemSnapshot,
    quick_app_pick_rx: mpsc::Receiver<(usize, String, String, Option<IconBuffer>)>,
    quick_app_pick_tx: mpsc::Sender<(usize, String, String, Option<IconBuffer>)>,
    quick_app_pick_busy: Arc<AtomicBool>,

    vault: VaultEngine,
    clips_scroll: usize,
    notes_scroll: usize,

    gaming_paused_flag: Arc<AtomicBool>,
    in_gaming_zero_mode: bool,

    // Smooth 360Hz spring state
    w_spring: Spring,
    h_spring: Spring,
    exp_spring: Spring,
    tab_ind_x: Spring,
    tab_ind_w: Spring,
    tab_ind_init: bool,
    tab_trans: Spring,
    tab_dir: f32,
    active_tab: TabId,
    media_mixer_open: bool,
    mixer_scroll: usize,
    settings_page: u8, // 0=Style, 1=Idle Pill, 2=Modules, 3=Behavior
    expanded: bool,
    pinned: bool,
    hovered: bool,
    hover_pos: Option<(f32, f32)>,
    last_hovered_action: Option<UiAction>,
    hover_since: Option<Instant>,
    leave_since: Option<Instant>,
    hover_timer_active: bool,
    fast_timer_active: bool,
    last_rgn: (i32, i32, i32, i32, i32),
    boot_at: Instant,
    did_boot_trim: bool,
    collapsed_since: Option<Instant>,
    did_idle_trim: bool,
    vol_osd_until: Option<Instant>,
    dragging_vol: Option<Rect>,
    dragging_app_vol: Option<(String, Rect)>,
    dragging_seek: Option<Rect>,
    dragging_focus_wheel: Option<(f32, f32)>,
    tab_drag: Option<TabDragState>,
    pending_shelf_drag: Option<(usize, (f32, f32))>,
    last_session_poll: Instant,
    eq_phase: f32,
    oled_shift_x: f32,
    last_oled_shift: Instant,
    toast: Option<(String, Instant)>,

    hits: Vec<HitTarget>,
    notch_rect: Rect,
    last_frame: Instant,
    last_clock_tick: i64,
    dirty: bool,
    tray_added: bool,
}

impl App {
    fn new(hwnd: HWND) -> Option<Self> {
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
        let cfg = OnyxConfig::load();
        let pal = ThemePalette::from_config(&cfg);
        let gpu = GpuCompositor::new(hwnd, CANVAS_W_DIP, CANVAS_H_DIP, dpi).ok()?;

        let gaming_paused_flag = Arc::new(AtomicBool::new(false));
        let media_shared = Arc::new(Mutex::new(MediaSnapshot::default()));
        let media_peak: SharedMediaPeak = Arc::new(AtomicU32::new(0.0_f32.to_bits()));
        let media_tx = spawn_media_worker(
            Arc::clone(&media_shared),
            Arc::clone(&media_peak),
            Arc::clone(&gaming_paused_flag),
        );

        let sport_shared = Arc::new(Mutex::new(SportSnapshot {
            sport_slug: cfg.sport_slug.clone(),
            league_slug: cfg.sport_league.clone(),
            team_id: cfg.sport_team_id.clone(),
            team_name: cfg.sport_team_name.clone(),
            loading: !cfg.sport_team_id.is_empty(),
            ..Default::default()
        }));
        let sport_tx = spawn_sport_worker(
            Arc::clone(&sport_shared),
            Arc::clone(&gaming_paused_flag),
            cfg.sport_slug.clone(),
            cfg.sport_league.clone(),
            cfg.sport_team_id.clone(),
            cfg.sport_team_name.clone(),
            cfg.sport_remind_60m,
            cfg.sport_remind_30m,
            cfg.sport_remind_15m,
            cfg.use_24h_clock,
            cfg.tab_sport,
        );

        let system_shared = Arc::new(Mutex::new(SystemSnapshot::default()));
        let system_active_flag = Arc::new(AtomicBool::new(false));
        let system_pulse_flag = Arc::new(AtomicBool::new(cfg.idle_style == IdleStyle::SystemPulse));
        let system_wake_tx = spawn_system_worker(
            Arc::clone(&system_shared),
            Arc::clone(&system_active_flag),
            Arc::clone(&system_pulse_flag),
            Arc::clone(&gaming_paused_flag),
        );

        let mut shelf = ShelfManager::new();
        shelf.register_drop_target(hwnd);

        let mut audio = AudioEngine::new();
        for (k, buf) in load_dock_app_icons(&cfg.quick_apps) {
            audio.register_icon(k, buf);
        }
        let (quick_app_pick_tx, quick_app_pick_rx) =
            mpsc::channel::<(usize, String, String, Option<IconBuffer>)>();
        let quick_app_pick_busy = Arc::new(AtomicBool::new(false));
        for it in shelf.snapshot_items() {
            if let Some(buf) = crate::icons::extract_shell_file_icon(&it.path) {
                audio.register_icon(format!("shelf:{}", it.path), buf);
            }
        }
        let focus = FocusEngine::new();
        let vault = VaultEngine::new();

        let first_tab = cfg
            .enabled_feature_tabs()
            .into_iter()
            .next()
            .unwrap_or(TabId::Media);

        let sport_picker_open = !cfg.sport_configured;

        let app = Self {
            hwnd,
            dpi,
            cfg,
            pal,
            gpu,
            audio,
            media_shared,
            media_peak,
            media_tx,
            media_cache: MediaSnapshot::default(),
            last_seek_sent: Instant::now(),
            shelf,
            shelf_scroll: 0,
            focus,
            sport_shared,
            sport_tx,
            sport_cache: SportSnapshot::default(),
            sport_picker_open,
            sport_league_filter: 0,
            sport_search_active: false,
            sport_search_query: String::new(),
            sport_search_dirty_at: None,
            system_shared,
            system_active_flag,
            system_pulse_flag,
            system_wake_tx,
            system_cache: SystemSnapshot::default(),
            quick_app_pick_rx,
            quick_app_pick_tx,
            quick_app_pick_busy,
            vault,
            clips_scroll: 0,
            notes_scroll: 0,
            gaming_paused_flag,
            in_gaming_zero_mode: false,
            w_spring: Spring::new(112.0),
            h_spring: Spring::new(28.0),
            exp_spring: Spring::new(0.0),
            tab_ind_x: Spring::new(0.0),
            tab_ind_w: Spring::new(54.0),
            tab_ind_init: false,
            tab_trans: Spring::new(0.0),
            tab_dir: 1.0,
            active_tab: first_tab,
            media_mixer_open: false,
            mixer_scroll: 0,
            settings_page: 0,
            expanded: false,
            pinned: false,
            hovered: false,
            hover_pos: None,
            last_hovered_action: None,
            hover_since: None,
            leave_since: None,
            hover_timer_active: false,
            fast_timer_active: false,
            last_rgn: (0, 0, 0, 0, 0),
            boot_at: Instant::now(),
            did_boot_trim: false,
            collapsed_since: Some(Instant::now()),
            did_idle_trim: false,
            vol_osd_until: None,
            dragging_vol: None,
            dragging_app_vol: None,
            dragging_seek: None,
            dragging_focus_wheel: None,
            tab_drag: None,
            pending_shelf_drag: None,
            last_session_poll: Instant::now(),
            eq_phase: 0.0,
            oled_shift_x: 0.0,
            last_oled_shift: Instant::now(),
            toast: None,
            hits: Vec::with_capacity(80),
            notch_rect: Rect::new((CANVAS_W_DIP - 112.0) * 0.5, 6.0, 112.0, 28.0),
            last_frame: Instant::now(),
            last_clock_tick: chrono::Local::now().timestamp() / 60,
            dirty: true,
            tray_added: false,
        };
        app.reposition_window();

        let (blur_ok, backdrop_ok, drv) = app.gpu.blur_status();
        let log_line = format!(
            "Onyx V4.1 started | dpi={:.0} | d3d={} + D2D1 + DirectWrite-NATURAL | glass_blur={} backdrop={} | audio_out='{}' (vbcable={}) | theme={:?} | shape={:?} | idle={:?} | sport='{}' ({})\n",
            app.dpi,
            drv,
            blur_ok,
            backdrop_ok,
            app.audio.active_output_name,
            app.audio.is_virtual_cable,
            app.cfg.theme,
            app.cfg.corner_style,
            app.cfg.idle_style,
            app.cfg.sport_team_name,
            app.cfg.sport_team_id,
        );
        let _ = std::fs::write(OnyxConfig::data_dir().join("startup.log"), log_line);

        Some(app)
    }

    fn set_hover_timer(&mut self, enable: bool) {
        if enable == self.hover_timer_active {
            return;
        }
        self.hover_timer_active = enable;
        unsafe {
            if enable {
                let _ = SetTimer(self.hwnd, TIMER_HOVER, 8, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_HOVER);
            }
        }
    }

    fn sync_fast_timer(&mut self) {
        let want = !self.in_gaming_zero_mode
            && (self.needs_fast_eq()
                || (self.expanded && self.active_tab == TabId::Media && self.media_mixer_open)
                || self.shelf.is_drag_hovering());
        if want == self.fast_timer_active {
            return;
        }
        self.fast_timer_active = want;
        unsafe {
            if want {
                // 45ms (~22Hz) silky EQ animation with 35% lower WARP CPU than 30Hz!
                let _ = SetTimer(self.hwnd, TIMER_FAST, 45, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_FAST);
            }
        }
    }

    /// Clips the HWND's kernel window region cleanly to the exact visible pill (or Split Island bounds).
    /// Avoids churning `CreateRoundRectRgn` on every intermediate 360Hz frame — updates on morph start & settle!
    fn sync_window_region(&mut self, nx: f32, ny: f32, w: f32, h: f32, radius: f32, exp: f32, morphing: bool) {
        if morphing && !self.expanded && self.last_rgn != (0, 0, 0, 0, 0) {
            return;
        }
        let scale = (self.dpi / 96.0).max(1.0);
        // When Split Island is collapsed, include the satellite bubble on the right (+38 DIP)
        let split_extra = if exp < 0.15 && self.cfg.corner_style.is_split_dual() && !matches!(self.current_mode(), NotchVisualMode::DropZone | NotchVisualMode::VolumeOsd) {
            38.0
        } else {
            0.0
        };
        let ear_extra = if self.cfg.corner_style.is_bezel_merged() { 10.0 } else { 0.0 };
        let pad_x = (if exp > 0.08 { 4.0 } else { 2.0 }) + ear_extra;
        let pad_b = if exp > 0.08 { 6.0 } else { 4.0 };
        let l = ((nx - pad_x) * scale).floor().max(0.0) as i32;
        let t = 0i32;
        let r = ((nx + w + pad_x + split_extra) * scale).ceil() as i32 + 1;
        let b = ((ny + h + pad_b) * scale).ceil() as i32 + 1;
        let ell = (((radius + 4.0) * 2.0 * scale).round() as i32).max(2);

        let key = (l, t, r, b, ell);
        if key == self.last_rgn {
            return;
        }
        self.last_rgn = key;

        unsafe {
            let hrgn = CreateRoundRectRgn(l, t, r, b, ell, ell);
            if !hrgn.is_invalid() {
                if SetWindowRgn(self.hwnd, hrgn, false) == 0 {
                    let _ = DeleteObject(hrgn);
                }
            }
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_millis(1900)));
        self.dirty = true;
    }

    fn set_expanded(&mut self, next: bool) {
        if self.expanded == next {
            return;
        }
        self.expanded = next;
        if next {
            self.collapsed_since = None;
            self.did_idle_trim = false;
            // Pre-expand HWND region immediately so fast clicks during opening register on frame 1!
            let (ew, eh) = self.cfg.scale.expanded_size();
            let nx = (CANVAS_W_DIP - ew) * 0.5;
            let ny = self.cfg.effective_top_margin_px() as f32;
            self.sync_window_region(nx, ny, ew, eh, self.cfg.corner_style.expanded_radius(), 1.0, false);
            if self.active_tab == TabId::System {
                self.system_active_flag.store(true, Ordering::Release);
                let _ = self.system_wake_tx.send(());
            }
        } else {
            self.sport_search_active = false;
            self.collapsed_since = Some(Instant::now());
            self.system_active_flag.store(false, Ordering::Relaxed);
        }
        self.last_frame = Instant::now();
        self.dirty = true;
    }

    fn switch_tab(&mut self, next: TabId) {
        if self.active_tab == next {
            return;
        }
        let tabs = self.cfg.enabled_feature_tabs();
        let old_idx = tabs.iter().position(|&t| t == self.active_tab).unwrap_or(tabs.len());
        let new_idx = tabs.iter().position(|&t| t == next).unwrap_or(tabs.len());
        self.tab_dir = if new_idx >= old_idx { 1.0 } else { -1.0 };
        self.active_tab = next;
        if next == TabId::System {
            self.system_active_flag.store(true, Ordering::Release);
            let _ = self.system_wake_tx.send(());
        } else {
            self.system_active_flag.store(false, Ordering::Release);
        }
        if next != TabId::Sport {
            self.sport_search_active = false;
        } else if !self.cfg.sport_configured {
            self.sport_picker_open = true;
            let _ = self.sport_tx.send(SportCmd::PrefetchPresetLogos);
        }
        self.tab_trans.snap(1.0);
        self.tab_trans.target = 0.0;
        self.last_frame = Instant::now();
        self.dirty = true;
    }

    fn reposition_window(&self) {
        unsafe {
            let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let scale = (self.dpi / 96.0).max(1.0);
                let win_w = (CANVAS_W_DIP * scale).round() as i32;
                let win_h = (CANVAS_H_DIP * scale).round() as i32;
                let mr = mi.rcMonitor;
                let x = mr.left + ((mr.right - mr.left) - win_w) / 2;
                let y = mr.top;
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, win_w, win_h, SWP_NOACTIVATE);
            }
        }
    }

    #[allow(dead_code)]
    fn add_tray_icon(&mut self) {
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAYICON,
                hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
                ..Default::default()
            };
            let tip = "Onyx V4 — Pure Rust Dynamic Notch (Ctrl+Alt+O)";
            for (i, ch) in tip.encode_utf16().take(127).enumerate() {
                nid.szTip[i] = ch;
            }
            self.tray_added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        }
    }

    fn remove_tray_icon(&mut self) {
        if self.tray_added {
            unsafe {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.tray_added = false;
        }
    }

    fn has_matchday_countdown(&self) -> bool {
        if !self.cfg.tab_sport {
            return false;
        }
        let Some(next) = self.sport_cache.upcoming.first() else {
            return false;
        };
        if next.is_tbd() || next.is_postponed_or_canceled() {
            return false;
        }
        if self.cfg.idle_style == IdleStyle::Matchday {
            return true;
        }
        if !self.cfg.show_matchday_countdown_pill {
            return false;
        }
        next.minutes_until_kickoff()
            .map(|mins| (-20..=180).contains(&mins))
            .unwrap_or(false)
    }

    fn has_recent_ft_pill(&self) -> bool {
        self.cfg.tab_sport
            && self.sport_cache.recent_ft_match.is_some()
            && self
                .sport_cache
                .recent_ft_until
                .map(|u| Instant::now() < u)
                .unwrap_or(false)
    }

    fn has_goal_flash(&self) -> bool {
        self.cfg.tab_sport
            && self.cfg.show_live_score_pill
            && self.sport_cache.goal_flash.is_some()
            && self
                .sport_cache
                .goal_flash_until
                .map(|u| Instant::now() < u)
                .unwrap_or(false)
    }

    fn current_mode(&self) -> NotchVisualMode {
        if self.shelf.is_drag_hovering() {
            return NotchVisualMode::DropZone;
        }
        if self.expanded || self.pinned {
            return NotchVisualMode::Expanded;
        }
        if self.cfg.volume_osd && self.vol_osd_until.map_or(false, |u| Instant::now() < u) {
            return NotchVisualMode::VolumeOsd;
        }
        if self.has_goal_flash() {
            return NotchVisualMode::GoalFlash;
        }
        if self.cfg.tab_sport
            && self.cfg.show_live_score_pill
            && matches!(self.cfg.idle_style, IdleStyle::Smart | IdleStyle::Matchday)
            && self.sport_cache.active_reminder.is_some()
            && self
                .sport_cache
                .reminder_until
                .map_or(false, |u| Instant::now() < u)
        {
            return NotchVisualMode::MatchReminder;
        }
        // Active Focus session takes collapsed countdown slot
        if self.focus.running || self.focus.finished {
            return NotchVisualMode::Idle;
        }

        match self.cfg.idle_style {
            IdleStyle::Matchday => {
                if self.cfg.tab_sport && (self.sport_cache.live_match.is_some() || self.has_recent_ft_pill()) {
                    return NotchVisualMode::LiveMatchCompact;
                }
                if self.has_matchday_countdown() {
                    return NotchVisualMode::MatchdayCompact;
                }
                NotchVisualMode::Idle
            }
            IdleStyle::NowPlaying => {
                if self.cfg.tab_media && self.media_cache.has_session {
                    return NotchVisualMode::MediaCompact;
                }
                NotchVisualMode::Idle
            }
            IdleStyle::Smart => {
                if self.cfg.show_live_score_pill
                    && self.cfg.tab_sport
                    && (self.sport_cache.live_match.is_some() || self.has_recent_ft_pill())
                {
                    return NotchVisualMode::LiveMatchCompact;
                }
                if self.cfg.tab_media && self.media_cache.has_session && self.media_cache.is_playing {
                    return NotchVisualMode::MediaCompact;
                }
                if self.has_matchday_countdown() {
                    return NotchVisualMode::MatchdayCompact;
                }
                NotchVisualMode::Idle
            }
            IdleStyle::ClockDate
            | IdleStyle::ClockOnly
            | IdleStyle::SystemPulse
            | IdleStyle::MinimalBar => NotchVisualMode::Idle,
        }
    }

    fn sync_targets(&mut self) {
        let f = self.cfg.scale.idle_width_factor();
        let mode = self.current_mode();
        let (tw, th, te) = match mode {
            NotchVisualMode::DropZone => (376.0, 94.0, 0.0),
            NotchVisualMode::Expanded => {
                let (ew, eh) = self.cfg.scale.expanded_size();
                (ew, eh, 1.0)
            }
            NotchVisualMode::VolumeOsd => (244.0 * f, 32.0, 0.0),
            NotchVisualMode::GoalFlash => (348.0 * f, 34.0, 0.0),
            NotchVisualMode::MatchReminder => (368.0 * f, 34.0, 0.0),
            NotchVisualMode::LiveMatchCompact => {
                // Generous auto-fit width so `90'+4'` / `AET` / `PEN` NEVER clip against crests!
                let live_len = self
                    .sport_cache
                    .live_match
                    .as_ref()
                    .or(self.sport_cache.recent_ft_match.as_ref())
                    .map(|m| m.compact_live_pill().len())
                    .unwrap_or(14);
                let est = (live_len as f32 * 7.4 + 78.0).clamp(218.0, 276.0);
                (est * f, 30.0, 0.0)
            }
            NotchVisualMode::MatchdayCompact => {
                let txt_len = self
                    .sport_cache
                    .upcoming
                    .first()
                    .map(|m| m.compact_matchday_pill(self.cfg.use_24h_clock).len())
                    .unwrap_or(16);
                let est = (txt_len as f32 * 7.2 + 76.0).clamp(212.0, 272.0);
                (est * f, 30.0, 0.0)
            }
            NotchVisualMode::MediaCompact => (278.0 * f, 32.0, 0.0),
            NotchVisualMode::Idle => {
                if self.focus.running || self.focus.finished {
                    let with_eq =
                        self.cfg.tab_media && self.media_cache.has_session && self.media_cache.is_playing;
                    if with_eq {
                        (148.0 * f, 29.0, 0.0)
                    } else {
                        (118.0 * f, 29.0, 0.0)
                    }
                } else {
                    match self.cfg.idle_style {
                        IdleStyle::MinimalBar => (76.0, 9.0, 0.0),
                        IdleStyle::ClockDate => {
                            let base = if self.cfg.show_clock_seconds { 196.0 } else { 172.0 };
                            (base * f, 28.0, 0.0)
                        }
                        IdleStyle::SystemPulse => (182.0 * f, 28.0, 0.0),
                        _ => {
                            if self.shelf.count() > 0
                                && self.cfg.tab_shelf
                                && self.cfg.idle_style == IdleStyle::Smart
                            {
                                (168.0 * f, 28.0, 0.0)
                            } else if self.cfg.show_clock_seconds {
                                (134.0 * f, 28.0, 0.0)
                            } else {
                                (114.0 * f, 28.0, 0.0)
                            }
                        }
                    }
                }
            }
        };

        if (self.w_spring.target - tw).abs() > 0.1
            || (self.h_spring.target - th).abs() > 0.1
            || (self.exp_spring.target - te).abs() > 0.005
        {
            self.w_spring.target = tw;
            self.h_spring.target = th;
            self.exp_spring.target = te;
            self.last_frame = Instant::now();
            self.dirty = true;
        }

        let (ew, _) = self.cfg.scale.expanded_size();
        if let Some((tx, tw_tab)) = compute_tab_rect(&self.cfg, ew, self.active_tab) {
            if !self.tab_ind_init {
                self.tab_ind_x.snap(tx);
                self.tab_ind_w.snap(tw_tab);
                self.tab_ind_init = true;
            } else if (self.tab_ind_x.target - tx).abs() > 0.2
                || (self.tab_ind_w.target - tw_tab).abs() > 0.2
            {
                self.tab_ind_x.target = tx;
                self.tab_ind_w.target = tw_tab;
                self.dirty = true;
            }
        }
    }

    fn is_morphing(&self) -> bool {
        if self.in_gaming_zero_mode {
            return false;
        }
        self.w_spring.is_active(0.08, 0.35)
            || self.h_spring.is_active(0.08, 0.35)
            || self.exp_spring.is_active(0.003, 0.015)
            || (self.expanded
                && (self.tab_ind_x.is_active(0.12, 0.5)
                    || self.tab_ind_w.is_active(0.12, 0.5)
                    || self.tab_trans.is_active(0.004, 0.02)))
    }

    fn is_actively_dragging(&self) -> bool {
        if self.in_gaming_zero_mode {
            return false;
        }
        self.dragging_vol.is_some()
            || self.dragging_app_vol.is_some()
            || self.dragging_seek.is_some()
            || self.dragging_focus_wheel.is_some()
            || self.tab_drag.map_or(false, |td| td.reordering)
    }

    fn needs_fast_eq(&self) -> bool {
        if self.in_gaming_zero_mode {
            return false;
        }
        let peak_now = f32::from_bits(self.media_peak.load(Ordering::Acquire));
        let visual_moving = peak_now > 0.003 || self.audio.live_peak > 0.025;
        self.media_cache.has_session
            && self.media_cache.is_playing
            && visual_moving
            && ((self.expanded && self.active_tab == TabId::Media)
                || self.current_mode() == NotchVisualMode::MediaCompact
                || (self.focus.running && !self.expanded))
    }

    fn enter_gaming_zero_mode(&mut self) {
        if self.in_gaming_zero_mode {
            return;
        }
        self.in_gaming_zero_mode = true;
        self.expanded = false;
        self.hovered = false;
        self.sport_search_active = false;
        self.tab_drag = None;
        self.dragging_vol = None;
        self.dragging_app_vol = None;
        self.dragging_seek = None;
        self.dragging_focus_wheel = None;
        self.hover_since = None;
        self.leave_since = None;
        self.set_hover_timer(false);
        self.fast_timer_active = false;
        self.gaming_paused_flag.store(true, Ordering::Release);
        self.system_active_flag.store(false, Ordering::Release);
        self.system_pulse_flag.store(false, Ordering::Release);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = KillTimer(self.hwnd, TIMER_FAST);
            let _ = KillTimer(self.hwnd, TIMER_SLOW);
            let _ = SetTimer(self.hwnd, TIMER_FG_CHECK, 1500, None);
        }
        self.gpu.suspend_gpu();
        trim_working_set();
    }

    fn exit_gaming_zero_mode(&mut self) {
        if !self.in_gaming_zero_mode {
            return;
        }
        self.in_gaming_zero_mode = false;
        self.gaming_paused_flag.store(false, Ordering::Release);
        self.system_pulse_flag
            .store(self.cfg.idle_style == IdleStyle::SystemPulse, Ordering::Release);
        let _ = self.gpu.ensure_gpu();
        self.reposition_window();
        unsafe {
            let _ = SetTimer(self.hwnd, TIMER_SLOW, 280, None);
            let _ = SetTimer(self.hwnd, TIMER_FG_CHECK, 900, None);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        self.last_rgn = (0, 0, 0, 0, 0);
        self.sync_fast_timer();
        self.last_frame = Instant::now();
        self.dirty = true;
        self.render_now();
    }

    fn check_foreground_gaming(&mut self) {
        if !self.cfg.gaming_zero_mode {
            if self.in_gaming_zero_mode {
                self.exit_gaming_zero_mode();
            }
            return;
        }
        let ctx = detect_foreground_context(self.hwnd);
        if ctx.is_game_active {
            self.enter_gaming_zero_mode();
        } else if self.in_gaming_zero_mode {
            self.exit_gaming_zero_mode();
        }
    }

    fn poll_slow_workers(&mut self) {
        if self.in_gaming_zero_mode {
            return;
        }

        // 0. Debounced universal club search dispatch (snappy 220ms!)
        if let Some(dirty_at) = self.sport_search_dirty_at {
            if dirty_at.elapsed() >= Duration::from_millis(220) {
                self.sport_search_dirty_at = None;
                let q = self.sport_search_query.trim().to_string();
                if q.len() >= 2 {
                    let _ = self.sport_tx.send(SportCmd::SearchTeams(q));
                } else {
                    let _ = self.sport_tx.send(SportCmd::ClearSearch);
                }
            }
        }

        // 1. OLE Drop Queue -> Auto-open Shelf tab
        let dropped = self.shelf.drain_pending_drops();
        if dropped > 0 {
            for it in self.shelf.snapshot_items().iter().take(dropped + 2) {
                let ikey = format!("shelf:{}", it.path);
                if !self.audio.app_icons.contains_key(&ikey) {
                    if let Some(buf) = crate::icons::extract_shell_file_icon(&it.path) {
                        self.audio.register_icon(ikey, buf);
                    }
                }
            }
            self.switch_tab(TabId::Shelf);
            self.set_expanded(true);
            self.show_toast(format!(
                "Parked {} file(s) on Shelf — drag out anytime!",
                dropped
            ));
        }

        // 2. Core Audio Events
        if self.audio.poll_events() {
            if self.cfg.volume_osd && !self.expanded {
                self.vol_osd_until = Some(Instant::now() + Duration::from_millis(1350));
            }
            self.dirty = true;
        }
        if let Some(u) = self.vol_osd_until {
            if Instant::now() >= u {
                self.vol_osd_until = None;
                self.dirty = true;
            }
        }
        if let Some((_, u)) = &self.toast {
            if Instant::now() >= *u {
                self.toast = None;
                self.dirty = true;
            }
        }

        // 2b. Receive completed background Quick-App File Picker results (0ms UI stall!)
        while let Ok((slot_idx, name, path, icon_opt)) = self.quick_app_pick_rx.try_recv() {
            self.cfg.normalize_quick_apps();
            if let Some(slot) = self.cfg.quick_apps.get_mut(slot_idx) {
                slot.name = name.clone();
                slot.path = path;
                self.cfg.save();
                if let Some(buf) = icon_opt {
                    self.audio.register_icon(dock_slot_icon_key(slot_idx), buf);
                }
                self.show_toast(format!("Pinned {} · Right-click to edit", name));
                self.dirty = true;
            }
        }

        // 3. WASAPI per-app mixer refresh (only when needed)
        let need_session_poll = (self.expanded && self.active_tab == TabId::Media)
            || (self.audio.is_virtual_cable
                && (self.audio.muted || self.audio.volume < 0.99)
                && self.last_session_poll.elapsed() >= Duration::from_millis(1100));
        if need_session_poll && self.dragging_app_vol.is_none() {
            self.audio.refresh_sessions();
            self.last_session_poll = Instant::now();
            if self.expanded && self.active_tab == TabId::Media && self.media_mixer_open {
                self.dirty = true;
            }
        }

        // 4. Sync Event-Driven Media + WASAPI Oracle snapshot
        if self.dragging_seek.is_none() {
            if let Ok(g) = self.media_shared.lock() {
                let changed = g.has_session != self.media_cache.has_session
                    || g.is_playing != self.media_cache.is_playing
                    || g.is_audible != self.media_cache.is_audible
                    || g.is_app_muted != self.media_cache.is_app_muted
                    || g.is_pinned != self.media_cache.is_pinned
                    || g.title != self.media_cache.title
                    || g.artist != self.media_cache.artist
                    || g.source != self.media_cache.source
                    || g.session_id != self.media_cache.session_id
                    || g.art_version != self.media_cache.art_version
                    || g.session_count != self.media_cache.session_count
                    || g.can_seek != self.media_cache.can_seek
                    || g.can_prev != self.media_cache.can_prev
                    || g.can_next != self.media_cache.can_next
                    || g.is_live_stream != self.media_cache.is_live_stream
                    || (g.playback_rate - self.media_cache.playback_rate).abs() > 0.01
                    || (g.duration_secs - self.media_cache.duration_secs).abs() > 0.5
                    || (g.live_position_secs() - self.media_cache.live_position_secs()).abs() > 0.9;
                if changed {
                    self.media_cache = g.clone();
                    self.dirty = true;
                }
            }
        }
        // Tick visible timeline smoothly every poll while playing
        if self.expanded
            && self.active_tab == TabId::Media
            && self.media_cache.has_session
            && self.media_cache.is_playing
            && !self.media_cache.is_live_stream
        {
            self.dirty = true;
        }

        // 5. Sync Sport snapshot (monotonic data_version + logos_version catches EVERY change immediately!)
        if let Ok(g) = self.sport_shared.lock() {
            let changed = g.data_version != self.sport_cache.data_version
                || g.logos_version != self.sport_cache.logos_version
                || g.loading != self.sport_cache.loading
                || g.team_id != self.sport_cache.team_id;
            if changed {
                self.sport_cache = g.clone();
                self.dirty = true;
            }
        }

        // 6. Sync System telemetry (full when System tab open; ultra-light CPU/RAM only if SystemPulse pill active!)
        let want_sys = self.expanded && self.active_tab == TabId::System;
        let want_pulse = !self.expanded && self.cfg.idle_style == IdleStyle::SystemPulse;
        self.system_active_flag.store(want_sys, Ordering::Release);
        self.system_pulse_flag.store(want_pulse, Ordering::Release);
        if want_sys || want_pulse {
            if let Ok(g) = self.system_shared.lock() {
                if (g.cpu_pct - self.system_cache.cpu_pct).abs() > 0.4
                    || (g.ram_pct - self.system_cache.ram_pct).abs() > 0.2
                    || want_sys
                {
                    self.system_cache = g.clone();
                    self.dirty = true;
                }
            }
        }

        // 7. Focus timer tick
        let (ticked, finished_mode) = self.focus.tick();
        if ticked {
            self.dirty = true;
        }
        if let Some(fmode) = finished_mode {
            self.switch_tab(TabId::Focus);
            self.set_expanded(true);
            match fmode {
                FocusMode::Focus => self.show_toast("Focus session complete & saved!"),
                FocusMode::Break => self.show_toast("Break complete — ready to focus!"),
            }
        }

        // 8. Clock boundary check (seconds or minutes)
        let cur_tick = if self.cfg.show_clock_seconds {
            chrono::Local::now().timestamp()
        } else {
            chrono::Local::now().timestamp() / 60
        };
        if cur_tick != self.last_clock_tick {
            self.last_clock_tick = cur_tick;
            self.dirty = true;
        }

        // 9. OLED burn-in micro-pixel shift
        if self.cfg.oled_pixel_shift
            && !self.expanded
            && self.last_oled_shift.elapsed() >= Duration::from_secs(300)
        {
            self.last_oled_shift = Instant::now();
            self.oled_shift_x = match self.oled_shift_x as i32 {
                0 => 1.0,
                1 => -1.0,
                _ => 0.0,
            };
            self.dirty = true;
        }

        // 10. Post-boot & post-collapse idle working-set trim (keeps idle RAM ~24-32 MB all day!)
        if !self.did_boot_trim && !self.expanded && self.boot_at.elapsed() >= Duration::from_secs(5) {
            self.did_boot_trim = true;
            trim_working_set();
        }
        if !self.expanded && !self.did_idle_trim {
            if self
                .collapsed_since
                .map(|t| t.elapsed() >= Duration::from_secs(30))
                .unwrap_or(false)
            {
                self.did_idle_trim = true;
                trim_working_set();
            }
        }

        self.sync_fast_timer();
        if self.expanded
            && !self.pinned
            && !self.sport_search_active
            && self.dragging_vol.is_none()
            && self.dragging_app_vol.is_none()
            && self.dragging_seek.is_none()
            && self.dragging_focus_wheel.is_none()
            && self.tab_drag.is_none()
            && !self.shelf.is_drag_hovering()
        {
            unsafe {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    let _ = ScreenToClient(self.hwnd, &mut pt);
                    let scale = (self.dpi / 96.0).max(1.0);
                    let px = pt.x as f32 / scale;
                    let py = pt.y as f32 / scale;
                    let pad = 12.0;
                    let inside = px >= self.notch_rect.x - pad
                        && px <= self.notch_rect.x + self.notch_rect.w + pad
                        && py >= 0.0
                        && py <= self.notch_rect.y + self.notch_rect.h + pad;
                    if !inside {
                        self.hovered = false;
                        self.hover_pos = None;
                        self.last_hovered_action = None;
                        if self.leave_since.is_none() {
                            self.leave_since = Some(Instant::now());
                            self.set_hover_timer(true);
                        }
                    }
                }
            }
        }
    }

    fn tick_hover_intent(&mut self) {
        if self.in_gaming_zero_mode {
            return;
        }
        // Long-press on top tab (>= 210ms) lifts it smoothly into live Reorder Mode!
        if let Some(ref mut td) = self.tab_drag {
            if !td.reordering && td.press_at.elapsed() >= Duration::from_millis(210) {
                td.reordering = true;
                self.dirty = true;
                unsafe {
                    if let Ok(hc) = LoadCursorW(None, IDC_SIZEWE) {
                        let _ = SetCursor(hc);
                    }
                }
            }
        }
        if let Some(hs) = self.hover_since {
            if hs.elapsed() >= Duration::from_millis(32) {
                self.hover_since = None;
                if self.hovered && !self.expanded {
                    self.set_expanded(true);
                }
            }
        }
        if let Some(ls) = self.leave_since {
            if ls.elapsed() >= Duration::from_millis(190) {
                self.leave_since = None;
                if !self.hovered
                    && self.expanded
                    && !self.pinned
                    && !self.sport_search_active
                    && self.dragging_vol.is_none()
                    && self.dragging_app_vol.is_none()
                    && self.dragging_seek.is_none()
                    && self.dragging_focus_wheel.is_none()
                    && self.tab_drag.is_none()
                {
                    self.set_expanded(false);
                }
            }
        }
        let waiting_tab_hold = self.tab_drag.map_or(false, |td| !td.reordering);
        if self.hover_since.is_none() && self.leave_since.is_none() && !waiting_tab_hold {
            self.set_hover_timer(false);
        }
    }

    fn tick_eq(&mut self, dt: f32) {
        if self.in_gaming_zero_mode {
            return;
        }
        if self.needs_fast_eq() {
            self.eq_phase += dt.clamp(0.001, 0.06) * 5.8;
            if self.eq_phase > 1000.0 {
                self.eq_phase -= 1000.0;
            }
            let app_peak = f32::from_bits(self.media_peak.load(Ordering::Acquire));
            self.audio.sample_live_meter(
                self.media_cache.is_playing,
                Some(app_peak),
                self.eq_phase,
            );
            self.dirty = true;
        } else if self.audio.live_peak > 0.01 {
            // Smoothly settle EQ down to zero when music pauses/silences
            self.audio.sample_live_meter(false, Some(0.0), self.eq_phase);
            self.dirty = true;
        }
        if self.expanded && self.active_tab == TabId::Media && self.media_mixer_open {
            self.audio.sample_session_peaks();
            self.dirty = true;
        }
        if self.shelf.is_drag_hovering() {
            self.dirty = true;
        }
    }

    fn step_and_render(&mut self) {
        if self.in_gaming_zero_mode {
            return;
        }
        self.sync_targets();
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        let mut moved = false;
        moved |= self.w_spring.step_tuned(dt, 30.0, 0.91, 0.08, 0.35);
        moved |= self.h_spring.step_tuned(dt, 30.0, 0.91, 0.08, 0.35);
        moved |= self.exp_spring.step_tuned(dt, 34.0, 1.0, 0.003, 0.015);
        moved |= self.tab_ind_x.step_tuned(dt, 36.0, 0.92, 0.12, 0.5);
        moved |= self.tab_ind_w.step_tuned(dt, 36.0, 0.92, 0.12, 0.5);
        moved |= self.tab_trans.step_tuned(dt, 38.0, 1.0, 0.004, 0.02);

        if moved || self.dirty {
            self.dirty = false;
            self.render_now();
        }
    }

    fn render_now(&mut self) {
        if self.in_gaming_zero_mode {
            return;
        }
        let w = self.w_spring.val;
        let h = self.h_spring.val;
        let exp = self.exp_spring.val.clamp(0.0, 1.0);
        let shift = if exp < 0.05 { self.oled_shift_x } else { 0.0 };
        let morphing = self.is_morphing();
        let mode = self.current_mode();
        let split_offset = if exp < 0.12
            && self.cfg.corner_style.is_split_dual()
            && !matches!(mode, NotchVisualMode::DropZone | NotchVisualMode::VolumeOsd)
            && !(mode == NotchVisualMode::Idle && self.cfg.idle_style == IdleStyle::MinimalBar)
        {
            -17.0 // Visually center the [Main Pill + 6px gap + Satellite Bubble] pair!
        } else {
            0.0
        };
        let raw_nx = (CANVAS_W_DIP - w) * 0.5 + shift + split_offset;
        let nx = if morphing { raw_nx } else { raw_nx.round() };
        let ny = (self.cfg.effective_top_margin_px() as f32).round();

        let cr_col = self.cfg.corner_style.collapsed_radius(h);
        let cr_exp = self.cfg.corner_style.expanded_radius();
        let radius = cr_col + (cr_exp - cr_col) * exp;

        self.notch_rect = Rect::new(nx, ny, w, h);

        self.sync_window_region(nx, ny, w, h, radius, exp, morphing);
        self.gpu
            .update_glass_backdrop(self.pal.uses_gpu_glass, nx, ny, w, h, radius);

        // Sync dual-mip album art, direct media player icon, dual-mip dark club crests, & mixer/shelf icons
        self.gpu.sync_album_art(
            self.media_cache.art_version,
            self.media_cache.art_bgra.as_ref(),
            self.media_cache.art_mini_bgra.as_ref(),
        );
        self.gpu.sync_media_source_icon(
            &self.media_cache.source_key,
            self.media_cache.source_icon.as_ref(),
        );
        self.gpu
            .sync_sport_logos(self.sport_cache.logos_version, &self.sport_cache.logos);
        self.gpu
            .sync_app_icons(self.audio.icons_version, &self.audio.app_icons);

        let shelf_items = self.shelf.snapshot_items();
        let toast_str = self.toast.as_ref().map(|(s, _)| s.as_str());

        let inp = UiFrameInput {
            canvas_w: CANVAS_W_DIP,
            notch_x: nx,
            notch_y: ny,
            notch_w: w,
            notch_h: h,
            radius,
            expand_t: exp,
            tab_ind_x: self.tab_ind_x.val,
            tab_ind_w: self.tab_ind_w.val,
            tab_slide_t: self.tab_trans.val.clamp(0.0, 1.0),
            tab_slide_dir: self.tab_dir,
            mode,
            active_tab: self.active_tab,
            media_mixer_open: self.media_mixer_open,
            mixer_scroll: self.mixer_scroll,
            settings_page: self.settings_page,
            sport_picker_open: self.sport_picker_open || !self.cfg.sport_configured,
            sport_league_filter: self.sport_league_filter,
            sport_search_active: self.sport_search_active,
            sport_search_query: &self.sport_search_query,
            pinned: self.pinned,
            hover_pos: self.hover_pos,
            dragging_tab: self.tab_drag.and_then(|td| if td.reordering { Some((td.tab, td.cursor_x)) } else { None }),
            dragging_vol_active: self.dragging_vol.is_some(),
            dragging_seek_active: self.dragging_seek.is_some(),
            dragging_focus_wheel: self.dragging_focus_wheel.is_some(),
            dragging_app_vol_key: self.dragging_app_vol.as_ref().map(|(k, _)| k.as_str()),
            cfg: &self.cfg,
            pal: &self.pal,
            media: &self.media_cache,
            audio: &self.audio,
            shelf_items: &shelf_items,
            shelf_scroll: self.shelf_scroll,
            focus: &self.focus,
            sport: &self.sport_cache,
            system: &self.system_cache,
            vault: &self.vault,
            clips_scroll: self.clips_scroll,
            notes_scroll: self.notes_scroll,
            toast: toast_str,
        };

        let hits = &mut self.hits;
        self.gpu.draw_frame(morphing, |canvas| {
            render_notch_frame(canvas, &inp, hits);
        });
    }

    fn execute_action(&mut self, action: UiAction, click_x: f32) {
        match action {
            UiAction::ExpandToTab(t) => {
                self.switch_tab(t);
                self.set_expanded(true);
            }
            UiAction::SelectTab(t) => {
                self.switch_tab(t);
            }
            UiAction::TogglePin => {
                self.pinned = !self.pinned;
                self.show_toast(if self.pinned {
                    "Notch pinned open"
                } else {
                    "Notch unpinned"
                });
            }
            UiAction::ToggleSettings => {
                if self.active_tab == TabId::Settings {
                    let first = self.cfg.enabled_feature_tabs()[0];
                    self.switch_tab(first);
                } else {
                    self.switch_tab(TabId::Settings);
                }
            }
            UiAction::MediaPrev => {
                if self.media_cache.can_prev || self.media_cache.is_fallback {
                    let _ = self.media_tx.send(MediaCmd::Prev);
                }
            }
            UiAction::MediaPlayPause => {
                if self.media_cache.has_session {
                    let cur_pos = self.media_cache.live_position_secs();
                    self.media_cache.position_secs = cur_pos;
                    self.media_cache.timeline_updated_at = Some(Instant::now());
                    self.media_cache.is_playing = !self.media_cache.is_playing;
                    self.dirty = true;
                }
                let _ = self.media_tx.send(MediaCmd::PlayPause);
            }
            UiAction::MediaNext => {
                if self.media_cache.can_next || self.media_cache.is_fallback {
                    let _ = self.media_tx.send(MediaCmd::Next);
                }
            }
            UiAction::MediaCycleSession => {
                let _ = self.media_tx.send(MediaCmd::CycleSession);
                if self.media_cache.sessions.len() > 1 {
                    let next_src = &self.media_cache.sessions[1].source;
                    self.show_toast(format!("Pinned media: {}", next_src));
                }
            }
            UiAction::MediaTogglePin => {
                let _ = self.media_tx.send(MediaCmd::TogglePin);
                self.show_toast(if self.media_cache.is_pinned {
                    "Media auto-detect restored"
                } else {
                    "Pinned active media source"
                });
            }
            UiAction::MediaUnmuteApp => {
                if !self.media_cache.source_key.is_empty() {
                    self.audio.toggle_app_mute(&self.media_cache.source_key);
                    let _ = self.media_tx.send(MediaCmd::ForceRefresh);
                    self.dirty = true;
                }
            }
            UiAction::MediaSeekBar => {
                if let Some(hit) = self
                    .hits
                    .iter()
                    .find(|h| h.action == UiAction::MediaSeekBar)
                    .copied()
                {
                    // Visual scrub track runs 4px inset from padded hit rect
                    let track_r = Rect::new(hit.rect.x + 4.0, hit.rect.y, (hit.rect.w - 8.0).max(1.0), hit.rect.h);
                    let frac = ((click_x - track_r.x) / track_r.w).clamp(0.0, 1.0);
                    if self.media_cache.duration_secs > 1.0 {
                        self.media_cache.position_secs =
                            frac as f64 * self.media_cache.duration_secs;
                        self.media_cache.timeline_updated_at = Some(Instant::now());
                    }
                    // Commit seek cleanly on WM_LBUTTONUP (instant on single click, zero YouTube mid-drag stutter!)
                    self.last_seek_sent = Instant::now();
                    self.dragging_seek = Some(track_r);
                    self.dirty = true;
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                }
            }
            UiAction::MediaToggleMixer => {
                self.media_mixer_open = !self.media_mixer_open;
                self.mixer_scroll = 0;
                if self.media_mixer_open {
                    self.audio.refresh_sessions();
                    self.last_session_poll = Instant::now();
                }
                self.dirty = true;
            }
            UiAction::AudioToggleMute => {
                self.audio.toggle_mute();
                self.dirty = true;
            }
            UiAction::AudioVolumeSlider => {
                if let Some(hit) = self
                    .hits
                    .iter()
                    .find(|h| h.action == UiAction::AudioVolumeSlider)
                    .copied()
                {
                    let track_r = Rect::new(hit.rect.x + 4.0, hit.rect.y, (hit.rect.w - 8.0).max(1.0), hit.rect.h);
                    let frac = ((click_x - track_r.x) / track_r.w).clamp(0.0, 1.0);
                    self.audio.set_volume_throttled(frac, true);
                    self.dragging_vol = Some(track_r);
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.dirty = true;
                }
            }
            UiAction::AudioAppToggleMute(idx) => {
                if let Some(key) = self.audio.sessions.get(idx).map(|s| s.key.clone()) {
                    self.audio.toggle_app_mute(&key);
                    let _ = self.media_tx.send(MediaCmd::ForceRefresh);
                    self.dirty = true;
                }
            }
            UiAction::AudioAppVolumeSlider(idx) => {
                if let (Some(key), Some(hit)) = (
                    self.audio.sessions.get(idx).map(|s| s.key.clone()),
                    self.hits
                        .iter()
                        .find(|h| h.action == UiAction::AudioAppVolumeSlider(idx))
                        .copied(),
                ) {
                    let track_r = Rect::new(hit.rect.x + 3.0, hit.rect.y, (hit.rect.w - 6.0).max(1.0), hit.rect.h);
                    let frac = ((click_x - track_r.x) / track_r.w).clamp(0.0, 1.0);
                    self.audio.set_app_volume_throttled(&key, frac, true);
                    self.dragging_app_vol = Some((key, track_r));
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.dirty = true;
                }
            }
            UiAction::AudioCycleOutput => {
                if let Some(name) = self.audio.cycle_output_device() {
                    self.show_toast(format!("Audio Output: {}", name));
                }
            }
            UiAction::ShelfDragAll => {
                let paths: Vec<String> = self
                    .shelf
                    .snapshot_items()
                    .into_iter()
                    .map(|i| i.path)
                    .collect();
                if !paths.is_empty() {
                    let moved = self.shelf.start_drag_out(&paths);
                    if moved {
                        self.show_toast("Moved all files from Shelf");
                    }
                    self.dirty = true;
                }
            }
            UiAction::ShelfCopyAll => {
                let paths: Vec<String> = self
                    .shelf
                    .snapshot_items()
                    .into_iter()
                    .map(|i| i.path)
                    .collect();
                if ShelfManager::copy_files_to_clipboard(&paths) {
                    self.show_toast(format!(
                        "Copied {} file(s) — press Ctrl+V anywhere",
                        paths.len()
                    ));
                }
            }
            UiAction::ShelfClearAll => {
                self.shelf.clear_all();
                self.shelf_scroll = 0;
                self.show_toast("Cleared File Shelf");
            }
            UiAction::ShelfItemRemove(idx) => {
                self.shelf.remove_index(idx);
                self.dirty = true;
            }
            UiAction::ShelfItemDrag(idx) => {
                let items = self.shelf.snapshot_items();
                if let Some(it) = items.get(idx) {
                    if ShelfManager::copy_files_to_clipboard(&[it.path.clone()]) {
                        self.show_toast(format!("Copied '{}' — drag out or Ctrl+V", it.name));
                    }
                }
            }
            UiAction::FocusPreset(m) => {
                self.focus.set_minutes(m);
                self.dirty = true;
            }
            UiAction::FocusAdjust(d) => {
                self.focus.adjust_minutes(d);
                self.dirty = true;
            }
            UiAction::FocusCycleTag => {
                self.focus.cycle_tag();
                self.dirty = true;
            }
            UiAction::FocusToggleMode => {
                self.focus.toggle_mode();
                self.dirty = true;
            }
            UiAction::FocusStartBreak => {
                self.focus.start_quick_break(5);
                self.dirty = true;
            }
            UiAction::FocusStartFresh => {
                self.focus.start_fresh_focus();
                self.dirty = true;
            }
            UiAction::FocusWheelDrag | UiAction::FocusDayBar(_) => {}
            UiAction::FocusToggle => {
                self.focus.toggle();
                self.dirty = true;
            }
            UiAction::FocusReset => {
                self.focus.reset();
                self.dirty = true;
            }
            UiAction::FocusLogEarly => {
                if let Some(m) = self.focus.log_early_and_reset() {
                    self.show_toast(format!("Logged {}m {} session!", m, self.focus.current_tag()));
                } else {
                    self.show_toast("Need at least 1 min elapsed to save");
                }
            }
            UiAction::SportOpenPicker => {
                self.sport_picker_open = true;
                self.sport_search_active = false;
                let _ = self.sport_tx.send(SportCmd::PrefetchPresetLogos);
                self.dirty = true;
            }
            UiAction::SportClosePicker => {
                if self.cfg.sport_configured {
                    self.sport_picker_open = false;
                    self.sport_search_active = false;
                    self.sport_search_query.clear();
                    let _ = self.sport_tx.send(SportCmd::ClearSearch);
                    self.dirty = true;
                }
            }
            UiAction::SportFocusSearch => {
                self.sport_search_active = true;
                unsafe {
                    let _ = SetForegroundWindow(self.hwnd);
                }
                self.dirty = true;
            }
            UiAction::SportClearSearch => {
                self.sport_search_query.clear();
                self.sport_search_active = false;
                self.sport_search_dirty_at = None;
                let _ = self.sport_tx.send(SportCmd::ClearSearch);
                self.dirty = true;
            }
            UiAction::SportSetFilter(f) => {
                self.sport_league_filter = f;
                self.sport_search_active = false;
                self.sport_search_query.clear();
                let _ = self.sport_tx.send(SportCmd::ClearSearch);
                self.dirty = true;
            }
            UiAction::SportSelectClub(idx) => {
                if let Some(club) = CLUB_PRESETS.get(idx) {
                    self.cfg.sport_configured = true;
                    self.cfg.sport_slug = club.sport_slug.to_string();
                    self.cfg.sport_league = club.league_slug.to_string();
                    self.cfg.sport_team_id = club.id.to_string();
                    self.cfg.sport_team_name = club.name.to_string();
                    self.cfg.save();
                    self.sport_picker_open = false;
                    self.sport_search_active = false;
                    self.sport_search_query.clear();
                    // Instant 0ms optimistic UI swap before background fetch returns
                    if self.sport_cache.team_id != club.id
                        || self.sport_cache.league_slug != club.league_slug
                    {
                        self.sport_cache.sport_slug = club.sport_slug.to_string();
                        self.sport_cache.league_slug = club.league_slug.to_string();
                        self.sport_cache.team_id = club.id.to_string();
                        self.sport_cache.team_name = club.name.to_string();
                        self.sport_cache.team_abbr = club.abbr.to_string();
                        self.sport_cache.record.clear();
                        self.sport_cache.standing.clear();
                        self.sport_cache.live_match = None;
                        self.sport_cache.upcoming.clear();
                        self.sport_cache.recent.clear();
                        self.sport_cache.loading = true;
                    }
                    let _ = self.sport_tx.send(SportCmd::ClearSearch);
                    let _ = self.sport_tx.send(SportCmd::SetTeam {
                        sport_slug: club.sport_slug.to_string(),
                        league_slug: club.league_slug.to_string(),
                        team_id: club.id.to_string(),
                        team_name: club.name.to_string(),
                    });
                    self.show_toast(format!("Following {}", club.name));
                }
            }
            UiAction::SportSelectSearch(idx) => {
                if let Some(res) = self.sport_cache.search_results.get(idx).cloned() {
                    self.cfg.sport_configured = true;
                    self.cfg.sport_slug = res.sport_slug.clone();
                    self.cfg.sport_league = res.league_slug.clone();
                    self.cfg.sport_team_id = res.id.clone();
                    self.cfg.sport_team_name = res.name.clone();
                    self.cfg.save();
                    self.sport_picker_open = false;
                    self.sport_search_active = false;
                    self.sport_search_query.clear();
                    if self.sport_cache.team_id != res.id
                        || self.sport_cache.league_slug != res.league_slug
                    {
                        self.sport_cache.sport_slug = res.sport_slug.clone();
                        self.sport_cache.league_slug = res.league_slug.clone();
                        self.sport_cache.team_id = res.id.clone();
                        self.sport_cache.team_name = res.name.clone();
                        self.sport_cache.team_abbr = res.abbr.clone();
                        self.sport_cache.record.clear();
                        self.sport_cache.standing.clear();
                        self.sport_cache.live_match = None;
                        self.sport_cache.upcoming.clear();
                        self.sport_cache.recent.clear();
                        self.sport_cache.loading = true;
                    }
                    let _ = self.sport_tx.send(SportCmd::ClearSearch);
                    let _ = self.sport_tx.send(SportCmd::SetTeam {
                        sport_slug: res.sport_slug,
                        league_slug: res.league_slug,
                        team_id: res.id,
                        team_name: res.name.clone(),
                    });
                    self.show_toast(format!("Following {}", res.name));
                }
            }
            UiAction::SportRefresh => {
                let _ = self.sport_tx.send(SportCmd::RefreshNow);
                self.show_toast("Refreshing fixtures & logos...");
            }
            UiAction::SportToggleRemind(mins) => {
                match mins {
                    60 => self.cfg.sport_remind_60m = !self.cfg.sport_remind_60m,
                    30 => self.cfg.sport_remind_30m = !self.cfg.sport_remind_30m,
                    15 => self.cfg.sport_remind_15m = !self.cfg.sport_remind_15m,
                    _ => {}
                }
                self.cfg.save();
                let _ = self.sport_tx.send(SportCmd::SetReminders {
                    r60: self.cfg.sport_remind_60m,
                    r30: self.cfg.sport_remind_30m,
                    r15: self.cfg.sport_remind_15m,
                });
                self.dirty = true;
            }
            UiAction::SportDismissReminder => {
                if let Ok(mut g) = self.sport_shared.lock() {
                    g.active_reminder = None;
                    g.reminder_until = None;
                    g.goal_flash = None;
                    g.goal_flash_until = None;
                }
                self.sport_cache.active_reminder = None;
                self.sport_cache.goal_flash = None;
                self.switch_tab(TabId::Sport);
                self.set_expanded(true);
            }
            UiAction::QuickAppLaunch(slot_idx) => {
                if let Some(slot) = self.cfg.quick_apps.get(slot_idx).cloned() {
                    if slot.is_empty() {
                        self.execute_action(UiAction::QuickAppPick(slot_idx), click_x);
                    } else {
                        if !self.pinned {
                            self.set_expanded(false);
                        }
                        launch_quick_app(&slot.path);
                        self.show_toast(format!("Opening {}...", slot.name));
                    }
                }
            }
            UiAction::QuickAppPick(slot_idx) => {
                if self.quick_app_pick_busy.swap(true, Ordering::AcqRel) {
                    return;
                }
                let tx = self.quick_app_pick_tx.clone();
                let busy = Arc::clone(&self.quick_app_pick_busy);
                std::thread::spawn(move || {
                    if let Some((name, path)) = pick_quick_app_dialog() {
                        let ico = extract_quick_app_icon(&path);
                        let _ = tx.send((slot_idx, name, path, ico));
                    }
                    busy.store(false, Ordering::Release);
                });
            }
            UiAction::QuickAppClear(slot_idx) => {
                self.cfg.normalize_quick_apps();
                if let Some(slot) = self.cfg.quick_apps.get_mut(slot_idx) {
                    *slot = QuickAppSlot::default();
                    self.cfg.save();
                    self.show_toast("Cleared app slot");
                    self.dirty = true;
                }
            }
            UiAction::QuickSnip => {
                self.set_expanded(false);
                trigger_snip();
            }
            UiAction::QuickMicMute => {
                self.audio.toggle_mic_mute();
                self.show_toast(if self.audio.mic_muted {
                    "Microphone Muted"
                } else {
                    "Microphone Live"
                });
            }
            UiAction::QuickCaffeine => {
                self.system_cache.caffeine_on = !self.system_cache.caffeine_on;
                set_caffeine(self.system_cache.caffeine_on);
                self.show_toast(if self.system_cache.caffeine_on {
                    "Keep Awake ON"
                } else {
                    "Keep Awake OFF"
                });
            }
            UiAction::ClipCopy(idx) => {
                if self.vault.copy_clip(idx) {
                    self.show_toast("Copied clip to clipboard");
                }
            }
            UiAction::ClipPin(idx) => {
                self.vault.toggle_pin_clip(idx);
                self.dirty = true;
            }
            UiAction::ClipDelete(idx) => {
                self.vault.delete_clip(idx);
                self.dirty = true;
            }
            UiAction::ClipClear => {
                self.vault.clear_unpinned_clips();
                self.clips_scroll = 0;
                self.show_toast("Cleared unpinned clips");
            }
            UiAction::NoteAddFromClip => {
                if self.vault.add_note_from_clipboard() {
                    self.show_toast("Saved clipboard as Quick Note");
                } else {
                    self.show_toast("Copy some text first, then click Save Clip");
                }
            }
            UiAction::NoteToggleDone(idx) => {
                self.vault.toggle_note_done(idx);
                self.dirty = true;
            }
            UiAction::NoteCopy(idx) => {
                if let Some(n) = self.vault.notes.get(idx) {
                    if crate::vault::write_clipboard_text(&n.text) {
                        self.show_toast("Copied note to clipboard");
                    }
                }
            }
            UiAction::NoteDelete(idx) => {
                self.vault.delete_note(idx);
                self.dirty = true;
            }
            UiAction::NoteClearDone => {
                self.vault.clear_done_notes();
                self.notes_scroll = 0;
                self.show_toast("Cleared completed notes");
            }
            UiAction::SettingsSubPage(p) => {
                self.settings_page = p;
                self.dirty = true;
            }
            UiAction::SetTheme(t) => {
                self.cfg.theme = t;
                self.pal = ThemePalette::from_config(&self.cfg);
                self.cfg.save();
                self.show_toast(format!("Theme: {}", t.name()));
            }
            UiAction::SetAccent(a) => {
                self.cfg.accent = a;
                self.pal = ThemePalette::from_config(&self.cfg);
                self.cfg.save();
                self.show_toast(format!("Accent: {}", a.name()));
            }
            UiAction::CycleCornerStyle => {
                self.cfg.corner_style = self.cfg.corner_style.next();
                self.cfg.save();
                self.last_rgn = (0, 0, 0, 0, 0);
                self.show_toast(format!("Shape: {}", self.cfg.corner_style.label()));
            }
            UiAction::CycleCardStyle => {
                self.cfg.card_style = self.cfg.card_style.next();
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::CycleScale => {
                self.cfg.scale = self.cfg.scale.next();
                self.cfg.save();
                self.tab_ind_init = false;
                self.last_rgn = (0, 0, 0, 0, 0);
                self.dirty = true;
            }
            UiAction::CycleBorder => {
                self.cfg.border_level = (self.cfg.border_level + 1) % 3;
                self.pal = ThemePalette::from_config(&self.cfg);
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::CycleTopMargin => {
                self.cfg.cycle_top_margin();
                self.cfg.save();
                self.last_rgn = (0, 0, 0, 0, 0);
                self.dirty = true;
            }
            UiAction::ToggleFeatureTab(t) => {
                self.cfg.toggle_tab(t);
                self.cfg.save();
                self.tab_ind_init = false;
                if t == TabId::Sport {
                    let _ = self.sport_tx.send(SportCmd::SetEnabled(self.cfg.tab_sport));
                }
                if self.active_tab != TabId::Settings && !self.cfg.is_tab_enabled(self.active_tab) {
                    self.active_tab = self.cfg.enabled_feature_tabs()[0];
                }
                self.dirty = true;
            }
            UiAction::ResetTabOrder => {
                self.cfg.reset_tab_order();
                self.cfg.save();
                self.tab_ind_init = false;
                self.show_toast("Tab order reset to default");
            }
            UiAction::ToggleGamingZero => {
                self.cfg.gaming_zero_mode = !self.cfg.gaming_zero_mode;
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::CycleIdleStyle => {
                self.cfg.idle_style = self.cfg.idle_style.next();
                self.cfg.save();
                self.system_pulse_flag
                    .store(self.cfg.idle_style == IdleStyle::SystemPulse, Ordering::Release);
                self.show_toast(format!("Idle Pill: {}", self.cfg.idle_style.label()));
            }
            UiAction::ToggleVolumeOsd => {
                self.cfg.volume_osd = !self.cfg.volume_osd;
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::ToggleLiveScorePill => {
                self.cfg.show_live_score_pill = !self.cfg.show_live_score_pill;
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::ToggleMatchdayCountdownPill => {
                self.cfg.show_matchday_countdown_pill = !self.cfg.show_matchday_countdown_pill;
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::Toggle24hClock => {
                self.cfg.use_24h_clock = !self.cfg.use_24h_clock;
                self.cfg.save();
                let _ = self.sport_tx.send(SportCmd::SetUse24h(self.cfg.use_24h_clock));
                self.dirty = true;
            }
            UiAction::ToggleClockSeconds => {
                self.cfg.show_clock_seconds = !self.cfg.show_clock_seconds;
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::ToggleOledShift => {
                self.cfg.oled_pixel_shift = !self.cfg.oled_pixel_shift;
                if !self.cfg.oled_pixel_shift {
                    self.oled_shift_x = 0.0;
                }
                self.cfg.save();
                self.dirty = true;
            }
        }
    }

    fn show_quick_app_menu(&mut self, slot_idx: usize) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let is_empty = self
                .cfg
                .quick_apps
                .get(slot_idx)
                .map_or(true, |s| s.is_empty());
            let _ = AppendMenuW(menu, MF_STRING, 201, w!("Choose App (.exe / .lnk)..."));
            if !is_empty {
                let _ = AppendMenuW(menu, MF_STRING, 202, w!("Clear Slot"));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 203, w!("Onyx Menu..."));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            )
            .0 as u32;
            let _ = DestroyMenu(menu);

            match cmd {
                201 => self.execute_action(UiAction::QuickAppPick(slot_idx), 0.0),
                202 => self.execute_action(UiAction::QuickAppClear(slot_idx), 0.0),
                203 => self.show_context_menu(),
                _ => {}
            }
        }
    }

    fn show_context_menu(&mut self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let f_chk = |b: bool| {
                if b { MF_STRING | MF_CHECKED } else { MF_STRING | MF_UNCHECKED }
            };

            let _ = AppendMenuW(menu, MF_STRING, 100, w!("Open Onyx Style Studio"));
            let _ = AppendMenuW(menu, MF_STRING, 105, w!("Customize Idle Pill"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, f_chk(self.cfg.theme == ThemeId::ObsidianOled), 101, w!("Theme: Obsidian OLED"));
            let _ = AppendMenuW(menu, f_chk(self.cfg.theme == ThemeId::LiquidGlass), 102, w!("Theme: Liquid Glass (Blur)"));
            let _ = AppendMenuW(menu, f_chk(self.cfg.theme == ThemeId::TitaniumCeramic), 103, w!("Theme: Titanium Ceramic"));
            let _ = AppendMenuW(menu, f_chk(self.cfg.theme == ThemeId::GraphiteVelvet), 104, w!("Theme: Graphite Velvet"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, f_chk(self.cfg.gaming_zero_mode), 110, w!("Gaming Zero-Resource Hide"));
            let _ = AppendMenuW(menu, f_chk(self.pinned), 111, w!("Pin Notch Open"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 199, w!("Quit Onyx"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            )
            .0 as u32;
            let _ = DestroyMenu(menu);

            match cmd {
                100 => {
                    self.settings_page = 0;
                    self.switch_tab(TabId::Settings);
                    self.set_expanded(true);
                }
                105 => {
                    self.settings_page = 1;
                    self.switch_tab(TabId::Settings);
                    self.set_expanded(true);
                }
                101 => self.execute_action(UiAction::SetTheme(ThemeId::ObsidianOled), 0.0),
                102 => self.execute_action(UiAction::SetTheme(ThemeId::LiquidGlass), 0.0),
                103 => self.execute_action(UiAction::SetTheme(ThemeId::TitaniumCeramic), 0.0),
                104 => self.execute_action(UiAction::SetTheme(ThemeId::GraphiteVelvet), 0.0),
                110 => self.execute_action(UiAction::ToggleGamingZero, 0.0),
                111 => self.execute_action(UiAction::TogglePin, 0.0),
                199 => {
                    let _ = DestroyWindow(self.hwnd);
                }
                _ => {}
            }
        }
    }
}

static mut G_APP: *mut App = std::ptr::null_mut();

fn dip_from_lparam(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = (dpi / 96.0).max(1.0);
    (x / scale, y / scale)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if G_APP.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *G_APP;

    match msg {
        WM_NCHITTEST => {
            if app.in_gaming_zero_mode {
                return LRESULT(HTTRANSPARENT as isize);
            }
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            let _ = ScreenToClient(hwnd, &mut pt);
            let scale = (app.dpi / 96.0).max(1.0);
            let px = pt.x as f32 / scale;
            let py = pt.y as f32 / scale;
            let r = app.notch_rect;
            let split_extra = if !app.expanded && app.cfg.corner_style.is_split_dual() { 38.0 } else { 0.0 };
            let hit = px >= r.x - 5.0
                && px <= r.x + r.w + 5.0 + split_extra
                && py >= 0.0
                && py <= r.y + r.h + 5.0;
            return LRESULT(if hit { HTCLIENT as isize } else { HTTRANSPARENT as isize });
        }

        WM_CAPTURECHANGED => {
            // Prevents stuck slider/tab drag or permanently frozen media sync if Windows revokes mouse capture!
            if app.dragging_vol.take().is_some() {
                app.audio.set_volume_throttled(app.audio.volume, true);
            }
            if let Some((key, _)) = app.dragging_app_vol.take() {
                if let Some(v) = app.audio.sessions.iter().find(|s| s.key == key).map(|s| s.volume) {
                    app.audio.set_app_volume_throttled(&key, v, true);
                }
            }
            app.dragging_seek = None;
            app.dragging_focus_wheel = None;
            if let Some(td) = app.tab_drag.take() {
                if td.moved {
                    app.cfg.save();
                }
                app.tab_ind_init = false;
            }
            app.pending_shelf_drag = None;
            app.dirty = true;
            return LRESULT(0);
        }

        WM_CHAR => {
            if app.sport_search_active && app.expanded && app.active_tab == TabId::Sport {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    if ch == '\x08' {
                        // Backspace
                        app.sport_search_query.pop();
                        app.sport_search_dirty_at = Some(Instant::now());
                        app.dirty = true;
                    } else if ch == '\r' || ch == '\n' {
                        let q = app.sport_search_query.trim().to_string();
                        if q.len() >= 2 {
                            let _ = app.sport_tx.send(SportCmd::SearchTeams(q));
                            app.sport_search_dirty_at = None;
                        }
                    } else if ch == '\x1b' {
                        app.sport_search_active = false;
                        app.dirty = true;
                    } else if !ch.is_control() && app.sport_search_query.len() < 32 {
                        app.sport_search_query.push(ch);
                        app.sport_search_dirty_at = Some(Instant::now());
                        app.dirty = true;
                    }
                }
                return LRESULT(0);
            }
        }

        WM_KEYDOWN => {
            if app.sport_search_active && wparam.0 == 0x1B {
                app.sport_search_active = false;
                app.dirty = true;
                return LRESULT(0);
            }
        }

        WM_MOUSEMOVE => {
            let (px, py) = dip_from_lparam(lparam, app.dpi);
            app.hover_pos = Some((px, py));

            // 0. Active Top-Tab Long-Press / Drag Reordering
            if let Some(mut td) = app.tab_drag {
                td.cursor_x = px;
                if !td.reordering
                    && ((px - td.press_x).abs() >= 10.0
                        || td.press_at.elapsed() >= Duration::from_millis(210))
                {
                    td.reordering = true;
                    app.dirty = true;
                }
                if td.reordering {
                    let (start_x, tab_w, tab_gap) =
                        compute_tab_layout(&app.cfg, app.notch_rect.w);
                    let step = (tab_w + tab_gap).max(1.0);
                    let rel_x = px - (app.notch_rect.x + start_x);
                    let n = app.cfg.enabled_feature_tabs().len().max(1);
                    let target_idx =
                        ((rel_x / step).floor() as isize).clamp(0, (n - 1) as isize) as usize;
                    if app.cfg.move_enabled_tab(td.tab, target_idx) {
                        td.moved = true;
                        let (ew, _) = app.cfg.scale.expanded_size();
                        if let Some((tx, tw)) = compute_tab_rect(&app.cfg, ew, td.tab) {
                            app.tab_ind_x.snap(tx);
                            app.tab_ind_w.snap(tw);
                        }
                    }
                    app.dirty = true;
                }
                app.tab_drag = Some(td);
                return LRESULT(0);
            }

            // 1. Active Master Volume Slider Drag (0.001ms visual + 36Hz COM commit!)
            if let Some(vr) = app.dragging_vol {
                let frac = ((px - vr.x) / vr.w.max(1.0)).clamp(0.0, 1.0);
                app.audio.set_volume_throttled(frac, false);
                app.dirty = true;
                return LRESULT(0);
            }
            // 1b. Active Per-App Mixer Volume Slider Drag (0.001ms visual + 36Hz COM commit!)
            if let Some((ref key, vr)) = app.dragging_app_vol.clone() {
                let frac = ((px - vr.x) / vr.w.max(1.0)).clamp(0.0, 1.0);
                app.audio.set_app_volume_throttled(key, frac, false);
                app.dirty = true;
                return LRESULT(0);
            }
            // 2. Active Media Timeline Scrub Drag (butter-smooth 360Hz visual preview, zero mid-drag SMTC stutter!)
            if let Some(sr) = app.dragging_seek {
                let frac = ((px - sr.x) / sr.w.max(1.0)).clamp(0.0, 1.0);
                if app.media_cache.duration_secs > 1.0 {
                    app.media_cache.position_secs = frac as f64 * app.media_cache.duration_secs;
                    app.media_cache.timeline_updated_at = Some(Instant::now());
                }
                app.dirty = true;
                return LRESULT(0);
            }
            // 2b. Active Focus Chronograph Wheel Drag (360Hz tactile radial dial!)
            if let Some((cx, cy)) = app.dragging_focus_wheel {
                let mut ang = (py - cy).atan2(px - cx) + std::f32::consts::FRAC_PI_2;
                if ang < 0.0 {
                    ang += std::f32::consts::TAU;
                }
                let frac = (ang / std::f32::consts::TAU).clamp(0.0, 1.0);
                app.focus.set_from_wheel_fraction(frac);
                app.dirty = true;
                return LRESULT(0);
            }
            // 3. Native Windows OLE Drag-Out from Shelf
            if let Some((idx, (sx, sy))) = app.pending_shelf_drag {
                if (px - sx).hypot(py - sy) >= 6.0 {
                    app.pending_shelf_drag = None;
                    let items = app.shelf.snapshot_items();
                    let paths: Vec<String> = if idx == usize::MAX {
                        items.into_iter().map(|i| i.path).collect()
                    } else {
                        items
                            .get(idx)
                            .map(|i| vec![i.path.clone()])
                            .unwrap_or_default()
                    };
                    if !paths.is_empty() {
                        let moved = app.shelf.start_drag_out(&paths);
                        if moved {
                            app.show_toast("Moved file(s) to destination");
                        }
                        app.dirty = true;
                    }
                    return LRESULT(0);
                }
            }

            if !app.hovered {
                app.hovered = true;
                app.leave_since = None;
                if !app.expanded {
                    app.hover_since = Some(Instant::now());
                    app.set_hover_timer(true);
                }
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
            }

            // PERF FIX: On 1000Hz gaming mice, ONLY repaint when the hovered interactive target changes!
            if app.expanded {
                let cur_hov = app
                    .hits
                    .iter()
                    .find(|h| h.rect.contains(px, py))
                    .map(|h| h.action);
                if cur_hov != app.last_hovered_action {
                    app.last_hovered_action = cur_hov;
                    app.dirty = true;
                }
            }
            return LRESULT(0);
        }

        WM_MOUSELEAVE => {
            app.hovered = false;
            app.hover_pos = None;
            app.last_hovered_action = None;
            app.hover_since = None;
            app.pending_shelf_drag = None;
            if app.expanded
                && !app.pinned
                && !app.sport_search_active
                && app.dragging_vol.is_none()
                && app.dragging_app_vol.is_none()
                && app.dragging_seek.is_none()
                && app.dragging_focus_wheel.is_none()
                && app.tab_drag.is_none()
            {
                app.leave_since = Some(Instant::now());
                app.set_hover_timer(true);
            }
            app.dirty = true;
            return LRESULT(0);
        }

        WM_LBUTTONDOWN => {
            let (px, py) = dip_from_lparam(lparam, app.dpi);
            if !app.expanded {
                if let Some(hit) = app.hits.iter().find(|h| h.rect.contains(px, py)).copied() {
                    app.execute_action(hit.action, px);
                } else {
                    app.hover_since = None;
                    app.set_expanded(true);
                }
                return LRESULT(0);
            }

            if let Some(hit) = app.hits.iter().find(|h| h.rect.contains(px, py)).copied() {
                if hit.action != UiAction::SportFocusSearch {
                    app.sport_search_active = false;
                }
                match hit.action {
                    UiAction::SelectTab(tab) => {
                        app.switch_tab(tab);
                        if app.cfg.enabled_feature_tabs().len() > 1 {
                            app.tab_drag = Some(TabDragState {
                                tab,
                                press_at: Instant::now(),
                                press_x: px,
                                cursor_x: px,
                                reordering: false,
                                moved: false,
                            });
                            app.set_hover_timer(true);
                            SetCapture(hwnd);
                        }
                    }
                    UiAction::FocusWheelDrag => {
                        let cx = hit.rect.x + hit.rect.w * 0.5;
                        let cy = hit.rect.y + hit.rect.h * 0.5;
                        app.dragging_focus_wheel = Some((cx, cy));
                        let mut ang = (py - cy).atan2(px - cx) + std::f32::consts::FRAC_PI_2;
                        if ang < 0.0 {
                            ang += std::f32::consts::TAU;
                        }
                        let frac = (ang / std::f32::consts::TAU).clamp(0.0, 1.0);
                        app.focus.set_from_wheel_fraction(frac);
                        SetCapture(hwnd);
                        app.dirty = true;
                    }
                    UiAction::ShelfItemDrag(idx) => {
                        app.pending_shelf_drag = Some((idx, (px, py)));
                    }
                    UiAction::ShelfDragAll => {
                        app.pending_shelf_drag = Some((usize::MAX, (px, py)));
                    }
                    other => {
                        app.execute_action(other, px);
                    }
                }
            } else if app.sport_search_active {
                app.sport_search_active = false;
                app.dirty = true;
            }
            return LRESULT(0);
        }

        WM_LBUTTONUP => {
            let (px, _py) = dip_from_lparam(lparam, app.dpi);
            if let Some(td) = app.tab_drag.take() {
                let _ = ReleaseCapture();
                if td.moved {
                    app.cfg.save();
                    app.tab_ind_init = false;
                    app.show_toast("Tab order saved");
                } else if td.reordering {
                    app.dirty = true;
                }
            }
            if app.dragging_focus_wheel.take().is_some() {
                let _ = ReleaseCapture();
                app.dirty = true;
            }
            if let Some(sr) = app.dragging_seek.take() {
                let frac = ((px - sr.x) / sr.w.max(1.0)).clamp(0.0, 1.0);
                if app.media_cache.duration_secs > 1.0 {
                    app.media_cache.position_secs = frac as f64 * app.media_cache.duration_secs;
                    app.media_cache.timeline_updated_at = Some(Instant::now());
                }
                let _ = app.media_tx.send(MediaCmd::SeekFraction(frac));
                let _ = ReleaseCapture();
                app.dirty = true;
            }
            if let Some(vr) = app.dragging_vol.take() {
                let frac = ((px - vr.x) / vr.w.max(1.0)).clamp(0.0, 1.0);
                app.audio.set_volume_throttled(frac, true);
                let _ = ReleaseCapture();
                app.dirty = true;
            }
            if let Some((key, vr)) = app.dragging_app_vol.take() {
                let frac = ((px - vr.x) / vr.w.max(1.0)).clamp(0.0, 1.0);
                app.audio.set_app_volume_throttled(&key, frac, true);
                let _ = ReleaseCapture();
                app.dirty = true;
            }
            if let Some((idx, _)) = app.pending_shelf_drag.take() {
                if idx == usize::MAX {
                    app.execute_action(UiAction::ShelfCopyAll, px);
                } else {
                    app.execute_action(UiAction::ShelfItemDrag(idx), px);
                }
            }
            return LRESULT(0);
        }

        WM_MBUTTONDOWN => {
            app.audio.toggle_mute();
            if app.cfg.volume_osd && !app.expanded {
                app.vol_osd_until = Some(Instant::now() + Duration::from_millis(1350));
            }
            app.dirty = true;
            return LRESULT(0);
        }

        WM_RBUTTONUP => {
            let (px, py) = dip_from_lparam(lparam, app.dpi);
            if app.expanded && app.active_tab == TabId::System {
                let slot_hit = app.hits.iter().find_map(|h| match h.action {
                    UiAction::QuickAppLaunch(i) | UiAction::QuickAppPick(i) if h.rect.contains(px, py) => Some(i),
                    _ => None,
                });
                if let Some(slot_idx) = slot_hit {
                    app.show_quick_app_menu(slot_idx);
                    return LRESULT(0);
                }
            }
            app.show_context_menu();
            return LRESULT(0);
        }

        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let cur_id = if app.tab_drag.map_or(false, |td| td.reordering) {
                    IDC_SIZEWE
                } else {
                    let over_interactive = app.hover_pos.map_or(false, |(hx, hy)| {
                        app.hits
                            .iter()
                            .any(|h| !matches!(h.action, UiAction::FocusDayBar(_)) && h.rect.contains(hx, hy))
                    });
                    if over_interactive { IDC_HAND } else { IDC_ARROW }
                };
                if let Ok(hc) = LoadCursorW(None, cur_id) {
                    let _ = SetCursor(hc);
                }
                return LRESULT(1);
            }
        }

        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32 / 120.0;
            let vis_mixer = mixer_visible_rows(app.cfg.scale);
            if app.expanded && app.active_tab == TabId::Media && app.media_mixer_open {
                let hovered_app_idx = app.hover_pos.and_then(|(hx, hy)| {
                    app.hits.iter().find_map(|h| match h.action {
                        UiAction::AudioAppVolumeSlider(idx) if h.rect.contains(hx, hy) => Some(idx),
                        _ => None,
                    })
                });
                if let Some(idx) = hovered_app_idx {
                    if let Some((key, vol)) = app.audio.sessions.get(idx).map(|s| (s.key.clone(), s.volume)) {
                        app.audio.set_app_volume(&key, (vol + delta * 0.05).clamp(0.0, 1.0));
                        app.dirty = true;
                        return LRESULT(0);
                    }
                }
                if app.audio.sessions.len() > vis_mixer {
                    let max_sc = app.audio.sessions.len().saturating_sub(vis_mixer);
                    if delta < 0.0 {
                        app.mixer_scroll = (app.mixer_scroll + 1).min(max_sc);
                    } else {
                        app.mixer_scroll = app.mixer_scroll.saturating_sub(1);
                    }
                    app.dirty = true;
                }
            } else if app.expanded && app.active_tab == TabId::Shelf && app.shelf.count() > 6 {
                if delta < 0.0 {
                    app.shelf_scroll = (app.shelf_scroll + 2).min(app.shelf.count().saturating_sub(6));
                } else {
                    app.shelf_scroll = app.shelf_scroll.saturating_sub(2);
                }
                app.dirty = true;
            } else if app.expanded && app.active_tab == TabId::Focus && !app.focus.running {
                app.focus.adjust_minutes(if delta > 0.0 { 1 } else { -1 });
                app.dirty = true;
            } else if app.expanded && app.active_tab == TabId::Clipboard && app.vault.clips.len() > 4 {
                if delta < 0.0 {
                    app.clips_scroll =
                        (app.clips_scroll + 1).min(app.vault.clips.len().saturating_sub(4));
                } else {
                    app.clips_scroll = app.clips_scroll.saturating_sub(1);
                }
                app.dirty = true;
            } else if app.expanded && app.active_tab == TabId::Notes && app.vault.notes.len() > 4 {
                if delta < 0.0 {
                    app.notes_scroll =
                        (app.notes_scroll + 1).min(app.vault.notes.len().saturating_sub(4));
                } else {
                    app.notes_scroll = app.notes_scroll.saturating_sub(1);
                }
                app.dirty = true;
            } else if !app.expanded || app.active_tab == TabId::Media {
                app.audio.adjust_volume(delta * 0.04);
                if app.cfg.volume_osd && !app.expanded {
                    app.vol_osd_until = Some(Instant::now() + Duration::from_millis(1350));
                }
                app.dirty = true;
            }
            return LRESULT(0);
        }

        WM_CLIPBOARDUPDATE => {
            if !app.in_gaming_zero_mode && app.cfg.tab_clipboard {
                if app.vault.on_clipboard_update()
                    && app.expanded
                    && app.active_tab == TabId::Clipboard
                {
                    app.dirty = true;
                }
            }
            return LRESULT(0);
        }

        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_TOGGLE_NOTCH {
                if app.in_gaming_zero_mode {
                    app.exit_gaming_zero_mode();
                }
                app.set_expanded(!app.expanded);
            }
            return LRESULT(0);
        }

        crate::shelf::WM_SHELF_WAKE => {
            let added = app.shelf.drain_pending_drops();
            if added > 0 {
                for it in app.shelf.snapshot_items().iter().take(added + 2) {
                    let ikey = format!("shelf:{}", it.path);
                    if !app.audio.app_icons.contains_key(&ikey) {
                        if let Some(buf) = crate::icons::extract_shell_file_icon(&it.path) {
                            app.audio.register_icon(ikey, buf);
                        }
                    }
                }
                app.switch_tab(TabId::Shelf);
                app.set_expanded(true);
                app.show_toast(format!(
                    "Parked {} item{} in Shelf",
                    added,
                    if added == 1 { "" } else { "s" }
                ));
            }
            app.sync_fast_timer();
            app.dirty = true;
            return LRESULT(0);
        }

        WM_ONYX_CTL => {
            match wparam.0 {
                1 => {
                    if app.in_gaming_zero_mode {
                        app.exit_gaming_zero_mode();
                    }
                    app.pinned = true;
                    app.set_expanded(true);
                }
                2 => {
                    app.pinned = false;
                    app.set_expanded(false);
                }
                3 => {
                    let tab = match lparam.0 {
                        0 => TabId::Media,
                        1 => TabId::Shelf,
                        2 => TabId::Focus,
                        3 => TabId::Sport,
                        4 => TabId::System,
                        5 => TabId::Clipboard,
                        6 => TabId::Notes,
                        7 => TabId::Settings,
                        _ => app.active_tab,
                    };
                    app.switch_tab(tab);
                    app.system_active_flag.store(tab == TabId::System, Ordering::Relaxed);
                    app.pinned = true;
                    app.set_expanded(true);
                }
                4 => {
                    let theme = match lparam.0 {
                        0 => ThemeId::ObsidianOled,
                        1 => ThemeId::LiquidGlass,
                        2 => ThemeId::TitaniumCeramic,
                        3 => ThemeId::GraphiteVelvet,
                        _ => app.cfg.theme,
                    };
                    app.cfg.theme = theme;
                    app.pal = ThemePalette::from_config(&app.cfg);
                    app.cfg.save();
                    app.dirty = true;
                }
                5 => {
                    app.settings_page = (lparam.0 as u8).min(3);
                    app.dirty = true;
                }
                6 => app.enter_gaming_zero_mode(),
                7 => app.exit_gaming_zero_mode(),
                8 => {
                    app.sport_picker_open = lparam.0 != 0;
                    if app.sport_picker_open {
                        let _ = app.sport_tx.send(SportCmd::PrefetchPresetLogos);
                    }
                    app.dirty = true;
                }
                9 => {
                    if lparam.0 != 0 {
                        if !app.focus.running {
                            app.focus.toggle();
                        }
                    } else if app.focus.running {
                        app.focus.toggle();
                    }
                    app.dirty = true;
                }
                10 => {
                    app.media_mixer_open = lparam.0 != 0;
                    app.audio.refresh_sessions();
                    app.dirty = true;
                }
                11 => {
                    app.cfg.scale = match lparam.0 {
                        0 => NotchScale::Compact,
                        1 => NotchScale::Standard,
                        _ => NotchScale::Wide,
                    };
                    app.tab_ind_init = false;
                    app.cfg.save();
                    app.dirty = true;
                }
                _ => {}
            }
            return LRESULT(0);
        }

        WM_TRAYICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                if app.in_gaming_zero_mode {
                    app.exit_gaming_zero_mode();
                }
                app.set_expanded(!app.expanded);
            } else if ev == WM_RBUTTONUP {
                app.show_context_menu();
            }
            return LRESULT(0);
        }

        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u16 as f32;
            if new_dpi >= 96.0 {
                app.dpi = new_dpi;
                app.gpu.update_dpi(new_dpi);
                app.last_rgn = (0, 0, 0, 0, 0);
                app.reposition_window();
                app.dirty = true;
            }
            return LRESULT(0);
        }

        WM_TIMER => {
            match wparam.0 {
                TIMER_HOVER => {
                    app.tick_hover_intent();
                    if !app.is_morphing() && !app.is_actively_dragging() {
                        app.step_and_render();
                    }
                }
                TIMER_FAST => {
                    app.tick_eq(0.045);
                    if !app.is_morphing() && !app.is_actively_dragging() {
                        app.step_and_render();
                    }
                }
                TIMER_SLOW => {
                    app.poll_slow_workers();
                    if !app.is_morphing() && !app.is_actively_dragging() {
                        app.step_and_render();
                    }
                }
                TIMER_FG_CHECK => {
                    app.check_foreground_gaming();
                }
                _ => {}
            }
            return LRESULT(0);
        }

        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }

        WM_DESTROY => {
            let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_NOTCH);
            let _ = RemoveClipboardFormatListener(hwnd);
            let _ = KillTimer(hwnd, TIMER_FAST);
            let _ = KillTimer(hwnd, TIMER_SLOW);
            let _ = KillTimer(hwnd, TIMER_FG_CHECK);
            let _ = KillTimer(hwnd, TIMER_HOVER);
            app.remove_tray_icon();
            app.shelf.unregister();
            set_caffeine(false);
            PostQuitMessage(0);
            return LRESULT(0);
        }

        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn handle_cli_flags() -> bool {
    let mut args = std::env::args().skip(1);
    let Some(first) = args.next() else {
        return false;
    };
    match first.as_str() {
        "-V" | "--version" => {
            unsafe {
                let _ = windows::Win32::System::Console::AttachConsole(
                    windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
                );
            }
            println!("onyx {}", env!("CARGO_PKG_VERSION"));
            true
        }
        "-h" | "--help" => {
            unsafe {
                let _ = windows::Win32::System::Console::AttachConsole(
                    windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
                );
            }
            println!(
                "Onyx {} — Pure-Rust Dynamic Island & Desktop Notch for Windows 11\n\
                 License: GPL-3.0-or-later\n\
                 Homepage: https://github.com/HANDOFLORDD/onyx\n\n\
                 USAGE:\n    onyx.exe [OPTIONS]\n\n\
                 OPTIONS:\n    -h, --help       Print help information and exit\n    -V, --version    Print version information and exit",
                env!("CARGO_PKG_VERSION")
            );
            true
        }
        _ => false,
    }
}

fn main() {
    if handle_cli_flags() {
        return;
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let _mutex = CreateMutexW(None, true, w!("Local\\OnyxNotchSingleInstance"));
        if windows::Win32::Foundation::GetLastError()
            == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            return;
        }

        let _ = OleInitialize(None);

        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("OnyxNotchWindowClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class_name,
            w!("Onyx V4"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CANVAS_W_DIP as i32,
            CANVAS_H_DIP as i32,
            None,
            None,
            hinstance,
            None,
        )
        .expect("CreateWindowExW failed");

        let Some(mut app) = App::new(hwnd) else {
            let _ = DestroyWindow(hwnd);
            OleUninitialize();
            return;
        };
        G_APP = &mut app as *mut App;

        let _ = AddClipboardFormatListener(hwnd);
        let _ = RegisterHotKey(
            hwnd,
            HOTKEY_TOGGLE_NOTCH,
            HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0),
            b'O' as u32,
        );

        let _ = SetTimer(hwnd, TIMER_SLOW, 280, None);
        let _ = SetTimer(hwnd, TIMER_FG_CHECK, 900, None);
        app.sync_fast_timer();

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        app.render_now();

        let mut msg = MSG::default();
        loop {
            app.sync_targets();
            if app.is_morphing() || app.is_actively_dragging() {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                        G_APP = std::ptr::null_mut();
                        OleUninitialize();
                        return;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let dt = app.last_frame.elapsed().as_secs_f32();
                app.tick_hover_intent();
                app.tick_eq(dt);
                app.step_and_render();
                let _ = DwmFlush();
            } else {
                let res = windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, None, 0, 0);
                if res.0 <= 0 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                // Drain coalesced burst events (e.g. 1000Hz mouse moves) into ONE instant frame!
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                        G_APP = std::ptr::null_mut();
                        OleUninitialize();
                        return;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                // CRITICAL: Paint immediately on hover, click, slider, search keystroke, or wheel
                // instead of stalling up to 280ms waiting for TIMER_SLOW!
                if app.dirty {
                    app.step_and_render();
                }
            }
        }

        G_APP = std::ptr::null_mut();
        OleUninitialize();
    }
}
