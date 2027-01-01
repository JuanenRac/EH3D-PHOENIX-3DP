// =============================================================================
// EH3D-PHOENIX-3DP - src/package.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! From a sliced plan to the `.gcode.3mf` package of a printer of the Bambu family: the facts of the print, a picture of the plate drawn from the plan, and the G-code exactly as
//! it was sliced. The container is `p3dp_formats::gcode3mf`; no printer has been given one of these packages.

use crate::i18n::{Lang, Msg};
use p3dp_core::Dialect;
use p3dp_formats::gcode3mf::{self, Plate, PlateFilament, SUFFIX};
use p3dp_formats::png_write::encode_rgba;
use p3dp_gcode::requires_package;
use p3dp_slicer::Plan;
use std::path::Path;

/// The side of the picture of the plate and of the small one, in pixels.
pub const PICTURE_SIDE: u32 = 256;
pub const SMALL_SIDE: u32 = 128;

/// What the name of a file to write asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A loose G-code file.
    Loose,
    /// A `.gcode.3mf` package.
    Package,
    /// A `.3mf` name that is not a package of G-code: writing text into it would make a file nothing opens.
    Other3mf,
}

/// What the name of a file to write asks for.
pub fn target_of(path: &str) -> Target {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(SUFFIX) {
        Target::Package
    } else if lower.ends_with(".3mf") {
        Target::Other3mf
    } else {
        Target::Loose
    }
}

/// Whether a printer of this dialect takes the package.
pub fn takes_package(dialect: Dialect) -> bool {
    requires_package(dialect)
}

/// What to write for a file of this name: a loose G-code file, or the package for a name ending in `.gcode.3mf`. The second value is what the person is told about it. A package
/// for a printer that does not take one, and a `.3mf` name that is not a package, are refused.
pub fn file_for(
    path: &str,
    plan: &Plan,
    gcode: &str,
    facts: &Facts,
    lang: Lang,
) -> Result<(Vec<u8>, Option<Msg>), String> {
    let dialect = plan.machine.dialect;
    match target_of(path) {
        Target::Other3mf => Err(Msg::OutOther3mf.tr(lang).to_string()),
        Target::Package if !takes_package(dialect) => Err(Msg::OutNotBambu.tr(lang).to_string()),
        Target::Package => Ok((build(plan, gcode, facts)?, Some(Msg::PackageNotTried))),
        Target::Loose => Ok((
            gcode.as_bytes().to_vec(),
            takes_package(dialect).then_some(Msg::PackageLoose),
        )),
    }
}

/// Writes a file so that it is whole or not there: a temporary file beside it, then its name.
pub fn write_whole(path: impl AsRef<Path>, bytes: &[u8]) -> Result<(), String> {
    let path = path.as_ref();
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".tmp-{}", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    // a file that only its owner may read stays so
    #[cfg(unix)]
    if let Ok(old) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, old.permissions());
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

/// Changes a text file and writes it whole. Only a file that is not there counts as empty: one that cannot be read now (held by another program, or not UTF-8) is left as it is.
pub fn rewrite_text(path: &Path, change: impl FnOnce(&str) -> String) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    write_whole(path, change(&text).as_bytes())
}

/// A picture of the plate seen from above: the lines of every layer, brighter the higher they are, on the bed of the printer. RGBA, `side` by `side`.
pub fn draw_plate(plan: &Plan, side: u32) -> Vec<u8> {
    let side_px = side.max(1) as usize;
    let mut out = vec![0u8; side_px * side_px * 4];
    for px in out.chunks_mut(4) {
        px.copy_from_slice(&[24, 24, 28, 255]);
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in plan
        .layers
        .iter()
        .flat_map(|l| &l.paths)
        .flat_map(|p| &p.points)
    {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    if !lo.iter().chain(hi.iter()).all(|v| v.is_finite()) {
        return out;
    }
    // the print fills the picture with a small border, keeping its proportions
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-3);
    let scale = (side_px as f64 * 0.9) / span;
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let half = side_px as f64 / 2.0;
    let top = plan.height_mm().max(1e-3);
    let last = side_px as f64 - 1.0;
    for layer in &plan.layers {
        let light = 0.35 + 0.65 * (layer.z_mm / top).clamp(0.0, 1.0);
        let colour = [
            (255.0 * light) as u8,
            (190.0 * light) as u8,
            (40.0 * light) as u8,
        ];
        for path in &layer.paths {
            let closing = path.closed.then(|| path.points.first()).flatten();
            let mut points = path.points.iter().chain(closing);
            let Some(mut from) = points.next() else {
                continue;
            };
            for to in points {
                // y grows upwards on the bed and downwards in a picture
                let at = |p: &[f64; 2]| {
                    [
                        half + (p[0] - middle[0]) * scale,
                        half - (p[1] - middle[1]) * scale,
                    ]
                };
                let (a, b) = (at(from), at(to));
                let steps = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil().max(1.0) as usize;
                for i in 0..=steps {
                    let t = i as f64 / steps as f64;
                    let x = (a[0] + (b[0] - a[0]) * t).clamp(0.0, last) as usize;
                    let y = (a[1] + (b[1] - a[1]) * t).clamp(0.0, last) as usize;
                    let i = (y * side_px + x) * 4;
                    out[i..i + 3].copy_from_slice(&colour);
                }
                from = to;
            }
        }
    }
    out
}

/// What the package says of the print besides its G-code.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts<'a> {
    pub title: &'a str,
    /// The family of the plastic (`PLA`), empty when no filament was chosen.
    pub material: &'a str,
    pub density_g_cm3: f64,
    /// The tools of a print with several materials. Empty for one material.
    pub tools: &'a [ToolFact<'a>],
}

/// What the package says of one tool: its family, its colour and the density of its plastic.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolFact<'a> {
    pub slot: u8,
    pub kind: &'a str,
    pub colour_rgb: u32,
    pub density_g_cm3: f64,
}

/// The filaments of the plate: every tool that lays down plastic, with its length and weight. A tool the plan uses that the facts do not know is told with the plastic of the
/// facts as a whole, so no plastic is left out of the list.
pub fn plate_filaments<'a>(plan: &Plan, facts: &'a Facts<'a>) -> Vec<PlateFilament<'a>> {
    if facts.tools.is_empty() {
        return Vec::new();
    }
    let area = plan.config.filament_area_mm2();
    plan.tool_volumes_mm3()
        .into_iter()
        .filter(|(_, v)| *v > 0.0)
        .map(|(slot, v)| {
            let tool = facts.tools.iter().find(|t| t.slot == slot);
            PlateFilament {
                slot,
                kind: tool.map_or(facts.material, |t| t.kind),
                colour_rgb: tool.map_or(0x80_8080, |t| t.colour_rgb),
                used_m: v / area / 1000.0,
                used_g: v * tool.map_or(facts.density_g_cm3, |t| t.density_g_cm3) / 1000.0,
            }
        })
        .collect()
}

/// The bytes of the package of a plan and the G-code made from it.
pub fn build(plan: &Plan, gcode: &str, facts: &Facts) -> Result<Vec<u8>, String> {
    let picture =
        |side: u32| encode_rgba(side, side, &draw_plate(plan, side)).map_err(|e| e.to_string());
    let (large, small) = (picture(PICTURE_SIDE)?, picture(SMALL_SIDE)?);
    let metres = plan.filament_mm() / 1000.0;
    let filaments = plate_filaments(plan, facts);
    // cubic millimetres times grams per cubic centimetre, over a thousand; with several tools, the sum of what each one lays down
    let weight_g = if filaments.is_empty() {
        plan.extrusion_mm3() * facts.density_g_cm3 / 1000.0
    } else {
        filaments.iter().map(|f| f.used_g).sum()
    };
    gcode3mf::write(&Plate {
        gcode,
        title: facts.title,
        printer_id: &plan.machine.id,
        nozzle_mm: plan.config.nozzle_diameter_mm,
        predicted_seconds: plan.estimated_seconds().max(0.0).round() as u64,
        weight_g,
        filament_m: metres,
        filament_type: facts.material,
        filaments: &filaments,
        picture: &large,
        picture_small: &small,
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::mesh::cube;
    use p3dp_core::Limits;
    use p3dp_formats::project3mf::read_project;
    use p3dp_profiles::Catalog;
    use p3dp_slicer::{Machine, SliceConfig, VERSION};

    #[test]
    fn the_name_says_what_is_written() {
        assert_eq!(target_of("a.gcode"), Target::Loose);
        assert_eq!(target_of("a.GCODE.3MF"), Target::Package);
        assert_eq!(target_of("a.3mf"), Target::Other3mf);
        assert_eq!(target_of("a.gcode.3mf.gcode"), Target::Loose);
        assert!(takes_package(Dialect::Bambu));
        assert!(!takes_package(Dialect::Klipper) && !takes_package(Dialect::Marlin));
    }

    #[test]
    fn a_sliced_cube_goes_into_a_package_with_its_picture_and_its_figures() {
        let printer = Catalog::builtin()
            .unwrap()
            .find("bambu-lab-a1")
            .unwrap()
            .clone();
        let machine = Machine::from_profile(&printer).unwrap();
        let (plan, gcode) =
            p3dp_slicer::slice(&cube(20.0), &machine, &SliceConfig::default()).unwrap();
        assert!(gcode.contains(VERSION));
        let facts = Facts {
            title: "cube",
            material: "PLA",
            density_g_cm3: 1.24,
            tools: &[],
        };
        let bytes = build(&plan, &gcode, &facts).unwrap();
        let limits = Limits::default();
        let got = gcode3mf::read_gcode(&bytes, &limits).unwrap().unwrap();
        assert_eq!(got.text, gcode);
        assert_eq!(got.checksum, gcode3mf::Checksum::Agrees);
        let info = read_project(&bytes, &limits).unwrap();
        let seconds = info.plates[0].predicted_seconds.unwrap();
        assert!(seconds.abs_diff(plan.estimated_seconds() as u64) <= 1);
        let weight = info.plates[0].weight_g.unwrap();
        assert!(weight > 1.0 && weight < 12.0, "{weight}");

        let picture = draw_plate(&plan, 64);
        assert_eq!(picture.len(), 64 * 64 * 4);
        let drawn = picture.chunks(4).filter(|p| p[0] > 60).count();
        assert!(drawn > 500, "{drawn}");
        // the corner of the picture is outside the print
        assert_eq!(&picture[..4], &[24, 24, 28, 255]);
    }

    #[test]
    fn a_print_with_two_materials_lists_both_filaments_on_the_plate() {
        use p3dp_formats::zip::Archive;
        use p3dp_profiles::{caps_of, FilamentCatalog};
        use p3dp_slicer::multi::{apply, MultiConfig, MultiJob, Tool};
        let printer = Catalog::builtin()
            .unwrap()
            .find("bambu-lab-a1")
            .unwrap()
            .clone();
        let machine = Machine::from_profile(&printer).unwrap();
        let (mut plan, _) =
            p3dp_slicer::slice(&cube(20.0), &machine, &SliceConfig::default()).unwrap();
        let filaments = FilamentCatalog::builtin().unwrap();
        let pla = filaments.find("generic-pla").unwrap();
        let petg = filaments.find("generic-petg").unwrap();
        let job = MultiJob {
            tools: vec![
                Tool::from_filament(0, pla, 0x20_2020),
                Tool::from_filament(1, petg, 0xf0_f0f0),
            ],
            first: 0,
            changes: vec![(plan.layers.len() / 2, 1)],
            purge_overrides: Vec::new(),
            config: MultiConfig {
                tower_x_mm: 10.0,
                tower_y_mm: 10.0,
                equipment_present: true,
                ..MultiConfig::default()
            },
        };
        apply(&mut plan, &job, caps_of(&printer).as_ref()).unwrap();
        let gcode = plan.gcode(VERSION).unwrap();
        let tools = [
            ToolFact {
                slot: 0,
                kind: "PLA",
                colour_rgb: 0x20_2020,
                density_g_cm3: pla.density_g_cm3,
            },
            ToolFact {
                slot: 1,
                kind: "PETG",
                colour_rgb: 0xf0_f0f0,
                density_g_cm3: petg.density_g_cm3,
            },
        ];
        let facts = Facts {
            title: "two",
            material: "PLA",
            density_g_cm3: 1.24,
            tools: &tools,
        };
        let list = plate_filaments(&plan, &facts);
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].slot, list[1].slot), (0, 1));
        // each filament is as long as the plastic its tool lays down
        let total_m: f64 = list.iter().map(|f| f.used_m).sum();
        assert!((total_m - plan.filament_mm() / 1000.0).abs() < 1e-9);
        let bytes = build(&plan, &gcode, &facts).unwrap();
        let limits = Limits::default();
        let a = Archive::open(&bytes, &limits).unwrap();
        let info = String::from_utf8(
            a.read(a.find("Metadata/slice_info.config").unwrap())
                .unwrap(),
        )
        .unwrap();
        assert!(
            info.contains("id=\"1\" type=\"PLA\" color=\"#202020\""),
            "{info}"
        );
        assert!(
            info.contains("id=\"2\" type=\"PETG\" color=\"#F0F0F0\""),
            "{info}"
        );
        let weight = read_project(&bytes, &limits).unwrap().plates[0]
            .weight_g
            .unwrap();
        let sum: f64 = list.iter().map(|f| f.used_g).sum();
        assert!((weight - sum).abs() < 0.01, "{weight} {sum}");
        // one material: the plate keeps its single filament
        let one = Facts {
            tools: &[],
            ..facts
        };
        assert!(plate_filaments(&plan, &one).is_empty());
    }

    #[test]
    fn each_name_writes_its_kind_and_the_wrong_ones_are_refused() {
        let catalog = Catalog::builtin().unwrap();
        let sliced = |id: &str| {
            let machine = Machine::from_profile(catalog.find(id).unwrap()).unwrap();
            p3dp_slicer::slice(&cube(10.0), &machine, &SliceConfig::default()).unwrap()
        };
        let facts = Facts {
            title: "cube",
            material: "",
            density_g_cm3: 1.24,
            tools: &[],
        };
        let (bambu, g) = sliced("bambu-lab-p1s");
        let (bytes, told) = file_for("a.gcode.3mf", &bambu, &g, &facts, Lang::En).unwrap();
        assert_eq!(told, Some(Msg::PackageNotTried));
        assert!(bytes.starts_with(b"PK"));
        let (bytes, told) = file_for("a.gcode", &bambu, &g, &facts, Lang::En).unwrap();
        assert_eq!(
            (bytes, told),
            (g.clone().into_bytes(), Some(Msg::PackageLoose))
        );
        assert!(file_for("a.3mf", &bambu, &g, &facts, Lang::En).is_err());
        let (other, g) = sliced("creality-k1c");
        assert!(file_for("a.gcode.3mf", &other, &g, &facts, Lang::En).is_err());
        let (_, told) = file_for("a.gcode", &other, &g, &facts, Lang::En).unwrap();
        assert_eq!(told, None);
    }

    #[test]
    fn settings_that_cannot_be_read_are_left_as_they_are() {
        let file = std::env::temp_dir().join(format!("p3dp-rewrite-{}.cfg", std::process::id()));
        let _ = std::fs::remove_file(&file);
        rewrite_text(&file, |t| format!("{t}a = 1\n")).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a = 1\n");
        let odd = [b'a', b'=', 0xff, b'\n'];
        std::fs::write(&file, odd).unwrap();
        assert!(rewrite_text(&file, |_| "b = 2\n".to_string()).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), odd);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_file_is_written_whole_and_a_folder_that_is_not_there_is_told() {
        let dir = std::env::temp_dir().join(format!("p3dp-whole-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.bin").to_string_lossy().into_owned();
        write_whole(&file, b"one").unwrap();
        write_whole(&file, b"two").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let lost = dir.join("no/a.bin").to_string_lossy().into_owned();
        assert!(write_whole(&lost, b"x").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
