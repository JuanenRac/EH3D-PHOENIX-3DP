// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-tls/src/wss.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The secure WebSocket (`wss://`) of Moonraker and OctoPrint: a TLS channel whose certificate was compared with the pinned fingerprint (`p3dp_link::tls::connect_pinned`, the same
//! rule as the direct link to a Bambu Lab printer), and over it the WebSocket of the `tungstenite` library. The handshake of the WebSocket starts only after the certificate was
//! accepted, so the key of the printer never travels to a computer that did not show it. There is no way to open one without a fingerprint, and none that takes the certificate
//! that is shown. The result is a `TextSocket`, the same as the small `ws://` client, so the live drivers follow either.
//!
//! It has been tried only against a server on a socket of this computer, never against a printer.

use p3dp_link::pin::Fingerprint;
use p3dp_link::tls::{connect_pinned, PinnedChannel, TlsConnector};
use p3dp_link::ws::TextSocket;
use p3dp_link::LinkError;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};
use tungstenite::client::{client_with_config, IntoClientRequest};
use tungstenite::error::Error as WsError;
use tungstenite::http::header::{HeaderName, HeaderValue};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{HandshakeError, Message};

/// The most frames read while looking for one text (pings, pongs and binary frames in between).
const MAX_SKIPPED: usize = 4096;
/// The longest a host name may be.
const MAX_HOST: usize = 253;

/// The limits of a secure WebSocket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WssLimits {
    /// The largest message that is read; a bigger one is refused.
    pub max_message: usize,
    /// The longest to wait for the server in the handshake and for the next message.
    pub idle: Duration,
}

impl Default for WssLimits {
    fn default() -> WssLimits {
        WssLimits {
            max_message: 4 * 1024 * 1024,
            idle: Duration::from_secs(30),
        }
    }
}

/// A pinned channel as a stream: the connector gives short reads that end in `Timeout`; here they are repeated until the idle time is spent.
struct PinnedStream {
    channel: PinnedChannel,
    idle: Duration,
}

impl Read for PinnedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let start = Instant::now();
        loop {
            match self.channel.read_some(buf) {
                Ok(n) => return Ok(n),
                Err(LinkError::Timeout) if start.elapsed() < self.idle => {}
                Err(LinkError::Timeout) => return Err(io::ErrorKind::TimedOut.into()),
                Err(_) => return Err(io::ErrorKind::ConnectionReset.into()),
            }
        }
    }
}

impl Write for PinnedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.channel
            .write_all(buf)
            .map(|()| buf.len())
            .map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn map_error(e: WsError) -> LinkError {
    match e {
        WsError::Io(io)
            if matches!(
                io.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            LinkError::Timeout
        }
        WsError::Io(_) | WsError::ConnectionClosed | WsError::AlreadyClosed => {
            LinkError::NoConnection
        }
        WsError::Http(response) => match response.status().as_u16() {
            401 => LinkError::Auth,
            403 => LinkError::Forbidden,
            status => LinkError::Http {
                status,
                detail: response
                    .status()
                    .canonical_reason()
                    .unwrap_or("websocket handshake refused")
                    .to_string(),
            },
        },
        other => LinkError::BadReply(format!("websocket: {other}")),
    }
}

fn host_ok(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= MAX_HOST
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// An open secure WebSocket to a pinned certificate.
pub struct WssSocket {
    ws: tungstenite::WebSocket<PinnedStream>,
    closed: bool,
}

impl std::fmt::Debug for WssSocket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WssSocket")
            .field("closed", &self.closed)
            .finish()
    }
}

/// Opens `wss://host:port/path`: the TLS channel is made and its certificate compared with `pinned` first (a certificate that is not that one ends the attempt before anything is
/// written), and only then the WebSocket handshake starts, with `headers` (the API key of the server) added to it.
pub fn connect_wss(
    connector: &mut dyn TlsConnector,
    host: &str,
    port: u16,
    path: &str,
    headers: &[(&str, &str)],
    pinned: &Fingerprint,
    limits: WssLimits,
) -> Result<WssSocket, LinkError> {
    if !host_ok(host) {
        return Err(LinkError::Invalid(
            "a name or an address: letters, digits, dots and hyphens".into(),
        ));
    }
    if !path.starts_with('/') || path.chars().any(|c| c.is_control() || c == ' ') {
        return Err(LinkError::Invalid(
            "the path does not start with / or has a space or a control character".into(),
        ));
    }
    let mut request = format!("wss://{host}:{port}{path}")
        .into_client_request()
        .map_err(|_| LinkError::Invalid("the address of the WebSocket is not valid".into()))?;
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| LinkError::Invalid("a header name that is not valid".into()))?;
        let value = HeaderValue::from_str(value)
            .map_err(|_| LinkError::Invalid("a header value that is not valid".into()))?;
        request.headers_mut().insert(name, value);
    }
    let channel = connect_pinned(connector, host, port, pinned)?;
    let stream = PinnedStream {
        channel,
        idle: limits.idle,
    };
    let config = WebSocketConfig {
        max_message_size: Some(limits.max_message),
        max_frame_size: Some(limits.max_message),
        ..WebSocketConfig::default()
    };
    match client_with_config(request, stream, Some(config)) {
        Ok((ws, _)) => Ok(WssSocket { ws, closed: false }),
        Err(HandshakeError::Failure(e)) => Err(map_error(e)),
        Err(HandshakeError::Interrupted(_)) => Err(LinkError::Timeout),
    }
}

impl TextSocket for WssSocket {
    fn send_text(&mut self, text: &str) -> Result<(), LinkError> {
        if self.closed {
            return Err(LinkError::BadReply(
                "websocket: the socket is closed".into(),
            ));
        }
        self.ws
            .send(Message::Text(text.to_string()))
            .map_err(map_error)
    }

    fn read_text(&mut self) -> Result<Option<String>, LinkError> {
        if self.closed {
            return Ok(None);
        }
        for _ in 0..MAX_SKIPPED {
            match self.ws.read() {
                Ok(Message::Text(text)) => return Ok(Some(text)),
                Ok(Message::Close(_)) => {
                    // the answer to a close is a close; the server may be gone already
                    let _ = self.ws.flush();
                    self.closed = true;
                    return Ok(None);
                }
                Ok(_) => {}
                Err(WsError::ConnectionClosed | WsError::AlreadyClosed) => {
                    self.closed = true;
                    return Ok(None);
                }
                Err(e) => return Err(map_error(e)),
            }
        }
        Err(LinkError::BadReply(
            "websocket: too many frames without a message".into(),
        ))
    }

    fn close(&mut self) -> Result<(), LinkError> {
        if !self.closed {
            self.closed = true;
            // the server may be gone already: saying goodbye is a courtesy
            let _ = self.ws.close(None);
            let _ = self.ws.flush();
        }
        Ok(())
    }
}
