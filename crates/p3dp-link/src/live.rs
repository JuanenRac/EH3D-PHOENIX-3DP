// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/live.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The live state of a Moonraker printer over a WebSocket: the subscription is asked for, the answer gives the objects as they are, and every `notify_status_update` after it
//! changes some of them; the objects are kept together, and each change gives the state as the polling driver would have read it (`moonraker::state_from_status`). It has only
//! been run against the server in memory of `sim_ws`.

use crate::error::LinkError;
use crate::moonraker::state_from_status;
use crate::types::PrinterState;
use crate::ws::{moonraker_status, moonraker_subscribe, TextSocket};
use p3dp_core::json::{self, Value};

/// The number of the request of the subscription.
pub const SUBSCRIBE_ID: u32 = 1;

/// The most nested objects that a change is put in; a deeper one is refused.
const MAX_DEPTH: usize = 8;

/// The objects of a printer, as the answer to the subscription gave them and the changes since changed them.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveStatus {
    status: Value,
}

impl Default for LiveStatus {
    fn default() -> LiveStatus {
        LiveStatus {
            status: Value::Obj(Vec::new()),
        }
    }
}

/// How many objects are inside one another in a value.
fn depth_of(v: &Value) -> usize {
    match v {
        Value::Obj(m) => 1 + m.iter().map(|(_, x)| depth_of(x)).max().unwrap_or(0),
        Value::Arr(a) => 1 + a.iter().map(depth_of).max().unwrap_or(0),
        _ => 0,
    }
}

fn merge(into: &mut Value, delta: &Value, depth: usize) -> Result<(), LinkError> {
    if depth > MAX_DEPTH {
        return Err(LinkError::BadReply(
            "websocket: objects nested too deep".to_string(),
        ));
    }
    match (into, delta) {
        (Value::Obj(have), Value::Obj(change)) => {
            for (k, v) in change {
                match have.iter_mut().find(|(name, _)| name == k) {
                    Some((_, old)) => merge(old, v, depth + 1)?,
                    None => have.push((k.clone(), v.clone())),
                }
            }
            Ok(())
        }
        (slot, v) => {
            *slot = v.clone();
            Ok(())
        }
    }
}

impl LiveStatus {
    pub fn new() -> LiveStatus {
        LiveStatus::default()
    }

    /// Puts the changed objects of a message over the ones held.
    pub fn apply(&mut self, delta: &Value) -> Result<(), LinkError> {
        if !matches!(delta, Value::Obj(_)) {
            return Err(LinkError::BadReply(
                "websocket: the status is not an object".to_string(),
            ));
        }
        if depth_of(delta) > MAX_DEPTH {
            return Err(LinkError::BadReply(
                "websocket: objects nested too deep".to_string(),
            ));
        }
        merge(&mut self.status, delta, 0)
    }

    /// The state from the objects held.
    pub fn state(&self) -> PrinterState {
        state_from_status(&self.status)
    }
}

/// The objects of the answer to the subscription with this request number (`result.status`); `None` for any other message.
pub fn subscribed_status(message: &str, id: u32) -> Option<Value> {
    let v = json::parse(message).ok()?;
    if v.get("id")?.as_f64()? != f64::from(id) {
        return None;
    }
    v.path(&["result", "status"]).cloned()
}

/// Subscribes and follows Moonraker until `max_updates` states were read or the server closes. The first state is the one of the answer to the subscription.
pub fn follow_moonraker<W: TextSocket + ?Sized>(
    ws: &mut W,
    max_updates: usize,
) -> Result<Vec<PrinterState>, LinkError> {
    let mut states = Vec::new();
    if max_updates == 0 {
        return Ok(states);
    }
    follow_moonraker_while(ws, &mut |state| {
        states.extend(state.cloned());
        states.len() < max_updates
    })?;
    Ok(states)
}

/// Subscribes and follows Moonraker while `go` says so. `go` is asked after every message: with the new state, or with `None` for a message that changes nothing, so that a
/// person who asked to stop does not wait for the printer to change. It ends when the server closes too.
pub fn follow_moonraker_while<W: TextSocket + ?Sized>(
    ws: &mut W,
    go: &mut dyn FnMut(Option<&PrinterState>) -> bool,
) -> Result<(), LinkError> {
    ws.send_text(&moonraker_subscribe(SUBSCRIBE_ID))?;
    let mut live = LiveStatus::new();
    loop {
        let Some(text) = ws.read_text()? else {
            return Ok(());
        };
        let delta = subscribed_status(&text, SUBSCRIBE_ID).or_else(|| moonraker_status(&text));
        let state = match delta {
            Some(d) => {
                live.apply(&d)?;
                Some(live.state())
            }
            None => None,
        };
        if !go(state.as_ref()) {
            return ws.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{SimCore, SimState};
    use crate::sim_ws::{SimWsServer, WsKind};
    use crate::types::JobState;
    use crate::ws::WebSocket;
    use p3dp_core::machine::Zone;

    fn j(text: &str) -> Value {
        json::parse(text).unwrap()
    }

    #[test]
    fn a_change_is_put_over_the_objects_and_not_over_the_others() {
        let mut l = LiveStatus::new();
        l.apply(&j(r#"{"extruder":{"temperature":20,"target":0},"heater_bed":{"temperature":19,"target":0},"print_stats":{"state":"standby"}}"#)).unwrap();
        l.apply(&j(r#"{"extruder":{"temperature":150.5},"print_stats":{"state":"printing","filename":"a.gcode"}}"#)).unwrap();
        let s = l.state();
        assert_eq!(s.state, JobState::Printing);
        assert_eq!(s.temp(Zone::Nozzle).unwrap().actual, 150.5);
        assert_eq!(s.temp(Zone::Bed).unwrap().actual, 19.0);
        assert_eq!(s.job.as_ref().unwrap().file, "a.gcode");
        assert!(l.apply(&j("[1]")).is_err());
        let deep = (0..12).fold(String::from("1"), |t, _| format!("{{\"a\":{t}}}"));
        let mut l = LiveStatus::new();
        l.apply(&j(&deep)).unwrap_err();
    }

    #[test]
    fn only_the_answer_with_the_number_of_the_subscription_is_taken() {
        assert!(subscribed_status(r#"{"id":1,"result":{"status":{"a":1}}}"#, 1).is_some());
        assert!(subscribed_status(r#"{"id":2,"result":{"status":{"a":1}}}"#, 1).is_none());
        assert!(subscribed_status(r#"{"id":1,"result":{}}"#, 1).is_none());
        assert!(subscribed_status("nope", 1).is_none());
    }

    #[test]
    fn the_state_follows_a_printer_in_memory_over_a_websocket() {
        let core = SimCore::shared();
        {
            let mut c = core.borrow_mut();
            c.total_s = 3600.0;
            c.store("a.gcode", b"G28\n".to_vec());
            c.start("a.gcode").unwrap();
            c.nozzle_target = 210.0;
            c.bed_target = 60.0;
        }
        let server = SimWsServer::new(core.clone(), WsKind::Moonraker, 4);
        let mut ws = WebSocket::connect(server, "192.0.2.5", "/websocket", &[]).unwrap();
        let states = follow_moonraker(&mut ws, 10).unwrap();
        // the answer to the subscription and four changes, and then the server closes
        assert_eq!(states.len(), 5);
        assert!(states.iter().all(|s| s.state == JobState::Printing));
        let first = states[0].job.as_ref().unwrap().progress_pct;
        let last = states[4].job.as_ref().unwrap().progress_pct;
        assert!(last > first, "{first} {last}");
        assert!(
            states[4].temp(Zone::Nozzle).unwrap().actual
                > states[0].temp(Zone::Nozzle).unwrap().actual
        );
        assert_eq!(core.borrow().state, SimState::Printing);
        // asking for fewer than the server has says goodbye first
        let mut ws = WebSocket::connect(
            SimWsServer::new(core.clone(), WsKind::Moonraker, 4),
            "192.0.2.5",
            "/websocket",
            &[],
        )
        .unwrap();
        assert_eq!(follow_moonraker(&mut ws, 2).unwrap().len(), 2);
    }
}
