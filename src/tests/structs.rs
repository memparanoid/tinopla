// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use proptest::prelude::*;

use crate::{Field, MeasureError, OpenError, Pmu, Tolerance};

use crate::tests::support::{Outcome, Sample, Step, is_enabled, is_open, prepare, steps};

// ============================================================================
// Pmu::open
// ============================================================================

#[test]
fn test_open_reports_the_failed_step_and_releases_the_group() {
    for step in [Step::Open, Step::Instructions, Step::Branches] {
        prepare(Some(step), []);

        let refused = Pmu::open(Tolerance::Strict);

        assert!(matches!(
            (step, refused),
            (Step::Open, Err(OpenError::Group(cause)))
                | (Step::Instructions, Err(OpenError::Instructions(cause)))
                | (Step::Branches, Err(OpenError::Branches(cause)))
                if cause.raw_os_error() == Some(13)
        ));
        assert!(!is_open());
    }
}

#[test]
fn test_open_installs_the_two_events_in_a_disabled_group() -> Outcome {
    prepare(None, []);
    let pmu = Pmu::open(Tolerance::Strict)?;

    assert!(pmu.is_open());
    assert!(is_open());
    assert!(!is_enabled());
    assert_eq!(steps(), [Step::Open, Step::Instructions, Step::Branches]);

    drop(pmu);

    assert!(!is_open());

    Ok(())
}

// ============================================================================
// Pmu::measure
// ============================================================================

#[test]
fn test_measure_reports_enable_failure_without_calling_the_operation() -> Outcome {
    prepare(Some(Step::Enable), []);
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let refused = pmu.measure(|| panic!("operation ran before enable"));

    assert!(
        matches!(refused, Err(MeasureError::Enable(cause)) if cause.raw_os_error() == Some(13))
    );
    assert!(!pmu.is_open());
    assert!(!is_open());

    let refused = pmu.measure(|| panic!("operation ran after closure"));

    assert!(matches!(refused, Err(MeasureError::Closed)));

    Ok(())
}

#[test]
fn test_measure_releases_the_group_when_the_operation_panics() -> Outcome {
    prepare(None, []);
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let mut ran = false;

    let panic_attempt = catch_unwind(AssertUnwindSafe(|| {
        pmu.measure(|| {
            ran = true;
            panic!("operation interrupted");
        })
    }));

    assert!(ran);
    assert_eq!(
        panic_attempt
            .err()
            .and_then(|payload| payload.downcast::<&str>().ok())
            .as_deref(),
        Some(&"operation interrupted")
    );
    assert!(!pmu.is_open());
    assert!(!is_enabled());
    assert!(!is_open());

    Ok(())
}

#[test]
fn test_measure_keeps_the_effect_of_the_operation_on_disable_or_read_failure() -> Outcome {
    for step in [Step::Disable, Step::Read] {
        prepare(Some(step), []);
        let mut pmu = Pmu::open(Tolerance::Strict)?;

        let mut calls = Vec::new();

        let refused = pmu.measure(|| calls.push(is_enabled()));

        assert!(matches!(
            (step, refused),
            (Step::Disable, Err(MeasureError::Disable(cause)))
                | (Step::Read, Err(MeasureError::Read(cause)))
                if cause.raw_os_error() == Some(13)
        ));
        assert_eq!(calls, [true]);
        assert!(!pmu.is_open());
        assert!(!is_open());
    }

    Ok(())
}

#[test]
fn test_measure_refuses_an_incomplete_snapshot_and_closes_the_group() -> Outcome {
    for (field, sample) in [
        (
            Field::Instructions,
            Sample::fields(None, Some(2), Some(3), Some(3)),
        ),
        (
            Field::Branches,
            Sample::fields(Some(1), None, Some(3), Some(3)),
        ),
        (
            Field::Enabled,
            Sample::fields(Some(1), Some(2), None, Some(3)),
        ),
        (
            Field::Running,
            Sample::fields(Some(1), Some(2), Some(3), None),
        ),
    ] {
        prepare(None, [sample]);
        let mut pmu = Pmu::open(Tolerance::Strict)?;

        let refused = pmu.measure(|| {});

        assert!(matches!(refused, Err(MeasureError::Missing(missing)) if missing == field));
        assert!(!pmu.is_open());
        assert!(!is_open());
    }

    Ok(())
}

#[test]
fn test_measure_refuses_a_decrease_in_each_cumulative_field() -> Outcome {
    for (field, sample) in [
        (Field::Enabled, Sample::new(12, 6, 9, 11)),
        (Field::Running, Sample::new(12, 6, 11, 9)),
        (Field::Instructions, Sample::new(9, 6, 11, 11)),
        (Field::Branches, Sample::new(12, 4, 11, 11)),
    ] {
        prepare(None, [Sample::new(10, 5, 10, 10), sample]);

        let mut pmu = Pmu::open(Tolerance::Strict)?;
        let baseline = pmu.measure(|| {})?;

        assert_eq!((baseline.instructions(), baseline.branches()), (10, 5));

        let refused = pmu.measure(|| {});

        assert!(matches!(refused, Err(MeasureError::Regressed(regressed)) if regressed == field));
    }

    Ok(())
}

#[test]
fn test_measure_uses_each_regressed_reading_as_the_next_baseline() -> Outcome {
    for (field, sample, next) in [
        (
            Field::Enabled,
            Sample::new(12, 6, 9, 11),
            Sample::new(19, 8, 12, 14),
        ),
        (
            Field::Running,
            Sample::new(12, 6, 11, 9),
            Sample::new(19, 8, 14, 12),
        ),
        (
            Field::Instructions,
            Sample::new(9, 6, 11, 11),
            Sample::new(16, 8, 14, 14),
        ),
        (
            Field::Branches,
            Sample::new(12, 4, 11, 11),
            Sample::new(19, 6, 14, 14),
        ),
    ] {
        prepare(None, [Sample::new(10, 5, 10, 10), sample, next]);

        let mut pmu = Pmu::open(Tolerance::Strict)?;

        let baseline = pmu.measure(|| {})?;

        assert_eq!((baseline.instructions(), baseline.branches()), (10, 5));

        let refused = pmu.measure(|| {});

        assert!(matches!(refused, Err(MeasureError::Regressed(regressed)) if regressed == field));
        assert!(pmu.is_open());

        let counts = pmu.measure(|| {})?;

        assert_eq!((counts.instructions(), counts.branches()), (7, 2));
    }

    Ok(())
}

#[test]
fn test_measure_rejects_zero_elapsed_time_and_zero_instructions_independently() -> Outcome {
    prepare(
        None,
        [
            Sample::new(1, 0, 0, 0),
            Sample::new(1, 0, 1, 1),
            Sample::new(2, 0, 2, 2),
        ],
    );
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let refused = pmu.measure(|| {});

    assert!(matches!(refused, Err(MeasureError::EmptyInterval)));

    let refused = pmu.measure(|| {});

    assert!(matches!(refused, Err(MeasureError::NoInstructions)));

    let counts = pmu.measure(|| {})?;

    assert_eq!((counts.instructions(), counts.branches()), (1, 0));

    Ok(())
}

#[test]
fn test_measure_refuses_partial_scheduling_even_with_maximum_tolerance() -> Outcome {
    prepare(None, [Sample::new(90, 8, 5, 4)]);
    let mut pmu = Pmu::open(Tolerance::Relaxed {
        instructions: u64::MAX,
        branches: u64::MAX,
    })?;

    let refused = pmu.measure(|| {});

    assert!(matches!(
        refused,
        Err(MeasureError::Scheduling { enabled, running })
            if enabled == Duration::from_nanos(5) && running == Duration::from_nanos(4)
    ));

    Ok(())
}

#[test]
fn test_measure_uses_the_rejected_window_as_the_next_baseline() -> Outcome {
    for running in [0, 4, 6] {
        prepare(
            None,
            [
                Sample::new(11, 3, 9, 9),
                Sample::new(80, 19, 14, 9 + running),
                Sample::new(97, 23, 19, 14 + running),
            ],
        );
        let mut pmu = Pmu::open(Tolerance::Strict)?;

        let first = pmu.measure(|| {})?;

        assert_eq!((first.instructions(), first.branches()), (11, 3));

        let refused = pmu.measure(|| {});

        assert!(matches!(
            refused,
            Err(MeasureError::Scheduling { enabled, running: actual })
                if enabled == Duration::from_nanos(5) && actual == Duration::from_nanos(running)
        ));
        assert!(pmu.is_open());

        let last = pmu.measure(|| {})?;

        assert_eq!((last.instructions(), last.branches()), (17, 4));
    }

    Ok(())
}

#[test]
fn test_measure_calls_a_consuming_operation_once_between_enable_and_disable() -> Outcome {
    prepare(None, [Sample::new(91, 13, 3, 3)]);
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let payload = String::from("once");
    let mut received = None;

    let counts = pmu.measure(|| {
        assert!(is_enabled());
        received = Some(payload);
    })?;

    assert_eq!(received.as_deref(), Some("once"));
    assert_eq!((counts.instructions(), counts.branches()), (91, 13));
    assert!(!is_enabled());
    assert_eq!(
        steps(),
        [
            Step::Open,
            Step::Instructions,
            Step::Branches,
            Step::Enable,
            Step::Disable,
            Step::Read,
        ]
    );

    Ok(())
}

proptest! {
    #[test]
    fn test_measure_recovers_each_increment_from_a_nonzero_baseline(
        instructions in 1..=u64::MAX / 2,
        branches in 0..=u64::MAX / 2,
        ticks in 1..=u64::MAX / 2,
        instruction_delta in 1..=u64::MAX / 2,
        branch_delta in 0..=u64::MAX / 2,
        elapsed_nanos in 1..=u64::MAX / 2,
    ) {
        prepare(None, [
            Sample::new(instructions, branches, ticks, ticks),
            Sample::new(
                instructions + instruction_delta,
                branches + branch_delta,
                ticks + elapsed_nanos,
                ticks + elapsed_nanos,
            ),
        ]);
        let mut pmu = Pmu::open(Tolerance::Strict)
            .map_err(|cause| TestCaseError::fail(cause.to_string()))?;

        let initial = pmu.measure(|| {}).map_err(|cause| TestCaseError::fail(cause.to_string()))?;

        prop_assert_eq!((initial.instructions(), initial.branches()), (instructions, branches));

        let counts = pmu.measure(|| {}).map_err(|cause| TestCaseError::fail(cause.to_string()))?;

        prop_assert_eq!((counts.instructions(), counts.branches()), (instruction_delta, branch_delta));
    }
}

// ============================================================================
// Pmu::within_tolerance
// ============================================================================

#[test]
fn test_within_tolerance_requires_exact_counts_in_strict_and_zero_delta_modes() -> Outcome {
    for tolerance in [
        Tolerance::Strict,
        Tolerance::Relaxed {
            instructions: 0,
            branches: 0,
        },
    ] {
        prepare(
            None,
            [
                Sample::new(100, 40, 1, 1),
                Sample::new(201, 80, 2, 2),
                Sample::new(301, 121, 3, 3),
                Sample::new(401, 161, 4, 4),
            ],
        );
        let mut pmu = Pmu::open(tolerance)?;

        let baseline = pmu.measure(|| {})?;
        let more_instructions = pmu.measure(|| {})?;
        let more_branches = pmu.measure(|| {})?;
        let equal = pmu.measure(|| {})?;

        assert!(!pmu.within_tolerance(baseline, more_instructions));
        assert!(!pmu.within_tolerance(more_branches, baseline));
        assert!(pmu.within_tolerance(baseline, equal));
    }

    Ok(())
}

#[test]
fn test_within_tolerance_keeps_the_original_readings_of_both_scans() -> Outcome {
    for (instructions, branches) in [(4_156, 525), (3_131, 525)] {
        prepare(
            None,
            [
                Sample::new(instructions, branches, 1, 1),
                Sample::new(2 * instructions + 1, 2 * branches + 1, 2, 2),
            ],
        );
        let mut pmu = Pmu::open(Tolerance::Relaxed {
            instructions: 1,
            branches: 1,
        })?;

        let baseline = pmu.measure(|| {})?;
        let shifted = pmu.measure(|| {})?;

        assert_ne!(baseline, shifted);
        assert!(pmu.within_tolerance(baseline, shifted));
        assert!(pmu.within_tolerance(shifted, baseline));

        assert_eq!(baseline.instructions(), instructions);
        assert_eq!(baseline.branches(), branches);
        assert_eq!(shifted.instructions(), instructions + 1);
        assert_eq!(shifted.branches(), branches + 1);

        drop(pmu);

        prepare(None, []);
        let strict = Pmu::open(Tolerance::Strict)?;

        assert!(!strict.within_tolerance(baseline, shifted));
        assert_eq!(steps(), [Step::Open, Step::Instructions, Step::Branches]);
    }

    Ok(())
}

#[test]
fn test_within_tolerance_applies_independent_inclusive_limits() -> Outcome {
    for (instructions, branches, fits) in [
        (103, 40, false),
        (100, 46, false),
        (103, 46, false),
        (98, 45, true),
        (102, 35, true),
        (101, 44, true),
        (100, 40, true),
    ] {
        prepare(
            None,
            [
                Sample::new(100, 40, 1, 1),
                Sample::new(100 + instructions, 40 + branches, 2, 2),
            ],
        );
        let mut pmu = Pmu::open(Tolerance::Relaxed {
            instructions: 2,
            branches: 5,
        })?;

        let first = pmu.measure(|| {})?;
        let second = pmu.measure(|| {})?;

        assert_eq!(pmu.within_tolerance(first, second), fits);
        assert_eq!(pmu.within_tolerance(second, first), fits);
    }

    Ok(())
}

#[test]
fn test_within_tolerance_handles_the_full_unsigned_branch_range() -> Outcome {
    for (instructions, branches, fits) in [
        (u64::MAX - 3, u64::MAX, false),
        (u64::MAX - 2, u64::MAX - 1, false),
        (u64::MAX - 2, u64::MAX, true),
    ] {
        prepare(
            None,
            [
                Sample::new(1, 0, 1, 1),
                Sample::new(u64::MAX, u64::MAX, 2, 2),
            ],
        );
        let mut pmu = Pmu::open(Tolerance::Relaxed {
            instructions,
            branches,
        })?;

        let small = pmu.measure(|| {})?;
        let large = pmu.measure(|| {})?;

        assert_eq!(pmu.within_tolerance(small, large), fits);
        assert_eq!(pmu.within_tolerance(large, small), fits);
    }

    Ok(())
}

proptest! {
    #[test]
    fn test_within_tolerance_accepts_exactly_the_generated_rectangle(
        instructions in 1_u64..=u32::MAX as u64,
        branches in 0_u64..=u32::MAX as u64,
        instruction_delta in 0_u64..=32,
        branch_delta in 0_u64..=32,
        instruction_limit in 0_u64..=32,
        branch_limit in 0_u64..=32,
    ) {
        prepare(None, [
            Sample::new(instructions, branches + branch_delta, 1, 1),
            Sample::new(2 * instructions + instruction_delta, 2 * branches + branch_delta, 2, 2),
        ]);
        let mut pmu = Pmu::open(Tolerance::Relaxed {
            instructions: instruction_limit,
            branches: branch_limit,
        }).map_err(|cause| TestCaseError::fail(cause.to_string()))?;

        let left = pmu.measure(|| {}).map_err(|cause| TestCaseError::fail(cause.to_string()))?;
        let right = pmu.measure(|| {}).map_err(|cause| TestCaseError::fail(cause.to_string()))?;

        let fits = instruction_delta <= instruction_limit && branch_delta <= branch_limit;

        prop_assert_eq!(pmu.within_tolerance(left, right), fits);
        prop_assert_eq!(pmu.within_tolerance(right, left), fits);
    }
}
