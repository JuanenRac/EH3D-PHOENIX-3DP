// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! PHOENIX-3DP formats: the files a model comes in (STL, OBJ, basic 3MF) and the files the program writes (binary STL, OBJ, its own 3MF, G-code). Two kinds of files are read only as far as their headers: binary G-code (whose blocks of G-code can be unpacked to text by `bgcode_gcode`) and the files of layers of resin printers (the open packages by `resin`, and `.goo`, `.cbddlp` and `.ctb` of version 2 and, not tested, `.ctb` of version 3 by `resin_file`, which counts the runs of every layer and never draws one).
//! Every reader checks the size before it allocates and refuses with a reason what it does not understand; none of them panics on a damaged file.
#![forbid(unsafe_code)]

pub mod bgcode;
pub mod bgcode_gcode;
pub mod crc32;
pub mod detect;
#[cfg(test)]
mod equivalence;
pub mod error;
pub mod gcode3mf;
pub mod gcode_file;
pub mod gcode_meta;
pub mod inflate;
pub mod md5;
pub mod obj;
mod parts;
pub mod picture;
pub mod png_write;
pub mod project3mf;
#[cfg(test)]
mod reference;
pub mod resin;
pub mod resin_control;
pub mod resin_file;
pub mod settings_import;
pub mod stl;
pub mod summary;
pub mod threemf;
pub mod xml;
pub mod zip;

pub use detect::{read_mesh, read_mesh_noted, write_mesh, Format};
pub use error::FormatError;
pub use stl::ReadNote;
