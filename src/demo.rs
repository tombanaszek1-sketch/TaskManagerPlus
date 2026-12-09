//! `--demo`: plausible, neutral data instead of this PC's hardware and processes.
//! Used for screenshots and for trying the interface; nothing is read from the system.

use crate::engine::*;
use crate::sys::hw::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

const GB: u64 = 1 << 30;
const MB: u64 = 1 << 20;

/// Smooth, repeatable "noise" from a few sines.
fn wave(t: f32, seed: f32) -> f32 {
    ((t * 0.21 + seed).sin() * 0.5 + (t * 0.53 + seed * 2.1).sin() * 0.3 + (t * 1.37 + seed * 3.7).sin() * 0.2) * 0.5 + 0.5
}

fn series(now: f32, seed: f32, base: f32, swing: f32) -> Series {
    Series((0..HISTORY).map(|i| (base + swing * wave(now - (HISTORY - 1 - i) as f32, seed)).clamp(0.0, 100.0)).collect())
}

fn hardware() -> Hardware {
    let disk = |index, model: &str, vendor, size, letter, used| DiskInfo {
        index,
        model: model.into(),
        vendor,
        size,
        bus: "NVMe",
        ssd: true,
        volumes: vec![Volume { letter, label: String::new(), total: size, free: size - used }],
    };
    let module = |slot: &str| MemoryModule {
        slot: slot.into(),
        vendor: Vendor::Kingston,
        manufacturer: "Kingston".into(),
        part: "KF556C40-16".into(),
        size: 16 * GB,
        speed: 5600,
        kind: "DDR5",
    };
    Hardware {
        cpu: CpuInfo {
            name: "AMD Ryzen 7 7700".into(),
            vendor: Vendor::Amd,
            cores: 8,
            logical: 16,
            base_mhz: 3800.0,
            core_affinity: Vec::new(),
            family: 0x19,
            model: 0x61,
        },
        gpus: vec![GpuInfo { name: "GeForce RTX 3060".into(), vendor: Vendor::Nvidia, luid: Default::default(), dedicated: 12 * GB, shared: 16 * GB }],
        modules: vec![module("DIMM A2"), module("DIMM B2")],
        board: Some(Board { manufacturer: "Micro-Star International".into(), product: "MAG B650 TOMAHAWK WIFI".into(), vendor: Vendor::Msi }),
        disks: vec![
            disk(0, "Samsung SSD 980 PRO 1TB", Vendor::Samsung, 1000 * GB, 'C', 412 * GB),
            disk(1, "CT2000P3SSD8", Vendor::Named("Crucial"), 2000 * GB, 'D', 1180 * GB),
        ],
        os: "Windows 11 24H2".into(),
    }
}

/// Well-known apps; icons are taken from the usual install folder when it exists on this PC.
const APPS: [(&str, &str, &str, f32, u64, f32, Category, u32); 12] = [
    ("Rocket League", "RocketLeague.exe", "", 34.0, 2900, 78.0, Category::App, 1),
    ("Discord", "Discord.exe", "%LOCALAPPDATA%\\Discord\\Update.exe", 2.4, 640, 1.5, Category::App, 6),
    ("Google Chrome", "chrome.exe", "%ProgramFiles%\\Google\\Chrome\\Application\\chrome.exe", 3.1, 1450, 0.8, Category::App, 18),
    ("Spotify", "Spotify.exe", "%APPDATA%\\Spotify\\Spotify.exe", 0.9, 380, 0.2, Category::App, 7),
    ("Steam", "steam.exe", "%ProgramFiles(x86)%\\Steam\\steam.exe", 0.6, 520, 0.4, Category::App, 9),
    ("OBS Studio", "obs64.exe", "%ProgramFiles%\\obs-studio\\bin\\64bit\\obs64.exe", 4.2, 610, 6.0, Category::App, 3),
    ("Windows Explorer", "explorer.exe", "%SystemRoot%\\explorer.exe", 0.4, 180, 0.0, Category::Windows, 1),
    ("Desktop Window Manager", "dwm.exe", "%SystemRoot%\\System32\\dwm.exe", 1.2, 140, 3.0, Category::Windows, 1),
    ("Antimalware Service Executable", "MsMpEng.exe", "", 0.7, 260, 0.0, Category::Windows, 1),
    ("NVIDIA Container", "NVDisplay.Container.exe", "", 0.3, 90, 0.0, Category::Background, 3),
    ("Windows Search", "SearchIndexer.exe", "%SystemRoot%\\System32\\SearchIndexer.exe", 0.5, 70, 0.0, Category::Windows, 2),
    ("Task Manager+", "TaskManagerPlus.exe", "", 0.1, 60, 0.0, Category::App, 1),
];

fn apps(t: f32, self_path: &Option<String>) -> Vec<AppGroup> {
    APPS.iter()
        .enumerate()
        .map(|(i, &(name, exe, path, cpu, mem, gpu, category, count))| {
            let k = 0.6 + 0.8 * wave(t, i as f32 * 1.7);
            let path = if exe == "TaskManagerPlus.exe" {
                self_path.clone()
            } else {
                Some(crate::sys::ffi::expand_env(path)).filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
            };
            let members = (0..count)
                .map(|j| Member {
                    pid: 4000 + i as u32 * 100 + j,
                    name: exe.into(),
                    cpu: cpu * k / count as f32,
                    memory: mem * MB / count as u64,
                    io: 0.0,
                    gpu: if j == 0 { gpu * k } else { 0.0 },
                    disk: 0.0,
                    net: 0.0,
                    threads: 12 + j * 3,
                    handles: 300 + j * 40,
                })
                .collect();
            AppGroup {
                root: 4000 + i as u32 * 100,
                name: name.into(),
                exe: exe.into(),
                path,
                company: None,
                category,
                critical: false,
                cpu: cpu * k,
                memory: mem * MB,
                io: (cpu * k) as f64 * 90_000.0,
                gpu: gpu * k,
                disk: (cpu * k) as f64 * 60_000.0,
                net: if name == "Discord" || name == "Rocket League" || name == "Google Chrome" { 180_000.0 * k as f64 } else { 0.0 },
                threads: 20 * count,
                handles: 600 * count,
                members,
            }
        })
        .collect()
}

pub fn snapshot(seq: u64, t: f32, hw: &Arc<Hardware>, self_path: &Option<String>) -> Snapshot {
    let cpu_hist = series(t, 0.3, 18.0, 30.0);
    let gpu_hist = series(t, 1.1, 55.0, 35.0);
    let mem_hist = series(t, 2.0, 52.0, 6.0);
    let load = *cpu_hist.0.last().unwrap();
    let temp_hist = Series(cpu_hist.0.iter().map(|l| 48.0 + l * 0.32).collect());
    let gpu = Gpu {
        info: hw.gpus[0].clone(),
        load: *gpu_hist.0.last().unwrap(),
        engines: vec![("3D".into(), *gpu_hist.0.last().unwrap()), ("Copy".into(), 4.0), ("VideoDecode".into(), 2.0), ("VideoEncode".into(), 11.0)],
        dedicated_used: (7.4 * GB as f64) as u64,
        shared_used: 410 * MB,
        perf: GpuPerf { temperature: Some(61.0 + gpu_hist.0.last().unwrap() * 0.08), fan_rpm: Some(1480), power_percent: Some(71.0), clock_mhz: Some(1867.0), memory_clock_mhz: Some(7501.0) },
        hist: gpu_hist,
    };
    let disks = hw
        .disks
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let h = series(t, 3.0 + i as f32, 2.0, if i == 0 { 14.0 } else { 4.0 });
            Disk {
                info: d.clone(),
                active: *h.0.last().unwrap(),
                read: 18.0 * MB as f64 * wave(t, 4.0 + i as f32) as f64,
                write: 6.0 * MB as f64 * wave(t, 5.0 + i as f32) as f64,
                latency_ms: 0.2,
                temp: Some(if i == 0 { 44.0 } else { 38.0 }),
                hist: h,
            }
        })
        .collect();
    let rx_hist = Series((0..HISTORY).map(|i| 2_400_000.0 * wave(t - (HISTORY - 1 - i) as f32, 6.0)).collect());
    let tx_hist = Series((0..HISTORY).map(|i| 600_000.0 * wave(t - (HISTORY - 1 - i) as f32, 7.0)).collect());
    let net = Net {
        index: 1,
        name: "Ethernet".into(),
        description: "Intel Ethernet Controller I225-V".into(),
        vendor: Vendor::Intel,
        wifi: false,
        link_bps: 2_500_000_000,
        rx: *rx_hist.0.last().unwrap() as f64,
        tx: *tx_hist.0.last().unwrap() as f64,
        ip: Some("192.168.1.50".into()),
        rx_hist,
        tx_hist,
    };
    let total = 32 * GB;
    let used = (total as f32 * mem_hist.0.last().unwrap() / 100.0) as u64;
    Snapshot {
        seq,
        hw: hw.clone(),
        cpu: Cpu {
            load,
            cores: (0..16).map(|c| (load * (0.4 + 1.2 * wave(t, c as f32))).min(100.0)).collect(),
            clock_mhz: Some(4950.0 + 200.0 * wave(t, 9.0)),
            temp: temp_hist.0.last().copied(),
            temps: vec![("CCD 1".into(), temp_hist.0.last().unwrap() - 3.0)],
            power: Some(38.0 + load * 0.7),
            hist: cpu_hist,
            temp_hist,
        },
        memory: Memory {
            total,
            used,
            available: total - used,
            cached: 9 * GB,
            commit: used + 4 * GB,
            commit_limit: total + 8 * GB,
            hist: mem_hist,
        },
        gpus: vec![gpu],
        disks,
        nets: vec![net],
        apps: apps(t, self_path),
        processes: 248,
        threads: 3_412,
        handles: 118_904,
        uptime: Duration::from_secs(3 * 3600 + 42 * 60),
        sensors: SensorState::Active,
        elevated: true,
        tracing: true,
        fps: Some(("Rocket League".into(), 236.0 + 20.0 * wave(t, 8.0))),
        tick_cost: Duration::from_micros(2_400),
    }
}

/// Publishes a new demo snapshot every second.
pub fn run(publish: impl Fn(Snapshot)) {
    let hw = Arc::new(hardware());
    let self_path = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_string());
    let start = Instant::now();
    for seq in 1.. {
        publish(snapshot(seq, 200.0 + start.elapsed().as_secs_f32(), &hw, &self_path));
        std::thread::sleep(Duration::from_secs(1));
    }
}
