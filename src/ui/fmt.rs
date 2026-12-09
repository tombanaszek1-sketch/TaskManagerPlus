//! One number format across the app.

use std::time::Duration;

pub fn bytes(b: u64) -> String {
    let b = b as f64;
    const K: f64 = 1024.0;
    if b < K * K {
        format!("{:.0} KB", b / K)
    } else if b < K * K * K {
        format!("{:.0} MB", b / (K * K))
    } else if b < K * K * K * K {
        format!("{:.1} GB", b / (K * K * K))
    } else {
        format!("{:.2} TB", b / (K * K * K * K))
    }
}

/// Bytes per second for disks and I/O.
pub fn rate(bps: f64) -> String {
    const K: f64 = 1024.0;
    if bps < 1.0 {
        "0 KB/s".into()
    } else if bps < K * K {
        format!("{:.0} KB/s", (bps / K).max(1.0))
    } else if bps < K * K * K {
        format!("{:.1} MB/s", bps / (K * K))
    } else {
        format!("{:.2} GB/s", bps / (K * K * K))
    }
}

/// Network throughput in bits per second, the way connections are sold.
pub fn bits(bytes_per_sec: f64) -> String {
    let b = bytes_per_sec * 8.0;
    if b < 1e6 {
        format!("{:.0} Kbps", b / 1e3)
    } else if b < 1e9 {
        format!("{:.1} Mbps", b / 1e6)
    } else {
        format!("{:.2} Gbps", b / 1e9)
    }
}

pub fn link(bps: u64) -> String {
    let b = bps as f64;
    if b >= 1e9 { format!("{} Gbps", trim(b / 1e9)) } else { format!("{} Mbps", trim(b / 1e6)) }
}

fn trim(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

pub fn pct(v: f32) -> String {
    format!("{:.0}%", v.clamp(0.0, 100.0))
}

pub fn pct1(v: f32) -> String {
    if v < 0.05 { "0%".into() } else if v < 10.0 { format!("{v:.1}%") } else { format!("{v:.0}%") }
}

pub fn temp(c: f32) -> String {
    format!("{c:.0} °C")
}

pub fn clock(mhz: f32) -> String {
    if mhz >= 1000.0 { format!("{:.2} GHz", mhz / 1000.0) } else { format!("{mhz:.0} MHz") }
}

pub fn uptime(d: Duration) -> String {
    let s = d.as_secs();
    let (days, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    if days > 0 { format!("{days} d {h} h") } else if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") }
}

pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(bytes(16 * 1024 * 1024 * 1024), "16.0 GB");
        assert_eq!(rate(0.0), "0 KB/s");
        assert_eq!(bits(125_000.0), "1.0 Mbps");
        assert_eq!(link(2_500_000_000), "2.5 Gbps");
        assert_eq!(count(1234567), "1,234,567");
        assert_eq!(uptime(Duration::from_secs(90061)), "1 d 1 h");
    }
}
