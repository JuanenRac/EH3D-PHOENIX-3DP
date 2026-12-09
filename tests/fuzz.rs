// =============================================================================
// EH3D-PHOENIX-3DP - tests/fuzz.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Fuzz tests with a fixed seed: valid files of every format are cut, damaged and mixed, and the readers must answer with an error or a mesh, never panic and never allocate
//! what the header promises. The same seed gives the same files on every run.

use p3dp_core::mesh::cube;
use p3dp_core::rng::Rng;
use p3dp_core::Limits;
use p3dp_formats::{read_mesh, write_mesh, Format};

fn seeds() -> Vec<(Format, Vec<u8>)> {
    let c = cube(10.0);
    vec![
        (Format::Stl, write_mesh(&c, Format::Stl, "").unwrap()),
        (Format::Obj, write_mesh(&c, Format::Obj, "").unwrap()),
        (
            Format::ThreeMf,
            write_mesh(&c, Format::ThreeMf, "seed").unwrap(),
        ),
        (
            Format::ThreeMf,
            include_bytes!("../crates/p3dp-formats/tests/fixtures/cube_deflated.3mf").to_vec(),
        ),
    ]
}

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

#[test]
fn a_file_cut_at_every_position_is_an_error_or_a_mesh() {
    for (f, bytes) in seeds() {
        for cut in 0..bytes.len() {
            let _ = read_mesh(&bytes[..cut], None, &small());
        }
        assert!(
            read_mesh(&bytes, None, &small()).is_ok(),
            "{f:?}: the whole file must read"
        );
    }
}

#[test]
fn a_whole_file_with_a_byte_changed_never_panics() {
    let mut rng = Rng::new(0xF00D);
    for (_, bytes) in seeds() {
        for _ in 0..1500 {
            let mut d = bytes.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(d.len() as u64) as usize;
                d[i] = match rng.below(3) {
                    0 => rng.next_u64() as u8,
                    1 => 0xFF,
                    _ => 0,
                };
            }
            if let Ok(m) = read_mesh(&d, None, &small()) {
                // whatever came out must be safe to ask about
                let r = m.validate(&small());
                let _ = r.is_ok();
                let _ = m.volume_mm3();
                let _ = m.open_edges();
            }
        }
    }
}

#[test]
fn files_made_of_nothing_but_noise_never_panic() {
    let mut rng = Rng::new(0xBEEF);
    for _ in 0..2000 {
        let n = rng.below(400) as usize;
        let d = rng.bytes(n);
        let _ = read_mesh(&d, None, &small());
        for name in ["a.stl", "a.obj", "a.3mf"] {
            let _ = read_mesh(&d, Some(name), &small());
        }
    }
}

#[test]
fn the_header_of_a_binary_stl_cannot_ask_for_gigabytes() {
    for n in [u32::MAX, 0x7FFF_FFFF, 10_001, 5_000_000] {
        let mut b = vec![0u8; 84 + 50];
        b[80..84].copy_from_slice(&n.to_le_bytes());
        assert!(read_mesh(&b, Some("x.stl"), &small()).is_err(), "{n}");
    }
}

#[test]
fn text_formats_made_of_pieces_of_their_own_words_never_panic() {
    let mut rng = Rng::new(0xCAFE);
    let obj = [
        "v ",
        "f ",
        "vn ",
        "1 ",
        "2 ",
        "3 ",
        "-1 ",
        "0 ",
        "1/2/3 ",
        "\n",
        "# c\n",
        "nan ",
        "1e400 ",
        "99999999999 ",
    ];
    let stl = [
        "solid ",
        "facet normal ",
        "vertex ",
        "endloop ",
        "0 ",
        "1.5 ",
        "-2e3 ",
        "\n",
        "endsolid ",
        "inf ",
        "x ",
    ];
    for _ in 0..2000 {
        let o: String = (0..rng.below(60))
            .map(|_| obj[rng.below(obj.len() as u64) as usize])
            .collect();
        let _ = read_mesh(o.as_bytes(), Some("a.obj"), &small());
        let s: String = std::iter::once("solid a ")
            .chain((0..rng.below(60)).map(|_| stl[rng.below(stl.len() as u64) as usize]))
            .collect();
        let _ = read_mesh(s.as_bytes(), Some("a.stl"), &small());
    }
}

#[test]
fn zip_bombs_and_deep_nesting_are_refused() {
    // a stored entry that claims a size far beyond its bytes
    let mut z = p3dp_formats::zip::Writer::new();
    z.add("3D/3dmodel.model", &[b' '; 100]).unwrap();
    let mut bytes = z.finish();
    // the directory says 4 GB of data in the entry
    let central = bytes
        .windows(4)
        .position(|w| w == [0x50, 0x4b, 0x01, 0x02])
        .unwrap();
    bytes[central + 24..central + 28].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
    assert!(read_mesh(&bytes, Some("x.3mf"), &small()).is_err());
    // an XML nested ten thousand deep is only tags to the reader: it must finish and refuse the model
    let deep = format!("<model>{}</model>", "<a>".repeat(10_000));
    let mut z = p3dp_formats::zip::Writer::new();
    z.add("3D/3dmodel.model", deep.as_bytes()).unwrap();
    assert!(read_mesh(&z.finish(), Some("x.3mf"), &small()).is_err());
}

/// A binary G-code file made to the description of the format, and a package of resin layers, as seeds for the readers of headers.
fn header_seeds() -> Vec<(&'static str, Vec<u8>)> {
    let meta = b"printer_model=GENERIC\nestimated printing time (normal mode)=1h 1m 1s\n";
    let mut f = b"GCDE".to_vec();
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&[3, 0, 0, 0]);
    f.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    f.extend_from_slice(&[0, 0]);
    f.extend_from_slice(meta);
    f.extend_from_slice(&[1, 0, 1, 0, 8, 0, 0, 0, 4, 0, 0, 0, 0, 0]);
    f.extend_from_slice(&[7u8; 4]);
    let mut z = p3dp_formats::zip::Writer::new();
    z.add(
        "config.ini",
        b"expTime = 2\nexpTimeFirst = 30\nlayerHeight = 0.05\nnumFade = 3\n",
    )
    .unwrap();
    for i in 0..8 {
        z.add(&format!("m{i:05}.png"), b"x").unwrap();
    }
    vec![("a.bgcode", f), ("a.sl1", z.finish())]
}

fn read_header_file(name: &str, bytes: &[u8]) -> bool {
    if p3dp_formats::bgcode::is_bgcode(bytes) || name.ends_with(".bgcode") {
        p3dp_formats::bgcode::read_header(bytes, &small()).is_ok()
    } else {
        p3dp_formats::resin::read_job(name, bytes, &small()).is_ok()
    }
}

#[test]
fn the_readers_of_headers_read_their_seeds_and_survive_cuts_changes_and_noise() {
    let mut rng = Rng::new(0xB6C0DE);
    for (name, bytes) in header_seeds() {
        assert!(
            read_header_file(name, &bytes),
            "{name}: the whole file must read"
        );
        for cut in 0..bytes.len() {
            let _ = read_header_file(name, &bytes[..cut]);
        }
        for _ in 0..1500 {
            let mut d = bytes.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(d.len() as u64) as usize;
                d[i] = match rng.below(3) {
                    0 => rng.next_u64() as u8,
                    1 => 0xFF,
                    _ => 0,
                };
            }
            let _ = read_header_file(name, &d);
        }
    }
    for _ in 0..300 {
        let n = rng.below(300) as usize;
        let mut noise: Vec<u8> = (0..n).map(|_| rng.next_u64() as u8).collect();
        let _ = read_header_file("n.sl1", &noise);
        if noise.len() > 4 {
            noise[..4].copy_from_slice(b"GCDE");
        }
        let _ = read_header_file("n.bgcode", &noise);
    }
}

#[test]
fn the_comments_of_plain_gcode_are_scanned_without_a_panic_whatever_they_hold() {
    use p3dp_formats::gcode_meta::{base64_decode, notes, summary, thumbnails, ScanLimits};
    let good = "; generated by a test\n; thumbnail begin 16x16 16\n; iVBORw0KGgoBAgME\n; thumbnail end\nG28\n; filament used [g] = 3.5\n; estimated printing time (normal mode) = 2m 3s\n";
    let l = ScanLimits::default();
    assert_eq!(thumbnails(good, &l).thumbnails.len(), 1);
    assert_eq!(summary(good, &l).seconds, Some(123));
    // every cut, on a character boundary or not (the lossy text of the bytes is what the program reads)
    for cut in 0..good.len() {
        let t = String::from_utf8_lossy(&good.as_bytes()[..cut]).into_owned();
        let _ = thumbnails(&t, &l);
        let _ = notes(&t, &l);
    }
    let mut rng = Rng::new(0xC0DE);
    for _ in 0..1500 {
        let mut d = good.as_bytes().to_vec();
        for _ in 0..1 + rng.below(4) {
            let i = rng.below(d.len() as u64) as usize;
            d[i] = match rng.below(3) {
                0 => rng.next_u64() as u8,
                1 => b'\n',
                _ => b';',
            };
        }
        let t = String::from_utf8_lossy(&d).into_owned();
        let tight = ScanLimits {
            head_bytes: rng.below(200) as usize,
            tail_bytes: rng.below(200) as usize,
            ..l
        };
        let _ = thumbnails(&t, &tight);
        let _ = summary(&t, &tight);
    }
    for _ in 0..300 {
        let n = rng.below(80) as usize;
        let noise: String = (0..n)
            .map(|_| char::from(b'+' + (rng.next_u64() % 80) as u8))
            .collect();
        let _ = base64_decode(&noise);
    }
}

// the ten damaged copies of a small file and the private folder of samples, shared with the tests of the crate of the formats
#[path = "../crates/p3dp-formats/tests/corpus_helper/mod.rs"]
#[allow(dead_code)]
mod corpus_helper;

/// A plain G-code program, or a file of a project, that is damaged in the ten ways the suite holds every reader to: it is read, read with a warning, or refused with the exit code 1 and a reason,
/// never a panic. The files of the private folder (the program that reads them is the command line) are only read by tests that need `EH3D_CORPUS` and are ignored in the CI.
mod damaged_copies {
    use super::corpus_helper::{
        files_in, label, mutate, require_samples, root_or_skip, short_hash, Variant, ALL,
    };
    use eh3d_phoenix_3dp::cli;
    use eh3d_phoenix_3dp::eh3dfile::{self, Heat};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    const PROGRAM: &[u8] =
        b";generated by x\n; filament used [mm] = 120.5\nG28\nG1 X1\nM104 S200\n";

    /// A folder of its own for one test.
    fn folder(tag: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("damaged_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// What `phoenix-3dp project FILE` does with the bytes as a file with this name.
    fn project(dir: &Path, name: &str, bytes: &[u8]) -> cli::Outcome {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        cli::run(
            &["project".to_string(), path.to_string_lossy().into_owned()],
            Some("en"),
        )
    }

    #[test]
    fn a_plain_program_is_read_with_a_mark_or_cr_lf_and_refused_when_it_is_not_text() {
        let dir = folder("program");
        let started = Instant::now();
        for variant in ALL {
            let copy = mutate(PROGRAM, variant);
            let done = project(&dir, &format!("{}.gcode", variant.name()), &copy);
            let said = label(variant, &format!("exit {}", done.code), PROGRAM);
            match variant {
                // a program cut at a line is a shorter program, and its comments are still its comments
                Variant::TruncatedHalf | Variant::Truncated10 | Variant::Crlf => {
                    assert_eq!(done.code, 0, "{said}")
                }
                Variant::BomUtf8 => {
                    assert_eq!(done.code, 0, "{said}");
                    assert!(done.out.contains("byte order mark"), "{said}");
                }
                // no bytes, a NUL byte (UTF-16 has them), a byte that is not UTF-8 (Latin-1 with an accent, garbage): not a text, and nothing of it is judged
                _ => {
                    assert_eq!(done.code, 1, "{said}");
                    assert!(!done.err.is_empty(), "{said}");
                }
            }
        }
        assert!(started.elapsed() < Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_program_of_a_project_that_is_not_text_is_not_judged() {
        let catalog = p3dp_profiles::Catalog::builtin().unwrap();
        let printer = catalog.find("bambu-lab-a1");
        for variant in ALL {
            let copy = mutate(PROGRAM, variant);
            let review = eh3dfile::review("x.gcode", &copy, printer);
            let said = label(variant, "judged or not", PROGRAM);
            match variant {
                Variant::NulFill
                | Variant::TrailingGarbage
                | Variant::Utf16Le
                | Variant::Utf16Be
                | Variant::Latin1 => assert_eq!(review.heat, Heat::NotText, "{said}"),
                Variant::BomUtf8 | Variant::Crlf | Variant::TruncatedHalf => {
                    assert_ne!(review.heat, Heat::NotText, "{said}")
                }
                _ => {}
            }
        }
    }

    /// The extensions that the command line reads as a project or a program, and how a damaged copy of each is held.
    const KINDS: [(&str, bool); 6] = [
        ("gcode", false),
        ("bgcode", true),
        ("3mf", true),
        ("sl1", true),
        ("sl1s", true),
        ("pwmx", false),
    ];

    /// Runs every sample of a folder through the command line and tells how many were read and how many refused. Nothing but numbers leaves the function.
    fn walk(
        root: &Path,
        sub: &str,
        dir: &Path,
        damaged: bool,
    ) -> BTreeMap<&'static str, [usize; 3]> {
        let mut tally = BTreeMap::new();
        for (ext, container) in KINDS {
            let mut counts = [0usize; 3];
            for path in files_in(root, sub, ext) {
                let Ok(bytes) = std::fs::read(&path) else {
                    panic!("{ext}: a file of the private folder could not be read");
                };
                let started = Instant::now();
                let done = project(dir, &format!("sample.{ext}"), &bytes);
                let hash = short_hash(&bytes);
                assert!(
                    done.code == 0 || done.code == 1,
                    "{ext}: exit {} ({hash})",
                    done.code
                );
                assert!(
                    started.elapsed() < Duration::from_secs(60),
                    "{ext}: slow ({hash})"
                );
                if damaged {
                    let variant = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .and_then(|s| s.rsplit_once("__"))
                        .and_then(|(_, tail)| ALL.into_iter().find(|v| v.name() == tail));
                    if let Some(variant) = variant {
                        let must_refuse = match variant {
                            Variant::Empty
                            | Variant::NulFill
                            | Variant::Utf16Le
                            | Variant::Utf16Be => true,
                            Variant::TruncatedHalf | Variant::Truncated10 | Variant::BomUtf8 => {
                                container
                            }
                            _ => false,
                        };
                        assert!(
                            !must_refuse || done.code == 1,
                            "{}",
                            label(variant, &format!("{ext}: exit {}", done.code), &bytes)
                        );
                    }
                }
                counts[usize::from(done.code != 0)] += 1;
            }
            counts[2] = counts[0] + counts[1];
            tally.insert(ext, counts);
        }
        tally
    }

    /// Prints the counts of a walk and fails when it read no file at all (a folder of the private folder missing, renamed or empty).
    fn tell(test: &str, what: &str, tally: &BTreeMap<&'static str, [usize; 3]>) {
        for (ext, [read, refused, all]) in tally {
            println!("{what} {ext}: {all} files, {read} read, {refused} refused, no panic");
        }
        require_samples(test, tally.values().map(|counts| counts[2]).sum(), 0);
    }

    #[test]
    #[ignore = "needs EH3D_CORPUS"]
    fn the_original_samples_never_make_the_command_line_panic() {
        let test = "the_original_samples_never_make_the_command_line_panic";
        let Some(root) = root_or_skip(test) else {
            return;
        };
        let dir = folder("originals");
        let tally = walk(&root, "3dp", &dir, false);
        let _ = std::fs::remove_dir_all(&dir);
        tell(test, "original", &tally);
    }

    #[test]
    #[ignore = "needs EH3D_CORPUS"]
    fn the_damaged_copies_in_the_folder_make_the_command_line_refuse_or_read_with_a_warning() {
        let test =
            "the_damaged_copies_in_the_folder_make_the_command_line_refuse_or_read_with_a_warning";
        let Some(root) = root_or_skip(test) else {
            return;
        };
        let dir = folder("copies");
        let tally = walk(&root, "rechazo_generados", &dir, true);
        let _ = std::fs::remove_dir_all(&dir);
        tell(test, "damaged", &tally);
    }
}
