//! Process list from one NtQuerySystemInformation call per tick, plus cached image facts and actions.

use super::ffi::*;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum: u16,
    buffer: *const u16,
}

/// SYSTEM_PROCESS_INFORMATION (x64 layout).
#[repr(C)]
struct SpiEntry {
    next: u32,
    threads: u32,
    private_working_set: i64,
    hard_faults: u32,
    threads_high: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    image_name: UnicodeString,
    base_priority: i32,
    pid: usize,
    parent_pid: usize,
    handles: u32,
    session: u32,
    key: usize,
    peak_virtual: usize,
    virtual_size: usize,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    quota_peak_paged: usize,
    quota_paged: usize,
    quota_peak_nonpaged: usize,
    quota_nonpaged: usize,
    pagefile: usize,
    peak_pagefile: usize,
    private_pages: usize,
    read_ops: i64,
    write_ops: i64,
    other_ops: i64,
    read_bytes: i64,
    write_bytes: i64,
    other_bytes: i64,
}

#[derive(Clone, Debug)]
pub struct RawProcess {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub create_time: i64,
    pub cpu_time: i64,
    pub threads: u32,
    pub handles: u32,
    pub private_bytes: u64,
    pub working_set: u64,
    pub io_bytes: i64,
    pub session: u32,
}

/// Snapshot of every process. Reuses its buffer between calls.
#[derive(Default)]
pub struct ProcessReader {
    buffer: Vec<u64>,
}

impl ProcessReader {
    pub fn read(&mut self) -> Vec<RawProcess> {
        const SYSTEM_PROCESS_INFORMATION: u32 = 5;
        const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004u32 as i32;
        if self.buffer.is_empty() {
            self.buffer.resize(256 * 1024, 0);
        }
        loop {
            let mut needed = 0u32;
            let bytes = (self.buffer.len() * 8) as u32;
            let status = unsafe { NtQuerySystemInformation(SYSTEM_PROCESS_INFORMATION, self.buffer.as_mut_ptr().cast(), bytes, &mut needed) };
            if status == STATUS_INFO_LENGTH_MISMATCH {
                self.buffer.resize((needed as usize + 64 * 1024) / 8, 0);
                continue;
            }
            if status < 0 {
                return Vec::new();
            }
            break;
        }

        let mut out = Vec::with_capacity(400);
        let base = self.buffer.as_ptr().cast::<u8>();
        let mut offset = 0usize;
        loop {
            let e = unsafe { &*base.add(offset).cast::<SpiEntry>() };
            let name = if e.image_name.buffer.is_null() {
                if e.pid == 0 { "System Idle Process".into() } else { String::new() }
            } else {
                let s = unsafe { std::slice::from_raw_parts(e.image_name.buffer, e.image_name.length as usize / 2) };
                String::from_utf16_lossy(s)
            };
            out.push(RawProcess {
                pid: e.pid as u32,
                parent: e.parent_pid as u32,
                name,
                create_time: e.create_time,
                cpu_time: e.user_time + e.kernel_time,
                threads: e.threads,
                handles: e.handles,
                private_bytes: e.private_working_set as u64,
                working_set: e.working_set as u64,
                io_bytes: e.read_bytes + e.write_bytes + e.other_bytes,
                session: e.session,
            });
            if e.next == 0 {
                break;
            }
            offset += e.next as usize;
        }
        out
    }
}

/// Facts about one executable, looked up once per process instance.
#[derive(Clone, Debug, Default)]
pub struct ImageFacts {
    pub path: Option<String>,
    pub description: Option<String>,
    pub company: Option<String>,
}

pub fn image_path(pid: u32) -> Option<String> {
    let h = Owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
    if h.valid() {
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        if unsafe { QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut len) } != 0 {
            return Some(String::from_utf16_lossy(&buf[..len as usize]));
        }
    }
    // Services and protected processes refuse OpenProcess without admin rights; the kernel still
    // tells anyone the image path through SystemProcessIdInformation.
    nt_image_path(pid).and_then(|nt| dos_path(&nt))
}

#[repr(C)]
struct ProcessIdInfo {
    pid: usize,
    name: UnicodeStringMut,
}

#[repr(C)]
struct UnicodeStringMut {
    length: u16,
    maximum: u16,
    buffer: *mut u16,
}

fn nt_image_path(pid: u32) -> Option<String> {
    const SYSTEM_PROCESS_ID_INFORMATION: u32 = 88;
    let mut buf = vec![0u16; 1024];
    let mut info = ProcessIdInfo { pid: pid as usize, name: UnicodeStringMut { length: 0, maximum: (buf.len() * 2) as u16, buffer: buf.as_mut_ptr() } };
    let status = unsafe {
        NtQuerySystemInformation(SYSTEM_PROCESS_ID_INFORMATION, (&mut info as *mut ProcessIdInfo).cast(), std::mem::size_of::<ProcessIdInfo>() as u32, std::ptr::null_mut())
    };
    (status >= 0 && info.name.length > 0).then(|| String::from_utf16_lossy(&buf[..info.name.length as usize / 2]))
}

/// "\Device\HarddiskVolume3\Windows\x.exe" -> "C:\Windows\x.exe"
fn dos_path(nt: &str) -> Option<String> {
    static MAP: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    let map = MAP.get_or_init(|| {
        let mut out = Vec::new();
        for letter in b'A'..=b'Z' {
            let drive = format!("{}:", letter as char);
            let mut target = [0u16; 512];
            if unsafe { QueryDosDeviceW(wide(&drive).as_ptr(), target.as_mut_ptr(), target.len() as u32) } > 0 {
                out.push((from_wide(&target), drive));
            }
        }
        out
    });
    map.iter().find_map(|(device, drive)| {
        let rest = nt.strip_prefix(device.as_str())?;
        rest.starts_with('\\').then(|| format!("{drive}{rest}"))
    })
}

/// FileDescription and CompanyName from the version resource.
pub fn version_strings(path: &str) -> (Option<String>, Option<String>) {
    let w = wide(path);
    let mut handle = 0;
    let size = unsafe { GetFileVersionInfoSizeW(w.as_ptr(), &mut handle) };
    if size == 0 {
        return (None, None);
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(w.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return (None, None);
    }
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    let translation = wide("\\VarFileInfo\\Translation");
    let mut langs: Vec<(u16, u16)> = Vec::new();
    if unsafe { VerQueryValueW(data.as_ptr().cast(), translation.as_ptr(), &mut ptr, &mut len) } != 0 && len >= 4 {
        let pairs = unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), len as usize / 2) };
        langs.extend(pairs.chunks(2).map(|c| (c[0], c[1])));
    }
    langs.extend([(0x0409, 0x04B0), (0x0409, 0x04E4), (0x0000, 0x04B0)]);

    let query = |key: &str| -> Option<String> {
        for (lang, cp) in &langs {
            let sub = wide(&format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\{key}"));
            let mut p: *mut c_void = std::ptr::null_mut();
            let mut n = 0u32;
            if unsafe { VerQueryValueW(data.as_ptr().cast(), sub.as_ptr(), &mut p, &mut n) } != 0 && n > 1 {
                let s = unsafe { std::slice::from_raw_parts(p.cast::<u16>(), n as usize) };
                let s = from_wide(s).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    };
    (query("FileDescription"), query("CompanyName"))
}

/// PIDs that own a visible top-level window with a title (what Windows calls an app).
pub fn window_pids() -> HashSet<u32> {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: isize) -> BOOL {
        unsafe {
            const GW_OWNER: u32 = 4;
            const GWL_EXSTYLE: i32 = -20;
            const WS_EX_TOOLWINDOW: isize = 0x80;
            if IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER) == 0
                && GetWindowTextLengthW(hwnd) > 0
                && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW == 0
            {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                (*(lparam as *mut HashSet<u32>)).insert(pid);
            }
        }
        1
    }
    let mut set = HashSet::new();
    unsafe { EnumWindows(cb, (&mut set as *mut HashSet<u32>) as isize) };
    set
}

pub fn kill(pid: u32) -> bool {
    let h = Owned(unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) });
    h.valid() && unsafe { TerminateProcess(h.0, 1) } != 0
}

pub fn set_priority(pid: u32, class: u32) -> bool {
    let h = Owned(unsafe { OpenProcess(PROCESS_SET_INFORMATION, 0, pid) });
    h.valid() && unsafe { SetPriorityClass(h.0, class) } != 0
}

pub fn priority(pid: u32) -> Option<u32> {
    let h = Owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
    if !h.valid() {
        return None;
    }
    let c = unsafe { GetPriorityClass(h.0) };
    (c != 0).then_some(c)
}

pub fn open_location(path: &str) {
    let params = wide(&format!("/select,\"{path}\""));
    let exe = wide("explorer.exe");
    unsafe { ShellExecuteW(0, std::ptr::null(), exe.as_ptr(), params.as_ptr(), std::ptr::null(), 1) };
}

/// 32x32 RGBA pixels of the shell icon for an executable.
pub fn icon_rgba(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    let w = wide(path);
    let mut info: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let r = unsafe { SHGetFileInfoW(w.as_ptr(), 0, &mut info, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON) };
    if r == 0 || info.hIcon == 0 {
        return None;
    }
    let result = unsafe { hicon_to_rgba(info.hIcon) };
    unsafe { DestroyIcon(info.hIcon) };
    result
}

unsafe fn hicon_to_rgba(icon: isize) -> Option<(usize, usize, Vec<u8>)> {
    unsafe {
        let mut ii: ICONINFO = std::mem::zeroed();
        if GetIconInfo(icon, &mut ii) == 0 {
            return None;
        }
        let cleanup = |ii: &ICONINFO| {
            if ii.hbmColor != 0 {
                DeleteObject(ii.hbmColor);
            }
            if ii.hbmMask != 0 {
                DeleteObject(ii.hbmMask);
            }
        };
        if ii.hbmColor == 0 {
            cleanup(&ii);
            return None;
        }
        let mut bm: BITMAP = std::mem::zeroed();
        GetObjectW(ii.hbmColor, std::mem::size_of::<BITMAP>() as i32, (&mut bm as *mut BITMAP).cast());
        let (w, h) = (bm.bmWidth.max(1) as usize, bm.bmHeight.max(1) as usize);
        let mut header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bgra = vec![0u8; w * h * 4];
        let dc = GetDC(0);
        let lines = GetDIBits(dc, ii.hbmColor, 0, h as u32, bgra.as_mut_ptr().cast(), &mut header, 0);
        ReleaseDC(0, dc);
        cleanup(&ii);
        if lines == 0 {
            return None;
        }
        let has_alpha = bgra.chunks(4).any(|p| p[3] != 0);
        for p in bgra.chunks_mut(4) {
            p.swap(0, 2);
            if !has_alpha {
                // Old icons without alpha: treat black-free pixels as opaque.
                p[3] = 255;
            }
        }
        Some((w, h, bgra))
    }
}

/// Executable path from a command line: quoted path, or everything up to ".exe", with %VARS% expanded.
/// Kernel paths like "\SystemRoot\..." and "\??\C:\..." are mapped to normal ones.
pub fn image_from_command(cmd: &str) -> Option<String> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return None;
    }
    let raw = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next()?.to_string()
    } else {
        let lower = cmd.to_lowercase();
        match lower.find(".exe") {
            Some(i) => cmd[..i + 4].to_string(),
            None => cmd.split_whitespace().next()?.to_string(),
        }
    };
    let mut path = expand_env(&raw);
    if let Some(rest) = path.strip_prefix(r"\??\") {
        path = rest.to_string();
    }
    if starts_with_ci(&path, r"\SystemRoot\") {
        path = format!("{}{}", windows_dir(), &path[12..]);
    }
    if !path.contains('\\') {
        // Bare names like "svchost.exe" live in System32.
        path = format!(r"{}System32\{path}", windows_dir());
    }
    Some(path)
}

// ---- grouping -----------------------------------------------------------------------------------

const HOST_IMAGES: [&str; 4] = ["conhost.exe", "msedgewebview2.exe", "crashpad_handler.exe", "cefsharp.browsersubprocess.exe"];
const KERNEL: [&str; 5] = ["system", "registry", "memory compression", "secure system", "system idle process"];
const CRITICAL: [&str; 12] = [
    "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "svchost.exe", "dwm.exe",
    "fontdrvhost.exe", "sihost.exe", "msmpeng.exe",
];

fn windows_dir() -> &'static str {
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let w = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        format!("{}\\", w.trim_end_matches('\\')).to_lowercase()
    })
}

pub fn starts_with_ci(path: &str, prefix: &str) -> bool {
    path.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

pub fn is_critical(pid: u32, name: &str, path: Option<&str>) -> bool {
    let lower = name.to_lowercase();
    if pid == 0 || pid == 4 || KERNEL.contains(&lower.as_str()) {
        return true;
    }
    CRITICAL.contains(&lower.as_str())
        && path.is_none_or(|p| starts_with_ci(p, windows_dir()) || COMPONENT_ROOTS.iter().any(|r| starts_with_ci(p, r)))
}

/// Windows components that live outside the Windows folder.
const COMPONENT_ROOTS: [&str; 3] =
    [r"C:\ProgramData\Microsoft\Windows Defender\", r"C:\Program Files\Windows Defender\", r"C:\Program Files\Common Files\microsoft shared\"];

/// True for processes that belong to Windows itself.
pub fn is_windows(pid: u32, name: &str, path: Option<&str>) -> bool {
    is_critical(pid, name, path) || path.is_some_and(|p| starts_with_ci(p, windows_dir()) || COMPONENT_ROOTS.iter().any(|r| starts_with_ci(p, r)))
}

pub struct Node<'a> {
    pub pid: u32,
    pub parent: u32,
    pub create_time: i64,
    pub name: &'a str,
    pub path: Option<&'a str>,
    pub windows: bool,
}

fn install_root(path: &str) -> Option<String> {
    let dir = &path[..path.rfind('\\')?];
    let parts: Vec<&str> = dir.split('\\').collect();
    if let Some(i) = parts.iter().position(|p| p.to_lowercase().starts_with("program files"))
        && parts.len() > i + 2
    {
        return Some(parts[..i + 3].join("\\") + "\\");
    }
    Some(format!("{dir}\\"))
}

fn dir_of(path: &str) -> &str {
    path.rfind('\\').map_or(path, |i| &path[..i])
}

fn belongs(child: &Node, parent: &Node) -> bool {
    let child_host = HOST_IMAGES.iter().any(|h| h.eq_ignore_ascii_case(child.name));
    if child_host && !child.name.eq_ignore_ascii_case(parent.name) {
        return true;
    }
    if child.windows != parent.windows {
        return false;
    }
    if child.name.eq_ignore_ascii_case(parent.name) {
        return !child.windows || child.path.map(str::to_lowercase) == parent.path.map(str::to_lowercase);
    }
    if parent.windows {
        return false;
    }
    let (Some(pp), Some(cp)) = (parent.path, child.path) else { return false };
    if starts_with_ci(pp, windows_dir()) {
        return dir_of(cp).eq_ignore_ascii_case(dir_of(pp));
    }
    install_root(pp).is_some_and(|root| starts_with_ci(cp, &root))
}

/// Maps every pid to the pid of the app it belongs to (a launcher and its helpers share one root).
pub fn group_roots(nodes: &[Node]) -> HashMap<u32, u32> {
    let by_pid: HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, n)| (n.pid, i)).collect();
    let mut roots = HashMap::with_capacity(nodes.len());
    for node in nodes {
        let mut current = node;
        for _ in 0..64 {
            let Some(&pi) = by_pid.get(&current.parent) else { break };
            let parent = &nodes[pi];
            if parent.pid == current.pid || parent.create_time > current.create_time || !belongs(current, parent) {
                break;
            }
            current = parent;
        }
        roots.insert(node.pid, current.pid);
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_join_their_app() {
        let nodes = [
            Node { pid: 10, parent: 1, create_time: 1, name: "chrome.exe", path: Some("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"), windows: false },
            Node { pid: 11, parent: 10, create_time: 2, name: "chrome.exe", path: Some("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"), windows: false },
            Node { pid: 12, parent: 10, create_time: 3, name: "conhost.exe", path: Some("C:\\Windows\\System32\\conhost.exe"), windows: true },
            Node { pid: 13, parent: 10, create_time: 0, name: "old.exe", path: Some("C:\\Program Files\\Google\\Chrome\\old.exe"), windows: false },
        ];
        let roots = group_roots(&nodes);
        assert_eq!(roots[&11], 10);
        assert_eq!(roots[&12], 10);
        assert_eq!(roots[&13], 13, "a process older than its parent pid is a reused pid, not a child");
    }

    #[test]
    fn images_from_command_lines() {
        assert_eq!(image_from_command(r#""C:\Program Files\App\app.exe" --tray"#).as_deref(), Some(r"C:\Program Files\App\app.exe"));
        assert_eq!(image_from_command(r"C:\Tools\x.exe -a -b").as_deref(), Some(r"C:\Tools\x.exe"));
        assert!(image_from_command(r"%SystemRoot%\system32\svchost.exe -k netsvcs").unwrap().to_lowercase().ends_with(r"\system32\svchost.exe"));
        assert!(image_from_command(r"\SystemRoot\System32\drivers\x.exe").unwrap().to_lowercase().contains(r"windows\system32"));
    }
}
