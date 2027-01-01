// =============================================================================
// EH3D-PHOENIX-3DP - src/cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command line: `printers`, `machines`, `machine`, `import`, `info`, `check-profile`, `convert`, `slice`, `project` and `version`. `run` returns what to print and the exit code, so it is tested without a terminal.
//! Exit code 0 is success, 1 is a failure of the thing that was asked (a check that did not pass, a file that could not be read) and 2 is a mistake in the command.

use crate::app_state::{profile_report, AppState};
use crate::bambu_view;
use crate::calibration_guide::Say;
use crate::config::AppConfig;
use crate::eh3dcli;
use crate::eh3dfile;
use crate::held;
use crate::i18n::{fill, Lang, Msg};
use crate::import::{self, Word as ImportWord};
use crate::machine_view;
use crate::multi_job;
use crate::objects::{Plate, MAX_OBJECTS, SCALE_MAX, SCALE_MIN};
use crate::package::{self, Facts, Target};
use crate::project_use;
use crate::report;
use crate::sequence_check::SequenceOutcome;
use eh3d_printers::{Level, Processes};
use p3dp_core::Mesh;
use p3dp_formats::gcode3mf::{self, Checksum};
use p3dp_formats::picture::PictureFormat;
use p3dp_formats::project3mf::read_project;
use p3dp_formats::{bgcode, bgcode_gcode, gcode_meta, resin, resin_control, resin_file};
use p3dp_formats::{write_mesh, Format};
use p3dp_gcode::calibration::{self, Kind as CalibrationKind};
use p3dp_gcode::{
    check_accelerations, check_block, check_extrusion_for, check_program, check_speeds, pauses,
    read_motion_for, risky_commands, BlockJob, ExtrusionLimits, Place,
};
use p3dp_link::bambu_feed::{Evidence, FakeTransport};
use p3dp_profiles::export::{
    export, export_filament, export_process, export_project_settings, Target as ExportTarget,
};
use p3dp_profiles::filament::{FilamentCatalog, Nozzle};
use p3dp_profiles::{
    motion_limits, suite_machines, FilamentProfile, MotionLimits, PrinterProfile, ResinCatalog,
    ResinKind, Technology,
};
use p3dp_slicer::collide::{check_sequence as check_sequence_shapes, CollisionConfig, Part};
use p3dp_slicer::machine_check::{self, Held};
use p3dp_slicer::{Machine, Placement, SliceConfig, UserGcode};
use std::collections::HashMap;
use std::io::IsTerminal;

/// The room left between copies, over what the settings lay round each part, in millimetres.
const COPY_GAP_MM: f64 = 5.0;

/// What a run produced.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Outcome {
    fn ok(out: String) -> Outcome {
        Outcome {
            code: 0,
            out,
            err: String::new(),
        }
    }

    fn fail(err: String) -> Outcome {
        Outcome {
            code: 1,
            out: String::new(),
            err,
        }
    }

    fn usage(err: &str) -> Outcome {
        Outcome {
            code: 2,
            out: String::new(),
            err: format!("{err}\n\n{USAGE}"),
        }
    }
}

/// The help text.
pub const USAGE: &str = "phoenix-3dp: prepare and send 3D prints (simulators only: nothing here has run on a printer)

  phoenix-3dp printers [--vendor NAME] [--tech fdm|msla] [--search TEXT]
  phoenix-3dp machines [--search TEXT]
  phoenix-3dp machine ID [--nozzle MM] [--process draft|standard|fine|strong [--out FILE] [--force]]
  phoenix-3dp import FILE.3mf|FILE.json|FILE.ini [--out SETTINGS] [--force]
  phoenix-3dp info MODEL [--printer ID]
  phoenix-3dp check-profile ID [--gcode FILE]
  phoenix-3dp check-profile --file PROFILE [--gcode FILE]
  phoenix-3dp check-profile ID|--file PROFILE --set \"key=value;key=value\" [--save FILE] [--force]
  phoenix-3dp mesh FILE [--max-range MM] [--max-step MM] [--printer ID] [--strict] [--config FILE]
  phoenix-3dp calibrate temperature-tower|pressure-advance|retraction|max-flow|flow|first-layer|acceleration|fan --printer ID [--start N] [--end N] [--steps N] [--layers N] [--out FILE.gcode] [--force] [--pick STEP [--save SETTINGS]] [--config FILE]
  phoenix-3dp export-profile ID|FILE --target prusa-ini|orca-json [--kind printer|filament|process] [--out FILE] [--force]
  phoenix-3dp export-project MODEL --target prusa-ini|orca-json --printer ID --out FILE.3mf [--process LEVEL] [--settings FILE] [--set \"key=value;key=value\"] [--filament ID] [--nozzle MM] [--hardened] [--name NAME] [--force]
  phoenix-3dp bambu-state FILE|--simulate [--seed N] [--steps N] [--upto N] [--lang CODE] [--config FILE]
  phoenix-3dp bambu-direct status|fingerprint|set-code|forget-code|forget-certificate --config FILE [--lang CODE]
  phoenix-3dp bambu-direct stop|pause|resume|home|light on|off|move X|Y|Z MM|extrude MM|nozzle C|bed C|fan PERCENT|start PATH --config FILE [--yes]
  phoenix-3dp wss fingerprint|forget --config FILE [--lang CODE]
  phoenix-3dp wss remember FINGERPRINT --config FILE [--lang CODE]
  phoenix-3dp wss follow [--updates N] --config FILE [--lang CODE]
  phoenix-3dp convert IN OUT [--printer ID] [--plate N] [--force]
  phoenix-3dp filaments [--printer ID] [--nozzle MM] [--hardened]
  phoenix-3dp resins [--kind KIND] [--printer ID] [--part-ml ML]
  phoenix-3dp fit MODEL --printer ID [--process LEVEL] [--settings FILE] [--set \"key=value;key=value\"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE]
  phoenix-3dp slice MODEL|FILE.eh3d --printer ID [--filament-choice database|project] [--no-ask] [--no-project-extras] [--process LEVEL] [--settings FILE] [--set \"key=value;key=value\"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE] [--tools ID[:RRGGBB],... [--changes LAYER:TOOL,HEIGHTmm:TOOL] [--multi-settings FILE] [--multi-set \"key=value;key=value\"] [--head-offsets \"tool_1 = X, Y, Z\"] [--paint FILE]] [--report] [--out FILE.gcode|FILE.gcode.3mf] [--save-settings FILE] [--force]
  phoenix-3dp check-sequence MODEL --printer ID --copies N [--process LEVEL] [--settings FILE] [--set \"key=value;key=value\"] [--turn DEG] [--scale PERCENT] [--collision-settings FILE] [--collision-set \"key=value;key=value\"] [--gap MM] [--find-gap]
  phoenix-3dp link-state --family moonraker|octoprint|prusalink|duet --simulate [--live] [--steps N] [--lang CODE] [--config FILE]
  phoenix-3dp server-events --simulate [--events N] [--lang CODE] [--config FILE]
  phoenix-3dp my-printers list|status --config FILE [--lang CODE]
  phoenix-3dp my-printers set-key|forget-key|fingerprint PRINTER --config FILE [--lang CODE]
  phoenix-3dp my-printers pause|resume|cancel|stop PRINTER --config FILE [--yes]
  phoenix-3dp my-printers start PRINTER FILE --config FILE [--yes]
  phoenix-3dp my-printers upload PRINTER FILE.gcode [--start] --config FILE [--yes]
  phoenix-3dp project FILE.3mf|FILE.bgcode|FILE.gcode|FILE.sl1|FILE.goo|FILE.cbddlp|FILE.ctb [--thumbnail FILE] [--extract-gcode FILE] [--paint FILE [--plate N]] [--force] [--bottom-layers N] [--lift MM] [--light-power MW]
  phoenix-3dp project list FILE.eh3d [--json]
  phoenix-3dp project save FILE.eh3d [--model MODEL] [--settings FILE] [--printer ID] [--filament ID] [--gcode FILE.gcode] [--start-gcode FILE] [--end-gcode FILE] [--printer-file PROFILE] [--filament-file PROFILE] [--process-file SETTINGS] [--name NAME] [--id ID]
  phoenix-3dp project layers FILE.eh3d [--layer N] [--printer ID]
  phoenix-3dp project import FILE.eh3d MODEL|FILE.gcode [--printer ID] [--name NAME] [--id ID] [--strict]
  phoenix-3dp project open FILE.eh3d [--into DIR] [--printer ID] [--filament-choice database|project] [--no-ask] [--strict] | take FILE.eh3d BRANCH NAME [--printer ID] [--strict] | extract FILE.eh3d BRANCH DIR
  phoenix-3dp settings [--search TEXT] [--settings FILE]
  phoenix-3dp help [COMMAND]
  phoenix-3dp version

Every command also takes --config FILE (the settings) and --lang CODE (en, es, de, fr, it, ja, zh, pt).
`help COMMAND`, or `--help` after a command, shows the help of that command alone; a name, an option or a setting that is not known is told with the closest one there is.
`settings` lists every setting of the slicer with the value the program starts from, or with those of --settings over them and the default beside the ones that differ;
--search keeps the names that have a text.
A 3MF may be made of objects with components and keep them in several files of the package; the items marked as not printable and the regions of a project (modifiers,
support blockers and enforcers) are left out, and a project with a negative part is refused. `convert --plate N` takes one plate of a project; `project --paint FILE`
writes the filament slot of every triangle (of its whole-triangle paint, its part or its object) as the file that `slice --paint` reads, and lists the filaments of the slots.
The models are STL, OBJ and 3MF; OUT is chosen by its extension (.stl, .obj, .3mf).
`machines` and `machine` show the catalog of printers of the suite: what each maker publishes, with its pages, the filaments and processes to start from and, with --process,
a settings file for `slice`. `import` brings the settings of a 3MF project or of a JSON or INI profile of yours, tells every key it applied, did not apply, did not use
or did not read, and with --out writes the applied ones as a settings file. Nothing is sent to a printer.
`project layers` lists the layers of the G-code of a project. A filament profile (--filament-file) and a process profile (--process-file) of yours are kept in the project; a filament the database does not have is added to the window when the project is opened. One with the identifier or the name of a filament of the database and other values is shown with the differences, and you choose: in the window, or in `project open` and `slice` with --filament-choice or their question; with no question (--no-ask, or no terminal) the one of the database is used and it is said. Your choice is kept in the project and you are asked again only if the values change; a signed project is not written in the command line. The database itself is never changed. A printer profile kept in a project (--printer-file) can only lower the limits and the volume of the same
printer, never raise them. The G-code of a project and of `check-profile --gcode` is checked for temperatures, for speeds past the top speed the maker states, for moves past the build volume and for commands that act on
the machine itself.
With --strict, `project import`, `open` and `take` also end with 1 when the temperatures of a G-code could not be checked.
`project list`, `save`, `import`, `open`, `take` and `extract` work on a project of the suite (.eh3d), one file with a branch for each program, of which this program writes the
branch 3dp only; their exit code is 1 when there is something to read and 2 when they could not be done.
`mesh` reads the map of the bed that Klipper saves or Marlin prints and tells its range, mean, deviation and largest step; going past a limit is a warning (exit code 0), and a failure
(exit code 1) with --strict or `mesh_strict = on`. The limits are `mesh_max_range_mm` (1) and `mesh_max_step_mm` (0.3) of the settings file, `mesh_limits_<printer id> = RANGE,STEP` for one printer
(--printer, or `default_printer`), and --max-range and --max-step win over all of them.
`calibrate` writes the G-code of a small test piece in which one setting changes from step to step (the temperature of the nozzle, the pressure advance, the retraction, the speed that grows the flow, the factor of the flow, the
level of a first layer, the acceleration or the speed of the part fan), for the dialect, the temperature limits and the volume of the printer; without --out it only lists the steps. The figures it starts from are the `calibration_*` keys of the settings file, careful ones for a 0.4 mm nozzle and PLA; a step past a limit of the printer is refused, never cut down, and nothing has been printed on a real printer. It also says what to look at in the piece; --pick STEP, with the same
--start, --end and --steps as the piece that was printed, gives the setting of the step you chose, and --save writes it into a settings file for `slice`, keeping its other lines.
`link-state` reads a printer in memory with the driver of Moonraker, OctoPrint, PrusaLink or Duet, by asking and, with --live, pushed over the WebSocket of Moonraker or the SockJS socket of OctoPrint; `server-events` follows the stream of events of the
`my-printers` reads your own Moonraker, OctoPrint, PrusaLink and Duet printers over the local network and shows them in one list (`status` ends with 1 when no printer of the list answers, 2 is a mistake in the command); the settings file names each one (`myprinter_1_name`, `myprinter_1_family`, `myprinter_1_address`, and `myprinter_1_profile` to send orders). It is off until `myprinters_network = on`. Orders (pause, resume, cancel, stop, start, upload) are off until `myprinters_orders = on` and each one needs `--yes`. A key or a password is never written in a file: `set-key` keeps it in the keychain of the system, or `EH3D_PRINTER_KEY_1` gives it. An `https://` address needs `myprinters_tls = on` (off by default) and `myprinter_1_fingerprint`, which `fingerprint` shows for you to compare. Tried only against servers made for tests, never against a real printer.
EH3D server over a WebSocket and keeps the queue of the Device tab from it; both read only what is in memory, nothing is asked of a network or a printer.
`export-project` writes a model with the settings of its job (printer, filament, process) as a 3MF project of another slicer, the settings in the file that program keeps them in; it has not been opened there.
`export-profile` writes a printer of the catalog as the settings file of another slicer (the shape and the height of the bed, the nozzle and the flavour of the G-code); --kind filament writes a filament of the catalog and --kind process the slicing settings of a file over the defaults. None has been opened in that program.
`slice` makes the layers and the G-code of a closed model for a printer of the catalog and refuses, never cuts down, what does not fit or goes past a limit;
without --out it only reports; with --process it starts from that process for the nozzle (the keys of --settings win over it); the highest speed, acceleration and flow
the maker states are kept to. A project (.eh3d) is sliced in place of a model: its parts where they are on the bed, its settings (your flags go over them), its printer
(--printer wins; with a project it may be left out when the project names one), its filament (--filament wins) and the printer profile it carries, which only lowers limits;
its process profile and its start and end G-code are used and what they change is printed (your own flags go over them; --no-project-extras leaves them out); --turn, --scale, --copies and --gap are refused. --start-gcode and --end-gcode add your own lines to the ones of the program, checked line by line against the limits and the volume. `fit` tells,
without slicing, whether the job fits and keeps to the machine. --turn turns the part about the vertical, --scale sizes it and --copies lays several of it in rows on the bed
(all of them or none); --set changes single settings over the settings file and --save-settings writes the ones the slice used. --tools slices with several materials: one filament of the
catalog per tool (the first is T0) with its colour, --changes says from which layer, or from which height, another tool prints, --multi-settings and --multi-set give the purge tower and the purge, and --head-offsets
the place of each head of a toolchanger from the first, --paint FILE (runs of triangles as COUNT:TOOL, for one part, instead of --changes) gives each layer the tool that has most of its painted surface (the colour changes between layers, never inside one); a printer without a system for several materials is refused, and so is a tower that does not fit; the package then lists one filament per tool. `check-sequence` prints the copies one after another, the lowest first, and puts the head (a profile of steps over the tip) and the gantry at every point
of every layer against the heights of the parts already finished, with their brim and supports; the head and gantry figures are those of --collision-settings (or, with no flag, of the file the key `collision_settings` of --config names; `head_sections`, `gantry_z_mm`, `gantry_half_y_mm`, `cell_mm`, `margin_mm`, `max_conflicts`),
careful guesses until the owner sets them for the printer, and the exit code is 1 when the head would hit a part (the moves between the lines of a layer are looked at too). --gap MM leaves more room between the copies (for `slice`
and `fit` too) and --find-gap tells the least extra room at which nothing would be hit. A name that ends in .gcode.3mf writes the package
of a printer of the Bambu family (G-code, checksum, picture and figures; its layout is not published in full by the maker and no printer has been given one); `project` checks such
a package and takes its G-code or its picture out. With --report it also tells the material, its cost, the time and the layers. `resins` lists the resins and, with --part-ml, what a part of that
volume takes. `check-profile --set` edits a copy of a profile (a limit past the figure of the maker is allowed and told) and --save writes it as a profile file. `project` reads the
objects, plates and settings of a 3MF project saved by another program, the header and thumbnails of a binary G-code file, the figures and thumbnails in the comments of a plain
G-code file, or the header of an open package of resin layers (.sl1) with an estimate of its time; all of it read only. The binary files of resin printers are read from the public
descriptions of their formats with hard limits: .goo, .cbddlp and .ctb of version 2 give their header (the resolution, the size of a pixel, the layers, the exposures, the lift, the
time and the resin the file says) after the runs of every layer were counted and the checksum or the cipher that the description documents was applied. A .ctb of version 3, with or
without a key, is read the same way and marked NOT TESTED on real files; .ctb of the versions 4 and 5,
.photon, .pwmx, .phz, .fdg and .lys are refused with exit code 1 and the words `unsupported format (version)` or `unsupported format (type)`.
`bambu-state` shows the state of a Bambu Lab printer as the five panels of the window do (status, temperatures, progress, AMS and errors), read only, from a capture of the messages of its
report (a JSON array of messages, an object with `messages`, one message or one message in each line) or, with --simulate, from a printer made up by --seed (1) and --steps (20, from 1 to 1000);
--upto N reads only the first N messages, to see the print at that point. A message that cannot be read is told as a warning with its stable code (`bambu-report-...`) and skipped, and a
value out of range is dropped and counted, never cut down. The exit code is 1 when the file cannot be read or no report with a state was found. Nothing is read from a printer or sent to one.
`bambu-direct` talks to a Bambu Lab printer in LAN mode with no server, and is off until the settings file says `bambu_direct = on` (with `bambu_host`, `bambu_serial` and the certificate:
`bambu_fingerprint`, or `bambu_remember_certificate = on`). `set-code` reads the access code from the keyboard and keeps it in the keychain of the system (without one, the variable
EH3D_BAMBU_CODE gives it); it is never written to a file. `fingerprint` shows the certificate at that address and sends nothing. `status` shows the five panels. Stop, pause and the light are
always allowed; the other orders need their switch (`bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, all off) and --yes, and are refused while a
job is under way. `start-project NAME [PLATE]` starts a .3mf that is on the printer (the switch of the jobs). `upload FILE` writes a .3mf or .gcode to the storage of the printer by FTP over
TLS: it needs `bambu_allow_upload = on` (off) and --yes, is refused while a job is under way, over `bambu_max_upload_mb` or after `bambu_upload_timeout_s`, and goes only to the pinned
certificate. `camera PICTURE.jpg [COUNT]` reads pictures of the camera into new files, read only. It has been tried only against a simulator, never against a real printer.";

/// `project list|save|import|open|take|extract`: a project of the suite (`.eh3d`). `--config` gives the limits and `--lang` is taken like in every command.
fn suite_project(args: &[String], ask: Option<eh3dcli::Ask>) -> Outcome {
    let mut words = Vec::new();
    let mut flags = HashMap::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--config" | "--lang" => match it.next() {
                Some(v) => {
                    flags.insert(a.trim_start_matches('-').to_string(), v.clone());
                }
                None => return Outcome::usage(&format!("{a} needs a value")),
            },
            _ => words.push(a.clone()),
        }
    }
    let settings = match load_config(&Parsed {
        positional: Vec::new(),
        flags,
    }) {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e),
    };
    let done = eh3dcli::run_asking(&words, &settings.limits, ask);
    Outcome {
        code: done.code,
        out: done.out,
        err: done.err,
    }
}

struct Parsed {
    positional: Vec<String>,
    flags: HashMap<String, String>,
}

/// Splits the arguments of a command into positionals, flags with a value and switches.
fn parse(args: &[String], with_value: &[&str], switches: &[&str]) -> Result<Parsed, String> {
    let mut positional = Vec::new();
    let mut flags = HashMap::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if let Some(name) = a.strip_prefix("--") {
            if switches.contains(&name) {
                flags.insert(name.to_string(), String::new());
            } else if with_value.contains(&name) {
                let v = it.next().ok_or_else(|| format!("--{name} needs a value"))?;
                if flags.insert(name.to_string(), v.clone()).is_some() {
                    return Err(format!("--{name} is given twice"));
                }
            } else {
                let known = with_value.iter().chain(switches).copied();
                let hint = match p3dp_core::suggest::closest(name, known) {
                    Some(w) => format!(" (did you mean --{w}?)"),
                    None => String::new(),
                };
                return Err(format!("--{name} is not an option of this command{hint}"));
            }
        } else {
            positional.push(a.clone());
        }
    }
    Ok(Parsed { positional, flags })
}

fn load_config(p: &Parsed) -> Result<AppConfig, String> {
    match p.flags.get("config") {
        None => Ok(AppConfig::default()),
        Some(path) => {
            let meta = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
            if meta.len() > p3dp_core::kv::MAX_BYTES as u64 {
                return Err(format!("{path}: the settings file is too large"));
            }
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            AppConfig::from_text(&text).map_err(|e| format!("{path}: {e}"))
        }
    }
}

/// Below this nozzle temperature (°C) a slice says that the filament would be pushed cold.
pub(crate) const COLD_NOZZLE_C: f64 = 150.0;

fn state_of(p: &Parsed, env_lang: Option<&str>) -> Result<AppState, String> {
    let config = load_config(p)?;
    // the order is: --lang, the settings file, the environment, English
    let asked = match p.flags.get("lang") {
        Some(code) => Some(
            Lang::from_code(code)
                .ok_or_else(|| "--lang is one of en, es, de, fr, it, ja, zh, pt".to_string())?,
        ),
        None => None,
    };
    let lang = asked
        .or(config.lang)
        .unwrap_or_else(|| Lang::detect(None, env_lang));
    AppState::new(config, lang)
}

/// Runs a command. `env_lang` is the language of the environment (`PHOENIX_3DP_LANG` or `LANG`).
pub fn run(args: &[String], env_lang: Option<&str>) -> Outcome {
    // a question is asked only of a person: both ends are a terminal (never in a script or a pipe)
    let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let prompt = |text: &str| {
        eprint!("{text}");
        let mut line = String::new();
        // no line at all (the end of the input) is no answer
        (std::io::stdin().read_line(&mut line).ok()? > 0).then_some(line)
    };
    let ask: Option<eh3dcli::Ask> = if terminal { Some(&prompt) } else { None };
    run_asking(args, env_lang, ask)
}

/// The same with the person to ask given: nobody (`None`) in a script, or the one who answers the questions of `slice` and `project open`.
pub fn run_asking(args: &[String], env_lang: Option<&str>, ask: Option<eh3dcli::Ask>) -> Outcome {
    let Some((cmd, rest)) = args.split_first() else {
        return Outcome::usage("no command given");
    };
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        if let Some(text) = crate::clihelp::command_help(USAGE, cmd) {
            return Outcome::ok(text);
        }
    }
    match cmd.as_str() {
        "help" | "--help" | "-h" => help(rest),
        "version" | "--version" | "-V" if rest.is_empty() => {
            Outcome::ok(format!("phoenix-3dp {}\n", crate::VERSION))
        }
        "version" | "--version" | "-V" => Outcome::usage("version takes no argument"),
        "settings" => list_settings(rest),
        "printers" => printers(rest, env_lang),
        "machines" => machines(rest, env_lang),
        "machine" => machine(rest, env_lang),
        "import" => import_file(rest, env_lang),
        "info" => info(rest, env_lang),
        "check-profile" => check_profile(rest, env_lang),
        "convert" => convert(rest, env_lang),
        "filaments" => filaments(rest, env_lang),
        "resins" => resins(rest, env_lang),
        "mesh" => mesh_check(rest),
        "calibrate" => calibrate(rest, env_lang),
        "export-profile" => export_profile(rest, env_lang),
        "export-project" => export_project(rest, env_lang),
        "bambu-state" => bambu_state(rest, env_lang),
        "bambu-direct" => {
            crate::bambu_directcli::run(rest, env_lang, crate::bambu_directcli::Deps::system())
        }
        "wss" => crate::wss_cli::run(rest, env_lang),
        "my-printers" => crate::mine_cli::run(rest, env_lang, crate::mine_cli::Deps::system()),
        "fit" => fit_job(rest, env_lang),
        "slice" => slice(rest, env_lang, ask),
        "check-sequence" => check_sequence(rest, env_lang),
        "link-state" => link_state(rest, env_lang),
        "server-events" => server_events(rest, env_lang),
        "project"
            if rest
                .first()
                .is_some_and(|w| eh3dcli::WORDS.contains(&w.as_str())) =>
        {
            suite_project(rest, ask)
        }
        "project" => project(rest, env_lang),
        other => {
            let names = crate::clihelp::commands(USAGE);
            let extra = ["help", "version", "settings"];
            let hint = p3dp_core::suggest::hint(other, names.into_iter().chain(extra));
            Outcome::usage(&format!("{other:?} is not a command{hint}"))
        }
    }
}

/// `help [COMMAND]`: the help of the program or of one command.
fn help(args: &[String]) -> Outcome {
    match args {
        [] => Outcome::ok(format!("{USAGE}\n")),
        [name] => match crate::clihelp::command_help(USAGE, name) {
            Some(text) => Outcome::ok(text),
            None => Outcome::usage(&format!(
                "{name:?} is not a command{}",
                p3dp_core::suggest::hint(name, crate::clihelp::commands(USAGE))
            )),
        },
        _ => Outcome::usage("help takes one command"),
    }
}

/// `settings [--search TEXT]`: every setting of the slicer with the value the program starts from, or the values of a file over them.
fn list_settings(args: &[String]) -> Outcome {
    let p = match parse(args, &["search", "settings", "lang", "config"], &[]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    if !p.positional.is_empty() {
        return Outcome::usage("settings takes no file: use --settings FILE");
    }
    let start = SliceConfig::default();
    let config = match p.flags.get("settings") {
        None => start.clone(),
        Some(path) => match read_text(path)
            .and_then(|t| SliceConfig::from_text(&t).map_err(|e| format!("{path}: {e}")))
        {
            Ok(c) => c,
            Err(e) => return Outcome::fail(e),
        },
    };
    let search = p
        .flags
        .get("search")
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let mut out = String::new();
    for key in p3dp_slicer::config::KEYS {
        if !key.contains(&search) {
            continue;
        }
        let (Some(now), Some(first)) = (config.value_of(key), start.value_of(key)) else {
            continue;
        };
        out.push_str(&format!("{key} = {now}"));
        if now != first {
            out.push_str(&format!("   # default {first}"));
        }
        out.push('\n');
    }
    if out.is_empty() {
        return Outcome::fail(format!(
            "no setting has {search:?} in its name{}",
            p3dp_core::suggest::hint(&search, p3dp_slicer::config::KEYS)
        ));
    }
    Outcome::ok(out)
}

/// The number of a flag that is a number, if the flag is given.
fn number_flag(p: &Parsed, name: &str) -> Result<Option<f64>, String> {
    match p.flags.get(name) {
        None => Ok(None),
        Some(v) => v
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .map(Some)
            .ok_or_else(|| format!("--{name} takes a number")),
    }
}

/// The number of a flag that is a whole number, if the flag is given.
fn count_flag(p: &Parsed, name: &str) -> Result<Option<u32>, String> {
    match p.flags.get(name) {
        None => Ok(None),
        Some(v) => v
            .trim()
            .parse::<u32>()
            .map(Some)
            .map_err(|_| format!("--{name} takes a whole number")),
    }
}

/// `calibrate KIND --printer ID`: the G-code of a calibration piece for a printer of the catalog (see the module `calibration` of the G-code crate).
fn calibrate(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &[
            "printer", "config", "lang", "out", "start", "end", "steps", "layers", "pick", "save",
        ],
        &["force"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [name] = p.positional.as_slice() else {
        return Outcome::usage(
            "calibrate takes one kind: temperature-tower, pressure-advance, retraction, max-flow, flow, first-layer, acceleration or fan",
        );
    };
    let Some(kind) = CalibrationKind::from_name(name) else {
        return Outcome::usage(&format!("{name:?} is not a calibration"));
    };
    let Some(id) = p.flags.get("printer") else {
        return Outcome::usage("calibrate needs --printer ID (see `phoenix-3dp printers`)");
    };
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    if !state.select_printer(id) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(profile) = state.printer().cloned() else {
        return Outcome::fail(format!("{id}: no such printer in the catalog"));
    };
    let (Technology::Fdm, Some(limits)) = (profile.technology, profile.limits) else {
        return Outcome::fail(format!(
            "{id}: a resin printer takes layers, and these calibrations are for filament printers"
        ));
    };
    let settings = state.config.calibration.clone();
    let mut sweep = calibration::default_sweep(kind, &settings);
    for (flag, slot) in [("start", &mut sweep.start), ("end", &mut sweep.end)] {
        match number_flag(&p, flag) {
            Ok(Some(v)) => *slot = v,
            Ok(None) => {}
            Err(e) => return Outcome::usage(&e),
        }
    }
    for (flag, slot) in [
        ("steps", &mut sweep.steps),
        ("layers", &mut sweep.layers_per_step),
    ] {
        match count_flag(&p, flag) {
            Ok(Some(v)) => *slot = v,
            Ok(None) => {}
            Err(e) => return Outcome::usage(&e),
        }
    }
    let made = match calibration::generate(
        kind,
        &sweep,
        &settings,
        profile.dialect,
        limits,
        profile.volume_mm,
    ) {
        Ok(c) => c,
        Err(e) => return Outcome::fail(format!("{id}: {e}")),
    };
    if kind == CalibrationKind::Acceleration {
        let known = match motion_limits(&profile.id) {
            Ok(m) => m.max_acceleration_mm_s2,
            Err(e) => return Outcome::fail(format!("{id}: {e}")),
        };
        if let Some(max) = known {
            if let Some(v) = check_accelerations(&made.gcode, max).first() {
                return Outcome::fail(format!(
                    "{id}: {:?} is past the highest acceleration the maker states, {max} mm/s2: give a lower --end",
                    v.command
                ));
            }
        }
    }
    let picked = match count_flag(&p, "pick") {
        Ok(None) if p.flags.contains_key("save") => {
            return Outcome::usage("--save belongs to --pick")
        }
        Ok(None) => None,
        Ok(Some(n)) => match (n as usize).checked_sub(1).and_then(|i| made.values.get(i)) {
            Some(value) => Some((n, *value)),
            None => {
                return Outcome::usage(&format!(
                    "--pick takes a step from 1 to {}",
                    made.values.len()
                ))
            }
        },
        Err(e) => return Outcome::usage(&e),
    };
    let mut out = format!(
        "{} for {}: {} steps, {} layers\n",
        kind.name(),
        profile.title(),
        made.values.len(),
        made.layers
    );
    for (i, v) in made.values.iter().enumerate() {
        out.push_str(&format!(
            "  step {}: {} ({})\n",
            i + 1,
            p3dp_gcode::writer::num(*v),
            kind.unit()
        ));
    }
    if kind == CalibrationKind::MaxFlow {
        let fastest = match motion_limits(&profile.id) {
            Ok(m) => m.max_speed_mm_s,
            Err(e) => return Outcome::fail(format!("{id}: {e}")),
        };
        if let Some(max) = fastest {
            let section = settings.line_width_mm() * settings.layer_mm;
            for (i, v) in made.values.iter().enumerate() {
                let speed = v / section;
                if speed > max {
                    out.push_str(&format!(
                        "warning: step {} asks for {} mm/s, above the {} mm/s the maker states: the printer may run slower than asked\n",
                        i + 1,
                        p3dp_gcode::writer::num(speed),
                        p3dp_gcode::writer::num(max)
                    ));
                }
            }
        }
    }
    let lang = state.lang;
    out.push_str(&format!(
        "{} {}\n",
        Say::Head.tr(lang),
        Say::Look(kind).tr(lang)
    ));
    if let Some((step, value)) = picked {
        let Some(key) = kind.setting() else {
            return Outcome::fail(Say::NoSetting.tr(lang).to_string());
        };
        let value = p3dp_gcode::writer::num(value);
        out.push_str(&format!(
            "{} {key} = {value}\n",
            fill(Say::Picked.tr(lang), &[&step.to_string()])
        ));
        if let Some(target) = p.flags.get("save") {
            if let Err(e) = save_setting(target, key, &value) {
                return Outcome::fail(e);
            }
            out.push_str(&format!("written to {target}\n"));
        }
    }
    out.push_str(&format!(
        "{} lines of G-code; nothing has been printed on a real printer\n",
        made.gcode.lines().count()
    ));
    if p3dp_gcode::requires_package(profile.dialect) {
        out.push_str(
            "this printer refuses a loose G-code file: the program has to go inside a package\n",
        );
    }
    if let Some(target) = p.flags.get("out") {
        if !target.to_ascii_lowercase().ends_with(".gcode") {
            return Outcome::usage("--out takes a name that ends in .gcode");
        }
        if let Err(e) = write_new(target, &made.gcode, p.flags.contains_key("force")) {
            return Outcome::fail(e);
        }
        out.push_str(&format!("written to {target}\n"));
    }
    Outcome::ok(out)
}

/// Writes `key = value` into a settings file of the slicer: the line of that key is replaced, the others are kept, and a file that is not there is made. A file that is not a
/// settings file of the slicer is left as it is.
fn save_setting(path: &str, key: &str, value: &str) -> Result<(), String> {
    let old = if std::path::Path::new(path).exists() {
        read_text(path)?
    } else {
        String::new()
    };
    let mut text = String::new();
    let mut written = false;
    for line in old.lines() {
        let this = line.split_once('=').map(|(k, _)| k.trim());
        if this == Some(key) && !line.trim_start().starts_with('#') {
            if !written {
                text.push_str(&format!("{key} = {value}\n"));
                written = true;
            }
            continue;
        }
        text.push_str(line);
        text.push('\n');
    }
    if !written {
        text.push_str(&format!("{key} = {value}\n"));
    }
    SliceConfig::from_text(&text).map_err(|e| format!("{path}: {e}"))?;
    write_new(path, &text, true)
}

/// `convert IN.3mf OUT --plate N`: the objects of one plate of a project, as a model.
fn convert_plate(
    input: &str,
    output: &str,
    format: Format,
    plate: u32,
    state: &AppState,
) -> Outcome {
    let limits = &state.config.limits;
    let detail = read_limited(input, limits.max_file_bytes).and_then(|bytes| {
        p3dp_formats::threemf::read_detail(&bytes, limits, Some(plate))
            .map_err(|e| format!("{input}: {e}"))
    });
    let detail = match detail {
        Ok(d) => d,
        Err(e) => return Outcome::fail(e),
    };
    if let Some(e) = detail.mesh.validate(limits).errors().next() {
        return Outcome::fail(format!("{input}: {e}"));
    }
    let bytes = match write_mesh(&detail.mesh, format, "plate") {
        Ok(b) => b,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let tmp = format!("{output}.tmp-{}", std::process::id());
    if let Err(e) = std::fs::write(&tmp, &bytes) {
        return Outcome::fail(format!("{tmp}: {e}"));
    }
    if let Err(e) = std::fs::rename(&tmp, output) {
        let _ = std::fs::remove_file(&tmp);
        return Outcome::fail(format!("{output}: {e}"));
    }
    Outcome::ok(format!(
        "{output}: plate {plate}, {} triangles, {} bytes\n",
        detail.mesh.triangles.len(),
        bytes.len()
    ))
}

/// `export-profile ID|FILE --target prusa-ini|orca-json [--kind printer|filament|process]`: a printer or a filament of the catalog, or a file of slicing settings, as the
/// settings file of another slicer.
fn export_profile(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &["target", "kind", "config", "lang", "out"],
        &["force"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [id] = p.positional.as_slice() else {
        return Outcome::usage("export-profile takes the id of a printer");
    };
    let Some(target) = p
        .flags
        .get("target")
        .and_then(|t| ExportTarget::from_name(t))
    else {
        return Outcome::usage("export-profile needs --target prusa-ini or orca-json");
    };
    let made = match p.flags.get("kind").map_or("printer", String::as_str) {
        "printer" => exported_printer(&p, env_lang, id, target),
        "filament" => FilamentCatalog::builtin()
            .map_err(|e| e.to_string())
            .and_then(|c| {
                c.find(id)
                    .map(|f| export_filament(f, target))
                    .ok_or_else(|| format!("{id}: no such filament"))
            }),
        "process" => read_text(id).and_then(|text| {
            let c = SliceConfig::from_text(&text).map_err(|e| format!("{id}: {e}"))?;
            Ok(export_process("PHOENIX-3DP", &|k| c.value_of(k), target))
        }),
        _ => return Outcome::usage("--kind is printer, filament or process"),
    };
    let text = match made {
        Ok(t) => t,
        Err(e) => return Outcome::fail(e),
    };
    match p.flags.get("out") {
        None => Outcome::ok(text),
        Some(file) => match write_new(file, &text, p.flags.contains_key("force")) {
            Ok(()) => Outcome::ok(format!("{file}: written for {}\n", target.name())),
            Err(e) => Outcome::fail(e),
        },
    }
}

/// `export-project MODEL --target prusa-ini|orca-json --printer ID --out FILE.3mf`: the model and the settings of the job (printer, filament, process) as a 3MF project that the
/// other slicer opens: the settings go in the file that program keeps them in. The file has not been opened in those programs.
fn export_project(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &[
            "target", "printer", "settings", "config", "lang", "filament", "nozzle", "process",
            "set", "out", "name",
        ],
        &["force", "hardened"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [model] = p.positional.as_slice() else {
        return Outcome::usage("export-project takes one model file");
    };
    let Some(target) = p
        .flags
        .get("target")
        .and_then(|t| ExportTarget::from_name(t))
    else {
        return Outcome::usage("export-project needs --target prusa-ini or orca-json");
    };
    let (Some(id), Some(out)) = (p.flags.get("printer"), p.flags.get("out")) else {
        return Outcome::usage("export-project needs --printer ID and --out FILE.3mf");
    };
    let lower = out.to_ascii_lowercase();
    if !lower.ends_with(".3mf") || lower.ends_with(gcode3mf::SUFFIX) {
        return Outcome::usage(
            "--out is a project: a name that ends in .3mf and not in .gcode.3mf",
        );
    }
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    if !state.select_printer(id) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(profile) = state.printer().cloned() else {
        return Outcome::fail(format!("{id}: no such printer in the catalog"));
    };
    let job = match job_config(&p, &profile, state.lang) {
        Ok(j) => j,
        Err(e) => return e,
    };
    let filament = match p.flags.get("filament") {
        None => None,
        Some(fid) => match FilamentCatalog::builtin() {
            Ok(c) => match c.find(fid) {
                Some(f) => Some(f.clone()),
                None => return Outcome::fail(format!("{fid}: no such filament")),
            },
            Err(e) => return Outcome::fail(e.to_string()),
        },
    };
    if same_file(model, out) {
        return Outcome::fail(format!("{out}: the output is the model"));
    }
    if !p.flags.contains_key("force") && std::path::Path::new(out).exists() {
        return Outcome::fail(format!(
            "{out}: the file exists (use --force to replace it)"
        ));
    }
    if !state.load_model_file(model) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(mesh) = state.model.clone() else {
        return Outcome::fail("no model".to_string());
    };
    let name = p.flags.get("name").cloned().unwrap_or_else(|| {
        std::path::Path::new(model)
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    });
    let config = job.config;
    let settings = match export_project_settings(
        &profile,
        filament.as_ref(),
        Some(("PHOENIX-3DP", &|k| config.value_of(k))),
        target,
    ) {
        Ok(t) => t,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let entries: Vec<(&str, &[u8])> = match target {
        ExportTarget::PrusaIni => vec![("Metadata/Slic3r_PE.config", settings.as_bytes())],
        ExportTarget::OrcaJson => vec![
            ("Metadata/project_settings.config", settings.as_bytes()),
            (
                "Metadata/model_settings.config",
                b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n <plate>\n  <metadata key=\"plater_id\" value=\"1\"/>\n </plate>\n</config>\n",
            ),
        ],
    };
    let made = crate::project::Project::new(&name, &profile.id, mesh)
        .to_3mf()
        .and_then(|b| p3dp_formats::zip::with_entries(&b, &entries, &state.config.limits))
        .map_err(|e| e.to_string())
        .and_then(|bytes| package::write_whole(out, &bytes));
    match made {
        Ok(()) => Outcome::ok(format!(
            "{out}: a project for {} with the model, the printer and the settings of the job; it has not been opened in that program\n",
            target.name()
        )),
        Err(e) => Outcome::fail(e),
    }
}

fn exported_printer(
    p: &Parsed,
    env_lang: Option<&str>,
    id: &str,
    target: ExportTarget,
) -> Result<String, String> {
    let mut state = state_of(p, env_lang).map_err(|e| e.to_string())?;
    if !state.select_printer(id) {
        return Err(state.status.text(state.lang));
    }
    let Some(profile) = state.printer().cloned() else {
        return Err(format!("{id}: no such printer in the catalog"));
    };
    export(&profile, target).map_err(|e| e.to_string())
}

/// Writes a text to a file: an existing file is replaced only with `--force`, and the file is whole or not there.
fn write_new(target: &str, text: &str, force: bool) -> Result<(), String> {
    if !force && std::path::Path::new(target).exists() {
        return Err(format!(
            "{target}: the file exists (use --force to replace it)"
        ));
    }
    let tmp = format!("{target}.tmp-{}", std::process::id());
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| format!("{tmp}: {e}"))?;
    std::fs::rename(&tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{target}: {e}")
    })
}

fn text_of_lines(lines: Vec<String>) -> String {
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn machines(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(args, &["search", "config", "lang"], &[]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    if !p.positional.is_empty() {
        return Outcome::usage("machines takes no file");
    }
    let state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let catalog = match suite_machines() {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let query = p.flags.get("search").cloned().unwrap_or_default();
    let found = catalog.search(&query);
    Outcome::ok(text_of_lines(machine_view::list_lines(&found, state.lang)))
}

fn machine(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &["nozzle", "process", "out", "config", "lang"],
        &["force"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [id] = p.positional.as_slice() else {
        return Outcome::usage("machine takes one printer id (see `phoenix-3dp machines`)");
    };
    if p.flags.contains_key("out") && !p.flags.contains_key("process") {
        return Outcome::usage("--out writes the settings of a process: give --process");
    }
    let state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let catalog = match suite_machines() {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let Some(printer) = catalog.find(id) else {
        return Outcome::fail(format!(
            "{id}: not in the catalog of the suite (see `phoenix-3dp machines`)"
        ));
    };
    let asked = match p.flags.get("nozzle").map(|v| v.parse::<f64>()) {
        None => None,
        Some(Ok(n)) => Some(n),
        Some(Err(_)) => return Outcome::usage("--nozzle takes a number of millimetres"),
    };
    let nozzle = match machine_view::nozzle_of(printer, asked) {
        Ok(n) => n,
        Err(e) => return Outcome::fail(e),
    };
    let Some(name) = p.flags.get("process") else {
        return match machine_view::show_lines(printer, nozzle, state.lang) {
            Ok(lines) => Outcome::ok(text_of_lines(lines)),
            Err(e) => Outcome::fail(e),
        };
    };
    let Some(level) = Level::from_name(name) else {
        return Outcome::usage("--process is draft, standard, fine or strong");
    };
    let text = match machine_view::process_settings(printer, level, nozzle) {
        Ok(t) => t,
        Err(e) => return Outcome::fail(e),
    };
    match p.flags.get("out") {
        None => Outcome::ok(text),
        Some(target) => match write_new(target, &text, p.flags.contains_key("force")) {
            Ok(()) => Outcome::ok(format!(
                "{}\n",
                fill(ImportWord::Written.tr(state.lang), &[target])
            )),
            Err(e) => Outcome::fail(e),
        },
    }
}

fn import_file(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(args, &["out", "config", "lang"], &["force"]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [file] = p.positional.as_slice() else {
        return Outcome::usage("import takes one project or profile file");
    };
    let state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let bytes = match read_limited(file, state.config.limits.max_file_bytes) {
        Ok(b) => b,
        Err(e) => return Outcome::fail(e),
    };
    let report = match import::import(&bytes, &state.config.limits, &state.catalog) {
        Ok(r) => r,
        Err(e) => return Outcome::fail(format!("{file}: {e}")),
    };
    let mut out = text_of_lines(import::report_lines(&report, state.lang));
    let Some(target) = p.flags.get("out") else {
        return Outcome::ok(out);
    };
    // what was asked and cannot be done is a failure, and the report is still given
    let refused = |out: String, why: String| Outcome {
        code: 1,
        out,
        err: format!("{why}\n"),
    };
    if let Some(conflict) = &report.conflict {
        let why = fill(ImportWord::DoesNotHold.tr(state.lang), &[conflict]);
        return refused(out, why);
    }
    if report.applied.is_empty() {
        let why = ImportWord::NothingToWrite.tr(state.lang).to_string();
        return refused(out, why);
    }
    let same = match (std::fs::canonicalize(file), std::fs::canonicalize(target)) {
        (Ok(a), Ok(b)) => a == b,
        _ => file == target,
    };
    if same {
        return refused(out, "the output is the file that was imported".to_string());
    }
    match write_new(
        target,
        &report.settings_text(),
        p.flags.contains_key("force"),
    ) {
        Ok(()) => {
            out.push_str(&fill(ImportWord::Written.tr(state.lang), &[target]));
            out.push('\n');
            Outcome::ok(out)
        }
        Err(e) => refused(out, e),
    }
}

/// The nozzle that `--nozzle` and `--hardened` name: the first one the printer lists when none is named.
fn nozzle_of(p: &Parsed, printer: &PrinterProfile) -> Result<Nozzle, String> {
    let diameter_mm = match p.flags.get("nozzle") {
        Some(v) => v
            .parse::<f64>()
            .ok()
            .filter(|d| d.is_finite() && *d > 0.0)
            .ok_or_else(|| "--nozzle takes a number of millimetres".to_string())?,
        None => printer
            .nozzles_mm
            .iter()
            .copied()
            .find(|d| (d - 0.4).abs() < 1e-9)
            .or_else(|| printer.nozzles_mm.first().copied())
            .unwrap_or(0.4),
    };
    Ok(Nozzle {
        diameter_mm,
        hardened: p.flags.contains_key("hardened"),
    })
}

/// The filaments of the program, and what each one comes to on a printer when one is named.
fn filaments(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &["printer", "nozzle", "config", "lang"],
        &["hardened"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    if !p.positional.is_empty() {
        return Outcome::usage("filaments takes no file");
    }
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let printer = match p.flags.get("printer") {
        None => None,
        Some(id) => {
            if !state.select_printer(id) {
                return Outcome::fail(state.status.text(state.lang));
            }
            state.printer().cloned()
        }
    };
    let catalog = match FilamentCatalog::builtin() {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let nozzle = match printer.as_ref().map(|pr| nozzle_of(&p, pr)) {
        Some(Err(e)) => return Outcome::usage(&e),
        Some(Ok(n)) => Some(n),
        None => None,
    };
    let mut out = String::new();
    for f in &catalog.profiles {
        out.push_str(&format!(
            "{:<14} {:<18} nozzle {}-{} C (best {}), bed {}-{} C (best {}), fan {} %, {} g/cm3, {} mm, not verified\n",
            f.id,
            f.name,
            f.nozzle_c.lowest,
            f.nozzle_c.highest,
            f.nozzle_c.best,
            f.bed_c.lowest,
            f.bed_c.highest,
            f.bed_c.best,
            f.fan_percent.best,
            f.density_g_cm3,
            f.diameter_mm
        ));
        if let (Some(pr), Some(n)) = (printer.as_ref(), nozzle) {
            let c = f.check(pr, n);
            if c.ok() {
                out.push_str(&format!(
                    "    on {} with a {} mm nozzle: nozzle {} C, bed {} C\n",
                    pr.title(),
                    n.diameter_mm,
                    c.nozzle_c.unwrap_or(0.0),
                    c.bed_c.unwrap_or(0.0)
                ));
            } else {
                for i in &c.issues {
                    out.push_str(&format!(
                        "    on {}: NOT POSSIBLE, {}\n",
                        pr.title(),
                        i.text()
                    ));
                }
            }
            for a in &c.advice {
                out.push_str(&format!("    note: {}\n", a.text()));
            }
        }
    }
    out.push_str("the ranges are typical for each family of material, not the figures of a spool, and none has been tried on a machine\n");
    Outcome::ok(out)
}

/// The resins of the program; with a printer, only if it is a resin printer; with a volume, what a part of that volume takes.
/// `mesh FILE`: the map of the bed in the text that Klipper saves or Marlin prints, with its figures and what goes past the limits (exit code 1).
fn mesh_check(args: &[String]) -> Outcome {
    let p = match parse(
        args,
        &["max-range", "max-step", "printer", "config"],
        &["strict"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [file] = p.positional.as_slice() else {
        return Outcome::usage("mesh takes one file");
    };
    let config = match load_config(&p) {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e),
    };
    let printer = p
        .flags
        .get("printer")
        .cloned()
        .unwrap_or_else(|| config.default_printer.clone());
    if !printer
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Outcome::usage(
            "--printer takes the id of a printer: lower case letters, digits and hyphens",
        );
    }
    // the order is: the flags, the limits set for the printer, the settings file, the common sense of the program
    let mut limits = p3dp_gcode::MeshLimits {
        max_range_mm: config.mesh_max_range_mm,
        max_step_mm: config.mesh_max_step_mm,
    };
    let own = config
        .mesh_overrides
        .iter()
        .find(|o| !printer.is_empty() && o.printer_id == printer);
    if let Some(o) = own {
        limits.max_range_mm = o.range_mm;
        limits.max_step_mm = o.step_mm;
    }
    for (name, slot) in [
        ("max-range", &mut limits.max_range_mm),
        ("max-step", &mut limits.max_step_mm),
    ] {
        if let Some(v) = p.flags.get(name) {
            match v.parse::<f64>() {
                Ok(x) if x.is_finite() && x >= 0.0 => *slot = x,
                _ => {
                    return Outcome::usage(&format!("--{name} takes a number of millimetres"));
                }
            }
        }
    }
    let strict = p.flags.contains_key("strict") || config.mesh_strict;
    let bytes = match read_limited(file, 8 << 20) {
        Ok(b) => b,
        Err(e) => return Outcome::fail(e),
    };
    let meshes = match p3dp_gcode::mesh::parse(&String::from_utf8_lossy(&bytes)) {
        Ok(m) => m,
        Err(e) => return Outcome::fail(format!("{file}: {e}")),
    };
    let mut out = String::new();
    let mut problems = 0usize;
    for m in &meshes {
        let s = m.stats();
        out.push_str(&format!(
            "{file}: map {:?} ({}), {} rows by {} columns, {} points\n",
            m.name,
            match m.source {
                p3dp_gcode::MeshSource::Klipper => "Klipper",
                p3dp_gcode::MeshSource::Marlin => "Marlin",
            },
            s.rows,
            s.columns,
            s.points
        ));
        out.push_str(&format!(
            "  lowest {:.3} mm, highest {:.3} mm, range {:.3} mm, mean {:.3} mm, deviation {:.3} mm\n",
            s.min_mm, s.max_mm, s.range_mm, s.mean_mm, s.std_dev_mm
        ));
        out.push_str(&format!(
            "  largest step between neighbours {:.3} mm at row {}, column {}\n",
            s.max_step_mm, s.step_at.0, s.step_at.1
        ));
        for problem in m.judge(&limits) {
            problems += 1;
            if strict {
                out.push_str(&format!("  {problem}\n"));
            } else {
                out.push_str(&format!("  warning: {problem}\n"));
            }
        }
    }
    out.push_str(&format!(
        "limits: range {} mm, step {} mm{}{}\n",
        limits.max_range_mm,
        limits.max_step_mm,
        if own.is_some() {
            format!(" (set for the printer {printer})")
        } else {
            String::new()
        },
        if strict { ", strict" } else { "" }
    ));
    if problems > 0 && !strict {
        out.push_str(&format!(
            "{problems} warning(s) about the bed: nothing was refused; --strict (or `mesh_strict = on`) makes them a failure\n"
        ));
    }
    out.push_str("read only: nothing was sent to a printer; the limits are of common sense, not figures of a maker\n");
    Outcome {
        code: i32::from(problems > 0 && strict),
        out,
        err: if problems > 0 && strict {
            format!("{problems} problem(s) with the bed\n")
        } else {
            String::new()
        },
    }
}

fn resins(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(args, &["kind", "printer", "part-ml", "config", "lang"], &[]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    if !p.positional.is_empty() {
        return Outcome::usage("resins takes no file");
    }
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let catalog = match ResinCatalog::builtin() {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let kind = match p
        .flags
        .get("kind")
        .map(|k| ResinKind::from_name(k).ok_or(k))
    {
        Some(Err(k)) => {
            return Outcome::usage(&format!(
                "--kind {k:?} is not one of standard, tough, flexible, castable, clear, high-detail"
            ))
        }
        Some(Ok(k)) => Some(k),
        None => None,
    };
    let part_mm3 = match p.flags.get("part-ml").map(|v| v.parse::<f64>()) {
        Some(Ok(ml)) if ml.is_finite() && ml >= 0.0 => Some(ml * 1000.0),
        Some(_) => return Outcome::usage("--part-ml takes a number of millilitres, zero or more"),
        None => None,
    };
    if let Some(id) = p.flags.get("printer") {
        if !state.select_printer(id) {
            return Outcome::fail(state.status.text(state.lang));
        }
    }
    let printer = state
        .printer()
        .cloned()
        .filter(|_| p.flags.contains_key("printer"));
    let mut out = String::new();
    let mut n = 0;
    for r in catalog
        .profiles
        .iter()
        .filter(|r| kind.is_none_or(|k| r.kind == k))
    {
        if let Some(pr) = &printer {
            if let Err(e) = r.usable_on(pr) {
                return Outcome::fail(e.to_string());
            }
        }
        out.push_str(&format!(
            "{:<22} {:<30} {:<12} layer {}-{} um (best {}), exposure {} s ({} s for the first {} layers), lift {} mm at {} mm/min, {} nm, {} g/ml, wash with {}, not verified\n",
            r.id,
            r.name,
            r.kind.name(),
            r.layer_um.lowest,
            r.layer_um.highest,
            r.layer_um.best,
            r.normal_exposure_s.best,
            r.bottom_exposure_s.best,
            r.bottom_layers,
            r.lift_mm,
            r.lift_speed_mm_min,
            r.wavelength_nm,
            r.density_g_ml,
            r.wash.name()
        ));
        if let Some(v) = part_mm3 {
            match report::resin_line(r, v, &state.config, state.lang) {
                Ok(l) => out.push_str(&format!("    {l}\n")),
                Err(e) => return Outcome::fail(e),
            }
        }
        n += 1;
    }
    out.push_str(&format!("{n} resins\n"));
    out.push_str("the exposures are starting points for a monochrome-screen printer, not the figures of a bottle: they depend on the power of the light, and none has been tried on a machine\n");
    Outcome::ok(out)
}

fn printers(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(args, &["vendor", "tech", "search", "config", "lang"], &[]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    if !p.positional.is_empty() {
        return Outcome::usage("printers takes no file");
    }
    let state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let tech = match p
        .flags
        .get("tech")
        .map(|t| Technology::from_name(t).ok_or(t))
    {
        Some(Err(t)) => return Outcome::usage(&format!("--tech {t:?} is not fdm or msla")),
        Some(Ok(t)) => Some(t),
        None => None,
    };
    let vendor = p.flags.get("vendor").map(|v| v.to_ascii_lowercase());
    let query = p.flags.get("search").cloned().unwrap_or_default();
    let mut out = String::new();
    let mut n = 0;
    for pr in state.catalog.search(&query) {
        if tech.is_some_and(|t| pr.technology != t)
            || vendor
                .as_ref()
                .is_some_and(|v| !pr.vendor.to_ascii_lowercase().contains(v.as_str()))
        {
            continue;
        }
        let conns: Vec<&str> = pr.connectivity.iter().map(|c| c.name()).collect();
        out.push_str(&format!(
            "{:<26} {:<34} {:<4} {:>3}x{:<3}x{:<3} {:<8} {:<26} {}\n",
            pr.id,
            pr.title(),
            pr.technology.name(),
            pr.volume_mm[0],
            pr.volume_mm[1],
            pr.volume_mm[2],
            pr.dialect.name(),
            conns.join(","),
            if pr.verified {
                "verified"
            } else {
                "not verified"
            }
        ));
        n += 1;
    }
    out.push_str(&format!(
        "{n} printers\n{}\n",
        Msg::SimulatorOnly.tr(state.lang)
    ));
    Outcome::ok(out)
}

fn info(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(args, &["printer", "config", "lang"], &[]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [file] = p.positional.as_slice() else {
        return Outcome::usage("info takes one model file");
    };
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    if let Some(id) = p.flags.get("printer") {
        if !state.select_printer(id) {
            return Outcome::fail(state.status.text(state.lang));
        }
    }
    if !state.load_model_file(file) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let mut out = String::new();
    for l in state.model_report() {
        out.push_str(&l);
        out.push('\n');
    }
    Outcome::ok(out)
}

fn check_profile(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &["file", "gcode", "config", "lang", "set", "save"],
        &["force"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let profile: PrinterProfile = match (p.positional.as_slice(), p.flags.get("file")) {
        ([id], None) => match state.catalog.find(id) {
            Some(pr) => pr.clone(),
            None => return Outcome::fail(format!("{id}: no such printer in the catalog")),
        },
        ([], Some(path)) => {
            let text = match std::fs::metadata(path)
                .map_err(|e| e.to_string())
                .and_then(|m| {
                    if m.len() > p3dp_core::kv::MAX_BYTES as u64 {
                        Err("the profile file is too large".to_string())
                    } else {
                        std::fs::read_to_string(path).map_err(|e| e.to_string())
                    }
                }) {
                Ok(t) => t,
                Err(e) => return Outcome::fail(format!("{path}: {e}")),
            };
            match PrinterProfile::from_text(&text) {
                Ok(pr) => pr,
                Err(e) => return Outcome::fail(format!("{path}: {e}")),
            }
        }
        _ => return Outcome::usage("check-profile takes an id or --file PROFILE"),
    };
    let original = profile.clone();
    let mut profile = profile;
    let mut notes = String::new();
    if let Some(spec) = p.flags.get("set") {
        let edits = match set_pairs(spec) {
            Ok(e) => e,
            Err(e) => return Outcome::usage(&e),
        };
        match original.edited(&edits) {
            Ok(e) => {
                for c in original.diff(&e.profile) {
                    let shown = |s: &str| {
                        if s.is_empty() {
                            "-".to_string()
                        } else {
                            s.to_string()
                        }
                    };
                    notes.push_str(&format!(
                        "changed: {}: {} -> {}\n",
                        c.key,
                        shown(&c.from),
                        shown(&c.to)
                    ));
                }
                for l in report::notice_lines(&e.notices, state.lang) {
                    notes.push_str(&format!("note: {l}\n"));
                }
                profile = e.profile;
            }
            Err(e) => return Outcome::fail(e.to_string()),
        }
    }
    if let Some(path) = p.flags.get("save") {
        if !p.flags.contains_key("force") && std::path::Path::new(path).exists() {
            return Outcome::fail(format!(
                "{path}: the file exists (use --force to replace it)"
            ));
        }
        let tmp = format!("{path}.tmp-{}", std::process::id());
        if let Err(e) = std::fs::write(&tmp, profile.to_text()) {
            return Outcome::fail(format!("{tmp}: {e}"));
        }
        if let Err(e) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Outcome::fail(format!("{path}: {e}"));
        }
        notes.push_str(&format!("saved: {path}\n"));
    }
    let mut out = String::new();
    for l in profile_report(&profile, state.lang) {
        out.push_str(&l);
        out.push('\n');
    }
    out.push_str(&notes);
    let Some(gpath) = p.flags.get("gcode") else {
        return Outcome::ok(out);
    };
    let Some(limits) = profile.limits else {
        return Outcome::fail(format!(
            "{out}{gpath}: a resin printer takes layers, not G-code"
        ));
    };
    let size = match std::fs::metadata(gpath) {
        Ok(m) => m.len(),
        Err(e) => return Outcome::fail(format!("{gpath}: {e}")),
    };
    if size > state.config.limits.max_file_bytes {
        return Outcome::fail(format!(
            "{gpath}: the file is {size} bytes, more than the limit"
        ));
    }
    let text = match std::fs::read(gpath) {
        Ok(b) if package::target_of(gpath) == Target::Package => {
            match gcode3mf::read_gcode(&b, &state.config.limits) {
                Ok(Some(g)) if g.checksum != Checksum::Differs => g.text,
                Ok(Some(g)) => {
                    return Outcome::fail(format!(
                        "{out}{gpath}: {}",
                        fill(Msg::PackageSumBad.tr(state.lang), &[&g.name])
                    ))
                }
                Ok(None) => {
                    return Outcome::fail(format!(
                        "{out}{gpath}: the package carries no plate of G-code"
                    ))
                }
                Err(e) => return Outcome::fail(format!("{gpath}: {e}")),
            }
        }
        Ok(b) if bgcode::is_bgcode(&b) => {
            match bgcode_gcode::read_gcode(&b, &state.config.limits) {
                Ok(text) => text,
                Err(e) => return Outcome::fail(format!("{gpath}: {e}")),
            }
        }
        Ok(b) => match program_text(&b) {
            Ok((text, _)) => text.to_string(),
            Err(why) => return Outcome::fail(format!("{gpath}: {why}")),
        },
        Err(e) => return Outcome::fail(format!("{gpath}: {e}")),
    };
    let violations = check_program(&text, &limits);
    let mut err = String::new();
    if violations.is_empty() {
        out.push_str(&format!(
            "{gpath}: no temperature goes past the limits of this model\n"
        ));
    } else {
        for v in &violations {
            out.push_str(&format!(
                "{gpath}: line {}: {} ({})\n",
                v.line, v.error, v.command
            ));
        }
        err.push_str(&format!(
            "{} line(s) go past the limits of {}\n",
            violations.len(),
            profile.id
        ));
    }
    let motion = read_motion_for(&text, Some(profile.volume_mm), profile.dialect);
    for o in &motion.outside {
        out.push_str(&format!(
            "{gpath}: line {}: {}{:.3} is outside the build volume\n",
            o.line, o.axis, o.value_mm
        ));
    }
    if motion.outside_count > 0 {
        err.push_str(&format!(
            "{} line(s) leave the build volume of {}\n",
            motion.outside_count, profile.id
        ));
    }
    if motion.unfollowed > 0 {
        out.push_str(&format!(
            "{gpath}: {} move(s) could not be followed and are not checked\n",
            motion.unfollowed
        ));
    }
    let motion_figures = match motion_limits(&profile.id) {
        Ok(m) => m,
        Err(e) => return Outcome::fail(format!("{out}{gpath}: {e}")),
    };
    match motion_figures {
        MotionLimits {
            max_speed_mm_s: Some(max),
            ..
        } => {
            let slow = check_speeds(&text, max);
            for v in &slow {
                out.push_str(&format!(
                    "{gpath}: line {}: {} ({})\n",
                    v.line, v.error, v.command
                ));
            }
            if !slow.is_empty() {
                err.push_str(&format!(
                    "{} line(s) go faster than the {max} mm/s the maker states for {}\n",
                    slow.len(),
                    profile.id
                ));
            }
        }
        _ => out.push_str(&format!(
            "{gpath}: the maker states no top speed for {}, so no speed is checked\n",
            profile.id
        )),
    }
    match motion_figures.max_acceleration_mm_s2 {
        Some(max) => {
            let quick = check_accelerations(&text, max);
            for v in &quick {
                out.push_str(&format!(
                    "{gpath}: line {}: {} ({})\n",
                    v.line, v.error, v.command
                ));
            }
            if !quick.is_empty() {
                err.push_str(&format!(
                    "{} line(s) ask for more than the {max} mm/s2 the maker states for {}\n",
                    quick.len(),
                    profile.id
                ));
            }
        }
        None => out.push_str(&format!(
            "{gpath}: the maker states no acceleration for {}, so no acceleration is checked\n",
            profile.id
        )),
    }
    let filament = check_extrusion_for(&text, &ExtrusionLimits::default(), profile.dialect);
    for v in &filament {
        out.push_str(&format!(
            "{gpath}: line {}: {} ({})\n",
            v.line, v.error, v.command
        ));
    }
    if !filament.is_empty() {
        err.push_str(&format!(
            "{} line(s) push or pull an absurd length of filament\n",
            filament.len()
        ));
    }
    for p in pauses(&text) {
        out.push_str(&format!(
            "{gpath}: line {}: the print stops and waits for a person ({})\n",
            p.line, p.command
        ));
    }
    let risks = risky_commands(&text);
    for r in &risks {
        out.push_str(&format!(
            "{gpath}: line {}: {} ({})\n",
            r.line,
            r.kind.name(),
            r.command
        ));
    }
    if !risks.is_empty() {
        err.push_str(&format!(
            "{} line(s) act on the machine itself\n",
            risks.len()
        ));
    }
    Outcome {
        code: i32::from(!err.is_empty()),
        out,
        err,
    }
}

fn convert(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(args, &["printer", "config", "lang", "plate"], &["force"]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [input, output] = p.positional.as_slice() else {
        return Outcome::usage("convert takes an input and an output file");
    };
    let Some(format) = Format::from_path(output) else {
        return Outcome::usage("the output must end in .stl, .obj or .3mf");
    };
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    if let Some(id) = p.flags.get("printer") {
        if !state.select_printer(id) {
            return Outcome::fail(state.status.text(state.lang));
        }
    }
    let same = match (std::fs::canonicalize(input), std::fs::canonicalize(output)) {
        (Ok(a), Ok(b)) => a == b,
        _ => input == output,
    };
    if same {
        return Outcome::fail("the output is the input file".to_string());
    }
    if !p.flags.contains_key("force") && std::path::Path::new(output).exists() {
        return Outcome::fail(format!(
            "{output}: the file exists (use --force to replace it)"
        ));
    }
    let plate = match count_flag(&p, "plate") {
        Ok(n) => n,
        Err(e) => return Outcome::usage(&e),
    };
    if let Some(plate) = plate {
        if Format::from_path(input) != Some(Format::ThreeMf) {
            return Outcome::usage("--plate takes a 3MF project as input");
        }
        return convert_plate(input, output, format, plate, &state);
    }
    if !state.load_model_file(input) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(mesh) = state.model.as_ref() else {
        return Outcome::fail("no model".to_string());
    };
    let bytes = if format == Format::ThreeMf && p.flags.contains_key("printer") {
        match state.project().map(|pr| pr.to_3mf()) {
            Some(Ok(b)) => b,
            Some(Err(e)) => return Outcome::fail(e.to_string()),
            None => return Outcome::fail("no model".to_string()),
        }
    } else {
        match write_mesh(mesh, format, &state.model_name) {
            Ok(b) => b,
            Err(e) => return Outcome::fail(e.to_string()),
        }
    };
    let tmp = format!("{output}.tmp-{}", std::process::id());
    if let Err(e) = std::fs::write(&tmp, &bytes) {
        return Outcome::fail(format!("{tmp}: {e}"));
    }
    if let Err(e) = std::fs::rename(&tmp, output) {
        let _ = std::fs::remove_file(&tmp);
        return Outcome::fail(format!("{output}: {e}"));
    }
    Outcome::ok(format!(
        "{} ({} triangles, {} bytes)\n",
        output,
        mesh.triangles.len(),
        bytes.len()
    ))
}

/// `bambu-state FILE|--simulate`: the state of a Bambu Lab printer, as the panels of the window show it, from a capture of its messages or from a printer made up in memory. It reads
/// only: nothing is read from a printer and nothing is sent to one.
fn bambu_state(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &["seed", "steps", "upto", "config", "lang"],
        &["simulate"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let simulate = p.flags.contains_key("simulate");
    if simulate && !p.positional.is_empty() {
        return Outcome::usage("--simulate takes no file");
    }
    if !simulate && p.positional.len() != 1 {
        return Outcome::usage("bambu-state takes one capture file, or --simulate");
    }
    if !simulate && (p.flags.contains_key("seed") || p.flags.contains_key("steps")) {
        return Outcome::usage("--seed and --steps belong to --simulate");
    }
    let number = |name: &str, lowest: u64, highest: u64| -> Result<Option<u64>, String> {
        match p.flags.get(name) {
            None => Ok(None),
            Some(v) => match v.parse::<u64>() {
                Ok(n) if (lowest..=highest).contains(&n) => Ok(Some(n)),
                _ => Err(format!(
                    "--{name} takes a whole number from {lowest} to {highest}"
                )),
            },
        }
    };
    let (seed, steps, upto) = match (
        number("seed", 0, u64::MAX),
        number("steps", 1, 1000),
        number("upto", 0, 1_000_000),
    ) {
        (Ok(a), Ok(b), Ok(c)) => (a.unwrap_or(1), b.unwrap_or(20), c),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return Outcome::usage(&e),
    };
    let config = match load_config(&p) {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e),
    };
    let lang = p
        .flags
        .get("lang")
        .and_then(|l| Lang::from_code(l))
        .or(config.lang)
        .unwrap_or_else(|| Lang::detect(None, env_lang));
    let upto = upto.map(|n| n as usize);
    let (state, done, source, name) = if simulate {
        let mut t = FakeTransport::print_job(seed, steps as usize);
        let (s, d) = bambu_view::read_transport(&mut t, upto);
        (s, d, Evidence::Simulator, "the simulator".to_string())
    } else {
        let file = &p.positional[0];
        let bytes = match read_limited(file, bambu_view::MAX_CAPTURE_FILE) {
            Ok(b) => b,
            Err(e) => return Outcome::fail(e),
        };
        let mut t = match bambu_view::capture_from_bytes(&bytes) {
            Ok(t) => t,
            Err(e) => return Outcome::fail(format!("{file}: {e}")),
        };
        let (s, d) = bambu_view::read_transport(&mut t, upto);
        (s, d, Evidence::Capture, file.clone())
    };
    if state.reports == 0 {
        let mut why = format!(
            "{name}: no report with a state was found in {} messages",
            done.messages
        );
        for (at, e) in done.failures.iter().take(3) {
            why.push_str(&format!("\nmessage {}: {e}", at + 1));
        }
        return Outcome::fail(why);
    }
    let summary = bambu_view::summary_text(&done, lang);
    let mut out = bambu_view::render(&state, Some(source), lang, Some(&summary));
    for (at, e) in &done.failures {
        out.push_str(&format!("warning: message {}: {e}\n", at + 1));
    }
    if done.failure_count > done.failures.len() {
        out.push_str(&format!(
            "warning: {} more messages could not be read\n",
            done.failure_count - done.failures.len()
        ));
    }
    if done.rejected_fields > 0 {
        out.push_str(&format!(
            "warning: {} fields were out of range or of the wrong kind and were not used\n",
            done.rejected_fields
        ));
    }
    Outcome::ok(out)
}

fn read_limited(path: &str, max: u64) -> Result<Vec<u8>, String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{path}: {e}"))?
        .len();
    if size > max {
        return Err(format!(
            "{path}: the file is {size} bytes, more than the limit"
        ));
    }
    std::fs::read(path).map_err(|e| format!("{path}: {e}"))
}

/// The settings of a job and what was told while they were put together.
struct Job {
    config: SliceConfig,
    notes: String,
    density: f64,
    /// The family of the plastic in capitals, empty without a filament.
    material: String,
}

/// The `key=value` pairs of `--set`.
fn set_pairs(spec: &str) -> Result<Vec<(&str, &str)>, String> {
    let mut out = Vec::new();
    for part in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((k, v)) = part.split_once('=') else {
            return Err(format!(
                "--set takes key=value pairs separated by semicolons, not {part:?}"
            ));
        };
        out.push((k.trim(), v.trim()));
    }
    Ok(out)
}

/// How the part is put on the bed before it is sliced.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bed {
    turn_deg: f64,
    scale_percent: f64,
    copies: usize,
    /// Room added between the copies, in millimetres.
    gap_mm: f64,
}

impl Bed {
    const AS_IT_IS: Bed = Bed {
        turn_deg: 0.0,
        scale_percent: 100.0,
        copies: 1,
        gap_mm: 0.0,
    };

    fn of(p: &Parsed) -> Result<Bed, String> {
        let number = |name: &str, lo: f64, hi: f64, or: f64| match p.flags.get(name) {
            None => Ok(or),
            Some(v) => v
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && (lo..=hi).contains(n))
                .ok_or_else(|| format!("--{name} is a number from {lo} to {hi}, not {v:?}")),
        };
        let copies = match p.flags.get("copies") {
            None => 1,
            Some(v) => v
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=MAX_OBJECTS).contains(n))
                .ok_or_else(|| {
                    format!("--copies is a number from 1 to {MAX_OBJECTS}, not {v:?}")
                })?,
        };
        Ok(Bed {
            turn_deg: number("turn", -360.0, 360.0, 0.0)?,
            scale_percent: number("scale", SCALE_MIN * 100.0, SCALE_MAX * 100.0, 100.0)?,
            copies,
            gap_mm: number("gap", 0.0, 1000.0, 0.0)?,
        })
    }

    /// The mesh to slice and, when the copies were laid out here, the placement that keeps their places. Copies that do not all fit are refused: none is left out.
    fn lay(
        self,
        mesh: &Mesh,
        volume_mm: [f64; 3],
        config: &SliceConfig,
        lang: Lang,
    ) -> Result<(Mesh, Option<Placement>), String> {
        if self == Bed::AS_IT_IS {
            return Ok((mesh.clone(), None));
        }
        let plate = self.plate(mesh, volume_mm, config, lang)?;
        Ok((
            plate.merged()?,
            (self.copies > 1).then_some(Placement::Origin),
        ))
    }

    /// The bed with the part turned, sized and copied as asked, the copies laid in rows. Copies that do not all fit are refused: none is left out.
    fn plate(
        self,
        mesh: &Mesh,
        volume_mm: [f64; 3],
        config: &SliceConfig,
        lang: Lang,
    ) -> Result<Plate, String> {
        let bed = [volume_mm[0], volume_mm[1]];
        let mut plate = Plate::new();
        let id = plate
            .add("part", mesh.clone(), bed)
            .ok_or_else(|| "the bed takes no part".to_string())?;
        if let Some(o) = plate.get_mut(id) {
            if !o.set_scale_percent(self.scale_percent) || !o.set_rotation(2, self.turn_deg) {
                return Err("the turn or the scale cannot be used".to_string());
            }
        }
        if self.copies == 1 {
            return Ok(plate);
        }
        plate.duplicate(id, self.copies - 1);
        // what the settings lay round a part, and the clearance of the bed
        let round = machine_check::fit([0.0; 3], volume_mm, config, None).needs_mm[0] / 2.0;
        let gap = 2.0 * (round - config.bed_margin_mm).max(0.0) + COPY_GAP_MM + self.gap_mm;
        let arranged = plate.arrange(bed, gap, round);
        if !arranged.left_out.is_empty() {
            return Err(fill(
                Msg::CopiesNoRoom.tr(lang),
                &[
                    &arranged.left_out.len().to_string(),
                    &self.copies.to_string(),
                ],
            ));
        }
        Ok(plate)
    }
}

/// The text of a plain G-code program, and whether it began with a UTF-8 byte order mark (which is left out). A program that is empty, holds a NUL byte (UTF-16 does) or is not UTF-8
/// (Latin-1 with an accent is not) is refused with the reason, and is never decoded halfway: a limit read from garbled text would be a limit that was not checked.
fn program_text(bytes: &[u8]) -> Result<(&str, bool), &'static str> {
    if bytes.is_empty() {
        return Err("the file is empty");
    }
    if bytes.contains(&0) {
        return Err("it is not a text file (it holds NUL bytes)");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "it is not UTF-8 text")?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => (rest, true),
        None => (text, false),
    })
}

fn read_text(path: &str) -> Result<String, String> {
    read_limited(path, p3dp_core::kv::MAX_BYTES as u64)
        .and_then(|b| String::from_utf8(b).map_err(|_| format!("{path}: not UTF-8")))
}

/// The printers of the catalog that take 2.85 mm filament and that the catalog of machines of the suite does not list.
const WIDE_FILAMENT: [&str; 2] = ["ultimaker-2-plus", "lulzbot-taz-6"];

/// The filament diameter a printer takes, when it is known.
fn filament_mm_of(id: &str) -> Option<f64> {
    suite_machines()
        .ok()
        .and_then(|s| s.find(id).and_then(|m| m.filament_diameter_mm))
        .or_else(|| WIDE_FILAMENT.contains(&id).then_some(2.85))
}

/// The settings of a job: the ones of the program, over them the process asked for, over that the settings file, then `--set`, and over that the filament.
fn job_config(p: &Parsed, profile: &PrinterProfile, lang: Lang) -> Result<Job, Outcome> {
    job_config_over(p, profile, lang, None, None)
}

/// The same for the work of a project: its settings stand where the ones of the program would (the rest goes over them) and, with no `--filament`, its filament is applied.
fn job_config_over(
    p: &Parsed,
    profile: &PrinterProfile,
    lang: Lang,
    base: Option<&SliceConfig>,
    of_project: Option<&FilamentProfile>,
) -> Result<Job, Outcome> {
    let mut config = base.cloned().unwrap_or_default();
    // the plastic pushed depends on the diameter of the filament: with no settings of a project, the one of the printer
    let feeder_mm = filament_mm_of(&profile.id);
    if let (None, Some(d)) = (base, feeder_mm) {
        config.filament_diameter_mm = d;
    }
    let mut nozzle = nozzle_of(p, profile).map_err(|e| Outcome::usage(&e))?;
    if let Some(base) = base.filter(|_| !p.flags.contains_key("nozzle")) {
        nozzle.diameter_mm = base.nozzle_diameter_mm;
    }
    // the nozzle of the command is the one the slice is made for, with or without a process or a filament
    let asked_nozzle = p.flags.contains_key("nozzle");
    if asked_nozzle {
        config.nozzle_diameter_mm = nozzle.diameter_mm;
    }
    if let Some(name) = p.flags.get("process") {
        let Some(level) = Level::from_name(name) else {
            return Err(Outcome::usage(
                "--process is draft, standard, fine or strong",
            ));
        };
        let process = Processes::embedded()
            .and_then(|r| r.for_nozzle(level, nozzle.diameter_mm))
            .map_err(|e| Outcome::fail(e.to_string()))?;
        let filament_mm = suite_machines()
            .map_err(|e| Outcome::fail(e.to_string()))?
            .find(&profile.id)
            .and_then(|m| m.filament_diameter_mm);
        for (key, value) in machine_view::settings_of(&process, filament_mm) {
            config
                .set(key, &value)
                .map_err(|e| Outcome::fail(e.to_string()))?;
        }
    }
    if let Some(path) = p.flags.get("settings") {
        let text = read_text(path).map_err(Outcome::fail)?;
        let entries =
            p3dp_core::kv::parse(&text).map_err(|e| Outcome::fail(format!("{path}: {e}")))?;
        for e in entries {
            config
                .set(&e.key, &e.value)
                .map_err(|err| Outcome::fail(format!("{path}: line {}: {err}", e.line)))?;
        }
    }
    if let Some(spec) = p.flags.get("set") {
        for (key, value) in set_pairs(spec).map_err(|e| Outcome::usage(&e))? {
            config
                .set(key, value)
                .map_err(|e| Outcome::fail(format!("--set: {e}")))?;
        }
    }
    if asked_nozzle && (config.nozzle_diameter_mm - nozzle.diameter_mm).abs() > 1e-9 {
        return Err(Outcome::fail(format!(
            "--nozzle {} does not go with nozzle_diameter_mm {} of the settings",
            nozzle.diameter_mm, config.nozzle_diameter_mm
        )));
    }
    config.check().map_err(|e| Outcome::fail(e.to_string()))?;
    let mut notes = String::new();
    let mut density = report::DEFAULT_DENSITY_G_CM3;
    let mut material = String::new();
    let named = match p.flags.get("filament") {
        None => of_project.cloned(),
        Some(fid) => {
            let filaments = FilamentCatalog::builtin().map_err(|e| Outcome::fail(e.to_string()))?;
            let Some(f) = filaments.find(fid) else {
                return Err(Outcome::fail(format!(
                    "{fid}: no such filament (see `phoenix-3dp filaments`)"
                )));
            };
            Some(f.clone())
        }
    };
    if let Some(f) = &named {
        density = f.density_g_cm3;
        material = f.material.as_str().to_uppercase();
        let told = held::filament_notes(&mut config, f, profile, nozzle).map_err(Outcome::fail)?;
        for n in told {
            notes.push_str(&n.text(lang));
            notes.push('\n');
        }
    }
    Ok(Job {
        config,
        notes,
        density,
        material,
    })
}

fn held_text(held: Held, lang: Lang) -> String {
    match held {
        Held::Acceleration(a) => fill(Msg::FitAccel.tr(lang), &[&a.to_string()]),
        Held::Flow(q) => fill(Msg::FitFlow.tr(lang), &[&q.to_string()]),
    }
}

/// Tells, without slicing, whether a model with its settings fits a printer and keeps to what its maker states. The exit code is 1 when it does not.
fn fit_job(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &[
            "printer",
            "settings",
            "config",
            "lang",
            "filament",
            "nozzle",
            "process",
            "set",
            "turn",
            "scale",
            "copies",
            "gap",
            "start-gcode",
            "end-gcode",
        ],
        &["hardened"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [model] = p.positional.as_slice() else {
        return Outcome::usage("fit takes one model file");
    };
    let Some(id) = p.flags.get("printer") else {
        return Outcome::usage("fit needs --printer ID (see `phoenix-3dp printers`)");
    };
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    if !state.select_printer(id) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(profile) = state.printer().cloned() else {
        return Outcome::fail(format!("{id}: no such printer in the catalog"));
    };
    let machine = match Machine::from_profile(&profile) {
        Ok(m) => m,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let job = match job_config(&p, &profile, state.lang) {
        Ok(j) => j,
        Err(e) => return e,
    };
    let bed = match Bed::of(&p) {
        Ok(b) => b,
        Err(e) => return Outcome::usage(&e),
    };
    if !state.load_model_file(model) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(mesh) = state.model.as_ref() else {
        return Outcome::fail("no model".to_string());
    };
    let laid = match bed.lay(mesh, profile.volume_mm, &job.config, state.lang) {
        Ok((m, _)) => m,
        Err(e) => return Outcome::fail(e),
    };
    let Some(size) = laid.size_mm() else {
        return Outcome::fail("no model".to_string());
    };
    let suite = match suite_machines() {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let record = suite.find(&profile.id);
    let limits = record.map(MotionLimits::of).unwrap_or_default();
    let lang = state.lang;
    let mut config = job.config;
    let n = |v: f64| format!("{}", (v * 10.0).round() / 10.0);
    let found = machine_check::fit(size, profile.volume_mm, &config, limits.default_height_mm);
    let v = profile.volume_mm;
    let mut lines = vec![
        format!("{model} - {}", profile.title()),
        fill(
            Msg::FitSize.tr(lang),
            &[
                &n(found.needs_mm[0]),
                &n(found.needs_mm[1]),
                &n(found.needs_mm[2]),
                &n(v[0]),
                &n(v[1]),
                &n(v[2]),
            ],
        ),
    ];
    let mut good = found.fits();
    if good {
        lines.push(Msg::FitYes.tr(lang).to_string());
    }
    for (axis, over) in ["x", "y", "z"].iter().zip(found.over_mm) {
        if over > 0.0 {
            lines.push(fill(Msg::FitNo.tr(lang), &[&n(over), axis]));
        }
    }
    if found.fits_turned {
        lines.push(Msg::FitTurned.tr(lang).to_string());
    }
    if let Some(h) = found.above_default_height_mm {
        lines.push(fill(
            Msg::FitDefaultHeight.tr(lang),
            &[&n(found.needs_mm[2]), &n(h)],
        ));
    }
    for t in machine_check::too_fast(&config, &limits) {
        good = false;
        lines.push(fill(
            Msg::FitSpeed.tr(lang),
            &[t.key, &n(t.set_mm_s), &n(t.max_mm_s)],
        ));
    }
    for h in machine_check::hold(&mut config, &limits) {
        lines.push(held_text(h, lang));
    }
    if !profile
        .nozzles_mm
        .iter()
        .any(|x| (x - config.nozzle_diameter_mm).abs() < 1e-9)
    {
        good = false;
        lines.push(fill(
            Msg::FitNozzle.tr(lang),
            &[&config.nozzle_diameter_mm.to_string()],
        ));
    }
    if let Some(d) = record.and_then(|r| r.filament_diameter_mm) {
        if (d - config.filament_diameter_mm).abs() > 1e-9 {
            good = false;
            lines.push(fill(
                Msg::FitFilamentDiameter.tr(lang),
                &[&d.to_string(), &config.filament_diameter_mm.to_string()],
            ));
        }
    }
    // the blocks of the person are checked as they would be in the slice
    let block_job = BlockJob {
        nozzle_c: config.nozzle_c,
        bed_c: config.bed_c,
        chamber_c: config.chamber_c,
        top_z_mm: found.needs_mm[2].min(v[2]),
    };
    for (flag, place) in [("start-gcode", Place::Start), ("end-gcode", Place::End)] {
        let Some(path) = p.flags.get(flag) else {
            continue;
        };
        let text = match read_text(path) {
            Ok(t) => t,
            Err(e) => return Outcome::fail(e),
        };
        match check_block(
            &text,
            place,
            &block_job,
            machine.dialect,
            machine.limits,
            machine.volume_mm,
        ) {
            Ok(_) => lines.push(fill(Msg::BlockAllowed.tr(lang), &[path])),
            Err(e) => {
                good = false;
                lines.push(format!("{path}: {e}"));
            }
        }
    }
    if limits.max_speed_mm_s.is_none() && limits.max_flow_mm3_s.is_none() {
        lines.push(Msg::FitNoFigures.tr(lang).to_string());
    }
    if let Some(r) = record {
        let unchecked = r.unconfirmed();
        if !unchecked.is_empty() {
            lines.push(fill(Msg::FitUnchecked.tr(lang), &[&unchecked.join(", ")]));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out.push_str(&job.notes);
    out.push_str(&format!("{}\n", Msg::SimulatorOnly.tr(lang)));
    Outcome {
        code: i32::from(!good),
        out,
        err: String::new(),
    }
}

/// The parts of a project on the bed as it keeps them, joined into the mesh to slice; parts that were never placed are laid in rows, as in the window.
fn mesh_of_parts(
    parts: &[eh3dfile::Part],
    volume_mm: [f64; 3],
    config: &AppConfig,
) -> Result<Mesh, String> {
    let bed = [volume_mm[0], volume_mm[1]];
    let mut plate = Plate::new();
    for part in parts {
        let id = plate
            .add(&part.name, part.mesh.clone(), bed)
            .ok_or_else(|| "the bed takes no more parts".to_string())?;
        if let Some(placed) = plate.get_mut(id) {
            if let Some(pos) = part.pos {
                placed.pos = pos;
            }
            placed.rot_deg = part.rot_deg;
            placed.scale = part.scale;
        }
    }
    // a part that was never placed would lie over another one
    if parts.len() > 1 && parts.iter().any(|p| p.pos.is_none()) {
        let arranged = plate.arrange(bed, config.arrange_gap_mm, 2.0);
        if !arranged.left_out.is_empty() {
            return Err("the parts of the project do not all fit on the bed".to_string());
        }
    }
    plate.merged()
}

fn slice(args: &[String], env_lang: Option<&str>, ask: Option<eh3dcli::Ask>) -> Outcome {
    let p = match parse(
        args,
        &[
            "printer",
            "settings",
            "out",
            "config",
            "lang",
            "filament",
            "nozzle",
            "process",
            "start-gcode",
            "end-gcode",
            "set",
            "turn",
            "scale",
            "copies",
            "gap",
            "save-settings",
            "tools",
            "changes",
            "multi-settings",
            "multi-set",
            "head-offsets",
            "paint",
            "filament-choice",
        ],
        &["force", "hardened", "report", "no-ask", "no-project-extras"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [model] = p.positional.as_slice() else {
        return Outcome::usage("slice takes one model file");
    };
    let is_project = std::path::Path::new(model)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(eh3dfile::EXTENSION));
    let choice = match p
        .flags
        .get("filament-choice")
        .map(|w| eh3dcli::filament_side(w))
    {
        None => None,
        Some(Ok(side)) => Some(side),
        Some(Err(e)) => return Outcome::usage(&e),
    };
    if !is_project && (choice.is_some() || p.flags.contains_key("no-ask")) {
        return Outcome::usage("--filament-choice and --no-ask belong to a project (.eh3d)");
    }
    let own_only = p.flags.contains_key("no-project-extras");
    if !is_project && own_only {
        return Outcome::usage("--no-project-extras belongs to a project (.eh3d)");
    }
    if choice.is_some() && p.flags.contains_key("filament") {
        return Outcome::usage("give --filament or --filament-choice, not both");
    }
    if is_project
        && ["turn", "scale", "copies", "gap"]
            .iter()
            .any(|f| p.flags.contains_key(*f))
    {
        return Outcome::usage(
            "the parts of a project keep their places: --turn, --scale, --copies and --gap are for a model file",
        );
    }
    let mut multi = match multi_spec(&p) {
        Ok(m) => m,
        Err(o) => return o,
    };
    if !is_project && !p.flags.contains_key("printer") {
        return Outcome::usage("slice needs --printer ID (see `phoenix-3dp printers`)");
    }
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let project = if is_project {
        match eh3dfile::held(std::path::Path::new(model), &state.config.limits) {
            Ok(held) if held.parts.is_empty() => {
                return Outcome::fail(format!("{model}: the project has no parts to slice"))
            }
            Ok(held) => Some(held),
            Err(e) => return Outcome::fail(e),
        }
    } else {
        None
    };
    let Some(id) = p
        .flags
        .get("printer")
        .cloned()
        .or_else(|| project.as_ref().and_then(|h| h.printer.clone()))
    else {
        return Outcome::usage("the project names no printer: give --printer ID");
    };
    if !state.select_printer(&id) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(mut profile) = state.printer().cloned() else {
        return Outcome::fail(format!("{id}: no such printer in the catalog"));
    };
    // what is told about a project before the lines of the slice
    let mut told = eh3dcli::Done::default();
    if let Some(held) = &project {
        for warning in held.warnings.iter().chain(&held.notes) {
            told.err.push_str(&format!("note: {warning}\n"));
        }
        profile = eh3dcli::with_profile(&mut told, profile, held.profile.as_ref());
    }
    let machine = match Machine::from_profile(&profile) {
        Ok(m) => m,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    // the settings of the project, with the most layers, points and lines of the person
    let base = project
        .as_ref()
        .and_then(|h| h.settings.clone())
        .map(|mut s| {
            let own = SliceConfig::default();
            s.max_layers = own.max_layers;
            s.max_points_per_layer = own.max_points_per_layer;
            s.max_gcode_lines = own.max_gcode_lines;
            s.max_support_samples = own.max_support_samples;
            s
        });
    // the process profile of the project goes over its settings, and what it changes is told; your flags go over both
    let process = project
        .as_ref()
        .and_then(|h| h.process_profile_text.as_deref())
        .filter(|_| !own_only);
    let base = match process {
        None => base,
        Some(text) => {
            let under = match base.clone() {
                Some(under) => under,
                None => {
                    let mut under = SliceConfig::default();
                    match nozzle_of(&p, &profile) {
                        Ok(n) => under.nozzle_diameter_mm = n.diameter_mm,
                        Err(e) => return Outcome::usage(&e),
                    }
                    under
                }
            };
            match project_use::apply_process(&under, text) {
                Ok((_, changes)) if changes.is_empty() => base,
                Ok((next, changes)) => {
                    told.err
                        .push_str("note: the process profile of the project is used:\n");
                    for c in changes {
                        told.err
                            .push_str(&format!("  {}: {} -> {}\n", c.key, c.yours, c.project));
                    }
                    Some(next)
                }
                Err(e) => return Outcome::fail(e),
            }
        }
    };
    let (filament, chosen) = match &project {
        Some(held) if !p.flags.contains_key("filament") => {
            let ask = ask.filter(|_| !p.flags.contains_key("no-ask"));
            match eh3dcli::slice_filament(&mut told, held, choice, ask) {
                Ok(found) => found,
                Err(e) => return Outcome::fail(e),
            }
        }
        _ => (None, None),
    };
    let job = match job_config_over(&p, &profile, state.lang, base.as_ref(), filament.as_ref()) {
        Ok(j) => j,
        Err(e) => return e,
    };
    let Job {
        mut config,
        mut notes,
        density,
        material,
    } = job;
    // what the printer does not take is told here; `fit` judges it
    if !profile
        .nozzles_mm
        .iter()
        .any(|x| (x - config.nozzle_diameter_mm).abs() < 1e-9)
    {
        let n = config.nozzle_diameter_mm.to_string();
        notes.push_str(&fill(Msg::FitNozzle.tr(state.lang), &[&n]));
        notes.push('\n');
    }
    let feeder = filament_mm_of(&profile.id);
    if let Some(d) = feeder.filter(|d| (d - config.filament_diameter_mm).abs() > 1e-9) {
        let used = config.filament_diameter_mm.to_string();
        let told = fill(
            Msg::FitFilamentDiameter.tr(state.lang),
            &[&d.to_string(), &used],
        );
        notes.push_str(&told);
        notes.push('\n');
    }
    let bed = match Bed::of(&p) {
        Ok(b) => b,
        Err(e) => return Outcome::usage(&e),
    };
    let limits = match motion_limits(&profile.id) {
        Ok(l) => l,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    match machine_check::apply(&mut config, &limits) {
        Ok(held) => {
            for h in held {
                notes.push_str(&format!("{}\n", held_text(h, state.lang)));
            }
        }
        Err(e) => return Outcome::fail(e.to_string()),
    }
    // nothing but the firmware would stop a cold extrusion
    if config.nozzle_c < COLD_NOZZLE_C {
        let set = config.nozzle_c.to_string();
        notes.push_str(&fill(Msg::ColdNozzle.tr(state.lang), &[&set]));
        notes.push('\n');
    }
    let mut user = UserGcode::default();
    for (flag, slot) in [
        ("start-gcode", &mut user.start),
        ("end-gcode", &mut user.end),
    ] {
        if let Some(path) = p.flags.get(flag) {
            match read_text(path) {
                Ok(text) => *slot = Some(text),
                Err(e) => return Outcome::fail(e),
            }
        }
    }
    // the start and end G-code of the project are used where you name no file of your own, and the differences are told
    if let Some(held) = project.as_ref().filter(|_| !own_only) {
        for (what, theirs, slot) in [
            ("start", &held.blocks.start, &mut user.start),
            ("end", &held.blocks.end, &mut user.end),
        ] {
            let Some(block) = project_use::Block::of(slot.as_deref(), theirs.as_deref()) else {
                continue;
            };
            if slot.is_some() {
                told.err.push_str(&format!(
                    "note: your --{what}-gcode is used in place of the {what} G-code of the project:\n"
                ));
            } else {
                told.err.push_str(&format!(
                    "note: the {what} G-code of the project is used (--no-project-extras leaves it out):\n"
                ));
                *slot = theirs.clone();
            }
            told.err.push_str(&block.text());
            told.err.push('\n');
            for r in &block.risks {
                told.err.push_str(&format!(
                    "warning: line {} of the {what} G-code of the project, {}: {}\n",
                    r.line,
                    r.command,
                    r.kind.name()
                ));
            }
        }
    }
    // nothing is written over a file the job reads, and an existing file only with --force
    let inputs: Vec<&str> = [
        Some(model.as_str()),
        p.flags.get("settings").map(String::as_str),
        p.flags.get("config").map(String::as_str),
        p.flags.get("start-gcode").map(String::as_str),
        p.flags.get("end-gcode").map(String::as_str),
        p.flags.get("paint").map(String::as_str),
        p.flags.get("multi-settings").map(String::as_str),
    ]
    .into_iter()
    .flatten()
    .collect();
    for flag in ["out", "save-settings"] {
        let Some(target) = p.flags.get(flag) else {
            continue;
        };
        if inputs.iter().any(|i| same_file(i, target)) {
            return Outcome::fail(format!("{target}: the output is a file the job reads"));
        }
        if !p.flags.contains_key("force") && std::path::Path::new(target).exists() {
            return Outcome::fail(format!(
                "{target}: the file exists (use --force to replace it)"
            ));
        }
    }
    if let (Some(a), Some(b)) = (p.flags.get("out"), p.flags.get("save-settings")) {
        if same_file(a, b) {
            return Outcome::fail("--out and --save-settings name the same file".to_string());
        }
    }
    if let Some(target) = p.flags.get("out") {
        match package::target_of(target) {
            Target::Other3mf => return Outcome::fail(Msg::OutOther3mf.tr(state.lang).to_string()),
            Target::Package if !package::takes_package(machine.dialect) => {
                return Outcome::fail(Msg::OutNotBambu.tr(state.lang).to_string())
            }
            _ => {}
        }
    }
    let laid = match &project {
        Some(held) => mesh_of_parts(&held.parts, machine.volume_mm, &state.config)
            .map(|mesh| (mesh, Some(Placement::Origin))),
        None => {
            if !state.load_model_file(model) {
                return Outcome::fail(state.status.text(state.lang));
            }
            let Some(mesh) = state.model.as_ref() else {
                return Outcome::fail("no model".to_string());
            };
            bed.lay(mesh, machine.volume_mm, &config, state.lang)
        }
    };
    let (mesh, placement) = match laid {
        Ok(l) => l,
        Err(e) => return Outcome::fail(e),
    };
    // the settings that are saved are the ones of a job of one part: the places of the copies are not a setting
    let used_settings = config.to_text();
    if let Some(placement) = placement {
        config.placement = placement;
    }
    let mut plan = match p3dp_slicer::plan(&mesh, &machine, &config) {
        Ok(p) => p,
        Err(e) => return Outcome::fail(format!("{model}: {e}")),
    };
    let mut several = None;
    if let Some(path) = p.flags.get("paint") {
        // the paint of the model: the layers get the tool that has most of their painted surface
        if !multi.is_on() {
            return Outcome::usage("--paint belongs to --tools");
        }
        if !multi.changes.trim().is_empty() {
            return Outcome::usage(
                "--paint gives the changes of tool: do not give --changes as well",
            );
        }
        if bed.copies > 1 {
            return Outcome::usage(
                "--paint is for one part: the paint is of the triangles of one model",
            );
        }
        let tools = multi
            .tools
            .split(',')
            .filter(|w| !w.trim().is_empty())
            .count();
        let found = read_text(path)
            .and_then(|t| {
                multi_job::parse_paint(&t, mesh.triangles.len(), tools)
                    .map_err(|e| format!("{path}: {e}"))
            })
            .and_then(|paint| multi_job::paint_changes(&plan, &mesh, &paint));
        match found {
            Ok((first, changes)) => {
                multi.first_tool = first;
                multi.changes = changes
                    .iter()
                    .map(|(l, t)| format!("{l}:{t}"))
                    .collect::<Vec<_>>()
                    .join(",");
            }
            Err(e) => return Outcome::fail(e),
        }
    }
    if multi.is_on() {
        let catalog = match FilamentCatalog::builtin() {
            Ok(c) => c,
            Err(e) => return Outcome::fail(e.to_string()),
        };
        match multi_job::apply_spec(
            &mut plan,
            &multi,
            &profile,
            &catalog,
            state.config.toolset_max_offset_mm,
        ) {
            Ok(o) => several = Some(o),
            Err(e) => return Outcome::fail(format!("{model}: {e}")),
        }
    }
    let gcode = match plan.gcode_with(p3dp_slicer::VERSION, &user) {
        Ok(g) => g,
        Err(e) => return Outcome::fail(format!("{model}: {e}")),
    };
    let secs = plan.estimated_seconds();
    let mut out = format!(
        "{model} for {}: {} layers, {:.1} mm high, {:.2} m of filament, about {}h{:02}m (an estimate with the acceleration of the settings, not the planner of the printer)\n",
        profile.title(),
        plan.layer_count(),
        plan.height_mm(),
        plan.filament_mm() / 1000.0,
        (secs / 3600.0) as u64,
        ((secs % 3600.0) / 60.0) as u64
    );
    out.push_str(&notes);
    for w in &plan.warnings {
        let (text, layer) = match w {
            p3dp_slicer::Warning::ThinRegion { layer } => (Msg::WarnThin, layer),
            p3dp_slicer::Warning::OverlappingBodies { layer } => (Msg::WarnBodies, layer),
        };
        out.push_str(&fill(text.tr(state.lang), &[&layer.to_string()]));
        out.push('\n');
    }
    if let Some(s) = &several {
        for line in multi_job::report_lines(&s.report, &s.tools, state.lang) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    if p.flags.contains_key("report") {
        match report::slice_lines(&plan, density, &state.config, state.lang) {
            Ok(lines) => {
                for l in lines {
                    out.push_str(&l);
                    out.push('\n');
                }
            }
            Err(e) => return Outcome::fail(e),
        }
    }
    out.push_str(&format!("{}\n", Msg::SimulatorOnly.tr(state.lang)));
    if let Some(target) = p.flags.get("out") {
        let title = std::path::Path::new(model)
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let tool_facts: Vec<package::ToolFact> = several
            .iter()
            .flat_map(|s| s.tools.iter().map(multi_job::ToolInfo::as_fact))
            .collect();
        let facts = Facts {
            title: &title,
            material: &material,
            density_g_cm3: density,
            tools: &tool_facts,
        };
        let written = package::file_for(target, &plan, &gcode, &facts, state.lang)
            .and_then(|(bytes, told)| package::write_whole(target, &bytes).map(|()| told));
        match written {
            Ok(told) => {
                out.push_str(&format!("{target} ({} lines)\n", gcode.lines().count()));
                if let Some(msg) = told {
                    out.push_str(msg.tr(state.lang));
                    out.push('\n');
                }
            }
            Err(e) => return Outcome::fail(e),
        }
    }
    if let Some(target) = p.flags.get("save-settings") {
        if let Err(e) = write_new(target, &used_settings, p.flags.contains_key("force")) {
            return Outcome::fail(e);
        }
        out.push_str(&format!("{target}\n"));
    }
    // only a slice that was made keeps the choice in the project
    if let Some(chosen) = &chosen {
        eh3dcli::keep_filament_choice(
            &mut told,
            std::path::Path::new(model),
            chosen,
            &state.config.limits,
        );
    }
    Outcome {
        code: 0,
        out: format!("{}{out}", told.out),
        err: told.err,
    }
}

/// The lines that tell a state: its name and a line for each heater and for the job.
pub(crate) fn state_lines(st: &p3dp_link::PrinterState, lang: Lang) -> String {
    let mut out = format!("{}\n", crate::i18n::state_text(st.state, lang));
    for b in crate::device::state_bars(st, lang) {
        out.push_str(&format!("  {}: {}\n", b.label, b.figures));
    }
    out
}

/// Reads a printer in memory with its driver, a few times, letting its time go on between the readings.
fn poll_states<D: p3dp_link::PrinterDriver>(
    driver: &mut D,
    core: &p3dp_link::sim::Shared,
    steps: usize,
) -> Result<Vec<p3dp_link::PrinterState>, String> {
    let mut out = Vec::new();
    for _ in 0..steps {
        out.push(driver.status().map_err(|e| e.to_string())?);
        core.borrow_mut().advance(300.0);
    }
    Ok(out)
}

/// `link-state --family moonraker|octoprint|prusalink|duet --simulate [--live] [--steps N]`: the state of a printer in memory with the driver of its family, read by asking (the
/// four families) or, with `--live`, pushed over a WebSocket (Moonraker) or its SockJS socket (OctoPrint). It reads only a printer in memory: nothing is asked of a network or a printer.
fn link_state(args: &[String], env_lang: Option<&str>) -> Outcome {
    use p3dp_link::duet::DuetDriver;
    use p3dp_link::moonraker::MoonrakerDriver;
    use p3dp_link::octoprint::OctoPrintDriver;
    use p3dp_link::prusalink::PrusaLinkDriver;
    use p3dp_link::sim::{SimCore, SimMoonraker, SimOctoPrint};
    use p3dp_link::sim_other::{SimDuet, SimPrusaLink};
    let p = match parse(
        args,
        &["family", "steps", "config", "lang"],
        &["simulate", "live"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    if !p.positional.is_empty() {
        return Outcome::usage("link-state takes no file");
    }
    if !p.flags.contains_key("simulate") {
        return Outcome::usage(
            "link-state reads only a printer in memory for now: give --simulate",
        );
    }
    let Some(family) = p.flags.get("family").map(String::as_str) else {
        return Outcome::usage("link-state needs --family moonraker, octoprint, prusalink or duet");
    };
    if !["moonraker", "octoprint", "prusalink", "duet"].contains(&family) {
        return Outcome::usage("--family is moonraker, octoprint, prusalink or duet");
    }
    let live = p.flags.contains_key("live");
    if live && !["moonraker", "octoprint"].contains(&family) {
        return Outcome::usage("--live is for moonraker and octoprint");
    }
    let steps = match p.flags.get("steps").map(|v| v.parse::<usize>()) {
        None => 3,
        Some(Ok(n)) if (1..=100).contains(&n) => n,
        Some(_) => return Outcome::usage("--steps takes a whole number from 1 to 100"),
    };
    let config = match load_config(&p) {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e),
    };
    let lang = p
        .flags
        .get("lang")
        .and_then(|l| Lang::from_code(l))
        .or(config.lang)
        .unwrap_or_else(|| Lang::detect(None, env_lang));
    let core = SimCore::shared();
    {
        let mut c = core.borrow_mut();
        c.total_s = 3600.0;
        c.store("part.gcode", b"G28\n".to_vec());
        if c.start("part.gcode").is_err() {
            return Outcome::fail("the printer in memory did not start".to_string());
        }
        c.nozzle_target = 210.0;
        c.bed_target = 60.0;
    }
    let limits = p3dp_core::TempLimits {
        nozzle_c: 300.0,
        bed_c: 120.0,
        chamber_c: None,
    };
    let secret = p3dp_core::Secret::default;
    let states = if live && family == "octoprint" {
        let server = p3dp_link::sim_ws::SimWsServer::new(
            core.clone(),
            p3dp_link::sim_ws::WsKind::OctoPrint,
            steps,
        );
        p3dp_link::ws::WebSocket::connect(server, "192.0.2.5", "/sockjs/websocket", &[])
            .and_then(|mut ws| {
                p3dp_link::sockjs::follow(&mut ws, Some(("phoenix", "session-in-memory")), steps)
            })
            .map_err(|e| e.to_string())
    } else if live {
        let server = p3dp_link::sim_ws::SimWsServer::new(
            core.clone(),
            p3dp_link::sim_ws::WsKind::Moonraker,
            steps,
        );
        p3dp_link::ws::WebSocket::connect(server, "192.0.2.5", "/websocket", &[])
            .and_then(|mut ws| p3dp_link::live::follow_moonraker(&mut ws, steps + 1))
            .map_err(|e| e.to_string())
    } else {
        match family {
            "moonraker" => poll_states(
                &mut MoonrakerDriver::new(SimMoonraker::new(core.clone()), secret(), limits, false),
                &core,
                steps,
            ),
            "octoprint" => poll_states(
                &mut OctoPrintDriver::new(SimOctoPrint::new(core.clone()), secret(), limits, false),
                &core,
                steps,
            ),
            "prusalink" => poll_states(
                &mut PrusaLinkDriver::new(SimPrusaLink::new(core.clone()), secret(), limits, false),
                &core,
                steps,
            ),
            _ => poll_states(
                &mut DuetDriver::new(SimDuet::new(core.clone()), secret(), limits, false),
                &core,
                steps,
            ),
        }
    };
    let states = match states {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let mut out = String::new();
    for (i, s) in states.iter().enumerate() {
        out.push_str(&format!("[{}] {}", i + 1, state_lines(s, lang)));
    }
    out.push_str(Msg::SimulatorOnly.tr(lang));
    out.push('\n');
    Outcome::ok(out)
}

/// `server-events --simulate [--events N]`: the stream of events of the server over a WebSocket, from a server in memory, put in the queue of the Device tab. A person asks for a
/// ticket and opens the stream with the settings of the server; this reads only the one in memory.
fn server_events(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(args, &["events", "config", "lang"], &["simulate"]) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    if !p.positional.is_empty() || !p.flags.contains_key("simulate") {
        return Outcome::usage(
            "server-events reads only a server in memory for now: give --simulate",
        );
    }
    let count = match p.flags.get("events").map(|v| v.parse::<usize>()) {
        None => 3,
        Some(Ok(n)) if (1..=1000).contains(&n) => n,
        Some(_) => return Outcome::usage("--events takes a whole number from 1 to 1000"),
    };
    let config = match load_config(&p) {
        Ok(c) => c,
        Err(e) => return Outcome::fail(e),
    };
    let lang = p
        .flags
        .get("lang")
        .and_then(|l| Lang::from_code(l))
        .or(config.lang)
        .unwrap_or_else(|| Lang::detect(None, env_lang));
    let server = p3dp_link::sim_ws::SimWsServer::new(
        p3dp_link::sim::SimCore::shared(),
        p3dp_link::sim_ws::WsKind::Eh3dServer,
        count,
    );
    let followed = p3dp_server_bridge::events_path("ticket-in-memory")
        .and_then(|path| {
            p3dp_link::ws::WebSocket::connect(server, "192.0.2.5", &path, &[])
                .map_err(|e| p3dp_server_bridge::BridgeError::BadReply(e.to_string()))
        })
        .and_then(|mut ws| p3dp_server_bridge::follow_events(&mut ws, count + 1));
    let events = match followed {
        Ok(e) => e,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let mut panel = crate::device::DevicePanel::new();
    let mut out = String::new();
    for e in events {
        panel.apply_event(e);
        for j in &panel.queue {
            let b = crate::device::job_bar(j);
            out.push_str(&format!(
                "{}: {} {}\n",
                b.label,
                b.figures,
                b.detail.unwrap_or_default()
            ));
        }
    }
    out.push_str(Msg::SimulatorOnly.tr(lang));
    out.push('\n');
    Outcome::ok(out)
}

/// `check-sequence MODEL --printer ID --copies N`: the copies are printed one after another, the lowest first, and the head and the gantry are put at every point of every layer
/// against the shape of the parts already finished (their heights, with brim and supports). The exit code is 1 when the head would hit one. Nothing is written.
fn check_sequence(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &[
            "printer",
            "settings",
            "config",
            "lang",
            "filament",
            "nozzle",
            "process",
            "set",
            "turn",
            "scale",
            "copies",
            "gap",
            "collision-settings",
            "collision-set",
        ],
        &["hardened", "find-gap"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [model] = p.positional.as_slice() else {
        return Outcome::usage("check-sequence takes one model file");
    };
    let Some(id) = p.flags.get("printer") else {
        return Outcome::usage("check-sequence needs --printer ID (see `phoenix-3dp printers`)");
    };
    let bed = match Bed::of(&p) {
        Ok(b) => b,
        Err(e) => return Outcome::usage(&e),
    };
    if bed.copies < 2 {
        return Outcome::usage(
            "check-sequence needs --copies 2 or more: one part has nothing to hit",
        );
    }
    let mut state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    // the figures of the head come from --collision-settings, else from the key `collision_settings` of the settings file (as the window does), else the careful defaults
    let collide_path =
        p.flags.get("collision-settings").cloned().or_else(|| {
            Some(state.config.collision_settings.clone()).filter(|c| !c.trim().is_empty())
        });
    let mut collide = match collide_path {
        Some(path) => match read_text(&path)
            .and_then(|t| CollisionConfig::from_text(&t).map_err(|e| format!("{path}: {e}")))
        {
            Ok(c) => c,
            Err(e) => return Outcome::fail(e),
        },
        None => CollisionConfig::default(),
    };
    if let Some(spec) = p.flags.get("collision-set") {
        let pairs = match set_pairs(spec) {
            Ok(v) => v,
            Err(e) => return Outcome::usage(&e.replace("--set", "--collision-set")),
        };
        for (k, v) in pairs {
            if let Err(e) = collide.set(k, v) {
                return Outcome::fail(format!("--collision-set: {e}"));
            }
        }
    }
    if !state.select_printer(id) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(profile) = state.printer().cloned() else {
        return Outcome::fail(format!("{id}: no such printer in the catalog"));
    };
    let machine = match Machine::from_profile(&profile) {
        Ok(m) => m,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    let config = match job_config(&p, &profile, state.lang) {
        Ok(j) => j.config,
        Err(e) => return e,
    };
    if !state.load_model_file(model) {
        return Outcome::fail(state.status.text(state.lang));
    }
    let Some(mesh) = state.model.as_ref() else {
        return Outcome::fail("no model".to_string());
    };
    let lang = state.lang;
    // the check of the copies laid with a given room between them
    let check = |bed: Bed| -> Result<(Vec<usize>, Vec<p3dp_slicer::collide::Collision>), String> {
        let plate = bed.plate(mesh, machine.volume_mm, &config, lang)?;
        // every part is sliced where it stands on the bed
        let mut placed = config.clone();
        placed.placement = Placement::Origin;
        let mut plans = Vec::new();
        for (i, o) in plate.objects.iter().enumerate() {
            let plan = o
                .world_mesh()
                .map_err(|e| e.to_string())
                .and_then(|m| p3dp_slicer::plan(&m, &machine, &placed).map_err(|e| e.to_string()))
                .map_err(|e| format!("{model}: part {}: {e}", i + 1))?;
            plans.push((i + 1, plan));
        }
        let parts: Vec<Part> = plans
            .iter()
            .map(|(id, plan)| Part { id: *id, plan })
            .collect();
        check_sequence_shapes(&parts, &collide).map_err(|e| format!("{model}: {e}"))
    };
    let (order, hits) = match check(bed) {
        Ok(r) => r,
        Err(e) => return Outcome::fail(e),
    };
    let gap = (!hits.is_empty() && p.flags.contains_key("find-gap")).then(|| {
        clearing_gap(bed.gap_mm, |extra| {
            check(Bed {
                gap_mm: extra,
                ..bed
            })
            .ok()
            .map(|(_, h)| h.is_empty())
        })
    });
    let found = SequenceOutcome { order, hits };
    let mut out = String::new();
    for line in found.lines(lang) {
        out.push_str(&line);
        out.push('\n');
    }
    let hits = found.hits;
    if let Some(gap) = gap {
        out.push_str(&crate::sequence_check::gap_line(lang, gap));
        out.push('\n');
    }
    out.push_str(Msg::SimulatorOnly.tr(lang));
    out.push('\n');
    Outcome {
        code: i32::from(!hits.is_empty()),
        out,
        err: String::new(),
    }
}

/// The least extra room between the copies, to the millimetre, at which nothing is hit; `None` when no room that still fits the bed clears it. `clears` says, for an extra
/// room, whether nothing is hit, and nothing when the copies no longer fit.
fn clearing_gap(start: f64, clears: impl Fn(f64) -> Option<bool>) -> Option<f64> {
    let (mut fails, mut step) = (start, 8.0);
    let mut works = loop {
        let next = fails + step;
        match clears(next) {
            Some(true) => break next,
            Some(false) => {
                fails = next;
                step *= 2.0;
            }
            // past what fits: look closer to the last one that did
            None => step /= 2.0,
        }
        if step < 1.0 || fails > 1000.0 {
            return None;
        }
    };
    while works - fails > 1.0 {
        let middle = ((works + fails) / 2.0).floor();
        if clears(middle) == Some(true) {
            works = middle;
        } else {
            fails = middle;
        }
    }
    Some(works.ceil())
}

/// What the flags of `slice` ask for several materials; nothing when no tools are named. Tools and `--filament` are two ways to say the material, and both at once is a mistake.
fn multi_spec(p: &Parsed) -> Result<multi_job::MultiSpec, Outcome> {
    let flag = |name: &str| p.flags.get(name).cloned().unwrap_or_default();
    let spec = multi_job::MultiSpec {
        tools: flag("tools"),
        changes: flag("changes"),
        settings_text: match p.flags.get("multi-settings") {
            Some(path) => read_text(path).map_err(Outcome::fail)?,
            None => String::new(),
        },
        settings_pairs: flag("multi-set"),
        offsets: flag("head-offsets"),
        paint: String::new(),
        first_tool: 0,
    };
    if !spec.is_on() {
        for (name, set) in [
            ("changes", !spec.changes.is_empty()),
            ("multi-settings", p.flags.contains_key("multi-settings")),
            ("multi-set", !spec.settings_pairs.is_empty()),
            ("head-offsets", !spec.offsets.is_empty()),
        ] {
            if set {
                return Err(Outcome::usage(&format!("--{name} belongs to --tools")));
            }
        }
    } else if p.flags.contains_key("filament") {
        return Err(Outcome::usage(
            "--tools names the filament of every tool: do not give --filament as well",
        ));
    }
    Ok(spec)
}

/// Whether two names are the same file (as far as the file system tells, or letter by letter for one that is not there yet).
fn same_file(a: &str, b: &str) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Checks the G-code a package carries and takes the G-code or the picture out when asked. The exit code is 1 when the checksum does not agree, and nothing is taken out then.
fn package_report(
    file: &str,
    bytes: &[u8],
    mut out: String,
    p: &Parsed,
    state: &AppState,
) -> Outcome {
    let lang = state.lang;
    let force = p.flags.contains_key("force");
    let found = match gcode3mf::read_gcode(bytes, &state.config.limits) {
        Ok(f) => f,
        Err(e) => return Outcome::fail(format!("{file}: {e}")),
    };
    if let Some(g) = &found {
        let msg = match g.checksum {
            Checksum::Agrees => Msg::PackageSumOk,
            Checksum::Differs => Msg::PackageSumBad,
            Checksum::Missing => Msg::PackageSumMissing,
        };
        out.push_str(&fill(msg.tr(lang), &[&g.name]));
        out.push('\n');
        if g.checksum == Checksum::Differs {
            return Outcome {
                code: 1,
                out,
                err: String::new(),
            };
        }
    }
    if let Some(target) = p.flags.get("extract-gcode") {
        let Some(g) = &found else {
            return Outcome::fail(format!("{file}: the package carries no plate of G-code"));
        };
        if let Err(e) = write_new(target, &g.text, force) {
            return Outcome::fail(e);
        }
        out.push_str(&format!("{target}\n"));
    }
    if let Some(target) = p.flags.get("thumbnail") {
        let picture = match gcode3mf::read_picture(bytes, &state.config.limits) {
            Ok(Some(d)) => d,
            Ok(None) => return Outcome::fail(format!("{file}: the package has no picture")),
            Err(e) => return Outcome::fail(format!("{file}: {e}")),
        };
        if let Err(e) = write_picture(target, PictureFormat::Png, &picture, force) {
            return Outcome::fail(e);
        }
        out.push_str(&format!("{target}\n"));
    }
    Outcome::ok(out)
}

/// What `project` was asked to do with a thumbnail.
struct Thumb {
    /// The file to write the largest thumbnail to.
    out: Option<String>,
    force: bool,
}

/// Writes a picture taken out of a file. The name must end in the extension of the picture (a QOI picture in a `.png` would not open), and an existing file is not replaced without `--force`.
fn write_picture(
    path: &str,
    format: PictureFormat,
    data: &[u8],
    force: bool,
) -> Result<(), String> {
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    if ext.as_deref().and_then(PictureFormat::from_name) != Some(format) {
        return Err(format!(
            "{path}: the picture is {}; name the file with .{}",
            format.extension().to_uppercase(),
            format.extension()
        ));
    }
    if !force && std::path::Path::new(path).exists() {
        return Err(format!(
            "{path}: the file exists (use --force to replace it)"
        ));
    }
    let tmp = format!("{path}.tmp-{}", std::process::id());
    std::fs::write(&tmp, data).map_err(|e| format!("{tmp}: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{path}: {e}")
    })
}

/// The figures and thumbnails in the comments of a plain G-code file. Read only: no line is run, and only the start and the end of the file are looked at.
fn gcode_report(
    file: &str,
    bytes: &[u8],
    config: &AppConfig,
    lang: Lang,
    thumb: &Thumb,
) -> Outcome {
    let (text, had_mark) = match program_text(bytes) {
        Ok(read) => read,
        Err(why) => return Outcome::fail(format!("{file}: {why}")),
    };
    let limits = config.scan_limits();
    let mut out = format!(
        "{file}: plain G-code, {} bytes, {} lines\n",
        bytes.len(),
        text.lines().count()
    );
    if had_mark {
        out.push_str("warning: the file starts with a UTF-8 byte order mark, which was left out\n");
    }
    let s = gcode_meta::summary(text, &limits);
    for (k, v) in s.lines() {
        out.push_str(&format!("{k} = {v}\n"));
    }
    let scan = gcode_meta::thumbnails(text, &limits);
    for (i, t) in scan.thumbnails.iter().enumerate() {
        out.push_str(&report::thumbnail_line(
            i + 1,
            t.width,
            t.height,
            t.format,
            t.data.len(),
            lang,
        ));
        out.push('\n');
    }
    for problem in &scan.problems {
        out.push_str(&format!("warning: {problem}\n"));
    }
    if let Some(path) = &thumb.out {
        let best = scan
            .thumbnails
            .iter()
            .enumerate()
            .fold(None::<(usize, u64)>, |best, (i, t)| {
                let area = u64::from(t.width) * u64::from(t.height);
                if best.is_none_or(|(_, a)| area > a) {
                    Some((i, area))
                } else {
                    best
                }
            });
        let Some((i, _)) = best else {
            return Outcome::fail(format!("{file}: no thumbnail that can be taken out"));
        };
        let t = &scan.thumbnails[i];
        if let Err(e) = write_picture(path, t.format, &t.data, thumb.force) {
            return Outcome::fail(e);
        }
        out.push_str(&format!(
            "{path}: the largest thumbnail ({} bytes) was written\n",
            t.data.len()
        ));
    }
    if s.is_empty() && scan.thumbnails.is_empty() {
        out.push_str("no figures of the print and no thumbnail in its comments\n");
    }
    out.push_str("read only: no line was run or changed\n");
    Outcome::ok(out)
}

/// The header of a binary G-code file, as lines.
fn bgcode_report(
    file: &str,
    bytes: &[u8],
    config: &AppConfig,
    lang: Lang,
    thumb: &Thumb,
    extract: Option<&str>,
) -> Outcome {
    let h = match bgcode::read_header(bytes, &config.limits) {
        Ok(h) => h,
        Err(e) => return Outcome::fail(format!("{file}: {e}")),
    };
    let mut out = format!(
        "{file}: binary G-code, version {}, {} blocks ({} of G-code, {} thumbnails), checksums {}\n",
        h.version,
        h.blocks.len(),
        h.count(bgcode::BlockKind::GCode),
        h.count(bgcode::BlockKind::Thumbnail),
        match h.checksum {
            bgcode::Checksum::None => "not used",
            bgcode::Checksum::Crc32 =>
                if h.all_checksums_ok() {
                    "all right"
                } else {
                    "WRONG on at least one block"
                },
        }
    );
    if let Some(s) = h.estimated_seconds() {
        out.push_str(&format!("the file says the print takes {s} s\n"));
    }
    for (kind, k, v) in &h.metadata {
        out.push_str(&format!("{}: {k} = {v}\n", kind.name()));
    }
    for (i, t) in h.thumbnails.iter().enumerate() {
        out.push_str(&report::thumbnail_line(
            i + 1,
            u32::from(t.width),
            u32::from(t.height),
            t.format,
            t.bytes,
            lang,
        ));
        out.push('\n');
    }
    if let Some(path) = &thumb.out {
        let Some((format, data)) = h
            .largest_thumbnail()
            .and_then(|(i, t)| h.thumbnail_data(bytes, i).map(|d| (t.format, d)))
        else {
            return Outcome::fail(format!("{file}: no thumbnail that can be taken out"));
        };
        if let Err(e) = write_picture(path, format, data, thumb.force) {
            return Outcome::fail(e);
        }
        out.push_str(&format!(
            "{path}: the largest thumbnail ({} bytes) was written\n",
            data.len()
        ));
    }
    if let Some(target) = extract {
        let text = match bgcode_gcode::read_gcode(bytes, &config.limits) {
            Ok(t) => t,
            Err(e) => return Outcome::fail(format!("{file}: {e}")),
        };
        if let Err(e) = write_new(target, &text, thumb.force) {
            return Outcome::fail(e);
        }
        out.push_str(&format!(
            "{target}: the G-code ({} lines) was unpacked and written; the file itself was not changed\n",
            text.lines().count()
        ));
    } else {
        out.push_str("read only: the blocks of G-code were not unpacked and nothing was changed\n");
    }
    let mut done = Outcome::ok(out);
    // a damaged file is told in the text and in the exit code, so a script sees it too
    if matches!(h.checksum, bgcode::Checksum::Crc32) && !h.all_checksums_ok() {
        done.code = 1;
    }
    done
}

/// The header of a file of resin layers and the time it takes to expose.
fn resin_report(file: &str, bytes: &[u8], p: &Parsed, limits: &p3dp_core::Limits) -> Outcome {
    let job = match resin::read_job(file, bytes, limits) {
        Ok(j) => j,
        Err(e) => return Outcome::fail(format!("{file}: {e}")),
    };
    let mut settings = resin::ResinSettings::default();
    if let Some(v) = p.flags.get("bottom-layers") {
        match v.parse::<u32>() {
            Ok(n) => settings.bottom_layers = n,
            Err(_) => return Outcome::usage("--bottom-layers takes a whole number"),
        }
    }
    if let Some(v) = p.flags.get("lift") {
        match v.parse::<f64>() {
            Ok(x) => settings.lift_mm = x,
            Err(_) => return Outcome::usage("--lift takes a number of millimetres"),
        }
    }
    let est = match resin::estimate(&job, &settings) {
        Ok(e) => e,
        Err(e) => return Outcome::fail(format!("{file}: {e}")),
    };
    // with the power of the light the layers are checked one by one against the limits
    let mut light = None;
    if let Some(v) = p.flags.get("light-power") {
        let power = match v.parse::<f64>() {
            Ok(x) => x,
            Err(_) => return Outcome::usage("--light-power takes a number of mW/cm2"),
        };
        match resin_control::control_layers(
            &job,
            &settings,
            power,
            &resin_control::SectionRule::default(),
            &resin_control::ResinLimits::default(),
            None,
        ) {
            Ok(r) => light = Some((power, r)),
            Err(e) => return Outcome::fail(format!("{file}: {e}")),
        }
    }
    let mut out = format!(
        "{file}: a package of {} layers of {} mm{}\nexposure {} s ({} s for the bottom layers, {} layers of transition)\n",
        job.layers,
        job.layer_height_mm,
        if job.material.is_empty() {
            String::new()
        } else {
            format!(", material {}", job.material)
        },
        job.exposure_s,
        job.bottom_exposure_s,
        job.transition_layers
    );
    out.push_str(&format!(
        "estimate: {:.0} s of light and {:.0} s of moving and waiting, {:.0} s in all, with {} bottom layers and a lift of {} mm (an estimate, not the planner of the printer)\n",
        est.exposure_s, est.movement_s, est.total_s, settings.bottom_layers, settings.lift_mm
    ));
    if let Some((power, r)) = &light {
        let most = r.layers.iter().map(|c| c.dose_mj_cm2).fold(0.0, f64::max);
        out.push_str(&format!(
            "light: {power} mW/cm2, {:.0} mJ/cm2 in all and {most:.1} at most on one layer; every layer is inside the limits of exposure, lift, speed, waiting and dose\n",
            r.total_dose_mj_cm2
        ));
    }
    if let Some(s) = job.stated_seconds {
        out.push_str(&format!("the file says the print takes {s} s\n"));
    }
    out.push_str("read only: no layer image was decoded and nothing was changed\n");
    Outcome::ok(out)
}

/// The header of a binary file of resin layers (`.goo`, `.cbddlp` and `.ctb` of version 2, and a `.ctb` of version 3, with a warning): what it says about the job and what was checked in its layers. A file of another version or
/// type is refused with exit code 1 and says which of the two it is.
fn resin_file_report(file: &str, bytes: &[u8], limits: &p3dp_core::Limits, lang: Lang) -> Outcome {
    let info = match resin_file::read_named(file, bytes, limits) {
        Ok(i) => i,
        Err(e) => {
            return Outcome::fail(match resin_file::refusal_kind(&e) {
                Some(kind) => format!("{file}: unsupported format ({kind}): {e}"),
                None => format!("{file}: {e}"),
            })
        }
    };
    let mut out = format!(
        "{file}: a .{} file (version {}), {} layers of {} mm, {} by {} pixels{}\n",
        info.format.name(),
        info.version,
        info.layer_count,
        info.layer_height_mm,
        info.resolution.0,
        info.resolution.1,
        if info.printer.is_empty() {
            String::new()
        } else {
            format!(", printer {:?}", info.printer)
        }
    );
    if info.untested() {
        out.push_str(&format!("warning: {}\n", Msg::ResinNotTested.tr(lang)));
    }
    if let (Some((x, y, z)), Some((px, py))) = (info.platform_mm, info.pixel_size_um()) {
        out.push_str(&format!(
            "platform {x:.2} by {y:.2} by {z:.2} mm, a pixel of {px:.1} by {py:.1} micrometres, the part is {:.2} mm high\n",
            info.height_mm()
        ));
    }
    out.push_str(&format!(
        "exposure {} s ({} s for the {} bottom layers)",
        info.exposure_s, info.bottom_exposure_s, info.bottom_layers
    ));
    if let Some((lo, hi)) = info.exposure_range_s() {
        out.push_str(&format!("; the table of layers uses {lo} to {hi} s"));
    }
    out.push('\n');
    let mut moves = Vec::new();
    if let Some(s) = info.light_off_s {
        moves.push(format!("light off {s} s"));
    }
    if let Some(mm) = info.lift_mm {
        moves.push(format!("lift {mm} mm"));
    }
    if let Some(v) = info.lift_speed_mm_min {
        moves.push(format!("at {v} mm/min"));
    }
    if !moves.is_empty() {
        out.push_str(&format!("{}\n", moves.join(", ")));
    }
    if let Some(s) = info.print_time_s {
        out.push_str(&format!("the file says the print takes {s} s\n"));
    }
    if let Some(ml) = info.volume_ml {
        out.push_str(&format!(
            "the file says the job takes {ml:.2} ml of resin\n"
        ));
    }
    out.push_str(&format!(
        "checked: the runs of {} layers cover exactly the pixels of a layer{}{}{}\n",
        info.layers_checked,
        if info.checksums_verified > 0 {
            format!(", {} checksums are right", info.checksums_verified)
        } else {
            String::new()
        },
        if info.encrypted {
            ", the layers are ciphered with the key of the header"
        } else {
            ""
        },
        if info.level_sets > 1 {
            format!(", {} levels of antialiasing", info.level_sets)
        } else {
            String::new()
        }
    ));
    out.push_str("read only: the runs were counted, no layer was drawn and nothing was changed\n");
    Outcome::ok(out)
}

fn project(args: &[String], env_lang: Option<&str>) -> Outcome {
    let p = match parse(
        args,
        &[
            "config",
            "lang",
            "bottom-layers",
            "lift",
            "light-power",
            "thumbnail",
            "extract-gcode",
            "paint",
            "plate",
        ],
        &["force"],
    ) {
        Ok(p) => p,
        Err(e) => return Outcome::usage(&e),
    };
    let [file] = p.positional.as_slice() else {
        return Outcome::usage("project takes one 3MF file");
    };
    let state = match state_of(&p, env_lang) {
        Ok(s) => s,
        Err(e) => return Outcome::fail(e),
    };
    let bytes = match read_limited(file, state.config.limits.max_file_bytes) {
        Ok(b) => b,
        Err(e) => return Outcome::fail(e),
    };
    let thumb = Thumb {
        out: p.flags.get("thumbnail").cloned(),
        force: p.flags.contains_key("force"),
    };
    let ext = file
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if p.flags.contains_key("extract-gcode") && ext != "3mf" && !bgcode::is_bgcode(&bytes) {
        return Outcome::usage(
            "--extract-gcode takes the G-code out of a .3mf package or a binary G-code file",
        );
    }
    if bgcode::is_bgcode(&bytes) {
        return bgcode_report(
            file,
            &bytes,
            &state.config,
            state.lang,
            &thumb,
            p.flags.get("extract-gcode").map(String::as_str),
        );
    }
    if ["gcode", "gco", "g"].contains(&ext.as_str()) {
        return gcode_report(file, &bytes, &state.config, state.lang, &thumb);
    }
    if resin_file::sniff(&bytes).is_some() || resin_file::is_resin_name(file) {
        return resin_file_report(file, &bytes, &state.config.limits, state.lang);
    }
    if resin::OPEN_EXTENSIONS.contains(&ext.as_str())
        || resin::CLOSED_EXTENSIONS.contains(&ext.as_str())
    {
        return resin_report(file, &bytes, &p, &state.config.limits);
    }
    let info = match read_project(&bytes, &state.config.limits) {
        Ok(i) => i,
        Err(e) => return Outcome::fail(format!("{file}: {e}")),
    };
    let mut out = format!(
        "{file}: a project of the {} family ({}), {} entries, {} items on the build\n",
        info.producer.name(),
        if info.application.is_empty() {
            "no application named"
        } else {
            &info.application
        },
        info.entries,
        info.build_items
    );
    for o in &info.objects {
        out.push_str(&format!(
            "object {}: {}{}\n",
            o.id,
            o.name,
            o.extruder
                .map_or(String::new(), |e| format!(" (extruder {e})"))
        ));
    }
    for pl in &info.plates {
        out.push_str(&format!(
            "plate {}{}: objects {}{}{}\n",
            pl.id,
            if pl.name.is_empty() {
                String::new()
            } else {
                format!(" ({})", pl.name)
            },
            pl.object_ids.join(", "),
            pl.predicted_seconds
                .map_or(String::new(), |s| format!(", predicted {s} s")),
            pl.weight_g.map_or(String::new(), |g| format!(", {g} g"))
        ));
    }
    for (k, v) in &info.settings {
        out.push_str(&format!("{k} = {v}\n"));
    }
    for line in filament_slots(&bytes, &state.config.limits) {
        out.push_str(&line);
    }
    if info.has_gcode {
        out.push_str("the package carries G-code\n");
    }
    if let Some(target) = p.flags.get("paint") {
        let plate = match count_flag(&p, "plate") {
            Ok(n) => n,
            Err(e) => return Outcome::usage(&e),
        };
        match paint_of(
            &bytes,
            &state.config.limits,
            plate,
            target,
            p.flags.contains_key("force"),
        ) {
            Ok(text) => out.push_str(&text),
            Err(e) => return Outcome::fail(format!("{file}: {e}")),
        }
    } else if p.flags.contains_key("plate") {
        return Outcome::usage("--plate belongs to --paint");
    }
    out.push_str("read only: nothing was changed and the model itself was not read\n");
    package_report(file, &bytes, out, &p, &state)
}

/// The filament of every slot of a project, from its settings: the type and the colour, as far as the project says them.
fn filament_slots(bytes: &[u8], limits: &p3dp_core::Limits) -> Vec<String> {
    let Ok(file) = p3dp_formats::settings_import::read_settings(bytes, limits) else {
        return Vec::new();
    };
    let values = |key: &str| {
        file.pairs
            .iter()
            .find(|p| p.key == key)
            .map(|p| p.values.clone())
            .unwrap_or_default()
    };
    let (types, colours) = (values("filament_type"), values("filament_colour"));
    // one filament and no colour says nothing that the settings do not
    if colours.is_empty() && types.len() < 2 {
        return Vec::new();
    }
    (0..types.len().max(colours.len()).min(16))
        .map(|i| {
            let word = |v: &[String]| v.get(i).filter(|s| !s.is_empty()).cloned();
            format!(
                "slot {}: {}{}\n",
                i + 1,
                word(&types).unwrap_or_else(|| "?".to_string()),
                word(&colours).map_or(String::new(), |c| format!(" {c}"))
            )
        })
        .collect()
}

/// Writes the paint of a project as the file that `slice --paint` reads (runs of triangles as COUNT:TOOL), and tells which slot each tool stands for.
fn paint_of(
    bytes: &[u8],
    limits: &p3dp_core::Limits,
    plate: Option<u32>,
    target: &str,
    force: bool,
) -> Result<String, String> {
    let detail =
        p3dp_formats::threemf::read_detail(bytes, limits, plate).map_err(|e| e.to_string())?;
    let highest = detail.slots.iter().copied().max().unwrap_or(0).max(1);
    if detail.slots.iter().all(|s| *s == 0) {
        return Err("the project says no filament slot for any triangle".to_string());
    }
    let mut runs: Vec<(usize, u8)> = Vec::new();
    for slot in &detail.slots {
        let tool = slot.saturating_sub(1);
        match runs.last_mut() {
            Some((n, t)) if *t == tool => *n += 1,
            _ => runs.push((1, tool)),
        }
    }
    let mut text =
        String::from("# the filament slots of a project: COUNT:TOOL, tool 0 is slot 1\n");
    for (n, tool) in &runs {
        text.push_str(&format!("{n}:{tool}\n"));
    }
    write_new(target, &text, force)?;
    let mut out = format!(
        "{} triangles: {} painted, {} painted only in part (they keep the slot of their object), {} parts left out\n",
        detail.slots.len(),
        detail.painted,
        detail.painted_partly,
        detail.left_out
    );
    out.push_str(&format!(
        "written to {target}: slice the same model with --tools and {highest} filaments, in the order of the slots\n"
    ));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::mesh::cube;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    fn tmp(name: &str) -> String {
        let mut p = std::env::temp_dir();
        p.push(format!("p3dp_cli_{}_{name}", std::process::id()));
        p.to_string_lossy().into_owned()
    }

    fn write_cube(name: &str, f: Format) -> String {
        let path = tmp(name);
        std::fs::write(&path, write_mesh(&cube(10.0), f, "c").unwrap()).unwrap();
        path
    }

    #[test]
    fn the_catalog_of_the_suite_is_listed_shown_and_gives_a_process_to_slice_with() {
        let list = run(&args("machines --search artillery"), None);
        assert_eq!(list.code, 0, "{}", list.err);
        assert!(
            list.out.contains("artillery/sidewinder-x4-pro-s1"),
            "{}",
            list.out
        );
        assert!(!list.out.contains("bambu"));
        let shown = run(&args("machine bambu-lab/a1 --lang es"), None);
        assert_eq!(shown.code, 0, "{}", shown.err);
        assert!(shown.out.contains("https://bambulab.com/en/a1/tech-specs"));
        assert!(
            shown
                .out
                .contains("Volumen de impresión: 256 x 256 x 256 mm"),
            "{}",
            shown.out
        );
        let file = tmp("process.cfg");
        let _ = std::fs::remove_file(&file);
        let made = run(
            &args(&format!("machine creality-k1c --process fine --out {file}")),
            None,
        );
        assert_eq!(made.code, 0, "{}", made.err);
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(SliceConfig::from_text(&text).unwrap().layer_height_mm, 0.1);
        let again = run(
            &args(&format!(
                "machine creality-k1c --process draft --out {file}"
            )),
            None,
        );
        assert_eq!(again.code, 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        let _ = std::fs::remove_file(&file);
        assert_eq!(run(&args("machine no-such-printer"), None).code, 1);
        assert_eq!(
            run(&args("machine bambu-lab-a1 --nozzle 0.5"), None).code,
            1
        );
        assert_eq!(run(&args("machine bambu-lab-a1 --nozzle x"), None).code, 2);
        assert_eq!(
            run(&args("machine bambu-lab-a1 --process best"), None).code,
            2
        );
        assert_eq!(run(&args("machine bambu-lab-a1 --out x.cfg"), None).code, 2);
        assert_eq!(run(&args("machine"), None).code, 2);
        // the models the suite adds are printers of the program too, in both forms of the id
        let sliced = run(
            &args("filaments --printer artillery/sidewinder-x4-plus-s1"),
            None,
        );
        assert_eq!(sliced.code, 0, "{}", sliced.err);
    }

    #[test]
    fn import_reports_writes_only_what_it_applied_and_never_replaces_the_source() {
        let source = tmp("profile.ini");
        let target = tmp("imported.cfg");
        let _ = std::fs::remove_file(&target);
        std::fs::write(
            &source,
            "layer_height = 0.16\nperimeters = 3\nprinthost_apikey = HIDDEN-9\n",
        )
        .unwrap();
        let report = run(&args(&format!("import {source}")), None);
        assert_eq!(report.code, 0, "{}", report.err);
        assert!(
            report.out.contains("layer_height_mm = 0.16"),
            "{}",
            report.out
        );
        assert!(report.out.contains("printhost_apikey"));
        assert!(!report.out.contains("HIDDEN-9"));
        assert!(!std::path::Path::new(&target).exists());
        let written = run(&args(&format!("import {source} --out {target}")), None);
        assert_eq!(written.code, 0, "{}", written.err);
        let text = std::fs::read_to_string(&target).unwrap();
        assert!(text.contains("perimeters = 3") && !text.contains("HIDDEN-9"));
        let kept = run(&args(&format!("import {source} --out {target}")), None);
        assert_eq!(kept.code, 1);
        let over = run(
            &args(&format!("import {source} --out {source} --force")),
            None,
        );
        assert_eq!(over.code, 1);
        assert!(std::fs::read_to_string(&source)
            .unwrap()
            .contains("HIDDEN-9"));
        std::fs::write(&source, "nozzle_diameter = 0.2\nlayer_height = 0.4\n").unwrap();
        let bad = run(
            &args(&format!("import {source} --out {target} --force")),
            None,
        );
        assert_eq!(bad.code, 1);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), text);
        std::fs::write(&source, "name = nothing of ours\n").unwrap();
        let nothing = run(
            &args(&format!("import {source} --out {target} --force")),
            None,
        );
        assert_eq!(nothing.code, 1);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), text);
        std::fs::write(&source, [0xffu8, 0xfe, 0x00]).unwrap();
        assert_eq!(run(&args(&format!("import {source}")), None).code, 1);
        assert_eq!(run(&args("import"), None).code, 2);
        let _ = std::fs::remove_file(&source);
        let _ = std::fs::remove_file(&target);
    }

    #[test]
    fn version_and_help_and_mistakes() {
        let v = run(&args("version"), None);
        assert_eq!(
            (v.code, v.out.as_str()),
            (0, format!("phoenix-3dp {}\n", crate::VERSION).as_str())
        );
        assert_eq!(run(&args("--help"), None).code, 0);
        assert!(run(&args("--help"), None).out.contains("check-profile"));
        let none = run(&[], None);
        assert_eq!(none.code, 2);
        assert!(none.err.contains("no command"));
        assert_eq!(run(&args("frobnicate"), None).code, 2);
        let surplus = run(&args("version extra"), None);
        assert_eq!((surplus.code, surplus.out.as_str()), (2, ""));
        assert!(surplus.err.contains("version takes no argument"));
    }

    #[test]
    fn the_list_of_printers_filters() {
        let all = run(&args("printers"), None);
        assert_eq!(all.code, 0);
        assert!(
            all.out.contains("bambu-lab-a1 ")
                && all.out.contains("bambu-lab-p1s ")
                && all.out.contains("Simulator only")
        );
        let n_all: usize = all
            .out
            .lines()
            .rev()
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(n_all >= 30);
        let resin = run(&args("printers --tech msla"), None);
        assert!(resin.out.contains("elegoo-mars-4") && !resin.out.contains("bambu-lab-a1"));
        let bambu = run(&args("printers --vendor bambu"), None);
        assert!(bambu.out.contains("11 printers"), "{}", bambu.out);
        let none = run(&args("printers --search zzzz"), None);
        assert!(none.out.contains("0 printers"));
        assert_eq!(run(&args("printers --tech sls"), None).code, 2);
        assert_eq!(run(&args("printers --bogus 1"), None).code, 2);
        assert_eq!(run(&args("printers extra"), None).code, 2);
        assert_eq!(run(&args("printers --vendor"), None).code, 2);
    }

    #[test]
    fn the_language_comes_from_the_flag_then_the_file_then_the_environment() {
        assert!(run(&args("printers --lang es"), Some("de"))
            .out
            .contains("Solo simulador"));
        assert!(run(&args("printers"), Some("de_DE.UTF-8"))
            .out
            .contains("Nur Simulator"));
        let cfg = tmp("lang.cfg");
        std::fs::write(&cfg, "lang = fr\n").unwrap();
        let a = vec!["printers".to_string(), "--config".to_string(), cfg.clone()];
        assert!(run(&a, Some("de")).out.contains("Simulateur"));
        let mut b = a.clone();
        b.extend(["--lang".to_string(), "ja".to_string()]);
        assert!(run(&b, Some("de")).out.contains("シミュレーター"));
        let _ = std::fs::remove_file(&cfg);
    }

    #[test]
    fn a_bad_settings_file_is_a_failure_that_names_the_file() {
        let cfg = tmp("bad.cfg");
        std::fs::write(&cfg, "server_retries = 99\n").unwrap();
        let r = run(
            &["printers".to_string(), "--config".to_string(), cfg.clone()],
            None,
        );
        assert_eq!(r.code, 1);
        assert!(r.err.contains("server_retries") && r.err.contains("line 1"));
        let _ = std::fs::remove_file(&cfg);
        assert_eq!(
            run(&args("printers --config /no/such/file.cfg"), None).code,
            1
        );
    }

    #[test]
    fn info_reads_the_model_and_the_printer() {
        let f = write_cube("info.stl", Format::Stl);
        let r = run(
            &[
                "info".to_string(),
                f.clone(),
                "--printer".to_string(),
                "bambu-lab-a1-mini".to_string(),
            ],
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("Triangles: 12") && r.out.contains("fits"),
            "{}",
            r.out
        );
        let bad = run(
            &[
                "info".to_string(),
                f.clone(),
                "--printer".to_string(),
                "ghost".to_string(),
            ],
            None,
        );
        assert_eq!(bad.code, 1);
        let missing = run(&args("info /no/such/model.stl"), None);
        assert_eq!(missing.code, 1);
        assert_eq!(run(&args("info"), None).code, 2);
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn info_tells_a_text_stl_with_no_endsolid_and_exits_with_0() {
        let text = "solid t\n facet normal 0 0 0\n  outer loop\n   vertex 0 0 0\n   vertex 1 0 0\n   vertex 0 1 0\n  endloop\n endfacet\n";
        let cut = tmp("cut_end.stl");
        std::fs::write(&cut, text).unwrap();
        let whole = tmp("whole_end.stl");
        std::fs::write(&whole, format!("{text}endsolid t\n")).unwrap();
        let r = run(&["info".to_string(), cut.clone()], None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains("Triangles: 1"), "{}", r.out);
        assert!(
            r.out
                .contains("`endsolid` is missing: the file may be incomplete"),
            "{}",
            r.out
        );
        let es = run(
            &[
                "info".to_string(),
                cut.clone(),
                "--lang".to_string(),
                "es".to_string(),
            ],
            None,
        );
        assert!(es
            .out
            .contains("falta `endsolid`: el archivo puede estar incompleto"));
        let ok = run(&["info".to_string(), whole.clone()], None);
        assert_eq!(ok.code, 0, "{}", ok.err);
        assert!(!ok.out.contains("endsolid"), "{}", ok.out);
        let _ = std::fs::remove_file(&cut);
        let _ = std::fs::remove_file(&whole);
    }

    #[test]
    fn calibrate_lists_the_steps_and_writes_the_gcode_only_when_asked() {
        let r = run(
            &args("calibrate temperature-tower --printer creality-k1"),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains("temperature-tower for "), "{}", r.out);
        assert!(r.out.contains("step 1: 210 (C)"), "{}", r.out);
        assert!(r.out.contains("nothing has been printed"), "{}", r.out);
        let file = tmp("tower.gcode");
        let mut a = args("calibrate pressure-advance --printer creality-k1 --steps 3 --layers 4 --end 0.06 --out");
        a.push(file.clone());
        let r = run(&a, None);
        assert_eq!(r.code, 0, "{}", r.err);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("SET_PRESSURE_ADVANCE ADVANCE=0.03"), "{text}");
        assert!(r.out.contains("written to "), "{}", r.out);
        // a file that is there is not replaced without --force
        assert_eq!(run(&a, None).code, 1);
        a.push("--force".to_string());
        assert_eq!(run(&a, None).code, 0);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn calibrate_refuses_what_is_not_allowed() {
        for line in [
            "calibrate",
            "calibrate benchy --printer creality-k1",
            "calibrate flow",
            "calibrate flow --printer creality-k1 --steps many",
            "calibrate flow --printer creality-k1 --start fast",
            "calibrate flow --printer creality-k1 --colour red",
        ] {
            assert_eq!(run(&args(line), None).code, 2, "{line}");
        }
        for line in [
            "calibrate flow --printer ghost",
            "calibrate temperature-tower --printer creality-k1 --start 900",
            "calibrate temperature-tower --printer creality-k1 --steps 0",
            "calibrate max-flow --printer creality-k1 --end 99",
        ] {
            let r = run(&args(line), None);
            assert_eq!(r.code, 1, "{line}: {}", r.err);
            assert!(r.out.is_empty());
        }
        let r = run(
            &args("calibrate flow --printer creality-k1 --out tower.txt"),
            None,
        );
        assert_eq!(r.code, 2, "{}", r.err);
        // a resin printer has no calibration of these
        let resin = p3dp_profiles::Catalog::builtin()
            .unwrap()
            .profiles
            .iter()
            .find(|p| p.technology == Technology::Msla)
            .map(|p| p.id.clone());
        if let Some(id) = resin {
            let r = run(&args(&format!("calibrate flow --printer {id}")), None);
            assert_eq!(r.code, 1, "{}", r.err);
        }
    }

    #[test]
    fn the_nozzle_of_the_command_is_the_one_sliced_for() {
        let model = tmp("nozzle.stl");
        std::fs::write(&model, write_mesh(&cube(10.0), Format::Stl, "").unwrap()).unwrap();
        let kept = tmp("nozzle.cfg");
        let mut a = args("slice");
        a.push(model.clone());
        a.extend(args("--printer creality-k1c --nozzle 0.6 --save-settings"));
        a.push(kept.clone());
        a.push("--force".to_string());
        // a 0.6 nozzle needs wider lines than the default settings have
        a.extend(args("--set line_width_mm=0.6"));
        let r = run(&a, None);
        assert_eq!(r.code, 0, "{}", r.err);
        let text = std::fs::read_to_string(&kept).unwrap();
        assert!(text.contains("nozzle_diameter_mm = 0.6"), "{text}");
        *a.last_mut().unwrap() = "line_width_mm=0.6;nozzle_diameter_mm=0.4".to_string();
        let r = run(&a, None);
        assert_eq!(r.code, 1, "{}", r.out);
        assert!(r.err.contains("--nozzle 0.6"), "{}", r.err);
        let _ = std::fs::remove_file(&model);
        let _ = std::fs::remove_file(&kept);
    }

    #[test]
    fn slice_takes_the_filament_of_the_printer_and_tells_what_it_does_not_take() {
        let model = tmp("feeder.stl");
        std::fs::write(&model, write_mesh(&cube(10.0), Format::Stl, "").unwrap()).unwrap();
        let kept = tmp("feeder.cfg");
        let mut a = args("slice");
        a.push(model.clone());
        a.extend(args("--printer ultimaker-2-plus --force --save-settings"));
        a.push(kept.clone());
        let r = run(&a, None);
        assert_eq!(r.code, 0, "{}", r.err);
        let text = std::fs::read_to_string(&kept).unwrap();
        assert!(text.contains("filament_diameter_mm = 2.85"), "{text}");
        a.extend(args(
            "--set filament_diameter_mm=1.75;nozzle_diameter_mm=0.3",
        ));
        let r = run(&a, None);
        assert_eq!(r.code, 0, "{}", r.err);
        let nozzle = fill(Msg::FitNozzle.tr(Lang::En), &["0.3"]);
        let filament = fill(Msg::FitFilamentDiameter.tr(Lang::En), &["2.85", "1.75"]);
        assert!(r.out.contains(&nozzle), "{}", r.out);
        assert!(r.out.contains(&filament), "{}", r.out);
        let _ = std::fs::remove_file(&model);
        let _ = std::fs::remove_file(&kept);
    }

    #[test]
    fn export_profile_writes_the_settings_of_another_slicer() {
        let r = run(&args("export-profile creality-k1 --target prusa-ini"), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains("gcode_flavor = klipper"), "{}", r.out);
        assert!(r.out.contains("bed_shape = 0x0,"), "{}", r.out);
        let r = run(&args("export-profile creality-k1 --target orca-json"), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(p3dp_core::json::parse(&r.out).is_ok(), "{}", r.out);
        let r = run(
            &args("export-profile generic-pla --kind filament --target ini"),
            None,
        );
        assert!(r.out.contains("filament_type = PLA"), "{}{}", r.out, r.err);
        let settings = tmp("process.cfg");
        std::fs::write(&settings, "layer_height_mm = 0.12\n").unwrap();
        let mut a = args("export-profile --kind process --target ini");
        a.push(settings.clone());
        let r = run(&a, None);
        assert!(r.out.contains("layer_height = 0.12"), "{}{}", r.out, r.err);
        let _ = std::fs::remove_file(&settings);
        let file = tmp("printer.ini");
        let mut a = args("export-profile creality-k1 --target ini --out");
        a.push(file.clone());
        assert_eq!(run(&a, None).code, 0);
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .contains("printer_technology = FFF"));
        assert_eq!(run(&a, None).code, 1, "the file is not replaced");
        let _ = std::fs::remove_file(&file);
        for line in [
            "export-profile",
            "export-profile creality-k1",
            "export-profile creality-k1 --target cura",
        ] {
            assert_eq!(run(&args(line), None).code, 2, "{line}");
        }
        assert_eq!(
            run(&args("export-profile ghost --target ini"), None).code,
            1
        );
    }

    #[test]
    fn check_profile_by_id_and_by_file() {
        let r = run(&args("check-profile prusa-core-one"), None);
        assert_eq!(r.code, 0);
        assert!(r.out.contains("Nozzle: 290 C") && r.out.contains("Chamber: 55 C"));
        assert_eq!(run(&args("check-profile ghost"), None).code, 1);
        let file = tmp("mine.profile");
        let p = p3dp_profiles::Catalog::builtin()
            .unwrap()
            .find("creality-k1")
            .unwrap()
            .clone();
        std::fs::write(&file, p.to_text()).unwrap();
        let r = run(
            &[
                "check-profile".to_string(),
                "--file".to_string(),
                file.clone(),
            ],
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains("Creality K1"));
        std::fs::write(&file, "id = x\n").unwrap();
        assert_eq!(
            run(
                &[
                    "check-profile".to_string(),
                    "--file".to_string(),
                    file.clone()
                ],
                None
            )
            .code,
            1
        );
        let _ = std::fs::remove_file(&file);
        assert_eq!(run(&args("check-profile"), None).code, 2);
    }

    #[test]
    fn check_profile_finds_the_lines_past_the_limits() {
        let g = tmp("job.gcode");
        std::fs::write(&g, "G28\nM104 S215\nM140 S60\n").unwrap();
        let ok = run(
            &[
                "check-profile".to_string(),
                "bambu-lab-a1".to_string(),
                "--gcode".to_string(),
                g.clone(),
            ],
            None,
        );
        assert_eq!(ok.code, 0, "{}", ok.err);
        std::fs::write(&g, "G28\nM104 S350\nM140 S60\nM140 S130\n").unwrap();
        let bad = run(
            &[
                "check-profile".to_string(),
                "bambu-lab-a1".to_string(),
                "--gcode".to_string(),
                g.clone(),
            ],
            None,
        );
        assert_eq!(bad.code, 1);
        assert!(
            bad.out.contains("line 2") && bad.out.contains("line 4") && !bad.out.contains("line 3"),
            "{}",
            bad.out
        );
        assert!(bad.err.contains("2 line(s)"));
        let resin = run(
            &[
                "check-profile".to_string(),
                "elegoo-mars-4".to_string(),
                "--gcode".to_string(),
                g.clone(),
            ],
            None,
        );
        assert_eq!(resin.code, 1);
        let _ = std::fs::remove_file(&g);
    }

    #[test]
    fn check_profile_finds_the_lines_faster_than_the_maker_states() {
        let g = tmp("fast.gcode");
        // the A1 is stated at 500 mm/s: F30000 is on the limit, F40000 is past it
        std::fs::write(&g, "G28\nG1 X10 F30000\nG1 X20 F40000\nG1 X30 F6000\n").unwrap();
        let args = |file: &str| {
            vec![
                "check-profile".to_string(),
                "bambu-lab-a1".to_string(),
                "--gcode".to_string(),
                file.to_string(),
            ]
        };
        let bad = run(&args(&g), None);
        assert_eq!(bad.code, 1, "{}", bad.out);
        assert!(
            bad.out.contains("line 3: a speed of 666.7 mm/s") && !bad.out.contains("line 2:"),
            "{}",
            bad.out
        );
        assert!(bad.err.contains("1 line(s) go faster than the 500 mm/s"));
        std::fs::write(&g, "G28\nG1 X10 F30000\nSET_VELOCITY_LIMIT VELOCITY=900\n").unwrap();
        let klipper = run(&args(&g), None);
        assert_eq!(klipper.code, 1);
        assert!(klipper.out.contains("line 3: a speed of 900.0 mm/s"));
        std::fs::write(&g, "G28\nG1 X10 F30000\n").unwrap();
        assert_eq!(run(&args(&g), None).code, 0);
        let _ = std::fs::remove_file(&g);
    }

    #[test]
    fn check_profile_finds_the_accelerations_past_what_the_maker_states() {
        let g = tmp("accel.gcode");
        let max = motion_limits("bambu-lab-a1")
            .unwrap()
            .max_acceleration_mm_s2
            .expect("the maker states an acceleration for the A1");
        // on the limit is allowed
        std::fs::write(
            &g,
            format!(
                "G28\nM204 S{max}\nM204 P{} T100\nM201 X{}\n",
                max + 1000.0,
                max + 1.0
            ),
        )
        .unwrap();
        let args = |file: &str, id: &str| {
            vec![
                "check-profile".to_string(),
                id.to_string(),
                "--gcode".to_string(),
                file.to_string(),
            ]
        };
        let bad = run(&args(&g, "bambu-lab-a1"), None);
        assert_eq!(bad.code, 1, "{}", bad.out);
        assert!(
            bad.out.contains("line 3: an acceleration of ")
                && bad.out.contains("line 4: ")
                && !bad.out.contains("line 2:"),
            "{}",
            bad.out
        );
        assert!(
            bad.err.contains(&format!(
                "2 line(s) ask for more than the {max} mm/s2 the maker states"
            )),
            "{}",
            bad.err
        );
        std::fs::write(&g, format!("G28\nM204 S{max}\n")).unwrap();
        assert_eq!(run(&args(&g, "bambu-lab-a1"), None).code, 0);
        // a printer whose maker states no acceleration says so and judges nothing
        std::fs::write(&g, "G28\nM204 S99999\n").unwrap();
        let unknown = run(&args(&g, "prusa-mk4s"), None);
        assert_eq!(unknown.code, 0, "{} {}", unknown.out, unknown.err);
        assert!(unknown.out.contains("no acceleration is checked"));
        let _ = std::fs::remove_file(&g);
    }

    #[test]
    fn convert_between_every_pair_of_formats() {
        for (from, to) in [
            (Format::Stl, "obj"),
            (Format::Obj, "3mf"),
            (Format::ThreeMf, "stl"),
            (Format::Stl, "3mf"),
        ] {
            let input = write_cube(&format!("in_{to}.{}", from.extension()), from);
            let output = tmp(&format!("out.{to}"));
            let _ = std::fs::remove_file(&output);
            let r = run(
                &["convert".to_string(), input.clone(), output.clone()],
                None,
            );
            assert_eq!(r.code, 0, "{}", r.err);
            let back = run(&["info".to_string(), output.clone()], None);
            assert!(back.out.contains("Triangles: 12"), "{}", back.out);
            let _ = std::fs::remove_file(&input);
            let _ = std::fs::remove_file(&output);
        }
    }

    #[test]
    fn convert_does_not_replace_or_overwrite_the_input() {
        let input = write_cube("keep.stl", Format::Stl);
        let output = tmp("exists.obj");
        std::fs::write(&output, "mine").unwrap();
        let r = run(
            &["convert".to_string(), input.clone(), output.clone()],
            None,
        );
        assert_eq!(r.code, 1);
        assert_eq!(std::fs::read_to_string(&output).unwrap(), "mine");
        let forced = run(
            &[
                "convert".to_string(),
                input.clone(),
                output.clone(),
                "--force".to_string(),
            ],
            None,
        );
        assert_eq!(forced.code, 0);
        assert!(std::fs::read_to_string(&output)
            .unwrap()
            .starts_with("# PHOENIX-3DP"));
        let same = run(&["convert".to_string(), input.clone(), input.clone()], None);
        assert_eq!(same.code, 1);
        assert_eq!(
            run(
                &["convert".to_string(), input.clone(), tmp("x.gcode")],
                None
            )
            .code,
            2
        );
        assert_eq!(run(&args("convert one.stl"), None).code, 2);
        assert!(std::fs::read(&input).is_ok());
        let _ = std::fs::remove_file(&input);
        let _ = std::fs::remove_file(&output);
    }

    #[test]
    fn convert_to_3mf_can_name_the_printer() {
        let input = write_cube("pr.stl", Format::Stl);
        let output = tmp("pr.3mf");
        let _ = std::fs::remove_file(&output);
        let r = run(
            &[
                "convert".to_string(),
                input.clone(),
                output.clone(),
                "--printer".to_string(),
                "prusa-mk4s".to_string(),
            ],
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        let p = crate::project::Project::from_3mf(
            &std::fs::read(&output).unwrap(),
            &p3dp_core::Limits::default(),
        )
        .unwrap();
        assert_eq!(p.printer_id, "prusa-mk4s");
        let bad = run(
            &[
                "convert".to_string(),
                input.clone(),
                tmp("pr2.3mf"),
                "--printer".to_string(),
                "ghost".to_string(),
            ],
            None,
        );
        assert_eq!(bad.code, 1);
        let _ = std::fs::remove_file(&input);
        let _ = std::fs::remove_file(&output);
    }

    #[test]
    fn damaged_models_are_failures_not_crashes() {
        let bad = tmp("bad.stl");
        std::fs::write(&bad, [1u8, 2, 3, 4, 5]).unwrap();
        assert_eq!(run(&["info".to_string(), bad.clone()], None).code, 1);
        assert_eq!(
            run(
                &["convert".to_string(), bad.clone(), tmp("never.obj")],
                None
            )
            .code,
            1
        );
        assert!(!std::path::Path::new(&tmp("never.obj")).exists());
        let _ = std::fs::remove_file(&bad);
    }
    #[test]
    fn slice_reports_writes_and_refuses() {
        let model = write_cube("slice_cube.stl", Format::Stl);
        // without --out it only reports
        let r = run(
            &args(&format!("slice {model} --printer bambu-lab-a1")),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("50 layers")
                && r.out.contains("Bambu Lab A1")
                && r.out.contains("Simulator only"),
            "{}",
            r.out
        );
        // with --out it writes G-code that the checker of the program accepts
        let out = tmp("slice_cube.gcode");
        let w = run(
            &args(&format!("slice {model} --printer bambu-lab-a1 --out {out}")),
            None,
        );
        assert_eq!(w.code, 0, "{}", w.err);
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("M73 P0 R") && text.contains("; layer_num: 49"));
        let limits = p3dp_profiles::Catalog::builtin()
            .unwrap()
            .find("bambu-lab-a1")
            .unwrap()
            .limits
            .unwrap();
        assert!(check_program(&text, &limits).is_empty());
        // it does not replace a file without --force
        assert_eq!(
            run(
                &args(&format!("slice {model} --printer bambu-lab-a1 --out {out}")),
                None
            )
            .code,
            1
        );
        assert_eq!(
            run(
                &args(&format!(
                    "slice {model} --printer bambu-lab-a1 --out {out} --force"
                )),
                None
            )
            .code,
            0
        );
        assert_eq!(
            run(
                &args(&format!(
                    "slice {model} --printer bambu-lab-a1 --out {model} --force"
                )),
                None
            )
            .code,
            1
        );
        // a temperature over the limit in the settings is refused
        let cfg = tmp("slice_hot.cfg");
        std::fs::write(&cfg, "nozzle_c = 400\n").unwrap();
        let hot = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --settings {cfg}"
            )),
            None,
        );
        assert_eq!(hot.code, 1);
        assert!(
            hot.err.contains("400") && hot.err.contains("above the limit"),
            "{}",
            hot.err
        );
        // a setting out of its range is refused with the line
        std::fs::write(&cfg, "perimeters = 2\ninfill_percent = 500\n").unwrap();
        let bad = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --settings {cfg}"
            )),
            None,
        );
        assert!(bad.code == 1 && bad.err.contains("line 2"), "{}", bad.err);
        // mistakes of the command
        assert_eq!(run(&args(&format!("slice {model}")), None).code, 2);
        assert_eq!(run(&args("slice --printer bambu-lab-a1"), None).code, 2);
        assert_eq!(
            run(&args(&format!("slice {model} --printer nope")), None).code,
            1
        );
        // a resin printer takes no G-code
        let resin = run(
            &args(&format!("slice {model} --printer elegoo-mars-4")),
            None,
        );
        assert!(
            resin.code == 1 && resin.err.contains("not a filament printer"),
            "{}",
            resin.err
        );
        for f in [&model, &out, &cfg] {
            let _ = std::fs::remove_file(f);
        }
    }

    #[test]
    fn slice_with_several_materials_changes_tool_and_lists_the_filaments() {
        let model = write_cube("slice_multi_cube.stl", Format::Stl);
        let tools =
            "--tools generic-pla:202020,generic-petg:f0f0f0 --multi-set equipment_present=on";
        let pack = tmp("slice_multi.gcode.3mf");
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 {tools} --changes 30:1,5mm:0 --out {pack}"
            )),
            None,
        );
        // the changes must rise: layer 20, then a height that falls before it
        assert_eq!(r.code, 1, "{}", r.out);
        assert!(r.err.contains("layers rise"), "{}", r.err);
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 {tools} --changes 20:1 --out {pack}"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(
            r.out.contains("change at layer 20: tool 0 to tool 1"),
            "{}",
            r.out
        );
        assert!(r.out.contains("tool 1 (generic/generic-petg)"), "{}", r.out);
        let bytes = std::fs::read(&pack).unwrap();
        let a = p3dp_formats::zip::Archive::open(&bytes, &p3dp_core::Limits::default()).unwrap();
        let info = String::from_utf8(
            a.read(a.find("Metadata/slice_info.config").unwrap())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(info.matches("<filament ").count(), 2, "{info}");
        // a loose file has the change of tool in its G-code
        let loose = tmp("slice_multi.gcode");
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 {tools} --changes 20:1 --out {loose}"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(std::fs::read_to_string(&loose)
            .unwrap()
            .lines()
            .any(|l| l == "T1"));
        // a printer with only an optional system: without the word that it is fitted the job is refused, with it the job goes on
        let mk4 = "--printer prusa-mk4s --tools generic-pla,generic-petg --changes 20:1";
        let r = run(&args(&format!("slice {model} {mk4}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("equipment_present"), "{}", r.err);
        let r = run(
            &args(&format!(
                "slice {model} {mk4} --multi-set equipment_present=on"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        // a printer with no system for several materials is refused
        let single = p3dp_profiles::Catalog::builtin()
            .unwrap()
            .technology(Technology::Fdm)
            .into_iter()
            .find(|p| p.multimaterial.is_none())
            .unwrap()
            .id
            .clone();
        let r = run(
            &args(&format!(
                "slice {model} --printer {single} --tools generic-pla,generic-petg --changes 20:1"
            )),
            None,
        );
        assert_eq!(r.code, 1);
        assert!(
            r.err.contains("no system for several materials"),
            "{}",
            r.err
        );
        // the flags that belong to --tools are not taken alone, and --filament is not mixed in
        for extra in ["--changes 20:1", "--head-offsets tool_1=1,1,0"] {
            let r = run(
                &args(&format!("slice {model} --printer bambu-lab-a1 {extra}")),
                None,
            );
            assert_eq!(r.code, 2, "{extra}");
        }
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --tools generic-pla --filament generic-pla"
            )),
            None,
        );
        assert_eq!(r.code, 2);
    }

    #[test]
    fn a_painted_model_is_sliced_with_the_tool_that_has_most_of_each_layer() {
        let model = write_cube("paint_cube.stl", Format::Stl);
        let base = format!(
            "slice {model} --printer bambu-lab-a1 --tools generic-pla:202020,generic-petg:f0f0f0"
        );
        // the cube has 12 triangles: painted all over with tool 1, the print starts with it and never changes
        let all = tmp("paint_all.txt");
        std::fs::write(&all, "# all over\n12:1\n").unwrap();
        let r = run(&args(&format!("{base} --paint {all}")), None);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(!r.out.contains("change at layer"), "{}", r.out);
        // half of the triangles with each tool: the layers follow the paint, and the plan has a change or none, never a mistake
        let half = tmp("paint_half.txt");
        std::fs::write(&half, "6:0,6:1\n").unwrap();
        assert_eq!(run(&args(&format!("{base} --paint {half}")), None).code, 0);
        // a paint that does not cover the model, a tool that does not exist and a paint with --changes or without tools are refused
        let short = tmp("paint_short.txt");
        std::fs::write(&short, "5:0\n").unwrap();
        let r = run(&args(&format!("{base} --paint {short}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("paint_short.txt"), "{}", r.err);
        let odd = tmp("paint_odd.txt");
        std::fs::write(&odd, "12:7\n").unwrap();
        assert_eq!(run(&args(&format!("{base} --paint {odd}")), None).code, 1);
        assert_eq!(
            run(&args(&format!("{base} --paint {all} --changes 10:1")), None).code,
            2
        );
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --paint {all}"
            )),
            None,
        );
        assert_eq!(r.code, 2);
        assert_eq!(
            run(&args(&format!("{base} --paint {all} --copies 2")), None).code,
            2
        );
    }

    #[test]
    fn export_project_writes_the_model_with_the_settings_where_each_slicer_keeps_them() {
        use p3dp_formats::project3mf::Producer;
        let model = write_cube("export_project_cube.stl", Format::Stl);
        let limits = p3dp_core::Limits::default();
        for (target, producer) in [
            ("prusa-ini", Producer::Prusa),
            ("orca-json", Producer::Phoenix),
        ] {
            let out = tmp(&format!("export_project_{target}.3mf"));
            let _ = std::fs::remove_file(&out);
            let r = run(
                &args(&format!(
                    "export-project {model} --target {target} --printer bambu-lab-a1 --filament generic-petg --process fine --out {out}"
                )),
                None,
            );
            assert_eq!(r.code, 0, "{}{}", r.out, r.err);
            assert!(r.out.contains("has not been opened"), "{}", r.out);
            let info = read_project(&std::fs::read(&out).unwrap(), &limits).unwrap();
            assert_eq!(info.producer, producer, "{target}");
            assert_eq!(info.setting("printer"), Some("bambu-lab-a1"), "{target}");
            assert_eq!(info.setting("filament_type"), Some("PETG"), "{target}");
            let layer: f64 = info.setting("layer_height_mm").unwrap().parse().unwrap();
            assert!((0.05..0.2).contains(&layer), "{target}: {layer}");
            assert_eq!(info.setting("nozzle_diameter_mm"), Some("0.4"), "{target}");
            // it does not replace a file without --force
            let again = run(
                &args(&format!(
                    "export-project {model} --target {target} --printer bambu-lab-a1 --out {out}"
                )),
                None,
            );
            assert_eq!(again.code, 1);
            assert!(again.err.contains("--force"), "{}", again.err);
        }
        // a package of G-code is not a project, and the flags are checked
        let r = run(
            &args(&format!(
                "export-project {model} --target orca-json --printer bambu-lab-a1 --out {}",
                tmp("export_project_x.gcode.3mf")
            )),
            None,
        );
        assert_eq!(r.code, 2);
        for bad in [
            format!("export-project {model} --printer bambu-lab-a1 --out a.3mf"),
            format!("export-project {model} --target orca-json --out a.3mf"),
            format!("export-project {model} --target cura --printer bambu-lab-a1 --out a.3mf"),
        ] {
            assert_eq!(run(&args(&bad), None).code, 2, "{bad}");
        }
        let r = run(
            &args(&format!(
                "export-project {model} --target orca-json --printer bambu-lab-a1 --filament no-such --out {}",
                tmp("export_project_y.3mf")
            )),
            None,
        );
        assert_eq!(r.code, 1);
    }

    #[test]
    fn link_state_reads_a_printer_in_memory_with_each_driver_and_over_a_websocket() {
        for family in ["moonraker", "octoprint", "prusalink", "duet"] {
            let r = run(
                &args(&format!(
                    "link-state --family {family} --simulate --steps 3"
                )),
                None,
            );
            assert_eq!(r.code, 0, "{family}: {}{}", r.out, r.err);
            assert_eq!(r.out.matches("\n[").count() + 1, 3, "{family}: {}", r.out);
            assert!(r.out.contains("Printing"), "{family}: {}", r.out);
            assert!(r.out.contains("part.gcode"), "{family}: {}", r.out);
            assert!(r.out.contains("Simulator only"), "{family}: {}", r.out);
        }
        // pushed over a WebSocket: the answer to the subscription and one state for each change
        let r = run(
            &args("link-state --family moonraker --simulate --live --steps 2"),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert_eq!(r.out.matches("\n[").count() + 1, 3, "{}", r.out);
        // the SockJS socket of OctoPrint pushes one state for each change
        let r = run(
            &args("link-state --family octoprint --simulate --live --steps 3"),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert_eq!(r.out.matches("\n[").count() + 1, 3, "{}", r.out);
        assert!(r.out.contains("part.gcode"), "{}", r.out);
        let es = run(
            &args("link-state --family duet --simulate --steps 1 --lang es"),
            None,
        );
        assert!(es.out.contains("Solo simulador"), "{}", es.out);
        // nothing is asked of a network, and the flags are checked
        for bad in [
            "link-state --family duet",
            "link-state --simulate",
            "link-state --family cura --simulate",
            "link-state --family duet --simulate --live",
            "link-state --family duet --simulate --steps 0",
            "link-state --family duet --simulate extra",
        ] {
            assert_eq!(run(&args(bad), None).code, 2, "{bad}");
        }
    }

    #[test]
    fn server_events_put_the_jobs_of_a_server_in_memory_in_the_queue() {
        let r = run(&args("server-events --simulate --events 3"), None);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(r.out.contains("cube: running"), "{}", r.out);
        // the job moves on at every event: the last line says 70 %
        assert!(r.out.lines().filter(|l| l.starts_with("cube")).count() >= 4);
        assert!(r.out.contains("70 %"), "{}", r.out);
        assert_eq!(run(&args("server-events"), None).code, 2);
        assert_eq!(
            run(&args("server-events --simulate --events 0"), None).code,
            2
        );
    }

    #[test]
    fn check_sequence_judges_the_head_against_the_shape_of_the_finished_parts() {
        let model = write_cube("sequence_cube.stl", Format::Stl);
        let base = format!("check-sequence {model} --printer bambu-lab-a1 --copies 2");
        // the careful head, 25 mm wide a few millimetres over the tip, hits the first part while the second is printed
        let r = run(&args(&base), None);
        assert_eq!(r.code, 1, "{}{}", r.out, r.err);
        assert!(
            r.out
                .contains("printing order, the lowest first: parts 1, 2"),
            "{}",
            r.out
        );
        assert!(r.out.contains("part 2 would hit part 1"), "{}", r.out);
        assert!(r.out.contains("step 2 of the head"), "{}", r.out);
        // a narrow head with no gantry clears it, in the language asked
        let narrow =
            "--collision-set head_sections=0:2:2;gantry_half_y_mm=0;margin_mm=0;cell_mm=0.5";
        let r = run(&args(&format!("{base} {narrow}")), None);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(
            r.out.contains("no collision between the parts"),
            "{}",
            r.out
        );
        let es = run(&args(&format!("{base} {narrow} --lang es")), None);
        assert!(es.out.contains("ninguna colisión"), "{}", es.out);
        // the settings can come from a file, and a mistake in them names the file
        let file = tmp("sequence_collide.cfg");
        std::fs::write(
            &file,
            "head_sections = 0:2:2\ngantry_half_y_mm = 0\nmargin_mm = 0\n",
        )
        .unwrap();
        let r = run(
            &args(&format!(
                "{base} --collision-settings {file} --collision-set cell_mm=0.5"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        std::fs::write(&file, "head = 1\n").unwrap();
        let r = run(&args(&format!("{base} --collision-settings {file}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("sequence_collide.cfg"), "{}", r.err);
        // with no flag, the key `collision_settings` of the settings file is read, and the flag wins over it
        std::fs::write(
            &file,
            "head_sections = 0:2:2\ngantry_half_y_mm = 0\nmargin_mm = 0\n",
        )
        .unwrap();
        let cfg = tmp("sequence_app.cfg");
        std::fs::write(&cfg, format!("collision_settings = {file}\n")).unwrap();
        let r = run(
            &args(&format!(
                "{base} --config {cfg} --collision-set cell_mm=0.5"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        std::fs::write(&file, "head = 1\n").unwrap();
        let r = run(&args(&format!("{base} --config {cfg}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("sequence_collide.cfg"), "{}", r.err);
        let other = tmp("sequence_other.cfg");
        std::fs::write(
            &other,
            "head_sections = 0:2:2\ngantry_half_y_mm = 0\nmargin_mm = 0\n",
        )
        .unwrap();
        let r = run(
            &args(&format!(
                "{base} --config {cfg} --collision-settings {other} --collision-set cell_mm=0.5"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        // one part has nothing to hit, and the flags are checked
        let one = format!("check-sequence {model} --printer bambu-lab-a1");
        assert_eq!(run(&args(&one), None).code, 2);
        assert_eq!(
            run(&args(&format!("{base} --collision-set cell_mm=0.1")), None).code,
            1
        );
        assert_eq!(
            run(
                &args("check-sequence --printer bambu-lab-a1 --copies 2"),
                None
            )
            .code,
            2
        );
    }

    #[test]
    fn filaments_are_listed_and_checked_against_a_printer_and_a_nozzle() {
        let r = run(&args("filaments"), None);
        assert_eq!(r.code, 0, "{}", r.err);
        for id in [
            "generic-pla",
            "generic-petg",
            "generic-abs",
            "generic-asa",
            "generic-tpu",
            "generic-pa",
        ] {
            assert!(r.out.contains(id), "{id}");
        }
        assert!(r.out.contains("none has been tried on a machine"));
        let r = run(&args("filaments --printer bambu-lab-a1-mini"), None);
        assert_eq!(r.code, 0);
        assert!(
            r.out.contains("Generic ABS")
                && r.out.contains("NOT POSSIBLE")
                && r.out.contains("the limit of the printer is 80")
        );
        assert!(r
            .out
            .contains("on Bambu Lab A1 mini with a 0.4 mm nozzle: nozzle 210 C, bed 60 C"));
        assert!(r.out.contains("direct drive"));
        let r = run(&args("filaments --printer bambu-lab-a1 --nozzle 0.5"), None);
        assert!(r.out.contains("does not list a nozzle of 0.5"));
        assert_eq!(
            run(&args("filaments --nozzle x --printer bambu-lab-a1"), None).code,
            2
        );
        assert_eq!(run(&args("filaments extra"), None).code, 2);
        assert_eq!(run(&args("filaments --printer nope"), None).code, 1);
    }

    #[test]
    fn slice_holds_the_flow_to_what_the_maker_gives_for_the_filament_and_says_so() {
        let model = tmp("flow_cube.stl");
        std::fs::write(&model, write_mesh(&cube(10.0), Format::Stl, "").unwrap()).unwrap();
        for id in ["generic-tpu", "generic-pla", "generic-petg"] {
            let r = run(
                &args(&format!(
                    "slice {model} --printer bambu-lab-a1 --filament {id}"
                )),
                None,
            );
            assert_eq!(r.code, 0, "{id}: {}", r.err);
            let limit = crate::preflight::record(&format!("generic/{id}"))
                .and_then(|f| f.mm3s_limit())
                .filter(|l| *l >= 1.0);
            match limit {
                Some(l) => assert!(
                    r.out.contains(&format!("flow: held to {l} mm3/s")),
                    "{id}: {}",
                    r.out
                ),
                None => assert!(!r.out.contains("flow: held"), "{id}: {}", r.out),
            }
        }
    }

    #[test]
    fn slice_takes_the_temperatures_from_a_filament_and_refuses_a_pair_that_does_not_fit() {
        let model = tmp("filament_cube.stl");
        std::fs::write(&model, write_mesh(&cube(10.0), Format::Stl, "").unwrap()).unwrap();
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --filament generic-petg"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out
                .contains("filament Generic PETG: nozzle 235 C, bed 80 C, fan 40 %"),
            "{}",
            r.out
        );
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --filament generic-tpu"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains("note: it is soft"), "{}", r.out);
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1-mini --filament generic-abs"
            )),
            None,
        );
        assert_eq!(r.code, 1);
        assert!(
            r.err.contains("does not go with") && r.err.contains("bed"),
            "{}",
            r.err
        );
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --filament nope"
            )),
            None,
        );
        assert_eq!(r.code, 1);
        assert!(r.err.contains("no such filament"));
        // the nozzle is part of the check: a 0.6 nozzle needs wider lines than the default settings have
        let r = run(
            &args(&format!(
                "slice {model} --printer bambu-lab-a1 --filament generic-pla --nozzle 0.6"
            )),
            None,
        );
        assert_eq!(r.code, 1);
        assert!(r.err.contains("line_width_mm"), "{}", r.err);
        assert_eq!(
            run(
                &args(&format!(
                    "slice {model} --printer bambu-lab-a1 --filament generic-pla --nozzle big"
                )),
                None
            )
            .code,
            2
        );
        let _ = std::fs::remove_file(&model);
    }

    #[test]
    fn a_binary_gcode_with_a_wrong_checksum_ends_with_an_error_code() {
        // checksum type 1: every block is followed by four bytes, here not the right ones
        let mut f = b"GCDE".to_vec();
        f.extend_from_slice(&1u32.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&[1, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        f.extend_from_slice(&[0u8; 12]);
        let path = tmp("bad.bgcode");
        std::fs::write(&path, &f).unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 1, "{} {}", r.out, r.err);
        assert!(r.out.contains("WRONG"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_nozzle_too_cold_to_extrude_is_told_by_the_slice() {
        let model = tmp("cold.stl");
        std::fs::write(&model, write_mesh(&cube(10.0), Format::Stl, "").unwrap()).unwrap();
        let r = run(
            &args(&format!(
                "slice {model} --printer creality-k1c --set nozzle_c=0"
            )),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        let told = fill(Msg::ColdNozzle.tr(Lang::En), &["0"]);
        assert!(r.out.contains(&told), "{}", r.out);
        let _ = std::fs::remove_file(&model);
    }

    #[test]
    fn a_language_that_is_not_one_of_the_eight_is_refused() {
        let r = run(
            &args("fit nothing.stl --printer creality-k1c --lang xx"),
            None,
        );
        assert_ne!(r.code, 0);
        assert!(r.err.contains("en, es, de"), "{}", r.err);
    }

    #[test]
    fn the_painted_faces_are_not_written_over_by_the_job_that_reads_them() {
        let model = tmp("paint-model.stl");
        std::fs::write(&model, b"solid empty\nendsolid empty\n").unwrap();
        let paint = tmp("paint.txt");
        std::fs::write(&paint, "").unwrap();
        let r = run(
            &args(&format!(
                "slice {model} --printer creality-k1c --paint {paint} --save-settings {paint} --force"
            )),
            None,
        );
        assert!(
            r.err.contains("a file the job reads"),
            "{} {}",
            r.out,
            r.err
        );
        let _ = std::fs::remove_file(&model);
        let _ = std::fs::remove_file(&paint);
    }

    #[test]
    fn project_reads_the_header_of_binary_gcode_and_of_a_package_of_resin_layers() {
        // a binary G-code file: the header, one block of plain text metadata and one block of G-code
        let meta = b"printer_model=GENERIC\nestimated printing time (normal mode)=1h 1m 1s\n";
        let mut f = b"GCDE".to_vec();
        f.extend_from_slice(&1u32.to_le_bytes());
        f.extend_from_slice(&0u16.to_le_bytes());
        f.extend_from_slice(&[3, 0, 0, 0]);
        f.extend_from_slice(&(meta.len() as u32).to_le_bytes());
        f.extend_from_slice(&[0, 0]);
        f.extend_from_slice(meta);
        f.extend_from_slice(&[1, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        f.extend_from_slice(&[0u8; 8]);
        let path = tmp("a.bgcode");
        std::fs::write(&path, &f).unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 0, "{}", r.out);
        assert!(r.out.contains("binary G-code") && r.out.contains("3661 s"));
        assert!(r.out.contains("printer_model = GENERIC"));
        // cut short: a refusal with the file named
        std::fs::write(&path, &f[..30]).unwrap();
        assert_eq!(run(&args(&format!("project {path}")), None).code, 1);
        let _ = std::fs::remove_file(&path);
        // a package of layers
        let mut z = p3dp_formats::zip::Writer::new();
        z.add(
            "config.ini",
            b"expTime = 2\nexpTimeFirst = 30\nlayerHeight = 0.05\nnumFade = 0\nmaterialName = Test\n",
        )
        .unwrap();
        for i in 0..20 {
            z.add(&format!("m{i:05}.png"), b"x").unwrap();
        }
        let sl1 = tmp("a.sl1");
        std::fs::write(&sl1, z.finish()).unwrap();
        let r = run(
            &args(&format!("project {sl1} --bottom-layers 2 --lift 4")),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.out);
        assert!(r.out.contains("20 layers of 0.05 mm") && r.out.contains("material Test"));
        assert!(r.out.contains("with 2 bottom layers and a lift of 4 mm"));
        assert_eq!(
            run(&args(&format!("project {sl1} --lift far")), None).code,
            2
        );
        assert_eq!(
            run(&args(&format!("project {sl1} --bottom-layers x")), None).code,
            2
        );
        // with the power of the light, the doses are told and the limits are checked
        let r = run(&args(&format!("project {sl1} --light-power 3")), None);
        assert_eq!(r.code, 0, "{}", r.out);
        assert!(
            r.out.contains("light: 3 mW/cm2") && r.out.contains("90.0 at most"),
            "{}",
            r.out
        );
        let r = run(&args(&format!("project {sl1} --light-power 100")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("dose_mj_cm2"), "{}", r.err);
        assert_eq!(
            run(&args(&format!("project {sl1} --light-power strong")), None).code,
            2
        );
        // the same bytes under the name of a binary resin file are refused: they are not the start of one
        let ctb = tmp("a.ctb");
        std::fs::copy(&sl1, &ctb).unwrap();
        let r = run(&args(&format!("project {ctb}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("not that of a .ctb file"), "{}", r.err);
        let _ = std::fs::remove_file(&sl1);
        let _ = std::fs::remove_file(&ctb);
    }

    /// A `.ctb` of version `version` with one layer of 8 by 4 pixels (a single pixel, a run of 7 and a run of 24).
    fn small_ctb(version: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x70 + 36];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x12FD_0086);
        put(4, version);
        put(8, 80.0f32.to_bits());
        put(12, 40.0f32.to_bits());
        put(16, 100.0f32.to_bits());
        put(0x20, 0.05f32.to_bits());
        put(0x24, 2.0f32.to_bits());
        put(0x28, 30.0f32.to_bits());
        put(0x34, 8);
        put(0x38, 4);
        put(0x40, 0x70);
        put(0x44, 1);
        put(0x4C, 90);
        put(0x70 + 12, 0x70 + 36);
        put(0x70 + 16, 5);
        put(0x70, 0.05f32.to_bits());
        put(0x70 + 4, 2.0f32.to_bits());
        b.extend_from_slice(&[0x7F, 0xFF, 0x07, 0x80, 24]);
        b
    }

    #[test]
    fn a_binary_resin_file_gives_its_header_and_the_ones_not_read_say_version_or_type() {
        let path = tmp("small.ctb");
        std::fs::write(&path, small_ctb(2)).unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out
                .contains("a .ctb file (version 2), 1 layers of 0.05 mm, 8 by 4 pixels"),
            "{}",
            r.out
        );
        assert!(
            r.out.contains("a pixel of 10000.0 by 10000.0 micrometres")
                && r.out.contains("the file says the print takes 90 s")
                && r.out
                    .contains("the runs of 1 layers cover exactly the pixels")
                && r.out.contains("no layer was drawn"),
            "{}",
            r.out
        );
        assert!(!r.out.contains("NOT TESTED"), "{}", r.out);
        // version 3 is read with its warning, in the language asked for
        std::fs::write(&path, small_ctb(3)).unwrap();
        let r = run(&args(&format!("project {path} --lang en")), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("(version 3)") && r.out.contains("warning: NOT TESTED"),
            "{}",
            r.out
        );
        let r = run(&args(&format!("project {path} --lang es")), None);
        assert!(r.out.contains("warning: SIN COMPROBAR"), "{}", r.out);
        // a version that is not read says so, and keeps the exit code of a refusal
        std::fs::write(&path, small_ctb(4)).unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 1);
        assert!(
            r.err.contains("unsupported format (version)") && r.err.contains("version 4"),
            "{}",
            r.err
        );
        // a type that is not read
        let fdg = tmp("small.fdg");
        std::fs::write(&fdg, [0u8; 32]).unwrap();
        let r = run(&args(&format!("project {fdg}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("unsupported format (type)"), "{}", r.err);
        // a file cut short is damaged, not unsupported
        std::fs::write(&path, &small_ctb(2)[..100]).unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 1);
        assert!(!r.err.contains("unsupported"), "{}", r.err);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&fdg);
    }

    #[test]
    fn project_reads_a_package_and_refuses_what_is_not_one() {
        let own = tmp("project_own.3mf");
        std::fs::write(
            &own,
            write_mesh(&cube(10.0), Format::ThreeMf, "mine").unwrap(),
        )
        .unwrap();
        let r = run(&args(&format!("project {own}")), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("phoenix family") && r.out.contains("read only"),
            "{}",
            r.out
        );
        let junk = tmp("project_junk.3mf");
        std::fs::write(&junk, b"not a package").unwrap();
        assert_eq!(run(&args(&format!("project {junk}")), None).code, 1);
        assert_eq!(run(&args("project"), None).code, 2);
        assert_eq!(run(&args("project a b"), None).code, 2);
        assert_eq!(run(&args("project /no/such/file.3mf"), None).code, 1);
        for f in [&own, &junk] {
            let _ = std::fs::remove_file(f);
        }
    }

    /// The base64 text of a small PNG header (12 bytes: the signature and 1 2 3 4).
    const PNG_B64: &str = "iVBORw0KGgoBAgME";
    const PNG_BYTES: [u8; 12] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];

    fn gcode_with_thumbnail(name: &str) -> String {
        let path = tmp(name);
        let text = format!(
            "; generated by a test\n; thumbnail begin 16x16 16\n; {PNG_B64}\n; thumbnail end\nG28\nG1 X1 Y1 E1\n; filament used [g] = 3.5\n; estimated printing time (normal mode) = 2m 3s\n"
        );
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn project_reads_the_figures_and_thumbnails_of_plain_gcode_and_takes_the_thumbnail_out() {
        let path = gcode_with_thumbnail("t1.gcode");
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("plain G-code") && r.out.contains("filament_g = 3.50"),
            "{}",
            r.out
        );
        assert!(r.out.contains("seconds = 123"), "{}", r.out);
        assert!(
            r.out.contains("Thumbnail 1: 16 x 16 PNG, 12 bytes"),
            "{}",
            r.out
        );
        assert!(r.out.contains("read only"), "{}", r.out);
        // in another language
        let es = run(&args(&format!("project {path} --lang es")), None);
        assert!(
            es.out.contains("Miniatura 1: 16 x 16 PNG, 12 bytes"),
            "{}",
            es.out
        );
        // the thumbnail is taken out under a name that matches its format, and never over a file without --force
        let png = tmp("t1_out.png");
        let _ = std::fs::remove_file(&png);
        let r = run(&args(&format!("project {path} --thumbnail {png}")), None);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert_eq!(std::fs::read(&png).unwrap(), PNG_BYTES);
        let again = run(&args(&format!("project {path} --thumbnail {png}")), None);
        assert_eq!(again.code, 1);
        assert!(again.err.contains("use --force"), "{}", again.err);
        assert_eq!(
            run(
                &args(&format!("project {path} --thumbnail {png} --force")),
                None
            )
            .code,
            0
        );
        let wrong = tmp("t1_out.jpg");
        let w = run(&args(&format!("project {path} --thumbnail {wrong}")), None);
        assert_eq!(w.code, 1);
        assert!(
            w.err.contains("name the file with .png") && !std::path::Path::new(&wrong).exists(),
            "{}",
            w.err
        );
        for f in [&path, &png] {
            let _ = std::fs::remove_file(f);
        }
    }

    #[test]
    fn plain_gcode_with_nothing_in_its_comments_says_so_and_a_bad_thumbnail_is_a_warning() {
        let path = tmp("t2.gcode");
        std::fs::write(&path, "G28\nG1 X1 Y1 E1\n").unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 0);
        assert!(
            r.out.contains("no figures of the print and no thumbnail"),
            "{}",
            r.out
        );
        let none = run(
            &args(&format!("project {path} --thumbnail {}", tmp("t2_out.png"))),
            None,
        );
        assert_eq!(none.code, 1);
        assert!(
            none.err.contains("no thumbnail that can be taken out"),
            "{}",
            none.err
        );
        std::fs::write(
            &path,
            format!("; thumbnail begin 16x16 99\n; {PNG_B64}\n; thumbnail end\n"),
        )
        .unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert!(
            r.out.contains("warning: line 1") && r.out.contains("says 99"),
            "{}",
            r.out
        );
        // the limits of the settings file are honoured: a head of 1 KiB does not reach a thumbnail after 2 KiB of comments
        let far = format!(
            "{}; thumbnail begin 16x16 16\n; {PNG_B64}\n; thumbnail end\n",
            "; filler\n".repeat(400)
        );
        std::fs::write(&path, far).unwrap();
        let cfg = tmp("t2.cfg");
        std::fs::write(&cfg, "limit_gcode_head_kib = 1\n").unwrap();
        let near = run(&args(&format!("project {path} --config {cfg}")), None);
        assert!(!near.out.contains("Thumbnail 1"), "{}", near.out);
        let wide = run(&args(&format!("project {path}")), None);
        assert!(wide.out.contains("Thumbnail 1"), "{}", wide.out);
        for f in [&path, &cfg] {
            let _ = std::fs::remove_file(f);
        }
    }

    #[test]
    fn project_lists_the_thumbnails_of_binary_gcode_and_takes_the_largest_out() {
        let crc = p3dp_formats::crc32::crc32;
        let block = |kind: u16, params: &[u8], data: &[u8]| {
            let mut b = Vec::new();
            b.extend_from_slice(&kind.to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
            b.extend_from_slice(&(data.len() as u32).to_le_bytes());
            b.extend_from_slice(params);
            b.extend_from_slice(data);
            let c = crc(&b);
            b.extend_from_slice(&c.to_le_bytes());
            b
        };
        let mut f = b"GCDE".to_vec();
        f.extend_from_slice(&1u32.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&block(5, &[0, 0, 16, 0, 16, 0], &PNG_BYTES));
        let mut big = b"qoif".to_vec();
        big.extend_from_slice(&[7; 10]);
        f.extend_from_slice(&block(5, &[2, 0, 0, 1, 0, 1], &big));
        f.extend_from_slice(&block(1, &[0, 0], b"G28 G1"));
        let path = tmp("t3.bgcode");
        std::fs::write(&path, &f).unwrap();
        let r = run(&args(&format!("project {path}")), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("Thumbnail 1: 16 x 16 PNG, 12 bytes"),
            "{}",
            r.out
        );
        assert!(
            r.out.contains("Thumbnail 2: 256 x 256 QOI, 14 bytes"),
            "{}",
            r.out
        );
        // the largest is the QOI one: a .png name is refused, a .qoi name works
        let bad = tmp("t3_out.png");
        let w = run(&args(&format!("project {path} --thumbnail {bad}")), None);
        assert_eq!(w.code, 1);
        assert!(w.err.contains("name the file with .qoi"), "{}", w.err);
        let qoi = tmp("t3_out.qoi");
        let _ = std::fs::remove_file(&qoi);
        assert_eq!(
            run(&args(&format!("project {path} --thumbnail {qoi}")), None).code,
            0
        );
        assert_eq!(std::fs::read(&qoi).unwrap(), big);
        for f in [&path, &qoi] {
            let _ = std::fs::remove_file(f);
        }
    }

    #[test]
    fn slice_with_report_tells_the_material_the_time_and_the_layers_in_the_language_asked() {
        let model = write_cube("report_cube.stl", Format::Stl);
        let base = format!("slice {model} --printer prusa-mk4s --report");
        let r = run(&args(&base), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("Material: ") && r.out.contains("Cost of the filament: "),
            "{}",
            r.out
        );
        assert!(
            r.out.contains("Time: ") && r.out.contains("Layers under 5 s: "),
            "{}",
            r.out
        );
        assert!(
            r.out.contains("Slowest layers: ") && r.out.contains("Travel without printing: "),
            "{}",
            r.out
        );
        let without = run(&args(&format!("slice {model} --printer prusa-mk4s")), None);
        assert!(
            !without.out.contains("Material: "),
            "the report is asked for"
        );
        let es = run(&args(&format!("{base} --lang es")), None);
        assert!(
            es.out.contains("Coste del filamento: ") && es.out.contains("Capas más lentas: "),
            "{}",
            es.out
        );
        // the density of the chosen filament weighs the material: PETG is denser than the PLA of the default
        let grams = |text: &str| -> f64 {
            let l = text.lines().find(|l| l.starts_with("Material: ")).unwrap();
            l.rsplit(", ")
                .next()
                .unwrap()
                .trim_end_matches(" g")
                .parse()
                .unwrap()
        };
        let petg = run(&args(&format!("{base} --filament generic-petg")), None);
        assert_eq!(petg.code, 0, "{}{}", petg.out, petg.err);
        assert!(grams(&petg.out) > grams(&r.out) * 0.95);
        let _ = std::fs::remove_file(&model);
    }

    #[test]
    fn the_resins_are_listed_by_kind_for_a_resin_printer_and_with_what_a_part_takes() {
        let r = run(&args("resins"), None);
        assert_eq!(r.code, 0, "{}", r.err);
        for id in [
            "generic-standard",
            "generic-water-washable",
            "generic-tough",
            "generic-flexible",
            "generic-castable",
            "generic-clear",
            "generic-high-detail",
        ] {
            assert!(r.out.contains(id), "{id}");
        }
        assert!(
            r.out.contains("7 resins") && r.out.contains("none has been tried on a machine"),
            "{}",
            r.out
        );
        let tough = run(&args("resins --kind tough"), None);
        assert!(
            tough.out.contains("1 resins") && !tough.out.contains("generic-clear"),
            "{}",
            tough.out
        );
        assert_eq!(run(&args("resins --kind jelly"), None).code, 2);
        assert_eq!(run(&args("resins --part-ml -3"), None).code, 2);
        assert_eq!(run(&args("resins extra"), None).code, 2);
        let part = run(&args("resins --kind standard --part-ml 10"), None);
        assert!(
            part.out
                .contains("Resin: 10.00 ml in the part, 12.00 ml with the waste"),
            "{}",
            part.out
        );
        // a filament printer takes no resin
        let fdm = run(&args("resins --printer bambu-lab-a1"), None);
        assert_eq!(fdm.code, 1);
        assert!(fdm.err.contains("takes no resin"), "{}", fdm.err);
        let cat = p3dp_profiles::Catalog::builtin().unwrap();
        let msla = cat.technology(Technology::Msla)[0].id.clone();
        let ok = run(&args(&format!("resins --printer {msla}")), None);
        assert_eq!(ok.code, 0, "{}", ok.err);
    }

    #[test]
    fn check_profile_edits_a_copy_tells_what_changed_and_saves_it_as_a_profile_file() {
        // the owner of a Bambu Lab A1 mini raises the bed limit by hand, past the 80 C of the maker
        let r = run(
            &args("check-profile bambu-lab-a1-mini --set bed_max_c=100"),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains("changed: bed_max_c: 80 -> 100"), "{}", r.out);
        assert!(
            r.out.contains("changed: limit_source: maker -> owner"),
            "{}",
            r.out
        );
        assert!(
            r.out.contains("note: bed_max_c raised from 80 C to 100 C"),
            "{}",
            r.out
        );
        assert!(r.out.contains("above what the maker states"), "{}", r.out);
        assert!(r.out.contains("Bed: 100 C"), "{}", r.out);
        let pt = run(
            &args("check-profile bambu-lab-a1-mini --set bed_max_c=100 --lang pt"),
            None,
        );
        assert!(
            pt.out.contains("aumentado de 80 C para 100 C"),
            "{}",
            pt.out
        );
        // a mistake names the key and changes nothing
        for (set, want, code) in [
            ("colour=red", "colour", 1),
            ("id=other", "id", 1),
            ("bed_max_c=999", "bed_max_c", 1),
            ("bed_max_c", "key=value", 2),
        ] {
            let e = run(
                &args(&format!("check-profile bambu-lab-a1-mini --set {set}")),
                None,
            );
            assert_eq!(e.code, code, "{set}: {}{}", e.out, e.err);
            assert!(e.err.contains(want), "{set}: {}", e.err);
        }
        // saved, read back by the same command, and not over a file without --force
        let file = tmp("edited_a1_mini.cfg");
        let _ = std::fs::remove_file(&file);
        let s = run(&args(&format!("check-profile bambu-lab-a1-mini --set bed_max_c=100;nozzle_max_c=290 --save {file}")), None);
        assert_eq!(s.code, 0, "{}{}", s.out, s.err);
        assert!(
            s.out.contains("saved: ") && s.out.contains("changed: nozzle_max_c: 300 -> 290"),
            "{}",
            s.out
        );
        let back = run(&args(&format!("check-profile --file {file}")), None);
        assert_eq!(back.code, 0, "{}{}", back.out, back.err);
        assert!(
            back.out.contains("Bed: 100 C") && back.out.contains("Nozzle: 290 C"),
            "{}",
            back.out
        );
        let again = run(
            &args(&format!("check-profile bambu-lab-a1-mini --save {file}")),
            None,
        );
        assert_eq!(again.code, 1);
        assert!(again.err.contains("use --force"), "{}", again.err);
        assert_eq!(
            run(
                &args(&format!(
                    "check-profile bambu-lab-a1-mini --save {file} --force"
                )),
                None
            )
            .code,
            0
        );
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn fit_tells_whether_a_job_keeps_to_the_machine_in_the_language_asked() {
        let model = format!("{}/examples/cube-20mm.stl", env!("CARGO_MANIFEST_DIR"));
        let args = |extra: &[&str]| {
            let mut v = vec!["fit".to_string(), model.clone()];
            v.extend(extra.iter().map(|s| s.to_string()));
            v
        };
        let ok = run(
            &args(&["--printer", "bambu-lab-a1", "--process", "fine"]),
            None,
        );
        assert_eq!(ok.code, 0, "{}{}", ok.out, ok.err);
        assert!(
            ok.out.contains("It fits") && ok.out.contains("28 mm3/s"),
            "{}",
            ok.out
        );
        let es = run(&args(&["--printer", "bambu-lab-p1s", "--lang", "es"]), None);
        assert!(
            es.out.contains("Cabe") && es.out.contains("filament_diameter_mm"),
            "{}",
            es.out
        );
        let unknown = run(&args(&["--printer", "prusa-mk4s"]), None);
        assert_eq!(unknown.code, 0, "{}", unknown.err);
        assert!(unknown.out.contains("are not checked"), "{}", unknown.out);
        assert_eq!(run(&args(&[]), None).code, 2);
        assert_eq!(
            run(
                &args(&["--printer", "bambu-lab-a1", "--process", "best"]),
                None
            )
            .code,
            2
        );
    }

    #[test]
    fn the_map_of_the_bed_is_told_and_judged_by_the_command_mesh() {
        let flat = "[bed_mesh default]\npoints =\n  0.01, 0.02, 0.01\n  0.00, 0.01, 0.02\n  0.01, 0.00, 0.01\n";
        let path = tmp("m.cfg");
        std::fs::write(&path, flat).unwrap();
        let r = run(&args(&format!("mesh {path}")), None);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(r.out.contains("3 rows by 3 columns") && r.out.contains("range 0.020 mm"));
        // a limit that is tighter than the bed is a warning, and a failure with --strict
        let r = run(&args(&format!("mesh {path} --max-range 0.01")), None);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(
            r.out.contains("warning: the bed varies by") && r.out.contains("1 warning(s)"),
            "{}",
            r.out
        );
        assert!(r.err.is_empty(), "{}", r.err);
        let r = run(
            &args(&format!("mesh {path} --max-range 0.01 --strict")),
            None,
        );
        assert_eq!(r.code, 1, "{}", r.out);
        assert!(
            r.out.contains("varies by") && !r.out.contains("warning:"),
            "{}",
            r.out
        );
        assert!(r.err.contains("1 problem(s) with the bed"), "{}", r.err);
        // a bad figure and a text that holds no map
        assert_eq!(
            run(&args(&format!("mesh {path} --max-step far")), None).code,
            2
        );
        assert_eq!(run(&args("mesh"), None).code, 2);
        std::fs::write(&path, "G28\n").unwrap();
        let r = run(&args(&format!("mesh {path}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("no map of the bed"), "{}", r.err);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_limits_of_the_bed_come_from_the_settings_and_from_the_printer_and_the_flags_win() {
        // a bed that varies by 0.02 mm and steps by at most 0.02 mm
        let flat = "[bed_mesh default]\npoints =\n  0.01, 0.02, 0.01\n  0.00, 0.01, 0.02\n  0.01, 0.00, 0.01\n";
        let path = tmp("m2.cfg");
        std::fs::write(&path, flat).unwrap();
        let settings = tmp("m2_settings.cfg");
        std::fs::write(
            &settings,
            "default_printer = mine\nmesh_max_range_mm = 0.5\nmesh_max_step_mm = 0.4\nmesh_limits_mine = 0.01, 0.3\nmesh_limits_other = 5, 5\n",
        )
        .unwrap();
        // the printer that the settings choose has its own limits: a range of 0.01 mm is past by this bed
        let r = run(&args(&format!("mesh {path} --config {settings}")), None);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(
            r.out.contains("warning: the bed varies by")
                && r.out
                    .contains("limits: range 0.01 mm, step 0.3 mm (set for the printer mine)"),
            "{}",
            r.out
        );
        // another printer has loose limits, and one with none takes the figures of the file
        let r = run(
            &args(&format!("mesh {path} --config {settings} --printer other")),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(
            !r.out.contains("warning:")
                && r.out
                    .contains("limits: range 5 mm, step 5 mm (set for the printer other)"),
            "{}",
            r.out
        );
        let r = run(
            &args(&format!(
                "mesh {path} --config {settings} --printer none-set"
            )),
            None,
        );
        assert!(
            r.out.contains("limits: range 0.5 mm, step 0.4 mm\n"),
            "{}",
            r.out
        );
        // a flag wins over the printer
        let r = run(
            &args(&format!("mesh {path} --config {settings} --max-range 5")),
            None,
        );
        assert!(
            !r.out.contains("warning:")
                && r.out
                    .contains("limits: range 5 mm, step 0.3 mm (set for the printer mine)"),
            "{}",
            r.out
        );
        // the settings can make the failure strict, and a bad printer id or file is a mistake
        std::fs::write(&settings, "mesh_max_step_mm = 0.001\nmesh_strict = on\n").unwrap();
        let r = run(&args(&format!("mesh {path} --config {settings}")), None);
        assert_eq!(r.code, 1, "{}", r.out);
        assert!(
            r.out.contains(", strict") && r.err.contains("problem(s)"),
            "{}{}",
            r.out,
            r.err
        );
        assert_eq!(
            run(&args(&format!("mesh {path} --printer Bad_Id")), None).code,
            2
        );
        std::fs::write(&settings, "mesh_limits_x = 1\n").unwrap();
        let r = run(&args(&format!("mesh {path} --config {settings}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("two values"), "{}", r.err);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&settings);
    }

    #[test]
    fn binary_g_code_is_unpacked_to_be_checked_and_to_be_written_out() {
        let text = b"G28\nM104 S999\n";
        let mut f = b"GCDE".to_vec();
        f.extend_from_slice(&1u32.to_le_bytes());
        f.extend_from_slice(&0u16.to_le_bytes());
        f.extend_from_slice(&[1, 0, 0, 0]);
        f.extend_from_slice(&(text.len() as u32).to_le_bytes());
        f.extend_from_slice(&[0, 0]);
        f.extend_from_slice(text);
        let path = tmp("u.bgcode");
        std::fs::write(&path, &f).unwrap();
        let r = run(
            &args(&format!("check-profile bambu-lab-a1 --gcode {path}")),
            None,
        );
        assert_eq!(r.code, 1, "{}{}", r.out, r.err);
        assert!(r.out.contains("line 2"), "{}", r.out);
        let out_path = tmp("u.gcode");
        let _ = std::fs::remove_file(&out_path);
        let r = run(
            &args(&format!("project {path} --extract-gcode {out_path}")),
            None,
        );
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(r.out.contains("2 lines"), "{}", r.out);
        assert_eq!(
            std::fs::read_to_string(&out_path).unwrap(),
            "G28\nM104 S999\n"
        );
        // it does not replace a file without being asked
        assert_eq!(
            run(
                &args(&format!("project {path} --extract-gcode {out_path}")),
                None
            )
            .code,
            1
        );
        // a file that is cut short is refused with the reason
        std::fs::write(&path, &f[..f.len() - 3]).unwrap();
        assert_eq!(
            run(
                &args(&format!("check-profile bambu-lab-a1 --gcode {path}")),
                None
            )
            .code,
            1
        );
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&out_path);
    }

    #[test]
    fn slice_writes_the_package_of_a_bambu_printer_and_project_checks_and_opens_it() {
        let dir = std::env::temp_dir().join(format!("p3dp-package-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let model = format!("{}/examples/cube-20mm.stl", env!("CARGO_MANIFEST_DIR"));
        let at = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let go = |v: &[&str]| run(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None);
        let pack = at("cube.gcode.3mf");
        let r = go(&["slice", &model, "--printer", "bambu-lab-a1", "--out", &pack]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(r.out.contains("no printer has been given one"), "{}", r.out);
        let (gcode, picture) = (at("plate.gcode"), at("plate.png"));
        let r = go(&[
            "project",
            &pack,
            "--extract-gcode",
            &gcode,
            "--thumbnail",
            &picture,
        ]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out
                .contains("the checksum of Metadata/plate_1.gcode agrees"),
            "{}",
            r.out
        );
        let text = std::fs::read_to_string(&gcode).unwrap();
        assert!(text.contains("; layer_num: 99"), "{} lines", text.len());
        assert!(std::fs::read(&picture).unwrap().starts_with(&[0x89, b'P']));
        let r = go(&["check-profile", "bambu-lab-a1", "--gcode", &pack]);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);

        // a loose file for the same printer is written and told; the wrong names and printers are refused
        let loose = go(&[
            "slice",
            &model,
            "--printer",
            "bambu-lab-a1",
            "--out",
            &at("cube.gcode"),
        ]);
        assert!(loose.out.contains(".gcode.3mf"), "{}", loose.out);
        for (printer, name) in [
            ("bambu-lab-a1", "cube.3mf"),
            ("creality-k1c", "other.gcode.3mf"),
        ] {
            let r = go(&["slice", &model, "--printer", printer, "--out", &at(name)]);
            assert_eq!(r.code, 1, "{printer} {name}: {}", r.out);
            assert!(!std::path::Path::new(&at(name)).exists());
        }
        assert_eq!(
            go(&["project", &gcode, "--extract-gcode", &at("x.gcode")]).code,
            2
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slice_turns_scales_copies_and_saves_the_settings_it_used() {
        let dir = std::env::temp_dir().join(format!("p3dp-bed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let model = format!("{}/examples/cube-20mm.stl", env!("CARGO_MANIFEST_DIR"));
        let at = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let go = |command: &str, extra: &[&str]| {
            let mut v = vec![
                command.to_string(),
                model.clone(),
                "--printer".to_string(),
                "bambu-lab-a1".to_string(),
            ];
            v.extend(extra.iter().map(|s| s.to_string()));
            run(&v, None)
        };
        let one = go("slice", &[]);
        assert!(one.out.contains("100 layers, 20.0 mm high"), "{}", one.out);
        let half = go("slice", &["--scale", "50"]);
        assert!(half.out.contains("50 layers, 10.0 mm high"), "{}", half.out);
        let straight = go("fit", &[]);
        let turned = go("fit", &["--turn", "45"]);
        assert_eq!(turned.code, 0, "{}{}", turned.out, turned.err);
        assert_ne!(turned.out, straight.out, "a turned cube takes more room");

        let saved = at("used.cfg");
        let four = go(
            "slice",
            &[
                "--copies",
                "4",
                "--set",
                "layer_height_mm=0.25; perimeters=3",
                "--out",
                &at("four.gcode"),
                "--save-settings",
                &saved,
            ],
        );
        assert_eq!(four.code, 0, "{}", four.err);
        let layers = |o: &str| {
            o.split(" layers")
                .next()
                .and_then(|s| s.rsplit(' ').next())
                .and_then(|n| n.parse::<u32>().ok())
        };
        let count = layers(&four.out);
        assert!(count.is_some_and(|n| n < 100), "{}", four.out);
        let text = std::fs::read_to_string(&saved).unwrap();
        assert!(text.contains("layer_height_mm = 0.25") && text.contains("perimeters = 3"));
        let again = go("slice", &["--settings", &saved]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(layers(&again.out), count, "{}", again.out);

        // too many copies leave nothing out, and the mistakes are told
        let r = go("slice", &["--copies", "9", "--scale", "500"]);
        assert_eq!(r.code, 1, "{}", r.out);
        for wrong in [
            ["--copies", "0"],
            ["--copies", "many"],
            ["--turn", "inf"],
            ["--scale", "0"],
        ] {
            assert_eq!(go("slice", &wrong).code, 2, "{wrong:?}");
        }
        assert_eq!(go("slice", &["--set", "layer_height_mm"]).code, 2);
        assert_eq!(go("slice", &["--set", "no_such_key=1"]).code, 1);
        // a file the job reads is never written over, even when forced
        let start = at("mine.gcode");
        std::fs::write(&start, "G1 X5 Y5 F3000\n").unwrap();
        let r = go(
            "slice",
            &["--start-gcode", &start, "--out", &start, "--force"],
        );
        assert_eq!(r.code, 1);
        assert_eq!(std::fs::read_to_string(&start).unwrap(), "G1 X5 Y5 F3000\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fit_checks_your_blocks_without_slicing_and_the_filament_lines_follow_the_language() {
        let dir = std::env::temp_dir().join(format!("p3dp-fit-blocks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let model = format!("{}/examples/cube-20mm.stl", env!("CARGO_MANIFEST_DIR"));
        let start = format!(
            "{}/examples/start-prime-line.gcode",
            env!("CARGO_MANIFEST_DIR")
        );
        let bad = dir.join("hot.gcode").to_string_lossy().into_owned();
        std::fs::write(&bad, "M104 S999\n").unwrap();
        let go = |extra: &[&str]| {
            let mut v = vec![
                "fit".to_string(),
                model.clone(),
                "--printer".to_string(),
                "bambu-lab-a1".to_string(),
            ];
            v.extend(extra.iter().map(|s| s.to_string()));
            run(&v, None)
        };
        let ok = go(&["--start-gcode", &start]);
        assert_eq!(ok.code, 0, "{}{}", ok.out, ok.err);
        assert!(ok.out.contains("every line is allowed"), "{}", ok.out);
        let no = go(&["--end-gcode", &bad]);
        assert_eq!(no.code, 1);
        assert!(no.out.contains("end G-code, line 1"), "{}", no.out);
        let es = go(&["--filament", "generic-petg", "--lang", "es"]);
        assert!(
            es.out.contains("filamento Generic PETG: boquilla 235 C"),
            "{}",
            es.out
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slice_takes_a_process_and_your_own_start_and_end_or_refuses_them_whole() {
        let dir = std::env::temp_dir().join(format!("p3dp-user-gcode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let model = format!("{}/examples/cube-20mm.stl", env!("CARGO_MANIFEST_DIR"));
        let start = format!(
            "{}/examples/start-prime-line.gcode",
            env!("CARGO_MANIFEST_DIR")
        );
        let end = format!("{}/examples/end-park.gcode", env!("CARGO_MANIFEST_DIR"));
        let out = dir.join("cube.gcode").to_string_lossy().into_owned();
        let run_with = |start: &str, printer: &str| {
            let v = [
                "slice",
                model.as_str(),
                "--printer",
                printer,
                "--process",
                "draft",
                "--start-gcode",
                start,
                "--end-gcode",
                end.as_str(),
                "--out",
                out.as_str(),
                "--force",
            ];
            run(&v.map(String::from), None)
        };
        for printer in ["bambu-lab-a1", "creality-ender-3-v3-se", "creality-k1c"] {
            let r = run_with(&start, printer);
            assert_eq!(r.code, 0, "{printer}: {}", r.err);
            let text = std::fs::read_to_string(&out).unwrap();
            let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{printer}: {s}"));
            assert!(at("; your start G-code") < at("TYPE:"));
            assert!(at("TYPE:") < at("; your end G-code"));
            assert!(text.contains("layers: ") && text.contains("of 0.24 mm"));
        }
        let bad = dir.join("bad.gcode");
        std::fs::write(&bad, "G28\nM104 S999\n").unwrap();
        let _ = std::fs::remove_file(&out);
        let r = run_with(&bad.to_string_lossy(), "bambu-lab-a1");
        assert_eq!(r.code, 1);
        assert!(r.err.contains("start G-code, line 2"), "{}", r.err);
        assert!(!std::path::Path::new(&out).exists(), "nothing is written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_made_up_print_is_shown_in_the_five_panels_in_every_language_and_only_read() {
        let r = run(
            &args("bambu-state --simulate --steps 10 --upto 6 --lang en"),
            None,
        );
        assert_eq!(r.code, 0, "{}", r.err);
        for want in [
            "Read only: ",
            "6 messages read",
            "Bambu: status",
            "  Source: simulator",
            "  State: Printing",
            "  File: simulated_part",
            "Bambu: temperatures",
            "  Nozzle diameter: 0.4 mm",
            "Bambu: print",
            "  Progress: 50 %",
            "  Layer 100 of 200",
            "  Time left: 45 min",
            "Bambu: AMS",
            "  Slot 1: PLA, #FFFFFFFF, 90 % left, in use",
            "  Slot 3: empty",
            "Bambu: errors",
            "  HMS_0C00_0300_0003_0001 (common)",
        ] {
            assert!(r.out.contains(want), "{want}\n{}", r.out);
        }
        // a note of the program starts with `warning:`; the plain words of a code of the printer say "a warning" too
        assert!(!r.out.contains("warning:"), "{}", r.out);
        // the same print in the other languages
        for (lang, want) in [
            ("es", "  Capa 100 de 200"),
            ("de", "  Schicht 100 von 200"),
            ("fr", "  Couche 100 sur 200"),
            ("it", "  Strato 100 di 200"),
            ("ja", "  レイヤー 100 / 200"),
            ("zh", "  第 100 层，共 200 层"),
            ("pt", "  Camada 100 de 200"),
        ] {
            let r = run(
                &args(&format!(
                    "bambu-state --simulate --steps 10 --upto 6 --lang {lang}"
                )),
                None,
            );
            assert_eq!(r.code, 0, "{lang}: {}", r.err);
            assert!(r.out.contains(want), "{lang}: {}", r.out);
        }
        // the whole print ends finished and without errors, and the same seed gives the same text
        let all = run(&args("bambu-state --simulate --lang en"), None);
        assert_eq!(all.code, 0, "{}", all.err);
        assert!(all.out.contains("21 messages read"), "{}", all.out);
        assert!(all.out.contains("  State: Finished"), "{}", all.out);
        assert!(all.out.contains("  No errors reported."), "{}", all.out);
        assert_eq!(all, run(&args("bambu-state --simulate --lang en"), None));
        assert_ne!(
            all.out,
            run(&args("bambu-state --simulate --seed 9 --lang en"), None).out
        );
    }

    #[test]
    fn a_capture_file_is_read_and_what_could_not_be_read_is_told_and_counted() {
        let file = tmp("bambu-capture.jsonl");
        std::fs::write(
            &file,
            concat!(
                "{\"print\":{\"gcode_state\":\"RUNNING\",\"mc_percent\":30,\"nozzle_temper\":9999,\"layer_num\":7}}\n",
                "this line is not a message\n",
                "{\"print\":{\"mc_percent\":31,\"hms\":[{\"attr\":16777472,\"code\":131073}]}}\n",
            ),
        )
        .unwrap();
        let r = run(&args(&format!("bambu-state {file} --lang en")), None);
        assert_eq!(r.code, 0, "{}", r.err);
        assert!(
            r.out.contains("3 messages read, 1 could not be read"),
            "{}",
            r.out
        );
        assert!(r.out.contains("  Source: capture of messages"), "{}", r.out);
        assert!(r.out.contains("  Progress: 31 %"), "{}", r.out);
        assert!(r.out.contains("  Layer 7"), "{}", r.out);
        assert!(
            r.out.contains("  HMS_0100_0100_0002_0001 (serious)"),
            "{}",
            r.out
        );
        // the temperature that was out of range was dropped, not cut down
        assert!(!r.out.contains("9999"), "{}", r.out);
        assert!(
            r.out.contains("warning: message 2: bambu-report-not-json"),
            "{}",
            r.out
        );
        assert!(
            r.out
                .contains("warning: 1 fields were out of range or of the wrong kind"),
            "{}",
            r.out
        );
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_state_command_refuses_what_it_cannot_read_and_what_it_was_not_asked() {
        let help = run(&args("help"), None);
        assert!(help.out.contains("phoenix-3dp bambu-state FILE|--simulate"));
        for (line, code) in [
            ("bambu-state", 2),
            ("bambu-state a.json b.json", 2),
            ("bambu-state a.json --simulate", 2),
            ("bambu-state --simulate --steps 0", 2),
            ("bambu-state --simulate --steps 1001", 2),
            ("bambu-state --simulate --steps many", 2),
            ("bambu-state --simulate --seed -1", 2),
            ("bambu-state --simulate --upto x", 2),
            ("bambu-state a.json --steps 5", 2),
            ("bambu-state a.json --seed 5", 2),
            ("bambu-state --simulate --flag", 2),
            ("bambu-state this-file-does-not-exist.json", 1),
            ("bambu-state --simulate --upto 0", 1),
        ] {
            let r = run(&args(line), None);
            assert_eq!(r.code, code, "{line}: {}{}", r.out, r.err);
            assert!(r.out.is_empty(), "{line}");
        }
        let empty = tmp("bambu-empty.json");
        std::fs::write(&empty, "[]").unwrap();
        let r = run(&args(&format!("bambu-state {empty}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("bambu-capture-empty"), "{}", r.err);
        let junk = tmp("bambu-junk.json");
        std::fs::write(&junk, "garbage\n[1]\n").unwrap();
        let r = run(&args(&format!("bambu-state {junk}")), None);
        assert_eq!(r.code, 1);
        assert!(r
            .err
            .contains("no report with a state was found in 2 messages"));
        assert!(
            r.err.contains("message 1: bambu-report-not-json"),
            "{}",
            r.err
        );
        let binary = tmp("bambu-binary.json");
        std::fs::write(&binary, [0xffu8, 0xfe, 0x00]).unwrap();
        let r = run(&args(&format!("bambu-state {binary}")), None);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("the file is not text"), "{}", r.err);
        for f in [empty, junk, binary] {
            let _ = std::fs::remove_file(f);
        }
    }
}
