// =============================================================================
// EH3D-PHOENIX-3DP - src/device_live.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the Device tab follows when it is pushed to and not asked: the state of a printer over a WebSocket (Moonraker, or the SockJS socket of OctoPrint) and the stream of events
//! of the EH3D server, opened with a ticket from `POST /tickets`. There is no window in this file.
//!
//! A stream is read from the server in memory as far as it goes and the items are kept in a line; [`DeviceLive::advance`] takes one at a time, so the window shows the changes as they
//! come and not all at once. Only servers in memory have been followed: a real printer or a real server has not been asked, and a server with no source of streams (see
//! [`EventsSource`]) keeps being read when the person asks.

use crate::device::DevicePanel;
use p3dp_link::sim::SimCore;
use p3dp_link::sim_ws::{SimWsServer, WsKind};
use p3dp_link::ws::WebSocket;
use p3dp_link::PrinterState;
use p3dp_profiles::{PrinterProfile, Technology};
use p3dp_server_bridge::sim::SimPrinterServer;
use p3dp_server_bridge::{events_path, follow_events, BridgeError, ServerClient, ServerEvent};
use std::collections::VecDeque;

/// The most changes one stream of the window brings in.
pub const MAX_UPDATES: usize = 200;

/// Where the stream of events of a server comes from. The only one there is serves a server in memory: no stream is opened to a network.
pub trait EventsSource {
    /// Opens the stream of the address `path` (`/events?ticket=...`), which brings `updates` changes.
    fn open(&self, path: &str, updates: usize) -> Result<SimWsServer, BridgeError>;
}

impl EventsSource for SimPrinterServer {
    fn open(&self, path: &str, updates: usize) -> Result<SimWsServer, BridgeError> {
        self.open_events(path, updates)
    }
}

/// What is followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveKind {
    /// A printer over the WebSocket of Moonraker.
    Moonraker,
    /// A printer over the SockJS socket of OctoPrint.
    OctoPrint,
    /// The stream of events of the EH3D server.
    ServerEvents,
}

/// One thing that came over the stream.
#[derive(Debug, Clone, PartialEq)]
pub enum LiveItem {
    State(Box<PrinterState>),
    Event(ServerEvent),
}

/// A stream read and waiting to be shown.
#[derive(Debug)]
pub struct DeviceLive {
    pub kind: LiveKind,
    pending: VecDeque<LiveItem>,
    /// The last state of the printer that came over the stream.
    pub last: Option<PrinterState>,
    /// How many items were taken.
    pub taken: usize,
}

fn printer_in_memory(profile: &PrinterProfile) -> Result<p3dp_link::sim::Shared, String> {
    if profile.technology != Technology::Fdm {
        return Err("resin printers have no driver yet".to_string());
    }
    let limits = profile
        .limits
        .ok_or_else(|| "a printer with no temperature limits is not driven".to_string())?;
    let core = SimCore::shared();
    {
        let mut c = core.borrow_mut();
        c.total_s = 3600.0;
        c.store("demo.gcode", b"G28\n".to_vec());
        c.start("demo.gcode").map_err(|e| e.to_string())?;
        c.nozzle_target = limits.nozzle_c.min(215.0);
        c.bed_target = limits.bed_c.min(60.0);
    }
    Ok(core)
}

impl DeviceLive {
    /// Follows the printer in memory of a profile over a WebSocket: `Moonraker` (its subscription) or `OctoPrint` (its SockJS socket). `updates` changes come after the first state, and
    /// then the server closes.
    pub fn open_printer(
        profile: &PrinterProfile,
        kind: LiveKind,
        updates: usize,
    ) -> Result<DeviceLive, String> {
        let updates = updates.clamp(1, MAX_UPDATES);
        let core = printer_in_memory(profile)?;
        let states = match kind {
            LiveKind::Moonraker => {
                let server = SimWsServer::new(core, WsKind::Moonraker, updates);
                WebSocket::connect(server, "192.0.2.5", "/websocket", &[])
                    .and_then(|mut ws| p3dp_link::live::follow_moonraker(&mut ws, updates + 1))
            }
            LiveKind::OctoPrint => {
                let server = SimWsServer::new(core, WsKind::OctoPrint, updates);
                WebSocket::connect(server, "192.0.2.5", "/sockjs/websocket", &[]).and_then(
                    |mut ws| {
                        p3dp_link::sockjs::follow(
                            &mut ws,
                            Some(("phoenix", "session-in-memory")),
                            updates,
                        )
                    },
                )
            }
            LiveKind::ServerEvents => return Err("the events are not a printer".to_string()),
        }
        .map_err(|e| e.to_string())?;
        Ok(DeviceLive {
            kind,
            pending: states
                .into_iter()
                .map(|s| LiveItem::State(Box::new(s)))
                .collect(),
            last: None,
            taken: 0,
        })
    }

    /// Follows the stream of events of the server: a ticket is asked from it (`POST /tickets`), the address of the stream carries the ticket and never the token, and the stream is
    /// opened by the source. `updates` changes come after the `hello`.
    pub fn open_server(
        client: &mut ServerClient,
        source: &dyn EventsSource,
        updates: usize,
    ) -> Result<DeviceLive, BridgeError> {
        let updates = updates.clamp(1, MAX_UPDATES);
        let ticket = client.ticket()?;
        let path = events_path(ticket.as_str())?;
        let server = source.open(&path, updates)?;
        let mut ws = WebSocket::connect(server, "192.0.2.5", &path, &[])
            .map_err(|e| BridgeError::BadReply(e.to_string()))?;
        let events = follow_events(&mut ws, updates + 1)?;
        Ok(DeviceLive {
            kind: LiveKind::ServerEvents,
            pending: events.into_iter().map(LiveItem::Event).collect(),
            last: None,
            taken: 0,
        })
    }

    /// Whether there are items still to be shown.
    pub fn has_more(&self) -> bool {
        !self.pending.is_empty()
    }

    /// How many items wait.
    pub fn waiting(&self) -> usize {
        self.pending.len()
    }

    /// Takes the next item: a state of the printer is kept in `last`, and an event goes to the panel (which asks for the machines again for what the event does not carry).
    /// Returns whether there was one.
    pub fn advance(&mut self, panel: &mut DevicePanel) -> bool {
        let Some(item) = self.pending.pop_front() else {
            return false;
        };
        self.taken += 1;
        match item {
            LiveItem::State(s) => self.last = Some(*s),
            LiveItem::Event(e) => panel.apply_event(e),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_link::types::JobState;
    use p3dp_profiles::Catalog;
    use p3dp_server_bridge::sim::TOKEN;
    use p3dp_server_bridge::Settings;

    fn profile(id: &str) -> PrinterProfile {
        Catalog::builtin().unwrap().find(id).unwrap().clone()
    }

    fn client(sim: &SimPrinterServer, token: &str) -> ServerClient {
        let mut s = Settings::default();
        s.set("server_address", "10.20.30.40:18200").unwrap();
        s.set("server_token", token).unwrap();
        ServerClient::new(s, Box::new(sim.clone()))
            .unwrap()
            .with_sleeper(Box::new(sim.auth.sleeper()))
    }

    #[test]
    fn a_printer_is_followed_over_the_websocket_one_change_at_a_time() {
        for kind in [LiveKind::Moonraker, LiveKind::OctoPrint] {
            let mut live = DeviceLive::open_printer(&profile("bambu-lab-a1"), kind, 4).unwrap();
            assert!(live.has_more() && live.last.is_none(), "{kind:?}");
            let mut panel = DevicePanel::new();
            let mut progress = Vec::new();
            while live.advance(&mut panel) {
                let s = live.last.as_ref().unwrap();
                assert_eq!(s.state, JobState::Printing, "{kind:?}");
                progress.push(s.job.as_ref().unwrap().progress_pct);
            }
            assert!(!live.has_more() && live.taken >= 4, "{kind:?}");
            assert!(
                progress.windows(2).all(|w| w[0] <= w[1])
                    && progress[0] < progress[progress.len() - 1],
                "{kind:?} {progress:?}"
            );
            // nothing more to take: the panel was never asked
            assert!(!live.advance(&mut panel));
            assert!(panel.queue.is_empty());
        }
    }

    #[test]
    fn a_resin_printer_and_a_stream_of_events_for_a_printer_are_refused() {
        assert!(
            DeviceLive::open_printer(&profile("elegoo-mars-4"), LiveKind::Moonraker, 3).is_err()
        );
        assert!(
            DeviceLive::open_printer(&profile("bambu-lab-a1"), LiveKind::ServerEvents, 3).is_err()
        );
    }

    #[test]
    fn the_events_of_the_server_come_with_a_ticket_and_keep_the_queue_of_the_panel() {
        let sim = SimPrinterServer::new();
        let mut c = client(&sim, TOKEN);
        let mut live = DeviceLive::open_server(&mut c, &sim, 3).unwrap();
        assert_eq!(live.kind, LiveKind::ServerEvents);
        // the hello and three changes of the job
        assert_eq!(live.waiting(), 4);
        // a ticket was given, and used up by the stream
        sim.with_state(|s| {
            assert_eq!(s.tickets_given, 1);
            assert!(s.tickets.is_empty());
        });
        let mut panel = DevicePanel::new();
        assert!(live.advance(&mut panel));
        assert_eq!(panel.queue.len(), 1);
        let first = panel.queue[0].percent;
        while live.advance(&mut panel) {}
        assert_eq!(panel.queue.len(), 1);
        assert!(panel.queue[0].percent > first);
        assert!(live.last.is_none());
    }

    #[test]
    fn a_server_without_a_login_gives_no_ticket_and_no_stream() {
        let sim = SimPrinterServer::new();
        let mut c = client(&sim, "");
        assert!(DeviceLive::open_server(&mut c, &sim, 3).is_err());
        sim.with_state(|s| assert_eq!(s.tickets_given, 0));
    }
}
