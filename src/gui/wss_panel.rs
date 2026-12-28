// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/wss_panel.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The section of the Device tab for the secure link to a Moonraker or OctoPrint printer. Everything that is decided is in `wss_view` and `wss_link`: this file draws it and passes
//! on what the person does. With `wss_link` off it only says so and has no button.

use super::{col, App};
use crate::device;
use crate::i18n::{fill, state_text, Msg};
use crate::wss_view::problem_text;
use crate::wss_words::W;
use eframe::egui;
use std::time::Duration;

impl App {
    pub(super) fn wss_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        if self.wss.poll(lang) {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        egui::CollapsingHeader::new(W::Title.tr(lang))
            .id_salt("sec_wss")
            .show(ui, |ui| self.wss_body(ui));
    }

    fn wss_body(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let dim = col(self.look.dim);
        ui.label(egui::RichText::new(W::Notice.tr(lang)).small().color(dim));
        if let Err(p) = self.state.config.wss.reachable() {
            ui.label(problem_text(p, lang));
            return;
        }
        let address = self.state.config.wss.address();
        ui.label(fill(W::Address.tr(lang), &[&address]));
        let pinned = self.state.config.wss.fingerprint.clone();
        let idle = !self.wss.busy();
        if pinned.is_empty() {
            ui.label(W::NoFingerprint.tr(lang));
        } else {
            ui.label(egui::RichText::new(fill(W::Pinned.tr(lang), &[&pinned])).small());
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(idle, egui::Button::new(W::ShowCertificate.tr(lang)))
                .clicked()
            {
                self.wss.show_certificate(&self.state.config.wss, lang);
            }
            if !pinned.is_empty()
                && ui
                    .add_enabled(idle, egui::Button::new(W::Forget.tr(lang)))
                    .clicked()
            {
                self.wss.forget(&mut self.state.config.wss, lang);
                self.forget_lines(&["wss_fingerprint"]);
            }
        });
        if let Some(shown) = self.wss.shown.clone() {
            let print = shown.fingerprint.to_hex();
            ui.label(fill(W::Shown.tr(lang), &[&shown.address, &print]));
            ui.checkbox(&mut self.wss.compared, W::Compared.tr(lang));
            if ui
                .add_enabled(self.wss.compared, egui::Button::new(W::Remember.tr(lang)))
                .clicked()
            {
                if let Some(value) = self.wss.remember(&mut self.state.config.wss, lang) {
                    if self.config_path.is_some() {
                        self.keep_lines(&[("wss_fingerprint", value)]);
                    } else {
                        self.wss.note = Some(W::ThisRunOnly.tr(lang).to_string());
                    }
                }
            }
        }
        if !pinned.is_empty() {
            ui.label(egui::RichText::new(W::ApiKey.tr(lang)).small());
            ui.add(egui::TextEdit::singleline(&mut self.wss.api_key).password(true));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(idle, egui::Button::new(W::ReadState.tr(lang)))
                    .clicked()
                {
                    self.wss.read_state(&self.state.config.wss, lang);
                }
                if self.wss.following() {
                    if ui.button(W::StopFollowing.tr(lang)).clicked() {
                        self.wss.stop_following();
                    }
                } else if ui
                    .add_enabled(idle, egui::Button::new(W::Follow.tr(lang)))
                    .clicked()
                {
                    self.wss.follow(&self.state.config.wss, lang);
                }
            });
        }
        if self.wss.following() {
            ui.label(W::Following.tr(lang));
        } else if !idle {
            ui.label(W::Working.tr(lang));
        }
        if let Some(st) = &self.wss.state {
            ui.label(
                egui::RichText::new(fill(Msg::State.tr(lang), &[state_text(st.state, lang)]))
                    .strong(),
            );
            for b in device::state_bars(st, lang) {
                self.draw_bar(ui, &b);
            }
        }
        if let Some(note) = &self.wss.note {
            ui.label(egui::RichText::new(note).color(col(self.look.accent)));
        }
    }
}
