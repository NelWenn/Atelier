//! CPU, RAM, GPU temperature and GPU load for the usage widget.

use std::time::Instant;

use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_ADAPTERINFO, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_QUERYADAPTERINFO,
    D3DKMT_QUERYSTATISTICS, D3DKMT_QUERYSTATISTICS_ADAPTER, D3DKMT_QUERYSTATISTICS_NODE, D3DKMTCloseAdapter, D3DKMTEnumAdapters2,
    D3DKMTQueryAdapterInfo, D3DKMTQueryStatistics, KMTQAITYPE_ADAPTERPERFDATA,
};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sample {
    pub cpu: f32,
    pub ram: f32,
    pub gpu_temp: Option<f32>,
}

pub struct Usage {
    prev: Option<[u64; 3]>,
}

impl Usage {
    pub fn new() -> Usage {
        Usage { prev: None }
    }

    pub fn sample(&mut self) -> Sample {
        let now = system_times();
        let cpu = match (self.prev, now) {
            (Some(prev), Some(now)) => cpu_percent(prev, now),
            _ => 0.0,
        };
        self.prev = now;
        Sample { cpu, ram: ram_percent(), gpu_temp: gpu_temp() }
    }
}

fn system_times() -> Option<[u64; 3]> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let v = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    Some([v(idle), v(kernel), v(user)])
}

// Kernel time includes idle time.
fn cpu_percent(prev: [u64; 3], now: [u64; 3]) -> f32 {
    let [idle, kernel, user] = [0, 1, 2].map(|i| now[i].saturating_sub(prev[i]));
    let total = kernel + user;
    if total == 0 {
        return 0.0;
    }
    (100.0 * total.saturating_sub(idle) as f64 / total as f64) as f32
}

fn ram_percent() -> f32 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => m.dwMemoryLoad as f32,
        Err(_) => 0.0,
    }
}

fn adapters() -> Option<Vec<D3DKMT_ADAPTERINFO>> {
    let mut e = D3DKMT_ENUMADAPTERS2::default();
    if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_err() || e.NumAdapters == 0 {
        return None;
    }
    let mut adapters = vec![D3DKMT_ADAPTERINFO::default(); e.NumAdapters as usize];
    e.pAdapters = adapters.as_mut_ptr();
    // Fails if an adapter appeared since the count: retried on the next sample.
    if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_err() {
        return None;
    }
    adapters.truncate(e.NumAdapters as usize);
    Some(adapters)
}

// GPU load as Task Manager shows it: the busiest engine of any adapter between two samples.
#[derive(Default)]
pub struct GpuLoad {
    prev: Vec<((u32, i32), u32, i64)>,
    at: Option<Instant>,
}

impl GpuLoad {
    pub fn sample(&mut self) -> Option<f32> {
        let adapters = adapters()?;
        let mut now = Vec::new();
        for a in &adapters {
            let luid = (a.AdapterLuid.LowPart, a.AdapterLuid.HighPart);
            let mut q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_ADAPTER, AdapterLuid: a.AdapterLuid, ..Default::default() };
            let nodes =
                if unsafe { D3DKMTQueryStatistics(&q) }.is_ok() { unsafe { q.QueryResult.AdapterInformation.NodeCount } } else { 0 };
            for node in 0..nodes.min(64) {
                q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_NODE, AdapterLuid: a.AdapterLuid, ..Default::default() };
                q.Anonymous.QueryNode.NodeId = node;
                if unsafe { D3DKMTQueryStatistics(&q) }.is_ok() {
                    now.push((luid, node, unsafe { q.QueryResult.NodeInformation.GlobalInformation.RunningTime }));
                }
            }
            let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter }) };
        }
        let t = Instant::now();
        let span = self.at.map(|at| t.duration_since(at).as_secs_f64() * 1e7);
        let busiest = now
            .iter()
            .filter_map(|(l, n, run)| Some((run - self.prev.iter().find(|(pl, pn, _)| pl == l && pn == n)?.2) as f64))
            .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d))));
        (self.prev, self.at) = (now, Some(t));
        Some((100.0 * busiest? / span.filter(|s| *s > 0.0)?).clamp(0.0, 100.0) as f32)
    }
}

// D3DKMT perf data (WDDM 2.4+), in tenths of a degree; 0 when unsupported.
fn gpu_temp() -> Option<f32> {
    let adapters = adapters()?;
    let mut hottest = 0;
    for a in &adapters {
        let mut perf = D3DKMT_ADAPTER_PERFDATA::default();
        let mut q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: a.hAdapter,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&raw mut perf).cast(),
            PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
        };
        if unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok() {
            hottest = hottest.max(perf.Temperature);
        }
        let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter }) };
    }
    (hottest > 0).then(|| hottest as f32 / 10.0)
}

#[cfg(test)]
mod tests {
    use super::cpu_percent;

    #[test]
    fn cpu() {
        assert_eq!(cpu_percent([5, 7, 9], [5, 7, 9]), 0.0);
        assert_eq!(cpu_percent([0, 0, 0], [0, 60, 40]), 100.0);
        assert_eq!(cpu_percent([0, 0, 0], [100, 100, 0]), 0.0);
        assert_eq!(cpu_percent([0, 0, 0], [50, 75, 25]), 50.0);
        assert_eq!(cpu_percent([10, 10, 10], [0, 0, 0]), 0.0);
    }
}
