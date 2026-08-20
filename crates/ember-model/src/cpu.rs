use serde::{Deserialize, Serialize};

use crate::field::Field;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuArchitecture {
    X86,
    X64,
    Arm,
    Arm64,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuCache {
    pub level: u8,
    pub kind: String,
    pub size_bytes: Field<u64>,
    pub line_size_bytes: Field<u32>,
    pub associativity: Field<u32>,
    pub instance_count: Field<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuInfo {
    pub name: Field<String>,
    pub manufacturer: Field<String>,
    pub architecture: Field<CpuArchitecture>,
    pub physical_cores: Field<u32>,
    pub logical_processors: Field<u32>,
    pub packages: Field<u32>,
    pub performance_cores: Field<u32>,
    pub efficiency_cores: Field<u32>,
    pub base_clock_hz: Field<u64>,
    pub max_clock_hz: Field<u64>,
    pub current_clock_hz: Field<u64>,
    pub caches: Vec<CpuCache>,
}
