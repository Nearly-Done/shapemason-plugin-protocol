//! Who a plugin is and what it can do.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The answer to `manifest`. The app lists each plugin's licence and source in its About window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// A short, stable id: lower-case letters, digits and `-` (`bambu`). Jobs name their plugin by it.
    pub id: String,
    /// The name shown to people (`Bambu Lab`).
    pub name: String,
    /// The plugin's own version (semver).
    pub version: String,
    /// SPDX licence expression (`AGPL-3.0-only`).
    pub licence: String,
    /// Where its source can be had.
    pub source: String,
    /// The protocol versions it speaks.
    pub protocols: Vec<u32>,
    /// The methods it answers beyond `manifest`.
    pub capabilities: Vec<Capability>,
    /// The project formats `export` can write, by id (`bambu-3mf`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub export_formats: Vec<ExportFormat>,
}

/// One method a plugin may offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Capability {
    Machines,
    Presets,
    SettingMap,
    Purge,
    Export,
    Import,
    Discovery,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportFormat {
    pub id: String,
    /// Shown to people (`Bambu Studio project`).
    pub name: String,
    /// The file extension, without the dot.
    pub extension: String,
}
