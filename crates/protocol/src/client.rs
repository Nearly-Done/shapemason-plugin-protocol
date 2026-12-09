//! The app's side of the wire: start a plugin's program and exchange lines with it.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde::de::DeserializeOwned;

use crate::PROTOCOL_VERSION;
use crate::envelope::{Call, ErrorBody, Request, Response};

#[derive(Debug)]
pub enum ClientError {
    /// The program could not be started, or the pipe broke.
    Io(String),
    /// The plugin answered with something the protocol doesn't allow.
    Protocol(String),
    /// The plugin refused or failed the request.
    Plugin(ErrorBody),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Io(m) => write!(f, "plugin I/O: {m}"),
            ClientError::Protocol(m) => write!(f, "plugin broke the protocol: {m}"),
            ClientError::Plugin(e) => write!(f, "{}", e.message),
        }
    }
}

impl std::error::Error for ClientError {}

/// A running plugin. Dropping it closes its input, which ends it.
pub struct ProcessClient {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl ProcessClient {
    pub fn spawn(program: &Path) -> Result<ProcessClient, ClientError> {
        let mut child = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| ClientError::Io(format!("{}: {e}", program.display())))?;
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
        Ok(ProcessClient { child, stdin, stdout, next_id: 1 })
    }

    /// Send one call and read its response line.
    pub fn send(&mut self, call: Call) -> Result<Response, ClientError> {
        let id = self.next_id;
        self.next_id += 1;
        let req = Request { protocol: PROTOCOL_VERSION, id, call };
        let mut line = serde_json::to_string(&req).map_err(|e| ClientError::Protocol(e.to_string()))?;
        line.push('\n');
        let stdin = self.stdin.as_mut().ok_or_else(|| ClientError::Io("input closed".into()))?;
        stdin.write_all(line.as_bytes()).and_then(|_| stdin.flush()).map_err(|e| ClientError::Io(e.to_string()))?;
        let mut answer = String::new();
        let n = self.stdout.read_line(&mut answer).map_err(|e| ClientError::Io(e.to_string()))?;
        if n == 0 {
            return Err(ClientError::Io("the plugin ended without answering".into()));
        }
        let resp: Response =
            serde_json::from_str(&answer).map_err(|e| ClientError::Protocol(format!("unreadable response: {e}")))?;
        if resp.id != id {
            return Err(ClientError::Protocol(format!("answered id {} to request {id}", resp.id)));
        }
        Ok(resp)
    }

    /// Send one call and decode its result as `T`.
    pub fn call<T: DeserializeOwned>(&mut self, call: Call) -> Result<T, ClientError> {
        let method = call.method();
        let resp = self.send(call)?;
        decode(method, resp)
    }
}

/// A response's result as `T`, or its error.
pub fn decode<T: DeserializeOwned>(method: &str, resp: Response) -> Result<T, ClientError> {
    match (resp.result, resp.error) {
        (_, Some(e)) => Err(ClientError::Plugin(e)),
        (Some(v), None) => serde_json::from_value(v)
            .map_err(|e| ClientError::Protocol(format!("{method} result doesn't match the protocol: {e}"))),
        (None, None) => Err(ClientError::Protocol(format!("{method} response has neither result nor error"))),
    }
}

impl Drop for ProcessClient {
    fn drop(&mut self) {
        self.stdin.take();
        let _ = self.child.wait();
    }
}
