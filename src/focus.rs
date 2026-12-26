use crate::config::OnyxConfig;
use chrono::{Duration as ChronoDuration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

pub const FOCUS_TAGS: &[&str] = &["Deep Work", "Code", "Study", "Create", "Read", "Write"];
#[allow(dead_code)]
pub const FOCUS_PRESETS: &[u32] = &[25, 45, 60, 90];
#[allow(dead_code)]
pub const BREAK_PRESETS: &[u32] = &[5, 10, 15, 20];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocusMode {
    Focus,
    Break,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FocusSessionRecord {
    pub date: String,     // YYYY-MM-DD (local)
    pub ended_at: String, // HH:MM (local)
    pub duration_mins: u32,
    pub tag: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct FocusHistoryFile {
    sessions: Vec<FocusSessionRecord>,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct DaySummary {
    pub label: String,
    pub total_mins: u32,
    pub sessions: Vec<(u32, String, String)>, // (duration_mins, tag, ended_at)
}

pub fn tag_color_hex(tag: &str) -> u32 {
    match tag {
        "Deep Work" => 0x5BA4FA, // Cobalt Ice
        "Code" => 0x2FD695,      // Mint Emerald
        "Study" => 0xA78BFA,     // Soft Violet
        "Create" => 0xF6A623,    // Warm Amber
        "Read" => 0x38BDF8,      // Sky Cyan
        "Write" => 0xF472B6,     // Editorial Rose
        _ => 0x94A3B8,
    }
}

#[derive(Clone, Copy, Debug)]
struct SavedSlot {
    duration_secs: u32,
    remaining_secs: u32,
    running: bool,
    finished: bool,
    elapsed_secs: u32,
}

impl SavedSlot {
    fn new(duration_secs: u32) -> Self {
        Self {
            duration_secs,
            remaining_secs: duration_secs,
            running: false,
            finished: false,
            elapsed_secs: 0,
        }
    }

    fn has_elapsed(&self) -> bool {
        !self.finished && self.remaining_secs < self.duration_secs
    }
}

/// Snapshot of whichever timer slot should drive the collapsed pill (prefers actively running slot!).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct PillTimerView {
    pub is_break: bool,
    pub duration_secs: u32,
    pub remaining_secs: u32,
    pub running: bool,
    pub finished: bool,
    pub has_elapsed: bool,
}

impl PillTimerView {
    pub fn remaining_fraction(&self) -> f32 {
        if self.duration_secs == 0 || self.finished {
            return 0.0;
        }
        (self.remaining_secs as f32 / self.duration_secs as f32).clamp(0.0, 1.0)
    }

    pub fn progress(&self) -> f32 {
        1.0 - self.remaining_fraction()
    }

    pub fn duration_mins(&self) -> u32 {
        (self.duration_secs / 60).max(1)
    }

    pub fn formatted(&self) -> String {
        if self.remaining_secs >= 3600 {
            let h = self.remaining_secs / 3600;
            let m = (self.remaining_secs % 3600) / 60;
            let s = self.remaining_secs % 60;
            format!("{}:{:02}:{:02}", h, m, s)
        } else {
            let m = self.remaining_secs / 60;
            let s = self.remaining_secs % 60;
            format!("{:02}:{:02}", m, s)
        }
    }
}

pub struct FocusEngine {
    pub mode: FocusMode,
    pub duration_secs: u32,
    pub remaining_secs: u32,
    pub running: bool,
    pub finished: bool,
    pub tag_index: usize,
    bg_slot: SavedSlot,
    last_tick: Instant,
    elapsed_in_current_secs: u32,
    history: Vec<FocusSessionRecord>,
}

#[allow(dead_code)]
impl FocusEngine {
    /// Offline deterministic fixture for headless `--snapshot` visual rendering.
    pub fn mock_for_snapshot() -> Self {
        let today = Local::now().date_naive();
        let mut history = Vec::new();
        type MockDayEntry<'a> = (u32, &'a str, &'a str);
        let days: [(i64, &[MockDayEntry<'_>]); 7] = [
            (6, &[(45, "Deep Work", "10:15"), (25, "Code", "15:40")]),
            (5, &[(60, "Code", "11:00"), (45, "Study", "16:20")]),
            (4, &[(25, "Read", "09:50")]),
            (3, &[(60, "Deep Work", "10:30"), (45, "Code", "14:15"), (30, "Create", "19:00")]),
            (2, &[(45, "Code", "11:20"), (45, "Deep Work", "16:00")]),
            (1, &[(60, "Deep Work", "10:00"), (25, "Write", "17:10")]),
            (0, &[(45, "Deep Work", "10:45"), (30, "Code", "14:30")]),
        ];
        for (offset, entries) in days {
            let d = (today - ChronoDuration::days(offset)).format("%Y-%m-%d").to_string();
            for &(mins, tag, ended) in entries {
                history.push(FocusSessionRecord {
                    date: d.clone(),
                    ended_at: ended.to_string(),
                    duration_mins: mins,
                    tag: tag.to_string(),
                });
            }
        }
        Self {
            mode: FocusMode::Focus,
            duration_secs: 45 * 60,
            remaining_secs: 28 * 60 + 14,
            running: true,
            finished: false,
            tag_index: 1,
            bg_slot: SavedSlot::new(10 * 60),
            last_tick: Instant::now(),
            elapsed_in_current_secs: 16 * 60 + 46,
            history,
        }
    }

    pub fn new() -> Self {
        let history = Self::load_history();
        Self {
            mode: FocusMode::Focus,
            duration_secs: 25 * 60,
            remaining_secs: 25 * 60,
            running: false,
            finished: false,
            tag_index: 0,
            bg_slot: SavedSlot::new(5 * 60),
            last_tick: Instant::now(),
            elapsed_in_current_secs: 0,
            history,
        }
    }

    pub fn any_running(&self) -> bool {
        self.running || self.bg_slot.running
    }

    pub fn mode_running(&self, m: FocusMode) -> bool {
        if self.mode == m {
            self.running
        } else {
            self.bg_slot.running
        }
    }

    /// Returns the active/paused/finished timer view for the collapsed notch pill,
    /// always prioritizing whichever mode is actively ticking even if the user peeked at the other tab!
    pub fn pill_view(&self) -> Option<PillTimerView> {
        if self.running {
            return Some(PillTimerView {
                is_break: self.mode == FocusMode::Break,
                duration_secs: self.duration_secs,
                remaining_secs: self.remaining_secs,
                running: true,
                finished: false,
                has_elapsed: self.has_elapsed(),
            });
        }
        if self.bg_slot.running {
            return Some(PillTimerView {
                is_break: self.mode == FocusMode::Focus,
                duration_secs: self.bg_slot.duration_secs,
                remaining_secs: self.bg_slot.remaining_secs,
                running: true,
                finished: false,
                has_elapsed: self.bg_slot.has_elapsed(),
            });
        }
        if self.finished || self.has_elapsed() {
            return Some(PillTimerView {
                is_break: self.mode == FocusMode::Break,
                duration_secs: self.duration_secs,
                remaining_secs: self.remaining_secs,
                running: false,
                finished: self.finished,
                has_elapsed: self.has_elapsed(),
            });
        }
        if self.bg_slot.finished || self.bg_slot.has_elapsed() {
            return Some(PillTimerView {
                is_break: self.mode == FocusMode::Focus,
                duration_secs: self.bg_slot.duration_secs,
                remaining_secs: self.bg_slot.remaining_secs,
                running: false,
                finished: self.bg_slot.finished,
                has_elapsed: self.bg_slot.has_elapsed(),
            });
        }
        None
    }

    fn history_path() -> PathBuf {
        OnyxConfig::data_dir().join("focus_history.json")
    }

    fn load_history() -> Vec<FocusSessionRecord> {
        let p = Self::history_path();
        fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str::<FocusHistoryFile>(&s).ok())
            .map(|f| f.sessions)
            .unwrap_or_default()
    }

    fn save_history(&self) {
        let p = Self::history_path();
        let tmp = p.with_extension("json.tmp");
        let file = FocusHistoryFile {
            sessions: self.history.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&file) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &p);
            }
        }
    }

    pub fn is_break(&self) -> bool {
        self.mode == FocusMode::Break
    }

    #[allow(dead_code)]
    pub fn presets(&self) -> &'static [u32] {
        match self.mode {
            FocusMode::Focus => FOCUS_PRESETS,
            FocusMode::Break => BREAK_PRESETS,
        }
    }

    pub fn current_tag(&self) -> &'static str {
        FOCUS_TAGS[self.tag_index % FOCUS_TAGS.len()]
    }

    pub fn cycle_tag(&mut self) {
        if self.mode == FocusMode::Focus {
            self.tag_index = (self.tag_index + 1) % FOCUS_TAGS.len();
        }
    }

    pub fn set_tag(&mut self, idx: usize) {
        if self.mode == FocusMode::Focus {
            self.tag_index = idx % FOCUS_TAGS.len();
        }
    }

    /// Non-destructive mode switch: swaps Focus <-> Break slots cleanly without stopping or wiping any running timer!
    pub fn set_mode(&mut self, next: FocusMode) {
        if self.mode == next {
            return;
        }
        let cur = SavedSlot {
            duration_secs: self.duration_secs,
            remaining_secs: self.remaining_secs,
            running: self.running,
            finished: self.finished,
            elapsed_secs: self.elapsed_in_current_secs,
        };
        let prev_bg = self.bg_slot;
        self.bg_slot = cur;
        self.mode = next;
        self.duration_secs = prev_bg.duration_secs;
        self.remaining_secs = prev_bg.remaining_secs;
        self.running = prev_bg.running;
        self.finished = prev_bg.finished;
        self.elapsed_in_current_secs = prev_bg.elapsed_secs;
    }

    pub fn toggle_mode(&mut self) {
        let next = match self.mode {
            FocusMode::Focus => FocusMode::Break,
            FocusMode::Break => FocusMode::Focus,
        };
        self.set_mode(next);
    }

    pub fn start_quick_break(&mut self, mins: u32) {
        self.set_mode(FocusMode::Break);
        self.bg_slot.running = false;
        self.set_minutes(mins);
        self.running = true;
        self.last_tick = Instant::now();
    }

    pub fn start_fresh_focus(&mut self) {
        self.set_mode(FocusMode::Focus);
        self.bg_slot.running = false;
        self.reset();
        self.running = true;
        self.last_tick = Instant::now();
    }

    pub fn set_minutes(&mut self, mins: u32) {
        let m = match self.mode {
            FocusMode::Focus => mins.clamp(5, 180),
            FocusMode::Break => mins.clamp(1, 60),
        };
        self.duration_secs = m * 60;
        self.remaining_secs = m * 60;
        self.running = false;
        self.finished = false;
        self.elapsed_in_current_secs = 0;
        if !self.bg_slot.running {
            self.last_tick = Instant::now();
        }
    }

    pub fn adjust_minutes(&mut self, delta_steps: i32) {
        if self.running {
            return;
        }
        let step = match self.mode {
            FocusMode::Focus => 5,
            FocusMode::Break => 1,
        };
        let cur = (self.duration_secs / 60) as i32;
        let raw = cur + delta_steps * step;
        let next = match self.mode {
            FocusMode::Focus => raw.clamp(5, 180) as u32,
            FocusMode::Break => raw.clamp(1, 60) as u32,
        };
        self.set_minutes(next);
    }

    /// Maps clockwise angle fraction [0.0, 1.0) from 12 o'clock onto clean dial minutes,
    /// with anti-wrap guard so dragging past 12 o'clock never teleports between min and max.
    pub fn set_from_wheel_fraction(&mut self, frac: f32, prev_frac: Option<f32>) -> f32 {
        if self.running || self.has_elapsed() {
            return frac;
        }
        let mut f = frac.clamp(0.0, 1.0);
        if let Some(prev) = prev_frac {
            if prev < 0.25 && f > 0.75 {
                f = 0.0;
            } else if prev > 0.75 && f < 0.25 {
                f = 1.0;
            }
        }
        let mins = match self.mode {
            FocusMode::Focus => {
                if f > 0.96 {
                    120
                } else {
                    (((f * 120.0) / 5.0).round() as u32 * 5).clamp(5, 120)
                }
            }
            FocusMode::Break => {
                if f > 0.96 {
                    30
                } else {
                    ((f * 30.0).round() as u32).clamp(1, 30)
                }
            }
        };
        if mins * 60 != self.duration_secs {
            self.set_minutes(mins);
        }
        f
    }

    /// Extend an active or paused session cleanly without losing elapsed time.
    pub fn extend_minutes(&mut self, extra_mins: u32) -> u32 {
        let max_secs: u32 = match self.mode {
            FocusMode::Focus => 180 * 60,
            FocusMode::Break => 60 * 60,
        };
        let add = (extra_mins * 60).min(max_secs.saturating_sub(self.duration_secs));
        if add > 0 {
            self.duration_secs += add;
            self.remaining_secs += add;
        }
        add / 60
    }

    /// Computes live completion wall-clock ETA (e.g. "14:42" or "2:42 PM").
    pub fn eta_formatted(&self, use_24h: bool) -> String {
        let eta = Local::now() + ChronoDuration::seconds(self.remaining_secs as i64);
        if use_24h {
            eta.format("%H:%M").to_string()
        } else {
            eta.format("%I:%M %p").to_string().trim_start_matches('0').to_string()
        }
    }

    pub fn has_elapsed(&self) -> bool {
        !self.finished && self.remaining_secs < self.duration_secs
    }

    pub fn can_log_early(&self) -> bool {
        self.mode == FocusMode::Focus && self.elapsed_in_current_secs >= 60
    }

    pub fn toggle(&mut self) {
        if self.finished {
            self.remaining_secs = self.duration_secs;
            self.finished = false;
            self.elapsed_in_current_secs = 0;
        }
        self.running = !self.running;
        if self.running {
            // Starting this mode cleanly pauses the other slot without losing its remaining time!
            self.bg_slot.running = false;
            self.last_tick = Instant::now();
        }
    }

    pub fn reset(&mut self) {
        self.remaining_secs = self.duration_secs;
        self.running = false;
        self.finished = false;
        self.elapsed_in_current_secs = 0;
        if !self.bg_slot.running {
            self.last_tick = Instant::now();
        }
    }

    /// Finish early and record completed Focus minutes (if >= 1 minute elapsed).
    pub fn log_early_and_reset(&mut self) -> Option<u32> {
        if self.mode == FocusMode::Break {
            self.reset();
            return None;
        }
        let mins = self.elapsed_in_current_secs / 60;
        if mins >= 1 {
            self.record_completed(mins);
            self.reset();
            Some(mins)
        } else {
            self.reset();
            None
        }
    }

    fn record_completed(&mut self, mins: u32) {
        if mins == 0 {
            return;
        }
        let now = Local::now();
        self.history.push(FocusSessionRecord {
            date: now.format("%Y-%m-%d").to_string(),
            ended_at: now.format("%H:%M").to_string(),
            duration_mins: mins,
            tag: self.current_tag().to_string(),
        });
        if self.history.len() > 1000 {
            let excess = self.history.len() - 1000;
            self.history.drain(0..excess);
        }
        self.save_history();
    }

    /// Returns `(ticked, finished_mode)` — seamlessly ticks whichever slot is active (foreground OR background!)
    pub fn tick(&mut self) -> (bool, Option<FocusMode>) {
        if !self.running && !self.bg_slot.running {
            return (false, None);
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_secs() as u32;
        if elapsed < 1 {
            return (false, None);
        }
        self.last_tick = now;

        if self.running {
            self.elapsed_in_current_secs += elapsed;
            if self.remaining_secs > elapsed {
                self.remaining_secs -= elapsed;
                return (true, None);
            } else {
                let finished_mode = self.mode;
                self.remaining_secs = 0;
                self.running = false;
                self.finished = true;
                if finished_mode == FocusMode::Focus {
                    let completed_mins = (self.duration_secs / 60).max(1);
                    self.record_completed(completed_mins);
                }
                self.elapsed_in_current_secs = 0;
                return (true, Some(finished_mode));
            }
        } else if self.bg_slot.running {
            let bg_mode = match self.mode {
                FocusMode::Focus => FocusMode::Break,
                FocusMode::Break => FocusMode::Focus,
            };
            self.bg_slot.elapsed_secs += elapsed;
            if self.bg_slot.remaining_secs > elapsed {
                self.bg_slot.remaining_secs -= elapsed;
                return (true, None);
            } else {
                self.bg_slot.remaining_secs = 0;
                self.bg_slot.running = false;
                self.bg_slot.finished = true;
                if bg_mode == FocusMode::Focus {
                    let completed_mins = (self.bg_slot.duration_secs / 60).max(1);
                    self.record_completed(completed_mins);
                }
                self.bg_slot.elapsed_secs = 0;
                self.set_mode(bg_mode);
                return (true, Some(bg_mode));
            }
        }
        (false, None)
    }

    pub fn formatted(&self) -> String {
        if self.remaining_secs >= 3600 {
            let h = self.remaining_secs / 3600;
            let m = (self.remaining_secs % 3600) / 60;
            let s = self.remaining_secs % 60;
            format!("{}:{:02}:{:02}", h, m, s)
        } else {
            let m = self.remaining_secs / 60;
            let s = self.remaining_secs % 60;
            format!("{:02}:{:02}", m, s)
        }
    }

    #[allow(dead_code)]
    pub fn duration_mins(&self) -> u32 {
        (self.duration_secs / 60).max(1)
    }

    #[allow(dead_code)]
    pub fn progress(&self) -> f32 {
        if self.duration_secs == 0 {
            return 0.0;
        }
        1.0 - (self.remaining_secs as f32 / self.duration_secs as f32).clamp(0.0, 1.0)
    }

    /// Fraction of time REMAINING (`1.0` at start -> `0.0` when empty), for the draining notch bar & vernier!
    pub fn remaining_fraction(&self) -> f32 {
        if self.duration_secs == 0 || self.finished {
            return 0.0;
        }
        (self.remaining_secs as f32 / self.duration_secs as f32).clamp(0.0, 1.0)
    }

    /// Visual bar fraction: shows selected duration when idle, and remaining draining bar when active.
    pub fn wheel_fraction(&self) -> f32 {
        if self.running || self.has_elapsed() || self.finished {
            self.remaining_fraction()
        } else {
            let max_dial_mins = match self.mode {
                FocusMode::Focus => 120.0,
                FocusMode::Break => 30.0,
            };
            ((self.duration_secs as f32 / 60.0) / max_dial_mins).clamp(0.04, 1.0)
        }
    }

    pub fn format_minutes_human(mins: u32) -> String {
        if mins == 0 {
            return "0m".to_string();
        }
        if mins < 60 {
            return format!("{}m", mins);
        }
        let h = mins / 60;
        let rem = mins % 60;
        if rem == 0 {
            format!("{}h", h)
        } else {
            format!("{}h {}m", h, rem)
        }
    }

    fn summary_for_date(&self, date: NaiveDate, label: &str) -> DaySummary {
        let key = date.format("%Y-%m-%d").to_string();
        let mut sessions = Vec::new();
        let mut total = 0u32;
        for rec in &self.history {
            if rec.date == key {
                sessions.push((rec.duration_mins, rec.tag.clone(), rec.ended_at.clone()));
                total += rec.duration_mins;
            }
        }
        DaySummary {
            label: label.to_string(),
            total_mins: total,
            sessions,
        }
    }

    /// Summary for one of the 7 chart columns (`idx` in `0..=6`, where `6` is Today).
    pub fn day_summary_for_chart_index(&self, idx: usize) -> DaySummary {
        let clamped = idx.min(6);
        let offset = (6 - clamped) as i64;
        let date = Local::now().date_naive() - ChronoDuration::days(offset);
        let label = match offset {
            0 => "Today".to_string(),
            1 => "Yesterday".to_string(),
            _ => date.format("%a %d").to_string(),
        };
        self.summary_for_date(date, &label)
    }

    /// Difference in minutes between Today and Yesterday (only when either has activity).
    pub fn delta_vs_yesterday(&self) -> Option<i32> {
        let t = self.today_summary().total_mins as i32;
        let y = self.yesterday_summary().total_mins as i32;
        if t == 0 && y == 0 {
            None
        } else {
            Some(t - y)
        }
    }

    pub fn today_summary(&self) -> DaySummary {
        let today = Local::now().date_naive();
        self.summary_for_date(today, "Today")
    }

    pub fn yesterday_summary(&self) -> DaySummary {
        let yest = Local::now().date_naive() - ChronoDuration::days(1);
        self.summary_for_date(yest, "Yesterday")
    }

    pub fn format_day_detail(day: &DaySummary, is_today: bool) -> String {
        if day.sessions.is_empty() {
            return if is_today {
                "Ready for your first sprint".to_string()
            } else {
                "No sessions recorded".to_string()
            };
        }
        let n = day.sessions.len();
        let plural = if n == 1 { "session" } else { "sessions" };
        if n <= 2 {
            let items: Vec<String> = day
                .sessions
                .iter()
                .map(|(m, tag, _)| {
                    if tag.is_empty() {
                        format!("{}m", m)
                    } else {
                        format!("{}m {}", m, tag)
                    }
                })
                .collect();
            format!("{} {} · {}", n, plural, items.join(", "))
        } else {
            let breakdown: Vec<String> = day
                .sessions
                .iter()
                .take(4)
                .map(|(m, _, _)| format!("{}m", m))
                .collect();
            let suffix = if n > 4 {
                format!(", +{}", n - 4)
            } else {
                String::new()
            };
            format!("{} {} · {}{}", n, plural, breakdown.join(", "), suffix)
        }
    }

    /// Last 7 days: `(1-letter label, short weekday e.g. "Thu", total_mins)` from oldest to today.
    pub fn last_7_days(&self) -> [(String, String, u32); 7] {
        let today = Local::now().date_naive();
        std::array::from_fn(|i| {
            let offset = (6 - i) as i64;
            let d = today - ChronoDuration::days(offset);
            let key = d.format("%Y-%m-%d").to_string();
            let sum: u32 = self
                .history
                .iter()
                .filter(|r| r.date == key)
                .map(|r| r.duration_mins)
                .sum();
            let short = d.format("%a").to_string();
            let lbl = short.chars().next().unwrap_or('?').to_string();
            (lbl, short, sum)
        })
    }

    /// Consecutive days with >= 1 completed session (counting today or yesterday as streak head).
    pub fn streak_days(&self) -> u32 {
        let today = Local::now().date_naive();
        let has_day = |d: NaiveDate| -> bool {
            let k = d.format("%Y-%m-%d").to_string();
            self.history.iter().any(|r| r.date == k)
        };
        let mut cur = if has_day(today) {
            today
        } else if has_day(today - ChronoDuration::days(1)) {
            today - ChronoDuration::days(1)
        } else {
            return 0;
        };
        let mut streak = 0u32;
        while has_day(cur) && streak < 365 {
            streak += 1;
            cur -= ChronoDuration::days(1);
        }
        streak
    }
}

/// Pure-Rust zero-asset, zero-persistent-RAM harmonic chime synthesized on a short-lived thread
/// and played through Windows `winmm.dll` (`PlaySoundW` with `SND_MEMORY`).
/// Buffer (~110 KB) is freed immediately after the 1.25s resonance finishes!
pub fn play_completion_chime(is_break: bool) {
    std::thread::spawn(move || {
        #[link(name = "winmm")]
        extern "system" {
            fn PlaySoundW(psz_sound: *const u8, hmod: isize, fdw_sound: u32) -> i32;
        }
        const SND_SYNC: u32 = 0x0000;
        const SND_MEMORY: u32 = 0x0004;
        const SND_NODEFAULT: u32 = 0x0002;

        let sample_rate = 44100u32;
        let duration_secs = if is_break { 1.05f32 } else { 1.45f32 };
        let num_samples = (sample_rate as f32 * duration_secs) as usize;
        let data_bytes = (num_samples * 2) as u32;

        // Minimal 44-byte PCM WAV header + 16-bit mono samples
        let mut wav = Vec::with_capacity(44 + data_bytes as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());

        // Warm studio marimba/bowl chord:
        // Focus complete: C5 -> E5 -> G5 -> C6 soft ascending chime
        // Break complete: G5 -> C6 airy wake chime
        let notes: &[(f32, f32, f32)] = if is_break {
            &[(783.99, 0.0, 0.24), (1046.50, 0.12, 0.20)]
        } else {
            &[
                (523.25, 0.00, 0.22),
                (659.25, 0.10, 0.20),
                (783.99, 0.20, 0.19),
                (1046.50, 0.30, 0.14),
            ]
        };

        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let mut acc = 0.0f32;
            for &(freq, onset, amp) in notes {
                if t >= onset {
                    let lt = t - onset;
                    // Smooth 6ms attack + velvety exponential decay
                    let attack = (lt / 0.006).min(1.0);
                    let decay = (-lt * 3.4).exp();
                    let env = attack * decay;
                    let w = std::f32::consts::TAU * freq * lt;
                    // Fundamental + gentle warm 2nd harmonic + tiny 3rd bell shimmer
                    let tone = w.sin()
                        + 0.22 * (2.0 * w).sin() * (-lt * 6.0).exp()
                        + 0.06 * (3.0 * w).sin() * (-lt * 10.0).exp();
                    acc += tone * env * amp;
                }
            }
            let clamped = (acc * 0.85).clamp(-0.98, 0.98);
            let sample = (clamped * 32767.0) as i16;
            wav.extend_from_slice(&sample.to_le_bytes());
        }

        unsafe {
            let _ = PlaySoundW(wav.as_ptr(), 0, SND_MEMORY | SND_SYNC | SND_NODEFAULT);
        }
    });
}
