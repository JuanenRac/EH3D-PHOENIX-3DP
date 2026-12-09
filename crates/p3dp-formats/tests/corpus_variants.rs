// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/tests/corpus_variants.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The ten damaged copies of a small file (empty, cut, filled with NUL bytes, with garbage at the end, with a byte order mark, with CR LF line ends, as UTF-16 of both orders and in Latin-1)
//! are given to every reader of this crate. The files are made in the test (a few bytes each), so they run everywhere; the same ten copies of the private samples are in `private_corpus.rs`.
//!
//! What is asked of a reader: never a panic, never a loop and never a large allocation (every copy is small and the whole test is timed); a file that is not what it says is refused with a
//! code that is always the same; a text with a UTF-8 byte order mark or CR LF line ends is read; a text in UTF-16 or Latin-1 is refused, never decoded halfway.

#[allow(dead_code)]
mod corpus_helper;

use corpus_helper::{label, mutate, outcome, Outcome, Variant, ALL};
use p3dp_core::mesh::cube;
use p3dp_core::{Limits, Mesh};
use p3dp_formats::gcode_meta::{self, ScanLimits};
use p3dp_formats::zip::{Archive, Writer};
use p3dp_formats::{bgcode, project3mf, read_mesh, resin, settings_import, write_mesh, Format};
use std::time::{Duration, Instant};

/// The variants that cut the file or fill it with something that is not the file, so a package or a binary file cannot be read from them.
const BROKEN: [Variant; 4] = [
    Variant::Empty,
    Variant::TruncatedHalf,
    Variant::Truncated10,
    Variant::NulFill,
];

/// The variants that change the first bytes of the file (a mark, or another encoding of the text): the signature of a binary file is not where it should be.
const SHIFTED: [Variant; 3] = [Variant::BomUtf8, Variant::Utf16Le, Variant::Utf16Be];

fn limits() -> Limits {
    Limits {
        max_file_bytes: 1 << 20,
        max_triangles: 10_000,
        max_vertices: 30_000,
        max_zip_entries: 64,
        max_inflated_bytes: 4 << 20,
        ..Limits::default()
    }
}

/// A test that must not take long: a reader that loops on a damaged copy fails here instead of hanging the CI.
fn timed(started: Instant) {
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "a reader took more than ten seconds on small copies"
    );
}

fn bgcode_sample() -> Vec<u8> {
    let data = b"Producer=x";
    let mut file = b"GCDE".to_vec();
    file.extend_from_slice(&1u32.to_le_bytes()); // the version
    file.extend_from_slice(&0u16.to_le_bytes()); // no checksum
    file.extend_from_slice(&0u16.to_le_bytes()); // a block of file metadata
    file.extend_from_slice(&0u16.to_le_bytes()); // not compressed
    file.extend_from_slice(&(data.len() as u32).to_le_bytes());
    file.extend_from_slice(&0u16.to_le_bytes()); // plain `key=value` lines
    file.extend_from_slice(data);
    file
}

fn zip_sample() -> Vec<u8> {
    let mut writer = Writer::new();
    writer.add("a.txt", b"hello").unwrap();
    writer.add("dir/b.bin", &[1, 2, 3, 4]).unwrap();
    writer.finish()
}

fn ascii_stl(mesh: &Mesh) -> String {
    let mut text = String::from("solid cube\n");
    for triangle in &mesh.triangles {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for &index in triangle {
            let v = &mesh.vertices[index as usize];
            text.push_str(&format!(
                "vertex {} {} {}\n",
                v.x.to_decimal_mm(),
                v.y.to_decimal_mm(),
                v.z.to_decimal_mm()
            ));
        }
        text.push_str("endloop\nendfacet\n");
    }
    text.push_str("endsolid cube\n");
    text
}

/// An OBJ that begins with a vertex (the one the writer makes begins with a comment).
fn obj_from_a_vertex() -> String {
    let text = String::from_utf8(write_mesh(&cube(10.0), Format::Obj, "").unwrap()).unwrap();
    text.split_once('\n').unwrap().1.to_string()
}

#[test]
fn the_samples_themselves_are_read() {
    let l = limits();
    assert_eq!(
        bgcode::read_header(&bgcode_sample(), &l)
            .unwrap()
            .blocks
            .len(),
        1
    );
    assert_eq!(Archive::open(&zip_sample(), &l).unwrap().entries.len(), 2);
    let c = cube(10.0);
    for (name, bytes) in [
        ("a.stl", ascii_stl(&c).into_bytes()),
        ("a.obj", obj_from_a_vertex().into_bytes()),
        ("a.3mf", write_mesh(&c, Format::ThreeMf, "t").unwrap()),
    ] {
        assert!(read_mesh(&bytes, Some(name), &l).is_ok(), "{name}");
    }
}

#[test]
fn a_binary_gcode_file_is_never_read_from_a_damaged_copy() {
    let started = Instant::now();
    let base = bgcode_sample();
    let l = limits();
    for variant in ALL {
        let copy = mutate(&base, variant);
        let result = outcome(|| bgcode::read_header(&copy, &l));
        assert_ne!(result, Outcome::Panic, "{}", label(variant, "panic", &base));
        if BROKEN.contains(&variant) {
            assert!(
                matches!(result, Outcome::Refused(_)),
                "{}",
                label(variant, "was read", &base)
            );
        }
        if SHIFTED.contains(&variant) {
            // the four letters at the start are not there, and the refusal says so with the same code every time
            assert_eq!(
                result,
                Outcome::Refused("malformed"),
                "{}",
                label(variant, "code", &base)
            );
        }
    }
    timed(started);
}

/// The header of a file of blocks that lies about itself is refused with a reason, and the size it promises is never allocated.
#[test]
fn a_binary_gcode_header_that_lies_is_refused() {
    let l = limits();
    let with = |version: u32, checksum: u16, block: &[u8]| {
        let mut file = b"GCDE".to_vec();
        file.extend_from_slice(&version.to_le_bytes());
        file.extend_from_slice(&checksum.to_le_bytes());
        file.extend_from_slice(block);
        file
    };
    let block = |kind: u16, compression: u16, size: u32| {
        let mut b = Vec::new();
        b.extend_from_slice(&kind.to_le_bytes());
        b.extend_from_slice(&compression.to_le_bytes());
        b.extend_from_slice(&size.to_le_bytes());
        b.extend_from_slice(&[0, 0, b'a', b'=', b'b']);
        b
    };
    // another version, a kind of checksum nobody knows, a kind of block and a way of storing that are not in the format
    for (name, file) in [
        ("version", with(2, 0, &block(0, 0, 3))),
        ("checksum", with(1, 7, &block(0, 0, 3))),
        ("kind", with(1, 0, &block(99, 0, 3))),
        ("compression", with(1, 0, &block(0, 9, 3))),
    ] {
        assert_eq!(
            outcome(|| bgcode::read_header(&file, &l)),
            Outcome::Refused("unsupported"),
            "{name}"
        );
    }
    // a block that promises four gigabytes in a file of a few bytes
    for size in [u32::MAX, 0x8000_0000, 1 << 20] {
        let file = with(1, 0, &block(0, 0, size));
        assert_eq!(
            outcome(|| bgcode::read_header(&file, &l)),
            Outcome::Refused("malformed"),
            "{size}"
        );
    }
    // a header and nothing else
    assert_eq!(
        outcome(|| bgcode::read_header(&with(1, 0, &[]), &l)),
        Outcome::Refused("malformed")
    );
}

#[test]
fn a_package_is_never_read_from_a_damaged_copy() {
    let started = Instant::now();
    let base = zip_sample();
    let l = limits();
    for variant in ALL {
        let copy = mutate(&base, variant);
        let result = outcome(|| {
            let archive = Archive::open(&copy, &l)?;
            for entry in &archive.entries {
                // every entry that the directory names is read or refused, never a panic
                let _ = archive.read(entry);
            }
            Ok(())
        });
        assert_ne!(result, Outcome::Panic, "{}", label(variant, "panic", &base));
        if BROKEN.contains(&variant) || SHIFTED.contains(&variant) {
            assert_eq!(
                result,
                Outcome::Refused("malformed"),
                "{}",
                label(variant, "code", &base)
            );
        }
    }
    timed(started);
}

#[test]
fn a_3mf_project_and_a_resin_package_are_never_read_from_a_damaged_copy() {
    let started = Instant::now();
    let base = write_mesh(&cube(10.0), Format::ThreeMf, "t").unwrap();
    let l = limits();
    for variant in ALL {
        let copy = mutate(&base, variant);
        let model = outcome(|| read_mesh(&copy, Some("a.3mf"), &l));
        let project = outcome(|| project3mf::read_project(&copy, &l));
        let layers = outcome(|| resin::read_job("a.sl1", &copy, &l));
        for (what, result) in [
            ("model", &model),
            ("project", &project),
            ("layers", &layers),
        ] {
            assert_ne!(
                *result,
                Outcome::Panic,
                "{}",
                label(variant, &format!("{what} panic"), &base)
            );
        }
        if BROKEN.contains(&variant) || SHIFTED.contains(&variant) {
            for (what, result) in [
                ("model", &model),
                ("project", &project),
                ("layers", &layers),
            ] {
                assert!(
                    matches!(result, Outcome::Refused(_)),
                    "{}",
                    label(variant, &format!("{what} was read"), &base)
                );
            }
        }
    }
    timed(started);
}

#[test]
fn an_ascii_stl_is_read_with_a_mark_or_cr_lf_and_never_from_utf16() {
    let started = Instant::now();
    let base = ascii_stl(&cube(10.0)).into_bytes();
    let l = limits();
    for variant in ALL {
        let copy = mutate(&base, variant);
        let result = outcome(|| read_mesh(&copy, Some("a.stl"), &l));
        assert_ne!(result, Outcome::Panic, "{}", label(variant, "panic", &base));
        match variant {
            // a mark that an editor of Windows puts in front, and the line ends of Windows, are text like any other
            Variant::BomUtf8 | Variant::Crlf => assert_eq!(
                result,
                Outcome::Read,
                "{}",
                label(variant, "was refused", &base)
            ),
            Variant::Empty | Variant::Utf16Le | Variant::Utf16Be | Variant::Truncated10 => {
                assert!(
                    matches!(result, Outcome::Refused(_)),
                    "{}",
                    label(variant, "was read", &base)
                )
            }
            _ => {}
        }
    }
    timed(started);
}

#[test]
fn an_obj_is_read_with_a_mark_or_cr_lf_and_never_from_utf16() {
    let started = Instant::now();
    let base = obj_from_a_vertex().into_bytes();
    let l = limits();
    let plain = read_mesh(&base, Some("a.obj"), &l).unwrap();
    for variant in ALL {
        let copy = mutate(&base, variant);
        let result = read_mesh(&copy, Some("a.obj"), &l);
        match variant {
            // the mark must not eat the first vertex: every face would then point at the wrong corner
            Variant::BomUtf8 | Variant::Crlf | Variant::Latin1 => {
                let mesh = result.unwrap_or_else(|e| {
                    panic!("{}", label(variant, corpus_helper::code_of(&e), &base))
                });
                assert_eq!(
                    (mesh.vertices.len(), mesh.triangles.len()),
                    (plain.vertices.len(), plain.triangles.len()),
                    "{}",
                    label(variant, "another mesh", &base)
                );
            }
            Variant::Empty | Variant::Utf16Le | Variant::Utf16Be | Variant::Truncated10 => {
                assert!(result.is_err(), "{}", label(variant, "was read", &base))
            }
            _ => {}
        }
    }
    timed(started);
}

#[test]
fn a_file_of_settings_is_read_with_a_mark_and_refused_in_another_encoding() {
    let started = Instant::now();
    let base = b"layer_height = 0.2\nnozzle_diameter = 0.4\n".to_vec();
    let l = limits();
    assert!(settings_import::read_settings(&base, &l).is_ok());
    for variant in ALL {
        let copy = mutate(&base, variant);
        let result = outcome(|| settings_import::read_settings(&copy, &l));
        assert_ne!(result, Outcome::Panic, "{}", label(variant, "panic", &base));
        match variant {
            Variant::BomUtf8 | Variant::Crlf => assert_eq!(
                result,
                Outcome::Read,
                "{}",
                label(variant, "was refused", &base)
            ),
            // not UTF-8, or a NUL byte in the text: refused with the same code
            Variant::Empty
            | Variant::NulFill
            | Variant::TrailingGarbage
            | Variant::Utf16Le
            | Variant::Utf16Be
            | Variant::Latin1 => assert_eq!(
                result,
                Outcome::Refused("malformed"),
                "{}",
                label(variant, "code", &base)
            ),
            _ => {}
        }
    }
    timed(started);
}

#[test]
fn the_comments_of_a_plain_gcode_file_are_read_without_a_panic_from_every_copy() {
    let started = Instant::now();
    let base =
        b";generated by x\n; filament used [mm] = 120.5\n;TIME:3600\nG28\nG1 X1\nM104 S200\n"
            .to_vec();
    let scan = ScanLimits::default();
    for variant in ALL {
        let copy = mutate(&base, variant);
        // what the program does with a file that is not text is to refuse it before this point; whatever text is left by a lossy decoding must still be safe to scan
        let text = String::from_utf8_lossy(&copy);
        let summary = gcode_meta::summary(&text, &scan);
        let notes = gcode_meta::notes(&text, &scan);
        let thumbnails = gcode_meta::thumbnails(&text, &scan);
        assert!(
            notes.len() <= scan.max_notes && thumbnails.thumbnails.len() <= scan.max_thumbnails,
            "{}",
            label(variant, "over a limit", &base)
        );
        let _ = summary.is_empty();
    }
    timed(started);
}

/// A `.ctb` of version 2 made in the test: one layer of 8 by 4 pixels (a single pixel, a run of 7 and a run of 24) and no preview.
fn resin_sample() -> Vec<u8> {
    let mut b = vec![0u8; 0x70 + 36];
    let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    put(0, 0x12FD_0086);
    put(4, 2);
    put(8, 80.0f32.to_bits());
    put(12, 40.0f32.to_bits());
    put(16, 100.0f32.to_bits());
    put(0x20, 0.05f32.to_bits());
    put(0x24, 2.0f32.to_bits());
    put(0x28, 30.0f32.to_bits());
    put(0x34, 8);
    put(0x38, 4);
    put(0x40, 0x70);
    put(0x44, 1);
    put(0x70, 0.05f32.to_bits());
    put(0x70 + 4, 2.0f32.to_bits());
    put(0x70 + 12, 0x70 + 36);
    put(0x70 + 16, 5);
    b.extend_from_slice(&[0x7F, 0xFF, 0x07, 0x80, 24]);
    b
}

#[test]
fn a_binary_resin_file_is_never_read_from_a_damaged_copy() {
    let started = Instant::now();
    let base = resin_sample();
    let l = limits();
    assert!(p3dp_formats::resin_file::read_named("a.ctb", &base, &l).is_ok());
    for variant in ALL {
        let copy = mutate(&base, variant);
        let result = outcome(|| p3dp_formats::resin_file::read_named("a.ctb", &copy, &l));
        assert_ne!(result, Outcome::Panic, "{}", label(variant, "panic", &base));
        if BROKEN.contains(&variant) || SHIFTED.contains(&variant) {
            assert!(
                matches!(result, Outcome::Refused(_)),
                "{}",
                label(variant, "was read", &base)
            );
        }
    }
    timed(started);
}
