// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! Keystroke programming: memory, editing, and execution. (Port of
//! Calculator+Program.swift.)

use crate::calculator::{CalcError, Calculator, LcdCell, Transient, Value};
use crate::decimal::DecimalFloat;
use crate::firmware::Extended;
use crate::op::Op;

/// Return-stack entries marking where SOLVE and ∫ called the function they work on.
pub const SOLVE_MARKER: i32 = -1;
pub const INTEGRATE_MARKER: i32 = -2;

/// One program line.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Instruction {
    pub op: Op,
    /// Keyed in User mode, for the matrix-element instructions that step R0 and R1.
    pub user: bool,
}

impl Calculator {
    // MARK: - Memory allocation

    pub fn program_bytes(&self) -> usize {
        self.program.iter().map(|i| i.op.byte_count(i.user)).sum()
    }

    /// Program lines take registers from the common pool seven bytes at a time.
    pub fn program_registers(&self) -> usize {
        (self.program_bytes() + 6) / 7
    }

    pub fn matrix_elements(&self) -> usize {
        self.matrices.iter().map(|m| m.elements.len()).sum()
    }

    /// Registers taken for the time being by SOLVE and ∫: 5, or 23 with ∫ under way.
    fn advanced_registers(&self) -> usize {
        if self.integrate.is_some() {
            23
        } else if self.solve.is_some() {
            5
        } else {
            0
        }
    }

    /// Registers in the common pool not yet given to programs, matrices, the imaginary
    /// stack, or SOLVE and ∫.
    pub fn uncommitted_registers(&self) -> usize {
        65
            - self.data_registers as usize
            - self.program_registers()
            - self.matrix_elements()
            - if self.complex_mode() { 5 } else { 0 }
            - self.advanced_registers()
    }

    /// The MEM display, `dd uu pp-b`: the highest data register, the uncommitted registers,
    /// the registers holding program lines, and the bytes left before another is taken.
    pub fn memory_text(&self) -> String {
        let pad = |number: usize| if number < 10 { format!(" {}", number) } else { format!("{}", number) };
        format!(
            "{} {} {}-{}",
            pad(self.data_registers as usize),
            pad(self.uncommitted_registers()),
            pad(self.program_registers()),
            self.program_registers() * 7 - self.program_bytes()
        )
    }

    // MARK: - Program mode: keying in and editing

    /// Records an instruction, or carries out one of the functions that edit the program.
    pub fn program_entry(&mut self, op: Op) -> bool {
        match op {
            Op::ProgramMode => self.program_mode = false,
            Op::Sst => self.pc = if self.pc >= self.program.len() { 0 } else { self.pc + 1 },
            Op::Bst => self.pc = if self.pc == 0 { self.program.len() } else { self.pc - 1 },
            Op::Backspace => {
                if self.pc > 0 {
                    self.program.remove(self.pc - 1);
                    self.pc -= 1;
                }
            }
            Op::ClearProgram => {
                self.program = vec![];
                self.reset_program_position();
            }
            Op::GotoLine(line) => {
                if line <= self.program.len() {
                    // GTO drops pending returns in Program mode too.
                    self.reset_program_position();
                    self.pc = line;
                } else {
                    self.error = Some(4);
                }
            }
            Op::Memory => self.transient = Some(Transient::Text(self.memory_text())),
            Op::User => self.user_mode = !self.user_mode,
            Op::ClearPrefix | Op::Imaginary => {}
            _ => {
                let instruction = Instruction {
                    op: op.clone(),
                    user: self.user_mode && op.steps_in_user_mode(),
                };
                // A line that needs another register from the pool can't go in when none is left.
                let bytes = self.program_bytes() + op.byte_count(instruction.user);
                if (bytes + 6) / 7 - self.program_registers() > self.uncommitted_registers() {
                    self.error = Some(4);
                    return true;
                }
                // New lines go in after the one on display, which then becomes the new line.
                self.program.insert(self.pc, instruction);
                self.pc += 1;
            }
        }
        true
    }

    // MARK: - Execution

    /// Runs the program for at most `max_steps` lines, or until it stops. Named as in
    /// SN12CL, whose app calls it a batch at a time.
    pub fn run(&mut self, max_steps: usize) {
        let mut steps = 0;
        while self.running && steps < max_steps {
            if self.pausing {
                self.pausing = false;
            }
            self.step();
            steps += 1;
        }
    }

    /// Runs the program until it stops, with the default step limit.
    pub fn run_default(&mut self) {
        self.run(5_000_000);
    }

    /// Executes the instruction on the current line and moves to the next.
    pub fn step(&mut self) {
        self.pausing = false;
        if self.pc == 0 {
            self.pc = 1;
        }
        let line = self.pc;
        let outcome: Result<(), CalcError> = if self.pc > self.program.len() {
            // The end of memory acts as RTN, and like RTN it ends a number being keyed in
            // and enables stack lift.
            self.end_entry();
            self.enable_lift();
            match self.return_from_subroutine() {
                // As in SN15C, a return from the end of memory that succeeds leaves the
                // line where the return put it, even if SOLVE has just set Error 8.
                Ok(()) => return,
                Err(failure) => Err(failure),
            }
        } else {
            self.pc += 1;
            let instruction = self.program[line - 1].clone();
            self.perform(instruction.op, true, instruction.user)
        };
        if let Err(failure) = outcome {
            self.error = Some(failure.code());
        }
        if self.error.is_some() {
            // Stop on the line that failed so it can be inspected in Program mode.
            self.pc = std::cmp::min(line, self.program.len());
            self.running = false;
            self.entering = false;
        }
        // Stopped past the last line, the program is at the end of memory: line 000.
        if !self.running && self.pc > self.program.len() {
            self.pc = 0;
        }
    }

    /// RTN: back to the line after the GSB, or to SOLVE or ∫ if they made the call. With
    /// nothing to return to, the program stops at line 000.
    pub fn return_from_subroutine(&mut self) -> Result<(), CalcError> {
        let line = match self.return_stack.pop() {
            Some(line) => line,
            None => {
                self.pc = 0;
                self.running = false;
                return Ok(());
            }
        };
        match line {
            SOLVE_MARKER => self.solve_returned(),
            INTEGRATE_MARKER => self.integrate_returned(),
            _ => {
                self.pc = line as usize;
                Ok(())
            }
        }
    }

    /// The line a GTO or GSB goes to. `None` takes it from the Index register: a label
    /// if the number there is positive, a line number if it is negative, and the label
    /// of the same letter if it holds a matrix descriptor.
    pub fn target(&self, label: Option<i32>) -> Result<usize, CalcError> {
        if let Some(label) = label {
            return self.find_label(label);
        }
        if let Value::Matrix(matrix) = self.index_register {
            return self.find_label(20 + matrix as i32);
        }
        let number = match self.number(self.index_register)?.integer_value() {
            Some(number) => number,
            None => return Err(CalcError::Code(4)),
        };
        if number < 0 {
            if -number > self.program.len() as i64 {
                return Err(CalcError::Code(4));
            }
            return Ok(-number as usize);
        }
        if number > 24 {
            return Err(CalcError::Code(4));
        }
        self.find_label(number as i32)
    }

    /// Searches downward from the current line, wrapping at the end of memory, for a label.
    pub fn find_label(&self, label: i32) -> Result<usize, CalcError> {
        let count = self.program.len();
        for offset in 0..count {
            let line = (std::cmp::max(self.pc, 1) - 1 + offset) % count + 1;
            if self.program[line - 1].op == Op::Label(label) {
                return Ok(line);
            }
        }
        Err(CalcError::Code(4))
    }

    /// Calls the function SOLVE or ∫ is working on, with the stack filled with `argument`.
    fn call(&mut self, line: usize, argument: DecimalFloat, marker: i32) {
        let value = Value::Number(argument);
        self.x = value;
        self.y = value;
        self.z = value;
        self.t = value;
        self.xi = DecimalFloat::ZERO;
        self.yi = DecimalFloat::ZERO;
        self.zi = DecimalFloat::ZERO;
        self.ti = DecimalFloat::ZERO;
        self.return_stack.push(marker);
        self.pc = line;
        self.running = true;
        self.enable_lift();
    }
}
/// A search for a root in progress, done the way the HP-15C's own firmware does it,
/// step for step and digit for digit. The function is called once for each sample;
/// the state here is what carries the search from one call to the next.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SolveState {
    pub line: usize,
    /// The line to carry on from, and whether the search was started from the keyboard.
    pub resume: usize,
    pub from_keyboard: bool,
    /// The sample being taken.
    pub sample: DecimalFloat,
    /// The newest point kept and the function's value there. Until the function is
    /// seen to change sign this is the best point so far.
    pub near: DecimalFloat,
    pub near_value: DecimalFloat,
    /// The other point and its value. Zero for the value means there is none yet.
    pub far: DecimalFloat,
    pub far_value: DecimalFloat,
    /// How many more samples may fail to improve before the search gives up.
    pub allowance: i32,
    /// Whether two samples of opposite sign are known, and whether the far value
    /// has been replaced by an estimate.
    pub bracketed: bool,
    pub bent: bool,
}

impl Default for SolveState {
    fn default() -> SolveState {
        SolveState {
            line: 0,
            resume: 0,
            from_keyboard: false,
            sample: DecimalFloat::ZERO,
            near: DecimalFloat::ZERO,
            near_value: DecimalFloat::ZERO,
            far: DecimalFloat::ZERO,
            far_value: DecimalFloat::ZERO,
            allowance: 3,
            bracketed: false,
            bent: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum SolveOutcome {
    Sample,
    Root,
    ExactRoot,
    NoRoot,
}

/// The constants the search works with, as thirteen-digit numbers.
fn ext(mantissa: u64, exponent: i32) -> Extended {
    Extended::from_decimal(DecimalFloat::new(false, mantissa, exponent))
}

fn one_plus() -> Extended {
    ext(1_000_000_001, 0)
}

fn one_minus() -> Extended {
    ext(9_999_999_999, -1)
}

fn extended_one() -> Extended {
    Extended::from_decimal(DecimalFloat::ONE)
}

fn half() -> Extended {
    ext(5_000_000_000, -1)
}

fn hundred() -> Extended {
    ext(1_000_000_000, 2)
}

fn thousand() -> Extended {
    ext(1_000_000_000, 3)
}

fn thousandth() -> Extended {
    ext(1_000_000_000, -3)
}

impl Calculator {
    // MARK: - SOLVE

    /// SOLVE: the two initial guesses are in X and Y.
    pub fn begin_solve(&mut self, label: i32, in_program: bool) -> Result<(), CalcError> {
        if self.solve.is_some() {
            return Err(CalcError::Code(7));
        }
        let mut first = self.number(self.y)?;
        let second = self.number(self.x)?;
        let line = self.find_label(label)?;
        let needed = if self.integrate.is_none() { 5 } else { 0 };
        if self.uncommitted_registers() < needed {
            return Err(CalcError::Code(10));
        }
        if first == second {
            // Equal guesses are parted at the seventh digit.
            if first.is_zero() {
                first = DecimalFloat::new(false, 1_000_000_000, -7);
            } else if first.mantissa / 1000 % 10 == 9 {
                first = DecimalFloat::new(first.negative, first.mantissa - 1000, first.exponent);
            } else {
                first = DecimalFloat::new(first.negative, first.mantissa + 1000, first.exponent);
            }
        }
        self.solve = Some(SolveState {
            line,
            resume: self.pc,
            from_keyboard: !in_program,
            sample: first,
            near: first,
            far: second,
            ..Default::default()
        });
        self.call(line, first, SOLVE_MARKER);
        Ok(())
    }

    /// The function has returned its value for the sample asked for: decide on the next
    /// sample, or finish.
    pub fn solve_returned(&mut self) -> Result<(), CalcError> {
        let Some(mut state) = self.solve.take() else { return Ok(()) };
        let value = match self.number(self.x) {
            Ok(value) => value,
            Err(e) => {
                self.solve = None;
                return Err(e);
            }
        };
        let outcome = Calculator::advance(&mut state, value);
        if outcome == SolveOutcome::Sample {
            let (line, sample) = (state.line, state.sample);
            self.solve = Some(state);
            self.call(line, sample, SOLVE_MARKER);
            return Ok(());
        }
        // The root is left in X, the other point in Y and the function's value in Z; T
        // keeps what the function left in Y. With no root found, the keyboard shows
        // Error 8 and a program skips its next line.
        self.solve = None;
        self.t = self.y;
        self.ti = self.yi;
        match outcome {
            SolveOutcome::ExactRoot => {
                self.x = Value::Number(state.sample);
                self.y = Value::Number(state.sample);
                self.z = Value::Number(DecimalFloat::ZERO);
            }
            _ => {
                self.x = Value::Number(state.near);
                self.y = Value::Number(state.far);
                self.z = Value::Number(state.near_value);
            }
        }
        self.xi = DecimalFloat::ZERO;
        self.yi = DecimalFloat::ZERO;
        self.zi = DecimalFloat::ZERO;
        self.enable_lift();
        self.pc = state.resume;
        if state.from_keyboard {
            self.running = false;
            if outcome == SolveOutcome::NoRoot {
                self.error = Some(8);
            }
        } else if outcome == SolveOutcome::NoRoot {
            self.pc += 1;
        }
        Ok(())
    }
}

impl Calculator {
    /// Takes the search one sample further. Sums, products and quotients carry thirteen
    /// digits; what is kept is rounded to ten.
    fn advance(state: &mut SolveState, mut value: DecimalFloat) -> SolveOutcome {
        let mut fresh = false;
        if value.is_zero() {
            return SolveOutcome::ExactRoot;
        }
        if !state.bracketed {
            if state.near_value.is_zero() {
                // The first sample: take the other guess next.
                state.near_value = value;
                state.far_value = DecimalFloat::ZERO;
                state.sample = state.far;
                return SolveOutcome::Sample;
            }
            if value.negative != state.near_value.negative {
                state.bracketed = true;
                fresh = true;
            } else {
                if DecimalFloat::compare(value.magnitude(), state.near_value.magnitude())
                    == std::cmp::Ordering::Less
                {
                    if !state.far_value.is_zero() {
                        state.allowance = std::cmp::min(state.allowance + 1, 3);
                    }
                    state.far_value = state.near_value;
                    state.far = state.near;
                    state.near = state.sample;
                    state.near_value = value;
                } else if state.far_value.is_zero() {
                    state.far_value = value;
                } else {
                    return Self::turn(state, value);
                }
                return Self::secant(state);
            }
        } else if value.negative != state.near_value.negative {
            fresh = true;
        } else {
            Self::bend(state, value);
        }

        loop {
            if fresh {
                state.far_value = state.near_value;
                state.far = state.near;
                state.bent = false;
            }
            state.near_value = value;
            state.near = state.sample;
            let near = Extended::from_decimal(state.near);
            let span = near - Extended::from_decimal(state.far);
            let ratio = Extended::from_decimal(state.far_value) / Extended::from_decimal(state.near_value) - one_plus();
            // The ratio is never zero: it is one value over another of the opposite sign.
            let shift = (span / ratio).rounded_to_ten();
            state.sample = (shift + near).rounded();
            if state.sample == state.near {
                // The step is too small to show: move one unit in the last digit instead.
                state.sample = Self::neighbour(state.near, !(Extended::from_decimal(state.far) - near).negative);
                if state.sample == state.far {
                    return SolveOutcome::Root;
                }
            }
            if state.sample == state.far && !state.bent {
                value = state.far_value;
                fresh = true;
                continue;
            }
            return SolveOutcome::Sample;
        }
    }

    /// The secant through the two points kept, taken no more than a hundred times their
    /// distance and then a little further.
    fn secant(state: &mut SolveState) -> SolveOutcome {
        let near_value = Extended::from_decimal(state.near_value);
        let near = Extended::from_decimal(state.near);
        let difference = Extended::from_decimal(state.far_value) - near_value;
        let mut factor = hundred();
        if !difference.rounded_to_ten().is_zero() {
            let slope = Extended::from_decimal(((near_value * one_plus()) / difference).rounded());
            if (slope - hundred()).rounded_to_ten().negative {
                factor = slope;
            }
        }
        let span = near - Extended::from_decimal(state.far);
        let mut next = factor * span + near;
        next = next * (if span.negative == next.negative { one_plus() } else { one_minus() });
        state.sample = next.rounded();
        if state.sample == state.near {
            state.sample = (span + near).rounded();
            if state.sample == state.near {
                return SolveOutcome::NoRoot;
            }
        }
        SolveOutcome::Sample
    }

    /// A sample that is no better than the best: unless too many have failed, go to the
    /// turning point of the parabola through the three points.
    fn turn(state: &mut SolveState, value: DecimalFloat) -> SolveOutcome {
        if state.allowance == 0 {
            return SolveOutcome::NoRoot;
        }
        state.allowance -= 1;
        let sample = Extended::from_decimal(state.sample);
        let near = Extended::from_decimal(state.near);
        let far = Extended::from_decimal(state.far);
        let near_value = Extended::from_decimal(state.near_value);
        let reach = sample - near;
        let far_span = far - near;
        let far_gap = sample - far;
        // Coincident points cannot happen with samples that differ, but a zero divisor
        // must not be divided by.
        if reach.is_zero() || far_span.is_zero() || far_gap.is_zero() {
            return SolveOutcome::NoRoot;
        }
        let new_slope = (Extended::from_decimal(value) - near_value) / reach;
        let old_slope = (Extended::from_decimal(state.far_value) - near_value) / far_span;
        let curve = (new_slope - old_slope) / far_gap;
        let width = if curve.is_zero() { reach } else { reach - new_slope / curve };
        state.far = (width * half() + near).rounded();
        if state.far == state.near {
            state.far = (reach * half() + near).rounded();
            if state.far == state.near {
                state.far = state.sample;
                return SolveOutcome::NoRoot;
            }
        }
        if state.far == state.sample {
            return SolveOutcome::NoRoot;
        }
        state.far_value = DecimalFloat::ZERO;
        state.sample = state.far;
        SolveOutcome::Sample
    }

    /// A sample on the same side of the root as the last one: the value kept for the far
    /// end is replaced by one on the line through the two newest points, held between a
    /// thousandth and a thousand times the new value.
    fn bend(state: &mut SolveState, value: DecimalFloat) {
        let sample = Extended::from_decimal(state.sample);
        let new = Extended::from_decimal(value);
        let opposite = new.negated();
        let limit = (opposite * thousand()).rounded();
        state.bent = true;
        let gap = sample - Extended::from_decimal(state.near);
        if gap.is_zero() {
            state.far_value = limit;
            return;
        }
        let rise = Extended::from_decimal(state.near_value) / new - extended_one();
        let quotient = (rise * (Extended::from_decimal(state.far) - sample)) / gap;
        let mut scale = (Extended::from_decimal(quotient.rounded()) - extended_one()).rounded_to_ten();
        if (scale - thousandth()).rounded_to_ten().negative {
            scale.negative = false;
            let eased = (scale + thousandth()) / (scale + extended_one());
            state.far_value = if (eased - thousand()).rounded_to_ten().negative {
                (eased * opposite).rounded()
            } else {
                limit
            };
        } else if (scale - thousand()).rounded_to_ten().negative {
            state.far_value = (scale * opposite).rounded();
        } else {
            state.far_value = limit;
        }
    }

    /// The ten-digit number next to `value`, above it or below it.
    fn neighbour(value: DecimalFloat, upward: bool) -> DecimalFloat {
        if value.is_zero() {
            return DecimalFloat::new(!upward, 1_000_000_000, -99);
        }
        let mut result = value;
        if upward != value.negative {
            result.mantissa += 1;
            if result.mantissa == 10_000_000_000 {
                result.mantissa = 1_000_000_000;
                result.exponent += 1;
            }
        } else if result.mantissa == 1_000_000_000 {
            result.mantissa = 9_999_999_999;
            result.exponent -= 1;
        } else {
            result.mantissa -= 1;
        }
        if result.exponent > 99 {
            return DecimalFloat::new(value.negative, 9_999_999_999, 99);
        }
        if result.exponent < -99 {
            return DecimalFloat::ZERO;
        }
        result
    }
}

/// An integration in progress, done the way the HP-15C's own firmware does it, step
/// for step and digit for digit. The interval is sampled in pairs that close in on its
/// ends, each level doubling the count, and the levels are extrapolated in a Romberg
/// table. What is worked on is the function's mean value; the width of the interval is
/// multiplied in at the end. As with SOLVE, the state carries the work from one call of
/// the function to the next.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IntegrateState {
    pub line: usize,
    pub resume: usize,
    pub from_keyboard: bool,
    pub lower: DecimalFloat,
    pub upper: DecimalFloat,
    /// Which sample is awaited: 0 for the one at the middle, then 1 and 2 for the two
    /// of a pair.
    pub awaiting: i32,
    /// The mean value so far, what was lost in rounding it, and its uncertainty.
    pub estimate: Extended,
    pub correction: Extended,
    pub uncertainty: Extended,
    /// Twice the number of pairs in the level, and the odd number of the pair.
    pub count: Extended,
    pub pair: Extended,
    /// The level's weighted sums of the function's values and of their uncertainties.
    pub sum: Extended,
    pub uncertainty_sum: Extended,
    /// The second sample point of the pair, and what the first one gave.
    pub second: DecimalFloat,
    pub first_value: Extended,
    pub first_uncertainty: Extended,
    /// The Romberg table's corrections from the level before, and the level's number.
    pub table: Vec<Extended>,
    pub level: i32,
    /// The integral as the level before left it, which each sample puts in LAST X.
    pub current: DecimalFloat,
}

impl Default for IntegrateState {
    fn default() -> IntegrateState {
        IntegrateState {
            line: 0,
            resume: 0,
            from_keyboard: false,
            lower: DecimalFloat::ZERO,
            upper: DecimalFloat::ZERO,
            awaiting: 0,
            estimate: Extended::ZERO,
            correction: Extended::ZERO,
            uncertainty: Extended::ZERO,
            count: Extended::ZERO,
            pair: Extended::ZERO,
            sum: Extended::ZERO,
            uncertainty_sum: Extended::ZERO,
            second: DecimalFloat::ZERO,
            first_value: Extended::ZERO,
            first_uncertainty: Extended::ZERO,
            table: vec![Extended::ZERO; 7],
            level: 0,
            current: DecimalFloat::ZERO,
        }
    }
}

fn quarter() -> Extended {
    ext(2_500_000_000, -1)
}

fn two() -> Extended {
    ext(2_000_000_000, 0)
}

fn four() -> Extended {
    ext(4_000_000_000, 0)
}

fn minus_one() -> Extended {
    Extended::from_decimal(DecimalFloat::from(-1))
}

fn minus_one_and_a_half() -> Extended {
    Extended::new(true, 1_500_000_000_000, 0)
}

impl Calculator {
    // MARK: - Integration

    /// ∫: the lower limit is in Y and the upper limit in X.
    pub fn begin_integrate(&mut self, label: i32, in_program: bool) -> Result<(), CalcError> {
        if self.integrate.is_some() {
            return Err(CalcError::Code(7));
        }
        let lower = self.number(self.y)?;
        let upper = self.number(self.x)?;
        let line = self.find_label(label)?;
        let needed = if self.solve.is_none() { 23 } else { 18 };
        if self.uncommitted_registers() < needed {
            return Err(CalcError::Code(10));
        }
        let state = IntegrateState {
            line,
            resume: self.pc,
            from_keyboard: !in_program,
            lower,
            upper,
            ..Default::default()
        };
        let low = Extended::from_decimal(lower);
        let span = Extended::from_decimal(upper) - low;
        if span.is_zero() {
            return self.finish_integrate(
                state,
                (DecimalFloat::ZERO, false),
                (DecimalFloat::ZERO, false),
            );
        }
        self.integrate = Some(state);
        self.last_x = Value::Number(DecimalFloat::ZERO);
        self.last_xi = DecimalFloat::ZERO;
        let argument = (span * half() + low).rounded();
        self.call(line, argument, INTEGRATE_MARKER);
        Ok(())
    }

    /// How uncertain a value of the function is taken to be: half a unit in the last
    /// digit the display format shows.
    fn uncertainty(&self, value: Extended) -> Extended {
        let size = if value.is_zero() { -99 } else { value.exponent };
        let mut result = Extended::ZERO;
        result.mantissa = 5_000_000_000_000;
        if self.format != crate::decimal::Format::Fix {
            result.exponent = size - self.places - 1;
        } else if size + self.places - 9 < 0 {
            result.exponent = -(self.places + 1);
        } else {
            result.exponent = size - 10;
        }
        result
    }
}

impl Calculator {
    pub fn integrate_returned(&mut self) -> Result<(), CalcError> {
        let Some(mut state) = self.integrate.take() else { return Ok(()) };
        let value = match self.number(self.x) {
            Ok(value) => Extended::from_decimal(value),
            Err(e) => {
                self.integrate = None;
                return Err(e);
            }
        };
        let size = self.uncertainty(value);
        match state.awaiting {
            0 => {
                state.estimate = value;
                state.uncertainty = size;
                state.count = two();
                begin_level(&mut state);
            }
            1 => {
                state.first_value = value;
                state.first_uncertainty = size;
                state.awaiting = 2;
                let point = state.second;
                self.sample(state, point);
                return Ok(());
            }
            _ => {
                let sizes = (size + state.first_uncertainty).rounded_to_ten();
                let position = state.pair / state.count;
                let weight = (position * position + minus_one()) * minus_one_and_a_half();
                state.uncertainty_sum = (weight * sizes + state.uncertainty_sum).rounded_to_ten();
                state.sum = weight * (state.first_value + value) + state.sum;
                state.pair = (two() + state.pair).rounded_to_ten();
            }
        }
        loop {
            let left = state.count - state.pair;
            if !left.rounded_to_ten().negative {
                // The next pair, the same distance in from each end.
                let low = Extended::from_decimal(state.lower);
                let high = Extended::from_decimal(state.upper);
                let inward = left / state.count;
                let square = (inward * inward).rounded_to_ten();
                let mut part = (state.count + state.count + state.pair) * square;
                part = ((part / state.count) * quarter()).rounded_to_ten();
                let offset = ((high - low) * part).rounded_to_ten();
                state.second = (high - offset).rounded();
                state.awaiting = 1;
                let point = (offset + low).rounded();
                self.sample(state, point);
                return Ok(());
            }
            match end_level(&mut state) {
                Some((result, uncertainty)) => return self.finish_integrate(state, result, uncertainty),
                None => begin_level(&mut state),
            }
        }
    }

    /// Calls the function at a sample point, with the integral so far in LAST X.
    fn sample(&mut self, state: IntegrateState, point: DecimalFloat) {
        let line = state.line;
        let current = state.current;
        self.integrate = Some(state);
        self.last_x = Value::Number(current);
        self.last_xi = DecimalFloat::ZERO;
        self.call(line, point, INTEGRATE_MARKER);
    }

    /// A ten-digit number times a small whole number, cut to ten digits.
    fn scaled(value: Extended, factor: u64) -> Extended {
        let mut result = value;
        let mut digits = value.mantissa / 1000 * factor;
        if digits >= 10_000_000_000 {
            digits /= 10;
            result.exponent += 1;
        }
        result.mantissa = digits * 1000;
        result
    }
}

fn begin_level(state: &mut IntegrateState) {
    state.sum = Extended::ZERO;
    state.uncertainty_sum = Extended::ZERO;
    let mean = (state.correction + state.estimate).rounded_to_ten();
    let span = Extended::from_decimal(state.upper) - Extended::from_decimal(state.lower);
    state.current = (span * mean).rounded();
    state.pair = extended_one();
}

fn three() -> Extended {
    ext(3_000_000_000, 0)
}

/// Folds a finished level into the estimate and the Romberg table. Returns the
/// integral and its uncertainty once the table has settled.
fn end_level(state: &mut IntegrateState) -> Option<((DecimalFloat, bool), (DecimalFloat, bool))> {
    let half = half();
    let mut count = state.count;
    let square = (count * count.negated()).rounded_to_ten();
    let level_uncertainty = (state.uncertainty_sum / count).rounded_to_ten();
    let mut change = state.uncertainty / square - state.uncertainty + level_uncertainty;
    state.uncertainty = (change * half + state.uncertainty).rounded_to_ten();

    change = state.sum / count - state.estimate + state.table[0];
    let share = (state.estimate + state.table[0]) / square;
    let mean = (change + share) * half + state.estimate;

    count = Calculator::scaled(count, 2);
    state.count = count;
    let divisor = (count * count + minus_one()).rounded_to_ten();
    state.uncertainty = (state.uncertainty / divisor + state.uncertainty).rounded_to_ten();
    let extrapolated = mean + mean / divisor;
    let estimate = extrapolated.rounded_to_ten();
    let mut correction = (extrapolated - estimate).rounded_to_ten();
    let difference = (estimate - state.estimate).rounded_to_ten();
    state.estimate = estimate;

    // Each column of the table is compared with what it was a level ago. The work is
    // done at the first column that has stopped moving after one that was settling.
    let last = std::cmp::min(state.level, 6);
    let mut settling = true;
    let mut moving = true;
    let mut power = Extended::ZERO;
    let mut column = 0usize;
    let mut finished = false;
    loop {
        if settling {
            settling = false;
        } else {
            moving = false;
        }
        power = (power * four() + three()).rounded_to_ten();
        let moved = (correction - state.table[column] + difference).rounded_to_ten();
        let mut size = moved;
        size.negative = false;
        if (Calculator::scaled(state.uncertainty, 3) - size).rounded_to_ten().negative {
            settling = false;
            moving = true;
            if column < last as usize && !moved.is_zero() {
                let ratio = (state.table[column].negated() + state.table[column + 1]) * power / moved - two();
                if ratio.rounded_to_ten().negative {
                    settling = true;
                }
            } else {
                settling = true;
            }
        }
        state.table[column] = correction;
        correction = (moved / power + correction).rounded_to_ten();
        if !moving {
            finished = true;
            break;
        }
        column += 1;
        if last < column as i32 {
            break;
        }
    }
    state.correction = correction;
    if !finished {
        if state.level < 6 {
            state.table[column] = correction;
        }
        state.level = std::cmp::min(state.level + 1, 9);
        return None;
    }

    let span = Extended::from_decimal(state.upper) - Extended::from_decimal(state.lower);
    let result = (span * (correction + state.estimate)).rounded_to_ten();
    let mut width = span;
    width.negative = false;
    let mut unit = Extended::ZERO;
    if !result.is_zero() {
        unit.mantissa = 5_000_000_000_000;
        unit.exponent = result.exponent - 10;
    }
    Some((result.result(), (width * state.uncertainty + unit).result()))
}

impl Calculator {
    /// Leaves the integral in X, its uncertainty in Y, and the limits in Z and T.
    fn finish_integrate(
        &mut self,
        state: IntegrateState,
        result: (DecimalFloat, bool),
        uncertainty: (DecimalFloat, bool),
    ) -> Result<(), CalcError> {
        self.integrate = None;
        // The uncertainty is worked out first, so an overflow of either blinks the display.
        self.y = Value::Number(self.checked(uncertainty));
        self.x = Value::Number(self.checked(result));
        self.z = Value::Number(state.upper);
        self.t = Value::Number(state.lower);
        self.xi = DecimalFloat::ZERO;
        self.yi = DecimalFloat::ZERO;
        self.zi = DecimalFloat::ZERO;
        self.ti = DecimalFloat::ZERO;
        self.enable_lift();
        self.pc = state.resume;
        if state.from_keyboard {
            self.running = false;
        }
        Ok(())
    }

    // MARK: - Display

    /// A program line as shown in Program mode: `001-42,21,11`.
    pub fn line_cells(&self, line: usize) -> Vec<LcdCell> {
        let mut cells = vec![LcdCell::BLANK; crate::calculator::Lcd::CELL_COUNT];
        for (index, character) in format!("{:03}-", line).chars().enumerate() {
            cells[index + 1].char = character;
        }
        if line == 0 || line > self.program.len() {
            return cells;
        }
        let instruction = &self.program[line - 1];
        // A matrix-element instruction keyed in User mode shows a u in place of the dash.
        if instruction.user {
            cells[4].char = 'u';
        }
        let codes = instruction.op.codes();
        if codes.len() == 3 {
            // Three codes are packed into two positions each, with commas between.
            for (code, end) in codes.iter().zip([6, 8, 10]) {
                place_code(&mut cells, code, end);
                if end != 10 {
                    cells[end].comma = true;
                }
            }
        } else {
            // One or two codes sit right-justified with a single blank between them.
            let mut position = 10;
            for code in codes.iter().rev() {
                position = place_code(&mut cells, code, position);
                if !code.starts_with('.') {
                    position -= 1;
                }
            }
        }
        cells
    }
}

/// Writes a code so that it ends at `end`. A code with a point has it in the position before its digit.
fn place_code(cells: &mut [LcdCell], code: &str, end: usize) -> usize {
    let mut position = end;
    for character in code.chars().rev() {
        if character == '.' {
            cells[position].dot = true;
        } else {
            cells[position].char = character;
        }
        position -= 1;
    }
    position
}
