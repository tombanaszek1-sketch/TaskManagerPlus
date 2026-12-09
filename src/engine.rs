//! Background sampler. One thread collects everything once per tick and publishes an immutable snapshot;
//! the UI only reads the latest snapshot and repaints when a new one arrives.

use crate::sys::hw::{DiskInfo, GpuInfo, GpuPerf, GpuPerfReader, Hardware, Vendor};
use crate::sys::{driver, ffi, net, pdh::Pdh, process, sensors};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const HISTORY: usize = 120;

#[derive(Clone, Default)]
pub struct Series(pub Vec<f32>);

impl Series {
    fn push(&mut self, v: f32) {
        if self.0.len() >= HISTORY {
            self.0.remove(0);
        }
        self.0.push(v);
    }
}

#[derive(Clone, Default)]
pub struct Cpu {
    pub load: f32,
    pub cores: Vec<f32>,
    pub clock_mhz: Option<f32>,
    pub temp: Option<f32>,
    pub temps: Vec<(String, f32)>,
    pub power: Option<f32>,
    pub hist: Series,
    pub temp_hist: Series,
}

#[derive(Clone, Default)]
pub struct Memory {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub cached: u64,
    pub commit: u64,
    pub commit_limit: u64,
    pub hist: Series,
}

#[derive(Clone)]
pub struct Gpu {
    pub info: GpuInfo,
    pub load: f32,
    pub engines: Vec<(String, f32)>,
    pub dedicated_used: u64,
    pub shared_used: u64,
    pub perf: GpuPerf,
    pub hist: Series,
}

#[derive(Clone)]
pub struct Disk {
    pub info: DiskInfo,
    pub active: f32,
    pub read: f64,
    pub write: f64,
    pub latency_ms: f32,
    pub temp: Option<f32>,
    pub hist: Series,
}

#[derive(Clone)]
pub struct Net {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub vendor: Vendor,
    pub wifi: bool,
    pub link_bps: u64,
    pub rx: f64,
    pub tx: f64,
    pub ip: Option<String>,
    pub rx_hist: Series,
    pub tx_hist: Series,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    App,
    Background,
    Windows,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
    pub io: f64,
    pub gpu: f32,
    pub disk: f64,
    pub net: f64,
    pub threads: u32,
    pub handles: u32,
}

#[derive(Clone, Debug)]
pub struct AppGroup {
    pub root: u32,
    pub name: String,
    pub exe: String,
    pub path: Option<String>,
    pub company: Option<String>,
    pub category: Category,
    pub critical: bool,
    pub cpu: f32,
    pub memory: u64,
    pub io: f64,
    pub gpu: f32,
    pub disk: f64,
    pub net: f64,
    pub threads: u32,
    pub handles: u32,
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SensorState {
    Active,
    NotInstalled,
    Installing,
    NeedsAdmin,
    Unsupported,
    Failed(String),
}

#[derive(Clone)]
pub struct Snapshot {
    pub seq: u64,
    pub hw: Arc<Hardware>,
    pub cpu: Cpu,
    pub memory: Memory,
    pub gpus: Vec<Gpu>,
    pub disks: Vec<Disk>,
    pub nets: Vec<Net>,
    pub apps: Vec<AppGroup>,
    pub processes: usize,
    pub threads: u32,
    pub handles: u32,
    pub uptime: Duration,
    pub sensors: SensorState,
    pub elevated: bool,
    /// Per-process network and disk bytes come from the kernel trace.
    pub tracing: bool,
    /// Frame rate of the app in the foreground, when it renders with DirectX.
    pub fps: Option<(String, f32)>,
    /// How long the last tick took to collect, for the settings page.
    pub tick_cost: Duration,
}

pub enum Command {
    Interval(Duration),
    InstallDriver,
    DriverResult(Result<(), String>),
}

type Latest = Arc<Mutex<Option<Arc<Snapshot>>>>;

pub struct Engine {
    latest: Latest,
    repaint: Arc<Mutex<Option<eframe::egui::Context>>>,
    tx: Sender<Command>,
}

impl Engine {
    /// Starts sampling right away on its own thread; the window can open before the first snapshot exists.
    pub fn start(interval: Duration, auto_driver: bool) -> Engine {
        let latest: Latest = Arc::new(Mutex::new(None));
        let repaint: Arc<Mutex<Option<eframe::egui::Context>>> = Arc::new(Mutex::new(None));
        let (tx, rx) = channel();

        let (l, r, self_tx) = (latest.clone(), repaint.clone(), tx.clone());
        std::thread::Builder::new()
            .name("sampler".into())
            .spawn(move || {
                let mut sampler = Sampler::new(Arc::new(Hardware::detect()));
                // A first tick only primes the CPU and I/O deltas; publish the second, 250 ms later.
                sampler.tick();
                std::thread::sleep(Duration::from_millis(250));
                publish(&l, &r, sampler.tick());
                run(sampler, interval, rx, self_tx, l, r)
            })
            .expect("sampler thread");

        if auto_driver && driver::bundled() && !sensors::driver_installed() && ffi::is_elevated() {
            let _ = tx.send(Command::InstallDriver);
        }
        Engine { latest, repaint, tx }
    }

    /// Neutral sample data instead of this PC (`--demo`), for screenshots and a first look.
    pub fn start_demo() -> Engine {
        let latest: Latest = Arc::new(Mutex::new(None));
        let repaint: Arc<Mutex<Option<eframe::egui::Context>>> = Arc::new(Mutex::new(None));
        let (tx, _rx) = channel();
        let (l, r) = (latest.clone(), repaint.clone());
        std::thread::Builder::new()
            .name("sampler".into())
            .spawn(move || crate::demo::run(|s| publish(&l, &r, s)))
            .expect("demo thread");
        Engine { latest, repaint, tx }
    }

    pub fn latest(&self) -> Option<Arc<Snapshot>> {
        self.latest.lock().unwrap().clone()
    }

    pub fn set_context(&self, ctx: eframe::egui::Context) {
        *self.repaint.lock().unwrap() = Some(ctx);
    }

    pub fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }
}

fn publish(latest: &Latest, repaint: &Mutex<Option<eframe::egui::Context>>, snap: Snapshot) {
    *latest.lock().unwrap() = Some(Arc::new(snap));
    if let Some(ctx) = repaint.lock().unwrap().as_ref() {
        ctx.request_repaint();
    }
}

fn run(
    mut sampler: Sampler,
    mut interval: Duration,
    rx: Receiver<Command>,
    self_tx: Sender<Command>,
    latest: Latest,
    repaint: Arc<Mutex<Option<eframe::egui::Context>>>,
) {
    let mut next = Instant::now() + interval;
    loop {
        let wait = next.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok(Command::Interval(d)) => {
                interval = d;
                next = Instant::now() + d.min(Duration::from_millis(250));
                continue;
            }
            Ok(Command::InstallDriver) => {
                sampler.sensor_state = SensorState::Installing;
                let tx = self_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Command::DriverResult(driver::install()));
                });
                continue;
            }
            Ok(Command::DriverResult(r)) => {
                match r {
                    Ok(()) => sampler.open_sensors(),
                    Err(e) => sampler.sensor_state = SensorState::Failed(e),
                }
                continue;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        next += interval;
        if next < Instant::now() {
            next = Instant::now() + interval;
        }
        publish(&latest, &repaint, sampler.tick());
    }
}

const CPU_UTILITY: &str = "\\Processor Information(*)\\% Processor Utility";
const CPU_TIME: &str = "\\Processor Information(*)\\% Processor Time";
const CPU_PERF: &str = "\\Processor Information(_Total)\\% Processor Performance";
const GPU_ENGINE: &str = "\\GPU Engine(*)\\Utilization Percentage";
const GPU_DEDICATED: &str = "\\GPU Adapter Memory(*)\\Dedicated Usage";
const GPU_SHARED: &str = "\\GPU Adapter Memory(*)\\Shared Usage";
const DISK_IDLE: &str = "\\PhysicalDisk(*)\\% Idle Time";
const DISK_READ: &str = "\\PhysicalDisk(*)\\Disk Read Bytes/sec";
const DISK_WRITE: &str = "\\PhysicalDisk(*)\\Disk Write Bytes/sec";
const DISK_LATENCY: &str = "\\PhysicalDisk(*)\\Avg. Disk sec/Transfer";

#[derive(Clone)]
struct Facts {
    path: Option<String>,
    description: Option<String>,
    company: Option<String>,
}

struct Sampler {
    hw: Arc<Hardware>,
    pdh: Pdh,
    cpu_load_path: &'static str,
    reader: process::ProcessReader,
    prev: HashMap<(u32, i64), (i64, i64)>,
    facts: HashMap<(u32, i64), Facts>,
    descriptions: HashMap<String, (Option<String>, Option<String>)>,
    last: Instant,
    gpu_perf: GpuPerfReader,
    cpu_sensor: Option<sensors::CpuSensorReader>,
    sensor_state: SensorState,
    disk_handles: Vec<(u32, ffi::Owned)>,
    disk_temps: HashMap<u32, f32>,
    net_prev: HashMap<u32, (u64, u64)>,
    ips: HashMap<u32, String>,
    seq: u64,
    cpu: Cpu,
    memory: Memory,
    gpu_hist: Vec<Series>,
    disk_hist: HashMap<u32, Series>,
    net_hist: HashMap<u32, (Series, Series)>,
    elevated: bool,
    trace: Option<crate::sys::etw::Trace>,
    history: crate::history::Aggregator,
    presents: Option<crate::sys::fps::Presents>,
}

impl Sampler {
    fn new(hw: Arc<Hardware>) -> Sampler {
        let mut pdh = Pdh::new();
        let cpu_load_path = if pdh.add(CPU_UTILITY) { CPU_UTILITY } else { CPU_TIME };
        if cpu_load_path == CPU_TIME {
            pdh.add(CPU_TIME);
        }
        for p in [CPU_PERF, GPU_ENGINE, GPU_DEDICATED, GPU_SHARED, DISK_IDLE, DISK_READ, DISK_WRITE, DISK_LATENCY] {
            pdh.add(p);
        }
        pdh.collect();
        let disk_handles = hw.disks.iter().map(|d| (d.index, crate::sys::hw::open_disk(d.index))).filter(|(_, h)| h.valid()).collect();
        let mut s = Sampler {
            gpu_perf: GpuPerfReader::new(&hw.gpus),
            gpu_hist: vec![Series::default(); hw.gpus.len()],
            hw,
            pdh,
            cpu_load_path,
            reader: process::ProcessReader::default(),
            prev: HashMap::new(),
            facts: HashMap::new(),
            descriptions: HashMap::new(),
            last: Instant::now(),
            cpu_sensor: None,
            sensor_state: SensorState::NotInstalled,
            disk_handles,
            disk_temps: HashMap::new(),
            net_prev: HashMap::new(),
            ips: HashMap::new(),
            seq: 0,
            cpu: Cpu::default(),
            memory: Memory::default(),
            disk_hist: HashMap::new(),
            net_hist: HashMap::new(),
            elevated: ffi::is_elevated(),
            trace: None,
            history: crate::history::Aggregator::default(),
            presents: None,
        };
        if s.elevated {
            s.trace = crate::sys::etw::Trace::start().ok();
            s.presents = crate::sys::fps::Presents::start().ok();
        }
        s.open_sensors();
        s
    }

    fn open_sensors(&mut self) {
        self.cpu_sensor = None;
        self.sensor_state = if !sensors::driver_installed() {
            SensorState::NotInstalled
        } else if !self.elevated {
            SensorState::NeedsAdmin
        } else {
            match sensors::CpuSensorReader::open(&self.hw.cpu) {
                Some(r) => {
                    self.cpu_sensor = Some(r);
                    SensorState::Active
                }
                None => SensorState::Unsupported,
            }
        };
    }

    fn tick(&mut self) -> Snapshot {
        let started = Instant::now();
        let dt = started.duration_since(self.last).as_secs_f64().max(0.001);
        self.last = started;
        self.seq += 1;
        self.pdh.collect();

        // CPU
        let mut cores: Vec<((u32, u32), f32)> = Vec::new();
        let mut total = 0.0f32;
        self.pdh.each(self.cpu_load_path, |inst, v| {
            let v = v.clamp(0.0, 100.0) as f32;
            if inst == "_Total" {
                total = v;
            } else if let Some((g, i)) = inst.split_once(',')
                && let (Ok(g), Ok(i)) = (g.parse(), i.parse())
            {
                cores.push(((g, i), v));
            }
        });
        cores.sort_by_key(|c| c.0);
        self.cpu.load = total;
        self.cpu.cores = cores.into_iter().map(|c| c.1).collect();
        self.cpu.clock_mhz = self.pdh.value(CPU_PERF).filter(|_| self.hw.cpu.base_mhz > 0.0).map(|p| (p as f32) * self.hw.cpu.base_mhz / 100.0);
        if let Some(sensor) = self.cpu_sensor.as_mut() {
            let s = sensor.read();
            self.cpu.temp = s.package;
            self.cpu.temps = s.parts;
            self.cpu.power = s.power_watts;
        }
        self.cpu.hist.push(total);
        if let Some(t) = self.cpu.temp {
            self.cpu.temp_hist.push(t);
        }

        // Memory
        let mut ms = ffi::MEMORYSTATUSEX { dwLength: std::mem::size_of::<ffi::MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe { ffi::GlobalMemoryStatusEx(&mut ms) };
        let mut pi = ffi::PERFORMANCE_INFORMATION { cb: std::mem::size_of::<ffi::PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        unsafe { ffi::K32GetPerformanceInfo(&mut pi, pi.cb) };
        let page = pi.PageSize.max(1) as u64;
        self.memory.total = ms.ullTotalPhys;
        self.memory.available = ms.ullAvailPhys;
        self.memory.used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
        self.memory.cached = pi.SystemCache as u64 * page;
        self.memory.commit = pi.CommitTotal as u64 * page;
        self.memory.commit_limit = pi.CommitLimit as u64 * page;
        self.memory.hist.push(if ms.ullTotalPhys > 0 { self.memory.used as f32 / ms.ullTotalPhys as f32 * 100.0 } else { 0.0 });

        // GPU engines, per adapter and per process
        let mut adapter_engines: HashMap<(u32, String), f32> = HashMap::new();
        let mut proc_engines: HashMap<(u32, u32, String), f32> = HashMap::new();
        self.pdh.each(GPU_ENGINE, |inst, v| {
            if let Some((pid, luid, engine)) = parse_gpu_engine(inst) {
                let v = v as f32;
                *adapter_engines.entry((luid, engine.to_string())).or_default() += v;
                *proc_engines.entry((pid, luid, engine.to_string())).or_default() += v;
            }
        });
        let mut ded: HashMap<u32, u64> = HashMap::new();
        let mut shared: HashMap<u32, u64> = HashMap::new();
        self.pdh.each(GPU_DEDICATED, |inst, v| {
            if let Some(l) = parse_luid(inst) {
                *ded.entry(l).or_default() += v as u64;
            }
        });
        self.pdh.each(GPU_SHARED, |inst, v| {
            if let Some(l) = parse_luid(inst) {
                *shared.entry(l).or_default() += v as u64;
            }
        });
        let mut gpus = Vec::with_capacity(self.hw.gpus.len());
        for (i, info) in self.hw.gpus.iter().enumerate() {
            let low = info.luid.LowPart;
            let mut engines: Vec<(String, f32)> =
                adapter_engines.iter().filter(|((l, _), _)| *l == low).map(|((_, e), v)| (e.clone(), v.min(100.0))).collect();
            engines.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let load = engines.iter().map(|e| e.1).fold(0.0, f32::max);
            self.gpu_hist[i].push(load);
            gpus.push(Gpu {
                info: info.clone(),
                load,
                engines,
                dedicated_used: ded.get(&low).copied().unwrap_or(0),
                shared_used: shared.get(&low).copied().unwrap_or(0),
                perf: self.gpu_perf.read(info.luid),
                hist: self.gpu_hist[i].clone(),
            });
        }
        let mut proc_gpu: HashMap<u32, f32> = HashMap::new();
        for ((pid, _, _), v) in proc_engines {
            let e = proc_gpu.entry(pid).or_default();
            *e = e.max(v.min(100.0));
        }

        // Disks
        let mut idle = HashMap::new();
        let mut read = HashMap::new();
        let mut write = HashMap::new();
        let mut latency = HashMap::new();
        for (path, map) in [(DISK_IDLE, &mut idle), (DISK_READ, &mut read), (DISK_WRITE, &mut write), (DISK_LATENCY, &mut latency)] {
            self.pdh.each(path, |inst, v| {
                if let Some(Ok(i)) = inst.split(' ').next().map(str::parse::<u32>) {
                    map.insert(i, v);
                }
            });
        }
        if self.seq % 5 == 1 {
            for (index, h) in &self.disk_handles {
                if let Some(t) = crate::sys::hw::disk_temperature(h.0) {
                    self.disk_temps.insert(*index, t);
                }
            }
        }
        let mut disks = Vec::new();
        for info in &self.hw.disks {
            let active = (100.0 - idle.get(&info.index).copied().unwrap_or(100.0)).clamp(0.0, 100.0) as f32;
            let hist = self.disk_hist.entry(info.index).or_default();
            hist.push(active);
            disks.push(Disk {
                info: info.clone(),
                active,
                read: read.get(&info.index).copied().unwrap_or(0.0),
                write: write.get(&info.index).copied().unwrap_or(0.0),
                latency_ms: (latency.get(&info.index).copied().unwrap_or(0.0) * 1000.0) as f32,
                temp: self.disk_temps.get(&info.index).copied(),
                hist: hist.clone(),
            });
        }

        // Network
        if self.seq % 10 == 1 {
            self.ips = net::ipv4_addresses().into_iter().collect();
        }
        let mut nets = Vec::new();
        for a in net::adapters().into_iter().filter(|a| a.connected) {
            let (rx, tx) = match self.net_prev.insert(a.index, (a.rx_bytes, a.tx_bytes)) {
                Some((prx, ptx)) => (a.rx_bytes.saturating_sub(prx) as f64 / dt, a.tx_bytes.saturating_sub(ptx) as f64 / dt),
                None => (0.0, 0.0),
            };
            let (rh, th) = self.net_hist.entry(a.index).or_default();
            rh.push(rx as f32);
            th.push(tx as f32);
            nets.push(Net {
                vendor: Vendor::detect(&a.description),
                index: a.index,
                name: a.name,
                description: a.description,
                wifi: a.wifi,
                link_bps: a.link_bps,
                rx,
                tx,
                ip: self.ips.get(&a.index).cloned(),
                rx_hist: rh.clone(),
                tx_hist: th.clone(),
            });
        }

        // Processes
        let raw = self.reader.read();
        let traced = self.trace.as_ref().map(|t| t.take()).unwrap_or_default();
        let windows = process::window_pids();
        let logical = self.hw.cpu.logical.max(1) as f64;
        let mut seen = HashSet::with_capacity(raw.len());
        let (mut threads, mut handles) = (0u32, 0u32);
        for p in &raw {
            seen.insert((p.pid, p.create_time));
            threads += p.threads;
            handles += p.handles;
            if !self.facts.contains_key(&(p.pid, p.create_time)) {
                let path = if p.pid <= 4 { None } else { process::image_path(p.pid) };
                let (description, company) = match &path {
                    Some(pp) => self.descriptions.entry(pp.to_lowercase()).or_insert_with(|| process::version_strings(pp)).clone(),
                    None => (None, None),
                };
                self.facts.insert((p.pid, p.create_time), Facts { path, description, company });
            }
        }
        self.facts.retain(|k, _| seen.contains(k));

        let nodes: Vec<process::Node> = raw
            .iter()
            .map(|p| {
                let path = self.facts.get(&(p.pid, p.create_time)).and_then(|f| f.path.as_deref());
                process::Node {
                    pid: p.pid,
                    parent: p.parent,
                    create_time: p.create_time,
                    name: &p.name,
                    path,
                    windows: process::is_windows(p.pid, &p.name, path),
                }
            })
            .collect();
        let roots = process::group_roots(&nodes);
        let mut groups: HashMap<u32, AppGroup> = HashMap::new();
        let mut next_prev = HashMap::with_capacity(raw.len());
        for p in &raw {
            if p.pid == 0 {
                continue;
            }
            let key = (p.pid, p.create_time);
            let (cpu, io) = match self.prev.get(&key) {
                Some(&(t, io)) => (
                    ((p.cpu_time - t).max(0) as f64 / (dt * 1e7 * logical) * 100.0).min(100.0) as f32,
                    (p.io_bytes - io).max(0) as f64 / dt,
                ),
                None => (0.0, 0.0),
            };
            next_prev.insert(key, (p.cpu_time, p.io_bytes));
            let member = Member {
                pid: p.pid,
                name: p.name.clone(),
                cpu,
                memory: p.private_bytes,
                io,
                gpu: proc_gpu.get(&p.pid).copied().unwrap_or(0.0),
                disk: traced.get(&p.pid).map_or(0.0, |t| (t.disk_read + t.disk_write) as f64 / dt),
                net: traced.get(&p.pid).map_or(0.0, |t| (t.net_rx + t.net_tx) as f64 / dt),
                threads: p.threads,
                handles: p.handles,
            };
            let root = roots.get(&p.pid).copied().unwrap_or(p.pid);
            let g = groups.entry(root).or_insert_with(|| {
                let rp = raw.iter().find(|r| r.pid == root).unwrap_or(p);
                let f = self.facts.get(&(rp.pid, rp.create_time)).cloned().unwrap_or(Facts { path: None, description: None, company: None });
                let windows = process::is_windows(rp.pid, &rp.name, f.path.as_deref());
                AppGroup {
                    root,
                    name: display_name(&rp.name, f.description.as_deref()),
                    exe: rp.name.clone(),
                    critical: process::is_critical(rp.pid, &rp.name, f.path.as_deref()),
                    path: f.path,
                    company: f.company,
                    category: if windows { Category::Windows } else { Category::Background },
                    cpu: 0.0,
                    memory: 0,
                    io: 0.0,
                    gpu: 0.0,
                    disk: 0.0,
                    net: 0.0,
                    threads: 0,
                    handles: 0,
                    members: Vec::new(),
                }
            });
            if windows.contains(&p.pid) && g.category != Category::Windows {
                g.category = Category::App;
            }
            g.cpu += member.cpu;
            g.memory += member.memory;
            g.io += member.io;
            g.disk += member.disk;
            g.net += member.net;
            g.gpu = g.gpu.max(member.gpu);
            g.threads += member.threads;
            g.handles += member.handles;
            g.members.push(member);
        }
        self.prev = next_prev;
        let mut apps: Vec<AppGroup> = groups.into_values().collect();
        for g in &mut apps {
            g.cpu = g.cpu.min(100.0);
            // Memory changes slowly, so child rows do not jump around like they would by CPU.
            g.members.sort_by(|a, b| b.memory.cmp(&a.memory).then(a.pid.cmp(&b.pid)));
        }

        // Frame rate of the foreground app: the busiest presenting process in its group.
        let fps = self.presents.as_ref().and_then(|pr| {
            let counts = pr.take();
            let fg = crate::sys::fps::foreground_pid();
            let group = apps.iter().find(|a| a.members.iter().any(|m| m.pid == fg))?;
            let frames = group.members.iter().filter_map(|m| counts.get(&m.pid)).copied().max()?;
            Some((group.name.clone(), frames as f32 / dt as f32))
        });

        // One row per minute for the history page.
        let disk_max = disks.iter().map(|d| d.active).fold(0.0, f32::max);
        let net_sum: f64 = nets.iter().map(|n| n.rx + n.tx).sum();
        let mem_pct = self.memory.hist.0.last().copied().unwrap_or(0.0);
        let gpu_load = gpus.first().map_or(0.0, |g| g.load);
        let heavy = apps.iter().filter(|a| a.root > 4 && (a.cpu > 0.2 || a.memory > 256 << 20)).map(|a| (a.name.clone(), a.cpu, a.memory));
        if let Some((minute, top)) = self.history.add(self.cpu.load, gpu_load, mem_pct, disk_max, net_sum, self.cpu.temp, heavy) {
            crate::history::write(&minute, &top);
        }

        Snapshot {
            seq: self.seq,
            hw: self.hw.clone(),
            cpu: self.cpu.clone(),
            memory: self.memory.clone(),
            gpus,
            disks,
            nets,
            apps,
            processes: raw.len(),
            threads,
            handles,
            uptime: Duration::from_millis(unsafe { ffi::GetTickCount64() }),
            sensors: self.sensor_state.clone(),
            elevated: self.elevated,
            tracing: self.trace.is_some(),
            fps,
            tick_cost: started.elapsed(),
        }
    }
}

fn display_name(exe: &str, description: Option<&str>) -> String {
    match description {
        Some(d) if d.len() > 1 && !d.eq_ignore_ascii_case(exe) => d.to_string(),
        _ => exe.strip_suffix(".exe").or_else(|| exe.strip_suffix(".EXE")).unwrap_or(exe).to_string(),
    }
}

/// "pid_1234_luid_0x00000000_0x0000D1F5_phys_0_eng_0_engtype_3D" -> (1234, 0xD1F5, "3D")
fn parse_gpu_engine(inst: &str) -> Option<(u32, u32, &str)> {
    let rest = inst.strip_prefix("pid_")?;
    let (pid, rest) = rest.split_once('_')?;
    let luid = parse_luid(rest)?;
    let engine = inst.rsplit_once("engtype_")?.1;
    Some((pid.parse().ok()?, luid, if engine.is_empty() { "Other" } else { engine }))
}

/// Low part of the adapter LUID in "...luid_0x00000000_0x0000D1F5..."
fn parse_luid(inst: &str) -> Option<u32> {
    let i = inst.find("luid_")?;
    let mut parts = inst[i + 5..].split('_');
    parts.next()?;
    let low = parts.next()?.trim_start_matches("0x");
    u32::from_str_radix(low, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gpu_instances() {
        assert_eq!(parse_gpu_engine("pid_1234_luid_0x00000000_0x0000D1F5_phys_0_eng_3_engtype_VideoDecode"), Some((1234, 0xD1F5, "VideoDecode")));
        assert_eq!(parse_luid("luid_0x00000000_0x0001A2B3_phys_0"), Some(0x1A2B3));
        assert_eq!(display_name("chrome.exe", Some("Google Chrome")), "Google Chrome");
        assert_eq!(display_name("foo.exe", None), "foo");
    }
}
