// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! Executing instructions: the stack, the numeric functions, storage and flags.
//! (Port of Calculator+Functions.swift.)

use crate::calculator::{CalcError, Calculator, Value};
use crate::dd::Dd;
use crate::decimal::{DecimalFloat, Format};
use crate::firmware::{self, AngleMode, ComplexResult, Extended, RealResult};
use crate::op::{Arithmetic, Fn, Register, Trig};

/// The sums in R2 to R7 and the combinations of them the formulas use, worked out
/// to thirteen digits from the ten-digit sums.
struct Sums {
    n: Extended,
    sum_x: Extended,
    sum_y: Extended,
    m: Extended,
    nn: Extended,
    p: Extended,
}

impl Calculator {
    /// Executes one instruction, from the keyboard or as a line of a running program.
    /// `user` says whether a matrix-element instruction steps R0 and R1.
    pub fn perform(&mut self, op: crate::op::Op, in_program: bool, user: bool) -> Result<(), CalcError> {
        use crate::op::Op;
        match op {
            Op::Digit(digit) => {
                self.enter_digit(digit);
                return Ok(());
            }
            Op::Dot => {
                self.enter_point();
                return Ok(());
            }
            Op::Eex => {
                self.enter_exponent();
                return Ok(());
            }
            Op::Chs if self.entering => {
                if self.entry.exponent.is_some() {
                    self.entry.exponent_negative = !self.entry.exponent_negative;
                } else if !self.entry.value().is_zero() {
                    self.entry.negative = !self.entry.negative;
                }
                self.update_entry();
                return Ok(());
            }
            Op::Enter => {
                self.end_entry();
                self.lift();
                self.lift_enabled = false;
                self.keeps_imaginary = false;
                return Ok(());
            }
            Op::Clx => {
                self.clear_x();
                return Ok(());
            }
            _ => {}
        }

        self.end_entry();
        match op {
            Op::Chs => match self.x {
                Value::Number(number) => {
                    // Changing the sign of zero does nothing at all, stack lift included.
                    if number.is_zero() {
                        return Ok(());
                    }
                    self.x = Value::Number(number.negated());
                }
                Value::Matrix(index) => self.negate_matrix(index),
            },
            Op::Fn(f) => {
                if self.function(f, in_program)? {
                    return Ok(());
                }
            }
            Op::Sto(register, arithmetic) => self.store(register, arithmetic, user, in_program)?,
            Op::Rcl(register, arithmetic) => self.recall(register, arithmetic, user, in_program)?,
            Op::StoElement(matrix) => {
                // From the keyboard, the element's name shows while the key is held.
                let shown = self.store_element_by_stack(matrix)?;
                if !in_program {
                    self.transient = Some(shown);
                }
            }
            Op::RclElement(matrix) => {
                let shown = self.recall_element_by_stack(matrix)?;
                if !in_program {
                    self.transient = Some(shown);
                }
            }
            Op::StoMatrix(matrix) => self.store_matrix(matrix)?,
            Op::RclMatrix(matrix) => self.push(Value::Matrix(matrix)),
            Op::StoResult => {
                let index = match self.x {
                    Value::Matrix(index) => index,
                    _ => return Err(CalcError::Code(11)),
                };
                self.result_matrix = index;
            }
            Op::RclResult => self.push(Value::Matrix(self.result_matrix)),
            Op::StoRandom => {
                // The seed is the number's ten digits taken as a fraction: 12.5 gives 0.125. A
                // number below one is used as it is, to ten decimal places.
                let seed = self.number(self.x)?;
                self.random_seed = if seed.exponent >= 0 {
                    seed.mantissa
                } else if seed.exponent < -10 {
                    0
                } else {
                    seed.mantissa / (DecimalFloat::pow10(-seed.exponent - 1) as u64)
                };
            }
            Op::RclRandom => {
                let value = DecimalFloat::make(false, self.random_seed as u128, -10).0;
                self.push(Value::Number(value));
            }
            Op::RclSigma => {
                // Σx into X and Σy into Y.
                self.check_register(7)?;
                let sum_x = self.registers[3];
                let sum_y = self.registers[5];
                self.push(sum_y);
                self.lift_enabled = true;
                self.push(sum_x);
            }
            Op::Dim(dimension) => self.set_dimensions(dimension)?,
            Op::RclDim(dimension) => self.recall_dimensions(dimension)?,
            Op::Exchange(register) => {
                let stored = self.read_register(register)?;
                self.write_register(register, self.x)?;
                self.x = stored;
            }
            Op::Dse(register) => {
                if self.count(register, -1)? && in_program {
                    self.pc += 1;
                }
            }
            Op::Isg(register) => {
                if self.count(register, 1)? && in_program {
                    self.pc += 1;
                }
            }
            Op::Display(new_format, digits) => {
                self.format = new_format;
                self.places = match digits {
                    Some(digits) => digits,
                    None => self.index_digits()?,
                };
            }
            Op::SetFlag(flag) => self.set_flag(self.flag_number(flag)?, true)?,
            Op::ClearFlag(flag) => self.set_flag(self.flag_number(flag)?, false)?,
            Op::TestFlag(flag) => {
                let number = self.flag_number(flag)?;
                if !self.flags[number] && in_program {
                    self.pc += 1;
                }
            }
            Op::Test(test) => {
                if !self.comparison(test)? && in_program {
                    self.pc += 1;
                }
            }
            Op::Matrix(function) => self.matrix_function(function, in_program)?,
            Op::Result(matrix) => self.result_matrix = matrix as usize,
            Op::Label(_) => {}
            Op::Gto(label) => self.pc = self.target(label)?,
            Op::Gsb(label) => {
                let line = self.target(label)?;
                if self.return_stack.iter().filter(|&&l| l >= 0).count() >= 7 {
                    return Err(CalcError::Code(5));
                }
                self.return_stack.push(self.pc as i32);
                self.pc = line;
            }
            Op::Solve(label) => self.begin_solve(label, in_program)?,
            Op::Integrate(label) => self.begin_integrate(label, in_program)?,
            Op::Hyperbolic(trig) => self.hyperbolic(trig)?,
            Op::InverseHyperbolic(trig) => self.inverse_hyperbolic(trig)?,
            _ => {}
        }
        if !op.is_neutral() {
            self.enable_lift();
        }
        Ok(())
    }
}
impl Calculator {
    /// Executes a function that takes no further keys. Returns true if it has already
    /// settled stack lift itself.
    fn function(&mut self, f: Fn, in_program: bool) -> Result<bool, CalcError> {
        match f {
            // Stack.
            Fn::RollDown => {
                let (x, y, z, t) = (self.y, self.z, self.t, self.x);
                (self.x, self.y, self.z, self.t) = (x, y, z, t);
                let (xi, yi, zi, ti) = (self.yi, self.zi, self.ti, self.xi);
                (self.xi, self.yi, self.zi, self.ti) = (xi, yi, zi, ti);
            }
            Fn::RollUp => {
                let (x, y, z, t) = (self.t, self.x, self.y, self.z);
                (self.x, self.y, self.z, self.t) = (x, y, z, t);
                let (xi, yi, zi, ti) = (self.ti, self.xi, self.yi, self.zi);
                (self.xi, self.yi, self.zi, self.ti) = (xi, yi, zi, ti);
            }
            Fn::Swap => {
                // The exchange swaps the whole registers: in Complex mode the
                // imaginary parts go with them.
                std::mem::swap(&mut self.x, &mut self.y);
                std::mem::swap(&mut self.xi, &mut self.yi);
            }
            Fn::LastX => self.push_with(self.last_x, self.last_xi),
            Fn::Pi => self.push(Value::Number(DecimalFloat::PI)),

            // Arithmetic.
            Fn::Add => self.arithmetic(Arithmetic::Add)?,
            Fn::Subtract => self.arithmetic(Arithmetic::Subtract)?,
            Fn::Multiply => self.arithmetic(Arithmetic::Multiply)?,
            Fn::Divide => self.arithmetic(Arithmetic::Divide)?,

            // One-number functions.
            Fn::Sqrt => self.one_number(firmware::real_sqrt, firmware::complex_sqrt)?,
            Fn::Square => self.one_number(firmware::real_square, firmware::complex_square)?,
            Fn::Reciprocal => {
                if let Value::Matrix(index) = self.x {
                    self.invert_matrix(index)?;
                } else {
                    self.one_number(firmware::real_reciprocal, firmware::complex_reciprocal)?;
                }
            }
            Fn::Exp => self.one_number(firmware::real_exp, firmware::complex_exp)?,
            Fn::Ln => self.one_number(firmware::real_ln, firmware::complex_ln)?,
            Fn::Tenx => self.one_number(firmware::real_ten_to_x, firmware::complex_ten_to_x)?,
            Fn::Log => self.one_number(firmware::real_log, firmware::complex_log)?,
            Fn::Abs => {
                if self.complex_mode() {
                    let value = self.number(self.x)?;
                    let (size, imaginary) = self.taken_complex(firmware::complex_abs(value, self.xi))?;
                    self.unary(Value::Number(size), Some(imaginary));
                } else {
                    let value = self.number(self.x)?;
                    self.unary(Value::Number(value.magnitude()), None);
                }
            }
            Fn::Int => {
                let value = self.number(self.x)?;
                self.unary(Value::Number(value.integer_part()), None);
            }
            Fn::Frac => {
                let value = self.number(self.x)?;
                self.unary(Value::Number(value.fractional_part()), None);
            }
            Fn::Round => {
                let value = self.rounded_to_display(self.number(self.x)?);
                self.unary(Value::Number(value), None);
            }
            Fn::Factorial => {
                let value = self.number(self.x)?;
                let result = self.taken_real(firmware::real_factorial(value))?;
                self.unary(Value::Number(result), None);
            }
            Fn::Sin => {
                let mode = self.firmware_angle_mode();
                self.one_number(|v| firmware::real_sin(v, mode), firmware::complex_sin)?;
            }
            Fn::Cos => {
                let mode = self.firmware_angle_mode();
                self.one_number(|v| firmware::real_cos(v, mode), firmware::complex_cos)?;
            }
            Fn::Tan => {
                let mode = self.firmware_angle_mode();
                self.one_number(|v| firmware::real_tan(v, mode), firmware::complex_tan)?;
            }
            Fn::Asin => {
                let mode = self.firmware_angle_mode();
                self.one_number(|v| firmware::real_asin(v, mode), firmware::complex_asin)?;
            }
            Fn::Acos => {
                let mode = self.firmware_angle_mode();
                self.one_number(|v| firmware::real_acos(v, mode), firmware::complex_acos)?;
            }
            Fn::Atan => {
                let mode = self.firmware_angle_mode();
                self.one_number(|v| firmware::real_atan(v, mode), firmware::complex_atan)?;
            }
            Fn::ToHms => {
                let value = self.number(self.x)?;
                let result = self.taken_real(firmware::real_to_hms(value))?;
                self.unary(Value::Number(result), None);
            }
            Fn::ToHours => {
                let value = self.number(self.x)?;
                let result = self.taken_real(firmware::real_to_hours(value))?;
                self.unary(Value::Number(result), None);
            }
            Fn::ToRadians => {
                let value = self.number(self.x)?;
                let result = self.taken_real(firmware::real_to_radians(value))?;
                self.unary(Value::Number(result), None);
            }
            Fn::ToDegrees => {
                let value = self.number(self.x)?;
                let result = self.taken_real(firmware::real_to_degrees(value))?;
                self.unary(Value::Number(result), None);
            }

            // Two-number functions.
            Fn::Power => self.power()?,
            Fn::Percent => {
                let y = self.number(self.y)?;
                let x = self.number(self.x)?;
                let result = self.taken_real(firmware::real_percent(y, x))?;
                self.unary(Value::Number(result), None);
            }
            Fn::DeltaPercent => {
                let y = self.number(self.y)?;
                let x = self.number(self.x)?;
                let result = self.taken_real(firmware::real_percent_change(y, x))?;
                self.unary(Value::Number(result), None);
            }
            Fn::ToPolar => self.to_polar()?,
            Fn::ToRectangular => self.to_rectangular()?,
            Fn::Permutations => {
                if let Value::Matrix(index) = self.x {
                    self.complex_to_partitioned(index)?;
                } else {
                    self.counting(false)?;
                }
            }
            Fn::Combinations => {
                if let Value::Matrix(index) = self.x {
                    self.partitioned_to_complex(index)?;
                } else {
                    self.counting(true)?;
                }
            }

            // Complex mode.
            Fn::ComplexI => {
                // The number in X becomes the imaginary part of the number in Y.
                let imaginary = self.number(self.x)?;
                self.number(self.y)?;
                self.set_flag(Self::COMPLEX_FLAG, true)?;
                self.x = self.y;
                self.xi = imaginary;
                self.y = self.z;
                self.z = self.t;
                self.yi = self.zi;
                self.zi = self.ti;
            }
            Fn::ReIm => {
                let real = self.number(self.x)?;
                self.set_flag(Self::COMPLEX_FLAG, true)?;
                self.x = Value::Number(self.xi);
                self.xi = real;
            }

            // Modes.
            Fn::Deg => self.trig_mode = crate::calculator::TrigMode::Degrees,
            Fn::Rad => self.trig_mode = crate::calculator::TrigMode::Radians,
            Fn::Grad => self.trig_mode = crate::calculator::TrigMode::Grads,

            // Statistics.
            Fn::SigmaPlus | Fn::SigmaMinus => {
                self.accumulate(f == Fn::SigmaMinus)?;
                return Ok(true);
            }
            Fn::Mean => {
                let n = Extended::from_decimal(self.statistic(2)?);
                if n.is_zero() {
                    return Err(CalcError::Code(2));
                }
                let sum_x = self.statistic(3)?;
                let sum_y = self.statistic(5)?;
                let mean_x = self.checked((Extended::from_decimal(sum_x) / n).result());
                let mean_y = self.checked((Extended::from_decimal(sum_y) / n).result());
                self.push_pair(mean_x, mean_y);
            }
            Fn::StandardDeviation => {
                let sums = self.sums()?;
                let scale = sums.n * (sums.n - Extended::from_decimal(DecimalFloat::ONE));
                if scale.is_zero() {
                    return Err(CalcError::Code(2));
                }
                let variance_x = sums.m / scale;
                let variance_y = sums.nn / scale;
                if variance_x.negative || variance_y.negative {
                    return Err(CalcError::Code(2));
                }
                let s_x = self.checked(variance_x.square_root().result());
                let s_y = self.checked(variance_y.square_root().result());
                self.push_pair(s_x, s_y);
            }
            Fn::LinearRegression => {
                let sums = self.sums()?;
                if sums.m.is_zero() {
                    return Err(CalcError::Code(2));
                }
                let slope = self.checked((sums.p / sums.m).result());
                let divisor = sums.n * sums.m;
                if divisor.is_zero() {
                    // The HP-15C has made room in the stack and put the slope in Y by the time
                    // it finds it can't work out the intercept.
                    if self.lift_enabled {
                        self.lift();
                    }
                    self.lift();
                    self.y = Value::Number(slope);
                    self.yi = DecimalFloat::ZERO;
                    return Err(CalcError::Code(2));
                }
                let above = sums.m * sums.sum_y;
                let below = sums.p * sums.sum_x;
                let intercept = (above - below) / divisor;
                let intercept = self.checked(intercept.result());
                self.push_pair(intercept, slope);
            }
            Fn::YHat => {
                let value = Extended::from_decimal(self.number(self.x)?);
                let sums = self.sums()?;
                let divisor = sums.n * sums.m;
                let product = sums.m * sums.nn;
                if divisor.is_zero() || product.is_zero() || product.negative {
                    return Err(CalcError::Code(2));
                }
                let estimate = (sums.m * sums.sum_y + sums.p * (sums.n * value - sums.sum_x)) / divisor;
                let correlation = sums.p / product.square_root();
                // The estimate replaces X, and the correlation coefficient goes in above it.
                self.last_x = self.x;
                self.last_xi = self.xi;
                self.t = self.z;
                self.z = self.y;
                self.ti = self.zi;
                self.zi = self.yi;
                self.y = Value::Number(self.checked(correlation.result()));
                self.yi = DecimalFloat::ZERO;
                self.x = Value::Number(self.checked(estimate.result()));
            }
            Fn::ClearSigma => {
                self.check_register(7)?;
                for index in 2..=7 {
                    self.registers[index] = Value::ZERO;
                }
                self.x = Value::ZERO;
                self.y = Value::ZERO;
                self.z = Value::ZERO;
                self.t = Value::ZERO;
                self.xi = DecimalFloat::ZERO;
                self.yi = DecimalFloat::ZERO;
                self.zi = DecimalFloat::ZERO;
                self.ti = DecimalFloat::ZERO;
            }
            Fn::ClearReg => {
                self.registers = vec![Value::ZERO; self.registers.len()];
                self.index_register = Value::ZERO;
            }
            Fn::Random => {
                // The HP-15C's own generator, with the full period of 10¹⁰ whatever the seed.
                self.random_seed =
                    ((self.random_seed as u128 * 1_574_352_261 + 1_017_980_433) % 10_000_000_000) as u64;
                let value = DecimalFloat::make(false, self.random_seed as u128, -10).0;
                self.push(Value::Number(value));
            }

            // Tests.
            Fn::XLessEqualY => {
                let x = self.number(self.x)?;
                let y = self.number(self.y)?;
                if DecimalFloat::compare(x, y) == std::cmp::Ordering::Greater && in_program {
                    self.pc += 1;
                }
            }
            Fn::XEqualZero => {
                if !self.comparison(-1)? && in_program {
                    self.pc += 1;
                }
            }

            // Program control.
            Fn::RunStop => {
                if in_program {
                    self.running = false;
                }
            }
            Fn::Pse => {
                if in_program {
                    self.pausing = true;
                }
            }
            Fn::Rtn => {
                if in_program {
                    self.return_from_subroutine()?;
                } else {
                    self.reset_program_position();
                }
            }
        }
        Ok(false)
    }
}

impl Calculator {
    // MARK: - One-number functions

    /// Applies a one-number function to X, real or complex as the mode is. Both are worked
    /// out as the HP-15C's own firmware works them out, to the last digit.
    fn one_number(
        &mut self,
        real: impl FnOnce(DecimalFloat) -> RealResult,
        complex: impl FnOnce(DecimalFloat, DecimalFloat) -> ComplexResult,
    ) -> Result<(), CalcError> {
        let value = self.number(self.x)?;
        if !self.complex_mode() {
            let result = self.taken_real(real(value))?;
            self.unary(Value::Number(result), None);
            return Ok(());
        }
        let (real_part, imaginary_part) = self.taken_complex(complex(value, self.xi))?;
        self.unary(Value::Number(real_part), Some(imaginary_part));
        Ok(())
    }

    /// Takes an answer from the firmware's arithmetic: an error stops the function, and an
    /// overflow sets flag 9.
    fn taken_complex(&mut self, result: ComplexResult) -> Result<(DecimalFloat, DecimalFloat), CalcError> {
        if let Some(code) = result.error {
            return Err(CalcError::Code(code));
        }
        if result.overflow {
            self.flags[Self::OVERFLOW_FLAG] = true;
        }
        Ok((result.re, result.im))
    }

    /// Takes a real answer from the firmware's arithmetic in the same way.
    fn taken_real(&mut self, result: RealResult) -> Result<DecimalFloat, CalcError> {
        if let Some(code) = result.error {
            return Err(CalcError::Code(code));
        }
        if result.overflow {
            self.flags[Self::OVERFLOW_FLAG] = true;
        }
        Ok(result.value)
    }

    fn firmware_angle_mode(&self) -> AngleMode {
        match self.trig_mode {
            crate::calculator::TrigMode::Degrees => AngleMode::Degrees,
            crate::calculator::TrigMode::Radians => AngleMode::Radians,
            crate::calculator::TrigMode::Grads => AngleMode::Grads,
        }
    }

    fn hyperbolic(&mut self, trig: Trig) -> Result<(), CalcError> {
        self.one_number(
            |value| match trig {
                Trig::Sin => firmware::real_sinh(value),
                Trig::Cos => firmware::real_cosh(value),
                Trig::Tan => firmware::real_tanh(value),
            },
            |re, im| match trig {
                Trig::Sin => firmware::complex_sinh(re, im),
                Trig::Cos => firmware::complex_cosh(re, im),
                Trig::Tan => firmware::complex_tanh(re, im),
            },
        )
    }

    fn inverse_hyperbolic(&mut self, trig: Trig) -> Result<(), CalcError> {
        self.one_number(
            |value| match trig {
                Trig::Sin => firmware::real_asinh(value),
                Trig::Cos => firmware::real_acosh(value),
                Trig::Tan => firmware::real_atanh(value),
            },
            |re, im| match trig {
                Trig::Sin => firmware::complex_asinh(re, im),
                Trig::Cos => firmware::complex_acosh(re, im),
                Trig::Tan => firmware::complex_atanh(re, im),
            },
        )
    }

    /// RND: the number as the display shows it.
    fn rounded_to_display(&self, value: DecimalFloat) -> DecimalFloat {
        match self.format {
            Format::Fix => {
                // Rounded to the decimal places of FIX even where the display has gone over to
                // scientific notation: a large number is left alone, and a small one becomes zero.
                value.rounded_decimal_places(self.places)
            }
            Format::Sci | Format::Eng => value.rounded_significant_digits(self.places + 1),
        }
    }

    // MARK: - Two-number functions

    /// + − × ÷ on numbers, complex numbers and matrices.
    fn arithmetic(&mut self, operation: Arithmetic) -> Result<(), CalcError> {
        if matches!(self.x, Value::Matrix(_)) {
            return self.matrix_arithmetic(operation);
        }
        if matches!(self.y, Value::Matrix(_)) {
            return self.matrix_arithmetic(operation);
        }
        let a = self.number(self.y)?;
        let b = self.number(self.x)?;
        if self.complex_mode() {
            let result = match operation {
                Arithmetic::Add => firmware::complex_add(a, self.yi, b, self.xi),
                Arithmetic::Subtract => firmware::complex_subtract(a, self.yi, b, self.xi),
                Arithmetic::Multiply => firmware::complex_multiply(a, self.yi, b, self.xi),
                Arithmetic::Divide => firmware::complex_divide(a, self.yi, b, self.xi),
            };
            let (real, imaginary) = self.taken_complex(result)?;
            self.binary(Value::Number(real), Some(imaginary));
            return Ok(());
        }
        let result = self.combine(operation, a, b)?;
        self.binary(Value::Number(result), None);
        Ok(())
    }

    /// One arithmetic operation in exact decimal.
    pub fn combine(&mut self, operation: Arithmetic, a: DecimalFloat, b: DecimalFloat) -> Result<DecimalFloat, CalcError> {
        match operation {
            Arithmetic::Add => Ok(self.checked(DecimalFloat::add(a, b))),
            Arithmetic::Subtract => Ok(self.checked(DecimalFloat::subtract(a, b))),
            Arithmetic::Multiply => Ok(self.checked(DecimalFloat::multiply(a, b))),
            Arithmetic::Divide => match DecimalFloat::divide(a, b) {
                Some(result) => Ok(self.checked(result)),
                None => Err(CalcError::Code(0)),
            },
        }
    }

    /// y^x.
    fn power(&mut self) -> Result<(), CalcError> {
        let base = self.number(self.y)?;
        let exponent = self.number(self.x)?;
        if self.complex_mode() {
            let (real, imaginary) =
                self.taken_complex(firmware::complex_power(base, self.yi, exponent, self.xi))?;
            self.binary(Value::Number(real), Some(imaginary));
            return Ok(());
        }
        let result = self.taken_real(firmware::real_power(base, exponent))?;
        self.binary(Value::Number(result), None);
        Ok(())
    }

    /// →P: rectangular x, y to magnitude r in X and angle θ in Y. In Complex mode it works
    /// on the real and imaginary parts of X instead.
    fn to_polar(&mut self) -> Result<(), CalcError> {
        let a = self.number(self.x)?;
        if self.complex_mode() {
            let (size, angle) = self.taken_complex(firmware::complex_to_polar(a, self.xi, self.firmware_angle_mode()))?;
            self.set_pair(size, angle);
            return Ok(());
        }
        let b = self.number(self.y)?;
        let result = firmware::real_to_polar(a, b, self.firmware_angle_mode());
        let second = result.second.unwrap_or(DecimalFloat::ZERO);
        let size = self.taken_real(result)?;
        self.set_pair(size, second);
        Ok(())
    }

    /// →R: magnitude r in X and angle θ in Y to rectangular x and y.
    fn to_rectangular(&mut self) -> Result<(), CalcError> {
        let size = self.number(self.x)?;
        if self.complex_mode() {
            let (first, second) =
                self.taken_complex(firmware::complex_to_rectangular(size, self.xi, self.firmware_angle_mode()))?;
            self.set_pair(first, second);
            return Ok(());
        }
        let angle = self.number(self.y)?;
        let result = firmware::real_to_rectangular(size, angle, self.firmware_angle_mode());
        let second = result.second.unwrap_or(DecimalFloat::ZERO);
        let first = self.taken_real(result)?;
        self.set_pair(first, second);
        Ok(())
    }

    /// Stores a pair of results in X and Y, or in the two parts of X in Complex mode.
    fn set_pair(&mut self, first: DecimalFloat, second: DecimalFloat) {
        self.last_x = self.x;
        self.last_xi = self.xi;
        self.x = Value::Number(first);
        if self.complex_mode() {
            self.xi = second;
        } else {
            self.y = Value::Number(second);
        }
    }

    /// Py,x and Cy,x.
    fn counting(&mut self, combinations: bool) -> Result<(), CalcError> {
        let total = self.number(self.y)?;
        let chosen = self.number(self.x)?;
        let result = if combinations {
            firmware::real_combinations(total, chosen)
        } else {
            firmware::real_permutations(total, chosen)
        };
        let result = self.taken_real(result)?;
        self.binary(Value::Number(result), None);
        Ok(())
    }
}

impl Calculator {
    // MARK: - Statistics

    fn statistic(&mut self, index: usize) -> Result<DecimalFloat, CalcError> {
        self.check_register(index as i32)?;
        self.number(self.registers[index])
    }

    /// The sums in R2 to R7 and the combinations of them the formulas use.
    /// They are worked out to thirteen digits from the ten-digit sums, as the HP-15C does.
    fn sums(&mut self) -> Result<Sums, CalcError> {
        let n = Extended::from_decimal(self.statistic(2)?);
        let sum_x = Extended::from_decimal(self.statistic(3)?);
        let sum_x2 = Extended::from_decimal(self.statistic(4)?);
        let sum_y = Extended::from_decimal(self.statistic(5)?);
        let sum_y2 = Extended::from_decimal(self.statistic(6)?);
        let sum_xy = Extended::from_decimal(self.statistic(7)?);
        Ok(Sums {
            n,
            sum_x,
            sum_y,
            m: n * sum_x2 - sum_x * sum_x,
            nn: n * sum_y2 - sum_y * sum_y,
            p: n * sum_xy - sum_x * sum_y,
        })
    }

    /// Σ+ and Σ−: adds the point in X and Y to the sums, or takes it out, and shows n.
    fn accumulate(&mut self, removing: bool) -> Result<(), CalcError> {
        let a = self.number(self.x)?;
        let b = self.number(self.y)?;
        self.check_register(7)?;
        for index in 2..=7 {
            self.number(self.registers[index])?;
        }
        // Each product goes into its sum with thirteen digits, and the sum is then rounded to ten.
        let ea = Extended::from_decimal(a);
        let eb = Extended::from_decimal(b);
        let terms = [
            Extended::from_decimal(DecimalFloat::ONE),
            ea,
            ea * ea,
            eb,
            eb * eb,
            ea * eb,
        ];
        for (offset, term) in terms.iter().enumerate() {
            let current = Extended::from_decimal(self.number(self.registers[2 + offset])?);
            let sum = if removing { current - *term } else { current + *term };
            self.registers[2 + offset] = Value::Number(self.checked(sum.result()));
        }
        self.last_x = self.x;
        self.last_xi = self.xi;
        self.x = self.registers[2];
        self.lift_enabled = false;
        self.keeps_imaginary = false;
        Ok(())
    }

    /// Two results placed in X and Y, lifting the stack for each as stack lift allows.
    fn push_pair(&mut self, first: DecimalFloat, second: DecimalFloat) {
        self.push(Value::Number(second));
        self.lift_enabled = true;
        self.push(Value::Number(first));
    }

    // MARK: - Tests

    /// The conditional tests: TEST 0 to 9, and −1 for x = 0. Only x = 0, x ≠ 0, x = y and
    /// x ≠ y take complex numbers and matrix descriptors.
    fn comparison(&self, test: i32) -> Result<bool, CalcError> {
        match test {
            -1 | 0 => {
                let is_zero = match self.x {
                    Value::Matrix(_) => false,
                    Value::Number(value) => value.is_zero() && (!self.complex_mode() || self.xi.is_zero()),
                };
                Ok(if test == -1 { is_zero } else { !is_zero })
            }
            5 | 6 => {
                let equal = self.x == self.y && (!self.complex_mode() || self.xi == self.yi);
                Ok(if test == 5 { equal } else { !equal })
            }
            _ => {
                let a = self.number(self.x)?;
                let against_zero = a.sign();
                let against_y = if test >= 7 {
                    DecimalFloat::compare(a, self.number(self.y)?)
                } else {
                    std::cmp::Ordering::Equal
                };
                match test {
                    1 => Ok(against_zero > 0),
                    2 => Ok(against_zero < 0),
                    3 => Ok(against_zero >= 0),
                    4 => Ok(against_zero <= 0),
                    7 => Ok(against_y == std::cmp::Ordering::Greater),
                    8 => Ok(against_y == std::cmp::Ordering::Less),
                    _ => Ok(against_y != std::cmp::Ordering::Less),
                }
            }
        }
    }

    // MARK: - Flags

    fn flag_number(&self, flag: Option<i32>) -> Result<usize, CalcError> {
        if let Some(flag) = flag {
            return Ok(flag as usize);
        }
        let number = self.index_magnitude()?;
        if number > 9 {
            return Err(CalcError::Code(6));
        }
        Ok(number as usize)
    }

    /// Sets or clears a flag. Flag 8 is Complex mode, which takes five registers for the imaginary stack.
    pub fn set_flag(&mut self, flag: usize, value: bool) -> Result<(), CalcError> {
        if flag == Self::COMPLEX_FLAG && value != self.flags[flag] {
            if value && self.uncommitted_registers() < 5 {
                return Err(CalcError::Code(10));
            }
            self.xi = DecimalFloat::ZERO;
            self.yi = DecimalFloat::ZERO;
            self.zi = DecimalFloat::ZERO;
            self.ti = DecimalFloat::ZERO;
            self.last_xi = DecimalFloat::ZERO;
        }
        self.flags[flag] = value;
        Ok(())
    }

    // MARK: - Storage registers

    /// The whole part of the number in the Index register, with its sign.
    pub fn index_integer(&self) -> Result<i64, CalcError> {
        match self.number(self.index_register)?.integer_value() {
            Some(value) => Ok(value),
            None => Err(CalcError::Code(3)),
        }
    }

    pub fn index_magnitude(&self) -> Result<i64, CalcError> {
        Ok(self.index_integer()?.abs())
    }

    /// The number of display digits the Index register asks for: its whole part, held to 0 to 9.
    pub fn index_digits(&self) -> Result<i32, CalcError> {
        let value = self.number(self.index_register)?;
        if value.negative {
            return Ok(0);
        }
        Ok(std::cmp::min(value.integer_value().unwrap_or(9), 9) as i32)
    }

    /// Error 3 if the storage register doesn't exist.
    pub fn check_register(&self, index: i32) -> Result<(), CalcError> {
        if index >= 0 && (index as usize) <= self.data_registers as usize {
            Ok(())
        } else {
            Err(CalcError::Code(3))
        }
    }

    /// Where an instruction's register is: a storage register, the Index register, or a matrix element.
    fn locate(&self, register: Register) -> Result<Location, CalcError> {
        match register {
            Register::Direct(number) => {
                self.check_register(number)?;
                Ok(Location::Register(number as usize))
            }
            Register::Index => Ok(Location::Index),
            Register::Indirect => {
                if let Value::Matrix(matrix) = self.index_register {
                    return self.element_location(matrix);
                }
                let number = self.index_magnitude()?;
                self.check_register(number as i32)?;
                Ok(Location::Register(number as usize))
            }
            Register::Matrix(matrix) => self.element_location(matrix),
        }
    }

    /// The matrix element that R0 (row) and R1 (column) point to.
    fn element_location(&self, matrix: usize) -> Result<Location, CalcError> {
        let row = self.number(self.registers[0])?.integer_value();
        let column = self.number(self.registers[1])?.integer_value();
        let (Some(row), Some(column)) = (row, column) else {
            return Err(CalcError::Code(3));
        };
        if row < 1
            || column < 1
            || row > self.matrices[matrix].rows as i64
            || column > self.matrices[matrix].columns as i64
        {
            return Err(CalcError::Code(3));
        }
        Ok(Location::Element(matrix, row as usize, column as usize))
    }

    fn read_location(&self, location: Location) -> Value {
        match location {
            Location::Register(number) => self.registers[number],
            Location::Index => self.index_register,
            Location::Element(matrix, row, column) => Value::Number(self.matrices[matrix].get(row, column)),
        }
    }

    fn write_location(&mut self, location: Location, value: Value) -> Result<(), CalcError> {
        match location {
            Location::Register(number) => self.registers[number] = value,
            Location::Index => self.index_register = value,
            Location::Element(matrix, row, column) => {
                let number = self.number(value)?;
                self.matrices[matrix].set(row, column, number)
            }
        }
        Ok(())
    }

    fn read_register(&self, register: Register) -> Result<Value, CalcError> {
        let location = self.locate(register)?;
        Ok(self.read_location(location))
    }

    fn write_register(&mut self, register: Register, value: Value) -> Result<(), CalcError> {
        let location = self.locate(register)?;
        self.write_location(location, value)
    }

    /// After a matrix element is stored or recalled in User mode, R1 and then R0 step on
    /// to the next element. Returns true when they wrap round to the first.
    fn step_element(&mut self, location: Location) -> bool {
        let (matrix, mut row, mut column) = match location {
            Location::Element(matrix, row, column) => (matrix, row, column),
            _ => return false,
        };
        column += 1;
        if column > self.matrices[matrix].columns {
            column = 1;
            row += 1;
        }
        if row > self.matrices[matrix].rows {
            row = 1;
        }
        self.registers[0] = Value::Number(DecimalFloat::from(row as i64));
        self.registers[1] = Value::Number(DecimalFloat::from(column as i64));
        row == 1 && column == 1
    }

    /// From the keyboard, the element's name, row and column show while the key is held.
    fn show_element(&mut self, location: Location, in_program: bool) {
        if !in_program {
            if let Location::Element(matrix, row, column) = location {
                self.transient = Some(crate::calculator::Transient::Element(matrix, row, column));
            }
        }
    }

    fn store(
        &mut self,
        register: Register,
        arithmetic: Option<Arithmetic>,
        user: bool,
        in_program: bool,
    ) -> Result<(), CalcError> {
        let location = self.locate(register)?;
        if let Some(arithmetic) = arithmetic {
            let stored = self.number(self.read_location(location))?;
            let x = self.number(self.x)?;
            let result = self.combine(arithmetic, stored, x)?;
            self.write_location(location, Value::Number(result))?;
            return Ok(());
        }
        self.write_location(location, self.x)?;
        self.show_element(location, in_program);
        if user && self.step_element(location) && in_program {
            self.pc += 1;
        }
        Ok(())
    }

    fn recall(
        &mut self,
        register: Register,
        arithmetic: Option<Arithmetic>,
        user: bool,
        in_program: bool,
    ) -> Result<(), CalcError> {
        let location = self.locate(register)?;
        if let Some(arithmetic) = arithmetic {
            // Recall arithmetic leaves LAST X as it was.
            let x = self.number(self.x)?;
            let stored = self.number(self.read_location(location))?;
            let result = self.combine(arithmetic, x, stored)?;
            self.x = Value::Number(result);
            return Ok(());
        }
        let value = self.read_location(location);
        self.push(value);
        self.show_element(location, in_program);
        if user && self.step_element(location) && in_program {
            self.pc += 1;
        }
        Ok(())
    }

    /// DSE and ISG: steps the counter nnnnn.xxxyy by yy and reports whether the loop is over.
    fn count(&mut self, register: Register, direction: i32) -> Result<bool, CalcError> {
        let location = self.locate(register)?;
        let control = self.number(self.read_location(location))?;
        let fraction = control.magnitude().fractional_part();
        let digits = (fraction.dd() * Dd::new(100_000.0)).truncated().hi as i64;
        let goal = digits / 100;
        let step_size = if digits % 100 == 0 { 1 } else { digits % 100 };
        // A number too large to count with is left as it is, and tested as it stands.
        let Some(counter) = control.integer_value() else {
            return Ok(if direction > 0 { !control.negative } else { control.negative });
        };
        let next = counter + direction as i64 * step_size;
        let whole = DecimalFloat::from(next);
        let value = if next < 0 {
            DecimalFloat::subtract(whole, fraction).0
        } else {
            DecimalFloat::add(whole, fraction).0
        };
        self.write_location(location, Value::Number(value))?;
        Ok(if direction > 0 { next > goal } else { next <= goal })
    }
}

/// Where an instruction's register is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Location {
    Register(usize),
    Index,
    Element(usize, usize, usize),
}
