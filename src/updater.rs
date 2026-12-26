//! Pure-Rust zero-crate 1-click GitHub Releases self-updater over WinHTTP.
//! Checks latest release, compares SemVer, enforces HTTPS + GitHub host allowlist on every
//! redirect hop, streams the new standalone `.exe` directly, verifies SHA-256 against
//! `SHA256SUMS.txt` (when published) + PE `MZ` header, atomically swaps the running Windows
//! binary via `MoveFileExW`, and relaunches seamlessly.

use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL, WM_USER};

pub const WM_UPDATE_WAKE: u32 = WM_USER + 89;
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_OWNER: &str = "HANDOFLORDD";
/// GitHub automatically 301-redirects `onyx` if renamed to `rusty-notch`, and we also
/// probe `rusty-notch` directly as fallback so both repo slugs always resolve.
pub const GITHUB_REPO_PRIMARY: &str = "onyx";
pub const GITHUB_REPO_FALLBACK: &str = "rusty-notch";
pub const GITHUB_REPO_URL: &str = "https://github.com/HANDOFLORDD/onyx";

const MAX_UPDATE_BYTES: usize = 64 * 1024 * 1024;
const MIN_EXE_BYTES: usize = 100 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate { version: String },
    Downloading { version: String, pct: u8 },
    Installing { version: String },
    ManualAvailable { version: String, html_url: String },
    Failed(String),
}

impl UpdateState {
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading { .. } | Self::Installing { .. }
        )
    }
}

#[derive(Clone, Debug)]
pub enum UpdateEvent {
    UpToDate { version: String },
    Downloading { version: String, pct: u8 },
    Installing { version: String },
    ReadyToRestart,
    ManualAvailable { version: String, html_url: String },
    Failed(String),
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Opens a URL in the user's default web browser off the UI thread.
pub fn open_url_in_browser(url: &str) {
    let url_owned = url.to_string();
    std::thread::spawn(move || {
        let h = HSTRING::from(url_owned);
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

/// Cleans up leftover `<exe>.old.exe` after a self-update relaunch (non-blocking background thread)
/// and returns `Some(version)` if this process was just launched by the self-updater.
pub fn handle_post_update_startup() -> Option<String> {
    let mut updated_from: Option<PathBuf> = None;
    let mut updated_version: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--updated-from" {
            if let Some(p) = args.next() {
                updated_from = Some(PathBuf::from(p));
            }
        } else if arg == "--updated-version" {
            if let Some(v) = args.next() {
                updated_version = Some(v);
            }
        }
    }

    // Also sweep sibling `.old.exe` if present next to our running executable
    let sibling_old = std::env::current_exe().ok().and_then(|exe| {
        let stem = exe.file_stem()?.to_string_lossy();
        Some(exe.with_file_name(format!("{stem}.old.exe")))
    });

    if updated_from.is_some() || sibling_old.as_ref().is_some_and(|p| p.exists()) {
        std::thread::spawn(move || {
            for attempt in 0..8 {
                if attempt > 0 {
                    std::thread::sleep(Duration::from_millis(250));
                }
                let mut pending = false;
                if let Some(ref p) = updated_from {
                    if p.exists() && fs::remove_file(p).is_err() {
                        pending = true;
                    }
                }
                if let Some(ref p) = sibling_old {
                    if p.exists() && fs::remove_file(p).is_err() {
                        pending = true;
                    }
                }
                if !pending {
                    break;
                }
            }
        });
    }

    updated_version
}

/// Launches a 1-click check-and-install update flow on a background worker thread.
pub fn spawn_check_and_update(tx: Sender<UpdateEvent>, hwnd_raw: isize) {
    std::thread::spawn(move || {
        let notify = |ev: UpdateEvent| {
            let _ = tx.send(ev);
            wake_window(hwnd_raw);
        };
        if let Err(err) = run_check_and_update(&notify) {
            notify(UpdateEvent::Failed(err));
        }
    });
}

fn wake_window(hwnd_raw: isize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut core::ffi::c_void),
                WM_UPDATE_WAKE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

fn run_check_and_update(notify: &dyn Fn(UpdateEvent)) -> Result<(), String> {
    let release = fetch_latest_release()?;
    let tag_clean = normalize_tag(&release.tag_name);

    let Some(remote_ver) = parse_semver(&tag_clean) else {
        return Err("Invalid release version".into());
    };
    let local_ver = parse_semver(CURRENT_VERSION).unwrap_or((0, 0, 0, false));

    if !is_newer_version(remote_ver, local_ver) {
        notify(UpdateEvent::UpToDate {
            version: format!("v{CURRENT_VERSION}"),
        });
        return Ok(());
    }

    let html_url = if release.html_url.trim().is_empty() {
        format!("{GITHUB_REPO_URL}/releases/latest")
    } else {
        release.html_url.clone()
    };

    let Some(asset) = pick_standalone_exe_asset(&release.assets) else {
        notify(UpdateEvent::ManualAvailable {
            version: tag_clean,
            html_url,
        });
        return Ok(());
    };

    notify(UpdateEvent::Downloading {
        version: tag_clean.clone(),
        pct: 0,
    });

    // Optional integrity check: fetch SHA256SUMS.txt from the same verified GitHub release
    let expected_sha256 = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .and_then(|sums_asset| {
            http_get_with_redirects(
                &sums_asset.browser_download_url,
                false,
                sums_asset.size,
                64 * 1024,
                |_, _| {},
            )
            .ok()
        })
        .and_then(|raw| String::from_utf8(raw).ok())
        .and_then(|text| parse_sha256_for_asset(&text, &asset.name));

    let mut last_pct: u8 = 0;
    let bytes = http_get_with_redirects(
        &asset.browser_download_url,
        false,
        asset.size,
        MAX_UPDATE_BYTES,
        |downloaded, total| {
            let denom = if total > 0 { total } else { asset.size };
            let pct = downloaded
                .saturating_mul(100)
                .checked_div(denom)
                .map_or_else(
                    || (downloaded / (25 * 1024)).min(95) as u8,
                    |p| p.min(99) as u8,
                );
            if pct >= last_pct.saturating_add(4) || (pct > 0 && last_pct == 0) {
                last_pct = pct;
                notify(UpdateEvent::Downloading {
                    version: tag_clean.clone(),
                    pct,
                });
            }
        },
    )?;

    if bytes.len() < MIN_EXE_BYTES || !bytes.starts_with(b"MZ") {
        return Err("Downloaded binary failed validation".into());
    }

    if let Some(ref expected) = expected_sha256 {
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err("SHA-256 checksum mismatch".into());
        }
    }

    notify(UpdateEvent::Installing {
        version: tag_clean.clone(),
    });

    match install_and_relaunch(&bytes, &tag_clean) {
        Ok(()) => {
            notify(UpdateEvent::ReadyToRestart);
            Ok(())
        }
        Err(_) => {
            // Read-only install directory (e.g. Program Files): gracefully hand off to GitHub release page
            notify(UpdateEvent::ManualAvailable {
                version: tag_clean,
                html_url,
            });
            Ok(())
        }
    }
}

fn fetch_latest_release() -> Result<GitHubRelease, String> {
    let urls = [
        format!("https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO_PRIMARY}/releases/latest"),
        format!("https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO_FALLBACK}/releases/latest"),
    ];
    let mut last_err = String::from("GitHub unreachable");
    for url in urls {
        match http_get_with_redirects(&url, true, 0, 2 * 1024 * 1024, |_, _| {}) {
            Ok(bytes) => {
                if let Ok(rel) = serde_json::from_slice::<GitHubRelease>(&bytes) {
                    return Ok(rel);
                }
                last_err = "Invalid GitHub response".into();
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    Err(last_err)
}

fn pick_standalone_exe_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    let mut best: Option<(&GitHubAsset, u8)> = None;
    for asset in assets {
        let lower = asset.name.to_ascii_lowercase();
        if !lower.ends_with(".exe") {
            continue;
        }
        if lower.contains("setup") || lower.contains("installer") || lower.contains("unins") {
            continue;
        }
        let prio = if lower == "rustynotch.exe" || lower == "rusty-notch.exe" {
            4
        } else if lower == "onyx.exe" {
            3
        } else if lower.contains("notch") || lower.contains("onyx") {
            2
        } else {
            1
        };
        if best.is_none_or(|(_, bp)| prio > bp) {
            best = Some((asset, prio));
        }
    }
    best.map(|(a, _)| a)
}

fn install_and_relaunch(new_exe_bytes: &[u8], version_tag: &str) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|_| "Cannot locate current exe")?;
    let stem = current_exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("onyx");
    let staged_exe = current_exe.with_file_name(format!("{stem}.update.exe"));
    let backup_exe = current_exe.with_file_name(format!("{stem}.old.exe"));

    // Write staged executable next to running binary (fails fast if directory is read-only)
    fs::write(&staged_exe, new_exe_bytes).map_err(|_| "Install folder is read-only")?;
    let _ = fs::remove_file(&backup_exe);

    // Step 1: Rename running executable aside (supported natively by Windows NTFS)
    if let Err(e) = win32_move_replace(&current_exe, &backup_exe) {
        let _ = fs::remove_file(&staged_exe);
        return Err(e);
    }

    // Step 2: Move verified new binary into place (rollback cleanly on any failure)
    if let Err(e) = win32_move_replace(&staged_exe, &current_exe) {
        let _ = win32_move_replace(&backup_exe, &current_exe);
        let _ = fs::remove_file(&staged_exe);
        return Err(e);
    }

    // Step 3: Relaunch new binary directly with zero console window
    let spawn_res = Command::new(&current_exe)
        .arg("--updated-from")
        .arg(&backup_exe)
        .arg("--updated-version")
        .arg(version_tag)
        .spawn();

    if spawn_res.is_err() {
        let _ = win32_move_replace(&backup_exe, &current_exe);
        return Err("Failed to relaunch updated binary".into());
    }
    Ok(())
}

fn win32_move_replace(from: &Path, to: &Path) -> Result<(), String> {
    let from_w = HSTRING::from(from.as_os_str());
    let to_w = HSTRING::from(to.as_os_str());
    unsafe {
        MoveFileExW(&from_w, &to_w, MOVEFILE_REPLACE_EXISTING)
            .map_err(|_| "Unable to replace binary".to_string())
    }
}

fn normalize_tag(tag: &str) -> String {
    let t = tag.trim();
    if t.starts_with('v') || t.starts_with('V') {
        format!("v{}", &t[1..])
    } else {
        format!("v{t}")
    }
}

/// Parses `"v5.1.2"` or `"5.1.2-rc.1"` into `(major, minor, patch, is_prerelease)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32, bool)> {
    let s = raw.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, !p.is_empty()),
        None => (s, false),
    };
    let core = core.split_once('+').map_or(core, |(c, _)| c);
    let mut parts = core.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next().unwrap_or("0").parse().ok()?;
    let patch: u32 = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch, pre))
}

pub fn is_newer_version(
    remote: (u32, u32, u32, bool),
    local: (u32, u32, u32, bool),
) -> bool {
    let r_num = (remote.0, remote.1, remote.2);
    let l_num = (local.0, local.1, local.2);
    if r_num != l_num {
        return r_num > l_num;
    }
    // Same numeric triple: stable release is newer than a local prerelease
    !remote.3 && local.3
}

/// Strict GitHub-only HTTPS host allowlist applied to every request and redirect hop.
fn is_allowed_github_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "api.github.com"
        || h == "github.com"
        || (h.ends_with(".githubusercontent.com") && h.len() > ".githubusercontent.com".len())
}

/// Splits an HTTPS URL `"https://host[:port]/path?query"` into `(host, port, path)`.
/// Rejects plaintext `http://` and any non-GitHub host.
fn split_https_github_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("https://")?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p_str)) => {
            if let Ok(p) = p_str.parse::<u16>() {
                (h, p)
            } else {
                (authority, 443)
            }
        }
        None => (authority, 443),
    };
    if host.is_empty() || !is_allowed_github_host(host) {
        return None;
    }
    Some((host.to_string(), port, path.to_string()))
}

/// Parses a `SHA256SUMS.txt` file and returns the 64-char hex digest matching `asset_name`.
fn parse_sha256_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name.eq_ignore_ascii_case(asset_name)
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Pure-Rust FIPS 180-4 SHA-256 hex digest (zero external crates).
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, chunk) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (hv, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *hv = hv.wrapping_add(delta);
        }
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{word:08x}");
    }
    hex
}

fn http_get_with_redirects<F: FnMut(u64, u64)>(
    initial_url: &str,
    github_api_headers: bool,
    expected_total: u64,
    max_bytes: usize,
    mut on_progress: F,
) -> Result<Vec<u8>, String> {
    let ua: Vec<u16> = format!("RustyNotch/{CURRENT_VERSION}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let session = unsafe {
        let h = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if !h.is_null() {
            let _ = WinHttpSetTimeouts(h, 6000, 6000, 8000, 25000);
        }
        h
    };
    if session.is_null() {
        return Err("Network init failed".into());
    }

    let mut current_url = initial_url.to_string();
    let mut send_api_headers = github_api_headers;
    let mut result: Result<Vec<u8>, String> = Err("Too many redirects".into());

    for _hop in 0..7 {
        let Some((host, port, path)) = split_https_github_url(&current_url) else {
            result = Err("Blocked non-GitHub or insecure URL".into());
            break;
        };
        let host_w: Vec<u16> = host.encode_utf16().chain(Some(0)).collect();
        let path_w: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let verb_w: Vec<u16> = "GET".encode_utf16().chain(Some(0)).collect();
        let flags = WINHTTP_FLAG_SECURE;

        unsafe {
            let h_conn = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), port, 0);
            if h_conn.is_null() {
                result = Err("Offline or blocked".into());
                break;
            }
            let h_req = WinHttpOpenRequest(
                h_conn,
                PCWSTR(verb_w.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            );
            if h_req.is_null() {
                let _ = WinHttpCloseHandle(h_conn);
                result = Err("Request init failed".into());
                break;
            }

            // Disable automatic redirect so we strip GitHub API headers before hitting CDN blobs
            let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            let _ = WinHttpSetOption(
                Some(h_req),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(std::slice::from_raw_parts(
                    (&policy as *const u32) as *const u8,
                    std::mem::size_of::<u32>(),
                )),
            );

            if send_api_headers {
                let hdrs: Vec<u16> = "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n"
                    .encode_utf16()
                    .collect();
                let _ = WinHttpAddRequestHeaders(
                    h_req,
                    &hdrs,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                );
            }

            let sent = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();

            if !sent {
                let _ = WinHttpCloseHandle(h_req);
                let _ = WinHttpCloseHandle(h_conn);
                result = Err("Offline — check internet".into());
                break;
            }

            let mut status: u32 = 0;
            let mut status_sz: u32 = std::mem::size_of::<u32>() as u32;
            let _ = WinHttpQueryHeaders(
                h_req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut _),
                &mut status_sz,
                std::ptr::null_mut(),
            );

            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let mut loc_buf = vec![0u16; 2048];
                let mut loc_bytes = (loc_buf.len() * 2) as u32;
                let got_loc = WinHttpQueryHeaders(
                    h_req,
                    WINHTTP_QUERY_LOCATION,
                    PCWSTR::null(),
                    Some(loc_buf.as_mut_ptr() as *mut _),
                    &mut loc_bytes,
                    std::ptr::null_mut(),
                )
                .is_ok();
                let _ = WinHttpCloseHandle(h_req);
                let _ = WinHttpCloseHandle(h_conn);
                if !got_loc {
                    result = Err("Redirect missing target".into());
                    break;
                }
                let chars = (loc_bytes as usize / 2).min(loc_buf.len());
                let next_loc = String::from_utf16_lossy(&loc_buf[..chars])
                    .trim_matches('\0')
                    .trim()
                    .to_string();
                if next_loc.starts_with("https://") {
                    if !next_loc.contains("api.github.com") {
                        send_api_headers = false;
                    }
                    current_url = next_loc;
                    continue;
                } else if next_loc.starts_with('/') {
                    current_url = format!("https://{host}{next_loc}");
                    continue;
                } else {
                    result = Err("Blocked insecure redirect".into());
                    break;
                }
            }

            if !(200..300).contains(&status) {
                let _ = WinHttpCloseHandle(h_req);
                let _ = WinHttpCloseHandle(h_conn);
                result = Err(if status == 403 {
                    "GitHub rate limit — try later".into()
                } else if status == 404 {
                    "No releases published yet".into()
                } else {
                    format!("GitHub HTTP {status}")
                });
                break;
            }

            let mut content_len: u32 = 0;
            let mut cl_sz: u32 = std::mem::size_of::<u32>() as u32;
            let header_len = if WinHttpQueryHeaders(
                h_req,
                WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut content_len as *mut u32 as *mut _),
                &mut cl_sz,
                std::ptr::null_mut(),
            )
            .is_ok()
            {
                content_len as u64
            } else {
                expected_total
            };

            let mut body = Vec::with_capacity((header_len as usize).min(4 * 1024 * 1024));
            let mut overflow = false;
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let to_read = avail.min(65536) as usize;
                let mut chunk = vec![0u8; to_read];
                let mut got: u32 = 0;
                if WinHttpReadData(
                    h_req,
                    chunk.as_mut_ptr() as *mut _,
                    to_read as u32,
                    &mut got,
                )
                .is_err()
                    || got == 0
                {
                    break;
                }
                if body.len() + got as usize > max_bytes {
                    overflow = true;
                    break;
                }
                body.extend_from_slice(&chunk[..got as usize]);
                on_progress(body.len() as u64, header_len);
            }

            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_conn);

            result = if overflow {
                Err("Update file exceeds size limit".into())
            } else {
                Ok(body)
            };
            break;
        }
    }

    unsafe {
        let _ = WinHttpCloseHandle(session);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_works() {
        let v440 = parse_semver("4.4.0").unwrap();
        let v500 = parse_semver("v5.0.0").unwrap();
        let v500_rc = parse_semver("v5.0.0-rc.1").unwrap();
        let v501 = parse_semver("v5.0.1").unwrap();

        assert!(is_newer_version(v500, v440));
        assert!(is_newer_version(v501, v500));
        assert!(is_newer_version(v500, v500_rc));
        assert!(!is_newer_version(v500, v500));
        assert!(!is_newer_version(v440, v500));
    }

    #[test]
    fn url_splitter_enforces_https_github_allowlist() {
        let (host, port, path) =
            split_https_github_url("https://objects.githubusercontent.com/dl/file.exe?token=abc")
                .unwrap();
        assert_eq!(host, "objects.githubusercontent.com");
        assert_eq!(port, 443);
        assert_eq!(path, "/dl/file.exe?token=abc");

        assert!(split_https_github_url("https://api.github.com/repos/HANDOFLORDD/onyx/releases/latest").is_some());
        assert!(split_https_github_url("http://github.com/HANDOFLORDD/onyx").is_none());
        assert!(split_https_github_url("https://evilgithub.com/file.exe").is_none());
        assert!(split_https_github_url("https://evil.githubusercontent.com.attacker.io/a").is_none());
    }

    #[test]
    fn sha256_matches_nist_vectors_and_sums_parser() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let sums = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  RustyNotch-v5.0.0-x64.exe\n";
        assert_eq!(
            parse_sha256_for_asset(sums, "RustyNotch-v5.0.0-x64.exe").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert!(parse_sha256_for_asset(sums, "other.exe").is_none());
    }

    #[test]
    fn asset_picker_prefers_standalone_exe() {
        let assets = vec![
            GitHubAsset {
                name: "RustyNotchSetup-v5.0.1-x64.exe".into(),
                browser_download_url: "https://example.com/setup.exe".into(),
                size: 1_500_000,
            },
            GitHubAsset {
                name: "rustynotch.exe".into(),
                browser_download_url: "https://example.com/rustynotch.exe".into(),
                size: 1_700_000,
            },
            GitHubAsset {
                name: "SHA256SUMS.txt".into(),
                browser_download_url: "https://example.com/sums.txt".into(),
                size: 200,
            },
        ];
        let picked = pick_standalone_exe_asset(&assets).unwrap();
        assert_eq!(picked.name, "rustynotch.exe");
    }
}
