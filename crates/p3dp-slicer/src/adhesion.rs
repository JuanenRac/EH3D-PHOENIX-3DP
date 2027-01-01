// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-slicer/src/adhesion.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What helps the first layer to hold to the bed: a skirt (loops apart from the part), a brim (loops that touch it) and a raft (layers under it). They are paths like any other, so
//! the preview shows them, the time counts them and the G-code writes them; and a loop that would leave the bed is caught by the same check as every other path.

use crate::config::SliceConfig;
use crate::geom::{area, inside, inset, scan_lines_union, Loop, P};
use crate::infill::order_paths;
use crate::plan::{Kind, Path};
use crate::support::distance_to_loops;

/// The outer loops of a layer moved away from the material by `d` (a hole is left alone: the loops of a brim do not go into a hole).
pub fn grown(outline: &[Loop], d: f64) -> Vec<Loop> {
    outline
        .iter()
        .filter(|l| area(l) > 0.0)
        .flat_map(|l| inset(l, -d))
        .collect()
}

fn ring_paths(outline: &[Loop], distances: &[f64], width: f64) -> Vec<Path> {
    let mut out = Vec::new();
    for d in distances {
        for l in grown(outline, *d) {
            out.extend(clear_of(l, outline, width));
        }
    }
    out
}

/// A loop of a brim or a skirt without what would be laid on a part that stands near: the whole loop when nothing is in its way, open pieces of it when something is.
fn clear_of(ring: Loop, outline: &[Loop], width: f64) -> Vec<Path> {
    let path = |points: Vec<P>, closed: bool| Path {
        kind: Kind::Adhesion,
        points,
        closed,
        width_mm: width,
    };
    let near = width * 0.4;
    let boxes: Vec<(P, P)> = outline
        .iter()
        .filter_map(|l| crate::geom::bounds(std::slice::from_ref(l)))
        .collect();
    // on the material of a part, or so near its edge that the line would lie on it
    let blocked = |p: P| {
        let mut within = false;
        for (l, (lo, hi)) in outline.iter().zip(&boxes) {
            if p[0] < lo[0] - near
                || p[0] > hi[0] + near
                || p[1] < lo[1] - near
                || p[1] > hi[1] + near
            {
                continue;
            }
            let one = std::slice::from_ref(l);
            if distance_to_loops(p, one) < near {
                return true;
            }
            within ^= inside(p, one);
        }
        within
    };
    // points about a line width apart along the loop, each with whether it is a corner of the loop
    let mut samples: Vec<(P, bool)> = Vec::new();
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let steps = (crate::geom::dist(a, b) / width).ceil().max(1.0) as usize;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            samples.push((p, k == 0));
        }
    }
    let hit: Vec<bool> = samples.iter().map(|s| blocked(s.0)).collect();
    let Some(first) = hit.iter().position(|h| *h) else {
        return vec![path(ring, true)];
    };
    let n = samples.len();
    let mut out = Vec::new();
    let mut run: Vec<(P, bool)> = Vec::new();
    // once round, from a blocked point back to it
    for step in 1..=n {
        let i = (first + step) % n;
        if !hit[i] {
            run.push(samples[i]);
            continue;
        }
        if run.len() > 1 {
            let last = run.len() - 1;
            let points = run
                .iter()
                .enumerate()
                .filter(|(at, s)| *at == 0 || *at == last || s.1)
                .map(|(_, s)| s.0)
                .collect();
            out.push(path(points, false));
        }
        run.clear();
    }
    out
}

/// The most loops a skirt is given to reach `skirt_min_length_mm`.
pub const MAX_SKIRT_LOOPS: u32 = 50;

/// The loops of a skirt: `skirt_loops` loops, the first `skirt_distance_mm` from the part, and more outside them until the skirt is `skirt_min_length_mm` long (at most
/// [`MAX_SKIRT_LOOPS`]).
pub fn skirt_paths(outline: &[Loop], cfg: &SliceConfig, height: f64, head: &mut P) -> Vec<Path> {
    let w = cfg.line_width_mm;
    let s = cfg.spacing_for(w, height);
    let mut distances: Vec<f64> = Vec::new();
    let mut length = 0.0;
    for k in 0..MAX_SKIRT_LOOPS.max(cfg.skirt_loops) {
        if k >= cfg.skirt_loops && length >= cfg.skirt_min_length_mm {
            break;
        }
        let d = cfg.skirt_distance_mm + w / 2.0 + f64::from(k) * s;
        length += grown(outline, d)
            .iter()
            .map(|l| crate::geom::loop_length(l))
            .sum::<f64>();
        distances.push(d);
    }
    order_paths(ring_paths(outline, &distances, w), head)
}

/// The loops of a brim: as many touching loops as fit in `brim_width_mm`, the outer ones first.
pub fn brim_paths(outline: &[Loop], cfg: &SliceConfig, height: f64, head: &mut P) -> Vec<Path> {
    let w = cfg.line_width_mm;
    let s = cfg.spacing_for(w, height);
    let count = (cfg.brim_width_mm / s).floor().max(1.0) as u32;
    let distances: Vec<f64> = (0..count)
        .rev()
        .map(|k| w / 2.0 + f64::from(k) * s)
        .collect();
    order_paths(ring_paths(outline, &distances, w), head)
}

/// A box round each stretch of the lines of `paths`, `margin` wide and past its ends: what a raft has to cover under the supports of the first layer.
pub fn footprints_of(paths: &[Path], margin: f64) -> Vec<Loop> {
    let mut out = Vec::new();
    for p in paths {
        let n = p.points.len();
        let stretches = if p.closed { n } else { n.saturating_sub(1) };
        for i in 0..stretches {
            let (a, b) = (p.points[i], p.points[(i + 1) % n]);
            let len = crate::geom::dist(a, b);
            if len < 1e-9 {
                continue;
            }
            let reach = margin.max(0.0) + p.width_mm / 2.0;
            let u = [(b[0] - a[0]) / len * reach, (b[1] - a[1]) / len * reach];
            out.push(vec![
                [a[0] - u[0] + u[1], a[1] - u[1] - u[0]],
                [b[0] + u[0] + u[1], b[1] + u[1] - u[0]],
                [b[0] + u[0] - u[1], b[1] + u[1] + u[0]],
                [a[0] - u[0] - u[1], a[1] - u[1] + u[0]],
            ]);
        }
    }
    out
}

/// The lines of layer `k` of a raft of `count` layers: straight lines over the first layer of the part and `raft_margin_mm` beyond it, turning by a right angle on each layer; the
/// lowest layer of a raft of several is spaced out, so it holds to the bed and the next ones lie across it. `under` are more places to cover (the supports of the first
/// layer). Where the margins of two parts overlap, the raft is there once.
pub fn raft_paths(
    outline: &[Loop],
    under: &[Loop],
    cfg: &SliceConfig,
    k: usize,
    count: usize,
    height: f64,
    head: &mut P,
) -> Vec<Path> {
    let w = cfg.line_width_mm;
    let s = cfg.spacing_for(w, height);
    let spacing = if k == 0 && count > 1 { 2.0 * s } else { s };
    let footprint = if cfg.raft_margin_mm > 0.0 {
        grown(outline, cfg.raft_margin_mm)
    } else {
        outline.iter().filter(|l| area(l) > 0.0).cloned().collect()
    };
    // each loop is a region of its own, so that two that overlap do not cancel each other
    let groups: Vec<Vec<Loop>> = footprint
        .into_iter()
        .chain(under.iter().cloned())
        .map(|l| vec![l])
        .collect();
    let lines = scan_lines_union(&groups, k.is_multiple_of(2), spacing, (w * 0.5).max(0.2));
    let paths: Vec<Path> = lines
        .into_iter()
        .map(|(a, b)| Path {
            kind: Kind::Raft,
            points: vec![a, b],
            closed: false,
            width_mm: w,
        })
        .collect();
    order_paths(paths, head)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{bounds, loop_length};

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn cfg() -> SliceConfig {
        SliceConfig::default()
    }

    #[test]
    fn a_shape_grows_outwards_and_a_hole_is_left_alone() {
        let outer = square(0.0, 0.0, 20.0, 20.0);
        let mut hole = square(8.0, 8.0, 12.0, 12.0);
        hole.reverse();
        let g = grown(&[outer, hole], 2.0);
        assert_eq!(g.len(), 1);
        let (lo, hi) = bounds(&g).unwrap();
        assert!(
            (lo[0] + 2.0).abs() < 1e-9 && (hi[1] - 22.0).abs() < 1e-9,
            "{lo:?} {hi:?}"
        );
    }

    #[test]
    fn a_concave_shape_grows_into_one_simple_loop() {
        let l = vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 8.0],
            [8.0, 8.0],
            [8.0, 20.0],
            [0.0, 20.0],
        ];
        let g = grown(std::slice::from_ref(&l), 1.0);
        assert_eq!(g.len(), 1, "{g:?}");
        assert!(area(&g[0]) > area(&l), "{} {}", area(&g[0]), area(&l));
    }

    #[test]
    fn the_skirt_keeps_its_distance_and_has_the_loops_asked() {
        let c = cfg();
        let mut head = [0.0, 0.0];
        let p = skirt_paths(&[square(50.0, 50.0, 70.0, 70.0)], &c, 0.2, &mut head);
        assert_eq!(p.len(), c.skirt_loops as usize);
        let (lo, _) = bounds(&p.iter().map(|x| x.points.clone()).collect::<Vec<_>>()).unwrap();
        // the outer loop is the gap, half a line and the spacing of the second loop from the part
        let outer =
            c.skirt_distance_mm + c.line_width_mm / 2.0 + c.spacing_for(c.line_width_mm, 0.2);
        assert!((50.0 - lo[0] - outer).abs() < 1e-6, "{lo:?} {outer}");
        assert!(p.iter().all(|x| x.closed && x.kind == Kind::Adhesion));
    }

    #[test]
    fn the_brim_touches_the_part_and_stops_at_its_width() {
        let mut c = cfg();
        c.brim_width_mm = 4.0;
        let mut head = [0.0, 0.0];
        let p = brim_paths(&[square(50.0, 50.0, 70.0, 70.0)], &c, 0.2, &mut head);
        assert!(p.len() >= 8, "{}", p.len());
        let all: Vec<Vec<P>> = p.iter().map(|x| x.points.clone()).collect();
        let (lo, hi) = bounds(&all).unwrap();
        assert!(
            lo[0] > 50.0 - 4.0 - 1e-9 && hi[0] < 70.0 + 4.0 + 1e-9,
            "{lo:?} {hi:?}"
        );
        // the loop next to the part is half a line away from it
        let inner = p.last().unwrap();
        let (ilo, _) = bounds(std::slice::from_ref(&inner.points)).unwrap();
        assert!(
            (50.0 - ilo[0] - c.line_width_mm / 2.0).abs() < 1e-6,
            "{ilo:?}"
        );
        // outer loops are longer
        assert!(loop_length(&p[0].points) > loop_length(&inner.points));
    }

    #[test]
    fn the_brim_and_the_skirt_of_a_part_are_not_laid_on_the_one_beside_it() {
        let mut c = cfg();
        c.brim_width_mm = 4.0;
        let parts = [
            square(50.0, 50.0, 70.0, 70.0),
            square(72.0, 50.0, 92.0, 70.0),
        ];
        let mut head = [0.0, 0.0];
        let mut paths = brim_paths(&parts, &c, 0.2, &mut head);
        paths.extend(skirt_paths(&parts, &c, 0.2, &mut head));
        assert!(paths.iter().any(|p| !p.closed), "some loops are cut");
        for p in &paths {
            let n = p.points.len();
            for i in 0..if p.closed { n } else { n - 1 } {
                let (a, b) = (p.points[i], p.points[(i + 1) % n]);
                for k in 0..=20 {
                    let t = f64::from(k) / 20.0;
                    let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    let on = |x0: f64, x1: f64| {
                        at[0] > x0 && at[0] < x1 && at[1] > 50.0 && at[1] < 70.0
                    };
                    assert!(!on(50.0, 70.0) && !on(72.0, 92.0), "{at:?}");
                }
            }
        }
    }

    #[test]
    fn the_raft_has_no_hole_between_two_near_parts_and_goes_under_the_supports() {
        let mut c = cfg();
        c.raft_margin_mm = 3.0;
        let parts = [
            square(50.0, 50.0, 60.0, 60.0),
            square(62.0, 50.0, 72.0, 60.0),
        ];
        let pillar = [Path {
            kind: Kind::Support,
            points: vec![[90.0, 55.0], [95.0, 55.0]],
            closed: false,
            width_mm: 0.45,
        }];
        let under = footprints_of(&pillar, c.raft_margin_mm);
        let mut head = [0.0, 0.0];
        // an even layer has its lines along x
        let p = raft_paths(&parts, &under, &c, 2, 3, 0.2, &mut head);
        let covered = |x: f64| {
            p.iter().any(|l| {
                let (a, b) = (l.points[0], l.points[1]);
                a[0].min(b[0]) <= x && x <= a[0].max(b[0]) && (a[1] - 55.0).abs() < 1.0
            })
        };
        assert!(covered(61.0), "the margins of the two parts overlap there");
        assert!(covered(92.0), "there is a support there");
        assert!(!covered(80.0));
    }

    #[test]
    fn the_raft_covers_the_part_and_its_margin_and_turns_on_each_layer() {
        let mut c = cfg();
        c.raft_margin_mm = 3.0;
        let part = [square(50.0, 50.0, 70.0, 70.0)];
        let mut head = [0.0, 0.0];
        let a = raft_paths(&part, &[], &c, 1, 3, 0.2, &mut head);
        let b = raft_paths(&part, &[], &c, 2, 3, 0.2, &mut head);
        let horizontal = |p: &[Path]| {
            p.iter()
                .all(|x| (x.points[0][1] - x.points[1][1]).abs() < 1e-9)
        };
        assert!(horizontal(&b) && !horizontal(&a));
        let all: Vec<Vec<P>> = a.iter().map(|x| x.points.clone()).collect();
        let (lo, hi) = bounds(&all).unwrap();
        assert!(
            lo[0] >= 47.0 - 1e-9 && hi[0] <= 73.0 + 1e-9 && hi[0] > 72.0,
            "{lo:?} {hi:?}"
        );
        // the lowest layer of several is spaced out
        let base = raft_paths(&part, &[], &c, 0, 3, 0.2, &mut head);
        let solid = raft_paths(&part, &[], &c, 0, 1, 0.2, &mut head);
        assert!(
            base.len() * 3 < solid.len() * 2 + 2,
            "{} {}",
            base.len(),
            solid.len()
        );
    }
}
