// Handler is the part of the WatchDog that looks at the PIDS and then constructs their payloads
// into SMC, and then finally pipelines it back into <Not Thought of yet>

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::SMC::SMC;

pub fn construct_smcs(sys : &mut System, payload : &mut Vec<SMC>) {

    refresh_processes(sys);

    payload.clear();

    for (pid, process) in sys.processes() {
        payload.push(
            SMC {
                pid_code : process.name().to_string_lossy().to_string() + " - " + &pid.to_string(),
                ram : process.memory() as u128 >> 10,
                virtual_memory : (process.virtual_memory() >> 10) as u128,
                cpu : process.cpu_usage(),
                disk : process.disk_usage()
            }
        );
    }
}

fn refresh_processes(sys: &mut System) {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true, // remove_dead_processes: frees entries for exited PIDs
        ProcessRefreshKind::nothing()
            .with_memory()
            .with_cpu()
            .with_disk_usage(),
    );
}

#[cfg(test)]
mod tests {
    use std::{time::Instant};

use crate::handler::construct_smcs;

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
        let mut sys = (sysinfo::System::new()).unwrap();
        let mut result = Vec::new();
        /*for _i in 0..10 {
            let result = construct_smcs(&mut sys);
            assert!(result.is_ok(), "Function returned an error: {:?}", result);
        }*/
        construct_smcs(&mut sys, &mut result);
        // ------------------------------------------------------------

        let elapsed = start.elapsed();
        let (rss_after, peak_rss) = read_memory_bytes();

        // Keep `result` live until after measurements so the optimizer doesn't drop it
        assert!(!result.is_empty(), "Function returned an error: {:?}", result);

        let rss_delta = rss_after.saturating_sub(rss_before);

        println!("Execution time : {:?}", elapsed);
        println!("RSS before     : {:.2} MB", rss_before as f64 / (1024.0 * 1024.0));
        println!("RSS after      : {:.2} MB", rss_after as f64 / (1024.0 * 1024.0));
        println!("RSS delta      : {:.2} KB", rss_delta as f64 / 1024.0);
        println!("Peak RSS (HWM) : {:.2} MB", peak_rss as f64 / (1024.0 * 1024.0));

        // Enforce your 10 MB ceiling
        const MAX_RAM_BYTES: u64 = 10 * 1024 * 1024;
        assert!(
            peak_rss <= MAX_RAM_BYTES,
            "Peak memory ({} bytes) exceeded 10 MB limit!",
            peak_rss
        );
    }
}