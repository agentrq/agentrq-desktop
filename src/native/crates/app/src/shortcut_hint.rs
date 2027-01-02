// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Keep visible hints and editor accessibility labels on the same platform
// convention. Both modifiers remain accepted by the keyboard handlers.
macro_rules! shortcut_hint {
    ($before:literal, $key:literal, $after:literal) => {
        if cfg!(target_os = "macos") {
            concat!($before, "⌘", $key, $after)
        } else {
            concat!($before, "Ctrl+", $key, $after)
        }
    };
    ($before:literal, enter, $after:literal) => {
        if cfg!(target_os = "macos") {
            shortcut_hint!($before, "Return", $after)
        } else {
            shortcut_hint!($before, "Enter", $after)
        }
    };
}

#[test]
fn hints_match_platform_in_prose_and_keycaps() {
    let labels = [
        shortcut_hint!("(", enter, " to send)"),
        shortcut_hint!("", "K", ""),
        shortcut_hint!("", "S", ""),
    ];
    #[cfg(target_os = "macos")]
    assert_eq!(labels, ["(⌘Return to send)", "⌘K", "⌘S"]);
    #[cfg(not(target_os = "macos"))]
    assert_eq!(labels, ["(Ctrl+Enter to send)", "Ctrl+K", "Ctrl+S"]);
}
