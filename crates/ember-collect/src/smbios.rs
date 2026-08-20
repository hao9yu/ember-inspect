use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};

use crate::raw::{RawSmbios, RawSmbiosStructure};
use crate::CollectError;

pub fn read_smbios() -> Result<RawSmbios, CollectError> {
    let bytes = read_raw_table()?;
    if bytes.len() < 8 {
        return Err(CollectError::new(
            "GetSystemFirmwareTable",
            "RSMB buffer too small",
        ));
    }
    let major = bytes[1];
    let minor = bytes[2];
    let length = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let table = bytes.get(8..8 + length).unwrap_or(&bytes[8..]);
    let structures = parse_structures(table);
    Ok(RawSmbios {
        error: None,
        major,
        minor,
        structures,
    })
}

fn read_raw_table() -> Result<Vec<u8>, CollectError> {
    unsafe {
        let size = GetSystemFirmwareTable(RSMB, 0, None);
        if size == 0 {
            return Err(CollectError::new(
                "GetSystemFirmwareTable",
                "size query returned 0",
            ));
        }
        let mut buf = vec![0u8; size as usize];
        let written = GetSystemFirmwareTable(RSMB, 0, Some(buf.as_mut_slice()));
        if written == 0 {
            return Err(CollectError::new(
                "GetSystemFirmwareTable",
                "read returned 0",
            ));
        }
        buf.truncate(written as usize);
        Ok(buf)
    }
}

fn parse_structures(data: &[u8]) -> Vec<RawSmbiosStructure> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset + 4 <= data.len() {
        let ty = data[offset];
        let length = data[offset + 1] as usize;
        if length < 4 || offset + length > data.len() {
            break;
        }
        let handle = u16::from_le_bytes([data[offset + 2], data[offset + 3]]);
        let formatted = data[offset..offset + length].to_vec();
        let (strings, next) = parse_strings(data, offset + length);
        out.push(RawSmbiosStructure {
            ty,
            handle,
            formatted,
            strings,
        });
        if ty == 127 {
            break;
        }
        offset = next;
    }
    out
}

fn parse_strings(data: &[u8], mut pos: usize) -> (Vec<String>, usize) {
    let mut strings = Vec::new();
    if pos >= data.len() {
        return (strings, pos);
    }
    if data[pos] == 0 {
        pos += 1;
        if pos < data.len() && data[pos] == 0 {
            pos += 1;
        }
        return (strings, pos);
    }
    while pos < data.len() && data[pos] != 0 {
        let start = pos;
        while pos < data.len() && data[pos] != 0 {
            pos += 1;
        }
        let raw = &data[start..pos];
        strings.push(decode_smbios_string(raw));
        if pos < data.len() {
            pos += 1;
        }
    }
    if pos < data.len() && data[pos] == 0 {
        pos += 1;
    }
    (strings, pos)
}

fn decode_smbios_string(raw: &[u8]) -> String {
    if raw.is_empty() {
        return String::new();
    }
    if raw.iter().all(|b| *b < 128) {
        String::from_utf8_lossy(raw).trim().to_string()
    } else {
        String::from_utf8_lossy(raw).trim().to_string()
    }
}

impl RawSmbiosStructure {
    pub fn byte(&self, offset: usize) -> Option<u8> {
        self.formatted.get(offset).copied()
    }

    pub fn word(&self, offset: usize) -> Option<u16> {
        let b = self.formatted.get(offset..offset + 2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn dword(&self, offset: usize) -> Option<u32> {
        let b = self.formatted.get(offset..offset + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn string_at(&self, offset: usize) -> Option<String> {
        let index = self.byte(offset)? as usize;
        if index == 0 {
            return None;
        }
        self.strings
            .get(index - 1)
            .cloned()
            .filter(|s| !s.is_empty())
    }
}
