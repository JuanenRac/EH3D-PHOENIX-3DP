// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-server-bridge/src/events.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The stream of events of the server over a WebSocket (`GET /events?ticket=...`): the first text is `hello` with the summaries of the jobs, and after it every change arrives as
//! `job`, `job_removed`, `machine` or `printer`, and `resync` when the client read more slowly than the events came and has to ask for the fleet and the jobs again. The ticket is
//! one that the server gave for this (`POST /tickets`); it goes in the address, never the token of the session. Only run against a server in memory.

use crate::client::{job_of, BridgeError, JobInfo};
use p3dp_core::json::{self, Value};
use p3dp_link::ws::WebSocket;
use std::io::{Read, Write};

/// The most events that one call reads.
pub const MAX_EVENTS: usize = 10_000;

/// What the server tells.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerEvent {
    /// The jobs the server has, when the stream opens.
    Hello(Vec<JobInfo>),
    Job(JobInfo),
    JobRemoved(String),
    /// A machine changed; the client asks for it.
    Machine(String),
    /// A printer changed its health, its state or its alerts.
    Printer {
        id: String,
        health: String,
        state: String,
    },
    /// The client lost `missed` events: it asks for the fleet and the jobs again.
    Resync {
        missed: u64,
    },
    /// An event of a kind this program does not use (its `type`).
    Other(String),
}

/// The address of the stream for a ticket. A ticket is letters, digits, `-`, `_` and `.`, from 8 to 256 of them.
pub fn events_path(ticket: &str) -> Result<String, BridgeError> {
    let ok = (8..=256).contains(&ticket.len())
        && ticket
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if !ok {
        return Err(BridgeError::Invalid(
            "the ticket of the stream is 8 to 256 letters, digits, - _ or .".to_string(),
        ));
    }
    Ok(format!("/events?ticket={ticket}"))
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The event a text of the server is. A text that is not JSON, has no `type` or whose job cannot be read is an error.
pub fn parse_event(message: &str) -> Result<ServerEvent, BridgeError> {
    let v = json::parse(message).map_err(|e| BridgeError::BadReply(e.to_string()))?;
    let kind = v
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| BridgeError::BadReply("an event with no type".to_string()))?;
    Ok(match kind {
        "hello" => {
            let jobs = v
                .get("jobs")
                .and_then(Value::as_array)
                .unwrap_or(&[])
                .iter()
                .map(job_of)
                .collect::<Result<Vec<_>, _>>()?;
            ServerEvent::Hello(jobs)
        }
        "job" => {
            ServerEvent::Job(job_of(v.get("job").ok_or_else(|| {
                BridgeError::BadReply("a job event with no job".to_string())
            })?)?)
        }
        "job_removed" => ServerEvent::JobRemoved(text(&v, "id")),
        "machine" => ServerEvent::Machine(text(&v, "id")),
        "printer" => ServerEvent::Printer {
            id: text(&v, "id"),
            health: text(&v, "health"),
            state: text(&v, "state"),
        },
        "resync" => ServerEvent::Resync {
            missed: v
                .get("missed")
                .and_then(Value::as_f64)
                .filter(|n| (0.0..1.8e19).contains(n))
                .map_or(0, |n| n as u64),
        },
        other => ServerEvent::Other(other.chars().take(40).collect()),
    })
}

/// Reads events until `max` were read or the server closes, and says goodbye when it was not the server that closed.
pub fn follow_events<S: Read + Write>(
    ws: &mut WebSocket<S>,
    max: usize,
) -> Result<Vec<ServerEvent>, BridgeError> {
    let mut out = Vec::new();
    let mut server_done = false;
    while out.len() < max.min(MAX_EVENTS) {
        let next = ws
            .read_text()
            .map_err(|e| BridgeError::BadReply(e.to_string()))?;
        let Some(t) = next else {
            server_done = true;
            break;
        };
        out.push(parse_event(&t)?);
    }
    if !server_done {
        ws.close()
            .map_err(|e| BridgeError::BadReply(e.to_string()))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_link::sim::SimCore;
    use p3dp_link::sim_ws::{SimWsServer, WsKind};

    #[test]
    fn the_address_takes_only_a_ticket_that_cannot_break_it() {
        assert_eq!(
            events_path("abc123-XYZ_9.z").unwrap(),
            "/events?ticket=abc123-XYZ_9.z"
        );
        for bad in [
            "",
            "short",
            "has space 123",
            "a&b=c12345",
            "ticket/../x1234",
            "é1234567",
        ] {
            assert!(events_path(bad).is_err(), "{bad:?}");
        }
        assert!(events_path(&"a".repeat(257)).is_err());
    }

    #[test]
    fn each_kind_of_event_is_read() {
        let job = r#"{"id":"j1","machine":"m1","name":"cube","state":"running","percent":40}"#;
        assert_eq!(
            parse_event(&format!(r#"{{"type":"hello","jobs":[{job}]}}"#)).unwrap(),
            ServerEvent::Hello(vec![job_of(&json::parse(job).unwrap()).unwrap()])
        );
        assert!(matches!(
            parse_event(&format!(r#"{{"type":"job","job":{job}}}"#)).unwrap(),
            ServerEvent::Job(j) if j.percent == 40
        ));
        assert_eq!(
            parse_event(r#"{"type":"job_removed","id":"j1"}"#).unwrap(),
            ServerEvent::JobRemoved("j1".to_string())
        );
        assert_eq!(
            parse_event(r#"{"type":"machine","id":"m1"}"#).unwrap(),
            ServerEvent::Machine("m1".to_string())
        );
        assert_eq!(
            parse_event(r#"{"type":"printer","id":"p","health":"online","state":"printing"}"#)
                .unwrap(),
            ServerEvent::Printer {
                id: "p".to_string(),
                health: "online".to_string(),
                state: "printing".to_string()
            }
        );
        assert_eq!(
            parse_event(r#"{"type":"resync","missed":7}"#).unwrap(),
            ServerEvent::Resync { missed: 7 }
        );
        assert_eq!(
            parse_event(r#"{"type":"pnp_node","id":"n"}"#).unwrap(),
            ServerEvent::Other("pnp_node".to_string())
        );
        for bad in [
            "nope",
            "{}",
            r#"{"type":"job"}"#,
            r#"{"type":"job","job":{}}"#,
        ] {
            assert!(parse_event(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_events_of_a_server_in_memory_are_followed_to_the_end() {
        let core = SimCore::shared();
        let server = SimWsServer::new(core, WsKind::Eh3dServer, 3);
        let mut ws = WebSocket::connect(
            server,
            "192.0.2.5",
            &events_path("ticket-0001").unwrap(),
            &[],
        )
        .unwrap();
        let events = follow_events(&mut ws, 50).unwrap();
        // hello, three changes of the job, and then the server closes
        assert_eq!(events.len(), 4, "{events:?}");
        assert!(matches!(&events[0], ServerEvent::Hello(j) if j.len() == 1));
        let percents: Vec<u64> = events[1..]
            .iter()
            .map(|e| match e {
                ServerEvent::Job(j) => j.percent,
                other => panic!("{other:?}"),
            })
            .collect();
        assert!(percents.windows(2).all(|w| w[0] < w[1]), "{percents:?}");
        // fewer than the server has: the client says goodbye
        let server = SimWsServer::new(SimCore::shared(), WsKind::Eh3dServer, 3);
        let mut ws = WebSocket::connect(
            server,
            "192.0.2.5",
            &events_path("ticket-0002").unwrap(),
            &[],
        )
        .unwrap();
        assert_eq!(follow_events(&mut ws, 2).unwrap().len(), 2);
    }
}
