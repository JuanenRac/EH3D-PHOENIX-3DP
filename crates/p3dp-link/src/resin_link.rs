// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/resin_link.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The driver of a resin (mSLA) printer as an interface, with a simulator in memory. A resin printer takes files of layers and not G-code, has no nozzle and no
//! bed to heat, and its light must never be lit by this program on its own: the interface has no command that lights the screen, moves the plate or heats the vat,
//! only the file operations and the pause, resume and cancel of a job. No protocol of a maker is spoken here; a real driver would implement `ResinPrinter`.
//! Nothing has been tried on a printer.

use crate::error::LinkError;
use crate::types::JobState;
use std::collections::BTreeMap;

/// The file types a resin printer takes (the same list the readers of the program know).
pub const RESIN_EXTENSIONS: [&str; 6] = [".ctb", ".cbddlp", ".goo", ".sl1", ".photon", ".pwmx"];

/// The state of a resin printer.
#[derive(Debug, Clone, PartialEq)]
pub struct ResinState {
    pub state: JobState,
    pub file: Option<String>,
    pub layer: u32,
    pub layers_total: u32,
    pub elapsed_s: u64,
    pub vat_temp_c: Option<f64>,
    pub alerts: Vec<String>,
}

impl ResinState {
    /// 0 to 100.
    pub fn progress_pct(&self) -> f64 {
        if self.layers_total == 0 {
            0.0
        } else {
            100.0 * f64::from(self.layer) / f64::from(self.layers_total)
        }
    }
}

/// What the program asks of a resin printer. There is no command to light the screen, to move the plate or to heat: those are done at the printer.
pub trait ResinPrinter {
    fn status(&mut self) -> Result<ResinState, LinkError>;
    /// Sends a file of layers; it does not start it.
    fn upload(&mut self, name: &str, data: &[u8]) -> Result<(), LinkError>;
    fn list_files(&mut self) -> Result<Vec<String>, LinkError>;
    /// Starts a file that is on the printer (refused while a job is under way, or when the printer has the starts switched off).
    fn start(&mut self, file: &str) -> Result<(), LinkError>;
    fn pause(&mut self) -> Result<(), LinkError>;
    fn resume(&mut self) -> Result<(), LinkError>;
    fn cancel(&mut self) -> Result<(), LinkError>;
}

/// A file name for a resin printer: plain (no folders, no `..`, no control characters), 1 to 128 bytes and one of `RESIN_EXTENSIONS`.
pub fn safe_resin_name(name: &str) -> Result<&str, LinkError> {
    let bad =
        |why: &str| LinkError::Invalid(format!("the file name {name:?} is not allowed: {why}"));
    if name.is_empty() || name.len() > 128 {
        return Err(bad("it must be 1 to 128 bytes"));
    }
    if name.contains(['/', '\\']) || name.contains("..") {
        return Err(bad("no folders and no .."));
    }
    if name.chars().any(char::is_control) || name.starts_with(' ') || name.ends_with(' ') {
        return Err(bad("no control characters and no spaces at the ends"));
    }
    let lower = name.to_ascii_lowercase();
    if !RESIN_EXTENSIONS.iter().any(|e| lower.ends_with(e)) {
        return Err(bad("it must be a file of layers of a resin printer"));
    }
    Ok(name)
}

/// A resin printer in memory. Starting a job is off until `allow_start` is set; a job advances only when the test calls `tick`.
#[derive(Debug, Clone)]
pub struct SimResinPrinter {
    files: BTreeMap<String, Vec<u8>>,
    state: JobState,
    file: Option<String>,
    layer: u32,
    layers_total: u32,
    elapsed_s: u64,
    pub allow_start: bool,
    pub layers_per_file: u32,
    pub seconds_per_layer: u64,
    pub max_upload_bytes: usize,
}

impl Default for SimResinPrinter {
    fn default() -> Self {
        SimResinPrinter {
            files: BTreeMap::new(),
            state: JobState::Idle,
            file: None,
            layer: 0,
            layers_total: 0,
            elapsed_s: 0,
            allow_start: false,
            layers_per_file: 100,
            seconds_per_layer: 10,
            max_upload_bytes: 64 * 1024 * 1024,
        }
    }
}

impl SimResinPrinter {
    /// A printer that is on and idle.
    pub fn new() -> SimResinPrinter {
        SimResinPrinter::default()
    }

    /// Advances a job by up to `layers` layers (nothing while it is not printing).
    pub fn tick(&mut self, layers: u32) {
        if self.state != JobState::Printing {
            return;
        }
        let step = layers.min(self.layers_total - self.layer);
        self.layer += step;
        self.elapsed_s += u64::from(step) * self.seconds_per_layer;
        if self.layer >= self.layers_total {
            self.state = JobState::Finished;
        }
    }

    fn no_job(&self) -> bool {
        !self.state.is_active()
    }
}

impl ResinPrinter for SimResinPrinter {
    fn status(&mut self) -> Result<ResinState, LinkError> {
        Ok(ResinState {
            state: self.state,
            file: self.file.clone(),
            layer: self.layer,
            layers_total: self.layers_total,
            elapsed_s: self.elapsed_s,
            vat_temp_c: None,
            alerts: Vec::new(),
        })
    }

    fn upload(&mut self, name: &str, data: &[u8]) -> Result<(), LinkError> {
        safe_resin_name(name)?;
        if data.is_empty() {
            return Err(LinkError::Invalid("the file is empty".to_string()));
        }
        if data.len() > self.max_upload_bytes {
            return Err(LinkError::Invalid(format!(
                "the file is over the limit of {} bytes",
                self.max_upload_bytes
            )));
        }
        if self.state.is_active() && self.file.as_deref() == Some(name) {
            return Err(LinkError::Invalid(
                "the file of the job under way cannot be replaced".to_string(),
            ));
        }
        self.files.insert(name.to_string(), data.to_vec());
        Ok(())
    }

    fn list_files(&mut self) -> Result<Vec<String>, LinkError> {
        Ok(self.files.keys().cloned().collect())
    }

    fn start(&mut self, file: &str) -> Result<(), LinkError> {
        safe_resin_name(file)?;
        if !self.allow_start {
            return Err(LinkError::Disabled("starting a job on a resin printer"));
        }
        if !self.no_job() {
            return Err(LinkError::Invalid("a job is already under way".to_string()));
        }
        if !self.files.contains_key(file) {
            return Err(LinkError::Http {
                status: 404,
                detail: "no such file".to_string(),
            });
        }
        self.file = Some(file.to_string());
        self.layer = 0;
        self.layers_total = self.layers_per_file;
        self.elapsed_s = 0;
        self.state = JobState::Printing;
        Ok(())
    }

    fn pause(&mut self) -> Result<(), LinkError> {
        if self.state != JobState::Printing {
            return Err(LinkError::Invalid("nothing is printing".to_string()));
        }
        self.state = JobState::Paused;
        Ok(())
    }

    fn resume(&mut self) -> Result<(), LinkError> {
        if self.state != JobState::Paused {
            return Err(LinkError::Invalid("nothing is paused".to_string()));
        }
        self.state = JobState::Printing;
        Ok(())
    }

    fn cancel(&mut self) -> Result<(), LinkError> {
        if self.no_job() {
            return Err(LinkError::Invalid("no job is under way".to_string()));
        }
        self.state = JobState::Cancelled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> SimResinPrinter {
        let mut p = SimResinPrinter::new();
        p.allow_start = true;
        p.layers_per_file = 10;
        p.upload("part.ctb", b"layers").unwrap();
        p
    }

    #[test]
    fn names_must_be_plain_files_of_layers() {
        for ok in ["a.ctb", "B.GOO", "x.sl1", "y.cbddlp", "z.photon", "w.pwmx"] {
            assert!(safe_resin_name(ok).is_ok(), "{ok}");
        }
        for bad in [
            "", "a.gcode", "../a.ctb", "d/a.ctb", "d\\a.ctb", " a.ctb", "a.ctb ", "a\n.ctb",
            "a..ctb",
        ] {
            assert!(safe_resin_name(bad).is_err(), "{bad:?}");
        }
        assert!(safe_resin_name(&format!("{}.ctb", "a".repeat(130))).is_err());
    }

    #[test]
    fn a_new_printer_is_idle_and_empty() {
        let mut p = SimResinPrinter::new();
        let s = p.status().unwrap();
        assert_eq!(s.state, JobState::Idle);
        assert_eq!(s.progress_pct(), 0.0);
        assert!(p.list_files().unwrap().is_empty());
    }

    #[test]
    fn starting_is_off_until_allowed() {
        let mut p = SimResinPrinter::new();
        p.upload("part.ctb", b"x").unwrap();
        assert_eq!(
            p.start("part.ctb"),
            Err(LinkError::Disabled("starting a job on a resin printer"))
        );
        assert_eq!(p.status().unwrap().state, JobState::Idle);
    }

    #[test]
    fn a_job_runs_pauses_and_finishes() {
        let mut p = ready();
        p.start("part.ctb").unwrap();
        p.tick(4);
        let s = p.status().unwrap();
        assert_eq!((s.layer, s.elapsed_s), (4, 40));
        assert!((s.progress_pct() - 40.0).abs() < 1e-9);
        p.pause().unwrap();
        p.tick(5);
        assert_eq!(p.status().unwrap().layer, 4);
        p.resume().unwrap();
        p.tick(100);
        let s = p.status().unwrap();
        assert_eq!(s.state, JobState::Finished);
        assert_eq!(s.layer, 10);
        assert!((s.progress_pct() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn a_job_can_be_cancelled_and_a_second_start_is_refused() {
        let mut p = ready();
        p.start("part.ctb").unwrap();
        assert!(matches!(p.start("part.ctb"), Err(LinkError::Invalid(_))));
        p.cancel().unwrap();
        assert_eq!(p.status().unwrap().state, JobState::Cancelled);
        assert!(p.cancel().is_err());
        assert!(p.pause().is_err() && p.resume().is_err());
        p.start("part.ctb").unwrap();
        assert_eq!(p.status().unwrap().layer, 0);
    }

    #[test]
    fn files_are_checked_on_upload_and_start() {
        let mut p = ready();
        assert!(p.upload("a.gcode", b"x").is_err());
        assert!(p.upload("a.ctb", b"").is_err());
        p.max_upload_bytes = 4;
        assert!(p.upload("big.ctb", b"12345").is_err());
        assert!(matches!(
            p.start("missing.ctb"),
            Err(LinkError::Http { status: 404, .. })
        ));
        assert!(p.start("../part.ctb").is_err());
        assert_eq!(p.list_files().unwrap(), vec!["part.ctb".to_string()]);
    }

    #[test]
    fn the_file_of_a_running_job_cannot_be_replaced() {
        let mut p = ready();
        p.start("part.ctb").unwrap();
        assert!(p.upload("part.ctb", b"other").is_err());
        assert!(p.upload("second.ctb", b"other").is_ok());
    }

    #[test]
    fn a_tick_with_no_job_does_nothing() {
        let mut p = ready();
        p.tick(5);
        let s = p.status().unwrap();
        assert_eq!((s.layer, s.state), (0, JobState::Idle));
    }
}
