// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/obj.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! OBJ (Wavefront): the vertices and the faces; the faces with more than three corners are cut into triangles. Everything else (normals, textures, materials) is ignored.

use crate::error::FormatError;
use p3dp_core::{Limits, Mesh, Point3};

fn bad(line: usize, reason: impl Into<String>) -> FormatError {
    FormatError::malformed("obj", format!("line {line}: {}", reason.into()))
}

/// Reads an OBJ file. An index that is zero or does not exist, a coordinate that is not finite and more vertices or triangles than the limits are errors that name the line.
pub fn read(text: &str, limits: &Limits) -> Result<Mesh, FormatError> {
    let mut mesh = Mesh::new();
    // a UTF-8 byte order mark would stick to the first word and the first vertex would be lost, and every face after it would point at the wrong corners
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let clock = p3dp_core::Clock::start(limits);
    for (i, raw) in text.lines().enumerate() {
        clock.check()?;
        let ln = i + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        let mut parts = line.split_ascii_whitespace();
        match parts.next() {
            Some("v") => {
                let mut c = [0.0f64; 3];
                for slot in &mut c {
                    let t = parts
                        .next()
                        .ok_or_else(|| bad(ln, "a vertex has fewer than three numbers"))?;
                    *slot = t
                        .parse()
                        .map_err(|_| bad(ln, format!("{t:?} is not a number")))?;
                }
                if mesh.vertices.len() >= limits.max_vertices {
                    return Err(bad(
                        ln,
                        format!("more than {} vertices", limits.max_vertices),
                    ));
                }
                mesh.vertices
                    .push(Point3::from_mm(c[0], c[1], c[2]).map_err(|e| bad(ln, e.to_string()))?);
            }
            Some("f") => {
                let mut idx: Vec<u32> = Vec::new();
                for t in parts {
                    let first = t.split('/').next().unwrap_or("");
                    let n: i64 = first
                        .parse()
                        .map_err(|_| bad(ln, format!("{t:?} is not a vertex index")))?;
                    let count = mesh.vertices.len() as i64;
                    let k = if n > 0 {
                        n - 1
                    } else if n < 0 {
                        count + n
                    } else {
                        return Err(bad(ln, "the index 0 does not exist (they start at 1)"));
                    };
                    if k < 0 || k >= count {
                        return Err(bad(
                            ln,
                            format!("the vertex {n} does not exist (there are {count} so far)"),
                        ));
                    }
                    idx.push(k as u32);
                }
                if idx.len() < 3 {
                    return Err(bad(ln, "a face has fewer than three corners"));
                }
                if mesh.triangles.len() + idx.len() - 2 > limits.max_triangles {
                    return Err(bad(
                        ln,
                        format!("more than {} triangles", limits.max_triangles),
                    ));
                }
                // cutting the ears of a face costs the square of its corners: a very large face is cut as a fan
                let ears = (4..=MAX_EAR_CORNERS)
                    .contains(&idx.len())
                    .then(|| ears(&mesh.vertices, &idx))
                    .flatten();
                match ears {
                    Some(cut) => mesh.triangles.extend(cut),
                    None => {
                        for w in 1..idx.len() - 1 {
                            mesh.triangles.push([idx[0], idx[w], idx[w + 1]]);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if mesh.triangles.is_empty() {
        return Err(FormatError::malformed("obj", "the file has no faces"));
    }
    Ok(mesh)
}

/// The most corners of a face that is looked at for being concave.
const MAX_EAR_CORNERS: usize = 256;

/// The triangles of a face that is not convex, cut ear by ear. `None` for a convex face (a fan is right for it) and for one that cannot be cut this way (it crosses itself,
/// or has no area).
fn ears(vertices: &[Point3], face: &[u32]) -> Option<Vec<[u32; 3]>> {
    let points: Vec<[f64; 3]> = face.iter().map(|&i| vertices[i as usize].mm()).collect();
    let n = points.len();
    // the normal of the face (Newell), to look at it along the axis it faces most
    let mut normal = [0.0f64; 3];
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
        normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
        normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let axis = (0..3).max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))?;
    if normal[axis] == 0.0 {
        return None;
    }
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let turn = normal[axis].signum();
    let flat: Vec<(f64, f64)> = points.iter().map(|p| (p[u], p[v])).collect();
    // positive when c is on the inner side of the edge from a to b
    let side = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        turn * ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0))
    };
    if (0..n).all(|i| side(flat[i], flat[(i + 1) % n], flat[(i + 2) % n]) >= 0.0) {
        return None;
    }
    let mut left: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n - 2);
    while left.len() > 3 {
        let m = left.len();
        let ear = (0..m).find(|&k| {
            let (a, b, c) = (left[(k + m - 1) % m], left[k], left[(k + 1) % m]);
            side(flat[a], flat[b], flat[c]) > 0.0
                && !left.iter().any(|&p| {
                    p != a
                        && p != b
                        && p != c
                        && side(flat[a], flat[b], flat[p]) >= 0.0
                        && side(flat[b], flat[c], flat[p]) >= 0.0
                        && side(flat[c], flat[a], flat[p]) >= 0.0
                })
        })?;
        out.push([
            face[left[(ear + m - 1) % m]],
            face[left[ear]],
            face[left[(ear + 1) % m]],
        ]);
        left.remove(ear);
    }
    out.push([face[left[0]], face[left[1]], face[left[2]]]);
    Some(out)
}

/// Writes an OBJ file with the exact coordinates.
pub fn write(mesh: &Mesh) -> Result<String, FormatError> {
    let mut s = String::from("# PHOENIX-3DP\n");
    for v in &mesh.vertices {
        s.push_str(&format!(
            "v {} {} {}\n",
            v.x.to_decimal_mm(),
            v.y.to_decimal_mm(),
            v.z.to_decimal_mm()
        ));
    }
    for t in &mesh.triangles {
        if t.iter().any(|&i| i as usize >= mesh.vertices.len()) {
            return Err(FormatError::malformed(
                "obj",
                "a triangle uses a vertex that does not exist",
            ));
        }
        s.push_str(&format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::mesh::cube;
    use p3dp_core::rng::Rng;

    #[test]
    fn round_trip_is_exact() {
        let c = cube(12.5);
        let text = write(&c).unwrap();
        let back = read(&text, &Limits::default()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn quads_are_cut_and_slashes_and_negatives_work() {
        let t = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvn 0 0 1\nf 1/1/1 2/1/1 3/1/1 4/1/1 # a quad\nf -4 -3 -2\n";
        let m = read(t, &Limits::default()).unwrap();
        assert_eq!(m.triangles, vec![[0, 1, 2], [0, 2, 3], [0, 1, 2]]);
    }

    #[test]
    fn a_concave_face_is_cut_inside_its_outline() {
        // an arrow head of 4 mm2, listed from a corner where a fan would go outside it
        let t = "v 4 0 0\nv 1 1 0\nv 0 4 0\nv 0 0 0\nf 1 2 3 4\n";
        let m = read(t, &Limits::default()).unwrap();
        assert_eq!(m.triangles.len(), 2);
        assert!((m.surface_area_mm2() - 4.0).abs() < 1e-9);
    }

    #[test]
    fn bad_input_names_the_line() {
        let cases = [
            ("v 0 0\n", "line 1"),
            ("v 0 0 x\n", "line 1"),
            ("v 0 0 0\nf 1 2 3\n", "line 2"),
            ("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 1 2\n", "line 4"),
            ("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2\n", "line 4"),
            ("v 0 0 nan\n", "line 1"),
            ("v 0 0 0\n", "no faces"),
        ];
        for (t, want) in cases {
            let e = read(t, &Limits::default()).unwrap_err().to_string();
            assert!(e.contains(want), "{t:?} -> {e}");
        }
    }

    #[test]
    fn limits_apply() {
        let l = Limits {
            max_vertices: 2,
            ..Limits::default()
        };
        assert!(read("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n", &l).is_err());
        let l = Limits {
            max_triangles: 1,
            ..Limits::default()
        };
        assert!(read("v 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 0\nf 1 2 3 4\n", &l).is_err());
    }

    #[test]
    fn random_text_never_panics() {
        let mut r = Rng::new(808);
        for _ in 0..300 {
            let n = r.below(120) as usize;
            let s: String = (0..n)
                .map(|_| {
                    [
                        "v ",
                        "f ",
                        "1 ",
                        "-1 ",
                        "0 ",
                        "2/3/4 ",
                        "\n",
                        "# ",
                        "x ",
                        "9999999999 ",
                    ][r.below(10) as usize]
                })
                .collect();
            let _ = read(&s, &Limits::default());
        }
    }
}
