// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/sockjs.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The SockJS socket of OctoPrint, from the public description of the SockJS protocol and the push messages that OctoPrint documents: the server opens with `o`, keeps the line
//! with `h`, sends its messages as `a["<json>"]` and closes with `c[code,"reason"]`; the client sends its messages as a JSON array of strings. OctoPrint asks a session that is not a
//! guest to say who it is with `{"auth":"user:session"}`, and then pushes `connected`, `history` and, every moment, `current` with the state, the temperatures and the progress.
//!
//! Only the raw WebSocket transport of SockJS is read, over a [`TextSocket`] (the small client of `ws`, or the secure one of `p3dp-tls`). It has only been run against a server in memory (`sim_ws`), never against a printer.

use crate::error::LinkError;
use crate::state_map::{self, OctoFlags};
use crate::types::{Family, JobInfo, PrinterState, Temperature};
use crate::ws::TextSocket;
use p3dp_core::json::{self, Value};
use p3dp_core::machine::Zone;

/// What a text frame of the server is.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// The session is open.
    Open,
    Heartbeat,
    /// Messages of the application (each one a JSON text).
    Messages(Vec<String>),
    /// The server closes the session.
    Close {
        code: u32,
        reason: String,
    },
}

fn bad(what: &str) -> LinkError {
    LinkError::BadReply(format!("sockjs: {what}"))
}

/// The frame a text of the server is. A prefix that is not one of the five, and an array that is not what the prefix says, are errors.
pub fn decode(text: &str) -> Result<Frame, LinkError> {
    let mut chars = text.chars();
    let Some(kind) = chars.next() else {
        return Err(bad("an empty frame"));
    };
    let rest = chars.as_str();
    match kind {
        'o' if rest.is_empty() => Ok(Frame::Open),
        'h' if rest.is_empty() => Ok(Frame::Heartbeat),
        'a' => {
            let v = json::parse(rest).map_err(|_| bad("the messages are not JSON"))?;
            let list = v
                .as_array()
                .ok_or_else(|| bad("the messages are not a list"))?;
            list.iter()
                .map(|m| {
                    m.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| bad("a message that is not text"))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Frame::Messages)
        }
        'm' => {
            let v = json::parse(rest).map_err(|_| bad("the message is not JSON"))?;
            v.as_str()
                .map(|m| Frame::Messages(vec![m.to_string()]))
                .ok_or_else(|| bad("a message that is not text"))
        }
        'c' => {
            let v = json::parse(rest).map_err(|_| bad("the close is not JSON"))?;
            let list = v.as_array().ok_or_else(|| bad("the close is not a list"))?;
            let code = list
                .first()
                .and_then(Value::as_f64)
                .filter(|c| c.is_finite() && *c >= 0.0)
                .ok_or_else(|| bad("the close has no code"))?;
            let reason = list.get(1).and_then(Value::as_str).unwrap_or("");
            Ok(Frame::Close {
                code: code as u32,
                reason: reason.chars().take(200).collect(),
            })
        }
        _ => Err(bad("a frame that is not one of o, h, a, m or c")),
    }
}

/// A message of the client: a JSON array with one string, the JSON text of the message.
pub fn encode_message(json_text: &str) -> String {
    Value::Arr(vec![Value::Str(json_text.to_string())]).to_json()
}

/// The message that says who the session is, with the user and the session key that OctoPrint gave at login.
pub fn auth_message(user: &str, session: &str) -> String {
    let inner = Value::object(vec![("auth", Value::Str(format!("{user}:{session}")))]);
    encode_message(&inner.to_json())
}

fn flag(flags: &Value, name: &str) -> bool {
    flags.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn temp_of(sample: &Value, name: &str, zone: Zone) -> Option<Temperature> {
    let o = sample.get(name)?;
    Some(Temperature {
        zone,
        actual: o.get("actual")?.as_f64()?,
        target: o.get("target").and_then(Value::as_f64).unwrap_or(0.0),
    })
}

/// The `current` of a message of the application (`{"current":{...}}`); `None` for any other message and for text that is not JSON.
pub fn current_of(message: &str) -> Option<Value> {
    json::parse(message).ok()?.get("current").cloned()
}

/// The state from a `current` push. A push that carries no temperatures (OctoPrint sends them only when they were read) keeps the ones of `before`. `None` when it has no flags.
pub fn state_from_current(current: &Value, before: Option<&PrinterState>) -> Option<PrinterState> {
    let flags = current.path(&["state", "flags"])?;
    let f = OctoFlags {
        operational: flag(flags, "operational"),
        printing: flag(flags, "printing"),
        paused: flag(flags, "paused"),
        pausing: flag(flags, "pausing"),
        cancelling: flag(flags, "cancelling"),
        error: flag(flags, "error"),
        closed_or_error: flag(flags, "closedOrError"),
    };
    let mut temperatures = Vec::new();
    if let Some(sample) = current
        .get("temps")
        .and_then(Value::as_array)
        .and_then(|a| a.last())
    {
        temperatures.extend(temp_of(sample, "tool0", Zone::Nozzle));
        temperatures.extend(temp_of(sample, "bed", Zone::Bed));
        temperatures.extend(temp_of(sample, "chamber", Zone::Chamber));
    }
    if temperatures.is_empty() {
        if let Some(b) = before {
            temperatures = b.temperatures.clone();
        }
    }
    let job = if f.printing || f.paused {
        let p = current.get("progress");
        let number = |key: &str| p.and_then(|p| p.get(key)).and_then(Value::as_f64);
        Some(JobInfo {
            file: current
                .path(&["job", "file", "name"])
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            progress_pct: number("completion").unwrap_or(0.0).clamp(0.0, 100.0),
            elapsed_s: number("printTime").filter(|v| *v >= 0.0).map(|v| v as u64),
            remaining_s: number("printTimeLeft")
                .filter(|v| *v >= 0.0)
                .map(|v| v as u64),
        })
    } else {
        None
    };
    Some(PrinterState {
        family: Family::OctoPrint,
        state: state_map::octoprint(&f),
        raw_state: current
            .path(&["state", "text"])
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        temperatures,
        job,
        alerts: Vec::new(),
    })
}

/// Opens the session, says who it is and follows the pushes of OctoPrint until `max_updates` states were read or the server closes. A guest session (no user) sends no auth.
pub fn follow<W: TextSocket + ?Sized>(
    ws: &mut W,
    login: Option<(&str, &str)>,
    max_updates: usize,
) -> Result<Vec<PrinterState>, LinkError> {
    let mut states: Vec<PrinterState> = Vec::new();
    if max_updates == 0 {
        return Ok(states);
    }
    follow_while(ws, login, &mut |state| {
        states.extend(state.cloned());
        states.len() < max_updates
    })?;
    Ok(states)
}

/// Like [`follow`], while `go` says so: it is asked after every state and after every frame that holds none (with `None`).
pub fn follow_while<W: TextSocket + ?Sized>(
    ws: &mut W,
    login: Option<(&str, &str)>,
    go: &mut dyn FnMut(Option<&PrinterState>) -> bool,
) -> Result<(), LinkError> {
    let mut last: Option<PrinterState> = None;
    let mut opened = false;
    loop {
        let Some(text) = ws.read_text()? else {
            return Ok(());
        };
        let mut told = false;
        match decode(&text)? {
            Frame::Open => {
                opened = true;
                if let Some((user, session)) = login {
                    ws.send_text(&auth_message(user, session))?;
                }
            }
            Frame::Heartbeat => {}
            Frame::Close { .. } => return Ok(()),
            Frame::Messages(list) => {
                if !opened {
                    return Err(bad("a message before the session was opened"));
                }
                for m in list {
                    if let Some(s) =
                        current_of(&m).and_then(|c| state_from_current(&c, last.as_ref()))
                    {
                        told = true;
                        let more = go(Some(&s));
                        last = Some(s);
                        if !more {
                            return ws.close();
                        }
                    }
                }
            }
        }
        if !told && !go(None) {
            return ws.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ws::WebSocket;

    #[test]
    fn the_five_frames_are_told_and_the_rest_refused() {
        assert_eq!(decode("o").unwrap(), Frame::Open);
        assert_eq!(decode("h").unwrap(), Frame::Heartbeat);
        assert_eq!(
            decode(r#"a["{\"x\":1}","b"]"#).unwrap(),
            Frame::Messages(vec!["{\"x\":1}".to_string(), "b".to_string()])
        );
        assert_eq!(
            decode(r#"m"one""#).unwrap(),
            Frame::Messages(vec!["one".to_string()])
        );
        assert_eq!(
            decode(r#"c[3000,"Go away!"]"#).unwrap(),
            Frame::Close {
                code: 3000,
                reason: "Go away!".to_string()
            }
        );
        for bad in [
            "",
            "x",
            "oo",
            "a",
            "a{}",
            "a[1]",
            "a[\"x\"",
            "c[]",
            "c[-1,\"r\"]",
            "m1",
        ] {
            assert!(decode(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn what_the_client_sends_is_a_list_with_the_json_as_text() {
        assert_eq!(encode_message("{\"a\":1}"), r#"["{\"a\":1}"]"#);
        let m = auth_message("alice", "KEY1");
        let inner = decode(&format!("a{m}")).unwrap();
        let Frame::Messages(list) = inner else {
            panic!("{inner:?}")
        };
        let v = json::parse(&list[0]).unwrap();
        assert_eq!(v.get("auth").and_then(Value::as_str), Some("alice:KEY1"));
    }

    #[test]
    fn the_state_follows_octoprint_over_sockjs_in_memory() {
        use crate::sim::SimCore;
        use crate::sim_ws::{SimWsServer, WsKind};
        let core = SimCore::shared();
        {
            let mut c = core.borrow_mut();
            c.total_s = 3600.0;
            c.store("a.gcode", b"G28\n".to_vec());
            c.start("a.gcode").unwrap();
            c.nozzle_target = 210.0;
            c.bed_target = 60.0;
        }
        let connect = |updates: usize| {
            let server = SimWsServer::new(core.clone(), WsKind::OctoPrint, updates);
            WebSocket::connect(server, "192.0.2.5", "/sockjs/websocket", &[]).unwrap()
        };
        let mut ws = connect(4);
        let states = follow(&mut ws, Some(("alice", "SESSION1")), 20).unwrap();
        // one state for each push, a heartbeat between some of them, and then the server closes
        assert_eq!(states.len(), 4);
        assert!(states
            .iter()
            .all(|s| s.state.is_active() && s.family == Family::OctoPrint));
        let first = states[0].job.as_ref().unwrap().progress_pct;
        let last = states[3].job.as_ref().unwrap().progress_pct;
        assert!(last > first, "{first} {last}");
        assert!(
            states[3].temp(Zone::Nozzle).unwrap().actual
                > states[0].temp(Zone::Nozzle).unwrap().actual
        );
        // it said who it was with the user and the session key
        let mut ws = connect(2);
        let got = follow(&mut ws, Some(("alice", "SESSION1")), 1).unwrap();
        assert_eq!(got.len(), 1);
        // a session that does not say who it is hears nothing from this server: the line ends with no push
        let mut ws = connect(2);
        assert!(follow(&mut ws, None, 5).is_err());
    }

    const CURRENT: &str = r#"{"current":{"state":{"text":"Printing","flags":{"operational":true,"printing":true,"paused":false,"error":false,"closedOrError":false}},"temps":[{"time":1,"tool0":{"actual":209.5,"target":210},"bed":{"actual":59.0,"target":60}}],"progress":{"completion":41.5,"printTime":600,"printTimeLeft":845},"job":{"file":{"name":"part.gcode"}}}}"#;

    #[test]
    fn a_current_push_is_the_state_of_the_printer() {
        let c = current_of(CURRENT).unwrap();
        let s = state_from_current(&c, None).unwrap();
        assert_eq!(s.family, Family::OctoPrint);
        assert!(s.state.is_active());
        assert_eq!(s.raw_state, "Printing");
        assert_eq!(s.temp(Zone::Nozzle).unwrap().target, 210.0);
        assert_eq!(s.temp(Zone::Bed).unwrap().actual, 59.0);
        let j = s.job.as_ref().unwrap();
        assert_eq!(j.file, "part.gcode");
        assert!((j.progress_pct - 41.5).abs() < 1e-9);
        assert_eq!((j.elapsed_s, j.remaining_s), (Some(600), Some(845)));
        // a push with no temperatures keeps the last ones, and one with no flags is not a state
        let none = json::parse(
            r#"{"state":{"text":"Operational","flags":{"operational":true}},"temps":[]}"#,
        )
        .unwrap();
        let idle = state_from_current(&none, Some(&s)).unwrap();
        assert_eq!(idle.temperatures, s.temperatures);
        assert!(idle.job.is_none());
        assert!(state_from_current(&json::parse("{}").unwrap(), None).is_none());
        assert!(current_of("{\"history\":{}}").is_none() && current_of("not json").is_none());
    }
}
