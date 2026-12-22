// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

mod support;

mod distribution;

#[cfg(target_os = "linux")]
mod hardware;

#[cfg(target_os = "linux")]
#[path = "hardware/support/tests.rs"]
mod hardware_support_tests;
