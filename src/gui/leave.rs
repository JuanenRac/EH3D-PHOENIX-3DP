// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/leave.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Closing the window while the printer of the direct link is heating. Not wired yet.
#![allow(dead_code, unused_imports)]

use super::*;
use crate::bambu_direct::DirectLink;
use eframe::egui::ViewportCommand;
use p3dp_core::Secret;
use p3dp_link::bambu_orders::Order;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Leave {
    Asking,
    Unsure,
}

impl App {
    pub(super) fn leave_stop(&mut self) {}

    pub(super) fn leave_stay(&mut self) {}

    pub(super) fn leave_anyway(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::super::Shell;
    use super::*;
    use crate::bambu_direct::Connectors;
    use crate::config::AppConfig;
    use p3dp_link::pin::Fingerprint;
    use p3dp_link::tls::sim::{Failure, Machine, SimPrinter};
    use p3dp_link::tls::TlsConnector;
    use std::sync::Arc;

    const CERT: &[u8] = b"the certificate of the simulated printer";
    const SERIAL: &str = "01P00A123456789";
    const CODE: &str = "Ab7Zk39Q";

    fn app() -> App {
        let state = AppState::new(AppConfig::default(), Lang::En).unwrap();
        App::new(state, &WindowArgs::default(), None)
    }

    /// A window with the direct link open to a printer made in memory; with `refused` it never answers.
    fn linked(machine: Machine, refused: bool) -> App {
        let mut a = app();
        let print = Fingerprint::of_der(CERT).to_hex();
        a.state.config = AppConfig::from_text(&format!(
            "bambu_direct = on\nbambu_host = 192.0.2.14\nbambu_serial = {SERIAL}\nbambu_fingerprint = {print}\nbambu_allow_heat = on\n"
        ))
        .unwrap();
        let config = a.state.config.bambu.clone();
        let target = config.target(Some(Secret::new(CODE))).unwrap();
        let connectors: Connectors = Arc::new(move || {
            let mut printer = SimPrinter::new(CERT, SERIAL, CODE);
            printer.set_machine(machine.clone());
            if refused {
                printer.fail(Some(Failure::Refused));
            }
            Box::new(printer) as Box<dyn TlsConnector>
        });
        a.direct.link = Some(DirectLink::start(target, &config, connectors));
        a
    }

    /// One frame of the whole window, with the close box pressed or not; what the window asked of the system.
    fn frame(s: &mut Shell, ctx: &egui::Context, close_box: bool) -> Vec<ViewportCommand> {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(1400.0, 800.0),
            )),
            ..Default::default()
        };
        if close_box {
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .events
                .push(egui::ViewportEvent::Close);
        }
        let out = ctx.run_ui(input, |ui| s.draw(ui));
        let commands = out
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.commands.clone())
            .unwrap_or_default();
        out.drop_without_applying_deltas();
        commands
    }

    /// Frames until the window asks to be closed; false when it never does.
    fn closes(s: &mut Shell, ctx: &egui::Context) -> bool {
        (0..1000).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            frame(s, ctx, false).contains(&ViewportCommand::Close)
        })
    }

    /// The window of an `App` once the printer has said what it is doing.
    fn open(a: App) -> (Shell, egui::Context) {
        let mut s = Shell::new(a, false);
        let ctx = egui::Context::default();
        let heard = (0..1000).any(|_| {
            frame(&mut s, &ctx, false);
            std::thread::sleep(Duration::from_millis(5));
            s.app
                .borrow()
                .link_snapshot()
                .is_some_and(|l| l.state.state.is_some())
        });
        assert!(heard, "the simulated printer was not heard");
        (s, ctx)
    }

    /// The window after a person heated the nozzle and the bed over the direct link.
    fn heated() -> (Shell, egui::Context) {
        let (mut s, ctx) = open(linked(Machine::idle(), false));
        s.app.borrow_mut().link_send(Order::Nozzle(200));
        s.app.borrow_mut().link_send(Order::Bed(60));
        frame(&mut s, &ctx, false);
        (s, ctx)
    }

    #[test]
    fn the_close_box_asks_while_the_heaters_are_on_and_the_window_stays_open() {
        // heated from this window: asked before the printer reports it
        let (mut s, ctx) = heated();
        let asked = frame(&mut s, &ctx, true);
        assert!(asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
        assert_eq!(s.app.borrow().leave, Some(Leave::Asking));
        assert!(frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
        for lang in [
            Lang::En,
            Lang::Es,
            Lang::It,
            Lang::De,
            Lang::Fr,
            Lang::Pt,
            Lang::Zh,
            Lang::Ja,
        ] {
            s.app.borrow_mut().state.lang = lang;
            frame(&mut s, &ctx, false);
        }
        // heated elsewhere: what the printer reports is enough
        let mut warm = Machine::idle();
        warm.bed_target = 60.0;
        let (mut s, ctx) = open(linked(warm, false));
        assert!(frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
    }

    #[test]
    fn stop_and_leave_turns_the_heaters_off_and_then_closes() {
        let (mut s, ctx) = heated();
        frame(&mut s, &ctx, true);
        s.app.borrow_mut().leave_stop();
        assert!(closes(&mut s, &ctx));
        let state = s.app.borrow().link_snapshot().unwrap().state;
        assert_eq!(state.nozzle.target, Some(0.0));
        assert_eq!(state.bed.target, Some(0.0));
    }

    #[test]
    fn cold_heaters_or_a_print_the_printer_carries_close_without_a_question() {
        let ctx = egui::Context::default();
        let mut s = Shell::new(app(), false);
        assert!(!frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));

        let (mut s, ctx) = open(linked(Machine::idle(), false));
        assert!(!frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));

        let mut printing = Machine::idle();
        printing.gcode_state = "RUNNING".to_string();
        printing.nozzle_target = 220.0;
        printing.bed_target = 60.0;
        let (mut s, ctx) = open(linked(printing, false));
        let asked = frame(&mut s, &ctx, true);
        assert!(!asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
        assert_eq!(s.app.borrow().leave, None);
    }

    #[test]
    fn keep_working_closes_the_question_and_turns_nothing_off() {
        let (mut s, ctx) = heated();
        frame(&mut s, &ctx, true);
        assert_eq!(s.app.borrow().leave, Some(Leave::Asking));
        s.app.borrow_mut().leave_stay();
        let after = frame(&mut s, &ctx, false);
        assert!(!after.contains(&ViewportCommand::Close), "{after:?}");
        assert_eq!(s.app.borrow().leave, None);
        assert_eq!(s.app.borrow().direct.heat_pending, [true, true]);
    }

    #[test]
    fn a_stop_the_printer_does_not_confirm_keeps_the_window_open_until_the_person_decides() {
        // heated, and then the line to the printer is lost
        let mut a = linked(Machine::idle(), true);
        a.direct.heat_pending = [true, false];
        a.state.config.leave_wait_s = 0.0;
        let mut s = Shell::new(a, false);
        let ctx = egui::Context::default();
        assert!(frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
        s.app.borrow_mut().leave_stop();
        let after = frame(&mut s, &ctx, false);
        assert!(!after.contains(&ViewportCommand::Close), "{after:?}");
        assert_eq!(s.app.borrow().leave, Some(Leave::Unsure));
        s.app.borrow_mut().leave_anyway();
        assert!(frame(&mut s, &ctx, false).contains(&ViewportCommand::Close));
    }
}
