// =============================================================================
// EH3D-PHOENIX-3DP - src/bambu_directcli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `bambu-direct`: the direct link to a Bambu Lab printer from the command line. It reads the state, keeps or forgets the access code and the certificate, and sends one
//! order. An order that heats, moves, pushes filament or starts a job needs its switch in the settings file and `--yes`.

use crate::bambu_direct::{
    forget_code, keep_code, refusal_text, send_once, stored_code, with_line, Connectors, Problem,
    CODE_ENV,
};
use crate::bambu_view;
use crate::bambu_words::D;
use crate::cli::Outcome;
use crate::config::AppConfig;
use crate::i18n::{fill, Lang};
use eh3d_serverclient::keychain::Vault;
use p3dp_core::Secret;
use p3dp_link::bambu_feed::Evidence;
use p3dp_link::bambu_orders::{check, Axis, Group, Order, Refusal};
use p3dp_link::bambu_session::{shown_fingerprint, BambuSession, Trust};
use std::time::Duration;

/// The words of the command, for the help.
pub const USAGE: &str = "phoenix-3dp bambu-direct status|fingerprint|set-code|forget-code|forget-certificate --config FILE [--lang CODE]
  phoenix-3dp bambu-direct stop|pause|resume|home|light on|off|move X|Y|Z MM|extrude MM|nozzle C|bed C|fan PERCENT|start PATH --config FILE [--yes]";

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
    if order.is_none() && !(simple.contains(&verb.as_str()) && words.len() == 1) {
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
            return match std::fs::write(&config_path, new) {
                Ok(()) => done(format!("{}\n", D::CertForgotten.tr(lang))),
                Err(e) => failed(1, format!("{config_path}: {e}")),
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
        std::fs::write(&config_path, new).map_err(|e| format!("{config_path}: {e}"))?;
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
    if target.trust == Trust::FirstUse {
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
                    Err(r) => Err(refusal_text(&r, lang)),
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
