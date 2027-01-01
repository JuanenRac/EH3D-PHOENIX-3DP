// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/duet.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The Duet driver (RepRapFirmware): the `rr_` HTTP interface of the board running alone, written from its public documentation. It works over any `HttpTransport`.
//! The session is opened with `rr_connect` before the first request and opened again after the board refuses one. Every command is turned into a line of G-code that the
//! firmware documents (M24, M25, M0, M32, M112, M140, M141, G10, M106). What the firmware says about a command is read with `rr_reply`, and a cancel is done only when the board
//! shows that it has paused and then that the print is over. Not tried against a real board.

use crate::driver::{guard, PrinterDriver};
use crate::error::LinkError;
use crate::moonraker::check_status;
use crate::retry::{Sleeper, ThreadSleeper};
use crate::state_map;
use crate::transport::{percent_encode, safe_file_name, HttpRequest, HttpTransport, Method};
use crate::types::{Caps, Command, Family, JobInfo, JobState, PrinterState, Temperature};
use p3dp_core::json::{self, Value};
use p3dp_core::machine::Zone;
use p3dp_core::{Secret, TempLimits};
use p3dp_formats::crc32::crc32;

/// What the driver can do over the `rr_` interface.
pub const CAPS: u32 = Caps::PAUSE
    | Caps::RESUME
    | Caps::CANCEL
    | Caps::EMERGENCY_STOP
    | Caps::GCODE
    | Caps::UPLOAD
    | Caps::FILE_LIST
    | Caps::SET_NOZZLE
    | Caps::SET_BED
    | Caps::SET_CHAMBER
    | Caps::START
    | Caps::FAN;

/// The folder of the board where the files to print are.
pub const DEFAULT_DIRECTORY: &str = "0:/gcodes";

/// The most pages of a list of files that are read (a board with more files than this is not listed whole).
const MAX_LIST_PAGES: usize = 20;

/// How often the board is asked while a cancel waits for it, and how many times: a minute for the pause (the moves that are queued finish first) and another for the end.
const WAIT_STEP_MS: u64 = 500;
const WAIT_STEPS: u32 = 120;

/// The most of a line of the board that is put in an error.
const MAX_SAID_CHARS: usize = 200;

/// The Duet driver.
pub struct DuetDriver<T: HttpTransport> {
    transport: T,
    password: Secret,
    limits: TempLimits,
    allow_raw_gcode: bool,
    directory: String,
    connected: bool,
    sleeper: Box<dyn Sleeper>,
}

impl<T: HttpTransport> DuetDriver<T> {
    /// A driver. `password` may be empty (the board then takes the default one of the firmware).
    pub fn new(
        transport: T,
        password: Secret,
        limits: TempLimits,
        allow_raw_gcode: bool,
    ) -> DuetDriver<T> {
        DuetDriver {
            transport,
            password,
            limits,
            allow_raw_gcode,
            directory: DEFAULT_DIRECTORY.to_string(),
            connected: false,
            sleeper: Box::new(ThreadSleeper),
        }
    }

    /// Another way to wait between two looks at the board (the tests give one that only counts).
    pub fn with_sleeper(mut self, sleeper: Box<dyn Sleeper>) -> DuetDriver<T> {
        self.sleeper = sleeper;
        self
    }

    /// The folder of the board for the files: a drive number, a colon and a path (`0:/gcodes`), with letters, digits and `/ _ - .` only, at most 64 bytes.
    pub fn with_directory(mut self, directory: &str) -> Result<DuetDriver<T>, LinkError> {
        let ok = directory.len() <= 64
            && directory.split_once(":/").is_some_and(|(drive, rest)| {
                drive.len() == 1
                    && drive.bytes().all(|b| b.is_ascii_digit())
                    && !rest.contains("..")
                    && !rest.is_empty()
            })
            && directory.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'.' | b':')
            });
        if !ok {
            return Err(LinkError::Invalid(format!(
                "the folder {directory:?} is not allowed: a drive and a path such as 0:/gcodes"
            )));
        }
        self.directory = directory.trim_end_matches('/').to_string();
        Ok(self)
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Opens the session of the board if it is not open.
    fn ensure_connected(&mut self) -> Result<(), LinkError> {
        if self.connected {
            return Ok(());
        }
        let path = format!(
            "/rr_connect?password={}",
            percent_encode(self.password.expose())
        );
        let r = self.transport.send(&HttpRequest::new(Method::Get, &path))?;
        let r = check_status(r)?;
        let v = json::parse(&r.text()).map_err(|e| LinkError::BadReply(e.to_string()))?;
        match v.get("err").and_then(Value::as_f64) {
            Some(0.0) => {
                self.connected = true;
                Ok(())
            }
            Some(1.0) => Err(LinkError::Auth),
            Some(2.0) => Err(LinkError::Http {
                status: 503,
                detail: "the board has no free session".to_string(),
            }),
            _ => Err(LinkError::BadReply("rr_connect".to_string())),
        }
    }

    /// A request over the open session. A board that refuses it (an expired session) has done nothing with it: the session is opened again and the request is sent once more, so
    /// an order, the emergency stop above all, is not lost. A second refusal closes the session and is the error.
    fn call(
        &mut self,
        method: Method,
        path: &str,
        body: Vec<u8>,
    ) -> Result<crate::transport::HttpResponse, LinkError> {
        self.ensure_connected()?;
        let req = HttpRequest::new(method, path).body(body);
        let mut r = self.transport.send(&req)?;
        if r.status == 401 || r.status == 403 {
            self.connected = false;
            self.ensure_connected()?;
            r = self.transport.send(&req)?;
            if r.status == 401 || r.status == 403 {
                self.connected = false;
            }
        }
        check_status(r)
    }

    fn get_json(&mut self, path: &str) -> Result<Value, LinkError> {
        let r = self.call(Method::Get, path, Vec::new())?;
        json::parse(&r.text()).map_err(|e| LinkError::BadReply(e.to_string()))
    }

    /// The `result` of a key of the object model.
    fn model(&mut self, key: &str) -> Result<Value, LinkError> {
        let v = self.get_json(&format!("/rr_model?key={}&flags=d99", percent_encode(key)))?;
        v.get("result")
            .cloned()
            .ok_or_else(|| LinkError::BadReply(format!("no result for {key}")))
    }

    fn send_line(&mut self, line: &str) -> Result<(), LinkError> {
        let path = format!("/rr_gcode?gcode={}", percent_encode(line));
        self.call(Method::Get, &path, Vec::new()).map(|_| ())
    }

    /// What the board has said since it was last asked.
    fn said(&mut self) -> Result<String, LinkError> {
        Ok(self.call(Method::Get, "/rr_reply", Vec::new())?.text())
    }

    /// Sends a line of G-code and reads what the firmware says: a refusal is an error. The HTTP answer alone only says that the board took the line.
    fn gcode(&mut self, line: &str) -> Result<(), LinkError> {
        // what was left unread belongs to an earlier line
        self.said()?;
        self.send_line(line)?;
        let said = self.said()?;
        refusal(&said)
    }

    /// The emergency stop goes first, with nothing asked before it; a board that no longer answers afterwards is not a failure of the stop.
    fn stop_now(&mut self) -> Result<(), LinkError> {
        self.send_line("M112")?;
        match self.said() {
            Ok(said) => refusal(&said),
            Err(_) => Ok(()),
        }
    }

    fn job_state(&mut self) -> Result<JobState, LinkError> {
        let state = self.model("state")?;
        state
            .get("status")
            .and_then(Value::as_str)
            .map(state_map::rrf)
            .ok_or_else(|| LinkError::BadReply("no status".to_string()))
    }

    /// Looks at the board until `wanted` says that it got there; `false` when it never did.
    fn wait_for(&mut self, wanted: fn(JobState) -> bool) -> Result<bool, LinkError> {
        for step in 0..WAIT_STEPS {
            if step > 0 {
                self.sleeper.sleep_ms(WAIT_STEP_MS);
            }
            if wanted(self.job_state()?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// RepRapFirmware cancels a print only once it is paused: it is paused, seen to be paused, cancelled and seen to be over.
    fn cancel(&mut self) -> Result<(), LinkError> {
        let state = self.job_state()?;
        if !carries_a_print(state) {
            return self.gcode("M0");
        }
        if !matches!(state, JobState::Paused | JobState::Cancelling) {
            if state != JobState::Pausing {
                self.gcode("M25")?;
            }
            if !self.wait_for(|s| s == JobState::Paused || !carries_a_print(s))? {
                return Err(not_done(
                    "the board did not pause, so the print was not cancelled: it may still be printing",
                ));
            }
        }
        self.gcode("M0")?;
        if !self.wait_for(|s| !carries_a_print(s))? {
            return Err(not_done(
                "the board still shows a print after the cancel: look at the printer",
            ));
        }
        Ok(())
    }

    fn file_in_directory(&self, name: &str) -> Result<String, LinkError> {
        safe_file_name(name)?;
        if name.contains(['"', ';']) {
            return Err(LinkError::Invalid(format!(
                "the file name {name:?} is not allowed: no quotes and no semicolons"
            )));
        }
        Ok(format!("{}/{name}", self.directory))
    }
}

/// Whether the board may have a print under way (a change of tool shows as busy).
fn carries_a_print(state: JobState) -> bool {
    state.is_active() || state == JobState::Busy
}

fn not_done(why: &str) -> LinkError {
    LinkError::Http {
        status: 409,
        detail: why.to_string(),
    }
}

/// The first line of a reply of the board that says that it did not do something.
fn refusal(said: &str) -> Result<(), LinkError> {
    match said.lines().find(|l| l.trim_start().starts_with("Error:")) {
        None => Ok(()),
        Some(line) => {
            let line: String = line.trim().chars().take(MAX_SAID_CHARS).collect();
            Err(not_done(&format!("the board refused the command: {line}")))
        }
    }
}

/// The temperature of the heater at a position of the list of heaters (the position comes as a number from the board; a negative one means there is no such heater).
fn heater_temp(heaters: &[Value], index: Option<f64>, zone: Zone) -> Option<Temperature> {
    let i = index?;
    if !((0.0..64.0).contains(&i) && i.fract() == 0.0) {
        return None;
    }
    let h = heaters.get(i as usize)?;
    let actual = h.get("current")?.as_f64()?;
    let wanted = match h.get("state").and_then(Value::as_str) {
        Some("active") => h.get("active"),
        Some("standby") => h.get("standby"),
        _ => None,
    };
    Some(Temperature {
        zone,
        actual,
        target: wanted.and_then(Value::as_f64).unwrap_or(0.0),
    })
}

fn first_number(v: Option<&Value>) -> Option<f64> {
    v.and_then(|a| a.at(0)).and_then(Value::as_f64)
}

impl<T: HttpTransport> PrinterDriver for DuetDriver<T> {
    fn family(&self) -> Family {
        Family::Duet
    }

    fn capabilities(&self) -> Caps {
        Caps(CAPS)
    }

    fn status(&mut self) -> Result<PrinterState, LinkError> {
        let state = match self.model("state") {
            Ok(s) => s,
            Err(LinkError::NoConnection | LinkError::Timeout) => {
                return Ok(PrinterState::offline(Family::Duet))
            }
            Err(e) => return Err(e),
        };
        let raw = state
            .get("status")
            .and_then(Value::as_str)
            .ok_or_else(|| LinkError::BadReply("no status".to_string()))?
            .to_string();
        let heat = self.model("heat")?;
        let tools = self.model("tools")?;
        let heaters = heat.get("heaters").and_then(Value::as_array).unwrap_or(&[]);
        let nozzle = first_number(tools.at(0).and_then(|t| t.get("heaters")));
        let mut temperatures = Vec::new();
        temperatures.extend(heater_temp(heaters, nozzle, Zone::Nozzle));
        temperatures.extend(heater_temp(
            heaters,
            first_number(heat.get("bedHeaters")),
            Zone::Bed,
        ));
        temperatures.extend(heater_temp(
            heaters,
            first_number(heat.get("chamberHeaters")),
            Zone::Chamber,
        ));
        let mut job_state = state_map::rrf(&raw);
        // changing tool in the middle of a job is still that job: it stays in view and can be cancelled
        if raw.eq_ignore_ascii_case("changingTool")
            && self
                .model("job")?
                .path(&["file", "fileName"])
                .and_then(Value::as_str)
                .is_some_and(|name| !name.is_empty())
        {
            job_state = JobState::Printing;
        }
        let job = if job_state.is_active() {
            let j = self.model("job")?;
            let name = j
                .path(&["file", "fileName"])
                .and_then(Value::as_str)
                .unwrap_or("");
            let size = j.path(&["file", "size"]).and_then(Value::as_f64);
            let position = j.get("filePosition").and_then(Value::as_f64);
            let progress = match (position, size) {
                (Some(p), Some(s)) if s > 0.0 && p.is_finite() => p / s * 100.0,
                _ => 0.0,
            };
            let seconds = |v: Option<&Value>| {
                v.and_then(Value::as_f64)
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .map(|n| n as u64)
            };
            Some(JobInfo {
                file: name.rsplit('/').next().unwrap_or("").to_string(),
                progress_pct: progress.clamp(0.0, 100.0),
                elapsed_s: seconds(j.get("duration")),
                remaining_s: seconds(j.path(&["timesLeft", "file"])),
            })
        } else {
            None
        };
        Ok(PrinterState {
            family: Family::Duet,
            state: job_state,
            raw_state: raw,
            temperatures,
            job,
            alerts: Vec::new(),
        })
    }

    fn command(&mut self, command: &Command) -> Result<(), LinkError> {
        guard(
            self.capabilities(),
            command,
            &self.limits,
            self.allow_raw_gcode,
        )?;
        match command {
            Command::Start { file } => {
                let path = self.file_in_directory(file)?;
                self.gcode(&format!("M32 \"{path}\""))
            }
            Command::Pause => self.gcode("M25"),
            Command::Resume => self.gcode("M24"),
            Command::Cancel => self.cancel(),
            Command::EmergencyStop => self.stop_now(),
            Command::SetTemp {
                zone: Zone::Nozzle,
                target_c,
            } => self.gcode(&format!("G10 P0 S{target_c}")),
            Command::SetTemp {
                zone: Zone::Bed,
                target_c,
            } => self.gcode(&format!("M140 S{target_c}")),
            Command::SetTemp {
                zone: Zone::Chamber,
                target_c,
            } => self.gcode(&format!("M141 S{target_c}")),
            // the firmware takes a fraction from 0 to 1 (a value above 1 is out of 255), so a fraction with two decimals is never taken for the wrong scale
            Command::SetFan { percent } => self.gcode(&format!("M106 P0 S{:.2}", percent / 100.0)),
            Command::Gcode { line } => self.gcode(line),
        }
    }

    fn upload(&mut self, name: &str, data: &[u8], start: bool) -> Result<(), LinkError> {
        let path = self.file_in_directory(name)?;
        let url = format!(
            "/rr_upload?name={}&crc32={:08x}",
            percent_encode(&path),
            crc32(data)
        );
        let r = self.call(Method::Post, &url, data.to_vec())?;
        let v = json::parse(&r.text()).map_err(|e| LinkError::BadReply(e.to_string()))?;
        if v.get("err").and_then(Value::as_f64) != Some(0.0) {
            return Err(LinkError::Http {
                status: 500,
                detail: "the board did not keep the file".to_string(),
            });
        }
        if start {
            self.gcode(&format!("M32 \"{path}\""))?;
        }
        Ok(())
    }

    /// A board has few sessions: the one that was opened is given back with `rr_disconnect`.
    fn close(&mut self) {
        if self.connected {
            let _ = self
                .transport
                .send(&HttpRequest::new(Method::Get, "/rr_disconnect"));
            self.connected = false;
        }
    }

    fn list_files(&mut self) -> Result<Vec<String>, LinkError> {
        let mut names = Vec::new();
        let mut first = 0u64;
        for _ in 0..MAX_LIST_PAGES {
            let path = format!(
                "/rr_filelist?dir={}&first={first}",
                percent_encode(&self.directory)
            );
            let v = self.get_json(&path)?;
            let files = v
                .get("files")
                .and_then(Value::as_array)
                .ok_or_else(|| LinkError::BadReply("no files list".to_string()))?;
            names.extend(
                files
                    .iter()
                    .filter(|f| f.get("type").and_then(Value::as_str) != Some("d"))
                    .filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string)),
            );
            // the board says where the next page starts; 0 means there is none
            match v.get("next").and_then(Value::as_f64) {
                Some(n) if (1.0..1e9).contains(&n) && (n as u64) > first => {
                    first = n as u64;
                }
                _ => return Ok(names),
            }
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retry::CountingSleeper;
    use crate::transport::HttpResponse;
    use crate::types::JobState;
    use std::collections::VecDeque;

    /// A transport that gives the prepared answers one after the other and remembers what it was asked.
    struct Script {
        replies: VecDeque<Result<HttpResponse, LinkError>>,
        seen: Vec<HttpRequest>,
    }

    impl HttpTransport for Script {
        fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, LinkError> {
            self.seen.push(req.clone());
            self.replies
                .pop_front()
                .unwrap_or(Err(LinkError::NoConnection))
        }
    }

    const L: TempLimits = TempLimits {
        nozzle_c: 300.0,
        bed_c: 100.0,
        chamber_c: None,
    };

    fn ok(body: &str) -> Result<HttpResponse, LinkError> {
        Ok(HttpResponse::json(200, body))
    }

    const CONNECT: &str = r#"{"err":0,"sessionTimeout":8000}"#;

    /// A driver whose first answer is the good one of `rr_connect`.
    fn driver(replies: Vec<Result<HttpResponse, LinkError>>) -> DuetDriver<Script> {
        let mut all = vec![ok(CONNECT)];
        all.extend(replies);
        let t = Script {
            replies: all.into(),
            seen: Vec::new(),
        };
        DuetDriver::new(t, Secret::new("pa ss"), L, false)
    }

    fn gcode_of(r: &HttpRequest) -> String {
        r.query("gcode").unwrap_or_default()
    }

    /// The lines of G-code that were sent, without the reads of the reply.
    fn lines_of(d: &DuetDriver<Script>) -> Vec<String> {
        d.transport()
            .seen
            .iter()
            .filter_map(|r| r.query("gcode"))
            .collect()
    }

    /// The answers of one command: the old reply is read, the line is taken and the reply is read again.
    fn taken() -> [Result<HttpResponse, LinkError>; 3] {
        [ok(""), ok("{}"), ok("")]
    }

    fn status(word: &str) -> Result<HttpResponse, LinkError> {
        ok(&format!(r#"{{"result":{{"status":"{word}"}}}}"#))
    }

    #[test]
    fn a_change_of_tool_in_the_middle_of_a_job_is_still_printing() {
        let job = || ok(r#"{"result":{"file":{"fileName":"0:/gcodes/a.gcode","size":100}}}"#);
        let mut d = driver(vec![
            status("changingTool"),
            ok(r#"{"result":{}}"#),
            ok(r#"{"result":[]}"#),
            job(),
            job(),
        ]);
        let s = d.status().unwrap();
        assert_eq!(s.state, JobState::Printing);
        assert_eq!(s.job.map(|j| j.file), Some("a.gcode".to_string()));
    }

    #[test]
    fn the_session_is_opened_once_with_the_password_encoded() {
        let mut d = driver([taken(), taken()].concat());
        d.command(&Command::Pause).unwrap();
        d.command(&Command::Resume).unwrap();
        let seen = &d.transport().seen;
        assert_eq!(seen.len(), 7);
        assert_eq!(seen[0].path, "/rr_connect?password=pa%20ss");
        assert_eq!(gcode_of(&seen[2]), "M25");
        assert_eq!(seen[3].path, "/rr_reply");
        assert_eq!(gcode_of(&seen[5]), "M24");
    }

    #[test]
    fn a_wrong_password_and_a_full_board_are_told_apart() {
        let t = |body: &str| Script {
            replies: vec![ok(body)].into(),
            seen: Vec::new(),
        };
        let mut d = DuetDriver::new(t(r#"{"err":1}"#), Secret::new("x"), L, false);
        assert_eq!(d.command(&Command::Pause), Err(LinkError::Auth));
        let mut d = DuetDriver::new(t(r#"{"err":2}"#), Secret::new("x"), L, false);
        assert!(matches!(
            d.command(&Command::Pause),
            Err(LinkError::Http { status: 503, .. })
        ));
        let mut d = DuetDriver::new(t(r#"{"err":9}"#), Secret::new("x"), L, false);
        assert!(matches!(
            d.command(&Command::Pause),
            Err(LinkError::BadReply(_))
        ));
    }

    #[test]
    fn an_expired_session_is_opened_again_and_the_order_sent_once_more() {
        let mut replies = vec![Ok(HttpResponse::json(401, "")), ok(CONNECT)];
        replies.extend(taken());
        let mut d = driver(replies);
        d.command(&Command::Pause).unwrap();
        let seen = &d.transport().seen;
        assert_eq!(seen.len(), 6);
        assert!(seen[2].path.starts_with("/rr_connect"));
        // refused again after the new session: that is the error, and it is not tried a third time
        let refused = || Ok(HttpResponse::json(401, ""));
        let mut d = driver(vec![refused(), ok(CONNECT), refused()]);
        assert_eq!(d.command(&Command::Pause), Err(LinkError::Auth));
        assert_eq!(d.transport().seen.len(), 4);
    }

    #[test]
    fn every_command_is_the_documented_line_of_gcode() {
        let cases: Vec<(Command, &str)> = vec![
            (
                Command::SetTemp {
                    zone: Zone::Nozzle,
                    target_c: 215.0,
                },
                "G10 P0 S215",
            ),
            (
                Command::SetTemp {
                    zone: Zone::Bed,
                    target_c: 60.5,
                },
                "M140 S60.5",
            ),
            (Command::SetFan { percent: 50.0 }, "M106 P0 S0.50"),
            (Command::SetFan { percent: 100.0 }, "M106 P0 S1.00"),
            (Command::SetFan { percent: 0.0 }, "M106 P0 S0.00"),
            (
                Command::Start {
                    file: "my part.gcode".to_string(),
                },
                "M32 \"0:/gcodes/my part.gcode\"",
            ),
        ];
        for (command, line) in cases {
            let mut d = driver(taken().to_vec());
            d.command(&command).unwrap();
            assert_eq!(lines_of(&d), [line], "{command:?}");
        }
        // the emergency stop goes with nothing asked before it, and a silent board afterwards does not fail it
        let mut d = driver(vec![ok("{}")]);
        d.command(&Command::EmergencyStop).unwrap();
        assert_eq!(gcode_of(&d.transport().seen[1]), "M112");
    }

    #[test]
    fn limits_and_names_are_checked_before_anything_is_sent() {
        let mut d = driver(vec![]);
        let hot = Command::SetTemp {
            zone: Zone::Nozzle,
            target_c: 400.0,
        };
        assert!(matches!(d.command(&hot), Err(LinkError::Temp(_))));
        let chamber = Command::SetTemp {
            zone: Zone::Chamber,
            target_c: 40.0,
        };
        assert!(d.command(&chamber).is_err(), "no chamber limit is set");
        for name in ["../x.gcode", "a\"b.gcode", "a;b.gcode"] {
            let c = Command::Start {
                file: name.to_string(),
            };
            assert!(d.command(&c).is_err(), "{name}");
        }
        assert!(d
            .command(&Command::Gcode {
                line: "G28".to_string()
            })
            .is_err());
        assert!(d.transport().seen.is_empty(), "nothing was sent");
    }

    #[test]
    fn raw_gcode_goes_through_when_it_is_allowed() {
        let t = Script {
            replies: vec![ok(CONNECT), ok(""), ok("{}"), ok("")].into(),
            seen: Vec::new(),
        };
        let mut d = DuetDriver::new(t, Secret::default(), L, true);
        d.command(&Command::Gcode {
            line: "G28 X".to_string(),
        })
        .unwrap();
        assert_eq!(lines_of(&d), ["G28 X"]);
    }

    #[test]
    fn the_state_has_the_heaters_and_the_job() {
        let mut d = driver(vec![
            ok(r#"{"key":"state","result":{"status":"processing"}}"#),
            ok(
                r#"{"key":"heat","result":{"bedHeaters":[0,-1],"chamberHeaters":[-1],
                   "heaters":[{"current":59.8,"active":60.0,"standby":0.0,"state":"active"},
                              {"current":214.9,"active":215.0,"standby":150.0,"state":"active"}]}}"#,
            ),
            ok(r#"{"key":"tools","result":[{"heaters":[1],"name":"T0"}]}"#),
            ok(
                r#"{"key":"job","result":{"file":{"fileName":"0:/gcodes/benchy.gcode","size":2000},
                   "filePosition":500,"duration":120,"timesLeft":{"file":360}}}"#,
            ),
        ]);
        let s = d.status().unwrap();
        assert_eq!(s.state, JobState::Printing);
        assert_eq!(s.raw_state, "processing");
        assert_eq!(s.temp(Zone::Nozzle).unwrap().actual, 214.9);
        assert_eq!(s.temp(Zone::Nozzle).unwrap().target, 215.0);
        assert_eq!(s.temp(Zone::Bed).unwrap().target, 60.0);
        assert!(s.temp(Zone::Chamber).is_none());
        let job = s.job.unwrap();
        assert_eq!(job.file, "benchy.gcode");
        assert_eq!(job.progress_pct, 25.0);
        assert_eq!(job.elapsed_s, Some(120));
        assert_eq!(job.remaining_s, Some(360));
        assert!(d.transport().seen[1]
            .path
            .starts_with("/rr_model?key=state"));
    }

    #[test]
    fn an_idle_board_is_not_asked_for_a_job_and_a_heater_that_is_off_has_no_target() {
        let mut d = driver(vec![
            ok(r#"{"result":{"status":"idle"}}"#),
            ok(r#"{"result":{"bedHeaters":[0],"chamberHeaters":[],
                   "heaters":[{"current":24.0,"active":60.0,"state":"off"}]}}"#),
            ok(r#"{"result":[]}"#),
        ]);
        let s = d.status().unwrap();
        assert_eq!(s.state, JobState::Idle);
        assert!(s.job.is_none());
        assert_eq!(s.temp(Zone::Bed).unwrap().target, 0.0);
        assert!(s.temp(Zone::Nozzle).is_none(), "no tool is listed");
        assert_eq!(d.transport().seen.len(), 4);
    }

    #[test]
    fn a_board_that_cannot_be_reached_is_offline_and_a_bad_answer_is_an_error() {
        let t = Script {
            replies: vec![Err(LinkError::NoConnection)].into(),
            seen: Vec::new(),
        };
        let mut d = DuetDriver::new(t, Secret::default(), L, false);
        assert_eq!(d.status().unwrap().state, JobState::Offline);
        let mut d = driver(vec![ok(r#"{"result":{}}"#)]);
        assert!(matches!(d.status(), Err(LinkError::BadReply(_))));
        let mut d = driver(vec![ok(r#"{"nothing":1}"#)]);
        assert!(matches!(d.status(), Err(LinkError::BadReply(_))));
    }

    #[test]
    fn an_upload_puts_the_file_in_the_folder_and_may_start_it() {
        let mut replies = vec![ok(r#"{"err":0}"#)];
        replies.extend(taken());
        let mut d = driver(replies);
        d.upload("a.gcode", b"G28\n", true).unwrap();
        let seen = &d.transport().seen;
        assert_eq!(seen[1].method, Method::Post);
        assert_eq!(seen[1].query("name").as_deref(), Some("0:/gcodes/a.gcode"));
        assert_eq!(seen[1].body, b"G28\n");
        assert_eq!(gcode_of(&seen[3]), "M32 \"0:/gcodes/a.gcode\"");
        // the board did not keep it: it is not started
        let mut d = driver(vec![ok(r#"{"err":1}"#)]);
        assert!(d.upload("a.gcode", b"x", true).is_err());
        assert_eq!(d.transport().seen.len(), 2);
        assert!(driver(vec![]).upload("a.txt", b"x", false).is_err());
    }

    #[test]
    fn the_list_of_files_follows_the_pages_and_leaves_out_the_folders() {
        let mut d = driver(vec![
            ok(
                r#"{"dir":"0:/gcodes","first":0,"files":[{"type":"f","name":"a.gcode"},{"type":"d","name":"old"}],"next":2}"#,
            ),
            ok(r#"{"dir":"0:/gcodes","first":2,"files":[{"type":"f","name":"b.gcode"}],"next":0}"#),
        ]);
        assert_eq!(d.list_files().unwrap(), ["a.gcode", "b.gcode"]);
        let seen = &d.transport().seen;
        assert_eq!(seen[1].query("dir").as_deref(), Some("0:/gcodes"));
        assert_eq!(seen[1].query("first").as_deref(), Some("0"));
        assert_eq!(seen[2].query("first").as_deref(), Some("2"));
    }

    #[test]
    fn a_list_that_never_ends_is_cut_and_a_next_that_goes_back_stops_it() {
        let page = r#"{"files":[{"type":"f","name":"a.gcode"}],"next":0}"#;
        let mut d = driver(vec![ok(page)]);
        assert_eq!(d.list_files().unwrap().len(), 1);
        // a `next` that does not move forward would loop for ever
        let looping = r#"{"files":[{"type":"f","name":"a.gcode"}],"next":0.5}"#;
        let mut d = driver(vec![ok(looping)]);
        assert_eq!(d.list_files().unwrap().len(), 1);
        let replies: Vec<_> = (1..=40)
            .map(|i| ok(&format!(r#"{{"files":[],"next":{i}}}"#)))
            .collect();
        let mut d = driver(replies);
        assert!(d.list_files().unwrap().is_empty());
        assert_eq!(d.transport().seen.len(), 1 + MAX_LIST_PAGES);
    }

    #[test]
    fn the_folder_is_checked() {
        for bad in [
            "",
            "gcodes",
            "0:/",
            "0:/../x",
            "0:/a b",
            "x:/gcodes",
            &format!("0:/{}", "a".repeat(70)),
        ] {
            assert!(driver(vec![]).with_directory(bad).is_err(), "{bad:?}");
        }
        let d = driver(vec![ok("{}")]).with_directory("1:/jobs/").unwrap();
        assert_eq!(d.directory, "1:/jobs");
    }

    #[test]
    fn a_cancel_pauses_first_and_is_done_only_when_the_board_shows_it() {
        let mut replies = vec![status("processing")];
        replies.extend(taken()); // M25
        replies.extend([status("pausing"), status("paused")]);
        replies.extend(taken()); // M0
        replies.push(status("idle"));
        let mut d = driver(replies).with_sleeper(Box::new(CountingSleeper::default()));
        d.command(&Command::Cancel).unwrap();
        assert_eq!(lines_of(&d), ["M25", "M0"]);
    }

    #[test]
    fn a_board_that_does_not_pause_is_not_told_cancelled() {
        let mut replies = vec![status("processing")];
        replies.extend(taken());
        replies.extend((0..WAIT_STEPS).map(|_| status("processing")));
        let mut d = driver(replies).with_sleeper(Box::new(CountingSleeper::default()));
        assert!(d.command(&Command::Cancel).is_err());
        assert_eq!(lines_of(&d), ["M25"]);
    }

    #[test]
    fn a_line_the_firmware_refuses_is_an_error() {
        let mut d = driver(vec![ok(""), ok("{}"), ok("Error: heater 0 fault\n")]);
        let e = d.command(&Command::Pause).unwrap_err();
        assert!(e.to_string().contains("heater 0 fault"), "{e}");
        // an error that was left unread belongs to an earlier line
        let mut d = driver(vec![ok("Error: old one"), ok("{}"), ok("")]);
        d.command(&Command::Pause).unwrap();
    }
}
