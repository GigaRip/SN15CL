// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! Program instructions and the key sequences they come from. (Port of Operation.swift.)

use crate::calculator::Key;
use crate::decimal::Format;
use serde::{Deserialize, Serialize};

/// A function that takes no further keys: one press, or a prefix and one press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fn {
    Sqrt,
    Exp,
    Tenx,
    Power,
    Reciprocal,
    Sin,
    Cos,
    Tan,
    Add,
    Subtract,
    Multiply,
    Divide,
    RollDown,
    Swap,
    SigmaPlus,
    RunStop,
    Pse,
    ClearSigma,
    ClearReg,
    Random,
    ToRectangular,
    ToHms,
    ToRadians,
    ReIm,
    Frac,
    Factorial,
    YHat,
    LinearRegression,
    Permutations,
    ComplexI,
    Square,
    Ln,
    Log,
    Percent,
    DeltaPercent,
    Abs,
    Deg,
    Rad,
    Grad,
    XLessEqualY,
    Asin,
    Acos,
    Atan,
    Pi,
    XEqualZero,
    Rtn,
    RollUp,
    Round,
    LastX,
    ToPolar,
    ToHours,
    ToDegrees,
    Int,
    Mean,
    StandardDeviation,
    SigmaMinus,
    Combinations,
}

/// Key → Fn for an unshifted press.
const PLAIN: &[(Key, Fn)] = &[
    (Key::Sqrt, Fn::Sqrt),
    (Key::Ex, Fn::Exp),
    (Key::Tenx, Fn::Tenx),
    (Key::Yx, Fn::Power),
    (Key::Inv, Fn::Reciprocal),
    (Key::Sin, Fn::Sin),
    (Key::Cos, Fn::Cos),
    (Key::Tan, Fn::Tan),
    (Key::Add, Fn::Add),
    (Key::Subtract, Fn::Subtract),
    (Key::Multiply, Fn::Multiply),
    (Key::Divide, Fn::Divide),
    (Key::RollDown, Fn::RollDown),
    (Key::Swap, Fn::Swap),
    (Key::SigmaPlus, Fn::SigmaPlus),
    (Key::Rs, Fn::RunStop),
];

/// Key → Fn for a gold (f) shifted press.
const GOLD: &[(Key, Fn)] = &[
    (Key::Rs, Fn::Pse),
    (Key::Gsb, Fn::ClearSigma),
    (Key::Swap, Fn::ClearReg),
    (Key::Enter, Fn::Random),
    (Key::D1, Fn::ToRectangular),
    (Key::D2, Fn::ToHms),
    (Key::D3, Fn::ToRadians),
    (Key::Subtract, Fn::ReIm),
    (Key::Sto, Fn::Frac),
    (Key::D0, Fn::Factorial),
    (Key::Dot, Fn::YHat),
    (Key::SigmaPlus, Fn::LinearRegression),
    (Key::Add, Fn::Permutations),
    (Key::Tan, Fn::ComplexI),
];

/// Key → Fn for a blue (g) shifted press.
const BLUE: &[(Key, Fn)] = &[
    (Key::Sqrt, Fn::Square),
    (Key::Ex, Fn::Ln),
    (Key::Tenx, Fn::Log),
    (Key::Yx, Fn::Percent),
    (Key::Inv, Fn::DeltaPercent),
    (Key::Chs, Fn::Abs),
    (Key::D7, Fn::Deg),
    (Key::D8, Fn::Rad),
    (Key::D9, Fn::Grad),
    (Key::Divide, Fn::XLessEqualY),
    (Key::Sin, Fn::Asin),
    (Key::Cos, Fn::Acos),
    (Key::Tan, Fn::Atan),
    (Key::Eex, Fn::Pi),
    (Key::Multiply, Fn::XEqualZero),
    (Key::Gsb, Fn::Rtn),
    (Key::RollDown, Fn::RollUp),
    (Key::Swap, Fn::Round),
    (Key::Enter, Fn::LastX),
    (Key::D1, Fn::ToPolar),
    (Key::D2, Fn::ToHours),
    (Key::D3, Fn::ToDegrees),
    (Key::Sto, Fn::Int),
    (Key::D0, Fn::Mean),
    (Key::Dot, Fn::StandardDeviation),
    (Key::SigmaPlus, Fn::SigmaMinus),
    (Key::Add, Fn::Combinations),
];

impl Fn {
    fn from_plain(key: Key) -> Option<Fn> {
        PLAIN.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
    }

    fn from_gold(key: Key) -> Option<Fn> {
        GOLD.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
    }

    fn from_blue(key: Key) -> Option<Fn> {
        BLUE.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
    }

    /// The keycodes shown for the function in Program mode. A function has at most
    /// one key, so the tables above give the codes directly.
    pub fn codes(self) -> Vec<String> {
        if let Some((key, _)) = PLAIN.iter().find(|(_, f)| *f == self) {
            return vec![key.keycode()];
        }
        if let Some((key, _)) = GOLD.iter().find(|(_, f)| *f == self) {
            return vec!["42".to_string(), key.keycode()];
        }
        if let Some((key, _)) = BLUE.iter().find(|(_, f)| *f == self) {
            return vec!["43".to_string(), key.keycode()];
        }
        vec![]
    }

    /// The functions that leave stack lift as it was.
    pub fn is_neutral(self) -> bool {
        matches!(
            self,
            Fn::Deg | Fn::Rad | Fn::Grad | Fn::RunStop | Fn::Pse | Fn::ClearReg | Fn::ClearSigma
        )
    }
}

/// How a storage instruction names where the number is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Register {
    /// R0 to R9, and R.0 to R.9 as 10 to 19.
    Direct(i32),
    /// The Index register itself.
    Index,
    /// The register, or matrix, that the Index register points to.
    Indirect,
    /// The element of matrix A to E that R0 and R1 point to.
    Matrix(usize),
}

impl Register {
    pub fn code(self) -> String {
        match self {
            Register::Direct(number) => Op::digit_code(number),
            Register::Index => "25".to_string(),
            Register::Indirect => "24".to_string(),
            Register::Matrix(index) => (11 + index).to_string(),
        }
    }
}

/// What DIM and RCL DIM are applied to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dimension {
    Matrix(usize),
    /// The matrix whose descriptor is in the Index register.
    Index,
    /// DIM (i): the number of data storage registers.
    Registers,
}

impl Dimension {
    pub fn code(self) -> String {
        match self {
            Dimension::Matrix(index) => (11 + index).to_string(),
            Dimension::Index => "25".to_string(),
            Dimension::Registers => "24".to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Arithmetic {
    pub fn code(self) -> &'static str {
        match self {
            Arithmetic::Add => "40",
            Arithmetic::Subtract => "30",
            Arithmetic::Multiply => "20",
            Arithmetic::Divide => "10",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trig {
    Sin,
    Cos,
    Tan,
}

impl Trig {
    pub fn code(self) -> &'static str {
        match self {
            Trig::Sin => "23",
            Trig::Cos => "24",
            Trig::Tan => "25",
        }
    }
}

/// One whole instruction, decoded from the keys that make it up.
///
/// Labels are numbered 0–9, then 10–19 for .0 to .9, then 20–24 for A to E, the same
/// numbering the Index register uses for indirect branching. Where an instruction can
/// take its number from the Index register instead, that is `None`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    Digit(i32),
    Dot,
    Eex,
    Chs,
    Enter,
    Clx,
    Fn(Fn),
    Sto(Register, Option<Arithmetic>),
    Rcl(Register, Option<Arithmetic>),
    /// STO g and RCL g: the element whose row and column are in Y and X. `None` is the matrix in the Index register.
    StoElement(Option<usize>),
    RclElement(Option<usize>),
    StoMatrix(usize),
    RclMatrix(usize),
    StoResult,
    RclResult,
    StoRandom,
    RclRandom,
    RclSigma,
    Dim(Dimension),
    RclDim(Dimension),
    Exchange(Register),
    Dse(Register),
    Isg(Register),
    Display(Format, Option<i32>),
    SetFlag(Option<i32>),
    ClearFlag(Option<i32>),
    TestFlag(Option<i32>),
    Test(i32),
    Matrix(i32),
    Result(i32),
    Label(i32),
    Gto(Option<i32>),
    Gsb(Option<i32>),
    Solve(i32),
    Integrate(i32),
    Hyperbolic(Trig),
    InverseHyperbolic(Trig),
    // The rest cannot be recorded in a program.
    Backspace,
    GotoLine(usize),
    Sst,
    Bst,
    ProgramMode,
    ClearProgram,
    ClearPrefix,
    Memory,
    User,
    Imaginary,
}

/// Whether the keys pressed so far form a whole instruction or only the start of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parse {
    Incomplete,
    Invalid,
    Op(Op),
}

impl Op {
    pub fn is_programmable(&self) -> bool {
        !matches!(
            self,
            Op::Backspace
                | Op::GotoLine(_)
                | Op::Sst
                | Op::Bst
                | Op::ProgramMode
                | Op::ClearProgram
                | Op::ClearPrefix
                | Op::Memory
                | Op::User
                | Op::Imaginary
        )
    }

    /// True for the instructions that leave stack lift as it was.
    pub fn is_neutral(&self) -> bool {
        match self {
            Op::Fn(f) => f.is_neutral(),
            Op::Display(..) => true,
            _ => false,
        }
    }

    /// True for the matrix-element instructions that step R0 and R1 in User mode.
    pub fn steps_in_user_mode(&self) -> bool {
        matches!(
            self,
            Op::Sto(Register::Matrix(_), None)
                | Op::Rcl(Register::Matrix(_), None)
                | Op::Sto(Register::Indirect, None)
                | Op::Rcl(Register::Indirect, None)
        )
    }

    // MARK: - Decoding keys

    /// Decides whether the keys pressed so far form a whole instruction or only the start of one.
    pub fn classify(keys: &[Key], user: bool) -> Parse {
        let rest = &keys[1..];
        match keys[0] {
            Key::ShiftF => {
                let Some(key) = rest.first() else { return Parse::Incomplete };
                Op::gold(*key, &rest[1..], user)
            }
            Key::ShiftG => {
                let Some(key) = rest.first() else { return Parse::Incomplete };
                Op::blue(*key, &rest[1..])
            }
            _ => Op::plain(keys[0], rest, user),
        }
    }

    fn plain(key: Key, rest: &[Key], user: bool) -> Parse {
        if let Some(digit) = key.digit() {
            return Parse::Op(Op::Digit(digit as i32));
        }
        if let Some(letter) = key.letter() {
            if user {
                return Parse::Op(Op::Gsb(Some(20 + letter)));
            }
        }
        match key {
            Key::Dot => Parse::Op(Op::Dot),
            Key::Eex => Parse::Op(Op::Eex),
            Key::Chs => Parse::Op(Op::Chs),
            Key::Enter => Parse::Op(Op::Enter),
            Key::Bsp => Parse::Op(Op::Backspace),
            Key::Sst => Parse::Op(Op::Sst),
            Key::Gto => {
                let Some(next) = rest.first() else { return Parse::Incomplete };
                if *next == Key::Chs {
                    // GTO CHS nnn goes to a line number.
                    let mut line = 0usize;
                    for digit_key in &rest[1..] {
                        let Some(digit) = digit_key.digit() else { return Parse::Invalid };
                        line = line * 10 + digit as usize;
                    }
                    return if rest.len() == 4 {
                        Parse::Op(Op::GotoLine(line))
                    } else {
                        Parse::Incomplete
                    };
                }
                if *next == Key::Tan {
                    return Parse::Op(Op::Gto(None));
                }
                Op::label(rest, |label| Op::Gto(Some(label)))
            }
            Key::Gsb => {
                let Some(next) = rest.first() else { return Parse::Incomplete };
                if *next == Key::Tan {
                    return Parse::Op(Op::Gsb(None));
                }
                Op::label(rest, |label| Op::Gsb(Some(label)))
            }
            Key::Sto | Key::Rcl => Op::storage(key == Key::Sto, rest),
            _ => match Fn::from_plain(key) {
                Some(f) => Parse::Op(Op::Fn(f)),
                None => Parse::Invalid,
            },
        }
    }

    fn storage(storing: bool, rest: &[Key]) -> Parse {
        let Some(next) = rest.first() else { return Parse::Incomplete };
        let tail = &rest[1..];
        match next {
            Key::Add | Key::Subtract | Key::Multiply | Key::Divide => {
                let arithmetic = match next {
                    Key::Add => Arithmetic::Add,
                    Key::Subtract => Arithmetic::Subtract,
                    Key::Multiply => Arithmetic::Multiply,
                    _ => Arithmetic::Divide,
                };
                Op::register(tail, |r| {
                    if storing {
                        Op::Sto(r, Some(arithmetic))
                    } else {
                        Op::Rcl(r, Some(arithmetic))
                    }
                })
            }
            Key::ShiftG => {
                let Some(key) = tail.first() else { return Parse::Incomplete };
                if let Some(letter) = key.letter() {
                    return Parse::Op(if storing {
                        Op::StoElement(Some(letter as usize))
                    } else {
                        Op::RclElement(Some(letter as usize))
                    });
                }
                if *key == Key::Cos {
                    return Parse::Op(if storing {
                        Op::StoElement(None)
                    } else {
                        Op::RclElement(None)
                    });
                }
                Parse::Invalid
            }
            Key::Chs => {
                let Some(key) = tail.first() else { return Parse::Incomplete };
                let Some(letter) = key.letter() else { return Parse::Invalid };
                Parse::Op(if storing {
                    Op::StoMatrix(letter as usize)
                } else {
                    Op::RclMatrix(letter as usize)
                })
            }
            Key::Eex => Parse::Op(if storing { Op::StoResult } else { Op::RclResult }),
            Key::Enter => Parse::Op(if storing { Op::StoRandom } else { Op::RclRandom }),
            Key::Sin if !storing => Op::dimension(tail, Op::RclDim),
            Key::SigmaPlus if !storing => Parse::Op(Op::RclSigma),
            _ => Op::register(rest, |r| {
                if storing {
                    Op::Sto(r, None)
                } else {
                    Op::Rcl(r, None)
                }
            }),
        }
    }

    fn gold(key: Key, rest: &[Key], user: bool) -> Parse {
        if let Some(letter) = key.letter() {
            // In User mode the gold shift gives these five keys their primary functions back.
            if user {
                if let Some(f) = Fn::from_plain(key) {
                    return Parse::Op(Op::Fn(f));
                }
            }
            return Parse::Op(Op::Gsb(Some(20 + letter)));
        }
        match key {
            Key::Chs => Op::digit(rest, Op::Matrix),
            Key::D7 => Op::digit_or_index(rest, |places| Op::Display(Format::Fix, places)),
            Key::D8 => Op::digit_or_index(rest, |places| Op::Display(Format::Sci, places)),
            Key::D9 => Op::digit_or_index(rest, |places| Op::Display(Format::Eng, places)),
            Key::Divide => Op::label(rest, Op::Solve),
            Key::Multiply => Op::label(rest, Op::Integrate),
            Key::Sst => Op::label(rest, Op::Label),
            Key::Gto => Op::trig(rest, Op::Hyperbolic),
            Key::Sin => Op::dimension(rest, Op::Dim),
            Key::Cos => Parse::Op(Op::Imaginary),
            Key::Eex => {
                let Some(next) = rest.first() else { return Parse::Incomplete };
                let Some(letter) = next.letter() else { return Parse::Invalid };
                Parse::Op(Op::Result(letter))
            }
            Key::D4 => Op::register(rest, Op::Exchange),
            Key::D5 => Op::register(rest, Op::Dse),
            Key::D6 => Op::register(rest, Op::Isg),
            Key::RollDown => Parse::Op(Op::ClearProgram),
            Key::Bsp => Parse::Op(Op::ClearPrefix),
            Key::Rcl => Parse::Op(Op::User),
            _ => match Fn::from_gold(key) {
                Some(f) => Parse::Op(Op::Fn(f)),
                None => Parse::Invalid,
            },
        }
    }

    fn blue(key: Key, rest: &[Key]) -> Parse {
        match key {
            Key::Gto => Op::trig(rest, Op::InverseHyperbolic),
            Key::D4 => Op::digit_or_index(rest, Op::SetFlag),
            Key::D5 => Op::digit_or_index(rest, Op::ClearFlag),
            Key::D6 => Op::digit_or_index(rest, Op::TestFlag),
            Key::Subtract => Op::digit(rest, Op::Test),
            Key::Sst => Parse::Op(Op::Bst),
            Key::Rs => Parse::Op(Op::ProgramMode),
            Key::Rcl => Parse::Op(Op::Memory),
            Key::Bsp => Parse::Op(Op::Clx),
            _ => match Fn::from_blue(key) {
                Some(f) => Parse::Op(Op::Fn(f)),
                None => Parse::Invalid,
            },
        }
    }

    /// A label: a digit, a point and a digit, or a letter key.
    fn label(keys: &[Key], make: impl FnOnce(i32) -> Op) -> Parse {
        let Some(key) = keys.first() else { return Parse::Incomplete };
        if let Some(digit) = key.digit() {
            return Parse::Op(make(digit as i32));
        }
        if let Some(letter) = key.letter() {
            return Parse::Op(make(20 + letter));
        }
        if *key != Key::Dot {
            return Parse::Invalid;
        }
        let Some(next) = keys.get(1) else { return Parse::Incomplete };
        let Some(digit) = next.digit() else { return Parse::Invalid };
        Parse::Op(make(10 + digit as i32))
    }

    /// A storage register: a digit, a point and a digit, I, (i), or a matrix's letter.
    fn register(keys: &[Key], make: impl FnOnce(Register) -> Op) -> Parse {
        let Some(key) = keys.first() else { return Parse::Incomplete };
        if let Some(digit) = key.digit() {
            return Parse::Op(make(Register::Direct(digit as i32)));
        }
        if let Some(letter) = key.letter() {
            return Parse::Op(make(Register::Matrix(letter as usize)));
        }
        match key {
            Key::Tan => Parse::Op(make(Register::Index)),
            Key::Cos => Parse::Op(make(Register::Indirect)),
            Key::Dot => {
                let Some(next) = keys.get(1) else { return Parse::Incomplete };
                let Some(digit) = next.digit() else { return Parse::Invalid };
                Parse::Op(make(Register::Direct(10 + digit as i32)))
            }
            _ => Parse::Invalid,
        }
    }

    fn dimension(keys: &[Key], make: impl FnOnce(Dimension) -> Op) -> Parse {
        let Some(key) = keys.first() else { return Parse::Incomplete };
        if let Some(letter) = key.letter() {
            return Parse::Op(make(Dimension::Matrix(letter as usize)));
        }
        match key {
            Key::Tan => Parse::Op(make(Dimension::Index)),
            Key::Cos => Parse::Op(make(Dimension::Registers)),
            _ => Parse::Invalid,
        }
    }

    fn digit(keys: &[Key], make: impl FnOnce(i32) -> Op) -> Parse {
        let Some(key) = keys.first() else { return Parse::Incomplete };
        let Some(digit) = key.digit() else { return Parse::Invalid };
        Parse::Op(make(digit as i32))
    }

    fn digit_or_index(keys: &[Key], make: impl FnOnce(Option<i32>) -> Op) -> Parse {
        let Some(key) = keys.first() else { return Parse::Incomplete };
        if *key == Key::Tan {
            return Parse::Op(make(None));
        }
        let Some(digit) = key.digit() else { return Parse::Invalid };
        Parse::Op(make(Some(digit as i32)))
    }

    fn trig(keys: &[Key], make: impl FnOnce(Trig) -> Op) -> Parse {
        let Some(key) = keys.first() else { return Parse::Incomplete };
        match key {
            Key::Sin => Parse::Op(make(Trig::Sin)),
            Key::Cos => Parse::Op(make(Trig::Cos)),
            Key::Tan => Parse::Op(make(Trig::Tan)),
            _ => Parse::Invalid,
        }
    }

    // MARK: - Keycodes

    /// A register number or label as a keycode: `5`, or `.5` for 15.
    pub fn digit_code(number: i32) -> String {
        if number < 10 {
            number.to_string()
        } else {
            format!(".{}", number - 10)
        }
    }

    fn label_code(label: Option<i32>) -> String {
        match label {
            None => "25".to_string(),
            Some(label) if label >= 20 => (11 + label - 20).to_string(),
            Some(label) => Op::digit_code(label),
        }
    }

    fn number_code(number: Option<i32>) -> String {
        number.map(|n| n.to_string()).unwrap_or_else(|| "25".to_string())
    }

    /// The keycodes shown for the instruction in Program mode. A code that begins with
    /// a point is a digit with the point in front of it.
    pub fn codes(&self) -> Vec<String> {
        match self {
            Op::Digit(digit) => vec![digit.to_string()],
            Op::Dot => vec!["48".into()],
            Op::Eex => vec!["26".into()],
            Op::Chs => vec!["16".into()],
            Op::Enter => vec!["36".into()],
            Op::Clx => vec!["43".into(), "35".into()],
            Op::Fn(f) => f.codes().into_iter().map(String::from).collect(),
            Op::Sto(register, arithmetic) => {
                let mut codes = vec!["44".to_string()];
                if let Some(arithmetic) = arithmetic {
                    codes.push(arithmetic.code().into());
                }
                codes.push(register.code());
                codes
            }
            Op::Rcl(register, arithmetic) => {
                let mut codes = vec!["45".to_string()];
                if let Some(arithmetic) = arithmetic {
                    codes.push(arithmetic.code().into());
                }
                codes.push(register.code());
                codes
            }
            Op::StoElement(matrix) => {
                vec!["44".into(), "43".into(), matrix.map(|m| (11 + m).to_string()).unwrap_or("24".into())]
            }
            Op::RclElement(matrix) => {
                vec!["45".into(), "43".into(), matrix.map(|m| (11 + m).to_string()).unwrap_or("24".into())]
            }
            Op::StoMatrix(matrix) => vec!["44".into(), "16".into(), (11 + matrix).to_string()],
            Op::RclMatrix(matrix) => vec!["45".into(), "16".into(), (11 + matrix).to_string()],
            Op::StoResult => vec!["44".into(), "26".into()],
            Op::RclResult => vec!["45".into(), "26".into()],
            Op::StoRandom => vec!["44".into(), "36".into()],
            Op::RclRandom => vec!["45".into(), "36".into()],
            Op::RclSigma => vec!["45".into(), "49".into()],
            Op::Dim(dimension) => vec!["42".into(), "23".into(), dimension.code()],
            Op::RclDim(dimension) => vec!["45".into(), "23".into(), dimension.code()],
            Op::Exchange(register) => vec!["42".into(), "4".into(), register.code()],
            Op::Dse(register) => vec!["42".into(), "5".into(), register.code()],
            Op::Isg(register) => vec!["42".into(), "6".into(), register.code()],
            Op::Display(format, places) => {
                let format_code = match format {
                    Format::Fix => "7",
                    Format::Sci => "8",
                    Format::Eng => "9",
                };
                vec!["42".into(), format_code.into(), Op::number_code(*places)]
            }
            Op::SetFlag(flag) => vec!["43".into(), "4".into(), Op::number_code(*flag)],
            Op::ClearFlag(flag) => vec!["43".into(), "5".into(), Op::number_code(*flag)],
            Op::TestFlag(flag) => vec!["43".into(), "6".into(), Op::number_code(*flag)],
            Op::Test(test) => vec!["43".into(), "30".into(), test.to_string()],
            Op::Matrix(function) => vec!["42".into(), "16".into(), function.to_string()],
            Op::Result(matrix) => vec!["42".into(), "26".into(), (11 + matrix).to_string()],
            Op::Label(label) => vec!["42".into(), "21".into(), Op::label_code(Some(*label))],
            Op::Gto(label) => vec!["22".into(), Op::label_code(*label)],
            Op::Gsb(label) => vec!["32".into(), Op::label_code(*label)],
            Op::Solve(label) => vec!["42".into(), "10".into(), Op::label_code(Some(*label))],
            Op::Integrate(label) => vec!["42".into(), "20".into(), Op::label_code(Some(*label))],
            Op::Hyperbolic(trig) => vec!["42".into(), "22".into(), trig.code().into()],
            Op::InverseHyperbolic(trig) => vec!["43".into(), "22".into(), trig.code().into()],
            _ => vec![],
        }
    }

    /// Bytes of program memory the instruction takes: one, except for those the handbook lists as two.
    pub fn byte_count(&self, user: bool) -> usize {
        match self {
            Op::Label(label) | Op::Gto(Some(label)) | Op::Gsb(Some(label)) => {
                if (10..=19).contains(label) {
                    2
                } else {
                    1
                }
            }
            Op::SetFlag(..)
            | Op::ClearFlag(..)
            | Op::TestFlag(..)
            | Op::Display(..)
            | Op::Solve(..)
            | Op::Integrate(..)
            | Op::Matrix(..)
            | Op::StoMatrix(..) => 2,
            Op::Exchange(register) | Op::Dse(register) | Op::Isg(register) => match register {
                Register::Direct(number) if *number < 2 => 1,
                Register::Direct(..) => 2,
                Register::Matrix(..) => 2,
                _ => 1,
            },
            Op::Sto(_, Some(..)) | Op::Rcl(_, Some(..)) => 2,
            Op::Sto(Register::Matrix(..), None)
            | Op::Rcl(Register::Matrix(..), None)
            | Op::Sto(Register::Indirect, None)
            | Op::Rcl(Register::Indirect, None) => {
                if user {
                    2
                } else {
                    1
                }
            }
            Op::StoElement(None) | Op::RclElement(None) => 2,
            _ => 1,
        }
    }
}