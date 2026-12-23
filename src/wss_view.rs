// =============================================================================
// EH3D-PHOENIX-3DP - src/wss_view.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the window does with the secure link and shows of it, with no window: looking at the certificate of a first use, remembering it after the person said they compared it,
//! forgetting it and reading the state. Nothing is connected unless a person presses a button, and nothing at all while `wss_link` is off. The connections are made in a thread of
//! their own, so the window does not stop.

use crate::bambu_files::{Job, Progress};
use crate::i18n::{fill, Lang};
use crate::wss_link::{FirstUse, Problem, Shown, WssConfig};
use crate::wss_words::W;
use p3dp_core::Secret;
use p3dp_link::PrinterState;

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

/// What the window holds for the secure link.
#[derive(Default)]
pub struct Session {
    job: Option<Job<Done>>,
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

    /// Whether a connection is being made.
    pub fn busy(&self) -> bool {
        self.job.is_some()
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
