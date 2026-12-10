//! The conformance checks: start a plugin, ask it everything its manifest says it answers, and
//! check every reply against the protocol. `shapesetter-plugin-conformance <program>` runs them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use shapesetter_protocol::client::{Client, ClientError, MemoryTransport, ProcessClient, Transport};
use shapesetter_protocol::envelope::Empty;
use shapesetter_protocol::serve::Plugin;
use shapesetter_protocol::*;

/// One check's outcome.
#[derive(Debug)]
pub struct Check {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Default)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }

    fn record(&mut self, name: &str, outcome: Result<String, String>) -> bool {
        let passed = outcome.is_ok();
        let detail = outcome.unwrap_or_else(|e| e);
        self.checks.push(Check { name: name.into(), passed, detail });
        passed
    }
}

fn ensure(cond: bool, msg: impl Into<String>) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.into()) }
}

/// How the checks hand files to the plugin, and expect them back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileMode {
    /// A native host: meshes are paths on disk, and `export` is given an `output` path to write.
    /// The default, and what the checks did at v0.2.0.
    #[default]
    Path,
    /// A web host (a plugin in a browser worker, with no file system): every mesh is sent as
    /// inline bytes, `export` is never given an `output`, and the file must come back inline.
    Inline,
}

/// Where the checks get a preset pack's bytes when the plugin asks for one: given what the plugin
/// named, the pack's bytes, or `None` when this source doesn't have it.
#[derive(Clone)]
pub struct PackSource(Arc<PackFn>);

type PackFn = dyn Fn(&PackRef) -> Option<Vec<u8>> + Send + Sync;

impl PackSource {
    pub fn new(f: impl Fn(&PackRef) -> Option<Vec<u8>> + Send + Sync + 'static) -> PackSource {
        PackSource(Arc::new(f))
    }

    /// Packs read from `<dir>/<path>`, where `path` is the [`PackRef::path`] the plugin names.
    pub fn dir(dir: impl Into<PathBuf>) -> PackSource {
        let dir = dir.into();
        PackSource::new(move |r| std::fs::read(dir.join(&r.path)).ok())
    }

    fn get(&self, r: &PackRef) -> Option<Vec<u8>> {
        (self.0)(r)
    }
}

impl std::fmt::Debug for PackSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PackSource(..)")
    }
}

/// What the checks do. Build one with [`Options::default`] and the `with_` methods, so a later
/// option doesn't break the caller.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct Options {
    /// How files travel; [`FileMode::Path`] unless set.
    pub files: FileMode,
    /// Where preset packs come from, for a plugin that asks for one. Absent: none is supplied.
    pub packs: Option<PackSource>,
}

impl Options {
    pub fn with_files(mut self, files: FileMode) -> Options {
        self.files = files;
        self
    }

    /// Supply preset packs from `source`: given what the plugin asked for, its bytes.
    pub fn with_packs(mut self, source: impl Fn(&PackRef) -> Option<Vec<u8>> + Send + Sync + 'static) -> Options {
        self.packs = Some(PackSource::new(source));
        self
    }

    /// Supply preset packs from files under `dir`: the pack at `<dir>/<path>`, `path` being what the
    /// plugin names in `presetPack`.
    pub fn with_pack_dir(mut self, dir: impl Into<PathBuf>) -> Options {
        self.packs = Some(PackSource::dir(dir));
        self
    }
}

/// Run every check against the plugin program at `program`, writing scratch files under `scratch`.
pub fn run(program: &Path, scratch: &Path) -> Report {
    run_program(program, scratch, &Options::default())
}

/// [`run`] with options: `Options::default().with_files(FileMode::Inline)` sends files inline.
pub fn run_program(program: &Path, scratch: &Path, options: &Options) -> Report {
    match ProcessClient::spawn(program) {
        Ok(client) => run_with_options(client, scratch, options),
        Err(e) => {
            let mut report = Report::default();
            report.record("start", Err(e.to_string()));
            report
        }
    }
}

/// Run every check against a plugin in this process, reached over the in-memory message channel
/// that stands in for a browser worker.
pub fn run_in_memory<P: Plugin + Send + 'static>(plugin: P, scratch: &Path) -> Report {
    run_in_memory_with(plugin, scratch, &Options::default())
}

/// [`run_in_memory`] with options. With [`FileMode::Inline`] this is how a plugin built for the
/// browser is checked in a native test.
pub fn run_in_memory_with<P: Plugin + Send + 'static>(plugin: P, scratch: &Path, options: &Options) -> Report {
    run_with_options(Client::new(MemoryTransport::start(plugin)), scratch, options)
}

/// Run every check against a plugin reached over any transport, with files as paths.
pub fn run_with<T: Transport>(client: Client<T>, scratch: &Path) -> Report {
    run_with_options(client, scratch, &Options::default())
}

/// Run every check against a plugin reached over any transport. `scratch` is only used in
/// [`FileMode::Path`]; inline mode creates no files.
pub fn run_with_options<T: Transport>(mut client: Client<T>, scratch: &Path, options: &Options) -> Report {
    let mut report = Report::default();

    let manifest: Option<Manifest> = client.call(Call::Manifest(Empty {})).ok();
    let ok = report.record(
        "manifest",
        match &manifest {
            None => Err("manifest failed or doesn't match the protocol".into()),
            Some(m) => check_manifest(m).map(|_| format!("{} {} ({})", m.name, m.version, m.licence)),
        },
    );
    let Some(manifest) = manifest.filter(|_| ok) else { return report };
    let caps: BTreeSet<Capability> = manifest.capabilities.iter().copied().collect();

    report.record("envelope", check_envelope(&mut client));

    // What a plugin doesn't offer, it must refuse with unsupportedMethod.
    let probes: [(Capability, Call); 5] = [
        (Capability::Machines, Call::Machines(Empty {})),
        (Capability::Presets, Call::Presets(PresetsParams { machine: String::new(), plate: None })),
        (Capability::SettingMap, Call::SettingMap(MachineParams { machine: String::new() })),
        (Capability::Purge, Call::Purge(PurgeParams { machine: String::new(), slots: vec![] })),
        (Capability::Discovery, Call::Discover(DiscoverParams { timeout_ms: Some(0) })),
    ];
    for (cap, call) in probes {
        if !caps.contains(&cap) {
            let name = format!("refuses {}", call.method());
            let outcome = match client.send(call) {
                Ok(Response { error: Some(e), .. }) if e.code == ErrorCode::UnsupportedMethod => Ok("refused".into()),
                Ok(_) => Err("answered a method its manifest doesn't list, or refused it with the wrong code".into()),
                Err(e) => Err(e.to_string()),
            };
            report.record(&name, outcome);
        }
    }

    if !caps.contains(&Capability::Machines) {
        return report;
    }
    let machines = client.call::<MachinesResult>(Call::Machines(Empty {}));
    let machines = match machines {
        Ok(m) => m.machines,
        Err(e) => {
            report.record("machines", Err(e.to_string()));
            return report;
        }
    };
    if !report.record("machines", check_machines(&machines).map(|_| format!("{} machines", machines.len()))) {
        return report;
    }
    let machine = &machines[0];

    if manifest.preset_packs.is_some() && !check_packs(&mut client, &manifest, machine, scratch, options, &mut report) {
        return report;
    }

    let mut slots = vec![];
    let mut process = machine.default_process.clone();
    if caps.contains(&Capability::Presets) {
        match client.call::<PresetsResult>(Call::Presets(PresetsParams { machine: machine.id.clone(), plate: None })) {
            Ok(p) => {
                let outcome = check_presets(machine, &p);
                if outcome.is_ok() {
                    process = process.or_else(|| p.process.first().map(|x| x.id.clone()));
                    let mats: Vec<&MaterialPreset> = machine
                        .default_materials
                        .iter()
                        .filter_map(|id| p.materials.iter().find(|m| &m.id == id))
                        .chain(p.materials.iter().filter(|m| !m.support))
                        .take(2)
                        .collect();
                    let colours = ["#FF6A13", "#2850E0"];
                    slots = mats
                        .iter()
                        .zip(colours)
                        .map(|(m, c)| Slot { material: m.id.clone(), colour: c.into() })
                        .collect();
                }
                report.record(
                    "presets",
                    outcome.map(|_| format!("{} process, {} materials", p.process.len(), p.materials.len())),
                );
            }
            Err(e) => {
                report.record("presets", Err(e.to_string()));
            }
        }
    }

    if caps.contains(&Capability::SettingMap) {
        let outcome = client
            .call::<SettingMapResult>(Call::SettingMap(MachineParams { machine: machine.id.clone() }))
            .map_err(|e| e.to_string())
            .and_then(|m| {
                let ids: BTreeSet<&str> = m.settings.iter().map(|s| s.id.as_str()).collect();
                ensure(ids.len() == m.settings.len(), "setting ids repeat")?;
                Ok(format!("{} settings mapped", m.settings.len()))
            });
        report.record("settingMap", outcome);
    }

    if caps.contains(&Capability::Purge) && !slots.is_empty() {
        let n = slots.len();
        let outcome = client
            .call::<PurgeResult>(Call::Purge(PurgeParams { machine: machine.id.clone(), slots: slots.clone() }))
            .map_err(|e| e.to_string())
            .and_then(|r| {
                ensure(r.matrix.len() == n && r.matrix.iter().all(|row| row.len() == n), "matrix is not n×n")?;
                ensure((0..n).all(|i| r.matrix[i][i] == 0.0), "diagonal is not 0")?;
                ensure(r.matrix.iter().flatten().all(|v| v.is_finite() && *v >= 0.0), "negative or non-finite volume")?;
                Ok(format!("{n}×{n}"))
            });
        report.record("purge", outcome);
    }

    if let Some(support) = &manifest.printer_state {
        check_printer_state(&mut client, support, machine, &mut report);
    }
    if manifest.artwork {
        check_artwork(&mut client, machine, &mut report);
    }

    if caps.contains(&Capability::Discovery) {
        // A short listen: whatever answers must be well formed; nothing answering is fine.
        let outcome = client
            .call::<DiscoverResult>(Call::Discover(DiscoverParams { timeout_ms: Some(300) }))
            .map_err(|e| e.to_string())
            .and_then(|r| {
                for p in &r.printers {
                    ensure(!p.id.is_empty() && !p.address.is_empty(), "a printer has no id or address")?;
                }
                let ids: BTreeSet<&str> = r.printers.iter().map(|p| p.id.as_str()).collect();
                ensure(ids.len() == r.printers.len(), "a printer is listed twice")?;
                Ok(format!("{} found", r.printers.len()))
            });
        report.record("discover", outcome);
    }

    if caps.contains(&Capability::Export) {
        let Some(process) = process else {
            report.record("export", Err("no process preset to export with".into()));
            return report;
        };
        if slots.is_empty() {
            report.record("export", Err("no material presets to export with".into()));
            return report;
        }
        let stl = cube_stl(20.0);
        let mesh = match options.files {
            FileMode::Path => {
                let _ = std::fs::create_dir_all(scratch);
                let mesh = scratch.join("cube.stl");
                if let Err(e) = std::fs::write(&mesh, &stl) {
                    report.record("export", Err(e.to_string()));
                    return report;
                }
                FileRef::path(mesh.display().to_string())
            }
            FileMode::Inline => FileRef::inline(&stl),
        };
        let job = Job {
            schema: JOB_SCHEMA,
            title: "Conformance".into(),
            machine: JobMachine { plugin: manifest.id.clone(), id: machine.id.clone(), slots, ..Default::default() },
            presets: JobPresets { process },
            objects: vec![JobObject {
                id: "cube".into(),
                name: "Cube".into(),
                mesh: "cube".into(),
                slot: 1,
                plate: None,
                position: None,
                rotation_z: 0.0,
            }],
            changes: vec![],
        };
        let inline = options.files == FileMode::Inline;
        for format in &manifest.export_formats {
            let files = BTreeMap::from([("cube".to_string(), mesh.clone())]);
            if !inline {
                let out = scratch.join(format!("conformance.{}", format.extension));
                let params = ExportParams {
                    job: job.clone(),
                    files: files.clone(),
                    format: format.id.clone(),
                    output: Some(out.display().to_string()),
                    slicer_version: None,
                };
                let outcome = client
                    .call::<ExportResult>(Call::Export(Box::new(params)))
                    .map_err(|e| e.to_string())
                    .and_then(|r| {
                        let bytes = r.file.read()?;
                        ensure(!bytes.is_empty(), "exported file is empty")?;
                        Ok(format!("{} bytes", bytes.len()))
                    });
                report.record(&format!("export {} to a path", format.id), outcome);
            }
            let params =
                ExportParams { job: job.clone(), files, format: format.id.clone(), output: None, slicer_version: None };
            let outcome =
                client.call::<ExportResult>(Call::Export(Box::new(params))).map_err(|e| e.to_string()).and_then(|r| {
                    if inline && matches!(r.file, FileRef::Path { .. }) {
                        return Err("a web host can't read a path: the file must come back inline".into());
                    }
                    ensure(
                        matches!(r.file, FileRef::Inline { .. }),
                        "no output path given, but the file didn't come back inline",
                    )?;
                    if !inline {
                        return Ok("inline".into());
                    }
                    let bytes = r.file.read()?;
                    ensure(!bytes.is_empty(), "exported file is empty")?;
                    Ok(format!("{} bytes inline", bytes.len()))
                });
            report.record(&format!("export {} inline", format.id), outcome);
            if manifest.multi_plate {
                check_plates(&mut client, &job, &mesh, &format.id, &mut report);
            }
        }
    }
    report
}

/// An address that never answers: TEST-NET-1, reserved for documentation (RFC 5737).
const SILENT_ADDRESS: &str = "192.0.2.1";
/// How long the checks give a read of [`SILENT_ADDRESS`], and the slack allowed past it.
const READ_TIMEOUT_MS: u32 = 500;
const READ_SLACK_MS: u128 = 2500;

/// The checks for a plugin whose manifest has `printerState`. They never reach a real printer:
/// a read of an address that can't answer must come back as a status, in time, without repeating
/// the access values it was given.
fn check_printer_state<T: Transport>(
    client: &mut Client<T>,
    support: &PrinterStateSupport,
    machine: &Machine,
    report: &mut Report,
) {
    let target =
        PrinterTarget { id: "conformance".into(), address: SILENT_ADDRESS.into(), model: Some(machine.model.clone()) };
    let read = |client: &mut Client<T>, access: BTreeMap<String, Secret>| {
        let started = std::time::Instant::now();
        let params = PrinterStateParams { printer: target.clone(), access, timeout_ms: Some(READ_TIMEOUT_MS) };
        let response = client.send(Call::PrinterState(params)).map_err(|e| e.to_string())?;
        let took = started.elapsed().as_millis();
        let text = serde_json::to_string(&response).map_err(|e| e.to_string())?;
        let result = match (response.result, response.error) {
            (Some(r), None) => serde_json::from_value::<PrinterStateResult>(r).map_err(|e| e.to_string())?,
            (_, Some(e)) => {
                return Err(format!("answered an error ({:?}: {}); a failed read is a status", e.code, e.message));
            }
            _ => return Err("a response must have exactly one of result and error".into()),
        };
        Ok((result, text, took))
    };

    let fields: BTreeSet<&str> = support.access.iter().map(|f| f.id.as_str()).collect();
    if !support.access.is_empty() {
        let outcome = read(client, BTreeMap::new()).and_then(|(r, _, _)| {
            ensure(
                r.status == ReadStatus::AccessRequired,
                format!("a read without its access fields answered {:?}, not accessRequired", r.status),
            )?;
            Ok("asks for access".into())
        });
        report.record("printerState without access", outcome);
    }

    // Every field answered, with a value that must not come back in any form.
    let secret = "conformance-secret-7f3a";
    let access = fields.iter().map(|id| (id.to_string(), Secret::new(secret))).collect();
    let outcome = read(client, access).and_then(|(r, text, took)| {
        ensure(!text.contains("secret-7f3a"), "the reply repeats an access value")?;
        ensure(
            r.status == ReadStatus::Unreachable,
            format!("a read of an address that can't answer gave {:?}, not unreachable", r.status),
        )?;
        ensure(r.state.is_none(), "an unreachable printer can't have a state")?;
        ensure(
            took <= READ_TIMEOUT_MS as u128 + READ_SLACK_MS,
            format!("took {took} ms with a timeout of {READ_TIMEOUT_MS} ms"),
        )?;
        Ok(format!("unreachable in {took} ms"))
    });
    report.record("printerState of a silent address", outcome);
}

/// The checks for a plugin whose manifest sets `artwork`: a picture for the first machine's model,
/// and a refusal for a model that can't exist.
fn check_artwork<T: Transport>(client: &mut Client<T>, machine: &Machine, report: &mut Report) {
    let outcome = client
        .call::<ArtworkResult>(Call::Artwork(ArtworkParams { machine_model: machine.model.clone() }))
        .map_err(|e| e.to_string())
        .and_then(|r| {
            let mut said = Vec::new();
            for (what, p) in [("picture", &r.picture), ("logo", &r.logo)] {
                let Some(p) = p else {
                    said.push(format!("no {what}"));
                    continue;
                };
                ensure(
                    matches!(p.media_type.as_str(), "image/png" | "image/jpeg" | "image/svg+xml"),
                    format!("the {what}'s media type {} isn't png, jpeg or svg", p.media_type),
                )?;
                ensure(matches!(p.image, FileRef::Inline { .. }), format!("the {what} must come back inline"))?;
                let bytes = p.image.read()?;
                ensure(!bytes.is_empty(), format!("the {what} is empty"))?;
                said.push(format!("{what}: {} bytes of {}", bytes.len(), p.media_type));
            }
            Ok(said.join(", "))
        });
    report.record("artwork", outcome);

    let outcome = match client.send(Call::Artwork(ArtworkParams { machine_model: "\u{0}no such model".into() })) {
        Ok(Response { error: Some(e), .. }) if e.code == ErrorCode::InvalidParams => Ok("refused".into()),
        Ok(_) => Err("a model that can't exist wasn't refused with invalidParams".into()),
        Err(e) => Err(e.to_string()),
    };
    report.record("artwork refuses an unknown model", outcome);
}

/// The checks for a plugin whose manifest sets `multiPlate`: a job with an object on plate 2 is
/// exported, and plate 0 is refused. Each project comes back inline.
fn check_plates<T: Transport>(client: &mut Client<T>, job: &Job, mesh: &FileRef, format: &str, report: &mut Report) {
    let files = BTreeMap::from([("cube".to_string(), mesh.clone())]);
    let with_plates = |plates: &[Option<u32>]| {
        let mut job = job.clone();
        let first = job.objects[0].clone();
        job.objects = plates
            .iter()
            .enumerate()
            .map(|(i, plate)| JobObject {
                id: format!("cube-{}", i + 1),
                name: format!("Cube {}", i + 1),
                plate: *plate,
                ..first.clone()
            })
            .collect();
        ExportParams { job, files: files.clone(), format: format.into(), output: None, slicer_version: None }
    };

    // Plate 1 left out on the first object, as a job from before plates were numbered has it.
    let outcome = client
        .call::<ExportResult>(Call::Export(Box::new(with_plates(&[None, Some(2)]))))
        .map_err(|e| e.to_string())
        .and_then(|r| {
            let bytes = r.file.read()?;
            ensure(!bytes.is_empty(), "exported file is empty")?;
            Ok(format!("{} bytes", bytes.len()))
        });
    report.record(&format!("export {format} on two plates"), outcome);

    let outcome = match client.send(Call::Export(Box::new(with_plates(&[Some(0)])))) {
        Ok(Response { error: Some(e), .. }) if e.code == ErrorCode::InvalidParams => Ok("refused".into()),
        Ok(_) => Err("plates are numbered from 1, but plate 0 wasn't refused with invalidParams".into()),
        Err(e) => Err(e.to_string()),
    };
    report.record(&format!("export {format} refuses plate 0"), outcome);
}

/// The preset pack checks for `machine`. Returns false when the plugin can't go on without a pack.
fn check_packs<T: Transport>(
    client: &mut Client<T>,
    manifest: &Manifest,
    machine: &Machine,
    scratch: &Path,
    options: &Options,
    report: &mut Report,
) -> bool {
    let fetches = manifest.preset_packs.as_ref().is_some_and(|p| p.fetches);
    let ask = |client: &mut Client<T>| {
        client
            .call::<PresetPackResult>(Call::PresetPack(MachineParams { machine: machine.id.clone() }))
            .map_err(|e| e.to_string())
            .and_then(|r| {
                if let Some(n) = &r.needed {
                    ensure(!n.id.is_empty() && !n.path.is_empty(), "a pack needs an id and a path")?;
                    ensure(
                        !n.path.starts_with('/') && !n.path.contains('\\') && !n.path.split('/').any(|s| s == ".."),
                        format!("pack path {} must be relative", n.path),
                    )?;
                }
                Ok(r.needed)
            })
    };
    let mut proceed = true;
    match ask(client) {
        Err(e) => {
            report.record("presetPack", Err(e));
            return false;
        }
        Ok(None) => {
            report.record("presetPack", Ok("needs no pack".into()));
        }
        Ok(Some(needed)) => {
            report.record("presetPack", Ok(format!("needs {}", needed.id)));
            match options.packs.as_ref() {
                None if fetches => {
                    report.record("addPresetPack", Ok("left to the plugin to fetch".into()));
                }
                None => {
                    report.record(
                        "addPresetPack",
                        Err("needs a preset pack from the host; give one with --packs".into()),
                    );
                    proceed = false;
                }
                Some(source) => {
                    let outcome = match source.get(&needed) {
                        None => Err(format!("the pack source has no {}", needed.id)),
                        Some(bytes) => add_pack(client, &needed.id, &bytes, scratch, options),
                    };
                    if !report.record("addPresetPack", outcome) {
                        return false;
                    }
                    report.record(
                        "presetPack after addPresetPack",
                        ask(client).and_then(|n| match n {
                            None => Ok("needs no more".into()),
                            Some(n) => Err(format!("still needs {} after it was added", n.id)),
                        }),
                    );
                }
            }
        }
    }
    // A pack the plugin didn't ask for, and bytes it can't read, must be refused.
    let junk = AddPresetPackParams { id: "\u{0}no such pack".into(), file: FileRef::inline(b"\0not a pack\xff") };
    let outcome = match client.send(Call::AddPresetPack(junk)) {
        Ok(Response { error: Some(e), .. }) if e.code == ErrorCode::InvalidParams => Ok("refused".into()),
        Ok(Response { error: Some(e), .. }) => Err(format!("refused with {:?}, not invalidParams", e.code)),
        Ok(_) => Err("took a pack it didn't ask for".into()),
        Err(e) => Err(e.to_string()),
    };
    report.record("refuses an unrequested pack", outcome);
    proceed
}

fn add_pack<T: Transport>(
    client: &mut Client<T>,
    id: &str,
    bytes: &[u8],
    scratch: &Path,
    options: &Options,
) -> Result<String, String> {
    let file = match options.files {
        FileMode::Inline => FileRef::inline(bytes),
        FileMode::Path => {
            std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
            let path = scratch.join("preset-pack.json");
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            FileRef::path(path.display().to_string())
        }
    };
    client
        .call::<Empty>(Call::AddPresetPack(AddPresetPackParams { id: id.into(), file }))
        .map_err(|e| e.to_string())?;
    Ok(format!("{} bytes", bytes.len()))
}

fn check_manifest(m: &Manifest) -> Result<(), String> {
    ensure(
        !m.id.is_empty() && m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "id must be lower-case letters, digits and -",
    )?;
    ensure(m.protocols.contains(&PROTOCOL_VERSION), format!("doesn't speak protocol {PROTOCOL_VERSION}"))?;
    ensure(!m.licence.is_empty() && !m.source.is_empty(), "licence and source are required")?;
    ensure(
        m.capabilities.contains(&Capability::Export) == !m.export_formats.is_empty(),
        "export needs exportFormats, and exportFormats need export",
    )?;
    if let Some(support) = &m.printer_state {
        let ids: BTreeSet<&str> = support.access.iter().map(|f| f.id.as_str()).collect();
        ensure(ids.len() == support.access.len(), "printerState access field ids repeat")?;
        for f in &support.access {
            ensure(!f.id.is_empty() && !f.label.is_empty(), "a printerState access field needs an id and a label")?;
        }
    }
    for s in &m.slicers {
        ensure(!s.name.is_empty(), "a slicer has no name")?;
        ensure(!s.formats.is_empty(), format!("slicer {}: opens no format", s.name))?;
        for f in &s.formats {
            ensure(
                m.export_formats.iter().any(|x| &x.id == f),
                format!("slicer {}: format {f} isn't in exportFormats", s.name),
            )?;
        }
        match &s.macos {
            None => return Err(format!("slicer {}: names no app to look for", s.name)),
            Some(app) => ensure(
                app.bundle_ids.iter().chain(&app.app_names).any(|n| !n.is_empty()),
                format!("slicer {}: macos names no bundle id or app name", s.name),
            )?,
        }
    }
    Ok(())
}

fn check_envelope<T: Transport>(client: &mut Client<T>) -> Result<String, String> {
    // A request naming nothing real gets an error and no result. (Wrong protocol versions are
    // covered by the request loop's own tests: the client always sends its own version.)
    match client.send(Call::Presets(PresetsParams { machine: "\u{0}no such machine".into(), plate: None })) {
        Ok(Response { error: Some(_), result: None, .. }) => Ok("errors carry no result".into()),
        Ok(Response { result: Some(_), error: None, .. }) => {
            Err("answered a request for a machine that can't exist".into())
        }
        Ok(_) => Err("a response must have exactly one of result and error".into()),
        Err(ClientError::Plugin(_)) => Ok("refused".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn check_machines(machines: &[Machine]) -> Result<(), String> {
    ensure(!machines.is_empty(), "no machines")?;
    let ids: BTreeSet<&str> = machines.iter().map(|m| m.id.as_str()).collect();
    ensure(ids.len() == machines.len(), "machine ids repeat")?;
    for m in machines {
        ensure(m.printable_area.len() >= 3, format!("{}: printable area needs 3 points", m.id))?;
        ensure(!m.plates.is_empty(), format!("{}: no plates", m.id))?;
        ensure(m.filament_slots >= 1, format!("{}: no filament slots", m.id))?;
        ensure(
            m.layer_height.min > 0.0 && m.layer_height.min <= m.layer_height.max,
            format!("{}: bad layer heights", m.id),
        )?;
        ensure(m.build_volume.iter().all(|v| *v > 0.0), format!("{}: bad build volume", m.id))?;
    }
    Ok(())
}

fn check_presets(machine: &Machine, p: &PresetsResult) -> Result<(), String> {
    ensure(!p.process.is_empty(), "no process presets")?;
    ensure(!p.materials.is_empty(), "no material presets")?;
    let procs: BTreeSet<&str> = p.process.iter().map(|x| x.id.as_str()).collect();
    let mats: BTreeSet<&str> = p.materials.iter().map(|x| x.id.as_str()).collect();
    ensure(procs.len() == p.process.len() && mats.len() == p.materials.len(), "preset ids repeat")?;
    if let Some(d) = &machine.default_process {
        ensure(procs.contains(d.as_str()), format!("default process {d} isn't among the presets"))?;
    }
    for d in &machine.default_materials {
        ensure(mats.contains(d.as_str()), format!("default material {d} isn't among the presets"))?;
    }
    Ok(())
}

/// A closed cube, `size` mm, as binary STL resting on Z = 0 and centred on X/Y.
pub fn cube_stl(size: f32) -> Vec<u8> {
    let h = size / 2.0;
    let v = |x: i32, y: i32, z: i32| [x as f32 * h, y as f32 * h, if z > 0 { size } else { 0.0 }];
    let corners =
        [v(-1, -1, 0), v(1, -1, 0), v(1, 1, 0), v(-1, 1, 0), v(-1, -1, 1), v(1, -1, 1), v(1, 1, 1), v(-1, 1, 1)];
    let tris = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        out.extend_from_slice(&[0u8; 12]);
        for i in t {
            for c in corners[i] {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        out.extend_from_slice(&[0u8; 2]);
    }
    out
}

/// A scratch directory under the system's temporary directory.
pub fn scratch_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("shapesetter-conformance-{tag}-{}", std::process::id()))
}
