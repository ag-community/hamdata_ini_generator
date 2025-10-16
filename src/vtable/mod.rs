use std::{collections::HashMap, fs::{self}};
use goblin::elf::{reloc, section_header, Elf};

use crate::types::{ClassInfo, LargeNumber, ProgramInfo, RelocationInfo, RodataChunk, SymbolInfo, VTableFunction, VTableInfo};

pub fn parse_elf_info(file_path: &str) -> Result<ProgramInfo, String> {
    println!("Processing file: {}", file_path);

    let file = fs::read(file_path).expect("Failed to read input file");
    println!("  File read successfully, size: {} bytes", file.len());
    let elf = Elf::parse(&file).expect("Failed to parse ELF file");
    println!("  ELF file parsed successfully");

    let mut program_info = ProgramInfo::default();

    program_info.address_size = match elf.header.e_machine {
        goblin::elf::header::EM_386 => 4,
        goblin::elf::header::EM_X86_64 => 8,
        machine => {
            return Err(format!("Unsupported architecture: {}", machine));
        }
    };
    println!("  Detected architecture with address size: {}", program_info.address_size);

    let mut rodata_section: Option<(usize, u64, &[u8])> = None;
    let mut rel_rodata_section: Option<(usize, u64, &[u8])> = None;

    println!("  Searching for sections...");
    for (index, section) in elf.section_headers.iter().enumerate() {
        if let Some(name) = elf.shdr_strtab.get_at(section.sh_name) {
            match name {
                ".rodata" if section.sh_type == section_header::SHT_PROGBITS => {
                    let section_data = &file[section.sh_offset as usize
                        ..(section.sh_offset + section.sh_size) as usize];
                    rodata_section = Some((index, section.sh_addr, section_data));
                    println!("    Found .rodata section at index {}", index);
                }
                ".data.rel.ro" if section.sh_type == section_header::SHT_PROGBITS => {
                    let section_data = &file[section.sh_offset as usize
                        ..(section.sh_offset + section.sh_size) as usize];
                    rel_rodata_section = Some((index, section.sh_addr, section_data));
                    println!("    Found .data.rel.ro section at index {}", index);
                }
                _ => {}
            }
        }
    }

    if let Some((index, address, section_data)) = rodata_section {
        program_info.rodata_index = index;
        program_info.rodata_start = LargeNumber::new(address);
        program_info.rodata_chunks.push(RodataChunk {
            offset: LargeNumber::new(0),
            data: section_data.to_vec(),
        });
    }

    if let Some((index, address, section_data)) = rel_rodata_section {
        program_info.rel_rodata_index = index;
        program_info.rel_rodata_start = LargeNumber::new(address);
        program_info.rel_rodata_chunks.push(RodataChunk {
            offset: LargeNumber::new(0),
            data: section_data.to_vec(),
        });
    }

    if program_info.rodata_chunks.is_empty() {
        return Err("Failed to find .rodata section".to_string());
    }

    println!("  Processing symbols...");
    for sym in &elf.syms {
        let name = elf.strtab.get_at(sym.st_name).unwrap_or("");

        program_info.symbols.push(SymbolInfo {
            section: sym.st_shndx,
            address: LargeNumber::new(sym.st_value),
            size: LargeNumber::new(sym.st_size),
            name: name.to_string(),
        });
    }
    println!("    Loaded {} symbols", program_info.symbols.len());

    println!("  Processing relocations...");
    for (_index, reloc_section) in &elf.shdr_relocs {
        for reloc in reloc_section {
            if reloc.r_type == reloc::R_386_32
                && let Some(sym) = elf.syms.get(reloc.r_sym)
            {
                program_info.relocations.push(RelocationInfo {
                    address: LargeNumber::new(reloc.r_offset),
                    target: LargeNumber::new(sym.st_value),
                });
            }
        }
    }
    println!("    Loaded {} relocations", program_info.relocations.len());

    Ok(program_info)
}

pub fn process_vtables(vtables: &ProgramInfo) -> Vec<ClassInfo> {
    println!("\nProcessing VTables...");
    let mut virtual_classes: Vec<SymbolInfo> = Vec::new();
    let mut address_to_symbol: HashMap<String, Vec<SymbolInfo>> = HashMap::new();
    let mut address_to_function: HashMap<String, VTableFunction> = HashMap::new();

    println!("  Categorizing symbols...");
    for symbol in &vtables.symbols {
        if symbol.address.is_zero() || symbol.size.is_zero() || symbol.name.is_empty() {
            continue;
        }

        if symbol.name.starts_with("_ZTV") {
            virtual_classes.push(symbol.clone());
        }

        address_to_symbol
            .entry(symbol.address.key())
            .or_default()
            .push(symbol.clone());
    }
    println!("    Found {} virtual class symbols", virtual_classes.len());

    let mut classes: Vec<ClassInfo> = Vec::new();

    println!("  Extracting class info from virtual tables...");
    for symbol in &virtual_classes {
        let name = {
            let demangled = demangle_symbol(&symbol.name);

            if demangled.contains("vtable(") && demangled.contains(")") {
                let start = demangled.find("vtable(").map(|pos| pos + 7).unwrap_or(0);

                let mut open_count = 1;
                let mut end_pos = start;

                for (i, c) in demangled[start..].chars().enumerate() {
                    if c == '(' {
                        open_count += 1;
                    } else if c == ')' {
                        open_count -= 1;
                        if open_count == 0 {
                            end_pos = start + i;
                            break;
                        }
                    }
                }

                if open_count > 0 {
                    demangled[start..].to_string()
                } else {
                    demangled[start..end_pos].to_string()
                }
            } else {
                demangled
            }
        };

        let data = match get_data_for_symbol(vtables, symbol) {
            Some(data) => data,
            None => {
                println!("[WARNING] Could not get data for symbol '{}'", symbol.name);
                continue;
            }
        };

        let mut class_info = ClassInfo {
            id: symbol.address.key(),
            name: name.clone(),
            search_key: name.to_lowercase(),
            vtables: Vec::new(),
            has_missing_functions: false,
            has_multi_functions: false,
        };

        let ptr_size = vtables.address_size;
        let mut function_index = 0;

        while function_index * 4 < data.len() {
            let mut function_addr_low = 0u32;
            if function_index * 4 + 3 < data.len() {
                function_addr_low = u32::from_ne_bytes([
                    data[function_index * 4],
                    data[function_index * 4 + 1],
                    data[function_index * 4 + 2],
                    data[function_index * 4 + 3],
                ]);
            }

            let mut function_address = LargeNumber {
                high: 0,
                low: function_addr_low,
                is_unsigned: true,
            };

            if ptr_size > 4 && function_index * 4 + 7 < data.len() {
                function_index += 1;
                let function_addr_high = u32::from_ne_bytes([
                    data[function_index * 4],
                    data[function_index * 4 + 1],
                    data[function_index * 4 + 2],
                    data[function_index * 4 + 3],
                ]);
                function_address.high = function_addr_high;
            }

            let function_symbols = address_to_symbol.get(&function_address.key());

            if function_symbols.is_none()
                && (class_info.vtables.is_empty() || !function_address.is_zero())
            {
                let offset = if !function_address.is_zero() {
                    !((function_address.low as i32) - 1)
                } else {
                    0
                };

                class_info.vtables.push(VTableInfo {
                    offset,
                    functions: Vec::new(),
                });

                function_index += 1 + (ptr_size / 4);
                continue;
            }

           if class_info.vtables.is_empty() {
                function_index += 1;
                continue;
            }

            let function_symbol = function_symbols
                .and_then(|symbols| symbols.last())
                .map(|symbol| symbol.name.clone());

            let current_vtable = class_info.vtables.last_mut().unwrap();

            if function_symbol.is_none()
                || function_symbol == Some("__cxa_deleted_virtual".to_string())
                || function_symbol == Some("__cxa_pure_virtual".to_string())
            {
                class_info.has_missing_functions = true;
                current_vtable.functions.push(VTableFunction {
                    id: None,
                    name: "(pure virtual function)".to_string(),
                    symbol: None,
                    search_key: None,
                    short_name: None,
                    is_thunk: false,
                    is_multi: false,
                });

                function_index += 1;
                continue;
            }

            let function_info = address_to_function
                .entry(function_address.key())
                .or_insert_with(|| {
                    let function_symbol = function_symbol.clone().unwrap();
                    let function_signature = demangle_symbol(&function_symbol);

                    let mut function_name = function_signature.clone();
                    if let Some(args_pos) = function_name.rfind('(') {
                        function_name = function_name[0..args_pos].to_string();
                    }

                    let mut function_short_name = function_name.clone();
                    if let Some(name_pos) = function_short_name.rfind("::") {
                        function_short_name = function_short_name[name_pos + 2..].to_string();
                    }

                    let is_thunk = function_symbol.starts_with("_ZTh");
                    let is_multi = function_symbols.map(|s| s.len() > 1).unwrap_or(false);

                    VTableFunction {
                        id: Some(function_address.key()),
                        name: if !is_thunk {
                            function_signature
                        } else {
                            if let Some(suffix) =
                                function_signature.strip_prefix("non-virtual thunk to ")
                            {
                                suffix.to_string()
                            } else {
                                function_signature
                            }
                        },
                        symbol: Some(function_symbol.clone()),
                        search_key: Some(function_name.to_lowercase()),
                        short_name: Some(function_short_name),
                        is_thunk,
                        is_multi,
                    }
                });

            class_info.has_multi_functions |= function_info.is_multi;

            current_vtable.functions.push(function_info.clone());

            function_index += 1;
        }

        println!("    Processed class '{}' with {} vtables", class_info.name, class_info.vtables.len());
        classes.push(class_info);
    }

    println!("  Finished processing {} classes", classes.len());
    classes
}

pub fn should_skip_windows_function(
    class_info: &ClassInfo,
    vtable_index: usize,
    function_index: usize,
    function_info: &VTableFunction,
) -> bool {
    if function_info.name.contains("::~") {
        return function_index > 0
            && function_info.name
                == class_info.vtables[vtable_index].functions[function_index - 1].name;
    }

    class_info
        .vtables
        .iter()
        .enumerate()
        .any(|(index, vtable)| {
            index > vtable_index
                && vtable
                    .functions
                    .iter()
                    .any(|func| func.is_thunk && function_info.name == func.name)
        })
}

pub fn get_data_for_symbol(program_info: &ProgramInfo, symbol: &SymbolInfo) -> Option<Vec<u8>> {
    if symbol.section == 0 {
        return None;
    }

    let (data_start, data_chunks) = if symbol.section == program_info.rodata_index {
        (&program_info.rodata_start, &program_info.rodata_chunks)
    } else if symbol.section == program_info.rel_rodata_index {
        (
            &program_info.rel_rodata_start,
            &program_info.rel_rodata_chunks,
        )
    } else {
        return None;
    };

    if data_start.high != 0 || symbol.address.high != 0 || symbol.size.high != 0 {
        eprintln!(">= 32-bit rodata is not supported");
        return None;
    }

    for chunk in data_chunks {
        if chunk.offset.high != 0 {
            eprintln!(">= 32-bit rodata is not supported");
            continue;
        }

        let chunk_start = data_start.low + chunk.offset.low;
        if symbol.address.low < chunk_start {
            continue;
        }

        let start = (symbol.address.low - chunk_start) as usize;
        let end = start + symbol.size.low as usize;

        if start < chunk.data.len() && end <= chunk.data.len() {
            return Some(chunk.data[start..end].to_vec());
        }
    }

    None
}

pub fn demangle_symbol(symbol: &str) -> String {
    cpp_demangle::Symbol::new(symbol)
        .ok()
        .and_then(|s| s.demangle().ok())
        .unwrap_or_else(|| symbol.to_string())
}