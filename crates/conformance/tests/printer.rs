//! Reading a printer and printer pictures in the conformance checks, against a fake plugin that
//! never touches the network.

use shapestudio_plugin_conformance::{Report, run_in_memory, scratch_dir};
use shapestudio_plugin_minimal::Minimal;
use shapestudio_protocol::serve::{Answer, Plugin, invalid};
use shapestudio_protocol::*;

/// How the fake reader behaves.
#[derive(Clone, Copy, Default)]
struct Faults {
    /// Answer `ok` with a state for any address.
    answers_anything: bool,
    /// Put the access value it was given into its message.
    echoes_access: bool,
    /// Read without the access field instead of asking for it.
    ignores_access: bool,
    /// Answer a refused read with an error instead of a status.
    errors: bool,
    /// Have no picture for any model.
    no_picture: bool,
}

struct Reader(Faults);

impl Plugin for Reader {
    fn manifest(&self) -> Manifest {
        let mut m = Minimal.manifest();
        m.id = "reader".into();
        m.printer_state = Some(PrinterStateSupport {
            access: vec![AccessField {
                id: "accessCode".into(),
                label: "Access code".into(),
                hint: Some("Shown on the printer's screen.".into()),
                secret: true,
            }],
        });
        m.artwork = true;
        m
    }

    fn machines(&mut self) -> Answer<MachinesResult> {
        Minimal.machines()
    }

    fn printer_state(&mut self, p: PrinterStateParams) -> Answer<PrinterStateResult> {
        let f = self.0;
        let code = p.access.get("accessCode");
        if code.is_none() && !f.ignores_access {
            return Ok(PrinterStateResult { status: ReadStatus::AccessRequired, message: None, state: None });
        }
        if f.errors {
            return Err((ErrorCode::Internal, "could not connect".into()));
        }
        let message = f.echoes_access.then(|| format!("Signed in with {}", code.map(Secret::expose).unwrap_or("")));
        if f.answers_anything {
            let state = PrinterState { firmware: Some("1.0".into()), ..Default::default() };
            return Ok(PrinterStateResult { status: ReadStatus::Ok, message, state: Some(state) });
        }
        Ok(PrinterStateResult { status: ReadStatus::Unreachable, message, state: None })
    }

    fn artwork(&mut self, p: ArtworkParams) -> Answer<ArtworkResult> {
        let known = Minimal.machines()?.machines.iter().any(|m| m.model == p.machine_model);
        if !known {
            return Err(invalid("no such model"));
        }
        if self.0.no_picture {
            return Ok(ArtworkResult::default());
        }
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;
        let picture =
            |monochrome| Picture { image: FileRef::inline(svg), media_type: "image/svg+xml".into(), monochrome };
        Ok(ArtworkResult { picture: Some(picture(false)), logo: Some(picture(true)) })
    }
}

fn run(faults: Faults, tag: &str) -> Report {
    let scratch = scratch_dir(tag);
    let report = run_in_memory(Reader(faults), &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    report
}

fn failed<'a>(report: &'a Report, name: &str) -> Option<&'a str> {
    report.checks.iter().find(|c| c.name == name && !c.passed).map(|c| c.detail.as_str())
}

#[test]
fn a_well_behaved_reader_passes() {
    let report = run(Faults::default(), "printer-good");
    assert!(report.passed(), "{:#?}", report.checks);
    let names: Vec<&str> = report.checks.iter().map(|c| c.name.as_str()).collect();
    for want in [
        "printerState without access",
        "printerState of a silent address",
        "artwork",
        "artwork refuses an unknown model",
    ] {
        assert!(names.contains(&want), "{names:?}");
    }
}

#[test]
fn a_plugin_with_no_picture_for_a_model_passes() {
    let report = run(Faults { no_picture: true, ..Default::default() }, "printer-no-picture");
    assert!(report.passed(), "{:#?}", report.checks);
    assert!(report.checks.iter().any(|c| c.name == "artwork" && c.detail == "no picture, no logo"));
}

#[test]
fn a_picture_and_a_logo_both_pass() {
    let report = run(Faults::default(), "printer-logo");
    let detail = &report.checks.iter().find(|c| c.name == "artwork").unwrap().detail;
    assert!(detail.starts_with("picture: ") && detail.contains(", logo: "), "{detail}");
}

#[test]
fn echoing_an_access_value_fails() {
    let report = run(Faults { echoes_access: true, ..Default::default() }, "printer-echo");
    assert_eq!(failed(&report, "printerState of a silent address"), Some("the reply repeats an access value"));
}

#[test]
fn claiming_to_read_a_silent_address_fails() {
    let report = run(Faults { answers_anything: true, ..Default::default() }, "printer-anything");
    assert!(failed(&report, "printerState of a silent address").is_some_and(|d| d.contains("not unreachable")));
}

#[test]
fn reading_without_the_access_field_fails() {
    let report = run(Faults { ignores_access: true, ..Default::default() }, "printer-ignores");
    assert!(failed(&report, "printerState without access").is_some_and(|d| d.contains("not accessRequired")));
}

#[test]
fn a_failed_read_must_be_a_status() {
    let report = run(Faults { errors: true, ..Default::default() }, "printer-errors");
    assert!(
        failed(&report, "printerState of a silent address").is_some_and(|d| d.contains("a failed read is a status"))
    );
}

#[test]
fn a_plugin_without_printer_state_is_not_asked() {
    let scratch = scratch_dir("printer-minimal");
    let report = run_in_memory(Minimal, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(report.passed(), "{:#?}", report.checks);
    assert!(!report.checks.iter().any(|c| c.name.starts_with("printerState") || c.name.starts_with("artwork")));
}

#[test]
fn repeated_access_field_ids_fail_the_manifest() {
    struct Twice;
    impl Plugin for Twice {
        fn manifest(&self) -> Manifest {
            let mut m = Reader(Faults::default()).manifest();
            let field = m.printer_state.as_ref().unwrap().access[0].clone();
            m.printer_state.as_mut().unwrap().access.push(field);
            m
        }
    }
    let scratch = scratch_dir("printer-twice");
    let report = run_in_memory(Twice, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(failed(&report, "manifest").is_some_and(|d| d.contains("repeat")), "{:#?}", report.checks);
}
