// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::collections::BTreeMap;
use std::hint::black_box;

#[cfg(target_arch = "x86_64")]
use std::arch::asm;

use tinopla::{Counts, Pmu};

use crate::support::Outcome;

#[inline(never)]
pub(crate) fn stop_at_newline(bytes: &[u8]) -> bool {
    for byte in bytes {
        if black_box(*byte) == b'\n' {
            return true;
        }
    }

    false
}

#[inline(never)]
pub(crate) fn scan_entire_line(bytes: &[u8]) -> bool {
    let mut found = false;

    for byte in bytes {
        found |= black_box(*byte) == b'\n';
    }

    found
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
pub(crate) fn scan_entire_line_asm(bytes: &[u8]) -> bool {
    let found: u32;

    // SAFETY: the empty slice skips the load. RCX starts at zero and advances
    // by one until RSI, so every byte read belongs to the shared slice.
    unsafe {
        asm!(
            "xor eax, eax",
            "xor ecx, ecx",
            "test rsi, rsi",
            "jz 3f",
            "2:",
            "cmp byte ptr [rdi + rcx], 10",
            "sete dl",
            "or al, dl",
            "inc rcx",
            "cmp rcx, rsi",
            "jne 2b",
            "3:",
            in("rdi") bytes.as_ptr(),
            in("rsi") bytes.len(),
            out("eax") found,
            out("rcx") _,
            out("dl") _,
            options(readonly, nostack),
        );
    }

    found != 0
}

pub(crate) fn place_newline(bytes: &mut [u8], fill: u8, position: usize) -> Option<()> {
    let (prefix, suffix) = bytes.split_at_mut_checked(position)?;
    let (newline, tail) = suffix.split_first_mut()?;

    prefix.fill(fill);
    *newline = b'\n';
    tail.fill(fill);

    Some(())
}

#[inline(never)]
pub(crate) fn observe(
    pmu: &mut Pmu,
    scan: fn(&[u8]) -> bool,
    bytes: &[u8],
) -> Outcome<(bool, Counts)> {
    let scan = black_box(scan);
    let bytes = black_box(bytes);

    let mut found = false;

    let counts = pmu.measure(|| {
        found = black_box(scan(bytes));
    })?;

    Ok((found, counts))
}

pub(crate) fn frequencies(
    readings: impl IntoIterator<Item = (u64, u64)>,
) -> BTreeMap<(u64, u64), usize> {
    let mut occurrences = BTreeMap::new();

    for pair in readings {
        *occurrences.entry(pair).or_default() += 1;
    }

    occurrences
}
