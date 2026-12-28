// =============================================================================
// EH3D-PHOENIX-3DP - src/wss_link.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The settings of the secure WebSocket (`wss://`) to a Moonraker or OctoPrint printer, and the function that follows its live state over it. The certificate of such a printer is
//! made by itself, so it is known only by its fingerprint, and the rule is the one of the direct link to a Bambu Lab printer: the SHA-256 written in `wss_fingerprint` is compared with
//! the certificate that is shown before one byte of the WebSocket (and of the API key) is written. There is no setting that takes any certificate, and no fingerprint means no
//! connection. The key of the API is not a setting: the caller gives it. The `ws://` link of the small client is not touched. It has been tried only against a server on a socket of
//! this computer, never against a printer.
//!
//! The first use of a printer is the one moment with no fingerprint: [`WssConfig::peek`] reads the certificate that is shown and writes nothing to it, and [`WssConfig::confirm`]
//! gives the line to remember only when the person gives back the fingerprint they saw. It is never remembered by itself, and another one is never put over a remembered one.

use p3dp_core::kv;
use p3dp_link::pin::Fingerprint;
use p3dp_link::tls::{connect_first_use, TlsConnector};
use p3dp_link::{live, sockjs, PrinterState};
use p3dp_tls::wss::{connect_wss, WssLimits, WssSocket};
use p3dp_tls::RustlsConnector;
use std::fmt;
use std::time::Duration;

/// The prefix of the keys of the secure WebSocket in the settings file.
pub const KEY_PREFIX: &str = "wss_";

/// The path of the WebSocket of Moonraker.
pub const MOONRAKER_PATH: &str = "/websocket";
/// The path of the raw WebSocket of the SockJS of OctoPrint.
pub const OCTOPRINT_PATH: &str = "/sockjs/websocket";

/// Which server is at the other end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WssFamily {
    Moonraker,
    OctoPrint,
}

impl WssFamily {
    pub fn word(self) -> &'static str {
        match self {
            WssFamily::Moonraker => "moonraker",
            WssFamily::OctoPrint => "octoprint",
        }
    }
}

/// What stops a connection before it is tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// `wss_link` is off.
    Off,
    /// No address was written.
    NoHost,
    /// No fingerprint was written: nothing is connected without one.
    NoFingerprint,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Problem::Off => "the secure link is switched off (wss_link = off)",
            Problem::NoHost => "no address was written (wss_host)",
            Problem::NoFingerprint => {
                "no fingerprint was written (wss_fingerprint): the program never connects without the certificate it was told to expect"
            }
        })
    }
}

/// A certificate that was read at an address and not yet trusted.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// `host:port` at which it was read.
    pub address: String,
    pub fingerprint: Fingerprint,
}

/// Why the certificate of a first use is not read or not remembered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FirstUse {
    /// The settings do not allow a connection (off, or no address).
    Settings(Problem),
    /// Nothing answered at the address with TLS.
    Unreachable,
    /// The address of the settings is not the one the certificate was read at.
    Moved,
    /// The fingerprint that the person confirmed is not the one that was shown (this is the one shown).
    Mismatch(Fingerprint),
    /// Another certificate is remembered already: it has to be forgotten first.
    AlreadyPinned,
}

/// The settings of the secure WebSocket.
#[derive(Debug, Clone, PartialEq)]
pub struct WssConfig {
    /// `wss_link`: whether the program may open the secure WebSocket at all. Off by default.
    pub enabled: bool,
    pub family: WssFamily,
    pub host: String,
    pub port: u16,
    /// Empty: the path of the family.
    pub path: String,
    /// The SHA-256 of the certificate of the printer (the program writes nothing here; the person does).
    pub fingerprint: String,
    pub timeout_s: u64,
}

impl Default for WssConfig {
    fn default() -> WssConfig {
        WssConfig {
            enabled: false,
            family: WssFamily::Moonraker,
            host: String::new(),
            port: 443,
            path: String::new(),
            fingerprint: String::new(),
            timeout_s: 10,
        }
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

impl WssConfig {
    /// Takes one line of the settings file; `Ok(false)` when the key is not one of the secure link. The error names the key.
    pub fn set(&mut self, key: &str, value: &str) -> Result<bool, String> {
        let flag = || kv::on_off(key, value).map_err(|e| e.to_string());
        let int = |lo: i64, hi: i64| kv::int_in(key, value, lo, hi).map_err(|e| e.to_string());
        match key {
            "wss_link" => self.enabled = flag()?,
            "wss_family" => {
                self.family = match value {
                    "moonraker" => WssFamily::Moonraker,
                    "octoprint" => WssFamily::OctoPrint,
                    _ => return Err(format!("{key}: moonraker or octoprint")),
                }
            }
            "wss_host" => {
                if !host_ok(value) {
                    return Err(format!(
                        "{key}: a name or an address: letters, digits, dots and hyphens"
                    ));
                }
                self.host = value.to_string();
            }
            "wss_port" => self.port = int(1, 65_535)? as u16,
            "wss_path" => {
                if !value.is_empty()
                    && (!value.starts_with('/')
                        || value.chars().any(|c| c.is_control() || c == ' '))
                {
                    return Err(format!(
                        "{key}: empty, or a path that starts with / and has no space"
                    ));
                }
                self.path = value.to_string();
            }
            "wss_fingerprint" => {
                if !value.is_empty() {
                    Fingerprint::parse(value).map_err(|e| format!("{key}: {e}"))?;
                }
                self.fingerprint = value.to_string();
            }
            "wss_timeout_s" => self.timeout_s = int(2, 60)? as u64,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The lines of the settings file.
    pub fn to_text(&self) -> String {
        format!(
            "wss_link = {}\nwss_family = {}\nwss_host = {}\nwss_port = {}\nwss_path = {}\nwss_fingerprint = {}\nwss_timeout_s = {}\n",
            on_off(self.enabled),
            self.family.word(),
            self.host,
            self.port,
            self.path,
            self.fingerprint,
            self.timeout_s,
        )
    }

    /// The path that is asked for.
    pub fn path(&self) -> &str {
        if !self.path.is_empty() {
            &self.path
        } else {
            match self.family {
                WssFamily::Moonraker => MOONRAKER_PATH,
                WssFamily::OctoPrint => OCTOPRINT_PATH,
            }
        }
    }

    /// The fingerprint that the certificate must have, or what is missing. Nothing is connected.
    pub fn pinned(&self) -> Result<Fingerprint, Problem> {
        if !self.enabled {
            return Err(Problem::Off);
        }
        if self.host.is_empty() {
            return Err(Problem::NoHost);
        }
        if self.fingerprint.is_empty() {
            return Err(Problem::NoFingerprint);
        }
        Fingerprint::parse(&self.fingerprint).map_err(|_| Problem::NoFingerprint)
    }

    /// `host:port` of the settings.
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// Whether the settings allow a connection at all: switched on and with an address. No fingerprint is asked for here.
    pub fn reachable(&self) -> Result<(), Problem> {
        if !self.enabled {
            return Err(Problem::Off);
        }
        if self.host.is_empty() {
            return Err(Problem::NoHost);
        }
        Ok(())
    }

    /// Reads the certificate that is shown at the address: the TLS handshake and nothing else, no byte of the program or of the API key is written, and the channel is closed.
    /// Nothing is trusted and nothing is kept: the person has to compare the fingerprint and give it back to [`WssConfig::confirm`].
    pub fn peek(&self, connector: &mut dyn TlsConnector) -> Result<Shown, FirstUse> {
        self.reachable().map_err(FirstUse::Settings)?;
        let mut channel = connect_first_use(connector, &self.host, self.port)
            .map_err(|_| FirstUse::Unreachable)?;
        let fingerprint = *channel.fingerprint();
        channel.close();
        Ok(Shown {
            address: self.address(),
            fingerprint,
        })
    }

    /// The value of `wss_fingerprint` to keep after a first use: only when `seen` (what the person says they saw and compared) is the certificate that was shown, the address is
    /// still the same and no other certificate is remembered.
    pub fn confirm(&self, shown: &Shown, seen: &Fingerprint) -> Result<String, FirstUse> {
        self.reachable().map_err(FirstUse::Settings)?;
        if shown.address != self.address() {
            return Err(FirstUse::Moved);
        }
        if *seen != shown.fingerprint {
            return Err(FirstUse::Mismatch(shown.fingerprint));
        }
        if !self.fingerprint.is_empty()
            && Fingerprint::parse(&self.fingerprint).ok() != Some(shown.fingerprint)
        {
            return Err(FirstUse::AlreadyPinned);
        }
        Ok(shown.fingerprint.to_hex())
    }

    /// The connector that really opens TLS connections, with the time of the settings.
    pub fn network_connector(&self) -> RustlsConnector {
        RustlsConnector {
            connect_timeout: Duration::from_secs(self.timeout_s),
            ..RustlsConnector::default()
        }
    }

    /// Like [`WssConfig::follow`] with no end of its own: it follows while `go` says so or until the server closes. `go` is asked after every message.
    pub fn follow_while(
        &self,
        connector: &mut dyn TlsConnector,
        api_key: Option<&str>,
        go: &mut dyn FnMut(Option<&PrinterState>) -> bool,
    ) -> Result<(), String> {
        let mut ws = self.open_socket(connector, api_key)?;
        match self.family {
            WssFamily::Moonraker => live::follow_moonraker_while(&mut ws, go),
            WssFamily::OctoPrint => sockjs::follow_while(&mut ws, None, go),
        }
        .map_err(|e| e.to_string())
    }

    fn open_socket(
        &self,
        connector: &mut dyn TlsConnector,
        api_key: Option<&str>,
    ) -> Result<WssSocket, String> {
        let pinned = self.pinned().map_err(|p| p.to_string())?;
        let headers: Vec<(&str, &str)> = api_key.map(|k| ("X-Api-Key", k)).into_iter().collect();
        let limits = WssLimits {
            idle: Duration::from_secs(self.timeout_s),
            ..WssLimits::default()
        };
        connect_wss(
            connector,
            &self.host,
            self.port,
            self.path(),
            &headers,
            &pinned,
            limits,
        )
        .map_err(|e| e.to_string())
    }

    /// Opens the secure WebSocket and follows the printer until `updates` states were read or the server closes. `api_key` goes in the header `X-Api-Key` of the handshake, after the
    /// certificate was accepted; `login` is the user and the session of OctoPrint (a guest session sends none). Nothing is sent to a computer whose certificate is not the pinned one.
    pub fn follow(
        &self,
        connector: &mut dyn TlsConnector,
        api_key: Option<&str>,
        login: Option<(&str, &str)>,
        updates: usize,
    ) -> Result<Vec<PrinterState>, String> {
        let mut ws = self.open_socket(connector, api_key)?;
        match self.family {
            WssFamily::Moonraker => live::follow_moonraker(&mut ws, updates),
            WssFamily::OctoPrint => sockjs::follow(&mut ws, login, updates),
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(c: char) -> String {
        c.to_string().repeat(64)
    }

    #[test]
    fn everything_is_off_and_nothing_connects_by_default() {
        let c = WssConfig::default();
        assert!(!c.enabled);
        assert_eq!(c.pinned(), Err(Problem::Off));
        assert_eq!(c.path(), "/websocket");
        let mut c = WssConfig::default();
        c.set("wss_link", "on").unwrap();
        assert_eq!(c.pinned(), Err(Problem::NoHost));
        c.set("wss_host", "printer.local").unwrap();
        // switched on and with an address, but no fingerprint: refused, never "any certificate"
        assert_eq!(c.pinned(), Err(Problem::NoFingerprint));
        c.set("wss_fingerprint", &fp('a')).unwrap();
        assert_eq!(c.pinned().unwrap(), Fingerprint::parse(&fp('a')).unwrap());
    }

    #[test]
    fn the_keys_are_checked_and_written_back() {
        let mut c = WssConfig::default();
        for (k, v) in [
            ("wss_link", "on"),
            ("wss_family", "octoprint"),
            ("wss_host", "192.168.1.20"),
            ("wss_port", "5001"),
            ("wss_path", "/sockjs/websocket"),
            ("wss_fingerprint", &fp('B')),
            ("wss_timeout_s", "20"),
        ] {
            assert!(c.set(k, v).unwrap(), "{k}");
        }
        assert!(!c.set("bambu_host", "x").unwrap());
        let mut back = WssConfig::default();
        for line in c.to_text().lines() {
            let (k, v) = line
                .split_once(" = ")
                .unwrap_or((line.trim_end_matches(" ="), ""));
            back.set(k.trim(), v.trim()).unwrap();
        }
        assert_eq!(back, c);
        for (k, v) in [
            ("wss_link", "maybe"),
            ("wss_family", "klipper"),
            ("wss_host", "a b"),
            ("wss_host", "x/y"),
            ("wss_port", "0"),
            ("wss_port", "70000"),
            ("wss_path", "websocket"),
            ("wss_path", "/a b"),
            ("wss_fingerprint", "abc"),
            ("wss_fingerprint", &"g".repeat(64)),
            ("wss_timeout_s", "1"),
            ("wss_timeout_s", "61"),
        ] {
            assert!(WssConfig::default().set(k, v).is_err(), "{k} = {v}");
        }
    }

    #[test]
    fn the_path_follows_the_family_unless_one_is_written() {
        let mut c = WssConfig::default();
        c.set("wss_family", "octoprint").unwrap();
        assert_eq!(c.path(), "/sockjs/websocket");
        c.set("wss_path", "/proxy/websocket").unwrap();
        assert_eq!(c.path(), "/proxy/websocket");
    }

    #[test]
    fn a_certificate_is_remembered_only_when_the_person_gives_back_what_was_shown() {
        let mut c = WssConfig::default();
        let mut never = p3dp_link::tls::NoTls;
        assert_eq!(c.peek(&mut never), Err(FirstUse::Settings(Problem::Off)));
        c.set("wss_link", "on").unwrap();
        assert_eq!(c.peek(&mut never), Err(FirstUse::Settings(Problem::NoHost)));
        c.set("wss_host", "printer.local").unwrap();
        assert_eq!(c.peek(&mut never), Err(FirstUse::Unreachable));
        let (a, b) = (
            Fingerprint::parse(&fp('a')).unwrap(),
            Fingerprint::parse(&fp('b')).unwrap(),
        );
        let shown = Shown {
            address: c.address(),
            fingerprint: a,
        };
        assert_eq!(c.confirm(&shown, &b), Err(FirstUse::Mismatch(a)));
        assert_eq!(c.confirm(&shown, &a).unwrap(), a.to_hex());
        c.set("wss_port", "5001").unwrap();
        assert_eq!(c.confirm(&shown, &a), Err(FirstUse::Moved));
        c.set("wss_port", "443").unwrap();
        c.set("wss_fingerprint", &fp('b')).unwrap();
        assert_eq!(c.confirm(&shown, &a), Err(FirstUse::AlreadyPinned));
        c.set("wss_link", "off").unwrap();
        assert_eq!(c.confirm(&shown, &a), Err(FirstUse::Settings(Problem::Off)));
    }

    #[test]
    fn follow_refuses_before_connecting_when_the_settings_do_not_allow_it() {
        let mut c = WssConfig::default();
        let mut never = p3dp_link::tls::NoTls;
        let e = c.follow(&mut never, None, None, 1).unwrap_err();
        assert!(e.contains("switched off"), "{e}");
        c.set("wss_link", "on").unwrap();
        c.set("wss_host", "printer.local").unwrap();
        let e = c.follow(&mut never, None, None, 1).unwrap_err();
        assert!(e.contains("no fingerprint"), "{e}");
    }
}
