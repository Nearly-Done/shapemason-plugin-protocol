//! The job file: what the app hands a plugin to export. It is the only contract between them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A print job: a machine, base presets, objects, and a list of changes against the presets.
///
/// Settings are named by Shape Setter catalogue id (`walls.count`), never by a slicer's own key: the
/// plugin maps them (its `settingMap` says how).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    /// [`crate::JOB_SCHEMA`].
    pub schema: u32,
    #[serde(default)]
    pub title: String,
    pub machine: JobMachine,
    pub presets: JobPresets,
    #[serde(default)]
    pub objects: Vec<JobObject>,
    #[serde(default)]
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobMachine {
    /// The plugin's manifest id (`bambu`).
    pub plugin: String,
    /// The plugin's machine id.
    pub id: String,
    /// The plate id; the machine's first plate when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<String>,
    /// The nozzle's flow variant, one of the machine's `nozzleVariants`. Absent: the machine's
    /// first, as before this field existed. A plugin refuses one the machine doesn't list with
    /// `invalidParams`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nozzle_variant: Option<String>,
    /// The loaded filaments, slot 1 first.
    pub slots: Vec<Slot>,
}

/// One loaded filament.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    /// The material preset id.
    pub material: String,
    /// `#RRGGBB` or `#RRGGBBAA`.
    pub colour: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobPresets {
    /// The process preset id.
    pub process: String,
}

/// One object in the job, on one of its plates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobObject {
    /// Stable within the job; changes scoped to the object name it.
    pub id: String,
    pub name: String,
    /// The key of its mesh in the request's `files`: binary STL, in mm, resting on Z = 0 and
    /// centred on X/Y = 0.
    pub mesh: String,
    /// The filament slot it prints with, from 1.
    pub slot: u32,
    /// Which plate of the project it goes on, from 1. Absent: plate 1, so a job written before
    /// plates were numbered means what it did. This numbers the project's plates; it is not the
    /// build plate type, which is [`JobMachine::plate`]. Shape Setter sends a plate above 1 only to a
    /// plugin whose manifest sets `multiPlate`; such a plugin refuses `0` with `invalidParams`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<u32>,
    /// Where it sits on the bed: X and Y of its centre in mm, in its plate's coordinates. Absent:
    /// the plugin lays out that plate's unplaced objects in a row across the middle of the plate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    /// Turn about Z, degrees, counter-clockwise from above.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation_z: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// One setting changed from the base presets, at a scope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Catalogue id (`infill.density`).
    pub setting: String,
    pub scope: Scope,
    /// Number, string or boolean, as the catalogue entry's type says. Percentages are numbers (25).
    pub value: Value,
    pub by: Author,
    /// One sentence on why, shown to people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Where a change applies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Scope {
    /// The whole job.
    Global,
    /// One filament slot, from 1.
    Slot { slot: u32 },
    /// One object, by [`JobObject::id`].
    Object { object: String },
    /// One object between two heights, mm from its base.
    HeightRange { object: String, min_z: f64, max_z: f64 },
}

/// Who made a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Author {
    User,
    Claude,
    Rules,
    Import,
}

#[cfg(test)]
mod plate_tests {
    use super::*;

    const V0_3_0: &str = r##"{"schema":1,"title":"T","machine":{"plugin":"p","id":"m","slots":[{"material":"pla","colour":"#FF0000"}]},"presets":{"process":"standard"},"objects":[{"id":"a","name":"A","mesh":"a","slot":1,"position":[10.0,20.0]}],"changes":[]}"##;

    #[test]
    fn a_v0_3_0_job_is_unchanged() {
        let job: Job = serde_json::from_str(V0_3_0).unwrap();
        assert_eq!(job.objects[0].plate, None);
        assert_eq!(serde_json::to_string(&job).unwrap(), V0_3_0);
    }

    #[test]
    fn a_job_with_plates_round_trips() {
        let text = V0_3_0.replace(r#""slot":1,"position""#, r#""slot":1,"plate":2,"position""#);
        let job: Job = serde_json::from_str(&text).unwrap();
        assert_eq!(job.objects[0].plate, Some(2));
        assert_eq!(serde_json::to_string(&job).unwrap(), text);
    }

    #[test]
    fn a_nozzle_variant_is_optional_and_round_trips() {
        let job: Job = serde_json::from_str(V0_3_0).unwrap();
        assert_eq!(job.machine.nozzle_variant, None);
        let text = V0_3_0.replace(r#""id":"m","#, r#""id":"m","nozzleVariant":"High Flow","#);
        let job: Job = serde_json::from_str(&text).unwrap();
        assert_eq!(job.machine.nozzle_variant.as_deref(), Some("High Flow"));
        assert_eq!(serde_json::to_string(&job).unwrap(), text);
    }

    #[test]
    fn the_schema_leaves_plate_optional() {
        let schema = serde_json::to_value(schemars::schema_for!(Job)).unwrap();
        let object = &schema["$defs"]["JobObject"];
        assert!(object["properties"].get("plate").is_some(), "{object}");
        assert!(!object["required"].as_array().unwrap().iter().any(|r| r == "plate"));
    }
}
