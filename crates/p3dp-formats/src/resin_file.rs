// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/resin_file.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The binary files of resin (mSLA) printers that this program reads, from the public descriptions of their formats and with hard limits: `.goo`, `.cbddlp` of version 2 and `.ctb` of versions 2 and 3 (version 3 NOT TESTED on real files).
//!
//! Only the header and the table of layers are read, and the run-length coding of every layer is walked (counted, never drawn) to check that it covers the layer exactly. Nothing is rendered.
//! What a reader holds to:
//!
//! * the size of the file is checked against the limit before anything else, and every offset and length of the file is checked against the size of the file before it is followed;
//! * the number of layers (at most [`MAX_LAYERS`]) and the resolution (at most [`MAX_RESOLUTION`] each way) are checked before anything is allocated, and nothing is allocated from a number of
//!   the file but the list of layers;
//! * a run of pixels is counted, not expanded: a layer whose runs cover more pixels than the layer has is refused as soon as it does, so a run of a billion pixels costs nothing;
//! * the 8-bit checksum of the layers of `.goo` and the XOR cipher of `.ctb` that the public descriptions document are applied, and a layer that does not add up is refused;
//! * a damaged file is a `FormatError`, never a panic, and the walk takes a time proportional to the size of the file.
//!
//! A `.ctb` of version 3 has the header, the table of layers and the cipher of version 2, and puts a block of settings of each layer just before its coded image, whose length is in the record of the
//! layer. That layout and the constants of the cipher are the ones of the project uv3dp (MIT licence, see the `THIRD_PARTY_NOTICES` file of this crate). The block has to be inside the
//! file and after the header; its first 0x54 bytes give the exposure and the off time of the layer, the lift, the speed of the lift and of the retract and the power of the light, each
//! kept only if it is a sensible number, and the second extension record points at the name of the machine. No file of a real slicer or printer has been tried, so version 3 is marked
//! as not tested ([`ResinFile::untested`]).
//!
//! Everything else is refused with a reason that says whether the version or the type is the problem: `.ctb` of versions 4 and up, `.cbddlp` of another version, `.photon`, `.pwmx`, `.phz`,
//! `.fdg`, `.lys` and the rest of the closed formats. The header of a file that is refused is still recognised, to say what it is.

use crate::error::FormatError;
use p3dp_core::Limits;

/// The most layers a file may have.
pub const MAX_LAYERS: usize = 20_000;
/// The largest resolution of a layer, in pixels along each side.
pub const MAX_RESOLUTION: u32 = 16_384;
/// The most times each layer is repeated in an antialiased `.cbddlp`.
pub const MAX_LEVEL_SETS: u32 = 16;
/// The largest side of a preview picture, in pixels.
pub const MAX_PREVIEW_SIDE: u32 = 4_096;

const MAX_PIXELS: u64 = (MAX_RESOLUTION as u64) * (MAX_RESOLUTION as u64);
const MAX_TEXT: usize = 32;
const HEADER_BYTES: usize = 0x70;
const TABLE_RECORD: usize = 36;
const PREVIEW_RECORD: usize = 16;
const EXT_CONFIG_MIN: usize = 0x2C;
/// The shortest and the longest block of settings that a `.ctb` of version 3 may put before the coded image of a layer.
const LAYER_BLOCK_MIN: usize = 0x54;
const LAYER_BLOCK_MAX: usize = 4_096;

const GOO_MAGIC: [u8; 8] = [0x07, 0x00, 0x00, 0x00, 0x44, 0x4C, 0x50, 0x00];
const GOO_SMALL_PREVIEW: usize = 2 * 116 * 116;
const GOO_BIG_PREVIEW: usize = 2 * 290 * 290;
const GOO_LAYER_DEFINITION: usize = 66;
const GOO_DELIMITER: [u8; 2] = [0x0D, 0x0A];
const CBDDLP_MAGIC: u32 = 0x12FD_0019;
const CTB_MAGIC: u32 = 0x12FD_0086;

/// The extensions of resin files that are read when their content is what the extension says.
pub const READ_EXTENSIONS: [&str; 3] = ["goo", "cbddlp", "ctb"];

/// The extensions of resin files that are refused for their type (the format is closed or has no public description this program may follow).
pub const REFUSED_EXTENSIONS: [&str; 12] = [
    "photon", "photons", "pwmx", "pwms", "pws", "pw0", "pwmo", "phz", "fdg", "lys", "lgs", "jxs",
];

/// The kind of file that is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResinFormat {
    /// `.goo`, the format of the Elegoo printers.
    Goo,
    /// `.cbddlp`, version 2: bilevel layers, one run in a byte, repeated once for each level of antialiasing.
    Cbddlp,
    /// `.ctb`, version 2 (and version 3, not tested): layers of 7 bits a pixel, with the run length of 1 to 4 bytes and the XOR cipher.
    Ctb,
}

impl ResinFormat {
    /// The name of the format as it is told to a person.
    pub fn name(self) -> &'static str {
        match self {
            ResinFormat::Goo => "goo",
            ResinFormat::Cbddlp => "cbddlp",
            ResinFormat::Ctb => "ctb",
        }
    }
}

/// What the table of layers says about one layer.
#[derive(Debug, Clone, PartialEq)]
pub struct ResinLayer {
    /// The height of the platform for the layer, in millimetres.
    pub z_mm: f64,
    /// How long the layer is exposed, in seconds.
    pub exposure_s: f64,
    /// How long the light stays off after the layer, in seconds (the waiting before the lift in `.goo`).
    pub light_off_s: f64,
    /// The bytes of the coded image of the layer in the file.
    pub data_bytes: u32,
    /// What the block of settings of the layer says (`.ctb` of version 3 only; `None` where the file leaves it out or says something that cannot be): the lift of the platform in
    /// millimetres, the speed of the lift and of the retract in millimetres a minute, and the power of the light (a figure of the file, as it is).
    pub lift_mm: Option<f64>,
    pub lift_speed_mm_min: Option<f64>,
    pub retract_speed_mm_min: Option<f64>,
    pub light_power: Option<f64>,
}

/// What a resin file says about the job. Every figure is what the header says, not a measure.
#[derive(Debug, Clone, PartialEq)]
pub struct ResinFile {
    pub format: ResinFormat,
    /// The version the file says it has (`V3.0` in a `.goo`, `2` in the others, `3` in a `.ctb` of version 3).
    pub version: String,
    /// The pixels of a layer along X and Y.
    pub resolution: (u32, u32),
    /// The size of the area that is exposed, in millimetres, when the header says.
    pub platform_mm: Option<(f64, f64, f64)>,
    pub layer_count: usize,
    pub layer_height_mm: f64,
    pub exposure_s: f64,
    pub bottom_exposure_s: f64,
    pub bottom_layers: u32,
    /// The time the light stays off between two layers, in seconds, when the header says it.
    pub light_off_s: Option<f64>,
    pub lift_mm: Option<f64>,
    pub lift_speed_mm_min: Option<f64>,
    /// The time the file says the print takes, in seconds.
    pub print_time_s: Option<f64>,
    /// The resin the file says the job takes, in millilitres.
    pub volume_ml: Option<f64>,
    /// How many times each layer is stored (the levels of antialiasing of a `.cbddlp`; 1 for the rest).
    pub level_sets: u32,
    /// Whether the layers are ciphered with the key of the header.
    pub encrypted: bool,
    /// The name of the printer and of the profile that the file names, cut and with only plain characters.
    pub printer: String,
    pub profile: String,
    /// The layers of the table (the first level set of a `.cbddlp`).
    pub layers: Vec<ResinLayer>,
    /// The layers (every level set counted) whose coded image was walked and covers exactly the pixels of a layer.
    pub layers_checked: usize,
    /// The layers whose 8-bit checksum was verified (`.goo` only).
    pub checksums_verified: usize,
}

impl ResinFile {
    /// Whether the file is of a kind that has NOT been checked against real files: a `.ctb` of version 3. What it says is not to be trusted.
    pub fn untested(&self) -> bool {
        self.format == ResinFormat::Ctb && self.version == "3"
    }

    /// The size of a pixel in micrometres along X and Y, when the platform and the resolution say it.
    pub fn pixel_size_um(&self) -> Option<(f64, f64)> {
        let (x, y, _) = self.platform_mm?;
        let (rx, ry) = self.resolution;
        if x > 0.0 && y > 0.0 && rx > 0 && ry > 0 {
            Some((x * 1000.0 / f64::from(rx), y * 1000.0 / f64::from(ry)))
        } else {
            None
        }
    }

    /// The height of the part: the platform position of the last layer, in millimetres.
    pub fn height_mm(&self) -> f64 {
        self.layers.last().map_or(0.0, |l| l.z_mm)
    }

    /// The least and the most exposure of a layer of the table, in seconds.
    pub fn exposure_range_s(&self) -> Option<(f64, f64)> {
        let mut it = self.layers.iter().map(|l| l.exposure_s);
        let first = it.next()?;
        Some(it.fold((first, first), |(lo, hi), e| (lo.min(e), hi.max(e))))
    }
}

fn bad(reason: impl Into<String>) -> FormatError {
    FormatError::malformed("resin file", reason)
}

/// The refusal for a version that is not read: the text starts with `version` and the kind of the refusal is told by [`refusal_kind`].
fn wrong_version(what: impl Into<String>) -> FormatError {
    FormatError::unsupported("resin file", format!("the version {}", what.into()))
}

/// The refusal for a type that is not read.
fn wrong_type(what: impl Into<String>) -> FormatError {
    FormatError::unsupported("resin file", format!("the type {}", what.into()))
}

/// Why a file was refused as unsupported: `Some("version")` or `Some("type")`, and `None` for any other error. It is the stable code of the refusal.
pub fn refusal_kind(error: &FormatError) -> Option<&'static str> {
    match error {
        FormatError::Unsupported {
            format: "resin file",
            what,
        } => {
            if what.starts_with("the version ") {
                Some("version")
            } else if what.starts_with("the type ") {
                Some("type")
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The part of `bytes` that starts at `pos` and is `len` long, or an error that names `what` when it goes past the end.
fn region<'a>(
    bytes: &'a [u8],
    pos: usize,
    len: usize,
    what: &str,
) -> Result<&'a [u8], FormatError> {
    pos.checked_add(len)
        .and_then(|end| bytes.get(pos..end))
        .ok_or_else(|| bad(format!("{what} goes past the end of the file")))
}

fn le_u32(b: &[u8], at: usize) -> u32 {
    let s = b.get(at..at + 4).unwrap_or(&[0; 4]);
    u32::from_le_bytes([s[0], s[1], s[2], s[3]])
}

fn le_f32(b: &[u8], at: usize) -> f32 {
    f32::from_bits(le_u32(b, at))
}

fn be_u32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn be_f32(b: &[u8]) -> f32 {
    f32::from_bits(be_u32(b))
}

/// A single-precision figure of the file as it was typed: rounded to six decimals, so that 0.05 is told as 0.05 and not as 0.05000000074505806.
fn clean(v: f32) -> f64 {
    (f64::from(v) * 1.0e6).round() / 1.0e6
}

/// A figure of the file that must be a finite number in a range.
fn figure(name: &str, v: f32, lo: f64, hi: f64) -> Result<f64, FormatError> {
    let x = clean(v);
    if x.is_finite() && (lo..=hi).contains(&x) {
        Ok(x)
    } else {
        Err(bad(format!("{name} is {x}, outside {lo} to {hi}")))
    }
}

/// The text of a fixed field: up to the first NUL, only plain characters, cut short.
fn text(field: &[u8]) -> String {
    field
        .iter()
        .take_while(|&&b| b != 0)
        .take(MAX_TEXT)
        .map(|&b| {
            if (0x20..0x7F).contains(&b) {
                char::from(b)
            } else {
                '?'
            }
        })
        .collect()
}

/// A reader that walks a header in order and never goes past its end.
struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        let s = region(self.bytes, self.pos, n, "the header")?;
        self.pos += n;
        Ok(s)
    }

    fn skip(&mut self, n: usize) -> Result<(), FormatError> {
        self.take(n).map(|_| ())
    }

    fn u16(&mut self) -> Result<u16, FormatError> {
        let s = self.take(2)?;
        Ok(u16::from_be_bytes([s[0], s[1]]))
    }

    fn u32(&mut self) -> Result<u32, FormatError> {
        Ok(be_u32(self.take(4)?))
    }

    fn f32(&mut self) -> Result<f32, FormatError> {
        Ok(be_f32(self.take(4)?))
    }

    fn delimiter(&mut self) -> Result<(), FormatError> {
        if self.take(2)? == GOO_DELIMITER {
            Ok(())
        } else {
            Err(bad(
                "a delimiter (0D 0A) of the header is not where it should be",
            ))
        }
    }
}

/// What the first bytes of a file say it is: a format that is read, or one that is only recognised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signature {
    Goo,
    Cbddlp,
    Ctb,
    /// The files of Anycubic (`.pwmx` and kin), which start with the word `ANYCUBIC`.
    Anycubic,
}

/// The format a file says it has by its first bytes, or `None`.
pub fn sniff(bytes: &[u8]) -> Option<Signature> {
    if bytes.get(4..12) == Some(&GOO_MAGIC[..]) {
        return Some(Signature::Goo);
    }
    if bytes.starts_with(b"ANYCUBIC") {
        return Some(Signature::Anycubic);
    }
    if bytes.len() >= 4 {
        match le_u32(bytes, 0) {
            CBDDLP_MAGIC => return Some(Signature::Cbddlp),
            CTB_MAGIC => return Some(Signature::Ctb),
            _ => {}
        }
    }
    None
}

/// Whether a file name has the extension of a resin file of this module (read or refused for its type).
pub fn is_resin_name(name: &str) -> bool {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    READ_EXTENSIONS.contains(&ext.as_str()) || REFUSED_EXTENSIONS.contains(&ext.as_str())
}

/// Reads a resin file given its name (a name with no known extension, or the content of another kind, is not what decides: the first bytes are) and its bytes.
pub fn read_named(name: &str, bytes: &[u8], limits: &Limits) -> Result<ResinFile, FormatError> {
    if bytes.len() as u64 > limits.max_file_bytes {
        return Err(FormatError::TooLarge {
            bytes: bytes.len() as u64,
            max: limits.max_file_bytes,
        });
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match sniff(bytes) {
        Some(Signature::Goo) => read_goo(bytes),
        Some(Signature::Cbddlp) => read_chitubox(bytes, ResinFormat::Cbddlp),
        Some(Signature::Ctb) => read_chitubox(bytes, ResinFormat::Ctb),
        Some(Signature::Anycubic) => Err(wrong_type(
            "of the files of Anycubic (.pwmx and kin): they have no public description that this program may follow, and are not read",
        )),
        None => {
            if REFUSED_EXTENSIONS.contains(&ext.as_str()) {
                Err(wrong_type(format!(
                    ".{ext}: the format has no public description that this program may follow, and is not read"
                )))
            } else if READ_EXTENSIONS.contains(&ext.as_str()) {
                Err(bad(format!(
                    "the start of the file is not that of a .{ext} file"
                )))
            } else {
                Err(bad("the start of the file is not that of a resin file this program knows"))
            }
        }
    }
}

/// Reads a resin file by its first bytes alone.
pub fn read(bytes: &[u8], limits: &Limits) -> Result<ResinFile, FormatError> {
    read_named("", bytes, limits)
}

/// The pixels a layer must cover, from the resolution of the file.
fn pixels_of(resolution: (u32, u32)) -> u64 {
    (u64::from(resolution.0) * u64::from(resolution.1)).min(MAX_PIXELS)
}

fn over(pixels: u64) -> FormatError {
    bad(format!(
        "the runs of a layer cover more than the {pixels} pixels that it has"
    ))
}

fn short(total: u64, pixels: u64) -> FormatError {
    bad(format!(
        "the runs of a layer cover {total} pixels, not the {pixels} that it has"
    ))
}

// ---------------------------------------------------------------------------------------------
// .goo
// ---------------------------------------------------------------------------------------------

/// Counts the pixels of a `.goo` layer: the chunks are of four kinds (all zero, a gray value, a difference with the one before, all `0xff`), and a run is up to 28 bits.
fn goo_pixels(body: &[u8], pixels: u64) -> Result<u64, FormatError> {
    let mut i = 0usize;
    let mut total = 0u64;
    let cut = || bad("a chunk of a layer is cut short");
    while let Some(&first) = body.get(i) {
        i += 1;
        let kind = first >> 6;
        let length_code = (first >> 4) & 3;
        let low = u64::from(first & 15);
        let run = if kind == 2 {
            if length_code & 1 == 1 {
                let r = *body.get(i).ok_or_else(cut)?;
                i += 1;
                u64::from(r)
            } else {
                1
            }
        } else {
            if kind == 1 {
                body.get(i).ok_or_else(cut)?;
                i += 1;
            }
            let mut r = 0u64;
            for _ in 0..length_code {
                r = (r << 8) | u64::from(*body.get(i).ok_or_else(cut)?);
                i += 1;
            }
            (r << 4) | low
        };
        total += run;
        if total > pixels {
            return Err(over(pixels));
        }
    }
    if total == pixels {
        Ok(total)
    } else {
        Err(short(total, pixels))
    }
}

fn read_goo(bytes: &[u8]) -> Result<ResinFile, FormatError> {
    let mut c = Cursor { bytes, pos: 0 };
    let version = text(c.take(4)?);
    c.skip(8)?; // the magic, already told by `sniff`
    c.skip(32 + 24 + 24)?; // the software, its version and the date
    let printer = text(c.take(32)?);
    c.skip(32)?; // the type of the printer
    let profile = text(c.take(32)?);
    c.skip(2)?; // the level of antialiasing that the slicer was set to
    c.skip(2 + 2)?; // the grey level and the blur level
    c.skip(GOO_SMALL_PREVIEW)?;
    c.delimiter()?;
    c.skip(GOO_BIG_PREVIEW)?;
    c.delimiter()?;
    let total = c.u32()? as usize;
    let rx = u32::from(c.u16()?);
    let ry = u32::from(c.u16()?);
    c.skip(2)?; // the mirrors
    let px = figure("the width of the platform", c.f32()?, 0.0, 100_000.0)?;
    let py = figure("the depth of the platform", c.f32()?, 0.0, 100_000.0)?;
    let pz = figure("the height of the platform", c.f32()?, 0.0, 100_000.0)?;
    let layer_height_mm = figure("the layer thickness", c.f32()?, 0.001, 10.0)?;
    let exposure_s = figure("the exposure", c.f32()?, 0.0, 36_000.0)?;
    c.skip(1)?; // the delay mode
    let light_off_s = figure("the turn off time", c.f32()?, 0.0, 36_000.0)?;
    c.skip(24)?; // the waiting times before and after the lift and the retract
    let bottom_exposure_s = figure("the bottom exposure", c.f32()?, 0.0, 36_000.0)?;
    let bottom_layers = c.u32()?;
    c.skip(8)?; // the lift of the bottom layers
    let lift_mm = figure("the lift distance", c.f32()?, 0.0, 10_000.0)?;
    let lift_speed = figure("the lift speed", c.f32()?, 0.0, 100_000.0)?;
    c.skip(48)?; // the retracts and the second stages
    c.skip(4)?; // the power of the light
    c.skip(1)?; // the advance mode
    let print_time = c.u32()?;
    let volume_mm3 = figure("the volume", c.f32()?, 0.0, 1.0e12)?;
    c.skip(4 + 4 + 8)?; // the weight, the price and its unit
    let content = c.u32()? as usize;
    c.skip(1 + 2)?; // the gray scale and the transition layers
    if rx == 0 || ry == 0 || rx > MAX_RESOLUTION || ry > MAX_RESOLUTION {
        return Err(bad(format!(
            "the resolution {rx} by {ry} is outside 1 to {MAX_RESOLUTION} on each side"
        )));
    }
    if total == 0 || total > MAX_LAYERS {
        return Err(bad(format!("{total} layers is outside 1 to {MAX_LAYERS}")));
    }
    if content < c.pos || content > bytes.len() {
        return Err(bad(
            "the offset of the layers is inside the header or past the end of the file",
        ));
    }
    let pixels = pixels_of((rx, ry));
    let mut pos = content;
    let mut layers = Vec::with_capacity(total);
    let mut checksums = 0usize;
    for index in 0..total {
        let what = format!("layer {}", index + 1);
        let def = region(bytes, pos, GOO_LAYER_DEFINITION, &what)?;
        if def[GOO_LAYER_DEFINITION - 2..] != GOO_DELIMITER {
            return Err(bad(format!(
                "{what}: the definition does not end with its delimiter"
            )));
        }
        let z_mm = figure(
            "the height of a layer",
            be_f32(&def[6..10]),
            -100_000.0,
            100_000.0,
        )?;
        let exposure = figure(
            "the exposure of a layer",
            be_f32(&def[10..14]),
            0.0,
            36_000.0,
        )?;
        let off = figure(
            "the off time of a layer",
            be_f32(&def[14..18]),
            0.0,
            36_000.0,
        )?;
        pos += GOO_LAYER_DEFINITION;
        let size = be_u32(region(bytes, pos, 4, &what)?) as usize;
        pos += 4;
        let data = region(bytes, pos, size, &what)?;
        if size < 2 || data[0] != 0x55 {
            return Err(bad(format!(
                "{what}: the coded image does not start with its mark (0x55) or is too short"
            )));
        }
        let body = &data[1..size - 1];
        let sum = body.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        if data[size - 1] != !sum {
            return Err(bad(format!(
                "{what}: the checksum of the coded image is wrong"
            )));
        }
        checksums += 1;
        goo_pixels(body, pixels).map_err(|e| match e {
            FormatError::Malformed { reason, .. } => bad(format!("{what}: {reason}")),
            other => other,
        })?;
        pos += size;
        if region(bytes, pos, 2, &what)? != GOO_DELIMITER {
            return Err(bad(format!(
                "{what}: the coded image does not end with its delimiter"
            )));
        }
        pos += 2;
        layers.push(ResinLayer {
            z_mm,
            exposure_s: exposure,
            light_off_s: off,
            data_bytes: size as u32,
            lift_mm: None,
            lift_speed_mm_min: None,
            retract_speed_mm_min: None,
            light_power: None,
        });
    }
    Ok(ResinFile {
        format: ResinFormat::Goo,
        version,
        resolution: (rx, ry),
        platform_mm: Some((px, py, pz)),
        layer_count: total,
        layer_height_mm,
        exposure_s,
        bottom_exposure_s,
        bottom_layers,
        light_off_s: Some(light_off_s),
        lift_mm: Some(lift_mm),
        lift_speed_mm_min: Some(lift_speed),
        print_time_s: (print_time > 0).then_some(f64::from(print_time)),
        volume_ml: (volume_mm3 > 0.0).then_some(volume_mm3 / 1000.0),
        level_sets: 1,
        encrypted: false,
        printer,
        profile,
        layers,
        layers_checked: total,
        checksums_verified: checksums,
    })
}

// ---------------------------------------------------------------------------------------------
// .cbddlp and .ctb version 2
// ---------------------------------------------------------------------------------------------

/// The XOR cipher of the layers of a `.ctb`: a key and the index of the layer give a stream of 32-bit words that are XORed with the data; the same call ciphers and deciphers.
pub fn xor_cipher(data: &[u8], key: u32, index: u32) -> Vec<u8> {
    let step = key.wrapping_mul(0x2D83_CDAC).wrapping_add(0xD8A8_3423);
    let mut word = index
        .wrapping_mul(0x1E15_30CD)
        .wrapping_add(0xEC3D_47CD)
        .wrapping_mul(step);
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(4) {
        let stream = word.to_le_bytes();
        out.extend(chunk.iter().zip(stream.iter()).map(|(a, b)| a ^ b));
        word = word.wrapping_add(step);
    }
    out
}

/// Counts the pixels of a layer of a `.cbddlp`: a byte is a bit and a run of 1 to 127.
fn rle1_pixels(data: &[u8], pixels: u64) -> Result<u64, FormatError> {
    let mut total = 0u64;
    for &b in data {
        let run = u64::from(b & 0x7F);
        if run == 0 {
            return Err(bad(
                "a run of length zero, which the format leaves undefined",
            ));
        }
        total += run;
        if total > pixels {
            return Err(over(pixels));
        }
    }
    if total == pixels {
        Ok(total)
    } else {
        Err(short(total, pixels))
    }
}

/// Counts the pixels of a layer of a `.ctb`: a byte of 7 bits of value and a flag for a run, whose length takes 1 to 4 more bytes (the most significant first).
fn rle7_pixels(data: &[u8], pixels: u64) -> Result<u64, FormatError> {
    let mut i = 0usize;
    let mut total = 0u64;
    let cut = || bad("a run of a layer is cut short");
    while let Some(&first) = data.get(i) {
        i += 1;
        let run = if first & 0x80 == 0 {
            1
        } else {
            let lead = *data.get(i).ok_or_else(cut)?;
            i += 1;
            let (more, high) = if lead & 0x80 == 0 {
                (0, lead & 0x7F)
            } else if lead & 0xC0 == 0x80 {
                (1, lead & 0x3F)
            } else if lead & 0xE0 == 0xC0 {
                (2, lead & 0x1F)
            } else if lead & 0xF0 == 0xE0 {
                (3, lead & 0x0F)
            } else {
                return Err(bad("a run length that begins with four one bits"));
            };
            let mut r = u64::from(high);
            for _ in 0..more {
                r = (r << 8) | u64::from(*data.get(i).ok_or_else(cut)?);
                i += 1;
            }
            r
        };
        total += run;
        if total > pixels {
            return Err(over(pixels));
        }
    }
    if total == pixels {
        Ok(total)
    } else {
        Err(short(total, pixels))
    }
}

/// A side of the resolution: a whole number, or the single-precision number of a whole value that the description gives.
fn side(raw: u32) -> Result<u32, FormatError> {
    if (1..=MAX_RESOLUTION).contains(&raw) {
        return Ok(raw);
    }
    let f = f32::from_bits(raw);
    if f.is_finite() && (1.0..=MAX_RESOLUTION as f32).contains(&f) && f.fract() == 0.0 {
        Ok(f as u32)
    } else {
        Err(bad(format!(
            "a side of the resolution is outside 1 to {MAX_RESOLUTION}"
        )))
    }
}

/// What a file of the family of ChiTuBox says in its header, before the version is judged (for the message of a refusal).
fn describe(bytes: &[u8]) -> String {
    if bytes.len() < HEADER_BYTES {
        return String::new();
    }
    let layers = le_u32(bytes, 0x44);
    match (side(le_u32(bytes, 0x34)), side(le_u32(bytes, 0x38))) {
        (Ok(x), Ok(y)) if layers > 0 && layers as usize <= MAX_LAYERS => {
            format!(" ({x} by {y} pixels, {layers} layer(s))")
        }
        _ => String::new(),
    }
}

/// A preview picture that the header names: where its header and its data are must be inside the file.
fn check_preview(bytes: &[u8], at: u32, which: &str) -> Result<(), FormatError> {
    if at == 0 {
        return Ok(());
    }
    let head = region(bytes, at as usize, PREVIEW_RECORD, which)?;
    let (x, y) = (le_u32(head, 0), le_u32(head, 4));
    if x == 0 || y == 0 || x > MAX_PREVIEW_SIDE || y > MAX_PREVIEW_SIDE {
        return Err(bad(format!(
            "the {which} is {x} by {y} pixels, outside 1 to {MAX_PREVIEW_SIDE}"
        )));
    }
    let len = le_u32(head, 12) as usize;
    if len as u64 > u64::from(x) * u64::from(y) * 4 {
        return Err(bad(format!(
            "the data of the {which} is longer than its pixels can be"
        )));
    }
    region(bytes, le_u32(head, 8) as usize, len, which)?;
    Ok(())
}

/// What the block of settings of a layer of a `.ctb` of version 3 says, as far as it is plausible: the exposure and the off time (a copy of what the table says, taken when it is a
/// sensible number), the lift, the speed of the lift and of the retract and the power of the light. A figure that is not a finite number in a sensible range is left out, not an error:
/// nothing is checked against a real file, and this block is the part of the layout the least is known about.
struct LayerBlock {
    exposure_s: Option<f64>,
    light_off_s: Option<f64>,
    lift_mm: Option<f64>,
    lift_speed_mm_min: Option<f64>,
    retract_speed_mm_min: Option<f64>,
    light_power: Option<f64>,
}

fn layer_block(block: &[u8]) -> LayerBlock {
    let pick = |at: usize, hi: f64| {
        let v = clean(le_f32(block, at));
        (v.is_finite() && v > 0.0 && v <= hi).then_some(v)
    };
    LayerBlock {
        exposure_s: pick(0x04, 36_000.0),
        light_off_s: pick(0x08, 36_000.0),
        lift_mm: pick(0x28, 1_000.0),
        lift_speed_mm_min: pick(0x2C, 100_000.0),
        retract_speed_mm_min: pick(0x38, 100_000.0),
        light_power: pick(0x50, 100_000.0),
    }
}

/// The name of the machine that the second extension record of a `.ctb` of version 3 points at (it holds the offset and the size of a text at 0x1C and 0x20), cut and with only plain
/// characters; empty when the record is too short, the text is not inside the file or it is longer than a name can be.
fn machine_name(bytes: &[u8], record: &[u8]) -> String {
    if record.len() < 0x24 {
        return String::new();
    }
    let (at, len) = (le_u32(record, 0x1C) as usize, le_u32(record, 0x20) as usize);
    if len == 0 || len > 256 {
        return String::new();
    }
    match region(bytes, at, len, "the name of the machine") {
        Ok(name) => text(name),
        Err(_) => String::new(),
    }
}

/// The block of settings that version 3 of `.ctb` puts just before the coded image of a layer: none, or one of a plausible length that is between the header and the image.
fn check_layer_block(data_at: usize, size: u32, what: &str) -> Result<(), FormatError> {
    if size == 0 {
        return Ok(());
    }
    let size = size as usize;
    if !(LAYER_BLOCK_MIN..=LAYER_BLOCK_MAX).contains(&size) {
        return Err(bad(format!(
            "{what}: its block of settings is {size} bytes, outside {LAYER_BLOCK_MIN} to {LAYER_BLOCK_MAX}"
        )));
    }
    match data_at.checked_sub(size) {
        Some(at) if at >= HEADER_BYTES => Ok(()),
        _ => Err(bad(format!(
            "{what}: its block of settings does not fit between the header and the coded image"
        ))),
    }
}

fn read_chitubox(bytes: &[u8], format: ResinFormat) -> Result<ResinFile, FormatError> {
    let name = format.name();
    if bytes.len() < HEADER_BYTES {
        return Err(bad("the header is cut short"));
    }
    let version = le_u32(bytes, 4);
    // version 3 is of `.ctb` only
    let version_3 = format == ResinFormat::Ctb && version == 3;
    if version != 2 && !version_3 {
        return Err(wrong_version(format!(
            "{version} of the .{name} format{}; it is not read: what is read is version 2, and version 3 of .ctb",
            describe(bytes)
        )));
    }
    let platform = (
        figure(
            "the width of the platform",
            le_f32(bytes, 8),
            0.0,
            100_000.0,
        )?,
        figure(
            "the depth of the platform",
            le_f32(bytes, 12),
            0.0,
            100_000.0,
        )?,
        figure(
            "the height of the platform",
            le_f32(bytes, 16),
            0.0,
            100_000.0,
        )?,
    );
    let layer_height_mm = figure("the layer height", le_f32(bytes, 0x20), 0.001, 10.0)?;
    let exposure_s = figure("the exposure", le_f32(bytes, 0x24), 0.0, 36_000.0)?;
    let bottom_exposure_s = figure("the bottom exposure", le_f32(bytes, 0x28), 0.0, 36_000.0)?;
    let light_off = figure("the light off time", le_f32(bytes, 0x2C), 0.0, 36_000.0)?;
    let bottom_layers = le_u32(bytes, 0x30);
    let resolution = (side(le_u32(bytes, 0x34))?, side(le_u32(bytes, 0x38))?);
    let count = le_u32(bytes, 0x44) as usize;
    if count == 0 || count > MAX_LAYERS {
        return Err(bad(format!("{count} layers is outside 1 to {MAX_LAYERS}")));
    }
    let level_sets = match format {
        ResinFormat::Cbddlp => {
            let n = le_u32(bytes, 0x5C).max(1);
            if n > MAX_LEVEL_SETS {
                return Err(bad(format!(
                    "{n} levels of antialiasing is more than the limit of {MAX_LEVEL_SETS}"
                )));
            }
            n
        }
        _ => 1,
    };
    let key = le_u32(bytes, 0x64);
    let entries = count * level_sets as usize;
    let table = region(
        bytes,
        le_u32(bytes, 0x40) as usize,
        entries * TABLE_RECORD,
        "the table of layers",
    )?;
    check_preview(bytes, le_u32(bytes, 0x3C), "large preview")?;
    check_preview(bytes, le_u32(bytes, 0x48), "small preview")?;
    // the extension records: where they are is checked, and the first one gives the lift and the resin
    let (ext_at, ext_len) = (le_u32(bytes, 0x54) as usize, le_u32(bytes, 0x58) as usize);
    let ext = if ext_at == 0 && ext_len == 0 {
        None
    } else {
        Some(region(bytes, ext_at, ext_len, "the extension record")?)
    };
    let (ext2_at, ext2_len) = (le_u32(bytes, 0x68) as usize, le_u32(bytes, 0x6C) as usize);
    let ext2 = if ext2_at != 0 || ext2_len != 0 {
        Some(region(
            bytes,
            ext2_at,
            ext2_len,
            "the second extension record",
        )?)
    } else {
        None
    };
    // only version 3 has a name of the machine in it
    let printer = match (version_3, ext2) {
        (true, Some(record)) => machine_name(bytes, record),
        _ => String::new(),
    };
    let ext = ext.filter(|e| e.len() >= EXT_CONFIG_MIN);
    let pixels = pixels_of(resolution);
    let mut layers = Vec::with_capacity(count);
    let mut stored = 0u64;
    for index in 0..entries {
        let what = format!("layer {}", index % count + 1);
        let record = &table[index * TABLE_RECORD..(index + 1) * TABLE_RECORD];
        let z_mm = figure(
            "the height of a layer",
            le_f32(record, 0),
            -100_000.0,
            100_000.0,
        )?;
        let exposure = figure("the exposure of a layer", le_f32(record, 4), 0.0, 36_000.0)?;
        let off = figure("the off time of a layer", le_f32(record, 8), 0.0, 36_000.0)?;
        let len = le_u32(record, 16) as usize;
        stored += len as u64;
        if stored > bytes.len() as u64 {
            return Err(bad(format!(
                "{what}: the coded images are together longer than the file"
            )));
        }
        let coded_at = le_u32(record, 12) as usize;
        let coded = region(bytes, coded_at, len, &what)?;
        let mut block = None;
        if version_3 {
            let size = le_u32(record, 24);
            check_layer_block(coded_at, size, &what)?;
            if size != 0 {
                // the block is the size the record says, just before the image; its first 0x54 bytes are the ones that are read
                let from = coded_at - size as usize;
                block = Some(layer_block(&bytes[from..from + LAYER_BLOCK_MIN]));
            }
        }
        // the index that the cipher takes is the one of the entry in the table
        let walked = if key != 0 {
            let plain = xor_cipher(coded, key, index as u32);
            walk(format, &plain, pixels)
        } else {
            walk(format, coded, pixels)
        };
        walked.map_err(|e| match e {
            FormatError::Malformed { reason, .. } => bad(format!("{what}: {reason}")),
            other => other,
        })?;
        if index < count {
            let b = block.as_ref();
            layers.push(ResinLayer {
                z_mm,
                // what the block says wins over the table where it says something (as the project the layout comes from does)
                exposure_s: b.and_then(|b| b.exposure_s).unwrap_or(exposure),
                light_off_s: b.and_then(|b| b.light_off_s).unwrap_or(off),
                data_bytes: len as u32,
                lift_mm: b.and_then(|b| b.lift_mm),
                lift_speed_mm_min: b.and_then(|b| b.lift_speed_mm_min),
                retract_speed_mm_min: b.and_then(|b| b.retract_speed_mm_min),
                light_power: b.and_then(|b| b.light_power),
            });
        }
    }
    let ext_f32 = |at: usize| ext.map(|e| clean(le_f32(e, at)));
    let positive = |v: Option<f64>| v.filter(|x| x.is_finite() && *x > 0.0);
    let print_time = le_u32(bytes, 0x4C);
    Ok(ResinFile {
        format,
        version: version.to_string(),
        resolution,
        platform_mm: Some(platform),
        layer_count: count,
        layer_height_mm,
        exposure_s,
        bottom_exposure_s,
        bottom_layers,
        light_off_s: Some(light_off),
        lift_mm: positive(ext_f32(8)),
        lift_speed_mm_min: positive(ext_f32(12)),
        print_time_s: (print_time > 0).then_some(f64::from(print_time)),
        volume_ml: positive(ext_f32(20)),
        level_sets,
        encrypted: key != 0,
        printer,
        profile: String::new(),
        layers,
        layers_checked: entries,
        checksums_verified: 0,
    })
}

fn walk(format: ResinFormat, data: &[u8], pixels: u64) -> Result<u64, FormatError> {
    match format {
        ResinFormat::Ctb => rle7_pixels(data, pixels),
        _ => rle1_pixels(data, pixels),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: (u32, u32) = (8, 4);
    const PIXELS: u64 = 32;

    fn limits() -> Limits {
        Limits::default()
    }

    fn put_f32(b: &mut [u8], at: usize, v: f32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn put_u32(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    // ---- goo -----------------------------------------------------------------------------------

    fn goo_layer(z: f32, body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_be_bytes()); // no pause
        out.extend_from_slice(&z.to_be_bytes()); // the pause position
        out.extend_from_slice(&z.to_be_bytes()); // the layer position
        out.extend_from_slice(&2.5f32.to_be_bytes()); // the exposure
        out.extend_from_slice(&0.5f32.to_be_bytes()); // the off time
        for _ in 0..11 {
            out.extend_from_slice(&0f32.to_be_bytes());
        }
        out.extend_from_slice(&255u16.to_be_bytes()); // the power
        out.extend_from_slice(&GOO_DELIMITER);
        assert_eq!(out.len(), GOO_LAYER_DEFINITION);
        let mut data = vec![0x55];
        data.extend_from_slice(body);
        data.push(!body.iter().fold(0u8, |a, &b| a.wrapping_add(b)));
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(&data);
        out.extend_from_slice(&GOO_DELIMITER);
        out
    }

    /// A `.goo` of a resolution of 8 by 4 whose layers are the ones given (each is the body of a coded image).
    fn goo_file(bodies: &[Vec<u8>]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"V3.0");
        b.extend_from_slice(&GOO_MAGIC);
        let mut fixed = |s: &str, n: usize| {
            let mut f = s.as_bytes().to_vec();
            f.resize(n, 0);
            b.extend_from_slice(&f);
        };
        fixed("test slicer", 32);
        fixed("1.0", 24);
        fixed("2026", 24);
        fixed("Test Printer", 32);
        fixed("Test Type", 32);
        fixed("Test Profile", 32);
        b.extend_from_slice(&4u16.to_be_bytes()); // antialiasing
        b.extend_from_slice(&0u16.to_be_bytes());
        b.extend_from_slice(&2u16.to_be_bytes());
        b.extend_from_slice(&vec![0u8; GOO_SMALL_PREVIEW]);
        b.extend_from_slice(&GOO_DELIMITER);
        b.extend_from_slice(&vec![0u8; GOO_BIG_PREVIEW]);
        b.extend_from_slice(&GOO_DELIMITER);
        b.extend_from_slice(&(bodies.len() as u32).to_be_bytes());
        b.extend_from_slice(&(SIDE.0 as u16).to_be_bytes());
        b.extend_from_slice(&(SIDE.1 as u16).to_be_bytes());
        b.extend_from_slice(&[0, 0]); // mirrors
        for v in [80.0f32, 40.0, 100.0, 0.05, 2.5] {
            b.extend_from_slice(&v.to_be_bytes());
        }
        b.push(0); // the delay mode
        b.extend_from_slice(&1.0f32.to_be_bytes()); // the turn off time
        b.extend_from_slice(&[0u8; 24]);
        b.extend_from_slice(&30.0f32.to_be_bytes()); // the bottom exposure
        b.extend_from_slice(&3u32.to_be_bytes()); // the bottom layers
        b.extend_from_slice(&[0u8; 8]);
        b.extend_from_slice(&6.0f32.to_be_bytes()); // the lift
        b.extend_from_slice(&120.0f32.to_be_bytes());
        b.extend_from_slice(&[0u8; 48]);
        b.extend_from_slice(&[0u8; 4]);
        b.push(0);
        b.extend_from_slice(&1234u32.to_be_bytes()); // the time
        b.extend_from_slice(&12_500.0f32.to_be_bytes()); // the volume in mm3
        b.extend_from_slice(&[0u8; 16]);
        let at = b.len();
        b.extend_from_slice(&0u32.to_be_bytes()); // the offset of the layers, set below
        b.extend_from_slice(&[0u8; 3]);
        let content = b.len() as u32;
        b[at..at + 4].copy_from_slice(&content.to_be_bytes());
        for (i, body) in bodies.iter().enumerate() {
            b.extend_from_slice(&goo_layer(0.05 * (i + 1) as f32, body));
        }
        b
    }

    /// A layer of 32 pixels: 8 of black (kind 0, a run of 8), 17 of white (kind 3 with one more byte: (1 << 4) | 1) and 7 more of white (kind 3, a run of 7).
    fn goo_layer_of_runs() -> Vec<u8> {
        vec![0x08, 0xD1, 0x01, 0xC7]
    }

    /// A layer of 32 pixels: a gray chunk (kind 1) of value 0x80 with a run of 8, then a difference chunk (kind 2) with a run of 24 in the next byte.
    fn goo_layer_of_gray() -> Vec<u8> {
        vec![0x48, 0x80, 0x91, 0x18]
    }

    #[test]
    fn a_goo_file_gives_its_header_and_its_layers() {
        let layer = goo_layer_of_runs();
        let file = goo_file(&[layer.clone(), layer]);
        let info = read(&file, &limits()).unwrap();
        assert_eq!(info.format, ResinFormat::Goo);
        assert_eq!((info.version.as_str(), info.resolution), ("V3.0", SIDE));
        assert_eq!((info.layer_count, info.layers.len()), (2, 2));
        assert_eq!(info.printer, "Test Printer");
        assert_eq!(info.profile, "Test Profile");
        assert!((info.layer_height_mm - 0.05).abs() < 1e-6);
        assert_eq!((info.exposure_s, info.bottom_exposure_s), (2.5, 30.0));
        assert_eq!(info.bottom_layers, 3);
        assert_eq!(
            (info.lift_mm, info.lift_speed_mm_min, info.print_time_s),
            (Some(6.0), Some(120.0), Some(1234.0))
        );
        assert_eq!(info.volume_ml, Some(12.5));
        assert_eq!((info.layers_checked, info.checksums_verified), (2, 2));
        assert!((info.height_mm() - 0.1).abs() < 1e-6);
        assert_eq!(info.exposure_range_s(), Some((2.5, 2.5)));
        let (px, py) = info.pixel_size_um().unwrap();
        assert!((px - 10_000.0).abs() < 1e-6 && (py - 10_000.0).abs() < 1e-6);
        assert!(!info.encrypted);
        // the extension does not decide: the first bytes do
        assert!(read_named("a.ctb", &file, &limits()).is_ok());
    }

    #[test]
    fn a_goo_layer_with_a_wrong_checksum_or_a_wrong_count_is_refused() {
        let file = goo_file(&[goo_layer_of_gray()]);
        assert!(read(&file, &limits()).is_ok());
        // flip one bit of the checksum
        let mut wrong = file.clone();
        let at = wrong.len() - 3;
        wrong[at] ^= 1;
        let e = read(&wrong, &limits()).unwrap_err().to_string();
        assert!(e.contains("checksum"), "{e}");
        // the runs cover 31 pixels, or 33, and not the 32 of the layer
        for body in [vec![0x48, 0x80, 0x91, 0x17], vec![0x48, 0x80, 0x91, 0x19]] {
            let e = read(&goo_file(&[body]), &limits()).unwrap_err().to_string();
            assert!(e.contains("pixels"), "{e}");
        }
        // a chunk that is cut short
        let e = read(&goo_file(&[vec![0x48]]), &limits())
            .unwrap_err()
            .to_string();
        assert!(e.contains("cut short"), "{e}");
    }

    #[test]
    fn a_goo_run_of_a_billion_pixels_is_refused_without_being_expanded() {
        // kind 0 (all zero) with three more length bytes: (0xFFFFFF << 4) | 0xF, over 268 million pixels
        let bomb = vec![0x30 | 0x0F, 0xFF, 0xFF, 0xFF];
        let started = std::time::Instant::now();
        let e = read(&goo_file(&[bomb]), &limits()).unwrap_err().to_string();
        assert!(e.contains("more than the 32 pixels"), "{e}");
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn a_goo_file_that_lies_about_its_sizes_is_refused() {
        let body = goo_layer_of_gray();
        let file = goo_file(std::slice::from_ref(&body));
        let header_end = file.len() - (GOO_LAYER_DEFINITION + 4 + 1 + body.len() + 1 + 2);
        // the number of layers is far more than there is
        let layers_at = 4 + 8 + 32 + 24 + 24 + 96 + 6 + GOO_SMALL_PREVIEW + 2 + GOO_BIG_PREVIEW + 2;
        let mut many = file.clone();
        many[layers_at..layers_at + 4].copy_from_slice(&5000u32.to_be_bytes());
        assert!(read(&many, &limits()).is_err());
        let mut none = file.clone();
        none[layers_at..layers_at + 4].copy_from_slice(&0u32.to_be_bytes());
        assert!(read(&none, &limits())
            .unwrap_err()
            .to_string()
            .contains("layers"));
        let mut huge = file.clone();
        huge[layers_at..layers_at + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(read(&huge, &limits()).is_err());
        // the resolution
        let mut wide = file.clone();
        wide[layers_at + 4..layers_at + 6].copy_from_slice(&u16::MAX.to_be_bytes());
        assert!(read(&wide, &limits())
            .unwrap_err()
            .to_string()
            .contains("resolution"));
        let mut flat = file.clone();
        flat[layers_at + 4..layers_at + 6].copy_from_slice(&0u16.to_be_bytes());
        assert!(read(&flat, &limits()).is_err());
        // the offset of the layers: inside the header, past the end
        let offset_at = header_end - 3 - 4;
        for lie in [10u32, (file.len() + 1) as u32, u32::MAX] {
            let mut bad_offset = file.clone();
            bad_offset[offset_at..offset_at + 4].copy_from_slice(&lie.to_be_bytes());
            assert!(read(&bad_offset, &limits()).is_err(), "{lie}");
        }
        // the size of the coded image of the layer
        let size_at = header_end + GOO_LAYER_DEFINITION;
        for lie in [0u32, 1, 3, 100_000, u32::MAX] {
            let mut bad_size = file.clone();
            bad_size[size_at..size_at + 4].copy_from_slice(&lie.to_be_bytes());
            assert!(read(&bad_size, &limits()).is_err(), "{lie}");
        }
        // the delimiters and the mark
        for at in [
            header_end + GOO_LAYER_DEFINITION - 1,
            file.len() - 1,
            size_at + 4,
        ] {
            let mut broken = file.clone();
            broken[at] ^= 0xFF;
            assert!(read(&broken, &limits()).is_err(), "{at}");
        }
    }

    #[test]
    fn a_goo_file_cut_at_any_length_is_an_error_never_a_panic() {
        let body = goo_layer_of_gray();
        let file = goo_file(&[body.clone(), body]);
        for n in (0..file.len()).step_by(97) {
            assert!(read(&file[..n], &limits()).is_err(), "{n}");
        }
        for n in file.len() - 130..file.len() {
            assert!(read(&file[..n], &limits()).is_err(), "{n}");
        }
        let tiny = Limits {
            max_file_bytes: 100,
            ..Limits::default()
        };
        assert!(matches!(
            read(&file, &tiny),
            Err(FormatError::TooLarge { .. })
        ));
    }

    // ---- cbddlp and ctb ------------------------------------------------------------------------

    struct Parts {
        magic: u32,
        version: u32,
        levels: u32,
        key: u32,
        layers: Vec<Vec<u8>>,
    }

    /// A file of the family of ChiTuBox: the header, the extension record, the table and the coded images, with no preview.
    fn chitubox(parts: &Parts) -> Vec<u8> {
        chitubox_with_blocks(parts, 0)
    }

    /// The same file with a block of `block` bytes before the coded image of every layer, as version 3 of `.ctb` has.
    fn chitubox_with_blocks(parts: &Parts, block: usize) -> Vec<u8> {
        let entries = parts.layers.len();
        let count = entries / parts.levels.max(1) as usize;
        let table_at = HEADER_BYTES + 60;
        let data_at = table_at + entries * TABLE_RECORD;
        let mut b = vec![0u8; data_at];
        put_u32(&mut b, 0, parts.magic);
        put_u32(&mut b, 4, parts.version);
        for (i, v) in [80.0f32, 40.0, 100.0].iter().enumerate() {
            put_f32(&mut b, 8 + 4 * i, *v);
        }
        put_f32(&mut b, 0x1C, 1.0);
        put_f32(&mut b, 0x20, 0.05);
        put_f32(&mut b, 0x24, 2.0);
        put_f32(&mut b, 0x28, 30.0);
        put_f32(&mut b, 0x2C, 1.5);
        put_u32(&mut b, 0x30, 4);
        put_u32(&mut b, 0x34, SIDE.0);
        put_u32(&mut b, 0x38, SIDE.1);
        put_u32(&mut b, 0x40, table_at as u32);
        put_u32(&mut b, 0x44, count as u32);
        put_u32(&mut b, 0x4C, 600);
        put_u32(&mut b, 0x54, HEADER_BYTES as u32);
        put_u32(&mut b, 0x58, 60);
        put_u32(&mut b, 0x5C, parts.levels);
        put_u32(&mut b, 0x64, parts.key);
        put_f32(&mut b, HEADER_BYTES + 8, 5.0); // the lift
        put_f32(&mut b, HEADER_BYTES + 12, 90.0);
        put_f32(&mut b, HEADER_BYTES + 20, 1.75); // the resin in millilitres
        let mut at = data_at;
        for (i, layer) in parts.layers.iter().enumerate() {
            let coded = if parts.key != 0 {
                xor_cipher(layer, parts.key, i as u32)
            } else {
                layer.clone()
            };
            let record = table_at + i * TABLE_RECORD;
            b.resize(at + block, 0);
            at += block;
            put_u32(&mut b, record + 24, block as u32);
            put_f32(&mut b, record, 0.05 * ((i % count) + 1) as f32);
            put_f32(&mut b, record + 4, 2.0);
            put_f32(&mut b, record + 8, 1.5);
            put_u32(&mut b, record + 12, at as u32);
            put_u32(&mut b, record + 16, coded.len() as u32);
            b.extend_from_slice(&coded);
            at += coded.len();
        }
        b
    }

    fn plain(magic: u32, layers: Vec<Vec<u8>>) -> Vec<u8> {
        chitubox(&Parts {
            magic,
            version: 2,
            levels: 1,
            key: 0,
            layers,
        })
    }

    /// 32 pixels in the coding of a `.cbddlp`: 8 of white, then 24 of black.
    fn rle1_layer() -> Vec<u8> {
        vec![0x80 | 8, 24]
    }

    /// 32 pixels in the coding of a `.ctb`: a single pixel of 127, a run of 7 of 127 (flag, length), then a run of 24 of 0.
    fn rle7_layer() -> Vec<u8> {
        vec![0x7F, 0xFF, 0x07, 0x80, 24]
    }

    #[test]
    fn a_cbddlp_version_2_gives_its_header_and_its_layers() {
        let file = plain(CBDDLP_MAGIC, vec![rle1_layer(), rle1_layer()]);
        let info = read(&file, &limits()).unwrap();
        assert_eq!(info.format, ResinFormat::Cbddlp);
        assert_eq!((info.version.as_str(), info.resolution), ("2", SIDE));
        assert_eq!(
            (info.layer_count, info.layers.len(), info.level_sets),
            (2, 2, 1)
        );
        assert!((info.layer_height_mm - 0.05).abs() < 1e-6);
        assert_eq!((info.exposure_s, info.bottom_exposure_s), (2.0, 30.0));
        assert_eq!(info.bottom_layers, 4);
        assert_eq!(info.light_off_s, Some(1.5));
        assert_eq!(
            (info.lift_mm, info.lift_speed_mm_min, info.volume_ml),
            (Some(5.0), Some(90.0), Some(1.75))
        );
        assert_eq!(info.print_time_s, Some(600.0));
        assert_eq!((info.layers_checked, info.checksums_verified), (2, 0));
        assert!(!info.encrypted);
        assert_eq!(info.platform_mm, Some((80.0, 40.0, 100.0)));
    }

    #[test]
    fn an_antialiased_cbddlp_repeats_its_layers_for_each_level_and_every_one_is_checked() {
        let layers = vec![rle1_layer(); 6];
        let file = chitubox(&Parts {
            magic: CBDDLP_MAGIC,
            version: 2,
            levels: 3,
            key: 0,
            layers: layers.clone(),
        });
        let info = read(&file, &limits()).unwrap();
        assert_eq!(
            (info.layer_count, info.level_sets, info.layers_checked),
            (2, 3, 6)
        );
        // a layer of the last level set that does not add up is refused, and names its layer
        let mut broken = layers;
        broken[5] = vec![0x80 | 9, 24];
        let file = chitubox(&Parts {
            magic: CBDDLP_MAGIC,
            version: 2,
            levels: 3,
            key: 0,
            layers: broken,
        });
        let e = read(&file, &limits()).unwrap_err().to_string();
        assert!(e.contains("layer 2") && e.contains("more than"), "{e}");
        // too many levels
        let mut many = plain(CBDDLP_MAGIC, vec![rle1_layer()]);
        put_u32(&mut many, 0x5C, 17);
        assert!(read(&many, &limits()).is_err());
    }

    #[test]
    fn a_ctb_version_2_is_read_plain_and_with_its_xor_cipher() {
        let plain_file = plain(CTB_MAGIC, vec![rle7_layer(), rle7_layer()]);
        let info = read(&plain_file, &limits()).unwrap();
        assert_eq!(info.format, ResinFormat::Ctb);
        assert!(!info.encrypted);
        assert_eq!((info.layer_count, info.layers_checked), (2, 2));
        let key = 0x1234_5678;
        let file = chitubox(&Parts {
            magic: CTB_MAGIC,
            version: 2,
            levels: 1,
            key,
            layers: vec![rle7_layer(), rle7_layer(), rle7_layer()],
        });
        let info = read(&file, &limits()).unwrap();
        assert!(info.encrypted);
        assert_eq!((info.layer_count, info.layers_checked), (3, 3));
        // the ciphered data is not the plain data, and a wrong key does not give a layer
        let mut wrong = file.clone();
        put_u32(&mut wrong, 0x64, key ^ 1);
        assert!(read(&wrong, &limits()).is_err());
    }

    #[test]
    fn the_xor_cipher_is_its_own_inverse_and_follows_the_stream_of_the_description() {
        let data: Vec<u8> = (0..23u8).collect();
        for (key, index) in [(1u32, 0u32), (0xDEAD_BEEF, 7), (u32::MAX, u32::MAX)] {
            let once = xor_cipher(&data, key, index);
            assert_ne!(once, data);
            assert_eq!(xor_cipher(&once, key, index), data);
        }
        // the words of the stream differ by the step: c = key * 0x2D83CDAC + 0xD8A83423
        let zeros = [0u8; 12];
        let stream = xor_cipher(&zeros, 3, 5);
        let word =
            |i: usize| u32::from_le_bytes([stream[i], stream[i + 1], stream[i + 2], stream[i + 3]]);
        let step = 3u32.wrapping_mul(0x2D83_CDAC).wrapping_add(0xD8A8_3423);
        assert_eq!(word(4).wrapping_sub(word(0)), step);
        assert_eq!(word(8).wrapping_sub(word(4)), step);
        let first = 5u32
            .wrapping_mul(0x1E15_30CD)
            .wrapping_add(0xEC3D_47CD)
            .wrapping_mul(step);
        assert_eq!(word(0), first);
        // a cut in the middle of a word keeps the bytes it has
        assert_eq!(xor_cipher(&zeros[..6], 3, 5), stream[..6].to_vec());
        assert!(xor_cipher(&[], 3, 5).is_empty());
        // the known values of the test of the key stream of uv3dp (MIT): seed 0xDCBE9950, layer 20
        let known = xor_cipher(&[0u8; 8], 0xDCBE_9950, 20);
        assert_eq!(known[..4], 0xA2BB_7353u32.to_le_bytes());
        assert_eq!(
            known[4..],
            0xA2BB_7353u32.wrapping_add(0x4D6C_45E3).to_le_bytes()
        );
    }

    #[test]
    fn a_ctb_run_of_two_hundred_million_pixels_is_refused_without_being_expanded() {
        // a run of the value 127 whose length takes four bytes (1110 prefix): 0x0FFFFFFF pixels
        let bomb = vec![0xFF, 0xEF, 0xFF, 0xFF, 0xFF];
        let started = std::time::Instant::now();
        let e = read(&plain(CTB_MAGIC, vec![bomb]), &limits())
            .unwrap_err()
            .to_string();
        assert!(e.contains("more than the 32 pixels"), "{e}");
        // a run length that begins with four one bits, and one that is cut short
        for body in [vec![0xFF, 0xF0], vec![0xFF], vec![0xFF, 0xC0, 0x01]] {
            assert!(read(&plain(CTB_MAGIC, vec![body]), &limits()).is_err());
        }
        // a cbddlp run of zero is undefined
        assert!(read(&plain(CBDDLP_MAGIC, vec![vec![0x80, 0x20]]), &limits()).is_err());
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn a_chitubox_file_that_lies_about_its_offsets_and_counts_is_refused() {
        let file = plain(CTB_MAGIC, vec![rle7_layer(), rle7_layer()]);
        let table_at = HEADER_BYTES + 60;
        let cases = [
            (0x40, u32::MAX),                 // the table is past the end
            (0x40, (file.len() - 10) as u32), // the table does not fit
            (0x44, 0),                        // no layers
            (0x44, 100_000),                  // more layers than the limit
            (0x44, u32::MAX),
            (0x34, 0), // no pixels
            (0x34, 100_000),
            (0x38, u32::MAX),
            (0x54, u32::MAX), // the extension record is past the end
            (0x58, u32::MAX),
            (0x68, u32::MAX), // the second extension record is past the end
            (0x6C, u32::MAX),
            (0x3C, 10), // a preview whose header is not inside the file
            (0x48, u32::MAX),
            (table_at + 12, u32::MAX), // the data of a layer starts past the end
            (table_at + 16, u32::MAX), // and has a length that does not fit
            (table_at + 16, 0),        // or none
            (table_at + TABLE_RECORD + 12, 0), // the data of the second layer is the header
        ];
        for (at, lie) in cases {
            let mut broken = file.clone();
            put_u32(&mut broken, at, lie);
            assert!(read(&broken, &limits()).is_err(), "{at:#x} {lie}");
        }
        // two layers that point at the same data are together no longer than the file, but three of them are not
        let mut shared = plain(CTB_MAGIC, vec![rle7_layer(), rle7_layer(), rle7_layer()]);
        let first = le_u32(&shared, table_at + 12);
        for i in 1..3 {
            put_u32(&mut shared, table_at + i * TABLE_RECORD + 12, first);
        }
        assert!(read(&shared, &limits()).is_ok());
        let mut many_entries = shared.clone();
        for i in 0..3 {
            put_u32(
                &mut many_entries,
                table_at + i * TABLE_RECORD + 16,
                (shared.len() / 2) as u32,
            );
            put_u32(&mut many_entries, table_at + i * TABLE_RECORD + 12, 0);
        }
        assert!(read(&many_entries, &limits()).is_err());
        // a figure that is not a number
        let mut nan = file.clone();
        put_f32(&mut nan, 0x20, f32::NAN);
        assert!(read(&nan, &limits()).is_err());
        let mut far = file.clone();
        put_f32(&mut far, 0x24, 1.0e9);
        assert!(read(&far, &limits()).is_err());
    }

    #[test]
    fn a_resolution_given_as_a_whole_floating_point_number_is_read() {
        let mut file = plain(CTB_MAGIC, vec![rle7_layer()]);
        put_f32(&mut file, 0x34, 8.0);
        put_f32(&mut file, 0x38, 4.0);
        assert_eq!(read(&file, &limits()).unwrap().resolution, SIDE);
        put_f32(&mut file, 0x34, 8.5);
        assert!(read(&file, &limits()).is_err());
        put_f32(&mut file, 0x34, f32::INFINITY);
        assert!(read(&file, &limits()).is_err());
    }

    #[test]
    fn a_chitubox_file_cut_at_any_length_is_an_error_never_a_panic() {
        let file = plain(CTB_MAGIC, vec![rle7_layer(), rle7_layer()]);
        for n in 0..file.len() {
            assert!(read(&file[..n], &limits()).is_err(), "{n}");
        }
        let file = plain(CBDDLP_MAGIC, vec![rle1_layer()]);
        for n in 0..file.len() {
            assert!(read(&file[..n], &limits()).is_err(), "{n}");
        }
    }

    // ---- ctb version 3, from files made here: no real file has been tried --------------------------

    fn version_3(key: u32, layers: Vec<Vec<u8>>) -> Vec<u8> {
        chitubox_with_blocks(
            &Parts {
                magic: CTB_MAGIC,
                version: 3,
                levels: 1,
                key,
                layers,
            },
            LAYER_BLOCK_MIN,
        )
    }

    #[test]
    fn a_ctb_version_3_is_read_plain_and_ciphered_and_marked_untested() {
        for key in [0u32, 0x1234_5678] {
            let file = version_3(key, vec![rle7_layer(), rle7_layer()]);
            let info = read(&file, &limits()).unwrap();
            assert_eq!(
                (info.format, info.version.as_str()),
                (ResinFormat::Ctb, "3")
            );
            assert!(info.untested());
            assert_eq!(info.encrypted, key != 0);
            assert_eq!((info.layer_count, info.layers_checked), (2, 2));
        }
        let two = read(&plain(CTB_MAGIC, vec![rle7_layer()]), &limits()).unwrap();
        assert!(!two.untested());
        // a wrong key does not give a layer
        let mut wrong = version_3(0x1234_5678, vec![rle7_layer()]);
        put_u32(&mut wrong, 0x64, 0x1234_5679);
        assert!(read(&wrong, &limits()).is_err());
        // layers that do not add up are damage, and name the layer
        let e = read(&version_3(7, vec![rle7_layer(), vec![0x7F]]), &limits()).unwrap_err();
        assert_eq!(refusal_kind(&e), None, "{e}");
        assert!(e.to_string().contains("layer 2"), "{e}");
    }

    #[test]
    fn a_ctb_version_3_gives_the_settings_of_each_layer_and_the_name_of_the_machine() {
        let mut file = version_3(0x1234_5678, vec![rle7_layer(), rle7_layer()]);
        let table_at = HEADER_BYTES + 60;
        // the block of each layer is just before its image: a different lift for each
        for i in 0..2usize {
            let coded_at = le_u32(&file, table_at + i * TABLE_RECORD + 12) as usize;
            let at = coded_at - LAYER_BLOCK_MIN;
            put_f32(&mut file, at + 0x04, 3.5 + i as f32); // the exposure of the layer
            put_f32(&mut file, at + 0x28, 6.0 + i as f32); // the lift
            put_f32(&mut file, at + 0x2C, 120.0); // the speed of the lift
            put_f32(&mut file, at + 0x38, 150.0); // the speed of the retract
            put_f32(&mut file, at + 0x50, 255.0); // the power of the light
        }
        // the second extension record, at the end of the file, and the name it points at
        let name = b"Test Machine";
        let record_at = file.len();
        let mut record = vec![0u8; 0x4C];
        put_u32(&mut record, 0x1C, (record_at + 0x4C) as u32);
        put_u32(&mut record, 0x20, name.len() as u32);
        file.extend_from_slice(&record);
        file.extend_from_slice(name);
        put_u32(&mut file, 0x68, record_at as u32);
        put_u32(&mut file, 0x6C, 0x4C);
        let info = read(&file, &limits()).unwrap();
        assert_eq!(info.printer, "Test Machine");
        assert_eq!(info.layers[0].exposure_s, 3.5);
        assert_eq!(info.layers[1].exposure_s, 4.5);
        assert_eq!(info.layers[0].lift_mm, Some(6.0));
        assert_eq!(info.layers[1].lift_mm, Some(7.0));
        assert_eq!(info.layers[1].lift_speed_mm_min, Some(120.0));
        assert_eq!(info.layers[1].retract_speed_mm_min, Some(150.0));
        assert_eq!(info.layers[1].light_power, Some(255.0));
        // what the block does not say stays what the table says, and a number that cannot be is left out
        let plain = read(&version_3(0, vec![rle7_layer()]), &limits()).unwrap();
        assert_eq!(
            (plain.layers[0].exposure_s, plain.layers[0].lift_mm),
            (2.0, None)
        );
        assert_eq!(plain.printer, "");
        let coded_at = le_u32(&file, table_at + 12) as usize;
        put_f32(&mut file, coded_at - LAYER_BLOCK_MIN + 0x28, f32::NAN);
        put_f32(&mut file, coded_at - LAYER_BLOCK_MIN + 0x2C, -5.0);
        let odd = read(&file, &limits()).unwrap();
        assert_eq!(
            (odd.layers[0].lift_mm, odd.layers[0].lift_speed_mm_min),
            (None, None)
        );
        // a name that is outside the file is no name, not an error; a version 2 has none
        put_u32(&mut file, record_at + 0x1C, u32::MAX);
        assert_eq!(read(&file, &limits()).unwrap().printer, "");
        let two = plain_v2_with_record();
        assert_eq!(read(&two, &limits()).unwrap().printer, "");
    }

    /// A version 2 file whose second extension record points at a name: version 2 does not read it.
    fn plain_v2_with_record() -> Vec<u8> {
        let mut file = plain(CTB_MAGIC, vec![rle7_layer()]);
        let record_at = file.len();
        let mut record = vec![0u8; 0x4C];
        put_u32(&mut record, 0x1C, (record_at + 0x4C) as u32);
        put_u32(&mut record, 0x20, 4);
        file.extend_from_slice(&record);
        file.extend_from_slice(b"Name");
        put_u32(&mut file, 0x68, record_at as u32);
        put_u32(&mut file, 0x6C, 0x4C);
        file
    }

    #[test]
    fn a_damaged_ctb_version_3_is_an_error_never_a_panic() {
        let file = version_3(0x1234_5678, vec![rle7_layer(), rle7_layer()]);
        for n in 0..file.len() {
            assert!(read(&file[..n], &limits()).is_err(), "{n}");
        }
        // the length of the block of settings of a layer: too short, too long, or longer than what is before the image
        let size_at = HEADER_BYTES + 60 + 24;
        for lie in [1u32, 0x53, 1_000, 4_097, u32::MAX] {
            let mut broken = file.clone();
            put_u32(&mut broken, size_at, lie);
            let e = read(&broken, &limits()).unwrap_err().to_string();
            assert!(e.contains("block of settings"), "{lie}: {e}");
        }
        // every word of the file replaced by hostile numbers: read or refused, and nothing else
        for at in (0..file.len() - 3).step_by(2) {
            for lie in [0u32, 1, 0x7FFF_FFFF, 0x8000_0000, u32::MAX] {
                let mut broken = file.clone();
                put_u32(&mut broken, at, lie);
                if let Ok(info) = read(&broken, &limits()) {
                    assert!(info.layers.len() <= MAX_LAYERS, "{at} {lie}");
                }
            }
        }
    }

    // ---- what is refused -------------------------------------------------------------------------

    #[test]
    fn the_versions_and_types_that_are_not_read_are_refused_with_a_stable_kind() {
        for version in [0u32, 1, 4, 5, 99] {
            for magic in [CTB_MAGIC, CBDDLP_MAGIC] {
                let mut file = plain(magic, vec![rle7_layer()]);
                put_u32(&mut file, 4, version);
                let e = read(&file, &limits()).unwrap_err();
                assert_eq!(refusal_kind(&e), Some("version"), "{version} {e}");
                assert!(e.to_string().contains(&format!("version {version}")), "{e}");
            }
        }
        // version 3 is of `.ctb` only
        let mut cb3 = plain(CBDDLP_MAGIC, vec![rle1_layer()]);
        put_u32(&mut cb3, 4, 3);
        assert_eq!(
            refusal_kind(&read(&cb3, &limits()).unwrap_err()),
            Some("version")
        );
        // the header of a version that is refused still says what the file is
        let mut v4 = plain(CTB_MAGIC, vec![rle7_layer()]);
        put_u32(&mut v4, 4, 4);
        let e = read(&v4, &limits()).unwrap_err().to_string();
        assert!(e.contains("8 by 4 pixels, 1 layer(s)"), "{e}");
        // a type with no public description
        let anycubic = [b"ANYCUBIC".as_slice(), &[0u8; 100]].concat();
        let e = read(&anycubic, &limits()).unwrap_err();
        assert_eq!(refusal_kind(&e), Some("type"), "{e}");
        for ext in REFUSED_EXTENSIONS {
            let e = read_named(
                &format!("part.{}", ext.to_uppercase()),
                &[1, 2, 3, 4, 5, 6, 7, 8],
                &limits(),
            )
            .unwrap_err();
            assert_eq!(refusal_kind(&e), Some("type"), "{ext}: {e}");
        }
        // a name that says it is read and a content that is not, or nothing known: damaged, not unsupported
        for name in ["a.goo", "a.ctb", "a.cbddlp", "a", "a.stl"] {
            let e = read_named(name, &[0u8; 64], &limits()).unwrap_err();
            assert_eq!(refusal_kind(&e), None, "{name}: {e}");
            assert!(matches!(e, FormatError::Malformed { .. }), "{name}");
        }
        assert!(read_named("a.goo", &[], &limits()).is_err());
        assert!(is_resin_name("A.GOO") && is_resin_name("x.fdg") && !is_resin_name("x.sl1"));
        assert_eq!(
            sniff(&goo_file(&[goo_layer_of_gray()])),
            Some(Signature::Goo)
        );
        assert_eq!(sniff(b"short"), None);
    }

    #[test]
    fn the_numbers_of_the_limits_are_the_ones_the_documents_state() {
        assert_eq!(MAX_LAYERS, 20_000);
        assert_eq!(MAX_RESOLUTION, 16_384);
        assert_eq!(PIXELS, u64::from(SIDE.0) * u64::from(SIDE.1));
        assert_eq!(pixels_of((16_384, 16_384)), MAX_PIXELS);
    }
}
