// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/prusalink.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The PrusaLink driver: the REST interface of version 1, written from its public documentation. It works over any `HttpTransport`. PrusaLink does not set temperatures,
//! does not run G-code and has no emergency stop over the network, so those commands are refused with `Capability`, never done by guess. Not tried against a real printer.

use crate::driver::{guard, PrinterDriver};
use crate::error::LinkError;
use crate::moonraker::check_status;
use crate::state_map;
use crate::transport::{
    percent_encode, safe_file_name, HttpRequest, HttpResponse, HttpTransport, Method,
};
use crate::types::{Caps, Command, Family, JobInfo, PrinterState, Temperature};
use p3dp_core::json::{self, Value};
use p3dp_core::machine::Zone;
use p3dp_core::{Secret, TempLimits};

/// What the driver can do over PrusaLink.
pub const CAPS: u32 =
    Caps::PAUSE | Caps::RESUME | Caps::CANCEL | Caps::UPLOAD | Caps::FILE_LIST | Caps::START;

/// The storage that files go to when the settings do not say another one.
pub const DEFAULT_STORAGE: &str = "local";

/// The PrusaLink driver.
pub struct PrusaLinkDriver<T: HttpTransport> {
    transport: T,
    key: Secret,
    limits: TempLimits,
    allow_raw_gcode: bool,
    storage: String,
    overwrite: bool,
}

impl<T: HttpTransport> PrusaLinkDriver<T> {
    /// A driver. The storage is `local` and a file that is already there is not overwritten (the printer answers 409 and that is an error).
    pub fn new(
        transport: T,
        key: Secret,
        limits: TempLimits,
        allow_raw_gcode: bool,
    ) -> PrusaLinkDriver<T> {
        PrusaLinkDriver {
            transport,
            key,
            limits,
            allow_raw_gcode,
            storage: DEFAULT_STORAGE.to_string(),
            overwrite: false,
        }
    }

    /// The storage of the printer that files go to (`local`, `usb`, ...): letters, digits, `-` and `_`, at most 32.
    pub fn with_storage(mut self, storage: &str) -> Result<PrusaLinkDriver<T>, LinkError> {
        let ok = !storage.is_empty()
            && storage.len() <= 32
            && storage
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !ok {
            return Err(LinkError::Invalid(format!(
                "the storage {storage:?} is not allowed: letters, digits, - and _ up to 32"
            )));
        }
        self.storage = storage.to_string();
        Ok(self)
    }

    /// Whether an upload may replace a file of the same name (off by default).
    pub fn with_overwrite(mut self, overwrite: bool) -> PrusaLinkDriver<T> {
        self.overwrite = overwrite;
        self
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    fn send(
        &mut self,
        method: Method,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> Result<HttpResponse, LinkError> {
        let mut req = HttpRequest::new(method, path).body(body);
        if !self.key.is_empty() {
            req = req.header("X-Api-Key", self.key.expose());
        }
        for (k, v) in headers {
            req = req.header(k, v);
        }
        self.transport.send(&req)
    }

    fn call(&mut self, method: Method, path: &str) -> Result<HttpResponse, LinkError> {
        let r = self.send(method, path, &[], Vec::new())?;
        check_status(r)
    }

    fn file_path(&self, name: &str) -> String {
        format!("/api/v1/files/{}/{}", self.storage, percent_encode(name))
    }

    /// The id of the job that is under way.
    fn job_id(&mut self) -> Result<String, LinkError> {
        let r = self.call(Method::Get, "/api/v1/job")?;
        if r.status == 204 || r.body.is_empty() {
            return Err(LinkError::Invalid("the printer has no job".to_string()));
        }
        let v = json::parse(&r.text()).map_err(|e| LinkError::BadReply(e.to_string()))?;
        let id = v
            .get("id")
            .and_then(Value::as_f64)
            .filter(|n| (0.0..1e12).contains(n) && n.fract() == 0.0)
            .ok_or_else(|| LinkError::BadReply("the job has no id".to_string()))?;
        Ok((id as u64).to_string())
    }
}

fn number(v: &Value, path: &[&str]) -> Option<f64> {
    v.path(path).and_then(Value::as_f64)
}

fn seconds(v: &Value, path: &[&str]) -> Option<u64> {
    number(v, path)
        .filter(|n| n.is_finite() && *n >= 0.0)
        .map(|n| n as u64)
}

impl<T: HttpTransport> PrinterDriver for PrusaLinkDriver<T> {
    fn family(&self) -> Family {
        Family::PrusaLink
    }

    fn capabilities(&self) -> Caps {
        Caps(CAPS)
    }

    fn status(&mut self) -> Result<PrinterState, LinkError> {
        let r = match self.send(Method::Get, "/api/v1/status", &[], Vec::new()) {
            Ok(r) => r,
            Err(LinkError::NoConnection | LinkError::Timeout) => {
                return Ok(PrinterState::offline(Family::PrusaLink))
            }
            Err(e) => return Err(e),
        };
        let r = check_status(r)?;
        let v = json::parse(&r.text()).map_err(|e| LinkError::BadReply(e.to_string()))?;
        let printer = v
            .get("printer")
            .ok_or_else(|| LinkError::BadReply("no printer".to_string()))?;
        let raw = printer
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut temperatures = Vec::new();
        if let Some(actual) = number(printer, &["temp_nozzle"]) {
            temperatures.push(Temperature {
                zone: Zone::Nozzle,
                actual,
                target: number(printer, &["target_nozzle"]).unwrap_or(0.0),
            });
        }
        if let Some(actual) = number(printer, &["temp_bed"]) {
            temperatures.push(Temperature {
                zone: Zone::Bed,
                actual,
                target: number(printer, &["target_bed"]).unwrap_or(0.0),
            });
        }
        let state = state_map::prusalink(&raw);
        let job = if state.is_active() {
            // the name of the file is in the job, not in the status
            let name = match self.call(Method::Get, "/api/v1/job") {
                Ok(j) if j.status != 204 && !j.body.is_empty() => json::parse(&j.text())
                    .ok()
                    .and_then(|jv| {
                        jv.path(&["file", "display_name"])
                            .or_else(|| jv.path(&["file", "name"]))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_default(),
                _ => String::new(),
            };
            Some(JobInfo {
                file: name,
                progress_pct: number(&v, &["job", "progress"])
                    .filter(|n| n.is_finite())
                    .unwrap_or(0.0)
                    .clamp(0.0, 100.0),
                elapsed_s: seconds(&v, &["job", "time_printing"]),
                remaining_s: seconds(&v, &["job", "time_remaining"]),
            })
        } else {
            None
        };
        Ok(PrinterState {
            family: Family::PrusaLink,
            state,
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
                let path = self.file_path(file);
                self.call(Method::Post, &path).map(|_| ())
            }
            Command::Pause => {
                let id = self.job_id()?;
                self.call(Method::Put, &format!("/api/v1/job/{id}/pause"))
                    .map(|_| ())
            }
            Command::Resume => {
                let id = self.job_id()?;
                self.call(Method::Put, &format!("/api/v1/job/{id}/resume"))
                    .map(|_| ())
            }
            Command::Cancel => {
                let id = self.job_id()?;
                self.call(Method::Delete, &format!("/api/v1/job/{id}"))
                    .map(|_| ())
            }
            _ => Err(LinkError::Capability("do this over PrusaLink")),
        }
    }

    fn upload(&mut self, name: &str, data: &[u8], start: bool) -> Result<(), LinkError> {
        safe_file_name(name)?;
        let path = self.file_path(name);
        let after = if start { "?1" } else { "?0" };
        let over = if self.overwrite { "?1" } else { "?0" };
        let r = self.send(
            Method::Put,
            &path,
            &[
                ("Content-Type", "application/octet-stream"),
                ("Print-After-Upload", after),
                ("Overwrite", over),
            ],
            data.to_vec(),
        )?;
        check_status(r).map(|_| ())
    }

    fn list_files(&mut self) -> Result<Vec<String>, LinkError> {
        let path = format!("/api/v1/files/{}/", self.storage);
        let r = self.call(Method::Get, &path)?;
        let v = json::parse(&r.text()).map_err(|e| LinkError::BadReply(e.to_string()))?;
        let children = v
            .get("children")
            .and_then(Value::as_array)
            .ok_or_else(|| LinkError::BadReply("no children list".to_string()))?;
        Ok(children
            .iter()
            .filter(|c| c.get("type").and_then(Value::as_str) != Some("FOLDER"))
            .filter_map(|c| c.get("name").and_then(Value::as_str).map(str::to_string))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::JobState;
    use std::collections::VecDeque;

    /// A transport that gives the prepared answers one after the other and remembers what it was asked.
    struct Script {
        replies: VecDeque<Result<HttpResponse, LinkError>>,
        seen: Vec<HttpRequest>,
    }

    impl Script {
        fn new(replies: Vec<Result<HttpResponse, LinkError>>) -> Script {
            Script {
                replies: replies.into(),
                seen: Vec::new(),
            }
        }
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

    fn driver(replies: Vec<Result<HttpResponse, LinkError>>) -> PrusaLinkDriver<Script> {
        PrusaLinkDriver::new(Script::new(replies), Secret::new("k3y"), L, false)
    }

    fn ok(status: u16, body: &str) -> Result<HttpResponse, LinkError> {
        Ok(HttpResponse::json(status, body))
    }

    #[test]
    fn the_state_is_read_with_temperatures_and_job() {
        let mut d = driver(vec![
            ok(
                200,
                r#"{"printer":{"state":"PRINTING","temp_nozzle":215.0,"target_nozzle":215.0,"temp_bed":60.5,"target_bed":60.0},
                    "job":{"id":7,"progress":42.5,"time_remaining":600,"time_printing":300}}"#,
            ),
            ok(
                200,
                r#"{"id":7,"state":"PRINTING","file":{"name":"B.GCO","display_name":"benchy.gcode"}}"#,
            ),
        ]);
        let s = d.status().unwrap();
        assert_eq!(s.state, JobState::Printing);
        assert_eq!(s.family, Family::PrusaLink);
        assert_eq!(s.raw_state, "PRINTING");
        assert_eq!(s.temp(Zone::Nozzle).unwrap().target, 215.0);
        assert_eq!(s.temp(Zone::Bed).unwrap().actual, 60.5);
        let job = s.job.unwrap();
        assert_eq!(job.file, "benchy.gcode");
        assert_eq!(job.progress_pct, 42.5);
        assert_eq!(job.elapsed_s, Some(300));
        assert_eq!(job.remaining_s, Some(600));
        let seen = &d.transport().seen;
        assert_eq!(seen[0].path, "/api/v1/status");
        assert_eq!(seen[0].header_value("x-api-key"), Some("k3y"));
    }

    #[test]
    fn an_idle_printer_has_no_job_and_asks_nothing_more() {
        let mut d = driver(vec![ok(
            200,
            r#"{"printer":{"state":"IDLE","temp_nozzle":24.0,"temp_bed":23.0}}"#,
        )]);
        let s = d.status().unwrap();
        assert_eq!(s.state, JobState::Idle);
        assert!(s.job.is_none());
        assert_eq!(s.temp(Zone::Bed).unwrap().target, 0.0);
        assert_eq!(d.transport().seen.len(), 1);
    }

    #[test]
    fn a_printer_that_cannot_be_reached_is_offline_and_a_bad_key_is_an_error() {
        let mut d = driver(vec![Err(LinkError::Timeout)]);
        assert_eq!(d.status().unwrap().state, JobState::Offline);
        let mut d = driver(vec![ok(401, "")]);
        assert_eq!(d.status(), Err(LinkError::Auth));
        let mut d = driver(vec![ok(200, "not json")]);
        assert!(matches!(d.status(), Err(LinkError::BadReply(_))));
        let mut d = driver(vec![ok(200, "{}")]);
        assert!(matches!(d.status(), Err(LinkError::BadReply(_))));
    }

    #[test]
    fn pause_resume_and_cancel_use_the_id_of_the_job() {
        let job = r#"{"id":12,"state":"PRINTING"}"#;
        let mut d = driver(vec![ok(200, job), ok(204, "")]);
        d.command(&Command::Pause).unwrap();
        let mut d2 = driver(vec![ok(200, job), ok(204, "")]);
        d2.command(&Command::Resume).unwrap();
        let mut d3 = driver(vec![ok(200, job), ok(204, "")]);
        d3.command(&Command::Cancel).unwrap();
        let last = |d: &PrusaLinkDriver<Script>| {
            let r = d.transport().seen.last().unwrap();
            (r.method, r.path.clone())
        };
        assert_eq!(last(&d), (Method::Put, "/api/v1/job/12/pause".to_string()));
        assert_eq!(
            last(&d2),
            (Method::Put, "/api/v1/job/12/resume".to_string())
        );
        assert_eq!(last(&d3), (Method::Delete, "/api/v1/job/12".to_string()));
    }

    #[test]
    fn without_a_job_nothing_is_paused() {
        let mut d = driver(vec![ok(204, "")]);
        assert!(matches!(
            d.command(&Command::Pause),
            Err(LinkError::Invalid(_))
        ));
        assert_eq!(d.transport().seen.len(), 1, "only the job was asked");
        let mut d = driver(vec![ok(200, r#"{"id":-3}"#)]);
        assert!(matches!(
            d.command(&Command::Cancel),
            Err(LinkError::BadReply(_))
        ));
        let mut d = driver(vec![ok(200, r#"{"id":1.5}"#)]);
        assert!(d.command(&Command::Cancel).is_err());
    }

    #[test]
    fn what_prusalink_cannot_do_is_refused_before_anything_is_sent() {
        let mut d = driver(vec![]);
        for c in [
            Command::EmergencyStop,
            Command::SetFan { percent: 50.0 },
            Command::SetTemp {
                zone: Zone::Nozzle,
                target_c: 200.0,
            },
            Command::Gcode {
                line: "G28".to_string(),
            },
        ] {
            assert!(
                matches!(d.command(&c), Err(LinkError::Capability(_))),
                "{c:?}"
            );
        }
        assert!(d.transport().seen.is_empty());
    }

    #[test]
    fn a_file_is_started_by_its_name_and_the_name_is_checked() {
        let mut d = driver(vec![ok(204, "")]);
        d.command(&Command::Start {
            file: "my part.gcode".to_string(),
        })
        .unwrap();
        let r = &d.transport().seen[0];
        assert_eq!(r.method, Method::Post);
        assert_eq!(r.path, "/api/v1/files/local/my%20part.gcode");
        let mut d = driver(vec![]);
        assert!(d
            .command(&Command::Start {
                file: "../x.gcode".to_string()
            })
            .is_err());
        assert!(d.transport().seen.is_empty());
    }

    #[test]
    fn an_upload_does_not_overwrite_unless_it_is_allowed() {
        let mut d = driver(vec![ok(201, "")]);
        d.upload("a.gcode", b"G28\n", true).unwrap();
        let r = &d.transport().seen[0];
        assert_eq!(r.method, Method::Put);
        assert_eq!(r.path, "/api/v1/files/local/a.gcode");
        assert_eq!(r.body, b"G28\n");
        assert_eq!(r.header_value("Print-After-Upload"), Some("?1"));
        assert_eq!(r.header_value("Overwrite"), Some("?0"));
        assert_eq!(
            r.header_value("Content-Type"),
            Some("application/octet-stream")
        );
        let mut d = driver(vec![ok(201, "")])
            .with_overwrite(true)
            .with_storage("usb")
            .unwrap();
        d.upload("b.bgcode", b"x", false).unwrap();
        let r = &d.transport().seen[0];
        assert_eq!(r.path, "/api/v1/files/usb/b.bgcode");
        assert_eq!(r.header_value("Print-After-Upload"), Some("?0"));
        assert_eq!(r.header_value("Overwrite"), Some("?1"));
        // a file that is already there
        let mut d = driver(vec![ok(409, r#"{"error":"exists"}"#)]);
        assert!(matches!(
            d.upload("a.gcode", b"x", false),
            Err(LinkError::Http { status: 409, .. })
        ));
        assert!(driver(vec![]).upload("a.txt", b"x", false).is_err());
    }

    #[test]
    fn the_storage_is_checked() {
        for bad in ["", "a/b", "..", "a b", &"x".repeat(33)] {
            assert!(driver(vec![]).with_storage(bad).is_err(), "{bad:?}");
        }
        assert!(driver(vec![]).with_storage("sd-card_1").is_ok());
    }

    #[test]
    fn the_list_of_files_leaves_out_the_folders() {
        let mut d = driver(vec![ok(
            200,
            r#"{"type":"FOLDER","children":[{"name":"a.gcode","type":"PRINT_FILE"},{"name":"old","type":"FOLDER"},{"name":"b.bgcode","type":"PRINT_FILE"}]}"#,
        )]);
        assert_eq!(d.list_files().unwrap(), ["a.gcode", "b.bgcode"]);
        assert_eq!(d.transport().seen[0].path, "/api/v1/files/local/");
        let mut d = driver(vec![ok(200, r#"{"type":"FOLDER"}"#)]);
        assert!(matches!(d.list_files(), Err(LinkError::BadReply(_))));
    }
}
