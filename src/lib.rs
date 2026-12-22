// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

//! User-space instruction and branch counts for a synchronous operation on Linux.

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
