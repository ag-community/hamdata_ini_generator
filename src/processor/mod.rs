use crate::types::{ClassInfo, VTableFunctionEntry};
use crate::vtable;
use std::collections::HashMap;

pub fn process_classes(
    classes: &[ClassInfo],
) -> Result<HashMap<String, Vec<VTableFunctionEntry>>, String> {
    println!("\nProcessing default classes...");
    let class_names = get_default_classes();
    let mut formatted_output: HashMap<String, Vec<VTableFunctionEntry>> = HashMap::new();

    for class_name in class_names {
        println!("  Processing class: {}", class_name);
        let class = find_class_by_name(classes, class_name)
            .ok_or_else(|| format!("Class {} not found in the analyzed data", class_name))?;

        let vtable = class
            .vtables
            .first()
            .ok_or_else(|| format!("No vtable found for {}", class_name))?;

        let mut class_functions = Vec::new();
        let mut windows_index_counter: usize = 0;

        println!("    Iterating through {} functions in vtable", vtable.functions.len());
        for (linux_index, function) in vtable.functions.iter().enumerate() {
            let mut windows_index_str = "".to_string();

            if !vtable::should_skip_windows_function(class, 0, linux_index, function) {
                let mut display_windows_index = windows_index_counter;

                if function.symbol.is_some() && !function.is_multi {
                    let mut previous_overloads = 0;
                    let mut remaining_overloads = 0;

                    let mut i = linux_index;
                    while i > 0 {
                        i -= 1;
                        let prev_func = &vtable.functions[i];
                        if vtable::should_skip_windows_function(class, 0, i, prev_func) {
                            continue;
                        }
                        if prev_func.short_name != function.short_name {
                            break;
                        }
                        previous_overloads += 1;
                    }

                    i = linux_index;
                    while i + 1 < vtable.functions.len() {
                        i += 1;
                        let next_func = &vtable.functions[i];
                        if vtable::should_skip_windows_function(class, 0, i, next_func) {
                            continue;
                        }
                        if next_func.short_name != function.short_name {
                            break;
                        }
                        remaining_overloads += 1;
                    }

                    if previous_overloads > 0 || remaining_overloads > 0 {
                        display_windows_index =
                            display_windows_index - previous_overloads + remaining_overloads;
                    }
                }

                windows_index_str = display_windows_index.to_string();
                windows_index_counter += 1;
            }

            class_functions.push(VTableFunctionEntry {
                linux: linux_index.to_string(),
                windows: windows_index_str,
                function: function.name.clone(),
            });
        }

        println!("    Stored {} functions for class '{}'", class_functions.len(), class_name);
        formatted_output.insert(class_name.to_string(), class_functions);
    }

    Ok(formatted_output)
}

fn find_class_by_name<'a>(classes: &'a [ClassInfo], search_name: &str) -> Option<&'a ClassInfo> {
    let search_key = search_name.to_lowercase();

    if let Some(class) = classes
        .iter()
        .find(|c| c.search_key == search_key || c.name.to_lowercase() == search_key)
    {
        return Some(class);
    }

    classes
        .iter()
        .find(|c| c.search_key.contains(&search_key) || c.name.to_lowercase().contains(&search_key))
}

pub fn get_default_classes() -> Vec<&'static str> {
    vec![
        "CBaseEntity",
        "CBaseMonster",
        "CBasePlayer",
        "CBasePlayerItem",
        "CBasePlayerWeapon",
    ]
}
