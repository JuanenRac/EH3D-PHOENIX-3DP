// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/bgcode_gcode.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The G-code of a binary G-code file, unpacked to text.
//!
//! The blocks of G-code of a `.bgcode` file are stored with one of four compressions (none, deflate, and two sizes of heatshrink) and, on top of that, with one of three encodings of the
//! text (plain, MeatPack and MeatPack that keeps the comments). This module undoes both, block by block, and gives back the text of the program, so the checks that judge a plain G-code
//! file (temperatures, speeds, moves, filament) can judge a binary one too. Nothing is written and nothing is run.
//!
//! The decoders follow the public descriptions of the formats: heatshrink is a stream of bits, the most significant first, where a bit 1 is followed by a whole byte and a bit 0 by the
//! distance back (the size of the window) and the length (the size of the look-ahead), both stored less one; MeatPack packs two characters of a small table in one byte, the first in
//! the low half, a half of `0xF` meaning that the character itself follows as a whole byte, and two bytes of `0xFF` followed by a byte are a command (packing on or off, no spaces).
//! They were tried on streams made by the tests of this repository following those descriptions, and not on a file written by another program unless a person runs the tests that read a
//! private folder; a stream that does not follow them is refused with the reason, never decoded halfway.
//!
//! Limits: the text of all the blocks together is never larger than `max_inflated_bytes` of the limits, a block must unpack to exactly the size its header says, and a block with a wrong
//! checksum is not trusted.

use crate::bgcode::{read_header, BlockKind, Checksum, Compression};
use crate::error::FormatError;
use crate::inflate::inflate;
use p3dp_core::Limits;

fn bad(reason: impl Into<String>) -> FormatError {
    FormatError::malformed("bgcode", reason)
}

struct BitReader<'a> {
    data: &'a [u8],
    bit: usize,
}

impl BitReader<'_> {
    fn left(&self) -> usize {
        self.data.len() * 8 - self.bit
    }

    /// The next `n` bits (at most 32), the most significant first, or `None` when fewer are left.
    fn take(&mut self, n: u32) -> Option<u32> {
        if self.left() < n as usize {
            return None;
        }
        let mut v = 0u32;
        for _ in 0..n {
            let byte = self.data[self.bit / 8];
            let b = (byte >> (7 - (self.bit % 8))) & 1;
            v = (v << 1) | u32::from(b);
            self.bit += 1;
        }
        Some(v)
    }
}

/// Unpacks a heatshrink stream with a window of `window_bits` and a look-ahead of `lookahead_bits`, to exactly `expected` bytes.
pub fn heatshrink_decode(
    data: &[u8],
    window_bits: u32,
    lookahead_bits: u32,
    expected: usize,
) -> Result<Vec<u8>, String> {
    let mut bits = BitReader { data, bit: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(expected.min(1 << 20));
    while out.len() < expected {
        let Some(tag) = bits.take(1) else { break };
        if tag == 1 {
            let Some(byte) = bits.take(8) else { break };
            out.push(byte as u8);
        } else {
            let (Some(index), Some(count)) = (bits.take(window_bits), bits.take(lookahead_bits))
            else {
                break;
            };
            let back = index as usize + 1;
            let count = count as usize + 1;
            if back > out.len() {
                return Err(format!(
                    "a back reference of {back} bytes points before the start of the data"
                ));
            }
            if out.len() + count > expected {
                return Err(format!(
                    "the data unpacks to more than the {expected} bytes the header says"
                ));
            }
            for _ in 0..count {
                let byte = out[out.len() - back];
                out.push(byte);
            }
        }
    }
    if out.len() != expected {
        return Err(format!(
            "the data unpacks to {} bytes and the header says {expected}",
            out.len()
        ));
    }
    if bits.left() >= 8 {
        return Err("there is data after the end of the packed text".to_string());
    }
    Ok(out)
}

fn meatpack_char(nibble: u8, no_spaces: bool) -> u8 {
    match nibble {
        0..=9 => b'0' + nibble,
        10 => b'.',
        11 => {
            if no_spaces {
                b'E'
            } else {
                b' '
            }
        }
        12 => b'\n',
        13 => b'G',
        _ => b'X',
    }
}

/// Unpacks MeatPack text. The output is never larger than `max_out`.
pub fn meatpack_decode(data: &[u8], max_out: usize) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    let mut packing = false;
    let mut no_spaces = false;
    let mut i = 0usize;
    while i < data.len() {
        let b = data[i];
        i += 1;
        if b == 0xFF && data.get(i) == Some(&0xFF) {
            let Some(&command) = data.get(i + 1) else {
                return Err("a command is cut short".to_string());
            };
            i += 2;
            match command {
                251 => packing = true,
                250 => packing = false,
                253 => packing = !packing,
                249 => {
                    packing = false;
                    no_spaces = false;
                }
                248 => {}
                247 => no_spaces = true,
                246 => no_spaces = false,
                other => return Err(format!("the command {other} is not known")),
            }
            continue;
        }
        let mut chars = [b, 0];
        let mut count = 1;
        if packing {
            let mut pair = [0u8; 2];
            for (slot, nibble) in pair.iter_mut().zip([b & 0x0F, b >> 4]) {
                *slot = if nibble == 0x0F {
                    let Some(&literal) = data.get(i) else {
                        return Err("a whole character is missing at the end".to_string());
                    };
                    i += 1;
                    literal
                } else {
                    meatpack_char(nibble, no_spaces)
                };
            }
            chars = pair;
            count = 2;
        }
        if out.len() + count > max_out {
            return Err(format!(
                "the text is larger than the limit of {max_out} bytes"
            ));
        }
        out.extend_from_slice(&chars[..count]);
    }
    Ok(out)
}

fn u16_at(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?))
}

/// Skips the two bytes of a zlib wrapper when the data starts with one (a method 8 and a header that is a multiple of 31).
fn without_zlib_header(data: &[u8]) -> &[u8] {
    match data {
        [cmf, flg, rest @ ..]
            if cmf & 0x0F == 8 && ((u16::from(*cmf) << 8) | u16::from(*flg)).is_multiple_of(31) =>
        {
            rest
        }
        _ => data,
    }
}

/// The text of the G-code of a binary G-code file: every block of G-code unpacked and joined in the order of the file.
pub fn read_gcode(bytes: &[u8], limits: &Limits) -> Result<String, FormatError> {
    let header = read_header(bytes, limits)?;
    if header.checksum == Checksum::Crc32 && !header.all_checksums_ok() {
        return Err(bad(
            "a checksum is wrong, so the G-code of this file is not trusted",
        ));
    }
    let cap = usize::try_from(limits.max_inflated_bytes).unwrap_or(usize::MAX);
    let mut out: Vec<u8> = Vec::new();
    let mut found = false;
    for block in header.blocks.iter().filter(|b| b.kind == BlockKind::GCode) {
        found = true;
        let header_len = if block.compression == Compression::None {
            8
        } else {
            12
        };
        let encoding = u16_at(bytes, block.offset + header_len)
            .ok_or_else(|| bad("a block of G-code is cut short"))?;
        let start = block.offset + header_len + 2;
        let data = bytes
            .get(start..start + block.stored_bytes as usize)
            .ok_or_else(|| bad("a block of G-code runs past the end of the file"))?;
        let unpacked = block.unpacked_bytes as usize;
        let remaining = cap - out.len();
        if unpacked > remaining {
            return Err(bad(format!(
                "the G-code is larger than the limit of {cap} bytes"
            )));
        }
        let raw = match block.compression {
            Compression::None => data.to_vec(),
            Compression::Deflate => inflate(without_zlib_header(data), unpacked)
                .map_err(|e| bad(format!("deflate: {e}")))?,
            Compression::Heatshrink11 => heatshrink_decode(data, 11, 4, unpacked)
                .map_err(|e| bad(format!("heatshrink: {e}")))?,
            Compression::Heatshrink12 => heatshrink_decode(data, 12, 4, unpacked)
                .map_err(|e| bad(format!("heatshrink: {e}")))?,
            Compression::Unknown(c) => {
                return Err(FormatError::unsupported(
                    "bgcode",
                    format!("compression {c}"),
                ))
            }
        };
        if raw.len() != unpacked {
            return Err(bad(format!(
                "a block unpacks to {} bytes and its header says {unpacked}",
                raw.len()
            )));
        }
        match encoding {
            0 => out.extend_from_slice(&raw),
            1 | 2 => {
                let text =
                    meatpack_decode(&raw, remaining).map_err(|e| bad(format!("meatpack: {e}")))?;
                out.extend_from_slice(&text);
            }
            other => {
                return Err(FormatError::unsupported(
                    "bgcode",
                    format!("G-code encoding {other}"),
                ))
            }
        }
    }
    if !found {
        return Err(bad("the file has no block of G-code"));
    }
    String::from_utf8(out).map_err(|_| bad("the G-code is not UTF-8 text"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bgcode::tests::{block, file};

    const PROGRAM: &str = "G28\nG1 X10.5 Y20 E0.5 F1800\nM104 S200\n";

    struct BitWriter {
        bytes: Vec<u8>,
        bit: usize,
    }

    impl BitWriter {
        fn new() -> BitWriter {
            BitWriter {
                bytes: Vec::new(),
                bit: 0,
            }
        }

        fn put(&mut self, value: u32, n: u32) {
            for k in (0..n).rev() {
                if self.bit.is_multiple_of(8) {
                    self.bytes.push(0);
                }
                let last = self.bytes.len() - 1;
                self.bytes[last] |= (((value >> k) & 1) as u8) << (7 - (self.bit % 8));
                self.bit += 1;
            }
        }

        fn literal(&mut self, b: u8) {
            self.put(1, 1);
            self.put(u32::from(b), 8);
        }

        fn back(&mut self, window: u32, distance: u32, length: u32) {
            self.put(0, 1);
            self.put(distance - 1, window);
            self.put(length - 1, 4);
        }
    }

    /// Packs `text` in heatshrink: the bytes as they are, then the last `repeat` bytes again as one back reference.
    fn shrink(text: &[u8], window: u32, repeat: usize) -> Vec<u8> {
        let mut w = BitWriter::new();
        for &b in text {
            w.literal(b);
        }
        let mut left = repeat;
        while left > 0 {
            let n = left.min(16);
            w.back(window, repeat as u32, n as u32);
            left -= n;
        }
        w.bytes
    }

    /// Packs an even number of characters in MeatPack, with the commands that turn it on.
    fn pack(text: &[u8], no_spaces: bool) -> Vec<u8> {
        assert!(text.len().is_multiple_of(2));
        let mut v = vec![0xFF, 0xFF, 251];
        if no_spaces {
            v.extend_from_slice(&[0xFF, 0xFF, 247]);
        }
        let nibble = |c: u8| -> Option<u8> {
            match c {
                b'0'..=b'9' => Some(c - b'0'),
                b'.' => Some(10),
                b' ' if !no_spaces => Some(11),
                b'E' if no_spaces => Some(11),
                b'\n' => Some(12),
                b'G' => Some(13),
                b'X' => Some(14),
                _ => None,
            }
        };
        for pair in text.chunks(2) {
            let (lo, hi) = (nibble(pair[0]), nibble(pair[1]));
            v.push(lo.unwrap_or(0xF) | (hi.unwrap_or(0xF) << 4));
            if lo.is_none() {
                v.push(pair[0]);
            }
            if hi.is_none() {
                v.push(pair[1]);
            }
        }
        v
    }

    fn gcode_block(compression: u16, encoding: u16, data: &[u8], unpacked: usize) -> Vec<u8> {
        block(
            1,
            compression,
            &encoding.to_le_bytes(),
            data,
            unpacked as u32,
            true,
        )
    }

    #[test]
    fn heatshrink_gives_back_the_literals_and_the_copies_for_both_windows() {
        for window in [11u32, 12] {
            let packed = shrink(b"G1 X1\n", window, 6);
            assert_eq!(
                heatshrink_decode(&packed, window, 4, 12).unwrap(),
                b"G1 X1\nG1 X1\n"
            );
        }
        // a copy that overlaps what it copies repeats it
        let mut w = BitWriter::new();
        w.literal(b'a');
        w.back(11, 1, 5);
        assert_eq!(heatshrink_decode(&w.bytes, 11, 4, 6).unwrap(), b"aaaaaa");
    }

    #[test]
    fn heatshrink_that_is_wrong_is_refused_with_the_reason() {
        let packed = shrink(b"G1 X1\n", 11, 6);
        // the header says another size
        assert!(heatshrink_decode(&packed, 11, 4, 11).is_err());
        assert!(heatshrink_decode(&packed, 11, 4, 13).is_err());
        // a copy from before the start
        let mut w = BitWriter::new();
        w.literal(b'a');
        w.back(11, 2, 1);
        let e = heatshrink_decode(&w.bytes, 11, 4, 2).unwrap_err();
        assert!(e.contains("before the start"), "{e}");
        // more data after the end
        let mut extra = packed.clone();
        extra.extend_from_slice(&[0xFF, 0xFF]);
        assert!(heatshrink_decode(&extra, 11, 4, 12).is_err());
        // nothing at all
        assert!(heatshrink_decode(&[], 11, 4, 1).is_err());
        assert_eq!(heatshrink_decode(&[], 11, 4, 0).unwrap(), b"");
        // every cut is an error or the text, never a panic
        for n in 0..packed.len() {
            let _ = heatshrink_decode(&packed[..n], 11, 4, 12);
        }
    }

    #[test]
    fn meatpack_gives_back_the_text_with_whole_characters_between() {
        let text = b"G1 X10.5 Y20 E0.5 F1800\nM104 S200\n";
        assert!(text.len().is_multiple_of(2));
        assert_eq!(
            meatpack_decode(&pack(text, false), 1000).unwrap(),
            text.to_vec()
        );
        // without spaces the eleventh code is an E
        let spaced = b"G1X10.5E0.5\nG1\n";
        let short = &spaced[..14];
        assert_eq!(
            meatpack_decode(&pack(short, true), 1000).unwrap(),
            short.to_vec()
        );
        // a half of 0xF in each place of the pair
        for pair in [b"Zx", b"Z1", b"1Z", b"..", b"ZZ"] {
            assert_eq!(
                meatpack_decode(&pack(pair, false), 10).unwrap(),
                pair.to_vec()
            );
        }
    }

    #[test]
    fn meatpack_commands_turn_packing_and_spaces_on_and_off() {
        // text before packing is turned on and after it is turned off is as it is
        let mut v = b"G28\n".to_vec();
        v.extend_from_slice(&[0xFF, 0xFF, 251, 0xDB]);
        v.extend_from_slice(&[0xFF, 0xFF, 250]);
        v.extend_from_slice(b"M84\n");
        // 0xDB is a G (13) in the high half and a space (11) in the low half
        assert_eq!(meatpack_decode(&v, 100).unwrap(), b"G28\n GM84\n".to_vec());
        // reset turns everything off, a toggle turns packing on and off
        let r = [0xFF, 0xFF, 251, 0xFF, 0xFF, 249, b'A'];
        assert_eq!(meatpack_decode(&r, 10).unwrap(), b"A");
        let t = [0xFF, 0xFF, 253, 0x21, 0xFF, 0xFF, 253, b'B'];
        assert_eq!(meatpack_decode(&t, 10).unwrap(), b"12B");
        // a question about the settings changes nothing
        assert_eq!(meatpack_decode(&[0xFF, 0xFF, 248, b'C'], 10).unwrap(), b"C");
    }

    #[test]
    fn meatpack_that_is_wrong_is_refused_and_the_output_is_limited() {
        assert!(meatpack_decode(&[0xFF, 0xFF, 7], 10).is_err());
        assert!(meatpack_decode(&[0xFF, 0xFF], 10).is_err());
        // a whole character that is not there
        assert!(meatpack_decode(&[0xFF, 0xFF, 251, 0x0F], 10).is_err());
        assert!(meatpack_decode(&[0xFF, 0xFF, 251, 0xFF], 10).is_err());
        // the limit
        assert!(meatpack_decode(&pack(b"G1 X10", false), 5).is_err());
        assert!(meatpack_decode(&pack(b"G1 X10", false), 6).is_ok());
        assert!(meatpack_decode(b"abcdef", 5).is_err());
    }

    #[test]
    fn a_file_with_every_compression_and_encoding_gives_back_its_program() {
        let text = PROGRAM.as_bytes();
        let len = text.len();
        assert!(len.is_multiple_of(2));
        let packed = pack(text, false);
        // a zlib stream of one stored block, and the same without the wrapper
        let mut stored = vec![0x01];
        stored.extend_from_slice(&(len as u16).to_le_bytes());
        stored.extend_from_slice(&(!(len as u16)).to_le_bytes());
        stored.extend_from_slice(text);
        let mut zlib = vec![0x78, 0x01];
        zlib.extend_from_slice(&stored);
        zlib.extend_from_slice(&[0, 0, 0, 0]);
        let doubled = format!("{PROGRAM}{PROGRAM}");
        let shrunk = shrink(text, 11, len);
        let shrunk12 = shrink(text, 12, len);
        let blocks = vec![
            block(0, 0, &[0, 0], b"printer_model=GENERIC\n", 22, true),
            gcode_block(0, 0, text, len),
            gcode_block(1, 0, &zlib, len),
            gcode_block(1, 0, &stored, len),
            gcode_block(2, 0, &shrunk, 2 * len),
            gcode_block(3, 0, &shrunk12, 2 * len),
            gcode_block(0, 1, &packed, packed.len()),
            gcode_block(0, 2, &packed, packed.len()),
        ];
        let f = file(true, &blocks);
        let out = read_gcode(&f, &Limits::default()).unwrap();
        let expected = format!("{PROGRAM}{PROGRAM}{PROGRAM}{doubled}{doubled}{PROGRAM}{PROGRAM}");
        assert_eq!(out, expected);
        // the same file with no checksums
        let plain = file(false, &[gcode_block_no_crc(0, 0, text, len)]);
        assert_eq!(read_gcode(&plain, &Limits::default()).unwrap(), PROGRAM);
    }

    fn gcode_block_no_crc(
        compression: u16,
        encoding: u16,
        data: &[u8],
        unpacked: usize,
    ) -> Vec<u8> {
        block(
            1,
            compression,
            &encoding.to_le_bytes(),
            data,
            unpacked as u32,
            false,
        )
    }

    #[test]
    fn a_file_that_is_damaged_or_odd_is_refused_with_the_reason() {
        let l = Limits::default();
        let text = PROGRAM.as_bytes();
        let len = text.len();
        // a wrong checksum
        let mut f = file(true, &[gcode_block(0, 0, text, len)]);
        let n = f.len();
        f[n - 1] ^= 0xFF;
        let e = read_gcode(&f, &l).unwrap_err().to_string();
        assert!(e.contains("checksum"), "{e}");
        // no block of G-code
        let meta = file(false, &[block(0, 0, &[0, 0], b"a=b\n", 4, false)]);
        assert!(read_gcode(&meta, &l).is_err());
        // the header says another size
        let wrong = file(false, &[gcode_block_no_crc(0, 0, text, len + 1)]);
        assert!(read_gcode(&wrong, &l).is_err());
        let lie = file(
            false,
            &[gcode_block_no_crc(2, 0, &shrink(text, 11, len), len)],
        );
        assert!(read_gcode(&lie, &l).is_err());
        // an encoding that is not known
        let enc = file(false, &[gcode_block_no_crc(0, 9, text, len)]);
        assert!(matches!(
            read_gcode(&enc, &l),
            Err(FormatError::Unsupported { .. })
        ));
        // text that is not UTF-8
        let raw = [0xC3u8, 0x28];
        let utf = file(false, &[gcode_block_no_crc(0, 0, &raw, 2)]);
        assert!(read_gcode(&utf, &l).is_err());
        // a block that unpacks to more than the limit
        let small = Limits {
            max_inflated_bytes: 10,
            ..Limits::default()
        };
        let big = file(false, &[gcode_block_no_crc(0, 0, text, len)]);
        assert!(read_gcode(&big, &small).is_err());
        let two = file(
            false,
            &[
                gcode_block_no_crc(0, 0, b"G28\n", 4),
                gcode_block_no_crc(0, 0, b"G28\nG28\nG28\n", 12),
            ],
        );
        assert!(read_gcode(&two, &small).is_err());
        // a plain file is not one
        assert!(read_gcode(b"G28\n", &l).is_err());
        // every cut of a good file is an error or a shorter program, never a panic
        let good = file(true, &[gcode_block(2, 1, &pack(text, false), len)]);
        for n in 0..good.len() {
            let _ = read_gcode(&good[..n], &l);
        }
    }
}
