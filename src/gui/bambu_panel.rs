// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/bambu_panel.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The panel of the direct link to a Bambu Lab printer, the question before an order and before an upload, the upload of a file, the camera and the stop of the window. Everything that
//! is decided is in `bambu_direct` and `bambu_files`: this file draws it and passes on what the person does.

use super::{col, App};
use crate::bambu_direct::{
    forget_code, keep_code, network_connectors, refusal_text, stored_code, switch_key, valid_code,
    DirectLink, Phase, Snapshot,
};
use crate::bambu_files::{
    decode_picture, start_list, start_picture, start_plates, start_upload, Job, Progress, Uploaded,
};
use crate::bambu_words::D;
use crate::i18n::Lang;
use crate::panels::{self, id as pid};
use crate::ribbon::{self, BambuAct};
use crate::stop::{direct_reach, Reach, ServerPoll, ServerStop, StopState};
use eframe::egui;
use p3dp_core::Secret;
use p3dp_link::bambu_ftps::StorageList;
use p3dp_link::bambu_orders::{Axis, Group, Order, MAX_PLATE};
use p3dp_link::JobState;
use std::time::Duration;

/// The plates of one project on the printer: its name and their numbers.
type PlatesRead = (String, Vec<u8>);

/// What the window holds for the direct link.
pub(super) struct LinkUi {
    pub link: Option<DirectLink>,
    /// The code being typed.
    code_text: String,
    /// A code kept for this run only, when the computer has no keychain.
    session_code: Option<Secret>,
    /// Whether the keychain holds a code, and for which serial number it was asked.
    kept: Option<(String, bool)>,
    /// The order that waits for the person to say yes.
    confirm: Option<Order>,
    /// The nozzle and the bed that were asked to heat from here and that the printer has not reported yet.
    pub(super) heat_pending: [bool; 2],
    /// What the last action of the panel has to say.
    note: Option<String>,
    move_mm: f64,
    extrude_mm: f64,
    nozzle_c: u16,
    bed_c: u16,
    fan_pct: u8,
    file: String,
    /// The `.3mf` project on the printer that is asked to start, and its plate.
    project: String,
    plate: u8,
    /// The file of this computer to upload, and the one that waits for the person to say yes.
    upload_path: String,
    upload_ask: Option<String>,
    upload_job: Option<Job<Result<Uploaded, String>>>,
    /// The last file that was uploaded in this run.
    uploaded: Option<Uploaded>,
    upload_note: Option<String>,
    /// The files on the printer, as they were last read, and the plates of the one that was looked at.
    list_job: Option<Job<Result<StorageList, String>>>,
    listed: Option<StorageList>,
    plates_job: Option<Job<Result<PlatesRead, String>>>,
    plates_read: Option<PlatesRead>,
    list_note: Option<String>,
    camera_job: Option<Job<Result<Vec<u8>, String>>>,
    picture: Option<egui::TextureHandle>,
    camera_note: Option<String>,
}

impl Default for LinkUi {
    fn default() -> LinkUi {
        LinkUi {
            link: None,
            code_text: String::new(),
            session_code: None,
            kept: None,
            confirm: None,
            heat_pending: [false; 2],
            note: None,
            move_mm: 1.0,
            extrude_mm: 5.0,
            nozzle_c: 200,
            bed_c: 60,
            fan_pct: 40,
            file: "/cache/".to_string(),
            project: String::new(),
            plate: 1,
            upload_path: String::new(),
            upload_ask: None,
            upload_job: None,
            uploaded: None,
            upload_note: None,
            list_job: None,
            listed: None,
            plates_job: None,
            plates_read: None,
            list_note: None,
            camera_job: None,
            picture: None,
            camera_note: None,
        }
    }
}

impl LinkUi {
    /// Puts away the order that waits for a yes: it is not to be sent once the window is leaving.
    pub(super) fn confirm_clear(&mut self) {
        self.confirm = None;
        self.upload_ask = None;
    }

    /// What was asked about or read from one printer is not shown for another.
    fn forget_printer(&mut self) {
        self.upload_ask = None;
        self.uploaded = None;
        self.upload_note = None;
        self.list_job = None;
        self.listed = None;
        self.plates_job = None;
        self.plates_read = None;
        self.list_note = None;
        self.picture = None;
        self.camera_note = None;
    }
}

impl App {
    /// What the link says now, if there is one.
    pub(super) fn link_snapshot(&self) -> Option<Snapshot> {
        self.direct.link.as_ref().map(DirectLink::snapshot)
    }

    /// Fills in what the ribbon needs to know about the link.
    pub(super) fn link_facts(&self, f: &mut ribbon::Facts) {
        f.link_allowed = self.state.config.bambu.enabled;
        let Some(link) = self.direct.link.as_ref() else {
            return;
        };
        let s = link.snapshot();
        f.link_active = s.phase != Phase::Closed;
        f.link_connected = s.phase == Phase::Connected;
        f.link_printing = matches!(
            s.state.state,
            Some(JobState::Printing | JobState::Preparing)
        );
        f.link_may_resume = link.may(&Order::Resume).is_ok();
        f.link_may_home = link.may(&Order::Home).is_ok();
    }

    /// Looks at the link each frame: keeps the certificate of a first connection in the settings file and asks to be drawn again while the link lives.
    pub(super) fn link_tick(&mut self, ctx: &egui::Context) {
        self.files_tick(ctx);
        let Some(link) = self.direct.link.as_ref() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(500));
        // a heater asked on from here is known from the reports once one shows its target; a print takes the heaters over
        let state = link.snapshot().state;
        if matches!(
            state.state,
            Some(JobState::Printing | JobState::Preparing | JobState::Paused)
        ) {
            self.direct.heat_pending = [false; 2];
        } else {
            for (pending, heater) in self
                .direct
                .heat_pending
                .iter_mut()
                .zip([state.nozzle, state.bed])
            {
                if heater.target.is_some_and(|t| t > 0.0) {
                    *pending = false;
                }
            }
        }
        if let Some(print) = link.take_remembered() {
            let value = self.state.config.bambu.remembered_value(&print);
            self.state.config.bambu.remembered = value.clone();
            self.keep_lines(&[("bambu_remembered_certificate", value)]);
        }
    }

    /// Takes what the upload and the camera have finished, and asks to be drawn again while they work.
    fn files_tick(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        if let Some(job) = &self.direct.upload_job {
            match job.poll() {
                Progress::Running => ctx.request_repaint_after(Duration::from_millis(200)),
                Progress::Done(Ok(done)) => {
                    self.direct.upload_job = None;
                    if let Some(plates) = &done.plates {
                        self.direct.project = done.name.clone();
                        self.direct.plate = plates.first().copied().unwrap_or(1);
                    }
                    self.direct.upload_note = Some(done.told.clone());
                    self.direct.uploaded = Some(done);
                }
                Progress::Done(Err(why)) => {
                    self.direct.upload_job = None;
                    self.direct.upload_note = Some(why);
                }
                Progress::Lost => self.direct.upload_job = None,
            }
        }
        if let Some(job) = &self.direct.list_job {
            match job.poll() {
                Progress::Running => ctx.request_repaint_after(Duration::from_millis(200)),
                Progress::Done(read) => {
                    self.direct.list_job = None;
                    match read {
                        Ok(list) => self.direct.listed = Some(list),
                        Err(why) => self.direct.list_note = Some(why),
                    }
                }
                Progress::Lost => self.direct.list_job = None,
            }
        }
        if let Some(job) = &self.direct.plates_job {
            match job.poll() {
                Progress::Running => ctx.request_repaint_after(Duration::from_millis(200)),
                Progress::Done(read) => {
                    self.direct.plates_job = None;
                    match read {
                        Ok((name, plates)) => {
                            self.direct.project = name.clone();
                            self.direct.plate = plates.first().copied().unwrap_or(1);
                            self.direct.plates_read = Some((name, plates));
                        }
                        Err(why) => self.direct.list_note = Some(why),
                    }
                }
                Progress::Lost => self.direct.plates_job = None,
            }
        }
        if let Some(job) = &self.direct.camera_job {
            match job.poll() {
                Progress::Running => ctx.request_repaint_after(Duration::from_millis(200)),
                Progress::Done(read) => {
                    self.direct.camera_job = None;
                    let shown = read.and_then(|jpeg| {
                        decode_picture(&jpeg)
                            .map_err(|e| crate::i18n::fill(D::PictureUnreadable.tr(lang), &[&e]))
                    });
                    match shown {
                        Ok(p) => {
                            let image = egui::ColorImage::from_rgb([p.width, p.height], &p.rgb);
                            self.direct.picture = Some(ctx.load_texture(
                                "bambu_camera",
                                image,
                                egui::TextureOptions::LINEAR,
                            ));
                            self.direct.camera_note = None;
                        }
                        Err(why) => {
                            // an old picture must not pass for the printer as it is now
                            self.direct.picture = None;
                            self.direct.camera_note = Some(why);
                        }
                    }
                }
                Progress::Lost => self.direct.camera_job = None,
            }
        }
    }

    fn link_code(&self) -> Option<Secret> {
        let vault = eh3d_serverclient::program_vault();
        stored_code(vault.as_deref(), &self.state.config.bambu.serial)
            .or_else(|| self.direct.session_code.clone())
    }

    fn link_connect(&mut self) {
        let lang = self.lang();
        let config = self.state.config.bambu.clone();
        match config.target(self.link_code()) {
            Ok(target) => {
                self.direct.note = None;
                self.direct.heat_pending = [false; 2];
                self.direct.link = Some(DirectLink::start(
                    target,
                    &config,
                    network_connectors(config.timeout_s),
                ));
            }
            Err(problem) => {
                self.direct.note = Some(problem.text(lang));
                self.pending_dock
                    .push(eh3d_dock::menu::DockAction::ShowPanel(
                        pid::BAMBU_LINK.to_string(),
                    ));
            }
        }
    }

    fn link_disconnect(&mut self) {
        self.direct.link = None;
        self.direct.confirm = None;
        self.direct.heat_pending = [false; 2];
    }

    /// Asks for an order: one that needs a yes waits for it, the others go at once.
    fn link_ask(&mut self, order: Order) {
        let lang = self.lang();
        let Some(link) = self.direct.link.as_ref() else {
            self.direct.note = Some(D::RefNotConnected.tr(lang).to_string());
            return;
        };
        if order.needs_confirmation() {
            match link.may(&order) {
                Ok(()) => self.direct.confirm = Some(order),
                Err(r) => self.direct.note = Some(refusal_text(&r, lang)),
            }
        } else if let Err(r) = link.order(order, false) {
            self.direct.note = Some(refusal_text(&r, lang));
        }
    }

    /// Sends an order the person said yes to, and keeps in mind a heater that was asked on until the printer reports it.
    pub(super) fn link_send(&mut self, order: Order) {
        let lang = self.lang();
        let Some(link) = self.direct.link.as_ref() else {
            return;
        };
        match link.order(order.clone(), true) {
            Ok(()) => match order {
                Order::Nozzle(c) => self.direct.heat_pending[0] = c > 0,
                Order::Bed(c) => self.direct.heat_pending[1] = c > 0,
                _ => {}
            },
            Err(r) => self.direct.note = Some(refusal_text(&r, lang)),
        }
    }

    /// What a button of the ribbon asks of the printer.
    pub(super) fn link_ribbon(&mut self, act: BambuAct) {
        match act {
            BambuAct::Connect => self.link_connect(),
            BambuAct::Disconnect => self.link_disconnect(),
            BambuAct::Pause => self.link_ask(Order::Pause),
            BambuAct::Resume => self.link_ask(Order::Resume),
            BambuAct::LightOn => self.link_ask(Order::Light(true)),
            BambuAct::LightOff => self.link_ask(Order::Light(false)),
            BambuAct::Home => self.link_ask(Order::Home),
            BambuAct::SimStep => {
                self.bambu.step();
                self.pending_dock
                    .push(eh3d_dock::menu::DockAction::ShowPanel(
                        pid::BAMBU_STATUS.to_string(),
                    ));
            }
        }
    }

    /// The stop of the window: the stop of the printer of the direct link first, when it is set up, and the stop of the server, when there is one, in a thread of its own.
    /// Nothing is asked, and nothing is said to have arrived that is not known to have.
    pub(super) fn stop_all(&mut self) {
        let lang = self.lang();
        self.direct.confirm = None;
        self.direct.upload_ask = None;
        let mut state = StopState::default();
        if let Some(link) = self.direct.link.as_ref() {
            link.stop();
            state.direct = Some(Reach::Sending);
        } else if self.state.config.bambu.enabled && self.shot.is_none() {
            // no link is open: a link is made for the stop, with what the settings give
            let config = self.state.config.bambu.clone();
            match config.target(self.link_code()) {
                Ok(target) => {
                    let link =
                        DirectLink::start(target, &config, network_connectors(config.timeout_s));
                    link.stop();
                    self.direct.link = Some(link);
                    state.direct = Some(Reach::Sending);
                }
                Err(problem) => {
                    self.direct.note = Some(problem.text(lang));
                    state.direct = Some(Reach::NotDelivered);
                }
            }
        }
        if self.server.has_server() {
            // a stop still on its way is not sent twice: its answer is what will be shown
            if self.server_stop.is_none() {
                if let Some((epoch, client)) = self.server.lend() {
                    let chosen = self.device.selected.clone();
                    self.server_stop = Some((epoch, ServerStop::start(client, chosen)));
                }
            }
            state.server = Some(Reach::Sending);
        }
        self.note = None;
        if state == StopState::default() {
            self.note = Some(ribbon::say(&ribbon::W_NOTHING_TO_STOP, lang).to_string());
            self.stop_state = None;
        } else {
            self.stop_state = Some(state);
        }
    }

    /// Takes what the stop has been answered, each frame.
    pub(super) fn stop_tick(&mut self, ctx: &egui::Context) {
        if let Some((epoch, stop)) = &self.server_stop {
            let epoch = *epoch;
            match stop.poll() {
                ServerPoll::Waiting => {}
                ServerPoll::Done(client, answer) => {
                    self.server_stop = None;
                    self.server.give_back(epoch, *client);
                    if let Some(state) = self.stop_state.as_mut() {
                        state.server = Some(answer.reach);
                    }
                    // a server that did not answer is not asked again from the thread of the window
                    if answer.error.is_none() {
                        self.refresh_device();
                    }
                    self.device.stop_answered(&answer.machines, answer.error);
                }
                ServerPoll::Lost => {
                    self.server_stop = None;
                    let settings = self.state.config.server.clone();
                    self.server.replace_lost(epoch, &settings);
                    if let Some(state) = self.stop_state.as_mut() {
                        state.server = Some(Reach::NotDelivered);
                    }
                }
            }
        }
        let link = self.link_snapshot();
        if let Some(state) = self.stop_state.as_mut() {
            match link.as_ref().and_then(direct_reach) {
                Some(reach) if state.direct.is_some() => state.direct = Some(reach),
                // the link was let go before it said what became of the stop
                None if link.is_none() && state.direct == Some(Reach::Sending) => {
                    state.direct = Some(Reach::NotDelivered);
                }
                _ => {}
            }
        }
        if self.stop_in_flight() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// Whether a stop is still on its way.
    pub(super) fn stop_in_flight(&self) -> bool {
        self.server_stop.is_some() || self.stop_state.is_some_and(|s| s.sending())
    }

    /// The lines of what became of the stop, above the bar of the slice; in red what has not arrived.
    pub(super) fn stop_strip(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let Some(state) = self.stop_state else {
            return;
        };
        let mut close = false;
        egui::Panel::bottom("stop_answer").show(ui, |ui| {
            for (text, alarm) in state.lines(lang) {
                let colour = if alarm {
                    self.look.danger
                } else {
                    self.look.text
                };
                let words = egui::RichText::new(text).strong().color(col(colour));
                ui.add(egui::Label::new(words).wrap());
            }
            if !state.sending() {
                close = ui.small_button("x").clicked();
            }
        });
        if close {
            self.stop_state = None;
        }
    }

    /// The question before an order that heats, moves, pushes filament or starts a job.
    pub(super) fn link_confirm_window(&mut self, ctx: &egui::Context) {
        self.upload_confirm_window(ctx);
        let Some(order) = self.direct.confirm.clone() else {
            return;
        };
        let lang = self.lang();
        let mut answer = None;
        egui::Window::new(D::ConfirmTitle.tr(lang))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(egui::RichText::new(order.short()).strong().size(17.0));
                ui.add(egui::Label::new(D::ConfirmCare.tr(lang)).wrap());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(D::Cancel.tr(lang)).clicked() {
                        answer = Some(false);
                    }
                    if ui.button(D::Send.tr(lang)).clicked() {
                        answer = Some(true);
                    }
                });
            });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                self.direct.confirm = None;
                self.link_send(order);
            }
            Some(false) => self.direct.confirm = None,
            None => {}
        }
    }

    /// The question before a file is written to the printer.
    fn upload_confirm_window(&mut self, ctx: &egui::Context) {
        let Some(path) = self.direct.upload_ask.clone() else {
            return;
        };
        let lang = self.lang();
        let name = std::path::Path::new(&path)
            .file_name()
            .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
        let mut answer = None;
        egui::Window::new(D::UploadTitle.tr(lang))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                let question = crate::i18n::fill(D::UploadAsk.tr(lang), &[&name]);
                ui.add(egui::Label::new(egui::RichText::new(question).strong()).wrap());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(D::Cancel.tr(lang)).clicked() {
                        answer = Some(false);
                    }
                    if ui.button(D::UploadButton.tr(lang)).clicked() {
                        answer = Some(true);
                    }
                });
            });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                self.direct.upload_ask = None;
                let config = self.state.config.bambu.clone();
                let connectors = network_connectors(config.timeout_s);
                self.direct.uploaded = None;
                self.direct.upload_note = None;
                self.direct.upload_job = Some(start_upload(
                    config,
                    path,
                    self.link_code(),
                    connectors,
                    self.state.config.limits.clone(),
                    lang,
                ));
            }
            Some(false) => self.direct.upload_ask = None,
            None => {}
        }
    }

    pub(super) fn panel_bambu_link(&mut self, ui: &mut egui::Ui) {
        self.page(ui, |a, ui| {
            egui::ScrollArea::vertical()
                .id_salt("bambu_link")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let lang = a.lang();
                    a.banner(ui, D::Notice.tr(lang));
                    ui.add_space(6.0);
                    a.link_setup(ui, lang);
                    ui.separator();
                    a.link_state(ui, lang);
                    ui.separator();
                    a.link_switches(ui, lang);
                    a.link_orders(ui, lang);
                    a.link_upload(ui, lang);
                    a.link_files(ui, lang);
                    a.link_camera(ui, lang);
                });
        });
    }

    /// The address, the serial number, the certificate and the access code.
    fn link_setup(&mut self, ui: &mut egui::Ui, lang: Lang) {
        let mut enabled = self.state.config.bambu.enabled;
        if ui.checkbox(&mut enabled, D::DirectOn.tr(lang)).changed() {
            self.state.config.bambu.enabled = enabled;
            self.keep_lines(&[("bambu_direct", if enabled { "on" } else { "off" }.into())]);
            if !enabled {
                self.link_disconnect();
            }
        }
        // what is typed is kept in the settings file only when it is right
        for (label, key) in [
            (D::Address, "bambu_host"),
            (D::Serial, "bambu_serial"),
            (D::Fingerprint, "bambu_fingerprint"),
        ] {
            ui.label(label.tr(lang));
            let c = &self.state.config.bambu;
            let current = match key {
                "bambu_host" => c.host.clone(),
                "bambu_serial" => c.serial.clone(),
                _ => c.fingerprint.clone(),
            };
            let id = ui.make_persistent_id(key);
            let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or(current);
            let width = panels::path_field_width(ui.available_width(), 0.0);
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width));
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(id, text.clone()));
            }
            if r.lost_focus() {
                match self.state.config.bambu.set(key, text.trim()) {
                    Ok(_) => {
                        self.keep_lines(&[(key, text.trim().to_string())]);
                        self.direct.note = None;
                        self.direct.forget_printer();
                    }
                    Err(e) => self.direct.note = Some(e),
                }
                ui.data_mut(|d| d.remove::<String>(id));
            }
        }
        let mut remember = self.state.config.bambu.remember_certificate;
        if ui
            .checkbox(&mut remember, D::RememberCert.tr(lang))
            .changed()
        {
            self.state.config.bambu.remember_certificate = remember;
            let value = if remember { "on" } else { "off" };
            self.keep_lines(&[("bambu_remember_certificate", value.into())]);
        }
        if remember {
            ui.add(egui::Label::new(egui::RichText::new(D::RememberRisk.tr(lang)).small()).wrap());
        }
        if let Some(print) = self.state.config.bambu.remembered_for_serial() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(crate::i18n::fill(
                        D::CertRemembered.tr(lang),
                        &[&print.to_hex()],
                    ))
                    .small(),
                )
                .wrap(),
            );
            if ui.button(D::ForgetCert.tr(lang)).clicked() {
                self.link_disconnect();
                self.state.config.bambu.remembered.clear();
                self.keep_lines(&[("bambu_remembered_certificate", String::new())]);
                self.direct.note = Some(D::CertForgotten.tr(lang).to_string());
            }
        }
        ui.label(D::AccessCode.tr(lang));
        let width = panels::path_field_width(ui.available_width(), 0.0).min(200.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.direct.code_text)
                .password(true)
                .desired_width(width),
        );
        let serial = self.state.config.bambu.serial.clone();
        if self.direct.kept.as_ref().is_none_or(|(s, _)| *s != serial) {
            let vault = eh3d_serverclient::program_vault();
            let there = stored_code(vault.as_deref(), &serial).is_some();
            self.direct.kept = Some((serial.clone(), there));
        }
        let has_code = self.direct.kept.as_ref().is_some_and(|(_, k)| *k)
            || self.direct.session_code.is_some();
        ui.horizontal_wrapped(|ui| {
            if !self.direct.code_text.is_empty() && ui.button(D::StoreCode.tr(lang)).clicked() {
                let typed = std::mem::take(&mut self.direct.code_text);
                let vault = eh3d_serverclient::program_vault();
                match keep_code(vault.as_deref(), &serial, &typed) {
                    Ok(()) => self.direct.note = Some(D::CodeKept.tr(lang).to_string()),
                    Err(e) => {
                        // with no keychain the code lives in memory until the window closes
                        if vault.is_none() && valid_code(typed.trim()) {
                            self.direct.session_code = Some(Secret::new(typed.trim()));
                        }
                        self.direct.note = Some(e.text(lang));
                    }
                }
                self.direct.kept = None;
            }
            if has_code && ui.button(D::ForgetCode.tr(lang)).clicked() {
                let vault = eh3d_serverclient::program_vault();
                self.direct.session_code = None;
                self.direct.note = Some(match forget_code(vault.as_deref(), &serial) {
                    Ok(()) => D::CodeForgotten.tr(lang).to_string(),
                    Err(e) => e.text(lang),
                });
                self.direct.kept = None;
            }
            if has_code {
                ui.label(egui::RichText::new(D::CodeIsKept.tr(lang)).color(col(self.look.good)));
            }
        });
    }

    /// Whether the link is open, why not, and the buttons that open and close it.
    fn link_state(&mut self, ui: &mut egui::Ui, lang: Lang) {
        let snapshot = self.link_snapshot();
        let phase = snapshot.as_ref().map_or(Phase::Closed, |s| s.phase);
        let colour = match phase {
            Phase::Connected => self.look.good,
            Phase::Waiting => self.look.danger,
            _ => self.look.dim,
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(phase.word().tr(lang))
                    .strong()
                    .color(col(colour)),
            );
            if phase == Phase::Closed {
                if self.state.config.bambu.enabled && ui.button(D::Connect.tr(lang)).clicked() {
                    self.link_connect();
                }
            } else if ui.button(D::Disconnect.tr(lang)).clicked() {
                self.link_disconnect();
            }
        });
        if let Some(s) = &snapshot {
            if let Some(p) = &s.problem {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(p.text(lang)).color(col(self.look.danger)),
                    )
                    .wrap(),
                );
            }
            if let Some(o) = &s.outcome {
                ui.add(egui::Label::new(o.text(lang)).wrap());
            }
        }
        if let Some(n) = &self.direct.note {
            ui.add(egui::Label::new(n.as_str()).wrap());
        }
    }

    /// The switches of the orders, all off until the person switches them on.
    fn link_switches(&mut self, ui: &mut egui::Ui, lang: Lang) {
        ui.label(egui::RichText::new(D::SwitchesTitle.tr(lang)).strong());
        let mut switches = self.state.config.bambu.switches;
        for (group, word) in [
            (Group::Heat, D::AllowHeat),
            (Group::Motion, D::AllowMotion),
            (Group::Extrusion, D::AllowExtrusion),
            (Group::Job, D::AllowStart),
            (Group::Upload, D::AllowUpload),
        ] {
            let on = match group {
                Group::Heat => &mut switches.heat,
                Group::Motion => &mut switches.motion,
                Group::Extrusion => &mut switches.extrusion,
                Group::Upload => &mut switches.upload,
                _ => &mut switches.job,
            };
            if ui.checkbox(on, word.tr(lang)).changed() {
                let value = if *on { "on" } else { "off" };
                self.keep_lines(&[(switch_key(group), value.into())]);
            }
        }
        if switches != self.state.config.bambu.switches {
            self.state.config.bambu.switches = switches;
            self.direct.confirm = None;
            self.direct.upload_ask = None;
            if let Some(link) = self.direct.link.as_mut() {
                link.set_switches(switches);
            }
        }
    }

    /// The orders that can be given now: a group that is switched off, or that the printer cannot take, is not shown.
    fn link_orders(&mut self, ui: &mut egui::Ui, lang: Lang) {
        let Some(snapshot) = self.link_snapshot() else {
            return;
        };
        if snapshot.phase != Phase::Connected {
            return;
        }
        let switches = self.state.config.bambu.switches;
        let limits = self.state.config.bambu.limits;
        let state = snapshot.state.state;
        let printing = matches!(state, Some(JobState::Printing | JobState::Preparing));
        let idle = matches!(
            state,
            Some(JobState::Idle | JobState::Finished | JobState::Failed)
        );
        let mut asked = None;
        ui.separator();
        ui.label(egui::RichText::new(D::Orders.tr(lang)).strong());
        ui.horizontal_wrapped(|ui| {
            let danger = egui::RichText::new(D::Stop.tr(lang))
                .strong()
                .color(col(self.look.danger));
            if ui.button(danger).clicked() {
                asked = Some(Order::Stop);
            }
            if printing && ui.button(D::Pause.tr(lang)).clicked() {
                asked = Some(Order::Pause);
            }
            if switches.job
                && state == Some(JobState::Paused)
                && ui.button(D::Resume.tr(lang)).clicked()
            {
                asked = Some(Order::Resume);
            }
            if ui.button(D::LightOnOrder.tr(lang)).clicked() {
                asked = Some(Order::Light(true));
            }
            if ui.button(D::LightOffOrder.tr(lang)).clicked() {
                asked = Some(Order::Light(false));
            }
        });
        if idle && switches.motion {
            ui.horizontal_wrapped(|ui| {
                if ui.button(D::Home.tr(lang)).clicked() {
                    asked = Some(Order::Home);
                }
                ui.add(
                    egui::DragValue::new(&mut self.direct.move_mm)
                        .range(0.1..=limits.max_move_mm)
                        .speed(0.1)
                        .suffix(" mm"),
                );
                for (axis, name) in [(Axis::X, "X"), (Axis::Y, "Y"), (Axis::Z, "Z")] {
                    for (sign, mark) in [(-1.0, "-"), (1.0, "+")] {
                        if ui.button(format!("{name}{mark}")).clicked() {
                            asked = Some(Order::Move {
                                axis,
                                mm: sign * self.direct.move_mm,
                            });
                        }
                    }
                }
            });
        }
        let hot = snapshot
            .state
            .nozzle
            .actual
            .is_some_and(|t| t >= f64::from(limits.min_extrude_c));
        if idle && switches.extrusion && hot {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(&mut self.direct.extrude_mm)
                        .range(0.1..=limits.max_extrude_mm)
                        .speed(0.1)
                        .suffix(" mm"),
                );
                if ui.button(D::Extrude.tr(lang)).clicked() {
                    asked = Some(Order::Extrude {
                        mm: self.direct.extrude_mm,
                    });
                }
                if ui.button(D::Retract.tr(lang)).clicked() {
                    asked = Some(Order::Extrude {
                        mm: -self.direct.extrude_mm,
                    });
                }
            });
        }
        if idle && switches.heat {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(&mut self.direct.nozzle_c)
                        .range(0..=limits.max_nozzle_c)
                        .suffix(" °C"),
                );
                if ui.button(D::SetNozzle.tr(lang)).clicked() {
                    asked = Some(Order::Nozzle(self.direct.nozzle_c));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(&mut self.direct.bed_c)
                        .range(0..=limits.max_bed_c)
                        .suffix(" °C"),
                );
                if ui.button(D::SetBed.tr(lang)).clicked() {
                    asked = Some(Order::Bed(self.direct.bed_c));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(&mut self.direct.fan_pct)
                        .range(0..=100)
                        .suffix(" %"),
                );
                if ui.button(D::SetFan.tr(lang)).clicked() {
                    asked = Some(Order::PartFan(self.direct.fan_pct));
                }
            });
        }
        if idle && switches.job {
            ui.label(D::FileOnPrinter.tr(lang));
            let width = panels::path_field_width(ui.available_width(), 0.0);
            ui.add(egui::TextEdit::singleline(&mut self.direct.file).desired_width(width));
            if ui.button(D::StartFile.tr(lang)).clicked() {
                asked = Some(Order::StartFile(self.direct.file.trim().to_string()));
            }
            ui.label(D::ProjectOnPrinter.tr(lang));
            ui.add(egui::TextEdit::singleline(&mut self.direct.project).desired_width(width));
            // the plates of the package that was uploaded or read from the printer, when the name is still that one
            let name = self.direct.project.trim();
            let plates = self
                .direct
                .plates_read
                .as_ref()
                .filter(|(n, _)| n == name)
                .map(|(_, p)| p.clone())
                .or_else(|| {
                    self.direct
                        .uploaded
                        .as_ref()
                        .filter(|u| u.name == name)
                        .and_then(|u| u.plates.clone())
                });
            let nothing_to_start = plates.as_ref().is_some_and(Vec::is_empty);
            if nothing_to_start {
                ui.add(egui::Label::new(D::NoPlateGcode.tr(lang)).wrap());
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(D::Plate.tr(lang));
                match plates.filter(|p| !p.is_empty()) {
                    Some(plates) => {
                        if !plates.contains(&self.direct.plate) {
                            self.direct.plate = plates[0];
                        }
                        for n in plates {
                            ui.selectable_value(&mut self.direct.plate, n, n.to_string());
                        }
                    }
                    None => {
                        ui.add(egui::DragValue::new(&mut self.direct.plate).range(1..=MAX_PLATE));
                    }
                }
                let start = egui::Button::new(D::StartProject.tr(lang));
                let several = self
                    .direct
                    .uploaded
                    .as_ref()
                    .is_some_and(|u| u.several && u.name == self.direct.project.trim());
                if ui
                    .add_enabled(!nothing_to_start && !several, start)
                    .on_disabled_hover_text(if several {
                        D::SeveralFilaments.tr(lang)
                    } else {
                        D::NoPlateGcode.tr(lang)
                    })
                    .clicked()
                {
                    asked = Some(Order::StartProject {
                        name: self.direct.project.trim().to_string(),
                        plate: self.direct.plate,
                    });
                }
            });
        }
        match asked {
            Some(Order::Stop) => self.stop_all(),
            Some(order) => self.link_ask(order),
            None => {}
        }
    }

    /// What keeps the upload and the camera from being used, if anything: both need the link on, the address, the serial number, the pinned certificate and the access code.
    fn files_problem(&self, lang: Lang) -> Option<String> {
        let has_code = self.direct.kept.as_ref().is_some_and(|(_, k)| *k)
            || self.direct.session_code.is_some();
        // the settings are judged with a made-up code, so the keychain is not asked at every frame
        let settings = self
            .state
            .config
            .bambu
            .camera_target(Some(Secret::new("00000000")));
        match settings {
            Err(p) => Some(p.text(lang)),
            Ok(_) if !has_code => Some(D::NoCode.tr(lang).to_string()),
            Ok(_) => None,
        }
    }

    /// Writing a file of this computer to the printer: a switch of its own, off by default, and a question each time.
    fn link_upload(&mut self, ui: &mut egui::Ui, lang: Lang) {
        ui.separator();
        ui.label(egui::RichText::new(D::UploadTitle.tr(lang)).strong());
        let problem = if self.state.config.bambu.switches.upload {
            self.files_problem(lang)
        } else {
            Some(refusal_text(
                &p3dp_link::bambu_orders::Refusal::SwitchedOff(Group::Upload),
                lang,
            ))
        };
        ui.label(D::UploadPathLabel.tr(lang));
        let width = panels::path_field_width(ui.available_width(), 0.0);
        ui.add(egui::TextEdit::singleline(&mut self.direct.upload_path).desired_width(width));
        let busy = self.direct.upload_job.is_some();
        let path = self.direct.upload_path.trim().to_string();
        let ready = problem.is_none() && !busy && !path.is_empty();
        ui.horizontal_wrapped(|ui| {
            let button = egui::Button::new(D::UploadButton.tr(lang));
            if ui.add_enabled(ready, button).clicked() {
                self.direct.upload_ask = Some(path.clone());
            }
            if busy {
                ui.spinner();
                ui.label(D::Uploading.tr(lang));
            }
        });
        if let Some(why) = problem {
            ui.add(egui::Label::new(egui::RichText::new(why).small()).wrap());
        }
        if let Some(note) = &self.direct.upload_note {
            ui.add(egui::Label::new(note.as_str()).wrap());
        }
        if let Some(plates) = self
            .direct
            .uploaded
            .as_ref()
            .and_then(|u| u.plates.as_ref())
        {
            let told = if plates.is_empty() {
                D::NoPlateGcode.tr(lang).to_string()
            } else {
                let list: Vec<String> = plates.iter().map(u8::to_string).collect();
                crate::i18n::fill(D::PlatesWithGcode.tr(lang), &[&list.join(", ")])
            };
            ui.add(egui::Label::new(told).wrap());
        }
    }

    /// The files on the printer, read when the person asks for it (`bambu_allow_files_read`, off by default). Choosing one only fills in the fields of the orders.
    fn link_files(&mut self, ui: &mut egui::Ui, lang: Lang) {
        ui.separator();
        ui.label(egui::RichText::new(D::FilesTitle.tr(lang)).strong());
        let problem = if self.state.config.bambu.files_read {
            self.files_problem(lang)
        } else {
            Some(D::FilesSwitchedOff.tr(lang).to_string())
        };
        let busy = self.direct.list_job.is_some() || self.direct.plates_job.is_some();
        let ready = problem.is_none() && !busy;
        ui.horizontal_wrapped(|ui| {
            let button = egui::Button::new(D::ReadFiles.tr(lang));
            if ui.add_enabled(ready, button).clicked() {
                let config = self.state.config.bambu.clone();
                let connectors = network_connectors(config.timeout_s);
                self.direct.listed = None;
                self.direct.list_note = None;
                self.direct.list_job = Some(start_list(config, self.link_code(), connectors, lang));
            }
            if busy {
                ui.spinner();
                ui.label(D::ReadingFiles.tr(lang));
            }
        });
        if let Some(why) = problem {
            ui.add(egui::Label::new(egui::RichText::new(why).small()).wrap());
        }
        if let Some(note) = &self.direct.list_note {
            ui.add(egui::Label::new(note.as_str()).wrap());
        }
        let Some(list) = self.direct.listed.clone() else {
            return;
        };
        ui.label(crate::i18n::fill(
            D::FilesListed.tr(lang),
            &[&list.files.len().to_string(), &list.skipped.to_string()],
        ));
        egui::ScrollArea::vertical()
            .id_salt("bambu_files")
            .max_height(160.0)
            .show(ui, |ui| {
                for f in &list.files {
                    let chosen = self.direct.project == f.name || self.direct.file == f.name;
                    let text = format!("{}  ({})", f.name, f.bytes);
                    if ui.selectable_label(chosen, text).clicked() {
                        if f.name.to_ascii_lowercase().ends_with(".3mf") {
                            self.direct.project = f.name.clone();
                        } else {
                            self.direct.file = f.name.clone();
                        }
                    }
                }
            });
        let project = self.direct.project.trim().to_string();
        if list.files.iter().any(|f| f.name == project)
            && project.to_ascii_lowercase().ends_with(".3mf")
        {
            let button = egui::Button::new(D::ReadPlates.tr(lang));
            if ui.add_enabled(ready, button).clicked() {
                let config = self.state.config.bambu.clone();
                let connectors = network_connectors(config.timeout_s);
                let limits = self.state.config.limits.clone();
                self.direct.list_note = None;
                self.direct.plates_job = Some(start_plates(
                    config,
                    project.clone(),
                    self.link_code(),
                    connectors,
                    limits,
                    lang,
                ));
            }
        }
        if let Some((name, plates)) = &self.direct.plates_read {
            let told = if plates.is_empty() {
                D::NoPlateGcode.tr(lang).to_string()
            } else {
                let list: Vec<String> = plates.iter().map(u8::to_string).collect();
                crate::i18n::fill(D::PlatesWithGcode.tr(lang), &[&list.join(", ")])
            };
            ui.add(egui::Label::new(format!("{name}: {told}")).wrap());
        }
    }

    /// One picture of the camera at a time, when the person asks for it.
    fn link_camera(&mut self, ui: &mut egui::Ui, lang: Lang) {
        ui.separator();
        ui.label(egui::RichText::new(D::CameraTitle.tr(lang)).strong());
        let problem = self.files_problem(lang);
        let busy = self.direct.camera_job.is_some();
        ui.horizontal_wrapped(|ui| {
            let button = egui::Button::new(D::TakePicture.tr(lang));
            if ui.add_enabled(problem.is_none() && !busy, button).clicked() {
                let config = self.state.config.bambu.clone();
                let connectors = network_connectors(config.timeout_s);
                self.direct.camera_job =
                    Some(start_picture(config, self.link_code(), connectors, lang));
            }
            if busy {
                ui.spinner();
                ui.label(D::TakingPicture.tr(lang));
            }
        });
        if let Some(why) = problem {
            ui.add(egui::Label::new(egui::RichText::new(why).small()).wrap());
        }
        if let Some(note) = &self.direct.camera_note {
            ui.add(egui::Label::new(note.as_str()).wrap());
        }
        if let Some(texture) = &self.direct.picture {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x.max(1.0)).min(1.0);
            ui.add(egui::Image::new((texture.id(), size * scale)));
        }
    }
}
