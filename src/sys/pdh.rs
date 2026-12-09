//! Minimal PDH query: add English counter paths once, collect once per tick, read values by path.
#![allow(non_snake_case)]

use super::ffi::{from_wide, wide};
use std::collections::HashMap;
use std::ffi::c_void;

const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
const PDH_MORE_DATA: u32 = 0x8000_07D2;

#[repr(C)]
struct FmtValue {
    status: u32,
    value: f64,
}

#[repr(C)]
struct FmtItem {
    name: *const u16,
    value: FmtValue,
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
    fn PdhCollectQueryData(query: isize) -> u32;
    fn PdhGetFormattedCounterArrayW(counter: isize, format: u32, size: *mut u32, count: *mut u32, items: *mut c_void) -> u32;
    fn PdhGetFormattedCounterValue(counter: isize, format: u32, kind: *mut u32, value: *mut FmtValue) -> u32;
    fn PdhCloseQuery(query: isize) -> u32;
}

pub struct Pdh {
    query: isize,
    counters: HashMap<&'static str, isize>,
    buffer: Vec<u8>,
}

// The query handle is only used from the sampler thread.
unsafe impl Send for Pdh {}

impl Pdh {
    pub fn new() -> Self {
        let mut query = 0;
        unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) };
        Self { query, counters: HashMap::new(), buffer: Vec::new() }
    }

    pub fn add(&mut self, path: &'static str) -> bool {
        if self.query == 0 {
            return false;
        }
        let w = wide(path);
        let mut counter = 0;
        let ok = unsafe { PdhAddEnglishCounterW(self.query, w.as_ptr(), 0, &mut counter) } == 0;
        if ok {
            self.counters.insert(path, counter);
        }
        ok
    }

    pub fn collect(&mut self) {
        if self.query != 0 {
            unsafe { PdhCollectQueryData(self.query) };
        }
    }

    pub fn value(&self, path: &str) -> Option<f64> {
        let counter = *self.counters.get(path)?;
        let mut v = FmtValue { status: 0, value: 0.0 };
        let rc = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, std::ptr::null_mut(), &mut v) };
        (rc == 0 && v.status <= 1).then_some(v.value)
    }

    /// Calls `f(instance, value)` for every instance of a wildcard counter.
    pub fn each(&mut self, path: &str, mut f: impl FnMut(&str, f64)) {
        let Some(&counter) = self.counters.get(path) else { return };
        let format = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
        let (mut size, mut count) = (self.buffer.len() as u32, 0u32);
        let mut rc = unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, self.buffer.as_mut_ptr().cast()) };
        if rc == PDH_MORE_DATA {
            self.buffer.resize(size as usize + 4096, 0);
            size = self.buffer.len() as u32;
            rc = unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, self.buffer.as_mut_ptr().cast()) };
        }
        if rc != 0 {
            return;
        }
        let items = unsafe { std::slice::from_raw_parts(self.buffer.as_ptr().cast::<FmtItem>(), count as usize) };
        let mut name = Vec::with_capacity(128);
        for item in items {
            if item.value.status > 1 || item.name.is_null() {
                continue;
            }
            name.clear();
            let mut p = item.name;
            unsafe {
                while *p != 0 && name.len() < 512 {
                    name.push(*p);
                    p = p.add(1);
                }
            }
            f(&from_wide(&name), item.value.value);
        }
    }
}

impl Drop for Pdh {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}
