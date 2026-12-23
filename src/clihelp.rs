// =============================================================================
// EH3D-PHOENIX-3DP - src/clihelp.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The help of one command, taken from the help of the whole program: its lines of synopsis and the paragraphs that begin with its name. There is one text to keep, so the
//! help of a command cannot say something else than the help of the program.

/// The start of a line of synopsis.
const SYNOPSIS: &str = "  phoenix-3dp ";

/// The names of the commands, in the order of the synopsis.
pub fn commands(usage: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for line in usage.lines() {
        if let Some(rest) = line.strip_prefix(SYNOPSIS) {
            let name = rest.split_whitespace().next().unwrap_or("");
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// The paragraph of the text after the synopsis that a line belongs to begins with `` `name ``.
fn starts_a_paragraph(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('`')?;
    let end = rest.find([' ', '`'])?;
    Some(&rest[..end])
}

/// The help of one command; `None` for a name that is not a command.
pub fn command_help(usage: &str, command: &str) -> Option<String> {
    if !commands(usage).contains(&command) {
        return None;
    }
    let mut out = String::new();
    for line in usage.lines() {
        if line
            .strip_prefix(SYNOPSIS)
            .is_some_and(|r| r.split_whitespace().next() == Some(command))
        {
            out.push_str(line);
            out.push('\n');
        }
    }
    // a paragraph goes on until a line that begins another one
    let mut mine = false;
    let mut head = true;
    for line in usage.lines() {
        if let Some(name) = starts_a_paragraph(line) {
            mine = name == command;
            if mine && head {
                out.push('\n');
                head = false;
            }
        }
        if mine {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("\nEvery command also takes --config FILE (the settings) and --lang CODE.\n");
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::USAGE;

    #[test]
    fn every_command_of_the_synopsis_has_its_own_help() {
        let names = commands(USAGE);
        assert!(names.len() > 20, "{names:?}");
        for name in names {
            let help = command_help(USAGE, name).unwrap();
            assert!(help.contains(&format!("phoenix-3dp {name}")), "{help}");
            assert!(help.len() < USAGE.len() / 2, "{name}");
        }
    }

    #[test]
    fn the_help_of_a_command_holds_its_paragraph_and_not_the_others() {
        let help = command_help(USAGE, "calibrate").unwrap();
        assert!(help.contains("small test piece"), "{help}");
        assert!(!help.contains("bambu-direct"), "{help}");
        assert_eq!(command_help(USAGE, "nothing"), None);
    }
}
