// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/ws.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A small WebSocket client (RFC 6455) over any stream that reads and writes, for the live state that Moonraker and OctoPrint push. It does the opening handshake, sends
//! masked text frames, reads text messages (joining fragments), answers pings and closes. Messages past a limit are refused. It has no TLS of its own and it has only been
//! run against streams in memory, never against a server.

use crate::error::LinkError;
use p3dp_core::json::{self, Value};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};

/// The largest message that is read when the caller does not say another one.
pub const DEFAULT_MAX_MESSAGE: usize = 4 * 1024 * 1024;
/// The largest answer to the handshake.
const MAX_HEAD: usize = 16 * 1024;
/// The most frames of one message, and of control frames between two messages.
const MAX_FRAMES: usize = 4096;

fn broken(what: &str) -> LinkError {
    LinkError::BadReply(format!("websocket: {what}"))
}

/// Four bytes that differ from call to call, from the seeds the standard library takes from the system.
fn nonce() -> [u8; 4] {
    let n = RandomState::new().build_hasher().finish().to_le_bytes();
    [n[0], n[1], n[2], n[3]]
}

/// SHA-1 (FIPS 180-4), only for the answer of the handshake: it is no protection of anything.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= c.len() {
                s.push(char::from(A[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// What the server has to answer to a key.
pub fn accept_of(key: &str) -> String {
    base64(&sha1(
        format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
    ))
}

/// What the live drivers need of a WebSocket: send a text, read the next text and say goodbye. The small client below (`ws://`) and the secure one of `p3dp-tls` (`wss://`, with a
/// pinned certificate) both are one, so the drivers do not know which of them they follow.
pub trait TextSocket {
    /// Sends one text message.
    fn send_text(&mut self, text: &str) -> Result<(), LinkError>;
    /// The next text message, or `None` when the server closes.
    fn read_text(&mut self) -> Result<Option<String>, LinkError>;
    /// Says goodbye; nothing is sent or read after it.
    fn close(&mut self) -> Result<(), LinkError>;
}

impl<S: Read + Write> TextSocket for WebSocket<S> {
    fn send_text(&mut self, text: &str) -> Result<(), LinkError> {
        WebSocket::send_text(self, text)
    }

    fn read_text(&mut self) -> Result<Option<String>, LinkError> {
        WebSocket::read_text(self)
    }

    fn close(&mut self) -> Result<(), LinkError> {
        WebSocket::close(self)
    }
}

/// An open WebSocket.
#[derive(Debug)]
pub struct WebSocket<S> {
    stream: S,
    max_message: usize,
    closed: bool,
}

impl<S: Read + Write> WebSocket<S> {
    /// Asks the server at `host` to make the stream a WebSocket at `path`. `headers` are more lines of the request (the API key of the server).
    pub fn connect(
        stream: S,
        host: &str,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Result<WebSocket<S>, LinkError> {
        let raw: Vec<u8> = (0..4).flat_map(|_| nonce()).collect();
        WebSocket::connect_with_key(stream, host, path, headers, &base64(&raw))
    }

    fn connect_with_key(
        mut stream: S,
        host: &str,
        path: &str,
        headers: &[(&str, &str)],
        key: &str,
    ) -> Result<WebSocket<S>, LinkError> {
        let parts = [host, path]
            .into_iter()
            .chain(headers.iter().flat_map(|(n, v)| [*n, *v]));
        for p in parts {
            if p.chars().any(char::is_control) {
                return Err(broken("a control character in the request"));
            }
        }
        if !path.starts_with('/') || path.contains(' ') {
            return Err(broken("the path does not start with / or has a space"));
        }
        let mut req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n"
        );
        for (name, value) in headers {
            req.push_str(&format!("{name}: {value}\r\n"));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes()).map_err(io)?;
        stream.flush().map_err(io)?;
        // byte by byte, so nothing of the first frame is read as part of the head
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            if head.len() >= MAX_HEAD {
                return Err(broken("the answer to the handshake is too long"));
            }
            let mut b = [0u8; 1];
            stream.read_exact(&mut b).map_err(io)?;
            head.push(b[0]);
        }
        let head = String::from_utf8_lossy(&head);
        let mut lines = head.lines();
        let status = lines.next().unwrap_or_default();
        if status.split(' ').nth(1) != Some("101") {
            return Err(broken(&format!("the server answered {status}")));
        }
        let want = accept_of(key);
        let accepted = lines.filter_map(|l| l.split_once(':')).any(|(n, v)| {
            n.trim().eq_ignore_ascii_case("sec-websocket-accept") && v.trim() == want
        });
        if !accepted {
            return Err(broken("the answer does not accept the key"));
        }
        Ok(WebSocket {
            stream,
            max_message: DEFAULT_MAX_MESSAGE,
            closed: false,
        })
    }

    /// The largest message that is read from now on.
    pub fn set_max_message(&mut self, bytes: usize) {
        self.max_message = bytes;
    }

    fn send(&mut self, opcode: u8, payload: &[u8]) -> Result<(), LinkError> {
        if self.closed {
            return Err(broken("the socket is closed"));
        }
        let mut f = vec![0x80 | opcode];
        match payload.len() {
            n if n < 126 => f.push(0x80 | n as u8),
            n if n <= usize::from(u16::MAX) => {
                f.push(0x80 | 126);
                f.extend_from_slice(&(n as u16).to_be_bytes());
            }
            n => {
                f.push(0x80 | 127);
                f.extend_from_slice(&(n as u64).to_be_bytes());
            }
        }
        let mask = nonce();
        f.extend_from_slice(&mask);
        f.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.stream.write_all(&f).map_err(io)?;
        self.stream.flush().map_err(io)
    }

    pub fn send_text(&mut self, text: &str) -> Result<(), LinkError> {
        self.send(0x1, text.as_bytes())
    }

    /// Says goodbye; nothing is sent or read after it.
    pub fn close(&mut self) -> Result<(), LinkError> {
        self.send(0x8, &1000u16.to_be_bytes())?;
        self.closed = true;
        Ok(())
    }

    /// One frame of the server: whether it is the last of its message, its opcode and its bytes.
    fn frame(&mut self, room: usize) -> Result<(bool, u8, Vec<u8>), LinkError> {
        let mut head = [0u8; 2];
        self.stream.read_exact(&mut head).map_err(io)?;
        if head[0] & 0x70 != 0 {
            return Err(broken("reserved bits that were not agreed"));
        }
        if head[1] & 0x80 != 0 {
            return Err(broken("a masked frame from the server"));
        }
        let (fin, opcode) = (head[0] & 0x80 != 0, head[0] & 0x0f);
        let len = match head[1] & 0x7f {
            126 => {
                let mut b = [0u8; 2];
                self.stream.read_exact(&mut b).map_err(io)?;
                u64::from(u16::from_be_bytes(b))
            }
            127 => {
                let mut b = [0u8; 8];
                self.stream.read_exact(&mut b).map_err(io)?;
                u64::from_be_bytes(b)
            }
            n => u64::from(n),
        };
        if opcode >= 0x8 {
            if !fin || len > 125 {
                return Err(broken("a control frame that is split or too long"));
            }
        } else if len > room as u64 {
            return Err(broken("a message past the limit"));
        }
        let mut payload = vec![0u8; len as usize];
        self.stream.read_exact(&mut payload).map_err(io)?;
        Ok((fin, opcode, payload))
    }

    /// The next text message, or `None` when the server closes. Pings are answered on the way; binary messages are passed over.
    pub fn read_text(&mut self) -> Result<Option<String>, LinkError> {
        if self.closed {
            return Ok(None);
        }
        let mut message = Vec::new();
        let mut kind: Option<u8> = None;
        for _ in 0..MAX_FRAMES {
            let (fin, opcode, payload) = self.frame(self.max_message - message.len())?;
            match opcode {
                0x8 => {
                    // the answer to a close is a close; the server may be gone already
                    let _ = self.send(0x8, &payload);
                    self.closed = true;
                    return Ok(None);
                }
                0x9 => {
                    self.send(0xa, &payload)?;
                    continue;
                }
                0xa => continue,
                0x1 | 0x2 if kind.is_none() => kind = Some(opcode),
                0x0 if kind.is_some() => {}
                _ => return Err(broken("a frame out of order")),
            }
            message.extend_from_slice(&payload);
            if fin {
                if kind == Some(0x2) {
                    message.clear();
                    kind = None;
                    continue;
                }
                return String::from_utf8(message)
                    .map(Some)
                    .map_err(|_| broken("a text that is not UTF-8"));
            }
        }
        Err(broken("too many frames without a message"))
    }
}

fn io(e: std::io::Error) -> LinkError {
    use std::io::ErrorKind;
    match e.kind() {
        // a time limit that ran out is not an answer that is wrong
        ErrorKind::TimedOut | ErrorKind::WouldBlock => LinkError::Timeout,
        _ => LinkError::BadReply(format!("websocket: {e}")),
    }
}

/// The request that asks Moonraker to push the changes of the printer objects.
pub fn moonraker_subscribe(id: u32) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"method\":\"printer.objects.subscribe\",\"params\":{{\"objects\":{{\"print_stats\":null,\"extruder\":null,\"heater_bed\":null,\"virtual_sdcard\":null,\"toolhead\":null}}}},\"id\":{id}}}"
    )
}

/// The changed objects of a `notify_status_update` of Moonraker; `None` for any other message and for one that is not JSON.
pub fn moonraker_status(message: &str) -> Option<Value> {
    let v = json::parse(message).ok()?;
    if v.get("method")?.as_str()? != "notify_status_update" {
        return None;
    }
    v.get("params")?.as_array()?.first().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_limit_that_ran_out_is_told_as_one() {
        for kind in [std::io::ErrorKind::TimedOut, std::io::ErrorKind::WouldBlock] {
            assert_eq!(io(kind.into()), LinkError::Timeout);
        }
        assert!(matches!(
            io(std::io::ErrorKind::InvalidData.into()),
            LinkError::BadReply(_)
        ));
    }

    /// A server in memory: what it will say, and what it was told.
    struct Fake {
        says: std::io::Cursor<Vec<u8>>,
        heard: Vec<u8>,
    }

    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.says.read(buf)
        }
    }

    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.heard.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    const KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";

    fn open(frames: &[u8]) -> WebSocket<Fake> {
        let mut says = format!(
            "HTTP/1.1 101 Switching Protocols\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            accept_of(KEY)
        )
        .into_bytes();
        says.extend_from_slice(frames);
        let fake = Fake {
            says: std::io::Cursor::new(says),
            heard: Vec::new(),
        };
        WebSocket::connect_with_key(fake, "192.0.2.5", "/websocket", &[("X-Api-Key", "k")], KEY)
            .unwrap()
    }

    #[test]
    fn the_key_of_the_standard_gets_its_answer() {
        // the worked example of RFC 6455
        assert_eq!(accept_of(KEY), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn a_split_message_is_joined_and_a_ping_between_is_answered() {
        let mut s = open(&[
            0x01, 2, b'h', b'e', 0x89, 1, b'p', 0x80, 3, b'l', b'l', b'o', 0x88, 0,
        ]);
        assert_eq!(s.read_text().unwrap().as_deref(), Some("hello"));
        assert_eq!(s.read_text().unwrap(), None);
        let heard = &s.stream.heard;
        assert!(heard.starts_with(b"GET /websocket HTTP/1.1\r\n"));
        // the pong: final, opcode 10, masked, one byte
        let pong = heard.windows(2).any(|w| w == [0x8a, 0x81]);
        assert!(pong);
    }

    #[test]
    fn what_is_sent_is_masked_and_reads_back() {
        let mut s = open(&[]);
        let before = s.stream.heard.len();
        s.send_text("abc").unwrap();
        let f = &s.stream.heard[before..];
        assert_eq!((f[0], f[1], f.len()), (0x81, 0x83, 9));
        let plain: Vec<u8> = f[6..]
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ f[2 + i % 4])
            .collect();
        assert_eq!(plain, b"abc");
        s.close().unwrap();
        assert!(s.send_text("late").is_err());
    }

    #[test]
    fn what_breaks_the_rules_is_refused() {
        for bad in [
            &[0x81, 0x81, 0, 0, 0, 0, b'a'][..],
            &[0xc1, 0],
            &[0x80, 0],
            &[0x09, 0],
            &[0x81, 1],
        ] {
            assert!(open(bad).read_text().is_err(), "{bad:?}");
        }
        let mut s = open(&[0x81, 5, b'a', b'b', b'c', b'd', b'e']);
        s.set_max_message(4);
        assert!(s.read_text().is_err());
        let fake = Fake {
            says: std::io::Cursor::new(b"HTTP/1.1 403 Forbidden\r\n\r\n".to_vec()),
            heard: Vec::new(),
        };
        assert!(WebSocket::connect(fake, "192.0.2.5", "/websocket", &[]).is_err());
    }

    #[test]
    fn the_status_updates_of_moonraker_are_told_apart() {
        assert!(json::parse(&moonraker_subscribe(7)).is_ok());
        let m = r#"{"jsonrpc":"2.0","method":"notify_status_update","params":[{"extruder":{"temperature":200.5}},12.0]}"#;
        let v = moonraker_status(m).unwrap();
        assert!(v.get("extruder").is_some());
        assert_eq!(
            moonraker_status(r#"{"method":"notify_gcode_response"}"#),
            None
        );
        assert_eq!(moonraker_status("not json"), None);
    }
}
