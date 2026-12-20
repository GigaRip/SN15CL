// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The five matrices, A to E: dimensions, elements, arithmetic, inversion and the
//! MATRIX functions. (Port of Calculator+Matrix.swift.)

use crate::calculator::{CalcError, Calculator, LcdCell, Transient, Value};
use crate::dd::Dd;
use crate::decimal::DecimalFloat;
use crate::firmware::Extended;
use crate::op::Arithmetic;

/// One of the five matrices, A to E. Elements are held row by row.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Matrix {
    pub rows: usize,
    pub columns: usize,
    pub elements: Vec<DecimalFloat>,
    /// Set when the elements are an LU decomposition, with the row exchanges that went with it.
    pub pivots: Option<Vec<usize>>,
}

impl Matrix {
    pub fn is_lu(&self) -> bool {
        self.pivots.is_some()
    }

    pub fn is_square(&self) -> bool {
        self.rows == self.columns
    }

    /// The element at `row`, `column`, counted from one.
    pub fn get(&self, row: usize, column: usize) -> DecimalFloat {
        self.elements[(row - 1) * self.columns + column - 1]
    }

    pub fn set(&mut self, row: usize, column: usize, value: DecimalFloat) {
        self.elements[(row - 1) * self.columns + column - 1] = value;
    }
}

/// The matrix names as the display shows them.
const NAMES: [char; 5] = ['A', 'b', 'C', 'd', 'E'];

impl Calculator {
    // MARK: - Dimensions and memory

    /// Changes a matrix's dimensions. Elements keep their order, row by row: extra ones are
    /// dropped from the end and new ones are zero. Error 10 if the pool hasn't the registers.
    pub fn redimension(&mut self, index: usize, rows: usize, columns: usize) -> Result<(), CalcError> {
        let count = rows * columns;
        let growth = count as i64 - self.matrices[index].elements.len() as i64;
        if growth > self.uncommitted_registers() as i64 {
            return Err(CalcError::Code(10));
        }
        let mut elements: Vec<DecimalFloat> = self.matrices[index].elements.clone().into_iter().take(count).collect();
        elements.resize(count, DecimalFloat::ZERO);
        self.matrices[index] = Matrix {
            rows: if count == 0 { 0 } else { rows },
            columns: if count == 0 { 0 } else { columns },
            elements,
            pivots: None,
        };
        Ok(())
    }

    /// Stores a whole matrix of results, redimensioning the matrix to fit.
    fn assign_dd(
        &mut self,
        index: usize,
        rows: usize,
        columns: usize,
        values: Vec<Dd>,
        pivots: Option<Vec<usize>>,
    ) -> Result<(), CalcError> {
        let elements: Vec<DecimalFloat> = values.iter().map(|value| self.rounded(*value)).collect();
        self.assign_decimal(index, rows, columns, elements, pivots)
    }

    fn assign_decimal(
        &mut self,
        index: usize,
        rows: usize,
        columns: usize,
        elements: Vec<DecimalFloat>,
        pivots: Option<Vec<usize>>,
    ) -> Result<(), CalcError> {
        let count = rows * columns;
        let growth = count as i64 - self.matrices[index].elements.len() as i64;
        if growth > self.uncommitted_registers() as i64 {
            return Err(CalcError::Code(10));
        }
        // A matrix of one element is its own LU decomposition, and isn't marked as one.
        self.matrices[index] = Matrix {
            rows,
            columns,
            elements,
            pivots: if count == 1 { None } else { pivots },
        };
        Ok(())
    }

    fn matrix_in_index(&self) -> Result<usize, CalcError> {
        match self.index_register {
            Value::Matrix(index) => Ok(index),
            _ => Err(CalcError::Code(11)),
        }
    }

    /// DIM: y rows and x columns for a matrix, or the number of the highest data register for DIM (i).
    pub fn set_dimensions(&mut self, dimension: crate::op::Dimension) -> Result<(), CalcError> {
        match dimension {
            crate::op::Dimension::Matrix(index) => self.resize(index),
            crate::op::Dimension::Index => {
                let index = self.matrix_in_index()?;
                self.resize(index)
            }
            crate::op::Dimension::Registers => {
                let requested = self.number(self.x)?.integer_magnitude();
                let Some(requested) = requested else { return Err(CalcError::Code(10)) };
                if requested > 65 {
                    return Err(CalcError::Code(10));
                }
                let highest = std::cmp::max(requested, 1) as i32;
                if (self.data_registers - highest + self.uncommitted_registers() as i32) < 0 {
                    return Err(CalcError::Code(10));
                }
                // Registers that leave the data storage pool lose what they held.
                if highest < self.data_registers {
                    for index in (highest + 1)..=self.data_registers {
                        self.registers[index as usize] = Value::ZERO;
                    }
                }
                self.data_registers = highest;
                Ok(())
            }
        }
    }

    fn resize(&mut self, index: usize) -> Result<(), CalcError> {
        let rows = self.number(self.y)?.integer_magnitude();
        let columns = self.number(self.x)?.integer_magnitude();
        let (Some(rows), Some(columns)) = (rows, columns) else {
            return Err(CalcError::Code(10));
        };
        if rows > 64 || columns > 64 {
            return Err(CalcError::Code(10));
        }
        self.redimension(index, rows as usize, columns as usize)
    }

    /// RCL DIM: rows into Y and columns into X.
    pub fn recall_dimensions(&mut self, dimension: crate::op::Dimension) -> Result<(), CalcError> {
        let index = match dimension {
            crate::op::Dimension::Matrix(named) => named,
            crate::op::Dimension::Index => self.matrix_in_index()?,
            crate::op::Dimension::Registers => {
                self.push(Value::Number(DecimalFloat::from(self.data_registers as i64)));
                return Ok(());
            }
        };
        let rows = self.matrices[index].rows;
        let columns = self.matrices[index].columns;
        self.push(Value::Number(DecimalFloat::from(rows as i64)));
        self.lift_enabled = true;
        self.push(Value::Number(DecimalFloat::from(columns as i64)));
        Ok(())
    }

    // MARK: - Elements

    fn element_index(&self, matrix: Option<usize>) -> Result<(usize, usize, usize), CalcError> {
        let index = match matrix {
            Some(index) => index,
            None => self.matrix_in_index()?,
        };
        let row = self.number(self.y)?.integer_magnitude();
        let column = self.number(self.x)?.integer_magnitude();
        let (Some(row), Some(column)) = (row, column) else {
            return Err(CalcError::Code(3));
        };
        let (row, column) = (row as usize, column as usize);
        if row < 1
            || column < 1
            || row > self.matrices[index].rows
            || column > self.matrices[index].columns
        {
            return Err(CalcError::Code(3));
        }
        Ok((index, row, column))
    }

    /// STO g: the value in Z goes to the element at row y, column x, and comes down to X.
    pub fn store_element_by_stack(&mut self, matrix: Option<usize>) -> Result<Transient, CalcError> {
        let (index, row, column) = self.element_index(matrix)?;
        let value = self.number(self.z)?;
        self.matrices[index].set(row, column, value);
        self.x = self.z;
        self.xi = self.zi;
        self.y = self.t;
        self.yi = self.ti;
        self.z = self.t;
        self.zi = self.ti;
        Ok(Transient::Element(index, row, column))
    }

    /// RCL g: the element at row y, column x replaces them in X.
    pub fn recall_element_by_stack(&mut self, matrix: Option<usize>) -> Result<Transient, CalcError> {
        let (index, row, column) = self.element_index(matrix)?;
        self.x = Value::Number(self.matrices[index].get(row, column));
        self.xi = DecimalFloat::ZERO;
        self.y = self.z;
        self.yi = self.zi;
        self.z = self.t;
        self.zi = self.ti;
        Ok(Transient::Element(index, row, column))
    }

    /// STO MATRIX: copies the matrix whose descriptor is in X, or stores the number in X in every element.
    pub fn store_matrix(&mut self, index: usize) -> Result<(), CalcError> {
        match self.x {
            Value::Matrix(source) => {
                if source == index {
                    return Ok(());
                }
                let copy = self.matrices[source].clone();
                let growth = copy.elements.len() as i64 - self.matrices[index].elements.len() as i64;
                if growth > self.uncommitted_registers() as i64 {
                    return Err(CalcError::Code(10));
                }
                self.matrices[index] = copy;
            }
            Value::Number(value) => {
                let count = self.matrices[index].elements.len();
                self.matrices[index].elements = vec![value; count];
                self.matrices[index].pivots = None;
            }
        }
        Ok(())
    }

    pub fn negate_matrix(&mut self, index: usize) {
        self.matrices[index].elements = self.matrices[index]
            .elements
            .iter()
            .map(|element| element.negated())
            .collect();
    }
}
impl Calculator {
    // MARK: - Arithmetic

    fn values(&self, index: usize) -> Vec<Dd> {
        self.matrices[index].elements.iter().map(|element| element.dd()).collect()
    }

    /// + − × ÷ with a matrix descriptor in X, Y or both. The answer goes to the result matrix.
    pub fn matrix_arithmetic(&mut self, operation: Arithmetic) -> Result<(), CalcError> {
        let result = self.result_matrix;
        let before = self.result_descriptor();
        let mut shown = true;
        let matched = match self.matrix_arithmetic_body(operation, result, &mut shown) {
            Ok(matched) => matched,
            Err(e) => {
                // As Swift's defer: the descriptor shows again when the key is let go, error or not.
                if !self.running && shown {
                    self.transient = Some(before);
                }
                return Err(e);
            }
        };
        if !self.running && shown {
            self.transient = Some(before);
        }
        if matched {
            self.binary(Value::Matrix(result), None);
        }
        Ok(())
    }

    /// The operation itself: `Ok(false)` for a pair of numbers, which performs nothing here.
    fn matrix_arithmetic_body(
        &mut self,
        operation: Arithmetic,
        result: usize,
        shown: &mut bool,
    ) -> Result<bool, CalcError> {
        match (self.y, self.x) {
            (Value::Matrix(a), Value::Number(scalar)) => {
                let s = scalar.dd();
                if operation == Arithmetic::Divide && scalar.is_zero() {
                    // Dividing by a zero number is refused before the result matrix is looked at.
                    *shown = false;
                    return Err(CalcError::Code(0));
                }
                let values: Vec<Dd> = self
                    .values(a)
                    .iter()
                    .map(|element| match operation {
                        Arithmetic::Add => *element + s,
                        Arithmetic::Subtract => *element - s,
                        Arithmetic::Multiply => *element * s,
                        _ => *element / s,
                    })
                    .collect();
                let (rows, columns) = (self.matrices[a].rows, self.matrices[a].columns);
                self.assign_dd(result, rows, columns, values, None)?;
                Ok(true)
            }
            (Value::Number(scalar), Value::Matrix(b)) => {
                let s = scalar.dd();
                if operation == Arithmetic::Divide {
                    if self.matrices[b].rows == 1
                        && self.matrices[b].columns == 1
                        && self.matrices[b].elements[0].is_zero()
                    {
                        // A single zero element is divided by as a number is. The result matrix
                        // has been given it by then.
                        self.assign_decimal(result, 1, 1, vec![DecimalFloat::ZERO], None)?;
                        return Err(CalcError::Code(0));
                    }
                    let (rows, columns) = (self.matrices[b].rows, self.matrices[b].columns);
                    let inverse = self.inverse_of(b, Some(scalar))?;
                    self.assign_decimal(result, rows, columns, inverse, None)?;
                } else {
                    let values: Vec<Dd> = self
                        .values(b)
                        .iter()
                        .map(|element| match operation {
                            Arithmetic::Add => s + *element,
                            Arithmetic::Subtract => s - *element,
                            _ => s * *element,
                        })
                        .collect();
                    let (rows, columns) = (self.matrices[b].rows, self.matrices[b].columns);
                    self.assign_dd(result, rows, columns, values, None)?;
                }
                Ok(true)
            }
            (Value::Matrix(a), Value::Matrix(b)) => {
                let left = self.matrices[a].clone();
                let right = self.matrices[b].clone();
                match operation {
                    Arithmetic::Add | Arithmetic::Subtract => {
                        if left.rows != right.rows || left.columns != right.columns {
                            return Err(CalcError::Code(11));
                        }
                        let values: Vec<Dd> = self
                            .values(a)
                            .iter()
                            .zip(self.values(b).iter())
                            .map(|(l, r)| if operation == Arithmetic::Add { *l + *r } else { *l - *r })
                            .collect();
                        self.assign_dd(result, left.rows, left.columns, values, None)?;
                    }
                    Arithmetic::Multiply => {
                        if left.columns != right.rows || result == a || result == b {
                            return Err(CalcError::Code(11));
                        }
                        let product = Calculator::product(&left, &right, false);
                        self.assign_decimal(result, left.rows, right.columns, product, None)?;
                    }
                    Arithmetic::Divide => {
                        // X⁻¹Y, by solving with the LU decomposition of X, which replaces X.
                        if !right.is_square() || right.rows != left.rows || result == b {
                            return Err(CalcError::Code(11));
                        }
                        if right.rows == 1 && right.elements[0].is_zero() {
                            // The result matrix has been given the dividend by then.
                            self.assign_dd(
                                result,
                                1,
                                left.columns,
                                left.elements.iter().map(|v| v.dd()).collect(),
                                None,
                            )?;
                            return Err(CalcError::Code(0));
                        }
                        let (lu, pivots) = self.decomposition_of(b);
                        let n = right.rows;
                        let mut values = vec![DecimalFloat::ZERO; n * left.columns];
                        for column in 0..left.columns {
                            let rhs: Vec<DecimalFloat> =
                                (0..n).map(|row| left.elements[row * left.columns + column]).collect();
                            let solution = Calculator::solve(&lu, &pivots, rhs, n);
                            for row in 0..n {
                                values[row * left.columns + column] = solution[row];
                            }
                        }
                        self.assign_decimal(result, n, left.columns, values, None)?;
                        if result != b {
                            self.assign_decimal(b, n, n, lu, Some(pivots))?;
                        }
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

impl Calculator {
    /// The product of two matrices, each sum of products accumulated to thirteen digits.
    fn product(left: &Matrix, right: &Matrix, transposing_left: bool) -> Vec<DecimalFloat> {
        Calculator::extended_product(left, right, transposing_left)
            .iter()
            .map(|sum| sum.rounded())
            .collect()
    }

    /// The elements of a product as the machine has them before they are stored: each a
    /// sum of thirteen-digit products, taken in order.
    fn extended_product(left: &Matrix, right: &Matrix, transposing_left: bool) -> Vec<Extended> {
        let rows = if transposing_left { left.columns } else { left.rows };
        let inner = if transposing_left { left.rows } else { left.columns };
        let mut values = vec![];
        for row in 0..rows {
            for column in 0..right.columns {
                let mut sum = Extended::ZERO;
                for k in 0..inner {
                    let a = if transposing_left {
                        left.elements[k * left.columns + row]
                    } else {
                        left.elements[row * left.columns + k]
                    };
                    sum = sum + Extended::from_decimal(a) * Extended::from_decimal(right.elements[k * right.columns + column]);
                }
                values.push(sum);
            }
        }
        values
    }

    /// 1/x on a matrix descriptor: the inverse goes to the result matrix.
    pub fn invert_matrix(&mut self, index: usize) -> Result<(), CalcError> {
        let before = self.result_descriptor();
        let inverse = self.inverse_of(index, None)?;
        let (rows, columns) = (self.matrices[index].rows, self.matrices[index].columns);
        self.assign_decimal(self.result_matrix, rows, columns, inverse, None)?;
        if !self.running {
            self.transient = Some(before);
        }
        self.unary(Value::Matrix(self.result_matrix), None);
        Ok(())
    }

    /// The inverse, or with `times` that multiple of it. As on the HP-15C, U and L are
    /// each inverted and the two inverses multiplied, and the row exchanges are then undone
    /// as column exchanges. Every element is rounded to ten digits as it is found.
    fn inverse_of(&self, index: usize, times: Option<DecimalFloat>) -> Result<Vec<DecimalFloat>, CalcError> {
        let matrix = &self.matrices[index];
        if !matrix.is_square() {
            return Err(CalcError::Code(11));
        }
        let n = matrix.rows;
        let (lu, pivots) = self.decomposition_of(index);
        // The inverse of U, a column at a time by back-substitution.
        let mut upper = vec![DecimalFloat::ZERO; n * n];
        for k in 0..n {
            upper[k * n + k] =
                (Extended::from_decimal(DecimalFloat::ONE) / Extended::from_decimal(lu[k * n + k])).rounded();
            for row in (0..k).rev() {
                let mut sum = Extended::ZERO;
                for j in (row + 1)..=k {
                    sum = sum + Extended::from_decimal(lu[row * n + j]) * Extended::from_decimal(upper[j * n + k]);
                }
                upper[row * n + k] =
                    (sum / Extended::from_decimal(lu[row * n + row])).rounded().negated();
            }
        }
        // The inverse of L, which like L has ones on its diagonal.
        let mut lower = vec![DecimalFloat::ZERO; n * n];
        for k in 0..n {
            lower[k * n + k] = DecimalFloat::ONE;
            for row in (k + 1)..n {
                let mut sum = Extended::ZERO;
                for j in k..row {
                    sum = sum + Extended::from_decimal(lu[row * n + j]) * Extended::from_decimal(lower[j * n + k]);
                }
                lower[row * n + k] = sum.rounded().negated();
            }
        }
        let mut x = vec![DecimalFloat::ZERO; n * n];
        for row in 0..n {
            for column in 0..n {
                let mut sum = Extended::ZERO;
                for j in std::cmp::max(row, column)..n {
                    sum = sum + Extended::from_decimal(upper[row * n + j]) * Extended::from_decimal(lower[j * n + column]);
                }
                x[row * n + column] = sum.rounded();
            }
        }
        for k in (0..n).rev() {
            if pivots[k] != k {
                for row in 0..n {
                    x.swap(row * n + k, row * n + pivots[k]);
                }
            }
        }
        if let Some(scalar) = times {
            if scalar != DecimalFloat::ONE {
                x = x
                    .iter()
                    .map(|value| (Extended::from_decimal(*value) * Extended::from_decimal(scalar)).rounded())
                    .collect();
            }
        }
        Ok(x)
    }

    /// The LU decomposition of a square matrix by the Doolittle method, with partial
    /// pivoting: the multipliers of L below the diagonal and U on and above it, and the
    /// row each step exchanged with. A matrix already in LU form is used as it stands.
    /// Sums of products are carried to thirteen digits and each element is rounded to ten
    /// as it is stored. A zero pivot is replaced by a very small number, so that a
    /// singular matrix still gives an answer.
    fn decomposition_of(&self, index: usize) -> (Vec<DecimalFloat>, Vec<usize>) {
        let matrix = &self.matrices[index];
        let n = matrix.rows;
        let mut lu = matrix.elements.clone();
        if let Some(pivots) = &matrix.pivots {
            return (lu, pivots.clone());
        }
        let mut pivots = vec![0; n];
        // The size of the largest element of each column sets the size of its substitute pivot.
        let scales: Vec<Option<i32>> = (0..n)
            .map(|column| {
                (0..n)
                    .filter_map(|row| {
                        let value = lu[row * n + column];
                        if value.is_zero() {
                            None
                        } else {
                            Some(value.exponent)
                        }
                    })
                    .max()
            })
            .collect();
        // The element less the products of the L and U elements already found for it.
        let reduced = |lu: &Vec<DecimalFloat>, row: usize, column: usize, count: usize| -> Extended {
            let mut sum = Extended::ZERO;
            for j in 0..count {
                sum = sum + Extended::from_decimal(lu[row * n + j]) * Extended::from_decimal(lu[j * n + column]);
            }
            Extended::from_decimal(lu[row * n + column]) - sum
        };
        for k in 0..n {
            let mut pivot = k;
            let mut largest = DecimalFloat::ZERO;
            for row in k..n {
                let value = reduced(&lu, row, k, k).rounded();
                lu[row * n + k] = value;
                if largest.dd() < value.magnitude().dd() {
                    largest = value.magnitude();
                    pivot = row;
                }
            }
            pivots[k] = pivot;
            if pivot != k {
                for column in 0..n {
                    lu.swap(k * n + column, pivot * n + column);
                }
            }
            if lu[k * n + k].is_zero() {
                let exponent = std::cmp::max(scales[k].unwrap_or(-89) - 10, -99);
                lu[k * n + k] = DecimalFloat::new(false, 1_000_000_000, exponent);
            }
            for row in (k + 1)..n {
                lu[row * n + k] =
                    (Extended::from_decimal(lu[row * n + k]) / Extended::from_decimal(lu[k * n + k])).rounded();
            }
            for column in (k + 1)..n {
                lu[k * n + column] = reduced(&lu, k, column, k).rounded();
            }
        }
        (lu, pivots)
    }

    /// Solves LUx = b for one right-hand side.
    fn solve(lu: &[DecimalFloat], pivots: &[usize], b: Vec<DecimalFloat>, n: usize) -> Vec<DecimalFloat> {
        let mut x = b;
        for k in 0..n {
            if pivots[k] != k {
                x.swap(k, pivots[k]);
            }
        }
        for row in 0..n {
            let mut sum = Extended::ZERO;
            for column in 0..row {
                sum = sum + Extended::from_decimal(lu[row * n + column]) * Extended::from_decimal(x[column]);
            }
            x[row] = (Extended::from_decimal(x[row]) - sum).rounded();
        }
        for row in (0..n).rev() {
            let mut sum = Extended::ZERO;
            for column in (row + 1)..n {
                sum = sum + Extended::from_decimal(lu[row * n + column]) * Extended::from_decimal(x[column]);
            }
            x[row] =
                ((Extended::from_decimal(x[row]) - sum) / Extended::from_decimal(lu[row * n + row])).rounded();
        }
        x
    }
}

impl Calculator {
    // MARK: - MATRIX functions

    /// MATRIX 0 to 9.
    pub fn matrix_function(&mut self, function: i32, in_program: bool) -> Result<(), CalcError> {
        let before = self.result_descriptor();
        match function {
            0 => {
                self.matrices = vec![Matrix::default(); 5];
            }
            1 => {
                self.check_register(1)?;
                self.registers[0] = Value::Number(DecimalFloat::ONE);
                self.registers[1] = Value::Number(DecimalFloat::ONE);
            }
            2 => {
                // Zᴾ to Z̃: the real part X over the imaginary part Y becomes [X −Y; Y X].
                let index = self.matrix_in_x()?;
                let matrix = self.matrices[index].clone();
                if matrix.rows % 2 != 0 {
                    return Err(CalcError::Code(11));
                }
                let half = matrix.rows / 2;
                let n = matrix.columns;
                let mut values = vec![Dd::ZERO; matrix.rows * 2 * n];
                for row in 0..half {
                    for column in 0..n {
                        let real = matrix.elements[row * n + column].dd();
                        let imaginary = matrix.elements[(half + row) * n + column].dd();
                        values[row * 2 * n + column] = real;
                        values[row * 2 * n + n + column] = imaginary.negated();
                        values[(half + row) * 2 * n + column] = imaginary;
                        values[(half + row) * 2 * n + n + column] = real;
                    }
                }
                self.assign_dd(index, matrix.rows, 2 * n, values, None)?;
            }
            3 => {
                // Z̃ back to Zᴾ: the left half of the columns.
                let index = self.matrix_in_x()?;
                let matrix = self.matrices[index].clone();
                if matrix.columns % 2 != 0 {
                    return Err(CalcError::Code(11));
                }
                let n = matrix.columns / 2;
                let mut values = vec![];
                for row in 0..matrix.rows {
                    for column in 0..n {
                        values.push(matrix.elements[row * matrix.columns + column].dd());
                    }
                }
                self.assign_dd(index, matrix.rows, n, values, None)?;
            }
            4 => {
                let index = self.matrix_in_x()?;
                let matrix = self.matrices[index].clone();
                let mut values = vec![];
                for column in 0..matrix.columns {
                    for row in 0..matrix.rows {
                        values.push(matrix.elements[row * matrix.columns + column].dd());
                    }
                }
                self.assign_dd(index, matrix.columns, matrix.rows, values, None)?;
            }
            5 => {
                // YᵀX into the result matrix.
                let (Value::Matrix(a), Value::Matrix(b)) = (self.y, self.x) else {
                    return Err(CalcError::Code(11));
                };
                let left = self.matrices[a].clone();
                let right = self.matrices[b].clone();
                if left.rows != right.rows || self.result_matrix == a || self.result_matrix == b {
                    return Err(CalcError::Code(11));
                }
                let product = Calculator::product(&left, &right, true);
                self.assign_decimal(self.result_matrix, left.columns, right.columns, product, None)?;
                self.binary(Value::Matrix(self.result_matrix), None);
                if !in_program {
                    self.transient = Some(before);
                }
            }
            6 => {
                // The residual R − YX replaces the result matrix R.
                let (Value::Matrix(a), Value::Matrix(b)) = (self.y, self.x) else {
                    return Err(CalcError::Code(11));
                };
                let left = self.matrices[a].clone();
                let right = self.matrices[b].clone();
                let result = self.matrices[self.result_matrix].clone();
                if left.columns != right.rows
                    || result.rows != left.rows
                    || result.columns != right.columns
                    || self.result_matrix == a
                    || self.result_matrix == b
                {
                    return Err(CalcError::Code(11));
                }
                // The product is taken from the result while it still has thirteen digits, which
                // is what keeps the digits that cancel. Rounding it first would lose them.
                let values: Vec<DecimalFloat> = result
                    .elements
                    .iter()
                    .zip(Calculator::extended_product(&left, &right, false).iter())
                    .map(|(r, p)| (Extended::from_decimal(*r) - *p).rounded())
                    .collect();
                self.assign_decimal(self.result_matrix, result.rows, result.columns, values, None)?;
                self.binary(Value::Matrix(self.result_matrix), None);
                if !in_program {
                    self.transient = Some(before);
                }
            }
            7 | 8 => {
                // The norms double as a test in a program: with a number in X, the next line is skipped.
                let index = match self.x {
                    Value::Matrix(index) => index,
                    _ => {
                        self.last_x = self.x;
                        self.last_xi = self.xi;
                        if in_program {
                            self.pc += 1;
                        }
                        return Ok(());
                    }
                };
                let matrix = self.matrices[index].clone();
                let mut norm = Dd::ZERO;
                if function == 7 {
                    for row in 0..matrix.rows {
                        let mut sum = Dd::ZERO;
                        for column in 0..matrix.columns {
                            sum = sum + matrix.elements[row * matrix.columns + column].dd().magnitude();
                        }
                        if norm < sum {
                            norm = sum;
                        }
                    }
                    let value = self.rounded(norm);
                    self.unary(Value::Number(value), None);
                } else {
                    // The machine adds the squares in order with thirteen digits, dropping what
                    // falls off the end, and takes the root the same way, so the last digit is
                    // not always the one exact arithmetic would give.
                    let mut squares = Extended::ZERO;
                    for element in &matrix.elements {
                        squares = squares + Extended::from_decimal(*element) * Extended::from_decimal(*element);
                    }
                    self.unary(Value::Number(squares.square_root().rounded()), None);
                }
            }
            _ => {
                // The determinant, leaving the LU decomposition in the result matrix.
                let index = self.matrix_in_x()?;
                if !self.matrices[index].is_square() {
                    return Err(CalcError::Code(11));
                }
                let n = self.matrices[index].rows;
                let (mut lu, pivots) = self.decomposition_of(index);
                // A single element is its own determinant, with no substitute for zero.
                if n == 1 {
                    lu = self.matrices[index].elements.clone();
                }
                let mut determinant = Extended::from_decimal(DecimalFloat::ONE);
                for k in 0..n {
                    determinant = determinant * Extended::from_decimal(lu[k * n + k]);
                    if pivots[k] != k {
                        determinant = determinant.negated();
                    }
                }
                self.assign_decimal(self.result_matrix, n, n, lu, Some(pivots))?;
                self.unary(Value::Number(determinant.rounded()), None);
                if !in_program {
                    self.transient = Some(before);
                }
            }
        }
        Ok(())
    }

    fn matrix_in_x(&self) -> Result<usize, CalcError> {
        match self.x {
            Value::Matrix(index) => Ok(index),
            _ => Err(CalcError::Code(11)),
        }
    }

    /// Py,x on a descriptor: Zᶜ, with real and imaginary parts in alternate columns, becomes
    /// Zᴾ, with the real parts above the imaginary parts.
    pub fn complex_to_partitioned(&mut self, index: usize) -> Result<(), CalcError> {
        let matrix = self.matrices[index].clone();
        if matrix.columns % 2 != 0 {
            return Err(CalcError::Code(11));
        }
        let m = matrix.rows;
        let n = matrix.columns / 2;
        let mut values = vec![Dd::ZERO; m * matrix.columns];
        for row in 0..m {
            for column in 0..n {
                values[row * n + column] = matrix.elements[row * 2 * n + 2 * column].dd();
                values[(m + row) * n + column] = matrix.elements[row * 2 * n + 2 * column + 1].dd();
            }
        }
        self.assign_dd(index, 2 * m, n, values, None)
    }

    /// Cy,x on a descriptor: Zᴾ back to Zᶜ.
    pub fn partitioned_to_complex(&mut self, index: usize) -> Result<(), CalcError> {
        let matrix = self.matrices[index].clone();
        if matrix.rows % 2 != 0 {
            return Err(CalcError::Code(11));
        }
        let m = matrix.rows / 2;
        let n = matrix.columns;
        let mut values = vec![Dd::ZERO; matrix.rows * n];
        for row in 0..m {
            for column in 0..n {
                values[row * 2 * n + 2 * column] = matrix.elements[row * n + column].dd();
                values[row * 2 * n + 2 * column + 1] = matrix.elements[(m + row) * n + column].dd();
            }
        }
        self.assign_dd(index, m, 2 * n, values, None)
    }

    // MARK: - Display

    /// A descriptor: the matrix's name, two dashes if it is in LU form, then rows and columns.
    pub fn descriptor_for(&self, index: usize) -> Vec<LcdCell> {
        let matrix = &self.matrices[index];
        Calculator::descriptor_cells(index, matrix.rows, matrix.columns, matrix.is_lu())
    }

    pub fn descriptor_cells(index: usize, rows: usize, columns: usize, lu: bool) -> Vec<LcdCell> {
        let mut cells = vec![LcdCell::BLANK; crate::calculator::Lcd::CELL_COUNT];
        cells[1].char = NAMES[index];
        if lu {
            cells[2].char = '-';
            cells[3].char = '-';
        }
        for (offset, character) in rows.to_string().chars().rev().enumerate() {
            cells[7 - offset].char = character;
        }
        for (offset, character) in columns.to_string().chars().rev().enumerate() {
            cells[10 - offset].char = character;
        }
        cells
    }

    /// The result matrix's descriptor as it stands, for showing while the key is held.
    pub fn result_descriptor(&self) -> Transient {
        let matrix = &self.matrices[self.result_matrix];
        Transient::Descriptor(self.result_matrix, matrix.rows, matrix.columns, matrix.is_lu())
    }

    /// The element being stored or recalled: the matrix's name, then `row,column`.
    pub fn element_cells(&self, index: usize, row: usize, column: usize) -> Vec<LcdCell> {
        let mut cells = vec![LcdCell::BLANK; crate::calculator::Lcd::CELL_COUNT];
        cells[1].char = NAMES[index];
        for (offset, character) in row.to_string().chars().rev().enumerate() {
            cells[4 - offset].char = character;
        }
        cells[4].comma = true;
        for (offset, character) in column.to_string().chars().enumerate() {
            cells[5 + offset].char = character;
        }
        cells
    }
}
