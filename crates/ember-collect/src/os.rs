use windows::Win32::System::SystemInformation::{
    GetNativeSystemInfo, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};

use crate::raw::{RawMemoryStatus, RawOs};
use crate::registry;
use crate::wide::from_wide;
use crate::CollectError;

const NT_CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

#[repr(C)]
struct RtlOsVersionInfo {
    dw_os_version_info_size: u32,
    dw_major_version: u32,
    dw_minor_version: u32,
    dw_build_number: u32,
    dw_platform_id: u32,
    sz_csd_version: [u16; 128],
}

#[link(name = "ntdll")]
extern "system" {
    fn RtlGetVersion(info: *mut RtlOsVersionInfo) -> i32;
}

pub fn collect_os() -> Result<RawOs, CollectError> {
    let mut info = RawOs {
        uptime_ms: Some(unsafe { GetTickCount64() }),
        architecture: Some(native_architecture()),
        hostname: hostname(),
        ..RawOs::default()
    };

    let mut rtl = RtlOsVersionInfo {
        dw_os_version_info_size: std::mem::size_of::<RtlOsVersionInfo>() as u32,
        dw_major_version: 0,
        dw_minor_version: 0,
        dw_build_number: 0,
        dw_platform_id: 0,
        sz_csd_version: [0; 128],
    };
    let status = unsafe { RtlGetVersion(&mut rtl) };
    if status == 0 {
        info.major = Some(rtl.dw_major_version);
        info.minor = Some(rtl.dw_minor_version);
        info.build = Some(rtl.dw_build_number);
    }

    info.product_name = registry::read_hkml_sz(NT_CURRENT_VERSION, "ProductName")
        .ok()
        .flatten();
    info.display_version = registry::read_hkml_sz(NT_CURRENT_VERSION, "DisplayVersion")
        .ok()
        .flatten()
        .or_else(|| {
            registry::read_hkml_sz(NT_CURRENT_VERSION, "ReleaseId")
                .ok()
                .flatten()
        });
    info.current_build = registry::read_hkml_sz(NT_CURRENT_VERSION, "CurrentBuildNumber")
        .ok()
        .flatten();
    info.ubr = registry::read_hkml_dword(NT_CURRENT_VERSION, "UBR")
        .ok()
        .flatten();
    info.install_date_unix = registry::read_hkml_dword(NT_CURRENT_VERSION, "InstallDate")
        .ok()
        .flatten()
        .map(u64::from);

    Ok(info)
}

pub fn collect_memory_status() -> RawMemoryStatus {
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok.is_ok() {
        RawMemoryStatus {
            total_phys_bytes: Some(status.ullTotalPhys),
        }
    } else {
        RawMemoryStatus::default()
    }
}

fn native_architecture() -> u16 {
    let mut info = SYSTEM_INFO::default();
    unsafe {
        GetNativeSystemInfo(&mut info);
        info.Anonymous.Anonymous.wProcessorArchitecture.0
    }
}

fn hostname() -> Option<String> {
    use windows::Win32::System::SystemInformation::{
        ComputerNamePhysicalDnsHostname, GetComputerNameExW,
    };
    let mut size = 0u32;
    unsafe {
        let _ = GetComputerNameExW(
            ComputerNamePhysicalDnsHostname,
            windows::core::PWSTR::null(),
            &mut size,
        );
    }
    if size == 0 {
        return None;
    }
    let mut buf = vec![0u16; size as usize];
    let result = unsafe {
        GetComputerNameExW(
            ComputerNamePhysicalDnsHostname,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    };
    if result.is_ok() {
        Some(from_wide(&buf))
    } else {
        None
    }
}
