// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/fleet.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The single view of all the printers in the Device tab: the machines the server lists and the person's own printers that the program reads itself, in one list with one line
//! that counts them. The window only reads here: it gives no order to a printer of the person.

use super::{col, App};
use crate::device;
use crate::fleet_view::{self, FleetStatus};
use crate::i18n::Msg;
use crate::mine_words::W;
use crate::my_printers::{self, Keys};
use eframe::egui;
use std::time::Duration;

impl App {
    pub(super) fn fleet_list(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        if self.mine.poll() {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        let listed = !self.state.config.mine.list.is_empty();
        let mut fleet = if self.server.has_server() {
            self.device.fleet()
        } else {
            Vec::new()
        };
        fleet.extend(my_printers::rows(&self.mine.readings, lang));
        ui.label(
            egui::RichText::new(fleet_view::summary(&fleet, lang))
                .small()
                .color(col(self.look.dim)),
        )
        .on_hover_text(Msg::FleetTitle.tr(lang));
        if listed {
            if !self.state.config.mine.network {
                ui.label(egui::RichText::new(W::NetworkOff.tr(lang)).small());
            } else {
                let label = if self.mine.busy() {
                    W::Reading
                } else {
                    W::Read
                };
                if ui
                    .add_enabled(!self.mine.busy(), egui::Button::new(label.tr(lang)))
                    .on_hover_text(W::Notice.tr(lang))
                    .clicked()
                {
                    self.mine.start(&self.state.config.mine, Keys::system);
                }
            }
        }
        for row in &fleet {
            let own = row.id.starts_with("my:");
            let on = self.device.selected.as_deref() == Some(row.id.as_str());
            let tone = match row.status {
                FleetStatus::Offline => self.look.dim,
                FleetStatus::Latched | FleetStatus::Attention => self.look.danger,
                FleetStatus::Idle => self.look.good,
                FleetStatus::Busy | FleetStatus::Printing(_) => self.look.accent,
            };
            ui.horizontal_wrapped(|ui| {
                if own {
                    ui.label(&row.name).on_hover_text(W::Title.tr(lang));
                } else if ui.selectable_label(on, &row.name).clicked()
                    && self.device.select(&row.id)
                {
                    self.refresh_device();
                }
                ui.label(
                    egui::RichText::new(fleet_view::status_text(row.status, lang))
                        .small()
                        .color(col(tone)),
                );
                if let Some(note) = &row.note {
                    ui.label(egui::RichText::new(note).small());
                }
            });
            if let (Some(f), Some(job)) = (fleet_view::fraction(row.status), &row.job) {
                ui.add(
                    egui::ProgressBar::new(f)
                        .desired_width(device::bar_width(ui.available_width()))
                        .text(job.as_str()),
                );
            }
        }
    }
}
