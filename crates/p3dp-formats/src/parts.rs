// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/parts.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the projects of other programs say about the parts of an object: which are shapes to print and which only change the settings or the supports of a region, and which
//! filament slot an object or a part is set to. Both layouts were learned from how the files of the packages look, never from the code of those programs:
//! `Metadata/model_settings.config` (`object` and `part` with a `subtype`, the part id being the id of the component) and `Metadata/Slic3r_PE_model.config` (`object` and
//! `volume` with the first and the last triangle of the mesh and a `volume_type`).

use crate::error::FormatError;
use crate::project3mf::text_of;
use crate::xml::{self, Tag};
use crate::zip::Archive;
use std::collections::HashMap;

/// The most parts and volumes that are kept.
const MAX_ENTRIES: usize = 100_000;

/// What a part is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Role {
    /// A shape to print.
    #[default]
    Model,
    /// A region that changes settings or supports: it is not printed.
    Region,
    /// A shape cut out of the object: it is not handled, so the file is refused.
    Negative,
}

/// What is said of a part, or of a run of triangles of an object.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Part {
    pub role: Role,
    /// The filament slot, from 1; `None` is the one of the object.
    pub slot: Option<u8>,
    /// The first and the last triangle of the mesh, for a volume.
    pub range: (usize, usize),
}

/// The parts of a package.
#[derive(Debug, Default)]
pub(crate) struct Parts {
    object_slot: HashMap<String, u8>,
    /// By the id of the object and the id of the component.
    parts: HashMap<(String, String), Part>,
    /// By the id of the object, the volumes of its one mesh.
    volumes: HashMap<String, Vec<Part>>,
}

fn role(name: &str) -> Role {
    match name {
        "negative_part" | "NegativeVolume" => Role::Negative,
        "modifier_part" | "support_blocker" | "support_enforcer" | "ParameterModifier"
        | "SupportBlocker" | "SupportEnforcer" => Role::Region,
        _ => Role::Model,
    }
}

/// A slot from 1 to 16; 0 and anything else is "as the object".
fn slot(text: &str) -> Option<u8> {
    text.trim()
        .parse::<u8>()
        .ok()
        .filter(|n| (1..=16).contains(n))
}

fn number(t: &Tag, key: &str) -> Option<usize> {
    t.attr(key).and_then(|v| v.trim().parse().ok())
}

impl Parts {
    pub(crate) fn read(archive: &Archive) -> Result<Parts, FormatError> {
        let mut out = Parts::default();
        for name in [
            "Metadata/model_settings.config",
            "Metadata/Slic3r_PE_model.config",
        ] {
            if let Some(text) = text_of(archive, name)? {
                out.walk(&text)?;
                break;
            }
        }
        Ok(out)
    }

    fn walk(&mut self, text: &str) -> Result<(), FormatError> {
        let mut object: Option<String> = None;
        let mut part: Option<(String, Part)> = None;
        let mut volume: Option<Part> = None;
        let mut entries = 0usize;
        for t in xml::tags(text)? {
            match (t.name.as_str(), t.closing) {
                ("object", false) => object = t.attr("id").map(str::to_string),
                ("object", true) => object = None,
                ("part", false) => {
                    let id = t.attr("id").unwrap_or_default().to_string();
                    let made = Part {
                        role: role(t.attr("subtype").unwrap_or_default()),
                        ..Part::default()
                    };
                    if t.self_closing {
                        self.part(&object, id, made);
                        entries += 1;
                    } else {
                        part = Some((id, made));
                    }
                }
                ("part", true) => {
                    if let Some((id, made)) = part.take() {
                        self.part(&object, id, made);
                        entries += 1;
                    }
                }
                ("volume", false) => {
                    volume = Some(Part {
                        range: (
                            number(&t, "firstid").unwrap_or(1),
                            number(&t, "lastid").unwrap_or(0),
                        ),
                        ..Part::default()
                    });
                }
                ("volume", true) => {
                    if let (Some(v), Some(o)) = (volume.take(), &object) {
                        self.volumes.entry(o.clone()).or_default().push(v);
                        entries += 1;
                    }
                }
                ("metadata", false) => {
                    let (Some(key), Some(value)) = (t.attr("key"), t.attr("value")) else {
                        continue;
                    };
                    let inner = volume.as_mut().or(part.as_mut().map(|(_, p)| p));
                    match (key, inner) {
                        ("volume_type", Some(p)) => p.role = role(value),
                        ("extruder", Some(p)) => p.slot = slot(value),
                        ("extruder", None) => {
                            if let (Some(o), Some(n)) = (&object, slot(value)) {
                                self.object_slot.insert(o.clone(), n);
                                entries += 1;
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            if entries > MAX_ENTRIES {
                return Err(FormatError::malformed(
                    "3mf",
                    format!("more than {MAX_ENTRIES} parts"),
                ));
            }
        }
        Ok(())
    }

    fn part(&mut self, object: &Option<String>, id: String, part: Part) {
        if let Some(o) = object {
            self.parts.insert((o.clone(), id), part);
        }
    }

    /// What is said of the component `child` of the object `root`.
    pub(crate) fn component(&self, root: &str, child: Option<&str>) -> Part {
        child
            .and_then(|c| self.parts.get(&(root.to_string(), c.to_string())))
            .copied()
            .unwrap_or_default()
    }

    /// The volumes of an object, in the order of their first triangle.
    pub(crate) fn volumes(&self, object: &str) -> Vec<Part> {
        let mut v = self.volumes.get(object).cloned().unwrap_or_default();
        v.sort_by_key(|p| p.range.0);
        v
    }

    pub(crate) fn object_slot(&self, object: &str) -> Option<u8> {
        self.object_slot.get(object).copied()
    }
}
