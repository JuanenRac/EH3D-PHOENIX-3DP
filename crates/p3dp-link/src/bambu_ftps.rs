// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/bambu_ftps.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The upload of a file to the storage of a Bambu Lab printer in LAN mode: FTP over TLS (implicit, port 990), the transport that `ftps` leaves out. The commands and the replies are
//! those of `ftps`; here they are carried over the TLS channels of `tls`, and both channels (the control connection and the data connection) are opened only to the certificate that
//! was pinned, so no byte of the file (and not the access code either) is written to anything else.
//!
//! What is held, whatever the other side does:
//!
//! * the name is checked like the name of any other file of the program, and it has to be a `.3mf` or a `.gcode`;
//! * the size is checked against the limit before anything is opened, and the whole upload (every wait included) against a time limit that is checked between the pieces of the file;
//! * a reply that is not three digits and text, that is longer than the limit or that never ends is an error; the address in the answer to PASV must be the one of the control connection;
//! * the access code is never in an error: what the other side says is cleaned of it before it is kept, in case a printer repeats it;
//! * a file that was cut by an error stays cut on the printer (the program has no command that deletes), and a file with the same name is written over.
//!
//! Reading is the other half and is read-only: `list` asks for the names and sizes of the `.3mf` and `.gcode` files in the folder the login lands in, and `download` brings one of them
//! into memory. Both go through the same pinned connections, the same time limit and the same scrubbing of the access code, under a limit of bytes that cuts the transfer (what was
//! read is dropped, never half-kept). The client has no verb that deletes, renames or makes a folder, and neither read writes anything to the printer.
//!
//! It has been tried only against printers made in memory and against a simulator on a socket of the same computer; nothing here has talked to a real printer.

use crate::bambu_orders::valid_upload_name;
use crate::error::LinkError;
use crate::ftps::{
    list_line, parse_list, parse_pasv, parse_reply, read_login_steps, retr_line, upload_steps,
    Listed, Reply, MAX_REPLY,
};
use crate::pin::Fingerprint;
use crate::tls::{connect_pinned, PinnedChannel, TlsConnector};
use p3dp_core::Secret;
use std::time::{Duration, Instant};

/// The port of the FTP over TLS of the printers of the family.
pub const FTPS_PORT: u16 = 990;
/// The user of the FTP of the printers in LAN mode.
pub const FTPS_USER: &str = "bblp";
/// The most bytes written in one go: the time limit is looked at between two of them.
const PIECE: usize = 16 * 1024;

/// Where a file is uploaded and how the other side is known.
#[derive(Debug, Clone)]
pub struct UploadTarget {
    /// The address of the printer. It has to be an IP address: the address in the answer to PASV is compared with it as text.
    pub host: String,
    pub port: u16,
    /// The access code of the printer.
    pub password: Secret,
    /// The fingerprint of the certificate of the printer: both connections are refused without it.
    pub fingerprint: Fingerprint,
}

/// The limits of an upload, from the settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UploadLimits {
    /// The most bytes of a file.
    pub max_bytes: u64,
    /// The most time of the whole upload.
    pub timeout: Duration,
}

impl Default for UploadLimits {
    fn default() -> UploadLimits {
        UploadLimits {
            max_bytes: crate::bambu_orders::DEFAULT_MAX_UPLOAD_BYTES,
            timeout: Duration::from_secs(300),
        }
    }
}

/// What an upload that went well says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadReport {
    pub name: String,
    pub bytes: u64,
    pub elapsed: Duration,
}

/// The stable code of a failed upload, for the logs and the screens.
pub fn error_code(e: &LinkError) -> &'static str {
    match e {
        LinkError::Auth => "bambu-upload-bad-code",
        LinkError::Timeout => "bambu-upload-timeout",
        LinkError::NoConnection => "bambu-upload-no-connection",
        LinkError::Http { .. } => "bambu-upload-refused",
        LinkError::BadReply(_) => "bambu-upload-bad-reply",
        LinkError::Invalid(s) if s.contains("not the one pinned") => {
            "bambu-upload-wrong-certificate"
        }
        LinkError::Invalid(_) => "bambu-upload-invalid",
        _ => "bambu-upload-failed",
    }
}

/// What the other side said, without the access code in case it was repeated.
fn scrub(text: &str, secret: &Secret) -> String {
    let s = secret.expose();
    if s.is_empty() {
        text.to_string()
    } else {
        text.replace(s, "***")
    }
}

/// The control connection: the channel, what was read and not used yet, and the time at which everything stops.
struct Control<'a> {
    channel: PinnedChannel,
    buffer: Vec<u8>,
    deadline: Instant,
    secret: &'a Secret,
}

impl Control<'_> {
    fn send(&mut self, line: &str) -> Result<(), LinkError> {
        if Instant::now() >= self.deadline {
            return Err(LinkError::Timeout);
        }
        self.channel.write_all(line.as_bytes())
    }

    /// The next reply, waiting for it until the deadline.
    fn reply(&mut self) -> Result<Reply, LinkError> {
        loop {
            if let Some((reply, used)) = parse_reply(&self.buffer)? {
                self.buffer.drain(..used);
                return Ok(reply);
            }
            if Instant::now() >= self.deadline {
                return Err(LinkError::Timeout);
            }
            let mut chunk = [0u8; 1024];
            match self.channel.read_some(&mut chunk) {
                Ok(0) => {
                    return Err(LinkError::BadReply(
                        "the printer closed the control connection".to_string(),
                    ))
                }
                Ok(n) => {
                    self.buffer.extend_from_slice(&chunk[..n]);
                    if self.buffer.len() > MAX_REPLY {
                        return Err(LinkError::BadReply(format!(
                            "a reply longer than {MAX_REPLY} bytes"
                        )));
                    }
                }
                Err(LinkError::Timeout) => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// A reply whose class is one of those that let the upload go on; any other is the error it means.
    fn expect(&mut self, classes: &[u16]) -> Result<Reply, LinkError> {
        let reply = self.reply()?;
        if classes.contains(&reply.class()) {
            return Ok(reply);
        }
        Err(match reply.code {
            530 | 430 => LinkError::Auth,
            code => LinkError::Http {
                status: code,
                detail: scrub(&reply.text(), self.secret),
            },
        })
    }
}

/// Uploads `data` under `name` to the storage of the printer. Nothing is opened when the name, the size or the limits are not right.
pub fn upload(
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    name: &str,
    data: &[u8],
    limits: &UploadLimits,
) -> Result<UploadReport, LinkError> {
    if !valid_upload_name(name) {
        return Err(LinkError::Invalid(format!(
            "the name {name:?} is not one that can be uploaded: a plain name that ends in .3mf or .gcode"
        )));
    }
    if data.is_empty() {
        return Err(LinkError::Invalid("the file is empty".to_string()));
    }
    let size = data.len() as u64;
    if size > limits.max_bytes {
        return Err(LinkError::Invalid(format!(
            "the file has {size} bytes and the limit is {} bytes",
            limits.max_bytes
        )));
    }
    if limits.timeout.is_zero() {
        return Err(LinkError::Invalid(
            "the time limit of the upload is zero".to_string(),
        ));
    }
    let steps = upload_steps(FTPS_USER, &target.password, name)?;
    let started = Instant::now();
    let deadline = started + limits.timeout;
    let channel = connect_pinned(connector, &target.host, target.port, &target.fingerprint)?;
    let mut control = Control {
        channel,
        buffer: Vec::new(),
        deadline,
        secret: &target.password,
    };
    let result = run(&mut control, connector, target, &steps, data);
    control.channel.close();
    result.map(|()| UploadReport {
        name: name.to_string(),
        bytes: size,
        elapsed: started.elapsed(),
    })
}

fn run(
    control: &mut Control<'_>,
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    steps: &[crate::ftps::Step],
    data: &[u8],
) -> Result<(), LinkError> {
    control.expect(&[2])?;
    let mut passive: Option<(String, u16)> = None;
    for step in steps {
        let verb = step.line.split(' ').next().unwrap_or("").trim_end();
        if verb == "QUIT" {
            // the file is already stored: a printer that closes without saying goodbye does not undo that
            let _ = control.send(&step.line);
            continue;
        }
        control.send(&step.line)?;
        if verb == "STOR" {
            let place = passive.take().ok_or_else(|| {
                LinkError::BadReply("there is no address for the data connection".to_string())
            })?;
            transfer(control, connector, target, &place, data)?;
            continue;
        }
        let reply = control.expect(step.expect)?;
        if verb == "PASV" {
            passive = Some(parse_pasv(&reply, &target.host)?);
        }
    }
    Ok(())
}

/// The transfer: the data connection is opened after STOR was sent (a server accepts it only then), to the same pinned certificate; the printer says it is ready (class 1), the file
/// goes in pieces under the time limit, closing the data connection says that it ended and the printer says that it was stored (class 2).
fn transfer(
    control: &mut Control<'_>,
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    place: &(String, u16),
    data: &[u8],
) -> Result<(), LinkError> {
    let mut channel = match connect_pinned(connector, &place.0, place.1, &target.fingerprint) {
        Ok(c) => c,
        Err(e @ (LinkError::NoConnection | LinkError::Timeout)) => {
            // a printer that does not want the file may have said why on the control connection
            return Err(match control.expect(&[1]) {
                Err(reason) => reason,
                Ok(_) => e,
            });
        }
        Err(e) => return Err(e),
    };
    control.expect(&[1])?;
    for piece in data.chunks(PIECE) {
        if Instant::now() >= control.deadline {
            channel.close();
            return Err(LinkError::Timeout);
        }
        channel.write_all(piece)?;
    }
    // closing the data connection is how the end of the file is said
    channel.close();
    control.expect(&[2])?;
    Ok(())
}

/// The most bytes of a list of files that are read.
const MAX_LIST_BYTES: usize = 256 * 1024;

/// The limits of a read of the storage of the printer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// The most bytes of the file that is brought.
    pub max_bytes: u64,
    /// The most time of the whole read.
    pub timeout: Duration,
}

impl Default for ReadLimits {
    fn default() -> ReadLimits {
        ReadLimits {
            max_bytes: crate::bambu_orders::DEFAULT_MAX_UPLOAD_BYTES,
            timeout: Duration::from_secs(300),
        }
    }
}

/// What a list of the storage says: the files that the program would accept by name, and how many lines were left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageList {
    pub files: Vec<Listed>,
    pub skipped: usize,
}

/// What a download that went well says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadReport {
    pub name: String,
    pub bytes: u64,
    pub elapsed: Duration,
}

/// Lists the `.3mf` and `.gcode` files in the folder the login lands in. Nothing is written to the printer.
pub fn list(
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    limits: &ReadLimits,
) -> Result<StorageList, LinkError> {
    if limits.timeout.is_zero() {
        return Err(LinkError::Invalid(
            "the time limit of the read is zero".to_string(),
        ));
    }
    let line = list_line()?;
    let (data, _) = read_transfer(connector, target, &line, MAX_LIST_BYTES as u64, limits)?;
    let text = String::from_utf8_lossy(&data);
    let (files, skipped) = parse_list(&text, valid_upload_name);
    Ok(StorageList { files, skipped })
}

/// Brings one file of the storage of the printer into memory. The name is checked like the name of an upload; a file over the limit is cut and refused.
pub fn download(
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    name: &str,
    limits: &ReadLimits,
) -> Result<(Vec<u8>, DownloadReport), LinkError> {
    if !valid_upload_name(name) {
        return Err(LinkError::Invalid(format!(
            "the name {name:?} is not one that can be read: a plain name that ends in .3mf or .gcode"
        )));
    }
    if limits.timeout.is_zero() || limits.max_bytes == 0 {
        return Err(LinkError::Invalid(
            "the limits of the read are zero".to_string(),
        ));
    }
    let line = retr_line(name)?;
    let (data, elapsed) = read_transfer(connector, target, &line, limits.max_bytes, limits)?;
    if data.is_empty() {
        return Err(LinkError::BadReply("the file is empty".to_string()));
    }
    let report = DownloadReport {
        name: name.to_string(),
        bytes: data.len() as u64,
        elapsed,
    };
    Ok((data, report))
}

/// The whole conversation of a read: the login, the passive address, the command that asks (LIST or RETR), the data until the printer closes the data connection, and QUIT.
fn read_transfer(
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    ask: &str,
    max: u64,
    limits: &ReadLimits,
) -> Result<(Vec<u8>, Duration), LinkError> {
    let steps = read_login_steps(FTPS_USER, &target.password)?;
    let started = Instant::now();
    let deadline = started + limits.timeout;
    let channel = connect_pinned(connector, &target.host, target.port, &target.fingerprint)?;
    let mut control = Control {
        channel,
        buffer: Vec::new(),
        deadline,
        secret: &target.password,
    };
    let result = run_read(&mut control, connector, target, &steps, ask, max);
    if result.is_ok() {
        // the goodbye is courtesy: whatever comes of it, the data is already here
        let _ = control.send("QUIT\r\n");
    }
    control.channel.close();
    result.map(|data| (data, started.elapsed()))
}

fn run_read(
    control: &mut Control<'_>,
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    steps: &[crate::ftps::Step],
    ask: &str,
    max: u64,
) -> Result<Vec<u8>, LinkError> {
    control.expect(&[2])?;
    let mut passive: Option<(String, u16)> = None;
    for step in steps {
        let verb = step.line.split(' ').next().unwrap_or("").trim_end();
        control.send(&step.line)?;
        let reply = control.expect(step.expect)?;
        if verb == "PASV" {
            passive = Some(parse_pasv(&reply, &target.host)?);
        }
    }
    let place = passive.ok_or_else(|| {
        LinkError::BadReply("there is no address for the data connection".to_string())
    })?;
    control.send(ask)?;
    receive(control, connector, target, &place, max)
}

/// The data connection is opened after the command was sent, to the same pinned certificate; the printer says it is ready (class 1), the data is read until the printer closes the
/// connection and under the limit of bytes and the time limit, and the printer says that it was sent (class 2).
fn receive(
    control: &mut Control<'_>,
    connector: &mut dyn TlsConnector,
    target: &UploadTarget,
    place: &(String, u16),
    max: u64,
) -> Result<Vec<u8>, LinkError> {
    let mut channel = match connect_pinned(connector, &place.0, place.1, &target.fingerprint) {
        Ok(c) => c,
        Err(e @ (LinkError::NoConnection | LinkError::Timeout)) => {
            return Err(match control.expect(&[1]) {
                Err(reason) => reason,
                Ok(_) => e,
            });
        }
        Err(e) => return Err(e),
    };
    control.expect(&[1])?;
    let mut data = Vec::new();
    let mut chunk = [0u8; PIECE];
    loop {
        if Instant::now() >= control.deadline {
            channel.close();
            return Err(LinkError::Timeout);
        }
        match channel.read_some(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if data.len() as u64 + n as u64 > max {
                    channel.close();
                    return Err(LinkError::Invalid(format!(
                        "the file is longer than the limit of {max} bytes"
                    )));
                }
                data.extend_from_slice(&chunk[..n]);
            }
            Err(LinkError::Timeout) => {}
            Err(e) => {
                channel.close();
                return Err(e);
            }
        }
    }
    channel.close();
    control.expect(&[2])?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tls::{TlsChannel, TlsConnector};
    use p3dp_core::rng::Rng;
    use std::cell::RefCell;
    use std::rc::Rc;

    const CERT: &[u8] = b"the certificate of a printer, as DER bytes";
    const CODE: &str = "Ab7Zk39Q";
    const HOST: &str = "192.0.2.14";
    const DATA_PORT: u16 = 40_000;

    /// How the printer made in memory misbehaves.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Mode {
        Good,
        /// Refuses the password with 530 and repeats it in the text.
        WrongPassword,
        /// Points the data connection at another address.
        PasvElsewhere,
        /// Points the data connection at a port below 1024.
        PasvLowPort,
        /// Answers STOR with 550.
        StorRefused,
        /// Answers the end of the data with 552.
        NoSpace,
        /// Answers the end of the data with 426 (the transfer was aborted).
        Aborted,
        /// Says nothing at all after the greeting.
        Silent,
        /// Greets with something that is not a reply.
        Garbage,
        /// Greets with a reply that never ends.
        Endless,
        /// Greets with 421.
        Closed,
        /// Closes the control connection after PASV.
        HangsUpAfterPasv,
        /// Closes the control connection instead of answering QUIT.
        NoGoodbye,
        /// Repeats the password in the text of the reply to PASS that is a refusal of another kind.
        EchoesPassword,
    }

    #[derive(Default)]
    struct Core {
        mode: Option<Mode>,
        cert: Vec<u8>,
        input: Vec<u8>,
        output: Vec<u8>,
        log: Vec<String>,
        stored: Vec<(String, Vec<u8>)>,
        current: Option<String>,
        incoming: Vec<u8>,
        control_open: i32,
        data_open: i32,
        connections: u32,
        control_closed_by_server: bool,
        /// The files on the storage of the printer (read tests).
        files: Vec<(String, Vec<u8>)>,
        /// What the data connection still has to give, and whether a transfer to the client is under way.
        outgoing: Vec<u8>,
        serving: bool,
    }

    #[derive(Clone)]
    struct Printer(Rc<RefCell<Core>>);

    impl Printer {
        fn new(mode: Mode) -> Printer {
            Printer(Rc::new(RefCell::new(Core {
                mode: Some(mode),
                cert: CERT.to_vec(),
                ..Core::default()
            })))
        }

        fn say(&self, text: &str) {
            self.0
                .borrow_mut()
                .output
                .extend_from_slice(format!("{text}\r\n").as_bytes());
        }

        fn mode(&self) -> Mode {
            self.0.borrow().mode.unwrap()
        }

        /// The lines the control connection has got, one command at a time.
        fn process(&self) {
            loop {
                let line = {
                    let mut c = self.0.borrow_mut();
                    let Some(end) = c.input.windows(2).position(|w| w == b"\r\n") else {
                        return;
                    };
                    let line = String::from_utf8_lossy(&c.input[..end]).into_owned();
                    c.input.drain(..end + 2);
                    c.log.push(line.clone());
                    line
                };
                let (verb, arg) = line.split_once(' ').unwrap_or((line.as_str(), ""));
                match verb {
                    "USER" => self.say("331 Password required"),
                    "PASS" => {
                        if self.mode() == Mode::EchoesPassword {
                            self.say(&format!("501 cannot take {arg}"));
                        } else if arg == CODE && self.mode() != Mode::WrongPassword {
                            self.say("230 Logged in");
                        } else {
                            self.say(&format!("530 Login incorrect for {arg}"));
                        }
                    }
                    "PBSZ" | "PROT" | "TYPE" => self.say("200 Ok"),
                    "PASV" => match self.mode() {
                        Mode::PasvElsewhere => {
                            self.say("227 Entering Passive Mode (10,0,0,9,156,64)")
                        }
                        Mode::PasvLowPort => {
                            self.say("227 Entering Passive Mode (192,0,2,14,0,21)")
                        }
                        Mode::HangsUpAfterPasv => {
                            self.0.borrow_mut().control_closed_by_server = true;
                        }
                        _ => self.say("227 Entering Passive Mode (192,0,2,14,156,64)"),
                    },
                    "STOR" => {
                        if self.mode() == Mode::StorRefused {
                            self.say("550 Permission denied");
                        } else {
                            self.0.borrow_mut().current = Some(arg.to_string());
                            self.say("150 Ok to send data");
                        }
                    }
                    "LIST" => {
                        let mut c = self.0.borrow_mut();
                        let mut text =
                            String::from("drwxr-xr-x 2 ftp ftp 4096 Dec 17 10:00 cache\r\n");
                        for (n, d) in &c.files {
                            text.push_str(&format!(
                                "-rw-r--r-- 1 ftp ftp {} Dec 17 10:00 {n}\r\n",
                                d.len()
                            ));
                        }
                        text.push_str("lrwxrwxrwx 1 ftp ftp 3 Dec 17 10:00 link\r\nnot a line\r\n");
                        c.outgoing = text.into_bytes();
                        c.serving = true;
                        drop(c);
                        self.say("150 Here comes the list");
                    }
                    "RETR" => {
                        let found = self
                            .0
                            .borrow()
                            .files
                            .iter()
                            .find(|(n, _)| n == arg)
                            .map(|(_, d)| d.clone());
                        match found {
                            Some(d) if self.mode() != Mode::StorRefused => {
                                let mut c = self.0.borrow_mut();
                                c.outgoing = d;
                                c.serving = true;
                                drop(c);
                                self.say("150 Opening data connection");
                            }
                            _ => self.say("550 No such file"),
                        }
                    }
                    "QUIT" if self.mode() == Mode::NoGoodbye => {
                        self.0.borrow_mut().control_closed_by_server = true;
                    }
                    "QUIT" => self.say("221 Goodbye"),
                    _ => self.say("500 What?"),
                }
            }
        }

        /// The data connection has been closed: the file is whole, as far as the printer knows.
        fn finish(&self) {
            let (name, bytes) = {
                let mut c = self.0.borrow_mut();
                (c.current.take(), std::mem::take(&mut c.incoming))
            };
            if let Some(name) = name {
                self.0.borrow_mut().stored.push((name, bytes));
                match self.mode() {
                    Mode::NoSpace => self.say("552 No space left"),
                    Mode::Aborted => self.say("426 Transfer aborted"),
                    _ => self.say("226 Transfer complete"),
                }
            }
        }
    }

    struct ControlChannel {
        printer: Printer,
        cert: Vec<u8>,
        closed: bool,
    }

    struct DataChannel {
        printer: Printer,
        cert: Vec<u8>,
        closed: bool,
    }

    impl TlsChannel for ControlChannel {
        fn peer_certificate_der(&self) -> &[u8] {
            &self.cert
        }
        fn write_all(&mut self, data: &[u8]) -> Result<(), LinkError> {
            self.printer.0.borrow_mut().input.extend_from_slice(data);
            if self.printer.mode() != Mode::Silent {
                self.printer.process();
            }
            Ok(())
        }
        fn read_some(&mut self, buf: &mut [u8]) -> Result<usize, LinkError> {
            let mut c = self.printer.0.borrow_mut();
            if c.output.is_empty() {
                if c.control_closed_by_server {
                    return Ok(0);
                }
                return Err(LinkError::Timeout);
            }
            let n = buf.len().min(c.output.len());
            buf[..n].copy_from_slice(&c.output[..n]);
            c.output.drain(..n);
            Ok(n)
        }
        fn close(&mut self) {
            if !self.closed {
                self.closed = true;
                self.printer.0.borrow_mut().control_open -= 1;
            }
        }
    }

    impl TlsChannel for DataChannel {
        fn peer_certificate_der(&self) -> &[u8] {
            &self.cert
        }
        fn write_all(&mut self, data: &[u8]) -> Result<(), LinkError> {
            self.printer.0.borrow_mut().incoming.extend_from_slice(data);
            Ok(())
        }
        fn read_some(&mut self, buf: &mut [u8]) -> Result<usize, LinkError> {
            let mut c = self.printer.0.borrow_mut();
            if !c.serving {
                return Err(LinkError::Timeout);
            }
            if c.outgoing.is_empty() {
                // everything was given: the connection ends and the printer says so
                c.serving = false;
                drop(c);
                self.printer.say("226 Transfer complete");
                return Ok(0);
            }
            let n = buf.len().min(c.outgoing.len()).min(7000);
            buf[..n].copy_from_slice(&c.outgoing[..n]);
            c.outgoing.drain(..n);
            Ok(n)
        }
        fn close(&mut self) {
            if !self.closed {
                self.closed = true;
                self.printer.0.borrow_mut().data_open -= 1;
                self.printer.finish();
            }
        }
    }

    impl TlsConnector for Printer {
        fn connect(&mut self, host: &str, port: u16) -> Result<Box<dyn TlsChannel>, LinkError> {
            assert!(host == HOST || host == "10.0.0.9", "{host}");
            self.0.borrow_mut().connections += 1;
            let cert = self.0.borrow().cert.clone();
            if port == FTPS_PORT {
                self.0.borrow_mut().control_open += 1;
                match self.mode() {
                    Mode::Silent => {}
                    Mode::Garbage => self.say("hello there"),
                    Mode::Endless => self
                        .0
                        .borrow_mut()
                        .output
                        .extend_from_slice(b"220-hello\r\n"),
                    Mode::Closed => self.say("421 Too many users"),
                    _ => self.say("220 Welcome"),
                }
                Ok(Box::new(ControlChannel {
                    printer: self.clone(),
                    cert,
                    closed: false,
                }))
            } else if port == DATA_PORT {
                self.0.borrow_mut().data_open += 1;
                Ok(Box::new(DataChannel {
                    printer: self.clone(),
                    cert,
                    closed: false,
                }))
            } else {
                Err(LinkError::NoConnection)
            }
        }
    }

    fn target(cert: &[u8]) -> UploadTarget {
        UploadTarget {
            host: HOST.to_string(),
            port: FTPS_PORT,
            password: Secret::new(CODE),
            fingerprint: Fingerprint::of_der(cert),
        }
    }

    fn quick() -> UploadLimits {
        UploadLimits {
            max_bytes: 1 << 20,
            timeout: Duration::from_millis(300),
        }
    }

    fn zip(n: usize) -> Vec<u8> {
        let mut v = b"PK\x03\x04".to_vec();
        v.resize(n, 7);
        v
    }

    #[test]
    fn a_file_goes_over_both_connections_in_order_and_arrives_whole() {
        let printer = Printer::new(Mode::Good);
        let data = zip(100_000);
        let report = upload(
            &mut printer.clone(),
            &target(CERT),
            "cube v2.gcode.3mf",
            &data,
            &quick(),
        )
        .unwrap();
        assert_eq!(
            (report.name.as_str(), report.bytes),
            ("cube v2.gcode.3mf", 100_000)
        );
        let c = printer.0.borrow();
        assert_eq!(c.stored.len(), 1);
        assert_eq!(c.stored[0].0, "cube v2.gcode.3mf");
        assert_eq!(c.stored[0].1, data);
        let verbs: Vec<&str> = c.log.iter().map(|l| l.split(' ').next().unwrap()).collect();
        assert_eq!(
            verbs,
            ["USER", "PASS", "PBSZ", "PROT", "TYPE", "PASV", "STOR", "QUIT"]
        );
        // the data is protected before it is stored, and nothing is left open
        assert!(c.log.contains(&"PROT P".to_string()));
        assert_eq!((c.control_open, c.data_open), (0, 0));
    }

    #[test]
    fn a_printer_that_hangs_up_instead_of_saying_goodbye_has_the_file_all_the_same() {
        let printer = Printer::new(Mode::NoGoodbye);
        let data = zip(1_000);
        let report = upload(
            &mut printer.clone(),
            &target(CERT),
            "cube.gcode.3mf",
            &data,
            &quick(),
        )
        .unwrap();
        assert_eq!(report.bytes, 1_000);
        assert_eq!(printer.0.borrow().stored.len(), 1);
    }

    #[test]
    fn a_certificate_that_is_not_the_pinned_one_gets_not_one_byte() {
        let printer = Printer::new(Mode::Good);
        let e = upload(
            &mut printer.clone(),
            &target(b"another certificate"),
            "a.3mf",
            &zip(10),
            &quick(),
        )
        .unwrap_err();
        assert_eq!(error_code(&e), "bambu-upload-wrong-certificate", "{e}");
        let c = printer.0.borrow();
        assert!(c.log.is_empty() && c.input.is_empty() && c.incoming.is_empty());
        assert_eq!(c.control_open, 0);
    }

    #[test]
    fn nothing_is_opened_when_the_file_the_name_or_the_limits_are_not_right() {
        let t = target(CERT);
        let mut limits = quick();
        for (name, data, why) in [
            ("../a.3mf", zip(10), "folder"),
            ("a.txt", zip(10), "extension"),
            ("a\r\nDELE b.3mf", zip(10), "line break"),
            (".hidden.3mf", zip(10), "dot"),
            ("a.3mf", Vec::new(), "empty"),
        ] {
            let printer = Printer::new(Mode::Good);
            let e = upload(&mut printer.clone(), &t, name, &data, &limits).unwrap_err();
            assert_eq!(error_code(&e), "bambu-upload-invalid", "{why}: {e}");
            assert_eq!(printer.0.borrow().connections, 0, "{why}");
        }
        // over the limit: refused, not cut
        limits.max_bytes = 99;
        let printer = Printer::new(Mode::Good);
        let e = upload(&mut printer.clone(), &t, "a.3mf", &zip(100), &limits).unwrap_err();
        assert!(e.to_string().contains("limit"), "{e}");
        assert_eq!(printer.0.borrow().connections, 0);
        limits.max_bytes = 100;
        assert!(upload(&mut printer.clone(), &t, "a.3mf", &zip(100), &limits).is_ok());
        // no time at all
        limits.timeout = Duration::ZERO;
        assert!(upload(
            &mut Printer::new(Mode::Good),
            &t,
            "a.3mf",
            &zip(10),
            &limits
        )
        .is_err());
    }

    #[test]
    fn a_wrong_access_code_is_an_authentication_error_and_the_code_is_in_no_message() {
        let mut t = target(CERT);
        t.password = Secret::new("Zz0Yy9Xx");
        let printer = Printer::new(Mode::Good);
        let e = upload(&mut printer.clone(), &t, "a.3mf", &zip(10), &quick()).unwrap_err();
        assert_eq!(e, LinkError::Auth);
        assert_eq!(error_code(&e), "bambu-upload-bad-code");
        assert!(printer.0.borrow().stored.is_empty());
        assert!(!format!("{e} {e:?}").contains("Zz0Yy9Xx"));
        assert!(!format!("{t:?}").contains("Zz0Yy9Xx"));
        // a printer that repeats what it was given in a refusal of another kind: the error does not carry it
        let printer = Printer::new(Mode::EchoesPassword);
        let e = upload(&mut printer.clone(), &t, "a.3mf", &zip(10), &quick()).unwrap_err();
        let shown = format!("{e} {e:?}");
        assert!(shown.contains("501") && shown.contains("***"), "{shown}");
        assert!(!shown.contains("Zz0Yy9Xx"), "{shown}");
        assert_eq!(error_code(&e), "bambu-upload-refused");
    }

    #[test]
    fn a_data_connection_pointed_somewhere_else_is_refused_and_no_file_is_written() {
        for mode in [Mode::PasvElsewhere, Mode::PasvLowPort] {
            let printer = Printer::new(mode);
            let e = upload(
                &mut printer.clone(),
                &target(CERT),
                "a.3mf",
                &zip(10),
                &quick(),
            )
            .unwrap_err();
            assert_eq!(error_code(&e), "bambu-upload-bad-reply", "{mode:?} {e}");
            let c = printer.0.borrow();
            assert!(c.stored.is_empty() && c.incoming.is_empty(), "{mode:?}");
            assert_eq!((c.control_open, c.data_open), (0, 0), "{mode:?}");
        }
    }

    #[test]
    fn a_printer_that_refuses_or_fails_to_store_says_so_with_its_code() {
        for (mode, status) in [
            (Mode::StorRefused, 550),
            (Mode::NoSpace, 552),
            (Mode::Aborted, 426),
        ] {
            let printer = Printer::new(mode);
            let e = upload(
                &mut printer.clone(),
                &target(CERT),
                "a.3mf",
                &zip(10),
                &quick(),
            )
            .unwrap_err();
            match &e {
                LinkError::Http { status: s, .. } => assert_eq!(*s, status, "{mode:?}"),
                other => panic!("{mode:?}: {other}"),
            }
            assert_eq!(error_code(&e), "bambu-upload-refused");
            let c = printer.0.borrow();
            assert_eq!((c.control_open, c.data_open), (0, 0), "{mode:?}");
        }
    }

    #[test]
    fn a_printer_that_says_nothing_or_nonsense_or_goes_away_is_an_error_and_everything_is_closed() {
        for (mode, code) in [
            (Mode::Silent, "bambu-upload-timeout"),
            (Mode::Garbage, "bambu-upload-bad-reply"),
            (Mode::Endless, "bambu-upload-timeout"),
            (Mode::Closed, "bambu-upload-refused"),
            (Mode::HangsUpAfterPasv, "bambu-upload-bad-reply"),
        ] {
            let printer = Printer::new(mode);
            let started = Instant::now();
            let e = upload(
                &mut printer.clone(),
                &target(CERT),
                "a.3mf",
                &zip(10),
                &quick(),
            )
            .unwrap_err();
            assert_eq!(error_code(&e), code, "{mode:?} {e}");
            assert!(started.elapsed() < Duration::from_secs(5), "{mode:?}");
            let c = printer.0.borrow();
            assert_eq!((c.control_open, c.data_open), (0, 0), "{mode:?}");
            assert!(c.stored.is_empty(), "{mode:?}");
        }
    }

    #[test]
    fn replies_of_every_length_and_shape_never_panic_the_upload() {
        let mut rng = Rng::new(0xF7_95_01);
        for round in 0..300 {
            let printer = Printer::new(Mode::Good);
            let n = rng.below(60) as usize;
            let mut junk = rng.bytes(n);
            if round % 2 == 0 {
                junk.extend_from_slice(b"\r\n");
            }
            printer.0.borrow_mut().output = junk;
            // the greeting is replaced by noise: the answer is an error or, by luck, a good greeting that then fails later
            printer.0.borrow_mut().mode = Some(Mode::Silent);
            let short = UploadLimits {
                timeout: Duration::from_millis(5),
                ..quick()
            };
            let _ = upload(
                &mut printer.clone(),
                &target(CERT),
                "a.3mf",
                &zip(10),
                &short,
            );
            let c = printer.0.borrow();
            assert_eq!((c.control_open, c.data_open), (0, 0));
        }
    }

    // ---- reading the storage -------------------------------------------------------------------

    fn read_quick() -> ReadLimits {
        ReadLimits {
            max_bytes: 1 << 20,
            timeout: Duration::from_millis(300),
        }
    }

    fn printer_with_files() -> Printer {
        let printer = Printer::new(Mode::Good);
        printer.0.borrow_mut().files = vec![
            ("cube v2.gcode.3mf".to_string(), zip(20_000)),
            ("old.gcode".to_string(), b"G28\n".to_vec()),
            ("notes.txt".to_string(), b"x".to_vec()),
        ];
        printer
    }

    #[test]
    fn the_list_has_the_files_the_program_accepts_and_counts_the_rest() {
        let printer = printer_with_files();
        let l = list(&mut printer.clone(), &target(CERT), &read_quick()).unwrap();
        let names: Vec<(&str, u64)> = l.files.iter().map(|f| (f.name.as_str(), f.bytes)).collect();
        assert_eq!(names, [("cube v2.gcode.3mf", 20_000), ("old.gcode", 4)]);
        // the folder, the link, the text file and the line that is not a line
        assert_eq!(l.skipped, 4);
        let c = printer.0.borrow();
        let verbs: Vec<&str> = c.log.iter().map(|l| l.split(' ').next().unwrap()).collect();
        assert_eq!(
            verbs,
            ["USER", "PASS", "PBSZ", "PROT", "TYPE", "PASV", "LIST", "QUIT"]
        );
        assert!(c.stored.is_empty() && c.incoming.is_empty());
        assert_eq!((c.control_open, c.data_open), (0, 0));
    }

    #[test]
    fn a_file_is_brought_whole_and_nothing_is_written_to_the_printer() {
        let printer = printer_with_files();
        let (data, report) = download(
            &mut printer.clone(),
            &target(CERT),
            "cube v2.gcode.3mf",
            &read_quick(),
        )
        .unwrap();
        assert_eq!(data, zip(20_000));
        assert_eq!(
            (report.name.as_str(), report.bytes),
            ("cube v2.gcode.3mf", 20_000)
        );
        let c = printer.0.borrow();
        let verbs: Vec<&str> = c.log.iter().map(|l| l.split(' ').next().unwrap()).collect();
        assert_eq!(
            verbs,
            ["USER", "PASS", "PBSZ", "PROT", "TYPE", "PASV", "RETR", "QUIT"]
        );
        assert!(c.stored.is_empty() && c.incoming.is_empty());
        assert_eq!((c.control_open, c.data_open), (0, 0));
    }

    #[test]
    fn a_read_goes_only_to_the_pinned_certificate_and_a_wrong_code_is_not_repeated() {
        let printer = printer_with_files();
        let e = list(
            &mut printer.clone(),
            &target(b"another certificate"),
            &read_quick(),
        )
        .unwrap_err();
        assert_eq!(error_code(&e), "bambu-upload-wrong-certificate", "{e}");
        assert!(printer.0.borrow().log.is_empty());
        let bad = Printer::new(Mode::WrongPassword);
        let e = download(&mut bad.clone(), &target(CERT), "a.3mf", &read_quick()).unwrap_err();
        assert_eq!(error_code(&e), "bambu-upload-bad-code");
        assert!(!format!("{e} {e:?}").contains(CODE));
        // the data connection is pointed at another address
        let elsewhere = Printer::new(Mode::PasvElsewhere);
        assert!(list(&mut elsewhere.clone(), &target(CERT), &read_quick()).is_err());
    }

    #[test]
    fn a_file_over_the_limit_is_cut_and_refused_and_a_bad_name_opens_nothing() {
        let printer = printer_with_files();
        let mut limits = read_quick();
        limits.max_bytes = 10_000;
        let e = download(
            &mut printer.clone(),
            &target(CERT),
            "cube v2.gcode.3mf",
            &limits,
        )
        .unwrap_err();
        assert_eq!(error_code(&e), "bambu-upload-invalid", "{e}");
        assert_eq!(printer.0.borrow().data_open, 0);
        for name in ["../a.3mf", "a.txt", "a\r\nDELE b.3mf", ".hidden.3mf", ""] {
            let p = printer_with_files();
            assert!(download(&mut p.clone(), &target(CERT), name, &read_quick()).is_err());
            assert_eq!(p.0.borrow().connections, 0, "{name:?}");
        }
        // a file that is not there is the printer's refusal
        let e = download(
            &mut printer.clone(),
            &target(CERT),
            "none.3mf",
            &read_quick(),
        )
        .unwrap_err();
        assert_eq!(error_code(&e), "bambu-upload-refused", "{e}");
        // no time, no limit
        let mut zero = read_quick();
        zero.timeout = Duration::ZERO;
        assert!(list(&mut printer.clone(), &target(CERT), &zero).is_err());
    }
}
