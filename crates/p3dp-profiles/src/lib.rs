// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-profiles/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! PHOENIX-3DP profiles: what is known about each printer model, written from public data (never copied from the profile files of another program), with the
//! flag that says whether anyone has tried it on a machine.
#![forbid(unsafe_code)]

pub mod catalog;
pub mod export;
pub mod filament;
pub mod machines;
pub mod multi;
pub mod profile;
pub mod resin;
pub mod toolset;

pub use catalog::Catalog;
pub use filament::{FilamentCatalog, FilamentProfile, Material, Nozzle};
pub use machines::{
    motion_limits, suite_machines, suite_overlay, Difference, MotionLimits, Overlay,
};
pub use multi::{caps_of, MultiCaps, MultiKind};
pub use profile::{
    Bound, Change, Connectivity, Edited, LimitSource, Notice, PrinterProfile, ProfileError,
    Technology, Tightened,
};
pub use resin::{ResinCatalog, ResinKind, ResinProfile, ResinUse, Wash};
