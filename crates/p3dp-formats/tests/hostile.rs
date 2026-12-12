// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile input to every reader of a file of this crate, from a fixed seed so a failure comes back the same: a small sample of each format is damaged byte by byte (flipped, cut, doubled,
//! filled with NUL bytes, given numbers of a thousand digits or past the range of an integer) and given to the reader. What is asked: no panic and no loop (a time limit for each input).
//! Other tests read a model near the limits and ask that it is read well inside the time limit (`limit_max_read_ms`), and that a time that is spent stops the reading with the name of the
//! limit. The overflow checks of the release profile are run with `cargo test --profile release-checked -p p3dp-formats --test hostile`.

#[allow(dead_code)]
mod corpus_helper;

use corpus_helper::{quietly, short_hash};
use p3dp_core::mesh::cube;
use p3dp_core::{CoreError, Limits};
use p3dp_formats::{
    bgcode, gcode_meta, project3mf, read_mesh, resin, settings_import, write_mesh, Format,
    FormatError,
};
use std::time::{Duration, Instant};

/// The seed of every test: the same inputs on every computer.
const SEED: u64 = 0x5EED_3D9F_2026_0006;

/// The inputs a reader is given in one test.
const ROUNDS: usize = 200;

/// The longest a reader may take for one input.
const LIMIT: Duration = Duration::from_secs(10);

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// What a damaged copy may be given in the middle: numbers that break a sum.
const NUMBERS: [&str; 8] = [
    "99999999999999999999999999999",
    "-9223372036854775808",
    "9223372036854775807",
    "4294967296",
    "1e999",
    "-1e308",
    "0.0000000000000000000000001",
    "nan",
];

/// A damaged copy of `base`, from one to eight damages.
fn damage(rng: &mut Rng, base: &[u8]) -> Vec<u8> {
    let mut out = base.to_vec();
    for _ in 0..=rng.below(8) {
        let at = rng.below(out.len() + 1);
        match rng.below(8) {
            0 if !out.is_empty() => {
                let i = at.min(out.len() - 1);
                out[i] ^= 1 << rng.below(8);
            }
            1 => {
                let n = rng.below(16);
                for _ in 0..n {
                    out.insert(at.min(out.len()), rng.next() as u8);
                }
            }
            2 => out.truncate(at),
            3 if !out.is_empty() => {
                let end = (at + rng.below(64)).min(out.len());
                out.drain(at.min(end)..end);
            }
            4 if !out.is_empty() => {
                let end = (at + rng.below(200)).min(out.len());
                let piece = out[at.min(end)..end].to_vec();
                for _ in 0..=rng.below(20) {
                    out.splice(at.min(out.len())..at.min(out.len()), piece.clone());
                }
            }
            5 => {
                let number = NUMBERS[rng.below(NUMBERS.len())];
                out.splice(at.min(out.len())..at.min(out.len()), number.bytes());
            }
            6 => {
                let n = rng.below(2000);
                out.splice(
                    at.min(out.len())..at.min(out.len()),
                    std::iter::repeat_n(0, n),
                );
            }
            _ => {
                let digits = vec![b'9'; 1 + rng.below(1500)];
                out.splice(at.min(out.len())..at.min(out.len()), digits);
            }
        }
    }
    out
}

/// The limits of the tests of damaged copies: small, so that a copy that asks for much is refused at once.
fn small() -> Limits {
    Limits {
        max_file_bytes: 1 << 20,
        max_triangles: 10_000,
        max_vertices: 30_000,
        max_zip_entries: 64,
        max_inflated_bytes: 4 << 20,
        ..Limits::default()
    }
}

/// Runs `read` over the damaged copies of every sample, with the time limit for each.
fn hold(name: &str, samples: &[Vec<u8>], read: impl Fn(&[u8])) {
    let mut rng = Rng(name
        .bytes()
        .fold(SEED, |h, b| h.rotate_left(5) ^ u64::from(b)));
    for (n, sample) in samples.iter().enumerate() {
        for round in 0..ROUNDS {
            let copy = damage(&mut rng, sample);
            let start = Instant::now();
            let done = quietly(|| read(&copy));
            let tag = format!("{name} #{n} round {round} ({})", short_hash(&copy));
            assert!(done.is_ok(), "{tag}: Panic");
            assert!(start.elapsed() < LIMIT, "{tag}: Slow");
        }
    }
}

fn ascii_stl() -> Vec<u8> {
    let mesh = cube(10.0);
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
    text.into_bytes()
}

fn bgcode_sample() -> Vec<u8> {
    let data = b"Producer=x";
    let mut file = b"GCDE".to_vec();
    file.extend_from_slice(&1u32.to_le_bytes());
    file.extend_from_slice(&0u16.to_le_bytes());
    file.extend_from_slice(&0u16.to_le_bytes());
    file.extend_from_slice(&0u16.to_le_bytes());
    file.extend_from_slice(&(data.len() as u32).to_le_bytes());
    file.extend_from_slice(&0u16.to_le_bytes());
    file.extend_from_slice(data);
    file
}

#[test]
fn every_model_survives_the_same_damage() {
    let c = cube(10.0);
    let binary = write_mesh(&c, Format::Stl, "").unwrap();
    let obj = write_mesh(&c, Format::Obj, "").unwrap();
    let package = write_mesh(&c, Format::ThreeMf, "t").unwrap();
    let l = small();
    hold("stl", &[binary, ascii_stl()], |b| {
        let _ = read_mesh(b, Some("a.stl"), &l);
    });
    hold("obj", &[obj], |b| {
        let _ = read_mesh(b, Some("a.obj"), &l);
    });
    hold("3mf", &[package], |b| {
        let _ = read_mesh(b, Some("a.3mf"), &l);
        let _ = project3mf::read_project(b, &l);
        let _ = resin::read_job("a.sl1", b, &l);
    });
}

#[test]
fn the_files_of_blocks_and_of_settings_survive_the_same_damage() {
    let l = small();
    hold("bgcode", &[bgcode_sample()], |b| {
        let _ = bgcode::read_header(b, &l);
    });
    hold(
        "settings",
        &[b"{\"name\":\"a\",\"layer_height\":\"0.2\",\"nozzle_diameter\":[\"0.4\"]}".to_vec()],
        |b| {
            let _ = settings_import::read_settings(b, &l);
        },
    );
    hold(
        "thumbnails",
        &[b"; thumbnail begin 16x16 12\n; AAAAAAAAAAAA\n; thumbnail end\nG28\n".to_vec()],
        |b| {
            let _ = gcode_meta::thumbnails(
                &String::from_utf8_lossy(b),
                &gcode_meta::ScanLimits::default(),
            );
        },
    );
}

/// A binary STL of `n` triangles that stand apart (each has points of its own).
fn big_binary_stl(n: u32) -> Vec<u8> {
    let mut file = vec![0u8; 80];
    file.extend_from_slice(&n.to_le_bytes());
    for i in 0..n {
        file.extend_from_slice(&[0u8; 12]);
        let o = (i % 1000) as f32;
        for corner in [
            [o, 0.0, 0.0],
            [o + 1.0, 0.0, 0.0],
            [o, 1.0, (i / 1000) as f32],
        ] {
            for c in corner {
                file.extend_from_slice(&c.to_le_bytes());
            }
        }
        file.extend_from_slice(&[0u8; 2]);
    }
    file
}

#[test]
fn a_model_near_the_limits_is_read_inside_the_time_limit() {
    let l = Limits::default();
    let budget = Duration::from_millis(l.max_read_ms * 3);
    let stl = big_binary_stl(400_000);
    let start = Instant::now();
    let got = read_mesh(&stl, Some("a.stl"), &l);
    assert!(
        start.elapsed() < budget,
        "stl: Slow ({:?})",
        start.elapsed()
    );
    assert!(got.is_ok(), "{:?}", got.err());

    let mut obj = String::new();
    for i in 0..200_000 {
        obj.push_str(&format!(
            "v {} {} {}\n",
            i % 500,
            (i / 500) % 500,
            i / 250_000
        ));
    }
    for i in 1..199_990 {
        obj.push_str(&format!("f {} {} {}\n", i, i + 1, i + 2));
    }
    let start = Instant::now();
    let got = read_mesh(obj.as_bytes(), Some("a.obj"), &l);
    assert!(
        start.elapsed() < budget,
        "obj: Slow ({:?})",
        start.elapsed()
    );
    assert!(got.is_ok(), "{:?}", got.err());
}

#[test]
fn a_time_that_is_spent_stops_the_reading_with_the_name_of_the_limit() {
    // a limit of nothing: the readers ask the clock at every triangle, line and tag, so a long file is stopped
    let l = Limits {
        max_read_ms: 0,
        ..Limits::default()
    };
    let stl = big_binary_stl(200_000);
    let e = read_mesh(&stl, Some("a.stl"), &l).unwrap_err();
    assert!(
        matches!(e, FormatError::Core(CoreError::TimeUp { max_ms: 0 })),
        "{e}"
    );
    assert!(e.to_string().contains("limit_max_read_ms"), "{e}");

    let mut obj = String::new();
    for i in 0..300_000 {
        obj.push_str(&format!("v {} {} 0\n", i % 700, i / 700));
    }
    let e = read_mesh(obj.as_bytes(), Some("a.obj"), &l).unwrap_err();
    assert!(
        matches!(e, FormatError::Core(CoreError::TimeUp { .. })),
        "{e}"
    );

    let mut text = String::from("solid big\n");
    for i in 0..60_000 {
        text.push_str(&format!(
            "facet normal 0 0 0\nouter loop\nvertex {i} 0 0\nvertex {i} 1 0\nvertex {i} 0 1\nendloop\nendfacet\n"
        ));
    }
    text.push_str("endsolid big\n");
    let e = read_mesh(text.as_bytes(), Some("a.stl"), &l).unwrap_err();
    assert!(
        matches!(e, FormatError::Core(CoreError::TimeUp { .. })),
        "{e}"
    );

    // the same files with the default time are read
    assert!(read_mesh(&stl, Some("a.stl"), &Limits::default()).is_ok());
}

#[test]
fn the_time_limit_is_a_key_of_the_settings_file_with_a_range() {
    let l = Limits::from_text("limit_max_read_ms = 2500\n").unwrap();
    assert_eq!(l.max_read_ms, 2500);
    assert_eq!(Limits::from_text(&l.to_text()).unwrap(), l);
    for bad in ["99", "600001", "soon", "-1"] {
        let e = Limits::from_text(&format!("limit_max_read_ms = {bad}\n"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("limit_max_read_ms"), "{bad}: {e}");
    }
}
