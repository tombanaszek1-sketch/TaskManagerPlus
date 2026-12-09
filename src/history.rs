//! Minute averages and the heaviest apps of each minute, kept in SQLite for 30 days.

use rusqlite::{Connection, params};
use std::path::PathBuf;
use std::sync::Mutex;

const RETENTION_DAYS: i64 = 30;

#[derive(Clone, Copy, Default, Debug)]
pub struct Minute {
    /// Unix seconds at the start of the minute.
    pub ts: i64,
    pub cpu: f32,
    pub gpu: f32,
    pub memory: f32,
    pub disk: f32,
    pub net: f64,
    pub cpu_temp: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct TopApp {
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("TaskManagerPlus").join("history-v2.db"))
}

fn open() -> rusqlite::Result<Connection> {
    let p = path().ok_or(rusqlite::Error::InvalidPath("LOCALAPPDATA".into()))?;
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let db = Connection::open(p)?;
    db.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE IF NOT EXISTS minutes(ts INTEGER PRIMARY KEY, cpu REAL, gpu REAL, mem REAL, disk REAL, net REAL, cpu_temp REAL);
         CREATE TABLE IF NOT EXISTS top(ts INTEGER, name TEXT, cpu REAL, mem INTEGER);
         CREATE INDEX IF NOT EXISTS top_ts ON top(ts);",
    )?;
    Ok(db)
}

fn db() -> &'static Mutex<Option<Connection>> {
    static DB: std::sync::OnceLock<Mutex<Option<Connection>>> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let c = open().ok();
        if let Some(c) = &c {
            let cutoff = now() - RETENTION_DAYS * 86400;
            let _ = c.execute("DELETE FROM minutes WHERE ts < ?1", [cutoff]);
            let _ = c.execute("DELETE FROM top WHERE ts < ?1", [cutoff]);
        }
        Mutex::new(c)
    })
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Writes one minute. Errors only mean a gap in the history.
pub fn write(m: &Minute, top: &[TopApp]) {
    let guard = db().lock().unwrap();
    let Some(c) = guard.as_ref() else { return };
    let _ = c.execute(
        "INSERT OR REPLACE INTO minutes VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![m.ts, m.cpu, m.gpu, m.memory, m.disk, m.net, m.cpu_temp],
    );
    for t in top {
        let _ = c.execute("INSERT INTO top VALUES (?1, ?2, ?3, ?4)", params![m.ts, t.name, t.cpu, t.memory as i64]);
    }
}

/// Minutes since `from`, averaged into at most `points` buckets.
pub fn range(from: i64, points: usize) -> Vec<Minute> {
    let guard = db().lock().unwrap();
    let Some(c) = guard.as_ref() else { return Vec::new() };
    let span = (now() - from).max(60);
    let bucket = (span / points.max(1) as i64).max(60);
    let Ok(mut q) = c.prepare(
        "SELECT (ts / ?2) * ?2 AS b, AVG(cpu), AVG(gpu), AVG(mem), AVG(disk), AVG(net), AVG(cpu_temp)
         FROM minutes WHERE ts >= ?1 GROUP BY b ORDER BY b",
    ) else {
        return Vec::new();
    };
    q.query_map(params![from, bucket], |r| {
        Ok(Minute {
            ts: r.get(0)?,
            cpu: r.get::<_, f64>(1)? as f32,
            gpu: r.get::<_, f64>(2)? as f32,
            memory: r.get::<_, f64>(3)? as f32,
            disk: r.get::<_, f64>(4)? as f32,
            net: r.get(5)?,
            cpu_temp: r.get::<_, Option<f64>>(6)?.map(|t| t as f32),
        })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

/// Apps that used the most CPU on average since `from`, with their peak memory.
pub fn heaviest(from: i64, limit: usize) -> Vec<TopApp> {
    let guard = db().lock().unwrap();
    let Some(c) = guard.as_ref() else { return Vec::new() };
    let minutes: f64 = c.query_row("SELECT COUNT(*) FROM minutes WHERE ts >= ?1", [from], |r| r.get::<_, i64>(0)).unwrap_or(1).max(1) as f64;
    let Ok(mut q) = c.prepare("SELECT name, SUM(cpu), MAX(mem) FROM top WHERE ts >= ?1 GROUP BY name ORDER BY SUM(cpu) DESC LIMIT ?2") else {
        return Vec::new();
    };
    q.query_map(params![from, limit as i64], |r| {
        Ok(TopApp { name: r.get(0)?, cpu: (r.get::<_, f64>(1)? / minutes) as f32, memory: r.get::<_, i64>(2)? as u64 })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

/// Writes every minute since `from` as CSV into Documents and returns the file.
pub fn export_csv(from: i64) -> std::io::Result<PathBuf> {
    let rows = range(from, usize::MAX / 2);
    let dir = std::env::var_os("USERPROFILE").map(|d| PathBuf::from(d).join("Documents")).unwrap_or_else(std::env::temp_dir);
    let file = dir.join(format!("TaskManagerPlus-history-{}.csv", now()));
    let mut text = String::from("unix_time,cpu_percent,gpu_percent,memory_percent,disk_percent,network_bytes_per_s,cpu_temp_c\n");
    for m in rows {
        text.push_str(&format!(
            "{},{:.1},{:.1},{:.1},{:.1},{:.0},{}\n",
            m.ts,
            m.cpu,
            m.gpu,
            m.memory,
            m.disk,
            m.net,
            m.cpu_temp.map_or(String::new(), |t| format!("{t:.0}"))
        ));
    }
    std::fs::write(&file, text)?;
    Ok(file)
}

/// Collects samples and hands out one `Minute` when the wall-clock minute changes.
#[derive(Default)]
pub struct Aggregator {
    minute: i64,
    n: u32,
    sum: Minute,
    temp_n: u32,
    temp: f32,
    apps: std::collections::HashMap<String, (f32, u64)>,
}

impl Aggregator {
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, cpu: f32, gpu: f32, memory: f32, disk: f32, net: f64, cpu_temp: Option<f32>, apps: impl Iterator<Item = (String, f32, u64)>) -> Option<(Minute, Vec<TopApp>)> {
        let minute = now() / 60 * 60;
        let mut done = None;
        if self.minute != 0 && minute != self.minute && self.n > 0 {
            let n = self.n as f32;
            let m = Minute {
                ts: self.minute,
                cpu: self.sum.cpu / n,
                gpu: self.sum.gpu / n,
                memory: self.sum.memory / n,
                disk: self.sum.disk / n,
                net: self.sum.net / self.n as f64,
                cpu_temp: (self.temp_n > 0).then(|| self.temp / self.temp_n as f32),
            };
            let mut top: Vec<TopApp> = self.apps.drain().map(|(name, (c, mem))| TopApp { name, cpu: c / n, memory: mem }).collect();
            top.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
            top.truncate(5);
            done = Some((m, top));
            *self = Aggregator::default();
        }
        self.minute = minute;
        self.n += 1;
        self.sum.cpu += cpu;
        self.sum.gpu += gpu;
        self.sum.memory += memory;
        self.sum.disk += disk;
        self.sum.net += net;
        if let Some(t) = cpu_temp {
            self.temp += t;
            self.temp_n += 1;
        }
        for (name, c, mem) in apps {
            let e = self.apps.entry(name).or_default();
            e.0 += c;
            e.1 = e.1.max(mem);
        }
        done
    }
}
