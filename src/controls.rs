//! Native pure-Rust Quick Controls engine:
//! - Monitor brightness via DDC/CI (`dxva2.dll` dynamically loaded) + laptop LCD fallback (`\\.\LCD`)
//! - Live Wi-Fi SSID via `wlanapi.dll` + native WinRT Radio toggles for Wi-Fi & Bluetooth
//! - Windows Night Light state reader + settings launcher
//!
//! All hardware/WinRT calls run off the UI thread with instant optimistic UI updates.

use std::ffi::c_void;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{w, HSTRING, PCSTR, PCWSTR};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Foundation::{CloseHandle, FreeLibrary, BOOL, HANDLE, HMODULE, HWND, POINT};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, HMONITOR, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

struct DllGuard(HMODULE);
impl Drop for DllGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeLibrary(self.0);
        }
    }
}
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone, Debug)]
pub struct ControlsSnapshot {
    pub brightness_pct: u8,
    pub brightness_supported: bool,
    pub wifi_on: bool,
    pub wifi_available: bool,
    pub wifi_ssid: String,
    pub bluetooth_on: bool,
    pub bluetooth_available: bool,
    pub night_light_on: bool,
}

impl Default for ControlsSnapshot {
    fn default() -> Self {
        Self {
            brightness_pct: 80,
            brightness_supported: true,
            wifi_on: true,
            wifi_available: true,
            wifi_ssid: "Wi-Fi".to_string(),
            bluetooth_on: false,
            bluetooth_available: true,
            night_light_on: false,
        }
    }
}

enum ControlsCmd {
    Refresh,
    SetBrightness(u8),
    ToggleWifi,
    ToggleBluetooth,
    ToggleNightLight,
}

pub struct ControlsEngine {
    shared: Arc<Mutex<ControlsSnapshot>>,
    tx: Sender<ControlsCmd>,
    last_refresh: Instant,
}

impl ControlsEngine {
    pub fn new() -> Self {
        let shared = Arc::new(Mutex::new(ControlsSnapshot::default()));
        let worker_shared = Arc::clone(&shared);
        let (tx, rx) = mpsc::channel::<ControlsCmd>();

        let _ = thread::Builder::new()
            .name("onyx-controls".to_string())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                refresh_all(&worker_shared);

                while let Ok(first) = rx.recv() {
                    let mut want_refresh = false;
                    let mut pending_bright: Option<u8> = None;
                    let mut do_wifi = false;
                    let mut do_bt = false;
                    let mut do_nl = false;

                    let mut handle_cmd = |cmd: ControlsCmd| match cmd {
                        ControlsCmd::Refresh => want_refresh = true,
                        ControlsCmd::SetBrightness(p) => pending_bright = Some(p),
                        ControlsCmd::ToggleWifi => do_wifi = true,
                        ControlsCmd::ToggleBluetooth => do_bt = true,
                        ControlsCmd::ToggleNightLight => do_nl = true,
                    };

                    handle_cmd(first);
                    // Drain bursts so slider drags coalesce to the latest value
                    while let Ok(more) = rx.try_recv() {
                        handle_cmd(more);
                    }

                    if let Some(pct) = pending_bright {
                        let ok = set_brightness_hardware(pct);
                        if let Ok(mut s) = worker_shared.lock() {
                            s.brightness_pct = pct;
                            if ok {
                                s.brightness_supported = true;
                            }
                        }
                    }
                    if do_wifi {
                        if !toggle_radio(RadioKind::WiFi) {
                            open_uri("ms-settings:network-wifi");
                        }
                        thread::sleep(Duration::from_millis(180));
                        want_refresh = true;
                    }
                    if do_bt {
                        if !toggle_radio(RadioKind::Bluetooth) {
                            open_uri("ms-settings:bluetooth");
                        }
                        thread::sleep(Duration::from_millis(180));
                        want_refresh = true;
                    }
                    if do_nl {
                        open_uri("ms-settings:nightlight");
                        want_refresh = true;
                    }
                    if want_refresh {
                        refresh_all(&worker_shared);
                    }
                }
            });

        Self {
            shared,
            tx,
            last_refresh: Instant::now(),
        }
    }

    pub fn snapshot(&self) -> ControlsSnapshot {
        self.shared
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn poll_if_due(&mut self, force: bool) {
        if force || self.last_refresh.elapsed() >= Duration::from_secs(4) {
            self.last_refresh = Instant::now();
            let _ = self.tx.send(ControlsCmd::Refresh);
        }
    }

    pub fn set_brightness(&self, pct: u8) {
        let p = pct.min(100);
        if let Ok(mut s) = self.shared.lock() {
            s.brightness_pct = p;
        }
        let _ = self.tx.send(ControlsCmd::SetBrightness(p));
    }

    pub fn toggle_wifi(&self) {
        if let Ok(mut s) = self.shared.lock() {
            s.wifi_on = !s.wifi_on;
        }
        let _ = self.tx.send(ControlsCmd::ToggleWifi);
    }

    pub fn toggle_bluetooth(&self) {
        if let Ok(mut s) = self.shared.lock() {
            s.bluetooth_on = !s.bluetooth_on;
        }
        let _ = self.tx.send(ControlsCmd::ToggleBluetooth);
    }

    pub fn open_wifi_flyout(&self) {
        open_uri("ms-availablenetworks:");
    }

    pub fn open_bluetooth_settings(&self) {
        open_uri("ms-settings:bluetooth");
    }

    pub fn open_night_light(&self) {
        let _ = self.tx.send(ControlsCmd::ToggleNightLight);
    }
}

fn open_uri(uri: &str) {
    let uri_owned = uri.to_string();
    thread::spawn(move || {
        let h = HSTRING::from(uri_owned);
        unsafe {
            let _ = ShellExecuteW(
                HWND::default(),
                w!("open"),
                &h,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    });
}

fn refresh_all(shared: &Arc<Mutex<ControlsSnapshot>>) {
    let bright = read_brightness_hardware();
    let (wifi_avail, wifi_on, bt_avail, bt_on) = read_radios();
    let ssid = if wifi_on {
        read_wifi_ssid().unwrap_or_else(|| "Wi-Fi".to_string())
    } else {
        "Wi-Fi".to_string()
    };
    let nl = read_night_light_enabled();

    if let Ok(mut s) = shared.lock() {
        if let Some(b) = bright {
            s.brightness_pct = b;
            s.brightness_supported = true;
        } else {
            s.brightness_supported = false;
        }
        s.wifi_available = wifi_avail;
        s.wifi_on = wifi_on;
        s.wifi_ssid = ssid;
        s.bluetooth_available = bt_avail;
        s.bluetooth_on = bt_on;
        s.night_light_on = nl;
    }
}

// -----------------------------------------------------------------------------
// WinRT Radio Status & Toggle (Wi-Fi + Bluetooth)
// -----------------------------------------------------------------------------
fn read_radios() -> (bool, bool, bool, bool) {
    let Ok(op) = Radio::GetRadiosAsync() else {
        return (true, true, false, false);
    };
    let Ok(radios) = op.get() else {
        return (true, true, false, false);
    };
    let mut wifi_avail = false;
    let mut wifi_on = false;
    let mut bt_avail = false;
    let mut bt_on = false;

    for r in radios {
        let Ok(kind) = r.Kind() else { continue };
        let on = r.State().ok() == Some(RadioState::On);
        if kind == RadioKind::WiFi {
            wifi_avail = true;
            if on {
                wifi_on = true;
            }
        } else if kind == RadioKind::Bluetooth {
            bt_avail = true;
            if on {
                bt_on = true;
            }
        }
    }
    (wifi_avail, wifi_on, bt_avail, bt_on)
}

fn toggle_radio(target_kind: RadioKind) -> bool {
    let Ok(op) = Radio::GetRadiosAsync() else {
        return false;
    };
    let Ok(radios) = op.get() else {
        return false;
    };
    let mut toggled = false;
    for r in radios {
        if r.Kind().ok() == Some(target_kind) {
            let cur = r.State().ok().unwrap_or(RadioState::Off);
            let next = if cur == RadioState::On {
                RadioState::Off
            } else {
                RadioState::On
            };
            if let Ok(set_op) = r.SetStateAsync(next) {
                if set_op.get().is_ok() {
                    toggled = true;
                }
            }
        }
    }
    toggled
}

// -----------------------------------------------------------------------------
// Wi-Fi Connected SSID via dynamically loaded `wlanapi.dll` (zero shell spawns)
// -----------------------------------------------------------------------------
#[repr(C)]
struct GuidRaw {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct WlanInterfaceInfo {
    guid: GuidRaw,
    desc: [u16; 256],
    state: u32,
}

#[repr(C)]
struct WlanInterfaceInfoList {
    num_items: u32,
    index: u32,
    items: [WlanInterfaceInfo; 1],
}

#[repr(C)]
struct Dot11Ssid {
    len: u32,
    ssid: [u8; 32],
}

#[repr(C)]
struct WlanAssociationAttributes {
    dot11_ssid: Dot11Ssid,
    _rest: [u8; 64],
}

#[repr(C)]
struct WlanConnectionAttributes {
    state: u32,
    mode: u32,
    profile_name: [u16; 256],
    assoc: WlanAssociationAttributes,
}

fn read_wifi_ssid() -> Option<String> {
    unsafe {
        let _dll = DllGuard(LoadLibraryW(w!("wlanapi.dll")).ok()?);
        let hmod = _dll.0;
        type FnOpen = unsafe extern "system" fn(u32, *const c_void, *mut u32, *mut HANDLE) -> u32;
        type FnEnum = unsafe extern "system" fn(HANDLE, *const c_void, *mut *mut WlanInterfaceInfoList) -> u32;
        type FnQuery = unsafe extern "system" fn(HANDLE, *const GuidRaw, u32, *const c_void, *mut u32, *mut *mut c_void, *mut u32) -> u32;
        type FnFree = unsafe extern "system" fn(*mut c_void);
        type FnClose = unsafe extern "system" fn(HANDLE, *const c_void) -> u32;

        let p_open = GetProcAddress(hmod, PCSTR(c"WlanOpenHandle".as_ptr().cast()))?;
        let p_enum = GetProcAddress(hmod, PCSTR(c"WlanEnumInterfaces".as_ptr().cast()))?;
        let p_query = GetProcAddress(hmod, PCSTR(c"WlanQueryInterface".as_ptr().cast()))?;
        let p_free = GetProcAddress(hmod, PCSTR(c"WlanFreeMemory".as_ptr().cast()))?;
        let p_close = GetProcAddress(hmod, PCSTR(c"WlanCloseHandle".as_ptr().cast()))?;

        let wlan_open: FnOpen = std::mem::transmute(p_open);
        let wlan_enum: FnEnum = std::mem::transmute(p_enum);
        let wlan_query: FnQuery = std::mem::transmute(p_query);
        let wlan_free: FnFree = std::mem::transmute(p_free);
        let wlan_close: FnClose = std::mem::transmute(p_close);

        let mut neg_ver: u32 = 0;
        let mut hclient = HANDLE::default();
        if wlan_open(2, std::ptr::null(), &mut neg_ver, &mut hclient) != 0 {
            return None;
        }

        let mut list_ptr: *mut WlanInterfaceInfoList = std::ptr::null_mut();
        let mut found: Option<String> = None;
        if wlan_enum(hclient, std::ptr::null(), &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).num_items as usize;
            let items_ptr = (*list_ptr).items.as_ptr();
            for i in 0..count.min(8) {
                let info = &*items_ptr.add(i);
                // wlan_interface_state_connected == 1
                if info.state == 1 {
                    let mut data_sz: u32 = 0;
                    let mut data_ptr: *mut c_void = std::ptr::null_mut();
                    let mut val_type: u32 = 0;
                    // wlan_intf_opcode_current_connection == 7
                    if wlan_query(
                        hclient,
                        &info.guid,
                        7,
                        std::ptr::null(),
                        &mut data_sz,
                        &mut data_ptr,
                        &mut val_type,
                    ) == 0
                        && !data_ptr.is_null()
                    {
                        if data_sz as usize >= std::mem::size_of::<WlanConnectionAttributes>() {
                            let conn = &*(data_ptr as *const WlanConnectionAttributes);
                            let slen = (conn.assoc.dot11_ssid.len as usize).min(32);
                            if slen > 0 {
                                let s =
                                    String::from_utf8_lossy(&conn.assoc.dot11_ssid.ssid[..slen])
                                        .trim()
                                        .to_string();
                                if !s.is_empty() {
                                    found = Some(s);
                                }
                            }
                        }
                        wlan_free(data_ptr);
                    }
                    if found.is_some() {
                        break;
                    }
                }
            }
            wlan_free(list_ptr as *mut c_void);
        }
        let _ = wlan_close(hclient, std::ptr::null());
        found
    }
}

// -----------------------------------------------------------------------------
// Monitor Brightness: Laptop `\\.\LCD` IOCTL + Desktop DDC/CI (`dxva2.dll`)
// -----------------------------------------------------------------------------
#[repr(C)]
struct DisplayBrightness {
    uc_display_policy: u8,
    uc_ac_brightness: u8,
    uc_dc_brightness: u8,
}

const IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: u32 = 0x0023_0498;
const IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS: u32 = 0x0023_049C;

fn read_lcd_brightness() -> Option<u8> {
    unsafe {
        let h = CreateFileW(
            w!(r"\\.\LCD"),
            0x8000_0000 | 0x4000_0000, // GENERIC_READ | GENERIC_WRITE
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            HANDLE::default(),
        )
        .ok()?;
        let mut out = DisplayBrightness {
            uc_display_policy: 0,
            uc_ac_brightness: 0,
            uc_dc_brightness: 0,
        };
        let mut ret: u32 = 0;
        let ok = DeviceIoControl(
            h,
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            None,
            0,
            Some(&mut out as *mut _ as *mut c_void),
            std::mem::size_of::<DisplayBrightness>() as u32,
            Some(&mut ret),
            None,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if ok {
            Some(out.uc_ac_brightness.min(100))
        } else {
            None
        }
    }
}

fn set_lcd_brightness(pct: u8) -> bool {
    unsafe {
        let Ok(h) = CreateFileW(
            w!(r"\\.\LCD"),
            0x8000_0000 | 0x4000_0000,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            HANDLE::default(),
        ) else {
            return false;
        };
        let mut inp = DisplayBrightness {
            uc_display_policy: 3, // AC + DC
            uc_ac_brightness: pct.min(100),
            uc_dc_brightness: pct.min(100),
        };
        let mut ret: u32 = 0;
        let ok = DeviceIoControl(
            h,
            IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            Some(&mut inp as *mut _ as *const c_void),
            std::mem::size_of::<DisplayBrightness>() as u32,
            None,
            0,
            Some(&mut ret),
            None,
        )
        .is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

#[repr(C)]
struct PhysicalMonitor {
    h_physical_monitor: HANDLE,
    desc: [u16; 128],
}

fn with_primary_ddc<T>(f: impl FnOnce(HANDLE, unsafe extern "system" fn(HANDLE, *mut u32, *mut u32, *mut u32) -> BOOL, unsafe extern "system" fn(HANDLE, u32) -> BOOL) -> Option<T>) -> Option<T> {
    unsafe {
        let _dll = DllGuard(LoadLibraryW(w!("dxva2.dll")).ok()?);
        let hmod = _dll.0;
        type FnNum = unsafe extern "system" fn(HMONITOR, *mut u32) -> BOOL;
        type FnGet = unsafe extern "system" fn(HMONITOR, u32, *mut PhysicalMonitor) -> BOOL;
        type FnDestroy = unsafe extern "system" fn(u32, *mut PhysicalMonitor) -> BOOL;
        type FnGetBr = unsafe extern "system" fn(HANDLE, *mut u32, *mut u32, *mut u32) -> BOOL;
        type FnSetBr = unsafe extern "system" fn(HANDLE, u32) -> BOOL;

        let p_num = GetProcAddress(hmod, PCSTR(c"GetNumberOfPhysicalMonitorsFromHMONITOR".as_ptr().cast()))?;
        let p_get = GetProcAddress(hmod, PCSTR(c"GetPhysicalMonitorsFromHMONITOR".as_ptr().cast()))?;
        let p_des = GetProcAddress(hmod, PCSTR(c"DestroyPhysicalMonitors".as_ptr().cast()))?;
        let p_gbr = GetProcAddress(hmod, PCSTR(c"GetMonitorBrightness".as_ptr().cast()))?;
        let p_sbr = GetProcAddress(hmod, PCSTR(c"SetMonitorBrightness".as_ptr().cast()))?;

        let fn_num: FnNum = std::mem::transmute(p_num);
        let fn_get: FnGet = std::mem::transmute(p_get);
        let fn_des: FnDestroy = std::mem::transmute(p_des);
        let fn_gbr: FnGetBr = std::mem::transmute(p_gbr);
        let fn_sbr: FnSetBr = std::mem::transmute(p_sbr);

        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count: u32 = 0;
        if !fn_num(hmon, &mut count).as_bool() || count == 0 {
            return None;
        }
        let mut mons: Vec<PhysicalMonitor> = (0..count)
            .map(|_| PhysicalMonitor {
                h_physical_monitor: HANDLE::default(),
                desc: [0u16; 128],
            })
            .collect();
        if !fn_get(hmon, count, mons.as_mut_ptr()).as_bool() {
            return None;
        }
        let res = f(mons[0].h_physical_monitor, fn_gbr, fn_sbr);
        let _ = fn_des(count, mons.as_mut_ptr());
        res
    }
}

fn read_brightness_hardware() -> Option<u8> {
    if let Some(v) = read_lcd_brightness() {
        return Some(v);
    }
    with_primary_ddc(|hphys, fn_gbr, _fn_sbr| unsafe {
        let (mut min_b, mut cur_b, mut max_b) = (0u32, 0u32, 100u32);
        if fn_gbr(hphys, &mut min_b, &mut cur_b, &mut max_b).as_bool() && max_b > min_b {
            let pct = (((cur_b.saturating_sub(min_b)) as f32 / (max_b - min_b) as f32) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            Some(pct)
        } else {
            None
        }
    })
}

fn set_brightness_hardware(pct: u8) -> bool {
    if set_lcd_brightness(pct) {
        return true;
    }
    with_primary_ddc(|hphys, fn_gbr, fn_sbr| unsafe {
        let (mut min_b, mut cur_b, mut max_b) = (0u32, 0u32, 100u32);
        if fn_gbr(hphys, &mut min_b, &mut cur_b, &mut max_b).as_bool() && max_b > min_b {
            let target = min_b + (((max_b - min_b) as f32 * (pct.min(100) as f32 / 100.0)).round() as u32);
            if fn_sbr(hphys, target).as_bool() {
                return Some(true);
            }
        }
        None
    })
    .unwrap_or(false)
}

// -----------------------------------------------------------------------------
// Windows Night Light state (CloudStore registry heuristic)
// -----------------------------------------------------------------------------
fn read_night_light_enabled() -> bool {
    unsafe {
        let subkey = w!(r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let mut buf = [0u8; 128];
        let mut sz = buf.len() as u32;
        let mut kind = REG_VALUE_TYPE::default();
        let ok = RegQueryValueExW(hkey, w!("Data"), None, Some(&mut kind), Some(buf.as_mut_ptr()), Some(&mut sz)).is_ok();
        let _ = RegCloseKey(hkey);
        if !ok || sz < 20 {
            return false;
        }
        // Standard Win10/11 CloudStore Night Light flag at byte 18 == 0x15 (on) vs 0x13 (off)
        buf[18] == 0x15
    }
}
