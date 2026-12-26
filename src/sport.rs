use crate::config::OnyxConfig;
use crate::icons::IconBuffer;
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICBitmapSource,
    IWICImagingFactory, WICBitmapCacheOnDemand, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapInterpolationModeHighQualityCubic,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};

#[derive(Clone, Copy, Debug)]
pub struct ClubPreset {
    pub sport_slug: &'static str,  // "soccer", "basketball", "football", "hockey", "baseball"
    pub league_slug: &'static str, // "all", "nba", "nfl", "nhl", "mlb"
    pub id: &'static str,
    pub name: &'static str,
    pub abbr: &'static str,
    pub group: u8, // 0=Football, 1=NBA, 2=NFL, 3=NHL, 4=MLB
    pub color_hex: u32,
}

pub fn sport_logo_key(league_slug: &str, team_id: &str) -> String {
    if league_slug.is_empty() || league_slug == "all" || league_slug == "soccer" {
        team_id.to_string()
    } else {
        format!("{}_{}", league_slug, team_id)
    }
}

pub fn sport_display_label(sport_slug: &str, league_slug: &str) -> &'static str {
    match (sport_slug, league_slug) {
        ("basketball", "nba") => "NBA",
        ("football", "nfl") => "NFL",
        ("hockey", "nhl") => "NHL",
        ("baseball", "mlb") => "MLB",
        _ => "Football",
    }
}

pub const CLUB_PRESETS: &[ClubPreset] = &[
    // 0: Football / Soccer (World Giants — search finds any club worldwide!)
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "86", name: "Real Madrid", abbr: "RMA", group: 0, color_hex: 0xD4AF37 },
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "83", name: "Barcelona", abbr: "BAR", group: 0, color_hex: 0xA50044 },
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "382", name: "Man City", abbr: "MCI", group: 0, color_hex: 0x6CABDD },
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "359", name: "Arsenal", abbr: "ARS", group: 0, color_hex: 0xEF0107 },
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "364", name: "Liverpool", abbr: "LIV", group: 0, color_hex: 0xC8102E },
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "132", name: "Bayern Munich", abbr: "BAY", group: 0, color_hex: 0xDC052D },
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "160", name: "PSG", abbr: "PSG", group: 0, color_hex: 0x1D4ED8 },
    ClubPreset { sport_slug: "soccer", league_slug: "all", id: "817", name: "Al-Nassr", abbr: "NSR", group: 0, color_hex: 0xFACC15 },
    // 1: NBA Basketball (verified live ESPN IDs)
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "13", name: "Lakers", abbr: "LAL", group: 1, color_hex: 0xFDB927 },
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "2", name: "Celtics", abbr: "BOS", group: 1, color_hex: 0x008348 },
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "9", name: "Warriors", abbr: "GS", group: 1, color_hex: 0x1D428A },
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "7", name: "Nuggets", abbr: "DEN", group: 1, color_hex: 0xFEC524 },
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "15", name: "Bucks", abbr: "MIL", group: 1, color_hex: 0x16A34A },
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "14", name: "Heat", abbr: "MIA", group: 1, color_hex: 0xE11D48 },
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "6", name: "Mavericks", abbr: "DAL", group: 1, color_hex: 0x0284C7 },
    ClubPreset { sport_slug: "basketball", league_slug: "nba", id: "18", name: "Knicks", abbr: "NY", group: 1, color_hex: 0xF58426 },
    // 2: NFL American Football (verified live ESPN IDs)
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "12", name: "Chiefs", abbr: "KC", group: 2, color_hex: 0xE31837 },
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "21", name: "Eagles", abbr: "PHI", group: 2, color_hex: 0x006A4E },
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "25", name: "49ers", abbr: "SF", group: 2, color_hex: 0xAA0000 },
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "33", name: "Ravens", abbr: "BAL", group: 2, color_hex: 0x6D28D9 },
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "2", name: "Bills", abbr: "BUF", group: 2, color_hex: 0x0052CC },
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "6", name: "Cowboys", abbr: "DAL", group: 2, color_hex: 0x38BDF8 },
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "8", name: "Lions", abbr: "DET", group: 2, color_hex: 0x0076B6 },
    ClubPreset { sport_slug: "football", league_slug: "nfl", id: "9", name: "Packers", abbr: "GB", group: 2, color_hex: 0x22C55E },
    // 3: NHL Hockey (verified live ESPN IDs)
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "1", name: "Bruins", abbr: "BOS", group: 3, color_hex: 0xFFB81C },
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "13", name: "Rangers", abbr: "NYR", group: 3, color_hex: 0x2563EB },
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "21", name: "Maple Leafs", abbr: "TOR", group: 3, color_hex: 0x0EA5E9 },
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "6", name: "Oilers", abbr: "EDM", group: 3, color_hex: 0xFF4C00 },
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "17", name: "Avalanche", abbr: "COL", group: 3, color_hex: 0x9F1239 },
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "26", name: "Panthers", abbr: "FLA", group: 3, color_hex: 0xE11D48 },
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "37", name: "Golden Knights", abbr: "VGK", group: 3, color_hex: 0xB4975A },
    ClubPreset { sport_slug: "hockey", league_slug: "nhl", id: "9", name: "Stars", abbr: "DAL", group: 3, color_hex: 0x10B981 },
    // 4: MLB Baseball (verified live ESPN IDs)
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "10", name: "Yankees", abbr: "NYY", group: 4, color_hex: 0x64748B },
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "19", name: "Dodgers", abbr: "LAD", group: 4, color_hex: 0x005A9C },
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "15", name: "Braves", abbr: "ATL", group: 4, color_hex: 0xCE1141 },
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "18", name: "Astros", abbr: "HOU", group: 4, color_hex: 0xEB6E1F },
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "22", name: "Phillies", abbr: "PHI", group: 4, color_hex: 0xE81828 },
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "16", name: "Cubs", abbr: "CHC", group: 4, color_hex: 0x0E3386 },
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "2", name: "Red Sox", abbr: "BOS", group: 4, color_hex: 0xBD3039 },
    ClubPreset { sport_slug: "baseball", league_slug: "mlb", id: "21", name: "Mets", abbr: "NYM", group: 4, color_hex: 0xFF5910 },
];

#[derive(Clone, Debug)]
pub struct SportLogoAsset {
    /// Auto-trimmed crisp 128x128 premultiplied BGRA crest for hero cards & picker.
    pub hero: IconBuffer,
    /// Pre-scaled WIC Fant 24x24 premultiplied BGRA crest for razor-sharp compact pills & rows.
    pub mini: IconBuffer,
    /// Average visible luminance (0..255) — if < 56, UI adds a subtle luminous frosted halo on OLED!
    pub avg_lum: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SearchTeamResult {
    pub sport_slug: String,
    pub league_slug: String,
    pub id: String,
    pub name: String,
    pub abbr: String,
    pub league: String,
    pub logo_url: String,
}

mod opt_utc_serde {
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(val: &Option<DateTime<Utc>>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match val {
            Some(dt) => serializer.serialize_some(&dt.to_rfc3339()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<DateTime<Utc>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let opt = Option::<String>::deserialize(deserializer)?;
        Ok(opt.and_then(|s| DateTime::parse_from_rfc3339(&s).ok().map(|dt| dt.with_timezone(&Utc))))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct MatchInfo {
    pub event_id: String,
    pub league: String,
    pub venue: String,
    pub home_id: String,
    pub home_name: String,
    pub home_abbr: String,
    pub home_score: String,
    pub home_logo_url: String,
    pub home_color: u32,
    pub away_id: String,
    pub away_name: String,
    pub away_abbr: String,
    pub away_score: String,
    pub away_logo_url: String,
    pub away_color: u32,
    pub state: String, // "pre", "in", "post"
    pub status_name: String,
    pub status_detail: String,
    pub clock: String,
    pub shootout_note: String, // e.g. "(4-2 P)"
    pub scorers_summary: String, // e.g. "Mbappé 20', Bellingham 64'"
    pub red_cards: u8,
    #[serde(default, with = "opt_utc_serde")]
    pub kickoff_utc: Option<DateTime<Utc>>,
    pub is_favorite_home: bool,
    pub favorite_result: char, // 'W', 'D', 'L', or ' '
}

#[allow(dead_code)]
impl MatchInfo {
    pub fn is_tbd(&self) -> bool {
        self.status_detail.eq_ignore_ascii_case("TBD")
            || self.status_name.eq_ignore_ascii_case("STATUS_SCHEDULED") && self.kickoff_utc.is_none()
    }

    pub fn is_postponed_or_canceled(&self) -> bool {
        let up = self.status_name.to_ascii_uppercase();
        up.contains("CANCELED")
            || up.contains("CANCELLED")
            || up.contains("POSTPONED")
            || up.contains("ABANDONED")
            || self.status_detail.eq_ignore_ascii_case("Postponed")
            || self.status_detail.eq_ignore_ascii_case("Canceled")
    }

    pub fn local_kickoff_label(&self, use_24h: bool) -> String {
        if self.is_tbd() {
            return "TBD".to_string();
        }
        if self.is_postponed_or_canceled() {
            return if self.status_detail.is_empty() {
                "Postponed".to_string()
            } else {
                self.status_detail.clone()
            };
        }
        let Some(utc) = self.kickoff_utc else {
            return self.status_detail.clone();
        };
        let loc: DateTime<Local> = utc.with_timezone(&Local);
        let time_str = format_local_time(&loc, use_24h);
        let today = Local::now().date_naive();
        let d = loc.date_naive();
        if d == today {
            format!("Today · {}", time_str)
        } else if d == today + chrono::Duration::days(1) {
            format!("Tomorrow · {}", time_str)
        } else {
            format!("{} · {}", loc.format("%a %b %d"), time_str)
        }
    }

    /// Clean two-line kickoff split for hero matchday cards: `(primary_time, optional_date_subline)`.
    pub fn local_kickoff_parts(&self, use_24h: bool) -> (String, Option<String>) {
        if self.is_tbd() {
            return ("TBD".to_string(), None);
        }
        if self.is_postponed_or_canceled() {
            let s = if self.status_detail.is_empty() {
                "Postponed".to_string()
            } else {
                self.status_detail.clone()
            };
            return (s, None);
        }
        let Some(utc) = self.kickoff_utc else {
            return (self.status_detail.clone(), None);
        };
        let loc: DateTime<Local> = utc.with_timezone(&Local);
        let time_str = format_local_time(&loc, use_24h);
        let today = Local::now().date_naive();
        let d = loc.date_naive();
        let date_str = if d == today {
            "Today".to_string()
        } else if d == today + chrono::Duration::days(1) {
            "Tomorrow".to_string()
        } else {
            loc.format("%a, %b %d").to_string()
        };
        (time_str, Some(date_str))
    }

    pub fn short_local_date(&self, use_24h: bool) -> String {
        if self.is_tbd() {
            return "TBD".to_string();
        }
        let Some(utc) = self.kickoff_utc else {
            return self.status_detail.clone();
        };
        let loc: DateTime<Local> = utc.with_timezone(&Local);
        let today = Local::now().date_naive();
        let d = loc.date_naive();
        if d == today {
            format_local_time(&loc, use_24h)
        } else {
            loc.format("%b %d").to_string()
        }
    }

    pub fn is_today(&self) -> bool {
        if self.is_tbd() || self.is_postponed_or_canceled() {
            return false;
        }
        let Some(utc) = self.kickoff_utc else {
            return false;
        };
        let loc: DateTime<Local> = utc.with_timezone(&Local);
        loc.date_naive() == Local::now().date_naive()
    }

    pub fn countdown_label(&self) -> String {
        if self.is_tbd() || self.is_postponed_or_canceled() {
            return String::new();
        }
        let Some(utc) = self.kickoff_utc else {
            return String::new();
        };
        let secs = (utc - Utc::now()).num_seconds();
        if secs <= 0 {
            return "Starting now".to_string();
        }
        let mins = secs / 60;
        let hours = mins / 60;
        let days = hours / 24;
        if days > 0 {
            format!("In {}d {}h", days, hours % 24)
        } else if hours > 0 {
            format!("In {}h {}m", hours, mins % 60)
        } else {
            format!("In {}m", mins.max(1))
        }
    }

    pub fn minutes_until_kickoff(&self) -> Option<i64> {
        if self.is_tbd() || self.is_postponed_or_canceled() {
            return None;
        }
        let utc = self.kickoff_utc?;
        Some((utc - Utc::now()).num_seconds() / 60)
    }

    /// Accurate live badge (`HT`, `AET`, `PEN`, `45'+2'`, `Q3 4:21`, `Top 5th`, `67'`).
    pub fn live_clock_badge(&self) -> String {
        let up = self.status_name.to_ascii_uppercase();
        if up.contains("HALFTIME") || self.status_detail.eq_ignore_ascii_case("HT") {
            return "HT".to_string();
        }
        if up.contains("PEN") || self.status_detail.to_ascii_uppercase().contains("PEN") {
            return "PEN".to_string();
        }
        if up.contains("AET") || self.status_detail.to_ascii_uppercase().contains("AET") {
            return "AET".to_string();
        }
        // NBA / NFL / NHL / MLB shortDetail carries period/quarter/inning ("Q3 4:21", "Top 5th", "2nd 12:10")
        let det = self.status_detail.trim();
        if !det.is_empty()
            && (det.contains(" - ")
                || det.starts_with("Q")
                || det.starts_with("Top ")
                || det.starts_with("Bot ")
                || det.starts_with("Mid ")
                || det.starts_with("End ")
                || det.contains("1st")
                || det.contains("2nd")
                || det.contains("3rd")
                || det.contains("4th")
                || det.contains("OT"))
        {
            return det.to_string();
        }
        if !self.clock.is_empty() {
            self.clock.clone()
        } else if !det.is_empty() {
            det.to_string()
        } else {
            "LIVE".to_string()
        }
    }

    /// Clean post-match status tag (`FT`, `AET`, `PEN`).
    pub fn post_status_tag(&self) -> String {
        let up = self.status_name.to_ascii_uppercase();
        let det = self.status_detail.to_ascii_uppercase();
        if up.contains("PEN") || det.contains("PEN") {
            "PEN".to_string()
        } else if up.contains("AET") || det.contains("AET") {
            "AET".to_string()
        } else if self.is_postponed_or_canceled() {
            "PPD".to_string()
        } else {
            "FT".to_string()
        }
    }

    pub fn compact_live_pill(&self) -> String {
        let clk = self.live_clock_badge();
        format!(
            "{} {}-{} {} · {}",
            self.home_abbr, self.home_score, self.away_score, self.away_abbr, clk
        )
    }

    pub fn compact_matchday_pill(&self, use_24h: bool) -> String {
        if let Some(mins) = self.minutes_until_kickoff() {
            if mins <= 0 {
                return format!("{} v {} · Soon", self.home_abbr, self.away_abbr);
            }
            if mins < 180 {
                let h = mins / 60;
                let m = mins % 60;
                let cd = if h > 0 {
                    format!("{}h {:02}m", h, m)
                } else {
                    format!("{}m", m.max(1))
                };
                return format!("{} v {} · {}", self.home_abbr, self.away_abbr, cd);
            }
        }
        let t = self.short_local_date(use_24h);
        format!("{} v {} · {}", self.home_abbr, self.away_abbr, t)
    }
}

fn format_local_time(loc: &DateTime<Local>, use_24h: bool) -> String {
    if use_24h {
        loc.format("%H:%M").to_string()
    } else {
        let raw = loc.format("%I:%M %p").to_string();
        raw.strip_prefix('0').unwrap_or(&raw).to_string()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct CachedSportDisk {
    #[serde(default)]
    sport_slug: String,
    #[serde(default)]
    league_slug: String,
    team_id: String,
    team_name: String,
    team_abbr: String,
    record: String,
    standing: String,
    upcoming: Vec<MatchInfo>,
    recent: Vec<MatchInfo>,
    last_updated_str: String,
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct SportSnapshot {
    pub sport_slug: String,
    pub league_slug: String,
    pub team_id: String,
    pub team_name: String,
    pub team_abbr: String,
    pub record: String,
    pub standing: String,
    pub live_match: Option<MatchInfo>,
    /// Kept for 25 minutes right after Full Time so the idle pill celebrates the final score cleanly!
    pub recent_ft_match: Option<MatchInfo>,
    pub recent_ft_until: Option<Instant>,
    pub upcoming: Vec<MatchInfo>,
    pub recent: Vec<MatchInfo>,
    pub loading: bool,
    pub last_error: String,
    pub last_updated_str: String,
    pub data_version: u64,
    /// Non-empty when a 60m / 30m / 15m pre-match reminder just fired!
    pub active_reminder: Option<String>,
    pub reminder_until: Option<Instant>,
    /// Non-empty for 7s when a goal is scored during a live match!
    pub goal_flash: Option<String>,
    pub goal_flash_until: Option<Instant>,
    /// Live universal multi-sport team search results (Team Picker)
    pub search_results: Vec<SearchTeamResult>,
    pub search_loading: bool,
    /// Decoded transparent 128x128 + 24x24 mini premultiplied BGRA crests keyed by `sport_logo_key`.
    pub logos: HashMap<String, SportLogoAsset>,
    pub logos_version: u64,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum SportCmd {
    SetTeam {
        sport_slug: String,
        league_slug: String,
        team_id: String,
        team_name: String,
    },
    SetReminders {
        r60: bool,
        r30: bool,
        r15: bool,
    },
    SetUse24h(bool),
    RefreshNow,
    PrefetchPresetLogos(u8),
    SearchTeams(String),
    ClearSearch,
    SetEnabled(bool),
}

fn logo_cache_dir() -> PathBuf {
    // v2 directory automatically replaces old light-mode pitch-black crests (e.g. Juventus 111.png)!
    let dir = OnyxConfig::data_dir().join("cache").join("logos_v2");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn sport_state_cache_path(league_slug: &str, team_id: &str) -> PathBuf {
    let dir = OnyxConfig::data_dir().join("cache");
    let _ = fs::create_dir_all(&dir);
    dir.join(format!("sport_{}.json", sport_logo_key(league_slug, team_id)))
}

fn load_cached_sport(sport_slug: &str, league_slug: &str, team_id: &str) -> Option<SportSnapshot> {
    if team_id.is_empty() {
        return None;
    }
    let raw = fs::read_to_string(sport_state_cache_path(league_slug, team_id)).ok()?;
    let disk: CachedSportDisk = serde_json::from_str(&raw).ok()?;
    if disk.team_id != team_id {
        return None;
    }
    Some(SportSnapshot {
        sport_slug: if disk.sport_slug.is_empty() { sport_slug.to_string() } else { disk.sport_slug },
        league_slug: if disk.league_slug.is_empty() { league_slug.to_string() } else { disk.league_slug },
        team_id: disk.team_id,
        team_name: disk.team_name,
        team_abbr: disk.team_abbr,
        record: disk.record,
        standing: disk.standing,
        upcoming: disk.upcoming,
        recent: disk.recent,
        last_updated_str: disk.last_updated_str,
        ..Default::default()
    })
}

fn save_cached_sport(snap: &SportSnapshot) {
    if snap.team_id.is_empty() {
        return;
    }
    let disk = CachedSportDisk {
        sport_slug: snap.sport_slug.clone(),
        league_slug: snap.league_slug.clone(),
        team_id: snap.team_id.clone(),
        team_name: snap.team_name.clone(),
        team_abbr: snap.team_abbr.clone(),
        record: snap.record.clone(),
        standing: snap.standing.clone(),
        upcoming: snap.upcoming.clone(),
        recent: snap.recent.clone(),
        last_updated_str: snap.last_updated_str.clone(),
    };
    let path = sport_state_cache_path(&snap.league_slug, &snap.team_id);
    let tmp = path.with_extension("json.tmp");
    if let Ok(json) = serde_json::to_string(&disk) {
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

/// Persistent WinHTTP session handle (TLS session reuse + zero per-request WinHttpOpen overhead).
struct HttpClient {
    session: *mut std::ffi::c_void,
}

impl HttpClient {
    fn new() -> Self {
        let ua: Vec<u16> = "RustyNotch/5.0".encode_utf16().chain(Some(0)).collect();
        let session = unsafe {
            let h = WinHttpOpen(
                PCWSTR(ua.as_ptr()),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
            if !h.is_null() {
                let _ = WinHttpSetTimeouts(h, 4500, 4500, 4500, 6500);
            }
            h
        };
        Self { session }
    }

    fn get_bytes(&self, host: &str, path: &str, use_https: bool) -> Result<Vec<u8>, String> {
        if self.session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let host_w: Vec<u16> = host.encode_utf16().chain(Some(0)).collect();
        let path_w: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let verb_w: Vec<u16> = "GET".encode_utf16().chain(Some(0)).collect();
        let port: u16 = if use_https { 443 } else { 80 };
        let flags = if use_https { WINHTTP_FLAG_SECURE } else { Default::default() };

        unsafe {
            let h_connect = WinHttpConnect(self.session, PCWSTR(host_w.as_ptr()), port, 0);
            if h_connect.is_null() {
                return Err("WinHttpConnect failed".into());
            }
            let h_req = WinHttpOpenRequest(
                h_connect,
                PCWSTR(verb_w.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            );
            if h_req.is_null() {
                let _ = WinHttpCloseHandle(h_connect);
                return Err("WinHttpOpenRequest failed".into());
            }

            let sent = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();

            let mut status_code: u32 = 0;
            let mut status_sz: u32 = std::mem::size_of::<u32>() as u32;
            let status_ok = if sent {
                WinHttpQueryHeaders(
                    h_req,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    PCWSTR::null(),
                    Some(&mut status_code as *mut u32 as *mut _),
                    &mut status_sz,
                    std::ptr::null_mut(),
                )
                .is_ok()
                    && (200..300).contains(&status_code)
            } else {
                false
            };

            let mut body = Vec::new();
            if status_ok {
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
                    if body.len() > 2 * 1024 * 1024 {
                        break;
                    }
                }
            }

            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);

            if !sent {
                return Err("Network unavailable".into());
            }
            if !status_ok {
                return Err(format!("HTTP {}", status_code));
            }
            if body.is_empty() {
                return Err("Empty response".into());
            }
            Ok(body)
        }
    }

    fn get_text(&self, host: &str, path: &str) -> Result<String, String> {
        let bytes = self.get_bytes(host, path, true)?;
        String::from_utf8(bytes).map_err(|_| "Invalid UTF-8".into())
    }
}

impl Drop for HttpClient {
    fn drop(&mut self) {
        if !self.session.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.session);
            }
            self.session = std::ptr::null_mut();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_sport_worker(
    shared: Arc<Mutex<SportSnapshot>>,
    paused_for_gaming: Arc<AtomicBool>,
    initial_sport_slug: String,
    initial_league_slug: String,
    initial_team_id: String,
    initial_team_name: String,
    r60: bool,
    r30: bool,
    r15: bool,
    initial_use_24h: bool,
    initial_enabled: bool,
) -> mpsc::Sender<SportCmd> {
    let (tx, rx) = mpsc::channel::<SportCmd>();

    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        let http = HttpClient::new();
        let mut wic: Option<IWICImagingFactory> = None;

        let mut sport_slug = if initial_sport_slug.is_empty() {
            "soccer".to_string()
        } else {
            initial_sport_slug
        };
        let mut league_slug = if initial_league_slug.is_empty() {
            "all".to_string()
        } else {
            initial_league_slug
        };
        // Migrate broken legacy preset IDs automatically if saved in user's config.json!
        let mut team_id = match initial_team_id.as_str() {
            "928" => "817".to_string(),
            "930" => "2276".to_string(),
            other => other.to_string(),
        };
        let mut team_name = initial_team_name;
        let mut remind_60 = r60;
        let mut remind_30 = r30;
        let mut remind_15 = r15;
        let mut use_24h = initial_use_24h;
        let mut enabled = initial_enabled;
        let mut fired_reminders: HashSet<String> = HashSet::new();
        let mut logo_mem: HashMap<String, SportLogoAsset> = HashMap::new();
        let mut failed_logos: HashMap<String, Instant> = HashMap::new();
        let mut logo_ver: u64 = 0;
        let mut data_ver: u64 = 0;
        let mut preset_logo_queue: VecDeque<&'static ClubPreset> = VecDeque::new();
        let mut preset_logos_queued = false;
        let mut prev_live_score: Option<(String, String, String)> = None; // (event_id, home, away)
        let mut prev_live_match: Option<MatchInfo> = None;

        // 0ms Instant Boot Hydration from disk cache (fixtures + already-cached dark logos!)
        if !team_id.is_empty() {
            if let Some(mut cached) = load_cached_sport(&sport_slug, &league_slug, &team_id) {
                if wic.is_none() {
                    wic = unsafe {
                        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
                    };
                }
                if let Some(ref wf) = wic {
                    let mut disk_entries: Vec<(String, String)> =
                        vec![(team_id.clone(), cached.team_abbr.clone())];
                    for m in cached.upcoming.iter().chain(cached.recent.iter()) {
                        if !m.home_id.is_empty() {
                            disk_entries.push((m.home_id.clone(), m.home_abbr.clone()));
                        }
                        if !m.away_id.is_empty() {
                            disk_entries.push((m.away_id.clone(), m.away_abbr.clone()));
                        }
                    }
                    for (cid, cabbr) in disk_entries {
                        let lkey = sport_logo_key(&league_slug, &cid);
                        if let std::collections::hash_map::Entry::Vacant(e) = logo_mem.entry(lkey) {
                            if let Some(asset) = load_or_fetch_logo(
                                &http,
                                wf,
                                &sport_slug,
                                &league_slug,
                                &cid,
                                &cabbr,
                                None,
                                true,
                            ) {
                                e.insert(asset);
                                logo_ver = logo_ver.wrapping_add(1);
                            }
                        }
                    }
                }
                data_ver = data_ver.wrapping_add(1);
                cached.logos = logo_mem.clone();
                cached.logos_version = logo_ver;
                cached.data_version = data_ver;
                if let Ok(mut g) = shared.lock() {
                    *g = cached;
                }
            }
        }

        // Wait briefly on startup so Onyx UI renders instantaneously first
        thread::sleep(Duration::from_millis(650));

        // Safe deadline (NEVER subtracts from Instant::now() -> eliminates P0 boot panic!)
        let mut next_fetch_at = Instant::now();
        let mut next_live_summary_at = Instant::now();
        let mut force_fetch = !team_id.is_empty();

        loop {
            let mut pending_search: Option<String> = None;
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    SportCmd::SetTeam {
                        sport_slug: sp,
                        league_slug: lg,
                        team_id: id,
                        team_name: nm,
                    } => {
                        sport_slug = if sp.is_empty() { "soccer".to_string() } else { sp };
                        league_slug = if lg.is_empty() { "all".to_string() } else { lg };
                        team_id = id;
                        team_name = nm;
                        fired_reminders.clear();
                        prev_live_score = None;
                        prev_live_match = None;
                        force_fetch = !team_id.is_empty();
                        next_fetch_at = Instant::now();
                        if let Some(mut cached) = load_cached_sport(&sport_slug, &league_slug, &team_id) {
                            cached.logos = logo_mem.clone();
                            cached.logos_version = logo_ver;
                            data_ver = data_ver.wrapping_add(1);
                            cached.data_version = data_ver;
                            cached.loading = true;
                            if let Ok(mut g) = shared.lock() {
                                *g = cached;
                            }
                        } else if let Ok(mut g) = shared.lock() {
                            g.sport_slug = sport_slug.clone();
                            g.league_slug = league_slug.clone();
                            g.team_id = team_id.clone();
                            g.team_name = team_name.clone();
                            g.team_abbr = CLUB_PRESETS
                                .iter()
                                .find(|c| c.id == team_id && c.league_slug == league_slug)
                                .map(|c| c.abbr.to_string())
                                .unwrap_or_default();
                            g.record.clear();
                            g.standing.clear();
                            g.live_match = None;
                            g.upcoming.clear();
                            g.recent.clear();
                            g.last_error.clear();
                            g.loading = !team_id.is_empty();
                            data_ver = data_ver.wrapping_add(1);
                            g.data_version = data_ver;
                        }
                    }
                    SportCmd::SetReminders { r60: a, r30: b, r15: c } => {
                        remind_60 = a;
                        remind_30 = b;
                        remind_15 = c;
                    }
                    SportCmd::SetUse24h(v) => {
                        use_24h = v;
                    }
                    SportCmd::RefreshNow => {
                        failed_logos.clear();
                        force_fetch = !team_id.is_empty();
                        next_fetch_at = Instant::now();
                    }
                    SportCmd::PrefetchPresetLogos(priority_group) => {
                        let mut ordered: Vec<&'static ClubPreset> =
                            Vec::with_capacity(CLUB_PRESETS.len());
                        for club in CLUB_PRESETS.iter().filter(|c| c.group == priority_group) {
                            ordered.push(club);
                        }
                        for club in CLUB_PRESETS.iter().filter(|c| c.group != priority_group) {
                            ordered.push(club);
                        }
                        preset_logo_queue.clear();
                        for club in ordered {
                            let lkey = sport_logo_key(club.league_slug, club.id);
                            if !logo_mem.contains_key(&lkey) && !failed_logos.contains_key(&lkey) {
                                preset_logo_queue.push_back(club);
                            }
                        }
                        let _ = preset_logos_queued;
                        preset_logos_queued = true;
                    }
                    SportCmd::SearchTeams(q) => {
                        pending_search = Some(q);
                    }
                    SportCmd::ClearSearch => {
                        if let Ok(mut g) = shared.lock() {
                            g.search_results.clear();
                            g.search_loading = false;
                            data_ver = data_ver.wrapping_add(1);
                            g.data_version = data_ver;
                        }
                    }
                    SportCmd::SetEnabled(v) => {
                        enabled = v;
                        if enabled && !team_id.is_empty() {
                            force_fetch = true;
                        }
                    }
                }
            }

            if paused_for_gaming.load(Ordering::Acquire) || !enabled {
                wic = None; // Release WIC memory in gaming/disabled mode
                thread::sleep(Duration::from_secs(2));
                continue;
            }

            // Expire old logo failures after 30 minutes so offline boots self-heal automatically
            failed_logos.retain(|_, t| t.elapsed() < Duration::from_secs(1800));

            // 1. Handle Universal Club Search immediately (low-latency UX!)
            if let Some(query) = pending_search {
                let q = query.trim().to_string();
                if q.len() >= 2 {
                    if let Ok(mut g) = shared.lock() {
                        g.search_loading = true;
                        data_ver = data_ver.wrapping_add(1);
                        g.data_version = data_ver;
                    }
                    let results = search_espn_teams(&http, &q);
                    if let Ok(mut g) = shared.lock() {
                        g.search_results = results.clone();
                        g.search_loading = false;
                        data_ver = data_ver.wrapping_add(1);
                        g.data_version = data_ver;
                    }
                    // Hydrate logos for search results so every searched team shows its crest immediately!
                    if !results.is_empty() {
                        if wic.is_none() {
                            wic = unsafe {
                                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
                            };
                        }
                        if let Some(ref wf) = wic {
                            for r in &results {
                                let lkey = sport_logo_key(&r.league_slug, &r.id);
                                if logo_mem.contains_key(&lkey) || failed_logos.contains_key(&lkey) {
                                    continue;
                                }
                                let u = if r.logo_url.is_empty() { None } else { Some(r.logo_url.as_str()) };
                                if let Some(asset) = load_or_fetch_logo(
                                    &http,
                                    wf,
                                    &r.sport_slug,
                                    &r.league_slug,
                                    &r.id,
                                    &r.abbr,
                                    u,
                                    false,
                                ) {
                                    logo_mem.insert(lkey.clone(), asset.clone());
                                    logo_ver = logo_ver.wrapping_add(1);
                                    if let Ok(mut g) = shared.lock() {
                                        g.logos.insert(lkey, asset);
                                        g.logos_version = logo_ver;
                                    }
                                } else {
                                    failed_logos.insert(lkey, Instant::now());
                                }
                            }
                        }
                    }
                }
            }

            // 2. Fast 20s Live-Match Summary Poll (only when a live match is active — fetches goal scorers & live score!)
            let live_id_opt = shared
                .lock()
                .ok()
                .and_then(|g| g.live_match.as_ref().map(|m| m.event_id.clone()));
            if let Some(ref live_eid) = live_id_opt {
                if !live_eid.is_empty() && Instant::now() >= next_live_summary_at && !force_fetch {
                    if let Some((h_sc, a_sc, clk, det, st_name, state, scorers, reds, pen_note)) =
                        fetch_live_match_summary(&http, &sport_slug, &league_slug, live_eid, &team_id)
                    {
                        if let Ok(mut g) = shared.lock() {
                            let mut new_goal_flash: Option<String> = None;
                            let mut finished_match: Option<MatchInfo> = None;
                            let mut updated = false;
                            if let Some(ref mut lm) = g.live_match {
                                let score_changed = lm.home_score != h_sc || lm.away_score != a_sc;
                                if score_changed && lm.event_id == *live_eid {
                                    let latest_goal = scorers
                                        .rsplit(',')
                                        .next()
                                        .map(|s| s.trim())
                                        .unwrap_or("");
                                    let msg = if latest_goal.is_empty() {
                                        format!(
                                            "GOAL! {} {}-{} {}",
                                            lm.home_abbr, h_sc, a_sc, lm.away_abbr
                                        )
                                    } else {
                                        format!(
                                            "GOAL! {} {}-{} {} · {}",
                                            lm.home_abbr, h_sc, a_sc, lm.away_abbr, latest_goal
                                        )
                                    };
                                    new_goal_flash = Some(msg);
                                }
                                lm.home_score = h_sc;
                                lm.away_score = a_sc;
                                lm.clock = clk;
                                lm.status_detail = det;
                                lm.status_name = st_name;
                                lm.scorers_summary = scorers;
                                lm.red_cards = reds;
                                if !pen_note.is_empty() {
                                    lm.shootout_note = pen_note;
                                }
                                if state == "post" {
                                    // Match just ended -> preserve FT pill for 25 minutes & trigger full refresh!
                                    let mut finished = lm.clone();
                                    finished.state = "post".into();
                                    finished_match = Some(finished);
                                    force_fetch = true;
                                }
                                updated = true;
                            }
                            if let Some(msg) = new_goal_flash {
                                g.goal_flash = Some(msg);
                                g.goal_flash_until = Some(Instant::now() + Duration::from_secs(8));
                            }
                            if let Some(finished) = finished_match {
                                g.recent_ft_match = Some(finished);
                                g.recent_ft_until = Some(Instant::now() + Duration::from_secs(25 * 60));
                            }
                            if updated {
                                g.last_updated_str = Local::now().format("%H:%M:%S").to_string();
                                data_ver = data_ver.wrapping_add(1);
                                g.data_version = data_ver;
                            }
                        }
                    }
                    next_live_summary_at = Instant::now() + Duration::from_secs(20);
                }
            }

            // 3. Main Team & Fixtures Fetch
            if !team_id.is_empty() && (force_fetch || Instant::now() >= next_fetch_at) {
                force_fetch = false;
                if let Ok(mut g) = shared.lock() {
                    g.loading = true;
                    g.sport_slug = sport_slug.clone();
                    g.league_slug = league_slug.clone();
                    g.team_id = team_id.clone();
                    g.team_name = team_name.clone();
                }

                match fetch_team_data(&http, &sport_slug, &league_slug, &team_id, &team_name) {
                    Ok(mut next) => {
                        next.loading = false;
                        next.last_updated_str = Local::now().format("%H:%M:%S").to_string();

                        // Enrich active live match with goal scorers immediately
                        if let Some(ref mut lm) = next.live_match {
                            if let Some((h_sc, a_sc, clk, det, st_name, _, scorers, reds, pen_note)) =
                                fetch_live_match_summary(&http, &sport_slug, &league_slug, &lm.event_id, &team_id)
                            {
                                lm.home_score = h_sc;
                                lm.away_score = a_sc;
                                if !clk.is_empty() {
                                    lm.clock = clk;
                                }
                                if !det.is_empty() {
                                    lm.status_detail = det;
                                }
                                if !st_name.is_empty() {
                                    lm.status_name = st_name;
                                }
                                lm.scorers_summary = scorers;
                                lm.red_cards = reds;
                                if !pen_note.is_empty() {
                                    lm.shootout_note = pen_note;
                                }
                            }
                        }

                        // Detect Goal Flash or Live->FT transition cleanly!
                        let mut new_goal_flash: Option<(String, Instant)> = None;
                        let mut new_ft_grace: Option<(MatchInfo, Instant)> = None;
                        if let Some(ref lm) = next.live_match {
                            if let Some((ref prev_eid, ref ph, ref pa)) = prev_live_score {
                                if prev_eid == &lm.event_id && (ph != &lm.home_score || pa != &lm.away_score) {
                                    let latest = lm.scorers_summary.rsplit(',').next().map(|s| s.trim()).unwrap_or("");
                                    let msg = if latest.is_empty() {
                                        format!("GOAL! {} {}-{} {}", lm.home_abbr, lm.home_score, lm.away_score, lm.away_abbr)
                                    } else {
                                        format!("GOAL! {} {}-{} {} · {}", lm.home_abbr, lm.home_score, lm.away_score, lm.away_abbr, latest)
                                    };
                                    new_goal_flash = Some((msg, Instant::now() + Duration::from_secs(8)));
                                }
                            }
                            prev_live_score = Some((lm.event_id.clone(), lm.home_score.clone(), lm.away_score.clone()));
                            prev_live_match = Some(lm.clone());
                        } else if let Some(prev_lm) = prev_live_match.take() {
                            // Live match just finished! Keep it in the FT grace pill for 25 minutes
                            let ft = next
                                .recent
                                .iter()
                                .find(|m| m.event_id == prev_lm.event_id)
                                .cloned()
                                .unwrap_or(prev_lm);
                            new_ft_grace = Some((ft, Instant::now() + Duration::from_secs(25 * 60)));
                            prev_live_score = None;
                        }

                        // Publish match TEXT immediately (zero wait behind HTTPS crest downloads!)
                        save_cached_sport(&next);
                        data_ver = data_ver.wrapping_add(1);
                        let needed_logos = collect_needed_logos(&team_id, &next);
                        if let Ok(mut g) = shared.lock() {
                            next.active_reminder = g.active_reminder.clone();
                            next.reminder_until = g.reminder_until;
                            next.search_results = g.search_results.clone();
                            next.search_loading = g.search_loading;
                            if let Some((msg, until)) = new_goal_flash {
                                next.goal_flash = Some(msg);
                                next.goal_flash_until = Some(until);
                            } else {
                                next.goal_flash = g.goal_flash.clone();
                                next.goal_flash_until = g.goal_flash_until;
                            }
                            if let Some((ft, until)) = new_ft_grace {
                                next.recent_ft_match = Some(ft);
                                next.recent_ft_until = Some(until);
                            } else if g.recent_ft_until.map(|u| Instant::now() < u).unwrap_or(false) {
                                next.recent_ft_match = g.recent_ft_match.clone();
                                next.recent_ft_until = g.recent_ft_until;
                            }
                            next.logos = logo_mem.clone();
                            next.logos_version = logo_ver;
                            next.data_version = data_ver;
                            *g = next;
                        }

                        // Stream opponent & favorite crests incrementally so UI paints every logo as it lands!
                        if wic.is_none() {
                            wic = unsafe {
                                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
                            };
                        }
                        if let Some(ref wf) = wic {
                            for (cid, cabbr, url_opt) in needed_logos {
                                let lkey = sport_logo_key(&league_slug, &cid);
                                if logo_mem.contains_key(&lkey) || failed_logos.contains_key(&lkey) {
                                    continue;
                                }
                                if let Some(asset) = load_or_fetch_logo(
                                    &http,
                                    wf,
                                    &sport_slug,
                                    &league_slug,
                                    &cid,
                                    &cabbr,
                                    url_opt.as_deref(),
                                    false,
                                ) {
                                    logo_mem.insert(lkey.clone(), asset.clone());
                                    logo_ver = logo_ver.wrapping_add(1);
                                    if let Ok(mut g) = shared.lock() {
                                        g.logos.insert(lkey, asset);
                                        g.logos_version = logo_ver;
                                    }
                                } else {
                                    failed_logos.insert(lkey, Instant::now());
                                }
                            }
                        }

                        // Adaptive poll interval:
                        // - Live match: full refresh every 90s (summary runs every 20s!)
                        // - Within -45m..+90m of kickoff (handles delayed kickoffs!): 60s
                        // - Matchday (today): 5 min
                        // - Normal idle: 15 min
                        let next_wait = {
                            let guard = shared.lock().ok();
                            if guard.as_ref().is_some_and(|s| s.live_match.is_some()) {
                                Duration::from_secs(90)
                            } else if guard.as_ref().is_some_and(|s| {
                                s.upcoming
                                    .first()
                                    .and_then(|m| m.minutes_until_kickoff())
                                    .is_some_and(|mins| (-45..=90).contains(&mins))
                            }) {
                                Duration::from_secs(60)
                            } else if guard
                                .as_ref()
                                .is_some_and(|s| s.upcoming.first().is_some_and(|m| m.is_today()))
                            {
                                Duration::from_secs(5 * 60)
                            } else {
                                Duration::from_secs(15 * 60)
                            }
                        };
                        next_fetch_at = Instant::now() + next_wait;
                        next_live_summary_at = Instant::now() + Duration::from_secs(20);
                    }
                    Err(err) => {
                        if let Ok(mut g) = shared.lock() {
                            g.loading = false;
                            g.last_error = err;
                            data_ver = data_ver.wrapping_add(1);
                            g.data_version = data_ver;
                        }
                        // Safe retry in 3 minutes (zero Instant underflow!)
                        next_fetch_at = Instant::now() + Duration::from_secs(180);
                    }
                }
            }

            // 4. Preemptible Lazy Team Picker Preset Logo Hydration (1 network logo per tick so user
            // club picks & searches interrupt in <5ms instead of waiting for 26 sequential HTTPS downloads!)
            if !preset_logo_queue.is_empty() && !paused_for_gaming.load(Ordering::Acquire) {
                if wic.is_none() {
                    wic = unsafe {
                        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
                    };
                }
                if let Some(ref wf) = wic {
                    // Drain instant disk-cached crests immediately, then fetch at most 1 network crest per tick!
                    while let Some(club) = preset_logo_queue.pop_front() {
                        let lkey = sport_logo_key(club.league_slug, club.id);
                        if logo_mem.contains_key(&lkey) || failed_logos.contains_key(&lkey) {
                            continue;
                        }
                        if let Some(asset) = load_or_fetch_logo(
                            &http,
                            wf,
                            club.sport_slug,
                            club.league_slug,
                            club.id,
                            club.abbr,
                            None,
                            true,
                        ) {
                            logo_mem.insert(lkey.clone(), asset.clone());
                            logo_ver = logo_ver.wrapping_add(1);
                            if let Ok(mut g) = shared.lock() {
                                g.logos.insert(lkey, asset);
                                g.logos_version = logo_ver;
                            }
                            continue;
                        }
                        if let Some(asset) = load_or_fetch_logo(
                            &http,
                            wf,
                            club.sport_slug,
                            club.league_slug,
                            club.id,
                            club.abbr,
                            None,
                            false,
                        ) {
                            logo_mem.insert(lkey.clone(), asset.clone());
                            logo_ver = logo_ver.wrapping_add(1);
                            if let Ok(mut g) = shared.lock() {
                                g.logos.insert(lkey, asset);
                                g.logos_version = logo_ver;
                            }
                        } else {
                            failed_logos.insert(lkey, Instant::now());
                        }
                        break; // Yield immediately so user commands preempt with zero lag!
                    }
                }
            }

            // 5. Reminders, Goal Flash Expiry & FT Grace Expiry (every 5s, zero network)
            if let Ok(mut g) = shared.lock() {
                let now = Instant::now();
                let mut changed = false;
                if g.reminder_until.map(|u| now >= u).unwrap_or(false) {
                    g.active_reminder = None;
                    g.reminder_until = None;
                    changed = true;
                }
                if g.goal_flash_until.map(|u| now >= u).unwrap_or(false) {
                    g.goal_flash = None;
                    g.goal_flash_until = None;
                    changed = true;
                }
                if g.recent_ft_until.map(|u| now >= u).unwrap_or(false) {
                    g.recent_ft_match = None;
                    g.recent_ft_until = None;
                    changed = true;
                }
                if g.live_match.is_none() {
                    if let Some(next_m) = g.upcoming.first().cloned() {
                        if let Some(mins) = next_m.minutes_until_kickoff() {
                            let thresholds = [
                                (60i64, remind_60, "1 hour"),
                                (30i64, remind_30, "30 min"),
                                (15i64, remind_15, "15 min"),
                            ];
                            for (t_min, is_on, label) in thresholds {
                                if is_on && mins <= t_min && mins > (t_min - 8).max(0) {
                                    let key = format!("{}:{}", next_m.event_id, t_min);
                                    if fired_reminders.insert(key) {
                                        g.active_reminder = Some(format!(
                                            "{} vs {} starts in {} · {}",
                                            next_m.home_abbr,
                                            next_m.away_abbr,
                                            label,
                                            next_m.local_kickoff_label(use_24h)
                                        ));
                                        g.reminder_until = Some(now + Duration::from_secs(14));
                                        changed = true;
                                    }
                                }
                            }
                        }
                    }
                }
                if changed {
                    data_ver = data_ver.wrapping_add(1);
                    g.data_version = data_ver;
                }
            }

            let wait_dur = if !preset_logo_queue.is_empty() {
                Duration::from_millis(8)
            } else {
                Duration::from_secs(5)
            };
            if let Ok(cmd) = rx.recv_timeout(wait_dur) {
                match cmd {
                    SportCmd::SetTeam {
                        sport_slug: sp,
                        league_slug: lg,
                        team_id: id,
                        team_name: nm,
                    } => {
                        sport_slug = if sp.is_empty() { "soccer".to_string() } else { sp };
                        league_slug = if lg.is_empty() { "all".to_string() } else { lg };
                        team_id = id;
                        team_name = nm;
                        fired_reminders.clear();
                        prev_live_score = None;
                        prev_live_match = None;
                        force_fetch = !team_id.is_empty();
                        next_fetch_at = Instant::now();
                        if let Some(mut cached) = load_cached_sport(&sport_slug, &league_slug, &team_id) {
                            cached.logos = logo_mem.clone();
                            cached.logos_version = logo_ver;
                            data_ver = data_ver.wrapping_add(1);
                            cached.data_version = data_ver;
                            cached.loading = true;
                            if let Ok(mut g) = shared.lock() {
                                *g = cached;
                            }
                        } else if let Ok(mut g) = shared.lock() {
                            g.sport_slug = sport_slug.clone();
                            g.league_slug = league_slug.clone();
                            g.team_id = team_id.clone();
                            g.team_name = team_name.clone();
                            g.team_abbr = CLUB_PRESETS
                                .iter()
                                .find(|c| c.id == team_id && c.league_slug == league_slug)
                                .map(|c| c.abbr.to_string())
                                .unwrap_or_default();
                            g.record.clear();
                            g.standing.clear();
                            g.live_match = None;
                            g.upcoming.clear();
                            g.recent.clear();
                            g.last_error.clear();
                            g.loading = !team_id.is_empty();
                            data_ver = data_ver.wrapping_add(1);
                            g.data_version = data_ver;
                        }
                    }
                    SportCmd::SetReminders { r60: a, r30: b, r15: c } => {
                        remind_60 = a;
                        remind_30 = b;
                        remind_15 = c;
                    }
                    SportCmd::SetUse24h(v) => use_24h = v,
                    SportCmd::RefreshNow => {
                        failed_logos.clear();
                        force_fetch = !team_id.is_empty();
                        next_fetch_at = Instant::now();
                    }
                    SportCmd::PrefetchPresetLogos(priority_group) => {
                        let mut ordered: Vec<&'static ClubPreset> =
                            Vec::with_capacity(CLUB_PRESETS.len());
                        for club in CLUB_PRESETS.iter().filter(|c| c.group == priority_group) {
                            ordered.push(club);
                        }
                        for club in CLUB_PRESETS.iter().filter(|c| c.group != priority_group) {
                            ordered.push(club);
                        }
                        preset_logo_queue.clear();
                        for club in ordered {
                            let lkey = sport_logo_key(club.league_slug, club.id);
                            if !logo_mem.contains_key(&lkey) && !failed_logos.contains_key(&lkey) {
                                preset_logo_queue.push_back(club);
                            }
                        }
                        let _ = preset_logos_queued;
                        preset_logos_queued = true;
                    }
                    SportCmd::SearchTeams(q) => {
                        let q_t = q.trim().to_string();
                        if q_t.len() >= 2 {
                            let results = search_espn_teams(&http, &q_t);
                            if let Ok(mut g) = shared.lock() {
                                g.search_results = results.clone();
                                g.search_loading = false;
                                data_ver = data_ver.wrapping_add(1);
                                g.data_version = data_ver;
                            }
                            if !results.is_empty() {
                                if wic.is_none() {
                                    wic = unsafe {
                                        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()
                                    };
                                }
                                if let Some(ref wf) = wic {
                                    for r in &results {
                                        let lkey = sport_logo_key(&r.league_slug, &r.id);
                                        if logo_mem.contains_key(&lkey) || failed_logos.contains_key(&lkey) {
                                            continue;
                                        }
                                        let u = if r.logo_url.is_empty() { None } else { Some(r.logo_url.as_str()) };
                                        if let Some(asset) = load_or_fetch_logo(
                                            &http,
                                            wf,
                                            &r.sport_slug,
                                            &r.league_slug,
                                            &r.id,
                                            &r.abbr,
                                            u,
                                            false,
                                        ) {
                                            logo_mem.insert(lkey.clone(), asset.clone());
                                            logo_ver = logo_ver.wrapping_add(1);
                                            if let Ok(mut g) = shared.lock() {
                                                g.logos.insert(lkey, asset);
                                                g.logos_version = logo_ver;
                                            }
                                        } else {
                                            failed_logos.insert(lkey, Instant::now());
                                        }
                                    }
                                }
                            }
                        }
                    }
                    SportCmd::ClearSearch => {
                        if let Ok(mut g) = shared.lock() {
                            g.search_results.clear();
                            g.search_loading = false;
                            data_ver = data_ver.wrapping_add(1);
                            g.data_version = data_ver;
                        }
                    }
                    SportCmd::SetEnabled(v) => {
                        enabled = v;
                        if enabled && !team_id.is_empty() {
                            force_fetch = true;
                        }
                    }
                }
            }
        }
    });

    tx
}

fn collect_needed_logos(team_id: &str, snap: &SportSnapshot) -> Vec<(String, String, Option<String>)> {
    let mut out: Vec<(String, String, Option<String>)> = Vec::new();
    let mut push_unique = |id: &str, abbr: &str, url: Option<&str>| {
        if id.is_empty() {
            return;
        }
        if let Some(existing) = out.iter_mut().find(|(eid, _, _)| eid == id) {
            if existing.2.is_none() && url.is_some() {
                existing.2 = url.map(|s| s.to_string());
            }
            if existing.1.is_empty() && !abbr.is_empty() {
                existing.1 = abbr.to_string();
            }
        } else {
            out.push((id.to_string(), abbr.to_string(), url.map(|s| s.to_string())));
        }
    };

    let mut add_match = |m: &MatchInfo| {
        let hu = if m.home_logo_url.is_empty() { None } else { Some(m.home_logo_url.as_str()) };
        let au = if m.away_logo_url.is_empty() { None } else { Some(m.away_logo_url.as_str()) };
        push_unique(&m.home_id, &m.home_abbr, hu);
        push_unique(&m.away_id, &m.away_abbr, au);
    };

    if let Some(ref lv) = snap.live_match {
        add_match(lv);
    }
    for m in &snap.upcoming {
        add_match(m);
    }
    for m in &snap.recent {
        add_match(m);
    }
    push_unique(team_id, &snap.team_abbr, None);
    out
}

// ============================================================================
// DARK-OPTIMIZED CREST FETCHING, AUTO-TRIM & DUAL-MIP WIC DECODE
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn load_or_fetch_logo(
    http: &HttpClient,
    wic: &IWICImagingFactory,
    sport_slug: &str,
    league_slug: &str,
    team_id: &str,
    team_abbr: &str,
    explicit_url: Option<&str>,
    disk_only: bool,
) -> Option<SportLogoAsset> {
    if team_id.is_empty()
        || !team_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }

    let cache_key = sport_logo_key(league_slug, team_id);
    let cache_path = logo_cache_dir().join(format!("{}.png", cache_key));
    if let Ok(bytes) = fs::read(&cache_path) {
        if let Some(asset) = decode_logo_png_wic(wic, &bytes) {
            return Some(asset);
        } else {
            let _ = fs::remove_file(&cache_path);
        }
    }
    if disk_only {
        return None;
    }

    let mut candidates: Vec<(String, String, bool)> = Vec::new();
    if let Some(u) = explicit_url {
        if let Some((h, p, tls)) = parse_url(u) {
            if p.contains("/500/") && !p.contains("/500-dark/") {
                candidates.push((h.clone(), p.replace("/500/", "/500-dark/"), tls));
            }
            candidates.push((h, p, tls));
        }
    }
    if sport_slug == "soccer" || league_slug == "all" {
        candidates.push((
            "a.espncdn.com".to_string(),
            format!("/i/teamlogos/soccer/500-dark/{}.png", team_id),
            true,
        ));
        candidates.push((
            "a.espncdn.com".to_string(),
            format!("/i/teamlogos/soccer/500/{}.png", team_id),
            true,
        ));
    } else {
        if !team_abbr.is_empty() {
            let abbr_low = team_abbr.to_ascii_lowercase();
            candidates.push((
                "a.espncdn.com".to_string(),
                format!("/i/teamlogos/{}/500-dark/{}.png", league_slug, abbr_low),
                true,
            ));
            candidates.push((
                "a.espncdn.com".to_string(),
                format!("/i/teamlogos/{}/500/{}.png", league_slug, abbr_low),
                true,
            ));
        }
        candidates.push((
            "a.espncdn.com".to_string(),
            format!("/i/teamlogos/{}/500-dark/{}.png", league_slug, team_id),
            true,
        ));
        candidates.push((
            "a.espncdn.com".to_string(),
            format!("/i/teamlogos/{}/500/{}.png", league_slug, team_id),
            true,
        ));
    }

    for (host, path, tls) in candidates {
        if let Ok(bytes) = http.get_bytes(&host, &path, tls) {
            if bytes.len() < 128 {
                continue;
            }
            if let Some(asset) = decode_logo_png_wic(wic, &bytes) {
                let _ = fs::write(&cache_path, &bytes);
                return Some(asset);
            }
        }
    }
    None
}

fn is_allowed_espn_logo_host(host: &str) -> bool {
    if host.is_empty() || host.contains(':') || host.contains('@') || host.contains('\\') {
        return false;
    }
    let low = host.to_ascii_lowercase();
    low == "espncdn.com"
        || low.ends_with(".espncdn.com")
        || low == "espn.com"
        || low.ends_with(".espn.com")
}

fn parse_url(url: &str) -> Option<(String, String, bool)> {
    let trimmed = url.trim();
    let rest = if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("//") {
        r
    } else { trimmed.strip_prefix("http://")? };
    let slash = rest.find('/')?;
    let host = &rest[..slash];
    let path = &rest[slash..];
    if !is_allowed_espn_logo_host(host) || path.is_empty() {
        return None;
    }
    Some((host.to_string(), path.to_string(), true))
}

/// Decodes a club crest PNG once via Windows WIC:
/// 1. Auto-trims excessive transparent padding (keeping uniform ~6% breathing margin so narrow & circular crests look balanced!).
/// 2. Produces a razor-sharp `128x128` hero bitmap AND a pre-scaled `24x24` WIC Fant mini-mip (zero bicubic aliasing on compact pills!).
/// 3. Measures average visible luminance (`avg_lum`) so dark-only crests automatically receive a subtle luminous halo on OLED!
fn decode_logo_png_wic(wic: &IWICImagingFactory, bytes: &[u8]) -> Option<SportLogoAsset> {
    unsafe {
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut fw, mut fh) = (0u32, 0u32);
        frame.GetSize(&mut fw, &mut fh).ok()?;
        if fw == 0 || fh == 0 || fw > 2048 || fh > 2048 {
            return None;
        }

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
        let mem_bmp: IWICBitmap = wic
            .CreateBitmapFromSource(&conv, WICBitmapCacheOnDemand)
            .ok()?;
        let mem_src: IWICBitmapSource = mem_bmp.cast().ok()?;

        // Scan alpha bounding box on a fast 96px downscale (~36 KB!)
        let scan_w = fw.min(96);
        let scan_h = fh.min(96);
        let scan_scaler = wic.CreateBitmapScaler().ok()?;
        scan_scaler
            .Initialize(&mem_src, scan_w, scan_h, WICBitmapInterpolationModeFant)
            .ok()?;
        let mut scan_px = vec![0u8; (scan_w * scan_h * 4) as usize];
        scan_scaler
            .CopyPixels(std::ptr::null(), scan_w * 4, &mut scan_px)
            .ok()?;

        let (mut min_x, mut min_y, mut max_x, mut max_y) = (scan_w, scan_h, 0u32, 0u32);
        let mut lum_sum: u64 = 0;
        let mut vis_count: u64 = 0;
        for y in 0..scan_h {
            for x in 0..scan_w {
                let idx = ((y * scan_w + x) * 4) as usize;
                let a = scan_px[idx + 3];
                if a > 16 {
                    if x < min_x { min_x = x; }
                    if y < min_y { min_y = y; }
                    if x > max_x { max_x = x; }
                    if y > max_y { max_y = y; }
                    // Un-premultiply for accurate visible luminance!
                    let af = a as f32 / 255.0;
                    let b = (scan_px[idx] as f32 / af).min(255.0);
                    let g = (scan_px[idx + 1] as f32 / af).min(255.0);
                    let r = (scan_px[idx + 2] as f32 / af).min(255.0);
                    let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) as u64;
                    lum_sum += lum;
                    vis_count += 1;
                }
            }
        }
        if vis_count == 0 {
            return None;
        }
        let avg_lum = (lum_sum / vis_count).min(255) as u8;

        // Map trimmed bounding box back to source pixels (with slight safety margin)
        let (cx, cy, cw, ch) = if max_x > min_x && max_y > min_y {
            let sx = fw as f32 / scan_w as f32;
            let sy = fh as f32 / scan_h as f32;
            let x0 = ((min_x as f32 * sx).floor() as i32 - 2).max(0) as u32;
            let y0 = ((min_y as f32 * sy).floor() as i32 - 2).max(0) as u32;
            let x1 = (((max_x + 1) as f32 * sx).ceil() as u32 + 2).min(fw);
            let y1 = (((max_y + 1) as f32 * sy).ceil() as u32 + 2).min(fh);
            (x0, y0, (x1 - x0).max(1), (y1 - y0).max(1))
        } else {
            (0, 0, fw, fh)
        };

        let clipper = wic.CreateBitmapClipper().ok()?;
        let rect = WICRect {
            X: cx as i32,
            Y: cy as i32,
            Width: cw as i32,
            Height: ch as i32,
        };
        clipper.Initialize(&mem_src, &rect).ok()?;
        let trimmed_src: IWICBitmapSource = clipper.cast().ok()?;

        let render_square = |canvas: u32, margin_frac: f32| -> Option<IconBuffer> {
            let inner = ((canvas as f32) * (1.0 - margin_frac * 2.0)).round() as u32;
            let max_dim = cw.max(ch) as f32;
            let scale = inner as f32 / max_dim;
            let dw = ((cw as f32 * scale).round() as u32).clamp(1, canvas);
            let dh = ((ch as f32 * scale).round() as u32).clamp(1, canvas);

            let scaler = wic.CreateBitmapScaler().ok()?;
            let mode = if cw >= dw && ch >= dh {
                WICBitmapInterpolationModeFant
            } else {
                WICBitmapInterpolationModeHighQualityCubic
            };
            scaler.Initialize(&trimmed_src, dw, dh, mode).ok()?;
            let mut src_buf = vec![0u8; (dw * dh * 4) as usize];
            scaler.CopyPixels(std::ptr::null(), dw * 4, &mut src_buf).ok()?;

            let mut out = vec![0u8; (canvas * canvas * 4) as usize];
            let ox = (canvas - dw) / 2;
            let oy = (canvas - dh) / 2;
            for row in 0..dh {
                let s_off = (row * dw * 4) as usize;
                let d_off = (((oy + row) * canvas + ox) * 4) as usize;
                out[d_off..d_off + (dw * 4) as usize]
                    .copy_from_slice(&src_buf[s_off..s_off + (dw * 4) as usize]);
            }
            Some(Arc::new((canvas, canvas, out)))
        };

        let hero = render_square(128, 0.05)?;
        let mini = render_square(24, 0.04)?;
        Some(SportLogoAsset { hero, mini, avg_lum })
    }
}

// ============================================================================
// ESPN API PARSING (FIXTURES, LIVE SUMMARY GOAL SCORERS, UNIVERSAL SEARCH)
// ============================================================================

fn fetch_team_data(
    http: &HttpClient,
    sport_slug: &str,
    league_slug: &str,
    team_id: &str,
    fallback_name: &str,
) -> Result<SportSnapshot, String> {
    let default_league = sport_display_label(sport_slug, league_slug);
    let mut snap = SportSnapshot {
        sport_slug: sport_slug.to_string(),
        league_slug: league_slug.to_string(),
        team_id: team_id.to_string(),
        team_name: fallback_name.to_string(),
        team_abbr: CLUB_PRESETS
            .iter()
            .find(|c| c.id == team_id && c.league_slug == league_slug)
            .map(|c| c.abbr.to_string())
            .unwrap_or_else(|| "CLB".to_string()),
        ..Default::default()
    };

    // 1. Team overview + immediate next/live event + standing
    let info_path = format!(
        "/apis/site/v2/sports/{}/{}/teams/{}",
        sport_slug, league_slug, team_id
    );
    if let Ok(body) = http.get_text("site.api.espn.com", &info_path) {
        if let Ok(v) = serde_json::from_str::<Value>(&body) {
            if let Some(t) = v.get("team") {
                if let Some(n) = t.get("displayName").and_then(|x| x.as_str()) {
                    snap.team_name = n.to_string();
                }
                if let Some(a) = t.get("abbreviation").and_then(|x| x.as_str()) {
                    snap.team_abbr = a.to_string();
                }
                if let Some(st) = t.get("standingSummary").and_then(|x| x.as_str()) {
                    snap.standing = clean_standing_summary(st);
                }
                if let Some(rec) = t
                    .pointer("/record/items/0/summary")
                    .and_then(|x| x.as_str())
                {
                    snap.record = rec.to_string();
                }
                if let Some(ev_arr) = t.get("nextEvent").and_then(|x| x.as_array()) {
                    for ev in ev_arr {
                        if let Some(m) = parse_espn_event(ev, team_id, default_league) {
                            if m.state == "in" {
                                snap.live_match = Some(m);
                            } else if m.state == "pre" && !m.is_postponed_or_canceled() {
                                snap.upcoming.push(m);
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. For soccer, fetch upcoming fixtures across ALL competitions via ?fixture=true
    if sport_slug == "soccer" {
        let fix_path = format!(
            "/apis/site/v2/sports/{}/{}/teams/{}/schedule?fixture=true",
            sport_slug, league_slug, team_id
        );
        if let Ok(body) = http.get_text("site.api.espn.com", &fix_path) {
            if let Ok(v) = serde_json::from_str::<Value>(&body) {
                if let Some(evs) = v.get("events").and_then(|x| x.as_array()) {
                    for ev in evs {
                        if let Some(m) = parse_espn_event(ev, team_id, default_league) {
                            if m.state == "in" {
                                snap.live_match = Some(m);
                            } else if m.state == "pre"
                                && !m.is_postponed_or_canceled()
                                && !snap.upcoming.iter().any(|u| u.event_id == m.event_id)
                            {
                                snap.upcoming.push(m);
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Full schedule (completed results for soccer; BOTH completed & upcoming for NBA/NFL/NHL/MLB!)
    let res_path = format!(
        "/apis/site/v2/sports/{}/{}/teams/{}/schedule",
        sport_slug, league_slug, team_id
    );
    if let Ok(body) = http.get_text("site.api.espn.com", &res_path) {
        if let Ok(v) = serde_json::from_str::<Value>(&body) {
            if let Some(evs) = v.get("events").and_then(|x| x.as_array()) {
                for ev in evs {
                    if let Some(m) = parse_espn_event(ev, team_id, default_league) {
                        if m.state == "in" && snap.live_match.is_none() {
                            snap.live_match = Some(m);
                        } else if m.state == "pre"
                            && !m.is_postponed_or_canceled()
                            && !snap.upcoming.iter().any(|u| u.event_id == m.event_id)
                        {
                            snap.upcoming.push(m);
                        } else if m.state == "post" && !m.is_postponed_or_canceled()
                            && !snap.recent.iter().any(|r| r.event_id == m.event_id) {
                                snap.recent.push(m);
                            }
                    }
                }
            }
        }
    }

    snap.upcoming.sort_by_key(|m| {
        if m.is_tbd() {
            DateTime::<Utc>::MAX_UTC
        } else {
            m.kickoff_utc.unwrap_or(DateTime::<Utc>::MAX_UTC)
        }
    });
    snap.upcoming.truncate(5);
    snap.recent.sort_by_key(|m| std::cmp::Reverse(m.kickoff_utc));
    snap.recent.truncate(5);

    if snap.live_match.is_none() && snap.upcoming.is_empty() && snap.recent.is_empty() {
        return Err("Offline or no games found".to_string());
    }
    Ok(snap)
}

#[allow(clippy::type_complexity)]
fn fetch_live_match_summary(
    http: &HttpClient,
    sport_slug: &str,
    league_slug: &str,
    event_id: &str,
    _fav_team_id: &str,
) -> Option<(String, String, String, String, String, String, String, u8, String)> {
    let path = format!(
        "/apis/site/v2/sports/{}/{}/summary?event={}",
        sport_slug, league_slug, event_id
    );
    let body = http.get_text("site.api.espn.com", &path).ok()?;
    let v: Value = serde_json::from_str(&body).ok()?;

    let comp = v.pointer("/header/competitions/0")?;
    let comps = comp.get("competitors")?.as_array()?;
    if comps.len() < 2 {
        return None;
    }
    let (home, away) = if comps[0].get("homeAway").and_then(|x| x.as_str()) == Some("away") {
        (&comps[1], &comps[0])
    } else {
        (&comps[0], &comps[1])
    };

    let hs = home
        .get("score")
        .and_then(|x| x.as_str())
        .unwrap_or("0")
        .to_string();
    let as_ = away
        .get("score")
        .and_then(|x| x.as_str())
        .unwrap_or("0")
        .to_string();
    let pen_note = match (
        home.get("shootoutScore").and_then(|x| x.as_str()),
        away.get("shootoutScore").and_then(|x| x.as_str()),
    ) {
        (Some(hp), Some(ap)) if !hp.is_empty() && !ap.is_empty() => format!("({}-{} P)", hp, ap),
        _ => String::new(),
    };

    let clk = comp
        .pointer("/status/displayClock")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let det = comp
        .pointer("/status/type/shortDetail")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let st_name = comp
        .pointer("/status/type/name")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let state = comp
        .pointer("/status/type/state")
        .and_then(|x| x.as_str())
        .unwrap_or("in")
        .to_string();

    // Parse goal scorers & red cards from keyEvents[]
    let mut scorers: Vec<String> = Vec::new();
    let mut reds: u8 = 0;
    if let Some(events) = v.get("keyEvents").and_then(|x| x.as_array()) {
        for ev in events {
            let is_goal = ev.get("scoringPlay").and_then(|x| x.as_bool()).unwrap_or(false);
            let type_txt = ev
                .pointer("/type/text")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if type_txt.contains("red card") {
                reds = reds.saturating_add(1);
            }
            if is_goal {
                let min = ev
                    .pointer("/clock/displayValue")
                    .and_then(|x| x.as_str())
                    .unwrap_or("");
                let player = ev
                    .pointer("/participants/0/athlete/shortName")
                    .or_else(|| ev.pointer("/participants/0/athlete/displayName"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("");
                if !player.is_empty() {
                    let last = player.split_whitespace().last().unwrap_or(player);
                    let og = if type_txt.contains("own goal") { " (OG)" } else { "" };
                    let pk = if type_txt.contains("penalty") { " (P)" } else { "" };
                    if !min.is_empty() {
                        scorers.push(format!("{} {}{}{}", last, min, pk, og));
                    } else {
                        scorers.push(format!("{}{}{}", last, pk, og));
                    }
                }
            }
        }
    }

    // Keep latest 3 goal scorers compactly formatted
    let start = scorers.len().saturating_sub(3);
    let summary = scorers[start..].join(" · ");

    Some((hs, as_, clk, det, st_name, state, summary, reds, pen_note))
}

fn search_espn_teams(http: &HttpClient, query: &str) -> Vec<SearchTeamResult> {
    let encoded = url_encode_query(query);
    let path = format!("/apis/common/v3/search?query={}&limit=16&type=team", encoded);
    let Ok(body) = http.get_text("site.web.api.espn.com", &path) else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&body) else {
        return Vec::new();
    };
    let Some(items) = v.get("items").and_then(|x| x.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let id = item
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let name = item
            .get("displayName")
            .or_else(|| item.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let raw_sport = item
            .get("sport")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let raw_league = item
            .get("league")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let (sport_slug, league_slug, league_lbl) = match (raw_sport.as_str(), raw_league.as_str()) {
            ("soccer", _) => (
                "soccer".to_string(),
                "all".to_string(),
                if raw_league.is_empty() {
                    "Football".to_string()
                } else {
                    prettify_league(&raw_league)
                },
            ),
            ("basketball", "nba") => ("basketball".to_string(), "nba".to_string(), "NBA".to_string()),
            ("football", "nfl") => ("football".to_string(), "nfl".to_string(), "NFL".to_string()),
            ("hockey", "nhl") => ("hockey".to_string(), "nhl".to_string(), "NHL".to_string()),
            ("baseball", "mlb") => ("baseball".to_string(), "mlb".to_string(), "MLB".to_string()),
            _ => continue,
        };

        let abbr = item
            .get("abbreviation")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| name.chars().take(3).collect::<String>().to_uppercase());
        let logo_url = extract_search_logo_url(item);
        if !out
            .iter()
            .any(|r: &SearchTeamResult| r.id == id && r.league_slug == league_slug)
        {
            out.push(SearchTeamResult {
                sport_slug,
                league_slug,
                id,
                name,
                abbr,
                league: league_lbl,
                logo_url,
            });
            if out.len() >= 8 {
                break;
            }
        }
    }
    out
}

fn url_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Extract best logo URL from an ESPN search item (`logos[]` dark/default, `images[0].url`, or `logo`).
fn extract_search_logo_url(item: &Value) -> String {
    if let Some(arr) = item.get("logos").and_then(|x| x.as_array()) {
        for logo in arr {
            if let Some(rels) = logo.get("rel").and_then(|x| x.as_array()) {
                if rels.iter().any(|r| r.as_str() == Some("dark")) {
                    if let Some(href) = logo.get("href").and_then(|x| x.as_str()) {
                        if !href.is_empty() {
                            return href.to_string();
                        }
                    }
                }
            }
        }
        for logo in arr {
            if let Some(href) = logo.get("href").and_then(|x| x.as_str()) {
                if !href.is_empty() {
                    return href.to_string();
                }
            }
        }
    }
    if let Some(u) = item.pointer("/images/0/url").and_then(|x| x.as_str()) {
        if !u.is_empty() {
            return u.to_string();
        }
    }
    if let Some(u) = item.get("logo").and_then(|x| x.as_str()) {
        if !u.is_empty() {
            return u.to_string();
        }
    }
    String::new()
}

/// Prefer dark-mode crest (`rel` contains `"dark"`) from ESPN `team.logos[]`, falling back cleanly.
fn extract_best_logo_url(competitor: &Value) -> String {
    if let Some(arr) = competitor.pointer("/team/logos").and_then(|x| x.as_array()) {
        for logo in arr {
            if let Some(rels) = logo.get("rel").and_then(|x| x.as_array()) {
                let is_dark = rels.iter().any(|r| r.as_str() == Some("dark"));
                if is_dark {
                    if let Some(href) = logo.get("href").and_then(|x| x.as_str()) {
                        if !href.is_empty() {
                            return href.to_string();
                        }
                    }
                }
            }
        }
        if let Some(href) = arr
            .first()
            .and_then(|l| l.get("href"))
            .and_then(|x| x.as_str())
        {
            if !href.is_empty() {
                return href.to_string();
            }
        }
    }
    competitor
        .pointer("/team/logo")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn parse_team_color_hex(competitor: &Value) -> u32 {
    let raw = competitor
        .pointer("/team/color")
        .or_else(|| competitor.pointer("/team/alternateColor"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches('#');
    if raw.len() == 6 {
        if let Ok(hex) = u32::from_str_radix(raw, 16) {
            // Avoid pure black fallback shield on black OLED
            if hex > 0x1A1A1A {
                return hex;
            }
        }
    }
    0x3B4254
}

fn parse_espn_event(ev: &Value, fav_team_id: &str, default_league: &str) -> Option<MatchInfo> {
    let comp = ev.pointer("/competitions/0")?;
    let competitors = comp.get("competitors")?.as_array()?;
    if competitors.len() < 2 {
        return None;
    }

    let mut home = &competitors[0];
    let mut away = &competitors[1];
    if competitors[0].get("homeAway").and_then(|x| x.as_str()) == Some("away") {
        home = &competitors[1];
        away = &competitors[0];
    }

    let get_score = |c: &Value| -> String {
        if let Some(s) = c.pointer("/score/displayValue").and_then(|x| x.as_str()) {
            return s.to_string();
        }
        if let Some(s) = c.get("score").and_then(|x| x.as_str()) {
            return s.to_string();
        }
        if let Some(n) = c.pointer("/score/value").and_then(|x| x.as_f64()) {
            return format!("{}", n as i32);
        }
        "0".to_string()
    };

    let get_shootout = |c: &Value| -> Option<String> {
        c.pointer("/score/shootoutScore")
            .or_else(|| c.get("shootoutScore"))
            .and_then(|x| {
                x.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| x.as_f64().map(|n| format!("{}", n as i32)))
            })
            .filter(|s| !s.is_empty())
    };

    let home_id = home
        .pointer("/team/id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let away_id = away
        .pointer("/team/id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let home_name = home
        .pointer("/team/shortDisplayName")
        .or_else(|| home.pointer("/team/displayName"))
        .and_then(|x| x.as_str())
        .unwrap_or("Home")
        .to_string();
    let home_abbr = home
        .pointer("/team/abbreviation")
        .and_then(|x| x.as_str())
        .unwrap_or("HOM")
        .to_string();
    let away_name = away
        .pointer("/team/shortDisplayName")
        .or_else(|| away.pointer("/team/displayName"))
        .and_then(|x| x.as_str())
        .unwrap_or("Away")
        .to_string();
    let away_abbr = away
        .pointer("/team/abbreviation")
        .and_then(|x| x.as_str())
        .unwrap_or("AWY")
        .to_string();
    let home_logo_url = extract_best_logo_url(home);
    let away_logo_url = extract_best_logo_url(away);
    let home_color = parse_team_color_hex(home);
    let away_color = parse_team_color_hex(away);

    let state = comp
        .pointer("/status/type/state")
        .and_then(|x| x.as_str())
        .unwrap_or("pre")
        .to_string();
    let status_name = comp
        .pointer("/status/type/name")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let status_detail = comp
        .pointer("/status/type/shortDetail")
        .or_else(|| comp.pointer("/status/type/description"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let clock = comp
        .pointer("/status/displayClock")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    let league_raw = ev
        .pointer("/league/shortName")
        .or_else(|| ev.pointer("/league/name"))
        .or_else(|| ev.pointer("/seasonType/name"))
        .and_then(|x| x.as_str())
        .unwrap_or(default_league);
    let league = if league_raw.eq_ignore_ascii_case("Regular Season")
        || league_raw.eq_ignore_ascii_case("Preseason")
        || league_raw.eq_ignore_ascii_case("Postseason")
    {
        if default_league != "Football" {
            format!("{} · {}", default_league, league_raw)
        } else {
            prettify_league(league_raw)
        }
    } else {
        prettify_league(league_raw)
    };

    let venue = comp
        .pointer("/venue/fullName")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    let kickoff_utc = ev
        .get("date")
        .and_then(|x| x.as_str())
        .and_then(parse_espn_utc);

    let is_fav_home = home_id == fav_team_id;
    let hs = get_score(home);
    let as_ = get_score(away);
    let shootout_note = match (get_shootout(home), get_shootout(away)) {
        (Some(hp), Some(ap)) => format!("({}-{} P)", hp, ap),
        _ => String::new(),
    };

    // Respect ESPN's `competitor.winner` boolean so penalty shootout wins/losses NEVER falsely show 'D'!
    let home_winner = home.get("winner").and_then(|x| x.as_bool());
    let away_winner = away.get("winner").and_then(|x| x.as_bool());
    let fav_res = if state == "post" {
        if (is_fav_home && home_winner == Some(true)) || (!is_fav_home && away_winner == Some(true)) {
            'W'
        } else if (is_fav_home && away_winner == Some(true)) || (!is_fav_home && home_winner == Some(true)) {
            'L'
        } else {
            let hi = hs.parse::<i32>().unwrap_or(0);
            let ai = as_.parse::<i32>().unwrap_or(0);
            if hi == ai {
                'D'
            } else if (is_fav_home && hi > ai) || (!is_fav_home && ai > hi) {
                'W'
            } else {
                'L'
            }
        }
    } else {
        ' '
    };

    Some(MatchInfo {
        event_id: ev
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string(),
        league,
        venue,
        home_id,
        home_name,
        home_abbr,
        home_score: hs,
        home_logo_url,
        home_color,
        away_id,
        away_name,
        away_abbr,
        away_score: as_,
        away_logo_url,
        away_color,
        state,
        status_name,
        status_detail,
        clock,
        shootout_note,
        scorers_summary: String::new(),
        red_cards: 0,
        kickoff_utc,
        is_favorite_home: is_fav_home,
        favorite_result: fav_res,
    })
}

fn parse_espn_utc(raw: &str) -> Option<DateTime<Utc>> {
    let s = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    if s.len() == 17
        && s.ends_with('Z')
        && s.as_bytes().get(10) == Some(&b'T')
        && s.is_char_boundary(16)
    {
        let fixed = format!("{}:00Z", &s[..16]);
        if let Ok(dt) = DateTime::parse_from_rfc3339(&fixed) {
            return Some(dt.with_timezone(&Utc));
        }
    }
    None
}

fn clean_standing_summary(raw: &str) -> String {
    let mut s = raw.to_string();
    for prefix in [
        "Spanish ",
        "English ",
        "German ",
        "Italian ",
        "French ",
        "Saudi ",
        "Portuguese ",
        "Dutch ",
    ] {
        s = s.replace(prefix, "");
    }
    s.trim().to_string()
}

fn prettify_league(raw: &str) -> String {
    let low = raw.to_ascii_lowercase();
    if low.contains("champions league") && low.contains("afc") {
        "AFC CL".into()
    } else if low.contains("champions league") {
        "UCL".into()
    } else if low.contains("europa conference") || low.contains("conference league") {
        "UECL".into()
    } else if low.contains("europa league") {
        "UEL".into()
    } else if low.contains("laliga") || low.contains("la liga") {
        "LaLiga".into()
    } else if low.contains("copa del rey") {
        "Copa del Rey".into()
    } else if low.contains("supercopa") || low.contains("super cup") {
        "Supercopa".into()
    } else if low.contains("premier league") {
        "Premier League".into()
    } else if low.contains("fa cup") {
        "FA Cup".into()
    } else if low.contains("carabao") || low.contains("efl cup") || low.contains("league cup") {
        "Carabao Cup".into()
    } else if low.contains("serie a") {
        "Serie A".into()
    } else if low.contains("coppa italia") {
        "Coppa Italia".into()
    } else if low.contains("bundesliga") {
        "Bundesliga".into()
    } else if low.contains("dfb-pokal") || low.contains("dfb pokal") {
        "DFB-Pokal".into()
    } else if low.contains("ligue 1") {
        "Ligue 1".into()
    } else if low.contains("coupe de france") {
        "Coupe France".into()
    } else if low.contains("king's cup") || low.contains("kings cup") {
        "King's Cup".into()
    } else if low.contains("saudi") {
        "Saudi Pro".into()
    } else if low.contains("club world cup") {
        "Club WC".into()
    } else if low.contains("major league soccer") || low == "mls" {
        "MLS".into()
    } else if low.contains("friendly") {
        "Friendly".into()
    } else {
        // Strip dynamic leading season year like "2026-27 " or "2027-28 "
        let mut s = raw.trim();
        if s.len() > 8
            && s.as_bytes()[0..4].iter().all(|b| b.is_ascii_digit())
            && s.as_bytes()[4] == b'-'
            && s.as_bytes()[5..7].iter().all(|b| b.is_ascii_digit())
            && s.as_bytes()[7] == b' '
        {
            s = &s[8..];
        }
        clean_standing_summary(s)
    }
}
