// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The calculator's behaviour, suite by suite, as the Swift tests in
//! SN15CTests/CalculatorTests.swift write it.

mod machine;

use machine::Machine;
use sn15c::calculator::{Calculator, Key, Lcd, Value};
use sn15c::decimal::DecimalFloat;

// MARK: - ArithmeticTests

#[test]
fn stack_arithmetic() {
    let mut m = Machine::default();
    assert_eq!(m.press("1 ENTER 2 +"), "3.0000");
    assert_eq!(m.press("9 ENTER 17 + 4 - 4 /"), "5.5000");
    assert_eq!(m.press("2 sqrt"), "1.4142");
    assert_eq!(m.press("g ENTER"), "2.0000");
}

#[test]
fn number_functions() {
    let mut m = Machine::default();
    assert_eq!(m.press("8 f 0"), "40,320.0000");
    assert_eq!(m.press("4.5 f 0"), "52.3428");
    assert_eq!(m.press("200 ENTER 25 g yx"), "50.0000");
    assert_eq!(m.press("15.76 ENTER 14.12 g 1/x"), "-10.4061");
    assert_eq!(m.press("52 ENTER 4 g +"), "270,725.0000");
    assert_eq!(m.press("52 ENTER 4 f +"), "6,497,400.000");
    assert_eq!(m.press("123.4567 g STO"), "123.0000");
    assert_eq!(m.press("123.4567 f STO"), "0.4567");
    assert_eq!(m.press("12.3 CHS g CHS"), "12.3000");
}

#[test]
fn time_and_angle_conversions() {
    let mut m = Machine::default();
    assert_eq!(m.press("1.3 g 2"), "1.5000");
    assert_eq!(m.press("f 2"), "1.3000");
    assert_eq!(m.press("5 ENTER 30 f 1"), "29.8858");
    assert_eq!(m.press("g 1"), "30.0000");
    assert_eq!(m.press("180 f 3"), "3.1416");
    assert_eq!(m.press("g 3"), "180.0000");
}

#[test]
fn trigonometry() {
    let mut m = Machine::default();
    assert_eq!(m.press("45 SIN"), "0.7071");
    assert_eq!(m.press("30 SIN"), "0.5000");
    assert_eq!(m.press("g SIN"), "30.0000");
    assert_eq!(m.press("90 COS"), "0.0000");
    assert_eq!(m.press("180 SIN"), "0.0000");
    // Radians reduce by the calculator's own 13-digit π.
    m.press("g 8");
    assert!(m.calculator.lcd().rad);
    assert_eq!(m.press("g EEX SIN"), "-4.1000  -10");
    m.press("g 9");
    assert!(m.calculator.lcd().grad);
    assert_eq!(m.press("100 SIN"), "1.0000");
    m.press("g 7");
    assert_eq!(m.press("1 f GTO SIN"), "1.1752");
    assert_eq!(m.press("g GTO SIN"), "1.0000");
}

#[test]
fn logarithms_and_powers() {
    let mut m = Machine::default();
    assert_eq!(m.press("1 ex"), "2.7183");
    assert_eq!(m.press("g ex"), "1.0000");
    assert_eq!(m.press("3 10x"), "1,000.0000");
    assert_eq!(m.press("g 10x"), "3.0000");
    assert_eq!(m.press("2 ENTER 10 yx"), "1,024.0000");
    assert_eq!(m.press("2 CHS ENTER 3 yx"), "-8.0000");
    assert_eq!(m.press("4 1/x"), "0.2500");
    assert_eq!(m.press("12 g sqrt"), "144.0000");
}

#[test]
fn errors() {
    let mut m = Machine::default();
    assert_eq!(m.press("1 ENTER 0 /"), "Error  0");
    // Any key clears the message and leaves the stack as it was.
    assert_eq!(m.press("bsp"), "0.0000");
    assert_eq!(m.press("1 CHS sqrt"), "Error  0");
    m.press("bsp");
    assert_eq!(m.press("STO 2 5"), "5");
    // CHS does nothing to a zero being keyed in.
    assert_eq!(m.press("RCL 7 0 CHS"), "0");
}

#[test]
fn overflow_blinks_until_cleared() {
    let mut m = Machine::default();
    assert_eq!(m.press("1 EEX 99 ENTER 10 *"), "9.999999 99");
    assert!(m.calculator.blinking());
    m.press("bsp");
    assert!(!m.calculator.blinking());
    assert_eq!(m.display(), "9.999999 99");
}

// MARK: - DisplayTests

#[test]
fn formats() {
    let mut m = Machine::default();
    assert_eq!(m.press("123.4567895 f 7 4"), "123.4568");
    assert_eq!(m.press("f 8 2"), "1.23     02");
    assert_eq!(m.press("f 9 2"), "123.     00");
    assert_eq!(m.press("f 8 8"), "1.234567 02");
    assert_eq!(m.press("f 7 9"), "123.4567895");
    assert_eq!(m.press("f 7 4 1 ENTER 3 /"), "0.3333");
    assert_eq!(m.press("12345 f 9 3"), "12.35    03");
}

#[test]
fn digit_entry() {
    let mut m = Machine::default();
    assert_eq!(m.press("1234567"), "1,234,567");
    assert_eq!(m.press("bsp bsp"), "12,345");
    assert_eq!(m.press("CHS"), "-12,345");
    assert_eq!(m.press(". 5"), "-12,345.5");
    assert_eq!(m.press("ENTER"), "-12,345.5000");
    assert_eq!(m.press("EEX 5 CHS"), "1      -05");
    assert_eq!(m.press("ENTER"), "1.0000  -05");
}

#[test]
fn mantissa_and_memory() {
    let mut m = Machine::default();
    assert_eq!(m.hold("g EEX f bsp"), "3141592654");
    assert_eq!(m.display(), "3.1416");
    assert_eq!(m.hold("g RCL"), "19 46  0-0");
}

#[test]
fn prefix_annunciators() {
    let mut m = Machine::default();
    m.press("f");
    assert!(m.calculator.lcd().f);
    m.press("g");
    let lcd = m.calculator.lcd();
    assert!(lcd.g && !lcd.f);
    m.press("f RCL");
    assert!(m.calculator.lcd().user);
}

#[test]
fn point_and_comma_exchange() {
    let mut m = Machine::default();
    m.press("1234.5 ENTER");
    m.calculator.key_down(Key::On);
    m.calculator.key_up();
    m.calculator.key_down(Key::On);
    m.calculator.key_down(Key::Dot);
    m.calculator.key_up();
    assert_eq!(m.display(), "1.234,5000");
}

#[test]
fn resetting_continuous_memory() {
    let mut m = Machine::default();
    m.press("5 STO 1 ON");
    m.calculator.key_down(Key::On);
    m.calculator.key_down(Key::Subtract);
    m.calculator.key_up();
    assert_eq!(m.display(), "Pr Error");
    assert_eq!(m.press("bsp"), "0.0000");
    assert_eq!(m.press("RCL 1"), "0.0000");
}

// MARK: - StorageTests

#[test]
fn registers_and_arithmetic() {
    let mut m = Machine::default();
    assert_eq!(m.press("5 STO 1 3 STO + 1 RCL 1"), "8.0000");
    assert_eq!(m.press("RCL * 1"), "64.0000");
    assert_eq!(m.press("7 STO . 5 RCL . 5"), "7.0000");
    assert_eq!(m.press("2 STO / 1 RCL 1"), "4.0000");
}

#[test]
fn index_register() {
    let mut m = Machine::default();
    m.press("7 STO TAN 42 STO COS");
    assert_eq!(m.press("RCL 7"), "42.0000");
    assert_eq!(m.press("RCL TAN"), "7.0000");
    assert_eq!(m.press("1 STO + COS RCL COS"), "43.0000");
    assert_eq!(m.press("99 f 4 TAN"), "7.0000");
    assert_eq!(m.press("RCL TAN"), "99.0000");
    assert_eq!(m.press("f 4 7"), "43.0000");
}

#[test]
fn allocating_registers() {
    let mut m = Machine::default();
    m.press("54 f SIN COS");
    assert_eq!(m.hold("g RCL"), "54 11  0-0");
    assert_eq!(m.press("RCL SIN COS"), "54.0000");
    // Registers above R.9 are reached through the Index register.
    assert_eq!(m.press("54 STO TAN 7 STO COS RCL COS"), "7.0000");
    m.press("19 f SIN COS");
    assert_eq!(m.press("RCL . 9"), "0.0000");
    assert_eq!(m.press("RCL COS"), "Error  3");
}

#[test]
fn statistics() {
    let mut m = Machine::default();
    m.press("f GSB");
    assert_eq!(
        m.press("4.63 ENTER 0 S+ 4.78 ENTER 20 S+ 6.61 ENTER 40 S+ 7.21 ENTER 60 S+ 7.78 ENTER 80 S+"),
        "5.0000"
    );
    assert_eq!(m.press("g 0"), "40.0000");
    assert_eq!(m.press("x<>y"), "6.2020");
    assert_eq!(m.press("g ."), "31.6228");
    assert_eq!(m.press("f S+"), "4.4560");
    assert_eq!(m.press("x<>y"), "0.0437");
    assert_eq!(m.press("70 f ."), "7.5115");
    assert_eq!(m.press("x<>y"), "0.9661");
    assert_eq!(m.press("RCL S+"), "200.0000");
    assert_eq!(m.press("7.78 ENTER 80 g S+"), "4.0000");
    assert_eq!(m.press("f GSB g 0"), "Error  2");
}

#[test]
fn random_numbers() {
    let mut m = Machine::default();
    m.press(".5 STO f ENTER");
    assert_eq!(m.press("RCL f ENTER"), "0.5000");
    let first = m.press("f ENTER");
    m.press(".5 STO f ENTER");
    assert_eq!(m.press("f ENTER"), first);
    assert_ne!(m.press("f ENTER"), first);
}

#[test]
fn continuous_memory_survives_encoding() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 2 * g GSB g R/S 5 STO 3 2 ENTER 2 f SIN A g 8 f 8 3");
    let data = serde_json::to_string(&m.calculator).unwrap();
    let restored: Calculator = serde_json::from_str(&data).unwrap();
    assert_eq!(restored, m.calculator);
}

// MARK: - ProgramTests

#[test]
fn horner_example() {
    let mut m = Machine::default();
    m.press("g R/S f SST A STO 0 5 * 2 + RCL 0 * RCL 0 * RCL 0 * g GSB g R/S");
    assert_eq!(m.press("7 f A"), "12,691.0000");
    assert_eq!(m.press("2 GSB A"), "96.0000");
}

#[test]
fn line_display() {
    let mut m = Machine::default();
    m.press("g R/S f Rdn");
    assert!(m.calculator.lcd().prgm);
    assert_eq!(m.display(), "000-");
    assert_eq!(m.press("f SST A"), "001-42,21,11");
    assert_eq!(m.press("STO 0"), "002-  44 0");
    assert_eq!(m.press("5"), "003-     5");
    assert_eq!(m.press("STO + . 1"), "004-44,40, .1");
    assert_eq!(m.press("g GSB"), "005- 43 32");
    assert_eq!(m.press("f SST . 3"), "006-42,21, .3");
    assert_eq!(m.press("GTO TAN"), "007- 22 25");
    assert_eq!(m.press("f / 1"), "008-42,10, 1");
    assert_eq!(m.press("g - 5"), "009-43,30, 5");
    // ← deletes the line on display.
    assert_eq!(m.press("bsp"), "008-42,10, 1");
    assert_eq!(m.press("g SST"), "007- 22 25");
    assert_eq!(m.press("GTO CHS 002"), "002-  44 0");
    assert_eq!(m.press("g R/S"), "0.0000");
}

#[test]
fn memory_use() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 1 2 3 4 5 6 g R/S");
    assert_eq!(m.hold("g RCL"), "19 45  1-0");
    m.press("g R/S 7 g R/S");
    assert_eq!(m.hold("g RCL"), "19 44  2-6");
    m.press("g R/S f Rdn g R/S");
    assert_eq!(m.hold("g RCL"), "19 46  0-0");
}

#[test]
fn loop_with_dse() {
    let mut m = Machine::default();
    m.press("g R/S f SST A STO TAN 0 f SST 1 RCL TAN g STO + f 5 TAN GTO 1 g GSB g R/S");
    assert_eq!(m.press("5 f A"), "15.0000");
    assert_eq!(m.press("100 f A"), "5,050.0000");
}

#[test]
fn loop_with_isg() {
    let mut m = Machine::default();
    // Counts from 1 to 9 in steps of 2 and adds the counter values: 1 + 3 + 5 + 7 + 9.
    m.press("g R/S f SST B 1.00902 STO 2 0 f SST 2 RCL 2 g STO + f 6 2 GTO 2 g GSB g R/S");
    assert_eq!(m.press("f B"), "25.0000");
}

#[test]
fn flags_and_conditionals() {
    let mut m = Machine::default();
    m.press("g R/S f SST C g 6 1 9 8 g GSB f SST D g * 1 2 g GSB g R/S");
    assert_eq!(m.press("f C"), "8.0000");
    assert_eq!(m.press("g 4 1 f C"), "98.0000");
    assert_eq!(m.press("g 5 1 f C"), "8.0000");
    assert_eq!(m.press("0 f D"), "12.0000");
    assert_eq!(m.press("5 f D"), "2.0000");
}

#[test]
fn subroutines_nest_seven_deep() {
    let mut m = Machine::default();
    m.press("g R/S f SST 0 1 + GSB 0 g GSB g R/S");
    assert_eq!(m.press("0 GSB 0"), "Error  5");
    // Seven returns were pending when the eighth GSB failed.
    assert_eq!(m.press("bsp"), "8.0000");
}

#[test]
fn indirect_branching() {
    let mut m = Machine::default();
    m.press("g R/S f SST . 2 7 7 g GSB f SST B 8 8 g GSB g R/S");
    assert_eq!(m.press("12 STO TAN GSB TAN"), "77.0000");
    assert_eq!(m.press("21 STO TAN GSB TAN"), "88.0000");
    assert_eq!(m.press("3 STO TAN GSB TAN"), "Error  4");
}

#[test]
fn single_stepping() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 2 * g GSB g R/S 4 GTO A");
    assert_eq!(m.hold("SST"), "001-42,21,11");
    assert_eq!(m.hold("SST"), "002-     2");
    assert_eq!(m.display(), "2");
    assert_eq!(m.hold("SST"), "003-    20");
    assert_eq!(m.display(), "8.0000");
}

#[test]
fn user_mode_swaps_the_letter_keys() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 2 * g GSB g R/S f RCL");
    assert_eq!(m.press("21 A"), "42.0000");
    assert_eq!(m.press("16 f A"), "4.0000");
    m.press("f RCL");
    assert_eq!(m.press("16 A"), "4.0000");
}

#[test]
fn pause_shows_x_and_carries_on() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 1 f R/S 2 g GSB g R/S");
    assert_eq!(m.press("f A"), "2.0000");
    assert_eq!(m.press("x<>y"), "1.0000");
}

// MARK: - SolveAndIntegrateTests

#[test]
fn solve_finds_both_roots() {
    let mut m = Machine::default();
    // x² − 3x − 10, by Horner's method, with roots at 5 and −2.
    m.press("g R/S f SST 0 3 - * 1 0 - g GSB g R/S");
    assert_eq!(m.press("0 ENTER 10 f / 0"), "5.0000");
    assert_eq!(m.press("Rdn Rdn"), "0.0000");
    assert_eq!(m.press("0 ENTER 10 CHS f / 0"), "-2.0000");
}

#[test]
fn solve_reports_no_root() {
    let mut m = Machine::default();
    // x² + 1 is never zero.
    m.press("g R/S f SST 1 g sqrt 1 + g GSB g R/S");
    assert_eq!(m.press("1 ENTER 2 f / 1"), "Error  8");
}

#[test]
fn solve_in_a_program_skips_when_no_root_is_found() {
    let mut m = Machine::default();
    m.press("g R/S f SST 1 g sqrt 1 + g GSB f SST A 1 ENTER 2 f / 1 7 7 g GSB g R/S");
    assert_ne!(m.press("f A"), "77.0000");
}

#[test]
fn integrate_bessel_function() {
    let mut m = Machine::default();
    // J₀(1) is 1/π times the integral of cos(sin θ) from 0 to π.
    m.press("g R/S f SST 0 SIN COS g GSB g R/S g 8");
    assert_eq!(m.press("0 ENTER g EEX f * 0"), "2.4040");
    assert_eq!(m.press("g EEX /"), "0.7652");
}

#[test]
fn solve_takes_the_firmwares_steps() {
    let mut m = Machine::default();
    // x² − 2 from guesses 1 and 2: the real machine stops between two neighbours.
    m.press("g R/S f SST 0 g sqrt 2 - g GSB g R/S f 7 9");
    assert_eq!(m.press("1 ENTER 2 f / 0"), "1.414213562");
    assert_eq!(m.press("x<>y"), "1.414213563");
}

#[test]
fn integrate_takes_the_firmwares_steps() {
    let mut m = Machine::default();
    // x² from 0 to 1 in FIX 2 stops after seven samples, short of a third.
    m.press("g R/S f SST 0 g sqrt g GSB g R/S f 7 2");
    assert_eq!(m.press("0 ENTER 1 f * 0"), "0.33");
    assert_eq!(m.press("f 7 9"), "0.333138021");
    assert_eq!(m.press("x<>y"), "0.005000000");
}

#[test]
fn integrate_leaves_the_limits_in_the_stack() {
    let mut m = Machine::default();
    // The integral of x from 0 to 4 is 8.
    m.press("g R/S f SST 2 g GSB g R/S");
    assert_eq!(m.press("0 ENTER 4 f * 2"), "8.0000");
    assert_eq!(m.press("Rdn Rdn"), "4.0000");
    assert_eq!(m.press("Rdn"), "0.0000");
}

#[test]
fn missing_label() {
    let mut m = Machine::default();
    assert_eq!(m.press("0 ENTER 1 f / 9"), "Error  4");
}

// MARK: - NestedAndStoppedTests

/// LBL A is the integral of x² from 0 to X, less 2; LBL B is x².
const INTEGRAL_IN_SOLVE: &str = "g R/S f SST A 0 x<>y f * B 2 - g GSB f SST B g sqrt g GSB g R/S";
/// LBL A is the root of t² − X; LBL B is t² − R0.
const SOLVE_IN_INTEGRAL: &str = "g R/S f SST A STO 0 0 ENTER 9 f / B g GSB g GSB f SST B g sqrt RCL 0 - g GSB g R/S";

/// Stops the run the keys start after every possible number of steps, resumes it with
/// R/S, and expects the answer and the stack an undisturbed run leaves.
fn stop_and_resume(program: &str, start: &str) {
    let mut whole = Machine::default();
    whole.press(program);
    whole.press(start);
    let wanted = vec![
        whole.display(),
        whole.press("x<>y"),
        whole.press("Rdn"),
        whole.press("Rdn"),
    ];

    let mut stops = 0;
    for steps in 1..=2000 {
        let mut m = Machine::default();
        m.press(program);
        let keys = Machine::keys(start);
        for key in keys.iter().take(keys.len() - 1) {
            m.calculator.press(*key);
        }
        m.calculator.press(*keys.last().unwrap());
        for _ in 0..steps {
            if !m.calculator.running {
                break;
            }
            m.calculator.step();
        }
        // The run has ended: every stopping point has been tried.
        if !m.calculator.running {
            break;
        }
        m.calculator.press(Key::Rs);
        assert!(!m.calculator.running, "R/S did not stop the run after {} steps", steps);
        stops += 1;
        let got = vec![m.press("R/S"), m.press("x<>y"), m.press("Rdn"), m.press("Rdn")];
        assert_eq!(got, wanted, "stopped after {} steps", steps);
        if got != wanted {
            break;
        }
    }
    assert!(stops > 10);
}

#[test]
fn integral_inside_solve() {
    let mut m = Machine::default();
    m.press(INTEGRAL_IN_SOLVE);
    // A third of t³ is 2 where t is the cube root of 6.
    assert_eq!(m.press("1 ENTER 3 f / A"), "1.8171");
}

#[test]
fn solve_inside_integral() {
    let mut m = Machine::default();
    m.press(SOLVE_IN_INTEGRAL);
    // The integral of √x from 1 to 4 is 14/3.
    assert_eq!(m.press("1 ENTER 4 f * A"), "4.6667");
}

#[test]
fn solve_inside_solve_is_an_error() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 0 ENTER 9 f / B g GSB g GSB f SST B g sqrt 1 - g GSB g R/S");
    assert_eq!(m.press("1 ENTER 3 f / A"), "Error  7");
}

#[test]
fn integral_inside_integral_is_an_error() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 0 x<>y f * B g GSB f SST B g sqrt g GSB g R/S");
    assert_eq!(m.press("1 ENTER 3 f * A"), "Error  7");
}

#[test]
fn solve_stopped_anywhere_resumes() {
    stop_and_resume("g R/S f SST A g sqrt 2 - g GSB g R/S", "1 ENTER 3 f / A");
}

#[test]
fn integral_stopped_anywhere_resumes() {
    stop_and_resume("g R/S f SST A 1/x g GSB g R/S", "1 ENTER 4 f * A");
}

#[test]
fn integral_inside_solve_stopped_anywhere_resumes() {
    stop_and_resume(INTEGRAL_IN_SOLVE, "f 7 2 1 ENTER 3 f / A");
}

#[test]
fn solve_inside_integral_stopped_anywhere_resumes() {
    stop_and_resume(SOLVE_IN_INTEGRAL, "f 7 2 1 ENTER 4 f * A");
}

#[test]
fn a_loop_of_numbers_stopped_anywhere_resumes() {
    // The stops fall among digit, EEX and CHS lines, and after ENTER and CLx.
    stop_and_resume(
        "g R/S f SST A 14 STO 0 f SST B 12 ENTER 3.4 EEX 2 + g bsp 56 CHS ENTER f 5 0 GTO B g GSB g R/S",
        "GSB A",
    );
}

#[test]
fn subroutines_stopped_anywhere_resume() {
    stop_and_resume(
        "g R/S f SST A 10 STO 0 0 f SST B GSB C f 5 0 GTO B g GSB f SST C 1 GSB D + g GSB f SST D 23 ENTER + g GSB g R/S",
        "GSB A",
    );
}

#[test]
fn a_key_pressed_in_the_middle_of_a_number_lets_it_finish() {
    let mut m = Machine::default();
    // LBL A, 1, 2, ENTER, 3, RTN.
    m.press("g R/S f SST A 1 2 ENTER 3 g GSB g R/S");
    m.calculator.press(Key::Gsb);
    m.calculator.press(Key::Sqrt);
    while !m.calculator.entering {
        m.calculator.step();
    }
    // The program has keyed in the 1. The 2 and the ENTER that ends the number run
    // before it stops, so it stops on line 005.
    m.calculator.press(Key::Rs);
    assert!(!m.calculator.running);
    assert_eq!(m.display(), "12.0000");
    assert_eq!(m.calculator.pc, 5);
    assert_eq!(m.press("R/S"), "3.0000");
    assert_eq!(m.press("x<>y"), "12.0000");
}

#[test]
fn single_step_hands_one_sample_back_and_stops() {
    let mut m = Machine::default();
    // x² − 2 with an R/S in it, so that SOLVE stops on its first sample.
    m.press("g R/S f SST A g sqrt R/S 2 - g GSB g R/S");
    assert_eq!(m.press("1 ENTER 3 f / A"), "1.0000");
    assert_eq!(m.press("SST SST"), "-1.0000");
    // The RTN gives SOLVE its sample. The next one, at 3, waits at the label.
    assert_eq!(m.press("SST"), "3.0000");
    assert!(!m.calculator.running);
    assert_eq!(m.calculator.pc, 1);
    assert_eq!(m.press("SST SST"), "9.0000");
}

#[test]
fn single_step_onto_solve_starts_after_the_label() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 1 ENTER 3 f / B 7 * g GSB f SST B g sqrt 2 - g GSB g R/S");
    // SOLVE is on line 005 and LBL B on line 009.
    assert_eq!(m.press("GTO A SST SST SST SST SST"), "1.0000");
    assert!(!m.calculator.running);
    assert_eq!(m.calculator.pc, 10);
    assert_eq!(m.press("SST SST SST"), "-1.0000");
    // Later samples start on the label itself.
    assert_eq!(m.press("SST"), "3.0000");
    assert_eq!(m.calculator.pc, 9);
}

#[test]
fn stepped_digit_lines_make_one_number() {
    let mut m = Machine::default();
    m.press("g R/S 1 2 ENTER 3 4 g R/S GTO CHS 000");
    assert_eq!(m.press("SST SST"), "12");
    assert_eq!(m.press("SST SST SST"), "34");
    // A number keyed in by hand is carried on by a stepped digit line too.
    assert_eq!(m.press("GTO CHS 004 7 SST SST"), "734");
}

#[test]
fn stepping_past_the_last_line_goes_to_line_zero() {
    let mut m = Machine::default();
    m.press("g R/S 1 2 ENTER 3 4 g R/S GTO CHS 000");
    m.press("SST SST SST SST SST");
    assert_eq!(m.calculator.pc, 0);
    // The next step starts a new number on line 001.
    assert_eq!(m.press("SST"), "1");
    assert_eq!(m.press("x<>y"), "34.0000");
}

#[test]
fn running_from_the_last_stepped_line_starts_at_the_top() {
    let mut m = Machine::default();
    // Leaving Program mode, the calculator is on the last line, 005.
    m.press("g R/S 1 2 ENTER 3 4 g R/S");
    assert_eq!(m.press("SST R/S"), "34.0000");
    assert_eq!(m.press("Rdn Rdn"), "4.0000");
}

#[test]
fn stepping_off_the_end_of_a_subroutine_returns() {
    let mut m = Machine::default();
    m.press("g R/S f SST A GSB B 5 g GSB f SST B 7 8 g R/S");
    assert_eq!(m.press("GTO A SST SST SST SST SST"), "78");
    // The end of memory is the subroutine's RTN: the number ends and line 003 is next.
    assert_eq!(m.press("SST"), "5");
    assert!(m.calculator.return_stack.is_empty());
    assert_eq!(m.press("x<>y"), "78.0000");
}

#[test]
fn run_stop_at_line_zero_takes_a_pending_return() {
    let mut m = Machine::default();
    m.press("g R/S f SST A GSB B 5 g GSB f SST B R/S 7 g GSB g R/S");
    m.press("f A");
    // Stopped on line 007 inside B. BST in Program mode walks back to line 000,
    // which keeps the return to line 003.
    m.press("g R/S g SST g SST g SST g SST g SST g SST g SST g R/S");
    assert_eq!(m.calculator.pc, 0);
    assert_eq!(m.press("R/S"), "5.0000");
    assert!(m.calculator.return_stack.is_empty());
}

#[test]
fn program_mode_gto_drops_pending_returns() {
    let mut m = Machine::default();
    m.press("g R/S f SST A GSB B 5 g GSB f SST B R/S 7 g GSB g R/S");
    m.press("f A g R/S GTO CHS 000 g R/S");
    assert!(m.calculator.return_stack.is_empty());
}

#[test]
fn a_run_that_stops_past_the_last_line_is_at_line_zero() {
    let mut m = Machine::default();
    m.press("g R/S 7 g R/S");
    assert_eq!(m.press("R/S"), "7.0000");
    assert_eq!(m.calculator.pc, 0);
}

#[test]
fn the_end_of_memory_enables_stack_lift() {
    let mut m = Machine::default();
    m.press("g R/S ENTER g R/S");
    // ENTER leaves lift disabled, and the end of memory, like RTN, enables it again.
    assert_eq!(m.press("5 R/S 7 Rdn Rdn"), "5.0000");
}

#[test]
fn clear_program_in_run_mode_enables_stack_lift() {
    let mut m = Machine::default();
    assert_eq!(m.press("5 ENTER f Rdn 7 Rdn Rdn"), "5.0000");
}

#[test]
fn keyboard_gto_drops_pending_returns() {
    let mut m = Machine::default();
    m.press("g R/S f SST A GSB B 5 g GSB f SST B R/S 7 g GSB f SST C 9 g GSB g R/S");
    m.press("f A");
    // Stopped inside B with a return to A pending, which GTO throws away.
    assert_eq!(m.press("GTO C R/S"), "9.0000");
    assert!(m.calculator.return_stack.is_empty());
}

#[test]
fn keyboard_gto_abandons_solve() {
    let mut m = Machine::default();
    m.press("g R/S f SST A g sqrt R/S 2 - g GSB g R/S");
    assert_eq!(m.press("1 ENTER 3 f / A"), "1.0000");
    // The function now runs as an ordinary program, and its RTN ends it.
    assert_eq!(m.press("GTO A R/S R/S"), "-1.0000");
    assert!(m.calculator.solve.is_none());
    assert_eq!(m.press("1 ENTER 3 f / A"), "1.0000");
}

#[test]
fn keyboard_gto_line_abandons_the_integral() {
    let mut m = Machine::default();
    m.press("g R/S f SST A 1/x R/S g GSB g R/S");
    m.press("1 ENTER 4 f * A");
    m.press("GTO CHS 0 0 1");
    assert!(m.calculator.integrate.is_none());
    assert!(m.calculator.return_stack.is_empty());
}

// MARK: - ComplexTests

#[test]
fn entering_and_adding() {
    let mut m = Machine::default();
    assert_eq!(m.press("2 ENTER 3 f TAN"), "2.0000");
    assert!(m.calculator.lcd().complex);
    assert_eq!(m.imaginary(), "3.0000");
    assert_eq!(m.press("4 ENTER 5 f TAN +"), "6.0000");
    assert_eq!(m.imaginary(), "8.0000");
    assert_eq!(m.press("1/x"), "0.0600");
    assert_eq!(m.imaginary(), "-0.0800");
    assert_eq!(m.press("f -"), "-0.0800");
    assert_eq!(m.imaginary(), "0.0600");
}

#[test]
fn square_root_of_minus_one() {
    let mut m = Machine::default();
    assert_eq!(m.press("1 CHS sqrt"), "Error  0");
    m.press("bsp g 4 8");
    assert_eq!(m.press("sqrt"), "0.0000");
    assert_eq!(m.imaginary(), "1.0000");
    m.press("g 5 8");
    assert!(!m.calculator.lcd().complex);
}

#[test]
fn multiplication_and_powers() {
    let mut m = Machine::default();
    // (1 + 2i)(3 + 4i) = −5 + 10i.
    assert_eq!(m.press("1 ENTER 2 f TAN 3 ENTER 4 f TAN *"), "-5.0000");
    assert_eq!(m.imaginary(), "10.0000");
    // e^(iπ) = −1.
    m.press("g 8 0 ENTER g EEX f TAN ex");
    assert_eq!(m.display(), "-1.0000");
    // |3 + 4i| = 5.
    assert_eq!(m.press("3 ENTER 4 f TAN g CHS"), "5.0000");
    assert_eq!(m.imaginary(), "0.0000");
}

#[test]
fn inverse_sine_outside_the_unit_interval() {
    let mut m = Machine::default();
    m.press("g 8 g 4 8");
    assert_eq!(m.press("2.404 g SIN"), "1.5708");
    assert_eq!(m.imaginary(), "-1.5239");
}

#[test]
fn polar_conversion_uses_the_complex_number() {
    let mut m = Machine::default();
    assert_eq!(m.press("3 ENTER 4 f TAN g 1"), "5.0000");
    assert_eq!(m.imaginary(), "53.1301");
    assert_eq!(m.press("f 1"), "3.0000");
    assert_eq!(m.imaginary(), "4.0000");
}

// MARK: - MatrixTests

/// The manual's 2 × 2 system: 3.8x + 7.2y = 16.5 and 1.3x − 0.9y = −22.1.
fn system() -> Machine {
    let mut m = Machine::default();
    m.press("f CHS 0 2 ENTER f SIN A 2 ENTER 1 f SIN B f CHS 1 f RCL");
    m.press("3.8 STO A 7.2 STO A 1.3 STO A .9 CHS STO A 16.5 STO B 22.1 CHS STO B f RCL");
    m
}

#[test]
fn dimensions_and_descriptors() {
    let mut m = system();
    assert_eq!(m.press("RCL CHS A"), "A     2  2");
    assert_eq!(m.press("RCL CHS B"), "b     2  1");
    assert_eq!(m.press("RCL SIN B"), "1.0000");
    assert_eq!(m.press("x<>y"), "2.0000");
    assert_eq!(m.hold("g RCL"), "19 40  0-0");
}

#[test]
fn storing_shows_the_element() {
    let mut m = Machine::default();
    m.press("2 ENTER 3 f SIN C f CHS 1 f RCL");
    assert_eq!(m.hold("5 STO C"), "C  1,1");
    assert_eq!(m.hold("6 STO C"), "C  1,2");
    assert_eq!(m.hold("RCL C"), "C  1,3");
    assert_eq!(m.display(), "0.0000");
    assert_eq!(m.press("RCL 0"), "2.0000");
    assert_eq!(m.press("RCL 1"), "1.0000");
}

#[test]
fn solving_a_linear_system() {
    let mut m = system();
    assert_eq!(m.press("f EEX C RCL CHS B RCL CHS A /"), "C     2  1");
    m.press("f CHS 1 f RCL");
    assert_eq!(m.press("RCL C"), "-11.2887");
    assert_eq!(m.press("RCL C"), "8.2496");
    // The divisor is left as its LU decomposition.
    assert_eq!(m.press("f RCL RCL CHS A"), "A--   2  2");
}

#[test]
fn determinant_and_inverse() {
    let mut m = system();
    assert_eq!(m.press("f EEX D RCL CHS A f CHS 9"), "-12.7800");
    assert_eq!(m.press("RCL CHS A f EEX E 1/x"), "E     2  2");
    assert_eq!(m.press("1 ENTER 1 RCL g E"), "0.0704");
    assert_eq!(m.press("2 ENTER 2 RCL g E"), "-0.2973");
}

#[test]
fn norms_and_transpose() {
    let mut m = system();
    assert_eq!(m.press("RCL CHS B f CHS 8"), "27.5801");
    assert_eq!(m.press("RCL CHS A f CHS 7"), "11.0000");
    assert_eq!(m.press("RCL CHS B f CHS 4"), "b     1  2");
    assert_eq!(m.press("1 ENTER 2 RCL g B"), "-22.1000");
}

#[test]
fn scalar_and_matrix_arithmetic() {
    let mut m = system();
    assert_eq!(m.press("f EEX C RCL CHS B 2 *"), "C     2  1");
    assert_eq!(m.press("2 ENTER 1 RCL g C"), "-44.2000");
    assert_eq!(m.press("f EEX D RCL CHS A RCL CHS B *"), "d     2  1");
    // 3.8 × 16.5 + 7.2 × −22.1.
    assert_eq!(m.press("1 ENTER 1 RCL g D"), "-96.4200");
    assert_eq!(m.press("RCL CHS B RCL CHS A *"), "Error 11");
}

#[test]
fn storing_by_the_stack() {
    let mut m = system();
    assert_eq!(m.press("9 ENTER 2 ENTER 1 STO g A"), "9.0000");
    assert_eq!(m.press("2 ENTER 1 RCL g A"), "9.0000");
    assert_eq!(m.press("3 ENTER 1 RCL g A"), "Error  3");
}

#[test]
fn copying_and_filling() {
    let mut m = system();
    m.press("RCL CHS A STO CHS D");
    assert_eq!(m.press("RCL CHS D"), "d     2  2");
    assert_eq!(m.press("1 ENTER 2 RCL g D"), "7.2000");
    m.press("5 STO CHS D");
    assert_eq!(m.press("2 ENTER 2 RCL g D"), "5.0000");
}

#[test]
fn transpose_product() {
    let mut m = system();
    // AᵀA for the system's A.
    assert_eq!(m.press("f EEX C RCL CHS A ENTER f CHS 5"), "C     2  2");
    assert_eq!(m.press("1 ENTER 1 RCL g C"), "16.1300");
    assert_eq!(m.press("1 ENTER 2 RCL g C"), "26.1900");
}

#[test]
fn complex_matrix_transformations() {
    let mut m = Machine::default();
    // One complex number, 1 + 2i, as a 1 × 2 matrix.
    m.press("1 ENTER 2 f SIN A f CHS 1 f RCL 1 STO A 2 STO A f RCL");
    assert_eq!(m.press("RCL CHS A f +"), "A     2  1");
    assert_eq!(m.press("2 ENTER 1 RCL g A"), "2.0000");
    assert_eq!(m.press("RCL CHS A f CHS 2"), "A     2  2");
    assert_eq!(m.press("1 ENTER 2 RCL g A"), "-2.0000");
    assert_eq!(m.press("RCL CHS A f CHS 3"), "A     2  1");
    assert_eq!(m.press("RCL CHS A g +"), "A     1  2");
}

#[test]
fn running_out_of_memory() {
    let mut m = Machine::default();
    assert_eq!(m.press("8 ENTER 8 f SIN A"), "Error 10");
    m.press("bsp");
    assert_eq!(m.press("6 ENTER 7 f SIN A"), "7.0000");
    assert_eq!(m.hold("g RCL"), "19  4  0-0");
}

// MARK: - FirmwareBehaviourTests

/// Behaviour taken from the HP-15C's own firmware, by way of sn15c-firmware.

/// FirmwareBehaviourTests.randomNumbers; named apart from StorageTests.randomNumbers.
#[test]
fn firmware_random_numbers() {
    let mut m = Machine::default();
    assert_eq!(m.press("f ENTER"), "0.1018");
    assert_eq!(m.hold("f bsp"), "1017980433");
    assert_eq!(m.press("f ENTER"), "0.7365");
    assert_eq!(m.hold("f bsp"), "7365289446");
    // The seed is the number's digits taken as a fraction.
    assert_eq!(m.press("12.5 STO ENTER RCL ENTER"), "0.1250");
}

#[test]
fn singular_matrix() {
    let mut m = Machine::default();
    m.press("f CHS 0 3 ENTER f SIN A f CHS 1 f RCL");
    m.press("1 STO A 2 STO A 3 STO A 4 STO A 5 STO A 6 STO A 7 STO A 8 STO A 9 STO A f RCL");
    // The result matrix's old descriptor shows while the key is held.
    assert_eq!(m.hold("f EEX C RCL CHS A f CHS 9"), "C     0  0");
    assert_eq!(m.display(), "-2.7420  -09");
    assert_eq!(m.hold("f bsp"), "2741999999");
    assert_eq!(m.press("RCL CHS C"), "C--   3  3");
}

#[test]
fn statistics_use_thirteen_digits() {
    let mut m = Machine::default();
    // One point gives a regression line only because of rounding in the sums.
    m.press("f GSB 2 ENTER 745.5256 S+");
    assert_eq!(m.press("f S+"), "2.0000");
}

#[test]
fn recall_arithmetic_leaves_last_x() {
    let mut m = Machine::default();
    m.press("5 STO 1 2 ENTER 3 + RCL + 1");
    assert_eq!(m.press("g ENTER"), "3.0000");
}

#[test]
fn prefix_keys() {
    let mut m = Machine::default();
    // STO f 5 is f 5, the exchange with a register, and not STO 5.
    m.press("7 STO 2 9");
    assert_eq!(m.press("STO f 4 2"), "7.0000");
    assert_eq!(m.press("RCL 2"), "9.0000");
}

#[test]
fn functions_give_the_firmwares_last_digits() {
    let mut m = Machine::default();
    // The real machine works to thirteen digits, and is now and then one out in the tenth.
    assert_eq!(m.press("f 7 9 g 8 .71 g COS"), "0.781298118");
    m.press("f bsp");
    assert_eq!(m.calculator.x, Value::Number(DecimalFloat::new(false, 7_812_981_175, -1)));
    assert_eq!(m.press("g 7 78.570766 TAN"), "4.946420426");
    // A third of an hour is twenty minutes, not nineteen minutes and sixty seconds.
    assert_eq!(m.press("f 7 4 3 1/x f 2"), "0.2000");
}

#[test]
fn a_number_keyed_in_too_small_is_zero() {
    let mut m = Machine::default();
    assert_eq!(m.press(".017 EEX 99 CHS"), "0.0000");
    assert_eq!(m.press("5 ENTER"), "5.0000");
}

#[test]
fn large_angles_use_the_calculators_pi() {
    let mut m = Machine::default();
    assert_eq!(m.press("g 8 3.141592654 SIN"), "-4.1000  -10");
}

// MARK: - SelfTestTests

/// ON `×`, the self-test, which ends with everything on the glass lit.

/// Off, then ON held while `×` goes down, then both let go.
fn self_tested(calc: &mut Calculator) {
    calc.press(Key::On);
    calc.key_down(Key::On);
    calc.key_down(Key::Multiply);
    calc.key_up();
}

#[test]
fn on_with_multiply_lights_everything() {
    let mut calc = Calculator::default();
    self_tested(&mut calc);
    let lcd = calc.lcd();
    assert_eq!(lcd.text(), "-8,8,8,8,8,8,8,8,8,8,");
    assert_eq!(lcd, Lcd::everything_lit());
    assert!(lcd.begin && lcd.dmy && lcd.user && lcd.prgm);
}

#[test]
fn the_next_key_only_clears_it() {
    let mut calc = Calculator::default();
    calc.press(Key::D7);
    calc.press(Key::Enter);
    let before = calc.lcd();
    self_tested(&mut calc);
    calc.press(Key::D5);
    assert_eq!(calc.lcd(), before);
    calc.press(Key::D5);
    assert_ne!(calc.lcd(), before);
}

#[test]
fn on_switches_off_from_it() {
    let mut calc = Calculator::default();
    self_tested(&mut calc);
    calc.press(Key::On);
    assert!(!calc.is_on);
    calc.press(Key::On);
    assert_ne!(calc.lcd(), Lcd::everything_lit());
}

#[test]
fn multiply_without_on_held_is_ordinary() {
    let mut calc = Calculator::default();
    calc.press(Key::On);
    calc.press(Key::On);
    calc.press(Key::Multiply);
    assert_ne!(calc.lcd(), Lcd::everything_lit());
}
