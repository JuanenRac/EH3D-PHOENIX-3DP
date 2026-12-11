// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-profiles/src/export.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Writing a printer profile as the settings file of another slicer, so a printer of the catalog can be started there: a plain list of `key = value` settings for the
//! slicers of the Prusa family and a JSON machine profile for the slicers of the Bambu and Orca family. Only what the profile knows is written (the shape and the height of the
//! bed, the nozzle and the flavour of the G-code); the names of the keys are the ones those programs document for their settings files. Nothing is written back into
//! another program's own folder, and no file written here has been opened in the other program.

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use p3dp_core::json;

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
