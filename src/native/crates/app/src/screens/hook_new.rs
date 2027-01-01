// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V010 · Hook manifest-driven registration editor.
use super::*;
pub(super) fn demo(_: &str) -> Value {
    let mut d = hooks::demo("");
    d["events"] = events::demo("")["events"].take();
    d
}
pub(super) async fn load(api: Api, _: &str) -> Result<Value> {
    let (hooks, events) = tokio::try_join!(get_hooks().send(&api), get_events().send(&api))?;
    Ok(json!({"hooks":hooks.hooks,"events":events.events}))
}
fn parse(input: &Value, raw: &str) -> Option<Value> {
    let number = |v: &str| v.parse::<serde_json::Number>().ok().map(Value::Number);
    match s(&input["type"]) {
        "number" => number(raw),
        "array" => raw
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|v| {
                if input["items"] == "number" {
                    number(v)
                } else {
                    Some(json!(v))
                }
            })
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        _ => Some(json!(raw)),
    }
}
fn display(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(display).collect::<Vec<_>>().join(", "),
        _ => v.to_string(),
    }
}
impl Ops {
    pub(super) fn secret(&mut self, key: String, label: &str, generate: bool, cx: &mut Cx) -> Div {
        let (focus, value, reveal) = self
            .secrets
            .entry(key.clone())
            .or_insert_with(|| (cx.focus_handle().tab_stop(true), String::new(), false));
        let agent_key = self.panel == "Sign in";
        let shown = if agent_key && value.is_empty() {
            "Paste it here".into()
        } else if *reveal {
            value.clone()
        } else {
            "•".repeat(value.chars().count())
        };
        let handle = focus.clone();
        let k = key.clone();
        let show = *reveal;
        let field = div()
            .id(format!("secret-{key}"))
            .track_focus(focus)
            .role(Role::PasswordInput)
            .focus_visible(|s| s.border_color(rgb(0x3584e4)))
            .aria_label(label.to_owned())
            .flex_1()
            .min_w_0()
            .border_1()
            .rounded(px(6.))
            .border_color(rgb(self.p.line))
            .p(px(10.))
            .h(px(38.))
            .truncate()
            .child(shown)
            .on_mouse_down(MouseButton::Left, move |_, w, cx| w.focus(&handle, cx))
            .on_key_down(cx.listener(move |o, e: &KeyDownEvent, _, cx| {
                let v = &mut o.secrets.get_mut(&k).unwrap().1;
                let key = &e.keystroke;
                match key.key.as_str() {
                    "tab" | "escape" => return,
                    "backspace" => {
                        v.pop();
                    }
                    "delete" => v.clear(),
                    "v" if key.modifiers.control || key.modifiers.platform => {
                        if let Some(t) = cx.read_from_clipboard().and_then(|v| v.text()) {
                            v.push_str(t.trim())
                        }
                    }
                    _ => {
                        if let Some(t) = &key.key_char {
                            v.push_str(t)
                        }
                    }
                }
                cx.stop_propagation();
                cx.notify()
            }));
        let k = key.clone();
        let mut controls = wrap().child(field).child(self.action(
            format!("show-{k}"),
            if agent_key {
                if show { "Hide key" } else { "Show key" }
            } else if show {
                "Hide"
            } else {
                "Show"
            },
            cx,
            move |o, _| o.secrets.get_mut(&k).unwrap().2 = !show,
        ));
        if generate {
            let k = key.clone();
            controls = controls
                .child(
                    self.action(format!("generate-{k}"), "Generate", cx, move |o, _| {
                        let mut bytes = [0u8; 32];
                        if getrandom::fill(&mut bytes).is_err() {
                            o.error = "Could not generate a secret.".into();
                            return;
                        }
                        let (_, v, reveal) = o.secrets.get_mut(&k).unwrap();
                        *v = bytes.iter().map(|b| format!("{b:02x}")).collect();
                        *reveal = true;
                    }),
                )
                .child(
                    self.action(format!("copy-{key}"), "Copy", cx, move |o, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(o.secrets[&key].1.clone()))
                    }),
                )
        }
        col()
            .gap(px(4.))
            .child(self.note(label.to_owned()))
            .child(controls)
    }
    pub(super) fn registration(&mut self, editing: bool, cx: &mut Cx) -> Div {
        let data = self.data.clone();
        let reg = &data["registration"];
        let mut form = self
            .card()
            .p(px(if self.narrow { 16. } else { 24. }))
            .gap(px(24.))
            .bg(rgb(self.p.stage))
            .shadow(ui::theme::shadow_sm())
            .child(
                col()
                    .gap(px(6.))
                    .child(text("Name *", 12., 16., self.p.ink).font_weight(FontWeight::BOLD))
                    .child(self.field("name", "agentrq/agentrq CI", s(&reg["name"]), 1, cx))
                    .child(text(
                        "Yours to tell registrations apart. The provider never sees it.",
                        11.,
                        16.,
                        self.p.quiet,
                    )),
            );
        let hooks = list(&data["hooks"]);
        if hooks.is_empty() {
            return form
                .child(col().gap(px(6.)).child(text("Hook *",12.,16.,self.p.ink).font_weight(FontWeight::BOLD))
                .child(self.note("No hook is available yet. Your server’s operator adds the built-in ones.")))
                .child(self.link("Back to Hooks", "/events/hooks", cx));
        }
        if !editing {
            let mut picker = col()
                .gap(px(8.))
                .child(text("Hook *", 12., 16., self.p.ink).font_weight(FontWeight::BOLD));
            for h in hooks {
                let k = id(h);
                let selected = self.item["hookId"] == k;
                picker = picker.child(
                    self.action(format!("hook-{k}"), "", cx, move |o, _| {
                        if selected {
                            return;
                        }
                        o.picker.clear();
                        o.fields.retain(|k, _| k == "name");
                        o.secrets.clear();
                        o.item = json!({"hookId":k});
                    })
                    .aria_label(name(h))
                    .justify_start()
                    .h(px(80.))
                    .border_1()
                    .border_color(rgb(if selected { self.p.ink } else { self.p.line }))
                    .rounded(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(13.))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(self.p.muted))
                            .when(selected, |d| d.bg(rgb(self.p.ink))),
                    )
                    .child(hooks::tile(h, s(&h["name"]), false, self.p))
                    .child(
                        col()
                            .flex_1()
                            .child(
                                text(name(h), 14., 20., self.p.ink)
                                    .font_family(ui::fonts::system_mono())
                                    .font_weight(FontWeight::BOLD)
                                    .truncate(),
                            )
                            .child(
                                self.note(format!(
                                    "{} · {}",
                                    s(&h["version"]),
                                    s(&h["description"])
                                ))
                                .max_h(px(36.))
                                .overflow_hidden(),
                            ),
                    )
                    .when(selected, |d| d.bg(rgb(self.p.hover))),
                )
            }
            form = form.child(picker)
        }
        let hook = hooks
            .iter()
            .find(|h| h["id"] == self.item["hookId"])
            .cloned()
            .unwrap_or_default();
        if !hook.is_null() {
            if editing {
                form = form.child(self.note(s(&hook["description"]).to_owned()));
            }
            for input in list(&hook["inputs"]) {
                let key = name(input);
                let field = format!("input-{key}");
                let label = input["label"].as_str().unwrap_or(&key);
                if input["secret"] == true {
                    form = form.child(self.secret(field, label, input["fromProvider"] != true, cx));
                    if list(&reg["secretsSet"]).contains(&input["name"]) {
                        form = form.child(self.note("Set. Leave blank to keep it."))
                    }
                } else if input["type"] == "boolean" {
                    if self.item[&field].is_null() {
                        self.item[&field] = json!(reg["inputs"][&key] == true)
                    }
                    let set = self.item[&field] == true;
                    form = form.child(self.action(
                        field.clone(),
                        format!("{} {label}", if set { "✓" } else { "○" }),
                        cx,
                        move |o, _| o.item[&field] = json!(!set),
                    ))
                } else {
                    form =
                        form.child(self.input(&field, label, &display(&reg["inputs"][&key]), 1, cx))
                }
            }
            if !list(&hook["events"]).is_empty() {
                form=form.child("Routes").child(self.note("Pick which of your events each request fires. One left unrouted is logged and fires nothing."));
                if list(&data["events"]).is_empty() {
                    form = form.child(self.link("Create an event", "/events", cx))
                }
                for ev in list(&hook["events"]) {
                    let key = name(ev);
                    let route = format!("route-{key}");
                    if self.item[&route].is_null() {
                        self.item[&route] = json!(s(&reg["routes"][&key]))
                    }
                    form = form
                        .child(self.options(&route, &key, "events", true, cx))
                        .child(self.note(s(&ev["description"]).to_owned()));
                    if list(&data["events"])
                        .iter()
                        .any(|v| v["id"] == self.item[&route] && v["allowAllCommands"] == true)
                    {
                        form = form.child(self.note("This event allows commands without approval."))
                    }
                }
            }
        }
        form.child(
            wrap()
                .when(self.narrow, |d| d.flex_col_reverse().items_stretch())
                .justify_end()
                .child(self.action("cancel", "CANCEL", cx, move |o, cx| {
                    if editing {
                        o.close()
                    } else {
                        o.go("/events/hooks".into(), cx)
                    }
                }))
                .child(self.primary(
                    if editing {
                        "Save changes"
                    } else {
                        "Create registration"
                    },
                    cx,
                    move |o, cx| {
                        let title = o.val("name", cx);
                        if title.is_empty() || title.chars().count() > 64 || hook.is_null() {
                            o.error = "Pick a hook and enter a name of up to 64 characters.".into();
                            return;
                        }
                        let mut inputs = json!({});
                        let mut routes = json!({});
                        for field in list(&hook["inputs"]) {
                            let key = name(field);
                            let k = format!("input-{key}");
                            if field["type"] == "boolean" {
                                inputs[&key] = json!(o.item[&k] == true);
                                continue;
                            }
                            let raw = if field["secret"] == true {
                                o.secrets[&k].1.trim().to_string()
                            } else {
                                o.val(&k, cx)
                            };
                            if raw.is_empty() {
                                if field["required"] == true
                                    && !list(&o.data["registration"]["secretsSet"])
                                        .contains(&field["name"])
                                {
                                    o.error = format!("{key} is required.");
                                    return;
                                }
                                continue;
                            }
                            let Some(parsed) = parse(field, &raw) else {
                                o.error = format!("Check the number in {key}.");
                                return;
                            };
                            inputs[&key] = parsed;
                        }
                        for ev in list(&hook["events"]) {
                            let key = name(ev);
                            let picked = s(&o.item[format!("route-{key}")]);
                            if !picked.is_empty() {
                                routes[&key] = json!(picked)
                            }
                        }
                        let req = HookRegistrationRequest {
                            name: Some(title),
                            hook_id: (!editing).then(|| id(&hook)),
                            inputs: Some(inputs),
                            routes: Some(routes),
                            ..Default::default()
                        };
                        if editing {
                            save!(o, cx, patch_hooks_registrations_id(&o.id, &req), Ops::saved)
                        } else {
                            save!(o, cx, post_hooks_registrations(&req), |o, d, cx| {
                                let created = if o.demo {
                                    hooks::demo("")["registrations"][0].clone()
                                } else {
                                    d
                                };
                                let key = id(&created);
                                if key.is_empty() {
                                    o.error = "The server did not return a registration ID.".into();
                                    return;
                                }
                                o.close();
                                let _ = o.owner.update(cx, |desktop, cx| {
                                    desktop.visit(format!("/events/hooks/{key}"));
                                    desktop.new_hook_url = created["urlWithToken"]
                                        .as_str()
                                        .map(|url| (key, url.to_owned()));
                                    cx.notify();
                                });
                            })
                        }
                    },
                )),
        )
    }
    pub(super) fn breadcrumb(&self, cx: &Cx) -> Div {
        line()
            .gap(px(3.))
            .text_size(px(11.))
            .text_color(rgb(self.p.muted))
            .child(
                self.link("Events", "/events", cx)
                    .px_0()
                    .h(px(16.5))
                    .font_weight(FontWeight::NORMAL),
            )
            .child("/")
            .child(
                self.link("Hooks", "/events/hooks", cx)
                    .px_0()
                    .h(px(16.5))
                    .font_weight(FontWeight::NORMAL),
            )
    }
    pub(super) fn copy(&self, key: &str, value: String, cx: &Cx) -> Row {
        self.action(
            key,
            if key == "copy" { "COPY URL" } else { "Copy" },
            cx,
            move |_, cx| cx.write_to_clipboard(ClipboardItem::new_string(value.clone())),
        )
    }
}
pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let mut page = col().flex_none().gap(px(24.)).child(
        col().child(o.breadcrumb(cx)).child(
            o.title(
                "New registration",
                "Pick a hook, fill in its inputs, and map its events to yours.",
            )
            .flex_none(),
        ),
    );
    page = page.child(o.registration(false, cx));
    page
}
#[cfg(test)]
mod tests {
    use serde_json::json;
    #[test]
    fn input_types() {
        let a = json!({"type":"array","items":"number"});
        assert_eq!(super::parse(&a, "1, 2, ,3"), Some(json!([1, 2, 3])));
        assert!(super::parse(&a, "1,b").is_none());
        assert_eq!(super::display(&json!(["one", "two"])), "one, two");
    }
}
