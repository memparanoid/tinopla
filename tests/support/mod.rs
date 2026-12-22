// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::error::Error;

pub(crate) type Outcome<T = ()> = Result<T, Box<dyn Error>>;
