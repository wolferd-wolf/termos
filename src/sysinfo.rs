use std::collections::{HashMap, VecDeque};
#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
use std::fs;
use std::process::Command;
use std::time::Instant;

const HISTORY_CAP: usize = 120;

#[derive(Debug, Clone)]
pub struct ProcEntry {
    pub pid: u32,
    pub name: String,
    pub state: char,
    pub mem_mb: f64,
    pub threads: u32,
    pub cpu_pct: f32,
}

#[derive(Debug, Clone, Default)]
pub struct NetStats {
    pub iface: String,
    pub available_ifaces: Vec<String>,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
    pub rx_peak_bps: u64,
    pub tx_peak_bps: u64,
    pub rx_session_bytes: u64,
    pub tx_session_bytes: u64,
    pub rx_history: VecDeque<u64>,
    pub tx_history: VecDeque<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct DiskIoStats {
    pub read_bytes_per_sec: u64,
    pub write_bytes_per_sec: u64,
    pub read_peak_bps: u64,
    pub write_peak_bps: u64,
    pub read_history: VecDeque<u64>,
    pub write_history: VecDeque<u64>,
}

#[derive(Debug, Clone)]
pub struct PortEntry {
    pub proto: String,
    pub port: u16,
    pub bind_addr: String,
    pub process: String,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetKind {
    Wifi,
    Ethernet,
    Offline,
}

#[derive(Debug, Clone)]
pub struct SysTelemetry {
    pub hostname: String,
    pub kernel: String,
    pub uptime_secs: u64,
    pub load_avg: (f64, f64, f64),
    pub cpu_total_pct: u16,
    pub cpu_peak_pct: u16,
    pub cpu_cores_pct: Vec<u16>,
    pub cpu_history: VecDeque<u64>,
    pub mem_history: VecDeque<u64>,
    pub mem_peak_pct: u16,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    pub mem_cached_mb: u64,
    pub swap_used_mb: u64,
    pub swap_total_mb: u64,
    pub disk_used_gb: f64,
    pub disk_total_gb: f64,
    pub disk_io: DiskIoStats,
    pub net: NetStats,
    pub battery_pct: Option<u8>,
    pub battery_charging: bool,
    pub net_kind: NetKind,
    pub processes: Vec<ProcEntry>,
    pub ports: Vec<PortEntry>,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    prev_cpu: Vec<(u64, u64)>,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    prev_total_cpu_ticks: u64,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    last_total_cpu_delta: u64,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    prev_proc_ticks: HashMap<u32, (u64, u64)>,
    prev_net_counters: HashMap<String, (u64, u64)>,
    last_net_sample: Option<Instant>,
    net_hysteresis: Option<(String, u8)>,
    manual_net_iface: Option<String>,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    prev_disk_sectors: Option<(u64, u64)>,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    last_disk_sample: Option<Instant>,
    refresh_counter: u64,
}

impl SysTelemetry {
    pub fn new() -> Self {
        let mut s = Self {
            hostname: read_hostname(),
            kernel: read_kernel(),
            uptime_secs: 0,
            load_avg: (0.0, 0.0, 0.0),
            cpu_total_pct: 0,
            cpu_peak_pct: 0,
            cpu_cores_pct: vec![0; 2],
            cpu_history: VecDeque::with_capacity(HISTORY_CAP),
            mem_history: VecDeque::with_capacity(HISTORY_CAP),
            mem_peak_pct: 0,
            mem_used_mb: 0,
            mem_total_mb: 0,
            mem_cached_mb: 0,
            swap_used_mb: 0,
            swap_total_mb: 0,
            disk_used_gb: 0.0,
            disk_total_gb: 0.0,
            disk_io: DiskIoStats::default(),
            net: NetStats::default(),
            battery_pct: None,
            battery_charging: false,
            net_kind: NetKind::Offline,
            processes: Vec::new(),
            ports: Vec::new(),
            prev_cpu: Vec::new(),
            prev_total_cpu_ticks: 0,
            last_total_cpu_delta: 0,
            prev_proc_ticks: HashMap::new(),
            prev_net_counters: HashMap::new(),
            last_net_sample: None,
            net_hysteresis: None,
            manual_net_iface: None,
            prev_disk_sectors: None,
            last_disk_sample: None,
            refresh_counter: 0,
        };
        s.refresh(false);
        s
    }

    pub fn refresh(&mut self, include_monitor: bool) {
        #[cfg(target_os = "macos")]
        let should_sample_fast = self.refresh_counter.is_multiple_of(4);
        #[cfg(not(target_os = "macos"))]
        let should_sample_fast = true;

        if should_sample_fast {
            self.uptime_secs = read_uptime();
            self.load_avg = read_loadavg();
            self.sample_cpu();
            self.sample_mem();
        }
        if include_monitor && should_sample_fast {
            self.sample_net();
            self.sample_disk_io();
            self.sample_processes(64);
        }
        let slow_tick = self.refresh_counter.is_multiple_of(8);
        if slow_tick {
            let (bat, chg) = read_battery_status();
            self.battery_pct = bat;
            self.battery_charging = chg;
            self.net_kind = read_network_kind();
        }
        if include_monitor && (slow_tick || self.disk_total_gb <= 0.01) {
            let (used, total) = read_root_disk_gb();
            self.disk_used_gb = used;
            self.disk_total_gb = total;
            self.ports = read_listening_ports();
        }
        self.refresh_counter = self.refresh_counter.wrapping_add(1);
    }

    pub fn cycle_net_iface(&mut self) -> Option<String> {
        if self.net.available_ifaces.is_empty() {
            return None;
        }
        let cur_idx = self
            .net
            .available_ifaces
            .iter()
            .position(|i| i == &self.net.iface)
            .unwrap_or(0);
        let next_idx = (cur_idx + 1) % self.net.available_ifaces.len();
        let next = self.net.available_ifaces[next_idx].clone();
        self.manual_net_iface = Some(next.clone());
        self.net.iface = next.clone();
        self.net.rx_bytes_per_sec = 0;
        self.net.tx_bytes_per_sec = 0;
        self.net.rx_history.clear();
        self.net.tx_history.clear();
        self.net_hysteresis = None;
        Some(next)
    }

    pub fn reset_session_peaks(&mut self) {
        self.cpu_peak_pct = self.cpu_total_pct;
        self.mem_peak_pct = self.mem_pct();
        self.net.rx_peak_bps = self.net.rx_bytes_per_sec;
        self.net.tx_peak_bps = self.net.tx_bytes_per_sec;
        self.net.rx_session_bytes = 0;
        self.net.tx_session_bytes = 0;
        self.disk_io.read_peak_bps = self.disk_io.read_bytes_per_sec;
        self.disk_io.write_peak_bps = self.disk_io.write_bytes_per_sec;
    }

    pub fn uptime_formatted(&self) -> String {
        let h = self.uptime_secs / 3600;
        let m = (self.uptime_secs % 3600) / 60;
        let s = self.uptime_secs % 60;
        format!("{h:02}:{m:02}:{s:02}")
    }

    pub fn mem_pct(&self) -> u16 {
        if self.mem_total_mb == 0 {
            return 0;
        }
        (self.mem_used_mb.saturating_mul(100) / self.mem_total_mb).min(100) as u16
    }

    pub fn disk_pct(&self) -> u16 {
        if self.disk_total_gb <= 0.01 {
            return 0;
        }
        ((self.disk_used_gb / self.disk_total_gb) * 100.0).clamp(0.0, 100.0) as u16
    }

    pub fn process_starttime(pid: u32) -> Option<u64> {
        #[cfg(target_os = "macos")]
        {
            let out = Command::new("/bin/ps")
                .args(["-p", &pid.to_string(), "-o", "lstart="])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let s = String::from_utf8_lossy(&out.stdout);
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            Some(fnv1a_64(trimmed.as_bytes()))
        }
        #[cfg(target_os = "windows")]
        {
            Some(pid as u64)
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            parse_proc_stat_starttime(&stat)
        }
    }

    pub fn kill_pid(pid: u32, expected_starttime: u64) -> Result<String, String> {
        if pid <= 1 || pid == std::process::id() || pid > i32::MAX as u32 {
            return Err(format!("Refusing to signal protected/self PID {pid}"));
        }
        #[cfg(all(unix, target_os = "macos"))]
        {
            let out = Command::new("/bin/ps")
                .args(["-p", &pid.to_string(), "-o", "uid="])
                .output()
                .map_err(|_| format!("Process {pid} no longer exists or is unreadable"))?;
            if !out.status.success() {
                return Err(format!("Process {pid} no longer exists or is unreadable"));
            }
            let uid = String::from_utf8_lossy(&out.stdout)
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("Process {pid} no longer exists or is unreadable"))?;
            if uid != crate::config::current_uid() {
                return Err(format!("Refusing to signal PID {pid} owned by another user"));
            }
            if Self::process_starttime(pid) != Some(expected_starttime) {
                return Err(format!("Refusing to signal recycled PID {pid}"));
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let status_raw = fs::read_to_string(format!("/proc/{pid}/status"))
                .map_err(|_| format!("Process {pid} no longer exists or is unreadable"))?;
            let my_uid = crate::config::current_uid();
            match parse_proc_status_uids(&status_raw) {
                Some((ruid, euid)) if ruid == my_uid && euid == my_uid => {}
                _ => return Err(format!("Refusing to signal PID {pid} owned by another user")),
            }
            if Self::process_starttime(pid) != Some(expected_starttime) {
                return Err(format!("Refusing to signal recycled PID {pid}"));
            }
        }
        #[cfg(target_os = "windows")]
        {
            let _ = expected_starttime;
            let out = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T"])
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                return Ok(format!("Sent close signal to PID {pid}"));
            }
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                format!("Failed to stop PID {pid}")
            } else {
                err
            });
        }
        #[cfg(not(target_os = "windows"))]
        {
            let kill_bin = if std::path::Path::new("/bin/kill").is_file() {
                "/bin/kill"
            } else {
                "/usr/bin/kill"
            };
            let out = Command::new(kill_bin)
                .args(["-TERM", &pid.to_string()])
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                Ok(format!("Sent SIGTERM to PID {pid}"))
            } else {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                Err(if err.is_empty() {
                    format!("Failed to stop PID {pid}")
                } else {
                    err
                })
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn sample_cpu(&mut self) {
        let ncpu = macos_ncpu();
        let Ok(out) = Command::new("/bin/ps").args(["-A", "-o", "%cpu"]).output() else {
            return;
        };
        if !out.status.success() {
            return;
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        let pct = parse_macos_ps_cpu(&raw, ncpu);
        self.cpu_total_pct = pct;
        self.cpu_peak_pct = self.cpu_peak_pct.max(pct);
        self.cpu_cores_pct = vec![pct; ncpu.max(1)];
        self.cpu_history.push_back(self.cpu_total_pct as u64);
        while self.cpu_history.len() > HISTORY_CAP {
            self.cpu_history.pop_front();
        }
    }

    #[cfg(target_os = "windows")]
    fn sample_cpu(&mut self) {
        let ncpu = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let Some((idle, total)) = win_ffis::system_times() else {
            return;
        };
        if let Some(&(prev_idle, prev_total)) = self.prev_cpu.first() {
            let d_total = total.saturating_sub(prev_total);
            if d_total == 0 {
                return;
            }
            let d_idle = idle.saturating_sub(prev_idle);
            let pct = d_total
                .saturating_sub(d_idle)
                .saturating_mul(100)
                .checked_div(d_total)
                .unwrap_or(0)
                .min(100) as u16;
            self.cpu_total_pct = pct;
            self.cpu_peak_pct = self.cpu_peak_pct.max(pct);
            self.cpu_cores_pct = vec![pct; ncpu.max(1)];
            push_capped(&mut self.cpu_history, pct as u64, HISTORY_CAP);
        } else {
            self.cpu_cores_pct = vec![self.cpu_total_pct; ncpu.max(1)];
        }
        self.prev_cpu = vec![(idle, total)];
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    fn sample_cpu(&mut self) {
        let Ok(raw) = fs::read_to_string("/proc/stat") else {
            return;
        };
        let mut current = Vec::new();
        for line in raw.lines() {
            if !line.starts_with("cpu") {
                break;
            }
            let nums: Vec<u64> = line
                .split_whitespace()
                .skip(1)
                .filter_map(|v| v.parse::<u64>().ok())
                .collect();
            if nums.len() >= 4 {
                let idle = nums[3].saturating_add(nums.get(4).copied().unwrap_or(0));
                let total: u64 = nums.iter().copied().fold(0u64, u64::saturating_add);
                current.push((idle, total));
            }
        }

        if self.prev_cpu.len() == current.len() && !current.is_empty() {
            let d_total_0 = current[0].1.saturating_sub(self.prev_cpu[0].1);
            if d_total_0 == 0 {
                return;
            }
            let mut pcts = Vec::with_capacity(current.len());
            for (prev, curr) in self.prev_cpu.iter().zip(current.iter()) {
                let d_idle = curr.0.saturating_sub(prev.0);
                let d_total = curr.1.saturating_sub(prev.1);
                let pct = d_total
                    .saturating_sub(d_idle)
                    .saturating_mul(100)
                    .checked_div(d_total)
                    .unwrap_or(0)
                    .min(100) as u16;
                pcts.push(pct);
            }
            self.cpu_total_pct = pcts[0];
            self.cpu_peak_pct = self.cpu_peak_pct.max(self.cpu_total_pct);
            self.cpu_cores_pct = pcts[1..].to_vec();
            push_capped(&mut self.cpu_history, self.cpu_total_pct as u64, HISTORY_CAP);
        } else if current.len() > 1 {
            self.cpu_cores_pct = vec![self.cpu_total_pct; current.len() - 1];
        }
        if let Some(first) = current.first() {
            self.last_total_cpu_delta = first.1.saturating_sub(self.prev_total_cpu_ticks);
            self.prev_total_cpu_ticks = first.1;
        }
        self.prev_cpu = current;
    }

    #[cfg(target_os = "macos")]
    fn sample_mem(&mut self) {
        self.mem_total_mb = macos_mem_total_mb();
        if let Ok(out) = Command::new("/usr/bin/vm_stat").output()
            && out.status.success()
        {
            let raw = String::from_utf8_lossy(&out.stdout);
            if let Some((used_mb, cached_mb)) = parse_macos_vm_stat(&raw) {
                self.mem_used_mb = used_mb.min(self.mem_total_mb);
                self.mem_cached_mb = cached_mb;
            }
        }
        if let Ok(out) = Command::new("/usr/sbin/sysctl")
            .args(["-n", "vm.swapusage"])
            .output()
            && out.status.success()
        {
            let raw = String::from_utf8_lossy(&out.stdout);
            if let Some((swap_used, swap_total)) = parse_macos_swapusage(&raw) {
                self.swap_used_mb = swap_used;
                self.swap_total_mb = swap_total;
            }
        }
        let pct_u16 = self.mem_pct();
        self.mem_peak_pct = self.mem_peak_pct.max(pct_u16);
        self.mem_history.push_back(pct_u16 as u64);
        while self.mem_history.len() > HISTORY_CAP {
            self.mem_history.pop_front();
        }
    }

    #[cfg(target_os = "windows")]
    fn sample_mem(&mut self) {
        if let Some((total_mb, used_mb, swap_total_mb, swap_used_mb)) = win_ffis::memory_status() {
            self.mem_total_mb = total_mb;
            self.mem_used_mb = used_mb.min(total_mb);
            self.swap_total_mb = swap_total_mb;
            self.swap_used_mb = swap_used_mb.min(swap_total_mb);
        }
        let pct_u16 = self.mem_pct();
        self.mem_peak_pct = self.mem_peak_pct.max(pct_u16);
        push_capped(&mut self.mem_history, pct_u16 as u64, HISTORY_CAP);
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    fn sample_mem(&mut self) {
        let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
            return;
        };
        let mut total = 0u64;
        let mut avail: Option<u64> = None;
        let mut mem_free = 0u64;
        let mut buffers = 0u64;
        let mut cached = 0u64;
        let mut swap_total = 0u64;
        let mut swap_free = 0u64;

        for line in raw.lines() {
            let mut parts = line.split_whitespace();
            let Some(key) = parts.next() else { continue };
            let val = parts
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            match key {
                "MemTotal:" => total = val,
                "MemAvailable:" => avail = Some(val),
                "MemFree:" => mem_free = val,
                "Buffers:" => buffers = val,
                "Cached:" => cached = val,
                "SwapTotal:" => swap_total = val,
                "SwapFree:" => swap_free = val,
                _ => {}
            }
        }

        let effective_avail = avail.unwrap_or_else(|| {
            mem_free
                .saturating_add(buffers)
                .saturating_add(cached)
                .min(total)
        });
        self.mem_total_mb = total / 1024;
        self.mem_used_mb = total.saturating_sub(effective_avail) / 1024;
        self.mem_cached_mb = cached / 1024;
        self.swap_total_mb = swap_total / 1024;
        self.swap_used_mb = swap_total.saturating_sub(swap_free) / 1024;

        let pct_u16 = self.mem_pct();
        self.mem_peak_pct = self.mem_peak_pct.max(pct_u16);
        self.mem_history.push_back(pct_u16 as u64);
        while self.mem_history.len() > HISTORY_CAP {
            self.mem_history.pop_front();
        }
    }

    fn sample_net(&mut self) {
        let now = Instant::now();
        let dt = self
            .last_net_sample
            .map(|prev| now.duration_since(prev).as_secs_f64().max(0.05))
            .unwrap_or(1.0);
        self.last_net_sample = Some(now);

        #[cfg(target_os = "macos")]
        let counters = read_macos_net_counters();
        #[cfg(target_os = "windows")]
        let counters = read_windows_net_counters();
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        let counters = fs::read_to_string("/proc/net/dev")
            .map(|raw| parse_proc_net_dev(&raw))
            .unwrap_or_default();

        if counters.is_empty() {
            self.net.rx_bytes_per_sec = 0;
            self.net.tx_bytes_per_sec = 0;
            push_capped(&mut self.net.rx_history, 0, HISTORY_CAP);
            push_capped(&mut self.net.tx_history, 0, HISTORY_CAP);
            return;
        }

        self.net.available_ifaces = counters.iter().map(|(n, _, _)| n.clone()).collect();

        let mut rates: Vec<(String, u64, u64, u64, u64)> = Vec::with_capacity(counters.len());
        let has_prev = !self.prev_net_counters.is_empty();
        for (iface, rx, tx) in &counters {
            let (d_rx, d_tx) = if has_prev {
                if let Some(&(prx, ptx)) = self.prev_net_counters.get(iface) {
                    (rx.saturating_sub(prx), tx.saturating_sub(ptx))
                } else {
                    (0, 0)
                }
            } else {
                (0, 0)
            };
            let rx_bps = (d_rx as f64 / dt) as u64;
            let tx_bps = (d_tx as f64 / dt) as u64;
            rates.push((iface.clone(), rx_bps, tx_bps, d_rx, d_tx));
            self.prev_net_counters.insert(iface.clone(), (*rx, *tx));
        }

        // Interface selection: manual override > active with hysteresis
        let selected_iface = if let Some(ref manual) = self.manual_net_iface
            && rates.iter().any(|r| &r.0 == manual)
        {
            manual.clone()
        } else {
            self.manual_net_iface = None;
            let current_valid = !self.net.iface.is_empty()
                && rates.iter().any(|r| r.0 == self.net.iface);
            if !current_valid {
                self.net_hysteresis = None;
                rates
                    .iter()
                    .max_by_key(|r| r.1.saturating_add(r.2))
                    .map(|r| r.0.clone())
                    .unwrap_or_default()
            } else {
                let cur_total = rates
                    .iter()
                    .find(|r| r.0 == self.net.iface)
                    .map(|r| r.1.saturating_add(r.2))
                    .unwrap_or(0);
                let best = rates
                    .iter()
                    .max_by_key(|r| r.1.saturating_add(r.2));
                if let Some(best_r) = best
                    && best_r.0 != self.net.iface
                    && best_r.1.saturating_add(best_r.2) > 0
                    && best_r.1.saturating_add(best_r.2).saturating_mul(4)
                        > cur_total.saturating_mul(5)
                {
                    let count = match &self.net_hysteresis {
                        Some((cand, c)) if cand == &best_r.0 => c.saturating_add(1),
                        _ => 1,
                    };
                    if count >= 3 {
                        self.net_hysteresis = None;
                        best_r.0.clone()
                    } else {
                        self.net_hysteresis = Some((best_r.0.clone(), count));
                        self.net.iface.clone()
                    }
                } else {
                    self.net_hysteresis = None;
                    self.net.iface.clone()
                }
            }
        };

        self.net.iface = selected_iface;
        if let Some((_, rx_bps, tx_bps, d_rx, d_tx)) =
            rates.into_iter().find(|r| r.0 == self.net.iface)
        {
            self.net.rx_bytes_per_sec = rx_bps;
            self.net.tx_bytes_per_sec = tx_bps;
            self.net.rx_peak_bps = self.net.rx_peak_bps.max(rx_bps);
            self.net.tx_peak_bps = self.net.tx_peak_bps.max(tx_bps);
            self.net.rx_session_bytes = self.net.rx_session_bytes.saturating_add(d_rx);
            self.net.tx_session_bytes = self.net.tx_session_bytes.saturating_add(d_tx);
            push_capped(&mut self.net.rx_history, rx_bps, HISTORY_CAP);
            push_capped(&mut self.net.tx_history, tx_bps, HISTORY_CAP);
        }
    }

    fn sample_disk_io(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.disk_io.read_bytes_per_sec = 0;
            self.disk_io.write_bytes_per_sec = 0;
            push_capped(&mut self.disk_io.read_history, 0, HISTORY_CAP);
            push_capped(&mut self.disk_io.write_history, 0, HISTORY_CAP);
        }
        #[cfg(target_os = "windows")]
        {
            let (read_bps, write_bps) = read_windows_disk_io_bps();
            self.disk_io.read_bytes_per_sec = read_bps;
            self.disk_io.write_bytes_per_sec = write_bps;
            self.disk_io.read_peak_bps = self.disk_io.read_peak_bps.max(read_bps);
            self.disk_io.write_peak_bps = self.disk_io.write_peak_bps.max(write_bps);
            push_capped(&mut self.disk_io.read_history, read_bps, HISTORY_CAP);
            push_capped(&mut self.disk_io.write_history, write_bps, HISTORY_CAP);
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            let now = Instant::now();
            let dt = self
                .last_disk_sample
                .map(|prev| now.duration_since(prev).as_secs_f64().max(0.05))
                .unwrap_or(1.0);
            self.last_disk_sample = Some(now);

            let (r_sec, w_sec) = fs::read_to_string("/proc/diskstats")
                .map(|raw| parse_proc_diskstats(&raw))
                .unwrap_or((0, 0));

            let (read_bps, write_bps) = if let Some((pr, pw)) = self.prev_disk_sectors {
                let dr = r_sec.saturating_sub(pr).saturating_mul(512);
                let dw = w_sec.saturating_sub(pw).saturating_mul(512);
                ((dr as f64 / dt) as u64, (dw as f64 / dt) as u64)
            } else {
                (0, 0)
            };
            self.prev_disk_sectors = Some((r_sec, w_sec));
            self.disk_io.read_bytes_per_sec = read_bps;
            self.disk_io.write_bytes_per_sec = write_bps;
            self.disk_io.read_peak_bps = self.disk_io.read_peak_bps.max(read_bps);
            self.disk_io.write_peak_bps = self.disk_io.write_peak_bps.max(write_bps);
            push_capped(&mut self.disk_io.read_history, read_bps, HISTORY_CAP);
            push_capped(&mut self.disk_io.write_history, write_bps, HISTORY_CAP);
        }
    }

    fn sample_processes(&mut self, limit: usize) {
        #[cfg(target_os = "macos")]
        {
            let Ok(out) = Command::new("/bin/ps")
                .args(["-axo", "pid=,state=,%cpu=,rss=,comm="])
                .output()
            else {
                return;
            };
            if out.status.success() {
                self.processes = parse_macos_ps_procs(&String::from_utf8_lossy(&out.stdout), limit);
            }
        }
        #[cfg(target_os = "windows")]
        {
            self.processes = read_windows_processes(limit);
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            let Ok(entries) = fs::read_dir("/proc") else {
                return;
            };
            let num_cores = self.cpu_cores_pct.len().max(1) as f64;
            let total_delta = self.last_total_cpu_delta;
            let mut list = Vec::new();
            let mut next_proc_ticks = HashMap::new();

            for entry in entries.flatten() {
                let fname = entry.file_name();
                let pid_str = fname.to_string_lossy();
                let Ok(pid) = pid_str.parse::<u32>() else {
                    continue;
                };
                let status_path = entry.path().join("status");
                let Ok(raw) = fs::read_to_string(status_path) else {
                    continue;
                };
                let mut name = String::new();
                let mut state = 'S';
                let mut rss_kb = 0u64;
                let mut threads = 1u32;

                for line in raw.lines() {
                    if let Some(v) = line.strip_prefix("Name:") {
                        name = crate::notifications::sanitize_ipc_text(v);
                    } else if let Some(v) = line.strip_prefix("State:") {
                        state = v.trim().chars().next().unwrap_or('S');
                    } else if let Some(v) = line.strip_prefix("VmRSS:") {
                        rss_kb = v
                            .split_whitespace()
                            .next()
                            .and_then(|n| n.parse::<u64>().ok())
                            .unwrap_or(0);
                    } else if let Some(v) = line.strip_prefix("Threads:") {
                        threads = v.trim().parse::<u32>().unwrap_or(1);
                    }
                }

                let mut cpu_pct = 0.0f32;
                if let Ok(stat_raw) = fs::read_to_string(entry.path().join("stat"))
                    && let Some((starttime, ticks)) = parse_proc_stat_ticks(&stat_raw)
                {
                    if total_delta > 0
                        && let Some(&(prev_st, prev_ticks)) = self.prev_proc_ticks.get(&pid)
                        && prev_st == starttime
                    {
                        let d_proc = ticks.saturating_sub(prev_ticks);
                        let raw_pct = (d_proc as f64 / total_delta as f64) * 100.0 * num_cores;
                        cpu_pct = raw_pct.clamp(0.0, 100.0 * num_cores) as f32;
                    }
                    next_proc_ticks.insert(pid, (starttime, ticks));
                }

                if !name.is_empty() {
                    list.push(ProcEntry {
                        pid,
                        name,
                        state,
                        mem_mb: rss_kb as f64 / 1024.0,
                        threads,
                        cpu_pct,
                    });
                }
            }

            self.prev_proc_ticks = next_proc_ticks;
            list.sort_by(|a, b| {
                let sa = a.mem_mb + (a.cpu_pct as f64) * 50.0;
                let sb = b.mem_mb + (b.cpu_pct as f64) * 50.0;
                sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
            });
            list.truncate(limit);
            self.processes = list;
        }
    }
}

fn push_capped(deque: &mut VecDeque<u64>, val: u64, cap: usize) {
    deque.push_back(val);
    while deque.len() > cap {
        deque.pop_front();
    }
}

#[cfg(target_os = "macos")]
fn macos_ncpu() -> usize {
    static NCPU: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *NCPU.get_or_init(|| {
        Command::new("/usr/sbin/sysctl")
            .args(["-n", "hw.ncpu"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(4)
    })
}

#[cfg(target_os = "macos")]
fn macos_mem_total_mb() -> u64 {
    static MEM_TOTAL_MB: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *MEM_TOTAL_MB.get_or_init(|| {
        Command::new("/usr/sbin/sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok())
            .map(|bytes| bytes / (1024 * 1024))
            .unwrap_or(0)
    })
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn resolve_sys_bin(candidates: &[&str]) -> Option<&'static str> {
    for &c in candidates {
        if std::path::Path::new(c).is_file() {
            return Some(match c {
                "/bin/df" => "/bin/df",
                "/usr/bin/df" => "/usr/bin/df",
                "/usr/bin/ss" => "/usr/bin/ss",
                "/bin/ss" => "/bin/ss",
                "/sbin/ss" => "/sbin/ss",
                "/usr/sbin/ss" => "/usr/sbin/ss",
                _ => continue,
            });
        }
    }
    None
}

fn parse_df_pk_line(line: &str) -> Option<(f64, f64)> {
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 6 {
        return None;
    }
    // POSIX `df -Pk`: Filesystem 1024-blocks Used Available Capacity Mounted-on
    let n = cols.len();
    let total_kb = cols[n - 5].parse::<f64>().ok()?;
    let used_kb = cols[n - 4].parse::<f64>().ok()?;
    Some((used_kb / 1_048_576.0, total_kb / 1_048_576.0))
}

fn read_root_disk_gb() -> (f64, f64) {
    #[cfg(target_os = "windows")]
    {
        return win_ffis::root_disk_gb().unwrap_or((0.0, 0.0));
    }
    #[cfg(not(target_os = "windows"))]
    {
    let Some(df_bin) = resolve_sys_bin(&["/bin/df", "/usr/bin/df"]) else {
        return (0.0, 0.0);
    };
    let Ok(out) = Command::new(df_bin).args(["-Pk", "/"]).output() else {
        return (0.0, 0.0);
    };
    if !out.status.success() {
        return (0.0, 0.0);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .nth(1)
        .and_then(parse_df_pk_line)
        .unwrap_or((0.0, 0.0))
    }
}

#[cfg(target_os = "macos")]
fn read_listening_ports() -> Vec<PortEntry> {
    let Ok(out) = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-iTCP", "-sTCP:LISTEN"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_macos_lsof_ports(&text)
}

#[cfg(target_os = "windows")]
fn read_listening_ports() -> Vec<PortEntry> {
    read_windows_listening_ports()
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn read_listening_ports() -> Vec<PortEntry> {
    let Some(ss_bin) = resolve_sys_bin(&["/usr/bin/ss", "/bin/ss", "/usr/sbin/ss", "/sbin/ss"])
    else {
        return Vec::new();
    };
    let Ok(out) = Command::new(ss_bin).args(["-tulpnH"]).output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut entries = Vec::new();

    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let proto = crate::notifications::sanitize_ipc_text(&cols[0].to_ascii_uppercase());
        let local = cols[4];
        let Some((addr, port_str)) = local.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        let proc_col = line.find("users:(").map(|i| &line[i..]).unwrap_or("");
        let (process, pid) = parse_ss_process(proc_col);
        entries.push(PortEntry {
            proto,
            port,
            bind_addr: crate::notifications::sanitize_ipc_text(addr),
            process,
            pid,
        });
    }
    entries.sort_by(|a, b| {
        (a.port, &a.proto, &a.bind_addr, a.pid).cmp(&(b.port, &b.proto, &b.bind_addr, b.pid))
    });
    entries.dedup_by(|a, b| {
        a.port == b.port && a.proto == b.proto && a.bind_addr == b.bind_addr && a.pid == b.pid
    });
    entries
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_ss_process(raw: &str) -> (String, Option<u32>) {
    // users:(("node",pid=1234,fd=21))
    let mut name = "system".to_string();
    let mut pid = None;
    if let Some(pid_marker) = raw.rfind("\",pid=") {
        let after_pid = &raw[pid_marker + 6..];
        let digits: String = after_pid.chars().take_while(|c| c.is_ascii_digit()).collect();
        let tail = &after_pid[digits.len()..];
        let valid_tail = if let Some(after_fd) = tail.strip_prefix(",fd=") {
            let fd_len = after_fd.chars().take_while(|c| c.is_ascii_digit()).count();
            fd_len > 0 && after_fd.as_bytes().get(fd_len) == Some(&b')')
        } else {
            tail.starts_with(')')
        };
        if !digits.is_empty() && valid_tail {
            pid = digits.parse::<u32>().ok();
        }
        let prefix = &raw[..pid_marker];
        if let Some(open_idx) = prefix.rfind("(\"") {
            let clean = crate::notifications::sanitize_ipc_text(&prefix[open_idx + 2..]);
            if !clean.is_empty() {
                name = clean;
            }
        }
    } else if let Some(open_q) = raw.find('"') {
        let after_open = &raw[open_q + 1..];
        if let Some(close_q) = after_open.find('"') {
            let clean = crate::notifications::sanitize_ipc_text(&after_open[..close_q]);
            if !clean.is_empty() {
                name = clean;
            }
        }
    }
    (name, pid)
}

fn read_hostname() -> String {
    #[cfg(target_os = "macos")]
    {
        Command::new("/bin/hostname")
            .args(["-s"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| crate::notifications::sanitize_ipc_text(&String::from_utf8_lossy(&o.stdout)))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "termos-mac".to_string())
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var("COMPUTERNAME")
            .ok()
            .map(|s| crate::notifications::sanitize_ipc_text(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "termos-win".to_string())
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        fs::read_to_string("/etc/hostname")
            .ok()
            .map(|s| crate::notifications::sanitize_ipc_text(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "termos-host".to_string())
    }
}

fn read_kernel() -> String {
    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/uname")
            .args(["-r"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                let raw = String::from_utf8_lossy(&o.stdout);
                format!("Darwin {}", crate::notifications::sanitize_ipc_text(raw.trim()))
            })
            .filter(|s| s.len() > 7)
            .unwrap_or_else(|| "macOS".to_string())
    }
    #[cfg(target_os = "windows")]
    {
        format!("Windows {}", std::env::consts::ARCH)
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        fs::read_to_string("/proc/sys/kernel/osrelease")
            .ok()
            .map(|s| {
                crate::notifications::sanitize_ipc_text(
                    s.trim().split('-').next().unwrap_or("linux"),
                )
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "linux".to_string())
    }
}

fn read_uptime() -> u64 {
    #[cfg(target_os = "macos")]
    {
        let Ok(out) = Command::new("/usr/sbin/sysctl")
            .args(["-n", "kern.boottime"])
            .output()
        else {
            return 0;
        };
        if !out.status.success() {
            return 0;
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        let Some(boot_sec) = parse_macos_boottime(&raw) else {
            return 0;
        };
        let now_sec = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        now_sec.saturating_sub(boot_sec)
    }
    #[cfg(target_os = "windows")]
    {
        win_ffis::uptime_secs()
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
            .map(|v| v as u64)
            .unwrap_or(0)
    }
}

fn read_loadavg() -> (f64, f64, f64) {
    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/sbin/sysctl")
            .args(["-n", "vm.loadavg"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| parse_macos_loadavg(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or((0.0, 0.0, 0.0))
    }
    #[cfg(target_os = "windows")]
    {
        (0.0, 0.0, 0.0)
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let Ok(raw) = fs::read_to_string("/proc/loadavg") else {
            return (0.0, 0.0, 0.0);
        };
        let nums: Vec<f64> = raw
            .split_whitespace()
            .take(3)
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if nums.len() == 3 {
            (nums[0], nums[1], nums[2])
        } else {
            (0.0, 0.0, 0.0)
        }
    }
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_proc_stat_ticks(stat: &str) -> Option<(u64, u64)> {
    let after_comm = stat.rsplit_once(')')?.1;
    let parts: Vec<&str> = after_comm.split_whitespace().collect();
    let utime: u64 = parts.get(11)?.parse().ok()?;
    let stime: u64 = parts.get(12)?.parse().ok()?;
    let starttime: u64 = parts.get(19)?.parse().ok()?;
    Some((starttime, utime.saturating_add(stime)))
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn is_ignored_net_iface(name: &str) -> bool {
    name == "lo"
        || name.starts_with("docker")
        || name.starts_with("veth")
        || name.starts_with("br-")
        || name.starts_with("virbr")
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_proc_net_dev(raw: &str) -> Vec<(String, u64, u64)> {
    let mut out = Vec::new();
    for line in raw.lines().skip(2) {
        let Some((iface_part, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = crate::notifications::sanitize_ipc_text(iface_part.trim());
        if iface.is_empty() || is_ignored_net_iface(&iface) {
            continue;
        }
        let cols: Vec<&str> = rest.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        let Ok(rx_bytes) = cols[0].parse::<u64>() else {
            continue;
        };
        let Ok(tx_bytes) = cols[8].parse::<u64>() else {
            continue;
        };
        out.push((iface, rx_bytes, tx_bytes));
    }
    out
}