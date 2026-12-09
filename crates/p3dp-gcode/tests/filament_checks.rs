// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-gcode/tests/filament_checks.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The checkers of the filament and of the pauses of a program, and the figures too long to be numbers that the reader of the moves must not follow.

use p3dp_core::{Dialect, TempLimits};
use p3dp_gcode::{
    check_extrusion, pauses, read_motion, ExtrusionError, ExtrusionLimits, JobParams, Writer,
};

const VOLUME: [f64; 3] = [220.0, 220.0, 250.0];

const LIMITS: TempLimits = TempLimits {
    nozzle_c: 290.0,
    bed_c: 120.0,
    chamber_c: Some(55.0),
};

#[test]
fn a_figure_too_long_to_be_a_number_is_a_move_outside_and_is_not_followed() {
    // 400 digits read as infinite: it is outside any volume and nobody can go there
    let huge = "9".repeat(400);
    let program = format!("G28\nG1 X10 Y10 Z1\nG1 X{huge}\nG1 Y-{huge}\nG1 Z5 E1\n");
    let m = read_motion(&program, Some(VOLUME));
    let lines: Vec<(usize, char)> = m.outside.iter().map(|o| (o.line, o.axis)).collect();
    assert_eq!(lines, [(3, 'X'), (4, 'Y')]);
    assert_eq!(m.outside_count, 2);
    assert!(m.unfollowed >= 2, "{m:?}");
    // nothing that is drawn or counted is infinite or not a number
    assert!(m.filament_mm.is_finite());
    for layer in &m.layers {
        assert!(layer.z_mm.is_finite() && layer.length_mm.is_finite());
        for s in layer.extrusions.iter().chain(&layer.travels) {
            assert!(s.iter().flatten().all(|v| v.is_finite()), "{s:?}");
        }
    }
    // with no printer nothing is judged, and nothing is infinite either
    let free = read_motion(&program, None);
    assert_eq!(free.outside_count, 0);
    assert!(free.filament_mm.is_finite());
}

#[test]
fn a_figure_too_long_to_be_a_number_does_not_poison_what_follows() {
    let huge = "9".repeat(400);
    // relative moves after it, a new origin with it and an extruder with it: the places that are known stay numbers
    let program = format!(
        "G1 X10 Y10 Z1\nG91\nG1 X{huge}\nG1 X-{huge}\nG90\nG92 X{huge}\nG1 X20 Y20 Z1 E{huge}\nG1 X30 Y30 E1\nG92 E{huge}\nG1 X40 Y40 E2\n"
    );
    let m = read_motion(&program, Some(VOLUME));
    assert!(m.filament_mm.is_finite(), "{m:?}");
    for layer in &m.layers {
        assert!(layer.length_mm.is_finite() && layer.filament_mm.is_finite());
        for s in layer.extrusions.iter().chain(&layer.travels) {
            assert!(s.iter().flatten().all(|v| v.is_finite()), "{s:?}");
        }
    }
}

#[test]
fn what_the_writer_writes_never_goes_past_the_limits_of_the_filament() {
    let limits = ExtrusionLimits::default();
    for d in [
        Dialect::Marlin,
        Dialect::Klipper,
        Dialect::Rrf,
        Dialect::Bambu,
    ] {
        let mut w = Writer::new(d, LIMITS, [250.0; 3]).unwrap();
        w.preamble(&JobParams {
            nozzle_c: 210.0,
            bed_c: 60.0,
            chamber_c: None,
            fan_pct: 100.0,
            estimated_minutes: None,
        })
        .unwrap();
        w.layer(0, 0.2).unwrap();
        w.linear_move(Some(10.0), Some(10.0), Some(0.2), Some(0.5), Some(1200.0))
            .unwrap();
        w.linear_move(Some(20.0), Some(10.0), None, Some(-1.0), Some(1800.0))
            .unwrap();
        w.pause();
        w.end_safe().unwrap();
        let text = w.finish().unwrap();
        assert!(check_extrusion(&text, &limits).is_empty(), "{d}\n{text}");
        assert_eq!(pauses(&text).len(), 1, "{d}\n{text}");
    }
}

#[test]
fn a_program_of_somebody_else_with_an_absurd_filament_is_told_line_by_line() {
    let program = "G28\nM83\nG1 X10 Y10 E0.4 F1200\nG1 E-1 F2400\nG1 E-400 F2400\nG1 X20 E5000\nM600 L90000\nG92 E0\nM82\nG1 E20\nG1 E-5\n";
    let found = check_extrusion(program, &ExtrusionLimits::default());
    let lines: Vec<usize> = found.iter().map(|v| v.line).collect();
    assert_eq!(lines, [5, 6, 7]);
    assert!(matches!(found[0].error, ExtrusionError::Retract { .. }));
    assert!(matches!(found[1].error, ExtrusionError::Extrude { .. }));
    assert!(matches!(
        found[2].error,
        ExtrusionError::Change { word: 'L', .. }
    ));
    // the text of an error says what it is, with the figures
    assert!(found[0].error.to_string().contains("400.0 mm"));
    assert!(found[2].error.to_string().contains("(L)"));
}

#[test]
fn the_limits_of_the_filament_are_the_ones_given() {
    let tight = ExtrusionLimits {
        max_retract_mm: 2.0,
        max_extrude_mm: 10.0,
        max_change_mm: 50.0,
    };
    let program = "M83\nG1 E-3\nG1 E11\nM600 L60\n";
    assert_eq!(check_extrusion(program, &tight).len(), 3);
    assert!(check_extrusion(program, &ExtrusionLimits::default()).is_empty());
}
