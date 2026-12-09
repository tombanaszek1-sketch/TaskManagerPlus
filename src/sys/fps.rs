//! Frames per second per process: counts DXGI and D3D9 Present calls from a user-mode ETW session
//! (the events PresentMon reads). Needs administrator rights.

use super::ffi::wide;
use std::collections::HashMap;
use std::sync::Mutex;
use windows::Win32::System::Diagnostics::Etw::*;
use windows::core::{GUID, PCWSTR, PWSTR};

const SESSION: &str = "TaskManagerPlus-Present";
const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
const SESSION_GUID: GUID = GUID::from_u128(0x2b9a4c7e_61d3_4f0a_b2e8_9c4d7a1e5f22);
const DXGI_PRESENT_START: u16 = 42;
const DXGI_PRESENT_MPO_START: u16 = 55;
const D3D9_PRESENT_START: u16 = 1;

static PRESENTS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    let h = unsafe { &(*record).EventHeader };
    let id = h.EventDescriptor.Id;
    let hit = (h.ProviderId == DXGI && (id == DXGI_PRESENT_START || id == DXGI_PRESENT_MPO_START)) || (h.ProviderId == D3D9 && id == D3D9_PRESENT_START);
    if hit {
        *PRESENTS.lock().unwrap().get_or_insert_with(HashMap::new).entry(h.ProcessId).or_default() += 1;
    }
}

fn properties() -> Vec<u64> {
    let size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + 1024;
    let mut buf = vec![0u64; size.div_ceil(8)];
    let p = buf.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
    unsafe {
        (*p).Wnode.BufferSize = size as u32;
        (*p).Wnode.Guid = SESSION_GUID;
        (*p).Wnode.ClientContext = 1;
        (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        (*p).BufferSize = 64;
        (*p).MinimumBuffers = 4;
        (*p).MaximumBuffers = 16;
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

pub struct Presents;

impl Presents {
    pub fn start() -> Result<Presents, String> {
        stop_session();
        let mut buf = properties();
        let name = wide(SESSION);
        let mut handle = CONTROLTRACE_HANDLE { Value: 0 };
        let rc = unsafe { StartTraceW(&mut handle, PCWSTR(name.as_ptr()), buf.as_mut_ptr().cast()) };
        if rc.0 != 0 {
            return Err(format!("Present trace could not start (error {})", rc.0));
        }
        for provider in [DXGI, D3D9] {
            unsafe {
                EnableTraceEx2(handle, &provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, 4, 0, 0, 0, None);
            }
        }
        let mut logfile = EVENT_TRACE_LOGFILEW::default();
        let mut logger = name.clone();
        logfile.LoggerName = PWSTR(logger.as_mut_ptr());
        logfile.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        logfile.Anonymous2.EventRecordCallback = Some(on_event);
        let trace = unsafe { OpenTraceW(&mut logfile) };
        if trace.Value == u64::MAX {
            stop_session();
            return Err("Present trace could not be opened".into());
        }
        std::thread::Builder::new()
            .name("fps".into())
            .spawn(move || {
                let _keep = logger;
                unsafe {
                    ProcessTrace(&[trace], None, None);
                    CloseTrace(trace);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Presents)
    }

    /// Present calls per process since the last call.
    pub fn take(&self) -> HashMap<u32, u32> {
        PRESENTS.lock().unwrap().take().unwrap_or_default()
    }
}

impl Drop for Presents {
    fn drop(&mut self) {
        stop_session();
    }
}

/// Process that owns the window in the foreground.
pub fn foreground_pid() -> u32 {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> isize;
    }
    let mut pid = 0;
    unsafe { super::ffi::GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid
}
