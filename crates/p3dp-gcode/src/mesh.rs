// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-gcode/src/mesh.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The map of the bed that a printer measured: read from the text a printer gives and judged for how flat the bed is.
//!
//! Two forms are read. The `[bed_mesh NAME]` section that Klipper saves in its configuration (`points =` followed by one line of comma separated heights for each row, with the
//! optional `x_count` and `y_count`, each line with or without the `#*#` that marks a saved value), and what Marlin prints for `G29 T` and `M420 V1 T1` (`Bed Topography Report`, in
//! the form with the labels `(x,y)`, with the row index before a bar, in the form for a spreadsheet, or as the `Bilinear Leveling Grid` with the row index in front). The heights are in
//! millimetres. It is a reader and a judge and nothing else: nothing is sent to a printer and no height is changed.
//!
//! A point that was not measured, a figure that is not a number, a row that is longer or shorter than the others, a count that disagrees with the rows, a height past 10 mm (no bed is
//! that far from its plane) and a map larger than 64 by 64 are refused with the line, never guessed.

use std::fmt;

/// The most rows and columns of a map.
pub const MAX_SIDE: usize = 64;
/// The most maps read from one text.
pub const MAX_MESHES: usize = 16;
/// A height past this, in millimetres, is not a bed.
pub const IMPLAUSIBLE_MM: f64 = 10.0;

/// Where a map came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshSource {
    Klipper,
    Marlin,
}

/// A map of heights: one list for each row, in the order of the text.
#[derive(Debug, Clone, PartialEq)]
pub struct BedMesh {
    pub source: MeshSource,
    pub name: String,
    pub rows: Vec<Vec<f64>>,
}

/// Why a text was not read as a map.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshError {
    /// The text holds no map.
    NoMesh,
    /// A figure that is not a number (or that is infinite), on a line.
    NotANumber { line: usize },
    /// A point that the printer says it did not measure.
    NotMeasured { line: usize },
    /// A row that does not have as many points as the first one.
    Ragged { line: usize },
    /// A map with more than the most rows or columns.
    TooLarge { line: usize },
    /// More maps than the most.
    TooMany,
    /// A map with fewer than four points.
    TooSmall { name: String },
    /// A height past the most a bed can be from its plane.
    Implausible { line: usize, value_mm: f64 },
    /// The counts the text states are not the rows and columns it holds.
    CountDisagrees { name: String },
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeshError::NoMesh => write!(f, "no map of the bed was found in the text"),
            MeshError::NotANumber { line } => write!(f, "line {line}: a height is not a number"),
            MeshError::NotMeasured { line } => {
                write!(f, "line {line}: a point of the map was not measured")
            }
            MeshError::Ragged { line } => {
                write!(f, "line {line}: a row has another number of points than the first")
            }
            MeshError::TooLarge { line } => {
                write!(f, "line {line}: the map is larger than {MAX_SIDE} by {MAX_SIDE} points")
            }
            MeshError::TooMany => write!(f, "more than {MAX_MESHES} maps in the text"),
            MeshError::TooSmall { name } => write!(f, "the map {name:?} has fewer than four points"),
            MeshError::Implausible { line, value_mm } => write!(
                f,
                "line {line}: a height of {value_mm} mm is past {IMPLAUSIBLE_MM} mm, which no bed is"
            ),
            MeshError::CountDisagrees { name } => write!(
                f,
                "the map {name:?} states a number of rows or columns that is not the one it holds"
            ),
        }
    }
}

impl std::error::Error for MeshError {}

/// The figures of a map.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshStats {
    pub rows: usize,
    pub columns: usize,
    pub points: usize,
    pub min_mm: f64,
    pub max_mm: f64,
    /// The highest minus the lowest.
    pub range_mm: f64,
    pub mean_mm: f64,
    pub std_dev_mm: f64,
    /// The largest difference between two neighbouring points (side by side or one over the other).
    pub max_step_mm: f64,
    /// The row and column (from 0) of the first point of that pair.
    pub step_at: (usize, usize),
}

/// What is asked of a bed. The defaults are of common sense, not the figures of a maker.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshLimits {
    pub max_range_mm: f64,
    pub max_step_mm: f64,
}

impl Default for MeshLimits {
    fn default() -> MeshLimits {
        MeshLimits {
            max_range_mm: 1.0,
            max_step_mm: 0.3,
        }
    }
}

/// What is wrong with a map.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshProblem {
    RangeAbove {
        range_mm: f64,
        limit_mm: f64,
    },
    StepAbove {
        step_mm: f64,
        limit_mm: f64,
        row: usize,
        column: usize,
    },
}

impl fmt::Display for MeshProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeshProblem::RangeAbove { range_mm, limit_mm } => write!(
                f,
                "the bed varies by {range_mm:.3} mm from its lowest point to its highest, more than {limit_mm:.3} mm"
            ),
            MeshProblem::StepAbove {
                step_mm,
                limit_mm,
                row,
                column,
            } => write!(
                f,
                "two neighbouring points at row {row}, column {column} differ by {step_mm:.3} mm, more than {limit_mm:.3} mm"
            ),
        }
    }
}

impl BedMesh {
    /// The figures of the map.
    pub fn stats(&self) -> MeshStats {
        let rows = self.rows.len();
        let columns = self.rows.first().map_or(0, Vec::len);
        let all: Vec<f64> = self.rows.iter().flatten().copied().collect();
        let points = all.len();
        let min_mm = all.iter().copied().fold(f64::INFINITY, f64::min);
        let max_mm = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean_mm = if points == 0 {
            0.0
        } else {
            all.iter().sum::<f64>() / points as f64
        };
        let variance = if points == 0 {
            0.0
        } else {
            all.iter().map(|v| (v - mean_mm).powi(2)).sum::<f64>() / points as f64
        };
        let mut max_step_mm = 0.0f64;
        let mut step_at = (0usize, 0usize);
        for (r, row) in self.rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                let neighbours = [
                    row.get(c + 1).copied(),
                    self.rows.get(r + 1).and_then(|n| n.get(c)).copied(),
                ];
                for n in neighbours.into_iter().flatten() {
                    let step = (v - n).abs();
                    if step > max_step_mm {
                        max_step_mm = step;
                        step_at = (r, c);
                    }
                }
            }
        }
        MeshStats {
            rows,
            columns,
            points,
            min_mm,
            max_mm,
            range_mm: max_mm - min_mm,
            mean_mm,
            std_dev_mm: variance.sqrt(),
            max_step_mm,
            step_at,
        }
    }

    /// What goes past the limits.
    pub fn judge(&self, limits: &MeshLimits) -> Vec<MeshProblem> {
        let s = self.stats();
        let mut out = Vec::new();
        if s.range_mm > limits.max_range_mm {
            out.push(MeshProblem::RangeAbove {
                range_mm: s.range_mm,
                limit_mm: limits.max_range_mm,
            });
        }
        if s.max_step_mm > limits.max_step_mm {
            out.push(MeshProblem::StepAbove {
                step_mm: s.max_step_mm,
                limit_mm: limits.max_step_mm,
                row: s.step_at.0,
                column: s.step_at.1,
            });
        }
        out
    }
}

fn height(token: &str, line: usize) -> Result<f64, MeshError> {
    let t = token.trim();
    if t.len() >= 2 && t.chars().all(|c| c == '-') {
        return Err(MeshError::NotMeasured { line });
    }
    let v: f64 = t.parse().map_err(|_| MeshError::NotANumber { line })?;
    if !v.is_finite() {
        return Err(MeshError::NotANumber { line });
    }
    if v.abs() > IMPLAUSIBLE_MM {
        return Err(MeshError::Implausible { line, value_mm: v });
    }
    Ok(v)
}

/// A line of a text of Klipper, without the mark of a saved value; `None` for a comment.
fn klipper_line(raw: &str) -> Option<&str> {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix("#*#") {
        Some(rest.trim())
    } else if t.starts_with('#') || t.starts_with(';') {
        None
    } else {
        Some(t)
    }
}

struct Section {
    name: String,
    rows: Vec<Vec<f64>>,
    lines: Vec<usize>,
    x_count: Option<usize>,
    y_count: Option<usize>,
    in_points: bool,
}

impl Section {
    fn push_row(&mut self, text: &str, line: usize) -> Result<(), MeshError> {
        let mut row = Vec::new();
        for token in text.split(',').filter(|t| !t.trim().is_empty()) {
            row.push(height(token, line)?);
        }
        if row.is_empty() {
            return Ok(());
        }
        if row.len() > MAX_SIDE || self.rows.len() >= MAX_SIDE {
            return Err(MeshError::TooLarge { line });
        }
        self.rows.push(row);
        self.lines.push(line);
        Ok(())
    }

    fn finish(self, out: &mut Vec<BedMesh>) -> Result<(), MeshError> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let width = self.rows[0].len();
        for (row, line) in self.rows.iter().zip(&self.lines) {
            if row.len() != width {
                return Err(MeshError::Ragged { line: *line });
            }
        }
        if self.x_count.is_some_and(|x| x != width)
            || self.y_count.is_some_and(|y| y != self.rows.len())
        {
            return Err(MeshError::CountDisagrees { name: self.name });
        }
        push_mesh(
            out,
            BedMesh {
                source: MeshSource::Klipper,
                name: self.name,
                rows: self.rows,
            },
        )
    }
}

fn push_mesh(out: &mut Vec<BedMesh>, mesh: BedMesh) -> Result<(), MeshError> {
    if mesh.rows.iter().map(Vec::len).sum::<usize>() < 4 {
        return Err(MeshError::TooSmall { name: mesh.name });
    }
    if out.len() >= MAX_MESHES {
        return Err(MeshError::TooMany);
    }
    out.push(mesh);
    Ok(())
}

fn klipper(text: &str, out: &mut Vec<BedMesh>) -> Result<(), MeshError> {
    let mut current: Option<Section> = None;
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let Some(t) = klipper_line(raw) else { continue };
        if t.starts_with('[') {
            if let Some(done) = current.take() {
                done.finish(out)?;
            }
            current = t
                .strip_prefix("[bed_mesh")
                .and_then(|r| r.strip_suffix(']'))
                .map(|name| Section {
                    name: name.trim().to_string(),
                    rows: Vec::new(),
                    lines: Vec::new(),
                    x_count: None,
                    y_count: None,
                    in_points: false,
                });
            continue;
        }
        let Some(section) = current.as_mut() else {
            continue;
        };
        if let Some((key, value)) = t.split_once('=') {
            section.in_points = false;
            match key.trim() {
                "points" => {
                    section.in_points = true;
                    section.push_row(value, line)?;
                }
                "x_count" => section.x_count = value.trim().parse().ok(),
                "y_count" => section.y_count = value.trim().parse().ok(),
                _ => {}
            }
        } else if section.in_points && !t.is_empty() {
            section.push_row(t, line)?;
        }
    }
    if let Some(done) = current.take() {
        done.finish(out)?;
    }
    Ok(())
}

/// A row of what Marlin prints: the heights of a line, without the index of the row or the labels of the columns. `None` when the line is not a row of heights.
fn marlin_row(text: &str, line: usize) -> Result<Option<Vec<f64>>, MeshError> {
    let t = text.trim();
    if t.starts_with('(') {
        return Ok(None);
    }
    let (body, indexed) = match t.rsplit_once('|') {
        Some((_, b)) => (b, true),
        None => (t, false),
    };
    let mut tokens: Vec<&str> = body
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .collect();
    if !indexed
        && tokens.len() >= 2
        && !tokens[0].contains('.')
        && tokens[1..]
            .iter()
            .all(|s| s.contains('.') || s.chars().all(|c| c == '-'))
    {
        tokens.remove(0);
    }
    fn numeric(s: &str) -> bool {
        s.contains('.') || (s.len() >= 2 && s.chars().all(|c| c == '-'))
    }
    if tokens.len() < 2 || tokens.iter().filter(|s| numeric(s)).count() < 2 {
        return Ok(None);
    }
    let mut row = Vec::new();
    for token in tokens {
        row.push(height(token, line)?);
    }
    Ok(Some(row))
}

fn marlin(text: &str, out: &mut Vec<BedMesh>) -> Result<(), MeshError> {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let l = lines[i];
        if !(l.contains("Bed Topography Report") || l.contains("Bilinear Leveling Grid")) {
            i += 1;
            continue;
        }
        let mut rows: Vec<Vec<f64>> = Vec::new();
        let mut row_lines: Vec<usize> = Vec::new();
        let mut j = i + 1;
        while j < lines.len() {
            let t = lines[j].trim();
            if t.is_empty() {
                if rows.is_empty() {
                    j += 1;
                    continue;
                }
                break;
            }
            match marlin_row(t, j + 1)? {
                Some(row) => {
                    if row.len() > MAX_SIDE || rows.len() >= MAX_SIDE {
                        return Err(MeshError::TooLarge { line: j + 1 });
                    }
                    rows.push(row);
                    row_lines.push(j + 1);
                }
                None => {
                    if !rows.is_empty() {
                        break;
                    }
                }
            }
            j += 1;
        }
        if !rows.is_empty() {
            let width = rows[0].len();
            for (row, line) in rows.iter().zip(&row_lines) {
                if row.len() != width {
                    return Err(MeshError::Ragged { line: *line });
                }
            }
            push_mesh(
                out,
                BedMesh {
                    source: MeshSource::Marlin,
                    name: "marlin".to_string(),
                    rows,
                },
            )?;
        }
        i = j.max(i + 1);
    }
    Ok(())
}

/// Reads every map in a text.
pub fn parse(text: &str) -> Result<Vec<BedMesh>, MeshError> {
    let mut out = Vec::new();
    klipper(text, &mut out)?;
    marlin(text, &mut out)?;
    if out.is_empty() {
        Err(MeshError::NoMesh)
    } else {
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KLIPPER: &str = "#*# <---------------------- SAVE_CONFIG ---------------------->\n\
#*# DO NOT EDIT THIS BLOCK OR BELOW. The contents are auto-generated.\n\
#*#\n\
#*# [bed_mesh default]\n\
#*# version = 1\n\
#*# points =\n\
#*# \t0.012500, 0.005000, -0.010000\n\
#*# \t0.002500, 0.000000, -0.020000\n\
#*# \t-0.005000, -0.015000, -0.030000\n\
#*# x_count = 3\n\
#*# y_count = 3\n\
#*# min_x = 10.0\n\
#*# max_x = 210.0\n";

    const TOPOGRAPHY: &str = "Bed Topography Report:\n\
\n\
      (0,2)    (1,2)    (2,2)\n\
 2 | +0.0120  +0.0050  -0.0100\n\
 1 | +0.0025  +0.0000  -0.0200\n\
 0 | -0.0050  -0.0150  -0.0300\n\
      (0,0)    (1,0)    (2,0)\n\
\n\
ok\n";

    const GRID: &str = "Bilinear Leveling Grid:\n\
      0      1      2\n\
 0 +0.01250 +0.00500 -0.01000\n\
 1 +0.00250 +0.00000 -0.02000\n\
 2 -0.00500 -0.01500 -0.03000\n";

    #[test]
    fn the_map_saved_by_klipper_is_read_with_or_without_the_mark() {
        let m = parse(KLIPPER).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].source, MeshSource::Klipper);
        assert_eq!(m[0].name, "default");
        assert_eq!(m[0].rows.len(), 3);
        assert_eq!(m[0].rows[2], vec![-0.005, -0.015, -0.03]);
        let plain = KLIPPER.replace("#*# ", "").replace("#*#", "");
        assert_eq!(parse(&plain).unwrap(), m);
        // two maps in one text
        let two =
            format!("{KLIPPER}#*#\n#*# [bed_mesh hot]\n#*# points =\n#*# 0.1, 0.2\n#*# 0.3, 0.4\n");
        let both = parse(&two).unwrap();
        assert_eq!(both.len(), 2);
        assert_eq!(both[1].name, "hot");
    }

    #[test]
    fn what_marlin_prints_is_read_in_its_three_forms() {
        let t = parse(TOPOGRAPHY).unwrap();
        assert_eq!(t[0].source, MeshSource::Marlin);
        assert_eq!(t[0].rows.len(), 3);
        assert_eq!(t[0].rows[0], vec![0.012, 0.005, -0.01]);
        let g = parse(GRID).unwrap();
        assert_eq!(g[0].rows.len(), 3);
        assert_eq!(g[0].rows[0], vec![0.0125, 0.005, -0.01]);
        let csv = parse("Bed Topography Report for CSV:\n0.1\t0.2\t0.3\n0.2\t0.3\t0.4\n").unwrap();
        assert_eq!(csv[0].rows, vec![vec![0.1, 0.2, 0.3], vec![0.2, 0.3, 0.4]]);
    }

    #[test]
    fn the_figures_and_the_judgement_of_a_map() {
        let m = parse(KLIPPER).unwrap().remove(0);
        let s = m.stats();
        assert_eq!((s.rows, s.columns, s.points), (3, 3, 9));
        assert!((s.max_mm - 0.0125).abs() < 1e-12 && (s.min_mm + 0.03).abs() < 1e-12);
        assert!((s.range_mm - 0.0425).abs() < 1e-12);
        assert!((s.mean_mm + 0.06 / 9.0).abs() < 1e-9, "{}", s.mean_mm);
        assert!(s.std_dev_mm > 0.0 && s.std_dev_mm < 0.02);
        assert!((s.max_step_mm - 0.02).abs() < 1e-12, "{}", s.max_step_mm);
        assert_eq!(s.step_at, (1, 1));
        assert!(m.judge(&MeshLimits::default()).is_empty());
        let tight = MeshLimits {
            max_range_mm: 0.01,
            max_step_mm: 0.01,
        };
        let problems = m.judge(&tight);
        assert_eq!(problems.len(), 2);
        assert!(problems[0].to_string().contains("varies by"));
        assert!(problems[1].to_string().contains("differ by"));
        // a warped bed
        let bent = BedMesh {
            source: MeshSource::Marlin,
            name: "x".into(),
            rows: vec![vec![0.0, 0.0], vec![0.0, 1.5]],
        };
        assert_eq!(bent.judge(&MeshLimits::default()).len(), 2);
        assert_eq!(bent.stats().step_at, (0, 1));
    }

    #[test]
    fn a_text_that_is_not_a_map_is_refused_with_the_line() {
        assert_eq!(parse(""), Err(MeshError::NoMesh));
        assert_eq!(parse("G28\nG29\n"), Err(MeshError::NoMesh));
        let nan = KLIPPER.replace("0.005000, -0.010000", "nan, -0.010000");
        assert!(matches!(parse(&nan), Err(MeshError::NotANumber { .. })));
        let word = KLIPPER.replace("0.002500", "high");
        assert!(matches!(
            parse(&word),
            Err(MeshError::NotANumber { line: 8 })
        ));
        let ragged = KLIPPER.replace("-0.015000, ", "");
        assert!(matches!(parse(&ragged), Err(MeshError::Ragged { line: 9 })));
        let count = KLIPPER.replace("y_count = 3", "y_count = 4");
        assert!(matches!(
            parse(&count),
            Err(MeshError::CountDisagrees { .. })
        ));
        let far = KLIPPER.replace("0.012500", "12.5");
        assert!(matches!(parse(&far), Err(MeshError::Implausible { .. })));
        let unmeasured = TOPOGRAPHY.replace("+0.0050 ", " ----- ");
        assert!(matches!(
            parse(&unmeasured),
            Err(MeshError::NotMeasured { .. })
        ));
        assert!(matches!(
            parse("[bed_mesh a]\npoints =\n1, 2\n"),
            Err(MeshError::TooSmall { .. })
        ));
        // larger than the most
        let wide = format!(
            "[bed_mesh a]\npoints =\n{}\n",
            vec!["0.1"; MAX_SIDE + 1].join(", ")
        );
        assert!(matches!(parse(&wide), Err(MeshError::TooLarge { .. })));
        let tall = format!(
            "[bed_mesh a]\npoints =\n{}",
            "0.1, 0.2\n".repeat(MAX_SIDE + 1)
        );
        assert!(matches!(parse(&tall), Err(MeshError::TooLarge { .. })));
        let many = "[bed_mesh a]\npoints =\n0.1, 0.2\n0.3, 0.4\n".repeat(MAX_MESHES + 1);
        assert_eq!(parse(&many), Err(MeshError::TooMany));
    }

    #[test]
    fn every_cut_and_every_damaged_copy_is_a_map_or_a_refusal_and_never_a_panic() {
        for text in [KLIPPER, TOPOGRAPHY, GRID] {
            let mut at = 0;
            while at < text.len() {
                if text.is_char_boundary(at) {
                    let _ = parse(&text[..at]);
                }
                at += 1;
            }
            let _ = parse(&text.replace('.', ","));
            let _ = parse(&text.replace('\n', "\r\n"));
        }
        let junk: String = (0..2000u32)
            .map(|i| char::from(b' ' + ((i * 7 + 3) % 90) as u8))
            .collect();
        let _ = parse(&junk);
    }
}
