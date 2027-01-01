// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/threemf.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! 3MF, the basic part: reads the mesh objects of the core specification (units, build items with their transform) and writes the own package of the program.
//! It also reads the objects made of other objects (components) and the objects that the production extension keeps in other files of the package. Limits against a package made
//! to hurt: the vertices and triangles of all the files together, the depth of the components, the number of instances and of model files are bounded, and an object that
//! contains itself is refused.

use crate::error::FormatError;
use crate::parts::{Parts, Role};
use crate::xml::{self, TagRef};
use crate::zip::{Archive, Entry, Writer};
use p3dp_core::{Limits, Mesh, Nm, Point3};
use std::collections::{HashMap, HashSet};

const MODEL: &str = "3D/3dmodel.model";
/// How deep objects made of other objects may go.
pub const MAX_COMPONENT_DEPTH: usize = 16;
/// The most objects that the items and components of a package may place.
pub const MAX_INSTANCES: usize = 100_000;
/// The most model files of one package that are read.
pub const MAX_MODEL_FILES: usize = 512;

fn bad(reason: impl Into<String>) -> FormatError {
    FormatError::malformed("3mf", reason)
}

/// The scale of a unit of 3MF to millimetres.
fn unit_scale(unit: &str) -> Result<f64, FormatError> {
    Ok(match unit {
        "micron" => 0.001,
        "millimeter" => 1.0,
        "centimeter" => 10.0,
        "inch" => 25.4,
        "foot" => 304.8,
        "meter" => 1000.0,
        other => return Err(bad(format!("the unit {other:?} is not known"))),
    })
}

#[derive(Default)]
struct Object {
    id: String,
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    has_mesh: bool,
    /// Declared as a support or another object that is not a part to print.
    not_model: bool,
    components: Vec<Placement>,
    /// The painted triangles: the index of the triangle and the slot (see [`paint_slot`]).
    paint: Vec<(u32, u8)>,
}

/// A triangle painted only in part, which is not read as one colour.
const PARTLY: u8 = 255;

/// The slot of a triangle painted as a whole, as the paint attributes of the files of other programs write it (`4` is the first filament, `8` the second, `0C` to `DC`
/// the third to the sixteenth). Anything longer is a triangle painted in part.
fn paint_slot(code: &str) -> u8 {
    match code.as_bytes() {
        [b'4'] => 1,
        [b'8'] => 2,
        [h, b'C'] => match (*h as char).to_digit(16) {
            Some(d) if d <= 13 => 3 + d as u8,
            _ => PARTLY,
        },
        _ => PARTLY,
    }
}

/// An object placed by an item of the build or by a component of another object.
struct Placement {
    id: String,
    /// The model file that holds the object, when it is not the file that places it.
    path: Option<String>,
    transform: Option<[f64; 12]>,
}

fn placement(tag: &TagRef, what: &str) -> Result<Placement, FormatError> {
    // the `path` of the production extension, whatever its prefix
    let path = tag
        .keys()
        .find(|k| k.ends_with(":path"))
        .and_then(|k| tag.attr(k))
        .map(|v| v.trim_start_matches('/').to_string());
    let id = tag
        .attr("objectid")
        .ok_or_else(|| bad(format!("{what} with no objectid")))?
        .into_owned();
    let transform = match tag.attr("transform") {
        Some(t) => Some(parse_transform(&t)?),
        None => None,
    };
    Ok(Placement {
        id,
        path,
        transform,
    })
}

fn parse_f64(tag: &TagRef, key: &str) -> Result<f64, FormatError> {
    let t = tag
        .attr(key)
        .ok_or_else(|| bad(format!("<{}> has no {key}", tag.name)))?;
    let v: f64 = t
        .trim()
        .parse()
        .map_err(|_| bad(format!("{key}={t:?} is not a number")))?;
    if !v.is_finite() {
        return Err(bad(format!("{key} is not a finite number")));
    }
    Ok(v)
}

fn parse_index(tag: &TagRef, key: &str) -> Result<u32, FormatError> {
    let t = tag
        .attr(key)
        .ok_or_else(|| bad(format!("<{}> has no {key}", tag.name)))?;
    t.trim()
        .parse()
        .map_err(|_| bad(format!("{key}={t:?} is not an index")))
}

/// The 12 numbers of a transform of 3MF: three rows of the matrix and then the translation.
fn parse_transform(text: &str) -> Result<[f64; 12], FormatError> {
    let nums: Vec<f64> = text
        .split_ascii_whitespace()
        .map(|t| t.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<Vec<f64>>>()
        .ok_or_else(|| bad("a transform with a value that is not a finite number"))?;
    <[f64; 12]>::try_from(nums).map_err(|_| bad("a transform needs twelve numbers"))
}

/// What the tags of a model say, gathered as they pass.
struct Model {
    scale: f64,
    objects: Vec<Object>,
    items: Vec<Placement>,
    /// The items marked as not to be printed.
    hidden_items: usize,
    components: usize,
    /// The vertices and triangles of the files read before this one count too.
    total_vertices: usize,
    total_triangles: usize,
    own_vertices: usize,
    own_triangles: usize,
}

impl Model {
    fn new(vertices: usize, triangles: usize) -> Model {
        Model {
            scale: 1.0,
            objects: Vec::new(),
            items: Vec::new(),
            hidden_items: 0,
            components: 0,
            total_vertices: vertices,
            total_triangles: triangles,
            own_vertices: 0,
            own_triangles: 0,
        }
    }

    fn tag(&mut self, tag: &TagRef, limits: &Limits) -> Result<(), FormatError> {
        if tag.closing {
            return Ok(());
        }
        match tag.name {
            "model" => {
                // an extension a file says it cannot be read without: what it adds to the shape would be lost without a word
                if let Some(needed) = tag.attr("requiredextensions") {
                    for prefix in needed.split_whitespace() {
                        let space = tag.attr(&format!("xmlns:{prefix}"));
                        if !space
                            .as_deref()
                            .is_some_and(|s| KNOWN_EXTENSIONS.contains(&s))
                        {
                            return Err(bad(format!(
                                "the file needs the extension {prefix} ({}), which is not read here",
                                space.as_deref().unwrap_or("not named")
                            )));
                        }
                    }
                }
                if let Some(u) = tag.attr("unit") {
                    self.scale = unit_scale(&u)?;
                }
            }
            "object" => {
                self.objects.push(Object {
                    id: tag.attr("id").unwrap_or_default().into_owned(),
                    not_model: tag
                        .attr("type")
                        .is_some_and(|t| matches!(&*t, "support" | "other")),
                    ..Object::default()
                });
            }
            "mesh" => {
                if let Some(o) = self.objects.last_mut() {
                    o.has_mesh = true;
                }
            }
            "component" => {
                self.components += 1;
                if self.components > MAX_INSTANCES {
                    return Err(bad(format!("more than {MAX_INSTANCES} components")));
                }
                let place = placement(tag, "a component")?;
                self.objects
                    .last_mut()
                    .ok_or_else(|| bad("a component outside an object"))?
                    .components
                    .push(place);
            }
            "vertex" => {
                self.total_vertices += 1;
                self.own_vertices += 1;
                if self.total_vertices > limits.max_vertices {
                    return Err(bad(format!("more than {} vertices", limits.max_vertices)));
                }
                let o = self
                    .objects
                    .last_mut()
                    .ok_or_else(|| bad("a vertex outside an object"))?;
                o.vertices.push([
                    parse_f64(tag, "x")?,
                    parse_f64(tag, "y")?,
                    parse_f64(tag, "z")?,
                ]);
            }
            "triangle" => {
                self.total_triangles += 1;
                self.own_triangles += 1;
                if self.total_triangles > limits.max_triangles {
                    return Err(bad(format!("more than {} triangles", limits.max_triangles)));
                }
                let o = self
                    .objects
                    .last_mut()
                    .ok_or_else(|| bad("a triangle outside an object"))?;
                let corners = [
                    parse_index(tag, "v1")?,
                    parse_index(tag, "v2")?,
                    parse_index(tag, "v3")?,
                ];
                let paint = tag
                    .keys()
                    .find(|k| *k == "paint_color" || k.ends_with(":mmu_segmentation"))
                    .and_then(|k| tag.attr(k))
                    .filter(|v| !v.is_empty());
                if let Some(code) = paint {
                    o.paint.push((o.triangles.len() as u32, paint_slot(&code)));
                }
                o.triangles.push(corners);
            }
            "item" => {
                if tag.attr("printable").is_some_and(|v| v == "0") {
                    self.hidden_items += 1;
                } else {
                    self.items.push(placement(tag, "an item")?);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn not_utf8() -> FormatError {
    bad("the model is not valid UTF-8")
}

/// The entry of the model: the usual name, or the first entry that ends like a model.
fn model_entry<'e>(archive: &'e Archive) -> Result<&'e Entry, FormatError> {
    archive
        .find(MODEL)
        .or_else(|| {
            archive
                .entries
                .iter()
                .find(|e| e.name.to_ascii_lowercase().ends_with(".model"))
        })
        .ok_or_else(|| bad("the package has no 3D model"))
}

/// Reads one model file as it is inflated, handing every piece to `also` too, and adds what it holds to `model`. What is wrong is told in this order: the package, the
/// encoding, the form of the XML, what it says.
fn parse_entry(
    archive: &Archive,
    entry: &Entry,
    limits: &Limits,
    model: &mut Model,
    also: &mut dyn FnMut(&[u8]),
) -> Result<(), FormatError> {
    let mut wrong: Option<FormatError> = None;
    let clock = p3dp_core::Clock::start(limits);
    let mut on_tag = |tag: &TagRef| {
        if wrong.is_none() {
            wrong = clock
                .check()
                .map_err(FormatError::from)
                .and_then(|()| model.tag(tag, limits))
                .err();
        }
    };
    let mut stream = xml::Stream::default();
    archive.stream(entry, &mut |piece| {
        also(piece);
        stream.feed(piece, &mut on_tag);
    })?;
    if !stream.finish(&mut on_tag)? {
        return Err(not_utf8());
    }
    match wrong {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// The model files of a package, read once each as the objects in them are asked for.
struct Files<'a> {
    archive: &'a Archive<'a>,
    limits: &'a Limits,
    /// The first is the main one; the path of each other one maps to its place.
    models: Vec<Model>,
    by_path: HashMap<String, usize>,
}

impl Files<'_> {
    fn open(&mut self, path: &str) -> Result<usize, FormatError> {
        if let Some(&at) = self.by_path.get(path) {
            return Ok(at);
        }
        if self.models.len() >= MAX_MODEL_FILES {
            return Err(bad(format!("more than {MAX_MODEL_FILES} model files")));
        }
        let entry = self
            .archive
            .find(path)
            .ok_or_else(|| bad(format!("the model file {path:?} is not in the package")))?;
        // the vertices and triangles of every file count against the same limits
        let (vertices, triangles) = self.models.iter().fold((0, 0), |(v, t), m| {
            (v + m.own_vertices, t + m.own_triangles)
        });
        let mut model = Model::new(vertices, triangles);
        parse_entry(self.archive, entry, self.limits, &mut model, &mut |_| {})?;
        if model.scale != self.models[0].scale {
            return Err(FormatError::unsupported(
                "3mf",
                "model files with different units",
            ));
        }
        self.models.push(model);
        self.by_path.insert(path.to_string(), self.models.len() - 1);
        Ok(self.models.len() - 1)
    }
}

/// The product of two transforms of 3MF (row vectors): first `a`, then `b`.
fn compose(a: &[f64; 12], b: &[f64; 12]) -> [f64; 12] {
    let mut out = [0.0; 12];
    for row in 0..4 {
        for col in 0..3 {
            let mut v = 0.0;
            for k in 0..3 {
                v += a[row * 3 + k] * b[k * 3 + col];
            }
            if row == 3 {
                v += b[9 + col];
            }
            out[row * 3 + col] = v;
        }
    }
    out
}

const IDENTITY: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

/// A transform with a negative determinant turns the surface inside out.
fn mirrors(m: &[f64; 12]) -> bool {
    m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
        + m[2] * (m[3] * m[7] - m[4] * m[6])
        < 0.0
}

/// A mesh object placed on the bed.
struct Instance {
    file: usize,
    object: usize,
    transform: Option<[f64; 12]>,
    /// The id of the object of the item, and of the component of it that leads here.
    root: String,
    child: Option<String>,
}

/// Follows the items and the components down to the mesh objects.
struct Walk<'f, 'a> {
    files: &'f mut Files<'a>,
    index: Vec<HashMap<String, usize>>,
    placed: Vec<Instance>,
    open: HashSet<(usize, usize)>,
    visited: usize,
    /// The object of the item being followed and the component of it.
    root: String,
    child: Option<String>,
}

impl Walk<'_, '_> {
    /// The object of an id in a file; the first object of an id counts.
    fn find(&mut self, file: usize, id: &str) -> Option<usize> {
        while self.index.len() < self.files.models.len() {
            let mut by_id = HashMap::new();
            for (i, o) in self.files.models[self.index.len()]
                .objects
                .iter()
                .enumerate()
            {
                by_id.entry(o.id.clone()).or_insert(i);
            }
            self.index.push(by_id);
        }
        self.index[file].get(id).copied()
    }

    fn place(
        &mut self,
        file: usize,
        place: &Placement,
        outer: Option<[f64; 12]>,
        depth: usize,
        what: &str,
    ) -> Result<(), FormatError> {
        self.visited += 1;
        if self.visited > MAX_INSTANCES {
            return Err(bad(format!(
                "more than {MAX_INSTANCES} instances of objects"
            )));
        }
        let file = match &place.path {
            Some(path) => self.files.open(path)?,
            None => file,
        };
        let at = self.find(file, &place.id).ok_or_else(|| {
            bad(format!(
                "{what} uses the object {}, which is not in the model",
                place.id
            ))
        })?;
        let transform = match (place.transform, outer) {
            (Some(own), Some(outer)) => Some(compose(&own, &outer)),
            (own, outer) => own.or(outer),
        };
        let object = &self.files.models[file].objects[at];
        if object.has_mesh {
            self.placed.push(Instance {
                file,
                object: at,
                transform,
                root: self.root.clone(),
                child: self.child.clone(),
            });
        } else if object.components.is_empty() {
            return Err(FormatError::unsupported(
                "3mf",
                format!("the object {} has no mesh", place.id),
            ));
        }
        let count = object.components.len();
        if count == 0 {
            return Ok(());
        }
        if depth >= MAX_COMPONENT_DEPTH {
            return Err(bad(format!(
                "components nested more than {MAX_COMPONENT_DEPTH} deep"
            )));
        }
        if !self.open.insert((file, at)) {
            return Err(bad(format!("the object {} contains itself", place.id)));
        }
        for i in 0..count {
            let c = &self.files.models[file].objects[at].components[i];
            let c = Placement {
                id: c.id.clone(),
                path: c.path.clone(),
                transform: c.transform,
            };
            if depth == 0 {
                self.child = Some(c.id.clone());
            }
            self.place(file, &c, transform, depth + 1, "a component")?;
            if depth == 0 {
                self.child = None;
            }
        }
        self.open.remove(&(file, at));
        Ok(())
    }
}

/// The extensions a package may require: the objects in other files are read, and the colours and materials do not change the shape.
const KNOWN_EXTENSIONS: [&str; 2] = [
    "http://schemas.microsoft.com/3dmanufacturing/production/2015/06",
    "http://schemas.microsoft.com/3dmanufacturing/material/2015/02",
];

/// What a package holds, with what its parts and its paint say.
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub mesh: Mesh,
    /// The filament slot of every triangle of the mesh, from 1; 0 is "not said".
    pub slots: Vec<u8>,
    /// The triangles painted as a whole, and the ones painted only in part, which keep the slot of their object or part.
    pub painted: usize,
    pub painted_partly: usize,
    /// The regions of the project (modifiers, support blockers and enforcers) and the items marked as not to be printed, which are left out.
    pub left_out: usize,
}

/// Builds the mesh of the package from its items (or, with no item, from every object that no other object uses). With `only`, only the items of those objects.
fn build(files: &mut Files, only: Option<&HashSet<String>>) -> Result<Detail, FormatError> {
    let main = &files.models[0];
    if !main.objects.is_empty()
        && main
            .objects
            .iter()
            .all(|o| !o.has_mesh && o.components.is_empty())
    {
        return Err(FormatError::unsupported("3mf", "objects without a mesh"));
    }
    let roots: Vec<Placement> = if main.items.is_empty() && main.hidden_items == 0 {
        let used: HashSet<&str> = main
            .objects
            .iter()
            .flat_map(|o| &o.components)
            .filter(|c| c.path.is_none())
            .map(|c| c.id.as_str())
            .collect();
        main.objects
            .iter()
            .filter(|o| (o.has_mesh || !o.components.is_empty()) && !used.contains(o.id.as_str()))
            .map(|o| Placement {
                id: o.id.clone(),
                path: None,
                transform: None,
            })
            .collect()
    } else {
        main.items
            .iter()
            .map(|p| Placement {
                id: p.id.clone(),
                path: p.path.clone(),
                transform: p.transform,
            })
            .collect()
    };
    let roots: Vec<Placement> = match only {
        Some(ids) => roots.into_iter().filter(|p| ids.contains(&p.id)).collect(),
        None => roots,
    };
    let hidden = main.hidden_items;
    if roots.is_empty() && (hidden > 0 || only.is_some()) {
        return Err(bad("there is nothing to print in what was asked"));
    }
    let parts = Parts::read(files.archive)?;
    let limits = files.limits;
    let clock = p3dp_core::Clock::start(limits);
    let mut walk = Walk {
        files,
        index: Vec::new(),
        placed: Vec::new(),
        open: HashSet::new(),
        visited: 0,
        root: String::new(),
        child: None,
    };
    for root in &roots {
        clock.check()?;
        walk.root = root.id.clone();
        walk.place(0, root, None, 0, "the item")?;
    }
    let placed = walk.placed;
    // many items may use one object: what they make together is held to the same limits as what is defined, before it is built
    let (mut vertices, mut triangles) = (0usize, 0usize);
    for i in &placed {
        let o = &files.models[i.file].objects[i.object];
        vertices = vertices.saturating_add(o.vertices.len());
        triangles = triangles.saturating_add(o.triangles.len());
        if vertices > limits.max_vertices {
            return Err(bad(format!("more than {} vertices", limits.max_vertices)));
        }
        if triangles > limits.max_triangles {
            return Err(bad(format!("more than {} triangles", limits.max_triangles)));
        }
    }
    let scale = files.models[0].scale;
    let mut mesh = Mesh::new();
    let mut slots = Vec::new();
    let (mut painted, mut painted_partly, mut left_out) = (0usize, 0usize, hidden);
    for i in &placed {
        clock.check()?;
        let o = &files.models[i.file].objects[i.object];
        if o.not_model {
            left_out += 1;
            continue;
        }
        let part = parts.component(&i.root, i.child.as_deref());
        match part.role {
            Role::Model => {}
            Role::Region => {
                left_out += 1;
                continue;
            }
            Role::Negative => return Err(negative()),
        }
        let base_slot = part
            .slot
            .or_else(|| parts.object_slot(&i.root))
            .unwrap_or(0);
        // the volumes of one mesh are said for the object of the item itself
        let volumes = if i.child.is_none() {
            parts.volumes(&i.root)
        } else {
            Vec::new()
        };
        let mut next_volume = 0;
        let mut left_volumes = HashSet::new();
        let mut paint = o.paint.iter().peekable();
        let base = mesh.vertices.len() as u32;
        let m = i.transform.unwrap_or(IDENTITY);
        for p in &o.vertices {
            let mut q = [p[0] * scale, p[1] * scale, p[2] * scale];
            if i.transform.is_some() {
                let (x, y, z) = (p[0], p[1], p[2]);
                q = [
                    (x * m[0] + y * m[3] + z * m[6] + m[9]) * scale,
                    (x * m[1] + y * m[4] + z * m[7] + m[10]) * scale,
                    (x * m[2] + y * m[5] + z * m[8] + m[11]) * scale,
                ];
            }
            mesh.vertices.push(Point3::from_mm(q[0], q[1], q[2])?);
        }
        let flip = mirrors(&m);
        for (k, t) in o.triangles.iter().enumerate() {
            while next_volume < volumes.len() && volumes[next_volume].range.1 < k {
                next_volume += 1;
            }
            let volume = volumes
                .get(next_volume)
                .filter(|v| (v.range.0..=v.range.1).contains(&k));
            let code = paint.next_if(|(at, _)| *at as usize == k).map(|p| p.1);
            match volume.map_or(Role::Model, |v| v.role) {
                Role::Model => {}
                Role::Region => {
                    left_volumes.insert(next_volume);
                    continue;
                }
                Role::Negative => return Err(negative()),
            }
            if t.iter().any(|&i| i as usize >= o.vertices.len()) {
                return Err(bad(format!(
                    "a triangle of the object {} uses a vertex that does not exist",
                    o.id
                )));
            }
            let (b, c) = if flip { (t[2], t[1]) } else { (t[1], t[2]) };
            mesh.triangles.push([base + t[0], base + b, base + c]);
            let own = volume.and_then(|v| v.slot).unwrap_or(base_slot);
            slots.push(match code {
                Some(PARTLY) => {
                    painted_partly += 1;
                    own
                }
                Some(n) => {
                    painted += 1;
                    n
                }
                None => own,
            });
        }
        left_out += left_volumes.len();
    }
    if mesh.triangles.is_empty() {
        return Err(bad("the package has no triangles"));
    }
    // a vertex that only a part left out used would count in the box of the model
    if left_out > hidden {
        let mut used = vec![u32::MAX; mesh.vertices.len()];
        let mut kept = Vec::new();
        for t in &mut mesh.triangles {
            for i in t.iter_mut() {
                let at = *i as usize;
                if used[at] == u32::MAX {
                    used[at] = kept.len() as u32;
                    kept.push(mesh.vertices[at]);
                }
                *i = used[at];
            }
        }
        mesh.vertices = kept;
    }
    Ok(Detail {
        mesh,
        slots,
        painted,
        painted_partly,
        left_out,
    })
}

fn negative() -> FormatError {
    FormatError::unsupported(
        "3mf",
        "a negative part (a shape cut out of the object), which this program cannot cut out",
    )
}

/// Reads the main model, with `also` handed its pieces, and then what the items and components ask for.
fn read_package<'a>(
    archive: &'a Archive<'a>,
    limits: &'a Limits,
    only: Option<&HashSet<String>>,
    also: &mut dyn FnMut(&[u8]),
) -> Result<Detail, FormatError> {
    let entry = model_entry(archive)?;
    let mut main = Model::new(0, 0);
    parse_entry(archive, entry, limits, &mut main, also)?;
    let mut files = Files {
        archive,
        limits,
        models: vec![main],
        by_path: HashMap::new(),
    };
    build(&mut files, only)
}

/// The mesh of a package with what its parts and paint say; `plate` keeps only the objects of that plate of the project.
pub fn read_detail(
    bytes: &[u8],
    limits: &Limits,
    plate: Option<u32>,
) -> Result<Detail, FormatError> {
    let only = match plate {
        None => None,
        Some(n) => {
            let project = crate::project3mf::read_project(bytes, limits)?;
            let found = project.plates.iter().find(|p| p.id == n).ok_or_else(|| {
                let ids: Vec<String> = project.plates.iter().map(|p| p.id.to_string()).collect();
                bad(format!(
                    "the project has no plate {n}: its plates are {}",
                    if ids.is_empty() {
                        "none".to_string()
                    } else {
                        ids.join(", ")
                    }
                ))
            })?;
            Some(
                found
                    .object_ids
                    .iter()
                    .cloned()
                    .collect::<HashSet<String>>(),
            )
        }
    };
    let archive = Archive::open(bytes, limits)?;
    read_package(&archive, limits, only.as_ref(), &mut |_| {})
}

/// Reads the mesh objects of a 3MF package, built from the items of `<build>` (or every object if there are none), in millimetres. The model is read as it is inflated: neither
/// its text nor a list of its tags is held.
pub fn read(bytes: &[u8], limits: &Limits) -> Result<Mesh, FormatError> {
    let archive = Archive::open(bytes, limits)?;
    read_package(&archive, limits, None, &mut |_| {}).map(|d| d.mesh)
}

/// What [`read`] and [`read_meta`] give, with the model inflated only once (a package with no metadata to give has the empty one).
pub fn read_with_meta(bytes: &[u8], limits: &Limits) -> Result<(Mesh, Meta), FormatError> {
    let archive = Archive::open(bytes, limits)?;
    // `read_meta` looks only at the entry with the usual name
    let usual = archive.find(MODEL).is_some();
    let mut meta = MetaSearch::new();
    let mesh = read_package(&archive, limits, None, &mut |piece| {
        if usual {
            meta.feed(piece);
        }
    })?
    .mesh;
    Ok((mesh, meta.meta()))
}

/// The information that goes into a package that this program writes.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub title: String,
    /// The id of the printer profile the project was made for (empty when none).
    pub printer: String,
}

/// Writes the own 3MF package: the mesh in millimetres with the exact decimals, the title and the printer as metadata.
pub fn write(mesh: &Mesh, meta: &Meta) -> Result<Vec<u8>, FormatError> {
    if mesh
        .triangles
        .iter()
        .any(|t| t.iter().any(|&i| i as usize >= mesh.vertices.len()))
    {
        return Err(bad("a triangle uses a vertex that does not exist"));
    }
    let mut m = String::with_capacity(64 + mesh.vertices.len() * 64 + mesh.triangles.len() * 48);
    m.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n");
    m.push_str(&format!(
        " <metadata name=\"Title\">{}</metadata>\n",
        xml::escape(&meta.title)
    ));
    m.push_str(" <metadata name=\"Application\">PHOENIX-3DP</metadata>\n");
    if !meta.printer.is_empty() {
        m.push_str(&format!(
            " <metadata name=\"Phoenix3dpPrinter\">{}</metadata>\n",
            xml::escape(&meta.printer)
        ));
    }
    m.push_str(" <resources>\n  <object id=\"1\" type=\"model\">\n   <mesh>\n    <vertices>\n");
    for v in &mesh.vertices {
        m.push_str(&format!(
            "     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>\n",
            dec(v.x),
            dec(v.y),
            dec(v.z)
        ));
    }
    m.push_str("    </vertices>\n    <triangles>\n");
    for t in &mesh.triangles {
        m.push_str(&format!(
            "     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>\n",
            t[0], t[1], t[2]
        ));
    }
    m.push_str("    </triangles>\n   </mesh>\n  </object>\n </resources>\n <build>\n  <item objectid=\"1\"/>\n </build>\n</model>\n");
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>";
    let mut z = Writer::new();
    z.add("[Content_Types].xml", types.as_bytes())?;
    z.add("_rels/.rels", rels.as_bytes())?;
    z.add(MODEL, m.as_bytes())?;
    Ok(z.finish())
}

fn dec(n: Nm) -> String {
    n.to_decimal_mm()
}

/// The first `<metadata name="KEY">text</metadata>` of a text that arrives in pieces.
struct Find {
    open: String,
    /// While searching, the end of what has passed; once inside, the value so far.
    held: String,
    inside: bool,
    value: Option<String>,
}

const CLOSE: &str = "</metadata>";

/// The end of `text` from `from`, moved back to the start of a character.
fn boundary(text: &str, from: usize) -> usize {
    let mut at = from.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

impl Find {
    fn new(key: &str) -> Find {
        Find {
            open: format!("<metadata name=\"{key}\">"),
            held: String::new(),
            inside: false,
            value: None,
        }
    }

    fn feed(&mut self, text: &str) {
        if self.value.is_some() {
            return;
        }
        let seen = if self.inside { self.held.len() } else { 0 };
        self.held.push_str(text);
        let mut from = 0;
        if self.inside {
            from = boundary(&self.held, seen.saturating_sub(CLOSE.len()));
        } else if let Some(s) = self.held.find(&self.open) {
            self.held.drain(..s + self.open.len());
            self.inside = true;
        } else {
            let keep = boundary(&self.held, self.held.len().saturating_sub(self.open.len()));
            self.held.drain(..keep);
            return;
        }
        if let Some(e) = self.held[from..].find(CLOSE) {
            self.value = Some(xml::unescape(&self.held[..from + e]));
            self.held = String::new();
        }
    }
}

/// The search of the title and the printer in the bytes of a model, piece by piece.
struct MetaSearch {
    /// The bytes of a character that the next piece completes.
    cut: Vec<u8>,
    not_utf8: bool,
    title: Find,
    printer: Find,
}

impl MetaSearch {
    fn new() -> MetaSearch {
        MetaSearch {
            cut: Vec::new(),
            not_utf8: false,
            title: Find::new("Title"),
            printer: Find::new("Phoenix3dpPrinter"),
        }
    }

    fn feed(&mut self, piece: &[u8]) {
        if self.not_utf8 {
            return;
        }
        let mut joined = std::mem::take(&mut self.cut);
        let bytes: &[u8] = if joined.is_empty() {
            piece
        } else {
            joined.extend_from_slice(piece);
            &joined
        };
        let good = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(e) => {
                let (good, rest) = bytes.split_at(e.valid_up_to());
                if e.error_len().is_some() {
                    self.not_utf8 = true;
                    return;
                }
                self.cut = rest.to_vec();
                std::str::from_utf8(good).unwrap_or_default()
            }
        };
        self.title.feed(good);
        self.printer.feed(good);
    }

    fn is_utf8(&self) -> bool {
        !self.not_utf8 && self.cut.is_empty()
    }

    fn meta(self) -> Meta {
        Meta {
            title: self.title.value.unwrap_or_default(),
            printer: self.printer.value.unwrap_or_default(),
        }
    }
}

/// The title and the printer that a package written by `write` carries (empty when there are none).
pub fn read_meta(bytes: &[u8], limits: &Limits) -> Result<Meta, FormatError> {
    let archive = Archive::open(bytes, limits)?;
    let Some(entry) = archive.find(MODEL) else {
        return Err(bad("the package has no 3D model"));
    };
    let mut search = MetaSearch::new();
    archive.stream(entry, &mut |piece| search.feed(piece))?;
    if !search.is_utf8() {
        return Err(not_utf8());
    }
    Ok(search.meta())
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::mesh::cube;
    use p3dp_core::rng::Rng;

    #[test]
    fn what_the_program_writes_it_reads_back_exactly() {
        let c = cube(12.345678);
        let pkg = write(
            &c,
            &Meta {
                title: "a <cube> & more".into(),
                printer: "bambu-lab-a1".into(),
            },
        )
        .unwrap();
        assert_eq!(read(&pkg, &Limits::default()).unwrap(), c);
        let m = read_meta(&pkg, &Limits::default()).unwrap();
        assert_eq!(m.title, "a <cube> & more");
        assert_eq!(m.printer, "bambu-lab-a1");
    }

    #[test]
    fn a_package_of_a_slicer_with_deflate_and_a_transform() {
        let z = include_bytes!("../tests/fixtures/cube_deflated.3mf");
        let m = read(z, &Limits::default()).unwrap();
        assert_eq!(m.triangles.len(), 12);
        let (lo, hi) = m.bounds().unwrap();
        // the item moves the cube 5 mm along x
        assert_eq!(lo.x.to_mm(), 5.0);
        assert_eq!(hi.x.to_mm(), 15.0);
        assert!((m.volume_mm3() - 1000.0).abs() < 1e-6);
    }

    fn package(model: &str) -> Vec<u8> {
        let mut z = Writer::new();
        z.add(MODEL, model.as_bytes()).unwrap();
        z.finish()
    }

    #[test]
    fn units_are_converted() {
        let model = "<model unit=\"inch\"><resources><object id=\"1\"><mesh><vertices><vertex x=\"0\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"0\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles><triangle v1=\"0\" v2=\"1\" v3=\"2\"/></triangles></mesh></object></resources></model>";
        let m = read(&package(model), &Limits::default()).unwrap();
        assert_eq!(m.size_mm(), Some([25.4, 25.4, 0.0]));
        assert!(read(
            &package(&model.replace("inch", "furlong")),
            &Limits::default()
        )
        .is_err());
    }

    const CORNER: &str = "<vertices><vertex x=\"0\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"0\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles><triangle v1=\"0\" v2=\"1\" v3=\"2\"/></triangles>";

    fn files(entries: &[(&str, String)]) -> Vec<u8> {
        let mut z = Writer::new();
        for (name, text) in entries {
            z.add(name, text.as_bytes()).unwrap();
        }
        z.finish()
    }

    fn corners(m: &Mesh) -> Vec<[f64; 3]> {
        m.vertices.iter().map(|v| v.mm()).collect()
    }

    #[test]
    fn an_object_made_of_components_is_placed_with_the_transforms_of_both() {
        let text = format!("<model><resources><object id=\"1\"><mesh>{CORNER}</mesh></object><object id=\"2\"><components><component objectid=\"1\"/><component objectid=\"1\" transform=\"2 0 0 0 2 0 0 0 2 10 0 0\"/></components></object></resources><build><item objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 0 5 0\"/></build></model>");
        let m = read(&package(&text), &Limits::default()).unwrap();
        assert_eq!(m.triangles.len(), 2);
        let c = corners(&m);
        assert_eq!(c[1], [1.0, 5.0, 0.0]);
        assert_eq!(c[4], [12.0, 5.0, 0.0]);
        assert_eq!(c[5], [10.0, 7.0, 0.0]);
        // with no build, what another object uses is not placed a second time
        let none = text.replace(
            "<item objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 0 5 0\"/>",
            "",
        );
        assert_eq!(
            read(&package(&none), &Limits::default())
                .unwrap()
                .triangles
                .len(),
            2
        );
    }

    #[test]
    fn components_in_other_files_of_the_package_are_read() {
        let main = "<model xmlns:p=\"x\"><resources><object id=\"7\"><components><component p:path=\"/3D/Objects/a.model\" objectid=\"1\"/><component p:path=\"/3D/Objects/a.model\" objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 3 0 0\"/></components></object></resources><build><item objectid=\"7\"/></build></model>".to_string();
        let part = format!(
            "<model><resources><object id=\"1\"><mesh>{CORNER}</mesh></object></resources></model>"
        );
        let pkg = files(&[(MODEL, main.clone()), ("3D/Objects/a.model", part.clone())]);
        let (m, _) = read_with_meta(&pkg, &Limits::default()).unwrap();
        assert_eq!(m.triangles.len(), 2);
        assert_eq!(corners(&m)[4], [4.0, 0.0, 0.0]);
        // the vertices of every file count against the same limits
        let tight = Limits {
            max_vertices: 5,
            ..Limits::default()
        };
        assert!(read(&pkg, &tight).is_err());
        let missing = files(&[(MODEL, main.clone())]);
        let e = read(&missing, &Limits::default()).unwrap_err().to_string();
        assert!(e.contains("not in the package"), "{e}");
        let inches = part.replace("<model>", "<model unit=\"inch\">");
        let mixed = files(&[(MODEL, main), ("3D/Objects/a.model", inches)]);
        let e = read(&mixed, &Limits::default()).unwrap_err().to_string();
        assert!(e.contains("units"), "{e}");
    }

    #[test]
    fn a_mirrored_object_keeps_its_faces_outwards() {
        let text = format!("<model><resources><object id=\"1\"><mesh>{CORNER}</mesh></object></resources><build><item objectid=\"1\" transform=\"-1 0 0 0 1 0 0 0 1 0 0 0\"/></build></model>");
        let m = read(&package(&text), &Limits::default()).unwrap();
        assert_eq!(m.triangles[0], [0, 2, 1]);
    }

    #[test]
    fn components_that_loop_or_multiply_are_refused() {
        let own = "<model><resources><object id=\"1\"><components><component objectid=\"1\"/></components></object></resources><build><item objectid=\"1\"/></build></model>";
        let e = read(&package(own), &Limits::default())
            .unwrap_err()
            .to_string();
        assert!(e.contains("contains itself"), "{e}");
        // a chain longer than the depth
        let mut chain = String::from("<model><resources>");
        for i in 0..=MAX_COMPONENT_DEPTH + 1 {
            chain.push_str(&format!(
                "<object id=\"{i}\"><components><component objectid=\"{}\"/></components></object>",
                i + 1
            ));
        }
        chain.push_str("</resources><build><item objectid=\"0\"/></build></model>");
        let e = read(&package(&chain), &Limits::default())
            .unwrap_err()
            .to_string();
        assert!(e.contains("deep"), "{e}");
        // twelve components at each of six levels are more instances than are allowed
        let mut bomb = String::from("<model><resources><object id=\"6\"><mesh/></object>");
        for i in 0..6 {
            bomb.push_str(&format!("<object id=\"{i}\"><components>"));
            for _ in 0..12 {
                bomb.push_str(&format!("<component objectid=\"{}\"/>", i + 1));
            }
            bomb.push_str("</components></object>");
        }
        bomb.push_str("</resources><build><item objectid=\"0\"/></build></model>");
        let e = read(&package(&bomb), &Limits::default())
            .unwrap_err()
            .to_string();
        assert!(e.contains("instances"), "{e}");
    }

    fn square(paint: [&str; 2]) -> String {
        format!("<vertices><vertex x=\"0\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"1\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles><triangle v1=\"0\" v2=\"1\" v3=\"2\"{}/><triangle v1=\"0\" v2=\"2\" v3=\"3\"{}/></triangles>", paint[0], paint[1])
    }

    #[test]
    fn whole_triangles_painted_give_their_slot_and_partial_ones_are_counted() {
        let body = square([" paint_color=\"8\"", " slic3rpe:mmu_segmentation=\"8841C\""]);
        let text = format!("<model><resources><object id=\"1\"><mesh>{body}</mesh></object></resources><build><item objectid=\"1\"/></build></model>");
        let d = read_detail(&package(&text), &Limits::default(), None).unwrap();
        assert_eq!(d.slots, [2, 0]);
        assert_eq!((d.painted, d.painted_partly), (1, 1));
        for (code, slot) in [
            ("4", 1),
            ("8", 2),
            ("0C", 3),
            ("1C", 4),
            ("DC", 16),
            ("EC", 255),
            ("44", 255),
        ] {
            assert_eq!(paint_slot(code), slot, "{code}");
        }
    }

    #[test]
    fn the_regions_of_a_project_are_not_printed_and_a_negative_part_is_refused() {
        let model = format!("<model><resources><object id=\"1\"><mesh>{CORNER}</mesh></object><object id=\"2\"><mesh>{CORNER}</mesh></object><object id=\"9\"><components><component objectid=\"1\"/><component objectid=\"2\"/></components></object></resources><build><item objectid=\"9\"/></build></model>");
        let config = |subtype: &str| {
            format!("<config><object id=\"9\"><metadata key=\"extruder\" value=\"3\"/><part id=\"1\" subtype=\"normal_part\"/><part id=\"2\" subtype=\"{subtype}\"><metadata key=\"name\" value=\"x\"/></part></object></config>")
        };
        let pkg = |subtype: &str| {
            files(&[
                (MODEL, model.clone()),
                ("Metadata/model_settings.config", config(subtype)),
            ])
        };
        let d = read_detail(&pkg("modifier_part"), &Limits::default(), None).unwrap();
        assert_eq!(
            (d.mesh.triangles.len(), d.mesh.vertices.len(), d.left_out),
            (1, 3, 1)
        );
        assert_eq!(d.slots, [3]);
        assert_eq!(
            read(&pkg("support_blocker"), &Limits::default())
                .unwrap()
                .triangles
                .len(),
            1
        );
        assert_eq!(
            read(&pkg("normal_part"), &Limits::default())
                .unwrap()
                .triangles
                .len(),
            2
        );
        let e = read(&pkg("negative_part"), &Limits::default())
            .unwrap_err()
            .to_string();
        assert!(e.contains("negative"), "{e}");
    }

    #[test]
    fn the_volumes_of_one_mesh_that_are_not_shapes_are_left_out() {
        let body = square(["", ""]);
        let model = format!("<model><resources><object id=\"1\"><mesh>{body}</mesh></object></resources><build><item objectid=\"1\"/></build></model>");
        let config = |kind: &str| {
            format!("<config><object id=\"1\"><volume firstid=\"0\" lastid=\"0\"><metadata type=\"volume\" key=\"volume_type\" value=\"ModelPart\"/><metadata type=\"volume\" key=\"extruder\" value=\"2\"/></volume><volume firstid=\"1\" lastid=\"1\"><metadata type=\"volume\" key=\"volume_type\" value=\"{kind}\"/></volume></object></config>")
        };
        let pkg = |kind: &str| {
            files(&[
                (MODEL, model.clone()),
                ("Metadata/Slic3r_PE_model.config", config(kind)),
            ])
        };
        let d = read_detail(&pkg("ParameterModifier"), &Limits::default(), None).unwrap();
        assert_eq!(
            (d.mesh.triangles.len(), d.mesh.vertices.len(), d.left_out),
            (1, 3, 1)
        );
        assert_eq!(d.slots, [2]);
        assert!(read(&pkg("NegativeVolume"), &Limits::default()).is_err());
    }

    #[test]
    fn an_item_marked_as_not_printable_is_left_out() {
        let text = format!("<model><resources><object id=\"1\"><mesh>{CORNER}</mesh></object></resources><build><item objectid=\"1\"/><item objectid=\"1\" printable=\"0\"/></build></model>");
        let d = read_detail(&package(&text), &Limits::default(), None).unwrap();
        assert_eq!((d.mesh.triangles.len(), d.left_out), (1, 1));
        let all = text.replace("<item objectid=\"1\"/>", "");
        assert!(read(&package(&all), &Limits::default()).is_err());
    }

    #[test]
    fn an_object_that_is_not_a_model_is_left_out_and_told() {
        let model = format!("<model><resources><object id=\"1\"><mesh>{CORNER}</mesh></object><object id=\"2\" type=\"support\"><mesh>{CORNER}</mesh></object><object id=\"3\" type=\"other\"><mesh>{CORNER}</mesh></object></resources><build><item objectid=\"1\"/><item objectid=\"2\"/><item objectid=\"3\"/></build></model>");
        let d = read_detail(&package(&model), &Limits::default(), None).unwrap();
        assert_eq!((d.mesh.triangles.len(), d.left_out), (1, 2));
    }

    #[test]
    fn an_item_left_out_is_noted_and_an_unknown_required_extension_is_refused() {
        let body = format!("<resources><object id=\"1\"><mesh>{CORNER}</mesh></object></resources><build><item objectid=\"1\"/><item objectid=\"1\" printable=\"0\"/></build></model>");
        let limits = Limits::default();
        let (_, notes) =
            crate::read_mesh_noted(&package(&format!("<model>{body}")), Some("a.3mf"), &limits)
                .unwrap();
        assert_eq!(notes, [crate::ReadNote::LeftOut(1)]);
        let beams = format!("<model requiredextensions=\"b\" xmlns:b=\"http://schemas.microsoft.com/3dmanufacturing/beamlattice/2017/02\">{body}");
        let why = read(&package(&beams), &limits).unwrap_err().to_string();
        assert!(why.contains("extension b"), "{why}");
        let parts = format!("<model requiredextensions=\"p\" xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\">{body}");
        assert!(read(&package(&parts), &limits).is_ok());
    }

    #[test]
    fn one_plate_of_a_project_is_read_alone() {
        let model = format!("<model><resources><object id=\"1\"><mesh>{CORNER}</mesh></object><object id=\"2\"><mesh>{CORNER}</mesh></object></resources><build><item objectid=\"1\"/><item objectid=\"2\"/><item objectid=\"2\"/></build></model>");
        let plate = |n: u32, id: u32| {
            format!("<plate><metadata key=\"plater_id\" value=\"{n}\"/><model_instance><metadata key=\"object_id\" value=\"{id}\"/></model_instance></plate>")
        };
        let config = format!(
            "<config><object id=\"1\"/><object id=\"2\"/>{}{}</config>",
            plate(1, 1),
            plate(2, 2)
        );
        let pkg = files(&[(MODEL, model), ("Metadata/model_settings.config", config)]);
        let limits = Limits::default();
        assert_eq!(
            read_detail(&pkg, &limits, Some(1))
                .unwrap()
                .mesh
                .triangles
                .len(),
            1
        );
        assert_eq!(
            read_detail(&pkg, &limits, Some(2))
                .unwrap()
                .mesh
                .triangles
                .len(),
            2
        );
        let e = read_detail(&pkg, &limits, Some(3)).unwrap_err().to_string();
        assert!(e.contains("plates are 1, 2"), "{e}");
    }

    #[test]
    fn broken_models_are_refused() {
        let v = "<vertices><vertex x=\"0\" y=\"0\" z=\"0\"/></vertices>";
        let cases = [
            format!("<model><resources><object id=\"1\"><mesh>{v}<triangles><triangle v1=\"0\" v2=\"0\" v3=\"5\"/></triangles></mesh></object></resources></model>"),
            "<model><resources><object id=\"1\"><mesh><vertices><vertex x=\"a\" y=\"0\" z=\"0\"/></vertices></mesh></object></resources></model>".to_string(),
            format!("<model><resources><object id=\"1\"><mesh>{v}</mesh></object></resources></model>"),
            format!("<model><resources><object id=\"1\"><mesh>{v}</mesh></object></resources><build><item objectid=\"9\"/></build></model>"),
            "<model><resources><object id=\"1\"><mesh><vertices><vertex x=\"nan\" y=\"0\" z=\"0\"/></vertices></mesh></object></resources></model>".to_string(),
            "<model><build><item objectid=\"1\" transform=\"1 2 3\"/></build></model>".to_string(),
            "<model".to_string(),
        ];
        for c in cases {
            assert!(read(&package(&c), &Limits::default()).is_err(), "{c}");
        }
        assert!(read(&[], &Limits::default()).is_err());
        let mut z = Writer::new();
        z.add("other.txt", b"x").unwrap();
        assert!(read(&z.finish(), &Limits::default()).is_err());
    }

    #[test]
    fn limits_apply_to_the_model() {
        let c = cube(5.0);
        let pkg = write(&c, &Meta::default()).unwrap();
        let l = Limits {
            max_triangles: 5,
            ..Limits::default()
        };
        assert!(read(&pkg, &l).is_err());
        let l = Limits {
            max_vertices: 4,
            ..Limits::default()
        };
        assert!(read(&pkg, &l).is_err());
    }

    #[test]
    fn the_limits_hold_what_the_items_make_and_not_only_what_is_defined() {
        let model = |items: usize| {
            format!(
                "<model><resources><object id=\"1\"><mesh><vertices><vertex x=\"0\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"0\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles><triangle v1=\"0\" v2=\"1\" v3=\"2\"/></triangles></mesh></object></resources><build>{}</build></model>",
                "<item objectid=\"1\"/>".repeat(items)
            )
        };
        let few_triangles = Limits {
            max_triangles: 4,
            ..Limits::default()
        };
        let mesh = read(&package(&model(4)), &few_triangles).unwrap();
        assert_eq!(mesh.triangles.len(), 4);
        let e = read(&package(&model(5)), &few_triangles).unwrap_err();
        assert_eq!(e, bad("more than 4 triangles"));
        let few_vertices = Limits {
            max_vertices: 12,
            ..Limits::default()
        };
        assert!(read(&package(&model(4)), &few_vertices).is_ok());
        let e = read(&package(&model(5)), &few_vertices).unwrap_err();
        assert_eq!(e, bad("more than 12 vertices"));
    }

    #[test]
    fn damaged_packages_never_panic() {
        let z = include_bytes!("../tests/fixtures/cube_deflated.3mf");
        let own = write(&cube(5.0), &Meta::default()).unwrap();
        let mut r = Rng::new(555);
        for _ in 0..300 {
            for src in [&z[..], &own[..]] {
                let mut d = src.to_vec();
                for _ in 0..1 + r.below(5) {
                    let i = r.below(d.len() as u64) as usize;
                    d[i] = r.next_u64() as u8;
                }
                let _ = read(&d, &Limits::default());
            }
        }
    }
}
