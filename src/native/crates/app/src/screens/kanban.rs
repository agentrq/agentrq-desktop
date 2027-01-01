// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V014. A global board switches back to the active list below desktop width.
use super::*;
pub(super) fn compact_workspace(path: &str) -> String {
    let ws = base(path).trim_end_matches("/board");
    let chat = path
        .split_once(['?', '#'])
        .map_or(path, |(route, _)| route)
        .split_once("/chat/")
        .map_or(String::new(), |(_, id)| format!("/tasks/{id}"));
    format!("{ws}{chat}{}", suffix(path))
}
fn narrow_target(path: &str) -> String {
    let prefix = base(path).trim_end_matches("/kanban");
    let task = path
        .split_once(['?', '#'])
        .map_or(path, |(route, _)| route)
        .split_once("/chat/")
        .map_or(String::new(), |(_, s)| format!("/{s}"));
    format!("{prefix}/tasks/active{task}{}", suffix(path))
}
impl Desktop {
    pub(super) fn global_board(
        &mut self,
        p: Palette,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        if compact {
            self.path = narrow_target(&self.path);
            self.route_changed();
            if router::resolve(&self.path).main == "V026" {
                return div();
            }
            return self.tasks(p, true, cx);
        }
        column()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.board_header("", p, cx))
            .child(self.kanban_page(p, false, cx))
    }
}
#[test]
fn compact_preserves_context() {
    assert_eq!(compact_workspace("/workspaces/w0/board"), "/workspaces/w0");
    assert_eq!(
        compact_workspace("/workspaces/fork/board/chat/t?x=1"),
        "/workspaces/fork/tasks/t?x=1"
    );
    assert_eq!(
        narrow_target("/teams/red/kanban/chat/w1/t1?q=a"),
        "/teams/red/tasks/active/w1/t1?q=a"
    );
    assert_eq!(narrow_target("/kanban?owner=x"), "/tasks/active?owner=x");
}
