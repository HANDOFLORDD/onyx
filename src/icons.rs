use std::path::Path;
use std::sync::Arc;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName,
    SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO,
};

pub type IconBuffer = Arc<(u32, u32, Vec<u8>)>;

/// Extracts a crisp 48x48 (or fallback 32x32) premultiplied BGRA icon from an `.exe` or `.dll` path.
pub fn extract_exe_icon(path: &str, index: i32) -> Option<IconBuffer> {
    let trimmed = path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let expanded = expand_env_vars(trimmed);
    if !Path::new(&expanded).exists() {
        return None;
    }

    let wide: Vec<u16> = expanded.encode_utf16().chain(Some(0)).collect();

    unsafe {
        // 1. Prefer PrivateExtractIconsW at 48x48 for razor-sharp high-res app logos!
        if wide.len() <= 260 {
            let mut fixed = [0u16; 260];
            fixed[..wide.len()].copy_from_slice(&wide);
            let mut hicon = HICON::default();
            let mut icon_id: u32 = 0;
            let got = PrivateExtractIconsW(
                &fixed,
                index,
                48,
                48,
                Some(std::slice::from_mut(&mut hicon)),
                Some(&mut icon_id),
                0,
            );
            if got > 0 && !hicon.0.is_null() {
                let res = hicon_to_pbgra(hicon);
                let _ = DestroyIcon(hicon);
                if res.is_some() {
                    return res;
                }
            }
        }

        // 2. Fallback: ExtractIconExW (handles negative resource IDs cleanly!)
        let mut large = HICON::default();
        let cnt = ExtractIconExW(PCWSTR(wide.as_ptr()), index, Some(&mut large), None, 1);
        if cnt > 0 && !large.0.is_null() {
            let res = hicon_to_pbgra(large);
            let _ = DestroyIcon(large);
            if res.is_some() {
                return res;
            }
        }
    }

    // 3. Final fallback: SHGetFileInfoW
    extract_shell_file_icon(&expanded)
}

/// Parses WASAPI `IAudioSessionControl::GetIconPath()` strings like:
/// - `@%SystemRoot%\System32\AudioSrv.Dll,-203`
/// - `C:\Path\App.exe,-101`
/// - `C:\Path\App.exe,0`
pub fn extract_wasapi_icon_path(icon_path: &str) -> Option<IconBuffer> {
    let mut s = icon_path.trim().trim_matches('"');
    if s.is_empty() {
        return None;
    }
    if let Some(stripped) = s.strip_prefix('@') {
        s = stripped;
    }
    let (file_part, idx) = if let Some(comma) = s.rfind(',') {
        let idx_str = s[comma + 1..].trim();
        if let Ok(parsed) = idx_str.parse::<i32>() {
            (&s[..comma], parsed)
        } else {
            (s, 0)
        }
    } else {
        (s, 0)
    };
    extract_exe_icon(file_part, idx)
}

/// Extracts the authentic Windows Shell icon for any file or folder (PDF, PNG, ZIP, Folder, EXE, etc.).
pub fn extract_shell_file_icon(path: &str) -> Option<IconBuffer> {
    let trimmed = path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut shfi = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok != 0 && !shfi.hIcon.0.is_null() {
            let res = hicon_to_pbgra(shfi.hIcon);
            let _ = DestroyIcon(shfi.hIcon);
            return res;
        }
    }
    None
}

/// Converts a Win32 `HICON` into a clean top-down 32bpp premultiplied BGRA buffer for Direct2D.
/// Properly handles both 32-bit alpha icons AND legacy XOR+AND mask icons with zero GDI leaks!
unsafe fn hicon_to_pbgra(hicon: HICON) -> Option<IconBuffer> {
    let mut info = ICONINFO::default();
    if GetIconInfo(hicon, &mut info).is_err() {
        return None;
    }

    let result = (|| -> Option<IconBuffer> {
        let hbm_color: HBITMAP = info.hbmColor;
        let hbm_mask: HBITMAP = info.hbmMask;
        if hbm_color.0.is_null() {
            return None;
        }

        let mut bmp = BITMAP::default();
        let got = GetObjectW(
            hbm_color,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut _),
        );
        if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
            return None;
        }

        let w = bmp.bmWidth as u32;
        let h = bmp.bmHeight as u32;
        if w > 256 || h > 256 {
            return None;
        }

        let hdc = GetDC(None);
        if hdc.0.is_null() {
            return None;
        }

        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(
            hdc,
            hbm_color,
            0,
            h,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );
        if lines == 0 {
            let _ = ReleaseDC(None, hdc);
            return None;
        }

        // Check if any pixel carries real alpha; if all alpha bytes are 0, reconstruct alpha from hbmMask!
        let has_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
        if !has_alpha && !hbm_mask.0.is_null() {
            let mut mask_pixels = vec![0u8; (w * h * 4) as usize];
            let mut mask_bi = bi;
            let mlines = GetDIBits(
                hdc,
                hbm_mask,
                0,
                h,
                Some(mask_pixels.as_mut_ptr() as *mut _),
                &mut mask_bi,
                DIB_RGB_COLORS,
            );
            if mlines > 0 {
                for (px, mpx) in pixels
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(mask_pixels.as_chunks::<4>().0.iter())
                {
                    // In Win32 AND mask: 0x00 = opaque, 0xFF = transparent
                    px[3] = if mpx[0] == 0 { 255 } else { 0 };
                }
            } else {
                for px in pixels.as_chunks_mut::<4>().0 {
                    px[3] = 255;
                }
            }
        }

        let _ = ReleaseDC(None, hdc);

        // Verify the icon isn't 100% transparent/blank
        if !pixels.as_chunks::<4>().0.iter().any(|px| px[3] > 8) {
            return None;
        }

        // Premultiply RGB by Alpha for Direct2D `D2D1_ALPHA_MODE_PREMULTIPLIED`
        for px in pixels.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            if a == 0 {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            } else if a < 255 {
                px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
            }
        }

        Some(Arc::new((w, h, pixels)))
    })();

    if !info.hbmColor.0.is_null() {
        let _ = DeleteObject(info.hbmColor);
    }
    if !info.hbmMask.0.is_null() {
        let _ = DeleteObject(info.hbmMask);
    }

    result
}

/// Extracts a crisp 48×48 (or custom size) official Windows Shell icon/logo from an `IShellItem`
/// (handles Win32 `.exe`/`.lnk` AND MSIX/Store apps like Windows Terminal, Spotify, Calculator!).
pub fn extract_shell_item_icon(item: &IShellItem, size: i32) -> Option<IconBuffer> {
    unsafe {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let sz = SIZE { cx: size, cy: size };
        // Prefer pure transparent app icon; fall back to Store tile PNG if MSIX app has no .ico
        let hbm = factory
            .GetImage(sz, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT)
            .or_else(|_| factory.GetImage(sz, SIIGBF_RESIZETOFIT))
            .ok()?;
        let res = hbitmap_to_pbgra(hbm);
        let _ = DeleteObject(hbm);
        res
    }
}

/// Extracts a crisp 48×48 logo for any shell parsing path (`shell:AppsFolder\<AUMID>`, `.lnk`, `.exe`).
pub fn extract_shell_path_icon(parsing_name: &str, size: i32) -> Option<IconBuffer> {
    let trimmed = parsing_name.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();
        let res = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None)
            .ok()
            .and_then(|item| extract_shell_item_icon(&item, size));
        if need_uninit {
            CoUninitialize();
        }
        res
    }
}

/// Converts a Win32 `HBITMAP` (from `IShellItemImageFactory::GetImage`) into top-down premultiplied BGRA.
unsafe fn hbitmap_to_pbgra(hbm: HBITMAP) -> Option<IconBuffer> {
    if hbm.0.is_null() {
        return None;
    }
    let mut bmp = BITMAP::default();
    let got = GetObjectW(
        hbm,
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bmp as *mut _ as *mut _),
    );
    if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
        return None;
    }
    let w = bmp.bmWidth as u32;
    let h = bmp.bmHeight as u32;
    if w > 256 || h > 256 {
        return None;
    }
    let hdc = GetDC(None);
    if hdc.0.is_null() {
        return None;
    }
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let lines = GetDIBits(
        hdc,
        hbm,
        0,
        h,
        Some(pixels.as_mut_ptr() as *mut _),
        &mut bi,
        DIB_RGB_COLORS,
    );
    let _ = ReleaseDC(None, hdc);
    if lines == 0 {
        return None;
    }

    let has_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    if !has_alpha {
        for px in pixels.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
    }
    if !pixels.as_chunks::<4>().0.iter().any(|px| px[3] > 8) {
        return None;
    }

    // Check whether the bitmap is already premultiplied (Shell thumbnails sometimes have rgb <= a)
    // If any channel exceeds alpha, it is straight alpha and must be premultiplied for Direct2D.
    let is_straight = pixels
        .as_chunks::<4>().0.iter()
        .any(|px| px[3] < 255 && (px[0] > px[3] || px[1] > px[3] || px[2] > px[3]));
    if is_straight {
        for px in pixels.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            if a == 0 {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            } else if a < 255 {
                px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
            }
        }
    }

    Some(Arc::new((w, h, pixels)))
}

fn expand_env_vars(input: &str) -> String {
    let mut out = input.to_string();
    for var in [
        "SystemRoot",
        "WINDIR",
        "LOCALAPPDATA",
        "APPDATA",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "USERPROFILE",
    ] {
        let needle_low = format!("%{}%", var.to_ascii_lowercase());
        if out.to_ascii_lowercase().contains(&needle_low) {
            if let Ok(val) = std::env::var(var) {
                // Case-insensitive replace
                let mut rebuilt = String::with_capacity(out.len() + val.len());
                let low = out.to_ascii_lowercase();
                let mut pos = 0usize;
                while let Some(idx) = low[pos..].find(&needle_low) {
                    let abs = pos + idx;
                    rebuilt.push_str(&out[pos..abs]);
                    rebuilt.push_str(&val);
                    pos = abs + needle_low.len();
                }
                rebuilt.push_str(&out[pos..]);
                out = rebuilt;
            }
        }
    }
    out
}
