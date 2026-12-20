// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! Places where the port once read the Swift differently from what it does, pinned
//! to SN15C's behaviour. The recordings and the ported Swift suites miss these.

mod machine;

use machine::Machine;

/// A function with no RTN returns from the end of memory. In SN15C that return leaves
/// `step` at once, so when SOLVE then finds no root the program position is where
/// SOLVE resumed (line 000 here), not the last line as after an error on a line.
#[test]
fn keyboard_solve_returning_from_the_end_of_memory_keeps_its_line() {
    let mut m = Machine::default();
    m.press("g R/S f SST A g sqrt 1 + g R/S g GSB");
    assert_eq!(m.press("1 ENTER 2 f / A"), "Error  8");
    assert_eq!(m.calculator.pc, 0);
    assert_eq!(m.press("bsp g R/S"), "000-");
}

/// With an RTN keyed in, Error 8 is set while that line executes, so the program stops
/// on it as on any line that fails.
#[test]
fn keyboard_solve_returning_from_rtn_stops_on_the_rtn() {
    let mut m = Machine::default();
    m.press("g R/S f SST A g sqrt 1 + g GSB g R/S g GSB");
    assert_eq!(m.press("1 ENTER 2 f / A"), "Error  8");
    assert_eq!(m.calculator.pc, 5);
}
