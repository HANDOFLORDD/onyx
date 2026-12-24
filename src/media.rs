use crate::browser_truth::{BrowserTruthInspector, BrowserVerifyResult, YtRecoveryCache};
use crate::icons::{extract_exe_icon, IconBuffer};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, PCWSTR, PWSTR};
use windows::Foundation::{
    AsyncOperationCompletedHandler, EventRegistrationToken, IAsyncOperation, TypedEventHandler,
};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, SessionsChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::Media::MediaPlaybackType;
use windows::Storage::Streams::{Buffer, DataReader, IRandomAccessStreamWithContentType, InputStreamOptions};
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, S_OK, WPARAM};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICBitmapSource,
    IWICImagingFactory, WICBitmapCacheOnDemand, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapInterpolationModeHighQualityCubic,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, AudioSessionStateActive, AudioSessionStateExpired, EDataFlow, ERole,
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, PostMessageW, WM_APPCOMMAND,
};

/// Seconds between Windows FILETIME epoch (1601-01-01) and Unix epoch (1970-01-01).
const WIN_TO_UNIX_EPOCH_SECS: i64 = 11_644_473_600;
/// Retain paused sessions for 6 minutes after last audible/playing activity (stops stale zombies).
const PAUSE_RETENTION_SECS: u64 = 360;
/// Zero-flicker grace window when Brave/YouTube briefly empties title mid-navigation.
const SWITCH_GRACE_MS: u128 = 950;
/// Timeout for any WinRT async SMTC call so a hung app can never freeze media controls.
const ASYNC_TIMEOUT_MS: u64 = 650;
/// Command optimistic lease window to eliminate Play/Pause and Seek rubber-banding.
const CMD_LEASE_MS: u64 = 950;
/// Slightly longer optimistic lease for seeks so YouTube/Brave finishes keyframe buffering cleanly.
const SEEK_LEASE_MS: u64 = 1450;

const APPCOMMAND_MEDIA_NEXTTRACK: usize = 11 << 16;
const APPCOMMAND_MEDIA_PREVIOUSTRACK: usize = 12 << 16;
const APPCOMMAND_MEDIA_PLAY_PAUSE: usize = 14 << 16;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
    SeekFraction(f32),
    CycleSession,
    SelectSession(usize),
    TogglePin,
    ForceRefresh,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub struct SessionSummary {
    pub id: String,
    pub source: String,
    pub source_key: String,
    pub title: String,
    pub is_playing: bool,
    pub is_audible: bool,
    pub is_pinned: bool,
    pub is_fallback: bool,
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct MediaSnapshot {
    pub has_session: bool,
    pub is_playing: bool,
    /// True when WASAPI confirms real non-muted audio output from this media source.
    pub is_audible: bool,
    /// True when the active media app is muted in Windows/Onyx per-app WASAPI mixer.
    pub is_app_muted: bool,
    /// Video vs Music (from SMTC PlaybackType or app/site recognition).
    pub is_video: bool,
    /// True when the user explicitly pinned/cycled to this session.
    pub is_pinned: bool,
    /// True when recognized via WASAPI + HWND fallback (VLC, mpv, non-SMTC iframe, etc.).
    pub is_fallback: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source: String,
    pub source_key: String,
    /// Directly extracted crisp 48x48 premultiplied BGRA app icon (ready even when collapsed).
    pub source_icon: Option<IconBuffer>,
    pub session_id: String,
    pub session_count: usize,
    pub session_index: usize,
    pub sessions: Vec<SessionSummary>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub playback_rate: f64,
    pub can_play_pause: bool,
    pub can_prev: bool,
    pub can_next: bool,
    pub can_seek: bool,
    pub is_live_stream: bool,
    pub timeline_updated_at: Option<Instant>,
    /// Premultiplied 32bpp BGRA hero thumbnail (aspect-preserved, never stale).
    pub art_bgra: Option<IconBuffer>,
    /// Pre-scaled WIC Fant mini thumbnail (48px tall) for razor-sharp compact pill art.
    pub art_mini_bgra: Option<IconBuffer>,
    pub art_aspect: f32,
    pub art_version: u64,
    /// Dominant accent tint extracted from album/video art (r, g, b in 0..1).
    pub art_tint: Option<(f32, f32, f32)>,
}

impl MediaSnapshot {
    pub fn live_position_secs(&self) -> f64 {
        if self.is_live_stream || self.duration_secs <= 0.1 {
            return 0.0;
        }
        let base = self.position_secs;
        if self.is_playing {
            if let Some(t) = self.timeline_updated_at {
                let rate = if self.playback_rate > 0.05 && self.playback_rate <= 4.0 {
                    self.playback_rate
                } else {
                    1.0
                };
                return (base + t.elapsed().as_secs_f64() * rate).clamp(0.0, self.duration_secs);
            }
        }
        base.clamp(0.0, self.duration_secs)
    }

    pub fn progress_fraction(&self) -> f32 {
        if self.is_live_stream || self.duration_secs <= 0.5 {
            return 0.0;
        }
        (self.live_position_secs() / self.duration_secs).clamp(0.0, 1.0) as f32
    }
}

/// Shared lock-free live peak of the currently tracked media app (stored as `f32::to_bits()`).
pub type SharedMediaPeak = Arc<AtomicU32>;

enum WorkerMsg {
    Cmd(MediaCmd),
    SmtcEvent,
}

#[implement(IMMNotificationClient)]
struct MediaAudioDeviceWatcher {
    dirty: Arc<AtomicBool>,
}

impl IMMNotificationClient_Impl for MediaAudioDeviceWatcher_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: windows::Win32::Media::Audio::DEVICE_STATE) -> windows::core::Result<()> {
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        if flow == eRender {
            self.dirty.store(true, Ordering::Release);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct WasapiAppState {
    key: String,
    pretty_name: String,
    exe_path: String,
    pids: Vec<u32>,
    active: bool,
    all_muted: bool,
    any_unmuted: bool,
    peak: f32,
}

struct WasapiTruthOracle {
    enumerator: Option<IMMDeviceEnumerator>,
    _watcher: Option<IMMNotificationClient>,
    device_dirty: Arc<AtomicBool>,
    session_mgr: Option<IAudioSessionManager2>,
    pid_cache: HashMap<u32, (String, String, String)>,
    icon_cache: HashMap<String, Option<IconBuffer>>,
    last_audible_at: HashMap<String, Instant>,
    apps: HashMap<String, WasapiAppState>,
    active_meters: Vec<IAudioMeterInformation>,
    active_meter_key: String,
}

impl WasapiTruthOracle {
    fn new() -> Self {
        let device_dirty = Arc::new(AtomicBool::new(true));
        let mut enumerator = None;
        let mut watcher = None;
        unsafe {
            if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                let w: IMMNotificationClient = MediaAudioDeviceWatcher {
                    dirty: Arc::clone(&device_dirty),
                }
                .into();
                let _ = en.RegisterEndpointNotificationCallback(&w);
                enumerator = Some(en);
                watcher = Some(w);
            }
        }
        let mut me = Self {
            enumerator,
            _watcher: watcher,
            device_dirty,
            session_mgr: None,
            pid_cache: HashMap::new(),
            icon_cache: HashMap::new(),
            last_audible_at: HashMap::new(),
            apps: HashMap::new(),
            active_meters: Vec::new(),
            active_meter_key: String::new(),
        };
        me.rebind();
        me
    }

    fn rebind(&mut self) {
        self.session_mgr = None;
        self.active_meters.clear();
        self.active_meter_key.clear();
        let Some(ref en) = self.enumerator else { return };
        unsafe {
            if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                self.session_mgr = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok();
            }
        }
    }

    fn resolve_pid(&mut self, pid: u32) -> (String, String, String) {
        if let Some(hit) = self.pid_cache.get(&pid) {
            return hit.clone();
        }
        let mut exe_path = String::new();
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut buf = [0u16; 520];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut len).is_ok()
                    && len > 0
                {
                    exe_path = String::from_utf16_lossy(&buf[..len as usize]);
                }
                let _ = CloseHandle(h);
            }
        }
        let stem = Path::new(&exe_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let (key, pretty) = canonicalize_exe_stem(&stem);
        let entry = (key, pretty, exe_path);
        if self.pid_cache.len() > 256 {
            self.pid_cache.clear();
        }
        self.pid_cache.insert(pid, entry.clone());
        entry
    }

    fn get_icon(&mut self, key: &str, exe_path: &str) -> Option<IconBuffer> {
        if let Some(cached) = self.icon_cache.get(key) {
            return cached.clone();
        }
        if exe_path.is_empty() {
            return None;
        }
        if self.icon_cache.len() > 40 {
            self.icon_cache.clear();
        }
        let icon = extract_exe_icon(exe_path, 0);
        self.icon_cache.insert(key.to_string(), icon.clone());
        icon
    }

    fn scan(&mut self, tracked_key: &str) {
        if self.device_dirty.swap(false, Ordering::AcqRel) || self.session_mgr.is_none() {
            self.rebind();
        }
        let Some(mgr) = self.session_mgr.clone() else {
            self.apps.clear();
            self.active_meters.clear();
            return;
        };

        let now = Instant::now();
        let mut next_apps: HashMap<String, WasapiAppState> = HashMap::new();
        let mut next_meters: Vec<IAudioMeterInformation> = Vec::new();
        let mut seen_pids: HashSet<u32> = HashSet::new();

        unsafe {
            let Ok(sen) = mgr.GetSessionEnumerator() else {
                self.rebind();
                return;
            };
            let count = sen.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctl) = sen.GetSession(i) else { continue };
                let state = ctl.GetState().unwrap_or(AudioSessionStateExpired);
                if state == AudioSessionStateExpired {
                    continue;
                }
                let Ok(c2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                if c2.IsSystemSoundsSession() == S_OK {
                    continue;
                }
                let pid = c2.GetProcessId().unwrap_or(0);
                if pid == 0 {
                    continue;
                }
                seen_pids.insert(pid);

                let (key, pretty, exe_path) = self.resolve_pid(pid);
                if key.is_empty() {
                    continue;
                }
                let is_active = state == AudioSessionStateActive;
                let muted = ctl
                    .cast::<ISimpleAudioVolume>()
                    .ok()
                    .and_then(|sv| sv.GetMute().ok())
                    .map(|b| b.as_bool())
                    .unwrap_or(false);
                let meter_opt = ctl.cast::<IAudioMeterInformation>().ok();
                let raw_peak = meter_opt
                    .as_ref()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0);
                let eff_peak = if muted { 0.0 } else { raw_peak };

                if key == tracked_key && is_active {
                    if let Some(m) = meter_opt {
                        next_meters.push(m);
                    }
                }

                let entry = next_apps.entry(key.clone()).or_insert_with(|| WasapiAppState {
                    key: key.clone(),
                    pretty_name: pretty,
                    exe_path: exe_path.clone(),
                    pids: Vec::new(),
                    active: false,
                    all_muted: true,
                    any_unmuted: false,
                    peak: 0.0,
                });
                if !entry.pids.contains(&pid) {
                    entry.pids.push(pid);
                }
                if entry.exe_path.is_empty() && !exe_path.is_empty() {
                    entry.exe_path = exe_path;
                }
                if is_active {
                    entry.active = true;
                }
                if muted {
                    // stays muted unless another session of same app is unmuted & active
                } else {
                    entry.all_muted = false;
                    if is_active {
                        entry.any_unmuted = true;
                    }
                }
                if eff_peak > entry.peak {
                    entry.peak = eff_peak;
                }
            }
        }

        // Prune dead PIDs from cache so PID reuse never mislabels a new process
        self.pid_cache.retain(|pid, _| seen_pids.contains(pid));

        for (k, st) in &next_apps {
            if st.active && !st.all_muted && st.peak > 0.004 {
                self.last_audible_at.insert(k.clone(), now);
            }
        }
        // Evict stale audibility records older than PAUSE_RETENTION_SECS
        self.last_audible_at
            .retain(|_, t| now.duration_since(*t).as_secs() < PAUSE_RETENTION_SECS * 2);

        self.apps = next_apps;
        self.active_meters = next_meters;
        self.active_meter_key = tracked_key.to_string();
    }

    fn fast_sample_tracked_peak(&self) -> f32 {
        if let Some(st) = self.apps.get(&self.active_meter_key) {
            if st.all_muted {
                return 0.0;
            }
        }
        let mut max_p = 0.0_f32;
        for m in &self.active_meters {
            unsafe {
                if let Ok(p) = m.GetPeakValue() {
                    if p > max_p {
                        max_p = p;
                    }
                }
            }
        }
        max_p.clamp(0.0, 1.0)
    }

    fn is_recently_audible(&self, key: &str, within_ms: u128) -> bool {
        if let Some(st) = self.apps.get(key) {
            if st.all_muted {
                return false;
            }
            if st.active && st.peak > 0.004 {
                return true;
            }
        }
        self.last_audible_at
            .get(key)
            .map(|t| t.elapsed().as_millis() <= within_ms)
            .unwrap_or(false)
    }

    fn is_app_muted(&self, key: &str) -> bool {
        self.apps
            .get(key)
            .map(|st| st.active && st.all_muted)
            .unwrap_or(false)
    }

    fn has_live_process(&self, key: &str) -> bool {
        self.apps.contains_key(key)
    }

    fn last_audible_age_secs(&self, key: &str) -> Option<u64> {
        self.last_audible_at.get(key).map(|t| t.elapsed().as_secs())
    }
}

/// Non-blocking WinRT IAsyncOperation wait with strict deadline so hung COM providers never deadlock Onyx.
fn await_winrt_timeout<T: windows::core::RuntimeType + 'static>(
    op: IAsyncOperation<T>,
    timeout: Duration,
) -> Option<T> {
    let (tx, rx) = mpsc::sync_channel::<()>(1);
    let handler = AsyncOperationCompletedHandler::<T>::new(move |_, _| {
        let _ = tx.try_send(());
        Ok(())
    });
    if op.SetCompleted(&handler).is_err() {
        return None;
    }
    if rx.recv_timeout(timeout).is_ok() {
        op.GetResults().ok()
    } else {
        let _ = op.Cancel();
        None
    }
}

struct SubscribedSmtcSession {
    session: GlobalSystemMediaTransportControlsSession,
    tok_media: EventRegistrationToken,
    tok_playback: EventRegistrationToken,
    tok_timeline: EventRegistrationToken,
}

impl SubscribedSmtcSession {
    fn unsubscribe(self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tok_media);
        let _ = self.session.RemovePlaybackInfoChanged(self.tok_playback);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tok_timeline);
    }
}

struct TimelineAnchor {
    track_key: String,
    raw_pos: f64,
    raw_end: f64,
    raw_updated_ticks: i64,
    anchor_pos: f64,
    anchor_at: Instant,
    end_grew_count: u8,
    detected_dvr_live: bool,
}

struct CommandLease {
    session_id: String,
    track_key: String,
    expected_playing: Option<bool>,
    expected_pos: Option<f64>,
    expires_at: Instant,
}

enum SessionBackend {
    Smtc(GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionMediaProperties),
    FallbackHwnd(HWND),
}

struct MediaCandidate {
    session_id: String,
    track_key: String,
    source_key: String,
    source_display: String,
    title: String,
    artist: String,
    album: String,
    is_playing: bool,
    is_audible: bool,
    is_app_muted: bool,
    is_video: bool,
    is_fallback: bool,
    is_foreground: bool,
    is_dedicated_player: bool,
    is_live_stream: bool,
    start_ticks: i64,
    dur_ticks: i64,
    position_secs: f64,
    duration_secs: f64,
    playback_rate: f64,
    can_play_pause: bool,
    can_prev: bool,
    can_next: bool,
    can_seek: bool,
    timeline_updated_at: Option<Instant>,
    last_active_ms: u64,
    smtc_art_blocked: bool,
    override_thumb_bytes: Option<Vec<u8>>,
    backend: SessionBackend,
}

pub fn spawn_media_worker(
    shared: Arc<Mutex<MediaSnapshot>>,
    active_app_peak: SharedMediaPeak,
    paused_for_gaming: Arc<AtomicBool>,
) -> mpsc::Sender<MediaCmd> {
    let (cmd_tx, cmd_rx) = mpsc::channel::<MediaCmd>();
    let (wake_tx, wake_rx) = mpsc::channel::<WorkerMsg>();

    // Forward external MediaCmds onto the unified wake channel so commands wake the worker in <1ms!
    let wake_cmd_tx = wake_tx.clone();
    thread::spawn(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            if wake_cmd_tx.send(WorkerMsg::Cmd(cmd)).is_err() {
                break;
            }
        }
    });

    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        let mut wic: Option<IWICImagingFactory> = None;
        let mut oracle = WasapiTruthOracle::new();
        let mut browser_truth = BrowserTruthInspector::new();
        let yt_recovery = YtRecoveryCache::new();

        let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
        let mut subs: HashMap<usize, SubscribedSmtcSession> = HashMap::new();

        let boot = Instant::now();
        let mut pinned_session_id: Option<String> = None;
        let mut last_seen_playing: HashMap<String, u64> = HashMap::new();
        let mut anchors: HashMap<String, TimelineAnchor> = HashMap::new();
        let mut live_tracks: HashSet<String> = HashSet::new();
        let mut lease: Option<CommandLease> = None;

        // Zero-stale thumbnail state
        let mut last_art_track_key = String::new();
        let mut prev_track_art_sig: Option<(usize, u64)> = None;
        let mut cur_track_art_sig: Option<(usize, u64)> = None;
        let mut art_ver: u64 = 0;
        let mut cached_art: Option<IconBuffer> = None;
        let mut cached_mini: Option<IconBuffer> = None;
        let mut cached_aspect: f32 = 1.0;
        let mut cached_tint: Option<(f32, f32, f32)> = None;
        let mut art_retry_count: u8 = 0;
        let mut next_art_retry: Option<Instant> = None;

        let mut last_valid_snap: Option<MediaSnapshot> = None;
        let mut last_valid_at: Option<Instant> = None;
        let mut tracked_source_key = String::new();
        let mut first_scan = true;
        let mut last_full_scan = Instant::now();
        let mut last_peak_tick = Instant::now();
        let mut has_any_session = false;
        let mut is_any_playing = false;

        loop {
            // Gaming Zero-Footprint Mode: drop WIC factory, drain wakes, zero COM traffic!
            if paused_for_gaming.load(Ordering::Acquire) {
                wic = None;
                active_app_peak.store(0.0_f32.to_bits(), Ordering::Release);
                while wake_rx.try_recv().is_ok() {}
                thread::sleep(Duration::from_millis(750));
                continue;
            }

            // Adaptive event-driven sleep:
            // - While playing: wake every 70ms for ultra-cheap cached peak meter (no SMTC poll!), full reconcile every 1.4s or instantly on SMTC event / user command
            // - While paused: wake on SMTC event / command, reconcile every 2.0s
            // - While empty: wake on SMTC event / command, light WASAPI fallback check every 1.4s
            let wait_ms = if is_any_playing {
                70
            } else if has_any_session {
                500
            } else {
                1200
            };

            let mut pending_cmds: Vec<MediaCmd> = Vec::new();
            let mut smtc_event_fired = false;

            match wake_rx.recv_timeout(Duration::from_millis(wait_ms)) {
                Ok(WorkerMsg::Cmd(c)) => pending_cmds.push(c),
                Ok(WorkerMsg::SmtcEvent) => smtc_event_fired = true,
                Err(_) => {}
            }
            while let Ok(m) = wake_rx.try_recv() {
                match m {
                    WorkerMsg::Cmd(c) => pending_cmds.push(c),
                    WorkerMsg::SmtcEvent => smtc_event_fired = true,
                }
            }

            // Ultra-cheap peak meter update during active playback without touching SMTC!
            if is_any_playing && last_peak_tick.elapsed() >= Duration::from_millis(60) {
                let p = oracle.fast_sample_tracked_peak();
                active_app_peak.store(p.to_bits(), Ordering::Release);
                last_peak_tick = Instant::now();
            }

            let art_retry_due = next_art_retry.map(|t| Instant::now() >= t).unwrap_or(false);
            let reconcile_interval = if is_any_playing {
                Duration::from_millis(1200)
            } else if has_any_session {
                Duration::from_millis(2000)
            } else {
                Duration::from_millis(1400)
            };
            let need_full_scan = first_scan
                || !pending_cmds.is_empty()
                || smtc_event_fired
                || art_retry_due
                || last_full_scan.elapsed() >= reconcile_interval;

            if !need_full_scan {
                continue;
            }
            first_scan = false;
            last_full_scan = Instant::now();

            // Acquire SMTC manager & register native event handlers once
            if manager.is_none() {
                if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
                    if let Some(mgr) = await_winrt_timeout(op, Duration::from_millis(1200)) {
                        let tx1 = wake_tx.clone();
                        let h1 = TypedEventHandler::<
                            GlobalSystemMediaTransportControlsSessionManager,
                            SessionsChangedEventArgs,
                        >::new(move |_, _| {
                            let _ = tx1.send(WorkerMsg::SmtcEvent);
                            Ok(())
                        });
                        let _ = mgr.SessionsChanged(&h1);

                        let tx2 = wake_tx.clone();
                        let h2 = TypedEventHandler::<
                            GlobalSystemMediaTransportControlsSessionManager,
                            CurrentSessionChangedEventArgs,
                        >::new(move |_, _| {
                            let _ = tx2.send(WorkerMsg::SmtcEvent);
                            Ok(())
                        });
                        let _ = mgr.CurrentSessionChanged(&h2);

                        manager = Some(mgr);
                    }
                }
            }

            // 1. Refresh WASAPI Audio Truth Oracle
            oracle.scan(&tracked_source_key);

            // Detect foreground process for intelligent multi-audio tie-breaking
            let fg_pid = foreground_window_pid();
            let fg_key = if fg_pid != 0 {
                oracle.resolve_pid(fg_pid).0
            } else {
                String::new()
            };

            let now = Instant::now();
            let now_ms = boot.elapsed().as_millis() as u64;
            let now_win_ticks = utc_now_win_ticks();

            // 2. Collect SMTC sessions + subscribe to per-session events
            let mut candidates: Vec<MediaCandidate> = Vec::new();
            let mut smtc_covered_keys: HashSet<String> = HashSet::new();
            let mut active_raw_ptrs: HashSet<usize> = HashSet::new();

            if let Some(ref mgr) = manager {
                if let Ok(sessions) = mgr.GetSessions() {
                    let count = sessions.Size().unwrap_or(0);
                    let mut aumid_ordinal: HashMap<String, usize> = HashMap::new();

                    for i in 0..count {
                        let Ok(sess) = sessions.GetAt(i) else { continue };
                        let raw_ptr = sess.as_raw() as usize;
                        active_raw_ptrs.insert(raw_ptr);

                        // Register WinRT per-session events once per session instance
                        if !subs.contains_key(&raw_ptr) {
                            let tx_m = wake_tx.clone();
                            let hm = TypedEventHandler::<
                                GlobalSystemMediaTransportControlsSession,
                                MediaPropertiesChangedEventArgs,
                            >::new(move |_, _| {
                                let _ = tx_m.send(WorkerMsg::SmtcEvent);
                                Ok(())
                            });
                            let tx_p = wake_tx.clone();
                            let hp = TypedEventHandler::<
                                GlobalSystemMediaTransportControlsSession,
                                PlaybackInfoChangedEventArgs,
                            >::new(move |_, _| {
                                let _ = tx_p.send(WorkerMsg::SmtcEvent);
                                Ok(())
                            });
                            let tx_t = wake_tx.clone();
                            let ht = TypedEventHandler::<
                                GlobalSystemMediaTransportControlsSession,
                                TimelinePropertiesChangedEventArgs,
                            >::new(move |_, _| {
                                let _ = tx_t.send(WorkerMsg::SmtcEvent);
                                Ok(())
                            });
                            if let (Ok(tm), Ok(tp), Ok(tt)) = (
                                sess.MediaPropertiesChanged(&hm),
                                sess.PlaybackInfoChanged(&hp),
                                sess.TimelinePropertiesChanged(&ht),
                            ) {
                                subs.insert(
                                    raw_ptr,
                                    SubscribedSmtcSession {
                                        session: sess.clone(),
                                        tok_media: tm,
                                        tok_playback: tp,
                                        tok_timeline: tt,
                                    },
                                );
                            }
                        }

                        let source_raw = sess
                            .SourceAppUserModelId()
                            .map(|h| h.to_string_lossy())
                            .unwrap_or_default();
                        let ord = aumid_ordinal.entry(source_raw.clone()).or_insert(0);
                        let slot = *ord;
                        *ord += 1;

                        // Stable session_id (NEVER embeds title so track changes preserve pin!)
                        let session_id = format!("smtc:{}#{}", source_raw, slot);

                        let Ok(pb) = sess.GetPlaybackInfo() else { continue };
                        let status = pb
                            .PlaybackStatus()
                            .unwrap_or(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed);
                        if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed
                            || status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped
                        {
                            continue;
                        }
                        let is_playing =
                            status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                        let is_changing =
                            status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing;

                        let playback_rate = pb
                            .PlaybackRate()
                            .ok()
                            .and_then(|r| r.Value().ok())
                            .map(|v| v.clamp(0.25, 4.0))
                            .unwrap_or(1.0);

                        let pb_type = pb.PlaybackType().ok().and_then(|r| r.Value().ok());

                        let (can_play_pause, can_prev, can_next, ctrl_seek) = pb
                            .Controls()
                            .ok()
                            .map(|c| {
                                let pp = c.IsPlayPauseToggleEnabled().unwrap_or(false)
                                    || c.IsPlayEnabled().unwrap_or(false)
                                    || c.IsPauseEnabled().unwrap_or(false);
                                (
                                    pp,
                                    c.IsPreviousEnabled().unwrap_or(false),
                                    c.IsNextEnabled().unwrap_or(false),
                                    c.IsPlaybackPositionEnabled().unwrap_or(false),
                                )
                            })
                            .unwrap_or((true, false, false, false));

                        // Non-blocking SMTC media properties fetch with 650ms timeout!
                        let Some(props) = sess
                            .TryGetMediaPropertiesAsync()
                            .ok()
                            .and_then(|op| await_winrt_timeout(op, Duration::from_millis(ASYNC_TIMEOUT_MS)))
                        else {
                            continue;
                        };

                        let (source_key, base_source_name, is_browser, is_dedicated) =
                            classify_smtc_source(&source_raw, &oracle);

                        let mut raw_title = sanitize_media_text(
                            &props.Title().map(|h| h.to_string_lossy()).unwrap_or_default(),
                        );
                        let mut raw_artist = sanitize_media_text(
                            &props.Artist().map(|h| h.to_string_lossy()).unwrap_or_default(),
                        );
                        let raw_album = sanitize_media_text(
                            &props.AlbumTitle().map(|h| h.to_string_lossy()).unwrap_or_default(),
                        );
                        let raw_subtitle = sanitize_media_text(
                            &props.Subtitle().map(|h| h.to_string_lossy()).unwrap_or_default(),
                        );

                        // If SMTC emitted an empty/generic video title (e.g., iframe player in Brave),
                        // enrich from the live window title of that process!
                        if is_generic_or_empty_title(&raw_title) && oracle.is_recently_audible(&source_key, 4000) {
                            if let Some(st) = oracle.apps.get(&source_key) {
                                if let Some((wt, wa, _site, _vid)) = find_best_window_media_title(&st.pids, &source_key) {
                                    raw_title = wt;
                                    if raw_artist.is_empty() {
                                        raw_artist = wa;
                                    }
                                }
                            }
                        }

                        if raw_title.is_empty() {
                            continue;
                        }

                        let (mut clean_title, mut clean_artist, mut site_hint, title_is_video) = clean_media_metadata(
                            &raw_title,
                            &raw_artist,
                            &raw_album,
                            &raw_subtitle,
                            &base_source_name,
                            is_browser,
                        );
                        let mut raw_album = raw_album;

                        let mut source_display = if let Some(ref site) = site_hint {
                            if is_browser {
                                format!("{} · {}", site, base_source_name)
                            } else {
                                base_source_name.clone()
                            }
                        } else {
                            base_source_name.clone()
                        };

                        let mut is_video = match pb_type {
                            Some(t) if t == MediaPlaybackType::Video => true,
                            Some(t) if t == MediaPlaybackType::Music => false,
                            _ => title_is_video || is_video_app(&source_key),
                        };

                        // Cross-reference WASAPI audio truth!
                        let is_app_muted = oracle.is_app_muted(&source_key);
                        let mut is_playing = is_playing;
                        let mut is_audible = is_playing && !is_app_muted && oracle.is_recently_audible(&source_key, 2800);
                        let process_alive = oracle.has_live_process(&source_key);

                        if is_playing && (!is_app_muted || !process_alive) {
                            last_seen_playing.insert(session_id.clone(), now_ms);
                        }
                        let last_active_ms = last_seen_playing.get(&session_id).copied().unwrap_or(0);
                        let recently_played =
                            last_active_ms > 0 && now_ms.saturating_sub(last_active_ms) < PAUSE_RETENTION_SECS * 1000;
                        let recently_audible = oracle
                            .last_audible_age_secs(&source_key)
                            .map(|s| s < PAUSE_RETENTION_SECS)
                            .unwrap_or(false);

                        // Evict stale zombie SMTC sessions! (Do NOT let Windows sticky GetCurrentSession pin dead tabs forever!)
                        let is_pinned = pinned_session_id.as_deref() == Some(session_id.as_str());
                        if !is_playing && !is_changing && !is_pinned {
                            if !recently_played && !recently_audible {
                                // Still allow if process is live and session was active within retention
                                continue;
                            }
                            if !process_alive && !recently_played {
                                continue;
                            }
                        }

                        // Timeline parsing + PlaybackRate + anti-backward-stutter anchor + Live/DVR detection
                        let mut track_key = format!("{}|{}", session_id, clean_title);
                        let (
                            start_ticks,
                            mut dur_ticks,
                            mut pos_secs,
                            mut dur_secs,
                            mut can_seek,
                            mut is_live_stream,
                            mut tl_updated_at,
                        ) = extract_timeline(
                            &sess,
                            &session_id,
                            &track_key,
                            is_playing,
                            is_audible,
                            playback_rate,
                            ctrl_seek,
                            site_hint.as_deref(),
                            now,
                            now_win_ticks,
                            &mut anchors,
                            &mut live_tracks,
                        );

                        // Browser Truth Verifier: defeat Chromium/YouTube inline hover-preview & multi-tab SMTC poisoning!
                        let mut smtc_art_blocked = false;
                        let mut override_thumb_bytes: Option<Vec<u8>> = None;
                        if is_browser {
                            if let Some((b_hwnd, b_win_title)) =
                                find_browser_main_window(&mut oracle, &source_key)
                            {
                                if let BrowserVerifyResult::Override(truth) = browser_truth.verify_smtc(
                                    &source_key,
                                    b_hwnd,
                                    &b_win_title,
                                    &clean_title,
                                    is_live_stream,
                                    dur_secs,
                                    is_audible,
                                ) {
                                    clean_title = truth.clean_title;
                                    site_hint = truth.site;
                                    source_display = if let Some(ref site) = site_hint {
                                        format!("{} · {}", site, base_source_name)
                                    } else {
                                        base_source_name.clone()
                                    };
                                    is_video = truth.is_video || is_video;
                                    clean_artist.clear();
                                    raw_album.clear();
                                    // Never leak poisoned hover-preview LIVE badge or wrong video's timeline!
                                    is_live_stream = false;
                                    dur_ticks = 0;
                                    pos_secs = 0.0;
                                    dur_secs = 0.0;
                                    can_seek = false;
                                    tl_updated_at = None;
                                    smtc_art_blocked = true;
                                    track_key = format!("{}|{}", session_id, clean_title);
                                    // Keep Play/Pause state truthful to actual tab audio instead of frozen preview!
                                    is_playing = truth.audio_playing || is_audible;
                                    is_audible = is_playing && !is_app_muted;

                                    if let Some(ref vid) = truth.video_id {
                                        let wake_cb = wake_tx.clone();
                                        if let Some(rec) = yt_recovery.get_or_spawn(vid, move || {
                                            let _ = wake_cb.send(WorkerMsg::SmtcEvent);
                                        }) {
                                            if !rec.author.is_empty() {
                                                clean_artist = rec.author;
                                            }
                                            override_thumb_bytes = rec.thumb_bytes;
                                        }
                                    }
                                }
                            }
                        }

                        smtc_covered_keys.insert(source_key.clone());

                        candidates.push(MediaCandidate {
                            session_id,
                            track_key,
                            source_key: source_key.clone(),
                            source_display,
                            title: clean_title,
                            artist: clean_artist,
                            album: raw_album,
                            is_playing,
                            is_audible,
                            is_app_muted,
                            is_video,
                            is_fallback: false,
                            is_foreground: !fg_key.is_empty() && fg_key == source_key,
                            is_dedicated_player: is_dedicated,
                            is_live_stream,
                            start_ticks,
                            dur_ticks,
                            position_secs: pos_secs,
                            duration_secs: dur_secs,
                            playback_rate,
                            can_play_pause,
                            can_prev,
                            can_next,
                            can_seek,
                            timeline_updated_at: tl_updated_at,
                            last_active_ms,
                            smtc_art_blocked,
                            override_thumb_bytes,
                            backend: SessionBackend::Smtc(sess, props),
                        });
                    }
                }
            }

            // Unsubscribe closed SMTC sessions cleanly
            let stale_ptrs: Vec<usize> = subs
                .keys()
                .copied()
                .filter(|k| !active_raw_ptrs.contains(k))
                .collect();
            for ptr in stale_ptrs {
                if let Some(s) = subs.remove(&ptr) {
                    s.unsubscribe();
                }
            }

            // 3. Layer 3: WASAPI + HWND Fallback Recognizer for Non-SMTC Players (VLC, mpv, PotPlayer, MPC-HC, iframe videos!)
            let wasapi_snapshot: Vec<WasapiAppState> = oracle.apps.values().cloned().collect();
            for app in wasapi_snapshot {
                if smtc_covered_keys.contains(&app.key) {
                    continue;
                }
                if !is_fallback_eligible_app(&app.key) {
                    continue;
                }
                let audible_now = app.active && !app.all_muted && oracle.is_recently_audible(&app.key, 4500);
                let sid = format!("wasapi:{}", app.key);
                let is_pinned = pinned_session_id.as_deref() == Some(sid.as_str());
                if !audible_now && !is_pinned {
                    continue;
                }
                let Some((hwnd, wt, wa, site_hint, is_vid)) =
                    find_best_window_with_hwnd(&app.pids, &app.key)
                else {
                    continue;
                };

                if audible_now {
                    last_seen_playing.insert(sid.clone(), now_ms);
                }
                let last_active_ms = last_seen_playing.get(&sid).copied().unwrap_or(now_ms);
                let source_display = if let Some(site) = site_hint {
                    if is_browser_key(&app.key) {
                        format!("{} · {}", site, app.pretty_name)
                    } else {
                        app.pretty_name.clone()
                    }
                } else {
                    app.pretty_name.clone()
                };

                candidates.push(MediaCandidate {
                    session_id: sid.clone(),
                    track_key: format!("{}|{}", sid, wt),
                    source_key: app.key.clone(),
                    source_display,
                    title: wt,
                    artist: wa,
                    album: String::new(),
                    is_playing: audible_now,
                    is_audible: audible_now,
                    is_app_muted: app.all_muted,
                    is_video: is_vid || is_video_app(&app.key),
                    is_fallback: true,
                    is_foreground: !fg_key.is_empty() && fg_key == app.key,
                    is_dedicated_player: is_dedicated_media_app(&app.key),
                    is_live_stream: false,
                    start_ticks: 0,
                    dur_ticks: 0,
                    position_secs: 0.0,
                    duration_secs: 0.0,
                    playback_rate: 1.0,
                    can_play_pause: true,
                    can_prev: true,
                    can_next: true,
                    can_seek: false,
                    timeline_updated_at: None,
                    last_active_ms,
                    smtc_art_blocked: false,
                    override_thumb_bytes: None,
                    backend: SessionBackend::FallbackHwnd(hwnd),
                });
            }

            // Clear pin only if the pinned session completely vanished
            if let Some(ref pin_id) = pinned_session_id {
                if !candidates.iter().any(|c| &c.session_id == pin_id) {
                    pinned_session_id = None;
                }
            }

            // 4. Deterministic Smart Priority Sorting
            // Order:
            //   1) User explicitly pinned session (ALWAYS respected — CycleSession never snaps back!)
            //   2) Truly AUDIBLE via WASAPI (Playing + !muted + real peak -> muted autoplay tabs NEVER hijack!)
            //   3) Dedicated player vs foreground tie-breaker when 2 sources are both audible
            //   4) SMTC Playing (not app-muted)
            //   5) SMTC Playing (muted)
            //   6) Most recently active paused session
            candidates.sort_by(|a, b| {
                let a_pin = pinned_session_id.as_deref() == Some(a.session_id.as_str());
                let b_pin = pinned_session_id.as_deref() == Some(b.session_id.as_str());
                let score = |c: &MediaCandidate, pinned: bool| -> u8 {
                    if pinned {
                        6
                    } else if c.is_audible {
                        5
                    } else if c.is_playing && !c.is_app_muted {
                        4
                    } else if c.is_playing {
                        3
                    } else if !c.is_fallback {
                        2
                    } else {
                        1
                    }
                };
                score(b, b_pin)
                    .cmp(&score(a, a_pin))
                    .then_with(|| b.is_foreground.cmp(&a.is_foreground))
                    .then_with(|| b.is_dedicated_player.cmp(&a.is_dedicated_player))
                    .then_with(|| b.last_active_ms.cmp(&a.last_active_ms))
                    .then_with(|| a.session_id.cmp(&b.session_id))
            });

            // 5. Execute Queued User Commands Immediately Against Selected Session
            let mut active_idx: usize = 0;
            for cmd in pending_cmds.drain(..) {
                match cmd {
                    MediaCmd::CycleSession => {
                        if candidates.len() > 1 {
                            let next_idx = (active_idx + 1) % candidates.len();
                            pinned_session_id = Some(candidates[next_idx].session_id.clone());
                            // Move newly pinned session to index 0 right away for instant response!
                            let chosen = candidates.remove(next_idx);
                            candidates.insert(0, chosen);
                            active_idx = 0;
                            lease = None;
                        }
                    }
                    MediaCmd::SelectSession(idx) => {
                        if idx < candidates.len() {
                            pinned_session_id = Some(candidates[idx].session_id.clone());
                            if idx != 0 {
                                let chosen = candidates.remove(idx);
                                candidates.insert(0, chosen);
                            }
                            active_idx = 0;
                            lease = None;
                        }
                    }
                    MediaCmd::TogglePin => {
                        if pinned_session_id.is_some() {
                            pinned_session_id = None;
                        } else if let Some(top) = candidates.first() {
                            pinned_session_id = Some(top.session_id.clone());
                        }
                    }
                    MediaCmd::ForceRefresh => {
                        browser_truth.clear_cache();
                        next_art_retry = Some(Instant::now());
                    }
                    MediaCmd::PlayPause | MediaCmd::Next | MediaCmd::Prev | MediaCmd::SeekFraction(_) => {
                        if let Some(top) = candidates.first_mut() {
                            execute_media_cmd(top, &cmd, &mut lease);
                        }
                    }
                }
            }

            // 6. Build Snapshot (with Command Lease + Zero-Stale Thumbnail Pipeline)
            has_any_session = !candidates.is_empty();
            if !candidates.is_empty() {
                // Apply active 950ms anti-rubber-band command lease
                {
                    let top = &mut candidates[0];
                    if let Some(ref l) = lease {
                        if Instant::now() < l.expires_at
                            && l.session_id == top.session_id
                            && l.track_key == top.track_key
                        {
                            let mut satisfied = true;
                            if let Some(exp_play) = l.expected_playing {
                                if top.is_playing != exp_play {
                                    top.is_playing = exp_play;
                                    satisfied = false;
                                }
                            }
                            if let Some(exp_pos) = l.expected_pos {
                                if (top.position_secs - exp_pos).abs() > 1.8 {
                                    top.position_secs = exp_pos;
                                    top.timeline_updated_at = Some(Instant::now());
                                    satisfied = false;
                                }
                            }
                            if satisfied {
                                lease = None;
                            }
                        } else {
                            lease = None;
                        }
                    }
                }
                let top = &candidates[0];

                is_any_playing = top.is_playing;
                tracked_source_key = top.source_key.clone();

                // Update live peak immediately
                let cur_peak = if top.is_playing && !top.is_app_muted {
                    oracle
                        .apps
                        .get(&top.source_key)
                        .map(|s| s.peak)
                        .unwrap_or(0.0)
                        .max(oracle.fast_sample_tracked_peak())
                } else {
                    0.0
                };
                active_app_peak.store(cur_peak.to_bits(), Ordering::Release);

                // Extract crisp 48x48 exe icon for the source app (cached in memory)
                let exe_path = oracle
                    .apps
                    .get(&top.source_key)
                    .map(|s| s.exe_path.clone())
                    .unwrap_or_default();
                let source_icon = oracle.get_icon(&top.source_key, &exe_path);

                // Zero-stale thumbnail pipeline!
                let track_changed = top.track_key != last_art_track_key;
                if track_changed {
                    last_art_track_key = top.track_key.clone();
                    // Remember previous track's thumbnail fingerprint so stale YouTube art is REJECTED!
                    prev_track_art_sig = cur_track_art_sig;
                    cur_track_art_sig = None;
                    cached_art = None;
                    cached_mini = None;
                    cached_aspect = 1.0;
                    cached_tint = None;
                    art_retry_count = 0;
                    // CRITICAL FIX: Always increment art_ver when clearing art so GPU drops previous track bitmap!
                    art_ver = art_ver.wrapping_add(1);
                    next_art_retry = Some(Instant::now() + Duration::from_millis(700));
                }

                let need_art = cached_art.is_none() || smtc_event_fired || art_retry_due;
                if need_art {
                    if let Some(ref bytes) = top.override_thumb_bytes {
                        if wic.is_none() {
                            wic = unsafe {
                                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
                            };
                        }
                        if let Some(ref factory) = wic {
                            let sig = quick_bytes_sig(bytes);
                            if cur_track_art_sig != Some(sig) {
                                if let Some((hero, mini, aspect, tint)) =
                                    decode_thumbnail_single_pass(factory, bytes)
                                {
                                    cur_track_art_sig = Some(sig);
                                    cached_art = Some(hero);
                                    cached_mini = Some(mini);
                                    cached_aspect = aspect;
                                    cached_tint = tint;
                                    art_ver = art_ver.wrapping_add(1);
                                    next_art_retry = None;
                                }
                            } else if cached_art.is_some() {
                                next_art_retry = None;
                            }
                        }
                    } else if top.smtc_art_blocked {
                        // SMTC thumbnail is from a poisoned hover preview / wrong tab — keep clean until recovered art arrives!
                        next_art_retry = None;
                    } else if let SessionBackend::Smtc(_, ref props) = top.backend {
                        if wic.is_none() {
                            wic = unsafe {
                                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
                            };
                        }
                        if let Some(ref factory) = wic {
                            if let Some(bytes) = read_thumbnail_bytes_timeout(props) {
                                let sig = quick_bytes_sig(&bytes);
                                // Reject stale pre-switch YouTube thumbnail!
                                let is_stale_prev = prev_track_art_sig == Some(sig) && art_retry_count < 4;
                                if is_stale_prev {
                                    art_retry_count = art_retry_count.saturating_add(1);
                                    next_art_retry = Some(
                                        Instant::now()
                                            + Duration::from_millis(650 * art_retry_count as u64),
                                    );
                                } else if cur_track_art_sig != Some(sig) {
                                    if let Some((hero, mini, aspect, tint)) =
                                        decode_thumbnail_single_pass(factory, &bytes)
                                    {
                                        cur_track_art_sig = Some(sig);
                                        cached_art = Some(hero);
                                        cached_mini = Some(mini);
                                        cached_aspect = aspect;
                                        cached_tint = tint;
                                        art_ver = art_ver.wrapping_add(1);
                                        next_art_retry = None;
                                    }
                                } else if cached_art.is_some() {
                                    next_art_retry = None;
                                }
                            } else if cached_art.is_none() && art_retry_count < 4 {
                                art_retry_count = art_retry_count.saturating_add(1);
                                next_art_retry = Some(
                                    Instant::now()
                                        + Duration::from_millis(800 * art_retry_count as u64),
                                );
                            } else {
                                next_art_retry = None;
                            }
                        }
                    } else {
                        next_art_retry = None;
                    }
                }

                let summaries: Vec<SessionSummary> = candidates
                    .iter()
                    .map(|c| SessionSummary {
                        id: c.session_id.clone(),
                        source: c.source_display.clone(),
                        source_key: c.source_key.clone(),
                        title: c.title.clone(),
                        is_playing: c.is_playing,
                        is_audible: c.is_audible,
                        is_pinned: pinned_session_id.as_deref() == Some(c.session_id.as_str()),
                        is_fallback: c.is_fallback,
                    })
                    .collect();

                let snap = MediaSnapshot {
                    has_session: true,
                    is_playing: top.is_playing,
                    is_audible: top.is_audible,
                    is_app_muted: top.is_app_muted,
                    is_video: top.is_video,
                    is_pinned: pinned_session_id.as_deref() == Some(top.session_id.as_str()),
                    is_fallback: top.is_fallback,
                    title: top.title.clone(),
                    artist: top.artist.clone(),
                    album: top.album.clone(),
                    source: top.source_display.clone(),
                    source_key: top.source_key.clone(),
                    source_icon,
                    session_id: top.session_id.clone(),
                    session_count: summaries.len(),
                    session_index: 0,
                    sessions: summaries,
                    position_secs: top.position_secs,
                    duration_secs: top.duration_secs,
                    playback_rate: top.playback_rate,
                    can_play_pause: top.can_play_pause,
                    can_prev: top.can_prev,
                    can_next: top.can_next,
                    can_seek: top.can_seek,
                    is_live_stream: top.is_live_stream,
                    timeline_updated_at: top.timeline_updated_at,
                    art_bgra: cached_art.clone(),
                    art_mini_bgra: cached_mini.clone(),
                    art_aspect: cached_aspect,
                    art_version: art_ver,
                    art_tint: cached_tint,
                };

                last_valid_snap = Some(snap.clone());
                last_valid_at = Some(Instant::now());

                if let Ok(mut g) = shared.lock() {
                    *g = snap;
                }
            } else {
                is_any_playing = false;
                tracked_source_key.clear();
                active_app_peak.store(0.0_f32.to_bits(), Ordering::Release);

                // Brief anti-flicker grace window when YouTube transitions between videos
                let keep_grace = last_valid_at
                    .map(|t| t.elapsed().as_millis() < SWITCH_GRACE_MS)
                    .unwrap_or(false);
                if keep_grace {
                    if let Some(ref prev) = last_valid_snap {
                        if let Ok(mut g) = shared.lock() {
                            *g = prev.clone();
                        }
                    }
                } else {
                    if cached_art.is_some() || !last_art_track_key.is_empty() {
                        last_art_track_key.clear();
                        prev_track_art_sig = None;
                        cur_track_art_sig = None;
                        cached_art = None;
                        cached_mini = None;
                        cached_aspect = 1.0;
                        cached_tint = None;
                        next_art_retry = None;
                        art_ver = art_ver.wrapping_add(1);
                    }
                    last_valid_snap = None;
                    last_valid_at = None;
                    if let Ok(mut g) = shared.lock() {
                        *g = MediaSnapshot {
                            art_version: art_ver,
                            ..Default::default()
                        };
                    }
                }
            }
        }
    });

    cmd_tx
}

fn execute_media_cmd(
    top: &mut MediaCandidate,
    cmd: &MediaCmd,
    lease: &mut Option<CommandLease>,
) {
    match &top.backend {
        SessionBackend::Smtc(sess, _) => match cmd {
            MediaCmd::PlayPause => {
                let target_playing = !top.is_playing;
                let _ = sess.TryTogglePlayPauseAsync();
                top.is_playing = target_playing;
                *lease = Some(CommandLease {
                    session_id: top.session_id.clone(),
                    track_key: top.track_key.clone(),
                    expected_playing: Some(target_playing),
                    expected_pos: None,
                    expires_at: Instant::now() + Duration::from_millis(CMD_LEASE_MS),
                });
            }
            MediaCmd::Next => {
                let _ = sess.TrySkipNextAsync();
                *lease = None;
            }
            MediaCmd::Prev => {
                let _ = sess.TrySkipPreviousAsync();
                *lease = None;
            }
            MediaCmd::SeekFraction(frac) => {
                if top.can_seek && !top.is_live_stream && top.dur_ticks > 0 {
                    let f = frac.clamp(0.0, 1.0) as f64;
                    let target_ticks = top.start_ticks + (top.dur_ticks as f64 * f) as i64;
                    let target_secs = top.duration_secs * f;
                    let _ = sess.TryChangePlaybackPositionAsync(target_ticks);
                    top.position_secs = target_secs;
                    top.timeline_updated_at = Some(Instant::now());
                    *lease = Some(CommandLease {
                        session_id: top.session_id.clone(),
                        track_key: top.track_key.clone(),
                        expected_playing: None,
                        expected_pos: Some(target_secs),
                        expires_at: Instant::now() + Duration::from_millis(SEEK_LEASE_MS),
                    });
                }
            }
            _ => {}
        },
        SessionBackend::FallbackHwnd(hwnd) => {
            let app_cmd = match cmd {
                MediaCmd::PlayPause => Some(APPCOMMAND_MEDIA_PLAY_PAUSE),
                MediaCmd::Next => Some(APPCOMMAND_MEDIA_NEXTTRACK),
                MediaCmd::Prev => Some(APPCOMMAND_MEDIA_PREVIOUSTRACK),
                _ => None,
            };
            if let Some(ac) = app_cmd {
                unsafe {
                    let _ = PostMessageW(*hwnd, WM_APPCOMMAND, WPARAM(hwnd.0 as usize), LPARAM(ac as isize));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn extract_timeline(
    sess: &GlobalSystemMediaTransportControlsSession,
    session_id: &str,
    track_key: &str,
    is_playing: bool,
    is_audible: bool,
    playback_rate: f64,
    ctrl_seek: bool,
    site_hint: Option<&str>,
    now: Instant,
    now_win_ticks: i64,
    anchors: &mut HashMap<String, TimelineAnchor>,
    live_tracks: &mut HashSet<String>,
) -> (i64, i64, f64, f64, bool, bool, Option<Instant>) {
    let Ok(tl) = sess.GetTimelineProperties() else {
        let is_live = live_tracks.contains(track_key);
        return (0, 0, 0.0, 0.0, false, is_live, None);
    };

    let start_ticks = tl.StartTime().map(|d| d.Duration).unwrap_or(0);
    let end_ticks = tl.EndTime().map(|d| d.Duration).unwrap_or(0);
    let pos_ticks = tl.Position().map(|d| d.Duration).unwrap_or(0);
    let max_seek = tl.MaxSeekTime().map(|d| d.Duration).unwrap_or(0);
    let min_seek = tl.MinSeekTime().map(|d| d.Duration).unwrap_or(0);
    let updated_ticks = tl.LastUpdatedTime().map(|t| t.UniversalTime).unwrap_or(0);

    let dur_ticks = (end_ticks - start_ticks).max(0);
    let raw_dur = dur_ticks as f64 / 10_000_000.0;
    let raw_pos = ((pos_ticks - start_ticks).max(0) as f64 / 10_000_000.0).max(0.0);

    // Check monotonic anchor & detect growing YouTube DVR EndTime
    let anchor = anchors
        .entry(session_id.to_string())
        .or_insert_with(|| TimelineAnchor {
            track_key: track_key.to_string(),
            raw_pos,
            raw_end: raw_dur,
            raw_updated_ticks: updated_ticks,
            anchor_pos: raw_pos,
            anchor_at: now,
            end_grew_count: 0,
            detected_dvr_live: false,
        });

    if anchor.track_key != track_key {
        *anchor = TimelineAnchor {
            track_key: track_key.to_string(),
            raw_pos,
            raw_end: raw_dur,
            raw_updated_ticks: updated_ticks,
            anchor_pos: raw_pos,
            anchor_at: now,
            end_grew_count: 0,
            detected_dvr_live: false,
        };
    } else if is_playing && raw_dur > anchor.raw_end + 1.5 && raw_dur < 86_400.0 {
        anchor.end_grew_count = anchor.end_grew_count.saturating_add(1);
        anchor.raw_end = raw_dur;
        if anchor.end_grew_count >= 2 {
            anchor.detected_dvr_live = true;
        }
    }

    let is_live_site = matches!(site_hint, Some("Twitch") | Some("Kick"));
    let dur_invalid_or_zero = raw_dur <= 0.5 || raw_dur >= 86_400.0;
    let mut is_live = anchor.detected_dvr_live
        || (dur_invalid_or_zero && (is_playing || live_tracks.contains(track_key)))
        || (is_live_site && dur_invalid_or_zero);

    if is_live {
        if live_tracks.len() > 64 {
            live_tracks.clear();
        }
        live_tracks.insert(track_key.to_string());
    } else if raw_dur > 1.0 && raw_dur < 86_400.0 && !anchor.detected_dvr_live {
        // Real finite VOD duration confirmed
        is_live = live_tracks.contains(track_key) && is_live_site;
    }

    if is_live {
        return (start_ticks, 0, 0.0, 0.0, false, true, None);
    }

    let dur_secs = raw_dur.clamp(0.0, 86_399.0);
    let can_seek = (ctrl_seek || (max_seek > min_seek)) && dur_secs > 1.0;

    // Accurate position extrapolation:
    // Case A: Provider stamps fresh LastUpdatedTime -> extrapolate using wall-clock delta * PlaybackRate!
    // Case B: Provider omits/freezes LastUpdatedTime -> preserve local monotonic anchor while playing so bar never stutters backward!
    let (live_pos, anchor_time) = if updated_ticks > 0 {
        let mut p = raw_pos;
        if is_playing {
            let delta_secs = ((now_win_ticks - updated_ticks) as f64 / 10_000_000.0).clamp(0.0, 45.0);
            // Don't race far ahead if WASAPI proves audio is silent (buffering!)
            if is_audible || delta_secs < 2.0 {
                p = (p + delta_secs * playback_rate).clamp(0.0, dur_secs);
            }
        }
        anchor.raw_pos = raw_pos;
        anchor.raw_updated_ticks = updated_ticks;
        anchor.anchor_pos = p;
        anchor.anchor_at = now;
        (p, Some(now))
    } else {
        let pos_changed = (raw_pos - anchor.raw_pos).abs() > 0.35;
        if pos_changed || !is_playing {
            anchor.raw_pos = raw_pos;
            anchor.anchor_pos = raw_pos.clamp(0.0, dur_secs);
            anchor.anchor_at = now;
            (anchor.anchor_pos, Some(now))
        } else {
            let elapsed = anchor.anchor_at.elapsed().as_secs_f64();
            let est = if is_audible || elapsed < 2.0 {
                (anchor.anchor_pos + elapsed * playback_rate).clamp(0.0, dur_secs)
            } else {
                anchor.anchor_pos
            };
            (est, Some(now))
        }
    };

    (
        start_ticks,
        dur_ticks,
        live_pos,
        dur_secs,
        can_seek,
        false,
        anchor_time,
    )
}

fn utc_now_win_ticks() -> i64 {
    let utc = Utc::now();
    (utc.timestamp() + WIN_TO_UNIX_EPOCH_SECS) * 10_000_000
        + (utc.timestamp_subsec_nanos() / 100) as i64
}

// ============================================================================
// APP CLASSIFICATION, WINDOW FALLBACK & METADATA SANITIZATION
// ============================================================================

fn canonicalize_exe_stem(stem: &str) -> (String, String) {
    let s = stem.trim().to_ascii_lowercase();
    if s.is_empty() {
        return (String::new(), String::new());
    }
    let (key, name) = match s.as_str() {
        "brave" => ("brave", "Brave"),
        "chrome" => ("chrome", "Chrome"),
        "msedge" => ("msedge", "Edge"),
        "firefox" => ("firefox", "Firefox"),
        "zen" => ("zen", "Zen"),
        "opera" | "opera_gx" => ("opera", "Opera"),
        "vivaldi" => ("vivaldi", "Vivaldi"),
        "spotify" => ("spotify", "Spotify"),
        "applemusic" | "itunes" => ("applemusic", "Apple Music"),
        "tidal" => ("tidal", "TIDAL"),
        "rusty-streams" | "rustystreams" => ("rusty-streams", "RustyStreams"),
        "stremio" | "stremio-shell-ng" => ("stremio", "Stremio"),
        "vlc" => ("vlc", "VLC"),
        "mpv" => ("mpv", "mpv"),
        "mpc-hc64" | "mpc-hc" | "mpc-be64" | "mpc-be" => ("mpc", "MPC-HC"),
        "potplayermini64" | "potplayermini" | "potplayer" => ("potplayer", "PotPlayer"),
        "discord" | "discordptb" | "discordcanary" => ("discord", "Discord"),
        "foobar2000" => ("foobar2000", "foobar2000"),
        "musicbee" => ("musicbee", "MusicBee"),
        "plex" | "plexhtpc" => ("plex", "Plex"),
        "kodi" => ("kodi", "Kodi"),
        _ => return (s.clone(), title_case_first(&s)),
    };
    (key.to_string(), name.to_string())
}

fn classify_smtc_source(raw: &str, oracle: &WasapiTruthOracle) -> (String, String, bool, bool) {
    let low = raw.to_ascii_lowercase();
    if low.contains("brave") {
        return ("brave".into(), "Brave".into(), true, false);
    }
    if low.contains("chrome") {
        return ("chrome".into(), "Chrome".into(), true, false);
    }
    if low.contains("msedge") || low.contains("edge") {
        return ("msedge".into(), "Edge".into(), true, false);
    }
    if low.contains("firefox") || low.contains("308046b0af4a39cb") {
        return ("firefox".into(), "Firefox".into(), true, false);
    }
    if low.contains("zen") {
        return ("zen".into(), "Zen".into(), true, false);
    }
    if low.contains("opera") {
        return ("opera".into(), "Opera".into(), true, false);
    }
    if low.contains("vivaldi") {
        return ("vivaldi".into(), "Vivaldi".into(), true, false);
    }
    if low.contains("spotify") {
        return ("spotify".into(), "Spotify".into(), false, true);
    }
    if low.contains("applemusic") || low.contains("appleinc.applemusic") {
        return ("applemusic".into(), "Apple Music".into(), false, true);
    }
    if low.contains("tidal") {
        return ("tidal".into(), "TIDAL".into(), false, true);
    }
    if low.contains("rusty-streams") || low.contains("rustystreams") {
        return ("rusty-streams".into(), "RustyStreams".into(), false, true);
    }
    if low.contains("stremio") {
        return ("stremio".into(), "Stremio".into(), false, true);
    }
    if low.contains("vlc") {
        return ("vlc".into(), "VLC".into(), false, true);
    }
    if low.contains("mpv") {
        return ("mpv".into(), "mpv".into(), false, true);
    }
    if low.contains("potplayer") {
        return ("potplayer".into(), "PotPlayer".into(), false, true);
    }
    if low.contains("mpc-hc") || low.contains("mpc-be") {
        return ("mpc".into(), "MPC-HC".into(), false, true);
    }
    if low.contains("zunevideo") || low.contains("zunemusic") || low.contains("mediaplayer") {
        return ("mediaplayer".into(), "Media Player".into(), false, true);
    }
    if low.contains("discord") {
        return ("discord".into(), "Discord".into(), false, false);
    }
    if low.contains("plex") {
        return ("plex".into(), "Plex".into(), false, true);
    }
    if low.contains("foobar") {
        return ("foobar2000".into(), "foobar2000".into(), false, true);
    }

    // Handle full executable paths in SMTC AUMID (e.g. C:\...\App.exe)
    if raw.contains('\\') || raw.contains('/') {
        let stem = Path::new(raw)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Media");
        let (k, n) = canonicalize_exe_stem(stem);
        let br = is_browser_key(&k);
        let ded = is_dedicated_media_app(&k);
        return (k, n, br, ded);
    }

    // Handle opaque hex AUMIDs (e.g. Firefox/Zen custom install hashes) by checking active WASAPI browsers
    if raw.len() >= 12 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
        for bkey in ["firefox", "zen", "brave", "chrome", "msedge"] {
            if oracle.apps.contains_key(bkey) {
                let (_, pretty) = canonicalize_exe_stem(bkey);
                return (bkey.into(), pretty, true, false);
            }
        }
    }

    let cleaned = raw
        .split('!')
        .next()
        .unwrap_or("Media")
        .split('_')
        .next()
        .unwrap_or("Media")
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE");
    let last_seg = cleaned.rsplit('.').next().unwrap_or(cleaned);
    let key = last_seg.to_ascii_lowercase();
    let display = if last_seg.is_empty() {
        "Media".to_string()
    } else {
        title_case_first(last_seg)
    };
    (key, display, false, false)
}

fn is_browser_key(key: &str) -> bool {
    matches!(key, "brave" | "chrome" | "msedge" | "firefox" | "zen" | "opera" | "vivaldi")
}

fn is_dedicated_media_app(key: &str) -> bool {
    matches!(
        key,
        "spotify"
            | "applemusic"
            | "tidal"
            | "rusty-streams"
            | "stremio"
            | "vlc"
            | "mpv"
            | "mpc"
            | "potplayer"
            | "mediaplayer"
            | "foobar2000"
            | "musicbee"
            | "plex"
            | "kodi"
    )
}

fn is_video_app(key: &str) -> bool {
    matches!(
        key,
        "rusty-streams" | "stremio" | "vlc" | "mpv" | "mpc" | "potplayer" | "plex" | "kodi"
    )
}

fn is_fallback_eligible_app(key: &str) -> bool {
    matches!(
        key,
        "vlc"
            | "mpv"
            | "mpc"
            | "potplayer"
            | "rusty-streams"
            | "stremio"
            | "plex"
            | "kodi"
            | "brave"
            | "chrome"
            | "msedge"
            | "firefox"
            | "zen"
            | "opera"
            | "vivaldi"
    )
}

fn title_case_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn sanitize_media_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        // Strip zero-width marks, bidi override isolates, and control chars
        if matches!(
            ch,
            '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        ) {
            continue;
        }
        if ch == '\r' || ch == '\n' || ch == '\t' || ch.is_control() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
            continue;
        }
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    let trimmed = out.trim();
    // Strip leading notification counters like "(3) Video Title"
    if let Some(rest) = trimmed.strip_prefix('(') {
        if let Some(end) = rest.find(')') {
            let num = &rest[..end];
            if !num.is_empty() && num.len() <= 4 && num.chars().all(|c| c.is_ascii_digit() || c == '+') {
                return rest[end + 1..].trim().to_string();
            }
        }
    }
    trimmed.to_string()
}

fn is_generic_or_empty_title(title: &str) -> bool {
    let low = title.trim().to_ascii_lowercase();
    low.is_empty()
        || matches!(
            low.as_str(),
            "video"
                | "video player"
                | "player"
                | "iframe"
                | "media"
                | "untitled"
                | "brave"
                | "chrome"
                | "edge"
                | "youtube"
                | "twitch"
                | "netflix"
        )
}

fn clean_media_metadata(
    title: &str,
    artist: &str,
    album: &str,
    subtitle: &str,
    source_name: &str,
    is_browser: bool,
) -> (String, String, Option<String>, bool) {
    let mut t = title.to_string();
    let mut a = artist.to_string();
    let mut site: Option<String> = None;
    let mut is_vid = false;

    // Strip common browser & video site suffixes cleanly
    let site_suffixes: [(&str, &str, bool); 11] = [
        (" - YouTube Music", "YT Music", false),
        (" - YouTube", "YouTube", true),
        (" - Twitch", "Twitch", true),
        (" | Kick", "Kick", true),
        (" - Netflix", "Netflix", true),
        (" | Netflix", "Netflix", true),
        (" - Crunchyroll", "Crunchyroll", true),
        (" - Disney+", "Disney+", true),
        (" - Prime Video", "Prime Video", true),
        (" - SoundCloud", "SoundCloud", false),
        (" | Spotify", "Spotify Web", false),
    ];

    for (suf, label, vid) in site_suffixes {
        if let Some(stripped) = strip_suffix_ci(&t, suf) {
            t = stripped.trim().to_string();
            site = Some(label.to_string());
            is_vid = vid;
            break;
        }
    }

    // Detect YouTube/Twitch/Netflix from artist or album even when suffix wasn't in title
    if site.is_none() && is_browser {
        let a_low = a.to_ascii_lowercase();
        let al_low = album.to_ascii_lowercase();
        if a_low.contains("youtube.com") || al_low.contains("youtube") {
            site = Some("YouTube".into());
            is_vid = true;
            if a_low.contains("youtube.com") {
                a.clear();
            }
        } else if a_low.contains("twitch.tv") || al_low.contains("twitch") {
            site = Some("Twitch".into());
            is_vid = true;
            if a_low.contains("twitch.tv") {
                a.clear();
            }
        } else if a_low.contains("netflix.com") {
            site = Some("Netflix".into());
            is_vid = true;
            a.clear();
        } else if a_low.contains("kick.com") {
            site = Some("Kick".into());
            is_vid = true;
            a.clear();
        }
    }

    // Clean noisy "- Topic" suffix from YouTube Music auto-generated channels
    if let Some(stripped) = strip_suffix_ci(&a, " - Topic") {
        a = stripped.trim().to_string();
    }

    // Avoid duplicating source name in artist line (e.g. RustyStreams / Brave showing twice!)
    if a.eq_ignore_ascii_case(source_name)
        || (is_browser && matches!(a.to_ascii_lowercase().as_str(), "brave" | "chrome" | "edge" | "firefox"))
    {
        a.clear();
    }
    if a.is_empty() && !subtitle.is_empty() && !subtitle.eq_ignore_ascii_case(source_name) {
        a = subtitle.to_string();
    }
    if a.is_empty() && !album.is_empty() && !album.eq_ignore_ascii_case(&t) && !album.eq_ignore_ascii_case(source_name) {
        a = album.to_string();
    }

    if t.is_empty() {
        t = title.to_string();
    }
    (t, a, site, is_vid)
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    if s.len() >= suffix.len() {
        let split = s.len() - suffix.len();
        if s.is_char_boundary(split) && s[split..].eq_ignore_ascii_case(suffix) {
            return Some(&s[..split]);
        }
    }
    None
}

fn foreground_window_pid() -> u32 {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return 0;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid
    }
}

struct BrowserEnumCtx<'a> {
    oracle: &'a mut WasapiTruthOracle,
    target_key: &'a str,
    fg: HWND,
    best: Option<(HWND, String, i64)>,
}

unsafe extern "system" fn enum_browser_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut BrowserEnumCtx<'_>);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return BOOL(1);
    }
    if ctx.oracle.resolve_pid(pid).0 != ctx.target_key {
        return BOOL(1);
    }
    let mut buf = [0u16; 320];
    let len = GetWindowTextW(hwnd, &mut buf);
    if len <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&buf[..len as usize]);
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return BOOL(1);
    }
    let mut rc = windows::Win32::Foundation::RECT::default();
    let area = if GetWindowRect(hwnd, &mut rc).is_ok() {
        ((rc.right - rc.left).max(0) as i64) * ((rc.bottom - rc.top).max(0) as i64)
    } else {
        0
    };
    if area < 10_000 {
        return BOOL(1);
    }
    let score = area + if hwnd == ctx.fg { 100_000_000 } else { 0 };
    if ctx.best.as_ref().map(|b| score > b.2).unwrap_or(true) {
        ctx.best = Some((hwnd, trimmed.to_string(), score));
    }
    BOOL(1)
}

/// Finds the primary visible browser HWND by canonical exe key (works even when WASAPI reports
/// Chromium's AudioService subprocess PID instead of the main UI browser PID!).
fn find_browser_main_window(
    oracle: &mut WasapiTruthOracle,
    source_key: &str,
) -> Option<(HWND, String)> {
    let fg = unsafe { GetForegroundWindow() };
    let mut ctx = BrowserEnumCtx {
        oracle,
        target_key: source_key,
        fg,
        best: None,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_browser_windows_cb),
            LPARAM(&mut ctx as *mut BrowserEnumCtx<'_> as isize),
        );
    }
    ctx.best.map(|(h, t, _)| (h, t))
}

struct EnumCtx {
    pids: Vec<u32>,
    fg: HWND,
    best: Option<(HWND, String, i64)>,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if !ctx.pids.contains(&pid) {
        return BOOL(1);
    }
    let mut buf = [0u16; 320];
    let len = GetWindowTextW(hwnd, &mut buf);
    if len <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&buf[..len as usize]);
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return BOOL(1);
    }
    let mut rc = windows::Win32::Foundation::RECT::default();
    let area = if GetWindowRect(hwnd, &mut rc).is_ok() {
        ((rc.right - rc.left).max(0) as i64) * ((rc.bottom - rc.top).max(0) as i64)
    } else {
        0
    };
    let score = area + if hwnd == ctx.fg { 100_000_000 } else { 0 };
    if ctx.best.as_ref().map(|b| score > b.2).unwrap_or(true) {
        ctx.best = Some((hwnd, trimmed.to_string(), score));
    }
    BOOL(1)
}

fn find_best_window_media_title(
    pids: &[u32],
    app_key: &str,
) -> Option<(String, String, Option<String>, bool)> {
    find_best_window_with_hwnd(pids, app_key).map(|(_, t, a, s, v)| (t, a, s, v))
}

fn find_best_window_with_hwnd(
    pids: &[u32],
    app_key: &str,
) -> Option<(HWND, String, String, Option<String>, bool)> {
    if pids.is_empty() {
        return None;
    }
    let fg = unsafe { GetForegroundWindow() };
    let mut ctx = EnumCtx {
        pids: pids.to_vec(),
        fg,
        best: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_windows_cb), LPARAM(&mut ctx as *mut EnumCtx as isize));
    }
    let (hwnd, raw_win, _) = ctx.best?;
    let mut cleaned = sanitize_media_text(&raw_win);

    // Strip browser/player window suffixes
    for suf in [
        " - Brave",
        " - Google Chrome",
        " - Microsoft​ Edge",
        " - Microsoft Edge",
        " — Mozilla Firefox",
        " - Mozilla Firefox",
        " — Zen Browser",
        " - Opera",
        " - Vivaldi",
        " - VLC media player",
        " - mpv",
        " - PotPlayer",
        " - Media Player Classic Home Cinema",
        " - MPC-HC",
        " - MPC-BE",
    ] {
        if let Some(s) = strip_suffix_ci(&cleaned, suf) {
            cleaned = s.trim().to_string();
            break;
        }
    }

    if is_generic_or_empty_title(&cleaned) {
        return None;
    }

    // Clean local video file names (e.g. "Inception.2010.2160p.UHD.BluRay.mkv" -> "Inception (2010)")
    if matches!(app_key, "vlc" | "mpv" | "mpc" | "potplayer") {
        cleaned = prettify_media_filename(&cleaned);
    }

    let (title, artist, site, is_vid) = clean_media_metadata(
        &cleaned,
        "",
        "",
        "",
        app_key,
        is_browser_key(app_key),
    );
    Some((hwnd, title, artist, site, is_vid || is_video_app(app_key)))
}

fn prettify_media_filename(name: &str) -> String {
    let mut s = name.trim().to_string();
    for ext in [".mkv", ".mp4", ".avi", ".webm", ".mov", ".flac", ".mp3", ".m4v", ".ts"] {
        if let Some(stripped) = strip_suffix_ci(&s, ext) {
            s = stripped.to_string();
            break;
        }
    }
    // Only clean dot-separated release names (e.g. >2 dots and no spaces)
    if s.matches('.').count() >= 2 && !s.contains(' ') {
        let tokens: Vec<&str> = s.split('.').collect();
        let mut keep = Vec::new();
        for tok in tokens {
            let low = tok.to_ascii_lowercase();
            if matches!(
                low.as_str(),
                "2160p"
                    | "1080p"
                    | "720p"
                    | "480p"
                    | "4k"
                    | "uhd"
                    | "bluray"
                    | "bdrip"
                    | "web-dl"
                    | "webdl"
                    | "webrip"
                    | "hdr"
                    | "hdr10"
                    | "dv"
                    | "x264"
                    | "x265"
                    | "hevc"
                    | "av1"
                    | "remux"
                    | "aac"
                    | "ddp5"
                    | "atmos"
                    | "repack"
            ) {
                break;
            }
            keep.push(tok);
        }
        if !keep.is_empty() {
            return keep.join(" ");
        }
    }
    s
}

// ============================================================================
// ZERO-STALE, SINGLE-PASS, POSTER-SAFE THUMBNAIL PIPELINE
// ============================================================================

fn read_thumbnail_bytes_timeout(
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Vec<u8>> {
    let thumb_ref = props.Thumbnail().ok()?;
    let open_op = thumb_ref.OpenReadAsync().ok()?;
    let stream: IRandomAccessStreamWithContentType =
        await_winrt_timeout(open_op, Duration::from_millis(ASYNC_TIMEOUT_MS))?;
    let size = stream.Size().ok()? as usize;
    if size == 0 || size > 10 * 1024 * 1024 {
        return None;
    }
    let buf = Buffer::Create(size as u32).ok()?;
    let read_op = stream.ReadAsync(&buf, size as u32, InputStreamOptions::ReadAhead).ok()?;
    // Wait with timeout on ReadAsyncWithProgress
    let (tx, rx) = mpsc::sync_channel::<()>(1);
    let handler = windows::Foundation::AsyncOperationWithProgressCompletedHandler::<
        windows::Storage::Streams::IBuffer,
        u32,
    >::new(move |_, _| {
        let _ = tx.try_send(());
        Ok(())
    });
    if read_op.SetCompleted(&handler).is_err() {
        return None;
    }
    if rx.recv_timeout(Duration::from_millis(ASYNC_TIMEOUT_MS)).is_err() {
        let _ = read_op.Cancel();
        return None;
    }
    let ibuf = read_op.GetResults().ok()?;
    let len = ibuf.Length().ok()? as usize;
    if len < 32 {
        return None;
    }
    let reader = DataReader::FromBuffer(&ibuf).ok()?;
    let mut bytes = vec![0u8; len];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

fn quick_bytes_sig(bytes: &[u8]) -> (usize, u64) {
    let mut h: u64 = 14695981039346656037;
    let step = (bytes.len() / 256).max(1);
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(1099511628211);
        i += step;
    }
    (bytes.len(), h)
}

/// Scans a tiny (~120px) downscaled preview for genuine uniform black letterbox/pillarbox bars.
/// - Trims 4:3->16:9 YouTube black bars ONLY when source aspect is near 4:3 (1.26..1.40) and bars are symmetric & dark (never eats dark album covers!).
/// - Trims 9:16-in-16:9 Shorts black pillarboxes up to 36% per side ONLY when source is landscape (>=1.5) and bars are pure black & symmetric!
fn detect_safe_letterbox_trim(
    pw: u32,
    ph: u32,
    pixels: &[u8],
    orig_w: u32,
    orig_h: u32,
) -> (u32, u32, u32, u32) {
    if pw < 24 || ph < 24 || pixels.len() < (pw * ph * 4) as usize {
        return (0, 0, orig_w, orig_h);
    }
    let aspect = orig_w as f32 / orig_h.max(1) as f32;

    let row_is_pure_black = |y: u32| -> bool {
        let mut bright = 0u32;
        let mut samples = 0u32;
        let step = (pw / 40).max(1);
        let mut x = 2;
        while x + 2 < pw {
            let idx = ((y * pw + x) * 4) as usize;
            let lum = (pixels[idx] as u32 + pixels[idx + 1] as u32 * 2 + pixels[idx + 2] as u32) >> 2;
            if lum > 14 {
                bright += 1;
            }
            samples += 1;
            x += step;
        }
        samples > 0 && bright * 40 <= samples
    };

    let col_is_pure_black = |x: u32| -> bool {
        let mut bright = 0u32;
        let mut samples = 0u32;
        let step = (ph / 32).max(1);
        let mut y = 2;
        while y + 2 < ph {
            let idx = ((y * pw + x) * 4) as usize;
            let lum = (pixels[idx] as u32 + pixels[idx + 1] as u32 * 2 + pixels[idx + 2] as u32) >> 2;
            if lum > 14 {
                bright += 1;
            }
            samples += 1;
            y += step;
        }
        samples > 0 && bright * 40 <= samples
    };

    // Case 1: Classic YouTube 4:3 hqdefault.jpg (480x360) with ~12.5% top & bottom black bars
    if (1.26..=1.40).contains(&aspect) {
        let max_y = (ph as f32 * 0.17) as u32;
        let mut top = 0u32;
        while top < max_y && row_is_pure_black(top) {
            top += 1;
        }
        let mut bottom = 0u32;
        while bottom < max_y && row_is_pure_black(ph - 1 - bottom) {
            bottom += 1;
        }
        let min_tb = top.min(bottom);
        if min_tb >= (ph as f32 * 0.08) as u32 && top.abs_diff(bottom) <= 4 {
            let cy = (top as f32 / ph as f32 * orig_h as f32).round() as u32;
            let cb = (bottom as f32 / ph as f32 * orig_h as f32).round() as u32;
            let ch = orig_h.saturating_sub(cy + cb);
            if ch >= orig_h * 60 / 100 {
                return (0, cy, orig_w, ch);
            }
        }
    }

    // Case 2: YouTube Shorts (9:16 video embedded inside 16:9 thumbnail with symmetric pure-black pillarboxes)
    if aspect >= 1.55 {
        let max_x = (pw as f32 * 0.37) as u32;
        let mut left = 0u32;
        while left < max_x && col_is_pure_black(left) {
            left += 1;
        }
        let mut right = 0u32;
        while right < max_x && col_is_pure_black(pw - 1 - right) {
            right += 1;
        }
        let min_lr = left.min(right);
        if min_lr >= (pw as f32 * 0.14) as u32 && left.abs_diff(right) <= 4 {
            let cx = (left as f32 / pw as f32 * orig_w as f32).round() as u32;
            let cr = (right as f32 / pw as f32 * orig_w as f32).round() as u32;
            let cw = orig_w.saturating_sub(cx + cr);
            if cw >= orig_w * 25 / 100 {
                return (cx, 0, cw, orig_h);
            }
        }
    }

    (0, 0, orig_w, orig_h)
}

/// Single-pass WIC decode:
/// - Decodes compressed image ONCE into a memory-backed `IWICBitmap` (never decodes twice!).
/// - Scans letterbox bars on a tiny ~120px preview (~40 KB instead of 16.7 MB!).
/// - Preserves 2:3 movie/series posters (0.64..1.85 aspect range).
/// - Produces BOTH a crisp hero bitmap (`<= 384x216`) AND a pre-scaled WIC Fant mini-thumbnail (`48px` tall) for razor-sharp compact pill rendering!
/// - Un-premultiplies alpha before extracting dominant `art_tint`.
fn decode_thumbnail_single_pass(
    wic: &IWICImagingFactory,
    bytes: &[u8],
) -> Option<(IconBuffer, IconBuffer, f32, Option<(f32, f32, f32)>)> {
    unsafe {
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let mut w = 0u32;
        let mut h = 0u32;
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return None;
        }

        // Convert once to 32bpp PBGRA and materialize ONCE in an IWICBitmap so downstream passes never re-decode JPEG/PNG!
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;
        let cached_bmp: IWICBitmap = wic
            .CreateBitmapFromSource(&conv, WICBitmapCacheOnDemand)
            .ok()?;
        let cached_src: IWICBitmapSource = cached_bmp.cast().ok()?;

        // Tiny 120px preview for zero-bloat letterbox/Shorts bar detection (~40 KB!)
        let prev_scale = (120.0 / w.max(h) as f32).min(1.0);
        let pw = ((w as f32 * prev_scale).round() as u32).clamp(24, 120);
        let ph = ((h as f32 * prev_scale).round() as u32).clamp(24, 120);
        let prev_scaler = wic.CreateBitmapScaler().ok()?;
        prev_scaler
            .Initialize(&cached_src, pw, ph, WICBitmapInterpolationModeFant)
            .ok()?;
        let mut prev_px = vec![0u8; (pw * ph * 4) as usize];
        prev_scaler
            .CopyPixels(std::ptr::null(), pw * 4, &mut prev_px)
            .ok()?;

        let (mut cx, mut cy, mut cw, mut ch) = detect_safe_letterbox_trim(pw, ph, &prev_px, w, h);

        // Preserve 2:3 movie/series posters (0.64) through widescreen cinema (1.85) without chopping faces/titles
        let raw_aspect = cw as f32 / ch.max(1) as f32;
        if raw_aspect > 1.88 {
            let new_cw = ((ch as f32) * 1.85).round() as u32;
            if new_cw < cw && new_cw >= 16 {
                cx += (cw - new_cw) / 2;
                cw = new_cw;
            }
        } else if raw_aspect < 0.62 {
            let new_ch = ((cw as f32) / 0.64).round() as u32;
            if new_ch < ch && new_ch >= 16 {
                cy += (ch - new_ch) / 2;
                ch = new_ch;
            }
        }

        let aspect = (cw as f32 / ch.max(1) as f32).clamp(0.64, 1.85);
        let clipper = wic.CreateBitmapClipper().ok()?;
        let crop_rect = WICRect {
            X: cx as i32,
            Y: cy as i32,
            Width: cw as i32,
            Height: ch as i32,
        };
        clipper.Initialize(&cached_src, &crop_rect).ok()?;
        let clipped_src: IWICBitmapSource = clipper.cast().ok()?;

        // Hero bitmap (max 384x216 for ultra-crisp 1440p/4K art)
        let hero_scale = (384.0 / cw as f32).min(216.0 / ch as f32).min(1.0);
        let tw = ((cw as f32 * hero_scale).round() as u32).clamp(32, 384);
        let th = ((ch as f32 * hero_scale).round() as u32).clamp(32, 216);
        let hero_mode = if tw < cw || th < ch {
            WICBitmapInterpolationModeFant
        } else {
            WICBitmapInterpolationModeHighQualityCubic
        };
        let hero_scaler = wic.CreateBitmapScaler().ok()?;
        hero_scaler.Initialize(&clipped_src, tw, th, hero_mode).ok()?;
        let mut hero_pixels = vec![0u8; (tw * th * 4) as usize];
        hero_scaler
            .CopyPixels(std::ptr::null(), tw * 4, &mut hero_pixels)
            .ok()?;

        // Mini Fant mipmap (44px tall) for razor-sharp zero-aliasing compact pill thumbnail!
        let mh = 44u32;
        let mw = ((mh as f32 * aspect).round() as u32).clamp(28, 82);
        let mini_scaler = wic.CreateBitmapScaler().ok()?;
        mini_scaler
            .Initialize(&clipped_src, mw, mh, WICBitmapInterpolationModeFant)
            .ok()?;
        let mut mini_pixels = vec![0u8; (mw * mh * 4) as usize];
        mini_scaler
            .CopyPixels(std::ptr::null(), mw * 4, &mut mini_pixels)
            .ok()?;

        // Extract rich dominant ambient tint from mini pixels (un-premultiplying alpha!)
        let tint = extract_dominant_tint(&mini_pixels);

        Some((
            Arc::new((tw, th, hero_pixels)),
            Arc::new((mw, mh, mini_pixels)),
            aspect,
            tint,
        ))
    }
}

fn extract_dominant_tint(bgra_p: &[u8]) -> Option<(f32, f32, f32)> {
    let mut wr = 0.0_f64;
    let mut wg = 0.0_f64;
    let mut wb = 0.0_f64;
    let mut wsum = 0.0_f64;
    for chunk in bgra_p.chunks_exact(4) {
        let a = chunk[3];
        if a < 180 {
            continue;
        }
        let af = a as f64 / 255.0;
        let b = ((chunk[0] as f64 / 255.0) / af).min(1.0);
        let g = ((chunk[1] as f64 / 255.0) / af).min(1.0);
        let r = ((chunk[2] as f64 / 255.0) / af).min(1.0);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 0.01 { (max_c - min_c) / max_c } else { 0.0 };
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if lum > 0.10 && lum < 0.90 && sat > 0.16 {
            let weight = sat * sat * (0.4 + lum);
            wr += r * weight;
            wg += g * weight;
            wb += b * weight;
            wsum += weight;
        }
    }
    if wsum > 0.4 {
        Some((
            (wr / wsum).clamp(0.15, 0.96) as f32,
            (wg / wsum).clamp(0.15, 0.96) as f32,
            (wb / wsum).clamp(0.15, 0.96) as f32,
        ))
    } else {
        None
    }
}
