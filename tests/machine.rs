// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

#![allow(dead_code)]

//! Drives the calculator by key names, as the manual's examples are written.
//! (Port of the Machine harness in SN15CTests/CalculatorTests.swift.)
//!
//! Shifted functions are written as the shift followed by the key's primary legend, so
//! `g sqrt` is x². A run of digits, such as `123.4`, is keyed one key at a time. `A` to
//! `E` are the top row's first five keys.

use sn15c::calculator::{Calculator, Key};

/// Maps a key's face name to the key, as the handbook writes it.
fn name_to_key(name: &str) -> Option<Key> {
    Some(match name {
        "0" => Key::D0,
        "1" => Key::D1,
        "2" => Key::D2,
        "3" => Key::D3,
        "4" => Key::D4,
        "5" => Key::D5,
        "6" => Key::D6,
        "7" => Key::D7,
        "8" => Key::D8,
        "9" => Key::D9,
        "." => Key::Dot,
        "ENTER" => Key::Enter,
        "+" => Key::Add,
        "-" => Key::Subtract,
        "*" => Key::Multiply,
        "/" => Key::Divide,
        "f" => Key::ShiftF,
        "g" => Key::ShiftG,
        "STO" => Key::Sto,
        "RCL" => Key::Rcl,
        "CHS" => Key::Chs,
        "EEX" => Key::Eex,
        "sqrt" => Key::Sqrt,
        "ex" => Key::Ex,
        "10x" => Key::Tenx,
        "yx" => Key::Yx,
        "1/x" => Key::Inv,
        "SST" => Key::Sst,
        "GTO" => Key::Gto,
        "SIN" => Key::Sin,
        "COS" => Key::Cos,
        "TAN" => Key::Tan,
        "R/S" => Key::Rs,
        "GSB" => Key::Gsb,
        "Rdn" => Key::RollDown,
        "x<>y" => Key::Swap,
        "bsp" => Key::Bsp,
        "S+" => Key::SigmaPlus,
        "ON" => Key::On,
        "A" => Key::Sqrt,
        "B" => Key::Ex,
        "C" => Key::Tenx,
        "D" => Key::Yx,
        "E" => Key::Inv,
        _ => return None,
    })
}

pub struct Machine {
    pub calculator: Calculator,
}

impl Default for Machine {
    fn default() -> Machine {
        Machine {
            calculator: Calculator::default(),
        }
    }
}

impl Machine {
    /// Splits a key sequence into keys. A token that is not a whole name is read one
    /// character at a time, so `123.4` keys the digits and the point in turn. A token
    /// that maps to nothing is a mistake in the test itself, and stops it.
    pub fn keys(text: &str) -> Vec<Key> {
        let mut keys = vec![];
        for token in text.split(' ').filter(|token| !token.is_empty()) {
            if let Some(key) = name_to_key(token) {
                keys.push(key);
            } else {
                let digits: Vec<Key> = token.chars().filter_map(|ch| name_to_key(&ch.to_string())).collect();
                assert_eq!(digits.len(), token.chars().count(), "\"{}\" in \"{}\" is not a key name.", token, text);
                keys.extend(digits);
            }
        }
        keys
    }

    /// Presses the keys, running any program they start to its end, and returns the display.
    pub fn press(&mut self, text: &str) -> String {
        for key in Machine::keys(text) {
            self.calculator.press(key);
            self.finish();
        }
        self.display()
    }

    /// Runs any program that is running or paused, up to the step limit.
    pub fn finish(&mut self) {
        let mut steps = 0;
        while (self.calculator.running || self.calculator.pausing) && steps < 2_000_000 {
            if self.calculator.pausing {
                self.calculator.pausing = false;
                self.calculator.running = true;
            }
            self.calculator.step();
            steps += 1;
        }
    }

    /// What the display shows while the last of the keys is held down.
    pub fn hold(&mut self, text: &str) -> String {
        let keys = Machine::keys(text);
        let last = *keys.last().expect("hold needs at least one key");
        for &key in &keys[..keys.len() - 1] {
            self.calculator.press(key);
        }
        self.calculator.key_down(last);
        let shown = self.display();
        self.calculator.key_up();
        self.finish();
        shown
    }

    /// The display, trimmed as `Lcd::text` renders it.
    pub fn display(&self) -> String {
        self.calculator.lcd().text()
    }

    /// The imaginary part of X, as f (i) shows it.
    pub fn imaginary(&mut self) -> String {
        self.hold("f COS")
    }
}