// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

//! User-space instruction and branch counts for a synchronous operation on Linux.
//!
//! ```no_run
//! use std::hint::black_box;
//!
//! use tinopla::{Pmu, Tolerance};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut pmu = Pmu::open(Tolerance::Strict)?;
//!
//! let mut numbers = [8, 3, 5, 1];
//!
//! let counts = pmu.measure(|| black_box(&mut numbers).sort_unstable())?;
//!
//! assert_eq!(numbers, [1, 3, 5, 8]);
//!
//! println!("{} instructions, {} branches", counts.instructions(), counts.branches());
//!
//! # Ok(())
//! # }
//! ```

#![cfg(target_os = "linux")]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod enums;
mod errors;
mod structs;

#[cfg(test)]
mod tests;

pub use enums::Tolerance;
pub use errors::{Field, MeasureError, OpenError};
pub use structs::{Counts, Pmu};
