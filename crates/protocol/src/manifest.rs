//! Who a plugin is and what it can do.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The answer to `manifest`. The app lists each plugin's licence and source in its About window.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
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
    /// `export` writes a project with more than one plate, putting each object on the plate its
    /// `plate` names. Absent or false: the plugin writes one plate, and Shape Setter sends it no
    /// object on a plate above 1.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multi_plate: bool,
    /// The slicers its exported projects open in, in the order Shape Setter tries them: it uses the
    /// first one that is installed and opens the export's format. Absent: the plugin names none, and
    /// the host decides how to open a project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slicers: Vec<Slicer>,
    /// Present when the plugin needs preset packs and a host may supply them: the host then calls
    /// `presetPack` and `addPresetPack`. Absent: the plugin has no packs to ask for, and a host
    /// never calls those methods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset_packs: Option<PresetPacks>,
    /// Present when the plugin reads printers: the host may then call `printerState`. It says what
    /// sign-in the plugin's printers need. Absent: a host never calls `printerState`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printer_state: Option<crate::printer::PrinterStateSupport>,
    /// The plugin answers `artwork` with a picture of each of its printer models. Absent or false:
    /// a host never calls `artwork`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artwork: bool,
}

/// How a plugin gets the preset packs it needs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PresetPacks {
    /// The plugin can fetch a pack itself, from wherever its host pointed it at start (outside the
    /// protocol), when the host hasn't supplied it. Absent or false: the plugin needs the host to
    /// supply every pack, and answers `internal` for a request whose pack it doesn't have.
    #[serde(default)]
    pub fetches: bool,
}

/// One method a plugin may offer. This list is closed: a host on an older tag can't read a value
/// added later, so methods added since v0.4.0 are offered through optional manifest fields instead
/// (`presetPacks`, `printerState`, `artwork`).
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

/// A slicer that opens the projects `export` writes, and how a host finds it. Everything specific to
/// one slicer lives in its plugin: a host looks for the app as described here and knows nothing
/// else about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Slicer {
    /// Shown to people (`Bambu Studio`).
    pub name: String,
    /// The export formats it opens, by id from the manifest's `exportFormats`.
    pub formats: Vec<String>,
    /// How to find it on macOS. A slicer needs a platform block naming an app to be found; more
    /// platforms can be added later as further optional fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macos: Option<MacosApp>,
}

/// Where a host looks for a slicer's app on macOS, and where it reads the installed version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MacosApp {
    /// Bundle identifiers to look for (`com.bambulab.bambu-studio`). At least one of `bundleIds` and
    /// `appNames` must be given.
    #[serde(default)]
    pub bundle_ids: Vec<String>,
    /// App bundle names to look for in `/Applications` and `~/Applications` (`BambuStudio.app`).
    #[serde(default)]
    pub app_names: Vec<String>,
    /// The `Info.plist` key the installed version is read from. Absent: `CFBundleShortVersionString`.
    /// The host passes the string as read, as `slicerVersion` in `export`. The plugin checks it and
    /// ignores one it can't use: Shape Setter's Bambu plugin, for one, only takes four dotted parts
    /// starting with `0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_key: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Manifest {
        Manifest {
            id: "x".into(),
            name: "X".into(),
            version: "0.0.0".into(),
            licence: "MIT".into(),
            source: "-".into(),
            protocols: vec![1],
            capabilities: vec![Capability::Export],
            export_formats: vec![ExportFormat { id: "f".into(), name: "F".into(), extension: "f".into() }],
            ..Default::default()
        }
    }

    #[test]
    fn manifest_without_slicers_stays_valid() {
        let m = base();
        let v = serde_json::to_value(&m).unwrap();
        assert!(v.get("slicers").is_none());
        assert_eq!(serde_json::from_value::<Manifest>(v).unwrap(), m);
        let schema = serde_json::to_value(schemars::schema_for!(Manifest)).unwrap();
        let required = schema["required"].as_array().unwrap();
        assert!(!required.iter().any(|r| r == "slicers"));
        assert!(schema["properties"].get("slicers").is_some());
    }

    #[test]
    fn manifest_multi_plate_is_optional_and_round_trips() {
        let old = r#"{"id":"x","name":"X","version":"0.0.0","licence":"MIT","source":"-","protocols":[1],"capabilities":["machines"]}"#;
        let m: Manifest = serde_json::from_str(old).unwrap();
        assert!(!m.multi_plate);
        assert_eq!(serde_json::to_string(&m).unwrap(), old);
        let new = old.replace("]}", r#"],"multiPlate":true}"#);
        let m: Manifest = serde_json::from_str(&new).unwrap();
        assert!(m.multi_plate);
        assert_eq!(serde_json::to_string(&m).unwrap(), new);
    }

    #[test]
    fn manifest_preset_packs_is_optional_and_round_trips() {
        let old = r#"{"id":"x","name":"X","version":"0.0.0","licence":"MIT","source":"-","protocols":[1],"capabilities":["machines"]}"#;
        let m: Manifest = serde_json::from_str(old).unwrap();
        assert_eq!(m.preset_packs, None);
        assert!(serde_json::to_value(&m).unwrap().get("presetPacks").is_none());
        let new = old.replace("}", r#","presetPacks":{"fetches":true}}"#);
        let m: Manifest = serde_json::from_str(&new).unwrap();
        assert_eq!(m.preset_packs, Some(PresetPacks { fetches: true }));
        assert_eq!(serde_json::to_value(&m).unwrap(), serde_json::from_str::<serde_json::Value>(&new).unwrap());
        // `fetches` defaults to false.
        let m: Manifest = serde_json::from_str(&old.replace("}", r#","presetPacks":{}}"#)).unwrap();
        assert_eq!(m.preset_packs, Some(PresetPacks { fetches: false }));
    }

    #[test]
    fn manifest_printer_state_and_artwork_are_optional_and_round_trip() {
        let old = r#"{"id":"x","name":"X","version":"0.0.0","licence":"MIT","source":"-","protocols":[1],"capabilities":["machines"]}"#;
        let m: Manifest = serde_json::from_str(old).unwrap();
        assert_eq!((m.printer_state.clone(), m.artwork), (None, false));
        assert_eq!(serde_json::to_string(&m).unwrap(), old);
        let new = old.replace(
            "]}",
            r#"],"printerState":{"access":[{"id":"code","label":"Access code","hint":"On the printer's screen.","secret":true}]},"artwork":true}"#,
        );
        let m: Manifest = serde_json::from_str(&new).unwrap();
        assert!(m.artwork);
        assert!(m.printer_state.as_ref().unwrap().access[0].secret);
        assert_eq!(serde_json::to_string(&m).unwrap(), new);
        // A plugin whose printers need no sign-in.
        let m: Manifest = serde_json::from_str(&old.replace("]}", r#"],"printerState":{}}"#)).unwrap();
        assert!(m.printer_state.unwrap().access.is_empty());
    }

    #[test]
    fn manifest_with_slicers_round_trips() {
        let wire = r#"{"id":"x","name":"X","version":"0.0.0","licence":"MIT","source":"-","protocols":[1],"capabilities":["export"],"exportFormats":[{"id":"f","name":"F","extension":"f"}],"slicers":[{"name":"Bambu Studio","formats":["f"],"macos":{"bundleIds":["com.bambulab.bambu-studio"],"appNames":["BambuStudio.app"],"versionKey":"CFBundleShortVersionString"}}]}"#;
        let m: Manifest = serde_json::from_str(wire).unwrap();
        assert_eq!(m.slicers.len(), 1);
        assert_eq!(m.slicers[0].macos.as_ref().unwrap().app_names, ["BambuStudio.app"]);
        let back = serde_json::to_value(&m).unwrap();
        assert_eq!(back, serde_json::from_str::<serde_json::Value>(wire).unwrap());
        // `versionKey` and a platform block are optional.
        let s: Slicer = serde_json::from_str(r#"{"name":"S","formats":["f"],"macos":{"appNames":["S.app"]}}"#).unwrap();
        assert_eq!(s.macos.unwrap().version_key, None);
    }
}
