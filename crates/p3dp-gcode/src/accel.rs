// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-gcode/src/accel.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The acceleration checker of a program: it reads the accelerations that a G-code program of someone else asks the machine for and finds every one that goes past the acceleration
//! a model is stated to take. It is a reader and nothing else: no line is changed, run or sent, and an acceleration is never cut down to the limit.

use crate::check::{command_of, commands, is_classic, program_lines, words_of};
use std::fmt;

/// How far past the limit an acceleration may go before it is told: the rounding of a figure.
const TOLERANCE_MM_S2: f64 = 1e-6;

/// Why an acceleration is not allowed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AccelError {
    /// The acceleration asked for and the limit of the model, both in millimetres a second squared.
    Above { accel_mm_s2: f64, limit_mm_s2: f64 },
    /// The figure is not a number.
    NotFinite,
    /// The figure is below zero.
    Negative(f64),
}

impl fmt::Display for AccelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccelError::Above {
                accel_mm_s2,
                limit_mm_s2,
            } => write!(
                f,
                "an acceleration of {accel_mm_s2:.0} mm/s2 is above the limit of {limit_mm_s2:.0} mm/s2"
            ),
            AccelError::NotFinite => write!(f, "the acceleration is not a number"),
            AccelError::Negative(v) => write!(f, "the acceleration {v} is below zero"),
        }
    }
}

/// A line that asks for an acceleration that is not allowed.
#[derive(Debug, Clone, PartialEq)]
pub struct AccelViolation {
    /// The line number, starting at 1.
    pub line: usize,
    /// The command as it was written.
    pub command: String,
    pub error: AccelError,
}

fn judge(value: Result<f64, ()>, limit: f64) -> Option<AccelError> {
    let n = match value {
        Ok(n) if n.is_finite() => n,
        _ => return Some(AccelError::NotFinite),
    };
    if n < 0.0 {
        return Some(AccelError::Negative(n));
    }
    (n > limit + TOLERANCE_MM_S2).then_some(AccelError::Above {
        accel_mm_s2: n,
        limit_mm_s2: limit,
    })
}

/// Checks the accelerations of a whole program against `max_mm_s2`, the acceleration a model is stated to take.
///
/// What it reads: `M204` with `S` (printing and travel), `P` (printing) and `T` (travel), which Marlin, RepRapFirmware, Klipper and the Bambu printers all take; `M201` with `X`
/// and `Y`, the highest acceleration of those axes; and the `ACCEL` of `SET_VELOCITY_LIMIT` (Klipper). The acceleration of a retraction (`R`) and of the other axes is not the one
/// of the head and is left alone. A command is read with or without blanks, behind a line number and a checksum, a second command on the same line is looked at too and a
/// carriage return ends a line. Comments are ignored. A value that is not a number is reported as such. A limit that is not a positive number judges nothing.
pub fn check_accelerations(text: &str, max_mm_s2: f64) -> Vec<AccelViolation> {
    let mut out = Vec::new();
    if max_mm_s2.is_nan() || max_mm_s2 <= 0.0 {
        return out;
    }
    for (i, raw) in program_lines(text).enumerate() {
        let code = command_of(raw);
        if code.is_empty() {
            continue;
        }
        let mut found: Vec<AccelError> = Vec::new();
        if is_classic(code) {
            let words = words_of(code);
            for command in commands(&words) {
                let Some(&(letter, Ok(number))) = command.first() else {
                    continue;
                };
                if number.fract() != 0.0 || letter != 'M' {
                    continue;
                }
                let letters: &[char] = match number as i64 {
                    204 => &['S', 'P', 'T'],
                    201 => &['X', 'Y'],
                    _ => continue,
                };
                for &(l, v) in command.iter().skip(1) {
                    if letters.contains(&l) {
                        found.extend(judge(v, max_mm_s2));
                    }
                }
            }
        } else {
            let tokens: Vec<&str> = code.split_ascii_whitespace().collect();
            if tokens[0].eq_ignore_ascii_case("SET_VELOCITY_LIMIT") {
                for token in tokens.iter().skip(1) {
                    if let Some((key, v)) = token.split_once('=') {
                        if key.eq_ignore_ascii_case("ACCEL") {
                            found.extend(judge(v.parse::<f64>().map_err(|_| ()), max_mm_s2));
                        }
                    }
                }
            }
        }
        for error in found {
            out.push(AccelViolation {
                line: i + 1,
                command: raw.split(';').next().unwrap_or("").trim().to_string(),
                error,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, max: f64) -> Vec<usize> {
        check_accelerations(text, max)
            .iter()
            .map(|v| v.line)
            .collect()
    }

    #[test]
    fn an_acceleration_is_judged_in_millimetres_a_second_squared() {
        // on the limit is allowed, above is not
        assert!(lines("M204 S2500\n", 2500.0).is_empty());
        assert_eq!(lines("M204 S2501\n", 2500.0), vec![1]);
        let v = check_accelerations("M204 P9000 T1000\n", 2500.0);
        assert_eq!(v.len(), 1);
        assert!(matches!(
            v[0].error,
            AccelError::Above { accel_mm_s2, limit_mm_s2 } if accel_mm_s2 == 9000.0 && limit_mm_s2 == 2500.0
        ));
        assert_eq!(v[0].command, "M204 P9000 T1000");
    }

    #[test]
    fn every_word_of_the_command_that_sets_the_head_is_judged() {
        let prog = "M204 S9000\nM204 P9000\nM204 T9000\nM204 R9000\nM204 S100 P200 T9000\nM204 S9000 T9000\n";
        let v = check_accelerations(prog, 2500.0);
        let found: Vec<usize> = v.iter().map(|x| x.line).collect();
        // the retraction is left alone; a line with two figures past the limit tells both
        assert_eq!(found, vec![1, 2, 3, 5, 6, 6]);
    }

    #[test]
    fn the_highest_acceleration_of_the_axes_of_the_head_is_judged() {
        let prog = "M201 X9000 Y1000\nM201 Z9000 E9000\nM201 Y9000\nM201 X100 Y100\n";
        assert_eq!(lines(prog, 2500.0), vec![1, 3]);
    }

    #[test]
    fn the_acceleration_of_klipper_is_read() {
        let prog = "SET_VELOCITY_LIMIT ACCEL=9000\nset_velocity_limit accel=2500 velocity=900\nSET_VELOCITY_LIMIT ACCEL=abc\nSET_VELOCITY_LIMIT VELOCITY=900\nSET_VELOCITY_LIMIT ACCEL_TO_DECEL=9000\n";
        assert_eq!(lines(prog, 2500.0), vec![1, 3]);
    }

    #[test]
    fn every_way_of_writing_a_command_is_read() {
        let prog = "M204S9000\nN5 M204 P9000*12\nm204 t9000\nM204 S100 ; S9000\nM104 S200 M204 S9000\nM204 S 9000\n";
        assert_eq!(lines(prog, 2500.0), vec![1, 2, 3, 5, 6]);
    }

    #[test]
    fn a_figure_that_is_not_a_number_or_is_below_zero_is_told() {
        let v = check_accelerations("M204 S\nM204 Sabc\nM204 S-5\nM204 S--5\n", 2500.0);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].error, AccelError::NotFinite);
        assert_eq!(v[1].error, AccelError::NotFinite);
        assert_eq!(v[2].error, AccelError::Negative(-5.0));
        assert_eq!(v[3].error, AccelError::NotFinite);
    }

    #[test]
    fn what_is_not_an_acceleration_is_left_alone() {
        // a message, a move, a temperature and a macro with a figure of its own
        let prog = "M117 M204 S9999\nG1 X5 S9999\nM104 S9999\nM204.1 S9999\nSTART_PRINT ACCEL=9999\nM205 X9999\n";
        assert!(lines(prog, 50.0).is_empty());
    }

    #[test]
    fn a_limit_that_is_not_positive_judges_nothing() {
        assert!(lines("M204 S999999\n", 0.0).is_empty());
        assert!(lines("M204 S999999\n", -1.0).is_empty());
        assert!(lines("M204 S999999\n", f64::NAN).is_empty());
    }

    #[test]
    fn garbage_never_panics() {
        let mut r = p3dp_core::rng::Rng::new(78);
        for _ in 0..300 {
            let n = r.below(60) as usize;
            let s: String = (0..n)
                .map(|_| {
                    [
                        "M204 ",
                        "M201 ",
                        "S",
                        "P",
                        "9",
                        "-",
                        ".",
                        "\n",
                        "\r",
                        ";",
                        "SET_VELOCITY_LIMIT ",
                        "ACCEL=",
                        "=",
                        " ",
                        "N",
                        "*",
                    ][r.below(16) as usize]
                })
                .collect();
            let _ = check_accelerations(&s, 2500.0);
        }
    }
}
