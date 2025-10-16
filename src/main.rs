use clap::{Command, arg};
use vtable_analyzer::{hamsandwich, processor, vtable};

fn cli() -> Command {
    Command::new("Hamsandwich 'Hamdata.ini' Generator")
        .version("1.0.0")
        .author("7mochi")
        .about("Analyzes C++ vtables from an ELF file to generate a 'hamdata.ini' file from Hamsandwich (Amx Mod X module).")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .allow_external_subcommands(true)
        .subcommand(
            Command::new("vtable-dump")
                .about("Clones repos")
                .arg(arg!(<FILE_PATH> "Input file to process"))
                .arg_required_else_help(true),
        )
}

fn main() {
    let matches = cli().get_matches();

    match matches.subcommand() {
        Some(("vtable-dump", sub_matches)) => {
            let file_path = sub_matches
                .get_one::<String>("FILE_PATH")
                .expect("required");

            let vtables = match vtable::parse_elf_info(file_path) {
                Ok(info) => info,
                Err(e) => {
                    eprintln!("Error processing ELF file: {}", e);
                    return;
                }
            };
            let classes = vtable::process_vtables(&vtables);
            let processed_classes = match processor::process_classes(&classes) {
                Ok(data) => data,
                Err(e) => {
                    eprintln!("Error processing classes: {}", e);
                    return;
                }
            };
            if let Err(e) = hamsandwich::generate_ini(&processed_classes) {
                eprintln!("Failed to generate hamdata.ini: {}", e);
            }
        }
        _ => {
            eprintln!("No valid subcommand was used. Use --help for more information.");
        }
    }
}
