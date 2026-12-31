// =============================================================================
// EH3D-PHOENIX-3DP - src/history.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Undo and redo of what is on the bed, without a window. A step keeps where each part is; the meshes are kept once, because a part never changes its mesh. The window shows
//! the history the bed after each finished edit (when the pointer is up, so a whole drag is one step).

use crate::objects::{PlacedObject, Plate};
use p3dp_core::Mesh;
use std::collections::BTreeMap;

/// The most steps that can be undone.
pub const STEPS: usize = 100;

#[derive(Debug, Clone, PartialEq)]
struct Placed {
    id: u32,
    name: String,
    pos: [f64; 2],
    rot_deg: [f64; 3],
    scale: [f64; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Step {
    parts: Vec<Placed>,
    selected: Option<u32>,
}

impl Step {
    fn of(plate: &Plate) -> Step {
        Step {
            parts: plate
                .objects
                .iter()
                .map(|o| Placed {
                    id: o.id,
                    name: o.name.clone(),
                    pos: o.pos,
                    rot_deg: o.rot_deg,
                    scale: o.scale,
                })
                .collect(),
            selected: plate.selected,
        }
    }
}

/// The steps before and after what is on the bed now.
#[derive(Debug, Default)]
pub struct History {
    meshes: BTreeMap<u32, Mesh>,
    now: Step,
    done: Vec<Step>,
    undone: Vec<Step>,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Notes what is on the bed; a new step is made only when a part was added, taken off or placed otherwise (choosing another part is not a step).
    pub fn observe(&mut self, plate: &Plate) {
        let step = Step::of(plate);
        if step.parts == self.now.parts {
            self.now.selected = step.selected;
            return;
        }
        for o in &plate.objects {
            self.meshes.entry(o.id).or_insert_with(|| o.mesh.clone());
        }
        self.done.push(std::mem::replace(&mut self.now, step));
        if self.done.len() > STEPS {
            self.done.remove(0);
        }
        self.undone.clear();
        self.forget_unused();
    }

    /// Puts the bed as it was one step before. `false` when there is nothing to undo.
    pub fn undo(&mut self, plate: &mut Plate) -> bool {
        self.observe(plate);
        let Some(step) = self.done.pop() else {
            return false;
        };
        self.undone.push(std::mem::replace(&mut self.now, step));
        self.put(plate);
        true
    }

    /// Does again the last step that was undone. `false` when there is none (an edit made after an undo drops them).
    pub fn redo(&mut self, plate: &mut Plate) -> bool {
        self.observe(plate);
        let Some(step) = self.undone.pop() else {
            return false;
        };
        self.done.push(std::mem::replace(&mut self.now, step));
        self.put(plate);
        true
    }

    /// Starts again from what is on the bed, with nothing to undo (a project was opened).
    pub fn reset(&mut self, plate: &Plate) {
        *self = History::default();
        self.observe(plate);
        self.done.clear();
    }

    fn put(&self, plate: &mut Plate) {
        let objects = self
            .now
            .parts
            .iter()
            .filter_map(|p| {
                let mesh = self.meshes.get(&p.id)?.clone();
                let mut o = PlacedObject::new(p.id, &p.name, mesh);
                (o.pos, o.rot_deg, o.scale) = (p.pos, p.rot_deg, p.scale);
                Some(o)
            })
            .collect();
        plate.restore(objects, self.now.selected);
    }

    fn forget_unused(&mut self) {
        let (now, done, undone) = (&self.now, &self.done, &self.undone);
        self.meshes.retain(|id, _| {
            std::iter::once(now)
                .chain(done)
                .chain(undone)
                .any(|s| s.parts.iter().any(|p| p.id == *id))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::mesh::cube;

    fn part() -> Mesh {
        cube(10.0)
    }

    #[test]
    fn adding_moving_and_taking_off_a_part_can_be_undone_and_done_again() {
        let mut plate = Plate::new();
        let mut history = History::default();
        history.observe(&plate);
        assert!(!history.can_undo() && !history.undo(&mut plate));
        let a = plate.add("a", part(), [200.0, 200.0]).unwrap();
        history.observe(&plate);
        plate.get_mut(a).unwrap().pos = [20.0, 30.0];
        history.observe(&plate);
        // choosing is not a step
        plate.selected = None;
        history.observe(&plate);
        plate.remove(a);
        history.observe(&plate);

        assert!(history.undo(&mut plate));
        assert_eq!(plate.get(a).unwrap().pos, [20.0, 30.0]);
        assert!(history.undo(&mut plate));
        assert_eq!(plate.get(a).unwrap().pos, [100.0, 100.0]);
        assert!(history.undo(&mut plate));
        assert!(plate.is_empty() && !history.can_undo());
        assert!(history.redo(&mut plate));
        assert!(history.redo(&mut plate));
        assert_eq!(plate.get(a).unwrap().pos, [20.0, 30.0]);
        // a part added after an undo drops what could be done again, and its id is new
        let b = plate.add("b", part(), [200.0, 200.0]).unwrap();
        assert!(b > a);
        assert!(!history.redo(&mut plate));
        assert_eq!(plate.len(), 2);
    }

    #[test]
    fn an_edit_that_was_not_noted_yet_is_the_one_undone_and_a_reset_forgets() {
        let mut plate = Plate::new();
        let mut history = History::default();
        let a = plate.add("a", part(), [200.0, 200.0]).unwrap();
        history.observe(&plate);
        plate.get_mut(a).unwrap().rot_deg = [0.0, 0.0, 45.0];
        assert!(history.undo(&mut plate));
        assert_eq!(plate.get(a).unwrap().rot_deg, [0.0; 3]);
        history.reset(&plate);
        assert!(!history.can_undo() && !history.can_redo());
        assert_eq!(plate.len(), 1);
    }

    #[test]
    fn only_the_last_steps_are_kept() {
        let mut plate = Plate::new();
        let mut history = History::default();
        let a = plate.add("a", part(), [200.0, 200.0]).unwrap();
        for i in 0..STEPS + 10 {
            plate.get_mut(a).unwrap().pos = [i as f64, 0.0];
            history.observe(&plate);
        }
        let mut count = 0;
        while history.undo(&mut plate) {
            count += 1;
        }
        assert_eq!(count, STEPS);
    }
}
