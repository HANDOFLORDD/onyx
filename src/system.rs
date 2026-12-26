use crate::config::QuickAppSlot;
use crate::icons::{
    extract_exe_icon, extract_shell_file_icon, extract_shell_item_icon, extract_shell_path_icon,
    IconBuffer,
};
use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_LWIN, VK_S,
    VK_SHIFT,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FileOpenDialog, IEnumShellItems, IFileOpenDialog, IShellItem,
    SHCreateItemFromParsingName, ShellExecuteW, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug)]
pub struct SystemSnapshot {
    pub data_version: u64,
    pub cpu_pct: f32,
    pub cpu_history: [u8; 16],
    pub cpu_history_len: u8,
    pub uptime_secs: u64,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_pct: f32,
    pub disk_drive: String,
    pub disk_used_pct: f32,
    pub disk_free_gb: f32,
    pub disk_total_gb: f32,
    pub gpu_temp_c: Option<u32>,
    pub gpu_util_pct: Option<u32>,
    pub gpu_vram_used_gb: Option<f32>,
    pub gpu_vram_total_gb: Option<f32>,
    pub caffeine_on: bool,
}

impl Default for SystemSnapshot {
    fn default() -> Self {
        Self {
            data_version: 0,
            cpu_pct: 0.0,
            cpu_history: [0; 16],
            cpu_history_len: 0,
            uptime_secs: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 32.0,
            ram_pct: 0.0,
            disk_drive: "C:".to_string(),
            disk_used_pct: 0.0,
            disk_free_gb: 0.0,
            disk_total_gb: 0.0,
            gpu_temp_c: None,
            gpu_util_pct: None,
            gpu_vram_used_gb: None,
            gpu_vram_total_gb: None,
            caffeine_on: false,
        }
    }
}

impl SystemSnapshot {
    pub fn push_cpu_sample(&mut self, pct: f32) {
        let v = pct.round().clamp(0.0, 100.0) as u8;
        if (self.cpu_history_len as usize) < self.cpu_history.len() {
            self.cpu_history[self.cpu_history_len as usize] = v;
            self.cpu_history_len += 1;
        } else {
            self.cpu_history.copy_within(1.., 0);
            self.cpu_history[self.cpu_history.len() - 1] = v;
        }
    }

    #[allow(dead_code)]
    pub fn format_uptime(&self) -> String {
        let s = self.uptime_secs;
        let days = s / 86_400;
        let hrs = (s % 86_400) / 3600;
        let mins = (s % 3600) / 60;
        if days > 0 {
            format!("Up {}d {}h", days, hrs)
        } else if hrs > 0 {
            format!("Up {}h {:02}m", hrs, mins)
        } else {
            format!("Up {}m", mins.max(1))
        }
    }
}

/// Zero-resident-RAM GPU stats query!
/// Never loads `nvml.dll` in-process (NVIDIA pins `nvml.dll` ~30 MB permanently even after `FreeLibrary`).
/// Runs short-lived `nvidia-smi` ONLY while the System tab is actively visible (`0 MB` idle footprint!).
fn query_gpu_via_nvidia_smi() -> (Option<u32>, Option<u32>, Option<f32>, Option<f32>) {
    let out = Command::new("nvidia-smi")
        .args([
            "--query-gpu=temperature.gpu,utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let Ok(o) = out else {
        return (None, None, None, None);
    };
    if !o.status.success() {
        return (None, None, None, None);
    }
    let line = String::from_utf8_lossy(&o.stdout);
    let first = line.lines().next().unwrap_or("").trim();
    let parts: Vec<&str> = first.split(',').map(|s| s.trim()).collect();
    if parts.len() < 4 {
        return (None, None, None, None);
    }
    let temp = parts[0].parse::<u32>().ok();
    let util = parts[1].parse::<u32>().ok();
    let used_gb = parts[2].parse::<f32>().ok().map(|mb| mb / 1024.0);
    let total_gb = parts[3].parse::<f32>().ok().map(|mb| mb / 1024.0);
    (temp, util, used_gb, total_gb)
}

pub fn spawn_system_worker(
    shared: Arc<Mutex<SystemSnapshot>>,
    active_polling: Arc<AtomicBool>,
    pill_pulse_polling: Arc<AtomicBool>,
    paused_for_gaming: Arc<AtomicBool>,
) -> mpsc::Sender<()> {
    let (wake_tx, wake_rx) = mpsc::channel::<()>();
    thread::spawn(move || {
        let mut prev_cpu = read_cpu_times();
        let initial_disk = read_system_drive_gb();
        let (init_ram_used, init_ram_total, init_ram_pct) = read_ram_gb();
        if let Ok(mut g) = shared.lock() {
            g.ram_used_gb = init_ram_used;
            g.ram_total_gb = init_ram_total;
            g.ram_pct = init_ram_pct;
            g.disk_drive = initial_disk.0.clone();
            g.disk_used_pct = initial_disk.1;
            g.disk_free_gb = initial_disk.2;
            g.disk_total_gb = initial_disk.3;
        }
        let mut last_disk_poll: Option<Instant> = Some(Instant::now());
        let mut cached_disk: (String, f32, f32, f32) = initial_disk;
        let mut last_gpu_poll: Option<Instant> = None;
        let mut cached_gpu: (Option<u32>, Option<u32>, Option<f32>, Option<f32>) =
            (None, None, None, None);

        loop {
            if paused_for_gaming.load(Ordering::Acquire) {
                let _ = wake_rx.recv_timeout(Duration::from_millis(1500));
                while wake_rx.try_recv().is_ok() {}
                continue;
            }

            let full_active = active_polling.load(Ordering::Acquire);
            let mini_pulse = pill_pulse_polling.load(Ordering::Acquire);

            if !full_active && !mini_pulse {
                // Wakes in 0.1ms the instant user switches to System tab (zero 850ms stale delay!)
                let _ = wake_rx.recv_timeout(Duration::from_millis(850));
                while wake_rx.try_recv().is_ok() {}
                continue;
            }

            let cur_cpu = read_cpu_times();
            let cpu_pct = compute_cpu_pct(prev_cpu, cur_cpu);
            prev_cpu = cur_cpu;

            let (ram_used, ram_total, ram_pct) = read_ram_gb();

            if full_active {
                // Pure Win32 disk free space query (~0.01ms, 0 MB RAM), cached for 15s
                if last_disk_poll
                    .map(|t| t.elapsed() >= Duration::from_secs(15))
                    .unwrap_or(true)
                {
                    cached_disk = read_system_drive_gb();
                    last_disk_poll = Some(Instant::now());
                }

                // Publish instant CPU + RAM + Storage BEFORE nvidia-smi runs so System tab is never blank!
                let up_secs = unsafe { GetTickCount64() / 1000 };
                if let Ok(mut g) = shared.lock() {
                    g.cpu_pct = cpu_pct;
                    g.push_cpu_sample(cpu_pct);
                    g.uptime_secs = up_secs;
                    g.ram_used_gb = ram_used;
                    g.ram_total_gb = ram_total;
                    g.ram_pct = ram_pct;
                    g.disk_drive = cached_disk.0.clone();
                    g.disk_used_pct = cached_disk.1;
                    g.disk_free_gb = cached_disk.2;
                    g.disk_total_gb = cached_disk.3;
                    g.data_version = g.data_version.wrapping_add(1);
                }

                // Poll GPU via zero-RAM nvidia-smi at most once every 2.0s ONLY while System tab is open!
                if last_gpu_poll.map(|t| t.elapsed() >= Duration::from_millis(1900)).unwrap_or(true) {
                    cached_gpu = query_gpu_via_nvidia_smi();
                    last_gpu_poll = Some(Instant::now());
                }

                let (gpu_temp_c, gpu_util_pct, gpu_vram_used_gb, gpu_vram_total_gb) = cached_gpu;

                if let Ok(mut g) = shared.lock() {
                    let changed = g.gpu_temp_c != gpu_temp_c
                        || g.gpu_util_pct != gpu_util_pct
                        || g.gpu_vram_used_gb != gpu_vram_used_gb
                        || g.gpu_vram_total_gb != gpu_vram_total_gb;
                    g.gpu_temp_c = gpu_temp_c;
                    g.gpu_util_pct = gpu_util_pct;
                    g.gpu_vram_used_gb = gpu_vram_used_gb;
                    g.gpu_vram_total_gb = gpu_vram_total_gb;
                    if changed {
                        g.data_version = g.data_version.wrapping_add(1);
                    }
                }
                let _ = wake_rx.recv_timeout(Duration::from_millis(950));
                while wake_rx.try_recv().is_ok() {}
            } else {
                // Ultra-light SystemPulse idle pill mode: pure Win32 CPU + RAM only (~0.00% CPU, 0 MB extra!)
                let up_secs = unsafe { GetTickCount64() / 1000 };
                if let Ok(mut g) = shared.lock() {
                    g.cpu_pct = cpu_pct;
                    g.push_cpu_sample(cpu_pct);
                    g.uptime_secs = up_secs;
                    g.ram_used_gb = ram_used;
                    g.ram_total_gb = ram_total;
                    g.ram_pct = ram_pct;
                    g.data_version = g.data_version.wrapping_add(1);
                }
                let _ = wake_rx.recv_timeout(Duration::from_millis(1800));
                while wake_rx.try_recv().is_ok() {}
            }
        }
    });
    wake_tx
}

fn ft_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_cpu_times() -> (u64, u64, u64) {
    unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            (ft_u64(idle), ft_u64(kernel), ft_u64(user))
        } else {
            (0, 0, 0)
        }
    }
}

fn compute_cpu_pct(prev: (u64, u64, u64), cur: (u64, u64, u64)) -> f32 {
    let di = cur.0.saturating_sub(prev.0);
    let dk = cur.1.saturating_sub(prev.1);
    let du = cur.2.saturating_sub(prev.2);
    let total = dk.saturating_add(du);
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(di);
    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

fn read_ram_gb() -> (f32, f32, f32) {
    unsafe {
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut ms).is_ok() && ms.ullTotalPhys > 0 {
            let total = ms.ullTotalPhys as f64 / 1_073_741_824.0;
            let used = (ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys)) as f64 / 1_073_741_824.0;
            let pct = (used / total * 100.0).clamp(0.0, 100.0) as f32;
            return (used as f32, total as f32, pct);
        }
    }
    (0.0, 32.0, 0.0)
}

fn read_system_drive_gb() -> (String, f32, f32, f32) {
    let drive = std::env::var("SystemDrive")
        .ok()
        .filter(|s| s.len() >= 2)
        .unwrap_or_else(|| "C:".to_string());
    let root_w: Vec<u16> = format!("{}\\\0", drive).encode_utf16().collect();
    let mut free_avail: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;
    unsafe {
        if GetDiskFreeSpaceExW(
            PCWSTR(root_w.as_ptr()),
            Some(&mut free_avail),
            Some(&mut total_bytes),
            Some(&mut total_free),
        )
        .is_ok()
            && total_bytes > 0
        {
            let total_gb = total_bytes as f64 / 1_073_741_824.0;
            let free_gb = free_avail as f64 / 1_073_741_824.0;
            let used_pct = ((total_bytes.saturating_sub(free_avail)) as f64 / total_bytes as f64
                * 100.0)
                .clamp(0.0, 100.0) as f32;
            return (drive, used_pct, free_gb as f32, total_gb as f32);
        }
    }
    (drive, 0.0, 0.0, 0.0)
}

pub fn set_caffeine(enabled: bool) {
    unsafe {
        let flags = if enabled {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        let _ = SetThreadExecutionState(flags);
    }
}

/// Launches a user-configured quick-launch app (`.exe`, `.lnk`, `.bat`, `.cmd`, or folder)
/// asynchronously off the UI thread via Windows `ShellExecuteW` (zero frame stalls).
pub fn launch_quick_app(path: &str) {
    let target = path.trim().to_string();
    if target.is_empty() {
        return;
    }
    thread::spawn(move || {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let need_uninit = hr.is_ok();
            let op_w: Vec<u16> = "open\0".encode_utf16().collect();
            let file_w: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
            let is_shell_uri = target.to_ascii_lowercase().starts_with("shell:");
            let dir_w: Option<Vec<u16>> = if is_shell_uri {
                None
            } else {
                Path::new(&target)
                    .parent()
                    .and_then(|p| p.to_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.encode_utf16().chain(Some(0)).collect())
            };
            let _ = ShellExecuteW(
                None,
                PCWSTR(op_w.as_ptr()),
                PCWSTR(file_w.as_ptr()),
                PCWSTR::null(),
                dir_w
                    .as_ref()
                    .map(|v| PCWSTR(v.as_ptr()))
                    .unwrap_or(PCWSTR::null()),
                SW_SHOWNORMAL,
            );
            if need_uninit {
                CoUninitialize();
            }
        }
    });
}

/// Opens the native Windows File Open Dialog (must run on a background STA thread) so the user
/// can pick any `.exe`, `.lnk`, `.bat`, or `.cmd` to pin into a System quick-launch slot.
pub fn pick_quick_app_dialog() -> Option<(String, String)> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();

        let result = (|| -> Option<(String, String)> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let title_w: Vec<u16> = "Choose an app for RustyNotch Quick Launch\0"
                .encode_utf16()
                .collect();
            let _ = dialog.SetTitle(PCWSTR(title_w.as_ptr()));

            let opts = dialog.GetOptions().unwrap_or_default();
            let _ = dialog.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST);

            let f1_name: Vec<u16> = "Applications (*.exe;*.lnk;*.bat;*.cmd)\0"
                .encode_utf16()
                .collect();
            let f1_spec: Vec<u16> = "*.exe;*.lnk;*.bat;*.cmd\0".encode_utf16().collect();
            let f2_name: Vec<u16> = "All Files (*.*)\0".encode_utf16().collect();
            let f2_spec: Vec<u16> = "*.*\0".encode_utf16().collect();
            let specs = [
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(f1_name.as_ptr()),
                    pszSpec: PCWSTR(f1_spec.as_ptr()),
                },
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(f2_name.as_ptr()),
                    pszSpec: PCWSTR(f2_spec.as_ptr()),
                },
            ];
            let _ = dialog.SetFileTypes(&specs);
            let _ = dialog.SetFileTypeIndex(1);

            if dialog.Show(None).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = pwstr.to_string().ok()?;
            windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.0 as *const _));

            let clean_path = path.trim().to_string();
            if clean_path.is_empty() {
                return None;
            }
            let name = derive_app_label(&clean_path);
            Some((name, clean_path))
        })();

        if need_uninit {
            CoUninitialize();
        }
        result
    }
}

pub fn derive_app_label(path: &str) -> String {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("App")
        .trim();
    match stem.to_ascii_lowercase().as_str() {
        "explorer" => "Files".to_string(),
        "wt" | "windowsterminal" | "cmd" | "powershell" | "pwsh" => "Terminal".to_string(),
        "code" => "VS Code".to_string(),
        "chrome" => "Chrome".to_string(),
        "msedge" => "Edge".to_string(),
        "brave" => "Brave".to_string(),
        "firefox" => "Firefox".to_string(),
        "discord" => "Discord".to_string(),
        "spotify" => "Spotify".to_string(),
        "steam" => "Steam".to_string(),
        "notepad" => "Notepad".to_string(),
        "calc" | "calculatorapp" => "Calc".to_string(),
        "rustystreams" => "RustyStreams".to_string(),
        "lumen" => "Lumen".to_string(),
        _ => {
            let mut chars = stem.chars();
            match chars.next() {
                None => "App".to_string(),
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(chars.as_str());
                    out
                }
            }
        }
    }
}

/// An installed Windows app discovered via `shell:AppsFolder` (Win32 + MSIX/Store) with real logo.
#[derive(Clone, Debug)]
pub struct InstalledApp {
    pub name: String,
    pub launch_target: String,
    pub icon_key: String,
}

pub fn dock_slot_icon_key(slot: usize) -> String {
    format!("dock_slot_{}", slot)
}

/// Popular everyday apps ranked first in Onyx's Quick-App Picker so Brave/Chrome/Steam/Discord/Spotify
/// sit right at the top without hunting through system folders!
fn app_priority_rank(name_low: &str) -> u32 {
    const POPULAR: &[&str] = &[
        "brave",
        "google chrome",
        "chrome",
        "firefox",
        "mozilla firefox",
        "microsoft edge",
        "steam",
        "discord",
        "spotify",
        "visual studio code",
        "terminal",
        "windows terminal",
        "file explorer",
        "obsidian",
        "notion",
        "obs studio",
        "vlc media player",
        "telegram",
        "whatsapp",
        "epic games",
        "calculator",
        "notepad",
        "paint",
        "task manager",
        "settings",
        "snipping tool",
        "blender",
        "figma",
        "powershell",
    ];
    for (i, &p) in POPULAR.iter().enumerate() {
        if name_low == p || name_low.starts_with(p) {
            return i as u32;
        }
    }
    1000
}

fn should_skip_discovered_app(name_low: &str) -> bool {
    if name_low.len() < 2 {
        return true;
    }
    const NOISE: &[&str] = &[
        "uninstall",
        "readme",
        "manual",
        "documentation",
        "release notes",
        "help",
        "license",
        "on the web",
        "website",
        "module docs",
        "idle (python",
        "developer command prompt",
        "developer powershell",
        "x64 native tools",
        "x86 native tools",
        "x64_x86",
        "x86_x64",
        "remote debugger",
        "onyx",
        "get started",
        "tips",
        "feedback hub",
        "mixed reality",
        "support center",
        "application verifier",
    ];
    NOISE.iter().any(|n| name_low.contains(n))
}

/// Enumerates installed Windows desktop & Store apps from `shell:AppsFolder` WITH their real 48×48 logos.
/// Designed to run once on a background STA thread (typically ~120-260ms).
pub fn discover_installed_apps() -> (Vec<InstalledApp>, Vec<(String, IconBuffer)>) {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();

        struct RawEntry {
            name: String,
            target: String,
            icon: Option<IconBuffer>,
            rank: u32,
        }

        let mut raw_list: Vec<RawEntry> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        if let Ok(folder) =
            SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:AppsFolder"), None)
        {
            if let Ok(enum_items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems)
            {
                let mut buf: [Option<IShellItem>; 1] = [None];
                let mut fetched: u32 = 0;
                while enum_items.Next(&mut buf, Some(&mut fetched)).is_ok() && fetched > 0 {
                    let Some(item) = buf[0].take() else {
                        continue;
                    };
                    let Ok(name_pw) = item.GetDisplayName(SIGDN_NORMALDISPLAY) else {
                        continue;
                    };
                    let name = name_pw.to_string().unwrap_or_default().trim().to_string();
                    CoTaskMemFree(Some(name_pw.0 as *const _));

                    let low = name.to_ascii_lowercase();
                    if should_skip_discovered_app(&low) || !seen.insert(low.clone()) {
                        continue;
                    }

                    let Ok(id_pw) = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else {
                        continue;
                    };
                    let aumid = id_pw.to_string().unwrap_or_default().trim().to_string();
                    CoTaskMemFree(Some(id_pw.0 as *const _));
                    let aumid_low = aumid.to_ascii_lowercase();
                    if aumid.is_empty()
                        || aumid_low.starts_with("http://")
                        || aumid_low.starts_with("https://")
                    {
                        continue;
                    }

                    let icon = extract_shell_item_icon(&item, 48);
                    // Only include apps with a real visible icon (skips broken/stub entries!)
                    if icon.is_none() {
                        continue;
                    }

                    let rank = app_priority_rank(&low);
                    raw_list.push(RawEntry {
                        name,
                        target: format!("shell:AppsFolder\\{}", aumid),
                        icon,
                        rank,
                    });
                }
            }
        }

        if need_uninit {
            CoUninitialize();
        }

        raw_list.sort_by(|a, b| {
            a.rank
                .cmp(&b.rank)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });

        let mut apps = Vec::with_capacity(raw_list.len());
        let mut icons = Vec::with_capacity(raw_list.len());
        for (i, entry) in raw_list.into_iter().enumerate() {
            let icon_key = format!("picker_app_{}", i);
            if let Some(buf) = entry.icon {
                icons.push((icon_key.clone(), buf));
            }
            apps.push(InstalledApp {
                name: entry.name,
                launch_target: entry.target,
                icon_key,
            });
        }
        (apps, icons)
    }
}

/// Resolves real official icon for Windows Store App Execution Aliases (like `WindowsApps\wt.exe`)
/// by matching the app in `shell:AppsFolder` instead of returning Windows' ugly generic blue window!
fn extract_windowsapps_alias_icon(path: &str) -> Option<IconBuffer> {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let wanted_terms: &[&str] = match stem.as_str() {
        "wt" | "windowsterminal" => &["microsoft.windowsterminal", "terminal"],
        "spotify" => &["spotifyab.spotifymusic", "spotify"],
        "whatsapp" => &["whatsapp"],
        "notepad" => &["microsoft.windowsnotepad", "notepad"],
        "mspaint" => &["microsoft.paint", "paint"],
        "calc" | "calculator" => &["microsoft.windowscalculator", "calculator"],
        other => {
            if other.is_empty() {
                return None;
            }
            return extract_shell_path_icon(path, 48);
        }
    };

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();
        let mut found = None;

        if let Ok(folder) =
            SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:AppsFolder"), None)
        {
            if let Ok(enum_items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems)
            {
                let mut buf: [Option<IShellItem>; 1] = [None];
                let mut fetched: u32 = 0;
                while enum_items.Next(&mut buf, Some(&mut fetched)).is_ok() && fetched > 0 {
                    let Some(item) = buf[0].take() else {
                        continue;
                    };
                    let name = item
                        .GetDisplayName(SIGDN_NORMALDISPLAY)
                        .ok()
                        .map(|pw| {
                            let s = pw.to_string().unwrap_or_default();
                            CoTaskMemFree(Some(pw.0 as *const _));
                            s.to_ascii_lowercase()
                        })
                        .unwrap_or_default();
                    let aumid = item
                        .GetDisplayName(SIGDN_PARENTRELATIVEPARSING)
                        .ok()
                        .map(|pw| {
                            let s = pw.to_string().unwrap_or_default();
                            CoTaskMemFree(Some(pw.0 as *const _));
                            s.to_ascii_lowercase()
                        })
                        .unwrap_or_default();

                    if wanted_terms
                        .iter()
                        .any(|t| aumid.contains(t) || name == *t || name == format!("windows {}", t))
                    {
                        if let Some(ico) = extract_shell_item_icon(&item, 48) {
                            found = Some(ico);
                            break;
                        }
                    }
                }
            }
        }

        if need_uninit {
            CoUninitialize();
        }
        found
    }
}

pub fn extract_quick_app_icon(path: &str) -> Option<IconBuffer> {
    let p = path.trim();
    if p.is_empty() {
        return None;
    }
    let low = p.to_ascii_lowercase();
    if low.starts_with("shell:") {
        return extract_shell_path_icon(p, 48);
    }
    if low.contains("\\windowsapps\\") {
        if let Some(ico) = extract_windowsapps_alias_icon(p) {
            return Some(ico);
        }
    }
    extract_exe_icon(p, 0)
        .or_else(|| extract_shell_path_icon(p, 48))
        .or_else(|| extract_shell_file_icon(p))
}

pub fn trigger_snip() {
    unsafe {
        let make = |vk: u16, up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk),
                    dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                    ..Default::default()
                },
            },
        };
        let inputs = [
            make(VK_LWIN.0, false),
            make(VK_SHIFT.0, false),
            make(VK_S.0, false),
            make(VK_S.0, true),
            make(VK_SHIFT.0, true),
            make(VK_LWIN.0, true),
        ];
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Extracts real Windows app icons for the user's configured System Quick-Launch slots.
pub fn load_dock_app_icons(slots: &[QuickAppSlot]) -> HashMap<String, IconBuffer> {
    let mut map = HashMap::new();
    for (idx, slot) in slots.iter().enumerate() {
        if !slot.is_empty() {
            if let Some(buf) = extract_quick_app_icon(&slot.path) {
                map.insert(dock_slot_icon_key(idx), buf);
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn discover_apps_live_smoke() {
        let (apps, icons) = discover_installed_apps();
        println!("DISCOVERED_APPS={} ICONS={}", apps.len(), icons.len());
        for a in apps.iter().take(20) {
            println!("  [{}] {} -> {}", a.icon_key, a.name, a.launch_target);
        }
        assert!(!apps.is_empty(), "should discover installed Windows apps");
        assert!(!icons.is_empty(), "should extract real full-color logos");

        // Verify persisted `shell:AppsFolder\<AUMID>` targets ALSO resolve logos on restart!
        let mut restart_ok = 0usize;
        for a in apps.iter().take(10) {
            let ico = extract_quick_app_icon(&a.launch_target);
            if ico.is_some() {
                restart_ok += 1;
            } else {
                println!("  [WARN restart icon miss] {} -> {}", a.name, a.launch_target);
            }
        }
        println!("RESTART_ICON_RESOLVE={}/10", restart_ok);
        assert!(restart_ok >= 8, "shell:AppsFolder targets should resolve icons on restart");

        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let wt = format!(r"{}\Microsoft\WindowsApps\wt.exe", local);
            let wt_ico = extract_quick_app_icon(&wt);
            println!(
                "WT_ICON: {:?}",
                wt_ico.as_ref().map(|b| (b.0, b.1, b.2.len()))
            );
            assert!(wt_ico.is_some(), "should resolve real Windows Terminal logo");
        }
    }
}
