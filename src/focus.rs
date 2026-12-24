use crate::config::OnyxConfig;
use chrono::{Duration as ChronoDuration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

pub const FOCUS_TAGS: &[&str] = &["Deep Work", "Code", "Study", "Create", "Read", "Write"];
pub const FOCUS_PRESETS: &[u32] = &[25, 45, 60, 90];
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
    pub sessions: Vec<(u32, String)>,
}

pub struct FocusEngine {
    pub mode: FocusMode,
    pub duration_secs: u32,
    pub remaining_secs: u32,
    pub running: bool,
    pub finished: bool,
    pub tag_index: usize,
    focus_duration_secs: u32,
    break_duration_secs: u32,
    last_tick: Instant,
    elapsed_in_current_secs: u32,
    history: Vec<FocusSessionRecord>,
}

impl FocusEngine {
    pub fn new() -> Self {
        let history = Self::load_history();
        Self {
            mode: FocusMode::Focus,
            duration_secs: 25 * 60,
            remaining_secs: 25 * 60,
            running: false,
            finished: false,
            tag_index: 0,
            focus_duration_secs: 25 * 60,
            break_duration_secs: 5 * 60,
            last_tick: Instant::now(),
            elapsed_in_current_secs: 0,
            history,
        }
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

    pub fn set_mode(&mut self, next: FocusMode) {
        if self.mode == next {
            return;
        }
        match self.mode {
            FocusMode::Focus => self.focus_duration_secs = self.duration_secs,
            FocusMode::Break => self.break_duration_secs = self.duration_secs,
        }
        self.mode = next;
        let dur = match next {
            FocusMode::Focus => self.focus_duration_secs,
            FocusMode::Break => self.break_duration_secs,
        };
        self.duration_secs = dur;
        self.remaining_secs = dur;
        self.running = false;
        self.finished = false;
        self.elapsed_in_current_secs = 0;
        self.last_tick = Instant::now();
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
        self.set_minutes(mins);
        self.running = true;
        self.last_tick = Instant::now();
    }

    pub fn start_fresh_focus(&mut self) {
        self.set_mode(FocusMode::Focus);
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
        match self.mode {
            FocusMode::Focus => self.focus_duration_secs = self.duration_secs,
            FocusMode::Break => self.break_duration_secs = self.duration_secs,
        }
        self.running = false;
        self.finished = false;
        self.elapsed_in_current_secs = 0;
        self.last_tick = Instant::now();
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

    /// Maps clockwise angle fraction [0.0, 1.0) from 12 o'clock onto clean dial minutes.
    pub fn set_from_wheel_fraction(&mut self, frac: f32) {
        if self.running || self.has_elapsed() {
            return;
        }
        let f = frac.clamp(0.0, 1.0);
        let mins = match self.mode {
            FocusMode::Focus => {
                if f > 0.97 {
                    120
                } else {
                    (((f * 120.0) / 5.0).round() as u32 * 5).clamp(5, 120)
                }
            }
            FocusMode::Break => {
                if f > 0.97 {
                    30
                } else {
                    ((f * 30.0).round() as u32).clamp(1, 30)
                }
            }
        };
        if mins * 60 != self.duration_secs {
            self.set_minutes(mins);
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
        self.last_tick = Instant::now();
    }

    pub fn reset(&mut self) {
        self.remaining_secs = self.duration_secs;
        self.running = false;
        self.finished = false;
        self.elapsed_in_current_secs = 0;
        self.last_tick = Instant::now();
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
        if mins == 0 || self.mode != FocusMode::Focus {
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

    /// Returns `(ticked, finished_mode)`
    pub fn tick(&mut self) -> (bool, Option<FocusMode>) {
        if !self.running {
            return (false, None);
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_secs() as u32;
        if elapsed >= 1 {
            self.last_tick = now;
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

    pub fn duration_mins(&self) -> u32 {
        (self.duration_secs / 60).max(1)
    }

    pub fn progress(&self) -> f32 {
        if self.duration_secs == 0 {
            return 0.0;
        }
        1.0 - (self.remaining_secs as f32 / self.duration_secs as f32).clamp(0.0, 1.0)
    }

    /// Visual wheel arc fraction: shows selected duration dial when idle, and elapsed countdown when active.
    pub fn wheel_fraction(&self) -> f32 {
        if self.running || self.has_elapsed() || self.finished {
            self.progress()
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
                sessions.push((rec.duration_mins, rec.tag.clone()));
                total += rec.duration_mins;
            }
        }
        DaySummary {
            label: label.to_string(),
            total_mins: total,
            sessions,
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
                "Ready to start your first session".to_string()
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
                .map(|(m, tag)| {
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
                .map(|(m, _)| format!("{}m", m))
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
