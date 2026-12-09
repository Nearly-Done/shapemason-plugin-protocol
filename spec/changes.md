# Changes

Each tag's additions, newest first. Every addition keeps the protocol at version 1: a plugin or host built against the previous tag keeps working with one built against the next, and uses an addition only once it opts in.

The Rust crate is at 0.x, so a minor tag may still need a small source change from Rust code that builds the crate's structs field by field. Each entry says so where it does.

## Since v0.2.0

### Message transport for browser workers (#2)

The protocol runs over `postMessage` as well as over a pipe: one JSON string per message, the same requests and responses (PROTOCOL.md, "Over messages (browser workers)").

- **Plugin:** a browser build calls `serve::handle_message(&mut plugin, &message)` from its `onmessage` handler and posts the returned string back; a message that isn't a string is answered with `invalidRequest` by the worker's own glue. A native plugin changes nothing.
- **Host:** a web host posts each request as a string and waits for its reply before the next. A Rust host can implement `client::Transport` for its channel and use `Client<T>`; `ProcessClient` still works as before (it is `Client<ProcessTransport>`). `client::MemoryTransport` runs a plugin in process for tests.
- **Conformance:** `run_with(client, scratch)` runs the checks over any transport; `run_in_memory(plugin, scratch)` over the in-memory channel.
