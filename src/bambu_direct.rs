// =============================================================================
// EH3D-PHOENIX-3DP - src/bambu_direct.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The direct link of the program to a Bambu Lab printer in LAN mode, with no server in between: its settings, the access code in the keychain of the system, the certificate that
//! is pinned or remembered, and the thread that keeps the conversation open for the window. There is no window in this file.
//!
//! Everything is off until the person switches it on. The access code is never written to the settings file. Orders that heat, move, push filament or start a job have their own
//! switch, are confirmed one by one and are checked against what the printer last reported (`p3dp_link::bambu_orders`); the stop needs nothing and has a connection of its own, so
//! it never waits behind a reading. It has been tried only against a simulated printer, never against a real one.

use crate::bambu_words::D;
use crate::i18n::{fill, Lang};
use eh3d_serverclient::keychain::{service_of, Vault};
use p3dp_core::kv;
use p3dp_core::Secret;
use p3dp_link::bambu::{valid_serial, MQTT_PORT};
use p3dp_link::bambu_camera::{CameraTarget, CAMERA_PORT};
use p3dp_link::bambu_ftps::{UploadLimits, UploadTarget, FTPS_PORT};
use p3dp_link::bambu_orders::{check, Group, Order, OrderLimits, Refusal, Switches};
use p3dp_link::bambu_report::BambuState;
use p3dp_link::bambu_session::{BambuSession, DirectTarget, OpenError, Trust};
use p3dp_link::pin::Fingerprint;
use p3dp_link::tls::TlsConnector;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

/// The name of the program in the keychain of the system.
pub const KEYCHAIN_APP: &str = "eh3d-phoenix-3dp";
/// The variable of the environment that gives the access code to the command line when there is no keychain.
pub const CODE_ENV: &str = "EH3D_BAMBU_CODE";
/// The prefix of the keys of the direct link in the settings file.
pub const KEY_PREFIX: &str = "bambu_";

/// The settings of the direct link.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectConfig {
    /// `bambu_direct`: whether the program may talk to the printer at all. Off by default.
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub serial: String,
    /// A fingerprint the person wrote: it wins over a remembered one.
    pub fingerprint: String,
    /// With no fingerprint known, take the certificate of the first connection and require it from then on. Off by default.
    pub remember_certificate: bool,
    /// The certificate that was remembered, as `SERIAL FINGERPRINT`; the program writes it.
    pub remembered: String,
    pub timeout_s: u64,
    /// How often the whole state is asked for again on an open line.
    pub refresh_s: u64,
    /// The port of the FTP over TLS of the printer (the upload of files).
    pub ftps_port: u16,
    /// The port of the camera of the printer.
    pub camera_port: u16,
    /// The most time the whole upload of a file may take.
    pub upload_timeout_s: u64,
    /// `bambu_allow_files_read`: whether the files on the storage of the printer may be listed and read (nothing is ever written or deleted by it). Off by default.
    pub files_read: bool,
    pub switches: Switches,
    pub limits: OrderLimits,
}

/// A megabyte of the settings file, as bytes.
const MIB: u64 = 1024 * 1024;

impl Default for DirectConfig {
    fn default() -> DirectConfig {
        DirectConfig {
            enabled: false,
            host: String::new(),
            port: MQTT_PORT,
            serial: String::new(),
            fingerprint: String::new(),
            remember_certificate: false,
            remembered: String::new(),
            timeout_s: 10,
            refresh_s: 300,
            ftps_port: FTPS_PORT,
            camera_port: CAMERA_PORT,
            upload_timeout_s: 300,
            files_read: false,
            switches: Switches::default(),
            limits: OrderLimits::default(),
        }
    }
}

/// The key of the settings file that switches a group of orders on.
pub fn switch_key(group: Group) -> &'static str {
    match group {
        Group::Free => "bambu_direct",
        Group::Heat => "bambu_allow_heat",
        Group::Motion => "bambu_allow_motion",
        Group::Extrusion => "bambu_allow_extrusion",
        Group::Job => "bambu_allow_start",
        Group::Upload => "bambu_allow_upload",
    }
}

fn host_ok(host: &str) -> bool {
    host.len() <= 253
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

fn on_off(v: bool) -> &'static str {
    if v {
        "on"
    } else {
        "off"
    }
}

impl DirectConfig {
    /// Takes one line of the settings file; `Ok(false)` when the key is not one of the direct link. The error names the key.
    pub fn set(&mut self, key: &str, value: &str) -> Result<bool, String> {
        let flag = || kv::on_off(key, value).map_err(|e| e.to_string());
        let int = |lo: i64, hi: i64| kv::int_in(key, value, lo, hi).map_err(|e| e.to_string());
        let float = |lo: f64, hi: f64| kv::float_in(key, value, lo, hi).map_err(|e| e.to_string());
        match key {
            "bambu_direct" => self.enabled = flag()?,
            "bambu_host" => {
                if !host_ok(value) {
                    return Err(format!(
                        "{key}: a name or an address: letters, digits, dots and hyphens"
                    ));
                }
                self.host = value.to_string();
            }
            "bambu_port" => self.port = int(1, 65_535)? as u16,
            "bambu_serial" => {
                if !value.is_empty() && !valid_serial(value) {
                    return Err(format!("{key}: 8 to 20 letters and digits"));
                }
                self.serial = value.to_string();
            }
            "bambu_fingerprint" => {
                if !value.is_empty() {
                    Fingerprint::parse(value).map_err(|e| format!("{key}: {e}"))?;
                }
                self.fingerprint = value.to_string();
            }
            "bambu_remember_certificate" => self.remember_certificate = flag()?,
            "bambu_remembered_certificate" => {
                if !value.is_empty() {
                    let ok = value.split_once(' ').is_some_and(|(serial, print)| {
                        valid_serial(serial) && Fingerprint::parse(print).is_ok()
                    });
                    if !ok {
                        return Err(format!(
                            "{key}: the serial number, a space and a fingerprint"
                        ));
                    }
                }
                self.remembered = value.to_string();
            }
            "bambu_timeout_s" => self.timeout_s = int(2, 60)? as u64,
            "bambu_refresh_s" => self.refresh_s = int(5, 3600)? as u64,
            "bambu_allow_heat" => self.switches.heat = flag()?,
            "bambu_allow_motion" => self.switches.motion = flag()?,
            "bambu_allow_extrusion" => self.switches.extrusion = flag()?,
            "bambu_allow_start" => self.switches.job = flag()?,
            "bambu_allow_upload" => self.switches.upload = flag()?,
            "bambu_allow_files_read" => self.files_read = flag()?,
            "bambu_ftps_port" => self.ftps_port = int(1, 65_535)? as u16,
            "bambu_camera_port" => self.camera_port = int(1, 65_535)? as u16,
            "bambu_upload_timeout_s" => self.upload_timeout_s = int(10, 3600)? as u64,
            "bambu_max_upload_mb" => self.limits.max_upload_bytes = int(1, 2048)? as u64 * MIB,
            "bambu_max_move_mm" => self.limits.max_move_mm = float(0.1, 50.0)?,
            "bambu_max_extrude_mm" => self.limits.max_extrude_mm = float(0.1, 50.0)?,
            "bambu_max_nozzle_c" => self.limits.max_nozzle_c = int(0, 300)? as u16,
            "bambu_max_bed_c" => self.limits.max_bed_c = int(0, 120)? as u16,
            "bambu_min_extrude_c" => self.limits.min_extrude_c = int(150, 300)? as u16,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The lines of the settings file.
    pub fn to_text(&self) -> String {
        format!(
            "bambu_direct = {}\nbambu_host = {}\nbambu_port = {}\nbambu_serial = {}\nbambu_fingerprint = {}\nbambu_remember_certificate = {}\nbambu_remembered_certificate = {}\nbambu_timeout_s = {}\nbambu_refresh_s = {}\nbambu_allow_heat = {}\nbambu_allow_motion = {}\nbambu_allow_extrusion = {}\nbambu_allow_start = {}\nbambu_max_move_mm = {}\nbambu_max_extrude_mm = {}\nbambu_max_nozzle_c = {}\nbambu_max_bed_c = {}\nbambu_min_extrude_c = {}\nbambu_allow_upload = {}\nbambu_ftps_port = {}\nbambu_camera_port = {}\nbambu_upload_timeout_s = {}\nbambu_max_upload_mb = {}\nbambu_allow_files_read = {}\n",
            on_off(self.enabled),
            self.host,
            self.port,
            self.serial,
            self.fingerprint,
            on_off(self.remember_certificate),
            self.remembered,
            self.timeout_s,
            self.refresh_s,
            on_off(self.switches.heat),
            on_off(self.switches.motion),
            on_off(self.switches.extrusion),
            on_off(self.switches.job),
            self.limits.max_move_mm,
            self.limits.max_extrude_mm,
            self.limits.max_nozzle_c,
            self.limits.max_bed_c,
            self.limits.min_extrude_c,
            on_off(self.switches.upload),
            self.ftps_port,
            self.camera_port,
            self.upload_timeout_s,
            self.limits.max_upload_bytes / MIB,
            on_off(self.files_read),
        )
    }

    /// The fingerprint that both the upload and the camera require. They never take a certificate on its first use: an access code and a file would go to whoever answers.
    pub fn pinned_fingerprint(&self) -> Result<Fingerprint, Problem> {
        match self.trust()? {
            Trust::Pinned(print) => Ok(print),
            Trust::FirstUse => Err(Problem::NoCertificate),
        }
    }

    /// What the upload of a file needs, or the first thing that is missing. Nothing is sent anywhere.
    pub fn upload_target(&self, code: Option<Secret>) -> Result<UploadTarget, Problem> {
        let session = self.target(code)?;
        Ok(UploadTarget {
            host: session.host,
            port: self.ftps_port,
            password: session.access_code,
            fingerprint: self.pinned_fingerprint()?,
        })
    }

    /// What the camera needs, or the first thing that is missing. Nothing is sent anywhere.
    pub fn camera_target(&self, code: Option<Secret>) -> Result<CameraTarget, Problem> {
        let session = self.target(code)?;
        Ok(CameraTarget {
            host: session.host,
            port: self.camera_port,
            access_code: session.access_code,
            fingerprint: self.pinned_fingerprint()?,
        })
    }

    /// The limits of a read of the storage of the printer: the same size and time as the upload.
    pub fn read_limits(&self) -> p3dp_link::bambu_ftps::ReadLimits {
        p3dp_link::bambu_ftps::ReadLimits {
            max_bytes: self.limits.max_upload_bytes,
            timeout: Duration::from_secs(self.upload_timeout_s),
        }
    }

    /// The limits of the upload of a file.
    pub fn upload_limits(&self) -> UploadLimits {
        UploadLimits {
            max_bytes: self.limits.max_upload_bytes,
            timeout: Duration::from_secs(self.upload_timeout_s),
        }
    }

    /// The certificate remembered for the serial number that is set.
    pub fn remembered_for_serial(&self) -> Option<Fingerprint> {
        let (serial, print) = self.remembered.split_once(' ')?;
        if serial != self.serial {
            return None;
        }
        Fingerprint::parse(print).ok()
    }

    /// The value of `bambu_remembered_certificate` for a certificate of the printer that is set.
    pub fn remembered_value(&self, fingerprint: &str) -> String {
        format!("{} {fingerprint}", self.serial)
    }

    /// How the certificate is judged: the written fingerprint, else the remembered one, else (only when switched on) the first one that is shown.
    pub fn trust(&self) -> Result<Trust, Problem> {
        if !self.fingerprint.is_empty() {
            return Fingerprint::parse(&self.fingerprint)
                .map(Trust::Pinned)
                .map_err(|e| Problem::Settings(e.to_string()));
        }
        if let Some(known) = self.remembered_for_serial() {
            return Ok(Trust::Pinned(known));
        }
        if self.remember_certificate {
            return Ok(Trust::FirstUse);
        }
        Err(Problem::NoCertificate)
    }

    /// What a conversation needs, or the first thing that is missing. Nothing is sent anywhere.
    pub fn target(&self, code: Option<Secret>) -> Result<DirectTarget, Problem> {
        if !self.enabled {
            return Err(Problem::Off);
        }
        if self.host.is_empty() {
            return Err(Problem::NoAddress);
        }
        if self.serial.is_empty() {
            return Err(Problem::NoSerial);
        }
        let trust = self.trust()?;
        let access_code = code.filter(|c| !c.is_empty()).ok_or(Problem::NoCode)?;
        Ok(DirectTarget {
            host: self.host.clone(),
            port: self.port,
            serial: self.serial.clone(),
            access_code,
            trust,
            patience: Duration::from_secs(self.timeout_s),
        })
    }
}

/// Why there is no conversation with the printer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Off,
    NoAddress,
    NoSerial,
    NoCode,
    NoCertificate,
    /// The certificate that was shown is not the known one; its fingerprint.
    WrongCertificate(String),
    BadCode,
    Unreachable,
    Settings(String),
}

impl Problem {
    pub fn from_open(e: &OpenError) -> Problem {
        match e {
            OpenError::WrongCertificate { seen } => Problem::WrongCertificate(seen.to_hex()),
            OpenError::BadCode => Problem::BadCode,
            OpenError::Settings(s) => Problem::Settings(s.clone()),
            OpenError::Link(_) => Problem::Unreachable,
        }
    }

    /// Trying again by itself would not help.
    pub fn is_final(&self) -> bool {
        !matches!(self, Problem::Unreachable)
    }

    pub fn text(&self, lang: Lang) -> String {
        match self {
            Problem::Off => D::Off.tr(lang).to_string(),
            Problem::NoAddress => D::NoAddress.tr(lang).to_string(),
            Problem::NoSerial => D::NoSerial.tr(lang).to_string(),
            Problem::NoCode => D::NoCode.tr(lang).to_string(),
            Problem::NoCertificate => D::NoCertificate.tr(lang).to_string(),
            Problem::WrongCertificate(seen) => fill(D::WrongCertificate.tr(lang), &[seen]),
            Problem::BadCode => D::BadCode.tr(lang).to_string(),
            Problem::Unreachable => D::Unreachable.tr(lang).to_string(),
            Problem::Settings(why) => fill(D::BadSettings.tr(lang), &[why]),
        }
    }
}

/// What a refused order says to the person.
pub fn refusal_text(r: &Refusal, lang: Lang) -> String {
    match r {
        Refusal::SwitchedOff(g) => fill(D::RefSwitchedOff.tr(lang), &[switch_key(*g)]),
        Refusal::NotConfirmed => D::RefNotConfirmed.tr(lang).to_string(),
        Refusal::NotConnected => D::RefNotConnected.tr(lang).to_string(),
        Refusal::UnknownState => D::RefUnknownState.tr(lang).to_string(),
        Refusal::Busy => D::RefBusy.tr(lang).to_string(),
        Refusal::NotPaused => D::RefNotPaused.tr(lang).to_string(),
        Refusal::TooFar { max_mm } => fill(D::RefTooFar.tr(lang), &[&max_mm.to_string()]),
        Refusal::TooHot { max_c } => fill(D::RefTooHot.tr(lang), &[&max_c.to_string()]),
        Refusal::TooCold { min_c } => fill(D::RefTooCold.tr(lang), &[&min_c.to_string()]),
        Refusal::BadFan => D::RefBadFan.tr(lang).to_string(),
        Refusal::BadFile => D::RefBadFile.tr(lang).to_string(),
        Refusal::TooBig { max_bytes } => {
            fill(D::RefTooBig.tr(lang), &[&(max_bytes / MIB).to_string()])
        }
    }
}

/// What a refused upload says: a file that cannot be uploaded has its own words.
pub fn upload_refusal_text(r: &Refusal, lang: Lang) -> String {
    match r {
        Refusal::BadFile => D::RefBadUpload.tr(lang).to_string(),
        other => refusal_text(other, lang),
    }
}

/// What a refused order says, for the order that was asked for: a project that cannot be started has its own words.
pub fn order_refusal_text(order: &Order, r: &Refusal, lang: Lang) -> String {
    match (order, r) {
        (Order::StartProject { .. }, Refusal::BadFile) => D::RefBadProject.tr(lang).to_string(),
        _ => refusal_text(r, lang),
    }
}

fn account(serial: &str) -> String {
    format!("bambu_access_code_{serial}")
}

/// Whether a text can be an access code: the 8 letters and digits of the screen of the printer.
pub fn valid_code(code: &str) -> bool {
    code.len() == 8 && code.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The access code kept for a printer, if there is a keychain and it holds one.
pub fn stored_code(vault: Option<&dyn Vault>, serial: &str) -> Option<Secret> {
    let vault = vault?;
    if !valid_serial(serial) {
        return None;
    }
    match vault.get(&service_of(KEYCHAIN_APP), &account(serial)) {
        Ok(Some(code)) if valid_code(code.trim()) => Some(Secret::new(code.trim())),
        _ => None,
    }
}

/// Why an access code was not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeError {
    NoSerial,
    Shape,
    NoKeychain,
    Refused(String),
}

impl CodeError {
    pub fn text(&self, lang: Lang) -> String {
        match self {
            CodeError::NoSerial => D::NoSerial.tr(lang).to_string(),
            CodeError::Shape => D::CodeShape.tr(lang).to_string(),
            CodeError::NoKeychain => D::NoKeychain.tr(lang).to_string(),
            CodeError::Refused(why) => fill(D::KeychainRefused.tr(lang), &[why]),
        }
    }
}

/// Keeps the access code of a printer in the keychain. Without a keychain it is not written anywhere.
pub fn keep_code(vault: Option<&dyn Vault>, serial: &str, code: &str) -> Result<(), CodeError> {
    if !valid_serial(serial) {
        return Err(CodeError::NoSerial);
    }
    let code = code.trim();
    if !valid_code(code) {
        return Err(CodeError::Shape);
    }
    vault
        .ok_or(CodeError::NoKeychain)?
        .set(&service_of(KEYCHAIN_APP), &account(serial), code)
        .map_err(CodeError::Refused)
}

/// Forgets the access code of a printer.
pub fn forget_code(vault: Option<&dyn Vault>, serial: &str) -> Result<(), CodeError> {
    if !valid_serial(serial) {
        return Err(CodeError::NoSerial);
    }
    vault
        .ok_or(CodeError::NoKeychain)?
        .remove(&service_of(KEYCHAIN_APP), &account(serial))
        .map_err(CodeError::Refused)
}

/// The text of a settings file with one key set to a value: its line is replaced (every one of them), or added at the end. Everything else stays.
pub fn with_line(text: &str, key: &str, value: &str) -> String {
    let mut out = String::new();
    let mut written = false;
    for line in text.lines() {
        let is_key = !line.trim_start().starts_with('#')
            && line.split_once('=').is_some_and(|(k, _)| k.trim() == key);
        if is_key {
            if !written {
                out.push_str(&format!("{key} = {value}\n"));
                written = true;
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !written {
        out.push_str(&format!("{key} = {value}\n"));
    }
    out
}

/// Makes the connectors of the link: one for each connection, because a connector is used by the thread that made it.
pub type Connectors = Arc<dyn Fn() -> Box<dyn TlsConnector> + Send + Sync>;

/// The connectors that really open TLS connections.
pub fn network_connectors(timeout_s: u64) -> Connectors {
    Arc::new(move || {
        Box::new(p3dp_tls::RustlsConnector {
            connect_timeout: Duration::from_secs(timeout_s),
            ..p3dp_tls::RustlsConnector::default()
        })
    })
}

/// Where the conversation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Connecting,
    Connected,
    /// The printer did not answer or the line broke; it will be tried again.
    Waiting,
    /// It ended and is not tried again.
    Closed,
}

impl Phase {
    pub fn word(self) -> D {
        match self {
            Phase::Connecting => D::Connecting,
            Phase::Connected => D::Connected,
            Phase::Waiting => D::Waiting,
            Phase::Closed => D::Disconnected,
        }
    }
}

/// What became of the last order.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// It was written to the printer. The printer does not confirm it.
    Sent(String),
    Refused(Refusal),
    /// It could not be written.
    Failed(String),
}

impl Outcome {
    pub fn text(&self, lang: Lang) -> String {
        match self {
            Outcome::Sent(what) => fill(D::Sent.tr(lang), &[what]),
            Outcome::Refused(r) => refusal_text(r, lang),
            Outcome::Failed(what) => fill(D::SendFailed.tr(lang), &[what]),
        }
    }
}

/// How far a stop got: the printer confirms none, so the most that is known is that it was written to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Sending,
    /// Written on the open conversation or on the connection of its own.
    Written,
    /// The connection of its own could not write it, and the open conversation has not either.
    Failed,
}

/// What the window reads of the link.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub phase: Phase,
    pub state: BambuState,
    pub problem: Option<Problem>,
    /// A certificate seen on a first connection that the settings file must remember; handed out once.
    pub remember: Option<String>,
    /// The same certificate, kept for as long as the link lives: it is the only one taken from then on.
    pub first_seen: Option<String>,
    pub outcome: Option<Outcome>,
    /// What became of the last stop that was asked for.
    pub stop: Option<Delivery>,
    /// How many reports had been read when the order that turns the nozzle off, and the one of the bed, of `heaters_off` were written.
    pub heat_off_at: [Option<u64>; 2],
}

fn lock(m: &Mutex<Snapshot>) -> MutexGuard<'_, Snapshot> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

enum Message {
    /// An order, the switches that were on when it was asked for and whether the conversation was open then.
    Order(Order, Switches, bool),
    Quit,
}

/// The conversation that stays open in a thread of its own.
pub struct DirectLink {
    tx: Sender<Message>,
    shared: Arc<Mutex<Snapshot>>,
    target: DirectTarget,
    switches: Switches,
    limits: OrderLimits,
    connectors: Connectors,
    thread: Option<thread::JoinHandle<()>>,
}

/// After this long without writing, a ping is written.
const PING_AFTER: Duration = Duration::from_secs(20);
/// After this long without a byte from the printer, the line is taken as lost.
const LOST_AFTER: Duration = Duration::from_secs(90);

impl DirectLink {
    /// Starts the conversation. Nothing blocks the caller.
    pub fn start(
        target: DirectTarget,
        config: &DirectConfig,
        connectors: Connectors,
    ) -> DirectLink {
        let shared = Arc::new(Mutex::new(Snapshot {
            phase: Phase::Connecting,
            state: BambuState::new(),
            problem: None,
            remember: None,
            first_seen: None,
            outcome: None,
            stop: None,
            heat_off_at: [None; 2],
        }));
        let (tx, rx) = mpsc::channel();
        let worker = Worker {
            target: target.clone(),
            limits: config.limits,
            refresh: Duration::from_secs(config.refresh_s),
            connectors: connectors.clone(),
            shared: shared.clone(),
            rx,
        };
        let thread = thread::spawn(move || worker.run());
        DirectLink {
            tx,
            shared,
            target,
            switches: config.switches,
            limits: config.limits,
            connectors,
            thread: Some(thread),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.shared).clone()
    }

    /// The certificate to write in the settings file, given once.
    pub fn take_remembered(&self) -> Option<String> {
        lock(&self.shared).remember.take()
    }

    pub fn switches(&self) -> Switches {
        self.switches
    }

    /// Changes the switches of the orders while the link is open.
    pub fn set_switches(&mut self, switches: Switches) {
        self.switches = switches;
    }

    /// Whether an order could be asked for now (without the confirmation): what the window uses to show or hide its button.
    pub fn may(&self, order: &Order) -> Result<(), Refusal> {
        let s = lock(&self.shared);
        if s.phase != Phase::Connected {
            return Err(Refusal::NotConnected);
        }
        check(order, &self.switches, &self.limits, &s.state)
    }

    /// Sends an order. `confirmed` says that the person said yes to this very order; the stop does not need it, nor the connection of the reading.
    pub fn order(&self, order: Order, confirmed: bool) -> Result<(), Refusal> {
        if order == Order::Stop {
            self.stop();
            return Ok(());
        }
        let refused = if order.needs_confirmation() && !confirmed {
            Some(Refusal::NotConfirmed)
        } else {
            self.may(&order).err()
        };
        if let Some(r) = refused {
            lock(&self.shared).outcome = Some(Outcome::Refused(r.clone()));
            return Err(r);
        }
        // the switches go with the order: the thread checks again against the state it has when it writes
        self.tx
            .send(Message::Order(order, self.switches, true))
            .map_err(|_| Refusal::NotConnected)
    }

    /// Turns the nozzle and the bed off. The switch of the heat is not asked: turning a heater off is always allowed. Whether the printer did it is said by `heaters_off_confirmed`.
    pub fn heaters_off(&self) -> Result<(), Refusal> {
        let switches = Switches {
            heat: true,
            ..self.switches
        };
        let orders = [Order::Nozzle(0), Order::Bed(0)];
        {
            let mut s = lock(&self.shared);
            if s.phase != Phase::Connected {
                return Err(Refusal::NotConnected);
            }
            for order in &orders {
                check(order, &switches, &self.limits, &s.state)?;
            }
            s.heat_off_at = [None; 2];
        }
        for order in orders {
            self.tx
                .send(Message::Order(order, switches, true))
                .map_err(|_| Refusal::NotConnected)?;
        }
        Ok(())
    }

    /// Whether, after both orders of `heaters_off` were written, a report came and the printer says that both targets are zero.
    pub fn heaters_off_confirmed(&self) -> bool {
        let s = lock(&self.shared);
        let [Some(nozzle), Some(bed)] = s.heat_off_at else {
            return false;
        };
        s.phase == Phase::Connected
            && s.state.reports > nozzle.max(bed)
            && s.state.nozzle.target == Some(0.0)
            && s.state.bed.target == Some(0.0)
    }

    /// The stop: written at once on the open conversation and also on a connection of its own, so it neither waits behind a reading nor depends on one of the two. A stop that
    /// arrives twice stops once.
    pub fn stop(&self) {
        let open = {
            let mut s = lock(&self.shared);
            s.stop = Some(Delivery::Sending);
            s.phase == Phase::Connected
        };
        let _ = self
            .tx
            .send(Message::Order(Order::Stop, self.switches, open));
        let mut target = self.target.clone();
        // after a first connection the certificate is known: the stop goes only to it
        if let Some(print) = lock(&self.shared)
            .first_seen
            .as_deref()
            .and_then(|p| Fingerprint::parse(p).ok())
        {
            target.trust = Trust::Pinned(print);
        }
        let connectors = self.connectors.clone();
        let shared = self.shared.clone();
        thread::spawn(move || {
            let sent = send_once(&mut *connectors(), &target, &Order::Stop);
            let mut s = lock(&shared);
            match sent {
                Ok(()) => stop_written(&mut s),
                Err(problem) => {
                    if s.stop != Some(Delivery::Written) {
                        s.problem = Some(problem);
                        s.stop = Some(Delivery::Failed);
                    }
                    stop_lost(&mut s, Order::Stop.short());
                }
            }
        });
    }

    /// Ends the conversation and waits for the thread.
    pub fn close(mut self) {
        let _ = self.tx.send(Message::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for DirectLink {
    fn drop(&mut self) {
        // the window does not wait: the thread ends by itself
        let _ = self.tx.send(Message::Quit);
    }
}

/// One of the two ways of the stop wrote it: the stop arrived, whatever became of the other.
fn stop_written(s: &mut Snapshot) {
    s.stop = Some(Delivery::Written);
    s.outcome = Some(Outcome::Sent(Order::Stop.short()));
}

/// One of the two ways of the stop failed. It is told only while the other has not written it: a failure does not unsay a stop that arrived.
fn stop_lost(s: &mut Snapshot, what: String) {
    if s.stop != Some(Delivery::Written) {
        s.outcome = Some(Outcome::Failed(what));
    }
}

/// Opens a conversation, writes one order and closes. For the stop and the command line.
pub fn send_once(
    connector: &mut dyn TlsConnector,
    target: &DirectTarget,
    order: &Order,
) -> Result<(), Problem> {
    let mut session = BambuSession::open(connector, target).map_err(|e| Problem::from_open(&e))?;
    let sent = session.publish(order);
    session.close();
    sent.map_err(|_| Problem::Unreachable)
}

struct Worker {
    target: DirectTarget,
    limits: OrderLimits,
    refresh: Duration,
    connectors: Connectors,
    shared: Arc<Mutex<Snapshot>>,
    rx: Receiver<Message>,
}

impl Worker {
    fn run(mut self) {
        let mut failures = 0u32;
        loop {
            lock(&self.shared).phase = Phase::Connecting;
            let mut connector = (self.connectors)();
            match BambuSession::open(&mut *connector, &self.target) {
                Ok(mut session) => {
                    failures = 0;
                    {
                        let mut s = lock(&self.shared);
                        s.phase = Phase::Connected;
                        s.problem = None;
                        if self.target.trust == Trust::FirstUse {
                            let print = session.fingerprint();
                            s.remember = Some(print.to_hex());
                            s.first_seen = Some(print.to_hex());
                            self.target.trust = Trust::Pinned(print);
                        }
                    }
                    let quit = self.talk(&mut session);
                    session.close();
                    if quit {
                        break;
                    }
                    lock(&self.shared).problem = Some(Problem::Unreachable);
                }
                Err(e) => {
                    let problem = Problem::from_open(&e);
                    let last = problem.is_final();
                    lock(&self.shared).problem = Some(problem);
                    if last {
                        break;
                    }
                }
            }
            lock(&self.shared).phase = Phase::Waiting;
            failures += 1;
            if self.wait(Duration::from_secs(u64::from(failures.min(12)) * 5)) {
                break;
            }
        }
        lock(&self.shared).phase = Phase::Closed;
    }

    /// Waits before trying again. An order that comes now is refused, never kept for later. `true` to end.
    fn wait(&self, how_long: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < how_long {
            match self
                .rx
                .recv_timeout(how_long.saturating_sub(start.elapsed()))
            {
                Ok(Message::Quit) | Err(RecvTimeoutError::Disconnected) => return true,
                // the stop has a connection of its own, which says what became of it
                Ok(Message::Order(Order::Stop, ..)) => {}
                Ok(Message::Order(..)) => {
                    lock(&self.shared).outcome = Some(Outcome::Refused(Refusal::NotConnected));
                }
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        false
    }

    /// The conversation while the line holds. `true` when it was asked to end.
    fn talk(&self, session: &mut BambuSession) -> bool {
        let mut asked = Instant::now();
        loop {
            loop {
                match self.rx.try_recv() {
                    Ok(Message::Quit) | Err(mpsc::TryRecvError::Disconnected) => return true,
                    Ok(Message::Order(order, switches, open)) => {
                        // a stop that waited for the conversation to open and that the other way already wrote is not written again: a late copy could stop a print started since
                        if order == Order::Stop
                            && !open
                            && lock(&self.shared).stop == Some(Delivery::Written)
                        {
                            continue;
                        }
                        // the order was checked when it was asked for; it is checked again against what the printer says now
                        let outcome = match check(&order, &switches, &self.limits, session.state())
                        {
                            Err(r) => Outcome::Refused(r),
                            Ok(()) => match session.publish(&order) {
                                Ok(()) => Outcome::Sent(order.short()),
                                Err(e) => Outcome::Failed(format!("{}: {e}", order.short())),
                            },
                        };
                        let failed = matches!(outcome, Outcome::Failed(_));
                        let written = matches!(outcome, Outcome::Sent(_));
                        match outcome {
                            Outcome::Sent(_) if order == Order::Stop => {
                                stop_written(&mut lock(&self.shared));
                            }
                            Outcome::Failed(what) if order == Order::Stop => {
                                stop_lost(&mut lock(&self.shared), what);
                            }
                            other => lock(&self.shared).outcome = Some(other),
                        }
                        if failed {
                            return false;
                        }
                        let heater = match order {
                            Order::Nozzle(0) => Some(0),
                            Order::Bed(0) => Some(1),
                            _ => None,
                        };
                        if let Some(heater) = heater.filter(|_| written) {
                            let reports = session.state().reports;
                            // the whole state is asked for at once, so that the answer does not wait for the next refresh
                            asked = Instant::now();
                            if session.ask_everything().is_err() {
                                return false;
                            }
                            lock(&self.shared).heat_off_at[heater] = Some(reports);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            match session.pump() {
                Ok(0) => thread::sleep(Duration::from_millis(20)),
                Ok(_) => lock(&self.shared).state = session.state().clone(),
                Err(_) => return false,
            }
            if session.silent_for() > LOST_AFTER {
                return false;
            }
            if asked.elapsed() >= self.refresh {
                asked = Instant::now();
                if session.ask_everything().is_err() {
                    return false;
                }
            } else if session.idle_for() > PING_AFTER && session.ping().is_err() {
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_that_one_way_wrote_stays_sent_when_the_other_fails() {
        let mut s = Snapshot {
            phase: Phase::Connected,
            state: BambuState::new(),
            problem: None,
            remember: None,
            first_seen: None,
            outcome: None,
            stop: Some(Delivery::Sending),
            heat_off_at: [None; 2],
        };
        stop_lost(&mut s, "lost".to_string());
        assert_eq!(s.outcome, Some(Outcome::Failed("lost".to_string())));
        stop_written(&mut s);
        stop_lost(&mut s, "lost".to_string());
        assert_eq!(s.stop, Some(Delivery::Written));
        assert_eq!(s.outcome, Some(Outcome::Sent(Order::Stop.short())));
    }
}
