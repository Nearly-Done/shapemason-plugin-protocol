//! `shapesetter-plugin-conformance [--inline] [--packs <dir>] <plugin program>`: run the conformance checks and
//! exit non-zero if any fails. `--inline` sends every file as bytes in the message, the way a web
//! host does; without it files are paths, as a native host sends them. `--packs <dir>` supplies preset
//! packs from files under `<dir>` to a plugin that asks for them.

use std::path::PathBuf;

use shapesetter_plugin_conformance::{FileMode, Options};

fn main() {
    let mut files = FileMode::Path;
    let mut program = None;
    let mut packs = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--inline" => files = FileMode::Inline,
            "--packs" => packs = Some(args.next().unwrap_or_else(|| usage())),
            _ if program.is_none() && !arg.starts_with("--") => program = Some(PathBuf::from(arg)),
            _ => usage(),
        }
    }
    let Some(program) = program else { usage() };
    let scratch = shapesetter_plugin_conformance::scratch_dir("cli");
    let mut options = Options::default().with_files(files);
    if let Some(dir) = packs {
        options = options.with_pack_dir(dir);
    }
    let report = shapesetter_plugin_conformance::run_program(&program, &scratch, &options);
    for c in &report.checks {
        println!("{} {:<28} {}", if c.passed { "ok  " } else { "FAIL" }, c.name, c.detail);
    }
    let _ = std::fs::remove_dir_all(&scratch);
    if !report.passed() {
        std::process::exit(1);
    }
}

fn usage() -> ! {
    eprintln!("usage: shapesetter-plugin-conformance [--inline] [--packs <dir>] <plugin program>");
    eprintln!(
        "  --inline  send files as bytes in the message, as a web host does (default: paths, as a native host does)"
    );
    eprintln!("  --packs   supply preset packs from <dir>/<path> to a plugin that asks for them");
    std::process::exit(2);
}
