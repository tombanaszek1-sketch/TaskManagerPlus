//! Programs that start with Windows: Run keys and Startup folders. Turning one off writes the same
//! StartupApproved flag the Windows Task Manager uses, so nothing is deleted.

use super::ffi::{expand_env, from_wide, wide};
use std::ffi::c_void;

const HKCU: isize = 0x8000_0001u32 as i32 as isize;
const HKLM: isize = 0x8000_0002u32 as i32 as isize;
const KEY_READ: u32 = 0x2_0019;
const KEY_SET_VALUE: u32 = 0x2;
const KEY_WOW64_64KEY: u32 = 0x100;
const REG_BINARY: u32 = 3;
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(key: isize, sub: *const u16, options: u32, access: u32, out: *mut isize) -> i32;
    fn RegCreateKeyExW(
        key: isize,
        sub: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        access: u32,
        security: *const c_void,
        out: *mut isize,
        disposition: *mut u32,
    ) -> i32;
    fn RegEnumValueW(key: isize, index: u32, name: *mut u16, name_len: *mut u32, reserved: *mut u32, kind: *mut u32, data: *mut u8, data_len: *mut u32) -> i32;
    fn RegQueryValueExW(key: isize, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, kind: u32, data: *const u8, len: u32) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

struct Key(isize);

impl Drop for Key {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { RegCloseKey(self.0) };
        }
    }
}

fn open(hive: isize, path: &str, access: u32) -> Option<Key> {
    let mut k = 0;
    (unsafe { RegOpenKeyExW(hive, wide(path).as_ptr(), 0, access | KEY_WOW64_64KEY, &mut k) } == 0).then_some(Key(k))
}

fn values(key: &Key) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for i in 0.. {
        let mut name = [0u16; 512];
        let mut name_len = name.len() as u32;
        let mut data = vec![0u8; 8192];
        let mut data_len = data.len() as u32;
        let mut kind = 0;
        let rc = unsafe { RegEnumValueW(key.0, i, name.as_mut_ptr(), &mut name_len, std::ptr::null_mut(), &mut kind, data.as_mut_ptr(), &mut data_len) };
        if rc != 0 {
            break;
        }
        data.truncate(data_len as usize);
        out.push((String::from_utf16_lossy(&name[..name_len as usize]), data));
    }
    out
}

fn reg_text(data: &[u8]) -> String {
    let w: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    from_wide(&w)
}

/// StartupApproved data: first byte even means enabled (missing entry means enabled too).
fn approved(hive: isize, sub: &str, name: &str) -> bool {
    let Some(k) = open(hive, &format!("{APPROVED}{sub}"), KEY_READ) else { return true };
    let mut buf = [0u8; 16];
    let mut len = buf.len() as u32;
    let mut kind = 0;
    if unsafe { RegQueryValueExW(k.0, wide(name).as_ptr(), std::ptr::null_mut(), &mut kind, buf.as_mut_ptr(), &mut len) } != 0 || len == 0 {
        return true;
    }
    buf[0] & 1 == 0
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    UserRun,
    MachineRun,
    MachineRun32,
    UserFolder,
    CommonFolder,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::UserRun => "Registry, this user",
            Source::MachineRun => "Registry, all users",
            Source::MachineRun32 => "Registry, 32-bit",
            Source::UserFolder => "Startup folder",
            Source::CommonFolder => "Startup folder, all users",
        }
    }

    fn approval(self) -> (isize, &'static str) {
        match self {
            Source::UserRun => (HKCU, "Run"),
            Source::MachineRun => (HKLM, "Run"),
            Source::MachineRun32 => (HKLM, "Run32"),
            Source::UserFolder => (HKCU, "StartupFolder"),
            Source::CommonFolder => (HKLM, "StartupFolder"),
        }
    }

    pub fn needs_admin(self) -> bool {
        self.approval().0 == HKLM
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// Value name in the Run key, or the file name in the Startup folder.
    pub key: String,
    pub name: String,
    pub command: String,
    pub image: Option<String>,
    pub publisher: Option<String>,
    pub source: Source,
    pub enabled: bool,
}

pub fn list() -> Vec<Entry> {
    let mut out = Vec::new();
    let run = r"Software\Microsoft\Windows\CurrentVersion\Run";
    for (hive, path, source) in [
        (HKCU, run.to_string(), Source::UserRun),
        (HKLM, run.to_string(), Source::MachineRun),
        (HKLM, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run".to_string(), Source::MachineRun32),
    ] {
        let Some(k) = open(hive, &path, KEY_READ) else { continue };
        let (ahive, asub) = source.approval();
        for (name, data) in values(&k) {
            if name.is_empty() {
                continue;
            }
            let command = expand_env(&reg_text(&data));
            let image = super::process::image_from_command(&command);
            out.push(Entry { enabled: approved(ahive, asub, &name), key: name.clone(), name, command, image, publisher: None, source });
        }
    }
    let folders = [
        (std::env::var("APPDATA").ok().map(|d| format!(r"{d}\Microsoft\Windows\Start Menu\Programs\Startup")), Source::UserFolder),
        (std::env::var("ProgramData").ok().map(|d| format!(r"{d}\Microsoft\Windows\Start Menu\Programs\StartUp")), Source::CommonFolder),
    ];
    for (dir, source) in folders {
        let Some(dir) = dir else { continue };
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        let (ahive, asub) = source.approval();
        for f in read.flatten() {
            let file = f.file_name().to_string_lossy().to_string();
            if file.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path = f.path().to_string_lossy().to_string();
            let name = file.rsplit_once('.').map_or(file.as_str(), |(n, _)| n).to_string();
            out.push(Entry { enabled: approved(ahive, asub, &file), key: file, name, command: path.clone(), image: Some(path), publisher: None, source });
        }
    }
    for e in &mut out {
        if let Some(img) = &e.image {
            e.publisher = super::process::version_strings(img).1;
        }
    }
    out.sort_by(|a, b| b.enabled.cmp(&a.enabled).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

pub fn set_enabled(e: &Entry, enabled: bool) -> Result<(), String> {
    let (hive, sub) = e.source.approval();
    let mut k = 0;
    let rc = unsafe {
        RegCreateKeyExW(hive, wide(&format!("{APPROVED}{sub}")).as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE | KEY_WOW64_64KEY, std::ptr::null(), &mut k, std::ptr::null_mut())
    };
    if rc != 0 {
        return Err(if e.source.needs_admin() { "Needs administrator rights".into() } else { format!("Registry error {rc}") });
    }
    let key = Key(k);
    let mut data = [0u8; 12];
    data[0] = if enabled { 2 } else { 3 };
    if !enabled {
        let mut ft = 0u64;
        unsafe { super::ffi::GetSystemTimeAsFileTime(&mut ft) };
        data[4..].copy_from_slice(&ft.to_le_bytes());
    }
    let rc = unsafe { RegSetValueExW(key.0, wide(&e.key).as_ptr(), 0, REG_BINARY, data.as_ptr(), data.len() as u32) };
    if rc == 0 { Ok(()) } else { Err(format!("Registry error {rc}")) }
}
