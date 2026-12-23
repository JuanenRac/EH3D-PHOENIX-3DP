// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-slicer/src/collide.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A simulator of collisions by shape, for a print of several parts one after another. Each finished part is a map of heights: how high the plan of that part reaches over each
//! cell of the bed, with its brim and its supports. The head is a profile of steps above the tip of the nozzle (the nozzle, the block of the heater and the duct of the fan, each
//! as a rectangle that begins at some height over the tip), and the gantry is one more step that reaches across the whole width of the bed. While a part is printed, at every
//! point of every layer, the head is put there: if a finished part reaches above where a step of the head begins, over any cell that step covers, that is a collision.
//!
//! The moves between two lines of a layer are looked at too, at the height of the layer (a lift of the nozzle would only make them safer).
//!
//! The parts are printed from the lowest to the tallest, so the tallest has nothing to hit afterwards. The figures of the head are the ones of the settings; the ones given by
//! default are careful guesses and not from a maker: the owner sets them for the printer. Nothing has been tried on a
//! printer.

use crate::error::SliceError;
use crate::plan::Plan;
use p3dp_core::{kv, CoreError};
use std::collections::BTreeSet;

/// The most cells of a map of heights.
pub const MAX_CELLS: usize = 4_000_000;

/// A step of the profile of the head: from this height over the tip of the nozzle upwards, the head reaches this far from the nozzle on each side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub z_from_mm: f64,
    pub half_x_mm: f64,
    pub half_y_mm: f64,
}

/// The settings of the simulator.
#[derive(Debug, Clone, PartialEq)]
pub struct CollisionConfig {
    /// The profile of the head; the first step begins at 0 (the tip).
    pub sections: Vec<Section>,
    /// The height over the tip at which the gantry crosses the bed, and how far it reaches each side of the nozzle in y. A depth of 0 means there is no gantry to look at.
    pub gantry_z_mm: f64,
    pub gantry_half_y_mm: f64,
    /// The side of a cell of the maps.
    pub cell_mm: f64,
    /// A distance added to every step, as a margin of safety.
    pub margin_mm: f64,
    /// The most collisions that are listed.
    pub max_conflicts: usize,
}

const KEYS: [&str; 6] = [
    "head_sections",
    "gantry_z_mm",
    "gantry_half_y_mm",
    "cell_mm",
    "margin_mm",
    "max_conflicts",
];

impl Default for CollisionConfig {
    fn default() -> CollisionConfig {
        CollisionConfig {
            sections: vec![
                Section {
                    z_from_mm: 0.0,
                    half_x_mm: 8.0,
                    half_y_mm: 8.0,
                },
                Section {
                    z_from_mm: 5.0,
                    half_x_mm: 25.0,
                    half_y_mm: 25.0,
                },
            ],
            gantry_z_mm: 40.0,
            gantry_half_y_mm: 12.0,
            cell_mm: 2.0,
            margin_mm: 1.0,
            max_conflicts: 50,
        }
    }
}

fn sections_text(s: &[Section]) -> String {
    s.iter()
        .map(|x| format!("{}:{}:{}", x.z_from_mm, x.half_x_mm, x.half_y_mm))
        .collect::<Vec<_>>()
        .join(",")
}

/// The steps of a list `z:half_x:half_y,z:half_x:half_y`. The first begins at 0 and the heights rise.
pub fn parse_sections(text: &str) -> Result<Vec<Section>, CoreError> {
    let bad = |w: &str| {
        CoreError::Invalid(format!(
            "head_sections: {w:?} is not z:half_x:half_y in millimetres"
        ))
    };
    let mut out: Vec<Section> = Vec::new();
    for word in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let nums: Vec<f64> = word
            .split(':')
            .map(|n| n.trim().parse::<f64>().map_err(|_| bad(word)))
            .collect::<Result<_, _>>()?;
        let [z, hx, hy] = nums[..] else {
            return Err(bad(word));
        };
        if !(z.is_finite() && hx.is_finite() && hy.is_finite())
            || !(0.0..=1000.0).contains(&z)
            || !(0.0..=1000.0).contains(&hx)
            || !(0.0..=1000.0).contains(&hy)
        {
            return Err(bad(word));
        }
        if let Some(last) = out.last() {
            if z <= last.z_from_mm {
                return Err(CoreError::Invalid(
                    "head_sections: the heights must rise".to_string(),
                ));
            }
        } else if z != 0.0 {
            return Err(CoreError::Invalid(
                "head_sections: the first step begins at 0, the tip of the nozzle".to_string(),
            ));
        }
        out.push(Section {
            z_from_mm: z,
            half_x_mm: hx,
            half_y_mm: hy,
        });
    }
    if out.is_empty() {
        return Err(CoreError::Invalid(
            "head_sections: there is no step".to_string(),
        ));
    }
    Ok(out)
}

impl CollisionConfig {
    /// Sets one key; an unknown key or a value out of its range is an error that names the key.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), CoreError> {
        let f = |lo: f64, hi: f64| kv::float_in(key, value, lo, hi);
        match key {
            "head_sections" => self.sections = parse_sections(value)?,
            "gantry_z_mm" => self.gantry_z_mm = f(0.0, 1000.0)?,
            "gantry_half_y_mm" => self.gantry_half_y_mm = f(0.0, 1000.0)?,
            "cell_mm" => self.cell_mm = f(0.5, 20.0)?,
            "margin_mm" => self.margin_mm = f(0.0, 100.0)?,
            "max_conflicts" => self.max_conflicts = kv::int_in(key, value, 1, 100_000)? as usize,
            other => {
                return Err(CoreError::Invalid(format!(
                    "{other}: not a setting of the simulator of collisions"
                )))
            }
        }
        Ok(())
    }

    fn value_of(&self, key: &str) -> Option<String> {
        Some(match key {
            "head_sections" => sections_text(&self.sections),
            "gantry_z_mm" => self.gantry_z_mm.to_string(),
            "gantry_half_y_mm" => self.gantry_half_y_mm.to_string(),
            "cell_mm" => self.cell_mm.to_string(),
            "margin_mm" => self.margin_mm.to_string(),
            "max_conflicts" => self.max_conflicts.to_string(),
            _ => return None,
        })
    }

    /// Every key with its value, to be read back by [`CollisionConfig::from_text`].
    pub fn to_text(&self) -> String {
        KEYS.iter()
            .filter_map(|k| self.value_of(k).map(|v| format!("{k} = {v}\n")))
            .collect()
    }

    /// Reads a file of settings; the first mistake is the answer, with its line.
    pub fn from_text(text: &str) -> Result<CollisionConfig, CoreError> {
        let mut c = CollisionConfig::default();
        for e in kv::parse(text)? {
            c.set(&e.key, &e.value)
                .map_err(|err| CoreError::Invalid(format!("line {}: {err}", e.line)))?;
        }
        Ok(c)
    }
}

/// How high a part reaches over each cell of the bed.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightMap {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    tops: Vec<f64>,
}

impl HeightMap {
    /// The map of a plan: every line of every layer marks the cells it covers (half its width to each side) with the height of the top of its layer.
    pub fn from_plan(plan: &Plan, cell_mm: f64) -> Result<HeightMap, SliceError> {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for l in &plan.layers {
            for p in &l.paths {
                let r = p.width_mm / 2.0;
                for q in &p.points {
                    for k in 0..2 {
                        lo[k] = lo[k].min(q[k] - r);
                        hi[k] = hi[k].max(q[k] + r);
                    }
                }
            }
        }
        if !lo.iter().chain(hi.iter()).all(|v| v.is_finite()) {
            return Ok(HeightMap {
                x0: 0.0,
                y0: 0.0,
                cell: cell_mm,
                nx: 0,
                ny: 0,
                tops: Vec::new(),
            });
        }
        let nx = ((hi[0] - lo[0]) / cell_mm).floor() as usize + 1;
        let ny = ((hi[1] - lo[1]) / cell_mm).floor() as usize + 1;
        if nx.saturating_mul(ny) > MAX_CELLS {
            return Err(SliceError::Config(format!(
                "collisions: the map of heights would have {nx} by {ny} cells: make cell_mm larger"
            )));
        }
        let mut map = HeightMap {
            x0: lo[0],
            y0: lo[1],
            cell: cell_mm,
            nx,
            ny,
            tops: vec![0.0; nx * ny],
        };
        for l in &plan.layers {
            for p in &l.paths {
                let r = p.width_mm / 2.0;
                let closing = p.closed.then(|| p.points.first()).flatten();
                let mut pts = p.points.iter().chain(closing);
                let Some(mut from) = pts.next() else {
                    continue;
                };
                map.mark(*from, r, l.z_mm);
                for to in pts {
                    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
                    let steps = (len / (cell_mm / 2.0)).ceil().max(1.0) as usize;
                    for i in 1..=steps {
                        let t = i as f64 / steps as f64;
                        map.mark(
                            [
                                from[0] + (to[0] - from[0]) * t,
                                from[1] + (to[1] - from[1]) * t,
                            ],
                            r,
                            l.z_mm,
                        );
                    }
                    from = to;
                }
            }
        }
        Ok(map)
    }

    fn cell_of(&self, v: f64, origin: f64) -> i64 {
        ((v - origin) / self.cell).floor() as i64
    }

    fn mark(&mut self, at: [f64; 2], r: f64, z: f64) {
        let (i0, i1) = (
            self.cell_of(at[0] - r, self.x0).max(0),
            self.cell_of(at[0] + r, self.x0).min(self.nx as i64 - 1),
        );
        let (j0, j1) = (
            self.cell_of(at[1] - r, self.y0).max(0),
            self.cell_of(at[1] + r, self.y0).min(self.ny as i64 - 1),
        );
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = j as usize * self.nx + i as usize;
                if self.tops[k] < z {
                    self.tops[k] = z;
                }
            }
        }
    }

    /// How high the part reaches at a point of the bed (0 where it is not).
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let (i, j) = (self.cell_of(x, self.x0), self.cell_of(y, self.y0));
        if i < 0 || j < 0 || i >= self.nx as i64 || j >= self.ny as i64 {
            return 0.0;
        }
        self.tops[j as usize * self.nx + i as usize]
    }

    /// The highest the part reaches over the rectangle `x0..x1`, `y0..y1` (0 when it is not over it).
    pub fn highest_in(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> f64 {
        if self.nx == 0 {
            return 0.0;
        }
        let (i0, i1) = (
            self.cell_of(x0, self.x0).max(0),
            self.cell_of(x1, self.x0).min(self.nx as i64 - 1),
        );
        let (j0, j1) = (
            self.cell_of(y0, self.y0).max(0),
            self.cell_of(y1, self.y0).min(self.ny as i64 - 1),
        );
        let mut best = 0.0f64;
        for j in j0..=j1 {
            for i in i0..=i1 {
                best = best.max(self.tops[j as usize * self.nx + i as usize]);
            }
        }
        best
    }

    /// The height of the tallest cell.
    pub fn top(&self) -> f64 {
        self.tops.iter().copied().fold(0.0, f64::max)
    }
}

/// A part of the plate: its number and its plan, with the places of the bed.
#[derive(Debug, Clone, Copy)]
pub struct Part<'a> {
    pub id: usize,
    pub plan: &'a Plan,
}

/// What the head hits.
#[derive(Debug, Clone, PartialEq)]
pub struct Collision {
    /// The part being printed and the finished part it would hit.
    pub printing: usize,
    pub finished: usize,
    /// The layer of the part being printed, the height of its nozzle, and the point of the nozzle.
    pub layer: usize,
    pub z_mm: f64,
    pub at: [f64; 2],
    /// How high the finished part reaches in the way, and the step of the head that meets it (`None` is the gantry).
    pub reaches_mm: f64,
    pub step: Option<usize>,
}

/// The order of printing one part after another: the lowest first, the tallest last.
pub fn print_order(parts: &[Part<'_>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|a, b| {
        parts[*a]
            .plan
            .height_mm()
            .total_cmp(&parts[*b].plan.height_mm())
            .then(parts[*a].id.cmp(&parts[*b].id))
    });
    order
}

/// What the head hits when the parts are printed in the order of [`print_order`]. At most `max_conflicts` are listed, the first one found for each pair of parts and step.
pub fn check_sequence(
    parts: &[Part<'_>],
    cfg: &CollisionConfig,
) -> Result<(Vec<usize>, Vec<Collision>), SliceError> {
    let order = print_order(parts);
    let maps: Vec<HeightMap> = parts
        .iter()
        .map(|p| HeightMap::from_plan(p.plan, cfg.cell_mm))
        .collect::<Result<_, _>>()?;
    let mut seen: BTreeSet<(usize, usize, Option<usize>)> = BTreeSet::new();
    let mut found = Vec::new();
    let m = cfg.margin_mm;
    for (k, &now) in order.iter().enumerate() {
        let finished = &order[..k];
        if finished.is_empty() {
            continue;
        }
        for layer in &parts[now].plan.layers {
            // the cells the lines of the layer cover, each once
            let mut cells: BTreeSet<(i64, i64)> = BTreeSet::new();
            let mut points: Vec<[f64; 2]> = Vec::new();
            // where the nozzle is left by the line before
            let mut last: Option<[f64; 2]> = None;
            for p in &layer.paths {
                let closing = p.closed.then(|| p.points.first()).flatten();
                let mut pts = p.points.iter().chain(closing);
                let Some(mut from) = pts.next() else {
                    continue;
                };
                let mut put = |q: [f64; 2]| {
                    let c = (
                        (q[0] / cfg.cell_mm).floor() as i64,
                        (q[1] / cfg.cell_mm).floor() as i64,
                    );
                    if cells.insert(c) {
                        points.push(q);
                    }
                };
                if let Some(a) = last {
                    let steps = ((from[0] - a[0]).hypot(from[1] - a[1]) / cfg.cell_mm)
                        .ceil()
                        .max(1.0) as usize;
                    for i in 1..steps {
                        let t = i as f64 / steps as f64;
                        put([a[0] + (from[0] - a[0]) * t, a[1] + (from[1] - a[1]) * t]);
                    }
                }
                put(*from);
                for to in pts {
                    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
                    let steps = (len / cfg.cell_mm).ceil().max(1.0) as usize;
                    for i in 1..=steps {
                        let t = i as f64 / steps as f64;
                        put([
                            from[0] + (to[0] - from[0]) * t,
                            from[1] + (to[1] - from[1]) * t,
                        ]);
                    }
                    from = to;
                }
                last = Some(*from);
            }
            for q in &points {
                for &f in finished {
                    let steps = cfg.sections.iter().enumerate().map(|(i, s)| {
                        (
                            Some(i),
                            s.z_from_mm,
                            [q[0] - s.half_x_mm - m, q[0] + s.half_x_mm + m],
                            [q[1] - s.half_y_mm - m, q[1] + s.half_y_mm + m],
                        )
                    });
                    let gantry = (cfg.gantry_half_y_mm > 0.0).then(|| {
                        (
                            None,
                            cfg.gantry_z_mm,
                            [f64::MIN / 4.0, f64::MAX / 4.0],
                            [
                                q[1] - cfg.gantry_half_y_mm - m,
                                q[1] + cfg.gantry_half_y_mm + m,
                            ],
                        )
                    });
                    for (step, z_from, xs, ys) in steps.chain(gantry) {
                        if seen.contains(&(parts[now].id, parts[f].id, step)) {
                            continue;
                        }
                        let reach = maps[f].highest_in(xs[0], xs[1], ys[0], ys[1]);
                        if reach > layer.z_mm + z_from + 1e-9 {
                            seen.insert((parts[now].id, parts[f].id, step));
                            found.push(Collision {
                                printing: parts[now].id,
                                finished: parts[f].id,
                                layer: layer.index,
                                z_mm: layer.z_mm,
                                at: *q,
                                reaches_mm: reach,
                                step,
                            });
                            if found.len() >= cfg.max_conflicts {
                                return Ok((order.iter().map(|i| parts[*i].id).collect(), found));
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((order.iter().map(|i| parts[*i].id).collect(), found))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Placement, SliceConfig};
    use crate::plan::{plan, Machine};
    use p3dp_core::mesh::{cube, Mesh, Point3};
    use p3dp_core::{Dialect, TempLimits};

    fn machine() -> Machine {
        Machine {
            id: "test".into(),
            dialect: Dialect::Klipper,
            volume_mm: [300.0, 300.0, 300.0],
            limits: TempLimits {
                nozzle_c: 300.0,
                bed_c: 100.0,
                chamber_c: None,
            },
        }
    }

    /// A box of 20 by 20 by `height` millimetres with its corner at (x, y).
    fn part_at(x: f64, y: f64, height: f64) -> Mesh {
        let c = cube(20.0);
        Mesh {
            vertices: c
                .vertices
                .iter()
                .map(|v| {
                    let [a, b, z] = v.mm();
                    Point3::from_mm(a + x, b + y, z * height / 20.0).unwrap()
                })
                .collect(),
            triangles: c.triangles.clone(),
        }
    }

    fn slice_at(x: f64, y: f64, height: f64) -> Plan {
        let cfg = SliceConfig {
            placement: Placement::Origin,
            ..SliceConfig::default()
        };
        plan(&part_at(x, y, height), &machine(), &cfg).unwrap()
    }

    #[test]
    fn the_settings_are_read_checked_and_written_back() {
        let c = CollisionConfig::default();
        assert_eq!(CollisionConfig::from_text(&c.to_text()).unwrap(), c);
        assert_eq!(c.to_text().lines().count(), KEYS.len());
        let c =
            CollisionConfig::from_text("head_sections = 0:5:5, 8:30:20\ngantry_half_y_mm = 0\n")
                .unwrap();
        assert_eq!(c.sections.len(), 2);
        assert_eq!(c.sections[1].half_y_mm, 20.0);
        for (bad, want) in [
            ("head_sections = 3:5:5", "begins at 0"),
            ("head_sections = 0:5:5, 0:6:6", "must rise"),
            ("head_sections = 0:5", "z:half_x:half_y"),
            ("head_sections = ", "head_sections"),
            ("cell_mm = 0.1", "cell_mm"),
            ("gantry = on", "gantry"),
        ] {
            let e = CollisionConfig::from_text(bad).unwrap_err().to_string();
            assert!(e.contains(want), "{bad}: {e}");
        }
    }

    #[test]
    fn the_map_of_a_part_has_its_height_where_it_is_and_nothing_elsewhere() {
        let p = slice_at(50.0, 50.0, 30.0);
        let m = HeightMap::from_plan(&p, 2.0).unwrap();
        assert!(
            (m.at(60.0, 60.0) - 30.0).abs() < 0.3,
            "{}",
            m.at(60.0, 60.0)
        );
        assert_eq!(m.at(20.0, 20.0), 0.0);
        assert!((m.top() - 30.0).abs() < 0.3);
        assert!(m.highest_in(0.0, 40.0, 0.0, 40.0) < 1e-9);
        assert!(m.highest_in(0.0, 55.0, 0.0, 55.0) > 20.0);
    }

    #[test]
    fn a_move_between_two_lines_that_crosses_a_finished_part_is_a_collision() {
        let finished = slice_at(100.0, 100.0, 2.0);
        let mut printing = slice_at(200.0, 200.0, 50.0);
        let line = |x: f64| crate::plan::Path {
            kind: printing.layers[0].paths[0].kind,
            points: vec![[x, 110.0], [x + 1.0, 110.0]],
            closed: false,
            width_mm: 0.4,
        };
        let lines = vec![line(50.0), line(170.0)];
        printing.layers[0].paths = lines;
        let parts = [
            Part {
                id: 1,
                plan: &finished,
            },
            Part {
                id: 2,
                plan: &printing,
            },
        ];
        let cfg = CollisionConfig {
            gantry_half_y_mm: 0.0,
            ..CollisionConfig::default()
        };
        let (_, hits) = check_sequence(&parts, &cfg).unwrap();
        let first = hits
            .iter()
            .find(|h| h.layer == 0)
            .expect("a hit on the move");
        assert!(first.at[0] > 60.0 && first.at[0] < 160.0, "{first:?}");
    }

    #[test]
    fn the_lowest_part_goes_first_and_a_far_part_is_not_hit() {
        let low = slice_at(30.0, 100.0, 20.0);
        let tall = slice_at(200.0, 100.0, 60.0);
        let parts = [Part { id: 7, plan: &tall }, Part { id: 3, plan: &low }];
        let (order, hits) = check_sequence(&parts, &CollisionConfig::default()).unwrap();
        assert_eq!(order, [3, 7]);
        // 150 mm apart: the head is 25 mm wide, and the gantry is not reached by a part of 20 mm
        assert!(hits.is_empty(), "{hits:?}");
    }

    #[test]
    fn a_near_part_is_hit_by_the_body_of_the_head_and_not_by_the_tip() {
        // 15 mm between the parts: the tip (8 mm) does not reach, the body (25 mm) does; a cell of the map is 2 mm, so the answer errs on the careful side
        let low = slice_at(30.0, 100.0, 20.0);
        let tall = slice_at(65.0, 100.0, 60.0);
        let parts = [Part { id: 1, plan: &low }, Part { id: 2, plan: &tall }];
        let (_, hits) = check_sequence(&parts, &CollisionConfig::default()).unwrap();
        assert!(!hits.is_empty());
        let h = &hits[0];
        assert_eq!((h.printing, h.finished), (2, 1));
        assert!(hits.iter().all(|h| h.step != Some(0)), "{hits:?}");
        assert!(hits.iter().any(|h| h.step == Some(1)));
        assert!((h.reaches_mm - 20.0).abs() < 0.3);
        // a smaller block of the heater, and a margin that is not needed: no collision
        let cfg = CollisionConfig {
            sections: parse_sections("0:8:8,5:12:12").unwrap(),
            margin_mm: 0.0,
            ..CollisionConfig::default()
        };
        let (_, none) = check_sequence(&parts, &cfg).unwrap();
        assert!(none.is_empty(), "{none:?}");
        // and a head whose tip is wide enough hits it at the first layers
        let wide = CollisionConfig {
            sections: parse_sections("0:14:14").unwrap(),
            ..CollisionConfig::default()
        };
        let (_, tip) = check_sequence(&parts, &wide).unwrap();
        assert!(tip.iter().any(|h| h.step == Some(0)), "{tip:?}");
    }

    #[test]
    fn the_gantry_crosses_the_whole_bed_in_the_band_of_the_nozzle() {
        // two parts of 60 mm: the second is printed with the first finished, and the beam is 40 mm over the tip
        let a = slice_at(30.0, 100.0, 60.0);
        let same_band = slice_at(220.0, 100.0, 60.0);
        let other_band = slice_at(220.0, 200.0, 60.0);
        let cfg = CollisionConfig::default();
        let (_, hits) = check_sequence(
            &[
                Part { id: 1, plan: &a },
                Part {
                    id: 2,
                    plan: &same_band,
                },
            ],
            &cfg,
        )
        .unwrap();
        assert!(
            !hits.is_empty() && hits.iter().all(|h| h.step.is_none()),
            "{hits:?}"
        );
        assert!(hits[0].z_mm < 20.0 + 1e-6);
        let (_, none) = check_sequence(
            &[
                Part { id: 1, plan: &a },
                Part {
                    id: 2,
                    plan: &other_band,
                },
            ],
            &cfg,
        )
        .unwrap();
        assert!(none.is_empty(), "{none:?}");
        // without a gantry to look at
        let off = CollisionConfig {
            gantry_half_y_mm: 0.0,
            ..cfg
        };
        let (_, none) = check_sequence(
            &[
                Part { id: 1, plan: &a },
                Part {
                    id: 2,
                    plan: &same_band,
                },
            ],
            &off,
        )
        .unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn the_list_is_cut_at_the_most_asked_and_one_part_alone_hits_nothing() {
        let low = slice_at(30.0, 100.0, 20.0);
        let tall = slice_at(65.0, 100.0, 60.0);
        let parts = [Part { id: 1, plan: &low }, Part { id: 2, plan: &tall }];
        let cfg = CollisionConfig {
            max_conflicts: 1,
            ..CollisionConfig::default()
        };
        assert_eq!(check_sequence(&parts, &cfg).unwrap().1.len(), 1);
        assert!(check_sequence(&parts[..1], &cfg).unwrap().1.is_empty());
        assert!(check_sequence(&[], &cfg).unwrap().1.is_empty());
    }
}
