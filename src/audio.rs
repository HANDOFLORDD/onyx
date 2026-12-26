use crate::icons::{extract_exe_icon, extract_wasapi_icon_path, IconBuffer};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use windows::core::{implement, Interface, GUID, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
    IAudioMeterInformation,
};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eMultimedia, eRender, AudioSessionStateActive, AudioSessionStateExpired,
    EDataFlow, ERole, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, ISimpleAudioVolume, MMDeviceEnumerator,
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

// Undocumented Windows IPolicyConfig (standard across Win7/10/11 for switching Default Audio Output)
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    fn get_mix_format(&self, _id: PCWSTR, _fmt: *mut *mut std::ffi::c_void) -> windows::core::HRESULT;
    fn get_device_format(&self, _id: PCWSTR, _def: i32, _fmt: *mut *mut std::ffi::c_void) -> windows::core::HRESULT;
    fn reset_device_format(&self, _id: PCWSTR) -> windows::core::HRESULT;
    fn set_device_format(&self, _id: PCWSTR, _ep: *mut std::ffi::c_void, _mix: *mut std::ffi::c_void) -> windows::core::HRESULT;
    fn get_processing_period(&self, _id: PCWSTR, _def: i32, _def_p: *mut i64, _min_p: *mut i64) -> windows::core::HRESULT;
    fn set_processing_period(&self, _id: PCWSTR, _p: *mut i64) -> windows::core::HRESULT;
    fn get_share_mode(&self, _id: PCWSTR, _mode: *mut std::ffi::c_void) -> windows::core::HRESULT;
    fn set_share_mode(&self, _id: PCWSTR, _mode: *mut std::ffi::c_void) -> windows::core::HRESULT;
    fn get_property_value(&self, _id: PCWSTR, _fx: i32, _key: *const PROPERTYKEY, _pv: *mut std::ffi::c_void) -> windows::core::HRESULT;
    fn set_property_value(&self, _id: PCWSTR, _fx: i32, _key: *const PROPERTYKEY, _pv: *mut std::ffi::c_void) -> windows::core::HRESULT;
    fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> windows::core::HRESULT;
    fn set_endpoint_visibility(&self, _id: PCWSTR, _vis: i32) -> windows::core::HRESULT;
}

#[implement(IMMNotificationClient)]
struct DeviceChangeNotifier {
    dirty: Arc<AtomicBool>,
}

impl IMMNotificationClient_Impl for DeviceChangeNotifier_Impl {
    fn OnDeviceStateChanged(&self, _pwstrdeviceid: &PCWSTR, _dwnewstate: DEVICE_STATE) -> windows::core::Result<()> {
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn OnDeviceAdded(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        _flow: EDataFlow,
        _role: ERole,
        _pwstrdefaultdeviceid: &PCWSTR,
    ) -> windows::core::Result<()> {
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _pwstrdeviceid: &PCWSTR, _key: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeEventCallback {
    changed: Arc<AtomicBool>,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeEventCallback_Impl {
    fn OnNotify(&self, _pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        self.changed.store(true, Ordering::Release);
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct AudioOutputDevice {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug)]
pub struct AppAudioSession {
    pub key: String,
    pub name: String,
    pub monogram: String,
    pub badge_hex: u32,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
    pub active: bool,
    pub is_system: bool,
}

pub struct AudioEngine {
    enumerator: Option<IMMDeviceEnumerator>,
    _notifier: Option<IMMNotificationClient>,
    device_dirty: Arc<AtomicBool>,

    render_vol: Option<IAudioEndpointVolume>,
    render_vol_cb: Option<IAudioEndpointVolumeCallback>,
    render_meter: Option<IAudioMeterInformation>,
    session_mgr: Option<IAudioSessionManager2>,
    vol_changed_flag: Arc<AtomicBool>,

    mic_vol: Option<IAudioEndpointVolume>,

    /// True when output is a VB-Audio Virtual Cable device:
    /// Virtual cable capture bridges can ignore `IAudioEndpointVolume`, so we mirror
    /// Master Volume & Master Mute cleanly onto every `ISimpleAudioVolume` inside `audiodg.exe`!
    pub is_virtual_cable: bool,
    /// Independent per-app levels `(user_vol, user_muted)` preserved underneath virtual-cable master scaling.
    app_levels: HashMap<String, (f32, bool)>,
    /// Sleeping MTA background worker applying capture mute across all endpoints with 0ms UI latency & 0.0% idle CPU.
    mic_tx: mpsc::Sender<(u64, bool)>,
    /// Monotonic sequence number of latest UI mic mute request.
    mic_req_seq: u64,
    /// Latest request sequence completed by the background mic worker (prevents stale poll bounce on unmute!).
    mic_done_seq: Arc<AtomicU64>,
    /// True when Onyx actively enforces global microphone mute across all capture endpoints.
    mic_mute_override: bool,
    /// Smoothed per-app meter peaks keyed by app key.
    app_peaks: HashMap<String, f32>,
    /// Lightweight PID -> `(key, pretty_name, full_exe_path)` cache.
    pid_cache: HashMap<u32, (String, String, String)>,
    /// Cached high-res native Windows app icons (48x48 premultiplied BGRA) keyed by app key!
    pub app_icons: HashMap<String, IconBuffer>,
    /// Per-key revision counter so replacing an existing shortcut slot always re-uploads to GPU.
    pub app_icon_revs: HashMap<String, u64>,
    /// Tracks keys we already tried to extract icons for so failed lookups aren't retried every frame.
    icon_attempted: HashSet<String>,
    pub icons_version: u64,

    pub volume: f32,
    pub muted: bool,
    pub mic_muted: bool,
    pub active_output_name: String,
    pub active_output_id: String,
    pub outputs: Vec<AudioOutputDevice>,
    pub sessions: Vec<AppAudioSession>,
    pub live_peak: f32,
    pub eq_bars: [f32; 5],
    last_vol_commit: Option<std::time::Instant>,
    last_app_vol_commit: Option<std::time::Instant>,
}

impl AudioEngine {
    /// Offline deterministic audio fixture for headless `--snapshot` visual rendering (zero COM/WASAPI I/O).
    pub fn mock_for_snapshot(mic_muted: bool) -> Self {
        let (mic_tx, _mic_rx) = mpsc::channel();
        Self {
            enumerator: None,
            _notifier: None,
            device_dirty: Arc::new(AtomicBool::new(false)),
            render_vol: None,
            render_vol_cb: None,
            render_meter: None,
            session_mgr: None,
            vol_changed_flag: Arc::new(AtomicBool::new(false)),
            mic_vol: None,
            is_virtual_cable: false,
            app_levels: HashMap::new(),
            mic_tx,
            mic_req_seq: 0,
            mic_done_seq: Arc::new(AtomicU64::new(0)),
            mic_mute_override: mic_muted,
            app_peaks: HashMap::new(),
            pid_cache: HashMap::new(),
            app_icons: HashMap::new(),
            app_icon_revs: HashMap::new(),
            icon_attempted: HashSet::new(),
            icons_version: 0,
            volume: 0.68,
            muted: false,
            mic_muted,
            active_output_name: "Studio Headphones".to_string(),
            active_output_id: "mock-headphones".to_string(),
            outputs: vec![
                AudioOutputDevice {
                    id: "mock-headphones".to_string(),
                    name: "Studio Headphones".to_string(),
                    short_name: "Studio Headphones".to_string(),
                    is_default: true,
                },
                AudioOutputDevice {
                    id: "mock-speakers".to_string(),
                    name: "Studio Monitors (Realtek)".to_string(),
                    short_name: "Studio Monitors".to_string(),
                    is_default: false,
                },
                AudioOutputDevice {
                    id: "mock-dac".to_string(),
                    name: "USB-C Reference DAC".to_string(),
                    short_name: "Reference DAC".to_string(),
                    is_default: false,
                },
            ],
            sessions: vec![
                AppAudioSession {
                    key: "spotify.exe".to_string(),
                    name: "Spotify".to_string(),
                    monogram: "SP".to_string(),
                    badge_hex: 0x1DB954,
                    volume: 0.85,
                    muted: false,
                    peak: 0.62,
                    active: true,
                    is_system: false,
                },
                AppAudioSession {
                    key: "brave.exe".to_string(),
                    name: "Brave".to_string(),
                    monogram: "BR".to_string(),
                    badge_hex: 0xFB542B,
                    volume: 0.72,
                    muted: false,
                    peak: 0.24,
                    active: true,
                    is_system: false,
                },
                AppAudioSession {
                    key: "discord.exe".to_string(),
                    name: "Discord".to_string(),
                    monogram: "DC".to_string(),
                    badge_hex: 0x5865F2,
                    volume: 0.60,
                    muted: false,
                    peak: 0.08,
                    active: false,
                    is_system: false,
                },
                AppAudioSession {
                    key: "__system__".to_string(),
                    name: "System Sounds".to_string(),
                    monogram: "SY".to_string(),
                    badge_hex: 0x64748B,
                    volume: 1.0,
                    muted: false,
                    peak: 0.0,
                    active: false,
                    is_system: true,
                },
            ],
            live_peak: 0.58,
            eq_bars: [0.42, 0.78, 0.91, 0.64, 0.35],
            last_vol_commit: None,
            last_app_vol_commit: None,
        }
    }

    pub fn new() -> Self {
        let device_dirty = Arc::new(AtomicBool::new(true));
        let vol_changed_flag = Arc::new(AtomicBool::new(false));
        let mut enumerator: Option<IMMDeviceEnumerator> = None;
        let mut notifier: Option<IMMNotificationClient> = None;

        unsafe {
            if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                let n: IMMNotificationClient = DeviceChangeNotifier {
                    dirty: Arc::clone(&device_dirty),
                }
                .into();
                let _ = en.RegisterEndpointNotificationCallback(&n);
                enumerator = Some(en);
                notifier = Some(n);
            }
        }

        let mic_done_seq = Arc::new(AtomicU64::new(0));
        let mic_tx = spawn_mic_worker(Arc::clone(&mic_done_seq));

        let mut engine = Self {
            enumerator,
            _notifier: notifier,
            device_dirty,
            render_vol: None,
            render_vol_cb: None,
            render_meter: None,
            session_mgr: None,
            vol_changed_flag,
            mic_vol: None,
            is_virtual_cable: false,
            app_levels: HashMap::new(),
            mic_tx,
            mic_req_seq: 0,
            mic_done_seq,
            mic_mute_override: false,
            app_peaks: HashMap::new(),
            pid_cache: HashMap::new(),
            app_icons: HashMap::new(),
            app_icon_revs: HashMap::new(),
            icon_attempted: HashSet::new(),
            icons_version: 0,
            volume: 1.0,
            muted: false,
            mic_muted: false,
            active_output_name: "Default Audio".to_string(),
            active_output_id: String::new(),
            outputs: Vec::new(),
            sessions: Vec::new(),
            live_peak: 0.0,
            eq_bars: [0.12; 5],
            last_vol_commit: None,
            last_app_vol_commit: None,
        };
        engine.rebind_endpoints();
        engine
    }

    fn detach_render(&mut self) {
        if self.is_virtual_cable && (self.muted || self.volume < 0.99) {
            self.restore_virtual_cable_sessions();
        }
        if let (Some(vol), Some(cb)) = (&self.render_vol, &self.render_vol_cb) {
            unsafe {
                let _ = vol.UnregisterControlChangeNotify(cb);
            }
        }
        self.render_vol = None;
        self.render_vol_cb = None;
        self.render_meter = None;
        self.session_mgr = None;
        self.is_virtual_cable = false;
    }

    fn restore_virtual_cable_sessions(&self) {
        let Some(ref mgr) = self.session_mgr else { return };
        unsafe {
            let Ok(sen) = mgr.GetSessionEnumerator() else { return };
            let count = sen.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctl) = sen.GetSession(i) else { continue };
                let Ok(c2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() else { continue };
                let key = self.session_key_readonly(&c2);
                if let Some(&(uvol, umute)) = self.app_levels.get(&key) {
                    let _ = sv.SetMasterVolume(uvol.clamp(0.0, 1.0), std::ptr::null());
                    let _ = sv.SetMute(umute, std::ptr::null());
                } else {
                    let _ = sv.SetMute(false, std::ptr::null());
                }
            }
        }
    }

    pub fn rebind_endpoints(&mut self) {
        self.device_dirty.store(false, Ordering::Release);
        self.detach_render();
        self.mic_vol = None;
        self.outputs.clear();
        self.sessions.clear();
        self.app_levels.clear();

        let Some(ref en) = self.enumerator else { return };
        unsafe {
            // 1. Default Render endpoint
            if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Ok(id_pw) = dev.GetId() {
                    self.active_output_id = pwstr_to_string(id_pw);
                    CoTaskMemFree(Some(id_pw.0 as *const _));
                }
                self.active_output_name =
                    read_friendly_name(&dev).unwrap_or_else(|| "Speakers".to_string());
                let low = self.active_output_name.to_ascii_lowercase();
                self.is_virtual_cable = low.contains("vb-audio") || low.contains("cable input");

                if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let cb: IAudioEndpointVolumeCallback = VolumeEventCallback {
                        changed: Arc::clone(&self.vol_changed_flag),
                    }
                    .into();
                    let _ = vol.RegisterControlChangeNotify(&cb);
                    self.volume = vol.GetMasterVolumeLevelScalar().unwrap_or(1.0).clamp(0.0, 1.0);
                    self.muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    self.render_vol = Some(vol);
                    self.render_vol_cb = Some(cb);
                }
                self.render_meter = dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok();
                self.session_mgr = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok();
            }

            // 2. Enumerate active playback devices for 1-click output switcher
            if let Ok(col) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
                let count = col.GetCount().unwrap_or(0);
                for i in 0..count {
                    if let Ok(dev) = col.Item(i) {
                        let id = dev
                            .GetId()
                            .ok()
                            .map(|p| {
                                let s = pwstr_to_string(p);
                                CoTaskMemFree(Some(p.0 as *const _));
                                s
                            })
                            .unwrap_or_default();
                        let name = read_friendly_name(&dev).unwrap_or_default();
                        if !id.is_empty() && !name.is_empty() {
                            let short_name = prettify_audio_name(&name);
                            let is_default = id.eq_ignore_ascii_case(&self.active_output_id);
                            self.outputs.push(AudioOutputDevice {
                                id,
                                name,
                                short_name,
                                is_default,
                            });
                        }
                    }
                }
            }

            // 3. Default Capture endpoint (for external mic mute sync)
            if let Ok(mic) = en.GetDefaultAudioEndpoint(eCapture, eConsole) {
                if let Ok(mvol) = mic.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if !self.mic_mute_override
                        && self.mic_done_seq.load(Ordering::Acquire) >= self.mic_req_seq
                    {
                        self.mic_muted = mvol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    }
                    self.mic_vol = Some(mvol);
                }
            }
        }
        if self.mic_mute_override {
            self.enforce_mic_mute_override();
            self.mic_muted = true;
        }
        self.refresh_sessions();
    }

    fn resolve_pid_identity(&mut self, pid: u32) -> (String, String, String) {
        if pid == 0 {
            return (
                "__system__".to_string(),
                "System Sounds".to_string(),
                String::new(),
            );
        }
        if let Some(hit) = self.pid_cache.get(&pid) {
            return hit.clone();
        }
        let (full_path, exe_stem) = unsafe {
            let mut full_out = String::new();
            let mut stem_out = String::new();
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(
                    h,
                    PROCESS_NAME_FORMAT(0),
                    PWSTR(buf.as_mut_ptr()),
                    &mut len,
                )
                .is_ok()
                    && len > 0
                {
                    let full = String::from_utf16_lossy(&buf[..len as usize]);
                    let fname = full.rsplit(['\\', '/']).next().unwrap_or(&full);
                    stem_out = fname
                        .strip_suffix(".exe")
                        .or_else(|| fname.strip_suffix(".EXE"))
                        .unwrap_or(fname)
                        .to_string();
                    full_out = full;
                }
                let _ = CloseHandle(h);
            }
            (full_out, stem_out)
        };
        let res = if exe_stem.is_empty() {
            (format!("pid_{}", pid), format!("App {}", pid), full_path)
        } else {
            let key = normalize_app_key(&exe_stem);
            let name = prettify_app_name(&key, &exe_stem);
            (key, name, full_path)
        };
        if self.pid_cache.len() > 96 {
            self.pid_cache.clear();
        }
        self.pid_cache.insert(pid, res.clone());
        res
    }

    fn ensure_app_icon(&mut self, key: &str, exe_path: &str, wasapi_icon_path: &str) {
        if self.app_icons.contains_key(key) || self.icon_attempted.contains(key) {
            return;
        }
        self.icon_attempted.insert(key.to_string());
        let extracted = if !exe_path.is_empty() {
            extract_exe_icon(exe_path, 0)
                .or_else(|| extract_wasapi_icon_path(wasapi_icon_path))
        } else if !wasapi_icon_path.is_empty() {
            extract_wasapi_icon_path(wasapi_icon_path)
        } else {
            None
        };
        if let Some(buf) = extracted {
            self.app_icons.insert(key.to_string(), buf);
            self.icons_version = self.icons_version.wrapping_add(1);
        }
    }

    /// Injects additional app/file icons (e.g. System Dock & File Shelf) into the shared GPU icon table.
    pub fn register_icon(&mut self, key: String, buf: IconBuffer) {
        if !self.app_icons.contains_key(&key) {
            self.app_icons.insert(key.clone(), buf);
            self.app_icon_revs.insert(key, 1);
            self.icons_version = self.icons_version.wrapping_add(1);
        }
    }

    /// Inserts or replaces an icon for `key` (used for customizable quick-launch dock slots)
    /// and advances its per-key revision so the GPU texture cache always re-uploads immediately.
    pub fn set_icon(&mut self, key: String, buf: IconBuffer) {
        self.app_icons.insert(key.clone(), buf);
        let rev = self.app_icon_revs.entry(key).or_insert(0);
        *rev = rev.wrapping_add(1).max(1);
        self.icons_version = self.icons_version.wrapping_add(1);
    }

    /// Removes a cached icon (e.g. when a quick-launch app slot is cleared).
    pub fn remove_icon(&mut self, key: &str) {
        let removed = self.app_icons.remove(key).is_some();
        self.app_icon_revs.remove(key);
        if removed {
            self.icons_version = self.icons_version.wrapping_add(1);
        }
    }

    fn session_key_readonly(&self, c2: &IAudioSessionControl2) -> String {
        unsafe {
            if c2.IsSystemSoundsSession() == S_OK {
                return "__system__".to_string();
            }
            let pid = c2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                return "__system__".to_string();
            }
            if let Some((k, _, _)) = self.pid_cache.get(&pid) {
                return k.clone();
            }
            format!("pid_{}", pid)
        }
    }

    /// Enumerates all live WASAPI per-app audio sessions on the default output device,
    /// groups multi-stream apps (e.g. Brave tabs, Discord voice+UI), updates live peaks,
    /// and guarantees Master Volume/Mute works on VB-Audio Virtual Cable!
    pub fn refresh_sessions(&mut self) {
        let Some(mgr) = self.session_mgr.clone() else {
            self.sessions.clear();
            return;
        };

        struct GroupAcc {
            name: String,
            is_system: bool,
            active: bool,
            wasapi_vol: f32,
            wasapi_muted: bool,
            raw_peak: f32,
            svs: Vec<ISimpleAudioVolume>,
        }

        let mut groups: HashMap<String, GroupAcc> = HashMap::new();

        unsafe {
            let Ok(sen) = mgr.GetSessionEnumerator() else { return };
            let count = sen.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctl) = sen.GetSession(i) else { continue };
                let state = ctl.GetState().unwrap_or(AudioSessionStateExpired);
                if state == AudioSessionStateExpired {
                    continue;
                }
                let Ok(c2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() else { continue };

                let is_sys = c2.IsSystemSoundsSession() == S_OK;
                let pid = c2.GetProcessId().unwrap_or(0);
                let (key, name, exe_path) = if is_sys || pid == 0 {
                    (
                        "__system__".to_string(),
                        "System Sounds".to_string(),
                        String::new(),
                    )
                } else {
                    self.resolve_pid_identity(pid)
                };
                if key == "onyx" {
                    continue;
                }
                if !is_sys && pid != 0 && !self.app_icons.contains_key(&key) && !self.icon_attempted.contains(&key) {
                    let wasapi_ico = ctl
                        .GetIconPath()
                        .ok()
                        .map(|p| {
                            let s = pwstr_to_string(p);
                            CoTaskMemFree(Some(p.0 as *const _));
                            s
                        })
                        .unwrap_or_default();
                    self.ensure_app_icon(&key, &exe_path, &wasapi_ico);
                }

                let wvol = sv.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0);
                let wmute = sv.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let active = state == AudioSessionStateActive;
                let peak = ctl
                    .cast::<IAudioMeterInformation>()
                    .ok()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);

                let entry = groups.entry(key).or_insert_with(|| GroupAcc {
                    name,
                    is_system: is_sys || pid == 0,
                    active,
                    wasapi_vol: wvol,
                    wasapi_muted: wmute,
                    raw_peak: peak,
                    svs: Vec::new(),
                });
                entry.active |= active;
                if peak > entry.raw_peak {
                    entry.raw_peak = peak;
                }
                if active {
                    entry.wasapi_vol = wvol;
                    entry.wasapi_muted = wmute;
                }
                entry.svs.push(sv);
            }
        }

        let mut list: Vec<AppAudioSession> = Vec::with_capacity(groups.len());
        let master_vol = self.volume.clamp(0.0, 1.0);
        let master_muted = self.muted;
        let virt = self.is_virtual_cable;

        for (key, g) in groups {
            let (user_vol, user_muted) = if virt {
                let entry = self.app_levels.entry(key.clone()).or_insert_with(|| {
                    let init_v = if master_vol > 0.05 {
                        (g.wasapi_vol / master_vol).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let init_m = if master_muted { false } else { g.wasapi_muted };
                    (init_v, init_m)
                });
                let (uv, um) = *entry;
                let eff_vol = (uv * master_vol).clamp(0.0, 1.0);
                let eff_mute = um || master_muted;

                // Ensure every stream in this app group (including newly opened tabs/apps!) obeys Master * App!
                unsafe {
                    for sv in &g.svs {
                        let cur_v = sv.GetMasterVolume().unwrap_or(eff_vol);
                        let cur_m = sv.GetMute().map(|b| b.as_bool()).unwrap_or(eff_mute);
                        if (cur_v - eff_vol).abs() > 0.015 {
                            let _ = sv.SetMasterVolume(eff_vol, std::ptr::null());
                        }
                        if cur_m != eff_mute {
                            let _ = sv.SetMute(eff_mute, std::ptr::null());
                        }
                    }
                }
                (uv, um)
            } else {
                self.app_levels
                    .insert(key.clone(), (g.wasapi_vol, g.wasapi_muted));
                (g.wasapi_vol, g.wasapi_muted)
            };

            let eff_audible = !user_muted && !master_muted && user_vol > 0.005 && master_vol > 0.005;
            let visual_peak = if eff_audible && g.raw_peak > 0.003 {
                (g.raw_peak * user_vol * master_vol).powf(0.55).clamp(0.06, 1.0)
            } else {
                0.0
            };
            let prev_p = self.app_peaks.get(&key).copied().unwrap_or(0.0);
            let smooth_p = prev_p * 0.55 + visual_peak * 0.45;
            self.app_peaks.insert(key.clone(), smooth_p);

            let (monogram, badge_hex) = app_badge_style(&key, &g.name, g.is_system);
            list.push(AppAudioSession {
                key,
                name: g.name,
                monogram,
                badge_hex,
                volume: user_vol,
                muted: user_muted,
                peak: smooth_p,
                active: g.active,
                is_system: g.is_system,
            });
        }

        // Clean deterministic ordering:
        // 1. Active non-system apps (alphabetical)
        // 2. Inactive non-system apps (alphabetical)
        // 3. System Sounds at the end
        list.sort_by(|a, b| {
            a.is_system
                .cmp(&b.is_system)
                .then_with(|| b.active.cmp(&a.active))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });

        self.sessions = list;
    }

    /// Ultra-light 30Hz peak meter update ONLY for currently listed mixer apps (zero icon/path churn!).
    pub fn sample_session_peaks(&mut self) {
        if self.sessions.is_empty() {
            return;
        }
        let Some(mgr) = self.session_mgr.clone() else { return };
        let mut peaks: HashMap<String, f32> = HashMap::with_capacity(self.sessions.len());
        unsafe {
            let Ok(sen) = mgr.GetSessionEnumerator() else { return };
            let count = sen.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctl) = sen.GetSession(i) else { continue };
                let state = ctl.GetState().unwrap_or(AudioSessionStateExpired);
                if state != AudioSessionStateActive {
                    continue;
                }
                let Ok(c2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let key = self.session_key_readonly(&c2);
                let pk = ctl
                    .cast::<IAudioMeterInformation>()
                    .ok()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                let e = peaks.entry(key).or_insert(0.0);
                if pk > *e {
                    *e = pk;
                }
            }
        }
        let master_vol = self.volume.clamp(0.0, 1.0);
        let master_muted = self.muted;
        for s in &mut self.sessions {
            let raw = peaks.get(&s.key).copied().unwrap_or(0.0);
            let audible = !s.muted && !master_muted && s.volume > 0.005 && master_vol > 0.005;
            let visual = if audible && raw > 0.003 {
                (raw * s.volume * master_vol).powf(0.55).clamp(0.05, 1.0)
            } else {
                0.0
            };
            s.peak = s.peak * 0.52 + visual * 0.48;
            self.app_peaks.insert(s.key.clone(), s.peak);
        }
    }

    /// Re-enforces global mic mute override asynchronously on the sleeping MTA mic worker
    /// so apps/games/Discord cannot unmute a capture endpoint behind your back (0ms UI latency!).
    pub fn enforce_mic_mute_override(&mut self) {
        if self.mic_mute_override && self.mic_done_seq.load(Ordering::Acquire) >= self.mic_req_seq {
            self.mic_req_seq = self.mic_req_seq.wrapping_add(1);
            let _ = self.mic_tx.send((self.mic_req_seq, true));
            self.mic_muted = true;
        }
    }

    fn apply_master_to_all_sessions(&mut self) {
        if !self.is_virtual_cable {
            return;
        }
        let Some(mgr) = self.session_mgr.clone() else { return };
        let master_vol = self.volume.clamp(0.0, 1.0);
        let master_muted = self.muted;
        unsafe {
            let Ok(sen) = mgr.GetSessionEnumerator() else { return };
            let count = sen.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctl) = sen.GetSession(i) else { continue };
                let state = ctl.GetState().unwrap_or(AudioSessionStateExpired);
                if state == AudioSessionStateExpired {
                    continue;
                }
                let Ok(c2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() else { continue };
                let is_sys = c2.IsSystemSoundsSession() == S_OK;
                let pid = c2.GetProcessId().unwrap_or(0);
                let key = if is_sys || pid == 0 {
                    "__system__".to_string()
                } else {
                    self.resolve_pid_identity(pid).0
                };
                let (uv, um) = self.app_levels.get(&key).copied().unwrap_or((1.0, false));
                let eff_vol = (uv * master_vol).clamp(0.0, 1.0);
                let eff_mute = um || master_muted;
                let _ = sv.SetMasterVolume(eff_vol, std::ptr::null());
                let _ = sv.SetMute(eff_mute, std::ptr::null());
            }
        }
    }

    pub fn set_app_volume(&mut self, key: &str, level: f32) {
        self.set_app_volume_throttled(key, level, true);
    }

    /// Zero-lag slider drag setter: updates visual level instantaneously (0.001ms) and
    /// throttles COM session enumeration/writes to ~36Hz during drag (`force_commit = false`),
    /// flushing exact final value immediately on click/release (`force_commit = true`).
    pub fn set_app_volume_throttled(&mut self, key: &str, level: f32, force_commit: bool) {
        let clamped = level.clamp(0.0, 1.0);
        let entry = self
            .app_levels
            .entry(key.to_string())
            .or_insert((clamped, false));
        entry.0 = clamped;
        if clamped > 0.005 {
            entry.1 = false;
        }
        let user_muted = entry.1;

        if let Some(s) = self.sessions.iter_mut().find(|s| s.key == key) {
            s.volume = clamped;
            s.muted = user_muted;
        }

        if !force_commit
            && self
                .last_app_vol_commit
                .map(|t| t.elapsed() < std::time::Duration::from_millis(26))
                .unwrap_or(false)
        {
            return;
        }
        self.last_app_vol_commit = Some(std::time::Instant::now());

        let eff_vol = if self.is_virtual_cable {
            (clamped * self.volume).clamp(0.0, 1.0)
        } else {
            clamped
        };
        let eff_mute = if self.is_virtual_cable {
            user_muted || self.muted
        } else {
            user_muted
        };

        if let Some(mgr) = self.session_mgr.clone() {
            unsafe {
                if let Ok(sen) = mgr.GetSessionEnumerator() {
                    let count = sen.GetCount().unwrap_or(0);
                    for i in 0..count {
                        let Ok(ctl) = sen.GetSession(i) else { continue };
                        let Ok(c2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                        let is_sys = c2.IsSystemSoundsSession() == S_OK;
                        let pid = c2.GetProcessId().unwrap_or(0);
                        let skey = if is_sys || pid == 0 {
                            "__system__".to_string()
                        } else {
                            self.resolve_pid_identity(pid).0
                        };
                        if skey == key {
                            if let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() {
                                let _ = sv.SetMasterVolume(eff_vol, std::ptr::null());
                                let _ = sv.SetMute(eff_mute, std::ptr::null());
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn toggle_app_mute(&mut self, key: &str) {
        let entry = self
            .app_levels
            .entry(key.to_string())
            .or_insert((1.0, false));
        entry.1 = !entry.1;
        let user_muted = entry.1;
        let user_vol = entry.0;

        let eff_mute = if self.is_virtual_cable {
            user_muted || self.muted
        } else {
            user_muted
        };
        let eff_vol = if self.is_virtual_cable {
            (user_vol * self.volume).clamp(0.0, 1.0)
        } else {
            user_vol
        };

        if let Some(mgr) = self.session_mgr.clone() {
            unsafe {
                if let Ok(sen) = mgr.GetSessionEnumerator() {
                    let count = sen.GetCount().unwrap_or(0);
                    for i in 0..count {
                        let Ok(ctl) = sen.GetSession(i) else { continue };
                        let Ok(c2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                        let is_sys = c2.IsSystemSoundsSession() == S_OK;
                        let pid = c2.GetProcessId().unwrap_or(0);
                        let skey = if is_sys || pid == 0 {
                            "__system__".to_string()
                        } else {
                            self.resolve_pid_identity(pid).0
                        };
                        if skey == key {
                            if let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() {
                                let _ = sv.SetMasterVolume(eff_vol, std::ptr::null());
                                let _ = sv.SetMute(eff_mute, std::ptr::null());
                            }
                        }
                    }
                }
            }
        }

        if let Some(s) = self.sessions.iter_mut().find(|s| s.key == key) {
            s.muted = user_muted;
            if user_muted {
                s.peak = 0.0;
            }
        }
    }

    /// Returns `true` if volume or mute changed externally (keyboard keys, headset wheel, Windows mixer) -> triggers Volume OSD!
    pub fn poll_events(&mut self) -> bool {
        if self.device_dirty.swap(false, Ordering::AcqRel) {
            self.rebind_endpoints();
        }
        let external = self.vol_changed_flag.swap(false, Ordering::AcqRel);
        if external {
            if let Some(ref vol) = self.render_vol {
                unsafe {
                    match (vol.GetMasterVolumeLevelScalar(), vol.GetMute()) {
                        (Ok(v), Ok(m)) => {
                            self.volume = v.clamp(0.0, 1.0);
                            self.muted = m.as_bool();
                            if self.is_virtual_cable {
                                self.apply_master_to_all_sessions();
                            }
                            return true;
                        }
                        _ => {
                            self.rebind_endpoints();
                            return true;
                        }
                    }
                }
            }
        }
        if self.mic_mute_override {
            self.mic_muted = true;
        } else if self.mic_done_seq.load(Ordering::Acquire) >= self.mic_req_seq {
            if let Some(ref mic) = self.mic_vol {
                unsafe {
                    if let Ok(m) = mic.GetMute() {
                        let next_m = m.as_bool();
                        if next_m != self.mic_muted {
                            self.mic_muted = next_m;
                        }
                    }
                }
            }
        }
        false
    }

    /// Reads real WASAPI audio peak level (`0.0..=1.0`) — preferring the tracked media app's
    /// real per-app peak when provided — and smoothly shapes 5 authentic reactive equalizer bars
    /// (zero fake sine-wave movement on silence!).
    pub fn sample_live_meter(&mut self, is_playing: bool, tracked_app_peak: Option<f32>, phase: f32) {
        let mut raw_peak = 0.0_f32;
        if !self.muted && self.volume > 0.005 && is_playing {
            if let Some(app_p) = tracked_app_peak {
                raw_peak = (app_p * self.volume).clamp(0.0, 1.0);
            } else if let Some(ref meter) = self.render_meter {
                unsafe {
                    if let Ok(p) = meter.GetPeakValue() {
                        raw_peak = (p * self.volume).clamp(0.0, 1.0);
                    }
                }
            }
        }
        let visual = if self.muted || self.volume <= 0.005 || !is_playing {
            0.0
        } else if raw_peak > 0.003 {
            raw_peak.powf(0.52).clamp(0.10, 1.0)
        } else {
            // Genuine silence / buffering -> let bars settle cleanly instead of faking EQ!
            0.0
        };
        self.live_peak = self.live_peak * 0.52 + visual * 0.48;

        let weights = [0.72_f32, 0.96, 1.0, 0.88, 0.68];
        let speeds = [1.8_f32, 2.4, 1.5, 2.8, 2.0];
        for i in 0..5 {
            let target = if self.live_peak < 0.025 {
                0.08
            } else {
                let mod_wave =
                    0.58 + 0.42 * ((phase * speeds[i] + i as f32 * 1.25).sin() * 0.5 + 0.5);
                (self.live_peak * weights[i] * mod_wave).clamp(0.10, 1.0)
            };
            self.eq_bars[i] = self.eq_bars[i] * 0.54 + target * 0.46;
        }
    }

    pub fn set_volume(&mut self, level: f32) {
        self.set_volume_throttled(level, true);
    }

    /// Zero-lag master volume drag setter: updates UI volume instantaneously (0.001ms) and
    /// throttles COM + VB-Cable per-session updates to ~36Hz during drag (`force_commit = false`),
    /// flushing exact final value immediately on click/release (`force_commit = true`).
    pub fn set_volume_throttled(&mut self, level: f32, force_commit: bool) {
        let clamped = level.clamp(0.0, 1.0);
        let was_muted = self.muted;
        self.volume = clamped;
        if clamped > 0.005 {
            self.muted = false;
        }
        self.vol_changed_flag.store(false, Ordering::Release);

        if !force_commit
            && !was_muted
            && self
                .last_vol_commit
                .map(|t| t.elapsed() < std::time::Duration::from_millis(26))
                .unwrap_or(false)
        {
            return;
        }
        self.last_vol_commit = Some(std::time::Instant::now());

        if self.device_dirty.swap(false, Ordering::AcqRel) {
            self.rebind_endpoints();
        }
        if let Some(ref vol) = self.render_vol {
            unsafe {
                if vol.SetMasterVolumeLevelScalar(clamped, std::ptr::null()).is_err() {
                    self.rebind_endpoints();
                } else if clamped > 0.005 && was_muted {
                    let _ = vol.SetMute(false, std::ptr::null());
                }
            }
        }
        if self.is_virtual_cable {
            self.apply_master_to_all_sessions();
        }
        self.vol_changed_flag.store(false, Ordering::Release);
    }

    pub fn adjust_volume(&mut self, delta: f32) {
        self.set_volume((self.volume + delta).clamp(0.0, 1.0));
    }

    pub fn toggle_mute(&mut self) {
        if self.device_dirty.swap(false, Ordering::AcqRel) {
            self.rebind_endpoints();
        }
        let next = !self.muted;
        if let Some(ref vol) = self.render_vol {
            unsafe {
                if vol.SetMute(next, std::ptr::null()).is_err() {
                    self.rebind_endpoints();
                    if let Some(ref v2) = self.render_vol {
                        let _ = v2.SetMute(next, std::ptr::null());
                    }
                }
            }
        }
        self.muted = next;
        if self.is_virtual_cable {
            self.apply_master_to_all_sessions();
        }
        self.vol_changed_flag.store(false, Ordering::Release);
    }

    pub fn toggle_mic_mute(&mut self) {
        let next = !self.mic_muted;
        self.mic_mute_override = next;
        self.mic_muted = next;
        self.mic_req_seq = self.mic_req_seq.wrapping_add(1);
        // Dispatch immediately to sleeping MTA mic worker (0.001ms UI click, never stalls on Bluetooth/USB endpoints!)
        let _ = self.mic_tx.send((self.mic_req_seq, next));
    }

    /// Cycle to the next active Windows playback device (e.g. Headphones <-> Speakers / Monitor).
    pub fn cycle_output_device(&mut self) -> Option<String> {
        if self.outputs.len() < 2 {
            self.rebind_endpoints();
        }
        if self.outputs.len() < 2 {
            return None;
        }
        let cur_idx = self.outputs.iter().position(|o| o.is_default).unwrap_or(0);
        let next_idx = (cur_idx + 1) % self.outputs.len();
        let target_id = self.outputs[next_idx].id.clone();
        let target_short = self.outputs[next_idx].short_name.clone();

        unsafe {
            if let Ok(policy) = CoCreateInstance::<_, IPolicyConfig>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) {
                let wide: Vec<u16> = target_id.encode_utf16().chain(std::iter::once(0)).collect();
                let pcw = PCWSTR(wide.as_ptr());
                let _ = policy.set_default_endpoint(pcw, eConsole);
                let _ = policy.set_default_endpoint(pcw, eMultimedia);
            }
        }
        self.rebind_endpoints();
        Some(target_short)
    }

    #[allow(dead_code)]
    pub fn short_active_output(&self) -> String {
        prettify_audio_name(&self.active_output_name)
    }

    #[allow(dead_code)]
    pub fn active_output_kind(&self) -> &'static str {
        let low = self.active_output_name.to_ascii_lowercase();
        if low.contains("cable") || low.contains("vb-audio") || low.contains("voicemeeter") || low.contains("virtual") {
            "Virtual"
        } else if low.contains("bluetooth") || low.contains("airpods") || low.contains("buds") || low.contains("bose") || low.contains("sony wh") {
            "Bluetooth"
        } else if low.contains("headphone") || low.contains("headset") || low.contains("crusher") || low.contains("earphone") || low.contains("hyperx") || low.contains("steelseries") || low.contains("razer") || low.contains("logitech") {
            "Headset"
        } else if low.contains("nvidia") || low.contains("hdmi") || low.contains("displayport") || low.contains("monitor") || low.contains("amd high definition") {
            "Display"
        } else {
            "Speakers"
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.detach_render();
        if let (Some(en), Some(n)) = (&self.enumerator, &self._notifier) {
            unsafe {
                let _ = en.UnregisterEndpointNotificationCallback(n);
            }
        }
    }
}

fn normalize_app_key(stem: &str) -> String {
    let low = stem.to_ascii_lowercase();
    if low.starts_with("discord") {
        "discord".to_string()
    } else if low.starts_with("rustystreams") {
        "rustystreams".to_string()
    } else if low.starts_with("stremio") {
        "stremio".to_string()
    } else if low.starts_with("steam") {
        "steam".to_string()
    } else if low.contains("brave") {
        "brave".to_string()
    } else if low.contains("spotify") {
        "spotify".to_string()
    } else {
        low
    }
}

fn prettify_app_name(key: &str, raw_stem: &str) -> String {
    match key {
        "brave" => "Brave".into(),
        "discord" => "Discord".into(),
        "rustystreams" => "RustyStreams".into(),
        "stremio" => "Stremio".into(),
        "spotify" => "Spotify".into(),
        "steam" => "Steam".into(),
        "chrome" => "Chrome".into(),
        "msedge" => "Edge".into(),
        "firefox" => "Firefox".into(),
        "mpv" => "mpv".into(),
        "vlc" => "VLC".into(),
        "obs64" | "obs" => "OBS Studio".into(),
        "wallpaper64" | "wallpaper32" => "Wallpaper Engine".into(),
        "rainbowsix" | "rainbowsix_be" => "Rainbow Six".into(),
        "valorant-win64-shipping" | "valorant" => "VALORANT".into(),
        "cs2" => "CS2".into(),
        _ => {
            let mut chars = raw_stem.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().to_string() + chars.as_str(),
                None => "App".into(),
            }
        }
    }
}

fn app_badge_style(key: &str, name: &str, is_system: bool) -> (String, u32) {
    if is_system {
        return ("SY".into(), 0x64748B);
    }
    match key {
        "brave" => ("BR".into(), 0xFB542B),
        "discord" => ("DC".into(), 0x5865F2),
        "stremio" => ("ST".into(), 0x8A5AAB),
        "spotify" => ("SP".into(), 0x1DB954),
        "steam" => ("SM".into(), 0x3B82F6),
        "chrome" => ("CH".into(), 0x4285F4),
        "mpv" => ("MP".into(), 0x8B5CF6),
        "vlc" => ("VL".into(), 0xF97316),
        _ => {
            let mono: String = name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(2)
                .collect::<String>()
                .to_ascii_uppercase();
            (if mono.is_empty() { "AP".into() } else { mono }, 0x6366F1)
        }
    }
}

unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.0.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.0.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len))
}

unsafe fn read_friendly_name(dev: &windows::Win32::Media::Audio::IMMDevice) -> Option<String> {
    let store = dev.OpenPropertyStore(STGM_READ).ok()?;
    let pv = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
    let s = pv.to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

pub fn prettify_audio_name(full: &str) -> String {
    let low = full.to_ascii_lowercase();
    if low.contains("realtek") && !low.contains("headphone") && !low.contains("headset") {
        return "Speakers".into();
    }
    let mut base = full.split('(').next().unwrap_or(full).trim();
    // Strip ugly Windows numeric enumeration prefixes like "2- " or "3- "
    if base.len() > 3 {
        let bytes = base.as_bytes();
        if bytes[0].is_ascii_digit() && bytes[1] == b'-' && bytes[2] == b' ' {
            base = base[3..].trim();
        }
    }
    // Strip noisy driver suffixes
    for suffix in [
        " High Definition Audio",
        " Audio Device",
        " Stereo",
        " Hands-Free",
    ] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            base = stripped.trim();
        }
    }
    if base.is_empty() {
        full.trim().to_string()
    } else {
        base.to_string()
    }
}

/// Spawns a sleeping MTA background worker that enforces global capture-endpoint mute/unmute
/// across all active Windows microphones with 0ms UI click latency and 0.0% idle CPU.
fn spawn_mic_worker(done_seq: Arc<AtomicU64>) -> mpsc::Sender<(u64, bool)> {
    let (tx, rx) = mpsc::channel::<(u64, bool)>();
    let _ = std::thread::Builder::new()
        .name("onyx-mic-worker".into())
        .spawn(move || unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let enumerator: Option<IMMDeviceEnumerator> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            let mut saved_mutes: HashMap<String, bool> = HashMap::new();

            while let Ok((mut seq, mut mute)) = rx.recv() {
                // Coalesce rapid double-clicks cleanly into the latest requested state
                while let Ok((newer_seq, newer_mute)) = rx.try_recv() {
                    seq = newer_seq;
                    mute = newer_mute;
                }
                if let Some(ref en) = enumerator {
                    let default_cap_id = en
                        .GetDefaultAudioEndpoint(eCapture, eConsole)
                        .ok()
                        .and_then(|d| {
                            d.GetId().ok().map(|p| {
                                let s = pwstr_to_string(p);
                                CoTaskMemFree(Some(p.0 as *const _));
                                s
                            })
                        })
                        .unwrap_or_default();

                    if let Ok(col) = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) {
                        let count = col.GetCount().unwrap_or(0);
                        for i in 0..count {
                            let Ok(dev) = col.Item(i) else { continue };
                            let id = dev
                                .GetId()
                                .ok()
                                .map(|p| {
                                    let s = pwstr_to_string(p);
                                    CoTaskMemFree(Some(p.0 as *const _));
                                    s
                                })
                                .unwrap_or_default();
                            let is_default = !default_cap_id.is_empty()
                                && id.eq_ignore_ascii_case(&default_cap_id);

                            if let Ok(ep_vol) =
                                dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                            {
                                if mute {
                                    if !id.is_empty() && !saved_mutes.contains_key(&id) {
                                        let prev =
                                            ep_vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                                        saved_mutes.insert(id.clone(), prev);
                                    }
                                    let _ = ep_vol.SetMute(true, std::ptr::null());
                                } else {
                                    let restore_muted = if is_default {
                                        false
                                    } else {
                                        saved_mutes.get(&id).copied().unwrap_or(false)
                                    };
                                    let _ = ep_vol.SetMute(restore_muted, std::ptr::null());
                                }
                            }
                        }
                    }
                    if !mute {
                        saved_mutes.clear();
                    }
                }
                done_seq.store(seq, Ordering::Release);
            }

            drop(enumerator);
            if com_ok {
                CoUninitialize();
            }
        });
    tx
}
