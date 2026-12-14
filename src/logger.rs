use std::{fs::{File, OpenOptions}, time::{SystemTime, UNIX_EPOCH}};
use std::io::{self, Write};

use rev_lines::RevLines;
use sha2::{Digest, Sha256};

use crate::{SMC::SMC, profile::{self, MIN_TRACKED_IDS, SHOULD_LOG, SHOULD_LOG_RESOURCES, SHOULD_PROFILE}};

pub struct ErrorLogger {
    file : File,
}

impl ErrorLogger {
    pub fn new() -> Self {
        Self {
            file : OpenOptions::new()
                .create(true)
                .append(true)
                .open(profile::ERROR_FILE_PATH)
                .unwrap(),
        }
    }

    pub fn log(&mut self, message : &str) {
        let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
        if SHOULD_LOG {
            writeln!(self.file, "{}|{}", timestamp, message).unwrap();
        } else {
            println!("{}|{}", timestamp, message);
        }
    }
}

pub struct SystemLogger {
    file : File,
}

impl SystemLogger {
    pub fn new() -> Self {
        Self {
            file : OpenOptions::new()
                .create(true)
                .append(true)
                .open(profile::SYSTEM_FILE_PATH)
                .unwrap(),
        }
    }

    pub fn log(&mut self, message : &str) {
        let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
        if SHOULD_PROFILE {
            writeln!(self.file, "{}|{}", timestamp, message).unwrap();
        } else {
            println!("{}|{}", timestamp, message);
        }
    }
}

pub struct ResourceLogger {
    file : File,
    hasher : Sha256,
}

impl ResourceLogger {
    pub fn new() -> Self {
        Self {
            file : OpenOptions::new()
                .create(true)
                .append(true)
                .open(profile::RESOURCE_FILE_PATH)
                .unwrap(),
            hasher : Sha256::new(),
        }
    }

    pub fn log(&mut self, system_hash : u64, payload : &Vec<SMC>) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let payload = payload.iter()
            .map(|smc| smc.to_string())
            .collect::<Vec<String>>()
            .join(";");

        let log_entry = format!("{}|{}|{}|\n", timestamp, system_hash, payload);

        let mut hasher = Sha256::new();
        hasher.update(log_entry.as_bytes());
    
        // Finalize and convert to a hex string
        let result = hasher.finalize();
        let checksum = hex::encode(result);

        let log_entry_with_checksum = format!("{}|{}\n", checksum, log_entry.trim_end());
        if SHOULD_LOG_RESOURCES {
            write!(self.file, "{}", log_entry_with_checksum).expect("Failed to write to log file");
        }
    }
    
    pub fn get_last(&mut self) -> io::Result<Vec<String>> {
        let mut file = OpenOptions::new()
            .read(true)
            .open(profile::RESOURCE_FILE_PATH)?;

        let rev_lines = RevLines::new(file);

        let mut lines: Vec<String> = rev_lines.take(MIN_TRACKED_IDS).collect::<Result<_, _>>()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        lines.reverse(); // RevLines yields bottom-to-top
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

use crate::{handler::construct_smcs, logger};

    /// Reads current RSS and peak RSS (VmHWM) in bytes on Linux.
    #[cfg(target_os = "linux")]
    fn read_memory_bytes() -> (u64, u64) {
        let status = std::fs::read_to_string("/proc/self/status")
            .expect("Failed to read /proc/self/status");

        let mut rss_kb = 0;
        let mut hwm_kb = 0;

        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                rss_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("VmHWM:") {
                hwm_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
            }
        }

        (rss_kb * 1024, hwm_kb * 1024)
    }

    /// Cross-platform fallback using `sysinfo` (measures current RSS only).
    #[cfg(not(target_os = "linux"))]
    fn read_memory_bytes() -> (u64, u64) {
        use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

        let pid = Pid::from_u32(std::process::id());
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_memory(),
        );

        let rss = sys.process(pid).map(|p| p.memory()).unwrap_or(0);
        (rss, rss)
    }

    #[test]
    fn benchmark_function_memory_and_time() {
        let (rss_before, _) = read_memory_bytes();
        let start = Instant::now();

        // --- Replace this call with the function you want to test ---

        let mut logger = logger::ResourceLogger::new();

        for i in 0..100 {
            let system_hash = i;
            let mut sys = sysinfo::System::new().unwrap();
            let mut payload : Vec<crate::SMC::SMC> = Vec::new();
            construct_smcs(&mut sys, &mut payload);
            logger.log(system_hash, &payload);
        }

        println!("{}", logger.get_last().unwrap().join("\n"));

        // ------------------------------------------------------------

        let elapsed = start.elapsed();
        let (rss_after, peak_rss) = read_memory_bytes();

        // Keep `result` live until after measurements so the optimizer doesn't drop it
        //assert!(logge, "Function returned an error: {:?}", result);

        let rss_delta = rss_after.saturating_sub(rss_before);

        println!("Execution time : {:?}", elapsed);
        println!("RSS before     : {:.2} MB", rss_before as f64 / (1024.0 * 1024.0));
        println!("RSS after      : {:.2} MB", rss_after as f64 / (1024.0 * 1024.0));
        println!("RSS delta      : {:.2} KB", rss_delta as f64 / 1024.0);
        println!("Peak RSS (HWM) : {:.2} MB", peak_rss as f64 / (1024.0 * 1024.0));

        // Enforce your 25 MB ceiling
        const MAX_RAM_BYTES: u64 = 25 * 1024 * 1024;
        assert!(
            peak_rss <= MAX_RAM_BYTES,
            "Peak memory ({} bytes) exceeded 25 MB limit!",
            peak_rss
        );
    }
}