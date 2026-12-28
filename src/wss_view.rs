// =============================================================================
// EH3D-PHOENIX-3DP - src/wss_view.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the window does with the secure link and shows of it, with no window: looking at the certificate of a first use, remembering it after the person said they compared it,
//! forgetting it, reading the state once and following it. Following only reads and ends when the person asks, when the printer closes or when nothing arrives in the time of
//! the settings. Nothing is connected unless a person presses a button, and nothing at all while `wss_link` is off. The connections are made in a thread of
//! their own, so the window does not stop.

use crate::bambu_files::{Job, Progress};
use crate::i18n::{fill, Lang};
use crate::wss_link::{FirstUse, Problem, Shown, WssConfig};
use crate::wss_words::W;
use p3dp_core::Secret;
use p3dp_link::PrinterState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// The line that says why the certificate of a first use was not read or not remembered.
pub fn first_use_text(why: FirstUse, lang: Lang) -> String {
    match why {
        FirstUse::Settings(p) => problem_text(p, lang),
        FirstUse::Unreachable => W::Unreachable.tr(lang).to_string(),
        FirstUse::Moved => W::Moved.tr(lang).to_string(),
        FirstUse::Mismatch(shown) => fill(W::Mismatch.tr(lang), &[&shown.to_hex()]),
        FirstUse::AlreadyPinned => W::AlreadyPinned.tr(lang).to_string(),
    }
}

/// The line that says what stops a connection before it is tried.
pub fn problem_text(problem: Problem, lang: Lang) -> String {
    match problem {
        Problem::Off => W::Off,
        Problem::NoHost => W::NoHost,
        Problem::NoFingerprint => W::NoFingerprint,
    }
    .tr(lang)
    .to_string()
}

enum Done {
    Shown(Result<Shown, FirstUse>),
    State(Result<Option<PrinterState>, String>),
}

enum Told {
    State(Box<PrinterState>),
    Ended(Result<(), String>),
}

/// The thread that follows the printer. Dropping it asks the thread to stop.
struct Following {
    rx: Receiver<Told>,
    stop: Arc<AtomicBool>,
}

impl Drop for Following {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What the window holds for the secure link.
#[derive(Default)]
pub struct Session {
    job: Option<Job<Done>>,
    following: Option<Following>,
    /// The certificate that was looked at and is not remembered.
    pub shown: Option<Shown>,
    /// The person ticked that they compared the fingerprint that is shown.
    pub compared: bool,
    /// The last state that was read.
    pub state: Option<PrinterState>,
    /// What the last action has to say.
    pub note: Option<String>,
    /// The API key typed for this run; it is never written anywhere.
    pub api_key: String,
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// Whether a connection is being made or followed.
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.following.is_some()
    }

    /// Whether the printer is being followed.
    pub fn following(&self) -> bool {
        self.following.is_some()
    }

    /// Follows the printer over the secure WebSocket, to the remembered certificate only, until [`Session::stop_following`]. Only reads.
    pub fn follow(&mut self, config: &WssConfig, lang: Lang) {
        if self.busy() {
            return;
        }
        self.note = None;
        self.state = None;
        if let Err(p) = config.pinned() {
            self.note = Some(problem_text(p, lang));
            return;
        }
        let config = config.clone();
        let key = Secret::new(self.api_key.trim());
        let stop = Arc::new(AtomicBool::new(false));
        let asked = stop.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let key = (!key.is_empty()).then(|| key.expose());
            let ended = config.follow_while(&mut config.network_connector(), key, &mut |state| {
                let heard =
                    state.map_or(true, |s| tx.send(Told::State(Box::new(s.clone()))).is_ok());
                heard && !asked.load(Ordering::Relaxed)
            });
            // nobody may be left to hear it
            let _ = tx.send(Told::Ended(ended));
        });
        self.following = Some(Following { rx, stop });
    }

    /// Stops following; the last state stays on view.
    pub fn stop_following(&mut self) {
        self.following = None;
    }

    /// Takes what has arrived from the printer being followed. Returns whether it is still followed.
    fn poll_following(&mut self, lang: Lang) -> bool {
        loop {
            let Some(following) = &self.following else {
                return false;
            };
            let ended = match following.rx.try_recv() {
                Ok(Told::State(state)) => {
                    self.state = Some(*state);
                    continue;
                }
                Err(TryRecvError::Empty) => return true,
                Ok(Told::Ended(Ok(()))) => W::Ended.tr(lang).to_string(),
                Ok(Told::Ended(Err(why))) => fill(W::Failed.tr(lang), &[&why]),
                Err(TryRecvError::Disconnected) => W::Ended.tr(lang).to_string(),
            };
            self.note = Some(ended);
            self.following = None;
        }
    }

    fn forget_shown(&mut self) {
        self.shown = None;
        self.compared = false;
    }

    /// Reads the certificate at the address, to show its fingerprint. Nothing is sent to it.
    pub fn show_certificate(&mut self, config: &WssConfig, lang: Lang) {
        if self.busy() {
            return;
        }
        self.forget_shown();
        self.note = None;
        if let Err(p) = config.reachable() {
            self.note = Some(problem_text(p, lang));
            return;
        }
        let config = config.clone();
        self.job = Some(Job::start(move || {
            Done::Shown(config.peek(&mut config.network_connector()))
        }));
    }

    /// Remembers the certificate that is shown, only if the person ticked that they compared it. Gives the value of `wss_fingerprint` to write in the settings file.
    pub fn remember(&mut self, config: &mut WssConfig, lang: Lang) -> Option<String> {
        if !self.compared {
            return None;
        }
        let shown = self.shown.clone()?;
        match config.confirm(&shown, &shown.fingerprint) {
            Ok(value) => {
                config.fingerprint = value.clone();
                self.forget_shown();
                self.note = Some(fill(W::Remembered.tr(lang), &[&value]));
                Some(value)
            }
            Err(why) => {
                self.note = Some(first_use_text(why, lang));
                None
            }
        }
    }

    /// Forgets the remembered certificate (the caller takes it out of the settings file).
    pub fn forget(&mut self, config: &mut WssConfig, lang: Lang) {
        self.stop_following();
        config.fingerprint.clear();
        self.forget_shown();
        self.state = None;
        self.note = Some(W::Forgotten.tr(lang).to_string());
    }

    /// Reads the state of the printer over the secure WebSocket, to the remembered certificate only.
    pub fn read_state(&mut self, config: &WssConfig, lang: Lang) {
        if self.busy() {
            return;
        }
        self.note = None;
        self.state = None;
        if let Err(p) = config.pinned() {
            self.note = Some(problem_text(p, lang));
            return;
        }
        let config = config.clone();
        let key = Secret::new(self.api_key.trim());
        self.job = Some(Job::start(move || {
            let key = (!key.is_empty()).then(|| key.expose());
            Done::State(
                config
                    .follow(&mut config.network_connector(), key, None, 1)
                    .map(|mut states| states.pop()),
            )
        }));
    }

    /// Takes what a connection has finished. Returns whether one is still going on.
    pub fn poll(&mut self, lang: Lang) -> bool {
        if self.following.is_some() {
            return self.poll_following(lang);
        }
        let Some(job) = &self.job else {
            return false;
        };
        let done = match job.poll() {
            Progress::Running => return true,
            Progress::Done(done) => Some(done),
            Progress::Lost => None,
        };
        self.job = None;
        match done {
            Some(Done::Shown(Ok(shown))) => self.shown = Some(shown),
            Some(Done::Shown(Err(why))) => self.note = Some(first_use_text(why, lang)),
            Some(Done::State(Ok(Some(state)))) => self.state = Some(state),
            Some(Done::State(Ok(None))) => self.note = Some(W::NoState.tr(lang).to_string()),
            Some(Done::State(Err(why))) => self.note = Some(fill(W::Failed.tr(lang), &[&why])),
            None => {}
        }
        false
    }
}
