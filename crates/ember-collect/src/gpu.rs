use windows::core::GUID;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceRegistryPropertyW, DIGCF_PRESENT, SPDRP_ADDRESS, SPDRP_BUSNUMBER, SPDRP_DRIVER,
    SPDRP_HARDWAREID, SPDRP_LOCATION_INFORMATION, SP_DEVINFO_DATA,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE,
};

use crate::raw::RawGpu;
use crate::registry;
use crate::wide::{from_wide, parse_multi_sz};

const GUID_DEVCLASS_DISPLAY: GUID = GUID::from_u128(0x4d36e968_e325_11ce_bfc1_08002be10318);

#[derive(Clone)]
struct DisplayDriver {
    vendor_id: u16,
    device_id: u16,
    driver_version: Option<String>,
    driver_date: Option<String>,
    location: Option<String>,
    bus: Option<u32>,
    device: Option<u32>,
    function: Option<u32>,
}

pub fn collect_gpus() -> Vec<RawGpu> {
    let drivers = collect_display_drivers();
    match collect_dxgi() {
        Ok(mut gpus) => {
            for gpu in &mut gpus {
                if let Some(driver) =
                    match_driver(&drivers, gpu.vendor_id as u16, gpu.device_id as u16)
                {
                    gpu.driver_version = driver.driver_version.clone();
                    gpu.driver_date = driver.driver_date.clone();
                    gpu.location = driver.location.clone();
                    gpu.bus = driver.bus.or(gpu.bus);
                    gpu.device = driver.device.or(gpu.device);
                    gpu.function = driver.function.or(gpu.function);
                    parse_pci_location(gpu);
                }
            }
            dedupe_physical_gpus(gpus)
        }
        Err(_) => Vec::new(),
    }
}

fn dedupe_physical_gpus(gpus: Vec<RawGpu>) -> Vec<RawGpu> {
    let mut unique = Vec::new();
    for gpu in gpus {
        let duplicate = unique.iter().any(|existing: &RawGpu| {
            existing.vendor_id == gpu.vendor_id
                && existing.device_id == gpu.device_id
                && existing.software == gpu.software
                && existing.bus.is_some()
                && existing.bus == gpu.bus
                && existing.device == gpu.device
                && existing.function == gpu.function
        });
        if !duplicate {
            unique.push(gpu);
        }
    }
    unique
}

fn collect_dxgi() -> windows::core::Result<Vec<RawGpu>> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut gpus = Vec::new();
        let mut index = 0u32;
        loop {
            match factory.EnumAdapters1(index) {
                Ok(adapter) => {
                    let desc: DXGI_ADAPTER_DESC1 = adapter.GetDesc1()?;
                    gpus.push(desc_to_raw(&desc));
                    index += 1;
                }
                Err(_) => break,
            }
        }
        Ok(gpus)
    }
}

fn desc_to_raw(desc: &DXGI_ADAPTER_DESC1) -> RawGpu {
    let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || desc.VendorId == 0x1414;
    RawGpu {
        name: from_wide(&desc.Description),
        vendor_id: desc.VendorId,
        device_id: desc.DeviceId,
        subsystem_id: desc.SubSysId,
        revision: desc.Revision,
        dedicated_vram_bytes: desc.DedicatedVideoMemory as u64,
        shared_memory_bytes: desc.SharedSystemMemory as u64,
        software,
        luid_low: desc.AdapterLuid.LowPart,
        luid_high: desc.AdapterLuid.HighPart,
        driver_version: None,
        driver_date: None,
        location: None,
        bus: None,
        device: None,
        function: None,
    }
}

fn collect_display_drivers() -> Vec<DisplayDriver> {
    let mut out = Vec::new();
    unsafe {
        let set =
            match SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_DISPLAY), None, None, DIGCF_PRESENT) {
                Ok(handle) => handle,
                Err(_) => return out,
            };

        let mut index = 0u32;
        loop {
            let mut info = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(set, index, &mut info).is_err() {
                break;
            }
            index += 1;

            let hwids = device_multi_sz(set, &info, SPDRP_HARDWAREID);
            let location = device_sz(set, &info, SPDRP_LOCATION_INFORMATION);
            let driver_key = device_sz(set, &info, SPDRP_DRIVER);
            let (version, date) = driver_key
                .as_deref()
                .map(read_driver_node)
                .unwrap_or((None, None));
            let bus = device_dword(set, &info, SPDRP_BUSNUMBER);
            let address = device_dword(set, &info, SPDRP_ADDRESS);
            let (dev, func) = address
                .map(|addr| ((addr >> 16) & 0xFFFF, addr & 0xFFFF))
                .map(|(d, f)| (Some(d), Some(f)))
                .unwrap_or((None, None));
            let (loc_bus, loc_dev, loc_func) = location
                .as_deref()
                .map(parse_location_text)
                .unwrap_or((None, None, None));

            for id in hwids {
                if let Some((vendor_id, device_id)) = parse_pci_id(&id) {
                    out.push(DisplayDriver {
                        vendor_id,
                        device_id,
                        driver_version: version.clone(),
                        driver_date: date.clone(),
                        location: location.clone(),
                        bus: bus.or(loc_bus),
                        device: dev.or(loc_dev),
                        function: func.or(loc_func),
                    });
                }
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

fn match_driver(
    drivers: &[DisplayDriver],
    vendor_id: u16,
    device_id: u16,
) -> Option<&DisplayDriver> {
    drivers
        .iter()
        .find(|d| d.vendor_id == vendor_id && d.device_id == device_id)
}

fn parse_pci_id(hwid: &str) -> Option<(u16, u16)> {
    let upper = hwid.to_ascii_uppercase();
    let vendor = capture_hex(&upper, "VEN_")?;
    let device = capture_hex(&upper, "DEV_")?;
    Some((vendor, device))
}

fn capture_hex(text: &str, prefix: &str) -> Option<u16> {
    let start = text.find(prefix)? + prefix.len();
    let hex = text[start..].chars().take(4).collect::<String>();
    u16::from_str_radix(&hex, 16).ok()
}

fn parse_pci_location(gpu: &mut RawGpu) {
    let Some(location) = gpu.location.as_deref() else {
        return;
    };
    let (bus, device, function) = parse_location_text(location);
    gpu.bus = gpu.bus.or(bus);
    gpu.device = gpu.device.or(device);
    gpu.function = gpu.function.or(function);
}

fn parse_location_text(location: &str) -> (Option<u32>, Option<u32>, Option<u32>) {
    let lower = location.to_ascii_lowercase();
    (
        capture_number(&lower, "bus ").or_else(|| capture_number(&lower, "总线")),
        capture_number(&lower, "device ").or_else(|| capture_number(&lower, "设备")),
        capture_number(&lower, "function ").or_else(|| capture_number(&lower, "功能")),
    )
}

fn capture_number(text: &str, prefix: &str) -> Option<u32> {
    let start = text.find(prefix)? + prefix.len();
    let rest = text[start..].trim_start_matches(|c: char| c == ' ' || c == ':' || c == '：');
    let digits = rest
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>();
    digits.parse().ok()
}

fn read_driver_node(driver_key: &str) -> (Option<String>, Option<String>) {
    let subkey = format!(r"SYSTEM\CurrentControlSet\Control\Class\{driver_key}");
    let version = registry::read_hkml_sz(&subkey, "DriverVersion")
        .ok()
        .flatten();
    let date = registry::read_hkml_sz(&subkey, "DriverDate").ok().flatten();
    (version, date)
}

unsafe fn device_sz(
    set: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    info: &SP_DEVINFO_DATA,
    property: windows::Win32::Devices::DeviceAndDriverInstallation::SETUP_DI_REGISTRY_PROPERTY,
) -> Option<String> {
    let mut size = 0u32;
    let _ = SetupDiGetDeviceRegistryPropertyW(set, info, property, None, None, Some(&mut size));
    if size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    SetupDiGetDeviceRegistryPropertyW(set, info, property, None, Some(&mut buf), Some(&mut size))
        .ok()?;
    let wide = bytes_to_u16(&buf);
    let text = from_wide(&wide);
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

unsafe fn device_multi_sz(
    set: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    info: &SP_DEVINFO_DATA,
    property: windows::Win32::Devices::DeviceAndDriverInstallation::SETUP_DI_REGISTRY_PROPERTY,
) -> Vec<String> {
    let mut size = 0u32;
    let _ = SetupDiGetDeviceRegistryPropertyW(set, info, property, None, None, Some(&mut size));
    if size == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u8; size as usize];
    if SetupDiGetDeviceRegistryPropertyW(set, info, property, None, Some(&mut buf), Some(&mut size))
        .is_err()
    {
        return Vec::new();
    }
    parse_multi_sz(&bytes_to_u16(&buf))
}

unsafe fn device_dword(
    set: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    info: &SP_DEVINFO_DATA,
    property: windows::Win32::Devices::DeviceAndDriverInstallation::SETUP_DI_REGISTRY_PROPERTY,
) -> Option<u32> {
    let mut buf = [0u8; 4];
    let mut size = 4u32;
    SetupDiGetDeviceRegistryPropertyW(set, info, property, None, Some(&mut buf), Some(&mut size))
        .ok()?;
    if size < 4 {
        return None;
    }
    Some(u32::from_le_bytes(buf))
}

fn bytes_to_u16(buf: &[u8]) -> Vec<u16> {
    buf.chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect()
}
