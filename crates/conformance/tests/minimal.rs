//! The example plugin passes the conformance checks.

use std::path::PathBuf;
use std::process::Command;

#[test]
fn minimal_plugin_conforms() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "shapestudio-plugin-minimal"])
        .current_dir(&root)
        .status()
        .expect("cargo build");
    assert!(status.success());
    let target = std::env::var("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|_| root.join("target"));
    let program = target.join("debug/shapestudio-plugin-minimal");
    let scratch = shapestudio_plugin_conformance::scratch_dir("minimal");
    let report = shapestudio_plugin_conformance::run(&program, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(report.passed(), "{:#?}", report.checks);
}

#[test]
fn minimal_plugin_conforms_over_the_in_memory_channel() {
    let scratch = shapestudio_plugin_conformance::scratch_dir("minimal-memory");
    let report = shapestudio_plugin_conformance::run_in_memory(shapestudio_plugin_minimal::Minimal, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(report.passed(), "{:#?}", report.checks);
    assert!(report.checks.len() > 2, "{:#?}", report.checks);
}
