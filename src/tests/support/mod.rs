// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::error::Error;
use std::io;
use std::time::Duration;

use perf_event::events::Hardware;

pub(crate) type Outcome<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Open,
    Instructions,
    Branches,
    Enable,
    Disable,
    Read,
}

#[derive(Clone, Copy)]
pub(crate) struct Sample {
    instructions: Option<u64>,
    branches: Option<u64>,
    enabled: Option<u64>,
    running: Option<u64>,
}

impl Sample {
    pub(crate) fn new(instructions: u64, branches: u64, enabled: u64, running: u64) -> Self {
        Self::fields(
            Some(instructions),
            Some(branches),
            Some(enabled),
            Some(running),
        )
    }

    pub(crate) fn fields(
        instructions: Option<u64>,
        branches: Option<u64>,
        enabled: Option<u64>,
        running: Option<u64>,
    ) -> Self {
        Self {
            instructions,
            branches,
            enabled,
            running,
        }
    }

    pub(crate) fn get(&self, counter: &Counter) -> Option<Entry> {
        match counter {
            Counter::Instructions => self.instructions.map(Entry),
            Counter::Branches => self.branches.map(Entry),
        }
    }

    pub(crate) fn time_enabled(&self) -> Option<Duration> {
        self.enabled.map(Duration::from_nanos)
    }

    pub(crate) fn time_running(&self) -> Option<Duration> {
        self.running.map(Duration::from_nanos)
    }
}

pub(crate) struct Entry(u64);

impl Entry {
    pub(crate) fn value(&self) -> u64 {
        self.0
    }
}

pub(crate) struct Builder(Hardware);

impl Builder {
    pub(crate) fn new(event: Hardware) -> Self {
        Self(event)
    }
}

pub(crate) enum Counter {
    Instructions,
    Branches,
}

thread_local! {
    static FAILURE: Cell<Option<Step>> = const { Cell::new(None) };
    static SAMPLES: RefCell<VecDeque<Sample>> = const { RefCell::new(VecDeque::new()) };
    static STEPS: RefCell<Vec<Step>> = const { RefCell::new(Vec::new()) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static ENABLED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn prepare(failure: Option<Step>, samples: impl IntoIterator<Item = Sample>) {
    assert!(!OPEN.get());
    FAILURE.set(failure);
    SAMPLES.set(samples.into_iter().collect());
    STEPS.set(Vec::new());
}

pub(crate) fn steps() -> Vec<Step> {
    STEPS.with_borrow(Clone::clone)
}

pub(crate) fn is_enabled() -> bool {
    ENABLED.get()
}

pub(crate) fn is_open() -> bool {
    OPEN.get()
}

fn visit(step: Step) -> io::Result<()> {
    STEPS.with_borrow_mut(|steps| steps.push(step));

    if FAILURE.get() == Some(step) {
        return Err(io::Error::from_raw_os_error(13));
    }

    Ok(())
}

pub(crate) struct Group;

impl Drop for Group {
    fn drop(&mut self) {
        assert!(OPEN.replace(false));
        ENABLED.set(false);
    }
}

impl Group {
    pub(crate) fn new() -> io::Result<Self> {
        visit(Step::Open)?;
        assert!(!OPEN.replace(true));

        Ok(Self)
    }

    pub(crate) fn add(&mut self, builder: &Builder) -> io::Result<Counter> {
        if builder.0 == Hardware::INSTRUCTIONS {
            visit(Step::Instructions)?;

            return Ok(Counter::Instructions);
        }

        assert!(builder.0 == Hardware::BRANCH_INSTRUCTIONS);
        visit(Step::Branches)?;

        Ok(Counter::Branches)
    }

    pub(crate) fn enable(&mut self) -> io::Result<()> {
        visit(Step::Enable)?;
        assert!(!ENABLED.replace(true));

        Ok(())
    }

    pub(crate) fn disable(&mut self) -> io::Result<()> {
        visit(Step::Disable)?;
        assert!(ENABLED.replace(false));

        Ok(())
    }

    pub(crate) fn read(&mut self) -> io::Result<Sample> {
        assert!(!ENABLED.get());
        visit(Step::Read)?;

        SAMPLES
            .with_borrow_mut(VecDeque::pop_front)
            .ok_or_else(|| io::Error::other("missing fixture"))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use perf_event::events::Hardware;

    use super::{
        Builder, Group, Outcome, Sample, Step, is_enabled, is_open, prepare, steps, visit,
    };

    // ============================================================================
    // Sample
    // ============================================================================

    #[test]
    fn test_sample_preserves_each_field_and_queue_order() -> Outcome {
        prepare(
            None,
            [Sample::new(101, 7, 11, 8), Sample::new(111, 9, 15, 12)],
        );

        let mut group = Group::new()?;
        let instructions = group.add(&Builder::new(Hardware::INSTRUCTIONS))?;
        let branches = group.add(&Builder::new(Hardware::BRANCH_INSTRUCTIONS))?;

        let first = group.read()?;

        assert_eq!(
            first.get(&instructions).map(|entry| entry.value()),
            Some(101)
        );
        assert_eq!(first.get(&branches).map(|entry| entry.value()), Some(7));
        assert_eq!(first.time_enabled(), Some(Duration::from_nanos(11)));
        assert_eq!(first.time_running(), Some(Duration::from_nanos(8)));

        let next = group.read()?;

        assert_eq!(
            next.get(&instructions).map(|entry| entry.value()),
            Some(111)
        );
        assert_eq!(next.get(&branches).map(|entry| entry.value()), Some(9));
        assert_eq!(next.time_enabled(), Some(Duration::from_nanos(15)));
        assert_eq!(next.time_running(), Some(Duration::from_nanos(12)));

        Ok(())
    }

    // ============================================================================
    // visit
    // ============================================================================

    #[test]
    fn test_visit_refuses_only_the_selected_step() -> Outcome {
        prepare(Some(Step::Branches), []);

        visit(Step::Instructions)?;

        let refused = visit(Step::Branches);

        assert!(matches!(refused, Err(cause) if cause.raw_os_error() == Some(13)));
        assert_eq!(steps(), [Step::Instructions, Step::Branches]);

        Ok(())
    }

    // ============================================================================
    // Group
    // ============================================================================

    #[test]
    fn test_group_records_enable_disable_and_drop() -> Outcome {
        prepare(None, []);

        let mut group = Group::new()?;

        assert!(is_open());
        assert!(!is_enabled());

        group.enable()?;

        assert!(is_enabled());

        group.disable()?;

        assert!(!is_enabled());

        group.enable()?;

        drop(group);

        assert!(!is_open());
        assert!(!is_enabled());
        assert_eq!(
            steps(),
            [Step::Open, Step::Enable, Step::Disable, Step::Enable]
        );

        Ok(())
    }
}
