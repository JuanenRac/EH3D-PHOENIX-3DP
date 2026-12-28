// =============================================================================
// EH3D-PHOENIX-3DP - tests/wss_link.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The secure WebSocket of the settings file, end to end: the keys `wss_*` of a settings text, a server made for the test on a socket of this computer with a certificate it makes
//! for itself, and the live state followed over it. A wrong fingerprint and a missing one must get nothing: no handshake and no API key reach the server. No printer is reached.

use eh3d_phoenix_3dp::config::AppConfig;
use eh3d_phoenix_3dp::i18n::Lang;
use eh3d_phoenix_3dp::wss_view::Session;
use eh3d_phoenix_3dp::{cli, wss_cli};
use p3dp_core::Secret;
use p3dp_link::pin::Fingerprint;
use p3dp_link::JobState;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::Message;

#[derive(Debug, Default, Clone)]
struct Seen {
    tls: u32,
    upgrades: u32,
    api_key: String,
}

struct Server {
    port: u16,
    fingerprint: String,
    seen: Arc<Mutex<Seen>>,
}

fn start() -> Server {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let der = made.cert.der().clone();
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(made.key_pair.serialize_der()));
    let fingerprint = Fingerprint::of_der(der.as_ref()).to_hex();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = Arc::new(
        ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![der], key)
            .unwrap(),
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let log = seen.clone();
    thread::spawn(move || {
        for socket in listener.incoming() {
            let Ok(mut socket) = socket else { return };
            let _ = socket.set_read_timeout(Some(Duration::from_secs(10)));
            let (config, log) = (config.clone(), log.clone());
            thread::spawn(move || {
                let mut tls = ServerConnection::new(config).unwrap();
                if tls.complete_io(&mut socket).is_err() {
                    return;
                }
                log.lock().unwrap().tls += 1;
                let record = log.clone();
                let callback = move |request: &Request,
                                     response: Response|
                      -> Result<Response, ErrorResponse> {
                    let mut seen = record.lock().unwrap();
                    seen.upgrades += 1;
                    seen.api_key = request
                        .headers()
                        .get("x-api-key")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    Ok(response)
                };
                let Ok(mut ws) = tungstenite::accept_hdr(StreamOwned::new(tls, socket), callback)
                else {
                    return;
                };
                let Ok(Message::Text(_)) = ws.read() else {
                    return;
                };
                let answer = r#"{"jsonrpc":"2.0","result":{"status":{"print_stats":{"state":"printing","filename":"a.gcode"},"extruder":{"temperature":150.0,"target":210.0}}},"id":1}"#;
                let _ = ws.send(Message::Text(answer.to_string()));
                let push = r#"{"jsonrpc":"2.0","method":"notify_status_update","params":[{"extruder":{"temperature":165.0}},12.0]}"#;
                let _ = ws.send(Message::Text(push.to_string()));
                let _ = ws.close(None);
                while ws.read().is_ok() {}
            });
        }
    });
    Server {
        port,
        fingerprint,
        seen,
    }
}

fn settings(server: &Server, fingerprint: &str) -> AppConfig {
    AppConfig::from_text(&format!(
        "wss_link = on\nwss_family = moonraker\nwss_host = 127.0.0.1\nwss_port = {}\nwss_fingerprint = {fingerprint}\nwss_timeout_s = 5\n",
        server.port
    ))
    .unwrap()
}

#[test]
fn the_settings_text_follows_a_printer_over_wss() {
    let server = start();
    let c = settings(&server, &server.fingerprint);
    let states = c
        .wss
        .follow(&mut c.wss.network_connector(), Some("KEY-9"), None, 2)
        .unwrap();
    assert_eq!(states.len(), 2);
    assert!(states.iter().all(|s| s.state == JobState::Printing));
    let seen = server.seen.lock().unwrap().clone();
    assert_eq!((seen.upgrades, seen.api_key.as_str()), (1, "KEY-9"));
}

#[test]
fn a_wrong_fingerprint_gets_no_handshake_and_no_key() {
    let server = start();
    let other = start();
    let c = settings(&server, &other.fingerprint);
    let e = c
        .wss
        .follow(&mut c.wss.network_connector(), Some("KEY-9"), None, 2)
        .unwrap_err();
    assert!(!e.is_empty());
    thread::sleep(Duration::from_millis(300));
    let seen = server.seen.lock().unwrap().clone();
    assert_eq!((seen.upgrades, seen.api_key.as_str()), (0, ""));
}

#[test]
fn no_fingerprint_and_the_switch_off_connect_to_nothing() {
    let server = start();
    let mut c = settings(&server, "");
    let e = c
        .wss
        .follow(&mut c.wss.network_connector(), Some("KEY-9"), None, 2)
        .unwrap_err();
    assert!(e.contains("no fingerprint"), "{e}");
    c.wss.fingerprint = server.fingerprint.clone();
    c.wss.enabled = false;
    let e = c
        .wss
        .follow(&mut c.wss.network_connector(), Some("KEY-9"), None, 2)
        .unwrap_err();
    assert!(e.contains("switched off"), "{e}");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(server.seen.lock().unwrap().tls, 0);
}

#[test]
fn the_settings_are_written_back_with_the_wss_keys() {
    let server = start();
    let c = settings(&server, &server.fingerprint);
    let text = c.to_text(true);
    assert!(text.contains("wss_link = on"));
    assert!(text.contains(&format!("wss_fingerprint = {}", server.fingerprint)));
    assert_eq!(AppConfig::from_text(&text).unwrap().wss, c.wss);
}

/// A settings file in a folder of its own, removed when the test ends.
struct Settings {
    dir: PathBuf,
    file: PathBuf,
}

impl Settings {
    fn new(name: &str, port: u16, more: &str) -> Settings {
        let dir = std::env::temp_dir().join(format!("eh3d_wss_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("phoenix-3dp.cfg");
        std::fs::write(
            &file,
            format!("# mine\nwss_host = 127.0.0.1\nwss_port = {port}\nwss_timeout_s = 5\n{more}"),
        )
        .unwrap();
        Settings { dir, file }
    }

    fn text(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap()
    }

    /// Runs `wss WORDS --config FILE --lang en`.
    fn run(&self, words: &[&str]) -> cli::Outcome {
        let mut args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        args.extend([
            "--config".to_string(),
            self.file.display().to_string(),
            "--lang".to_string(),
            "en".to_string(),
        ]);
        wss_cli::run_with(&args, None, Some(Secret::new("KEY-9")))
    }
}

impl Drop for Settings {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_command_is_off_until_the_settings_switch_it_on() {
    let server = start();
    let s = Settings::new("off", server.port, "");
    let print = server.fingerprint.clone();
    for words in [
        vec!["fingerprint"],
        vec!["remember", print.as_str()],
        vec!["follow"],
    ] {
        let o = s.run(&words);
        assert_eq!(o.code, 1, "{words:?}");
        assert!(o.err.contains("switched off"), "{}", o.err);
    }
    thread::sleep(Duration::from_millis(300));
    assert_eq!(server.seen.lock().unwrap().tls, 0);
    assert!(!s.text().contains("wss_fingerprint"));
}

#[test]
fn the_certificate_is_remembered_only_after_the_person_gives_its_fingerprint() {
    let server = start();
    let other = start();
    let s = Settings::new("first", server.port, "wss_link = on\n");
    let before = s.text();
    // looking sends nothing and remembers nothing
    let o = s.run(&["fingerprint"]);
    assert_eq!(o.code, 0, "{}", o.err);
    assert!(o.out.contains(&server.fingerprint), "{}", o.out);
    assert_eq!(s.text(), before);
    // following before it is remembered connects to nothing
    let o = s.run(&["follow"]);
    assert_eq!(o.code, 1);
    assert!(o.err.contains("No certificate is remembered"), "{}", o.err);
    // another fingerprint is not taken, nor is something that is not one
    let o = s.run(&["remember", &other.fingerprint]);
    assert_eq!(o.code, 1);
    assert!(o.err.contains("nothing was remembered"), "{}", o.err);
    assert_eq!(s.run(&["remember", "abc"]).code, 2);
    assert_eq!(s.text(), before);
    // the one that was shown is kept, and the rest of the file stays
    let o = s.run(&["remember", &server.fingerprint]);
    assert_eq!(o.code, 0, "{}", o.err);
    assert!(s.text().starts_with("# mine\n"));
    assert!(s
        .text()
        .contains(&format!("wss_fingerprint = {}", server.fingerprint)));
    thread::sleep(Duration::from_millis(300));
    {
        let seen = server.seen.lock().unwrap().clone();
        assert_eq!((seen.upgrades, seen.api_key.as_str()), (0, ""));
    }
    // now the state can be read, with the key of the caller
    let o = s.run(&["follow", "--updates", "2"]);
    assert_eq!(o.code, 0, "{}", o.err);
    assert!(o.out.contains("210"), "{}", o.out);
    assert_eq!(server.seen.lock().unwrap().api_key, "KEY-9");
}

#[test]
fn another_certificate_is_never_put_over_a_remembered_one() {
    let server = start();
    let other = start();
    let s = Settings::new(
        "pinned",
        server.port,
        &format!("wss_link = on\nwss_fingerprint = {}\n", other.fingerprint),
    );
    let o = s.run(&["fingerprint"]);
    assert!(o.out.contains("NOT the certificate"), "{}", o.out);
    let o = s.run(&["remember", &server.fingerprint]);
    assert_eq!(o.code, 1);
    assert!(o.err.contains("forget it first"), "{}", o.err);
    assert!(s.text().contains(&other.fingerprint));
    let o = s.run(&["follow"]);
    assert_eq!(o.code, 1);
    assert_eq!(s.run(&["forget"]).code, 0);
    assert!(!s.text().contains("wss_fingerprint"));
    assert_eq!(s.run(&["remember", &server.fingerprint]).code, 0);
}

#[test]
fn mistakes_in_the_command_are_told_and_open_nothing() {
    let server = start();
    let s = Settings::new("usage", server.port, "wss_link = on\n");
    for words in [
        vec![],
        vec!["nothing"],
        vec!["fingerprint", "x"],
        vec!["remember"],
        vec!["follow", "--updates", "0"],
        vec!["follow", "--updates", "201"],
        vec!["forget", "--updates", "2"],
        vec!["follow", "--yes"],
    ] {
        assert_eq!(s.run(&words).code, 2, "{words:?}");
    }
    assert_eq!(
        wss_cli::run_with(&["follow".to_string()], None, None).code,
        2
    );
    assert_eq!(server.seen.lock().unwrap().tls, 0);
    // the program hands the command over
    let o = cli::run(&["wss".to_string()], None);
    assert!(o.err.contains("wss fingerprint"), "{}", o.err);
}

/// Waits for the connection of the window to end.
fn settle(session: &mut Session) {
    for _ in 0..1000 {
        if !session.poll(Lang::En) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the connection did not end");
}

#[test]
fn the_window_remembers_only_after_the_box_is_ticked_and_does_nothing_while_off() {
    let server = start();
    let mut c = settings(&server, "").wss;
    let mut session = Session::new();
    c.enabled = false;
    session.show_certificate(&c, Lang::En);
    session.read_state(&c, Lang::En);
    assert!(!session.busy() && session.shown.is_none());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(server.seen.lock().unwrap().tls, 0);
    c.enabled = true;
    session.show_certificate(&c, Lang::En);
    settle(&mut session);
    assert!(session.shown.is_some(), "{:?}", session.note);
    // not ticked: nothing is remembered
    assert_eq!(session.remember(&mut c, Lang::En), None);
    assert!(c.fingerprint.is_empty());
    session.compared = true;
    let kept = session.remember(&mut c, Lang::En).unwrap();
    assert_eq!(kept, server.fingerprint);
    assert_eq!(c.fingerprint, server.fingerprint);
    assert!(session.shown.is_none() && !session.compared);
    session.api_key = "KEY-7".to_string();
    session.read_state(&c, Lang::En);
    settle(&mut session);
    assert_eq!(
        session.state.as_ref().map(|s| s.state),
        Some(JobState::Printing),
        "{:?}",
        session.note
    );
    assert_eq!(server.seen.lock().unwrap().api_key, "KEY-7");
    session.forget(&mut c, Lang::En);
    assert!(c.fingerprint.is_empty() && session.state.is_none());
}

#[test]
fn the_window_follows_the_printer_until_it_closes_and_keeps_the_last_state() {
    let server = start();
    let c = settings(&server, &server.fingerprint);
    let mut session = Session::new();
    session.follow(&c.wss, Lang::En);
    assert!(session.busy() && session.following());
    settle(&mut session);
    assert!(!session.following());
    assert_eq!(session.state.as_ref().unwrap().state, JobState::Printing);
    assert!(session
        .note
        .as_deref()
        .unwrap()
        .contains("closed the connection"));
    // with the switch off nothing is opened
    let mut off = c.wss.clone();
    off.enabled = false;
    session.follow(&off, Lang::En);
    assert!(!session.following() && session.state.is_none());
    assert_eq!(server.seen.lock().unwrap().upgrades, 1);
}
