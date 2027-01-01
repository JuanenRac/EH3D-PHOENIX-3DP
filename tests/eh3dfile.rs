// =============================================================================
// EH3D-PHOENIX-3DP - tests/eh3dfile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The branch `3dp/` of an `.eh3d` project: what is saved comes back as it was, every other branch (known or not) keeps its bytes, a copy taken from another branch is told as out of date
//! when its source changes, an imported file is kept with a report, and a damaged file is an error and never a crash. Every project here is made up.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use eh3d_container::AtomicOptions;
use eh3d_phoenix_3dp::eh3dfile::{
    self, Contents, FilamentSide, Held, Identity, Kept, Part, BRANCH, PLATE,
};
use eh3d_phoenix_3dp::{cli, eh3dcli};
use eh3d_project::{BranchUpdate, NewProject, OpenOptions, Project, SaveOptions, Writer};
use p3dp_core::mesh::cube;
use p3dp_core::{Limits, Mesh};
use p3dp_formats::{read_mesh, write_mesh, Format};
use p3dp_profiles::{FilamentCatalog, FilamentProfile};
use p3dp_slicer::SliceConfig;

/// A folder of its own for one test.
fn folder(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("eh3dfile_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn stl(size: f64) -> Vec<u8> {
    write_mesh(&cube(size), Format::Stl, "").unwrap()
}

/// The mesh the program reads from the STL of a cube.
fn read_stl(size: f64) -> Mesh {
    read_mesh(&stl(size), Some("cube.stl"), &Limits::default()).unwrap()
}

fn file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn write_branch(path: &Path, branch: &str, entries: &[(&str, &[u8])]) {
    let project = Project::open(path, &OpenOptions::default()).unwrap();
    let mut update = BranchUpdate::new(branch, "1.0", "0.1.0");
    for (rel, bytes) in entries {
        update = update.with_entry(rel, bytes);
    }
    project
        .save_branch(
            &Writer::new(branch, &[branch]),
            update,
            &SaveOptions::default(),
        )
        .unwrap();
}

/// A project with a branch of another program and one this program does not know.
fn foreign(path: &Path) {
    let new = NewProject {
        id: "00000000-0000-4000-8000-000000000032".into(),
        name: "Made up".into(),
        units: "millimetres".into(),
        created: None,
    };
    Project::create(
        path,
        new,
        &OpenOptions::default(),
        &AtomicOptions::default(),
    )
    .unwrap();
    write_branch(
        path,
        "cad",
        &[("box.stl", &stl(8.0)), ("part.step", b"made up")],
    );
    write_branch(path, "x-vendor", &[("blob", b"anything")]);
}

/// Every file of every branch but `3dp`.
fn others(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut project = Project::open(path, &OpenOptions::default()).unwrap();
    let names: Vec<(String, String)> = project
        .branches()
        .filter(|b| b.id != BRANCH)
        .flat_map(|b| b.files.keys().map(|f| (b.id.clone(), f.clone())))
        .collect();
    names
        .into_iter()
        .map(|(b, f)| (format!("{b}/{f}"), project.read_entry(&b, &f).unwrap()))
        .collect()
}

fn part(name: &str, size: f64) -> Part {
    Part {
        name: name.to_string(),
        mesh: cube(size),
        pos: Some([100.5, 60.25]),
        rot_deg: [0.0, 0.0, 33.3],
        scale: [1.0, 1.5, 2.0],
    }
}

fn work() -> Contents {
    let mut settings = SliceConfig::default();
    settings.set("perimeters", "3").unwrap();
    Contents {
        parts: Some(vec![
            part("a #1.stl", 10.0),
            part("b.stl", 12.5),
            part("a #1.stl", 10.0),
        ]),
        settings: Some(settings),
        printer: Some("bambu-lab-a1".into()),
        filament: None,
        program: Some(Held {
            name: "plate.gcode".into(),
            bytes: b"G28\n".to_vec(),
        }),
        ..Contents::default()
    }
}

fn save(path: &Path, contents: &Contents) -> Option<Vec<String>> {
    eh3dfile::save_contents(path, contents, &Identity::default(), &Limits::default()).unwrap()
}

#[test]
fn what_is_saved_comes_back_and_saving_it_again_writes_nothing() {
    let dir = folder("roundtrip");
    let project = dir.join("job.eh3d");
    foreign(&project);
    let kept = others(&project);
    assert!(save(&project, &work()).is_some());
    assert_eq!(others(&project), kept);
    let held = eh3dfile::held(&project, &Limits::default()).unwrap();
    let wanted = work();
    assert_eq!(Some(held.parts.clone()), wanted.parts);
    assert_eq!(held.settings, wanted.settings);
    assert_eq!(held.printer, wanted.printer);
    assert_eq!(held.program.as_deref(), Some("programs/plate.gcode"));
    // the two parts of the same mesh share one file
    let plates = held.files.keys().filter(|n| n.ends_with(".3mf")).count();
    assert_eq!(plates, 2);
    let bytes = fs::read(&project).unwrap();
    assert!(save(&project, &wanted).is_none());
    assert_eq!(fs::read(&project).unwrap(), bytes);

    // keys of a newer version in the files of the project are told, not refused, and saving keeps them
    let mut newer = String::from_utf8(held.files["settings/slice.txt"].clone()).unwrap();
    newer.push_str("of_a_newer_version = 1\n");
    assert!(SliceConfig::from_text(&newer).is_err());
    assert!(SliceConfig::from_project_text("of_a_newer_version = 1\nperimeters = 99\n").is_err());
    let manifest = held.files["3dp.json"].clone();
    let mut entries: Vec<(&str, &[u8])> = held
        .files
        .iter()
        .filter(|(n, _)| !["3dp.json", "settings/slice.txt", "branch.json"].contains(&n.as_str()))
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    entries.push(("3dp.json", &manifest));
    entries.push(("settings/slice.txt", newer.as_bytes()));
    write_branch(&project, BRANCH, &entries);
    let held = eh3dfile::held(&project, &Limits::default()).unwrap();
    assert_eq!(held.settings, wanted.settings);
    assert_eq!((held.notes.len(), held.warnings.len()), (1, 0));
    let mut settings = held.settings.unwrap();
    settings.set("perimeters", "4").unwrap();
    let changed = Contents {
        settings: Some(settings),
        ..Contents::default()
    };
    assert!(save(&project, &changed).is_some());
    let held = eh3dfile::held(&project, &Limits::default()).unwrap();
    let text = String::from_utf8(held.files["settings/slice.txt"].clone()).unwrap();
    assert!(text.contains("perimeters = 4\n") && text.ends_with("of_a_newer_version = 1\n"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_work_that_changed_loses_its_old_g_code_and_keeps_the_rest() {
    let dir = folder("stale");
    let project = dir.join("job.eh3d");
    save(&project, &work());
    let changed = Contents {
        printer: Some("bambu-lab-p1s".into()),
        ..Contents::default()
    };
    assert!(save(&project, &changed).is_some());
    let held = eh3dfile::held(&project, &Limits::default()).unwrap();
    assert!(held.program.is_none());
    assert!(!held.files.keys().any(|n| n.starts_with("programs/")));
    assert_eq!(held.parts.len(), 3);
    assert_eq!(held.printer.as_deref(), Some("bambu-lab-p1s"));
    assert!(eh3dfile::save_contents(
        &project,
        &Contents::default(),
        &Identity::default(),
        &Limits::default()
    )
    .is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_imported_model_is_kept_with_a_report_and_is_the_part_of_the_bed() {
    let dir = folder("import");
    let project = dir.join("job.eh3d");
    let source = file(&dir, "bracket.stl", &stl(15.0));
    let limits = Limits::default();
    let (report, _) =
        eh3dfile::import_file(&project, &source, &Identity::default(), &limits).unwrap();
    assert_eq!(report.source.name, "bracket.stl");
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert_eq!(held.files["origin/bracket.stl"], stl(15.0));
    assert_eq!(
        held.parts,
        vec![Part::loaded("bracket.stl", read_stl(15.0))]
    );
    // the record of the bed refers to the original and writes no second copy
    assert!(!held.files.keys().any(|n| n.ends_with(".3mf")));

    // a program replaces the import: the part stays on the bed
    let program = file(&dir, "bracket.gcode", b"G28\nG1 X10\n");
    eh3dfile::import_file(&project, &program, &Identity::default(), &limits).unwrap();
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert_eq!(held.program.as_deref(), Some("origin/bracket.gcode"));
    assert_eq!(
        held.parts,
        vec![Part::loaded("bracket.stl", read_stl(15.0))]
    );
    assert!(!held.files.contains_key("origin/bracket.stl"));

    for (name, bytes) in [("notes.txt", &b"x"[..]), ("broken.stl", &b"garbage"[..])] {
        let bad = file(&dir, name, bytes);
        let before = fs::read(&project).unwrap();
        assert!(
            eh3dfile::import_file(&project, &bad, &Identity::default(), &limits).is_err(),
            "{name}"
        );
        assert_eq!(fs::read(&project).unwrap(), before);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_second_model_is_added_to_the_bed_and_the_first_stays() {
    let dir = folder("import_two");
    let project = dir.join("job.eh3d");
    let limits = Limits::default();
    for (name, size) in [("first.stl", 15.0), ("second.stl", 7.0)] {
        let source = file(&dir, name, &stl(size));
        eh3dfile::import_file(&project, &source, &Identity::default(), &limits).unwrap();
    }
    let held = eh3dfile::held(&project, &limits).unwrap();
    let names: Vec<&str> = held.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["first.stl", "second.stl"]);
    assert_eq!(held.parts[0].mesh, read_stl(15.0));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_import_whose_plates_and_settings_cannot_be_read_says_so() {
    let dir = folder("metadata");
    let project = dir.join("job.eh3d");
    let limits = Limits::default();
    let model = "<model><resources><object id=\"1\"><mesh><vertices><vertex x=\"0\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"0\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles><triangle v1=\"0\" v2=\"1\" v3=\"2\"/></triangles></mesh></object></resources></model>";
    let mut z = p3dp_formats::zip::Writer::new();
    z.add("3D/3dmodel.model", model.as_bytes()).unwrap();
    z.add("Metadata/project_settings.config", b"{not json")
        .unwrap();
    let source = file(&dir, "part.3mf", &z.finish());
    let (report, _) =
        eh3dfile::import_file(&project, &source, &Identity::default(), &limits).unwrap();
    assert_eq!(report.not_read.len(), 1);
    assert_eq!(report.not_read[0].item, "project_metadata");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_imported_text_stl_with_no_endsolid_is_kept_and_the_report_says_so() {
    let dir = folder("endsolid");
    let project = dir.join("job.eh3d");
    let limits = Limits::default();
    let cut = "solid t\n facet normal 0 0 0\n  outer loop\n   vertex 0 0 0\n   vertex 1 0 0\n   vertex 0 1 0\n  endloop\n endfacet\n";
    let source = file(&dir, "cut.stl", cut.as_bytes());
    let (report, _) =
        eh3dfile::import_file(&project, &source, &Identity::default(), &limits).unwrap();
    assert_eq!(report.not_read.len(), 1);
    assert_eq!(report.not_read[0].item, "missing_endsolid");
    assert_eq!(
        report.not_read[0].reason.as_deref(),
        Some("`endsolid` is missing: the file may be incomplete")
    );
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert_eq!(held.parts.len(), 1);
    assert_eq!(held.files["origin/cut.stl"], cut.as_bytes());
    // the same file with its closing word has nothing to say
    let whole = file(&dir, "whole.stl", format!("{cut}endsolid t\n").as_bytes());
    let other = dir.join("other.eh3d");
    let (report, _) = eh3dfile::import_file(&other, &whole, &Identity::default(), &limits).unwrap();
    assert!(report.not_read.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_model_taken_from_cad_keeps_its_reference_until_the_part_is_gone() {
    let dir = folder("take");
    let project = dir.join("job.eh3d");
    foreign(&project);
    let limits = Limits::default();
    let (target, _) = eh3dfile::take(&project, "cad", "box.stl", &limits).unwrap();
    assert_eq!(target, "taken/cad/box.stl");
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert_eq!(held.parts, vec![Part::loaded("box.stl", read_stl(8.0))]);
    // a file the program cannot read is kept and is no part
    eh3dfile::take(&project, "cad", "part.step", &limits).unwrap();
    assert_eq!(eh3dfile::held(&project, &limits).unwrap().parts.len(), 1);

    // placing the part keeps the reference to its source
    let mut placed = held.parts.clone();
    placed[0].pos = Some([20.0, 20.0]);
    save(
        &project,
        &Contents {
            parts: Some(placed),
            ..Contents::default()
        },
    );
    write_branch(
        &project,
        "cad",
        &[("box.stl", &stl(9.0)), ("part.step", b"made up")],
    );
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert!(
        held.warnings.iter().any(|w| w.starts_with("OUT OF DATE")),
        "{:?}",
        held.warnings
    );
    // with the part gone, its copy and its reference go too
    save(
        &project,
        &Contents {
            parts: Some(vec![part("other.stl", 5.0)]),
            ..Contents::default()
        },
    );
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert!(!held.files.contains_key("taken/cad/box.stl"));
    assert!(eh3dfile::take(&project, "3dp", PLATE, &limits).is_err());
    assert!(eh3dfile::take(&project, "cad", "nothing.stl", &limits).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_record_of_the_bed_that_is_not_valid_is_refused() {
    let dir = folder("badrecord");
    let project = dir.join("job.eh3d");
    save(&project, &work());
    let limits = Limits::default();
    for record in [
        "not json",
        "{}",
        r#"{"parts":[{"file":"plate/gone.3mf","name":"a","pos":null,"rot":[0,0,0],"scale":[1,1,1]}]}"#,
        r#"{"parts":[{"file":"plate/part-01.3mf","name":"a","pos":null,"rot":[0,0,0],"scale":[0,1,1]}]}"#,
        r#"{"parts":[{"file":"plate/part-01.3mf","name":"a","pos":[1e9,0],"rot":[0,0,0],"scale":[1,1,1]}]}"#,
    ] {
        // the files of the branch as they are, whether or not the record can be read
        let mut opened = Project::open(&project, &OpenOptions::default()).unwrap();
        let names: Vec<String> = opened
            .branch(BRANCH)
            .unwrap()
            .files
            .keys()
            .filter(|n| n.as_str() != "branch.json")
            .cloned()
            .collect();
        let mut files: Vec<(String, Vec<u8>)> = names
            .into_iter()
            .map(|n| {
                let bytes = opened.read_entry(BRANCH, &n).unwrap();
                (n, bytes)
            })
            .collect();
        drop(opened);
        for (name, bytes) in &mut files {
            if name == PLATE {
                *bytes = record.as_bytes().to_vec();
            }
        }
        let entries: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        write_branch(&project, BRANCH, &entries);
        assert!(eh3dfile::held(&project, &limits).is_err(), "{record}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_command_saves_lists_opens_and_extracts_and_a_damaged_file_is_an_error() {
    let dir = folder("command");
    let project = dir.join("job.eh3d");
    let model = file(&dir, "cube.stl", &stl(10.0));
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let (p, m) = (text(&project), text(&model));
    let saved = go(&[
        "project",
        "save",
        &p,
        "--model",
        &m,
        "--printer",
        "bambu-lab-a1",
    ]);
    assert_eq!(saved.code, 0, "{}", saved.err);
    assert!(saved.out.contains("was saved"));
    let again = go(&["project", "save", &p, "--printer", "bambu-lab-a1"]);
    assert!(again.out.contains("nothing has changed"), "{}", again.out);
    let list = go(&["project", "list", &p]);
    assert!(list.out.contains("3dp"), "{}", list.out);
    assert!(go(&["project", "list", &p, "--json"])
        .out
        .contains("\"branches\""));
    let opened = go(&["project", "open", &p]);
    assert!(
        opened.out.contains("part cube.stl") && opened.out.contains("printer bambu-lab-a1"),
        "{}",
        opened.out
    );
    let out = text(&dir.join("out"));
    assert_eq!(go(&["project", "extract", &p, "3dp", &out]).code, 0);
    assert_eq!(go(&["project", "extract", &p, "3dp", &out]).code, 2);

    // a settings file with anything else than the keys of the slicer, such as the token of the server, never goes into a project
    let sample = ["abc", "123"].concat();
    let own = file(
        &dir,
        "own.cfg",
        format!("server_token = {sample}\n").as_bytes(),
    );
    let before = fs::read(&project).unwrap();
    let refused = go(&["project", "save", &p, "--settings", &text(&own)]);
    assert_eq!(refused.code, 2);
    assert!(!refused.err.contains(&sample), "{}", refused.err);
    assert_eq!(fs::read(&project).unwrap(), before);

    for words in [
        vec!["project", "save", p.as_str()],
        vec!["project", "save", p.as_str(), "--printer", "ghost"],
        vec!["project", "save", p.as_str(), "--model", "no-such-file.stl"],
        vec!["project", "open", p.as_str(), "--wrong"],
        vec!["project", "take", p.as_str(), "cad"],
    ] {
        assert_eq!(go(&words).code, 2, "{words:?}");
    }
    let junk = text(&file(&dir, "junk.eh3d", b"not a project"));
    assert_eq!(go(&["project", "list", &junk]).code, 2);
    assert_eq!(go(&["project", "open", &junk]).code, 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_start_and_end_gcode_are_kept_in_the_branch_replaced_and_taken_out() {
    let dir = folder("blocks");
    let project = dir.join("job.eh3d");
    let limits = Limits::default();
    save(&project, &work());
    let blocks = Contents {
        start_gcode: Some("G92 E0\nG1 E5\n".into()),
        end_gcode: Some("G28 X Y\n".into()),
        ..Contents::default()
    };
    assert!(save(&project, &blocks).is_some());
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert_eq!(held.blocks.start.as_deref(), Some("G92 E0\nG1 E5\n"));
    assert_eq!(held.blocks.end.as_deref(), Some("G28 X Y\n"));
    assert!(
        held.program.is_none(),
        "the G-code of before was not made with these lines"
    );
    assert_eq!(held.parts.len(), 3);
    assert!(
        save(&project, &blocks).is_none(),
        "the same is not written again"
    );
    // one is taken out with an empty text and the other stays
    let gone = Contents {
        start_gcode: Some(String::new()),
        ..Contents::default()
    };
    assert!(save(&project, &gone).is_some());
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert!(held.blocks.start.is_none() && held.blocks.end.is_some());
    assert!(!held.files.contains_key("blocks/start.gcode"));
    assert!(save(&project, &gone).is_none());
    // what no slice would take does not go in
    let before = fs::read(&project).unwrap();
    for bad in [
        "G4 S1\n".repeat(201),
        "G".repeat(201),
        "G28\u{0}\n".to_string(),
    ] {
        let contents = Contents {
            start_gcode: Some(bad),
            ..Contents::default()
        };
        assert!(
            eh3dfile::save_contents(&project, &contents, &Identity::default(), &limits).is_err()
        );
    }
    assert_eq!(fs::read(&project).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_command_checks_the_temperatures_of_the_gcode_of_a_project() {
    let dir = folder("heat");
    let project = dir.join("job.eh3d");
    let hot = file(&dir, "hot.gcode", b"G28\nM104 S999\n");
    let fine = file(&dir, "fine.gcode", b"G28\nM104 S200\n");
    let end = file(&dir, "end.gcode", b"G28 X Y\n");
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let p = text(&project);
    let saved = go(&["project", "save", &p, "--end-gcode", &text(&end)]);
    assert_eq!(saved.code, 0, "{}", saved.err);
    // no printer is known yet: it is said, and nothing is claimed
    let imported = go(&["project", "import", &p, &text(&hot)]);
    assert!(
        imported.out.contains("temperatures not checked"),
        "{} {}",
        imported.out,
        imported.err
    );
    let opened = go(&["project", "open", &p, "--printer", "bambu-lab-a1"]);
    assert_eq!(opened.code, 1, "{}", opened.err);
    assert!(
        opened.out.contains("line 2: ") && opened.out.contains("M104 S999"),
        "{}",
        opened.out
    );
    assert!(opened.err.contains("past the limits of bambu-lab-a1"));
    assert!(
        opened.out.contains("start G-code none") && opened.out.contains("end G-code 1 line(s)"),
        "{}",
        opened.out
    );
    // with the printer in the project, an import is checked against it
    assert_eq!(
        go(&["project", "save", &p, "--printer", "bambu-lab-a1"]).code,
        0
    );
    let again = go(&["project", "import", &p, &text(&hot)]);
    assert_eq!(again.code, 1, "{} {}", again.out, again.err);
    let good = go(&["project", "import", &p, &text(&fine)]);
    assert!(
        good.out
            .contains("no temperature command goes past the limits of bambu-lab-a1"),
        "{}",
        good.out
    );
    assert_eq!(go(&["project", "open", &p, "--printer", "ghost"]).code, 2);
    let _ = fs::remove_dir_all(&dir);
}

/// A binary G-code file made by hand: no checksum, one block of G-code that is neither compressed nor encoded.
fn binary_gcode(program: &[u8]) -> Vec<u8> {
    let mut f = b"GCDE".to_vec();
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    // block type 1 (G-code), compression 0, size, encoding 0 (plain), data
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&(program.len() as u32).to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(program);
    f
}

#[test]
fn a_binary_g_code_file_is_imported_and_judged_like_a_plain_program() {
    let dir = folder("bgcode");
    let p = text(&dir.join("work.eh3d"));
    let hot = file(&dir, "hot.bgcode", &binary_gcode(b"G28\nM104 S999\n"));
    let go = |a: &[&str]| cli::run(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None);
    assert_eq!(
        go(&["project", "save", &p, "--printer", "bambu-lab-a1"]).code,
        0
    );
    let r = go(&["project", "import", &p, &text(&hot)]);
    assert_eq!(r.code, 1, "{} {}", r.out, r.err);
    assert!(r.out.contains("2 line(s)"), "{}", r.out);
    let catalog = p3dp_profiles::Catalog::builtin().unwrap();
    let a1 = catalog.find("bambu-lab-a1");
    let review = eh3dfile::review("x.bgcode", &binary_gcode(b"M104 S999\n"), a1);
    assert!(matches!(
        review.heat,
        eh3dfile::Heat::Checked { ref violations, .. } if violations.len() == 1
    ));
    // a file cut short is refused and the project keeps what it had
    let mut cut = binary_gcode(b"G28\n");
    cut.truncate(cut.len() - 2);
    let cut = file(&dir, "cut.bgcode", &cut);
    let before = fs::read(&p).unwrap();
    assert_ne!(go(&["project", "import", &p, &text(&cut)]).code, 0);
    assert_eq!(fs::read(&p).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_program_that_is_not_text_is_not_said_to_be_checked() {
    let catalog = p3dp_profiles::Catalog::builtin().unwrap();
    let a1 = catalog.find("bambu-lab-a1");
    let binary = eh3dfile::review("x.gcode", b"GCDE\x01\x00\x00\x00", a1);
    assert_eq!(binary.heat, eh3dfile::Heat::NotText);
    let resin = catalog.find("elegoo-mars-4");
    assert_eq!(
        eh3dfile::review("x.gcode", b"M104 S999\n", resin).heat,
        eh3dfile::Heat::NoPrinter
    );
    let r = eh3dfile::review("x.gcode", b"G28\nM104 S999\n", a1);
    assert_eq!(r.lines, 2);
    assert!(
        matches!(r.heat, eh3dfile::Heat::Checked { ref violations, .. } if violations.len() == 1)
    );
}

#[test]
fn strict_fails_when_the_temperatures_of_a_program_were_not_checked() {
    let dir = folder("strict");
    let project = dir.join("w.eh3d");
    let program = file(&dir, "p.gcode", b"G28\n");
    let words = |extra: &[&str]| {
        let mut args = vec![
            "import".to_string(),
            project.display().to_string(),
            program.display().to_string(),
        ];
        args.extend(extra.iter().map(ToString::to_string));
        eh3d_phoenix_3dp::eh3dcli::run(&args, &p3dp_core::Limits::default())
    };
    assert!(!words(&[]).err.contains("--strict"));
    let strict = words(&["--strict"]);
    assert_eq!(strict.code, 1, "{}", strict.err);
    assert!(strict.err.contains("not checked"));
}

#[test]
fn the_feed_rates_of_a_program_are_judged_against_the_top_speed_of_the_printer() {
    let catalog = p3dp_profiles::Catalog::builtin().unwrap();
    let a1 = catalog.find("bambu-lab-a1");
    let fast = b"G28\nG1 X10 F6000\nG1 X20 F60000\nSET_VELOCITY_LIMIT VELOCITY=800\n";
    let r = eh3dfile::review("x.gcode", fast, a1);
    match r.speeds {
        eh3dfile::Speeds::Checked {
            ref printer,
            max_mm_s,
            ref violations,
        } => {
            assert_eq!(printer, "bambu-lab-a1");
            assert_eq!(max_mm_s, 500.0);
            let lines: Vec<usize> = violations.iter().map(|v| v.line).collect();
            assert_eq!(lines, [3, 4]);
        }
        ref other => panic!("{other:?}"),
    }
    // nothing is judged without a printer, for a file that is not text or for a printer without limits
    assert_eq!(
        eh3dfile::review("x.gcode", fast, None).speeds,
        eh3dfile::Speeds::NotChecked
    );
    assert_eq!(
        eh3dfile::review("x.gcode", b"GCDE\x01\x00\x00\x00", a1).speeds,
        eh3dfile::Speeds::NotChecked
    );
    let resin = catalog.find("elegoo-mars-4");
    assert_eq!(
        eh3dfile::review("x.gcode", fast, resin).speeds,
        eh3dfile::Speeds::NotChecked
    );
    // a maker that states no top speed: said, and nothing judged
    let prusa = catalog.find("prusa-mk4s");
    assert_eq!(
        eh3dfile::review("x.gcode", fast, prusa).speeds,
        eh3dfile::Speeds::NoTopSpeed {
            printer: "prusa-mk4s".to_string()
        }
    );
}

#[test]
fn the_accelerations_of_a_program_are_judged_against_the_limit_of_the_printer() {
    let catalog = p3dp_profiles::Catalog::builtin().unwrap();
    let a1 = catalog.find("bambu-lab-a1");
    let max = p3dp_profiles::motion_limits("bambu-lab-a1")
        .unwrap()
        .max_acceleration_mm_s2
        .expect("the maker states an acceleration for the A1");
    let quick = format!(
        "G28\nM204 S{max}\nM204 P{}\nSET_VELOCITY_LIMIT ACCEL={}\n",
        max + 1.0,
        max * 2.0
    );
    let r = eh3dfile::review("x.gcode", quick.as_bytes(), a1);
    match r.accels {
        eh3dfile::Accels::Checked {
            ref printer,
            max_mm_s2,
            ref violations,
        } => {
            assert_eq!(printer, "bambu-lab-a1");
            assert_eq!(max_mm_s2, max);
            let lines: Vec<usize> = violations.iter().map(|v| v.line).collect();
            assert_eq!(lines, [3, 4]);
        }
        ref other => panic!("{other:?}"),
    }
    // nothing is judged without a printer, for a file that is not text or for a printer without limits
    assert_eq!(
        eh3dfile::review("x.gcode", quick.as_bytes(), None).accels,
        eh3dfile::Accels::NotChecked
    );
    assert_eq!(
        eh3dfile::review("x.gcode", b"GCDE\x01\x00\x00\x00", a1).accels,
        eh3dfile::Accels::NotChecked
    );
    let resin = catalog.find("elegoo-mars-4");
    assert_eq!(
        eh3dfile::review("x.gcode", quick.as_bytes(), resin).accels,
        eh3dfile::Accels::NotChecked
    );
    let prusa = catalog.find("prusa-mk4s");
    assert_eq!(
        eh3dfile::review("x.gcode", quick.as_bytes(), prusa).accels,
        eh3dfile::Accels::NoLimit {
            printer: "prusa-mk4s".to_string()
        }
    );
}

#[test]
fn the_command_checks_the_accelerations_of_the_gcode_of_a_project() {
    let dir = folder("accel");
    let project = dir.join("job.eh3d");
    let max = p3dp_profiles::motion_limits("bambu-lab-a1")
        .unwrap()
        .max_acceleration_mm_s2
        .expect("the maker states an acceleration for the A1");
    let quick = file(
        &dir,
        "quick.gcode",
        format!("G28\nM204 S{}\n", max * 3.0).as_bytes(),
    );
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let p = text(&project);
    assert_eq!(
        go(&["project", "save", &p, "--printer", "bambu-lab-a1"]).code,
        0
    );
    let said = go(&["project", "import", &p, &text(&quick)]);
    assert_eq!(said.code, 1, "{} {}", said.out, said.err);
    assert!(said.out.contains("line 2: "), "{}", said.out);
    assert!(
        said.err
            .contains(&format!("ask for more than the {max} mm/s2")),
        "{}",
        said.err
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_command_checks_the_feed_rates_of_the_gcode_of_a_project() {
    let dir = folder("speed");
    let project = dir.join("job.eh3d");
    let fast = file(&dir, "fast.gcode", b"G28\nG1 X10 F60000\n");
    let fine = file(&dir, "fine.gcode", b"G28\nG1 X10 F6000\n");
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let p = text(&project);
    assert_eq!(
        go(&["project", "save", &p, "--printer", "bambu-lab-a1"]).code,
        0
    );
    let slow = go(&["project", "import", &p, &text(&fine)]);
    assert_eq!(slow.code, 0, "{} {}", slow.out, slow.err);
    assert!(
        slow.out
            .contains("no feed rate goes past the 500 mm/s the maker states for bambu-lab-a1"),
        "{}",
        slow.out
    );
    let quick = go(&["project", "import", &p, &text(&fast)]);
    assert_eq!(quick.code, 1, "{} {}", quick.out, quick.err);
    assert!(quick.out.contains("line 2: ") && quick.out.contains("G1 X10 F60000"));
    assert!(quick
        .err
        .contains("go faster than the 500 mm/s the maker states for bambu-lab-a1"));
    // the same program, looked at again by `open`
    let again = go(&["project", "open", &p]);
    assert_eq!(again.code, 1, "{} {}", again.out, again.err);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_printer_profile_of_a_project_is_kept_and_only_ever_lowers_the_limits() {
    let dir = folder("profile");
    let project = dir.join("job.eh3d");
    let limits = Limits::default();
    let catalog = p3dp_profiles::suite_overlay().unwrap().catalog;
    let own = catalog.find("bambu-lab-a1").unwrap().clone();
    let mut mine = own.clone();
    let l = own.limits.unwrap();
    mine.limits = Some(p3dp_core::TempLimits {
        nozzle_c: 230.0,
        bed_c: l.bed_c + 40.0,
        chamber_c: l.chamber_c,
    });
    mine.limit_source = p3dp_profiles::LimitSource::Owner;
    mine.verified = false;
    let profile = file(&dir, "mine.printer", mine.to_text().as_bytes());
    let hot = file(
        &dir,
        "hot.gcode",
        format!("G28\nM104 S250\nM140 S{}\n", l.bed_c + 30.0).as_bytes(),
    );
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let p = text(&project);
    let saved = go(&["project", "save", &p, "--printer-file", &text(&profile)]);
    assert_eq!(saved.code, 0, "{}", saved.err);
    let held = eh3dfile::held(&project, &limits).unwrap();
    assert_eq!(held.profile.as_ref(), Some(&mine));
    // the printer of the project is the one of the profile
    assert_eq!(held.printer.as_deref(), Some("bambu-lab-a1"));
    let looked = go(&["project", "import", &p, &text(&hot)]);
    assert_eq!(looked.code, 1, "{} {}", looked.out, looked.err);
    // 250 C is fine for the printer and not for the profile; the higher bed of the profile is not followed
    assert!(looked
        .out
        .contains("the profile of the project lowers: nozzle_max_c 230"));
    assert!(looked.err.contains("bed_max_c") && looked.err.contains("not followed"));
    assert!(looked.out.contains("M104 S250"), "{}", looked.out);
    assert!(looked.out.contains("M140 S"), "{}", looked.out);
    // a profile that is not one is refused and nothing is written
    let before = fs::read(&project).unwrap();
    let junk = file(&dir, "junk.printer", b"id = x\nnozzle_max_c = 999\n");
    assert_eq!(
        go(&["project", "save", &p, "--printer-file", &text(&junk)]).code,
        2
    );
    assert_eq!(fs::read(&project).unwrap(), before);
    // an empty file takes it out
    let empty = file(&dir, "empty.printer", b"");
    assert_eq!(
        go(&["project", "save", &p, "--printer-file", &text(&empty)]).code,
        0
    );
    assert!(eh3dfile::held(&project, &limits).unwrap().profile.is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_command_lists_the_layers_and_tells_what_leaves_the_bed_or_acts_on_the_machine() {
    let dir = folder("layers");
    let project = dir.join("job.eh3d");
    let program = file(
        &dir,
        "moves.gcode",
        b"G28\nM211 S0\nM83\nG1 Z0.2\nG1 X10 Y10\nG1 X20 E1\nG1 Z0.4\nG1 X999 E1\n",
    );
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let p = text(&project);
    assert_eq!(
        go(&[
            "project",
            "save",
            &p,
            "--printer",
            "bambu-lab-a1",
            "--gcode",
            &text(&program)
        ])
        .code,
        0
    );
    let opened = go(&["project", "open", &p]);
    assert_eq!(opened.code, 1, "{}", opened.err);
    assert!(opened
        .out
        .contains("line 8: X999.000 is outside the build volume"));
    assert!(opened
        .out
        .contains("turns off or raises a protection (M211 S0)"));
    assert!(opened.err.contains("leave the build volume"));
    let layers = go(&["project", "layers", &p]);
    assert_eq!(layers.code, 1, "{}", layers.err);
    assert!(layers.out.contains("2 layer(s)"), "{}", layers.out);
    assert!(layers.out.contains("layer 2: z 0.400 mm"));
    let one = go(&["project", "layers", &p, "--layer", "1"]);
    assert!(one.out.contains("layer 1:") && !one.out.contains("layer 2:"));
    assert_eq!(go(&["project", "layers", &p, "--layer", "3"]).code, 2);
    assert_eq!(go(&["project", "layers", &p, "--layer", "x"]).code, 2);
    // the same for a loose file against a printer
    let checked = go(&["check-profile", "bambu-lab-a1", "--gcode", &text(&program)]);
    assert_eq!(checked.code, 1, "{}", checked.out);
    assert!(checked.out.contains("is outside the build volume"));
    assert!(checked.err.contains("act on the machine itself"));
    let _ = fs::remove_dir_all(&dir);
}

const ABSURD_FILAMENT: &[u8] = b"G28\nM83\nG1 X10 E0.4 F1200\nG1 E-900 F2400\nM600\nG1 X20 E0.4\n";
const PLAIN_FILAMENT: &[u8] = b"G28\nM83\nG1 X10 E0.4 F1200\nG1 E-1 F2400\nM600\nG1 X20 E0.4\n";

#[test]
fn the_review_of_a_program_tells_the_filament_and_the_pauses() {
    let catalog = p3dp_profiles::Catalog::builtin().unwrap();
    let a1 = catalog.find("bambu-lab-a1");
    let r = eh3dfile::review("x.gcode", ABSURD_FILAMENT, a1);
    assert_eq!(r.filament.len(), 1);
    assert_eq!(r.filament[0].line, 4);
    assert_eq!(r.pauses.len(), 1);
    assert_eq!(r.pauses[0].line, 5);
    // it needs no printer: the lengths are of common sense, not of a maker
    let free = eh3dfile::review("x.gcode", ABSURD_FILAMENT, None);
    assert_eq!(free.filament, r.filament);
    assert_eq!(free.pauses, r.pauses);
    // a file that is not text is not read
    let binary = eh3dfile::review("x.gcode", b"GCDE\x01\x00\x00\x00G1 E-900\x00", a1);
    assert!(binary.filament.is_empty() && binary.pauses.is_empty());
    // a plain program has no fault, and its pause is only told
    let fine = eh3dfile::review("x.gcode", PLAIN_FILAMENT, a1);
    assert!(fine.filament.is_empty());
    assert_eq!(fine.pauses.len(), 1);
}

#[test]
fn the_command_checks_the_filament_of_the_gcode_of_a_project() {
    let dir = folder("filament");
    let project = dir.join("job.eh3d");
    let absurd = file(&dir, "absurd.gcode", ABSURD_FILAMENT);
    let plain = file(&dir, "plain.gcode", PLAIN_FILAMENT);
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let p = text(&project);
    assert_eq!(
        go(&["project", "save", &p, "--printer", "bambu-lab-a1"]).code,
        0
    );
    let fine = go(&["project", "import", &p, &text(&plain)]);
    assert_eq!(fine.code, 0, "{} {}", fine.out, fine.err);
    assert!(
        fine.out
            .contains("line 5: the print stops and waits for a person (M600)"),
        "{}",
        fine.out
    );
    let bad = go(&["project", "import", &p, &text(&absurd)]);
    assert_eq!(bad.code, 1, "{} {}", bad.out, bad.err);
    assert!(
        bad.out.contains("line 4: a move pulls back 900.0 mm"),
        "{}",
        bad.out
    );
    assert!(
        bad.err
            .contains("1 line(s) of the program push or pull an absurd length of filament"),
        "{}",
        bad.err
    );
    // the same program, looked at again by `open`
    let again = go(&["project", "open", &p]);
    assert_eq!(again.code, 1, "{} {}", again.out, again.err);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_profile_tells_the_filament_and_the_pauses_of_a_program() {
    let dir = folder("filament_check");
    let absurd = file(&dir, "absurd.gcode", ABSURD_FILAMENT);
    let plain = file(&dir, "plain.gcode", PLAIN_FILAMENT);
    let go = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
        cli::run(&args, None)
    };
    let ok = go(&["check-profile", "bambu-lab-a1", "--gcode", &text(&plain)]);
    assert_eq!(ok.code, 0, "{} {}", ok.out, ok.err);
    assert!(ok.out.contains("waits for a person (M600)"), "{}", ok.out);
    let bad = go(&["check-profile", "bambu-lab-a1", "--gcode", &text(&absurd)]);
    assert_eq!(bad.code, 1, "{} {}", bad.out, bad.err);
    assert!(bad.out.contains("line 4: a move pulls back 900.0 mm"));
    assert!(bad
        .err
        .contains("1 line(s) push or pull an absurd length of filament"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn own_profiles_of_filament_and_process_come_back_and_a_bad_one_writes_nothing() {
    let dir = folder("own_profiles");
    let path = dir.join("p.eh3d");
    let limits = Limits::default();
    let mut own = FilamentCatalog::builtin()
        .unwrap()
        .find("generic-pla")
        .unwrap()
        .clone();
    own.id = "mine/my-pla".to_string();
    let contents = Contents {
        filament: Some(own.id.clone()),
        filament_profile: Some(own.to_text()),
        process_profile: Some(SliceConfig::default().to_text()),
        ..Contents::default()
    };
    let bad = Contents {
        process_profile: Some("layer_height_mm = nonsense".to_string()),
        ..contents.clone()
    };
    assert!(eh3dfile::save_contents(&path, &bad, &Identity::default(), &limits).is_err());
    assert!(!path.exists());
    eh3dfile::save_contents(&path, &contents, &Identity::default(), &limits)
        .unwrap()
        .unwrap();
    let held = eh3dfile::held(&path, &limits).unwrap();
    assert!(held.warnings.is_empty(), "{:?}", held.warnings);
    assert_eq!(held.filament_profile.as_ref().unwrap().id, "mine/my-pla");
    assert_eq!(held.process_profile_text, contents.process_profile);
    // the same again writes nothing
    let again = eh3dfile::save_contents(&path, &contents, &Identity::default(), &limits).unwrap();
    assert!(again.is_none());
    // an empty text takes a profile out
    let out = Contents {
        filament_profile: Some(String::new()),
        process_profile: Some(String::new()),
        ..Contents::default()
    };
    eh3dfile::save_contents(&path, &out, &Identity::default(), &limits)
        .unwrap()
        .unwrap();
    let held = eh3dfile::held(&path, &limits).unwrap();
    assert!(held.filament_profile.is_none() && held.process_profile_text.is_none());
}

/// The generic PLA of the database under another identifier, `more` degrees hotter.
fn own_pla(more: f64) -> FilamentProfile {
    let mut own = FilamentCatalog::builtin()
        .unwrap()
        .find("generic-pla")
        .unwrap()
        .clone();
    own.id = "mine/pla".to_string();
    own.nozzle_c.highest += more;
    own.nozzle_c.best += more;
    own
}

/// A project with one part, its printer, its G-code and its own profile of the filament.
fn with_own_pla(path: &Path, own: &FilamentProfile) {
    let contents = Contents {
        parts: Some(vec![Part::loaded("cube.stl", cube(10.0))]),
        printer: Some("bambu-lab-a1".into()),
        filament: Some(own.id.clone()),
        filament_profile: Some(own.to_text()),
        program: Some(Held {
            name: "plate.gcode".into(),
            bytes: b"G28\n".to_vec(),
        }),
        ..Contents::default()
    };
    save(path, &contents).unwrap();
}

fn open_with(
    path: &Path,
    more: &[&str],
    answer: Option<&str>,
) -> (eh3d_phoenix_3dp::eh3dcli::Done, usize) {
    let mut args = vec!["open".to_string(), text(path)];
    args.extend(more.iter().map(ToString::to_string));
    let asked = Cell::new(0);
    let ask = |_: &str| {
        asked.set(asked.get() + 1);
        answer.map(ToString::to_string)
    };
    let done = eh3dcli::run_asking(&args, &Limits::default(), Some(&ask));
    (done, asked.get())
}

fn kept_word(path: &Path) -> Option<String> {
    let held = eh3dfile::held(path, &Limits::default()).unwrap();
    held.filament_choice
        .map(|c| c.lines().next().unwrap_or_default().to_string())
}

#[test]
fn the_answer_to_the_question_is_kept_and_asked_again_only_when_the_values_change() {
    let dir = folder("choice_asked");
    let path = dir.join("job.eh3d");
    with_own_pla(&path, &own_pla(2.0));
    assert_eq!(kept_word(&path), None);
    // an answer that is not understood and no answer at all take the database and keep nothing
    for answer in [Some("perhaps\n"), None] {
        let (done, asked) = open_with(&path, &[], answer);
        assert_eq!(asked, 1);
        assert!(
            done.out.contains("filament used: the one of the database"),
            "{}",
            done.out
        );
        assert_eq!(kept_word(&path), None);
    }
    let (done, asked) = open_with(&path, &[], Some("y\n"));
    assert_eq!(asked, 1);
    assert!(
        done.out.contains("the choice is kept in the project"),
        "{}",
        done.out
    );
    assert_eq!(kept_word(&path).as_deref(), Some("project"));
    // the G-code of the work stays
    assert!(eh3dfile::held(&path, &Limits::default())
        .unwrap()
        .program
        .is_some());
    let bytes = fs::read(&path).unwrap();
    let (done, asked) = open_with(&path, &[], Some("n\n"));
    assert_eq!(asked, 0);
    assert!(
        done.out
            .contains("filament used: the one of the project (the choice the project keeps)"),
        "{}",
        done.out
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    // saving other things keeps it
    let mut settings = SliceConfig::default();
    settings.set("perimeters", "3").unwrap();
    save(
        &path,
        &Contents {
            settings: Some(settings),
            ..Contents::default()
        },
    );
    assert_eq!(kept_word(&path).as_deref(), Some("project"));
    // other values: asked again
    let changed = own_pla(3.0);
    save(
        &path,
        &Contents {
            filament_profile: Some(changed.to_text()),
            ..Contents::default()
        },
    );
    let (done, asked) = open_with(&path, &[], Some("\n"));
    assert_eq!(asked, 1);
    assert!(done.out.contains("the values changed"), "{}", done.out);
    assert_eq!(kept_word(&path).as_deref(), Some("database"));
    assert_eq!(open_with(&path, &[], None).1, 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn filament_choice_says_which_one_and_no_ask_keeps_nothing() {
    let dir = folder("choice_flag");
    let path = dir.join("job.eh3d");
    with_own_pla(&path, &own_pla(2.0));
    let (done, asked) = open_with(&path, &["--no-ask"], Some("y\n"));
    assert_eq!(asked, 0);
    assert!(
        done.err.contains("the one of the database is used"),
        "{}",
        done.err
    );
    assert_eq!(kept_word(&path), None);
    for word in ["project", "database"] {
        let (done, asked) = open_with(&path, &["--filament-choice", word], None);
        assert_eq!(asked, 0);
        assert!(
            done.out
                .contains(&format!("filament used: the one of the {word}")),
            "{}",
            done.out
        );
        assert_eq!(kept_word(&path).as_deref(), Some(word));
    }
    let (done, _) = open_with(&path, &["--filament-choice", "both"], None);
    assert_eq!(done.code, 2);
    assert!(
        done.err.contains("it is database or project"),
        "{}",
        done.err
    );
    // a choice is not written for a filament the project does not carry
    let other = dir.join("other.eh3d");
    with_own_pla(&other, &own_pla(4.0));
    let catalog = FilamentCatalog::builtin().unwrap();
    let clash = eh3dfile::filament_clash(&catalog, &own_pla(2.0)).unwrap();
    let kept = eh3dfile::keep_choice(
        &other,
        &clash,
        FilamentSide::Project,
        false,
        &Limits::default(),
    );
    assert_eq!(kept.unwrap(), Kept::NotHere);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn slice_takes_a_project_and_the_filament_chosen_in_it() {
    let dir = folder("slice_project");
    let path = dir.join("job.eh3d");
    let own = own_pla(2.0);
    with_own_pla(&path, &own);
    let database = own_pla(0.0).nozzle_c.best;
    let settings = dir.join("used.txt");
    let slice = |more: &[&str], answer: Option<&str>| {
        let mut args = vec!["slice".to_string(), text(&path)];
        args.extend([
            "--save-settings".to_string(),
            text(&settings),
            "--force".to_string(),
        ]);
        args.extend(more.iter().map(ToString::to_string));
        let ask = |_: &str| answer.map(ToString::to_string);
        cli::run_asking(&args, Some("en"), Some(&ask))
    };
    let nozzle = || {
        SliceConfig::from_text(&fs::read_to_string(&settings).unwrap())
            .unwrap()
            .nozzle_c
    };
    let done = slice(&["--no-ask"], Some("y\n"));
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert!(
        done.err.contains("the one of the database is used"),
        "{}",
        done.err
    );
    assert!(done.out.contains("for Bambu Lab"), "{}", done.out);
    assert_eq!(nozzle(), database);
    assert_eq!(kept_word(&path), None);

    let done = slice(&[], Some("y\n"));
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert!(
        done.out.contains("filament used: the one of the project"),
        "{}",
        done.out
    );
    assert_eq!(nozzle(), own.nozzle_c.best);
    assert_eq!(kept_word(&path).as_deref(), Some("project"));
    // kept: not asked again
    let done = slice(&["--no-ask"], None);
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert_eq!(nozzle(), own.nozzle_c.best);

    let done = slice(&["--filament-choice", "database"], None);
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert_eq!(nozzle(), database);
    assert_eq!(kept_word(&path).as_deref(), Some("database"));
    // a filament that is named wins over the project's
    let done = slice(&["--filament", "generic-petg"], None);
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert!(!done.out.contains("filament used:"), "{}", done.out);

    for more in [
        &["--filament", "generic-pla", "--filament-choice", "project"][..],
        &["--copies", "2"][..],
        &["--filament-choice", "both"][..],
    ] {
        assert_eq!(slice(more, None).code, 2, "{more:?}");
    }
    let model = file(&dir, "cube.stl", &stl(10.0));
    let args = [
        "slice",
        &text(&model),
        "--printer",
        "bambu-lab-a1",
        "--no-ask",
    ]
    .map(String::from);
    assert_eq!(cli::run(&args, Some("en")).code, 2);
    // a project with nothing on the bed is refused
    let empty = dir.join("empty.eh3d");
    save(
        &empty,
        &Contents {
            printer: Some("bambu-lab-a1".into()),
            ..Contents::default()
        },
    );
    let args = ["slice", &text(&empty)].map(String::from);
    let done = cli::run(&args, Some("en"));
    assert_eq!(done.code, 1);
    assert!(done.err.contains("no parts to slice"), "{}", done.err);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn slice_uses_the_process_and_the_g_code_of_a_project_and_says_what_changes() {
    let dir = folder("slice_extras");
    let path = dir.join("job.eh3d");
    let mut contents = work();
    contents.start_gcode = Some("G92 E0\n".into());
    contents.process_profile = Some("perimeters = 6\n".into());
    save(&path, &contents);
    let settings = dir.join("used.txt");
    let slice = |more: &[&str]| {
        let mut args = vec!["slice".to_string(), text(&path)];
        args.extend([
            "--save-settings".to_string(),
            text(&settings),
            "--force".to_string(),
            "--no-ask".to_string(),
        ]);
        args.extend(more.iter().map(ToString::to_string));
        cli::run(&args, Some("en"))
    };
    let walls = || {
        SliceConfig::from_text(&fs::read_to_string(&settings).unwrap())
            .unwrap()
            .perimeters
    };
    let done = slice(&[]);
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert!(done.err.contains("perimeters:"), "{}", done.err);
    assert!(done.err.contains("+ G92 E0"), "{}", done.err);
    assert_eq!(walls(), 6);
    // your own flag goes over the profile
    let done = slice(&["--set", "perimeters=3"]);
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert_eq!(walls(), 3);
    let done = slice(&["--no-project-extras"]);
    assert_eq!(done.code, 0, "{} {}", done.out, done.err);
    assert!(!done.err.contains("G92 E0"), "{}", done.err);
    assert_ne!(walls(), 6);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_filament_of_a_project_with_the_name_of_one_of_the_database_and_other_values_is_a_choice() {
    use eh3dfile::{filament_clash, filament_differences, filament_twin};
    let catalog = FilamentCatalog::builtin().unwrap();
    let known = catalog.profiles[0].clone();
    // the same values are no choice, even under another identifier
    let mut own = known.clone();
    assert!(filament_clash(&catalog, &own).is_none());
    own.id = "mine/copy".into();
    assert!(filament_clash(&catalog, &own).is_none());
    // the same name (any case) under another identifier, with another temperature
    own.name = known.name.to_uppercase();
    own.nozzle_c.best = own.nozzle_c.highest;
    own.nozzle_c.highest += 5.0;
    let clash = filament_clash(&catalog, &own).unwrap();
    assert_eq!(clash.known.id, known.id);
    let keys: Vec<&str> = clash.differences.iter().map(|d| d.key.as_str()).collect();
    assert!(
        keys.contains(&"nozzle_c") && !keys.contains(&"id"),
        "{keys:?}"
    );
    assert!(filament_differences(&known, &known).is_empty());
    // a name the database does not have stands for nothing
    own.name = "My own filament of the shed".into();
    assert!(filament_twin(&catalog, &own).is_none());
}
