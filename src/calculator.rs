// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The HP-15C calculator engine: keys, the display, the stack, digit entry.
//! (Port of Calculator.swift.)

use crate::dd::Dd;
use crate::decimal::{DecimalFloat, Format, NumberEntry};
use crate::matrix::Matrix;
use crate::program::{Instruction, IntegrateState, SolveState};
use serde::{Deserialize, Serialize};

/// The 39 physical keys, named by their primary legend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    Sqrt,
    Ex,
    Tenx,
    Yx,
    Inv,
    Chs,
    D7,
    D8,
    D9,
    Divide,
    Sst,
    Gto,
    Sin,
    Cos,
    Tan,
    Eex,
    D4,
    D5,
    D6,
    Multiply,
    Rs,
    Gsb,
    RollDown,
    Swap,
    Bsp,
    Enter,
    D1,
    D2,
    D3,
    Subtract,
    On,
    ShiftF,
    ShiftG,
    Sto,
    Rcl,
    D0,
    Dot,
    SigmaPlus,
    Add,
}

impl Key {
    /// Keycode shown in Program mode: the digit for digit keys, otherwise row then column.
    pub fn keycode(self) -> String {
        if let Some(digit) = self.digit() {
            return digit.to_string();
        }
        match self {
            Key::Sqrt => "11",
            Key::Ex => "12",
            Key::Tenx => "13",
            Key::Yx => "14",
            Key::Inv => "15",
            Key::Chs => "16",
            Key::Divide => "10",
            Key::Sst => "21",
            Key::Gto => "22",
            Key::Sin => "23",
            Key::Cos => "24",
            Key::Tan => "25",
            Key::Eex => "26",
            Key::Multiply => "20",
            Key::Rs => "31",
            Key::Gsb => "32",
            Key::RollDown => "33",
            Key::Swap => "34",
            Key::Bsp => "35",
            Key::Enter => "36",
            Key::Subtract => "30",
            Key::On => "41",
            Key::ShiftF => "42",
            Key::ShiftG => "43",
            Key::Sto => "44",
            Key::Rcl => "45",
            Key::Dot => "48",
            Key::SigmaPlus => "49",
            _ => "40",
        }
        .to_string()
    }

    /// Value of the key when used as a digit.
    pub fn digit(self) -> Option<u8> {
        match self {
            Key::D0 => Some(0),
            Key::D1 => Some(1),
            Key::D2 => Some(2),
            Key::D3 => Some(3),
            Key::D4 => Some(4),
            Key::D5 => Some(5),
            Key::D6 => Some(6),
            Key::D7 => Some(7),
            Key::D8 => Some(8),
            Key::D9 => Some(9),
            _ => None,
        }
    }

    /// 0–4 for the five keys whose gold legends are the letters A to E.
    pub fn letter(self) -> Option<i32> {
        match self {
            Key::Sqrt => Some(0),
            Key::Ex => Some(1),
            Key::Tenx => Some(2),
            Key::Yx => Some(3),
            Key::Inv => Some(4),
            _ => None,
        }
    }

    /// The name used in fixtures and tests: the Swift enum case name.
    pub fn name(self) -> &'static str {
        match self {
            Key::Sqrt => "sqrt",
            Key::Ex => "ex",
            Key::Tenx => "tenx",
            Key::Yx => "yx",
            Key::Inv => "inv",
            Key::Chs => "chs",
            Key::D7 => "d7",
            Key::D8 => "d8",
            Key::D9 => "d9",
            Key::Divide => "divide",
            Key::Sst => "sst",
            Key::Gto => "gto",
            Key::Sin => "sin",
            Key::Cos => "cos",
            Key::Tan => "tan",
            Key::Eex => "eex",
            Key::D4 => "d4",
            Key::D5 => "d5",
            Key::D6 => "d6",
            Key::Multiply => "multiply",
            Key::Rs => "rs",
            Key::Gsb => "gsb",
            Key::RollDown => "rollDown",
            Key::Swap => "swap",
            Key::Bsp => "bsp",
            Key::Enter => "enter",
            Key::D1 => "d1",
            Key::D2 => "d2",
            Key::D3 => "d3",
            Key::Subtract => "subtract",
            Key::On => "on",
            Key::ShiftF => "shiftF",
            Key::ShiftG => "shiftG",
            Key::Sto => "sto",
            Key::Rcl => "rcl",
            Key::D0 => "d0",
            Key::Dot => "dot",
            Key::SigmaPlus => "sigmaPlus",
            Key::Add => "add",
        }
    }

    /// Parses a key by its fixture/test name.
    pub fn from_name(name: &str) -> Option<Key> {
        ALL_KEYS.iter().copied().find(|k| k.name() == name)
    }

    /// All 39 keys, in declaration order.
    pub const ALL: [Key; 39] = [
        Key::Sqrt,
        Key::Ex,
        Key::Tenx,
        Key::Yx,
        Key::Inv,
        Key::Chs,
        Key::D7,
        Key::D8,
        Key::D9,
        Key::Divide,
        Key::Sst,
        Key::Gto,
        Key::Sin,
        Key::Cos,
        Key::Tan,
        Key::Eex,
        Key::D4,
        Key::D5,
        Key::D6,
        Key::Multiply,
        Key::Rs,
        Key::Gsb,
        Key::RollDown,
        Key::Swap,
        Key::Bsp,
        Key::Enter,
        Key::D1,
        Key::D2,
        Key::D3,
        Key::Subtract,
        Key::On,
        Key::ShiftF,
        Key::ShiftG,
        Key::Sto,
        Key::Rcl,
        Key::D0,
        Key::Dot,
        Key::SigmaPlus,
        Key::Add,
    ];
}

const ALL_KEYS: &[Key] = &Key::ALL;

/// One LCD position: a character, with an optional decimal point and digit separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct LcdCell {
    pub char: char,
    pub dot: bool,
    pub comma: bool,
}

impl LcdCell {
    pub const BLANK: LcdCell = LcdCell { char: ' ', dot: false, comma: false };
}

/// What the LCD shows: a sign position plus ten digit positions, and annunciators.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lcd {
    pub cells: Vec<LcdCell>,
    pub user: bool,
    pub f: bool,
    pub g: bool,
    pub rad: bool,
    pub grad: bool,
    pub complex: bool,
    pub prgm: bool,
    /// On the glass, which all the Voyager calculators share, and lit only by the self-test.
    pub begin: bool,
    pub dmy: bool,
}

impl Lcd {
    pub const CELL_COUNT: usize = 11;

    /// What the self-test ends on: every segment, comma and annunciator.
    pub fn everything_lit() -> Lcd {
        let mut display = Lcd::default();
        display.cells[0].char = '-';
        for index in 1..Lcd::CELL_COUNT {
            display.cells[index] = LcdCell { char: '8', dot: false, comma: true };
        }
        display.user = true;
        display.f = true;
        display.g = true;
        display.begin = true;
        display.grad = true;
        display.dmy = true;
        display.complex = true;
        display.prgm = true;
        display
    }

    /// Plain-text rendering with surrounding blanks trimmed, such as `"-1.2346"` or `"A      2  3"`.
    pub fn text(&self) -> String {
        let mut s = String::new();
        for cell in &self.cells {
            if cell.dot && cell.char == ' ' {
                s.push_str(" .");
            } else {
                s.push(cell.char);
                if cell.dot {
                    s.push('.');
                }
                if cell.comma {
                    s.push(',');
                }
            }
        }
        s.trim().to_string()
    }
}

impl Default for Lcd {
    fn default() -> Lcd {
        Lcd {
            cells: vec![LcdCell::BLANK; Lcd::CELL_COUNT],
            user: false,
            f: false,
            g: false,
            rad: false,
            grad: false,
            complex: false,
            prgm: false,
            begin: false,
            dmy: false,
        }
    }
}

/// The unit the trigonometric functions work in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TrigMode {
    #[default]
    Degrees,
    Radians,
    Grads,
}

/// What the display shows only while a key is held.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Transient {
    /// A message such as an error, a memory readout, or "Running".
    Text(String),
    /// A program line shown in Run mode while SST, BST or R/S is held.
    Line(usize),
    /// The imaginary part of X, shown while (i) is held.
    Imaginary,
    /// A matrix element's name, row and column, shown while its letter key is held.
    Element(usize, usize, usize),
    /// The result matrix's descriptor as it stood before a matrix operation, shown
    /// while the key is held: its number, rows, columns, and whether it was in LU form.
    Descriptor(usize, usize, usize, bool),
}

/// What a key held in Run mode will do when it is released.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeldAction {
    /// SST: execute the line on display.
    Step,
    /// R/S, GSB or a label key: start the program.
    Run,
}

/// An error the calculator raises, shown as "Error n".
#[derive(Clone, Debug, PartialEq)]
pub enum CalcError {
    Code(i32),
}

impl CalcError {
    pub fn code(&self) -> i32 {
        match self {
            CalcError::Code(code) => *code,
        }
    }
}

impl std::fmt::Display for CalcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Error {}", self.code())
    }
}

impl std::error::Error for CalcError {}

/// What a stack or storage register holds: a number, or the descriptor of one of the five matrices.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Number(DecimalFloat),
    Matrix(usize),
}

impl Value {
    pub const ZERO: Value = Value::Number(DecimalFloat::ZERO);
}

impl From<DecimalFloat> for Value {
    fn from(value: DecimalFloat) -> Value {
        Value::Number(value)
    }
}
/// HP-15C calculator engine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calculator {
    pub x: Value,
    pub y: Value,
    pub z: Value,
    pub t: Value,
    pub last_x: Value,
    /// The imaginary stack. It exists only in Complex mode.
    pub xi: DecimalFloat,
    pub yi: DecimalFloat,
    pub zi: DecimalFloat,
    pub ti: DecimalFloat,
    pub last_xi: DecimalFloat,

    /// R0 to R65. R.0 to R.9 are 10 to 19. Only those up to `data_registers` exist.
    pub registers: Vec<Value>,
    pub index_register: Value,
    /// The number of the highest data storage register.
    pub data_registers: i32,
    pub matrices: Vec<Matrix>,
    pub result_matrix: usize,

    pub flags: Vec<bool>,
    pub trig_mode: TrigMode,
    pub format: Format,
    pub places: i32,
    pub user_mode: bool,
    pub random_seed: u64,

    /// Program memory. Line 000 is the top of memory; line n holds `program[n - 1]`.
    pub program: Vec<Instruction>,
    /// The current line: shown in Program mode, and the next to execute in Run mode.
    pub pc: usize,
    /// Lines to return to. The negative entries mark where SOLVE and ∫ called their function.
    pub return_stack: Vec<i32>,
    pub program_mode: bool,
    pub running: bool,
    /// Set by PSE so the app can hold the display for a moment before continuing.
    pub pausing: bool,
    pub solve: Option<SolveState>,
    pub integrate: Option<IntegrateState>,

    /// Keys pressed so far towards the instruction being keyed in.
    pub entry_keys: Vec<Key>,
    /// Set when f is pressed after another prefix key.
    pub f_after_prefix: Option<bool>,
    pub entering: bool,
    pub entry: NumberEntry,
    pub lift_enabled: bool,
    /// Set by ← and CLx: the next number keyed in leaves the imaginary part of X alone.
    pub keeps_imaginary: bool,

    pub error: Option<i32>,
    /// Continuous Memory has just been reset.
    pub power_error: bool,
    /// What the display shows only while a key is down.
    pub transient: Option<Transient>,
    pub held_action: Option<HeldAction>,
    pub is_on: bool,
    /// Set by ON `.`: the decimal point shows as a comma and the digit separators as points.
    pub marks_swapped: bool,
    /// Set while the ON press that switched the calculator on is still down: true until
    /// another key has been pressed with it, false after.
    pub waking_with_on: Option<bool>,
    /// Set by ON `×`, the self-test: every segment and annunciator shows until a key is
    /// pressed. Optional so that states saved before it existed still load.
    pub self_test: Option<bool>,
}

impl Default for Calculator {
    fn default() -> Calculator {
        Calculator {
            x: Value::ZERO,
            y: Value::ZERO,
            z: Value::ZERO,
            t: Value::ZERO,
            last_x: Value::ZERO,
            xi: DecimalFloat::ZERO,
            yi: DecimalFloat::ZERO,
            zi: DecimalFloat::ZERO,
            ti: DecimalFloat::ZERO,
            last_xi: DecimalFloat::ZERO,
            registers: vec![Value::ZERO; 66],
            index_register: Value::ZERO,
            data_registers: 19,
            matrices: vec![Matrix::default(); 5],
            result_matrix: 0,
            flags: vec![false; 10],
            trig_mode: TrigMode::Degrees,
            format: Format::Fix,
            places: 4,
            user_mode: false,
            random_seed: 0,
            program: vec![],
            pc: 0,
            return_stack: vec![],
            program_mode: false,
            running: false,
            pausing: false,
            solve: None,
            integrate: None,
            entry_keys: vec![],
            f_after_prefix: None,
            entering: false,
            entry: NumberEntry::default(),
            lift_enabled: true,
            keeps_imaginary: false,
            error: None,
            power_error: false,
            transient: None,
            held_action: None,
            is_on: true,
            marks_swapped: false,
            waking_with_on: None,
            self_test: None,
        }
    }
}

impl Calculator {
    /// Flag 8 is Complex mode and flag 9 is overflow.
    pub const COMPLEX_FLAG: usize = 8;
    pub const OVERFLOW_FLAG: usize = 9;

    /// The keys a prefix takes by their gold legends: A to E, MATRIX, DIM, (i), I, RESULT and RAN#.
    pub const GOLD_OPERANDS: [Key; 11] = [
        Key::Sqrt,
        Key::Ex,
        Key::Tenx,
        Key::Yx,
        Key::Inv,
        Key::Chs,
        Key::Sin,
        Key::Cos,
        Key::Tan,
        Key::Eex,
        Key::Enter,
    ];

    pub fn complex_mode(&self) -> bool {
        self.flags[Self::COMPLEX_FLAG]
    }

    // MARK: - Key handling

    /// A key pressed and released at once. Displays that exist only while a key is held
    /// are gone afterwards; use `key_down` and `key_up` to see them.
    pub fn press(&mut self, key: Key) -> bool {
        let handled = self.key_down(key);
        self.key_up();
        handled
    }

    /// The key is released: held displays go away, and SST, R/S and GSB now act.
    pub fn key_up(&mut self) {
        self.waking_with_on = None;
        self.transient = None;
        match self.held_action {
            Some(HeldAction::Step) => {
                self.leave_end_of_memory();
                let line = if self.pc == 0 { 1 } else { self.pc };
                let mut begins_search = false;
                if line <= self.program.len() {
                    match self.program[line - 1].op {
                        crate::op::Op::Solve(_) | crate::op::Op::Integrate(_) => begins_search = true,
                        _ => {}
                    }
                }
                self.step();
                // Stepped onto SOLVE or ∫, the first sample starts on the line after the label.
                if begins_search
                    && self.error.is_none()
                    && self.running
                    && self.pc >= 1
                    && self.pc <= self.program.len()
                {
                    if matches!(self.program[self.pc - 1].op, crate::op::Op::Label(_)) {
                        self.pc += 1;
                    }
                }
                // SST takes one line and stops, even where the line is SOLVE or ∫, or the RTN
                // that hands a sample back to one of them: the next sample waits at its label.
                self.running = false;
                // Past the last line is the end of memory, which shows as line 000.
                if self.pc > self.program.len() {
                    self.pc = 0;
                }
            }
            Some(HeldAction::Run) => {
                self.leave_end_of_memory();
                self.running = true;
            }
            None => {}
        }
        self.held_action = None;
    }

    /// SST or R/S at the end of memory, which is where line 000 is: the end is a return, so
    /// digit entry ends and a pending return is taken before anything runs. With none
    /// pending, line 001 is next.
    fn leave_end_of_memory(&mut self) {
        if self.pc != 0 && self.pc <= self.program.len() {
            return;
        }
        self.end_entry();
        if let Some(pending) = self.return_stack.last().copied() {
            if pending >= 0 {
                self.return_stack.pop();
                self.pc = pending as usize;
            } else {
                // A return to SOLVE or ∫, which the step itself makes.
                self.pc = self.program.len() + 1;
            }
        } else {
            self.pc = 0;
        }
    }

    /// The key goes down. Returns false if the key did nothing.
    pub fn key_down(&mut self, key: Key) -> bool {
        self.transient = None;
        self.held_action = None;
        self.pausing = false;
        if key == Key::On {
            self.is_on = !self.is_on;
            self.entry_keys = vec![];
            self.f_after_prefix = None;
            self.error = None;
            self.power_error = false;
            self.entering = false;
            self.program_mode = false;
            self.flags[Self::OVERFLOW_FLAG] = false;
            self.waking_with_on = Some(self.is_on);
            self.self_test = None;
            return true;
        }
        if !self.is_on {
            return true;
        }
        if self.waking_with_on.is_some() {
            if self.waking_with_on == Some(true) {
                // ON `.` swaps the point and the comma, ON `×` shows the self-test's
                // display, and ON `−` resets Continuous Memory.
                if key == Key::Dot {
                    self.marks_swapped = !self.marks_swapped;
                }
                if key == Key::Multiply {
                    self.self_test = Some(true);
                }
                if key == Key::Subtract {
                    *self = Calculator::default();
                    self.power_error = true;
                }
            }
            self.waking_with_on = Some(false);
            return true;
        }
        if self.self_test == Some(true) {
            // The key that ends the self-test's display does nothing else.
            self.self_test = None;
            return true;
        }
        if self.power_error {
            self.power_error = false;
            return true;
        }
        if self.error.is_some() {
            self.error = None;
            self.entry_keys = vec![];
            self.f_after_prefix = None;
            return true;
        }
        if self.running {
            // Any key halts a running program. The original does not look at the keyboard
            // while a program is keying a number in: the number is finished, by the line
            // after it, before the program stops.
            let mut lines = 0;
            while self.running && self.entering && self.error.is_none() && lines < 100 {
                self.step();
                lines += 1;
            }
            self.running = false;
            if self.pc > self.program.len() {
                self.pc = 0;
            }
            return true;
        }
        self.handle(key)
    }

    /// Adds a key to the sequence being keyed in, and acts once it makes a whole instruction.
    fn handle(&mut self, key: Key) -> bool {
        if key == Key::ShiftF {
            // After another prefix, f is kept to one side until the next key shows what it is for.
            if self.entry_keys.is_empty()
                || self.entry_keys.last() == Some(&Key::ShiftF)
                || self.entry_keys.last() == Some(&Key::ShiftG)
                || self.f_after_prefix == Some(true)
            {
                // A second f, or f after g, drops whatever came before.
                self.entry_keys = vec![Key::ShiftF];
                self.f_after_prefix = None;
            } else {
                self.f_after_prefix = Some(true);
            }
            return true;
        }
        if key == Key::ShiftG {
            // STO g and RCL g address a matrix element by the stack. Anywhere else g starts afresh.
            if (self.entry_keys == vec![Key::Sto] || self.entry_keys == vec![Key::Rcl])
                && self.f_after_prefix != Some(true)
            {
                self.entry_keys.push(Key::ShiftG);
            } else {
                self.entry_keys = vec![Key::ShiftG];
            }
            self.f_after_prefix = None;
            return true;
        }
        if self.f_after_prefix == Some(true) {
            // The f is unnecessary before a key the prefix takes by its gold legend, as in
            // STO f A. Before any other key it starts afresh, as in STO f 5, which is f 5.
            self.f_after_prefix = None;
            // GTO CHS takes CHS by its own name, and HYP takes SIN, COS and TAN by theirs.
            let plain = (self.entry_keys == vec![Key::Gto] && key == Key::Chs)
                || (self.entry_keys.len() == 2 && self.entry_keys.last() == Some(&Key::Gto));
            let mut kept = Self::GOLD_OPERANDS.contains(&key) && !plain;
            if kept {
                let mut keys = self.entry_keys.clone();
                keys.push(key);
                if crate::op::Op::classify(&keys, self.user_mode) == crate::op::Parse::Invalid {
                    kept = false;
                }
            }
            if !kept {
                self.entry_keys = vec![Key::ShiftF];
            }
        }
        self.entry_keys.push(key);
        match crate::op::Op::classify(&self.entry_keys, self.user_mode) {
            crate::op::Parse::Incomplete => true,
            crate::op::Parse::Invalid => {
                // A key that doesn't belong to the sequence ends it and acts on its own, or
                // with the shift key that came just before it.
                let had_prefix = self.entry_keys.len() > 1;
                let shift = self
                    .entry_keys
                    .iter()
                    .take(self.entry_keys.len() - 1)
                    .last()
                    .copied()
                    .filter(|k| *k == Key::ShiftF || *k == Key::ShiftG);
                let had_more_than_shift = self.entry_keys.len() > 2;
                self.entry_keys = vec![];
                if let Some(shift) = shift {
                    if had_more_than_shift {
                        self.entry_keys = vec![shift];
                        return self.handle(key);
                    }
                }
                if had_prefix {
                    self.handle(key)
                } else {
                    false
                }
            }
            crate::op::Parse::Op(op) => {
                self.entry_keys = vec![];
                if self.program_mode {
                    return self.program_entry(op);
                }
                self.keyboard(op);
                true
            }
        }
    }
}

impl Calculator {
    /// Executes an instruction keyed in Run mode.
    pub fn keyboard(&mut self, op: crate::op::Op) {
        use crate::op::{Fn, Op};
        let result: Result<(), CalcError> = (|| {
            match op {
                Op::Backspace => self.backspace(),
                Op::GotoLine(line) => {
                    self.end_entry();
                    if line > self.program.len() {
                        return Err(CalcError::Code(4));
                    }
                    // GTO from the keyboard drops pending returns, and a SOLVE or ∫ under way.
                    self.reset_program_position();
                    self.pc = line;
                }
                Op::Gto(_label) => {
                    self.perform(op, false, self.user_mode)?;
                    let line = self.pc;
                    self.reset_program_position();
                    self.pc = line;
                }
                Op::Sst => {
                    // A stepped digit line carries on a number being keyed in.
                    self.transient = Some(Transient::Line(self.next_line()));
                    self.held_action = Some(HeldAction::Step);
                }
                Op::Bst => {
                    self.end_entry();
                    self.pc = if self.pc == 0 { self.program.len() } else { self.pc - 1 };
                    self.transient = Some(Transient::Line(self.pc));
                }
                Op::ProgramMode => {
                    self.end_entry();
                    self.program_mode = true;
                }
                Op::ClearProgram => {
                    // In Run mode this only goes to line 000, and enables stack lift.
                    self.end_entry();
                    self.enable_lift();
                    self.reset_program_position();
                }
                Op::ClearPrefix => {
                    self.end_entry();
                    if let Value::Number(value) = self.x {
                        self.transient = Some(Transient::Text(DecimalFloat::padded(value.mantissa, 10)));
                    }
                }
                Op::Memory => {
                    self.end_entry();
                    self.transient = Some(Transient::Text(self.memory_text()));
                }
                Op::User => {
                    self.end_entry();
                    self.user_mode = !self.user_mode;
                }
                Op::Imaginary => {
                    self.end_entry();
                    if !self.complex_mode() {
                        return Err(CalcError::Code(3));
                    }
                    self.transient = Some(Transient::Imaginary);
                }
                Op::Fn(Fn::RunStop) => {
                    self.end_entry();
                    self.transient = Some(Transient::Line(self.next_line()));
                    self.held_action = Some(HeldAction::Run);
                }
                Op::Gsb(label) => {
                    self.end_entry();
                    let line = self.target(label)?;
                    self.reset_program_position();
                    self.pc = line;
                    self.transient = Some(Transient::Line(line));
                    self.held_action = Some(HeldAction::Run);
                    self.enable_lift();
                }
                Op::Solve(label) | Op::Integrate(label) => {
                    self.end_entry();
                    self.reset_program_position();
                    self.perform(op, false, self.user_mode)?;
                    // The line of the label shows for as long as the key is held.
                    self.transient = Some(Transient::Line(self.target(Some(label))?));
                }
                _ => self.perform(op, false, self.user_mode)?,
            }
            Ok(())
        })();
        if let Err(failure) = result {
            self.error = Some(failure.code());
            self.entering = false;
        }
    }

    /// Back to line 000 with no subroutine returns pending and no SOLVE or ∫ under way.
    pub fn reset_program_position(&mut self) {
        self.pc = 0;
        self.return_stack = vec![];
        self.solve = None;
        self.integrate = None;
    }

    // MARK: - Stack

    /// The line that will execute next. Line 000 is the end of memory as well as its top:
    /// from there it is the line a pending return goes back to, or line 001 if there is
    /// one. A return to SOLVE or ∫ shows as line 000.
    pub fn next_line(&self) -> usize {
        if self.pc != 0 && self.pc <= self.program.len() {
            return self.pc;
        }
        if let Some(pending) = self.return_stack.last() {
            return std::cmp::max(*pending, 0) as usize;
        }
        if self.program.is_empty() {
            0
        } else {
            1
        }
    }

    pub fn end_entry(&mut self) {
        self.entering = false;
    }

    pub fn enable_lift(&mut self) {
        self.lift_enabled = true;
        self.keeps_imaginary = false;
    }

    pub fn lift(&mut self) {
        self.t = self.z;
        self.z = self.y;
        self.y = self.x;
        self.ti = self.zi;
        self.zi = self.yi;
        self.yi = self.xi;
    }

    /// A number keyed in or recalled: the stack lifts unless the last operation disabled it.
    pub fn push(&mut self, value: Value) {
        self.push_with(value, DecimalFloat::ZERO);
    }

    /// A number pushed with an imaginary part to go with it.
    pub fn push_with(&mut self, value: Value, imaginary: DecimalFloat) {
        if self.lift_enabled {
            self.lift();
            self.xi = imaginary;
        } else if !self.keeps_imaginary {
            self.xi = imaginary;
        }
        self.x = value;
        self.enable_lift();
    }

    /// The result of a one-number function replaces X.
    pub fn unary(&mut self, result: Value, imaginary: Option<DecimalFloat>) {
        self.last_x = self.x;
        self.last_xi = self.xi;
        self.x = result;
        if let Some(imaginary) = imaginary {
            self.xi = imaginary;
        }
    }

    /// The result of a two-number function replaces X and Y, and the stack drops.
    pub fn binary(&mut self, result: Value, imaginary: Option<DecimalFloat>) {
        self.last_x = self.x;
        self.last_xi = self.xi;
        self.x = result;
        self.xi = imaginary.unwrap_or(DecimalFloat::ZERO);
        self.y = self.z;
        self.z = self.t;
        self.yi = self.zi;
        self.zi = self.ti;
    }

    /// The number in a register. A matrix descriptor where a number is needed is Error 1.
    pub fn number(&self, value: Value) -> Result<DecimalFloat, CalcError> {
        match value {
            Value::Number(number) => Ok(number),
            Value::Matrix(_) => Err(CalcError::Code(1)),
        }
    }

    /// Notes an overflow by setting flag 9, which makes the display blink.
    pub fn checked(&mut self, result: (DecimalFloat, bool)) -> DecimalFloat {
        if result.1 {
            self.flags[Self::OVERFLOW_FLAG] = true;
        }
        result.0
    }

    pub fn rounded(&mut self, value: Dd) -> DecimalFloat {
        self.checked(DecimalFloat::rounded_dd(value))
    }

    // MARK: - Digit entry

    pub fn begin_entry(&mut self) {
        if self.entering {
            return;
        }
        self.push(Value::ZERO);
        self.entry = NumberEntry::default();
        self.entering = true;
    }

    pub fn update_entry(&mut self) {
        let (result, overflow) = self.entry.evaluated();
        // A zero has no sign, however it was arrived at.
        if result.is_zero() {
            self.entry.negative = false;
        }
        self.x = Value::Number(self.checked((result, overflow)));
        self.lift_enabled = true;
        // A number keyed past either end of the range ends digit entry there, as the
        // largest number or as zero.
        let underflowed = result.is_zero()
            && self.entry.exponent.is_some()
            && self.entry.mantissa.chars().any(|c| c > '0' && c <= '9');
        if overflow || underflowed {
            self.entering = false;
        }
    }

    pub fn enter_digit(&mut self, digit: i32) {
        if self.entering && self.entry.exponent.is_none() && self.entry.digit_count() >= 10 {
            return;
        }
        self.begin_entry();
        if let Some(exponent) = &self.entry.exponent {
            // The digit joins the exponent string, and only its last two digits show.
            let combined = format!("{}{}", exponent, digit);
            self.entry.exponent = Some(combined[combined.len().saturating_sub(2)..].to_string());
        } else {
            self.entry.mantissa.push_str(&digit.to_string());
        }
        self.update_entry();
    }

    pub fn enter_point(&mut self) {
        self.begin_entry();
        if self.entry.exponent.is_some() || self.entry.mantissa.contains('.') {
            return;
        }
        if self.entry.mantissa.is_empty() {
            self.entry.mantissa.push_str("0.");
        } else {
            self.entry.mantissa.push('.');
        }
        self.update_entry();
    }

    /// EEX. With no number keyed in, the mantissa is taken to be 1. It is ignored when the
    /// mantissa has more than seven digits before the point.
    pub fn enter_exponent(&mut self) {
        if self.entering {
            if self.entry.exponent.is_some() {
                return;
            }
            if self.entry.value().is_zero() {
                // An exponent with no mantissa, or a mantissa of zero, is taken to be of 1.
                self.entry.mantissa = "1".to_string();
            } else if self.entry.integer_digit_count() > 7 {
                return;
            }
        } else {
            self.begin_entry();
            self.entry.mantissa = "1".to_string();
        }
        self.entry.exponent = Some("00".to_string());
        self.update_entry();
    }

    /// ←: takes back the last digit keyed, or clears X once digit entry has ended. With the
    /// display blinking after an overflow, it only stops the blinking.
    pub fn backspace(&mut self) {
        if self.flags[Self::OVERFLOW_FLAG] {
            self.flags[Self::OVERFLOW_FLAG] = false;
            return;
        }
        if self.entering {
            if let Some(exponent) = &self.entry.exponent {
                // The exponent's digits go first, then its sign, then the exponent itself.
                if exponent != "00" {
                    self.entry.exponent = Some(format!("0{}", &exponent[..1]));
                } else if self.entry.exponent_negative {
                    self.entry.exponent_negative = false;
                } else {
                    self.entry.exponent = None;
                }
            } else {
                self.entry.mantissa.pop();
            }
            if !self.entry.mantissa.is_empty() {
                self.update_entry();
                return;
            }
        }
        self.clear_x();
    }

    pub fn clear_x(&mut self) {
        self.x = Value::ZERO;
        self.entering = false;
        self.lift_enabled = false;
        self.keeps_imaginary = true;
    }
}

impl Calculator {
    // MARK: - Display

    /// Numbers and program lines with the point and the comma exchanged, after ON `.`.
    fn marked(&self, cells: Vec<LcdCell>) -> Vec<LcdCell> {
        if !self.marks_swapped {
            return cells;
        }
        cells
            .into_iter()
            .map(|cell| LcdCell { char: cell.char, dot: cell.comma, comma: cell.dot })
            .collect()
    }

    fn cells_for(&self, value: Value) -> Vec<LcdCell> {
        match value {
            Value::Number(number) => self.marked(number.cells(self.format, self.places)),
            Value::Matrix(index) => self.descriptor_for(index),
        }
    }

    /// True while the display should blink: flag 9 is set after an overflow.
    pub fn blinking(&self) -> bool {
        self.is_on && self.flags[Self::OVERFLOW_FLAG] && !self.running
    }

    pub fn lcd(&self) -> Lcd {
        let mut display = Lcd::default();
        // Switched on, the display stays blank until ON is let go.
        if !self.is_on || self.waking_with_on.is_some() {
            return display;
        }
        if self.self_test == Some(true) {
            return Lcd::everything_lit();
        }
        let mut shown_line: Option<usize> = None;
        if let Some(Transient::Line(line)) = self.transient {
            shown_line = Some(line);
        }
        display.user = self.user_mode;
        display.f = self.entry_keys.last() == Some(&Key::ShiftF) || self.f_after_prefix == Some(true);
        display.g = self.entry_keys.last() == Some(&Key::ShiftG);
        display.rad = self.trig_mode == TrigMode::Radians;
        display.grad = self.trig_mode == TrigMode::Grads;
        display.complex = self.complex_mode();
        // A line shown in Run mode, by SST or by a key that starts a program, does not light PRGM.
        display.prgm = self.program_mode;

        let mut text: Option<String> = None;
        let mut held_descriptor = false;
        if matches!(self.transient, Some(Transient::Descriptor(..))) {
            held_descriptor = true;
        }
        if self.power_error {
            text = Some(" Pr Error".to_string());
        } else if let Some(error) = self.error {
            // An error in a matrix operation waits for the key to be let go.
            if !held_descriptor {
                text = Some(if error < 10 {
                    format!(" Error  {}", error)
                } else {
                    format!(" Error {}", error)
                });
            }
        } else if let Some(Transient::Text(message)) = &self.transient {
            text = Some(message.clone());
        }
        // "R" is the raised r of "running", a different shape from the r in "Error".
        if text.is_none() && self.running && shown_line.is_none() {
            text = Some(" Running".to_string());
        }
        if let Some(text) = text {
            for (index, ch) in text.chars().take(Lcd::CELL_COUNT - 1).enumerate() {
                display.cells[index + 1].char = ch;
            }
        } else if self.program_mode || shown_line.is_some() {
            display.cells = self.marked(self.line_cells(shown_line.unwrap_or(self.pc)));
        } else if matches!(self.transient, Some(Transient::Imaginary)) {
            display.cells = self.marked(self.xi.cells(self.format, self.places));
        } else if let Some(Transient::Element(matrix, row, column)) = self.transient {
            display.cells = self.element_cells(matrix, row, column);
        } else if let Some(Transient::Descriptor(matrix, rows, columns, lu)) = self.transient {
            display.cells = Calculator::descriptor_cells(matrix, rows, columns, lu);
        } else if self.entering {
            display.cells = self.marked(self.entry.cells());
        } else {
            display.cells = self.cells_for(self.x);
        }
        display
    }
}
