//! The smallest Shape Setter plugin: a manifest and one made-up printer. Copy it to start your own.
//!
//! Try it from a terminal:
//!
//! ```sh
//! echo '{"protocol":1,"id":1,"method":"machines","params":{}}' | cargo run -q -p shapesetter-plugin-minimal
//! ```

use shapesetter_protocol::serve::{Answer, Plugin, serve_stdio};
use shapesetter_protocol::{Capability, Machine, MachinesResult, Manifest, Plate, Range};

struct Minimal;

impl Plugin for Minimal {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "minimal".into(),
            name: "Minimal example".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            licence: "MIT OR Apache-2.0".into(),
            source: "https://github.com/Nearly-Done/shapesetter-plugin-protocol".into(),
            protocols: vec![1],
            capabilities: vec![Capability::Machines],
            export_formats: vec![],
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

fn main() -> std::io::Result<()> {
    serve_stdio(&mut Minimal)
}
