//! Preset packs in the conformance checks: a plugin that asks the host for a pack and gets it.

use std::collections::BTreeMap;

use shapesetter_plugin_conformance::{FileMode, Options, Report, run_in_memory_with, scratch_dir};
use shapesetter_protocol::envelope::Empty;
use shapesetter_protocol::serve::{Answer, Plugin, invalid};
use shapesetter_protocol::*;

const PACK: &[u8] = b"cube-200 presets, release 1";

/// A plugin whose presets live in a pack. Without it, `presets` and `export` answer `internal`,
/// unless the plugin fetches packs itself, which here means it behaves as if it had fetched one.
struct Packed {
    fetches: bool,
    have: bool,
}

impl Packed {
    fn new(fetches: bool) -> Packed {
        Packed { fetches, have: false }
    }

    fn ready(&self) -> Answer<()> {
        if self.have || self.fetches { Ok(()) } else { Err((ErrorCode::Internal, "The presets aren't loaded.".into())) }
    }
}

impl Plugin for Packed {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(serde_json::json!({
            "id": "packed",
            "name": "Packed",
            "version": "0.0.0",
            "licence": "MIT OR Apache-2.0",
            "source": "https://example.com/packed",
            "protocols": [1],
            "capabilities": ["machines", "presets", "export"],
            "exportFormats": [{ "id": "demo", "name": "Demo project", "extension": "demo" }],
            "presetPacks": { "fetches": self.fetches },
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
        self.ready()?;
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
        self.ready()?;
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

    fn preset_pack(&mut self, p: MachineParams) -> Answer<PresetPackResult> {
        if p.machine != "cube-200" {
            return Err(invalid("no such machine"));
        }
        let needed = (!self.have).then(|| PackRef {
            id: "1/cube-200".into(),
            path: "presets/1/cube-200.json".into(),
            bytes: Some(PACK.len() as u64),
        });
        Ok(PresetPackResult { needed })
    }

    fn add_preset_pack(&mut self, p: AddPresetPackParams) -> Answer<Empty> {
        if p.id != "1/cube-200" || self.have {
            return Err(invalid(format!("no pack {} was asked for", p.id.escape_debug())));
        }
        if p.file.read().map_err(invalid)? != PACK {
            return Err(invalid("not a pack of release 1"));
        }
        self.have = true;
        Ok(Empty {})
    }
}

fn run(plugin: Packed, tag: &str, options: &Options) -> Report {
    let scratch = scratch_dir(tag);
    let report = run_in_memory_with(plugin, &scratch, options);
    let _ = std::fs::remove_dir_all(&scratch);
    report
}

fn supplying(files: FileMode) -> Options {
    Options::default().with_files(files).with_packs(|r| (r.id == "1/cube-200").then(|| PACK.to_vec()))
}

fn names(report: &Report) -> Vec<&str> {
    report.checks.iter().map(|c| c.name.as_str()).collect()
}

#[test]
fn a_plugin_that_asks_for_a_pack_receives_it_in_both_file_modes() {
    for (files, tag) in [(FileMode::Path, "packs-path"), (FileMode::Inline, "packs-inline")] {
        let report = run(Packed::new(false), tag, &supplying(files));
        assert!(report.passed(), "{files:?}: {:#?}", report.checks);
        let n = names(&report);
        for want in ["presetPack", "addPresetPack", "presetPack after addPresetPack", "refuses an unrequested pack"] {
            assert!(n.contains(&want), "{n:?}");
        }
        assert!(n.contains(&"presets"), "{n:?}");
    }
}

#[test]
fn packs_can_come_from_a_directory() {
    let dir = scratch_dir("packs-dir-source");
    std::fs::create_dir_all(dir.join("presets/1")).unwrap();
    std::fs::write(dir.join("presets/1/cube-200.json"), PACK).unwrap();
    let report = run(Packed::new(false), "packs-dir", &Options::default().with_pack_dir(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(report.passed(), "{:#?}", report.checks);
}

#[test]
fn a_plugin_that_needs_a_pack_fails_without_a_source() {
    let report = run(Packed::new(false), "packs-none", &Options::default());
    assert!(!report.passed());
    assert!(report.checks.iter().any(|c| !c.passed && c.detail.contains("needs a preset pack from the host")));
}

#[test]
fn a_plugin_that_fetches_passes_without_a_source() {
    let report = run(Packed::new(true), "packs-fetch", &Options::default());
    assert!(report.passed(), "{:#?}", report.checks);
    assert!(report.checks.iter().any(|c| c.name == "addPresetPack" && c.detail == "left to the plugin to fetch"));
}

#[test]
fn a_pack_the_plugin_refuses_fails_the_checks() {
    let options = Options::default().with_packs(|_| Some(b"another release".to_vec()));
    let report = run(Packed::new(false), "packs-bad", &options);
    assert!(!report.passed());
    assert!(report.checks.iter().any(|c| c.name == "addPresetPack" && !c.passed));
}

#[test]
fn a_plugin_that_takes_any_pack_fails() {
    struct Greedy(Packed);
    impl Plugin for Greedy {
        fn manifest(&self) -> Manifest {
            self.0.manifest()
        }
        fn machines(&mut self) -> Answer<MachinesResult> {
            self.0.machines()
        }
        fn presets(&mut self, p: PresetsParams) -> Answer<PresetsResult> {
            self.0.presets(p)
        }
        fn export(&mut self, p: ExportParams) -> Answer<ExportResult> {
            self.0.export(p)
        }
        fn preset_pack(&mut self, p: MachineParams) -> Answer<PresetPackResult> {
            self.0.preset_pack(p)
        }
        fn add_preset_pack(&mut self, _p: AddPresetPackParams) -> Answer<Empty> {
            self.0.have = true;
            Ok(Empty {})
        }
    }
    let scratch = scratch_dir("packs-greedy");
    let report = run_in_memory_with(Greedy(Packed::new(false)), &scratch, &supplying(FileMode::Inline));
    assert!(!report.passed());
    assert!(report.checks.iter().any(|c| c.name == "refuses an unrequested pack" && !c.passed));
}

#[test]
fn a_plugin_without_preset_packs_is_not_asked_about_them() {
    // The v0.2.0-style example never hears presetPack, and a pack source changes nothing for it.
    let scratch = scratch_dir("packs-minimal");
    let report = run_in_memory_with(shapesetter_plugin_minimal::Minimal, &scratch, &supplying(FileMode::Path));
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(report.passed(), "{:#?}", report.checks);
    assert!(!names(&report).iter().any(|n| n.contains("Pack") || n.contains("pack")), "{:#?}", report.checks);
}
