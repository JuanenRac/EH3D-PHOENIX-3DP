// =============================================================================
// EH3D-PHOENIX-3DP - src/multi_job.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A print with several materials as the command line and the window ask for it: the tools as `filament-id:RRGGBB` words, the changes as `layer:tool` or `height_mm:tool`, the
//! settings of the purge tower and the offsets of the heads. It turns them into a [`MultiJob`], puts it in a plan with [`p3dp_slicer::multi::apply`] and says what came of it. All
//! of it is off unless tools are asked for, and nothing has been printed with it.

use crate::i18n::{fill, Lang, Msg};
use crate::package::ToolFact;
use p3dp_profiles::filament::FilamentCatalog;
use p3dp_profiles::toolset::Toolset;
use p3dp_profiles::{caps_of, PrinterProfile};
use p3dp_slicer::multi::{apply, MultiConfig, MultiJob, MultiReport, Tool};
use p3dp_slicer::Plan;

/// The most tools one job names (the tools of a printer go up to 16).
pub const MAX_TOOLS: usize = 16;

/// What is asked for, as words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MultiSpec {
    /// `generic-pla:202020,generic-petg:f0f0f0`: a filament of the catalog and its colour, the tool being the place in the list (the first is `T0`). The colour is optional.
    pub tools: String,
    /// `40:1,12.5mm:0`: from this layer (or the layer that starts at this height) on, this tool prints.
    pub changes: String,
    /// The text of a settings file of the tower and the purge (`tower_width_mm = 40`...), empty for the defaults.
    pub settings_text: String,
    /// `key=value` pairs separated by semicolons, over the settings file.
    pub settings_pairs: String,
    /// `tool_1 = 5, -2, 0.5` lines (or separated by semicolons): where each head is from the first. Empty: the offsets stay in the firmware.
    pub offsets: String,
}

impl MultiSpec {
    /// Whether anything asks for several materials.
    pub fn is_on(&self) -> bool {
        !self.tools.trim().is_empty()
    }

    /// A text that changes when anything asked for changes, empty when nothing is asked: what a plan was sliced with.
    pub fn key(&self) -> String {
        if !self.is_on() {
            return String::new();
        }
        [
            self.tools.trim(),
            self.changes.trim(),
            self.settings_text.trim(),
            self.settings_pairs.trim(),
            self.offsets.trim(),
        ]
        .join("\u{1f}")
    }
}

/// The facts of one tool that the package and the report need, owned.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolInfo {
    pub slot: u8,
    pub filament_id: String,
    pub kind: String,
    pub colour_rgb: u32,
    pub density_g_cm3: f64,
}

impl ToolInfo {
    /// The same facts as the package wants them.
    pub fn as_fact(&self) -> ToolFact<'_> {
        ToolFact {
            slot: self.slot,
            kind: &self.kind,
            colour_rgb: self.colour_rgb,
            density_g_cm3: self.density_g_cm3,
        }
    }
}

/// What came of putting the job in a plan.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiOutcome {
    pub report: MultiReport,
    pub tools: Vec<ToolInfo>,
}

/// What the changes of tool and the tools come to, as lines in the language: every change (the layer, from which tool to which, the purge asked and the plastic laid in the tower), then
/// what each tool prints (its length and its weight). The window and the command line say it the same way.
pub fn report_lines(report: &MultiReport, tools: &[ToolInfo], lang: Lang) -> Vec<String> {
    let mut out: Vec<String> = report
        .changes
        .iter()
        .map(|c| {
            fill(
                Msg::MultiChange.tr(lang),
                &[
                    &c.layer.to_string(),
                    &c.from.to_string(),
                    &c.to.to_string(),
                    &format!("{:.0}", c.wanted_mm3),
                    &format!("{:.0}", c.laid_mm3),
                ],
            )
        })
        .collect();
    for (u, info) in report.tools.iter().zip(tools) {
        out.push(fill(
            Msg::MultiTool.tr(lang),
            &[
                &u.slot.to_string(),
                &info.filament_id,
                &format!("{:.2}", u.length_mm / 1000.0),
                &format!("{:.1}", u.volume_mm3 * info.density_g_cm3 / 1000.0),
            ],
        ));
    }
    out
}

fn colour_of(word: &str) -> Result<u32, String> {
    let digits = word.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return Err(format!(
            "{word:?} is not a colour of six hexadecimal digits"
        ));
    }
    u32::from_str_radix(digits, 16).map_err(|_| format!("{word:?} is not a colour"))
}

/// The tools of a list of words.
pub fn parse_tools(
    spec: &str,
    catalog: &FilamentCatalog,
) -> Result<(Vec<Tool>, Vec<ToolInfo>), String> {
    let mut tools = Vec::new();
    let mut info = Vec::new();
    for (i, word) in spec
        .split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .enumerate()
    {
        if i >= MAX_TOOLS {
            return Err(format!("more than {MAX_TOOLS} tools"));
        }
        let (id, colour) = match word.split_once(':') {
            Some((id, c)) => (id.trim(), colour_of(c)?),
            None => (word, 0x80_8080),
        };
        let f = catalog
            .find(id)
            .ok_or_else(|| format!("{id}: no such filament (see `phoenix-3dp filaments`)"))?;
        let slot = u8::try_from(i).map_err(|_| "too many tools".to_string())?;
        tools.push(Tool::from_filament(slot, f, colour));
        info.push(ToolInfo {
            slot,
            filament_id: f.id.clone(),
            kind: f.material.as_str().to_uppercase(),
            colour_rgb: colour,
            density_g_cm3: f.density_g_cm3,
        });
    }
    if tools.is_empty() {
        return Err("there is no tool in the list".to_string());
    }
    Ok((tools, info))
}

/// The changes of a list of words, against the layers of a plan: a number is a layer, a number with `mm` is the first layer that starts at or above that height.
pub fn parse_changes(spec: &str, plan: &Plan, tools: usize) -> Result<Vec<(usize, u8)>, String> {
    let mut out = Vec::new();
    for word in spec.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let Some((at, tool)) = word.split_once(':') else {
            return Err(format!("{word:?}: a change is LAYER:TOOL or HEIGHTmm:TOOL"));
        };
        let tool: u8 = tool
            .trim()
            .parse()
            .map_err(|_| format!("{word:?}: the tool is a whole number"))?;
        if usize::from(tool) >= tools {
            return Err(format!("{word:?}: there is no tool {tool}"));
        }
        let at = at.trim();
        let layer = if let Some(h) = at.strip_suffix("mm") {
            let h: f64 = h
                .trim()
                .parse()
                .map_err(|_| format!("{word:?}: the height is a number of millimetres"))?;
            if !h.is_finite() || h <= 0.0 {
                return Err(format!("{word:?}: the height is above 0"));
            }
            // the layer that starts at this height: the one after the last layer whose top is at or under it
            let below = plan.layers.iter().filter(|l| l.z_mm <= h + 1e-9).count();
            if below >= plan.layers.len() {
                return Err(format!(
                    "{word:?}: the print is only {:.2} mm high",
                    plan.height_mm()
                ));
            }
            below
        } else {
            at.parse::<usize>()
                .map_err(|_| format!("{word:?}: the layer is a whole number"))?
        };
        out.push((layer, tool));
    }
    Ok(out)
}

fn settings_of(spec: &MultiSpec) -> Result<MultiConfig, String> {
    let mut config = if spec.settings_text.trim().is_empty() {
        MultiConfig::default()
    } else {
        MultiConfig::from_text(&spec.settings_text).map_err(|e| e.to_string())?
    };
    for part in spec
        .settings_pairs
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let Some((k, v)) = part.split_once('=') else {
            return Err(format!(
                "{part:?}: the settings of the tower are key=value pairs separated by semicolons"
            ));
        };
        config
            .set(k.trim(), v.trim())
            .map_err(|e| format!("{part}: {e}"))?;
    }
    Ok(config)
}

/// Puts the job in the plan. The plan is changed only when everything is allowed; the error says what is wrong. `offset_limit_mm` is the farthest a head may be from the first.
pub fn apply_spec(
    plan: &mut Plan,
    spec: &MultiSpec,
    printer: &PrinterProfile,
    catalog: &FilamentCatalog,
    offset_limit_mm: f64,
) -> Result<MultiOutcome, String> {
    let (tools, info) = parse_tools(&spec.tools, catalog)?;
    let changes = parse_changes(&spec.changes, plan, tools.len())?;
    let config = settings_of(spec)?;
    let job = MultiJob {
        tools,
        first: 0,
        changes,
        purge_overrides: Vec::new(),
        config,
    };
    let offsets = if spec.offsets.trim().is_empty() {
        None
    } else {
        let text = spec.offsets.replace(';', "\n");
        let n = u8::try_from(job.tools.len()).map_err(|_| "too many tools".to_string())?;
        Some(Toolset::parse(&text, n, offset_limit_mm).map_err(|e| e.to_string())?)
    };
    let mut next = plan.clone();
    let report = apply(&mut next, &job, caps_of(printer).as_ref()).map_err(|e| e.to_string())?;
    next.head_offsets = offsets;
    // the G-code is checked here, so that a refusal (a head that would leave the volume) is told before anything is written
    next.gcode(crate::VERSION).map_err(|e| e.to_string())?;
    *plan = next;
    Ok(MultiOutcome {
        report,
        tools: info,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::mesh::cube;
    use p3dp_profiles::Catalog;
    use p3dp_slicer::{Machine, SliceConfig};

    fn printer() -> PrinterProfile {
        Catalog::builtin()
            .unwrap()
            .find("bambu-lab-a1")
            .unwrap()
            .clone()
    }

    fn plan() -> Plan {
        let m = Machine::from_profile(&printer()).unwrap();
        p3dp_slicer::plan(&cube(20.0), &m, &SliceConfig::default()).unwrap()
    }

    fn spec() -> MultiSpec {
        MultiSpec {
            tools: "generic-pla:202020,generic-petg:#f0f0f0".to_string(),
            changes: "10:1".to_string(),
            settings_pairs: "equipment_present=on".to_string(),
            ..MultiSpec::default()
        }
    }

    #[test]
    fn tools_and_changes_are_read_from_words() {
        let catalog = FilamentCatalog::builtin().unwrap();
        let (tools, info) = parse_tools("generic-pla:202020, generic-petg", &catalog).unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!((tools[1].slot, tools[1].colour_rgb), (1, 0x80_8080));
        assert_eq!(
            (info[0].kind.as_str(), info[1].kind.as_str()),
            ("PLA", "PETG")
        );
        for bad in ["", "no-such:202020", "generic-pla:12", "generic-pla:zzzzzz"] {
            assert!(parse_tools(bad, &catalog).is_err(), "{bad}");
        }
        let p = plan();
        assert_eq!(
            parse_changes("10:1, 12:0", &p, 2).unwrap(),
            [(10, 1), (12, 0)]
        );
        // 10 mm: the layers that end at or under 10 mm come first
        let at = parse_changes("10mm:1", &p, 2).unwrap()[0].0;
        assert!(p.layers[at - 1].z_mm <= 10.0 + 1e-9 && p.layers[at].z_mm > 10.0);
        for bad in ["10", "x:1", "10:x", "10:5", "0mm:1", "-3mm:1", "99mm:1"] {
            assert!(parse_changes(bad, &p, 2).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_job_is_put_in_the_plan_and_told() {
        let catalog = FilamentCatalog::builtin().unwrap();
        let mut p = plan();
        let before = p.extrusion_mm3();
        let out = apply_spec(&mut p, &spec(), &printer(), &catalog, 40.0).unwrap();
        assert_eq!(out.report.changes.len(), 1);
        assert_eq!(p.tool_changes.len(), 1);
        assert!(p.extrusion_mm3() > before, "the tower adds plastic");
        let g = p.gcode("test").unwrap();
        assert!(g.lines().any(|l| l == "T1"));
        assert_eq!(out.tools.len(), 2);
    }

    #[test]
    fn the_changes_and_the_tools_are_told_in_the_language_asked() {
        let catalog = FilamentCatalog::builtin().unwrap();
        let mut p = plan();
        let out = apply_spec(&mut p, &spec(), &printer(), &catalog, 40.0).unwrap();
        let en = report_lines(&out.report, &out.tools, Lang::En);
        // one line for the change and one for each tool
        assert_eq!(en.len(), 1 + out.tools.len());
        assert!(en.iter().all(|l| !l.contains("{}")), "{en:?}");
        assert!(en[0].contains("10"), "{en:?}");
        assert!(en[1].contains("generic-pla"), "{en:?}");
        let es = report_lines(&out.report, &out.tools, Lang::Es);
        assert_eq!(es.len(), en.len());
        assert_ne!(es, en);
    }

    #[test]
    fn what_is_not_allowed_leaves_the_plan_as_it_was() {
        let catalog = FilamentCatalog::builtin().unwrap();
        // the MK4S has only an optional system: without the word that it is fitted, the job is refused
        let mk4s = Catalog::builtin()
            .unwrap()
            .find("prusa-mk4s")
            .unwrap()
            .clone();
        let machine = Machine::from_profile(&mk4s).unwrap();
        let mut other = p3dp_slicer::plan(&cube(20.0), &machine, &SliceConfig::default()).unwrap();
        let other_was = other.clone();
        let mut s = spec();
        s.settings_pairs.clear();
        let e = apply_spec(&mut other, &s, &mk4s, &catalog, 40.0).unwrap_err();
        assert!(e.contains("equipment_present"), "{e}");
        assert_eq!(other, other_was);
        let mut p = plan();
        let was = p.clone();
        let mut s = spec();
        s.settings_pairs = "equipment_present=on;purge = 3".to_string();
        assert!(apply_spec(&mut p, &s, &printer(), &catalog, 40.0).is_err());
        let mut s = spec();
        s.offsets = "tool_1 = 500, 0, 0".to_string();
        assert!(apply_spec(&mut p, &s, &printer(), &catalog, 40.0).is_err());
        assert_eq!(p, was);
    }

    #[test]
    fn the_offsets_of_the_heads_are_written_when_asked() {
        let catalog = FilamentCatalog::builtin().unwrap();
        let mut a = plan();
        let mut b = plan();
        apply_spec(&mut a, &spec(), &printer(), &catalog, 40.0).unwrap();
        let mut s = spec();
        s.offsets = "tool_1 = 5, -2, 0.5".to_string();
        apply_spec(&mut b, &s, &printer(), &catalog, 40.0).unwrap();
        assert!(a.head_offsets.is_none() && b.head_offsets.is_some());
        assert_ne!(a.gcode("t").unwrap(), b.gcode("t").unwrap());
    }
}
