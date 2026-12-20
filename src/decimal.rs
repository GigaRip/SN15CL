// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! An HP-15C number: ±d.ddddddddd × 10^exponent, with a ten-digit mantissa and a
//! two-digit exponent. Arithmetic is exact decimal, rounded half-up to ten digits,
//! not IEEE binary. (Port of DecimalFloat.swift.)

use crate::calculator::{Lcd, LcdCell};
use crate::dd::Dd;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DecimalFloat {
    pub negative: bool,
    /// Zero, or ten digits in 1_000_000_000...9_999_999_999.
    pub mantissa: u64,
    /// Power of ten of the leading mantissa digit, -99...99.
    pub exponent: i32,
}

impl DecimalFloat {
    pub const ZERO: DecimalFloat = DecimalFloat { negative: false, mantissa: 0, exponent: 0 };
    pub const ONE: DecimalFloat = DecimalFloat { negative: false, mantissa: 1_000_000_000, exponent: 0 };
    pub const PI: DecimalFloat = DecimalFloat { negative: false, mantissa: 3_141_592_654, exponent: 0 };
    pub const LARGEST: DecimalFloat = DecimalFloat { negative: false, mantissa: 9_999_999_999, exponent: 99 };

    pub const fn new(negative: bool, mantissa: u64, exponent: i32) -> DecimalFloat {
        DecimalFloat { negative, mantissa, exponent }
    }

    pub fn is_zero(self) -> bool {
        self.mantissa == 0
    }

    pub fn negated(self) -> DecimalFloat {
        if self.is_zero() {
            self
        } else {
            DecimalFloat::new(!self.negative, self.mantissa, self.exponent)
        }
    }

    pub fn magnitude(self) -> DecimalFloat {
        DecimalFloat::new(false, self.mantissa, self.exponent)
    }

    /// -1, 0 or 1.
    pub fn sign(self) -> i32 {
        if self.is_zero() {
            0
        } else if self.negative {
            -1
        } else {
            1
        }
    }

    pub fn pow10(n: i32) -> u128 {
        let mut result = 1u128;
        for _ in 0..n {
            result *= 10;
        }
        result
    }

    /// Rounds `coefficient × 10^scale` to ten digits. Overflow clamps to
    /// ±9.999999999 × 10^99; underflow becomes zero.
    pub fn make(negative: bool, coefficient: u128, scale: i32) -> (DecimalFloat, bool) {
        if coefficient == 0 {
            return (DecimalFloat::ZERO, false);
        }
        let mut coefficient = coefficient;
        let mut scale = scale;
        let mut count = 0;
        let mut probe = coefficient;
        while probe != 0 {
            probe /= 10;
            count += 1;
        }
        if count > 10 {
            let divisor = DecimalFloat::pow10(count - 10);
            let remainder = coefficient % divisor;
            coefficient /= divisor;
            if remainder * 2 >= divisor {
                coefficient += 1;
            }
            scale += count - 10;
            if coefficient == DecimalFloat::pow10(10) {
                coefficient /= 10;
                scale += 1;
            }
        } else if count < 10 {
            coefficient *= DecimalFloat::pow10(10 - count);
            scale -= 10 - count;
        }
        let exponent = scale + 9;
        if exponent > 99 {
            return (DecimalFloat::new(negative, 9_999_999_999, 99), true);
        }
        if exponent < -99 {
            return (DecimalFloat::ZERO, false);
        }
        (DecimalFloat::new(negative, coefficient as u64, exponent), false)
    }

    // MARK: - Arithmetic

    pub fn add(a: DecimalFloat, b: DecimalFloat) -> (DecimalFloat, bool) {
        if a.is_zero() {
            return (b, false);
        }
        if b.is_zero() {
            return (a, false);
        }
        let (big, small) = if a.exponent >= b.exponent { (a, b) } else { (b, a) };
        let gap = big.exponent - small.exponent;
        // Beyond this the smaller operand cannot reach the rounding digit.
        if gap > 20 {
            return (big, false);
        }
        let big_coefficient = (big.mantissa as u128) * DecimalFloat::pow10(gap);
        let small_coefficient = small.mantissa as u128;
        let scale = small.exponent - 9;
        if big.negative == small.negative {
            DecimalFloat::make(big.negative, big_coefficient + small_coefficient, scale)
        } else if big_coefficient >= small_coefficient {
            DecimalFloat::make(big.negative, big_coefficient - small_coefficient, scale)
        } else {
            DecimalFloat::make(small.negative, small_coefficient - big_coefficient, scale)
        }
    }

    pub fn subtract(a: DecimalFloat, b: DecimalFloat) -> (DecimalFloat, bool) {
        DecimalFloat::add(a, b.negated())
    }

    pub fn multiply(a: DecimalFloat, b: DecimalFloat) -> (DecimalFloat, bool) {
        DecimalFloat::make(
            a.negative != b.negative,
            (a.mantissa as u128) * (b.mantissa as u128),
            a.exponent + b.exponent - 18,
        )
    }

    /// Returns None when dividing by zero.
    pub fn divide(a: DecimalFloat, b: DecimalFloat) -> Option<(DecimalFloat, bool)> {
        if b.is_zero() {
            return None;
        }
        Some(DecimalFloat::make(
            a.negative != b.negative,
            (a.mantissa as u128) * DecimalFloat::pow10(20) / (b.mantissa as u128),
            a.exponent - b.exponent - 20,
        ))
    }

    /// Returns None for a negative argument.
    pub fn square_root(self) -> Option<DecimalFloat> {
        if self.negative {
            return None;
        }
        if self.is_zero() {
            return Some(DecimalFloat::ZERO);
        }
        let mut coefficient = self.mantissa as u128;
        let mut scale = self.exponent - 9;
        if scale % 2 != 0 {
            coefficient *= 10;
            scale -= 1;
        }
        coefficient *= DecimalFloat::pow10(20);
        let mut root = (coefficient as f64).sqrt() as u128;
        while root * root > coefficient {
            root -= 1;
        }
        while (root + 1) * (root + 1) <= coefficient {
            root += 1;
        }
        Some(DecimalFloat::make(false, root, scale / 2 - 10).0)
    }

    /// -1, 0 or 1 as `a` is less than, equal to or greater than `b`.
    pub fn compare(a: DecimalFloat, b: DecimalFloat) -> Ordering {
        if a.sign() != b.sign() {
            return if a.sign() < b.sign() { Ordering::Less } else { Ordering::Greater };
        }
        if a.is_zero() {
            return Ordering::Equal;
        }
        let mut larger = 0;
        if a.exponent != b.exponent {
            larger = if a.exponent > b.exponent { 1 } else { -1 };
        } else if a.mantissa != b.mantissa {
            larger = if a.mantissa > b.mantissa { 1 } else { -1 };
        }
        if larger == 0 {
            return Ordering::Equal;
        }
        let signed = if a.negative { -larger } else { larger };
        if signed > 0 {
            Ordering::Greater
        } else {
            Ordering::Less
        }
    }

    // MARK: - Parts

    /// The whole part, keeping the sign.
    pub fn integer_part(self) -> DecimalFloat {
        if self.exponent < 0 {
            return DecimalFloat::ZERO;
        }
        if self.exponent >= 9 {
            return self;
        }
        let unit = DecimalFloat::pow10(9 - self.exponent) as u64;
        DecimalFloat::new(self.negative, self.mantissa / unit * unit, self.exponent)
    }

    /// What is left after the whole part is taken away, keeping the sign.
    pub fn fractional_part(self) -> DecimalFloat {
        DecimalFloat::subtract(self, self.integer_part()).0
    }

    pub fn is_integer(self) -> bool {
        self.fractional_part().is_zero()
    }

    /// The whole part of the magnitude, or None if it is too large for an i64.
    pub fn integer_magnitude(self) -> Option<i64> {
        if self.exponent < 0 {
            return Some(0);
        }
        if self.exponent > 17 {
            return None;
        }
        if self.exponent <= 9 {
            i64::try_from(self.mantissa / DecimalFloat::pow10(9 - self.exponent) as u64).ok()
        } else {
            i64::try_from((self.mantissa as u128) * DecimalFloat::pow10(self.exponent - 9)).ok()
        }
    }

    /// The whole part with its sign, or None if it is too large for an i64.
    pub fn integer_value(self) -> Option<i64> {
        self.integer_magnitude()
            .map(|m| if self.negative { -m } else { m })
    }

    /// The mantissa's ten digits rounded to `digits` significant ones.
    pub fn rounded_significant_digits(self, digits: i32) -> DecimalFloat {
        if self.is_zero() || digits >= 10 {
            return self;
        }
        let unit = DecimalFloat::pow10(10 - digits.max(1)) as u64;
        let rounded = (self.mantissa + unit / 2) / unit * unit;
        DecimalFloat::make(self.negative, rounded as u128, self.exponent - 9).0
    }

    /// Rounded to `places` digits after the decimal point.
    pub fn rounded_decimal_places(self, places: i32) -> DecimalFloat {
        if self.is_zero() {
            return self;
        }
        let digits = self.exponent + 1 + places;
        if digits >= 10 {
            return self;
        }
        if digits < 0 {
            return DecimalFloat::ZERO;
        }
        if digits == 0 {
            // Only the digit before the first one can come out of the rounding.
            return if self.mantissa >= 5_000_000_000 {
                DecimalFloat::new(self.negative, 1_000_000_000, self.exponent + 1)
            } else {
                DecimalFloat::ZERO
            };
        }
        self.rounded_significant_digits(digits)
    }

    // MARK: - Conversion

    pub fn dd(self) -> Dd {
        if self.is_zero() {
            return Dd::ZERO;
        }
        let coefficient = Dd::new(self.mantissa as f64);
        let power = self.exponent - 9;
        let size = if power >= 0 {
            coefficient * Dd::powers_of_ten()[power as usize]
        } else {
            coefficient / Dd::powers_of_ten()[(-power) as usize]
        };
        if self.negative {
            size.negated()
        } else {
            size
        }
    }

    pub fn double(self) -> f64 {
        self.dd().hi
    }

    /// The ten-digit number nearest to `value`. Past the largest number it is the
    /// largest number, with `overflow` set; too small to hold, it is zero.
    pub fn rounded_dd(value: Dd) -> (DecimalFloat, bool) {
        if value.hi.is_nan() || value.hi == 0.0 {
            return (DecimalFloat::ZERO, false);
        }
        let negative = value.hi < 0.0;
        let largest = DecimalFloat::new(negative, 9_999_999_999, 99);
        if value.hi.is_infinite() {
            return (largest, true);
        }
        let size = value.magnitude();
        let mut exponent = size.hi.log10().floor() as i32;
        if exponent > 110 {
            return (largest, true);
        }
        if exponent < -110 {
            return (DecimalFloat::ZERO, false);
        }

        let scaled = |exponent: i32| -> Dd {
            let power = exponent - 9;
            if power >= 0 {
                size / Dd::powers_of_ten()[power as usize]
            } else {
                size * Dd::powers_of_ten()[(-power) as usize]
            }
        };
        let mut digits = scaled(exponent);
        if digits < Dd::new(1e9) {
            exponent -= 1;
            digits = scaled(exponent);
        } else if !(digits < Dd::new(1e10)) {
            exponent += 1;
            digits = scaled(exponent);
        }
        let mut whole = digits.hi.round();
        let fraction = (digits.hi - whole) + digits.lo;
        if fraction >= 0.5 {
            whole += 1.0;
        } else if fraction < -0.5 {
            whole -= 1.0;
        }
        DecimalFloat::make(negative, whole as u128, exponent - 9)
    }

    pub fn rounded_double(value: f64) -> (DecimalFloat, bool) {
        DecimalFloat::rounded_dd(Dd::new(value))
    }

    // MARK: - Display

    pub fn cells(self, format: Format, places: i32) -> Vec<LcdCell> {
        match format {
            Format::Fix => match self.fixed_parts(places) {
                Some(fixed) => DecimalFloat::layout(self.negative, &fixed.0, &fixed.1, None, true),
                None => self.scientific_cells(places),
            },
            Format::Sci => self.scientific_cells(places),
            Format::Eng => self.engineering_cells(places),
        }
    }

    /// The number rounded for FIX, or None if it needs an exponent: too large for the
    /// display, or so small that every digit shown would be zero.
    fn fixed_parts(self, places: i32) -> Option<(String, String)> {
        if self.is_zero() {
            return Some(("0".to_string(), "0".repeat(places.max(0) as usize)));
        }
        if self.exponent >= 10 {
            return None;
        }
        let mut places = places.min(10 - (self.exponent + 1).max(1));
        let drop = 9 - self.exponent - places;
        if drop > 10 {
            return None;
        }
        let divisor = DecimalFloat::pow10(drop) as u64;
        let rounded = (self.mantissa + divisor / 2) / divisor;
        if rounded == 0 {
            return None;
        }
        let mut text = rounded.to_string();
        if text.len() > 10 {
            if places <= 0 {
                return None;
            }
            text.pop();
            places -= 1;
        }
        if (places + 1) as usize > text.len() {
            text.insert_str(0, &"0".repeat((places + 1) as usize - text.len()));
        }
        let split = text.len().saturating_sub(places.max(0) as usize);
        Some((text[..split].to_string(), text[split..].to_string()))
    }

    /// Scientific notation rounds to `places` decimals but has room to show only six.
    fn scientific_cells(self, places: i32) -> Vec<LcdCell> {
        if self.is_zero() {
            return DecimalFloat::layout(
                false,
                "0",
                &"0".repeat(places.min(6).max(0) as usize),
                Some((false, "00".to_string())),
                true,
            );
        }
        let (digits, exponent, unrounded) = self.rounded_mantissa(places + 1);
        let text = DecimalFloat::padded(digits, 10);
        let fraction_len = if unrounded { 6 } else { places.min(6) };
        DecimalFloat::layout(
            self.negative,
            &text[..1],
            &text[1..1 + fraction_len as usize],
            Some((exponent < 0, DecimalFloat::padded(exponent.unsigned_abs() as u64, 2))),
            true,
        )
    }

    /// Engineering notation shows `places` digits after the first, with the exponent a multiple of three.
    fn engineering_cells(self, places: i32) -> Vec<LcdCell> {
        if self.is_zero() {
            return DecimalFloat::layout(
                false,
                "0",
                &"0".repeat(places.min(6).max(0) as usize),
                Some((false, "00".to_string())),
                true,
            );
        }
        let (digits, exponent, unrounded) = self.rounded_mantissa(places + 1);
        let text = DecimalFloat::padded(digits, 10);
        // Floor division, so that negative exponents also step down to a multiple of three.
        let shown = exponent - ((exponent % 3) + 3) % 3;
        let integer_digits = exponent - shown + 1;
        let total = if unrounded {
            7
        } else {
            (places + 1).max(integer_digits).min(7)
        };
        DecimalFloat::layout(
            self.negative,
            &text[..integer_digits as usize],
            &text[integer_digits as usize..total as usize],
            Some((shown < 0, DecimalFloat::padded(shown.unsigned_abs() as u64, 2))),
            true,
        )
    }

    /// The mantissa rounded to a number of significant digits, with the exponent that
    /// goes with it. A number that would round up out of range is left unrounded, and is
    /// then shown with all seven digits the display has room for.
    fn rounded_mantissa(self, significant_digits: i32) -> (u64, i32, bool) {
        let count = significant_digits.clamp(1, 10);
        let unit = DecimalFloat::pow10(10 - count) as u64;
        let mut digits = (self.mantissa + unit / 2) / unit * unit;
        let mut exponent = self.exponent;
        if digits >= 10_000_000_000 {
            if exponent == 99 {
                return (self.mantissa, exponent, true);
            } else {
                digits /= 10;
                exponent += 1;
            }
        }
        (digits, exponent, false)
    }

    pub fn padded(value: u64, width: i32) -> String {
        let text = value.to_string();
        "0".repeat((width - text.len() as i32).max(0) as usize) + &text
    }

    /// Left-justified mantissa with digit separators, plus an optional exponent in the last three cells.
    pub fn layout(
        negative: bool,
        integer: &str,
        fraction: &str,
        exponent: Option<(bool, String)>,
        shows_point: bool,
    ) -> Vec<LcdCell> {
        let mut cells = vec![LcdCell::BLANK; Lcd::CELL_COUNT];
        if negative {
            cells[0].char = '-';
        }
        let last = if exponent.is_none() { 10 } else { 7 };
        let mut position = 1;
        let integer_digits: Vec<char> = integer.chars().collect();
        for (index, &digit) in integer_digits.iter().enumerate() {
            if position > last {
                break;
            }
            cells[position].char = digit;
            let remaining = integer_digits.len() - 1 - index;
            if remaining == 0 {
                cells[position].dot = shows_point;
            } else if remaining % 3 == 0 {
                cells[position].comma = true;
            }
            position += 1;
        }
        for digit in fraction.chars() {
            if position > last {
                break;
            }
            cells[position].char = digit;
            position += 1;
        }
        if let Some((exponent_negative, exponent_digits)) = exponent {
            if exponent_negative {
                cells[8].char = '-';
            }
            let digits: Vec<char> = exponent_digits.chars().collect();
            let start = digits.len().saturating_sub(2);
            for (offset, &digit) in digits[start..].iter().enumerate() {
                cells[9 + offset] = LcdCell { char: digit, ..LcdCell::BLANK };
            }
        }
        cells
    }
}

impl From<i64> for DecimalFloat {
    fn from(value: i64) -> Self {
        DecimalFloat::make(value < 0, value.unsigned_abs() as u128, 0).0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    Fix,
    Sci,
    Eng,
}

/// Keystrokes of a number while it is being keyed in.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NumberEntry {
    /// Digits as typed, with at most one ".".
    pub mantissa: String,
    pub negative: bool,
    /// Two exponent digits once EEX has been pressed.
    pub exponent: Option<String>,
    pub exponent_negative: bool,
}

impl NumberEntry {
    fn parts(&self) -> (String, String) {
        let pieces: Vec<&str> = self.mantissa.split('.').collect();
        let integer = pieces.first().copied().unwrap_or("");
        (
            if integer.is_empty() { "0".to_string() } else { integer.to_string() },
            if pieces.len() > 1 { pieces[1].to_string() } else { String::new() },
        )
    }

    pub fn digit_count(&self) -> usize {
        self.mantissa.chars().filter(|c| c.is_numeric()).count()
    }

    pub fn integer_digit_count(&self) -> usize {
        self.parts().0.chars().count()
    }

    pub fn value(&self) -> DecimalFloat {
        self.evaluated().0
    }

    /// The number keyed so far, and whether it has gone past 9.999999999 × 10^99.
    pub fn evaluated(&self) -> (DecimalFloat, bool) {
        let (integer, fraction) = self.parts();
        let mut scale = -(fraction.len() as i32);
        if let Some(exponent) = &self.exponent {
            let power = exponent.parse::<i32>().unwrap_or(0);
            scale += if self.exponent_negative { -power } else { power };
        }
        let coefficient = format!("{}{}", integer, fraction).parse::<u128>().unwrap_or(0);
        DecimalFloat::make(self.negative, coefficient, scale)
    }

    pub fn cells(&self) -> Vec<LcdCell> {
        let (mut integer, mut fraction) = self.parts();
        if self.exponent.is_some() {
            // Digits that would run into the exponent field are hidden but kept.
            integer = integer.chars().take(7).collect();
            fraction = fraction.chars().take(7 - integer.chars().count()).collect();
        }
        // No decimal point shows until the point key has been pressed.
        DecimalFloat::layout(
            self.negative,
            &integer,
            &fraction,
            self.exponent.as_ref().map(|e| (self.exponent_negative, e.clone())),
            self.mantissa.contains('.'),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn make_rounds_half_up_to_ten_digits() {
        // 12345678905 × 10^0 = 1.2345678905e10, rounds half-up to 1.234567891e10.
        let (v, overflow) = DecimalFloat::make(false, 12345678905, 0);
        assert_eq!(v.mantissa, 1_234_567_891);
        assert_eq!(v.exponent, 10);
        assert!(!overflow);
    }

    #[test]
    fn make_clamps_overflow() {
        let (v, overflow) = DecimalFloat::make(false, 1, 100);
        assert!(overflow);
        assert_eq!(v, DecimalFloat::LARGEST);
        let (v, _) = DecimalFloat::make(false, 1, -110);
        assert!(v.is_zero());
    }

    #[test]
    fn add_and_subtract() {
        let a = DecimalFloat::new(false, 1_000_000_000, 0); // 1
        let b = DecimalFloat::new(false, 2_000_000_000, 0); // 2
        assert_eq!(DecimalFloat::add(a, b).0, DecimalFloat::new(false, 3_000_000_000, 0));
        assert_eq!(DecimalFloat::subtract(b, a).0, a);
        // Different exponents align on the larger.
        let c = DecimalFloat::new(false, 1_000_000_000, -2); // 0.01
        assert_eq!(DecimalFloat::add(a, c).0, DecimalFloat::new(false, 1_010_000_000, 0));
    }

    #[test]
    fn multiply_and_divide() {
        let a = DecimalFloat::new(false, 2_000_000_000, 0);
        let b = DecimalFloat::new(false, 5_000_000_000, 0);
        // 2 × 5 = 10 = 1.0 × 10^1 → mantissa 1_000_000_000, exponent 1.
        assert_eq!(DecimalFloat::multiply(a, b).0, DecimalFloat::new(false, 1_000_000_000, 1));
        // 2 ÷ 5 = 0.4 = 4.0 × 10^-1 → mantissa 4_000_000_000, exponent -1.
        assert_eq!(DecimalFloat::divide(a, b).unwrap().0, DecimalFloat::new(false, 4_000_000_000, -1));
        assert!(DecimalFloat::divide(a, DecimalFloat::ZERO).is_none());
    }

    #[test]
    fn square_root_of_two() {
        let two = DecimalFloat::new(false, 2_000_000_000, 0);
        let root = two.square_root().unwrap();
        assert_eq!(root.mantissa, 1_414_213_562);
    }

    #[test]
    fn compare_orders() {
        use std::cmp::Ordering::*;
        let one = DecimalFloat::ONE;
        let two = DecimalFloat::new(false, 2_000_000_000, 0);
        let minus_one = DecimalFloat::new(true, 1_000_000_000, 0);
        assert_eq!(DecimalFloat::compare(one, two), Less);
        assert_eq!(DecimalFloat::compare(two, one), Greater);
        assert_eq!(DecimalFloat::compare(one, minus_one), Greater);
        assert_eq!(DecimalFloat::compare(DecimalFloat::ZERO, DecimalFloat::ZERO), Equal);
    }

    #[test]
    fn fixed_and_scientific_display() {
        // 3.14 in FIX 2 shows as 3.14 with the point after the first digit.
        let pi = DecimalFloat::PI;
        let cells = pi.cells(Format::Fix, 2);
        let lcd = Lcd { cells, ..Lcd::default() };
        assert_eq!(lcd.text(), "3.14");
        // 123456 in FIX 2 shows with digit separators.
        let big = DecimalFloat::new(false, 1_234_560_000, 5);
        let cells = big.cells(Format::Fix, 2);
        let lcd = Lcd { cells, ..Lcd::default() };
        assert_eq!(lcd.text(), "123,456.00");
    }

    #[test]
    fn number_entry_evaluates() {
        let entry = NumberEntry {
            mantissa: "12.5".to_string(),
            negative: true,
            exponent: Some("3".to_string()),
            exponent_negative: false,
        };
        // -12.5 × 10^3 = -12500 = -1.25 × 10^4 → mantissa 1_250_000_000, exponent 4.
        assert_eq!(entry.value(), DecimalFloat::new(true, 1_250_000_000, 4));
    }
}
