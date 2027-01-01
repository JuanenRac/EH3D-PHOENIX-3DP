// =============================================================================
// EH3D-PHOENIX-3DP - src/stop.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the STOP of the window knows about each way it went, with no window. A stop is never said to be sent because it was asked for: the server's one is told confirmed only
//! when the server says it reached the printer, the direct link's one is told sent only once it was written to the printer (which does not confirm it), and everything else
//! says that it has not arrived, so that the person uses the stop of the printer. The server is asked in a thread of its own: a server that hangs holds neither the window nor
//! the stop of the direct link.

use crate::bambu_direct::{Delivery, Snapshot};
use crate::i18n::Lang;
use crate::ribbon::{self, say};
use p3dp_server_bridge::{BridgeError, ServerClient};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

/// How far a stop got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// No answer yet.
    Sending,
    /// The server says that it reached the printer.
    Confirmed,
    /// It was written to the printer, which does not confirm it.
    Unconfirmed,
    /// It has not arrived, or nothing says that it has.
    NotDelivered,
    /// The server lists no 3D printer: nothing was sent through it.
    NoPrinter,
}

/// What the server answered to the stop.
#[derive(Debug)]
pub struct ServerAnswer {
    pub reach: Reach,
    /// The printers the server took the stop for, with whether it reached each one.
    pub machines: Vec<(String, bool)>,
    /// The first call that failed.
    pub error: Option<BridgeError>,
}

/// Stops every printer the server lists. The one chosen, when there is one, is stopped first, before the list is asked for, so that it waits for nothing.
pub fn server_stop(client: &mut ServerClient, chosen: Option<&str>) -> ServerAnswer {
    let mut answer = ServerAnswer {
        reach: Reach::NotDelivered,
        machines: Vec::new(),
        error: None,
    };
    let mut all = true;
    if let Some(id) = chosen {
        all &= stop_one(client, id, &mut answer);
    }
    match client.printers() {
        Ok(list) => {
            for p in list {
                if chosen != Some(p.id.as_str()) {
                    all &= stop_one(client, &p.id, &mut answer);
                }
            }
            if answer.machines.is_empty() && answer.error.is_none() {
                answer.reach = Reach::NoPrinter;
                return answer;
            }
        }
        // the printers that are not known were not stopped
        Err(e) => {
            all = false;
            answer.error.get_or_insert(e);
        }
    }
    if all {
        answer.reach = Reach::Confirmed;
    }
    answer
}

/// The stop of one printer; `true` when the server says it reached it.
fn stop_one(client: &mut ServerClient, id: &str, answer: &mut ServerAnswer) -> bool {
    match client.emergency_stop(id) {
        Ok(reached) => {
            answer.machines.push((id.to_string(), reached));
            reached
        }
        Err(e) => {
            answer.error.get_or_insert(e);
            false
        }
    }
}

/// The stop of the server on its way, in a thread that has the client until it is answered.
pub struct ServerStop {
    rx: Receiver<(ServerClient, ServerAnswer)>,
}

/// Where the stop of the server is.
pub enum ServerPoll {
    Waiting,
    /// Answered: the client comes back with what it said.
    Done(Box<ServerClient>, ServerAnswer),
    /// The thread ended without an answer.
    Lost,
}

impl ServerStop {
    pub fn start(mut client: ServerClient, chosen: Option<String>) -> ServerStop {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let answer = server_stop(&mut client, chosen.as_deref());
            // the window may be gone: there is nobody to tell
            let _ = tx.send((client, answer));
        });
        ServerStop { rx }
    }

    pub fn poll(&self) -> ServerPoll {
        match self.rx.try_recv() {
            Ok((client, answer)) => ServerPoll::Done(Box::new(client), answer),
            Err(TryRecvError::Empty) => ServerPoll::Waiting,
            Err(TryRecvError::Disconnected) => ServerPoll::Lost,
        }
    }
}

/// What the link says about the last stop it was asked for.
pub fn direct_reach(link: &Snapshot) -> Option<Reach> {
    link.stop.map(|d| match d {
        Delivery::Sending => Reach::Sending,
        Delivery::Written => Reach::Unconfirmed,
        Delivery::Failed => Reach::NotDelivered,
    })
}

/// What the window knows about the last STOP: one state for each way it went.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StopState {
    pub server: Option<Reach>,
    pub direct: Option<Reach>,
}

impl StopState {
    /// Whether an answer is still to come.
    pub fn sending(&self) -> bool {
        [self.server, self.direct].contains(&Some(Reach::Sending))
    }

    /// Whether the person has to use the stop of the printer.
    pub fn alarm(&self) -> bool {
        [self.server, self.direct]
            .iter()
            .any(|r| matches!(r, Some(Reach::NotDelivered | Reach::NoPrinter)))
    }

    /// The lines to show, each with whether it is an alarm.
    pub fn lines(&self, lang: Lang) -> Vec<(&'static str, bool)> {
        let mut out = Vec::new();
        if let Some(r) = self.server {
            out.push(match r {
                Reach::Sending => (say(&ribbon::W_STOP_SERVER_SENDING, lang), false),
                Reach::Confirmed | Reach::Unconfirmed => {
                    (say(&ribbon::W_STOP_SERVER_CONFIRMED, lang), false)
                }
                Reach::NotDelivered => (say(&ribbon::W_STOP_SERVER_FAILED, lang), true),
                Reach::NoPrinter => (say(&ribbon::W_STOP_SERVER_NO_PRINTER, lang), true),
            });
        }
        if let Some(r) = self.direct {
            out.push(match r {
                Reach::Sending => (say(&ribbon::W_STOP_DIRECT_SENDING, lang), false),
                Reach::Confirmed | Reach::Unconfirmed => {
                    (say(&ribbon::W_STOP_DIRECT_SENT, lang), false)
                }
                Reach::NotDelivered | Reach::NoPrinter => {
                    (say(&ribbon::W_STOP_DIRECT_FAILED, lang), true)
                }
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eh3d_serverclient as sc;
    use p3dp_server_bridge::sim::{SimPrinterServer, TOKEN};
    use p3dp_server_bridge::Settings;
    use std::sync::mpsc::Sender;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// The server in memory, with a stop route that can answer 500 or be held until the test lets it go.
    struct Faulty {
        inner: SimPrinterServer,
        fail_stop: bool,
        hold: Option<Mutex<Receiver<()>>>,
    }

    impl sc::Transport for Faulty {
        fn send(&self, request: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            if request.path.ends_with("/emergency-stop") {
                if let Some(hold) = &self.hold {
                    // a test that fails must not hang: the gate opens by itself
                    let _ = hold.lock().unwrap().recv_timeout(Duration::from_secs(5));
                }
                if self.fail_stop {
                    return Ok(sc::Reply {
                        status: 500,
                        body: "{}".to_string(),
                    });
                }
            }
            self.inner.send(request)
        }
    }

    fn client(fail_stop: bool, hold: Option<Receiver<()>>) -> ServerClient {
        client_on(SimPrinterServer::new(), fail_stop, hold)
    }

    /// A server in memory whose printers are all within reach.
    fn all_online() -> SimPrinterServer {
        let sim = SimPrinterServer::new();
        sim.with_state(|s| s.machines.iter_mut().for_each(|m| m.online = true));
        sim
    }

    fn client_on(
        inner: SimPrinterServer,
        fail_stop: bool,
        hold: Option<Receiver<()>>,
    ) -> ServerClient {
        let mut s = Settings::default();
        s.set("server_address", "10.0.0.5:18200").unwrap();
        s.set("server_token", TOKEN).unwrap();
        let t = Faulty {
            inner,
            fail_stop,
            hold: hold.map(Mutex::new),
        };
        ServerClient::new(s, Box::new(t)).unwrap()
    }

    #[test]
    fn a_stop_is_confirmed_only_when_the_server_says_the_printer_got_it() {
        let a = server_stop(&mut client_on(all_online(), false, None), Some("p1s-1"));
        assert_eq!(a.reach, Reach::Confirmed);
        // the server took it and one printer is offline
        let a = server_stop(&mut client(false, None), Some("mk4-1"));
        assert_eq!(a.reach, Reach::NotDelivered);
        assert_eq!(a.machines[0], ("mk4-1".to_string(), false));
        // the server fails
        let a = server_stop(&mut client(true, None), Some("p1s-1"));
        assert_eq!(a.reach, Reach::NotDelivered);
        assert!(a.error.is_some());
    }

    #[test]
    fn the_stop_goes_to_every_printer_and_to_the_chosen_one_first() {
        let sim = all_online();
        let a = server_stop(&mut client_on(sim.clone(), false, None), Some("mk4-1"));
        assert_eq!(a.reach, Reach::Confirmed);
        assert_eq!(
            a.machines,
            [("mk4-1".to_string(), true), ("p1s-1".to_string(), true)]
        );
        assert!(sim.with_state(|s| s
            .machines
            .iter()
            .filter(|m| m.plugin == "printer3d")
            .all(|m| m.latched)));
    }

    #[test]
    fn with_no_printer_chosen_every_listed_printer_is_stopped() {
        let a = server_stop(&mut client(false, None), None);
        assert!(a.machines.len() > 1, "{a:?}");
        // one of them is offline, so the whole is not confirmed
        assert_eq!(a.reach, Reach::NotDelivered);
    }

    #[test]
    fn a_server_that_hangs_does_not_hold_whoever_asked() {
        let (open, gate): (Sender<()>, _) = mpsc::channel();
        let asked = Instant::now();
        let held = client_on(all_online(), false, Some(gate));
        let stop = ServerStop::start(held, Some("p1s-1".to_string()));
        assert!(matches!(stop.poll(), ServerPoll::Waiting));
        assert!(asked.elapsed() < Duration::from_secs(1));
        // the gate is for one stop each
        open.send(()).unwrap();
        open.send(()).unwrap();
        loop {
            match stop.poll() {
                ServerPoll::Waiting => thread::sleep(Duration::from_millis(5)),
                ServerPoll::Done(_, answer) => {
                    assert_eq!(answer.reach, Reach::Confirmed);
                    break;
                }
                ServerPoll::Lost => panic!("no answer"),
            }
        }
    }

    #[test]
    fn what_has_not_arrived_is_an_alarm_in_every_language() {
        for lang in Lang::ALL {
            let state = StopState {
                server: Some(Reach::NotDelivered),
                direct: Some(Reach::Unconfirmed),
            };
            assert!(state.alarm() && !state.sending());
            let lines = state.lines(lang);
            assert_eq!(lines.len(), 2);
            assert!(lines[0].1 && !lines[1].1);
        }
        let waiting = StopState {
            server: Some(Reach::Sending),
            direct: None,
        };
        assert!(waiting.sending() && !waiting.alarm());
    }
}
