use std::env;
use std::fs;
use std::path::PathBuf;

/// Pure-Rust zero-dependency Win32 `.res` icon compiler.
/// Converts `assets/rustynotch.ico` directly into a standard Win32 PE resource file
/// (`RT_ICON` + `RT_GROUP_ICON`) and links it into the Windows executable with zero
/// external crates and zero `rc.exe` dependency.
fn main() {
    println!("cargo:rerun-if-changed=assets/rustynotch.ico");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return;
    }

    let ico_path = PathBuf::from("assets/rustynotch.ico");
    let Ok(ico) = fs::read(&ico_path) else {
        return;
    };
    let Some(res_bytes) = build_icon_res(&ico) else {
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_else(|_| ".".to_string()));
    let res_path = out_dir.join("rustynotch_icon.res");
    if fs::write(&res_path, res_bytes).is_ok() {
        println!("cargo:rustc-link-arg={}", res_path.display());
    }
}

fn push_res_entry(out: &mut Vec<u8>, res_type: u16, res_id: u16, data: &[u8]) {
    // 32-byte numeric-ID Win32 resource header
    out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // DataSize
    out.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    out.extend_from_slice(&0xFFFFu16.to_le_bytes()); // Type ordinal marker
    out.extend_from_slice(&res_type.to_le_bytes()); // Type ID
    out.extend_from_slice(&0xFFFFu16.to_le_bytes()); // Name ordinal marker
    out.extend_from_slice(&res_id.to_le_bytes()); // Name ID
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&0x1030u16.to_le_bytes()); // MemoryFlags (MOVEABLE | PURE | DISCARDABLE)
    out.extend_from_slice(&0x0409u16.to_le_bytes()); // LanguageId (en-US)
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    while (out.len() & 3) != 0 {
        out.push(0);
    }
}

fn build_icon_res(ico: &[u8]) -> Option<Vec<u8>> {
    if ico.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || ico_type != 1 || count == 0 || ico.len() < 6 + count * 16 {
        return None;
    }

    let mut out = Vec::with_capacity(ico.len() + 512);
    // Standard 32-byte empty RES signature header
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);

    // Build RT_GROUP_ICON payload (6-byte header + count * 14-byte entries)
    let mut group = Vec::with_capacity(6 + count * 14);
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(count as u16).to_le_bytes());

    let mut slices: Vec<(u16, &[u8])> = Vec::with_capacity(count);
    for i in 0..count {
        let base = 6 + i * 16;
        let bytes_in_res = u32::from_le_bytes([
            ico[base + 8],
            ico[base + 9],
            ico[base + 10],
            ico[base + 11],
        ]) as usize;
        let img_offset = u32::from_le_bytes([
            ico[base + 12],
            ico[base + 13],
            ico[base + 14],
            ico[base + 15],
        ]) as usize;
        let img_end = img_offset.checked_add(bytes_in_res)?;
        if img_end > ico.len() {
            return None;
        }
        let icon_id = (i + 1) as u16;
        group.extend_from_slice(&ico[base..base + 12]);
        group.extend_from_slice(&icon_id.to_le_bytes());
        slices.push((icon_id, &ico[img_offset..img_end]));
    }

    // Emit RT_ICON (3) entries first, then RT_GROUP_ICON (14) ID 1 (the primary EXE icon)
    for (icon_id, payload) in slices {
        push_res_entry(&mut out, 3, icon_id, payload);
    }
    push_res_entry(&mut out, 14, 1, &group);
    Some(out)
}
