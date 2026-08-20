use serde::{Deserialize, Serialize};

use crate::field::Field;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotherboardInfo {
    pub manufacturer: Field<String>,
    pub product: Field<String>,
    pub version: Field<String>,
    pub serial: Field<String>,
    pub system_manufacturer: Field<String>,
    pub system_product: Field<String>,
    pub system_version: Field<String>,
    pub system_serial: Field<String>,
    pub system_family: Field<String>,
    pub system_sku: Field<String>,
    pub bios_vendor: Field<String>,
    pub bios_version: Field<String>,
    pub bios_date: Field<String>,
}
