# Shape Setter plugin protocol

How [Shape Setter](https://github.com/Nearly-Done/shapesetter) talks to printer and slicer plugins. Shape Setter's core knows nothing about any one printer family; a plugin is a separate program that answers its questions (which printers, which presets, which settings it can express, what to purge) and writes the project file the slicer opens.

| Path | What |
| --- | --- |
| [`PROTOCOL.md`](PROTOCOL.md) | The protocol: framing, methods, the job file, errors |
| [`schemas/`](schemas) | JSON Schemas for every message and the job file, generated from the Rust types |
| `crates/protocol` | `shapesetter-protocol`: the Rust types, a request loop for plugins (`serve_stdio`, or `handle_message` for a browser worker) and a client for hosts over a process or an in-memory message channel |
| `crates/conformance` | `shapesetter-plugin-conformance <program>`: checks a plugin answers every method it claims, correctly |
| `examples/minimal-plugin` | The smallest plugin that passes: one machine, one preset, a plain-text export |

A plugin can be written in any language: it reads one JSON request per line on standard input and writes one JSON response per line on standard output. In Rust it is a type that implements `shapesetter_protocol::Plugin` and a one-line `main`:

```rust
fn main() {
    shapesetter_protocol::serve_stdio(&mut MyPlugin::default());
}
```

Check it with:

```bash
cargo run -p shapesetter-plugin-conformance -- path/to/your-plugin
```

## Development

Needs Rust (the version in `rust-toolchain.toml`). `make check` runs rustfmt, clippy, the tests (including conformance against the example) and checks `schemas/` is up to date; `make schemas` regenerates them after a change to the types.

## Licence

Dual-licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option, so plugins under any licence can use it.
