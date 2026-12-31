// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/sim_other.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The printer in memory of `sim` as a PrusaLink server and as a Duet board, so that the two drivers meet a server that keeps a state (a print that runs, a pause that holds, a
//! file that is stored) and not only the answers that a test made up for one request. They are written from the public descriptions of both interfaces; no real printer has
//! been asked, so what they say is what the descriptions say and nothing more.

use crate::error::LinkError;
use crate::sim::{err_json, faulted, num, Shared, SimState};
use crate::transport::{HttpRequest, HttpResponse, HttpTransport, Method};
use p3dp_core::json::Value;

fn text(t: &str) -> Value {
    Value::Str(t.to_string())
}

/// The simulated PrusaLink server.
#[derive(Debug, Clone)]
pub struct SimPrusaLink {
    pub core: Shared,
}

impl SimPrusaLink {
    pub fn new(core: Shared) -> SimPrusaLink {
        SimPrusaLink { core }
    }

    fn handle(&self, req: &HttpRequest) -> HttpResponse {
        let mut c = self.core.borrow_mut();
        let done = |r: Result<(), String>| match r {
            Ok(()) => HttpResponse {
                status: 204,
                body: Vec::new(),
                challenge: None,
            },
            Err(e) => err_json(409, &e),
        };
        let route = req.route().to_string();
        if let Some(rest) = route.strip_prefix("/api/v1/files/") {
            // `<storage>/<name>`, and `<storage>/` for the list
            let (_, name) = rest.split_once('/').unwrap_or((rest, ""));
            let name = crate::transport::percent_decode(name);
            return match (req.method, name.is_empty()) {
                (Method::Get, true) => {
                    let children: Vec<Value> = c
                        .files
                        .iter()
                        .map(|(n, _)| {
                            Value::object(vec![("name", text(n)), ("type", text("PRINT_FILE"))])
                        })
                        .collect();
                    HttpResponse::json(
                        200,
                        &Value::object(vec![("children", Value::Arr(children))]).to_json(),
                    )
                }
                (Method::Post, false) => done(c.start(&name)),
                (Method::Put, false) => {
                    let overwrite = req.header_value("Overwrite") == Some("?1");
                    if !overwrite && c.files.iter().any(|(n, _)| *n == name) {
                        return err_json(409, "the file is there already");
                    }
                    c.store(&name, req.body.clone());
                    if req.header_value("Print-After-Upload") == Some("?1") {
                        let _ = c.start(&name);
                    }
                    HttpResponse {
                        status: 201,
                        body: Vec::new(),
                        challenge: None,
                    }
                }
                _ => err_json(404, "not found"),
            };
        }
        let active = matches!(c.state, SimState::Printing | SimState::Paused);
        match (req.method, route.as_str()) {
            (Method::Get, "/api/v1/status") => {
                let state = match c.state {
                    SimState::Idle => "IDLE",
                    SimState::Printing => "PRINTING",
                    SimState::Paused => "PAUSED",
                    SimState::Complete => "FINISHED",
                    SimState::Cancelled => "STOPPED",
                    SimState::Error | SimState::Shutdown => "ERROR",
                };
                let mut members = vec![(
                    "printer",
                    Value::object(vec![
                        ("state", text(state)),
                        ("temp_nozzle", num(c.nozzle)),
                        ("target_nozzle", num(c.nozzle_target)),
                        ("temp_bed", num(c.bed)),
                        ("target_bed", num(c.bed_target)),
                    ]),
                )];
                if active {
                    let left = ((1.0 - c.progress) * c.total_s).max(0.0);
                    members.push((
                        "job",
                        Value::object(vec![
                            ("id", Value::Num(1.0)),
                            ("progress", num(c.progress * 100.0)),
                            ("time_printing", Value::Num(c.elapsed_s.floor())),
                            ("time_remaining", Value::Num(left.floor())),
                        ]),
                    ));
                }
                HttpResponse::json(200, &Value::object(members).to_json())
            }
            (Method::Get, "/api/v1/job") => {
                if !active {
                    return HttpResponse {
                        status: 204,
                        body: Vec::new(),
                        challenge: None,
                    };
                }
                let file = c.file.clone().unwrap_or_default();
                HttpResponse::json(
                    200,
                    &Value::object(vec![
                        ("id", Value::Num(1.0)),
                        (
                            "file",
                            Value::object(vec![
                                ("name", text(&file)),
                                ("display_name", text(&file)),
                            ]),
                        ),
                    ])
                    .to_json(),
                )
            }
            (Method::Put, "/api/v1/job/1/pause") => done(c.pause()),
            (Method::Put, "/api/v1/job/1/resume") => done(c.resume()),
            (Method::Delete, "/api/v1/job/1") => done(c.cancel()),
            _ => err_json(404, "not found"),
        }
    }
}

impl HttpTransport for SimPrusaLink {
    fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, LinkError> {
        if let Some(r) = faulted(&self.core, req, "X-Api-Key") {
            return r;
        }
        Ok(self.handle(req))
    }
}

/// The simulated Duet board (RepRapFirmware in standalone mode).
#[derive(Debug, Clone)]
pub struct SimDuet {
    pub core: Shared,
    /// The password the board asks for in `rr_connect` (empty: any).
    pub password: String,
    /// What the board has to say about the commands, until `rr_reply` is read.
    pub reply: std::rc::Rc<std::cell::RefCell<String>>,
}

impl SimDuet {
    pub fn new(core: Shared) -> SimDuet {
        SimDuet {
            core,
            password: String::new(),
            reply: Default::default(),
        }
    }

    fn reply(v: Value) -> HttpResponse {
        HttpResponse::json(200, &v.to_json())
    }

    fn model(&self, key: &str) -> Value {
        let c = self.core.borrow();
        let result = match key {
            "state" => {
                let status = match c.state {
                    SimState::Idle | SimState::Complete | SimState::Cancelled => "idle",
                    SimState::Printing => "processing",
                    SimState::Paused => "paused",
                    SimState::Error | SimState::Shutdown => "halted",
                };
                Value::object(vec![("status", text(status))])
            }
            "heat" => {
                let heater = |current: f64, target: f64| {
                    Value::object(vec![
                        ("current", num(current)),
                        ("active", num(target)),
                        ("standby", Value::Num(0.0)),
                        ("state", text(if target > 0.0 { "active" } else { "off" })),
                    ])
                };
                Value::object(vec![
                    (
                        "heaters",
                        Value::Arr(vec![
                            heater(c.bed, c.bed_target),
                            heater(c.nozzle, c.nozzle_target),
                        ]),
                    ),
                    ("bedHeaters", Value::Arr(vec![Value::Num(0.0)])),
                    ("chamberHeaters", Value::Arr(vec![Value::Num(-1.0)])),
                ])
            }
            "tools" => Value::Arr(vec![Value::object(vec![(
                "heaters",
                Value::Arr(vec![Value::Num(1.0)]),
            )])]),
            "job" => {
                let size = 100_000.0;
                Value::object(vec![
                    (
                        "file",
                        Value::object(vec![
                            (
                                "fileName",
                                text(&format!("0:/gcodes/{}", c.file.clone().unwrap_or_default())),
                            ),
                            ("size", Value::Num(size)),
                        ]),
                    ),
                    ("filePosition", Value::Num((c.progress * size).floor())),
                    ("duration", Value::Num(c.elapsed_s.floor())),
                    (
                        "timesLeft",
                        Value::object(vec![(
                            "file",
                            Value::Num(((1.0 - c.progress) * c.total_s).max(0.0).floor()),
                        )]),
                    ),
                ])
            }
            _ => Value::Null,
        };
        Value::object(vec![
            ("key", text(key)),
            ("flags", text("d99")),
            ("result", result),
        ])
    }

    fn handle(&self, req: &HttpRequest) -> HttpResponse {
        let route = req.route().to_string();
        match (req.method, route.as_str()) {
            (Method::Get, "/rr_connect") => {
                let given = req.query("password").unwrap_or_default();
                let err = if self.password.is_empty() || given == self.password {
                    0.0
                } else {
                    1.0
                };
                Self::reply(Value::object(vec![("err", Value::Num(err))]))
            }
            (Method::Get, "/rr_disconnect") => {
                Self::reply(Value::object(vec![("err", Value::Num(0.0))]))
            }
            (Method::Get, "/rr_model") => {
                Self::reply(self.model(&req.query("key").unwrap_or_default()))
            }
            (Method::Get, "/rr_gcode") => {
                let line = req.query("gcode").unwrap_or_default();
                let mut c = self.core.borrow_mut();
                let word = line
                    .split_ascii_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_uppercase();
                let mut refused = None;
                match word.as_str() {
                    "M25" => {
                        refused = c.pause().err();
                    }
                    "M24" => {
                        refused = c.resume().err();
                    }
                    // RepRapFirmware cancels a print only once it is paused
                    "M0" if c.state == SimState::Printing => {
                        refused =
                            Some("Pause the print before attempting to cancel it".to_string());
                    }
                    "M0" => {
                        let _ = c.cancel();
                    }
                    "M32" => {
                        let name = line
                            .split('"')
                            .nth(1)
                            .and_then(|p| p.rsplit('/').next())
                            .unwrap_or("")
                            .to_string();
                        refused = c.start(&name).err();
                    }
                    _ => c.gcode(&line),
                }
                if let Some(why) = refused {
                    self.reply.borrow_mut().push_str(&format!("Error: {why}\n"));
                }
                Self::reply(Value::object(vec![("buff", Value::Num(240.0))]))
            }
            (Method::Get, "/rr_reply") => {
                HttpResponse::json(200, &std::mem::take(&mut *self.reply.borrow_mut()))
            }
            (Method::Post, "/rr_upload") => {
                let name = req
                    .query("name")
                    .and_then(|p| p.rsplit('/').next().map(str::to_string))
                    .unwrap_or_default();
                // a checksum that does not agree with the bytes keeps nothing
                let agrees = req.query("crc32").is_none_or(|c| {
                    u32::from_str_radix(&c, 16).ok() == Some(p3dp_formats::crc32::crc32(&req.body))
                });
                if !agrees {
                    return Self::reply(Value::object(vec![("err", Value::Num(1.0))]));
                }
                self.core.borrow_mut().store(&name, req.body.clone());
                Self::reply(Value::object(vec![("err", Value::Num(0.0))]))
            }
            (Method::Get, "/rr_filelist") => {
                let c = self.core.borrow();
                let files: Vec<Value> = c
                    .files
                    .iter()
                    .map(|(n, d)| {
                        Value::object(vec![
                            ("type", text("f")),
                            ("name", text(n)),
                            ("size", Value::Num(d.len() as f64)),
                        ])
                    })
                    .collect();
                Self::reply(Value::object(vec![
                    ("dir", text(&req.query("dir").unwrap_or_default())),
                    ("first", Value::Num(0.0)),
                    ("files", Value::Arr(files)),
                    ("next", Value::Num(0.0)),
                ]))
            }
            _ => err_json(404, "not found"),
        }
    }
}

impl HttpTransport for SimDuet {
    fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, LinkError> {
        if let Some(r) = faulted(&self.core, req, "X-None") {
            return r;
        }
        Ok(self.handle(req))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::PrinterDriver;
    use crate::duet::DuetDriver;
    use crate::prusalink::PrusaLinkDriver;
    use crate::sim::SimCore;
    use crate::types::{Command, JobState};
    use p3dp_core::machine::Zone;
    use p3dp_core::{Secret, TempLimits};

    const L: TempLimits = TempLimits {
        nozzle_c: 300.0,
        bed_c: 120.0,
        chamber_c: None,
    };

    #[test]
    fn a_prusalink_printer_in_memory_runs_a_job_and_the_driver_follows_it() {
        let core = SimCore::shared();
        core.borrow_mut().total_s = 1800.0;
        let mut d =
            PrusaLinkDriver::new(SimPrusaLink::new(core.clone()), Secret::new("k"), L, false)
                .with_overwrite(true);
        assert_eq!(d.status().unwrap().state, JobState::Idle);
        d.upload("cube.gcode", b"G28\n", true).unwrap();
        assert_eq!(d.list_files().unwrap(), ["cube.gcode"]);
        core.borrow_mut().advance(900.0);
        let s = d.status().unwrap();
        assert_eq!(s.state, JobState::Printing);
        let j = s.job.unwrap();
        assert_eq!(j.file, "cube.gcode");
        assert!((j.progress_pct - 50.0).abs() < 1.0, "{}", j.progress_pct);
        d.command(&Command::Pause).unwrap();
        assert_eq!(d.status().unwrap().state, JobState::Paused);
        d.command(&Command::Resume).unwrap();
        d.command(&Command::Cancel).unwrap();
        assert_eq!(d.status().unwrap().state, JobState::Cancelled);
        // what PrusaLink cannot do is refused, and a file that is there is not overwritten without the word
        assert!(d.command(&Command::EmergencyStop).is_err());
        let mut keep =
            PrusaLinkDriver::new(SimPrusaLink::new(core.clone()), Secret::new(""), L, false);
        assert!(keep.upload("cube.gcode", b"G28\n", false).is_err());
    }

    #[test]
    fn a_duet_board_in_memory_opens_its_session_runs_a_job_and_the_driver_follows_it() {
        let core = SimCore::shared();
        core.borrow_mut().total_s = 1800.0;
        let mut sim = SimDuet::new(core.clone());
        sim.password = "secret".to_string();
        let mut d = DuetDriver::new(sim.clone(), Secret::new("secret"), L, false);
        assert_eq!(d.status().unwrap().state, JobState::Idle);
        d.upload("cube.gcode", b"G28\n", true).unwrap();
        assert_eq!(d.list_files().unwrap(), ["cube.gcode"]);
        d.command(&Command::SetTemp {
            zone: Zone::Nozzle,
            target_c: 205.0,
        })
        .unwrap();
        core.borrow_mut().advance(900.0);
        let s = d.status().unwrap();
        assert_eq!(s.state, JobState::Printing);
        assert_eq!(s.temp(Zone::Nozzle).unwrap().target, 205.0);
        assert!((s.job.as_ref().unwrap().progress_pct - 50.0).abs() < 1.0);
        d.command(&Command::Pause).unwrap();
        assert_eq!(d.status().unwrap().state, JobState::Paused);
        d.command(&Command::Cancel).unwrap();
        assert_eq!(d.status().unwrap().state, JobState::Idle);
        // a wrong password is refused
        let mut wrong = DuetDriver::new(sim, Secret::new("nope"), L, false);
        assert!(wrong.status().is_err());
    }

    /// A Duet with a print under way, and the simulated board it talks to.
    fn printing_duet() -> (crate::sim::Shared, DuetDriver<SimDuet>) {
        let core = SimCore::shared();
        core.borrow_mut().store("a.gcode", b"G28\n".to_vec());
        let mut d = DuetDriver::new(SimDuet::new(core.clone()), Secret::default(), L, false);
        d.command(&Command::Start {
            file: "a.gcode".to_string(),
        })
        .unwrap();
        (core, d)
    }

    #[test]
    fn a_cancel_of_a_running_print_ends_stopped_or_says_that_it_did_not() {
        let (core, mut d) = printing_duet();
        let done = d.command(&Command::Cancel);
        let state = core.borrow().state;
        assert!(
            done.is_err() || state == crate::sim::SimState::Cancelled,
            "Ok with the print alive: {state:?}"
        );
        assert_eq!(done, Ok(()));
        assert_eq!(state, crate::sim::SimState::Cancelled);
    }

    #[test]
    fn what_the_firmware_refuses_is_an_error_and_not_an_ok() {
        let (_core, mut d) = printing_duet();
        // the board is already printing, and a file it does not have
        for file in ["a.gcode", "missing.gcode"] {
            let done = d.command(&Command::Start {
                file: file.to_string(),
            });
            assert!(done.is_err(), "{file}: {done:?}");
        }
        d.command(&Command::Pause).unwrap();
        assert!(d.command(&Command::Pause).is_err());
    }
}
