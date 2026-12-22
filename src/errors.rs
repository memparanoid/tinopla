// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::error::Error;
use std::fmt;
use std::io;
use std::time::Duration;

/// Failure to open the group or one of its hardware events.
#[derive(Debug)]
pub enum OpenError {
    /// The kernel refused the group leader.
    Group(io::Error),
    /// The instruction counter could not join the group.
    Instructions(io::Error),
    /// The branch counter could not join the group.
    Branches(io::Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Group(cause) => write!(f, "the counter group could not be opened: {cause}"),
            Self::Instructions(cause) => {
                write!(f, "the instruction counter could not be opened: {cause}")
            }
            Self::Branches(cause) => write!(f, "the branch counter could not be opened: {cause}"),
        }
    }
}

impl Error for OpenError {}

/// A field of the cumulative reading from Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Retired instruction count.
    Instructions,
    /// Retired branch count.
    Branches,
    /// Time the group was enabled.
    Enabled,
    /// Time the group was scheduled.
    Running,
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Instructions => "retired instructions",
            Self::Branches => "retired branches",
            Self::Enabled => "enabled time",
            Self::Running => "running time",
        })
    }
}

/// A measurement that produced no usable counts.
#[derive(Debug)]
pub enum MeasureError {
    /// An earlier failure or panic closed this handle.
    Closed,
    /// The group failed to start.
    Enable(io::Error),
    /// The operation returned but the group failed to stop.
    Disable(io::Error),
    /// The kernel failed to return the stopped group's reading.
    Read(io::Error),
    /// The reading omitted a required field.
    Missing(Field),
    /// A cumulative value decreased.
    Regressed(Field),
    /// The kernel recorded no enabled time.
    EmptyInterval,
    /// The group reported unequal enabled and running times.
    Scheduling {
        /// Time the counters were enabled.
        enabled: Duration,
        /// Time the counters were scheduled.
        running: Duration,
    },
    /// The instruction count did not advance.
    NoInstructions,
}

impl MeasureError {
    /// Whether the operation ran before this error was reported.
    pub fn operation_ran(&self) -> bool {
        match self {
            Self::Closed | Self::Enable(_) => false,
            Self::Disable(_)
            | Self::Read(_)
            | Self::Missing(_)
            | Self::Regressed(_)
            | Self::EmptyInterval
            | Self::Scheduling { .. }
            | Self::NoInstructions => true,
        }
    }
}

impl fmt::Display for MeasureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("the counter group is closed"),
            Self::Enable(cause) => write!(f, "the counters could not be enabled: {cause}"),
            Self::Disable(cause) => write!(f, "the counters could not be disabled: {cause}"),
            Self::Read(cause) => write!(f, "the counters could not be read: {cause}"),
            Self::Missing(field) => write!(f, "the group omitted {field}"),
            Self::Regressed(field) => write!(f, "{field} decreased between readings"),
            Self::EmptyInterval => f.write_str("the enabled interval was empty"),
            Self::Scheduling { enabled, running } => {
                write!(
                    f,
                    "the group ran for {running:?} while enabled for {enabled:?}"
                )
            }
            Self::NoInstructions => f.write_str("the group counted no instructions"),
        }
    }
}

impl Error for MeasureError {}
