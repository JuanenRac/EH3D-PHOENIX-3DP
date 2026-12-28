// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/paneltests.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The panels and the windows of the program drawn with no screen: in every language no word is cut at the sides, no two widgets share an
//! identity, and the whole frame draws with every panel in front. Nothing is sent to any printer or server.

use super::*;
use egui::{Rect, Vec2};
use p3dp_core::mesh::cube;

/// The smallest window of the program, and a usual one.
const SIZES: [Vec2; 2] = [Vec2::new(900.0, 560.0), Vec2::new(1400.0, 800.0)];

/// A window with a part on the bed, sliced, and the made-up printer of the Bambu panels fed with a message.
fn app(lang: Lang) -> App {
    let state = AppState::new(AppConfig::default(), Lang::En).unwrap();
    let mut a = App::new(state, &WindowArgs::default(), None);
    a.add_part("cube", cube(10.0), Vec::new());
    assert!(a.state.select_printer("bambu-lab-p1s"));
    a.slice_blocking();
    a.bambu.start_simulator();
    a.bambu.step();
    a.state.lang = lang;
    a
}

/// A text that was drawn: its words, where it lies and what of it can be seen.
struct Drawn {
    text: String,
    place: Rect,
    room: Rect,
}

/// Draws some frames until the sizes settle and gives back the texts of the last one.
fn settle(ctx: &egui::Context, size: Vec2, draw: &mut dyn FnMut(&mut egui::Ui)) -> Vec<Drawn> {
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let input = || egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    for _ in 0..5 {
        ctx.run_ui(input(), |ui| draw(ui))
            .drop_without_applying_deltas();
    }
    let out = ctx.run_ui(input(), |ui| draw(ui));
    let texts = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if !t.galley.text().trim().is_empty() => Some(Drawn {
                text: t.galley.text().to_string(),
                place: c.shape.visual_bounding_rect(),
                room: c.clip_rect.intersect(screen),
            }),
            _ => None,
        })
        .collect();
    out.drop_without_applying_deltas();
    texts
}

/// What egui itself complains of: two widgets with one identity are painted as a text that starts with a flame.
fn clashes(texts: &[Drawn], at: &str, found: &mut Vec<String>) {
    for t in texts.iter().filter(|t| t.text.starts_with('\u{1f525}')) {
        found.push(format!("{at}: {}", t.text));
    }
}

/// What is cut at a side. A box that holds a path scrolls it by design.
fn cuts(texts: &[Drawn], at: &str, found: &mut Vec<String>) {
    clashes(texts, at, found);
    for t in texts {
        let path = t.text.starts_with('/') || t.text.contains(":\\");
        if !path && (t.place.min.x < t.room.min.x - 1.0 || t.place.max.x > t.room.max.x + 1.0) {
            found.push(format!(
                "{at}: cut '{}' at {:.0}..{:.0} in {:.0}..{:.0}",
                t.text, t.place.min.x, t.place.max.x, t.room.min.x, t.room.max.x
            ));
        }
    }
}

fn report(found: Vec<String>) {
    assert!(
        found.is_empty(),
        "{} faults, the first ones:\n{}",
        found.len(),
        found[..found.len().min(60)].join("\n")
    );
}

/// The panels made of words and boxes; the 3D view and the layers of the plan are canvases and cut their labels at their edges by design.
const WORD_PANELS: [(&str, PanelDraw); 17] = [
    (pid::BAMBU_LINK, App::panel_bambu_link),
    (pid::OBJECTS, App::panel_objects),
    (pid::PRINT_SETTINGS, App::panel_print_settings),
    (pid::MATERIALS, App::panel_materials),
    (pid::GCODE, App::panel_gcode),
    (pid::PRINTER, App::panel_printer),
    (pid::CONSOLE, App::panel_console),
    (pid::DEVICE, App::panel_device),
    (pid::STATUS, App::panel_status),
    (pid::QUEUE, App::panel_queue),
    (pid::PROJECT, App::panel_project),
    (pid::ATTACHMENTS, App::panel_attachments),
    (pid::BAMBU_STATUS, App::panel_bambu_status),
    (pid::BAMBU_TEMPS, App::panel_bambu_temps),
    (pid::BAMBU_PROGRESS, App::panel_bambu_progress),
    (pid::BAMBU_AMS, App::panel_bambu_ams),
    (pid::BAMBU_ERRORS, App::panel_bambu_errors),
];

#[test]
fn no_panel_cuts_a_word_at_the_sides_in_any_language() {
    let mut found = Vec::new();
    for lang in Lang::ALL {
        let mut a = app(lang);
        for width in [300.0, 480.0, 900.0] {
            for (name, panel) in WORD_PANELS {
                let ctx = egui::Context::default();
                let texts = settle(&ctx, Vec2::new(width, 4000.0), &mut |ui| panel(&mut a, ui));
                cuts(&texts, &format!("{lang:?} {width} {name}"), &mut found);
            }
        }
    }
    report(found);
}

#[test]
fn the_windows_of_the_help_and_of_what_is_not_there_yet_cut_nothing() {
    let mut found = Vec::new();
    for lang in Lang::ALL {
        let mut a = app(lang);
        for size in SIZES {
            a.show_help = true;
            let ctx = egui::Context::default();
            let texts = settle(&ctx, size, &mut |ui| a.help_window(ui.ctx()));
            assert!(!texts.is_empty(), "{lang:?} help");
            cuts(&texts, &format!("{lang:?} {} help", size.x), &mut found);
            a.show_help = false;
            a.show_not_yet = true;
            let ctx = egui::Context::default();
            let texts = settle(&ctx, size, &mut |ui| a.not_yet_window(ui.ctx()));
            assert!(!texts.is_empty(), "{lang:?} not yet");
            cuts(&texts, &format!("{lang:?} {} not yet", size.x), &mut found);
            a.show_not_yet = false;
        }
    }
    report(found);
}

#[test]
fn the_whole_frame_draws_every_workspace_with_every_panel_in_front() {
    let mut found = Vec::new();
    let workspaces: Vec<String> = panels::workspaces().into_iter().map(|w| w.name).collect();
    for lang in [Lang::En, Lang::De, Lang::Ja] {
        for size in SIZES {
            let mut shell = Shell::new(app(lang), false);
            let ctx = egui::Context::default();
            for workspace in &workspaces {
                shell
                    .app
                    .borrow_mut()
                    .pending_dock
                    .push(DockAction::SwitchWorkspace(workspace.clone()));
                for panel in pid::ALL {
                    shell
                        .app
                        .borrow_mut()
                        .pending_dock
                        .push(DockAction::ShowPanel(panel.to_string()));
                    let texts = settle(&ctx, size, &mut |ui| shell.draw(ui));
                    clashes(
                        &texts,
                        &format!("{lang:?} {} {workspace} {panel}", size.x),
                        &mut found,
                    );
                }
            }
        }
    }
    report(found);
}
