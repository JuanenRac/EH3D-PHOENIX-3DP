// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-slicer/src/tree.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The skeleton of tree supports. From the points of the model that hang in the air, a branch grows down layer by layer: it leans toward the nearest other branch (never more than
//! the angle of the settings from the vertical), joins it when they are near enough, gets thicker with the height it holds up and goes round the model, or stops on it. The result is
//! a list of circles for each layer, with no toolpaths: the slicer draws the walls of each circle the way it draws any wall. It was written from the idea of growing branches
//! downward and merging them, not from the code of any slicer, and no print has been made with it.

use crate::geom::{dist, P};
use std::fmt;

/// The most points that are given at once.
pub const MAX_POINTS: usize = 2_000;
/// The most layers a branch may have.
pub const MAX_LAYERS: usize = 5_000;
/// The most nodes of all the branches together.
pub const MAX_NODES: usize = 400_000;
/// The most comparisons of two branches in one call (the work of the merging and the leaning).
pub const MAX_WORK: u64 = 50_000_000;

/// The settings of the growth. Every figure is in millimetres, but the angle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeParams {
    pub layer_mm: f64,
    /// How far from the vertical a branch may lean, in degrees (0 to 60).
    pub branch_angle_deg: f64,
    /// The radius of a branch where it touches the model.
    pub tip_radius_mm: f64,
    /// The radius of the thickest branch.
    pub max_radius_mm: f64,
    /// How much a branch thickens for each millimetre it goes down.
    pub growth_per_mm: f64,
    /// Branches nearer than this at one layer join.
    pub merge_distance_mm: f64,
    /// A branch looks for another to lean toward only inside this distance.
    pub reach_mm: f64,
    /// The room left between a branch and the model.
    pub clearance_mm: f64,
}

impl Default for TreeParams {
    fn default() -> TreeParams {
        TreeParams {
            layer_mm: 0.2,
            branch_angle_deg: 40.0,
            tip_radius_mm: 0.4,
            max_radius_mm: 3.0,
            growth_per_mm: 0.02,
            merge_distance_mm: 2.0,
            reach_mm: 25.0,
            clearance_mm: 0.4,
        }
    }
}

impl TreeParams {
    /// Checks that the figures are numbers in a range that makes sense.
    pub fn validate(&self) -> Result<(), TreeError> {
        let in_range = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        let ok = in_range(self.layer_mm, 0.02, 2.0)
            && in_range(self.branch_angle_deg, 0.0, 60.0)
            && in_range(self.tip_radius_mm, 0.1, 5.0)
            && in_range(self.max_radius_mm, self.tip_radius_mm, 20.0)
            && in_range(self.growth_per_mm, 0.0, 1.0)
            && in_range(self.merge_distance_mm, 0.1, 50.0)
            && in_range(self.reach_mm, 0.0, 500.0)
            && in_range(self.clearance_mm, 0.0, 10.0);
        if ok {
            Ok(())
        } else {
            Err(TreeError::Invalid(
                "a figure of the tree supports is not a number in its range".to_string(),
            ))
        }
    }
}

/// A point of the model that hangs in the air: where the tip of a branch has to touch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Overhang {
    pub x: f64,
    pub y: f64,
    /// The height of the point above the bed.
    pub z: f64,
}

/// A circle of a branch at one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    pub layer: usize,
    pub p: P,
    pub radius: f64,
}

/// How a branch ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// It reached the bed.
    Bed,
    /// It met the model and stops there.
    OnModel,
    /// It joined another branch (the index of that one).
    Merged(usize),
}

/// A branch: its nodes from the tip, at the top, to the end.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub nodes: Vec<Node>,
    pub end: End,
}

/// Why the branches were not grown.
#[derive(Debug, Clone, PartialEq)]
pub enum TreeError {
    Invalid(String),
    /// The call would be more work than the limit.
    TooMuch(&'static str),
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TreeError::Invalid(s) => f.write_str(s),
            TreeError::TooMuch(what) => write!(f, "the tree supports are past the limit of {what}"),
        }
    }
}

impl std::error::Error for TreeError {}

/// The circles of all the branches at one layer, for the slicer to draw.
pub fn circles_at(branches: &[Branch], layer: usize) -> Vec<(P, f64)> {
    branches
        .iter()
        .flat_map(|b| b.nodes.iter())
        .filter(|n| n.layer == layer)
        .map(|n| (n.p, n.radius))
        .collect()
}

/// Grows the branches. `blocked(point, height, radius)` says whether a circle of that radius at that height touches the model (the slicer knows its slices); a branch
/// that cannot go straight down either ends on the model.
pub fn grow(
    points: &[Overhang],
    params: &TreeParams,
    blocked: &dyn Fn(P, f64, f64) -> bool,
) -> Result<Vec<Branch>, TreeError> {
    params.validate()?;
    if points.len() > MAX_POINTS {
        return Err(TreeError::TooMuch("points"));
    }
    for p in points {
        if !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite() || p.z <= 0.0 {
            return Err(TreeError::Invalid(
                "a point to hold up is not a place above the bed".to_string(),
            ));
        }
    }
    let layer = params.layer_mm;
    let lean = layer * params.branch_angle_deg.to_radians().tan();
    // the layer under the point is the one where the tip stands
    let mut tops: Vec<usize> = Vec::with_capacity(points.len());
    for p in points {
        let t = (p.z / layer).floor();
        if t >= MAX_LAYERS as f64 {
            return Err(TreeError::TooMuch("layers"));
        }
        tops.push((t as usize).saturating_sub(1));
    }
    let n = points.len();
    let mut branches: Vec<Branch> = (0..n)
        .map(|_| Branch {
            nodes: Vec::new(),
            end: End::Bed,
        })
        .collect();
    let mut pos: Vec<P> = points.iter().map(|p| [p.x, p.y]).collect();
    let mut rad: Vec<f64> = vec![params.tip_radius_mm; n];
    let mut active: Vec<usize> = Vec::new();
    let mut nodes_total = 0usize;
    let mut work = 0u64;
    let top_layer = tops.iter().copied().max().unwrap_or(0);
    for l in (0..=top_layer).rev() {
        let z = l as f64 * layer;
        for (i, t) in tops.iter().enumerate() {
            if *t == l {
                active.push(i);
            }
        }
        // in the order of the points, so that of two branches that join the one that came first goes on
        active.sort_unstable();
        // the circle of every branch at this layer
        for &i in &active {
            nodes_total += 1;
            if nodes_total > MAX_NODES {
                return Err(TreeError::TooMuch("nodes"));
            }
            branches[i].nodes.push(Node {
                layer: l,
                p: pos[i],
                radius: rad[i],
            });
        }
        // the branches that are near enough join: the one with the lower number goes on
        let mut k = 0;
        while k < active.len() {
            let a = active[k];
            let mut m = k + 1;
            while m < active.len() {
                let b = active[m];
                work += 1;
                if work > MAX_WORK {
                    return Err(TreeError::TooMuch("work"));
                }
                if dist(pos[a], pos[b]) <= params.merge_distance_mm {
                    let (wa, wb) = (rad[a] * rad[a], rad[b] * rad[b]);
                    let w = wa + wb;
                    let mean = [
                        (pos[a][0] * wa + pos[b][0] * wb) / w,
                        (pos[a][1] * wa + pos[b][1] * wb) / w,
                    ];
                    rad[a] = w.sqrt().min(params.max_radius_mm);
                    // the place between the two may be inside the model: then the branch stays where it was
                    if !blocked(mean, z, rad[a] + params.clearance_mm) {
                        pos[a] = mean;
                    }
                    branches[b].end = End::Merged(a);
                    active.remove(m);
                } else {
                    m += 1;
                }
            }
            k += 1;
        }
        if l == 0 {
            break;
        }
        // each branch goes down one layer, leaning toward the nearest one inside its reach
        let z_next = z - layer;
        let mut next: Vec<(usize, P, f64)> = Vec::with_capacity(active.len());
        for (k, &a) in active.iter().enumerate() {
            let mut target: Option<(f64, P)> = None;
            for (m, &b) in active.iter().enumerate() {
                if m == k {
                    continue;
                }
                work += 1;
                if work > MAX_WORK {
                    return Err(TreeError::TooMuch("work"));
                }
                let d = dist(pos[a], pos[b]);
                if d <= params.reach_mm && target.is_none_or(|t| d < t.0) {
                    target = Some((d, pos[b]));
                }
            }
            let grown = (rad[a] + params.growth_per_mm * layer).min(params.max_radius_mm);
            let room = grown + params.clearance_mm;
            let mut to = pos[a];
            if let Some((d, other)) = target {
                if d > 0.0 {
                    let s = lean.min(d);
                    to = [
                        pos[a][0] + (other[0] - pos[a][0]) / d * s,
                        pos[a][1] + (other[1] - pos[a][1]) / d * s,
                    ];
                }
            }
            if blocked(to, z_next, room) {
                // the lean is in the way: straight down, or stop on the model
                if to == pos[a] || blocked(pos[a], z_next, room) {
                    branches[a].end = End::OnModel;
                    continue;
                }
                to = pos[a];
            }
            next.push((a, to, grown));
        }
        active.clear();
        for (a, to, r) in next {
            pos[a] = to;
            rad[a] = r;
            active.push(a);
        }
    }
    Ok(branches)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free(_: P, _: f64, _: f64) -> bool {
        false
    }

    fn point(x: f64, y: f64, z: f64) -> Overhang {
        Overhang { x, y, z }
    }

    #[test]
    fn one_point_gives_a_straight_branch_that_thickens_down_to_the_bed() {
        let b = grow(&[point(50.0, 50.0, 10.1)], &TreeParams::default(), &free).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].end, End::Bed);
        // the tip stands one layer under the point: layer 49 down to layer 0
        assert_eq!(b[0].nodes.len(), 50);
        assert_eq!(b[0].nodes[0].layer, 49);
        assert_eq!(b[0].nodes.last().unwrap().layer, 0);
        assert!(b[0].nodes.iter().all(|n| n.p == [50.0, 50.0]));
        assert!(b[0].nodes.windows(2).all(|w| w[1].radius >= w[0].radius));
        assert_eq!(b[0].nodes[0].radius, 0.4);
        assert!(b[0].nodes.last().unwrap().radius <= 3.0);
        assert!(b[0].nodes.last().unwrap().radius > 0.4);
    }

    #[test]
    fn two_branches_lean_toward_each_other_and_join() {
        let pts = [point(40.0, 50.0, 10.1), point(50.0, 50.0, 10.1)];
        let b = grow(&pts, &TreeParams::default(), &free).unwrap();
        assert_eq!(b[1].end, End::Merged(0), "{:?}", b[1].end);
        assert_eq!(b[0].end, End::Bed);
        // they were 10 mm apart and closed 2 * 0.17 mm a layer, so they joined after about 24 layers
        let joined = b[1].nodes.last().unwrap().layer;
        assert!((20..=30).contains(&(49 - joined)), "{joined}");
        // the branch that goes on is thicker than the thickest one that would have been alone
        let alone = grow(&pts[..1], &TreeParams::default(), &free).unwrap();
        assert!(b[0].nodes.last().unwrap().radius > alone[0].nodes.last().unwrap().radius);
        // one branch is at the average of the two where they joined, and the walls of the layer are drawn once
        let at_join = circles_at(&b, joined - 1);
        assert_eq!(at_join.len(), 1);
        assert!((at_join[0].0[0] - 45.0).abs() < 0.5, "{at_join:?}");
        assert_eq!(circles_at(&b, 49).len(), 2);
        assert_eq!(circles_at(&b, 500).len(), 0);
    }

    #[test]
    fn branches_out_of_reach_do_not_lean() {
        let params = TreeParams {
            reach_mm: 20.0,
            ..TreeParams::default()
        };
        let pts = [point(10.0, 10.0, 10.1), point(110.0, 10.0, 10.1)];
        let b = grow(&pts, &params, &free).unwrap();
        for branch in &b {
            assert_eq!(branch.end, End::Bed);
            assert_eq!(branch.nodes.len(), 50);
            assert!(branch.nodes.iter().all(|n| n.p == branch.nodes[0].p));
        }
    }

    #[test]
    fn a_branch_stops_on_the_model_when_it_cannot_go_down() {
        // a block under the point: x from 40 to 60, up to a height of 5 mm
        let block = |p: P, z: f64, r: f64| (p[0] - 50.0).abs() <= 10.0 + r && z <= 5.0;
        let b = grow(&[point(50.0, 50.0, 10.1)], &TreeParams::default(), &block).unwrap();
        assert_eq!(b[0].end, End::OnModel);
        let last = b[0].nodes.last().unwrap();
        // the branch stops on the top of the block, give or take a layer
        assert!((24..=27).contains(&last.layer), "{last:?}");
    }

    #[test]
    fn a_branch_whose_lean_is_blocked_goes_straight_down_instead() {
        // two branches 4 mm apart want to lean together, but the middle is a thin post
        let post = |p: P, _: f64, _: f64| (p[0] - 50.0).abs() < 0.3 && (p[1] - 50.0).abs() < 1.0;
        let pts = [point(48.0, 50.0, 6.1), point(52.0, 50.0, 6.1)];
        let params = TreeParams {
            merge_distance_mm: 0.5,
            ..TreeParams::default()
        };
        let b = grow(&pts, &params, &post).unwrap();
        // the branches never stand in the post: the leaning step into it was refused and they went straight down, and none of them ended on the model
        for branch in &b {
            assert!(branch.nodes.iter().all(|n| !post(n.p, 0.0, 0.0)));
            assert_eq!(branch.end, End::Bed);
        }
    }

    #[test]
    fn a_point_close_to_the_bed_has_a_single_node() {
        let b = grow(&[point(5.0, 5.0, 0.3)], &TreeParams::default(), &free).unwrap();
        assert_eq!(b[0].nodes.len(), 1);
        assert_eq!(b[0].end, End::Bed);
        assert!(grow(&[], &TreeParams::default(), &free).unwrap().is_empty());
    }

    #[test]
    fn the_same_points_give_the_same_trees() {
        let pts: Vec<Overhang> = (0..30)
            .map(|i| {
                let f = f64::from(i);
                point(
                    20.0 + (f * 7.0) % 40.0,
                    20.0 + (f * 11.0) % 40.0,
                    8.0 + f % 5.0,
                )
            })
            .collect();
        let a = grow(&pts, &TreeParams::default(), &free).unwrap();
        let b = grow(&pts, &TreeParams::default(), &free).unwrap();
        assert_eq!(a, b);
        // every branch that did not end on the bed joined one that has a lower number
        for (i, br) in a.iter().enumerate() {
            if let End::Merged(into) = br.end {
                assert!(into < i);
            }
            assert!(!br.nodes.is_empty());
            assert!(br.nodes.windows(2).all(|w| w[1].layer + 1 == w[0].layer));
        }
        // at least some of them merged
        assert!(a.iter().any(|b| matches!(b.end, End::Merged(_))));
    }

    #[test]
    fn what_is_not_allowed_is_refused() {
        let ok = [point(1.0, 1.0, 5.0)];
        for bad in [
            TreeParams {
                layer_mm: 0.0,
                ..TreeParams::default()
            },
            TreeParams {
                branch_angle_deg: 61.0,
                ..TreeParams::default()
            },
            TreeParams {
                max_radius_mm: 0.1,
                ..TreeParams::default()
            },
            TreeParams {
                growth_per_mm: f64::NAN,
                ..TreeParams::default()
            },
            TreeParams {
                merge_distance_mm: 0.0,
                ..TreeParams::default()
            },
            TreeParams {
                clearance_mm: -1.0,
                ..TreeParams::default()
            },
        ] {
            assert!(grow(&ok, &bad, &free).is_err(), "{bad:?}");
        }
        for pt in [
            point(f64::NAN, 1.0, 5.0),
            point(1.0, f64::INFINITY, 5.0),
            point(1.0, 1.0, 0.0),
            point(1.0, 1.0, -2.0),
        ] {
            assert!(
                grow(&[pt], &TreeParams::default(), &free).is_err(),
                "{pt:?}"
            );
        }
        let many = vec![point(1.0, 1.0, 5.0); MAX_POINTS + 1];
        assert_eq!(
            grow(&many, &TreeParams::default(), &free),
            Err(TreeError::TooMuch("points"))
        );
        // a point so high that its branch would have more layers than the limit
        let tall = point(1.0, 1.0, 5000.0 * 0.2 + 1.0);
        assert_eq!(
            grow(&[tall], &TreeParams::default(), &free),
            Err(TreeError::TooMuch("layers"))
        );
        assert!(TreeError::TooMuch("nodes").to_string().contains("nodes"));
    }
}
