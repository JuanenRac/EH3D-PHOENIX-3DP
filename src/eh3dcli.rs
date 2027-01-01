// =============================================================================
// EH3D-PHOENIX-3DP - src/eh3dcli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `phoenix-3dp project list|save|import|open|take|extract FILE.eh3d ...`: the words after `project` for a project of the suite, apart from the window so that it can be
//! tried without one. Nothing here is sent to a printer.

use std::path::{Path, PathBuf};

use eh3d_project::appbranch::read_bounded;
use p3dp_core::Limits;
use p3dp_gcode::read_motion_for;
use p3dp_profiles::filament::FilamentCatalog;
use p3dp_profiles::{suite_overlay, Bound, FilamentProfile, PrinterProfile};
use p3dp_slicer::SliceConfig;

use crate::eh3dfile::{
    self, Accels, Contents, FilamentSide, Heat, Held, Identity, Kept, Part, Speeds, BRANCH,
};

/// The words that make `project` work on a project of the suite and not read a file of another program.
pub const WORDS: [&str; 7] = [
    "list", "save", "import", "open", "take", "extract", "layers",
];

/// The largest settings file that is read.
const MAX_SETTINGS_BYTES: u64 = 1 << 20;
/// The most lines past the limits that are listed one by one.
const MAX_LISTED: usize = 20;

/// What the words gave: what goes to the standard output and error, and the exit code (0 clean, 1 something to read, 2 error).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Done {
    pub out: String,
    pub err: String,
    pub code: i32,
}

fn flag(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(i) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    let value = args
        .get(i + 1)
        .ok_or_else(|| format!("{name} needs a value"))?
        .clone();
    args.drain(i..=i + 1);
    Ok(Some(value))
}

fn words<const N: usize>(args: &[String], what: &str) -> Result<[String; N], String> {
    if let Some(option) = args.iter().find(|a| a.starts_with("--")) {
        return Err(format!("{option}: unknown option"));
    }
    <[String; N]>::try_from(args.to_vec()).map_err(|_| format!("project {what}"))
}

/// `--strict`: a G-code whose temperatures could not be checked also ends with 1.
fn strict_flag(args: &mut Vec<String>) -> bool {
    let found = args.iter().position(|a| a == "--strict");
    if let Some(i) = found {
        args.remove(i);
    }
    found.is_some()
}

fn identity(args: &mut Vec<String>) -> Result<Identity, String> {
    Ok(Identity {
        name: flag(args, "--name")?,
        id: flag(args, "--id")?,
    })
}

fn notes(done: &mut Done, list: &[String]) {
    for note in list {
        done.err.push_str(&format!("note: {note}\n"));
    }
}

fn printer_of(id: &str) -> Result<PrinterProfile, String> {
    let catalog = suite_overlay().map_err(|e| e.to_string())?.catalog;
    catalog
        .find(id)
        .cloned()
        .ok_or_else(|| format!("{id}: no such printer"))
}

fn bounds_text(list: &[Bound]) -> String {
    list.iter()
        .map(|b| format!("{} {} (yours {})", b.key, b.other, b.own))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Says what the printer profile of a project does to the one of the person, and gives the printer to check against: the one of the person, lowered where the project's is
/// lower. A profile of a printer that is not the one checked against changes nothing.
pub fn with_profile(
    done: &mut Done,
    own: PrinterProfile,
    theirs: Option<&PrinterProfile>,
) -> PrinterProfile {
    let Some(theirs) = theirs.filter(|t| t.id == own.id) else {
        return own;
    };
    let t = own.tightened_by(theirs);
    if !t.lowered.is_empty() {
        done.out.push_str(&format!(
            "the profile of the project lowers: {}\n",
            bounds_text(&t.lowered)
        ));
    }
    if !t.refused.is_empty() {
        done.err.push_str(&format!(
            "note: the profile of the project asks for more than yours and is not followed there: {}\n",
            bounds_text(&t.refused)
        ));
    }
    t.profile
}

/// Compares the temperatures and the moves of the G-code of the work with the limits and the volume of the printer that is asked for or, without one, of the printer of the
/// project, and lists the commands that act on the machine. Anything found is something to read: the exit code is 1. Nothing is changed.
fn check_program_of(
    done: &mut Done,
    file: &str,
    asked: Option<&PrinterProfile>,
    strict: bool,
    limits: &Limits,
) -> Result<(), String> {
    let opened = eh3dfile::held(Path::new(file), limits)?;
    let Some((name, bytes)) = opened.program_file() else {
        return Ok(());
    };
    let own = opened.printer.as_deref().and_then(|id| printer_of(id).ok());
    let printer = asked
        .cloned()
        .or(own)
        .map(|p| with_profile(done, p, opened.profile.as_ref()));
    let review = eh3dfile::review(name, bytes, printer.as_ref());
    done.out
        .push_str(&format!("program {name}: {} line(s)\n", review.lines));
    if strict && matches!(review.heat, Heat::NotText | Heat::NoPrinter) {
        done.err
            .push_str("the temperatures of the program were not checked (--strict)\n");
        done.code = 1;
    }
    if strict && review.moves.as_ref().is_some_and(|m| m.unfollowed > 0) {
        done.err
            .push_str("some moves of the program were not checked (--strict)\n");
        done.code = 1;
    }
    match review.heat {
        Heat::NotText => done
            .out
            .push_str("temperatures not checked: the program is not a text file\n"),
        Heat::NoPrinter => done.out.push_str(
            "temperatures not checked: no printer with temperature limits is known (use --printer ID)\n",
        ),
        Heat::Checked {
            printer,
            violations,
        } if violations.is_empty() => done.out.push_str(&format!(
            "no temperature command goes past the limits of {printer}\n"
        )),
        Heat::Checked {
            printer,
            violations,
        } => {
            for v in violations.iter().take(MAX_LISTED) {
                done.out
                    .push_str(&format!("line {}: {} ({})\n", v.line, v.error, v.command));
            }
            if violations.len() > MAX_LISTED {
                done.out
                    .push_str(&format!("and {} more\n", violations.len() - MAX_LISTED));
            }
            done.err.push_str(&format!(
                "{} line(s) of the program go past the limits of {printer}\n",
                violations.len()
            ));
            done.code = 1;
        }
    }
    match &review.speeds {
        Speeds::NotChecked => {}
        Speeds::NoTopSpeed { printer } => done.out.push_str(&format!(
            "speeds not checked: the maker states no top speed for {printer}\n"
        )),
        Speeds::Checked {
            printer,
            max_mm_s,
            violations,
        } if violations.is_empty() => done.out.push_str(&format!(
            "no feed rate goes past the {max_mm_s} mm/s the maker states for {printer}\n"
        )),
        Speeds::Checked {
            printer,
            max_mm_s,
            violations,
        } => {
            for v in violations.iter().take(MAX_LISTED) {
                done.out
                    .push_str(&format!("line {}: {} ({})\n", v.line, v.error, v.command));
            }
            if violations.len() > MAX_LISTED {
                done.out
                    .push_str(&format!("and {} more\n", violations.len() - MAX_LISTED));
            }
            done.err.push_str(&format!(
                "{} line(s) of the program go faster than the {max_mm_s} mm/s the maker states for {printer}\n",
                violations.len()
            ));
            done.code = 1;
        }
    }
    match &review.accels {
        Accels::NotChecked => {}
        Accels::NoLimit { printer } => done.out.push_str(&format!(
            "accelerations not checked: the maker states no acceleration for {printer}\n"
        )),
        Accels::Checked {
            printer,
            max_mm_s2,
            violations,
        } if violations.is_empty() => done.out.push_str(&format!(
            "no acceleration goes past the {max_mm_s2} mm/s2 the maker states for {printer}\n"
        )),
        Accels::Checked {
            printer,
            max_mm_s2,
            violations,
        } => {
            for v in violations.iter().take(MAX_LISTED) {
                done.out
                    .push_str(&format!("line {}: {} ({})\n", v.line, v.error, v.command));
            }
            if violations.len() > MAX_LISTED {
                done.out
                    .push_str(&format!("and {} more\n", violations.len() - MAX_LISTED));
            }
            done.err.push_str(&format!(
                "{} line(s) of the program ask for more than the {max_mm_s2} mm/s2 the maker states for {printer}\n",
                violations.len()
            ));
            done.code = 1;
        }
    }
    if !review.filament.is_empty() {
        for v in review.filament.iter().take(MAX_LISTED) {
            done.out
                .push_str(&format!("line {}: {} ({})\n", v.line, v.error, v.command));
        }
        if review.filament.len() > MAX_LISTED {
            done.out.push_str(&format!(
                "and {} more\n",
                review.filament.len() - MAX_LISTED
            ));
        }
        done.err.push_str(&format!(
            "{} line(s) of the program push or pull an absurd length of filament\n",
            review.filament.len()
        ));
        done.code = 1;
    }
    for p in review.pauses.iter().take(MAX_LISTED) {
        done.out.push_str(&format!(
            "line {}: the print stops and waits for a person ({})\n",
            p.line, p.command
        ));
    }
    if review.pauses.len() > MAX_LISTED {
        done.out.push_str(&format!(
            "and {} more that wait for a person\n",
            review.pauses.len() - MAX_LISTED
        ));
    }
    if let Some(moves) = &review.moves {
        if moves.outside_count == 0 {
            done.out.push_str("no move goes past the build volume\n");
        } else {
            for o in moves.outside.iter().take(MAX_LISTED) {
                done.out.push_str(&format!(
                    "line {}: {}{:.3} is outside the build volume\n",
                    o.line, o.axis, o.value_mm
                ));
            }
            done.err.push_str(&format!(
                "{} line(s) of the program leave the build volume\n",
                moves.outside_count
            ));
            done.code = 1;
        }
        if moves.unfollowed > 0 {
            done.out.push_str(&format!(
                "{} move(s) could not be followed and are not checked\n",
                moves.unfollowed
            ));
        }
    }
    if !review.risks.is_empty() {
        for r in review.risks.iter().take(MAX_LISTED) {
            done.out.push_str(&format!(
                "line {}: {} ({})\n",
                r.line,
                r.kind.name(),
                r.command
            ));
        }
        done.err.push_str(&format!(
            "{} line(s) of the program act on the machine itself\n",
            review.risks.len()
        ));
        done.code = 1;
    }
    Ok(())
}

/// The layers of the G-code of the work: their height, the lines that lay plastic and the filament they take; with a number, one layer only.
fn layers_of(
    done: &mut Done,
    file: &str,
    only: Option<usize>,
    asked: Option<&PrinterProfile>,
    limits: &Limits,
) -> Result<(), String> {
    let opened = eh3dfile::held(Path::new(file), limits)?;
    let Some((name, bytes)) = opened.program_file() else {
        return Err(format!("{file}: the project has no G-code"));
    };
    let text = eh3dfile::program_text_of(bytes, limits).map_err(|e| format!("{name}: {e}"))?;
    let own = asked
        .cloned()
        .or_else(|| opened.printer.as_deref().and_then(|id| printer_of(id).ok()))
        .map(|p| with_profile(done, p, opened.profile.as_ref()));
    let dialect = own
        .as_ref()
        .map_or(p3dp_core::Dialect::Marlin, |p| p.dialect);
    let motion = read_motion_for(&text, own.map(|p| p.volume_mm), dialect);
    if let Some(n) = only {
        if n == 0 || n > motion.layers.len() {
            return Err(format!("--layer is from 1 to {}", motion.layers.len()));
        }
    }
    done.out.push_str(&format!(
        "program {name}: {} layer(s), {:.1} mm of filament\n",
        motion.layers.len(),
        motion.filament_mm
    ));
    for (i, l) in motion.layers.iter().enumerate() {
        if only.is_some_and(|n| n != i + 1) {
            continue;
        }
        done.out.push_str(&format!(
            "layer {}: z {:.3} mm, {} line(s) of {:.1} mm, {} travel(s), {:.2} mm of filament\n",
            i + 1,
            l.z_mm,
            l.extrusions.len(),
            l.length_mm,
            l.travels.len(),
            l.filament_mm
        ));
    }
    if motion.outside_count > 0 {
        done.err.push_str(&format!(
            "{} line(s) of the program leave the build volume\n",
            motion.outside_count
        ));
        done.code = 1;
    }
    if motion.unfollowed > 0 {
        done.out.push_str(&format!(
            "{} move(s) could not be followed\n",
            motion.unfollowed
        ));
    }
    Ok(())
}

/// The question of `open` and `slice`, when there is somebody to answer it: it is given the text to show and gives the line that was typed (nothing when no line came).
pub type Ask<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The value of `--filament-choice`.
pub fn filament_side(word: &str) -> Result<FilamentSide, String> {
    match word {
        "database" => Ok(FilamentSide::Database),
        "project" => Ok(FilamentSide::Project),
        other => Err(format!(
            "--filament-choice {other}: it is database or project"
        )),
    }
}

/// The filament a run takes out of two of the same name.
#[derive(Debug, Clone)]
pub struct Chosen {
    pub clash: eh3dfile::FilamentClash,
    pub side: FilamentSide,
    /// Whether the person chose it now and the project does not keep it yet.
    pub keep: bool,
}

impl Chosen {
    /// The profile of the side that was taken.
    pub fn profile(&self) -> FilamentProfile {
        match self.side {
            FilamentSide::Database => self.clash.known.clone(),
            FilamentSide::Project => eh3dfile::filament_in_place(&self.clash),
        }
    }
}

fn differences_text(clash: &eh3dfile::FilamentClash) -> String {
    let mut text = format!(
        "the filament {} of the project has other values than {} of the database:\n",
        clash.own.id, clash.known.id
    );
    for d in &clash.differences {
        let shown = |v: &str| if v.is_empty() { "-" } else { v }.to_string();
        text.push_str(&format!(
            "  {}: database {}, project {}\n",
            d.key,
            shown(&d.database),
            shown(&d.project)
        ));
    }
    text
}

/// Which of the two filaments is taken when the one of a project differs from the database: the one asked for, the one the project keeps (while the values are the ones it was chosen on),
/// the one answered or, with nobody to ask, the one of the database. Nothing when there is nothing to choose.
fn choose_filament(
    done: &mut Done,
    own: &FilamentProfile,
    kept: Option<&str>,
    asked: Option<FilamentSide>,
    ask: Option<Ask>,
) -> Result<Option<Chosen>, String> {
    let catalog = FilamentCatalog::builtin().map_err(|e| e.to_string())?;
    let Some(clash) = eh3dfile::filament_clash(&catalog, own) else {
        return Ok(None);
    };
    let table = differences_text(&clash);
    let before = eh3dfile::kept_choice(kept, &clash);
    if kept.is_some() && before.is_none() {
        done.out
            .push_str("the values changed since the filament was chosen: it is chosen again\n");
    }
    let (side, keep) = match (asked, before, ask) {
        (Some(side), _, _) => {
            done.out.push_str(&table);
            (side, before != Some(side))
        }
        (None, Some(side), _) => (side, false),
        (None, None, Some(ask)) => {
            let answer = ask(&format!(
                "{table}use the one of the project? [y/N, N takes the one of the database] "
            ));
            // only an answer that is understood is kept
            match answer.as_deref().map(str::trim) {
                Some("y" | "Y" | "yes") => (FilamentSide::Project, true),
                Some("" | "n" | "N" | "no") => (FilamentSide::Database, true),
                _ => (FilamentSide::Database, false),
            }
        }
        (None, None, None) => {
            done.out.push_str(&table);
            done.err.push_str(
                "note: the one of the database is used; --filament-choice project takes the one of the project\n",
            );
            (FilamentSide::Database, false)
        }
    };
    done.out.push_str(match side {
        FilamentSide::Database => "filament used: the one of the database",
        FilamentSide::Project => "filament used: the one of the project",
    });
    if asked.is_none() && before.is_some() {
        done.out.push_str(" (the choice the project keeps)");
    }
    done.out.push('\n');
    Ok(Some(Chosen { clash, side, keep }))
}

/// Writes into the project the choice that was made now. A choice that cannot be kept is told and does not stop the run.
pub fn keep_filament_choice(done: &mut Done, path: &Path, chosen: &Chosen, limits: &Limits) {
    if !chosen.keep {
        return;
    }
    match eh3dfile::keep_choice(path, &chosen.clash, chosen.side, false, limits) {
        Ok(Kept::Written(said)) => {
            done.out.push_str("the choice is kept in the project\n");
            notes(done, &said);
        }
        Ok(Kept::Signed) => done.err.push_str(
            "note: the choice is not kept: the project is signed and writing it would remove the signature\n",
        ),
        Ok(Kept::NotHere) => {}
        Err(why) => done
            .err
            .push_str(&format!("note: the choice is not kept: {why}\n")),
    }
}

/// The filament a slice of a project takes: the one of the work, with the choice made when the project has its own profile of it that differs from the database. A filament the
/// database does not have comes from the project; one that neither has is refused, so that nothing is sliced with other figures in silence.
pub fn slice_filament(
    done: &mut Done,
    opened: &eh3dfile::Opened,
    asked: Option<FilamentSide>,
    ask: Option<Ask>,
) -> Result<(Option<FilamentProfile>, Option<Chosen>), String> {
    let catalog = FilamentCatalog::builtin().map_err(|e| e.to_string())?;
    let work = opened.filament.as_deref();
    if let Some(own) = &opened.filament_profile {
        let twin = eh3dfile::filament_twin(&catalog, own);
        if work.is_none_or(|w| w == own.id || twin.is_some_and(|t| t.id == w)) {
            let Some(known) = twin else {
                done.out.push_str(&format!(
                    "the filament {} comes from the project and is not in the database: check its temperatures before printing\n",
                    own.id
                ));
                return Ok((Some(own.clone()), None));
            };
            let kept = opened.filament_choice.as_deref();
            return Ok(match choose_filament(done, own, kept, asked, ask)? {
                Some(chosen) => (Some(chosen.profile()), Some(chosen)),
                None => (Some(known.clone()), None),
            });
        }
    }
    let Some(id) = work else {
        return Ok((None, None));
    };
    match catalog.find(id) {
        Some(found) => Ok((Some(found.clone()), None)),
        None => Err(format!(
            "the filament {id} of the project is not known: give --filament ID"
        )),
    }
}

/// What `save` puts into the branch, every file read and checked before anything is written.
fn contents_of(args: &mut Vec<String>, limits: &Limits) -> Result<Contents, String> {
    let model = flag(args, "--model")?;
    let settings = flag(args, "--settings")?;
    let printer = flag(args, "--printer")?;
    let filament = flag(args, "--filament")?;
    let program = flag(args, "--gcode")?;
    let start = flag(args, "--start-gcode")?;
    let end = flag(args, "--end-gcode")?;
    let profile = flag(args, "--printer-file")?;
    let own_filament = flag(args, "--filament-file")?;
    let own_process = flag(args, "--process-file")?;
    let read =
        |file: &str, limit: u64| read_bounded(Path::new(file), limit).map_err(|e| e.to_string());
    let name_of =
        |file: &str| eh3d_project::appbranch::file_name(Path::new(file)).map_err(|e| e.to_string());
    let mut contents = Contents::default();
    if let Some(file) = &model {
        let name = name_of(file)?;
        if !eh3dfile::is_model(&name) {
            return Err(format!(
                "{file}: --model takes an STL, an OBJ or a 3MF model"
            ));
        }
        let mesh = eh3dfile::mesh_of(&name, &read(file, limits.max_file_bytes)?, limits)?;
        contents.parts = Some(vec![Part::loaded(&name, mesh)]);
    }
    if let Some(file) = &settings {
        // only the keys of the slicer are taken, so nothing else of the person (such as the token of the server) goes into a project
        let text = String::from_utf8_lossy(&read(file, MAX_SETTINGS_BYTES)?).into_owned();
        contents.settings =
            Some(SliceConfig::from_text(&text).map_err(|e| format!("{file}: {e}"))?);
    }
    if let Some(id) = printer {
        contents.printer = Some(printer_of(&id)?.id);
    }
    if let Some(id) = filament {
        let catalog = FilamentCatalog::builtin().map_err(|e| e.to_string())?;
        let found = catalog
            .find(&id)
            .ok_or_else(|| format!("{id}: no such filament"))?;
        contents.filament = Some(found.id.clone());
    }
    if let Some(file) = &program {
        let name = name_of(file)?;
        if !eh3dfile::is_work_program(&name) {
            return Err(format!("{file}: --gcode takes a .gcode or .bgcode program"));
        }
        contents.program = Some(Held {
            name,
            bytes: read(file, limits.max_file_bytes)?,
        });
    }
    for (file, slot) in [
        (&start, &mut contents.start_gcode),
        (&end, &mut contents.end_gcode),
    ] {
        if let Some(file) = file {
            let bytes = read(file, eh3dfile::MAX_BLOCK_BYTES as u64)?;
            *slot = Some(String::from_utf8(bytes).map_err(|_| format!("{file}: it is not text"))?);
        }
    }
    if let Some(file) = &profile {
        let bytes = read(file, eh3dfile::MAX_PROFILE_BYTES as u64)?;
        let text = String::from_utf8(bytes).map_err(|_| format!("{file}: it is not text"))?;
        // an empty file takes the profile out
        if !text.is_empty() {
            let id = eh3dfile::profile_of(&text)
                .map_err(|e| format!("{file}: {e}"))?
                .id;
            contents.printer.get_or_insert(id);
        }
        contents.printer_profile = Some(text);
    }
    // an empty file takes the profile out
    let text_of = |file: &str| -> Result<String, String> {
        String::from_utf8(read(file, eh3dfile::MAX_PROFILE_BYTES as u64)?)
            .map_err(|_| format!("{file}: it is not text"))
    };
    if let Some(file) = &own_filament {
        let text = text_of(file)?;
        if !text.is_empty() {
            let id = eh3dfile::filament_of(&text)
                .map_err(|e| format!("{file}: {e}"))?
                .id;
            contents.filament.get_or_insert(id);
        }
        contents.filament_profile = Some(text);
    }
    if let Some(file) = &own_process {
        let text = text_of(file)?;
        if !text.is_empty() {
            eh3dfile::check_process(&text).map_err(|e| format!("{file}: {e}"))?;
        }
        contents.process_profile = Some(text);
    }
    Ok(contents)
}

fn job(mut args: Vec<String>, limits: &Limits, ask: Option<Ask>) -> Result<Done, String> {
    if args.is_empty() {
        return Err("project needs list, save, import, open, take, extract or layers".into());
    }
    let what = args.remove(0);
    let mut done = Done::default();
    match what.as_str() {
        "list" => {
            let json = match args.iter().position(|a| a == "--json") {
                Some(i) => {
                    args.remove(i);
                    true
                }
                None => false,
            };
            let [file] = words::<1>(&args, "list needs FILE.eh3d")?;
            let listing = eh3dfile::list(Path::new(&file))?;
            if json {
                let rows: Vec<serde_json::Value> = listing
                    .rows
                    .iter()
                    .map(|r| {
                        serde_json::json!({
                            "id": r.id, "app": r.app, "format": r.format, "app_version": r.app_version,
                            "files": r.files, "hash": r.hash, "notes": r.notes,
                        })
                    })
                    .collect();
                let document = serde_json::json!({
                    "name": listing.name, "id": listing.id, "branches": rows, "warnings": listing.warnings,
                });
                done.out = format!("{document:#}\n");
            } else {
                done.out
                    .push_str(&format!("project {} ({})\n", listing.name, listing.id));
                for r in &listing.rows {
                    done.out.push_str(&format!(
                        "  {:<16} {:>4} files  format {:<6} {} {}  {}\n",
                        r.id,
                        r.files,
                        r.format,
                        r.app,
                        r.app_version,
                        r.notes.join(", ")
                    ));
                }
                done.out
                    .push_str(&format!("{} branch(es)\n", listing.rows.len()));
                notes(&mut done, &listing.warnings);
            }
            done.code = i32::from(!listing.warnings.is_empty());
        }
        "save" => {
            let who = identity(&mut args)?;
            let contents = contents_of(&mut args, limits)?;
            let [file] = words::<1>(&args, "save needs FILE.eh3d")?;
            match eh3dfile::save_contents(Path::new(&file), &contents, &who, limits)? {
                Some(said) => {
                    notes(&mut done, &said);
                    done.out = format!("the branch {BRANCH} of {file} was saved\n");
                }
                None => done.out = format!("nothing has changed: {file} was not written\n"),
            }
        }
        "import" => {
            let strict = strict_flag(&mut args);
            let who = identity(&mut args)?;
            let asked = flag(&mut args, "--printer")?
                .map(|id| printer_of(&id))
                .transpose()?;
            let [file, source] = words::<2>(&args, "import needs FILE.eh3d and a file")?;
            let (report, said) =
                eh3dfile::import_file(Path::new(&file), Path::new(&source), &who, limits)?;
            for c in &report.read {
                done.out
                    .push_str(&format!("read: {} {}\n", c.count, c.item));
            }
            for c in &report.not_read {
                done.out.push_str(&format!(
                    "not read: {} {} ({})\n",
                    c.count,
                    c.item,
                    c.reason.as_deref().unwrap_or("-")
                ));
            }
            for c in &report.export_losses {
                done.out.push_str(&format!(
                    "lost on export: {}\n",
                    c.reason.as_deref().unwrap_or(&c.item)
                ));
            }
            notes(&mut done, &said);
            done.out.push_str(&format!(
                "{} was imported into {file}; the original is kept\n",
                report.source.name
            ));
            done.code = i32::from(!report.not_read.is_empty());
            if eh3dfile::is_work_program(&report.source.name) {
                check_program_of(&mut done, &file, asked.as_ref(), strict, limits)?;
            }
        }
        "open" => {
            let strict = strict_flag(&mut args);
            let into = flag(&mut args, "--into")?.map(PathBuf::from);
            let asked = flag(&mut args, "--printer")?
                .map(|id| printer_of(&id))
                .transpose()?;
            let choice = flag(&mut args, "--filament-choice")?
                .map(|w| filament_side(&w))
                .transpose()?;
            let ask = match args.iter().position(|a| a == "--no-ask") {
                Some(i) => {
                    args.remove(i);
                    None
                }
                None => ask,
            };
            let [file] = words::<1>(&args, "open needs FILE.eh3d")?;
            let opened = eh3dfile::open(Path::new(&file), into.as_deref(), limits)?;
            done.out
                .push_str(&format!("parts {}\n", opened.parts.len()));
            for part in &opened.parts {
                done.out.push_str(&format!(
                    "part {}: {} triangles\n",
                    part.name,
                    part.mesh.triangles.len()
                ));
            }
            for (what, value) in [
                ("printer", &opened.printer),
                ("filament", &opened.filament),
                ("program", &opened.program),
            ] {
                done.out
                    .push_str(&format!("{what} {}\n", value.as_deref().unwrap_or("none")));
            }
            done.out.push_str(&format!(
                "settings {}\n",
                if opened.settings.is_some() {
                    "yes"
                } else {
                    "none"
                }
            ));
            for (what, block) in [("start", &opened.blocks.start), ("end", &opened.blocks.end)] {
                done.out.push_str(&match block {
                    Some(text) => format!("{what} G-code {} line(s)\n", text.lines().count()),
                    None => format!("{what} G-code none\n"),
                });
            }
            if let Some(profile) = &opened.profile {
                done.out
                    .push_str(&format!("printer profile {}\n", profile.id));
            }
            if let Some(profile) = &opened.filament_profile {
                done.out
                    .push_str(&format!("filament profile {}\n", profile.id));
                let kept = opened.filament_choice.as_deref();
                if let Some(chosen) = choose_filament(&mut done, profile, kept, choice, ask)? {
                    keep_filament_choice(&mut done, Path::new(&file), &chosen, limits);
                }
            }
            if let Some(text) = &opened.process_profile_text {
                done.out.push_str(&format!(
                    "process profile {} line(s)\n",
                    text.lines().count()
                ));
            }
            if let Some(report) = &opened.report {
                done.out.push_str(&format!(
                    "imported {} ({}), {} item(s) not read\n",
                    report.source.name,
                    report.source.format,
                    report.not_read.len()
                ));
            }
            if let (Some(count), Some(dir)) = (opened.written, &into) {
                done.out
                    .push_str(&format!("{count} files written to {}\n", dir.display()));
            }
            notes(&mut done, &opened.notes);
            notes(&mut done, &opened.warnings);
            done.code = i32::from(!opened.warnings.is_empty());
            check_program_of(&mut done, &file, asked.as_ref(), strict, limits)?;
        }
        "take" => {
            let strict = strict_flag(&mut args);
            let asked = flag(&mut args, "--printer")?
                .map(|id| printer_of(&id))
                .transpose()?;
            let [file, branch, name] =
                words::<3>(&args, "take needs FILE.eh3d, a branch and a file of it")?;
            let (target, said) = eh3dfile::take(Path::new(&file), &branch, &name, limits)?;
            notes(&mut done, &said);
            done.out = format!("{branch}/{name} was taken into {BRANCH}/{target}\n");
            if eh3dfile::is_work_program(&name) {
                check_program_of(&mut done, &file, asked.as_ref(), strict, limits)?;
            }
        }
        "extract" => {
            let [file, branch, dir] =
                words::<3>(&args, "extract needs FILE.eh3d, a branch and a folder")?;
            let count = eh3dfile::extract(Path::new(&file), &branch, Path::new(&dir))?;
            done.out = format!("{count} files written to {dir}\n");
        }
        "layers" => {
            let asked = flag(&mut args, "--printer")?
                .map(|id| printer_of(&id))
                .transpose()?;
            let only = flag(&mut args, "--layer")?
                .map(|v| {
                    v.parse::<usize>()
                        .map_err(|_| "--layer takes a number".to_string())
                })
                .transpose()?;
            let [file] = words::<1>(&args, "layers needs FILE.eh3d")?;
            layers_of(&mut done, &file, only, asked.as_ref(), limits)?;
        }
        other => {
            return Err(format!(
                "project {other}: it is list, save, import, open, take, extract or layers"
            ))
        }
    }
    Ok(done)
}

/// Runs the words after `project`, with the limits of the settings of the program and nobody to ask.
pub fn run(args: &[String], limits: &Limits) -> Done {
    run_asking(args, limits, None)
}

/// The same with a person to ask, when there is one.
pub fn run_asking(args: &[String], limits: &Limits, ask: Option<Ask>) -> Done {
    job(args.to_vec(), limits, ask).unwrap_or_else(|why| Done {
        out: String::new(),
        err: format!("phoenix-3dp: {why}\n"),
        code: 2,
    })
}
