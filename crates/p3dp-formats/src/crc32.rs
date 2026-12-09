// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/crc32.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! CRC-32 (the one of ZIP and PNG).

const fn tables() -> [[u32; 256]; 8] {
    let mut t = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut n = 1;
    while n < 8 {
        let mut i = 0;
        while i < 256 {
            let c = t[n - 1][i];
            t[n][i] = (c >> 8) ^ t[0][(c & 0xFF) as usize];
            i += 1;
        }
        n += 1;
    }
    t
}

static TABLES: [[u32; 256]; 8] = tables();

/// A CRC-32 that is given its bytes in pieces.
pub(crate) struct Crc32(u32);

impl Crc32 {
    pub(crate) fn new() -> Crc32 {
        Crc32(0xFFFF_FFFF)
    }

    pub(crate) fn update(&mut self, data: &[u8]) {
        let t = &TABLES;
        let mut crc = self.0;
        let (eights, rest) = data.as_chunks::<8>();
        for e in eights {
            let low = crc ^ u32::from_le_bytes([e[0], e[1], e[2], e[3]]);
            crc = t[7][(low & 0xFF) as usize]
                ^ t[6][((low >> 8) & 0xFF) as usize]
                ^ t[5][((low >> 16) & 0xFF) as usize]
                ^ t[4][(low >> 24) as usize]
                ^ t[3][usize::from(e[4])]
                ^ t[2][usize::from(e[5])]
                ^ t[1][usize::from(e[6])]
                ^ t[0][usize::from(e[7])];
        }
        for &b in rest {
            crc = t[0][((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8);
        }
        self.0 = crc;
    }

    pub(crate) fn value(&self) -> u32 {
        !self.0
    }
}

/// The CRC-32 of some bytes.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = Crc32::new();
    crc.update(data);
    crc.value()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"a"), 0xE8B7_BE43);
    }

    #[test]
    fn pieces_and_the_walk_byte_by_byte_agree() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 31 + i / 7) as u8).collect();
        for len in [0, 1, 7, 8, 9, 63, 64, 999, 1000] {
            let mut slow = 0xFFFF_FFFFu32;
            for &b in &data[..len] {
                slow ^= u32::from(b);
                for _ in 0..8 {
                    slow = (slow >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(slow & 1));
                }
            }
            assert_eq!(crc32(&data[..len]), !slow, "{len}");
            let mut pieces = Crc32::new();
            for piece in data[..len].chunks(5) {
                pieces.update(piece);
            }
            assert_eq!(pieces.value(), !slow, "{len}");
        }
    }
}
