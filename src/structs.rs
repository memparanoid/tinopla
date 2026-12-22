// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

use perf_event::events::Hardware;

#[cfg(not(test))]
use perf_event::{Builder, Counter, Group};

use crate::enums::Tolerance;
use crate::errors::{Field, MeasureError, OpenError};

#[cfg(test)]
use crate::tests::support::{Builder, Counter, Group};

/// Unscaled counts for one interval during which both counters ran continuously.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    instructions: u64,
    branches: u64,
}

// Accessors
impl Counts {
    /// Retired user-space instructions, including measurement overhead.
    pub fn instructions(&self) -> u64 {
        self.instructions
    }

    /// Retired user-space branches, including measurement overhead.
    pub fn branches(&self) -> u64 {
        self.branches
    }
}

#[derive(Default)]
struct Reading {
    instructions: u64,
    branches: u64,
    enabled: Duration,
    running: Duration,
}

impl Reading {
    fn since(&self, previous: &Self) -> Result<Counts, MeasureError> {
        let enabled = self
            .enabled
            .checked_sub(previous.enabled)
            .ok_or(MeasureError::Regressed(Field::Enabled))?;
        let running = self
            .running
            .checked_sub(previous.running)
            .ok_or(MeasureError::Regressed(Field::Running))?;

        if enabled.is_zero() {
            return Err(MeasureError::EmptyInterval);
        }

        if running != enabled {
            return Err(MeasureError::Scheduling { enabled, running });
        }

        let instructions = self
            .instructions
            .checked_sub(previous.instructions)
            .ok_or(MeasureError::Regressed(Field::Instructions))?;
        let branches = self
            .branches
            .checked_sub(previous.branches)
            .ok_or(MeasureError::Regressed(Field::Branches))?;

        if instructions == 0 {
            return Err(MeasureError::NoInstructions);
        }

        Ok(Counts {
            instructions,
            branches,
        })
    }
}

struct Session {
    group: Group,
    instructions: Counter,
    branches: Counter,
    previous: Reading,
}

impl Session {
    fn read(&mut self) -> Result<Reading, MeasureError> {
        let data = self.group.read().map_err(MeasureError::Read)?;
        let instructions = data
            .get(&self.instructions)
            .ok_or(MeasureError::Missing(Field::Instructions))?;
        let branches = data
            .get(&self.branches)
            .ok_or(MeasureError::Missing(Field::Branches))?;
        let enabled = data
            .time_enabled()
            .ok_or(MeasureError::Missing(Field::Enabled))?;
        let running = data
            .time_running()
            .ok_or(MeasureError::Missing(Field::Running))?;

        Ok(Reading {
            instructions: instructions.value(),
            branches: branches.value(),
            enabled,
            running,
        })
    }
}

/// A counter group bound to the thread that opened it.
///
/// ```no_run
/// use std::hint::black_box;
///
/// use tinopla::{Pmu, Tolerance};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut pmu = Pmu::open(Tolerance::Strict)?;
///
/// let mut numbers = [8, 3, 5, 1];
///
/// let counts = pmu.measure(|| black_box(&mut numbers).sort_unstable())?;
///
/// assert_eq!(numbers, [1, 3, 5, 8]);
///
/// println!("{} instructions, {} branches", counts.instructions(), counts.branches());
///
/// # Ok(())
/// # }
/// ```
///
/// ```compile_fail,E0277
/// fn require_send<T: Send>() {}
/// require_send::<tinopla::Pmu>();
/// ```
///
/// ```compile_fail,E0277
/// fn require_sync<T: Sync>() {}
/// require_sync::<tinopla::Pmu>();
/// ```
pub struct Pmu {
    session: Option<Session>,
    tolerance: Tolerance,
    thread: PhantomData<Rc<()>>,
}

// Accessors
impl Pmu {
    /// Whether this handle still owns a counter group.
    pub fn is_open(&self) -> bool {
        self.session.is_some()
    }
}

impl Pmu {
    /// Opens both hardware events disabled on the calling thread.
    /// The tolerance applies only to [`Self::within_tolerance`].
    pub fn open(tolerance: Tolerance) -> Result<Self, OpenError> {
        let mut group = Group::new().map_err(OpenError::Group)?;

        let instructions = group
            .add(&Builder::new(Hardware::INSTRUCTIONS))
            .map_err(OpenError::Instructions)?;
        let branches = group
            .add(&Builder::new(Hardware::BRANCH_INSTRUCTIONS))
            .map_err(OpenError::Branches)?;

        let session = Session {
            group,
            instructions,
            branches,
            previous: Reading::default(),
        };

        Ok(Self {
            session: Some(session),
            tolerance,
            thread: PhantomData,
        })
    }

    /// Runs the operation once if enabling succeeds and reports the counts for that interval.
    /// An I/O error, missing field or unwinding panic closes the group.
    pub fn measure(&mut self, operation: impl FnOnce()) -> Result<Counts, MeasureError> {
        let mut session = self.session.take().ok_or(MeasureError::Closed)?;

        session.group.enable().map_err(MeasureError::Enable)?;
        operation();
        session.group.disable().map_err(MeasureError::Disable)?;

        let current = session.read()?;
        let measurement_attempt = current.since(&session.previous);

        // A complete rejected reading still ends the interval. Keeping the old
        // baseline would charge that work to the next operation.
        session.previous = current;
        self.session = Some(session);

        measurement_attempt
    }

    /// Whether both counts agree within this handle's limits, in either order.
    /// Comparing values leaves the hardware counters and the measurement baseline untouched.
    pub fn within_tolerance(&self, left: Counts, right: Counts) -> bool {
        match self.tolerance {
            Tolerance::Strict => left == right,
            Tolerance::Relaxed {
                instructions,
                branches,
            } => {
                left.instructions.abs_diff(right.instructions) <= instructions
                    && left.branches.abs_diff(right.branches) <= branches
            }
        }
    }
}
