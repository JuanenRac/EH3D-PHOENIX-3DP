// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/suite.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The entries of the menu File for a project file of the suite (`.eh3d`): open it, save it and save it under another name without losing a branch, import a model or a program keeping the
//! original, take a file of another branch and extract a branch.
//!
//! The work is done by the functions of the command `project` (`eh3dfile`); here it is decided what the window holds, what goes into the branch and what the person has to agree to
//! first. Only the branch `3dp` is written. A project that was not opened here, a branch that changed since it was read and a signature that a write removes are asked about before
//! anything is written. The G-code of a project is shown (its name, its lines and its temperatures against the chosen printer) and is not loaded into the plan; the start and end
//! G-code it carries are used only when the person ticks them; nothing here sends anything to a printer.

use super::*;
use crate::browse::Want;
use crate::eh3dfile::{
    self, Accels, Contents, FilamentClash, FilamentSide, Heat, Held, Identity, Kept, Opened, Part,
    Review, Speeds, BRANCH,
};
use crate::project_use::{self, Block, Changed, Line};
use crate::suitecore::{self, name_of, ProjectView};
use crate::suitetext::{Said, S};
use p3dp_gcode::{read_motion_for, Motion, RiskKind};
use p3dp_profiles::{Bound, FilamentProfile, PrinterProfile};
use p3dp_slicer::{SliceConfig, UserGcode};

/// The most lines of a block that the question about a project shows.
const SHOWN_LINES: usize = 200;

/// What a project would bring to the slice besides its parts and settings, until the person answers.
#[derive(Debug, Clone)]
pub(super) struct Offer {
    /// The settings with the process profile laid over them, and what that changes.
    pub process: Option<(SliceConfig, Vec<Changed>)>,
    pub start: Option<Block>,
    pub end: Option<Block>,
}

/// Something that writes a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Action {
    Save(PathBuf),
    Import(PathBuf),
    Take(String, String),
}

/// A write that waits for the person to agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pending {
    action: Action,
    pub warnings: Vec<Said>,
}

/// How an entry ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Done,
    /// The window has no project yet: a name has to be asked for.
    NeedsName,
    /// Nothing was written yet: the person has to agree.
    Asked,
    /// It was refused; the window says why.
    Refused,
}

/// The path that is being typed for an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ask {
    Open,
    SaveAs,
    Import,
    Extract,
}

/// The list of the project that is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SuiteList {
    Branches,
    Take,
    Extract,
}

/// What the window keeps about its project file of the suite.
#[derive(Default)]
pub(super) struct SuiteState {
    /// The project the window works on.
    pub file: Option<PathBuf>,
    view: Option<ProjectView>,
    notes: Vec<Said>,
    /// Lines in the words of the program, shown with the notes.
    own_notes: Vec<String>,
    extra: Vec<String>,
    pub pending: Option<Pending>,
    /// The content hash of the branch of the program when it was read or written.
    seen: Option<String>,
    /// What the window held when the branch was read or written, to know what changed since.
    pub(super) loaded: Option<Contents>,
    pub ask: Option<Ask>,
    pub ask_text: String,
    pub extract_branch: String,
    list: Option<SuiteList>,
    was_focused: bool,
    /// The G-code program the project holds, as its name and its bytes.
    program: Option<(String, Vec<u8>)>,
    /// What there is to say about that program with the printer that was chosen when it was looked at.
    review: Option<(String, Review)>,
    /// The start and end G-code the project holds.
    pub blocks: UserGcode,
    /// The person ticked them for the next slice.
    pub use_blocks: bool,
    /// The movements of that program, read once for the printer named when the person asks to see the layers.
    motion: Option<(String, Motion)>,
    /// The person asked to see the layers of the program (the picture mode asks for the picture of that panel).
    pub show_layers: bool,
    /// The layer on view, counted from 0.
    program_layer: usize,
    /// The printer profile as it was before the one of a project lowered it, to be put back.
    untightened: Option<PrinterProfile>,
    /// The process profile and the start and end G-code of the project that are not the ones of the person, until the person answers.
    pub offer: Option<Offer>,
    /// A filament of the project that differs from the one of the database, until the person chooses.
    pub clash: Option<FilamentClash>,
    /// A choice of the person that the project does not hold yet, to be written by the next save.
    unkept: Option<(FilamentClash, FilamentSide)>,
    /// What the project changed in the list of filaments of the window, to be put back: an identifier and what it was (nothing when the project added it).
    filament_undo: Vec<(String, Option<FilamentProfile>)>,
}

/// Leaves out what did not change since the branch was read or written, so a part taken from another branch stays with its reference and the G-code of the project stays with the work.
fn drop_untouched(contents: &mut Contents, loaded: &Contents) {
    if contents.parts == loaded.parts {
        contents.parts = None;
    }
    if contents.settings == loaded.settings {
        contents.settings = None;
    }
    if contents.printer == loaded.printer {
        contents.printer = None;
    }
    if contents.filament == loaded.filament {
        contents.filament = None;
    }
    if contents.start_gcode == loaded.start_gcode {
        contents.start_gcode = None;
    }
    if contents.end_gcode == loaded.end_gcode {
        contents.end_gcode = None;
    }
    if contents.printer_profile == loaded.printer_profile {
        contents.printer_profile = None;
    }
}

/// The figures of a profile that another one gives differently, as `key theirs (yours)`.
fn bounds_text(list: &[Bound]) -> String {
    list.iter()
        .map(|b| format!("{} {} ({})", b.key, b.other, b.own))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Where a point of the bed (mm) is drawn in a rectangle of the window: the bed fits it with its shape kept, and y grows away from the person, so upwards.
fn on_canvas(bed_mm: [f64; 2], rect: egui::Rect, p: [f64; 2]) -> egui::Pos2 {
    let (w, h) = (bed_mm[0].max(1.0) as f32, bed_mm[1].max(1.0) as f32);
    let scale = (rect.width() / w).min(rect.height() / h);
    let left = rect.center().x - w * scale / 2.0;
    let bottom = rect.center().y + h * scale / 2.0;
    egui::pos2(left + p[0] as f32 * scale, bottom - p[1] as f32 * scale)
}

fn risk_word(kind: RiskKind) -> Msg {
    match kind {
        RiskKind::Protection => Msg::RiskProtection,
        RiskKind::Position => Msg::RiskPosition,
        RiskKind::Settings => Msg::RiskSettings,
        RiskKind::Firmware => Msg::RiskFirmware,
    }
}

/// The most lines past the limits that the panel lists one by one.
const LISTED: usize = 5;

impl App {
    fn suite_code(&self) -> &'static str {
        self.lang().code()
    }

    /// Says a message, in the language of the window.
    fn suite_tell(&mut self, said: &Said) {
        self.note = Some(said.text(self.suite_code()));
    }

    fn suite_fail(&mut self, why: String) -> Step {
        self.state.status = Status::Problem(why);
        Step::Refused
    }

    fn suite_refuse(&mut self, word: S) -> Step {
        let line = Said::plain(word).text(self.suite_code());
        self.suite_fail(line)
    }

    /// A refusal of the shared module; the one of a file that another program saved is said in the language of the window.
    fn suite_refusal(&mut self, why: String, target: &Path) -> Step {
        if suitecore::is_changed_refusal(&why) {
            let said = Said(S::ChangedOnDisk, vec![name_of(target)]);
            let line = said.text(self.suite_code());
            return self.suite_fail(line);
        }
        self.suite_fail(why)
    }

    /// Whether the project of the window still holds what was read; `Err` with the step of the refusal when another program saved it. Asked right before a write, because the person
    /// may have taken long to answer a question.
    fn suite_unchanged(&mut self, target: &Path) -> Result<(), Step> {
        let own = self
            .suite
            .file
            .as_deref()
            .is_some_and(|c| suitecore::same_file(c, target));
        match self.suite.seen.clone().filter(|_| own) {
            Some(seen) => {
                suitecore::check_unchanged(target, &seen).map_err(|e| self.suite_refusal(e, target))
            }
            None => Ok(()),
        }
    }

    /// Reads the project again to tell what is out of date now. What the window holds does not change.
    pub(super) fn suite_refresh(&mut self) {
        if let Some(file) = &self.suite.file {
            self.suite.view = suitecore::view(file, BRANCH).ok();
        }
    }

    /// The window forgets its project (a new bed).
    pub(super) fn suite_forget(&mut self) {
        self.suite_untighten();
        self.suite_restore_filaments();
        self.suite = SuiteState::default();
    }

    /// The lines that stay in sight while the window works on a project; the flag marks the ones that ask for attention.
    pub(super) fn suite_banner(&self) -> Vec<(String, bool)> {
        let Some(file) = &self.suite.file else {
            return Vec::new();
        };
        let code = self.suite_code();
        let mut lines = suitecore::banner(file, self.suite.view.as_ref(), BRANCH, code);
        lines.extend(self.suite.notes.iter().map(|n| (n.text(code), false)));
        lines.extend(self.suite.own_notes.iter().map(|n| (n.clone(), false)));
        lines.extend(self.suite.extra.iter().map(|n| (n.clone(), true)));
        lines
    }

    /// The parts of the bed as the branch keeps them.
    fn suite_parts(&self) -> Vec<Part> {
        self.studio
            .plate
            .objects
            .iter()
            .map(|o| Part {
                name: o.name.clone(),
                mesh: o.mesh.clone(),
                pos: Some(o.pos),
                rot_deg: o.rot_deg,
                scale: o.scale,
            })
            .collect()
    }

    /// Puts back the printer profile that the one of a project had lowered.
    fn suite_untighten(&mut self) {
        if let Some(own) = self.suite.untightened.take() {
            if let Some(slot) = self
                .state
                .catalog
                .profiles
                .iter_mut()
                .find(|p| p.id == own.id)
            {
                *slot = own;
            }
        }
    }

    /// Takes out of the list of filaments what a project put there.
    fn suite_restore_filaments(&mut self) {
        self.suite.clash = None;
        for (id, before) in std::mem::take(&mut self.suite.filament_undo) {
            let at = self.filaments.profiles.iter().position(|p| p.id == id);
            match (at, before) {
                (Some(i), Some(before)) => self.filaments.profiles[i] = before,
                (Some(i), None) => {
                    self.filaments.profiles.remove(i);
                    if self.filament_id.as_deref() == Some(id.as_str()) {
                        self.filament_id = None;
                    }
                }
                (None, _) => {}
            }
        }
    }

    /// The person chose between the two filaments of the same name: the choice is taken and kept in the project.
    pub(super) fn suite_choose_filament(&mut self, project: bool) {
        let Some(clash) = self.suite.clash.take() else {
            return;
        };
        let side = if project {
            self.suite_use_project_filament(&clash);
            FilamentSide::Project
        } else {
            FilamentSide::Database
        };
        self.suite_keep_choice(clash, side);
    }

    /// Writes a choice into the project. A project that a write would unsign, or that another program saved, is not written now: the next save does it, after asking.
    fn suite_keep_choice(&mut self, clash: FilamentClash, side: FilamentSide) {
        let Some(file) = self.suite.file.clone() else {
            return;
        };
        let lang = self.lang();
        let unchanged = self
            .suite
            .seen
            .as_deref()
            .is_some_and(|seen| suitecore::check_unchanged(&file, seen).is_ok());
        let limits = self.state.config.limits.clone();
        let done = unchanged.then(|| eh3dfile::keep_choice(&file, &clash, side, false, &limits));
        match done {
            None | Some(Ok(Kept::Signed)) => {
                self.suite.unkept = Some((clash, side));
                self.suite
                    .own_notes
                    .push(Msg::SuiteFilamentChoiceLater.tr(lang).to_string());
            }
            Some(Ok(Kept::Written(_))) => {
                self.suite.view = suitecore::view(&file, BRANCH).ok();
                self.suite.seen = self.suite.view.as_ref().and_then(|v| v.own_hash.clone());
                self.suite
                    .own_notes
                    .push(Msg::SuiteFilamentChoiceKept.tr(lang).to_string());
            }
            Some(Ok(Kept::NotHere)) => {}
            Some(Err(e)) => {
                self.suite_fail(e);
            }
        }
    }

    /// The filament of the project takes the place of the one of the database in this window only; the database is not changed.
    fn suite_use_project_filament(&mut self, clash: &FilamentClash) {
        let lang = self.lang();
        let id = clash.known.id.clone();
        let Some(slot) = self.filaments.profiles.iter_mut().find(|p| p.id == id) else {
            return;
        };
        self.suite
            .filament_undo
            .push((id.clone(), Some(slot.clone())));
        *slot = eh3dfile::filament_in_place(clash);
        let kept = fill(Msg::SuiteFilamentKept.tr(lang), &[&clash.own.id]);
        self.suite.own_notes.retain(|n| *n != kept);
        self.suite.own_notes.push(fill(
            Msg::SuiteFilamentProjectUsed.tr(lang),
            &[&clash.own.id],
        ));
        // what was sliced with the other figures is no longer the G-code of the bed
        self.studio.mark_edited();
        self.sliced_with = None;
    }

    /// The differences between the two filaments and the two answers; closing it with Escape uses the one of the database and keeps nothing, so it is asked again.
    fn suite_filament_window(&mut self, ctx: &egui::Context) {
        let Some(clash) = &self.suite.clash else {
            return;
        };
        let lang = self.lang();
        let accent = col(self.look.accent);
        let mut answer = None;
        egui::Window::new(Msg::SuiteFilamentChooseTitle.tr(lang))
            .id(egui::Id::unique("suite-filament"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(fill(Msg::SuiteFilamentKept.tr(lang), &[&clash.own.id]));
                egui::Grid::new("suite-filament-differences")
                    .num_columns(3)
                    .striped(true)
                    .show(ui, |ui| {
                        for word in [
                            Msg::SuiteFilamentColSetting,
                            Msg::SuiteFilamentColDatabase,
                            Msg::SuiteFilamentColProject,
                        ] {
                            ui.label(egui::RichText::new(word.tr(lang)).color(accent));
                        }
                        ui.end_row();
                        for d in &clash.differences {
                            ui.label(d.key.as_str());
                            ui.label(d.database.as_str());
                            ui.label(d.project.as_str());
                            ui.end_row();
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button(Msg::SuiteFilamentUseDatabase.tr(lang)).clicked() {
                        answer = Some(false);
                    }
                    if ui.button(Msg::SuiteFilamentUseProject.tr(lang)).clicked() {
                        answer = Some(true);
                    }
                });
            });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.suite.clash = None;
            return;
        }
        if let Some(project) = answer {
            self.suite_choose_filament(project);
        }
    }

    /// Lays the printer profile of a project over the one of the person: it can only lower limits and room, for this session, and the settings file is not touched.
    fn suite_tighten(&mut self, theirs: &PrinterProfile) {
        let lang = self.lang();
        let chosen = self.state.printer_id.clone();
        let slot = self
            .state
            .catalog
            .profiles
            .iter_mut()
            .find(|p| p.id == chosen);
        let Some(slot) = slot.filter(|p| p.id == theirs.id) else {
            self.suite
                .own_notes
                .push(fill(Msg::SuiteProfileOther.tr(lang), &[&theirs.id]));
            return;
        };
        let t = slot.tightened_by(theirs);
        if !t.lowered.is_empty() {
            self.suite.untightened = Some(slot.clone());
            *slot = t.profile;
            self.suite.own_notes.push(fill(
                Msg::SuiteProfileLowered.tr(lang),
                &[&bounds_text(&t.lowered)],
            ));
        }
        if !t.refused.is_empty() {
            self.suite.own_notes.push(fill(
                Msg::SuiteProfileNotRaised.tr(lang),
                &[&bounds_text(&t.refused)],
            ));
        }
    }

    /// The start and end G-code the project is to hold: the ones of the files the person named and, where none is named, the ones it already holds.
    fn suite_blocks(&self) -> Result<UserGcode, String> {
        let typed = held::read_user_gcode(&self.start_text, &self.end_text)?;
        Ok(UserGcode {
            start: typed.start.or_else(|| self.suite.blocks.start.clone()),
            end: typed.end.or_else(|| self.suite.blocks.end.clone()),
        })
    }

    /// The work of the window without its G-code. A named file that cannot be read leaves the start and end G-code of the project alone.
    fn suite_work(&self) -> Contents {
        let blocks = self.suite_blocks().ok();
        Contents {
            start_gcode: blocks.as_ref().map(|b| b.start.clone().unwrap_or_default()),
            end_gcode: blocks.map(|b| b.end.unwrap_or_default()),
            parts: Some(self.suite_parts()),
            settings: Some(self.preview.config.clone()),
            printer: (!self.state.printer_id.is_empty()).then(|| self.state.printer_id.clone()),
            filament: self.filament_id.clone(),
            program: None,
            // the profile goes only when its limits are the person's own, and not while a project holds them lower
            printer_profile: (self.state.limits_are_mine() && self.suite.untightened.is_none())
                .then(|| self.state.printer().map(PrinterProfile::to_text))
                .flatten(),
            // the profiles of filament and process of the project stay as they are
            ..Contents::default()
        }
    }

    /// What the window would put into the branch, and what is to be said about what it leaves out. The G-code goes only when it is the one of the bed as it is now.
    pub(super) fn suite_contents(&self, target: &Path) -> (Contents, Vec<Said>) {
        let mut contents = self.suite_work();
        let mut notes = Vec::new();
        if let Some(gcode) = &self.preview.gcode {
            if self.studio.stale || self.studio.is_slicing() || self.preview.plan.is_none() {
                notes.push(Said::plain(S::ProgramNotCurrent));
            } else {
                let stem = target
                    .file_stem()
                    .map_or_else(|| "print".into(), |s| s.to_string_lossy().into_owned());
                contents.program = Some(Held {
                    name: format!("{stem}.gcode"),
                    bytes: gcode.clone().into_bytes(),
                });
            }
        }
        (contents, notes)
    }

    /// Whether the bed or its settings have something the project does not.
    pub(super) fn suite_unsaved(&self) -> bool {
        let mut work = self.suite_work();
        match &self.suite.loaded {
            Some(loaded) => {
                drop_untouched(&mut work, loaded);
                !work.is_empty()
            }
            None => !self.studio.plate.is_empty(),
        }
    }

    /// Opens a project: its branch `3dp` becomes the bed of the window; a project without one leaves the bed empty, so that saving never puts the work of before into it by
    /// accident. A project that cannot be read changes nothing.
    pub(super) fn suite_open(&mut self, path: &Path) -> bool {
        if self.studio.is_slicing() {
            self.suite_refuse(S::Busy);
            return false;
        }
        let found = match suitecore::view(path, BRANCH) {
            Ok(found) => found,
            Err(e) => {
                self.suite_fail(e);
                return false;
            }
        };
        let has_branch = found.branch(BRANCH).is_some();
        let held = if has_branch {
            match eh3dfile::held(path, &self.state.config.limits) {
                Ok(held) => held,
                Err(e) => {
                    self.suite_fail(e);
                    return false;
                }
            }
        } else {
            Opened::default()
        };
        self.suite.notes = held
            .report
            .as_ref()
            .map(suitecore::report_lines)
            .unwrap_or_default();
        self.suite.own_notes = Vec::new();
        self.suite_load(&held);
        if held.blocks.start.is_some() || held.blocks.end.is_some() {
            self.suite
                .own_notes
                .push(Msg::ProjectBlocksNote.tr(self.lang()).to_string());
        }
        self.suite.extra = held
            .warnings
            .iter()
            .filter(|w| !w.starts_with("OUT OF DATE"))
            .chain(&held.notes)
            .cloned()
            .collect();
        self.suite.pending = None;
        self.suite.seen = found.own_hash.clone();
        self.suite.view = Some(found);
        self.suite.file = Some(path.to_path_buf());
        self.suite.loaded = has_branch.then(|| Contents {
            // a file the person had named is a change of this project, to be saved into it
            start_gcode: Some(held.blocks.start.clone().unwrap_or_default()),
            end_gcode: Some(held.blocks.end.clone().unwrap_or_default()),
            ..self.suite_work()
        });
        self.suite_offer(&held);
        // what was on the bed before the project is not brought back by undo
        self.history.reset(&self.studio.plate);
        self.recent_added.push(path.display().to_string());
        self.state.tab = Tab::Prepare;
        self.state.status = Status::Loaded(name_of(path));
        let said = if has_branch {
            Said(S::Opened, vec![name_of(path)])
        } else {
            Said(S::NoWork, vec![name_of(path), BRANCH.to_owned()])
        };
        self.suite_tell(&said);
        true
    }

    /// Puts what the branch holds on the bed. The limits of the person (the most layers, points and lines) stay.
    fn suite_load(&mut self, held: &Opened) {
        let lang = self.lang();
        self.studio.clear_all();
        self.preview.forget();
        self.saved_path = None;
        self.exported_path = None;
        self.sliced_with = None;
        self.suite_untighten();
        self.suite_hold(held);
        self.suite.use_blocks = false;
        self.suite.offer = None;
        if let Some(id) = &held.printer {
            if self.state.catalog.find(id).is_some() {
                self.state.select_printer(id);
            } else {
                self.suite
                    .own_notes
                    .push(fill(Msg::SuitePrinterUnknown.tr(lang), &[id]));
            }
        }
        if let Some(profile) = &held.profile {
            self.suite_tighten(profile);
        }
        // a filament profile of the project is added to the list when the database does not have it; one that the database has with other values is chosen by the person (once: the project keeps
        // the choice while the values are the same), and until then the database is used
        self.suite_restore_filaments();
        self.suite.unkept = None;
        let mut stands_for = None;
        if let Some(own) = &held.filament_profile {
            match eh3dfile::filament_twin(&self.filaments, own).map(|f| f.id.clone()) {
                None => {
                    self.filaments.profiles.push(own.clone());
                    self.suite.filament_undo.push((own.id.clone(), None));
                    self.suite
                        .own_notes
                        .push(fill(Msg::SuiteFilamentFromProject.tr(lang), &[&own.id]));
                }
                Some(known) => {
                    stands_for = Some((own.id.clone(), known));
                    if let Some(clash) = eh3dfile::filament_clash(&self.filaments, own) {
                        self.suite
                            .own_notes
                            .push(fill(Msg::SuiteFilamentKept.tr(lang), &[&own.id]));
                        match eh3dfile::kept_choice(held.filament_choice.as_deref(), &clash) {
                            Some(FilamentSide::Project) => self.suite_use_project_filament(&clash),
                            Some(FilamentSide::Database) => {}
                            None => self.suite.clash = Some(clash),
                        }
                    }
                }
            }
        }
        if let Some(id) = &held.filament {
            // the filament of the work may go by the identifier of the project's profile, which stands for one of the database with the same name
            let id_or_twin = match &stands_for {
                Some((own, known)) if own == id => known,
                _ => id,
            };
            self.filament_id = self.filaments.find(id_or_twin).map(|f| f.id.clone());
            if self.filament_id.is_none() {
                self.suite
                    .own_notes
                    .push(fill(Msg::SuiteFilamentUnknown.tr(lang), &[id]));
            }
        }
        if let Some(settings) = &held.settings {
            let own = self.preview.config.clone();
            self.preview.config = settings.clone();
            self.preview.config.max_layers = own.max_layers;
            self.preview.config.max_points_per_layer = own.max_points_per_layer;
            self.preview.config.max_gcode_lines = own.max_gcode_lines;
            self.preview.config.max_support_samples = own.max_support_samples;
            self.process = None;
            self.pause_text = None;
            self.suite.notes.push(Said::plain(S::LimitsKept));
        }
        let volume = self.volume();
        for part in &held.parts {
            let bed = [volume[0], volume[1]];
            let Some(id) = self.studio.plate.add(&part.name, part.mesh.clone(), bed) else {
                break;
            };
            if let Some(placed) = self.studio.plate.get_mut(id) {
                if let Some(pos) = part.pos {
                    placed.pos = pos;
                }
                placed.rot_deg = part.rot_deg;
                placed.scale = part.scale;
            }
        }
        // a part that was never placed would lie over another one
        if held.parts.len() > 1 && held.parts.iter().any(|p| p.pos.is_none()) {
            self.studio.arrange(volume, &self.state.config);
        }
        self.studio.mark_edited();
        self.studio.fit_next = true;
        self.studio.sync(&mut self.state);
        if held.program.is_some() {
            self.suite
                .own_notes
                .push(Msg::SuiteSliceAgain.tr(lang).to_string());
        }
    }

    /// Looks at what the project brings to the slice and, when it is not what the person has, keeps the question for the window.
    fn suite_offer(&mut self, held: &Opened) {
        let process = match held
            .process_profile_text
            .as_deref()
            .map(|text| project_use::apply_process(&self.preview.config, text))
        {
            Some(Ok((next, changes))) if !changes.is_empty() => Some((next, changes)),
            Some(Err(e)) => {
                self.suite.extra.push(e);
                None
            }
            _ => None,
        };
        // a file of the person that cannot be read is told when the slice is made
        let own = held::read_user_gcode(&self.start_text, &self.end_text).unwrap_or_default();
        let start = Block::of(own.start.as_deref(), held.blocks.start.as_deref());
        let end = Block::of(own.end.as_deref(), held.blocks.end.as_deref());
        if process.is_some() || start.is_some() || end.is_some() {
            self.suite.offer = Some(Offer {
                process,
                start,
                end,
            });
        }
    }

    /// The answer to the question: the slice takes what the project brings, or keeps what the person has. Nothing is written to the project here.
    pub(super) fn suite_use_offer(&mut self, take: bool) {
        let Some(offer) = self.suite.offer.take() else {
            return;
        };
        if !take {
            return;
        }
        // the file the person had named gives way to the block of the project
        if offer.start.is_some() {
            self.start_text.clear();
        }
        if offer.end.is_some() {
            self.end_text.clear();
        }
        self.suite.use_blocks =
            self.suite.blocks.start.is_some() || self.suite.blocks.end.is_some();
        if let Some((next, _)) = offer.process {
            // using the profile of the project is not a change to be saved into it
            if let Some(loaded) = &mut self.suite.loaded {
                if loaded.settings.as_ref() == Some(&self.preview.config) {
                    loaded.settings = Some(next.clone());
                }
            }
            self.preview.config = next;
            self.process = None;
            self.pause_text = None;
        }
        self.studio.mark_edited();
        self.sliced_with = None;
        self.suite
            .own_notes
            .push(Msg::ProjectUseTaken.tr(self.lang()).to_string());
    }

    /// What the project changes, setting by setting and line by line, and the two answers; Escape keeps what the person has.
    fn suite_offer_window(&mut self, ctx: &egui::Context) {
        // one question at a time: the filament goes first; a picture asks nothing
        if self.suite.clash.is_some() || self.shot.is_some() {
            return;
        }
        let Some(offer) = &self.suite.offer else {
            return;
        };
        let lang = self.lang();
        let (good, danger, dim, accent) = (
            col(self.look.good),
            col(self.look.danger),
            col(self.look.dim),
            col(self.look.accent),
        );
        let height = (ctx.content_rect().height() - 220.0).max(120.0);
        let mut answer = None;
        egui::Window::new(Msg::ProjectUseTitle.tr(lang))
            .id(egui::Id::unique("suite-project-use"))
            .collapsible(false)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.add(egui::Label::new(Msg::ProjectUseHint.tr(lang)).wrap());
                egui::ScrollArea::vertical()
                    .id_salt("suite-project-use-scroll")
                    .max_height(height)
                    .show(ui, |ui| {
                        if let Some((_, changes)) = &offer.process {
                            ui.label(egui::RichText::new(Msg::ProjectUseProcess.tr(lang)).strong());
                            egui::Grid::new("suite-project-use-process")
                                .num_columns(3)
                                .striped(true)
                                .show(ui, |ui| {
                                    for word in [
                                        Msg::SuiteFilamentColSetting,
                                        Msg::ProjectUseYours,
                                        Msg::SuiteFilamentColProject,
                                    ] {
                                        ui.label(egui::RichText::new(word.tr(lang)).color(accent));
                                    }
                                    ui.end_row();
                                    for c in changes {
                                        ui.label(c.key.as_str());
                                        ui.label(c.yours.as_str());
                                        ui.label(c.project.as_str());
                                        ui.end_row();
                                    }
                                });
                        }
                        for (title, block) in [
                            (Msg::LblStartGcode, &offer.start),
                            (Msg::LblEndGcode, &offer.end),
                        ] {
                            let Some(block) = block else {
                                continue;
                            };
                            ui.separator();
                            ui.label(egui::RichText::new(title.tr(lang)).strong());
                            for line in block.lines.iter().take(SHOWN_LINES) {
                                let (mark, words, colour) = match line {
                                    Line::Both(t) => (' ', t, dim),
                                    Line::Yours(t) => ('-', t, danger),
                                    Line::Project(t) => ('+', t, good),
                                };
                                let text = egui::RichText::new(format!("{mark} {words}"))
                                    .monospace()
                                    .color(colour);
                                ui.add(egui::Label::new(text).wrap());
                            }
                            if block.lines.len() > SHOWN_LINES {
                                ui.label(format!("... +{}", block.lines.len() - SHOWN_LINES));
                            }
                            for r in &block.risks {
                                let text = format!(
                                    "{} {} - {}",
                                    r.line,
                                    r.command,
                                    risk_word(r.kind).tr(lang)
                                );
                                ui.label(egui::RichText::new(text).color(danger));
                            }
                        }
                    });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(Msg::SuiteFilamentUseProject.tr(lang)).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(Msg::ProjectUseKeep.tr(lang)).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some(false);
        }
        if let Some(take) = answer {
            self.suite_use_offer(take);
        }
    }

    /// Keeps what the window shows of a branch: its G-code program and its start and end G-code.
    fn suite_hold(&mut self, held: &Opened) {
        self.suite.program = held
            .program_file()
            .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
        self.suite.review = None;
        self.suite.motion = None;
        self.suite.program_layer = 0;
        self.suite.blocks = held.blocks.clone();
    }

    /// The start and end G-code of the next slice: the files that are named and, when the person ticked them, the ones of the project where no file is named.
    pub(super) fn slice_blocks(&self) -> Result<UserGcode, String> {
        let mut user = held::read_user_gcode(&self.start_text, &self.end_text)?;
        if self.suite.use_blocks {
            user.start = user.start.or_else(|| self.suite.blocks.start.clone());
            user.end = user.end.or_else(|| self.suite.blocks.end.clone());
        }
        Ok(user)
    }

    /// What names a block in the recipe of a slice: the file that is named or, for a ticked block of the project, a word of its own.
    pub(super) fn recipe_block(&self, typed: &str, of_project: bool) -> String {
        if typed.trim().is_empty() && self.suite.use_blocks && of_project {
            "(project)".to_string()
        } else {
            typed.to_string()
        }
    }

    /// The start and end G-code the project carries: the tick that uses them, what they hold and the button that takes them out at the next save.
    pub(super) fn project_blocks_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let blocks = self.suite.blocks.clone();
        if blocks.start.is_none() && blocks.end.is_none() {
            return;
        }
        ui.checkbox(&mut self.suite.use_blocks, Msg::ProjectBlocksUse.tr(lang));
        let lines = |b: &Option<String>| b.as_ref().map_or(0, |t| t.lines().count()).to_string();
        let counted = fill(
            Msg::ProjectBlocksLines.tr(lang),
            &[&lines(&blocks.start), &lines(&blocks.end)],
        );
        egui::CollapsingHeader::new(counted)
            .id_salt("project_blocks")
            .show(ui, |ui| {
                for text in [&blocks.start, &blocks.end].into_iter().flatten() {
                    ui.label(egui::RichText::new(text.as_str()).monospace().small());
                    ui.separator();
                }
            });
        if ui.button(Msg::ProjectBlocksRemove.tr(lang)).clicked() {
            self.suite.blocks = UserGcode::default();
            self.suite.use_blocks = false;
        }
    }

    /// The G-code program of the project, only to be looked at: its name, its lines and its temperatures against the chosen printer.
    pub(super) fn project_program_section(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let Some((name, bytes)) = &self.suite.program else {
            return;
        };
        let printer = self.state.printer();
        let id = printer.map_or_else(String::new, |p| p.id.clone());
        if self.suite.review.as_ref().is_none_or(|(of, _)| *of != id) {
            self.suite.review = Some((id, eh3dfile::review(name, bytes, printer)));
        }
        let Some((_, review)) = &self.suite.review else {
            return;
        };
        let (good, danger, dim) = (
            col(self.look.good),
            col(self.look.danger),
            col(self.look.dim),
        );
        ui.label(egui::RichText::new(Msg::ProjectProgramTitle.tr(lang)).strong());
        ui.label(fill(
            Msg::ProjectProgramLines.tr(lang),
            &[&review.name, &review.lines.to_string()],
        ));
        match &review.heat {
            Heat::NotText => {
                ui.label(egui::RichText::new(Msg::ProjectProgramNotText.tr(lang)).color(danger));
            }
            Heat::NoPrinter => {
                ui.label(Msg::ProjectProgramNoPrinter.tr(lang));
            }
            Heat::Checked {
                printer,
                violations,
            } if violations.is_empty() => {
                let said = fill(Msg::ProjectProgramHeatOk.tr(lang), &[printer]);
                ui.label(egui::RichText::new(said).color(good));
            }
            Heat::Checked {
                printer,
                violations,
            } => {
                let said = fill(
                    Msg::ProjectProgramHeatBad.tr(lang),
                    &[&violations.len().to_string(), printer],
                );
                ui.label(egui::RichText::new(said).color(danger));
                for v in violations.iter().take(LISTED) {
                    let line = fill(
                        Msg::ProjectProgramLine.tr(lang),
                        &[&v.line.to_string(), &v.error.to_string()],
                    );
                    ui.label(egui::RichText::new(line).small().color(danger));
                }
            }
        }
        match &review.speeds {
            Speeds::NotChecked => {}
            Speeds::NoTopSpeed { printer } => {
                ui.label(
                    egui::RichText::new(fill(Msg::ProjectProgramNoTopSpeed.tr(lang), &[printer]))
                        .small()
                        .color(dim),
                );
            }
            Speeds::Checked {
                printer,
                max_mm_s,
                violations,
            } if violations.is_empty() => {
                let said = fill(
                    Msg::ProjectProgramSpeedOk.tr(lang),
                    &[&max_mm_s.to_string(), printer],
                );
                ui.label(egui::RichText::new(said).color(good));
            }
            Speeds::Checked {
                printer,
                max_mm_s,
                violations,
            } => {
                let said = fill(
                    Msg::ProjectProgramSpeedBad.tr(lang),
                    &[
                        &violations.len().to_string(),
                        &max_mm_s.to_string(),
                        printer,
                    ],
                );
                ui.label(egui::RichText::new(said).color(danger));
                for v in violations.iter().take(LISTED) {
                    let line = fill(
                        Msg::ProjectProgramLine.tr(lang),
                        &[&v.line.to_string(), &v.error.to_string()],
                    );
                    ui.label(egui::RichText::new(line).small().color(danger));
                }
            }
        }
        match &review.accels {
            Accels::NotChecked => {}
            Accels::NoLimit { printer } => {
                ui.label(
                    egui::RichText::new(fill(Msg::ProjectProgramNoAccel.tr(lang), &[printer]))
                        .small()
                        .color(dim),
                );
            }
            Accels::Checked {
                printer,
                max_mm_s2,
                violations,
            } if violations.is_empty() => {
                let said = fill(
                    Msg::ProjectProgramAccelOk.tr(lang),
                    &[&max_mm_s2.to_string(), printer],
                );
                ui.label(egui::RichText::new(said).color(good));
            }
            Accels::Checked {
                printer,
                max_mm_s2,
                violations,
            } => {
                let said = fill(
                    Msg::ProjectProgramAccelBad.tr(lang),
                    &[
                        &violations.len().to_string(),
                        &max_mm_s2.to_string(),
                        printer,
                    ],
                );
                ui.label(egui::RichText::new(said).color(danger));
                for v in violations.iter().take(LISTED) {
                    let line = fill(
                        Msg::ProjectProgramLine.tr(lang),
                        &[&v.line.to_string(), &v.error.to_string()],
                    );
                    ui.label(egui::RichText::new(line).small().color(danger));
                }
            }
        }
        if !review.filament.is_empty() {
            let said = fill(
                Msg::ProjectProgramFilamentBad.tr(lang),
                &[&review.filament.len().to_string()],
            );
            ui.label(egui::RichText::new(said).color(danger));
            for v in review.filament.iter().take(LISTED) {
                let line = fill(
                    Msg::ProjectProgramLine.tr(lang),
                    &[&v.line.to_string(), &v.error.to_string()],
                );
                ui.label(egui::RichText::new(line).small().color(danger));
            }
        }
        if !review.pauses.is_empty() {
            let said = fill(
                Msg::ProjectProgramPauses.tr(lang),
                &[&review.pauses.len().to_string()],
            );
            ui.label(egui::RichText::new(said).small().color(dim));
        }
        if let (Some(moves), Heat::Checked { printer, .. }) = (&review.moves, &review.heat) {
            if moves.outside_count == 0 {
                let said = fill(Msg::ProjectProgramMovesOk.tr(lang), &[printer]);
                ui.label(egui::RichText::new(said).color(good));
            } else {
                let said = fill(
                    Msg::ProjectProgramMovesBad.tr(lang),
                    &[printer, &moves.outside_count.to_string()],
                );
                ui.label(egui::RichText::new(said).color(danger));
                for o in moves.outside.iter().take(LISTED) {
                    let line = fill(
                        Msg::ProjectProgramMoveLine.tr(lang),
                        &[
                            &o.line.to_string(),
                            &o.axis.to_string(),
                            &format!("{:.2}", o.value_mm),
                        ],
                    );
                    ui.label(egui::RichText::new(line).small().color(danger));
                }
            }
            if moves.unfollowed > 0 {
                ui.label(
                    egui::RichText::new(fill(
                        Msg::ProjectProgramUnfollowed.tr(lang),
                        &[&moves.unfollowed.to_string()],
                    ))
                    .small()
                    .color(dim),
                );
            }
        }
        if !review.risks.is_empty() {
            let said = fill(
                Msg::ProjectProgramRisks.tr(lang),
                &[&review.risks.len().to_string()],
            );
            ui.label(egui::RichText::new(said).color(danger));
            for r in review.risks.iter().take(LISTED) {
                let line = format!("{} {} - {}", r.line, r.command, risk_word(r.kind).tr(lang));
                ui.label(egui::RichText::new(line).small().color(danger));
            }
        }
        ui.label(
            egui::RichText::new(Msg::ProjectProgramReadOnly.tr(lang))
                .small()
                .color(dim),
        );
        ui.checkbox(
            &mut self.suite.show_layers,
            Msg::ProjectProgramShowLayers.tr(lang),
        );
        if self.suite.show_layers {
            self.program_layers(ui);
        }
        ui.separator();
    }

    /// The layers of the G-code of the project, drawn from above, one at a time: the lines that lay plastic, the travels faint and what leaves the bed in the colour of a
    /// danger. Only a picture: nothing is loaded into the plan and nothing is sent.
    fn program_layers(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let Some((_, bytes)) = &self.suite.program else {
            return;
        };
        let id = self.state.printer_id.clone();
        let volume = self.volume();
        if self.suite.motion.as_ref().is_none_or(|(of, _)| *of != id) {
            // a program that cannot be read has no layers to draw; the section above says why it was not judged
            let text =
                eh3dfile::program_text_of(bytes, &p3dp_core::Limits::default()).unwrap_or_default();
            let dialect = self
                .state
                .printer()
                .map_or(p3dp_core::Dialect::Marlin, |p| p.dialect);
            self.suite.motion = Some((id, read_motion_for(&text, Some(volume), dialect)));
        }
        let Some((_, motion)) = &self.suite.motion else {
            return;
        };
        let count = motion.layers.len();
        if count == 0 {
            ui.label(Msg::ProjectProgramNoLayers.tr(lang));
            return;
        }
        let mut at = self.suite.program_layer.min(count - 1) + 1;
        ui.add(egui::Slider::new(&mut at, 1..=count).show_value(false));
        self.suite.program_layer = at - 1;
        let layer = &motion.layers[at - 1];
        ui.label(fill(
            Msg::ProjectProgramLayer.tr(lang),
            &[
                &at.to_string(),
                &count.to_string(),
                &format!("{:.2}", layer.z_mm),
            ],
        ));
        let side = ui.available_width().clamp(120.0, 300.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let bed = [volume[0], volume[1]];
        let corner = on_canvas(bed, rect, [0.0, 0.0]);
        let far = on_canvas(bed, rect, bed);
        painter.rect_stroke(
            egui::Rect::from_two_pos(corner, far),
            0.0,
            egui::Stroke::new(1.0, col(self.look.dim)),
            egui::StrokeKind::Inside,
        );
        let outside = |p: &[f64; 2]| p[0] < 0.0 || p[1] < 0.0 || p[0] > bed[0] || p[1] > bed[1];
        let travel = col(self.look.dim).gamma_multiply(0.35);
        for (segments, colour) in [
            (&layer.travels, travel),
            (&layer.extrusions, col(self.look.accent)),
        ] {
            for s in segments {
                let colour = if outside(&s[0]) || outside(&s[1]) {
                    col(self.look.danger)
                } else {
                    colour
                };
                painter.line_segment(
                    [on_canvas(bed, rect, s[0]), on_canvas(bed, rect, s[1])],
                    egui::Stroke::new(1.0, colour),
                );
            }
        }
    }

    /// The name offered for a project that is saved for the first time or under another name.
    pub(super) fn suite_suggested_name(&self) -> String {
        let stem = self
            .suite
            .file
            .as_deref()
            .and_then(Path::file_stem)
            .map(|s| s.to_string_lossy().into_owned())
            .or_else(|| {
                let first = self.studio.plate.objects.first()?;
                Path::new(&first.name)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "job".to_owned());
        format!("{stem}.eh3d")
    }

    /// The name of the folder offered to extract a branch into.
    pub(super) fn suite_extract_name(&self) -> String {
        let stem = self
            .suite
            .file
            .as_deref()
            .and_then(Path::file_stem)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "job".to_owned());
        format!("{stem}-{}", self.suite.extract_branch.replace('/', "-"))
    }

    /// Saves into the project of the window, or says that it has none.
    pub(super) fn suite_save(&mut self) -> Step {
        match self.suite.file.clone() {
            Some(file) => self.suite_run(Action::Save(file), false),
            None => Step::NeedsName,
        }
    }

    /// Saves under another name. A new file gets every branch of the project that is open; a file that is there keeps its own branches and only `3dp` is written, once the person
    /// agreed.
    pub(super) fn suite_save_as(&mut self, target: &Path) -> Step {
        self.suite_run(Action::Save(suitecore::with_extension(target)), false)
    }

    /// Keeps the original of a model or a program of another program in the project.
    pub(super) fn suite_import(&mut self, source: &Path) -> Step {
        self.suite_run(Action::Import(source.to_path_buf()), false)
    }

    /// Takes a file of another branch into the project, with the reference that tells later when it is out of date.
    pub(super) fn suite_take(&mut self, branch: &str, rel: &str) -> Step {
        self.suite_run(Action::Take(branch.to_owned(), rel.to_owned()), false)
    }

    /// The person agreed to the write that was waiting.
    pub(super) fn suite_confirm(&mut self) -> Step {
        match self.suite.pending.take() {
            Some(pending) => self.suite_run(pending.action, true),
            None => Step::Refused,
        }
    }

    /// The person did not agree: nothing was written and nothing is.
    pub(super) fn suite_cancel(&mut self) {
        self.suite.pending = None;
    }

    /// Writes the files of a branch into a folder; a file that is there is never written over.
    pub(super) fn suite_extract(&mut self, branch: &str, dir: &Path) -> bool {
        let Some(file) = self.suite.file.clone() else {
            self.suite_refuse(S::NeedProject);
            return false;
        };
        match eh3dfile::extract(&file, branch, dir) {
            Ok(count) => {
                let said = Said(
                    S::Extracted,
                    vec![count.to_string(), dir.display().to_string()],
                );
                self.suite_tell(&said);
                true
            }
            Err(e) => {
                self.suite_fail(e);
                false
            }
        }
    }

    /// Asks for the agreement of the person when there is something to agree to.
    fn suite_ask(&mut self, target: &Path, action: &Action) -> Option<Step> {
        let found = suitecore::warnings(
            target,
            self.suite.file.as_deref(),
            self.suite.seen.as_deref(),
            BRANCH,
        );
        match found {
            Ok(warnings) if warnings.is_empty() => None,
            Ok(warnings) => {
                self.suite.pending = Some(Pending {
                    action: action.clone(),
                    warnings,
                });
                Some(Step::Asked)
            }
            Err(e) => Some(self.suite_refusal(e, target)),
        }
    }

    fn suite_run(&mut self, action: Action, agreed: bool) -> Step {
        self.suite.pending = None;
        match &action {
            Action::Save(target) => self.suite_write(target, &action, agreed),
            Action::Import(_) | Action::Take(_, _) => self.suite_bring(&action, agreed),
        }
    }

    /// An import and a take: no slice running, a project, nothing on the bed that the project does not have (the bed is read again afterwards) and the agreement of the person when
    /// there is something to agree to.
    fn suite_bring(&mut self, action: &Action, agreed: bool) -> Step {
        if self.studio.is_slicing() {
            return self.suite_refuse(S::Busy);
        }
        let Some(file) = self.suite.file.clone() else {
            return self.suite_refuse(S::NeedProject);
        };
        if self.suite_unsaved() {
            let line = Msg::SuiteSaveFirst.tr(self.lang()).to_string();
            return self.suite_fail(line);
        }
        if !agreed {
            if let Some(step) = self.suite_ask(&file, action) {
                return step;
            }
        }
        if let Err(step) = self.suite_unchanged(&file) {
            return step;
        }
        let limits = self.state.config.limits.clone();
        let done = match action {
            Action::Import(source) => {
                eh3dfile::import_file(&file, source, &Identity::default(), &limits)
                    .map(|(report, said)| (said, Said(S::Imported, vec![report.source.name])))
            }
            Action::Take(branch, name) => eh3dfile::take(&file, branch, name, &limits)
                .map(|(_, said)| (said, Said(S::Taken, vec![branch.clone(), name.clone()]))),
            Action::Save(_) => return Step::Refused,
        };
        match done {
            Ok((said, told)) => {
                if !self.suite_open(&file) {
                    return Step::Refused;
                }
                let (words, other) = suitecore::notices(&said);
                self.suite.notes.extend(words);
                self.suite.extra.extend(other);
                self.suite_tell(&told);
                Step::Done
            }
            Err(e) => self.suite_fail(e),
        }
    }

    fn suite_write(&mut self, target: &Path, action: &Action, agreed: bool) -> Step {
        if !suitecore::is_project(target) {
            return self.suite_refuse(S::NeedExtension);
        }
        // a named start or end G-code that cannot be read is told, not left out in silence
        if let Err(e) = self.suite_blocks() {
            return self.suite_fail(e);
        }
        let (mut contents, notes) = self.suite_contents(target);
        let current = self.suite.file.clone();
        let same = current
            .as_deref()
            .is_some_and(|c| suitecore::same_file(c, target));
        let copy_from = current.filter(|c| !target.exists() && c.is_file());
        // the file that will be written, or the one that is copied to it, is the project of the window: only what changed since goes
        let untouched = match (&self.suite.file, &self.suite.seen) {
            (Some(file), Some(seen)) => suitecore::check_unchanged(file, seen).is_ok(),
            _ => true,
        };
        if (same || copy_from.is_some()) && untouched {
            if let Some(loaded) = &self.suite.loaded {
                drop_untouched(&mut contents, loaded);
            }
        }
        // what the branch has already, in the file that will be written or in the one that is copied to it
        let base = if target.exists() {
            Some(target.to_path_buf())
        } else {
            copy_from.clone()
        };
        if let Some(base) = &base {
            let found = match suitecore::view(base, BRANCH) {
                Ok(found) => found,
                Err(e) => return self.suite_fail(e),
            };
            if found.branch(BRANCH).is_some() {
                match eh3dfile::held(base, &self.state.config.limits) {
                    Ok(held) => contents = eh3dfile::changes(contents, &held),
                    Err(e) => return self.suite_fail(e),
                }
            }
        }
        // a choice of filament that the project does not hold yet is written with this save
        let keep = self.suite.unkept.clone();
        let writes = !contents.is_empty() || keep.is_some();
        if !writes && copy_from.is_none() {
            if !same {
                return self.suite_refuse(S::NothingToSave);
            }
            self.suite.notes = notes;
            self.suite_tell(&Said::plain(S::NothingNew));
            return Step::Done;
        }
        if writes && !agreed {
            if let Some(step) = self.suite_ask(target, action) {
                return step;
            }
        }
        if writes {
            if let Err(step) = self.suite_unchanged(target) {
                return step;
            }
        }
        if let Some(from) = &copy_from {
            if let Err(e) = suitecore::copy_project(from, target) {
                return self.suite_fail(e);
            }
        }
        let mut said = if contents.is_empty() {
            Vec::new()
        } else {
            let limits = self.state.config.limits.clone();
            match eh3dfile::save_contents(target, &contents, &Identity::default(), &limits) {
                Ok(said) => said.unwrap_or_default(),
                Err(e) => {
                    // a copy that could not be written to is not left behind
                    if copy_from.is_some() {
                        let _ = std::fs::remove_file(target);
                    }
                    return self.suite_fail(e);
                }
            }
        };
        if let Some((clash, side)) = keep {
            let limits = self.state.config.limits.clone();
            // the person has agreed to what there was to agree to
            match eh3dfile::keep_choice(target, &clash, side, true, &limits) {
                Ok(Kept::Written(more)) => said.extend(more),
                Ok(Kept::Signed | Kept::NotHere) => {}
                Err(e) => return self.suite_fail(e),
            }
            self.suite.unkept = None;
        }
        let (words, other) = suitecore::notices(&said);
        self.suite.file = Some(target.to_path_buf());
        self.suite.view = suitecore::view(target, BRANCH).ok();
        self.suite.seen = self.suite.view.as_ref().and_then(|v| v.own_hash.clone());
        self.suite.notes = notes;
        self.suite.notes.extend(words);
        self.suite.own_notes = Vec::new();
        self.suite.extra = other;
        // what the window shows of the project is what the file holds now
        if let Ok(held) = eh3dfile::held(target, &self.state.config.limits) {
            self.suite_hold(&held);
        }
        self.suite.loaded = Some(self.suite_work());
        self.recent_added.push(target.display().to_string());
        self.state.status = Status::Saved(name_of(target));
        self.suite_tell(&Said(S::Saved, vec![BRANCH.to_owned(), name_of(target)]));
        Step::Done
    }

    /// Asks for the path of an entry.
    pub(super) fn suite_prompt(&mut self, ask: Ask) {
        self.suite.ask_text = match ask {
            Ask::SaveAs => self.suite_suggested_name(),
            Ask::Extract => self.suite_extract_name(),
            Ask::Open | Ask::Import => String::new(),
        };
        self.suite.ask = Some(ask);
    }

    /// Does what the typed path was asked for.
    pub(super) fn suite_answer(&mut self) {
        let Some(ask) = self.suite.ask else {
            return;
        };
        let text = self.suite.ask_text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.suite.ask = None;
        let path = PathBuf::from(text);
        match ask {
            Ask::Open => {
                self.open_project(&path);
            }
            Ask::SaveAs => {
                self.suite_save_as(&path);
            }
            Ask::Import => {
                self.suite_import(&path);
            }
            Ask::Extract => {
                let branch = self.suite.extract_branch.clone();
                self.suite_extract(&branch, &path);
            }
        }
    }

    /// The entry Save: into the project of the window, or a name is asked for.
    pub(super) fn suite_save_entry(&mut self) {
        if self.suite_save() == Step::NeedsName {
            self.suite_prompt(Ask::SaveAs);
        }
    }

    /// Shows a list of the project, read again.
    pub(super) fn suite_show_list(&mut self, list: SuiteList) {
        if self.suite.file.is_none() {
            self.suite_refuse(S::NeedProject);
            return;
        }
        self.suite_refresh();
        self.suite.list = Some(list);
    }

    /// The project stays in sight under the top bar: its name, what is out of date, what a write would unsign and what was last done. It is read again when the window gets the
    /// keyboard back, so what another program changed is told.
    pub(super) fn suite_bar(&mut self, ui: &mut egui::Ui) {
        let focused = ui.ctx().input(|i| i.focused);
        if focused && !self.suite.was_focused {
            self.suite_refresh();
        }
        self.suite.was_focused = focused;
        let lines = self.suite_banner();
        if lines.is_empty() {
            return;
        }
        let (danger, dim) = (col(self.look.danger), col(self.look.dim));
        egui::Panel::top("suite").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (text, attention) in lines {
                    let text = egui::RichText::new(text);
                    ui.label(if attention {
                        text.strong().color(danger)
                    } else {
                        text.color(dim)
                    });
                    ui.separator();
                }
            });
        });
    }

    /// The question for a path, the lists of the project and the question before a write.
    pub(super) fn suite_windows(&mut self, ctx: &egui::Context) {
        self.suite_path_window(ctx);
        self.suite_list_window(ctx);
        self.suite_confirm_window(ctx);
        self.suite_filament_window(ctx);
        self.suite_offer_window(ctx);
    }

    fn suite_path_window(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.suite.ask else {
            return;
        };
        let lang = self.lang();
        let code = self.suite_code();
        let (title, label, button) = match ask {
            Ask::Open => (S::MenuOpen, Msg::SuiteFilePath, Msg::Open.tr(lang)),
            Ask::SaveAs => (S::MenuSaveAs, Msg::SuiteFilePath, Msg::Save.tr(lang)),
            Ask::Import => (S::MenuImport, Msg::SuiteFilePath, Msg::Open.tr(lang)),
            Ask::Extract => (S::MenuExtract, Msg::SuiteFolderPath, S::Extract.tr(code)),
        };
        let mut answer = None;
        egui::Window::new(title.tr(code))
            .id(egui::Id::unique("suite-path"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(label.tr(lang));
                ui.add(egui::TextEdit::singleline(&mut self.suite.ask_text).desired_width(420.0));
                // a folder is typed; a file can be chosen from the list
                match ask {
                    Ask::Open => self.browse_button(ui, Want::SuiteOpen),
                    Ask::SaveAs => self.browse_button(ui, Want::SuiteSave),
                    Ask::Import => self.browse_button(ui, Want::SuiteImport),
                    Ask::Extract => {}
                }
                ui.horizontal(|ui| {
                    if ui.button(button).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(Msg::CancelAction.tr(lang)).clicked() {
                        answer = Some(false);
                    }
                });
            });
        // while the list of files is open the keys are its own
        let keys = self.browser.is_none();
        if keys && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            answer = Some(true);
        }
        if keys && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some(false);
        }
        match answer {
            Some(true) => self.suite_answer(),
            Some(false) => self.suite.ask = None,
            None => {}
        }
    }

    fn suite_list_window(&mut self, ctx: &egui::Context) {
        let Some(list) = self.suite.list else {
            return;
        };
        let Some(view) = self.suite.view.clone() else {
            self.suite.list = None;
            return;
        };
        let code = self.suite_code();
        let (accent, danger) = (col(self.look.accent), col(self.look.danger));
        let title = match list {
            SuiteList::Branches => S::MenuBranches,
            SuiteList::Take => S::MenuTake,
            SuiteList::Extract => S::MenuExtract,
        };
        let mut take = None;
        let mut extract = None;
        let mut again = false;
        let mut close = false;
        egui::Window::new(title.tr(code))
            .id(egui::Id::unique("suite-list"))
            .collapsible(false)
            .default_size([620.0, 360.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| match list {
                        SuiteList::Branches => {
                            egui::Grid::new("suite-branches")
                                .num_columns(5)
                                .striped(true)
                                .show(ui, |ui| {
                                    for word in [
                                        S::ColBranch,
                                        S::ColApp,
                                        S::ColFormat,
                                        S::ColFiles,
                                        S::ColState,
                                    ] {
                                        ui.label(egui::RichText::new(word.tr(code)).color(accent));
                                    }
                                    ui.end_row();
                                    for b in &view.branches {
                                        ui.label(b.id.as_str());
                                        ui.label(b.app.as_str());
                                        ui.label(b.format.as_str());
                                        ui.label(b.files.to_string());
                                        let state =
                                            egui::RichText::new(suitecore::state_text(b, code));
                                        ui.label(if b.stale.is_empty() {
                                            state
                                        } else {
                                            state.color(danger)
                                        });
                                        ui.end_row();
                                    }
                                });
                        }
                        SuiteList::Take => {
                            if view.takeable.is_empty() {
                                ui.label(S::NothingToTake.tr(code));
                            } else {
                                ui.label(S::ChooseFile.tr(code));
                            }
                            for (branch, name) in &view.takeable {
                                if ui
                                    .selectable_label(false, format!("{branch}/{name}"))
                                    .clicked()
                                {
                                    take = Some((branch.clone(), name.clone()));
                                }
                            }
                        }
                        SuiteList::Extract => {
                            ui.label(S::ChooseBranch.tr(code));
                            for b in &view.branches {
                                if ui.selectable_label(false, b.id.as_str()).clicked() {
                                    extract = Some(b.id.clone());
                                }
                            }
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(S::ReadAgain.tr(code)).clicked() {
                        again = true;
                    }
                    if ui.button(S::Close.tr(code)).clicked() {
                        close = true;
                    }
                });
            });
        if again {
            self.suite_refresh();
        }
        if close {
            self.suite.list = None;
        }
        if let Some((branch, name)) = take {
            self.suite.list = None;
            self.suite_take(&branch, &name);
        }
        if let Some(branch) = extract {
            self.suite.list = None;
            self.suite.extract_branch = branch;
            self.suite_prompt(Ask::Extract);
        }
    }

    fn suite_confirm_window(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.suite.pending else {
            return;
        };
        let code = self.suite_code();
        let lines: Vec<String> = pending.warnings.iter().map(|w| w.text(code)).collect();
        let cancel = Msg::CancelAction.tr(self.lang());
        let danger = col(self.look.danger);
        let mut answer = None;
        egui::Window::new(S::ConfirmTitle.tr(code))
            .id(egui::Id::unique("suite-confirm"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                for line in &lines {
                    ui.label(egui::RichText::new(line.as_str()).color(danger));
                }
                ui.horizontal(|ui| {
                    if ui.button(S::Write.tr(code)).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(cancel).clicked() {
                        answer = Some(false);
                    }
                });
            });
        // Escape says no; no button has the keyboard, so Enter does not write
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                self.suite_confirm();
            }
            Some(false) => self.suite_cancel(),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eh3d_container::AtomicOptions;
    use eh3d_project::{
        BranchUpdate, Ed25519Signer, NewProject, OpenOptions, Project, SaveOptions, Writer,
    };
    use p3dp_core::mesh::cube;
    use p3dp_formats::{write_mesh, Format};
    use std::collections::BTreeMap;
    use std::fs;

    fn folder(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("p3dp_suitewin_{}_{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn model(dir: &Path, name: &str, size: f64) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, write_mesh(&cube(size), Format::Stl, "").unwrap()).unwrap();
        path
    }

    fn write_branch(path: &Path, branch: &str, entries: &[(&str, &[u8])]) {
        let project = Project::open(path, &OpenOptions::default()).unwrap();
        let mut update = BranchUpdate::new(branch, "1.0", "0.1.0");
        for (rel, bytes) in entries {
            update = update.with_entry(rel, bytes);
        }
        let writer = Writer::new(branch, &[branch]);
        project
            .save_branch(&writer, update, &SaveOptions::default())
            .unwrap();
    }

    /// A made-up project with the branches of other programs and none of this one.
    fn foreign(path: &Path) {
        let new = NewProject {
            id: "00000000-0000-4000-8000-000000000033".into(),
            name: "Made up".into(),
            units: "millimetres".into(),
            created: None,
        };
        Project::create(
            path,
            new,
            &OpenOptions::default(),
            &AtomicOptions::default(),
        )
        .unwrap();
        let boxed = write_mesh(&cube(8.0), Format::Stl, "").unwrap();
        write_branch(path, "cad", &[("box.stl", &boxed)]);
        write_branch(path, "x-vendor", &[("blob", b"anything")]);
    }

    /// Every file of every branch but `3dp`.
    fn others(path: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut project = Project::open(path, &OpenOptions::default()).unwrap();
        let names: Vec<(String, String)> = project
            .branches()
            .filter(|b| b.id != BRANCH)
            .flat_map(|b| b.files.keys().map(|f| (b.id.clone(), f.clone())))
            .collect();
        names
            .into_iter()
            .map(|(b, f)| (format!("{b}/{f}"), project.read_entry(&b, &f).unwrap()))
            .collect()
    }

    fn window() -> App {
        let state = AppState::new(AppConfig::default(), Lang::En).unwrap();
        App::new(state, &WindowArgs::default(), None)
    }

    fn with_part(dir: &Path, name: &str) -> App {
        let mut a = window();
        a.open_path(&model(dir, name, 10.0).display().to_string());
        assert_eq!(a.studio.plate.len(), 1, "{:?}", a.state.status);
        a
    }

    fn problem(a: &App) -> String {
        match &a.state.status {
            Status::Problem(p) => p.clone(),
            other => panic!("no problem is told: {other:?}"),
        }
    }

    fn warned(a: &App) -> Vec<S> {
        let pending = a.suite.pending.as_ref().expect("a write waits");
        pending.warnings.iter().map(|n| n.0).collect()
    }

    #[test]
    fn the_bed_is_saved_into_a_new_project_and_opened_again() {
        let d = folder("new");
        let mut a = with_part(&d, "part.stl");
        a.studio.plate.selected_mut().unwrap().rot_deg = [0.0, 0.0, 30.0];
        assert_eq!(a.suite_save(), Step::NeedsName);
        assert_eq!(a.suite_suggested_name(), "part.eh3d");
        assert!(a.suite_banner().is_empty());
        assert_eq!(a.suite_save_as(&d.join("job.zip")), Step::Refused);
        assert_eq!(a.suite_save_as(&d.join("job")), Step::Done);
        let project = d.join("job.eh3d");
        assert_eq!(a.suite.file.as_deref(), Some(project.as_path()));
        // nothing changed: nothing is written
        let before = fs::read(&project).unwrap();
        assert_eq!(a.suite_save(), Step::Done);
        assert_eq!(fs::read(&project).unwrap(), before);

        let mut b = window();
        b.open_path(&project.display().to_string());
        assert_eq!(b.suite_parts(), a.suite_parts());
        assert_eq!(b.preview.config, a.preview.config);
        assert_eq!(b.state.printer_id, a.state.printer_id);
        assert!(b.suite_banner()[0].0.contains("job.eh3d"));
        assert_eq!(b.suite_save(), Step::Done);
        assert_eq!(fs::read(&project).unwrap(), before);
        // a new bed forgets the project, so that it is not written over by accident
        b.run_cmd(Cmd::Std(StdAction::New), &egui::Context::default());
        assert!(b.suite.file.is_none());
        assert_eq!(b.suite_save(), Step::NeedsName);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_g_code_goes_only_when_it_is_the_one_of_the_bed() {
        let d = folder("gcode");
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-p1s"));
        a.slice_blocking();
        assert!(a.preview.gcode.is_some(), "{:?}", a.preview.error);
        a.studio.stale = false;
        let project = d.join("job.eh3d");
        assert_eq!(a.suite_save_as(&project), Step::Done);
        let limits = a.state.config.limits.clone();
        let held = eh3dfile::held(&project, &limits).unwrap();
        assert_eq!(held.program.as_deref(), Some("programs/job.gcode"));
        // a part that moved makes the G-code of before not the one of the bed: it leaves the project
        a.studio.plate.selected_mut().unwrap().pos = [50.0, 50.0];
        a.studio.mark_edited();
        assert_eq!(a.suite_save(), Step::Done);
        assert!(eh3dfile::held(&project, &limits).unwrap().program.is_none());
        assert!(a
            .suite_banner()
            .iter()
            .any(|(l, _)| l.contains("not put in the project")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_start_and_end_g_code_of_a_project_are_used_only_when_ticked_and_can_be_taken_out() {
        let d = folder("blocks");
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-p1s"));
        let start = d.join("start.gcode");
        fs::write(&start, "G92 E0\nG1 E5\n").unwrap();
        a.start_text = start.display().to_string();
        let project = d.join("job.eh3d");
        assert_eq!(a.suite_save_as(&project), Step::Done);
        let limits = a.state.config.limits.clone();
        let held = eh3dfile::held(&project, &limits).unwrap();
        assert_eq!(held.blocks.start.as_deref(), Some("G92 E0\nG1 E5\n"));

        let mut b = window();
        assert!(b.suite_open(&project));
        assert!(!b.suite.use_blocks);
        assert!(b.suite_banner().iter().any(|(l, _)| l.contains("G-code")));
        assert_eq!(b.slice_blocks().unwrap(), UserGcode::default());
        let off = b.recipe();
        b.suite.use_blocks = true;
        assert_eq!(b.slice_blocks().unwrap().start, held.blocks.start);
        assert!(off != b.recipe());
        b.slice_blocking();
        assert!(
            b.preview
                .gcode
                .as_ref()
                .unwrap()
                .contains("; your start G-code"),
            "{:?}",
            b.preview.error
        );
        // taken out, and the next save writes that
        b.suite.blocks = UserGcode::default();
        b.suite.use_blocks = false;
        b.studio.stale = true;
        assert_eq!(b.suite_save(), Step::Done);
        assert!(eh3dfile::held(&project, &limits)
            .unwrap()
            .blocks
            .start
            .is_none());
        // a named file that is not there stops the save and nothing is written
        let before = fs::read(&project).unwrap();
        b.start_text = d.join("gone.gcode").display().to_string();
        assert_eq!(b.suite_save(), Step::Refused);
        assert_eq!(fs::read(&project).unwrap(), before);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_process_and_the_g_code_of_a_project_are_shown_and_used_when_the_person_agrees() {
        let d = folder("offer");
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-p1s"));
        let start = d.join("start.gcode");
        fs::write(&start, "G92 E0\nG1 E5\n").unwrap();
        a.start_text = start.display().to_string();
        let project = d.join("job.eh3d");
        assert_eq!(a.suite_save_as(&project), Step::Done);
        let limits = a.state.config.limits.clone();
        let profile = Contents {
            process_profile: Some("perimeters = 6\n".to_string()),
            ..Contents::default()
        };
        eh3dfile::save_contents(&project, &profile, &Identity::default(), &limits).unwrap();

        let mut b = window();
        assert!(b.suite_open(&project));
        let offer = b.suite.offer.clone().expect("a question waits");
        let (_, changes) = offer.process.expect("the process differs");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].key, "perimeters");
        assert_eq!(
            offer.start.expect("the block differs").text(),
            "+ G92 E0\n+ G1 E5"
        );
        assert!(offer.end.is_none());
        // the question is drawn in every language
        let ctx = egui::Context::default();
        for lang in Lang::ALL {
            b.state.lang = lang;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let ctx = ui.ctx().clone();
                b.suite_windows(&ctx);
            });
            out.textures_delta.clear();
        }
        let own = b.preview.config.clone();
        b.suite_use_offer(false);
        assert!(b.suite.offer.is_none() && !b.suite.use_blocks);
        assert_eq!(b.preview.config, own);

        assert!(b.suite_open(&project));
        b.suite_use_offer(true);
        assert_eq!(b.preview.config.perimeters, 6);
        assert!(b.suite.use_blocks);
        // using them is not a change of the project
        let before = fs::read(&project).unwrap();
        assert_eq!(b.suite_save(), Step::Done);
        assert_eq!(fs::read(&project).unwrap(), before);
        b.slice_blocking();
        assert!(
            b.preview
                .gcode
                .as_ref()
                .is_some_and(|g| g.contains("; your start G-code")),
            "{:?}",
            b.preview.error
        );
        // a new bed forgets the question and what was taken
        b.run_cmd(Cmd::Std(StdAction::New), &egui::Context::default());
        assert!(b.suite.offer.is_none() && !b.suite.use_blocks);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_g_code_of_a_project_is_shown_with_its_temperatures_and_fits_a_narrow_panel() {
        let d = folder("shown");
        let project = d.join("job.eh3d");
        let hot = d.join("a-program-with-a-rather-long-name-of-its-own.gcode");
        fs::write(&hot, "G28\nM104 S999\nM140 S60\n").unwrap();
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-p1s"));
        let start = d.join("start.gcode");
        fs::write(&start, "G92 E0\n").unwrap();
        a.start_text = start.display().to_string();
        assert_eq!(a.suite_save_as(&project), Step::Done);
        assert_eq!(a.suite_import(&hot), Step::Done, "{:?}", a.state.status);
        assert!(a.suite.program.is_some());
        let ctx = egui::Context::default();
        for lang in Lang::ALL {
            a.state.lang = lang;
            let mut width = 0.0f32;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 900.0),
                )),
                ..egui::RawInput::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ui.allocate_ui(egui::vec2(300.0, 800.0), |ui| {
                    ui.set_max_width(300.0);
                    a.project_program_section(ui);
                    a.project_blocks_section(ui);
                    width = ui.min_rect().width();
                });
            });
            out.textures_delta.clear();
            assert!(width > 0.0 && width <= 301.0, "{}: {width}", lang.code());
        }
        let Some((_, review)) = &a.suite.review else {
            panic!("the program was not looked at");
        };
        assert!(
            matches!(&review.heat, Heat::Checked { violations, .. } if violations.len() == 1),
            "{review:?}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_feed_rates_of_a_project_are_shown_against_the_top_speed_and_fit_a_narrow_panel() {
        let d = folder("speeds");
        let project = d.join("job.eh3d");
        let fast = d.join("fast.gcode");
        // 60000 mm/min is 1000 mm/s; the top speed of the A1 is 500
        fs::write(&fast, "G28\nG1 X10 F6000\nG1 X20 F60000\n").unwrap();
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-a1"));
        assert_eq!(a.suite_save_as(&project), Step::Done);
        assert_eq!(a.suite_import(&fast), Step::Done, "{:?}", a.state.status);
        let width = widest(&mut a, App::project_program_section);
        assert!(width > 0.0 && width <= 301.0, "{width}");
        let Some((_, review)) = &a.suite.review else {
            panic!("the program was not looked at");
        };
        assert!(
            matches!(
                &review.speeds,
                Speeds::Checked { max_mm_s, violations, .. }
                    if *max_mm_s == 500.0 && violations.len() == 1 && violations[0].line == 3
            ),
            "{review:?}"
        );
        // a printer whose maker states no top speed judges nothing, and says so
        assert!(a.state.select_printer("prusa-mk4s"));
        let width = widest(&mut a, App::project_program_section);
        assert!(width > 0.0 && width <= 301.0, "{width}");
        let Some((_, review)) = &a.suite.review else {
            panic!("the program was not looked at");
        };
        assert!(
            matches!(&review.speeds, Speeds::NoTopSpeed { printer } if printer == "prusa-mk4s"),
            "{review:?}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_accelerations_of_a_project_are_shown_against_the_limit_and_fit_a_narrow_panel() {
        let d = folder("accels");
        let project = d.join("job.eh3d");
        let quick = d.join("quick.gcode");
        let max = p3dp_profiles::motion_limits("bambu-lab-a1")
            .unwrap()
            .max_acceleration_mm_s2
            .expect("the maker states an acceleration for the A1");
        fs::write(&quick, format!("G28\nM204 S{}\nM204 P100\n", max * 10.0)).unwrap();
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-a1"));
        assert_eq!(a.suite_save_as(&project), Step::Done);
        assert_eq!(a.suite_import(&quick), Step::Done, "{:?}", a.state.status);
        let width = widest(&mut a, App::project_program_section);
        assert!(width > 0.0 && width <= 301.0, "{width}");
        let Some((_, review)) = &a.suite.review else {
            panic!("the program was not looked at");
        };
        assert!(
            matches!(
                &review.accels,
                Accels::Checked { max_mm_s2, violations, .. }
                    if *max_mm_s2 == max && violations.len() == 1 && violations[0].line == 2
            ),
            "{review:?}"
        );
        // a printer whose maker states no acceleration judges nothing, and says so
        assert!(a.state.select_printer("prusa-mk4s"));
        let width = widest(&mut a, App::project_program_section);
        assert!(width > 0.0 && width <= 301.0, "{width}");
        let Some((_, review)) = &a.suite.review else {
            panic!("the program was not looked at");
        };
        assert!(
            matches!(&review.accels, Accels::NoLimit { printer } if printer == "prusa-mk4s"),
            "{review:?}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    /// Draws something of the window in a panel 300 points wide, in every language, and gives the widest it came out.
    fn widest(a: &mut App, draw: fn(&mut App, &mut egui::Ui)) -> f32 {
        let ctx = egui::Context::default();
        let mut widest = 0.0f32;
        for lang in Lang::ALL {
            a.state.lang = lang;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 2000.0),
                )),
                ..egui::RawInput::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ui.allocate_ui(egui::vec2(300.0, 1800.0), |ui| {
                    ui.set_max_width(300.0);
                    draw(a, ui);
                    widest = widest.max(ui.min_rect().width());
                });
            });
            out.textures_delta.clear();
        }
        widest
    }

    #[test]
    fn the_layers_of_the_g_code_of_a_project_are_drawn_with_what_leaves_the_bed() {
        let d = folder("drawn");
        let project = d.join("job.eh3d");
        let program = d.join("moves.gcode");
        fs::write(
            &program,
            "G28\nM500\nM83\nG1 Z0.2\nG1 X10 Y10\nG1 X200 E1\nG1 Z0.4\nG1 X999 E1\n",
        )
        .unwrap();
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-a1"));
        assert_eq!(a.suite_save_as(&project), Step::Done);
        assert_eq!(a.suite_import(&program), Step::Done, "{:?}", a.state.status);
        a.suite.show_layers = true;
        a.suite.program_layer = 7;
        let width = widest(&mut a, App::project_program_section);
        assert!(width > 0.0 && width <= 301.0, "{width}");
        let Some((_, motion)) = &a.suite.motion else {
            panic!("the layers were not read");
        };
        assert_eq!(motion.layers.len(), 2);
        assert_eq!(a.suite.program_layer, 1, "held to the layers there are");
        let Some((_, review)) = &a.suite.review else {
            panic!("the program was not looked at");
        };
        assert_eq!(review.moves.as_ref().map(|m| m.outside_count), Some(1));
        assert_eq!(review.risks.len(), 1);
        // the bed keeps its shape in the rectangle, with y going away from the person
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 200.0));
        assert_eq!(
            on_canvas([100.0, 50.0], rect, [0.0, 0.0]),
            egui::pos2(0.0, 150.0)
        );
        assert_eq!(
            on_canvas([100.0, 50.0], rect, [100.0, 50.0]),
            egui::pos2(200.0, 50.0)
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_profile_of_a_project_lowers_the_limits_for_the_session_only() {
        let d = folder("lowered");
        let project = d.join("job.eh3d");
        let mut a = with_part(&d, "part.stl");
        assert!(a.state.select_printer("bambu-lab-a1"));
        assert_eq!(a.suite_save_as(&project), Step::Done);
        let own = a.state.printer().cloned().unwrap();
        let mut lower = own.clone();
        let limits = own.limits.unwrap();
        lower.limits = Some(p3dp_core::TempLimits {
            nozzle_c: 240.0,
            bed_c: limits.bed_c + 50.0,
            chamber_c: limits.chamber_c,
        });
        let contents = Contents {
            printer_profile: Some(lower.to_text()),
            ..Contents::default()
        };
        let limits_of_the_file = a.state.config.limits.clone();
        eh3dfile::save_contents(
            &project,
            &contents,
            &Identity::default(),
            &limits_of_the_file,
        )
        .unwrap();
        let overrides = a.state.config.limit_overrides.clone();
        let mut b = window();
        assert!(b.suite_open(&project), "{:?}", b.state.status);
        let now = b.state.printer().and_then(|p| p.limits).unwrap();
        assert_eq!((now.nozzle_c, now.bed_c), (240.0, limits.bed_c));
        assert_eq!(b.suite.own_notes.len(), 2, "{:?}", b.suite.own_notes);
        assert_eq!(
            b.state.config.limit_overrides, overrides,
            "the settings are not touched"
        );
        b.suite_forget();
        assert_eq!(b.state.printer().and_then(|p| p.limits), own.limits);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_quality_settings_fit_a_narrow_panel_and_take_the_pauses_whole() {
        let mut a = window();
        let width = widest(&mut a, App::quality_section);
        assert!(width > 0.0 && width <= 301.0, "{width}");
        a.pause_text = Some("3,9".to_owned());
        widest(&mut a, App::quality_section);
        assert_eq!(a.preview.config.pause_at_layers, [3, 9]);
        a.pause_text = Some("3,".to_owned());
        let width = widest(&mut a, App::quality_section);
        assert!(width <= 301.0, "{width}");
        assert_eq!(
            a.preview.config.pause_at_layers,
            [3, 9],
            "half a list changes nothing"
        );
    }

    #[test]
    fn saving_under_another_name_keeps_every_branch_and_another_project_is_asked_about() {
        let d = folder("saveas");
        let first = d.join("first.eh3d");
        foreign(&first);
        let mut a = with_part(&d, "part.stl");
        assert!(a.suite_open(&first));
        // what was on the bed before does not go into the project that is opened
        assert!(a.studio.plate.is_empty());
        a.open_path(&d.join("part.stl").display().to_string());
        let kept = others(&first);
        assert_eq!(a.suite_save(), Step::Done);
        assert_eq!(others(&first), kept);
        let second = d.join("second.eh3d");
        assert_eq!(a.suite_save_as(&second), Step::Done);
        assert_eq!(fs::read(&second).unwrap(), fs::read(&first).unwrap());

        let theirs = d.join("theirs.eh3d");
        foreign(&theirs);
        let bytes = fs::read(&theirs).unwrap();
        assert_eq!(a.suite_save_as(&theirs), Step::Asked);
        assert_eq!(warned(&a), [S::WarnForeign]);
        assert_eq!(fs::read(&theirs).unwrap(), bytes);
        a.suite_cancel();
        assert_eq!(a.suite_confirm(), Step::Refused);
        assert_eq!(fs::read(&theirs).unwrap(), bytes);
        let kept = others(&theirs);
        assert_eq!(a.suite_save_as(&theirs), Step::Asked);
        assert_eq!(a.suite_confirm(), Step::Done);
        assert_eq!(others(&theirs), kept);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_signed_branch_is_asked_about_and_escape_says_no() {
        let d = folder("signed");
        let project = d.join("job.eh3d");
        let mut a = with_part(&d, "part.stl");
        assert_eq!(a.suite_save_as(&project), Step::Done);
        let key = Ed25519Signer::from_seed(&[5; 32]);
        Project::open(&project, &OpenOptions::default())
            .unwrap()
            .sign_branch(BRANCH, &key, &SaveOptions::default())
            .unwrap();
        a.suite_refresh();
        assert!(a
            .suite_banner()
            .iter()
            .any(|(line, attention)| *attention && line.contains("is signed")));
        a.studio.plate.selected_mut().unwrap().pos = [40.0, 40.0];
        let bytes = fs::read(&project).unwrap();
        assert_eq!(a.suite_save(), Step::Asked);
        assert!(warned(&a).contains(&S::SignedBranch));

        let ctx = egui::Context::default();
        let press = |a: &mut App, key: Option<egui::Key>| {
            let mut input = egui::RawInput::default();
            if let Some(key) = key {
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let mut out = ctx.run_ui(input, |ui| a.suite_windows(ui.ctx()));
            out.textures_delta.clear();
        };
        press(&mut a, None);
        press(&mut a, Some(egui::Key::Enter));
        assert!(a.suite.pending.is_some(), "Enter does not write");
        // nothing else of the menus is done behind the question
        a.run_cmd(Cmd::Std(StdAction::New), &ctx);
        assert!(a.suite.pending.is_some() && a.suite.file.is_some());
        press(&mut a, Some(egui::Key::Escape));
        assert!(a.suite.pending.is_none());
        assert_eq!(fs::read(&project).unwrap(), bytes);
        assert_eq!(a.suite_save(), Step::Asked);
        assert_eq!(a.suite_confirm(), Step::Done);
        assert_ne!(fs::read(&project).unwrap(), bytes);
        let _ = fs::remove_dir_all(&d);
    }

    /// A project with a part and its own profile of a filament of the database, two degrees apart from it.
    fn with_own_filament(dir: &Path) -> (PathBuf, FilamentProfile) {
        let project = dir.join("job.eh3d");
        let mut a = with_part(dir, "part.stl");
        assert_eq!(a.suite_save_as(&project), Step::Done);
        let mut own = a.filaments.find("generic-pla").unwrap().clone();
        own.id = "mine/pla".into();
        own.nozzle_c.highest += 2.0;
        own.nozzle_c.best += 2.0;
        let contents = Contents {
            filament: Some(own.id.clone()),
            filament_profile: Some(own.to_text()),
            ..Contents::default()
        };
        let limits = a.state.config.limits.clone();
        eh3dfile::save_contents(&project, &contents, &Identity::default(), &limits)
            .unwrap()
            .unwrap();
        (project, own)
    }

    fn nozzle_in_window(a: &App) -> f64 {
        a.filaments.find("generic-pla").unwrap().nozzle_c.best
    }

    #[test]
    fn the_choice_of_filament_is_kept_in_the_project_and_not_asked_again() {
        let d = folder("choice");
        let (project, own) = with_own_filament(&d);
        let ctx = egui::Context::default();
        let mut a = window();
        assert!(a.suite_open(&project));
        assert!(a.suite.clash.is_some());
        // closing the question keeps nothing
        let before = fs::read(&project).unwrap();
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..egui::RawInput::default()
        };
        let mut out = ctx.run_ui(input, |ui| a.suite_windows(ui.ctx()));
        out.textures_delta.clear();
        assert!(a.suite.clash.is_none());
        assert_eq!(fs::read(&project).unwrap(), before);

        assert!(a.suite_open(&project));
        a.suite_choose_filament(true);
        assert_eq!(nozzle_in_window(&a), own.nozzle_c.best);
        assert_ne!(fs::read(&project).unwrap(), before);
        // writing the choice is a write of this program: the next save is not refused
        assert_eq!(a.suite_save(), Step::Done, "{:?}", a.state.status);

        let mut b = window();
        assert!(b.suite_open(&project));
        assert!(b.suite.clash.is_none());
        assert_eq!(nozzle_in_window(&b), own.nozzle_c.best);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_choice_that_would_unsign_the_project_waits_for_the_save_that_is_agreed_to() {
        let d = folder("choice_signed");
        let (project, _) = with_own_filament(&d);
        let key = Ed25519Signer::from_seed(&[5; 32]);
        Project::open(&project, &OpenOptions::default())
            .unwrap()
            .sign_branch(BRANCH, &key, &SaveOptions::default())
            .unwrap();
        let mut a = window();
        assert!(a.suite_open(&project));
        let before = fs::read(&project).unwrap();
        a.suite_choose_filament(false);
        assert_eq!(fs::read(&project).unwrap(), before);
        assert_eq!(a.suite_save(), Step::Asked);
        assert_eq!(a.suite_confirm(), Step::Done, "{:?}", a.state.status);
        let held = eh3dfile::held(&project, &a.state.config.limits).unwrap();
        assert!(held.filament_choice.unwrap().starts_with("database\n"));
        let mut b = window();
        assert!(b.suite_open(&project));
        assert!(b.suite.clash.is_none());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_project_saved_by_another_program_is_not_written_over() {
        let d = folder("changed");
        let project = d.join("job.eh3d");
        let mut a = with_part(&d, "part.stl");
        assert_eq!(a.suite_save_as(&project), Step::Done);
        // another program saves the file: the bytes arrive without this program writing them
        let elsewhere = d.join("elsewhere.eh3d");
        foreign(&elsewhere);
        fs::copy(&elsewhere, &project).unwrap();
        let theirs = fs::read(&project).unwrap();
        a.studio.plate.selected_mut().unwrap().pos = [30.0, 30.0];
        assert_eq!(a.suite_save(), Step::Refused);
        assert!(
            problem(&a).contains("another program saved it"),
            "{}",
            problem(&a)
        );
        assert_eq!(fs::read(&project).unwrap(), theirs);
        // saved after the question was shown: the answer writes nothing either
        a.suite.pending = Some(Pending {
            action: Action::Save(project.clone()),
            warnings: Vec::new(),
        });
        assert_eq!(a.suite_confirm(), Step::Refused);
        assert_eq!(fs::read(&project).unwrap(), theirs);
        // another name takes the work of the window
        assert_eq!(a.suite_save_as(&d.join("mine.eh3d")), Step::Done);
        let held = eh3dfile::held(&d.join("mine.eh3d"), &a.state.config.limits).unwrap();
        assert_eq!(held.parts, a.suite_parts());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_part_taken_from_cad_goes_on_the_bed_and_unsaved_work_is_not_thrown_away() {
        let d = folder("take");
        let project = d.join("job.eh3d");
        foreign(&project);
        let mut a = with_part(&d, "part.stl");
        assert_eq!(a.suite_take("cad", "box.stl"), Step::Refused);
        assert!(a.suite_open(&project));
        a.open_path(&d.join("part.stl").display().to_string());
        let bytes = fs::read(&project).unwrap();
        assert_eq!(a.suite_take("cad", "box.stl"), Step::Refused);
        assert!(problem(&a).contains("save"), "{}", problem(&a));
        assert_eq!(fs::read(&project).unwrap(), bytes);
        assert_eq!(a.suite_save(), Step::Done);
        assert_eq!(
            a.suite_take("cad", "box.stl"),
            Step::Done,
            "{:?}",
            a.state.status
        );
        assert_eq!(a.studio.plate.len(), 2);
        let other = write_mesh(&cube(9.0), Format::Stl, "").unwrap();
        write_branch(&project, "cad", &[("box.stl", &other)]);
        a.suite_refresh();
        assert!(a.suite_banner().iter().any(|(line, attention)| *attention
            && line.starts_with("OUT OF DATE: 3dp was derived from cad")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_import_keeps_the_original_and_a_branch_is_extracted_without_writing_over() {
        let d = folder("import");
        let source = model(&d, "other.stl", 7.0);
        let mut a = window();
        assert_eq!(a.suite_import(&source), Step::Refused);
        let project = d.join("job.eh3d");
        a.open_path(&model(&d, "part.stl", 10.0).display().to_string());
        assert_eq!(a.suite_save_as(&project), Step::Done);
        assert_eq!(a.suite_import(&source), Step::Done, "{:?}", a.state.status);
        // the imported model is added: the part that was there stays
        assert_eq!(a.studio.plate.len(), 2);
        assert_eq!(a.studio.plate.objects[1].name, "other.stl");
        assert_ne!(a.studio.plate.objects[0].pos, a.studio.plate.objects[1].pos);
        assert!(a
            .suite_banner()
            .iter()
            .any(|(l, _)| l.contains("other.stl")));
        let held = eh3dfile::held(&project, &a.state.config.limits).unwrap();
        assert_eq!(held.files["origin/other.stl"], fs::read(&source).unwrap());

        a.suite.extract_branch = BRANCH.to_owned();
        assert_eq!(a.suite_extract_name(), "job-3dp");
        let out = d.join("job-3dp");
        assert!(a.suite_extract(BRANCH, &out));
        assert_eq!(
            fs::read(out.join("origin/other.stl")).unwrap(),
            fs::read(&source).unwrap()
        );
        assert!(!a.suite_extract(BRANCH, &out));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_panel_of_the_attachments_that_is_asked_for_comes_to_the_front() {
        let mut shell = Shell::new(window(), false);
        let _ = shell
            .dock
            .apply(DockAction::SwitchWorkspace("Setup".to_string()));
        let front = |shell: &Shell| {
            shell
                .dock
                .core()
                .layout()
                .active_of(pid::ATTACHMENTS)
                .map(str::to_string)
        };
        assert_eq!(front(&shell).as_deref(), Some(pid::PROJECT));
        let show = DockAction::ShowPanel(pid::ATTACHMENTS.to_string());
        shell.app.borrow_mut().pending_dock.push(show);
        shell.after(None, &egui::Context::default());
        assert_eq!(front(&shell).as_deref(), Some(pid::ATTACHMENTS));
    }

    #[test]
    fn a_damaged_project_changes_nothing_and_the_windows_are_drawn() {
        let d = folder("damaged");
        let junk = d.join("junk.eh3d");
        fs::write(&junk, "not a project").unwrap();
        let mut a = with_part(&d, "part.stl");
        assert!(!a.suite_open(&junk));
        assert_eq!(a.studio.plate.len(), 1);
        assert!(a.suite.file.is_none());
        assert_eq!(a.suite_save_as(&junk), Step::Refused);
        assert_eq!(fs::read(&junk).unwrap(), b"not a project");
        a.suite_show_list(SuiteList::Branches);
        assert!(a.suite.list.is_none());

        let project = d.join("job.eh3d");
        foreign(&project);
        assert!(a.suite_open(&project));
        let ctx = egui::Context::default();
        let draw = |a: &mut App| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                a.suite_bar(ui);
                a.suite_windows(ui.ctx());
            });
            out.textures_delta.clear();
        };
        for list in [SuiteList::Branches, SuiteList::Take, SuiteList::Extract] {
            a.suite_show_list(list);
            draw(&mut a);
        }
        for ask in [Ask::Open, Ask::SaveAs, Ask::Import, Ask::Extract] {
            a.suite_prompt(ask);
            draw(&mut a);
        }
        a.suite.pending = Some(Pending {
            action: Action::Save(project.clone()),
            warnings: vec![Said::plain(S::SignedProject)],
        });
        draw(&mut a);
        assert!(a.suite.pending.is_some());
        let _ = fs::remove_dir_all(&d);
    }
}
