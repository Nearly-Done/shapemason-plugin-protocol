//! Each method's parameters and result.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::files::FileRef;
use crate::job::{Job, Slot};
use crate::machine::Machine;

/// `settingMap` and `presetPack` take the machine they are about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MachineParams {
    pub machine: String,
}

/// `presets`: the machine, and the build plate, so per-filament plate temperatures fit it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PresetsParams {
    pub machine: String,
    /// A [`crate::Plate::id`] of the machine. Absent: its first plate, as before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<String>,
}

/// `machines`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MachinesResult {
    pub machines: Vec<Machine>,
}

/// `presets`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PresetsResult {
    pub process: Vec<ProcessPreset>,
    pub materials: Vec<MaterialPreset>,
}

/// A quality preset (layer height, speeds, walls…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProcessPreset {
    pub id: String,
    pub name: String,
    /// Its values for the catalogue settings the plugin maps, by catalogue id.
    pub values: BTreeMap<String, Value>,
}

/// A filament preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MaterialPreset {
    pub id: String,
    pub name: String,
    /// `PLA`, `PETG`, `TPU`…
    pub material: String,
    pub vendor: String,
    /// The vendor's own filament id where it has one (Bambu's `GFA00`), which printers report for
    /// loaded spools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filament_id: Option<String>,
    /// A filament made to print supports.
    #[serde(default)]
    pub support: bool,
    /// Nozzle temperature range, °C.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nozzle_temperature: Option<[f64; 2]>,
    pub values: BTreeMap<String, Value>,
}

/// `settingMap`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingMapResult {
    pub settings: Vec<SettingMapping>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingMapping {
    /// Catalogue id.
    pub id: String,
    /// The slicer's keys it writes. Empty when the slicer can't express it.
    pub keys: Vec<String>,
    /// The scopes the slicer accepts it at (`global`, `slot`, `object`, `heightRange`).
    pub scopes: Vec<String>,
    /// Allowed values for a choice, when the slicer offers fewer than the catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `purge`: the filaments in the order of the job's slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PurgeParams {
    pub machine: String,
    pub slots: Vec<Slot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PurgeResult {
    /// mm³ purged changing from row's slot to column's slot; 0 on the diagonal.
    pub matrix: Vec<Vec<f64>>,
}

/// `export`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportParams {
    pub job: Job,
    /// The meshes the job's objects name, by key. A web host sends each inline, never as a path.
    #[serde(default)]
    pub files: BTreeMap<String, FileRef>,
    /// A format id from the manifest's `exportFormats`.
    pub format: String,
    /// Where to write the project. Absent: return it inline. A web host never gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// The installed version of the slicer that will open it, so the file names the version the slicer
    /// expects. Shape Setter fills it from the first slicer in the manifest's `slicers` that is
    /// installed and opens `format`, read as that slicer's `versionKey` says. Absent when none is
    /// found or the host can't look (the web). The plugin checks it and ignores one it can't use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slicer_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub file: FileRef,
    /// Things the user should know: a setting the slicer can't take, an object off the plate.
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// `discover`: how long to listen, at most.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverParams {
    /// Milliseconds to listen before answering. Absent: the plugin's own default (a few seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverResult {
    /// The printers that answered, each once.
    pub printers: Vec<DiscoveredPrinter>,
}

/// A printer found on the local network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredPrinter {
    /// The printer's own stable id (a serial number), so the app can remember it.
    pub id: String,
    /// The name its owner gave it.
    pub name: String,
    /// The [`Machine::model`] it is, when the plugin knows the model. The nozzle isn't reported, so
    /// the app asks or remembers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The model as the printer reports it (`N7`), for a model the plugin doesn't know.
    pub reported_model: String,
    /// Its IP address on the local network.
    pub address: String,
    /// Things worth showing next to it: `LAN only`, `In use`…
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The printer is tied to an online account, so the host can say so without reading `notes`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub account: bool,
    /// What reading this printer needs, when it differs from the manifest's
    /// `printerState.access`. Absent: the manifest's fields apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Vec<crate::printer::AccessField>>,
}

/// `import`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportParams {
    pub file: FileRef,
    /// A directory to write the meshes into. Absent: return them inline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh_dir: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub job: Job,
    pub files: BTreeMap<String, FileRef>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// `presetPack`: the pack the plugin needs before it can answer for a machine.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PresetPackResult {
    /// The pack the plugin needs before it can answer `presets`, `settingMap`, `purge` or `export`
    /// for the machine. Absent when it needs none, or already has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needed: Option<PackRef>,
}

/// A preset pack a plugin names: what to supply, and where it lives among the plugin's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackRef {
    /// A stable id naming the pack and its content (`02.09.02.62/bambu-lab-p2s`). New content gets a
    /// new id, so a host can cache a pack by id for good.
    pub id: String,
    /// Where the pack is among the plugin's published files, relative
    /// (`presets/02.09.02.62/bambu-lab-p2s.json`), for a host that serves or bundles them.
    pub path: String,
    /// The pack's size in bytes, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

/// `addPresetPack`: a pack the plugin asked for, as the plugin published it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddPresetPackParams {
    /// The [`PackRef::id`] the plugin gave.
    pub id: String,
    /// The pack's bytes: a path natively, inline as base64 on the web.
    pub file: FileRef,
}
