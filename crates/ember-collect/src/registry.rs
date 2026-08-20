use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    REG_SZ, REG_VALUE_TYPE,
};

use crate::wide::{from_wide, to_wide};
use crate::CollectError;

pub fn read_hkml_sz(subkey: &str, name: &str) -> Result<Option<String>, CollectError> {
    let key = open_hkml(subkey)?;
    let result = query_sz(key, name);
    unsafe {
        let _ = RegCloseKey(key);
    }
    result
}

pub fn read_hkml_dword(subkey: &str, name: &str) -> Result<Option<u32>, CollectError> {
    let key = open_hkml(subkey)?;
    let result = query_dword(key, name);
    unsafe {
        let _ = RegCloseKey(key);
    }
    result
}

fn open_hkml(subkey: &str) -> Result<HKEY, CollectError> {
    let subkey_w = to_wide(subkey);
    let mut key = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey_w.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(CollectError::new(
            "RegOpenKeyExW",
            format!("status={} subkey={subkey}", status.0),
        ));
    }
    Ok(key)
}

fn query_sz(key: HKEY, name: &str) -> Result<Option<String>, CollectError> {
    let name_w = to_wide(name);
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        return Ok(None);
    }
    let mut buf = vec![0u8; size as usize];
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return Ok(None);
    }
    if ty != REG_SZ {
        return Ok(None);
    }
    let u16_len = (size as usize) / 2;
    let wide = buf
        .chunks_exact(2)
        .take(u16_len)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect::<Vec<_>>();
    let text = from_wide(&wide);
    if text.is_empty() {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}

fn query_dword(key: HKEY, name: &str) -> Result<Option<u32>, CollectError> {
    let name_w = to_wide(name);
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 4u32;
    let mut value = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut ty),
            Some((&mut value as *mut u32).cast::<u8>()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS || ty != REG_DWORD {
        return Ok(None);
    }
    Ok(Some(value))
}
