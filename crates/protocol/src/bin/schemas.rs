//! Write the protocol's JSON Schemas into a directory (default `schemas/`), or with `--check`, fail
//! when the files there differ from what this crate generates.

use std::path::PathBuf;

use schemars::{JsonSchema, schema_for};
use shapestudio_protocol::*;

fn schema<T: JsonSchema>() -> String {
    let mut s = serde_json::to_string_pretty(&schema_for!(T)).expect("schema serialises");
    s.push('\n');
    s
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let check = args.iter().any(|a| a == "--check");
    let dir = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| "schemas".into());
    let files = [
        ("request.schema.json", schema::<Request>()),
        ("response.schema.json", schema::<Response>()),
        ("manifest.schema.json", schema::<Manifest>()),
        ("job.schema.json", schema::<Job>()),
        ("machines.schema.json", schema::<MachinesResult>()),
        ("presets.schema.json", schema::<PresetsResult>()),
        ("setting-map.schema.json", schema::<SettingMapResult>()),
        ("purge.schema.json", schema::<PurgeResult>()),
        ("export.schema.json", schema::<ExportResult>()),
        ("import.schema.json", schema::<ImportResult>()),
        ("discover.schema.json", schema::<DiscoverResult>()),
        ("preset-pack.schema.json", schema::<PresetPackResult>()),
        ("printer-state.schema.json", schema::<PrinterStateResult>()),
        ("artwork.schema.json", schema::<ArtworkResult>()),
    ];
    let mut stale = vec![];
    for (name, text) in files {
        let path = dir.join(name);
        if check {
            if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                stale.push(path.display().to_string());
            }
        } else {
            std::fs::create_dir_all(&dir).expect("schemas dir");
            std::fs::write(&path, text).expect("write schema");
            println!("write {}", path.display());
        }
    }
    if !stale.is_empty() {
        eprintln!("stale schemas (run `make schemas`): {}", stale.join(", "));
        std::process::exit(1);
    }
}
