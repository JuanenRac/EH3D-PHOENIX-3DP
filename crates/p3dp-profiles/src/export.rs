// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-profiles/src/export.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Writing a printer profile as the settings file of another slicer, so a printer of the catalog can be started there: a plain list of `key = value` settings for the
//! slicers of the Prusa family and a JSON machine profile for the slicers of the Bambu and Orca family. Only what the profile knows is written (the shape and the height of the
//! bed, the nozzle and the flavour of the G-code); the names of the keys are the ones those programs document for their settings files. Nothing is written back into
//! another program's own folder, and no file written here has been opened in the other program.

use crate::filament::{FilamentProfile, Material};
use crate::profile::{PrinterProfile, ProfileError, Technology};
use p3dp_core::json::Value;
use p3dp_core::Dialect;

/// The settings file to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// `key = value` lines, for the slicers of the Prusa family (File, Import, Import config).
    PrusaIni,
    /// A JSON machine profile, for the slicers of the Bambu and Orca family.
    OrcaJson,
}

impl Target {
    pub const ALL: [Target; 2] = [Target::PrusaIni, Target::OrcaJson];

    pub fn name(self) -> &'static str {
        match self {
            Target::PrusaIni => "prusa-ini",
            Target::OrcaJson => "orca-json",
        }
    }

    pub fn from_name(name: &str) -> Option<Target> {
        match name.trim().to_ascii_lowercase().as_str() {
            "prusa-ini" | "prusa" | "ini" => Some(Target::PrusaIni),
            "orca-json" | "orca" | "bambu" | "json" => Some(Target::OrcaJson),
            _ => None,
        }
    }

    /// The extension of the file.
    pub fn extension(self) -> &'static str {
        match self {
            Target::PrusaIni => "ini",
            Target::OrcaJson => "json",
        }
    }
}

/// A number without a tail of zeros (`250`, `0.4`).
fn mm(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// The corners of the bed as `0x0`, `250x0`, `250x210`, `0x210`.
fn bed_corners(volume: [f64; 3]) -> [String; 4] {
    let (x, y) = (mm(volume[0]), mm(volume[1]));
    [
        "0x0".to_string(),
        format!("{x}x0"),
        format!("{x}x{y}"),
        format!("0x{y}"),
    ]
}

/// The flavour of the G-code under the name the other slicers use.
fn flavour(d: Dialect) -> &'static str {
    match d {
        Dialect::Klipper => "klipper",
        Dialect::Rrf => "reprapfirmware",
        // the Bambu printers speak a Marlin that the other slicers call by its second name
        Dialect::Marlin | Dialect::Bambu | Dialect::Msla => "marlin2",
    }
}

/// The settings of a printer profile for another slicer. A resin printer is refused (those slicers take other files for it), and so is a profile that does not validate.
pub fn export(profile: &PrinterProfile, target: Target) -> Result<String, ProfileError> {
    profile.validate()?;
    if profile.technology != Technology::Fdm {
        return Err(ProfileError(format!(
            "profile {}: only a filament printer can be written for {}",
            profile.id,
            target.name()
        )));
    }
    let nozzle = profile.default_nozzle_mm().ok_or_else(|| {
        ProfileError(format!("profile {}: the profile has no nozzle", profile.id))
    })?;
    let corners = bed_corners(profile.volume_mm);
    let title = profile.title();
    match target {
        Target::PrusaIni => {
            let mut s = String::new();
            s.push_str("# printer settings written by PHOENIX-3DP from the catalog; the profile has not been tried in this program\n");
            s.push_str(&format!("# printer: {title}\n"));
            s.push_str("printer_technology = FFF\n");
            s.push_str(&format!("bed_shape = {}\n", corners.join(",")));
            s.push_str(&format!(
                "max_print_height = {}\n",
                mm(profile.volume_mm[2])
            ));
            s.push_str(&format!("nozzle_diameter = {}\n", mm(nozzle)));
            s.push_str(&format!("gcode_flavor = {}\n", flavour(profile.dialect)));
            Ok(s)
        }
        Target::OrcaJson => {
            let text = |t: &str| Value::Str(t.to_string());
            let v = Value::object(vec![
                ("type", text("machine")),
                ("name", text(&title)),
                ("from", text("User")),
                ("instantiation", text("true")),
                ("version", text("1.0.0.0")),
                ("printer_technology", text("FFF")),
                (
                    "printable_area",
                    Value::Arr(corners.iter().map(|c| text(c)).collect()),
                ),
                ("printable_height", text(&mm(profile.volume_mm[2]))),
                ("nozzle_diameter", Value::Arr(vec![text(&mm(nozzle))])),
                ("gcode_flavor", text(flavour(profile.dialect))),
            ]);
            let mut out = v.to_json();
            out.push('\n');
            Ok(out)
        }
    }
}

/// A JSON profile of the Bambu and Orca family: the head that every such file has, then the settings.
fn orca(kind: &str, name: &str, settings: Vec<(&str, Value)>) -> String {
    let text = |t: &str| Value::Str(t.to_string());
    let mut all = vec![
        ("type", text(kind)),
        ("name", text(name)),
        ("from", text("User")),
        ("instantiation", text("true")),
        ("version", text("1.0.0.0")),
    ];
    all.extend(settings);
    let mut out = Value::object(all).to_json();
    out.push('\n');
    out
}

/// A filament of the catalog for another slicer: its material, its temperatures, its fan, its diameter and its density.
pub fn export_filament(f: &FilamentProfile, target: Target) -> String {
    let kind = match f.material {
        Material::Tpu => "FLEX".to_string(),
        m => m.as_str().to_uppercase(),
    };
    let (nozzle, bed) = (mm(f.nozzle_c.best), mm(f.bed_c.best));
    let (fan_low, fan_high) = (mm(f.fan_percent.lowest), mm(f.fan_percent.highest));
    match target {
        Target::PrusaIni => format!(
            "# filament settings written by PHOENIX-3DP from the catalog; not tried in this program\n# filament: {}\nfilament_type = {kind}\ntemperature = {nozzle}\nfirst_layer_temperature = {nozzle}\nbed_temperature = {bed}\nfirst_layer_bed_temperature = {bed}\nmin_fan_speed = {fan_low}\nmax_fan_speed = {fan_high}\nfilament_diameter = {}\nfilament_density = {}\n",
            f.name.replace(['\r', '\n'], " "),
            mm(f.diameter_mm),
            mm(f.density_g_cm3)
        ),
        Target::OrcaJson => {
            let one = |t: &str| Value::Arr(vec![Value::Str(t.to_string())]);
            orca(
                "filament",
                &f.name,
                vec![
                    ("filament_type", one(&kind)),
                    ("nozzle_temperature", one(&nozzle)),
                    ("nozzle_temperature_initial_layer", one(&nozzle)),
                    ("hot_plate_temp", one(&bed)),
                    ("hot_plate_temp_initial_layer", one(&bed)),
                    ("fan_min_speed", one(&fan_low)),
                    ("fan_max_speed", one(&fan_high)),
                    ("filament_diameter", one(&mm(f.diameter_mm))),
                    ("filament_density", one(&mm(f.density_g_cm3))),
                ],
            )
        }
    }
}

/// The settings of the process that have a plain equal in the other slicers: our key, the key of the Prusa family, the key of the Orca family.
const PROCESS_KEYS: [(&str, &str, &str); 12] = [
    ("layer_height_mm", "layer_height", "layer_height"),
    (
        "first_layer_height_mm",
        "first_layer_height",
        "initial_layer_print_height",
    ),
    ("perimeters", "perimeters", "wall_loops"),
    ("top_layers", "top_solid_layers", "top_shell_layers"),
    (
        "bottom_layers",
        "bottom_solid_layers",
        "bottom_shell_layers",
    ),
    ("infill_percent", "fill_density", "sparse_infill_density"),
    (
        "external_perimeter_speed_mm_s",
        "external_perimeter_speed",
        "outer_wall_speed",
    ),
    (
        "perimeter_speed_mm_s",
        "perimeter_speed",
        "inner_wall_speed",
    ),
    ("infill_speed_mm_s", "infill_speed", "sparse_infill_speed"),
    ("travel_speed_mm_s", "travel_speed", "travel_speed"),
    (
        "first_layer_speed_mm_s",
        "first_layer_speed",
        "initial_layer_speed",
    ),
    ("skirt_loops", "skirts", "skirt_loops"),
];

/// The settings of a slicing job for another slicer. `value_of` reads our settings by their key; a key it does not have is left out. Only the settings that mean the same there
/// are written.
pub fn export_process(
    name: &str,
    value_of: &dyn Fn(&str) -> Option<String>,
    target: Target,
) -> String {
    let rows = PROCESS_KEYS.iter().filter_map(|(ours, prusa, orca_key)| {
        let mut v = value_of(ours)?;
        // the other programs draw a skirt for any number of loops: none unless the skirt is the adhesion chosen
        if *ours == "skirt_loops" && value_of("adhesion").is_some_and(|a| a != "skirt") {
            v = "0".to_string();
        }
        if *ours == "infill_percent" {
            v.push('%');
        }
        Some((*prusa, *orca_key, v))
    });
    let supports = value_of("supports").is_some_and(|s| s != "off");
    let support = if supports { "1" } else { "0" };
    match target {
        Target::PrusaIni => {
            let mut s = String::from(
                "# print settings written by PHOENIX-3DP; not tried in this program\n",
            );
            for (key, _, v) in rows {
                s.push_str(&format!("{key} = {v}\n"));
            }
            s.push_str(&format!("support_material = {support}\n"));
            s
        }
        Target::OrcaJson => {
            let mut settings: Vec<(&str, Value)> =
                rows.map(|(_, key, v)| (key, Value::Str(v))).collect();
            settings.push(("enable_support", Value::Str(support.to_string())));
            orca("process", name, settings)
        }
    }
}

/// The name of a process and the way to read its values by our keys.
pub type ProcessValues<'a> = (&'a str, &'a dyn Fn(&str) -> Option<String>);

/// The settings that a project of another slicer keeps inside its package, in the file that program reads: for the Prusa family the `; key = value` lines of `Slic3r_PE.config`, for
/// the Bambu and Orca family the JSON object of `project_settings.config`. They are the settings of the printer, of the filament (when one is given) and of the process (when its
/// values are given), joined; the names of the profiles are written under the keys the readers look for. Not opened in those programs.
pub fn export_project_settings(
    printer: &PrinterProfile,
    filament: Option<&FilamentProfile>,
    process: Option<ProcessValues<'_>>,
    target: Target,
) -> Result<String, ProfileError> {
    let title = printer.title();
    let mut parts = vec![export(printer, target)?];
    if let Some(f) = filament {
        parts.push(export_filament(f, target));
    }
    if let Some((name, value_of)) = process {
        parts.push(export_process(name, value_of, target));
    }
    let process_name = process.map_or("", |(n, _)| n);
    match target {
        Target::PrusaIni => {
            let mut out = String::from(
                "; project settings written by PHOENIX-3DP; not tried in the program that reads them\n",
            );
            for part in &parts {
                for line in part
                    .lines()
                    .filter(|l| !l.starts_with('#') && l.contains(" = "))
                {
                    out.push_str(&format!("; {line}\n"));
                }
            }
            out.push_str(&format!("; printer_model = {}\n", printer.id));
            out.push_str(&format!(
                "; printer_settings_id = {}\n",
                title.replace(['\r', '\n'], " ")
            ));
            if !process_name.is_empty() {
                out.push_str(&format!(
                    "; print_settings_id = {}\n",
                    process_name.replace(['\r', '\n'], " ")
                ));
            }
            if let Some(f) = filament {
                out.push_str(&format!(
                    "; filament_settings_id = \"{}\"\n",
                    f.name.replace(['\r', '\n', '"'], " ")
                ));
            }
            Ok(out)
        }
        Target::OrcaJson => {
            let head = ["type", "name", "from", "instantiation", "version"];
            let mut pairs: Vec<(String, Value)> = Vec::new();
            for part in &parts {
                if let Ok(Value::Obj(members)) = p3dp_core::json::parse(part) {
                    for (k, v) in members {
                        if !head.contains(&k.as_str()) && !pairs.iter().any(|(have, _)| *have == k)
                        {
                            pairs.push((k, v));
                        }
                    }
                }
            }
            let text = |t: &str| Value::Str(t.to_string());
            pairs.push(("printer_model".to_string(), text(&printer.id)));
            pairs.push(("printer_settings_id".to_string(), text(&title)));
            if !process_name.is_empty() {
                pairs.push(("print_settings_id".to_string(), text(process_name)));
            }
            if let Some(f) = filament {
                pairs.push((
                    "filament_settings_id".to_string(),
                    Value::Arr(vec![text(&f.name)]),
                ));
            }
            let mut out = Value::Obj(pairs).to_json();
            out.push('\n');
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use p3dp_core::json;

    #[test]
    fn the_settings_of_a_project_join_the_printer_the_filament_and_the_process() {
        let c = crate::filament::FilamentCatalog::builtin().unwrap();
        let f = c.find("generic-petg").unwrap();
        let p = fdm();
        let value_of = |k: &str| match k {
            "layer_height_mm" => Some("0.16".to_string()),
            "perimeters" => Some("3".to_string()),
            _ => None,
        };
        let ini = export_project_settings(&p, Some(f), Some(("mine", &value_of)), Target::PrusaIni)
            .unwrap();
        for line in ini.lines() {
            assert!(line.starts_with("; "), "{line}");
        }
        for want in [
            "; bed_shape = ",
            "; filament_type = PETG",
            "; layer_height = 0.16",
            "; perimeters = 3",
            "; print_settings_id = mine",
        ] {
            assert!(ini.contains(want), "{want} in {ini}");
        }
        assert!(ini.contains(&format!("; printer_model = {}\n", p.id)));
        let v = json::parse(
            &export_project_settings(&p, Some(f), Some(("mine", &value_of)), Target::OrcaJson)
                .unwrap(),
        )
        .unwrap();
        assert!(v.get("type").is_none() && v.get("name").is_none());
        assert_eq!(v.get("layer_height").and_then(Value::as_str), Some("0.16"));
        assert_eq!(v.get("wall_loops").and_then(Value::as_str), Some("3"));
        assert_eq!(
            v.get("printer_model").and_then(Value::as_str),
            Some(p.id.as_str())
        );
        assert_eq!(
            v.get("filament_settings_id")
                .and_then(Value::as_array)
                .and_then(|a| a[0].as_str()),
            Some(f.name.as_str())
        );
        // the printer alone is enough, and a resin printer is refused
        assert!(export_project_settings(&p, None, None, Target::OrcaJson).is_ok());
        let cat = Catalog::builtin().unwrap();
        if let Some(r) = cat
            .profiles
            .iter()
            .find(|p| p.technology == Technology::Msla)
        {
            assert!(export_project_settings(r, None, None, Target::PrusaIni).is_err());
        }
    }

    fn fdm() -> PrinterProfile {
        let c = Catalog::builtin().unwrap();
        c.profiles
            .iter()
            .find(|p| p.technology == Technology::Fdm && p.dialect == Dialect::Klipper)
            .expect("the catalog has a Klipper printer")
            .clone()
    }

    #[test]
    fn the_names_of_the_targets_round_trip() {
        for t in Target::ALL {
            assert_eq!(Target::from_name(t.name()), Some(t));
        }
        assert_eq!(Target::from_name(" ORCA "), Some(Target::OrcaJson));
        assert_eq!(Target::from_name("cura"), None);
        assert_eq!(Target::PrusaIni.extension(), "ini");
        assert_eq!(Target::OrcaJson.extension(), "json");
    }

    #[test]
    fn numbers_and_corners_are_written_plainly() {
        assert_eq!(mm(250.0), "250");
        assert_eq!(mm(0.4), "0.4");
        assert_eq!(mm(-0.0), "0");
        assert_eq!(
            bed_corners([250.0, 210.5, 1.0]),
            ["0x0", "250x0", "250x210.5", "0x210.5"]
        );
    }

    #[test]
    fn a_profile_is_written_for_the_slicers_of_the_prusa_family() {
        let mut p = fdm();
        p.volume_mm = [250.0, 210.0, 220.0];
        p.nozzles_mm = vec![0.4, 0.6];
        let ini = export(&p, Target::PrusaIni).unwrap();
        assert!(
            ini.contains("\nbed_shape = 0x0,250x0,250x210,0x210\n"),
            "{ini}"
        );
        assert!(ini.contains("\nmax_print_height = 220\n"));
        assert!(ini.contains("\nnozzle_diameter = 0.4\n"));
        assert!(ini.contains("\ngcode_flavor = klipper\n"));
        assert!(ini.contains("\nprinter_technology = FFF\n"));
        // only comments and `key = value` lines
        for line in ini.lines() {
            assert!(line.starts_with('#') || line.contains(" = "), "{line}");
        }
    }

    #[test]
    fn a_profile_is_written_for_the_slicers_of_the_orca_family() {
        let mut p = fdm();
        p.volume_mm = [256.0, 256.0, 256.0];
        p.dialect = Dialect::Bambu;
        let json = export(&p, Target::OrcaJson).unwrap();
        let v = json::parse(&json).unwrap();
        assert_eq!(v.get("type").and_then(Value::as_str), Some("machine"));
        assert_eq!(
            v.get("gcode_flavor").and_then(Value::as_str),
            Some("marlin2")
        );
        assert_eq!(
            v.get("printable_height").and_then(Value::as_str),
            Some("256")
        );
        let area = v.get("printable_area").and_then(Value::as_array).unwrap();
        assert_eq!(area.len(), 4);
        assert_eq!(area[2].as_str(), Some("256x256"));
        assert_eq!(
            v.get("name").and_then(Value::as_str),
            Some(p.title().as_str())
        );
    }

    #[test]
    fn a_filament_is_written_both_ways() {
        let c = crate::filament::FilamentCatalog::builtin().unwrap();
        let f = c.find("generic-petg").unwrap();
        let ini = export_filament(f, Target::PrusaIni);
        assert!(ini.contains("\nfilament_type = PETG\n"), "{ini}");
        assert!(ini.contains(&format!("\ntemperature = {}\n", mm(f.nozzle_c.best))));
        let v = json::parse(&export_filament(f, Target::OrcaJson)).unwrap();
        assert_eq!(v.get("type").and_then(Value::as_str), Some("filament"));
        let kind = v.get("filament_type").and_then(Value::as_array).unwrap();
        assert_eq!(kind[0].as_str(), Some("PETG"));
    }

    #[test]
    fn the_settings_of_a_job_are_written_under_the_names_of_each_slicer() {
        let value_of = |k: &str| match k {
            "layer_height_mm" => Some("0.2".to_string()),
            "infill_percent" => Some("15".to_string()),
            "supports" => Some("buildplate".to_string()),
            _ => None,
        };
        let ini = export_process("mine", &value_of, Target::PrusaIni);
        assert!(ini.contains("\nfill_density = 15%\n"), "{ini}");
        assert!(ini.ends_with("\nsupport_material = 1\n"), "{ini}");
        assert!(!ini.contains("perimeters"));
        let v = json::parse(&export_process("mine", &value_of, Target::OrcaJson)).unwrap();
        assert_eq!(v.get("type").and_then(Value::as_str), Some("process"));
        assert_eq!(v.get("layer_height").and_then(Value::as_str), Some("0.2"));
        assert_eq!(v.get("enable_support").and_then(Value::as_str), Some("1"));
    }

    #[test]
    fn a_resin_printer_and_a_profile_that_does_not_validate_are_refused() {
        let c = Catalog::builtin().unwrap();
        if let Some(r) = c.profiles.iter().find(|p| p.technology == Technology::Msla) {
            for t in Target::ALL {
                assert!(export(r, t).is_err(), "{t:?}");
            }
        }
        let mut bad = fdm();
        bad.volume_mm = [0.0, 100.0, 100.0];
        assert!(export(&bad, Target::PrusaIni).is_err());
    }

    #[test]
    fn every_filament_printer_of_the_catalog_can_be_written_both_ways() {
        let c = Catalog::builtin().unwrap();
        let mut n = 0;
        for p in c
            .profiles
            .iter()
            .filter(|p| p.technology == Technology::Fdm)
        {
            for t in Target::ALL {
                let text = export(p, t).unwrap_or_else(|e| panic!("{}: {e}", p.id));
                assert!(!text.is_empty());
                if t == Target::OrcaJson {
                    assert!(json::parse(&text).is_ok(), "{}", p.id);
                }
            }
            n += 1;
        }
        assert!(n > 0);
    }
}

#[cfg(test)]
mod skirt_tests {
    use super::*;

    #[test]
    fn a_job_without_a_skirt_is_exported_without_one() {
        let text = |adhesion: &str| {
            let value_of = |key: &str| match key {
                "skirt_loops" => Some("2".to_string()),
                "adhesion" => Some(adhesion.to_string()),
                _ => None,
            };
            export_process("p", &value_of, Target::PrusaIni)
        };
        assert!(text("none").contains("skirts = 0"));
        assert!(text("brim").contains("skirts = 0"));
        assert!(text("skirt").contains("skirts = 2"));
    }
}
