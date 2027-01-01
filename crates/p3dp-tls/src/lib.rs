// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-tls/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The real TLS connector of the direct link to a printer in LAN mode, behind the `TlsConnector` trait of `p3dp-link`.
//!
//! A printer shows a certificate that it signed itself, so there is no authority to ask and no name to check. The handshake of this connector checks that the other side holds the
//! key of the certificate it shows, and nothing more: **who** it is, is decided by `p3dp_link::tls::connect_pinned`, which compares the fingerprint of that certificate with the
//! pinned one before one byte of the program is written. A connector is never used without it (`connect_first_use` is the one other way, and only when the settings say so).
//!
//! It has been tried only against a simulated printer on a socket of the same computer, never against a real printer.
#![forbid(unsafe_code)]

pub mod wss;

use p3dp_link::tls::{TlsChannel, TlsConnector};
use p3dp_link::LinkError;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The longest that closing waits for the other side to finish.
const DRAIN: Duration = Duration::from_millis(500);

/// Takes the certificate that is shown and checks only that the handshake was signed with its key. The identity is judged afterwards, by the pinned fingerprint.
#[derive(Debug)]
struct JudgedAfterwards {
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for JudgedAfterwards {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// A connector over rustls and a blocking socket with time limits.
#[derive(Debug, Clone, Copy)]
pub struct RustlsConnector {
    /// The most to wait for the connection and for each step of the handshake and of a write.
    pub connect_timeout: Duration,
    /// The most one read waits; when nothing came the answer is `LinkError::Timeout` and the channel stays good.
    pub read_timeout: Duration,
}

impl Default for RustlsConnector {
    fn default() -> RustlsConnector {
        RustlsConnector {
            connect_timeout: Duration::from_secs(10),
            read_timeout: Duration::from_millis(250),
        }
    }
}

struct RustlsChannel {
    stream: StreamOwned<ClientConnection, TcpStream>,
    certificate: Vec<u8>,
    closed: bool,
}

impl TlsChannel for RustlsChannel {
    fn peer_certificate_der(&self) -> &[u8] {
        &self.certificate
    }

    fn write_all(&mut self, data: &[u8]) -> Result<(), LinkError> {
        if self.closed {
            return Err(LinkError::NoConnection);
        }
        self.stream
            .write_all(data)
            .and_then(|()| self.stream.flush())
            .map_err(|_| LinkError::NoConnection)
    }

    fn read_some(&mut self, buf: &mut [u8]) -> Result<usize, LinkError> {
        if self.closed {
            return Ok(0);
        }
        match self.stream.read(buf) {
            Ok(n) => Ok(n),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                Err(LinkError::Timeout)
            }
            Err(_) => Err(LinkError::NoConnection),
        }
    }

    fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            self.stream.conn.send_close_notify();
            let _ = self.stream.flush();
            // the end is said and what the other side still had to say is read: closing a socket with bytes waiting resets it, and a reset can throw away the last order
            // before the other side has read it
            let _ = self.stream.sock.shutdown(Shutdown::Write);
            let _ = self
                .stream
                .sock
                .set_read_timeout(Some(Duration::from_millis(100)));
            let start = Instant::now();
            let mut rest = [0u8; 4096];
            while start.elapsed() < DRAIN {
                match self.stream.sock.read(&mut rest) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        }
    }
}

impl Drop for RustlsChannel {
    fn drop(&mut self) {
        self.close();
    }
}

impl TlsConnector for RustlsConnector {
    fn connect(&mut self, host: &str, port: u16) -> Result<Box<dyn TlsChannel>, LinkError> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = Arc::new(JudgedAfterwards {
            algorithms: provider.signature_verification_algorithms,
        });
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| LinkError::Invalid(format!("TLS cannot be set up: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_no_client_auth();
        let name = match host.parse::<IpAddr>() {
            Ok(ip) => ServerName::IpAddress(ip.into()),
            Err(_) => ServerName::try_from(host.to_string())
                .map_err(|_| LinkError::Invalid("the host is not a name or an address".into()))?,
        };
        let mut connection = ClientConnection::new(Arc::new(config), name)
            .map_err(|e| LinkError::Invalid(format!("TLS cannot be set up: {e}")))?;
        // every address of the name is tried, and the connection with its greeting has one time limit for all of it
        let started = std::time::Instant::now();
        let left = || {
            self.connect_timeout
                .checked_sub(started.elapsed())
                .filter(|d| !d.is_zero())
        };
        let addresses = (host, port)
            .to_socket_addrs()
            .map_err(|_| LinkError::NoConnection)?;
        let mut found = None;
        for address in addresses {
            let Some(time) = left() else { break };
            if let Ok(socket) = TcpStream::connect_timeout(&address, time) {
                found = Some(socket);
                break;
            }
        }
        let mut socket = found.ok_or(LinkError::NoConnection)?;
        let _ = socket.set_read_timeout(Some(self.connect_timeout));
        let _ = socket.set_write_timeout(Some(self.connect_timeout));
        let _ = socket.set_nodelay(true);
        while connection.is_handshaking() {
            let time = left().ok_or(LinkError::Timeout)?;
            let _ = socket.set_read_timeout(Some(time));
            let _ = socket.set_write_timeout(Some(time));
            connection
                .complete_io(&mut socket)
                .map_err(|_| LinkError::NoConnection)?;
        }
        let certificate = connection
            .peer_certificates()
            .and_then(|c| c.first())
            .map(|c| c.as_ref().to_vec())
            .ok_or(LinkError::NoConnection)?;
        let _ = socket.set_write_timeout(Some(self.connect_timeout));
        let _ = socket.set_read_timeout(Some(self.read_timeout));
        Ok(Box::new(RustlsChannel {
            stream: StreamOwned::new(connection, socket),
            certificate,
            closed: false,
        }))
    }
}
