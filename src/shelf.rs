use crate::config::OnyxConfig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows::core::{implement, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, E_FAIL, GlobalFree,
    HGLOBAL, HWND, LPARAM, POINTL, S_OK, WPARAM,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_USER};

pub const WM_SHELF_WAKE: u32 = WM_USER + 43;
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, RegisterDragDrop,
    ReleaseStgMedium, RevokeDragDrop, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
    DROPEFFECT_MOVE, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, DragQueryFileW, ILCreateFromPathW, ILFree,
    SHCreateShellItemArrayFromIDLists, DROPFILES, HDROP,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShelfItem {
    pub path: String,
    pub name: String,
    pub ext: String,
    pub is_dir: bool,
    pub size_bytes: u64,
}

impl ShelfItem {
    pub fn from_path(p: &Path) -> Option<Self> {
        let meta = fs::metadata(p).ok()?;
        let is_dir = meta.is_dir();
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| p.to_string_lossy().to_string());
        let ext = if is_dir {
            "DIR".to_string()
        } else {
            p.extension()
                .map(|e| e.to_string_lossy().to_ascii_uppercase())
                .filter(|e| !e.is_empty() && e.len() <= 5)
                .unwrap_or_else(|| "FILE".to_string())
        };
        Some(Self {
            path: p.to_string_lossy().to_string(),
            name,
            ext,
            is_dir,
            size_bytes: if is_dir { 0 } else { meta.len() },
        })
    }

    pub fn formatted_size(&self) -> String {
        if self.is_dir {
            return "Folder".to_string();
        }
        let b = self.size_bytes as f64;
        if b >= 1_073_741_824.0 {
            format!("{:.1} GB", b / 1_073_741_824.0)
        } else if b >= 1_048_576.0 {
            format!("{:.1} MB", b / 1_048_576.0)
        } else if b >= 1024.0 {
            format!("{:.0} KB", b / 1024.0)
        } else {
            format!("{} B", self.size_bytes)
        }
    }
}

#[derive(Default)]
pub struct ShelfSharedState {
    pub items: Vec<ShelfItem>,
    pub drag_hovering: bool,
    pub pending_drop_paths: Vec<String>,
    pub changed: bool,
}

pub struct ShelfManager {
    pub shared: Arc<Mutex<ShelfSharedState>>,
    registered_hwnd: Option<HWND>,
}

impl ShelfManager {
    pub fn new() -> Self {
        let mut items = Self::load_from_disk();
        items.retain(|it| Path::new(&it.path).exists());
        Self {
            shared: Arc::new(Mutex::new(ShelfSharedState {
                items,
                drag_hovering: false,
                pending_drop_paths: Vec::new(),
                changed: false,
            })),
            registered_hwnd: None,
        }
    }

    fn shelf_path() -> PathBuf {
        OnyxConfig::data_dir().join("shelf.json")
    }

    fn load_from_disk() -> Vec<ShelfItem> {
        let p = Self::shelf_path();
        fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<ShelfItem>>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(st) = self.shared.lock() {
            let p = Self::shelf_path();
            let tmp = p.with_extension("json.tmp");
            if let Ok(json) = serde_json::to_string_pretty(&st.items) {
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::rename(&tmp, &p);
                }
            }
        }
    }

    pub fn register_drop_target(&mut self, hwnd: HWND) {
        let target: IDropTarget = NotchDropTarget {
            shared: Arc::clone(&self.shared),
            hwnd_raw: hwnd.0 as isize,
        }
        .into();
        unsafe {
            if RegisterDragDrop(hwnd, &target).is_ok() {
                self.registered_hwnd = Some(hwnd);
            }
        }
    }

    pub fn unregister(&mut self) {
        if let Some(hwnd) = self.registered_hwnd.take() {
            unsafe {
                let _ = RevokeDragDrop(hwnd);
            }
        }
    }

    /// Process any files dropped onto the notch via OLE IDropTarget; returns true if new files were added!
    pub fn drain_pending_drops(&self) -> usize {
        let mut added = 0usize;
        let mut need_save = false;
        if let Ok(mut st) = self.shared.lock() {
            if !st.pending_drop_paths.is_empty() {
                let paths = std::mem::take(&mut st.pending_drop_paths);
                for p in paths {
                    let exists = st.items.iter().any(|it| it.path.eq_ignore_ascii_case(&p));
                    if !exists {
                        if let Some(item) = ShelfItem::from_path(Path::new(&p)) {
                            st.items.insert(0, item);
                            added += 1;
                            need_save = true;
                        }
                    }
                }
                if st.items.len() > 24 {
                    st.items.truncate(24);
                }
                st.changed = true;
            }
        }
        if need_save {
            self.save();
        }
        added
    }

    pub fn is_drag_hovering(&self) -> bool {
        self.shared.lock().map(|s| s.drag_hovering).unwrap_or(false)
    }

    pub fn snapshot_items(&self) -> Vec<ShelfItem> {
        self.shared
            .lock()
            .map(|s| s.items.clone())
            .unwrap_or_default()
    }

    pub fn count(&self) -> usize {
        self.shared.lock().map(|s| s.items.len()).unwrap_or(0)
    }

    pub fn remove_index(&self, idx: usize) {
        if let Ok(mut st) = self.shared.lock() {
            if idx < st.items.len() {
                st.items.remove(idx);
                st.changed = true;
            }
        }
        self.save();
    }

    pub fn clear_all(&self) {
        if let Ok(mut st) = self.shared.lock() {
            st.items.clear();
            st.changed = true;
        }
        self.save();
    }

    pub fn prune_missing(&self) {
        let mut removed = false;
        if let Ok(mut st) = self.shared.lock() {
            let before = st.items.len();
            st.items.retain(|it| Path::new(&it.path).exists());
            removed = st.items.len() != before;
        }
        if removed {
            self.save();
        }
    }

    /// Initiates a REAL Windows Shell OLE Drag-Out operation for one or more shelf files!
    /// Drops natively into Arky, File Explorer, Brave file uploads, Discord, WhatsApp, Obsidian, etc.
    /// Returns `true` if dropped as MOVE (and automatically prunes moved items from the shelf).
    pub fn start_drag_out(&self, paths: &[String]) -> bool {
        if paths.is_empty() {
            return false;
        }
        let valid_paths: Vec<String> = paths
            .iter()
            .filter(|p| Path::new(p).exists())
            .cloned()
            .collect();
        if valid_paths.is_empty() {
            self.prune_missing();
            return false;
        }

        unsafe {
            let mut pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(valid_paths.len());
            for p in &valid_paths {
                let wide: Vec<u16> = p.encode_utf16().chain(std::iter::once(0)).collect();
                let pidl = ILCreateFromPathW(PCWSTR(wide.as_ptr()));
                if !pidl.is_null() {
                    pidls.push(pidl);
                }
            }
            if pidls.is_empty() {
                return false;
            }

            let const_pidls: Vec<*const ITEMIDLIST> = pidls.iter().map(|&p| p as *const _).collect();
            let data_obj: Option<IDataObject> = SHCreateShellItemArrayFromIDLists(&const_pidls)
                .ok()
                .and_then(|arr| arr.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).ok());

            for pidl in pidls {
                ILFree(Some(pidl as *const _));
            }

            let Some(data_obj) = data_obj else {
                return false;
            };

            let drop_source: IDropSource = NotchDropSource.into();
            let mut effect = DROPEFFECT_NONE;
            let hr = DoDragDrop(
                &data_obj,
                &drop_source,
                DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK,
                &mut effect,
            );

            let moved = hr == DRAGDROP_S_DROP && (effect.0 & DROPEFFECT_MOVE.0) != 0;
            if moved {
                if let Ok(mut st) = self.shared.lock() {
                    st.items
                        .retain(|it| !valid_paths.iter().any(|vp| vp.eq_ignore_ascii_case(&it.path)));
                    st.changed = true;
                }
                self.save();
            } else {
                self.prune_missing();
            }
            moved
        }
    }

    /// Copies file(s) onto the Windows Clipboard as real `CF_HDROP` so Ctrl+V pastes them in any folder or app!
    pub fn copy_files_to_clipboard(paths: &[String]) -> bool {
        if paths.is_empty() {
            return false;
        }
        let mut wide_block: Vec<u16> = Vec::new();
        for p in paths {
            wide_block.extend(p.encode_utf16());
            wide_block.push(0);
        }
        wide_block.push(0); // Double-null terminator required by DROPFILES

        let header_size = std::mem::size_of::<DROPFILES>();
        let total_bytes = header_size + wide_block.len() * 2;

        unsafe {
            if OpenClipboard(HWND::default()).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total_bytes) else {
                let _ = CloseClipboard();
                return false;
            };
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(hmem);
                let _ = CloseClipboard();
                return false;
            }
            let df = ptr as *mut DROPFILES;
            (*df).pFiles = header_size as u32;
            (*df).fWide = BOOL(1);
            std::ptr::copy_nonoverlapping(
                wide_block.as_ptr() as *const u8,
                ptr.add(header_size),
                wide_block.len() * 2,
            );
            let _ = GlobalUnlock(hmem);
            let res = SetClipboardData(CF_HDROP.0 as u32, windows::Win32::Foundation::HANDLE(hmem.0));
            let _ = CloseClipboard();
            if res.is_err() {
                let _ = GlobalFree(hmem);
                return false;
            }
            true
        }
    }
}

impl Drop for ShelfManager {
    fn drop(&mut self) {
        self.unregister();
    }
}

#[implement(IDropTarget)]
struct NotchDropTarget {
    shared: Arc<Mutex<ShelfSharedState>>,
    hwnd_raw: isize,
}

impl NotchDropTarget {
    fn wake_window(&self) {
        if self.hwnd_raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(self.hwnd_raw as *mut std::ffi::c_void),
                    WM_SHELF_WAKE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
    fn has_hdrop(pdataobj: Option<&IDataObject>) -> bool {
        let Some(obj) = pdataobj else { return false };
        let fmt = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        unsafe { obj.QueryGetData(&fmt) == S_OK }
    }

    fn extract_hdrop_paths(pdataobj: Option<&IDataObject>) -> Vec<String> {
        let Some(obj) = pdataobj else { return Vec::new() };
        let fmt = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        unsafe {
            let Ok(mut medium): windows::core::Result<STGMEDIUM> = obj.GetData(&fmt) else {
                return Vec::new();
            };
            let hglobal: HGLOBAL = medium.u.hGlobal;
            let hdrop = HDROP(hglobal.0);
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
            let mut out = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    let got = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if got > 0 {
                        out.push(String::from_utf16_lossy(&buf[..got as usize]));
                    }
                }
            }
            ReleaseStgMedium(&mut medium);
            out
        }
    }
}

impl IDropTarget_Impl for NotchDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let ok = NotchDropTarget::has_hdrop(pdataobj);
        if let Ok(mut st) = self.shared.lock() {
            st.drag_hovering = ok;
            st.changed = true;
        }
        self.wake_window();
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let hovering = self.shared.lock().map(|s| s.drag_hovering).unwrap_or(false);
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if hovering { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if let Ok(mut st) = self.shared.lock() {
            st.drag_hovering = false;
            st.changed = true;
        }
        self.wake_window();
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let paths = NotchDropTarget::extract_hdrop_paths(pdataobj);
        let ok = !paths.is_empty();
        if let Ok(mut st) = self.shared.lock() {
            st.drag_hovering = false;
            st.pending_drop_paths.extend(paths);
            st.changed = true;
        }
        self.wake_window();
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
        }
        if ok {
            Ok(())
        } else {
            Err(windows::core::Error::from(E_FAIL))
        }
    }
}

#[implement(IDropSource)]
struct NotchDropSource;

impl IDropSource_Impl for NotchDropSource_Impl {
    fn QueryContinueDrag(
        &self,
        fescapepressed: BOOL,
        grfkeystate: MODIFIERKEYS_FLAGS,
    ) -> HRESULT {
        if fescapepressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if (grfkeystate.0 & MK_LBUTTON.0) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}
