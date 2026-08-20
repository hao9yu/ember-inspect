#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{__cpuid, CpuidResult};

use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetNativeSystemInfo, RelationAll, RelationCache,
    RelationProcessorCore, RelationProcessorPackage, CACHE_RELATIONSHIP, PROCESSOR_RELATIONSHIP,
    SYSTEM_INFO, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};

use crate::raw::{RawCache, RawCpu};

pub fn collect_cpu() -> RawCpu {
    let mut cpu = RawCpu {
        architecture: Some(native_architecture()),
        ..RawCpu::default()
    };

    #[cfg(target_arch = "x86_64")]
    {
        let (vendor, max_basic) = cpuid_vendor();
        cpu.vendor = vendor;
        cpu.max_basic_leaf = Some(max_basic);
        cpu.brand = cpuid_brand();
        cpu.cpuid_base_mhz = cpuid_base_mhz(max_basic);
    }

    if let Err(err) = fill_topology(&mut cpu) {
        cpu.topology_error = Some(err);
    }
    cpu
}

fn native_architecture() -> u16 {
    let mut info = SYSTEM_INFO::default();
    unsafe {
        GetNativeSystemInfo(&mut info);
        info.Anonymous.Anonymous.wProcessorArchitecture.0
    }
}

#[cfg(target_arch = "x86_64")]
fn cpuid_vendor() -> (Option<String>, u32) {
    let info = __cpuid(0);
    let mut raw = [0u8; 12];
    raw[0..4].copy_from_slice(&info.ebx.to_le_bytes());
    raw[4..8].copy_from_slice(&info.edx.to_le_bytes());
    raw[8..12].copy_from_slice(&info.ecx.to_le_bytes());
    let vendor = String::from_utf8_lossy(&raw).trim().to_string();
    (
        if vendor.is_empty() {
            None
        } else {
            Some(vendor)
        },
        info.eax,
    )
}

#[cfg(target_arch = "x86_64")]
fn cpuid_brand() -> Option<String> {
    let ext = __cpuid(0x8000_0000);
    if ext.eax < 0x8000_0004 {
        return None;
    }
    let mut bytes = Vec::with_capacity(48);
    for leaf in 0x8000_0002..=0x8000_0004 {
        let CpuidResult { eax, ebx, ecx, edx } = __cpuid(leaf);
        bytes.extend_from_slice(&eax.to_le_bytes());
        bytes.extend_from_slice(&ebx.to_le_bytes());
        bytes.extend_from_slice(&ecx.to_le_bytes());
        bytes.extend_from_slice(&edx.to_le_bytes());
    }
    let brand = String::from_utf8_lossy(&bytes)
        .trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if brand.is_empty() {
        None
    } else {
        Some(brand)
    }
}

#[cfg(target_arch = "x86_64")]
fn cpuid_base_mhz(max_basic: u32) -> Option<u32> {
    if max_basic < 0x16 {
        return None;
    }
    let info = __cpuid(0x16);
    let mhz = info.eax & 0xFFFF;
    if mhz == 0 {
        None
    } else {
        Some(mhz)
    }
}

fn fill_topology(cpu: &mut RawCpu) -> Result<(), String> {
    let mut size = 0u32;
    unsafe {
        let _ = GetLogicalProcessorInformationEx(RelationAll, None, &mut size);
    }
    if size == 0 {
        return Err("GetLogicalProcessorInformationEx size was 0".into());
    }
    let mut buf = vec![0u8; size as usize];
    unsafe {
        GetLogicalProcessorInformationEx(RelationAll, Some(buf.as_mut_ptr().cast()), &mut size)
            .map_err(|e| e.to_string())?;
    }

    let mut cores = 0u32;
    let mut threads = 0u32;
    let mut packages = 0u32;
    let mut perf = 0u32;
    let mut eff = 0u32;
    let mut saw_nonzero_class = false;
    let mut caches = Vec::new();

    let mut offset = 0usize;
    let end = size as usize;
    while offset + 8 <= end {
        let info = unsafe {
            &*(buf.as_ptr().add(offset) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX)
        };
        let rec_size = info.Size as usize;
        if rec_size == 0 || offset + rec_size > end {
            break;
        }
        match info.Relationship {
            relation if relation == RelationProcessorCore => {
                cores += 1;
                let processor = unsafe { &info.Anonymous.Processor };
                threads += count_thread_mask(processor);
                if processor.EfficiencyClass > 0 {
                    saw_nonzero_class = true;
                    perf += 1;
                } else {
                    eff += 1;
                }
            }
            relation if relation == RelationProcessorPackage => {
                packages += 1;
            }
            relation if relation == RelationCache => {
                let cache = unsafe { &info.Anonymous.Cache };
                caches.push(raw_cache(cache));
            }
            _ => {}
        }
        offset += rec_size;
    }

    cpu.physical_cores = Some(cores);
    cpu.logical_processors = Some(threads);
    cpu.packages = Some(packages);
    cpu.hybrid = saw_nonzero_class;
    if saw_nonzero_class {
        cpu.performance_cores = Some(perf);
        cpu.efficiency_cores = Some(eff);
    }
    cpu.caches = caches;
    Ok(())
}

fn count_thread_mask(processor: &PROCESSOR_RELATIONSHIP) -> u32 {
    let group_count = processor.GroupCount as usize;
    if group_count == 0 {
        return 1;
    }
    let masks = unsafe { std::slice::from_raw_parts(processor.GroupMask.as_ptr(), group_count) };
    masks
        .iter()
        .map(|g| g.Mask.count_ones())
        .sum::<u32>()
        .max(1)
}

fn raw_cache(cache: &CACHE_RELATIONSHIP) -> RawCache {
    RawCache {
        level: cache.Level,
        kind: cache.Type.0 as u32,
        size_bytes: cache.CacheSize,
        line_size: cache.LineSize,
        associativity: cache.Associativity,
    }
}
