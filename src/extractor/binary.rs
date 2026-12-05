//! Executable extractors: ELF, PE/COFF, Mach-O
//!
//! Real implementations using `object` crate, read-only inspection:
//! arch, sections, imports, symbols. Inspected binaries are never executed.
#![allow(clippy::field_reassign_with_default)]

use crate::extractor::MetadataExtractor;
use crate::model::{
    Diagnostic, DiagnosticLevel, ExtractionOutcome, ExtractionStatus, FileInput, FormatFamily,
    FormatInfo, MetadataCategory, MetadataDocument, MetadataField, MetadataSource, MetadataValue,
    CONF_HIGH, CONF_MED,
};
use anyhow::Result;
use hex;
use object::endian::LittleEndian as LE;
use object::read::elf::{ElfFile32, ElfFile64};
use object::read::macho::{MachHeader, MachOFile32, MachOFile64};
use object::read::pe::{PeFile32, PeFile64};
use object::{Architecture, Object, ObjectSection, ObjectSymbol};

fn architecture_name(arch: Architecture) -> &'static str {
    match arch {
        Architecture::I386 => "i386",
        Architecture::X86_64 => "x86_64",
        Architecture::Arm => "arm",
        Architecture::Aarch64 => "aarch64",
        Architecture::Mips => "mips",
        Architecture::Mips64 => "mips64",
        Architecture::PowerPc => "powerpc",
        Architecture::PowerPc64 => "powerpc64",
        Architecture::Riscv32 => "riscv32",
        Architecture::Riscv64 => "riscv64",
        Architecture::S390x => "s390x",
        Architecture::Wasm32 => "wasm32",
        Architecture::Wasm64 => "wasm64",
        Architecture::LoongArch64 => "loongarch64",
        Architecture::Hexagon => "hexagon",
        Architecture::Sparc => "sparc",
        Architecture::Sparc64 => "sparc64",
        Architecture::Bpf => "bpf",
        Architecture::Csky => "csky",
        Architecture::E2K32 => "e2k32",
        Architecture::E2K64 => "e2k64",
        Architecture::M68k => "m68k",
        Architecture::Msp430 => "msp430",
        Architecture::Avr => "avr",
        Architecture::Sharc => "sharc",
        Architecture::Xtensa => "xtensa",
        _ => "unknown",
    }
}

fn read_elf(data: &[u8]) -> Result<MetadataDocument> {
    let mut doc = MetadataDocument::default();
    doc.format = Some(FormatInfo {
        name: "ELF".to_string(),
        family: FormatFamily::Executable,
        confidence: CONF_HIGH,
        signature_match: Some(hex::encode(&data[..4.min(data.len())])),
        extension_mismatch: None,
    });

    if data.len() < 16 {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            source: "binary:elf".to_string(),
            message: "Truncated ELF header".to_string(),
        });
        return Ok(doc);
    }

    // Determine class and endianness from ident bytes
    let class = data.get(4).copied().unwrap_or(0);
    let data_encoding = data.get(5).copied().unwrap_or(0);
    let is_64 = class == 2;
    let is_le = data_encoding == 1;

    let class_str = if is_64 { "ELF64" } else { "ELF32" };
    let endian_str = if is_le { "little-endian" } else { "big-endian" };

    let arch_str: &str;
    let entry_point: u64;
    let mut section_names = Vec::new();
    let mut interp: Option<String> = None;
    let mut note_names = Vec::new();
    let mut dyn_sym_count = 0usize;
    let mut dyn_sym_names = Vec::new();

    if is_64 {
        if let Ok(file) = ElfFile64::<LE>::parse(data) {
            arch_str = architecture_name(file.architecture());
            entry_point = file.entry();

            doc.fields.push(MetadataField::new(
                "elf:entry_point",
                "Entry Point",
                MetadataValue::Integer(entry_point as i64),
                MetadataCategory::Executable,
                MetadataSource::Elf,
                CONF_HIGH,
            ));

            for sec in file.sections() {
                if let Ok(name) = sec.name() {
                    if section_names.len() < 20 {
                        section_names.push(name.to_string());
                    }
                    if name == ".interp" {
                        if let Ok(data) = sec.data() {
                            interp = std::str::from_utf8(data)
                                .ok()
                                .map(|s| s.trim_end_matches('\0').to_string());
                        }
                    }
                    if name.starts_with(".note") {
                        note_names.push(name.to_string());
                    }
                }
            }

            for sym in file.dynamic_symbols() {
                dyn_sym_count += 1;
                if dyn_sym_names.len() < 50 {
                    if let Ok(name) = sym.name() {
                        if !name.is_empty() {
                            dyn_sym_names.push(name.to_string());
                        }
                    }
                }
            }
        } else {
            doc.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Error,
                source: "binary:elf".to_string(),
                message: "Failed to parse ELF64 file".to_string(),
            });
            return Ok(doc);
        }
    } else if let Ok(file) = ElfFile32::<LE>::parse(data) {
        arch_str = architecture_name(file.architecture());
        entry_point = file.entry();

        doc.fields.push(MetadataField::new(
            "elf:entry_point",
            "Entry Point",
            MetadataValue::Integer(entry_point as i64),
            MetadataCategory::Executable,
            MetadataSource::Elf,
            CONF_HIGH,
        ));

        for sec in file.sections() {
            if let Ok(name) = sec.name() {
                if section_names.len() < 20 {
                    section_names.push(name.to_string());
                }
                if name == ".interp" {
                    if let Ok(data) = sec.data() {
                        interp = std::str::from_utf8(data)
                            .ok()
                            .map(|s| s.trim_end_matches('\0').to_string());
                    }
                }
                if name.starts_with(".note") {
                    note_names.push(name.to_string());
                }
            }
        }

        for sym in file.dynamic_symbols() {
            dyn_sym_count += 1;
            if dyn_sym_names.len() < 50 {
                if let Ok(name) = sym.name() {
                    if !name.is_empty() {
                        dyn_sym_names.push(name.to_string());
                    }
                }
            }
        }
    } else {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            source: "binary:elf".to_string(),
            message: "Failed to parse ELF32 file".to_string(),
        });
        return Ok(doc);
    }

    doc.fields.push(MetadataField::new(
        "elf:class",
        "ELF Class",
        MetadataValue::Text(class_str.to_string()),
        MetadataCategory::Executable,
        MetadataSource::Elf,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "elf:machine",
        "Machine Type",
        MetadataValue::Text(arch_str.to_string()),
        MetadataCategory::Executable,
        MetadataSource::Elf,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "elf:endianness",
        "Endianness",
        MetadataValue::Text(endian_str.to_string()),
        MetadataCategory::Executable,
        MetadataSource::Elf,
        CONF_HIGH,
    ));

    if !section_names.is_empty() {
        doc.fields.push(MetadataField::new(
            "elf:sections",
            "Section Names (first 20)",
            MetadataValue::Array(section_names.into_iter().map(MetadataValue::Text).collect()),
            MetadataCategory::Executable,
            MetadataSource::Elf,
            CONF_HIGH,
        ));
    }
    if let Some(i) = interp {
        doc.fields.push(MetadataField::new(
            "elf:interpreter",
            "Program Interpreter",
            MetadataValue::Text(i),
            MetadataCategory::Executable,
            MetadataSource::Elf,
            CONF_HIGH,
        ));
    }
    if !note_names.is_empty() {
        doc.fields.push(MetadataField::new(
            "elf:notes",
            "Note Section Names",
            MetadataValue::Array(note_names.into_iter().map(MetadataValue::Text).collect()),
            MetadataCategory::Executable,
            MetadataSource::Elf,
            CONF_MED,
        ));
    }
    if dyn_sym_count > 0 {
        doc.fields.push(MetadataField::new(
            "elf:dynamic_symbols_count",
            "Dynamic Symbols Count",
            MetadataValue::Integer(dyn_sym_count as i64),
            MetadataCategory::Executable,
            MetadataSource::Elf,
            CONF_HIGH,
        ));
        if !dyn_sym_names.is_empty() {
            doc.fields.push(MetadataField::new(
                "elf:dynamic_symbols",
                "Dynamic Symbol Names (first 50)",
                MetadataValue::Array(dyn_sym_names.into_iter().map(MetadataValue::Text).collect()),
                MetadataCategory::Executable,
                MetadataSource::Elf,
                CONF_MED,
            ));
        }
    }

    Ok(doc)
}

fn read_pe(data: &[u8]) -> Result<MetadataDocument> {
    let mut doc = MetadataDocument::default();
    doc.format = Some(FormatInfo {
        name: "PE/COFF".to_string(),
        family: FormatFamily::Executable,
        confidence: CONF_HIGH,
        signature_match: Some(hex::encode(&data[..2.min(data.len())])),
        extension_mismatch: None,
    });

    if data.len() < 0x40 {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            source: "binary:pe".to_string(),
            message: "Truncated PE header".to_string(),
        });
        return Ok(doc);
    }

    // Check PE signature offset at 0x3C
    let pe_offset = if data.len() >= 0x40 {
        u32::from_le_bytes([
            *data.get(0x3C).unwrap_or(&0),
            *data.get(0x3D).unwrap_or(&0),
            *data.get(0x3E).unwrap_or(&0),
            *data.get(0x3F).unwrap_or(&0),
        ]) as usize
    } else {
        0
    };

    if pe_offset + 4 > data.len() || &data[pe_offset..pe_offset + 4] != b"PE\0\0" {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            source: "binary:pe".to_string(),
            message: "Invalid or missing PE signature".to_string(),
        });
        return Ok(doc);
    }

    // Try parsing as PE32+ then PE32
    let mut imports: Vec<(String, usize)> = Vec::new();
    let mut has_cert = false;

    let subsystem: u16;
    let timestamp: u32;

    if let Ok(file) = PeFile64::parse(data) {
        let nt = file.nt_headers();
        subsystem = nt.optional_header.subsystem.get(LE);
        timestamp = nt.file_header.time_date_stamp.get(LE);

        doc.fields.push(MetadataField::new(
            "pe:entry_point",
            "Entry Point",
            MetadataValue::Integer(file.entry() as i64),
            MetadataCategory::Executable,
            MetadataSource::Pe,
            CONF_HIGH,
        ));

        if let Ok(Some(import_table)) = file.import_table() {
            // Proper import iteration
            let mut count = 0;
            if let Ok(descriptors) = import_table.descriptors() {
                for desc in descriptors {
                    if imports.len() >= 20 {
                        break;
                    }
                    if let Ok(desc) = desc {
                        if let Ok(name_bytes) = import_table.name(desc.name.get(LE)) {
                            if let Ok(name) = std::str::from_utf8(name_bytes) {
                                // Count thunks for this import
                                let thunk_rva = desc.original_first_thunk.get(LE);
                                if let Ok(mut thunks) = import_table.thunks(thunk_rva) {
                                    count = 0;
                                    while thunks.next::<object::pe::ImageNtHeaders64>().is_ok() {
                                        count += 1;
                                    }
                                }
                                imports.push((name.to_string(), count));
                            }
                        }
                    }
                }
            }
        }
        // Check for certificate (Authenticode) in data directory 4 (security)
        if let Some(sec_dir) = file.data_directory(4) {
            if sec_dir.size.get(LE) > 0 {
                has_cert = true;
            }
        }
    } else if let Ok(file) = PeFile32::parse(data) {
        let nt = file.nt_headers();
        subsystem = nt.optional_header.subsystem.get(LE);
        timestamp = nt.file_header.time_date_stamp.get(LE);

        doc.fields.push(MetadataField::new(
            "pe:entry_point",
            "Entry Point",
            MetadataValue::Integer(file.entry() as i64),
            MetadataCategory::Executable,
            MetadataSource::Pe,
            CONF_HIGH,
        ));

        if let Ok(Some(import_table)) = file.import_table() {
            if let Ok(descriptors) = import_table.descriptors() {
                for desc in descriptors {
                    if imports.len() >= 20 {
                        break;
                    }
                    if let Ok(desc) = desc {
                        if let Ok(name_bytes) = import_table.name(desc.name.get(LE)) {
                            if let Ok(name) = std::str::from_utf8(name_bytes) {
                                let thunk_rva = desc.original_first_thunk.get(LE);
                                let mut count = 0;
                                if let Ok(mut thunks) = import_table.thunks(thunk_rva) {
                                    while thunks.next::<object::pe::ImageNtHeaders32>().is_ok() {
                                        count += 1;
                                    }
                                }
                                imports.push((name.to_string(), count));
                            }
                        }
                    }
                }
            }
        }
        if let Some(sec_dir) = file.data_directory(4) {
            if sec_dir.size.get(LE) > 0 {
                has_cert = true;
            }
        }
    } else {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            source: "binary:pe".to_string(),
            message: "Failed to parse PE file".to_string(),
        });
        return Ok(doc);
    }

    doc.fields.push(MetadataField::new(
        "pe:format",
        "PE Format",
        MetadataValue::Text("PE32+".to_string()),
        MetadataCategory::Executable,
        MetadataSource::Pe,
        CONF_HIGH,
    ));

    let subsystem_str = match subsystem {
        1 => "NATIVE",
        2 => "WINDOWS_GUI",
        3 => "WINDOWS_CUI",
        5 => "OS2_CUI",
        7 => "POSIX_CUI",
        9 => "WINDOWS_CE_GUI",
        10 => "EFI_APPLICATION",
        11 => "EFI_BOOT_SERVICE_DRIVER",
        12 => "EFI_RUNTIME_DRIVER",
        13 => "EFI_ROM",
        14 => "XBOX",
        16 => "WINDOWS_BOOT_APPLICATION",
        _ => "UNKNOWN",
    };
    doc.fields.push(MetadataField::new(
        "pe:subsystem",
        "Subsystem",
        MetadataValue::Text(subsystem_str.to_string()),
        MetadataCategory::Executable,
        MetadataSource::Pe,
        CONF_HIGH,
    ));

    doc.fields.push(MetadataField::new(
        "pe:timestamp",
        "Timestamp",
        MetadataValue::Integer(timestamp as i64),
        MetadataCategory::Timestamp,
        MetadataSource::Pe,
        CONF_HIGH,
    ));

    if !imports.is_empty() {
        let import_names: Vec<MetadataValue> = imports
            .iter()
            .map(|(name, count)| MetadataValue::Text(format!("{} ({})", name, count)))
            .collect();
        doc.fields.push(MetadataField::new(
            "pe:imports",
            "Import DLLs (first 20 with function counts)",
            MetadataValue::Array(import_names),
            MetadataCategory::Executable,
            MetadataSource::Pe,
            CONF_HIGH,
        ));
    }

    if has_cert {
        doc.fields.push(MetadataField::new(
            "pe:authenticode",
            "Authenticode Certificate",
            MetadataValue::Bool(true),
            MetadataCategory::Executable,
            MetadataSource::Pe,
            CONF_HIGH,
        ));
    }

    Ok(doc)
}

fn segment_name_from_bytes(name: &[u8; 16]) -> String {
    let len = name.iter().position(|&b| b == 0).unwrap_or(16);
    std::str::from_utf8(&name[..len]).unwrap_or("").to_string()
}

fn read_macho64<'data>(
    file: &object::read::macho::MachOFile64<'data>,
    data: &'data [u8],
) -> Result<MetadataDocument> {
    let mut doc = MetadataDocument::default();
    doc.format = Some(FormatInfo {
        name: "Mach-O".to_string(),
        family: FormatFamily::Executable,
        confidence: CONF_HIGH,
        signature_match: Some(hex::encode(&data[..4.min(data.len())])),
        extension_mismatch: None,
    });

    let endian = file.endian();
    let cpu_type = file.macho_header().cputype(endian);
    let cpu_subtype = file.macho_header().cpusubtype(endian);

    // CPU type name
    let cpu_name =
        match cpu_type & !object::macho::CPU_ARCH_ABI64 & !object::macho::CPU_ARCH_ABI64_32 {
            object::macho::CPU_TYPE_X86 => "i386",
            object::macho::CPU_TYPE_X86_64 => "x86_64",
            object::macho::CPU_TYPE_ARM => "arm",
            object::macho::CPU_TYPE_ARM64 => "arm64",
            object::macho::CPU_TYPE_ARM64_32 => "arm64_32",
            object::macho::CPU_TYPE_POWERPC => "ppc",
            object::macho::CPU_TYPE_POWERPC64 => "ppc64",
            _ => "unknown",
        };

    doc.fields.push(MetadataField::new(
        "macho:cpu_type",
        "CPU Type",
        MetadataValue::Text(cpu_name.to_string()),
        MetadataCategory::Executable,
        MetadataSource::Macho,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "macho:cpu_subtype",
        "CPU Subtype",
        MetadataValue::Integer(cpu_subtype as i64),
        MetadataCategory::Executable,
        MetadataSource::Macho,
        CONF_HIGH,
    ));

    let mut load_cmd_names = Vec::new();
    let mut segment_names = Vec::new();
    let mut libraries = Vec::new();

    if let Ok(iter) = file.macho_load_commands() {
        for cmd in iter.flatten() {
            if load_cmd_names.len() < 20 {
                let name = match cmd.cmd() {
                    object::macho::LC_SEGMENT_64 => "LC_SEGMENT_64",
                    object::macho::LC_SEGMENT => "LC_SEGMENT",
                    object::macho::LC_LOAD_DYLIB => "LC_LOAD_DYLIB",
                    object::macho::LC_ID_DYLIB => "LC_ID_DYLIB",
                    object::macho::LC_LOAD_WEAK_DYLIB => "LC_LOAD_WEAK_DYLIB",
                    object::macho::LC_REEXPORT_DYLIB => "LC_REEXPORT_DYLIB",
                    object::macho::LC_LOAD_UPWARD_DYLIB => "LC_LOAD_UPWARD_DYLIB",
                    object::macho::LC_DYLD_INFO => "LC_DYLD_INFO",
                    object::macho::LC_DYLD_INFO_ONLY => "LC_DYLD_INFO_ONLY",
                    object::macho::LC_SYMTAB => "LC_SYMTAB",
                    object::macho::LC_DYSYMTAB => "LC_DYSYMTAB",
                    object::macho::LC_UUID => "LC_UUID",
                    object::macho::LC_RPATH => "LC_RPATH",
                    object::macho::LC_CODE_SIGNATURE => "LC_CODE_SIGNATURE",
                    object::macho::LC_SEGMENT_SPLIT_INFO => "LC_SEGMENT_SPLIT_INFO",
                    object::macho::LC_LINKER_OPTION => "LC_LINKER_OPTION",
                    object::macho::LC_LINKER_OPTIMIZATION_HINT => "LC_LINKER_OPTIMIZATION_HINT",
                    object::macho::LC_VERSION_MIN_MACOSX => "LC_VERSION_MIN_MACOSX",
                    object::macho::LC_VERSION_MIN_IPHONEOS => "LC_VERSION_MIN_IPHONEOS",
                    object::macho::LC_FUNCTION_STARTS => "LC_FUNCTION_STARTS",
                    object::macho::LC_DYLD_ENVIRONMENT => "LC_DYLD_ENVIRONMENT",
                    object::macho::LC_MAIN => "LC_MAIN",
                    object::macho::LC_DATA_IN_CODE => "LC_DATA_IN_CODE",
                    object::macho::LC_SOURCE_VERSION => "LC_SOURCE_VERSION",
                    object::macho::LC_DYLIB_CODE_SIGN_DRS => "LC_DYLIB_CODE_SIGN_DRS",
                    object::macho::LC_ENCRYPTION_INFO_64 => "LC_ENCRYPTION_INFO_64",
                    object::macho::LC_ENCRYPTION_INFO => "LC_ENCRYPTION_INFO",
                    object::macho::LC_VERSION_MIN_TVOS => "LC_VERSION_MIN_TVOS",
                    object::macho::LC_VERSION_MIN_WATCHOS => "LC_VERSION_MIN_WATCHOS",
                    object::macho::LC_NOTE => "LC_NOTE",
                    object::macho::LC_BUILD_VERSION => "LC_BUILD_VERSION",
                    object::macho::LC_DYLD_EXPORTS_TRIE => "LC_DYLD_EXPORTS_TRIE",
                    object::macho::LC_DYLD_CHAINED_FIXUPS => "LC_DYLD_CHAINED_FIXUPS",
                    object::macho::LC_FILESET_ENTRY => "LC_FILESET_ENTRY",
                    _ => "UNKNOWN",
                };
                load_cmd_names.push(name.to_string());
            }

            if let Ok(Some((seg, _))) = cmd.segment_64() {
                if segment_names.len() < 20 {
                    segment_names.push(segment_name_from_bytes(&seg.segname));
                }
            }
            if let Ok(Some((seg, _))) = cmd.segment_32() {
                if segment_names.len() < 20 {
                    segment_names.push(segment_name_from_bytes(&seg.segname));
                }
            }

            if let Ok(Some(dylib)) = cmd.dylib() {
                if libraries.len() < 20 {
                    if let Ok(name_bytes) = cmd.string(endian, dylib.dylib.name) {
                        if let Ok(name) = std::str::from_utf8(name_bytes) {
                            libraries.push(name.trim_end_matches('\0').to_string());
                        }
                    }
                }
            }
        }
    }

    if !load_cmd_names.is_empty() {
        doc.fields.push(MetadataField::new(
            "macho:load_commands",
            "Load Command Kinds (first 20)",
            MetadataValue::Array(
                load_cmd_names
                    .into_iter()
                    .map(MetadataValue::Text)
                    .collect(),
            ),
            MetadataCategory::Executable,
            MetadataSource::Macho,
            CONF_HIGH,
        ));
    }

    if !segment_names.is_empty() {
        doc.fields.push(MetadataField::new(
            "macho:segments",
            "Segment Names",
            MetadataValue::Array(segment_names.into_iter().map(MetadataValue::Text).collect()),
            MetadataCategory::Executable,
            MetadataSource::Macho,
            CONF_HIGH,
        ));
    }

    if !libraries.is_empty() {
        doc.fields.push(MetadataField::new(
            "macho:libraries",
            "Linked Libraries (first 20)",
            MetadataValue::Array(libraries.into_iter().map(MetadataValue::Text).collect()),
            MetadataCategory::Executable,
            MetadataSource::Macho,
            CONF_HIGH,
        ));
    }

    Ok(doc)
}

fn read_macho32<'data>(
    file: &object::read::macho::MachOFile32<'data>,
    data: &'data [u8],
) -> Result<MetadataDocument> {
    let mut doc = MetadataDocument::default();
    doc.format = Some(FormatInfo {
        name: "Mach-O".to_string(),
        family: FormatFamily::Executable,
        confidence: CONF_HIGH,
        signature_match: Some(hex::encode(&data[..4.min(data.len())])),
        extension_mismatch: None,
    });

    let endian = file.endian();
    let cpu_type = file.macho_header().cputype(endian);
    let cpu_subtype = file.macho_header().cpusubtype(endian);

    // CPU type name
    let cpu_name =
        match cpu_type & !object::macho::CPU_ARCH_ABI64 & !object::macho::CPU_ARCH_ABI64_32 {
            object::macho::CPU_TYPE_X86 => "i386",
            object::macho::CPU_TYPE_X86_64 => "x86_64",
            object::macho::CPU_TYPE_ARM => "arm",
            object::macho::CPU_TYPE_ARM64 => "arm64",
            object::macho::CPU_TYPE_ARM64_32 => "arm64_32",
            object::macho::CPU_TYPE_POWERPC => "ppc",
            object::macho::CPU_TYPE_POWERPC64 => "ppc64",
            _ => "unknown",
        };

    doc.fields.push(MetadataField::new(
        "macho:cpu_type",
        "CPU Type",
        MetadataValue::Text(cpu_name.to_string()),
        MetadataCategory::Executable,
        MetadataSource::Macho,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "macho:cpu_subtype",
        "CPU Subtype",
        MetadataValue::Integer(cpu_subtype as i64),
        MetadataCategory::Executable,
        MetadataSource::Macho,
        CONF_HIGH,
    ));

    let mut load_cmd_names = Vec::new();
    let mut segment_names = Vec::new();
    let mut libraries = Vec::new();

    if let Ok(iter) = file.macho_load_commands() {
        for cmd in iter.flatten() {
            let name = match cmd.cmd() {
                object::macho::LC_SEGMENT => "LC_SEGMENT",
                object::macho::LC_SYMTAB => "LC_SYMTAB",
                object::macho::LC_THREAD => "LC_THREAD",
                object::macho::LC_UNIXTHREAD => "LC_UNIXTHREAD",
                object::macho::LC_DYSYMTAB => "LC_DYSYMTAB",
                object::macho::LC_LOAD_DYLIB => "LC_LOAD_DYLIB",
                object::macho::LC_ID_DYLIB => "LC_ID_DYLIB",
                object::macho::LC_LOAD_DYLINKER => "LC_LOAD_DYLINKER",
                object::macho::LC_ID_DYLINKER => "LC_ID_DYLINKER",
                object::macho::LC_PREBOUND_DYLIB => "LC_PREBOUND_DYLIB",
                object::macho::LC_ROUTINES => "LC_ROUTINES",
                object::macho::LC_SUB_FRAMEWORK => "LC_SUB_FRAMEWORK",
                object::macho::LC_SUB_UMBRELLA => "LC_SUB_UMBRELLA",
                object::macho::LC_SUB_CLIENT => "LC_SUB_CLIENT",
                object::macho::LC_SUB_LIBRARY => "LC_SUB_LIBRARY",
                object::macho::LC_TWOLEVEL_HINTS => "LC_TWOLEVEL_HINTS",
                object::macho::LC_PREBIND_CKSUM => "LC_PREBIND_CKSUM",
                object::macho::LC_LOAD_WEAK_DYLIB => "LC_LOAD_WEAK_DYLIB",
                object::macho::LC_SEGMENT_64 => "LC_SEGMENT_64",
                object::macho::LC_ROUTINES_64 => "LC_ROUTINES_64",
                object::macho::LC_UUID => "LC_UUID",
                object::macho::LC_RPATH => "LC_RPATH",
                object::macho::LC_CODE_SIGNATURE => "LC_CODE_SIGNATURE",
                object::macho::LC_SEGMENT_SPLIT_INFO => "LC_SEGMENT_SPLIT_INFO",
                object::macho::LC_REEXPORT_DYLIB => "LC_REEXPORT_DYLIB",
                object::macho::LC_LAZY_LOAD_DYLIB => "LC_LAZY_LOAD_DYLIB",
                object::macho::LC_ENCRYPTION_INFO => "LC_ENCRYPTION_INFO",
                object::macho::LC_DYLD_INFO => "LC_DYLD_INFO",
                object::macho::LC_DYLD_INFO_ONLY => "LC_DYLD_INFO_ONLY",
                object::macho::LC_LOAD_UPWARD_DYLIB => "LC_LOAD_UPWARD_DYLIB",
                object::macho::LC_VERSION_MIN_MACOSX => "LC_VERSION_MIN_MACOSX",
                object::macho::LC_VERSION_MIN_IPHONEOS => "LC_VERSION_MIN_IPHONEOS",
                object::macho::LC_FUNCTION_STARTS => "LC_FUNCTION_STARTS",
                object::macho::LC_DYLD_ENVIRONMENT => "LC_DYLD_ENVIRONMENT",
                object::macho::LC_MAIN => "LC_MAIN",
                object::macho::LC_DATA_IN_CODE => "LC_DATA_IN_CODE",
                object::macho::LC_SOURCE_VERSION => "LC_SOURCE_VERSION",
                object::macho::LC_DYLIB_CODE_SIGN_DRS => "LC_DYLIB_CODE_SIGN_DRS",
                object::macho::LC_ENCRYPTION_INFO_64 => "LC_ENCRYPTION_INFO_64",
                object::macho::LC_LINKER_OPTION => "LC_LINKER_OPTION",
                object::macho::LC_LINKER_OPTIMIZATION_HINT => "LC_LINKER_OPTIMIZATION_HINT",
                object::macho::LC_VERSION_MIN_TVOS => "LC_VERSION_MIN_TVOS",
                object::macho::LC_VERSION_MIN_WATCHOS => "LC_VERSION_MIN_WATCHOS",
                object::macho::LC_NOTE => "LC_NOTE",
                object::macho::LC_BUILD_VERSION => "LC_BUILD_VERSION",
                object::macho::LC_DYLD_EXPORTS_TRIE => "LC_DYLD_EXPORTS_TRIE",
                object::macho::LC_DYLD_CHAINED_FIXUPS => "LC_DYLD_CHAINED_FIXUPS",
                object::macho::LC_FILESET_ENTRY => "LC_FILESET_ENTRY",
                _ => "UNKNOWN",
            };
            load_cmd_names.push(name.to_string());

            if let Ok(Some((seg, _))) = cmd.segment_32() {
                if segment_names.len() < 20 {
                    segment_names.push(segment_name_from_bytes(&seg.segname));
                }
            }
            if let Ok(Some((seg, _))) = cmd.segment_64() {
                if segment_names.len() < 20 {
                    segment_names.push(segment_name_from_bytes(&seg.segname));
                }
            }

            if let Ok(Some(dylib)) = cmd.dylib() {
                if libraries.len() < 20 {
                    if let Ok(name_bytes) = cmd.string(endian, dylib.dylib.name) {
                        if let Ok(name) = std::str::from_utf8(name_bytes) {
                            libraries.push(name.trim_end_matches('\0').to_string());
                        }
                    }
                }
            }
        }
    }

    if !load_cmd_names.is_empty() {
        doc.fields.push(MetadataField::new(
            "macho:load_commands",
            "Load Command Kinds (first 20)",
            MetadataValue::Array(
                load_cmd_names
                    .into_iter()
                    .map(MetadataValue::Text)
                    .collect(),
            ),
            MetadataCategory::Executable,
            MetadataSource::Macho,
            CONF_HIGH,
        ));
    }

    if !segment_names.is_empty() {
        doc.fields.push(MetadataField::new(
            "macho:segments",
            "Segment Names",
            MetadataValue::Array(segment_names.into_iter().map(MetadataValue::Text).collect()),
            MetadataCategory::Executable,
            MetadataSource::Macho,
            CONF_HIGH,
        ));
    }

    if !libraries.is_empty() {
        doc.fields.push(MetadataField::new(
            "macho:libraries",
            "Linked Libraries (first 20)",
            MetadataValue::Array(libraries.into_iter().map(MetadataValue::Text).collect()),
            MetadataCategory::Executable,
            MetadataSource::Macho,
            CONF_HIGH,
        ));
    }

    Ok(doc)
}

pub struct ElfExtractor;
impl MetadataExtractor for ElfExtractor {
    fn id(&self) -> &str {
        "binary:elf"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Executable]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x7F, 0x45, 0x4C, 0x46])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["so", "elf"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match read_elf(&input.header) {
            Ok(doc) => ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: doc,
            },
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: format!("ELF parse error: {}", e),
                    }],
                },
            },
        }
    }
}

pub struct PeExtractor;
impl MetadataExtractor for PeExtractor {
    fn id(&self) -> &str {
        "binary:pe"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Executable]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"MZ")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["exe", "dll", "sys", "drv", "ocx", "cpl"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match read_pe(&input.header) {
            Ok(doc) => ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: doc,
            },
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: format!("PE parse error: {}", e),
                    }],
                },
            },
        }
    }
}

pub struct MachoExtractor;
impl MetadataExtractor for MachoExtractor {
    fn id(&self) -> &str {
        "binary:macho"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Executable]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // Mach-O magic numbers: MH_MAGIC, MH_CIGAM, MH_MAGIC_64, MH_CIGAM_64
        h.get(0..4) == Some(&[0xFE, 0xED, 0xFA, 0xCE]) || // MH_MAGIC
        h.get(0..4) == Some(&[0xCE, 0xFA, 0xED, 0xFE]) || // MH_CIGAM
        h.get(0..4) == Some(&[0xFE, 0xED, 0xFA, 0xCF]) || // MH_MAGIC_64
        h.get(0..4) == Some(&[0xCF, 0xFA, 0xED, 0xFE]) // MH_CIGAM_64
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["dylib", "so", "bundle"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        // Try 64-bit first, then 32-bit
        if let Ok(file) = MachOFile64::parse(input.header.as_slice()) {
            match read_macho64(&file, &input.header) {
                Ok(doc) => ExtractionOutcome {
                    status: ExtractionStatus::Supported,
                    document: doc,
                },
                Err(e) => ExtractionOutcome {
                    status: ExtractionStatus::Corrupt,
                    document: MetadataDocument {
                        format: None,
                        fields: Vec::new(),
                        diagnostics: vec![Diagnostic {
                            level: DiagnosticLevel::Error,
                            source: self.id().to_string(),
                            message: format!("Mach-O64 parse error: {}", e),
                        }],
                    },
                },
            }
        } else if let Ok(file) = MachOFile32::parse(input.header.as_slice()) {
            match read_macho32(&file, &input.header) {
                Ok(doc) => ExtractionOutcome {
                    status: ExtractionStatus::Supported,
                    document: doc,
                },
                Err(e) => ExtractionOutcome {
                    status: ExtractionStatus::Corrupt,
                    document: MetadataDocument {
                        format: None,
                        fields: Vec::new(),
                        diagnostics: vec![Diagnostic {
                            level: DiagnosticLevel::Error,
                            source: self.id().to_string(),
                            message: format!("Mach-O32 parse error: {}", e),
                        }],
                    },
                },
            }
        } else {
            ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: "Failed to parse Mach-O file".to_string(),
                    }],
                },
            }
        }
    }
}
