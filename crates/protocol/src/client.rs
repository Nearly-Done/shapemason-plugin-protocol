//! The app's side of the wire: reach a plugin over a [`Transport`] (a started program, or messages
//! to a worker) and exchange requests and responses with it.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc;

use serde::de::DeserializeOwned;

use crate::PROTOCOL_VERSION;
use crate::envelope::{Call, ErrorBody, Request, Response};
use crate::serve::{Plugin, handle_message};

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

/// One round trip to a plugin: a request as JSON text in, the response as JSON text out. The text
/// is the same JSON on every transport, without a trailing newline; how it travels (a line on a
/// pipe, a `postMessage` in a browser worker) is the transport's business.
pub trait Transport {
    fn exchange(&mut self, request: &str) -> Result<String, ClientError>;
}

/// The host's side of a plugin on any [`Transport`]: numbers requests and checks the answers.
pub struct Client<T: Transport> {
    transport: T,
    next_id: u64,
}

/// A plugin program started as a child process.
pub type ProcessClient = Client<ProcessTransport>;

impl Client<ProcessTransport> {
    pub fn spawn(program: &Path) -> Result<ProcessClient, ClientError> {
        Ok(Client::new(ProcessTransport::spawn(program)?))
    }
}

impl<T: Transport> Client<T> {
    pub fn new(transport: T) -> Client<T> {
        Client { transport, next_id: 1 }
    }

    /// Send one call and read its response.
    pub fn send(&mut self, call: Call) -> Result<Response, ClientError> {
        let id = self.next_id;
        self.next_id += 1;
        let req = Request { protocol: PROTOCOL_VERSION, id, call };
        let text = serde_json::to_string(&req).map_err(|e| ClientError::Protocol(e.to_string()))?;
        let answer = self.transport.exchange(&text)?;
        let resp: Response =
            serde_json::from_str(&answer).map_err(|e| ClientError::Protocol(format!("unreadable response: {e}")))?;
        if resp.id != id {
            return Err(ClientError::Protocol(format!("answered id {} to request {id}", resp.id)));
        }
        Ok(resp)
    }

    /// Send one call and decode its result as `R`.
    pub fn call<R: DeserializeOwned>(&mut self, call: Call) -> Result<R, ClientError> {
        let method = call.method();
        let resp = self.send(call)?;
        decode(method, resp)
    }
}

/// A running plugin program: one line each way over its standard input and output. Dropping it
/// closes its input, which ends it.
pub struct ProcessTransport {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl ProcessTransport {
    pub fn spawn(program: &Path) -> Result<ProcessTransport, ClientError> {
        let mut child = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| ClientError::Io(format!("{}: {e}", program.display())))?;
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
        Ok(ProcessTransport { child, stdin, stdout })
    }
}

impl Transport for ProcessTransport {
    fn exchange(&mut self, request: &str) -> Result<String, ClientError> {
        let stdin = self.stdin.as_mut().ok_or_else(|| ClientError::Io("input closed".into()))?;
        stdin
            .write_all(request.as_bytes())
            .and_then(|_| stdin.write_all(b"\n"))
            .and_then(|_| stdin.flush())
            .map_err(|e| ClientError::Io(e.to_string()))?;
        let mut answer = String::new();
        let n = self.stdout.read_line(&mut answer).map_err(|e| ClientError::Io(e.to_string()))?;
        if n == 0 {
            return Err(ClientError::Io("the plugin ended without answering".into()));
        }
        Ok(answer)
    }
}

impl Drop for ProcessTransport {
    fn drop(&mut self) {
        self.stdin.take();
        let _ = self.child.wait();
    }
}

/// A plugin running on its own thread, reached over channels that carry one JSON text per message,
/// the way a browser worker is reached over `postMessage`. It stands in for a worker in tests.
/// Dropping it closes the channel, which ends the thread.
pub struct MemoryTransport {
    to_plugin: Option<mpsc::Sender<String>>,
    from_plugin: mpsc::Receiver<String>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MemoryTransport {
    pub fn start<P: Plugin + Send + 'static>(mut plugin: P) -> MemoryTransport {
        let (to_plugin, requests) = mpsc::channel::<String>();
        let (responses, from_plugin) = mpsc::channel::<String>();
        let thread = std::thread::spawn(move || {
            for message in requests {
                if responses.send(handle_message(&mut plugin, &message)).is_err() {
                    break;
                }
            }
        });
        MemoryTransport { to_plugin: Some(to_plugin), from_plugin, thread: Some(thread) }
    }
}

impl Transport for MemoryTransport {
    fn exchange(&mut self, request: &str) -> Result<String, ClientError> {
        let tx = self.to_plugin.as_ref().ok_or_else(|| ClientError::Io("channel closed".into()))?;
        tx.send(request.to_string()).map_err(|_| ClientError::Io("the plugin ended".into()))?;
        self.from_plugin.recv().map_err(|_| ClientError::Io("the plugin ended without answering".into()))
    }
}

impl Drop for MemoryTransport {
    fn drop(&mut self) {
        self.to_plugin.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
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
