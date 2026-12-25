//! The Shape Studio plugin protocol, version 1.
//!
//! A plugin is a separate program that adds one printer family or slicer to Shape Studio. The app
//! starts it and talks to it over standard input and output: one JSON [`Request`] per line in, one
//! JSON [`Response`] per line out, until standard input closes. Nothing else is shared: no library
//! is loaded, no memory is shared, so each plugin is a separate work under its own licence.
//!
//! [`PROTOCOL.md`](https://github.com/Nearly-Done/shape-studio-plugin-protocol/blob/main/PROTOCOL.md)
//! describes the protocol in words; `schemas/` holds the same types as JSON Schema, generated from
//! this crate (`cargo run --bin shapestudio-protocol-schemas`).

pub mod client;
pub mod envelope;
pub mod files;
pub mod job;
pub mod machine;
pub mod manifest;
pub mod methods;
pub mod printer;
pub mod serve;

pub use envelope::{Call, ErrorBody, ErrorCode, Request, Response};
pub use files::FileRef;
pub use job::{Author, Change, Job, JobMachine, JobModel, JobPresets, Scope, Slot};
pub use machine::{Machine, Plate, Range};
pub use manifest::{Capability, ExportFormat, MacosApp, Manifest, PresetPacks, Slicer};
pub use methods::*;
pub use printer::{
    AccessField, ArtworkParams, ArtworkResult, Certainty, FilamentUnit, InstalledNozzle, Match, Picture, PlateReading,
    PrinterState, PrinterStateParams, PrinterStateResult, PrinterStateSupport, PrinterTarget, ReadStatus, Secret,
    UnitKind, UnitSlot,
};

/// The protocol version this crate speaks. A request carries it; a plugin answers a request for a
/// version it doesn't speak with [`ErrorCode::UnsupportedProtocol`].
pub const PROTOCOL_VERSION: u32 = 1;

/// The job file's schema version ([`Job::schema`]).
pub const JOB_SCHEMA: u32 = 1;
