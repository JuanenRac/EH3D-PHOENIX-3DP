// =============================================================================
// EH3D-PHOENIX-3DP - src/fleet_view.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! One view of all the printers that the server lists, with no window: for each machine whether it is reachable, stopped by a latch, free, busy or printing (and how far the job
//! has got), and one line that counts them. The window draws these rows above the list of machines of the Device tab; choosing a row is choosing that machine. Nothing here sends
//! anything to a printer: it only reads what the server said about the machines and its jobs.

use crate::i18n::{fill, Lang, Msg};
use crate::mine_words::W;
use p3dp_server_bridge::{JobInfo, PrinterInfo};

/// What a machine is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetStatus {
    /// The server cannot reach it.
    Offline,
    /// Latched by an emergency stop or a fault until an administrator releases it.
    Latched,
    /// The printer itself says it is in an error or an emergency stop, or its answer could not be used.
    Attention,
    Idle,
    /// The server says it is busy and no job of the queue is running on it.
    Busy,
    /// A job is running or paused on it, at this percent.
    Printing(u64),
}

/// A printer in the single view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetRow {
    pub id: String,
    pub name: String,
    /// `demo`, `moonraker` or `octoprint`, as the server says.
    pub connection: String,
    pub status: FleetStatus,
    /// The name of the job that is running or paused on it.
    pub job: Option<String>,
    /// Why nothing is known of it (a refused key, an answer that could not be read).
    pub note: Option<String>,
}

/// How many printers are in each situation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FleetCounts {
    pub total: usize,
    /// Printing, or busy with something the queue does not show.
    pub printing: usize,
    pub idle: usize,
    pub offline: usize,
    pub latched: usize,
}

/// The rows, in the order the server lists the machines. A job that is running or paused counts for its machine; the first one listed (the newest) is the one shown.
pub fn rows(machines: &[PrinterInfo], jobs: &[JobInfo]) -> Vec<FleetRow> {
    machines
        .iter()
        .map(|m| {
            let running = jobs
                .iter()
                .find(|j| j.machine == m.id && matches!(j.state.as_str(), "running" | "paused"));
            let status = if m.latched {
                FleetStatus::Latched
            } else if !m.online {
                FleetStatus::Offline
            } else if let Some(j) = running {
                FleetStatus::Printing(j.percent.min(100))
            } else if m.state == "busy" {
                FleetStatus::Busy
            } else {
                FleetStatus::Idle
            };
            FleetRow {
                id: m.id.clone(),
                name: m.name.clone(),
                connection: m.connection.clone(),
                status,
                job: running.map(|j| j.name.clone()),
                note: None,
            }
        })
        .collect()
}

/// How many are in each situation.
pub fn counts(rows: &[FleetRow]) -> FleetCounts {
    let mut c = FleetCounts {
        total: rows.len(),
        ..FleetCounts::default()
    };
    for r in rows {
        match r.status {
            FleetStatus::Offline => c.offline += 1,
            FleetStatus::Latched | FleetStatus::Attention => c.latched += 1,
            FleetStatus::Idle => c.idle += 1,
            FleetStatus::Busy | FleetStatus::Printing(_) => c.printing += 1,
        }
    }
    c
}

/// The word for a status, in a language.
pub fn status_text(status: FleetStatus, lang: Lang) -> String {
    match status {
        FleetStatus::Offline => Msg::FleetOffline.tr(lang).to_string(),
        FleetStatus::Latched => Msg::FleetLatched.tr(lang).to_string(),
        FleetStatus::Attention => W::Attention.tr(lang).to_string(),
        FleetStatus::Idle => Msg::FleetIdle.tr(lang).to_string(),
        FleetStatus::Busy => Msg::FleetBusy.tr(lang).to_string(),
        FleetStatus::Printing(p) => fill(Msg::FleetPrinting.tr(lang), &[&p.to_string()]),
    }
}

/// How far a print has got, from 0 to 1, for a bar; `None` when nothing is printing.
pub fn fraction(status: FleetStatus) -> Option<f32> {
    match status {
        FleetStatus::Printing(p) => Some(p.min(100) as f32 / 100.0),
        _ => None,
    }
}

/// One line for a printer: its name, what it is doing and the job.
pub fn line(row: &FleetRow, lang: Lang) -> String {
    let mut s = format!("{}: {}", row.name, status_text(row.status, lang));
    if let Some(job) = &row.job {
        s.push_str(" (");
        s.push_str(job);
        s.push(')');
    }
    if let Some(note) = &row.note {
        s.push_str(" - ");
        s.push_str(note);
    }
    s
}

/// The line that counts the printers.
pub fn summary(rows: &[FleetRow], lang: Lang) -> String {
    let c = counts(rows);
    fill(
        Msg::FleetSummary.tr(lang),
        &[
            &c.total.to_string(),
            &c.printing.to_string(),
            &c.idle.to_string(),
            &c.offline.to_string(),
            &c.latched.to_string(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(id: &str, state: &str, online: bool, latched: bool) -> PrinterInfo {
        PrinterInfo {
            id: id.to_string(),
            name: format!("Printer {id}"),
            state: state.to_string(),
            job: None,
            model: "generic".to_string(),
            connection: "demo".to_string(),
            online,
            latched,
            limits: None,
            auto_start_queue: false,
        }
    }

    fn job(id: &str, machine: &str, state: &str, percent: u64) -> JobInfo {
        JobInfo {
            id: id.to_string(),
            machine: machine.to_string(),
            name: format!("{id}.gcode"),
            state: state.to_string(),
            percent,
            message: String::new(),
            position: None,
        }
    }

    fn fleet() -> (Vec<PrinterInfo>, Vec<JobInfo>) {
        (
            vec![
                machine("a", "busy", true, false),
                machine("b", "idle", true, false),
                machine("c", "idle", false, false),
                machine("d", "busy", true, true),
                machine("e", "busy", true, false),
            ],
            vec![
                job("j1", "a", "running", 42),
                job("j0", "a", "done", 100),
                job("j2", "b", "queued", 0),
                job("j3", "c", "running", 10),
            ],
        )
    }

    #[test]
    fn every_machine_gets_one_row_with_what_it_is_doing() {
        let (m, j) = fleet();
        let r = rows(&m, &j);
        let status: Vec<FleetStatus> = r.iter().map(|x| x.status).collect();
        assert_eq!(
            status,
            [
                FleetStatus::Printing(42),
                // a job that only waits does not make a printer busy
                FleetStatus::Idle,
                // not reachable: the job the queue shows is not believed
                FleetStatus::Offline,
                FleetStatus::Latched,
                FleetStatus::Busy,
            ]
        );
        assert_eq!(r[0].job.as_deref(), Some("j1.gcode"));
        assert_eq!(r[1].job, None);
        assert_eq!(
            r.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c", "d", "e"]
        );
    }

    #[test]
    fn the_counts_add_up_and_busy_counts_as_printing() {
        let (m, j) = fleet();
        let c = counts(&rows(&m, &j));
        assert_eq!(
            c,
            FleetCounts {
                total: 5,
                printing: 2,
                idle: 1,
                offline: 1,
                latched: 1
            }
        );
        assert_eq!(c.printing + c.idle + c.offline + c.latched, c.total);
        assert_eq!(counts(&[]), FleetCounts::default());
    }

    #[test]
    fn a_paused_job_and_a_percent_past_a_hundred_are_held() {
        let m = vec![machine("a", "busy", true, false)];
        let r = rows(&m, &[job("j", "a", "paused", 250)]);
        assert_eq!(r[0].status, FleetStatus::Printing(100));
        assert_eq!(fraction(r[0].status), Some(1.0));
        assert_eq!(fraction(FleetStatus::Idle), None);
        assert_eq!(fraction(FleetStatus::Printing(50)), Some(0.5));
    }

    #[test]
    fn the_lines_and_the_summary_read_in_every_language() {
        let (m, j) = fleet();
        let r = rows(&m, &j);
        assert_eq!(line(&r[0], Lang::En), "Printer a: Printing 42% (j1.gcode)");
        assert_eq!(line(&r[1], Lang::En), "Printer b: Idle");
        assert_eq!(
            summary(&r, Lang::En),
            "5 printers: 2 printing, 1 idle, 1 offline, 1 stopped"
        );
        for l in Lang::ALL {
            let s = summary(&r, l);
            assert!(!s.contains("{}") && s.contains('5'), "{s}");
            for row in &r {
                assert!(!line(row, l).is_empty());
            }
        }
        assert!(summary(&r, Lang::Pt).contains("a imprimir"));
        assert!(status_text(FleetStatus::Offline, Lang::Pt).contains("ligação"));
    }
}
