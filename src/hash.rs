use sysinfo::System;

pub fn system_hash() -> Result<u64, String> {

    let mut total = "".to_string();

    match System::name() {
        Ok(name) => {
            total += &name;
        },
        Err(err) => {
            return Err(format!("System not found : {:?}", err))
        },
    };

    match System::kernel_version() {
        Ok(version) => {
            total += &version;
        },
        Err(err) => {
            return Err(format!("Kernel Version not found : {:?}", err))
        }
    };

    match System::os_version()  {
        Ok(version) => {
            total += &version;
        },
        Err(err) => {
            return Err(format!("OS Version not found : {:?}", err))
        }
    };

    match System::host_name() {
        Ok(name) => {
            total += &name;
        },
        Err(err) => {
            return Err(format!("Host Name not found : {:?}", err))
        }
    };

    let mut hash : u64 = 12987;

    let mut k = 1;

    let mut z = 23;

    let mut sys = System::new().unwrap();
    sys.refresh_memory();

    if sys.total_memory() == 0 {
        return Err("SYSTEM PROPERTIES NOT FOUND".to_string());
    }

    z ^= sys.total_memory() >> 10;
    z ^= 1.max(sys.total_swap() >> 30);

    for i in total.as_bytes() {
        //hash = u64::wrapping_mul((*i as u64 ^ total.len() as u64 * k).rotate_right((z >> 6) as u32) | 1, hash);
        hash ^= ((*i as u64) << k) + ((*i as u64) >> k.clamp(0, 5));
        hash = hash.wrapping_add(z);
        k = (k + 1).clamp(0, 50);
    }

    hash ^= z;

    Ok(hash)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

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
        let result = crate::hash::system_hash();
        // ------------------------------------------------------------

        let elapsed = start.elapsed();
        let (rss_after, peak_rss) = read_memory_bytes();

        // Keep `result` live until after measurements so the optimizer doesn't drop it
        assert!(result.is_ok(), "Function returned an error: {:?}", result);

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