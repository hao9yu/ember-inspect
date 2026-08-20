#[derive(Debug, Clone, Default)]
pub struct RawSnapshot {
    pub elevated: bool,
    pub os: RawOs,
    pub cpu: RawCpu,
    pub gpus: Vec<RawGpu>,
    pub smbios: RawSmbios,
    pub memory_status: RawMemoryStatus,
    pub disks: Vec<RawDisk>,
    pub volumes: Vec<RawVolume>,
    pub thermal: RawThermal,
}

#[derive(Debug, Clone, Default)]
pub struct RawOs {
    pub error: Option<String>,
    pub major: Option<u32>,
    pub minor: Option<u32>,
    pub build: Option<u32>,
    pub product_name: Option<String>,
    pub display_version: Option<String>,
    pub current_build: Option<String>,
    pub ubr: Option<u32>,
    pub install_date_unix: Option<u64>,
    pub hostname: Option<String>,
    pub architecture: Option<u16>,
    pub uptime_ms: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct RawMemoryStatus {
    pub total_phys_bytes: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct RawCpu {
    pub brand: Option<String>,
    pub vendor: Option<String>,
    pub max_basic_leaf: Option<u32>,
    pub cpuid_base_mhz: Option<u32>,
    pub architecture: Option<u16>,
    pub physical_cores: Option<u32>,
    pub logical_processors: Option<u32>,
    pub packages: Option<u32>,
    pub performance_cores: Option<u32>,
    pub efficiency_cores: Option<u32>,
    pub hybrid: bool,
    pub caches: Vec<RawCache>,
    pub topology_error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RawCache {
    pub level: u8,
    pub kind: u32,
    pub size_bytes: u32,
    pub line_size: u16,
    pub associativity: u8,
}

#[derive(Debug, Clone, Default)]
pub struct RawGpu {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub subsystem_id: u32,
    pub revision: u32,
    pub dedicated_vram_bytes: u64,
    pub shared_memory_bytes: u64,
    pub software: bool,
    pub luid_low: u32,
    pub luid_high: i32,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub location: Option<String>,
    pub bus: Option<u32>,
    pub device: Option<u32>,
    pub function: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct RawSmbios {
    pub error: Option<String>,
    pub major: u8,
    pub minor: u8,
    pub structures: Vec<RawSmbiosStructure>,
}

#[derive(Debug, Clone)]
pub struct RawSmbiosStructure {
    pub ty: u8,
    pub handle: u16,
    pub formatted: Vec<u8>,
    pub strings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RawDisk {
    pub index: u32,
    pub path: String,
    pub open_access: Option<String>,
    pub open_error: Option<String>,
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
    pub revision: Option<String>,
    pub bus_type: Option<u32>,
    pub removable: Option<bool>,
    pub capacity_bytes: Option<u64>,
    pub capacity_error: Option<String>,
    pub incurs_seek_penalty: Option<bool>,
    pub trim_enabled: Option<bool>,
    pub predict_failure: Option<bool>,
    pub predict_failure_error: Option<String>,
    pub temperature_celsius: Option<i32>,
    pub temperature_warning_celsius: Option<i32>,
    pub temperature_critical_celsius: Option<i32>,
    pub temperature_error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RawVolume {
    pub guid_path: String,
    pub drive_letters: Vec<String>,
    pub label: Option<String>,
    pub file_system: Option<String>,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub disk_numbers: Vec<u32>,
    pub extents_error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RawThermal {
    pub nvml_error: Option<String>,
    pub gpus: Vec<RawGpuTemp>,
    pub zones: Vec<RawZoneTemp>,
}

#[derive(Debug, Clone, Default)]
pub struct RawGpuTemp {
    pub name: Option<String>,
    pub vendor_id: Option<u32>,
    pub device_id: Option<u32>,
    pub bus: Option<u32>,
    pub device: Option<u32>,
    pub function: Option<u32>,
    pub celsius: Option<i32>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RawZoneTemp {
    pub name: Option<String>,
    pub celsius: Option<i32>,
}
