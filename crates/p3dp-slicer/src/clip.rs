// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-slicer/src/clip.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Perimeters and infill regions worked out over the whole region of a layer (the outer loops less the holes), and not loop by loop: where the lines of two faces would lie on
//! each other the part that crosses is cut away, and a face left with no line is told. A layer with room for its lines is left exactly as the offsets of its loops give it.

use std::collections::HashMap;

use crate::geom::{self, area, dist, inset, Loop, P};

/// How close, in line spacings, the middles of two lines that run opposite ways may be before one of them is left out.
const LEAST_APART: f64 = 0.75;
/// A stretch of a line shorter than this many line widths is not cut (the tip of a sharp corner), nor is a shorter stretch of a face with no line told.
const SHORT_RUN: f64 = 2.0;

/// A perimeter: a whole loop, or a piece of one that was cut.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub points: Vec<P>,
    pub closed: bool,
}

/// A segment of the grid: its ends and the tag of what it belongs to.
type Tagged = (P, P, usize);

/// Segments in a grid of cells, each no longer than a cell.
struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<Tagged>>,
}

impl Grid {
    fn new(cell: f64) -> Grid {
        Grid {
            cell,
            cells: HashMap::new(),
        }
    }

    fn key(&self, p: P) -> (i64, i64) {
        (
            (p[0] / self.cell).floor() as i64,
            (p[1] / self.cell).floor() as i64,
        )
    }

    fn insert(&mut self, a: P, b: P, tag: usize) {
        for (from, to) in split(a, b, self.cell) {
            let (i, j) = (self.key(from), self.key(to));
            for x in i.0.min(j.0)..=i.0.max(j.0) {
                for y in i.1.min(j.1)..=i.1.max(j.1) {
                    self.cells.entry((x, y)).or_default().push((from, to, tag));
                }
            }
        }
    }

    /// Whether some segment that `wanted` takes (by its ends and its tag) is nearer to `p` than `r`.
    fn near(&self, p: P, r: f64, wanted: impl Fn(P, P, usize) -> bool) -> bool {
        let lo = self.key([p[0] - r, p[1] - r]);
        let hi = self.key([p[0] + r, p[1] + r]);
        (lo.0..=hi.0).any(|x| {
            (lo.1..=hi.1).any(|y| {
                self.cells.get(&(x, y)).is_some_and(|v| {
                    v.iter()
                        .any(|&(a, b, tag)| to_segment(p, a, b) < r && wanted(a, b, tag))
                })
            })
        })
    }
}

/// The edges of the outline in bands of y, for a fast test of whether a point is in the material.
struct Bands {
    height: f64,
    bands: HashMap<i64, Vec<(P, P)>>,
}

impl Bands {
    fn new(outline: &[Loop], height: f64) -> Bands {
        let mut bands: HashMap<i64, Vec<(P, P)>> = HashMap::new();
        for l in outline {
            let n = l.len();
            for i in 0..n {
                let (a, b) = (l[i], l[(i + 1) % n]);
                let from = (a[1].min(b[1]) / height).floor() as i64;
                let to = (a[1].max(b[1]) / height).floor() as i64;
                for k in from..=to {
                    bands.entry(k).or_default().push((a, b));
                }
            }
        }
        Bands { height, bands }
    }

    /// The same rule as [`geom::inside`].
    fn inside(&self, p: P) -> bool {
        let Some(edges) = self.bands.get(&((p[1] / self.height).floor() as i64)) else {
            return false;
        };
        let crossings = edges
            .iter()
            .filter(|(a, b)| {
                (a[1] <= p[1]) != (b[1] <= p[1])
                    && a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > p[0]
            })
            .count();
        crossings % 2 == 1
    }
}

fn to_segment(p: P, a: P, b: P) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(p, [a[0] + d[0] * t, a[1] + d[1] * t])
}

/// The segment `a`-`b` in equal parts no longer than `step`. The first starts at `a` and the last ends at `b`, exactly.
fn split(a: P, b: P, step: f64) -> impl Iterator<Item = (P, P)> {
    let n = ((dist(a, b) / step).ceil() as usize).max(1);
    let at = move |k: usize| {
        if k == 0 {
            a
        } else if k == n {
            b
        } else {
            let t = k as f64 / n as f64;
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        }
    };
    (0..n).map(move |k| (at(k), at(k + 1)))
}

/// A part of a loop: its ends and the side of the loop it is on.
#[derive(Clone, Copy)]
struct Piece {
    a: P,
    b: P,
    side: usize,
}

fn pieces_of(l: &[P], step: f64) -> Vec<Piece> {
    (0..l.len())
        .flat_map(|side| {
            split(l[side], l[(side + 1) % l.len()], step).map(move |(a, b)| Piece { a, b, side })
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Verdict {
    Kept,
    /// It would lie on another line or against another face.
    Crowded,
    /// It is not in the material at all.
    Outside,
}

/// The runs of `true` of a closed list, as (first, count). A list that is all `true` is one run from 0.
fn runs(flags: &[bool]) -> Vec<(usize, usize)> {
    let n = flags.len();
    let Some(start) = flags.iter().position(|f| !f) else {
        return if n == 0 { Vec::new() } else { vec![(0, n)] };
    };
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut open = false;
    for k in 1..=n {
        let i = (start + k) % n;
        if !flags[i] {
            open = false;
        } else if let (true, Some(last)) = (open, out.last_mut()) {
            last.1 += 1;
        } else {
            out.push((i, 1));
            open = true;
        }
    }
    out
}

fn length_of(pieces: &[Piece], run: (usize, usize)) -> f64 {
    (0..run.1)
        .map(|k| {
            let p = pieces[(run.0 + k) % pieces.len()];
            dist(p.a, p.b)
        })
        .sum()
}

fn lay_piece(laid: &mut Grid, p: Piece) {
    laid.insert(p.a, p.b, 0);
}

/// One offset loop less what would lie on the lines already laid (its own earlier stretches included). What is kept is laid.
fn cut_loop(
    l: Loop,
    laid: &mut Grid,
    faces: &Grid,
    bands: &Bands,
    width: f64,
    spacing: f64,
) -> Vec<Line> {
    let pieces = pieces_of(&l, width / 2.0);
    let mut verdicts: Vec<Verdict> = Vec::with_capacity(pieces.len());
    for p in &pieces {
        let mid = [(p.a[0] + p.b[0]) / 2.0, (p.a[1] + p.b[1]) / 2.0];
        let len = dist(p.a, p.b).max(1e-12);
        let way = [(p.b[0] - p.a[0]) / len, (p.b[1] - p.a[1]) / len];
        let verdict = if !bands.inside(mid) {
            Verdict::Outside
        } else if faces.near(mid, width / 4.0, |_, _, _| true)
            || laid.near(mid, LEAST_APART * spacing - 1e-9, |a, b, _| {
                let along = way[0] * (b[0] - a[0]) + way[1] * (b[1] - a[1]);
                along < -0.5 * dist(a, b)
            })
        {
            Verdict::Crowded
        } else {
            lay_piece(laid, *p);
            Verdict::Kept
        };
        verdicts.push(verdict);
    }
    // a short crowded stretch is kept after all: the tip of a corner, or a pin as thin as the line
    let crowded: Vec<bool> = verdicts.iter().map(|v| *v == Verdict::Crowded).collect();
    if verdicts.contains(&Verdict::Kept) {
        for run in runs(&crowded) {
            if length_of(&pieces, run) < SHORT_RUN * width {
                for k in 0..run.1 {
                    let i = (run.0 + k) % pieces.len();
                    verdicts[i] = Verdict::Kept;
                    lay_piece(laid, pieces[i]);
                }
            }
        }
    }
    let kept: Vec<bool> = verdicts.iter().map(|v| *v == Verdict::Kept).collect();
    if kept.iter().all(|k| *k) {
        return vec![Line {
            points: l,
            closed: true,
        }];
    }
    runs(&kept)
        .into_iter()
        .map(|(first, count)| {
            let mut points = Vec::new();
            let mut side = usize::MAX;
            let mut end = pieces[first].a;
            for k in 0..count {
                let p = pieces[(first + k) % pieces.len()];
                if p.side != side {
                    points.push(p.a);
                    side = p.side;
                }
                end = p.b;
            }
            points.push(end);
            Line {
                points,
                closed: false,
            }
        })
        .collect()
}

/// Whether some stretch of a face of the part has no line of the outer perimeter beside it (a fin thinner than the line, which the offset of its loop drops without a trace).
fn face_left_bare(outline: &[Loop], laid: &Grid, width: f64) -> bool {
    outline.iter().any(|l| {
        let pieces = pieces_of(l, width / 2.0);
        let bare: Vec<bool> = pieces
            .iter()
            .map(|p| {
                let mid = [(p.a[0] + p.b[0]) / 2.0, (p.a[1] + p.b[1]) / 2.0];
                !laid.near(mid, width, |_, _, _| true)
            })
            .collect();
        runs(&bare)
            .into_iter()
            .any(|run| length_of(&pieces, run) >= SHORT_RUN * width)
    })
}

/// The perimeters of a region at one line width, from the outside in (for each, the lines in the order of the loops they come from), and whether some loop or face of the part was left with none.
pub(crate) fn perimeters(
    outline: &[Loop],
    width: f64,
    spacing: f64,
    count: u32,
) -> (Vec<Vec<Line>>, bool) {
    let mut faces = Grid::new(width);
    for l in outline {
        let n = l.len();
        for i in 0..n {
            faces.insert(l[i], l[(i + 1) % n], 0);
        }
    }
    let bands = Bands::new(outline, (4.0 * width).max(1.0));
    // the outer loops are laid first, so where only one line fits it is the one of the outside of the part
    let mut order: Vec<usize> = (0..outline.len()).collect();
    order.sort_by_key(|&i| area(&outline[i]) < 0.0);
    let mut laid = Grid::new(width);
    let mut rings = Vec::new();
    let mut thin = false;
    for k in 0..count {
        let d = width / 2.0 + f64::from(k) * spacing;
        let mut of_loop: Vec<Vec<Line>> = vec![Vec::new(); outline.len()];
        for &i in &order {
            let moved = inset(&outline[i], d);
            thin |= moved.is_empty();
            for m in moved {
                of_loop[i].extend(cut_loop(m, &mut laid, &faces, &bands, width, spacing));
            }
        }
        if k == 0 {
            thin |= face_left_bare(outline, &laid, width);
        }
        rings.push(of_loop.into_iter().flatten().collect());
    }
    (rings, thin)
}

/// A part of a side of an offset loop, between its ends and the places where other loops cross it.
struct Side {
    a: P,
    b: P,
    source: usize,
}

/// The places where sides of loops that come from different loops of the outline cross: for each side, how far along it and where.
fn crossings(sides: &[Side]) -> Vec<Vec<(f64, P)>> {
    let mut on: Vec<Vec<(f64, P)>> = sides.iter().map(|_| Vec::new()).collect();
    let low = |s: &Side| s.a[0].min(s.b[0]);
    let mut order: Vec<usize> = (0..sides.len()).collect();
    order.sort_by(|&i, &j| low(&sides[i]).total_cmp(&low(&sides[j])));
    for (k, &i) in order.iter().enumerate() {
        let s = &sides[i];
        let high = s.a[0].max(s.b[0]);
        for &j in &order[k + 1..] {
            let t = &sides[j];
            if low(t) > high {
                break;
            }
            if s.source == t.source {
                continue;
            }
            if let Some((u, v)) = geom::cross(s.a, s.b, t.a, t.b) {
                let p = [
                    s.a[0] + u * (s.b[0] - s.a[0]),
                    s.a[1] + u * (s.b[1] - s.a[1]),
                ];
                on[i].push((u, p));
                on[j].push((v, p));
            }
        }
    }
    on
}

/// The region of a layer moved in by `d` from all of its faces: the loops of the offsets of its loops, cut where they cross, less what is nearer to another face than `d`.
pub(crate) fn region(outline: &[Loop], d: f64) -> Vec<Loop> {
    let moved: Vec<(usize, Loop)> = outline
        .iter()
        .enumerate()
        .flat_map(|(i, l)| inset(l, d).into_iter().map(move |m| (i, m)))
        .collect();
    if outline.len() < 2 {
        return without_sources(moved);
    }
    let cell = d.max(0.5);
    let mut faces = Grid::new(cell);
    for (i, l) in outline.iter().enumerate() {
        let n = l.len();
        for k in 0..n {
            faces.insert(l[k], l[(k + 1) % n], i);
        }
    }
    let bands = Bands::new(outline, 2.0);
    let sides: Vec<Side> = moved
        .iter()
        .flat_map(|(source, m)| {
            (0..m.len()).map(move |i| Side {
                a: m[i],
                b: m[(i + 1) % m.len()],
                source: *source,
            })
        })
        .collect();
    let mut on = crossings(&sides);
    let mut changed = false;
    let mut kept: Vec<(P, P)> = Vec::new();
    for (side, on) in sides.iter().zip(&mut on) {
        changed |= !on.is_empty();
        on.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = side.a;
        for to in on.iter().map(|(_, p)| *p).chain(std::iter::once(side.b)) {
            let mid = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
            if bands.inside(mid) && !faces.near(mid, d - 1e-6, |_, _, i| i != side.source) {
                kept.push((from, to));
            } else {
                changed = true;
            }
            from = to;
        }
    }
    if !changed {
        return without_sources(moved);
    }
    closed_loops(&kept)
}

fn without_sources(moved: Vec<(usize, Loop)>) -> Vec<Loop> {
    moved.into_iter().map(|(_, m)| m).collect()
}

/// The loops that directed segments make, end to start. A chain that does not close is dropped.
fn closed_loops(segments: &[(P, P)]) -> Vec<Loop> {
    let key = |p: P| (p[0].to_bits(), p[1].to_bits());
    let mut from: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        from.entry(key(s.0)).or_default().push(i);
    }
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    for first in 0..segments.len() {
        if used[first] {
            continue;
        }
        let home = key(segments[first].0);
        let mut points: Loop = Vec::new();
        let mut at = first;
        loop {
            used[at] = true;
            points.push(segments[at].0);
            let end = key(segments[at].1);
            if end == home {
                if points.len() >= 3 {
                    out.push(points);
                }
                break;
            }
            match from
                .get(&end)
                .and_then(|v| v.iter().copied().find(|&i| !used[i]))
            {
                Some(next) => at = next,
                None => break,
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn hole(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        vec![[x0, y0], [x0, y1], [x1, y1], [x1, y0]]
    }

    #[test]
    fn the_runs_of_a_closed_list_go_round_its_end() {
        assert_eq!(runs(&[true, false, true, true]), vec![(2, 3)]);
        assert_eq!(runs(&[true, true]), vec![(0, 2)]);
        assert_eq!(runs(&[false, true, false]), vec![(1, 1)]);
        assert!(runs(&[false]).is_empty());
    }

    #[test]
    fn a_region_with_room_is_the_offsets_of_its_loops() {
        let outline = [square(0.0, 0.0, 20.0, 20.0), hole(5.0, 5.0, 15.0, 15.0)];
        let expected: Vec<Loop> = outline.iter().flat_map(|l| inset(l, 0.5)).collect();
        assert_eq!(region(&outline, 0.5), expected);
    }

    #[test]
    fn a_region_thinner_than_both_offsets_is_empty() {
        let outline = [square(0.0, 0.0, 20.0, 20.0), hole(0.8, 0.8, 19.2, 19.2)];
        assert!(region(&outline, 0.5).is_empty());
    }

    #[test]
    fn the_thin_side_of_a_hole_is_cut_out_of_the_region() {
        // the hole is 0.6 mm from the left side and 5 mm from the others: the region goes round it in one piece
        let outline = [square(0.0, 0.0, 20.0, 20.0), hole(0.6, 5.0, 15.0, 15.0)];
        let r = region(&outline, 0.5);
        assert_eq!(r.len(), 1, "{r:?}");
        let total: f64 = r.iter().map(|l| area(l)).sum();
        assert!(total > 0.0 && total < 19.0 * 19.0 - 14.4 * 10.0, "{total}");
    }

    #[test]
    fn where_only_one_line_fits_it_is_the_outer_one() {
        let outline = [square(0.0, 0.0, 20.0, 20.0), hole(0.4, 0.4, 19.6, 19.6)];
        let (rings, thin) = perimeters(&outline, 0.45, 0.407, 2);
        // every face has a line beside it: that the walls meet is told by the plan
        assert!(!thin);
        assert_eq!(rings[0].len(), 1);
        assert!(rings[0][0].closed);
        assert!(rings[1].is_empty(), "{:?}", rings[1]);
    }
}
