# Conformance checks

The checks start a plugin, ask it everything its manifest says it answers, and check every reply against the protocol. They live in the `shapesetter-plugin-conformance` crate.

## What they ask

- `manifest`: well formed, speaks protocol 1, names a licence and source, and lists `exportFormats` exactly when it offers `export`.
- `envelope`: a request for something that can't exist gets an error and no result.
- `refuses <method>`: each method the manifest leaves out is refused with `unsupportedMethod`.
- `machines`, `presets`, `settingMap`, `purge`, `discover`: each is asked when listed, and its reply checked (unique ids, consistent defaults, a square purge matrix with a zero diagonal, and so on).
- `export <format> ...`: for each export format, a job of one cube is exported (see below).

## File modes

| Mode | Matches | Meshes | `output` | Export checks |
| --- | --- | --- | --- | --- |
| `Path` (default) | A native host | `{"path":…}` to a file the checks wrote under `scratch` | Given in one check, left out in the other | `export <id> to a path` (the file read back is non-empty), `export <id> inline` (no `output`, the file comes back inline) |
| `Inline` | A web host: a plugin in a browser worker with no file system | `{"base64":…}` | Never given | `export <id> inline` only: the file must come back inline and non-empty; a returned path fails ("a web host can't read a path") |

`Path` is what the checks did at v0.2.0, with the same check names. `Inline` creates no files and does not use `scratch`.

## Running them

- CLI: `shapesetter-plugin-conformance <program>` (paths), or `shapesetter-plugin-conformance --inline <program>` (inline). Exits non-zero if a check fails.
- Library: `run(program, scratch)`, `run_in_memory(plugin, scratch)` and `run_with(client, scratch)` use paths. `run_program`, `run_in_memory_with` and `run_with_options` take an `Options` (`Options::default().with_files(FileMode::Inline)`). A plugin built for the browser is checked in a native test with `run_in_memory_with` and inline mode.
