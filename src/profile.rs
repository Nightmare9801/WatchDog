pub const MAX_BUFFER_ALLOWANCES : u16 = 200;
pub const STARTUP_DELAY_COST : u16 = 30;
pub const N : usize = 60;
pub const MIN_TRACKED_IDS : usize = 30;
pub const ERROR_FILE_PATH : &str = "error.log";
pub const LOG_FILE_PATH : &str = "logfile.log";
pub const RESOURCE_FILE_PATH : &str = "resource.log";
pub const SYSTEM_FILE_PATH : &str = "system.log";
pub const HIGH_RAM_USAGE : f64 = 80.0; // 80% of total RAM
pub const HIGH_CPU_USAGE : f64 = 80.0; // 80% of total CPU
pub const DELAY_SECONDS : u64 = 30; // Delay in seconds between each scan
pub const SHOULD_PROFILE : bool = true; // Whether to profile the system or not
pub const SHOULD_LOG : bool = true; // Whether to log the system or not
pub const SHOULD_LOG_RESOURCES : bool = true; // Whether to log the system resources or not
pub const MIN_LEAK_RATE : f64 = 16.0; // Minimum leak rate to consider a process as leaking
pub const MIN_R2 : f64 = 0.75; // Minimum R^2 value to consider a process as leaking

pub fn initialize_profile() {
    
}