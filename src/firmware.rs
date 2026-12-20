// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The mathematics of the HP-15C as its firmware does it: thirteen-digit decimal
//! arithmetic, the digit-by-digit kernels built on it, and the functions that use them.
//! Everything here is integer arithmetic that follows the microcode step by step, so
//! the answers agree with the calculator in every digit. (Port of Firmware.swift.)

use crate::decimal::DecimalFloat;
use std::fmt;

/// An Error display. `code` is the number shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: i32,
}

impl Failure {
    /// Error 0: an improper mathematical operation.
    pub const IMPROPER_OPERATION: Failure = Failure { code: 0 };
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Error {}", self.code)
    }
}

impl std::error::Error for Failure {}

/// What a Complex-mode function leaves in X.
#[derive(Clone, Debug, PartialEq)]
pub struct ComplexResult {
    pub re: DecimalFloat,
    pub im: DecimalFloat,
    /// Set when either part went past 9.999999999 × 10^99 and was held there.
    pub overflow: bool,
    /// The number of the Error shown, if any. The parts are then X as it was.
    pub error: Option<i32>,
}

/// The unit of angles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AngleMode {
    Degrees,
    Radians,
    Grads,
}

/// A number as the firmware holds it part-way through a calculation: a sign, a
/// thirteen-digit mantissa and a power of ten. A ten-digit number is the same with
/// the last three digits zero. The sign and the exponent of a zero are kept as the
/// firmware leaves them, because a few routines look at them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Number {
    pub negative: bool,
    /// Zero, or thirteen digits in 1_000_000_000_000...9_999_999_999_999.
    pub mantissa: u64,
    /// Power of ten of the leading mantissa digit.
    pub exponent: i32,
}

pub const TEN_TO_12: u64 = 1_000_000_000_000;
pub const TEN_TO_13: u64 = 10_000_000_000_000;
pub const TEN_TO_14: u64 = 100_000_000_000_000;

impl Number {
    pub const ZERO: Number = Number { negative: false, mantissa: 0, exponent: 0 };
    pub const ONE: Number = Number { negative: false, mantissa: TEN_TO_12, exponent: 0 };
    pub const MINUS_ONE: Number = Number { negative: true, mantissa: TEN_TO_12, exponent: 0 };
    pub const TWO: Number = Number { negative: false, mantissa: 2 * TEN_TO_12, exponent: 0 };
    pub const FOUR: Number = Number { negative: false, mantissa: 4 * TEN_TO_12, exponent: 0 };
    pub const HALF: Number = Number { negative: false, mantissa: 5 * TEN_TO_12, exponent: -1 };
    pub const NINETY: Number = Number { negative: false, mantissa: 9 * TEN_TO_12, exponent: 1 };
    /// Ninety with its exponent one lower, as the degree conversions use it.
    pub const NINE: Number = Number { negative: false, mantissa: 9 * TEN_TO_12, exponent: -1 };

    pub const fn new(negative: bool, mantissa: u64, exponent: i32) -> Number {
        Number { negative, mantissa, exponent }
    }

    /// A ten-digit number, exactly.
    pub fn from_decimal(value: &DecimalFloat) -> Number {
        if value.is_zero() {
            return Number::ZERO;
        }
        Number {
            negative: value.negative,
            mantissa: value.mantissa * 1000,
            exponent: value.exponent,
        }
    }

    pub fn is_zero(self) -> bool {
        self.mantissa == 0
    }

    /// The ten leading digits as a stored number. The last three digits are dropped,
    /// not rounded, and the exponent must already be in range.
    pub fn decimal_float(self) -> DecimalFloat {
        let digits = self.mantissa / 1000;
        if digits == 0 {
            return DecimalFloat::ZERO;
        }
        DecimalFloat::new(self.negative, digits, self.exponent)
    }

    /// The sign changed, even that of a zero.
    pub fn sign_flipped(self) -> Number {
        Number::new(!self.negative, self.mantissa, self.exponent)
    }

    /// The number with the opposite sign. Zero stays a plain zero.
    pub fn negated(self) -> Number {
        if self.is_zero() {
            Number::ZERO
        } else {
            self.sign_flipped()
        }
    }

    /// The sign cleared.
    pub fn magnitude(self) -> Number {
        Number::new(false, self.mantissa, self.exponent)
    }

    /// The same digits and exponent with the sign given.
    pub fn with_sign(self, negative: bool) -> Number {
        Number::new(negative, self.mantissa, self.exponent)
    }

    /// Powers of ten that fit in 64 bits.
    pub fn powers_of_ten() -> [u64; 20] {
        let mut powers = [0u64; 20];
        powers[0] = 1;
        let mut i = 1;
        while i < 20 {
            powers[i] = powers[i - 1] * 10;
            i += 1;
        }
        powers
    }

    /// `value` with its last `count` digits dropped.
    pub fn dropping_digits(value: u64, count: i32) -> u64 {
        if count < 20 {
            value / Number::powers_of_ten()[count as usize]
        } else {
            0
        }
    }

    /// `a - b` in a fourteen-digit register, where a borrow off the top is lost.
    pub fn subtract_in14_digits(a: u64, b: u64) -> u64 {
        (a % TEN_TO_14 + TEN_TO_14 - b % TEN_TO_14) % TEN_TO_14
    }

    /// Division rounding toward minus infinity.
    pub fn floor_divide(a: i32, b: i32) -> i32 {
        let quotient = a / b;
        if a % b != 0 && (a < 0) != (b < 0) {
            quotient - 1
        } else {
            quotient
        }
    }

    /// Exponents live in a three-digit ten's complement field, so they wrap around
    /// outside -500...499.
    pub fn wrap_exponent(exponent: i32) -> i32 {
        let shifted = (exponent + 500) % 1000;
        (if shifted < 0 { shifted + 1000 } else { shifted }) - 500
    }

    /// Turns the raw result of an operation, of up to fourteen digits, into a number
    /// of thirteen digits: one digit is dropped from the right if there are fourteen,
    /// and leading zeros are shifted out. A zero result keeps the exponent it has.
    pub fn normalized(negative: bool, raw: u64, exponent: i32) -> Number {
        let mut value = raw;
        let mut exponent = exponent;
        if value >= TEN_TO_13 {
            value /= 10;
            exponent += 1;
        }
        if value == 0 {
            return Number::new(false, 0, Number::wrap_exponent(exponent));
        }
        while value < TEN_TO_12 {
            value *= 10;
            exponent -= 1;
        }
        Number::new(negative, value, Number::wrap_exponent(exponent))
    }

    /// Rounded half up to ten digits, the value every arithmetic routine also leaves
    /// for storing. The exponent is not checked.
    pub fn rounded_to_ten(self) -> Number {
        let mut digits = self.mantissa / 1000;
        let mut exponent = self.exponent;
        if self.mantissa % 1000 >= 500 {
            digits += 1;
            if digits == 10_000_000_000 {
                digits = 1_000_000_000;
                exponent += 1;
            }
        }
        if digits == 0 {
            return Number::ZERO;
        }
        Number::new(self.negative, digits * 1000, exponent)
    }

    /// The range check of a ten-digit result: past the largest number it becomes the
    /// largest number with `overflow` set, and too small to hold it becomes zero.
    pub fn range_checked(self, overflow: &mut bool) -> Number {
        if self.mantissa == 0 {
            return Number::ZERO;
        }
        if self.exponent > 99 {
            *overflow = true;
            return Number::new(self.negative, 9_999_999_999_000, 99);
        }
        if self.exponent < -99 {
            return Number::ZERO;
        }
        self
    }

    /// The sum. The smaller number is shifted right to line up with the larger one and
    /// loses the digits that fall off. When the signs differ the larger number first
    /// gains a fourteenth digit, and the smaller one is rounded away from zero as it
    /// is shifted.
    pub fn add(x: Number, y: Number) -> Number {
        if x.mantissa == 0 {
            return Number::normalized(y.negative, y.mantissa, y.exponent);
        }
        if y.mantissa == 0 {
            return Number::normalized(x.negative, x.mantissa, x.exponent);
        }
        let (small, big) = if y.exponent < x.exponent {
            (y, x)
        } else if x.exponent < y.exponent {
            (x, y)
        } else if x.mantissa < y.mantissa {
            (x, y)
        } else {
            (y, x)
        };
        let mut shift = big.exponent - small.exponent;
        let exponent = big.exponent;
        if small.negative == big.negative {
            let shifted = if shift < 13 {
                small.mantissa / Number::powers_of_ten()[shift as usize]
            } else {
                0
            };
            return Number::normalized(big.negative, big.mantissa + shifted, exponent);
        }
        if shift == 0 {
            return Number::normalized(big.negative, big.mantissa - small.mantissa, exponent);
        }
        shift -= 1;
        let mut taken = 0u64;
        if shift < 13 {
            let divisor = Number::powers_of_ten()[shift as usize];
            taken = (small.mantissa + divisor - 1) / divisor;
        }
        Number::normalized(big.negative, 10 * big.mantissa - taken, exponent - 1)
    }

    /// The product before it is brought to thirteen digits. The firmware multiplies by
    /// one digit of `y` at a time, from the last, and drops a digit of the running
    /// total at every step, so the last digit can depend on the order of the operands.
    pub fn multiply_raw(x: Number, y: Number) -> (bool, u64, i32) {
        let mut total = 0u64;
        let mut multiplier = y.mantissa;
        for _ in 0..13 {
            total = total / 10 + x.mantissa * (multiplier % 10);
            multiplier /= 10;
        }
        (x.negative != y.negative, total, x.exponent + y.exponent)
    }

    /// The product, with `x` the multiplicand and `y` the multiplier.
    pub fn multiply(x: Number, y: Number) -> Number {
        let (negative, raw, exponent) = Number::multiply_raw(x, y);
        Number::normalized(negative, raw, exponent)
    }

    /// Thirteen quotient digits of `a / b`, found a digit at a time. Each digit is the
    /// count of subtractions kept in one decimal digit, so only its last digit stays
    /// if the dividend is ten or more times the divisor.
    pub fn quotient_digits(a: u64, b: u64) -> u64 {
        let mut remainder = a;
        let mut quotient = 0u64;
        for _ in 0..13 {
            quotient = quotient * 10 + remainder / b % 10;
            remainder = remainder % b * 10;
        }
        quotient
    }

    /// The quotient, cut off after thirteen digits. A zero divisor is Error 0.
    pub fn divide(x: Number, y: Number) -> Result<Number, Failure> {
        if y.mantissa == 0 {
            return Err(Failure::IMPROPER_OPERATION);
        }
        let mut dividend = x.mantissa;
        let mut exponent = x.exponent - y.exponent;
        if dividend < y.mantissa {
            dividend *= 10;
            exponent -= 1;
        }
        Ok(Number::normalized(
            x.negative != y.negative,
            Number::quotient_digits(dividend, y.mantissa),
            exponent,
        ))
    }

    /// Twice the number, dropping the digit that falls off the end.
    pub fn doubled(self) -> Number {
        let mut result = self;
        result.mantissa *= 2;
        if result.mantissa >= TEN_TO_13 {
            result.mantissa /= 10;
            result.exponent += 1;
        }
        result
    }

    /// The quotient as the divide routine leaves it, cut off after thirteen digits but
    /// with any leading zeros still in place: when `x` is not normalized, neither is
    /// the result. A divisor with nothing in its ten leading digits is Error 0.
    pub fn divide_raw(x: Number, y: Number) -> Result<Number, Failure> {
        if y.mantissa / 1000 == 0 {
            return Err(Failure::IMPROPER_OPERATION);
        }
        let mut dividend = x.mantissa;
        let mut exponent = x.exponent - y.exponent;
        if dividend < y.mantissa {
            dividend *= 10;
            exponent -= 1;
        }
        Ok(Number::new(
            x.negative != y.negative,
            Number::quotient_digits(dividend, y.mantissa),
            exponent,
        ))
    }

    /// The exponent changed by `shift`: the number times a power of ten.
    pub fn scaled(self, shift: i32) -> Number {
        Number::new(self.negative, self.mantissa, self.exponent + shift)
    }

    /// The whole part of a ten-digit number, toward zero.
    pub fn integer_part(self) -> Number {
        if self.mantissa == 0 || self.exponent < 0 {
            return Number::ZERO;
        }
        if self.exponent >= 12 {
            return self;
        }
        let cut = Number::powers_of_ten()[12 - self.exponent as usize];
        Number::new(self.negative, self.mantissa - self.mantissa % cut, self.exponent)
    }

    /// Whether a ten-digit number has no fraction.
    pub fn is_whole(self) -> bool {
        if self.mantissa == 0 {
            return true;
        }
        if self.exponent < 0 {
            return false;
        }
        if self.exponent >= 12 {
            return true;
        }
        self.mantissa % Number::powers_of_ten()[12 - self.exponent as usize] == 0
    }
}
/// ln 10.
pub const LN10: u64 = 2_302_585_092_994;
/// ln(1 + 10^-j) × 10^(13 + j) for j = 0...6.
pub const LN_ONE_PLUS_POWERS: [u64; 7] = [
    6_931_471_805_600,
    9_531_017_980_433,
    9_950_330_853_168,
    9_995_003_330_835,
    9_999_500_033_331,
    9_999_950_000_333,
    9_999_995_000_003,
];

/// Turns a small remainder r, with mantissa `a` and exponent `exponent`, into
/// r / (1 - r/2). It is left alone when r/2 is too small to change 1 in its
/// thirteenth digit.
fn second_order(a: u64, exponent: i32) -> (u64, i32) {
    let half = Number::dropping_digits(5 * a, -exponent);
    if half == 0 {
        return (a, exponent);
    }
    let divisor = TEN_TO_13 - half;
    let mut a = a;
    let mut exponent = exponent + 1;
    if a < divisor {
        a *= 10;
        exponent -= 1;
    }
    (Number::quotient_digits(a, divisor), exponent)
}

/// e^x for a thirteen-digit x. The exponent of the result is not range-checked:
/// past the range of the machine the result is 9.999999999999 with exponent 199
/// or -200.
pub fn exponential(x: Number) -> Result<Number, Failure> {
    exponential_pair(x, false).map(|pair| pair.0)
}

/// e^x together with e^x - 1 kept accurate for small x.
pub fn exponential_and_minus_one(x: Number) -> Result<(Number, Number), Failure> {
    exponential_pair(x, true)
}

/// The body of e^x. The argument is split into a multiple of ln 10, counts of
/// ln(1 + 10^-j) for j = 0...6 and a small remainder; the result is then built up
/// by multiplying by (1 + 10^-j) that many times, which takes only shifts and
/// adds. With `minus_one` the remainder gets a second-order correction, and
/// e^x - 1 is returned as well.
fn exponential_pair(x: Number, minus_one: bool) -> Result<(Number, Number), Failure> {
    let negative = x.negative;
    let mut a = x.mantissa;
    let mut e = x.exponent;
    let mut counts = [0i32; 7];
    let mut tens = 0i32;
    // A fourteen-digit argument is cut to thirteen digits when it is below 1.
    while e < 0 && a >= TEN_TO_13 {
        a /= 10;
        e += 1;
    }
    let j: i32;
    let mut cx: i32;
    if e >= 0 {
        // The whole part of x / ln 10, a digit for each step of the exponent.
        loop {
            while a >= LN10 {
                a -= LN10;
                tens += 1;
            }
            a *= 10;
            e -= 1;
            if e < 0 {
                break;
            }
            tens *= 10;
            if tens >= 1000 {
                return Ok(exponential_overflow(negative));
            }
        }
        if tens >= 200 {
            return Ok(exponential_overflow(negative));
        }
        j = 0;
        cx = -1;
    } else {
        cx = e;
        j = -e - 1;
    }
    // Pseudo-division: x is the sum of counts[j] × ln(1 + 10^-j) and a remainder.
    if j <= 6 {
        let mut j = j;
        loop {
            while a >= LN_ONE_PLUS_POWERS[j as usize] {
                a -= LN_ONE_PLUS_POWERS[j as usize];
                counts[j as usize] += 1;
            }
            if j == 6 {
                break;
            }
            a *= 10;
            cx -= 1;
            j += 1;
        }
    }
    if minus_one {
        (a, cx) = second_order(a, cx);
    }
    // Pseudo-multiplication: a holds (y - 1) × 10^(13 + j).
    let mut j = 6i32;
    loop {
        if tens == 0 && counts.iter().all(|&c| c == 0) {
            return Ok(exponential_near_one(negative, a, cx));
        }
        while counts[j as usize] > 0 {
            counts[j as usize] -= 1;
            a = (a + a / Number::powers_of_ten()[j as usize] + TEN_TO_13) % TEN_TO_14;
        }
        cx += 1;
        a /= 10;
        j -= 1;
        if j < 0 {
            break;
        }
    }
    let mut y = Number::new(false, a + TEN_TO_12, tens);
    if negative {
        y = Number::divide(Number::ONE, y)?;
    }
    Ok((y, Number::add(y, Number::MINUS_ONE)))
}

/// The result of e^x when it is out of range.
fn exponential_overflow(negative: bool) -> (Number, Number) {
    let y = Number::new(negative, TEN_TO_13 - 1, if negative { -200 } else { 199 });
    (y, Number::add(y, Number::MINUS_ONE))
}

/// The end of e^x when the result is 1 + v with v = e^|x| - 1 small. For a negative
/// x, v becomes -v / (1 + v), or just -v when 1 + v would not differ from 1.
fn exponential_near_one(negative: bool, a: u64, exponent: i32) -> (Number, Number) {
    let mut v = Number::new(false, a, exponent);
    if negative {
        let shifted = Number::dropping_digits(a, -exponent);
        if shifted != 0 {
            let divisor = shifted + TEN_TO_12;
            let mut a = a;
            let mut e = exponent;
            if a < divisor {
                a *= 10;
                e -= 1;
            }
            v = Number::new(true, Number::quotient_digits(a, divisor), e);
        } else {
            v = Number::new(true, a, exponent);
        }
    }
    (Number::add(v, Number::ONE), v)
}

/// e^(u × v), using all fourteen digits of the product when it has them.
pub fn exponential_of_product(u: Number, v: Number) -> Result<Number, Failure> {
    let product = Number::multiply_raw(u, v);
    if product.1 >= TEN_TO_13 {
        return exponential(Number::new(product.0, product.1, product.2));
    }
    exponential(Number::normalized(product.0, product.1, product.2))
}

/// y^x for a thirteen-digit y that is not negative, as e^(x ln y). The exponent of
/// the result is not range-checked. Zero to a power that is not positive is Error 0.
pub fn power(y: Number, x: Number) -> Result<Number, Failure> {
    if y.mantissa == 0 {
        if x.mantissa == 0 || x.negative {
            return Err(Failure::IMPROPER_OPERATION);
        }
        return Ok(Number::ZERO);
    }
    exponential_of_product(natural_log(y)?, x)
}

/// The square root to thirteen digits, a digit at a time: the trial value is
/// subtracted from five times the number for as long as it fits, growing by one in
/// the digit being found each time. A negative number is Error 0.
pub fn square_root(x: Number) -> Result<Number, Failure> {
    if x.negative && x.mantissa != 0 {
        return Err(Failure::IMPROPER_OPERATION);
    }
    if x.mantissa == 0 {
        return Ok(Number::ZERO);
    }
    let mut a = 5 * x.mantissa;
    if x.exponent % 2 == 0 {
        a /= 10;
    }
    let mut c = 5 * Number::powers_of_ten()[11];
    let mut place = 12i32;
    loop {
        while a >= c {
            a -= c;
            c += Number::powers_of_ten()[place as usize];
        }
        a *= 10;
        if place == 0 {
            break;
        }
        // The trailing 5 of the trial value moves one place right, and is lost at the end.
        let unit = Number::powers_of_ten()[place as usize];
        c = c / unit * unit + c % unit / 10;
        place -= 1;
    }
    Ok(Number::new(false, c, Number::floor_divide(x.exponent, 2)))
}

/// ln x for a thirteen-digit x. Zero or a negative number is Error 0.
pub fn natural_log(x: Number) -> Result<Number, Failure> {
    let m = x.mantissa;
    let e = x.exponent;
    if x.negative || m == 0 {
        return Err(Failure::IMPROPER_OPERATION);
    }
    if e != 0 {
        // ln x = e ln 10 + ln m: the mantissa is driven up to 10.
        return Ok(log_series(
            TEN_TO_13 - m,
            0,
            if e < 0 { -e - 1 } else { e },
            e < 0,
        ));
    }
    let mut a = m - TEN_TO_12;
    if a == 0 {
        return Ok(Number::ZERO);
    }
    // 1 <= x < 10: ln x = -ln(1 - u) with u = (x - 1) / x.
    let mut ux = 0i32;
    while a < TEN_TO_12 {
        a *= 10;
        ux -= 1;
    }
    if a < m {
        a *= 10;
        ux -= 1;
    }
    Ok(log_of_complement(Number::quotient_digits(a, m), ux, false))
}

/// ln(1 + x) for a thirteen-digit x, accurate when x is small.
pub fn natural_log_one_plus(x: Number) -> Result<Number, Failure> {
    let mut m = x.mantissa;
    let mut e = x.exponent;
    if e >= -1 {
        return natural_log(Number::add(x, Number::ONE));
    }
    if x.negative {
        return Ok(log_of_complement(m, e, true));
    }
    let shifted = Number::dropping_digits(m, -e);
    if shifted != 0 {
        // u = x / (1 + x).
        let divisor = shifted + TEN_TO_12;
        if m < divisor {
            m *= 10;
            e -= 1;
        }
        m = Number::quotient_digits(m, divisor);
    }
    Ok(log_of_complement(m, e, false))
}

/// -ln(1 - u) for u with mantissa `a` and exponent `ux`, which is below zero; the
/// result is negated if `negative`.
fn log_of_complement(a: u64, ux: i32, negative: bool) -> Number {
    if ux <= -8 {
        let (mantissa, exponent) = second_order(a, ux);
        return Number::normalized(negative, mantissa, exponent);
    }
    log_series(a, -ux - 1, 0, negative)
}

/// The body of the logarithm. `start` is the distance of the mantissa from 10, or
/// of 1 - u from 1, times 10^first_step. It is multiplied by (1 + 10^-j) for as long
/// as the distance stays positive, and the logarithms of those factors are then
/// added up. `tens` is the number of times ln 10 is to be added.
fn log_series(start: u64, first_step: i32, tens: i32, negative: bool) -> Number {
    let mut a = start;
    let mut tens = tens;
    let mut counts = [0u64; 7];
    let mut j = first_step;
    while j < 7 {
        loop {
            let next = a + a / Number::powers_of_ten()[j as usize];
            if next < TEN_TO_13 {
                break;
            }
            a = next - TEN_TO_13;
            counts[j as usize] += 1;
        }
        a *= 10;
        j += 1;
    }
    let mut cx = -7i32;
    a /= 10;
    if tens == 0 {
        (a, cx) = second_order(a, cx);
    }
    let mut j = 6i32;
    loop {
        a += counts[j as usize] * LN_ONE_PLUS_POWERS[j as usize];
        counts[j as usize] = 0;
        cx += 1;
        if tens == 0 && counts.iter().all(|&c| c == 0) {
            break;
        }
        if j == 0 {
            // Round to thirteen digits and bring in the exponent, a decimal digit at a time.
            a = (a + a % 10) / 10;
            if !negative {
                a = Number::subtract_in14_digits(LN10, a);
            }
            loop {
                a += (tens % 10) as u64 * LN10;
                tens /= 10;
                cx += 1;
                if tens == 0 {
                    break;
                }
                a /= 10;
            }
            break;
        }
        j -= 1;
        a /= 10;
    }
    if a >= TEN_TO_13 {
        a /= 10;
    } else {
        cx -= 1;
    }
    Number::normalized(negative, a, cx)
}
/// π/4.
pub const QUARTER_PI: u64 = 7_853_981_633_975;
/// π/2, 1.570796326795.
pub const HALF_PI: u64 = 2 * QUARTER_PI / 10;
/// 2π, 6.283185307180.
pub const TWO_PI: u64 = 8 * QUARTER_PI / 10;
pub fn half_pi_number() -> Number {
    Number::new(false, HALF_PI, 0)
}
/// π as twice the mantissa of π/2.
pub fn pi_number() -> Number {
    Number::new(false, 2 * HALF_PI, 0)
}
/// atan(10^-j) × 10^(13 + j) for j = 1...6. There is no entry for j = 0.
pub const ARC_TANGENT_OF_POWERS: [u64; 7] = [
    0,
    9_966_865_249_116,
    9_999_666_686_665,
    9_999_996_666_669,
    9_999_999_966_667,
    9_999_999_999_667,
    9_999_999_999_997,
];

/// The status bits the trigonometric routines are entered with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrigStatus(u32);

impl TrigStatus {
    const RADIANS: u32 = 1 << 4;
    /// Without `radians`, the angle is in grads. With neither, it is in degrees.
    const GRADS: u32 = 1 << 5;
    /// The result is to be negative.
    const NEGATE: u32 = 1 << 6;
    /// A quarter turn is to be added to the result.
    const ADD_QUARTER_TURN: u32 = 1 << 7;
    /// The result is to be taken from a quarter turn.
    const COMPLEMENT: u32 = 1 << 10;
    /// The arc sine is wanted, not the arc tangent.
    const ARC_SINE: u32 = 1 << 12;
    /// Status bit 13, which changes how a negative argument is treated.
    const BIT13: u32 = 1 << 13;

    /// The bits that give the unit of angles.
    pub fn from_mode(mode: AngleMode) -> TrigStatus {
        match mode {
            AngleMode::Degrees => TrigStatus(0),
            AngleMode::Radians => TrigStatus(Self::RADIANS | Self::GRADS),
            AngleMode::Grads => TrigStatus(Self::GRADS),
        }
    }

    pub fn contains(self, bit: u32) -> bool {
        self.0 & bit != 0
    }

    pub fn insert(&mut self, bit: u32) {
        self.0 |= bit;
    }

    pub fn remove(&mut self, bit: u32) {
        self.0 &= !bit;
    }

    pub fn form_union(&mut self, bits: u32) {
        self.0 |= bits;
    }

    pub fn form_symmetric_difference(&mut self, bit: u32) {
        self.0 ^= bit;
    }

    pub fn union(self, bits: u32) -> TrigStatus {
        TrigStatus(self.0 | bits)
    }

    pub fn subtracting(self, bits: u32) -> TrigStatus {
        TrigStatus(self.0 & !bits)
    }
}

/// The quadrant bookkeeping of an angle while it is being reduced.
#[derive(Clone, Copy, Debug, Default)]
pub struct Quadrant {
    /// The result, or the first of two results, is to be negative.
    pub negate: bool,
    /// The second of two results is to be negative.
    pub negate_second: bool,
    /// The complement of the angle is in use: sine and cosine change places.
    pub exchange: bool,
    /// Two results are wanted, or one whose sign follows the sine and cosine.
    /// Without it the function has a period of half a turn, like the tangent.
    pub two_signs: bool,
}

impl Quadrant {
    /// One quarter turn has been taken off the angle.
    pub fn quarter_turn(&mut self) {
        if !self.exchange {
            self.exchange = true;
            self.negate = !self.negate;
        } else {
            self.exchange = false;
            if self.two_signs {
                self.negate_second = !self.negate_second;
            } else {
                self.negate = !self.negate;
            }
        }
    }
}

/// The cosine and sine of a thirteen-digit angle in radians or in degrees.
pub fn cosine_and_sine(x: Number, degrees: bool) -> Result<(Number, Number), Failure> {
    let mode = if degrees { AngleMode::Degrees } else { AngleMode::Radians };
    let parts = rectangular(x, None, mode)?;
    Ok((parts.0, parts.1))
}

/// The magnitude of an angle, given as a mantissa and an exponent in the unit of
/// `mode`, reduced to between 0 and π/4 radians. It is taken modulo a full turn,
/// exactly, a digit at a time; then quarter turns are taken off, each one noted
/// in `quadrant`; and above an eighth of a turn the complement is used.
fn reduced_angle(mantissa: u64, exponent: i32, mode: AngleMode, quadrant: &mut Quadrant) -> Result<Number, Failure> {
    let mut a = mantissa;
    let mut e = exponent;
    let (full, quarter, eighth): (u64, u64, u64);
    let turns: i32;
    let radians = mode == AngleMode::Radians;
    if radians {
        (full, quarter, eighth) = (TWO_PI, HALF_PI, QUARTER_PI);
        turns = if e >= 0 { e + 1 } else { 0 };
    } else {
        // Grads become degrees by taking off a tenth.
        if mode == AngleMode::Grads {
            a -= a / 10;
        }
        // The mantissa of 360 is 3.6 here; the reduced angle is degrees / 100.
        (full, quarter, eighth) = (3_600_000_000_000, 9_000_000_000_000, 4_500_000_000_000);
        if e >= 2 {
            turns = e - 1;
        } else if e == 1 {
            a /= 10;
            turns = 1;
        } else {
            turns = 0;
            e -= 2;
        }
    }
    let fold: bool;
    if turns > 0 {
        for _ in 0..turns {
            a %= full;
            a *= 10;
        }
        if radians {
            a /= 10;
        }
        while a >= quarter {
            a -= quarter;
            quadrant.quarter_turn();
        }
        if radians {
            a *= 10;
        }
        e = -1;
        fold = true;
    } else {
        fold = radians && e == -1;
    }
    // Above an eighth of a turn the complement is used and the parts change places.
    if fold && a >= eighth {
        a = 2 * eighth - a;
        quadrant.exchange = !quadrant.exchange;
    }
    let mut theta = Number::normalized(false, a, e);
    if !radians {
        theta = Number::multiply(Number::divide(theta, Number::NINE)?, half_pi_number());
    }
    Ok(theta)
}

/// r cos(angle) and r sin(angle) to thirteen digits; r is left out when `radius`
/// is None. The angle is reduced to an eighth of a turn, noting the quadrant, and
/// the two parts are made from the tangent t of what is left, as r / sqrt(1 + t²)
/// and t times that.
pub fn rectangular(
    angle: Number,
    radius: Option<Number>,
    mode: AngleMode,
) -> Result<(Number, Number), Failure> {
    // The two parts are the cosine and the sine, which follow the angle through a
    // full turn, so the quadrant bookkeeping is the two-sign one.
    let mut quadrant = Quadrant {
        negate_second: angle.negative,
        two_signs: true,
        ..Default::default()
    };
    let theta = reduced_angle(angle.mantissa, angle.exponent, mode, &mut quadrant)?;
    let tangent = reduced_tangent(theta)?;
    // A tangent below the range of the machine counts as zero under the root.
    let squared = if tangent.exponent < -99 {
        Number::ZERO
    } else {
        Number::multiply(tangent, tangent)
    };
    let secant = square_root(Number::add(squared, Number::ONE))?;
    let mut first = Number::divide(radius.unwrap_or(Number::ONE), secant)?;
    let mut second = Number::multiply(first, tangent);
    if quadrant.exchange {
        std::mem::swap(&mut first, &mut second);
    }
    if quadrant.negate_second {
        second = second.sign_flipped();
    }
    if quadrant.negate {
        first = first.sign_flipped();
    }
    Ok((first, second))
}

/// The two parts of the vector whose slope is the tangent of a reduced angle
/// with mantissa `mantissa` and exponent `exponent`, which is from -7 to -1. The
/// angle is split into counts of atan(10^-j) and a remainder, and a vector is
/// turned back through those angles with shifts and adds. The tangent is then
/// `sine` / `cosine` × 10^-j, where `cosine` already has the 1 taken off that the
/// firmware removes from its top digit.
fn tangent_parts(mantissa: u64, exponent: i32) -> (u64, u64, i32) {
    let mut a = mantissa;
    // Pseudo-division by atan(10^-j).
    let mut first: i32;
    if exponent == -1 {
        first = 1;
        a *= 10;
    } else {
        first = -exponent - 1;
    }
    let mut counts = [0i32; 7];
    while first < 7 {
        while a >= ARC_TANGENT_OF_POWERS[first as usize] {
            a -= ARC_TANGENT_OF_POWERS[first as usize];
            counts[first as usize] += 1;
        }
        a *= 10;
        first += 1;
    }
    // Pseudo-multiplication: xx is the sine part times 10^j, yy the cosine part.
    let mut xx = a / 100;
    let mut yy = TEN_TO_12;
    let mut j = 6i32;
    loop {
        while counts[j as usize] > 0 {
            counts[j as usize] -= 1;
            let new_yy = Number::subtract_in14_digits(yy, xx / Number::powers_of_ten()[2 * j as usize]);
            xx = xx + yy;
            yy = new_yy;
        }
        if counts[..j as usize].iter().all(|&c| c == 0) {
            break;
        }
        j -= 1;
        xx /= 10;
    }
    (xx, Number::subtract_in14_digits(yy, 1), j)
}

/// The tangent of a reduced angle, from 0 to π/4, to thirteen digits. A very
/// small angle is its own tangent.
pub fn reduced_tangent(theta: Number) -> Result<Number, Failure> {
    let e = theta.exponent;
    if theta.mantissa == 0 || e <= -8 || e >= 0 {
        return Ok(theta);
    }
    let (mut xx, divisor, j) = tangent_parts(theta.mantissa, e);
    if divisor < 1000 {
        return Err(Failure::IMPROPER_OPERATION);
    }
    let mut exponent = -j;
    if xx < divisor {
        xx *= 10;
        exponent -= 1;
    }
    Ok(Number::new(false, Number::quotient_digits(xx, divisor), exponent))
}

/// What the cotangent of a zero angle comes to: a number past the range of the machine.
pub fn infinite_tangent() -> Number {
    Number::new(false, 9_999_999_999_100, 100)
}

/// The cotangent of a reduced angle, from 0 to π/4. A very small angle gives its
/// reciprocal, and a zero angle a number past the range of the machine.
pub fn reduced_cotangent(theta: Number) -> Result<Number, Failure> {
    if theta.mantissa == 0 {
        return Ok(infinite_tangent());
    }
    if theta.exponent <= -8 {
        return Number::divide(Number::ONE, theta);
    }
    let (divisor, mut dividend, mut exponent) = tangent_parts(theta.mantissa, theta.exponent);
    if divisor / 1000 == 0 {
        return Ok(infinite_tangent());
    }
    if dividend < divisor {
        dividend *= 10;
        exponent -= 1;
    }
    let quotient = (dividend as u128) * (TEN_TO_12 as u128) / (divisor as u128);
    Ok(Number::new(false, quotient.min(u64::MAX as u128) as u64, exponent))
}
/// The arc tangent as the argument of a complex number needs it. `ratio` is
/// |im / re|; the result is negative with `negate`, and `add_quarter_turn` and
/// `complement` are both set when the real part is negative.
pub fn arc_tangent_simple(
    ratio: Number,
    negate: bool,
    add_quarter_turn: bool,
    complement: bool,
    degrees: bool,
) -> Result<Number, Failure> {
    let mut status = if degrees {
        TrigStatus::default()
    } else {
        TrigStatus::from_mode(AngleMode::Radians)
    };
    if negate {
        status.insert(TrigStatus::NEGATE);
    }
    if add_quarter_turn {
        status.insert(TrigStatus::ADD_QUARTER_TURN);
    }
    if complement {
        status.insert(TrigStatus::COMPLEMENT);
    }
    arc_tangent(ratio, status)
}

/// The arc tangent, or with `arc_sine` the arc sine, of the magnitude of a
/// thirteen-digit number, in the unit and with the fix-ups the status bits ask
/// for. `sign_in_c` is the sign of the argument as the caller left it, for the entry
/// point that sets the fix-up bits from it.
///
/// An argument above 1 is replaced by its reciprocal and the result taken from a
/// quarter turn. A vector is turned toward the axis through atan(10^-j), counting
/// the turns, and the angle is the sum of those angles and of what is left.
pub fn arc_tangent(t: Number, status: TrigStatus) -> Result<Number, Failure> {
    arc_tangent_with_sign(t, status, false)
}

pub fn arc_tangent_with_sign(t: Number, status: TrigStatus, sign_in_c: bool) -> Result<Number, Failure> {
    let mut status = status;
    if sign_in_c {
        status.insert(TrigStatus::NEGATE);
        if status.contains(TrigStatus::BIT13) && status.contains(TrigStatus::COMPLEMENT) {
            status.remove(TrigStatus::COMPLEMENT);
            status.remove(TrigStatus::NEGATE);
            status.insert(TrigStatus::ADD_QUARTER_TURN);
        }
    }
    let mut a = t.mantissa;
    let mut e = t.exponent;
    let mut theta: Option<Number> = None;
    if a == 0 {
        theta = Some(Number::ZERO);
    } else if e < 0 {
        if status.contains(TrigStatus::ARC_SINE) {
            // asin x = atan(x / sqrt((1 - x)(1 + x))).
            let product = Number::multiply(
                Number::add(t, Number::MINUS_ONE),
                Number::add(t, Number::ONE),
            );
            let mut ratio = Number::divide(t.magnitude(), square_root(product.magnitude())?)?;
            if ratio.exponent >= 0 {
                ratio = Number::divide(Number::ONE, ratio)?;
                status.form_symmetric_difference(TrigStatus::COMPLEMENT);
                if ratio.exponent == 0 {
                    theta = Some(Number::new(false, QUARTER_PI, -1));
                }
            }
            (a, e) = (ratio.mantissa, ratio.exponent);
        }
    } else if e == 0 && a == TEN_TO_12 {
        if status.contains(TrigStatus::ARC_SINE) {
            status.form_symmetric_difference(TrigStatus::COMPLEMENT);
            theta = Some(Number::ZERO);
        } else {
            theta = Some(Number::new(false, QUARTER_PI, -1));
        }
    } else {
        if status.contains(TrigStatus::ARC_SINE) {
            return Err(Failure::IMPROPER_OPERATION);
        }
        // atan x = π/2 - atan(1/x).
        let reciprocal = Number::divide(Number::ONE, Number::new(t.negative, a, e))?;
        status.form_symmetric_difference(TrigStatus::COMPLEMENT);
        if reciprocal.exponent == 0 {
            theta = Some(Number::new(false, QUARTER_PI, -1));
        }
        (a, e) = (reciprocal.mantissa, reciprocal.exponent);
    }
    let mut result: Number;
    if let Some(theta) = theta {
        result = theta;
    } else if e <= -7 {
        // A very small number is its own arc tangent. The sign is not carried from the
        // argument here; the final NEGATE bit restores it when the caller wants it.
        result = Number::new(false, a, e);
    } else {
        // Vectoring: yy is the sine part times 10^i, xc the cosine part.
        let mut counts = [0u64; 7];
        let mut yy = a;
        let mut xc = TEN_TO_12;
        let mut i = -e;
        while i < 7 {
            while yy >= xc {
                let new_xc = xc + yy / Number::powers_of_ten()[2 * i as usize];
                yy = yy - xc;
                xc = new_xc;
                counts[i as usize] += 1;
            }
            yy *= 10;
            i += 1;
        }
        let mut sum = Number::quotient_digits(yy, xc);
        i = 6;
        loop {
            sum = (sum + counts[i as usize] * ARC_TANGENT_OF_POWERS[i as usize]) / 10;
            counts[i as usize] = 0;
            if counts.iter().all(|&c| c == 0) {
                break;
            }
            i -= 1;
        }
        result = Number::normalized(false, sum, -i);
    }
    if status.contains(TrigStatus::COMPLEMENT) {
        result = Number::add(result.sign_flipped(), half_pi_number());
    }
    if status.contains(TrigStatus::ADD_QUARTER_TURN) {
        result = Number::add(result, half_pi_number());
    }
    if !status.contains(TrigStatus::RADIANS) {
        // A quarter turn is 100 grads, and nine tenths of that in degrees.
        result = Number::divide(
            Number::new(result.negative, result.mantissa, result.exponent + 2),
            half_pi_number(),
        )?;
        if !status.contains(TrigStatus::GRADS) {
            result = Number::multiply(result, Number::NINE);
        }
    }
    if status.contains(TrigStatus::NEGATE) {
        result.negative = true;
    }
    Ok(result)
}

/// The angle of x + iy, for thirteen-digit parts, in the unit the status bits give.
pub fn argument(x: Number, y: Number, status: TrigStatus) -> Result<Number, Failure> {
    let mut status = status.subtracting(
        TrigStatus::NEGATE | TrigStatus::ADD_QUARTER_TURN | TrigStatus::COMPLEMENT,
    );
    if x.mantissa < 1000 {
        if y.mantissa < 1000 {
            return Ok(Number::ZERO);
        }
        if status.contains(TrigStatus::RADIANS) {
            return Ok(Number::new(y.negative, HALF_PI, 0));
        }
        if status.contains(TrigStatus::GRADS) {
            return Ok(Number::new(y.negative, TEN_TO_12, 2));
        }
        return Ok(Number::NINETY.with_sign(y.negative));
    }
    if x.negative {
        status.form_union(TrigStatus::ADD_QUARTER_TURN | TrigStatus::COMPLEMENT);
    }
    let ratio = Number::divide(y, x.magnitude())?;
    if ratio.negative {
        status.insert(TrigStatus::NEGATE);
    }
    status.insert(TrigStatus::BIT13);
    arc_tangent(ratio, status)
}

/// Both parts are range-checked, and either overflowing sets the flag.
pub fn complex_result(re: Number, im: Number) -> ComplexResult {
    let mut overflow = false;
    let imaginary = im.range_checked(&mut overflow);
    let real = re.range_checked(&mut overflow);
    ComplexResult {
        re: real.decimal_float(),
        im: imaginary.decimal_float(),
        overflow,
        error: None,
    }
}

/// (u + iv)(a + ib) with thirteen-digit parts.
pub fn complex_product(u: Number, v: Number, a: Number, b: Number) -> (Number, Number) {
    let re = Number::add(Number::multiply(u, a), Number::multiply(v, b.sign_flipped()));
    let im = Number::add(Number::multiply(u, b), Number::multiply(v, a));
    (re, im)
}

/// a² + b², with the square of b the first operand of the addition.
pub fn sum_of_squares(a: Number, b: Number) -> Number {
    Number::add(Number::multiply(b, b), Number::multiply(a, a))
}

/// sqrt(a² + b²) to thirteen digits.
pub fn modulus(a: Number, b: Number) -> Result<Number, Failure> {
    square_root(sum_of_squares(a, b))
}

/// ln|z| and arg z to thirteen digits for a ten-digit z = re + i im. Below 0.7 in
/// the real part it is half the logarithm of re² + im²; otherwise half of
/// ln(1 + u) with u = (re + 1)(re - 1) + im², which keeps its accuracy near 1.
pub fn log_modulus_and_argument(
    re: Number,
    im: Number,
    status: TrigStatus,
) -> Result<(Number, Number), Failure> {
    let threshold = Number::new(true, 6_999_999_999_000, -1);
    let log_of_square: Number;
    if Number::add(threshold, re.magnitude()).negative {
        log_of_square = natural_log(sum_of_squares(im, re))?;
    } else {
        let u = Number::add(
            Number::multiply(Number::add(re, Number::ONE), Number::add(re, Number::MINUS_ONE)),
            Number::multiply(im, im),
        );
        log_of_square = natural_log_one_plus(u)?;
    }
    let angle = argument(re, im, status)?;
    Ok((Number::multiply(log_of_square, Number::HALF), angle))
}

/// Runs a function of X. An Error leaves X as it was.
pub fn guarded(
    x_re: DecimalFloat,
    x_im: DecimalFloat,
    body: impl FnOnce(Number, Number) -> Result<(Number, Number), Failure>,
) -> ComplexResult {
    match body(Number::from_decimal(&x_re), Number::from_decimal(&x_im)) {
        Ok((re, im)) => complex_result(re, im),
        Err(failure) => ComplexResult {
            re: x_re,
            im: x_im,
            overflow: false,
            error: Some(failure.code),
        },
    }
}

/// e^u (cos v + i sin v) for thirteen-digit u and v, both parts rounded to ten digits.
fn exponential_polar(u: Number, v: Number) -> Result<(Number, Number), Failure> {
    let size = exponential(u)?;
    let (cosine, sine) = cosine_and_sine(v, false)?;
    Ok((
        Number::multiply(size, cosine).rounded_to_ten(),
        Number::multiply(sine, size).rounded_to_ten(),
    ))
}

/// e^z.
pub fn complex_exp(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| exponential_polar(x, y))
}

/// 10^z, as e^(z ln 10). With a zero imaginary part the real routine is used.
pub fn complex_ten_to_x(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| {
        let ln10_number = Number::new(false, LN10, 0);
        if y.mantissa == 0 {
            return Ok((exponential_of_product(ln10_number, x)?.rounded_to_ten(), Number::ZERO));
        }
        let product = complex_product(ln10_number, Number::ZERO, x, y);
        exponential_polar(product.0, product.1)
    })
}

/// y^x for complex y and x.
pub fn complex_power(
    y_re: DecimalFloat,
    y_im: DecimalFloat,
    x_re: DecimalFloat,
    x_im: DecimalFloat,
) -> ComplexResult {
    guarded(x_re, x_im, |xre, xim| {
        let yre = Number::from_decimal(&y_re);
        let yim = Number::from_decimal(&y_im);
        if (yre.mantissa != 0 || yim.mantissa != 0) && xim.mantissa != 0 {
            // A complex exponent: e^(x ln y), with angles in radians.
            let log = log_modulus_and_argument(yre, yim, TrigStatus::from_mode(AngleMode::Radians))?;
            let product = complex_product(log.0, log.1, xre, xim);
            return exponential_polar(product.0, product.1);
        }
        if yim.mantissa != 0 {
            // A complex base and a real exponent: the same with the angle kept in degrees.
            let log = log_modulus_and_argument(yre, yim, TrigStatus::from_mode(AngleMode::Degrees))?;
            let product = complex_product(log.0, log.1, xre, xim);
            let size = exponential(product.0)?;
            let (cosine, sine) = cosine_and_sine(product.1, true)?;
            return Ok((
                Number::multiply(size, cosine).rounded_to_ten(),
                Number::multiply(sine, size).rounded_to_ten(),
            ));
        }
        // A real base, zero included; the imaginary part of the exponent is then ignored.
        let angle = argument(yre, yim, TrigStatus::from_mode(AngleMode::Degrees))?;
        let size = power(yre.magnitude(), xre)?;
        let (cosine, sine) = cosine_and_sine(Number::multiply(xre, angle), true)?;
        Ok((
            Number::multiply(size, cosine).rounded_to_ten(),
            Number::multiply(size, sine).rounded_to_ten(),
        ))
    })
}

/// sinh y and cosh y to thirteen digits for a ten-digit y. The sine comes from
/// e^|y| - 1 = w as (w + w / (w + 1)) / 2, and the cosine from it as sqrt(1 + sinh²).
fn sinh_and_cosh(y: Number) -> Result<(Number, Number), Failure> {
    let mut sinh = y;
    if y.mantissa != 0 && y.exponent > -8 {
        let (power, power_minus_one) = exponential_and_minus_one(y.magnitude())?;
        let sum = Number::add(power_minus_one, Number::divide(power_minus_one, power)?);
        sinh = Number::multiply(sum, Number::HALF).with_sign(y.negative);
    }
    Ok((sinh, hypotenuse_with_one(sinh)?))
}

/// sqrt(1 + v²), or |v| when v is beyond the range of the machine.
fn hypotenuse_with_one(v: Number) -> Result<Number, Failure> {
    if v.mantissa / 1000 != 0 && v.exponent > 99 {
        return Ok(v.magnitude());
    }
    if v.mantissa / 1000 != 0 && v.exponent < -99 {
        return Ok(Number::ONE);
    }
    square_root(Number::add(Number::multiply(v, v), Number::ONE))
}

/// sin(x + iy) for ten-digit x and y, the parts rounded but not range-checked.
fn sine(x: Number, y: Number) -> Result<(Number, Number), Failure> {
    let (sinh, cosh) = sinh_and_cosh(y)?;
    let (cosine, sine) = cosine_and_sine(x, false)?;
    Ok((
        Number::multiply(sine, cosh).rounded_to_ten(),
        Number::multiply(cosine, sinh).rounded_to_ten(),
    ))
}

/// cos(x + iy).
fn cosine(x: Number, y: Number) -> Result<(Number, Number), Failure> {
    let (sinh, cosh) = sinh_and_cosh(y)?;
    let (cosine, sine) = cosine_and_sine(x, false)?;
    Ok((
        Number::multiply(cosine, cosh).rounded_to_ten(),
        Number::multiply(sinh, sine).rounded_to_ten().sign_flipped(),
    ))
}

/// tan(x + iy).
fn tangent(x: Number, y: Number) -> Result<(Number, Number), Failure> {
    let (sinh, cosh) = sinh_and_cosh(y)?;
    let (cosine, sine) = cosine_and_sine(x, false)?;
    let p = Number::multiply(cosine, sine);
    let q = Number::multiply(sinh, cosh);
    let d = Number::add(Number::multiply(sinh, sinh), Number::multiply(cosine, cosine));
    Ok((
        Number::divide(p, d)?.rounded_to_ten(),
        Number::divide(q, d)?.rounded_to_ten(),
    ))
}

pub fn complex_sin(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| sine(x, y))
}

pub fn complex_cos(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| cosine(x, y))
}

pub fn complex_tan(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| tangent(x, y))
}

/// The hyperbolic functions work on iz = -im + i re; sinh and tanh then multiply by -i.
pub fn complex_sinh(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| {
        let (real, imaginary) = sine(y.sign_flipped(), x)?;
        Ok((imaginary, real.sign_flipped()))
    })
}

pub fn complex_cosh(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| cosine(y.sign_flipped(), x))
}

pub fn complex_tanh(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| {
        let (real, imaginary) = tangent(y.sign_flipped(), x)?;
        Ok((imaginary, real.sign_flipped()))
    })
}

/// y + x.
pub fn complex_add(
    y_re: DecimalFloat,
    y_im: DecimalFloat,
    x_re: DecimalFloat,
    x_im: DecimalFloat,
) -> ComplexResult {
    guarded(x_re, x_im, |xre, xim| {
        Ok((
            Number::add(xre, Number::from_decimal(&y_re)).rounded_to_ten(),
            Number::add(xim, Number::from_decimal(&y_im)).rounded_to_ten(),
        ))
    })
}

/// y - x, as (-x) + y.
pub fn complex_subtract(
    y_re: DecimalFloat,
    y_im: DecimalFloat,
    x_re: DecimalFloat,
    x_im: DecimalFloat,
) -> ComplexResult {
    guarded(x_re, x_im, |xre, xim| {
        Ok((
            Number::add(xre.negated(), Number::from_decimal(&y_re)).rounded_to_ten(),
            Number::add(xim.negated(), Number::from_decimal(&y_im)).rounded_to_ten(),
        ))
    })
}

/// y × x.
pub fn complex_multiply(
    y_re: DecimalFloat,
    y_im: DecimalFloat,
    x_re: DecimalFloat,
    x_im: DecimalFloat,
) -> ComplexResult {
    guarded(x_re, x_im, |xre, xim| {
        let product = complex_product(xre, xim, Number::from_decimal(&y_re), Number::from_decimal(&y_im));
        Ok((product.0.rounded_to_ten(), product.1.rounded_to_ten()))
    })
}

/// x².
pub fn complex_square(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| {
        let product = complex_product(x, y, x, y);
        Ok((product.0.rounded_to_ten(), product.1.rounded_to_ten()))
    })
}

/// y / x, as y times the conjugate of x over |x|². A zero divisor is Error 0.
pub fn complex_divide(
    y_re: DecimalFloat,
    y_im: DecimalFloat,
    x_re: DecimalFloat,
    x_im: DecimalFloat,
) -> ComplexResult {
    guarded(x_re, x_im, |a, b| {
        if Number::add(b.magnitude(), a.magnitude()).mantissa == 0 {
            return Err(Failure::IMPROPER_OPERATION);
        }
        let product = complex_product(a, b.negated(), Number::from_decimal(&y_re), Number::from_decimal(&y_im));
        let d = sum_of_squares(b, a);
        Ok((
            Number::divide(product.0, d)?.rounded_to_ten(),
            Number::divide(product.1, d)?.rounded_to_ten(),
        ))
    })
}

/// 1/x, as the conjugate of x over |x|². Zero is Error 0.
pub fn complex_reciprocal(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        if Number::add(b.magnitude(), a.magnitude()).mantissa == 0 {
            return Err(Failure::IMPROPER_OPERATION);
        }
        let d = sum_of_squares(b, a);
        Ok((
            Number::divide(a, d)?.rounded_to_ten(),
            Number::divide(b.negated(), d)?.rounded_to_ten(),
        ))
    })
}

/// |x|, with a zero imaginary part.
pub fn complex_abs(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| Ok((modulus(a, b)?.rounded_to_ten(), Number::ZERO)))
}

/// The square root with a real part that is not negative: u = sqrt((|z| + |a|) / 2)
/// and v = b / 2u, which change places when the real part a is negative.
pub fn complex_sqrt(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        let u = square_root(Number::multiply(Number::add(modulus(a, b)?, a.magnitude()), Number::HALF))?;
        let rounded = u.rounded_to_ten();
        if rounded.mantissa == 0 {
            return Ok((Number::ZERO, Number::ZERO));
        }
        let v = Number::divide(b, u.doubled())?.rounded_to_ten();
        if !a.negative {
            return Ok((rounded, v));
        }
        Ok((v.magnitude(), rounded.with_sign(v.negative)))
    })
}

/// ln x: ln|x| and the argument in radians. Zero is Error 0.
pub fn complex_ln(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        let log = log_modulus_and_argument(a, b, TrigStatus::from_mode(AngleMode::Radians))?;
        Ok((log.0.rounded_to_ten(), log.1.rounded_to_ten()))
    })
}

/// log x: both parts of ln x divided by ln 10 at thirteen digits.
pub fn complex_log(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        let log = log_modulus_and_argument(a, b, TrigStatus::from_mode(AngleMode::Radians))?;
        let ln10_number = Number::new(false, LN10, 0);
        Ok((
            Number::divide(log.0, ln10_number)?.rounded_to_ten(),
            Number::divide(log.1, ln10_number)?.rounded_to_ten(),
        ))
    })
}

/// To polar form: the magnitude in the real part and the angle in the imaginary part.
pub fn complex_to_polar(re: DecimalFloat, im: DecimalFloat, mode: AngleMode) -> ComplexResult {
    guarded(re, im, |a, b| {
        Ok((
            modulus(a, b)?.rounded_to_ten(),
            argument(a, b, TrigStatus::from_mode(mode))?.rounded_to_ten(),
        ))
    })
}

/// To rectangular form: `re` is the magnitude and `im` the angle.
pub fn complex_to_rectangular(re: DecimalFloat, im: DecimalFloat, mode: AngleMode) -> ComplexResult {
    guarded(re, im, |radius, angle| {
        let parts = rectangular(angle, Some(radius), mode)?;
        Ok((parts.0.rounded_to_ten(), parts.1.rounded_to_ten()))
    })
}

/// The arc sine, or with `arc_cosine` the arc cosine, of a + ib, as ten-digit parts.
///
/// With p = |z + 1| and q = |z - 1|, the imaginary part is the logarithm of a
/// quantity built from p + q and the real part an arc sine or arc tangent of one
/// built from 2a / (p + q). The differences p - (|a| + 1) and q - ||a| - 1| are
/// found as b² over the matching sums, so that nothing is lost to cancellation.
fn arc_sine(a: Number, b: Number, arc_cosine: bool) -> Result<(Number, Number), Failure> {
    let a_plus_one = Number::add(a.magnitude(), Number::ONE);
    let b_squared = Number::multiply(b, b);
    let p = square_root(Number::add(b_squared, Number::multiply(a_plus_one, a_plus_one)))?;
    let t1 = Number::divide(b_squared, Number::add(p, a_plus_one))?;
    let a_minus_one = Number::add(a.magnitude(), Number::MINUS_ONE);
    let q = square_root(Number::add(b_squared, Number::multiply(a_minus_one, a_minus_one)))?;
    let s2 = Number::add(a_minus_one.magnitude(), q);
    let t2 = if s2.mantissa >= 1000 {
        Number::divide(b_squared, s2)?
    } else {
        s2
    };
    let u = Number::add(t1, t2);
    let v = Number::add(t1, s2);
    let (w, other) = if a_minus_one.negative { (u, v) } else { (v, u) };
    let w_plus_two = Number::add(w, Number::TWO);
    let h = Number::multiply(w, Number::HALF);
    let mut root = square_root(Number::multiply(h, Number::add(h, Number::TWO)).magnitude())?;
    let mut im = natural_log_one_plus(Number::add(root, h))?.rounded_to_ten();
    let mut im_negative = if b.mantissa != 0 { b.negative } else { !a.negative };
    if arc_cosine {
        im_negative = !im_negative;
    }
    im = if im.mantissa != 0 { im.with_sign(im_negative) } else { Number::ZERO };

    let mut status = TrigStatus::from_mode(AngleMode::Radians);
    status.insert(TrigStatus::ARC_SINE);
    status.insert(TrigStatus::BIT13);
    if arc_cosine {
        status.insert(TrigStatus::COMPLEMENT);
    }
    let g = Number::divide(other, w_plus_two)?;
    let mut re: Number;
    if !Number::add(g, Number::new(true, 2_999_999_999_000, -1)).negative {
        let x = Number::divide(a.doubled(), w_plus_two)?;
        re = arc_tangent_with_sign(x, status, x.rounded_to_ten().negative)?;
    } else {
        let mut add_pi = false;
        if arc_cosine {
            add_pi = true;
            status.remove(TrigStatus::COMPLEMENT);
        } else {
            status.insert(TrigStatus::COMPLEMENT);
        }
        root = square_root(Number::multiply(g.negated(), Number::add(g.negated(), Number::TWO)).magnitude())?;
        re = arc_tangent(root, status)?;
        if a.negative {
            re = re.negated();
            if add_pi {
                re = Number::add(re, pi_number());
            }
        }
    }
    Ok((re.rounded_to_ten(), im))
}

pub fn complex_asin(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        let result = arc_sine(a, b, false)?;
        Ok(result)
    })
}

pub fn complex_acos(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        let result = arc_sine(a, b, true)?;
        Ok(result)
    })
}

/// asinh z = -i asin(iz).
pub fn complex_asinh(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| {
        let result = arc_sine(y.negated(), x, false)?;
        Ok((result.1, result.0.negated()))
    })
}

/// acosh z = ±i acos z, with the sign that makes the real part positive.
pub fn complex_acosh(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        let result = arc_sine(a, b, true)?;
        if result.1.mantissa != 0 && !result.1.negative {
            return Ok((result.1, result.0.negated()));
        }
        Ok((result.1.negated(), result.0))
    })
}

/// The arc tangent of a + ib, as ten-digit parts. The imaginary part is
/// ln(1 + 4|b| / (a² + (|b| - 1)²)) / 4 and the real part half the angle of
/// (1 - a² - b²) + 2ai. At ±i the imaginary part overflows.
fn arc_tangent_of_complex(a: Number, b: Number) -> Result<(Number, Number), Failure> {
    let b_minus_one = Number::add(b.magnitude(), Number::MINUS_ONE);
    let a_squared = Number::multiply(a, a);
    let d = Number::add(a_squared, Number::multiply(b_minus_one, b_minus_one));
    let im: Number;
    if d.rounded_to_ten().mantissa == 0 {
        im = Number::new(false, 9_999_999_999_000, 100);
    } else {
        let x = Number::multiply(Number::divide(b.magnitude(), d)?, Number::FOUR);
        im = Number::divide(natural_log_one_plus(x)?, Number::FOUR)?.rounded_to_ten();
    }
    let im = im.with_sign(b.negative);
    let b_plus_one = Number::add(b_minus_one, Number::TWO);
    let one_minus = Number::add(a_squared, Number::multiply(b_minus_one, b_plus_one)).negated();
    let twice = a.doubled();
    let mut theta = argument(one_minus, twice, TrigStatus::from_mode(AngleMode::Radians))?;
    if twice.mantissa < 1000 {
        theta = theta.with_sign(b.negative);
    }
    Ok((Number::multiply(theta, Number::HALF).rounded_to_ten(), im))
}

pub fn complex_atan(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |a, b| {
        let result = arc_tangent_of_complex(a, b)?;
        Ok(result)
    })
}

/// atanh z = -i atan(iz).
pub fn complex_atanh(re: DecimalFloat, im: DecimalFloat) -> ComplexResult {
    guarded(re, im, |x, y| {
        let result = arc_tangent_of_complex(y.negated(), x)?;
        Ok((result.1, result.0.negated()))
    })
}

/// What a real function leaves in X, and for the coordinate conversions in Y.
#[derive(Clone, Debug, PartialEq)]
pub struct RealResult {
    pub value: DecimalFloat,
    /// The second result of a conversion to polar or rectangular form, which goes to Y.
    pub second: Option<DecimalFloat>,
    /// Set when a result went past 9.999999999 × 10^99 and was held there.
    pub overflow: bool,
    /// The number of the Error shown, if any. `value` is then X as it was.
    pub error: Option<i32>,
}

/// A thirteen-digit result rounded to ten digits and range-checked.
pub fn real_result(value: Number) -> RealResult {
    let mut overflow = false;
    let checked = value.rounded_to_ten().range_checked(&mut overflow);
    RealResult { value: checked.decimal_float(), second: None, overflow, error: None }
}

/// Two results, for X and Y. Y is range-checked first, and either overflowing sets the flag.
pub fn real_result_pair(x: Number, y: Number) -> RealResult {
    let mut overflow = false;
    let second = y.rounded_to_ten().range_checked(&mut overflow);
    let first = x.rounded_to_ten().range_checked(&mut overflow);
    RealResult {
        value: first.decimal_float(),
        second: Some(second.decimal_float()),
        overflow,
        error: None,
    }
}

/// Runs a function of X. An Error leaves X as it was.
pub fn real(x: DecimalFloat, body: impl FnOnce(Number) -> Result<Number, Failure>) -> RealResult {
    match body(Number::from_decimal(&x)) {
        Ok(value) => real_result(value),
        Err(failure) => RealResult { value: x, second: None, overflow: false, error: Some(failure.code) },
    }
}

/// Runs a function of X with two results.
pub fn real_pair(x: DecimalFloat, body: impl FnOnce(Number) -> Result<(Number, Number), Failure>) -> RealResult {
    match body(Number::from_decimal(&x)) {
        Ok((first, second)) => real_result_pair(first, second),
        Err(failure) => RealResult { value: x, second: None, overflow: false, error: Some(failure.code) },
    }
}

/// ln x. Zero or a negative number is Error 0.
pub fn real_ln(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(natural_log(x)?))
}

/// log x, as ln x divided by ln 10 at thirteen digits.
pub fn real_log(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        let ln10_number = Number::new(false, LN10, 0);
        Ok(Number::divide(natural_log(x)?, ln10_number)?)
    })
}

/// e^x.
pub fn real_exp(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(exponential(x)?))
}

/// 10^x, as e^(x ln 10) with all fourteen digits of the product.
pub fn real_ten_to_x(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        let ln10_number = Number::new(false, LN10, 0);
        Ok(exponential_of_product(ln10_number, x)?)
    })
}

/// Whether a number is an odd integer, or nil if it has a fraction.
fn is_odd_integer(x: Number) -> Option<bool> {
    let e = x.exponent;
    if e < 0 {
        return if x.mantissa != 0 { None } else { Some(false) };
    }
    if e >= 13 {
        return Some(false);
    }
    if e < 12 && x.mantissa % Number::powers_of_ten()[12 - e as usize] != 0 {
        return None;
    }
    Some(x.mantissa / Number::powers_of_ten()[12 - e as usize] % 2 == 1)
}

/// y^x, as e^(x ln|y|). A negative y needs a whole x, and the result is then
/// negative when x is odd. Zero to a power that is not positive is Error 0.
pub fn real_power(y: DecimalFloat, x: DecimalFloat) -> RealResult {
    real(x, |x| {
        let y = Number::from_decimal(&y);
        let mut negate = false;
        if y.negative {
            match is_odd_integer(x) {
                Some(odd) => negate = odd,
                None => return Err(Failure::IMPROPER_OPERATION),
            }
        }
        if y.mantissa == 0 {
            if x.mantissa == 0 || x.negative {
                return Err(Failure::IMPROPER_OPERATION);
            }
            return Ok(Number::ZERO);
        }
        let result = exponential_of_product(natural_log(y.magnitude())?, x)?;
        Ok(if negate { result.negated() } else { result })
    })
}

/// The square root. A negative number is Error 0.
pub fn real_sqrt(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(square_root(x)?))
}

/// 1/x. Zero is Error 0.
pub fn real_reciprocal(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(Number::divide(Number::ONE, x)?))
}

/// x².
pub fn real_square(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(Number::multiply(x, x)))
}

/// x percent of y, with y the multiplicand.
pub fn real_percent(y: DecimalFloat, x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(Number::multiply(Number::from_decimal(&y), x.scaled(-2))))
}

/// The percent difference of x from y: (x - y) / (y / 100). A zero y is Error 0.
pub fn real_percent_change(y: DecimalFloat, x: DecimalFloat) -> RealResult {
    real(x, |x| {
        let y = Number::from_decimal(&y);
        Ok(Number::divide(Number::add(x, y.negated()), y.scaled(-2))?)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Circular {
    Sine,
    Cosine,
    Tangent,
}

/// The sine, cosine or tangent of a ten-digit angle, to thirteen digits. The angle
/// is reduced to an eighth of a turn; its tangent or cotangent t, whichever the
/// quadrant calls for, is the answer for the tangent, and 1 / sqrt(1 + t²) for the
/// sine and cosine.
fn circular(x: Number, mode: AngleMode, function: Circular) -> Result<Number, Failure> {
    let mut quadrant = Quadrant {
        exchange: function == Circular::Sine,
        two_signs: function != Circular::Tangent,
        ..Default::default()
    };
    if x.negative {
        quadrant.negate_second = true;
        if function != Circular::Cosine {
            quadrant.negate = true;
        }
    }
    let theta = reduced_angle(x.mantissa, x.exponent, mode, &mut quadrant)?;
    let mut t = if quadrant.exchange {
        reduced_cotangent(theta)?
    } else {
        reduced_tangent(theta)?
    };
    if function == Circular::Tangent {
        // The tangent of a quarter turn is left positive, to overflow.
        if t == infinite_tangent() {
            return Ok(t);
        }
    } else {
        let hyp = hypotenuse_with_one(if t.mantissa == 0 { Number::ZERO } else { t })?;
        t = Number::divide(Number::ONE, hyp)?;
    }
    Ok(if quadrant.negate { t.negated() } else { t })
}

pub fn real_sin(x: DecimalFloat, mode: AngleMode) -> RealResult {
    real(x, |x| circular(x, mode, Circular::Sine))
}

pub fn real_cos(x: DecimalFloat, mode: AngleMode) -> RealResult {
    real(x, |x| circular(x, mode, Circular::Cosine))
}

pub fn real_tan(x: DecimalFloat, mode: AngleMode) -> RealResult {
    real(x, |x| circular(x, mode, Circular::Tangent))
}

/// The arc sine. Above 1 in magnitude is Error 0.
pub fn real_asin(x: DecimalFloat, mode: AngleMode) -> RealResult {
    real(x, |x| {
        let status = TrigStatus::from_mode(mode).union(TrigStatus::ARC_SINE | TrigStatus::BIT13);
        arc_tangent_with_sign(x, status, x.negative)
    })
}

/// The arc cosine. Above 1 in magnitude is Error 0.
pub fn real_acos(x: DecimalFloat, mode: AngleMode) -> RealResult {
    real(x, |x| {
        let status = TrigStatus::from_mode(mode)
            .union(TrigStatus::ARC_SINE | TrigStatus::BIT13 | TrigStatus::COMPLEMENT);
        arc_tangent_with_sign(x, status, x.negative)
    })
}

pub fn real_atan(x: DecimalFloat, mode: AngleMode) -> RealResult {
    real(x, |x| {
        let status = TrigStatus::from_mode(mode);
        arc_tangent_with_sign(x, status, x.negative)
    })
}

/// To polar form: the magnitude of x + iy goes to X and its angle to Y.
pub fn real_to_polar(x: DecimalFloat, y: DecimalFloat, mode: AngleMode) -> RealResult {
    real_pair(x, |x| {
        let y = Number::from_decimal(&y);
        Ok((modulus(x, y)?, argument(x, y, TrigStatus::from_mode(mode))?))
    })
}

/// To rectangular form: `x` is the magnitude and `y` the angle; r cos goes to X
/// and r sin to Y.
pub fn real_to_rectangular(x: DecimalFloat, y: DecimalFloat, mode: AngleMode) -> RealResult {
    real_pair(x, |radius| {
        let parts = rectangular(Number::from_decimal(&y), Some(radius), mode)?;
        Ok(parts)
    })
}

/// Degrees to radians: x times π/2, over 90.
pub fn real_to_radians(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(Number::divide(Number::multiply(half_pi_number(), x), Number::NINETY)?))
}

/// Radians to degrees: x times 90, over π/2.
pub fn real_to_degrees(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(Number::divide(Number::multiply(x, Number::NINETY), half_pi_number())?))
}

/// The digit position where the fraction of the minutes starts, or nil when the
/// number is too large to have minutes and seconds among its ten digits.
fn minutes_position(exponent: i32) -> Option<i32> {
    if exponent >= 9 {
        return None;
    }
    if exponent <= -3 {
        return Some(12);
    }
    Some(9 - exponent)
}

/// Decimal hours to hours, minutes and seconds as H.MMSS. Each of the two
/// fractions is multiplied by 0.6 in place, by taking off four tenths of it, and
/// the number is rounded to ten digits after each.
pub fn to_hours_minutes_seconds(x: Number) -> Number {
    let position = match minutes_position(x.exponent) {
        Some(p) if x.mantissa != 0 => p,
        _ => return x,
    };
    let mut c = x.mantissa;
    for place in [(position + 2).min(13), position] {
        let modulus = Number::powers_of_ten()[(place + 1) as usize];
        let fraction = c % modulus;
        c = c - fraction + (fraction - 4 * (fraction / 10)) % modulus;
        c = (c + c % 1000) % TEN_TO_14;
        c -= c % 1000;
    }
    Number::normalized(x.negative, c, x.exponent)
}

/// H.MMSS to decimal hours. Each of the two fractions is divided by 0.6 in place,
/// as the sum of the series 1 + 0.6 + 0.06 + ... times it.
pub fn to_decimal_hours(x: Number) -> Number {
    let position = match minutes_position(x.exponent) {
        Some(p) if x.mantissa != 0 => p,
        _ => return x,
    };
    let mut c = x.mantissa;
    let mut a: u64 = 0;
    for place in [position, (position + 2).min(13)] {
        let modulus = Number::powers_of_ten()[(place + 1) as usize];
        let mut g = (c % modulus / 10 + a) % modulus;
        c -= c % modulus;
        let mut term = (g - 4 * (g / 10)) % modulus;
        loop {
            g = (g + term) % modulus;
            term /= 10;
            if term == 0 {
                break;
            }
        }
        a = g;
    }
    a = (a * 10 + c) % TEN_TO_14;
    Number::normalized(x.negative, a, x.exponent)
}

/// Decimal hours to H.MMSS.
pub fn real_to_hms(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(to_hours_minutes_seconds(x)))
}

/// H.MMSS to decimal hours.
pub fn real_to_hours(x: DecimalFloat) -> RealResult {
    real(x, |x| Ok(to_decimal_hours(x)))
}

/// Zero or below 10^-7 in magnitude, where the hyperbolic functions are x or 1.
fn is_tiny_for_hyperbolic(x: Number) -> bool {
    x.mantissa == 0 || x.exponent < -7
}

/// sinh|x|, or with `tangent` tanh|x|, to thirteen digits. With w = e^|x| - 1 kept
/// accurate for a small x, e^x - e^-x is w + w / e^x.
fn hyperbolic_sine(x: Number, tangent: bool) -> Result<Number, Failure> {
    let (power, power_minus_one) = exponential_and_minus_one(x.magnitude())?;
    let difference = Number::add(power_minus_one, Number::divide_raw(power_minus_one, power)?);
    if !tangent {
        return Ok(Number::multiply(difference, Number::HALF));
    }
    Ok(Number::divide(difference, Number::add(power, Number::divide(Number::ONE, power)?))?)
}

pub fn real_sinh(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        if is_tiny_for_hyperbolic(x) {
            return Ok(x);
        }
        Ok(hyperbolic_sine(x, false)?.rounded_to_ten().with_sign(x.negative))
    })
}

pub fn real_tanh(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        if is_tiny_for_hyperbolic(x) {
            return Ok(x);
        }
        Ok(hyperbolic_sine(x, true)?.rounded_to_ten().with_sign(x.negative))
    })
}

/// cosh x, as (e^|x| + 1 / e^|x|) / 2.
pub fn real_cosh(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        if is_tiny_for_hyperbolic(x) {
            return Ok(Number::ONE);
        }
        let power = exponential(x.magnitude())?;
        Ok(Number::multiply(
            Number::add(power, Number::divide(Number::ONE, power)?),
            Number::HALF,
        ))
    })
}

/// asinh x, as ln(1 + |x| + x² / (1 + sqrt(1 + x²))).
pub fn real_asinh(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        if is_tiny_for_hyperbolic(x) {
            return Ok(x);
        }
        let square = Number::multiply(x, x);
        let y = Number::divide(
            square,
            Number::add(square_root(Number::add(square, Number::ONE))?, Number::ONE),
        )?;
        Ok(natural_log_one_plus(Number::add(y, x.magnitude()))?.rounded_to_ten().with_sign(x.negative))
    })
}

/// acosh x, as ln(1 + (x - 1) + sqrt((x - 1)(x + 1))). Below 1 is Error 0.
pub fn real_acosh(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        let less = Number::add(x, Number::MINUS_ONE);
        let root = square_root(Number::multiply(less, Number::add(Number::ONE, x)))?;
        Ok(natural_log_one_plus(Number::add(less, root))?)
    })
}

/// atanh x, as ln(1 + 2|x| / (1 - |x|)) / 2. At ±1 it overflows, and beyond is Error 0.
pub fn real_atanh(x: DecimalFloat) -> RealResult {
    real(x, |x| {
        if is_tiny_for_hyperbolic(x) {
            return Ok(x);
        }
        if x.mantissa == TEN_TO_12 && x.exponent == 0 {
            return Ok(Number::new(x.negative, 9_999_999_999_000, 100));
        }
        let twice = Number::add(x, x).magnitude();
        let ratio = Number::divide(twice, Number::add(Number::ONE, x.magnitude().negated()))?;
        Ok(Number::multiply(natural_log_one_plus(ratio)?, Number::HALF)
            .rounded_to_ten()
            .with_sign(x.negative))
    })
}

/// n! for n from 0 to 99, by repeated addition in a twelve-digit register, as a
/// ten-digit value. The final rounding doubles the three guard digits and then
/// has the exponent added on top of them as well, as the firmware does, so a
/// large exponent can round up a value below one half.
#[allow(unused_assignments)] // `previous` is seeded for the first step, as in the firmware.
fn factorial_of_integer(n: i32) -> Number {
    let mut tens = n / 10;
    let mut units = n % 10;
    let mut product = Number::powers_of_ten()[11];
    let mut previous = product;
    let mut exponent: i32 = 0;
    loop {
        if product >= TEN_TO_12 {
            product /= 10;
            exponent += 1;
        }
        let mut a = (units as u64) * product;
        if tens > 0 {
            a = a / 10 + 1 + (tens as u64) * product;
            exponent += 1;
        }
        previous = product;
        product = a;
        units -= 1;
        if units < 0 {
            units = 9;
            tens -= 1;
            if tens < 0 {
                break;
            }
        }
    }
    let mut a = previous * 10;
    a = (a + a % 1000) % TEN_TO_13 + exponent as u64;
    Number::new(false, a - a % 1000, exponent)
}

/// How many factors x + 1, x + 2, ... the argument of the gamma series is raised
/// by: the whole part of 3 - x, and not below zero.
fn gamma_shift(x: Number) -> Number {
    let distance = Number::add(x.negated(), Number::new(false, 3 * TEN_TO_12, 0)).rounded_to_ten();
    if distance.negative {
        Number::ZERO
    } else {
        distance.integer_part()
    }
}

/// x! = Γ(x + 1) for a ten-digit x that is not a whole number in range. The
/// argument is raised to 3 or more, the logarithm of the gamma function is found
/// from a continued fraction in z², and the factors it was raised by are divided out.
fn gamma(x: Number) -> Result<Number, Failure> {
    let mut k = gamma_shift(x);
    let z = Number::add(Number::add(k, x), Number::ONE);
    let w = Number::multiply(Number::multiply(z, z), Number::new(false, 1_200_000_000_000, 1));
    let mut t = Number::divide(
        Number::new(true, 4_959_200_000_000, 2),
        Number::add(w, Number::new(false, 5_500_000_000_000, 1)),
    )?;
    t = Number::divide(
        Number::new(true, 5_359_200_000_000, 2),
        Number::add(w, Number::add(t, Number::new(false, 3_034_800_000_000, 1))),
    )?;
    let p = Number::add(t, Number::new(false, 6_535_100_000_000, 1));
    t = Number::divide(
        Number::new(true, 8_480_000_000_000, 0),
        Number::add(Number::multiply(w, Number::new(false, 7 * TEN_TO_12, 0)), p),
    )?;
    let d = Number::add(w, Number::add(t, Number::new(false, 4 * TEN_TO_12, -1)));
    // ln sqrt(2π).
    let log_root_two_pi = Number::new(false, 9_189_385_332_070, -1);
    let s2 = Number::add(z.negated(), Number::add(Number::divide(z, d)?, log_root_two_pi));
    let minus_half = Number::new(true, 5 * TEN_TO_12, -1);
    let log_gamma = Number::add(Number::multiply(natural_log(z)?, Number::add(z, minus_half)), s2);
    let mut g = exponential(log_gamma)?;
    while k.mantissa != 0 {
        g = Number::divide(g, Number::add(k, x))?;
        k = Number::add(k, Number::MINUS_ONE);
    }
    Ok(g)
}

/// x!, by the integer routine for whole numbers from 0 to 99 and the gamma
/// function otherwise. A negative whole number overflows.
pub fn factorial(x: Number) -> Result<Number, Failure> {
    let e = x.exponent;
    if x.mantissa != 0 && e < 0 {
        return Ok(gamma(x)?.rounded_to_ten());
    }
    if x.is_whole() {
        if x.negative {
            return Ok(Number::new(true, TEN_TO_12, 100));
        }
        if e >= 2 {
            return Ok(Number::new(false, x.mantissa, e + 100));
        }
        return Ok(factorial_of_integer((x.mantissa / Number::powers_of_ten()[(12 - e) as usize]) as i32));
    }
    if e >= 2 {
        return Ok(if x.negative { Number::ZERO } else { Number::new(false, TEN_TO_12, 100) });
    }
    Ok(gamma(x)?.rounded_to_ten())
}

/// x!, or Γ(x + 1) when x is not a whole number.
pub fn real_factorial(x: DecimalFloat) -> RealResult {
    real(x, |x| factorial(x))
}

/// Whether a number can be a count: a whole number that is not negative.
fn is_count(t: Number) -> bool {
    !t.negative && t.is_whole()
}

/// Permutations or combinations of y things taken x at a time, as a running
/// product of ten-digit factors that stops once it overflows. For combinations
/// the smaller of x and y - x is the number of factors, and each is divided by
/// its index. Anything but whole numbers with x no more than y is Error 0.
fn arrangements(x: Number, y: Number, combinations: bool) -> Result<Number, Failure> {
    if !is_count(x) || !is_count(y) || (y.mantissa != 0 && y.exponent >= 10) {
        return Err(Failure::IMPROPER_OPERATION);
    }
    let mut base = Number::add(y, x.negated()).rounded_to_ten();
    if base.negative {
        return Err(Failure::IMPROPER_OPERATION);
    }
    let mut count = x;
    if combinations && Number::add(base, x.negated()).rounded_to_ten().negative {
        std::mem::swap(&mut base, &mut count);
    }
    if count.mantissa == 0 {
        return Ok(Number::ONE);
    }
    let mut i = Number::ONE;
    let mut product = Number::add(Number::ONE, base);
    while i != count {
        i = Number::add(i, Number::ONE).rounded_to_ten();
        let mut factor = Number::add(i, base);
        if combinations {
            factor = Number::divide(factor, i)?;
        }
        product = Number::multiply(factor, product);
        if product.rounded_to_ten().exponent > 99 {
            break;
        }
    }
    Ok(product.rounded_to_ten())
}

/// Py,x: the permutations of y things taken x at a time.
pub fn real_permutations(y: DecimalFloat, x: DecimalFloat) -> RealResult {
    real(x, |x| arrangements(x, Number::from_decimal(&y), false))
}

/// Cy,x: the combinations of y things taken x at a time.
pub fn real_combinations(y: DecimalFloat, x: DecimalFloat) -> RealResult {
    real(x, |x| arrangements(x, Number::from_decimal(&y), true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_root_of_four_is_two() {
        assert_eq!(square_root(Number::FOUR).unwrap(), Number::TWO);
    }

    #[test]
    fn square_root_of_two() {
        // sqrt(2) = 1.4142135623730..., dropped to thirteen digits.
        let root = square_root(Number::TWO).unwrap();
        assert_eq!(root.mantissa, 1_414_213_562_373);
        assert_eq!(root.exponent, 0);
        assert!(!root.negative);
    }

    #[test]
    fn natural_log_of_one_is_zero() {
        assert_eq!(natural_log(Number::ONE).unwrap(), Number::ZERO);
    }

    #[test]
    fn natural_log_of_ten() {
        // ln 10 = 2.3025850929940...
        let log = natural_log(Number::new(false, TEN_TO_12, 1)).unwrap();
        assert_eq!(log.mantissa, 2_302_585_092_994);
        assert_eq!(log.exponent, 0);
    }

    #[test]
    fn exponential_of_zero_is_one() {
        assert_eq!(exponential(Number::ZERO).unwrap(), Number::ONE);
    }

    #[test]
    fn exponential_of_one() {
        // e = 2.7182818284590... The firmware's pseudo-division and pseudo-multiplication
        // drop digits rather than round, so the thirteenth digit lands one low, at ...458.
        let e = exponential(Number::ONE).unwrap();
        assert_eq!(e.mantissa, 2_718_281_828_458);
        assert_eq!(e.exponent, 0);
    }

    #[test]
    fn factorial_of_zero_is_one() {
        assert_eq!(factorial_of_integer(0), Number::ONE);
    }

    #[test]
    fn factorial_of_five_is_120() {
        let f = factorial_of_integer(5);
        assert_eq!(f.mantissa, 1_200_000_000_000);
        assert_eq!(f.exponent, 2);
    }

    #[test]
    fn factorial_of_ten_is_3628800() {
        let f = factorial_of_integer(10);
        assert_eq!(f.mantissa, 3_628_800_000_000);
        assert_eq!(f.exponent, 6);
    }

    #[test]
    fn sine_and_cosine_of_a_quarter_turn() {
        // 90 degrees = 9.0 × 10^1.
        let ninety = Number::new(false, 9 * TEN_TO_12, 1);
        let (cosine, sine) = cosine_and_sine(ninety, true).unwrap();
        // sin 90° = 1, cos 90° = 0 (to thirteen digits).
        assert_eq!(sine.magnitude().mantissa, TEN_TO_12);
        assert_eq!(sine.exponent, 0);
        assert!(cosine.mantissa < 1000 || cosine.is_zero());
    }

    #[test]
    fn divide_round_trip() {
        let q = Number::divide(Number::new(false, 7 * TEN_TO_12, 0), Number::TWO).unwrap();
        // 7 / 2 = 3.5
        assert_eq!(q.mantissa, 3_500_000_000_000);
        assert_eq!(q.exponent, 0);
    }

    fn ext(n: i64) -> Extended {
        Extended::from_decimal(DecimalFloat::from(n))
    }

    #[test]
    fn extended_add() {
        let sum = ext(2) + ext(3);
        assert_eq!(sum.mantissa, 5_000_000_000_000);
        assert_eq!(sum.exponent, 0);
    }

    #[test]
    fn extended_mul() {
        let product = ext(2) * ext(3);
        assert_eq!(product.mantissa, 6_000_000_000_000);
        assert_eq!(product.exponent, 0);
    }

    #[test]
    fn extended_divide() {
        let q = ext(7) / ext(2);
        // 3.5
        assert_eq!(q.mantissa, 3_500_000_000_000);
        assert_eq!(q.exponent, 0);
    }

    #[test]
    fn extended_square_root() {
        let root = ext(4).square_root();
        assert_eq!(root.mantissa, 2_000_000_000_000);
        assert_eq!(root.exponent, 0);
    }
}

// ---------------------------------------------------------------------------
// Extended: the thirteen-digit number the statistical sums are kept in. It has the
// same shape as Number but its own arithmetic: division is an exact integer
// quotient and the square root starts from a floating-point estimate, so the two
// types are kept apart. (Port of Extended.swift.)
// ---------------------------------------------------------------------------

const EXT_LOW: u64 = 1_000_000_000_000;
const EXT_HIGH: u64 = 10_000_000_000_000;

/// A number as the HP-15C holds it part-way through a calculation: thirteen digits,
/// with whatever falls off the end dropped, not rounded. Answers are rounded to ten
/// digits only when they are stored.
// The serde derives are an addition to SN12CL's file: the 15C's SOLVE and ∫ states
// carry Extended values, and the calculator saves its whole state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Extended {
    pub negative: bool,
    /// Zero, or thirteen digits in 1_000_000_000_000...9_999_999_999_999.
    pub mantissa: u64,
    /// Power of ten of the leading mantissa digit.
    pub exponent: i32,
}

impl Extended {
    pub const ZERO: Extended = Extended { negative: false, mantissa: 0, exponent: 0 };

    pub const fn new(negative: bool, mantissa: u64, exponent: i32) -> Extended {
        Extended { negative, mantissa, exponent }
    }

    /// A ten-digit number, exactly.
    pub fn from_decimal(value: DecimalFloat) -> Extended {
        Extended {
            negative: value.negative,
            mantissa: value.mantissa * 1000,
            exponent: value.exponent,
        }
    }

    pub fn is_zero(self) -> bool {
        self.mantissa == 0
    }

    /// The number with the opposite sign. Zero stays a plain zero.
    pub fn negated(self) -> Extended {
        if self.is_zero() {
            self
        } else {
            Extended::new(!self.negative, self.mantissa, self.exponent)
        }
    }

    /// Rounded to the ten digits of a stored number.
    pub fn rounded(self) -> DecimalFloat {
        DecimalFloat::make(self.negative, self.mantissa as u128, self.exponent - 12).0
    }

    /// Rounded to ten digits but kept as it is otherwise, with no limit on its size.
    pub fn rounded_to_ten(self) -> Extended {
        let mut mantissa = (self.mantissa + 500) / 1000 * 1000;
        let mut exponent = self.exponent;
        if mantissa >= EXT_HIGH {
            mantissa /= 10;
            exponent += 1;
        }
        Extended::new(self.negative, mantissa, exponent)
    }

    /// Rounded to ten digits, with whether that overflowed.
    pub fn result(self) -> (DecimalFloat, bool) {
        DecimalFloat::make(self.negative, self.mantissa as u128, self.exponent - 12)
    }

    /// The square root, to thirteen digits. The number must not be negative.
    pub fn square_root(self) -> Extended {
        if self.is_zero() {
            return Extended::ZERO;
        }
        let even = self.exponent % 2 == 0;
        let radicand = (self.mantissa as u128) * DecimalFloat::pow10(if even { 12 } else { 13 });
        let mut root = (radicand as f64).sqrt() as u128;
        while root * root > radicand {
            root -= 1;
        }
        while (root + 1) * (root + 1) <= radicand {
            root += 1;
        }
        Extended::new(false, root as u64, (self.exponent - if even { 0 } else { 1 }) / 2)
    }
}

impl std::ops::Add for Extended {
    type Output = Extended;
    fn add(self, other: Self) -> Extended {
        if self.is_zero() {
            return other;
        }
        if other.is_zero() {
            return self;
        }
        let a_is_larger = if self.exponent != other.exponent {
            self.exponent > other.exponent
        } else {
            self.mantissa >= other.mantissa
        };
        let (large, small) = if a_is_larger { (self, other) } else { (other, self) };
        let shift = large.exponent - small.exponent;
        let mut result = Extended::new(large.negative, 0, large.exponent);
        if large.negative == small.negative {
            // The smaller number is shifted down to line up, losing digits.
            result.mantissa =
                large.mantissa + if shift < 13 { small.mantissa / DecimalFloat::pow10(shift) as u64 } else { 0 };
        } else if shift == 0 {
            result.mantissa = large.mantissa - small.mantissa;
        } else {
            // The larger number gains a fourteenth digit, and the smaller one is rounded
            // away from zero as it is shifted down.
            let divisor = DecimalFloat::pow10((shift - 1).min(13)) as u64;
            let taken = if shift - 1 < 13 { (small.mantissa + divisor - 1) / divisor } else { 0 };
            result.mantissa = large.mantissa * 10 - taken;
            result.exponent -= 1;
        }
        if result.mantissa == 0 {
            return Extended::ZERO;
        }
        while result.mantissa >= EXT_HIGH {
            result.mantissa /= 10;
            result.exponent += 1;
        }
        while result.mantissa < EXT_LOW {
            result.mantissa *= 10;
            result.exponent -= 1;
        }
        result
    }
}

impl std::ops::Sub for Extended {
    type Output = Extended;
    fn sub(self, other: Self) -> Extended {
        self + other.negated()
    }
}

impl std::ops::Mul for Extended {
    type Output = Extended;
    fn mul(self, other: Self) -> Extended {
        if self.is_zero() || other.is_zero() {
            return Extended::ZERO;
        }
        let mut result = Extended::new(
            self.negative != other.negative,
            0,
            self.exponent + other.exponent,
        );
        // The machine multiplies one digit of `other` at a time, from the last, dropping
        // a digit of the running total at every step, so the last digit can depend on
        // the order.
        let mut total: u64 = 0;
        let mut multiplier = other.mantissa;
        for _ in 0..13 {
            total = total / 10 + self.mantissa * (multiplier % 10);
            multiplier /= 10;
        }
        if total >= EXT_HIGH {
            total /= 10;
            result.exponent += 1;
        }
        result.mantissa = total;
        result
    }
}

impl std::ops::Div for Extended {
    type Output = Extended;
    fn div(self, other: Self) -> Extended {
        if self.is_zero() {
            return Extended::ZERO;
        }
        let mut result = Extended::new(
            self.negative != other.negative,
            0,
            self.exponent - other.exponent,
        );
        let quotient = (self.mantissa as u128) * DecimalFloat::pow10(13) / (other.mantissa as u128);
        if quotient >= EXT_HIGH as u128 {
            result.mantissa = (quotient / 10) as u64;
        } else {
            result.mantissa = quotient as u64;
            result.exponent -= 1;
        }
        result
    }
}
