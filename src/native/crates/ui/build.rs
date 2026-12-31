// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Embed the renderer's path literals at build time. No script engine is
//! needed in the desktop process. Paths use the same 24-unit coordinate space.
use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (file, names, width) in [
        (
            "toolbarIcons.js",
            &[
                "search",
                "filters",
                "analytics",
                "skills",
                "settings",
                "terminal",
            ][..],
            2.0,
        ),
        (
            "icons.js",
            &["MACHINE_ICON", "WORKSPACE_ICON", "WAITING_ICON"][..],
            1.5,
        ),
    ] {
        let file = format!("../../../agentrq/frontend/src/utils/{file}");
        println!("cargo:rerun-if-changed={file}");
        let source = fs::read_to_string(&file).expect("initialize the pinned frontend submodule");
        for name in names {
            let path = source
                .lines()
                .find_map(|line| {
                    let (key, rest) = line
                        .trim()
                        .trim_start_matches("export const ")
                        .split_once([':', '='])?;
                    if key.trim() != *name {
                        return None;
                    }
                    rest.trim()
                        .strip_prefix('\'')?
                        .split_once('\'')
                        .map(|v| v.0)
                })
                .unwrap_or_else(|| panic!("missing SVG path {name} in {file}"));
            assert!(
                path.starts_with('M')
                    && path
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b" ,.-".contains(&c))
            );
            fs::write(
                out.join(name),
                format!(r#"<path stroke-width="{width}" d="{path}"/>"#),
            )
            .unwrap();
        }
    }
}
