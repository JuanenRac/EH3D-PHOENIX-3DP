// =============================================================================
// EH3D-PHOENIX-3DP - src/mine_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `my-printers`: the person's own printers from the command line. `list` shows what the settings file names and connects to nothing; `status` asks every printer
//! and shows them in one view; `set-key` reads a key from the standard input (never from the command line) and keeps it in the keychain; the rest are orders.

use crate::cli::Outcome;
use crate::config::AppConfig;
use crate::fleet_view;
use crate::i18n::{fill, Lang, Msg};
use crate::mine_words::W;
use crate::my_printers::{self, Entry, Keys, Order, Reading, MAX_UPLOAD_BYTES};
use p3dp_link::https::https_authority_of;
use p3dp_link::tls::connect_first_use;

/// What the command takes from the system.
pub struct Deps {
    pub keys: Keys,
    pub read_line: Box<dyn Fn() -> Option<String>>,
}

impl Deps {
    pub fn system() -> Deps {
        Deps {
            keys: Keys::system(),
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

const WORDS: &str = "my-printers takes list, status, set-key PRINTER, forget-key PRINTER, fingerprint PRINTER, pause PRINTER, resume PRINTER, cancel PRINTER, stop PRINTER, start PRINTER FILE or upload PRINTER FILE";

/// The fingerprint of the certificate at the `https://` address of a printer: the TLS handshake and nothing else, no byte of the program or of a key is written, and nothing is
/// remembered.
fn certificate_of(entry: &Entry, network: bool, tls: bool) -> Result<String, W> {
    if !network {
        return Err(W::NetworkOff);
    }
    if !entry.https() {
        return Err(W::PlainAddress);
    }
    if !tls {
        return Err(W::TlsOff);
    }
    let authority = https_authority_of(&entry.address).map_err(|_| W::Incomplete)?;
    let (host, port) = authority
        .rsplit_once(':')
        .and_then(|(h, p)| p.parse::<u16>().ok().map(|p| (h, p)))
        .ok_or(W::Incomplete)?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let mut channel =
        connect_first_use(&mut my_printers::connector(), host, port).map_err(|_| W::NoTlsAnswer)?;
    let print = channel.fingerprint().to_hex();
    channel.close();
    Ok(print)
}

/// Runs `my-printers`.
pub fn run(args: &[String], env_lang: Option<&str>, deps: Deps) -> Outcome {
    let mut words: Vec<&str> = Vec::new();
    let mut config_path = None;
    let mut lang_flag = None;
    let (mut yes, mut start) = (false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--config" | "--lang" => {
                let Some(v) = it.next() else {
                    return failed(2, format!("{a} needs a value"));
                };
                if a == "--config" {
                    config_path = Some(v.clone());
                } else {
                    lang_flag = Some(v.clone());
                }
            }
            "--yes" => yes = true,
            "--start" => start = true,
            other if other.starts_with("--") => {
                return failed(2, format!("{other} is not an option of this command"))
            }
            other => words.push(other),
        }
    }
    let config = match &config_path {
        None => AppConfig::default(),
        Some(path) => match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| AppConfig::from_text(&t))
        {
            Ok(c) => c,
            Err(e) => return failed(1, format!("{path}: {e}")),
        },
    };
    let lang = lang_flag
        .and_then(|l| Lang::from_code(&l))
        .or(config.lang)
        .unwrap_or_else(|| Lang::detect(None, env_lang));
    let Some((&verb, rest)) = words.split_first() else {
        return failed(2, WORDS.to_string());
    };
    if start && verb != "upload" {
        return failed(2, "--start goes with upload".to_string());
    }
    let mine = &config.mine;
    let order = match (verb, rest) {
        ("list", []) => {
            if mine.list.is_empty() {
                return done(format!("{}\n", W::NoneListed.tr(lang)));
            }
            let mut out = String::new();
            for e in &mine.list {
                out.push_str(&format!(
                    "{}  {}  {}  {}\n",
                    e.n,
                    e.label(),
                    e.family,
                    e.address
                ));
            }
            return done(out);
        }
        ("status", []) => {
            if mine.list.is_empty() {
                return done(format!("{}\n", W::NoneListed.tr(lang)));
            }
            if !mine.network {
                return failed(1, W::NetworkOff.tr(lang).to_string());
            }
            let readings = my_printers::read_all(mine, &deps.keys);
            let rows = my_printers::rows(&readings, lang);
            let mut out = format!("{}\n", fleet_view::summary(&rows, lang));
            for row in &rows {
                out.push_str(&format!(
                    "{} [{}]\n",
                    fleet_view::line(row, lang),
                    row.connection
                ));
            }
            out.push_str(&format!("{}\n", W::Notice.tr(lang)));
            if readings.iter().any(Reading::answered) {
                return done(out);
            }
            // the list is shown all the same: it says why each one is silent
            return Outcome {
                out,
                ..failed(1, W::NoneAnswered.tr(lang).to_string())
            };
        }
        ("set-key" | "forget-key", [which]) => {
            let Some(entry) = mine.find(which) else {
                return failed(1, fill(W::Unknown.tr(lang), &[which]));
            };
            let result = if verb == "set-key" {
                let key = (deps.read_line)().unwrap_or_default();
                deps.keys.keep(entry, &key, lang).map(|()| W::KeyKept)
            } else {
                deps.keys.forget(entry, lang).map(|()| W::KeyForgotten)
            };
            return match result {
                Ok(w) => done(format!("{}\n", w.tr(lang))),
                Err(e) => failed(1, e),
            };
        }
        ("fingerprint", [which]) => {
            let Some(entry) = mine.find(which) else {
                return failed(1, fill(W::Unknown.tr(lang), &[which]));
            };
            return match certificate_of(entry, mine.network, mine.tls) {
                Ok(print) => done(format!(
                    "{}\n",
                    fill(
                        W::CertificateShown.tr(lang),
                        &[&entry.label(), &print, &entry.n.to_string()],
                    )
                )),
                Err(why) => failed(1, why.tr(lang).to_string()),
            };
        }
        ("pause", [_]) => Order::Pause,
        ("resume", [_]) => Order::Resume,
        ("cancel", [_]) => Order::Cancel,
        ("stop", [_]) => Order::Stop,
        ("start", [_, file]) => Order::Start((*file).to_string()),
        ("upload", [_, path]) => {
            let path = std::path::Path::new(path);
            let data = std::fs::metadata(path).and_then(|m| {
                if m.len() > MAX_UPLOAD_BYTES {
                    Err(std::io::Error::other("the file is too large"))
                } else {
                    std::fs::read(path)
                }
            });
            let data = match data {
                Ok(d) => d,
                Err(e) => {
                    return failed(1, fill(Msg::Problem.tr(lang), &[&e.to_string()]));
                }
            };
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Order::Upload { name, data, start }
        }
        _ => return failed(2, WORDS.to_string()),
    };
    match my_printers::give(&config, &deps.keys, rest[0], &order, yes, lang) {
        Ok(()) => done(format!("{}\n", W::Sent.tr(lang))),
        Err(e) => failed(1, e),
    }
}
