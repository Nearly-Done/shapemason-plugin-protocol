# Shape Studio plugin protocol

How [Shape Studio](https://github.com/Nearly-Done/shape-studio) talks to printer and slicer plugins. Its Build mode prepares models for printing, but Shape Studio's core knows nothing about any one printer family; a plugin is a separate program that answers its questions (which printers, which presets, which settings it can express, what to purge) and writes the project file the slicer opens.

| Path | What |
| --- | --- |
| [`PROTOCOL.md`](PROTOCOL.md) | The protocol: framing, methods, the job file, errors |
| [`schemas/`](schemas) | JSON Schemas for every message and the job file, generated from the Rust types |
| `crates/protocol` | `shapestudio-protocol`: the Rust types, a request loop for plugins (`serve_stdio`, or `handle_message` for a browser worker) and a client for hosts over a process or an in-memory message channel |
| `crates/conformance` | `shapestudio-plugin-conformance <program>`: checks a plugin answers every method it claims, correctly |
| `examples/minimal-plugin` | The smallest plugin that passes: one machine, one preset, a plain-text export |

A plugin can be written in any language: it reads one JSON request per line on standard input and writes one JSON response per line on standard output. In Rust it is a type that implements `shapestudio_protocol::Plugin` and a one-line `main`:

```rust
fn main() {
    shapestudio_protocol::serve_stdio(&mut MyPlugin::default());
}
```

Name the program `shapestudio-plugin-<id>`, `<id>` being the `id` in its manifest. Shape Studio finds it by that name on `SHAPESTUDIO_PLUGIN_PATH`, beside the app, or in `~/Library/Application Support/ShapeStudio/Plugins`.

Check it with:

```bash
cargo run -p shapestudio-plugin-conformance -- path/to/your-plugin
```

## Development

Needs Rust (the version in `rust-toolchain.toml`). `make check` runs rustfmt, clippy, the tests (including conformance against the example) and checks `schemas/` is up to date; `make schemas` regenerates them after a change to the types.

## Licence

Dual-licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option, so plugins under any licence can use it.
