//! Native Windows UI Automation Browser Truth Verifier & Keyless YouTube Metadata Recovery.
//!
//! Solves the classic Chromium/Brave + YouTube SMTC poisoning bugs:
//! 1. Hovering a recommended YouTube thumbnail triggers an inline `<video>` preview that
//!    overwrites Windows SMTC with the hovered video's title, channel, thumbnail, and `0/0` LIVE
//!    timeline — and YouTube never restores SMTC back to the real playing video!
//! 2. Multi-tab browser sessions where Chromium's single SMTC slot stays stuck on a stale/muted tab
//!    while another tab is the one actually outputting audio (`- Audio playing`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, VARIANT};
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCondition, IUIAutomationElement,
    IUIAutomationSelectionItemPattern, IUIAutomationValuePattern, TreeScope_Descendants,
    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_SelectionItemPatternId,
    UIA_TabItemControlTypeId, UIA_ValuePatternId,
};

#[derive(Clone, Debug)]
pub struct BrowserTabTruth {
    pub clean_title: String,
    pub site: Option<String>,
    pub is_video: bool,
    pub is_selected: bool,
    pub audio_playing: bool,
    pub video_id: Option<String>,
}

#[derive(Clone, Debug)]
pub enum BrowserVerifyResult {
    /// SMTC already agrees with the real playing browser tab.
    Match,
    /// SMTC is stale / poisoned by a hover preview or another tab — override with ground truth!
    Override(BrowserTabTruth),
}

struct CachedBrowserProbe {
    last_probe_at: Instant,
    last_hwnd: isize,
    last_win_title: String,
    last_smtc_title: String,
    last_smtc_live: bool,
    last_result: BrowserVerifyResult,
    last_audio_tab: Option<BrowserTabTruth>,
}

pub struct BrowserTruthInspector {
    uia: Option<IUIAutomation>,
    cond_tab: Option<IUIAutomationCondition>,
    cond_edit: Option<IUIAutomationCondition>,
    init_attempted: bool,
    probes: HashMap<String, CachedBrowserProbe>,
    /// Remembers YouTube video IDs by normalized tab title so background tabs keep thumbnails/channel!
    title_to_yt_id: HashMap<String, String>,
}

impl BrowserTruthInspector {
    pub fn new() -> Self {
        Self {
            uia: None,
            cond_tab: None,
            cond_edit: None,
            init_attempted: false,
            probes: HashMap::new(),
            title_to_yt_id: HashMap::new(),
        }
    }

    pub fn clear_cache(&mut self) {
        self.probes.clear();
    }

    fn ensure_uia(&mut self) -> bool {
        if self.uia.is_some() {
            return true;
        }
        if self.init_attempted {
            return false;
        }
        self.init_attempted = true;
        unsafe {
            let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else {
                return false;
            };
            let v_tab = VARIANT::from(UIA_TabItemControlTypeId.0);
            let v_edit = VARIANT::from(UIA_EditControlTypeId.0);
            let Ok(cond_tab) = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &v_tab) else {
                return false;
            };
            let Ok(cond_edit) = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &v_edit) else {
                return false;
            };
            self.uia = Some(uia);
            self.cond_tab = Some(cond_tab);
            self.cond_edit = Some(cond_edit);
            true
        }
    }

    /// Cross-checks a browser SMTC session against the live browser tabs via Windows UI Automation.
    /// Zero-cost bypass (~0.00ms) when the visible window title already agrees with SMTC.
    #[allow(clippy::too_many_arguments)]
    pub fn verify_smtc(
        &mut self,
        source_key: &str,
        hwnd: HWND,
        raw_win_title: &str,
        smtc_clean_title: &str,
        smtc_is_live: bool,
        smtc_dur_secs: f64,
        wasapi_audible: bool,
    ) -> BrowserVerifyResult {
        if hwnd.0.is_null() {
            return BrowserVerifyResult::Match;
        }

        let (win_clean, win_site, _win_vid) = parse_browser_title(raw_win_title);
        let win_is_media = win_site.is_some();
        let win_matches_smtc = win_is_media && titles_match(&win_clean, smtc_clean_title);

        // Suspicious SMTC signature: YouTube reporting 0/0 LIVE when window title doesn't say LIVE
        let smtc_suspicious_live = smtc_is_live
            && smtc_dur_secs <= 0.5
            && !win_clean.to_ascii_lowercase().contains("live");

        // Fast 0.00ms bypass: active window is already a media tab whose title matches SMTC and timeline isn't suspect!
        if win_matches_smtc && !smtc_suspicious_live {
            if let Some(p) = self.probes.get_mut(source_key) {
                p.last_result = BrowserVerifyResult::Match;
                p.last_win_title = raw_win_title.to_string();
                p.last_smtc_title = smtc_clean_title.to_string();
                p.last_smtc_live = smtc_is_live;
                p.last_probe_at = Instant::now();
            }
            return BrowserVerifyResult::Match;
        }

        let now = Instant::now();
        let hwnd_val = hwnd.0 as isize;

        // Throttle UIA queries to at most once every 1.4s unless window/SMTC/HWND changed
        if let Some(prev) = self.probes.get(source_key) {
            let same_inputs = prev.last_hwnd == hwnd_val
                && prev.last_win_title == raw_win_title
                && prev.last_smtc_title == smtc_clean_title
                && prev.last_smtc_live == smtc_is_live;
            if same_inputs && now.duration_since(prev.last_probe_at) < Duration::from_millis(1400) {
                return prev.last_result.clone();
            }
        }

        if !self.ensure_uia() {
            return BrowserVerifyResult::Match;
        }

        let Some((tabs, root)) = self.scan_tabs(hwnd) else {
            return BrowserVerifyResult::Match;
        };
        if tabs.is_empty() {
            return BrowserVerifyResult::Match;
        }

        let any_tab_matches_smtc = tabs.iter().any(|t| titles_match(&t.clean_title, smtc_clean_title));

        // Priority 1: Selected tab with "Audio playing"
        // Priority 2: Any tab with "Audio playing" (background YouTube/Music while reading GitHub!)
        let playing_tab = tabs
            .iter()
            .find(|t| t.audio_playing && t.is_selected)
            .or_else(|| tabs.iter().find(|t| t.audio_playing))
            .cloned();

        let selected_media_tab = tabs
            .iter()
            .find(|t| t.is_selected && t.site.is_some())
            .cloned();

        let prev_audio_tab = self
            .probes
            .get(source_key)
            .and_then(|p| p.last_audio_tab.clone());

        // Decide ground truth
        let mut chosen_override: Option<BrowserTabTruth> = None;

        if let Some(mut pt) = playing_tab {
            // Opportunistically capture video_id while this playing tab is selected so we remember it if user switches tabs later
            if pt.is_selected && is_youtube_site(pt.site.as_deref()) {
                let norm = normalize_title_key(&pt.clean_title);
                if let Some(vid) = self.title_to_yt_id.get(&norm).cloned() {
                    pt.video_id = Some(vid);
                } else if let Some(vid) = self.read_youtube_id_from_address_bar(&root) {
                    if self.title_to_yt_id.len() > 64 {
                        self.title_to_yt_id.clear();
                    }
                    self.title_to_yt_id.insert(norm, vid.clone());
                    pt.video_id = Some(vid);
                }
            } else if is_youtube_site(pt.site.as_deref()) {
                let norm = normalize_title_key(&pt.clean_title);
                pt.video_id = self.title_to_yt_id.get(&norm).cloned();
            }

            if !titles_match(&pt.clean_title, smtc_clean_title) {
                // SMTC is definitively reporting a DIFFERENT video than the tab actually playing audio!
                chosen_override = Some(pt.clone());
            }

            self.store_probe(
                source_key,
                hwnd_val,
                raw_win_title,
                smtc_clean_title,
                smtc_is_live,
                chosen_override
                    .clone()
                    .map(BrowserVerifyResult::Override)
                    .unwrap_or(BrowserVerifyResult::Match),
                Some(pt),
            );
            return chosen_override
                .map(BrowserVerifyResult::Override)
                .unwrap_or(BrowserVerifyResult::Match);
        }

        // No tab currently has "Audio playing" (e.g. user paused the real video, or browser doesn't annotate tab audio).
        // If NO open tab matches SMTC at all (classic ghost YouTube hover preview!), recover the real media tab!
        if !any_tab_matches_smtc {
            let fallback_tab = selected_media_tab.or_else(|| {
                prev_audio_tab.and_then(|prev| {
                    tabs.iter()
                        .find(|t| titles_match(&t.clean_title, &prev.clean_title))
                        .cloned()
                })
            });
            if let Some(mut ft) = fallback_tab {
                if ft.is_selected && is_youtube_site(ft.site.as_deref()) {
                    let norm = normalize_title_key(&ft.clean_title);
                    if let Some(vid) = self.title_to_yt_id.get(&norm).cloned() {
                        ft.video_id = Some(vid);
                    } else if let Some(vid) = self.read_youtube_id_from_address_bar(&root) {
                        if self.title_to_yt_id.len() > 64 {
                            self.title_to_yt_id.clear();
                        }
                        self.title_to_yt_id.insert(norm, vid.clone());
                        ft.video_id = Some(vid);
                    }
                } else if is_youtube_site(ft.site.as_deref()) {
                    let norm = normalize_title_key(&ft.clean_title);
                    ft.video_id = self.title_to_yt_id.get(&norm).cloned();
                }
                // Reflect honest playback state when audio isn't active
                ft.audio_playing = wasapi_audible;
                chosen_override = Some(ft);
            }
        }

        let res = chosen_override
            .map(BrowserVerifyResult::Override)
            .unwrap_or(BrowserVerifyResult::Match);

        self.store_probe(
            source_key,
            hwnd_val,
            raw_win_title,
            smtc_clean_title,
            smtc_is_live,
            res.clone(),
            None,
        );
        res
    }

    #[allow(clippy::too_many_arguments)]
    fn store_probe(
        &mut self,
        source_key: &str,
        hwnd_val: isize,
        raw_win_title: &str,
        smtc_clean_title: &str,
        smtc_is_live: bool,
        result: BrowserVerifyResult,
        audio_tab: Option<BrowserTabTruth>,
    ) {
        let prev_audio = audio_tab.or_else(|| {
            self.probes
                .get(source_key)
                .and_then(|p| p.last_audio_tab.clone())
        });
        self.probes.insert(
            source_key.to_string(),
            CachedBrowserProbe {
                last_probe_at: Instant::now(),
                last_hwnd: hwnd_val,
                last_win_title: raw_win_title.to_string(),
                last_smtc_title: smtc_clean_title.to_string(),
                last_smtc_live: smtc_is_live,
                last_result: result,
                last_audio_tab: prev_audio,
            },
        );
    }

    fn scan_tabs(&self, hwnd: HWND) -> Option<(Vec<BrowserTabTruth>, IUIAutomationElement)> {
        let uia = self.uia.as_ref()?;
        let cond_tab = self.cond_tab.as_ref()?;
        unsafe {
            let root = uia.ElementFromHandle(hwnd).ok()?;
            let arr = root.FindAll(TreeScope_Descendants, cond_tab).ok()?;
            let len = arr.Length().unwrap_or(0).clamp(0, 120);
            let mut tabs = Vec::with_capacity(len as usize);

            for i in 0..len {
                let Ok(el) = arr.GetElement(i) else { continue };
                let Ok(name_bstr) = el.CurrentName() else { continue };
                let raw_name = name_bstr.to_string();
                if raw_name.trim().is_empty() {
                    continue;
                }

                let low = raw_name.to_ascii_lowercase();
                let audio_muted = low.contains("audio muted") || low.contains("muted tab");
                let audio_playing = !audio_muted
                    && (low.contains(" - audio playing")
                        || low.contains(" - playing audio")
                        || low.ends_with(" audio playing"));

                let is_selected = el
                    .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                    .ok()
                    .and_then(|pat| pat.CurrentIsSelected().ok())
                    .map(|b| b.as_bool())
                    .unwrap_or(false);

                let (clean_title, site, is_video) = parse_browser_title(&raw_name);
                if clean_title.is_empty() {
                    continue;
                }

                tabs.push(BrowserTabTruth {
                    clean_title,
                    site,
                    is_video,
                    is_selected,
                    audio_playing,
                    video_id: None,
                });
            }

            Some((tabs, root))
        }
    }

    fn read_youtube_id_from_address_bar(&self, root: &IUIAutomationElement) -> Option<String> {
        let cond_edit = self.cond_edit.as_ref()?;
        unsafe {
            let arr = root.FindAll(TreeScope_Descendants, cond_edit).ok()?;
            let len = arr.Length().unwrap_or(0).clamp(0, 12);
            for i in 0..len {
                let Ok(el) = arr.GetElement(i) else { continue };
                let Ok(pat) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) else {
                    continue;
                };
                let Ok(val) = pat.CurrentValue() else { continue };
                let url = val.to_string();
                if let Some(vid) = extract_youtube_video_id(&url) {
                    return Some(vid);
                }
            }
        }
        None
    }
}

/// Non-blocking cache for keyless YouTube oEmbed metadata + thumbnail recovery.
/// Strict host allowlist: ONLY `www.youtube.com` and `i.ytimg.com`.
#[derive(Clone)]
pub struct YtRecoveredData {
    pub author: String,
    pub thumb_bytes: Option<Vec<u8>>,
}

enum YtCacheEntry {
    Pending,
    Ready(YtRecoveredData),
    Failed(Instant),
}

#[derive(Clone)]
pub struct YtRecoveryCache {
    inner: Arc<Mutex<HashMap<String, YtCacheEntry>>>,
}

impl YtRecoveryCache {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn get_or_spawn(&self, video_id: &str, on_ready: impl FnOnce() + Send + 'static) -> Option<YtRecoveredData> {
        if !is_valid_yt_id(video_id) {
            return None;
        }
        {
            let mut map = self.inner.lock().ok()?;
            if let Some(entry) = map.get(video_id) {
                match entry {
                    YtCacheEntry::Ready(data) => return Some(data.clone()),
                    YtCacheEntry::Pending => return None,
                    YtCacheEntry::Failed(t) if t.elapsed() < Duration::from_secs(60) => return None,
                    YtCacheEntry::Failed(_) => {}
                }
            }
            if map.len() > 48 {
                map.clear();
            }
            map.insert(video_id.to_string(), YtCacheEntry::Pending);
        }

        let vid = video_id.to_string();
        let store = Arc::clone(&self.inner);
        thread::spawn(move || {
            let fetched = fetch_youtube_oembed_and_thumb(&vid);
            if let Ok(mut map) = store.lock() {
                match fetched {
                    Some(data) => {
                        map.insert(vid, YtCacheEntry::Ready(data));
                    }
                    None => {
                        map.insert(vid, YtCacheEntry::Failed(Instant::now()));
                    }
                }
            }
            on_ready();
        });
        None
    }
}

fn fetch_youtube_oembed_and_thumb(video_id: &str) -> Option<YtRecoveredData> {
    if !is_valid_yt_id(video_id) {
        return None;
    }
    let oembed_path = format!(
        "/oembed?url=https://www.youtube.com/watch?v={}&format=json",
        video_id
    );
    let author = winhttp_get_https("www.youtube.com", &oembed_path)
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("author_name").and_then(|a| a.as_str()).map(|s| s.trim().to_string()))
        .unwrap_or_default();

    let thumb_path = format!("/vi/{}/hqdefault.jpg", video_id);
    let thumb_bytes = winhttp_get_https("i.ytimg.com", &thumb_path).filter(|b| b.len() >= 1024);

    if author.is_empty() && thumb_bytes.is_none() {
        return None;
    }
    Some(YtRecoveredData {
        author,
        thumb_bytes,
    })
}

fn winhttp_get_https(host: &str, path: &str) -> Option<Vec<u8>> {
    // Hardcoded security allowlist: never connect to arbitrary hosts from here.
    if host != "www.youtube.com" && host != "i.ytimg.com" {
        return None;
    }
    let ua: Vec<u16> = "RustyNotch/5.0".encode_utf16().chain(Some(0)).collect();
    let host_w: Vec<u16> = host.encode_utf16().chain(Some(0)).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let verb_w: Vec<u16> = "GET".encode_utf16().chain(Some(0)).collect();

    unsafe {
        let h_sess = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_sess.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(h_sess, 3000, 3000, 3000, 4500);

        let h_conn = WinHttpConnect(h_sess, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_conn.is_null() {
            let _ = WinHttpCloseHandle(h_sess);
            return None;
        }
        let h_req = WinHttpOpenRequest(
            h_conn,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_conn);
            let _ = WinHttpCloseHandle(h_sess);
            return None;
        }

        let sent = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();

        let mut status: u32 = 0;
        let mut sz: u32 = std::mem::size_of::<u32>() as u32;
        let ok = sent
            && WinHttpQueryHeaders(
                h_req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut _),
                &mut sz,
                std::ptr::null_mut(),
            )
            .is_ok()
            && (200..300).contains(&status);

        let mut body = Vec::new();
        if ok {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let to_read = avail.min(65536) as usize;
                let mut chunk = vec![0u8; to_read];
                let mut got: u32 = 0;
                if WinHttpReadData(h_req, chunk.as_mut_ptr() as *mut _, to_read as u32, &mut got).is_err()
                    || got == 0
                {
                    break;
                }
                body.extend_from_slice(&chunk[..got as usize]);
                if body.len() > 1024 * 1024 {
                    break;
                }
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_conn);
        let _ = WinHttpCloseHandle(h_sess);

        if ok && !body.is_empty() {
            Some(body)
        } else {
            None
        }
    }
}

fn is_youtube_site(site: Option<&str>) -> bool {
    matches!(site, Some("YouTube") | Some("YT Music"))
}

pub fn is_valid_yt_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn extract_youtube_video_id(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let low = trimmed.to_ascii_lowercase();
    if !low.contains("youtube.com") && !low.contains("youtu.be") {
        return None;
    }

    // 1. watch?v=XXXXXXXXXXX or &v=XXXXXXXXXXX
    if let Some(pos) = low.find("?v=").or_else(|| low.find("&v=")) {
        let rest = &trimmed[pos + 3..];
        let cand: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if is_valid_yt_id(&cand) {
            return Some(cand);
        }
    }

    // 2. /shorts/ID, /live/ID, youtu.be/ID
    for marker in ["/shorts/", "/live/", "youtu.be/"] {
        if let Some(pos) = low.find(marker) {
            let rest = &trimmed[pos + marker.len()..];
            let cand: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if is_valid_yt_id(&cand) {
                return Some(cand);
            }
        }
    }

    None
}

/// Cleans a Chromium/Firefox tab or window title into `(clean_title, site_label, is_video)`.
pub fn parse_browser_title(raw: &str) -> (String, Option<String>, bool) {
    let mut s = raw.trim().to_string();

    // Strip leading notification count like "(3) Video Title"
    if let Some(rest) = s.strip_prefix('(') {
        if let Some(end) = rest.find(')') {
            let num = &rest[..end];
            if !num.is_empty() && num.len() <= 4 && num.chars().all(|c| c.is_ascii_digit() || c == '+') {
                s = rest[end + 1..].trim().to_string();
            }
        }
    }

    // Strip Chromium tab memory telemetry suffixes (e.g. " - High memory usage - 888 MB", " - Memory usage - 335 MB")
    for marker in [" - High memory usage", " - Memory usage", " - Inactive tab"] {
        if let Some(idx) = find_ci(&s, marker) {
            s.truncate(idx);
            s = s.trim().to_string();
        }
    }

    // Strip audio/browser suffixes repeatedly from the tail
    let tail_suffixes = [
        " - Audio playing",
        " - Playing audio",
        " - Audio muted",
        " - Brave",
        " - Google Chrome",
        " - Microsoft\u{200b} Edge",
        " - Microsoft Edge",
        " — Mozilla Firefox",
        " - Mozilla Firefox",
        " — Zen Browser",
        " - Opera",
        " - Vivaldi",
    ];
    loop {
        let mut changed = false;
        for suf in tail_suffixes {
            if let Some(stripped) = strip_suffix_ci(&s, suf) {
                s = stripped.trim().to_string();
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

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

    let mut site = None;
    let mut is_video = false;
    for (suf, label, vid) in site_suffixes {
        if let Some(stripped) = strip_suffix_ci(&s, suf) {
            s = stripped.trim().to_string();
            site = Some(label.to_string());
            is_video = vid;
            break;
        }
    }

    (s, site, is_video)
}

fn normalize_title_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        } else if !prev_space && !out.is_empty() {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

/// Returns true if two media titles refer to the same video/track (robust against ellipsis truncation & punctuation).
pub fn titles_match(a: &str, b: &str) -> bool {
    let na = normalize_title_key(a);
    let nb = normalize_title_key(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    if na == nb || na.contains(&nb) || nb.contains(&na) {
        return true;
    }
    let words_a: Vec<&str> = na.split_whitespace().filter(|w| w.len() >= 3).collect();
    let words_b: Vec<&str> = nb.split_whitespace().filter(|w| w.len() >= 3).collect();
    if words_a.is_empty() || words_b.is_empty() {
        return false;
    }
    let common = words_a.iter().filter(|w| words_b.contains(w)).count();
    let denom = words_a.len().min(words_b.len()).max(1);
    common * 100 / denom >= 55
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    if !haystack.is_ascii() {
        // Safe char-boundary fallback for Unicode titles
        let h_low = haystack.to_ascii_lowercase();
        let n_low = needle.to_ascii_lowercase();
        let idx = h_low.find(&n_low)?;
        return if haystack.is_char_boundary(idx) {
            Some(idx)
        } else {
            None
        };
    }
    haystack
        .to_ascii_lowercase()
        .find(&needle.to_ascii_lowercase())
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
