mod cpu;
mod gpu;
mod os;
mod privilege;
mod registry;
mod smbios;
mod storage;
mod thermal;
mod wide;

pub mod raw;

pub use raw::RawSnapshot;

use crate::raw::*;

#[derive(Debug)]
pub struct CollectError {
    pub operation: &'static str,
    pub message: String,
}

impl CollectError {
    pub fn new(operation: &'static str, message: impl Into<String>) -> Self {
        Self {
            operation,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for CollectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.operation, self.message)
    }
}

impl std::error::Error for CollectError {}

pub fn collect_all() -> RawSnapshot {
    let elevated = privilege::is_elevated();
    let smbios = smbios::read_smbios().unwrap_or_else(|err| RawSmbios {
        error: Some(format!("{}: {}", err.operation, err.message)),
        ..RawSmbios::default()
    });
    let os = os::collect_os().unwrap_or_else(|err| RawOs {
        error: Some(format!("{}: {}", err.operation, err.message)),
        ..RawOs::default()
    });
    let cpu = cpu::collect_cpu();
    let gpus = gpu::collect_gpus();
    let memory_status = os::collect_memory_status();
    let (disks, volumes) = storage::collect_storage();
    let thermal = thermal::collect_thermal();

    RawSnapshot {
        elevated,
        os,
        cpu,
        gpus,
        smbios,
        memory_status,
        disks,
        volumes,
        thermal,
    }
}
