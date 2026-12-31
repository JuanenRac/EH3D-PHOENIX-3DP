// =============================================================================
// EH3D-PHOENIX-3DP - src/browse.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Choosing a file from inside the window, without a window: the folder that is shown, its list of folders and files of the kind that is wanted, and the path that is chosen.
//! It only reads folders. The path goes to the field it was asked for; what is then opened or written is what the button of that field does.

use std::path::{Path, PathBuf};

/// The most entries of a folder that are listed.
pub const MAX_ENTRIES: usize = 2000;

/// What the path is wanted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Model,
    OpenProject,
    SaveProject,
    SuiteOpen,
    SuiteSave,
    SuiteImport,
    Export,
    StartGcode,
    EndGcode,
    Paint,
}

impl Want {
    /// The endings of the files that are listed, in small letters.
    pub fn endings(self) -> &'static [&'static str] {
        match self {
            Want::Model => &["stl", "obj", "3mf"],
            Want::OpenProject | Want::SaveProject => &["3mf"],
            Want::SuiteOpen | Want::SuiteSave => &["eh3d"],
            Want::SuiteImport => &["stl", "obj", "3mf", "gcode", "bgcode"],
            Want::Export => &["gcode", "gco", "g", "bgcode", "3mf"],
            Want::StartGcode | Want::EndGcode => &["gcode", "gco", "g", "nc", "txt"],
            Want::Paint => &["txt", "paint", "csv", "cfg"],
        }
    }

    /// Whether a file that does not exist yet may be named.
    pub fn saves(self) -> bool {
        matches!(self, Want::SaveProject | Want::SuiteSave | Want::Export)
    }
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
}

/// The folder that is shown.
#[derive(Debug, Clone)]
pub struct Browser {
    pub want: Want,
    dir: PathBuf,
    /// The text of the folder field.
    pub folder_text: String,
    /// The file name that is chosen or typed.
    pub name: String,
    /// List every file, whatever its ending.
    pub all: bool,
    entries: Vec<Entry>,
    /// The folder could not be read.
    pub unreadable: bool,
    /// The list was cut at `MAX_ENTRIES`.
    pub cut: bool,
}

/// Whether a file of this name is listed.
fn wanted(name: &str, endings: &[&str]) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| endings.iter().any(|w| e.eq_ignore_ascii_case(w)))
}

impl Browser {
    /// Starts at the folder of the path that the field has, or else at `fallback`.
    pub fn open(want: Want, field: &str, fallback: &Path) -> Browser {
        let path = Path::new(field.trim());
        let (dir, name) = if path.is_dir() {
            (path.to_path_buf(), String::new())
        } else {
            match path.parent().filter(|p| p.is_dir()) {
                Some(p) => (
                    p.to_path_buf(),
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                ),
                None => (fallback.to_path_buf(), field.trim().to_string()),
            }
        };
        let mut b = Browser {
            want,
            dir: PathBuf::new(),
            folder_text: String::new(),
            name,
            all: false,
            entries: Vec::new(),
            unreadable: false,
            cut: false,
        };
        b.go(&dir);
        b
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Shows a folder.
    pub fn go(&mut self, dir: &Path) {
        self.dir = dir.to_path_buf();
        self.folder_text = self.dir.display().to_string();
        self.refresh();
    }

    /// Shows the folder typed in the folder field.
    pub fn go_typed(&mut self) {
        let typed = PathBuf::from(self.folder_text.trim());
        self.go(&typed);
    }

    /// The folder that holds this one; nothing at the root.
    pub fn up(&mut self) {
        if let Some(parent) = self.dir.parent().filter(|p| !p.as_os_str().is_empty()) {
            let parent = parent.to_path_buf();
            self.go(&parent);
        }
    }

    /// Reads the folder again: folders first, then the files of the kind wanted, each by name; hidden names (with a dot first) are left out.
    pub fn refresh(&mut self) {
        self.entries.clear();
        self.cut = false;
        let read = std::fs::read_dir(&self.dir);
        self.unreadable = read.is_err();
        let Ok(read) = read else {
            return;
        };
        let endings = self.want.endings();
        let mut found: Vec<Entry> = read
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let folder = e.path().is_dir();
                (!name.starts_with('.') && (folder || self.all || wanted(&name, endings)))
                    .then_some(Entry { name, folder })
            })
            .collect();
        found.sort_by(|a, b| {
            b.folder
                .cmp(&a.folder)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        self.cut = found.len() > MAX_ENTRIES;
        found.truncate(MAX_ENTRIES);
        self.entries = found;
    }

    /// A line of the list was pressed: a folder is entered, a file is chosen.
    pub fn press(&mut self, entry: &Entry) {
        if entry.folder {
            let next = self.dir.join(&entry.name);
            self.go(&next);
        } else {
            self.name = entry.name.clone();
        }
    }

    /// The path that is chosen: of a file that is there, or, to save, of any name. `None` until there is one.
    pub fn chosen(&self) -> Option<String> {
        let name = self.name.trim();
        if name.is_empty() || self.unreadable {
            return None;
        }
        let path = self.dir.join(name);
        if path.is_dir() || !(self.want.saves() || path.is_file()) {
            return None;
        }
        Some(path.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("p3dp_browse_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        for name in ["b.STL", "a.stl", "note.txt", ".hidden.stl"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        dir
    }

    #[test]
    fn folders_come_first_then_the_files_of_the_kind_and_a_choice_is_a_full_path() {
        let dir = folder();
        let mut b = Browser::open(Want::Model, "", &dir);
        let names: Vec<&str> = b.entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Sub", "a.stl", "b.STL"]);
        assert_eq!(b.chosen(), None);
        let file = b.entries()[1].clone();
        b.press(&file);
        assert_eq!(b.chosen(), Some(dir.join("a.stl").display().to_string()));
        // to open, the file has to be there
        b.name = "missing.stl".into();
        assert_eq!(b.chosen(), None);
        b.all = true;
        b.refresh();
        assert!(b.entries().iter().any(|e| e.name == "note.txt"));
        let sub = b.entries()[0].clone();
        b.press(&sub);
        assert!(b.entries().is_empty() && !b.unreadable);
        b.up();
        assert!(!b.entries().is_empty());
        b.folder_text = dir.join("nowhere").display().to_string();
        b.go_typed();
        assert!(b.unreadable && b.chosen().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_takes_a_new_name_and_starts_where_the_field_points() {
        let dir = std::env::temp_dir().join(format!("p3dp_browse_save_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let field = dir.join("new.3mf").display().to_string();
        let b = Browser::open(Want::SaveProject, &field, Path::new("."));
        assert_eq!(b.name, "new.3mf");
        assert_eq!(b.chosen(), Some(field));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
