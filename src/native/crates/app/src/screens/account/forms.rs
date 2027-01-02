// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Account editors, tabs and confirmation controls.
use super::*;

impl Page {
    pub fn field(&mut self, key: &str, label: &str, value: &str, cx: &mut Context<Self>) -> Div {
        self.input(key, label, value, ui::editor::Mode::Field, cx)
    }
    pub fn submit_field(
        &mut self,
        key: &str,
        label: &str,
        value: &str,
        cx: &mut Context<Self>,
        submit: fn(&mut Page, &mut Context<Page>),
    ) -> Div {
        let new = !self.fields.contains_key(key);
        let field = self.field(key, label, value, cx);
        if new {
            cx.subscribe(&self.fields[key], move |p, editor, event, cx| {
                if matches!(event, ui::editor::EditorEvent::Submit(_))
                    && !p.busy
                    && p.fields.values().any(|e| e == &editor)
                {
                    submit(p, cx);
                    cx.notify()
                }
            })
            .detach();
        }
        field
    }
    pub fn area(&mut self, key: &str, label: &str, value: &str, cx: &mut Context<Self>) -> Div {
        self.input(key, label, value, ui::editor::Mode::TextArea(6), cx)
    }
    pub(in crate::screens) fn input_editor(
        &mut self,
        key: &str,
        label: &str,
        value: &str,
        mode: ui::editor::Mode,
        cx: &mut Context<Self>,
    ) -> (gpui::Entity<ui::editor::Editor>, bool) {
        let new = !self.fields.contains_key(key);
        if new {
            self.originals.insert(key.into(), value.to_owned());
        }
        let editor = self
            .fields
            .entry(key.into())
            .or_insert_with(|| {
                cx.new(|cx| {
                    let mut e = ui::editor::Editor::new(mode, label, self.p, cx);
                    e.set_value(value, cx);
                    e
                })
            })
            .clone();
        if new && key == "issueKey" {
            cx.subscribe(&editor, |_, editor, event, cx| {
                if matches!(event, ui::editor::EditorEvent::Changed) {
                    let key = super::super::team_settings::normalize_key(editor.read(cx).value());
                    if editor.read(cx).value() != key {
                        editor.update(cx, |e, cx| e.set_value(&key, cx));
                    }
                    cx.notify();
                }
            })
            .detach();
        }
        if new
            && matches!(
                key,
                "name"
                    | "title"
                    | "description"
                    | "confirm"
                    | "confirmation"
                    | "confirm-move"
                    | "find-issue"
                    | "find-doc"
                    | "mission"
                    | "url"
                    | "property-search"
                    | "repo"
                    | "content"
            )
        {
            cx.subscribe(&editor, |_, _, event, cx| {
                if matches!(event, ui::editor::EditorEvent::Changed) {
                    cx.notify()
                }
            })
            .detach();
        }
        let original = self.originals.entry(key.into()).or_default();
        let conflict = editor.update(cx, |e, cx| {
            e.disabled = self.busy;
            e.error = (self.error == format!("Enter {key}.")).then(|| self.error.clone());
            e.palette = self.p;
            if *original != value {
                if e.value() == original {
                    e.set_value(value, cx);
                } else if e.value() != value {
                    return true;
                }
                *original = value.to_owned();
            }
            false
        });
        (editor, conflict)
    }
    pub(in crate::screens) fn input(
        &mut self,
        key: &str,
        label: &str,
        value: &str,
        mode: ui::editor::Mode,
        cx: &mut Context<Self>,
    ) -> Div {
        let (editor, conflict) = self.input_editor(key, label, value, mode, cx);
        col()
            .min_w_0()
            .gap(px(8.))
            .child(if key == "confirm-move" {
                move_all::rich(
                    self,
                    &[
                        ("Type ", false),
                        (s(&self.data["plan"]["name"]), true),
                        (" to confirm.", false),
                    ],
                )
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(self.p.quiet))
                .font_weight(FontWeight::MEDIUM)
            } else if matches!(key, "confirm" | "confirmation") {
                line(label.to_owned(), 12., 16., self.p.quiet).font_weight(FontWeight::MEDIUM)
            } else {
                ui::typography::Style::Label.text(label.to_owned(), self.p)
            })
            .child(editor)
            .when(conflict, |d| d.child(self.server_value(value)))
    }
    /// What somebody else saved meanwhile, under the text that would replace it.
    pub(in crate::screens) fn server_value(&self, value: &str) -> Div {
        self.help(format!("Current server value · {value}"))
    }
    pub(in crate::screens) fn edited(&self, key: &str, cx: &Context<Self>) -> bool {
        self.fields.get(key).is_some_and(|editor| {
            self.originals
                .get(key)
                .is_some_and(|original| original != editor.read(cx).value())
        })
    }
    pub fn value(&self, key: &str, cx: &Context<Self>) -> String {
        self.fields
            .get(key)
            .map(|v| v.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }
    pub fn set_mode(&mut self, mode: &str) {
        if mode == "delete"
            && let Some(data) = self.data.as_object_mut()
        {
            data.remove("subscriptions");
            data.remove("cancelErrors");
        }
        self.mode = mode.into();
        self.project_menu = None;
        self.property_fields.clear();
        self.project_submit = None;
        self.agent_panel = None;
        self.error.clear();
        self.message.clear();
        self.choices.retain(|k, _| {
            k.starts_with("filter:") || matches!(k.as_str(), "q" | "period" | "skill" | "path")
        });
        self.selects.clear();
        self.originals.clear();
        self.fields.clear()
    }
    pub fn choose(&self, label: &str, mode: &str, cx: &Context<Self>) -> Div {
        let mode = mode.to_owned();
        let style = match mode.as_str() {
            "delete" => ui::forms::Action::QuietDanger,
            "" => ui::forms::Action::Cancel,
            _ => ui::forms::Action::Primary,
        };
        self.action(style, false, label, cx, move |p, _, _| p.set_mode(&mode))
    }
    pub fn refresh(&mut self) {
        self.team_changed = false;
        self.set_mode("");
        self.invalidate_reads();
        self.message = "Saved".into();
    }
    pub fn saved(p: &mut Self, _: Value, _: &mut Context<Self>) {
        p.refresh()
    }
    pub fn copy(&self, label: &str, value: String, _cx: &Context<Self>) -> Div {
        let index = self.serial.get();
        self.serial.set(index + 1);
        let c = ui::forms::Action::Primary.colors(self.p);
        let p = Palette {
            hover: c.hover,
            ..self.p
        };
        div().flex().child(
            ui::copy::button(("account-action", index), label, value, p)
                .ink(c.ink)
                .caption(label)
                .h(px(38.))
                .px(px(20.))
                .bg(rgb(c.fill))
                .text_color(rgb(c.ink))
                .font_weight(FontWeight::SEMIBOLD),
        )
    }
    pub fn toggle(&self, key: &str, label: &str, on: bool, cx: &Context<Self>) -> Div {
        let key = key.to_owned();
        self.button(
            &format!("{} {label}", if on { "✓" } else { "○" }),
            cx,
            move |p, _, _| {
                p.choices.insert(key.clone(), (!on).to_string());
            },
        )
    }
    pub fn checked(&self, key: &str, default: bool) -> bool {
        self.choices.get(key).map_or(default, |s| s == "true")
    }
    pub fn tabs(&self, tabs: &[(&str, &str)], current: &str, body: Div, cx: &Context<Self>) -> Div {
        let mut menu = col()
            .gap(px(4.))
            .flex_shrink_0()
            .when(!self.small, |d| d.w(px(192.)));
        let path = self.path.split(['?', '#']).next().unwrap_or_default();
        for (index, &(id, name)) in tabs.iter().enumerate() {
            let active = current == id;
            let danger = id == "danger";
            let target = format!("{path}?tab={id}");
            if danger {
                menu = menu.child(div().h(px(1.)).my(px(16.)).bg(rgb(self.p.line)))
            }
            let ink = if active {
                if self.dark && !danger {
                    0x18181b
                } else {
                    0xffffff
                }
            } else if danger {
                if self.dark { 0xff8082 } else { 0xc10007 }
            } else {
                self.p.control_text()
            };
            let palette = self.p.on(if danger {
                ui::theme::Interaction::Danger
            } else {
                ui::theme::Interaction::Menu
            });
            let svg = super::super::account_icons::path(id);
            let tab = if active {
                div()
            } else {
                ui::motion::control(palette, 4.).hover(|s| s)
            };
            let tab = tab.id(format!("settings-tab-{id}"));
            #[cfg(test)]
            let tab = ui::rows::watch_target(tab, name.to_owned());
            menu = menu.child(
                tab.role(Role::Tab)
                    .aria_selected(active)
                    .focus_visible(ui::rows::focus_ring)
                    .on_key_down(ui::rows::tab_arrows(index, tabs.len()))
                    .aria_label(name.to_owned())
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .h(px(36.))
                    .gap(px(12.))
                    .px(px(16.))
                    .rounded(px(4.))
                    .when(active, |d| {
                        d.bg(rgb(if danger {
                            0xe7000b
                        } else if self.dark {
                            0xffffff
                        } else {
                            self.p.ink
                        }))
                        .shadow(palette.settings_shadow())
                    })
                    .child(ui::icons::icon(
                        &format!("<path stroke-width=\"2\" d=\"{svg}\"/>"),
                        16.,
                        ink,
                    ))
                    .child(ui::rows::tracked(
                        &name.to_uppercase(),
                        10.,
                        1.,
                        ink,
                        FontWeight::BOLD,
                    ))
                    .when(id == "invitations", |d| {
                        let count = list(&self.data["pending"]["invitations"]).len();
                        d.when(count > 0, |d| {
                            d.child(
                                line(count.to_string(), 10., 16., ink)
                                    .font_weight(FontWeight::BOLD)
                                    .px(px(6.))
                                    .rounded_full()
                                    .bg(gpui::rgba(0x80808033)),
                            )
                        })
                    })
                    .on_click(cx.listener(move |p, _, _, cx| p.go(&target, cx))),
            );
        }
        div()
            .flex()
            .when(self.small, |d| d.flex_col())
            .gap(px(32.))
            .child(menu)
            .child(
                self.card()
                    .debug_selector(|| "settings-panel".into())
                    .flex_1()
                    .min_w_0()
                    .min_h(px(500.))
                    .child(body),
            )
    }
}

impl Page {
    pub fn required(&mut self, key: &str, cx: &Context<Self>) -> Option<String> {
        let v = self.value(key, cx);
        if v.is_empty() {
            self.error = format!("Enter {key}.");
            None
        } else {
            Some(v)
        }
    }
    pub fn confirm_with(
        &self,
        label: &str,
        id: &str,
        title: &'static str,
        message: String,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Div {
        use ui::confirmation::{Confirmation, Variant};
        if self.mode == id {
            let key = id.to_owned();
            let variant = Variant::Danger;
            let prompt = Confirmation::new(variant, title, self.p, self.tight);
            let content = prompt.prompt(
                message,
                match label {
                    "Stop syncing" => "Stop",
                    "Unlink task" => "Unlink",
                    _ => label,
                },
                self.busy,
                cx,
                super::super::account_delete::dismiss,
                move |p, cx| {
                    if p.mode == key && !p.busy {
                        act(p, cx)
                    }
                },
            );
            self.question.set(Some((title, content)));
        }
        if label == "Disconnect"
            && id.starts_with("disconnect-")
            && self.query("tab") == "connections"
        {
            let id = id.to_string();
            return div().child(
                ui::rows::pressable(id.clone(), title, self.p)
                    .size(px(20.))
                    .justify_center()
                    .child(ui::icons::icon(
                        r#"<path stroke-width="2.5" d="M6 6l12 12M18 6L6 18"/>"#,
                        12.,
                        self.p.muted,
                    ))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        if !p.busy {
                            p.set_mode(&id);
                            cx.notify();
                        }
                    })),
            );
        }
        if id == "leave" {
            return div().child(
                ui::forms::Action::Secondary
                    .render(
                        "leave-team",
                        label,
                        self.p,
                        self.busy,
                        cx.listener(|p, _, _, cx| {
                            p.set_mode("leave");
                            cx.notify()
                        }),
                    )
                    .when(self.small, |d| d.w_full()),
            );
        }
        self.choose(label, id, cx)
    }
}
