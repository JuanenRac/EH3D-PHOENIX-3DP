// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/bambu_feed.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Where the messages of a Bambu report come from, as a contract that can only read. `ReportTransport` hands out one message at a time and has no way to send anything, so a
//! screen or a command built on it cannot change what a printer does. Two implementations exist and both are in memory: `FakeTransport` (a printer made up by a seed, or a list of
//! messages given by hand, with a way to fail on purpose) and `CaptureTransport` (the messages of a file that somebody saved). Their evidence is `simulator` and `capture`: neither
//! talks to a printer. The open conversation with one is `bambu_session`, whose evidence is `printer`.
//!
//! `drain` applies every message of a transport to a `BambuState` and tells what happened to each one: a message that cannot be read is told and skipped, never a reason to stop.

use crate::bambu_report::{BambuState, MessageKind, ReportError, ReportLimits};
use crate::error::LinkError;
use p3dp_core::json::{self, Value};
use p3dp_core::rng::Rng;
use std::collections::VecDeque;

/// Where the figures come from. Nothing is ever «validated» by a simulator or a capture: a result with that evidence says what a program does with messages, not what a printer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    /// A printer made up in memory.
    Simulator,
    /// Messages that were saved in a file.
    Capture,
    /// Whatever answered the direct link at the address of the settings.
    Printer,
}

impl Evidence {
    /// The word of the register of requirements.
    pub fn key(self) -> &'static str {
        match self {
            Evidence::Simulator => "simulator",
            Evidence::Capture => "capture",
            Evidence::Printer => "printer",
        }
    }
}

/// The source of the messages of a report: read only by its shape.
pub trait ReportTransport {
    /// What the messages are.
    fn evidence(&self) -> Evidence;

    /// The next message (the bytes of one MQTT payload), `Ok(None)` when there are no more, or the failure of the link. A message is handed out once.
    fn next_message(&mut self) -> Result<Option<Vec<u8>>, LinkError>;
}

/// The most messages `drain` reads from one transport; a transport that never ends is a mistake, not a wait.
pub const MAX_DRAINED: usize = 100_000;

/// What `drain` found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Drained {
    /// How many messages were read.
    pub messages: usize,
    /// How many of them were reports that updated the state.
    pub reports: usize,
    /// The first 16 messages that could not be read: their place (from 0) and the failure.
    pub failures: Vec<(usize, ReportError)>,
    /// How many messages could not be read.
    pub failure_count: usize,
    /// How many fields were dropped in all the messages that were read.
    pub rejected_fields: usize,
    /// The link failed (the text of the failure) and `drain` stopped there.
    pub link_error: Option<String>,
    /// More than `MAX_DRAINED` messages came and the rest was left.
    pub truncated: bool,
}

/// Applies every message of a transport to a state.
pub fn drain(
    transport: &mut dyn ReportTransport,
    state: &mut BambuState,
    limits: &ReportLimits,
) -> Drained {
    drain_up_to(transport, state, limits, MAX_DRAINED)
}

/// Applies the first `most` messages of a transport (never more than `MAX_DRAINED`) to a state: the state of a print at a point of it.
pub fn drain_up_to(
    transport: &mut dyn ReportTransport,
    state: &mut BambuState,
    limits: &ReportLimits,
    most: usize,
) -> Drained {
    let most = most.min(MAX_DRAINED);
    let mut out = Drained::default();
    loop {
        if out.messages >= most {
            out.truncated = true;
            break;
        }
        match transport.next_message() {
            Ok(Some(bytes)) => {
                let at = out.messages;
                out.messages += 1;
                match state.apply_bytes(&bytes, limits) {
                    Ok(done) => {
                        if done.kind == MessageKind::Status {
                            out.reports += 1;
                        }
                        out.rejected_fields += done.rejected_count;
                    }
                    Err(e) => {
                        out.failure_count += 1;
                        if out.failures.len() < 16 {
                            out.failures.push((at, e));
                        }
                    }
                }
            }
            Ok(None) => break,
            Err(e) => {
                out.link_error = Some(e.to_string());
                break;
            }
        }
    }
    out
}

/// The transport of a made-up printer: messages that were written in advance (by hand or by a seed) and handed out in order.
#[derive(Debug, Clone)]
pub struct FakeTransport {
    queue: VecDeque<Vec<u8>>,
    fail_after: Option<usize>,
    handed: usize,
}

impl FakeTransport {
    /// A transport that hands out these messages.
    pub fn from_messages<I, S>(messages: I) -> FakeTransport
    where
        I: IntoIterator<Item = S>,
        S: Into<Vec<u8>>,
    {
        FakeTransport {
            queue: messages.into_iter().map(Into::into).collect(),
            fail_after: None,
            handed: 0,
        }
    }

    /// Makes the link fail (a timeout) once `n` messages were handed out.
    pub fn failing_after(mut self, n: usize) -> FakeTransport {
        self.fail_after = Some(n);
        self
    }

    /// How many messages are still to be handed out.
    pub fn remaining(&self) -> usize {
        self.queue.len()
    }

    /// A print from the start to its end, the same for the same seed: the whole report first, then `steps` partial reports in which the heaters come up to their target, the
    /// progress and the layers go up, the time left goes down and an error of the HMS list shows up half way and is gone before the end, and the report of the end. `steps` is
    /// kept between 1 and 1000.
    pub fn print_job(seed: u64, steps: usize) -> FakeTransport {
        let steps = steps.clamp(1, 1000);
        let mut rng = Rng::new(seed);
        let total_layers = 200u32;
        let total_minutes = 90u32;
        let mut messages = vec![format!(
            concat!(
                r#"{{"print":{{"command":"push_status","gcode_state":"PREPARE","subtask_name":"simulated_part","#,
                r#""mc_percent":0,"mc_remaining_time":{rem},"layer_num":0,"total_layer_num":{layers},"#,
                r#""nozzle_temper":24.0,"nozzle_target_temper":220,"bed_temper":23.5,"bed_target_temper":60,"#,
                r#""chamber_temper":24,"nozzle_diameter":"0.4","spd_lvl":2,"cooling_fan_speed":"0","#,
                r#""big_fan1_speed":"0","big_fan2_speed":"0","wifi_signal":"-48dBm","print_error":0,"hms":[],"#,
                r#""lights_report":[{{"node":"chamber_light","mode":"on"}}],"#,
                r#""ams":{{"ams":[{{"id":"0","humidity":"4","temp":"25.0","tray":["#,
                r#"{{"id":"0","tray_type":"PLA","tray_color":"FFFFFFFF","remain":90}},"#,
                r#"{{"id":"1","tray_type":"PETG","tray_color":"1E90FFFF","remain":55}},"#,
                r#"{{"id":"2"}},{{"id":"3"}}]}}],"tray_now":"0"}}}}}}"#
            ),
            rem = total_minutes,
            layers = total_layers
        )];
        for i in 1..=steps {
            let done = i as f64 / steps as f64;
            let nozzle = 24.0 + (220.0 - 24.0) * (done * 4.0).min(1.0) + rng.range(-0.4, 0.4);
            let bed = 23.5 + (60.0 - 23.5) * (done * 3.0).min(1.0) + rng.range(-0.2, 0.2);
            let layer = (done * f64::from(total_layers)).floor() as u32;
            let remaining = ((1.0 - done) * f64::from(total_minutes)).ceil() as u32;
            let state = if i == steps { "FINISH" } else { "RUNNING" };
            let percent = if i == steps {
                100
            } else {
                (done * 100.0).floor() as u32
            };
            let hms = if i * 2 == steps || (steps == 1 && i == 1) {
                r#","hms":[{"attr":201327360,"code":196609}]"#
            } else if i * 2 == steps + 2 {
                r#","hms":[]"#
            } else {
                ""
            };
            messages.push(format!(
                concat!(
                    r#"{{"print":{{"gcode_state":"{state}","mc_percent":{percent},"mc_remaining_time":{rem},"#,
                    r#""layer_num":{layer},"nozzle_temper":{nozzle:.1},"bed_temper":{bed:.1}{hms}}}}}"#
                ),
                state = state,
                percent = percent,
                rem = remaining,
                layer = layer,
                nozzle = nozzle,
                bed = bed,
                hms = hms
            ));
        }
        FakeTransport::from_messages(messages)
    }
}

impl ReportTransport for FakeTransport {
    fn evidence(&self) -> Evidence {
        Evidence::Simulator
    }

    fn next_message(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        if self.fail_after.is_some_and(|n| self.handed >= n) {
            return Err(LinkError::Timeout);
        }
        let next = self.queue.pop_front();
        if next.is_some() {
            self.handed += 1;
        }
        Ok(next)
    }
}

/// The limits of the reader of a capture file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureLimits {
    /// The largest file, in bytes.
    pub max_bytes: usize,
    /// The most messages.
    pub max_messages: usize,
}

impl Default for CaptureLimits {
    fn default() -> CaptureLimits {
        CaptureLimits {
            max_bytes: 8 << 20,
            max_messages: 10_000,
        }
    }
}

/// The transport of a capture: the messages of a file, in the order they were saved.
#[derive(Debug, Clone)]
pub struct CaptureTransport {
    queue: VecDeque<Vec<u8>>,
}

impl CaptureTransport {
    /// Reads a capture. It is one of these, and nothing else is looked for: a JSON array of messages (each one an object, or a text that holds one), an object with a `messages`
    /// array, one message as an object, or one message in each line (JSON lines). A message in a capture is not checked here: `drain` tells the ones that cannot be read.
    pub fn from_text(text: &str, limits: &CaptureLimits) -> Result<CaptureTransport, ReportError> {
        if text.len() > limits.max_bytes {
            return Err(ReportError::TooLarge {
                bytes: text.len(),
                max: limits.max_bytes,
            });
        }
        let trimmed = text.trim();
        let mut messages: Vec<String> = Vec::new();
        let whole = if trimmed.starts_with('[') || trimmed.starts_with('{') {
            json::parse(trimmed).ok()
        } else {
            None
        };
        match whole {
            Some(Value::Arr(items)) => collect(&items, limits, &mut messages)?,
            Some(Value::Obj(members)) => {
                let list = members.iter().find(|(k, _)| k == "messages");
                match list {
                    Some((_, Value::Arr(items))) => collect(items, limits, &mut messages)?,
                    Some(_) => return Err(ReportError::NotAnObject),
                    None => messages.push(trimmed.to_string()),
                }
            }
            _ => {
                for line in trimmed.lines().map(str::trim).filter(|l| !l.is_empty()) {
                    if messages.len() >= limits.max_messages {
                        return Err(ReportError::TooManyMessages {
                            max: limits.max_messages,
                        });
                    }
                    messages.push(line.to_string());
                }
            }
        }
        if messages.is_empty() {
            return Err(ReportError::EmptyCapture);
        }
        Ok(CaptureTransport {
            queue: messages.into_iter().map(String::into_bytes).collect(),
        })
    }

    /// How many messages are still to be handed out.
    pub fn remaining(&self) -> usize {
        self.queue.len()
    }
}

fn collect(
    items: &[Value],
    limits: &CaptureLimits,
    out: &mut Vec<String>,
) -> Result<(), ReportError> {
    if items.len() > limits.max_messages {
        return Err(ReportError::TooManyMessages {
            max: limits.max_messages,
        });
    }
    for item in items {
        match item {
            Value::Str(s) => out.push(s.clone()),
            other => out.push(other.to_json()),
        }
    }
    Ok(())
}

impl ReportTransport for CaptureTransport {
    fn evidence(&self) -> Evidence {
        Evidence::Capture
    }

    fn next_message(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        Ok(self.queue.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::JobState;
    use p3dp_core::machine::Zone;

    fn limits() -> ReportLimits {
        ReportLimits::default()
    }

    fn run(mut t: impl ReportTransport) -> (BambuState, Drained) {
        let mut s = BambuState::new();
        let d = drain(&mut t, &mut s, &limits());
        (s, d)
    }

    #[test]
    fn a_made_up_print_runs_from_the_start_to_its_end() {
        let (s, d) = run(FakeTransport::print_job(1, 20));
        assert_eq!(d.messages, 21);
        assert_eq!(d.reports, 21);
        assert_eq!((d.failure_count, d.rejected_fields), (0, 0));
        assert!(d.link_error.is_none() && !d.truncated);
        assert_eq!(s.state, Some(JobState::Finished));
        assert_eq!(s.progress_pct, Some(100.0));
        assert_eq!(s.remaining_s, Some(0));
        assert_eq!(s.layer, Some(200));
        assert_eq!(s.total_layers, Some(200));
        assert!(s.hms.is_empty(), "the error of the middle is gone");
        let p = s.to_printer_state();
        assert!((p.temp(Zone::Nozzle).unwrap().actual - 220.0).abs() < 0.6);
        assert!((p.temp(Zone::Bed).unwrap().actual - 60.0).abs() < 0.3);
        assert_eq!(s.ams[0].trays.len(), 4);
        assert_eq!(s.file.as_deref(), Some("simulated_part"));
    }

    #[test]
    fn the_same_seed_makes_the_same_print_and_another_seed_a_different_one() {
        let all = |seed: u64| {
            let mut t = FakeTransport::print_job(seed, 12);
            let mut v = Vec::new();
            while let Some(m) = t.next_message().unwrap() {
                v.push(m);
            }
            v
        };
        assert_eq!(all(5), all(5));
        assert_ne!(all(5), all(6));
        assert_eq!(all(5).len(), 13);
    }

    #[test]
    fn halfway_the_state_is_a_print_with_an_error_and_a_progress() {
        let mut t = FakeTransport::print_job(3, 10);
        let mut s = BambuState::new();
        // the whole report and half of the steps
        for _ in 0..6 {
            let m = t.next_message().unwrap().unwrap();
            s.apply_bytes(&m, &limits()).unwrap();
        }
        assert_eq!(s.state, Some(JobState::Printing));
        assert_eq!(s.progress_pct, Some(50.0));
        assert_eq!(s.hms.len(), 1);
        assert_eq!(s.hms[0].code_text(), "HMS_0C00_0300_0003_0001");
        assert_eq!(s.layer, Some(100));
        assert_eq!(s.remaining_s, Some(45 * 60));
    }

    #[test]
    fn the_number_of_steps_is_kept_in_its_range() {
        for (asked, messages) in [(0usize, 2usize), (1, 2), (1000, 1001), (5000, 1001)] {
            let (_, d) = run(FakeTransport::print_job(9, asked));
            assert_eq!(d.messages, messages, "{asked}");
            assert_eq!(d.failure_count, 0, "{asked}");
        }
    }

    #[test]
    fn a_transport_that_reads_cannot_write_and_says_what_its_evidence_is() {
        let fake = FakeTransport::print_job(1, 2);
        assert_eq!(fake.evidence(), Evidence::Simulator);
        assert_eq!(fake.evidence().key(), "simulator");
        let capture =
            CaptureTransport::from_text(r#"{"print":{"mc_percent":1}}"#, &CaptureLimits::default())
                .unwrap();
        assert_eq!(capture.evidence(), Evidence::Capture);
        assert_eq!(capture.evidence().key(), "capture");
        // the trait has one method that hands a message out and nothing that sends one
        let mut t: Box<dyn ReportTransport> = Box::new(capture);
        assert!(t.next_message().unwrap().is_some());
        assert!(t.next_message().unwrap().is_none());
    }

    #[test]
    fn a_link_that_fails_stops_the_reading_and_keeps_what_was_read() {
        let (s, d) = run(FakeTransport::print_job(1, 10).failing_after(4));
        assert_eq!(d.messages, 4);
        assert_eq!(d.link_error.as_deref(), Some("no answer in time"));
        assert_eq!(s.reports, 4);
        // a link that fails at once reads nothing
        let (s, d) = run(FakeTransport::print_job(1, 10).failing_after(0));
        assert_eq!(d.messages, 0);
        assert!(d.link_error.is_some());
        assert_eq!(s, BambuState::new());
    }

    #[test]
    fn a_message_that_cannot_be_read_is_told_and_skipped_and_the_others_are_applied() {
        let t = FakeTransport::from_messages([
            r#"{"print":{"mc_percent":10}}"#.to_string(),
            "not json".to_string(),
            r#"{"print":{"mc_percent":"x","layer_num":3}}"#.to_string(),
            "[1]".to_string(),
            r#"{"info":{"command":"get_version"}}"#.to_string(),
        ]);
        let (s, d) = run(t);
        assert_eq!(d.messages, 5);
        assert_eq!(d.reports, 2);
        assert_eq!(d.failure_count, 2);
        assert_eq!(d.rejected_fields, 1);
        assert_eq!(d.failures[0].0, 1);
        assert_eq!(d.failures[0].1.code(), "bambu-report-not-json");
        assert_eq!(d.failures[1].0, 3);
        assert_eq!(d.failures[1].1.code(), "bambu-report-not-object");
        assert_eq!(s.progress_pct, Some(10.0));
        assert_eq!(s.layer, Some(3));
    }

    #[test]
    fn only_the_first_sixteen_failures_are_kept_but_all_are_counted() {
        let t = FakeTransport::from_messages(["x"; 40]);
        let (_, d) = run(t);
        assert_eq!(d.failure_count, 40);
        assert_eq!(d.failures.len(), 16);
        assert_eq!(d.messages, 40);
    }

    #[test]
    fn the_first_messages_give_the_state_of_the_print_at_that_point() {
        let mut t = FakeTransport::print_job(2, 10);
        let mut s = BambuState::new();
        let d = drain_up_to(&mut t, &mut s, &limits(), 3);
        assert_eq!(d.messages, 3);
        assert_eq!(s.reports, 3);
        assert_eq!(t.remaining(), 8);
        // nothing at all, and more than there are
        let mut s = BambuState::new();
        let d = drain_up_to(&mut FakeTransport::print_job(2, 10), &mut s, &limits(), 0);
        assert_eq!(d.messages, 0);
        assert_eq!(s, BambuState::new());
        let mut s = BambuState::new();
        let d = drain_up_to(&mut FakeTransport::print_job(2, 10), &mut s, &limits(), 500);
        assert_eq!(d.messages, 11);
        assert!(!d.truncated);
    }

    #[test]
    fn a_transport_that_never_ends_is_cut_at_the_limit() {
        struct Endless;
        impl ReportTransport for Endless {
            fn evidence(&self) -> Evidence {
                Evidence::Simulator
            }
            fn next_message(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
                Ok(Some(b"{}".to_vec()))
            }
        }
        let mut s = BambuState::new();
        let d = drain(&mut Endless, &mut s, &limits());
        assert!(d.truncated);
        assert_eq!(d.messages, MAX_DRAINED);
        assert_eq!(d.failure_count, 0);
    }

    fn cap(text: &str) -> Result<CaptureTransport, ReportError> {
        CaptureTransport::from_text(text, &CaptureLimits::default())
    }

    #[test]
    fn a_capture_is_an_array_an_object_with_messages_one_message_or_lines() {
        let a = r#"[{"print":{"mc_percent":1}},{"print":{"mc_percent":2}},"{\"print\":{\"mc_percent\":3}}"]"#;
        let b =
            r#"{"messages":[{"print":{"mc_percent":1}},{"print":{"mc_percent":2}}],"note":"x"}"#;
        let c = r#"{"print":{"mc_percent":1,"layer_num":2}}"#;
        let d = "{\"print\":{\"mc_percent\":1}}\n\n  {\"print\":{\"mc_percent\":2}}  \r\n{\"print\":{\"mc_percent\":3}}\n";
        let pretty = "{\n  \"print\": {\n    \"mc_percent\": 7\n  }\n}\n";
        for (text, messages, last) in [
            (a, 3usize, 3.0),
            (b, 2, 2.0),
            (c, 1, 1.0),
            (d, 3, 3.0),
            (pretty, 1, 7.0),
        ] {
            let t = cap(text).unwrap();
            assert_eq!(t.remaining(), messages, "{text}");
            let (s, done) = run(t);
            assert_eq!(done.failure_count, 0, "{text}");
            assert_eq!(s.progress_pct, Some(last), "{text}");
        }
    }

    #[test]
    fn a_capture_that_is_empty_too_big_or_too_long_is_refused_with_its_code() {
        for empty in ["", "   \n  ", "[]", r#"{"messages":[]}"#] {
            assert_eq!(
                cap(empty).unwrap_err().code(),
                "bambu-capture-empty",
                "{empty:?}"
            );
        }
        assert_eq!(
            cap(r#"{"messages":{"a":1}}"#).unwrap_err().code(),
            "bambu-report-not-object"
        );
        let small = CaptureLimits {
            max_bytes: 20,
            max_messages: 2,
        };
        let e = CaptureTransport::from_text(&"x".repeat(21), &small).unwrap_err();
        assert_eq!(e.code(), "bambu-report-too-large");
        let e = CaptureTransport::from_text("{}\n{}\n{}\n", &small).unwrap_err();
        assert_eq!(e.code(), "bambu-capture-too-many-messages");
        let e = CaptureTransport::from_text(
            "[{},{},{}]",
            &CaptureLimits {
                max_bytes: 100,
                ..small
            },
        )
        .unwrap_err();
        assert_eq!(e.code(), "bambu-capture-too-many-messages");
        // at the limit it is read
        assert!(CaptureTransport::from_text("{}\n{}\n", &small).is_ok());
    }

    #[test]
    fn a_capture_with_damaged_lines_gives_the_good_ones_and_names_the_bad_ones() {
        let text = "{\"print\":{\"gcode_state\":\"IDLE\"}}\nGARBAGE\n{\"print\":{\"gcode_state\":\"RUNNING\",\"mc_percent\":9}}\n{\"print\":";
        let (s, d) = run(cap(text).unwrap());
        assert_eq!(d.messages, 4);
        assert_eq!(d.failure_count, 2);
        assert_eq!(d.failures[0].0, 1);
        assert_eq!(d.failures[1].0, 3);
        assert_eq!(s.state, Some(JobState::Printing));
        assert_eq!(s.progress_pct, Some(9.0));
    }

    #[test]
    fn a_hostile_capture_costs_only_what_the_limits_allow() {
        // a big message inside a capture is refused when it is applied, not when the file is read
        let big = format!(
            r#"{{"print":{{"subtask_name":"{}"}}}}"#,
            "a".repeat(300_000)
        );
        let text = format!("[{big},{{\"print\":{{\"mc_percent\":4}}}}]");
        let (s, d) = run(cap(&text).unwrap());
        assert_eq!(d.failure_count, 1);
        assert_eq!(d.failures[0].1.code(), "bambu-report-too-large");
        assert_eq!(s.progress_pct, Some(4.0));
        // a thousand nested arrays in the container are not followed
        let deep = format!("{}{}", "[".repeat(1000), "]".repeat(1000));
        let (s, d) = run(cap(&deep).unwrap());
        assert_eq!(s.reports, 0);
        assert_eq!(d.failure_count, d.messages);
    }
}
