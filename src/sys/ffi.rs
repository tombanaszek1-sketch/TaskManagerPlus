//! Hand-written Win32 declarations. Kept local so the signatures stay stable across `windows` crate versions.
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms, dead_code)]

use std::ffi::c_void;

pub type HANDLE = isize;
pub type HWND = isize;
pub type BOOL = i32;
pub const INVALID_HANDLE_VALUE: HANDLE = -1;

pub const PROCESS_TERMINATE: u32 = 0x0001;
pub const PROCESS_SET_INFORMATION: u32 = 0x0200;
pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

pub const GENERIC_READ: u32 = 0x8000_0000;
pub const FILE_SHARE_READ: u32 = 1;
pub const FILE_SHARE_WRITE: u32 = 2;
pub const OPEN_EXISTING: u32 = 3;

pub const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
pub const IOCTL_DISK_GET_LENGTH_INFO: u32 = 0x0007_405C;
pub const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;

#[repr(C)]
#[derive(Default)]
pub struct MEMORYSTATUSEX {
    pub dwLength: u32,
    pub dwMemoryLoad: u32,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

#[repr(C)]
#[derive(Default)]
pub struct PERFORMANCE_INFORMATION {
    pub cb: u32,
    pub CommitTotal: usize,
    pub CommitLimit: usize,
    pub CommitPeak: usize,
    pub PhysicalTotal: usize,
    pub PhysicalAvailable: usize,
    pub SystemCache: usize,
    pub KernelTotal: usize,
    pub KernelPaged: usize,
    pub KernelNonpaged: usize,
    pub PageSize: usize,
    pub HandleCount: u32,
    pub ProcessCount: u32,
    pub ThreadCount: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct GROUP_AFFINITY {
    pub Mask: usize,
    pub Group: u16,
    pub Reserved: [u16; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub struct LUID {
    pub LowPart: u32,
    pub HighPart: i32,
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: u32,
    pub yHotspot: u32,
    pub hbmMask: isize,
    pub hbmColor: isize,
}

#[repr(C)]
pub struct BITMAP {
    pub bmType: i32,
    pub bmWidth: i32,
    pub bmHeight: i32,
    pub bmWidthBytes: i32,
    pub bmPlanes: u16,
    pub bmBitsPixel: u16,
    pub bmBits: *mut c_void,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: u32,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}

#[repr(C)]
pub struct SHFILEINFOW {
    pub hIcon: isize,
    pub iIcon: i32,
    pub dwAttributes: u32,
    pub szDisplayName: [u16; 260],
    pub szTypeName: [u16; 80],
}

pub const SHGFI_ICON: u32 = 0x100;
pub const SHGFI_LARGEICON: u32 = 0x0;

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    pub fn CloseHandle(h: HANDLE) -> BOOL;
    pub fn QueryFullProcessImageNameW(h: HANDLE, flags: u32, name: *mut u16, size: *mut u32) -> BOOL;
    pub fn TerminateProcess(h: HANDLE, code: u32) -> BOOL;
    pub fn SetPriorityClass(h: HANDLE, class: u32) -> BOOL;
    pub fn GetPriorityClass(h: HANDLE) -> u32;
    pub fn GlobalMemoryStatusEx(status: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn K32GetPerformanceInfo(info: *mut PERFORMANCE_INFORMATION, cb: u32) -> BOOL;
    pub fn GetTickCount64() -> u64;
    pub fn GetActiveProcessorCount(group: u16) -> u32;
    pub fn GetLogicalProcessorInformationEx(relation: u32, buffer: *mut u8, len: *mut u32) -> BOOL;
    pub fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *const c_void,
        disposition: u32,
        flags: u32,
        template: HANDLE,
    ) -> HANDLE;
    pub fn DeviceIoControl(
        h: HANDLE,
        code: u32,
        input: *const c_void,
        input_len: u32,
        output: *mut c_void,
        output_len: u32,
        returned: *mut u32,
        overlapped: *mut c_void,
    ) -> BOOL;
    pub fn GetLogicalDrives() -> u32;
    pub fn GetDriveTypeW(root: *const u16) -> u32;
    pub fn GetDiskFreeSpaceExW(root: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> BOOL;
    pub fn GetVolumeInformationW(
        root: *const u16,
        name: *mut u16,
        name_len: u32,
        serial: *mut u32,
        max_component: *mut u32,
        flags: *mut u32,
        fs_name: *mut u16,
        fs_len: u32,
    ) -> BOOL;
    pub fn GetSystemFirmwareTable(provider: u32, id: u32, buffer: *mut u8, size: u32) -> u32;
    pub fn LoadLibraryW(name: *const u16) -> isize;
    pub fn GetProcAddress(module: isize, name: *const u8) -> *const c_void;
    pub fn GetCurrentThread() -> HANDLE;
    pub fn SetThreadGroupAffinity(thread: HANDLE, affinity: *const GROUP_AFFINITY, previous: *mut GROUP_AFFINITY) -> BOOL;
    pub fn GetProcessTimes(h: HANDLE, create: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> BOOL;
    pub fn GetSystemTimeAsFileTime(ft: *mut u64);
    pub fn GetLastError() -> u32;
    pub fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, size: u32) -> u32;
    pub fn QueryDosDeviceW(name: *const u16, target: *mut u16, len: u32) -> u32;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    pub fn NtQuerySystemInformation(class: u32, buffer: *mut c_void, len: u32, returned: *mut u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn EnumWindows(cb: unsafe extern "system" fn(HWND, isize) -> BOOL, lparam: isize) -> BOOL;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn GetWindow(hwnd: HWND, cmd: u32) -> HWND;
    pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
    pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    pub fn DestroyIcon(icon: isize) -> BOOL;
    pub fn GetIconInfo(icon: isize, info: *mut ICONINFO) -> BOOL;
    pub fn GetDC(hwnd: HWND) -> isize;
    pub fn ReleaseDC(hwnd: HWND, dc: isize) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn GetDIBits(dc: isize, bmp: isize, start: u32, lines: u32, bits: *mut c_void, info: *mut BITMAPINFOHEADER, usage: u32) -> i32;
    pub fn GetObjectW(h: isize, size: i32, out: *mut c_void) -> i32;
    pub fn DeleteObject(h: isize) -> BOOL;
    pub fn D3DKMTOpenAdapterFromLuid(args: *mut D3DKMT_OPENADAPTERFROMLUID) -> i32;
    pub fn D3DKMTQueryAdapterInfo(args: *const D3DKMT_QUERYADAPTERINFO) -> i32;
    pub fn D3DKMTCloseAdapter(args: *const u32) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn SHGetFileInfoW(path: *const u16, attrs: u32, info: *mut SHFILEINFOW, size: u32, flags: u32) -> usize;
    pub fn ShellExecuteW(hwnd: HWND, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    pub fn IsUserAnAdmin() -> BOOL;
}

#[link(name = "version")]
unsafe extern "system" {
    pub fn GetFileVersionInfoSizeW(name: *const u16, handle: *mut u32) -> u32;
    pub fn GetFileVersionInfoW(name: *const u16, handle: u32, len: u32, data: *mut c_void) -> BOOL;
    pub fn VerQueryValueW(block: *const c_void, sub: *const u16, buffer: *mut *mut c_void, len: *mut u32) -> BOOL;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegGetValueW(
        key: isize,
        subkey: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        len: *mut u32,
    ) -> i32;
}

pub const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
pub const RRF_RT_REG_SZ: u32 = 0x2;
pub const RRF_RT_REG_DWORD: u32 = 0x10;

#[repr(C)]
pub struct D3DKMT_OPENADAPTERFROMLUID {
    pub AdapterLuid: LUID,
    pub hAdapter: u32,
}

#[repr(C)]
pub struct D3DKMT_QUERYADAPTERINFO {
    pub hAdapter: u32,
    pub Type: u32,
    pub pPrivateDriverData: *mut c_void,
    pub PrivateDriverDataSize: u32,
}

pub const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;
pub const KMTQAITYPE_NODEPERFDATA: u32 = 63;

#[repr(C)]
#[derive(Default)]
pub struct D3DKMT_ADAPTER_PERFDATA {
    pub PhysicalAdapterIndex: u32,
    pub MemoryFrequency: u64,
    pub MaxMemoryFrequency: u64,
    pub MaxMemoryFrequencyOC: u64,
    pub MemoryBandwidth: u64,
    pub PCIEBandwidth: u64,
    pub FanRPM: u32,
    pub Power: u32,
    pub Temperature: u32,
    pub PowerStateOverride: u8,
}

#[repr(C)]
#[derive(Default)]
pub struct D3DKMT_NODE_PERFDATA {
    pub NodeOrdinal: u32,
    pub PhysicalAdapterIndex: u32,
    pub Frequency: u64,
    pub MaxFrequency: u64,
    pub MaxFrequencyOC: u64,
    pub Voltage: u32,
    pub VoltageMax: u32,
    pub VoltageMaxOC: u32,
    pub MaxTransitionLatency: u64,
}

/// Null-terminated UTF-16 for Win32 calls.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a UTF-16 buffer up to the first NUL.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Closes a handle when dropped.
pub struct Owned(pub HANDLE);

impl Owned {
    pub fn valid(&self) -> bool {
        self.0 != 0 && self.0 != INVALID_HANDLE_VALUE
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        if self.valid() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub fn reg_string(subkey: &str, value: &str) -> Option<String> {
    let (k, v) = (wide(subkey), wide(value));
    let mut buf = vec![0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    (rc == 0).then(|| from_wide(&buf).trim().to_string())
}

pub fn reg_dword(subkey: &str, value: &str) -> Option<u32> {
    let (k, v) = (wide(subkey), wide(value));
    let mut out = 0u32;
    let mut len = 4u32;
    let rc = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut out as *mut u32).cast(), &mut len)
    };
    (rc == 0).then_some(out)
}

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn expand_env(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let src = wide(s);
    let mut buf = vec![0u16; 2048];
    let n = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 || n as usize > buf.len() { s.to_string() } else { from_wide(&buf) }
}
