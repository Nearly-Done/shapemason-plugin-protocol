//! `shapesetter-plugin-conformance [--inline] <plugin program>`: run the conformance checks and
//! exit non-zero if any fails. `--inline` sends every file as bytes in the message, the way a web
//! host does; without it files are paths, as a native host sends them.

use std::path::PathBuf;

use shapesetter_plugin_conformance::{FileMode, Options};

fn main() {
    let mut files = FileMode::Path;
    let mut program = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--inline" => files = FileMode::Inline,
            _ if program.is_none() && !arg.starts_with("--") => program = Some(PathBuf::from(arg)),
            _ => usage(),
        }
    }
    let Some(program) = program else { usage() };
    let scratch = shapesetter_plugin_conformance::scratch_dir("cli");
    let report = shapesetter_plugin_conformance::run_program(&program, &scratch, &Options::default().with_files(files));
    for c in &report.checks {
        println!("{} {:<28} {}", if c.passed { "ok  " } else { "FAIL" }, c.name, c.detail);
    }
    let _ = std::fs::remove_dir_all(&scratch);
    if !report.passed() {
        std::process::exit(1);
    }
}

fn usage() -> ! {
    eprintln!("usage: shapesetter-plugin-conformance [--inline] <plugin program>");
    eprintln!(
        "  --inline  send files as bytes in the message, as a web host does (default: paths, as a native host does)"
    );
    std::process::exit(2);
}
