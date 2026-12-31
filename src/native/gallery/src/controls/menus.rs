// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

struct Tip(String, Palette);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(4.))
            .bg(rgb(self.1.ink))
            .text_color(rgb(self.1.stage))
            .text_size(px(12.))
            .max_w(px(260.))
            .child(self.0.clone())
    }
}

fn measure(w: &Window, text: &str, size: f32, weight: u16) -> f32 {
    let run = gpui::TextRun {
        len: text.len(),
        font: face(false, weight),
        color: rgb(0).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    w.text_system()
        .shape_line(text.to_owned().into(), px(size), &[run], None)
        .width
        .into()
}
fn clipped(
    w: &Window,
    id: &'static str,
    text: &str,
    width: f32,
    size: f32,
    weight: u16,
    p: Palette,
) -> Stateful<Div> {
    let cell = div()
        .id(id)
        .min_w_0()
        .truncate()
        .font(face(false, weight))
        .text_size(px(size))
        .child(text.to_owned());
    if measure(w, text, size, weight) <= width {
        return cell;
    }
    let full = text.to_owned();
    cell.tooltip(move |_, cx| cx.new(|_| Tip(full.clone(), p)).into())
}

impl Controls {
    pub(super) fn reveal(&self) {
        if let Some(i) = self.picker.active {
            self.list.scroll_to_item(i)
        }
    }

    pub(super) fn picker(&self, tool: bool, window: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let view = window.viewport_size();
        let label = self.picker.label();
        let text_width = measure(window, &label, 12., 400);
        let trigger_width = (text_width + 36.).min(192.);
        let anchor = if tool {
            rect(16., f32::from(view.height) - 56., 28., 28.)
        } else {
            rect(16., 528., trigger_width, 32.)
        };
        let trigger = self
            .control(Action::Picker, Role::Button, "Workspace", cx)
            .w(anchor.size.width)
            .h(anchor.size.height)
            .aria_expanded(self.picker.open)
            .capture_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, w, cx| {
                let k = &ev.keystroke;
                if this.state == "disabled" {
                    return;
                }
                if k.modifiers.control || k.modifiers.platform || k.modifiers.alt {
                    return;
                }
                if this.picker.open {
                    this.picker
                        .key(k.key_char.as_deref().unwrap_or(&k.key), Instant::now());
                    if k.key != "tab" {
                        w.prevent_default();
                        cx.stop_propagation()
                    }
                    this.reveal();
                } else if k.key == "down" || k.key == "up" {
                    this.picker.show();
                    this.reveal();
                }
                cx.notify()
            }));
        let trigger = if tool {
            trigger
                .rounded(px(6.))
                .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                .child(icon(MENU, 14., p.quiet))
        } else {
            let path = if self.picker.open {
                r#"<path d="M5 15l7-7 7 7"/>"#
            } else {
                r#"<path d="M19 9l-7 7-7-7"/>"#
            };
            trigger
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(p.line))
                .gap(px(6.))
                .px(px(8.))
                .text_color(rgb(if self.dark { 0xe4e4e7 } else { 0x364153 }))
                .hover(|s| s.border_color(rgb(p.rail)))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .child(icon(path, 12., p.muted))
        };
        let mut out = at(0., 0.)
            .size_full()
            .child(at(16., anchor.top().into()).child(trigger));
        if !self.picker.open {
            return out;
        }
        let rows = self.picker.rows();
        let searchable = self.picker.searchable();
        let chrome = if searchable { 44. } else { 10. };
        let sep = rows.iter().position(|(i, _)| *i >= self.picker.items.len());
        let content = 28. * rows.len().max(1) as f32 + if sep.is_some() { 9. } else { 0. };
        let area = if self.preview {
            window.fully_visible_bounds()
        } else {
            Rect::new(Default::default(), view)
        };
        let composer = tool.then(|| rect(16., 0., f32::from(view.width) - 32., view.height.into()));
        let pos = place(
            anchor,
            area,
            size(px(256.), px(chrome + content.min(256.))),
            composer,
            false,
        );
        let mut popup = self
            .popup(pos)
            .id("item-popup")
            .debug_selector(|| "item-popup".into())
            .p(px(4.))
            .on_mouse_down_out(cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                if !anchor.contains(&ev.position) {
                    this.picker.open = false;
                    cx.notify()
                }
            }));
        if searchable {
            let empty = self.picker.query.is_empty();
            popup = popup.child(
                div()
                    .id("search")
                    .role(Role::TextInput)
                    .aria_label("Search")
                    .aria_value(self.picker.query.clone())
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(px(30.))
                    .mb(px(4.))
                    .border_1()
                    .border_color(rgb(p.muted))
                    .rounded(px(6.))
                    .bg(rgb(if self.dark { 0x212124 } else { p.hover }))
                    .px(px(8.))
                    .text_color(rgb(if empty { p.muted } else { p.ink }))
                    .child(if empty {
                        "Search".to_string()
                    } else {
                        self.picker.query.clone()
                    }),
            );
        }
        let mut list = div()
            .when(content > f32::from(pos.size.height) - chrome, |el| {
                el.pr(px(6.))
            })
            .id("options")
            .role(Role::ListBox)
            .aria_label("Workspace")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.list);
        if rows.is_empty() {
            list = list.child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .text_color(rgb(p.muted))
                    .child("No match"),
            )
        }
        for (i, (index, label)) in rows.into_iter().enumerate() {
            let checked = self.picker.checked(index);
            let active = self.picker.active == Some(i);
            let detail = self.preview && index == 1;
            let room = f32::from(pos.size.width)
                - 26.
                - if content > f32::from(pos.size.height) - chrome {
                    6.
                } else {
                    0.
                };
            let label_width = if detail { room * 0.55 } else { room - 22. };
            let label_cell = clipped(
                window,
                "name",
                label,
                label_width,
                12.,
                if checked { 600 } else { 500 },
                p,
            )
            .when(detail, |e| e.w(px(label_width)).flex_none());
            let mut option = div()
                .id(("option", index))
                .role(Role::ListBoxOption)
                .aria_label(label.to_string())
                .aria_selected(checked)
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .h(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_color(rgb(p.button))
                .font(face(false, if checked { 600 } else { 500 }))
                .when(active, |el| {
                    el.aria_active_descendant()
                        .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                })
                .child(
                    div()
                        .w(px(14.))
                        .flex_none()
                        .when(checked, |el| el.child(icon(CHECK, 14., p.ink))),
                )
                .child(label_cell)
                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                    this.picker.active = Some(i);
                    cx.notify()
                }))
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.picker.pick(index);
                    w.focus(&this.trigger, cx);
                    cx.notify()
                }));
            if detail {
                option = option.child(
                    clipped(
                        window,
                        "detail",
                        "Assigned to a workspace member",
                        room - label_width - 30.,
                        11.,
                        400,
                        p,
                    )
                    .flex_1()
                    .text_color(rgb(p.muted)),
                )
            }
            let mut row = div();
            if sep == Some(i) {
                row = row.child(div().my(px(4.)).h(px(1.)).bg(rgb(p.line)))
            }
            list = list.child(row.child(option));
        }
        let height = (f32::from(pos.size.height) - chrome).max(0.);
        popup = popup.child(list);
        if height < content {
            popup = popup.child(self.scrollbar(height, content, chrome - 5., cx))
        }
        out = out.child(popup);
        out
    }

    fn scrollbar(&self, height: f32, content: f32, top: f32, cx: &Context<Self>) -> Stateful<Div> {
        let offset = f32::from(-self.list.offset().y);
        let ratio = height / content;
        let dark = self.dark;
        div()
            .absolute()
            .right(px(4.))
            .top(px(top + ratio * offset))
            .id("thumb")
            .debug_selector(|| "thumb".into())
            .role(Role::ScrollBar)
            .aria_label("Scroll choices")
            .aria_numeric_value(offset as f64)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value((content - height) as f64)
            .w(px(6.))
            .h(px(height * ratio))
            .rounded_full()
            .bg(rgb(if dark { 0x3f3f46 } else { 0xe5e7eb }))
            .hover(move |s| s.bg(rgb(if dark { 0x52525b } else { 0xd1d5db })))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseDownEvent, _, cx| {
                    this.thumb_drag = Some((e.position.y, this.list.offset().y));
                    cx.stop_propagation()
                }),
            )
            .child(gpui::canvas(|_, _, _| (), {
                let view = cx.entity().downgrade();
                move |_, _, window, _| {
                    window.on_mouse_event(move |ev: &gpui::MouseMoveEvent, phase, _, cx| {
                        if !phase.capture() {
                            return;
                        }
                        let _ = view.update(cx, |this, cx| {
                            if let Some((y, start)) = this.thumb_drag {
                                if ev.pressed_button != Some(MouseButton::Left) {
                                    this.thumb_drag = None;
                                    return;
                                }
                                let offset = (start - (ev.position.y - y) / ratio)
                                    .clamp(px(height - content), px(0.));
                                this.list.set_offset(gpui::point(px(0.), offset));
                                cx.notify();
                            }
                        });
                    })
                }
            }))
    }

    fn popup(&self, pos: Rect) -> Div {
        let p = self.palette();
        at(pos.left().into(), pos.top().into())
            .flex()
            .flex_col()
            .w(pos.size.width)
            .h(pos.size.height)
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(if self.dark { p.rail } else { p.line }))
            .rounded(px(12.))
            .shadow(vec![
                BoxShadow::new(
                    px(0.),
                    px(12.),
                    rgba(if self.dark { 0x00000099 } else { 0x0000002e }).into(),
                )
                .blur_radius(px(32.))
                .spread_radius(px(-8.)),
            ])
    }

    // The isolated gallery uses local task titles. The host will supply
    // the already permission-filtered results when the composer is ported.
    pub(super) fn search_tasks(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.wait_choices.items = (1..=32)
            .map(|i| format!("Task {i}"))
            .filter(|s| !self.blockers.contains(s))
            .collect();
        self.wait_choices.show();
        w.focus(&self.wait_search, cx);
        cx.notify()
    }
    fn add_task(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let title = self.wait_choices.items[index].clone();
        self.blockers.push(title);
        if self.blockers.len() == 20 {
            w.focus(&self.trigger, cx);
            cx.notify()
        } else {
            self.search_tasks(w, cx)
        }
    }
    pub(super) fn wait(&self, window: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let wide = w >= 672.;
        let count = self.blockers.len();
        let width = if count == 0 {
            28.
        } else if count < 10 {
            38.5
        } else {
            45.
        };
        let anchor = rect(16., h - 56., width, 28.);
        let amber = if self.dark { 0xffb900 } else { 0xbb4d00 };
        let trigger = self
            .control(Action::Wait, Role::Button, "Wait for other tasks", cx)
            .aria_expanded(self.wait_open)
            .aria_description(format!("{count} tasks"))
            .gap(px(4.))
            .w(px(width))
            .h(px(28.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(if count == 0 {
                p.rail
            } else if self.dark {
                0x973c00
            } else {
                0xfee685
            }))
            .bg(rgb(if count == 0 {
                p.line
            } else if self.dark {
                0x36221a
            } else {
                0xfffbeb
            }))
            .child(icon(WAIT, 14., if count == 0 { p.quiet } else { amber }))
            .when(count > 0, |el| {
                el.text_size(px(10.))
                    .font(face(false, 700))
                    .text_color(rgb(amber))
                    .child(count.to_string())
            });
        let out = div().size_full().child(at(16., h - 56.).child(trigger));
        if !self.wait_open {
            return out;
        }
        let list_height = (count as f32 * 24.).min(128.);
        let matches = self.wait_choices.rows();
        let shown = matches.len().clamp(1, 8);
        let height = 96.75
            + list_height
            + if count < 20 {
                34. + 28. * shown as f32
            } else {
                0.
            };
        let pos = if self.preview {
            place(
                anchor,
                window.fully_visible_bounds(),
                gpui::size(px(if wide { 340. } else { 420. }), px(height)),
                Some(rect(16., 0., w - 32., h)),
                false,
            )
        } else if wide {
            rect(16., h - 68. - height, 340., height)
        } else {
            rect(16., h - 28. - height, w - 32., height)
        };
        let mut chosen = div()
            .pr(px(if list_height >= 128. { 6. } else { 0. }))
            .id("chosen")
            .overflow_y_scroll()
            .flex_none()
            .h(px(list_height))
            .mb(px(8.))
            .track_scroll(&self.list);
        for (i, title) in self.blockers.iter().enumerate() {
            chosen = chosen.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .h(px(24.))
                    .child(div().rounded_full().size(px(6.)).bg(rgb(p.muted)))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .font(face(false, 500))
                            .text_color(rgb(p.button))
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .id(("remove", i))
                            .debug_selector(move || format!("delete-{i}"))
                            .role(Role::Button)
                            .aria_label(format!("Do not wait for {title}"))
                            .focusable()
                            .tab_stop(true)
                            .child(icon(r#"<path d="M6 18L18 6M6 6l12 12"/>"#, 12., p.muted))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.blockers.remove(i);
                                this.search_tasks(w, cx)
                            })),
                    ),
            );
        }
        let mut popup = self
            .popup(pos)
            .border_color(rgb(p.line))
            .id("wait-menu")
            .debug_selector(|| "wait-popup".into())
            .p(px(16.))
            .overflow_y_scroll()
            .on_mouse_down_out(cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                if !anchor.contains(&ev.position) {
                    this.wait_open = false;
                    cx.notify()
                }
            }))
            .child(
                div()
                    .flex_none()
                    .text_size(px(10.))
                    .line_height(px(15.))
                    .font(face(false, 700))
                    .text_color(rgb(p.quiet))
                    .pb(px(8.))
                    .mb(px(8.))
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .child("WAIT FOR"),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(10.))
                    .line_height(px(13.75))
                    .text_color(rgb(p.muted))
                    .mb(px(8.))
                    .child("No agent is given this task until these are completed."),
            )
            .child(chosen)
            .when(count > 5, |el| {
                el.child(
                    self.scrollbar(list_height, 24. * count as f32, 71., cx)
                        .right(px(16.)),
                )
            });
        if count < 20 {
            let search = &self.wait_choices;
            let input = div()
                .id("blocker-search")
                .role(Role::TextInput)
                .aria_label("Search tasks")
                .aria_value(search.query.clone())
                .track_focus(&self.wait_search)
                .tab_stop(true)
                .flex_none()
                .border_1()
                .border_color(rgb(p.line))
                .rounded(px(6.))
                .px(px(8.))
                .py(px(6.))
                .text_color(rgb(if search.query.is_empty() {
                    p.muted
                } else {
                    p.ink
                }))
                .child(if search.query.is_empty() {
                    "Search tasks by title or ID".into()
                } else {
                    search.query.clone()
                })
                .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, w, cx| {
                    let k = &e.keystroke;
                    if k.key == "enter" {
                        let search = &this.wait_choices;
                        if let Some(index) = search
                            .active
                            .and_then(|i| search.rows().get(i).map(|r| r.0))
                        {
                            this.add_task(index, w, cx)
                        }
                    } else if !k.modifiers.modified() {
                        this.wait_choices
                            .key(k.key_char.as_deref().unwrap_or(&k.key), Instant::now());
                    }
                    cx.notify()
                }));
            let mut list = div()
                .id("tasks")
                .role(Role::ListBox)
                .aria_label("Tasks")
                .mt(px(4.))
                .flex_none()
                .max_h(px(224.))
                .overflow_y_scroll();
            for (i, (index, title)) in matches.into_iter().enumerate() {
                let active = search.active == Some(i);
                list = list.child(
                    div()
                        .id(("task", index))
                        .debug_selector(move || format!("task-{index}"))
                        .role(Role::ListBoxOption)
                        .aria_label(title.to_string())
                        .aria_selected(active)
                        .h(px(28.))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .when(active, |el| {
                            el.bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                        })
                        .child(title.to_string())
                        .on_mouse_move(cx.listener(move |this, _, _, cx| {
                            this.wait_choices.active = Some(i);
                            cx.notify()
                        }))
                        .on_click(cx.listener(move |this, _, w, cx| this.add_task(index, w, cx))),
                );
            }
            if search.active.is_none() {
                list = list.child(
                    div()
                        .px(px(8.))
                        .py(px(6.))
                        .text_color(rgb(p.muted))
                        .child("No open task found"),
                )
            }
            popup = popup.child(input).child(list);
        }
        out.child(popup)
    }
}
