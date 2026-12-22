// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::error::Error;
use std::io;
use std::time::Duration;

use crate::{Field, MeasureError, OpenError};

// ============================================================================
// OpenError
// ============================================================================

#[test]
fn test_open_error_names_the_event_and_cause_once() {
    for (error, message) in [
        (
            OpenError::Group(io::Error::other("denied")),
            "the counter group could not be opened: denied",
        ),
        (
            OpenError::Instructions(io::Error::other("denied")),
            "the instruction counter could not be opened: denied",
        ),
        (
            OpenError::Branches(io::Error::other("denied")),
            "the branch counter could not be opened: denied",
        ),
    ] {
        assert_eq!(error.to_string(), message);
        assert!(error.source().is_none());
    }
}

// ============================================================================
// MeasureError
// ============================================================================

#[test]
fn test_measure_error_reports_the_cause_and_whether_the_operation_ran() {
    for (error, ran, message) in [
        (MeasureError::Closed, false, "the counter group is closed"),
        (
            MeasureError::Enable(io::Error::other("denied")),
            false,
            "the counters could not be enabled: denied",
        ),
        (
            MeasureError::Disable(io::Error::other("denied")),
            true,
            "the counters could not be disabled: denied",
        ),
        (
            MeasureError::Read(io::Error::other("denied")),
            true,
            "the counters could not be read: denied",
        ),
        (
            MeasureError::Missing(Field::Enabled),
            true,
            "the group omitted enabled time",
        ),
        (
            MeasureError::Missing(Field::Running),
            true,
            "the group omitted running time",
        ),
        (
            MeasureError::Regressed(Field::Instructions),
            true,
            "retired instructions decreased between readings",
        ),
        (
            MeasureError::Regressed(Field::Branches),
            true,
            "retired branches decreased between readings",
        ),
        (
            MeasureError::EmptyInterval,
            true,
            "the enabled interval was empty",
        ),
        (
            MeasureError::Scheduling {
                enabled: Duration::from_millis(7),
                running: Duration::from_millis(3),
            },
            true,
            "the group ran for 3ms while enabled for 7ms",
        ),
        (
            MeasureError::NoInstructions,
            true,
            "the group counted no instructions",
        ),
    ] {
        assert_eq!(error.operation_ran(), ran);
        assert_eq!(error.to_string(), message);
        assert!(error.source().is_none());
    }
}
