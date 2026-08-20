use serde::{Deserialize, Serialize};

use crate::field::Field;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryType {
    Ddr,
    Ddr2,
    Ddr2FbDimm,
    Ddr3,
    Ddr4,
    Ddr5,
    Lpddr,
    Lpddr2,
    Lpddr3,
    Lpddr4,
    Lpddr5,
    Hbm,
    Hbm2,
    Hbm3,
    Other,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryFormFactor {
    Dimm,
    Sodimm,
    RowOfChips,
    Other,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryModule {
    pub slot: Field<String>,
    pub bank: Field<String>,
    pub capacity_bytes: Field<u64>,
    pub memory_type: Field<MemoryType>,
    pub form_factor: Field<MemoryFormFactor>,
    pub rated_mt_s: Field<u32>,
    pub configured_mt_s: Field<u32>,
    pub physical_clock_mhz: Field<u32>,
    pub manufacturer: Field<String>,
    pub part_number: Field<String>,
    pub serial: Field<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_visible_bytes: Field<u64>,
    pub module_count: Field<u32>,
    pub modules: Vec<MemoryModule>,
}
