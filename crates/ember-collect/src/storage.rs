use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FindFirstVolumeW, FindNextVolumeW, FindVolumeClose, GetDiskFreeSpaceExW,
    GetVolumeInformationW, GetVolumePathNamesForVolumeNameW, FILE_ATTRIBUTE_NORMAL,
    FILE_SHARE_READ, FILE_SHARE_WRITE, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, OPEN_EXISTING,
};
use windows::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty,
    StorageDeviceTemperatureProperty, StorageDeviceTrimProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR,
    DEVICE_TRIM_DESCRIPTOR, DISK_EXTENT, DISK_GEOMETRY_EX, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_STORAGE_PREDICT_FAILURE, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_PREDICT_FAILURE, STORAGE_PROPERTY_QUERY, STORAGE_TEMPERATURE_DATA_DESCRIPTOR,
    STORAGE_TEMPERATURE_INFO, STORAGE_TEMPERATURE_VALUE_NOT_REPORTED, VOLUME_DISK_EXTENTS,
};
use windows::Win32::System::IO::DeviceIoControl;

use crate::raw::{RawDisk, RawVolume};
use crate::wide::{from_ascii_padded, from_wide, parse_multi_sz, to_wide};

pub fn collect_storage() -> (Vec<RawDisk>, Vec<RawVolume>) {
    (collect_disks(), collect_volumes())
}

fn collect_disks() -> Vec<RawDisk> {
    let mut disks = Vec::new();
    let mut missing_in_a_row = 0u32;
    for index in 0..32 {
        let path = format!(r"\\.\PhysicalDrive{index}");
        match open_physical(&path) {
            OpenResult::Missing => {
                missing_in_a_row += 1;
                if missing_in_a_row >= 3 {
                    break;
                }
            }
            OpenResult::Failed(err) => {
                missing_in_a_row = 0;
                disks.push(RawDisk {
                    index,
                    path,
                    open_error: Some(err),
                    ..RawDisk::default()
                });
            }
            OpenResult::Opened(handle, access) => {
                missing_in_a_row = 0;
                let mut disk = query_disk(index, &path, handle, access);
                unsafe {
                    let _ = CloseHandle(handle);
                }
                if disk.capacity_bytes.is_none() && access == "query" {
                    if let Ok(read_handle) = try_open(&path, GENERIC_READ.0) {
                        let retry = query_disk(index, &path, read_handle, "read");
                        unsafe {
                            let _ = CloseHandle(read_handle);
                        }
                        if retry.capacity_bytes.is_some() {
                            disk.capacity_bytes = retry.capacity_bytes;
                            disk.capacity_error = None;
                            disk.open_access = Some("read".into());
                        }
                        if disk.product.is_none() {
                            disk.vendor = retry.vendor;
                            disk.product = retry.product;
                            disk.serial = retry.serial;
                            disk.revision = retry.revision;
                            disk.bus_type = retry.bus_type;
                            disk.removable = retry.removable;
                        }
                    }
                }
                disks.push(disk);
            }
        }
    }
    disks
}

enum OpenResult {
    Missing,
    Failed(String),
    Opened(HANDLE, &'static str),
}

fn open_physical(path: &str) -> OpenResult {
    match try_open(path, 0) {
        Ok(handle) => return OpenResult::Opened(handle, "query"),
        Err(err) if is_missing(&err) => return OpenResult::Missing,
        Err(_) => {}
    }
    match try_open(path, GENERIC_READ.0) {
        Ok(handle) => OpenResult::Opened(handle, "read"),
        Err(err) if is_missing(&err) => OpenResult::Missing,
        Err(err) => OpenResult::Failed(err),
    }
}

fn is_missing(err: &str) -> bool {
    err.contains("2") || err.contains("3") || err.to_ascii_lowercase().contains("cannot find")
}

fn try_open(path: &str, access: u32) -> Result<HANDLE, String> {
    let wide = to_wide(path);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    match handle {
        Ok(h) if h != INVALID_HANDLE_VALUE => Ok(h),
        Ok(_) => Err("INVALID_HANDLE_VALUE".into()),
        Err(e) => Err(format!("{e}")),
    }
}

fn query_disk(index: u32, path: &str, handle: HANDLE, access: &'static str) -> RawDisk {
    let mut disk = RawDisk {
        index,
        path: path.to_string(),
        open_access: Some(access.to_string()),
        ..RawDisk::default()
    };

    match query_device_descriptor(handle) {
        Ok(desc) => {
            disk.vendor = desc.vendor;
            disk.product = desc.product;
            disk.serial = desc.serial;
            disk.revision = desc.revision;
            disk.bus_type = desc.bus_type;
            disk.removable = desc.removable;
        }
        Err(err) => disk.open_error = Some(err),
    }

    match query_length(handle) {
        Ok(bytes) => disk.capacity_bytes = Some(bytes),
        Err(err) => disk.capacity_error = Some(err),
    }

    disk.incurs_seek_penalty = query_seek_penalty(handle);
    disk.trim_enabled = query_trim(handle);

    match query_predict_failure(handle) {
        Ok(value) => disk.predict_failure = Some(value),
        Err(err) => disk.predict_failure_error = Some(err),
    }

    match query_temperature(handle) {
        Ok(temp) => {
            disk.temperature_celsius = temp.current;
            disk.temperature_warning_celsius = temp.warning;
            disk.temperature_critical_celsius = temp.critical;
            if temp.current.is_none() {
                disk.temperature_error = Some("temperature not reported".into());
            }
        }
        Err(err) => disk.temperature_error = Some(err),
    }

    disk
}

struct DeviceIdentity {
    vendor: Option<String>,
    product: Option<String>,
    serial: Option<String>,
    revision: Option<String>,
    bus_type: Option<u32>,
    removable: Option<bool>,
}

fn query_device_descriptor(handle: HANDLE) -> Result<DeviceIdentity, String> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut buf = vec![0u8; 4096];
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(buf.as_mut_ptr().cast()),
            buf.len() as u32,
            Some(&mut returned),
            None,
        )
        .map_err(|e| e.to_string())?;
    }
    if (returned as usize) < std::mem::size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return Err("STORAGE_DEVICE_DESCRIPTOR truncated".into());
    }
    let desc = unsafe { &*(buf.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };
    Ok(DeviceIdentity {
        vendor: offset_ascii(&buf, desc.VendorIdOffset),
        product: offset_ascii(&buf, desc.ProductIdOffset),
        serial: offset_ascii(&buf, desc.SerialNumberOffset),
        revision: offset_ascii(&buf, desc.ProductRevisionOffset),
        bus_type: Some(desc.BusType.0 as u32),
        removable: Some(desc.RemovableMedia.as_bool()),
    })
}

fn offset_ascii(buf: &[u8], offset: u32) -> Option<String> {
    if offset == 0 || offset as usize >= buf.len() {
        return None;
    }
    from_ascii_padded(&buf[offset as usize..])
}

fn query_length(handle: HANDLE) -> Result<u64, String> {
    #[repr(C, align(8))]
    struct AlignedGeometryBuf([u8; 64]);

    let mut buf = AlignedGeometryBuf([0u8; 64]);
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
            None,
            0,
            Some(buf.0.as_mut_ptr().cast()),
            buf.0.len() as u32,
            Some(&mut returned),
            None,
        )
        .map_err(|e| e.to_string())?;
        if (returned as usize) < 32 {
            return Err("DRIVE_GEOMETRY_EX truncated".into());
        }
        let info = &*(buf.0.as_ptr() as *const DISK_GEOMETRY_EX);
        if info.DiskSize <= 0 {
            return Err("DRIVE_GEOMETRY_EX DiskSize was empty".into());
        }
        Ok(info.DiskSize as u64)
    }
}

fn query_seek_penalty(handle: HANDLE) -> Option<bool> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut desc = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut desc as *mut DEVICE_SEEK_PENALTY_DESCRIPTOR).cast()),
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut returned),
            None,
        )
        .ok()?;
    }
    Some(desc.IncursSeekPenalty.as_bool())
}

fn query_trim(handle: HANDLE) -> Option<bool> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceTrimProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut desc = DEVICE_TRIM_DESCRIPTOR::default();
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut desc as *mut DEVICE_TRIM_DESCRIPTOR).cast()),
            std::mem::size_of::<DEVICE_TRIM_DESCRIPTOR>() as u32,
            Some(&mut returned),
            None,
        )
        .ok()?;
    }
    Some(desc.TrimEnabled.as_bool())
}

fn query_predict_failure(handle: HANDLE) -> Result<bool, String> {
    let mut data = STORAGE_PREDICT_FAILURE::default();
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_PREDICT_FAILURE,
            None,
            0,
            Some((&mut data as *mut STORAGE_PREDICT_FAILURE).cast()),
            std::mem::size_of::<STORAGE_PREDICT_FAILURE>() as u32,
            Some(&mut returned),
            None,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(data.PredictFailure != 0)
}

struct DiskTemperature {
    current: Option<i32>,
    warning: Option<i32>,
    critical: Option<i32>,
}

fn query_temperature(handle: HANDLE) -> Result<DiskTemperature, String> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceTemperatureProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut buf = vec![0u8; 4096];
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(buf.as_mut_ptr().cast()),
            buf.len() as u32,
            Some(&mut returned),
            None,
        )
        .map_err(|e| e.to_string())?;
    }
    if (returned as usize) < std::mem::size_of::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>() {
        return Err("STORAGE_TEMPERATURE_DATA_DESCRIPTOR truncated".into());
    }
    let desc = unsafe { &*(buf.as_ptr() as *const STORAGE_TEMPERATURE_DATA_DESCRIPTOR) };
    let count = desc.InfoCount as usize;
    let info_size = std::mem::size_of::<STORAGE_TEMPERATURE_INFO>();
    let header = std::mem::size_of::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>()
        - std::mem::size_of::<STORAGE_TEMPERATURE_INFO>();
    if header + count.saturating_mul(info_size) > returned as usize {
        return Err("STORAGE_TEMPERATURE_INFO truncated".into());
    }
    let mut current = reported_celsius(desc.TemperatureInfo[0].Temperature);
    if count > 0 {
        let infos = unsafe {
            std::slice::from_raw_parts(desc.TemperatureInfo.as_ptr(), count)
        };
        current = infos.iter().find_map(|info| reported_celsius(info.Temperature));
    }
    Ok(DiskTemperature {
        current,
        warning: reported_celsius(desc.WarningTemperature),
        critical: reported_celsius(desc.CriticalTemperature),
    })
}

fn reported_celsius(value: i16) -> Option<i32> {
    if value as u16 == STORAGE_TEMPERATURE_VALUE_NOT_REPORTED as u16 {
        return None;
    }
    let celsius = i32::from(value);
    if (-40..=125).contains(&celsius) {
        Some(celsius)
    } else {
        None
    }
}

fn collect_volumes() -> Vec<RawVolume> {
    let mut volumes = Vec::new();
    let mut name = [0u16; 80];
    let handle = unsafe { FindFirstVolumeW(&mut name) };
    let Ok(handle) = handle else {
        return volumes;
    };

    loop {
        let guid_path = from_wide(&name);
        volumes.push(query_volume(&guid_path));
        if unsafe { FindNextVolumeW(handle, &mut name) }.is_err() {
            break;
        }
    }
    unsafe {
        let _ = FindVolumeClose(handle);
    }
    volumes
}

fn query_volume(guid_path: &str) -> RawVolume {
    let mut volume = RawVolume {
        guid_path: guid_path.to_string(),
        ..RawVolume::default()
    };
    volume.drive_letters = volume_paths(guid_path);
    fill_volume_space(&mut volume);
    fill_volume_info(&mut volume);
    match volume_extents(guid_path) {
        Ok(numbers) => volume.disk_numbers = numbers,
        Err(err) => volume.extents_error = Some(err),
    }
    volume
}

fn volume_paths(guid_path: &str) -> Vec<String> {
    let wide = to_wide(guid_path);
    let mut needed = 0u32;
    unsafe {
        let _ = GetVolumePathNamesForVolumeNameW(PCWSTR(wide.as_ptr()), None, &mut needed);
    }
    if needed == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u16; needed as usize];
    let result = unsafe {
        GetVolumePathNamesForVolumeNameW(PCWSTR(wide.as_ptr()), Some(&mut buf), &mut needed)
    };
    if result.is_err() {
        return Vec::new();
    }
    parse_multi_sz(&buf)
}

fn fill_volume_space(volume: &mut RawVolume) {
    let target = volume
        .drive_letters
        .first()
        .cloned()
        .unwrap_or_else(|| volume.guid_path.clone());
    let wide = to_wide(&target);
    let mut free = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free as *mut u64),
            Some(&mut total as *mut u64),
            Some(&mut total_free as *mut u64),
        )
    };
    if ok.is_ok() {
        volume.total_bytes = Some(total);
        volume.free_bytes = Some(free);
    }
}

fn fill_volume_info(volume: &mut RawVolume) {
    let wide = to_wide(&volume.guid_path);
    let mut name = [0u16; 64];
    let mut fs = [0u16; 32];
    let mut serial = 0u32;
    let mut max_comp = 0u32;
    let mut flags = 0u32;
    let ok = unsafe {
        GetVolumeInformationW(
            PCWSTR(wide.as_ptr()),
            Some(&mut name),
            Some(&mut serial as *mut u32),
            Some(&mut max_comp as *mut u32),
            Some(&mut flags as *mut u32),
            Some(&mut fs),
        )
    };
    if ok.is_ok() {
        let label = from_wide(&name);
        if !label.is_empty() {
            volume.label = Some(label);
        }
        let file_system = from_wide(&fs);
        if !file_system.is_empty() {
            volume.file_system = Some(file_system);
        }
    }
}

fn volume_extents(guid_path: &str) -> Result<Vec<u32>, String> {
    let open_path = guid_path.trim_end_matches('\\');
    let handle = try_open(open_path, 0).or_else(|_| try_open(open_path, GENERIC_READ.0))?;
    let mut buf = vec![0u8; 1024];
    let mut returned = 0u32;
    let ioctl = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
            None,
            0,
            Some(buf.as_mut_ptr().cast()),
            buf.len() as u32,
            Some(&mut returned),
            None,
        )
    };
    unsafe {
        let _ = CloseHandle(handle);
    }
    ioctl.map_err(|e| e.to_string())?;
    if (returned as usize) < std::mem::size_of::<VOLUME_DISK_EXTENTS>() {
        return Err("VOLUME_DISK_EXTENTS truncated".into());
    }
    let header = unsafe { &*(buf.as_ptr() as *const VOLUME_DISK_EXTENTS) };
    let count = header.NumberOfDiskExtents as usize;
    let extents_ptr = unsafe {
        std::ptr::addr_of!((*(buf.as_ptr() as *const VOLUME_DISK_EXTENTS)).Extents)
            as *const DISK_EXTENT
    };
    let extents = unsafe { std::slice::from_raw_parts(extents_ptr, count.max(1).min(16)) };
    Ok(extents.iter().take(count).map(|e| e.DiskNumber).collect())
}
