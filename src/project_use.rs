// =============================================================================
// EH3D-PHOENIX-3DP - src/project_use.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What a slice takes from a project of the suite besides its parts and settings: the process profile and the start and end G-code. Both are used, and what they change is
//! shown first: each setting with the value before and after, each block line by line against your own. The commands of a block that act on the machine itself are named.

use p3dp_gcode::{risky_commands, Risk};
use p3dp_slicer::SliceConfig;

/// The settings that a project never changes: how large a job this computer is allowed to make.
const OWN_KEYS: [&str; 4] = [
    "max_layers",
    "max_points_per_layer",
    "max_gcode_lines",
    "max_support_samples",
];

/// The most pairs of lines that are compared one with another; two longer blocks are shown one after the other.
const MAX_PAIRS: usize = 4_000_000;

/// A setting that the process profile changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub key: String,
    pub yours: String,
    pub project: String,
}

/// The settings with the process profile of a project laid over them, and what that changes. Only the keys that the profile names are taken.
pub fn apply_process(
    base: &SliceConfig,
    text: &str,
) -> Result<(SliceConfig, Vec<Changed>), String> {
    let wrong = |e: String| format!("process profile: {e}");
    let mut next = base.clone();
    let mut keys: Vec<String> = Vec::new();
    for entry in p3dp_core::kv::parse(text).map_err(|e| wrong(e.to_string()))? {
        if OWN_KEYS.contains(&entry.key.as_str()) {
            continue;
        }
        next.set(&entry.key, &entry.value)
            .map_err(|e| wrong(format!("line {}: {e}", entry.line)))?;
        if !keys.contains(&entry.key) {
            keys.push(entry.key.clone());
        }
    }
    let show = |c: &SliceConfig, k: &str| c.value_of(k).unwrap_or_else(|| "-".to_string());
    let changes = keys
        .into_iter()
        .filter_map(|key| {
            let (yours, project) = (show(base, &key), show(&next, &key));
            (yours != project).then_some(Changed {
                key,
                yours,
                project,
            })
        })
        .collect();
    Ok((next, changes))
}

/// A line of a block, by where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Both(String),
    Yours(String),
    Project(String),
}

/// Your block against the block of the project, line by line, in order. An empty text is no block.
pub fn diff_lines(yours: &str, project: &str) -> Vec<Line> {
    let a: Vec<&str> = yours.lines().map(str::trim_end).collect();
    let b: Vec<&str> = project.lines().map(str::trim_end).collect();
    let (n, m) = (a.len(), b.len());
    if n.saturating_mul(m) > MAX_PAIRS {
        return a
            .iter()
            .map(|l| Line::Yours((*l).to_string()))
            .chain(b.iter().map(|l| Line::Project((*l).to_string())))
            .collect();
    }
    // the longest run of lines in common, from the end
    let width = m + 1;
    let mut common = vec![0u32; (n + 1) * width];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            common[i * width + j] = if a[i] == b[j] {
                common[(i + 1) * width + j + 1] + 1
            } else {
                common[(i + 1) * width + j].max(common[i * width + j + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            out.push(Line::Both(a[i].to_string()));
            i += 1;
            j += 1;
        } else if i < n && (j == m || common[(i + 1) * width + j] >= common[i * width + j + 1]) {
            out.push(Line::Yours(a[i].to_string()));
            i += 1;
        } else {
            out.push(Line::Project(b[j].to_string()));
            j += 1;
        }
    }
    out
}

/// A block of the project that is not the same as yours.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub lines: Vec<Line>,
    /// The commands of the block of the project that act on the machine itself.
    pub risks: Vec<Risk>,
}

impl Block {
    /// `None` when the project carries no block, or one with the same lines as yours.
    pub fn of(yours: Option<&str>, project: Option<&str>) -> Option<Block> {
        let project = project?;
        let lines = diff_lines(yours.unwrap_or(""), project);
        if lines.iter().all(|l| matches!(l, Line::Both(_))) {
            return None;
        }
        Some(Block {
            lines,
            risks: risky_commands(project),
        })
    }

    /// The block as text: `+` a line the project adds, `-` a line of yours that goes, two spaces a line in both.
    pub fn text(&self) -> String {
        self.lines
            .iter()
            .map(|l| match l {
                Line::Both(t) => format!("  {t}"),
                Line::Yours(t) => format!("- {t}"),
                Line::Project(t) => format!("+ {t}"),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_profile_changes_only_what_it_names_and_never_how_large_a_job_may_be() {
        let base = SliceConfig::default();
        let (next, changes) = apply_process(
            &base,
            "layer_height_mm = 0.28\nperimeters = 4\nmax_layers = 7\n",
        )
        .unwrap();
        assert_eq!(next.layer_height_mm, 0.28);
        assert_eq!(next.perimeters, 4);
        assert_eq!(next.max_layers, base.max_layers);
        assert_eq!(
            changes.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
            ["layer_height_mm", "perimeters"]
        );
        assert_eq!(changes[0].project, "0.28");
        // what is the same is not told
        let (_, none) = apply_process(&next, "perimeters = 4\n").unwrap();
        assert!(none.is_empty());
        assert!(apply_process(&base, "layer_height_mm = nonsense").is_err());
        assert!(apply_process(&base, "no_such_key = 1").is_err());
    }

    #[test]
    fn two_blocks_are_compared_line_by_line() {
        let line = |t: &str| t.to_string();
        assert_eq!(
            diff_lines("G28\nG1 E5\nM117 a\n", "G28\nG92 E0\nG1 E5\n"),
            [
                Line::Both(line("G28")),
                Line::Project(line("G92 E0")),
                Line::Both(line("G1 E5")),
                Line::Yours(line("M117 a")),
            ]
        );
        assert_eq!(diff_lines("", "G28"), [Line::Project(line("G28"))]);
        assert!(Block::of(Some("G28\n"), Some("G28")).is_none());
        assert!(Block::of(Some("G28\n"), None).is_none());
        let block = Block::of(None, Some("M500\nG28")).unwrap();
        assert_eq!(block.text(), "+ M500\n+ G28");
        assert_eq!(block.risks.len(), 1);
        assert_eq!(block.risks[0].line, 1);
    }
}
