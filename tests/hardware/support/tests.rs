// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::collections::BTreeMap;

use tinopla::{Pmu, Tolerance};

use crate::hardware::support::{
    frequencies, observe, place_newline, scan_entire_line, stop_at_newline,
};
use crate::support::Outcome;

#[cfg(target_arch = "x86_64")]
use crate::hardware::support::scan_entire_line_asm;

// ============================================================================
// stop_at_newline and scan_entire_line
// ============================================================================

#[test]
fn test_both_scans_recognize_the_same_public_lines() {
    for (line, expected) in [
        (b"".as_slice(), false),
        (b"\r", false),
        (b"\n", true),
        (b"\nabc", true),
        (b"a\nbc", true),
        (b"abc\n", true),
        (b"\0\r\xff", false),
        (b"\0\n\xff", true),
        (b"\n\n", true),
    ] {
        assert_eq!(stop_at_newline(line), expected, "{line:?}");
        assert_eq!(scan_entire_line(line), expected, "{line:?}");
    }
}

// ============================================================================
// scan_entire_line_asm
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[test]
fn test_scan_entire_line_asm_accepts_only_the_newline_byte() {
    assert!(!scan_entire_line_asm(b""));

    for byte in u8::MIN..=u8::MAX {
        assert_eq!(scan_entire_line_asm(&[byte]), byte == b'\n', "{byte}");
    }
}

#[cfg(target_arch = "x86_64")]
#[test]
fn test_scan_entire_line_asm_checks_every_position_between_two_guards() {
    let mut storage = [b'a'; 514];

    for position in 0..storage.len() {
        storage.fill(b'a');

        let marker = storage
            .get_mut(position)
            .expect("Infallible: the loop visits only storage positions");
        *marker = b'\n';

        let line = storage
            .get(1..513)
            .expect("Infallible: storage holds 514 bytes");

        assert_eq!(
            scan_entire_line_asm(line),
            (1..513).contains(&position),
            "{position}"
        );
    }

    assert!(scan_entire_line_asm(b"\n\0\n"));
}

// ============================================================================
// place_newline
// ============================================================================

#[test]
fn test_place_newline_refuses_positions_at_and_beyond_the_end_without_mutation() {
    for position in [3, 4, usize::MAX] {
        let mut bytes = *b"abc";

        let refused = place_newline(&mut bytes, b'x', position);

        assert_eq!(refused, None);
        assert_eq!(&bytes, b"abc");
    }
}

#[test]
fn test_place_newline_removes_the_previous_marker_in_the_same_buffer() -> Outcome {
    let mut bytes = *b"\n\n\n";

    for (position, expected) in [(0, b"\nxx"), (2, b"xx\n"), (1, b"x\nx")] {
        place_newline(&mut bytes, b'x', position).ok_or("missing marker")?;

        assert_eq!(&bytes, expected);
    }

    Ok(())
}

// ============================================================================
// observe
// ============================================================================

#[test]
#[ignore = "Requires a Linux PMU with user-space instruction and branch counters."]
fn test_observe_keeps_the_answer_of_each_call() -> Outcome {
    let mut pmu = Pmu::open(Tolerance::Strict)?;

    let (found, absent) = observe(&mut pmu, scan_entire_line, b"abc")?;

    assert!(!found);
    assert!(absent.instructions() > 0);

    let (found, present) = observe(&mut pmu, scan_entire_line, b"a\nc")?;

    assert!(found);
    assert!(present.instructions() > 0);

    Ok(())
}

// ============================================================================
// frequencies
// ============================================================================

#[test]
fn test_frequencies_keeps_each_pair_and_its_multiplicity() {
    assert_eq!(frequencies([]), BTreeMap::new());
    assert_eq!(
        frequencies([(12, 2), (13, 2), (12, 3), (12, 2)]),
        BTreeMap::from([((12, 2), 2), ((13, 2), 1), ((12, 3), 1)])
    );
}
