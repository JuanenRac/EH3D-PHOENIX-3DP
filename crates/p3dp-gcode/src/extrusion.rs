// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-gcode/src/extrusion.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The filament checker of a program: it reads how much filament a G-code program of someone else pushes or pulls in one move, and what it asks of a change of filament, and finds
//! every figure that is absurd. It is a reader and nothing else: no line is changed, run or sent, and a length is never cut down to the limit. It also lists the lines that stop the
//! print and wait for a person, which is not a fault but a thing to know before a program runs unattended.

use crate::check::{command_of, commands, is_classic, program_lines, words_of, Word};
use p3dp_core::Dialect;
use std::fmt;

/// How far past a limit a length may go before it is told: the rounding of a figure.
const TOLERANCE_MM: f64 = 1e-6;

/// The lengths of filament from which a figure is told as absurd. They are not the limits of a printer (a maker does not state them) but of common sense, and every program that
/// this program writes stays far below them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtrusionLimits {
    /// The longest piece of filament that one move may pull back, in millimetres.
    pub max_retract_mm: f64,
    /// The longest piece of filament that one move may push, in millimetres.
    pub max_extrude_mm: f64,
    /// The longest length that a change of filament (`M600`, `M701`, `M702`) may ask to pull back, load or unload, in millimetres.
    pub max_change_mm: f64,
}

impl Default for ExtrusionLimits {
    fn default() -> ExtrusionLimits {
        ExtrusionLimits {
            max_retract_mm: 30.0,
            max_extrude_mm: 200.0,
            max_change_mm: 600.0,
        }
    }
}

/// Why a length of filament is not allowed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExtrusionError {
    /// A move pulls back more filament than the limit allows.
    Retract { mm: f64, limit_mm: f64 },
    /// A move pushes more filament than the limit allows.
    Extrude { mm: f64, limit_mm: f64 },
    /// A change of filament asks for a length past the limit.
    Change { word: char, mm: f64, limit_mm: f64 },
    /// The figure is not a number.
    NotFinite,
    /// The length of a change of filament is below zero.
    Negative(f64),
}

impl fmt::Display for ExtrusionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExtrusionError::Retract { mm, limit_mm } => write!(
                f,
                "a move pulls back {mm:.1} mm of filament, more than the limit of {limit_mm:.1} mm"
            ),
            ExtrusionError::Extrude { mm, limit_mm } => write!(
                f,
                "a move pushes {mm:.1} mm of filament, more than the limit of {limit_mm:.1} mm"
            ),
            ExtrusionError::Change {
                word,
                mm,
                limit_mm,
            } => write!(
                f,
                "a change of filament asks for {mm:.1} mm ({word}), more than the limit of {limit_mm:.1} mm"
            ),
            ExtrusionError::NotFinite => write!(f, "the length of filament is not a number"),
            ExtrusionError::Negative(v) => {
                write!(f, "the length of filament {v} is below zero")
            }
        }
    }
}

/// A line that asks for a length of filament that is not allowed.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtrusionViolation {
    /// The line number, starting at 1.
    pub line: usize,
    /// The command as it was written.
    pub command: String,
    pub error: ExtrusionError,
}

/// A line that stops the print and waits for a person: the pause for a change of colour or an insert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pause {
    /// The line number, starting at 1.
    pub line: usize,
    /// The command as it was written.
    pub command: String,
}

fn value(words: &[Word], letter: char) -> Option<Result<f64, ()>> {
    words.iter().skip(1).find(|w| w.0 == letter).map(|w| w.1)
}

/// The text of a command as it was written, without its comment.
fn written(raw: &str) -> String {
    raw.split(';').next().unwrap_or("").trim().to_string()
}

/// Judges the length of a change of filament.
fn judge_change(word: char, v: Result<f64, ()>, limit: f64) -> Option<ExtrusionError> {
    match v {
        Ok(n) if n.is_finite() => {
            if n < 0.0 {
                Some(ExtrusionError::Negative(n))
            } else if n > limit + TOLERANCE_MM {
                Some(ExtrusionError::Change {
                    word,
                    mm: n,
                    limit_mm: limit,
                })
            } else {
                None
            }
        }
        _ => Some(ExtrusionError::NotFinite),
    }
}

/// Checks the filament of a whole program against `limits`.
///
/// What it reads: the `E` word of `G0`, `G1`, `G2` and `G3` (a position when the extruder is absolute, `M82` or `G90`, and a length when it is relative, `M83` or `G91`; `G92 E`
/// moves the origin; millimetres or inches as `G21` and `G20` say) and the lengths of `M600` (`E`, `L` and `U`), `M701` (`L`) and `M702` (`U`). A command is read with or without
/// blanks, behind a line number and a checksum, a second command on the same line is looked at too and a carriage return ends a line. Comments are ignored. A limit that is not a
/// positive number is not judged.
pub fn check_extrusion(text: &str, limits: &ExtrusionLimits) -> Vec<ExtrusionViolation> {
    check_extrusion_for(text, limits, Dialect::Marlin)
}

/// [`check_extrusion`] for the firmware the program is for: in Klipper and RepRapFirmware `G90` and `G91` leave the mode of the extruder alone.
pub fn check_extrusion_for(
    text: &str,
    limits: &ExtrusionLimits,
    dialect: Dialect,
) -> Vec<ExtrusionViolation> {
    let g9x = matches!(dialect, Dialect::Marlin | Dialect::Bambu);
    let mut out = Vec::new();
    let positive = |v: f64| v.is_finite() && v > 0.0;
    let (judge_retract, judge_extrude, judge_changes) = (
        positive(limits.max_retract_mm),
        positive(limits.max_extrude_mm),
        positive(limits.max_change_mm),
    );
    let mut unit = 1.0_f64;
    let mut absolute = true;
    let mut e = 0.0_f64;
    for (i, raw) in program_lines(text).enumerate() {
        let code = command_of(raw);
        if code.is_empty() || !is_classic(code) {
            continue;
        }
        let words = words_of(code);
        let mut found: Vec<ExtrusionError> = Vec::new();
        for command in commands(&words) {
            let Some(&(letter, Ok(number))) = command.first() else {
                continue;
            };
            if number.fract() != 0.0 {
                continue;
            }
            match (letter, number as i64) {
                ('G', 20) => unit = 25.4,
                ('G', 21) => unit = 1.0,
                ('G', 90) if g9x => absolute = true,
                ('G', 91) if g9x => absolute = false,
                ('M', 82) => absolute = true,
                ('M', 83) => absolute = false,
                ('G', 92) => match value(command, 'E') {
                    Some(Ok(v)) if v.is_finite() => e = v * unit,
                    Some(Ok(_)) => found.push(ExtrusionError::NotFinite),
                    // a bare `G92 E` is an origin at zero; a sign or a point with no figure is not
                    Some(Err(())) => {
                        if text_after_e_starts_like_a_figure(code) {
                            found.push(ExtrusionError::NotFinite);
                        } else {
                            e = 0.0;
                        }
                    }
                    None => {}
                },
                ('G', 0..=3) => match value(command, 'E') {
                    Some(Ok(v)) if v.is_finite() => {
                        let v = v * unit;
                        let delta = if absolute { v - e } else { v };
                        if absolute {
                            e = v;
                        } else {
                            e += v;
                        }
                        if judge_retract && -delta > limits.max_retract_mm + TOLERANCE_MM {
                            found.push(ExtrusionError::Retract {
                                mm: -delta,
                                limit_mm: limits.max_retract_mm,
                            });
                        } else if judge_extrude && delta > limits.max_extrude_mm + TOLERANCE_MM {
                            found.push(ExtrusionError::Extrude {
                                mm: delta,
                                limit_mm: limits.max_extrude_mm,
                            });
                        }
                    }
                    Some(_) => found.push(ExtrusionError::NotFinite),
                    None => {}
                },
                ('M', 600) if judge_changes => {
                    for l in ['E', 'L', 'U'] {
                        if let Some(v) = value(command, l) {
                            found.extend(judge_change(l, v, limits.max_change_mm));
                        }
                    }
                }
                ('M', 701) if judge_changes => {
                    if let Some(v) = value(command, 'L') {
                        found.extend(judge_change('L', v, limits.max_change_mm));
                    }
                }
                ('M', 702) if judge_changes => {
                    if let Some(v) = value(command, 'U') {
                        found.extend(judge_change('U', v, limits.max_change_mm));
                    }
                }
                _ => {}
            }
        }
        for error in found {
            out.push(ExtrusionViolation {
                line: i + 1,
                command: written(raw),
                error,
            });
        }
    }
    out
}

/// Whether what follows the last `E` of a command starts like a figure (a sign or a point), which tells `G92 E-` (not a number) from `G92 E` (an origin at zero).
fn text_after_e_starts_like_a_figure(code: &str) -> bool {
    let Some(at) = code.to_ascii_uppercase().rfind('E') else {
        return false;
    };
    code[at + 1..].trim_start().starts_with(['+', '-', '.'])
}

/// The lines that stop the print and wait for a person: `M600` and `M601` (change of filament, pause), `M25` (pause), `M226` (RepRapFirmware), `M0` and `M1` with no time given (not as the last command: RepRapFirmware ends a job with it), the
/// macro `PAUSE` of Klipper and `M400 U1` of the Bambu printers. A program that is meant to run unattended should not have one.
pub fn pauses(text: &str) -> Vec<Pause> {
    let mut out = Vec::new();
    let last = program_lines(text)
        .enumerate()
        .filter(|(_, raw)| !command_of(raw).is_empty())
        .map(|(i, _)| i)
        .max()
        .unwrap_or(0);
    for (i, raw) in program_lines(text).enumerate() {
        let code = command_of(raw);
        if code.is_empty() {
            continue;
        }
        let stops = if is_classic(code) {
            let words = words_of(code);
            commands(&words).into_iter().any(|command| {
                let Some(&(letter, Ok(number))) = command.first() else {
                    return false;
                };
                if number.fract() != 0.0 {
                    return false;
                }
                match (letter, number as i64) {
                    ('M', 600 | 601 | 25 | 226) => true,
                    // a stop with no time given waits for a person, unless it is the end of the program (RepRapFirmware ends a job with it)
                    ('M', 0 | 1) => {
                        i < last && value(command, 'P').is_none() && value(command, 'S').is_none()
                    }
                    ('M', 400) => value(command, 'U') == Some(Ok(1.0)),
                    _ => false,
                }
            })
        } else {
            code.split_ascii_whitespace()
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case("PAUSE"))
        };
        if stops {
            out.push(Pause {
                line: i + 1,
                command: written(raw),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: ExtrusionLimits = ExtrusionLimits {
        max_retract_mm: 30.0,
        max_extrude_mm: 200.0,
        max_change_mm: 600.0,
    };

    fn lines(text: &str) -> Vec<usize> {
        check_extrusion(text, &L).iter().map(|v| v.line).collect()
    }

    #[test]
    fn a_retraction_and_a_push_past_the_limit_are_told_and_on_it_is_allowed() {
        assert!(lines("M83\nG1 E-30\nG1 E200\n").is_empty());
        assert_eq!(lines("M83\nG1 E-30.1\nG1 E200.1\n"), vec![2, 3]);
        let v = check_extrusion("M83\nG1 E-500 F300\n", &L);
        assert!(matches!(
            v[0].error,
            ExtrusionError::Retract { mm, limit_mm } if (mm - 500.0).abs() < 1e-9 && limit_mm == 30.0
        ));
        assert_eq!(v[0].command, "G1 E-500 F300");
    }

    #[test]
    fn an_absolute_extruder_is_judged_by_the_step_and_not_by_the_position() {
        // far along the spool is fine; the step is what counts
        assert!(lines("M82\nG1 E100\nG1 E250\nG1 E249\n").is_empty());
        assert_eq!(lines("M82\nG1 E100\nG1 E400\n"), vec![3]);
        assert_eq!(lines("M82\nG1 E100\nG1 E10\n"), vec![3]);
        // a new origin moves the position
        assert!(lines("M82\nG1 E100\nG92 E0\nG1 E10\n").is_empty());
        assert_eq!(lines("M82\nG1 E100\nG92 E0\nG1 E-100\n"), vec![4]);
    }

    #[test]
    fn a_bare_new_origin_of_the_extruder_is_an_origin_at_zero() {
        assert!(lines("M82\nG1 E100\nG92 E\nG1 E10\n").is_empty());
        assert_eq!(lines("M82\nG1 E100\nG92 E-\nG1 E101\n"), vec![3]);
        assert_eq!(lines("G92 E.\n"), vec![1]);
    }

    #[test]
    fn the_mode_of_the_extruder_follows_the_program() {
        // the absolute mode is the start of a firmware; G91 makes the extruder relative
        assert_eq!(lines("G1 E-100\n"), vec![1]);
        assert_eq!(lines("G91\nG1 E-100\nG90\nG92 E0\nG1 E-100\n"), vec![2, 5]);
        assert!(lines("M83\nG1 E-5\nG1 E5\nM82\nG92 E0\nG1 E5\n").is_empty());
    }

    #[test]
    fn inches_are_converted() {
        // 2 inches are 50.8 mm
        assert_eq!(lines("G20\nM83\nG1 E-2\n"), vec![3]);
        assert!(lines("G20\nM83\nG1 E-1\nG21\nG1 E-2\n").is_empty());
    }

    #[test]
    fn every_kind_of_move_and_every_way_of_writing_it_is_read() {
        let prog = "M83\nG1E-99\nN5 G2 X1 Y1 I1 J0 E-99*12\nG3 X1 Y1 I1 J0 e-99\nG1 X5 ; E-99\nM104 S200 G1 E-99\nG1 E -99\nG0 E-99\n";
        assert_eq!(lines(prog), vec![2, 3, 4, 6, 7, 8]);
    }

    #[test]
    fn a_figure_that_is_not_a_number_is_told() {
        assert_eq!(lines("G1 E\nG1 Eabc\nG1 E--5\nG1 E-\n"), vec![1, 2, 3, 4]);
        // so is one too long to be a number: it reads as infinite
        let huge = format!("G1 E{}\n", "9".repeat(400));
        let v = check_extrusion(&huge, &L);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].error, ExtrusionError::NotFinite);
        let tiny = format!("G1 E-{}\n", "9".repeat(400));
        assert_eq!(
            check_extrusion(&tiny, &L)[0].error,
            ExtrusionError::NotFinite
        );
    }

    #[test]
    fn a_number_that_is_not_finite_does_not_move_the_position() {
        let huge = "9".repeat(400);
        let prog = format!("M82\nG1 E10\nG1 E{huge}\nG1 E20\n");
        // the third line is told and the fourth is a step of 10 from where the second left it
        assert_eq!(lines(&prog), vec![3]);
    }

    #[test]
    fn a_change_of_filament_is_judged_by_its_lengths() {
        assert!(lines("M600\nM600 E5 L80 U80\nM701 L50\nM702 U50\n").is_empty());
        assert_eq!(lines("M600 L9999\nM701 L9999\nM702 U9999\n"), vec![1, 2, 3]);
        let v = check_extrusion("M600 E-5 L80\nM600 Labc\nM600 U700\n", &L);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].error, ExtrusionError::Negative(-5.0));
        assert_eq!(v[1].error, ExtrusionError::NotFinite);
        assert!(matches!(
            v[2].error,
            ExtrusionError::Change { word: 'U', mm, limit_mm } if mm == 700.0 && limit_mm == 600.0
        ));
        // the other letters are not lengths of the change
        assert!(lines("M600 X9999 Y9999 Z9999\nM701 U9999\nM702 L9999\n").is_empty());
    }

    #[test]
    fn what_is_not_a_move_of_filament_is_left_alone() {
        let prog =
            "M117 G1 E-999\nM104 S200 E-999\nG28 E-999\nSTART_PRINT E=-999\nM221 S-999\nG10\nG11\n";
        assert!(lines(prog).is_empty());
    }

    #[test]
    fn a_limit_that_is_not_positive_judges_nothing_of_its_kind() {
        let off = ExtrusionLimits {
            max_retract_mm: 0.0,
            max_extrude_mm: f64::NAN,
            max_change_mm: -1.0,
        };
        assert!(check_extrusion("M83\nG1 E-999\nG1 E999\nM600 L9999\n", &off).is_empty());
        // a figure that is not a number is told all the same
        assert_eq!(check_extrusion("G1 Eabc\n", &off).len(), 1);
    }

    #[test]
    fn the_lines_that_wait_for_a_person_are_listed() {
        let prog = "M600\nM601\nM25\nM226\nM0\nM1\nM0 S5\nM1 P500\nPAUSE\npause\nM400 U1\nM400\nM400 U0\nM117 M600\n; M600\nG1 X5\nM104 S200 M600\nRESUME\n";
        let found: Vec<usize> = pauses(prog).iter().map(|p| p.line).collect();
        assert_eq!(found, vec![1, 2, 3, 4, 5, 6, 9, 10, 11, 17]);
        assert_eq!(pauses("M600 ; for the new colour\n")[0].command, "M600");
        assert!(pauses("").is_empty());
    }

    #[test]
    fn the_pause_the_writer_makes_is_found_in_every_dialect() {
        use crate::writer::Writer;
        use p3dp_core::{Dialect, TempLimits};
        let limits = TempLimits {
            nozzle_c: 290.0,
            bed_c: 120.0,
            chamber_c: Some(55.0),
        };
        for d in [
            Dialect::Marlin,
            Dialect::Klipper,
            Dialect::Rrf,
            Dialect::Bambu,
        ] {
            let mut w = Writer::new(d, limits, [250.0; 3]).unwrap();
            w.pause();
            let text = w.finish().unwrap();
            assert_eq!(pauses(&text).len(), 1, "{d}\n{text}");
            assert!(check_extrusion(&text, &L).is_empty());
        }
    }

    #[test]
    fn garbage_never_panics() {
        let mut r = p3dp_core::rng::Rng::new(321);
        for _ in 0..300 {
            let n = r.below(60) as usize;
            let s: String = (0..n)
                .map(|_| {
                    [
                        "G1 ", "G92 ", "M600 ", "M82\n", "M83\n", "E", "L", "U", "9", "-", ".",
                        "\n", "\r", ";", "PAUSE ", " ", "N", "*",
                    ][r.below(18) as usize]
                })
                .collect();
            let _ = check_extrusion(&s, &L);
            let _ = pauses(&s);
        }
    }

    #[test]
    fn outside_marlin_g90_does_not_make_the_extruder_absolute() {
        let program = "M83\nG1 X0 Y0 Z0.2\nG1 X1 E40\nG1 X2 E40\nG90\nG1 X3 E1\n";
        let limits = ExtrusionLimits {
            max_retract_mm: 10.0,
            max_extrude_mm: 50.0,
            ..ExtrusionLimits::default()
        };
        assert_eq!(check_extrusion(program, &limits).len(), 1);
        for d in [Dialect::Klipper, Dialect::Rrf] {
            assert!(check_extrusion_for(program, &limits, d).is_empty());
            let read = crate::motion::read_motion_for(program, None, d);
            let marlin = crate::motion::read_motion(program, None);
            assert!(read.filament_mm > marlin.filament_mm, "{d:?}");
        }
    }
}
