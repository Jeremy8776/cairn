//! Figures for the dial, from Windows' own performance counters.

use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::core::{PCWSTR, w};

/// Percentages, except `network`, which is megabytes per second.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct Sample {
    pub cpu: u16,
    pub gpu: u16,
    pub disk: u16,
    pub network: u16,
    pub ram: u16,
}

pub struct Stats {
    query: PDH_HQUERY,
    cpu: Option<PDH_HCOUNTER>,
    gpu: Option<PDH_HCOUNTER>,
    disk_idle: Option<PDH_HCOUNTER>,
    network: Option<PDH_HCOUNTER>,
    buffer: Vec<u64>,
}

impl Stats {
    pub fn new() -> Stats {
        let mut query = PDH_HQUERY::default();
        unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        // A counter that is missing on this PC reads as zero instead of stopping the others.
        let add = |path: PCWSTR| {
            let mut c = PDH_HCOUNTER::default();
            (unsafe { PdhAddEnglishCounterW(query, path, 0, &mut c) } == 0).then_some(c)
        };
        let s = Stats {
            query,
            cpu: add(w!(r"\Processor Information(_Total)\% Processor Utility")),
            gpu: add(w!(r"\GPU Engine(*)\Utilization Percentage")),
            disk_idle: add(w!(r"\PhysicalDisk(*)\% Idle Time")),
            network: add(w!(r"\Network Interface(*)\Bytes Total/sec")),
            buffer: Vec::new(),
        };
        // Rates need two readings, so take the first one now.
        unsafe { PdhCollectQueryData(query) };
        s
    }

    pub fn sample(&mut self) -> Sample {
        unsafe { PdhCollectQueryData(self.query) };
        let cpu = self.values(self.cpu).iter().map(|v| v.1).fold(0.0, f64::max);
        let gpu = busiest_engine(&self.values(self.gpu));
        let disks = self.values(self.disk_idle);
        let disk = disks.iter().filter(|d| d.0 != "_Total").map(|d| 100.0 - d.1).fold(0.0, f64::max);
        // The busiest adapter, because a VPN shows the same traffic a second time.
        let network = self.values(self.network).iter().map(|v| v.1).fold(0.0, f64::max) / 1e6;
        Sample {
            cpu: percent(cpu),
            gpu: percent(gpu),
            disk: percent(disk),
            network: network.round() as u16,
            ram: percent(memory_load()),
        }
    }

    fn values(&mut self, counter: Option<PDH_HCOUNTER>) -> Vec<(String, f64)> {
        let Some(counter) = counter else { return Vec::new() };
        let (mut bytes, mut count) = (0u32, 0u32);
        unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None) };
        if bytes == 0 {
            return Vec::new();
        }
        // u64 elements keep the buffer aligned for the item structs. The names follow the items.
        self.buffer.resize((bytes as usize).div_ceil(8), 0);
        let items = self.buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let status = unsafe {
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items))
        };
        if status != 0 {
            return Vec::new();
        }
        // SAFETY: the call succeeded, so `count` items and their names are inside the buffer.
        unsafe { std::slice::from_raw_parts(items, count as usize) }
            .iter()
            .filter(|i| i.FmtValue.CStatus == 0)
            .map(|i| unsafe { (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue) })
            .collect()
    }
}

impl Default for Stats {
    fn default() -> Self {
        Stats::new()
    }
}

impl Drop for Stats {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

fn percent(v: f64) -> u16 {
    v.round().clamp(0.0, 100.0) as u16
}

/// Windows lists GPU use per program and engine. Task Manager adds up the programs on each engine
/// and shows the busiest engine, so this does the same.
fn busiest_engine(values: &[(String, f64)]) -> f64 {
    let mut engines: Vec<(&str, f64)> = Vec::new();
    for (name, v) in values {
        // pid_1234_luid_0x0_0x1_phys_0_eng_3_engtype_3D
        let engine = name.find("luid").map_or(name.as_str(), |i| &name[i..]);
        match engines.iter_mut().find(|e| e.0 == engine) {
            Some(e) => e.1 += v,
            None => engines.push((engine, *v)),
        }
    }
    engines.iter().map(|e| e.1).fold(0.0, f64::max)
}

fn memory_load() -> f64 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { m.dwMemoryLoad.into() } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_is_the_busiest_engine_across_programs() {
        let v = [
            ("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 20.0),
            ("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 25.0),
            ("pid_1_luid_0x0_0x1_phys_0_eng_5_engtype_Copy".to_string(), 30.0),
        ];
        assert_eq!(busiest_engine(&v), 45.0);
        assert_eq!(busiest_engine(&[]), 0.0);
    }

    #[test]
    fn a_real_sample_is_in_range() {
        let mut s = Stats::new();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let v = s.sample();
        assert!([v.cpu, v.gpu, v.disk, v.ram].iter().all(|&x| x <= 100));
        assert!(v.ram > 0);
    }
}
