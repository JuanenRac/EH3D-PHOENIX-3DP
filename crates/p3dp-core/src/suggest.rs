// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-core/src/suggest.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The word a person most likely meant when one is not known: the closest of the words there are, by the number of letters to add, take away, change or swap. A word that is
//! far from all of them has no suggestion, so that a guess is never made of nothing.

/// The longest word that is compared.
const MAX_CHARS: usize = 64;

/// The number of single changes (add, take away, change, swap two neighbours) between two words.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}

/// The word of `known` closest to `word`, when it is close enough: one change for a word of up to four letters, two up to eight, three beyond. The first of `known` wins a tie.
pub fn closest<'a>(word: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let typed: Vec<char> = word.to_lowercase().chars().collect();
    if typed.is_empty() || typed.len() > MAX_CHARS {
        return None;
    }
    let allowed = match typed.len() {
        0..=4 => 1,
        5..=8 => 2,
        _ => 3,
    };
    let mut best: Option<(usize, &str)> = None;
    for candidate in known {
        let other: Vec<char> = candidate.to_lowercase().chars().collect();
        if other.len() > MAX_CHARS || other.len().abs_diff(typed.len()) > allowed {
            continue;
        }
        let d = distance(&typed, &other);
        if d <= allowed && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, candidate));
        }
    }
    best.map(|(_, w)| w)
}

/// ` (did you mean "word"?)`, or nothing.
pub fn hint<'a>(word: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    match closest(word, known) {
        Some(w) => format!(" (did you mean {w:?}?)"),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: [&str; 5] = ["slice", "fit", "printers", "layer_height_mm", "filaments"];

    #[test]
    fn a_word_with_a_slip_is_found_and_a_strange_one_is_not() {
        assert_eq!(closest("slcie", WORDS), Some("slice"));
        assert_eq!(closest("Slice", WORDS), Some("slice"));
        assert_eq!(closest("printer", WORDS), Some("printers"));
        assert_eq!(closest("layer_heigth_mm", WORDS), Some("layer_height_mm"));
        assert_eq!(closest("banana", WORDS), None);
        assert_eq!(closest("", WORDS), None);
        assert_eq!(closest(&"a".repeat(1_000), WORDS), None);
        assert_eq!(hint("fti", WORDS), " (did you mean \"fit\"?)");
        assert_eq!(hint("zzz", WORDS), "");
    }
}
