// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Buttons, fields, lists and dialogs shared by operation screens.
use super::*;

impl Ops {
    pub(super) fn action(
        &self,
        key: impl Into<String>,
        label: impl Into<String>,
        cx: &Cx,
        f: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Row {
        let label = label.into();
        self.labelled_action(key, label.clone(), cx, f)
            .when(!label.is_empty(), |d| d.child(label))
    }

    /// For controls that draw their own contents.
    pub(super) fn labelled_action(
        &self,
        key: impl Into<String>,
        label: impl Into<String>,
        cx: &Cx,
        f: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Row {
        let label = label.into();
        let weak = cx.weak_entity();
        let key = key.into();
        let mut palette = self.p;
        if !self.tab.is_empty() && self.tab == key && matches!(self.key, "V006" | "V011" | "V029") {
            palette.interaction = ui::theme::Interaction::Selected;
        } else if key == "Stop" || key == "delete" || key.starts_with("delete-") {
            palette.interaction = ui::theme::Interaction::Danger;
        } else if key.starts_with("primary-")
            || (self.key == "V011" && key == "copy")
            || (self.key == "V017"
                && (self.tab == key
                    || (self.tab.is_empty() && key == "Sessions")
                    || key.starts_with("term-")))
        {
            palette.hover = if palette.stage == ui::theme::DARK.stage {
                0xe4e4e7
            } else {
                0x1e2939
            }
        }
        button(key, label.clone(), palette, move |_, _, cx| {
            cx.stop_propagation();
            let _ = weak.update(cx, |o, cx| {
                if !o.busy {
                    f(o, cx);
                    cx.notify()
                }
            });
        })
        .px(px(8.))
        .h(px(32.))
        .flex_none()
        .gap(px(6.))
        .justify_center()
        .font_weight(FontWeight::SEMIBOLD)
    }
    pub(super) fn primary(
        &self,
        label: &str,
        cx: &Cx,
        f: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Row {
        let add = label.starts_with('+');
        let title = label.trim_start_matches('+').trim().to_uppercase();
        self.action(format!("primary-{label}"), "", cx, f)
            .debug_selector(|| "ops-create".into())
            .aria_label(if title.is_empty() {
                "Create".to_owned()
            } else {
                title.clone()
            })
            .when(add, |d| d.child(icon(PLUS, 14., self.p.stage)))
            .when(add, |d| d.shadow(ui::theme::shadow_sm()))
            .when(!title.is_empty(), |d| {
                if add {
                    d.child(ui::rows::tracked(
                        &title,
                        10.,
                        1.,
                        self.p.stage,
                        FontWeight::BOLD,
                    ))
                } else {
                    d.child(title)
                }
            })
            .when(label == "+", |d| d.w(px(32.)))
            .gap(px(8.))
            .bg(rgb(self.p.ink))
            .text_color(rgb(self.p.stage))
            .text_size(px(10.))
            .font_weight(FontWeight::BOLD)
            .px(px(if label == "+" { 0. } else { 12. }))
            .rounded(px(4.))
    }
    pub(super) fn link(&self, label: impl Into<String>, path: impl Into<String>, cx: &Cx) -> Row {
        let path = path.into();
        let label = label.into();
        self.action(format!("{path}-{label}"), label, cx, move |o, cx| {
            o.go(path.clone(), cx)
        })
    }
    pub(super) fn field(
        &mut self,
        key: &str,
        label: &str,
        initial: &str,
        lines: u16,
        cx: &mut Cx,
    ) -> Entity<Editor> {
        let field = self.fields
            .entry(key.into())
            .or_insert_with(|| {
                let editor = cx.new(|cx| {
                    let mut e = Editor::new(
                        if lines > 1 {
                            Mode::TextArea(lines)
                        } else {
                            Mode::Field
                        },
                        label,
                        self.p,
                        cx,
                    );
                    if key == "name" && matches!(self.panel.as_str(), "New event" | "New workflow" | "Edit workflow") {
                        e.input_filter = Some(clean_identifier);
                        e.code_face = Some(ui::fonts::system_mono());
                    }
                    if matches!(key, "search" | "issue-search") {
                        e.inline = Some(ui::editor::Inline {size:12.,weight:FontWeight::NORMAL,line:16.,height:28.});
                    }
                    if key == "workflow-text" || (key=="body" && self.panel=="Step") {
                        e.code_face = Some(ui::fonts::system_mono());
                        e.on_field();
                        let (size, line) = if key == "workflow-text" { (12., 19.5) } else { (14., 20.) };
                        e.inline = Some(ui::editor::Inline {size,weight:FontWeight::NORMAL,line,height:line*f32::from(lines)});
                    }
                    e.placeholder=match (self.panel.as_str(),key) {
                        (_, "name") if matches!(self.key,"V010"|"V011")=>Some("agentrq/agentrq CI"),
                        ("Guidelines","guide")=>Some("The commit SHA, the failing job's name and a link to its log."),
                        ("Trigger","title")=>Some("Review the latest deploy"),
                        ("Trigger","body")=>Some("Look into the failed deploy below and open a fix.\n\n{{EVENT_PAYLOAD}}"),
                        ("Step","title")=>Some("Update the changelog"),
                        ("Step","body")=>Some("What should the agent do when this fires?"),
                        ("New workflow"|"Edit workflow","description")=>Some("What this workflow does"),
                        ("New workflow"|"Edit workflow","name")=>Some("release_pipeline"),
                        _=>None,
                    };
                    e.set_value(initial, cx);
                    e
                });
                let named = key == "name";
                let machine_field = self.key == "V017" && matches!(key, "name" | "id" | "command" | "program" | "limit");
                let gateway = key == "program";
                cx.subscribe(&editor, move |o, _, event, cx| match event {
                    EditorEvent::Changed => {
                        if named && o.name_error().is_some(){o.error.clear();}
                        o.selected = 0;
                        cx.notify()
                    }
                    EditorEvent::Submit(_) if machine_field && !o.busy && !o.navigation.has_dialog() => {
                        machine_detail::submit_field(o, gateway, cx)
                    }
                    // Enter in the name sends the form, as on the web.
                    EditorEvent::Submit(_) if named && !o.busy => match o.panel.as_str() {
                        "New event" => events::create(o, cx),
                        "New workflow" | "Edit workflow" => workflows::submit(o, cx),
                        _ => {}
                    },
                    _ => {}
                })
                .detach();
                editor
            })
            .clone();
        field.update(cx, |e, cx| e.set_label(label, cx));
        field
    }
    pub(super) fn input(
        &mut self,
        key: &str,
        label: &str,
        initial: &str,
        lines: u16,
        cx: &mut Cx,
    ) -> Div {
        col()
            .gap(px(5.))
            .child(text(label.to_owned(), 12., 16., self.p.quiet).font_weight(FontWeight::SEMIBOLD))
            .child(self.field(key, label, initial, lines, cx))
    }
    pub(super) fn val(&self, key: &str, cx: &App) -> String {
        self.fields
            .get(key)
            .map(|e| e.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }
    /// A list with nothing in it yet: what it holds, and the way to the first.
    pub(super) fn nothing_yet(
        &self,
        title: &'static str,
        about: &[(&str, bool)],
        first: Row,
    ) -> Stateful<Div> {
        col()
            .id("empty-actions")
            .debug_selector(|| "empty-actions".into())
            .items_center()
            .py(px(64.))
            .child(text(title, 14., 20., self.p.button).font_weight(FontWeight::SEMIBOLD))
            .child(
                example(about, 12., 20., self.p.quiet)
                    .debug_selector(|| "empty-about".into())
                    .mt(px(4.))
                    .max_w(px(448.))
                    .text_center(),
            )
            .child(first.mt(px(20.)))
    }
    pub(super) fn note(&self, msg: impl Into<SharedString>) -> Div {
        text(msg, 12., 18., self.p.quiet)
    }
    pub(super) fn title(
        &self,
        title: impl Into<SharedString>,
        sub: impl Into<SharedString>,
    ) -> Div {
        col()
            .flex_1()
            .gap(px(2.))
            .mr(px(4.))
            .child(
                ui::typography::page_title(title, self.narrow, false, self.p)
                    .line_height(px(32.))
                    .truncate(),
            )
            .child(text(sub, 12., 16., self.p.quiet).when(
                !self.narrow || matches!(self.key, "V007" | "V012" | "V030"),
                |d| d.truncate(),
            ))
    }
    pub(super) fn card(&self) -> Div {
        col()
            .border_1()
            .border_color(rgb(self.p.line))
            .rounded(px(12.))
            .p(px(16.))
            .gap(px(12.))
            .flex_none()
    }
    pub(super) fn detail_card(&self) -> Div {
        let dark = self.p.stage == ui::theme::DARK.stage;
        self.card().bg(rgb(self.p.stage)).border_color(rgb(if dark {
            self.p.line
        } else {
            0xf3f4f6
        }))
    }
    pub(super) fn detail_heading(
        &self,
        root: &str,
        path: &str,
        title: String,
        description: &str,
        cx: &Cx,
    ) -> Div {
        let size = if self.narrow { 18. } else { 24. };
        let h = 32.;
        col()
            .flex_1()
            .gap(px(4.))
            .child(
                line()
                    .gap(px(6.))
                    .h(px(h))
                    .debug_selector(|| "page-heading".into())
                    .font_weight(FontWeight::BLACK)
                    .text_size(px(size))
                    .line_height(px(h))
                    .child(
                        self.link("", path.to_owned(), cx)
                            .aria_label(root.to_owned())
                            .child(ui::rows::letterspaced(root, -size * 0.025))
                            .font_weight(FontWeight::BLACK)
                            .px_0()
                            .h(px(h))
                            .opacity(0.5),
                    )
                    .child(text("/", size, h, self.p.rail).font_weight(FontWeight::MEDIUM))
                    .child(
                        grow()
                            .font_family(ui::fonts::system_mono())
                            .font_weight(FontWeight::BLACK)
                            .truncate()
                            .child(
                                ui::rows::letterspaced(&title, -size * 0.025)
                                    .relative()
                                    .top(px(0.)),
                            ),
                    ),
            )
            .when(!description.is_empty(), |d| {
                d.child(text(description.to_owned(), 12., 16., self.p.quiet).truncate())
            })
    }
    pub(super) fn switches(&self, tabs: &[&'static str], events: bool, cx: &Cx) -> Div {
        let dark = self.p.stage == ui::theme::DARK.stage;
        let mut bar = line()
            .id("page-tabs")
            .role(Role::RadioGroup)
            .aria_label(if events {
                "Events or hooks"
            } else {
                "Sections"
            })
            .gap_0()
            .p(px(if events { 3. } else { 4. }))
            .border_1()
            .border_color(rgb(self.p.line))
            .bg(rgb(if dark { 0x09090b } else { 0xf3f4f6 }))
            .rounded(px(8.))
            .flex_none();
        if self.narrow && self.key == "V017" {
            bar = bar.w_full().flex_wrap();
        }
        for (i, &t) in tabs.iter().enumerate() {
            let active = if events {
                (self.key == "V007") == (i == 0)
            } else {
                self.tab == t || (i == 0 && self.tab.is_empty())
            };
            let label = if events {
                t.to_owned()
            } else {
                t.to_uppercase()
            };
            bar = bar.child(
                self.action(t, label, cx, move |o, cx| {
                    if events {
                        o.go(if i == 0 { "/events" } else { "/events/hooks" }.into(), cx)
                    } else if !active {
                        if o.workflow_dirty(cx) {
                            if t == "Graph" {
                                o.error = "Save or discard your text changes first.".into();
                                return;
                            }
                            o.error.clear();
                        } else {
                            o.close();
                        }
                        if o.key == "V006" {
                            o.fields.remove("search");
                            o.fields.remove("issue-search");
                        }
                        o.selected = 0;
                        o.tab = t.into()
                    }
                })
                .role(Role::RadioButton)
                .aria_toggled(if active {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .on_key_down(ui::rows::tab_arrows(i, tabs.len()))
                .h(px(if events { 24. } else { 29. }))
                .min_w(px(if events {
                    75.
                } else if t == "Configure" {
                    101.
                } else if t == "Triggers" {
                    92.
                } else if self.key == "V029" && t == "Graph" {
                    77.
                } else if self.key == "V029" && t == "Text" {
                    67.
                } else {
                    70.
                }))
                .text_size(px(10.))
                .text_color(rgb(if active {
                    self.p.ink
                } else if dark {
                    self.p.muted
                } else {
                    self.p.quiet
                }))
                .when(active, |d| {
                    d.when(
                        events || matches!(self.key, "V006" | "V011" | "V029"),
                        |d| {
                            d.border_1()
                                .border_color(rgb(if dark { 0x3f3f46 } else { 0xe5e7eb }))
                        },
                    )
                    .bg(rgb(if dark { 0x27272a } else { self.p.stage }))
                    .shadow(ui::theme::shadow_sm())
                }),
            )
        }
        div().child(bar)
    }
    pub(super) fn tabs(&self, tabs: &[&'static str], cx: &Cx) -> Div {
        line().child(
            self.switches(tabs, false, cx)
                .debug_selector(|| "ops-tabs".into()),
        )
    }
    pub(super) fn search(&mut self, what: &str, cx: &mut Cx) -> impl IntoElement + Styled + use<> {
        self.search_field("search", what, cx)
    }
    pub(super) fn search_field(
        &mut self,
        key: &'static str,
        what: &str,
        cx: &mut Cx,
    ) -> impl IntoElement + Styled + use<> {
        let editor = self.field(key, &format!("Search {what}"), "", 1, cx);
        let empty = editor.read(cx).value().is_empty();
        let focus = editor.focus_handle(cx);
        let p = self.p;
        line()
            .relative()
            .gap_0()
            .h(px(32.))
            .w(px(if self.narrow { 144. } else { 224. }))
            .rounded(px(8.))
            .overflow_hidden()
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .pl(px(10.))
            .child(icon(ui::icons::SEARCH, 14., p.muted))
            .child(
                grow()
                    .overflow_hidden()
                    .child(div().ml(px(8.)).child(editor.clone())),
            )
            .when(empty, |d| {
                d.child(
                    text("Search", 12., 16., p.muted)
                        .absolute()
                        .left(px(32.))
                        .cursor_text()
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| w.focus(&focus, cx)),
                )
            })
            .when(empty && !self.narrow, |d| {
                d.child(
                    text("/", 10., 14., p.muted)
                        .absolute()
                        .right(px(8.))
                        .w(px(16.))
                        .h(px(16.))
                        .text_center()
                        .border_1()
                        .border_color(rgb(p.line))
                        .rounded(px(4.)),
                )
            })
            .when(!empty, |d| {
                d.child(
                    self.action(format!("clear-{key}"), "×", cx, move |o, cx| {
                        o.fields[key].update(cx, |e, cx| e.set_value("", cx))
                    })
                    .aria_label("Clear search"),
                )
            })
            .map(|d| ui::editor::Frame(d, editor, ui::editor::Feedback::Search(p)))
    }
    pub(super) fn group(&self, label: &str, n: usize, hint: &str, cx: &Cx) -> Div {
        self.group_heading(label, n, hint, None, cx)
    }
    pub(super) fn group_heading(
        &self,
        label: &str,
        n: usize,
        hint: &str,
        mark: Option<Div>,
        cx: &Cx,
    ) -> Div {
        let key = label.to_owned();
        let folded = self.folded.contains(label);
        let label = run_heading(label);
        line()
            .mt(px(16.))
            .mb(px(2.))
            .child(
                self.action(key.clone(), "", cx, move |o, _| {
                    if !o.folded.remove(&key) {
                        o.folded.insert(key.clone());
                    }
                })
                .aria_label(format!("{label}, {n}"))
                .aria_expanded(!folded)
                .child(icon(
                    if folded {
                        r#"<path d="m9 6 6 6-6 6"/>"#
                    } else {
                        r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#
                    },
                    12.,
                    self.p.muted,
                ))
                .h(px(32.))
                .px(px(8.))
                .gap(px(8.))
                .children(mark)
                .child(
                    text(label.to_owned(), 12., 16., self.p.button)
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate(),
                )
                .child(text(n.to_string(), 12., 16., self.p.muted)),
            )
            .child(text(hint.to_owned(), 11., 16., self.p.muted).truncate())
    }
    pub(super) fn compact_count(&self, n: usize, shape: &'static str) -> Div {
        line().flex_none().gap(px(3.)).when(n > 0, |r| {
            r.child(self.note(n.to_string()))
                .child(icon(shape, 14., self.p.muted))
        })
    }
    pub(super) fn list_delete(&self, index: usize, v: &Value, cx: &Cx) -> Row {
        self.delete(v, cx).when(index != self.selected, |d| {
            d.opacity(0.)
                .group_hover("ops-row", |d| d.opacity(1.))
                .focus_visible(|d| d.opacity(1.))
        })
    }
    // Keep keyboard order in a separate buffer so rows can borrow their records.
    pub(super) fn entry(
        &self,
        links: &mut Vec<String>,
        path: String,
        record: &Value,
        cx: &Cx,
    ) -> Row {
        links.push(path.clone());
        self.link("", path, cx)
            .aria_label(
                record["name"]
                    .as_str()
                    .or_else(|| record["title"].as_str())
                    .unwrap_or("Open item")
                    .to_owned(),
            )
            .group("ops-row")
            .justify_start()
            .gap(px(12.))
            .font_weight(FontWeight::NORMAL)
            .w_full()
            .h(px(40.))
            .when(links.len() == self.selected, |d| d.bg(rgb(self.p.hover)))
    }
    pub(super) fn delete(&self, v: &Value, cx: &Cx) -> Row {
        self.delete_button(v, "Delete", cx)
    }
    pub(super) fn delete_button(&self, v: &Value, panel: &'static str, cx: &Cx) -> Row {
        let item = v.clone();
        let label = match self.key {
            "V006" if panel == "Delete trigger" => "Delete trigger",
            "V006" | "V007" => "Delete event",
            "V029" | "V030" => "Delete workflow",
            "V011" => "Delete registration",
            "V012" => "Delete hook",
            _ => "Delete",
        };
        self.action(format!("delete-{}", id(v)), "", cx, move |o, _| {
            o.open(panel, item.clone())
        })
        .aria_label(label)
        .tooltip(ui::tooltip::title(label))
        .w(px(32.))
        .child(icon(BIN, 14., self.p.muted))
    }
    pub(super) fn confirm(
        &self,
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
        submit: &str,
        cx: &Cx,
        run: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Div {
        use ui::confirmation::{Confirmation, Variant};
        let variant = match submit {
            "Restart" | "Update" | "Rotate" => Variant::Warning,
            "Confirm" => Variant::Neutral,
            _ => Variant::Danger,
        };
        let p = self.p;
        let title = title.into();
        let mut prompt = Confirmation::new(variant, title.clone(), p, self.narrow);
        if matches!(self.panel.as_str(), "Stop" | "Restart") {
            prompt = prompt.icon(machine_detail::session_icon(
                submit,
                if submit == "Stop" { 0xe7000b } else { p.ink },
            ));
        }
        let message: SharedString = message.into();
        let body = col().child(message).when(!self.error.is_empty(), |d| {
            d.child(
                text(self.error.clone(), 13., 20., 0xef4444)
                    .id("error")
                    .role(Role::Alert)
                    .aria_label(self.error.clone()),
            )
        });
        let content = prompt.prompt(
            body,
            submit,
            self.busy,
            cx,
            |o, _| o.close(),
            move |o, cx| {
                if !o.busy {
                    run(o, cx)
                }
            },
        );
        let card = col()
            .id("modal-body")
            .role(Role::Dialog)
            .aria_label(title)
            .map(|d| ui::scale::scroll(d, &self.dialog_scroll))
            .occlude()
            .max_w(px(448.))
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(p.line))
            .shadow(ui::theme::shadow_2xl())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(content);
        self.modal.replace(Some(
            div()
                .flex()
                .justify_center()
                .w_full()
                .max_h_full()
                .child(ui::overlay::dialog(card)),
        ));
        div()
    }

    pub(super) fn form(
        &self,
        title: impl Into<SharedString>,
        body: Div,
        submit: &str,
        cx: &Cx,
        f: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Div {
        let p = self.p;
        let title = title.into();
        let dark = p.stage == ui::theme::DARK.stage;
        let event = self.panel == "New event";
        let inset = if !self.narrow { 32. } else { 24. };
        let large = matches!(
            self.panel.as_str(),
            "New event" | "New workflow" | "Edit workflow" | "Step" | "Trigger"
        );
        let mut dialog = col()
            .id("modal-body")
            .role(Role::Dialog)
            .aria_label(title.clone())
            .map(|d| ui::scale::scroll(d, &self.dialog_scroll))
            .occlude()
            .w_full()
            .max_w(px(if large && !self.narrow && self.panel != "Step" {
                768.
            } else if large {
                512.
            } else {
                448.
            }))
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(4.))
            .shadow(ui::theme::shadow_2xl())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                line()
                    .flex_none()
                    .px(px(inset))
                    .pt(px(if self.narrow { 28. } else { 32. }))
                    .gap(px(16.))
                    .child(ui::typography::Style::Dialog.text(title, p).flex_1())
                    .child(
                        self.action("dismiss-form", "", cx, |o, _| o.close())
                            .aria_label("Close")
                            .when(self.narrow && self.panel == "Step", |d| d.mr(px(-10.)))
                            .child(icon(
                                r#"<path d="M6 18L18 6M6 6l12 12" stroke-width="2"/>"#,
                                16.,
                                p.muted,
                            )),
                    ),
            )
            .child(
                body.flex_none()
                    .px(px(inset))
                    .pt(px(if self.panel == "Step" { 12. } else { 8. }))
                    .pb(px(if self.narrow { 24. } else { 28. })),
            );
        if !self.error.is_empty() && self.name_error().is_none() {
            dialog = dialog.child(
                text(self.error.clone(), 13., 20., 0xef4444)
                    .px(px(24.))
                    .pb(px(16.)),
            );
        }
        self.modal.replace(Some(
            div()
                .child({
                    let card = dialog.child(
                        line()
                            .flex_none()
                            .px(px(if self.narrow { 16. } else { 20. }))
                            .gap(px(if self.narrow { 8. } else { 12. }))
                            .when(self.narrow, |d| d.flex_col_reverse().items_stretch())
                            .border_t_1()
                            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
                            .bg(rgb(if dark { 0x121215 } else { 0xfbfcfd }))
                            .py(px(12.))
                            .when(
                                (event
                                    || matches!(
                                        self.panel.as_str(),
                                        "Trigger" | "Guidelines" | "New workflow" | "Edit workflow"
                                    ))
                                    && !self.narrow,
                                |d| {
                                    d.child(
                                        text(
                                            if event || self.panel == "New workflow" {
                                                shortcut_hint!(
                                                    "",
                                                    enter,
                                                    " to create · Esc to cancel"
                                                )
                                            } else {
                                                shortcut_hint!(
                                                    "",
                                                    enter,
                                                    " to save · Esc to cancel"
                                                )
                                            },
                                            10.,
                                            15.,
                                            p.muted,
                                        )
                                        .flex_1(),
                                    )
                                },
                            )
                            .border_t_1()
                            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
                            .justify_end()
                            .child(ui::forms::Action::Cancel.render(
                                "cancel",
                                "Cancel",
                                p,
                                self.busy,
                                cx.listener(|o, _, _, cx| {
                                    o.close();
                                    cx.notify()
                                }),
                            ))
                            .child(ui::forms::Action::Primary.render(
                                "submit-form",
                                submit,
                                p,
                                self.busy,
                                cx.listener(move |o, _, _, cx| {
                                    cx.stop_propagation();
                                    if !o.busy {
                                        f(o, cx);
                                        cx.notify()
                                    }
                                }),
                            )),
                    );
                    if self.demo && self.item["showPicker"] == true {
                        card.into_any_element()
                    } else {
                        ui::overlay::dialog(card).into_any_element()
                    }
                })
                .flex()
                .justify_center()
                .w_full()
                .max_h_full(),
        ));
        div()
    }
}
