//! A ready-made request loop for plugins written in Rust. Implement [`Plugin`] and call [`serve`]
//! from `main`; any other language reads and writes the same lines itself.

use std::io::{BufRead, Write};

use crate::PROTOCOL_VERSION;
use crate::envelope::{Call, Empty, ErrorCode, Request, Response};
use crate::manifest::Manifest;
use crate::methods::*;
use crate::printer::{ArtworkParams, ArtworkResult, PrinterStateParams, PrinterStateResult};

/// A method's failure: its code and a sentence for the user.
pub type Failure = (ErrorCode, String);
pub type Answer<T> = Result<T, Failure>;

/// Shorthand for an [`ErrorCode::InvalidParams`] failure.
pub fn invalid(message: impl Into<String>) -> Failure {
    (ErrorCode::InvalidParams, message.into())
}

fn unsupported<T>(method: &str) -> Answer<T> {
    Err((ErrorCode::UnsupportedMethod, format!("this plugin does not offer {method}")))
}

/// What a plugin answers. Methods it doesn't offer keep the default, which refuses them.
pub trait Plugin {
    fn manifest(&self) -> Manifest;
    fn machines(&mut self) -> Answer<MachinesResult> {
        unsupported("machines")
    }
    fn presets(&mut self, _p: PresetsParams) -> Answer<PresetsResult> {
        unsupported("presets")
    }
    fn setting_map(&mut self, _p: MachineParams) -> Answer<SettingMapResult> {
        unsupported("settingMap")
    }
    fn purge(&mut self, _p: PurgeParams) -> Answer<PurgeResult> {
        unsupported("purge")
    }
    fn export(&mut self, _p: ExportParams) -> Answer<ExportResult> {
        unsupported("export")
    }
    fn import(&mut self, _p: ImportParams) -> Answer<ImportResult> {
        unsupported("import")
    }
    fn discover(&mut self, _p: DiscoverParams) -> Answer<DiscoverResult> {
        unsupported("discover")
    }
    /// The pack needed for a machine (manifest field `presetPacks`).
    fn preset_pack(&mut self, _p: MachineParams) -> Answer<PresetPackResult> {
        unsupported("presetPack")
    }
    /// Take a pack asked for by `preset_pack`; refuse others with [`invalid`].
    fn add_preset_pack(&mut self, _p: AddPresetPackParams) -> Answer<Empty> {
        unsupported("addPresetPack")
    }
    /// Read one printer (manifest field `printerState`). A refusal or a silent printer is a
    /// [`crate::ReadStatus`], not a failure. Never log or echo `access`.
    fn printer_state(&mut self, _p: PrinterStateParams) -> Answer<PrinterStateResult> {
        unsupported("printerState")
    }
    /// A picture of a printer model (manifest field `artwork`).
    fn artwork(&mut self, _p: ArtworkParams) -> Answer<ArtworkResult> {
        unsupported("artwork")
    }
}

/// Answer one request line.
pub fn handle(plugin: &mut dyn Plugin, line: &str) -> Response {
    // The id first, so even a request with bad params is answered under its own id.
    let id = serde_json::from_str::<serde_json::Value>(line)
        .ok()
        .and_then(|v| v.get("id").and_then(|i| i.as_u64()))
        .unwrap_or(0);
    let req: Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => return Response::err(id, ErrorCode::InvalidRequest, format!("not a protocol request: {e}")),
    };
    if req.protocol != PROTOCOL_VERSION {
        return Response::err(
            req.id,
            ErrorCode::UnsupportedProtocol,
            format!("protocol {} asked; this plugin speaks {PROTOCOL_VERSION}", req.protocol),
        );
    }
    fn reply<T: serde::Serialize>(id: u64, a: Answer<T>) -> Response {
        match a {
            Ok(r) => Response::ok(id, r),
            Err((code, message)) => Response::err(id, code, message),
        }
    }
    let id = req.id;
    match req.call {
        Call::Manifest(_) => Response::ok(id, plugin.manifest()),
        Call::Machines(_) => reply(id, plugin.machines()),
        Call::Presets(p) => reply(id, plugin.presets(p)),
        Call::SettingMap(p) => reply(id, plugin.setting_map(p)),
        Call::Purge(p) => reply(id, plugin.purge(p)),
        Call::Export(p) => reply(id, plugin.export(*p)),
        Call::Import(p) => reply(id, plugin.import(p)),
        Call::Discover(p) => reply(id, plugin.discover(p)),
        Call::PresetPack(p) => reply(id, plugin.preset_pack(p)),
        Call::AddPresetPack(p) => reply(id, plugin.add_preset_pack(p)),
        Call::PrinterState(p) => reply(id, plugin.printer_state(p)),
        Call::Artwork(p) => reply(id, plugin.artwork(p)),
    }
}

/// Answer one request message: the request as JSON text in, the response as JSON text out, no
/// newline either side. This is the whole of a plugin's side of the message transport (a browser
/// worker calls it from its `onmessage` handler and posts the result back), and it needs nothing
/// from the browser, so a plugin built for wasm can export it as is.
pub fn handle_message(plugin: &mut dyn Plugin, message: &str) -> String {
    let resp = handle(plugin, message);
    serde_json::to_string(&resp).expect("a response always serialises")
}

/// Read requests from `input` and write responses to `output` until `input` ends.
pub fn serve(plugin: &mut dyn Plugin, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let resp = handle(plugin, &line);
        serde_json::to_writer(&mut output, &resp)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}

/// [`serve`] over standard input and output: the whole of a Rust plugin's `main`.
pub fn serve_stdio(plugin: &mut dyn Plugin) -> std::io::Result<()> {
    serve(plugin, std::io::stdin().lock(), std::io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Capability, Manifest};

    struct Tiny;
    impl Plugin for Tiny {
        fn manifest(&self) -> Manifest {
            Manifest {
                id: "tiny".into(),
                name: "Tiny".into(),
                version: "0.0.0".into(),
                licence: "MIT".into(),
                source: "-".into(),
                protocols: vec![1],
                capabilities: vec![Capability::Machines],
                export_formats: vec![],
                slicers: vec![],
                preset_packs: None,
                multi_plate: false,
                printer_state: None,
                artwork: false,
            }
        }
    }

    #[test]
    fn answers_manifest_and_refuses_the_rest() {
        let r = handle(&mut Tiny, r#"{"protocol":1,"id":7,"method":"manifest","params":{}}"#);
        assert_eq!(r.id, 7);
        assert_eq!(r.result.unwrap()["id"], "tiny");
        let r = handle(&mut Tiny, r#"{"protocol":1,"id":8,"method":"machines","params":{}}"#);
        assert_eq!(r.error.unwrap().code, ErrorCode::UnsupportedMethod);
        let r = handle(&mut Tiny, r#"{"protocol":2,"id":9,"method":"manifest","params":{}}"#);
        assert_eq!(r.error.unwrap().code, ErrorCode::UnsupportedProtocol);
        let r = handle(&mut Tiny, r#"{"protocol":1,"id":10,"method":"presets","params":{}}"#);
        assert_eq!((r.id, r.error.unwrap().code), (10, ErrorCode::InvalidRequest));
    }

    #[test]
    fn message_in_message_out() {
        let out = handle_message(&mut Tiny, r#"{"protocol":1,"id":5,"method":"manifest","params":{}}"#);
        assert!(!out.contains('\n'));
        assert_eq!(serde_json::from_str::<serde_json::Value>(&out).unwrap()["id"], 5);
    }

    #[test]
    fn requests_round_trip() {
        let req =
            Request { protocol: 1, id: 3, call: Call::Presets(PresetsParams { machine: "m".into(), plate: None }) };
        let text = serde_json::to_string(&req).unwrap();
        assert_eq!(text, r#"{"protocol":1,"id":3,"method":"presets","params":{"machine":"m"}}"#);
        assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), req);
        let req = Request { protocol: 1, id: 4, call: Call::Discover(DiscoverParams { timeout_ms: Some(500) }) };
        let text = serde_json::to_string(&req).unwrap();
        assert_eq!(text, r#"{"protocol":1,"id":4,"method":"discover","params":{"timeoutMs":500}}"#);
        assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), req);
        let r = handle(&mut Tiny, r#"{"protocol":1,"id":11,"method":"discover","params":{}}"#);
        assert_eq!(r.error.unwrap().code, ErrorCode::UnsupportedMethod);
    }

    #[test]
    fn printer_state_and_artwork_parse_and_default_to_unsupported() {
        let lines = [
            (
                r#"{"protocol":1,"id":1,"method":"printerState","params":{"printer":{"id":"S","address":"10.0.0.2","model":"P"},"access":{"code":"x"},"timeoutMs":500}}"#,
                "printerState",
            ),
            (r#"{"protocol":1,"id":2,"method":"artwork","params":{"machineModel":"P"}}"#, "artwork"),
            (r#"{"protocol":1,"id":3,"method":"presets","params":{"machine":"m","plate":"pei"}}"#, "presets"),
        ];
        for (line, method) in lines {
            let req: Request = serde_json::from_str(line).unwrap();
            assert_eq!(req.call.method(), method);
            assert_eq!(serde_json::to_string(&req).unwrap(), line);
            assert_eq!(handle(&mut Tiny, line).error.unwrap().code, ErrorCode::UnsupportedMethod);
        }
    }

    #[test]
    fn preset_pack_requests_parse_and_default_to_unsupported() {
        let lines = [
            (r#"{"protocol":1,"id":1,"method":"presetPack","params":{"machine":"m"}}"#, "presetPack"),
            (
                r#"{"protocol":1,"id":2,"method":"addPresetPack","params":{"id":"a/b","file":{"base64":"e30="}}}"#,
                "addPresetPack",
            ),
        ];
        for (line, method) in lines {
            let req: Request = serde_json::from_str(line).unwrap();
            assert_eq!(req.call.method(), method);
            assert_eq!(serde_json::to_string(&req).unwrap(), line);
            assert_eq!(handle(&mut Tiny, line).error.unwrap().code, ErrorCode::UnsupportedMethod);
        }
        let r = PresetPackResult { needed: None };
        assert_eq!(serde_json::to_string(&r).unwrap(), "{}");
        let r: PresetPackResult = serde_json::from_str(r#"{"needed":{"id":"i","path":"p"}}"#).unwrap();
        assert_eq!(r.needed.unwrap().bytes, None);
    }
}
