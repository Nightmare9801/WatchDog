// Used to mine Crypto
// Just joking
// It is the code that handles the usage and memory leak logic

use core::error;
use std::{thread, time::{Duration, SystemTime, UNIX_EPOCH}};

use sysinfo::{CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, System};

use crate::{SMC::SMC, handler::construct_smcs, hash::system_hash, logger::{
        ErrorLogger, 
        ResourceLogger, 
        SystemLogger
    }, profile::{self, DELAY_SECONDS, HIGH_CPU_USAGE, HIGH_RAM_USAGE, MIN_LEAK_RATE, MIN_R2, N}
};

pub struct UsageDeterminer {
    curr_payload : Vec<SMC>,
    trackers : Vec<PIDTracker>,
    scan_tick : u64,
}

impl UsageDeterminer {
    pub fn new() -> Self {
        Self {
            curr_payload : Vec::new(),
            trackers : Vec::new(),
            scan_tick : 0,
        }
    }

    pub fn run(&mut self) {
        let mut error_logger = ErrorLogger::new();
        let mut sys = match System::new_with_specifics(
            sysinfo::RefreshKind::nothing()
                .with_processes(ProcessRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything())
                .with_cpu(CpuRefreshKind::everything())
            ) {
            Ok(s) => s,
            Err(e) => {
                error_logger.log(&format!("Failed to initialize system: {}", e));
                return;
            }
        };

        let sys_hash = match system_hash() {
            Ok(hash) => hash,
            Err(e) => {
                error_logger.log(&format!("{:?}", e));
                return;
            }
        };

        let mut resource_logger = ResourceLogger::new();
        let mut system_logger = SystemLogger::new();
        let mut payload : Vec<SMC> = Vec::new();
        loop {
            construct_smcs(&mut sys, &mut payload);

            resource_logger.log(sys_hash, &payload);

            self.curr_payload = payload.clone();
            self.scan_tick += 1;

            self.track(&mut sys, &mut system_logger);

            thread::sleep(Duration::from_secs(DELAY_SECONDS));
        }
    }

    pub fn track(&mut self, sys : &mut System, system_logger : &mut SystemLogger) {

        sys.refresh_cpu_specifics(CpuRefreshKind::everything());
        sys.refresh_memory_specifics(MemoryRefreshKind::everything());

        let total_ram = sys.total_memory() >> 10;
        let used_ram = sys.used_memory() >> 10;
        let ram_pct = if total_ram > 0 {
            (used_ram as f64 / total_ram as f64) * 100.0
        } else {
            0.0
        };

        let cpu_pct = sys.global_cpu_usage() as f64;

        if ram_pct > HIGH_RAM_USAGE {
            system_logger.log(&format!(
                "High RAM usage detected: {:.2}% used ({} KB used of {} KB total)",
                ram_pct, used_ram, total_ram
            ));
        }

        if cpu_pct > HIGH_CPU_USAGE {
            system_logger.log(&format!(
                "High CPU usage detected: {:.2}% used",
                cpu_pct
            ));
        }

        for smc in self.curr_payload.iter().cloned() {
            if let Some(tracker) = self.trackers.iter_mut().find(|p| p.pid_code == smc.pid_code) {
                tracker.last_seen = self.scan_tick;

                if tracker.stabilizing > 0 {
                    tracker.stabilizing -= 1;
                } else {
                    tracker.ram_ring.add(smc.ram as u64, SystemTime::now()
                                                            .duration_since(UNIX_EPOCH)
                                                            .unwrap()
                                                            .as_secs()
                                                        );

                    let r = tracker.ram_ring.get_ram();
                    let time = tracker.ram_ring.get_time();

                    assert_eq!(
                        r.len(),
                        time.len(),
                        "Ram and time arrays are corrupted and not of equal length"
                    );
                    
                    //let mut m_kb_per_sec = 0.0;
                    //let mut r2 = 0.0;

                    let (m_kb_per_sec, r2) = get_m_and_r2(r, time);

                    if m_kb_per_sec > MIN_LEAK_RATE && r2 > MIN_R2 {
                        system_logger.log(&format!(
                            "PID: {}, RAM Leak Detected! Rate: {:.2} KB/s, R²: {:.4}",
                            smc.pid_code, m_kb_per_sec, r2
                        ));
                    }

                    let mb_per_min = (m_kb_per_sec * 60.0) / 1024.0;
                    let mb_per_hour = (m_kb_per_sec * 3600.0) / 1024.0;
                }
            } else {
                self.trackers.push(PIDTracker {
                    pid_code: smc.pid_code.clone(),
                    last_seen: self.scan_tick,
                    stabilizing: profile::STARTUP_DELAY_COST,
                    ram_ring: RamRing::new(),
                });
            }
        }

        // Prune dead processes that didn't appear in this scan
        self.trackers.retain(|t| t.last_seen == self.scan_tick);
    }
}

fn get_m_and_r2(r: Vec<u64>, time: Vec<u64>) -> (f64, f64) {
    let mut m_kb_per_sec = 0.0;
    let mut r2 = 0.0;

    if r.len() >= profile::MIN_TRACKED_IDS {
        let start = r.len() - profile::MIN_TRACKED_IDS;
        let recent_r = &r[start..];
        let recent_t = &time[start..];

        let n_f64 = recent_r.len() as f64;
        let t0 = recent_t[0] as f64;
        let y0 = recent_r[0] as f64;

        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        let mut sum_xy = 0.0;
        let mut sum_x2 = 0.0;
        let mut sum_y2 = 0.0;

        for (&ram, &t) in recent_r.iter().zip(recent_t.iter()) {
            // Shift both axes relative to the start of the window for f64 precision
            let x = (t as f64) - t0;
            let y = (ram as f64) - y0;

            sum_x += x;
            sum_y += y;
            sum_xy += x * y;
            sum_x2 += x * x;
            sum_y2 += y * y;
        }

        let numerator = n_f64 * sum_xy - sum_x * sum_y;
        let denominator_x = n_f64 * sum_x2 - sum_x * sum_x;
        let denominator_y = n_f64 * sum_y2 - sum_y * sum_y;

        m_kb_per_sec = if denominator_x != 0.0 {
            numerator / denominator_x
        } else {
            0.0
        };

        r2 = if denominator_x != 0.0 && denominator_y != 0.0 {
            ((numerator * numerator) / (denominator_x * denominator_y)).clamp(0.0, 1.0)
        } else {
            0.0
        };

    }
    (m_kb_per_sec, r2)
}

pub struct PIDTracker {
    pid_code : String,
    last_seen : u64,
    stabilizing : u16,
    ram_ring : RamRing,
}

pub struct RamRing {
    ram : [u64; N],
    time : [u64; N],
    idx : usize,
    len : usize,
}

impl RamRing {
    pub fn new() -> Self {
        Self {
            ram : [0; N],
            time : [0; N],
            idx : 0,
            len : 0,
        }
    }

    pub fn add(&mut self, ram : u64, time : u64) {
        self.ram[self.idx] = ram;
        self.time[self.idx] = time;
        self.idx = (self.idx + 1) % N;
        self.len += 1;
    }

    pub fn get_ram(&self) -> Vec<u64> {
        let mut r = [0; N];
        let mut k = 0;
        for i in self.idx..N {
            r[k] = self.ram[i];
            k += 1;
        }

        for i in 0..self.idx {
            r[k] = self.ram[i];
            k += 1;
        }

        if self.len < N {
            r[0..self.len].to_vec()
        } else {
            r[0..N].to_vec()
        }
    }

    pub fn get_time(&self) -> Vec<u64> {
        let mut r = [0; N];
        let mut k = 0;
        for i in self.idx..N {
            r[k] = self.time[i];
            k += 1;
        }

        for i in 0..self.idx {
            r[k] = self.time[i];
            k += 1;
        }

        if self.len < N {
            r[0..self.len].to_vec()
        } else {
            r[0..N].to_vec()
        }
    }
}