// =============================================================================
// EH3D-PHOENIX-3DP - src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! PHOENIX-3DP: a program to prepare and send 3D prints. This library holds everything the command line and the window use; the window only draws what is decided here.
//! Everything has been tried against simulators only: no printer has been connected.
#![forbid(unsafe_code)]

pub mod app_state;
pub mod bambu_direct;
pub mod bambu_directcli;
pub mod bambu_files;
pub mod bambu_view;
pub mod bambu_words;
pub mod browse;
pub mod calibration_guide;
pub mod cli;
pub mod clihelp;
pub mod config;
pub mod demo;
pub mod device;
pub mod device_live;
pub mod eh3dcli;
pub mod eh3dfile;
pub mod fleet_view;
pub mod glyphs;
pub mod grab;
pub mod held;
pub mod history;
pub mod hms_plain;
pub mod i18n;
pub mod import;
pub mod keys;
pub mod limits_ui;
pub mod lists;
pub mod look;
pub mod machine_view;
pub mod mine_cli;
pub mod mine_words;
pub mod multi_job;
pub mod my_printers;
pub mod objects;
pub mod outside;
pub mod package;
pub mod panels;
pub mod preflight;
pub mod preview;
pub mod project;
pub mod project_use;
pub mod report;
pub mod ribbon;
pub mod sequence_check;
pub mod server_ui;
pub mod shade;
pub mod shot;
pub mod slice_job;
pub mod stop;
pub mod studio;
pub mod userkeys;
pub mod view;
pub mod wss_cli;
pub mod wss_link;
pub mod wss_view;
pub mod wss_words;

// what the window shows and asks about an `.eh3d` project, and its words, are shared by the programs (crate `eh3d-project` of EH3D-COMMON)
pub use eh3d_project::suitetext;
pub use eh3d_project::suiteview as suitecore;

#[cfg(feature = "gui")]
pub mod gui;

/// The version of the program.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
