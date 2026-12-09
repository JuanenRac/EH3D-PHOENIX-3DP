// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-gcode/src/speed.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The speed checker of a program: it reads the feed rates of the moves of a G-code program that someone else wrote and finds every one that goes past the speed a model is stated to
//! move at. It is a reader and nothing else: no line is changed, run or sent, and a speed is never cut down to the limit.

use crate::check::{command_of, commands, is_classic, program_lines, words_of};
use std::fmt;

/// How far past the limit a speed may go before it is told: the rounding of a feed rate written in millimetres a minute.
const TOLERANCE_MM_S: f64 = 1e-6;

/// Why a speed is not allowed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpeedError {
    /// The speed asked for and the limit of the model, both in millimetres a second.
    Above { speed_mm_s: f64, limit_mm_s: f64 },
    /// The speed is not a number.
    NotFinite,
    /// The speed is below zero (the figure as written, in the unit of the program).
    Negative(f64),
}

impl fmt::Display for SpeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpeedError::Above {
                speed_mm_s,
                limit_mm_s,
            } => write!(
                f,
                "a speed of {speed_mm_s:.1} mm/s is above the limit of {limit_mm_s:.1} mm/s"
            ),
            SpeedError::NotFinite => write!(f, "the speed is not a number"),
            SpeedError::Negative(v) => write!(f, "the speed {v} is below zero"),
        }
    }
}

/// A line that asks for a speed that is not allowed.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedViolation {
    /// The line number, starting at 1.
    pub line: usize,
    /// The command as it was written.
    pub command: String,
    pub error: SpeedError,
}

/// Judges one figure: `unit` is the millimetres in a unit of the program and the feed rate is in units a minute.
fn judge(value: Result<f64, ()>, unit: f64, per_minute: bool, limit: f64) -> Option<SpeedError> {
    let n = match value {
        Ok(n) if n.is_finite() => n,
        _ => return Some(SpeedError::NotFinite),
    };
    if n < 0.0 {
        return Some(SpeedError::Negative(n));
    }
    let mm_s = if per_minute {
        n * unit / 60.0
    } else {
        n * unit
    };
    (mm_s > limit + TOLERANCE_MM_S).then_some(SpeedError::Above {
        speed_mm_s: mm_s,
        limit_mm_s: limit,
    })
}

/// Checks the feed rates of a whole program against `max_mm_s`, the speed a model is stated to move at.
///
/// What it reads: the `F` word of `G0`, `G1`, `G2` and `G3` (units a minute, millimetres or inches as `G21` and `G20` say) and the `VELOCITY` of `SET_VELOCITY_LIMIT` (millimetres a
/// second), which is how a Klipper program raises the speed the machine allows itself. A command is read with or without blanks, behind a line number and a checksum, a second
/// command on the same line is looked at too and a carriage return ends a line. Comments are ignored. A value that is not a number is reported as such. A limit that is not a
/// positive number judges nothing.
pub fn check_speeds(text: &str, max_mm_s: f64) -> Vec<SpeedViolation> {
    let mut out = Vec::new();
    if max_mm_s.is_nan() || max_mm_s <= 0.0 {
        return out;
    }
    let mut unit = 1.0_f64;
    for (i, raw) in program_lines(text).enumerate() {
        let code = command_of(raw);
        if code.is_empty() {
            continue;
        }
        let mut found: Vec<SpeedError> = Vec::new();
        if is_classic(code) {
            let words = words_of(code);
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
                    ('G', 0..=3) => {
                        for &(l, v) in command.iter().skip(1) {
                            if l == 'F' {
                                found.extend(judge(v, unit, true, max_mm_s));
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else {
            let tokens: Vec<&str> = code.split_ascii_whitespace().collect();
            if tokens[0].eq_ignore_ascii_case("SET_VELOCITY_LIMIT") {
                for token in tokens.iter().skip(1) {
                    if let Some((key, v)) = token.split_once('=') {
                        if key.eq_ignore_ascii_case("VELOCITY") {
                            found.extend(judge(
                                v.parse::<f64>().map_err(|_| ()),
                                1.0,
                                false,
                                max_mm_s,
                            ));
                        }
                    }
                }
            }
        }
        for error in found {
            out.push(SpeedViolation {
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
        check_speeds(text, max).iter().map(|v| v.line).collect()
    }

    #[test]
    fn a_feed_rate_is_judged_in_millimetres_a_second() {
        // 12000 mm/min is 200 mm/s: on the limit is allowed, above is not
        assert!(lines("G1 X10 F12000\n", 200.0).is_empty());
        assert_eq!(lines("G1 X10 F12001\n", 200.0), vec![1]);
        let v = check_speeds("G0 F30000\n", 200.0);
        assert!(matches!(
            v[0].error,
            SpeedError::Above { speed_mm_s, limit_mm_s } if (speed_mm_s - 500.0).abs() < 1e-9 && limit_mm_s == 200.0
        ));
        assert_eq!(v[0].command, "G0 F30000");
    }

    #[test]
    fn every_kind_of_move_and_every_way_of_writing_it_is_read() {
        let prog = "G1F99999\nN5 G2 X1 Y1 I1 J0 F99999*12\nG3 X1 Y1 I1 J0 f99999\nG1 X5 ; F99999\nG1 X5 F100\nM104 S200 G1 F99999\nG1 F 99999\n";
        assert_eq!(lines(prog, 100.0), vec![1, 2, 3, 6, 7]);
    }

    #[test]
    fn inches_are_converted() {
        // 600 inches a minute is 254 mm/s
        assert_eq!(lines("G20\nG1 X1 F600\n", 200.0), vec![2]);
        assert!(lines("G20\nG1 X1 F600\nG21\nG1 X1 F600\n", 300.0).is_empty());
        assert_eq!(lines("G20\nG1 F600\nG21\nG1 F600\n", 250.0), vec![2]);
    }

    #[test]
    fn a_figure_that_is_not_a_number_or_is_below_zero_is_told() {
        let v = check_speeds("G1 F\nG1 Fabc\nG1 F-5\nG1 F--5\n", 200.0);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].error, SpeedError::NotFinite);
        assert_eq!(v[1].error, SpeedError::NotFinite);
        assert_eq!(v[2].error, SpeedError::Negative(-5.0));
        assert_eq!(v[3].error, SpeedError::NotFinite);
    }

    #[test]
    fn the_velocity_limit_of_klipper_is_read() {
        let prog = "SET_VELOCITY_LIMIT VELOCITY=300\nset_velocity_limit accel=3000 velocity=150\nSET_VELOCITY_LIMIT VELOCITY=abc\nSET_VELOCITY_LIMIT ACCEL=9000\n";
        assert_eq!(lines(prog, 200.0), vec![1, 3]);
    }

    #[test]
    fn what_is_not_a_move_is_not_a_speed() {
        // F is the feed rate of a move only: `M109 F` and the text of a message are left alone
        let prog = "M109 S200 F9\nM117 G1 F99999\nM106 S255\nG28\nSTART_PRINT F=99999\n";
        assert!(lines(prog, 50.0).is_empty());
    }

    #[test]
    fn a_limit_that_is_not_positive_judges_nothing() {
        assert!(lines("G1 F999999\n", 0.0).is_empty());
        assert!(lines("G1 F999999\n", -1.0).is_empty());
        assert!(lines("G1 F999999\n", f64::NAN).is_empty());
    }

    #[test]
    fn garbage_never_panics() {
        let mut r = p3dp_core::rng::Rng::new(77);
        for _ in 0..300 {
            let n = r.below(60) as usize;
            let s: String = (0..n)
                .map(|_| {
                    [
                        "G1 ",
                        "G20 ",
                        "F",
                        "9",
                        "-",
                        ".",
                        "\n",
                        "\r",
                        ";",
                        "SET_VELOCITY_LIMIT ",
                        "VELOCITY=",
                        "=",
                        " ",
                        "N",
                        "*",
                    ][r.below(15) as usize]
                })
                .collect();
            let _ = check_speeds(&s, 200.0);
        }
    }
}
