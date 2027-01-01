// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Keep only the current keyboard target alive across virtual list layouts.
use super::*;

#[derive(Default)]
pub(crate) struct Navigation {
    layer: Option<Layer>,
    // Keyed by the item, not its position: a live update moves rows, and a
    // key pressed next must not reach whatever took the place.
    row: Option<(String, FocusHandle)>,
}

struct Layer {
    scope: FocusHandle,
    previous: Option<FocusHandle>,
    popup: Option<Popup>,
}

impl Navigation {
    pub(crate) fn dialog(
        &mut self,
        open: bool,
        w: &mut Window,
        cx: &mut gpui::App,
    ) -> Option<FocusHandle> {
        self.layer(None, open, w, cx)
    }
    pub(crate) fn has_dialog(&self) -> bool {
        self.layer.is_some()
    }

    pub(super) fn layer(
        &mut self,
        popup: Option<Popup>,
        preview: bool,
        w: &mut Window,
        cx: &mut gpui::App,
    ) -> Option<FocusHandle> {
        if popup.is_none() && !preview {
            if let Some(layer) = self.layer.take()
                && layer.scope.contains_focused(w, cx)
                && let Some(previous) = layer.previous.filter(|h| h.is_rendered(w))
            {
                w.focus(&previous, cx);
            }
            return None;
        }
        let changed = self.layer.as_ref().is_none_or(|v| v.popup != popup);
        let layer = self.layer.get_or_insert_with(|| Layer {
            scope: cx.focus_handle(),
            previous: w.focused(cx),
            popup,
        });
        if changed {
            // Switching by pointer can replace a layer without a closed
            // frame. Keep keyboard transitions inside the original scope.
            if !layer.scope.contains_focused(w, cx)
                && let Some(trigger) = w.focused(cx)
            {
                layer.previous = Some(trigger);
            }
            layer.popup = popup;
            w.focus(&layer.scope, cx);
            let handle = layer.scope.clone();
            // Tab stops belong to the last completed frame.
            w.on_next_frame(move |w, cx| {
                if handle.is_focused(w) && handle.is_rendered(w) {
                    w.focus_next(cx);
                    if !handle.contains_focused(w, cx) {
                        w.focus(&handle, cx);
                    }
                }
            });
        }
        Some(layer.scope.clone())
    }

    pub(crate) fn step(&self, back: bool, w: &mut Window, cx: &mut gpui::App) {
        if back {
            w.focus_prev(cx);
        } else {
            w.focus_next(cx);
        }
        if let Some(layer) = &self.layer
            && !layer.scope.contains_focused(w, cx)
        {
            w.focus(&layer.scope, cx);
            if back {
                // This layer is the final set of stops in the frame.
                w.blur(cx);
                w.focus_prev(cx);
            } else {
                w.focus_next(cx);
            }
            if !layer.scope.contains_focused(w, cx) {
                w.focus(&layer.scope, cx);
            }
        }
        w.dispatch_action(Box::new(ui::scale::Reveal::default()), cx);
    }

    pub(super) fn target(&self, item: &str) -> Option<&FocusHandle> {
        self.row
            .as_ref()
            .filter(|(key, _)| key == item)
            .map(|(_, focus)| focus)
    }

    pub(super) fn keep(&mut self, item: String, focus: FocusHandle) {
        self.row = Some((item, focus));
    }
}

impl Desktop {
    pub(super) fn reveal(
        &mut self,
        key: String,
        index: usize,
        item: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(list) = self.lists.get(&key)
            && index < list.item_count()
        {
            // Unmeasured rows contribute zero height to a reveal calculation.
            if list.bounds_for_item(index).is_none() {
                list.scroll_to(gpui::ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.),
                });
            } else {
                list.scroll_to_reveal_item(index);
            }
            let focus = cx.focus_handle().tab_stop(true);
            w.focus(&focus, cx);
            self.navigation.keep(item, focus);
            cx.notify();
        }
    }
}

impl Popup {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Workspace => "Workspace actions",
            Self::Fork => "Fork workspace",
            Self::Merge => "Merge fork",
            Self::Task | Self::TaskContext(_) => "Task actions",
            Self::Move => "Move task",
            Self::Delete => "Delete task",
            Self::Rename => "Rename task",
            Self::Agent => "Choose agent",
            Self::Emoji(_) | Self::React(_) => "Choose emoji",
            Self::Profile => "Profile",
            Self::ProfileCard => "Account",
            Self::WindowMenu => "Window menu",
            Self::Application(_) => "Application menu",
            Self::More => "Your teams",
            Self::RemoveProfile => "Remove profile",
            Self::Logout(..) => "Log out",
            Self::Find => "Find task",
            Self::Workspaces => "Workspaces",
            Self::Machines => "Machines",
            Self::Filters => "Task filters",
            Self::GiveSkill => "Give to team",
            Self::CloneTask => "Clone to my workspace",
            Self::TeamFilter(task_list::Dimension::Member, _) => "Filter by member",
            Self::TeamFilter(task_list::Dimension::Workspace, _) => "Filter by workspace",
            Self::SessionActions(_, true) => "Workspace actions",
            Self::SessionActions(_, false) => "Agent mode",
            Self::Status(..) => "Task status",
            Self::Projects => "Projects",
            Self::ProTeam => "Team",
            Self::Report => "Report an issue",
            Self::Help => "Keyboard shortcuts",
            Self::New => "New task",
        }
    }
}
