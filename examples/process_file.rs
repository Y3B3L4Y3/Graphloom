use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: process_file <input.glb>");
        std::process::exit(1);
    }

    let data = fs::read(&args[1]).unwrap();
    eprintln!("Processing {} ({} bytes)", args[1], data.len());

    match graphloom::process_unchecked(&data) {
        Ok(result) => {
            eprintln!("OK: {} sinks, {} total bytes", result.sink_count(), result.total_output_bytes());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }
}
