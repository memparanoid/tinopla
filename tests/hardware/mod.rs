// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

pub(crate) mod support;

mod lines;

use std::hint::black_box;

use tinopla::{Pmu, Tolerance};

use crate::support::Outcome;

// ============================================================================
// Pmu::measure
// ============================================================================

#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_measure_distinguishes_two_workloads_on_the_same_thread() -> Outcome {
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let small = pmu.measure(|| {
        for number in 0..black_box(64_u64) {
            black_box(number);
        }
    })?;

    assert!(small.instructions() > 0);

    let large = pmu.measure(|| {
        for number in 0..black_box(65_536_u64) {
            black_box(number);
        }
    })?;

    assert!(
        large.instructions() > small.instructions(),
        "{small:?}, {large:?}"
    );
    assert!(large.branches() > small.branches(), "{small:?}, {large:?}");

    Ok(())
}
