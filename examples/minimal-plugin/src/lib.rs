//! The example plugin as a library, so tests can run it in memory. `main.rs` serves it over stdio.

use shapestudio_protocol::serve::{Answer, Plugin};
use shapestudio_protocol::{Capability, Machine, MachinesResult, Manifest, Plate, Range};

pub struct Minimal;

impl Plugin for Minimal {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "minimal".into(),
            name: "Minimal example".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            licence: "MIT OR Apache-2.0".into(),
            source: "https://github.com/Nearly-Done/shape-studio-plugin-protocol".into(),
            protocols: vec![1],
            capabilities: vec![Capability::Machines],
            export_formats: vec![],
            // Later optional fields keep their defaults, so a new protocol tag needs no change here.
            ..Default::default()
        }
    }

    fn machines(&mut self) -> Answer<MachinesResult> {
        Ok(MachinesResult {
            machines: vec![Machine {
                id: "cube-200".into(),
                name: "Example Cube 200, 0.4 nozzle".into(),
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
}
