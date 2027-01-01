// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Embed the renderer's path literals at build time. No script engine is
//! needed in the desktop process. Paths use the same 24-unit coordinate space.
use std::{env, fs, path::PathBuf};

fn main() -> std::io::Result<()> {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo supplies OUT_DIR"));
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
            check_path(name, path);
            fs::write(
                out.join(name),
                format!(r#"<path stroke-width="{width}" d="{path}"/>"#),
            )?;
        }
    }
    // The integration tab uses the provider's 127-unit logo.
    let view = "../../../agentrq/frontend/src/views/WorkspaceSettingsView.vue";
    println!("cargo:rerun-if-changed={view}");
    let tabs = fs::read_to_string(view).expect("read pinned settings tabs");
    let path = tabs
        .lines()
        .find(|line| line.contains("id: 'slack', label:"))
        .and_then(|line| line.split_once(r#"<path d=""#))
        .and_then(|(_, path)| path.split_once('"'))
        .map(|(path, _)| path)
        .unwrap_or_else(|| panic!("missing SVG path slack in {view}"));
    check_path("slack", path);
    fs::write(
        out.join("slack"),
        format!(r#"<path transform="scale(.18897638)" fill="black" stroke="none" d="{path}"/>"#),
    )?;
    Ok(())
}

fn check_path(name: &str, path: &str) {
    assert!(
        path.starts_with('M')
            && path
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b" ,.-".contains(&c)),
        "invalid SVG path {name}"
    );
}
