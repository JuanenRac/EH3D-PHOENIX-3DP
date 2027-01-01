// =============================================================================
// EH3D-PHOENIX-3DP - src/gui.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The window (built with the `gui` feature), laid out like a slicer: a bar on top with the tabs Prepare, Preview, Device and Project, a panel at the left (printer, filament and
//! process), a 3D view in the middle (the bed with its grid, the parts as shaded solids, the standard views), a panel at the right (the parts and their numbers), and a bar at the bottom
//! with the slice, its progress and the estimates. Everything that is decided is in the modules without a window and tested there: the parts and the bed are `objects` and `studio`, the
//! solid look is `shade`, the plan and the layers are `preview`, the machines of the server and the queue are `device`, the settings of the server and the login are `server_ui`
//! (the panel and the badge of `eh3d-view`), the limits of a printer are `limits_ui`, the shortcuts are `keys`, the colours and the layout are `look` and the picture mode is `shot`.
//! This file only draws and passes on what the person does. The part that can be checked without a screen is checked in those modules.

use crate::app_state::{AppState, Status, Tab};
use crate::bambu_view::{self, Panel as BambuPanel, Tone, W as BambuWord};
use crate::bambu_words::D as BambuNote;
use crate::browse::{self, Browser, Want};
use crate::config::AppConfig;
use crate::demo;
use crate::device::{self, DevicePanel, Done};
use crate::device_live::{DeviceLive, EventsSource, LiveKind};
use crate::grab::Grab;
use crate::held::{self, Recipe};
use crate::history::History;
use crate::i18n::{fill, state_text, Lang, Msg};
use crate::keys::{Action, Chord, Scheme, SchemeId};
use crate::limits_ui::{self, LimitsDraft};
use crate::lists::{FilamentFilter, PrinterFilter};
use crate::look::{self, Palette, Theme};
use crate::machine_view;
use crate::multi_job;
use crate::package;
use crate::panels::{self, id as pid, Cmd, LayoutWatch, MenuFacts};
use crate::preflight::{self, Severity};
use crate::preview::PreviewState;
use crate::ribbon;
use crate::sequence_check::{self, SequenceJob, SequenceOutcome};
use crate::server_ui::{self, ServerUi};
use crate::shade::{self, LineKind, ShadedTriangle, StdView};
use crate::shot::{self, ShotRequest, WindowArgs};
use crate::studio::{Estimates, SliceEvent, Studio};
use crate::userkeys;
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Pos2, Stroke};
use eh3d_attachpanel::{AttachPanel, Program};
use eh3d_dock::about::Phoenix;
use eh3d_dock::core::AboutInfo;
use eh3d_dock::gui::{primary_button, Dock};
use eh3d_dock::icons::Icon;
use eh3d_dock::menu::{Chosen, DockAction, Entry, Item, Label, MenuBar, StdAction};
use eh3d_dock::style;
use eh3d_dock::texts::Text8;
use eh3d_dock::tokens::ThemeMode;
use eh3d_printers::Level;
use eh3d_update_notice::{words, Notifier};
use eh3d_view::server_gui;
use p3dp_core::Mesh;
use p3dp_formats::ReadNote;
use p3dp_link::bambu_feed::Evidence;
use p3dp_link::PrinterState;
use p3dp_profiles::filament::{FilamentCatalog, FilamentProfile, Material, Nozzle};
use p3dp_profiles::Technology;
use p3dp_server_bridge::server_model_for;
use p3dp_slicer::{Adhesion, InfillPattern, Kind, Seam, Supports};
use p3dp_viewer::Viewport;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

mod bambu_panel;
mod card;
mod fleet;
mod leave;
#[cfg(test)]
mod paneltests;
mod ribbonui;
mod suite;
mod wss_panel;

/// The width of the stop in the ribbon.
const STOP_WIDTH: f32 = 110.0;

fn col(c: look::Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn col_f(c: [f32; 3]) -> Color32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(b(c[0]), b(c[1]), b(c[2]))
}

fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// The key of egui for the name of a key in a chord.
fn egui_key(name: &str) -> Option<egui::Key> {
    use egui::Key as K;
    Some(match name {
        "A" => K::A,
        "B" => K::B,
        "C" => K::C,
        "D" => K::D,
        "E" => K::E,
        "F" => K::F,
        "G" => K::G,
        "H" => K::H,
        "I" => K::I,
        "J" => K::J,
        "K" => K::K,
        "L" => K::L,
        "M" => K::M,
        "N" => K::N,
        "O" => K::O,
        "P" => K::P,
        "Q" => K::Q,
        "R" => K::R,
        "S" => K::S,
        "T" => K::T,
        "U" => K::U,
        "V" => K::V,
        "W" => K::W,
        "X" => K::X,
        "Y" => K::Y,
        "Z" => K::Z,
        "0" => K::Num0,
        "1" => K::Num1,
        "2" => K::Num2,
        "3" => K::Num3,
        "4" => K::Num4,
        "5" => K::Num5,
        "6" => K::Num6,
        "7" => K::Num7,
        "8" => K::Num8,
        "9" => K::Num9,
        "F1" => K::F1,
        "F2" => K::F2,
        "F3" => K::F3,
        "F4" => K::F4,
        "F5" => K::F5,
        "F6" => K::F6,
        "F7" => K::F7,
        "F8" => K::F8,
        "F9" => K::F9,
        "F10" => K::F10,
        "F11" => K::F11,
        "F12" => K::F12,
        "Up" => K::ArrowUp,
        "Down" => K::ArrowDown,
        "Left" => K::ArrowLeft,
        "Right" => K::ArrowRight,
        "PageUp" => K::PageUp,
        "PageDown" => K::PageDown,
        "Home" => K::Home,
        "End" => K::End,
        "Tab" => K::Tab,
        "Escape" => K::Escape,
        "Enter" => K::Enter,
        "Space" => K::Space,
        "Delete" => K::Delete,
        _ => return None,
    })
}

/// Whether the chord was pressed this frame; the key is taken, so no widget sees it too. A chord with no Ctrl and no Alt is left alone while a text box has the keyboard.
fn pressed(ctx: &egui::Context, chord: &Chord) -> bool {
    let Some(key) = egui_key(&chord.key) else {
        return false;
    };
    if !chord.ctrl && !chord.alt && ctx.egui_wants_keyboard_input() {
        return false;
    }
    let mods = egui::Modifiers {
        alt: chord.alt,
        ctrl: false,
        shift: chord.shift,
        mac_cmd: false,
        command: chord.ctrl,
    };
    ctx.input_mut(|i| i.consume_key(mods, key))
}

/// The name of a standard view in the language.
fn view_msg(v: StdView) -> Msg {
    match v {
        StdView::Corner => Msg::ViewCorner,
        StdView::Top => Msg::ViewTop,
        StdView::Bottom => Msg::ViewBottom,
        StdView::Front => Msg::ViewFront,
        StdView::Back => Msg::ViewBack,
        StdView::Left => Msg::ViewLeft,
        StdView::Right => Msg::ViewRight,
    }
}

/// The stroke of a line of the bed.
fn bed_stroke(kind: LineKind, pal: &Palette) -> Stroke {
    match kind {
        LineKind::Grid => Stroke::new(1.0, col(pal.grid)),
        LineKind::GridMajor => Stroke::new(1.0, col(look::scaled(pal.grid, 1.4))),
        LineKind::Edge => Stroke::new(2.0, col(pal.line)),
        LineKind::Volume => Stroke::new(1.0, alpha(col(pal.dim), 90)),
        LineKind::AxisX => Stroke::new(2.0, Color32::from_rgb(230, 70, 70)),
        LineKind::AxisY => Stroke::new(2.0, Color32::from_rgb(80, 200, 90)),
        LineKind::AxisZ => Stroke::new(2.0, Color32::from_rgb(90, 140, 255)),
    }
}

/// Paints the shaded polygons as meshes (cut in pieces, so none is too large for the graphics card), each one in the colour of its part lit by its light.
fn paint_triangles(
    painter: &egui::Painter,
    origin: Pos2,
    tris: &[ShadedTriangle],
    colour_of: &dyn Fn(u32) -> look::Rgb,
) {
    let mut mesh = egui::epaint::Mesh::default();
    for t in tris {
        let base = colour_of(t.object);
        let first = mesh.vertices.len() as u32;
        // each corner has its own light, so a curved part is filled with a blend and not with flat facets
        for (p, light) in t.p.iter().zip(t.corners) {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: Pos2::new(origin.x + p[0], origin.y + p[1]),
                uv: egui::epaint::WHITE_UV,
                color: col(look::scaled(base, light)),
            });
        }
        mesh.add_triangle(first, first + 1, first + 2);
        if mesh.vertices.len() > 60_000 {
            painter.add(egui::Shape::mesh(std::mem::take(&mut mesh)));
        }
    }
    if !mesh.vertices.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// The width of the slider of the layers beside the preview, in points.
const SLIDER_WIDTH: f32 = 86.0;

/// The picture being taken.
struct ShotState {
    request: ShotRequest,
    frame: u32,
    outcome: Arc<Mutex<Option<Result<(), String>>>>,
}

struct App {
    state: AppState,
    look: Palette,
    config_path: Option<PathBuf>,
    filaments: FilamentCatalog,
    printer_filter: PrinterFilter,
    filament_filter: FilamentFilter,
    filament_id: Option<String>,
    /// The nozzle on the printer is a hardened one, so a filament filled with fibre can be used.
    nozzle_hardened: bool,
    preview: PreviewState,
    studio: Studio,
    device: DevicePanel,
    device_read: bool,
    /// When the machines of the server were last read, for the line that says how old the figures are.
    device_read_at: Option<std::time::Instant>,
    /// What the Device tab follows when it is pushed to: the state of the printer in memory over a WebSocket, or the stream of events of the server.
    live: Option<DeviceLive>,
    /// What the live stream was opened for (the printer, or the address of the server), so that another is opened when it changes.
    live_for: String,
    /// When the last item of the live stream was shown.
    live_at: Option<std::time::Instant>,
    /// Why no live stream could be opened or followed.
    live_error: Option<String>,
    /// Where the stream of events of a server comes from (only a server in memory has one; a real server keeps being read when the person asks).
    events_source: Option<Box<dyn EventsSource>>,
    /// The check of the print order of the parts of the bed, while it runs.
    seq_job: Option<SequenceJob>,
    /// What the last check said, with the places of the parts it was made for (it is dropped when a part moves).
    seq_outcome: Option<(String, Result<SequenceOutcome, String>)>,
    server: ServerUi,
    scheme: Scheme,
    show_help: bool,
    path_text: String,
    save_text: String,
    project_text: String,
    /// The layers to pause before, as they are typed; `None` until the settings are shown, and after other settings are loaded.
    pause_text: Option<String>,
    /// The file the G-code is written to.
    export_text: String,
    /// The project file that was saved last, so saving again replaces it.
    saved_path: Option<String>,
    /// The G-code file that was written last, so exporting again replaces it.
    exported_path: Option<String>,
    /// What the menus asked of the frame (show a panel, switch workspace), done after the frame is drawn.
    pending_dock: Vec<DockAction>,
    /// The list of files, while it is open, and the folder of the last choice.
    browser: Option<Browser>,
    browse_dir: Option<PathBuf>,
    /// The steps of undo and redo of the bed.
    history: History,
    /// The part that is being dragged over the bed.
    grab: Option<Grab>,
    /// Files that were opened or saved, for the list of recent files of the frame.
    recent_added: Vec<String>,
    /// Keep the proportions when one size of a part is typed.
    keep_ratio: bool,
    /// The limits being typed for the printer with this id.
    limits: Option<(String, LimitsDraft)>,
    /// What the last edit of the limits has to say.
    limits_note: Vec<String>,
    /// A standard view asked for, to be applied when the size of the view is known.
    pending_view: Option<StdView>,
    /// The last thing the slice said.
    note: Option<String>,
    /// The starting process that was put over the settings; `None` when they are as typed.
    process: Option<Level>,
    /// The files of the start and end G-code of the person.
    start_text: String,
    end_text: String,
    /// What the plan on view was sliced with.
    sliced_with: Option<Recipe>,
    shot: Option<ShotState>,
    visuals_theme: Option<Theme>,
    /// The project file of the suite (`.eh3d`) the window works on.
    suite: suite::SuiteState,
    /// The panel of the attachments of that project.
    attachments: AttachPanel,
    /// What the panels of the Bambu Lab printer show while there is no direct link: a made-up printer or a capture of messages.
    bambu: bambu_view::Session,
    /// The path of the capture file being typed.
    bambu_path: String,
    /// The direct link to a Bambu Lab printer.
    direct: bambu_panel::LinkUi,
    /// The secure link to a Moonraker or OctoPrint printer.
    wss: crate::wss_view::Session,
    /// The last reading of the person's own printers.
    mine: crate::my_printers::Session,
    /// The window with what does not exist yet.
    show_not_yet: bool,
    /// What became of the last STOP, shown until it is closed.
    stop_state: Option<crate::stop::StopState>,
    /// The stop of the server on its way, with the mark of the client it took.
    server_stop: Option<(u64, crate::stop::ServerStop)>,
    /// The close that was held until the stop on its way was answered.
    close_held: bool,
    /// The question asked before the window closes while a heater is on, and whether it was settled that it closes.
    leave: Option<leave::Leave>,
    leaving: bool,
    /// What waits for the person to say whether the work that is not saved is thrown away.
    discard: Option<leave::Discard>,
    /// The bed as it was when it was last saved as a 3MF project.
    saved_revision: Option<u64>,
    /// The notice of a new version: only in the window a person runs, never in the picture mode.
    notice: Option<Notifier>,
    /// What the notice does is shown after it was turned on, until the person closes it.
    notice_explain: bool,
}

/// What the notice of a new version says about this program.
const THIS_PROGRAM: eh3d_update_notice::App = eh3d_update_notice::App {
    repository: "EH3D-PHOENIX-3DP",
    program: "eh3d-phoenix-3dp",
    version: env!("CARGO_PKG_VERSION"),
};

/// The id of the entry of the menu Tools that turns the notice on or off.
const NOTICE_ENTRY: &str = "tools.update_notice";

/// The menu bar with the switch of the notice at the end of Tools, in the words every program of the suite uses.
fn menu_bar_with_notice(scheme: &Scheme) -> MenuBar<Cmd> {
    let mut bar = panels::menu_bar(scheme);
    let [en, es, de, fr, it, ja, zh, pt] = words::SWITCH;
    // the order of the texts of the frame
    let label = Label::Own(Text8([en, es, it, de, fr, pt, zh, ja]));
    if let Some(menu) = bar.menus.iter_mut().find(|m| m.id == "tools") {
        menu.items.push(Item::Entry(Entry::app(
            NOTICE_ENTRY,
            label,
            Cmd::UpdateNotice,
        )));
    }
    bar
}

/// The language of the shared words for a language of the window.
fn notice_lang(lang: Lang) -> eh3d_i18n::Lang {
    eh3d_i18n::Lang::from_code(lang.code()).unwrap_or(eh3d_i18n::Lang::En)
}

impl App {
    /// Puts the keys of the `key.` lines of the settings on the entries of the menus, and gives the lines that were refused.
    fn apply_entry_keys(&self, bar: &mut MenuBar<Cmd>) -> Vec<userkeys::Refused> {
        let config = &self.state.config;
        let taken = userkeys::taken(&self.scheme, &config.dock_text());
        userkeys::apply(bar, &config.entry_keys, &taken)
    }

    /// Turns the notice of a new version on or off.
    fn turn_notice(&mut self) {
        if let Some(notice) = self.notice.as_mut() {
            let on = !notice.enabled();
            // a settings folder that cannot be written keeps the switch for this run only
            let _ = notice.set_enabled(on);
            self.notice_explain = on;
        }
    }

    /// The line with the new version, when the notice is on and there is one, or with what the notice does when it was just turned on.
    fn notice_strip(&mut self, ui: &mut egui::Ui) {
        let lang = notice_lang(self.lang());
        let Some(notice) = self.notice.as_mut() else {
            return;
        };
        if notice.poll() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        let message = notice.message(lang);
        let explain = self.notice_explain.then(|| words::explain(lang));
        if message.is_none() && explain.is_none() {
            return;
        }
        let mut close = false;
        egui::Panel::bottom("notice_bar").show(ui, |ui| {
            if let Some(text) = &message {
                ui.label(egui::RichText::new(text).strong());
            }
            if let Some(text) = explain {
                ui.horizontal_wrapped(|ui| {
                    ui.label(text);
                    close = ui.small_button("x").clicked();
                });
            }
        });
        if close {
            self.notice_explain = false;
        }
    }

    fn new(mut state: AppState, args: &WindowArgs, shot: Option<ShotState>) -> App {
        let scheme = state
            .config
            .shortcuts()
            .unwrap_or_else(|_| Scheme::of(SchemeId::Family));
        // a picture reaches for no network: the server is the one made in memory, or none
        let mut events_source: Option<Box<dyn EventsSource>> = None;
        let server = if shot.is_some() {
            if args.demo {
                let (ui, source) = demo_server();
                events_source = Some(source);
                ui
            } else {
                ServerUi::new(&p3dp_server_bridge::Settings::default())
            }
        } else {
            ServerUi::new(&state.config.server)
        };
        let volume = state
            .printer()
            .map_or([220.0, 220.0, 250.0], |p| p.volume_mm);
        let mut studio = Studio::new();
        if let Some(mesh) = state.model.take() {
            let name = state.model_name.clone();
            studio.add_model(&name, mesh, volume, &state.config);
        } else if args.demo && shot.is_some() {
            studio.add_model(demo::DEMO_NAME, demo::goblet(), volume, &state.config);
        }
        studio.sync(&mut state);
        let mut attachments =
            AttachPanel::new(Program::new(crate::eh3dfile::BRANCH, crate::VERSION));
        attachments.set_limits(state.config.panel_limits());
        App {
            suite: suite::SuiteState::default(),
            attachments,
            bambu: bambu_view::Session::new(),
            bambu_path: String::new(),
            direct: bambu_panel::LinkUi::default(),
            wss: crate::wss_view::Session::new(),
            mine: crate::my_printers::Session::default(),
            show_not_yet: false,
            stop_state: None,
            server_stop: None,
            close_held: false,
            leave: None,
            leaving: false,
            discard: None,
            saved_revision: None,
            notice: None,
            notice_explain: false,
            look: state.config.theme.palette(),
            config_path: args.config.clone(),
            filaments: FilamentCatalog::builtin().unwrap_or(FilamentCatalog {
                profiles: Vec::new(),
                aliases: Vec::new(),
            }),
            printer_filter: PrinterFilter::default(),
            filament_filter: FilamentFilter::default(),
            filament_id: None,
            nozzle_hardened: false,
            preview: PreviewState::looking_inside(args.peek),
            studio,
            device: {
                let mut device = DevicePanel::with_policy(state.config.queue_policy());
                device.preferred = state.config.server.server_machine.clone();
                device
            },
            device_read: false,
            device_read_at: None,
            live: None,
            live_for: String::new(),
            live_at: None,
            live_error: None,
            events_source,
            seq_job: None,
            seq_outcome: None,
            server,
            scheme,
            show_help: false,
            path_text: String::new(),
            save_text: "project.3mf".to_string(),
            project_text: String::new(),
            pause_text: None,
            export_text: "print.gcode".to_string(),
            saved_path: None,
            exported_path: None,
            pending_dock: Vec::new(),
            browser: None,
            browse_dir: None,
            history: History::default(),
            grab: None,
            recent_added: Vec::new(),
            keep_ratio: true,
            limits: None,
            limits_note: Vec::new(),
            pending_view: None,
            note: None,
            process: None,
            start_text: String::new(),
            end_text: String::new(),
            sliced_with: None,
            shot,
            visuals_theme: None,
            state,
        }
    }

    fn lang(&self) -> Lang {
        self.state.lang
    }

    /// The build volume of the printer that is chosen.
    fn volume(&self) -> [f64; 3] {
        self.state
            .printer()
            .map_or([220.0, 220.0, 250.0], |p| p.volume_mm)
    }

    // ---- what the person does

    fn add_part(&mut self, name: &str, mesh: Mesh, notes: Vec<ReadNote>) {
        let volume = self.volume();
        if self
            .studio
            .add_model(name, mesh, volume, &self.state.config)
            .is_some()
        {
            // the notes of the parts that are already on the bed stay while the bed is not emptied
            let mut kept = self.state.model_notes.clone();
            for note in &notes {
                if !kept.contains(note) {
                    kept.push(*note);
                }
            }
            self.state.set_loaded(name, notes);
            self.state.model_notes = kept;
        } else {
            self.state.status = Status::Problem(format!("{name}: the bed holds all it can"));
        }
        self.studio.sync(&mut self.state);
    }

    fn open_model(&mut self) {
        let path = self.path_text.trim().to_string();
        if crate::suitecore::is_project(Path::new(&path)) {
            self.open_project(Path::new(&path));
            return;
        }
        match self.state.read_model_file_noted(&path) {
            Ok((name, mesh, notes)) => {
                self.add_part(&name, mesh, notes);
                self.recent_added.push(path);
            }
            Err(e) => self.state.status = Status::Problem(e),
        }
    }

    /// Opens the file a person picked in the list of recent files.
    fn open_path(&mut self, path: &str) {
        self.path_text = path.to_string();
        self.state.tab = Tab::Prepare;
        self.open_model();
    }

    /// Open from the menu: a path that is typed is opened; with none, the panel where it is typed is shown and the person is told.
    fn ask_open(&mut self) {
        self.state.tab = Tab::Prepare;
        if self.path_text.trim().is_empty() {
            self.pending_dock
                .push(DockAction::ShowPanel(pid::OBJECTS.to_string()));
            self.note = Some(Msg::OpenTypePath.tr(self.lang()).to_string());
        } else {
            self.open_model();
        }
    }

    /// Save from the menu: the project goes to the file that is typed (and again to the same file, replacing it); `ask` shows the panel where the name is typed first.
    fn ask_save(&mut self, ask: bool) {
        self.state.tab = Tab::Project;
        if ask || self.save_text.trim().is_empty() {
            self.pending_dock
                .push(DockAction::ShowPanel(pid::PROJECT.to_string()));
            self.note = Some(Msg::SaveTypePath.tr(self.lang()).to_string());
            return;
        }
        let path = self.save_text.trim().to_string();
        let replace = self.saved_path.as_deref() == Some(path.as_str());
        if self.state.save_project(&path, replace) {
            self.saved_revision = Some(self.studio.revision());
            self.saved_path = Some(path.clone());
            self.recent_added.push(path);
        }
    }

    /// Writes the G-code of the plan to the file that is typed; an existing file is not replaced unless it is the one this program wrote last.
    fn export_gcode(&mut self) {
        let lang = self.lang();
        let path = self.export_text.trim().to_string();
        if self.preview.plan.is_none() {
            self.state.status = Status::Problem(Msg::NothingToExport.tr(lang).to_string());
            return;
        }
        if self.plan_is_stale() {
            self.state.status = Status::Problem(Msg::PlanStale.tr(lang).to_string());
            return;
        }
        if path.is_empty() {
            self.pending_dock
                .push(DockAction::ShowPanel(pid::PROJECT.to_string()));
            self.note = Some(Msg::ExportPathHint.tr(lang).to_string());
            return;
        }
        if std::path::Path::new(&path).exists()
            && self.exported_path.as_deref() != Some(path.as_str())
        {
            self.state.status = Status::Problem(format!("{path}: the file exists"));
            return;
        }
        // the file written last, changed by another program since, needs a second order
        if self.exported_path.as_deref() == Some(path.as_str()) && self.state.changed_outside(&path)
        {
            return;
        }
        let title = if self.state.model_name.is_empty() {
            "print"
        } else {
            &self.state.model_name
        };
        let written = self
            .preview
            .file_for(&path, title, lang)
            .and_then(|(bytes, told)| package::write_whole(&path, &bytes).map(|()| told));
        match written {
            Ok(told) => {
                self.state.status = Status::Exported(path.clone());
                self.state.outside.remember(Path::new(&path));
                self.exported_path = Some(path);
                self.note = told.map(|m| m.tr(lang).to_string());
            }
            Err(e) => self.state.status = Status::Problem(e),
        }
    }

    /// Whether the bed, the printer or a setting changed since the plan on view was made: such a plan is neither exported nor queued.
    fn plan_is_stale(&self) -> bool {
        self.studio.stale
            || self
                .sliced_with
                .as_ref()
                .is_some_and(|r| *r != self.recipe())
    }

    /// What a slice would be made with now.
    fn recipe(&self) -> Recipe {
        let nozzle = Nozzle {
            diameter_mm: self.preview.config.nozzle_diameter_mm,
            hardened: self.nozzle_hardened,
        };
        Recipe::new(
            self.state.printer().map_or("", |p| p.id.as_str()),
            self.filament_id.as_deref().map(|id| (id, nozzle)),
            &self.preview.config,
            &self.recipe_block(&self.start_text, self.suite.blocks.start.is_some()),
            &self.recipe_block(&self.end_text, self.suite.blocks.end.is_some()),
        )
        .with_multi(self.preview.multi.key())
    }

    /// Reads the start and end G-code of the person into the state of the slice; `false` with the reason when a file cannot be read.
    fn take_user_gcode(&mut self) -> bool {
        match self.slice_blocks() {
            Ok(user) => {
                self.preview.user = user;
                true
            }
            Err(e) => {
                self.state.status = Status::Problem(e);
                false
            }
        }
    }

    /// An empty bed with no project.
    fn new_bed(&mut self) {
        self.studio.clear_all();
        self.preview.forget();
        self.saved_path = None;
        self.saved_revision = None;
        self.suite_forget();
        self.studio.sync(&mut self.state);
        self.state.status = Status::None;
        self.note = None;
    }

    /// What the menus need to know to turn entries on and off.
    fn menu_facts(&self) -> MenuFacts {
        MenuFacts {
            has_parts: !self.studio.plate.is_empty(),
            has_selection: self.studio.plate.selected_object().is_some(),
            several_parts: self.studio.plate.len() > 1,
            slicing: self.studio.is_slicing(),
            has_plan: self.preview.plan.is_some(),
            has_server: self.server.has_server(),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
        }
    }

    /// The parts were put back by undo or redo.
    fn bed_put_back(&mut self) {
        self.studio.left_out = 0;
        self.studio.mark_edited();
    }

    /// Does what an entry of the menus asks.
    fn run_cmd(&mut self, cmd: Cmd, ctx: &egui::Context) {
        // behind the question of a write only the emergency stop is done
        if self.suite.pending.is_some() && cmd != Cmd::EmergencyStop {
            return;
        }
        let volume = self.volume();
        match cmd {
            Cmd::Std(a) => match a {
                StdAction::New => {
                    if self.may_discard(leave::Discard::New) {
                        self.new_bed();
                    }
                }
                StdAction::Open => self.ask_open(),
                StdAction::Save => self.ask_save(false),
                StdAction::SaveAs => self.ask_save(true),
                StdAction::Export => self.export_gcode(),
                StdAction::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                StdAction::Preferences => self.state.tab = Tab::Project,
                StdAction::OnlineHelp => self.show_help = true,
                StdAction::CheckUpdates => {
                    self.note = Some(Msg::UpdatesViaUpdater.tr(self.lang()).to_string());
                }
                StdAction::Undo => {
                    if self.history.undo(&mut self.studio.plate) {
                        self.bed_put_back();
                    }
                }
                StdAction::Redo => {
                    if self.history.redo(&mut self.studio.plate) {
                        self.bed_put_back();
                    }
                }
                StdAction::Cut | StdAction::Copy | StdAction::Paste => {}
            },
            Cmd::Slice => self.slice(),
            Cmd::SendToQueue => self.send_to_queue(),
            Cmd::Refresh => self.refresh_device(),
            Cmd::ResetView => self.run_action(Action::ResetView),
            Cmd::FitView => self.run_action(Action::FitView),
            Cmd::EmergencyStop => self.stop_all(),
            Cmd::LoadDemo => self.load_demo(),
            Cmd::Arrange => self.studio.arrange(volume, &self.state.config),
            Cmd::AutoOrient => {
                self.studio.auto_orient_selected();
            }
            Cmd::Duplicate => {
                self.studio.duplicate_selected(volume, &self.state.config);
            }
            Cmd::Remove => {
                self.studio.remove_selected();
            }
            Cmd::LayerUp => self.preview.step_layer(1),
            Cmd::LayerDown => self.preview.step_layer(-1),
            Cmd::ExportGcode => self.export_gcode(),
            Cmd::SuiteOpen => self.suite_prompt(suite::Ask::Open),
            Cmd::SuiteSave => self.suite_save_entry(),
            Cmd::SuiteSaveAs => self.suite_prompt(suite::Ask::SaveAs),
            Cmd::SuiteImport => self.suite_prompt(suite::Ask::Import),
            Cmd::SuiteTake => self.suite_show_list(suite::SuiteList::Take),
            Cmd::SuiteExtract => self.suite_show_list(suite::SuiteList::Extract),
            Cmd::SuiteBranches => self.suite_show_list(suite::SuiteList::Branches),
            Cmd::UpdateNotice => self.turn_notice(),
        }
    }

    /// Keeps the arrangement of the panels in the settings file, when the person gave one (a picture keeps nothing).
    fn save_layout(&mut self, pairs: &[(String, String)]) {
        self.state.config.set_dock(pairs);
        if self.shot.is_some() {
            return;
        }
        let Some(path) = self.config_path.clone() else {
            return;
        };
        let kept =
            package::rewrite_text(&path, |text| eh3d_dock::config::replace_block(text, pairs));
        if let Err(e) = kept {
            self.state.status = Status::Problem(e);
        }
    }

    /// The machines and the queue are read the first time a panel of the machine is on show.
    fn ensure_device_read(&mut self) {
        if self.server.has_server() && !self.device_read {
            self.refresh_device();
        }
    }

    fn load_demo(&mut self) {
        self.add_part(demo::DEMO_NAME, demo::goblet(), Vec::new());
    }

    /// The nozzle chosen in the window is the one of the settings, the only place it is kept: a project opens with its own, and the slice uses what is shown. The process
    /// that was chosen is applied again, since its line width and layer heights go with the nozzle.
    fn set_nozzle(&mut self, mm: f64) {
        self.preview.config.nozzle_diameter_mm = mm;
        let Some(level) = self.process else {
            return;
        };
        let printer = self.state.printer().map_or(String::new(), |p| p.id.clone());
        if let Err(e) = machine_view::apply_process(&mut self.preview.config, level, &printer, mm) {
            self.process = None;
            self.state.status = Status::Problem(e);
        }
    }

    /// The filament that is chosen, with the nozzle.
    fn chosen_filament(&self) -> Option<(FilamentProfile, Nozzle)> {
        let nozzle = Nozzle {
            diameter_mm: self.preview.config.nozzle_diameter_mm,
            hardened: self.nozzle_hardened,
        };
        self.filament_id
            .as_deref()
            .and_then(|id| self.filaments.find(id))
            .cloned()
            .map(|f| (f, nozzle))
    }

    fn slice(&mut self) {
        let Some(printer) = self.state.printer().cloned() else {
            return;
        };
        let filament = self.chosen_filament();
        if self.studio.is_slicing() || !self.take_user_gcode() {
            return;
        }
        self.sliced_with = Some(self.recipe());
        self.preview.offset_limit_mm = self.state.config.toolset_max_offset_mm;
        if self.studio.start_slice(&self.preview, &printer, filament) {
            self.note = None;
        } else {
            self.state.status = Status::Problem(Msg::NoModel.tr(self.lang()).to_string());
        }
    }

    /// Slices and waits for the end (the picture mode has no time to wait for a frame).
    fn slice_blocking(&mut self) {
        let Some(printer) = self.state.printer().cloned() else {
            return;
        };
        let filament = self.chosen_filament();
        if !self.take_user_gcode() {
            return;
        }
        self.sliced_with = Some(self.recipe());
        self.preview.offset_limit_mm = self.state.config.toolset_max_offset_mm;
        self.studio
            .slice_blocking(&mut self.preview, &printer, filament);
    }

    fn poll_slice(&mut self, ctx: &egui::Context) {
        match self.studio.poll_slice(&mut self.preview) {
            SliceEvent::Idle => {}
            SliceEvent::Running { .. } => ctx.request_repaint(),
            SliceEvent::Finished { ok, seconds } => {
                if ok {
                    self.note = Some(fill(
                        Msg::SliceFinished.tr(self.lang()),
                        &[&format!("{seconds:.1}")],
                    ));
                    self.state.tab = Tab::Preview;
                }
            }
            SliceEvent::Lost => {
                self.preview.error = Some("the slice stopped without an answer".to_string());
            }
        }
        // a change of the printer, the filament, a setting or a block makes the plan on view out of date
        if !self.studio.is_slicing()
            && self.preview.plan.is_some()
            && self
                .sliced_with
                .as_ref()
                .is_some_and(|r| *r != self.recipe())
        {
            self.studio.stale = true;
        }
    }

    fn refresh_device(&mut self) {
        // the client is out with a stop: what was read stays on view
        if self.server.is_lent() {
            return;
        }
        // the age is the one of the last read that worked
        if self.device.refresh(self.server.device_client()) {
            self.device_read_at = Some(std::time::Instant::now());
        }
        self.device_read = true;
    }

    /// Forgets the live stream (the server or the printer changed).
    fn drop_live(&mut self) {
        self.live = None;
        self.live_for.clear();
        self.live_at = None;
        self.live_error = None;
    }

    /// Opens the live stream for what the tab shows: a ticket from the server and its stream of events, or the printer in memory over a WebSocket. A real server has no source of
    /// streams, so nothing is opened and the tab is read when the person asks.
    fn open_live(&mut self) {
        let opened = if self.server.has_server() {
            match (self.events_source.as_deref(), self.server.device_client()) {
                (Some(source), Some(client)) => {
                    DeviceLive::open_server(client, source, LIVE_UPDATES).map_err(|e| e.to_string())
                }
                _ => return,
            }
        } else {
            match self.state.printer() {
                Some(p) => DeviceLive::open_printer(p, LiveKind::Moonraker, LIVE_UPDATES),
                None => return,
            }
        };
        match opened {
            Ok(l) => self.live = Some(l),
            Err(e) => self.live_error = Some(e),
        }
    }

    /// Takes the next thing of the live stream when it is time, and asks for the machines again when an event says that they changed. Called by every panel that shows the machine.
    fn run_live(&mut self, ctx: &egui::Context) {
        let key = if self.server.has_server() {
            format!("server:{}", self.state.config.server.server_address)
        } else {
            format!(
                "printer:{}",
                self.state.printer().map_or("", |p| p.id.as_str())
            )
        };
        if self.live_for != key {
            self.drop_live();
            self.live_for = key;
            self.open_live();
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if !live.has_more() {
            return;
        }
        if self.live_at.is_none_or(|t| t.elapsed() >= LIVE_STEP) {
            live.advance(&mut self.device);
            self.live_at = Some(std::time::Instant::now());
            if self.device.refresh_needed {
                self.refresh_device();
            }
        }
        ctx.request_repaint_after(LIVE_STEP);
    }

    /// The line that says how the tab is kept up to date.
    fn live_line(&self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let dim = col(self.look.dim);
        if let Some(e) = &self.live_error {
            ui.label(
                egui::RichText::new(fill(Msg::Problem.tr(lang), &[e]))
                    .small()
                    .color(col(self.look.danger)),
            );
            return;
        }
        let msg = match &self.live {
            Some(l) if !l.has_more() => Msg::DeviceLiveEnded,
            Some(l) if l.kind == LiveKind::ServerEvents => Msg::DeviceLiveEvents,
            Some(_) => Msg::DeviceLivePushed,
            None if self.server.has_server() => Msg::DeviceLivePolling,
            None => return,
        };
        ui.label(egui::RichText::new(msg.tr(lang)).small().color(dim));
    }

    /// Keeps lines in the settings file the person gave, if one was given (a picture keeps nothing).
    fn keep_lines(&mut self, lines: &[(&str, String)]) {
        if self.shot.is_some() {
            return;
        }
        let Some(path) = self.config_path.clone() else {
            return;
        };
        if let Err(e) = package::rewrite_text(&path, |text| server_ui::merge_lines(text, lines)) {
            self.state.status = Status::Problem(e);
        }
    }

    /// Takes lines out of the settings file the person gave.
    fn forget_lines(&mut self, keys: &[&str]) {
        if self.shot.is_some() {
            return;
        }
        let Some(path) = self.config_path.clone() else {
            return;
        };
        if let Err(e) = package::rewrite_text(&path, |text| server_ui::drop_keys(text, keys)) {
            self.state.status = Status::Problem(e);
        }
    }

    /// Keeps the settings of the window itself.
    fn keep_window_settings(&mut self) {
        let c = &self.state.config;
        let onoff = |b: bool| if b { "on" } else { "off" }.to_string();
        let lines = [
            ("theme", c.theme.name().to_string()),
            ("grid_mm", c.grid_mm.to_string()),
            ("arrange_gap_mm", c.arrange_gap_mm.to_string()),
            ("arrange_on_add", onoff(c.arrange_on_add)),
            ("ui_hints", onoff(c.ui_hints)),
            (
                "canvas",
                if c.canvas_wgpu { "wgpu" } else { "lines" }.to_string(),
            ),
        ];
        self.keep_lines(&lines);
    }

    fn set_theme(&mut self, theme: Theme) {
        self.state.config.theme = theme;
        self.look = theme.palette();
        self.keep_window_settings();
    }

    fn run_action(&mut self, action: Action) {
        match action {
            Action::NextTab => self.state.tab = self.state.tab.next(),
            Action::PreviousTab => self.state.tab = self.state.tab.previous(),
            Action::GoPrepare => self.state.tab = Tab::Prepare,
            Action::GoPreview => self.state.tab = Tab::Preview,
            Action::GoDevice => self.state.tab = Tab::Device,
            Action::GoProject => self.state.tab = Tab::Project,
            Action::ResetView => {
                self.preview.reset_view();
                self.studio.fit_next = true;
            }
            Action::FitView => {
                self.preview.reset_view();
                self.studio.fit_next = true;
                self.studio.fit_bed = true;
            }
            // the rest are entries of the menus, which give the keys their meaning (see `panels::menu_entry_of`)
            _ => {}
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let found: Vec<Action> = self
            .scheme
            .rows()
            .into_iter()
            .filter(|(a, _)| panels::menu_entry_of(*a).is_none())
            .filter_map(|(a, _)| self.scheme.chord(a).map(|c| (a, c.clone())))
            .filter(|(_, c)| pressed(ctx, c))
            .map(|(a, _)| a)
            .collect();
        for a in found {
            self.run_action(a);
        }
    }

    // ---- small pieces

    /// A band of text on the accent colour, wrapped to the width there is.
    fn banner(&self, ui: &mut egui::Ui, text: &str) {
        let width = ui.available_width();
        let lines = look::wrap_lines(text, ((width - 24.0) / 7.5).max(20.0) as usize);
        let height = 12.0 + 16.0 * lines.len() as f32;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, col(self.look.accent));
        let ink = col(look::readable_on(
            self.look.accent,
            self.look.text,
            self.look.background,
        ));
        for (i, line) in lines.iter().enumerate() {
            painter.text(
                Pos2::new(rect.min.x + 10.0, rect.min.y + 6.0 + 16.0 * i as f32),
                egui::Align2::LEFT_TOP,
                line,
                egui::FontId::proportional(13.0),
                ink,
            );
        }
    }

    /// A short explanation that folds away; it is there only when the settings ask for hints.
    fn hint(&self, ui: &mut egui::Ui, id: &str, text: &str) {
        if !self.state.config.ui_hints {
            return;
        }
        egui::CollapsingHeader::new(Msg::HelpTitle.tr(self.lang()))
            .id_salt(id)
            .default_open(false)
            .show(ui, |ui| {
                ui.label(egui::RichText::new(text).small().color(col(self.look.dim)));
            });
    }

    // ---- the bars

    /// The ribbon: the stop first, then the buttons of the view in use. Gives the room kept for the stop and what was asked for.
    fn ribbon_bar(&mut self, ui: &mut egui::Ui) -> ribbonui::Shown {
        let lang = self.lang();
        let menu = self.menu_facts();
        let mut facts = ribbon::Facts {
            view: self.state.tab,
            has_parts: menu.has_parts,
            has_selection: menu.has_selection,
            several_parts: menu.several_parts,
            slicing: menu.slicing,
            has_plan: menu.has_plan,
            has_server: menu.has_server,
            light: self.state.config.theme == Theme::Light,
            ..ribbon::Facts::default()
        };
        self.link_facts(&mut facts);
        ribbonui::show(
            ui,
            &ribbon::groups(&facts),
            lang,
            STOP_WIDTH,
            ribbon::say(&ribbon::W_ALWAYS, lang),
        )
    }

    /// The stop, drawn above everything in the room the ribbon kept for it, so no window and no question covers it. There is no question in front of it.
    fn stop_button(&mut self, ctx: &egui::Context, slot: egui::Rect) {
        let lang = self.lang();
        let ink = col(look::readable_on(
            self.look.danger,
            [255, 255, 255],
            self.look.background,
        ));
        let fill = col(self.look.danger);
        let mut pressed = false;
        egui::Area::new(egui::Id::unique("stop"))
            .order(egui::Order::Tooltip)
            .fixed_pos(slot.min)
            .show(ctx, |ui| {
                let words = egui::RichText::new(ribbon::say(&ribbon::W_STOP, lang))
                    .strong()
                    .size(20.0)
                    .color(ink);
                pressed = ui
                    .add_sized(slot.size(), egui::Button::new(words).fill(fill))
                    .on_hover_text(Msg::EmergencyStop.tr(lang))
                    .clicked();
            });
        if pressed {
            self.stop_all();
        }
    }

    /// Does what a button of the ribbon asks.
    fn run_ribbon(&mut self, act: ribbon::Act, ctx: &egui::Context) {
        match act {
            ribbon::Act::Show(tab) => self.state.tab = tab,
            ribbon::Act::Cmd(cmd) => self.run_cmd(cmd, ctx),
            ribbon::Act::Panel(id) => self
                .pending_dock
                .push(DockAction::ShowPanel(id.to_string())),
            ribbon::Act::Bambu(a) => self.link_ribbon(a),
            ribbon::Act::ToggleTheme => self.set_theme(self.state.config.theme.toggled()),
            ribbon::Act::Help => self.show_help = !self.show_help,
            ribbon::Act::Language(l) => self.state.lang = l,
            ribbon::Act::NotYet => self.show_not_yet = !self.show_not_yet,
        }
    }

    /// What does not exist yet, listed and turned off.
    fn not_yet_window(&mut self, ctx: &egui::Context) {
        if !self.show_not_yet {
            return;
        }
        let lang = self.lang();
        let mut open = true;
        egui::Window::new(ribbon::say(&ribbon::W_NOT_YET_TITLE, lang))
            .open(&mut open)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.add(egui::Label::new(ribbon::say(&ribbon::W_NOT_YET_HINT, lang)).wrap());
                ui.separator();
                for word in &ribbon::NOT_YET {
                    ui.add_enabled(false, egui::Button::new(ribbon::say(word, lang)).wrap());
                }
            });
        self.show_not_yet = open;
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        style::status_bar(ui, "status", |ui| {
            let text = self.state.status.text(lang);
            let color = if self.state.status.is_problem() {
                self.look.danger
            } else {
                self.look.good
            };
            ui.label(egui::RichText::new(text).color(col(color)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.server.refresh();
                let badge = self.server.panel.badge();
                server_gui::link_badge(ui, badge, server_ui::view_lang(lang));
                ui.label(
                    egui::RichText::new(Msg::SimulatorOnly.tr(lang)).color(col(self.look.dim)),
                );
            });
        });
    }

    /// The bar of the slice: the button, the progress while it runs and the estimates after.
    fn slice_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let volume = self.volume();
        egui::Panel::bottom("slice_bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let slicing = self.studio.is_slicing();
                let can = !self.studio.plate.is_empty() && !slicing;
                let button = primary_button(Phoenix::Printer3d, Msg::SliceNow.tr(lang))
                    .min_size(egui::vec2(150.0, 30.0));
                if can && ui.add(button).clicked() {
                    self.slice();
                }
                if slicing {
                    ui.add(
                        egui::ProgressBar::new(self.studio.progress)
                            .desired_width(240.0)
                            .animate(true)
                            .text(Msg::Slicing.tr(lang)),
                    );
                } else if Estimates::pending(
                    !self.studio.plate.is_empty(),
                    slicing,
                    self.preview.plan.is_some(),
                ) {
                    ui.label(
                        egui::RichText::new(Msg::EstimatesPending.tr(lang))
                            .color(col(self.look.dim)),
                    );
                } else if let Some(e) = Estimates::of(&self.preview, &self.state.config) {
                    for (label, value) in e.cells(&self.state.config, lang) {
                        ui.label(egui::RichText::new(label).small().color(col(self.look.dim)));
                        ui.label(egui::RichText::new(value).strong());
                        ui.separator();
                    }
                    if self.studio.stale {
                        ui.label(
                            egui::RichText::new(Msg::StalePlan.tr(lang))
                                .color(col(self.look.accent)),
                        );
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for w in self.studio.warnings(volume) {
                        ui.label(egui::RichText::new(w.text(lang)).color(col(self.look.danger)));
                    }
                    if let Some(n) = &self.note {
                        ui.label(egui::RichText::new(n).color(col(self.look.good)));
                    }
                });
            });
        });
    }

    // ---- the Prepare tab: the left panel

    fn printer_list(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.horizontal(|ui| {
            ui.label(Msg::FilterSearch.tr(lang));
            ui.add(
                egui::TextEdit::singleline(&mut self.printer_filter.search)
                    .hint_text(Msg::SearchHint.tr(lang))
                    .desired_width(140.0),
            );
        });
        ui.horizontal(|ui| {
            ui.label(Msg::FilterTechnology.tr(lang));
            let shown = match self.printer_filter.technology {
                None => Msg::FilterAll.tr(lang),
                Some(Technology::Fdm) => Msg::TechFdm.tr(lang),
                Some(Technology::Msla) => Msg::TechResin.tr(lang),
            };
            egui::ComboBox::from_id_salt("technology")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.printer_filter.technology,
                        None,
                        Msg::FilterAll.tr(lang),
                    );
                    ui.selectable_value(
                        &mut self.printer_filter.technology,
                        Some(Technology::Fdm),
                        Msg::TechFdm.tr(lang),
                    );
                    ui.selectable_value(
                        &mut self.printer_filter.technology,
                        Some(Technology::Msla),
                        Msg::TechResin.tr(lang),
                    );
                });
        });
        // the model on the bed filters the list when it is asked
        let mut fits = self.printer_filter.fits_size_mm.is_some();
        let size = self.state.model.as_ref().and_then(|m| m.size_mm());
        if ui
            .add_enabled(
                size.is_some(),
                egui::Checkbox::new(&mut fits, Msg::FitsYes.tr(lang)),
            )
            .changed()
        {
            self.printer_filter.fits_size_mm = if fits { size } else { None };
        }
        let rows: Vec<(String, String)> = self
            .printer_filter
            .apply(&self.state.catalog)
            .iter()
            .map(|p| (p.id.clone(), p.title()))
            .collect();
        ui.label(
            egui::RichText::new(fill(
                Msg::PrintersShown.tr(lang),
                &[
                    &rows.len().to_string(),
                    &self.state.catalog.len().to_string(),
                ],
            ))
            .color(col(self.look.dim)),
        );
        let mut chosen: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("printers")
            .max_height(170.0)
            .show(ui, |ui| {
                for (id, title) in &rows {
                    let on = *id == self.state.printer_id;
                    if ui.selectable_label(on, title).clicked() {
                        chosen = Some(id.clone());
                    }
                }
            });
        if let Some(id) = chosen {
            if self.state.select_printer(&id) {
                self.studio.fit_next = true;
            }
        }
    }

    /// The limits of the printer that is chosen, to type and keep.
    fn limits_editor(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let Some(printer) = self.state.printer().cloned() else {
            return;
        };
        let Some(current) = LimitsDraft::of(&printer) else {
            return;
        };
        let mut draft = match self.limits.take() {
            Some((id, d)) if id == printer.id => d,
            _ => {
                self.limits_note.clear();
                current
            }
        };
        let mut chamber = draft.chamber_c.unwrap_or(0.0);
        egui::Grid::new("limits_grid")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label(Msg::LimitNozzle.tr(lang));
                ui.add(
                    egui::DragValue::new(&mut draft.nozzle_c)
                        .range(1.0..=600.0)
                        .speed(1.0),
                );
                ui.end_row();
                ui.label(Msg::LimitBed.tr(lang));
                ui.add(
                    egui::DragValue::new(&mut draft.bed_c)
                        .range(1.0..=200.0)
                        .speed(1.0),
                );
                ui.end_row();
                ui.label(Msg::LimitChamber.tr(lang));
                ui.add(
                    egui::DragValue::new(&mut chamber)
                        .range(0.0..=200.0)
                        .speed(1.0),
                );
                ui.end_row();
            });
        draft.chamber_c = if chamber > 0.0 { Some(chamber) } else { None };
        if self.state.limits_are_mine() {
            ui.label(
                egui::RichText::new(Msg::LimitsMine.tr(lang))
                    .small()
                    .color(col(self.look.accent)),
            );
        }
        ui.horizontal(|ui| {
            if ui.button(Msg::ApplyLimits.tr(lang)).clicked() {
                match self.state.set_printer_limits(&draft) {
                    Ok(warnings) => {
                        self.limits_note = warnings.iter().map(|w| w.text(lang)).collect();
                        // with no settings file there is nowhere to keep them
                        let kept = if self.config_path.is_some() {
                            Msg::LimitsSaved
                        } else {
                            Msg::SessionOnly
                        };
                        self.limits_note.push(kept.tr(lang).to_string());
                        let lines: Vec<(String, String)> =
                            limits_ui::override_lines(&self.state.config);
                        let refs: Vec<(&str, String)> =
                            lines.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                        self.keep_lines(&refs);
                    }
                    Err(e) => self.limits_note = vec![e],
                }
            }
            if ui.button(Msg::BackToCatalog.tr(lang)).clicked() && self.state.reset_printer_limits()
            {
                let key = format!("{}{}", crate::config::LIMITS_KEY_PREFIX, printer.id);
                self.forget_lines(&[key.as_str()]);
                self.limits_note.clear();
                draft = self
                    .state
                    .printer()
                    .and_then(LimitsDraft::of)
                    .unwrap_or(current);
            }
        });
        for n in &self.limits_note {
            ui.label(egui::RichText::new(n).small().color(col(self.look.dim)));
        }
        self.limits = Some((printer.id.clone(), draft));
    }

    fn filament_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.add(
            egui::TextEdit::singleline(&mut self.filament_filter.search)
                .hint_text(Msg::FilamentSearchHint.tr(lang))
                .desired_width(panels::path_field_width(ui.available_width(), 0.0)),
        );
        ui.horizontal(|ui| {
            ui.label(Msg::FilamentMaterial.tr(lang));
            let shown = self
                .filament_filter
                .material
                .map_or(Msg::FilterAll.tr(lang).to_string(), |m| {
                    m.as_str().to_uppercase()
                });
            egui::ComboBox::from_id_salt("material")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.filament_filter.material,
                        None,
                        Msg::FilterAll.tr(lang),
                    );
                    for m in Material::ALL {
                        ui.selectable_value(
                            &mut self.filament_filter.material,
                            Some(m),
                            m.as_str().to_uppercase(),
                        );
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label(Msg::FilamentMaker.tr(lang));
            let makers: Vec<String> = self
                .filaments
                .manufacturers()
                .iter()
                .map(|m| (*m).to_string())
                .collect();
            let shown = self
                .filament_filter
                .manufacturer
                .clone()
                .unwrap_or_else(|| Msg::FilterAll.tr(lang).to_string());
            egui::ComboBox::from_id_salt("maker")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.filament_filter.manufacturer,
                        None,
                        Msg::FilterAll.tr(lang),
                    );
                    for m in makers {
                        ui.selectable_value(
                            &mut self.filament_filter.manufacturer,
                            Some(m.clone()),
                            m,
                        );
                    }
                });
            if self.filament_filter.is_active() && ui.small_button("x").clicked() {
                self.filament_filter = FilamentFilter::default();
            }
        });
        ui.checkbox(&mut self.nozzle_hardened, Msg::NozzleHardened.tr(lang));
        let nozzle = Nozzle {
            diameter_mm: self.preview.config.nozzle_diameter_mm,
            hardened: self.nozzle_hardened,
        };
        // the filter follows the nozzle when it is changed
        if self.filament_filter.compatible_with.is_some() {
            self.filament_filter.compatible_with = Some(nozzle);
        }
        let mut only = self.filament_filter.compatible_with.is_some();
        if ui
            .checkbox(&mut only, Msg::FilamentCompatible.tr(lang))
            .changed()
        {
            self.filament_filter.compatible_with = if only { Some(nozzle) } else { None };
        }
        if let Some(p) = self.state.printer() {
            let nozzles = p.nozzles_mm.clone();
            if !nozzles.is_empty() {
                let now = self.preview.config.nozzle_diameter_mm;
                let mut chosen = now;
                ui.horizontal(|ui| {
                    ui.label(Msg::Nozzle.tr(lang));
                    egui::ComboBox::from_id_salt("nozzle")
                        .selected_text(format!("{now} mm"))
                        .show_ui(ui, |ui| {
                            for n in &nozzles {
                                ui.selectable_value(&mut chosen, *n, format!("{n} mm"));
                            }
                        });
                });
                if chosen != now {
                    self.set_nozzle(chosen);
                }
                if !nozzles.iter().any(|n| (n - chosen).abs() < 1e-9) {
                    let told = fill(Msg::FitNozzle.tr(lang), &[&chosen.to_string()]);
                    ui.label(egui::RichText::new(told).color(col(self.look.danger)));
                }
            }
        }
        let printer = self.state.printer().cloned();
        let rows: Vec<(String, String)> = self
            .filament_filter
            .apply(&self.filaments, printer.as_ref())
            .iter()
            .map(|r| (r.profile.id.clone(), r.profile.name.clone()))
            .collect();
        ui.label(
            egui::RichText::new(fill(
                Msg::FilamentsShown.tr(lang),
                &[&rows.len().to_string(), &self.filaments.len().to_string()],
            ))
            .small()
            .color(col(self.look.dim)),
        );
        // hundreds of filaments: only the rows in view are made
        let row_height = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical()
            .id_salt("filaments")
            .max_height(row_height * 9.0)
            .show_rows(ui, row_height, rows.len(), |ui, range| {
                for (id, name) in &rows[range] {
                    let on = self.filament_id.as_deref() == Some(id.as_str());
                    if ui.selectable_label(on, name).clicked() {
                        self.filament_id = if on { None } else { Some(id.clone()) };
                    }
                }
            });
        if self.filament_id.is_none() {
            ui.label(
                egui::RichText::new(Msg::NoFilamentChosen.tr(lang))
                    .small()
                    .color(col(self.look.dim)),
            );
        }
    }

    /// The starting process: choosing one puts its figures over the settings, where they can still be changed.
    fn process_choice(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let words = |level: Option<Level>| {
            match level {
                None => Msg::ProcessAsTyped,
                Some(Level::Draft) => Msg::ProcessDraft,
                Some(Level::Standard) => Msg::ProcessStandard,
                Some(Level::Fine) => Msg::ProcessFine,
                Some(Level::Strong) => Msg::ProcessStrong,
            }
            .tr(lang)
        };
        let mut chosen = self.process;
        ui.horizontal(|ui| {
            ui.label(Msg::LblProcess.tr(lang));
            egui::ComboBox::from_id_salt("process_level")
                .selected_text(words(chosen))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, words(None));
                    for level in Level::ALL {
                        ui.selectable_value(&mut chosen, Some(level), words(Some(level)));
                    }
                });
        });
        if chosen == self.process {
            return;
        }
        let Some(level) = chosen else {
            self.process = None;
            return;
        };
        let printer = self.state.printer().map_or(String::new(), |p| p.id.clone());
        let nozzle_mm = self.preview.config.nozzle_diameter_mm;
        match machine_view::apply_process(&mut self.preview.config, level, &printer, nozzle_mm) {
            Ok(()) => self.process = chosen,
            Err(e) => self.state.status = Status::Problem(e),
        }
    }

    /// What the slice took from the filament, what was held to the printer and why a slice was refused.
    fn held_section(&self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.label(egui::RichText::new(Msg::HeldTitle.tr(lang)).strong());
        if self.preview.refused.is_empty() && self.preview.notes.is_empty() {
            ui.label(
                egui::RichText::new(Msg::HeldNothing.tr(lang))
                    .small()
                    .color(col(self.look.dim)),
            );
        }
        for n in &self.preview.refused {
            ui.label(egui::RichText::new(n.text(lang)).color(col(self.look.danger)));
        }
        // after a refusal the notes are the ones of the plan that stays on view
        for n in &self.preview.notes {
            ui.label(egui::RichText::new(n.text(lang)).small());
        }
    }

    /// The finer settings of the quality of a print. Each one is a key of the settings file too; a value that does not go with the others is refused when slicing.
    fn quality_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        if self.pause_text.is_none() {
            self.pause_text = Some(if self.preview.config.pause_at_layers.is_empty() {
                String::new()
            } else {
                self.preview
                    .config
                    .value_of("pause_at_layers")
                    .unwrap_or_default()
            });
        }
        let c = &mut self.preview.config;
        for (flag, label) in [
            (&mut c.external_perimeters_first, Msg::QualityOuterFirst),
            (&mut c.retract_only_crossing, Msg::QualityCrossing),
            (&mut c.progress_marks, Msg::QualityMarks),
        ] {
            ui.checkbox(flag, label.tr(lang));
        }
        // the name on a line of its own and the number under it, so a long name fits a narrow panel
        let number = |ui: &mut egui::Ui, label: Msg, value: &mut f64, max: f64, unit: &str| {
            ui.add(egui::Label::new(label.tr(lang)).wrap());
            ui.add(
                egui::DragValue::new(value)
                    .range(0.0..=max)
                    .speed(max / 500.0)
                    .suffix(unit),
            );
        };
        number(
            ui,
            Msg::QualityOverhang,
            &mut c.overhang_speed_mm_s,
            200.0,
            " mm/s",
        );
        number(
            ui,
            Msg::QualityOverlap,
            &mut c.infill_overlap_percent,
            50.0,
            " %",
        );
        number(ui, Msg::QualityWipe, &mut c.wipe_mm, 10.0, " mm");
        number(
            ui,
            Msg::QualitySkirt,
            &mut c.skirt_min_length_mm,
            10_000.0,
            " mm",
        );
        number(
            ui,
            Msg::QualityFirstNozzle,
            &mut c.first_layer_nozzle_c,
            500.0,
            " C",
        );
        number(
            ui,
            Msg::QualityFirstBed,
            &mut c.first_layer_bed_c,
            200.0,
            " C",
        );
        ui.add(egui::Label::new(Msg::QualityInterface.tr(lang)).wrap());
        ui.add(egui::DragValue::new(&mut c.support_interface_layers).range(0..=10));
        ui.add(egui::Label::new(Msg::QualityPauses.tr(lang)).wrap());
        if let Some(text) = &mut self.pause_text {
            let width = panels::path_field_width(ui.available_width(), 0.0);
            ui.add(egui::TextEdit::singleline(text).desired_width(width));
            // the text is taken as a whole or not at all: while it is being typed the last good list stays
            let mut next = c.clone();
            if next.set("pause_at_layers", text).is_ok() {
                c.pause_at_layers = next.pause_at_layers;
            } else {
                ui.add(egui::Label::new(Msg::QualityPausesBad.tr(lang)).wrap());
            }
        }
    }

    fn slice_options(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        self.process_choice(ui);
        let c = &mut self.preview.config;
        egui::Grid::new("process_grid")
            .num_columns(2)
            .spacing(egui::vec2(10.0, 6.0))
            .show(ui, |ui| {
                ui.label(Msg::PanelLayers.tr(lang));
                ui.add(
                    egui::DragValue::new(&mut c.layer_height_mm)
                        .range(0.05..=1.0)
                        .speed(0.01)
                        .suffix(" mm"),
                );
                ui.end_row();
                ui.label(Msg::KindPerimeters.tr(lang));
                ui.add(egui::DragValue::new(&mut c.perimeters).range(1..=10));
                ui.end_row();
                ui.label(Msg::PanelInfill.tr(lang));
                ui.add(
                    egui::DragValue::new(&mut c.infill_percent)
                        .range(0.0..=100.0)
                        .suffix(" %"),
                );
                ui.end_row();
                let patterns = [
                    (InfillPattern::Rectilinear, Msg::PatternRectilinear),
                    (InfillPattern::Grid, Msg::PatternGrid),
                    (InfillPattern::Gyroid, Msg::PatternGyroid),
                ];
                let shown = patterns
                    .iter()
                    .find(|(p, _)| *p == c.infill_pattern)
                    .map_or("", |(_, m)| m.tr(lang));
                ui.label("");
                egui::ComboBox::from_id_salt("pattern")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (p, m) in patterns {
                            ui.selectable_value(&mut c.infill_pattern, p, m.tr(lang));
                        }
                    });
                ui.end_row();
                ui.label(Msg::PanelSupports.tr(lang));
                let names = [
                    (Supports::Off, Msg::SupportsOff),
                    (Supports::BuildPlate, Msg::SupportsBed),
                    (Supports::Everywhere, Msg::SupportsEverywhere),
                ];
                let shown = names
                    .iter()
                    .find(|(p, _)| *p == c.supports)
                    .map_or("", |(_, m)| m.tr(lang));
                egui::ComboBox::from_id_salt("supports")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (p, m) in names {
                            ui.selectable_value(&mut c.supports, p, m.tr(lang));
                        }
                    });
                ui.end_row();
                ui.label(Msg::PanelSeam.tr(lang));
                let seams = [
                    (Seam::Nearest, Msg::SeamNearest),
                    (Seam::Aligned, Msg::SeamAligned),
                    (Seam::Rear, Msg::SeamRear),
                    (Seam::Corner, Msg::SeamCorner),
                ];
                let shown = seams
                    .iter()
                    .find(|(p, _)| *p == c.seam)
                    .map_or("", |(_, m)| m.tr(lang));
                egui::ComboBox::from_id_salt("seam")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (p, m) in seams {
                            ui.selectable_value(&mut c.seam, p, m.tr(lang));
                        }
                    });
                ui.end_row();
                ui.label("");
                let mut with_adhesion = c.adhesion != Adhesion::None;
                if ui
                    .checkbox(&mut with_adhesion, Msg::KindAdhesion.tr(lang))
                    .changed()
                {
                    c.adhesion = if with_adhesion {
                        Adhesion::Brim
                    } else {
                        Adhesion::None
                    };
                }
                ui.end_row();
            });
        for (label, want) in [
            (Msg::LblStartGcode, Want::StartGcode),
            (Msg::LblEndGcode, Want::EndGcode),
        ] {
            ui.label(label.tr(lang));
            let width = panels::path_field_width(ui.available_width(), 0.0);
            ui.add(egui::TextEdit::singleline(self.browse_field(want)).desired_width(width));
            self.browse_button(ui, want);
        }
        egui::CollapsingHeader::new(Msg::QualityTitle.tr(lang))
            .id_salt("quality")
            .show(ui, |ui| self.quality_section(ui));
        self.project_blocks_section(ui);
        if let Some(e) = &self.preview.error {
            ui.label(
                egui::RichText::new(fill(Msg::Problem.tr(lang), &[e])).color(col(self.look.danger)),
            );
        }
        ui.separator();
        self.held_section(ui);
    }

    // ---- the panels of the window: each one is drawn by the frame in the place the person put it

    /// A panel that scrolls when it is short of room.
    fn scrolled(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        body: impl FnOnce(&mut App, &mut egui::Ui),
    ) {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .show(ui, |ui| body(self, ui));
    }

    /// A panel on the ground of the 3D views with a margin: the pages of the machine and of the project.
    fn page(&mut self, ui: &mut egui::Ui, body: impl FnOnce(&mut App, &mut egui::Ui)) {
        let ground = egui::Frame::NONE
            .fill(col(self.look.panel))
            .inner_margin(egui::Margin::same(12));
        ground.show(ui, |ui| {
            // the page takes the whole panel, so its ground has no gap under it
            ui.set_min_size(ui.available_size());
            body(self, ui);
        });
    }

    fn panel_view3d(&mut self, ui: &mut egui::Ui) {
        self.scene_view(ui);
    }

    fn panel_objects(&mut self, ui: &mut egui::Ui) {
        self.scrolled(ui, "objects_scroll", |a, ui| a.objects_panel(ui));
    }

    fn panel_print_settings(&mut self, ui: &mut egui::Ui) {
        self.scrolled(ui, "settings_scroll", |a, ui| {
            let lang = a.lang();
            a.hint(ui, "hint_prepare", Msg::HintPrepare.tr(lang));
            a.slice_options(ui);
        });
    }

    fn panel_materials(&mut self, ui: &mut egui::Ui) {
        self.scrolled(ui, "materials_scroll", |a, ui| {
            a.filament_section(ui);
            a.multi_section(ui);
        });
    }

    /// Several materials in one print: the tools, the changes, the purge tower and the offsets of the heads, as the same words the command line takes. Nothing happens while the
    /// tools are empty.
    fn multi_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        // a header does not wrap its title by itself: it is laid out here, so on a narrow panel it takes two lines instead of being cut
        let title = egui::WidgetText::from(Msg::MultiTitle.tr(lang)).into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            ui.available_width() - ui.spacing().indent,
            egui::TextStyle::Button,
        );
        egui::CollapsingHeader::new(title)
            .id_salt("multi_materials")
            .default_open(self.preview.multi.is_on())
            .show(ui, |ui| {
                let width = panels::path_field_width(ui.available_width(), 0.0);
                let m = &mut self.preview.multi;
                for (text, hint) in [
                    (&mut m.tools, Msg::MultiToolsHint),
                    (&mut m.changes, Msg::MultiChangesHint),
                    (&mut m.settings_pairs, Msg::MultiSettingsHint),
                    (&mut m.offsets, Msg::MultiOffsetsHint),
                    (&mut m.paint, Msg::MultiPaintHint),
                ] {
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .hint_text(hint.tr(lang))
                            .desired_width(width),
                    );
                }
                self.browse_button(ui, Want::Paint);
                // what the changes of the plan on view came to: the purge asked and laid, and what each tool prints
                if let Some(report) = &self.preview.multi_report {
                    ui.add_space(4.0);
                    for line in multi_job::report_lines(report, &self.preview.tools, lang) {
                        ui.label(egui::RichText::new(line).small().color(col(self.look.dim)));
                    }
                }
            });
    }

    /// The layers of the plan, with the slider of the layers on the right.
    fn panel_preview(&mut self, ui: &mut egui::Ui) {
        let r = ui.available_rect_before_wrap();
        let (centre, slider) =
            panels::split_right([r.min.x, r.min.y, r.max.x, r.max.y], SLIDER_WIDTH);
        let rect =
            |a: [f32; 4]| egui::Rect::from_min_max(Pos2::new(a[0], a[1]), Pos2::new(a[2], a[3]));
        let (centre, slider) = (rect(centre), rect(slider));
        ui.scope_builder(egui::UiBuilder::new().max_rect(slider), |ui| {
            self.layer_slider(ui);
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(centre), |ui| {
            self.preview_centre(ui);
        });
    }

    fn panel_gcode(&mut self, ui: &mut egui::Ui) {
        self.scrolled(ui, "gcode_scroll", |a, ui| a.preview_left(ui));
    }

    fn panel_printer(&mut self, ui: &mut egui::Ui) {
        self.scrolled(ui, "printer_scroll", |a, ui| a.printer_section(ui));
    }

    fn panel_device(&mut self, ui: &mut egui::Ui) {
        self.scrolled(ui, "device_scroll", |a, ui| a.device_left(ui));
    }

    fn panel_status(&mut self, ui: &mut egui::Ui) {
        self.ensure_device_read();
        self.page(ui, |a, ui| a.device_centre(ui));
    }

    fn panel_bambu_status(&mut self, ui: &mut egui::Ui) {
        self.panel_bambu(ui, BambuPanel::Status);
    }

    fn panel_bambu_temps(&mut self, ui: &mut egui::Ui) {
        self.panel_bambu(ui, BambuPanel::Temperatures);
    }

    fn panel_bambu_progress(&mut self, ui: &mut egui::Ui) {
        self.panel_bambu(ui, BambuPanel::Progress);
    }

    fn panel_bambu_ams(&mut self, ui: &mut egui::Ui) {
        self.panel_bambu(ui, BambuPanel::Ams);
    }

    fn panel_bambu_errors(&mut self, ui: &mut egui::Ui) {
        self.panel_bambu(ui, BambuPanel::Errors);
    }

    /// The colour of a line of the Bambu panels.
    fn tone_color(&self, tone: Tone) -> Color32 {
        match tone {
            Tone::Normal => col(self.look.text),
            Tone::Dim => col(self.look.dim),
            Tone::Good => col(self.look.good),
            Tone::Warn => Color32::from_rgb(230, 170, 50),
            Tone::Bad => col(self.look.danger),
        }
    }

    /// One of the five panels of the Bambu Lab printer: the lines of its view, read only. The first one also has what feeds them: a made-up printer and a capture file.
    fn panel_bambu(&mut self, ui: &mut egui::Ui, which: BambuPanel) {
        self.page(ui, |a, ui| {
            egui::ScrollArea::vertical()
                .id_salt(panels::bambu_panel_id(which))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let lang = a.lang();
                    // with a direct link open the panels show the printer; without it, the made-up one or the capture
                    let linked = a.direct.link.as_ref().map(|l| l.snapshot().state);
                    let lines = match &linked {
                        Some(state) => {
                            a.banner(ui, BambuNote::Notice.tr(lang));
                            ui.add_space(6.0);
                            bambu_view::lines(which, state, Some(Evidence::Printer), lang)
                        }
                        None => {
                            a.banner(ui, BambuWord::ReadOnly.tr(lang));
                            ui.add_space(6.0);
                            if which == BambuPanel::Status {
                                a.bambu_controls(ui);
                            }
                            bambu_view::lines(which, &a.bambu.state, a.bambu.source, lang)
                        }
                    };
                    for l in lines {
                        let text = egui::RichText::new(l.text).color(a.tone_color(l.tone));
                        ui.add(egui::Label::new(text).wrap());
                    }
                });
        });
    }

    /// The buttons that feed the Bambu panels: the next message of the made-up printer, starting it again, and the capture file.
    fn bambu_controls(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.horizontal_wrapped(|ui| {
            if ui.button(BambuWord::BtnStep.tr(lang)).clicked() {
                self.bambu.step();
            }
            if ui.button(BambuWord::BtnRestart.tr(lang)).clicked() {
                self.bambu.start_simulator();
            }
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.bambu_path)
                    .hint_text(BambuWord::HintCapturePath.tr(lang))
                    .desired_width(panels::path_field_width(ui.available_width(), 110.0)),
            );
            if ui.button(BambuWord::BtnCapture.tr(lang)).clicked() {
                let path = self.bambu_path.trim().to_string();
                self.bambu.read_capture(&path);
            }
        });
        if let Some(note) = &self.bambu.note {
            ui.label(egui::RichText::new(note.text(lang)).color(col(self.look.dim)));
        }
        ui.add_space(6.0);
    }

    fn panel_queue(&mut self, ui: &mut egui::Ui) {
        self.ensure_device_read();
        self.scrolled(ui, "queue_scroll", |a, ui| a.queue_section(ui));
    }

    fn panel_project(&mut self, ui: &mut egui::Ui) {
        self.page(ui, |a, ui| {
            egui::ScrollArea::vertical()
                .id_salt("project")
                .auto_shrink([false, false])
                .show(ui, |ui| a.project_tab(ui));
        });
    }

    /// The attachments of the project of the suite, with their viewer.
    fn panel_attachments(&mut self, ui: &mut egui::Ui) {
        let code = self.lang().code();
        let project = self.suite.file.clone();
        if self.attachments.show(ui, project.as_deref(), code) {
            self.suite_refresh();
        }
    }

    /// Files dropped on the window: the panel of the attachments takes its own, the models and the projects of the suite are opened.
    fn take_dropped(&mut self, ctx: &egui::Context) {
        let opens = |path: &Path| {
            let name = path.to_string_lossy().to_lowercase();
            crate::suitecore::is_project(path) || crate::eh3dfile::is_model(&name)
        };
        for path in self.attachments.take_drop(ctx, opens) {
            if opens(&path) {
                self.open_path(&path.to_string_lossy());
            }
        }
    }

    /// What the program has to say: how the last thing went, the warnings of the bed and of the slice, and the advice of the filament.
    fn panel_console(&mut self, ui: &mut egui::Ui) {
        self.scrolled(ui, "console_scroll", |a, ui| a.console_lines(ui));
    }

    /// What to look at before printing, for the filament that is chosen; `None` when none is chosen or it is not in the database of the suite.
    fn preflight_findings(&self) -> Option<Vec<preflight::Finding>> {
        let (profile, nozzle) = self.chosen_filament()?;
        let record = preflight::record(&profile.id)?;
        let (config, temps_set) = match &self.preview.plan {
            Some(plan) => (plan.config.clone(), true),
            None => (self.preview.config.clone(), false),
        };
        let chamber = self
            .state
            .printer()
            .and_then(|p| p.limits)
            .is_some_and(|l| l.chamber_c.is_some());
        Some(preflight::check(
            record,
            &config,
            temps_set,
            nozzle.hardened,
            chamber,
        ))
    }

    fn console_lines(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let volume = self.volume();
        let text = self.state.status.text(lang);
        if !text.is_empty() {
            let color = if self.state.status.is_problem() {
                self.look.danger
            } else {
                self.look.good
            };
            ui.label(egui::RichText::new(text).color(col(color)));
        }
        if let Some(n) = &self.note {
            ui.label(egui::RichText::new(n).color(col(self.look.good)));
        }
        if let Some(e) = &self.preview.error {
            ui.label(
                egui::RichText::new(fill(Msg::Problem.tr(lang), &[e])).color(col(self.look.danger)),
            );
        }
        for w in self.studio.warnings(volume) {
            ui.label(egui::RichText::new(w.text(lang)).color(col(self.look.danger)));
        }
        for note in self.preview.slice_notes(lang) {
            ui.label(egui::RichText::new(note).color(col(self.look.danger)));
        }
        ui.separator();
        ui.label(egui::RichText::new(Msg::PfTitle.tr(lang)).strong());
        match self.preflight_findings() {
            Some(found) if found.is_empty() => {
                ui.label(egui::RichText::new(Msg::PfClear.tr(lang)).color(col(self.look.good)));
            }
            Some(found) => {
                for f in found {
                    let color = match f.severity() {
                        Severity::Warning => self.look.danger,
                        Severity::Advice => self.look.accent,
                    };
                    ui.label(egui::RichText::new(f.text(lang)).color(col(color)));
                }
            }
            None => {
                if self.filament_id.is_none() {
                    ui.label(
                        egui::RichText::new(Msg::PfNoFilament.tr(lang)).color(col(self.look.dim)),
                    );
                }
            }
        }
        ui.separator();
        ui.label(
            egui::RichText::new(Msg::Safety.tr(lang))
                .small()
                .color(col(self.look.dim)),
        );
    }

    /// The printer: the list, what is known of it and the temperature limits.
    fn printer_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        self.printer_list(ui);
        ui.separator();
        for line in self.state.printer_report() {
            ui.label(egui::RichText::new(line).color(col(self.look.dim)));
        }
        let v = self.volume();
        ui.label(fill(
            Msg::BedSize.tr(lang),
            &[
                &format!("{:.0}", v[0]),
                &format!("{:.0}", v[1]),
                &format!("{:.0}", v[2]),
            ],
        ));
        egui::CollapsingHeader::new(Msg::PanelLimits.tr(lang))
            .id_salt("sec_limits")
            .default_open(false)
            .show(ui, |ui| self.limits_editor(ui));
    }

    // ---- the Prepare tab: the right panel

    /// The check of the print order: with two parts or more on the bed, a button that slices each part where it stands and puts the head and the gantry against the parts already
    /// finished; what it says stays until a part moves.
    fn sequence_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let places = format!("{:?}", self.studio.boxes());
        if let Some(answer) = self.seq_job.as_ref().and_then(SequenceJob::poll) {
            self.seq_job = None;
            self.seq_outcome = Some((places.clone(), answer));
        }
        if self.seq_outcome.as_ref().is_some_and(|(k, _)| *k != places) {
            self.seq_outcome = None;
        }
        if self.studio.plate.len() < sequence_check::MIN_PARTS {
            ui.label(
                egui::RichText::new(Msg::SeqCheckNeedParts.tr(lang))
                    .small()
                    .color(col(self.look.dim)),
            );
            return;
        }
        let running = self.seq_job.is_some();
        if ui
            .add_enabled(!running, egui::Button::new(Msg::SeqCheckTitle.tr(lang)))
            .clicked()
        {
            self.start_sequence_check();
        }
        if running {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(150));
        }
        match &self.seq_outcome {
            Some((_, Ok(o))) => {
                let colour = if o.is_clear() {
                    self.look.good
                } else {
                    self.look.danger
                };
                for line in o.lines(lang) {
                    ui.label(egui::RichText::new(line).small().color(col(colour)));
                }
                ui.label(
                    egui::RichText::new(Msg::SimulatorOnly.tr(lang))
                        .small()
                        .color(col(self.look.dim)),
                );
            }
            Some((_, Err(e))) => {
                ui.label(
                    egui::RichText::new(fill(Msg::Problem.tr(lang), &[e]))
                        .small()
                        .color(col(self.look.danger)),
                );
            }
            None => {}
        }
    }

    fn start_sequence_check(&mut self) {
        let Some(printer) = self.state.printer().cloned() else {
            return;
        };
        let parts: Vec<Mesh> = self
            .studio
            .world_parts()
            .iter()
            .map(|(_, m)| m.clone())
            .collect();
        self.seq_outcome = None;
        self.seq_job = Some(SequenceJob::spawn(
            parts,
            printer,
            self.preview.config.clone(),
            self.state.config.collision_settings.clone(),
        ));
    }

    fn objects_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let volume = self.volume();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(fill(
                    Msg::PartsCount.tr(lang),
                    &[&self.studio.plate.len().to_string()],
                ))
                .color(col(self.look.dim)),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.path_text)
                    .hint_text(Msg::OpenModelHint.tr(lang))
                    .desired_width(panels::path_field_width(ui.available_width(), 70.0)),
            );
            if ui.button(Msg::Open.tr(lang)).clicked() {
                self.open_model();
            }
            self.browse_button(ui, Want::Model);
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(Msg::LoadDemo.tr(lang)).clicked() {
                self.load_demo();
            }
            if self.studio.plate.len() > 1 && ui.button(Msg::Arrange.tr(lang)).clicked() {
                self.studio.arrange(volume, &self.state.config);
            }
        });
        self.sequence_section(ui);
        let rows: Vec<(u32, String)> = self
            .studio
            .plate
            .objects
            .iter()
            .map(|o| (o.id, o.name.clone()))
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("object_list")
            .max_height(130.0)
            .show(ui, |ui| {
                for (id, name) in &rows {
                    let on = self.studio.plate.selected == Some(*id);
                    if ui.selectable_label(on, name).clicked() {
                        self.studio.plate.select(*id);
                    }
                }
            });
        ui.separator();
        if self.studio.plate.selected_object().is_none() {
            if style::empty_state(
                ui,
                Phoenix::Printer3d,
                Icon::Cube,
                Msg::NothingSelected.tr(lang),
                Msg::OpenModelHint.tr(lang),
                self.studio.plate.is_empty().then(|| Msg::LoadDemo.tr(lang)),
            ) {
                self.load_demo();
            }
            return;
        }
        ui.checkbox(&mut self.keep_ratio, Msg::KeepProportions.tr(lang));
        let keep = self.keep_ratio;
        let axes = ["X", "Y", "Z"];
        let mut edited = false;
        if let Some(o) = self.studio.plate.selected_mut() {
            style::section(ui, Msg::ObjectPlacement.tr(lang));
            style::form(ui, "object_placement", |ui| {
                for (k, name) in axes.iter().take(2).enumerate() {
                    edited |= style::field(ui, name, |ui| {
                        ui.add(
                            egui::DragValue::new(&mut o.pos[k])
                                .speed(0.5)
                                .range(-1000.0..=1000.0)
                                .suffix(" mm"),
                        )
                        .changed()
                    });
                }
            });
            style::section(ui, Msg::ObjectRotation.tr(lang));
            style::form(ui, "object_rotation", |ui| {
                for (k, name) in axes.iter().enumerate() {
                    edited |= style::field(ui, name, |ui| {
                        ui.add(
                            egui::DragValue::new(&mut o.rot_deg[k])
                                .speed(1.0)
                                .range(-360.0..=360.0)
                                .suffix(" deg"),
                        )
                        .changed()
                    });
                }
            });
            style::section(ui, Msg::SizeMm.tr(lang));
            let size = o.size_mm().unwrap_or([0.0; 3]);
            style::form(ui, "object_size", |ui| {
                for (k, name) in axes.iter().enumerate() {
                    let mut v = size[k];
                    let changed = style::field(ui, name, |ui| {
                        ui.add(
                            egui::DragValue::new(&mut v)
                                .speed(0.5)
                                .range(0.1..=5000.0)
                                .suffix(" mm"),
                        )
                        .changed()
                    });
                    if changed && o.set_size_mm(k, v, keep) {
                        edited = true;
                    }
                }
            });
            style::section(ui, Msg::ObjectScale.tr(lang));
            let mut percent = o.scale[0] * 100.0;
            if ui
                .add(
                    egui::DragValue::new(&mut percent)
                        .speed(1.0)
                        .range(1.0..=10_000.0)
                        .suffix(" %"),
                )
                .changed()
                && o.set_scale_percent(percent)
            {
                edited = true;
            }
        }
        if edited {
            self.studio.mark_edited();
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let orient = Msg::AutoOrient.tr(lang);
            if style::tool_button(ui, Icon::Orient, orient, false, true) {
                self.studio.auto_orient_selected();
            }
            if style::tool_button(ui, Icon::Duplicate, Msg::Duplicate.tr(lang), false, true) {
                self.studio.duplicate_selected(volume, &self.state.config);
            }
            if style::tool_button(ui, Icon::Delete, Msg::Remove.tr(lang), false, true) {
                self.studio.remove_selected();
            }
            if style::tool_button(ui, Icon::Reset, Msg::ResetObject.tr(lang), false, true) {
                if let Some(o) = self.studio.plate.selected_mut() {
                    o.reset();
                }
                self.studio.mark_edited();
            }
        });
    }

    // ---- choosing a file from inside the window

    /// The field that a chosen path goes to.
    fn browse_field(&mut self, want: Want) -> &mut String {
        match want {
            Want::Model => &mut self.path_text,
            Want::OpenProject => &mut self.project_text,
            Want::SaveProject => &mut self.save_text,
            Want::SuiteOpen | Want::SuiteSave | Want::SuiteImport => &mut self.suite.ask_text,
            Want::Export => &mut self.export_text,
            Want::StartGcode => &mut self.start_text,
            Want::EndGcode => &mut self.end_text,
            Want::Paint => &mut self.preview.multi.paint,
        }
    }

    /// The button beside a path field that opens the list of files.
    fn browse_button(&mut self, ui: &mut egui::Ui, want: Want) {
        let button = egui::Button::new(Msg::BrowseButton.tr(self.lang()))
            .wrap_mode(egui::TextWrapMode::Extend);
        if ui.add(button).clicked() {
            let fallback = self.browse_dir.clone().unwrap_or_else(|| {
                std::env::var_os("USERPROFILE")
                    .or_else(|| std::env::var_os("HOME"))
                    .map_or_else(|| PathBuf::from("."), PathBuf::from)
            });
            let field = self.browse_field(want).clone();
            self.browser = Some(Browser::open(want, &field, &fallback));
        }
    }

    /// The list of files, while it is open. It fills the field it was asked for and does nothing else.
    fn browser_window(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.browser.take() else {
            return;
        };
        let lang = self.lang();
        let dim = col(self.look.dim);
        let (mut open, mut cancel, mut picked) = (true, false, None);
        egui::Window::new(Msg::BrowseTitle.tr(lang))
            .id(egui::Id::unique("file-browser"))
            .collapsible(false)
            .default_width(460.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(Msg::BrowseUp.tr(lang)).clicked() {
                        b.up();
                    }
                    ui.label(Msg::BrowseFolder.tr(lang));
                    let typed =
                        ui.add(egui::TextEdit::singleline(&mut b.folder_text).desired_width(300.0));
                    if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        b.go_typed();
                    }
                });
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut pressed_entry = None;
                        for e in b.entries() {
                            let label = if e.folder {
                                format!("{}/", e.name)
                            } else {
                                e.name.clone()
                            };
                            let on = !e.folder && e.name == b.name;
                            if ui.selectable_label(on, label).clicked() {
                                pressed_entry = Some(e.clone());
                            }
                        }
                        if let Some(e) = pressed_entry {
                            b.press(&e);
                        }
                    });
                if b.unreadable {
                    ui.label(egui::RichText::new(Msg::BrowseUnreadable.tr(lang)).color(dim));
                } else if b.entries().is_empty() {
                    ui.label(egui::RichText::new(Msg::BrowseEmpty.tr(lang)).color(dim));
                } else if b.cut {
                    let most = browse::MAX_ENTRIES.to_string();
                    ui.label(fill(Msg::BrowseCut.tr(lang), &[&most]));
                }
                if ui.checkbox(&mut b.all, Msg::BrowseAll.tr(lang)).changed() {
                    b.refresh();
                }
                ui.horizontal(|ui| {
                    ui.label(Msg::BrowseName.tr(lang));
                    ui.add(egui::TextEdit::singleline(&mut b.name).desired_width(300.0));
                });
                ui.horizontal(|ui| {
                    let chosen = b.chosen();
                    let choose = egui::Button::new(Msg::BrowseChoose.tr(lang));
                    if ui.add_enabled(chosen.is_some(), choose).clicked() {
                        picked = chosen;
                    }
                    if ui.button(Msg::CancelAction.tr(lang)).clicked() {
                        cancel = true;
                    }
                });
            });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            cancel = true;
        }
        if let Some(path) = picked {
            self.browse_dir = Some(b.dir().to_path_buf());
            *self.browse_field(b.want) = path;
        } else if open && !cancel {
            self.browser = Some(b);
        }
    }

    // ---- the 3D view of the bed

    fn scene_view(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let volume = self.volume();
        let pal = self.look;
        ui.horizontal_wrapped(|ui| {
            for v in StdView::ALL {
                if ui.button(view_msg(v).tr(lang)).clicked() {
                    self.pending_view = Some(v);
                }
            }
        });
        let size = ui.available_size();
        let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let rect = response.rect;
        painter.rect_filled(rect, 0.0, col(pal.panel));
        let Some(vp) = Viewport::new(f64::from(rect.width()), f64::from(rect.height())) else {
            return;
        };
        if let Some(v) = self.pending_view.take() {
            self.studio.look_from(v, volume, vp);
        }
        self.studio.fit_if_asked(volume, vp);
        let local = |p: Pos2| [f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y)];
        // a drag that starts on a part moves it over the bed; anywhere else it turns the view
        if response.drag_started_by(egui::PointerButton::Primary) {
            let from = ui.input(|i| i.pointer.press_origin());
            let (boxes, cam) = (self.studio.boxes(), self.studio.camera);
            self.grab = from.and_then(|p| Grab::at(&self.studio.plate, &boxes, &cam, vp, local(p)));
            if let Some(g) = &self.grab {
                self.studio.plate.select(g.id);
            }
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            if let Some(grab) = self.grab {
                let cam = self.studio.camera;
                let to = response
                    .interact_pointer_pos()
                    .and_then(|p| grab.to(&cam, vp, local(p), [volume[0], volume[1]]));
                if let (Some(to), Some(part)) = (to, self.studio.plate.get_mut(grab.id)) {
                    if part.pos != to {
                        part.pos = to;
                        self.studio.mark_edited();
                    }
                }
            } else {
                let d = response.drag_delta();
                self.studio
                    .camera
                    .orbit(f64::from(d.x), f64::from(d.y), 0.01);
            }
        }
        if response.drag_stopped() {
            self.grab = None;
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            self.studio.camera.pan(f64::from(d.x), f64::from(d.y), vp);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.studio.camera.zoom((f64::from(-scroll) * 0.002).exp());
            }
        }
        let cam = self.studio.camera;
        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let px = [f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y)];
                match shade::pick(&self.studio.boxes(), &cam, vp, px) {
                    Some(id) => {
                        self.studio.plate.select(id);
                    }
                    None => self.studio.plate.selected = None,
                }
            }
        }
        // the bed
        let drawing = shade::bed(volume, self.state.config.grid_mm, &cam, vp);
        let at = |p: [f32; 2]| Pos2::new(rect.min.x + p[0], rect.min.y + p[1]);
        if let Some(q) = drawing.quad {
            painter.add(egui::Shape::convex_polygon(
                q.iter().map(|p| at(*p)).collect(),
                col(pal.bed),
                Stroke::NONE,
            ));
        }
        for l in &drawing.lines {
            painter.line_segment([at(l.a), at(l.b)], bed_stroke(l.kind, &pal));
        }
        // the parts
        let tris = {
            let parts: Vec<(u32, &Mesh)> = self
                .studio
                .world_parts()
                .iter()
                .map(|(id, m)| (*id, m))
                .collect();
            shade::shade(&parts, &cam, vp)
        };
        let selected = self.studio.plate.selected;
        paint_triangles(&painter, rect.min, &tris, &|id| {
            if Some(id) == selected {
                pal.selected
            } else {
                pal.model
            }
        });
        // the outline of the part that is chosen, and of the ones that go past the edge
        let outside = self.studio.plate.out_of_bounds(volume, 0.0);
        for o in &self.studio.plate.objects {
            let is_selected = selected == Some(o.id);
            let is_outside = outside.contains(&o.id);
            if !(is_selected || is_outside) {
                continue;
            }
            if let Some((lo, hi)) = o.world_bounds() {
                let colour = if is_outside { pal.danger } else { pal.selected };
                for (a, b) in shade::box_lines(lo, hi, &cam, vp) {
                    painter.line_segment([at(a), at(b)], Stroke::new(1.0, col(colour)));
                }
            }
        }
        if self.studio.plate.is_empty() {
            let max_chars = ((rect.width() - 40.0) / 8.5).max(20.0) as usize;
            let lines = look::wrap_lines(Msg::EmptyBedHint.tr(lang), max_chars);
            let top = rect.center().y - 9.0 * lines.len() as f32;
            for (i, line) in lines.iter().enumerate() {
                painter.text(
                    Pos2::new(rect.center().x, top + 18.0 * i as f32),
                    egui::Align2::CENTER_TOP,
                    line,
                    egui::FontId::proportional(15.0),
                    col(pal.dim),
                );
            }
        }
        painter.text(
            Pos2::new(rect.min.x + 8.0, rect.max.y - 8.0),
            egui::Align2::LEFT_BOTTOM,
            fill(
                Msg::BedSize.tr(lang),
                &[
                    &format!("{:.0}", volume[0]),
                    &format!("{:.0}", volume[1]),
                    &format!("{:.0}", volume[2]),
                ],
            ),
            egui::FontId::proportional(12.0),
            col(pal.dim),
        );
    }

    // ---- the Preview tab

    /// The vertical slider of the layers: the top of the track is the last layer.
    fn layer_slider(&mut self, ui: &mut egui::Ui) {
        let count = self.preview.layer_count();
        if count == 0 {
            return;
        }
        let pal = self.look;
        ui.horizontal(|ui| {
            if ui.button("+").clicked() {
                self.preview.step_layer(1);
            }
            if ui.button("-").clicked() {
                self.preview.step_layer(-1);
            }
        });
        let height = (ui.available_height() - 36.0).max(80.0);
        let mut layer = self.preview.layer + 1;
        let moved = ui.scope(|ui| {
            ui.spacing_mut().slider_width = height;
            ui.visuals_mut().selection.bg_fill = col(pal.accent);
            ui.add(
                egui::Slider::new(&mut layer, 1..=count)
                    .vertical()
                    .trailing_fill(true)
                    .show_value(false),
            )
            .changed()
        });
        if moved.inner {
            self.preview.set_layer(layer - 1);
        }
        ui.label(format!("{}/{}", self.preview.layer + 1, count));
    }

    fn thumbnail(&mut self, ui: &mut egui::Ui) {
        let pal = self.look;
        let side = 120.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, col(pal.panel));
        let tris = {
            let parts: Vec<(u32, &Mesh)> = self
                .studio
                .world_parts()
                .iter()
                .map(|(id, m)| (*id, m))
                .collect();
            shade::thumbnail(&parts, f64::from(side))
        };
        paint_triangles(&painter, rect.min, &tris, &|_| pal.model);
    }

    fn preview_left(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        self.hint(ui, "hint_preview", Msg::HintPreview.tr(lang));
        self.thumbnail(ui);
        ui.separator();
        let lengths = self.preview.lengths();
        let mm = |kinds: &[Kind]| -> f64 {
            lengths
                .iter()
                .filter(|(k, _)| kinds.contains(k))
                .map(|(_, v)| *v)
                .sum()
        };
        let pal = self.look;
        let colour = p3dp_viewer::layers::colour_of;
        let f = &mut self.preview.filter;
        let rows: [(&mut bool, Msg, [f32; 3], f64); 7] = [
            (
                &mut f.perimeters,
                Msg::KindPerimeters,
                colour(Kind::ExternalPerimeter),
                mm(&[
                    Kind::ExternalPerimeter,
                    Kind::Perimeter,
                    Kind::OverhangPerimeter,
                ]),
            ),
            (
                &mut f.infill,
                Msg::KindInfill,
                colour(Kind::Infill),
                mm(&[Kind::Infill]),
            ),
            (
                &mut f.solid,
                Msg::KindSolid,
                colour(Kind::SolidInfill),
                mm(&[Kind::SolidInfill]),
            ),
            (
                &mut f.bridges,
                Msg::PanelBridges,
                colour(Kind::Bridge),
                mm(&[Kind::Bridge]),
            ),
            (
                &mut f.supports,
                Msg::PanelSupports,
                colour(Kind::Support),
                mm(&[Kind::Support]),
            ),
            (
                &mut f.adhesion,
                Msg::KindAdhesion,
                colour(Kind::Adhesion),
                mm(&[Kind::Adhesion, Kind::Raft]),
            ),
            (
                &mut self.preview.show_travel,
                Msg::ViewTravel,
                p3dp_viewer::layers::TRAVEL_COLOUR,
                0.0,
            ),
        ];
        for (flag, msg, c, length) in rows {
            ui.horizontal(|ui| {
                let (swatch, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().rect_filled(swatch, 2.0, col_f(c));
                ui.checkbox(flag, msg.tr(lang));
                if length > 0.0 {
                    ui.label(
                        egui::RichText::new(format!("{length:.0} mm"))
                            .small()
                            .color(col(pal.dim)),
                    );
                }
            });
        }
        ui.checkbox(&mut self.preview.only_one, Msg::LayerOnlyOne.tr(lang));
        ui.checkbox(&mut self.preview.peek_inside, Msg::ViewPeekInside.tr(lang));
        if ui.button(Msg::ViewReset.tr(lang)).clicked() {
            self.preview.reset_view();
        }
        if let Some(s) = self.preview.progress_label(lang) {
            ui.label(egui::RichText::new(s).small().color(col(pal.dim)));
        }
        egui::CollapsingHeader::new(Msg::PanelEstimate.tr(lang))
            .id_salt("sec_estimate")
            .default_open(false)
            .show(ui, |ui| {
                for l in self.preview.report_lines(&self.state.config, lang) {
                    ui.label(l);
                }
            });
    }

    fn preview_centre(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let pal = self.look;
        ui.horizontal(|ui| {
            if let Some(s) = self.preview.summary(lang) {
                ui.label(egui::RichText::new(s).strong());
            }
            if self.preview.plan.is_some() && self.server.has_server() {
                let queue = format!("+ {}", Msg::QueueTitle.tr(lang));
                if ui.button(queue).clicked() {
                    self.send_to_queue();
                }
            }
            if self.studio.stale && self.preview.plan.is_some() {
                ui.label(egui::RichText::new(Msg::StalePlan.tr(lang)).color(col(pal.accent)));
            }
        });
        if let Some(e) = &self.preview.error {
            ui.label(egui::RichText::new(fill(Msg::Problem.tr(lang), &[e])).color(col(pal.danger)));
        }
        let size = ui.available_size();
        let (response, painter) = ui.allocate_painter(size, egui::Sense::drag());
        let rect = response.rect;
        painter.rect_filled(rect, 0.0, col(pal.panel));
        let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
        if response.dragged_by(egui::PointerButton::Primary) {
            let d = response.drag_delta();
            self.preview.orbit(f64::from(d.x), f64::from(d.y));
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            self.preview.pan(f64::from(d.x), f64::from(d.y), w, h);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.preview.zoom((f64::from(-scroll) * 0.002).exp());
            }
        }
        if self.preview.plan.is_none() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                Msg::NoPlanYet.tr(lang),
                egui::FontId::proportional(16.0),
                col(pal.dim),
            );
            return;
        }
        self.preview.grid_mm = self.state.config.grid_mm;
        self.preview.peek_wall_alpha = self.state.config.peek_wall_alpha;
        let frame = self.preview.frame(w, h);
        let at = |p: [f32; 2]| Pos2::new(rect.min.x + p[0], rect.min.y + p[1]);
        if let Some(q) = frame.bed.quad {
            painter.add(egui::Shape::convex_polygon(
                q.iter().map(|p| at(*p)).collect(),
                col(pal.bed),
                Stroke::NONE,
            ));
        }
        for l in &frame.bed.lines {
            painter.line_segment([at(l.a), at(l.b)], bed_stroke(l.kind, &pal));
        }
        let shapes: Vec<egui::Shape> = frame
            .segments
            .iter()
            .map(|s| {
                egui::Shape::line_segment(
                    [
                        Pos2::new(rect.min.x + s.a[0], rect.min.y + s.a[1]),
                        Pos2::new(rect.min.x + s.b[0], rect.min.y + s.b[1]),
                    ],
                    Stroke::new(
                        1.0,
                        alpha(col_f(s.colour), (s.alpha.clamp(0.0, 1.0) * 255.0) as u8),
                    ),
                )
            })
            .collect();
        painter.extend(shapes);
        if let Some((batches, matrix)) = frame.card {
            let batch = card::joined(&batches, col(pal.panel));
            painter.add(card::shape(rect, batch, matrix));
        }
        if frame.left_out > 0 {
            painter.text(
                Pos2::new(rect.min.x + 8.0, rect.min.y + 6.0),
                egui::Align2::LEFT_TOP,
                format!("+{}", frame.left_out),
                egui::FontId::proportional(12.0),
                col(pal.dim),
            );
        }
    }

    fn send_to_queue(&mut self) {
        let lang = self.lang();
        // the G-code as it was sliced, with the start and end G-code of that slice, and the limits of the printer it was made for
        let (Some(plan), Some(gcode)) = (&self.preview.plan, self.preview.gcode.clone()) else {
            return;
        };
        let (limits, made_for) = (plan.machine.limits, plan.machine.id.clone());
        if self.plan_is_stale() {
            self.state.status = Status::Problem(Msg::PlanStale.tr(lang).to_string());
            return;
        }
        let name = if self.state.model_name.is_empty() {
            "job".to_string()
        } else {
            self.state.model_name.clone()
        };
        if !self.device_read {
            self.refresh_device();
        }
        // a machine of a model the server knows takes only what was sliced for it
        if let Some(m) = self.device.machine() {
            if m.model != "generic" && m.model != server_model_for(&made_for) {
                let why = fill(Msg::WrongMachine.tr(lang), &[&made_for, &m.name, &m.model]);
                self.state.status = Status::Problem(why);
                return;
            }
        }
        if self
            .device
            .enqueue(self.server.device_client(), &name, &gcode, &limits)
            .is_some()
        {
            self.state.tab = Tab::Device;
        }
    }

    // ---- the Device tab

    fn device_left(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        self.hint(ui, "hint_device", Msg::HintDevice.tr(lang));
        ui.label(self.state.connection_line());
        egui::CollapsingHeader::new(Msg::ServerPanelTitle.tr(lang))
            .id_salt("sec_server")
            .show(ui, |ui| {
                let action =
                    server_gui::show(ui, &mut self.server.panel, server_ui::view_lang(lang));
                if let Some(a) = action {
                    let server = &self.state.config.server;
                    let secrets = (
                        server.server_token.expose().to_string(),
                        server.server_station_key.expose().to_string(),
                    );
                    if let Some(applied) = self.server.handle(a, &mut self.state.config.server) {
                        self.keep_lines(&applied.lines);
                        let server = &self.state.config.server;
                        // a new token or key of the station is never written by the window
                        let new = |now: &str, before: &str| !now.is_empty() && now != before;
                        if self.config_path.is_none()
                            || new(server.server_token.expose(), &secrets.0)
                            || new(server.server_station_key.expose(), &secrets.1)
                        {
                            self.state.status =
                                Status::Problem(Msg::SessionOnly.tr(lang).to_string());
                        }
                        self.device.clear();
                        self.device.preferred = self.state.config.server.server_machine.clone();
                        self.device_read = false;
                        self.device_read_at = None;
                        self.drop_live();
                    }
                }
            });
        self.wss_section(ui);
        ui.separator();
        let policy = self.state.config.queue_policy();
        let rule = if policy.refuse_duplicates {
            Msg::RuleRefused
        } else {
            Msg::RuleAllowed
        };
        ui.label(
            egui::RichText::new(fill(
                Msg::QueueRules.tr(lang),
                &[rule.tr(lang), &policy.max_waiting.to_string()],
            ))
            .small()
            .color(col(self.look.dim)),
        );
        if !self.server.has_server() {
            ui.label(Msg::NoServerSet.tr(lang));
            // the person's own printers need no server
            if !self.state.config.mine.list.is_empty() {
                ui.label(egui::RichText::new(Msg::MachinesTitle.tr(lang)).strong());
                self.fleet_list(ui);
            }
            return;
        }
        if !self.device_read {
            self.refresh_device();
        }
        ui.horizontal(|ui| {
            if ui.button(Msg::Refresh.tr(lang)).clicked() {
                self.refresh_device();
            }
        });
        if let Some(t) = self.device.error_text(lang) {
            ui.label(
                egui::RichText::new(fill(Msg::Problem.tr(lang), &[&t]))
                    .color(col(self.look.danger)),
            );
        } else if let Some(d) = &self.device.done {
            let text = match d {
                Done::Started(n)
                | Done::Paused(n)
                | Done::Resumed(n)
                | Done::Cancelled(n)
                | Done::Queued(n) => n.clone(),
                Done::Stopped(m, reached) => {
                    let word = if *reached {
                        &ribbon::W_STOP_SERVER_CONFIRMED
                    } else {
                        &ribbon::W_STOP_SERVER_FAILED
                    };
                    format!("{m}: {}", ribbon::say(word, lang))
                }
            };
            let colour = if matches!(d, Done::Stopped(_, false)) {
                self.look.danger
            } else {
                self.look.good
            };
            ui.add(egui::Label::new(egui::RichText::new(text).color(col(colour))).wrap());
        }
        if let Some(gone) = &self.device.gone {
            let told = fill(Msg::MachineGone.tr(lang), &[gone]);
            ui.add(egui::Label::new(egui::RichText::new(told).color(col(self.look.danger))).wrap());
        }
        ui.label(egui::RichText::new(Msg::MachinesTitle.tr(lang)).strong());
        // the single view of all the printers: what each one is doing at a glance, and a click chooses a machine of the server
        self.fleet_list(ui);
        if let Some(m) = self.device.machine() {
            let (msg, colour) = if m.auto_start_queue {
                (Msg::AutoStartOn, self.look.danger)
            } else {
                (Msg::AutoStartOff, self.look.good)
            };
            ui.label(egui::RichText::new(msg.tr(lang)).small().color(col(colour)));
        }
    }

    /// A gauge: what it measures and its figures on one line, the bar under it at the width there is (with the target of a heater marked on it) and a small line of detail.
    fn draw_bar(&self, ui: &mut egui::Ui, bar: &device::Bar) {
        let pal = self.look;
        let width = device::bar_width(ui.available_width());
        ui.scope(|ui| {
            ui.set_max_width(width);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&bar.label).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(&bar.figures);
                });
            });
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(width, device::BAR_H), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 4.0, col(pal.grid));
            let filled = device::bar_fill_width(width, bar.fraction);
            if filled > 0.0 {
                let fill_rect =
                    egui::Rect::from_min_size(rect.min, egui::vec2(filled, device::BAR_H));
                painter.rect_filled(fill_rect, 4.0, col(pal.accent));
            }
            if let Some(m) = bar.marker {
                let x = rect.min.x + width * m.clamp(0.0, 1.0);
                painter.line_segment(
                    [
                        Pos2::new(x, rect.min.y - 2.0),
                        Pos2::new(x, rect.max.y + 2.0),
                    ],
                    Stroke::new(2.0, col(pal.text)),
                );
            }
            if let Some(d) = &bar.detail {
                ui.label(egui::RichText::new(d).small().color(col(pal.dim)));
            }
        });
        ui.add_space(8.0);
    }

    fn section_title(&self, ui: &mut egui::Ui, msg: Msg) {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(msg.tr(self.lang()))
                .strong()
                .size(15.0)
                .color(col(self.look.accent)),
        );
        ui.add_space(4.0);
    }

    fn device_centre(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let pal = self.look;
        // only what is made up is called so: with no server, the printer in memory; with one, a machine whose connection reaches no printer
        if !self.server.has_server() || self.device.simulated() {
            self.banner(ui, Msg::SimBanner.tr(lang));
            ui.add_space(6.0);
        }
        let ctx = ui.ctx().clone();
        self.run_live(&ctx);
        egui::ScrollArea::vertical()
            .id_salt("device_centre_scroll")
            .show(ui, |ui| {
                if !self.server.has_server() {
                    self.demo_printer(ui);
                    return;
                }
                if let Some(h) = self.device.headline() {
                    ui.label(egui::RichText::new(h).strong().size(17.0));
                }
                // the heaters are the first bars and the layer, when there is one, the last
                let bars = self.device.bars(lang);
                let (heaters, print) = bars.split_at(self.device.heaters.len().min(bars.len()));
                self.section_title(ui, Msg::DeviceTemperatures);
                if heaters.is_empty() {
                    ui.label(
                        egui::RichText::new(Msg::DeviceNoHeaters.tr(lang)).color(col(pal.dim)),
                    );
                }
                for b in heaters {
                    self.draw_bar(ui, b);
                }
                self.section_title(ui, Msg::DevicePrintTitle);
                if print.is_empty() {
                    ui.label(egui::RichText::new(Msg::DeviceNoPrint.tr(lang)).color(col(pal.dim)));
                }
                for b in print {
                    self.draw_bar(ui, b);
                }
                ui.add_space(10.0);
                if let Some(at) = self.device_read_at {
                    let text = device::read_age_text(at.elapsed().as_secs(), lang);
                    let colour = if self.device.error_text(lang).is_some() {
                        col(self.look.danger)
                    } else {
                        col(pal.dim)
                    };
                    ui.label(egui::RichText::new(text).small().color(colour));
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs(1));
                }
                self.live_line(ui);
                ui.label(
                    egui::RichText::new(Msg::Safety.tr(lang))
                        .small()
                        .color(col(pal.dim)),
                );
            });
    }

    fn queue_section(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.run_live(&ctx);
        let lang = self.lang();
        ui.label(egui::RichText::new(Msg::QueueTitle.tr(lang)).strong());
        if self.device.queue.is_empty() {
            ui.label(Msg::QueueEmpty.tr(lang));
        }
        // a job never starts by itself: the question below is the only way
        if let Some(q) = self.device.question(lang) {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(q).color(col(self.look.accent)));
                if ui.button(Msg::Confirm.tr(lang)).clicked() {
                    self.device.confirm_start(self.server.device_client());
                }
                if ui.button(Msg::CancelAction.tr(lang)).clicked() {
                    self.device.cancel_ask();
                }
            });
        }
        let jobs = self.device.queue.clone();
        for (i, j) in jobs.iter().enumerate() {
            ui.push_id(i, |ui| {
                self.draw_bar(ui, &device::job_bar(j));
                ui.horizontal(|ui| {
                    if j.waiting() && ui.button(Msg::JobStart.tr(lang)).clicked() {
                        self.device.ask_start(&j.id);
                    }
                    if j.state == "running" && ui.button(Msg::JobPause.tr(lang)).clicked() {
                        self.device.pause(self.server.device_client(), &j.id);
                    }
                    if j.state == "paused" && ui.button(Msg::JobResume.tr(lang)).clicked() {
                        self.device.resume(self.server.device_client(), &j.id);
                    }
                    if !j.finished() && ui.button(Msg::JobCancel.tr(lang)).clicked() {
                        self.device.cancel(self.server.device_client(), &j.id);
                    }
                });
                ui.separator();
            });
        }
    }

    /// The printer that lives in memory, so that the tab has something to show with no server: its state is pushed over a WebSocket, one change at a time.
    fn demo_printer(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let state: Option<PrinterState> = self.live.as_ref().and_then(|l| l.last.clone());
        if let Some(st) = state {
            ui.label(
                egui::RichText::new(fill(Msg::State.tr(lang), &[state_text(st.state, lang)]))
                    .strong()
                    .size(17.0),
            );
            self.section_title(ui, Msg::DeviceTemperatures);
            for b in device::state_bars(&st, lang) {
                self.draw_bar(ui, &b);
            }
        }
        self.live_line(ui);
    }

    // ---- the Project tab

    fn project_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        // each path has the width of the panel (less its button), so a long one is read whole
        let reserved = 96.0;
        self.project_program_section(ui);
        ui.label(Msg::SaveToLabel.tr(lang));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.save_text)
                    .hint_text(Msg::SavePathHint.tr(lang))
                    .desired_width(panels::path_field_width(ui.available_width(), reserved)),
            );
            if ui.button(Msg::Save.tr(lang)).clicked() {
                self.ask_save(false);
            }
            self.browse_button(ui, Want::SaveProject);
        });
        ui.add_space(6.0);
        ui.label(Msg::OpenFromLabel.tr(lang));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.project_text)
                    .hint_text(Msg::OpenPathHint.tr(lang))
                    .desired_width(panels::path_field_width(ui.available_width(), reserved)),
            );
            if ui.button(Msg::Open.tr(lang)).clicked() {
                let path = self.project_text.trim().to_string();
                self.state.load_project_info(&path);
            }
            self.browse_button(ui, Want::OpenProject);
        });
        ui.add_space(6.0);
        ui.label(Msg::ExportToLabel.tr(lang));
        ui.label(
            egui::RichText::new(Msg::ExportKinds.tr(lang))
                .small()
                .color(col(self.look.dim)),
        );
        // on a narrow panel the button goes to the next line: beside the narrowest field it would run off the panel and widen all that follows
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.export_text)
                    .hint_text(Msg::ExportPathHint.tr(lang))
                    .desired_width(panels::path_field_width(
                        ui.available_width(),
                        reserved + 40.0,
                    )),
            );
            let can = self.preview.plan.is_some();
            let export =
                egui::Button::new(Msg::ExportGcode.tr(lang)).wrap_mode(egui::TextWrapMode::Extend);
            if can && ui.add(export).clicked() {
                self.export_gcode();
            }
            self.browse_button(ui, Want::Export);
        });
        for line in self.state.project_info_lines() {
            ui.label(line);
        }
        ui.separator();
        ui.label(egui::RichText::new(Msg::SettingsTitle.tr(lang)).strong());
        let before = (
            self.state.config.grid_mm,
            self.state.config.arrange_gap_mm,
            self.state.config.arrange_on_add,
            self.state.config.ui_hints,
            self.state.config.canvas_wgpu,
        );
        egui::Grid::new("window_settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label(Msg::ThemeName.tr(lang));
                ui.horizontal(|ui| {
                    let mut theme = self.state.config.theme;
                    ui.selectable_value(&mut theme, Theme::Dark, Msg::ThemeDark.tr(lang));
                    ui.selectable_value(&mut theme, Theme::Light, Msg::ThemeLight.tr(lang));
                    if theme != self.state.config.theme {
                        self.set_theme(theme);
                    }
                });
                ui.end_row();
                ui.label(Msg::GridSpacing.tr(lang));
                ui.add(
                    egui::DragValue::new(&mut self.state.config.grid_mm)
                        .range(1.0..=100.0)
                        .speed(0.5),
                );
                ui.end_row();
                ui.label(Msg::ArrangeGap.tr(lang));
                ui.add(
                    egui::DragValue::new(&mut self.state.config.arrange_gap_mm)
                        .range(0.0..=100.0)
                        .speed(0.5),
                );
                ui.end_row();
            });
        ui.checkbox(
            &mut self.state.config.arrange_on_add,
            Msg::ArrangeOnAdd.tr(lang),
        );
        ui.checkbox(&mut self.state.config.ui_hints, Msg::ShowHints.tr(lang));
        ui.checkbox(&mut self.state.config.canvas_wgpu, Msg::CanvasCard.tr(lang));
        let after = (
            self.state.config.grid_mm,
            self.state.config.arrange_gap_mm,
            self.state.config.arrange_on_add,
            self.state.config.ui_hints,
            self.state.config.canvas_wgpu,
        );
        if before != after {
            self.keep_window_settings();
        }
        ui.separator();
        ui.label(egui::RichText::new(Msg::ShortcutsTitle.tr(lang)).strong());
        let mut chosen = self.scheme.base;
        ui.horizontal(|ui| {
            for id in SchemeId::ALL {
                ui.selectable_value(&mut chosen, id, id.msg().tr(lang));
            }
        });
        if chosen != self.scheme.base {
            self.state.config.scheme = chosen;
            self.state.config.key_changes.clear();
            self.scheme = Scheme::of(chosen);
            self.keep_lines(&[("shortcut_scheme", chosen.name().to_string())]);
        }
        for line in self.scheme.rows_text(lang) {
            ui.label(line);
        }
        ui.separator();
        // the token is never shown: to_text(false) writes it as ***; the file is read only here and scrolls inside a box of its own
        let box_height = look::scroll_box_height(ui.ctx().content_rect().height());
        egui::CollapsingHeader::new(egui::RichText::new(Msg::SettingsFileTitle.tr(lang)).strong())
            .id_salt("sec_settings_file")
            .default_open(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("settings_file_scroll")
                    .max_height(box_height)
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(self.state.config.to_text(false))
                                .monospace()
                                .color(col(self.look.dim)),
                        );
                    });
            });
    }

    /// The help: what each tab is for, and the shortcuts.
    fn help_window(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let lang = self.lang();
        let mut open = true;
        egui::Window::new(Msg::HelpTitle.tr(lang))
            .open(&mut open)
            .default_width(420.0)
            .show(ctx, |ui| {
                for (tab, text) in [
                    (Tab::Prepare, Msg::HintPrepare),
                    (Tab::Preview, Msg::HintPreview),
                    (Tab::Device, Msg::HintDevice),
                ] {
                    ui.label(egui::RichText::new(tab.msg().tr(lang)).strong());
                    ui.label(text.tr(lang));
                    ui.add_space(4.0);
                }
                ui.label(egui::RichText::new(Msg::ShortcutsTitle.tr(lang)).strong());
                for line in self.scheme.rows_text(lang) {
                    ui.label(line);
                }
            });
        self.show_help = open;
    }

    // ---- the picture mode

    fn shot_tick(&mut self, ctx: &egui::Context) {
        let Some(s) = self.shot.as_mut() else {
            return;
        };
        s.frame += 1;
        ctx.request_repaint();
        let due = 3 + s.request.wait;
        let finished = match s.outcome.lock() {
            Ok(slot) => slot.is_some(),
            Err(_) => true,
        };
        if finished {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if s.frame == due {
            let (output, replace) = (s.request.output.clone(), s.request.replace);
            let (outcome, repaint) = (s.outcome.clone(), ctx.clone());
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |image| {
                    let pixels: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                    let result = shot::write_png(
                        &output,
                        replace,
                        image.size[0] as u32,
                        image.size[1] as u32,
                        &pixels,
                    );
                    if let Ok(mut slot) = outcome.lock() {
                        *slot = Some(result);
                    }
                    repaint.request_repaint();
                }),
            ));
        } else if s.frame > due + shot::PATIENCE_FRAMES {
            if let Ok(mut slot) = s.outcome.lock() {
                *slot = Some(Err(
                    "the picture did not come back from the window".to_owned()
                ));
            }
        }
    }

    fn apply_visuals(&mut self, ctx: &egui::Context) {
        let theme = self.state.config.theme;
        if self.visuals_theme == Some(theme) {
            return;
        }
        self.visuals_theme = Some(theme);
        let mode = match theme {
            Theme::Dark => ThemeMode::Dark,
            Theme::Light => ThemeMode::Light,
        };
        style::apply(ctx, Phoenix::Printer3d, mode);
    }
}

/// The pause between two items of the live stream of the Device tab, so that the changes are seen as they come.
const LIVE_STEP: std::time::Duration = std::time::Duration::from_millis(700);

/// How many changes the live stream of the Device tab brings in before the server in memory closes it.
const LIVE_UPDATES: usize = 40;

/// A server made in memory with two printers, for the Device tab of a picture, and the source of its stream of events.
fn demo_server() -> (ServerUi, Box<dyn EventsSource>) {
    use p3dp_server_bridge::sim::{SimPrinterServer, TOKEN};
    let mut s = p3dp_server_bridge::Settings::default();
    let _ = s.set("server_address", "127.0.0.1:18200");
    let _ = s.set("server_token", TOKEN);
    let sim = SimPrinterServer::new();
    let ui = match p3dp_server_bridge::ServerClient::new(s, Box::new(sim.clone())) {
        Ok(client) => ServerUi::with_bridge(client),
        Err(_) => ServerUi::new(&p3dp_server_bridge::Settings::default()),
    };
    (ui, Box::new(sim))
}

/// The window: the frame of the suite with the panels of the program in it, the menu bar above and the bars of the slice and of the state below.
struct Shell {
    app: Rc<RefCell<App>>,
    dock: Dock,
    bar: MenuBar<Cmd>,
    /// The scheme the menu bar was made with: the bar is made again when a key changes.
    bar_scheme: Scheme,
    watch: LayoutWatch,
    /// How many frames were drawn, so the arrangement is looked at a few times a second and not at every frame.
    ticks: u32,
    /// The tab at the end of the last frame, to know whether the program or the person changed the workspace.
    last_tab: Tab,
}

/// How a panel of the window is drawn: with the program and the room the frame gives it.
type PanelDraw = fn(&mut App, &mut egui::Ui);

/// How often the arrangement of the panels is compared with what was written, in frames.
const LAYOUT_CHECK_EVERY: u32 = 20;

impl Shell {
    /// `force_tab`: the window opens in the workspace of the tab that was asked for (a picture), and not in the one of the settings file.
    fn new(app: App, force_tab: bool) -> Shell {
        let tab = app.state.tab;
        let scheme = app.scheme.clone();
        let dock_text = app.state.config.dock_text();
        let lang = app.lang();
        let mut app = app;
        let mut bar = menu_bar_with_notice(&scheme);
        let refused = app.apply_entry_keys(&mut bar);
        if let Some(first) = refused.first() {
            app.state.status =
                Status::Problem(fill(first.why.msg().tr(lang), &[first.line.as_str()]));
            for r in &refused {
                eprintln!("{}", fill(r.why.msg().tr(lang), &[r.line.as_str()]));
            }
        }
        let app = Rc::new(RefCell::new(app));
        let mut dock = Dock::new(panels::defs(), panels::workspaces());
        let draw: [(&str, PanelDraw); 19] = [
            (pid::BAMBU_LINK, App::panel_bambu_link),
            (pid::VIEW3D, App::panel_view3d),
            (pid::OBJECTS, App::panel_objects),
            (pid::PRINT_SETTINGS, App::panel_print_settings),
            (pid::MATERIALS, App::panel_materials),
            (pid::PREVIEW, App::panel_preview),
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
        for (name, f) in draw {
            let a = app.clone();
            dock.register(name, move |ui| f(&mut a.borrow_mut(), ui));
        }
        dock.load_config(&dock_text);
        dock.set_language(server_ui::view_lang(lang));
        let watch = LayoutWatch::new(&dock.core().config_pairs());
        Shell {
            app,
            dock,
            bar,
            bar_scheme: scheme,
            watch,
            ticks: 0,
            // a different tab makes the first frame put the workspace of the tab asked for
            last_tab: if force_tab { tab.next() } else { tab },
        }
    }

    /// What the program says about itself in the window «About».
    fn about(lang: Lang) -> AboutInfo {
        AboutInfo {
            app_name: "EH3D-PHOENIX-3DP".to_string(),
            version: crate::VERSION.to_string(),
            license: "GPL-3.0-or-later".to_string(),
            extra: vec![Msg::SimulatorOnly.tr(lang).to_string()],
        }
    }

    /// Makes the workspace and the tab agree: when the program changed the tab (a key, a button, the queue) the workspace follows, and when the person chose a workspace the tab follows.
    fn sync_tab(&mut self) {
        let workspace = self.dock.core().workspaces().current_name().to_string();
        let tab = self.app.borrow().state.tab;
        match panels::sync(tab, self.last_tab, &workspace) {
            panels::Sync::SwitchWorkspace(name) => {
                let _ = self
                    .dock
                    .apply(DockAction::SwitchWorkspace(name.to_string()));
            }
            panels::Sync::SetTab(t) => self.app.borrow_mut().state.tab = t,
            panels::Sync::Nothing => {}
        }
        self.last_tab = self.app.borrow().state.tab;
    }

    /// Does what was chosen in the menus and what the menus asked of the frame, and keeps the list of recent files.
    fn after(&mut self, chosen: Option<Chosen<Cmd>>, ctx: &egui::Context) {
        let mut app = self.app.borrow_mut();
        match chosen {
            Some(Chosen::App(cmd)) => app.run_cmd(cmd, ctx),
            Some(Chosen::Recent(path)) => app.open_path(&path),
            Some(Chosen::Dock(action)) => bring_to_front(&mut self.dock, &action),
            None => {}
        }
        for action in std::mem::take(&mut app.pending_dock) {
            let _ = self.dock.apply(action.clone());
            bring_to_front(&mut self.dock, &action);
        }
        for path in std::mem::take(&mut app.recent_added) {
            self.dock.core_mut().recent_mut().push(&path);
        }
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl Shell {
    /// One frame of the window: the keys and the links, the menu bar, the bars, the panels and last the windows.
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (lang, facts) = {
            let mut app = self.app.borrow_mut();
            app.apply_visuals(&ctx);
            app.handle_keys(&ctx);
            app.shot_tick(&ctx);
            app.poll_slice(&ctx);
            app.link_tick(&ctx);
            app.stop_tick(&ctx);
            app.take_dropped(&ctx);
            // the parts as meshes are made again when one moved; what is on the bed is the model of the program
            let _ = app.studio.world_parts();
            if app.studio.take_changed() {
                let a = &mut *app;
                a.studio.sync(&mut a.state);
            }
            // a finished edit is a step of undo; while a button of the pointer is down the edit goes on
            if !ctx.input(|i| i.pointer.any_down()) {
                let a = &mut *app;
                a.history.observe(&a.studio.plate);
            }
            let mut facts = app.menu_facts();
            // in a text field Ctrl+Z and Ctrl+Y are the ones of the text
            if ctx.text_edit_focused() {
                (facts.can_undo, facts.can_redo) = (false, false);
            }
            (app.lang(), facts)
        };
        self.sync_tab();
        {
            let app = self.app.borrow();
            if app.scheme != self.bar_scheme {
                self.bar_scheme = app.scheme.clone();
                self.bar = menu_bar_with_notice(&self.bar_scheme);
                app.apply_entry_keys(&mut self.bar);
            }
        }
        self.dock.set_language(server_ui::view_lang(lang));
        self.dock.set_about(Shell::about(lang));
        self.dock.set_brand(panels::about_brand());
        let notice_on = self
            .app
            .borrow()
            .notice
            .as_ref()
            .is_some_and(Notifier::enabled);
        self.dock.set_menu_state(
            panels::disabled_entries(&facts),
            vec![(NOTICE_ENTRY.to_string(), notice_on)],
        );
        // the menu bar, then the bar of the windows and the bars of the slice and of the state
        let mut chosen = None;
        egui::Panel::top("menu").show(ui, |ui| {
            chosen = self.dock.menu_bar(ui, &self.bar);
        });
        let stop_slot = {
            let mut app = self.app.borrow_mut();
            let shown = app.ribbon_bar(ui);
            if let Some(act) = shown.chosen {
                app.run_ribbon(act, &ctx);
            }
            app.suite_bar(ui);
            app.status_bar(ui);
            app.notice_strip(ui);
            app.stop_strip(ui);
            app.slice_bar(ui);
            shown.stop_slot
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.dock.show(ui));
        self.after(chosen, &ctx);
        self.sync_tab();
        {
            let mut app = self.app.borrow_mut();
            app.help_window(&ctx);
            app.not_yet_window(&ctx);
            app.suite_windows(&ctx);
            app.browser_window(&ctx);
            app.link_confirm_window(&ctx);
            app.stop_button(&ctx, stop_slot);
            app.leave_tick(&ctx);
        }
        // the arrangement is kept in the settings file when it changed
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(LAYOUT_CHECK_EVERY) {
            let pairs = self.dock.core().config_pairs();
            if self.watch.changed(&pairs) {
                self.app.borrow_mut().save_layout(&pairs);
            }
        }
    }
}

/// A panel that was asked for by name is put on show also when it is a tab behind another one (the frame only brings back the hidden ones).
fn bring_to_front(dock: &mut Dock, action: &DockAction) {
    if let DockAction::ShowPanel(id) = action {
        let _ = dock.core_mut().layout_mut().set_active(id);
    }
}

/// The icon of the program, for the title bar and the task bar.
const ICON_PNG: &[u8] = include_bytes!("../images/brand/icon-256.png");

/// Decodes the icon (a PNG of 8 bits per channel with alpha); `None` when it is anything else.
fn decode_icon() -> Option<egui::IconData> {
    let decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some(egui::IconData {
        rgba: buf,
        width: info.width,
        height: info.height,
    })
}

/// The fonts of the system that draw Japanese and Chinese are added to the ones of egui, which have no such letters.
fn install_fonts(ctx: &egui::Context) {
    let candidates = [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/YuGothM.ttc",
        "C:/Windows/Fonts/meiryo.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/System/Library/Fonts/PingFang.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("cjk".into(), Arc::new(FontData::from_owned(bytes)));
            for family in [FontFamily::Monospace, FontFamily::Proportional] {
                fonts.families.entry(family).or_default().push("cjk".into());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

/// Opens the window with the arguments of the command line. With `--shot` it takes the picture and closes by itself; the answer is the reason when the picture could not be written.
pub fn run(config: AppConfig, lang: Lang, args: &WindowArgs) -> Result<(), String> {
    shot::check_request(args)?;
    let mut state = AppState::new(config, lang)
        .map_err(|e| e.to_string())?
        .with_limit_overrides();
    if let Some(id) = &shot::start_printer(args) {
        if !state.select_printer(id) {
            return Err(format!("{id}: no such printer"));
        }
    }
    // a project of the suite given with --open is opened by the window, with the panel of its attachments on view
    let project = args
        .model
        .clone()
        .filter(|m| crate::suitecore::is_project(m));
    if let Some(model) = args.model.as_ref().filter(|_| project.is_none()) {
        if !state.load_model_file(&model.to_string_lossy()) {
            return Err(state.status.text(lang));
        }
    }
    if let Some(tab) = args.window {
        state.tab = tab;
    }
    let outcome: Arc<Mutex<Option<Result<(), String>>>> = Arc::new(Mutex::new(None));
    let shot_state = args.shot.clone().map(|request| ShotState {
        request,
        frame: 0,
        outcome: outcome.clone(),
    });
    let size = args.shot.as_ref().map_or((1360, 860), |r| r.size);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([size.0 as f32, size.1 as f32])
        .with_min_inner_size([900.0, 560.0])
        .with_title("EH3D-PHOENIX-3DP");
    if let Some(icon) = decode_icon() {
        viewport = viewport.with_icon(icon);
    }
    // the card draws only when the settings ask for it; a picture is always taken the usual way
    let renderer = if state.config.canvas_wgpu && args.shot.is_none() {
        eframe::Renderer::Wgpu
    } else {
        eframe::Renderer::Glow
    };
    let options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };
    let start = args.clone();
    eframe::run_native(
        "EH3D-PHOENIX-3DP",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            let mut app = App::new(state, &start, shot_state);
            if let Some(render) = &cc.wgpu_render_state {
                card::install(render);
                app.preview.on_card = true;
            }
            // nothing is asked while the notice is off, and a picture asks nothing
            if start.shot.is_none() {
                let mut notice = Notifier::new(THIS_PROGRAM);
                notice.start();
                app.notice = Some(notice);
            }
            let opened = project.as_deref().is_some_and(|p| app.suite_open(p));
            if start.slice {
                app.slice_blocking();
            }
            // the picture of the Project panel shows the layers of the G-code of the project too
            if start.shot.is_some() && start.panel.as_deref() == Some(pid::PROJECT) {
                app.suite.show_layers = true;
            }
            if let Some(tab) = start.window {
                app.state.tab = tab;
            }
            let mut shell = Shell::new(app, start.window.is_some());
            if opened {
                shell
                    .app
                    .borrow_mut()
                    .pending_dock
                    .push(DockAction::ShowPanel(pid::ATTACHMENTS.to_string()));
            }
            // a panel asked for by name comes after, so it is the one in front
            if let Some(panel) = &start.panel {
                shell
                    .app
                    .borrow_mut()
                    .pending_dock
                    .push(DockAction::ShowPanel(panel.clone()));
            }
            // the list of recent projects lives in the folder of the user; a picture reads and writes none
            if start.shot.is_none() {
                shell.dock.keep_user_recent(Phoenix::Printer3d);
            }
            Ok(Box::new(shell))
        }),
    )
    .map_err(|e| e.to_string())?;
    if args.shot.is_some() {
        let taken = outcome.lock().map_err(|e| e.to_string())?.take();
        return match taken {
            Some(result) => result,
            None => Err("the window closed before the picture was taken".to_owned()),
        };
    }
    Ok(())
}
