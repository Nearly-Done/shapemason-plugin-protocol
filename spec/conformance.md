# Conformance checks

The checks start a plugin, ask it everything its manifest says it answers, and check every reply against the protocol. They live in the `shapesetter-plugin-conformance` crate.

## What they ask

- `manifest`: well formed, speaks protocol 1, names a licence and source, and lists `exportFormats` exactly when it offers `export`.
- `envelope`: a request for something that can't exist gets an error and no result.
- `refuses <method>`: each method the manifest leaves out is refused with `unsupportedMethod`.
- `machines`, `presets`, `settingMap`, `purge`, `discover`: each is asked when listed, and its reply checked (unique ids, consistent defaults, a square purge matrix with a zero diagonal, and so on).
- `presetPack`, `addPresetPack`, `presetPack after addPresetPack`, `refuses an unrequested pack`: only when the manifest has `presetPacks`. The plugin is asked which pack it needs for the first machine (non-empty `id`, relative `path`); the pack is sent from the pack source (a path in `Path` mode, inline in `Inline` mode) and must be accepted; it must then need nothing; and an id it didn't ask for, with junk bytes, must be refused with `invalidParams`. These run before `presets`. With no pack source and `fetches` false, the check fails ("needs a preset pack from the host; give one with --packs"); with `fetches` true it passes with "left to the plugin to fetch". A plugin without `presetPacks` is never sent these methods.
- `export <format> ...`: for each export format, a job of one cube is exported (see below).
- `export <format> on two plates`, `export <format> refuses plate 0`: only when the manifest sets `multiPlate`. A job of two cubes, the first with no `plate` (so plate 1) and the second on plate 2, must export to a non-empty file, returned inline; a job with an object on plate 0 must be refused with `invalidParams`. Whether each cube landed on its plate is the plugin's own tests' to check: the project format is the plugin's.

- `printerState without access`, `printerState of a silent address`: only when the manifest has `printerState`, and the first only when it lists access fields. The checks never reach a real printer: they read 192.0.2.1 (reserved for documentation, so nothing answers) with a 500 ms timeout. Without the access fields the status must be `accessRequired`; with every field answered it must be `unreachable`, with no state, within 3 s, and the reply must not contain the access value sent in any form. A failed read answered as an error fails ("a failed read is a status"). The manifest check also requires unique access field ids, each with a label.
- `artwork`, `artwork refuses an unknown model`: only when the manifest sets `artwork`. The first machine's model gets a picture and a maker's logo, each inline and non-empty, of `image/png`, `image/jpeg` or `image/svg+xml`, or none ("no picture", "no logo" pass); a model that can't exist is refused with `invalidParams`.

## File modes

| Mode | Matches | Meshes | `output` | Export checks |
| --- | --- | --- | --- | --- |
| `Path` (default) | A native host | `{"path":…}` to a file the checks wrote under `scratch` | Given in one check, left out in the other | `export <id> to a path` (the file read back is non-empty), `export <id> inline` (no `output`, the file comes back inline) |
| `Inline` | A web host: a plugin in a browser worker with no file system | `{"base64":…}` | Never given | `export <id> inline` only: the file must come back inline and non-empty; a returned path fails ("a web host can't read a path") |

`Path` is what the checks did at v0.2.0, with the same check names. `Inline` creates no files and does not use `scratch`.

## Running them

- CLI: `shapesetter-plugin-conformance <program>` (paths), or `shapesetter-plugin-conformance --inline <program>` (inline). `--packs <dir>` supplies preset packs from `<dir>/<path>`, `path` being what the plugin names. Exits non-zero if a check fails.
- Library: `run(program, scratch)`, `run_in_memory(plugin, scratch)` and `run_with(client, scratch)` use paths. `run_program`, `run_in_memory_with` and `run_with_options` take an `Options` (`Options::default().with_files(FileMode::Inline)`). `Options::with_packs(|pack| bytes)` and `Options::with_pack_dir(dir)` set the pack source. A plugin built for the browser is checked in a native test with `run_in_memory_with` and inline mode.
