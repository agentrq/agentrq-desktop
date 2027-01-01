// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace and project selection for triggers.
use super::*;
use ui::popover::Opener;

#[derive(Clone, Debug, PartialEq)]
struct Destination {
    key: String,
    label: String,
    group: String,
    group_id: String,
    project: Option<Value>,
}
impl Destination {
    fn icon(&self, p: Palette, size: f32) -> Svg {
        if let Some(v) = &self.project {
            return crate::screens::team_projects::target_icon(p, v, size);
        }
        icon(
            r#"<path stroke-width="1.75" d="M6.429 9.75L2.25 12l4.179 2.25m0-4.5l5.571 3 5.571-3m-11.142 0L2.25 7.5 12 2.25l9.75 5.25-4.179 2.25m0 0L21.75 12l-4.179 2.25m0 0l4.179 2.25L12 21.75 2.25 16.5l4.179-2.25m11.142 0l-5.571 3-5.571-3"/>"#,
            size,
            p.quiet,
        )
    }
    fn search_text(&self) -> String {
        if self.project.is_some() {
            format!("{}\n{}", self.label, self.group)
        } else {
            self.label.clone()
        }
    }
}
fn destinations(data: &Value, chosen: &str) -> Vec<Destination> {
    let mut items: Vec<_> = list(&data["workspaces"])
        .iter()
        .filter(|w| s(&w["forkOfId"]).is_empty())
        .map(|w| Destination {
            key: id(w),
            label: name(w),
            group: "Workspaces".into(),
            group_id: "workspaces".into(),
            project: None,
        })
        .collect();
    for v in list(&data["projects"]) {
        let key = format!("project:{}", id(v));
        if v["archived"] == true && key != chosen {
            continue;
        }
        items.push(Destination {
            key,
            label: s(&v["title"]).to_owned(),
            group: s(&v["group"]).into(),
            group_id: format!("team:{}", s(&v["teamId"])),
            project: Some(v.clone()),
        })
    }
    items
}
struct TargetChosen(String);
pub(in super::super) struct TargetPicker {
    items: Vec<Destination>,
    picker: ui::picker::Picker,
    projects: bool,
    invalid: bool,
    search: Entity<Editor>,
    button: FocusHandle,
    anchor: Bounds<Pixels>,
    scroll: ScrollHandle,
    initial_focus: bool,
    show: bool,
    p: Palette,
}
impl EventEmitter<TargetChosen> for TargetPicker {}
impl Ops {
    pub(super) fn trigger_target(&mut self, projects: bool, cx: &mut Cx) -> Div {
        let chosen = s(&self.item["workspaceId"]);
        let items = destinations(&self.data, chosen);
        let selected = items
            .iter()
            .position(|v| v.key == chosen)
            .unwrap_or(items.len());
        let p = self.p;
        let invalid = self.item["missingTarget"] == true;
        let initial_focus = id(&self.item).is_empty();
        let show = self.demo && self.item["showPicker"] == true;
        let view = self.target.get_or_insert_with(|| {
            let view = cx.new(|cx| TargetPicker::new(projects, initial_focus, show, p, cx));
            cx.subscribe(&view, |o, _, selected: &TargetChosen, cx| {
                o.item["workspaceId"] = json!(selected.0);
                o.item["missingTarget"] = json!(false);
                cx.notify()
            })
            .detach();
            view
        });
        view.update(cx, |v, cx| {
            if v.items != items
                || v.picker.selected != selected
                || v.p.stage != p.stage
                || v.invalid != invalid
                || v.projects != projects
            {
                v.picker.selected = selected;
                v.picker.items = items.iter().map(Destination::search_text).collect();
                v.items = items;
                v.projects = projects;
                v.p = p;
                v.invalid = invalid;
                v.search.update(cx, |e, _| e.palette = p);
                cx.notify()
            }
        });
        let help = if chosen.starts_with("project:") {
            "A team's project: each time, an issue in it, not started."
        } else if projects {
            "A workspace gets a task, a project an issue."
        } else {
            "It gets a task each time."
        };
        col()
            .gap(px(6.))
            .child(
                line()
                    .gap(px(4.))
                    .child(text("Create in", 12., 16., p.ink).font_weight(FontWeight::BOLD))
                    .child(text("*", 12., 16., 0xe7000b)),
            )
            .child(view.clone())
            .child(text(help, 11., 18., p.quiet))
            .when(invalid, |d| {
                d.child(
                    text(
                        if projects {
                            "Pick the workspace or project that gets it."
                        } else {
                            "Pick the workspace that gets it."
                        },
                        12.,
                        20.,
                        0xe7000b,
                    )
                    .id("target-error")
                    .role(Role::Alert),
                )
            })
    }
}
impl TargetPicker {
    fn new(
        projects: bool,
        initial_focus: bool,
        show: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        let label = if projects {
            "Search workspaces and projects"
        } else {
            "Search workspaces"
        };
        let search = cx.new(|cx| {
            let mut e = Editor::new(Mode::Field, label, p, cx);
            e.placeholder = Some(label);
            e
        });
        cx.subscribe(&search, |v, e, event, cx| {
            if matches!(event, EditorEvent::Changed) {
                v.picker.query = e.read(cx).value().to_owned();
                v.picker.active = (!v.picker.rows().is_empty()).then_some(0);
                v.scroll.set_offset(Default::default());
                cx.notify();
            }
        })
        .detach();
        Self {
            items: vec![],
            picker: Default::default(),
            projects,
            invalid: false,
            search,
            button: cx.focus_handle().tab_stop(true),
            anchor: Default::default(),
            scroll: ScrollHandle::new(),
            initial_focus,
            show,
            p,
        }
    }
    fn reveal(&self) {
        let mut group = None;
        let mut offset = 0;
        for (pos, (idx, _)) in self.picker.rows().into_iter().enumerate() {
            let key = &self.items[idx].group_id;
            if group != Some(key) {
                offset += 1;
                group = Some(key)
            }
            if self.picker.active == Some(pos) {
                self.scroll.scroll_to_item(pos + offset);
                break;
            }
        }
    }
    fn toggle(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.picker.open {
            self.picker.open = false;
            w.focus(&self.button, cx)
        } else {
            self.picker.show();
            self.search.update(cx, |e, cx| e.set_value("", cx));
            if self.picker.searchable() {
                w.focus(&self.search.focus_handle(cx), cx)
            } else {
                w.focus(&self.button, cx)
            }
            self.reveal()
        }
        cx.notify()
    }
    fn pick(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.picker.pick(i);
        w.focus(&self.button, cx);
        cx.emit(TargetChosen(self.items[i].key.clone()));
        cx.notify()
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        if m.control || m.platform || m.alt {
            return;
        }
        if !self.picker.open {
            if !matches!(k, "down" | "up" | "enter" | "space") {
                return;
            }
            self.toggle(w, cx)
        } else {
            match k {
                "tab" => {
                    self.picker.open = false;
                    cx.notify();
                    return;
                }
                "escape" => self.toggle(w, cx),
                "enter" => {
                    if let Some((i, _)) = self
                        .picker
                        .active
                        .and_then(|a| self.picker.rows().get(a).copied())
                    {
                        self.pick(i, w, cx)
                    }
                }
                "up" | "down" => {
                    self.picker.key(k, std::time::Instant::now());
                    self.reveal()
                }
                _ if !self.picker.searchable()
                    && (matches!(k, "home" | "end") || k.chars().count() == 1) =>
                {
                    self.picker.key(k, std::time::Instant::now());
                    self.reveal()
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        w.prevent_default();
        cx.notify()
    }
}
impl Render for TargetPicker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        if std::mem::take(&mut self.initial_focus) {
            w.focus(&self.button, cx)
        }
        if std::mem::take(&mut self.show) {
            self.toggle(w, cx)
        }
        let selected = self.items.get(self.picker.selected);
        let placeholder = if self.projects {
            "Select a workspace or a project…"
        } else {
            "Select a workspace…"
        };
        let label = selected
            .map_or(placeholder, |it| it.label.as_str())
            .to_owned();
        let view = cx.entity();
        let open = self.picker.open;
        let mut root = div()
            .relative()
            .id("trigger-target")
            .w_full()
            .capture_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|v, _: &ui::Next, _, cx| {
                v.picker.open = false;
                cx.notify();
                cx.propagate()
            }))
            .on_action(cx.listener(|v, _: &ui::Previous, _, cx| {
                v.picker.open = false;
                cx.notify();
                cx.propagate()
            }))
            .child(
                button(
                    "destination",
                    "Create in",
                    p,
                    cx.listener(|v, _, w, cx| v.toggle(w, cx)),
                )
                .track_focus(&self.button)
                .debug_selector(|| "Create in".to_owned())
                .bg(rgb(if p.stage == ui::theme::DARK.stage {
                    0x09090b
                } else {
                    p.stage
                }))
                .role(Role::ComboBox)
                .opener(
                    open,
                    cx.listener(|v, _, w, cx| {
                        v.picker.open = false;
                        w.focus(&v.button, cx);
                        cx.notify()
                    }),
                )
                .aria_value(label.clone())
                .w_full()
                .h(px(42.))
                .px(px(12.))
                .gap(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if self.invalid {
                    0xe7000b
                } else if open {
                    p.ink
                } else {
                    p.rail
                }))
                .when_some(selected, |d, i| d.child(i.icon(p, 16.)))
                .child(
                    text(
                        label,
                        14.,
                        20.,
                        if selected.is_some() {
                            p.ink
                        } else if p.stage == ui::theme::DARK.stage {
                            0x52525c
                        } else {
                            0x99a1af
                        },
                    )
                    .flex_1()
                    .min_w_0()
                    .truncate(),
                )
                .when_some(selected.filter(|i| i.project.is_some()), |d, i| {
                    d.child(
                        text(i.group.clone(), 12., 16., p.quiet)
                            .max_w(relative(0.45))
                            .truncate(),
                    )
                })
                .child(icon(
                    if open {
                        r#"<path stroke-width="2.5" d="M5 15l7-7 7 7"/>"#
                    } else {
                        r#"<path stroke-width="2.5" d="M5 9l7 7 7-7"/>"#
                    },
                    12.,
                    p.muted,
                )),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, _, cx| {
                        view.update(cx, |v, cx| {
                            if v.anchor != bounds {
                                v.anchor = bounds;
                                if v.picker.open {
                                    cx.notify()
                                }
                            }
                        })
                    },
                )
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full(),
            );
        if !open {
            return root;
        }
        let rows = self.picker.rows();
        let search = self.picker.searchable();
        let mut list = col()
            .id("target-options")
            .role(Role::ListBox)
            .aria_label(if self.projects {
                "Workspaces and projects"
            } else {
                "Workspaces"
            })
            .min_h_0()
            .max_h(px(288.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let mut height = 0f32;
        if rows.is_empty() {
            height = 28.;
            let empty = if !self.items.is_empty() {
                "No match"
            } else if self.projects {
                "No workspaces or projects yet"
            } else {
                "No workspaces yet"
            };
            list = list.child(text(empty, 12., 16., p.muted).px(px(8.)).py(px(6.)))
        }
        let mut group = None;
        for (pos, (idx, _)) in rows.into_iter().enumerate() {
            let item = &self.items[idx];
            if group != Some(&item.group_id) {
                group = Some(&item.group_id);
                height += 27.;
                list = list.child(
                    ui::rows::tracked(
                        &item.group.to_uppercase(),
                        10.,
                        0.5,
                        p.muted,
                        FontWeight::BOLD,
                    )
                    .px(px(8.))
                    .pt(px(8.))
                    .h(px(27.))
                    .flex_none()
                    .truncate(),
                )
            }
            height += 28.;
            let checked = idx == self.picker.selected;
            list = list.child(
                button(
                    ("target-row", idx),
                    item.label.clone(),
                    p,
                    cx.listener(move |v, _, w, cx| v.pick(idx, w, cx)),
                )
                .tab_stop(false)
                .role(Role::ListBoxOption)
                .aria_selected(checked)
                .flex_none()
                .h(px(28.))
                .gap(px(8.))
                .px(px(8.))
                .rounded(px(6.))
                .on_mouse_move(cx.listener(move |v, _, _, cx| {
                    if v.picker.active != Some(pos) {
                        v.picker.active = Some(pos);
                        cx.notify()
                    }
                }))
                .when(self.picker.active == Some(pos), |d| {
                    d.bg(rgb(if p.stage == ui::theme::DARK.stage {
                        0x27272a
                    } else {
                        0xf3f4f6
                    }))
                })
                .child(div().size(px(14.)).flex_none().when(checked, |d| {
                    d.child(icon(
                        r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
                        14.,
                        p.ink,
                    ))
                }))
                .child(item.icon(p, 14.))
                .child(
                    text(item.label.clone(), 12., 16., p.ink)
                        .font_weight(if checked {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .flex_1()
                        .truncate(),
                )
                .when(
                    item.project.as_ref().is_some_and(|v| v["archived"] == true),
                    |d| {
                        d.child(
                            text("Archived", 10., 15., p.muted).font_weight(FontWeight::SEMIBOLD),
                        )
                    },
                ),
            )
        }
        let area = ui::picker::place(
            self.anchor,
            Bounds::new(point(px(0.), px(0.)), w.viewport_size()),
            size(
                px(256.),
                px(10. + height.min(288.) + if search { 46. } else { 0. }),
            ),
            None,
            false,
        );
        let menu = col()
            .id("target-menu")
            .occlude()
            .w(area.size.width)
            .max_h(area.size.height)
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(12.))
            .shadow(ui::theme::shadow_lg())
            .p(px(4.))
            .on_mouse_down_out(cx.listener(|v, e: &MouseDownEvent, _, cx| {
                if !v.anchor.contains(&e.position) {
                    v.picker.open = false;
                    cx.notify()
                }
            }))
            .when(search, |d| d.child(self.search.clone()))
            .child(list);
        root = root.child(
            deferred(
                anchored()
                    .position(area.origin)
                    .snap_to_window()
                    .child(menu),
            )
            .with_priority(3),
        );
        root
    }
}

#[std::prelude::v1::test]
fn target_picker_keeps_only_the_current_archive_and_searches_by_team() {
    let data = json!({"workspaces":[{"id":"a","name":"Observatory"},{"id":"f","forkOfId":"a","name":"Fork"}],"projects":[{"id":"1","group":"North","title":"Sky","teamId":"n"},{"id":"2","group":"South","teamId":"s","title":"Light","archived":true}]});
    let targets = destinations(&data, "");
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].key, "a");
    assert_eq!(targets[1].key, "project:1");
    let all = destinations(&data, "project:2");
    assert_eq!(all.len(), 3);
    let mut picker = ui::picker::Picker::default();
    picker.items = all.iter().map(Destination::search_text).collect();
    picker.show();
    picker.query = "south".into();
    assert_eq!(picker.rows()[0].0, 2);
    picker.query = "SKY".into();
    assert_eq!(picker.rows()[0].0, 1);
    picker.query = "none".into();
    assert!(picker.rows().is_empty())
}
