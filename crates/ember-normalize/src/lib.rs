mod sanitize;

use ember_collect::raw::{
    RawCache, RawCpu, RawDisk, RawGpu, RawGpuTemp, RawOs, RawSmbios, RawSmbiosStructure, RawSnapshot,
    RawThermal, RawVolume, RawZoneTemp,
};
use ember_model::*;

use crate::sanitize::sanitize_text;

pub fn normalize(raw: &RawSnapshot) -> Snapshot {
    Snapshot {
        meta: SnapshotMeta {
            collected_at_unix: unix_now(),
            elevated: raw.elevated,
            phase: "1-poc".to_string(),
        },
        os: normalize_os(&raw.os),
        cpu: normalize_cpu(&raw.cpu, &raw.smbios),
        gpus: raw.gpus.iter().map(normalize_gpu).collect(),
        memory: normalize_memory(&raw.smbios, &raw.memory_status),
        storage: StorageInfo {
            disks: raw.disks.iter().map(normalize_disk).collect(),
            volumes: raw.volumes.iter().map(normalize_volume).collect(),
        },
        motherboard: normalize_motherboard(&raw.smbios),
        thermal: normalize_thermal(raw),
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn normalize_os(raw: &RawOs) -> OsInfo {
    let build = raw
        .current_build
        .clone()
        .or_else(|| raw.build.map(|b| b.to_string()));
    let uptime_ms = raw.uptime_ms;
    let boot_time = uptime_ms.map(|ms| unix_now() - (ms / 1000) as i64);

    let build_num = raw.build.or_else(|| {
        raw.current_build
            .as_deref()
            .and_then(|s| s.parse::<u32>().ok())
    });
    let family = match build_num {
        Some(n) if n >= 22000 => Field::derived("Windows 11".to_string()),
        Some(_) => Field::derived("Windows 10".to_string()),
        None => Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
    };

    OsInfo {
        product_name: text_field(
            raw.product_name.clone(),
            UnavailableReason::OsApiDoesNotExpose,
        ),
        display_version: text_field(
            raw.display_version.clone(),
            UnavailableReason::OsApiDoesNotExpose,
        ),
        build: text_field(build, UnavailableReason::OsApiDoesNotExpose),
        family,
        ubr: Field::from_option(raw.ubr, UnavailableReason::OsApiDoesNotExpose),
        architecture: Field::detected(map_os_arch(raw.architecture)),
        hostname: text_field(raw.hostname.clone(), UnavailableReason::OsApiDoesNotExpose),
        install_date_unix: Field::from_option(
            raw.install_date_unix,
            UnavailableReason::OsApiDoesNotExpose,
        ),
        uptime_ms: Field::from_option(uptime_ms, UnavailableReason::OsApiDoesNotExpose),
        boot_time_unix: match boot_time {
            Some(ts) => Field::derived(ts),
            None => Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
        },
    }
}

fn map_os_arch(code: Option<u16>) -> OsArchitecture {
    match code {
        Some(0) => OsArchitecture::X86,
        Some(9) => OsArchitecture::X64,
        Some(5) => OsArchitecture::Arm,
        Some(12) => OsArchitecture::Arm64,
        _ => OsArchitecture::Unknown,
    }
}

fn normalize_cpu(raw: &RawCpu, smbios: &RawSmbios) -> CpuInfo {
    let smbios_cpu = smbios.structures.iter().find(|s| s.ty == 4);
    let smbios_speed_mhz = smbios_cpu.and_then(|s| {
        s.word(0x16)
            .filter(|v| *v != 0)
            .or_else(|| s.word(0x14).filter(|v| *v != 0))
    });
    let base_hz = raw
        .cpuid_base_mhz
        .map(|mhz| mhz as u64 * 1_000_000)
        .or_else(|| smbios_speed_mhz.map(|mhz| mhz as u64 * 1_000_000));

    let caches = aggregate_caches(&raw.caches);
    let (perf, eff) = if raw.hybrid {
        (
            Field::from_option(raw.performance_cores, UnavailableReason::OsApiDoesNotExpose),
            Field::from_option(raw.efficiency_cores, UnavailableReason::OsApiDoesNotExpose),
        )
    } else {
        (
            Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
            Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        )
    };

    CpuInfo {
        name: text_field(raw.brand.clone(), UnavailableReason::OsApiDoesNotExpose),
        manufacturer: text_field(
            raw.vendor.clone().map(map_cpu_vendor),
            UnavailableReason::OsApiDoesNotExpose,
        ),
        architecture: Field::detected(map_cpu_arch(raw.architecture)),
        physical_cores: Field::from_option(
            raw.physical_cores,
            UnavailableReason::OsApiDoesNotExpose,
        ),
        logical_processors: Field::from_option(
            raw.logical_processors,
            UnavailableReason::OsApiDoesNotExpose,
        ),
        packages: Field::from_option(raw.packages, UnavailableReason::OsApiDoesNotExpose),
        performance_cores: perf,
        efficiency_cores: eff,
        base_clock_hz: Field::from_option(base_hz, UnavailableReason::OsApiDoesNotExpose),
        max_clock_hz: Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
        current_clock_hz: Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
        caches,
    }
}

fn map_cpu_vendor(vendor: String) -> String {
    match vendor.as_str() {
        "GenuineIntel" => "Intel".into(),
        "AuthenticAMD" => "AMD".into(),
        other => other.to_string(),
    }
}

fn map_cpu_arch(code: Option<u16>) -> CpuArchitecture {
    match code {
        Some(0) => CpuArchitecture::X86,
        Some(9) => CpuArchitecture::X64,
        Some(5) => CpuArchitecture::Arm,
        Some(12) => CpuArchitecture::Arm64,
        _ => CpuArchitecture::Unknown,
    }
}

fn aggregate_caches(raw: &[RawCache]) -> Vec<CpuCache> {
    let mut groups: Vec<(u8, u32, u32, u16, u8, u32)> = Vec::new();
    for cache in raw {
        if let Some(existing) = groups
            .iter_mut()
            .find(|g| g.0 == cache.level && g.1 == cache.kind && g.2 == cache.size_bytes)
        {
            existing.5 += 1;
        } else {
            groups.push((
                cache.level,
                cache.kind,
                cache.size_bytes,
                cache.line_size,
                cache.associativity,
                1,
            ));
        }
    }
    groups
        .into_iter()
        .map(|(level, kind, size, line, assoc, count)| CpuCache {
            level,
            kind: cache_kind(kind),
            size_bytes: Field::detected(size as u64),
            line_size_bytes: Field::detected(line as u32),
            associativity: Field::detected(assoc as u32),
            instance_count: Field::detected(count),
        })
        .collect()
}

fn cache_kind(kind: u32) -> String {
    match kind {
        0 => "unified".into(),
        1 => "instruction".into(),
        2 => "data".into(),
        3 => "trace".into(),
        other => format!("type_{other}"),
    }
}

fn normalize_gpu(raw: &RawGpu) -> GpuInfo {
    GpuInfo {
        name: text_field(
            Some(raw.name.clone()),
            UnavailableReason::OsApiDoesNotExpose,
        ),
        manufacturer: Field::detected(map_gpu_vendor(raw.vendor_id)),
        vendor_id: Field::detected(raw.vendor_id as u16),
        device_id: Field::detected(raw.device_id as u16),
        dedicated_vram_bytes: Field::detected(raw.dedicated_vram_bytes),
        shared_memory_bytes: Field::detected(raw.shared_memory_bytes),
        driver_version: text_field(
            raw.driver_version.clone(),
            UnavailableReason::OsApiDoesNotExpose,
        ),
        driver_date: text_field(
            raw.driver_date.clone(),
            UnavailableReason::OsApiDoesNotExpose,
        ),
        pci: Field::detected(PciLocation {
            vendor_id: raw.vendor_id as u16,
            device_id: raw.device_id as u16,
            subsystem_id: raw.subsystem_id,
            revision: raw.revision,
            bus: raw.bus,
            device: raw.device,
            function: raw.function,
        }),
        is_software_renderer: raw.software,
    }
}

fn map_gpu_vendor(id: u32) -> String {
    match id {
        0x10DE => "NVIDIA".into(),
        0x1002 | 0x1022 => "AMD".into(),
        0x8086 => "Intel".into(),
        0x1414 => "Microsoft".into(),
        0x5143 => "Qualcomm".into(),
        other => format!("PCI:{other:04X}"),
    }
}

fn normalize_memory(
    smbios: &RawSmbios,
    status: &ember_collect::raw::RawMemoryStatus,
) -> MemoryInfo {
    let mut modules = Vec::new();
    for structure in smbios.structures.iter().filter(|s| s.ty == 17) {
        if let Some(module) = normalize_module(structure) {
            modules.push(module);
        }
    }
    MemoryInfo {
        total_visible_bytes: Field::from_option(
            status.total_phys_bytes,
            UnavailableReason::OsApiDoesNotExpose,
        ),
        module_count: Field::detected(modules.len() as u32),
        modules,
    }
}

fn normalize_module(s: &RawSmbiosStructure) -> Option<MemoryModule> {
    let capacity = module_capacity_bytes(s)?;
    if capacity == 0 {
        return None;
    }
    let rated = speed_mt_s(s.word(0x15), s.dword(0x54));
    let configured = speed_mt_s(s.word(0x20), s.dword(0x58));
    let physical = configured.map(|mt| mt / 2);

    Some(MemoryModule {
        slot: text_field(s.string_at(0x10), UnavailableReason::HardwareDoesNotExpose),
        bank: text_field(s.string_at(0x11), UnavailableReason::HardwareDoesNotExpose),
        capacity_bytes: Field::detected(capacity),
        memory_type: Field::detected(map_memory_type(s.byte(0x12).unwrap_or(2))),
        form_factor: Field::detected(map_form_factor(s.byte(0x0E).unwrap_or(2))),
        rated_mt_s: Field::from_option(rated, UnavailableReason::HardwareDoesNotExpose),
        configured_mt_s: Field::from_option(configured, UnavailableReason::HardwareDoesNotExpose),
        physical_clock_mhz: match physical {
            Some(mhz) => Field::derived(mhz),
            None => Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        },
        manufacturer: text_field(s.string_at(0x17), UnavailableReason::HardwareDoesNotExpose),
        part_number: text_field(s.string_at(0x1A), UnavailableReason::HardwareDoesNotExpose),
        serial: text_field(s.string_at(0x18), UnavailableReason::HardwareDoesNotExpose),
    })
}

fn module_capacity_bytes(s: &RawSmbiosStructure) -> Option<u64> {
    let size = s.word(0x0C)?;
    if size == 0 {
        return Some(0);
    }
    if size == 0xFFFF {
        return None;
    }
    if size == 0x7FFF {
        let ext = s.dword(0x1C).unwrap_or(0) as u64;
        return Some(ext * 1024 * 1024);
    }
    if size & 0x8000 != 0 {
        Some(((size & 0x7FFF) as u64) * 1024)
    } else {
        Some((size as u64) * 1024 * 1024)
    }
}

fn speed_mt_s(word: Option<u16>, extended: Option<u32>) -> Option<u32> {
    match word {
        Some(0) | None => None,
        Some(0xFFFF) => extended.filter(|v| *v != 0),
        Some(v) => Some(v as u32),
    }
}

fn map_memory_type(code: u8) -> MemoryType {
    // DMTF DSP0134 7.18.2 Memory Device — Type. Do not infer from part number.
    match code {
        0x12 => MemoryType::Ddr,
        0x13 => MemoryType::Ddr2,
        0x14 => MemoryType::Ddr2FbDimm,
        0x18 => MemoryType::Ddr3,
        0x1A => MemoryType::Ddr4,
        0x1B => MemoryType::Lpddr,
        0x1C => MemoryType::Lpddr2,
        0x1D => MemoryType::Lpddr3,
        0x1E => MemoryType::Lpddr4,
        0x20 => MemoryType::Hbm,
        0x21 => MemoryType::Hbm2,
        0x22 => MemoryType::Ddr5,
        0x23 => MemoryType::Lpddr5,
        0x24 => MemoryType::Hbm3,
        0x01 | 0x03 | 0x0F | 0x19 => MemoryType::Other,
        0x02 => MemoryType::Unknown,
        _ => MemoryType::Unknown,
    }
}

fn map_form_factor(code: u8) -> MemoryFormFactor {
    match code {
        0x09 => MemoryFormFactor::Dimm,
        0x0D => MemoryFormFactor::Sodimm,
        0x0F => MemoryFormFactor::RowOfChips,
        0x01 => MemoryFormFactor::Other,
        _ => MemoryFormFactor::Unknown,
    }
}

fn normalize_motherboard(smbios: &RawSmbios) -> MotherboardInfo {
    let bios = smbios.structures.iter().find(|s| s.ty == 0);
    let system = smbios.structures.iter().find(|s| s.ty == 1);
    let board = smbios.structures.iter().find(|s| s.ty == 2);
    let reason = if smbios.error.is_some() {
        UnavailableReason::TemporaryReadFailure
    } else {
        UnavailableReason::HardwareDoesNotExpose
    };

    MotherboardInfo {
        manufacturer: text_field(board.and_then(|s| s.string_at(0x04)), reason),
        product: text_field(board.and_then(|s| s.string_at(0x05)), reason),
        version: text_field(board.and_then(|s| s.string_at(0x06)), reason),
        serial: text_field(board.and_then(|s| s.string_at(0x07)), reason),
        system_manufacturer: text_field(system.and_then(|s| s.string_at(0x04)), reason),
        system_product: text_field(system.and_then(|s| s.string_at(0x05)), reason),
        system_version: text_field(system.and_then(|s| s.string_at(0x06)), reason),
        system_serial: text_field(system.and_then(|s| s.string_at(0x07)), reason),
        system_family: text_field(system.and_then(|s| s.string_at(0x1A)), reason),
        system_sku: text_field(system.and_then(|s| s.string_at(0x19)), reason),
        bios_vendor: text_field(bios.and_then(|s| s.string_at(0x04)), reason),
        bios_version: text_field(bios.and_then(|s| s.string_at(0x05)), reason),
        bios_date: text_field(bios.and_then(|s| s.string_at(0x08)), reason),
    }
}

fn normalize_disk(raw: &RawDisk) -> PhysicalDisk {
    let identity_reason = if raw.open_error.is_some() && raw.product.is_none() {
        if raw
            .open_error
            .as_deref()
            .map(is_access_denied)
            .unwrap_or(false)
        {
            UnavailableReason::PermissionDenied
        } else {
            UnavailableReason::TemporaryReadFailure
        }
    } else {
        UnavailableReason::HardwareDoesNotExpose
    };
    let model = join_model(&raw.vendor, &raw.product);
    PhysicalDisk {
        index: Field::detected(raw.index),
        path: Field::detected(raw.path.clone()),
        model: text_field(model, identity_reason),
        serial: text_field(raw.serial.clone(), identity_reason),
        firmware: text_field(raw.revision.clone(), identity_reason),
        capacity_bytes: match raw.capacity_bytes {
            Some(v) => Field::detected(v),
            None if raw
                .capacity_error
                .as_deref()
                .map(is_access_denied)
                .unwrap_or(false) =>
            {
                Field::unavailable(UnavailableReason::PermissionDenied)
            }
            None => Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
        },
        bus: Field::from_option(raw.bus_type.map(map_bus), identity_reason),
        media: map_media(raw),
        removable: Field::from_option(raw.removable, identity_reason),
        open_access: text_field(
            raw.open_access.clone(),
            UnavailableReason::TemporaryReadFailure,
        ),
    }
}

fn join_model(vendor: &Option<String>, product: &Option<String>) -> Option<String> {
    match (
        sanitize_text(vendor.as_deref().unwrap_or("")),
        sanitize_text(product.as_deref().unwrap_or("")),
    ) {
        (Some(v), Some(p)) if !p.to_ascii_lowercase().contains(&v.to_ascii_lowercase()) => {
            Some(format!("{v} {p}"))
        }
        (_, Some(p)) => Some(p),
        (Some(v), None) => Some(v),
        _ => None,
    }
}

fn map_bus(code: u32) -> StorageBus {
    match code {
        1 => StorageBus::Scsi,
        3 => StorageBus::Ata,
        7 => StorageBus::Usb,
        8 => StorageBus::Raid,
        9 => StorageBus::ScsiIscsi,
        10 => StorageBus::Sas,
        11 => StorageBus::Sata,
        14 => StorageBus::Virtual,
        15 => StorageBus::FileBackedVirtual,
        16 => StorageBus::Spaces,
        17 => StorageBus::Nvme,
        _ => StorageBus::Unknown,
    }
}

fn map_media(raw: &RawDisk) -> Field<StorageMedia> {
    if raw.bus_type == Some(17) {
        return Field::detected(StorageMedia::Ssd);
    }
    match (raw.incurs_seek_penalty, raw.trim_enabled) {
        (Some(true), _) => Field::detected(StorageMedia::Hdd),
        (Some(false), Some(true)) => Field::detected(StorageMedia::Ssd),
        (Some(false), _) => Field::detected(StorageMedia::Ssd),
        _ => Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
    }
}

fn normalize_volume(raw: &RawVolume) -> StorageVolume {
    let used = match (raw.total_bytes, raw.free_bytes) {
        (Some(total), Some(free)) if total >= free => Some(total - free),
        _ => None,
    };
    StorageVolume {
        guid_path: Field::detected(raw.guid_path.clone()),
        drive_letters: if raw.drive_letters.is_empty() {
            Field::unavailable(UnavailableReason::HardwareDoesNotExpose)
        } else {
            Field::detected(raw.drive_letters.clone())
        },
        label: text_field(raw.label.clone(), UnavailableReason::HardwareDoesNotExpose),
        file_system: text_field(
            raw.file_system.clone(),
            UnavailableReason::OsApiDoesNotExpose,
        ),
        total_bytes: Field::from_option(raw.total_bytes, UnavailableReason::OsApiDoesNotExpose),
        free_bytes: Field::from_option(raw.free_bytes, UnavailableReason::OsApiDoesNotExpose),
        used_bytes: Field::from_option(used, UnavailableReason::OsApiDoesNotExpose),
        disk_numbers: if raw.disk_numbers.is_empty() {
            let reason = if raw
                .extents_error
                .as_deref()
                .map(is_access_denied)
                .unwrap_or(false)
            {
                UnavailableReason::PermissionDenied
            } else {
                UnavailableReason::OsApiDoesNotExpose
            };
            Field::unavailable(reason)
        } else {
            Field::detected(raw.disk_numbers.clone())
        },
    }
}

fn text_field(value: Option<String>, reason: UnavailableReason) -> Field<String> {
    Field::from_nonempty(value.and_then(|s| sanitize_text(&s)), reason)
}

fn is_access_denied(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("access is denied") || lower.contains("5)") || lower.contains("0x80070005")
}

fn normalize_thermal(raw: &RawSnapshot) -> ThermalInfo {
    let mut sensors = Vec::new();
    sensors.push(cpu_sensor(&raw.cpu));
    for gpu in raw.gpus.iter().filter(|gpu| !gpu.software) {
        sensors.push(gpu_sensor(gpu, &raw.thermal));
    }
    if raw.gpus.iter().all(|gpu| gpu.software) && !raw.thermal.gpus.is_empty() {
        for gpu in &raw.thermal.gpus {
            sensors.push(nvml_only_sensor(gpu));
        }
    }
    for disk in &raw.disks {
        sensors.push(disk_sensor(disk));
    }
    for zone in &raw.thermal.zones {
        sensors.push(zone_sensor(zone));
    }
    ThermalInfo { sensors }
}

fn cpu_sensor(cpu: &RawCpu) -> ThermalSensor {
    ThermalSensor {
        kind: ThermalKind::Cpu,
        name: text_field(cpu.brand.clone(), UnavailableReason::OsApiDoesNotExpose),
        celsius: Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
        warning_celsius: Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
        critical_celsius: Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
        source: Field::unavailable(UnavailableReason::OsApiDoesNotExpose),
    }
}

fn gpu_sensor(gpu: &RawGpu, thermal: &RawThermal) -> ThermalSensor {
    let name = text_field(Some(gpu.name.clone()), UnavailableReason::OsApiDoesNotExpose);
    if let Some(hit) = match_gpu_temp(gpu, &thermal.gpus) {
        return ThermalSensor {
            kind: ThermalKind::Gpu,
            name,
            celsius: Field::from_option(hit.celsius, UnavailableReason::DriverLimitation),
            warning_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
            critical_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
            source: gpu_temp_source(hit, thermal),
        };
    }
    let reason = if thermal.nvml_error.is_some() || thermal.gpus.is_empty() {
        UnavailableReason::DriverLimitation
    } else {
        UnavailableReason::OsApiDoesNotExpose
    };
    ThermalSensor {
        kind: ThermalKind::Gpu,
        name,
        celsius: Field::unavailable(reason),
        warning_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        critical_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        source: Field::unavailable(reason),
    }
}

fn nvml_only_sensor(gpu: &RawGpuTemp) -> ThermalSensor {
    ThermalSensor {
        kind: ThermalKind::Gpu,
        name: text_field(gpu.name.clone(), UnavailableReason::DriverLimitation),
        celsius: Field::from_option(gpu.celsius, UnavailableReason::DriverLimitation),
        warning_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        critical_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        source: if gpu.celsius.is_some() {
            Field::detected("nvidia_nvml".into())
        } else {
            Field::unavailable(UnavailableReason::DriverLimitation)
        },
    }
}

fn gpu_temp_source(hit: &RawGpuTemp, thermal: &RawThermal) -> Field<String> {
    if hit.celsius.is_some() {
        Field::detected("nvidia_nvml".into())
    } else if thermal.nvml_error.is_some() {
        Field::unavailable(UnavailableReason::DriverLimitation)
    } else {
        Field::unavailable(UnavailableReason::DriverLimitation)
    }
}

fn match_gpu_temp<'a>(gpu: &RawGpu, temps: &'a [RawGpuTemp]) -> Option<&'a RawGpuTemp> {
    temps.iter().find(|temp| {
        let vendor_ok = temp.vendor_id.map(|id| id == gpu.vendor_id).unwrap_or(false);
        let device_ok = temp.device_id.map(|id| id == gpu.device_id).unwrap_or(false);
        if vendor_ok && device_ok {
            return temp.bus.is_none() || gpu.bus.is_none() || temp.bus == gpu.bus;
        }
        match (&temp.name, &gpu.name) {
            (Some(left), right) => names_match(left, right),
            _ => false,
        }
    })
}

fn names_match(left: &str, right: &str) -> bool {
    let a = left.to_ascii_lowercase();
    let b = right.to_ascii_lowercase();
    a.contains(&b) || b.contains(&a)
}

fn disk_sensor(disk: &RawDisk) -> ThermalSensor {
    let name = text_field(
        join_model(&disk.vendor, &disk.product).or_else(|| Some(format!("磁盘 {}", disk.index + 1))),
        UnavailableReason::HardwareDoesNotExpose,
    );
    let reason = disk
        .temperature_error
        .as_deref()
        .map(|err| {
            if is_access_denied(err) {
                UnavailableReason::PermissionDenied
            } else {
                UnavailableReason::OsApiDoesNotExpose
            }
        })
        .unwrap_or(UnavailableReason::OsApiDoesNotExpose);
    ThermalSensor {
        kind: ThermalKind::Disk,
        name,
        celsius: Field::from_option(disk.temperature_celsius, reason),
        warning_celsius: Field::from_option(disk.temperature_warning_celsius, reason),
        critical_celsius: Field::from_option(disk.temperature_critical_celsius, reason),
        source: if disk.temperature_celsius.is_some() {
            Field::detected("storage_temperature".into())
        } else {
            Field::unavailable(reason)
        },
    }
}

fn zone_sensor(zone: &RawZoneTemp) -> ThermalSensor {
    ThermalSensor {
        kind: ThermalKind::Zone,
        name: text_field(zone.name.clone(), UnavailableReason::OsApiDoesNotExpose),
        celsius: Field::from_option(zone.celsius, UnavailableReason::OsApiDoesNotExpose),
        warning_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        critical_celsius: Field::unavailable(UnavailableReason::HardwareDoesNotExpose),
        source: if zone.celsius.is_some() {
            Field::detected("acpi_thermal_zone".into())
        } else {
            Field::unavailable(UnavailableReason::OsApiDoesNotExpose)
        },
    }
}
