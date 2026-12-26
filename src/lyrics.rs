//! Non-blocking synced lyrics engine using free LRCLIB API over native WinHTTP (zero extra crates).

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
};

#[derive(Clone, Debug, Default)]
pub struct LyricsSnapshot {
    pub track_key: String,
    pub lines: Vec<(f64, String)>,
}

impl LyricsSnapshot {
    /// Returns `(current_line, next_line)` synced to `pos_secs`.
    pub fn current_and_next(&self, pos_secs: f64) -> Option<(&str, Option<&str>)> {
        if self.lines.is_empty() {
            return None;
        }
        let t = pos_secs + 0.18;
        let idx = match self.lines.binary_search_by(|(ts, _)| {
            ts.partial_cmp(&t).unwrap_or(std::cmp::Ordering::Equal)
        }) {
            Ok(i) => i,
            Err(0) => return Some(("", self.lines.first().map(|(_, s)| s.as_str()))),
            Err(i) => i - 1,
        };
        let cur = self.lines.get(idx).map(|(_, s)| s.as_str())?;
        let next = self.lines.get(idx + 1).map(|(_, s)| s.as_str());
        Some((cur, next))
    }
}

struct FetchReq {
    key: String,
    title: String,
    artist: String,
    duration_secs: f64,
}

pub struct LyricsEngine {
    shared: Arc<Mutex<LyricsSnapshot>>,
    tx: Sender<FetchReq>,
    last_requested_key: String,
}

impl LyricsEngine {
    pub fn new() -> Self {
        let shared = Arc::new(Mutex::new(LyricsSnapshot::default()));
        let worker_shared = Arc::clone(&shared);
        let (tx, rx) = mpsc::channel::<FetchReq>();

        let _ = thread::Builder::new()
            .name("onyx-lyrics".to_string())
            .spawn(move || {
                let mut cache: HashMap<String, Vec<(f64, String)>> = HashMap::new();
                while let Ok(first) = rx.recv() {
                    let mut req = first;
                    // Drain to latest track if user skips fast
                    while let Ok(newer) = rx.try_recv() {
                        req = newer;
                    }
                    let lines = if let Some(hit) = cache.get(&req.key) {
                        hit.clone()
                    } else {
                        let fetched = fetch_lrclib(&req.title, &req.artist, req.duration_secs)
                            .unwrap_or_default();
                        if cache.len() >= 48 {
                            cache.clear();
                        }
                        cache.insert(req.key.clone(), fetched.clone());
                        fetched
                    };
                    if let Ok(mut guard) = worker_shared.lock() {
                        guard.track_key = req.key;
                        guard.lines = lines;
                    }
                }
            });

        Self {
            shared,
            tx,
            last_requested_key: String::new(),
        }
    }

    pub fn update_track(&mut self, enabled: bool, has_session: bool, title: &str, artist: &str, duration_secs: f64) {
        if !enabled || !has_session || title.trim().is_empty() {
            if !self.last_requested_key.is_empty() {
                self.last_requested_key.clear();
                if let Ok(mut g) = self.shared.lock() {
                    g.track_key.clear();
                    g.lines.clear();
                }
            }
            return;
        }
        let clean_t = clean_title(title);
        let clean_a = clean_artist(artist);
        let key = format!("{}|{}", clean_a.to_lowercase(), clean_t.to_lowercase());
        if key == self.last_requested_key {
            return;
        }
        self.last_requested_key = key.clone();
        if let Ok(mut g) = self.shared.lock() {
            g.track_key = key.clone();
            g.lines.clear();
        }
        let _ = self.tx.send(FetchReq {
            key,
            title: clean_t,
            artist: clean_a,
            duration_secs,
        });
    }

    pub fn snapshot(&self) -> LyricsSnapshot {
        self.shared.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

fn clean_title(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for suffix in [
        " - YouTube",
        " (Official Video)",
        " (Official Music Video)",
        " (Official Audio)",
        " [Official Video]",
        " [Official Audio]",
        " (Lyrics)",
        " (Lyric Video)",
    ] {
        if let Some(pos) = s.to_lowercase().find(&suffix.to_lowercase()) {
            s.truncate(pos);
        }
    }
    s.trim().to_string()
}

fn clean_artist(raw: &str) -> String {
    // Strip " — Album Name" if present
    let base = raw.split(" — ").next().unwrap_or(raw);
    let base = base.split(" - Topic").next().unwrap_or(base);
    base.trim().to_string()
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn fetch_lrclib(title: &str, artist: &str, duration_secs: f64) -> Option<Vec<(f64, String)>> {
    if title.is_empty() {
        return None;
    }
    let path = if !artist.is_empty() && duration_secs > 10.0 {
        format!(
            "/api/get?artist_name={}&track_name={}&duration={}",
            url_encode(artist),
            url_encode(title),
            duration_secs.round() as u32
        )
    } else if !artist.is_empty() {
        format!(
            "/api/get?artist_name={}&track_name={}",
            url_encode(artist),
            url_encode(title)
        )
    } else {
        format!("/api/search?q={}", url_encode(title))
    };

    let body = http_get_https("lrclib.net", &path)?;
    let val: serde_json::Value = serde_json::from_str(&body).ok()?;
    let synced = if val.is_array() {
        val.as_array()?
            .iter()
            .find_map(|item| item.get("syncedLyrics").and_then(|v| v.as_str()))
    } else {
        val.get("syncedLyrics").and_then(|v| v.as_str())
    }?;

    let parsed = parse_lrc(synced);
    if parsed.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

fn parse_lrc(raw: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while rest.starts_with('[') {
            let Some(close) = rest.find(']') else { break };
            let tag = &rest[1..close];
            if let Some(secs) = parse_lrc_timestamp(tag) {
                stamps.push(secs);
            }
            rest = rest[close + 1..].trim_start();
        }
        let text = rest.trim();
        if text.is_empty() {
            continue;
        }
        for ts in stamps {
            out.push((ts, text.to_string()));
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn parse_lrc_timestamp(tag: &str) -> Option<f64> {
    let (m_str, s_str) = tag.split_once(':')?;
    let mins: f64 = m_str.trim().parse().ok()?;
    let secs: f64 = s_str.trim().parse().ok()?;
    if mins >= 0.0 && (0.0..60.0).contains(&secs) {
        Some(mins * 60.0 + secs)
    } else {
        None
    }
}

fn http_get_https(host: &str, path: &str) -> Option<String> {
    unsafe {
        let session = WinHttpOpen(
            w!("RustyNotch/5.0 (https://github.com/HANDOFLORDD/rustynotch)"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session, 3000, 3000, 3000, 4000);
        let host_h = HSTRING::from(host);
        let conn = WinHttpConnect(session, &host_h, 443, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            return None;
        }
        let path_h = HSTRING::from(path);
        let req = WinHttpOpenRequest(
            conn,
            w!("GET"),
            &path_h,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return None;
        }
        let ok = WinHttpSendRequest(req, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
        let mut buf = Vec::with_capacity(4096);
        if ok {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let to_read = (avail as usize).min(16384);
                let mut chunk = vec![0u8; to_read];
                let mut read: u32 = 0;
                if WinHttpReadData(
                    req,
                    chunk.as_mut_ptr() as *mut c_void,
                    to_read as u32,
                    &mut read,
                )
                .is_err()
                    || read == 0
                {
                    break;
                }
                buf.extend_from_slice(&chunk[..read as usize]);
                if buf.len() > 131_072 {
                    break;
                }
            }
        }
        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(conn);
        let _ = WinHttpCloseHandle(session);
        if buf.is_empty() {
            None
        } else {
            String::from_utf8(buf).ok()
        }
    }
}
