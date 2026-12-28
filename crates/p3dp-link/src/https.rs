// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/https.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! HTTP/1.1 over TLS to one address, only to a certificate with the pinned fingerprint: the transport of an `https://` address of a Moonraker or an OctoPrint of the person. It
//! writes the same requests and reads the same answers, under the same limits, as the plain transport of [`crate::tcp`]; the TLS itself is a [`TlsConnector`] (the crate
//! `p3dp-tls` has the real one), and nothing of a request, the key of the API included, is written before the certificate was compared. There is no name check and no authority:
//! a printer signs its own certificate. Tried only against servers made for tests, never against a real printer.

use crate::error::LinkError;
use crate::pin::Fingerprint;
use crate::tcp::{authority_of, encode_request, read_answer, write_within, TcpLimits};
use crate::tls::{connect_pinned, PinnedChannel, TlsConnector};
use crate::transport::{HttpRequest, HttpResponse, HttpTransport};
use std::io::{Error, ErrorKind, Read, Write};
use std::time::{Duration, Instant};

/// Whether an address is written with `https://`.
pub fn is_https(address: &str) -> bool {
    address
        .trim()
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
}

/// The `host:port` of an address `https://host[:port][/]`; the port is 443 when none is written.
pub fn https_authority_of(address: &str) -> Result<String, LinkError> {
    let bad =
        |why: &str| LinkError::Invalid(format!("the address {address:?} is not usable: {why}"));
    if !is_https(address) {
        return Err(bad("it does not start with https://"));
    }
    let rest = &address.trim()[8..];
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let has_port = match rest.rfind(']') {
        Some(end) => rest[end + 1..].starts_with(':'),
        None => rest.contains(':'),
    };
    let with_port = if has_port || rest.is_empty() {
        rest.to_string()
    } else {
        format!("{rest}:443")
    };
    // the rules of the host and the port are the ones of a plain address
    authority_of(&with_port).map_err(|_| bad("host or host:port, with no path and no user"))
}

/// A transport over TLS to one address.
pub struct TlsTransport<C: TlsConnector> {
    authority: String,
    pinned: Fingerprint,
    limits: TcpLimits,
    connector: C,
}

impl<C: TlsConnector> TlsTransport<C> {
    /// A transport to an `https://` address that must show the certificate of `pinned`.
    pub fn new(
        address: &str,
        pinned: Fingerprint,
        limits: TcpLimits,
        connector: C,
    ) -> Result<TlsTransport<C>, LinkError> {
        limits.validate()?;
        Ok(TlsTransport {
            authority: https_authority_of(address)?,
            pinned,
            limits,
            connector,
        })
    }

    pub fn authority(&self) -> &str {
        &self.authority
    }
}

/// The channel as a stream: a read that found nothing yet is tried again until the time of one read is over.
struct Stream {
    channel: PinnedChannel,
    io: Duration,
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let started = Instant::now();
        loop {
            match self.channel.read_some(buf) {
                Ok(n) => return Ok(n),
                Err(LinkError::Timeout) if started.elapsed() < self.io => {}
                Err(LinkError::Timeout) => return Err(Error::from(ErrorKind::TimedOut)),
                // the request has left, so this is never told as "no connection"
                Err(_) => return Err(Error::from(ErrorKind::ConnectionAborted)),
            }
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.channel
            .write_all(buf)
            .map(|()| buf.len())
            .map_err(|_| Error::from(ErrorKind::ConnectionAborted))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<C: TlsConnector> HttpTransport for TlsTransport<C> {
    fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, LinkError> {
        // a request that cannot be written safely never makes a connection
        let bytes = encode_request(req, &self.authority)?;
        let (host, port) = self
            .authority
            .rsplit_once(':')
            .and_then(|(h, p)| p.parse::<u16>().ok().map(|p| (h, p)))
            .ok_or_else(|| LinkError::Invalid("the address has no port".to_string()))?;
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let channel = connect_pinned(&mut self.connector, host, port, &self.pinned)?;
        let mut stream = Stream {
            channel,
            io: Duration::from_millis(self.limits.io_timeout_ms),
        };
        let total = Duration::from_millis(self.limits.total_timeout_ms);
        let sending = total + Duration::from_secs(bytes.len() as u64 / (16 << 10));
        write_within(&mut stream, &bytes, sending)?;
        read_answer(&mut stream, &self.limits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_https_address_has_port_443_unless_one_is_written() {
        for (address, authority) in [
            ("https://printer.local", "printer.local:443"),
            ("HTTPS://printer.local/", "printer.local:443"),
            ("https://192.168.0.9:7130", "192.168.0.9:7130"),
            ("https://[::1]", "[::1]:443"),
            ("https://[::1]:8443", "[::1]:8443"),
        ] {
            assert_eq!(https_authority_of(address).unwrap(), authority, "{address}");
        }
        for bad in [
            "",
            "https://",
            "http://printer.local",
            "printer.local:443",
            "https://user@host",
            "https://host/path",
            "https://ho st",
            "https://host:0",
        ] {
            assert!(https_authority_of(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn without_tls_nothing_is_sent() {
        let pinned = Fingerprint::parse(&"a".repeat(64)).unwrap();
        let mut t = TlsTransport::new(
            "https://printer.local",
            pinned,
            TcpLimits::default(),
            crate::tls::NoTls,
        )
        .unwrap();
        let r = HttpRequest::new(crate::transport::Method::Get, "/server/info");
        assert!(t.send(&r).is_err());
    }
}
