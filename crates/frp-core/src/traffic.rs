//! Lightweight per-process I/O traffic rate estimation for running `frpc` instances.
//!
//! Official `frpc` does not expose byte-level upload/download traffic counters through its
//! local admin API (`/api/status`) or metrics endpoint. This module reads OS-level per-PID
//! read/write transfer counters as a zero-config local approximation:
//! - Windows: `GetProcessIoCounters` (`ReadTransferCount` / `WriteTransferCount`)
//! - Linux: `/proc/<pid>/io` (`rchar` / `wchar`)
//! - Other platforms (e.g. macOS): returns `None` (`supported = false`) so the UI displays `—`.
//!
//! Note: Because `frpc` forwards both the `frps` and local service legs through the same
//! process, raw read/write counters reflect local process I/O rather than strict server-side
//! accounting.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// Cumulative read/write byte counters for a single process.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrafficCounters {
    pub tx_bytes: u64,
    pub rx_bytes: u64,
}

/// Instantaneous aggregate upload/download rates in bytes per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrafficRate {
    pub up_bps: f64,
    pub down_bps: f64,
    pub supported: bool,
}

impl TrafficRate {
    pub fn zero(supported: bool) -> Self {
        Self {
            up_bps: 0.0,
            down_bps: 0.0,
            supported,
        }
    }
}

impl Default for TrafficRate {
    fn default() -> Self {
        Self::zero(traffic_supported())
    }
}

/// Stateful sampler that turns cumulative per-PID byte counters into bytes/sec rates.
#[derive(Debug, Default)]
pub struct TrafficTracker {
    prev: HashMap<u32, TrafficCounters>,
    prev_at: Option<Instant>,
    last_rate: TrafficRate,
}

impl TrafficTracker {
    pub fn new() -> Self {
        Self {
            prev: HashMap::new(),
            prev_at: None,
            last_rate: TrafficRate::zero(traffic_supported()),
        }
    }

    pub fn reset(&mut self) {
        self.prev.clear();
        self.prev_at = None;
        self.last_rate = TrafficRate::zero(traffic_supported());
    }

    /// Sample OS I/O counters for the currently running `frpc` PIDs.
    pub fn sample_pids(&mut self, pids: &[u32], now: Instant) -> TrafficRate {
        if !traffic_supported() {
            self.reset();
            return TrafficRate::zero(false);
        }
        if pids.is_empty() {
            self.reset();
            return TrafficRate::zero(true);
        }
        let mut snapshots = Vec::with_capacity(pids.len());
        for &pid in pids {
            if let Some(counters) = read_process_io(pid) {
                snapshots.push((pid, counters));
            }
        }
        if snapshots.is_empty() {
            self.prev.clear();
            self.prev_at = Some(now);
            self.last_rate = TrafficRate::zero(true);
            return self.last_rate;
        }
        self.sample_snapshots(&snapshots, now)
    }

    /// Pure rate calculation from pre-read `(pid, counters)` snapshots.
    ///
    /// The first observation of any PID only records its baseline so historical I/O
    /// never creates an artificial spike. Exited PIDs are pruned automatically.
    pub fn sample_snapshots(
        &mut self,
        snapshots: &[(u32, TrafficCounters)],
        now: Instant,
    ) -> TrafficRate {
        let active: HashSet<u32> = snapshots.iter().map(|(pid, _)| *pid).collect();
        self.prev.retain(|pid, _| active.contains(pid));

        let elapsed = self
            .prev_at
            .map(|t| now.saturating_duration_since(t).as_secs_f64())
            .unwrap_or(0.0);

        if elapsed <= 0.0 {
            for &(pid, counters) in snapshots {
                self.prev.insert(pid, counters);
            }
            self.prev_at = Some(now);
            return TrafficRate::zero(true);
        }

        let mut delta_tx = 0u64;
        let mut delta_rx = 0u64;
        for &(pid, counters) in snapshots {
            if let Some(prev) = self.prev.insert(pid, counters) {
                delta_tx = delta_tx.saturating_add(counters.tx_bytes.saturating_sub(prev.tx_bytes));
                delta_rx = delta_rx.saturating_add(counters.rx_bytes.saturating_sub(prev.rx_bytes));
            }
        }
        self.prev_at = Some(now);
        self.last_rate = TrafficRate {
            up_bps: delta_tx as f64 / elapsed,
            down_bps: delta_rx as f64 / elapsed,
            supported: true,
        };
        self.last_rate
    }
}

/// Format bytes per second into `(number, unit)` matching compact speed displays
/// (e.g. `("70.0", "B/s")`, `("100", "B/s")`, `("12.4", "KB/s")`, `("3.2", "MB/s")`).
pub fn format_rate(bps: f64) -> (String, &'static str) {
    let v = if bps.is_finite() && bps > 0.0 {
        bps
    } else {
        0.0
    };
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

    let (scaled, unit) = if v >= GIB {
        (v / GIB, "GB/s")
    } else if v >= MIB {
        (v / MIB, "MB/s")
    } else if v >= KIB {
        (v / KIB, "KB/s")
    } else {
        (v, "B/s")
    };

    let num = if scaled >= 100.0 {
        format!("{scaled:.0}")
    } else {
        format!("{scaled:.1}")
    };
    (num, unit)
}

/// Parse Linux `/proc/<pid>/io` content into cumulative `(tx_bytes, rx_bytes)` counters.
/// Uses `rchar` (read) and `wchar` (write), which include socket and pipe transfers.
pub fn parse_linux_proc_io(content: &str) -> Option<TrafficCounters> {
    let mut rchar = None;
    let mut wchar = None;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("rchar:") {
            rchar = rest.trim().parse::<u64>().ok();
        } else if let Some(rest) = line.strip_prefix("wchar:") {
            wchar = rest.trim().parse::<u64>().ok();
        }
    }
    Some(TrafficCounters {
        rx_bytes: rchar?,
        tx_bytes: wchar?,
    })
}

/// Returns whether per-process I/O sampling is supported on the current OS.
pub fn traffic_supported() -> bool {
    imp::is_supported()
}

/// Read cumulative OS I/O counters for a given process ID.
pub fn read_process_io(pid: u32) -> Option<TrafficCounters> {
    imp::read_process_io(pid)
}

#[cfg(target_os = "windows")]
mod imp {
    use super::TrafficCounters;
    use std::ffi::c_void;

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
        fn GetProcessIoCounters(process: *mut c_void, io_counters: *mut IoCounters) -> i32;
        fn CloseHandle(object: *mut c_void) -> i32;
    }

    pub fn is_supported() -> bool {
        true
    }

    pub fn read_process_io(pid: u32) -> Option<TrafficCounters> {
        // SAFETY: Valid kernel32.dll Win32 signatures; handle is checked for null
        // and always closed before returning.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut counters = IoCounters::default();
            let ok = GetProcessIoCounters(handle, &mut counters);
            let _ = CloseHandle(handle);
            if ok == 0 {
                return None;
            }
            Some(TrafficCounters {
                tx_bytes: counters.write_transfer_count,
                rx_bytes: counters.read_transfer_count,
            })
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{TrafficCounters, parse_linux_proc_io};
    use std::fs;

    pub fn is_supported() -> bool {
        true
    }

    pub fn read_process_io(pid: u32) -> Option<TrafficCounters> {
        let content = fs::read_to_string(format!("/proc/{pid}/io")).ok()?;
        parse_linux_proc_io(&content)
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod imp {
    use super::TrafficCounters;

    pub fn is_supported() -> bool {
        false
    }

    pub fn read_process_io(_pid: u32) -> Option<TrafficCounters> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn parses_linux_proc_io() {
        let sample = "\
rchar: 123456
wchar: 654321
syscr: 42
syscw: 24
read_bytes: 4096
write_bytes: 8192
";
        let c = parse_linux_proc_io(sample).expect("parse ok");
        assert_eq!(c.rx_bytes, 123_456);
        assert_eq!(c.tx_bytes, 654_321);
        assert!(parse_linux_proc_io("invalid").is_none());
    }

    #[test]
    fn formats_rate_units_and_precision() {
        assert_eq!(format_rate(0.0), ("0.0".to_string(), "B/s"));
        assert_eq!(format_rate(f64::NAN), ("0.0".to_string(), "B/s"));
        assert_eq!(format_rate(-5.0), ("0.0".to_string(), "B/s"));
        assert_eq!(format_rate(70.0), ("70.0".to_string(), "B/s"));
        assert_eq!(format_rate(100.0), ("100".to_string(), "B/s"));
        assert_eq!(format_rate(1024.0), ("1.0".to_string(), "KB/s"));
        assert_eq!(format_rate(150.0 * 1024.0), ("150".to_string(), "KB/s"));
        assert_eq!(
            format_rate(2.5 * 1024.0 * 1024.0),
            ("2.5".to_string(), "MB/s")
        );
        assert_eq!(
            format_rate(1.25 * 1024.0 * 1024.0 * 1024.0),
            ("1.2".to_string(), "GB/s")
        );
    }

    #[test]
    fn tracker_computes_delta_skips_baseline_and_prunes_exited_pids() {
        let mut tracker = TrafficTracker::new();
        let t0 = Instant::now();

        // First observation sets baseline with zero rate.
        let r0 = tracker.sample_snapshots(
            &[(
                10,
                TrafficCounters {
                    tx_bytes: 5_000,
                    rx_bytes: 8_000,
                },
            )],
            t0,
        );
        assert_eq!(r0.up_bps, 0.0);
        assert_eq!(r0.down_bps, 0.0);

        // Two seconds later: pid 10 sends 200B & receives 400B; new pid 20 enters baseline.
        let r1 = tracker.sample_snapshots(
            &[
                (
                    10,
                    TrafficCounters {
                        tx_bytes: 5_200,
                        rx_bytes: 8_400,
                    },
                ),
                (
                    20,
                    TrafficCounters {
                        tx_bytes: 99_000,
                        rx_bytes: 99_000,
                    },
                ),
            ],
            t0 + Duration::from_secs(2),
        );
        assert!((r1.up_bps - 100.0).abs() < 1e-6);
        assert!((r1.down_bps - 200.0).abs() < 1e-6);

        // pid 10 exited and should be pruned; pid 20 delta is counted cleanly.
        let r2 = tracker.sample_snapshots(
            &[(
                20,
                TrafficCounters {
                    tx_bytes: 100_024,
                    rx_bytes: 101_048,
                },
            )],
            t0 + Duration::from_secs(3),
        );
        assert!((r2.up_bps - 1024.0).abs() < 1e-6);
        assert!((r2.down_bps - 2048.0).abs() < 1e-6);
        assert!(!tracker.prev.contains_key(&10));
    }

    #[test]
    fn tracker_handles_counter_reset_and_zero_elapsed() {
        let mut tracker = TrafficTracker::new();
        let t0 = Instant::now();
        let _ = tracker.sample_snapshots(
            &[(
                1,
                TrafficCounters {
                    tx_bytes: 1_000,
                    rx_bytes: 2_000,
                },
            )],
            t0,
        );
        let r_same = tracker.sample_snapshots(
            &[(
                1,
                TrafficCounters {
                    tx_bytes: 1_500,
                    rx_bytes: 2_500,
                },
            )],
            t0,
        );
        assert_eq!(r_same.up_bps, 0.0);
        assert_eq!(r_same.down_bps, 0.0);

        // Counter wrap/reset (lower than previous) saturates at zero instead of underflowing.
        let r_reset = tracker.sample_snapshots(
            &[(
                1,
                TrafficCounters {
                    tx_bytes: 100,
                    rx_bytes: 200,
                },
            )],
            t0 + Duration::from_secs(1),
        );
        assert_eq!(r_reset.up_bps, 0.0);
        assert_eq!(r_reset.down_bps, 0.0);
    }
}
