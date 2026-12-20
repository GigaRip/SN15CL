// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! Legends and grid position for one key on the 4 × 10 keyboard. (Port of
//! KeyLayout.swift.)
//!
//! The legend strings keep the original's markup so the two can be diffed side by
//! side; `legend` sets that markup in its fonts and draws its special symbols.

use sn15c::calculator::Key;

/// One key's legends and grid position.
pub struct KeySpec {
    pub key: Key,
    /// The main legend, printed on the key's top face.
    pub label: &'static str,
    /// The gold f-shift legend, above the key.
    pub f_label: Option<&'static str>,
    /// The blue g-shift legend, on the key's slanted front face.
    pub g_label: Option<&'static str>,
    pub row: usize,
    pub col: usize,
}

const fn spec(
    key: Key,
    label: &'static str,
    f_label: Option<&'static str>,
    g_label: Option<&'static str>,
    row: usize,
    col: usize,
) -> KeySpec {
    KeySpec {
        key,
        label,
        f_label,
        g_label,
        row,
        col,
    }
}

/// A gold bracket grouping several f-shifted legends: CLEAR.
pub struct KeyGroup {
    pub title: &'static str,
    pub row: usize,
    pub first_col: usize,
    pub last_col: usize,
}

/// The 39 keys, in the HP-15C arrangement.
pub const KEYS: &[KeySpec] = &[
    spec(Key::Sqrt, "√«x»", Some("A"), Some("‹x›²"), 0, 0),
    spec(Key::Ex, "«e»<x>", Some("B"), Some("LN"), 0, 1),
    spec(Key::Tenx, "10<x>", Some("C"), Some("LOG"), 0, 2),
    spec(Key::Yx, "«y»<x>", Some("D"), Some("%"), 0, 3),
    spec(Key::Inv, "1/«x»", Some("E"), Some("Δ%"), 0, 4),
    spec(Key::Chs, "CHS", Some("MATRIX"), Some("ABS"), 0, 5),
    spec(Key::D7, "7", Some("FIX"), Some("DEG"), 0, 6),
    spec(Key::D8, "8", Some("SCI"), Some("RAD"), 0, 7),
    spec(Key::D9, "9", Some("ENG"), Some("GRD"), 0, 8),
    spec(Key::Divide, "÷", Some("SOLVE"), Some("‹x›≤‹y›"), 0, 9),
    spec(Key::Sst, "SST", Some("LBL"), Some("BST"), 1, 0),
    spec(Key::Gto, "GTO", Some("HYP"), Some("HYP⁻¹"), 1, 1),
    spec(Key::Sin, "SIN", Some("DIM"), Some("SIN⁻¹"), 1, 2),
    spec(Key::Cos, "COS", Some("(\u{200A}i\u{200A})"), Some("COS⁻¹"), 1, 3),
    spec(Key::Tan, "TAN", Some("|I|"), Some("TAN⁻¹"), 1, 4),
    spec(Key::Eex, "EEX", Some("RESULT"), Some("π"), 1, 5),
    spec(Key::D4, "4", Some("{x}≷"), Some("SF"), 1, 6),
    spec(Key::D5, "5", Some("DSE"), Some("CF"), 1, 7),
    spec(Key::D6, "6", Some("ISG"), Some("F?"), 1, 8),
    spec(Key::Multiply, "×", Some("∫[xy]"), Some("‹x›=0"), 1, 9),
    spec(Key::Rs, "R/S", Some("PSE"), Some("P/R"), 2, 0),
    spec(Key::Gsb, "GSB", Some("Σ"), Some("RTN"), 2, 1),
    spec(Key::RollDown, "R↓", Some("PRGM"), Some("R↑"), 2, 2),
    spec(Key::Swap, "«x»≷«y»", Some("REG"), Some("RND"), 2, 3),
    spec(Key::Bsp, "←", Some("PREFIX"), Some("CL\u{200A}‹x›"), 2, 4),
    spec(Key::Enter, "ENTER", Some("RAN #"), Some("LST\u{200A}‹x›"), 2, 5),
    spec(Key::D1, "1", Some("→R"), Some("→P"), 2, 6),
    spec(Key::D2, "2", Some("→H.MS"), Some("→H"), 2, 7),
    spec(Key::D3, "3", Some("→RAD"), Some("→DEG"), 2, 8),
    spec(Key::Subtract, "−", Some("Re≷Im"), Some("TEST"), 2, 9),
    spec(Key::On, "ON", None, None, 3, 0),
    spec(Key::ShiftF, "f", None, None, 3, 1),
    spec(Key::ShiftG, "g", None, None, 3, 2),
    spec(Key::Sto, "STO", Some("FRAC"), Some("INT"), 3, 3),
    spec(Key::Rcl, "RCL", Some("USER"), Some("MEM"), 3, 4),
    spec(Key::D0, "0", Some("{x}\u{2009}!"), Some("{x̄}"), 3, 6),
    spec(Key::Dot, "•", Some("{ŷ}\u{200A},\u{200A}{r}"), Some("s"), 3, 7),
    spec(Key::SigmaPlus, "Σ+", Some("L.R."), Some("Σ−"), 3, 8),
    spec(Key::Add, "+", Some("P\u{2009}{y}\u{200A},\u{200A}{x}"), Some("C\u{200A}{y}\u{200A},\u{200A}{x}"), 3, 9),
];

/// The gold bracket, as the original prints it.
pub const GROUPS: &[KeyGroup] = &[KeyGroup {
    title: "CLEAR",
    row: 2,
    first_col: 1,
    last_col: 4,
}];

#[cfg(test)]
mod tests {
    use super::*;

    // Ports of the key-table tests in SN15CTests/AppTests.swift.

    #[test]
    fn every_key_has_one_button() {
        assert_eq!(KEYS.len(), Key::ALL.len());
        for key in Key::ALL {
            assert_eq!(KEYS.iter().filter(|spec| spec.key == key).count(), 1, "{key:?}");
        }
    }

    #[test]
    fn no_two_buttons_share_a_position() {
        let mut taken: [Option<Key>; 40] = [None; 40];
        for spec in KEYS {
            assert!(spec.row < 4 && spec.col < 10, "{:?} is off the keyboard", spec.key);
            let cell = spec.row * 10 + spec.col;
            assert!(taken[cell].is_none(), "{:?} is on top of {:?}", spec.key, taken[cell]);
            taken[cell] = Some(spec.key);
        }
        // ENTER is two rows tall, so the only gap is the place beneath it.
        let enter = KEYS.iter().find(|spec| spec.key == Key::Enter).unwrap();
        assert_eq!((enter.row, enter.col), (2, 5));
        let gaps: Vec<usize> = (0..40).filter(|&cell| taken[cell].is_none()).collect();
        assert_eq!(gaps, [35]);
    }

    #[test]
    fn buttons_are_where_their_keycodes_say() {
        // A program line names a key by its row and column, counted from 1, with the
        // tenth column written as 0. ON, f and g are never part of a program line.
        for spec in KEYS {
            if spec.key.digit().is_some() || [Key::On, Key::ShiftF, Key::ShiftG].contains(&spec.key) {
                continue;
            }
            let code = format!("{}{}", spec.row + 1, (spec.col + 1) % 10);
            assert_eq!(spec.key.keycode(), code, "{:?} is in the wrong place", spec.key);
        }
    }

    #[test]
    fn digit_buttons_are_labelled_with_their_digits() {
        let digits: Vec<&KeySpec> = KEYS.iter().filter(|spec| spec.key.digit().is_some()).collect();
        assert_eq!(digits.len(), 10);
        for spec in digits {
            assert_eq!(spec.label, spec.key.digit().unwrap().to_string(), "{:?}", spec.key);
        }
    }

    #[test]
    fn the_five_lettered_keys_carry_their_letters() {
        // A to E are the gold legends of the first five keys, in order.
        let mut first: Vec<&KeySpec> = KEYS.iter().filter(|spec| spec.row == 0 && spec.col < 5).collect();
        first.sort_by_key(|spec| spec.col);
        let letters: Vec<Option<&str>> = first.iter().map(|spec| spec.f_label).collect();
        assert_eq!(letters, [Some("A"), Some("B"), Some("C"), Some("D"), Some("E")]);
    }

    #[test]
    fn the_clear_bracket_sits_over_its_four_keys() {
        assert_eq!(GROUPS.len(), 1);
        let clear = &GROUPS[0];
        let mut under: Vec<&KeySpec> = KEYS
            .iter()
            .filter(|spec| spec.row == clear.row && (clear.first_col..=clear.last_col).contains(&spec.col))
            .collect();
        under.sort_by_key(|spec| spec.col);
        let labels: Vec<Option<&str>> = under.iter().map(|spec| spec.f_label).collect();
        assert_eq!(labels, [Some("Σ"), Some("PRGM"), Some("REG"), Some("PREFIX")]);
    }
}
