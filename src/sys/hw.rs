//! Hardware that does not change while the app runs: names, sizes, vendors, topology.

use super::ffi::*;
use std::ffi::c_void;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Vendor {
    Amd,
    Intel,
    Nvidia,
    Samsung,
    Kingston,
    Corsair,
    Seagate,
    Toshiba,
    Asus,
    Rog,
    Msi,
    TpLink,
    Qualcomm,
    MediaTek,
    Broadcom,
    Razer,
    Dell,
    Hp,
    Lenovo,
    Acer,
    /// Known name without a bundled logo; shown as text.
    Named(&'static str),
    Unknown,
}

impl Vendor {
    pub fn detect(text: &str) -> Vendor {
        let t = text.to_lowercase();
        let has = |w: &str| t.contains(w);
        if has("nvidia") || has("geforce") || has("quadro") {
            Vendor::Nvidia
        } else if has("radeon") || has("ryzen") || has("amd ") || t.starts_with("amd") || has("advanced micro") || has("threadripper") {
            Vendor::Amd
        } else if has("intel") {
            Vendor::Intel
        } else if has("samsung") || t.starts_with("mz-") || t.starts_with("m471") || t.starts_with("m378") || t.starts_with("m323") {
            Vendor::Samsung
        } else if has("kingston") || t.starts_with("kf") || t.starts_with("kvr") || t.starts_with("skc") || t.starts_with("sa400") || t.starts_with("snv") {
            Vendor::Kingston
        } else if has("corsair") || t.starts_with("cmk") || t.starts_with("cmh") || t.starts_with("cmt") || t.starts_with("cmw") {
            Vendor::Corsair
        } else if has("seagate") || t.starts_with("st") && t.chars().nth(2).is_some_and(|c| c.is_ascii_digit()) {
            Vendor::Seagate
        } else if has("toshiba") || has("kioxia") {
            Vendor::Toshiba
        } else if has("republic of gamers") || has("rog ") {
            Vendor::Rog
        } else if has("asus") {
            Vendor::Asus
        } else if has("micro-star") || has("msi") {
            Vendor::Msi
        } else if has("tp-link") || has("tplink") {
            Vendor::TpLink
        } else if has("qualcomm") || has("killer") {
            Vendor::Qualcomm
        } else if has("mediatek") {
            Vendor::MediaTek
        } else if has("broadcom") {
            Vendor::Broadcom
        } else if has("razer") {
            Vendor::Razer
        } else if has("dell") {
            Vendor::Dell
        } else if has("hewlett") || t.starts_with("hp ") || t == "hp" {
            Vendor::Hp
        } else if has("lenovo") {
            Vendor::Lenovo
        } else if has("acer") {
            Vendor::Acer
        } else if has("western digital") || t.starts_with("wd") || has("sandisk") {
            Vendor::Named("WD")
        } else if has("crucial") || has("micron") || t.starts_with("ct") && t.chars().nth(2).is_some_and(|c| c.is_ascii_digit()) {
            Vendor::Named("Crucial")
        } else if has("g.skill") || has("gskill") || t.starts_with("f4-") || t.starts_with("f5-") {
            Vendor::Named("G.Skill")
        } else if has("gigabyte") || has("aorus") {
            Vendor::Named("Gigabyte")
        } else if has("asrock") {
            Vendor::Named("ASRock")
        } else if has("realtek") {
            Vendor::Named("Realtek")
        } else if has("sk hynix") || has("hynix") || t.starts_with("hm") || t.starts_with("hma") || t.starts_with("hmc") {
            Vendor::Named("SK hynix")
        } else if has("adata") || has("xpg") {
            Vendor::Named("ADATA")
        } else if has("team") {
            Vendor::Named("Teamgroup")
        } else if has("marvell") || has("aquantia") {
            Vendor::Named("Marvell")
        } else {
            Vendor::Unknown
        }
    }
}

#[derive(Clone, Debug)]
pub struct CpuInfo {
    pub name: String,
    pub vendor: Vendor,
    pub cores: usize,
    pub logical: usize,
    pub base_mhz: f32,
    /// One logical processor (group, index) per physical core, for per-core sensor reads.
    pub core_affinity: Vec<(u16, u8)>,
    pub family: u32,
    pub model: u32,
}

#[derive(Clone, Debug)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: Vendor,
    pub luid: LUID,
    pub dedicated: u64,
    pub shared: u64,
}

#[derive(Clone, Debug)]
pub struct MemoryModule {
    pub slot: String,
    pub vendor: Vendor,
    pub manufacturer: String,
    pub part: String,
    pub size: u64,
    pub speed: u32,
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
pub struct Board {
    pub manufacturer: String,
    pub product: String,
    pub vendor: Vendor,
}

#[derive(Clone, Debug)]
pub struct Volume {
    pub letter: char,
    pub label: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Debug)]
pub struct DiskInfo {
    pub index: u32,
    pub model: String,
    pub vendor: Vendor,
    pub size: u64,
    pub bus: &'static str,
    pub ssd: bool,
    pub volumes: Vec<Volume>,
}

#[derive(Clone, Debug)]
pub struct Hardware {
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub modules: Vec<MemoryModule>,
    pub board: Option<Board>,
    pub disks: Vec<DiskInfo>,
    pub os: String,
}

impl Hardware {
    pub fn detect() -> Hardware {
        let (modules, board) = smbios();
        Hardware { cpu: cpu(), gpus: gpus(), modules, board, disks: disks(), os: os_name() }
    }
}

fn os_name() -> String {
    let key = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build: u32 = reg_string(key, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0);
    let display = reg_string(key, "DisplayVersion").unwrap_or_default();
    let name = if build >= 22000 { "Windows 11" } else { "Windows 10" };
    format!("{name} {display}").trim().to_string()
}

fn cpu() -> CpuInfo {
    let key = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0";
    let name = reg_string(key, "ProcessorNameString").unwrap_or_else(|| "Processor".into());
    let base_mhz = reg_dword(key, "~MHz").unwrap_or(0) as f32;
    let logical = unsafe { GetActiveProcessorCount(0xFFFF) } as usize;

    // RelationProcessorCore = 0: one entry per physical core with its group masks.
    let mut core_affinity = Vec::new();
    let mut len = 0u32;
    unsafe { GetLogicalProcessorInformationEx(0, std::ptr::null_mut(), &mut len) };
    let mut buf = vec![0u8; len as usize];
    if unsafe { GetLogicalProcessorInformationEx(0, buf.as_mut_ptr(), &mut len) } != 0 {
        let mut off = 0usize;
        while off + 8 <= len as usize {
            let size = u32::from_le_bytes(buf[off + 4..off + 8].try_into().unwrap()) as usize;
            // PROCESSOR_RELATIONSHIP: Flags(1) EfficiencyClass(1) Reserved(20) GroupCount(2) GroupMask[]
            let rel = off + 8;
            let group_count = u16::from_le_bytes(buf[rel + 22..rel + 24].try_into().unwrap());
            if group_count > 0 {
                let gm = rel + 24;
                let mask = usize::from_le_bytes(buf[gm..gm + 8].try_into().unwrap());
                let group = u16::from_le_bytes(buf[gm + 8..gm + 10].try_into().unwrap());
                core_affinity.push((group, mask.trailing_zeros() as u8));
            }
            if size == 0 {
                break;
            }
            off += size;
        }
    }

    let (family, model) = cpuid_family_model();
    CpuInfo {
        vendor: Vendor::detect(&name),
        name: tidy_cpu_name(&name),
        cores: core_affinity.len().max(1),
        logical,
        base_mhz,
        core_affinity,
        family,
        model,
    }
}

fn cpuid_family_model() -> (u32, u32) {
    let r = std::arch::x86_64::__cpuid(1);
    let base_family = (r.eax >> 8) & 0xF;
    let base_model = (r.eax >> 4) & 0xF;
    let ext_family = (r.eax >> 20) & 0xFF;
    let ext_model = (r.eax >> 16) & 0xF;
    let family = if base_family == 0xF { base_family + ext_family } else { base_family };
    let model = if base_family == 0xF || base_family == 0x6 { (ext_model << 4) | base_model } else { base_model };
    (family, model)
}

fn tidy_cpu_name(name: &str) -> String {
    let mut s = name.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    for cut in [" with Radeon Graphics", " CPU @", " Processor"] {
        if let Some(i) = s.find(cut) {
            s.truncate(i);
        }
    }
    s.split_whitespace().filter(|w| !w.to_lowercase().ends_with("-core")).collect::<Vec<_>>().join(" ")
}

fn gpus() -> Vec<GpuInfo> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    let mut out = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return out };
    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || desc.VendorId == 0x1414 {
            continue;
        }
        let name = from_wide(&desc.Description);
        let luid = LUID { LowPart: desc.AdapterLuid.LowPart, HighPart: desc.AdapterLuid.HighPart };
        if out.iter().any(|g: &GpuInfo| g.luid == luid) {
            continue;
        }
        let vendor = match desc.VendorId {
            0x10DE => Vendor::Nvidia,
            0x1002 | 0x1022 => Vendor::Amd,
            0x8086 => Vendor::Intel,
            _ => Vendor::detect(&name),
        };
        out.push(GpuInfo {
            name: name.replace("NVIDIA ", "").replace("AMD ", "").trim().to_string(),
            vendor,
            luid,
            dedicated: desc.DedicatedVideoMemory as u64,
            shared: desc.SharedSystemMemory as u64,
        });
    }
    // Discrete cards first.
    out.sort_by_key(|g| std::cmp::Reverse(g.dedicated));
    out
}

fn smbios() -> (Vec<MemoryModule>, Option<Board>) {
    const RSMB: u32 = u32::from_be_bytes(*b"RSMB");
    let size = unsafe { GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0) };
    if size < 8 {
        return (Vec::new(), None);
    }
    let mut buf = vec![0u8; size as usize];
    unsafe { GetSystemFirmwareTable(RSMB, 0, buf.as_mut_ptr(), size) };
    parse_smbios(&buf[8..])
}

fn parse_smbios(data: &[u8]) -> (Vec<MemoryModule>, Option<Board>) {
    let mut modules = Vec::new();
    let mut board = None;
    let mut off = 0usize;
    while off + 4 <= data.len() {
        let kind = data[off];
        let len = data[off + 1] as usize;
        if len < 4 || off + len > data.len() {
            break;
        }
        let s = &data[off..off + len];
        // Strings follow the formatted area and end with a double NUL.
        let mut strings = Vec::new();
        let mut p = off + len;
        while p < data.len() {
            let end = data[p..].iter().position(|&b| b == 0).map_or(data.len(), |e| p + e);
            if end == p {
                p += 1;
                break;
            }
            strings.push(String::from_utf8_lossy(&data[p..end]).trim().to_string());
            p = end + 1;
        }
        if strings.is_empty() {
            p = (off + len + 2).min(data.len());
        }
        let string = |idx: usize| -> String {
            s.get(idx).and_then(|&i| (i as usize).checked_sub(1)).and_then(|i| strings.get(i)).cloned().unwrap_or_default()
        };
        let word = |idx: usize| s.get(idx..idx + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));

        match kind {
            2 if board.is_none() => {
                let manufacturer = string(0x04);
                let product = string(0x05);
                board = Some(Board { vendor: Vendor::detect(&manufacturer), manufacturer, product });
            }
            17 if len >= 0x1B => {
                let raw = word(0x0C);
                let size = match raw {
                    0 | 0xFFFF => 0,
                    0x7FFF if len >= 0x20 => u32::from_le_bytes(s[0x1C..0x20].try_into().unwrap()) as u64 * 1024 * 1024,
                    r if r & 0x8000 != 0 => (r & 0x7FFF) as u64 * 1024,
                    r => r as u64 * 1024 * 1024,
                };
                if size > 0 {
                    let speed = if len >= 0x22 && word(0x20) != 0 { word(0x20) } else { word(0x15) } as u32;
                    let manufacturer = string(0x17);
                    let part = string(0x1A);
                    let vendor = match Vendor::detect(&manufacturer) {
                        Vendor::Unknown => Vendor::detect(&part),
                        v => v,
                    };
                    let kind = match s[0x12] {
                        0x1A => "DDR4",
                        0x22 => "DDR5",
                        0x18 => "DDR3",
                        0x1E => "LPDDR4",
                        0x23 => "LPDDR5",
                        _ => "",
                    };
                    // Boards often repeat the device locator per channel; the bank locator tells them apart.
                    let (device, bank) = (string(0x10), string(0x11));
                    let slot = if bank.is_empty() || device.contains(&bank) { device } else { format!("{bank} {device}") };
                    modules.push(MemoryModule { slot, vendor, manufacturer, part, size, speed, kind });
                }
            }
            127 => break,
            _ => {}
        }
        off = p;
    }
    (modules, board)
}

#[repr(C)]
struct StoragePropertyQuery {
    property_id: u32,
    query_type: u32,
    extra: [u8; 4],
}

fn query_property(h: HANDLE, id: u32, out: &mut [u8]) -> bool {
    let q = StoragePropertyQuery { property_id: id, query_type: 0, extra: [0; 4] };
    let mut ret = 0u32;
    unsafe {
        DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&q as *const StoragePropertyQuery).cast(),
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            out.as_mut_ptr().cast(),
            out.len() as u32,
            &mut ret,
            std::ptr::null_mut(),
        ) != 0
    }
}

pub fn open_disk(index: u32) -> Owned {
    let path = wide(&format!("\\\\.\\PhysicalDrive{index}"));
    Owned(unsafe { CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, 0) })
}

/// Current temperature of a drive in °C, when the drive reports one (most NVMe and SATA SSDs do).
pub fn disk_temperature(h: HANDLE) -> Option<f32> {
    const STORAGE_DEVICE_TEMPERATURE_PROPERTY: u32 = 52;
    let mut out = [0u8; 256];
    if !query_property(h, STORAGE_DEVICE_TEMPERATURE_PROPERTY, &mut out) {
        return None;
    }
    // STORAGE_TEMPERATURE_DATA_DESCRIPTOR: Version, Size, Critical(i16), Warning(i16), InfoCount(u16), ..., then infos at 24.
    let count = u16::from_le_bytes([out[12], out[13]]);
    if count == 0 {
        return None;
    }
    let t = i16::from_le_bytes([out[24 + 2], out[24 + 3]]);
    (t > 0 && t < 150).then_some(t as f32)
}

fn disks() -> Vec<DiskInfo> {
    let mut out = Vec::new();
    for index in 0..32 {
        let h = open_disk(index);
        if !h.valid() {
            continue;
        }
        let mut desc = [0u8; 1024];
        if !query_property(h.0, 0, &mut desc) {
            continue;
        }
        let field = |o: usize| u32::from_le_bytes(desc[o..o + 4].try_into().unwrap()) as usize;
        let text = |offset: usize| -> String {
            if offset == 0 || offset >= desc.len() {
                return String::new();
            }
            let end = desc[offset..].iter().position(|&b| b == 0).map_or(desc.len(), |e| offset + e);
            String::from_utf8_lossy(&desc[offset..end]).trim().to_string()
        };
        let vendor_id = text(field(12));
        let product = text(field(16));
        let bus = match field(28) as u32 {
            0x11 => "NVMe",
            0x0B => "SATA",
            0x07 => "USB",
            0x0A => "SAS",
            0x0E => "Virtual",
            0x15 => "Storage Spaces",
            _ => "Disk",
        };
        if bus == "Storage Spaces" {
            continue;
        }
        let model = format!("{vendor_id} {product}").trim().to_string();
        let mut seek = [0u8; 12];
        let ssd = if query_property(h.0, 7, &mut seek) { seek[8] == 0 } else { bus == "NVMe" };
        let mut len = [0u8; 8];
        let mut ret = 0u32;
        let size = if unsafe {
            DeviceIoControl(h.0, IOCTL_DISK_GET_LENGTH_INFO, std::ptr::null(), 0, len.as_mut_ptr().cast(), 8, &mut ret, std::ptr::null_mut())
        } != 0
        {
            u64::from_le_bytes(len)
        } else {
            // Without read access (no admin) the capacity query still answers.
            const IOCTL_STORAGE_READ_CAPACITY: u32 = 0x002D_5140;
            let mut cap = [0u8; 24];
            let ok = unsafe {
                DeviceIoControl(h.0, IOCTL_STORAGE_READ_CAPACITY, std::ptr::null(), 0, cap.as_mut_ptr().cast(), 24, &mut ret, std::ptr::null_mut())
            } != 0;
            if ok { u64::from_le_bytes(cap[16..24].try_into().unwrap()) } else { 0 }
        };
        out.push(DiskInfo { index, vendor: Vendor::detect(&model), model, size, bus, ssd, volumes: Vec::new() });
    }

    for (letter, disk) in volumes() {
        if let Some(d) = out.iter_mut().find(|d| d.index == disk) {
            d.volumes.push(letter);
        }
    }
    out
}

/// Fixed drive letters and the physical disk each one starts on.
pub fn volumes() -> Vec<(Volume, u32)> {
    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i) as char;
        let root = wide(&format!("{letter}:\\"));
        const DRIVE_FIXED: u32 = 3;
        if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
            continue;
        }
        let dev = wide(&format!("\\\\.\\{letter}:"));
        let h = Owned(unsafe { CreateFileW(dev.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, 0) });
        if !h.valid() {
            continue;
        }
        let mut ext = [0u8; 64];
        let mut ret = 0u32;
        let ok = unsafe {
            DeviceIoControl(h.0, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, std::ptr::null(), 0, ext.as_mut_ptr().cast(), 64, &mut ret, std::ptr::null_mut())
        } != 0;
        if !ok {
            continue;
        }
        let disk = u32::from_le_bytes(ext[8..12].try_into().unwrap());
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) };
        let mut label = [0u16; 128];
        unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                label.as_mut_ptr(),
                128,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        };
        out.push((Volume { letter, label: from_wide(&label), total, free }, disk));
    }
    out
}

/// GPU temperature, fan, power share and clocks straight from the display driver (WDDM 2.4+).
#[derive(Clone, Copy, Debug, Default)]
pub struct GpuPerf {
    pub temperature: Option<f32>,
    pub fan_rpm: Option<u32>,
    pub power_percent: Option<f32>,
    pub clock_mhz: Option<f32>,
    pub memory_clock_mhz: Option<f32>,
}

pub struct GpuPerfReader {
    adapters: Vec<(LUID, u32)>,
}

impl GpuPerfReader {
    pub fn new(gpus: &[GpuInfo]) -> Self {
        let mut adapters = Vec::new();
        for g in gpus {
            let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: g.luid, hAdapter: 0 };
            if unsafe { D3DKMTOpenAdapterFromLuid(&mut open) } == 0 {
                adapters.push((g.luid, open.hAdapter));
            }
        }
        Self { adapters }
    }

    pub fn read(&self, luid: LUID) -> GpuPerf {
        let Some(&(_, h)) = self.adapters.iter().find(|(l, _)| *l == luid) else { return GpuPerf::default() };
        let mut perf = D3DKMT_ADAPTER_PERFDATA::default();
        let q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: h,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&mut perf as *mut D3DKMT_ADAPTER_PERFDATA).cast::<c_void>(),
            PrivateDriverDataSize: std::mem::size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
        };
        let mut out = GpuPerf::default();
        if unsafe { D3DKMTQueryAdapterInfo(&q) } == 0 {
            if perf.Temperature > 0 && perf.Temperature < 1500 {
                out.temperature = Some(perf.Temperature as f32 / 10.0);
            }
            if perf.FanRPM > 0 {
                out.fan_rpm = Some(perf.FanRPM);
            }
            if perf.Power > 0 {
                out.power_percent = Some(perf.Power as f32 / 10.0);
            }
            if perf.MemoryFrequency > 0 {
                out.memory_clock_mhz = Some(perf.MemoryFrequency as f32 / 1e6);
            }
        }
        let mut node = D3DKMT_NODE_PERFDATA::default();
        let q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: h,
            Type: KMTQAITYPE_NODEPERFDATA,
            pPrivateDriverData: (&mut node as *mut D3DKMT_NODE_PERFDATA).cast::<c_void>(),
            PrivateDriverDataSize: std::mem::size_of::<D3DKMT_NODE_PERFDATA>() as u32,
        };
        if unsafe { D3DKMTQueryAdapterInfo(&q) } == 0 && node.Frequency > 0 {
            out.clock_mhz = Some(node.Frequency as f32 / 1e6);
        }
        out
    }
}

impl Drop for GpuPerfReader {
    fn drop(&mut self) {
        for (_, h) in &self.adapters {
            unsafe { D3DKMTCloseAdapter(h) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_from_part_numbers() {
        assert_eq!(Vendor::detect("NVIDIA GeForce RTX 3060"), Vendor::Nvidia);
        assert_eq!(Vendor::detect("AMD Ryzen 7 7700 8-Core Processor"), Vendor::Amd);
        assert_eq!(Vendor::detect("KF560C36-16"), Vendor::Kingston);
        assert_eq!(Vendor::detect("F5-6000J3038F16G"), Vendor::Named("G.Skill"));
        assert_eq!(Vendor::detect("Samsung SSD 980 PRO 1TB"), Vendor::Samsung);
        assert_eq!(Vendor::detect("CT1000P3SSD8"), Vendor::Named("Crucial"));
    }

    #[test]
    fn cpu_names_are_tidied() {
        assert_eq!(tidy_cpu_name("AMD Ryzen 7 7700 8-Core Processor           "), "AMD Ryzen 7 7700");
        assert_eq!(tidy_cpu_name("Intel(R) Core(TM) i7-12700K CPU @ 3.60GHz"), "Intel Core i7-12700K");
    }
}
