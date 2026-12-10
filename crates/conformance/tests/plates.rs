//! The multi-plate checks: a plugin whose manifest sets `multiPlate` exports a job with an object on
//! plate 2 and refuses plate 0; a plugin without it is never sent a plate.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use shapesetter_plugin_conformance::{FileMode, Options, Report, run_in_memory_with};
use shapesetter_protocol::serve::{Answer, Plugin, invalid};
use shapesetter_protocol::*;

#[derive(Clone, Copy, PartialEq)]
enum Plates {
    /// Doesn't set `multiPlate`.
    One,
    /// Sets `multiPlate` and writes each object to its plate.
    Many,
    /// Sets `multiPlate` but refuses any plate above 1.
    Broken,
    /// Sets `multiPlate` but takes plate 0.
    TakesZero,
}

/// An exporting plugin that records the plates each export put objects on.
struct Plater {
    plates: Plates,
    seen: Arc<Mutex<Vec<Vec<u32>>>>,
}

impl Plugin for Plater {
    fn manifest(&self) -> Manifest {
        let mut m: Manifest = serde_json::from_value(serde_json::json!({
            "id": "plater",
            "name": "Plater",
            "version": "0.0.0",
            "licence": "MIT OR Apache-2.0",
            "source": "https://example.com/plater",
            "protocols": [1],
            "capabilities": ["machines", "presets", "export"],
            "exportFormats": [{ "id": "demo", "name": "Demo project", "extension": "demo" }],
        }))
        .expect("manifest");
        m.multi_plate = self.plates != Plates::One;
        m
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
        // Absent means plate 1.
        let plates: Vec<u32> = p.job.objects.iter().map(|o| o.plate.unwrap_or(1)).collect();
        if self.plates != Plates::TakesZero && plates.contains(&0) {
            return Err(invalid("plates are numbered from 1"));
        }
        if self.plates == Plates::Broken && plates.iter().any(|n| *n > 1) {
            return Err(invalid("this plugin writes one plate"));
        }
        self.seen.lock().unwrap().push(plates.clone());
        let mut bytes = format!("demo project, plates {plates:?}\n").into_bytes();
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

fn run(plates: Plates, files: FileMode, tag: &str) -> (Report, Vec<Vec<u32>>) {
    let seen = Arc::new(Mutex::new(vec![]));
    let scratch = shapesetter_plugin_conformance::scratch_dir(tag);
    let plugin = Plater { plates, seen: seen.clone() };
    let report = run_in_memory_with(plugin, &scratch, &Options::default().with_files(files));
    let _ = std::fs::remove_dir_all(&scratch);
    let seen = seen.lock().unwrap().clone();
    (report, seen)
}

fn names(report: &Report) -> Vec<&str> {
    report.checks.iter().map(|c| c.name.as_str()).collect()
}

fn failed(report: &Report) -> Vec<&str> {
    report.checks.iter().filter(|c| !c.passed).map(|c| c.name.as_str()).collect()
}

#[test]
fn a_multi_plate_plugin_exports_two_plates_in_both_modes() {
    for (files, tag) in [(FileMode::Path, "plates-path"), (FileMode::Inline, "plates-inline")] {
        let (report, seen) = run(Plates::Many, files, tag);
        assert!(report.passed(), "{:#?}", report.checks);
        let names = names(&report);
        assert!(names.contains(&"export demo on two plates"), "{names:?}");
        assert!(names.contains(&"export demo refuses plate 0"), "{names:?}");
        // The object with no plate went on plate 1, the other on plate 2.
        assert!(seen.contains(&vec![1, 2]), "{seen:?}");
    }
}

#[test]
fn a_one_plate_plugin_is_sent_no_plates() {
    let (report, seen) = run(Plates::One, FileMode::Path, "plates-one");
    assert!(report.passed(), "{:#?}", report.checks);
    assert!(!names(&report).iter().any(|n| n.contains("plate")), "{:?}", names(&report));
    assert!(seen.iter().flatten().all(|n| *n == 1), "{seen:?}");
}

#[test]
fn a_plugin_that_declares_plates_but_writes_one_fails() {
    let (report, _) = run(Plates::Broken, FileMode::Inline, "plates-broken");
    assert_eq!(failed(&report), ["export demo on two plates"]);
}

#[test]
fn a_plugin_that_takes_plate_zero_fails() {
    let (report, _) = run(Plates::TakesZero, FileMode::Inline, "plates-zero");
    assert_eq!(failed(&report), ["export demo refuses plate 0"]);
}
