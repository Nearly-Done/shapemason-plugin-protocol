//! The job file: what the app hands a plugin to export. It is the only contract between them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A print job: a machine, base presets, models, and a list of changes against the presets.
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
    pub models: Vec<JobModel>,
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

/// One model in the job, on one of its plates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobModel {
    /// Stable within the job; changes scoped to the model name it.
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
    /// the plugin lays out that plate's unplaced models in a row across the middle of the plate.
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
    /// The whole project: every model on every plate.
    Project,
    /// One filament slot, from 1.
    Slot { slot: u32 },
    /// One model, by [`JobModel::id`].
    Model { model: String },
    /// One model between two heights, mm from its base.
    HeightRange { model: String, min_z: f64, max_z: f64 },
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

    const JOB: &str = r##"{"schema":1,"title":"T","machine":{"plugin":"p","id":"m","slots":[{"material":"pla","colour":"#FF0000"}]},"presets":{"process":"standard"},"models":[{"id":"a","name":"A","mesh":"a","slot":1,"position":[10.0,20.0]}],"changes":[]}"##;

    #[test]
    fn a_job_without_plates_round_trips() {
        let job: Job = serde_json::from_str(JOB).unwrap();
        assert_eq!(job.models[0].plate, None);
        assert_eq!(serde_json::to_string(&job).unwrap(), JOB);
    }

    #[test]
    fn a_job_with_plates_round_trips() {
        let text = JOB.replace(r#""slot":1,"position""#, r#""slot":1,"plate":2,"position""#);
        let job: Job = serde_json::from_str(&text).unwrap();
        assert_eq!(job.models[0].plate, Some(2));
        assert_eq!(serde_json::to_string(&job).unwrap(), text);
    }

    #[test]
    fn a_nozzle_variant_is_optional_and_round_trips() {
        let job: Job = serde_json::from_str(JOB).unwrap();
        assert_eq!(job.machine.nozzle_variant, None);
        let text = JOB.replace(r#""id":"m","#, r#""id":"m","nozzleVariant":"High Flow","#);
        let job: Job = serde_json::from_str(&text).unwrap();
        assert_eq!(job.machine.nozzle_variant.as_deref(), Some("High Flow"));
        assert_eq!(serde_json::to_string(&job).unwrap(), text);
    }

    #[test]
    fn scopes_serialise_by_kind() {
        let cases = [
            (Scope::Project, r#"{"kind":"project"}"#),
            (Scope::Slot { slot: 2 }, r#"{"kind":"slot","slot":2}"#),
            (Scope::Model { model: "a".into() }, r#"{"kind":"model","model":"a"}"#),
            (
                Scope::HeightRange { model: "a".into(), min_z: 1.0, max_z: 2.0 },
                r#"{"kind":"heightRange","model":"a","minZ":1.0,"maxZ":2.0}"#,
            ),
        ];
        for (scope, text) in cases {
            assert_eq!(serde_json::to_string(&scope).unwrap(), text);
            assert_eq!(serde_json::from_str::<Scope>(text).unwrap(), scope);
        }
    }

    #[test]
    fn the_schema_leaves_plate_optional() {
        let schema = serde_json::to_value(schemars::schema_for!(Job)).unwrap();
        let model = &schema["$defs"]["JobModel"];
        assert!(model["properties"].get("plate").is_some(), "{model}");
        assert!(!model["required"].as_array().unwrap().iter().any(|r| r == "plate"));
    }
}
