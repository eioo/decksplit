//! Read-only Controlify metadata detection for base Prism instances.
//!
//! Detection reads top-level, enabled mod JARs and checks the exact `controlify` mod ID in
//! Fabric/Quilt JSON metadata or Forge/NeoForge TOML metadata (both `[[mods]]` tables and modern
//! inline `mods = [{...}]` arrays). Filenames alone are never trusted.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const MAX_METADATA_BYTES: usize = 1024 * 1024;
const MAX_CENTRAL_DIRECTORY_BYTES: usize = 8 * 1024 * 1024;
const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;

/// Return `Some(true)` when an enabled top-level mod JAR has the Controlify mod ID, `Some(false)`
/// when a readable `minecraft/mods` directory has no such JAR, and `None` when the mods directory
/// is absent or unreadable (catalog keeps the status unknown rather than guessing).
pub(crate) fn detect_controlify(instance: &Path) -> Option<bool> {
    let mods = instance.join("minecraft").join("mods");
    let meta = match std::fs::symlink_metadata(&mods) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => return None,
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Some(false);
    }
    let entries = std::fs::read_dir(&mods).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        let name = entry.file_name();
        if !name
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(".jar")
        {
            continue;
        }
        if jar_has_controlify(&path).unwrap_or(false) {
            return Some(true);
        }
    }
    Some(false)
}

fn le_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn le_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

struct ArchiveEntry {
    name: String,
    method: u16,
    flags: u16,
    compressed_size: u64,
    uncompressed_size: u64,
    local_offset: u64,
}

fn jar_has_controlify(path: &Path) -> Option<bool> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len < 22 {
        return None;
    }
    let tail_len = len.min(22 + u16::MAX as u64 + 1) as usize;
    file.seek(SeekFrom::Start(len - tail_len as u64)).ok()?;
    let mut tail = vec![0u8; tail_len];
    file.read_exact(&mut tail).ok()?;
    let eocd_pos = tail
        .windows(4)
        .rposition(|window| le_u32(window, 0) == Some(EOCD_SIGNATURE))?;
    let entries = le_u16(&tail, eocd_pos + 10)? as usize;
    let cd_size = le_u32(&tail, eocd_pos + 12)? as u64;
    let cd_offset = le_u32(&tail, eocd_pos + 16)? as u64;
    if entries == 0xffff || cd_size == u32::MAX as u64 || cd_offset == u32::MAX as u64 {
        return None;
    }
    if cd_size as usize > MAX_CENTRAL_DIRECTORY_BYTES || cd_offset + cd_size > len {
        return None;
    }
    file.seek(SeekFrom::Start(cd_offset)).ok()?;
    let mut central = vec![0u8; cd_size as usize];
    file.read_exact(&mut central).ok()?;

    let mut position = 0usize;
    for _ in 0..entries {
        if le_u32(&central, position)? != CENTRAL_SIGNATURE {
            return None;
        }
        let flags = le_u16(&central, position + 8)?;
        let method = le_u16(&central, position + 10)?;
        let compressed_size = le_u32(&central, position + 20)? as u64;
        let uncompressed_size = le_u32(&central, position + 24)? as u64;
        let name_len = le_u16(&central, position + 28)? as usize;
        let extra_len = le_u16(&central, position + 30)? as usize;
        let comment_len = le_u16(&central, position + 32)? as usize;
        let local_offset = le_u32(&central, position + 42)? as u64;
        let name_start = position + 46;
        let name_end = name_start.checked_add(name_len)?;
        let name = String::from_utf8_lossy(central.get(name_start..name_end)?).into_owned();
        position = name_end.checked_add(extra_len)?.checked_add(comment_len)?;
        if !is_controlify_metadata_name(&name) {
            continue;
        }
        let entry = ArchiveEntry {
            name,
            method,
            flags,
            compressed_size,
            uncompressed_size,
            local_offset,
        };
        if let Some(raw) = read_metadata(&mut file, len, &entry)
            && metadata_declares_controlify(&entry.name, &raw)
        {
            return Some(true);
        }
    }
    Some(false)
}

fn is_controlify_metadata_name(name: &str) -> bool {
    matches!(
        name,
        "fabric.mod.json" | "quilt.mod.json" | "META-INF/neoforge.mods.toml" | "META-INF/mods.toml"
    )
}

fn read_metadata(file: &mut File, file_len: u64, entry: &ArchiveEntry) -> Option<String> {
    if entry.flags & 1 != 0
        || entry.uncompressed_size > MAX_METADATA_BYTES as u64
        || entry.compressed_size > MAX_CENTRAL_DIRECTORY_BYTES as u64
    {
        return None;
    }
    let local_end = entry.local_offset.checked_add(30)?;
    if local_end > file_len {
        return None;
    }
    file.seek(SeekFrom::Start(entry.local_offset)).ok()?;
    let mut local = [0u8; 30];
    file.read_exact(&mut local).ok()?;
    if le_u32(&local, 0)? != LOCAL_SIGNATURE {
        return None;
    }
    let name_len = le_u16(&local, 26)? as u64;
    let extra_len = le_u16(&local, 28)? as u64;
    let data_offset = local_end.checked_add(name_len)?.checked_add(extra_len)?;
    let data_end = data_offset.checked_add(entry.compressed_size)?;
    if data_end > file_len {
        return None;
    }
    file.seek(SeekFrom::Start(data_offset)).ok()?;
    let mut compressed = vec![0u8; entry.compressed_size as usize];
    file.read_exact(&mut compressed).ok()?;
    let mut out = Vec::new();
    match entry.method {
        0 => out = compressed,
        8 => {
            let decoder = flate2::read::DeflateDecoder::new(compressed.as_slice());
            decoder
                .take(MAX_METADATA_BYTES as u64 + 1)
                .read_to_end(&mut out)
                .ok()?;
        }
        _ => return None,
    }
    if out.len() > MAX_METADATA_BYTES {
        return None;
    }
    let text = String::from_utf8_lossy(&out);
    Some(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

fn metadata_declares_controlify(name: &str, raw: &str) -> bool {
    match name {
        "fabric.mod.json" => serde_json::from_str::<serde_json::Value>(raw)
            .ok()
            .is_some_and(|doc| doc.get("id").and_then(|id| id.as_str()) == Some("controlify")),
        "quilt.mod.json" => serde_json::from_str::<serde_json::Value>(raw)
            .ok()
            .is_some_and(|doc| {
                let loader = doc.get("quilt_loader").unwrap_or(&doc);
                loader.get("id").and_then(|id| id.as_str()) == Some("controlify")
            }),
        "META-INF/neoforge.mods.toml" | "META-INF/mods.toml" => toml_declares_controlify(raw),
        _ => false,
    }
}

fn toml_declares_controlify(raw: &str) -> bool {
    if table_mods_has_controlify(raw) {
        return true;
    }
    let mut rest = raw;
    while let Some(index) = rest.find("mods") {
        let before_ok = rest[..index]
            .chars()
            .next_back()
            .is_none_or(|ch| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'));
        let after = &rest[index + 4..];
        if before_ok {
            let trimmed = after.trim_start();
            if let Some(after_eq) = trimmed.strip_prefix('=') {
                let value = after_eq.trim_start();
                if let Some(array) = value.strip_prefix('[')
                    && inline_mods_array_has_controlify(array)
                {
                    return true;
                }
            }
        }
        rest = after;
    }
    false
}

fn strip_line_comment(line: &str) -> &str {
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if let Some(q) = quote {
            if q == '"' && ch == '\\' && !escaped {
                escaped = true;
                continue;
            }
            if ch == q && !escaped {
                quote = None;
            }
            escaped = false;
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
        } else if ch == '#' {
            return &line[..index];
        }
    }
    line
}

fn table_mods_has_controlify(raw: &str) -> bool {
    let mut in_mods_table = false;
    for line in raw.lines() {
        let line = strip_line_comment(line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            let compact: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
            in_mods_table = compact == "[[mods]]";
            continue;
        }
        if in_mods_table
            && let Some(value) = line.strip_prefix("modId")
            && let Some(value) = value.trim_start().strip_prefix('=')
            && is_controlify_toml_value(value.trim())
        {
            return true;
        }
    }
    false
}

fn is_controlify_toml_value(value: &str) -> bool {
    for quote in ['\'', '"'] {
        if let Some(rest) = value.strip_prefix(quote)
            && let Some(end) = rest.find(quote)
            && &rest[..end] == "controlify"
        {
            return true;
        }
    }
    false
}

/// Scan the remainder of an inline `mods = [...]` array and match `modId = 'controlify'` only on
/// top-level object entries of the mods list, not inside nested dependency arrays.
fn inline_mods_array_has_controlify(rest: &str) -> bool {
    let mut chars = rest.chars().peekable();
    let mut bracket_depth = 1usize;
    let mut brace_depth = 0usize;
    let mut quote: Option<char> = None;
    let mut token = String::new();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            token.push(ch);
            continue;
        }
        match ch {
            '\'' | '"' => {
                if bracket_depth == 1 && brace_depth == 1 && pending_mod_id_assignment(&token) {
                    let mut value = String::new();
                    for next in chars.by_ref() {
                        if next == ch {
                            break;
                        }
                        value.push(next);
                    }
                    if value == "controlify" {
                        return true;
                    }
                    token.clear();
                } else {
                    quote = Some(ch);
                    token.push(ch);
                }
            }
            '[' => {
                bracket_depth += 1;
                token.push(ch);
            }
            ']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                if bracket_depth == 0 {
                    return false;
                }
                token.push(ch);
            }
            '{' => {
                brace_depth += 1;
                token.clear();
            }
            '}' => {
                brace_depth = brace_depth.saturating_sub(1);
                token.clear();
            }
            ',' if bracket_depth == 1 && brace_depth == 1 => token.clear(),
            _ => {
                if bracket_depth == 1 && brace_depth == 1 {
                    token.push(ch);
                }
            }
        }
    }
    false
}

fn pending_mod_id_assignment(token: &str) -> bool {
    let trimmed = token.trim();
    let Some((key, value)) = trimmed.rsplit_once('=') else {
        return false;
    };
    key.trim() == "modId" && value.trim().is_empty()
}
