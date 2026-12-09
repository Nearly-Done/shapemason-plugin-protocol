//! `shapesetter-plugin-conformance <plugin program>`: run the conformance checks and exit non-zero
//! if any fails.

use std::path::PathBuf;

fn main() {
    let Some(program) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: shapesetter-plugin-conformance <plugin program>");
        std::process::exit(2);
    };
    let scratch = shapesetter_plugin_conformance::scratch_dir("cli");
    let report = shapesetter_plugin_conformance::run(&program, &scratch);
    for c in &report.checks {
        println!("{} {:<28} {}", if c.passed { "ok  " } else { "FAIL" }, c.name, c.detail);
    }
    let _ = std::fs::remove_dir_all(&scratch);
    if !report.passed() {
        std::process::exit(1);
    }
}
