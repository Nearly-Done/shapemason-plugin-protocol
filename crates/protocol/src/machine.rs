//! The machine profile: one printer with one nozzle, and what it can do.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One printer and nozzle. Everything the app shows or checks about the machine reads this.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    /// Stable within the plugin (`Bambu Lab P2S 0.4 nozzle`).
    pub id: String,
    /// Shown to people.
    pub name: String,
    pub vendor: String,
    /// The printer model without the nozzle (`P2S`), to group nozzles in a picker.
    pub model: String,
    /// mm.
    pub nozzle_diameter: f64,
    /// Nozzle flow variants the machine takes (`Standard`, `High Flow`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nozzle_variants: Vec<String>,
    /// Nozzle materials the machine takes (`Stainless steel`, `Hardened steel`), so a host can name
    /// what a printer reports fitted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nozzle_materials: Vec<String>,
    /// Width, depth, height in mm.
    pub build_volume: [f64; 3],
    /// The printable area's outline on the bed, in mm, counter-clockwise.
    pub printable_area: Vec<[f64; 2]>,
    /// Build plates it takes; the first is the default.
    pub plates: Vec<Plate>,
    /// How many filaments it can load at once (1 without a changer).
    pub filament_slots: u32,
    /// Whether the print chamber is closed.
    pub enclosed: bool,
    /// °C.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_nozzle_temperature: Option<f64>,
    /// The layer heights this nozzle allows, mm.
    pub layer_height: Range,
    /// The process preset to start from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_process: Option<String>,
    /// Material presets the machine starts with, one per slot to fill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_materials: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Plate {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}
