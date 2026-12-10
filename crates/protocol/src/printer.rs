//! Reading a printer: what sign-in it needs, and what it reports about its nozzle, plate and
//! loaded filaments. Every field of a reading is optional, because printers differ in what they
//! report; nothing here names a vendor.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The manifest's `printerState`: present when the plugin answers `printerState`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PrinterStateSupport {
    /// What a host asks the user for before reading one of the plugin's printers, unless
    /// [`crate::DiscoveredPrinter::access`] says otherwise for that printer. Empty: no sign-in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub access: Vec<AccessField>,
}

/// One value a host asks the user for, such as an access code. The host draws its prompt from
/// these and stores the answers itself; the plugin never stores them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AccessField {
    /// Stable within the plugin (`accessCode`); `printerState`'s `access` is keyed by it.
    pub id: String,
    /// Shown to people (`Access code`).
    pub label: String,
    /// A sentence on where to find it, shown under the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// The value is a secret: the host masks it and keeps it in the system's secure storage.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
}

/// A value the user typed for an [`AccessField`]. It reads and writes as a plain JSON string; its
/// `Debug` form never shows it, so it can't reach a log by accident.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Secret(pub String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Secret {
        Secret(value.into())
    }

    /// The value itself, for the plugin to sign in with.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

/// `printerState`: read one printer once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PrinterStateParams {
    pub printer: PrinterTarget,
    /// The user's answers to the printer's access fields, by [`AccessField::id`]. A field left out
    /// was not answered.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub access: BTreeMap<String, Secret>,
    /// Milliseconds to wait for the printer, at most. Absent: the plugin's own default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u32>,
}

/// Which printer to read, as `discover` found it or the user entered it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PrinterTarget {
    /// The printer's own id ([`crate::DiscoveredPrinter::id`]).
    pub id: String,
    /// Its address on the local network.
    pub address: String,
    /// The [`crate::Machine::model`] it is, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PrinterStateResult {
    pub status: ReadStatus,
    /// A sentence for the user, chiefly when the status isn't `ok`. It never repeats an access value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// What the printer reported. Present when `status` is `ok`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<PrinterState>,
}

/// How a read went. Refusals are a status, not an error: the host shows each differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ReadStatus {
    /// The printer answered; `state` holds what it reported.
    Ok,
    /// An access field the printer needs was left out. The host asks the user and tries again.
    AccessRequired,
    /// The printer refused the access values given.
    AccessRefused,
    /// Nothing answered at the address within the timeout.
    Unreachable,
}

/// What a printer reported, as far as it reports it. Every field is optional.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PrinterState {
    /// The plugin's [`crate::Machine::id`] for the printer as fitted (model and nozzle), when the
    /// plugin can tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The nozzles fitted, in the printer's own order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nozzles: Vec<InstalledNozzle>,
    /// The build plate, as far as the printer knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<PlateReading>,
    /// Where filament is loaded: each feeder unit, and the external spool holder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<FilamentUnit>,
    /// The printer's firmware version, as it reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware: Option<String>,
    /// Anything else worth showing, in plain words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// One fitted nozzle.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InstalledNozzle {
    /// From 1, in the printer's own order. A single-nozzle printer reports 1.
    pub position: u32,
    /// mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter: Option<f64>,
    /// One of the machine's [`crate::Machine::nozzle_variants`] (`High Flow`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// One of the machine's [`crate::Machine::nozzle_materials`] (`Hardened steel`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}

/// The build plate a printer reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlateReading {
    /// A [`crate::Plate::id`] of the machine, when the plugin can name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Shown to people, for a plate the plugin can't name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub certainty: Certainty,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Certainty {
    /// The printer sees the plate on the bed now.
    Observed,
    /// The plate of the printer's last job: a suggestion, not a fact.
    #[default]
    LastSeen,
}

/// Somewhere filament is loaded: a feeder unit with several slots, or the external spool holder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FilamentUnit {
    /// Stable for the printer (`0`, `external`), so a later reading matches it.
    pub id: String,
    /// Shown to people (`AMS 1`, `External spool`).
    pub name: String,
    pub kind: UnitKind,
    /// Its slots, empty ones included.
    #[serde(default)]
    pub slots: Vec<UnitSlot>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum UnitKind {
    /// A unit that holds several spools and feeds one at a time.
    #[default]
    Feeder,
    /// A spool outside any unit, fed by hand.
    External,
}

/// One slot of a unit, and the filament in it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnitSlot {
    /// From 1, as the unit labels its slots.
    pub position: u32,
    /// A spool is in the slot.
    #[serde(default)]
    pub loaded: bool,
    /// The material preset the plugin matched, by preset id, for `state.machine` or the target's
    /// model. Absent when nothing matched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// How `material` was found.
    #[serde(rename = "match", default, skip_serializing_if = "Option::is_none")]
    pub matched: Option<Match>,
    /// The vendor's filament id the printer reported ([`crate::MaterialPreset::filament_id`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filament_id: Option<String>,
    /// `PLA`, `PETG`… as reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_type: Option<String>,
    /// The filament's name as reported (`PLA Basic`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    /// `#RRGGBB` or `#RRGGBBAA`; more than one for a multi-colour spool.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colours: Vec<String>,
    /// The spool's nozzle temperature range, °C.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nozzle_temperature: Option<[f64; 2]>,
    /// The spool's filament weight when full, g.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool_weight: Option<f64>,
    /// Percent of the spool left, 0–100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining: Option<f64>,
    /// The spool carries a tag the printer read, so its details are the maker's, not typed in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tagged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Match {
    /// The preset with the reported filament id.
    Exact,
    /// A generic preset of the reported material type.
    ByType,
    /// Nothing fits; `material` is absent.
    None,
}

/// `artwork`: a picture of a printer model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkParams {
    /// A [`crate::Machine::model`].
    pub machine_model: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkResult {
    /// The model's picture. Absent when the plugin has none for that model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    /// The logo of the model's maker, for a host to show beside its picture. Absent when the
    /// plugin has none (since v0.6.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<Picture>,
}

/// A picture of a printer model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    /// The picture's bytes, always inline, so a host can cache it by model.
    pub image: crate::FileRef,
    /// `image/png`, `image/jpeg` or `image/svg+xml`.
    pub media_type: String,
    /// A one-colour mark: a host may draw it in its own text colour (so a dark logo stays
    /// visible on a dark background), using only its shape. Absent or false: draw it as it is
    /// (since v0.6.0).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub monochrome: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_never_shows_in_debug_output() {
        let p = PrinterStateParams {
            printer: PrinterTarget { id: "S1".into(), address: "10.0.0.2".into(), model: None },
            access: BTreeMap::from([("code".into(), Secret::new("hunter2"))]),
            timeout_ms: None,
        };
        let debug = format!("{p:?}");
        assert!(!debug.contains("hunter2"), "{debug}");
        assert!(debug.contains("redacted"));
        // On the wire it is a plain string.
        let wire = serde_json::to_string(&p).unwrap();
        assert_eq!(wire, r#"{"printer":{"id":"S1","address":"10.0.0.2"},"access":{"code":"hunter2"}}"#);
        assert_eq!(serde_json::from_str::<PrinterStateParams>(&wire).unwrap(), p);
    }

    #[test]
    fn payloads_from_v0_4_0_are_unchanged() {
        let printer =
            r#"{"id":"S","name":"Shop","model":"P","reportedModel":"N7","address":"10.0.0.2","notes":["LAN only"]}"#;
        let p: crate::DiscoveredPrinter = serde_json::from_str(printer).unwrap();
        assert_eq!((p.account, p.access.clone()), (false, None));
        assert_eq!(serde_json::to_string(&p).unwrap(), printer);

        let machine = r#"{"id":"m","name":"M","vendor":"V","model":"P","nozzleDiameter":0.4,"nozzleVariants":["Standard"],"buildVolume":[1.0,1.0,1.0],"printableArea":[[0.0,0.0],[1.0,0.0],[1.0,1.0]],"plates":[{"id":"pei","name":"PEI"}],"filamentSlots":1,"enclosed":false,"layerHeight":{"min":0.1,"max":0.3}}"#;
        let m: crate::Machine = serde_json::from_str(machine).unwrap();
        assert!(m.nozzle_materials.is_empty());
        assert_eq!(serde_json::to_string(&m).unwrap(), machine);

        let presets = r#"{"machine":"m"}"#;
        let p: crate::PresetsParams = serde_json::from_str(presets).unwrap();
        assert_eq!(p.plate, None);
        assert_eq!(serde_json::to_string(&p).unwrap(), presets);
    }

    #[test]
    fn a_reading_round_trips_and_leaves_out_what_it_lacks() {
        let wire = r##"{"status":"ok","state":{"machine":"m","nozzles":[{"position":1,"diameter":0.4,"variant":"High Flow"}],"plate":{"id":"pei","certainty":"lastSeen"},"units":[{"id":"0","name":"Unit 1","kind":"feeder","slots":[{"position":1,"loaded":true,"material":"pla","match":"exact","filamentId":"F1","colours":["#FF0000"],"remaining":80.0,"tagged":true},{"position":2,"loaded":false}]},{"id":"external","name":"External spool","kind":"external","slots":[{"position":1,"loaded":true,"match":"none","materialType":"PETG"}]}]}}"##;
        let r: PrinterStateResult = serde_json::from_str(wire).unwrap();
        let state = r.state.as_ref().unwrap();
        assert_eq!(state.units[0].slots[0].matched, Some(Match::Exact));
        assert_eq!(state.units[1].kind, UnitKind::External);
        assert_eq!(serde_json::to_string(&r).unwrap(), wire);
        let refused: PrinterStateResult = serde_json::from_str(r#"{"status":"accessRefused"}"#).unwrap();
        assert_eq!((refused.status, refused.state), (ReadStatus::AccessRefused, None));
    }

    #[test]
    fn artwork_keeps_a_v0_5_answer_and_carries_a_monochrome_logo() {
        let old = r#"{"picture":{"image":{"base64":"AA=="},"mediaType":"image/png"}}"#;
        let r: ArtworkResult = serde_json::from_str(old).unwrap();
        assert_eq!((r.logo.as_ref(), r.picture.as_ref().unwrap().monochrome), (None, false));
        assert_eq!(serde_json::to_string(&r).unwrap(), old);
        let new = r#"{"picture":{"image":{"base64":"AA=="},"mediaType":"image/png"},"logo":{"image":{"base64":"AA=="},"mediaType":"image/svg+xml","monochrome":true}}"#;
        let r: ArtworkResult = serde_json::from_str(new).unwrap();
        assert!(r.logo.as_ref().unwrap().monochrome);
        assert_eq!(serde_json::to_string(&r).unwrap(), new);
    }
}
