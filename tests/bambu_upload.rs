// =============================================================================
// EH3D-PHOENIX-3DP - tests/bambu_upload.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The upload of a file, the start of a project and the camera of the direct link to a Bambu Lab printer, from end to end over real TLS on sockets of this computer: a simulated
//! printer listens on 127.0.0.1 (the MQTT line, the FTP over TLS with its data connections, and the camera) with a certificate it makes for itself, and the command line talks to
//! it. No printer and no other computer is reached.

use eh3d_phoenix_3dp::bambu_direct::{keep_code, network_connectors, with_line, DirectConfig};
use eh3d_phoenix_3dp::bambu_directcli::{self, Deps};
use eh3d_phoenix_3dp::bambu_files::{
    start_list, start_picture, start_plates, start_upload, Job, Progress,
};
use eh3d_phoenix_3dp::config::AppConfig;
use eh3d_phoenix_3dp::i18n::Lang;
use eh3d_serverclient::keychain::{MemoryVault, Vault};
use p3dp_core::{Limits, Secret};
use p3dp_formats::gcode3mf;
use p3dp_link::mqtt;
use p3dp_link::pin::Fingerprint;
use p3dp_link::tls::sim::{Machine, SimPrinter};
use p3dp_link::tls::TlsConnector;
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

/// How the FTP of the simulated printer behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ftp {
    Good,
    /// Points the data connection at another address.
    PasvElsewhere,
    RefuseStor,
    /// Refuses the password.
    WrongPassword,
    /// Reads a little of the file and then drops both connections.
    CutData,
}

/// How the camera of the simulated printer behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cam {
    Good,
    /// Closes the line after the greeting.
    HangsUp,
    /// Sends bytes that are not pictures.
    Garbage,
    /// Says that the first picture is gigantic.
    HugeSize,
}

#[derive(Debug, Default, Clone)]
struct Log {
    mqtt_connections: u32,
    mqtt_bytes: usize,
    orders: Vec<String>,
    ftp_connections: u32,
    ftp_commands: Vec<String>,
    stored: Vec<(String, Vec<u8>)>,
    cam_connections: u32,
    greetings: Vec<Vec<u8>>,
}

struct Printer {
    mqtt_port: u16,
    ftp_port: u16,
    cam_port: u16,
    fingerprint: String,
    machine: Arc<Mutex<Machine>>,
    log: Arc<Mutex<Log>>,
    ftp: Arc<Mutex<Ftp>>,
    cam: Arc<Mutex<Cam>>,
}

fn listen(accept: impl Fn(TcpStream) + Send + Sync + 'static) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let accept = Arc::new(accept);
    thread::spawn(move || {
        for socket in listener.incoming() {
            let Ok(socket) = socket else { return };
            let accept = accept.clone();
            thread::spawn(move || accept(socket));
        }
    });
    port
}

fn handshake(
    socket: TcpStream,
    config: &Arc<ServerConfig>,
) -> Option<StreamOwned<ServerConnection, TcpStream>> {
    let mut socket = socket;
    let _ = socket.set_read_timeout(Some(Duration::from_secs(5)));
    let mut tls = ServerConnection::new(config.clone()).unwrap();
    tls.complete_io(&mut socket).ok()?;
    Some(StreamOwned::new(tls, socket))
}

fn say(stream: &mut StreamOwned<ServerConnection, TcpStream>, line: &str) {
    let _ = stream.write_all(format!("{line}\r\n").as_bytes());
    let _ = stream.flush();
}

fn read_line(stream: &mut StreamOwned<ServerConnection, TcpStream>) -> Option<String> {
    let mut line = Vec::new();
    let mut one = [0u8; 1];
    while line.len() < 512 {
        match stream.read(&mut one) {
            Ok(1) => {
                line.push(one[0]);
                if line.ends_with(b"\r\n") {
                    line.truncate(line.len() - 2);
                    return Some(String::from_utf8_lossy(&line).into_owned());
                }
            }
            _ => return None,
        }
    }
    None
}

fn jpeg(n: usize) -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
    v.resize(n - 2, 0x22);
    v.extend_from_slice(&[0xFF, 0xD9]);
    v
}

fn framed(picture: &[u8]) -> Vec<u8> {
    let mut v = (picture.len() as u32).to_le_bytes().to_vec();
    v.extend_from_slice(&[0u8; 12]);
    v.extend_from_slice(picture);
    v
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
        let machine = Arc::new(Mutex::new(Machine::idle()));
        let log = Arc::new(Mutex::new(Log::default()));
        let ftp = Arc::new(Mutex::new(Ftp::Good));
        let cam = Arc::new(Mutex::new(Cam::Good));
        let mqtt_port = {
            let (config, machine, log) = (config.clone(), machine.clone(), log.clone());
            listen(move |socket| serve_mqtt(socket, &config, &machine, &log))
        };
        let ftp_port = {
            let (config, log, ftp) = (config.clone(), log.clone(), ftp.clone());
            listen(move |socket| {
                let mode = *ftp.lock().unwrap();
                serve_ftp(socket, &config, mode, &log);
            })
        };
        let cam_port = {
            let (config, log, cam) = (config, log.clone(), cam.clone());
            listen(move |socket| {
                let mode = *cam.lock().unwrap();
                serve_camera(socket, &config, mode, &log);
            })
        };
        Printer {
            mqtt_port,
            ftp_port,
            cam_port,
            fingerprint,
            machine,
            log,
            ftp,
            cam,
        }
    }

    fn log(&self) -> Log {
        self.log.lock().unwrap().clone()
    }

    fn settings(&self, extra: &str) -> String {
        format!(
            "bambu_direct = on\nbambu_host = 127.0.0.1\nbambu_port = {}\nbambu_ftps_port = {}\nbambu_camera_port = {}\nbambu_serial = {SERIAL}\nbambu_fingerprint = {}\n{extra}",
            self.mqtt_port, self.ftp_port, self.cam_port, self.fingerprint
        )
    }

    fn untouched(&self) -> bool {
        let l = self.log();
        l.mqtt_connections == 0 && l.ftp_connections == 0 && l.cam_connections == 0
    }
}

/// The MQTT line: the bytes that come through TLS go to a printer made in memory.
fn serve_mqtt(
    socket: TcpStream,
    config: &Arc<ServerConfig>,
    machine: &Mutex<Machine>,
    log: &Mutex<Log>,
) {
    let Some(mut stream) = handshake(socket, config) else {
        return;
    };
    log.lock().unwrap().mqtt_connections += 1;
    let _ = stream
        .sock
        .set_read_timeout(Some(Duration::from_millis(20)));
    let mut printer = SimPrinter::new(b"unused", SERIAL, CODE);
    printer.set_machine(machine.lock().unwrap().clone());
    let mut channel = printer.connect("sim", 8883).unwrap();
    let (mut orders, mut bytes) = (0, 0);
    let started = Instant::now();
    let mut buffer = [0u8; 4096];
    while started.elapsed() < Duration::from_secs(30) {
        match stream.read(&mut buffer) {
            Ok(0) => return,
            Ok(n) => {
                if channel.write_all(&buffer[..n]).is_err() {
                    return;
                }
                let seen = printer.seen();
                let mut log = log.lock().unwrap();
                log.mqtt_bytes += seen.bytes - bytes;
                log.orders.extend_from_slice(&seen.orders[orders..]);
                bytes = seen.bytes;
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

/// The FTP over TLS: the control connection, and the data connection that is accepted when STOR comes.
fn serve_ftp(socket: TcpStream, config: &Arc<ServerConfig>, mode: Ftp, log: &Mutex<Log>) {
    let Some(mut stream) = handshake(socket, config) else {
        return;
    };
    log.lock().unwrap().ftp_connections += 1;
    say(&mut stream, "220 Welcome");
    let mut listener: Option<TcpListener> = None;
    while let Some(line) = read_line(&mut stream) {
        let (verb, arg) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        log.lock().unwrap().ftp_commands.push(if verb == "PASS" {
            "PASS ***".to_string()
        } else {
            line.clone()
        });
        match verb {
            "USER" => say(&mut stream, "331 Password required"),
            "PASS" => {
                if mode == Ftp::WrongPassword || arg != CODE {
                    say(&mut stream, "530 Login incorrect");
                } else {
                    say(&mut stream, "230 Logged in");
                }
            }
            "PBSZ" | "PROT" | "TYPE" => say(&mut stream, "200 Ok"),
            "PASV" => {
                let l = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = l.local_addr().unwrap().port();
                let host = if mode == Ftp::PasvElsewhere {
                    "10,0,0,9"
                } else {
                    "127,0,0,1"
                };
                listener = Some(l);
                say(
                    &mut stream,
                    &format!(
                        "227 Entering Passive Mode ({host},{},{})",
                        port / 256,
                        port % 256
                    ),
                );
            }
            "STOR" => {
                if mode == Ftp::RefuseStor {
                    say(&mut stream, "550 Permission denied");
                    continue;
                }
                let Some(l) = listener.take() else {
                    say(&mut stream, "425 No data connection");
                    continue;
                };
                l.set_nonblocking(true).unwrap();
                let started = Instant::now();
                let data_socket = loop {
                    match l.accept() {
                        Ok((s, _)) => break s,
                        Err(_) if started.elapsed() < Duration::from_secs(5) => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => return,
                    }
                };
                data_socket.set_nonblocking(false).unwrap();
                let Some(mut data) = handshake(data_socket, config) else {
                    return;
                };
                say(&mut stream, "150 Ok to send data");
                let mut got = Vec::new();
                let mut chunk = [0u8; 8192];
                while got.len() < 64 << 20 {
                    match data.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            got.extend_from_slice(&chunk[..n]);
                            if mode == Ftp::CutData && got.len() > 1000 {
                                return;
                            }
                        }
                    }
                }
                // the end of the file is the end of the data connection: this side ends it too before it answers
                data.conn.send_close_notify();
                let _ = data.flush();
                drop(data);
                log.lock().unwrap().stored.push((arg.to_string(), got));
                say(&mut stream, "226 Transfer complete");
            }
            "LIST" | "RETR" => {
                let body: Vec<u8> = if verb == "LIST" {
                    let mut text = String::from("drwxr-xr-x 2 ftp ftp 4096 Dec 17 10:00 cache\r\n");
                    for (n, d) in STORAGE {
                        text.push_str(&format!(
                            "-rw-r--r-- 1 ftp ftp {} Dec 17 10:00 {n}\r\n",
                            d.len()
                        ));
                    }
                    text.into_bytes()
                } else if let Some((_, d)) = STORAGE.iter().find(|(n, _)| *n == arg) {
                    d.to_vec()
                } else {
                    say(&mut stream, "550 No such file");
                    continue;
                };
                let Some(l) = listener.take() else {
                    say(&mut stream, "425 No data connection");
                    continue;
                };
                l.set_nonblocking(true).unwrap();
                let started = Instant::now();
                let data_socket = loop {
                    match l.accept() {
                        Ok((s, _)) => break s,
                        Err(_) if started.elapsed() < Duration::from_secs(5) => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => return,
                    }
                };
                data_socket.set_nonblocking(false).unwrap();
                let Some(mut data) = handshake(data_socket, config) else {
                    return;
                };
                say(&mut stream, "150 Here it comes");
                let _ = data.write_all(&body);
                data.conn.send_close_notify();
                let _ = data.flush();
                drop(data);
                say(&mut stream, "226 Transfer complete");
            }
            "QUIT" => {
                say(&mut stream, "221 Goodbye");
                return;
            }
            _ => say(&mut stream, "500 What?"),
        }
    }
}

/// What is on the storage of the simulated printer: the name and the bytes.
const STORAGE: &[(&str, &[u8])] = &[
    (
        "cube v2.gcode.3mf",
        b"PK\x03\x04the first package of the storage",
    ),
    ("old.gcode", b"G28\nG1 X10\n"),
    ("notes.txt", b"not a print file"),
];

/// The camera: the greeting is read and checked, and then the pictures.
fn serve_camera(socket: TcpStream, config: &Arc<ServerConfig>, mode: Cam, log: &Mutex<Log>) {
    let Some(mut stream) = handshake(socket, config) else {
        return;
    };
    log.lock().unwrap().cam_connections += 1;
    let mut hello = [0u8; 80];
    if stream.read_exact(&mut hello).is_err() {
        return;
    }
    log.lock().unwrap().greetings.push(hello.to_vec());
    let mut want = [0u8; 80];
    want[0..4].copy_from_slice(&0x40u32.to_le_bytes());
    want[4..8].copy_from_slice(&0x3000u32.to_le_bytes());
    want[16..20].copy_from_slice(b"bblp");
    want[48..48 + CODE.len()].copy_from_slice(CODE.as_bytes());
    if hello != want || mode == Cam::HangsUp {
        // the line is ended in the proper way, so that what the program sees does not depend on the system
        stream.conn.send_close_notify();
        let _ = stream.flush();
        return;
    }
    let flow = match mode {
        Cam::Garbage => vec![0x5Au8; 64],
        Cam::HugeSize => {
            let mut v = u32::MAX.to_le_bytes().to_vec();
            v.extend_from_slice(&[0u8; 60]);
            v
        }
        _ => {
            let mut v = framed(&jpeg(2000));
            v.extend(framed(&jpeg(500)));
            v
        }
    };
    let _ = stream.write_all(&flow);
    let _ = stream.flush();
    thread::sleep(Duration::from_millis(300));
}

fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("phoenix3dp-upload-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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

fn vault_with_code() -> SharedVault {
    let vault = SharedVault::default();
    keep_code(Some(&vault), SERIAL, CODE).unwrap();
    vault
}

fn run(words: &str, config: &std::path::Path) -> (i32, String, String) {
    let mut args: Vec<String> = words.split_whitespace().map(str::to_string).collect();
    args.extend([
        "--config".to_string(),
        config.display().to_string(),
        "--lang".to_string(),
        "en".to_string(),
    ]);
    let vault = vault_with_code();
    let deps = Deps {
        connectors: None,
        vault: Some(Box::new(vault)),
        env_code: None,
        read_line: Box::new(|| Some(CODE.to_string())),
    };
    let o = bambu_directcli::run(&args, None, deps);
    assert!(
        !o.out.contains(CODE) && !o.err.contains(CODE),
        "the code is shown"
    );
    (o.code, o.out, o.err)
}

fn project(n: usize) -> Vec<u8> {
    let mut v = b"PK\x03\x04".to_vec();
    v.extend((0..n).map(|i| (i % 251) as u8));
    v
}

/// The file in a folder of its own, and the settings with the upload switched on.
fn setup(
    printer: &Printer,
    name: &str,
    file: &str,
    data: &[u8],
    extra: &str,
) -> (PathBuf, PathBuf) {
    let dir = work_dir(name);
    let path = dir.join(file);
    std::fs::write(&path, data).unwrap();
    let config = dir.join("settings.cfg");
    std::fs::write(
        &config,
        printer.settings(&format!("bambu_allow_upload = on\n{extra}")),
    )
    .unwrap();
    (path, config)
}

fn clean(dir: &std::path::Path) {
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_project_is_uploaded_over_tls_to_the_pinned_certificate_and_arrives_whole() {
    let printer = Printer::start();
    let data = project(300_000);
    let (path, config) = setup(&printer, "good", "cube.gcode.3mf", &data, "");
    let (code, out, err) = run(&format!("upload {} --yes", path.display()), &config);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("Uploaded cube.gcode.3mf (300004 bytes)"),
        "{out}"
    );
    let log = printer.log();
    assert_eq!(log.stored.len(), 1);
    assert_eq!(log.stored[0].0, "cube.gcode.3mf");
    assert!(log.stored[0].1 == data, "the file is not whole");
    let verbs: Vec<&str> = log
        .ftp_commands
        .iter()
        .map(|c| c.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        verbs,
        ["USER", "PASS", "PBSZ", "PROT", "TYPE", "PASV", "STOR", "QUIT"]
    );
    assert!(log.ftp_commands.contains(&"PROT P".to_string()));
    // the state was read first, over the MQTT line, and nothing was ordered there
    assert_eq!(log.mqtt_connections, 1);
    assert!(log.orders.is_empty());
    assert!(!std::fs::read_to_string(&config).unwrap().contains(CODE));
    clean(path.parent().unwrap());
}

#[test]
fn an_upload_is_off_by_default_and_needs_the_yes() {
    let printer = Printer::start();
    let dir = work_dir("off");
    let path = dir.join("a.3mf");
    std::fs::write(&path, project(100)).unwrap();
    let config = dir.join("settings.cfg");
    std::fs::write(&config, printer.settings("")).unwrap();
    let (code, _, err) = run(&format!("upload {} --yes", path.display()), &config);
    assert_eq!(code, 1);
    assert!(
        err.contains("switched off") && err.contains("bambu_allow_upload"),
        "{err}"
    );
    // the switch of the jobs does not open the upload
    std::fs::write(&config, printer.settings("bambu_allow_start = on\n")).unwrap();
    assert_eq!(
        run(&format!("upload {} --yes", path.display()), &config).0,
        1
    );
    // with the switch on and without the yes
    std::fs::write(&config, printer.settings("bambu_allow_upload = on\n")).unwrap();
    let (code, _, err) = run(&format!("upload {}", path.display()), &config);
    assert_eq!(code, 2);
    assert!(err.contains("--yes"), "{err}");
    assert!(printer.untouched(), "{:?}", printer.log());
    clean(&dir);
}

#[test]
fn a_file_over_the_limit_a_name_that_is_not_allowed_and_a_fake_project_open_nothing() {
    let printer = Printer::start();
    let (big, config) = setup(
        &printer,
        "limits",
        "big.3mf",
        &project(2 * 1024 * 1024),
        "bambu_max_upload_mb = 1\n",
    );
    let (code, _, err) = run(&format!("upload {} --yes", big.display()), &config);
    assert_eq!(code, 1);
    assert!(err.contains("limit of 1 MB"), "{err}");
    let dir = big.parent().unwrap().to_path_buf();
    let fake = dir.join("fake.3mf");
    std::fs::write(&fake, b"this is not a zip file at all").unwrap();
    let wrong_kind = dir.join("notes.txt");
    std::fs::write(&wrong_kind, b"hello").unwrap();
    let empty = dir.join("empty.3mf");
    std::fs::write(&empty, b"").unwrap();
    for path in [&fake, &wrong_kind, &empty, &dir.join("missing.3mf"), &dir] {
        let (code, _, err) = run(&format!("upload {} --yes", path.display()), &config);
        assert_eq!(code, 1, "{}: {err}", path.display());
    }
    assert!(printer.untouched(), "{:?}", printer.log());
    clean(&dir);
}

#[test]
fn nothing_is_written_while_a_job_is_under_way() {
    let printer = Printer::start();
    printer.machine.lock().unwrap().gcode_state = "RUNNING".to_string();
    let (path, config) = setup(&printer, "busy", "a.3mf", &project(1000), "");
    let (code, _, err) = run(&format!("upload {} --yes", path.display()), &config);
    assert_eq!(code, 1);
    assert!(err.contains("under way"), "{err}");
    let log = printer.log();
    assert_eq!(log.ftp_connections, 0);
    assert!(log.stored.is_empty());
    clean(path.parent().unwrap());
}

#[test]
fn another_certificate_gets_neither_the_code_nor_the_file() {
    let printer = Printer::start();
    let other = Fingerprint::of_der(b"another certificate").to_hex();
    let (path, config) = setup(&printer, "pin", "a.3mf", &project(1000), "");
    std::fs::write(
        &config,
        with_line(
            &std::fs::read_to_string(&config).unwrap(),
            "bambu_fingerprint",
            &other,
        ),
    )
    .unwrap();
    let (code, _, err) = run(&format!("upload {} --yes", path.display()), &config);
    assert_eq!(code, 1);
    assert!(err.contains("Nothing was sent"), "{err}");
    let (code, _, err) = run(
        &format!("camera {} ", path.with_extension("jpg").display()),
        &config,
    );
    assert_eq!(code, 1, "{err}");
    thread::sleep(Duration::from_millis(100));
    let log = printer.log();
    assert_eq!((log.mqtt_bytes, log.ftp_connections), (0, 0));
    assert!(log.greetings.is_empty() && log.stored.is_empty() && log.ftp_commands.is_empty());
    // a certificate that is only remembered at the first use is never taken for an upload or a picture
    let text = with_line(
        &std::fs::read_to_string(&config).unwrap(),
        "bambu_fingerprint",
        "",
    );
    std::fs::write(
        &config,
        with_line(&text, "bambu_remember_certificate", "on"),
    )
    .unwrap();
    let (code, _, err) = run(&format!("upload {} --yes", path.display()), &config);
    assert_eq!(code, 1);
    assert!(err.contains("certificate"), "{err}");
    assert_eq!(printer.log().ftp_connections, 0);
    clean(path.parent().unwrap());
}

#[test]
fn a_printer_that_misbehaves_is_an_error_with_its_code_and_nothing_hangs() {
    for (mode, code_text, expect_stored) in [
        (Ftp::PasvElsewhere, "bambu-upload-bad-reply", false),
        (Ftp::RefuseStor, "bambu-upload-refused", false),
        (Ftp::WrongPassword, "bambu-upload-bad-code", false),
        (Ftp::CutData, "bambu-upload-", false),
    ] {
        let printer = Printer::start();
        *printer.ftp.lock().unwrap() = mode;
        let (path, config) = setup(
            &printer,
            "bad",
            "a.3mf",
            &project(50_000),
            "bambu_timeout_s = 2\n",
        );
        let started = Instant::now();
        let (code, _, err) = run(&format!("upload {} --yes", path.display()), &config);
        assert_eq!(code, 1, "{mode:?}: {err}");
        assert!(err.contains(code_text), "{mode:?}: {err}");
        assert!(!err.contains(CODE), "{mode:?}");
        assert!(started.elapsed() < Duration::from_secs(8), "{mode:?}");
        assert_eq!(!printer.log().stored.is_empty(), expect_stored, "{mode:?}");
        clean(path.parent().unwrap());
    }
}

#[test]
fn a_project_that_is_on_the_printer_is_started_only_with_its_switch_and_the_yes() {
    let printer = Printer::start();
    let dir = work_dir("start");
    let config = dir.join("settings.cfg");
    std::fs::write(&config, printer.settings("")).unwrap();
    let (code, _, err) = run("start-project cube.3mf --yes", &config);
    assert_eq!(code, 1);
    assert!(err.contains("switched off"), "{err}");
    std::fs::write(&config, printer.settings("bambu_allow_start = on\n")).unwrap();
    let (code, _, err) = run("start-project cube.3mf", &config);
    assert_eq!(code, 2);
    assert!(err.contains("--yes"), "{err}");
    assert!(printer.untouched());
    for bad in [
        "start-project ../a.3mf --yes",
        "start-project cube.3mf 0 --yes",
        "start-project cube.3mf 65 --yes",
        "start-project cube.gcode --yes",
    ] {
        let (code, _, err) = run(bad, &config);
        assert_eq!(code, 1, "{bad}: {err}");
        assert!(err.contains("3mf"), "{bad}: {err}");
    }
    assert!(printer.log().orders.is_empty());
    let (code, out, err) = run("start-project cube.3mf 2 --yes", &config);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Sent"), "{out}");
    let start = Instant::now();
    while printer.log().orders.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(10), "no order");
        thread::sleep(Duration::from_millis(10));
    }
    let order = printer.log().orders[0].clone();
    assert!(order.contains("\"command\":\"project_file\""), "{order}");
    assert!(
        order.contains("Metadata/plate_2.gcode") && order.contains("file:///sdcard/cube.3mf"),
        "{order}"
    );
    // not while a job is under way
    printer.machine.lock().unwrap().gcode_state = "RUNNING".to_string();
    let (code, _, err) = run("start-project cube.3mf --yes", &config);
    assert_eq!(code, 1);
    assert!(err.contains("under way"), "{err}");
    assert_eq!(printer.log().orders.len(), 1);
    clean(&dir);
}

#[test]
fn the_camera_gives_pictures_into_files_that_did_not_exist() {
    let printer = Printer::start();
    let dir = work_dir("camera");
    let config = dir.join("settings.cfg");
    std::fs::write(&config, printer.settings("")).unwrap();
    let one = dir.join("one.jpg");
    let (code, out, err) = run(&format!("camera {}", one.display()), &config);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Picture saved"), "{out}");
    assert_eq!(std::fs::read(&one).unwrap(), jpeg(2000));
    // a file is never written over
    let (code, _, err) = run(&format!("camera {}", one.display()), &config);
    assert_eq!(code, 1);
    assert!(err.contains("one.jpg"), "{err}");
    assert_eq!(std::fs::read(&one).unwrap(), jpeg(2000));
    // two pictures of one flow
    let two = dir.join("flow.jpg");
    let (code, _, err) = run(&format!("camera {} 2", two.display()), &config);
    assert_eq!(code, 0, "{err}");
    assert_eq!(std::fs::read(dir.join("flow-001.jpg")).unwrap(), jpeg(2000));
    assert_eq!(std::fs::read(dir.join("flow-002.jpg")).unwrap(), jpeg(500));
    // nothing but the greeting reached the printer, the greeting held the user and the code, and no order was sent
    let log = printer.log();
    assert!(log.greetings.len() >= 3);
    assert!(log.orders.is_empty() && log.ftp_connections == 0);
    // pictures need no switch of orders but do need the link to be on
    std::fs::write(
        &config,
        with_line(&printer.settings(""), "bambu_direct", "off"),
    )
    .unwrap();
    let (code, _, err) = run(
        &format!("camera {}", dir.join("off.jpg").display()),
        &config,
    );
    assert_eq!(code, 1);
    assert!(err.contains("switched off"), "{err}");
    std::fs::write(&config, printer.settings("")).unwrap();
    // names and counts that are not allowed
    for words in [
        format!("camera {}", dir.join("x.png").display()),
        format!("camera {} 0", dir.join("x.jpg").display()),
        format!("camera {} 601", dir.join("x.jpg").display()),
        format!("camera {} many", dir.join("x.jpg").display()),
    ] {
        assert_eq!(run(&words, &config).0, 2, "{words}");
    }
    clean(&dir);
}

#[test]
fn a_camera_that_hangs_up_or_sends_nonsense_is_an_error_and_no_file_is_made() {
    for (mode, code_text) in [
        (Cam::HangsUp, "bambu-camera-bad-picture"),
        (Cam::Garbage, "bambu-camera-bad-picture"),
        (Cam::HugeSize, "bambu-camera-bad-picture"),
    ] {
        let printer = Printer::start();
        *printer.cam.lock().unwrap() = mode;
        let dir = work_dir("camera-bad");
        let config = dir.join("settings.cfg");
        std::fs::write(&config, printer.settings("")).unwrap();
        let file = dir.join("p.jpg");
        let started = Instant::now();
        let (code, _, err) = run(&format!("camera {}", file.display()), &config);
        assert_eq!(code, 1, "{mode:?}: {err}");
        assert!(err.contains(code_text), "{mode:?}: {err}");
        assert!(!file.exists(), "{mode:?}");
        assert!(started.elapsed() < Duration::from_secs(8), "{mode:?}");
        clean(&dir);
    }
}

fn link_of(text: &str) -> DirectConfig {
    AppConfig::from_text(text).unwrap().bambu
}

fn finished<T: Send + 'static>(job: Job<T>) -> T {
    let started = Instant::now();
    loop {
        match job.poll() {
            Progress::Done(done) => return done,
            Progress::Running => thread::sleep(Duration::from_millis(10)),
            Progress::Lost => panic!("the job ended with nothing"),
        }
        assert!(started.elapsed() < Duration::from_secs(20), "no end");
    }
}

#[test]
fn the_window_uploads_a_package_and_knows_its_plates_and_takes_a_picture() {
    let printer = Printer::start();
    let data = gcode3mf::write(&gcode3mf::Plate {
        gcode: "G28\n",
        title: "cube",
        printer_id: "bambu-lab-a1",
        nozzle_mm: 0.4,
        predicted_seconds: 60,
        weight_g: 1.0,
        filament_m: 0.3,
        filament_type: "PLA",
        filaments: &[],
        picture: &[],
        picture_small: &[],
    })
    .unwrap();
    let (path, _) = setup(&printer, "window", "cube.gcode.3mf", &data, "");
    let code = || Some(Secret::new(CODE));
    let upload = |config: DirectConfig| {
        let connectors = network_connectors(config.timeout_s);
        finished(start_upload(
            config,
            path.display().to_string(),
            code(),
            connectors,
            Limits::default(),
            Lang::En,
        ))
    };
    // the switch of the upload is off: the same gate as the command line, and nothing is opened
    let why = upload(link_of(&printer.settings(""))).unwrap_err();
    assert!(
        why.contains("bambu_allow_upload") && !why.starts_with("error:"),
        "{why}"
    );
    assert!(printer.untouched(), "{:?}", printer.log());
    let done = upload(link_of(&printer.settings("bambu_allow_upload = on\n"))).unwrap();
    assert_eq!(done.name, "cube.gcode.3mf");
    assert_eq!(done.plates, Some(vec![1]));
    assert!(
        done.told.contains("Uploaded cube.gcode.3mf"),
        "{}",
        done.told
    );
    assert!(printer.log().stored[0].1 == data, "the file is not whole");
    let config = link_of(&printer.settings(""));
    let connectors = network_connectors(config.timeout_s);
    let picture = finished(start_picture(config, code(), connectors, Lang::En)).unwrap();
    assert_eq!(picture, jpeg(2000));
    assert!(printer.log().orders.is_empty());
    clean(path.parent().unwrap());
}

/// The settings with the reading of the files switched on (the upload stays off).
fn read_setup(printer: &Printer, name: &str, extra: &str) -> (PathBuf, PathBuf) {
    let dir = work_dir(name);
    let config = dir.join("settings.cfg");
    std::fs::write(
        &config,
        printer.settings(&format!("bambu_allow_files_read = on\n{extra}")),
    )
    .unwrap();
    (dir, config)
}

#[test]
fn the_files_of_the_printer_are_listed_and_one_is_read_over_tls_and_nothing_is_written() {
    let printer = Printer::start();
    let (dir, config) = read_setup(&printer, "read_good", "");
    let (code, out, err) = run("files --yes", &config);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("2 file(s) on the printer (2 line(s) left out)"),
        "{out}"
    );
    assert!(out.contains("cube v2.gcode.3mf\t"), "{out}");
    assert!(out.contains("old.gcode\t11"), "{out}");
    assert!(
        !out.contains("notes.txt") && !out.contains("cache"),
        "{out}"
    );
    // one file, into a file that did not exist
    let target = dir.join("cube.gcode.3mf");
    let (code, out, err) = run(
        &format!("fetch cube v2.gcode.3mf {} --yes", target.display()),
        &config,
    );
    // the words of the command are split on spaces: the name with spaces is one file that has to be asked for by a name without them, so this is a usage error
    assert_eq!(code, 2, "{out}{err}");
    let (code, out, err) = run(
        &format!("fetch old.gcode {} --yes", target.display()),
        &config,
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Read old.gcode (11 bytes)"), "{out}");
    assert_eq!(std::fs::read(&target).unwrap(), b"G28\nG1 X10\n");
    // a file is never written over
    let (code, _, err) = run(
        &format!("fetch old.gcode {} --yes", target.display()),
        &config,
    );
    assert_eq!(code, 1);
    assert!(err.contains("never written over"), "{err}");
    let log = printer.log();
    let verbs: Vec<&str> = log
        .ftp_commands
        .iter()
        .map(|c| c.split(' ').next().unwrap())
        .collect();
    // no command that writes or deletes ever went to the printer, and the state line was never opened
    assert!(
        verbs
            .iter()
            .all(|v| !["STOR", "DELE", "RNFR", "RNTO", "MKD", "RMD", "APPE"].contains(v)),
        "{verbs:?}"
    );
    assert!(log.stored.is_empty() && log.mqtt_connections == 0);
    clean(&dir);
}

#[test]
fn reading_the_files_is_off_by_default_needs_the_yes_and_a_bad_name_opens_nothing() {
    let printer = Printer::start();
    let dir = work_dir("read_off");
    let config = dir.join("settings.cfg");
    // the upload switch does not open the reading
    std::fs::write(&config, printer.settings("bambu_allow_upload = on\n")).unwrap();
    let (code, _, err) = run("files --yes", &config);
    assert_eq!(code, 1);
    assert!(err.contains("bambu_allow_files_read"), "{err}");
    std::fs::write(&config, printer.settings("bambu_allow_files_read = on\n")).unwrap();
    let (code, _, err) = run("files", &config);
    assert_eq!(code, 2);
    assert!(err.contains("--yes"), "{err}");
    let out_file = dir.join("x.3mf");
    for name in ["../a.3mf", "a.txt", ".hidden.3mf"] {
        let (code, _, _) = run(
            &format!("fetch {name} {} --yes", out_file.display()),
            &config,
        );
        assert_eq!(code, 1, "{name}");
    }
    assert!(!out_file.exists());
    // the fetch of a file that is not there is the refusal of the printer and leaves no file
    let (code, _, err) = run(
        &format!("fetch none.3mf {} --yes", out_file.display()),
        &config,
    );
    assert_eq!(code, 1);
    assert!(err.contains("bambu-upload-refused"), "{err}");
    assert!(!out_file.exists());
    clean(&dir);
}

#[test]
fn another_certificate_gets_neither_the_code_nor_a_request_to_read() {
    let printer = Printer::start();
    let (dir, config) = read_setup(&printer, "read_cert", "");
    let other = Fingerprint::of_der(b"another certificate").to_hex();
    std::fs::write(
        &config,
        with_line(
            &std::fs::read_to_string(&config).unwrap(),
            "bambu_fingerprint",
            &other,
        ),
    )
    .unwrap();
    let (code, _, err) = run("files --yes", &config);
    assert_eq!(code, 1);
    assert!(err.contains("bambu-upload-wrong-certificate"), "{err}");
    let log = printer.log();
    assert!(log.ftp_commands.is_empty(), "{:?}", log.ftp_commands);
    clean(&dir);
}

#[test]
fn the_window_lists_the_files_and_reads_the_plates_of_one_only_with_the_switch_on() {
    let printer = Printer::start();
    let code = || Some(Secret::new(CODE));
    let list = |config: DirectConfig| {
        let connectors = network_connectors(config.timeout_s);
        finished(start_list(config, code(), connectors, Lang::En))
    };
    // the upload switch does not open the reading, and nothing is opened
    let why = list(link_of(&printer.settings("bambu_allow_upload = on\n"))).unwrap_err();
    assert!(why.contains("bambu_allow_files_read"), "{why}");
    assert!(printer.untouched(), "{:?}", printer.log());
    let on = || link_of(&printer.settings("bambu_allow_files_read = on\n"));
    let found = list(on()).unwrap();
    assert_eq!((found.files.len(), found.skipped), (2, 2));
    // a program that is not a package has no plate to offer
    let config = on();
    let connectors = network_connectors(config.timeout_s);
    let (name, plates) = finished(start_plates(
        config,
        "old.gcode".to_string(),
        code(),
        connectors,
        Limits::default(),
        Lang::En,
    ))
    .unwrap();
    assert_eq!((name.as_str(), plates), ("old.gcode", Vec::new()));
    let log = printer.log();
    assert!(log.stored.is_empty() && log.orders.is_empty() && log.mqtt_connections == 0);
}
