// =============================================================================
// EH3D-PHOENIX-3DP - src/main.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-3DP - command line and window.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
#![forbid(unsafe_code)]

use eh3d_phoenix_3dp::cli;
use std::io::Write;
use std::process::ExitCode;

fn env_lang() -> Option<String> {
    std::env::var("PHOENIX_3DP_LANG")
        .or_else(|_| std::env::var("LANG"))
        .ok()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lang = env_lang();
    if args.first().map(String::as_str) == Some("gui") {
        return window(&args[1..], lang.as_deref());
    }
    // the direct link to a printer keeps its access code in the keychain of the system
    if args.first().map(String::as_str) == Some("bambu-direct") {
        eh3d_serverclient::enable_system_keychain();
    }
    let outcome = cli::run(&args, lang.as_deref());
    let mut stdout = std::io::stdout();
    let written = stdout
        .write_all(outcome.out.as_bytes())
        .and_then(|()| stdout.flush());
    let _ = std::io::stderr().write_all(outcome.err.as_bytes());
    let mut code = u8::try_from(outcome.code).unwrap_or(1);
    // a result that was cut (a full disk) is not a success; a reader that closed the pipe had what it wanted
    if let Err(e) = written {
        if e.kind() != std::io::ErrorKind::BrokenPipe {
            let _ = writeln!(
                std::io::stderr(),
                "error: the result could not be written: {e}"
            );
            code = code.max(1);
        }
    }
    ExitCode::from(code)
}

#[cfg(feature = "gui")]
fn window(args: &[String], lang: Option<&str>) -> ExitCode {
    use eh3d_phoenix_3dp::config::AppConfig;
    use eh3d_phoenix_3dp::i18n::Lang;
    use eh3d_phoenix_3dp::shot;
    let parsed = match shot::parse_window_args(args) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    // the token of the server may live in the keychain of the system: only the window opens it, never a picture or a test
    if parsed.shot.is_none() {
        eh3d_serverclient::enable_system_keychain();
    }
    let config = match &parsed.config {
        Some(path) => match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| AppConfig::from_text(&t))
        {
            Ok(mut c) => {
                // the token of the server comes from the keychain of the system (one still in the file is moved there), by server_token_keychain
                let vault = eh3d_serverclient::program_vault();
                if let Some(w) = c.server.resolve_token(path, vault.as_deref()) {
                    eprintln!("warning: {w}");
                }
                c
            }
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::from(1);
            }
        },
        None => AppConfig::default(),
    };
    let language = parsed
        .lang
        .or(config.lang)
        .unwrap_or_else(|| Lang::detect(None, lang));
    match eh3d_phoenix_3dp::gui::run(config, language, &parsed) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: the window could not run: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(not(feature = "gui"))]
fn window(args: &[String], _lang: Option<&str>) -> ExitCode {
    // the arguments are still read, so that a mistake in them is told the same with or without a window
    if let Err(e) = eh3d_phoenix_3dp::shot::parse_window_args(args) {
        eprintln!("error: {e}");
        return ExitCode::from(2);
    }
    eprintln!("this build has no window: build it with `cargo build --release --features gui`");
    ExitCode::from(2)
}
