//! Per-process network and disk bytes from a private kernel ETW session (needs administrator rights).
//! Events are read raw at fixed offsets; no schema lookups, so the callback stays cheap.

use super::ffi::{CloseHandle, wide};
use std::collections::HashMap;
use std::sync::Mutex;
use windows::Win32::System::Diagnostics::Etw::*;
use windows::core::{GUID, PCWSTR, PWSTR};

const SESSION: &str = "TaskManagerPlus-Kernel";
const TCPIP: GUID = GUID::from_u128(0x9a280ac0_c8e0_11d1_84e2_00c04fb998a2);
const UDPIP: GUID = GUID::from_u128(0xbf3a50c5_a9c9_4988_a005_2df0b7c80f80);
const DISKIO: GUID = GUID::from_u128(0x3d6fa8d4_fe05_11d0_9dda_00c04fd7ba7c);
// Any GUID identifies a system-logger-mode session; this one is ours.
const SESSION_GUID: GUID = GUID::from_u128(0x6f1e1f4a_2b8c_4c47_9a9e_54d1c8a7e301);

#[derive(Default, Clone, Copy)]
pub struct Io {
    pub net_rx: u64,
    pub net_tx: u64,
    pub disk_read: u64,
    pub disk_write: u64,
}

static COUNTERS: Mutex<Option<HashMap<u32, Io>>> = Mutex::new(None);
static THREADS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenThread(access: u32, inherit: i32, tid: u32) -> isize;
    fn GetProcessIdOfThread(h: isize) -> u32;
}

fn pid_of_thread(tid: u32) -> u32 {
    let mut guard = THREADS.lock().unwrap();
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(&p) = map.get(&tid) {
        return p;
    }
    const THREAD_QUERY_LIMITED_INFORMATION: u32 = 0x0800;
    let h = unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, tid) };
    let pid = if h != 0 {
        let p = unsafe { GetProcessIdOfThread(h) };
        unsafe { CloseHandle(h) };
        p
    } else {
        0
    };
    if map.len() > 20_000 {
        map.clear();
    }
    map.insert(tid, pid);
    pid
}

fn add(pid: u32, f: impl FnOnce(&mut Io)) {
    if pid == 0 || pid == u32::MAX {
        return;
    }
    let mut guard = COUNTERS.lock().unwrap();
    f(guard.get_or_insert_with(HashMap::new).entry(pid).or_default());
}

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    let r = unsafe { &*record };
    let h = &r.EventHeader;
    let op = h.EventDescriptor.Opcode;
    let data = unsafe { std::slice::from_raw_parts(r.UserData as *const u8, r.UserDataLength as usize) };
    let u32_at = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if h.ProviderId == TCPIP || h.ProviderId == UDPIP {
        // TcpIp/UdpIp TypeGroup1: PID, size, addresses...
        let (Some(pid), Some(size)) = (u32_at(0), u32_at(4)) else { return };
        match op {
            10 | 26 => add(pid, |c| c.net_tx += size as u64),
            11 | 27 => add(pid, |c| c.net_rx += size as u64),
            _ => {}
        }
    } else if h.ProviderId == DISKIO && (op == 10 || op == 11) {
        // DiskIo TypeGroup1: DiskNumber, IrpFlags, TransferSize, Reserved, ByteOffset, FileObject, Irp,
        // HighResResponseTime, IssuingThreadId.
        let Some(size) = u32_at(8) else { return };
        let pid = match u32_at(48).filter(|t| *t != 0) {
            Some(tid) => pid_of_thread(tid),
            None => h.ProcessId,
        };
        if op == 10 {
            add(pid, |c| c.disk_read += size as u64);
        } else {
            add(pid, |c| c.disk_write += size as u64);
        }
    }
}

fn properties() -> Vec<u64> {
    // EVENT_TRACE_PROPERTIES followed by room for the session name, 8-byte aligned.
    let size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + 1024;
    let mut buf = vec![0u64; size.div_ceil(8)];
    let p = buf.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
    unsafe {
        (*p).Wnode.BufferSize = size as u32;
        (*p).Wnode.Guid = SESSION_GUID;
        (*p).Wnode.ClientContext = 1;
        (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE;
        (*p).EnableFlags = EVENT_TRACE_FLAG(EVENT_TRACE_FLAG_NETWORK_TCPIP.0 | EVENT_TRACE_FLAG_DISK_IO.0);
        (*p).BufferSize = 64;
        (*p).MinimumBuffers = 4;
        (*p).MaximumBuffers = 32;
        (*p).FlushTimer = 1;
        (*p).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    }
    buf
}

pub fn stop_session() {
    let mut buf = properties();
    let name = wide(SESSION);
    unsafe {
        ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, PCWSTR(name.as_ptr()), buf.as_mut_ptr().cast(), EVENT_TRACE_CONTROL_STOP);
    }
}

pub struct Trace;

impl Trace {
    /// Starts the session and its reader thread. A session left over from a crash is stopped first.
    pub fn start() -> Result<Trace, String> {
        stop_session();
        let mut buf = properties();
        let name = wide(SESSION);
        let mut handle = CONTROLTRACE_HANDLE { Value: 0 };
        let rc = unsafe { StartTraceW(&mut handle, PCWSTR(name.as_ptr()), buf.as_mut_ptr().cast()) };
        if rc.0 != 0 {
            return Err(format!("Kernel trace could not start (error {})", rc.0));
        }
        let mut logfile = EVENT_TRACE_LOGFILEW::default();
        let mut logger = name.clone();
        logfile.LoggerName = PWSTR(logger.as_mut_ptr());
        logfile.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        logfile.Anonymous2.EventRecordCallback = Some(on_event);
        let trace = unsafe { OpenTraceW(&mut logfile) };
        if trace.Value == u64::MAX {
            stop_session();
            return Err("Kernel trace could not be opened".into());
        }
        std::thread::Builder::new()
            .name("etw".into())
            .spawn(move || {
                let _keep = logger;
                unsafe {
                    ProcessTrace(&[trace], None, None);
                    CloseTrace(trace);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Trace)
    }

    /// Bytes per process since the last call.
    pub fn take(&self) -> HashMap<u32, Io> {
        COUNTERS.lock().unwrap().take().unwrap_or_default()
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        stop_session();
    }
}
