// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/sim_ws.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A WebSocket server in memory for the printers that push their state, on top of the printer in memory of `sim`: it answers the opening handshake, reads the masked frames of the
//! client and pushes frames of its own as time of the printer goes by. It is a stream that reads and writes (what [`crate::ws::WebSocket`] takes), so the client is tried with no
//! network at all. What it says is made up from the descriptions of the protocols; no real printer has said it.

use crate::sim::{Shared, SimMoonraker};
use crate::transport::{HttpRequest, HttpTransport, Method};
use crate::ws::accept_of;
use p3dp_core::json::{self, Value};
use std::collections::VecDeque;
use std::io::{Read, Write};

/// What the server in memory speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsKind {
    /// The JSON-RPC of Moonraker: a subscription, its answer and `notify_status_update` after it.
    Moonraker,
    /// The stream of events of the EH3D server: a `hello` with the jobs when it opens and a `job` event at every change of the one job that runs.
    Eh3dServer,
}

/// How far the printer in memory moves on between two pushes, in seconds.
const STEP_S: f64 = 30.0;

/// An unmasked frame of the server.
fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![0x80 | opcode];
    match payload.len() {
        n if n < 126 => f.push(n as u8),
        n => {
            f.push(126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
    }
    f.extend_from_slice(payload);
    f
}

/// The server in memory.
#[derive(Debug)]
pub struct SimWsServer {
    core: Shared,
    kind: WsKind,
    inbox: Vec<u8>,
    out: VecDeque<u8>,
    opened: bool,
    live: bool,
    closed_sent: bool,
    updates_left: usize,
    percent: u64,
    /// The texts the client sent, in order.
    pub heard: Vec<String>,
}

impl SimWsServer {
    /// A server that pushes `updates` changes after the subscription and then closes.
    pub fn new(core: Shared, kind: WsKind, updates: usize) -> SimWsServer {
        SimWsServer {
            core,
            kind,
            inbox: Vec::new(),
            out: VecDeque::new(),
            opened: false,
            live: false,
            closed_sent: false,
            updates_left: updates,
            percent: 10,
            heard: Vec::new(),
        }
    }

    fn push(&mut self, bytes: Vec<u8>) {
        self.out.extend(bytes);
    }

    fn text(&mut self, t: &str) {
        self.push(frame(0x1, t.as_bytes()));
    }

    /// The objects of the printer in memory, as Moonraker reports them.
    fn moonraker_status(&self) -> Value {
        let mut t = SimMoonraker::new(self.core.clone());
        let req = HttpRequest::new(
            Method::Get,
            "/printer/objects/query?print_stats&extruder&heater_bed&virtual_sdcard&webhooks",
        );
        let body = t.send(&req).map(|r| r.text()).unwrap_or_default();
        json::parse(&body)
            .ok()
            .and_then(|v| v.path(&["result", "status"]).cloned())
            .unwrap_or(Value::Obj(Vec::new()))
    }

    /// The one job of the server in memory, as the server tells it.
    fn server_job(&self) -> String {
        format!(
            "{{\"id\":\"j1\",\"machine\":\"m1\",\"name\":\"cube\",\"state\":\"running\",\"percent\":{}}}",
            self.percent
        )
    }

    fn handshake(&mut self) -> bool {
        let Some(end) = self.inbox.windows(4).position(|w| w == b"\r\n\r\n") else {
            return false;
        };
        let head = String::from_utf8_lossy(&self.inbox[..end]).into_owned();
        self.inbox.drain(..end + 4);
        let key = head
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(n, _)| n.trim().eq_ignore_ascii_case("sec-websocket-key"))
            .map(|(_, v)| v.trim().to_string())
            .unwrap_or_default();
        let answer = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            accept_of(&key)
        );
        self.push(answer.into_bytes());
        self.opened = true;
        if self.kind == WsKind::Eh3dServer {
            let hello = format!("{{\"type\":\"hello\",\"jobs\":[{}]}}", self.server_job());
            self.text(&hello);
            self.live = true;
        }
        true
    }

    /// One masked frame of the client, when the inbox holds a whole one: its opcode and its text.
    fn client_frame(&mut self) -> Option<(u8, Vec<u8>)> {
        let b = &self.inbox;
        if b.len() < 2 {
            return None;
        }
        let (opcode, masked) = (b[0] & 0x0f, b[1] & 0x80 != 0);
        let (len, at) = match b[1] & 0x7f {
            126 if b.len() >= 4 => (usize::from(u16::from_be_bytes([b[2], b[3]])), 4),
            126 => return None,
            127 => return None,
            n => (usize::from(n), 2),
        };
        let mask_len = if masked { 4 } else { 0 };
        if b.len() < at + mask_len + len {
            return None;
        }
        let mask: [u8; 4] = if masked {
            [b[at], b[at + 1], b[at + 2], b[at + 3]]
        } else {
            [0; 4]
        };
        let payload: Vec<u8> = b[at + mask_len..at + mask_len + len]
            .iter()
            .enumerate()
            .map(|(i, x)| x ^ mask[i % 4])
            .collect();
        self.inbox.drain(..at + mask_len + len);
        Some((opcode, payload))
    }

    fn heard_text(&mut self, text: &str) {
        self.heard.push(text.to_string());
        if self.kind == WsKind::Moonraker {
            let Ok(v) = json::parse(text) else {
                return;
            };
            if v.get("method").and_then(Value::as_str) == Some("printer.objects.subscribe") {
                let id = v.get("id").and_then(Value::as_f64).unwrap_or(0.0);
                let answer = Value::object(vec![
                    ("jsonrpc", Value::Str("2.0".to_string())),
                    (
                        "result",
                        Value::object(vec![
                            ("eventtime", Value::Num(0.0)),
                            ("status", self.moonraker_status()),
                        ]),
                    ),
                    ("id", Value::Num(id)),
                ]);
                self.text(&answer.to_json());
                self.live = true;
            }
        }
    }

    fn process(&mut self) {
        if !self.opened && !self.handshake() {
            return;
        }
        while let Some((opcode, payload)) = self.client_frame() {
            match opcode {
                0x1 => {
                    let t = String::from_utf8_lossy(&payload).into_owned();
                    self.heard_text(&t);
                }
                0x8 => self.closed_sent = true,
                _ => {}
            }
        }
    }

    /// What the server says when the client is waiting and nothing is queued: the next change of the printer, or the end.
    fn produce(&mut self) {
        if !self.live || self.closed_sent {
            return;
        }
        if self.updates_left > 0 && self.kind == WsKind::Eh3dServer {
            self.updates_left -= 1;
            self.percent += 20;
            let event = format!("{{\"type\":\"job\",\"job\":{}}}", self.server_job());
            self.text(&event);
        } else if self.updates_left > 0 {
            self.updates_left -= 1;
            self.core.borrow_mut().advance(STEP_S);
            let note = Value::object(vec![
                ("jsonrpc", Value::Str("2.0".to_string())),
                ("method", Value::Str("notify_status_update".to_string())),
                (
                    "params",
                    Value::Arr(vec![self.moonraker_status(), Value::Num(0.0)]),
                ),
            ]);
            self.text(&note.to_json());
        } else {
            self.closed_sent = true;
            self.push(frame(0x8, &1000u16.to_be_bytes()));
        }
    }
}

impl Read for SimWsServer {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.out.is_empty() {
            self.produce();
        }
        let n = buf.len().min(self.out.len());
        for slot in buf.iter_mut().take(n) {
            *slot = self.out.pop_front().unwrap_or(0);
        }
        Ok(n)
    }
}

impl Write for SimWsServer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.inbox.extend_from_slice(buf);
        self.process();
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
