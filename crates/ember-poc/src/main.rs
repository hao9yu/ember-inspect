use ember_collect::raw::RawSnapshot;
use ember_model::*;

fn main() {
    let json = std::env::args().any(|a| a == "--json");
    let raw = ember_collect::collect_all();
    let snapshot = ember_normalize::normalize(&raw);
    if json {
        match serde_json::to_string_pretty(&snapshot) {
            Ok(text) => println!("{text}"),
            Err(err) => eprintln!("json error: {err}"),
        }
        return;
    }
    print_report(&snapshot, &raw);
}

fn print_report(snapshot: &Snapshot, raw: &RawSnapshot) {
    println!("Ember Inspect  Phase 1 PoC");
    println!(
        "elevated={}  collected_at={}",
        snapshot.meta.elevated, snapshot.meta.collected_at_unix
    );
    println!();
    print_os(&snapshot.os);
    print_cpu(&snapshot.cpu);
    print_gpus(&snapshot.gpus);
    print_memory(&snapshot.memory, &raw);
    print_storage(&snapshot.storage, raw);
    print_motherboard(&snapshot.motherboard);
    print_thermal(&snapshot.thermal);
}

fn print_os(os: &OsInfo) {
    println!("== OS ==");
    field("product_name", &os.product_name, |v| v.clone());
    field("family", &os.family, |v| v.clone());
    field("display_version", &os.display_version, |v| v.clone());
    field("build", &os.build, |v| v.clone());
    field("ubr", &os.ubr, ToString::to_string);
    field("architecture", &os.architecture, |v| format!("{v:?}"));
    field("hostname", &os.hostname, |v| v.clone());
    field(
        "install_date_unix",
        &os.install_date_unix,
        ToString::to_string,
    );
    field("uptime_ms", &os.uptime_ms, ToString::to_string);
    field("boot_time_unix", &os.boot_time_unix, ToString::to_string);
    println!();
}

fn print_cpu(cpu: &CpuInfo) {
    println!("== CPU ==");
    field("name", &cpu.name, |v| v.clone());
    field("manufacturer", &cpu.manufacturer, |v| v.clone());
    field("architecture", &cpu.architecture, |v| format!("{v:?}"));
    field("physical_cores", &cpu.physical_cores, ToString::to_string);
    field(
        "logical_processors",
        &cpu.logical_processors,
        ToString::to_string,
    );
    field("packages", &cpu.packages, ToString::to_string);
    field(
        "performance_cores",
        &cpu.performance_cores,
        ToString::to_string,
    );
    field(
        "efficiency_cores",
        &cpu.efficiency_cores,
        ToString::to_string,
    );
    field("base_clock_hz", &cpu.base_clock_hz, format_hz);
    field("max_clock_hz", &cpu.max_clock_hz, format_hz);
    field("current_clock_hz", &cpu.current_clock_hz, format_hz);
    for cache in &cpu.caches {
        println!(
            "  cache L{} {:<12} {} x{}",
            cache.level,
            cache.kind,
            fmt_field(&cache.size_bytes, format_bytes),
            cache
                .instance_count
                .value
                .map(|n| n.to_string())
                .unwrap_or_else(|| "unavailable".into())
        );
    }
    println!();
}

fn print_gpus(gpus: &[GpuInfo]) {
    println!("== GPU ==");
    if gpus.is_empty() {
        println!("  (none detected)");
        println!();
        return;
    }
    for (i, gpu) in gpus.iter().enumerate() {
        println!(
            "  adapter {i}{}",
            if gpu.is_software_renderer {
                " [software]"
            } else {
                ""
            }
        );
        field("    name", &gpu.name, |v| v.clone());
        field("    manufacturer", &gpu.manufacturer, |v| v.clone());
        field("    vendor_id", &gpu.vendor_id, |v| format!("0x{v:04X}"));
        field("    device_id", &gpu.device_id, |v| format!("0x{v:04X}"));
        field(
            "    dedicated_vram_bytes",
            &gpu.dedicated_vram_bytes,
            format_bytes,
        );
        field(
            "    shared_memory_bytes",
            &gpu.shared_memory_bytes,
            format_bytes,
        );
        field("    driver_version", &gpu.driver_version, |v| v.clone());
        field("    driver_date", &gpu.driver_date, |v| v.clone());
        field("    pci", &gpu.pci, |v| {
            format!(
                "VEN_{:04X}&DEV_{:04X} bus={:?} dev={:?} fn={:?}",
                v.vendor_id, v.device_id, v.bus, v.device, v.function
            )
        });
    }
    println!();
}

fn print_memory(memory: &MemoryInfo, raw: &RawSnapshot) {
    println!("== Memory ==");
    field(
        "total_visible_bytes",
        &memory.total_visible_bytes,
        format_bytes,
    );
    field("module_count", &memory.module_count, ToString::to_string);
    for (i, module) in memory.modules.iter().enumerate() {
        println!("  module {i}");
        field("    slot", &module.slot, |v| v.clone());
        field("    bank", &module.bank, |v| v.clone());
        field("    capacity_bytes", &module.capacity_bytes, format_bytes);
        field("    memory_type", &module.memory_type, |v| format!("{v:?}"));
        field("    form_factor", &module.form_factor, |v| format!("{v:?}"));
        field("    rated_mt_s", &module.rated_mt_s, |v| {
            format!("{v} MT/s")
        });
        field("    configured_mt_s", &module.configured_mt_s, |v| {
            format!("{v} MT/s")
        });
        field("    physical_clock_mhz", &module.physical_clock_mhz, |v| {
            format!("{v} MHz")
        });
        field("    manufacturer", &module.manufacturer, |v| v.clone());
        field("    part_number", &module.part_number, |v| v.clone());
        field("    serial", &module.serial, |v| v.clone());
    }
    for structure in raw.smbios.structures.iter().filter(|s| s.ty == 17) {
        if structure.word(0x0C).unwrap_or(0) == 0 {
            continue;
        }
        println!(
            "  raw.smbios type17 handle={} length={} memory_type=0x{:02X} tech={:?}",
            structure.handle,
            structure.formatted.len(),
            structure.byte(0x12).unwrap_or(0),
            structure.byte(0x28)
        );
    }
    println!();
}

fn print_storage(storage: &StorageInfo, raw: &RawSnapshot) {
    println!("== Storage ==");
    for (disk, raw_disk) in storage.disks.iter().zip(raw.disks.iter()) {
        println!("  {}", fmt_field(&disk.path, |v| v.clone()));
        field("    open_access", &disk.open_access, |v| v.clone());
        field("    model", &disk.model, |v| v.clone());
        field("    serial", &disk.serial, |v| v.clone());
        field("    firmware", &disk.firmware, |v| v.clone());
        field("    capacity_bytes", &disk.capacity_bytes, format_bytes);
        field("    bus", &disk.bus, |v| format!("{v:?}"));
        field("    media", &disk.media, |v| format!("{v:?}"));
        if let Some(err) = &raw_disk.open_error {
            println!("    raw.open_error: {err}");
        }
        if let Some(err) = &raw_disk.capacity_error {
            println!("    raw.capacity_error: {err}");
        }
        match raw_disk.predict_failure {
            Some(v) => println!("    raw.predict_failure: {v} (not in 1.0 model)"),
            None => {
                if let Some(err) = &raw_disk.predict_failure_error {
                    println!("    raw.predict_failure: unavailable ({err})");
                }
            }
        }
    }
    println!("  volumes:");
    for volume in &storage.volumes {
        field("    letters", &volume.drive_letters, |v| v.join(" "));
        field("      total_bytes", &volume.total_bytes, format_bytes);
        field("      free_bytes", &volume.free_bytes, format_bytes);
        field("      used_bytes", &volume.used_bytes, format_bytes);
        field("      file_system", &volume.file_system, |v| v.clone());
        field("      disk_numbers", &volume.disk_numbers, |v| {
            format!("{v:?}")
        });
    }
    println!();
}

fn print_motherboard(mb: &MotherboardInfo) {
    println!("== Motherboard ==");
    field("manufacturer", &mb.manufacturer, |v| v.clone());
    field("product", &mb.product, |v| v.clone());
    field("version", &mb.version, |v| v.clone());
    field("serial", &mb.serial, |v| v.clone());
    field("system_manufacturer", &mb.system_manufacturer, |v| {
        v.clone()
    });
    field("system_product", &mb.system_product, |v| v.clone());
    field("system_version", &mb.system_version, |v| v.clone());
    field("system_serial", &mb.system_serial, |v| v.clone());
    field("system_family", &mb.system_family, |v| v.clone());
    field("system_sku", &mb.system_sku, |v| v.clone());
    field("bios_vendor", &mb.bios_vendor, |v| v.clone());
    field("bios_version", &mb.bios_version, |v| v.clone());
    field("bios_date", &mb.bios_date, |v| v.clone());
}

fn print_thermal(thermal: &ThermalInfo) {
    println!("== Thermal ==");
    if thermal.sensors.is_empty() {
        println!("  (no sensors)");
        println!();
        return;
    }
    for sensor in &thermal.sensors {
        println!("  {:?}", sensor.kind);
        field("    name", &sensor.name, |v| v.clone());
        field("    celsius", &sensor.celsius, |v| format!("{v} C"));
        field("    warning_celsius", &sensor.warning_celsius, |v| {
            format!("{v} C")
        });
        field("    critical_celsius", &sensor.critical_celsius, |v| {
            format!("{v} C")
        });
        field("    source", &sensor.source, |v| v.clone());
    }
    println!();
}

fn field<T, F>(name: &str, value: &Field<T>, fmt: F)
where
    F: Fn(&T) -> String,
{
    println!("  {name}: {}", fmt_field(value, fmt));
}

fn fmt_field<T, F>(value: &Field<T>, fmt: F) -> String
where
    F: Fn(&T) -> String,
{
    match value.status {
        FieldStatus::Detected => match &value.value {
            Some(v) => format!("detected {}", fmt(v)),
            None => "detected <missing value>".into(),
        },
        FieldStatus::Derived => match &value.value {
            Some(v) => format!("derived {}", fmt(v)),
            None => "derived <missing value>".into(),
        },
        FieldStatus::Estimated => match &value.value {
            Some(v) => format!("estimated {}", fmt(v)),
            None => "estimated <missing value>".into(),
        },
        FieldStatus::Unavailable => {
            let reason = value
                .reason
                .map(|r| format!("{r:?}"))
                .unwrap_or_else(|| "unknown".into());
            format!("unavailable ({reason})")
        }
    }
}

fn format_bytes(bytes: &u64) -> String {
    *bytes as f64;
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = *bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.2} {} ({bytes} bytes)", UNITS[unit])
}

fn format_hz(hz: &u64) -> String {
    if *hz >= 1_000_000_000 {
        format!("{:.2} GHz ({hz} Hz)", *hz as f64 / 1_000_000_000.0)
    } else if *hz >= 1_000_000 {
        format!("{:.2} MHz ({hz} Hz)", *hz as f64 / 1_000_000.0)
    } else {
        format!("{hz} Hz")
    }
}
