//! The conformance checks' two file modes: paths for a native host, inline bytes for a web host.

use std::collections::BTreeMap;

use shapestudio_plugin_conformance::{FileMode, Options, Report, run_in_memory, run_in_memory_with};
use shapestudio_protocol::serve::{Answer, Plugin, invalid};
use shapestudio_protocol::*;

/// An exporting plugin. With `browser`, it behaves like a plugin in a worker: it has no file
/// system, so it refuses any path it is given or asked to write.
struct Exporter {
    browser: bool,
}

impl Plugin for Exporter {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(serde_json::json!({
            "id": "exporter",
            "name": "Exporter",
            "version": "0.0.0",
            "licence": "MIT OR Apache-2.0",
            "source": "https://example.com/exporter",
            "protocols": [1],
            "capabilities": ["machines", "presets", "export"],
            "exportFormats": [{ "id": "demo", "name": "Demo project", "extension": "demo" }],
        }))
        .expect("manifest")
    }

    fn machines(&mut self) -> Answer<MachinesResult> {
        Ok(MachinesResult {
            machines: vec![Machine {
                id: "cube-200".into(),
                name: "Example Cube 200".into(),
                vendor: "Example".into(),
                model: "Cube 200".into(),
                nozzle_diameter: 0.4,
                nozzle_variants: vec![],
                nozzle_materials: vec![],
                build_volume: [200.0, 200.0, 200.0],
                printable_area: vec![[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]],
                plates: vec![Plate { id: "pei".into(), name: "PEI sheet".into() }],
                filament_slots: 1,
                enclosed: false,
                max_nozzle_temperature: Some(260.0),
                layer_height: Range { min: 0.08, max: 0.28 },
                default_process: None,
                default_materials: vec![],
            }],
        })
    }

    fn presets(&mut self, p: PresetsParams) -> Answer<PresetsResult> {
        if p.machine != "cube-200" {
            return Err(invalid("no such machine"));
        }
        Ok(PresetsResult {
            process: vec![ProcessPreset { id: "standard".into(), name: "Standard".into(), values: BTreeMap::new() }],
            materials: vec![MaterialPreset {
                id: "pla".into(),
                name: "PLA".into(),
                material: "PLA".into(),
                vendor: "Example".into(),
                filament_id: None,
                support: false,
                nozzle_temperature: None,
                values: BTreeMap::new(),
            }],
        })
    }

    fn export(&mut self, p: ExportParams) -> Answer<ExportResult> {
        if self.browser && (p.output.is_some() || p.files.values().any(|f| matches!(f, FileRef::Path { .. }))) {
            return Err(invalid("no file system here"));
        }
        let mut bytes = b"demo project\n".to_vec();
        for mesh in p.files.values() {
            bytes.extend(mesh.read().map_err(invalid)?);
        }
        let file = match p.output {
            Some(path) => {
                std::fs::write(&path, &bytes).map_err(|e| invalid(e.to_string()))?;
                FileRef::path(path)
            }
            None => FileRef::inline(&bytes),
        };
        Ok(ExportResult { file, warnings: vec![] })
    }
}

fn run_exporter(browser: bool, files: FileMode, tag: &str) -> Report {
    let scratch = shapestudio_plugin_conformance::scratch_dir(tag);
    let report = run_in_memory_with(Exporter { browser }, &scratch, &Options::default().with_files(files));
    let _ = std::fs::remove_dir_all(&scratch);
    report
}

#[test]
fn a_browser_plugin_passes_in_inline_mode_without_a_file_system() {
    let report = run_exporter(true, FileMode::Inline, "inline-browser");
    assert!(report.passed(), "{:#?}", report.checks);
    let names: Vec<&str> = report.checks.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"export demo inline"), "{names:?}");
    assert!(!names.contains(&"export demo to a path"), "{names:?}");
}

#[test]
fn inline_mode_creates_no_files() {
    let scratch = shapestudio_plugin_conformance::scratch_dir("inline-no-files");
    let _ = std::fs::remove_dir_all(&scratch);
    let report =
        run_in_memory_with(Exporter { browser: true }, &scratch, &Options::default().with_files(FileMode::Inline));
    assert!(report.passed(), "{:#?}", report.checks);
    assert!(!scratch.exists());
}

#[test]
fn a_browser_plugin_fails_in_path_mode() {
    let report = run_exporter(true, FileMode::Path, "path-browser");
    assert!(!report.passed(), "{:#?}", report.checks);
    let failed: Vec<&str> = report.checks.iter().filter(|c| !c.passed).map(|c| c.name.as_str()).collect();
    // Both export checks fail: the mesh is a path, which a browser plugin can't read.
    assert_eq!(failed, ["export demo to a path", "export demo inline"]);
}

#[test]
fn a_plugin_with_a_file_system_passes_in_both_modes() {
    for (files, tag) in [(FileMode::Path, "both-path"), (FileMode::Inline, "both-inline")] {
        let report = run_exporter(false, files, tag);
        assert!(report.passed(), "{files:?}: {:#?}", report.checks);
    }
}

#[test]
fn inline_mode_rejects_a_returned_path() {
    // Writes to a path even when none is asked for: fine natively, unreadable to a web host.
    struct Pathy(Exporter);
    impl Plugin for Pathy {
        fn manifest(&self) -> Manifest {
            self.0.manifest()
        }
        fn machines(&mut self) -> Answer<MachinesResult> {
            self.0.machines()
        }
        fn presets(&mut self, p: PresetsParams) -> Answer<PresetsResult> {
            self.0.presets(p)
        }
        fn export(&mut self, mut p: ExportParams) -> Answer<ExportResult> {
            p.output = Some(std::env::temp_dir().join("shapestudio-pathy.demo").display().to_string());
            self.0.export(p)
        }
    }
    let scratch = shapestudio_plugin_conformance::scratch_dir("pathy");
    let options = Options::default().with_files(FileMode::Inline);
    let report = run_in_memory_with(Pathy(Exporter { browser: false }), &scratch, &options);
    assert!(!report.passed(), "{:#?}", report.checks);
    assert!(report.checks.iter().any(|c| !c.passed && c.detail.contains("can't read a path")));
}

#[test]
fn run_in_memory_defaults_to_paths() {
    let scratch = shapestudio_plugin_conformance::scratch_dir("default-paths");
    let report = run_in_memory(Exporter { browser: true }, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(!report.passed());
}
