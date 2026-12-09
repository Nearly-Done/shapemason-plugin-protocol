//! The example plugin passes the conformance checks.

use std::path::PathBuf;
use std::process::Command;

#[test]
fn minimal_plugin_conforms() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "shapesetter-plugin-minimal"])
        .current_dir(&root)
        .status()
        .expect("cargo build");
    assert!(status.success());
    let target = std::env::var("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|_| root.join("target"));
    let program = target.join("debug/shapesetter-plugin-minimal");
    let scratch = shapesetter_plugin_conformance::scratch_dir("minimal");
    let report = shapesetter_plugin_conformance::run(&program, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(report.passed(), "{:#?}", report.checks);
}
