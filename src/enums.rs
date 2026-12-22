// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

/// Limits on the absolute differences between two successful measurements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tolerance {
    /// Both counters must agree exactly.
    Strict,
    /// Both differences must be within their respective inclusive limits.
    Relaxed {
        /// Maximum difference in retired instructions.
        instructions: u64,
        /// Maximum difference in retired branches.
        branches: u64,
    },
}
