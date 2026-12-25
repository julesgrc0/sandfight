use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use object::read::ReadCache;
use object::{Object, ObjectSection};

use super::binaries::TestBinary;

const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const FOLDER_DIGITS: usize = 13;

pub fn sessions(binary: &TestBinary) -> Vec<PathBuf> {
    current_sessions(binary).unwrap_or_default()
}

fn current_sessions(binary: &TestBinary) -> Option<Vec<PathBuf>> {
    let incremental = binary
        .executable
        .ancestors()
        .skip(1)
        .map(|folder| folder.join("incremental"))
        .find(|folder| folder.is_dir())?;
    let built = modified(&binary.executable)?;
    let invoked = modified(
        &binary
            .executable
            .parent()?
            .parent()?
            .join("fingerprint/invoked.timestamp"),
    )?;
    let mut found = Vec::new();
    let mut newest = None;
    for id in crate_ids(binary)? {
        let folder = incremental.join(format!("{}-{id}", binary.crate_name));
        if !folder.is_dir() {
            continue;
        }
        let (finished, session) = latest_session(&folder)?;
        if finished > built {
            return None;
        }
        newest = newest.max(Some(finished));
        found.push(session);
    }
    (newest? >= invoked).then_some(found)
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

fn latest_session(folder: &Path) -> Option<(SystemTime, PathBuf)> {
    fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir() && !path.to_string_lossy().ends_with("-working"))
        .filter_map(|path| Some((modified(&path)?, path)))
        .max()
}

fn crate_ids(binary: &TestBinary) -> Option<BTreeSet<String>> {
    let cache = ReadCache::new(File::open(&binary.executable).ok()?);
    let file = object::File::parse(&cache).ok()?;
    let tail = format!("_{}{}", binary.crate_name.len(), binary.crate_name);
    let names = file.section_by_name(".strtab")?.data().ok()?;
    let mut found = BTreeSet::new();
    for name in names.split(|&byte| byte == 0) {
        let Ok(mut rest) = std::str::from_utf8(name) else {
            continue;
        };
        while let Some(at) = rest.find(&tail) {
            let head = &rest[..at];
            if let Some(start) = head.rfind("Cs") {
                found.extend(folder_id(&head[start + 2..]));
            }
            rest = &rest[at + tail.len()..];
        }
    }
    Some(found)
}

fn folder_id(symbol_id: &str) -> Option<String> {
    let mut value = 0u64;
    for byte in symbol_id.bytes() {
        let digit = DIGITS.iter().position(|&other| other == byte)?;
        value = value.wrapping_mul(62).wrapping_add(digit as u64);
    }
    value = value.wrapping_add(2);
    let mut text = Vec::new();
    while value > 0 {
        text.push(DIGITS[(value % 36) as usize]);
        value /= 36;
    }
    text.resize(text.len().max(FOLDER_DIGITS), b'0');
    text.reverse();
    String::from_utf8(text).ok()
}
