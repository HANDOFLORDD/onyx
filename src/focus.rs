use crate::config::OnyxConfig;
use chrono::{Duration as ChronoDuration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

pub const FOCUS_TAGS: &[&str] = &["Study", "USMLE", "Deep Work", "Code", "Review"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FocusSessionRecord {
    pub date: String,       // YYYY-MM-DD (local)
    pub ended_at: String,   // HH:MM (local)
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
    pub sessions: Vec<u32>,
}

pub struct FocusEngine {
    pub duration_secs: u32,
    pub remaining_secs: u32,
    pub running: bool,
    pub finished: bool,
    pub tag_index: usize,
    last_tick: Instant,
    elapsed_in_current_secs: u32,
    history: Vec<FocusSessionRecord>,
}

impl FocusEngine {
    pub fn new() -> Self {
        let history = Self::load_history();
        Self {
            duration_secs: 40 * 60,
            remaining_secs: 40 * 60,
            running: false,
            finished: false,
            tag_index: 0,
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

    pub fn current_tag(&self) -> &'static str {
        FOCUS_TAGS[self.tag_index % FOCUS_TAGS.len()]
    }

    pub fn cycle_tag(&mut self) {
        self.tag_index = (self.tag_index + 1) % FOCUS_TAGS.len();
    }

    pub fn set_minutes(&mut self, mins: u32) {
        let m = mins.clamp(5, 180);
        self.duration_secs = m * 60;
        self.remaining_secs = m * 60;
        self.running = false;
        self.finished = false;
        self.elapsed_in_current_secs = 0;
        self.last_tick = Instant::now();
    }

    pub fn adjust_minutes(&mut self, delta: i32) {
        if self.running {
            return;
        }
        let cur = (self.duration_secs / 60) as i32;
        let next = (cur + delta).clamp(5, 180) as u32;
        self.set_minutes(next);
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

    /// Finish early and record completed minutes (if >= 1 minute elapsed).
    pub fn log_early_and_reset(&mut self) -> Option<u32> {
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
        // Keep up to 1,000 sessions (~2 years of daily study)
        if self.history.len() > 1000 {
            let excess = self.history.len() - 1000;
            self.history.drain(0..excess);
        }
        self.save_history();
    }

    /// Returns `(ticked, just_finished)`
    pub fn tick(&mut self) -> (bool, bool) {
        if !self.running {
            return (false, false);
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_secs() as u32;
        if elapsed >= 1 {
            self.last_tick = now;
            self.elapsed_in_current_secs += elapsed;
            if self.remaining_secs > elapsed {
                self.remaining_secs -= elapsed;
                return (true, false);
            } else {
                self.remaining_secs = 0;
                self.running = false;
                self.finished = true;
                let completed_mins = (self.duration_secs / 60).max(1);
                self.record_completed(completed_mins);
                self.elapsed_in_current_secs = 0;
                return (true, true);
            }
        }
        (false, false)
    }

    pub fn formatted(&self) -> String {
        let m = self.remaining_secs / 60;
        let s = self.remaining_secs % 60;
        format!("{:02}:{:02}", m, s)
    }

    pub fn progress(&self) -> f32 {
        if self.duration_secs == 0 {
            return 0.0;
        }
        1.0 - (self.remaining_secs as f32 / self.duration_secs as f32).clamp(0.0, 1.0)
    }

    fn summary_for_date(&self, date: NaiveDate, label: &str) -> DaySummary {
        let key = date.format("%Y-%m-%d").to_string();
        let mut sessions = Vec::new();
        let mut total = 0u32;
        for rec in &self.history {
            if rec.date == key {
                sessions.push(rec.duration_mins);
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

    /// Exact breakdown of yesterday's sessions — e.g., "3 sessions · 120m (40m, 40m, 40m)"
    pub fn yesterday_summary(&self) -> DaySummary {
        let yest = Local::now().date_naive() - ChronoDuration::days(1);
        self.summary_for_date(yest, "Yesterday")
    }

    pub fn format_day_detail(day: &DaySummary) -> String {
        if day.sessions.is_empty() {
            return "No sessions yet".to_string();
        }
        let breakdown: Vec<String> = day
            .sessions
            .iter()
            .take(5)
            .map(|m| format!("{}m", m))
            .collect();
        let suffix = if day.sessions.len() > 5 {
            format!(", +{}", day.sessions.len() - 5)
        } else {
            String::new()
        };
        let plural = if day.sessions.len() == 1 {
            "session"
        } else {
            "sessions"
        };
        format!(
            "{} {} · {}m ({}{})",
            day.sessions.len(),
            plural,
            day.total_mins,
            breakdown.join(", "),
            suffix
        )
    }

    /// Last 7 days total minutes (oldest -> today) + weekday 1-letter labels.
    pub fn last_7_days(&self) -> [(String, u32); 7] {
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
            let lbl = d.format("%a").to_string().chars().next().unwrap_or('?').to_string();
            (lbl, sum)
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
