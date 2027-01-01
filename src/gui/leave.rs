// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/leave.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Closing the window while the printer of the direct link is heating or printing. The close box of the window and Quit are held while the nozzle or the bed is on: the person chooses
//! to stop and leave (both heaters are turned off) or to keep working. After "stop and leave" the window closes only once the printer reports both targets at zero; when it does not
//! say so in time the person decides. A print that the printer carries does not depend on this window: it is only told that it goes on, nothing is stopped and no stop is offered.
//! A job on the EH3D server does not depend on it either: the window closes without a word and the job goes on.

use super::*;
use eframe::egui::ViewportCommand;
use p3dp_link::JobState;
use std::time::{Duration, Instant};

/// How often the printer is looked at while the stop is waited for.
const ASK_EVERY: Duration = Duration::from_millis(100);

/// Where the question about closing is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Leave {
    /// Stop and leave, or keep working.
    Asking,
    /// The printer carries a print: it is told that it goes on; close, or keep working.
    Printing,
    /// The heaters are being turned off; `sent` once the orders went to the link.
    Stopping { since: Instant, sent: bool },
    /// The printer did not confirm in time that its heaters are off.
    Unsure,
    /// The window is about to close.
    Closing,
}

/// What would throw the work that is not saved away.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Discard {
    New,
    Open(std::path::PathBuf),
    Close,
}

/// Whether the printer says it has a print under way, which it carries with or without this window.
fn carried(state: Option<JobState>) -> bool {
    matches!(
        state,
        Some(
            JobState::Preparing
                | JobState::Printing
                | JobState::Pausing
                | JobState::Paused
                | JobState::Finishing
        )
    )
}

impl App {
    /// Whether the bed holds work that would be lost.
    pub(super) fn unsaved_work(&self) -> bool {
        // the window of a picture keeps nothing
        if self.shot.is_some() {
            return false;
        }
        // with no project of the suite, a bed saved as it is now is not lost
        if self.suite.loaded.is_none() && self.saved_revision == Some(self.studio.revision()) {
            return false;
        }
        self.suite_unsaved()
    }

    /// `true` when `what` may be done at once; with work that is not saved the person is asked first and it waits.
    pub(super) fn may_discard(&mut self, what: Discard) -> bool {
        if self.unsaved_work() {
            self.discard = Some(what);
            return false;
        }
        true
    }

    /// Opens a project of the suite in place of the bed, after the question when there is work to lose.
    pub(super) fn open_project(&mut self, path: &std::path::Path) {
        if self.may_discard(Discard::Open(path.to_path_buf())) {
            self.suite_open(path);
        }
    }

    /// The person said that the work is not to be kept: what was waiting is done.
    pub(super) fn discard_work(&mut self, ctx: &egui::Context) {
        match self.discard.take() {
            Some(Discard::New) => self.new_bed(),
            Some(Discard::Open(path)) => {
                self.suite_open(&path);
            }
            Some(Discard::Close) => {
                self.leaving = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
                ctx.request_repaint();
            }
            None => {}
        }
    }

    /// The person asked to save first. What was waiting goes on when the project was saved at once; when a name or a yes is needed it is asked, and the order is given again.
    pub(super) fn save_then_discard(&mut self, ctx: &egui::Context) {
        match self.suite_save() {
            suite::Step::Done => self.discard_work(ctx),
            suite::Step::NeedsName => {
                self.discard = None;
                self.suite_prompt(suite::Ask::SaveAs);
            }
            _ => self.discard = None,
        }
    }

    fn discard_window(&mut self, ctx: &egui::Context) {
        if self.discard.is_none() {
            return;
        }
        let lang = self.lang();
        let (mut save, mut drop_it, mut stay) = (false, false, false);
        egui::Window::new(Msg::DiscardTitle.tr(lang))
            .id(egui::Id::unique("discard"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.add(egui::Label::new(Msg::DiscardText.tr(lang)).wrap());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    save = ui.button(Msg::DiscardSave.tr(lang)).clicked();
                    drop_it = ui.button(Msg::DiscardDont.tr(lang)).clicked();
                    stay = ui.button(Msg::CancelAction.tr(lang)).clicked();
                });
            });
        if save {
            self.save_then_discard(ctx);
        } else if drop_it {
            self.discard_work(ctx);
        } else if stay {
            self.discard = None;
        }
    }

    /// Whether the printer of the direct link has a print under way.
    fn print_carried(&self) -> bool {
        self.link_snapshot().is_some_and(|l| carried(l.state.state))
    }

    /// Whether a heater of the printer of the direct link is on, or was asked on from here and not yet reported, with no print on the printer that holds it.
    fn heaters_held(&self) -> bool {
        let Some(snapshot) = self.link_snapshot() else {
            return false;
        };
        let state = &snapshot.state;
        if carried(state.state) {
            return false;
        }
        self.direct.heat_pending.contains(&true)
            || [state.nozzle, state.bed]
                .iter()
                .any(|h| h.target.is_some_and(|t| t > 0.0))
    }

    /// Takes the close box and Quit of this frame, goes on with a stop that was asked and draws the question.
    pub(super) fn leave_tick(&mut self, ctx: &egui::Context) {
        // the window of a picture closes by itself
        if self.shot.is_some() {
            return;
        }
        // a stop on its way dies with the window: the first close waits for its answer, a second one is taken as said
        if ctx.input(|i| i.viewport().close_requested())
            && self.stop_in_flight()
            && !self.close_held
        {
            self.close_held = true;
            self.leaving = false;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            return;
        }
        if self.close_held && !self.stop_in_flight() {
            self.close_held = false;
            // what has not arrived is read before anything else; otherwise the close goes on
            if !self.stop_state.is_some_and(|s| s.alarm()) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.leaving {
            match self.leave {
                None if self.print_carried() => self.leave = Some(Leave::Printing),
                None if self.heaters_held() => self.leave = Some(Leave::Asking),
                None | Some(Leave::Closing) if self.unsaved_work() => {
                    self.discard = Some(Discard::Close)
                }
                None | Some(Leave::Closing) => self.leaving = true,
                Some(_) => {}
            }
            if !self.leaving {
                // the question has to be seen, also when the window was minimised
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        self.leave_drive(ctx);
        self.leave_window(ctx);
        self.discard_window(ctx);
    }

    /// Asks the heaters off; the window closes when the printer confirms it.
    pub(super) fn leave_stop(&mut self) {
        self.direct.confirm_clear();
        self.leave = Some(Leave::Stopping {
            since: Instant::now(),
            sent: false,
        });
    }

    /// The question is put away and the window stays.
    pub(super) fn leave_stay(&mut self) {
        self.leave = None;
    }

    /// The window closes and nothing is sent: after a print was told to go on, or when the printer did not confirm that its heaters are off.
    pub(super) fn leave_anyway(&mut self) {
        self.leave = Some(Leave::Closing);
    }

    fn leave_drive(&mut self, ctx: &egui::Context) {
        if let Some(Leave::Stopping { since, sent }) = self.leave {
            ctx.request_repaint_after(ASK_EVERY);
            if let Some(link) = self.direct.link.as_ref() {
                if !sent && link.heaters_off().is_ok() {
                    self.leave = Some(Leave::Stopping { since, sent: true });
                } else if sent && link.heaters_off_confirmed() {
                    self.direct.heat_pending = [false; 2];
                    self.leave = Some(Leave::Closing);
                }
            }
            if matches!(self.leave, Some(Leave::Stopping { .. }))
                && since.elapsed().as_secs_f64() >= self.state.config.leave_wait_s
            {
                self.leave = Some(Leave::Unsure);
            }
        }
        if self.leave == Some(Leave::Closing) {
            self.leave = None;
            if self.unsaved_work() {
                self.discard = Some(Discard::Close);
            } else {
                self.leaving = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }

    fn leave_window(&mut self, ctx: &egui::Context) {
        let Some(leave) = self.leave else { return };
        let lang = self.lang();
        let text = match leave {
            Leave::Asking => BambuNote::LeaveAsk,
            Leave::Printing => BambuNote::LeavePrinting,
            Leave::Stopping { .. } => BambuNote::LeaveStopping,
            Leave::Unsure => BambuNote::LeaveUnsure,
            Leave::Closing => return,
        };
        let mut stop = false;
        let mut stay = false;
        let mut anyway = false;
        egui::Window::new(BambuNote::LeaveTitle.tr(lang))
            .id(egui::Id::unique("leave"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.add(egui::Label::new(text.tr(lang)).wrap());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    match leave {
                        Leave::Asking => {
                            stop = ui.button(BambuNote::LeaveStop.tr(lang)).clicked();
                        }
                        Leave::Printing => {
                            anyway = ui.button(BambuNote::LeaveClose.tr(lang)).clicked();
                        }
                        Leave::Unsure => {
                            stop = ui.button(BambuNote::LeaveRetry.tr(lang)).clicked();
                            anyway = ui.button(BambuNote::LeaveAnyway.tr(lang)).clicked();
                        }
                        Leave::Stopping { .. } | Leave::Closing => {}
                    }
                    stay = ui.button(BambuNote::LeaveStay.tr(lang)).clicked();
                });
            });
        if stop {
            self.leave_stop();
        } else if anyway {
            self.leave_anyway();
            ctx.request_repaint();
        } else if stay {
            self.leave_stay();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Shell;
    use super::*;
    use crate::bambu_direct::{Connectors, DirectLink};
    use crate::config::AppConfig;
    use crate::server_ui::ServerUi;
    use crate::stop::Reach;
    use eh3d_serverclient as sc;
    use p3dp_core::Secret;
    use p3dp_link::bambu_orders::Order;
    use p3dp_link::pin::Fingerprint;
    use p3dp_link::tls::sim::{Failure, Machine, SimPrinter};
    use p3dp_link::tls::TlsConnector;
    use p3dp_server_bridge::sim::{SimPrinterServer, TOKEN};
    use p3dp_server_bridge::{ServerClient, Settings};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::Arc;
    use std::sync::Mutex;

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
            let printer = SimPrinter::new(CERT, SERIAL, CODE);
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
    fn new_and_the_close_box_ask_before_the_work_on_the_bed_is_thrown_away() {
        let ctx = egui::Context::default();
        let mut s = Shell::new(app(), false);
        s.app.borrow_mut().load_demo();
        frame(&mut s, &ctx, false);
        s.app.borrow_mut().run_cmd(Cmd::Std(StdAction::New), &ctx);
        assert_eq!(s.app.borrow().discard, Some(Discard::New));
        assert!(!s.app.borrow().studio.plate.is_empty(), "nothing was lost");
        for lang in Lang::ALL {
            s.app.borrow_mut().state.lang = lang;
            frame(&mut s, &ctx, false);
        }
        s.app.borrow_mut().discard = None;
        assert!(frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
        assert_eq!(s.app.borrow().discard, Some(Discard::Close));
        assert!(!s.app.borrow().leaving);
        // not saved: the window closes
        s.app.borrow_mut().discard_work(&ctx);
        assert!(s.app.borrow().leaving);
        assert!(!frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));

        let mut a = app();
        a.load_demo();
        a.run_cmd(Cmd::Std(StdAction::New), &ctx);
        a.discard_work(&ctx);
        assert!(a.studio.plate.is_empty());
        // an empty bed has nothing to ask about
        a.run_cmd(Cmd::Std(StdAction::New), &ctx);
        assert_eq!(a.discard, None);
    }

    #[test]
    fn the_nozzle_of_the_settings_is_the_one_the_window_slices_with() {
        let mut a = app();
        a.filament_id = a.filaments.profiles.first().map(|f| f.id.clone());
        // as a project opened with its own nozzle leaves the settings
        a.preview.config.nozzle_diameter_mm = 0.6;
        let (_, nozzle) = a.chosen_filament().expect("a filament is chosen");
        assert_eq!(nozzle.diameter_mm, 0.6);
        a.set_nozzle(0.8);
        assert_eq!(a.preview.config.nozzle_diameter_mm, 0.8);
    }

    #[test]
    fn cold_heaters_close_without_a_question() {
        let ctx = egui::Context::default();
        let mut s = Shell::new(app(), false);
        assert!(!frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));

        let (mut s, ctx) = open(linked(Machine::idle(), false));
        assert!(!frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
    }

    #[test]
    fn a_print_the_printer_carries_is_told_to_go_on_and_is_never_stopped() {
        for gcode_state in ["PREPARE", "RUNNING", "PAUSE"] {
            let mut printing = Machine::idle();
            printing.gcode_state = gcode_state.to_string();
            printing.nozzle_target = 220.0;
            printing.bed_target = 60.0;
            let (mut s, ctx) = open(linked(printing, false));
            let asked = frame(&mut s, &ctx, true);
            assert!(
                asked.contains(&ViewportCommand::CancelClose),
                "{gcode_state}: {asked:?}"
            );
            assert_eq!(s.app.borrow().leave, Some(Leave::Printing), "{gcode_state}");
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
            s.app.borrow_mut().leave_anyway();
            assert!(frame(&mut s, &ctx, false).contains(&ViewportCommand::Close));
            // nothing was sent to the printer: its heaters are as they were
            std::thread::sleep(Duration::from_millis(100));
            let after = s.app.borrow().link_snapshot().unwrap();
            assert_eq!(after.outcome, None, "{gcode_state}");
            assert_eq!(after.state.nozzle.target, Some(220.0), "{gcode_state}");
            assert_eq!(after.state.bed.target, Some(60.0), "{gcode_state}");
        }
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

    /// The server in memory with a stop that is held until the test lets it go.
    struct Held {
        inner: SimPrinterServer,
        gate: Mutex<Receiver<()>>,
    }

    impl sc::Transport for Held {
        fn send(&self, request: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            if request.path.ends_with("/emergency-stop") {
                // the gate opens by itself, so that a test that fails does not hang
                let _ = self
                    .gate
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5));
            }
            self.inner.send(request)
        }
    }

    /// Gives a window a server with `machine` chosen; the sender lets its stop go.
    fn with_server(a: &mut App, machine: &str) -> Sender<()> {
        with_server_on(a, machine, SimPrinterServer::new())
    }

    fn with_server_on(a: &mut App, machine: &str, inner: SimPrinterServer) -> Sender<()> {
        let (open, gate) = mpsc::channel();
        let mut s = Settings::default();
        s.set("server_address", "10.0.0.5:18200").unwrap();
        s.set("server_token", TOKEN).unwrap();
        let held = Held {
            inner,
            gate: Mutex::new(gate),
        };
        a.server = ServerUi::with_bridge(ServerClient::new(s, Box::new(held)).unwrap());
        a.device.selected = Some(machine.to_string());
        open
    }

    fn answered(s: &mut Shell, ctx: &egui::Context) -> crate::stop::StopState {
        for _ in 0..1000 {
            frame(s, ctx, false);
            let state = s.app.borrow().stop_state.expect("a stop was asked");
            if !state.sending() {
                return state;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the stop was not answered");
    }

    #[test]
    fn a_server_that_hangs_holds_neither_the_window_nor_the_direct_stop() {
        let mut a = linked(Machine::idle(), false);
        let sim = SimPrinterServer::new();
        sim.with_state(|s| s.machines.iter_mut().for_each(|m| m.online = true));
        let open = with_server_on(&mut a, "p1s-1", sim);
        let asked = std::time::Instant::now();
        a.stop_all();
        assert!(asked.elapsed() < Duration::from_secs(1));
        assert!(a.note.is_none(), "nothing is said to have arrived yet");
        let mut s = Shell::new(a, false);
        let ctx = egui::Context::default();
        let direct = (0..200).any(|_| {
            frame(&mut s, &ctx, false);
            std::thread::sleep(Duration::from_millis(5));
            let state = s.app.borrow().stop_state.unwrap();
            state.direct == Some(Reach::Unconfirmed) && state.server == Some(Reach::Sending)
        });
        assert!(direct, "the direct stop waited for the server");
        // a close now would take the stop with it: it is held
        assert!(frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
        assert!(!s.app.borrow().leaving);
        open.send(()).unwrap();
        open.send(()).unwrap();
        assert_eq!(answered(&mut s, &ctx).server, Some(Reach::Confirmed));
        assert!(s.app.borrow().server.has_server() && !s.app.borrow().server.is_lent());
    }

    #[test]
    fn a_stop_the_printer_did_not_get_is_an_alarm() {
        let mut a = app();
        let open = with_server(&mut a, "mk4-1");
        open.send(()).unwrap();
        open.send(()).unwrap();
        a.stop_all();
        let mut s = Shell::new(a, false);
        let ctx = egui::Context::default();
        let state = answered(&mut s, &ctx);
        assert_eq!(state.server, Some(Reach::NotDelivered));
        assert!(state.alarm());
    }
}
