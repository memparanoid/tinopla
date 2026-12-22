<p align="left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/tinopla-hourglass-dark.svg">
    <img src="assets/tinopla-hourglass-light.svg" alt="Tinopla" width="320">
  </picture>
</p>

## Fast, hardware-assisted constant-time regression checks for everyday testing.

## Usage

Add Tinopla as a Linux-only development dependency.

```toml
[target.'cfg(target_os = "linux")'.dev-dependencies]
tinopla = "0.0.0-rc.1"
```

In `tests/constant_time.rs`, gate the file on Linux and open the CPU's
performance monitoring unit (PMU) once per test thread. Prepare the input
before calling `measure`.

```rust,ignore
#![cfg(target_os = "linux")]

use std::error::Error;
use std::hint::black_box;

use tinopla::{Pmu, Tolerance};

type Outcome = Result<(), Box<dyn Error>>;

#[test]
fn test_measure_sort() -> Outcome {
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let mut numbers = [8, 3, 5, 1];

    let counts = pmu.measure(|| {
        black_box(&mut numbers).sort_unstable();
    })?;

    assert_eq!(numbers, [1, 3, 5, 8]);

    println!("Instructions: {}", counts.instructions());
    println!("Branches: {}", counts.branches());

    Ok(())
}
```

## Comparing two measurements

`Tolerance::Strict` requires both counts to match exactly. With
`Tolerance::Relaxed`, each counter has its own inclusive limit on the
absolute difference. The caller chooses both limits.

```rust,ignore
let mut pmu = Pmu::open(Tolerance::Relaxed {
    instructions: 1,
    branches: 1,
})?;

let first = pmu.measure(|| work())?;
let second = pmu.measure(|| work())?;

assert!(pmu.within_tolerance(first, second));
```

In this example a difference of one instruction and one branch fits.
Two extra instructions exceed the limit even when the branch counts match.
The limits apply only to `within_tolerance`. Raw counts, exact equality
and measurement errors remain unchanged. A tolerance can hide a repeatable
difference, so inspect the counts before choosing one for a workload.

## Reading the counters

Each call reports its own interval. Counts include the user-space work at
the measurement boundaries. The operation runs synchronously on the thread
that opened the group. Work delegated to another thread falls outside it.

| Event | What it counts |
|---|---|
| Retired instructions | Instructions the CPU completed and committed |
| Retired branches | Branch instructions the CPU completed |

Two calls can return the same value and do different amounts of work.
For example, a byte comparison that stops at the first mismatch can return
`false` after inspecting one byte or after inspecting the entire buffer.
A functional test sees the same answer in both cases.

A repeatable difference in counts is a reason to investigate. Equal counts
can still hide different memory accesses, execution paths or timings.
They cannot prove that an operation runs in constant time.

## Errors and reuse

`measure` never retries the operation. On failure, `error.operation_ran()`
tells you whether it ran. Check `pmu.is_open()` before measuring again.

| Event | Operation ran | Handle |
|---|---|---|
| Closed handle or enable failure | No | Closed |
| Disable failure, failed read or missing field | Yes | Closed |
| Empty interval, unequal scheduling times, decreasing counter or no instructions | Yes | Reusable with a fresh baseline |

A panic in the operation unwinds through the caller and closes the group.
An unavailable PMU makes `Pmu::open` return an error.

## Platform support

Tinopla depends on `perf-event2` only on Linux. On other targets the crate
compiles with an empty API.

Hardware checks require access to both events. A virtual machine may expose
neither, and the host's permissions can restrict access even on bare metal.
Treat an unavailable counter as a missing measurement.

Hardware integration tests run separately from the deterministic suite.
They require a Linux host with access to both events.

```sh
cargo nextest run --locked --release --test lib --run-ignored only --test-threads 1 --no-tests fail
```

## Maintenance

Tinopla is meant to stay small. Once the API settles, releases may be
months apart. We maintain the crate between releases, respond to issues
and run CI on pull requests and pushes to `main`.

## License

Available under the [MIT License](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
