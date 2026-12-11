// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-profiles/src/toolset.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The parts of a printer with several heads or nozzles that the slicer needs to know: where each head is in relation to the first one ([`Toolset`]), which filament goes to
//! which nozzle ([`group_filaments`]) and which triangles of a model were painted with which filament ([`PaintMap`]). The offsets are the ones of the owner, read from the
//! settings, because they depend on how the heads were fitted and the maker does not state them; a larger one than the limit of the settings is refused, never cut down.
//! Nothing here has changed a tool on a printer.

use p3dp_core::kv;
use std::fmt;

/// The largest offset of a head that is accepted when the settings do not say another one, in millimetres.
pub const DEFAULT_MAX_OFFSET_MM: f64 = 40.0;
/// The most tools of one printer.
pub const MAX_TOOLS: u8 = 16;
/// The most filaments of one print.
pub const MAX_FILAMENTS: usize = 64;

/// Why a setting or an assignment was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolsetError {
    /// A value or a line that is not allowed.
    Invalid(String),
    /// A point that a tool cannot reach, or that no tool of the printer can reach together with the others.
    Unreachable(String),
    /// A filament that no nozzle can take (it is abrasive and none is hardened, or its temperature is too far from the ones already in each nozzle).
    Unassignable(u8),
}

impl fmt::Display for ToolsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ToolsetError::Invalid(s) | ToolsetError::Unreachable(s) => f.write_str(s),
            ToolsetError::Unassignable(slot) => write!(
                f,
                "the filament of the slot {slot} cannot go to any nozzle (abrasive without a hardened nozzle, or a temperature too far from the others)"
            ),
        }
    }
}

impl std::error::Error for ToolsetError {}

/// The place of a head in relation to the first one, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Offset {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// The offsets of the heads of a printer. The first tool is the reference and has none.
#[derive(Debug, Clone, PartialEq)]
pub struct Toolset {
    offsets: Vec<Offset>,
}

impl Toolset {
    /// A set of `tools` heads, all at the place of the first.
    pub fn new(tools: u8) -> Result<Toolset, ToolsetError> {
        if tools == 0 || tools > MAX_TOOLS {
            return Err(ToolsetError::Invalid(format!(
                "the tools must be from 1 to {MAX_TOOLS}"
            )));
        }
        Ok(Toolset {
            offsets: vec![Offset::default(); usize::from(tools)],
        })
    }

    /// Reads the lines `tool_N = X, Y, Z` (N from 1) of a settings text. A key that is not a tool, a tool the printer does not have, a number that is not finite or past `limit_mm`,
    /// and a tool given twice are errors that name the line.
    pub fn parse(text: &str, tools: u8, limit_mm: f64) -> Result<Toolset, ToolsetError> {
        if !limit_mm.is_finite() || !(0.0..=500.0).contains(&limit_mm) {
            return Err(ToolsetError::Invalid(
                "the limit of an offset must be from 0 to 500 mm".to_string(),
            ));
        }
        let mut set = Toolset::new(tools)?;
        let mut seen = vec![false; usize::from(tools)];
        let entries = kv::parse(text).map_err(|e| ToolsetError::Invalid(e.to_string()))?;
        for e in entries {
            let at = |m: &str| ToolsetError::Invalid(format!("line {}: {m}", e.line));
            let Some(n) = e
                .key
                .strip_prefix("tool_")
                .and_then(|n| n.parse::<u8>().ok())
            else {
                return Err(at(&format!("{}: not a tool (tool_1, tool_2 ...)", e.key)));
            };
            if n == 0 {
                return Err(at("tool_0 is the reference and has no offset"));
            }
            if n >= tools {
                return Err(at(&format!("tool_{n}: the printer has {tools} tools")));
            }
            if seen[usize::from(n)] {
                return Err(at(&format!("tool_{n} is given twice")));
            }
            seen[usize::from(n)] = true;
            let numbers: Vec<Option<f64>> = e
                .value
                .split(',')
                .map(|v| v.trim().parse::<f64>().ok().filter(|x| x.is_finite()))
                .collect();
            let [Some(x), Some(y), Some(z)] = numbers.as_slice() else {
                return Err(at(&format!(
                    "tool_{n}: three numbers X, Y, Z in millimetres"
                )));
            };
            if [x, y, z].iter().any(|v| v.abs() > limit_mm) {
                return Err(at(&format!(
                    "tool_{n}: an offset past {limit_mm} mm (the limit of the settings)"
                )));
            }
            set.offsets[usize::from(n)] = Offset {
                x: *x,
                y: *y,
                z: *z,
            };
        }
        Ok(set)
    }

    /// How many tools.
    pub fn tools(&self) -> usize {
        self.offsets.len()
    }

    /// The offset of a tool.
    pub fn offset(&self, tool: u8) -> Option<Offset> {
        self.offsets.get(usize::from(tool)).copied()
    }

    /// The lines of the settings (`parse` reads them back); a tool at the place of the first is left out.
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        for (n, o) in self.offsets.iter().enumerate().skip(1) {
            if *o != Offset::default() {
                s.push_str(&format!("tool_{n} = {}, {}, {}\n", o.x, o.y, o.z));
            }
        }
        s
    }

    /// Where the carriage has to be for the nozzle of `tool` to be at the point `(x, y, z)`: the point less the offset of the tool.
    pub fn carriage_for(
        &self,
        tool: u8,
        point: (f64, f64, f64),
    ) -> Result<(f64, f64, f64), ToolsetError> {
        let o = self
            .offset(tool)
            .ok_or_else(|| ToolsetError::Invalid(format!("the printer has no tool {tool}")))?;
        if ![point.0, point.1, point.2].iter().all(|v| v.is_finite()) {
            return Err(ToolsetError::Invalid(
                "a coordinate is not a number".to_string(),
            ));
        }
        Ok((point.0 - o.x, point.1 - o.y, point.2 - o.z))
    }

    /// The box of the bed that every head can reach, as `(low, high)` on each axis, for a volume of the printer; `None` when the offsets leave no place that all of them reach.
    pub fn usable_area(&self, volume_mm: [f64; 3]) -> Option<[(f64, f64); 3]> {
        let axis = |pick: fn(&Offset) -> f64, size: f64| {
            let low = self.offsets.iter().map(pick).fold(0.0_f64, f64::max);
            let high = size + self.offsets.iter().map(pick).fold(0.0_f64, f64::min);
            (low, high)
        };
        let area = [
            axis(|o| o.x, volume_mm[0]),
            axis(|o| o.y, volume_mm[1]),
            axis(|o| o.z, volume_mm[2]),
        ];
        area.iter().all(|(lo, hi)| lo < hi).then_some(area)
    }

    /// Whether a point is inside the area that every head reaches.
    pub fn reaches(&self, volume_mm: [f64; 3], point: (f64, f64, f64)) -> bool {
        match self.usable_area(volume_mm) {
            Some(a) => {
                let p = [point.0, point.1, point.2];
                a.iter()
                    .zip(p)
                    .all(|((lo, hi), v)| v.is_finite() && v >= *lo && v <= *hi)
            }
            None => false,
        }
    }
}

/// What a filament of the print needs of a nozzle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilamentUse {
    pub slot: u8,
    /// How much of it the print uses, in grams.
    pub grams: f64,
    /// The temperature the filament prints at, in degrees.
    pub nozzle_c: f64,
    /// Whether it wears a nozzle that is not hardened (carbon or glass fibre, glow in the dark).
    pub abrasive: bool,
}

/// What a nozzle is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NozzleSpec {
    pub hardened: bool,
}

/// Shares the filaments among the nozzles so that the change of filament inside one nozzle is the least that is possible: the filaments that use most go first, each to the nozzle
/// with the least load that can take it. An abrasive filament goes only to a hardened nozzle, and two filaments share a nozzle only if their temperatures are within `max_delta_c`
/// degrees. The answer has the slots of each nozzle, in ascending order, one list for each nozzle.
pub fn group_filaments(
    uses: &[FilamentUse],
    nozzles: &[NozzleSpec],
    max_delta_c: f64,
) -> Result<Vec<Vec<u8>>, ToolsetError> {
    if nozzles.is_empty() || nozzles.len() > usize::from(MAX_TOOLS) {
        return Err(ToolsetError::Invalid(format!(
            "the nozzles must be from 1 to {MAX_TOOLS}"
        )));
    }
    if uses.len() > MAX_FILAMENTS {
        return Err(ToolsetError::Invalid(format!(
            "more than {MAX_FILAMENTS} filaments"
        )));
    }
    if !max_delta_c.is_finite() || !(0.0..=200.0).contains(&max_delta_c) {
        return Err(ToolsetError::Invalid(
            "the temperature difference must be from 0 to 200 degrees".to_string(),
        ));
    }
    for (i, u) in uses.iter().enumerate() {
        if !u.grams.is_finite() || u.grams < 0.0 {
            return Err(ToolsetError::Invalid(format!(
                "the filament of the slot {} has a weight that is not a number of grams",
                u.slot
            )));
        }
        if !u.nozzle_c.is_finite() || !(0.0..=500.0).contains(&u.nozzle_c) {
            return Err(ToolsetError::Invalid(format!(
                "the filament of the slot {} has a temperature outside 0 to 500",
                u.slot
            )));
        }
        if uses[..i].iter().any(|o| o.slot == u.slot) {
            return Err(ToolsetError::Invalid(format!(
                "the slot {} is given twice",
                u.slot
            )));
        }
    }
    let mut order: Vec<usize> = (0..uses.len()).collect();
    order.sort_by(|a, b| {
        uses[*b]
            .grams
            .total_cmp(&uses[*a].grams)
            .then(uses[*a].slot.cmp(&uses[*b].slot))
    });
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); nozzles.len()];
    let mut load = vec![0.0_f64; nozzles.len()];
    for i in order {
        let f = &uses[i];
        let mut best: Option<usize> = None;
        for (n, spec) in nozzles.iter().enumerate() {
            if f.abrasive && !spec.hardened {
                continue;
            }
            if groups[n]
                .iter()
                .any(|g| (uses[*g].nozzle_c - f.nozzle_c).abs() > max_delta_c)
            {
                continue;
            }
            if best.is_none_or(|b| load[n] < load[b]) {
                best = Some(n);
            }
        }
        let Some(n) = best else {
            return Err(ToolsetError::Unassignable(f.slot));
        };
        groups[n].push(i);
        load[n] += f.grams;
    }
    Ok(groups
        .into_iter()
        .map(|g| {
            let mut slots: Vec<u8> = g.into_iter().map(|i| uses[i].slot).collect();
            slots.sort_unstable();
            slots
        })
        .collect())
}

/// Which filament each triangle of a model was painted with: runs of triangles in the order of the model, each with a slot (0 is the filament of the object itself).
#[derive(Debug, Clone, PartialEq)]
pub struct PaintMap {
    /// The first triangle of each run, and its slot.
    starts: Vec<(usize, u8)>,
    triangles: usize,
}

impl PaintMap {
    /// A map from runs `(how many triangles, slot)`: they have to add up to the triangles of the model and no slot may be past `max_slot`. Runs of one slot that follow each
    /// other are joined and an empty run is left out.
    pub fn from_runs(
        runs: &[(usize, u8)],
        triangles: usize,
        max_slot: u8,
    ) -> Result<PaintMap, ToolsetError> {
        let mut starts: Vec<(usize, u8)> = Vec::new();
        let mut at = 0usize;
        for (count, slot) in runs {
            if *slot > max_slot {
                return Err(ToolsetError::Invalid(format!(
                    "the slot {slot} is past the last one, {max_slot}"
                )));
            }
            if *count == 0 {
                continue;
            }
            if starts.last().map(|s| s.1) != Some(*slot) {
                starts.push((at, *slot));
            }
            at = at
                .checked_add(*count)
                .ok_or_else(|| ToolsetError::Invalid("the runs are too long".to_string()))?;
        }
        if at != triangles {
            return Err(ToolsetError::Invalid(format!(
                "the runs cover {at} triangles and the model has {triangles}"
            )));
        }
        Ok(PaintMap { starts, triangles })
    }

    /// A model painted with one slot all over.
    pub fn plain(triangles: usize, slot: u8) -> PaintMap {
        PaintMap {
            starts: if triangles == 0 {
                Vec::new()
            } else {
                vec![(0, slot)]
            },
            triangles,
        }
    }

    pub fn triangles(&self) -> usize {
        self.triangles
    }

    /// The slot of a triangle.
    pub fn slot_of(&self, triangle: usize) -> Option<u8> {
        if triangle >= self.triangles {
            return None;
        }
        let k = self.starts.partition_point(|s| s.0 <= triangle);
        self.starts.get(k.checked_sub(1)?).map(|s| s.1)
    }

    /// How many triangles each slot has, for the slots that have any, in ascending order of slot.
    pub fn count_by_slot(&self) -> Vec<(u8, usize)> {
        let mut counts: Vec<(u8, usize)> = Vec::new();
        for (k, (start, slot)) in self.starts.iter().enumerate() {
            let end = self.starts.get(k + 1).map_or(self.triangles, |n| n.0);
            let n = end - start;
            match counts.iter_mut().find(|c| c.0 == *slot) {
                Some(c) => c.1 += n,
                None => counts.push((*slot, n)),
            }
        }
        counts.sort_unstable();
        counts
    }

    /// The slots that some triangle uses, in ascending order.
    pub fn slots_used(&self) -> Vec<u8> {
        self.count_by_slot().into_iter().map(|c| c.0).collect()
    }

    /// Whether the printer has a tool for every slot that is used (the tools are numbered from 0).
    pub fn fits_tools(&self, tools: u8) -> bool {
        self.slots_used().iter().all(|s| *s < tools)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offsets_are_read_checked_and_written_back() {
        let t = Toolset::parse(
            "tool_1 = 18.5, -0.5, 0\n# a comment\ntool_2 = 0, 36, -0.1\n",
            3,
            40.0,
        )
        .unwrap();
        assert_eq!(t.tools(), 3);
        assert_eq!(t.offset(0), Some(Offset::default()));
        assert_eq!(
            t.offset(1),
            Some(Offset {
                x: 18.5,
                y: -0.5,
                z: 0.0
            })
        );
        assert_eq!(t.offset(3), None);
        assert_eq!(Toolset::parse(&t.to_text(), 3, 40.0).unwrap(), t);
        assert_eq!(Toolset::new(3).unwrap().to_text(), "");
    }

    #[test]
    fn what_is_not_an_offset_is_refused_with_its_line() {
        for (text, want) in [
            ("tool_0 = 1, 1, 1\n", "reference"),
            ("tool_3 = 1, 1, 1\n", "3 tools"),
            ("tool_1 = 1, 1, 1\ntool_1 = 2, 2, 2\n", "twice"),
            ("tool_1 = 1, 1\n", "three numbers"),
            ("tool_1 = 1, 1, nan\n", "three numbers"),
            ("tool_1 = 1, one, 1\n", "three numbers"),
            ("tool_1 = 41, 0, 0\n", "past 40"),
            ("tool_1 = 0, -41, 0\n", "past 40"),
            ("nozzle = 1\n", "not a tool"),
            ("tool_x = 1, 1, 1\n", "not a tool"),
            ("tool_1 1, 1, 1\n", "line 1"),
        ] {
            let e = Toolset::parse(text, 3, 40.0).unwrap_err().to_string();
            assert!(e.contains(want), "{text:?} -> {e}");
        }
        assert!(Toolset::parse("", 0, 40.0).is_err());
        assert!(Toolset::parse("", 17, 40.0).is_err());
        assert!(Toolset::parse("", 2, f64::NAN).is_err());
        assert!(Toolset::parse("", 2, 501.0).is_err());
        let e = Toolset::parse("\n\ntool_9 = 1, 1, 1\n", 3, 40.0)
            .unwrap_err()
            .to_string();
        assert!(e.contains("line 3"), "{e}");
    }

    #[test]
    fn the_carriage_goes_where_the_point_less_the_offset_is() {
        let t = Toolset::parse("tool_1 = 18, -2, 0.5\n", 2, 40.0).unwrap();
        assert_eq!(
            t.carriage_for(0, (100.0, 100.0, 10.0)),
            Ok((100.0, 100.0, 10.0))
        );
        assert_eq!(
            t.carriage_for(1, (100.0, 100.0, 10.0)),
            Ok((82.0, 102.0, 9.5))
        );
        assert!(t.carriage_for(2, (1.0, 1.0, 1.0)).is_err());
        assert!(t.carriage_for(0, (f64::NAN, 1.0, 1.0)).is_err());
    }

    #[test]
    fn the_area_that_every_head_reaches_is_the_common_part() {
        let t = Toolset::parse("tool_1 = 18, -2, 0.5\ntool_2 = -5, 10, 0\n", 3, 40.0).unwrap();
        let a = t.usable_area([200.0, 200.0, 250.0]).unwrap();
        // x: from the largest offset (18) to the volume less the smallest (-5), so to 195
        assert_eq!(a[0], (18.0, 195.0));
        assert_eq!(a[1], (10.0, 198.0));
        assert_eq!(a[2], (0.5, 250.0));
        assert!(t.reaches([200.0, 200.0, 250.0], (100.0, 100.0, 10.0)));
        assert!(!t.reaches([200.0, 200.0, 250.0], (10.0, 100.0, 10.0)));
        assert!(!t.reaches([200.0, 200.0, 250.0], (196.0, 100.0, 10.0)));
        assert!(!t.reaches([200.0, 200.0, 250.0], (f64::NAN, 100.0, 10.0)));
        // a head with no offset reaches the whole volume
        let plain = Toolset::new(2).unwrap();
        assert_eq!(
            plain.usable_area([10.0, 20.0, 30.0]).unwrap()[1],
            (0.0, 20.0)
        );
        // offsets that leave nothing in common
        let wide = Toolset::parse("tool_1 = 40, 0, 0\ntool_2 = -40, 0, 0\n", 3, 40.0).unwrap();
        assert!(wide.usable_area([70.0, 70.0, 70.0]).is_none());
        assert!(!wide.reaches([70.0, 70.0, 70.0], (35.0, 35.0, 35.0)));
    }

    fn filament(slot: u8, grams: f64, c: f64, abrasive: bool) -> FilamentUse {
        FilamentUse {
            slot,
            grams,
            nozzle_c: c,
            abrasive,
        }
    }

    const SOFT: NozzleSpec = NozzleSpec { hardened: false };
    const HARD: NozzleSpec = NozzleSpec { hardened: true };

    #[test]
    fn the_filaments_are_shared_by_load_and_an_abrasive_one_goes_to_a_hardened_nozzle() {
        let uses = [
            filament(0, 100.0, 210.0, false),
            filament(1, 80.0, 215.0, false),
            filament(2, 60.0, 220.0, true),
            filament(3, 10.0, 205.0, false),
        ];
        let groups = group_filaments(&uses, &[SOFT, HARD], 30.0).unwrap();
        assert_eq!(groups.len(), 2);
        assert!(groups[1].contains(&2), "{groups:?}");
        let mut all: Vec<u8> = groups.concat();
        all.sort_unstable();
        assert_eq!(all, [0, 1, 2, 3]);
        // the heaviest goes first to the first nozzle, the next to the other, and the light one to the nozzle with the least load
        assert_eq!(groups, [vec![0, 3], vec![1, 2]]);
        assert_eq!(groups, group_filaments(&uses, &[SOFT, HARD], 30.0).unwrap());
    }

    #[test]
    fn temperatures_too_far_apart_do_not_share_a_nozzle() {
        let uses = [
            filament(0, 50.0, 200.0, false),
            filament(1, 40.0, 280.0, false),
        ];
        let g = group_filaments(&uses, &[SOFT, SOFT], 40.0).unwrap();
        assert_eq!(g, [vec![0], vec![1]]);
        // with one nozzle they cannot be shared
        assert_eq!(
            group_filaments(&uses, &[SOFT], 40.0),
            Err(ToolsetError::Unassignable(1))
        );
        assert_eq!(
            group_filaments(&uses, &[SOFT], 100.0).unwrap(),
            [vec![0, 1]]
        );
    }

    #[test]
    fn an_abrasive_filament_with_no_hardened_nozzle_is_refused() {
        let uses = [filament(4, 10.0, 220.0, true)];
        assert_eq!(
            group_filaments(&uses, &[SOFT, SOFT], 30.0),
            Err(ToolsetError::Unassignable(4))
        );
        assert!(ToolsetError::Unassignable(4).to_string().contains("slot 4"));
        assert_eq!(
            group_filaments(&[], &[SOFT], 30.0).unwrap(),
            [Vec::<u8>::new()]
        );
    }

    #[test]
    fn the_input_of_the_grouping_is_checked() {
        let ok = [filament(0, 1.0, 200.0, false)];
        assert!(group_filaments(&ok, &[], 30.0).is_err());
        assert!(group_filaments(&ok, &[SOFT; 17], 30.0).is_err());
        assert!(group_filaments(&ok, &[SOFT], f64::NAN).is_err());
        assert!(group_filaments(&ok, &[SOFT], 201.0).is_err());
        assert!(group_filaments(&[filament(0, -1.0, 200.0, false)], &[SOFT], 30.0).is_err());
        assert!(group_filaments(&[filament(0, f64::NAN, 200.0, false)], &[SOFT], 30.0).is_err());
        assert!(group_filaments(&[filament(0, 1.0, 900.0, false)], &[SOFT], 30.0).is_err());
        let twice = [
            filament(0, 1.0, 200.0, false),
            filament(0, 2.0, 200.0, false),
        ];
        assert!(group_filaments(&twice, &[SOFT], 30.0).is_err());
        let many: Vec<FilamentUse> = (0..65).map(|i| filament(i, 1.0, 200.0, false)).collect();
        assert!(group_filaments(&many, &[SOFT], 30.0).is_err());
    }

    #[test]
    fn a_painted_model_says_the_slot_of_each_triangle() {
        let m = PaintMap::from_runs(&[(10, 0), (5, 2), (0, 1), (5, 2), (20, 1)], 40, 3).unwrap();
        assert_eq!(m.triangles(), 40);
        assert_eq!(m.slot_of(0), Some(0));
        assert_eq!(m.slot_of(9), Some(0));
        assert_eq!(m.slot_of(10), Some(2));
        assert_eq!(m.slot_of(19), Some(2));
        assert_eq!(m.slot_of(20), Some(1));
        assert_eq!(m.slot_of(39), Some(1));
        assert_eq!(m.slot_of(40), None);
        assert_eq!(m.count_by_slot(), [(0, 10), (1, 20), (2, 10)]);
        assert_eq!(m.slots_used(), [0, 1, 2]);
        assert!(m.fits_tools(3));
        assert!(!m.fits_tools(2));
    }

    #[test]
    fn runs_that_do_not_add_up_or_use_a_slot_that_does_not_exist_are_refused() {
        assert!(PaintMap::from_runs(&[(10, 0)], 11, 3).is_err());
        assert!(PaintMap::from_runs(&[(10, 0), (5, 1)], 10, 3).is_err());
        assert!(PaintMap::from_runs(&[(10, 4)], 10, 3).is_err());
        assert!(PaintMap::from_runs(&[(usize::MAX, 0), (2, 0)], 1, 3).is_err());
        let e = PaintMap::from_runs(&[(3, 0)], 4, 1)
            .unwrap_err()
            .to_string();
        assert!(e.contains("3 triangles") && e.contains('4'), "{e}");
    }

    #[test]
    fn a_model_with_one_slot_and_an_empty_model() {
        let one = PaintMap::plain(5, 1);
        assert_eq!(one.slot_of(4), Some(1));
        assert_eq!(one.count_by_slot(), [(1, 5)]);
        let none = PaintMap::plain(0, 1);
        assert_eq!(none.slot_of(0), None);
        assert!(none.slots_used().is_empty());
        assert!(none.fits_tools(1));
        assert_eq!(
            PaintMap::from_runs(&[], 0, 0).unwrap(),
            PaintMap::plain(0, 0)
        );
    }
}
