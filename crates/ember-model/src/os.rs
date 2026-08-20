use serde::{Deserialize, Serialize};

use crate::field::Field;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OsArchitecture {
    X86,
    X64,
    Arm,
    Arm64,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsInfo {
    pub product_name: Field<String>,
    pub display_version: Field<String>,
    pub build: Field<String>,
    pub family: Field<String>,
    pub ubr: Field<u32>,
    pub architecture: Field<OsArchitecture>,
    pub hostname: Field<String>,
    pub install_date_unix: Field<u64>,
    /// Detected OS uptime. Boot timestamp is derived from this.
    pub uptime_ms: Field<u64>,
    pub boot_time_unix: Field<i64>,
}
