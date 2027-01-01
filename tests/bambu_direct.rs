// =============================================================================
// EH3D-PHOENIX-3DP - tests/bambu_direct.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The direct link to a Bambu Lab printer from end to end, over real TLS on a socket of this computer: a simulated printer listens on 127.0.0.1 with a certificate it makes for
//! itself, and the command line and the thread of the window talk to it. No printer and no other computer is reached.

use eh3d_phoenix_3dp::bambu_direct::{
    keep_code, network_connectors, stored_code, with_line, DirectConfig, DirectLink, Outcome,
    Phase, Problem,
};
use eh3d_phoenix_3dp::bambu_directcli::{self, Deps};
use eh3d_phoenix_3dp::config::AppConfig;
use eh3d_serverclient::keychain::{MemoryVault, Vault};
use p3dp_core::Secret;
use p3dp_link::bambu_orders::{Axis, Order, Refusal};
use p3dp_link::mqtt;
use p3dp_link::pin::Fingerprint;
use p3dp_link::tls::sim::{Machine, SimPrinter};
use p3dp_link::tls::TlsConnector;
use p3dp_link::JobState;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SERIAL: &str = "01P00A123456789";
const CODE: &str = "Ab7Zk39Q";

/// What reached the simulated printer, over every connection.
#[derive(Debug, Default, Clone)]
struct Log {
    connections: u32,
    bytes: usize,
    controls: Vec<String>,
    orders: Vec<String>,
}

struct Printer {
    port: u16,
    fingerprint: String,
    machine: Arc<Mutex<Machine>>,
    log: Arc<Mutex<Log>>,
}

impl Printer {
    fn start() -> Printer {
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
        let machine = Arc::new(Mutex::new(Machine::idle()));
        let log = Arc::new(Mutex::new(Log::default()));
        let (m, l) = (machine.clone(), log.clone());
        thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(socket) = socket else { return };
                let (config, m, l) = (config.clone(), m.clone(), l.clone());
                thread::spawn(move || serve(socket, config, &m, &l));
            }
        });
        Printer {
            port,
            fingerprint,
            machine,
            log,
        }
    }

    fn log(&self) -> Log {
        self.log.lock().unwrap().clone()
    }

    fn settings(&self, extra: &str) -> String {
        format!(
            "bambu_direct = on\nbambu_host = 127.0.0.1\nbambu_port = {}\nbambu_serial = {SERIAL}\nbambu_fingerprint = {}\n{extra}",
            self.port, self.fingerprint
        )
    }
}

/// One connection: the bytes that come through TLS go to a printer made in memory, and what it answers goes back.
fn serve(
    mut socket: TcpStream,
    config: Arc<ServerConfig>,
    machine: &Mutex<Machine>,
    log: &Mutex<Log>,
) {
    let mut tls = ServerConnection::new(config).unwrap();
    if tls.complete_io(&mut socket).is_err() {
        return;
    }
    log.lock().unwrap().connections += 1;
    let _ = socket.set_read_timeout(Some(Duration::from_millis(20)));
    let mut stream = StreamOwned::new(tls, socket);
    let mut printer = SimPrinter::new(b"unused", SERIAL, CODE);
    printer.set_machine(machine.lock().unwrap().clone());
    let mut channel = printer.connect("sim", 8883).unwrap();
    let (mut controls, mut orders, mut bytes) = (0, 0, 0);
    let started = Instant::now();
    let mut buffer = [0u8; 4096];
    while started.elapsed() < Duration::from_secs(30) {
        match stream.read(&mut buffer) {
            Ok(0) => return,
            Ok(n) => {
                // a packet may come in pieces: the printer in memory joins them
                if channel.write_all(&buffer[..n]).is_err() {
                    return;
                }
                let seen = printer.seen();
                let mut log = log.lock().unwrap();
                log.bytes += seen.bytes - bytes;
                log.controls.extend_from_slice(&seen.controls[controls..]);
                log.orders.extend_from_slice(&seen.orders[orders..]);
                bytes = seen.bytes;
                controls = seen.controls.len();
                orders = seen.orders.len();
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        let mut out = Vec::new();
        let mut piece = [0u8; 512];
        while let Ok(n) = channel.read_some(&mut piece) {
            if n == 0 {
                break;
            }
            out.extend_from_slice(&piece[..n]);
        }
        if !out.is_empty() {
            // what goes back is whole packets of MQTT
            assert!(mqtt::decode(&out).is_ok());
            if stream
                .write_all(&out)
                .and_then(|()| stream.flush())
                .is_err()
            {
                return;
            }
        }
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "{what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn settings_file(name: &str, text: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "phoenix3dp-direct-{}-{name}.cfg",
        std::process::id()
    ));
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

fn deps(vault: &SharedVault, typed: &str) -> Deps {
    let typed = typed.to_string();
    Deps {
        connectors: None,
        vault: Some(Box::new(vault.clone())),
        env_code: None,
        read_line: Box::new(move || Some(typed.clone())),
    }
}

fn run(words: &str, config: &std::path::Path, vault: &SharedVault) -> (i32, String, String) {
    let mut args: Vec<String> = words.split_whitespace().map(str::to_string).collect();
    args.extend([
        "--config".to_string(),
        config.display().to_string(),
        "--lang".to_string(),
        "en".to_string(),
    ]);
    let o = bambu_directcli::run(&args, None, deps(vault, CODE));
    (o.code, o.out, o.err)
}

fn vault_with_code() -> SharedVault {
    let vault = SharedVault::default();
    keep_code(Some(&vault), SERIAL, CODE).unwrap();
    vault
}

#[test]
fn the_state_is_read_over_tls_with_the_pinned_certificate() {
    let printer = Printer::start();
    let config = settings_file("status", &printer.settings(""));
    let (code, out, err) = run("status", &config, &vault_with_code());
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("the printer, direct link"), "{out}");
    assert!(out.contains("never against a real printer"), "{out}");
    assert!(out.contains("Bed"), "{out}");
    assert!(!out.contains(CODE) && !err.contains(CODE));
    let log = printer.log();
    assert!(log.controls.is_empty() && log.orders.is_empty(), "{log:?}");
    let _ = std::fs::remove_file(config);
}

#[test]
fn the_code_is_typed_once_kept_in_the_keychain_and_never_written_to_the_file() {
    let printer = Printer::start();
    let config = settings_file("code", &printer.settings(""));
    let vault = SharedVault::default();
    let (code, _, err) = run("status", &config, &vault);
    assert_eq!(code, 1);
    assert!(err.contains("No access code"), "{err}");
    assert_eq!(printer.log().connections, 0);
    let (code, out, err) = run("set-code", &config, &vault);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("keychain") && !out.contains(CODE), "{out}");
    assert_eq!(stored_code(Some(&vault), SERIAL), Some(Secret::new(CODE)));
    assert!(!std::fs::read_to_string(&config).unwrap().contains(CODE));
    assert_eq!(run("status", &config, &vault).0, 0);
    assert_eq!(run("forget-code", &config, &vault).0, 0);
    assert_eq!(stored_code(Some(&vault), SERIAL), None);
    let _ = std::fs::remove_file(config);
}

#[test]
fn another_certificate_is_refused_before_one_byte_is_sent() {
    let printer = Printer::start();
    let other = Fingerprint::of_der(b"another certificate").to_hex();
    let config = settings_file(
        "wrong",
        &with_line(&printer.settings(""), "bambu_fingerprint", &other),
    );
    for words in ["status", "stop"] {
        let (code, _, err) = run(words, &config, &vault_with_code());
        assert_eq!(code, 1, "{words}");
        assert!(err.contains("Nothing was sent"), "{err}");
    }
    thread::sleep(Duration::from_millis(100));
    assert_eq!(printer.log().bytes, 0);
    let _ = std::fs::remove_file(config);
}

#[test]
fn the_fingerprint_can_be_read_without_sending_anything() {
    let printer = Printer::start();
    let config = settings_file("print", &printer.settings(""));
    let (code, out, err) = run("fingerprint", &config, &SharedVault::default());
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(&printer.fingerprint), "{out}");
    thread::sleep(Duration::from_millis(100));
    assert_eq!(printer.log().bytes, 0);
    let _ = std::fs::remove_file(config);
}

#[test]
fn the_certificate_of_the_first_connection_is_remembered_and_then_required() {
    let printer = Printer::start();
    let text = with_line(&printer.settings(""), "bambu_fingerprint", "");
    let config = settings_file("remember", &text);
    // without the switch, an unknown certificate is no connection
    let (code, _, err) = run("status", &config, &vault_with_code());
    assert_eq!(code, 1);
    assert!(err.contains("certificate"), "{err}");
    assert_eq!(printer.log().connections, 0);
    std::fs::write(
        &config,
        with_line(&text, "bambu_remember_certificate", "on"),
    )
    .unwrap();
    let (code, out, err) = run("status", &config, &vault_with_code());
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Certificate remembered"), "{out}");
    let saved = AppConfig::from_text(&std::fs::read_to_string(&config).unwrap()).unwrap();
    assert_eq!(
        saved.bambu.remembered_for_serial().map(|f| f.to_hex()),
        Some(printer.fingerprint.clone())
    );
    // another printer at another port, with its own certificate, is refused
    let other = Printer::start();
    let moved = with_line(
        &std::fs::read_to_string(&config).unwrap(),
        "bambu_port",
        &other.port.to_string(),
    );
    std::fs::write(&config, moved).unwrap();
    let (code, _, err) = run("status", &config, &vault_with_code());
    assert_eq!(code, 1);
    assert!(err.contains("Nothing was sent"), "{err}");
    assert_eq!(other.log().bytes, 0);
    assert_eq!(run("forget-certificate", &config, &vault_with_code()).0, 0);
    assert_eq!(run("status", &config, &vault_with_code()).0, 0);
    let _ = std::fs::remove_file(config);
}

#[test]
fn a_stop_is_sent_even_when_the_certificate_cannot_be_kept() {
    let printer = Printer::start();
    let text = with_line(&printer.settings(""), "bambu_fingerprint", "");
    let text = with_line(&text, "bambu_remember_certificate", "on");
    let config = settings_file("stop_unwritable", &text);
    // a folder where the file is written before it takes its place: the settings cannot be saved
    let block = format!("{}.tmp-{}", config.display(), std::process::id());
    std::fs::create_dir_all(&block).unwrap();
    let (code, out, err) = run("stop", &config, &vault_with_code());
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("warning:"), "{out}");
    wait_until("the stop", || {
        printer.log().controls.iter().any(|l| l.contains("stop"))
    });
    std::fs::remove_dir(&block).unwrap();
}

#[test]
fn orders_that_move_or_heat_need_their_switch_and_the_yes() {
    let printer = Printer::start();
    let config = settings_file("orders", &printer.settings(""));
    let vault = vault_with_code();
    for words in [
        "home --yes",
        "move X 5 --yes",
        "extrude 5 --yes",
        "nozzle 200 --yes",
        "start /cache/a.gcode --yes",
        "resume --yes",
    ] {
        let (code, _, err) = run(words, &config, &vault);
        assert_eq!(code, 1, "{words}");
        assert!(err.contains("switched off"), "{words}: {err}");
    }
    assert_eq!(printer.log().connections, 0);
    std::fs::write(
        &config,
        printer.settings("bambu_allow_motion = on\nbambu_allow_heat = on\n"),
    )
    .unwrap();
    let (code, _, err) = run("move X 5", &config, &vault);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--yes"), "{err}");
    assert_eq!(printer.log().connections, 0);
    let (code, out, err) = run("move X 5 --yes", &config, &vault);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Sent"), "{out}");
    wait_until("the move", || printer.log().orders.len() == 1);
    assert!(printer.log().orders[0].contains("G1 X5.00"));
    let (code, _, err) = run("move X 80 --yes", &config, &vault);
    assert_eq!(code, 1);
    assert!(err.contains("10 mm"), "{err}");
    printer.machine.lock().unwrap().gcode_state = "RUNNING".to_string();
    let (code, _, err) = run("home --yes", &config, &vault);
    assert_eq!(code, 1);
    assert!(err.contains("under way"), "{err}");
    assert_eq!(printer.log().orders.len(), 1);
    let _ = std::fs::remove_file(config);
}

#[test]
fn stop_pause_and_the_light_need_no_switch() {
    let printer = Printer::start();
    let config = settings_file("stop", &printer.settings(""));
    let vault = vault_with_code();
    for words in ["stop", "pause", "light on"] {
        let (code, _, err) = run(words, &config, &vault);
        assert_eq!(code, 0, "{words}: {err}");
    }
    // the light and, after the stop, the nozzle and the bed at zero
    wait_until("the orders", || {
        let log = printer.log();
        log.controls.len() == 2 && log.orders.len() == 3
    });
    let _ = std::fs::remove_file(config);
}

#[test]
fn a_command_that_is_not_one_or_a_link_that_is_off_does_nothing() {
    let printer = Printer::start();
    let config = settings_file(
        "off",
        &with_line(&printer.settings(""), "bambu_direct", "off"),
    );
    let vault = vault_with_code();
    for words in ["status", "stop", "fingerprint"] {
        let (code, _, err) = run(words, &config, &vault);
        assert_eq!(code, 1, "{words}");
        assert!(err.contains("switched off"), "{err}");
    }
    for words in ["", "jump", "move X", "move W 3", "stop now", "light"] {
        assert_eq!(run(words, &config, &vault).0, 2, "{words}");
    }
    assert_eq!(printer.log().connections, 0);
    let _ = std::fs::remove_file(config);
}

fn open_link(printer: &Printer, extra: &str) -> (DirectLink, DirectConfig) {
    let config = AppConfig::from_text(&printer.settings(extra))
        .unwrap()
        .bambu;
    let target = config.target(Some(Secret::new(CODE))).unwrap();
    let link = DirectLink::start(target, &config, network_connectors(5));
    (link, config)
}

#[test]
fn the_open_link_reads_asks_before_it_moves_and_stops_at_once() {
    let printer = Printer::start();
    let (link, _) = open_link(&printer, "bambu_allow_motion = on\n");
    wait_until("the first report", || {
        link.snapshot().state.state == Some(JobState::Idle)
    });
    assert_eq!(link.snapshot().phase, Phase::Connected);
    assert_eq!(link.order(Order::Home, false), Err(Refusal::NotConfirmed));
    assert!(matches!(
        link.order(Order::Extrude { mm: 2.0 }, true),
        Err(Refusal::SwitchedOff(_))
    ));
    assert!(printer.log().orders.is_empty());
    let step = Order::Move {
        axis: Axis::Z,
        mm: 1.0,
    };
    link.order(step, true).unwrap();
    wait_until("the move", || printer.log().orders.len() == 1);
    // the stop needs no yes; it goes on the open conversation and on a connection of its own
    let before = printer.log().connections;
    link.order(Order::Stop, false).unwrap();
    wait_until("the two stops", || {
        printer.log().controls == vec!["stop", "stop"]
    });
    assert_eq!(printer.log().connections, before + 1);
    // the move, and the heaters at zero on each of the two ways of the stop
    wait_until("the heaters off", || printer.log().orders.len() == 5);
    let orders = printer.log().orders;
    for heater in ["M104 S0", "M140 S0"] {
        assert_eq!(orders.iter().filter(|o| o.contains(heater)).count(), 2);
    }
    wait_until("the outcome", || {
        matches!(link.snapshot().outcome, Some(Outcome::Sent(_)))
    });
    link.close();
}

#[test]
fn a_wrong_code_or_certificate_ends_the_link_and_no_order_is_kept_for_later() {
    let printer = Printer::start();
    let mut config = AppConfig::from_text(&printer.settings("")).unwrap().bambu;
    let target = config.target(Some(Secret::new("Zz0Yy9Xx"))).unwrap();
    let link = DirectLink::start(target, &config, network_connectors(5));
    wait_until("the refusal", || link.snapshot().phase == Phase::Closed);
    assert_eq!(link.snapshot().problem, Some(Problem::BadCode));
    assert_eq!(link.order(Order::Pause, true), Err(Refusal::NotConnected));
    link.close();
    config.fingerprint = Fingerprint::of_der(b"another").to_hex();
    let target = config.target(Some(Secret::new(CODE))).unwrap();
    let link = DirectLink::start(target, &config, network_connectors(5));
    wait_until("the refusal", || link.snapshot().phase == Phase::Closed);
    assert_eq!(
        link.snapshot().problem,
        Some(Problem::WrongCertificate(printer.fingerprint.clone()))
    );
    link.close();
}

#[test]
fn everything_is_off_by_default_and_the_settings_read_back() {
    let d = DirectConfig::default();
    assert!(!d.enabled && !d.remember_certificate);
    assert!(!d.switches.heat && !d.switches.motion && !d.switches.extrusion && !d.switches.job);
    assert_eq!(d.target(None).unwrap_err(), Problem::Off);
    let mut c = AppConfig::default();
    c.bambu.enabled = true;
    c.bambu.host = "printer.local".to_string();
    c.bambu.serial = SERIAL.to_string();
    c.bambu.switches.motion = true;
    c.bambu.limits.max_move_mm = 2.5;
    assert_eq!(
        AppConfig::from_text(&c.to_text(true)).unwrap().bambu,
        c.bambu
    );
    // there is no key that would put the access code in the file
    assert!(AppConfig::from_text("bambu_access_code = Ab7Zk39Q\n").is_err());
    for bad in [
        "bambu_host = a/b",
        "bambu_serial = no",
        "bambu_fingerprint = 12",
        "bambu_max_move_mm = 500",
        "bambu_max_nozzle_c = 900",
        "bambu_refresh_s = 1",
        "bambu_allow_motion = maybe",
    ] {
        assert!(AppConfig::from_text(bad).is_err(), "{bad}");
    }
}
