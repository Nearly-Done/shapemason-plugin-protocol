# Changes

Each tag's additions, newest first. Every addition keeps the protocol at version 1: a plugin or host built against the previous tag keeps working with one built against the next, and uses an addition only once it opts in.

The Rust crate is at 0.x, so a minor tag may still need a small source change from Rust code that builds the crate's structs field by field. Each entry says so where it does.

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

- **Plugin:** a web build runs `shapesetter-plugin-conformance --inline <program>`, or `run_with_options(client, scratch, &Options::default().with_files(FileMode::Inline))`, or `run_in_memory_with(plugin, scratch, &options)` from a native test. It no longer needs a test relay that turns paths into bytes. A native plugin changes nothing.
- **Host:** no change. A native host sends paths and gives `output` (the default mode); a web host sends bytes inline and never gives `output` (inline mode).
- **Conformance:** `FileMode { Path, Inline }` and `Options` (`#[non_exhaustive]`; `Options::default().with_files(..)`); `run_with_options`, `run_in_memory_with` and `run_program` take it; `run`, `run_in_memory` and `run_with` are unchanged and use paths. The CLI takes `--inline`.

### Preset packs from the host (#3)

A plugin whose presets live in packs can ask the host for them, so a host can supply a pack from its own deploy, cache or bundle and the plugin needs no network access. The manifest gains an optional `presetPacks` (`fetches`), and two methods, `presetPack` and `addPresetPack`, are offered when it is present (PROTOCOL.md, "Preset packs"). It is a manifest field, not a new `capabilities` value, so a v0.2.0 host still reads the manifest.

- **Plugin:** the Bambu web build declares `presetPacks: {"fetches": true}` so it keeps fetching for hosts that never call the new methods, and implements `presetPack` over its `pack_needed` (id from the Bambu Studio version and family, `path` as `presets/<version>/<family>.json`) and `addPresetPack` over its `add_pack`, refusing a pack of another release with `invalidParams`. A host-added pack is used and never fetched. A plugin that can't fetch declares `{"fetches": false}` and answers `internal` until a pack is added. A Rust plugin that builds `Manifest` with a struct literal adds `preset_packs: None` (or `..Default::default()`); `Plugin` gains default `preset_pack` and `add_preset_pack` methods that refuse with `unsupportedMethod`.
- **Host:** when the manifest has `presetPacks`, call `presetPack` for a machine before `presets`, `settingMap`, `purge` or `export` on it, and `addPresetPack` with the pack when one is needed (Shape Studio supplies it from its own deploy and cache, keyed by `id`). A host that ignores `presetPacks` keeps working with a plugin that fetches; one that prefers fetching doesn't call the methods.
- **Conformance:** for a manifest with `presetPacks`, the checks call `presetPack` for the first machine, send the pack from a source (`--packs <dir>`, `Options::with_packs`, `Options::with_pack_dir`) with `addPresetPack`, check that nothing is needed after, and check that a pack the plugin didn't ask for is refused. Plugins without `presetPacks` are not asked about packs, so those written against v0.2.0 are checked as before.
