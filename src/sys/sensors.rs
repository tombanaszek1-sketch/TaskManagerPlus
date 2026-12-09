//! CPU temperature and package power through the signed PawnIO driver and its official modules
//! (the same blobs LibreHardwareMonitor ships). Needs admin rights and the installed driver.

use super::ffi::*;
use super::hw::{CpuInfo, Vendor};
use std::time::Instant;

type OpenFn = unsafe extern "system" fn(*mut isize) -> i32;
type LoadFn = unsafe extern "system" fn(isize, *const u8, usize) -> i32;
type ExecFn = unsafe extern "system" fn(isize, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
type CloseFn = unsafe extern "system" fn(isize) -> i32;

const AMD_FAMILY_17: &[u8] = include_bytes!("../../assets/pawnio/AMDFamily17.bin");
const INTEL_MSR: &[u8] = include_bytes!("../../assets/pawnio/IntelMSR.bin");

struct Lib {
    open: OpenFn,
    load: LoadFn,
    exec: ExecFn,
    close: CloseFn,
}

fn lib() -> Option<&'static Lib> {
    static LIB: std::sync::OnceLock<Option<Lib>> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        let dir = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
        let path = wide(&format!("{dir}\\PawnIO\\PawnIOLib.dll"));
        let module = unsafe { LoadLibraryW(path.as_ptr()) };
        if module == 0 {
            return None;
        }
        let get = |name: &[u8]| unsafe { GetProcAddress(module, name.as_ptr()) };
        let (open, load, exec, close) = (get(b"pawnio_open\0"), get(b"pawnio_load\0"), get(b"pawnio_execute\0"), get(b"pawnio_close\0"));
        if open.is_null() || load.is_null() || exec.is_null() || close.is_null() {
            return None;
        }
        unsafe {
            Some(Lib {
                open: std::mem::transmute::<*const std::ffi::c_void, OpenFn>(open),
                load: std::mem::transmute::<*const std::ffi::c_void, LoadFn>(load),
                exec: std::mem::transmute::<*const std::ffi::c_void, ExecFn>(exec),
                close: std::mem::transmute::<*const std::ffi::c_void, CloseFn>(close),
            })
        }
    })
    .as_ref()
}

/// True when the PawnIO user library is installed (the driver comes with it).
pub fn driver_installed() -> bool {
    let dir = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    std::path::Path::new(&format!("{dir}\\PawnIO\\PawnIOLib.dll")).exists()
}

struct Module {
    handle: isize,
}

// Only used from the sampler thread.
unsafe impl Send for Module {}

impl Module {
    fn open(blob: &[u8]) -> Option<Module> {
        let lib = lib()?;
        let mut handle = 0isize;
        if unsafe { (lib.open)(&mut handle) } < 0 || handle == 0 {
            return None;
        }
        if unsafe { (lib.load)(handle, blob.as_ptr(), blob.len()) } < 0 {
            unsafe { (lib.close)(handle) };
            return None;
        }
        Some(Module { handle })
    }

    fn call(&self, name: &[u8], input: u64) -> Option<u64> {
        let lib = lib()?;
        let mut out = 0u64;
        let mut written = 0usize;
        let hr = unsafe { (lib.exec)(self.handle, name.as_ptr(), &input, 1, &mut out, 1, &mut written) };
        (hr >= 0 && written >= 1).then_some(out)
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        if let Some(lib) = lib() {
            unsafe { (lib.close)(self.handle) };
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CpuSensors {
    pub package: Option<f32>,
    /// Labelled extra temperatures: per core on Intel, per CCD on AMD.
    pub parts: Vec<(String, f32)>,
    pub power_watts: Option<f32>,
}

enum Kind {
    Intel { tj_max: f32 },
    AmdZen { ccd_base: u32, offset: f32 },
}

pub struct CpuSensorReader {
    module: Module,
    kind: Kind,
    affinity: Vec<(u16, u8)>,
    energy_unit: f64,
    last_energy: Option<(u32, Instant)>,
}

impl CpuSensorReader {
    pub fn open(cpu: &CpuInfo) -> Option<CpuSensorReader> {
        match cpu.vendor {
            Vendor::Intel => {
                let module = Module::open(INTEL_MSR)?;
                let target = module.call(b"ioctl_read_msr\0", 0x1A2).unwrap_or(0);
                let tj = ((target >> 16) & 0xFF) as f32;
                let unit = module.call(b"ioctl_read_msr\0", 0x606).map_or(0.0, |u| 1.0 / f64::from(1u32 << ((u >> 8) & 0x1F)));
                Some(CpuSensorReader {
                    module,
                    kind: Kind::Intel { tj_max: if tj > 0.0 { tj } else { 100.0 } },
                    affinity: cpu.core_affinity.clone(),
                    energy_unit: unit,
                    last_energy: None,
                })
            }
            Vendor::Amd if cpu.family >= 0x17 => {
                let module = Module::open(AMD_FAMILY_17)?;
                let ccd_base = if cpu.family == 0x17 || (cpu.family == 0x19 && cpu.model < 0x40) { 0x0005_9954 } else { 0x0005_9B08 };
                let unit = module.call(b"ioctl_read_msr\0", 0xC001_0299).map_or(0.0, |u| 1.0 / f64::from(1u32 << ((u >> 8) & 0x1F)));
                Some(CpuSensorReader {
                    module,
                    kind: Kind::AmdZen { ccd_base, offset: amd_tctl_offset(&cpu.name) },
                    affinity: Vec::new(),
                    energy_unit: unit,
                    last_energy: None,
                })
            }
            _ => None,
        }
    }

    pub fn read(&mut self) -> CpuSensors {
        let mut out = CpuSensors::default();
        match self.kind {
            Kind::Intel { tj_max } => {
                if let Some(v) = self.module.call(b"ioctl_read_msr\0", 0x1B1)
                    && v & (1 << 31) != 0
                {
                    out.package = Some(tj_max - ((v >> 16) & 0x7F) as f32);
                }
                let thread = unsafe { GetCurrentThread() };
                let mut previous = GROUP_AFFINITY::default();
                for (i, &(group, index)) in self.affinity.iter().enumerate() {
                    let a = GROUP_AFFINITY { Mask: 1usize << index, Group: group, Reserved: [0; 3] };
                    let mut old = GROUP_AFFINITY::default();
                    if unsafe { SetThreadGroupAffinity(thread, &a, &mut old) } == 0 {
                        continue;
                    }
                    if i == 0 {
                        previous = old;
                    }
                    if let Some(v) = self.module.call(b"ioctl_read_msr\0", 0x19C)
                        && v & (1 << 31) != 0
                    {
                        out.parts.push((format!("Core {}", i + 1), tj_max - ((v >> 16) & 0x7F) as f32));
                    }
                }
                if previous.Mask != 0 {
                    unsafe { SetThreadGroupAffinity(thread, &previous, std::ptr::null_mut()) };
                }
                if out.package.is_none() && !out.parts.is_empty() {
                    out.package = out.parts.iter().map(|p| p.1).reduce(f32::max);
                }
                out.power_watts = self.power(0x611);
            }
            Kind::AmdZen { ccd_base, offset } => {
                if let Some(v) = self.module.call(b"ioctl_read_smn\0", 0x0005_9800) {
                    let mut t = ((v >> 21) & 0x7FF) as f32 / 8.0;
                    if v & (1 << 19) != 0 {
                        t -= 49.0;
                    }
                    out.package = Some(t - offset);
                }
                for ccd in 0..8u32 {
                    let Some(v) = self.module.call(b"ioctl_read_smn\0", u64::from(ccd_base + ccd * 4)) else { continue };
                    if v & 0x800 == 0 {
                        continue;
                    }
                    let t = (v & 0x7FF) as f32 / 8.0 - 49.0;
                    if t > 0.0 && t < 125.0 {
                        out.parts.push((format!("CCD {}", ccd + 1), t));
                    }
                }
                out.power_watts = self.power(0xC001_029B);
            }
        }
        out.package = out.package.filter(|t| *t > 0.0 && *t < 125.0);
        out
    }

    fn power(&mut self, msr: u32) -> Option<f32> {
        if self.energy_unit == 0.0 {
            return None;
        }
        let now = Instant::now();
        let energy = self.module.call(b"ioctl_read_msr\0", u64::from(msr))? as u32;
        let previous = self.last_energy.replace((energy, now));
        let (e0, t0) = previous?;
        let dt = now.duration_since(t0).as_secs_f64();
        if dt <= 0.05 {
            return None;
        }
        let watts = f64::from(energy.wrapping_sub(e0)) * self.energy_unit / dt;
        (watts > 0.0 && watts < 1000.0).then_some(watts as f32)
    }
}

/// Some early Ryzen and Threadripper parts report Tctl with a fixed offset over the real die temperature.
fn amd_tctl_offset(name: &str) -> f32 {
    let n = name.to_lowercase();
    if ["1600x", "1700x", "1800x"].iter().any(|m| n.contains(m)) {
        20.0
    } else if n.contains("2700x") {
        10.0
    } else if n.contains("threadripper") && ["19", "29"].iter().any(|g| n.split_whitespace().any(|w| w.starts_with(g))) {
        27.0
    } else {
        0.0
    }
}
