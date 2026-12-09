// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/reference.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The readers as they were before they worked on a stream: the whole entry inflated in memory, one list with every tag. They are built only for the tests, which hold the new
//! readers to give the same meshes and the same refusals, and measure one against the other. Nothing of the program uses them.

use crate::crc32::crc32;
use crate::error::FormatError;
use crate::threemf::Meta;
use crate::xml::{self, unescape, Tag, MAX_TAGS};
use crate::zip::{Archive, Entry};
use p3dp_core::{Limits, Mesh, Point3};

const LOCAL: u32 = 0x0403_4b50;

fn u16_at(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

fn zip_bad(reason: &str) -> FormatError {
    FormatError::malformed("zip", reason)
}

fn xml_bad(reason: &str) -> FormatError {
    FormatError::malformed("xml", reason)
}

const MAX_BITS: usize = 15;
const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CL_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    cnt: u32,
}

impl Bits<'_> {
    fn bits(&mut self, need: u32) -> Result<u32, String> {
        let mut val = self.buf;
        while self.cnt < need {
            let Some(&b) = self.data.get(self.pos) else {
                return Err("the data ends before the end of the stream".to_string());
            };
            self.pos += 1;
            val |= u32::from(b) << self.cnt;
            self.cnt += 8;
        }
        self.buf = val >> need;
        self.cnt -= need;
        Ok(val & ((1u32 << need) - 1))
    }
}

struct Huffman {
    count: [u16; MAX_BITS + 1],
    symbol: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Huffman, String> {
        let mut count = [0u16; MAX_BITS + 1];
        for &l in lengths {
            count[l as usize] += 1;
        }
        let mut left: i32 = 1;
        for &c in &count[1..] {
            left <<= 1;
            left -= i32::from(c);
            if left < 0 {
                return Err("over-subscribed code lengths".to_string());
            }
        }
        let mut offs = [0u16; MAX_BITS + 1];
        for len in 1..MAX_BITS {
            offs[len + 1] = offs[len] + count[len];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[offs[l as usize] as usize] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huffman { count, symbol })
    }

    fn decode(&self, b: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..=MAX_BITS {
            code |= b.bits(1)? as i32;
            let count = i32::from(self.count[len]);
            if code - count < first {
                return self
                    .symbol
                    .get((index + (code - first)) as usize)
                    .copied()
                    .ok_or_else(|| "a code that is not in the table".to_string());
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("a code that is not in the table".to_string())
    }
}

/// Inflates a raw deflate stream. The output is never larger than `max_out`; a stream that would be is an error.
pub fn inflate(data: &[u8], max_out: usize) -> Result<Vec<u8>, String> {
    let mut b = Bits {
        data,
        pos: 0,
        buf: 0,
        cnt: 0,
    };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = b.bits(1)?;
        match b.bits(2)? {
            0 => stored(&mut b, &mut out, max_out)?,
            1 => {
                let mut l = [0u8; 288];
                for (i, v) in l.iter_mut().enumerate() {
                    *v = match i {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    };
                }
                let lit = Huffman::new(&l)?;
                let dist = Huffman::new(&[5u8; 30])?;
                codes(&mut b, &mut out, &lit, &dist, max_out)?;
            }
            2 => {
                let nlen = b.bits(5)? as usize + 257;
                let ndist = b.bits(5)? as usize + 1;
                let ncode = b.bits(4)? as usize + 4;
                if nlen > 286 || ndist > 30 {
                    return Err("too many codes".to_string());
                }
                let mut cl = [0u8; 19];
                for &slot in CL_ORDER.iter().take(ncode) {
                    cl[slot] = b.bits(3)? as u8;
                }
                let clh = Huffman::new(&cl)?;
                let mut lengths = vec![0u8; nlen + ndist];
                let mut i = 0;
                while i < nlen + ndist {
                    let sym = clh.decode(&mut b)?;
                    if sym < 16 {
                        lengths[i] = sym as u8;
                        i += 1;
                    } else {
                        let (value, rep) = match sym {
                            16 => {
                                if i == 0 {
                                    return Err("a repeat with nothing before it".to_string());
                                }
                                (lengths[i - 1], 3 + b.bits(2)? as usize)
                            }
                            17 => (0, 3 + b.bits(3)? as usize),
                            _ => (0, 11 + b.bits(7)? as usize),
                        };
                        if i + rep > nlen + ndist {
                            return Err("a repeat goes past the lengths".to_string());
                        }
                        for slot in &mut lengths[i..i + rep] {
                            *slot = value;
                        }
                        i += rep;
                    }
                }
                if lengths[256] == 0 {
                    return Err("no end-of-block code".to_string());
                }
                let lit = Huffman::new(&lengths[..nlen])?;
                let dist = Huffman::new(&lengths[nlen..])?;
                codes(&mut b, &mut out, &lit, &dist, max_out)?;
            }
            _ => return Err("a block of an unknown type".to_string()),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

fn stored(b: &mut Bits, out: &mut Vec<u8>, max_out: usize) -> Result<(), String> {
    b.buf = 0;
    b.cnt = 0;
    let Some(head) = b.data.get(b.pos..b.pos + 4) else {
        return Err("a stored block is cut short".to_string());
    };
    let len = usize::from(head[0]) | (usize::from(head[1]) << 8);
    let nlen = usize::from(head[2]) | (usize::from(head[3]) << 8);
    if len != (!nlen & 0xFFFF) {
        return Err("a stored block with a wrong length check".to_string());
    }
    b.pos += 4;
    let Some(body) = b.data.get(b.pos..b.pos + len) else {
        return Err("a stored block is cut short".to_string());
    };
    if out.len() + len > max_out {
        return Err("the data inflates to more than the limit".to_string());
    }
    out.extend_from_slice(body);
    b.pos += len;
    Ok(())
}

fn codes(
    b: &mut Bits,
    out: &mut Vec<u8>,
    lit: &Huffman,
    dist: &Huffman,
    max_out: usize,
) -> Result<(), String> {
    loop {
        let sym = lit.decode(b)? as usize;
        if sym < 256 {
            if out.len() >= max_out {
                return Err("the data inflates to more than the limit".to_string());
            }
            out.push(sym as u8);
        } else if sym == 256 {
            return Ok(());
        } else {
            let s = sym - 257;
            if s >= 29 {
                return Err("an invalid length code".to_string());
            }
            let len = LEN_BASE[s] as usize + b.bits(u32::from(LEN_EXTRA[s]))? as usize;
            let ds = dist.decode(b)? as usize;
            if ds >= 30 {
                return Err("an invalid distance code".to_string());
            }
            let d = DIST_BASE[ds] as usize + b.bits(u32::from(DIST_EXTRA[ds]))? as usize;
            if d > out.len() {
                return Err("a distance before the start of the data".to_string());
            }
            if out.len() + len > max_out {
                return Err("the data inflates to more than the limit".to_string());
            }
            let start = out.len() - d;
            for k in 0..len {
                let byte = out[start + k];
                out.push(byte);
            }
        }
    }
}

/// Reads every tag of a document in order.
pub fn tags(text: &str) -> Result<Vec<Tag>, FormatError> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(off) = text[i..].find('<') {
        i += off;
        let rest = &text[i..];
        if rest.starts_with("<!--") {
            let e = rest
                .find("-->")
                .ok_or_else(|| xml_bad("a comment is not closed"))?;
            i += e + 3;
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            let e = rest
                .find("]]>")
                .ok_or_else(|| xml_bad("a CDATA section is not closed"))?;
            i += e + 3;
            continue;
        }
        if rest.starts_with("<?") {
            let e = rest
                .find("?>")
                .ok_or_else(|| xml_bad("a processing instruction is not closed"))?;
            i += e + 2;
            continue;
        }
        if rest.starts_with("<!") {
            if rest.contains("<!ENTITY")
                && rest[..rest.find('>').unwrap_or(rest.len())].contains("<!ENTITY")
            {
                return Err(FormatError::unsupported("xml", "an entity declaration"));
            }
            let e = rest
                .find('>')
                .ok_or_else(|| xml_bad("a declaration is not closed"))?;
            i += e + 1;
            continue;
        }
        // an ordinary tag
        let mut j = i + 1;
        let closing = b.get(j) == Some(&b'/');
        if closing {
            j += 1;
        }
        let ns = j;
        while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'/' && b[j] != b'>' {
            j += 1;
        }
        if j == ns || j >= b.len() {
            return Err(xml_bad("a tag with no name, or cut short"));
        }
        let name = text[ns..j].to_string();
        let mut attrs = Vec::new();
        let mut self_closing = false;
        loop {
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            match b.get(j) {
                None => return Err(xml_bad("a tag is not closed")),
                Some(b'>') => {
                    j += 1;
                    break;
                }
                Some(b'/') => {
                    if b.get(j + 1) != Some(&b'>') {
                        return Err(xml_bad("a / that is not at the end of a tag"));
                    }
                    self_closing = true;
                    j += 2;
                    break;
                }
                Some(_) => {
                    let ks = j;
                    while j < b.len()
                        && b[j] != b'='
                        && !b[j].is_ascii_whitespace()
                        && b[j] != b'>'
                        && b[j] != b'/'
                    {
                        j += 1;
                    }
                    let key = text[ks..j].to_string();
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if b.get(j) != Some(&b'=') {
                        return Err(xml_bad("an attribute with no value"));
                    }
                    j += 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    let q = match b.get(j) {
                        Some(&q) if q == b'"' || q == b'\'' => q,
                        _ => return Err(xml_bad("an attribute value with no quotes")),
                    };
                    j += 1;
                    let vs = j;
                    while j < b.len() && b[j] != q {
                        j += 1;
                    }
                    if j >= b.len() {
                        return Err(xml_bad("an attribute value is not closed"));
                    }
                    attrs.push((key, unescape(&text[vs..j])));
                    j += 1;
                }
            }
        }
        if out.len() >= MAX_TAGS {
            return Err(xml_bad("too many tags"));
        }
        out.push(Tag {
            name,
            attrs,
            closing,
            self_closing,
        });
        i = j;
    }
    Ok(out)
}

/// Reads one entry: inflates it, checks its size and its CRC.
pub fn entry(archive: &Archive, entry: &Entry) -> Result<Vec<u8>, FormatError> {
    let d = archive.data;
    let o = usize::try_from(entry.offset).map_err(|_| zip_bad("an offset that is too large"))?;
    if u32_at(d, o) != Some(LOCAL) {
        return Err(zip_bad(&format!(
            "the entry {} has no local header",
            entry.name
        )));
    }
    let nl = u16_at(d, o + 26).ok_or_else(|| zip_bad("a cut header"))? as usize;
    let xl = u16_at(d, o + 28).ok_or_else(|| zip_bad("a cut header"))? as usize;
    let start = o + 30 + nl + xl;
    let end = start
        .checked_add(entry.packed as usize)
        .ok_or_else(|| zip_bad("a size that is too large"))?;
    let raw = d
        .get(start..end)
        .ok_or_else(|| zip_bad(&format!("the entry {} is cut short", entry.name)))?;
    let out = if entry.method == 0 {
        raw.to_vec()
    } else {
        let cap = (entry.size as usize).min(archive.limits.max_inflated_bytes as usize);
        inflate(raw, cap).map_err(|e| zip_bad(&format!("the entry {}: {e}", entry.name)))?
    };
    if out.len() as u64 != entry.size {
        return Err(zip_bad(&format!(
            "the entry {} has {} bytes, the directory says {}",
            entry.name,
            out.len(),
            entry.size
        )));
    }
    if crc32(&out) != entry.crc {
        return Err(zip_bad(&format!(
            "the entry {} does not match its checksum",
            entry.name
        )));
    }
    Ok(out)
}

const MODEL: &str = "3D/3dmodel.model";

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
}

fn parse_f64(tag: &Tag, key: &str) -> Result<f64, FormatError> {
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

fn parse_index(tag: &Tag, key: &str) -> Result<u32, FormatError> {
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

/// Reads the mesh objects of a 3MF package, built from the items of `<build>` (or every object if there are none), in millimetres.
pub fn mesh(bytes: &[u8], limits: &Limits) -> Result<Mesh, FormatError> {
    let archive = Archive::open(bytes, limits)?;
    let entry = archive
        .find(MODEL)
        .or_else(|| {
            archive
                .entries
                .iter()
                .find(|e| e.name.to_ascii_lowercase().ends_with(".model"))
        })
        .ok_or_else(|| bad("the package has no 3D model"))?;
    let xml_bytes = self::entry(&archive, entry)?;
    let text = String::from_utf8(xml_bytes).map_err(|_| bad("the model is not valid UTF-8"))?;
    let tags = tags(&text)?;
    let mut scale = 1.0;
    let mut objects: Vec<Object> = Vec::new();
    let mut items: Vec<(String, Option<[f64; 12]>)> = Vec::new();
    let mut total_vertices = 0usize;
    let mut total_triangles = 0usize;
    for tag in &tags {
        if tag.closing {
            continue;
        }
        match tag.name.as_str() {
            "model" => {
                if let Some(u) = tag.attr("unit") {
                    scale = unit_scale(u)?;
                }
            }
            "object" => {
                objects.push(Object {
                    id: tag.attr("id").unwrap_or("").to_string(),
                    ..Object::default()
                });
            }
            "mesh" => {
                if let Some(o) = objects.last_mut() {
                    o.has_mesh = true;
                }
            }
            "component" | "components" => {
                return Err(FormatError::unsupported(
                    "3mf",
                    "components (an object made of other objects)",
                ))
            }
            "vertex" => {
                total_vertices += 1;
                if total_vertices > limits.max_vertices {
                    return Err(bad(format!("more than {} vertices", limits.max_vertices)));
                }
                let o = objects
                    .last_mut()
                    .ok_or_else(|| bad("a vertex outside an object"))?;
                o.vertices.push([
                    parse_f64(tag, "x")?,
                    parse_f64(tag, "y")?,
                    parse_f64(tag, "z")?,
                ]);
            }
            "triangle" => {
                total_triangles += 1;
                if total_triangles > limits.max_triangles {
                    return Err(bad(format!("more than {} triangles", limits.max_triangles)));
                }
                let o = objects
                    .last_mut()
                    .ok_or_else(|| bad("a triangle outside an object"))?;
                o.triangles.push([
                    parse_index(tag, "v1")?,
                    parse_index(tag, "v2")?,
                    parse_index(tag, "v3")?,
                ]);
            }
            "item" => {
                if tag.attr("p:path").is_some()
                    || tag.attrs.iter().any(|(k, _)| k.ends_with(":path"))
                {
                    return Err(FormatError::unsupported(
                        "3mf",
                        "the production extension (objects in other files)",
                    ));
                }
                let id = tag
                    .attr("objectid")
                    .ok_or_else(|| bad("an item with no objectid"))?
                    .to_string();
                let tr = match tag.attr("transform") {
                    Some(t) => Some(parse_transform(t)?),
                    None => None,
                };
                items.push((id, tr));
            }
            _ => {}
        }
    }
    if !objects.is_empty() && objects.iter().all(|o| !o.has_mesh) {
        return Err(FormatError::unsupported("3mf", "objects without a mesh"));
    }
    let chosen: Vec<(&Object, Option<[f64; 12]>)> = if items.is_empty() {
        objects
            .iter()
            .filter(|o| o.has_mesh)
            .map(|o| (o, None))
            .collect()
    } else {
        let mut v = Vec::new();
        for (id, tr) in &items {
            let o = objects.iter().find(|o| &o.id == id).ok_or_else(|| {
                bad(format!(
                    "the item uses the object {id}, which is not in the model"
                ))
            })?;
            if !o.has_mesh {
                return Err(FormatError::unsupported(
                    "3mf",
                    format!("the object {id} has no mesh"),
                ));
            }
            v.push((o, *tr));
        }
        v
    };
    let mut mesh = Mesh::new();
    for (o, tr) in chosen {
        let base = mesh.vertices.len() as u32;
        for p in &o.vertices {
            let mut q = [p[0] * scale, p[1] * scale, p[2] * scale];
            if let Some(m) = tr {
                let (x, y, z) = (p[0], p[1], p[2]);
                q = [
                    (x * m[0] + y * m[3] + z * m[6] + m[9]) * scale,
                    (x * m[1] + y * m[4] + z * m[7] + m[10]) * scale,
                    (x * m[2] + y * m[5] + z * m[8] + m[11]) * scale,
                ];
            }
            mesh.vertices.push(Point3::from_mm(q[0], q[1], q[2])?);
        }
        for t in &o.triangles {
            if t.iter().any(|&i| i as usize >= o.vertices.len()) {
                return Err(bad(format!(
                    "a triangle of the object {} uses a vertex that does not exist",
                    o.id
                )));
            }
            mesh.triangles.push([base + t[0], base + t[1], base + t[2]]);
        }
    }
    if mesh.triangles.is_empty() {
        return Err(bad("the package has no triangles"));
    }
    Ok(mesh)
}

/// The title and the printer that a package written by `write` carries (empty when there are none).
pub fn meta(bytes: &[u8], limits: &Limits) -> Result<Meta, FormatError> {
    let archive = Archive::open(bytes, limits)?;
    let Some(entry) = archive.find(MODEL) else {
        return Err(bad("the package has no 3D model"));
    };
    let text = String::from_utf8(self::entry(&archive, entry)?)
        .map_err(|_| bad("the model is not valid UTF-8"))?;
    let mut meta = Meta::default();
    for key in ["Title", "Phoenix3dpPrinter"] {
        let open = format!("<metadata name=\"{key}\">");
        if let Some(s) = text.find(&open) {
            let from = s + open.len();
            if let Some(e) = text[from..].find("</metadata>") {
                let value = xml::unescape(&text[from..from + e]);
                if key == "Title" {
                    meta.title = value;
                } else {
                    meta.printer = value;
                }
            }
        }
    }
    Ok(meta)
}
