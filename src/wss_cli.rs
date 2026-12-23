// =============================================================================
// EH3D-PHOENIX-3DP - src/wss_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `wss`: the secure WebSocket to a Moonraker or OctoPrint printer from the command line. `fingerprint` shows the certificate at the address and sends nothing,
//! `remember` keeps it only when the person gives back the fingerprint they saw, `forget` takes it out and `follow` reads the live state from the remembered certificate only.
//! Everything that connects is off until the settings file says `wss_link = on`. The API key comes from the variable `EH3D_WSS_API_KEY` and is never written.

use crate::cli::{state_lines, Outcome};
use crate::config::AppConfig;
use crate::i18n::{fill, Lang};
use crate::server_ui::{drop_keys, merge_lines};
use crate::wss_view::{first_use_text, problem_text};
use crate::wss_words::W;
use p3dp_core::Secret;
use p3dp_link::pin::Fingerprint;

/// The variable that holds the API key of the server of the printer, when it asks for one.
pub const KEY_ENV: &str = "EH3D_WSS_API_KEY";

/// The most states one `follow` reads.
pub const MAX_UPDATES: usize = 200;

/// The words of the command, for the help.
pub const USAGE: &str = "phoenix-3dp wss fingerprint|forget --config FILE [--lang CODE]
  phoenix-3dp wss remember FINGERPRINT --config FILE [--lang CODE]
  phoenix-3dp wss follow [--updates N] --config FILE [--lang CODE]";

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

/// Runs `wss` with the API key of the environment.
pub fn run(args: &[String], env_lang: Option<&str>) -> Outcome {
    let key = std::env::var(KEY_ENV).ok().map(|k| Secret::new(k.trim()));
    run_with(args, env_lang, key)
}

/// The command with the API key given by the caller.
pub fn run_with(args: &[String], env_lang: Option<&str>, api_key: Option<Secret>) -> Outcome {
    let mut words: Vec<&str> = Vec::new();
    let mut config_path = None;
    let mut lang_flag = None;
    let mut updates = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--config" | "--lang" | "--updates" => {
                let Some(v) = it.next() else {
                    return failed(2, format!("{a} needs a value"));
                };
                match a.as_str() {
                    "--config" => config_path = Some(v.clone()),
                    "--lang" => lang_flag = Some(v.clone()),
                    _ => match v.parse::<usize>() {
                        Ok(n) if (1..=MAX_UPDATES).contains(&n) => updates = Some(n),
                        _ => {
                            return failed(2, format!("--updates: from 1 to {MAX_UPDATES}"));
                        }
                    },
                }
            }
            other if other.starts_with("--") => {
                return failed(2, format!("{other} is not an option of this command"))
            }
            other => words.push(other),
        }
    }
    let usage = || failed(2, format!("usage:\n  {USAGE}"));
    let Some((&verb, rest)) = words.split_first() else {
        return usage();
    };
    let fits = match verb {
        "fingerprint" | "forget" => rest.is_empty() && updates.is_none(),
        "remember" => !rest.is_empty() && updates.is_none(),
        "follow" => rest.is_empty(),
        _ => false,
    };
    if !fits {
        return usage();
    }
    let Some(config_path) = config_path else {
        return failed(2, "wss needs --config FILE".to_string());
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
    let wss = config.wss;
    let save = |new: String| -> Result<(), Outcome> {
        std::fs::write(&config_path, new).map_err(|e| failed(1, format!("{config_path}: {e}")))
    };
    match verb {
        // taking a certificate out opens nothing, so it works with the link off too
        "forget" => match save(drop_keys(&text, &["wss_fingerprint"])) {
            Ok(()) => done(format!("{}\n", W::Forgotten.tr(lang))),
            Err(o) => o,
        },
        "fingerprint" => match wss.peek(&mut wss.network_connector()) {
            Ok(shown) => {
                let print = shown.fingerprint.to_hex();
                let mut out = fill(W::Shown.tr(lang), &[&shown.address, &print]);
                out.push('\n');
                let more = if wss.fingerprint.is_empty() {
                    fill(W::HowToRemember.tr(lang), &[&print])
                } else if Fingerprint::parse(&wss.fingerprint).ok() == Some(shown.fingerprint) {
                    W::SameAsPinned.tr(lang).to_string()
                } else {
                    W::NotPinned.tr(lang).to_string()
                };
                out.push_str(&more);
                out.push('\n');
                done(out)
            }
            Err(why) => failed(1, first_use_text(why, lang)),
        },
        "remember" => {
            // what is wrong without the network is told before it
            if let Err(p) = wss.reachable() {
                return failed(1, problem_text(p, lang));
            }
            let given = rest.join(" ");
            let seen = match Fingerprint::parse(&given) {
                Ok(f) => f,
                Err(_) => return failed(2, fill(W::BadFingerprint.tr(lang), &[&given])),
            };
            let kept = wss
                .peek(&mut wss.network_connector())
                .and_then(|shown| wss.confirm(&shown, &seen));
            match kept {
                Ok(value) => {
                    match save(merge_lines(&text, &[("wss_fingerprint", value.clone())])) {
                        Ok(()) => done(format!("{}\n", fill(W::Remembered.tr(lang), &[&value]))),
                        Err(o) => o,
                    }
                }
                Err(why) => failed(1, first_use_text(why, lang)),
            }
        }
        _ => {
            if let Err(p) = wss.pinned() {
                return failed(1, problem_text(p, lang));
            }
            let key = api_key.filter(|k| !k.is_empty());
            match wss.follow(
                &mut wss.network_connector(),
                key.as_ref().map(Secret::expose),
                None,
                updates.unwrap_or(1),
            ) {
                Ok(states) if states.is_empty() => failed(1, W::NoState.tr(lang).to_string()),
                Ok(states) => done(states.iter().map(|s| state_lines(s, lang)).collect()),
                Err(why) => failed(1, fill(W::Failed.tr(lang), &[&why])),
            }
        }
    }
}
