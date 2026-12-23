// =============================================================================
// EH3D-PHOENIX-3DP - src/sequence_check.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The check of printing the parts of the bed one after another, as the command `check-sequence` and the window ask for it: every part is sliced where it stands, and the head and
//! the gantry are put against the shape of the parts already finished ([`p3dp_slicer::collide`]). The window runs it on a thread of its own, so it keeps answering while the parts
//! are sliced. The figures of the head and the gantry are careful guesses, not from a maker: they are in a settings file (`collision_settings`), and nothing has been tried on a printer.

use crate::i18n::{fill, Lang, Msg};
use p3dp_core::Mesh;
use p3dp_profiles::PrinterProfile;
use p3dp_slicer::collide::{check_sequence, Collision, CollisionConfig, Part};
use p3dp_slicer::{Machine, Placement, SliceConfig};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// The fewest parts that have something to hit.
pub const MIN_PARTS: usize = 2;

/// What the check found: the order the parts would be printed in (their numbers, the lowest part first) and what the head would hit.
#[derive(Debug, Clone, PartialEq)]
pub struct SequenceOutcome {
    pub order: Vec<usize>,
    pub hits: Vec<Collision>,
}

impl SequenceOutcome {
    /// Nothing would be hit.
    pub fn is_clear(&self) -> bool {
        self.hits.is_empty()
    }

    /// What it says, in the language: the order, then each part hit (the layer, the point, how high the finished part reaches and the step that meets it) or that there is no
    /// collision.
    pub fn lines(&self, lang: Lang) -> Vec<String> {
        let words: Vec<String> = self.order.iter().map(ToString::to_string).collect();
        let mut out = vec![fill(Msg::SeqOrder.tr(lang), &[&words.join(", ")])];
        for h in &self.hits {
            let what = match h.step {
                Some(i) => fill(Msg::SeqStepHead.tr(lang), &[&(i + 1).to_string()]),
                None => Msg::SeqStepGantry.tr(lang).to_string(),
            };
            out.push(fill(
                Msg::SeqHit.tr(lang),
                &[
                    &h.printing.to_string(),
                    &h.finished.to_string(),
                    &h.layer.to_string(),
                    &format!("{:.1}", h.z_mm),
                    &format!("{:.1}", h.at[0]),
                    &format!("{:.1}", h.at[1]),
                    &format!("{:.1}", h.reaches_mm),
                    &what,
                ],
            ));
        }
        if self.hits.is_empty() {
            out.push(Msg::SeqClear.tr(lang).to_string());
        }
        out
    }
}

/// What `--find-gap` found, in the eight languages: the least extra room that clears every part, or that none that fits the bed does.
pub fn gap_line(lang: Lang, gap_mm: Option<f64>) -> String {
    const FOUND: [&str; 8] = [
        "with --gap {} nothing would be hit",
        "con --gap {} no habría ningún choque",
        "mit --gap {} würde nichts angestoßen",
        "avec --gap {} rien ne serait heurté",
        "con --gap {} non ci sarebbero urti",
        "--gap {} を指定すると何にも当たりません",
        "使用 --gap {} 就不会发生碰撞",
        "com --gap {} não haveria nenhuma colisão",
    ];
    const NONE: [&str; 8] = [
        "no extra room that still fits the bed avoids the collisions",
        "ninguna separación que quepa en la cama evita los choques",
        "kein zusätzlicher Abstand, der noch auf das Bett passt, verhindert die Kollisionen",
        "aucun espace supplémentaire tenant sur le plateau n'évite les collisions",
        "nessuno spazio aggiuntivo che stia sul piano evita gli urti",
        "ベッドに収まる間隔では衝突を避けられません",
        "在热床容纳范围内增加间距也无法避免碰撞",
        "nenhum espaço adicional que caiba na mesa evita as colisões",
    ];
    let at = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    match gap_mm {
        Some(g) => fill(FOUND[at], &[&format!("{g:.0}")]),
        None => NONE[at].to_string(),
    }
}

/// The figures of the head and the gantry: the careful defaults when no file is named, else the file (a mistake in it names the file).
pub fn collision_config(settings_file: &str) -> Result<CollisionConfig, String> {
    let path = settings_file.trim();
    if path.is_empty() {
        return Ok(CollisionConfig::default());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    CollisionConfig::from_text(&text).map_err(|e| format!("{path}: {e}"))
}

/// Slices every part where it stands and checks the order they are printed in. The parts are numbered from 1 in the order given. Fewer than [`MIN_PARTS`] are refused.
pub fn check_parts(
    parts: &[Mesh],
    printer: &PrinterProfile,
    config: &SliceConfig,
    collide: &CollisionConfig,
) -> Result<SequenceOutcome, String> {
    if parts.len() < MIN_PARTS {
        return Err(Msg::SeqCheckNeedParts.tr(Lang::En).to_string());
    }
    let machine = Machine::from_profile(printer).map_err(|e| e.to_string())?;
    let mut config = config.clone();
    // every part is sliced where it stands on the bed
    config.placement = Placement::Origin;
    let mut plans = Vec::new();
    for (i, mesh) in parts.iter().enumerate() {
        let plan = p3dp_slicer::plan(mesh, &machine, &config)
            .map_err(|e| format!("part {}: {e}", i + 1))?;
        plans.push((i + 1, plan));
    }
    let list: Vec<Part> = plans
        .iter()
        .map(|(id, plan)| Part { id: *id, plan })
        .collect();
    let (order, hits) = check_sequence(&list, collide).map_err(|e| e.to_string())?;
    Ok(SequenceOutcome { order, hits })
}

/// A check running on its own thread.
pub struct SequenceJob {
    rx: Receiver<Result<SequenceOutcome, String>>,
}

impl SequenceJob {
    /// Starts the check of the parts (their meshes as they stand on the bed). The settings file is read on the thread too.
    pub fn spawn(
        parts: Vec<Mesh>,
        printer: PrinterProfile,
        config: SliceConfig,
        settings_file: String,
    ) -> SequenceJob {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let answer = collision_config(&settings_file)
                .and_then(|c| check_parts(&parts, &printer, &config, &c));
            let _ = tx.send(answer);
        });
        SequenceJob { rx }
    }

    /// The answer, once there is one (`None` while it runs). A thread that ended with no answer is an error.
    pub fn poll(&self) -> Option<Result<SequenceOutcome, String>> {
        match self.rx.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("the check ended without an answer".to_string()))
            }
        }
    }

    /// Waits for the answer (for a caller with no window).
    pub fn wait(self) -> Result<SequenceOutcome, String> {
        self.rx
            .recv()
            .unwrap_or_else(|_| Err("the check ended without an answer".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::Plate;
    use p3dp_core::mesh::cube;
    use p3dp_profiles::Catalog;

    fn printer() -> PrinterProfile {
        Catalog::builtin()
            .unwrap()
            .find("bambu-lab-a1")
            .unwrap()
            .clone()
    }

    /// Two cubes of 20 mm arranged on the bed, as the parts of the bed are (their places are the bed's).
    fn two_cubes() -> Vec<Mesh> {
        let mut plate = Plate::new();
        let id = plate.add("cube", cube(20.0), [256.0, 256.0]).unwrap();
        assert_eq!(plate.duplicate(id, 1).len(), 1);
        plate.arrange([256.0, 256.0], 10.0, 5.0);
        plate
            .objects
            .iter()
            .map(|o| o.world_mesh().unwrap())
            .collect()
    }

    fn narrow() -> CollisionConfig {
        CollisionConfig::from_text(
            "head_sections = 0:2:2\ngantry_half_y_mm = 0\nmargin_mm = 0\ncell_mm = 0.5\n",
        )
        .unwrap()
    }

    #[test]
    fn the_careful_head_hits_the_part_finished_before_and_a_narrow_one_clears_it() {
        let cfg = SliceConfig::default();
        let careful =
            check_parts(&two_cubes(), &printer(), &cfg, &CollisionConfig::default()).unwrap();
        assert!(!careful.is_clear(), "{careful:?}");
        assert_eq!(careful.order.len(), 2);
        let clear = check_parts(&two_cubes(), &printer(), &cfg, &narrow()).unwrap();
        assert!(clear.is_clear() && clear.order.len() == 2, "{clear:?}");
    }

    #[test]
    fn the_lines_are_told_in_every_language_without_a_hole() {
        let cfg = SliceConfig::default();
        let hit = check_parts(&two_cubes(), &printer(), &cfg, &CollisionConfig::default()).unwrap();
        let clear = check_parts(&two_cubes(), &printer(), &cfg, &narrow()).unwrap();
        for lang in Lang::ALL {
            for o in [&hit, &clear] {
                let lines = o.lines(lang);
                assert_eq!(lines.len(), 1 + o.hits.len().max(1));
                assert!(lines.iter().all(|l| !l.contains("{}")), "{lines:?}");
            }
        }
        assert!(hit.lines(Lang::En)[1].contains("would hit"));
        assert!(clear.lines(Lang::Es)[1].contains("ninguna colisión"));
    }

    #[test]
    fn one_part_has_nothing_to_hit_and_a_bad_settings_file_names_the_file() {
        let cfg = SliceConfig::default();
        let one = check_parts(&[cube(20.0)], &printer(), &cfg, &narrow());
        assert!(one.is_err());
        assert_eq!(collision_config("").unwrap(), CollisionConfig::default());
        assert_eq!(collision_config("  ").unwrap(), CollisionConfig::default());
        let missing = collision_config("no/such/collision.cfg").unwrap_err();
        assert!(missing.contains("collision.cfg"), "{missing}");
        let dir = std::env::temp_dir();
        let file = dir.join(format!("p3dp_seq_check_{}.cfg", std::process::id()));
        std::fs::write(&file, "head = 1\n").unwrap();
        let bad = collision_config(file.to_str().unwrap()).unwrap_err();
        assert!(bad.contains("p3dp_seq_check_"), "{bad}");
        std::fs::write(&file, "head_sections = 0:2:2\nmargin_mm = 0\n").unwrap();
        assert!(collision_config(file.to_str().unwrap()).is_ok());
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn the_check_runs_on_a_thread_and_gives_the_same_answer() {
        let file = std::env::temp_dir().join(format!("p3dp_seq_job_{}.cfg", std::process::id()));
        std::fs::write(
            &file,
            "head_sections = 0:2:2\ngantry_half_y_mm = 0\nmargin_mm = 0\ncell_mm = 0.5\n",
        )
        .unwrap();
        let job = SequenceJob::spawn(
            two_cubes(),
            printer(),
            SliceConfig::default(),
            file.to_str().unwrap().to_string(),
        );
        let answer = job.wait().unwrap();
        assert!(answer.is_clear());
        std::fs::remove_file(&file).unwrap();
        // a file that is not there is told, not a panic
        let job = SequenceJob::spawn(
            two_cubes(),
            printer(),
            SliceConfig::default(),
            "no/such/file.cfg".to_string(),
        );
        assert!(job.wait().unwrap_err().contains("file.cfg"));
    }
}
