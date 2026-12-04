use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuSample {
    pub total: u64,
    pub idle: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MemoryStats {
    pub total: u64,
    pub used: u64,
    pub free: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiskStats {
    pub total: u64,
    pub used: u64,
    pub free: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NetworkStats {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemStats {
    pub cpu_percent: f64,
    pub cpu_cores: usize,
    pub load_avg: [f64; 3],
    pub uptime_seconds: u64,
    pub hostname: String,
    pub memory: MemoryStats,
    pub disk: DiskStats,
    pub network: NetworkStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub state: String,
    pub memory_kb: u64,
}

#[derive(Clone, Default)]
pub struct StatsCollector {
    prev_cpu: Arc<Mutex<Option<CpuSample>>>,
}

impl StatsCollector {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn collect(&self) -> Result<SystemStats, AppError> {
        let cpu_percent = self.collect_cpu_percent().await;
        let cpu_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let load_avg = read_load_avg();
        let uptime_seconds = read_uptime_seconds();
        let hostname = read_hostname();
        let memory = read_memory_stats();
        let disk = read_disk_stats("/");
        let network = read_network_stats();

        Ok(SystemStats {
            cpu_percent,
            cpu_cores,
            load_avg,
            uptime_seconds,
            hostname,
            memory,
            disk,
            network,
        })
    }

    async fn collect_cpu_percent(&self) -> f64 {
        let Ok(content) = std::fs::read_to_string("/proc/stat") else {
            return 0.0;
        };
        let Some(first_sample) = parse_proc_stat(&content) else {
            return 0.0;
        };

        let previous = {
            let mut guard = self.prev_cpu.lock().unwrap_or_else(|e| e.into_inner());
            let prev = *guard;
            *guard = Some(first_sample);
            prev
        };

        if let Some(prev) = previous {
            return compute_cpu_percent(prev, first_sample);
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
        let Ok(second_content) = std::fs::read_to_string("/proc/stat") else {
            return 0.0;
        };
        let Some(second_sample) = parse_proc_stat(&second_content) else {
            return 0.0;
        };

        if let Ok(mut guard) = self.prev_cpu.lock() {
            *guard = Some(second_sample);
        }

        compute_cpu_percent(first_sample, second_sample)
    }
}

pub fn round_one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

pub fn compute_percent(used: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    round_one_decimal((used as f64 / total as f64) * 100.0)
}

pub fn parse_proc_stat(content: &str) -> Option<CpuSample> {
    let cpu_line = content.lines().find(|line| line.starts_with("cpu "))?;
    let mut values = cpu_line
        .split_whitespace()
        .skip(1)
        .filter_map(|part| part.parse::<u64>().ok());

    let user = values.next()?;
    let nice = values.next()?;
    let system = values.next()?;
    let idle = values.next()?;
    let iowait = values.next().unwrap_or(0);
    let irq = values.next().unwrap_or(0);
    let softirq = values.next().unwrap_or(0);
    let steal = values.next().unwrap_or(0);

    let total = user
        .saturating_add(nice)
        .saturating_add(system)
        .saturating_add(idle)
        .saturating_add(iowait)
        .saturating_add(irq)
        .saturating_add(softirq)
        .saturating_add(steal);
    let idle_all = idle.saturating_add(iowait);

    Some(CpuSample {
        total,
        idle: idle_all,
    })
}

pub fn compute_cpu_percent(prev: CpuSample, curr: CpuSample) -> f64 {
    let total_delta = curr.total.saturating_sub(prev.total);
    let idle_delta = curr.idle.saturating_sub(prev.idle);
    if total_delta == 0 {
        return 0.0;
    }
    let busy = total_delta.saturating_sub(idle_delta);
    compute_percent(busy, total_delta)
}

pub fn parse_proc_meminfo(content: &str) -> Option<MemoryStats> {
    let mut mem_total_kb: Option<u64> = None;
    let mut mem_available_kb: Option<u64> = None;
    let mut mem_free_kb: u64 = 0;
    let mut buffers_kb: u64 = 0;
    let mut cached_kb: u64 = 0;

    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let Some(val) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key {
            "MemTotal:" => mem_total_kb = Some(val),
            "MemAvailable:" => mem_available_kb = Some(val),
            "MemFree:" => mem_free_kb = val,
            "Buffers:" => buffers_kb = val,
            "Cached:" => cached_kb = val,
            _ => {}
        }
    }

    let total_kb = mem_total_kb?;
    let available_kb = mem_available_kb.unwrap_or_else(|| {
        mem_free_kb
            .saturating_add(buffers_kb)
            .saturating_add(cached_kb)
    });

    let total = total_kb.saturating_mul(1024);
    let free = available_kb.saturating_mul(1024).min(total);
    let used = total.saturating_sub(free);
    let percent = compute_percent(used, total);

    Some(MemoryStats {
        total,
        used,
        free,
        percent,
    })
}

pub fn parse_proc_net_dev(content: &str) -> NetworkStats {
    let mut rx_bytes: u64 = 0;
    let mut tx_bytes: u64 = 0;

    for line in content.lines().skip(2) {
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        if iface.trim() == "lo" {
            continue;
        }
        let cols: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|v| v.parse::<u64>().ok())
            .collect();
        if cols.len() >= 9 {
            rx_bytes = rx_bytes.saturating_add(cols[0]);
            tx_bytes = tx_bytes.saturating_add(cols[8]);
        }
    }

    NetworkStats { rx_bytes, tx_bytes }
}

pub fn parse_proc_uptime(content: &str) -> u64 {
    content
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .map(|v| v.max(0.0) as u64)
        .unwrap_or(0)
}

pub fn parse_proc_loadavg(content: &str) -> [f64; 3] {
    let mut parts = content.split_whitespace();
    let l1 = parts
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0);
    let l5 = parts
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0);
    let l15 = parts
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0);
    [l1, l5, l15]
}

pub fn parse_proc_status(pid: u32, content: &str) -> Option<ProcessInfo> {
    let mut name = String::new();
    let mut state = "unknown".to_string();
    let mut memory_kb = 0u64;

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("Name:") {
            name = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("State:") {
            state = rest
                .trim()
                .split_whitespace()
                .nth(1)
                .unwrap_or_else(|| rest.trim())
                .trim_matches(|c| c == '(' || c == ')')
                .to_string();
        } else if let Some(rest) = line.strip_prefix("VmRSS:") {
            memory_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }

    if name.is_empty() {
        return None;
    }

    Some(ProcessInfo {
        pid,
        name,
        state,
        memory_kb,
    })
}

fn read_uptime_seconds() -> u64 {
    std::fs::read_to_string("/proc/uptime")
        .ok()
        .map(|c| parse_proc_uptime(&c))
        .unwrap_or(0)
}

fn read_load_avg() -> [f64; 3] {
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .map(|c| parse_proc_loadavg(&c))
        .unwrap_or([0.0, 0.0, 0.0])
}

fn read_hostname() -> String {
    if let Ok(raw) = std::fs::read_to_string("/etc/hostname") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "amoydash-host".to_string())
}

fn read_memory_stats() -> MemoryStats {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|content| parse_proc_meminfo(&content))
        .unwrap_or(MemoryStats {
            total: 0,
            used: 0,
            free: 0,
            percent: 0.0,
        })
}

fn read_network_stats() -> NetworkStats {
    std::fs::read_to_string("/proc/net/dev")
        .ok()
        .map(|content| parse_proc_net_dev(&content))
        .unwrap_or(NetworkStats {
            rx_bytes: 0,
            tx_bytes: 0,
        })
}

fn read_running_processes(limit: usize) -> Vec<ProcessInfo> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };

    let mut list = Vec::new();
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid_str) = file_name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let status_path = entry.path().join("status");
        let Ok(content) = std::fs::read_to_string(status_path) else {
            continue;
        };
        if let Some(info) = parse_proc_status(pid, &content) {
            list.push(info);
        }
    }

    list.sort_by(|a, b| b.memory_kb.cmp(&a.memory_kb).then_with(|| a.pid.cmp(&b.pid)));
    list.truncate(limit);
    list
}

#[cfg(target_os = "linux")]
fn read_disk_stats(path: &str) -> DiskStats {
    use std::ffi::CString;
    let Ok(c_path) = CString::new(path) else {
        return DiskStats {
            total: 0,
            used: 0,
            free: 0,
            percent: 0.0,
        };
    };

    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return DiskStats {
            total: 0,
            used: 0,
            free: 0,
            percent: 0.0,
        };
    }

    let block_size = stat.f_frsize as u64;
    let total = (stat.f_blocks as u64).saturating_mul(block_size);
    let free = (stat.f_bavail as u64).saturating_mul(block_size).min(total);
    let used = total.saturating_sub(free);
    let percent = compute_percent(used, total);

    DiskStats {
        total,
        used,
        free,
        percent,
    }
}

#[cfg(not(target_os = "linux"))]
fn read_disk_stats(_path: &str) -> DiskStats {
    DiskStats {
        total: 0,
        used: 0,
        free: 0,
        percent: 0.0,
    }
}

pub async fn stats_handler(State(state): State<AppState>) -> Result<Json<SystemStats>, AppError> {
    let stats = state.stats.collect().await?;
    Ok(Json(stats))
}

pub async fn processes_handler() -> Json<Vec<ProcessInfo>> {
    Json(read_running_processes(50))
}
