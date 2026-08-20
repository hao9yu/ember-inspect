use serde::{Deserialize, Serialize};

use crate::field::Field;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalKind {
    Cpu,
    Gpu,
    Disk,
    Zone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThermalSensor {
    pub kind: ThermalKind,
    pub name: Field<String>,
    pub celsius: Field<i32>,
    pub warning_celsius: Field<i32>,
    pub critical_celsius: Field<i32>,
    pub source: Field<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThermalInfo {
    pub sensors: Vec<ThermalSensor>,
}
