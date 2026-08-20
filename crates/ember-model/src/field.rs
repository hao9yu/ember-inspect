use serde::{Deserialize, Serialize};

/// 1.0 主路径只使用 Detected / Unavailable。
/// Derived 仅允许明确的单位换算（例如 DDR MT/s → 物理时钟）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldStatus {
    Detected,
    Unavailable,
    Derived,
    Estimated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnavailableReason {
    HardwareDoesNotExpose,
    OsApiDoesNotExpose,
    PermissionDenied,
    DriverLimitation,
    UnsupportedDevice,
    TemporaryReadFailure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field<T> {
    pub status: FieldStatus,
    pub value: Option<T>,
    pub reason: Option<UnavailableReason>,
}

impl<T> Field<T> {
    pub fn detected(value: T) -> Self {
        Self {
            status: FieldStatus::Detected,
            value: Some(value),
            reason: None,
        }
    }

    pub fn derived(value: T) -> Self {
        Self {
            status: FieldStatus::Derived,
            value: Some(value),
            reason: None,
        }
    }

    pub fn unavailable(reason: UnavailableReason) -> Self {
        Self {
            status: FieldStatus::Unavailable,
            value: None,
            reason: Some(reason),
        }
    }

    pub fn from_option(value: Option<T>, reason: UnavailableReason) -> Self {
        match value {
            Some(v) => Self::detected(v),
            None => Self::unavailable(reason),
        }
    }
}

impl Field<String> {
    pub fn from_nonempty(value: Option<String>, reason: UnavailableReason) -> Self {
        match value {
            Some(v) if !v.is_empty() => Self::detected(v),
            _ => Self::unavailable(reason),
        }
    }
}
