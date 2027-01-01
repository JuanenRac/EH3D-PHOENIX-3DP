// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-server-bridge/src/settings.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The settings of the link to the server: the same keys, ranges and defaults as the common client of the suite, plus the switch of the stand-alone mode.

use p3dp_core::kv;
use p3dp_core::{CoreError, Secret};

/// The keys of the link.
#[derive(Clone, PartialEq, Eq)]
pub struct Settings {
    /// `host:port`, or empty when there is no server.
    pub server_address: String,
    /// The token of the program (never shown, never logged).
    pub server_token: Secret,
    /// The machine the jobs are for.
    pub server_machine: String,
    /// How long one try may take, 1 to 120 seconds.
    pub server_timeout_s: u32,
    /// How many more tries after a failure on the network, 0 to 5.
    pub server_retries: u32,
    /// Look for the server on the local network (off by default; nothing announces it yet).
    pub server_mdns: bool,
    /// The most MiB read from one answer, 1 to 256.
    pub server_max_answer_mib: u32,
    /// The stand-alone mode: talk to a printer directly when there is no server. Off by default.
    pub direct_mode: bool,
    /// The key of this station on the server (`eh3dst_...`, never shown, never logged): the login sends it, so the server counts it as made at the workshop. Empty: none.
    pub server_station_key: Secret,
    /// Plain HTTP also to an address outside the local network (off: only this computer and private addresses).
    pub server_plain_any_host: bool,
    /// With an `https://` address: the SHA-256 fingerprints of the certificate of the server (comma-separated) and whether only those are taken (on).
    pub server_tls_pin: String,
    pub server_tls_pinning: bool,
    /// The token is kept in the keychain of the system and not in the settings file: the switch `server_token_keychain` of the common client of the
    /// suite (on by default). See [`Settings::resolve_token`].
    pub server_token_keychain: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            server_address: String::new(),
            server_token: Secret::default(),
            server_machine: String::new(),
            server_timeout_s: 15,
            server_retries: 2,
            server_mdns: false,
            server_max_answer_mib: 8,
            direct_mode: false,
            server_station_key: Secret::default(),
            server_plain_any_host: false,
            server_tls_pin: String::new(),
            server_tls_pinning: true,
            server_token_keychain: true,
        }
    }
}

// the token never reaches a log through `{:?}`
impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("server_address", &self.server_address)
            .field("server_token", &self.server_token)
            .field("server_machine", &self.server_machine)
            .field("server_timeout_s", &self.server_timeout_s)
            .field("server_retries", &self.server_retries)
            .field("server_mdns", &self.server_mdns)
            .field("server_max_answer_mib", &self.server_max_answer_mib)
            .field("direct_mode", &self.direct_mode)
            .field("server_station_key", &self.server_station_key)
            .field("server_plain_any_host", &self.server_plain_any_host)
            .field("server_tls_pin", &self.server_tls_pin)
            .field("server_tls_pinning", &self.server_tls_pinning)
            .field("server_token_keychain", &self.server_token_keychain)
            .finish()
    }
}

/// How the program reaches its printers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connection {
    /// Through the server at this address (the normal way).
    ViaServer(String),
    /// There is no address but discovery is on; the program has no resolver, so this is the state "look for it".
    Discover,
    /// Stand-alone: straight to a printer, with no shared queue and no permissions.
    Direct,
    /// Nothing is set: nothing is sent anywhere.
    NotConfigured,
}

/// Checks a `host:port`.
pub fn valid_address(a: &str) -> Result<(), String> {
    if a.is_empty() {
        return Ok(());
    }
    // an https:// address is reached over TLS with the certificate of the server pinned (server_tls_pin)
    let a = match a.get(..8) {
        Some(head) if head.eq_ignore_ascii_case("https://") => &a[8..],
        _ => a,
    };
    if a.contains("://") {
        return Err(
            "write host:port (or https://host:port), without http:// or a path".to_string(),
        );
    }
    if a.contains(char::is_whitespace)
        || a.contains('/')
        || a.contains('?')
        || a.contains('#')
        || a.contains('@')
    {
        return Err("an address has no spaces, no path and no user".to_string());
    }
    let (host, port) = a
        .rsplit_once(':')
        .ok_or("the port is missing (host:port)")?;
    let host_ok = if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        !inner.is_empty()
            && inner
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || b == b':' || b == b'.')
    } else {
        !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_')
    };
    if !host_ok {
        return Err("the host has characters that a host cannot have".to_string());
    }
    match port.parse::<u32>() {
        Ok(p) if (1..=65535).contains(&p) => Ok(()),
        _ => Err("the port must be a number from 1 to 65535".to_string()),
    }
}

/// Whether the host is in the local network: an address of loopback or of a private range, read as an address (a name that only begins like one,
/// such as `10.example.com`, is not), or the name `localhost` or a name of the local network that ends in `.local`.
fn is_local_host(host: &str) -> bool {
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    match bare.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private(),
        // loopback and the unique local addresses (fc00::/7)
        Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00,
        Err(_) => {
            let name = bare.to_ascii_lowercase();
            name == "localhost" || name.ends_with(".local")
        }
    }
}

impl Settings {
    pub const KEYS: [&'static str; 13] = [
        "server_address",
        "server_token",
        "server_machine",
        "server_timeout_s",
        "server_retries",
        "server_mdns",
        "server_max_answer_mib",
        "direct_mode",
        "server_station_key",
        "server_plain_any_host",
        "server_tls_pin",
        "server_tls_pinning",
        "server_token_keychain",
    ];

    /// Sets one key. A value out of its range is an error that names the key and changes nothing; a key that is not one of these gives `Ok(false)` (it belongs to the program).
    pub fn set(&mut self, key: &str, value: &str) -> Result<bool, CoreError> {
        match key {
            "server_address" => {
                let v = value.trim();
                valid_address(v).map_err(|e| CoreError::Invalid(format!("server_address: {e}")))?;
                self.server_address = v.to_string();
            }
            "server_token" => {
                let v = value.trim();
                if v.contains(char::is_whitespace) || v.len() > 512 {
                    return Err(CoreError::Invalid(
                        "server_token: no spaces and at most 512 characters".to_string(),
                    ));
                }
                self.server_token = Secret::new(v);
            }
            "server_machine" => {
                let v = value.trim();
                if v.len() > 64
                    || !v
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                {
                    return Err(CoreError::Invalid(
                        "server_machine: letters, digits, - _ . and at most 64 characters"
                            .to_string(),
                    ));
                }
                self.server_machine = v.to_string();
            }
            "server_timeout_s" => self.server_timeout_s = kv::int_in(key, value, 1, 120)? as u32,
            "server_retries" => self.server_retries = kv::int_in(key, value, 0, 5)? as u32,
            "server_mdns" => self.server_mdns = kv::on_off(key, value)?,
            "server_max_answer_mib" => {
                self.server_max_answer_mib = kv::int_in(key, value, 1, 256)? as u32
            }
            "direct_mode" => self.direct_mode = kv::on_off(key, value)?,
            "server_station_key" => {
                let v = value.trim();
                if !v.is_empty()
                    && (!v.starts_with("eh3dst_")
                        || v.contains(char::is_whitespace)
                        || v.len() > 200)
                {
                    return Err(CoreError::Invalid(
                        "server_station_key: the key of a station (eh3dst_...) with no space"
                            .to_string(),
                    ));
                }
                self.server_station_key = Secret::new(v);
            }
            "server_plain_any_host" => self.server_plain_any_host = kv::on_off(key, value)?,
            "server_tls_pin" => {
                let mut link = eh3d_serverclient::Settings::default();
                link.set("server_tls_pin", value)
                    .map_err(|e| CoreError::Invalid(e.to_string()))?;
                self.server_tls_pin = link.server_tls_pin.join(",");
            }
            "server_tls_pinning" => self.server_tls_pinning = kv::on_off(key, value)?,
            "server_token_keychain" => self.server_token_keychain = kv::on_off(key, value)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Reads the keys it knows from the text of a settings file; the error names the line.
    pub fn from_text(text: &str) -> Result<Settings, CoreError> {
        let mut s = Settings::default();
        for e in kv::parse(text)? {
            s.set(&e.key, &e.value)
                .map_err(|err| CoreError::Invalid(format!("line {}: {err}", e.line)))?;
        }
        Ok(s)
    }

    /// The settings as text. The token is written as `***` unless `reveal` is true (only the program that writes its own file asks for it).
    pub fn to_text(&self, reveal: bool) -> String {
        let token = if self.server_token.is_empty() {
            String::new()
        } else if reveal {
            self.server_token.expose().to_string()
        } else {
            "***".to_string()
        };
        let station = if self.server_station_key.is_empty() {
            String::new()
        } else if reveal {
            self.server_station_key.expose().to_string()
        } else {
            "***".to_string()
        };
        let mut out = format!(
            "server_address = {}\nserver_token = {}\nserver_machine = {}\nserver_timeout_s = {}\nserver_retries = {}\nserver_mdns = {}\nserver_max_answer_mib = {}\ndirect_mode = {}\n",
            self.server_address,
            token,
            self.server_machine,
            self.server_timeout_s,
            self.server_retries,
            if self.server_mdns { "on" } else { "off" },
            self.server_max_answer_mib,
            if self.direct_mode { "on" } else { "off" }
        );
        out.push_str(&format!(
            "server_station_key = {}\nserver_plain_any_host = {}\nserver_tls_pin = {}\nserver_tls_pinning = {}\nserver_token_keychain = {}\n",
            station,
            if self.server_plain_any_host { "on" } else { "off" },
            self.server_tls_pin,
            if self.server_tls_pinning { "on" } else { "off" },
            if self.server_token_keychain { "on" } else { "off" }
        ));
        out
    }

    /// The token of the server by the switch `server_token_keychain`, for the settings read from the file at `path` (the keychain of the common
    /// client of the suite): a token still written in the file is moved into the keychain `vault` and the line `server_token` of the file is left
    /// empty; with no token in the file it is read from the keychain; with no keychain, or the switch off, it stays in the file, which only its owner
    /// can read. The keychain keeps one token per server, under the origin of `server_address`: another address does not get it. Gives the warning to show, if any. The program passes `eh3d_serverclient::program_vault()`; a test passes a keychain in memory.
    pub fn resolve_token(
        &mut self,
        path: &std::path::Path,
        vault: Option<&dyn eh3d_serverclient::Vault>,
    ) -> Option<String> {
        let loaded = eh3d_serverclient::resolve_file_token(
            vault,
            crate::client::APP,
            path,
            &self.server_address,
            self.server_token.expose(),
            self.server_token_keychain,
        );
        self.server_token = Secret::new(loaded.token.expose());
        loaded.warning
    }

    /// How the program reaches its printers: through the server if there is an address, else discovery if it is on, else straight to a printer if the stand-alone mode is on.
    pub fn connection(&self) -> Connection {
        if !self.server_address.is_empty() {
            Connection::ViaServer(self.server_address.clone())
        } else if self.server_mdns {
            Connection::Discover
        } else if self.direct_mode {
            Connection::Direct
        } else {
            Connection::NotConfigured
        }
    }

    /// A warning when the token would travel in the clear to an address that is not in the local network.
    pub fn plain_token_warning(&self) -> Option<&'static str> {
        if self.server_token.is_empty() || self.server_address.is_empty() {
            return None;
        }
        if self
            .server_address
            .get(..8)
            .is_some_and(|h| h.eq_ignore_ascii_case("https://"))
        {
            return None;
        }
        let host = self
            .server_address
            .rsplit_once(':')
            .map_or(self.server_address.as_str(), |(h, _)| h);
        if is_local_host(host) {
            None
        } else {
            Some("the token travels without encryption to an address outside the local network: put the server behind HTTPS")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_kept_for_one_server_is_not_given_to_another() {
        let dir = std::env::temp_dir().join(format!("phoenix-3dp-two-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p3dp.cfg");
        let vault = eh3d_serverclient::MemoryVault::default();
        let read = |text: &str| {
            std::fs::write(&file, text).unwrap();
            let mut s = Settings::from_text(text).unwrap();
            s.resolve_token(&file, Some(&vault));
            s.server_token.expose().to_string()
        };
        let first = "server_address = 10.20.30.40:18200\n";
        assert_eq!(
            read(&format!("{first}server_token = tok-first\n")),
            "tok-first"
        );
        assert!(read("server_address = 10.20.30.41:18200\n").is_empty());
        assert_eq!(read(first), "tok-first");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_defaults_are_the_ones_of_the_common_client() {
        let s = Settings::default();
        assert_eq!(
            (
                s.server_timeout_s,
                s.server_retries,
                s.server_max_answer_mib
            ),
            (15, 2, 8)
        );
        assert!(!s.server_mdns && !s.direct_mode);
        assert_eq!(s.connection(), Connection::NotConfigured);
        assert_eq!(Settings::from_text(&s.to_text(true)).unwrap(), s);
    }

    #[test]
    fn every_key_is_known_and_ranges_are_enforced() {
        let mut s = Settings::default();
        for (k, ok, bad) in [
            ("server_timeout_s", "120", "121"),
            ("server_timeout_s", "1", "0"),
            ("server_retries", "5", "6"),
            ("server_max_answer_mib", "256", "257"),
            ("server_mdns", "on", "maybe"),
            ("direct_mode", "off", "2x"),
            ("server_address", "10.0.0.5:18200", "http://x:1"),
            ("server_machine", "bungard-1", "a b"),
            ("server_token", "abc123", "a b"),
        ] {
            assert_eq!(s.set(k, ok), Ok(true), "{k}");
            assert!(s.set(k, bad).is_err(), "{k} {bad}");
        }
        assert_eq!(s.set("something_else", "1"), Ok(false));
        let text = s.to_text(false);
        for k in Settings::KEYS {
            assert!(text.contains(k), "{k}");
        }
    }

    #[test]
    fn the_token_moves_from_the_settings_file_to_the_keychain_by_the_one_switch_of_the_client() {
        let dir = std::env::temp_dir().join(format!("phoenix-3dp-keychain-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p3dp.cfg");
        let text = "server_address = 10.20.30.40:18200\nserver_token = tok-in-file\nserver_machine = printer-1\n";
        std::fs::write(&file, text).unwrap();
        let vault = eh3d_serverclient::MemoryVault::default();
        let mut s = Settings::from_text(text).unwrap();
        assert!(s.server_token_keychain, "on by default");
        assert!(s.resolve_token(&file, Some(&vault)).is_none());
        assert_eq!(s.server_token.expose(), "tok-in-file");
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(!written.contains("tok-in-file"), "{written}");
        assert!(written.contains("server_machine = printer-1"), "{written}");
        // read again: the file has no token, the keychain has it
        let mut again = Settings::from_text(&written).unwrap();
        again.resolve_token(&file, Some(&vault));
        assert_eq!(again.server_token.expose(), "tok-in-file");
        // the switch off: the token stays in the file
        let off = "server_token = tok-off\nserver_token_keychain = off\n";
        std::fs::write(&file, off).unwrap();
        let mut kept = Settings::from_text(off).unwrap();
        kept.resolve_token(&file, Some(&eh3d_serverclient::MemoryVault::default()));
        assert_eq!(kept.server_token.expose(), "tok-off");
        assert!(std::fs::read_to_string(&file).unwrap().contains("tok-off"));
        // no keychain: it stays, with a warning; a value that is not a switch is refused
        let mut plain = Settings::from_text("server_token = tok-plain\n").unwrap();
        assert!(plain.resolve_token(&file, None).is_some());
        assert_eq!(plain.server_token.expose(), "tok-plain");
        assert!(Settings::from_text("server_token_keychain = maybe\n").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_value_changes_nothing() {
        let mut s = Settings::default();
        s.set("server_retries", "4").unwrap();
        assert!(s.set("server_retries", "9").is_err());
        assert_eq!(s.server_retries, 4);
    }

    #[test]
    fn addresses() {
        for ok in [
            "",
            "localhost:18200",
            "10.0.0.2:80",
            "my-server.local:443",
            "[::1]:18200",
            "[fe80::1]:1",
        ] {
            assert!(valid_address(ok).is_ok(), "{ok}");
        }
        for bad in [
            "host",
            "host:0",
            "host:70000",
            "host:abc",
            "http://h:1",
            "h:1/x",
            "h :1",
            "user@h:1",
            ":80",
            "[]:1",
            "ho!st:1",
            "[xyz]:1",
        ] {
            assert!(valid_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_key_of_the_station_and_the_secure_link_are_read_written_and_never_shown() {
        let d = Settings::default();
        assert!(d.server_station_key.is_empty() && !d.server_plain_any_host);
        assert!(d.server_tls_pin.is_empty() && d.server_tls_pinning);
        let pin = "AB:".repeat(31) + "AB";
        let s = Settings::from_text(&format!(
            "server_address = https://192.0.2.10:18443\nserver_station_key = eh3dst_bench\nserver_plain_any_host = on\nserver_tls_pin = {pin}\nserver_tls_pinning = off\n"
        ))
        .unwrap();
        assert_eq!(s.server_station_key.expose(), "eh3dst_bench");
        assert_eq!(s.server_tls_pin, "ab".repeat(32));
        assert!(s.server_plain_any_host && !s.server_tls_pinning);
        assert!(!format!("{s:?}").contains("eh3dst_bench"));
        assert!(!s.to_text(false).contains("eh3dst_bench"));
        assert_eq!(Settings::from_text(&s.to_text(true)).unwrap(), s);
        let link = crate::client::link_settings(&s).unwrap();
        assert_eq!(link.server_address, "https://192.0.2.10:18443");
        assert_eq!(link.server_station_key.expose(), "eh3dst_bench");
        assert_eq!(link.server_tls_pin, vec!["ab".repeat(32)]);
        for bad in [
            "server_station_key = no-station",
            "server_tls_pin = 1234",
            "server_tls_pinning = maybe",
            "server_address = https://h",
        ] {
            assert!(Settings::from_text(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_token_is_never_shown() {
        let mut s = Settings::default();
        s.set("server_token", "topsecret").unwrap();
        assert!(!format!("{s:?}").contains("topsecret"));
        assert!(!s.to_text(false).contains("topsecret"));
        assert!(s.to_text(false).contains("***"));
        assert!(s.to_text(true).contains("topsecret"));
    }

    #[test]
    fn the_connection_depends_on_what_is_set() {
        let mut s = Settings::default();
        s.set("direct_mode", "on").unwrap();
        assert_eq!(s.connection(), Connection::Direct);
        s.set("server_mdns", "on").unwrap();
        assert_eq!(s.connection(), Connection::Discover);
        s.set("server_address", "10.0.0.1:18200").unwrap();
        assert_eq!(
            s.connection(),
            Connection::ViaServer("10.0.0.1:18200".into())
        );
    }

    #[test]
    fn the_warning_for_a_token_in_the_clear() {
        let mut s = Settings::default();
        s.set("server_token", "t").unwrap();
        s.set("server_address", "10.20.30.40:18200").unwrap();
        assert!(s.plain_token_warning().is_none());
        for local in [
            "localhost:1",
            "127.0.0.1:1",
            "10.1.2.3:1",
            "172.20.0.1:1",
            "nas.local:1",
        ] {
            s.set("server_address", local).unwrap();
            assert!(s.plain_token_warning().is_none(), "{local}");
        }
        for far in ["example.org:1", "8.8.8.8:1", "172.32.0.1:1"] {
            s.set("server_address", far).unwrap();
            assert!(s.plain_token_warning().is_some(), "{far}");
        }
        s.set("server_token", "").unwrap();
        assert!(s.plain_token_warning().is_none());
    }

    #[test]
    fn a_name_that_only_begins_like_a_private_address_is_not_local() {
        let mut s = Settings::default();
        s.set("server_token", "t").unwrap();
        for far in [
            "10.example.com:18200",
            "192.168.example.net:1",
            "127.x.org:1",
            "172.16.example.org:1",
            "10.0.0.1.example.com:1",
            "notlocal:1",
        ] {
            s.set("server_address", far).unwrap();
            assert!(s.plain_token_warning().is_some(), "{far}");
        }
        for local in [
            "192.168.1.9:1",
            "172.31.255.1:1",
            "[::1]:1",
            "[fd00::5]:1",
            "LOCALHOST:1",
            "Printer.LOCAL:1",
        ] {
            s.set("server_address", local).unwrap();
            assert!(s.plain_token_warning().is_none(), "{local}");
        }
    }

    #[test]
    fn a_file_names_the_line_that_is_wrong() {
        let e = Settings::from_text("server_retries = 3\nserver_timeout_s = 500\n")
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("line 2") && e.contains("server_timeout_s"),
            "{e}"
        );
        let s = Settings::from_text("# mine\nserver_address = a:1\nsome_other_key = 3\n").unwrap();
        assert_eq!(s.server_address, "a:1");
    }
}
