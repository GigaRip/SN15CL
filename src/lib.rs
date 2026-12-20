// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! SN-15C: a Linux recreation of the HP-15C advanced programmable scientific
//! calculator, as a Rust port of SN15C. The arithmetic follows the original
//! firmware digit for digit; the fixtures in `tests/fixtures` are the oracle.

pub mod calculator;
pub mod dd;
pub mod decimal;
pub mod firmware;
pub mod functions;
pub mod matrix;
pub mod op;
pub mod program;