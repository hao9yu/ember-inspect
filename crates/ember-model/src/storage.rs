use serde::{Deserialize, Serialize};

use crate::field::Field;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBus {
    Nvme,
    Sata,
    Scsi,
    Ata,
    Usb,
    Raid,
    Sas,
    ScsiIscsi,
    Virtual,
    FileBackedVirtual,
    Spaces,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageMedia {
    Hdd,
    Ssd,
    Unspecified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageVolume {
    pub guid_path: Field<String>,
    pub drive_letters: Field<Vec<String>>,
    pub label: Field<String>,
    pub file_system: Field<String>,
    pub total_bytes: Field<u64>,
    pub free_bytes: Field<u64>,
    pub used_bytes: Field<u64>,
    pub disk_numbers: Field<Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalDisk {
    pub index: Field<u32>,
    pub path: Field<String>,
    pub model: Field<String>,
    pub serial: Field<String>,
    pub firmware: Field<String>,
    pub capacity_bytes: Field<u64>,
    pub bus: Field<StorageBus>,
    pub media: Field<StorageMedia>,
    pub removable: Field<bool>,
    pub open_access: Field<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageInfo {
    pub disks: Vec<PhysicalDisk>,
    pub volumes: Vec<StorageVolume>,
}
