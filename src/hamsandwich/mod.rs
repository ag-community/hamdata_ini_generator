use crate::constants::{AppConstants};
use crate::types::{VTableFunctionEntry, FunctionOffset};
use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

pub fn generate_ini(
    processed_classes: &HashMap<String, Vec<VTableFunctionEntry>>,
) -> Result<(), Box<dyn Error>> {
    let constants = AppConstants::get();
    println!("Hansandwich .ini generation started");

    let mut template_file = File::open(Path::new(&constants.ham_template_path))?;
    let mut template_content = String::new();

    template_file.read_to_string(&mut template_content)?;
    let template: HashMap<String, String> = serde_json::from_str(&template_content)?;

    println!("  Loaded {} lines from hamdata template", template.len());

    let mut classes: HashMap<String, HashMap<String, FunctionOffset>> = HashMap::new();

    for (class_name, functions) in processed_classes {
        println!(" Loading VTable for '{}'", class_name);
        let mut class_methods: HashMap<String, FunctionOffset> = HashMap::new();

        for func_info in functions {
            let corrected_function = apply_workarounds(class_name, &func_info.function);

            if let Some(cap) = constants.ham_method_regex.captures(&corrected_function) {
                let method_name = &cap[1];
                if let (Ok(linux_offset), Ok(windows_offset)) = (
                    func_info.linux.parse::<usize>(),
                    func_info.windows.parse::<usize>(),
                ) {
                    class_methods.insert(
                        method_name.to_string(),
                        FunctionOffset {
                            linux: linux_offset,
                            windows: windows_offset,
                        },
                    );
                }
            }
        }
        println!("  Loaded {} methods", class_methods.len());
        classes.insert(class_name.clone(), class_methods);
    }

    println!("\n Preparing hamdata from template");
    let mut ham_table: BTreeMap<String, BTreeMap<String, FunctionOffset>> = BTreeMap::new();

    for (ham_name, function_signature) in template {
        let parts: Vec<&str> = function_signature.split("::").collect();
        if parts.len() != 2 {
            println!(
                "[WARNING] Invalid function name format in template: '{}'",
                function_signature
            );
            continue;
        }
        let class_name = parts[0];
        let method_name = parts[1];

        if let Some(class_methods) = classes.get(class_name) {
            if let Some(offsets) = class_methods.get(method_name) {
                ham_table
                    .entry(class_name.to_string())
                    .or_default()
                    .insert(ham_name, offsets.clone());
            } else {
                println!(
                    "[ERROR] Method '{}' not found in class '{}'",
                    method_name, class_name
                );
            }
        } else {
            println!("[ERROR] VTable for class '{}' not found", class_name);
        }
    }

    match Path::new(&constants.ham_output_path)
        .parent() {
        Some(_parent) => {
            if !_parent.exists() {
                println!("  Creating output directory: {}", _parent.display());
                fs::create_dir_all(_parent)?;
            }
        },
        _ => todo!()
    };

    let mut hamdata_linux = Vec::new();
    let mut hamdata_win = Vec::new();

    for (_class_name, table) in ham_table.iter() {
        let mut sorted_entries: Vec<_> = table.iter().collect();
        sorted_entries.sort_by_key(|a| a.1.linux);

        for (name, value) in sorted_entries {
            hamdata_linux.push(format!("\t{} {}", name, value.linux));
            hamdata_win.push(format!("\t{} {}", name, value.windows));
        }
    }

    let final_hamdata = format!(
        "{}\r\n{}{}{}\r\n\r\n{}{}{}",
        &constants.ham_header,
        &constants.ham_prefix.replace("%s", "linux"),
        &hamdata_linux.join("\r\n"),
        &constants.ham_suffix,
        &constants.ham_prefix.replace("%s", "windows"),
        &hamdata_win.join("\r\n"),
        &constants.ham_suffix
    );

    let mut output_file = File::create(&constants.ham_output_path)?;
    output_file.write_all(final_hamdata.as_bytes())?;

    println!("  Hamdata written to {}", &constants.ham_output_path);

    Ok(())
}

fn apply_workarounds(class_name: &str, function_signature: &str) -> String {
    match class_name {
        "CBaseEntity" => function_signature.replace("FVisible(Vector", "FVecVisible(Vector"),

        "CBaseMonster" => function_signature
            .replace("FInViewCone(Vector", "FVecInViewCone(Vector")
            .replace("NoFriendlyFire(Vector,", "NoFriendlyFire3(Vector,")
            .replace("NoFriendlyFire(Vector)", "NoFriendlyFire2(Vector)"),

        "CBasePlayerItem" | "CBasePlayerWeapon" => function_signature
            .replace("CBasePhysicsObject", &format!("{}:", class_name))
            .replace("CBasePickupObject:", &format!("{}:", class_name)),

        _ => function_signature.to_string(),
    }
}
