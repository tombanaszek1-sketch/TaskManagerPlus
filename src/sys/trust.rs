//! Authenticode check (embedded signature, then the system catalogs) with a background cache.
#![allow(non_snake_case)]

use super::ffi::{from_wide, wide};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SigState {
    Pending,
    Valid,
    Unsigned,
    Invalid,
    Missing,
}

#[derive(Clone, Debug)]
pub struct Signature {
    pub state: SigState,
    pub signer: Option<String>,
}

impl Signature {
    const PENDING: Signature = Signature { state: SigState::Pending, signer: None };

    pub fn is_microsoft(&self) -> bool {
        self.state == SigState::Valid && self.signer.as_deref().is_some_and(|s| s.starts_with("Microsoft"))
    }
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

const GENERIC_VERIFY_V2: Guid = Guid(0x00AAC56B, 0xCD44, 0x11d0, [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE]);
const DRIVER_ACTION_VERIFY: Guid = Guid(0xF750E6C3, 0x38EE, 0x11d1, [0x85, 0xE5, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE]);

#[repr(C)]
struct FileInfo {
    size: u32,
    path: *const u16,
    file: isize,
    known: *const Guid,
}

#[repr(C)]
struct CatalogInfo {
    size: u32,
    version: u32,
    catalog_path: *const u16,
    member_tag: *const u16,
    member_path: *const u16,
    member_file: isize,
    hash: *const u8,
    hash_size: u32,
    catalog_context: isize,
    cat_admin: isize,
}

#[repr(C)]
struct TrustData {
    size: u32,
    policy: isize,
    sip: isize,
    ui_choice: u32,
    revocation: u32,
    union_choice: u32,
    info: *const c_void,
    state_action: u32,
    state_data: isize,
    url: *const u16,
    prov_flags: u32,
    ui_context: u32,
    settings: isize,
}

#[repr(C)]
struct CatalogFileInfo {
    size: u32,
    file: [u16; 260],
}

#[repr(C)]
struct ProviderSigner {
    size: u32,
    verify_low: u32,
    verify_high: u32,
    chain_count: u32,
    chain: *const ProviderCert,
}

#[repr(C)]
struct ProviderCert {
    size: u32,
    cert: isize,
}

#[link(name = "wintrust")]
unsafe extern "system" {
    fn WinVerifyTrust(hwnd: isize, action: *const Guid, data: *mut TrustData) -> i32;
    fn WTHelperProvDataFromStateData(state: isize) -> isize;
    fn WTHelperGetProvSignerFromChain(prov: isize, signer: u32, counter: i32, counter_index: u32) -> *const ProviderSigner;
    fn CryptCATAdminAcquireContext2(admin: *mut isize, subsystem: *const Guid, alg: *const u16, policy: isize, flags: u32) -> i32;
    fn CryptCATAdminReleaseContext(admin: isize, flags: u32) -> i32;
    fn CryptCATAdminCalcHashFromFileHandle2(admin: isize, file: isize, size: *mut u32, hash: *mut u8, flags: u32) -> i32;
    fn CryptCATAdminEnumCatalogFromHash(admin: isize, hash: *const u8, size: u32, flags: u32, prev: *mut isize) -> isize;
    fn CryptCATCatalogInfoFromContext(cat: isize, info: *mut CatalogFileInfo, flags: u32) -> i32;
    fn CryptCATAdminReleaseCatalogContext(admin: isize, cat: isize, flags: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadPriority(thread: isize, priority: i32) -> i32;
}

#[link(name = "crypt32")]
unsafe extern "system" {
    fn CertGetNameStringW(cert: isize, kind: u32, flags: u32, para: *const c_void, name: *mut u16, size: u32) -> u32;
}

fn run(choice: u32, info: *const c_void) -> Signature {
    const TRUST_E_NOSIGNATURE: i32 = 0x800B0100u32 as i32;
    const TRUST_E_SUBJECT_FORM_UNKNOWN: i32 = 0x800B0003u32 as i32;
    const TRUST_E_PROVIDER_UNKNOWN: i32 = 0x800B0001u32 as i32;
    let mut data = TrustData {
        size: std::mem::size_of::<TrustData>() as u32,
        policy: 0,
        sip: 0,
        ui_choice: 2,
        revocation: 0,
        union_choice: choice,
        info,
        state_action: 1,
        state_data: 0,
        url: std::ptr::null(),
        prov_flags: 0x1000 | 0x2000,
        ui_context: 0,
        settings: 0,
    };
    let status = unsafe { WinVerifyTrust(-1, &GENERIC_VERIFY_V2, &mut data) };
    let signer = if status == 0 { unsafe { read_signer(data.state_data) } } else { None };
    data.state_action = 2;
    unsafe { WinVerifyTrust(-1, &GENERIC_VERIFY_V2, &mut data) };
    let state = match status {
        0 => SigState::Valid,
        TRUST_E_NOSIGNATURE | TRUST_E_SUBJECT_FORM_UNKNOWN | TRUST_E_PROVIDER_UNKNOWN => SigState::Unsigned,
        _ => SigState::Invalid,
    };
    Signature { state, signer }
}

unsafe fn read_signer(state: isize) -> Option<String> {
    unsafe {
        let prov = WTHelperProvDataFromStateData(state);
        if prov == 0 {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(prov, 0, 0, 0);
        if signer.is_null() || (*signer).chain_count == 0 || (*signer).chain.is_null() {
            return None;
        }
        let cert = (*(*signer).chain).cert;
        let mut buf = [0u16; 256];
        const CERT_NAME_SIMPLE_DISPLAY_TYPE: u32 = 4;
        let n = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, std::ptr::null(), buf.as_mut_ptr(), buf.len() as u32);
        (n > 1).then(|| from_wide(&buf))
    }
}

fn catalog(path: &str, algorithm: &str) -> Option<Signature> {
    let mut admin = 0isize;
    let alg = wide(algorithm);
    if unsafe { CryptCATAdminAcquireContext2(&mut admin, &DRIVER_ACTION_VERIFY, alg.as_ptr(), 0, 0) } == 0 {
        return None;
    }
    let result = (|| {
        let file = std::fs::File::open(path).ok()?;
        use std::os::windows::io::AsRawHandle;
        let mut hash = [0u8; 64];
        let mut size = hash.len() as u32;
        if unsafe { CryptCATAdminCalcHashFromFileHandle2(admin, file.as_raw_handle() as isize, &mut size, hash.as_mut_ptr(), 0) } == 0 {
            return None;
        }
        let ctx = unsafe { CryptCATAdminEnumCatalogFromHash(admin, hash.as_ptr(), size, 0, std::ptr::null_mut()) };
        if ctx == 0 {
            return None;
        }
        let mut info = CatalogFileInfo { size: std::mem::size_of::<CatalogFileInfo>() as u32, file: [0; 260] };
        let sig = if unsafe { CryptCATCatalogInfoFromContext(ctx, &mut info, 0) } != 0 {
            let tag: String = hash[..size as usize].iter().map(|b| format!("{b:02X}")).collect();
            let (tag, member) = (wide(&tag), wide(path));
            let ci = CatalogInfo {
                size: std::mem::size_of::<CatalogInfo>() as u32,
                version: 0,
                catalog_path: info.file.as_ptr(),
                member_tag: tag.as_ptr(),
                member_path: member.as_ptr(),
                member_file: 0,
                hash: hash.as_ptr(),
                hash_size: size,
                catalog_context: 0,
                cat_admin: admin,
            };
            Some(run(2, (&ci as *const CatalogInfo).cast()))
        } else {
            None
        };
        unsafe { CryptCATAdminReleaseCatalogContext(admin, ctx, 0) };
        sig
    })();
    unsafe { CryptCATAdminReleaseContext(admin, 0) };
    result
}

/// Checks one file now. Takes a few to a few hundred milliseconds; call it off the UI thread.
pub fn verify(path: &str) -> Signature {
    if !std::path::Path::new(path).exists() {
        return Signature { state: SigState::Missing, signer: None };
    }
    let w = wide(path);
    let fi = FileInfo { size: std::mem::size_of::<FileInfo>() as u32, path: w.as_ptr(), file: 0, known: std::ptr::null() };
    let embedded = run(1, (&fi as *const FileInfo).cast());
    if embedded.state == SigState::Valid {
        return embedded;
    }
    match catalog(path, "SHA256") {
        Some(s) if s.state == SigState::Valid => s,
        other => catalog(path, "SHA1").or(other).unwrap_or(embedded),
    }
}

struct Cache {
    map: Mutex<HashMap<String, Signature>>,
    queue: Mutex<Sender<String>>,
}

fn cache() -> &'static Arc<Cache> {
    static CACHE: OnceLock<Arc<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let (tx, rx) = channel::<String>();
        let cache = Arc::new(Cache { map: Mutex::new(HashMap::new()), queue: Mutex::new(tx) });
        let worker = cache.clone();
        std::thread::Builder::new()
            .name("signatures".into())
            .spawn(move || {
                // Hashing big executables is the costliest thing the app does: run it in background
                // mode (low CPU and I/O priority) and spread it out instead of one burst at startup.
                const THREAD_MODE_BACKGROUND_BEGIN: i32 = 0x0001_0000;
                unsafe { SetThreadPriority(super::ffi::GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
                // Let startup settle first; an open security page asks again and is answered then.
                std::thread::sleep(std::time::Duration::from_secs(15));
                for path in rx {
                    let sig = verify(&path);
                    worker.map.lock().unwrap().insert(path.to_lowercase(), sig);
                    std::thread::sleep(std::time::Duration::from_millis(120));
                }
            })
            .expect("signature thread");
        cache
    })
}

/// Cached signature, or `Pending` while the background thread checks it.
pub fn get(path: &str) -> Signature {
    let key = path.to_lowercase();
    let c = cache();
    let mut map = c.map.lock().unwrap();
    if let Some(s) = map.get(&key) {
        return s.clone();
    }
    map.insert(key, Signature::PENDING);
    let _ = c.queue.lock().unwrap().send(path.to_string());
    Signature::PENDING
}

/// Number of paths still waiting for a check.
pub fn pending() -> usize {
    cache().map.lock().unwrap().values().filter(|s| s.state == SigState::Pending).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_files_are_microsoft_signed() {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let s = verify(&format!("{root}\\System32\\notepad.exe"));
        assert_eq!(s.state, SigState::Valid);
        assert!(s.is_microsoft(), "{:?}", s.signer);
    }
}
