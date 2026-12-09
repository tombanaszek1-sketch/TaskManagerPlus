//! Calm live lists: smoothed per-app values and an order that only changes on a clear lead.

use crate::engine::{AppGroup, Snapshot};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Weight of the newest sample; lower is calmer.
const ALPHA: f64 = 0.4;

#[derive(Clone, Copy, Default)]
pub struct Smooth {
    pub cpu: f64,
    pub gpu: f64,
    pub io: f64,
    pub disk: f64,
    pub net: f64,
}

/// Exponential moving average of each app's bursty values, updated once per snapshot.
#[derive(Default)]
pub struct Smoother {
    seq: u64,
    values: HashMap<u32, Smooth>,
}

impl Smoother {
    pub fn update(&mut self, s: &Snapshot) {
        if s.seq == self.seq {
            return;
        }
        self.seq = s.seq;
        let mut next = HashMap::with_capacity(s.apps.len());
        for a in &s.apps {
            let raw = Smooth { cpu: a.cpu as f64, gpu: a.gpu as f64, io: a.io, disk: a.disk, net: a.net };
            let v = match self.values.get(&a.root) {
                Some(p) => Smooth {
                    cpu: p.cpu + (raw.cpu - p.cpu) * ALPHA,
                    gpu: p.gpu + (raw.gpu - p.gpu) * ALPHA,
                    io: p.io + (raw.io - p.io) * ALPHA,
                    disk: p.disk + (raw.disk - p.disk) * ALPHA,
                    net: p.net + (raw.net - p.net) * ALPHA,
                },
                None => raw,
            };
            next.insert(a.root, v);
        }
        self.values = next;
    }

    pub fn get(&self, g: &AppGroup) -> Smooth {
        self.values.get(&g.root).copied().unwrap_or(Smooth { cpu: g.cpu as f64, gpu: g.gpu as f64, io: g.io, disk: g.disk, net: g.net })
    }
}

/// Keeps rows where they were. A row only moves above its neighbour when its value is larger by
/// `margin` (0.25 = 25 %) plus `min_delta`, and ranks change at most every `interval`.
/// A new `reset` key (other sort column, other filter) sorts the list once from scratch.
pub struct StableOrder {
    reset: String,
    order: Vec<u32>,
    at: Instant,
}

impl Default for StableOrder {
    fn default() -> Self {
        StableOrder { reset: String::new(), order: Vec::new(), at: Instant::now() }
    }
}

impl StableOrder {
    pub fn apply<'a>(
        &mut self,
        items: Vec<&'a AppGroup>,
        value: impl Fn(&AppGroup) -> f64,
        reset: &str,
        margin: f64,
        min_delta: f64,
        interval: Duration,
    ) -> Vec<&'a AppGroup> {
        let by_root: HashMap<u32, &AppGroup> = items.iter().map(|g| (g.root, *g)).collect();
        let desc = |a: &&AppGroup, b: &&AppGroup| value(b).total_cmp(&value(a)).then(a.root.cmp(&b.root));
        let mut order: Vec<u32>;
        if self.reset != reset {
            let mut sorted = items.clone();
            sorted.sort_by(desc);
            order = sorted.iter().map(|g| g.root).collect();
            self.at = Instant::now();
        } else {
            order = self.order.iter().copied().filter(|r| by_root.contains_key(r)).collect();
            let known: std::collections::HashSet<u32> = order.iter().copied().collect();
            let mut added: Vec<&AppGroup> = items.iter().copied().filter(|g| !known.contains(&g.root)).collect();
            added.sort_by(desc);
            order.extend(added.iter().map(|g| g.root));
            if self.at.elapsed() >= interval {
                self.at = Instant::now();
                // Insertion pass: overtake the row above only with a clear lead.
                for i in 1..order.len() {
                    let mut j = i;
                    while j > 0 {
                        let cur = value(by_root[&order[j]]);
                        let above = value(by_root[&order[j - 1]]);
                        if cur <= above * (1.0 + margin) + min_delta {
                            break;
                        }
                        order.swap(j, j - 1);
                        j -= 1;
                    }
                }
            }
        }
        self.reset = reset.to_string();
        self.order = order;
        self.order.iter().map(|r| by_root[r]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(root: u32, cpu: f32) -> AppGroup {
        AppGroup {
            root,
            name: String::new(),
            exe: String::new(),
            path: None,
            company: None,
            category: crate::engine::Category::App,
            critical: false,
            cpu,
            memory: 0,
            io: 0.0,
            gpu: 0.0,
            disk: 0.0,
            net: 0.0,
            threads: 0,
            handles: 0,
            members: Vec::new(),
        }
    }

    #[test]
    fn small_changes_keep_the_order_and_big_ones_move() {
        let mut s = StableOrder::default();
        let (a, b) = (group(1, 10.0), group(2, 9.0));
        let first = s.apply(vec![&a, &b], |g| g.cpu as f64, "cpu", 0.25, 0.5, Duration::ZERO);
        assert_eq!(first.iter().map(|g| g.root).collect::<Vec<_>>(), [1, 2]);
        let (a, b) = (group(1, 10.0), group(2, 11.0));
        let calm = s.apply(vec![&a, &b], |g| g.cpu as f64, "cpu", 0.25, 0.5, Duration::ZERO);
        assert_eq!(calm.iter().map(|g| g.root).collect::<Vec<_>>(), [1, 2], "a 10 % lead is not enough");
        let (a, b) = (group(1, 10.0), group(2, 20.0));
        let moved = s.apply(vec![&a, &b], |g| g.cpu as f64, "cpu", 0.25, 0.5, Duration::ZERO);
        assert_eq!(moved.iter().map(|g| g.root).collect::<Vec<_>>(), [2, 1]);
    }
}
