// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Use the same test-only controls as the regular Linux tests. With no
//! libtest harness the other test helpers in the app are unused.
#![allow(dead_code, unused_imports)]

#[macro_use]
mod shortcut_hint;

mod agent_picker;
mod attachment;
mod conversation;
mod drafts;
mod model;
mod navigation;
mod options;
mod questions;
mod records;
mod router;
mod screens;
mod shell;
mod worker;

use shell::Desktop;

fn main() {
    shell::tests::menu_pixels::menu_labels_survive_hover_press_and_keyboard_focus();
    shell::tests::menu_pixels::issue_actions_and_card_controls_keep_their_contrast();
}
