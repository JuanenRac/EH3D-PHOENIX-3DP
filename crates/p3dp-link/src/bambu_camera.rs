// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/bambu_camera.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The camera of a Bambu Lab printer in LAN mode (the models of the A series and the P1 series), read only: a TLS connection to port 6000, a greeting of 80 bytes with the user and
//! the access code, and then a flow of pictures, each one a header of 16 bytes (the size of the picture, four bytes, little endian, then twelve bytes that this program does not use)
//! and a JPEG. Nothing is written to the printer after the greeting, so there is nothing here that moves or heats anything.
//!
//! The channel is opened only to the pinned certificate (`tls::connect_pinned`) before the access code is written. What a picture has to be is checked before it is handed out: a
//! size that is not zero and not over the limit, the start and the end of a JPEG; a printer that sends something else, a size that lies or a picture that never ends is an error and
//! the channel is closed, and the whole wait for the pictures is under a time limit.
//!
//! It has been tried only against a camera made on a socket of the same computer; no real printer has answered.

use crate::error::LinkError;
use crate::pin::Fingerprint;
use crate::tls::{connect_pinned, PinnedChannel, TlsConnector};
use p3dp_core::Secret;
use std::time::{Duration, Instant};

/// The port of the camera of the printers of the family.
pub const CAMERA_PORT: u16 = 6000;
/// The user of the camera (the same as the one of the MQTT).
pub const CAMERA_USER: &str = "bblp";
/// The size of the greeting.
pub const GREETING_LEN: usize = 80;
/// The size of the header of a picture.
pub const HEADER_LEN: usize = 16;
/// The largest picture that is taken (the pictures of the printers are 35 to 45 kilobytes).
pub const MAX_PICTURE: usize = 4 * 1024 * 1024;
/// The most pictures one call hands out.
pub const MAX_PICTURES: usize = 600;

/// The greeting: 0x40 and 0x3000 as two 32 bit numbers, two zeros, the user in 32 bytes and the access code in 32 bytes (both filled with zeros).
pub fn greeting(user: &str, code: &Secret) -> Result<[u8; GREETING_LEN], LinkError> {
    let plain = |s: &str| !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_graphic());
    if !plain(user) || !plain(code.expose()) {
        return Err(LinkError::Invalid(
            "the user and the access code of the camera are 1 to 32 plain characters".to_string(),
        ));
    }
    let mut out = [0u8; GREETING_LEN];
    out[0..4].copy_from_slice(&0x40u32.to_le_bytes());
    out[4..8].copy_from_slice(&0x3000u32.to_le_bytes());
    out[16..16 + user.len()].copy_from_slice(user.as_bytes());
    out[48..48 + code.expose().len()].copy_from_slice(code.expose().as_bytes());
    Ok(out)
}

/// Whether the bytes are a whole JPEG as far as its two ends say: they begin with `FF D8 FF` and finish with `FF D9`.
pub fn looks_like_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes.starts_with(&[0xFF, 0xD8, 0xFF]) && bytes.ends_with(&[0xFF, 0xD9])
}

/// Cuts the pictures out of a flow of bytes that comes in pieces.
#[derive(Debug, Default)]
pub struct PictureReader {
    buffer: Vec<u8>,
}

impl PictureReader {
    pub fn new() -> PictureReader {
        PictureReader::default()
    }

    /// Adds what has arrived.
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// How many bytes wait for the rest of a picture.
    pub fn waiting(&self) -> usize {
        self.buffer.len()
    }

    /// The next whole picture, or `Ok(None)` when it is not all there yet. A size that is zero or over the limit and a picture that is not a JPEG are errors.
    pub fn next_picture(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        if self.buffer.len() < HEADER_LEN {
            return Ok(None);
        }
        let size = u32::from_le_bytes([
            self.buffer[0],
            self.buffer[1],
            self.buffer[2],
            self.buffer[3],
        ]) as usize;
        if size == 0 || size > MAX_PICTURE {
            return Err(LinkError::BadReply(format!(
                "a picture of {size} bytes (the limit is {MAX_PICTURE})"
            )));
        }
        if self.buffer.len() < HEADER_LEN + size {
            return Ok(None);
        }
        let picture = self.buffer[HEADER_LEN..HEADER_LEN + size].to_vec();
        if !looks_like_jpeg(&picture) {
            return Err(LinkError::BadReply("the picture is not a JPEG".to_string()));
        }
        self.buffer.drain(..HEADER_LEN + size);
        Ok(Some(picture))
    }
}

/// Where the camera is and how it is known.
#[derive(Debug, Clone)]
pub struct CameraTarget {
    /// The address of the printer.
    pub host: String,
    pub port: u16,
    pub access_code: Secret,
    pub fingerprint: Fingerprint,
}

/// An open flow of pictures.
pub struct CameraStream {
    channel: PinnedChannel,
    reader: PictureReader,
}

impl std::fmt::Debug for CameraStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CameraStream { .. }")
    }
}

impl CameraStream {
    /// Opens the channel to the pinned certificate and writes the greeting.
    pub fn open(
        connector: &mut dyn TlsConnector,
        target: &CameraTarget,
    ) -> Result<CameraStream, LinkError> {
        // what is wrong with the greeting is found before anything is opened
        let hello = greeting(CAMERA_USER, &target.access_code)?;
        let mut channel =
            connect_pinned(connector, &target.host, target.port, &target.fingerprint)?;
        if let Err(e) = channel.write_all(&hello) {
            channel.close();
            return Err(e);
        }
        Ok(CameraStream {
            channel,
            reader: PictureReader::new(),
        })
    }

    /// The next picture, waiting for it at most `patience`.
    pub fn next_picture(&mut self, patience: Duration) -> Result<Vec<u8>, LinkError> {
        let deadline = Instant::now() + patience;
        loop {
            if let Some(p) = self.reader.next_picture()? {
                return Ok(p);
            }
            if Instant::now() >= deadline {
                return Err(LinkError::Timeout);
            }
            let mut chunk = [0u8; 16 * 1024];
            match self.channel.read_some(&mut chunk) {
                Ok(0) => {
                    return Err(LinkError::BadReply(
                        "the camera closed the line before a picture came: the access code may be wrong or the camera may be off".to_string(),
                    ))
                }
                Ok(n) => self.reader.push(&chunk[..n]),
                Err(LinkError::Timeout) => {}
                Err(e) => return Err(e),
            }
        }
    }

    pub fn close(&mut self) {
        self.channel.close();
    }
}

impl Drop for CameraStream {
    fn drop(&mut self) {
        self.close();
    }
}

/// Takes `count` pictures one after the other (1 to `MAX_PICTURES`), waiting at most `patience` for each. The line is closed when it is done or when something goes wrong.
pub fn grab(
    connector: &mut dyn TlsConnector,
    target: &CameraTarget,
    count: usize,
    patience: Duration,
) -> Result<Vec<Vec<u8>>, LinkError> {
    if count == 0 || count > MAX_PICTURES {
        return Err(LinkError::Invalid(format!(
            "the number of pictures is 1 to {MAX_PICTURES}"
        )));
    }
    let mut stream = CameraStream::open(connector, target)?;
    let mut pictures = Vec::with_capacity(count.min(16));
    for _ in 0..count {
        pictures.push(stream.next_picture(patience)?);
    }
    stream.close();
    Ok(pictures)
}

/// The stable code of a camera that could not be read.
pub fn error_code(e: &LinkError) -> &'static str {
    match e {
        LinkError::Timeout => "bambu-camera-timeout",
        LinkError::NoConnection => "bambu-camera-no-connection",
        LinkError::BadReply(_) => "bambu-camera-bad-picture",
        LinkError::Invalid(s) if s.contains("not the one pinned") => {
            "bambu-camera-wrong-certificate"
        }
        LinkError::Invalid(_) => "bambu-camera-invalid",
        _ => "bambu-camera-failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tls::TlsChannel;
    use p3dp_core::rng::Rng;
    use std::cell::RefCell;
    use std::rc::Rc;

    const CERT: &[u8] = b"the certificate of a camera";
    const CODE: &str = "Ab7Zk39Q";

    fn jpeg(n: usize) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
        v.resize(n - 2, 0x11);
        v.extend_from_slice(&[0xFF, 0xD9]);
        v
    }

    fn framed(picture: &[u8]) -> Vec<u8> {
        let mut v = (picture.len() as u32).to_le_bytes().to_vec();
        v.extend_from_slice(&[0u8; 12]);
        v.extend_from_slice(picture);
        v
    }

    /// A camera made in memory: it says what it is told to say after the greeting is right.
    struct Core {
        cert: Vec<u8>,
        to_send: Vec<u8>,
        hangs_up_when_wrong: bool,
        got: Vec<u8>,
        open: i32,
        /// How many bytes one read gives at most (0: all).
        trickle: usize,
        /// Sends nothing, ever, and never closes.
        silent: bool,
    }

    #[derive(Clone)]
    struct Camera(Rc<RefCell<Core>>);

    impl Camera {
        fn new(to_send: Vec<u8>) -> Camera {
            Camera(Rc::new(RefCell::new(Core {
                cert: CERT.to_vec(),
                to_send,
                hangs_up_when_wrong: true,
                got: Vec::new(),
                open: 0,
                trickle: 0,
                silent: false,
            })))
        }
    }

    struct Line {
        camera: Camera,
        cert: Vec<u8>,
        closed: bool,
        right: bool,
    }

    impl TlsChannel for Line {
        fn peer_certificate_der(&self) -> &[u8] {
            &self.cert
        }
        fn write_all(&mut self, data: &[u8]) -> Result<(), LinkError> {
            let mut c = self.camera.0.borrow_mut();
            c.got.extend_from_slice(data);
            if c.got.len() >= GREETING_LEN {
                let want = greeting(CAMERA_USER, &Secret::new(CODE)).unwrap();
                self.right = c.got[..GREETING_LEN] == want;
            }
            Ok(())
        }
        fn read_some(&mut self, buf: &mut [u8]) -> Result<usize, LinkError> {
            let mut c = self.camera.0.borrow_mut();
            if c.silent || c.got.len() < GREETING_LEN {
                return Err(LinkError::Timeout);
            }
            if !self.right && c.hangs_up_when_wrong {
                return Ok(0);
            }
            if c.to_send.is_empty() {
                return Ok(0);
            }
            let mut n = buf.len().min(c.to_send.len());
            if c.trickle > 0 {
                n = n.min(c.trickle);
            }
            buf[..n].copy_from_slice(&c.to_send[..n]);
            c.to_send.drain(..n);
            Ok(n)
        }
        fn close(&mut self) {
            if !self.closed {
                self.closed = true;
                self.camera.0.borrow_mut().open -= 1;
            }
        }
    }

    impl TlsConnector for Camera {
        fn connect(&mut self, host: &str, port: u16) -> Result<Box<dyn TlsChannel>, LinkError> {
            assert_eq!((host, port), ("192.0.2.14", CAMERA_PORT));
            let cert = self.0.borrow().cert.clone();
            self.0.borrow_mut().open += 1;
            Ok(Box::new(Line {
                camera: self.clone(),
                cert,
                closed: false,
                right: false,
            }))
        }
    }

    fn target(code: &str) -> CameraTarget {
        CameraTarget {
            host: "192.0.2.14".to_string(),
            port: CAMERA_PORT,
            access_code: Secret::new(code),
            fingerprint: Fingerprint::of_der(CERT),
        }
    }

    #[test]
    fn the_greeting_is_eighty_bytes_with_the_user_and_the_code_in_their_places() {
        let g = greeting("bblp", &Secret::new(CODE)).unwrap();
        assert_eq!(g.len(), 80);
        assert_eq!(&g[0..4], &[0x40, 0, 0, 0]);
        assert_eq!(&g[4..8], &[0, 0x30, 0, 0]);
        assert_eq!(&g[8..16], &[0u8; 8]);
        assert_eq!(&g[16..20], b"bblp");
        assert!(g[20..48].iter().all(|b| *b == 0));
        assert_eq!(&g[48..56], CODE.as_bytes());
        assert!(g[56..].iter().all(|b| *b == 0));
        let long = "x".repeat(33);
        for bad in ["", "a b", "a\0b", "caf\u{e9}", long.as_str()] {
            assert!(greeting("bblp", &Secret::new(bad)).is_err(), "{bad:?}");
        }
        assert!(greeting("", &Secret::new(CODE)).is_err());
    }

    #[test]
    fn pictures_that_come_in_pieces_are_cut_out_whole() {
        let a = jpeg(300);
        let b = jpeg(77);
        let mut flow = framed(&a);
        flow.extend(framed(&b));
        // every way of cutting the flow in two gives the same two pictures
        for cut in 0..flow.len() {
            let mut r = PictureReader::new();
            r.push(&flow[..cut]);
            let mut got = Vec::new();
            while let Some(p) = r.next_picture().unwrap() {
                got.push(p);
            }
            r.push(&flow[cut..]);
            while let Some(p) = r.next_picture().unwrap() {
                got.push(p);
            }
            assert_eq!(got, vec![a.clone(), b.clone()], "cut at {cut}");
            assert_eq!(r.waiting(), 0);
        }
    }

    #[test]
    fn a_size_that_lies_and_a_picture_that_is_not_a_jpeg_are_errors() {
        let mut zero = vec![0u8; 16];
        zero.extend_from_slice(&jpeg(10));
        let mut huge = ((MAX_PICTURE + 1) as u32).to_le_bytes().to_vec();
        huge.extend_from_slice(&[0u8; 12]);
        let not_jpeg = framed(b"GIF89a-and-more-bytes");
        let mut half = framed(&jpeg(40));
        // the start of the picture is damaged
        half[16] = 0;
        for (what, bytes) in [
            ("zero", zero),
            ("huge", huge),
            ("not a jpeg", not_jpeg),
            ("damaged start", half),
        ] {
            let mut r = PictureReader::new();
            r.push(&bytes);
            assert!(
                matches!(r.next_picture(), Err(LinkError::BadReply(_))),
                "{what}"
            );
        }
        // a large size with no data yet is a wait, not memory: nothing is reserved for it
        let mut r = PictureReader::new();
        let mut big = (MAX_PICTURE as u32).to_le_bytes().to_vec();
        big.extend_from_slice(&[0u8; 12]);
        r.push(&big);
        assert_eq!(r.next_picture().unwrap(), None);
    }

    #[test]
    fn noise_never_panics_the_reader_of_pictures() {
        let mut rng = Rng::new(0xCA_3E_4A);
        for _ in 0..3000 {
            let mut r = PictureReader::new();
            let n = rng.below(120) as usize;
            r.push(&rng.bytes(n));
            let _ = r.next_picture();
            // a good picture after the noise is not lost to a panic either
            r.push(&framed(&jpeg(20)));
            let _ = r.next_picture();
        }
    }

    #[test]
    fn pictures_are_taken_after_the_greeting_and_the_line_is_closed() {
        let a = jpeg(500);
        let b = jpeg(60);
        let mut flow = framed(&a);
        flow.extend(framed(&b));
        let camera = Camera::new(flow);
        camera.0.borrow_mut().trickle = 7;
        let got = grab(
            &mut camera.clone(),
            &target(CODE),
            2,
            Duration::from_millis(500),
        )
        .unwrap();
        assert_eq!(got, vec![a, b]);
        let c = camera.0.borrow();
        assert_eq!(
            c.got.len(),
            GREETING_LEN,
            "nothing but the greeting is written"
        );
        assert_eq!(c.open, 0);
    }

    #[test]
    fn a_wrong_code_ends_the_line_with_a_clear_error_and_the_code_is_not_in_it() {
        let camera = Camera::new(framed(&jpeg(40)));
        let e = grab(
            &mut camera.clone(),
            &target("Zz0Yy9Xx"),
            1,
            Duration::from_millis(200),
        )
        .unwrap_err();
        assert_eq!(error_code(&e), "bambu-camera-bad-picture", "{e}");
        assert!(e.to_string().contains("access code"), "{e}");
        assert!(!format!("{e} {e:?}").contains("Zz0Yy9Xx"));
        assert_eq!(camera.0.borrow().open, 0);
    }

    #[test]
    fn another_certificate_gets_no_greeting_and_a_silent_camera_is_a_timeout() {
        let camera = Camera::new(framed(&jpeg(40)));
        let mut t = target(CODE);
        t.fingerprint = Fingerprint::of_der(b"not this one");
        let e = grab(&mut camera.clone(), &t, 1, Duration::from_millis(50)).unwrap_err();
        assert_eq!(error_code(&e), "bambu-camera-wrong-certificate", "{e}");
        assert!(camera.0.borrow().got.is_empty());
        assert_eq!(camera.0.borrow().open, 0);
        let silent = Camera::new(Vec::new());
        silent.0.borrow_mut().silent = true;
        let started = Instant::now();
        let e = grab(
            &mut silent.clone(),
            &target(CODE),
            1,
            Duration::from_millis(40),
        )
        .unwrap_err();
        assert_eq!(e, LinkError::Timeout);
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(silent.0.borrow().open, 0);
    }

    #[test]
    fn the_number_of_pictures_is_limited_and_a_bad_code_shape_opens_nothing() {
        let camera = Camera::new(Vec::new());
        for count in [0, MAX_PICTURES + 1] {
            assert!(grab(
                &mut camera.clone(),
                &target(CODE),
                count,
                Duration::from_millis(10)
            )
            .is_err());
        }
        assert!(grab(
            &mut camera.clone(),
            &target("a b"),
            1,
            Duration::from_millis(10)
        )
        .is_err());
        assert_eq!(camera.0.borrow().open, 0);
        assert!(camera.0.borrow().got.is_empty());
    }

    #[test]
    fn a_flow_that_stops_in_the_middle_of_a_picture_is_an_error() {
        let mut flow = framed(&jpeg(400));
        flow.truncate(200);
        let camera = Camera::new(flow);
        let e = grab(
            &mut camera.clone(),
            &target(CODE),
            1,
            Duration::from_millis(100),
        )
        .unwrap_err();
        assert_eq!(error_code(&e), "bambu-camera-bad-picture", "{e}");
        assert_eq!(camera.0.borrow().open, 0);
    }
}
