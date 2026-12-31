// =============================================================================
// EH3D-PHOENIX-3DP - src/bambu_directcli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `bambu-direct`: the direct link to a Bambu Lab printer from the command line. It reads the state, keeps or forgets the access code and the certificate, and sends one
//! order. An order that heats, moves, pushes filament or starts a job needs its switch in the settings file and `--yes`.

use crate::bambu_direct::{
    forget_code, keep_code, order_refusal_text, refusal_text, send_once, stored_code,
    upload_refusal_text, with_line, Connectors, DirectConfig, Problem, CODE_ENV,
};
use crate::bambu_view;
use crate::bambu_words::D;
use crate::cli::Outcome;
use crate::config::AppConfig;
use crate::i18n::{fill, Lang};
use eh3d_serverclient::keychain::Vault;
use p3dp_core::{Limits, Secret};
use p3dp_formats::gcode3mf;
use p3dp_link::bambu_camera::{self, MAX_PICTURES};
use p3dp_link::bambu_feed::Evidence;
use p3dp_link::bambu_ftps;
use p3dp_link::bambu_orders::{check, check_upload, Axis, Group, Order, Refusal};
use p3dp_link::bambu_report::BambuState;
use p3dp_link::bambu_session::{shown_fingerprint, BambuSession, Trust};
use p3dp_link::JobState;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// The words of the command, for the help.
pub const USAGE: &str = "phoenix-3dp bambu-direct status|fingerprint|set-code|forget-code|forget-certificate --config FILE [--lang CODE]
  phoenix-3dp bambu-direct stop|pause|resume|home|light on|off|move X|Y|Z MM|extrude MM|nozzle C|bed C|fan PERCENT|start PATH|start-project NAME [PLATE] --config FILE [--yes]
  phoenix-3dp bambu-direct upload FILE.3mf|FILE.gcode --config FILE [--yes]
  phoenix-3dp bambu-direct files|fetch NAME.3mf|NAME.gcode FILE --config FILE [--yes]
  phoenix-3dp bambu-direct camera PICTURE.jpg [COUNT] --config FILE";

/// A file that was written to the printer: its name there, what to tell the person and the bytes that were sent.
pub(crate) struct Sent {
    pub name: String,
    pub told: String,
    pub data: Vec<u8>,
    /// Whether it is a package that prints with more than one filament.
    pub several: bool,
}

/// Uploads a file of this computer to the storage of the printer: with its switch on, with `--yes` (the window asks its own question), with a pinned certificate, a file under the
/// limit that is what its name says, and a printer that is not printing. The command line and the window go through this same gate.
pub(crate) fn upload_file(
    bambu: &DirectConfig,
    path: &str,
    yes: bool,
    code: Option<Secret>,
    connectors: &Connectors,
    lang: Lang,
) -> Result<Sent, Outcome> {
    let name = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    if !bambu.switches.allows(Group::Upload) {
        return Err(failed(
            1,
            refusal_text(&Refusal::SwitchedOff(Group::Upload), lang),
        ));
    }
    if !yes {
        return Err(failed(2, fill(D::NeedsYesUpload.tr(lang), &[&name])));
    }
    let limits = bambu.upload_limits();
    // what is wrong with the file is found before the network and before the whole file is read
    let meta = match std::fs::metadata(path) {
        Ok(m) if m.is_file() => m,
        Ok(_) => return Err(failed(1, upload_refusal_text(&Refusal::BadFile, lang))),
        Err(e) => return Err(failed(1, format!("{path}: {e}"))),
    };
    if meta.len() > limits.max_bytes {
        return Err(failed(
            1,
            upload_refusal_text(
                &Refusal::TooBig {
                    max_bytes: limits.max_bytes,
                },
                lang,
            ),
        ));
    }
    let mut data = Vec::new();
    let read =
        std::fs::File::open(path).and_then(|f| f.take(limits.max_bytes + 1).read_to_end(&mut data));
    if let Err(e) = read {
        return Err(failed(1, format!("{path}: {e}")));
    }
    let head = &data[..data.len().min(4)];
    // the same gate as the window uses, first with an idle state to look at the file alone, so that a file that is wrong opens no connection
    let mut idle = BambuState::new();
    idle.state = Some(JobState::Idle);
    if let Err(r) = check_upload(
        &name,
        data.len() as u64,
        head,
        &bambu.switches,
        &bambu.limits,
        &idle,
    ) {
        return Err(failed(1, upload_refusal_text(&r, lang)));
    }
    let target = match bambu.upload_target(code) {
        Ok(t) => t,
        Err(p) => return Err(failed(1, p.text(lang))),
    };
    let mut session_target = match bambu.target(Some(target.password.clone())) {
        Ok(t) => t,
        Err(p) => return Err(failed(1, p.text(lang))),
    };
    // the certificate is the pinned one for both connections
    session_target.trust = Trust::Pinned(target.fingerprint);
    let mut session = match BambuSession::open(&mut *connectors(), &session_target) {
        Ok(s) => s,
        Err(e) => return Err(failed(1, Problem::from_open(&e).text(lang))),
    };
    let patience = Duration::from_secs(bambu.timeout_s);
    let state_known = session.wait_for_state(patience).is_ok();
    let verdict = if state_known {
        check_upload(
            &name,
            data.len() as u64,
            head,
            &bambu.switches,
            &bambu.limits,
            session.state(),
        )
    } else {
        Err(Refusal::UnknownState)
    };
    session.close();
    if let Err(r) = verdict {
        return Err(failed(1, upload_refusal_text(&r, lang)));
    }
    match bambu_ftps::upload(&mut *connectors(), &target, &name, &data, &limits) {
        Ok(report) => {
            let mut told = fill(
                D::UploadDone.tr(lang),
                &[&report.name, &report.bytes.to_string()],
            );
            // the order that starts a project from here names no spool: the printer would take all of it from the external one
            let several = report.name.to_ascii_lowercase().ends_with(".3mf")
                && gcode3mf::filament_count(&data, &Limits::default()).is_ok_and(|n| n > 1);
            if several {
                told.push('\n');
                told.push_str(D::SeveralFilaments.tr(lang));
            }
            Ok(Sent {
                told,
                name: report.name,
                data,
                several,
            })
        }
        Err(e) => Err(failed(
            1,
            fill(
                D::UploadFailed.tr(lang),
                &[bambu_ftps::error_code(&e), &e.to_string()],
            ),
        )),
    }
}

/// The gate of reading the storage of the printer (`files` and `fetch`): the switch `bambu_allow_files_read` and the yes of the person (the window asks its own question). It is
/// checked before the network is touched.
pub(crate) fn files_gate(
    bambu: &DirectConfig,
    what: &str,
    yes: bool,
    lang: Lang,
) -> Result<(), Outcome> {
    if !bambu.files_read {
        return Err(failed(1, D::FilesSwitchedOff.tr(lang).to_string()));
    }
    if !yes {
        return Err(failed(2, fill(D::NeedsYesFiles.tr(lang), &[what])));
    }
    Ok(())
}

/// `files`: the names and sizes of the `.3mf` and `.gcode` files on the printer. Only reads; nothing is written to the printer.
fn list_files(
    bambu: &DirectConfig,
    yes: bool,
    code: Option<Secret>,
    connectors: &Connectors,
    lang: Lang,
) -> Outcome {
    if let Err(o) = files_gate(bambu, "files", yes, lang) {
        return o;
    }
    let target = match bambu.upload_target(code) {
        Ok(t) => t,
        Err(p) => return failed(1, p.text(lang)),
    };
    match bambu_ftps::list(&mut *connectors(), &target, &bambu.read_limits()) {
        Ok(list) => {
            let mut out = fill(
                D::FilesListed.tr(lang),
                &[&list.files.len().to_string(), &list.skipped.to_string()],
            );
            out.push('\n');
            for f in &list.files {
                out.push_str(&format!("{}\t{}\n", f.name, f.bytes));
            }
            done(out)
        }
        Err(e) => failed(
            1,
            fill(
                D::FilesFailed.tr(lang),
                &[bambu_ftps::error_code(&e), &e.to_string()],
            ),
        ),
    }
}

/// `fetch NAME FILE`: one file of the printer into a file of this computer that did not exist (a file is never written over). Only reads; nothing is written to the printer.
fn fetch_file(
    bambu: &DirectConfig,
    words: &[String],
    yes: bool,
    code: Option<Secret>,
    connectors: &Connectors,
    lang: Lang,
) -> Outcome {
    let (name, path) = (&words[0], Path::new(&words[1]));
    if let Err(o) = files_gate(bambu, name, yes, lang) {
        return o;
    }
    if path.exists() {
        return failed(
            1,
            format!(
                "{}: the file exists and is never written over",
                path.display()
            ),
        );
    }
    let target = match bambu.upload_target(code) {
        Ok(t) => t,
        Err(p) => return failed(1, p.text(lang)),
    };
    match bambu_ftps::download(&mut *connectors(), &target, name, &bambu.read_limits()) {
        Ok((data, report)) => {
            let written = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .and_then(|mut f| std::io::Write::write_all(&mut f, &data));
            match written {
                Ok(()) => done(format!(
                    "{}\n",
                    fill(
                        D::FileFetched.tr(lang),
                        &[
                            &report.name,
                            &report.bytes.to_string(),
                            &path.display().to_string()
                        ],
                    )
                )),
                Err(e) => failed(1, format!("{}: {e}", path.display())),
            }
        }
        Err(e) => failed(
            1,
            fill(
                D::FilesFailed.tr(lang),
                &[bambu_ftps::error_code(&e), &e.to_string()],
            ),
        ),
    }
}

/// The name of the file of the picture number `n` of `count`: the name as it is when there is one, `name-001.jpg` and so on when there are several.
fn picture_path(path: &Path, n: usize, count: usize) -> std::path::PathBuf {
    if count == 1 {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("picture");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("jpg");
    path.with_file_name(format!("{stem}-{:03}.{ext}", n + 1))
}

/// Reads pictures of the camera into files that did not exist (a file is never written over). Only reads: nothing is sent to the printer after the greeting.
fn take_pictures(
    bambu: &DirectConfig,
    words: &[String],
    code: Option<Secret>,
    connectors: &Connectors,
    lang: Lang,
) -> Outcome {
    let path = Path::new(&words[0]);
    let jpeg_name = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    let count = match words.get(1) {
        None => Some(1),
        Some(c) => c
            .parse::<usize>()
            .ok()
            .filter(|c| (1..=MAX_PICTURES).contains(c)),
    };
    let (true, Some(count)) = (jpeg_name, count) else {
        return failed(2, format!("usage:\n  {USAGE}"));
    };
    let target = match bambu.camera_target(code) {
        Ok(t) => t,
        Err(p) => return failed(1, p.text(lang)),
    };
    let patience = Duration::from_secs(bambu.timeout_s);
    let pictures = match bambu_camera::grab(&mut *connectors(), &target, count, patience) {
        Ok(p) => p,
        Err(e) => {
            return failed(
                1,
                fill(
                    D::CameraFailed.tr(lang),
                    &[bambu_camera::error_code(&e), &e.to_string()],
                ),
            )
        }
    };
    let mut out = String::new();
    for (n, picture) in pictures.iter().enumerate() {
        let file = picture_path(path, n, count);
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .and_then(|mut f| std::io::Write::write_all(&mut f, picture));
        match written {
            Ok(()) => {
                out.push_str(&fill(
                    D::CameraSaved.tr(lang),
                    &[&file.display().to_string()],
                ));
                out.push('\n');
            }
            Err(e) => {
                return Outcome {
                    code: 1,
                    out,
                    err: format!("error: {}: {e}\n", file.display()),
                }
            }
        }
    }
    done(out)
}

/// What the command reaches outside the program: the network, the keychain, the environment and the keyboard. The tests give their own.
pub struct Deps {
    /// `None`: the connectors of the network, with the time limit of the settings.
    pub connectors: Option<Connectors>,
    pub vault: Option<Box<dyn Vault>>,
    pub env_code: Option<String>,
    pub read_line: Box<dyn Fn() -> Option<String>>,
}

impl Deps {
    /// The real ones.
    pub fn system() -> Deps {
        Deps {
            connectors: None,
            vault: eh3d_serverclient::program_vault(),
            env_code: std::env::var(CODE_ENV).ok(),
            read_line: Box::new(|| {
                let mut line = String::new();
                std::io::stdin().read_line(&mut line).ok()?;
                Some(line.trim().to_string())
            }),
        }
    }
}

fn done(out: String) -> Outcome {
    Outcome {
        code: 0,
        out,
        err: String::new(),
    }
}

fn failed(code: i32, why: String) -> Outcome {
    Outcome {
        code,
        out: String::new(),
        err: format!("error: {why}\n"),
    }
}

fn number<T: std::str::FromStr>(words: &[String], at: usize) -> Option<T> {
    words.get(at)?.parse().ok()
}

/// The order that the words ask for, or `None` when they ask for no order.
fn order_of(words: &[String]) -> Option<Order> {
    let verb = words.first()?.as_str();
    let (order, length) = match verb {
        "stop" => (Order::Stop, 1),
        "pause" => (Order::Pause, 1),
        "resume" => (Order::Resume, 1),
        "home" => (Order::Home, 1),
        "light" => match words.get(1)?.as_str() {
            "on" => (Order::Light(true), 2),
            "off" => (Order::Light(false), 2),
            _ => return None,
        },
        "move" => {
            let axis = match words.get(1)?.to_ascii_uppercase().as_str() {
                "X" => Axis::X,
                "Y" => Axis::Y,
                "Z" => Axis::Z,
                _ => return None,
            };
            (
                Order::Move {
                    axis,
                    mm: number(words, 2)?,
                },
                3,
            )
        }
        "extrude" => (
            Order::Extrude {
                mm: number(words, 1)?,
            },
            2,
        ),
        "nozzle" => (Order::Nozzle(number(words, 1)?), 2),
        "bed" => (Order::Bed(number(words, 1)?), 2),
        "fan" => (Order::PartFan(number(words, 1)?), 2),
        "start" => (Order::StartFile(words.get(1)?.clone()), 2),
        "start-project" => {
            // the name and, if there is one, the plate (the first by default)
            let plate = if words.len() == 3 {
                number(words, 2)?
            } else {
                1
            };
            (
                Order::StartProject {
                    name: words.get(1)?.clone(),
                    plate,
                },
                words.len(),
            )
        }
        _ => return None,
    };
    (words.len() == length).then_some(order)
}

/// Runs `bambu-direct`.
pub fn run(args: &[String], env_lang: Option<&str>, deps: Deps) -> Outcome {
    let mut words = Vec::new();
    let mut config_path = None;
    let mut lang_flag = None;
    let mut yes = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--yes" => yes = true,
            "--config" => match it.next() {
                Some(v) => config_path = Some(v.clone()),
                None => return failed(2, "--config needs a value".to_string()),
            },
            "--lang" => match it.next() {
                Some(v) => lang_flag = Some(v.clone()),
                None => return failed(2, "--lang needs a value".to_string()),
            },
            other if other.starts_with("--") => {
                return failed(2, format!("{other} is not an option of this command"))
            }
            _ => words.push(a.clone()),
        }
    }
    let usage = || failed(2, format!("usage:\n  {USAGE}"));
    let Some(verb) = words.first().cloned() else {
        return usage();
    };
    let simple = [
        "status",
        "fingerprint",
        "set-code",
        "forget-code",
        "forget-certificate",
    ];
    let order = order_of(&words);
    let file_verb = (verb == "upload" && words.len() == 2)
        || (verb == "camera" && (2..=3).contains(&words.len()))
        || (verb == "files" && words.len() == 1)
        || (verb == "fetch" && words.len() == 3);
    if order.is_none() && !file_verb && !(simple.contains(&verb.as_str()) && words.len() == 1) {
        return usage();
    }
    let Some(config_path) = config_path else {
        return failed(2, "bambu-direct needs --config FILE".to_string());
    };
    let text = match std::fs::read_to_string(&config_path) {
        Ok(t) => t,
        Err(e) => return failed(1, format!("{config_path}: {e}")),
    };
    let config = match AppConfig::from_text(&text) {
        Ok(c) => c,
        Err(e) => return failed(1, format!("{config_path}: {e}")),
    };
    let lang = lang_flag
        .as_deref()
        .and_then(Lang::from_code)
        .or(config.lang)
        .unwrap_or_else(|| Lang::detect(None, env_lang));
    let bambu = config.bambu.clone();
    let vault = deps.vault.as_deref();
    match verb.as_str() {
        "set-code" => {
            let code = (deps.read_line)().unwrap_or_default();
            return match keep_code(vault, &bambu.serial, &code) {
                Ok(()) => done(format!("{}\n", D::CodeKept.tr(lang))),
                Err(e) => failed(1, e.text(lang)),
            };
        }
        "forget-code" => {
            return match forget_code(vault, &bambu.serial) {
                Ok(()) => done(format!("{}\n", D::CodeForgotten.tr(lang))),
                Err(e) => failed(1, e.text(lang)),
            };
        }
        "forget-certificate" => {
            let new = with_line(&text, "bambu_remembered_certificate", "");
            return match crate::package::write_whole(&config_path, new.as_bytes()) {
                Ok(()) => done(format!("{}\n", D::CertForgotten.tr(lang))),
                Err(e) => failed(1, e),
            };
        }
        _ => {}
    }
    if !bambu.enabled {
        return failed(1, Problem::Off.text(lang));
    }
    let connectors = deps
        .connectors
        .clone()
        .unwrap_or_else(|| crate::bambu_direct::network_connectors(bambu.timeout_s));
    if verb == "fingerprint" {
        if bambu.host.is_empty() {
            return failed(1, Problem::NoAddress.text(lang));
        }
        return match shown_fingerprint(&mut *connectors(), &bambu.host, bambu.port) {
            Ok(print) => done(format!(
                "{}\n",
                fill(D::CertShown.tr(lang), &[&print.to_hex()])
            )),
            Err(_) => failed(1, Problem::Unreachable.text(lang)),
        };
    }
    if file_verb {
        let code = stored_code(vault, &bambu.serial)
            .or_else(|| deps.env_code.as_deref().map(|c| Secret::new(c.trim())));
        return if verb == "upload" {
            match upload_file(&bambu, &words[1], yes, code, &connectors, lang) {
                Ok(sent) => done(format!("{}\n", sent.told)),
                Err(outcome) => outcome,
            }
        } else if verb == "files" {
            list_files(&bambu, yes, code, &connectors, lang)
        } else if verb == "fetch" {
            fetch_file(&bambu, &words[1..], yes, code, &connectors, lang)
        } else {
            take_pictures(&bambu, &words[1..], code, &connectors, lang)
        };
    }
    // what can be refused without the network is refused before it
    if let Some(order) = &order {
        if !bambu.switches.allows(order.group()) {
            return failed(1, refusal_text(&Refusal::SwitchedOff(order.group()), lang));
        }
        if order.needs_confirmation() && !yes {
            return failed(2, fill(D::NeedsYes.tr(lang), &[&order.short()]));
        }
    }
    let code = stored_code(vault, &bambu.serial)
        .or_else(|| deps.env_code.as_deref().map(|c| Secret::new(c.trim())));
    let target = match bambu.target(code) {
        Ok(t) => t,
        Err(p) => return failed(1, p.text(lang)),
    };
    let patience = Duration::from_secs(bambu.timeout_s);
    let mut out = String::new();
    let remember = |print: String, out: &mut String| -> Result<(), String> {
        let new = with_line(
            &text,
            "bambu_remembered_certificate",
            &bambu.remembered_value(&print),
        );
        crate::package::write_whole(&config_path, new.as_bytes())?;
        out.push_str(&fill(D::CertRemembered.tr(lang), &[&print]));
        out.push('\n');
        Ok(())
    };
    if let Some(order) = order.as_ref().filter(|o| o.group() == Group::Free) {
        // stop, pause and the light go at once: they do not wait for a report
        if target.trust != Trust::FirstUse {
            return match send_once(&mut *connectors(), &target, order) {
                Ok(()) => done(format!("{}\n", fill(D::Sent.tr(lang), &[&order.short()]))),
                Err(p) => failed(1, p.text(lang)),
            };
        }
    }
    let mut session = match BambuSession::open(&mut *connectors(), &target) {
        Ok(s) => s,
        Err(e) => return failed(1, Problem::from_open(&e).text(lang)),
    };
    // an order that goes at once is written before the certificate is kept: a file that cannot be written must not hold a stop back
    let urgent = order.as_ref().is_some_and(|o| o.group() == Group::Free);
    if target.trust == Trust::FirstUse && !urgent {
        if let Err(e) = remember(session.fingerprint().to_hex(), &mut out) {
            return failed(1, e);
        }
    }
    let result = match &order {
        None => match session.wait_for_state(patience) {
            Ok(()) => {
                out.push_str(&bambu_view::render(
                    session.state(),
                    Some(Evidence::Printer),
                    lang,
                    None,
                ));
                Ok(())
            }
            Err(_) => Err(Problem::Unreachable.text(lang)),
        },
        Some(order) => {
            if order.group() != Group::Free && session.wait_for_state(patience).is_err() {
                Err(refusal_text(&Refusal::UnknownState, lang))
            } else {
                match check(order, &bambu.switches, &bambu.limits, session.state()) {
                    Err(r) => Err(order_refusal_text(order, &r, lang)),
                    Ok(()) => match session.publish(order) {
                        Ok(()) => {
                            out.push_str(&fill(D::Sent.tr(lang), &[&order.short()]));
                            out.push('\n');
                            Ok(())
                        }
                        Err(e) => Err(fill(D::SendFailed.tr(lang), &[&e.to_string()])),
                    },
                }
            }
        }
    };
    if target.trust == Trust::FirstUse && urgent {
        if let Err(e) = remember(session.fingerprint().to_hex(), &mut out) {
            out.push_str(&format!("warning: {e}\n"));
        }
    }
    session.close();
    match result {
        Ok(()) => done(out),
        Err(why) => Outcome {
            code: 1,
            out,
            err: format!("error: {why}\n"),
        },
    }
}
