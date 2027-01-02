// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Command pickers, machine search and popup actions.
use super::*;

fn machine_links(machines: &[client::routes::MachineView], query: &str) -> Vec<(String, String)> {
    if machines.is_empty() {
        return vec![(
            "No machines yet. Set one up from the machines page.".into(),
            "/machines".into(),
        )];
    }
    let q = query.trim().to_lowercase();
    let mut rows = machines
        .iter()
        .filter_map(|m| {
            let host = m.hostname.as_deref().unwrap_or_default();
            let name = m.name.as_deref().filter(|v| !v.is_empty()).unwrap_or(host);
            let label = name.to_lowercase();
            let rank = if q.is_empty() || label == q {
                0
            } else if label.starts_with(&q) {
                1
            } else if label.contains(&q) {
                2
            } else if host.to_lowercase().contains(&q) {
                3
            } else {
                return None;
            };
            let online = m.online == Some(true);

            Some((
                (rank, !online),
                (name.to_owned(), format!("/machines/{}", m.id.as_ref()?)),
            ))
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|v| v.0);
    rows.into_iter().take(10).map(|v| v.1).collect()
}
#[std::prelude::v1::test]
fn switch_machine_ranking() {
    let machines: Vec<client::routes::MachineView> = serde_json::from_value(serde_json::json!([
    {"id":"a","name":"Other","hostname":"BOX","online":true},
    {"id":"b","name":"Box","online":false},
    {"id":"c","hostname":"Box 1","online":true},
    {"id":"d","name":"The Box","online":true}
    ]))
    .unwrap();
    let paths = |q| {
        machine_links(&machines, q)
            .into_iter()
            .map(|v| v.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        paths(" BOX "),
        ["/machines/b", "/machines/c", "/machines/d", "/machines/a"]
    );
    assert_eq!(paths("")[0], "/machines/a");
    assert!(paths("unknown").is_empty());
    assert_eq!(machine_links(&[], "")[0].1, "/machines");
    assert_eq!(machine_links(&vec![machines[0].clone(); 12], "").len(), 10);
}
impl Desktop {
    pub(super) fn picker(
        &mut self,
        popup: Popup,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ui::overlay::{Kind, Options, Outcome, Overlay};
        let mut links = Vec::new();

        let title = match popup {
            // Live search supplies ranked rows asynchronously. Avoid building
            // an entire list of labels and paths that it immediately discards.
            Popup::Find if !self.demo && self.team().is_empty() => "Find a task by title or ID",
            Popup::Find => {
                let names: HashMap<_, _> = self
                    .board
                    .spaces
                    .iter()
                    .map(|s| (&s.id, s.name.as_str()))
                    .collect();
                for task in self.search_tasks() {
                    let space = names.get(&task.key.space).copied().unwrap_or("");
                    links.push((
                        format!("{}  ·  {space}  ·  {}", task.title, task.key.id),
                        task.key.path(&format!("{}/tasks/active", self.team())),
                    ));
                }
                "Find a task by title or ID"
            }
            Popup::Machines => {
                if self.machine_search.is_none() {
                    use ui::editor::{Editor, Inline, Mode};
                    let field = cx.new(|cx| {
                        let mut e = Editor::new(Mode::Field, "Search machines by name", p, cx);
                        e.placeholder = Some("Search machines by name");
                        e.inline = Some(Inline {
                            size: 14.,
                            line: 21.,
                            height: 21.,
                            weight: FontWeight::NORMAL,
                        });
                        e
                    });
                    cx.subscribe(&field, |_, _, _, cx| cx.notify()).detach();
                    let handle = field.focus_handle(cx);
                    w.on_next_frame(move |w, cx| {
                        if handle.is_rendered(w) {
                            w.focus(&handle, cx)
                        }
                    });
                    self.machine_search = Some(field);
                    self.machine_cursor = 0;
                    self.machine_scroll = ScrollHandle::new();
                }
                return;
            }
            Popup::New | Popup::Workspaces => {
                if popup == Popup::New {
                    "New task in workspace"
                } else {
                    "Switch workspace"
                }
            }
            _ => return,
        };
        self.popup = None;
        let (actions, paths): (Vec<_>, Vec<_>) = links.into_iter().unzip();
        let paths = std::rc::Rc::new(std::cell::RefCell::new(paths));
        let options = Options {
            kind: Kind::Palette,
            title: title.into(),
            description: String::new(),
            content: None,
            actions,
        };
        let overlay = cx.new(|cx| Overlay::open(options, p, w, cx));
        if matches!(popup, Popup::New | Popup::Workspaces) {
            let new = popup == Popup::New;
            overlay.update(cx, |menu, cx| {
                sidebar::populate(self, "", new, p, menu, &mut paths.borrow_mut(), cx)
            });
            let field = overlay
                .read(cx)
                .search_field()
                .expect("palettes always include a search field")
                .clone();
            let picker = overlay.downgrade();
            let paths = paths.clone();
            cx.subscribe(
                &field,
                move |this, field, event: &ui::editor::EditorEvent, cx| {
                    if matches!(event, ui::editor::EditorEvent::Changed) {
                        let value = field.read(cx).value().to_owned();
                        let _ = picker.update(cx, |menu, cx| {
                            sidebar::populate(
                                this,
                                &value,
                                new,
                                p,
                                menu,
                                &mut paths.borrow_mut(),
                                cx,
                            )
                        });
                    }
                },
            )
            .detach();
        }
        if popup == Popup::Find && !self.demo && self.team().is_empty() {
            self.find_tasks(&overlay, paths.clone(), cx);
        }
        cx.subscribe_in(&overlay, w, move |t, _, event, _, cx| {
            t.commands = None;
            if let Outcome::Chosen(i) = event {
                if popup == Popup::Find {
                    t.finder_event("ui_search_open", cx);
                }
                t.visit(paths.borrow()[*i].clone())
            }
            cx.notify()
        })
        .detach();
        self.commands = Some(overlay);
    }
    pub(super) fn machine_switcher(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let Some(field) = &self.machine_search else {
            return div();
        };
        let q = field.read(cx).value();
        let machines = self
            .machines
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let hits = machine_links(machines, q);
        let count = if machines.is_empty() { 0 } else { hits.len() };
        let active = if self.machine_cursor < count {
            self.machine_cursor
        } else {
            0
        };
        let selected = hits.get(active).map(|h| h.1.clone());
        let key = |s: &str| ui::rows::tracked(s, 9., 0.9, p.muted, FontWeight::BLACK);
        let mut panel = column()
            .id("machine-switcher")
            .role(Role::Dialog)
            .aria_label("Switch machine")
            .track_focus(scope)
            .occlude()
            .w(gpui::relative(0.92))
            .max_w(px(576.))
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .shadow(ui::theme::shadow_2xl())
            .when(self.popup == Some(Popup::Machines), |d| {
                d.on_mouse_down_out(cx.listener(|t, _, _, cx| {
                    t.dismiss();
                    cx.notify()
                }))
            })
            .capture_key_down(cx.listener(move |t, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => t.dismiss(),
                    "up" | "down" if count > 0 => {
                        t.machine_cursor = (active
                            + if event.keystroke.key == "up" {
                                count - 1
                            } else {
                                1
                            })
                            % count;
                        t.machine_scroll.scroll_to_item(t.machine_cursor);
                    }
                    "enter" if count > 0 => {
                        if let Some(path) = &selected {
                            t.dismiss();
                            t.visit(path.clone())
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify()
            }))
            .child(
                row()
                    .px(px(16.))
                    .py(px(12.))
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .child(icon(icons::MACHINE_ICON, 16., p.muted))
                    .child(div().flex_1().min_w_0().child(field.clone()))
                    .child(
                        row()
                            .h(px(20.))
                            .px(px(6.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(p.line))
                            .child(key("ESC")),
                    ),
            );
        let all = |label: &str, size| {
            button("all-machines", label.to_owned(), p, cx, |t, _, _| {
                t.dismiss();
                t.visit("/machines".into())
            })
            .child(text(label.to_owned(), size, size * 1.5, p.muted))
        };
        if self.machines.is_none() {
            panel = panel.child(
                ui::loading::pending("machine-search", p)
                    .flex_none()
                    .h(px(66.)),
            );
        } else if count == 0 {
            let message = match &self.machines {
                Some(Err(e)) => e.clone(),
                Some(Ok(m)) if m.is_empty() => "No machines yet.".into(),
                _ => format!("No machine matches “{q}”."),
            };
            let error = matches!(self.machines, Some(Err(_)));
            panel = panel.child(
                column()
                    .items_center()
                    .py(px(24.))
                    .child(text(
                        message,
                        12.,
                        18.,
                        if error { 0xe7000b } else { p.quiet },
                    ))
                    .when(matches!(&self.machines,Some(Ok(v)) if v.is_empty()), |d| {
                        d.child(all("Set one up from the machines page.", 12.).underline())
                    }),
            );
        } else {
            let mut rows = column()
                .id("machine-hits")
                .track_scroll(&self.machine_scroll)
                .py(px(4.))
                .max_h(px(320.))
                .overflow_y_scroll();
            for (i, (name, path)) in hits.into_iter().enumerate() {
                let Some(m) = machines
                    .iter()
                    .find(|m| m.id.as_deref() == path.strip_prefix("/machines/"))
                else {
                    continue;
                };
                let online = m.online == Some(true);
                let n = m.sessions.unwrap_or_default();
                let current = self.path.split(['?', '#']).next() == Some(&path);
                let status = if online { "Online" } else { "Offline" };
                rows = rows.child(
                    button(
                        ("machine-result", i),
                        format!("{name}, {status}"),
                        p.on(theme::Interaction::Row),
                        cx,
                        move |t, _, _| {
                            t.dismiss();
                            t.visit(path.clone())
                        },
                    )
                    .on_hover(cx.listener(move |t, inside, _, cx| {
                        if *inside && t.machine_cursor != i {
                            t.machine_cursor = i;
                            cx.notify()
                        }
                    }))
                    .flex_none()
                    .w_full()
                    .h(px(39.5))
                    .px(px(16.))
                    .gap(px(12.))
                    .when(i == active, |d| {
                        d.bg(rgb(if self.dark { 0x27272a } else { 0xf9fafb }))
                    })
                    .child(
                        div()
                            .id(("machine-state", i))
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(if online {
                                0x00bc7d
                            } else if self.dark {
                                0x52525c
                            } else {
                                0xd1d5dc
                            }))
                            .tooltip(ui::tooltip::title(status)),
                    )
                    .child(
                        text(name, 13., 19.5, p.ink)
                            .font_weight(FontWeight::MEDIUM)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(text(
                        format!("{n} agent{}", if n == 1 { "" } else { "s" }),
                        11.,
                        16.5,
                        p.control_text(),
                    ))
                    .when(m.enabled != Some(true), |d| {
                        d.child(key("OFF").text_color(rgb(0xd97706)).opacity(0.7))
                    })
                    .when(current && m.enabled == Some(true), |d| {
                        d.child(key("CURRENT"))
                    }),
                );
            }
            panel = panel.child(rows);
        }
        let n = machines.len();
        panel = panel.child(
            row()
                .px(px(16.))
                .py(px(8.))
                .border_t_1()
                .border_color(rgb(p.line))
                .bg(if self.dark {
                    rgba(0x27272a4d)
                } else {
                    rgba(0xf9fafb80)
                })
                .gap(px(16.))
                .child(key("↑↓ NAVIGATE"))
                .child(key("↵ OPEN"))
                .child(div().flex_1())
                .when(n > 0, |d| {
                    d.child(all(
                        &format!("All {n} machine{} →", if n == 1 { "" } else { "s" }),
                        9.,
                    ))
                }),
        );
        column()
            .absolute()
            .inset_0()
            .items_center()
            .occlude()
            .bg(rgba(0x10182899))
            .pt(w.viewport_size().height * 0.12)
            .child(panel)
    }
    pub(crate) fn content_top(&self, w: &Window, cx: &gpui::App) -> gpui::Pixels {
        if self.titlebar.mac {
            px(40.).max(gpui::px(36.))
        } else if !w.is_fullscreen() && cx.has_global::<system::Events>() {
            titlebar::menu_height()
        } else {
            px(0.)
        }
    }
    fn choose_task_status(&mut self, key: &Key, status: &str) {
        self.dismiss();
        if self.demo {
            if let Some(task) = self.board.tasks.iter_mut().find(|task| task.key == *key) {
                task.status = status.into();
                self.families.invalidate();
            }
        } else {
            self.dispatch(Command::Status(key.clone(), status.into()));
        }
    }
    pub(super) fn profile_popover(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
        exit: Option<f32>,
    ) -> Div {
        let panel = column()
            .id("popup")
            .role(Role::Menu)
            .aria_label(Popup::Profile.title())
            .track_focus(scope)
            .occlude()
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .border_1()
            .when(exit.is_none(), |d| {
                d.on_mouse_down_out(cx.listener(|this, _, w, cx| {
                    this.close_menu(&(), w, cx);
                    this.dismiss();
                }))
            });
        let rail = self.collapsed && !self.menu;
        let menu_width = if rail {
            256.
        } else if self.menu {
            232.
        } else {
            224.
        };
        column()
            .absolute()
            .inset_0()
            .justify_end()
            .pl(px(if self.collapsed && !self.menu {
                56.
            } else if self.menu {
                24.
            } else {
                16.
            }))
            .pb(px(if rail { 16. } else { 60. }))
            .pt(px(8.))
            .child(ui::overlay::account_menu(
                panel
                    .p(px(4.))
                    .gap_0()
                    .w(px(menu_width))
                    .border_color(rgb(if self.dark { 0x343438 } else { 0xeaecf0 }))
                    .shadow(vec![
                        gpui::BoxShadow::new(
                            px(0.),
                            px(12.),
                            rgba(if self.dark { 0x00000099 } else { 0x0000002e }).into(),
                        )
                        .blur_radius(px(16.))
                        .spread_radius(px(-8.)),
                    ])
                    .rounded(px(12.))
                    .child(self.account_menu(p, w, cx)),
                px(menu_width),
                exit,
            ))
    }

    pub(super) fn overlay(
        &self,
        popup: Popup,
        chrome: gpui::Pixels,
        scope: &FocusHandle,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if matches!(popup, Popup::Profile | Popup::ProfileCard) && !self.demo {
            w.use_keyed_state("profile-menu-open", cx, |_, _| {
                self.dispatch(Command::RefreshProfiles);
            });
        }
        if popup == Popup::Machines {
            return self.machine_switcher(scope, p, w, cx);
        }
        let mut panel = column()
            .id("popup")
            .role(Role::Dialog)
            .aria_label(popup.title())
            .track_focus(scope)
            .occlude()
            .px(px(12.))
            .py(px(10.))
            .gap(px(4.))
            .w(px(400.))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .rounded(px(8.))
            .shadow(ui::theme::shadow_2xl())
            .border_1()
            .border_color(rgb(p.line))
            .on_mouse_down_out(cx.listener(|this, _, w, cx| {
                // The target list extends beyond the dialog. Let it own this click.
                if this.popup == Some(Popup::GiveSkill) && this.choosing_skill_target(cx) {
                    return;
                }
                this.close_menu(&(), w, cx);
                this.dismiss();
            }));
        match popup {
            Popup::TaskContext(at) => return self.task_context(at, scope, p, w, cx),
            Popup::Workspace => return self.workspace_context(scope, p, w, cx),
            Popup::Fork | Popup::Merge => return self.workspace_dialog(scope, p, w, cx),
            Popup::Task | Popup::Move | Popup::Delete | Popup::Rename => {
                panel = panel.child(self.task_menu(
                    p,
                    ui::scale::units(w.viewport_size().width) < 640.,
                    cx,
                ))
            }
            Popup::Agent => return self.agent_menu(panel, w, cx),
            Popup::Emoji(at) | Popup::React(at) => {
                let composer = matches!(popup, Popup::Emoji(_));
                let mut options = row().flex_wrap().gap(px(2.));
                for emoji in task_detail::QUICK {
                    options = options.child(
                        button(emoji, format!("React {emoji}"), p, cx, move |t, w, cx| {
                            t.dismiss();
                            if !composer {
                                if let Some(k) = Key::from_path(&t.path) {
                                    t.queue_reply(&k, emoji.into(), vec![], cx);
                                }
                                return;
                            }
                            if let Some(editor) = Key::from_path(&t.path)
                                .and_then(|k| t.threads.get(&k))
                                .and_then(|t| t.editor.clone())
                            {
                                editor.update(cx, |e, cx| {
                                    use gpui::EntityInputHandler;
                                    e.replace_text_in_range(None, emoji, w, cx);
                                    w.focus(&e.focus_handle(cx), cx)
                                });
                            }
                        })
                        .role(Role::MenuItem)
                        .size(px(28.))
                        .rounded_full()
                        .text_size(px(16.))
                        .justify_center()
                        .child(task_detail::reaction_glyph(emoji, 16., cx)),
                    );
                }
                if composer {
                    options = options.child(
                        button("all-emoji", "All emoji", p, cx, |t, w, cx| {
                            t.dismiss();
                            if let Some(editor) = Key::from_path(&t.path)
                                .and_then(|k| t.threads.get(&k))
                                .and_then(|t| t.editor.clone())
                            {
                                w.focus(&editor.focus_handle(cx), cx);
                                #[cfg(target_os = "macos")]
                                w.show_character_palette();
                                #[cfg(windows)]
                                system::show_emoji(w);
                                #[cfg(target_os = "linux")]
                                {
                                    t.toast =
                                        Some("Use your system's emoji picker for all emoji".into());
                                }
                            }
                        })
                        .role(Role::MenuItem)
                        .size(px(28.))
                        .rounded_full()
                        .justify_center()
                        .child(icon(PLUS, 14., p.quiet)),
                    );
                }
                let width = px(if composer { 278. } else { 248. });
                let height = px(38.);
                let top = at.y - height - px(if composer { 8. } else { 4. });
                let (left, top) = workspace_menu::context_position(
                    gpui::point(at.x, top.max(px(8.))),
                    w.viewport_size(),
                    width,
                    height,
                );
                let menu = panel
                    .debug_selector(|| "emoji-menu".into())
                    .role(Role::Menu)
                    .aria_label("Emoji")
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .shadow(theme::shadow_xl())
                    .p(px(4.))
                    .w(width)
                    .rounded_full()
                    .child(options);
                return div().absolute().left(left).top(top).child(menu);
            }
            Popup::Application(index) => return self.application_dropdown(index, panel, p, cx),
            Popup::WindowMenu | Popup::ProfileCard => {
                let card = popup == Popup::ProfileCard;
                return column()
                    .absolute()
                    .inset_0()
                    .items_end()
                    .pr(px(if card { 92. } else { 12. }))
                    .pt(px(42.))
                    .child(ui::overlay::menu(
                        panel
                            .w(px(288.))
                            .rounded(px(6.))
                            .gap_0()
                            .p(px(if card { 8. } else { 0. }))
                            .child(if card {
                                self.profile_card(p, cx)
                            } else {
                                self.window_menu(p, w, cx)
                            }),
                        px(288.),
                    ));
            }
            Popup::Profile => return self.profile_popover(scope, p, w, cx, None),
            Popup::RemoveProfile | Popup::Logout(..) => {
                let narrow = ui::scale::units(w.viewport_size().width) < 640.;
                let question = match popup {
                    Popup::Logout(n, page) => self.logout_confirmation(n, page, p, narrow, cx),
                    _ => self.remove_confirmation(p, narrow, cx),
                };
                return column()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .items_center()
                    .p(px(16.))
                    .occlude()
                    .bg(rgba(0x10182899))
                    .child(ui::overlay::dialog(
                        panel.p_0().rounded(px(4.)).max_w(px(448.)).child(question),
                    ));
            }
            Popup::More => return self.team_switcher(panel, chrome, p, cx),
            Popup::Status(at, narrow) => {
                let width = px(if narrow { 48. } else { 160. });
                let pad = px(if narrow { 4. } else { 8. });
                let choices = [
                    ("notstarted", Tone::NotStarted),
                    ("ongoing", Tone::Ongoing),
                    ("completed", Tone::Completed),
                    ("rejected", Tone::Blocked),
                ];
                let task_key = Key::from_path(&self.path);
                let selected = task_key
                    .as_ref()
                    .and_then(|key| self.board.task(key))
                    .and_then(|task| {
                        choices
                            .iter()
                            .position(|(status, _)| *status == task.status)
                    })
                    .unwrap_or(0);
                // Only the current status is a tab stop. The menu owns focus
                // movement between all four choices while it is open.
                let handles = w.use_keyed_state(("task-status", selected), cx, move |_, cx| {
                    std::array::from_fn::<_, 4, _>(|i| cx.focus_handle().tab_stop(i == selected))
                });
                let targets = handles.read(cx).clone();
                panel = panel
                    .role(Role::Menu)
                    .w(width)
                    .p(pad)
                    .gap(px(0.))
                    .rounded(px(16.))
                    .shadow(theme::shadow_xl())
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .on_key_down(move |e: &KeyDownEvent, w, cx| {
                        let i = targets
                            .iter()
                            .position(|f| f.is_focused(w))
                            .unwrap_or(selected);
                        let n = targets.len();
                        let next = match e.keystroke.key.as_str() {
                            "up" => (i + n - 1) % n,
                            "down" => (i + 1) % n,
                            "home" => 0,
                            "end" => n - 1,
                            _ => return,
                        };
                        w.focus(&targets[next], cx);
                        cx.stop_propagation();
                    });
                if let Some(key) = task_key {
                    for (i, (status, tone)) in choices.into_iter().enumerate() {
                        let pointer = key.clone();
                        let keyboard = key.clone();
                        panel = panel.child(
                            button(
                                status,
                                status,
                                p.on(theme::Interaction::Row),
                                cx,
                                move |t, _, _| t.choose_task_status(&pointer, status),
                            )
                            .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                                    w.prevent_default();
                                    cx.stop_propagation();
                                    t.choose_task_status(&keyboard, status);
                                    cx.notify();
                                }
                            }))
                            .role(Role::MenuItem)
                            .track_focus(&handles.read(cx)[i])
                            .tab_stop(i == selected)
                            .aria_selected(i == selected)
                            .w_full()
                            .flex_none()
                            .px(px(12.))
                            .gap(px(12.))
                            .rounded(px(12.))
                            .h(px(if narrow { 32. } else { 31. }))
                            .child(div().flex_none().size(px(8.)).rounded_full().when_else(
                                tone == Tone::Ongoing,
                                |d| d.child(ui::motion::pulse_dot(8., tone.color(p))),
                                |d| d.bg(rgb(tone.color(p))),
                            ))
                            .when_else(
                                narrow,
                                |d| d.justify_center().tooltip(ui::tooltip::title(status)),
                                |d| {
                                    d.child(ui::rows::tracked(
                                        &status.to_uppercase(),
                                        10.,
                                        1.,
                                        p.ink,
                                        FontWeight::BOLD,
                                    ))
                                },
                            ),
                        );
                    }
                }
                let (left, top) = workspace_menu::context_position(
                    gpui::point(at.x - width, at.y + px(8.)),
                    w.viewport_size(),
                    width,
                    px(if narrow { 138. } else { 142. }),
                );
                return div().absolute().left(left).top(top).child(panel);
            }
            Popup::GiveSkill => panel = panel.w(px(480.)).child(self.give_skill_form(p, cx)),
            Popup::CloneTask => panel = panel.child(self.clone_form(p, cx)),
            Popup::TeamFilter(_, at) | Popup::SessionActions(at, _) => {
                let (width, options) = match popup {
                    Popup::TeamFilter(by, _) => (px(256.), self.team_options(by, p, cx)),
                    Popup::SessionActions(_, compact) => (
                        px(300.).min(w.viewport_size().width - px(16.)),
                        self.session_options(compact, p, cx),
                    ),
                    _ => unreachable!(),
                };
                let (left, top) = workspace_menu::context_position(
                    gpui::point(at.x - width, at.y + px(8.)),
                    w.viewport_size(),
                    width,
                    px(144.),
                );
                return div().absolute().left(left).top(top).bottom(px(8.)).child(
                    ui::overlay::menu(
                        panel
                            .role(Role::Menu)
                            .p(px(4.))
                            .gap_0()
                            .rounded(px(12.))
                            .shadow(theme::shadow_lg())
                            .on_key_down(cx.listener(|t, e: &KeyDownEvent, w, cx| {
                                if matches!(e.keystroke.key.as_str(), "up" | "down") {
                                    t.navigation.step(e.keystroke.key == "up", w, cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .child(options),
                        width,
                    ),
                );
            }
            Popup::Filters => {
                let board = w.viewport_size().width >= px(1024.);
                let switch = self
                    .task_switcher("", board, p, cx)
                    .track_focus(scope)
                    .occlude()
                    .border_color(rgb(if self.dark { p.line } else { p.ink }))
                    .shadow(theme::shadow_xl())
                    .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                        t.popup = None;
                        cx.notify();
                    }));
                return div()
                    .absolute()
                    .top(chrome + px(70.))
                    .right(px(16.))
                    .child(switch);
            }
            Popup::Find | Popup::New | Popup::Workspaces | Popup::Machines => {
                panel = panel.child(ui::loading::pending("popup", p).flex_none().h(px(58.)))
            }
            Popup::Projects | Popup::ProTeam => {
                return self.pro_note(popup, scope, p, w, cx);
            }
            Popup::Report => return self.report_dialog(scope, p, w, cx),
            Popup::Help => return self.shortcuts_help(scope, p, w, cx),
        }
        let centered = matches!(popup, Popup::Move | Popup::Delete);
        let width = if centered { 448. } else { 400. };
        if centered {
            panel = panel.p_0().rounded(px(4.));
        }
        column()
            .absolute()
            .inset_0()
            .items_center()
            .pt(if centered { chrome + px(16.) } else { px(70.) })
            .when(centered, |d| d.justify_center())
            .pb(px(16.))
            .px(px(if centered { 16. } else { 12. }))
            .bg(rgba(if centered { 0x10182899 } else { 0x00000044 }))
            .when(popup != Popup::Task, |d| d.occlude())
            .child(
                if matches!(
                    popup,
                    Popup::Delete
                        | Popup::Rename
                        | Popup::Move
                        | Popup::GiveSkill
                        | Popup::CloneTask
                ) {
                    ui::overlay::dialog(panel.max_w(px(width))).into_any_element()
                } else {
                    ui::overlay::menu(panel, px(400.)).into_any_element()
                },
            )
    }
}
