// =============================================================================
// EH3D-PHOENIX-3DP - tests/my_printers.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The person's own printers, end to end: the settings file, the keys, the command `my-printers` and the drivers over TCP against servers made for the test on a socket of this
//! computer (the printers in memory of the link crate behind a small HTTP server, PrusaLink with its Digest sign-in). No printer and no other machine is reached.

use eh3d_phoenix_3dp::config::AppConfig;
use eh3d_phoenix_3dp::fleet_view::{self, FleetStatus};
use eh3d_phoenix_3dp::i18n::Lang;
use eh3d_phoenix_3dp::mine_cli::{self, Deps};
use eh3d_phoenix_3dp::mine_words::W;
use eh3d_phoenix_3dp::my_printers::{self, Keys, Order, Session};
use eh3d_serverclient::keychain::{MemoryVault, Vault};
use p3dp_core::Secret;
use p3dp_formats::md5::md5;
use p3dp_link::pin::Fingerprint;
use p3dp_link::sim::{SimCore, SimMoonraker, SimOctoPrint};
use p3dp_link::sim_other::{SimDuet, SimPrusaLink};
use p3dp_link::{HttpRequest, HttpTransport, Method};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const KEY: &str = "s3cret-key-9";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Moonraker,
    OctoPrint,
    PrusaLinkDigest,
    Duet,
}

#[derive(Clone, Copy, PartialEq)]
enum Start {
    Idle,
    Printing,
}

struct Server {
    address: String,
    /// `METHOD path` of every request, in order.
    log: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn requests(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// The requests that change something (a session of a Duet board is not a change).
    fn changes(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .filter(|r| !r.starts_with("GET ") || r.contains("rr_gcode"))
            .collect()
    }
}

fn read_request<S: Read>(stream: &mut S) -> Option<HttpRequest> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let end = loop {
        if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        raw.extend_from_slice(&buf[..n]);
    };
    let head = String::from_utf8_lossy(&raw[..end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = match first.next()? {
        "GET" => Method::Get,
        "POST" => Method::Post,
        "PUT" => Method::Put,
        "DELETE" => Method::Delete,
        _ => return None,
    };
    let mut req = HttpRequest::new(method, first.next()?);
    let mut length = 0;
    for line in lines {
        let (k, v) = line.split_once(':')?;
        if k.eq_ignore_ascii_case("content-length") {
            length = v.trim().parse().ok()?;
        }
        req = req.header(k, v.trim());
    }
    let mut body = raw[end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&buf[..n]);
    }
    Some(req.body(body))
}

fn hex(text: &str) -> String {
    md5(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The Digest check of the server, written apart from the one of the program.
fn signed_in(req: &HttpRequest) -> bool {
    let Some(h) = req.header_value("authorization") else {
        return false;
    };
    let field = |name: &str| {
        h.trim_start_matches("Digest ")
            .split(", ")
            .find_map(|p| p.strip_prefix(&format!("{name}=")))
            .map(|v| v.trim_matches('"').to_string())
            .unwrap_or_default()
    };
    let ha1 = hex(&format!("maker:Printer API:{KEY}"));
    let ha2 = hex(&format!("{}:{}", req.method.name(), req.path));
    let want = hex(&format!(
        "{ha1}:n0nce:{}:{}:auth:{ha2}",
        field("nc"),
        field("cnonce")
    ));
    field("username") == "maker" && field("uri") == req.path && field("response") == want
}

fn serve(kind: Kind, start: Start) -> Server {
    serve_over(kind, start, None)
}

/// A server over TLS with a certificate it makes for itself, and the fingerprint of that certificate.
fn serve_tls(kind: Kind) -> (Server, String) {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let der = made.cert.der().clone();
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(made.key_pair.serialize_der()));
    let fingerprint = Fingerprint::of_der(der.as_ref()).to_hex();
    let config =
        ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![der], key)
            .unwrap();
    (
        serve_over(kind, Start::Idle, Some(Arc::new(config))),
        fingerprint,
    )
}

trait Wire: Read + Write {}
impl<T: Read + Write> Wire for T {}

fn serve_over(kind: Kind, start: Start, tls: Option<Arc<ServerConfig>>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    thread::spawn(move || {
        let core = SimCore::shared();
        {
            let mut c = core.borrow_mut();
            c.store("part.gcode", b"G28\n".to_vec());
            if start == Start::Printing {
                c.total_s = 3600.0;
                c.start("part.gcode").unwrap();
            }
            if matches!(kind, Kind::Moonraker | Kind::OctoPrint) {
                c.api_key = KEY.to_string();
            }
        }
        let mut duet = SimDuet::new(core.clone());
        duet.password = KEY.to_string();
        let mut sim: Box<dyn HttpTransport> = match kind {
            Kind::Moonraker => Box::new(SimMoonraker::new(core.clone())),
            Kind::OctoPrint => Box::new(SimOctoPrint::new(core.clone())),
            Kind::PrusaLinkDigest => Box::new(SimPrusaLink::new(core.clone())),
            Kind::Duet => Box::new(duet),
        };
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut stream: Box<dyn Wire> = match &tls {
                Some(config) => Box::new(StreamOwned::new(
                    ServerConnection::new(config.clone()).unwrap(),
                    stream,
                )),
                None => Box::new(stream),
            };
            let Some(req) = read_request(&mut stream) else {
                continue;
            };
            seen.lock()
                .unwrap()
                .push(format!("{} {}", req.method.name(), req.path));
            let answer = if kind == Kind::PrusaLinkDigest && !signed_in(&req) {
                Err("WWW-Authenticate: Digest realm=\"Printer API\", nonce=\"n0nce\", qop=\"auth\"\r\n")
            } else {
                Ok(sim.send(&req))
            };
            let (status, extra, body) = match answer {
                Err(challenge) => (401, challenge, Vec::new()),
                Ok(Ok(r)) => (r.status, "", r.body),
                // a fault of the printer in memory: the line is closed with no answer
                Ok(Err(_)) => continue,
            };
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 {status} X\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .as_bytes(),
            );
            let _ = stream.write_all(&body);
            let _ = stream.flush();
        }
    });
    Server { address, log }
}

fn line(n: u8, family: &str, server: &Server) -> String {
    format!(
        "myprinter_{n}_name = p{n}\nmyprinter_{n}_family = {family}\nmyprinter_{n}_address = http://{}\n",
        server.address
    )
}

fn config(text: &str) -> AppConfig {
    AppConfig::from_text(text).unwrap()
}

/// Every printer of the list gets the same key from the variables.
fn keys(key: &str) -> Keys {
    Keys {
        vault: None,
        env: (1..=8).map(|n| (n, Secret::new(key))).collect(),
    }
}

const ON: &str = "myprinters_network = on\nmyprinters_orders = on\n";

fn settings_file(name: &str, text: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("p3dp_cli_{}-mine-{name}.cfg", std::process::id()));
    std::fs::write(&path, text).unwrap();
    path
}

#[derive(Clone, Default)]
struct SharedVault(Arc<MemoryVault>);

impl Vault for SharedVault {
    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        self.0.get(service, account)
    }
    fn set(&self, service: &str, account: &str, secret: &str) -> Result<(), String> {
        self.0.set(service, account, secret)
    }
    fn remove(&self, service: &str, account: &str) -> Result<(), String> {
        self.0.remove(service, account)
    }
}

fn run(words: &[&str], file: &std::path::Path, vault: &SharedVault) -> (i32, String, String) {
    let mut args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    args.extend([
        "--config".to_string(),
        file.display().to_string(),
        "--lang".to_string(),
        "en".to_string(),
    ]);
    let deps = Deps {
        keys: Keys {
            vault: Some(Box::new(vault.clone())),
            env: Vec::new(),
        },
        read_line: Box::new(|| Some(KEY.to_string())),
    };
    let o = mine_cli::run(&args, None, deps);
    (o.code, o.out, o.err)
}

#[test]
fn the_four_families_are_read_over_tcp_into_one_view() {
    let servers = [
        serve(Kind::Moonraker, Start::Printing),
        serve(Kind::OctoPrint, Start::Idle),
        serve(Kind::PrusaLinkDigest, Start::Printing),
        serve(Kind::Duet, Start::Idle),
    ];
    let text = format!(
        "myprinters_network = on\n{}{}{}{}",
        line(1, "moonraker", &servers[0]),
        line(2, "octoprint", &servers[1]),
        line(3, "prusalink", &servers[2]),
        line(4, "duet", &servers[3]),
    );
    let c = config(&text);
    let readings = my_printers::read_all(&c.mine, &keys(KEY));
    let rows = my_printers::rows(&readings, Lang::En);
    let status: Vec<FleetStatus> = rows.iter().map(|r| r.status).collect();
    assert!(
        matches!(
            status[..],
            [
                FleetStatus::Printing(_),
                FleetStatus::Idle,
                FleetStatus::Printing(_),
                FleetStatus::Idle
            ]
        ),
        "{rows:?}"
    );
    assert_eq!(rows[0].job.as_deref(), Some("part.gcode"));
    assert_eq!(
        fleet_view::summary(&rows, Lang::En),
        "4 printers: 2 printing, 2 idle, 0 offline, 0 stopped"
    );
    // only questions, and the board gets its session back
    for s in &servers {
        assert!(s.changes().is_empty(), "{:?}", s.requests());
    }
    let duet = servers[3].requests();
    assert!(
        duet.last().unwrap().starts_with("GET /rr_disconnect"),
        "{duet:?}"
    );
    assert!(!format!("{readings:?}{rows:?}").contains(KEY));
}

#[test]
fn a_wrong_key_needs_attention_and_a_silent_address_is_offline() {
    let moon = serve(Kind::Moonraker, Start::Idle);
    let prusa = serve(Kind::PrusaLinkDigest, Start::Idle);
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().to_string()
    };
    let text = format!(
        "myprinters_network = on\n{}{}myprinter_3_family = moonraker\nmyprinter_3_address = {closed}\nmyprinter_4_name = half\n",
        line(1, "moonraker", &moon),
        line(2, "prusalink", &prusa),
    );
    let rows = my_printers::rows(
        &my_printers::read_all(&config(&text).mine, &keys("wrong")),
        Lang::En,
    );
    let status: Vec<FleetStatus> = rows.iter().map(|r| r.status).collect();
    assert_eq!(
        status,
        [
            FleetStatus::Attention,
            FleetStatus::Attention,
            FleetStatus::Offline,
            FleetStatus::Offline
        ],
        "{rows:?}"
    );
    assert_eq!(rows[3].note.as_deref(), Some(W::Incomplete.tr(Lang::En)));
    // a wrong password is not tried again and again
    assert!(prusa.requests().len() <= 2, "{:?}", prusa.requests());
}

#[test]
fn nothing_is_sent_while_the_switches_are_off_or_without_the_yes() {
    let s = serve(Kind::Moonraker, Start::Printing);
    let list = line(1, "moonraker", &s);
    let off = config(&list);
    assert!(my_printers::read_all(&off.mine, &keys(KEY)).is_empty());
    let cases = [
        (off, true, W::NetworkOff),
        (
            config(&format!("myprinters_network = on\n{list}")),
            true,
            W::OrdersOff,
        ),
        (config(&format!("{ON}{list}")), false, W::Confirm),
    ];
    for (c, yes, why) in cases {
        for order in [Order::Pause, Order::Stop, Order::Start("part.gcode".into())] {
            let e = my_printers::give(&c, &keys(KEY), "p1", &order, yes, Lang::En).unwrap_err();
            assert_eq!(e, why.tr(Lang::En));
        }
    }
    assert!(s.requests().is_empty(), "{:?}", s.requests());
}

#[test]
fn a_confirmed_order_reaches_the_printer_only_in_a_state_that_takes_it() {
    for (kind, family) in [
        (Kind::PrusaLinkDigest, "prusalink"),
        (Kind::Duet, "duet"),
        (Kind::Moonraker, "moonraker"),
        (Kind::OctoPrint, "octoprint"),
    ] {
        let s = serve(kind, Start::Printing);
        let c = config(&format!("{ON}{}", line(1, family, &s)));
        let give = |o: Order| my_printers::give(&c, &keys(KEY), "1", &o, true, Lang::En);
        // it is printing: it cannot be resumed and no other print starts
        assert!(give(Order::Resume).is_err(), "{family}");
        assert!(give(Order::Start("part.gcode".into())).is_err(), "{family}");
        assert!(s.changes().is_empty(), "{family} {:?}", s.requests());
        give(Order::Pause).unwrap_or_else(|e| panic!("{family}: {e}"));
        give(Order::Resume).unwrap_or_else(|e| panic!("{family}: {e}"));
        give(Order::Cancel).unwrap_or_else(|e| panic!("{family}: {e}"));
        assert!(!s.changes().is_empty(), "{family}");
    }
}

#[test]
fn a_file_is_checked_against_the_profile_before_it_is_sent() {
    let s = serve(Kind::Duet, Start::Idle);
    let base = format!("{ON}{}", line(1, "duet", &s));
    let upload = |data: &str, name: &str| Order::Upload {
        name: name.to_string(),
        data: data.as_bytes().to_vec(),
        start: true,
    };
    let c = config(&base);
    let e = my_printers::give(
        &c,
        &keys(KEY),
        "p1",
        &upload("G28\n", "a.gcode"),
        true,
        Lang::En,
    )
    .unwrap_err();
    assert_eq!(e, W::NoProfile.tr(Lang::En));
    let c = config(&format!("{base}myprinter_1_profile = prusa-mk4\n"));
    let give = |o: Order| my_printers::give(&c, &keys(KEY), "p1", &o, true, Lang::En);
    let hot = give(upload("M104 S999\n", "hot.gcode")).unwrap_err();
    assert!(hot.starts_with("1: "), "{hot}");
    assert_eq!(
        give(upload("x", "model.3mf")).unwrap_err(),
        W::OnlyText.tr(Lang::En)
    );
    assert!(s.requests().is_empty(), "{:?}", s.requests());
    give(upload("G28\n", "a.gcode")).unwrap();
    let sent = s.requests();
    assert!(
        sent.iter()
            .any(|r| r.starts_with("POST /rr_upload?name=") && r.contains("&crc32=")),
        "{sent:?}"
    );
    assert!(sent.iter().any(|r| r.contains("M32")), "{sent:?}");
}

#[test]
fn a_file_goes_to_prusalink_once_with_its_digest_sign_in() {
    let s = serve(Kind::PrusaLinkDigest, Start::Idle);
    let id = "prusa-mk4";
    let c = config(&format!(
        "{ON}{}myprinter_1_profile = {id}\n",
        line(1, "prusalink", &s)
    ));
    let order = Order::Upload {
        name: "a.gcode".to_string(),
        data: b"G28\n".to_vec(),
        start: false,
    };
    my_printers::give(&c, &keys(KEY), "p1", &order, true, Lang::En).unwrap();
    let puts = s
        .requests()
        .iter()
        .filter(|r| r.starts_with("PUT "))
        .count();
    assert_eq!(puts, 1, "{:?}", s.requests());
}

#[test]
fn the_key_is_typed_once_kept_in_the_keychain_and_never_shown_or_written() {
    let s = serve(Kind::OctoPrint, Start::Idle);
    let text = format!("myprinters_network = on\n{}", line(1, "octoprint", &s));
    let file = settings_file("key", &text);
    let vault = SharedVault::default();
    let (code, out, _) = run(&["status"], &file, &vault);
    assert_eq!(code, 0);
    assert!(out.contains("Needs attention"), "{out}");
    let (code, out, err) = run(&["set-key", "p1"], &file, &vault);
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains(KEY), "{out}");
    let (code, out, err) = run(&["status"], &file, &vault);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("1 printers: 0 printing, 1 idle"), "{out}");
    assert!(out.contains("never against a real printer"), "{out}");
    assert!(!out.contains(KEY) && !err.contains(KEY));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    // another address does not get the key of this one
    let c = config(&text.replace(&s.address, "127.0.0.1:1"));
    let held = Keys {
        vault: Some(Box::new(vault.clone())),
        env: Vec::new(),
    };
    assert!(held.of(&c.mine.list[0]).is_empty());
    let (code, _, _) = run(&["forget-key", "1"], &file, &vault);
    assert_eq!(code, 0);
    assert!(held.of(&config(&text).mine.list[0]).is_empty());
    let _ = std::fs::remove_file(file);
}

#[test]
fn the_command_lists_without_connecting_and_refuses_what_it_does_not_know() {
    let s = serve(Kind::Duet, Start::Idle);
    let file = settings_file("list", &line(2, "duet", &s));
    let vault = SharedVault::default();
    let (code, out, _) = run(&["list"], &file, &vault);
    assert_eq!(code, 0);
    assert!(out.starts_with("2  p2  duet  http://127.0.0.1:"), "{out}");
    let (code, _, err) = run(&["status"], &file, &vault);
    assert_eq!(code, 1);
    assert!(err.contains("myprinters_network"), "{err}");
    for bad in [
        &["dance"][..],
        &[],
        &["pause"],
        &["status", "--start"],
        &["status", "--force"],
    ] {
        assert_eq!(run(bad, &file, &vault).0, 2, "{bad:?}");
    }
    assert!(s.requests().is_empty());
    let empty = settings_file("empty", "");
    let (code, out, _) = run(&["status"], &empty, &vault);
    assert_eq!(code, 0);
    assert!(out.contains("myprinter_1_address"), "{out}");
    // no printer answers: one address where nothing listens and one entry that is not complete. The list is shown and the code says it failed
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().to_string()
    };
    let gone = format!(
        "myprinters_network = on\nmyprinter_1_family = moonraker\nmyprinter_1_address = {closed}\nmyprinter_2_name = half\n"
    );
    let silent = settings_file("silent", &gone);
    let (code, out, err) = run(&["status"], &silent, &vault);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("2 offline"), "{out}");
    assert!(err.contains(W::NoneAnswered.tr(Lang::En)), "{err}");
    // one that answers is enough
    let one = settings_file("one", &format!("{gone}{}", line(3, "duet", &s)));
    let (code, out, err) = run(&["status"], &one, &vault);
    assert_eq!(code, 0, "{out}{err}");
    for f in [file, empty, silent, one] {
        let _ = std::fs::remove_file(f);
    }
}

#[test]
fn the_settings_of_the_list_are_checked_line_by_line() {
    for bad in [
        "myprinters_network = yes please",
        "myprinter_0_name = a",
        "myprinter_33_name = a",
        "myprinter_1_family = cura",
        "myprinter_1_address = http://user:pass@host",
        "myprinter_1_address = https://user:pass@host",
        "myprinter_1_address = https://host/path",
        "myprinter_1_fingerprint = ab12",
        "myprinter_1_auth = none",
        "myprinter_1_password = x",
    ] {
        assert!(AppConfig::from_text(bad).is_err(), "{bad}");
    }
    let c = config("myprinter_3_name = c\nmyprinter_1_name = a\nmyprinter_3_family = duet\n");
    let order: Vec<u8> = c.mine.list.iter().map(|e| e.n).collect();
    assert_eq!(order, [1, 3]);
    assert_eq!(c.mine.find("c").unwrap().n, 3);
    assert!(!c.mine.network && !c.mine.orders && !c.mine.tls);
    // an https address may be written; it is not connected to until the switch and the fingerprint are there
    assert!(AppConfig::from_text("myprinter_1_address = https://host").is_ok());
}

#[test]
fn a_reading_beside_the_window_arrives_and_is_not_started_twice() {
    let s = serve(Kind::Moonraker, Start::Idle);
    let c = config(&format!(
        "myprinters_network = on\n{}",
        line(1, "moonraker", &s)
    ));
    let mut session = Session::default();
    session.start(&c.mine, || keys(KEY));
    assert!(session.busy());
    session.start(&c.mine, || keys(KEY));
    let started = Instant::now();
    while session.poll() {
        assert!(started.elapsed() < Duration::from_secs(20), "no answer");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(!session.busy() && session.readings.len() == 1);
    let mut off = Session::default();
    off.start(&config("").mine, Keys::default);
    assert!(!off.busy());
}

#[test]
fn every_word_of_my_printers_exists_in_the_eight_languages_with_the_same_places() {
    for w in W::ALL {
        let places = w.tr(Lang::En).matches("{}").count();
        for lang in Lang::ALL {
            let t = w.tr(lang);
            assert!(!t.trim().is_empty(), "{w:?} {lang:?}");
            assert_eq!(t.matches("{}").count(), places, "{w:?} {lang:?}");
        }
    }
}

fn https_line(family: &str, server: &Server, fingerprint: &str) -> String {
    format!(
        "myprinter_1_name = p1\nmyprinter_1_family = {family}\nmyprinter_1_address = https://{}\nmyprinter_1_fingerprint = {fingerprint}\n",
        server.address
    )
}

#[test]
fn an_https_printer_is_read_only_with_the_switch_on_and_the_pinned_certificate() {
    let (server, fingerprint) = serve_tls(Kind::Moonraker);
    let plain = format!("{ON}{}", https_line("moonraker", &server, &fingerprint));
    // the switch is off by default: nothing is connected to
    let off = config(&plain);
    assert!(!off.mine.tls);
    let readings = my_printers::read_all(&off.mine, &keys(KEY));
    assert_eq!(readings[0].blocked, Some(W::TlsOff));
    assert!(readings[0].outcome.is_none());
    // switched on with no fingerprint: refused, never any certificate
    let unpinned = config(&format!(
        "{ON}myprinters_tls = on\n{}",
        https_line("moonraker", &server, "")
    ));
    let readings = my_printers::read_all(&unpinned.mine, &keys(KEY));
    assert_eq!(readings[0].blocked, Some(W::NoPin));
    // another certificate: nothing of the request, the key included, reaches the server
    let other = config(&format!(
        "{ON}myprinters_tls = on\n{}",
        https_line("moonraker", &server, &"a".repeat(64))
    ));
    let readings = my_printers::read_all(&other.mine, &keys(KEY));
    assert!(matches!(readings[0].outcome, Some(Err(_))));
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    // the pinned one
    let on = config(&format!("myprinters_tls = on\n{plain}"));
    let readings = my_printers::read_all(&on.mine, &keys(KEY));
    assert!(matches!(readings[0].outcome, Some(Ok(_))), "{readings:?}");
    assert!(!server.requests().is_empty());
    assert!(server.changes().is_empty(), "{:?}", server.changes());
}

#[test]
fn the_fingerprint_command_shows_the_certificate_and_sends_nothing() {
    let (server, fingerprint) = serve_tls(Kind::OctoPrint);
    let text = format!(
        "myprinters_network = on\nmyprinters_tls = on\n{}",
        https_line("octoprint", &server, "")
    );
    let file = settings_file("fingerprint", &text);
    let vault = SharedVault::default();
    let (code, out, err) = run(&["fingerprint", "1"], &file, &vault);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(&fingerprint), "{out}");
    assert!(server.requests().is_empty());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let _ = std::fs::remove_file(&file);
}
