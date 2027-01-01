// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Shortcut groups and the keyboard help sheet.
use super::*;

#[gpui::test]
fn wheel_over_shortcuts_scrolls_the_sheet(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(gpui::size(px(420.), px(530.)));
    cx.update(|w, cx| {
        app.update(cx, |d, _| d.popup = Some(Popup::Help));
        w.draw(cx).clear(cx);
    });
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(px(210.), px(280.)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-120.))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(app.read(cx).help_scroll.offset().y < px(0.));
    });
}

#[gpui::test]
fn maintenance_keeps_the_open_sheet_and_its_scroll_position(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(gpui::size(px(420.), px(530.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let focus = app.read(cx).focus.clone().unwrap();
        w.focus(&focus, cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("shift-/");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(app.read(cx).popup == Some(Popup::Help));
    });
    cx.simulate_keystrokes("end");
    let offset = cx.update(|w, cx| {
        let offset = app.read(cx).help_scroll.offset().y;
        assert!(offset < px(0.));
        app.update(cx, |d, _| d.maintenance = Some(Default::default()));
        w.draw(cx).clear(cx);
        offset
    });
    cx.simulate_keystrokes("home escape");
    cx.update(|w, cx| {
        assert!(app.read(cx).popup == Some(Popup::Help));
        assert_eq!(app.read(cx).help_scroll.offset().y, offset);
        app.update(cx, |d, _| d.maintenance = None);
        w.draw(cx).clear(cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("home escape");
    cx.update(|_, cx| {
        assert!(app.read(cx).popup.is_none());
        assert_eq!(app.read(cx).help_scroll.offset().y, px(0.));
    });
}

type Shortcut = (&'static str, &'static str, &'static str);
const SEARCH_HINT: &str = "Then ↑ ↓ to move through the rows, Enter to open one, Esc to leave";
const SHORTCUTS: &[(&str, &[Shortcut])] = &[
    (
        "Anywhere",
        &[
            (
                shortcut_hint!("", "K", ""),
                "Find task by ID",
                "Titles from your recent tasks; a full ID reaches any task you own",
            ),
            (
                "N",
                "New task",
                "Opens the task form for the workspace you are in, or asks which",
            ),
            (
                "W",
                "Switch workspace",
                "Search your workspaces by name and jump to one",
            ),
            (
                "M",
                "Switch machine",
                "Search your machines by name and open one",
            ),
            ("P", "Open the Pano", "Your account's shared docs"),
            ("?", "Show keyboard shortcuts", ""),
        ],
    ),
    (
        "In a task",
        &[
            ("C", "Chat view", "The message thread"),
            (
                "T",
                "Trajectory view",
                "The agent's reasoning and tool calls",
            ),
        ],
    ),
    (
        "On Events, Hooks and Workflows",
        &[
            ("/", "Search", SEARCH_HINT),
            ("C", "New event, registration, workflow or trigger", ""),
        ],
    ),
];
const PROJECT_SHORTCUTS: &[(&str, &[Shortcut])] = &[
    (
        "On a team's Projects",
        &[("C", "New project", ""), ("/", "Search", SEARCH_HINT)],
    ),
    (
        "In a project's issues",
        &[("/", "Search issues", ""), ("C", "New issue", "")],
    ),
    (
        "On an issue",
        &[(
            "S",
            "Work on it in my workspace",
            "Starts a task on it in one of your workspaces",
        )],
    ),
];
fn shortcut_groups(
    projects: bool,
) -> impl Iterator<Item = &'static (&'static str, &'static [Shortcut])> {
    SHORTCUTS
        .iter()
        .chain(if projects { PROJECT_SHORTCUTS } else { &[] })
}
#[test]
fn shortcuts_follow_enabled_projects_and_keyboard() {
    let keys = |on| {
        shortcut_groups(on)
            .flat_map(|(_, items)| items.iter().map(|i| i.0))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keys(false),
        [
            if cfg!(target_os = "macos") {
                "⌘K"
            } else {
                "Ctrl+K"
            },
            "N",
            "W",
            "M",
            "P",
            "?",
            "C",
            "T",
            "/",
            "C"
        ]
    );
    assert_eq!(&keys(true)[10..], ["C", "/", "/", "C", "S"]);
}
impl Desktop {
    pub(super) fn shortcuts_help(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let ink = if self.dark { p.button } else { p.ink };
        let line = if self.dark { p.line } else { 0xf3f4f6 };
        let key_ink = if self.dark { 0xe4e4e7 } else { 0x364153 };
        let mut sheet = column()
            .id("shortcuts-sheet")
            .track_focus(scope)
            .role(Role::Dialog)
            .aria_label("Keyboard shortcuts")
            .flex_none()
            .rounded(px(4.))
            .overflow_hidden()
            .block_mouse_except_scroll()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.stage))
            .shadow(theme::shadow_2xl())
            .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                t.popup = None;
                cx.notify()
            }))
            .child(
                row()
                    .px(px(20.))
                    .py(px(16.))
                    .border_b_1()
                    .border_color(rgb(line))
                    .justify_between()
                    .child(
                        ui::rows::tracked("KEYBOARD SHORTCUTS", 11., 1.1, ink, FontWeight::BLACK)
                            .h(px(16.)),
                    )
                    .child(
                        button("close-help", "Close", p, cx, |t, _, _| t.popup = None)
                            .debug_selector(|| "close-help".into())
                            .rounded(px(8.))
                            .m(px(-6.))
                            .p(px(6.))
                            .child(icon(
                                r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#,
                                16.,
                                p.muted,
                            )),
                    ),
            );
        for &(title, items) in shortcut_groups(self.has_addon("projects")) {
            let mut section = column()
                .px(px(20.))
                .py(px(16.))
                .border_b_1()
                .border_color(rgb(line))
                .gap(px(10.))
                .child(
                    ui::rows::tracked(&title.to_uppercase(), 9., 0.9, p.muted, FontWeight::BLACK)
                        .h(px(14.))
                        .mb(px(2.)),
                );
            // Native text layout floors fractional line heights. Round the
            // label up when it shares a 36px row with a 16px hint.
            for &(combo, label, hint) in items {
                section = section.child(
                    row()
                        .items_start()
                        .gap(px(16.))
                        .child(
                            column()
                                .min_w_0()
                                .flex_1()
                                .whitespace_normal()
                                .child(
                                    text(label, 13., if hint.is_empty() { 19. } else { 20. }, ink)
                                        .font_weight(FontWeight::MEDIUM),
                                )
                                .when(!hint.is_empty(), |d| {
                                    d.child(text(hint, 11., 16.5, p.muted))
                                }),
                        )
                        .child(
                            row()
                                .flex_none()
                                .justify_center()
                                .min_w(px(22.))
                                .h(px(18.))
                                .px(px(6.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(if self.dark { p.rail } else { p.line }))
                                .child(
                                    text(combo, 10., 10., key_ink)
                                        .font_family(ui::fonts::system_mono()),
                                ),
                        ),
                );
            }
            sheet = sheet.child(section);
        }
        sheet = sheet.child(
            text(
                "Single-key shortcuts pause while you are typing in a field.",
                11.,
                16.5,
                p.muted,
            )
            .whitespace_normal()
            .px(px(20.))
            .py(px(12.))
            .bg(rgba(if self.dark { 0x27272a4d } else { 0xf9fafb80 })),
        );
        column()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x10182899))
            .child(
                column()
                    .id("help-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.help_scroll)
                    .items_center()
                    .px(px(16.))
                    .pt(w.viewport_size().height * 0.14)
                    .pb(px(16.))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(448.))
                            .flex_none()
                            .child(ui::overlay::dialog(sheet)),
                    ),
            )
    }
}
