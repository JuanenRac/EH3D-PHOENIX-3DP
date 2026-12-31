// =============================================================================
// EH3D-PHOENIX-3DP - src/grab.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Dragging a part over the bed with the pointer, without a window: which part a drag takes and where it goes. The pointer is followed on the level plane through the point
//! that was taken hold of, so the part stays under the pointer, and its middle never leaves the bed.

use crate::objects::Plate;
use p3dp_viewer::scene::ray_hits_box;
use p3dp_viewer::{OrbitCamera, Viewport};

/// How flat a line of sight may be before the pointer says nothing about a place on the plane.
const FLAT: f64 = 0.02;

/// A part that is held.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grab {
    pub id: u32,
    /// The height of the point that was taken hold of.
    height: f64,
    /// From that point to the middle of the part.
    offset: [f64; 2],
}

/// Where the line of sight through a pixel meets the level plane at `height`.
fn on_plane(cam: &OrbitCamera, vp: Viewport, px: [f64; 2], height: f64) -> Option<[f64; 2]> {
    let ray = cam.ray_through(px, vp)?;
    if ray.direction[2].abs() < FLAT {
        return None;
    }
    let t = (height - ray.origin[2]) / ray.direction[2];
    (t > 0.0).then(|| {
        [
            ray.origin[0] + t * ray.direction[0],
            ray.origin[1] + t * ray.direction[1],
        ]
    })
}

impl Grab {
    /// The part under a pixel (the nearest one), held where the pixel meets it; `None` where there is no part.
    pub fn at(
        plate: &Plate,
        boxes: &[(u32, [f64; 3], [f64; 3])],
        cam: &OrbitCamera,
        vp: Viewport,
        px: [f64; 2],
    ) -> Option<Grab> {
        let ray = cam.ray_through(px, vp)?;
        let (t, id) = boxes
            .iter()
            .filter_map(|(id, lo, hi)| ray_hits_box(&ray, *lo, *hi).map(|t| (t, *id)))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let part = plate.get(id)?;
        let point = [0, 1, 2].map(|a| ray.origin[a] + t * ray.direction[a]);
        Some(Grab {
            id,
            height: point[2],
            offset: [part.pos[0] - point[0], part.pos[1] - point[1]],
        })
    }

    /// Where the middle of the part goes with the pointer at a pixel, held on a bed of this size.
    pub fn to(
        &self,
        cam: &OrbitCamera,
        vp: Viewport,
        px: [f64; 2],
        bed: [f64; 2],
    ) -> Option<[f64; 2]> {
        let p = on_plane(cam, vp, px, self.height)?;
        Some([
            (p[0] + self.offset[0]).clamp(0.0, bed[0].max(0.0)),
            (p[1] + self.offset[1]).clamp(0.0, bed[1].max(0.0)),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::mesh::cube;

    const BED: [f64; 2] = [200.0, 200.0];

    #[test]
    fn a_drag_takes_the_part_under_the_pointer_and_keeps_it_on_the_bed() {
        let vp = Viewport::new(800.0, 600.0).unwrap();
        let mut plate = Plate::new();
        let id = plate.add("cube", cube(20.0), BED).unwrap();
        let mut cam = OrbitCamera::default();
        cam.reset_for_plate(BED[0], BED[1], vp);
        let boxes: Vec<_> = plate
            .objects
            .iter()
            .filter_map(|o| o.world_bounds().map(|(lo, hi)| (o.id, lo, hi)))
            .collect();
        let px = cam.project([100.0, 100.0, 20.0], vp).unwrap();
        let grab = Grab::at(&plate, &boxes, &cam, vp, px).unwrap();
        assert_eq!(grab.id, id);
        // without moving, the part stays
        let same = grab.to(&cam, vp, px, BED).unwrap();
        assert!((same[0] - 100.0).abs() < 1e-6 && (same[1] - 100.0).abs() < 1e-6);
        // it goes as far as the pointer goes on the plane it is held by
        let there = cam.project([130.0, 80.0, grab.height], vp).unwrap();
        let moved = grab.to(&cam, vp, there, BED).unwrap();
        let held = on_plane(&cam, vp, px, grab.height).unwrap();
        assert!(
            (moved[0] - (130.0 + 100.0 - held[0])).abs() < 1e-6,
            "{moved:?}"
        );
        assert!(
            (moved[1] - (80.0 + 100.0 - held[1])).abs() < 1e-6,
            "{moved:?}"
        );
        // and never off the bed
        let far = cam.project([600.0, 100.0, grab.height], vp).unwrap();
        assert_eq!(grab.to(&cam, vp, far, BED).unwrap()[0], 200.0);
        // a pointer on the empty bed takes nothing
        let corner = cam.project([5.0, 5.0, 0.0], vp).unwrap();
        assert!(Grab::at(&plate, &boxes, &cam, vp, corner).is_none());
    }
}
