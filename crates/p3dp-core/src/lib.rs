// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-core/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! PHOENIX-3DP core: units in nanometres, the mesh and its checks, the limits that can be configured, a small JSON reader, a secret that never prints itself and the machine
//! types (dialect and temperature limits) that every other crate shares. Plain safe Rust with no dependency.
#![forbid(unsafe_code)]

pub mod error;
pub mod json;
pub mod kv;
pub mod limits;
pub mod machine;
pub mod mesh;
pub mod plates;
pub mod rng;
pub mod secret;
pub mod suggest;
pub mod units;

pub use error::CoreError;
pub use limits::{Clock, Limits};
pub use machine::{Dialect, TempLimits};
pub use mesh::{Mesh, Point3};
pub use secret::Secret;
pub use units::Nm;
