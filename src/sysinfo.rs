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
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    proc_prev_total_cpu_ticks: u64,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    wsl_last_seq: u64,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    wsl_prev_cpu: Option<(u64, u64)>,
    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    wsl_last_net_sample: Option<Instant>,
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
            proc_prev_total_cpu_ticks: 0,
            wsl_last_seq: 0,
            wsl_prev_cpu: None,
            wsl_last_net_sample: None,
            refresh_counter: 0,
        };
        s.refresh(false);
        s
    }

    pub fn shutdown_background() {
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        shutdown_wsl_host_worker();
    }

    pub fn refresh(&mut self, include_monitor: bool) {
        #[cfg(target_os = "macos")]
        let should_sample_fast = self.refresh_counter.is_multiple_of(4);
        #[cfg(not(target_os = "macos"))]
        let should_sample_fast = true;

        let proc_tick = self.refresh_counter.is_multiple_of(4) || self.processes.is_empty();
        let slow_tick = self.refresh_counter.is_multiple_of(12);

        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        let mut used_wsl_host = false;
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        if is_wsl() {
            if let Some(snap) = poll_wsl_host_snapshot()
                && snap.seq > 0
            {
                used_wsl_host = true;
                if snap.seq > self.wsl_last_seq {
                    self.apply_wsl_host_snapshot(&snap);
                    self.wsl_last_seq = snap.seq;
                }
                self.load_avg = read_loadavg();
                if include_monitor && proc_tick {
                    self.update_linux_total_cpu_ticks_only();
                    self.sample_processes(64);
                }
                if include_monitor && (slow_tick || self.ports.is_empty()) {
                    self.ports = read_listening_ports();
                }
            }
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        let used_wsl_host = false;

        if !used_wsl_host {
            if should_sample_fast {
                self.uptime_secs = read_uptime();
                self.load_avg = read_loadavg();
                self.sample_cpu();
                self.sample_mem();
            }
            if include_monitor && should_sample_fast {
                self.sample_net();
                self.sample_disk_io();
                if proc_tick {
                    self.sample_processes(64);
                }
            }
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
        }
        self.refresh_counter = self.refresh_counter.wrapping_add(1);
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    fn update_linux_total_cpu_ticks_only(&mut self) {
        if let Ok(raw) = fs::read_to_string("/proc/stat")
            && let Some(line) = raw.lines().next()
            && line.starts_with("cpu")
        {
            let total: u64 = line
                .split_whitespace()
                .skip(1)
                .filter_map(|v| v.parse::<u64>().ok())
                .fold(0u64, u64::saturating_add);
            self.prev_total_cpu_ticks = total;
        }
    }

    #[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
    fn apply_wsl_host_snapshot(&mut self, snap: &WslHostSnapshot) {
        if snap.uptime_secs > 0 {
            self.uptime_secs = snap.uptime_secs;
        }
        if let Some((idle, total, cores)) = snap.cpu_times {
            let ncpu = cores.max(1);
            if let Some((prev_idle, prev_total)) = self.wsl_prev_cpu {
                let d_total = total.saturating_sub(prev_total);
                if d_total > 0 {
                    let d_idle = idle.saturating_sub(prev_idle);
                    let pct = d_total
                        .saturating_sub(d_idle)
                        .saturating_mul(100)
                        .checked_div(d_total)
                        .unwrap_or(0)
                        .min(100) as u16;
                    self.cpu_total_pct = pct;
                    self.cpu_peak_pct = self.cpu_peak_pct.max(pct);
                    self.cpu_cores_pct = vec![pct; ncpu];
                    push_capped(&mut self.cpu_history, pct as u64, HISTORY_CAP);
                }
            } else {
                self.cpu_cores_pct = vec![self.cpu_total_pct; ncpu];
            }
            self.wsl_prev_cpu = Some((idle, total));
        }

        if let Some((total_mb, used_mb, swap_total_mb, swap_used_mb)) = snap.mem_mb {
            self.mem_total_mb = total_mb;
            self.mem_used_mb = used_mb.min(total_mb);
            self.swap_total_mb = swap_total_mb;
            self.swap_used_mb = swap_used_mb.min(swap_total_mb);
            let pct_u16 = self.mem_pct();
            self.mem_peak_pct = self.mem_peak_pct.max(pct_u16);
            push_capped(&mut self.mem_history, pct_u16 as u64, HISTORY_CAP);
        }

        if let Some((bat, chg)) = snap.battery {
            self.battery_pct = bat;
            self.battery_charging = chg;
        }

        if let Some((used_bytes, total_bytes)) = snap.disk_cap_bytes
            && total_bytes > 0
        {
            let gib = 1_073_741_824.0;
            self.disk_used_gb = used_bytes as f64 / gib;
            self.disk_total_gb = total_bytes as f64 / gib;
        }

        if let Some((read_bps, write_bps)) = snap.disk_io_bps {
            self.disk_io.read_bytes_per_sec = read_bps;
            self.disk_io.write_bytes_per_sec = write_bps;
            self.disk_io.read_peak_bps = self.disk_io.read_peak_bps.max(read_bps);
            self.disk_io.write_peak_bps = self.disk_io.write_peak_bps.max(write_bps);
            push_capped(&mut self.disk_io.read_history, read_bps, HISTORY_CAP);
            push_capped(&mut self.disk_io.write_history, write_bps, HISTORY_CAP);
        }

        if !snap.net_counters.is_empty() {
            let now = snap.sampled_at;
            let dt = self
                .wsl_last_net_sample
                .map(|prev| now.duration_since(prev).as_secs_f64().max(0.2))
                .unwrap_or(1.0);
            self.wsl_last_net_sample = Some(now);

            let counters: Vec<(String, u64, u64)> = snap
                .net_counters
                .iter()
                .map(|(n, rx, tx, _)| (n.clone(), *rx, *tx))
                .collect();
            self.apply_net_counters(&counters, dt);

            let has_wifi = snap.net_counters.iter().any(|(_, _, _, k)| *k == NetKind::Wifi);
            let active_kind = snap
                .net_counters
                .iter()
                .find(|(n, _, _, _)| n == &self.net.iface)
                .map(|(_, _, _, k)| *k)
                .unwrap_or(if has_wifi {
                    NetKind::Wifi
                } else {
                    NetKind::Ethernet
                });
            self.net_kind = active_kind;
        } else {
            self.net_kind = NetKind::Offline;
        }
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

        self.apply_net_counters(&counters, dt);
    }

    fn apply_net_counters(&mut self, counters: &[(String, u64, u64)], dt: f64) {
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
        for (iface, rx, tx) in counters {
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
            let num_cores = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or_else(|_| self.cpu_cores_pct.len().max(1)) as f64;
            let cur_total_ticks = self.prev_total_cpu_ticks;
            let total_delta = if self.proc_prev_total_cpu_ticks > 0 {
                cur_total_ticks.saturating_sub(self.proc_prev_total_cpu_ticks)
            } else {
                self.last_total_cpu_delta
            };
            self.proc_prev_total_cpu_ticks = cur_total_ticks;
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

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn is_whole_block_device(dev: &str) -> bool {
    if dev.is_empty()
        || dev.starts_with("loop")
        || dev.starts_with("ram")
        || dev.starts_with("dm-")
        || dev.starts_with("sr")
        || dev.starts_with("zram")
    {
        return false;
    }
    if let Some(rest) = dev.strip_prefix("nvme") {
        // nvme0n1 is whole; nvme0n1p1 is a partition
        return rest.contains('n') && !rest.split('n').nth(1).is_some_and(|s| s.contains('p'));
    }
    if let Some(rest) = dev.strip_prefix("mmcblk") {
        // mmcblk0 is whole; mmcblk0p1 is a partition
        return !rest.contains('p');
    }
    if dev.starts_with("sd")
        || dev.starts_with("vd")
        || dev.starts_with("hd")
        || dev.starts_with("xvd")
    {
        return !dev.chars().last().is_some_and(|c| c.is_ascii_digit());
    }
    false
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_proc_diskstats(raw: &str) -> (u64, u64) {
    let mut read_sectors = 0u64;
    let mut write_sectors = 0u64;
    for line in raw.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }
        if !is_whole_block_device(cols[2]) {
            continue;
        }
        let r = cols[5].parse::<u64>().unwrap_or(0);
        let w = cols[9].parse::<u64>().unwrap_or(0);
        read_sectors = read_sectors.saturating_add(r);
        write_sectors = write_sectors.saturating_add(w);
    }
    (read_sectors, write_sectors)
}

#[cfg(target_os = "macos")]
fn read_macos_net_counters() -> Vec<(String, u64, u64)> {
    let default_iface = Command::new("/sbin/route")
        .args(["-n", "get", "default"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| parse_macos_default_iface(&String::from_utf8_lossy(&o.stdout)));
    let Ok(out) = Command::new("/usr/sbin/netstat").args(["-ibn"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_macos_netstat_ibn(&String::from_utf8_lossy(&out.stdout), default_iface.as_deref())
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_netstat_ibn(raw: &str, default_iface: Option<&str>) -> Vec<(String, u64, u64)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in raw.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }
        let iface = cols[0].trim_end_matches('*');
        if iface.is_empty()
            || iface.starts_with("lo")
            || iface.starts_with("gif")
            || iface.starts_with("stf")
            || iface.starts_with("utun")
            || iface.starts_with("awdl")
            || iface.starts_with("llw")
        {
            continue;
        }
        if !cols.iter().any(|c| c.starts_with("<Link#")) {
            continue;
        }
        if !seen.insert(iface.to_string()) {
            continue;
        }
        // Standard netstat -ibn Link row: Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes [Coll]
        let (ib_idx, ob_idx) = if cols.len() >= 11 { (6, 9) } else { (5, 8) };
        let Ok(ibytes) = cols[ib_idx].parse::<u64>() else {
            continue;
        };
        let Ok(obytes) = cols[ob_idx].parse::<u64>() else {
            continue;
        };
        out.push((iface.to_string(), ibytes, obytes));
    }
    if let Some(def) = default_iface
        && let Some(pos) = out.iter().position(|(n, _, _)| n == def)
        && pos > 0
    {
        let item = out.remove(pos);
        out.insert(0, item);
    }
    out
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_proc_stat_starttime(stat: &str) -> Option<u64> {
    let after_comm = stat.rsplit_once(')')?.1;
    // Field 3 (state) is index 0 after ')'; field 22 (starttime) is index 19.
    after_comm.split_whitespace().nth(19)?.parse().ok()
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_proc_status_uids(status: &str) -> Option<(u32, u32)> {
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            let mut parts = rest.split_whitespace();
            let ruid = parts.next()?.parse().ok()?;
            let euid = parts.next()?.parse().ok()?;
            return Some((ruid, euid));
        }
    }
    None
}

fn read_battery_status() -> (Option<u8>, bool) {
    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/pmset")
            .args(["-g", "batt"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| parse_macos_pmset_batt(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or((None, false))
    }
    #[cfg(target_os = "windows")]
    {
        win_ffis::battery_status()
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let Ok(rd) = fs::read_dir("/sys/class/power_supply") else {
            return (None, false);
        };
        for entry in rd.flatten().take(16) {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("BAT") {
                continue;
            }
            let dir = entry.path();
            if let Ok(cap_s) = fs::read_to_string(dir.join("capacity")) {
                if let Ok(pct) = cap_s.trim().parse::<u8>() {
                    let status = fs::read_to_string(dir.join("status")).unwrap_or_default();
                    let charging = matches!(status.trim(), "Charging" | "Full" | "Not charging");
                    return (Some(pct.min(100)), charging);
                }
            }
        }
        (None, false)
    }
}

fn read_network_kind() -> NetKind {
    #[cfg(target_os = "macos")]
    {
        let Ok(out) = Command::new("/sbin/route")
            .args(["-n", "get", "default"])
            .output()
        else {
            return NetKind::Offline;
        };
        if !out.status.success() {
            return NetKind::Offline;
        }
        let Some(iface) = parse_macos_default_iface(&String::from_utf8_lossy(&out.stdout)) else {
            return NetKind::Offline;
        };
        if let Ok(wifi_out) = Command::new("/usr/sbin/networksetup")
            .args(["-getairportnetwork", &iface])
            .output()
            && wifi_out.status.success()
        {
            let s = String::from_utf8_lossy(&wifi_out.stdout);
            if s.contains("Current Wi-Fi Network") {
                return NetKind::Wifi;
            }
        }
        NetKind::Ethernet
    }
    #[cfg(target_os = "windows")]
    {
        if read_windows_net_counters().is_empty() {
            NetKind::Offline
        } else {
            NetKind::Ethernet
        }
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let Ok(rd) = fs::read_dir("/sys/class/net") else {
            return NetKind::Offline;
        };
        let mut has_eth = false;
        for entry in rd.flatten().take(32) {
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "lo"
                || name.starts_with("docker")
                || name.starts_with("veth")
                || name.starts_with("br-")
            {
                continue;
            }
            let dir = entry.path();
            let state = fs::read_to_string(dir.join("operstate")).unwrap_or_default();
            if state.trim() != "up" {
                continue;
            }
            if dir.join("wireless").is_dir() || name.starts_with("wl") {
                return NetKind::Wifi;
            }
            has_eth = true;
        }
        if has_eth {
            NetKind::Ethernet
        } else {
            NetKind::Offline
        }
    }
}

pub fn read_audio_volume() -> Option<(u8, bool)> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "set v to get volume settings\n(output volume of v as string) & \",\" & (output muted of v as string)",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_macos_audio_volume(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(target_os = "windows")]
    {
        None
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        // Try PipeWire wpctl first
        if let Ok(out) = Command::new("wpctl")
            .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
            .output()
            && out.status.success()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            let muted = s.contains("MUTED");
            for tok in s.split_whitespace() {
                if let Ok(v) = tok.parse::<f32>() {
                    return Some(((v * 100.0).round().clamp(0.0, 150.0) as u8, muted));
                }
            }
        }
        // Try PulseAudio pactl
        if let Ok(out) = Command::new("pactl")
            .args(["get-sink-volume", "@DEFAULT_SINK@"])
            .output()
            && out.status.success()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            for tok in s.split_whitespace() {
                if let Some(num) = tok.strip_suffix('%')
                    && let Ok(pct) = num.parse::<u8>()
                {
                    let muted = Command::new("pactl")
                        .args(["get-sink-mute", "@DEFAULT_SINK@"])
                        .output()
                        .map(|o| String::from_utf8_lossy(&o.stdout).contains("yes"))
                        .unwrap_or(false);
                    return Some((pct.min(150), muted));
                }
            }
        }
        None
    }
}

pub fn adjust_audio_volume(delta_pct: i8) {
    #[cfg(target_os = "macos")]
    {
        let script = if delta_pct == 0 {
            "set volume output muted (not (output muted of (get volume settings)))".to_string()
        } else {
            format!(
                "set cur to output volume of (get volume settings)\n\
                 set nxt to cur + ({delta_pct})\n\
                 if nxt < 0 then set nxt to 0\n\
                 if nxt > 100 then set nxt to 100\n\
                 set volume output volume nxt"
            )
        };
        let _ = Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .status();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = delta_pct;
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        if delta_pct == 0 {
            let _ = Command::new("wpctl")
                .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                .status()
                .or_else(|_| {
                    Command::new("pactl")
                        .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
                        .status()
                });
            return;
        }
        let wp_arg = if delta_pct > 0 {
            format!("{}%+", delta_pct)
        } else {
            format!("{}%-", delta_pct.unsigned_abs())
        };
        let pa_arg = if delta_pct > 0 {
            format!("+{}%", delta_pct)
        } else {
            format!("-{}%", delta_pct.unsigned_abs())
        };
        let _ = Command::new("wpctl")
            .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &wp_arg])
            .status()
            .or_else(|_| {
                Command::new("pactl")
                    .args(["set-sink-volume", "@DEFAULT_SINK@", &pa_arg])
                    .status()
            });
    }
}


// --- WSL2 Windows host telemetry bridge ---

pub fn is_wsl() -> bool {
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        static IS_WSL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *IS_WSL.get_or_init(|| {
            let check = |path: &str| {
                fs::read_to_string(path)
                    .map(|s| {
                        let lower = s.to_ascii_lowercase();
                        lower.contains("microsoft") || lower.contains("wsl")
                    })
                    .unwrap_or(false)
            };
            check("/proc/sys/kernel/osrelease") || check("/proc/version")
        })
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        false
    }
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone)]
struct WslHostSnapshot {
    seq: u64,
    sampled_at: Instant,
    cpu_times: Option<(u64, u64, usize)>,
    mem_mb: Option<(u64, u64, u64, u64)>,
    uptime_secs: u64,
    battery: Option<(Option<u8>, bool)>,
    disk_cap_bytes: Option<(u64, u64)>,
    disk_io_bps: Option<(u64, u64)>,
    net_counters: Vec<(String, u64, u64, NetKind)>,
}

impl Default for WslHostSnapshot {
    fn default() -> Self {
        Self {
            seq: 0,
            sampled_at: Instant::now(),
            cpu_times: None,
            mem_mb: None,
            uptime_secs: 0,
            battery: None,
            disk_cap_bytes: None,
            disk_io_bps: None,
            net_counters: Vec::new(),
        }
    }
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_wsl_host_line(line: &str, draft: &mut WslHostSnapshot) -> bool {
    let trimmed = line.trim();
    if trimmed == "END" {
        return true;
    }
    let parts: Vec<&str> = trimmed.split('|').collect();
    match parts.first().copied() {
        Some("CPU") if parts.len() >= 4 => {
            if let (Ok(idle), Ok(total), Ok(cores)) = (
                parts[1].parse::<u64>(),
                parts[2].parse::<u64>(),
                parts[3].parse::<usize>(),
            ) {
                draft.cpu_times = Some((idle, total, cores.max(1)));
            }
        }
        Some("MEM") if parts.len() >= 5 => {
            if let (Ok(tot), Ok(used), Ok(sw_tot), Ok(sw_used)) = (
                parts[1].parse::<u64>(),
                parts[2].parse::<u64>(),
                parts[3].parse::<u64>(),
                parts[4].parse::<u64>(),
            ) {
                draft.mem_mb = Some((tot, used, sw_tot, sw_used));
            }
        }
        Some("UP") if parts.len() >= 2 => {
            if let Ok(up) = parts[1].parse::<u64>() {
                draft.uptime_secs = up;
            }
        }
        Some("BAT") if parts.len() >= 3 => {
            let pct = parts[1]
                .parse::<i16>()
                .ok()
                .filter(|&v| (0..=100).contains(&v))
                .map(|v| v as u8);
            let chg = parts[2] == "1";
            draft.battery = Some((pct, chg));
        }
        Some("DISKCAP") if parts.len() >= 3 => {
            if let (Ok(used), Ok(tot)) = (parts[1].parse::<u64>(), parts[2].parse::<u64>()) {
                draft.disk_cap_bytes = Some((used, tot));
            }
        }
        Some("DISKIO") if parts.len() >= 3 => {
            if let (Ok(r), Ok(w)) = (parts[1].parse::<u64>(), parts[2].parse::<u64>()) {
                draft.disk_io_bps = Some((r, w));
            }
        }
        Some("NET") if parts.len() >= 5 => {
            let name = crate::notifications::sanitize_ipc_text(parts[1].trim());
            if !name.is_empty()
                && let (Ok(rx), Ok(tx)) = (parts[2].parse::<u64>(), parts[3].parse::<u64>())
            {
                let kind = if parts[4] == "wifi" {
                    NetKind::Wifi
                } else {
                    NetKind::Ethernet
                };
                draft.net_counters.push((name, rx, tx, kind));
            }
        }
        _ => {}
    }
    false
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
static WSL_HOST_CHILD: std::sync::OnceLock<std::sync::Mutex<Option<std::process::Child>>> =
    std::sync::OnceLock::new();

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn find_wsl_powershell() -> Option<&'static str> {
    const CANDIDATES: [&str; 2] = [
        "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe",
        "/mnt/c/Program Files/PowerShell/7/pwsh.exe",
    ];
    for c in CANDIDATES {
        if std::path::Path::new(c).is_file() {
            return Some(c);
        }
    }
    Some("powershell.exe")
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
const WSL_HOST_PS_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class TermosWinHost {
    [StructLayout(LayoutKind.Sequential)]
    public struct FILETIME { public uint Low; public uint High; }
    [StructLayout(LayoutKind.Sequential)]
    public struct MEMORYSTATUSEX {
        public uint dwLength;
        public uint dwMemoryLoad;
        public ulong ullTotalPhys;
        public ulong ullAvailPhys;
        public ulong ullTotalPageFile;
        public ulong ullAvailPageFile;
        public ulong ullTotalVirtual;
        public ulong ullAvailVirtual;
        public ulong ullAvailExtendedVirtual;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct SYSTEM_POWER_STATUS {
        public byte ACLineStatus;
        public byte BatteryFlag;
        public byte BatteryLifePercent;
        public byte SystemStatusFlag;
        public uint BatteryLifeTime;
        public uint BatteryFullLifeTime;
    }
    [DllImport("kernel32.dll", SetLastError=true)]
    public static extern bool GetSystemTimes(out FILETIME idle, out FILETIME kernel, out FILETIME user);
    [DllImport("kernel32.dll", SetLastError=true)]
    public static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX mem);
    [DllImport("kernel32.dll")]
    public static extern ulong GetTickCount64();
    [DllImport("kernel32.dll", SetLastError=true)]
    public static extern bool GetSystemPowerStatus(out SYSTEM_POWER_STATUS sps);

    public static string CpuLine() {
        FILETIME i, k, u;
        if (!GetSystemTimes(out i, out k, out u)) return "";
        ulong idle = ((ulong)i.High << 32) | i.Low;
        ulong total = (((ulong)k.High << 32) | k.Low) + (((ulong)u.High << 32) | u.Low);
        return "CPU|" + idle + "|" + total + "|" + Environment.ProcessorCount;
    }
    public static string MemLine() {
        var m = new MEMORYSTATUSEX();
        m.dwLength = (uint)Marshal.SizeOf(typeof(MEMORYSTATUSEX));
        if (!GlobalMemoryStatusEx(ref m)) return "";
        ulong mib = 1048576UL;
        ulong tot = m.ullTotalPhys / mib;
        ulong used = (m.ullTotalPhys > m.ullAvailPhys ? m.ullTotalPhys - m.ullAvailPhys : 0UL) / mib;
        ulong swTot = (m.ullTotalPageFile > m.ullTotalPhys ? m.ullTotalPageFile - m.ullTotalPhys : 0UL) / mib;
        ulong pgUsed = m.ullTotalPageFile > m.ullAvailPageFile ? m.ullTotalPageFile - m.ullAvailPageFile : 0UL;
        ulong phUsed = m.ullTotalPhys > m.ullAvailPhys ? m.ullTotalPhys - m.ullAvailPhys : 0UL;
        ulong swUsed = (pgUsed > phUsed ? pgUsed - phUsed : 0UL) / mib;
        return "MEM|" + tot + "|" + used + "|" + swTot + "|" + swUsed;
    }
    public static string BatLine() {
        SYSTEM_POWER_STATUS s;
        if (!GetSystemPowerStatus(out s)) return "BAT|-1|0";
        if (s.BatteryFlag == 128 || s.BatteryLifePercent > 100) return "BAT|-1|0";
        int chg = (s.ACLineStatus == 1 || (s.BatteryFlag & 8) != 0) ? 1 : 0;
        return "BAT|" + s.BatteryLifePercent + "|" + chg;
    }
    public static string UpLine() {
        return "UP|" + (GetTickCount64() / 1000UL);
    }
}
"@
$rdCounter = $null; $wrCounter = $null
try {
    $rdCounter = New-Object System.Diagnostics.PerformanceCounter("PhysicalDisk", "Disk Read Bytes/sec", "_Total")
    $wrCounter = New-Object System.Diagnostics.PerformanceCounter("PhysicalDisk", "Disk Write Bytes/sec", "_Total")
    $null = $rdCounter.NextValue()
    $null = $wrCounter.NextValue()
} catch {}
$tick = 0
while ($true) {
    try {
        $lines = New-Object System.Collections.Generic.List[string]
        $c = [TermosWinHost]::CpuLine(); if ($c) { $lines.Add($c) }
        $m = [TermosWinHost]::MemLine(); if ($m) { $lines.Add($m) }
        $lines.Add([TermosWinHost]::UpLine())
        if ($tick % 5 -eq 0) {
            $lines.Add([TermosWinHost]::BatLine())
            try {
                $drv = [System.IO.DriveInfo]::new("C")
                if ($drv.IsReady -and $drv.TotalSize -gt 0) {
                    $used = $drv.TotalSize - $drv.AvailableFreeSpace
                    $lines.Add("DISKCAP|" + $used + "|" + $drv.TotalSize)
                }
            } catch {}
        }
        if ($rdCounter -and $wrCounter) {
            try {
                $r = [long][Math]::Max(0, [Math]::Round($rdCounter.NextValue()))
                $w = [long][Math]::Max(0, [Math]::Round($wrCounter.NextValue()))
                $lines.Add("DISKIO|" + $r + "|" + $w)
            } catch {}
        }
        try {
            foreach ($ni in [System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
                if ($ni.OperationalStatus -ne 'Up') { continue }
                $t = $ni.NetworkInterfaceType.ToString()
                if ($t -eq 'Loopback' -or $t -eq 'Tunnel') { continue }
                $st = $ni.GetIPStatistics()
                $rx = [long]$st.BytesReceived
                $tx = [long]$st.BytesSent
                if ($rx -gt 0 -or $tx -gt 0) {
                    $nm = $ni.Name.Replace('|', ' ')
                    $kind = if ($t -eq 'Wireless80211') { 'wifi' } else { 'eth' }
                    $lines.Add("NET|" + $nm + "|" + $rx + "|" + $tx + "|" + $kind)
                }
            }
        } catch {}
        $lines.Add("END")
        [Console]::Out.WriteLine(($lines -join "`n"))
        [Console]::Out.Flush()
    } catch { break }
    $tick++
    Start-Sleep -Milliseconds 1000
}
"#;

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn encode_powershell_utf16le_base64(script: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for u in script.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn poll_wsl_host_snapshot() -> Option<WslHostSnapshot> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    static CACHE: std::sync::OnceLock<std::sync::Mutex<WslHostSnapshot>> =
        std::sync::OnceLock::new();
    static STARTED: std::sync::OnceLock<()> = std::sync::OnceLock::new();

    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(WslHostSnapshot::default()));
    STARTED.get_or_init(|| {
        let Some(ps_bin) = find_wsl_powershell() else {
            return;
        };
        let child_slot = WSL_HOST_CHILD.get_or_init(|| std::sync::Mutex::new(None));
        std::thread::spawn(move || {
            let encoded_cmd = encode_powershell_utf16le_base64(WSL_HOST_PS_SCRIPT);
            let Ok(mut child) = Command::new(ps_bin)
                .args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-EncodedCommand",
                    &encoded_cmd,
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            else {
                return;
            };
            let Some(stdout) = child.stdout.take() else {
                let _ = child.kill();
                let _ = child.wait();
                return;
            };
            if let Ok(mut slot) = child_slot.lock() {
                *slot = Some(child);
            }

            let reader = BufReader::new(stdout);
            let mut draft = WslHostSnapshot::default();
            let mut seq = 0u64;
            for line_res in reader.lines() {
                let Ok(line) = line_res else {
                    break;
                };
                if parse_wsl_host_line(&line, &mut draft) {
                    seq = seq.saturating_add(1);
                    let now = Instant::now();
                    if let Ok(mut guard) = cache.lock() {
                        if draft.battery.is_none() {
                            draft.battery = guard.battery;
                        }
                        if draft.disk_cap_bytes.is_none() {
                            draft.disk_cap_bytes = guard.disk_cap_bytes;
                        }
                        draft.seq = seq;
                        draft.sampled_at = now;
                        *guard = draft;
                    }
                    draft = WslHostSnapshot::default();
                }
            }
            shutdown_wsl_host_worker();
        });
    });

    cache.lock().ok().map(|g| g.clone())
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn shutdown_wsl_host_worker() {
    if let Some(slot) = WSL_HOST_CHILD.get()
        && let Ok(mut guard) = slot.lock()
        && let Some(mut child) = guard.take()
    {
        let _ = child.kill();
        let _ = child.wait();
    }
}

// --- Windows telemetry & parsers ---

#[cfg(target_os = "windows")]
mod win_ffis {
    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    impl FileTime {
        fn as_u64(self) -> u64 {
            ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
        }
    }

    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    unsafe extern "system" {
        fn GetSystemTimes(
            lp_idle_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        fn GetTickCount64() -> u64;
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
        fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
    }

    pub fn system_times() -> Option<(u64, u64)> {
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        let idle_u = idle.as_u64();
        let total_u = kernel.as_u64().saturating_add(user.as_u64());
        Some((idle_u, total_u))
    }

    pub fn memory_status() -> Option<(u64, u64, u64, u64)> {
        let mut ms = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut ms) };
        if ok == 0 {
            return None;
        }
        let mib = 1024 * 1024;
        let total_mb = ms.ull_total_phys / mib;
        let used_mb = ms.ull_total_phys.saturating_sub(ms.ull_avail_phys) / mib;
        let swap_total_mb = ms.ull_total_page_file.saturating_sub(ms.ull_total_phys) / mib;
        let page_used = ms.ull_total_page_file.saturating_sub(ms.ull_avail_page_file);
        let swap_used_mb = page_used.saturating_sub(ms.ull_total_phys.saturating_sub(ms.ull_avail_phys)) / mib;
        Some((total_mb, used_mb, swap_total_mb, swap_used_mb))
    }

    pub fn uptime_secs() -> u64 {
        unsafe { GetTickCount64() / 1000 }
    }

    pub fn root_disk_gb() -> Option<(f64, f64)> {
        let path: Vec<u16> = "C:\\\0".encode_utf16().collect();
        let mut avail = 0u64;
        let mut total = 0u64;
        let mut free = 0u64;
        let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut avail, &mut total, &mut free) };
        if ok == 0 || total == 0 {
            return None;
        }
        let gib = 1_073_741_824.0;
        let used = total.saturating_sub(free) as f64 / gib;
        let tot = total as f64 / gib;
        Some((used, tot))
    }

    pub fn battery_status() -> (Option<u8>, bool) {
        let mut sps = SystemPowerStatus::default();
        let ok = unsafe { GetSystemPowerStatus(&mut sps) };
        if ok == 0 || sps.battery_flag == 128 || sps.battery_life_percent > 100 {
            return (None, false);
        }
        let charging = sps.ac_line_status == 1 || (sps.battery_flag & 8) != 0;
        (Some(sps.battery_life_percent), charging)
    }
}

#[cfg(target_os = "windows")]
#[derive(Default, Clone)]
struct WinSlowSnapshot {
    net_counters: Vec<(String, u64, u64)>,
    disk_read_bps: u64,
    disk_write_bps: u64,
    processes: Vec<ProcEntry>,
    ports: Vec<PortEntry>,
}

#[cfg(target_os = "windows")]
fn win_slow_cache() -> &'static std::sync::Mutex<WinSlowSnapshot> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<WinSlowSnapshot>> =
        std::sync::OnceLock::new();
    static STARTED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(WinSlowSnapshot::default()));
    STARTED.get_or_init(|| {
        std::thread::spawn(move || {
            let mut prev_proc_cpu: HashMap<u32, f64> = HashMap::new();
            let mut prev_disk: Option<(u64, u64)> = None;
            let mut prev_time = Instant::now();
            loop {
                let ps_cmd = concat!(
                    "Write-Output '---NET---';",
                    "Get-NetAdapterStatistics | ForEach-Object { \"$($_.Name),$($_.ReceivedBytes),$($_.SentBytes)\" };",
                    "Write-Output '---DISK---';",
                    r#"$d = Get-CimInstance Win32_PerfRawData_PerfDisk_LogicalDisk -Filter "Name='_Total'";"#,
                    "if ($d) { Write-Output \"$($d.DiskReadBytesPersec),$($d.DiskWriteBytesPersec)\" };",
                    "Write-Output '---PROCS---';",
                    "Get-Process | ForEach-Object { $c = if ($null -eq $_.CPU) { 0 } else { [math]::Round($_.CPU, 3) }; \"$($_.Id),$($_.ProcessName),$c,$($_.WorkingSet64),$($_.Threads.Count)\" }"
                );
                let out = Command::new("powershell.exe")
                    .args(["-NoProfile", "-NonInteractive", "-Command", ps_cmd])
                    .output();
                let now = Instant::now();
                let dt = now.duration_since(prev_time).as_secs_f64().max(0.2);
                prev_time = now;

                let mut next = WinSlowSnapshot::default();
                if let Ok(o) = out
                    && o.status.success()
                {
                    let text = String::from_utf8_lossy(&o.stdout);
                    let mut section = "";
                    let mut net_lines = Vec::new();
                    let mut disk_line = "";
                    let mut proc_lines = Vec::new();
                    for line in text.lines() {
                        let t = line.trim();
                        if t == "---NET---" {
                            section = "net";
                            continue;
                        } else if t == "---DISK---" {
                            section = "disk";
                            continue;
                        } else if t == "---PROCS---" {
                            section = "procs";
                            continue;
                        }
                        match section {
                            "net" if !t.is_empty() => net_lines.push(t),
                            "disk" if !t.is_empty() && disk_line.is_empty() => disk_line = t,
                            "procs" if !t.is_empty() => proc_lines.push(t),
                            _ => {}
                        }
                    }
                    next.net_counters = parse_windows_net_csv(&net_lines.join("\n"));
                    if let Some((r_bytes, w_bytes)) = parse_windows_disk_io_line(disk_line) {
                        if let Some((pr, pw)) = prev_disk {
                            next.disk_read_bps = (r_bytes.saturating_sub(pr) as f64 / dt) as u64;
                            next.disk_write_bps = (w_bytes.saturating_sub(pw) as f64 / dt) as u64;
                        }
                        prev_disk = Some((r_bytes, w_bytes));
                    }
                    let (procs, next_cpu_map) =
                        parse_windows_procs_csv(&proc_lines.join("\n"), &prev_proc_cpu, dt);
                    prev_proc_cpu = next_cpu_map;
                    next.processes = procs;
                }

                if let Ok(nout) = Command::new("netstat").args(["-ano"]).output()
                    && nout.status.success()
                {
                    let mut pid_names: HashMap<u32, String> = HashMap::new();
                    for p in &next.processes {
                        pid_names.insert(p.pid, p.name.clone());
                    }
                    next.ports =
                        parse_windows_netstat_ano(&String::from_utf8_lossy(&nout.stdout), &pid_names);
                }

                if let Ok(mut guard) = cache.lock() {
                    *guard = next;
                }
                std::thread::sleep(std::time::Duration::from_millis(1500));
            }
        });
    });
    cache
}

#[cfg(target_os = "windows")]
fn read_windows_net_counters() -> Vec<(String, u64, u64)> {
    win_slow_cache()
        .lock()
        .map(|g| g.net_counters.clone())
        .unwrap_or_default()
}

#[cfg(target_os = "windows")]
fn read_windows_disk_io_bps() -> (u64, u64) {
    win_slow_cache()
        .lock()
        .map(|g| (g.disk_read_bps, g.disk_write_bps))
        .unwrap_or((0, 0))
}

#[cfg(target_os = "windows")]
fn read_windows_processes(limit: usize) -> Vec<ProcEntry> {
    let mut procs = win_slow_cache()
        .lock()
        .map(|g| g.processes.clone())
        .unwrap_or_default();
    procs.truncate(limit);
    procs
}

#[cfg(target_os = "windows")]
fn read_windows_listening_ports() -> Vec<PortEntry> {
    win_slow_cache()
        .lock()
        .map(|g| g.ports.clone())
        .unwrap_or_default()
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_windows_net_csv(raw: &str) -> Vec<(String, u64, u64)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.trim().split(',').collect();
        if parts.len() < 3 {
            continue;
        }
        let name = crate::notifications::sanitize_ipc_text(parts[0].trim_matches('"').trim());
        if name.is_empty() {
            continue;
        }
        let Ok(rx) = parts[1].trim_matches('"').trim().parse::<u64>() else {
            continue;
        };
        let Ok(tx) = parts[2].trim_matches('"').trim().parse::<u64>() else {
            continue;
        };
        if rx > 0 || tx > 0 {
            out.push((name, rx, tx));
        }
    }
    out
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_windows_disk_io_line(line: &str) -> Option<(u64, u64)> {
    let mut parts = line.trim().split(',');
    let r = parts.next()?.trim().parse::<u64>().ok()?;
    let w = parts.next()?.trim().parse::<u64>().ok()?;
    Some((r, w))
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_windows_procs_csv(
    raw: &str,
    prev_cpu: &HashMap<u32, f64>,
    dt_secs: f64,
) -> (Vec<ProcEntry>, HashMap<u32, f64>) {
    let mut out = Vec::new();
    let mut next_cpu = HashMap::new();
    let dt = dt_secs.max(0.1);
    for line in raw.lines() {
        let parts: Vec<&str> = line.trim().split(',').collect();
        if parts.len() < 5 {
            continue;
        }
        let Ok(pid) = parts[0].trim().parse::<u32>() else {
            continue;
        };
        let name = crate::notifications::sanitize_ipc_text(parts[1].trim());
        if name.is_empty() {
            continue;
        }
        let cpu_secs = parts[2].trim().parse::<f64>().unwrap_or(0.0);
        let rss_bytes = parts[3].trim().parse::<u64>().unwrap_or(0);
        let threads = parts[4].trim().parse::<u32>().unwrap_or(1).max(1);
        let cpu_pct = if let Some(&prev_s) = prev_cpu.get(&pid) {
            let d = (cpu_secs - prev_s).max(0.0);
            ((d / dt) * 100.0).clamp(0.0, 10000.0) as f32
        } else {
            0.0
        };
        next_cpu.insert(pid, cpu_secs);
        out.push(ProcEntry {
            pid,
            name,
            state: if cpu_pct > 0.5 { 'R' } else { 'S' },
            mem_mb: rss_bytes as f64 / 1_048_576.0,
            threads,
            cpu_pct,
        });
    }
    out.sort_by(|a, b| {
        let sa = a.mem_mb + (a.cpu_pct as f64) * 50.0;
        let sb = b.mem_mb + (b.cpu_pct as f64) * 50.0;
        sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
    });
    (out, next_cpu)
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_windows_netstat_ano(raw: &str, pid_names: &HashMap<u32, String>) -> Vec<PortEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let proto = cols[0].to_ascii_uppercase();
        if proto != "TCP" && proto != "UDP" {
            continue;
        }
        if proto == "TCP" && cols.get(3).copied() != Some("LISTENING") {
            continue;
        }
        let local = cols[1];
        let Some((addr, port_str)) = local.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        let pid = cols.last().and_then(|s| s.parse::<u32>().ok());
        let process = pid
            .and_then(|p| pid_names.get(&p).cloned())
            .unwrap_or_else(|| "system".to_string());
        out.push(PortEntry {
            proto,
            port,
            bind_addr: crate::notifications::sanitize_ipc_text(addr),
            process,
            pid,
        });
    }
    out.sort_by(|a, b| {
        (a.port, &a.proto, &a.bind_addr, a.pid).cmp(&(b.port, &b.proto, &b.bind_addr, b.pid))
    });
    out.dedup_by(|a, b| {
        a.port == b.port && a.proto == b.proto && a.bind_addr == b.bind_addr && a.pid == b.pid
    });
    out
}

// --- macOS telemetry parsers (compiled & unit-tested on all platforms) ---

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_boottime(raw: &str) -> Option<u64> {
    let idx = raw.find("sec = ")?;
    let rest = &raw[idx + 6..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_loadavg(raw: &str) -> Option<(f64, f64, f64)> {
    let cleaned = raw.trim().trim_matches(|c| c == '{' || c == '}');
    let nums: Vec<f64> = cleaned
        .split_whitespace()
        .take(3)
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    if nums.len() == 3 {
        Some((nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_ps_cpu(raw: &str, ncpu: usize) -> u16 {
    let total: f64 = raw
        .lines()
        .skip(1)
        .filter_map(|line| line.trim().parse::<f64>().ok())
        .sum();
    let cores = ncpu.max(1) as f64;
    (total / cores).round().clamp(0.0, 100.0) as u16
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_vm_stat(raw: &str) -> Option<(u64, u64)> {
    let mut page_size: u64 = 4096;
    let mut active = 0u64;
    let mut wired = 0u64;
    let mut compressed = 0u64;
    let mut inactive = 0u64;
    let mut speculative = 0u64;

    for line in raw.lines() {
        if let Some(idx) = line.find("page size of ") {
            let digits: String = line[idx + 13..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(ps) = digits.parse::<u64>()
                && ps > 0
            {
                page_size = ps;
            }
            continue;
        }
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let pages = val
            .trim()
            .trim_end_matches('.')
            .parse::<u64>()
            .unwrap_or(0);
        match key.trim() {
            "Pages active" => active = pages,
            "Pages wired down" => wired = pages,
            "Pages occupied by compressor" => compressed = pages,
            "Pages inactive" => inactive = pages,
            "Pages speculative" => speculative = pages,
            _ => {}
        }
    }
    let used_bytes = active
        .saturating_add(wired)
        .saturating_add(compressed)
        .saturating_mul(page_size);
    let cached_bytes = inactive
        .saturating_add(speculative)
        .saturating_mul(page_size);
    Some((used_bytes / (1024 * 1024), cached_bytes / (1024 * 1024)))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_swapusage(raw: &str) -> Option<(u64, u64)> {
    let parse_mb = |label: &str| -> Option<u64> {
        let idx = raw.find(label)?;
        let tok = raw[idx + label.len()..].split_whitespace().next()?;
        if let Some(num) = tok.strip_suffix('M') {
            num.parse::<f64>().ok().map(|v| v.round() as u64)
        } else if let Some(num) = tok.strip_suffix('G') {
            num.parse::<f64>().ok().map(|v| (v * 1024.0).round() as u64)
        } else if let Some(num) = tok.strip_suffix('K') {
            num.parse::<f64>().ok().map(|v| (v / 1024.0).round() as u64)
        } else {
            None
        }
    };
    let total = parse_mb("total = ")?;
    let used = parse_mb("used = ")?;
    Some((used, total))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_ps_procs(raw: &str, limit: usize) -> Vec<ProcEntry> {
    let mut list = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(Ok(pid)) = parts.next().map(str::parse::<u32>) else {
            continue;
        };
        let Some(state_s) = parts.next() else {
            continue;
        };
        let Some(Ok(cpu_pct)) = parts.next().map(str::parse::<f32>) else {
            continue;
        };
        let Some(Ok(rss_kb)) = parts.next().map(str::parse::<u64>) else {
            continue;
        };
        let comm_rest: String = parts.collect::<Vec<_>>().join(" ");
        let short_name = comm_rest.rsplit('/').next().unwrap_or(&comm_rest);
        let name = crate::notifications::sanitize_ipc_text(short_name);
        if name.is_empty() {
            continue;
        }
        list.push(ProcEntry {
            pid,
            name,
            state: state_s.chars().next().unwrap_or('S'),
            mem_mb: rss_kb as f64 / 1024.0,
            threads: 1,
            cpu_pct: if cpu_pct.is_finite() { cpu_pct.max(0.0) } else { 0.0 },
        });
    }
    list.sort_by(|a, b| {
        b.mem_mb
            .partial_cmp(&a.mem_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    list.truncate(limit);
    list
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_lsof_ports(raw: &str) -> Vec<PortEntry> {
    let mut entries = Vec::new();
    for line in raw.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        let process = crate::notifications::sanitize_ipc_text(cols[0]);
        let pid = cols[1].parse::<u32>().ok();
        let proto = crate::notifications::sanitize_ipc_text(&cols[7].to_ascii_uppercase());
        let name_col = cols[8];
        let Some((addr, port_str)) = name_col.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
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

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_pmset_batt(raw: &str) -> (Option<u8>, bool) {
    for line in raw.lines() {
        if !line.contains("InternalBattery") {
            continue;
        }
        let pct = line.split_whitespace().find_map(|tok| {
            tok.trim_end_matches(';')
                .strip_suffix('%')
                .and_then(|n| n.parse::<u8>().ok())
        });
        if let Some(p) = pct {
            let lower = line.to_ascii_lowercase();
            let charging = (lower.contains("charging") && !lower.contains("discharging"))
                || lower.contains("charged");
            return (Some(p.min(100)), charging);
        }
    }
    (None, false)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_default_iface(raw: &str) -> Option<String> {
    for line in raw.lines() {
        if let Some(rest) = line.trim().strip_prefix("interface:") {
            let iface = rest.trim();
            if !iface.is_empty() {
                return Some(iface.to_string());
            }
        }
    }
    None
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_audio_volume(raw: &str) -> Option<(u8, bool)> {
    let (vol_s, muted_s) = raw.trim().split_once(',')?;
    let vol = vol_s.trim().parse::<u8>().ok()?.min(100);
    let muted = muted_s.trim().eq_ignore_ascii_case("true");
    Some((vol, muted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ss_process_ignores_spoofed_pid_inside_name() {
        let (name, pid) = parse_ss_process(r#"users:(("x,pid=1234",pid=9876,fd=3))"#);
        assert_eq!(name, "x,pid=1234");
        assert_eq!(pid, Some(9876));
    }

    #[test]
    fn parse_ss_process_sanitizes_control_chars() {
        let (name, pid) = parse_ss_process("users:((\"app\x1b[31m\",pid=4242,fd=5))");
        assert_eq!(name, "app");
        assert_eq!(pid, Some(4242));
    }

    #[test]
    fn parse_ss_process_blocks_embedded_quote_spoofing() {
        let (name, pid) = parse_ss_process(r#"users:(("a",pid=4242,",pid=9999,fd=3))"#);
        assert_eq!(pid, Some(9999));
        assert!(name.contains("4242"));
    }

    #[test]
    fn parses_proc_stat_starttime_and_status_uids() {
        let stat = "1234 (my (weird) proc) S 1 1234 1234 0 -1 4194304 10 0 0 0 1 2 0 0 20 0 1 0 987654 12345 100";
        assert_eq!(parse_proc_stat_starttime(stat), Some(987654));
        let status = "Name:\tbash\nUid:\t1000\t1000\t1000\t1000\nGid:\t1000\n";
        assert_eq!(parse_proc_status_uids(status), Some((1000, 1000)));
        let (used, total) =
            parse_df_pk_line("my disk /dev/sda1 2097152 1048576 1048576 50% /").unwrap();
        assert!((used - 1.0).abs() < 0.001 && (total - 2.0).abs() < 0.001);
    }

    #[test]
    fn parses_macos_telemetry_and_audio_outputs() {
        assert_eq!(
            parse_macos_boottime("{ sec = 1733600000, usec = 123456 } Sun Dec  8 00:00:00 2024"),
            Some(1733600000)
        );
        assert_eq!(parse_macos_loadavg("{ 1.50 2.25 3.00 }"), Some((1.5, 2.25, 3.0)));
        assert_eq!(parse_macos_ps_cpu("%CPU\n 50.0\n 30.0\n", 4), 20);

        let vm = "\
Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                               10000.
Pages active:                             65536.
Pages inactive:                           32768.
Pages speculative:                        16384.
Pages wired down:                         65536.
Pages occupied by compressor:             65536.
";
        // active+wired+compressed = 196608 pages * 16384 B = 3072 MB
        // inactive+speculative = 49152 pages * 16384 B = 768 MB
        assert_eq!(parse_macos_vm_stat(vm), Some((3072, 768)));
        assert_eq!(
            parse_macos_swapusage("total = 2048.00M  used = 512.00M  free = 1536.00M  (encrypted)"),
            Some((512, 2048))
        );

        let ps_out = "  42 S   3.5  20480 /usr/local/bin/node\n  99 R  12.4 102400 /Applications/Term.app/Contents/MacOS/termos\n";
        let procs = parse_macos_ps_procs(ps_out, 10);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs[0].pid, 99);
        assert_eq!(procs[0].name, "termos");
        assert!((procs[0].mem_mb - 100.0).abs() < 0.01);
        assert!((procs[0].cpu_pct - 12.4).abs() < 0.05);

        let lsof_out = "\
COMMAND   PID USER   FD   TYPE             DEVICE SIZE/OFF NODE NAME
node     1234 dev   21u  IPv4 0x1234567890abcdef      0t0  TCP 127.0.0.1:3000 (LISTEN)
postgres  555 dev    7u  IPv6 0x1234567890abcde0      0t0  TCP [::1]:5432 (LISTEN)
";
        let ports = parse_macos_lsof_ports(lsof_out);
        assert_eq!(ports.len(), 2);
        assert_eq!(ports[0].port, 3000);
        assert_eq!(ports[0].process, "node");
        assert_eq!(ports[0].pid, Some(1234));
        assert_eq!(ports[1].port, 5432);

        let batt_chg = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t87%; charging; 0:42 remaining\n";
        assert_eq!(parse_macos_pmset_batt(batt_chg), (Some(87), true));
        let batt_dis = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t42%; discharging; 3:10 remaining\n";
        assert_eq!(parse_macos_pmset_batt(batt_dis), (Some(42), false));

        assert_eq!(
            parse_macos_default_iface("   route to: default\n  interface: en0\n"),
            Some("en0".to_string())
        );
        assert_eq!(parse_macos_audio_volume("65,false\n"), Some((65, false)));
        assert_eq!(parse_macos_audio_volume("0, true"), Some((0, true)));
    }

    #[test]
    fn parses_proc_net_dev_diskstats_and_ticks() {
        let net_raw = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 1000 10 0 0 0 0 0 0 1000 10 0 0 0 0 0 0
docker0: 200 2 0 0 0 0 0 0 300 3 0 0 0 0 0 0
veth12a: 400 4 0 0 0 0 0 0 500 5 0 0 0 0 0 0
  eth0: 123456 100 0 0 0 0 0 0 654321 200 0 0 0 0 0 0
wlan0: 5000 10 0 0 0 0 0 0 2000 10 0 0 0 0 0 0
";
        let ifaces = parse_proc_net_dev(net_raw);
        assert_eq!(ifaces.len(), 2);
        assert_eq!(ifaces[0], ("eth0".to_string(), 123456, 654321));
        assert_eq!(ifaces[1], ("wlan0".to_string(), 5000, 2000));

        let disk_raw = "\
 259       0 nvme0n1 100 0 4000 10 50 0 2000 5 0 10 15
 259       1 nvme0n1p1 80 0 3000 8 40 0 1500 4 0 8 12
   8       0 sda 20 0 1000 2 10 0 500 1 0 2 3
   8       1 sda1 20 0 1000 2 10 0 500 1 0 2 3
   7       0 loop0 10 0 100 1 0 0 0 0 0 1 1
";
        assert_eq!(parse_proc_diskstats(disk_raw), (5000, 2500));

        let stat = "1234 (proc) R 1 1234 1234 0 -1 4194304 10 0 0 0 150 50 0 0 20 0 1 0 987654 12345 100";
        assert_eq!(parse_proc_stat_ticks(stat), Some((987654, 200)));

        let netstat_raw = "\
Name  Mtu   Network       Address            Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll
lo0   16384 <Link#1>                        10000     0     500000    10000     0     500000     0
en0   1500  <Link#6>      aa:bb:cc:dd:ee:ff 20000     0   10485760    15000     0    2097152     0
en0   1500  192.168.1/24  192.168.1.42      18000     0    9000000    14000     0    1900000     0
";
        let mac_ifaces = parse_macos_netstat_ibn(netstat_raw, Some("en0"));
        assert_eq!(mac_ifaces, vec![("en0".to_string(), 10485760, 2097152)]);
    }

    #[test]
    fn cycle_net_iface_and_reset_session_peaks_work() {
        let mut tel = SysTelemetry::new();
        tel.net.available_ifaces = vec!["eth0".to_string(), "wlan0".to_string()];
        tel.net.iface = "eth0".to_string();
        tel.net.rx_peak_bps = 5000;
        tel.net.rx_session_bytes = 99999;
        tel.cpu_peak_pct = 95;
        tel.mem_peak_pct = 88;

        assert_eq!(tel.cycle_net_iface(), Some("wlan0".to_string()));
        assert_eq!(tel.net.iface, "wlan0");
        assert_eq!(tel.cycle_net_iface(), Some("eth0".to_string()));
        assert_eq!(tel.net.iface, "eth0");

        tel.reset_session_peaks();
        assert_eq!(tel.net.rx_session_bytes, 0);
        assert_eq!(tel.cpu_peak_pct, tel.cpu_total_pct);
        assert_eq!(tel.mem_peak_pct, tel.mem_pct());
    }

    #[test]
    fn parses_windows_telemetry_outputs() {
        let net_csv = "Wi-Fi,1048576,524288\nvEthernet,0,0\n";
        let nets = parse_windows_net_csv(net_csv);
        assert_eq!(nets, vec![("Wi-Fi".to_string(), 1048576, 524288)]);

        assert_eq!(parse_windows_disk_io_line("1000,2000"), Some((1000, 2000)));

        let mut prev = HashMap::new();
        prev.insert(100u32, 10.0);
        let procs_csv = "100,chrome,10.5,209715200,12\n200,node,1.0,52428800,4\n";
        let (procs, next) = parse_windows_procs_csv(procs_csv, &prev, 1.0);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs[0].pid, 100);
        assert!((procs[0].cpu_pct - 50.0).abs() < 0.1);
        assert!((procs[0].mem_mb - 200.0).abs() < 0.01);
        assert_eq!(next.get(&200), Some(&1.0));

        let mut pid_names = HashMap::new();
        pid_names.insert(200u32, "node".to_string());
        let ns = "  TCP    127.0.0.1:3000         0.0.0.0:0              LISTENING       200\n  UDP    0.0.0.0:5353           *:*                                    100\n";
        let ports = parse_windows_netstat_ano(ns, &pid_names);
        assert_eq!(ports.len(), 2);
        assert_eq!(ports[0].port, 3000);
        assert_eq!(ports[0].process, "node");
        assert_eq!(ports[1].port, 5353);
    }

    #[test]
    fn parses_and_applies_wsl_host_snapshots() {
        let mut tel = SysTelemetry::new();
        let t0 = Instant::now();

        let mut s1 = WslHostSnapshot::default();
        for line in [
            "CPU|1000|2000|8",
            "MEM|16384|8192|4096|512",
            "UP|3600",
            "BAT|78|1",
            "DISKCAP|214748364800|536870912000",
            "DISKIO|1048576|524288",
            "NET|Wi-Fi|1000000|200000|wifi",
            "END",
        ] {
            parse_wsl_host_line(line, &mut s1);
        }
        s1.seq = 1;
        s1.sampled_at = t0;
        tel.apply_wsl_host_snapshot(&s1);

        assert_eq!(tel.mem_total_mb, 16384);
        assert_eq!(tel.mem_used_mb, 8192);
        assert_eq!(tel.mem_pct(), 50);
        assert_eq!(tel.uptime_secs, 3600);
        assert_eq!(tel.battery_pct, Some(78));
        assert!(tel.battery_charging);
        assert!((tel.disk_used_gb - 200.0).abs() < 0.01);
        assert!((tel.disk_total_gb - 500.0).abs() < 0.01);
        assert_eq!(tel.disk_io.read_bytes_per_sec, 1_048_576);
        assert_eq!(tel.disk_io.write_bytes_per_sec, 524_288);
        assert_eq!(tel.net.iface, "Wi-Fi");
        assert_eq!(tel.net_kind, NetKind::Wifi);

        let mut s2 = WslHostSnapshot::default();
        for line in [
            "CPU|1300|2400|8",
            "MEM|16384|9830|4096|512",
            "UP|3601",
            "DISKIO|2097152|1048576",
            "NET|Wi-Fi|3097152|712000|wifi",
            "END",
        ] {
            parse_wsl_host_line(line, &mut s2);
        }
        s2.seq = 2;
        s2.sampled_at = t0 + std::time::Duration::from_secs(1);
        tel.apply_wsl_host_snapshot(&s2);

        assert_eq!(tel.cpu_total_pct, 25);
        assert_eq!(tel.cpu_cores_pct.len(), 8);
        assert_eq!(tel.net.rx_bytes_per_sec, 2_097_152);
        assert_eq!(tel.net.tx_bytes_per_sec, 512_000);
        assert_eq!(tel.disk_io.read_bytes_per_sec, 2_097_152);
        assert_eq!(encode_powershell_utf16le_base64("hi"), "aABpAA==");
    }
}
