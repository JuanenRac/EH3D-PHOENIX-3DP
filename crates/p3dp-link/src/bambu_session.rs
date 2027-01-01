// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/bambu_session.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! One open conversation with a Bambu Lab printer in LAN mode, with no server in between: MQTT 3.1.1 over a TLS channel whose certificate is the pinned one (or, the first time
//! and only when the person switched that on, the one that is shown, to be remembered), the login with the access code, the subscription to the report, the request for the whole
//! state, the reports applied one after the other to a `BambuState`, the pings that keep the line and the orders published on the request topic.
//!
//! The session does not decide which orders are allowed: `bambu_orders::check` does, before `publish` is called. It has been tried against simulated printers only.

use crate::bambu::{self, LAN_USER};
use crate::bambu_orders::{payload, Order};
use crate::bambu_report::{BambuState, MessageKind, ReportLimits};
use crate::error::LinkError;
use crate::mqtt::{self, Packet};
use crate::pin::Fingerprint;
use crate::tls::{connect_first_use, connect_pinned, PinnedChannel, TlsConnector};
use p3dp_core::Secret;
use std::time::{Duration, Instant};

/// How the certificate of the printer is judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trust {
    /// Only the certificate with this fingerprint.
    Pinned(Fingerprint),
    /// Whatever is shown, to be remembered from then on. Whoever answers this first time is believed.
    FirstUse,
}

/// What a session needs.
#[derive(Debug, Clone)]
pub struct DirectTarget {
    pub host: String,
    pub port: u16,
    pub serial: String,
    pub access_code: Secret,
    pub trust: Trust,
    /// The most to wait for each answer while the session is opened.
    pub patience: Duration,
}

/// Why a session was not opened.
#[derive(Debug, Clone, PartialEq)]
pub enum OpenError {
    /// The certificate that was shown is not the pinned one. Nothing was sent. The fingerprint that was shown is given.
    WrongCertificate { seen: Fingerprint },
    /// The printer refused the access code.
    BadCode,
    /// The address, the serial number or the access code is not written as it has to be.
    Settings(String),
    /// The printer was not reached, or the conversation broke.
    Link(LinkError),
}

impl From<LinkError> for OpenError {
    fn from(e: LinkError) -> OpenError {
        match e {
            LinkError::Auth => OpenError::BadCode,
            LinkError::Invalid(s) => OpenError::Settings(s),
            other => OpenError::Link(other),
        }
    }
}

/// The most bytes kept while a packet is not whole.
const MAX_BUFFER: usize = 2 << 20;
/// The keep alive the printer is told, in seconds.
const KEEP_ALIVE_S: u16 = 60;

/// A connector that keeps the fingerprint of the last certificate it was shown, so that a refusal can say which one it was.
struct Noting<'a> {
    inner: &'a mut dyn TlsConnector,
    seen: Option<Fingerprint>,
}

impl TlsConnector for Noting<'_> {
    fn connect(
        &mut self,
        host: &str,
        port: u16,
    ) -> Result<Box<dyn crate::tls::TlsChannel>, LinkError> {
        let channel = self.inner.connect(host, port)?;
        self.seen = Some(Fingerprint::of_der(channel.peer_certificate_der()));
        Ok(channel)
    }
}

/// The fingerprint of the certificate that whoever answers at an address shows. Not one byte is written to it: this is how a person reads it to compare and pin it.
pub fn shown_fingerprint(
    connector: &mut dyn TlsConnector,
    host: &str,
    port: u16,
) -> Result<Fingerprint, LinkError> {
    let mut channel = connect_first_use(connector, host, port)?;
    let seen = *channel.fingerprint();
    channel.close();
    Ok(seen)
}

/// An open conversation with a printer.
pub struct BambuSession {
    channel: PinnedChannel,
    buffer: Vec<u8>,
    report_topic: String,
    request_topic: String,
    sequence: u32,
    state: BambuState,
    limits: ReportLimits,
    wrote: Instant,
    heard: Instant,
}

impl std::fmt::Debug for BambuSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BambuSession { .. }")
    }
}

impl BambuSession {
    /// Opens the channel, logs in, subscribes to the report and asks for the whole state. The reports are read afterwards with `pump`.
    pub fn open(
        connector: &mut dyn TlsConnector,
        target: &DirectTarget,
    ) -> Result<BambuSession, OpenError> {
        let report_topic = bambu::report_topic(&target.serial)?;
        let request_topic = bambu::request_topic(&target.serial)?;
        if target.access_code.is_empty() {
            return Err(OpenError::BadCode);
        }
        let channel = match &target.trust {
            Trust::Pinned(pin) => {
                let mut noting = Noting {
                    inner: connector,
                    seen: None,
                };
                match connect_pinned(&mut noting, &target.host, target.port, pin) {
                    Ok(c) => c,
                    Err(e) => {
                        return Err(match noting.seen {
                            Some(seen) if seen != *pin => OpenError::WrongCertificate { seen },
                            _ => OpenError::from(e),
                        })
                    }
                }
            }
            Trust::FirstUse => connect_first_use(connector, &target.host, target.port)?,
        };
        let mut session = BambuSession {
            channel,
            buffer: Vec::new(),
            report_topic,
            request_topic,
            sequence: 0,
            state: BambuState::new(),
            limits: ReportLimits::default(),
            wrote: Instant::now(),
            heard: Instant::now(),
        };
        session.send(&Packet::Connect {
            client_id: format!("phoenix-3dp-{}", std::process::id()),
            username: Some(LAN_USER.to_string()),
            password: Some(target.access_code.clone()),
            keep_alive_s: KEEP_ALIVE_S,
        })?;
        match session.wait_packet(target.patience)? {
            Packet::ConnAck { code, .. } => code.into_result()?,
            other => {
                return Err(OpenError::Link(LinkError::BadReply(format!(
                    "the printer answered the login with {other:?}"
                ))))
            }
        }
        session.send(&Packet::Subscribe {
            id: 1,
            topic: session.report_topic.clone(),
        })?;
        match session.wait_packet(target.patience)? {
            Packet::SubAck { granted: 0, .. } => {}
            Packet::SubAck { .. } => return Err(OpenError::Link(LinkError::Forbidden)),
            other => {
                return Err(OpenError::Link(LinkError::BadReply(format!(
                    "the printer answered the subscription with {other:?}"
                ))))
            }
        }
        session.ask_everything()?;
        Ok(session)
    }

    /// The fingerprint of the certificate of this conversation.
    pub fn fingerprint(&self) -> Fingerprint {
        *self.channel.fingerprint()
    }

    /// What the reports said so far.
    pub fn state(&self) -> &BambuState {
        &self.state
    }

    /// How long ago something came from the printer.
    pub fn silent_for(&self) -> Duration {
        self.heard.elapsed()
    }

    /// How long ago something was written to the printer.
    pub fn idle_for(&self) -> Duration {
        self.wrote.elapsed()
    }

    fn send(&mut self, packet: &Packet) -> Result<(), LinkError> {
        let bytes = mqtt::encode(packet)?;
        self.channel.write_all(&bytes)?;
        self.wrote = Instant::now();
        Ok(())
    }

    fn publish_text(&mut self, text: String) -> Result<(), LinkError> {
        let topic = self.request_topic.clone();
        self.send(&Packet::Publish {
            topic,
            payload: text.into_bytes(),
            retain: false,
        })
    }

    fn next_sequence(&mut self) -> u32 {
        self.sequence = self.sequence.wrapping_add(1);
        self.sequence
    }

    /// Asks the printer for its whole state again.
    pub fn ask_everything(&mut self) -> Result<(), LinkError> {
        let n = self.next_sequence();
        self.publish_text(bambu::pushall_payload(n))
    }

    /// Keeps the line open.
    pub fn ping(&mut self) -> Result<(), LinkError> {
        self.send(&Packet::PingReq)
    }

    /// Publishes an order. It does not ask whether it is allowed: `bambu_orders::check` comes first. A stop is followed by the orders that set the nozzle and the bed to
    /// zero: they are not asked of the gate either, because the printer still says it is printing and turning a heater off is always allowed.
    pub fn publish(&mut self, order: &Order) -> Result<(), LinkError> {
        self.publish_one(order)?;
        if *order == Order::Stop {
            self.publish_one(&Order::Nozzle(0))?;
            self.publish_one(&Order::Bed(0))?;
        }
        Ok(())
    }

    fn publish_one(&mut self, order: &Order) -> Result<(), LinkError> {
        let n = self.next_sequence();
        let text = payload(n, order)?;
        self.publish_text(text)
    }

    /// One read of the channel into the buffer; `false` when nothing came in the time of one read.
    fn fill(&mut self) -> Result<bool, LinkError> {
        let mut chunk = [0u8; 4096];
        match self.channel.read_some(&mut chunk) {
            Ok(0) => Err(LinkError::NoConnection),
            Ok(n) => {
                self.heard = Instant::now();
                self.buffer.extend_from_slice(&chunk[..n]);
                if self.buffer.len() > MAX_BUFFER {
                    return Err(LinkError::BadReply(
                        "the printer sent two megabytes without a whole packet".to_string(),
                    ));
                }
                Ok(true)
            }
            Err(LinkError::Timeout) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn take_packet(&mut self) -> Result<Option<Packet>, LinkError> {
        match mqtt::decode(&self.buffer)? {
            Some((p, used)) => {
                self.buffer.drain(..used);
                Ok(Some(p))
            }
            None => Ok(None),
        }
    }

    /// The next packet, waiting at most `patience` for it.
    fn wait_packet(&mut self, patience: Duration) -> Result<Packet, LinkError> {
        let start = Instant::now();
        let mut empty = 0u32;
        loop {
            if let Some(p) = self.take_packet()? {
                return Ok(p);
            }
            if !self.fill()? {
                empty += 1;
                // a channel that answers "nothing yet" at once (a simulator) must not spin for the whole time
                if start.elapsed() >= patience || empty >= 10_000 {
                    return Err(LinkError::Timeout);
                }
            }
        }
    }

    /// Reads what has arrived (waiting at most the time of one read) and applies the reports. The answer is the number of reports that changed the state; a report that cannot
    /// be read changes nothing and is not counted.
    pub fn pump(&mut self) -> Result<usize, LinkError> {
        self.fill()?;
        let mut applied = 0;
        while let Some(p) = self.take_packet()? {
            if let Packet::Publish { topic, payload, .. } = p {
                if topic != self.report_topic {
                    continue;
                }
                if let Ok(outcome) = self.state.apply_bytes(&payload, &self.limits) {
                    if outcome.kind != MessageKind::Other {
                        applied += 1;
                    }
                }
            }
        }
        Ok(applied)
    }

    /// Reads until the printer has said what it is doing, at most for `patience`.
    pub fn wait_for_state(&mut self, patience: Duration) -> Result<(), LinkError> {
        let start = Instant::now();
        let mut reads = 0u32;
        while self.state.state.is_none() {
            self.pump()?;
            reads += 1;
            if self.state.state.is_none() && (start.elapsed() >= patience || reads >= 10_000) {
                return Err(LinkError::Timeout);
            }
        }
        Ok(())
    }

    /// Says goodbye and closes.
    pub fn close(&mut self) {
        let _ = self.send(&Packet::Disconnect);
        self.channel.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tls::sim::{Machine, SimPrinter};
    use crate::types::JobState;

    const CERT: &[u8] = b"the certificate of the printer, as DER bytes";
    const SERIAL: &str = "01P00A123456789";
    const CODE: &str = "Ab7Zk39Q";

    fn target(trust: Trust) -> DirectTarget {
        DirectTarget {
            host: "10.20.30.40".to_string(),
            port: 8883,
            serial: SERIAL.to_string(),
            access_code: Secret::new(CODE),
            trust,
            patience: Duration::from_millis(200),
        }
    }

    fn pinned() -> Trust {
        Trust::Pinned(Fingerprint::of_der(CERT))
    }

    #[test]
    fn a_session_logs_in_asks_for_everything_and_reads_the_state() {
        let mut printer = SimPrinter::new(CERT, SERIAL, CODE);
        let mut m = Machine::idle();
        m.gcode_state = "RUNNING".to_string();
        m.percent = 40;
        printer.set_machine(m);
        let mut s = BambuSession::open(&mut printer, &target(pinned())).unwrap();
        s.wait_for_state(Duration::from_millis(200)).unwrap();
        assert_eq!(s.state().state, Some(JobState::Printing));
        assert_eq!(s.state().progress_pct, Some(40.0));
        assert_eq!(printer.seen().pushalls, 1);
        s.publish(&Order::Pause).unwrap();
        s.publish(&Order::Light(true)).unwrap();
        assert_eq!(printer.seen().controls, vec!["pause"]);
        assert_eq!(printer.seen().orders.len(), 1);
        s.ask_everything().unwrap();
        for _ in 0..200 {
            s.pump().unwrap();
        }
        assert_eq!(s.state().state, Some(JobState::Paused));
        s.close();
        assert_eq!(printer.seen().open, 0);
    }

    #[test]
    fn a_stop_also_sets_the_heaters_to_zero() {
        let mut printer = SimPrinter::new(CERT, SERIAL, CODE);
        let mut m = Machine::idle();
        m.gcode_state = "RUNNING".to_string();
        printer.set_machine(m);
        let mut s = BambuSession::open(&mut printer, &target(pinned())).unwrap();
        s.publish(&Order::Stop).unwrap();
        assert_eq!(printer.seen().controls, vec!["stop"]);
        let orders = printer.seen().orders;
        assert_eq!(orders.len(), 2, "{orders:?}");
        assert!(orders[0].contains("M104 S0"), "{orders:?}");
        assert!(orders[1].contains("M140 S0"), "{orders:?}");
        s.close();
    }

    #[test]
    fn another_certificate_gets_not_one_byte_and_its_fingerprint_is_told() {
        let mut other = SimPrinter::new(b"somebody else", SERIAL, CODE);
        let e = BambuSession::open(&mut other, &target(pinned())).unwrap_err();
        assert_eq!(
            e,
            OpenError::WrongCertificate {
                seen: Fingerprint::of_der(b"somebody else")
            }
        );
        assert_eq!(other.seen().bytes, 0);
        assert_eq!(other.seen().open, 0);
    }

    #[test]
    fn the_first_use_gives_the_fingerprint_to_remember_only_if_the_code_is_taken() {
        let mut printer = SimPrinter::new(CERT, SERIAL, CODE);
        let s = BambuSession::open(&mut printer, &target(Trust::FirstUse)).unwrap();
        assert_eq!(s.fingerprint(), Fingerprint::of_der(CERT));
        let mut wrong = SimPrinter::new(CERT, SERIAL, "Zz0Yy9Xx");
        assert_eq!(
            BambuSession::open(&mut wrong, &target(Trust::FirstUse)).unwrap_err(),
            OpenError::BadCode
        );
        assert_eq!(wrong.seen().open, 0);
    }

    #[test]
    fn reading_the_fingerprint_writes_nothing() {
        let mut printer = SimPrinter::new(CERT, SERIAL, CODE);
        assert_eq!(
            shown_fingerprint(&mut printer, "h", 8883).unwrap(),
            Fingerprint::of_der(CERT)
        );
        let seen = printer.seen();
        assert_eq!((seen.bytes, seen.open), (0, 0));
    }

    #[test]
    fn settings_that_are_not_right_never_reach_the_network() {
        let mut printer = SimPrinter::new(CERT, SERIAL, CODE);
        let mut t = target(pinned());
        t.serial = "a/#".to_string();
        assert!(matches!(
            BambuSession::open(&mut printer, &t),
            Err(OpenError::Settings(_))
        ));
        let mut t = target(pinned());
        t.access_code = Secret::default();
        assert_eq!(
            BambuSession::open(&mut printer, &t).unwrap_err(),
            OpenError::BadCode
        );
        assert_eq!(printer.seen().connections, 0);
    }
}
