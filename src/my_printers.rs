// =============================================================================
// EH3D-PHOENIX-3DP - src/my_printers.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The person's own Moonraker, OctoPrint, PrusaLink and Duet printers, read by the program itself over the local network, with no server in between: their settings, their keys
//! (the keychain of the system or a variable of the environment, never a file), the one view of all of them and the few orders that may be given.
//!
//! An `https://` address is spoken to only with `myprinters_tls = on` (off by default) and only to the certificate whose fingerprint is written for that printer.
//!
//! Everything that connects is off until `myprinters_network = on`. Every order is off until `myprinters_orders = on` and needs a confirmation of its own. No order sets a
//! temperature, moves an axis or runs a line of G-code. Tried only against servers made for tests, never against a real printer.

use crate::app_state::AppState;
use crate::config::AppConfig;
use crate::fleet_view::{FleetRow, FleetStatus};
use crate::i18n::{fill, Lang};
use crate::mine_words::W;
use eh3d_serverclient::keychain::{service_of, Vault};
use p3dp_core::{Secret, TempLimits};
use p3dp_gcode::check_program;
use p3dp_link::digest::DigestTransport;
use p3dp_link::duet::DuetDriver;
use p3dp_link::https::{https_authority_of, is_https, TlsTransport};
use p3dp_link::moonraker::MoonrakerDriver;
use p3dp_link::octoprint::OctoPrintDriver;
use p3dp_link::pin::Fingerprint;
use p3dp_link::prusalink::PrusaLinkDriver;
use p3dp_link::tcp::authority_of;
use p3dp_link::{
    Command, Family, HttpTransport, JobState, LinkError, PrinterDriver, PrinterState, TcpLimits,
    TcpTransport,
};
use p3dp_tls::RustlsConnector;
use std::time::Duration;

/// The prefix of the keys of these settings.
pub const KEY_PREFIX: &str = "myprinter";

/// The most printers of the list.
pub const MAX_PRINTERS: u8 = 32;

/// The start of the name of the variable that gives the key of printer N when there is no keychain.
pub const KEY_ENV_PREFIX: &str = "EH3D_PRINTER_KEY_";

/// The largest file that is checked and sent.
pub const MAX_UPLOAD_BYTES: u64 = 256 << 20;

/// One printer of the list, as the settings file has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    pub n: u8,
    pub name: String,
    pub family: String,
    pub address: String,
    /// The user of PrusaLink's Digest sign-in (empty: `maker`).
    pub user: String,
    /// PrusaLink: `digest` (empty) or `key` for the `X-Api-Key` header.
    pub auth: String,
    /// The printer of the catalog it is: its limits are the ones a file is checked against. Needed to send files.
    pub profile: String,
    /// The SHA-256 of the certificate of an `https://` address (the program writes nothing here; the person does).
    pub fingerprint: String,
}

/// The settings of the list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MyPrinters {
    /// `myprinters_network`: whether the program may connect at all.
    pub network: bool,
    /// `myprinters_orders`: whether an order may be given.
    pub orders: bool,
    /// `myprinters_tls`: whether an `https://` address may be connected to. Off by default.
    pub tls: bool,
    pub list: Vec<Entry>,
}

fn family_of(name: &str) -> Option<Family> {
    [
        Family::Moonraker,
        Family::OctoPrint,
        Family::PrusaLink,
        Family::Duet,
    ]
    .into_iter()
    .find(|f| f.name() == name)
}

fn on_off(key: &str, value: &str) -> Result<bool, String> {
    p3dp_core::kv::on_off(key, value).map_err(|e| e.to_string())
}

impl MyPrinters {
    /// The lines of the settings file that `set` reads back; no key of a printer is among them, because none is kept here.
    pub fn to_text(&self) -> String {
        let onoff = |b: bool| if b { "on" } else { "off" };
        let mut s = format!(
            "myprinters_network = {}\nmyprinters_orders = {}\nmyprinters_tls = {}\n",
            onoff(self.network),
            onoff(self.orders),
            onoff(self.tls)
        );
        for e in &self.list {
            for (field, value) in [
                ("name", &e.name),
                ("family", &e.family),
                ("address", &e.address),
                ("user", &e.user),
                ("auth", &e.auth),
                ("profile", &e.profile),
                ("fingerprint", &e.fingerprint),
            ] {
                if !value.is_empty() {
                    s.push_str(&format!("myprinter_{}_{field} = {value}\n", e.n));
                }
            }
        }
        s
    }

    /// Takes one line of the settings file; `false` for a key that is not of the list.
    pub fn set(&mut self, key: &str, value: &str) -> Result<bool, String> {
        match key {
            "myprinters_network" => self.network = on_off(key, value)?,
            "myprinters_orders" => self.orders = on_off(key, value)?,
            "myprinters_tls" => self.tls = on_off(key, value)?,
            _ => {
                let Some((number, field)) = key
                    .strip_prefix("myprinter_")
                    .and_then(|r| r.split_once('_'))
                else {
                    return Ok(false);
                };
                let n = number
                    .parse::<u8>()
                    .ok()
                    .filter(|n| (1..=MAX_PRINTERS).contains(n))
                    .ok_or_else(|| {
                        format!("{key}: the printers are numbered 1 to {MAX_PRINTERS}")
                    })?;
                const FIELDS: [&str; 7] = [
                    "name",
                    "family",
                    "address",
                    "user",
                    "auth",
                    "profile",
                    "fingerprint",
                ];
                if !FIELDS.contains(&field) {
                    return Ok(false);
                }
                let value = value.trim();
                if value.len() > 128 || value.chars().any(char::is_control) {
                    return Err(format!("{key}: at most 128 bytes of plain text"));
                }
                match field {
                    "family" if family_of(value).is_none() => {
                        return Err(format!("{key}: moonraker, octoprint, prusalink or duet"));
                    }
                    // an address with a user or a password in it is refused, so none can be written here
                    "address" => {
                        authority(value).map_err(|e| format!("{key}: {e}"))?;
                    }
                    "fingerprint" if !value.is_empty() => {
                        Fingerprint::parse(value).map_err(|e| format!("{key}: {e}"))?;
                    }
                    "auth" if !["digest", "key"].contains(&value) => {
                        return Err(format!("{key}: digest or key"));
                    }
                    _ => {}
                }
                let at = match self.list.iter().position(|e| e.n >= n) {
                    Some(i) if self.list[i].n == n => i,
                    found => {
                        let i = found.unwrap_or(self.list.len());
                        self.list.insert(
                            i,
                            Entry {
                                n,
                                ..Entry::default()
                            },
                        );
                        i
                    }
                };
                let e = &mut self.list[at];
                let slot = match field {
                    "name" => &mut e.name,
                    "family" => &mut e.family,
                    "address" => &mut e.address,
                    "user" => &mut e.user,
                    "auth" => &mut e.auth,
                    "fingerprint" => &mut e.fingerprint,
                    _ => &mut e.profile,
                };
                *slot = value.to_string();
            }
        }
        Ok(true)
    }

    /// The printer a person named: its number or its name.
    pub fn find(&self, which: &str) -> Option<&Entry> {
        self.list
            .iter()
            .find(|e| which.parse::<u8>() == Ok(e.n))
            .or_else(|| self.list.iter().find(|e| e.label() == which))
    }
}

impl Entry {
    pub fn label(&self) -> String {
        if self.name.is_empty() {
            format!("#{}", self.n)
        } else {
            self.name.clone()
        }
    }

    pub fn family(&self) -> Option<Family> {
        family_of(&self.family)
    }

    /// Whether the printer has what it takes to be connected to.
    pub fn complete(&self) -> bool {
        self.family().is_some() && !self.address.is_empty()
    }

    /// Whether the address is an `https://` one.
    pub fn https(&self) -> bool {
        is_https(&self.address)
    }

    /// What keeps an `https://` address from being connected to: the switch, or a certificate that was never confirmed. Nothing for a plain address.
    pub fn blocked(&self, tls: bool) -> Option<W> {
        if !self.https() {
            None
        } else if !tls {
            Some(W::TlsOff)
        } else if Fingerprint::parse(&self.fingerprint).is_err() {
            Some(W::NoPin)
        } else {
            None
        }
    }

    /// Where its key is kept: tied to the family and the address, so that a changed address is not handed the key of another machine. A key kept for an `https://` address is
    /// not handed to the plain one of the same machine.
    fn account(&self) -> Option<String> {
        let authority = authority(&self.address).ok()?;
        let kind = if self.https() { "tls_" } else { "" };
        Some(format!(
            "printer_key_{kind}{}_{}",
            self.family()?.name(),
            authority.to_ascii_lowercase()
        ))
    }
}

/// The `host:port` of an address of either kind.
fn authority(address: &str) -> Result<String, LinkError> {
    if is_https(address) {
        https_authority_of(address)
    } else {
        authority_of(address)
    }
}

/// The connector that opens the TLS of an `https://` address, with the time of a connection of the list.
pub fn connector() -> RustlsConnector {
    RustlsConnector {
        connect_timeout: Duration::from_millis(link_limits().connect_timeout_ms),
        ..RustlsConnector::default()
    }
}

/// Where the keys come from.
#[derive(Default)]
pub struct Keys {
    pub vault: Option<Box<dyn Vault>>,
    /// The variables `EH3D_PRINTER_KEY_N` that are set.
    pub env: Vec<(u8, Secret)>,
}

impl Keys {
    pub fn system() -> Keys {
        Keys {
            vault: eh3d_serverclient::program_vault(),
            env: (1..=MAX_PRINTERS)
                .filter_map(|n| {
                    let v = std::env::var(format!("{KEY_ENV_PREFIX}{n}")).ok()?;
                    Some((n, Secret::new(v.trim())))
                })
                .collect(),
        }
    }

    /// The key of a printer: the variable first, then the keychain; empty when there is none.
    pub fn of(&self, entry: &Entry) -> Secret {
        if let Some((_, s)) = self.env.iter().find(|(n, _)| *n == entry.n) {
            return s.clone();
        }
        let kept = self
            .vault
            .as_deref()
            .zip(entry.account())
            .and_then(|(v, a)| {
                v.get(&service_of(crate::bambu_direct::KEYCHAIN_APP), &a)
                    .ok()
                    .flatten()
            });
        kept.map_or_else(Secret::default, |k| Secret::new(k.trim()))
    }

    /// Keeps a key in the keychain. Without a keychain it is not written anywhere.
    pub fn keep(&self, entry: &Entry, key: &str, lang: Lang) -> Result<(), String> {
        let key = key.trim();
        if key.is_empty() || key.len() > 256 || !key.bytes().all(|b| (b' '..=b'~').contains(&b)) {
            return Err(W::KeyShape.tr(lang).to_string());
        }
        let account = entry
            .account()
            .ok_or_else(|| W::Incomplete.tr(lang).to_string())?;
        self.vault
            .as_deref()
            .ok_or_else(|| W::NoKeychain.tr(lang).to_string())?
            .set(
                &service_of(crate::bambu_direct::KEYCHAIN_APP),
                &account,
                key,
            )
    }

    pub fn forget(&self, entry: &Entry, lang: Lang) -> Result<(), String> {
        let account = entry
            .account()
            .ok_or_else(|| W::Incomplete.tr(lang).to_string())?;
        self.vault
            .as_deref()
            .ok_or_else(|| W::NoKeychain.tr(lang).to_string())?
            .remove(&service_of(crate::bambu_direct::KEYCHAIN_APP), &account)
    }
}

/// The time limits of a connection to a printer of the list.
pub fn link_limits() -> TcpLimits {
    TcpLimits {
        connect_timeout_ms: 3_000,
        io_timeout_ms: 8_000,
        total_timeout_ms: 30_000,
        ..TcpLimits::default()
    }
}

/// Without a profile nothing is checked against limits, and nothing that could heat is offered: these refuse every temperature.
const NO_HEAT: TempLimits = TempLimits {
    nozzle_c: 0.0,
    bed_c: 0.0,
    chamber_c: None,
};

/// The driver of a printer of the list, over TCP or, for an `https://` address with `tls` on, over TLS to its pinned certificate. Nothing is connected until it is asked
/// something.
pub fn open(
    entry: &Entry,
    key: Secret,
    limits: TempLimits,
    tls: bool,
) -> Result<Box<dyn PrinterDriver>, LinkError> {
    if let Some(why) = entry.blocked(tls) {
        return Err(LinkError::Invalid(why.tr(Lang::En).to_string()));
    }
    if entry.https() {
        let pinned = Fingerprint::parse(&entry.fingerprint)?;
        let transport = TlsTransport::new(&entry.address, pinned, link_limits(), connector())?;
        driver_over(entry, transport, key, limits)
    } else {
        let transport = TcpTransport::new(&entry.address, link_limits())?;
        driver_over(entry, transport, key, limits)
    }
}

fn driver_over<T: HttpTransport + 'static>(
    entry: &Entry,
    tcp: T,
    key: Secret,
    limits: TempLimits,
) -> Result<Box<dyn PrinterDriver>, LinkError> {
    let family = entry
        .family()
        .ok_or_else(|| LinkError::Invalid("the printer has no family".to_string()))?;
    Ok(match family {
        Family::Moonraker => Box::new(MoonrakerDriver::new(tcp, key, limits, false)),
        Family::OctoPrint => Box::new(OctoPrintDriver::new(tcp, key, limits, false)),
        Family::Duet => Box::new(DuetDriver::new(tcp, key, limits, false)),
        Family::PrusaLink if entry.auth == "key" => {
            Box::new(PrusaLinkDriver::new(tcp, key, limits, false))
        }
        Family::PrusaLink => {
            let user = if entry.user.is_empty() {
                "maker"
            } else {
                &entry.user
            };
            let signed = DigestTransport::new(tcp, user, key, "/api/version")?;
            Box::new(PrusaLinkDriver::new(
                signed,
                Secret::default(),
                limits,
                false,
            ))
        }
        Family::Bambu => {
            return Err(LinkError::Invalid(
                "a Bambu printer is read with bambu-direct".to_string(),
            ))
        }
    })
}

/// What was read of one printer.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub n: u8,
    pub label: String,
    pub family: String,
    /// `None`: the printer was not asked (see `blocked`, else it is not complete in the settings file).
    pub outcome: Option<Result<PrinterState, LinkError>>,
    /// Why an `https://` printer was not asked.
    pub blocked: Option<W>,
}

impl Reading {
    /// Whether the printer answered: with its state (not "offline") or with a reply that refuses or cannot be read. One that was not asked, could not be reached or stayed silent did not.
    pub fn answered(&self) -> bool {
        match &self.outcome {
            Some(Ok(s)) => s.state != JobState::Offline,
            Some(Err(e)) => matches!(
                e,
                LinkError::Auth
                    | LinkError::Forbidden
                    | LinkError::Http { .. }
                    | LinkError::BadReply(_)
            ),
            None => false,
        }
    }
}

fn read_one(entry: &Entry, key: Secret, tls: bool) -> Reading {
    let blocked = entry.blocked(tls).filter(|_| entry.complete());
    let outcome = (entry.complete() && blocked.is_none()).then(|| {
        let mut driver = open(entry, key, NO_HEAT, tls)?;
        let state = driver.status();
        driver.close();
        state
    });
    Reading {
        n: entry.n,
        label: entry.label(),
        family: entry.family.clone(),
        outcome,
        blocked,
    }
}

/// Reads the state of every printer of the list, all at once. Only questions are sent. Nothing at all is sent while the network switch is off.
pub fn read_all(mine: &MyPrinters, keys: &Keys) -> Vec<Reading> {
    if !mine.network {
        return Vec::new();
    }
    let jobs: Vec<(Entry, Secret)> = mine.list.iter().map(|e| (e.clone(), keys.of(e))).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .map(|(e, k)| scope.spawn(move || read_one(e, k.clone(), mine.tls)))
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

/// The rows of these printers for the single view.
pub fn rows(readings: &[Reading], lang: Lang) -> Vec<FleetRow> {
    readings
        .iter()
        .map(|r| {
            let (status, job, note) = match &r.outcome {
                None => (
                    FleetStatus::Offline,
                    None,
                    Some(r.blocked.unwrap_or(W::Incomplete).tr(lang).to_string()),
                ),
                Some(Err(e)) => (FleetStatus::Attention, None, Some(e.to_string())),
                Some(Ok(s)) => {
                    let job = s.job.as_ref().filter(|_| s.state.is_active());
                    let status = if s.state == JobState::Offline {
                        FleetStatus::Offline
                    } else if s.state.needs_attention() {
                        FleetStatus::Attention
                    } else if s.state.is_active() {
                        FleetStatus::Printing(
                            job.map_or(0, |j| j.progress_pct.clamp(0.0, 100.0) as u64),
                        )
                    } else if matches!(s.state, JobState::Busy | JobState::Updating) {
                        FleetStatus::Busy
                    } else {
                        FleetStatus::Idle
                    };
                    let name = job.map(|j| j.file.clone()).filter(|f| !f.is_empty());
                    (status, name, None)
                }
            };
            FleetRow {
                id: format!("my:{}", r.n),
                name: r.label.clone(),
                connection: r.family.clone(),
                status,
                job,
                note,
            }
        })
        .collect()
}

/// An order for a printer of the list. None of them sets a temperature, moves an axis or runs a line of G-code by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Pause,
    Resume,
    Cancel,
    /// The emergency stop, where the protocol has one.
    Stop,
    /// Starts a file that is already on the printer (the program cannot check what is in it).
    Start(String),
    /// Sends a G-code file, checked against the limits of the profile of the printer, and starts it if asked.
    Upload {
        name: String,
        data: Vec<u8>,
        start: bool,
    },
}

/// The limits of the profile of a printer, with the ones the person set in the settings.
fn limits_of(config: &AppConfig, profile: &str, lang: Lang) -> Option<TempLimits> {
    let state = AppState::new(config.clone(), lang)
        .ok()?
        .with_limit_overrides();
    state.catalog.find(profile)?.limits
}

/// Whether an order fits what the printer is doing now.
fn fits(order: &Order, state: JobState) -> bool {
    let free = !state.is_active()
        && !matches!(
            state,
            JobState::Offline
                | JobState::Error
                | JobState::Emergency
                | JobState::Busy
                | JobState::Updating
        );
    match order {
        Order::Pause => state == JobState::Printing,
        Order::Resume => state == JobState::Paused,
        Order::Cancel => state.is_active(),
        Order::Stop => true,
        Order::Start(_) => free,
        Order::Upload { start, .. } => {
            if *start {
                free
            } else {
                state != JobState::Offline
            }
        }
    }
}

/// Gives an order. Every reason to refuse it is checked before anything that changes the printer is sent; `confirmed` is the person's yes for this one order.
pub fn give(
    config: &AppConfig,
    keys: &Keys,
    which: &str,
    order: &Order,
    confirmed: bool,
    lang: Lang,
) -> Result<(), String> {
    let mine = &config.mine;
    let word = |w: W| Err(w.tr(lang).to_string());
    if !mine.network {
        return word(W::NetworkOff);
    }
    if !mine.orders {
        return word(W::OrdersOff);
    }
    let Some(entry) = mine.find(which) else {
        return Err(fill(W::Unknown.tr(lang), &[which]));
    };
    if !entry.complete() {
        return word(W::Incomplete);
    }
    if let Some(why) = entry.blocked(mine.tls) {
        return word(why);
    }
    if !confirmed {
        return word(W::Confirm);
    }
    let limits = if let Order::Upload { name, data, .. } = order {
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".gcode") || lower.ends_with(".gco")) {
            return word(W::OnlyText);
        }
        let Some(limits) = limits_of(config, &entry.profile, lang) else {
            return word(W::NoProfile);
        };
        let Ok(text) = std::str::from_utf8(data) else {
            return word(W::OnlyText);
        };
        if let Some(v) = check_program(text, &limits).first() {
            return Err(format!("{}: {}", v.line, v.error));
        }
        limits
    } else {
        NO_HEAT
    };
    let told = |e: LinkError| e.to_string();
    let mut driver = open(entry, keys.of(entry), limits, mine.tls).map_err(told)?;
    // an emergency stop does not wait for a question to be answered
    let result = if *order == Order::Stop {
        driver.command(&Command::EmergencyStop).map_err(told)
    } else {
        driver.status().map_err(told).and_then(|now| {
            if !fits(order, now.state) {
                return Err(fill(
                    W::WrongState.tr(lang),
                    &[crate::i18n::state_text(now.state, lang)],
                ));
            }
            match order {
                Order::Pause => driver.command(&Command::Pause),
                Order::Resume => driver.command(&Command::Resume),
                Order::Cancel => driver.command(&Command::Cancel),
                Order::Stop => driver.command(&Command::EmergencyStop),
                Order::Start(file) => driver.command(&Command::Start { file: file.clone() }),
                Order::Upload { name, data, start } => driver.upload(name, data, *start),
            }
            .map_err(told)
        })
    };
    driver.close();
    result
}

/// A reading of the list that runs beside the window, so that a printer that does not answer does not freeze it.
#[derive(Default)]
pub struct Session {
    pub readings: Vec<Reading>,
    pending: Option<std::sync::mpsc::Receiver<Vec<Reading>>>,
}

impl Session {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Starts a reading; nothing while another is under way or with the network switch off.
    pub fn start(&mut self, mine: &MyPrinters, keys: impl FnOnce() -> Keys + Send + 'static) {
        if self.busy() || !mine.network || mine.list.is_empty() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let mine = mine.clone();
        std::thread::spawn(move || {
            // the window may be closed by then
            let _ = tx.send(read_all(&mine, &keys()));
        });
        self.pending = Some(rx);
    }

    /// Takes the answer if it has come; `true` while one is still awaited.
    pub fn poll(&mut self) -> bool {
        use std::sync::mpsc::TryRecvError;
        match self
            .pending
            .as_ref()
            .map(std::sync::mpsc::Receiver::try_recv)
        {
            Some(Ok(r)) => self.readings = r,
            Some(Err(TryRecvError::Disconnected)) => {}
            Some(Err(TryRecvError::Empty)) => return true,
            None => return false,
        }
        self.pending = None;
        false
    }
}
