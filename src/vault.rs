use crate::config::OnyxConfig;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::System::Ole::CF_UNICODETEXT;

#[derive(Clone, Debug)]
pub struct ClipEntry {
    pub text: String,
    pub preview: String,
    pub time: String,
    pub pinned: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuickNote {
    pub text: String,
    pub done: bool,
    pub created: String,
}

pub struct VaultEngine {
    pub clips: Vec<ClipEntry>,
    pub notes: Vec<QuickNote>,
    ignore_next_clip_text: Option<String>,
}

impl VaultEngine {
    /// Offline deterministic fixture for headless `--snapshot` visual rendering.
    pub fn mock_for_snapshot() -> Self {
        Self {
            clips: vec![
                ClipEntry {
                    text: "cargo build --release --locked".to_string(),
                    preview: "cargo build --release --locked".to_string(),
                    time: "2m ago".to_string(),
                    pinned: true,
                },
                ClipEntry {
                    text: "https://github.com/HANDOFLORDD/rustynotch".to_string(),
                    preview: "https://github.com/HANDOFLORDD/rustynotch".to_string(),
                    time: "14m ago".to_string(),
                    pinned: false,
                },
            ],
            notes: vec![
                QuickNote {
                    text: "Polish Liquid Glass top specular rim".to_string(),
                    done: false,
                    created: "Today".to_string(),
                },
                QuickNote {
                    text: "Ship RustyNotch v5.0 Beta".to_string(),
                    done: true,
                    created: "Today".to_string(),
                },
            ],
            ignore_next_clip_text: None,
        }
    }

    pub fn new() -> Self {
        let notes = Self::load_notes();
        let mut s = Self {
            clips: Vec::new(),
            notes,
            ignore_next_clip_text: None,
        };
        // Seed initial clipboard item if text is currently on clipboard
        s.on_clipboard_update();
        s
    }

    fn notes_path() -> PathBuf {
        OnyxConfig::data_dir().join("notes.json")
    }

    fn load_notes() -> Vec<QuickNote> {
        let p = Self::notes_path();
        fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<QuickNote>>(&s).ok())
            .unwrap_or_default()
    }

    fn save_notes(&self) {
        let p = Self::notes_path();
        let tmp = p.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(&self.notes) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &p);
            }
        }
    }

    pub fn on_clipboard_update(&mut self) -> bool {
        let Some(raw) = read_clipboard_text() else {
            return false;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 8192 {
            return false;
        }
        if self.ignore_next_clip_text.as_deref() == Some(trimmed) {
            self.ignore_next_clip_text = None;
            return false;
        }

        let text = trimmed.to_string();
        let preview = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        // Deduplicate: keep pinned status if already present and promote to top of its group
        let was_pinned = self
            .clips
            .iter()
            .find(|c| c.text == text)
            .map(|c| c.pinned)
            .unwrap_or(false);
        self.clips.retain(|c| c.text != text);

        let entry = ClipEntry {
            text,
            preview,
            time: Local::now().format("%H:%M").to_string(),
            pinned: was_pinned,
        };
        let insert_idx = if was_pinned {
            0
        } else {
            self.clips.iter().take_while(|c| c.pinned).count()
        };
        self.clips.insert(insert_idx, entry);
        if self.clips.len() > 20 {
            self.clips.truncate(20);
        }
        true
    }

    pub fn copy_clip(&mut self, idx: usize) -> bool {
        let Some(entry) = self.clips.get(idx).cloned() else {
            return false;
        };
        self.ignore_next_clip_text = Some(entry.text.clone());
        write_clipboard_text(&entry.text)
    }

    pub fn toggle_pin_clip(&mut self, idx: usize) {
        if idx >= self.clips.len() {
            return;
        }
        self.clips[idx].pinned = !self.clips[idx].pinned;
        self.clips.sort_by_key(|c| !c.pinned);
    }

    pub fn delete_clip(&mut self, idx: usize) {
        if idx < self.clips.len() {
            self.clips.remove(idx);
        }
    }

    pub fn clear_unpinned_clips(&mut self) {
        self.clips.retain(|c| c.pinned);
    }

    /// Add a task/note directly from manual text input (or from a clipboard item).
    pub fn add_note_text(&mut self, raw: &str) -> bool {
        let cleaned = raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if cleaned.is_empty() {
            return false;
        }
        let clipped: String = cleaned.chars().take(180).collect();
        self.notes.insert(
            0,
            QuickNote {
                text: clipped,
                done: false,
                created: Local::now().format("%b %d · %H:%M").to_string(),
            },
        );
        if self.notes.len() > 30 {
            self.notes.truncate(30);
        }
        self.save_notes();
        true
    }

    /// Promote an existing Clipboard Vault entry straight into the To-Do list!
    pub fn add_clip_to_notes(&mut self, idx: usize) -> bool {
        let Some(text) = self.clips.get(idx).map(|c| c.text.clone()) else {
            return false;
        };
        self.add_note_text(&text)
    }

    /// Capture current clipboard text directly as a persistent Quick Note!
    pub fn add_note_from_clipboard(&mut self) -> bool {
        let Some(raw) = read_clipboard_text() else {
            return false;
        };
        self.add_note_text(&raw)
    }

    pub fn toggle_note_done(&mut self, idx: usize) {
        if let Some(n) = self.notes.get_mut(idx) {
            n.done = !n.done;
            self.save_notes();
        }
    }

    pub fn delete_note(&mut self, idx: usize) {
        if idx < self.notes.len() {
            self.notes.remove(idx);
            self.save_notes();
        }
    }

    pub fn clear_done_notes(&mut self) {
        let before = self.notes.len();
        self.notes.retain(|n| !n.done);
        if self.notes.len() != before {
            self.save_notes();
        }
    }
}

pub fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let res = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|h| {
            let ptr = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < 16384 && *ptr.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            let _ = GlobalUnlock(HGLOBAL(h.0));
            Some(s)
        });
        let _ = CloseClipboard();
        res
    }
}

pub fn write_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        if !ok {
            let _ = GlobalFree(hmem);
        }
        ok
    }
}
