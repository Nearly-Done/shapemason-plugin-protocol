//! The manifest check on declared slicers.

use shapestudio_plugin_conformance::{run_in_memory, scratch_dir};
use shapestudio_protocol::serve::Plugin;
use shapestudio_protocol::*;

struct P(Vec<Slicer>);

impl Plugin for P {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "p".into(),
            name: "P".into(),
            version: "0.0.0".into(),
            licence: "MIT".into(),
            source: "-".into(),
            protocols: vec![1],
            capabilities: vec![Capability::Export],
            export_formats: vec![ExportFormat { id: "f".into(), name: "F".into(), extension: "f".into() }],
            slicers: self.0.clone(),
            preset_packs: None,
            multi_plate: false,
            printer_state: None,
            artwork: false,
        }
    }
}

fn slicer(name: &str, formats: &[&str], macos: Option<MacosApp>) -> Slicer {
    Slicer { name: name.into(), formats: formats.iter().map(|f| f.to_string()).collect(), macos }
}

fn app(ids: &[&str], names: &[&str]) -> MacosApp {
    MacosApp {
        bundle_ids: ids.iter().map(|s| s.to_string()).collect(),
        app_names: names.iter().map(|s| s.to_string()).collect(),
        version_key: None,
    }
}

/// Whether the manifest check passed, and its detail.
fn manifest_check(slicers: Vec<Slicer>) -> (bool, String) {
    let scratch = scratch_dir("slicers");
    let report = run_in_memory(P(slicers), &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    let c = report.checks.iter().find(|c| c.name == "manifest").expect("manifest check");
    (c.passed, c.detail.clone())
}

#[test]
fn a_valid_slicer_passes() {
    assert!(manifest_check(vec![slicer("S", &["f"], Some(app(&["com.example.s"], &[])))]).0);
    assert!(manifest_check(vec![slicer("S", &["f"], Some(app(&[], &["S.app"])))]).0);
    assert!(manifest_check(vec![]).0);
}

#[test]
fn an_invalid_slicer_fails() {
    let bad = [
        slicer("", &["f"], Some(app(&["a"], &[]))),
        slicer("S", &[], Some(app(&["a"], &[]))),
        slicer("S", &["nope"], Some(app(&["a"], &[]))),
        slicer("S", &["f"], Some(app(&[], &[]))),
        slicer("S", &["f"], None),
    ];
    for s in bad {
        let (passed, detail) = manifest_check(vec![s.clone()]);
        assert!(!passed, "{s:?} passed: {detail}");
    }
}
