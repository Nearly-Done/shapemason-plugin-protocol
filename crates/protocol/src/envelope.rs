//! The request and response envelopes: one JSON object per line.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::methods::{
    AddPresetPackParams, DiscoverParams, ExportParams, ImportParams, MachineParams, PresetsParams, PurgeParams,
};
use crate::printer::{ArtworkParams, PrinterStateParams};

/// One request from the app to a plugin.
///
/// ```json
/// {"protocol":1,"id":3,"method":"presets","params":{"machine":"bambu-p2s-0.4"}}
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Request {
    /// The protocol version the app speaks ([`crate::PROTOCOL_VERSION`]).
    pub protocol: u32,
    /// Chosen by the app; the response carries it back.
    pub id: u64,
    #[serde(flatten)]
    pub call: Call,
}

/// What is asked, and its parameters. Every method takes a `params` object, empty when it has none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "method", content = "params", rename_all = "camelCase")]
pub enum Call {
    /// Who the plugin is and what it can do. Every plugin answers it. Returns [`crate::Manifest`].
    Manifest(Empty),
    /// The printers the plugin knows. Returns [`crate::MachinesResult`].
    Machines(Empty),
    /// The process and material presets for one machine. Returns [`crate::PresetsResult`].
    Presets(PresetsParams),
    /// How catalogue settings map onto the slicer's own. Returns [`crate::SettingMapResult`].
    SettingMap(MachineParams),
    /// Purge volumes between the job's materials. Returns [`crate::PurgeResult`].
    Purge(PurgeParams),
    /// A project file from a job. Returns [`crate::ExportResult`].
    Export(Box<ExportParams>),
    /// A project file read back into a job. Returns [`crate::ImportResult`].
    Import(ImportParams),
    /// Printers on the local network (capability `discovery`). Returns [`crate::DiscoverResult`].
    Discover(DiscoverParams),
    /// The preset pack the plugin needs for a machine (manifest field `presetPacks`). Returns
    /// [`crate::PresetPackResult`].
    PresetPack(MachineParams),
    /// Hand the plugin a pack it asked for (manifest field `presetPacks`). Returns an empty object.
    AddPresetPack(AddPresetPackParams),
    /// Read one printer's nozzle, plate and loaded filaments (manifest field `printerState`).
    /// Returns [`crate::PrinterStateResult`].
    PrinterState(PrinterStateParams),
    /// A picture of a printer model (manifest field `artwork`). Returns [`crate::ArtworkResult`].
    Artwork(ArtworkParams),
}

impl Call {
    /// The method's name as it is written on the wire.
    pub fn method(&self) -> &'static str {
        match self {
            Call::Manifest(_) => "manifest",
            Call::Machines(_) => "machines",
            Call::Presets(_) => "presets",
            Call::SettingMap(_) => "settingMap",
            Call::Purge(_) => "purge",
            Call::Export(_) => "export",
            Call::Import(_) => "import",
            Call::Discover(_) => "discover",
            Call::PresetPack(_) => "presetPack",
            Call::AddPresetPack(_) => "addPresetPack",
            Call::PrinterState(_) => "printerState",
            Call::Artwork(_) => "artwork",
        }
    }
}

/// An empty `params` object.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

/// One response from a plugin: `result` on success, `error` otherwise, never both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Response {
    /// The request's id.
    pub id: u64,
    /// The method's result, shaped by the method (see [`Call`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
}

impl Response {
    pub fn ok(id: u64, result: impl Serialize) -> Response {
        match serde_json::to_value(result) {
            Ok(v) => Response { id, result: Some(v), error: None },
            Err(e) => Response::err(id, ErrorCode::Internal, format!("result did not serialise: {e}")),
        }
    }

    pub fn err(id: u64, code: ErrorCode, message: impl Into<String>) -> Response {
        Response { id, result: None, error: Some(ErrorBody { code, message: message.into() }) }
    }
}

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ErrorBody {
    pub code: ErrorCode,
    /// A sentence for the user, in plain words.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// The line was not a request this protocol defines.
    InvalidRequest,
    /// The request asked for a protocol version the plugin doesn't speak.
    UnsupportedProtocol,
    /// The plugin doesn't offer this method (it is not in its manifest's capabilities).
    UnsupportedMethod,
    /// The parameters name something the plugin doesn't know, or break a rule.
    InvalidParams,
    /// The plugin failed.
    Internal,
}
