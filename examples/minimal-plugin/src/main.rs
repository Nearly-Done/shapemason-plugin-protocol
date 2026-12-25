//! The smallest Shape Studio plugin: a manifest and one made-up printer. Copy it to start your own.
//!
//! Try it from a terminal:
//!
//! ```sh
//! echo '{"protocol":1,"id":1,"method":"machines","params":{}}' | cargo run -q -p shapestudio-plugin-minimal
//! ```

use shapestudio_plugin_minimal::Minimal;
use shapestudio_protocol::serve::serve_stdio;

fn main() -> std::io::Result<()> {
    serve_stdio(&mut Minimal)
}
