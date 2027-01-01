// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-core/src/plates.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Several plates and the order of printing one part after another. [`pack`] shares a list of parts among as many plates as they need, in rows (a part is turned a quarter
//! turn when it only fits that way); [`plan_sequential`] orders the parts of one plate for a print in which each one is finished before the next is begun, and tells which
//! ones the head of the printer would hit. Both work on the box that each part takes on the bed (width, depth and height in millimetres), never on the shape, so the answer is the
//! careful one: a part is refused when its box is in the way, even if its shape would not be. Nothing here has been tried on a printer.

use std::fmt;

/// The most parts that are placed in one call.
pub const MAX_PARTS: usize = 10_000;
/// The most plates that one call may use.
pub const MAX_PLATES: usize = 100;

/// The box that a part takes on the bed, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footprint {
    /// The number the caller gives the part (it comes back in the answer).
    pub id: usize,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
}

/// A part on a plate: the corner nearest to the origin of its box, and whether the part was turned a quarter turn (then `width` and `depth` are swapped).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub id: usize,
    pub plate: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub turned: bool,
}

/// Why the parts were not placed.
#[derive(Debug, Clone, PartialEq)]
pub enum PlateError {
    /// A size or a setting that is not a finite number in its range.
    Invalid(String),
    /// A part that does not fit on an empty plate, turned or not.
    TooLarge(usize),
    /// More plates than the call allows.
    TooManyPlates(usize),
}

impl fmt::Display for PlateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlateError::Invalid(s) => f.write_str(s),
            PlateError::TooLarge(id) => write!(f, "the part {id} does not fit on an empty plate"),
            PlateError::TooManyPlates(n) => write!(f, "the parts need more than {n} plates"),
        }
    }
}

impl std::error::Error for PlateError {}

/// A row of parts on a plate.
#[derive(Debug, Clone, Copy)]
struct Row {
    y: f64,
    depth: f64,
    next_x: f64,
}

#[derive(Debug, Clone, Default)]
struct Plate {
    rows: Vec<Row>,
    next_y: f64,
}

impl Plate {
    /// Tries to put a box of `w` by `d` on this plate; gives the place.
    fn put(&mut self, w: f64, d: f64, bed: [f64; 2], gap: f64) -> Option<(f64, f64)> {
        for row in &mut self.rows {
            if row.depth >= d && row.next_x + w <= bed[0] {
                let at = (row.next_x, row.y);
                row.next_x += w + gap;
                return Some(at);
            }
        }
        if self.next_y + d <= bed[1] && w <= bed[0] {
            let y = self.next_y;
            self.rows.push(Row {
                y,
                depth: d,
                next_x: w + gap,
            });
            self.next_y += d + gap;
            return Some((0.0, y));
        }
        None
    }
}

fn finite_positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

/// Shares the parts among plates of `bed` millimetres (x, y) with `gap` millimetres between them, using at most `max_plates` plates. The deepest parts go first, each in the first
/// plate and row where it fits. The answer has the parts in the order they were given.
pub fn pack(
    parts: &[Footprint],
    bed: [f64; 2],
    gap: f64,
    max_plates: usize,
) -> Result<Vec<Placed>, PlateError> {
    if !finite_positive(bed[0]) || !finite_positive(bed[1]) || bed[0] > 5000.0 || bed[1] > 5000.0 {
        return Err(PlateError::Invalid(
            "the bed must be from 0 to 5000 mm on both sides".to_string(),
        ));
    }
    if !gap.is_finite() || !(0.0..=100.0).contains(&gap) {
        return Err(PlateError::Invalid(
            "the gap must be from 0 to 100 mm".to_string(),
        ));
    }
    if max_plates == 0 || max_plates > MAX_PLATES {
        return Err(PlateError::Invalid(format!(
            "the plates must be from 1 to {MAX_PLATES}"
        )));
    }
    if parts.len() > MAX_PARTS {
        return Err(PlateError::Invalid(format!("more than {MAX_PARTS} parts")));
    }
    for p in parts {
        if !finite_positive(p.width) || !finite_positive(p.depth) || !finite_positive(p.height) {
            return Err(PlateError::Invalid(format!(
                "the part {} has a size that is not a positive number",
                p.id
            )));
        }
    }
    // a part is turned only when it does not fit as it is on an empty plate
    let mut boxes: Vec<(usize, f64, f64, bool)> = Vec::with_capacity(parts.len());
    for (i, p) in parts.iter().enumerate() {
        if p.width <= bed[0] && p.depth <= bed[1] {
            boxes.push((i, p.width, p.depth, false));
        } else if p.depth <= bed[0] && p.width <= bed[1] {
            boxes.push((i, p.depth, p.width, true));
        } else {
            return Err(PlateError::TooLarge(p.id));
        }
    }
    // deepest first; equal ones keep the order they came in
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|a, b| {
        boxes[*b]
            .2
            .total_cmp(&boxes[*a].2)
            .then(boxes[*b].1.total_cmp(&boxes[*a].1))
            .then(a.cmp(b))
    });
    let mut plates: Vec<Plate> = Vec::new();
    let mut placed: Vec<Option<Placed>> = vec![None; parts.len()];
    for k in order {
        let (i, w, d, turned) = boxes[k];
        let part = &parts[i];
        let mut found = None;
        for (n, plate) in plates.iter_mut().enumerate() {
            if let Some(at) = plate.put(w, d, bed, gap) {
                found = Some((n, at));
                break;
            }
        }
        if found.is_none() {
            if plates.len() >= max_plates {
                return Err(PlateError::TooManyPlates(max_plates));
            }
            let mut fresh = Plate::default();
            // the part fits on an empty plate: it was checked above
            let at = fresh
                .put(w, d, bed, gap)
                .ok_or(PlateError::TooLarge(part.id))?;
            plates.push(fresh);
            found = Some((plates.len() - 1, at));
        }
        let (plate, (x, y)) = found.ok_or(PlateError::TooLarge(part.id))?;
        placed[i] = Some(Placed {
            id: part.id,
            plate,
            x,
            y,
            width: w,
            depth: d,
            height: part.height,
            turned,
        });
    }
    Ok(placed.into_iter().flatten().collect())
}

/// How far the head of the printer reaches round the nozzle, for a print one part after another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clearance {
    /// The distance from the nozzle that the head takes, in millimetres: another part nearer than this is hit.
    pub radius_mm: f64,
    /// The height above which the head, the gantry or the fan duct would pass over a finished part: a part taller than this cannot stand while another is printed.
    pub height_mm: f64,
}

/// What the head would hit.
#[derive(Debug, Clone, PartialEq)]
pub enum Conflict {
    /// Two parts nearer than the radius of the head (a distance of 0 is a pair whose boxes touch or overlap).
    TooClose {
        a: usize,
        b: usize,
        distance_mm: f64,
    },
    /// A part taller than the clearance that is not the last one printed on its plate.
    TooTall { id: usize, height_mm: f64 },
}

/// The order of printing and what is in the way.
#[derive(Debug, Clone, PartialEq)]
pub struct SequentialPlan {
    /// The ids in the order they are printed: the lowest first, so the tallest is the last and has nothing to hit afterwards.
    pub order: Vec<usize>,
    pub conflicts: Vec<Conflict>,
}

/// The distance between the boxes of two parts, in millimetres (0 when they touch or overlap).
pub fn gap_between(a: &Placed, b: &Placed) -> f64 {
    let dx = (a.x - (b.x + b.width)).max(b.x - (a.x + a.width)).max(0.0);
    let dy = (a.y - (b.y + b.depth)).max(b.y - (a.y + a.depth)).max(0.0);
    dx.hypot(dy)
}

/// Orders the parts of one plate for printing one after another and lists what the head would hit. Only the parts on the same plate are compared.
pub fn plan_sequential(
    parts: &[Placed],
    clearance: &Clearance,
) -> Result<SequentialPlan, PlateError> {
    if !finite_positive(clearance.radius_mm) || !finite_positive(clearance.height_mm) {
        return Err(PlateError::Invalid(
            "the radius and the height of the head must be positive numbers".to_string(),
        ));
    }
    if parts.len() > MAX_PARTS {
        return Err(PlateError::Invalid(format!("more than {MAX_PARTS} parts")));
    }
    let mut order: Vec<&Placed> = parts.iter().collect();
    order.sort_by(|a, b| a.height.total_cmp(&b.height).then(a.id.cmp(&b.id)));
    let mut conflicts = Vec::new();
    for (k, a) in order.iter().enumerate() {
        // the last part of each plate has nothing to pass over afterwards
        let more = order[k + 1..].iter().any(|b| b.plate == a.plate);
        if more && a.height > clearance.height_mm {
            conflicts.push(Conflict::TooTall {
                id: a.id,
                height_mm: a.height,
            });
        }
        for b in &order[k + 1..] {
            if a.plate != b.plate {
                continue;
            }
            let d = gap_between(a, b);
            if d < clearance.radius_mm {
                conflicts.push(Conflict::TooClose {
                    a: a.id,
                    b: b.id,
                    distance_mm: d,
                });
            }
        }
    }
    Ok(SequentialPlan {
        order: order.iter().map(|p| p.id).collect(),
        conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: usize, w: f64, d: f64, h: f64) -> Footprint {
        Footprint {
            id,
            width: w,
            depth: d,
            height: h,
        }
    }

    fn on_plate(id: usize, x: f64, y: f64, w: f64, d: f64, h: f64) -> Placed {
        Placed {
            id,
            plate: 0,
            x,
            y,
            width: w,
            depth: d,
            height: h,
            turned: false,
        }
    }

    /// No two parts of a plate overlap, none leaves the bed and the gap is kept.
    fn assert_valid(placed: &[Placed], bed: [f64; 2], gap: f64) {
        for p in placed {
            assert!(p.x >= 0.0 && p.y >= 0.0, "{p:?}");
            assert!(p.x + p.width <= bed[0] + 1e-9, "{p:?}");
            assert!(p.y + p.depth <= bed[1] + 1e-9, "{p:?}");
        }
        for (i, a) in placed.iter().enumerate() {
            for b in &placed[i + 1..] {
                if a.plate == b.plate {
                    assert!(gap_between(a, b) >= gap - 1e-9, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn parts_that_fit_share_one_plate_in_rows() {
        let parts: Vec<Footprint> = (0..6).map(|i| part(i, 50.0, 40.0, 10.0)).collect();
        let placed = pack(&parts, [220.0, 220.0], 5.0, 4).unwrap();
        assert_eq!(placed.len(), 6);
        assert!(placed.iter().all(|p| p.plate == 0 && !p.turned));
        assert_valid(&placed, [220.0, 220.0], 5.0);
        // the answer follows the order of the parts
        assert_eq!(
            placed.iter().map(|p| p.id).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5]
        );
        // four fit in the first row: 4 * 50 + 3 * 5 = 215
        assert_eq!(placed.iter().filter(|p| p.y == 0.0).count(), 4);
    }

    #[test]
    fn parts_that_do_not_fit_go_to_the_next_plate() {
        let parts: Vec<Footprint> = (0..5).map(|i| part(i, 100.0, 100.0, 5.0)).collect();
        let placed = pack(&parts, [210.0, 210.0], 5.0, 3).unwrap();
        assert_valid(&placed, [210.0, 210.0], 5.0);
        let plates = placed.iter().map(|p| p.plate).max().unwrap() + 1;
        assert_eq!(plates, 2, "four to a plate");
        assert_eq!(placed.iter().filter(|p| p.plate == 0).count(), 4);
        assert!(matches!(
            pack(&parts, [210.0, 210.0], 5.0, 1),
            Err(PlateError::TooManyPlates(1))
        ));
    }

    #[test]
    fn a_part_is_turned_only_when_it_has_to_be() {
        let placed = pack(&[part(7, 250.0, 100.0, 10.0)], [120.0, 300.0], 0.0, 1).unwrap();
        assert!(placed[0].turned);
        assert_eq!((placed[0].width, placed[0].depth), (100.0, 250.0));
        let placed = pack(&[part(7, 100.0, 250.0, 10.0)], [120.0, 300.0], 0.0, 1).unwrap();
        assert!(!placed[0].turned);
        assert_eq!(
            pack(&[part(3, 400.0, 400.0, 1.0)], [300.0, 300.0], 0.0, 5),
            Err(PlateError::TooLarge(3))
        );
    }

    #[test]
    fn a_part_the_size_of_the_bed_takes_a_plate_of_its_own() {
        let parts = [part(0, 100.0, 100.0, 1.0), part(1, 100.0, 100.0, 1.0)];
        let placed = pack(&parts, [100.0, 100.0], 5.0, 5).unwrap();
        assert_eq!((placed[0].plate, placed[1].plate), (0, 1));
        assert_eq!((placed[1].x, placed[1].y), (0.0, 0.0));
    }

    #[test]
    fn mixed_sizes_never_overlap_and_the_same_input_gives_the_same_answer() {
        let mut parts = Vec::new();
        let mut seed = 12345u64;
        for i in 0..60 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let w = 10.0 + ((seed >> 33) % 60) as f64;
            let d = 10.0 + ((seed >> 40) % 60) as f64;
            parts.push(part(i, w, d, 5.0));
        }
        let bed = [200.0, 180.0];
        let a = pack(&parts, bed, 4.0, 20).unwrap();
        let b = pack(&parts, bed, 4.0, 20).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.len(), 60);
        assert_valid(&a, bed, 4.0);
    }

    #[test]
    fn what_is_not_a_size_is_refused() {
        let ok = [part(0, 10.0, 10.0, 10.0)];
        let bed = [100.0, 100.0];
        assert!(pack(&ok, [0.0, 100.0], 1.0, 1).is_err());
        assert!(pack(&ok, [f64::NAN, 100.0], 1.0, 1).is_err());
        assert!(pack(&ok, [6000.0, 100.0], 1.0, 1).is_err());
        assert!(pack(&ok, bed, -1.0, 1).is_err());
        assert!(pack(&ok, bed, f64::INFINITY, 1).is_err());
        assert!(pack(&ok, bed, 1.0, 0).is_err());
        assert!(pack(&ok, bed, 1.0, 101).is_err());
        assert!(pack(&[part(0, 0.0, 10.0, 10.0)], bed, 1.0, 1).is_err());
        assert!(pack(&[part(0, 10.0, f64::NAN, 10.0)], bed, 1.0, 1).is_err());
        assert!(pack(&[part(0, 10.0, 10.0, -1.0)], bed, 1.0, 1).is_err());
        assert_eq!(pack(&[], bed, 1.0, 1).unwrap(), []);
    }

    #[test]
    fn the_lowest_part_goes_first_and_the_tallest_may_be_above_the_head() {
        let clearance = Clearance {
            radius_mm: 20.0,
            height_mm: 40.0,
        };
        let parts = [
            on_plate(1, 0.0, 0.0, 30.0, 30.0, 35.0),
            on_plate(2, 100.0, 0.0, 30.0, 30.0, 10.0),
            on_plate(3, 200.0, 0.0, 30.0, 30.0, 90.0),
        ];
        let plan = plan_sequential(&parts, &clearance).unwrap();
        assert_eq!(plan.order, [2, 1, 3]);
        assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    }

    #[test]
    fn a_tall_part_that_is_not_the_last_and_parts_too_close_are_told() {
        let clearance = Clearance {
            radius_mm: 20.0,
            height_mm: 40.0,
        };
        let parts = [
            on_plate(1, 0.0, 0.0, 30.0, 30.0, 50.0),
            on_plate(2, 40.0, 0.0, 30.0, 30.0, 60.0),
        ];
        let plan = plan_sequential(&parts, &clearance).unwrap();
        assert_eq!(plan.order, [1, 2]);
        assert!(plan.conflicts.contains(&Conflict::TooTall {
            id: 1,
            height_mm: 50.0
        }));
        assert!(plan.conflicts.contains(&Conflict::TooClose {
            a: 1,
            b: 2,
            distance_mm: 10.0
        }));
        assert_eq!(plan.conflicts.len(), 2, "the last part is not too tall");
    }

    #[test]
    fn the_last_part_of_each_plate_is_not_too_tall() {
        let clearance = Clearance {
            radius_mm: 20.0,
            height_mm: 40.0,
        };
        let mut second = on_plate(2, 0.0, 0.0, 30.0, 30.0, 60.0);
        second.plate = 1;
        let parts = [on_plate(1, 0.0, 0.0, 30.0, 30.0, 50.0), second];
        let plan = plan_sequential(&parts, &clearance).unwrap();
        assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    }

    #[test]
    fn touching_and_overlapping_boxes_are_at_zero() {
        let a = on_plate(1, 0.0, 0.0, 10.0, 10.0, 1.0);
        let touching = on_plate(2, 10.0, 0.0, 10.0, 10.0, 1.0);
        let over = on_plate(3, 5.0, 5.0, 10.0, 10.0, 1.0);
        let diagonal = on_plate(4, 13.0, 14.0, 10.0, 10.0, 1.0);
        assert_eq!(gap_between(&a, &touching), 0.0);
        assert_eq!(gap_between(&a, &over), 0.0);
        assert_eq!(gap_between(&a, &diagonal), 5.0);
        assert_eq!(gap_between(&diagonal, &a), 5.0);
    }

    #[test]
    fn parts_on_other_plates_are_not_compared_and_bad_settings_are_refused() {
        let clearance = Clearance {
            radius_mm: 20.0,
            height_mm: 40.0,
        };
        let mut far = on_plate(2, 0.0, 0.0, 30.0, 30.0, 10.0);
        far.plate = 1;
        let parts = [on_plate(1, 0.0, 0.0, 30.0, 30.0, 10.0), far];
        assert!(plan_sequential(&parts, &clearance)
            .unwrap()
            .conflicts
            .is_empty());
        for bad in [
            Clearance {
                radius_mm: 0.0,
                height_mm: 40.0,
            },
            Clearance {
                radius_mm: f64::NAN,
                height_mm: 40.0,
            },
            Clearance {
                radius_mm: 20.0,
                height_mm: -1.0,
            },
        ] {
            assert!(plan_sequential(&parts, &bad).is_err());
        }
        assert!(plan_sequential(&[], &clearance).unwrap().order.is_empty());
    }

    #[test]
    fn the_errors_say_what_is_wrong() {
        assert!(PlateError::TooLarge(4).to_string().contains("part 4"));
        assert!(PlateError::TooManyPlates(3).to_string().contains('3'));
        assert!(PlateError::Invalid("x".into()).to_string() == "x");
    }
}
