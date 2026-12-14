
use sysinfo::DiskUsage;

#[derive(Debug, Clone)]
pub struct SMC {
    pub(crate) pid_code : String,
    pub(crate) ram : u128,
    pub(crate) virtual_memory : u128,
    pub(crate) cpu : f32,
    pub(crate) disk : DiskUsage,
}

impl SMC {
    pub fn to_string(&self) -> String {
        format!("pid_code: {}; ram: {}; virtual_memory: {}; cpu: {}; disk: {:?}", 
            self.pid_code, self.ram, self.virtual_memory, self.cpu, self.disk)
    }
}