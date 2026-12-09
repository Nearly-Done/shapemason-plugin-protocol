# Protocol, version 1

## Framing

The host starts the plugin program and keeps it running. Each request is one line of JSON on the plugin's standard input; the plugin writes exactly one line of JSON to standard output for it, in order. The plugin exits when its input closes. Standard error is for the plugin's own logging; the host may show it to a developer, never to the user.

```json
{"protocol":1,"id":7,"method":"machines","params":{}}
{"id":7,"result":{"machines":[…]}}
{"id":8,"error":{"code":"invalidParams","message":"No machine named \"X1E 0.6\"."}}
```

- `protocol` is the version the host speaks; a plugin that doesn't speak it answers `unsupportedProtocol`.
- `id` is any number the host chooses; the response echoes it.
- `params` may be left out when a method takes none.
- Field names are `camelCase`. Enum values are `camelCase` strings.

In a browser, each plugin is a WebAssembly module in its own worker, and the same JSON travels as messages instead of lines.

## Methods

The host always calls `manifest` first and calls only the methods the manifest lists in `capabilities`. Schemas for every `params` and `result` are in [`schemas/`](schemas).

| Method | Params | Result |
| --- | --- | --- |
| `manifest` | none | `id` (the plugin's short name, as in its program name `shapesetter-plugin-<id>`), `name`, `version`, `licence` (SPDX), `source` (URL), `protocols`, `capabilities`, `exportFormats` (`id`, `name`, `extension`) |
| `machines` | none | `machines`: each with `id`, `name`, `vendor`, `model`, `nozzleDiameter`, `nozzleVariants`, `buildVolume`, `printableArea`, `plates` (the first is the default), `filamentSlots`, `enclosed`, `maxNozzleTemperature`, `layerHeight` range, `defaultProcess`, `defaultMaterials` |
| `presets` | `machine` | `process` and `materials` presets for that machine; each has `id`, `name`, and `values`: the catalogue settings it sets, by catalogue id. Materials also carry `material`, `vendor`, `filamentId`, `support` and `nozzleTemperature` |
| `settingMap` | `machine` | `settings`: for each catalogue setting the plugin can express, its slicer `keys`, the `scopes` it accepts, the `options` it takes (for a choice) and a `note` |
| `purge` | `machine`, `slots` | `matrix`: n×n in mm³ for the n slots, row = from, column = to |
| `export` | `job`, `files`, `format`, `output`?, `slicerVersion`? | `file` (the project written), `warnings` |
| `import` | `file`, `meshDir`? | `job`, `files`, `warnings`: a job read from a slicer project (defined, not yet used) |
| `discover` | `timeoutMs`? | `printers`: those found on the local network, each with `id` (its serial), `name`, `model` (a `machines` model, when known), `reportedModel`, `address` and `notes`. Offered under the capability `discovery` |

`discover` listens for up to `timeoutMs` (the plugin's default when absent, a few seconds) and answers with every printer heard, once each. It only listens and reads what printers announce: it never connects to a printer, signs in, or sends one anything. A printer doesn't report its nozzle, so `model` names a model, not a machine; the host picks the machine with the user. A plugin in a browser can't listen, so it leaves `discovery` out.

### Files

A file is `{"path":"/abs/path"}` where the plugin can read and write the file system, or `{"base64":"…"}` where it can't (the browser). In `export`, `files` maps each object's `mesh` key to a binary STL; `output` is the path to write, or left out to get the file back inline as `base64`. `format` is an id from the manifest's `exportFormats`. `slicerVersion` is the installed slicer's version when the host knows it, so the file names the version the slicer expects.

## The job

The job is what the user is printing and every setting they changed, independent of any slicer. Its schema is [`schemas/job.schema.json`](schemas/job.schema.json); `schema` is 1.

| Field | |
| --- | --- |
| `title` | Shown as the plate or project name |
| `machine` | `plugin`, `id` (from `machines`), `plate` (optional; the machine's default otherwise), `slots`: one per loaded filament, each `material` (a preset id from `presets`) and `colour` (`#RRGGBB`) |
| `presets.process` | The base process preset |
| `objects` | `id`, `name`, `mesh` (a key in `files`), `slot` (from 1), `position` (bed X/Y in mm; the plugin places it when left out), `rotationZ` (degrees) |
| `changes` | Changes against the presets, in order; a later change to the same setting and scope wins |

A change is `setting` (a catalogue id, e.g. `infill.density`), `scope`, `value`, `by` (`user`, `claude`, `rules` or `import`) and an optional `reason`. Scopes:

| `kind` | Fields | Applies to |
| --- | --- | --- |
| `global` | | The whole job |
| `slot` | `slot` | One filament slot (material settings such as temperatures) |
| `object` | `object` | One object |
| `heightRange` | `object`, `minZ`, `maxZ` | One object between two heights, mm from its base |

Values are JSON numbers, booleans or strings, in the catalogue's units (percent as a number, `25` not `"25%"`). The plugin turns them into its own keys and formats. A plugin refuses (`invalidParams`) a setting or scope its `settingMap` didn't offer for that machine.

## Errors

| `code` | When |
| --- | --- |
| `invalidRequest` | The line isn't a request this protocol defines |
| `unsupportedProtocol` | The request's `protocol` isn't one the plugin speaks |
| `unsupportedMethod` | The method isn't in the plugin's capabilities |
| `invalidParams` | The params name something the plugin doesn't know, or break a rule |
| `internal` | The plugin failed |

`message` is written for the user: plain words, no stack traces.

## Versioning

A change that an existing host or plugin would misread raises the protocol version; hosts and plugins list every version they speak. Adding an optional field or a new method does not.
