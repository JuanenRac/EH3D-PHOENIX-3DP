// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-gcode/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! PHOENIX-3DP G-code: the writers of each dialect and the checker of a program against the limits of a model.
//! A temperature or a move that is not allowed is an error and nothing is written for it: a value is never cut down to a limit.
#![forbid(unsafe_code)]

pub mod accel;
pub mod calibration;
pub mod check;
pub mod extrusion;
pub mod mesh;
pub mod motion;
pub mod speed;
pub mod template;
pub mod writer;

pub use accel::{check_accelerations, AccelError, AccelViolation};
pub use check::{check_program, risky_commands, Risk, RiskKind, Violation};
pub use extrusion::{
    check_extrusion, check_extrusion_for, pauses, ExtrusionError, ExtrusionLimits,
    ExtrusionViolation, Pause,
};
pub use mesh::{BedMesh, MeshError, MeshLimits, MeshProblem, MeshSource, MeshStats};
pub use motion::{read_motion, read_motion_for, Motion, MotionLayer, Outside};
pub use speed::{check_speeds, SpeedError, SpeedViolation};
pub use template::{check_block, BlockJob, Place};
pub use writer::{required_macros, requires_package, GcodeError, JobParams, Writer};
