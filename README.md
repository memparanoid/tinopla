<p align="left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/tinopla-hourglass-dark.svg">
    <img src="assets/tinopla-hourglass-light.svg" alt="Tinopla" width="320">
  </picture>
</p>

## Fast, hardware-assisted constant-time regression checks for everyday testing.

## Usage

Add Tinopla to your `Cargo.toml` as a Linux-only development dependency.

```toml
[target.'cfg(target_os = "linux")'.dev-dependencies]
tinopla = "0.0.0-rc.0"
```

In `tests/lib.rs`, apply the same condition to the module that imports
Tinopla. This keeps the rest of your tests available on every platform.

```rust,ignore
#[cfg(target_os = "linux")]
mod constant_time;
```

The following example for `tests/constant_time/mod.rs` illustrates the
proposed API. The published preview does not yet expose `Pmu`. Open the
CPU's performance monitoring unit (PMU) once per test thread and prepare
the input before calling `measure`.

```rust,ignore
use std::error::Error;
use std::hint::black_box;

use tinopla::Pmu;

type Outcome = Result<(), Box<dyn Error>>;

#[test]
fn test_measure_sort() -> Outcome {
    let mut pmu = Pmu::open()?;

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

## Reading the counters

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

## Platform support

Tinopla depends on `perf-event2` only on Linux. On other targets the crate
compiles with an empty API.

Hardware checks require access to both events. A virtual machine may expose
neither, and the host's permissions can restrict access even on bare metal.
Treat an unavailable counter as a missing measurement.

## Maintenance

Tinopla is meant to stay small. Once the API settles, releases may be
months apart. We maintain the crate between releases, respond to issues
and run CI on pull requests and pushes to `main`.

## License

Available under the [MIT License](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
