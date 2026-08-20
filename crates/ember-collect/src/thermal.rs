use windows::core::{s, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, HANDLE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};

use crate::raw::{RawGpuTemp, RawThermal, RawZoneTemp};
use crate::wide::{from_wide, to_wide};

const NVML_SUCCESS: i32 = 0;
const NVML_TEMPERATURE_GPU: u32 = 0;

#[repr(C)]
struct NvmlPciInfo {
    bus_id: [u8; 32],
    domain: u32,
    bus: u32,
    device: u32,
    pci_device_id: u32,
    pci_sub_system_id: u32,
    bus_id_legacy: [u8; 16],
}

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlShutdown = unsafe extern "C" fn() -> i32;
type NvmlGetCount = unsafe extern "C" fn(*mut u32) -> i32;
type NvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut std::ffi::c_void) -> i32;
type NvmlGetName = unsafe extern "C" fn(*mut std::ffi::c_void, *mut i8, u32) -> i32;
type NvmlGetTemp = unsafe extern "C" fn(*mut std::ffi::c_void, u32, *mut u32) -> i32;
type NvmlGetPci = unsafe extern "C" fn(*mut std::ffi::c_void, *mut NvmlPciInfo) -> i32;

pub fn collect_thermal() -> RawThermal {
    let (gpus, nvml_error) = collect_nvml();
    RawThermal {
        nvml_error,
        gpus,
        zones: collect_zones(),
    }
}

fn collect_nvml() -> (Vec<RawGpuTemp>, Option<String>) {
    let Some(module) = load_nvml() else {
        return (Vec::new(), Some("nvml.dll not found".into()));
    };
    unsafe {
        let Some(init) = proc::<NvmlInit>(module, s!("nvmlInit_v2"))
            .or_else(|| proc::<NvmlInit>(module, s!("nvmlInit")))
        else {
            let _ = FreeLibrary(module);
            return (Vec::new(), Some("nvmlInit missing".into()));
        };
        let shutdown = proc::<NvmlShutdown>(module, s!("nvmlShutdown"));
        let get_count = proc::<NvmlGetCount>(module, s!("nvmlDeviceGetCount_v2"))
            .or_else(|| proc::<NvmlGetCount>(module, s!("nvmlDeviceGetCount")));
        let get_handle = proc::<NvmlGetHandle>(module, s!("nvmlDeviceGetHandleByIndex_v2"))
            .or_else(|| proc::<NvmlGetHandle>(module, s!("nvmlDeviceGetHandleByIndex")));
        let get_name = proc::<NvmlGetName>(module, s!("nvmlDeviceGetName"));
        let get_temp = proc::<NvmlGetTemp>(module, s!("nvmlDeviceGetTemperature"));
        let get_pci = proc::<NvmlGetPci>(module, s!("nvmlDeviceGetPciInfo_v3"))
            .or_else(|| proc::<NvmlGetPci>(module, s!("nvmlDeviceGetPciInfo_v2")));

        let status = init();
        if status != NVML_SUCCESS {
            if let Some(shutdown) = shutdown {
                let _ = shutdown();
            }
            let _ = FreeLibrary(module);
            return (Vec::new(), Some(format!("nvmlInit {status}")));
        }

        let mut out = Vec::new();
        if let (Some(get_count), Some(get_handle), Some(get_temp)) = (get_count, get_handle, get_temp)
        {
            let mut count = 0u32;
            if get_count(&mut count) == NVML_SUCCESS {
                for index in 0..count {
                    out.push(read_nvml_gpu(index, get_handle, get_name, get_temp, get_pci));
                }
            }
        }

        if let Some(shutdown) = shutdown {
            let _ = shutdown();
        }
        let _ = FreeLibrary(module);
        (out, None)
    }
}

fn read_nvml_gpu(
    index: u32,
    get_handle: NvmlGetHandle,
    get_name: Option<NvmlGetName>,
    get_temp: NvmlGetTemp,
    get_pci: Option<NvmlGetPci>,
) -> RawGpuTemp {
    let mut device = std::ptr::null_mut();
    if unsafe { get_handle(index, &mut device) } != NVML_SUCCESS || device.is_null() {
        return RawGpuTemp {
            error: Some("nvml handle".into()),
            ..RawGpuTemp::default()
        };
    }

    let mut gpu = RawGpuTemp::default();
    if let Some(get_name) = get_name {
        let mut buf = [0i8; 96];
        if unsafe { get_name(device, buf.as_mut_ptr(), buf.len() as u32) } == NVML_SUCCESS {
            gpu.name = cstr_from_i8(&buf);
        }
    }
    if let Some(get_pci) = get_pci {
        let mut pci = unsafe { std::mem::zeroed::<NvmlPciInfo>() };
        if unsafe { get_pci(device, &mut pci) } == NVML_SUCCESS {
            gpu.bus = Some(pci.bus);
            gpu.device = Some(pci.device);
            gpu.function = pci_function_from_bus_id(&pci.bus_id);
            let (vendor, device_id) = split_pci_device_id(pci.pci_device_id);
            gpu.vendor_id = vendor;
            gpu.device_id = device_id;
        }
    }
    let mut temp = 0u32;
    if unsafe { get_temp(device, NVML_TEMPERATURE_GPU, &mut temp) } == NVML_SUCCESS {
        let celsius = temp as i32;
        if (-40..=125).contains(&celsius) {
            gpu.celsius = Some(celsius);
        } else {
            gpu.error = Some("nvml temperature out of range".into());
        }
    } else {
        gpu.error = Some("nvml temperature".into());
    }
    gpu
}

fn split_pci_device_id(id: u32) -> (Option<u32>, Option<u32>) {
    let low = id & 0xFFFF;
    let high = id >> 16;
    if low == 0x10DE || low == 0x1002 || low == 0x8086 || low == 0x1414 {
        (Some(low), Some(high))
    } else if high == 0x10DE || high == 0x1002 || high == 0x8086 || high == 0x1414 {
        (Some(high), Some(low))
    } else if low != 0 && high != 0 {
        (Some(low), Some(high))
    } else {
        (None, None)
    }
}

fn pci_function_from_bus_id(bus_id: &[u8; 32]) -> Option<u32> {
    let text = String::from_utf8_lossy(bus_id);
    let text = text.trim_matches(char::from(0)).trim();
    text.rsplit('.').next()?.parse().ok()
}

fn cstr_from_i8(buf: &[i8]) -> Option<String> {
    let bytes: Vec<u8> = buf.iter().map(|b| *b as u8).take_while(|b| *b != 0).collect();
    let text = String::from_utf8_lossy(&bytes).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn load_nvml() -> Option<windows::Win32::Foundation::HMODULE> {
    let mut paths = Vec::new();
    if let Ok(root) = std::env::var("ProgramFiles") {
        paths.push(format!(r"{root}\NVIDIA Corporation\NVSMI\nvml.dll"));
    }
    if let Ok(win) = std::env::var("SystemRoot") {
        paths.push(format!(r"{win}\System32\nvml.dll"));
    }
    for path in paths {
        let wide = to_wide(&path);
        let loaded = unsafe {
            LoadLibraryExW(
                PCWSTR(wide.as_ptr()),
                HANDLE::default(),
                LOAD_WITH_ALTERED_SEARCH_PATH,
            )
        };
        if let Ok(module) = loaded {
            return Some(module);
        }
    }
    None
}

fn proc<T: Copy>(module: windows::Win32::Foundation::HMODULE, name: windows::core::PCSTR) -> Option<T> {
    unsafe {
        let f = GetProcAddress(module, name)?;
        Some(std::mem::transmute_copy(&f))
    }
}

fn collect_zones() -> Vec<RawZoneTemp> {
    let mut query = 0isize;
    if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
        return Vec::new();
    }
    let path = to_wide(r"\Thermal Zone Information(*)\HighPrecisionTemperature");
    let mut counter = 0isize;
    let mut status = unsafe { PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut counter) };
    if status != 0 {
        let fallback = to_wide(r"\Thermal Zone Information(*)\Temperature");
        status = unsafe { PdhAddEnglishCounterW(query, PCWSTR(fallback.as_ptr()), 0, &mut counter) };
    }
    if status != 0 {
        unsafe {
            let _ = PdhCloseQuery(query);
        }
        return Vec::new();
    }
    unsafe {
        let _ = PdhCollectQueryData(query);
        let _ = PdhCollectQueryData(query);
    }

    let mut size = 0u32;
    let mut count = 0u32;
    let more = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None)
    };
    if size == 0 {
        unsafe {
            let _ = PdhCloseQuery(query);
        }
        return Vec::new();
    }
    let mut buf = vec![0u8; size as usize];
    let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size,
            &mut count,
            Some(items),
        )
    };
    let mut zones = Vec::new();
    if (status == 0 || more != 0) && count > 0 {
        let slice = unsafe { std::slice::from_raw_parts(items, count as usize) };
        for item in slice {
            if item.FmtValue.CStatus != 0 {
                continue;
            }
            let name = unsafe { from_wide(item.szName.as_wide()) };
            let value = unsafe { item.FmtValue.Anonymous.doubleValue };
            if let Some(celsius) = zone_celsius(value) {
                zones.push(RawZoneTemp {
                    name: if name.is_empty() { None } else { Some(name) },
                    celsius: Some(celsius),
                });
            }
        }
    }
    unsafe {
        let _ = PdhCloseQuery(query);
    }
    zones
}

fn zone_celsius(value: f64) -> Option<i32> {
    if !value.is_finite() {
        return None;
    }
    let n = value.round();
    let celsius = if (2000.0..=4000.0).contains(&n) {
        ((n / 10.0) - 273.15).round() as i32
    } else if (200.0..=400.0).contains(&n) {
        (n - 273.15).round() as i32
    } else {
        n as i32
    };
    if (-40..=125).contains(&celsius) {
        Some(celsius)
    } else {
        None
    }
}
