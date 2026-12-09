//! Windows services through the Service Control Manager.

use super::ffi::wide;
use std::ffi::c_void;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct StatusProcess {
    kind: u32,
    state: u32,
    accepted: u32,
    exit: u32,
    specific_exit: u32,
    checkpoint: u32,
    wait_hint: u32,
    pid: u32,
    flags: u32,
}

#[repr(C)]
struct EnumEntry {
    name: *const u16,
    display: *const u16,
    status: StatusProcess,
}

#[repr(C)]
struct Config {
    kind: u32,
    start: u32,
    error: u32,
    binary: *const u16,
    group: *const u16,
    tag: u32,
    dependencies: *const u16,
    account: *const u16,
    display: *const u16,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenSCManagerW(machine: *const u16, db: *const u16, access: u32) -> isize;
    fn EnumServicesStatusExW(
        scm: isize,
        level: u32,
        kind: u32,
        state: u32,
        buf: *mut u8,
        size: u32,
        needed: *mut u32,
        returned: *mut u32,
        resume: *mut u32,
        group: *const u16,
    ) -> i32;
    fn OpenServiceW(scm: isize, name: *const u16, access: u32) -> isize;
    fn QueryServiceConfigW(h: isize, buf: *mut u8, size: u32, needed: *mut u32) -> i32;
    fn QueryServiceConfig2W(h: isize, level: u32, buf: *mut u8, size: u32, needed: *mut u32) -> i32;
    fn StartServiceW(h: isize, argc: u32, argv: *const *const u16) -> i32;
    fn ControlService(h: isize, control: u32, status: *mut [u32; 7]) -> i32;
    fn ChangeServiceConfigW(
        h: isize,
        kind: u32,
        start: u32,
        error: u32,
        binary: *const u16,
        group: *const u16,
        tag: *mut u32,
        deps: *const u16,
        account: *const u16,
        password: *const u16,
        display: *const u16,
    ) -> i32;
    fn ChangeServiceConfig2W(h: isize, level: u32, info: *const c_void) -> i32;
    fn QueryServiceStatusEx(h: isize, level: u32, buf: *mut StatusProcess, size: u32, needed: *mut u32) -> i32;
    fn CloseServiceHandle(h: isize) -> i32;
}

struct Handle(isize);

impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { CloseServiceHandle(self.0) };
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartMode {
    Automatic,
    Delayed,
    Manual,
    Disabled,
    Other,
}

impl StartMode {
    pub fn label(self) -> &'static str {
        match self {
            StartMode::Automatic => "Automatic",
            StartMode::Delayed => "Automatic, delayed",
            StartMode::Manual => "Manual",
            StartMode::Disabled => "Disabled",
            StartMode::Other => "System",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Service {
    pub name: String,
    pub display: String,
    pub description: String,
    pub running: bool,
    pub state: &'static str,
    pub start: StartMode,
    pub pid: u32,
    pub image: Option<String>,
    pub account: String,
    pub can_stop: bool,
}

unsafe fn text(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    unsafe {
        while *p.add(n) != 0 && n < 4096 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

fn state_label(s: u32) -> &'static str {
    match s {
        1 => "Stopped",
        2 => "Starting",
        3 => "Stopping",
        4 => "Running",
        5 => "Resuming",
        6 => "Pausing",
        7 => "Paused",
        _ => "Unknown",
    }
}

fn scm(access: u32) -> Handle {
    Handle(unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), access) })
}

/// Every Win32 service with its start mode, account and image path.
pub fn list() -> Vec<Service> {
    const SC_MANAGER_CONNECT: u32 = 1;
    const SC_MANAGER_ENUMERATE: u32 = 4;
    const SERVICE_WIN32: u32 = 0x30;
    const SERVICE_STATE_ALL: u32 = 3;
    const SERVICE_QUERY_CONFIG: u32 = 1;
    let m = scm(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE);
    if m.0 == 0 {
        return Vec::new();
    }
    // The API caps one call at 256 KB; the resume handle continues where the last call stopped.
    const ERROR_MORE_DATA: u32 = 234;
    let mut buf = vec![0u8; 256 * 1024];
    let mut raw: Vec<(String, String, StatusProcess)> = Vec::new();
    let mut resume = 0u32;
    loop {
        let (mut needed, mut count) = (0u32, 0u32);
        let ok = unsafe {
            EnumServicesStatusExW(m.0, 0, SERVICE_WIN32, SERVICE_STATE_ALL, buf.as_mut_ptr(), buf.len() as u32, &mut needed, &mut count, &mut resume, std::ptr::null())
        } != 0;
        let more = !ok && unsafe { super::ffi::GetLastError() } == ERROR_MORE_DATA;
        let entries = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<EnumEntry>(), count as usize) };
        raw.extend(entries.iter().map(|e| unsafe { (text(e.name), text(e.display), e.status) }));
        if !more || count == 0 {
            break;
        }
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut cfg = vec![0u8; 8192];
    for (name, display, status) in raw {
        let (mut start, mut image, mut account, mut description) = (StartMode::Other, None, String::new(), String::new());
        let h = Handle(unsafe { OpenServiceW(m.0, wide(&name).as_ptr(), SERVICE_QUERY_CONFIG) });
        if h.0 != 0 {
            let mut n = 0u32;
            if unsafe { QueryServiceConfigW(h.0, cfg.as_mut_ptr(), cfg.len() as u32, &mut n) } != 0 {
                let c = unsafe { &*cfg.as_ptr().cast::<Config>() };
                start = match c.start {
                    2 => StartMode::Automatic,
                    3 => StartMode::Manual,
                    4 => StartMode::Disabled,
                    _ => StartMode::Other,
                };
                image = super::process::image_from_command(&unsafe { text(c.binary) });
                account = unsafe { text(c.account) };
            }
            if start == StartMode::Automatic && unsafe { QueryServiceConfig2W(h.0, 3, cfg.as_mut_ptr(), cfg.len() as u32, &mut n) } != 0 {
                let delayed = i32::from_le_bytes(cfg[..4].try_into().unwrap());
                if delayed != 0 {
                    start = StartMode::Delayed;
                }
            }
            if unsafe { QueryServiceConfig2W(h.0, 1, cfg.as_mut_ptr(), cfg.len() as u32, &mut n) } != 0 {
                let p = usize::from_le_bytes(cfg[..8].try_into().unwrap()) as *const u16;
                description = unsafe { text(p) };
            }
        }
        out.push(Service {
            name,
            display,
            description,
            running: status.state == 4,
            state: state_label(status.state),
            start,
            pid: status.pid,
            image,
            account,
            can_stop: status.accepted & 1 != 0,
        });
    }
    out.sort_by(|a, b| a.display.to_lowercase().cmp(&b.display.to_lowercase()));
    out
}

fn open(name: &str, access: u32) -> Result<Handle, String> {
    let m = scm(1);
    let h = Handle(unsafe { OpenServiceW(m.0, wide(name).as_ptr(), access) });
    if h.0 == 0 {
        return Err("Access denied. Run Task Manager+ as administrator.".into());
    }
    Ok(h)
}

fn wait_for(h: &Handle, target: u32) -> Result<(), String> {
    for _ in 0..100 {
        let mut s = StatusProcess::default();
        let mut n = 0;
        if unsafe { QueryServiceStatusEx(h.0, 0, &mut s, std::mem::size_of::<StatusProcess>() as u32, &mut n) } == 0 {
            break;
        }
        if s.state == target {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err("The service did not respond in time".into())
}

/// Starts or stops a service and waits up to 20 s for the new state. Blocking.
pub fn set_running(name: &str, run: bool) -> Result<(), String> {
    const SERVICE_START: u32 = 0x10;
    const SERVICE_STOP: u32 = 0x20;
    const SERVICE_QUERY_STATUS: u32 = 4;
    let h = open(name, SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let ok = if run {
        unsafe { StartServiceW(h.0, 0, std::ptr::null()) != 0 }
    } else {
        let mut status = [0u32; 7];
        unsafe { ControlService(h.0, 1, &mut status) != 0 }
    };
    if !ok {
        return Err(format!("Windows refused: error {}", unsafe { super::ffi::GetLastError() }));
    }
    wait_for(&h, if run { 4 } else { 1 })
}

pub fn set_start_mode(name: &str, mode: StartMode) -> Result<(), String> {
    const SERVICE_CHANGE_CONFIG: u32 = 2;
    const NO_CHANGE: u32 = 0xFFFF_FFFF;
    let (start, delayed) = match mode {
        StartMode::Automatic => (2, 0i32),
        StartMode::Delayed => (2, 1),
        StartMode::Manual => (3, 0),
        StartMode::Disabled => (4, 0),
        StartMode::Other => return Ok(()),
    };
    let h = open(name, SERVICE_CHANGE_CONFIG)?;
    let null = std::ptr::null();
    let ok = unsafe { ChangeServiceConfigW(h.0, NO_CHANGE, start, NO_CHANGE, null, null, std::ptr::null_mut(), null, null, null, null) } != 0;
    if !ok {
        return Err(format!("Windows refused: error {}", unsafe { super::ffi::GetLastError() }));
    }
    if start == 2 {
        unsafe { ChangeServiceConfig2W(h.0, 3, (&delayed as *const i32).cast()) };
    }
    Ok(())
}

