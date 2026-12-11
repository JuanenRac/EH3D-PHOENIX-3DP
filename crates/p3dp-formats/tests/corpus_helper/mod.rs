// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/tests/corpus_helper/mod.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the tests of damaged files share: the ten damaged copies of a sample (the same ten that every program of the suite is held to), a way to say what went wrong without naming a file,
//! and the private folder of samples that some tests read when `EH3D_CORPUS` names it.
//!
//! A copy of the table of the common helper of the suite, kept here on purpose: the tests need nothing else of the sibling folder. The behaviour is the same, variant by variant.
//! The samples are never copied into the repository, and a failure shows the variant, a stable code and a short hash, never the name of a file.

use std::path::{Component, Path, PathBuf};

use p3dp_formats::FormatError;

/// A damaged copy of a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Empty,
    TruncatedHalf,
    Truncated10,
    NulFill,
    TrailingGarbage,
    BomUtf8,
    Crlf,
    Utf16Le,
    Utf16Be,
    Latin1,
}

/// The ten variants.
pub const ALL: [Variant; 10] = [
    Variant::Empty,
    Variant::TruncatedHalf,
    Variant::Truncated10,
    Variant::NulFill,
    Variant::TrailingGarbage,
    Variant::BomUtf8,
    Variant::Crlf,
    Variant::Utf16Le,
    Variant::Utf16Be,
    Variant::Latin1,
];

impl Variant {
    /// The name the variant has in the file names of the private folder.
    pub fn name(self) -> &'static str {
        match self {
            Variant::Empty => "vacio",
            Variant::TruncatedHalf => "trunc_mitad",
            Variant::Truncated10 => "trunc_10b",
            Variant::NulFill => "nul_relleno",
            Variant::TrailingGarbage => "basura_final",
            Variant::BomUtf8 => "bom_utf8",
            Variant::Crlf => "crlf",
            Variant::Utf16Le => "utf16le",
            Variant::Utf16Be => "utf16be",
            Variant::Latin1 => "latin1",
        }
    }
}

/// The sample as text: as UTF-8 when it is, otherwise each byte as the character of the same number.
fn as_text(base: &[u8]) -> String {
    match std::str::from_utf8(base) {
        Ok(text) => text.to_string(),
        Err(_) => base.iter().map(|&byte| byte as char).collect(),
    }
}

/// The damaged copy of `base` for `variant`.
pub fn mutate(base: &[u8], variant: Variant) -> Vec<u8> {
    match variant {
        Variant::Empty => Vec::new(),
        Variant::TruncatedHalf => base[..base.len() / 2].to_vec(),
        Variant::Truncated10 => base[..base.len().min(10)].to_vec(),
        Variant::NulFill => {
            let mut out = base[..base.len() / 2].to_vec();
            out.resize(out.len() + 4096, 0);
            out
        }
        Variant::TrailingGarbage => {
            let mut out = base.to_vec();
            for _ in 0..8 {
                out.extend_from_slice(b"\xff\xfe\x00garbage\x00");
            }
            out
        }
        Variant::BomUtf8 => {
            let mut out = vec![0xEF, 0xBB, 0xBF];
            out.extend_from_slice(as_text(base).as_bytes());
            out
        }
        Variant::Crlf => as_text(base)
            .replace("\r\n", "\n")
            .replace('\n', "\r\n")
            .into_bytes(),
        Variant::Utf16Le => {
            let mut out = vec![0xFF, 0xFE];
            for unit in as_text(base).encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        Variant::Utf16Be => {
            let mut out = vec![0xFE, 0xFF];
            for unit in as_text(base).encode_utf16() {
                out.extend_from_slice(&unit.to_be_bytes());
            }
            out
        }
        Variant::Latin1 => {
            let mut text = as_text(base);
            text.push_str("\n; caf\u{e9} \u{f1} \u{fc}\n");
            text.chars()
                .map(|c| {
                    if (c as u32) <= 0xFF {
                        c as u32 as u8
                    } else {
                        b'?'
                    }
                })
                .collect()
        }
    }
}

/// A short stable hash of some bytes (FNV-1a, eight hex digits) to name a sample in a message without naming its file.
pub fn short_hash(bytes: &[u8]) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for &byte in bytes {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

/// The words of a failure that may be shown in public: the variant, a stable code and the hash of the sample.
pub fn label(variant: Variant, code: &str, base: &[u8]) -> String {
    format!("{}: {} ({})", variant.name(), code, short_hash(base))
}

/// The stable code of a refusal of a reader.
pub fn code_of(error: &FormatError) -> &'static str {
    match error {
        FormatError::TooLarge { .. } | FormatError::TooLargeEntry { .. } => "too_large",
        FormatError::Malformed { .. } => "malformed",
        FormatError::Unsupported { .. } => "unsupported",
        FormatError::Core(_) => "core",
    }
}

/// What a reader did with a copy: it gave something (`Read`), refused with a code (`Refused`) or panicked (`Panic`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Read,
    Refused(&'static str),
    Panic,
}

/// Runs a reader on a copy and says what it did; a panic is caught and told as `Panic`, so the failure can be shown without the text of the panic.
pub fn outcome<T>(run: impl FnOnce() -> Result<T, FormatError>) -> Outcome {
    match quietly(run) {
        Ok(Ok(_)) => Outcome::Read,
        Ok(Err(error)) => Outcome::Refused(code_of(&error)),
        Err(_) => Outcome::Panic,
    }
}

/// The most files a walk of the private folder returns.
pub const MAX_FILES: usize = 5000;

/// The largest file a walk of the private folder returns, in bytes.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// The private folder named by `EH3D_CORPUS`, when the variable is set and names a folder with no `..` in its path.
pub fn corpus_root() -> Option<PathBuf> {
    let raw = std::env::var_os("EH3D_CORPUS")?;
    let path = Path::new(&raw);
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return None;
    }
    let full = path.canonicalize().ok()?;
    full.is_dir().then_some(full)
}

/// The files with the extension `ext` (any case) inside the folder `sub` of `root`, sorted, at most [`MAX_FILES`], none larger than [`MAX_FILE_BYTES`]. Links are not followed.
pub fn files_in(root: &Path, sub: &str, ext: &str) -> Vec<PathBuf> {
    let relative = Path::new(sub);
    if relative.is_absolute()
        || relative.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::Prefix(_) | Component::RootDir
            )
        })
    {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut pending = vec![root.join(relative)];
    while let Some(folder) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                let same = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext));
                let small = entry.metadata().is_ok_and(|m| m.len() <= MAX_FILE_BYTES);
                if same && small {
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found.truncate(MAX_FILES);
    found
}

/// The variable that turns a missing private folder into a failure instead of a skipped test (the workflow of the private samples sets it).
#[allow(dead_code)]
pub const ENV_CORPUS_REQUIRED: &str = "EH3D_CORPUS_REQUIRED";

/// The private folder for the test `test`. When `EH3D_CORPUS` names no folder the test is skipped (it prints `SKIPPED` and gets `None`), unless `EH3D_CORPUS_REQUIRED` is set:
/// then the test fails, so a run that was meant to read the samples can never pass without them.
#[allow(dead_code)]
pub fn root_or_skip(test: &str) -> Option<PathBuf> {
    let root = corpus_root();
    if root.is_none() {
        assert!(
            std::env::var_os(ENV_CORPUS_REQUIRED).is_none(),
            "{test}: EH3D_CORPUS does not name a folder and EH3D_CORPUS_REQUIRED is set"
        );
        println!("SKIPPED: {test}: EH3D_CORPUS does not name a folder");
    }
    root
}

/// The end of a walk of the private folder: prints how many samples were read and fails when none was (the folder is named but holds nothing where the test looks: a folder
/// missing, renamed or empty) or when a file of the folder could not be read. Only counts are printed, never a name.
#[allow(dead_code)]
pub fn require_samples(test: &str, read: usize, unreadable: usize) {
    println!("CORPUS-COUNT {test} read={read} unreadable={unreadable}");
    assert_eq!(
        unreadable, 0,
        "{test}: {unreadable} files of the private folder could not be read"
    );
    assert!(
        read > 0,
        "{test}: no sample was read, the private folder holds nothing where this test looks"
    );
}

std::thread_local! {
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `run` and catches a panic without printing its message: the text of a panic of a reader may hold a piece of a private file, and the log of the tests is kept. Panics
/// outside of it (the failures of the test itself, which only carry the variant, a code and a hash) are printed as before.
#[allow(dead_code)]
pub fn quietly<T>(run: impl FnOnce() -> T) -> std::thread::Result<T> {
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.with(std::cell::Cell::get) {
                previous(info);
            }
        }));
    });
    let was = QUIET.with(|quiet| quiet.replace(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    QUIET.with(|quiet| quiet.set(was));
    result
}
