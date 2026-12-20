// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! A number held as the unevaluated sum of two doubles, good for about 31 decimal
//! digits. (Port of DoubleDouble.swift.)
//!
//! The calculator's numbers have ten digits. Working out a function with three times
//! that many, then rounding once, plays the part of the extra digits the real machine
//! carries internally: the ten digits that come out are the right ones even where a
//! plain double would lose them, such as the sine of a number very close to π.

use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dd {
    pub hi: f64,
    pub lo: f64,
}

impl Dd {
    pub const fn new(value: f64) -> Dd {
        Dd { hi: value, lo: 0.0 }
    }

    pub const fn new_hi_lo(hi: f64, lo: f64) -> Dd {
        Dd { hi, lo }
    }

    pub const ZERO: Dd = Dd::new(0.0);
    pub const ONE: Dd = Dd::new(1.0);
    // The high halves are the f64 constants to the last bit, written as the Swift app's
    // DoubleDouble.swift writes them; clippy takes them for hand-typed approximations.
    #[allow(clippy::approx_constant)]
    pub const PI: Dd = Dd::new_hi_lo(3.141592653589793, 1.2246467991473532e-16);
    #[allow(clippy::approx_constant)]
    pub const HALF_PI: Dd = Dd::new_hi_lo(1.5707963267948966, 6.123233995736766e-17);
    #[allow(clippy::approx_constant)]
    pub const LN10: Dd = Dd::new_hi_lo(2.302585092994046, -2.1707562233822494e-16);

    /// A right angle as the calculator knows it, from π to 13 digits. Reducing radians by
    /// this rather than the true value is what makes the sine of 3.141592654 come out as
    /// −4.1 × 10⁻¹⁰, as it does on the real machine.
    pub fn calculator_half_pi() -> Dd {
        Dd::new(1_570_796_326_795.0) / Dd::new(1e12)
    }

    pub fn radians_per_degree() -> Dd {
        Dd::PI / Dd::new(180.0)
    }

    pub fn radians_per_grad() -> Dd {
        Dd::PI / Dd::new(200.0)
    }

    /// Powers of ten from 10^0 to 10^130, as a table computed on first use.
    pub fn powers_of_ten() -> &'static [Dd; 131] {
        use std::sync::OnceLock;
        static POWERS: OnceLock<[Dd; 131]> = OnceLock::new();
        POWERS.get_or_init(|| {
            let mut powers = [Dd::ZERO; 131];
            powers[0] = Dd::ONE;
            for i in 1..131 {
                powers[i] = powers[i - 1] * Dd::new(10.0);
            }
            powers
        })
    }

    pub fn is_zero(self) -> bool {
        self.hi == 0.0
    }

    pub fn is_negative(self) -> bool {
        self.hi < 0.0
    }

    pub fn negated(self) -> Dd {
        Dd::new_hi_lo(-self.hi, -self.lo)
    }

    pub fn magnitude(self) -> Dd {
        if self.hi < 0.0 {
            self.negated()
        } else {
            self
        }
    }

    pub fn value(self) -> f64 {
        self.hi + self.lo
    }

    /// The exact sum of two doubles.
    fn two_sum(a: f64, b: f64) -> Dd {
        let sum = a + b;
        let virtual_ = sum - a;
        Dd::new_hi_lo(sum, (a - (sum - virtual_)) + (b - virtual_))
    }

    /// The exact sum of two doubles, where the first is the larger in magnitude.
    fn quick_two_sum(a: f64, b: f64) -> Dd {
        let sum = a + b;
        Dd::new_hi_lo(sum, b - (sum - a))
    }

    /// The exact product of two doubles.
    fn two_product(a: f64, b: f64) -> Dd {
        let product = a * b;
        // Swift: (-product).addingProduct(a, b) — the exact remainder, one rounding.
        Dd::new_hi_lo(product, a.mul_add(b, -product))
    }

    /// The largest whole number no greater in magnitude than this one. A number that
    /// falls short of a whole number only by the error of the arithmetic counts as
    /// that whole number.
    pub fn truncated(self) -> Dd {
        let size = self.magnitude();
        let nudged = size + Dd::new(size.hi * 1e-25);
        let mut whole = nudged.hi.floor();
        if whole > nudged.hi || (whole == nudged.hi && nudged.lo < 0.0) {
            whole -= 1.0;
        }
        let result = if whole == nudged.hi {
            Dd::new_hi_lo(whole, nudged.lo.floor())
        } else {
            Dd::new(whole)
        };
        if self.is_negative() {
            result.negated()
        } else {
            result
        }
    }

    /// The sine and cosine of an angle no bigger than about π/4.
    fn small_sine_and_cosine(self) -> (Dd, Dd) {
        let s = self.hi.sin();
        let c = self.hi.cos();
        (Dd::new(s) + Dd::new(c * self.lo), Dd::new(c) + Dd::new(-s * self.lo))
    }

    /// The sine and cosine of `quarter_turns` right angles plus a small `remainder` in radians.
    pub fn sine_and_cosine_quarter(quarter_turns: i64, remainder: Dd) -> (Dd, Dd) {
        let (s, c) = remainder.small_sine_and_cosine();
        match ((quarter_turns % 4) + 4) % 4 {
            0 => (s, c),
            1 => (c, s.negated()),
            2 => (s.negated(), c.negated()),
            _ => (c.negated(), s),
        }
    }

    /// The sine and cosine of an angle in radians.
    pub fn sine_and_cosine(self) -> (Dd, Dd) {
        let turns = (self.hi / Dd::calculator_half_pi().hi).round();
        if turns.abs() >= 1e15 {
            return (Dd::new(self.hi.sin()), Dd::new(self.hi.cos()));
        }
        let remainder = self - Dd::new(turns) * Dd::calculator_half_pi();
        let quarter = (turns.trunc() as i64) % 4;
        Dd::sine_and_cosine_quarter(quarter, remainder)
    }

    pub fn exponential(self) -> Dd {
        let e = self.hi.exp();
        Dd::new(e) + Dd::new(e * self.lo)
    }

    /// The natural logarithm, taking care close to 1 where the answer is small.
    pub fn logarithm(self) -> Dd {
        let excess = self - Dd::ONE;
        if excess.hi.abs() < 0.25 {
            return Dd::new(excess.hi.ln_1p()) + Dd::new(excess.lo / (1.0 + excess.hi));
        }
        Dd::new(self.hi.ln()) + Dd::new(self.lo / self.hi)
    }

    pub fn arc_tangent(self) -> Dd {
        Dd::new(self.hi.atan()) + Dd::new(self.lo / (1.0 + self.hi * self.hi))
    }
}

impl Add for Dd {
    type Output = Dd;
    fn add(self, other: Dd) -> Dd {
        let mut sum = Dd::two_sum(self.hi, other.hi);
        let tail = Dd::two_sum(self.lo, other.lo);
        sum.lo += tail.hi;
        sum = Dd::quick_two_sum(sum.hi, sum.lo);
        sum.lo += tail.lo;
        Dd::quick_two_sum(sum.hi, sum.lo)
    }
}

impl Sub for Dd {
    type Output = Dd;
    fn sub(self, other: Dd) -> Dd {
        self + other.negated()
    }
}

impl Mul for Dd {
    type Output = Dd;
    fn mul(self, other: Dd) -> Dd {
        let mut product = Dd::two_product(self.hi, other.hi);
        product.lo += self.hi * other.lo + self.lo * other.hi;
        Dd::quick_two_sum(product.hi, product.lo)
    }
}

impl Div for Dd {
    type Output = Dd;
    fn div(self, other: Dd) -> Dd {
        let first = self.hi / other.hi;
        let mut remainder = self - other * Dd::new(first);
        let second = remainder.hi / other.hi;
        remainder = remainder - other * Dd::new(second);
        let third = remainder.hi / other.hi;
        Dd::quick_two_sum(first, second) + Dd::new(third)
    }
}

impl PartialOrd for Dd {
    fn partial_cmp(&self, other: &Dd) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Dd {
    fn cmp(&self, other: &Dd) -> std::cmp::Ordering {
        if self.hi < other.hi {
            std::cmp::Ordering::Less
        } else if self.hi > other.hi {
            std::cmp::Ordering::Greater
        } else if self.lo < other.lo {
            std::cmp::Ordering::Less
        } else if self.lo > other.lo {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    }
}

impl Eq for Dd {}
