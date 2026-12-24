use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, GWL_STYLE,
    WS_CAPTION,
};

/// Apps where the notch MUST stay compact & interactive (even when maximized or watching videos),
/// per user requirement: stay subtle/accessible in Brave & desktop apps, vanish completely in games.
const DESKTOP_AND_MEDIA_EXES: &[&str] = &[
    "brave.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "zen.exe",
    "opera.exe",
    "vivaldi.exe",
    "explorer.exe",
    "obsidian.exe",
    "code.exe",
    "cursor.exe",
    "discord.exe",
    "telegram.exe",
    "whatsapp.exe",
    "spotify.exe",
    "stremio.exe",
    "stremio-shell-ng.exe",
    "rustystreams.exe",
    "mpv.exe",
    "vlc.exe",
    "lumen.exe",
    "onyx.exe",
    "windowsterminal.exe",
    "powershell.exe",
    "pwsh.exe",
    "cmd.exe",
    "obs64.exe",
    "notion.exe",
    "anki.exe",
    "applicationframehost.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "lockapp.exe",
];

/// Path fragments that strongly identify game executables (borderless OR exclusive fullscreen).
const GAME_LIBRARY_MARKERS: &[&str] = &[
    "\\steamapps\\common\\",
    "\\epic games\\",
    "\\riot games\\",
    "\\ubisoft\\",
    "\\xboxgames\\",
    "\\ea games\\",
    "\\origin games\\",
    "\\battle.net\\",
    "\\rockstar games\\",
    "\\gog galaxy\\games\\",
    "\\gog games\\",
    "\\games\\",
];

/// Explicit game process names that may live outside standard library folders.
const KNOWN_GAME_EXES: &[&str] = &[
    "valorant-win64-shipping.exe",
    "cs2.exe",
    "rainbowsix.exe",
    "rainbowsix_be.exe",
    "rainbowsix_vulkan.exe",
    "r5apex.exe",
    "r5apex_dx12.exe",
    "fortniteclient-win64-shipping.exe",
    "overwatch.exe",
    "cod.exe",
    "gta5.exe",
    "gta5_enhanced.exe",
    "rdr2.exe",
    "cyberpunk2077.exe",
    "eldenring.exe",
    "javaw.exe",
    "minecraft.windows.exe",
    "league of legends.exe",
    "dota2.exe",
    "tslgame.exe",
    "rocketleague.exe",
    "destiny2.exe",
    "helldivers2.exe",
    "marvel-win64-shipping.exe",
];

#[derive(Clone, Debug, Default)]
pub struct ForegroundContext {
    pub is_game_active: bool,
    pub is_browser_fullscreen: bool,
    pub foreground_exe: String,
}

fn query_process_path(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

pub fn detect_foreground_context(self_hwnd: HWND) -> ForegroundContext {
    let mut ctx = ForegroundContext::default();
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == self_hwnd {
            return ctx;
        }

        let full_path = query_process_path(fg).unwrap_or_default();
        let lower_path = full_path.to_ascii_lowercase();
        let exe_name = lower_path
            .rsplit('\\')
            .next()
            .unwrap_or("")
            .to_string();
        ctx.foreground_exe = exe_name.clone();

        if exe_name.is_empty() {
            return ctx;
        }

        // Check whether window spans the entire monitor (exclusive OR borderless fullscreen)
        let mut wr = RECT::default();
        let mut covers_monitor = false;
        let mut borderless = false;
        if GetWindowRect(fg, &mut wr).is_ok() {
            let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let mr = mi.rcMonitor;
                let w = wr.right - wr.left;
                let h = wr.bottom - wr.top;
                let mw = mr.right - mr.left;
                let mh = mr.bottom - mr.top;
                covers_monitor = w >= mw - 2 && h >= mh - 2 && wr.left <= mr.left + 2 && wr.top <= mr.top + 2;
                let style = GetWindowLongW(fg, GWL_STYLE) as u32;
                borderless = (style & WS_CAPTION.0) == 0;
            }
        }

        let is_desktop_or_browser = DESKTOP_AND_MEDIA_EXES.iter().any(|&e| e == exe_name);
        if is_desktop_or_browser {
            ctx.is_browser_fullscreen = covers_monitor && borderless;
            // Never trigger Gaming Zero-Footprint hide for Brave or normal desktop/media apps!
            ctx.is_game_active = false;
            return ctx;
        }

        // 1. Direct3D Exclusive Fullscreen signal from Windows Shell
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                ctx.is_game_active = true;
                return ctx;
            }
        }

        // 2. Known game exe or game library path when foreground & large/fullscreen
        let is_known_game = KNOWN_GAME_EXES.iter().any(|&g| g == exe_name)
            || GAME_LIBRARY_MARKERS.iter().any(|m| lower_path.contains(m));

        if is_known_game && covers_monitor {
            ctx.is_game_active = true;
            return ctx;
        }

        // 3. Any other non-desktop/non-browser app running true borderless full-monitor
        if covers_monitor && borderless {
            ctx.is_game_active = true;
        }
    }
    ctx
}

/// Aggressively trims process working set when entering Gaming Zero-Footprint Mode.
pub fn trim_working_set() {
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}
