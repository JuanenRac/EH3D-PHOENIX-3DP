// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/equivalence.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The readers that work on a stream are held to the ones that had the whole document (`reference`): the same meshes, the same metadata and the same refusals, word for word,
//! over made-up models and damaged copies of them. The last test, which is ignored by default, measures one against the other on a large model made on the spot.

use crate::crc32::crc32;
use crate::inflate::inflate;
use crate::reference;
use crate::threemf;
use crate::xml;
use p3dp_core::rng::Rng;
use p3dp_core::Limits;
use std::fmt::Write as _;
use std::time::Instant;

// ---------------------------------------------------------------- a small compressor, for the tests only

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    cnt: u32,
}

impl BitWriter {
    fn put(&mut self, value: u32, bits: u32) {
        self.buf |= u64::from(value) << self.cnt;
        self.cnt += bits;
        while self.cnt >= 8 {
            self.out.push(self.buf as u8);
            self.buf >>= 8;
            self.cnt -= 8;
        }
    }

    /// A code of Huffman goes with its highest bit first.
    fn code(&mut self, code: u32, bits: u32) {
        self.put(code.reverse_bits() >> (32 - bits), bits);
    }

    fn literal_or_length(&mut self, symbol: u32) {
        match symbol {
            0..=143 => self.code(0x30 + symbol, 8),
            144..=255 => self.code(0x190 + symbol - 144, 9),
            256..=279 => self.code(symbol - 256, 7),
            _ => self.code(0xC0 + symbol - 280, 8),
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.cnt > 0 {
            self.out.push(self.buf as u8);
        }
        self.out
    }
}

const LENGTHS: [(u32, u32); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];

/// One block of fixed codes with the matches that a table of the last place of every four bytes finds.
fn deflate(data: &[u8]) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.put(1, 1);
    w.put(1, 2);
    let mut last = vec![usize::MAX; 1 << 16];
    let mut i = 0;
    while i < data.len() {
        let mut found = None;
        if i + 4 <= data.len() {
            let four = u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
            let slot = (four.wrapping_mul(0x9E37_79B1) >> 16) as usize;
            let at = last[slot];
            last[slot] = i;
            if at != usize::MAX && i - at <= 32_768 {
                let len = data[i..]
                    .iter()
                    .zip(&data[at..])
                    .take(258)
                    .take_while(|(a, b)| a == b)
                    .count();
                if len >= 4 {
                    found = Some((i - at, len));
                }
            }
        }
        let Some((distance, len)) = found else {
            w.literal_or_length(u32::from(data[i]));
            i += 1;
            continue;
        };
        let s = LENGTHS.iter().rposition(|&(b, _)| b as usize <= len);
        let s = s.unwrap_or(0);
        w.literal_or_length(257 + s as u32);
        w.put(len as u32 - LENGTHS[s].0, LENGTHS[s].1);
        let d = distance as u32 - 1;
        let (code, extra, base) = if d < 4 {
            (d, 0, d)
        } else {
            let top = 31 - d.leading_zeros();
            let code = 2 * top + ((d >> (top - 1)) & 1);
            (code, top - 1, (2 + (code & 1)) << (top - 1))
        };
        w.code(code, 5);
        w.put(d - base, extra);
        i += len;
    }
    w.literal_or_length(256);
    w.finish()
}

/// A package of one entry, deflated (`method` 8) or stored (0).
fn package(name: &str, data: &[u8], method: u16) -> Vec<u8> {
    let packed = if method == 8 {
        deflate(data)
    } else {
        data.to_vec()
    };
    let crc = crc32(data).to_le_bytes();
    let sizes = [
        (packed.len() as u32).to_le_bytes(),
        (data.len() as u32).to_le_bytes(),
    ]
    .concat();
    let name_len = (name.len() as u16).to_le_bytes();
    let mut out = Vec::new();
    out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    out.extend_from_slice(&[20, 0, 0, 0]);
    out.extend_from_slice(&method.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&crc);
    out.extend_from_slice(&sizes);
    out.extend_from_slice(&name_len);
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&packed);
    let directory = out.len() as u32;
    out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    out.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
    out.extend_from_slice(&method.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&crc);
    out.extend_from_slice(&sizes);
    out.extend_from_slice(&name_len);
    out.extend_from_slice(&[0; 12]);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(name.as_bytes());
    let size = out.len() as u32 - directory;
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0, 1, 0, 1, 0]);
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&directory.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

// ---------------------------------------------------------------- the comparisons

const MODEL: &str = "3D/3dmodel.model";

/// A model with `n` strips of a surface: `2 (n + 1)` vertices and `2 n` triangles.
fn strip(n: usize) -> String {
    let mut m = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\">\n <metadata name=\"Title\">a &amp; b \u{e9}\u{65e5}</metadata>\n <metadata name=\"Phoenix3dpPrinter\">some-printer</metadata>\n <resources>\n  <object id=\"1\" type=\"model\">\n   <mesh>\n    <vertices>\n");
    for i in 0..=n {
        let (x, z) = (i % 1000, (i * 7919) % 1_000_003);
        let _ = writeln!(
            m,
            "     <vertex x=\"{x}.125\" y=\"0\" z=\"0.{z:07}\"/>\n     <vertex x=\"{x}.125\" y=\"10.5\" z=\"1.{z:07}\"/>"
        );
    }
    m.push_str("    </vertices>\n    <triangles>\n");
    for i in 0..n {
        let a = 2 * i;
        let _ = writeln!(
            m,
            "     <triangle v1=\"{a}\" v2=\"{}\" v3=\"{}\"/>\n     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>",
            a + 1,
            a + 2,
            a + 1,
            a + 3,
            a + 2
        );
    }
    m.push_str("    </triangles>\n   </mesh>\n  </object>\n </resources>\n <build>\n  <item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 5 0 0\"/>\n </build>\n</model>\n");
    m
}

fn documents() -> Vec<Vec<u8>> {
    let tri = "<vertices><vertex x=\"0\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"0\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles><triangle v1=\"0\" v2=\"1\" v3=\"2\"/></triangles>";
    let whole = format!("<model unit='inch'><resources><object id='a&amp;1'><mesh>{tri}</mesh></object></resources><build><item objectid=\"a&amp;1\"/></build></model>");
    let mut docs: Vec<String> = vec![
        strip(3),
        whole.clone(),
        format!("<!DOCTYPE model><!-- <vertex/> --><![CDATA[ <triangle ]]><?pi > ?>{whole}"),
        format!("<!DOCTYPE m [<!ENTITY x \"y\">]>{whole}"),
        "<!DOCTYPE m [<!ENTITY x \"y\"".to_string(),
        format!("<!-->{whole}<?>"),
        whole.replace("inch", "furlong"),
        // what it says is wrong early and its form is wrong later: the form is told
        whole.replace("inch", "furlong") + "<a k=1>",
        whole.replace("<build>", "<build><components/>"),
        whole.replace("x=\"1\"", "x=\"one\""),
        whole.replace("x=\"1\"", "x=\"inf\""),
        whole.replace("v3=\"2\"", "v3=\"9\""),
        whole.replace("v3=\"2\"", ""),
        whole.replace("objectid=\"a&amp;1\"", "objectid=\"7\""),
        whole.replace("objectid=\"a&amp;1\"", "objectid=\"a&amp;1\" p:path=\"/o\""),
        "<model><vertex x=\"0\" y=\"0\" z=\"0\"/></model>".to_string(),
        "<model><resources><object id=\"1\"/></resources></model>".to_string(),
        "<metadata name=\"Title\">no end".to_string(),
        "<metadata name=\"Title\"><metadata name=\"Phoenix3dpPrinter\">x</metadata>".to_string(),
        "no tags at all".to_string(),
        String::new(),
    ];
    for bad in [
        "<",
        "<a",
        "<a ",
        "<a k",
        "<a k ",
        "<a k>",
        "<a k=",
        "<a k=1/>",
        "<a k=\"1/>",
        "<!-- x",
        "<!x",
        "<a /",
        "<a / >",
        "<>",
        "</",
        "<?x",
        "<![CDATA[ x",
        "<a k='1' ",
    ] {
        docs.push(bad.to_string());
        docs.push(format!("{whole}{bad}"));
    }
    let mut out: Vec<Vec<u8>> = docs.into_iter().map(String::into_bytes).collect();
    // not UTF-8: at the start, at the end, a character cut by the end, and after an error of form
    out.push([&b"\xff"[..], whole.as_bytes()].concat());
    out.push([whole.as_bytes(), &b"\xff"[..]].concat());
    out.push([whole.as_bytes(), &b"\xe6\x97"[..]].concat());
    out.push([&b"<a k>"[..], whole.as_bytes(), &b"\xc3\x28"[..]].concat());
    out
}

fn same(bytes: &[u8], limits: &Limits, what: &str) {
    let old = reference::mesh(bytes, limits);
    assert_eq!(threemf::read(bytes, limits), old, "mesh: {what}");
    let text = |m: threemf::Meta| (m.title, m.printer);
    let old_meta = reference::meta(bytes, limits).map(text);
    assert_eq!(
        threemf::read_meta(bytes, limits).map(text),
        old_meta,
        "meta: {what}"
    );
    let both = threemf::read_with_meta(bytes, limits).map(|(mesh, m)| (mesh, text(m)));
    let expected = old.map(|mesh| (mesh, old_meta.unwrap_or_default()));
    assert_eq!(both, expected, "both: {what}");
}

#[test]
fn made_up_models_give_the_same_as_before() {
    let tight = Limits {
        max_vertices: 2,
        ..Limits::default()
    };
    let few = Limits {
        max_triangles: 1,
        ..Limits::default()
    };
    for (n, doc) in documents().iter().enumerate() {
        for method in [0, 8] {
            for name in [MODEL, "3D/other.model"] {
                let pkg = package(name, doc, method);
                for limits in [Limits::default(), tight.clone(), few.clone()] {
                    same(&pkg, &limits, &format!("document {n}, method {method}"));
                }
            }
        }
    }
}

#[test]
fn a_model_longer_than_a_piece_gives_the_same_as_before() {
    let doc = strip(4_000);
    assert!(doc.len() > 4 * (128 << 10));
    for method in [0, 8] {
        let pkg = package(MODEL, doc.as_bytes(), method);
        same(&pkg, &Limits::default(), "long");
        assert_eq!(
            threemf::read(&pkg, &Limits::default())
                .unwrap()
                .triangles
                .len(),
            8_000
        );
    }
    // markup far longer than a piece, whole and cut
    let long = "y".repeat(700_000);
    for doc in [
        format!("<!--{long}-->{}", strip(2)),
        format!("<a k=\"{long}\"/>{}", strip(2)),
        format!("<metadata name=\"Title\">{long}</metadata>{}", strip(2)),
        format!("{}<!--{long}", strip(2)),
    ] {
        same(
            &package(MODEL, doc.as_bytes(), 0),
            &Limits::default(),
            "long markup",
        );
    }
}

#[test]
fn damaged_packages_give_the_same_refusal_as_before() {
    let mut rng = Rng::new(0x57EA_0001);
    let sources = [
        include_bytes!("../tests/fixtures/cube_deflated.3mf").to_vec(),
        package(MODEL, strip(20).as_bytes(), 8),
        package(MODEL, strip(20).as_bytes(), 0),
    ];
    for source in &sources {
        for cut in (0..source.len()).step_by(11) {
            same(&source[..cut], &Limits::default(), &format!("cut at {cut}"));
        }
        for round in 0..1_500 {
            let mut d = source.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(d.len() as u64) as usize;
                d[i] = rng.next_u64() as u8;
            }
            same(&d, &Limits::default(), &format!("round {round}"));
        }
    }
}

#[test]
fn damaged_text_gives_the_same_refusal_as_before() {
    let mut rng = Rng::new(0x57EA_0002);
    let source = strip(4).into_bytes();
    let marks = b"<>/=\"'!?-[]& \n\xff\xc3a";
    for round in 0..3_000 {
        let mut d = source.clone();
        for _ in 0..1 + rng.below(3) {
            let i = rng.below(d.len() as u64) as usize;
            d[i] = marks[rng.below(marks.len() as u64) as usize];
        }
        if rng.below(3) == 0 {
            d.truncate(rng.below(d.len() as u64) as usize);
        }
        same(
            &package(MODEL, &d, 0),
            &Limits::default(),
            &format!("round {round}"),
        );
    }
}

#[test]
fn the_size_of_the_pieces_changes_nothing() {
    for (n, doc) in documents().iter().enumerate() {
        let expected = std::str::from_utf8(doc).ok().map(reference::tags);
        for size in [1, 2, 3, 7, 64, 1 << 20] {
            let mut seen = Vec::new();
            let mut on_tag = |t: &xml::TagRef| {
                let attrs: Vec<(String, String)> = t
                    .keys()
                    .map(|k| (k.to_string(), t.attr(k).unwrap_or_default().into_owned()))
                    .collect();
                seen.push((t.name.to_string(), attrs, t.closing, t.self_closing));
            };
            let mut stream = xml::Stream::default();
            for piece in doc.chunks(size) {
                stream.feed(piece, &mut on_tag);
            }
            let end = stream.finish(&mut on_tag);
            let what = format!("document {n} in pieces of {size}");
            match &expected {
                None => assert_eq!(end, Ok(false), "{what}"),
                Some(Err(e)) => assert_eq!(end, Err(e.clone()), "{what}"),
                Some(Ok(tags)) => {
                    assert_eq!(end, Ok(true), "{what}");
                    let tags: Vec<_> = tags
                        .iter()
                        .map(|t| (t.name.clone(), t.attrs.clone(), t.closing, t.self_closing))
                        .collect();
                    assert_eq!(seen, tags, "{what}");
                }
            }
        }
        if let Ok(text) = std::str::from_utf8(doc) {
            assert_eq!(xml::tags(text), reference::tags(text), "document {n}");
        }
    }
}

#[test]
fn the_decoder_gives_the_same_bytes_and_the_same_errors_as_before() {
    let check = |data: &[u8], max: usize, what: &str| {
        assert_eq!(
            inflate(data, max),
            reference::inflate(data, max),
            "{what}, limit {max}"
        );
    };
    let dynamic = include_bytes!("../tests/fixtures/dynamic.deflate");
    let fixed = include_bytes!("../tests/fixtures/sample.deflate");
    let made = deflate(strip(3_000).as_bytes());
    assert_eq!(inflate(&made, 1 << 24).unwrap(), strip(3_000).into_bytes());
    // stored blocks one after another, longer than the window and a piece
    let mut stored = Vec::new();
    for i in 0..8u8 {
        stored.push(u8::from(i == 7));
        stored.extend_from_slice(&[0xFF, 0xFF, 0, 0]);
        stored.extend((0..0xFFFF_u32).map(|k| (k as u8) ^ i));
    }
    check(&stored, 1 << 24, "stored");
    check(&stored, 200_000, "stored");
    let mut rng = Rng::new(0x57EA_0003);
    for source in [&dynamic[..], &fixed[..], &made[..]] {
        let length = reference::inflate(source, 1 << 24).unwrap().len();
        for max in [0, 1, 100, length - 1, length] {
            check(source, max, "limit");
        }
        let step = (source.len() / 200).max(1);
        for cut in (0..source.len().min(300)).chain((0..source.len()).step_by(step)) {
            check(&source[..cut], 1 << 24, &format!("cut at {cut}"));
        }
        for round in 0..300 {
            let mut d = source.to_vec();
            for _ in 0..1 + rng.below(4) {
                // the first bytes hold the tables of a block
                let span = if round % 2 == 0 {
                    d.len().min(120)
                } else {
                    d.len()
                };
                let i = rng.below(span as u64) as usize;
                d[i] ^= 1 << rng.below(8);
            }
            check(&d, 1 << 22, &format!("round {round}"));
        }
    }
    for round in 0..5_000 {
        let n = rng.below(96) as usize;
        check(&rng.bytes(n), 4096, &format!("noise {round}"));
    }
}

// ---------------------------------------------------------------- the measure

/// The memory of the process in MiB, on Linux: `VmRSS` now, `VmHWM` the most since the last reset.
fn memory(field: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with(field))?;
    let kib: u64 = line.split_ascii_whitespace().nth(1)?.parse().ok()?;
    Some(kib >> 10)
}

fn measured<T>(what: &str, run: impl FnOnce() -> T) -> T {
    // "5" starts the count of the peak again
    let reset = std::fs::write("/proc/self/clear_refs", "5").is_ok();
    let before = memory("VmRSS:");
    let start = Instant::now();
    let out = run();
    let seconds = start.elapsed().as_secs_f64();
    match (reset, before, memory("VmHWM:")) {
        (true, Some(b), Some(p)) => println!(
            "MEASURE {what}: {seconds:.2} s, {} MiB more memory at the peak",
            p.saturating_sub(b)
        ),
        _ => println!("MEASURE {what}: {seconds:.2} s"),
    }
    out
}

/// `cargo test --release -p p3dp-formats --lib large_model -- --ignored --nocapture`
#[test]
#[ignore = "a measure: it needs a release build and some gigabytes of memory for the old reader"]
fn large_model_measure() {
    let doc = strip(1_400_000);
    let length = doc.len();
    let pkg = package(MODEL, doc.as_bytes(), 8);
    drop(doc);
    println!(
        "MEASURE model: {} MiB of XML, {} MiB packed",
        length >> 20,
        pkg.len() >> 20
    );
    let limits = Limits::default();
    let new = measured("new reader, mesh", || threemf::read(&pkg, &limits).unwrap());
    let (mesh, meta) = measured("new reader, mesh and metadata", || {
        threemf::read_with_meta(&pkg, &limits).unwrap()
    });
    assert_eq!(mesh, new);
    drop(mesh);
    let project = measured("project, the model read as it is unpacked", || {
        crate::project3mf::read_project(&pkg, &limits).unwrap()
    });
    assert_eq!(project.build_items, 1);
    // the new one goes first: what the old one leaves behind in the allocator would hide the memory of the new one
    let old = measured("old reader, mesh", || {
        reference::mesh(&pkg, &limits).unwrap()
    });
    assert_eq!(new, old);
    drop(new);
    let old_meta = measured("old reader, metadata (a second pass)", || {
        reference::meta(&pkg, &limits).unwrap()
    });
    assert_eq!(
        (meta.title, meta.printer),
        (old_meta.title, old_meta.printer)
    );
    assert_eq!(old.triangles.len(), 2_800_000);
}
