// Copyright (c) 2026 Federico Hoerth <memparanoid@gmail.com>
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT and LICENSE-APACHE in the repository root.

use std::error::Error;
use std::fs;
use std::path::Path;

type Outcome<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

// ============================================================================
// README
// ============================================================================

#[test]
fn test_readme_selects_the_light_wordmark_on_a_dark_background() -> Outcome {
    let readme = fs::read_to_string(Path::new(ROOT).join("README.md"))?;

    assert!(readme.contains(
        r#"<source media="(prefers-color-scheme: dark)" srcset="assets/tinopla-hourglass-dark.svg">"#
    ));

    Ok(())
}

#[test]
fn test_readme_has_a_light_background_fallback_with_an_accessible_name() -> Outcome {
    let readme = fs::read_to_string(Path::new(ROOT).join("README.md"))?;

    assert!(readme.contains(r#"<img src="assets/tinopla-hourglass-light.svg" alt="Tinopla""#));

    Ok(())
}

#[test]
fn test_both_wordmarks_ship_with_the_backgrounds_they_support() -> Outcome {
    let assets = Path::new(ROOT).join("assets");

    for (file, foreground) in [
        ("tinopla-hourglass-dark.svg", "fill=\"#F4F4F3\""),
        ("tinopla-hourglass-light.svg", "fill=\"#151922\""),
    ] {
        let wordmark = fs::read_to_string(assets.join(file))?;

        assert!(wordmark.contains(foreground), "{file}");
        assert!(
            wordmark.contains(r#"<title id="title">Tinopla</title>"#),
            "{file}"
        );
    }

    Ok(())
}

// ============================================================================
// License
// ============================================================================

#[test]
fn test_the_package_carries_both_declared_licenses() -> Outcome {
    let root = Path::new(ROOT);
    let mit = fs::read_to_string(root.join("LICENSE-MIT"))?;
    let apache = fs::read_to_string(root.join("LICENSE-APACHE"))?;

    assert_eq!(env!("CARGO_PKG_LICENSE"), "MIT OR Apache-2.0");
    assert!(mit.contains("Permission is hereby granted, free of charge"));
    assert!(apache.contains("Version 2.0, January 2004"));

    Ok(())
}
