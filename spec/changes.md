# Changes

Each tag's changes, newest first. The protocol stays at version 1. Up to v0.6.0 every tag only added: a plugin or host built against the previous tag keeps working with one built against the next, and uses an addition only once it opts in. v0.7.0 renames parts of the job and v0.8.0 the crates and program names, and plugins and hosts move to each together. Older entries use today's crate and program names.

The Rust crate is at 0.x, so a minor tag may still need a small source change from Rust code that builds the crate's structs field by field. Each entry says so where it does.

## Since v0.7.0

### Shape Studio's names (v0.8.0)

Shape Setter is now Shape Studio's Build mode, so everything named after it is renamed. The messages are not touched: the protocol stays at version 1, and no method, field or schema shape changes (only descriptions in the schemas). Hosts and plugins move together, because the old names are not looked for.

| Was | Now |
| --- | --- |
| Crates `shapesetter-protocol`, `shapesetter-plugin-conformance`, `shapesetter-plugin-minimal` | `shapestudio-protocol`, `shapestudio-plugin-conformance`, `shapestudio-plugin-minimal` |
| Program name `shapesetter-plugin-<id>` | `shapestudio-plugin-<id>` |
| `SHAPESETTER_PLUGIN_PATH` | `SHAPESTUDIO_PLUGIN_PATH` |
| `~/Library/Application Support/ShapeSetter/Plugins` | `~/Library/Application Support/ShapeStudio/Plugins` |
| Repository `Nearly-Done/shapesetter-plugin-protocol` | `Nearly-Done/shape-studio-plugin-protocol` |

- **Plugin:** depend on the renamed crates at the new repository URL, and name the program `shapestudio-plugin-<id>`. The plugin's `id` does not change, since saved jobs store it.
- **Host:** look for the new program prefix, variable and folder.
- **Conformance:** the same checks.

## Since v0.6.0

### Models and the project scope (v0.7.0)

The protocol takes the Shape Studio glossary's words: a thing to print is a model, and the whole print is the project. The job's `objects` is now `models` (Rust `Job::models`, items `JobModel`), and the change scopes are `project` (was `global`), `slot`, `model` (with a `model` field) and `heightRange` (its `object` field is now `model`); `Scope::Global` is `Scope::Project`, and `Scope::Object { object }` is `Scope::Model { model }`. The schemas, PROTOCOL.md and the conformance suite follow. Old names are not read: a job that sends `objects` has no models, and a change with a `global` or `object` scope is refused.

- **Plugin:** read `job.models`, and match the scopes `project` and `model` (and `model` in `heightRange`). List `project` and `model` in `settingMap`'s `scopes`. Rust code renames `JobObject` to `JobModel`, `job.objects` to `job.models`, and the `Scope` variants and fields as above.
- **Host:** send `models` and the new scope names, and read them in `settingMap`.
- **Conformance:** the same checks, sending `models`.

## Since v0.5.0

### A maker's logo beside the printer picture

`artwork` can also return the maker's `logo` for the model, and any picture can be marked `monochrome`: a one-colour mark a host may draw in its own text colour, so a dark logo stays visible on a dark background (PROTOCOL.md, "Methods"). A v0.5.0 answer, with neither, serialises byte for byte as before.

- **Plugin:** add `logo` to `artwork`'s result once it has the maker's logo; set `monochrome` on a one-colour mark. Rust code changes: struct literals of `ArtworkResult` add `logo: None`, and of `Picture` `monochrome: false`.
- **Host:** show `logo` beside the picture when it comes; draw a `monochrome` picture as a template in the text colour. A host that ignores both keeps working.
- **Conformance:** `artwork` checks a `logo` as it checks the picture: png, jpeg or svg, inline, not empty.

## Since v0.4.0

### Reading a printer, printer pictures, and the nozzle in the job

A plugin can read one of its printers (nozzle, plate, loaded filaments) and supply printer pictures; the job can name the nozzle's flow variant; `presets` can take the build plate. Both new methods are offered through optional manifest fields, not `capabilities`, so a v0.4.0 host still reads the manifest (PROTOCOL.md, "Methods" and "Reading a printer"). Payloads that use none of this serialise byte for byte as before.

- **Plugin:** declare `printerState` (with the `access` fields its printers need) once `printerState` answers, and `artwork: true` once `artwork` does. Never log or echo an access value. Set `account` on a discovered printer tied to an online account, and `access` on one that needs other fields than the manifest's. List `nozzleMaterials` on machines, honour `job.machine.nozzleVariant` in `export` (refusing one the machine doesn't list), and fit per-filament plate values to `presets`' `plate`. A plugin in a browser leaves `printerState` out. Rust code changes: `Plugin::presets` takes `PresetsParams` (`machine`, `plate`) instead of `MachineParams`; struct literals of `Manifest` add `printer_state: None, artwork: false`, of `Machine` `nozzle_materials: vec![]`, of `DiscoveredPrinter` `account: false, access: None`, and of `JobMachine` `nozzle_variant: None` (or `..Default::default()`: `JobMachine` now derives `Default`). `Plugin` gains `printer_state` and `artwork`, which refuse with `unsupportedMethod` by default.
- **Host:** when the manifest has `printerState`, ask the user for the printer's access fields (a discovered printer's own `access`, else the manifest's), keep secret ones in secure storage, and send `printerState`; show each `status` differently. Use `account` rather than reading `notes`. Call `artwork` only when the manifest sets it, and cache pictures by model. Send `nozzleVariant` and the `presets` `plate` when the user chose them. A host that uses none of this keeps working with every plugin.
- **Conformance:** for a manifest with `printerState`: access field ids are unique, with ids and labels; a read without the access fields gives `accessRequired` (when there are any); a read of an address that can't answer (192.0.2.1, timeout 500 ms) gives `unreachable` with no state, within the timeout plus 2.5 s, and the reply never repeats the access value sent. For a manifest with `artwork`: the first machine's model gets an inline png, jpeg or svg picture, or none, and an unknown model is refused with `invalidParams`. Plugins without these fields get exactly the v0.4.0 checks.
- **Docs:** PROTOCOL.md now says every request carries `params`, as the crate has always required.

## Since v0.3.0

### Objects on more than one plate (#6)

A job can put objects on several plates of one project. `JobObject` has an optional `plate` (from 1; absent is plate 1), and the manifest an optional `multiPlate` flag saying the plugin writes more than one plate (PROTOCOL.md, "The job"). A v0.3.0 job, which numbers no plates, means what it did and serialises byte for byte as before.

- **Plugin:** set `multiPlate: true` once `export` writes each object to the plate its `plate` names: as many plates as the highest number, unpositioned objects laid out per plate, plate `0` refused with `invalidParams`. A plugin that writes one plate changes nothing and is never sent a plate above 1. Rust code that builds `Manifest` or `JobObject` with a struct literal adds `multi_plate: false` / `plate: None`, or ends with `..Default::default()` (`JobObject` now derives `Default`, as `Manifest` already does).
- **Host:** send each object's `plate` (leave it out for plate 1) to a plugin whose manifest sets `multiPlate`, and keep refusing to export objects past plate 1 to one that doesn't. Positions are in each plate's own coordinates. A host that never sends `plate` keeps working with every plugin.
- **Conformance:** for a plugin that sets `multiPlate`, each export format also gets `export <id> on two plates` (one object with no `plate`, one on plate 2, accepted and non-empty) and `export <id> refuses plate 0`. A plugin without the flag gets exactly the v0.3.0 checks.

## Since v0.2.0

### Message transport for browser workers (#2)

The protocol runs over `postMessage` as well as over a pipe: one JSON string per message, the same requests and responses (PROTOCOL.md, "Over messages (browser workers)").

- **Plugin:** a browser build calls `serve::handle_message(&mut plugin, &message)` from its `onmessage` handler and posts the returned string back; a message that isn't a string is answered with `invalidRequest` by the worker's own glue. A native plugin changes nothing.
- **Host:** a web host posts each request as a string and waits for its reply before the next. A Rust host can implement `client::Transport` for its channel and use `Client<T>`; `ProcessClient` still works as before (it is `Client<ProcessTransport>`). `client::MemoryTransport` runs a plugin in process for tests.
- **Conformance:** `run_with(client, scratch)` runs the checks over any transport; `run_in_memory(plugin, scratch)` over the in-memory channel.

### Slicers in the manifest (#5)

A manifest may list `slicers`: the apps its exported projects open in, so a host needs no slicer's name built in. Each has a `name`, the `formats` it opens, and a `macos` block (`bundleIds`, `appNames`, `versionKey`?). Order matters: a host uses the first slicer that is installed and opens the export's format. Absent, the manifest is as valid as before.

- **Plugin:** declare `slicers` when `export` writes a project a desktop app opens, and check the `slicerVersion` it receives (ignore one it can't use: that check belongs in the plugin). A Rust plugin that builds `Manifest` with a struct literal adds `slicers: vec![]` or `..Default::default()` (`Manifest` now derives `Default`).
- **Host:** find the app by bundle id or app name (`/Applications`, `~/Applications`), read the version from `versionKey` (default `CFBundleShortVersionString`), pass it as `slicerVersion` and open the exported project in that app. A host that ignores `slicers` keeps working.
- **Conformance:** a declared slicer must have a name, at least one format that is an id in `exportFormats`, and a `macos` block naming at least one bundle id or app name.

### Inline files in the conformance checks (#4)

The conformance checks can send every file inline, the way a web host does, so a plugin's web build is checked the same way as its native one (spec/conformance.md).

- **Plugin:** a web build runs `shapestudio-plugin-conformance --inline <program>`, or `run_with_options(client, scratch, &Options::default().with_files(FileMode::Inline))`, or `run_in_memory_with(plugin, scratch, &options)` from a native test. It no longer needs a test relay that turns paths into bytes. A native plugin changes nothing.
- **Host:** no change. A native host sends paths and gives `output` (the default mode); a web host sends bytes inline and never gives `output` (inline mode).
- **Conformance:** `FileMode { Path, Inline }` and `Options` (`#[non_exhaustive]`; `Options::default().with_files(..)`); `run_with_options`, `run_in_memory_with` and `run_program` take it; `run`, `run_in_memory` and `run_with` are unchanged and use paths. The CLI takes `--inline`.

### Preset packs from the host (#3)

A plugin whose presets live in packs can ask the host for them, so a host can supply a pack from its own deploy, cache or bundle and the plugin needs no network access. The manifest gains an optional `presetPacks` (`fetches`), and two methods, `presetPack` and `addPresetPack`, are offered when it is present (PROTOCOL.md, "Preset packs"). It is a manifest field, not a new `capabilities` value, so a v0.2.0 host still reads the manifest.

- **Plugin:** the Bambu web build declares `presetPacks: {"fetches": true}` so it keeps fetching for hosts that never call the new methods, and implements `presetPack` over its `pack_needed` (id from the Bambu Studio version and family, `path` as `presets/<version>/<family>.json`) and `addPresetPack` over its `add_pack`, refusing a pack of another release with `invalidParams`. A host-added pack is used and never fetched. A plugin that can't fetch declares `{"fetches": false}` and answers `internal` until a pack is added. A Rust plugin that builds `Manifest` with a struct literal adds `preset_packs: None` (or `..Default::default()`); `Plugin` gains default `preset_pack` and `add_preset_pack` methods that refuse with `unsupportedMethod`.
- **Host:** when the manifest has `presetPacks`, call `presetPack` for a machine before `presets`, `settingMap`, `purge` or `export` on it, and `addPresetPack` with the pack when one is needed (Shape Studio supplies it from its own deploy and cache, keyed by `id`). A host that ignores `presetPacks` keeps working with a plugin that fetches; one that prefers fetching doesn't call the methods.
- **Conformance:** for a manifest with `presetPacks`, the checks call `presetPack` for the first machine, send the pack from a source (`--packs <dir>`, `Options::with_packs`, `Options::with_pack_dir`) with `addPresetPack`, check that nothing is needed after, and check that a pack the plugin didn't ask for is refused. Plugins without `presetPacks` are not asked about packs, so those written against v0.2.0 are checked as before.
