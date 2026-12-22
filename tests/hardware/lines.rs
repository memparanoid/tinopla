// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use tinopla::{Pmu, Tolerance};

use crate::support::Outcome;

use super::support::{frequencies, observe, place_newline, scan_entire_line, stop_at_newline};

#[cfg(target_arch = "x86_64")]
use super::support::scan_entire_line_asm;

const LINE_BYTES: usize = 512;
const HALF: usize = LINE_BYTES / 2;
const FILL: [u8; 4] = [0, b'a', b'\r', 0xff];
/// Four fill values, 256 pairs of positions and four observations per pair.
const EXPECTED_READINGS: usize = 4_096;

/// Each implementation scans the same unchanged line 65,536 times.
#[cfg(target_arch = "x86_64")]
const EXPECTED_FIXED_READINGS: usize = 65_536;

/// Repeated scans of identical bytes on the Ryzen 7 8745HS varied by one event per counter.
const ONE_EVENT_PER_COUNTER: Tolerance = Tolerance::Relaxed {
    instructions: 1,
    branches: 1,
};

// ============================================================================
// Pmu::measure
// ============================================================================

#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_scan_entire_line_with_an_unchanged_input() -> Outcome {
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let mut line = [0; LINE_BYTES];
    place_newline(&mut line, b'a', 31).ok_or("missing marker")?;

    let mut readings = Vec::with_capacity(EXPECTED_READINGS);

    for _ in 0..EXPECTED_READINGS {
        let (found, counts) = observe(&mut pmu, scan_entire_line, &line)?;

        assert!(found);

        readings.push((counts.instructions(), counts.branches()));
    }

    assert_eq!(readings.len(), EXPECTED_READINGS);

    println!("unchanged input: {:?}", frequencies(readings));

    Ok(())
}

#[cfg(target_arch = "x86_64")]
#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_measure_records_rust_and_asm_on_the_same_unchanged_line() -> Outcome {
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let mut line = [0; LINE_BYTES];
    place_newline(&mut line, b'a', 31).ok_or("missing marker")?;

    let mut rust = Vec::with_capacity(EXPECTED_FIXED_READINGS);
    let mut assembly = Vec::with_capacity(EXPECTED_FIXED_READINGS);

    for _ in 0..EXPECTED_FIXED_READINGS {
        for (scan, readings) in [
            (scan_entire_line as fn(&[u8]) -> bool, &mut rust),
            (scan_entire_line_asm, &mut assembly),
        ] {
            let (found, counts) = observe(&mut pmu, scan, &line)?;

            assert!(found);

            readings.push((counts.instructions(), counts.branches()));
        }
    }

    assert_eq!(rust.len(), EXPECTED_FIXED_READINGS);
    assert_eq!(assembly.len(), EXPECTED_FIXED_READINGS);

    println!("Rust fixed: {:?}", frequencies(rust));
    println!("ASM fixed: {:?}", frequencies(assembly));

    Ok(())
}

#[cfg(target_arch = "x86_64")]
#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_measure_records_asm_when_the_marker_moves_in_both_orders() -> Outcome {
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let mut line = [0; LINE_BYTES];

    let mut readings = Vec::with_capacity(EXPECTED_READINGS);

    for fill in FILL {
        for early in 0..HALF {
            let late = early + HALF;

            for position in [early, late, late, early] {
                place_newline(&mut line, fill, position).ok_or("missing marker")?;

                let (found, counts) = observe(&mut pmu, scan_entire_line_asm, &line)?;

                assert!(found);

                readings.push((counts.instructions(), counts.branches()));
            }
        }
    }

    assert_eq!(readings.len(), EXPECTED_READINGS);

    println!("ASM moving: {:?}", frequencies(readings));

    Ok(())
}

#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_stop_at_newline_retires_more_work_for_the_later_marker_in_both_orders() -> Outcome {
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let mut line = [0; LINE_BYTES];

    for fill in FILL {
        for position in 0..HALF {
            place_newline(&mut line, fill, position).ok_or("missing early marker")?;

            let (found, early) = observe(&mut pmu, stop_at_newline, &line)?;

            assert!(found);

            place_newline(&mut line, fill, position + HALF).ok_or("missing late marker")?;

            let (found, late) = observe(&mut pmu, stop_at_newline, &line)?;

            assert!(found);
            assert!(
                late.instructions() > early.instructions(),
                "{fill} {position} {early:?} {late:?}"
            );
            assert!(
                late.branches() > early.branches(),
                "{fill} {position} {early:?} {late:?}"
            );

            let (found, late) = observe(&mut pmu, stop_at_newline, &line)?;

            assert!(found);

            place_newline(&mut line, fill, position).ok_or("missing early marker")?;

            let (found, early) = observe(&mut pmu, stop_at_newline, &line)?;

            assert!(found);
            assert!(
                early.instructions() < late.instructions(),
                "{fill} {position} {late:?} {early:?}"
            );
            assert!(
                early.branches() < late.branches(),
                "{fill} {position} {late:?} {early:?}"
            );
        }
    }

    Ok(())
}

// ============================================================================
// Pmu::within_tolerance
// ============================================================================

#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_scan_entire_line_stays_within_tolerance_in_both_orders() -> Outcome {
    let mut pmu = Pmu::open(ONE_EVENT_PER_COUNTER)?;

    let mut line = [0; LINE_BYTES];

    for fill in FILL {
        for position in 0..HALF {
            place_newline(&mut line, fill, position).ok_or("missing early marker")?;

            let (found, early) = observe(&mut pmu, scan_entire_line, &line)?;

            assert!(found);

            place_newline(&mut line, fill, position + HALF).ok_or("missing late marker")?;

            let (found, late) = observe(&mut pmu, scan_entire_line, &line)?;

            assert!(found);
            assert!(
                pmu.within_tolerance(early, late),
                "{fill} {position} forward {early:?} {late:?}"
            );

            let (found, late) = observe(&mut pmu, scan_entire_line, &line)?;

            assert!(found);

            place_newline(&mut line, fill, position).ok_or("missing early marker")?;

            let (found, early) = observe(&mut pmu, scan_entire_line, &line)?;

            assert!(found);
            assert!(
                pmu.within_tolerance(late, early),
                "{fill} {position} reverse {late:?} {early:?}"
            );
        }
    }

    Ok(())
}

#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_one_event_per_counter_distinguishes_full_scans_from_early_exits() -> Outcome {
    let mut pmu = Pmu::open(ONE_EVENT_PER_COUNTER)?;

    let mut line = [0; LINE_BYTES];

    for fill in FILL {
        for early in 0..HALF {
            let late = early + HALF;

            for (first, second) in [(early, late), (late, early)] {
                place_newline(&mut line, fill, first).ok_or("missing first marker")?;

                let (found, short_first) = observe(&mut pmu, stop_at_newline, &line)?;

                assert!(found);

                let (found, full_first) = observe(&mut pmu, scan_entire_line, &line)?;

                assert!(found);

                place_newline(&mut line, fill, second).ok_or("missing second marker")?;

                let (found, short_second) = observe(&mut pmu, stop_at_newline, &line)?;

                assert!(found);
                assert!(
                    !pmu.within_tolerance(short_first, short_second),
                    "{fill} {first} {second} {short_first:?} {short_second:?}"
                );

                let (found, full_second) = observe(&mut pmu, scan_entire_line, &line)?;

                assert!(found);
                assert!(
                    pmu.within_tolerance(full_first, full_second),
                    "{fill} {first} {second} {full_first:?} {full_second:?}"
                );
            }
        }
    }

    Ok(())
}
