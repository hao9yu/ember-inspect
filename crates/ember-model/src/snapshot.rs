use serde::{Deserialize, Serialize};

use crate::{
    cpu::CpuInfo, gpu::GpuInfo, memory::MemoryInfo, motherboard::MotherboardInfo, os::OsInfo,
    storage::StorageInfo, thermal::ThermalInfo,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub collected_at_unix: i64,
    pub elevated: bool,
    pub phase: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub meta: SnapshotMeta,
    pub os: OsInfo,
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub memory: MemoryInfo,
    pub storage: StorageInfo,
    pub motherboard: MotherboardInfo,
    pub thermal: ThermalInfo,
}
