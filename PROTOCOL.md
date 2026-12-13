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
- Every request carries `params`: an object, empty (`{}`) when the method takes none.
- Field names are `camelCase`. Enum values are `camelCase` strings.

### Over messages (browser workers)

In the web app, each plugin is a WebAssembly module in its own Web Worker, and the same JSON travels as `postMessage` messages instead of lines. Nothing else changes: the requests, responses, ids and error codes are those above.

- Each message carries exactly one request (host to worker) or one response (worker to host).
- The message data is a string: the same JSON text as a line, with no trailing newline. It is not a structured-clone object, so a plugin written in any language parses and writes the one format, and the host can log a message as it is.
- The worker answers each request with one response, in order, echoing its `id`. The host sends the next request after the response, as it does over a pipe.
- The host creates the worker, and its first request is `manifest`. A worker sends nothing before it is asked.
- The worker ends when the host terminates it or closes its port. A worker has nothing to flush or clean up.
- Logging goes to the worker's console, which the host may show to a developer, never to the user.
- A message that isn't a string, or isn't a request, is answered with `invalidRequest`. Other errors use the same codes as over a pipe.
- A worker can't read or write the file system, so files travel as `{"base64":"…"}` (see Files), and a plugin there leaves `discovery` out of its manifest.

The Rust crate offers `serve::handle_message`, which takes one request string and returns the response string, for a plugin's `onmessage` handler. `client::MemoryTransport` runs a plugin on a thread behind channels that carry the same strings, and the conformance checks run over it as they do over a process.

## Methods

The host always calls `manifest` first and calls only the methods the manifest offers: those listed in `capabilities`, and those offered by an optional manifest field (`presetPacks`, `printerState`, `artwork`). The `capabilities` list is closed, because a host on an older tag can't read a value added later, so new optional methods are offered through manifest fields instead. Schemas for every `params` and `result` are in [`schemas/`](schemas).

| Method | Params | Result |
| --- | --- | --- |
| `manifest` | none | `id` (the plugin's short name, as in its program name `shapesetter-plugin-<id>`), `name`, `version`, `licence` (SPDX), `source` (URL), `protocols`, `capabilities`, `exportFormats` (`id`, `name`, `extension`), `slicers`? (`name`, `formats`, `macos`? with `bundleIds`, `appNames`, `versionKey`?), `presetPacks`? (`fetches`), `multiPlate`? (true when `export` writes more than one plate), `printerState`? (`access`: the fields to ask for before reading a printer), `artwork`? (true when the plugin answers `artwork`) |
| `machines` | none | `machines`: each with `id`, `name`, `vendor`, `model`, `nozzleDiameter`, `nozzleVariants`, `nozzleMaterials`?, `buildVolume`, `printableArea`, `plates` (the first is the default), `filamentSlots`, `enclosed`, `maxNozzleTemperature`, `layerHeight` range, `defaultProcess`, `defaultMaterials` |
| `presets` | `machine`, `plate`? | `process` and `materials` presets for that machine; each has `id`, `name`, and `values`: the catalogue settings it sets, by catalogue id. Materials also carry `material`, `vendor`, `filamentId`, `support` and `nozzleTemperature` |
| `settingMap` | `machine` | `settings`: for each catalogue setting the plugin can express, its slicer `keys`, the `scopes` it accepts, the `options` it takes (for a choice) and a `note` |
| `purge` | `machine`, `slots` | `matrix`: n×n in mm³ for the n slots, row = from, column = to |
| `export` | `job`, `files`, `format`, `output`?, `slicerVersion`? | `file` (the project written), `warnings` |
| `import` | `file`, `meshDir`? | `job`, `files`, `warnings`: a job read from a slicer project (defined, not yet used) |
| `discover` | `timeoutMs`? | `printers`: those found on the local network, each with `id` (its serial), `name`, `model` (a `machines` model, when known), `reportedModel`, `address`, `notes`, `account`? (true when the printer is tied to an online account) and `access`? (the printer's own access fields, when they differ from the manifest's). Offered under the capability `discovery` |
| `presetPack` | `machine` | `needed`?: the pack the plugin needs before it can answer `presets`, `settingMap`, `purge` or `export` for that machine, as `id`, `path` and `bytes`?; absent when it needs none or has it. Offered when the manifest has `presetPacks` |
| `addPresetPack` | `id`, `file` | `{}`: the plugin loads the pack, or refuses it with `invalidParams`. Offered when the manifest has `presetPacks` |
| `printerState` | `printer` (`id`, `address`, `model`?), `access`?, `timeoutMs`? | `status` (`ok`, `accessRequired`, `accessRefused` or `unreachable`), `message`?, `state`?: what the printer reports. Offered when the manifest has `printerState` (see Reading a printer) |
| `artwork` | `machineModel` | `picture`?: `image` (inline), `mediaType` (`image/png`, `image/jpeg` or `image/svg+xml`) and `monochrome`? (a one-colour mark a host may draw in its own text colour); absent when the plugin has no picture for that model. `logo`?: the maker's logo for that model, the same shape, for a host to show beside the picture (since v0.6.0). Offered when the manifest sets `artwork` |

`discover` listens for up to `timeoutMs` (the plugin's default when absent, a few seconds) and answers with every printer heard, once each. It only listens and reads what printers announce: it never connects to a printer, signs in, or sends one anything. A printer doesn't report its nozzle, so `model` names a model, not a machine; the host picks the machine with the user. A plugin in a browser can't listen, so it leaves `discovery` out.

`presets` takes an optional `plate`, a plate id of the machine, so per-filament values that depend on the plate (plate temperatures) fit it; absent, the machine's first plate.

### Reading a printer

A plugin whose manifest has `printerState` can read one of its printers once: the nozzle fitted, the build plate and the filament loaded in each unit. The manifest's `printerState.access` lists what to ask the user for first (each field an `id`, a `label`, a `hint`? and `secret`?, true for a value to mask and keep in secure storage); a printer from `discover` may name its own `access` instead. An empty list means no sign-in.

The host sends `printerState` with the printer's `id`, `address` and `model` (when known), the user's answers in `access` keyed by field `id`, and `timeoutMs`. The plugin connects, reads, disconnects and answers with a `status`:

| `status` | When |
| --- | --- |
| `ok` | The printer answered; `state` holds what it reported |
| `accessRequired` | An access field the printer needs was left out; the host asks the user and tries again |
| `accessRefused` | The printer refused the values given |
| `unreachable` | Nothing answered at the address within `timeoutMs` |

These are results, not errors: `internal` is for the plugin failing, and `invalidParams` for params it can't use. `message` is a sentence for the user.

Every field of `state` is optional, because printers differ in what they report:

| Field | |
| --- | --- |
| `machine` | The plugin's machine id for the printer as fitted, when it can tell |
| `nozzles` | Each fitted nozzle: `position` (from 1), `diameter`?, `variant`? (one of the machine's `nozzleVariants`), `material`? (one of its `nozzleMaterials`) |
| `plate` | `id`? (a plate id of the machine), `name`?, and `certainty`: `observed` (on the bed now) or `lastSeen` (the last job's plate, a suggestion) |
| `units` | Where filament is loaded: each with a stable `id`, a `name`, a `kind` (`feeder` or `external`) and its `slots`, empty ones included |
| `firmware`, `notes` | As reported, and anything else worth showing |

A slot has a `position` (from 1), `loaded`, and as far as the printer reports them: `material` (the material preset the plugin matched, by id), `match` (`exact`: by the reported filament id; `byType`: a generic preset of the reported type; `none`), `filamentId`, `materialType`, `name`, `vendor`, `colours`, `nozzleTemperature` (a range, °C), `spoolWeight` (g), `remaining` (percent) and `tagged` (the spool's details came from its tag).

Access values are secrets. A plugin never logs them, writes them anywhere, or repeats them in a reply, a message or an error; the Rust crate's `Secret` type keeps them out of `Debug` output. The host stores them (Shape Setter uses the system keychain) and sends them only in `printerState`. A plugin in a browser can't connect to a printer, so it leaves `printerState` out of its manifest.

### Files

A file is `{"path":"/abs/path"}` where the plugin can read and write the file system, or `{"base64":"…"}` where it can't (the browser). In `export`, `files` maps each model's `mesh` key to a binary STL; `output` is the path to write, or left out to get the file back inline as `base64`. `format` is an id from the manifest's `exportFormats`. `slicerVersion` is the installed slicer's version, so the file names the version the slicer expects. The manifest's optional `slicers` names the slicers a plugin's projects open in, in order: each has a display `name`, the `formats` (ids from `exportFormats`) it opens, and a `macos` block with the `bundleIds` and `appNames` (`BambuStudio.app`, looked for in `/Applications` and `~/Applications`) to look for and the `Info.plist` `versionKey` to read the version from (absent: `CFBundleShortVersionString`). A host uses the first slicer that is installed and opens the export's `format`: it passes the version string as read in `slicerVersion` and opens the exported project in that app. It leaves `slicerVersion` out when none is found or it can't look (the web). The plugin checks the version and ignores one it can't use. A host that ignores `slicers` keeps working.

A native host sends meshes as paths and gives `output`; a web host always sends them inline and never gives `output`, and the plugin returns the project inline. The conformance checks run in either mode to match (`shapesetter-plugin-conformance` takes `--inline` for the web one; see [spec/conformance.md](spec/conformance.md)).

### Preset packs

Some plugins keep their presets in packs: files too large to ship in the plugin itself. A plugin whose manifest has `presetPacks` lets the host supply them, so a host can serve a pack from its own deploy or cache and the plugin needs no network access. A plugin that needs none leaves `presetPacks` out, and a host never calls the two methods on it.

- `presetPack` takes a machine and answers `needed`: a pack `id` (a stable name for the pack and its content, such as `02.09.02.62/bambu-lab-p2s`; new content gets a new id, so a host can cache by id for good), its `path` among the plugin's published files (relative, for a host that serves or bundles them) and its `bytes` when known. `needed` is absent when the plugin needs no pack for that machine or already has it.
- `addPresetPack` takes that `id` and the pack as a file (a path natively, `{"base64":…}` on the web). The plugin loads it, or answers `invalidParams` for a pack it didn't ask for or can't read (another release, bad data).

How a plugin picks between the host's packs and fetching its own:

1. A host that supplies packs calls `presetPack` for a machine before `presets`, `settingMap`, `purge` or `export` on it, and `addPresetPack` when a pack comes back.
2. A pack the host added is used, and never fetched.
3. A plugin whose manifest says `"fetches": true` fetches a pack the host hasn't added by the time a request needs it, from wherever its host pointed it at start (outside the protocol, such as a base URL passed to the worker). A host that never calls these methods (v0.2.0 hosts among them) keeps working with it. A host that prefers fetching simply doesn't call them.
4. A plugin with `fetches` false or absent needs the host to supply its packs. Without one, it answers those requests with `internal` and a message saying the presets aren't loaded.

An example, on the web:

```json
{"id":1,"result":{"id":"bambu","…":"…","presetPacks":{"fetches":true}}}
{"protocol":1,"id":2,"method":"presetPack","params":{"machine":"bambu-p2s-0.4"}}
{"id":2,"result":{"needed":{"id":"02.09.02.62/bambu-lab-p2s","path":"presets/02.09.02.62/bambu-lab-p2s.json","bytes":48211}}}
{"protocol":1,"id":3,"method":"addPresetPack","params":{"id":"02.09.02.62/bambu-lab-p2s","file":{"base64":"eyJwcm9jZXNzIjpbXX0="}}}
{"id":3,"result":{}}
{"protocol":1,"id":4,"method":"presetPack","params":{"machine":"bambu-p2s-0.4"}}
{"id":4,"result":{}}
{"protocol":1,"id":5,"method":"presets","params":{"machine":"bambu-p2s-0.4"}}
{"id":5,"result":{"process":[…],"materials":[…]}}
```

The first line is the `manifest` answer, abridged. A Rust plugin that builds `Manifest` with a struct literal adds `preset_packs: None` (or `..Default::default()`).

## The job

The job is what the user is printing and every setting they changed, independent of any slicer. Its schema is [`schemas/job.schema.json`](schemas/job.schema.json); `schema` is 1.

| Field | |
| --- | --- |
| `title` | Shown as the plate or project name |
| `machine` | `plugin`, `id` (from `machines`), `plate` (optional; the machine's default otherwise), `nozzleVariant` (optional, one of the machine's `nozzleVariants`; its first otherwise), `slots`: one per loaded filament, each `material` (a preset id from `presets`) and `colour` (`#RRGGBB`) |
| `presets.process` | The base process preset |
| `models` | `id`, `name`, `mesh` (a key in `files`), `slot` (from 1), `plate` (the project plate it goes on, from 1; plate 1 when left out), `position` (bed X/Y in mm on its plate; the plugin places it when left out), `rotationZ` (degrees) |
| `changes` | Changes against the presets, in order; a later change to the same setting and scope wins |

A job may spread its models over several plates of one project. A model's `plate` numbers the project plate it goes on, from 1; left out, it is plate 1, so a job that numbers no plates is a one-plate job as before. It is not `machine.plate`, the build plate type, which every plate of the project shares. A host sends a model on a plate above 1 only to a plugin whose manifest sets `multiPlate`; a plugin without it writes one plate. A plugin that sets it writes as many plates as the highest `plate` in the job, puts each model on its own plate (an empty plate number gives an empty plate), places each plate's unpositioned models on that plate, and refuses plate `0` with `invalidParams`.

A change is `setting` (a catalogue id, e.g. `infill.density`), `scope`, `value`, `by` (`user`, `claude`, `rules` or `import`) and an optional `reason`. Scopes:

| `kind` | Fields | Applies to |
| --- | --- | --- |
| `project` | | The whole project: every model on every plate |
| `slot` | `slot` | One filament slot (material settings such as temperatures) |
| `model` | `model` | One model |
| `heightRange` | `model`, `minZ`, `maxZ` | One model between two heights, mm from its base |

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
