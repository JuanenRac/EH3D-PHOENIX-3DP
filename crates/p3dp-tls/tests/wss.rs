// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-tls/tests/wss.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The secure WebSocket of Moonraker and OctoPrint from end to end, over real TLS on a socket of this computer: a server made for the test listens on 127.0.0.1 with a certificate
//! it makes for itself and speaks the WebSocket with the same library, and the client follows it with the live drivers. A wrong fingerprint must end the attempt before the
//! handshake of the WebSocket. No printer and no other computer is reached.

use p3dp_link::live::follow_moonraker;
use p3dp_link::pin::Fingerprint;
use p3dp_link::sockjs;
use p3dp_link::ws::TextSocket;
use p3dp_link::{JobState, LinkError};
use p3dp_tls::wss::{connect_wss, WssLimits};
use p3dp_tls::RustlsConnector;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::{Message, WebSocket};

type Conn = WebSocket<StreamOwned<ServerConnection, TcpStream>>;
type Script = Arc<dyn Fn(&mut Conn) + Send + Sync>;

#[derive(Debug, Default, Clone)]
struct Seen {
    /// The handshakes of the WebSocket that reached the server.
    upgrades: u32,
    path: String,
    api_key: String,
    texts: Vec<String>,
}

struct Server {
    port: u16,
    fingerprint: Fingerprint,
    seen: Arc<Mutex<Seen>>,
}

impl Server {
    /// A server with a certificate of its own; `refuse` answers the handshake with that status instead of accepting it.
    fn start(script: Script, refuse: Option<u16>) -> Server {
        let made = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let der = made.cert.der().clone();
        let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(made.key_pair.serialize_der()));
        let fingerprint = Fingerprint::of_der(der.as_ref());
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
                let (config, script, log) = (config.clone(), script.clone(), log.clone());
                thread::spawn(move || {
                    let mut tls = ServerConnection::new(config).unwrap();
                    if tls.complete_io(&mut socket).is_err() {
                        return;
                    }
                    let stream = StreamOwned::new(tls, socket);
                    let record = log.clone();
                    let callback = move |request: &Request,
                                         response: Response|
                          -> Result<Response, ErrorResponse> {
                        let mut seen = record.lock().unwrap();
                        seen.upgrades += 1;
                        seen.path = request.uri().path().to_string();
                        seen.api_key = request
                            .headers()
                            .get("x-api-key")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        match refuse {
                            Some(code) => {
                                let mut denied = ErrorResponse::new(None);
                                *denied.status_mut() = StatusCode::from_u16(code).unwrap();
                                Err(denied)
                            }
                            None => Ok(response),
                        }
                    };
                    if let Ok(mut ws) = tungstenite::accept_hdr(stream, callback) {
                        script(&mut ws);
                        let _ = ws.flush();
                    }
                });
            }
        });
        Server {
            port,
            fingerprint,
            seen,
        }
    }

    fn seen(&self) -> Seen {
        self.seen.lock().unwrap().clone()
    }
}

fn connector() -> RustlsConnector {
    RustlsConnector::default()
}

fn moonraker_script() -> Script {
    Arc::new(|ws: &mut Conn| {
        // the subscription of the client, and its answer
        let Ok(Message::Text(_)) = ws.read() else {
            return;
        };
        let answer = r#"{"jsonrpc":"2.0","result":{"status":{"print_stats":{"state":"printing","filename":"a.gcode"},"extruder":{"temperature":150.0,"target":210.0},"heater_bed":{"temperature":55.0,"target":60.0}}},"id":1}"#;
        let _ = ws.send(Message::Text(answer.to_string()));
        for t in [160.5, 171.0] {
            let push = format!(
                r#"{{"jsonrpc":"2.0","method":"notify_status_update","params":[{{"extruder":{{"temperature":{t}}}}},12.0]}}"#
            );
            let _ = ws.send(Message::Text(push));
        }
        let _ = ws.close(None);
        // the answer to the close of the other side
        while ws.read().is_ok() {}
    })
}

fn octoprint_script() -> Script {
    Arc::new(|ws: &mut Conn| {
        let _ = ws.send(Message::Text("o".to_string()));
        // the client says who it is
        let _ = ws.read();
        for t in [200.0, 205.5] {
            let current = format!(
                r#"{{"current":{{"state":{{"text":"Printing","flags":{{"operational":true,"printing":true}}}},"temps":[{{"tool0":{{"actual":{t},"target":210.0}}}}]}}}}"#
            );
            let frame = format!("a[{}]", json_string(&current));
            let _ = ws.send(Message::Text(frame));
        }
        while ws.read().is_ok() {}
    })
}

/// A JSON string with the quotes and the backslashes escaped.
fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn open(
    server: &Server,
    path: &str,
    headers: &[(&str, &str)],
) -> Result<p3dp_tls::wss::WssSocket, LinkError> {
    connect_wss(
        &mut connector(),
        "127.0.0.1",
        server.port,
        path,
        headers,
        &server.fingerprint,
        WssLimits::default(),
    )
}

#[test]
fn moonraker_is_followed_over_wss_with_the_pinned_fingerprint() {
    let server = Server::start(moonraker_script(), None);
    let mut ws = open(&server, "/websocket", &[("X-Api-Key", "KEY-1")]).unwrap();
    let states = follow_moonraker(&mut ws, 3).unwrap();
    // the answer to the subscription and the two changes after it
    assert_eq!(states.len(), 3);
    assert!(states.iter().all(|s| s.state == JobState::Printing));
    let first = states[0]
        .temp(p3dp_core::machine::Zone::Nozzle)
        .unwrap()
        .actual;
    let last = states[2]
        .temp(p3dp_core::machine::Zone::Nozzle)
        .unwrap()
        .actual;
    assert!(last > first, "{first} {last}");
    let seen = server.seen();
    assert_eq!(seen.upgrades, 1);
    assert_eq!(seen.path, "/websocket");
    assert_eq!(seen.api_key, "KEY-1");
}

#[test]
fn octoprint_is_followed_over_wss_through_sockjs() {
    let server = Server::start(octoprint_script(), None);
    let mut ws = open(&server, "/sockjs/websocket", &[]).unwrap();
    let states = sockjs::follow(&mut ws, Some(("phoenix", "session-1")), 2).unwrap();
    assert_eq!(states.len(), 2);
    assert!(states.iter().all(|s| s.state == JobState::Printing));
    assert_eq!(server.seen().path, "/sockjs/websocket");
}

#[test]
fn another_certificate_ends_the_attempt_before_the_handshake_of_the_websocket() {
    let server = Server::start(moonraker_script(), None);
    // the fingerprint of another certificate, as a person could have written it down for another printer
    let other = Server::start(moonraker_script(), None);
    assert_ne!(server.fingerprint, other.fingerprint);
    let refused = connect_wss(
        &mut connector(),
        "127.0.0.1",
        server.port,
        "/websocket",
        &[("X-Api-Key", "KEY-1")],
        &other.fingerprint,
        WssLimits::default(),
    );
    assert!(refused.is_err());
    // the key of the printer was never sent: no handshake reached the server
    thread::sleep(Duration::from_millis(300));
    assert_eq!(server.seen().upgrades, 0);
    assert_eq!(server.seen().api_key, "");
}

#[test]
fn a_refused_handshake_says_why() {
    for (code, want) in [(401, LinkError::Auth), (403, LinkError::Forbidden)] {
        let server = Server::start(moonraker_script(), Some(code));
        assert_eq!(open(&server, "/websocket", &[]).unwrap_err(), want);
    }
    let server = Server::start(moonraker_script(), Some(404));
    assert!(matches!(
        open(&server, "/websocket", &[]).unwrap_err(),
        LinkError::Http { status: 404, .. }
    ));
}

#[test]
fn a_message_past_the_limit_is_refused() {
    let big: Script = Arc::new(|ws: &mut Conn| {
        let _ = ws.send(Message::Text("x".repeat(5000)));
        let _ = ws.flush();
        thread::sleep(Duration::from_millis(300));
    });
    let server = Server::start(big, None);
    let mut ws = connect_wss(
        &mut connector(),
        "127.0.0.1",
        server.port,
        "/websocket",
        &[],
        &server.fingerprint,
        WssLimits {
            max_message: 1024,
            ..WssLimits::default()
        },
    )
    .unwrap();
    assert!(ws.read_text().is_err());
}

#[test]
fn a_closed_socket_sends_and_reads_nothing_more() {
    let server = Server::start(moonraker_script(), None);
    let mut ws = open(&server, "/websocket", &[]).unwrap();
    ws.close().unwrap();
    assert!(ws.send_text("late").is_err());
    assert_eq!(ws.read_text().unwrap(), None);
    // closing again is not an error
    ws.close().unwrap();
}

#[test]
fn what_is_not_a_host_a_path_or_a_header_is_refused_before_connecting() {
    let print = Fingerprint::of_der(b"any");
    let limits = WssLimits::default();
    let try_it = |host: &str, path: &str, headers: &[(&str, &str)]| {
        connect_wss(&mut connector(), host, 1, path, headers, &print, limits)
    };
    for (host, path, headers) in [
        ("", "/w", &[][..]),
        ("a b", "/w", &[]),
        ("host/evil", "/w", &[]),
        ("127.0.0.1", "w", &[]),
        ("127.0.0.1", "/w x", &[]),
        ("127.0.0.1", "/w\r\nX: y", &[]),
        ("127.0.0.1", "/w", &[("X-Api-Key", "a\r\nb: c")]),
        ("127.0.0.1", "/w", &[("bad name", "v")]),
    ] {
        assert!(
            matches!(try_it(host, path, headers), Err(LinkError::Invalid(_))),
            "{host:?} {path:?} {headers:?}"
        );
    }
}
