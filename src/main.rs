#![windows_subsystem = "windows"]

mod audio;
mod browser_truth;
mod compositor;
mod config;
mod controls;
mod focus;
mod gaming;
mod icons;
mod lyrics;
mod media;
mod shelf;
mod snapshot;
mod sport;
mod svg_icons;
mod system;
mod theme;
mod ui;
mod ui_pills;
mod ui_tabs;
mod updater;
mod vault;

use crate::audio::AudioEngine;
use crate::compositor::{dip_to_phys_px, GpuCompositor};
use crate::config::{
    bezel_ear_radius, current_unix_secs, is_star_prompt_due, next_star_prompt_unix, CornerStyle,
    IdleStyle, NotchScale, OnyxConfig, QuickAppSlot, SplitWingMode, TabId, ThemeId,
};
use crate::controls::{ControlsEngine, ControlsSnapshot};
use crate::focus::{FocusEngine, FocusMode};
use crate::gaming::{detect_foreground_context, trim_working_set};
use crate::icons::IconBuffer;
use crate::lyrics::{LyricsEngine, LyricsSnapshot};
use crate::media::{spawn_media_worker, MediaCmd, MediaSnapshot, SharedMediaPeak};
use crate::shelf::ShelfManager;
use crate::sport::{spawn_sport_worker, SportCmd, SportSnapshot, CLUB_PRESETS};
use crate::system::{
    discover_installed_apps, dock_slot_icon_key, extract_quick_app_icon, launch_quick_app,
    load_dock_app_icons, pick_quick_app_dialog, set_caffeine, spawn_system_worker, trigger_snip,
    InstalledApp, SystemSnapshot,
};
use crate::theme::ThemePalette;
use crate::ui::{
    app_picker_grid, classify_toast, clips_visible_rows, compute_split_wing_width,
    compute_tab_rect, compute_tab_rects, mixer_visible_rows, notes_visible_rows,
    render_notch_frame, shelf_grid, HitTarget, NotchVisualMode, Rect, ToastKind, UiAction,
    UiFrameInput,
};
use crate::updater::{
    handle_post_update_startup, open_url_in_browser, spawn_check_and_update, UpdateEvent,
    UpdateState, GITHUB_REPO_URL, WM_UPDATE_WAKE,
};
use crate::vault::VaultEngine;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateBitmap, CreateEllipticRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject,
    EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, ScreenToClient,
    SetWindowRgn, DEVMODEW, ENUM_CURRENT_SETTINGS, MONITORINFO, MONITORINFOEXW,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, RGN_AND, RGN_DIFF, RGN_OR,
};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, UnregisterHotKey,
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, KillTimer, LoadCursorW, LoadIconW,
    PeekMessageW, PostQuitMessage, RegisterClassW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HICON, HTCLIENT,
    HTTRANSPARENT, HWND_TOPMOST, ICONINFO, IDC_ARROW, IDC_HAND, IDC_SIZEWE, IDI_APPLICATION,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PM_REMOVE, SWP_NOACTIVATE, SW_HIDE,
    SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_CAPTURECHANGED, WM_CHAR,
    WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCHITTEST, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WM_USER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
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

        if x0.abs() <= eps_x && v0.abs() <= eps_v {
            let changed = x0 != 0.0 || v0 != 0.0;
            self.val = self.target;
            self.vel = 0.0;
            return changed;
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

        if (self.val - self.target).abs() <= eps_x && self.vel.abs() <= eps_v {
            self.val = self.target;
            self.vel = 0.0;
        }
        true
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

/// Native hardware profile of the active monitor (exact physical resolution, DPI scale, & refresh Hz).
#[derive(Clone, Copy, Debug)]
struct DisplayProfile {
    width_px: i32,
    height_px: i32,
    dpi: f32,
    refresh_hz: u32,
}

impl DisplayProfile {
    fn detect(hwnd: HWND) -> Self {
        unsafe {
            let mon = {
                let m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                if m.is_invalid() {
                    MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
                } else {
                    m
                }
            };

            let mut mi = MONITORINFOEXW::default();
            mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            let got_mi =
                GetMonitorInfoW(mon, &mut mi.monitorInfo as *mut MONITORINFO).as_bool();

            let mut width_px = if got_mi {
                (mi.monitorInfo.rcMonitor.right - mi.monitorInfo.rcMonitor.left).max(640)
            } else {
                1920
            };
            let mut height_px = if got_mi {
                (mi.monitorInfo.rcMonitor.bottom - mi.monitorInfo.rcMonitor.top).max(480)
            } else {
                1080
            };

            let mut dpi_x: u32 = 0;
            let mut dpi_y: u32 = 0;
            let dpi = if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok()
                && dpi_x >= 96
            {
                dpi_x as f32
            } else {
                GetDpiForWindow(hwnd).max(96) as f32
            };

            let mut hz: u32 = 0;
            if got_mi {
                let mut dm = DEVMODEW {
                    dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                    ..Default::default()
                };
                if EnumDisplaySettingsW(
                    PCWSTR(mi.szDevice.as_ptr()),
                    ENUM_CURRENT_SETTINGS,
                    &mut dm,
                )
                .as_bool()
                {
                    if dm.dmPelsWidth >= 640 {
                        width_px = dm.dmPelsWidth as i32;
                    }
                    if dm.dmPelsHeight >= 480 {
                        height_px = dm.dmPelsHeight as i32;
                    }
                    if (30..=1000).contains(&dm.dmDisplayFrequency) {
                        hz = dm.dmDisplayFrequency;
                    }
                }
            }

            // Cross-check DWM compositor timing rate (accurate on fractional & variable refresh monitors)
            let mut timing = DWM_TIMING_INFO {
                cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
                ..Default::default()
            };
            if DwmGetCompositionTimingInfo(HWND::default(), &mut timing).is_ok()
                && timing.rateRefresh.uiDenominator > 0
            {
                let dwm_hz = (timing.rateRefresh.uiNumerator as f64
                    / timing.rateRefresh.uiDenominator as f64)
                    .round() as u32;
                if (30..=1000).contains(&dwm_hz) && (hz == 0 || dwm_hz > hz) {
                    hz = dwm_hz;
                }
            }

            Self {
                width_px,
                height_px,
                dpi,
                refresh_hz: hz.clamp(60, 1000),
            }
        }
    }

    fn width_dip(self) -> f32 {
        let scale = (self.dpi / 96.0).max(1.0);
        self.width_px as f32 / scale
    }

    /// Adaptive timer cadence for smooth waves/EQ: scales cleanly up to 120Hz when expanded,
    /// while keeping collapsed idle EQ whisper-light at ~30Hz (and morphs always run at full monitor Hz via DwmFlush!).
    fn eq_timer_ms(self, expanded: bool) -> u32 {
        if expanded {
            let target_hz = (self.refresh_hz as f32).clamp(60.0, 120.0);
            (1000.0 / target_hz).round().clamp(8.0, 17.0) as u32
        } else {
            33
        }
    }
}

type InstalledAppsBatch = (Vec<InstalledApp>, Vec<(String, IconBuffer)>);

struct App {
    hwnd: HWND,
    dpi: f32,
    display: DisplayProfile,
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
    installed_apps: Vec<InstalledApp>,
    installed_apps_loaded: bool,
    installed_apps_loading: bool,
    installed_apps_rx: mpsc::Receiver<InstalledAppsBatch>,
    installed_apps_tx: mpsc::Sender<InstalledAppsBatch>,
    app_picker_slot: Option<usize>,
    app_picker_scroll: usize,
    app_picker_search_active: bool,
    app_picker_search_query: String,

    vault: VaultEngine,
    clips_scroll: usize,
    notes_scroll: usize,
    note_input_active: bool,
    note_input_text: String,
    caret_tick_at: Instant,

    gaming_paused_flag: Arc<AtomicBool>,
    in_gaming_zero_mode: bool,

    // Smooth 360Hz spring state
    w_spring: Spring,
    h_spring: Spring,
    exp_spring: Spring,
    wing_w_spring: Spring,
    pill_hover_spring: Spring,
    size_morphing: bool,
    size_grace_until: Option<Instant>,
    tab_ind_x: Spring,
    tab_ind_w: Spring,
    tab_ind_init: bool,
    tab_trans: Spring,
    tab_dir: f32,
    focus_wheel_spring: Spring,
    sys_ring_springs: [Spring; 4], // [cpu, ram, disk, gpu] smooth 0..100 radial dial springs
    focus_pulse_phase: f32,
    focus_finish_wave_at: Option<Instant>,
    focus_selected_day: Option<usize>,
    active_tab: TabId,
    media_mixer_open: bool,
    mixer_scroll: usize,
    settings_page: u8, // 0=Style, 1=Idle Pill, 2=Modules, 3=Behavior
    expanded: bool,
    pinned: bool,
    hovered: bool,
    hover_pos: Option<(f32, f32)>,
    last_hovered_action: Option<UiAction>,
    pressed_action: Option<UiAction>,
    hover_since: Option<Instant>,
    leave_since: Option<Instant>,
    vol_scroll_cooldown_until: Option<Instant>,
    hover_timer_active: bool,
    fast_timer_active: bool,
    fast_timer_ms: u32,
    last_eq_tick: Instant,
    last_rgn: (bool, i32, i32, i32, i32, i32, i32, i32, i32),
    boot_at: Instant,
    did_boot_trim: bool,
    collapsed_since: Option<Instant>,
    did_idle_trim: bool,
    vol_osd_until: Option<Instant>,
    dragging_vol: Option<Rect>,
    dragging_bright: Option<Rect>,
    dragging_vol_dial: Option<(f32, f32, f32)>,
    dragging_app_vol: Option<(String, Rect)>,
    dragging_seek: Option<Rect>,
    dragging_focus_wheel: Option<Rect>,
    tab_drag: Option<TabDragState>,
    pending_shelf_drag: Option<(usize, (f32, f32))>,
    controls: ControlsEngine,
    controls_cache: ControlsSnapshot,
    lyrics: LyricsEngine,
    lyrics_cache: LyricsSnapshot,
    wave_phase: f32,
    last_session_poll: Instant,
    last_wing_wheel_at: Instant,
    last_sys_data_version: u64,
    eq_phase: f32,
    oled_shift_x: f32,
    last_oled_shift: Instant,
    toast: Option<(String, ToastKind, Instant)>,
    toast_spring: Spring,

    // 1-click GitHub Releases direct self-updater
    update_state: UpdateState,
    update_tx: mpsc::Sender<UpdateEvent>,
    update_rx: mpsc::Receiver<UpdateEvent>,

    // One-time local 60-second GitHub Star prompt (strictly local, zero telemetry)
    usage_active_secs: f32,
    last_usage_tick: Instant,
    star_prompt_active: bool,
    star_prompt_until: Option<Instant>,
    star_prompt_spring: Spring,

    hits: Vec<HitTarget>,
    notch_rect: Rect,
    split_wing_rect: Option<Rect>,
    last_frame: Instant,
    last_clock_tick: i64,
    dirty: bool,
    tray_added: bool,
    tray_hicon: Option<HICON>,
}

impl App {
    fn new(hwnd: HWND) -> Option<Self> {
        let display = DisplayProfile::detect(hwnd);
        let dpi = display.dpi;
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
            audio.set_icon(k, buf);
        }
        let (quick_app_pick_tx, quick_app_pick_rx) =
            mpsc::channel::<(usize, String, String, Option<IconBuffer>)>();
        let quick_app_pick_busy = Arc::new(AtomicBool::new(false));
        let (installed_apps_tx, installed_apps_rx) =
            mpsc::channel::<(Vec<InstalledApp>, Vec<(String, IconBuffer)>)>();
        for it in shelf.snapshot_items() {
            if let Some(buf) = crate::icons::extract_shell_file_icon(&it.path) {
                audio.register_icon(format!("shelf:{}", it.path), buf);
            }
        }
        let focus = FocusEngine::new();
        let initial_focus_frac = focus.wheel_fraction();
        let vault = VaultEngine::new();
        let controls = ControlsEngine::new();
        let controls_cache = controls.snapshot();
        let lyrics = LyricsEngine::new();
        let lyrics_cache = LyricsSnapshot::default();

        let first_tab = cfg
            .enabled_feature_tabs()
            .into_iter()
            .next()
            .unwrap_or(TabId::Media);

        let sport_picker_open = !cfg.sport_configured;
        let (update_tx, update_rx) = mpsc::channel();

        let app = Self {
            hwnd,
            dpi,
            display,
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
            installed_apps: Vec::new(),
            installed_apps_loaded: false,
            installed_apps_loading: false,
            installed_apps_rx,
            installed_apps_tx,
            app_picker_slot: None,
            app_picker_scroll: 0,
            app_picker_search_active: false,
            app_picker_search_query: String::new(),
            vault,
            clips_scroll: 0,
            notes_scroll: 0,
            note_input_active: false,
            note_input_text: String::new(),
            caret_tick_at: Instant::now(),
            gaming_paused_flag,
            in_gaming_zero_mode: false,
            w_spring: Spring::new(112.0),
            h_spring: Spring::new(28.0),
            exp_spring: Spring::new(0.0),
            wing_w_spring: Spring::new(72.0),
            pill_hover_spring: Spring::new(0.0),
            size_morphing: false,
            size_grace_until: None,
            tab_ind_x: Spring::new(0.0),
            tab_ind_w: Spring::new(54.0),
            tab_ind_init: false,
            tab_trans: Spring::new(0.0),
            tab_dir: 1.0,
            focus_wheel_spring: Spring::new(initial_focus_frac),
            sys_ring_springs: [Spring::new(0.0); 4],
            focus_pulse_phase: 0.0,
            focus_finish_wave_at: None,
            focus_selected_day: None,
            active_tab: first_tab,
            media_mixer_open: false,
            mixer_scroll: 0,
            settings_page: 0,
            expanded: false,
            pinned: false,
            hovered: false,
            hover_pos: None,
            last_hovered_action: None,
            pressed_action: None,
            hover_since: None,
            leave_since: None,
            vol_scroll_cooldown_until: None,
            hover_timer_active: false,
            fast_timer_active: false,
            fast_timer_ms: 0,
            last_eq_tick: Instant::now(),
            last_rgn: (false, 0, 0, 0, 0, 0, 0, 0, 0),
            boot_at: Instant::now(),
            did_boot_trim: false,
            collapsed_since: Some(Instant::now()),
            did_idle_trim: false,
            vol_osd_until: None,
            dragging_vol: None,
            dragging_bright: None,
            dragging_vol_dial: None,
            dragging_app_vol: None,
            dragging_seek: None,
            dragging_focus_wheel: None,
            tab_drag: None,
            pending_shelf_drag: None,
            controls,
            controls_cache,
            lyrics,
            lyrics_cache,
            wave_phase: 0.0,
            last_session_poll: Instant::now(),
            last_wing_wheel_at: Instant::now() - Duration::from_secs(1),
            last_sys_data_version: 0,
            eq_phase: 0.0,
            oled_shift_x: 0.0,
            last_oled_shift: Instant::now(),
            toast: None,
            toast_spring: Spring::new(0.0),
            update_state: UpdateState::Idle,
            update_tx,
            update_rx,
            usage_active_secs: 0.0,
            last_usage_tick: Instant::now(),
            star_prompt_active: false,
            star_prompt_until: None,
            star_prompt_spring: Spring::new(0.0),
            hits: Vec::with_capacity(96),
            notch_rect: Rect::new((CANVAS_W_DIP - 112.0) * 0.5, 6.0, 112.0, 28.0),
            split_wing_rect: None,
            last_frame: Instant::now(),
            last_clock_tick: chrono::Local::now().timestamp() / 60,
            dirty: true,
            tray_added: false,
            tray_hicon: None,
        };
        app.reposition_window();

        let (blur_ok, backdrop_ok, drv) = app.gpu.blur_status();
        let scale_pct = (app.dpi / 96.0 * 100.0).round() as u32;
        let log_line = format!(
            "RustyNotch started | display={}x{}@{}Hz | dpi={:.0} ({}%) | d3d={} + D2D1 + DirectWrite-NATURAL | glass_blur={} backdrop={} | audio_out='{}' (vbcable={}) | theme={:?} | shape={:?} | idle={:?} | sport='{}' ({})\n",
            app.display.width_px,
            app.display.height_px,
            app.display.refresh_hz,
            app.dpi,
            scale_pct,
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

    /// Re-detects monitor native resolution, per-monitor DPI, and hardware refresh rate (Hz)
    /// when displays change, wake, scale, or swap monitors.
    fn refresh_display_profile(&mut self, dpi_override: Option<f32>) {
        let mut prof = DisplayProfile::detect(self.hwnd);
        if let Some(d) = dpi_override {
            if d >= 96.0 {
                prof.dpi = d;
            }
        }
        let dpi_changed = (self.dpi - prof.dpi).abs() > 0.5;
        self.display = prof;
        self.dpi = prof.dpi;
        if dpi_changed {
            self.gpu.update_dpi(self.dpi);
        }
        self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
        self.reposition_window();
        self.sync_fast_timer();
        self.dirty = true;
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

    fn focus_finish_wave_t(&self) -> Option<f32> {
        let t0 = self.focus_finish_wave_at?;
        let elapsed = t0.elapsed().as_secs_f32();
        if elapsed < 2.8 {
            Some((elapsed / 2.8).clamp(0.0, 1.0))
        } else {
            None
        }
    }

    fn sync_fast_timer(&mut self) {
        let want = !self.in_gaming_zero_mode
            && (self.needs_fast_eq()
                || self.focus_finish_wave_t().is_some()
                || (self.expanded && self.active_tab == TabId::Media && self.media_mixer_open)
                || self.shelf.is_drag_hovering());
        let desired_ms = if want {
            self.display.eq_timer_ms(self.expanded)
        } else {
            0
        };
        if want == self.fast_timer_active && desired_ms == self.fast_timer_ms {
            return;
        }
        self.fast_timer_active = want;
        self.fast_timer_ms = desired_ms;
        self.last_eq_tick = Instant::now();
        unsafe {
            if want {
                let _ = SetTimer(self.hwnd, TIMER_FAST, desired_ms.max(8), None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_FAST);
            }
        }
    }

    fn split_wing_active(&self, mode: NotchVisualMode) -> bool {
        self.cfg.corner_style.is_split_dual()
            && !matches!(
                mode,
                NotchVisualMode::DropZone
                    | NotchVisualMode::VolumeOsd
                    | NotchVisualMode::StarPrompt
                    | NotchVisualMode::MatchReminder
                    | NotchVisualMode::GoalFlash
            )
            && !(mode == NotchVisualMode::Idle && self.cfg.idle_style == IdleStyle::MinimalBar)
    }

    /// Clips the HWND's kernel window region strictly to the exact visible pill, exact concave
    /// Bezel Notch ears (never slicing off shoulders!), and detached Split Island right wing.
    #[allow(clippy::too_many_arguments)]
    fn sync_window_region(
        &mut self,
        nx: f32,
        ny: f32,
        w: f32,
        h: f32,
        radius: f32,
        ear: f32,
        split_wing: Option<Rect>,
        morphing: bool,
    ) {
        let zero_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
        if morphing && self.expanded && self.last_rgn != zero_rgn {
            return;
        }
        let scale = (self.dpi / 96.0).max(1.0);
        let is_bezel = self.cfg.corner_style.is_bezel_merged();

        // Give expanded shells generous shadow/AA clearance so 1-bit GDI SetWindowRgn NEVER
        // stair-steps Direct2D's anti-aliased rounded corners or slices off the floating shadow,
        // while keeping collapsed pills tight (+3px) so surrounding app clicks pass straight through!
        let (pad_x, pad_t, pad_b) = if self.expanded && !is_bezel {
            (5.0_f32, 3.0_f32, 7.0_f32)
        } else if !is_bezel {
            (3.0_f32, 3.0_f32, 4.0_f32)
        } else {
            (2.5_f32, 0.0_f32, 4.5_f32)
        };

        let l = ((nx - pad_x) * scale).floor().max(0.0) as i32;
        // Fitts's Law top-edge bridge when expanded: span the small floating top margin up to y=0
        // so moving quickly toward the top tab bar never triggers accidental WM_MOUSELEAVE!
        let t = if is_bezel || self.expanded {
            0i32
        } else {
            ((ny - pad_t) * scale).floor().max(0.0) as i32
        };
        // +1 accounts for GDI CreateRoundRectRgn exclusive right/bottom coordinates so AA edges never clip!
        let r = ((nx + w + pad_x) * scale).ceil() as i32 + 1;
        let b = ((ny + h + pad_b) * scale).ceil() as i32 + 1;
        let ell = (((radius + pad_x) * 2.0 * scale).round() as i32).max(2);
        let e_px = if is_bezel {
            ((ear + 2.0) * scale).ceil() as i32
        } else {
            0
        };

        // Generous ±3.5 DIP AA/shadow clearance on Split Wing so 1-bit GDI NEVER clips or blurs its rim!
        let (sat_l, sat_r) = if let Some(wr) = split_wing {
            let sl = ((wr.x - 3.5) * scale).floor().max(0.0) as i32;
            let sr = ((wr.x + wr.w + 3.5) * scale).ceil() as i32 + 1;
            (sl, sr)
        } else {
            (0, 0)
        };

        let key = (is_bezel, l, t, r, b, ell, e_px, sat_l, sat_r);
        if key == self.last_rgn {
            return;
        }

        if morphing && !self.expanded && self.last_rgn != zero_rgn && self.last_rgn.0 == is_bezel {
            let (_, pl, _, pr, pb, _, _, psl, psr) = self.last_rgn;
            let max_delta = (l - pl)
                .abs()
                .max((r - pr).abs())
                .max((b - pb).abs())
                .max((sat_l - psl).abs())
                .max((sat_r - psr).abs());
            if max_delta < 2 {
                return;
            }
        }
        self.last_rgn = key;

        unsafe {
            let hrgn = if is_bezel {
                // Exact flat-top rounded-bottom body + true concave left & right ears (ZERO sliced corners!)
                let r_px = (ell / 2).max(2);
                let body_round = CreateRoundRectRgn(l, -r_px, r, b, ell, ell);
                let clip_top = CreateRectRgn(l, 0, r, b);
                if !body_round.is_invalid() && !clip_top.is_invalid() {
                    let _ = CombineRgn(body_round, body_round, clip_top, RGN_AND);
                }
                if !clip_top.is_invalid() {
                    let _ = DeleteObject(clip_top);
                }
                if !body_round.is_invalid() && e_px > 1 {
                    let x0 = (nx * scale).floor() as i32;
                    let x1 = ((nx + w) * scale).ceil() as i32;
                    // Left concave ear = box [x0 - e_px .. x0 + 1, 0 .. e_px + 1] MINUS circle centered at (x0 - e_px, e_px)
                    let left_box = CreateRectRgn((x0 - e_px).max(0), 0, x0 + 1, e_px + 1);
                    let left_cut = CreateEllipticRgn(x0 - 2 * e_px, 0, x0, 2 * e_px);
                    if !left_box.is_invalid() && !left_cut.is_invalid() {
                        let _ = CombineRgn(left_box, left_box, left_cut, RGN_DIFF);
                        let _ = CombineRgn(body_round, body_round, left_box, RGN_OR);
                    }
                    if !left_box.is_invalid() {
                        let _ = DeleteObject(left_box);
                    }
                    if !left_cut.is_invalid() {
                        let _ = DeleteObject(left_cut);
                    }
                    // Right concave ear = box [x1 - 1 .. x1 + e_px, 0 .. e_px + 1] MINUS circle centered at (x1 + e_px, e_px)
                    let right_box = CreateRectRgn(x1 - 1, 0, x1 + e_px, e_px + 1);
                    let right_cut = CreateEllipticRgn(x1, 0, x1 + 2 * e_px, 2 * e_px);
                    if !right_box.is_invalid() && !right_cut.is_invalid() {
                        let _ = CombineRgn(right_box, right_box, right_cut, RGN_DIFF);
                        let _ = CombineRgn(body_round, body_round, right_box, RGN_OR);
                    }
                    if !right_box.is_invalid() {
                        let _ = DeleteObject(right_box);
                    }
                    if !right_cut.is_invalid() {
                        let _ = DeleteObject(right_cut);
                    }
                }
                body_round
            } else {
                CreateRoundRectRgn(l, t, r, b, ell, ell)
            };

            if !hrgn.is_invalid() {
                if let Some(wr) = split_wing {
                    if sat_r > sat_l {
                        let sat_t = ((wr.y - 3.5) * scale).floor().max(0.0) as i32;
                        let sat_b = ((wr.y + wr.h + 4.5) * scale).ceil() as i32 + 1;
                        let sat_ell = (((wr.h + 7.0) * scale).round() as i32).max(2);
                        let sat_rgn = CreateRoundRectRgn(sat_l, sat_t, sat_r, sat_b, sat_ell, sat_ell);
                        if !sat_rgn.is_invalid() {
                            let _ = CombineRgn(hrgn, hrgn, sat_rgn, RGN_OR);
                            let _ = DeleteObject(sat_rgn);
                        }
                    }
                }
                if SetWindowRgn(self.hwnd, hrgn, false) == 0 {
                    let _ = DeleteObject(hrgn);
                }
            }
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        let kind = classify_toast(&text);
        self.toast = Some((text, kind, Instant::now() + Duration::from_millis(2000)));
        self.toast_spring.target = 1.0;
        self.last_frame = Instant::now();
        self.dirty = true;
    }

    fn is_text_input_active(&self) -> bool {
        self.sport_search_active || self.app_picker_search_active || self.note_input_active
    }

    fn focus_for_typing(&mut self) {
        self.caret_tick_at = Instant::now();
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(self.hwnd);
        }
        self.dirty = true;
    }

    fn start_installed_apps_scan(&mut self) {
        if self.installed_apps_loaded || self.installed_apps_loading {
            return;
        }
        self.installed_apps_loading = true;
        let tx = self.installed_apps_tx.clone();
        std::thread::spawn(move || {
            let res = discover_installed_apps();
            let _ = tx.send(res);
        });
    }

    fn launch_custom_exe_dialog(&mut self, slot_idx: usize) {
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
            let ear = if self.cfg.corner_style.is_bezel_merged() {
                bezel_ear_radius(eh, 1.0)
            } else {
                0.0
            };
            self.sync_window_region(
                nx,
                ny,
                ew,
                eh,
                self.cfg.corner_style.expanded_radius(),
                ear,
                None,
                false,
            );
            if self.active_tab == TabId::System {
                self.system_active_flag.store(true, Ordering::Release);
                let _ = self.system_wake_tx.send(());
            }
        } else {
            self.size_morphing = false;
            self.size_grace_until = None;
            self.sport_search_active = false;
            self.app_picker_search_active = false;
            self.app_picker_slot = None;
            self.note_input_active = false;
            self.collapsed_since = Some(Instant::now());
            self.system_active_flag.store(false, Ordering::Relaxed);
        }
        self.last_frame = Instant::now();
        self.dirty = true;
    }

    fn apply_scale_change(&mut self, next_scale: NotchScale) {
        if self.cfg.scale == next_scale {
            return;
        }
        self.cfg.scale = next_scale;
        self.cfg.save();
        self.tab_ind_init = false;
        // Clamp adaptive scroll offsets & clear any active drags cleanly when changing size tier
        let (sc, sr) = shelf_grid(next_scale);
        let shelf_cap = sc * sr;
        self.shelf_scroll = self.shelf_scroll.min(self.shelf.count().saturating_sub(shelf_cap));
        let mix_cap = mixer_visible_rows(next_scale);
        self.mixer_scroll = self.mixer_scroll.min(self.audio.sessions.len().saturating_sub(mix_cap));
        let clip_cap = clips_visible_rows(next_scale);
        self.clips_scroll = self.clips_scroll.min(self.vault.clips.len().saturating_sub(clip_cap));
        let note_cap = notes_visible_rows(next_scale);
        self.notes_scroll = self.notes_scroll.min(self.vault.notes.len().saturating_sub(note_cap));
        self.dragging_vol = None;
        self.dragging_vol_dial = None;
        self.dragging_app_vol = None;
        self.dragging_seek = None;
        self.dragging_focus_wheel = None;

        if self.expanded {
            self.size_morphing = true;
            self.size_grace_until = Some(Instant::now() + Duration::from_millis(850));
            self.leave_since = None;
            let (tw, th) = self.cfg.scale.expanded_size();
            let bw = self.w_spring.val.max(tw) + 4.0;
            let bh = self.h_spring.val.max(th) + 4.0;
            let bnx = (CANVAS_W_DIP - bw) * 0.5;
            let bny = self.cfg.effective_top_margin_px() as f32;
            let ear = if self.cfg.corner_style.is_bezel_merged() {
                bezel_ear_radius(bh, 1.0)
            } else {
                0.0
            };
            self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
            self.sync_window_region(
                bnx,
                bny,
                bw,
                bh,
                self.cfg.corner_style.expanded_radius(),
                ear,
                None,
                false,
            );
        } else {
            self.size_morphing = false;
            self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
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
        self.sport_search_active = false;
        self.app_picker_search_active = false;
        self.note_input_active = false;
        if next != TabId::System {
            self.app_picker_slot = None;
        }
        if next == TabId::System {
            self.system_active_flag.store(true, Ordering::Release);
            let _ = self.system_wake_tx.send(());
            self.start_installed_apps_scan();
        } else {
            self.system_active_flag.store(false, Ordering::Release);
        }
        if next != TabId::Sport {
            self.sport_search_active = false;
        } else if !self.cfg.sport_configured || self.sport_picker_open {
            self.sport_picker_open = !self.cfg.sport_configured || self.sport_picker_open;
            let _ = self
                .sport_tx
                .send(SportCmd::PrefetchPresetLogos(self.sport_league_filter));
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
                // Exact 1:1 physical pixel match with GpuCompositor's DXGI swapchain (zero stretch blur!)
                let win_w = dip_to_phys_px(CANVAS_W_DIP, self.dpi) as i32;
                let win_h = dip_to_phys_px(CANVAS_H_DIP, self.dpi) as i32;
                let mr = mi.rcMonitor;
                let x = mr.left + ((mr.right - mr.left) - win_w) / 2;
                let y = mr.top;
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, win_w, win_h, SWP_NOACTIVATE);
            }
        }
    }

    /// Builds a pixel-perfect 32×32 Option 2 ("Chiseled Notch Horizon") HICON from embedded BGRA bytes.
    fn create_rustynotch_icon() -> Option<HICON> {
        const SZ: i32 = 32;
        const ICON_BGRA: &[u8] = include_bytes!("../assets/tray-icon-32.bgra");
        if ICON_BGRA.len() != (SZ * SZ * 4) as usize {
            return None;
        }
        unsafe {
            let color_bmp = CreateBitmap(SZ, SZ, 1, 32, Some(ICON_BGRA.as_ptr() as *const _));
            if color_bmp.is_invalid() {
                return None;
            }
            let mask_bytes = vec![0u8; ((SZ * SZ) / 8) as usize];
            let mask_bmp = CreateBitmap(SZ, SZ, 1, 1, Some(mask_bytes.as_ptr() as *const _));
            if mask_bmp.is_invalid() {
                let _ = DeleteObject(color_bmp);
                return None;
            }
            let ii = ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask_bmp,
                hbmColor: color_bmp,
            };
            let hicon = CreateIconIndirect(&ii).ok();
            let _ = DeleteObject(color_bmp);
            let _ = DeleteObject(mask_bmp);
            hicon
        }
    }

    fn add_tray_icon(&mut self) {
        if self.tray_added {
            return;
        }
        let custom_icon = Self::create_rustynotch_icon();
        unsafe {
            let hicon = custom_icon
                .unwrap_or_else(|| LoadIconW(None, IDI_APPLICATION).unwrap_or_default());
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAYICON,
                hIcon: hicon,
                ..Default::default()
            };
            let tip = "RustyNotch — Dynamic Notch (Ctrl+Alt+O)";
            for (i, ch) in tip.encode_utf16().take(127).enumerate() {
                nid.szTip[i] = ch;
            }
            self.tray_added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
            self.tray_hicon = custom_icon;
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
        if let Some(hi) = self.tray_hicon.take() {
            unsafe {
                let _ = DestroyIcon(hi);
            }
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
        if self.cfg.volume_osd && self.vol_osd_until.is_some_and(|u| Instant::now() < u) {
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
                .is_some_and(|u| Instant::now() < u)
        {
            return NotchVisualMode::MatchReminder;
        }
        if self.star_prompt_active {
            return NotchVisualMode::StarPrompt;
        }
        // Active or paused Focus/Break session takes collapsed countdown slot
        if self.focus.pill_view().is_some() {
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
        let is_bezel = self.cfg.corner_style.is_bezel_merged();
        let bezel_h_add: f32 = if is_bezel { 2.0 } else { 0.0 };
        let scale_h_off: f32 = match self.cfg.scale {
            NotchScale::Compact => -3.0,
            NotchScale::Standard => 0.0,
            NotchScale::Wide => 3.0,
        };
        let wing_active = self.split_wing_active(mode);
        let mic_inline_extra = if self.audio.mic_muted
            && !wing_active
            && !matches!(mode, NotchVisualMode::DropZone | NotchVisualMode::Expanded | NotchVisualMode::VolumeOsd)
            && !(mode == NotchVisualMode::Idle && self.cfg.idle_style == IdleStyle::MinimalBar)
        {
            28.0
        } else {
            0.0
        };
        let caffeine_inline_extra = if self.system_cache.caffeine_on
            && !wing_active
            && mode == NotchVisualMode::Idle
            && self.focus.pill_view().is_none()
            && !matches!(self.cfg.idle_style, IdleStyle::MinimalBar | IdleStyle::SystemPulse)
        {
            24.0
        } else {
            0.0
        };
        let (tw, th, te) = match mode {
            NotchVisualMode::DropZone => (376.0, 94.0, 0.0),
            NotchVisualMode::Expanded => {
                let (ew, eh) = self.cfg.scale.expanded_size();
                let max_ew = (self.display.width_dip() - 24.0).clamp(360.0, CANVAS_W_DIP - 16.0);
                (ew.min(max_ew), eh, 1.0)
            }
            NotchVisualMode::VolumeOsd => {
                let base_w = if self.cfg.scale == NotchScale::Wide { 296.0 } else { 248.0 * f };
                (base_w, (32.0 + scale_h_off + bezel_h_add).max(28.0), 0.0)
            }
            NotchVisualMode::GoalFlash => (348.0 * f, 34.0 + bezel_h_add, 0.0),
            NotchVisualMode::MatchReminder => (368.0 * f, 34.0 + bezel_h_add, 0.0),
            NotchVisualMode::StarPrompt => (344.0 * f, (36.0 + bezel_h_add).max(34.0), 0.0),
            NotchVisualMode::LiveMatchCompact => {
                let live_len = self
                    .sport_cache
                    .live_match
                    .as_ref()
                    .or(self.sport_cache.recent_ft_match.as_ref())
                    .map(|m| m.compact_live_pill().len())
                    .unwrap_or(14);
                let est = (live_len as f32 * 7.4 + 78.0).clamp(218.0, 276.0);
                (est * f + mic_inline_extra, (30.0 + scale_h_off + bezel_h_add).max(28.0), 0.0)
            }
            NotchVisualMode::MatchdayCompact => {
                let txt_len = self
                    .sport_cache
                    .upcoming
                    .first()
                    .map(|m| m.compact_matchday_pill(self.cfg.use_24h_clock).len())
                    .unwrap_or(16);
                let est = (txt_len as f32 * 7.2 + 76.0).clamp(212.0, 272.0);
                (est * f + mic_inline_extra, (30.0 + scale_h_off + bezel_h_add).max(28.0), 0.0)
            }
            NotchVisualMode::MediaCompact => {
                let base_w = match self.cfg.scale {
                    NotchScale::Compact => 244.0,
                    NotchScale::Standard => 284.0,
                    NotchScale::Wide => 334.0,
                };
                (base_w + mic_inline_extra, (32.0 + scale_h_off + bezel_h_add).max(28.0), 0.0)
            }
            NotchVisualMode::Idle => {
                if self.cfg.idle_style == IdleStyle::MinimalBar {
                    let mw = if is_bezel { 88.0 } else { 84.0 };
                    let mh = if is_bezel { 11.0 } else { 10.0 };
                    (mw, mh, 0.0)
                } else if let Some(pv) = self.focus.pill_view() {
                    if pv.finished {
                        (146.0 * f, (28.0 + scale_h_off + bezel_h_add).max(26.0), 0.0)
                    } else if self.cfg.focus_pill_liquid_bar {
                        (140.0 * f + mic_inline_extra * 0.5, (25.0 + bezel_h_add).max(24.0), 0.0)
                    } else {
                        let with_eq =
                            self.cfg.tab_media && self.media_cache.has_session && self.media_cache.is_playing;
                        let tag_extra = if self.cfg.scale == NotchScale::Wide { 44.0 } else { 0.0 };
                        let base = if with_eq { 152.0 } else { 120.0 };
                        (base * f + tag_extra + mic_inline_extra, (29.0 + scale_h_off + bezel_h_add).max(27.0), 0.0)
                    }
                } else {
                    let pill_h = (31.0 + scale_h_off + bezel_h_add).max(28.0);
                    match self.cfg.idle_style {
                        IdleStyle::ClockDate => {
                            let base = if self.cfg.show_clock_seconds { 218.0 } else { 192.0 };
                            (base * f + mic_inline_extra + caffeine_inline_extra, pill_h, 0.0)
                        }
                        IdleStyle::SystemPulse => {
                            let base = match self.cfg.scale {
                                NotchScale::Compact => 168.0,
                                NotchScale::Standard => 204.0,
                                NotchScale::Wide => 252.0,
                            };
                            (base + mic_inline_extra, pill_h, 0.0)
                        }
                        _ => {
                            if self.cfg.show_clock_seconds {
                                (138.0 * f + mic_inline_extra + caffeine_inline_extra, pill_h, 0.0)
                            } else {
                                (116.0 * f + mic_inline_extra + caffeine_inline_extra, pill_h, 0.0)
                            }
                        }
                    }
                }
            }
        };

        let target_wing_w = if wing_active {
            compute_split_wing_width(
                &self.cfg,
                mode,
                &self.media_cache,
                &self.audio,
                &self.focus,
                &self.sport_cache,
                &self.system_cache,
                self.shelf.count(),
            )
        } else {
            self.wing_w_spring.target
        };

        let over_main_collapsed = !self.expanded
            && self.hovered
            && self.hover_pos.is_some_and(|(hx, hy)| self.notch_rect.contains(hx, hy))
            && !self
                .split_wing_rect
                .zip(self.hover_pos)
                .is_some_and(|(wr, (hx, hy))| wr.contains(hx, hy));
        let hover_swell_target = if over_main_collapsed && mode != NotchVisualMode::DropZone {
            1.0
        } else {
            0.0
        };
        if (self.pill_hover_spring.target - hover_swell_target).abs() > 0.01 {
            self.pill_hover_spring.target = hover_swell_target;
            self.last_frame = Instant::now();
            self.dirty = true;
        }
        // Universal Dynamic-Island toast spring target & collapsed pill takeover morph!
        let toast_holding = self
            .toast
            .as_ref()
            .is_some_and(|(_, _, u)| Instant::now() < *u);
        let desired_toast_t = if toast_holding { 1.0 } else { 0.0 };
        if (self.toast_spring.target - desired_toast_t).abs() > 0.01 {
            self.toast_spring.target = desired_toast_t;
            self.last_frame = Instant::now();
            self.dirty = true;
        }
        // While collapsed and toast is holding or still fading out above 0.35, morph pill cleanly to fit message!
        let toast_pill_takeover = !self.expanded
            && mode != NotchVisualMode::DropZone
            && self.toast.is_some()
            && (toast_holding || self.toast_spring.val > 0.35);
        let (tw, th) = if toast_pill_takeover {
            let msg_len = self
                .toast
                .as_ref()
                .map(|(s, _, _)| s.chars().count())
                .unwrap_or(16);
            let toast_w = (msg_len as f32 * 6.9 + 64.0).clamp(172.0, 386.0);
            let toast_h = (32.0 + scale_h_off + bezel_h_add).max(30.0);
            (toast_w, toast_h)
        } else {
            (tw, th)
        };

        // Subtle Apple-style +5px magnetic anticipation swell while hovering collapsed pill!
        let tw = if !self.expanded
            && !toast_pill_takeover
            && !matches!(
                mode,
                NotchVisualMode::DropZone | NotchVisualMode::VolumeOsd | NotchVisualMode::StarPrompt
            )
            && !(mode == NotchVisualMode::Idle && self.cfg.idle_style == IdleStyle::MinimalBar)
        {
            tw + 5.0 * self.pill_hover_spring.val.clamp(0.0, 1.0)
        } else {
            tw
        };

        if (self.w_spring.target - tw).abs() > 0.1
            || (self.h_spring.target - th).abs() > 0.1
            || (self.exp_spring.target - te).abs() > 0.005
            || (self.wing_w_spring.target - target_wing_w).abs() > 0.2
        {
            self.w_spring.target = tw;
            self.h_spring.target = th;
            self.exp_spring.target = te;
            self.wing_w_spring.target = target_wing_w;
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

        let target_wheel = self.focus.wheel_fraction();
        if (self.focus_wheel_spring.target - target_wheel).abs() > 0.001 {
            self.focus_wheel_spring.target = target_wheel;
            self.last_frame = Instant::now();
            self.dirty = true;
        }

        if self.expanded && self.active_tab == TabId::System {
            let targets = [
                self.system_cache.cpu_pct.clamp(0.0, 100.0),
                self.system_cache.ram_pct.clamp(0.0, 100.0),
                self.system_cache.disk_used_pct.clamp(0.0, 100.0),
                self.system_cache.gpu_util_pct.map(|u| u as f32).unwrap_or(0.0).clamp(0.0, 100.0),
            ];
            for i in 0..4 {
                if (self.sys_ring_springs[i].target - targets[i]).abs() > 0.15 {
                    self.sys_ring_springs[i].target = targets[i];
                    self.last_frame = Instant::now();
                    self.dirty = true;
                }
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
            || self.pill_hover_spring.is_active(0.008, 0.04)
            || self.toast_spring.is_active(0.004, 0.02)
            || self.star_prompt_spring.is_active(0.004, 0.02)
            || (!self.expanded && self.wing_w_spring.is_active(0.12, 0.45))
            || (self.expanded
                && (self.tab_ind_x.is_active(0.12, 0.5)
                    || self.tab_ind_w.is_active(0.12, 0.5)
                    || self.tab_trans.is_active(0.004, 0.02)
                    || (self.active_tab == TabId::Focus
                        && self.focus_wheel_spring.is_active(0.0015, 0.01))
                    || (self.active_tab == TabId::System
                        && self.sys_ring_springs.iter().any(|s| s.is_active(0.12, 0.6)))))
    }

    fn is_actively_dragging(&self) -> bool {
        if self.in_gaming_zero_mode {
            return false;
        }
        self.dragging_vol.is_some()
            || self.dragging_vol_dial.is_some()
            || self.dragging_app_vol.is_some()
            || self.dragging_seek.is_some()
            || self.dragging_focus_wheel.is_some()
            || self.tab_drag.is_some_and(|td| td.reordering)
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
                || (self.focus.any_running() && !self.expanded && !self.cfg.focus_pill_liquid_bar))
    }

    fn enter_gaming_zero_mode(&mut self) {
        if self.in_gaming_zero_mode {
            return;
        }
        self.in_gaming_zero_mode = true;
        self.expanded = false;
        self.hovered = false;
        self.sport_search_active = false;
        self.app_picker_search_active = false;
        self.app_picker_slot = None;
        self.note_input_active = false;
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
        self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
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

        // 2. Core Audio Events (track external mic mute changes too!)
        let prev_mic_muted = self.audio.mic_muted;
        if self.audio.poll_events() {
            if self.cfg.volume_osd && !self.expanded {
                self.vol_osd_until = Some(Instant::now() + Duration::from_millis(1350));
            }
            self.dirty = true;
        }
        if self.audio.mic_muted != prev_mic_muted {
            self.dirty = true;
        }
        if let Some(u) = self.vol_osd_until {
            if Instant::now() >= u {
                self.vol_osd_until = None;
                self.dirty = true;
            }
        }
        if let Some((_, _, u)) = &self.toast {
            if Instant::now() >= *u && self.toast_spring.target > 0.5 {
                self.toast_spring.target = 0.0;
                self.last_frame = Instant::now();
                self.dirty = true;
            }
        }

        // 1-click GitHub Releases direct self-updater worker events
        while let Ok(ev) = self.update_rx.try_recv() {
            match ev {
                UpdateEvent::UpToDate { version } => {
                    self.update_state = UpdateState::UpToDate {
                        version: version.clone(),
                    };
                    self.show_toast(format!("Up to date ({version})"));
                }
                UpdateEvent::Downloading { version, pct } => {
                    let first_tick = !matches!(self.update_state, UpdateState::Downloading { .. });
                    self.update_state = UpdateState::Downloading {
                        version: version.clone(),
                        pct,
                    };
                    if first_tick {
                        self.show_toast(format!("Downloading {version}..."));
                    }
                    self.dirty = true;
                }
                UpdateEvent::Installing { version } => {
                    self.update_state = UpdateState::Installing {
                        version: version.clone(),
                    };
                    self.show_toast(format!("Installing {version}..."));
                }
                UpdateEvent::ReadyToRestart => unsafe {
                    let _ = DestroyWindow(self.hwnd);
                    return;
                },
                UpdateEvent::ManualAvailable { version, html_url } => {
                    self.update_state = UpdateState::ManualAvailable {
                        version: version.clone(),
                        html_url: html_url.clone(),
                    };
                    open_url_in_browser(&html_url);
                    self.show_toast(format!("Update {version} opened on GitHub"));
                }
                UpdateEvent::Failed(err) => {
                    self.update_state = UpdateState::Failed(err.clone());
                    self.show_toast(format!("Update failed: {err}"));
                }
            }
        }

        // Non-annoying, strictly local GitHub Star reminder:
        // First appears after 60s of calm active use, then repeats at a randomized 4–5h interval
        // (persisted across restarts & reboots), and stops permanently once the user stars.
        let usage_dt = self.last_usage_tick.elapsed().as_secs_f32().min(2.0);
        self.last_usage_tick = Instant::now();
        if !self.in_gaming_zero_mode && !self.star_prompt_active {
            self.usage_active_secs = (self.usage_active_secs + usage_dt).min(3600.0);
        }
        let now_unix = current_unix_secs();
        if !self.star_prompt_active
            && is_star_prompt_due(
                self.cfg.star_prompt_starred,
                self.cfg.star_prompt_next_at_unix,
                now_unix,
                self.usage_active_secs,
            )
            && !self.in_gaming_zero_mode
            && !self.expanded
            && !self.pinned
            && !self.shelf.is_drag_hovering()
            && !self.is_text_input_active()
            && self.toast.is_none()
            && self.vol_osd_until.is_none()
            && !self.has_goal_flash()
        {
            self.star_prompt_active = true;
            self.star_prompt_until = Some(Instant::now() + Duration::from_secs(16));
            self.star_prompt_spring.snap(0.0);
            self.star_prompt_spring.target = 1.0;
            self.usage_active_secs = 0.0;
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as u64)
                .unwrap_or(0);
            let seed = now_unix ^ (nanos << 17) ^ (std::process::id() as u64);
            self.cfg.star_prompt_next_at_unix = next_star_prompt_unix(now_unix, seed);
            self.cfg.save();
            self.last_frame = Instant::now();
            self.dirty = true;
        }
        if self.star_prompt_active {
            let hovered_prompt = self.hovered
                && !self.expanded
                && self
                    .hover_pos
                    .is_some_and(|(hx, hy)| self.notch_rect.contains(hx, hy));
            if hovered_prompt {
                // Keep calm while user aims for "Star on GitHub" or dismiss
                let min_until = Instant::now() + Duration::from_secs(3);
                if self.star_prompt_until.is_none_or(|u| u < min_until) {
                    self.star_prompt_until = Some(min_until);
                }
            } else if let Some(u) = self.star_prompt_until {
                if Instant::now() >= u && self.star_prompt_spring.target > 0.5 {
                    self.star_prompt_spring.target = 0.0;
                    self.last_frame = Instant::now();
                    self.dirty = true;
                }
            }
        }
        if self.expanded && self.is_text_input_active() {
            // Smooth caret blink cadence (~560ms) driven by TIMER_SLOW
            self.dirty = true;
        }

        // 2b. Receive completed background Installed Apps discovery results
        while let Ok((apps, icons)) = self.installed_apps_rx.try_recv() {
            for (k, buf) in icons {
                self.audio.register_icon(k, buf);
            }
            self.installed_apps = apps;
            self.installed_apps_loaded = true;
            self.installed_apps_loading = false;
            self.dirty = true;
        }

        // 2c. Receive completed background Quick-App File Picker results (0ms UI stall!)
        while let Ok((slot_idx, name, path, icon_opt)) = self.quick_app_pick_rx.try_recv() {
            self.cfg.normalize_quick_apps();
            if let Some(slot) = self.cfg.quick_apps.get_mut(slot_idx) {
                slot.name = name.clone();
                slot.path = path;
                self.cfg.save();
                if let Some(buf) = icon_opt {
                    self.audio.set_icon(dock_slot_icon_key(slot_idx), buf);
                }
                self.app_picker_slot = None;
                self.app_picker_search_active = false;
                self.show_toast(format!("Pinned {} · Right-click to edit", name));
                self.dirty = true;
            }
        }

        // 3. WASAPI per-app mixer refresh & global mic-mute override enforcement
        let need_session_poll = (self.expanded
            && self.active_tab == TabId::Media
            && self.last_session_poll.elapsed() >= Duration::from_millis(950))
            || (self.audio.is_virtual_cable
                && (self.audio.muted || self.audio.volume < 0.99)
                && self.last_session_poll.elapsed() >= Duration::from_millis(1100))
            || (self.audio.mic_muted
                && self.last_session_poll.elapsed() >= Duration::from_millis(1400));
        if need_session_poll && self.dragging_app_vol.is_none() {
            if (self.expanded && self.active_tab == TabId::Media)
                || (self.audio.is_virtual_cable && (self.audio.muted || self.audio.volume < 0.99))
            {
                self.audio.refresh_sessions();
            }
            if self.audio.mic_muted {
                self.audio.enforce_mic_mute_override();
            }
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
        // Tick visible timeline & synced lyrics smoothly every poll while playing
        if self.expanded
            && self.active_tab == TabId::Media
            && self.media_cache.has_session
            && self.media_cache.is_playing
            && !self.media_cache.is_live_stream
        {
            self.dirty = true;
        }
        self.lyrics.update_track(
            self.cfg.show_lyrics,
            self.media_cache.has_session,
            &self.media_cache.title,
            &self.media_cache.artist,
            self.media_cache.duration_secs,
        );
        let next_lyr = self.lyrics.snapshot();
        if next_lyr.track_key != self.lyrics_cache.track_key
            || next_lyr.lines.len() != self.lyrics_cache.lines.len()
        {
            self.lyrics_cache = next_lyr;
            if self.expanded && self.active_tab == TabId::Media {
                self.dirty = true;
            }
        }

        // 4b. Poll Quick Controls (Brightness, Wi-Fi, Bluetooth, Night Light) when Controls tab is visible
        if self.expanded && self.active_tab == TabId::Controls && self.dragging_bright.is_none() {
            self.controls.poll_if_due(false);
            let next_ctrl = self.controls.snapshot();
            if next_ctrl.brightness_pct != self.controls_cache.brightness_pct
                || next_ctrl.wifi_on != self.controls_cache.wifi_on
                || next_ctrl.wifi_ssid != self.controls_cache.wifi_ssid
                || next_ctrl.bluetooth_on != self.controls_cache.bluetooth_on
                || next_ctrl.night_light_on != self.controls_cache.night_light_on
            {
                self.controls_cache = next_ctrl;
                self.dirty = true;
            }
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

        // 6. Sync System telemetry (version-gated to cut idle System-tab WARP repaints by ~75%!)
        let want_sys = self.expanded && self.active_tab == TabId::System;
        let want_pulse = !self.expanded
            && (self.cfg.idle_style == IdleStyle::SystemPulse
                || (self.cfg.corner_style.is_split_dual()
                    && self.cfg.split_wing_mode == SplitWingMode::System));
        self.system_active_flag.store(want_sys, Ordering::Release);
        self.system_pulse_flag.store(want_pulse, Ordering::Release);
        if want_sys || want_pulse {
            if let Ok(g) = self.system_shared.lock() {
                if g.data_version != self.last_sys_data_version {
                    self.last_sys_data_version = g.data_version;
                    let caffeine_on = self.system_cache.caffeine_on;
                    self.system_cache = g.clone();
                    self.system_cache.caffeine_on = caffeine_on;
                    self.dirty = true;
                }
            }
        }

        // 7. Focus timer tick + zero-fast-timer subtle breathing aura (280ms slow tick ONLY when Focus is open & running!)
        let (ticked, finished_mode) = self.focus.tick();
        if ticked {
            self.dirty = true;
        }
        if self.expanded && self.active_tab == TabId::Focus && self.focus.running {
            self.focus_pulse_phase = (self.focus_pulse_phase + 0.45) % std::f32::consts::TAU;
            self.dirty = true;
        }
        if let Some(fmode) = finished_mode {
            self.focus_finish_wave_at = Some(Instant::now());
            if self.cfg.focus_chime_enabled {
                crate::focus::play_completion_chime(fmode == FocusMode::Break);
            }
            if self.expanded {
                self.switch_tab(TabId::Focus);
                match fmode {
                    FocusMode::Focus => self.show_toast("Focus session complete & saved!"),
                    FocusMode::Break => self.show_toast("Break complete — ready to focus!"),
                }
            }
            self.sync_fast_timer();
            self.dirty = true;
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
        if !self.expanded && !self.did_idle_trim
            && self
                .collapsed_since
                .map(|t| t.elapsed() >= Duration::from_secs(30))
                .unwrap_or(false)
            {
                self.did_idle_trim = true;
                trim_working_set();
            }

        self.sync_fast_timer();
        if self.expanded
            && !self.pinned
            && !self.size_morphing
            && !self.size_grace_until.is_some_and(|t| Instant::now() < t)
            && !self.is_text_input_active()
            && self.dragging_vol.is_none()
            && self.dragging_vol_dial.is_none()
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
                    let pad = 16.0;
                    let inside = px >= self.notch_rect.x - pad
                        && px <= self.notch_rect.x + self.notch_rect.w + pad
                        && py >= -4.0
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
            if self.vol_scroll_cooldown_until.is_some_and(|u| Instant::now() < u)
                || self.current_mode() == NotchVisualMode::StarPrompt
            {
                self.hover_since = None;
            } else {
                // Direct-click collapsed controls (Mic Mute orb, Awake mug, album-art Play/Pause) get
                // a calm 360ms dwell so you can click them cleanly without the notch opening mid-click;
                // neutral pill body opens in a crisp 145ms (with immediate +5px magnetic hover swell!).
                let over_direct_ctl = matches!(
                    self.last_hovered_action,
                    Some(UiAction::QuickMicMute | UiAction::QuickCaffeine | UiAction::MediaPlayPause)
                );
                let dwell_ms = if over_direct_ctl { 360 } else { 145 };
                if hs.elapsed() >= Duration::from_millis(dwell_ms) {
                    self.hover_since = None;
                    let over_wing = self
                        .split_wing_rect
                        .zip(self.hover_pos)
                        .is_some_and(|(wr, (hx, hy))| wr.contains(hx, hy));
                    if self.hovered && !self.expanded && !over_wing {
                        self.set_expanded(true);
                    }
                }
            }
        }
        if let Some(ls) = self.leave_since {
            if ls.elapsed() >= Duration::from_millis(260) {
                self.leave_since = None;
                if !self.hovered
                    && self.expanded
                    && !self.pinned
                    && !self.is_text_input_active()
                    && self.dragging_vol.is_none()
                    && self.dragging_bright.is_none()
                    && self.dragging_vol_dial.is_none()
                    && self.dragging_app_vol.is_none()
                    && self.dragging_seek.is_none()
                    && self.dragging_focus_wheel.is_none()
                    && self.tab_drag.is_none()
                {
                    self.set_expanded(false);
                }
            }
        }
        let waiting_tab_hold = self.tab_drag.is_some_and(|td| !td.reordering);
        if self.hover_since.is_none() && self.leave_since.is_none() && !waiting_tab_hold {
            self.set_hover_timer(false);
        }
    }

    fn tick_eq(&mut self, dt: f32) {
        if self.in_gaming_zero_mode {
            return;
        }
        if self.needs_fast_eq() {
            let step = dt.clamp(0.001, 0.06);
            self.eq_phase += step * 5.8;
            if self.eq_phase > 1000.0 {
                self.eq_phase -= 1000.0;
            }
            self.wave_phase += step * 3.4;
            if self.wave_phase > std::f32::consts::TAU * 100.0 {
                self.wave_phase -= std::f32::consts::TAU * 100.0;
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
        if let Some(t0) = self.focus_finish_wave_at {
            if t0.elapsed().as_secs_f32() >= 2.8 {
                self.focus_finish_wave_at = None;
                self.sync_fast_timer();
            }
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

        let was_morphing = self.is_morphing();
        let mut moved = false;
        let (w_omega, w_zeta) = if self.size_morphing {
            (24.5, 1.0) // Critically-damped Apple-silky resize glide: zero bounce, zero overshoot
        } else {
            (30.0, 0.91)
        };
        moved |= self.w_spring.step_tuned(dt, w_omega, w_zeta, 0.08, 0.35);
        moved |= self.h_spring.step_tuned(dt, w_omega, w_zeta, 0.08, 0.35);
        moved |= self.exp_spring.step_tuned(dt, 34.0, 1.0, 0.003, 0.015);
        moved |= self.wing_w_spring.step_tuned(dt, 30.0, 0.92, 0.12, 0.45);
        moved |= self.pill_hover_spring.step_tuned(dt, 44.0, 1.0, 0.008, 0.04);
        moved |= self.toast_spring.step_tuned(dt, 28.0, 0.96, 0.004, 0.02);
        if let Some((_, _, u)) = &self.toast {
            if Instant::now() >= *u && self.toast_spring.val < 0.015 && self.toast_spring.target <= 0.01 {
                self.toast = None;
                self.toast_spring.snap(0.0);
                self.dirty = true;
            }
        }
        moved |= self.star_prompt_spring.step_tuned(dt, 26.0, 0.96, 0.004, 0.02);
        if self.star_prompt_active
            && self.star_prompt_spring.target <= 0.01
            && self.star_prompt_spring.val < 0.015
        {
            self.star_prompt_active = false;
            self.star_prompt_until = None;
            self.star_prompt_spring.snap(0.0);
            self.dirty = true;
        }
        moved |= self.tab_ind_x.step_tuned(dt, 36.0, 0.92, 0.12, 0.5);
        moved |= self.tab_ind_w.step_tuned(dt, 36.0, 0.92, 0.12, 0.5);
        moved |= self.tab_trans.step_tuned(dt, 38.0, 1.0, 0.004, 0.02);
        if self.expanded && self.active_tab == TabId::Focus {
            moved |= self.focus_wheel_spring.step_tuned(dt, 34.0, 0.90, 0.0015, 0.01);
        } else {
            self.focus_wheel_spring.snap(self.focus.wheel_fraction());
        }
        if self.expanded && self.active_tab == TabId::System {
            for s in &mut self.sys_ring_springs {
                moved |= s.step_tuned(dt, 17.5, 1.0, 0.12, 0.6);
            }
        } else {
            for s in &mut self.sys_ring_springs {
                s.snap(0.0);
            }
        }
        if self.size_morphing
            && !self.w_spring.is_active(0.08, 0.35)
            && !self.h_spring.is_active(0.08, 0.35)
        {
            self.size_morphing = false;
        }

        if moved || self.dirty || (was_morphing && !self.is_morphing()) {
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
        let shell_morphing = self.w_spring.is_active(0.08, 0.35)
            || self.h_spring.is_active(0.08, 0.35)
            || self.exp_spring.is_active(0.003, 0.015)
            || (!self.expanded && self.wing_w_spring.is_active(0.12, 0.45))
            || (self.expanded && self.tab_trans.is_active(0.004, 0.02));
        let mode = self.current_mode();
        let wing_active = self.split_wing_active(mode);
        // Silky Split Island absorb transition: wing glides gently inward into the expanding island!
        let split_vis = if wing_active {
            (1.0 - exp * 2.2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let wing_w = self.wing_w_spring.val.clamp(28.0, 130.0);
        let wing_gap = 6.0 * split_vis - (1.0 - split_vis) * 10.0;
        let pair_w = w + (6.0 + wing_w) * split_vis;
        let raw_nx = (CANVAS_W_DIP - pair_w) * 0.5 + shift;
        let nx = if shell_morphing { raw_nx } else { raw_nx.round() };
        let ny = (self.cfg.effective_top_margin_px() as f32).round();

        let cr_col = self.cfg.corner_style.collapsed_radius(h);
        let cr_exp = self.cfg.corner_style.expanded_radius();
        let radius = cr_col + (cr_exp - cr_col) * exp;
        let is_bezel = self.cfg.corner_style.is_bezel_merged();
        let ear = if is_bezel {
            bezel_ear_radius(h, exp)
        } else {
            0.0
        };

        let split_wing_rect = if split_vis > 0.02 {
            let wx = (nx + w + wing_gap).round();
            Some(Rect::new(wx, ny, wing_w.round(), h))
        } else {
            None
        };

        self.notch_rect = Rect::new(nx, ny, w, h);
        self.split_wing_rect = split_wing_rect;

        self.sync_window_region(nx, ny, w, h, radius, ear, split_wing_rect, shell_morphing);
        self.gpu.update_glass_backdrop(
            self.pal.uses_gpu_glass,
            is_bezel,
            ear,
            nx,
            ny,
            w,
            h,
            radius,
            split_wing_rect.map(|wr| (wr.x, wr.y, wr.w, wr.h, wr.h * 0.5)),
        );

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
        self.gpu.sync_app_icons(
            self.audio.icons_version,
            &self.audio.app_icons,
            &self.audio.app_icon_revs,
        );

        let shelf_items = self.shelf.snapshot_items();
        let toast_val = self.toast_spring.val.clamp(0.0, 1.0);
        let toast_tuple = self
            .toast
            .as_ref()
            .filter(|_| toast_val > 0.005)
            .map(|(s, k, _)| (s.as_str(), *k, toast_val));
        let caret_visible = (self.caret_tick_at.elapsed().as_millis() / 530).is_multiple_of(2);

        let inp = UiFrameInput {
            canvas_w: CANVAS_W_DIP,
            notch_x: nx,
            notch_y: ny,
            notch_w: w,
            notch_h: h,
            radius,
            expand_t: exp,
            split_wing_rect,
            split_vis,
            size_morphing: self.size_morphing,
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
            app_picker_slot: self.app_picker_slot,
            app_picker_apps: &self.installed_apps,
            app_picker_loading: self.installed_apps_loading,
            app_picker_scroll: self.app_picker_scroll,
            app_picker_search_active: self.app_picker_search_active,
            app_picker_search_query: &self.app_picker_search_query,
            note_input_active: self.note_input_active,
            note_input_text: &self.note_input_text,
            caret_visible,
            pinned: self.pinned,
            hover_pos: self.hover_pos,
            pressed_action: self.pressed_action,
            pill_hover_t: self.pill_hover_spring.val.clamp(0.0, 1.0),
            dragging_tab: self.tab_drag.and_then(|td| if td.reordering { Some((td.tab, td.cursor_x)) } else { None }),
            dragging_vol_active: self.dragging_vol.is_some() || self.dragging_vol_dial.is_some(),
            dragging_bright_active: self.dragging_bright.is_some(),
            dragging_seek_active: self.dragging_seek.is_some(),
            dragging_focus_wheel: self.dragging_focus_wheel.is_some(),
            focus_wheel_frac: self.focus_wheel_spring.val.clamp(0.0, 1.0),
            focus_pulse: 0.5 + 0.5 * self.focus_pulse_phase.sin(),
            focus_finish_wave: self.focus_finish_wave_t(),
            focus_selected_day: self.focus_selected_day,
            dragging_app_vol_key: self.dragging_app_vol.as_ref().map(|(k, _)| k.as_str()),
            wave_phase: self.wave_phase,
            cfg: &self.cfg,
            pal: &self.pal,
            media: &self.media_cache,
            lyrics: &self.lyrics_cache,
            controls: &self.controls_cache,
            audio: &self.audio,
            shelf_items: &shelf_items,
            shelf_scroll: self.shelf_scroll,
            focus: &self.focus,
            sport: &self.sport_cache,
            system: &self.system_cache,
            sys_rings: [
                self.sys_ring_springs[0].val,
                self.sys_ring_springs[1].val,
                self.sys_ring_springs[2].val,
                self.sys_ring_springs[3].val,
            ],
            vault: &self.vault,
            clips_scroll: self.clips_scroll,
            notes_scroll: self.notes_scroll,
            toast: toast_tuple,
            update_state: &self.update_state,
            star_prompt_t: self.star_prompt_spring.val.clamp(0.0, 1.0),
        };

        let hits = &mut self.hits;
        self.gpu.draw_frame(shell_morphing, |canvas| {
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
            UiAction::AudioVolumeDial => {
                if let Some(hit) = self
                    .hits
                    .iter()
                    .find(|h| h.action == UiAction::AudioVolumeDial)
                    .copied()
                {
                    let (px, py) = self.hover_pos.unwrap_or((click_x, hit.rect.y + hit.rect.h * 0.5));
                    let cx = hit.rect.x + hit.rect.w * 0.5;
                    let cy = hit.rect.y + hit.rect.h * 0.5;
                    let dist = (px - cx).hypot(py - cy);
                    if dist >= 10.0 {
                        // Direct polar angle click onto 270-deg arc (135 deg -> 405 deg)
                        let mut rel = (py - cy).atan2(px - cx) - 2.356_194_5;
                        if rel < 0.0 {
                            rel += std::f32::consts::TAU;
                        }
                        let frac = if rel <= 4.712_389 {
                            (rel / 4.712_389).clamp(0.0, 1.0)
                        } else if rel < 5.497_787 {
                            1.0
                        } else {
                            0.0
                        };
                        self.audio.set_volume_throttled(frac, true);
                    }
                    self.dragging_vol_dial = Some((px, py, self.audio.volume));
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.dirty = true;
                }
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
            UiAction::ControlsBrightnessSlider => {
                if let Some(hit) = self
                    .hits
                    .iter()
                    .find(|h| h.action == UiAction::ControlsBrightnessSlider)
                    .copied()
                {
                    let track_r = Rect::new(hit.rect.x + 4.0, hit.rect.y, (hit.rect.w - 8.0).max(1.0), hit.rect.h);
                    let frac = ((click_x - track_r.x) / track_r.w).clamp(0.0, 1.0);
                    let pct = (frac * 100.0).round() as u8;
                    self.controls_cache.brightness_pct = pct;
                    self.controls.set_brightness(pct);
                    self.dragging_bright = Some(track_r);
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.dirty = true;
                }
            }
            UiAction::ControlsToggleWifi => {
                self.controls.toggle_wifi();
                self.controls_cache = self.controls.snapshot();
                self.show_toast(if self.controls_cache.wifi_on { "Wi-Fi ON" } else { "Wi-Fi OFF" });
            }
            UiAction::ControlsOpenWifi => {
                self.controls.open_wifi_flyout();
            }
            UiAction::ControlsToggleBluetooth => {
                self.controls.toggle_bluetooth();
                self.controls_cache = self.controls.snapshot();
                self.show_toast(if self.controls_cache.bluetooth_on { "Bluetooth ON" } else { "Bluetooth OFF" });
            }
            UiAction::ControlsOpenBluetooth => {
                self.controls.open_bluetooth_settings();
            }
            UiAction::ControlsToggleNightLight => {
                self.controls.open_night_light();
                self.show_toast("Opening Night Light");
            }
            UiAction::ControlsOpenMixer => {
                self.audio.refresh_sessions();
                self.media_mixer_open = true;
                self.switch_tab(TabId::Media);
                self.dirty = true;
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
                self.audio.app_icons.retain(|k, _| !k.starts_with("shelf:"));
                self.audio.icons_version = self.audio.icons_version.wrapping_add(1);
                self.shelf_scroll = 0;
                self.show_toast("Cleared File Shelf");
            }
            UiAction::ShelfItemRemove(idx) => {
                let removed_key = self
                    .shelf
                    .snapshot_items()
                    .get(idx)
                    .map(|it| format!("shelf:{}", it.path));
                self.shelf.remove_index(idx);
                if let Some(k) = removed_key {
                    self.audio.app_icons.remove(&k);
                    self.audio.icons_version = self.audio.icons_version.wrapping_add(1);
                }
                self.dirty = true;
            }
            UiAction::ShelfItemDrag(idx) => {
                let items = self.shelf.snapshot_items();
                if let Some(it) = items.get(idx) {
                    if ShelfManager::copy_files_to_clipboard(std::slice::from_ref(&it.path)) {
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
            UiAction::FocusSelectTag(idx) => {
                self.focus.set_tag(idx);
                self.dirty = true;
            }
            UiAction::FocusToggleMode => {
                self.focus.toggle_mode();
                self.dirty = true;
            }
            UiAction::FocusSetMode(to_break) => {
                self.focus_finish_wave_at = None;
                self.focus.set_mode(if to_break {
                    FocusMode::Break
                } else {
                    FocusMode::Focus
                });
                self.dirty = true;
            }
            UiAction::FocusTogglePillStyle => {
                self.cfg.focus_pill_liquid_bar = !self.cfg.focus_pill_liquid_bar;
                self.cfg.save();
                self.show_toast(if self.cfg.focus_pill_liquid_bar {
                    "Notch timer: Draining Color Bar"
                } else {
                    "Notch timer: Numeric Countdown"
                });
            }
            UiAction::FocusToggleChime => {
                self.cfg.focus_chime_enabled = !self.cfg.focus_chime_enabled;
                self.cfg.save();
                if self.cfg.focus_chime_enabled {
                    crate::focus::play_completion_chime(false);
                    self.show_toast("Completion chime enabled");
                } else {
                    self.show_toast("Completion chime muted");
                }
            }
            UiAction::FocusExtend(extra) => {
                let added = self.focus.extend_minutes(extra);
                if added > 0 {
                    self.show_toast(format!("Extended +{}m", added));
                } else {
                    self.show_toast("Already at max duration");
                }
            }
            UiAction::FocusCycleGoal => {
                self.cfg.cycle_focus_daily_goal();
                self.cfg.save();
                self.show_toast(format!(
                    "Daily goal: {}",
                    FocusEngine::format_minutes_human(self.cfg.focus_daily_goal_mins)
                ));
            }
            UiAction::FocusClearDaySelection => {
                self.focus_selected_day = None;
                self.dirty = true;
            }
            UiAction::FocusStartBreak => {
                self.focus_finish_wave_at = None;
                self.focus.start_quick_break(5);
                self.dirty = true;
            }
            UiAction::FocusStartFresh => {
                self.focus_finish_wave_at = None;
                self.focus.start_fresh_focus();
                self.dirty = true;
            }
            UiAction::FocusWheelDrag => {}
            UiAction::FocusDayBar(day_idx) => {
                let idx = (day_idx as usize).min(6);
                if self.focus_selected_day == Some(idx) {
                    self.focus_selected_day = None;
                } else {
                    self.focus_selected_day = Some(idx);
                }
                self.dirty = true;
            }
            UiAction::FocusToggle => {
                self.focus_finish_wave_at = None;
                self.focus.toggle();
                self.dirty = true;
            }
            UiAction::FocusReset => {
                self.focus_finish_wave_at = None;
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
                let _ = self
                    .sport_tx
                    .send(SportCmd::PrefetchPresetLogos(self.sport_league_filter));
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
                self.focus_for_typing();
            }
            UiAction::SportClearSearch => {
                self.sport_search_query.clear();
                self.sport_search_dirty_at = None;
                self.caret_tick_at = Instant::now();
                let _ = self.sport_tx.send(SportCmd::ClearSearch);
                self.dirty = true;
            }
            UiAction::SportSetFilter(f) => {
                self.sport_league_filter = f;
                self.sport_search_active = false;
                self.sport_search_query.clear();
                let _ = self.sport_tx.send(SportCmd::ClearSearch);
                let _ = self.sport_tx.send(SportCmd::PrefetchPresetLogos(f));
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
                self.app_picker_slot = Some(slot_idx);
                self.app_picker_scroll = 0;
                self.app_picker_search_query.clear();
                self.app_picker_search_active = false;
                self.start_installed_apps_scan();
                self.dirty = true;
            }
            UiAction::QuickAppSelectInstalled(app_idx) => {
                if let (Some(slot_idx), Some(app)) =
                    (self.app_picker_slot, self.installed_apps.get(app_idx).cloned())
                {
                    self.cfg.normalize_quick_apps();
                    if let Some(slot) = self.cfg.quick_apps.get_mut(slot_idx) {
                        slot.name = app.name.clone();
                        slot.path = app.launch_target.clone();
                        self.cfg.save();
                        if let Some(buf) = self.audio.app_icons.get(&app.icon_key).cloned() {
                            self.audio.set_icon(dock_slot_icon_key(slot_idx), buf);
                        } else if let Some(buf) = extract_quick_app_icon(&app.launch_target) {
                            self.audio.set_icon(dock_slot_icon_key(slot_idx), buf);
                        }
                        self.app_picker_slot = None;
                        self.app_picker_search_active = false;
                        self.app_picker_search_query.clear();
                        self.show_toast(format!("Pinned {} · Right-click to edit", app.name));
                    }
                }
            }
            UiAction::QuickAppBrowseCustom => {
                let slot_idx = self.app_picker_slot.unwrap_or(0);
                self.app_picker_search_active = false;
                self.launch_custom_exe_dialog(slot_idx);
            }
            UiAction::QuickAppClosePicker => {
                self.app_picker_slot = None;
                self.app_picker_search_active = false;
                self.app_picker_search_query.clear();
                self.dirty = true;
            }
            UiAction::QuickAppFocusSearch => {
                self.app_picker_search_active = true;
                self.focus_for_typing();
            }
            UiAction::QuickAppClearSearch => {
                self.app_picker_search_query.clear();
                self.app_picker_scroll = 0;
                self.caret_tick_at = Instant::now();
                self.dirty = true;
            }
            UiAction::QuickAppClear(slot_idx) => {
                self.cfg.normalize_quick_apps();
                if let Some(slot) = self.cfg.quick_apps.get_mut(slot_idx) {
                    *slot = QuickAppSlot::default();
                    self.cfg.save();
                    self.audio.remove_icon(&dock_slot_icon_key(slot_idx));
                    self.app_picker_slot = None;
                    self.app_picker_search_active = false;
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
                    "All Microphones Muted"
                } else {
                    "Microphones Live"
                });
            }
            UiAction::QuickCaffeine => {
                self.system_cache.caffeine_on = !self.system_cache.caffeine_on;
                if let Ok(mut g) = self.system_shared.lock() {
                    g.caffeine_on = self.system_cache.caffeine_on;
                }
                set_caffeine(self.system_cache.caffeine_on);
                self.show_toast(if self.system_cache.caffeine_on {
                    "Caffeine ON — Display stays awake"
                } else {
                    "Caffeine OFF"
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
            UiAction::ClipToTodo(idx) => {
                if self.vault.add_clip_to_notes(idx) {
                    self.show_toast("Added clip to To-Do");
                }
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
            UiAction::NoteFocusInput => {
                self.note_input_active = true;
                self.focus_for_typing();
            }
            UiAction::NoteSubmitInput => {
                let text = self.note_input_text.trim().to_string();
                if !text.is_empty() && self.vault.add_note_text(&text) {
                    self.note_input_text.clear();
                    self.notes_scroll = 0;
                    self.caret_tick_at = Instant::now();
                    self.show_toast("Added task to To-Do");
                }
            }
            UiAction::NoteAddFromClip => {
                if self.vault.add_note_from_clipboard() {
                    self.notes_scroll = 0;
                    self.show_toast("Saved clipboard to To-Do");
                } else {
                    self.show_toast("Copy some text first, then click + Save Clip");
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
                self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
                self.cfg.save();
                self.show_toast(format!("Theme: {}", t.name()));
            }
            UiAction::SetAccent(a) => {
                self.cfg.sync_windows_accent = false;
                self.cfg.accent = a;
                self.pal = ThemePalette::from_config(&self.cfg);
                self.cfg.save();
                self.show_toast(format!("Accent: {}", a.name()));
            }
            UiAction::ToggleSyncWindowsAccent => {
                self.cfg.sync_windows_accent = !self.cfg.sync_windows_accent;
                self.pal = ThemePalette::from_config(&self.cfg);
                self.cfg.save();
                self.show_toast(if self.cfg.sync_windows_accent {
                    "Synced to Windows Accent"
                } else {
                    "Custom Accent Color"
                });
            }
            UiAction::ToggleLyrics => {
                self.cfg.show_lyrics = !self.cfg.show_lyrics;
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::CycleCornerStyle => {
                self.cfg.corner_style = self.cfg.corner_style.next();
                self.cfg.save();
                self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
                self.show_toast(format!("Shape: {}", self.cfg.corner_style.label()));
            }
            UiAction::CycleSplitWingMode => {
                self.cfg.split_wing_mode = self.cfg.split_wing_mode.next();
                self.cfg.save();
                self.show_toast(format!("Split Wing: {}", self.cfg.split_wing_mode.label()));
            }
            UiAction::CycleCardStyle => {
                self.cfg.card_style = self.cfg.card_style.next();
                self.cfg.save();
                self.dirty = true;
            }
            UiAction::CycleScale => {
                self.apply_scale_change(self.cfg.scale.next());
            }
            UiAction::SetScale(sc) => {
                self.apply_scale_change(sc);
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
                self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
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
            UiAction::CheckForUpdates => {
                if self.update_state.is_busy() {
                    self.show_toast("Update already in progress...");
                } else if let UpdateState::ManualAvailable { ref html_url, .. } = self.update_state
                {
                    open_url_in_browser(html_url);
                    self.show_toast("Opened GitHub Releases");
                } else {
                    self.update_state = UpdateState::Checking;
                    spawn_check_and_update(self.update_tx.clone(), self.hwnd.0 as isize);
                    self.show_toast("Checking for updates...");
                }
            }
            UiAction::StarPromptOpenGitHub => {
                self.star_prompt_active = false;
                self.star_prompt_until = None;
                self.star_prompt_spring.snap(0.0);
                self.cfg.star_prompt_starred = true;
                self.cfg.save();
                open_url_in_browser(GITHUB_REPO_URL);
                self.show_toast("Thank you for the support!");
            }
            UiAction::StarPromptDismiss => {
                self.star_prompt_until = Some(Instant::now());
                self.star_prompt_spring.target = 0.0;
                self.usage_active_secs = 0.0;
                let now_unix = current_unix_secs();
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as u64)
                    .unwrap_or(0);
                let seed = now_unix ^ (nanos << 13) ^ (std::process::id() as u64);
                self.cfg.star_prompt_next_at_unix = next_star_prompt_unix(now_unix, seed);
                self.cfg.save();
                self.last_frame = Instant::now();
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
                .is_none_or(|s| s.is_empty());
            let _ = AppendMenuW(menu, MF_STRING, 201, w!("Choose Installed App..."));
            let _ = AppendMenuW(menu, MF_STRING, 204, w!("Browse Custom .exe..."));
            if !is_empty {
                let _ = AppendMenuW(menu, MF_STRING, 202, w!("Clear Slot"));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 203, w!("RustyNotch Menu..."));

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
                204 => self.launch_custom_exe_dialog(slot_idx),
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

            let _ = AppendMenuW(menu, MF_STRING, 100, w!("Open RustyNotch Style Studio"));
            let _ = AppendMenuW(menu, MF_STRING, 105, w!("Customize Idle & Split Pill"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, f_chk(self.cfg.theme == ThemeId::Velvet), 101, w!("Surface: Velvet Glass (Frosted Dark)"));
            let _ = AppendMenuW(menu, f_chk(self.cfg.theme == ThemeId::Oled), 102, w!("Surface: Pure OLED Black"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, f_chk(self.cfg.corner_style.is_split_dual()), 108, w!("Split Island Mode"));
            let _ = AppendMenuW(menu, f_chk(self.cfg.gaming_zero_mode), 110, w!("Gaming Zero-Resource Hide"));
            let _ = AppendMenuW(menu, f_chk(self.pinned), 111, w!("Pin Notch Open"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 112, w!("Check for Updates..."));
            let _ = AppendMenuW(menu, MF_STRING, 113, w!("Star RustyNotch on GitHub"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 199, w!("Quit RustyNotch"));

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
                101 => self.execute_action(UiAction::SetTheme(ThemeId::Velvet), 0.0),
                102 => self.execute_action(UiAction::SetTheme(ThemeId::Oled), 0.0),
                108 => {
                    self.cfg.corner_style = if self.cfg.corner_style.is_split_dual() {
                        CornerStyle::Pill
                    } else {
                        CornerStyle::SplitDual
                    };
                    self.cfg.save();
                    self.last_rgn = (false, 0, 0, 0, 0, 0, 0, 0, 0);
                    self.show_toast(format!("Shape: {}", self.cfg.corner_style.label()));
                }
                110 => self.execute_action(UiAction::ToggleGamingZero, 0.0),
                111 => self.execute_action(UiAction::TogglePin, 0.0),
                112 => self.execute_action(UiAction::CheckForUpdates, 0.0),
                113 => {
                    self.cfg.star_prompt_starred = true;
                    self.cfg.save();
                    open_url_in_browser(GITHUB_REPO_URL);
                    self.show_toast("Thank you for the support!");
                }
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
            // Kernel SetWindowRgn clips hit-testing strictly to the exact visible pill
            // (and SplitDual satellite bubble). Never return HTTRANSPARENT inside the
            // region — Win32 HTTRANSPARENT only passes through to same-thread windows
            // and silently eats clicks meant for other applications underneath.
            return LRESULT(HTCLIENT as isize);
        }

        WM_CAPTURECHANGED => {
            // Prevents stuck slider/tab drag or permanently frozen media sync if Windows revokes mouse capture!
            if app.dragging_vol.take().is_some() || app.dragging_vol_dial.take().is_some() {
                app.audio.set_volume_throttled(app.audio.volume, true);
            }
            if let Some((key, _)) = app.dragging_app_vol.take() {
                if let Some(v) = app.audio.sessions.iter().find(|s| s.key == key).map(|s| s.volume) {
                    app.audio.set_app_volume_throttled(&key, v, true);
                }
            }
            app.dragging_seek = None;
            app.dragging_focus_wheel = None;
            app.pressed_action = None;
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
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if app.note_input_active && app.expanded && app.active_tab == TabId::Notes {
                    app.caret_tick_at = Instant::now();
                    if ch == '\x08' {
                        app.note_input_text.pop();
                        app.dirty = true;
                    } else if ch == '\r' || ch == '\n' {
                        app.execute_action(UiAction::NoteSubmitInput, 0.0);
                    } else if ch == '\x1b' {
                        app.note_input_active = false;
                        app.dirty = true;
                    } else if ch == '\x16' {
                        // Ctrl+V: paste clipboard text cleanly into manual To-Do input!
                        if let Some(clip) = crate::vault::read_clipboard_text() {
                            let one_line: String = clip
                                .lines()
                                .map(str::trim)
                                .filter(|l| !l.is_empty())
                                .collect::<Vec<_>>()
                                .join(" ");
                            for c in one_line.chars() {
                                if app.note_input_text.chars().count() >= 120 {
                                    break;
                                }
                                app.note_input_text.push(c);
                            }
                            app.dirty = true;
                        }
                    } else if !ch.is_control() && app.note_input_text.chars().count() < 120 {
                        app.note_input_text.push(ch);
                        app.dirty = true;
                    }
                    return LRESULT(0);
                }

                if app.app_picker_search_active
                    && app.expanded
                    && app.active_tab == TabId::System
                    && app.app_picker_slot.is_some()
                {
                    app.caret_tick_at = Instant::now();
                    if ch == '\x08' {
                        app.app_picker_search_query.pop();
                        app.app_picker_scroll = 0;
                        app.dirty = true;
                    } else if ch == '\r' || ch == '\n' {
                        let q_low = app.app_picker_search_query.trim().to_ascii_lowercase();
                        if let Some((idx, _)) = app
                            .installed_apps
                            .iter()
                            .enumerate()
                            .find(|(_, a)| q_low.is_empty() || a.name.to_ascii_lowercase().contains(&q_low))
                        {
                            app.execute_action(UiAction::QuickAppSelectInstalled(idx), 0.0);
                        }
                    } else if ch == '\x1b' {
                        app.app_picker_search_active = false;
                        app.dirty = true;
                    } else if !ch.is_control() && app.app_picker_search_query.chars().count() < 36 {
                        app.app_picker_search_query.push(ch);
                        app.app_picker_scroll = 0;
                        app.dirty = true;
                    }
                    return LRESULT(0);
                }

                if app.sport_search_active && app.expanded && app.active_tab == TabId::Sport {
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
                    return LRESULT(0);
                }
            }
        }

        WM_KEYDOWN => {
            if wparam.0 == 0x1B {
                if app.note_input_active {
                    app.note_input_active = false;
                    app.dirty = true;
                    return LRESULT(0);
                } else if app.app_picker_search_active {
                    app.app_picker_search_active = false;
                    app.dirty = true;
                    return LRESULT(0);
                } else if app.app_picker_slot.is_some() {
                    app.app_picker_slot = None;
                    app.dirty = true;
                    return LRESULT(0);
                } else if app.sport_search_active {
                    app.sport_search_active = false;
                    app.dirty = true;
                    return LRESULT(0);
                } else if app.expanded {
                    app.pinned = false;
                    app.set_expanded(false);
                    return LRESULT(0);
                }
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
                    let rects = compute_tab_rects(&app.cfg, app.notch_rect.w, td.tab);
                    let rel_x = px - app.notch_rect.x;
                    let target_idx = rects
                        .iter()
                        .enumerate()
                        .min_by(|(_, (_, x1, w1)), (_, (_, x2, w2))| {
                            let d1 = (rel_x - (*x1 + *w1 * 0.5)).abs();
                            let d2 = (rel_x - (*x2 + *w2 * 0.5)).abs();
                            d1.partial_cmp(&d2).unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .map(|(i, _)| i)
                        .unwrap_or(0);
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

            // 1. Active Master Volume / Brightness Slider Drag
            if let Some(vr) = app.dragging_vol {
                let frac = ((px - vr.x) / vr.w.max(1.0)).clamp(0.0, 1.0);
                app.audio.set_volume_throttled(frac, false);
                app.dirty = true;
                return LRESULT(0);
            }
            if let Some(br) = app.dragging_bright {
                let frac = ((px - br.x) / br.w.max(1.0)).clamp(0.0, 1.0);
                let pct = (frac * 100.0).round() as u8;
                app.controls_cache.brightness_pct = pct;
                app.controls.set_brightness(pct);
                app.dirty = true;
                return LRESULT(0);
            }
            if let Some((sx, sy, start_vol)) = app.dragging_vol_dial {
                // Smooth DAW-grade rotary knob drag (right or up increases, left or down decreases!)
                let delta = ((px - sx) - (py - sy)) / 120.0;
                let frac = (start_vol + delta).clamp(0.0, 1.0);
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
            // 2b. Active Focus Precision Vernier Drag (horizontal Braun caliper scrub!)
            if let Some(vr) = app.dragging_focus_wheel {
                let frac = ((px - vr.x) / vr.w.max(1.0)).clamp(0.0, 1.0);
                app.focus.set_from_wheel_fraction(frac, None);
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

            let over_wing = !app.expanded
                && app
                    .split_wing_rect
                    .is_some_and(|wr| wr.contains(px, py));

            if !app.hovered {
                app.hovered = true;
                app.leave_since = None;
                let scroll_cool = app
                    .vol_scroll_cooldown_until
                    .is_some_and(|u| Instant::now() < u);
                if !app.expanded && !over_wing && !scroll_cool {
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
                app.dirty = true;
            } else if !app.expanded {
                let scroll_cool = app
                    .vol_scroll_cooldown_until
                    .is_some_and(|u| Instant::now() < u);
                if over_wing || scroll_cool {
                    // Hovering the interactive Split Wing or scrolling volume keeps the notch collapsed!
                    app.hover_since = None;
                } else if app.hover_since.is_none() && app.notch_rect.contains(px, py) {
                    app.hover_since = Some(Instant::now());
                    app.set_hover_timer(true);
                }
            }

            // PERF: On 1000Hz gaming mice, ONLY repaint when the hovered interactive target changes
            // (now works for collapsed interactive pills & Split Wing too!).
            let cur_hov = app
                .hits
                .iter()
                .find(|h| h.rect.contains(px, py))
                .map(|h| h.action);
            if cur_hov != app.last_hovered_action {
                app.last_hovered_action = cur_hov;
                app.dirty = true;
            }
            return LRESULT(0);
        }

        WM_MOUSELEAVE => {
            app.hovered = false;
            app.hover_pos = None;
            app.last_hovered_action = None;
            app.pressed_action = None;
            app.hover_since = None;
            app.pending_shelf_drag = None;
            if app.expanded
                && !app.pinned
                && !app.size_morphing
                && !app.size_grace_until.is_some_and(|t| Instant::now() < t)
                && !app.is_text_input_active()
                && app.dragging_vol.is_none()
                && app.dragging_vol_dial.is_none()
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
                    app.hover_since = None;
                    app.pressed_action = Some(hit.action);
                    app.execute_action(hit.action, px);
                } else {
                    app.hover_since = None;
                    app.set_expanded(true);
                }
                return LRESULT(0);
            }

            if let Some(hit) = app.hits.iter().find(|h| h.rect.contains(px, py)).copied() {
                app.pressed_action = Some(hit.action);
                if hit.action != UiAction::SportFocusSearch && hit.action != UiAction::SportClearSearch {
                    app.sport_search_active = false;
                }
                if hit.action != UiAction::QuickAppFocusSearch && hit.action != UiAction::QuickAppClearSearch {
                    app.app_picker_search_active = false;
                }
                if hit.action != UiAction::NoteFocusInput && hit.action != UiAction::NoteSubmitInput {
                    app.note_input_active = false;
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
                        let vr = Rect::new(hit.rect.x + 4.0, hit.rect.y, (hit.rect.w - 8.0).max(1.0), hit.rect.h);
                        app.dragging_focus_wheel = Some(vr);
                        let frac = ((px - vr.x) / vr.w).clamp(0.0, 1.0);
                        app.focus.set_from_wheel_fraction(frac, None);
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
            } else if app.is_text_input_active() {
                app.sport_search_active = false;
                app.app_picker_search_active = false;
                app.note_input_active = false;
                app.dirty = true;
            }
            return LRESULT(0);
        }

        WM_LBUTTONUP => {
            let (px, _py) = dip_from_lparam(lparam, app.dpi);
            if app.pressed_action.take().is_some() {
                app.dirty = true;
            }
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
            if let Some(br) = app.dragging_bright.take() {
                let frac = ((px - br.x) / br.w.max(1.0)).clamp(0.0, 1.0);
                let pct = (frac * 100.0).round() as u8;
                app.controls_cache.brightness_pct = pct;
                app.controls.set_brightness(pct);
                let _ = ReleaseCapture();
                app.dirty = true;
            }
            if app.dragging_vol_dial.take().is_some() {
                app.audio.set_volume_throttled(app.audio.volume, true);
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
            if !app.expanded
                && app
                    .split_wing_rect
                    .is_some_and(|wr| wr.contains(px, py))
            {
                app.execute_action(UiAction::CycleSplitWingMode, px);
                return LRESULT(0);
            }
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
                let cur_id = if app.tab_drag.is_some_and(|td| td.reordering) {
                    IDC_SIZEWE
                } else {
                    let over_interactive = app.hover_pos.is_some_and(|(hx, hy)| {
                        app.hits.iter().any(|h| h.rect.contains(hx, hy))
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
            let over_wing = !app.expanded
                && app
                    .split_wing_rect
                    .zip(app.hover_pos)
                    .is_some_and(|(wr, (hx, hy))| wr.contains(hx, hy));
            if over_wing {
                if app.cfg.split_wing_mode == SplitWingMode::MicAudio {
                    app.audio.adjust_volume(delta * 0.04);
                    app.dirty = true;
                } else if app.last_wing_wheel_at.elapsed() >= Duration::from_millis(180) {
                    app.last_wing_wheel_at = Instant::now();
                    app.cfg.split_wing_mode = if delta > 0.0 {
                        app.cfg.split_wing_mode.prev()
                    } else {
                        app.cfg.split_wing_mode.next()
                    };
                    app.cfg.save();
                    app.show_toast(format!("Split Wing: {}", app.cfg.split_wing_mode.label()));
                }
                return LRESULT(0);
            }

            let vis_mixer = mixer_visible_rows(app.cfg.scale);
            let (s_cols, s_rows) = shelf_grid(app.cfg.scale);
            let vis_shelf = s_cols * s_rows;
            let vis_clips = clips_visible_rows(app.cfg.scale);
            let vis_notes = notes_visible_rows(app.cfg.scale);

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
            } else if app.expanded && app.active_tab == TabId::Media {
                // Allow wheel scrolling individual Quick-App sliders in Spacious Media too!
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
                app.audio.adjust_volume(delta * 0.04);
                app.dirty = true;
            } else if app.expanded
                && app.active_tab == TabId::System
                && app.app_picker_slot.is_some()
            {
                let (cols, rows) = app_picker_grid(app.cfg.scale);
                let cap = cols * rows;
                let q_low = app.app_picker_search_query.trim().to_ascii_lowercase();
                let count = app
                    .installed_apps
                    .iter()
                    .filter(|a| q_low.is_empty() || a.name.to_ascii_lowercase().contains(&q_low))
                    .count();
                if count > cap {
                    let max_sc = count.saturating_sub(cap);
                    if delta < 0.0 {
                        app.app_picker_scroll = (app.app_picker_scroll + cols).min(max_sc);
                    } else {
                        app.app_picker_scroll = app.app_picker_scroll.saturating_sub(cols);
                    }
                    app.dirty = true;
                }
            } else if app.expanded && app.active_tab == TabId::Shelf && app.shelf.count() > vis_shelf {
                let step = s_cols;
                if delta < 0.0 {
                    app.shelf_scroll =
                        (app.shelf_scroll + step).min(app.shelf.count().saturating_sub(vis_shelf));
                } else {
                    app.shelf_scroll = app.shelf_scroll.saturating_sub(step);
                }
                app.dirty = true;
            } else if app.expanded && app.active_tab == TabId::Focus && !app.focus.running {
                app.focus.adjust_minutes(if delta > 0.0 { 1 } else { -1 });
                app.dirty = true;
            } else if app.expanded
                && app.active_tab == TabId::Clipboard
                && app.vault.clips.len() > vis_clips
            {
                if delta < 0.0 {
                    app.clips_scroll =
                        (app.clips_scroll + 1).min(app.vault.clips.len().saturating_sub(vis_clips));
                } else {
                    app.clips_scroll = app.clips_scroll.saturating_sub(1);
                }
                app.dirty = true;
            } else if app.expanded
                && app.active_tab == TabId::Notes
                && app.vault.notes.len() > vis_notes
            {
                if delta < 0.0 {
                    app.notes_scroll =
                        (app.notes_scroll + 1).min(app.vault.notes.len().saturating_sub(vis_notes));
                } else {
                    app.notes_scroll = app.notes_scroll.saturating_sub(1);
                }
                app.dirty = true;
            } else if !app.expanded {
                // Cancel hover-to-expand while scrolling volume on the collapsed pill!
                app.hover_since = None;
                app.vol_scroll_cooldown_until = Some(Instant::now() + Duration::from_millis(700));
                app.audio.adjust_volume(delta * 0.04);
                if app.cfg.volume_osd {
                    app.vol_osd_until = Some(Instant::now() + Duration::from_millis(1350));
                }
                app.dirty = true;
            }
            return LRESULT(0);
        }

        WM_CLIPBOARDUPDATE => {
            if !app.in_gaming_zero_mode && app.cfg.tab_clipboard
                && app.vault.on_clipboard_update()
                    && app.expanded
                    && app.active_tab == TabId::Clipboard
                {
                    app.dirty = true;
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
                        0 => ThemeId::Velvet,
                        1 => ThemeId::Oled,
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
                        let _ = app
                            .sport_tx
                            .send(SportCmd::PrefetchPresetLogos(app.sport_league_filter));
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
                    let next_scale = match lparam.0 {
                        0 => NotchScale::Compact,
                        1 => NotchScale::Standard,
                        _ => NotchScale::Wide,
                    };
                    app.apply_scale_change(next_scale);
                }
                _ => {}
            }
            return LRESULT(0);
        }

        WM_UPDATE_WAKE => {
            app.poll_slow_workers();
            if !app.is_morphing() && !app.is_actively_dragging() {
                app.step_and_render();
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
            app.refresh_display_profile(if new_dpi >= 96.0 { Some(new_dpi) } else { None });
            return LRESULT(0);
        }

        WM_DISPLAYCHANGE => {
            app.refresh_display_profile(None);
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
                    let eq_dt = app.last_eq_tick.elapsed().as_secs_f32();
                    app.last_eq_tick = Instant::now();
                    app.tick_eq(eq_dt);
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
            println!("rustynotch {}", env!("CARGO_PKG_VERSION"));
            true
        }
        "-h" | "--help" => {
            unsafe {
                let _ = windows::Win32::System::Console::AttachConsole(
                    windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
                );
            }
            println!(
                "RustyNotch {} — Pure-Rust Dynamic Island & Desktop Notch for Windows 11\n\
                 License: GPL-3.0-or-later\n\
                 Homepage: https://github.com/HANDOFLORDD/rustynotch\n\n\
                 USAGE:\n    onyx.exe [OPTIONS]\n\n\
                 OPTIONS:\n    -h, --help                 Print help information and exit\n    -V, --version              Print version information and exit\n    --snapshot <DIR> [OPTS]    Render headless 2x HiDPI PNG previews and exit",
                env!("CARGO_PKG_VERSION")
            );
            true
        }
        "--snapshot" => {
            unsafe {
                let _ = windows::Win32::System::Console::AttachConsole(
                    windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
                );
            }
            let rest: Vec<String> = args.collect();
            if let Err(e) = snapshot::run_snapshot_cli(&rest) {
                eprintln!("snapshot error: {e}");
                std::process::exit(1);
            }
            true
        }
        _ => false,
    }
}

/// Acquires the single-instance mutex. When relaunched by the self-updater (`wait_for_old == true`),
/// waits cleanly up to 6 seconds for the previous process to exit and release its mutex.
unsafe fn acquire_single_instance_mutex(wait_for_old: bool) -> Option<HANDLE> {
    let attempts = if wait_for_old { 60 } else { 1 };
    for attempt in 0..attempts {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(100));
        }
        let Ok(h) = CreateMutexW(None, true, w!("Local\\OnyxNotchSingleInstance")) else {
            return None;
        };
        if windows::Win32::Foundation::GetLastError()
            != windows::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            return Some(h);
        }
        let _ = CloseHandle(h);
    }
    None
}

fn main() {
    if handle_cli_flags() {
        return;
    }

    let just_updated_ver = handle_post_update_startup();

    // Zero-RAM panic crash diagnostics so any unexpected panic logs file:line cleanly to crash.log
    std::panic::set_hook(Box::new(|info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(|s| s.as_str()))
            .unwrap_or("panic");
        let thread = std::thread::current();
        let tname = thread.name().unwrap_or("unnamed");
        let line = format!(
            "[{}] thread='{}' at {} -> {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            tname,
            loc,
            payload
        );
        let p = OnyxConfig::data_dir().join("crash.log");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
    }));

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let _mutex = match acquire_single_instance_mutex(just_updated_ver.is_some()) {
            Some(h) => h,
            None => return,
        };

        let _ = OleInitialize(None);

        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("OnyxNotchWindowClass");
        let app_hicon = App::create_rustynotch_icon()
            .unwrap_or_else(|| LoadIconW(None, IDI_APPLICATION).unwrap_or_default());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_hicon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class_name,
            w!("RustyNotch"),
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
        app.add_tray_icon();
        app.sync_fast_timer();

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if let Some(ver) = just_updated_ver {
            app.show_toast(format!("Updated to {ver}!"));
        }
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

#[cfg(test)]
mod tests {
    use super::Spring;

    #[test]
    fn spring_renders_final_settled_frame_and_becomes_inactive() {
        let mut s = Spring::new(560.0);
        s.target = 105.0;
        let mut settled_rendered = false;
        for _ in 0..400 {
            let moved = s.step_tuned(0.016, 30.0, 0.91, 0.08, 0.35);
            if moved && !s.is_active(0.08, 0.35) {
                settled_rendered = true;
                assert_eq!(s.val, 105.0);
                assert_eq!(s.vel, 0.0);
                break;
            }
        }
        assert!(settled_rendered, "final settle step must trigger one last render");
        assert!(!s.step_tuned(0.016, 30.0, 0.91, 0.08, 0.35));
    }
}
