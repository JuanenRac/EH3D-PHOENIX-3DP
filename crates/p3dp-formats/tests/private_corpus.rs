// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/tests/private_corpus.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Tests with a private folder of sample files: real models, projects and programs of other slicers, and the damaged copies made from them. They are marked `#[ignore]` and do nothing when the
//! environment variable `EH3D_CORPUS` is missing, so the CI never runs them; run them on a computer that has the folder:
//!
//! ```text
//! EH3D_CORPUS=<the folder> cargo test -p p3dp-formats --test private_corpus -- --ignored --nocapture
//! ```
//!
//! The samples are never copied into the repository, and a failure never names a file: it shows the variant, a stable code and a short hash of the bytes. What is asked of a reader is the
//! same as in `corpus_variants.rs`: no panic, no loop (ten seconds a file) and a refusal with a code for a file that is cut, empty, filled with NUL bytes or in another encoding.
//! With the folder named, a test that reads no sample, or meets a file it cannot read, fails; with `EH3D_CORPUS_REQUIRED` set, a missing folder fails too.

#[allow(dead_code)]
mod corpus_helper;

use corpus_helper::{
    code_of, files_in, label, mutate, outcome, quietly, require_samples, root_or_skip, short_hash,
    Outcome, Variant, ALL,
};
use p3dp_core::Limits;
use p3dp_formats::gcode_meta::{self, ScanLimits};
use p3dp_formats::zip::Archive;
use p3dp_formats::{bgcode, project3mf, read_mesh, resin, resin_file, settings_import, xml};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The largest original that is also damaged in memory (the ten copies of a large file would take the memory of the computer for nothing).
const MAX_ORIGINAL_BYTES: usize = 8 << 20;

/// The most originals of one kind that are damaged in memory.
const MAX_ORIGINALS_DAMAGED: usize = 40;

/// How a reader is held to refuse a damaged copy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A package or a binary file: a copy that is cut, or filled with NUL bytes, or that starts with something else is refused.
    Container,
    /// A file of blocks: a copy that is empty, is cut, or starts with something else is refused (what follows a cut is told by the blocks it holds, so a NUL fill is not asked for).
    Blocks,
    /// A file of settings in text: a copy that is empty, has a NUL byte, is not UTF-8 or is in UTF-16 is refused.
    Settings,
    /// Only checked for a panic or a loop.
    Anything,
}

/// What a kind of file is read with: the name it is given to the reader, and the way it is held.
struct Reader {
    ext: &'static str,
    kind: Kind,
    read: fn(&[u8], &Limits) -> Outcome,
}

fn limits() -> Limits {
    Limits {
        max_file_bytes: 64 << 20,
        ..Limits::default()
    }
}

fn as_model(name: &'static str) -> impl Fn(&[u8], &Limits) -> Outcome {
    move |bytes, l| outcome(|| read_mesh(bytes, Some(name), l))
}

fn readers() -> Vec<Reader> {
    vec![
        Reader {
            ext: "3mf",
            kind: Kind::Container,
            read: |bytes, l| {
                let model = as_model("a.3mf")(bytes, l);
                let project = outcome(|| project3mf::read_project(bytes, l));
                // both ways in must stay quiet; what the file is, is told by the model
                if project == Outcome::Panic {
                    Outcome::Panic
                } else {
                    model
                }
            },
        },
        Reader {
            ext: "bgcode",
            kind: Kind::Blocks,
            read: |bytes, l| outcome(|| bgcode::read_header(bytes, l)),
        },
        Reader {
            ext: "zip",
            kind: Kind::Container,
            read: |bytes, l| outcome(|| Archive::open(bytes, l).map(|_| ())),
        },
        Reader {
            ext: "sl1",
            kind: Kind::Container,
            read: |bytes, l| outcome(|| resin::read_job("a.sl1", bytes, l)),
        },
        Reader {
            ext: "sl1s",
            kind: Kind::Container,
            read: |bytes, l| outcome(|| resin::read_job("a.sl1s", bytes, l)),
        },
        Reader {
            ext: "pwmx",
            kind: Kind::Container,
            read: |bytes, l| outcome(|| resin::read_job("a.pwmx", bytes, l)),
        },
        Reader {
            ext: "goo",
            kind: Kind::Container,
            read: |bytes, l| outcome(|| resin_file::read_named("a.goo", bytes, l)),
        },
        Reader {
            ext: "ctb",
            kind: Kind::Container,
            read: |bytes, l| outcome(|| resin_file::read_named("a.ctb", bytes, l)),
        },
        Reader {
            ext: "cbddlp",
            kind: Kind::Container,
            read: |bytes, l| outcome(|| resin_file::read_named("a.cbddlp", bytes, l)),
        },
        Reader {
            ext: "stl",
            kind: Kind::Anything,
            read: |bytes, l| as_model("a.stl")(bytes, l),
        },
        Reader {
            ext: "obj",
            kind: Kind::Anything,
            read: |bytes, l| as_model("a.obj")(bytes, l),
        },
        Reader {
            ext: "cfg",
            kind: Kind::Settings,
            read: |bytes, l| outcome(|| settings_import::read_settings(bytes, l)),
        },
        Reader {
            ext: "xml",
            kind: Kind::Anything,
            read: |bytes, _| {
                // the tokenizer of the XML of a 3MF is given the text as it is decoded when the package is read
                outcome(|| xml::tags(&String::from_utf8_lossy(bytes)).map(|_| ()))
            },
        },
        Reader {
            ext: "gcode",
            kind: Kind::Anything,
            read: |bytes, _| {
                // the comments of a plain program; a lossy text is what is left when the program refuses a file that is not text, and it must still be safe to scan
                let text = String::from_utf8_lossy(bytes);
                let scan = ScanLimits::default();
                let _ = gcode_meta::summary(&text, &scan);
                let _ = gcode_meta::notes(&text, &scan);
                let _ = gcode_meta::thumbnails(&text, &scan);
                Outcome::Read
            },
        },
    ]
}

/// The refusal that a variant must get, when it must get one.
fn must_be_refused(kind: Kind, variant: Variant) -> bool {
    match kind {
        Kind::Container => matches!(
            variant,
            Variant::Empty
                | Variant::TruncatedHalf
                | Variant::Truncated10
                | Variant::NulFill
                | Variant::BomUtf8
                | Variant::Utf16Le
                | Variant::Utf16Be
        ),
        Kind::Blocks => matches!(
            variant,
            Variant::Empty
                | Variant::TruncatedHalf
                | Variant::Truncated10
                | Variant::BomUtf8
                | Variant::Utf16Le
                | Variant::Utf16Be
        ),
        Kind::Settings => matches!(
            variant,
            Variant::Empty
                | Variant::NulFill
                | Variant::TrailingGarbage
                | Variant::Utf16Le
                | Variant::Utf16Be
                | Variant::Latin1
        ),
        Kind::Anything => false,
    }
}

/// The variant a damaged copy of the private folder is, from the end of its name (`<name>__<variant>.<ext>`).
fn variant_of(path: &std::path::Path) -> Option<Variant> {
    let stem = path.file_stem()?.to_str()?;
    let (_, tail) = stem.rsplit_once("__")?;
    ALL.into_iter().find(|v| v.name() == tail)
}

/// Reads a file with a reader, in the time that is allowed, and says what it did. The time is there to catch a loop: it grows by a second for each megabyte of the file,
/// because a large project holds a model of hundreds of megabytes once unpacked.
fn timed(reader: &Reader, bytes: &[u8], l: &Limits) -> (Outcome, bool) {
    let allowed = Duration::from_secs(10 + bytes.len() as u64 / 1_000_000);
    let started = Instant::now();
    let result = (reader.read)(bytes, l);
    (result, started.elapsed() < allowed)
}

/// What is told at the end of a walk: how many files, how many were read, how many refused, how many were a panic or a loop.
#[derive(Default)]
struct Tally {
    read: usize,
    refused: BTreeMap<&'static str, usize>,
    bad: Vec<String>,
}

impl Tally {
    fn add(&mut self, result: &Outcome) {
        match result {
            Outcome::Read => self.read += 1,
            Outcome::Refused(code) => *self.refused.entry(*code).or_insert(0) += 1,
            Outcome::Panic => {}
        }
    }

    fn line(&self, what: &str) -> String {
        let refused: usize = self.refused.values().sum();
        let codes: Vec<String> = self
            .refused
            .iter()
            .map(|(c, n)| format!("{c} {n}"))
            .collect();
        format!(
            "{what}: {} read, {refused} refused ({}), {} wrong",
            self.read,
            codes.join(", "),
            self.bad.len()
        )
    }
}

fn finish(tally: &Tally, what: &str) {
    println!("{}", tally.line(what));
    assert!(tally.bad.is_empty(), "{}", tally.bad.join("\n"));
}

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn the_original_samples_are_read_or_refused_and_never_a_panic() {
    let Some(root) = root_or_skip("the_original_samples_are_read_or_refused_and_never_a_panic")
    else {
        return;
    };
    let (mut seen, mut unreadable) = (0usize, 0usize);
    let l = limits();
    for reader in readers() {
        let mut tally = Tally::default();
        for path in files_in(&root, "3dp", reader.ext) {
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            seen += 1;
            let (result, in_time) = timed(&reader, &bytes, &l);
            if result == Outcome::Panic {
                tally.bad.push(label(
                    Variant::Empty,
                    &format!("{} original panic", reader.ext),
                    &bytes,
                ));
            }
            if !in_time {
                tally.bad.push(label(
                    Variant::Empty,
                    &format!("{} original slow", reader.ext),
                    &bytes,
                ));
            }
            tally.add(&result);
        }
        finish(&tally, &format!("original {}", reader.ext));
    }
    require_samples(
        "the_original_samples_are_read_or_refused_and_never_a_panic",
        seen,
        unreadable,
    );
}

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn the_damaged_copies_in_the_folder_are_refused_as_they_should() {
    let Some(root) = root_or_skip("the_damaged_copies_in_the_folder_are_refused_as_they_should")
    else {
        return;
    };
    let (mut seen, mut unreadable) = (0usize, 0usize);
    let l = limits();
    for reader in readers() {
        let mut tally = Tally::default();
        for path in files_in(
            &root,
            &format!("rechazo_generados/{}", reader.ext),
            reader.ext,
        ) {
            let Some(variant) = variant_of(&path) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            seen += 1;
            let (result, in_time) = timed(&reader, &bytes, &l);
            if result == Outcome::Panic || !in_time {
                tally.bad.push(label(variant, "panic or slow", &bytes));
            } else if must_be_refused(reader.kind, variant)
                && !matches!(result, Outcome::Refused(_))
            {
                tally.bad.push(label(variant, "was read", &bytes));
            }
            tally.add(&result);
        }
        finish(&tally, &format!("damaged {}", reader.ext));
    }
    require_samples(
        "the_damaged_copies_in_the_folder_are_refused_as_they_should",
        seen,
        unreadable,
    );
}

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn the_originals_damaged_in_memory_are_refused_as_they_should() {
    let Some(root) = root_or_skip("the_originals_damaged_in_memory_are_refused_as_they_should")
    else {
        return;
    };
    let (mut seen, mut unreadable) = (0usize, 0usize);
    let l = limits();
    for reader in readers() {
        let mut tally = Tally::default();
        let mut taken = 0;
        for path in files_in(&root, "3dp", reader.ext) {
            if taken >= MAX_ORIGINALS_DAMAGED {
                break;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            seen += 1;
            if bytes.len() > MAX_ORIGINAL_BYTES {
                continue;
            }
            // a file that the reader does not read to begin with says nothing about what it does with its damaged copies
            if !matches!((reader.read)(&bytes, &l), Outcome::Read) && reader.kind != Kind::Anything
            {
                continue;
            }
            taken += 1;
            for variant in ALL {
                let copy = mutate(&bytes, variant);
                let (result, in_time) = timed(&reader, &copy, &l);
                if result == Outcome::Panic || !in_time {
                    tally.bad.push(label(variant, "panic or slow", &bytes));
                } else if must_be_refused(reader.kind, variant)
                    && !matches!(result, Outcome::Refused(_))
                {
                    tally.bad.push(label(variant, "was read", &bytes));
                }
                tally.add(&result);
            }
        }
        finish(
            &tally,
            &format!("in memory {} ({taken} originals)", reader.ext),
        );
    }
    require_samples(
        "the_originals_damaged_in_memory_are_refused_as_they_should",
        seen,
        unreadable,
    );
}

/// The hash is the only name a sample has in a message: it is the same for the same bytes, and it says nothing of the file.
#[test]
fn a_sample_is_named_by_a_hash_and_never_by_its_file() {
    assert_eq!(short_hash(b""), "811c9dc5");
    assert_eq!(short_hash(b"a"), short_hash(b"a"));
    assert_ne!(short_hash(b"a"), short_hash(b"b"));
    let text = label(Variant::Utf16Le, "malformed", b"some bytes");
    assert!(text.starts_with("utf16le: malformed ("), "{text}");
}

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn the_binary_g_code_originals_unpack_to_text_or_are_refused_and_never_a_panic() {
    let Some(root) =
        root_or_skip("the_binary_g_code_originals_unpack_to_text_or_are_refused_and_never_a_panic")
    else {
        return;
    };
    let (mut seen, mut unreadable) = (0usize, 0usize);
    let l = limits();
    let (mut unpacked, mut refused) = (0usize, 0usize);
    for path in files_in(&root, "3dp", "bgcode") {
        let Ok(bytes) = std::fs::read(&path) else {
            unreadable += 1;
            continue;
        };
        seen += 1;
        let started = Instant::now();
        match p3dp_formats::bgcode_gcode::read_gcode(&bytes, &l) {
            Ok(text) => {
                // a program that was unpacked halfway would not be text with moves in it
                assert!(
                    text.contains("G1") && text.lines().count() > 1,
                    "{}",
                    label(Variant::Empty, "unpacked without moves", &bytes)
                );
                unpacked += 1;
            }
            Err(_) => refused += 1,
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{}",
            label(Variant::Empty, "slow", &bytes)
        );
    }
    println!("bgcode unpacked: {unpacked} read, {refused} refused");
    require_samples(
        "the_binary_g_code_originals_unpack_to_text_or_are_refused_and_never_a_panic",
        seen,
        unreadable,
    );
}

/// The resin files of the private folder, one extension at a time: how many are read (and their layers checked), how many are refused and why. A refusal is told by its code
/// (`version`, `type`, `malformed`...) and the short hash of the file, never by its name.
#[test]
#[ignore = "needs EH3D_CORPUS"]
fn the_resin_originals_are_read_or_refused_with_a_code_and_never_a_panic() {
    let Some(root) =
        root_or_skip("the_resin_originals_are_read_or_refused_with_a_code_and_never_a_panic")
    else {
        return;
    };
    let (mut seen, mut unreadable) = (0usize, 0usize);
    let l = limits();
    for ext in [
        "goo", "ctb", "cbddlp", "photon", "pwmx", "phz", "fdg", "lys",
    ] {
        let (mut read, mut checked) = (0usize, 0usize);
        let mut refused: BTreeMap<&'static str, usize> = BTreeMap::new();
        for path in files_in(&root, "3dp", ext) {
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            seen += 1;
            let started = Instant::now();
            let name = format!("a.{ext}");
            let result = quietly(|| resin_file::read_named(&name, &bytes, &l));
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "{}",
                label(Variant::Empty, &format!("{ext} slow"), &bytes)
            );
            match result {
                Err(_) => panic!("{}", label(Variant::Empty, &format!("{ext} panic"), &bytes)),
                Ok(Ok(info)) => {
                    read += 1;
                    // what a file that is read must be: every layer walked and the runs exactly its pixels
                    assert_eq!(
                        info.layers_checked,
                        info.layer_count * info.level_sets as usize,
                        "{}",
                        label(Variant::Empty, &format!("{ext} layers"), &bytes)
                    );
                    checked += info.layers_checked;
                }
                Ok(Err(error)) => {
                    let code = resin_file::refusal_kind(&error).unwrap_or(code_of(&error));
                    *refused.entry(code).or_insert(0) += 1;
                    println!("{ext} refused: {code} ({})", short_hash(&bytes));
                }
            }
        }
        let codes: Vec<String> = refused.iter().map(|(c, n)| format!("{c} {n}")).collect();
        println!(
            "resin {ext}: {read} read ({checked} layers walked), refused: {}",
            if codes.is_empty() {
                "none".to_string()
            } else {
                codes.join(", ")
            }
        );
    }
    require_samples(
        "the_resin_originals_are_read_or_refused_with_a_code_and_never_a_panic",
        seen,
        unreadable,
    );
}
