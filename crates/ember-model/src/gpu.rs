use serde::{Deserialize, Serialize};

use crate::field::Field;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PciLocation {
    pub vendor_id: u16,
    pub device_id: u16,
    pub subsystem_id: u32,
    pub revision: u32,
    pub bus: Option<u32>,
    pub device: Option<u32>,
    pub function: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: Field<String>,
    pub manufacturer: Field<String>,
    pub vendor_id: Field<u16>,
    pub device_id: Field<u16>,
    pub dedicated_vram_bytes: Field<u64>,
    pub shared_memory_bytes: Field<u64>,
    pub driver_version: Field<String>,
    pub driver_date: Field<String>,
    pub pci: Field<PciLocation>,
    pub is_software_renderer: bool,
}
