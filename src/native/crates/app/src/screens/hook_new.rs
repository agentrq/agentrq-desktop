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
pub(super) fn display(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(display).collect::<Vec<_>>().join(", "),
        _ => v.to_string(),
    }
}
/// A registration can only be made for a hook that is turned on.
fn offered(hooks: &[Value]) -> Vec<&Value> {
    hooks.iter().filter(|h| h["enabled"] != false).collect()
}
/// What to say about the routed events that have a trigger in YOLO mode, by
/// name: `yolo` says so for each event id looked up.
fn yolo_warning(events: &[Value], routed: &[&str], yolo: &Value) -> Option<String> {
    let risky: Vec<_> = events
        .iter()
        .filter(|e| routed.contains(&s(&e["id"])) && yolo[s(&e["id"])] == true)
        .map(name)
        .collect();
    (!risky.is_empty()).then(|| {
        format!(
            "{} {} a trigger in YOLO mode, which runs every command without asking. Its tasks will contain text written by whoever can call this hook's URL. You can still save.",
            risky.join(", "),
            if risky.len() == 1 { "has" } else { "have" }
        )
    })
}
impl Ops {
    /// Reads whether an event has a trigger that runs every command, once,
    /// one event at a time, without holding up the form.
    fn look_up_yolo(&mut self, event: String, cx: &mut Cx) {
        if self.busy || self.flight.refreshing || !self.data["yolo"][&event].is_null() {
            return;
        }
        self.data["yolo"][&event] = json!(false);
        self.quiet = true;
        let key = event.clone();
        self.request(
            cx,
            move |api| async move {
                // A failed read only leaves the warning out, as on the web.
                let reply = get_events_id_triggers(&key).send(&api).await.ok();
                Ok(json!(reply.and_then(|r| r.event_triggers).is_some_and(
                    |t| t.iter().any(|t| t.allow_all_commands == Some(true))
                )))
            },
            move |o, d, _| o.data["yolo"][&event] = json!(d == true),
        );
        self.quiet = false;
    }
    pub(super) fn secret(&mut self, key: String, label: &str, generate: bool, cx: &mut Cx) -> Div {
        let agent_key = self.panel == "Sign in";
        let (editor, reveal) = self.secrets.entry(key.clone()).or_insert_with(|| {
            let editor = cx.new(|cx| Editor::secret(label, self.p, cx));
            cx.subscribe(&editor, |_, _, event, cx| {
                if matches!(event, EditorEvent::Changed) {
                    cx.notify()
                }
            })
            .detach();
            (editor, false)
        });
        let show = *reveal;
        let editor = editor.clone();
        editor.update(cx, |e, _| {
            e.palette = self.p;
            e.masked = !show;
            if !agent_key {
                e.on_field();
            }
            e.placeholder = agent_key.then_some("Paste it here");
        });
        let handle = editor.focus_handle(cx);
        let field = div()
            .id(format!("secret-{key}"))
            .in_focus(|s| s.border_color(rgb(0x3584e4)))
            .flex_1()
            .min_w_0()
            .border_1()
            .rounded(px(6.))
            .border_color(rgb(self.p.line))
            .px(px(10.))
            .h(px(38.))
            .flex()
            .items_center()
            .child(editor.clone())
            .on_mouse_down(MouseButton::Left, move |_, w, cx| w.focus(&handle, cx));
        let k = key.clone();
        if !agent_key {
            let p = self.p;
            let dark = p.stage == ui::theme::DARK.stage;
            let mut body = col().gap(px(8.)).child(
                field.flex_none().bg(rgb(if dark {0x09090b} else {p.stage})).h(px(42.)).rounded(px(8.)).border_color(rgb(p.rail))
                    .child(self.action(format!("show-{k}"), "", cx, move |o,_| {
                        if let Some((_, reveal)) = o.secrets.get_mut(&k) { *reveal = !show }
                    }).aria_label(if show {"Hide"} else {"Show"}).aria_toggled(if show {Toggled::True} else {Toggled::False}).px_0()
                    .child(icon(r#"<g stroke-width="2"><path d="M2 12Q12 -4 22 12Q12 28 2 12Z"/><circle cx="12" cy="12" r="3"/></g>"#,16.,p.muted))));
            if generate {
                let k = key.clone();
                let filled = !editor.read(cx).value().is_empty();
                let generate = ui::forms::Action::Secondary
                    .render(
                        format!("generate-{k}"),
                        "Generate",
                        p,
                        self.busy,
                        cx.listener(move |o, _, _, cx| {
                            let mut bytes = [0u8; 32];
                            if getrandom::fill(&mut bytes).is_err() {
                                o.error = "Could not generate a secret.".into();
                            } else if let Some((v, reveal)) = o.secrets.get_mut(&k) {
                                let token: String =
                                    bytes.iter().map(|b| format!("{b:02x}")).collect();
                                v.update(cx, |v, cx| v.set_value(&token, cx));
                                *reveal = true;
                            }
                            cx.notify()
                        }),
                    )
                    .px(px(12.))
                    .rounded(px(8.))
                    .border_color(rgb(p.rail))
                    .when(self.narrow, |d| d.flex_1());
                body = body.child(line().child(generate).when(filled, |d| {
                    d.child(
                        ui::copy::button(
                            format!("copy-{key}"),
                            "Copy",
                            editor.read(cx).value().to_owned(),
                            p,
                        )
                        .form(p),
                    )
                }));
            }
            return body.when(dark, |d| d.text_color(rgb(p.button)));
        }
        let controls = wrap().child(field).child(self.action(
            format!("show-{k}"),
            if show { "Hide key" } else { "Show key" },
            cx,
            move |o, _| {
                if let Some((_, reveal)) = o.secrets.get_mut(&k) {
                    *reveal = !show;
                }
            },
        ));
        col()
            .gap(px(4.))
            .child(self.note(label.to_owned()))
            .child(controls)
    }
    fn choose_hook(&mut self, key: &str) {
        if self.busy || self.item["hookId"] == key {
            return;
        }
        self.selects.clear();
        self.fields.retain(|k, _| k == "name");
        self.secrets.clear();
        self.item = json!({"hookId":key});
    }
    pub(super) fn registration(&mut self, editing: bool, cx: &mut Cx) -> Div {
        let reg = self.data["registration"].clone();
        let p = self.p;
        let dark = p.stage == ui::theme::DARK.stage;
        let required = |label| events::required(label, p);
        let mut form = col()
            .p(px(if self.narrow { 16. } else { 24. }))
            .gap(px(24.))
            .child(
                col()
                    .gap(px(6.))
                    .child(required("Name"))
                    .child(self.field("name", "agentrq/agentrq CI", s(&reg["name"]), 1, cx))
                    .child(text(
                        "Yours to tell registrations apart. The provider never sees it.",
                        11.,
                        16.,
                        self.p.quiet,
                    )),
            );
        let hooks = list(&self.data["hooks"]);
        let offered = offered(hooks);
        // A registration's hook is fixed, so editing keeps one since turned off.
        if !editing && offered.is_empty() || hooks.is_empty() {
            return form
                .child(col().gap(px(6.)).child(text("Hook *",12.,16.,self.p.ink).font_weight(FontWeight::BOLD))
                .child(self.note("No hook is available yet. Your server’s operator adds the built-in ones.")))
                .child(self.link("Back to Hooks", "/events/hooks", cx));
        }
        if !editing {
            let mut picker = col()
                .id("hook-options")
                .role(Role::RadioGroup)
                .aria_label("Hook")
                .gap(px(8.))
                .child(required("Hook"));
            let choices = std::rc::Rc::new(
                offered
                    .iter()
                    .map(|h| ui::forms::Segment {
                        label: id(h),
                        disabled: false,
                    })
                    .collect::<Vec<_>>(),
            );
            for (row, chunk) in offered.chunks(self.columns).enumerate() {
                let mut cards = line().items_stretch().gap(px(8.));
                for (col_index, &h) in chunk.iter().enumerate() {
                    let index = row * self.columns + col_index;
                    let options = choices.clone();
                    let k = id(h);
                    let selected = self.item["hookId"] == k;
                    let dark = p.stage == ui::theme::DARK.stage;
                    let mark = if dark { 0xe4e4e7 } else { p.ink };
                    let pick = move |o: &mut Ops, _: &mut Cx| o.choose_hook(&k);
                    cards = cards.child(
                        self.labelled_action(format!("hook-{}", id(h)), name(h), cx, pick)
                            .role(Role::RadioButton)
                            .aria_toggled(if selected {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                            .on_key_down(cx.listener(move |o, e: &KeyDownEvent, w, cx| {
                                if e.keystroke.modifiers != Modifiers::default() {
                                    return;
                                }
                                if let Some(j) =
                                    ui::forms::segment_step(&options, index, &e.keystroke.key)
                                {
                                    ui::rows::tab_arrows(index, options.len())(e, w, cx);
                                    o.choose_hook(&options[j].label);
                                    cx.notify();
                                }
                            }))
                            .justify_start()
                            .items_start()
                            .gap(px(12.))
                            .p(px(12.))
                            .flex_1()
                            .min_w_0()
                            .h_auto()
                            .font_weight(FontWeight::NORMAL)
                            .border_1()
                            .border_color(rgb(if selected {
                                mark
                            } else if dark {
                                p.rail
                            } else {
                                p.line
                            }))
                            .rounded(px(8.))
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(12.))
                                    .mt(px(2.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(rgb(self.p.rail))
                                    .when(selected, |d| d.border_4().border_color(rgb(mark))),
                            )
                            .child(hooks::tile(h, s(&h["name"]), false, self.p))
                            .child(
                                col()
                                    .flex_1()
                                    .child(
                                        line()
                                            .items_baseline()
                                            .child(
                                                text(name(h), 14., 20., p.ink)
                                                    .font_family(ui::fonts::system_mono())
                                                    .font_weight(FontWeight::BOLD)
                                                    .truncate(),
                                            )
                                            .child(
                                                ui::rows::tracked(
                                                    if h["builtIn"] == true {
                                                        "BUILT-IN"
                                                    } else {
                                                        "YOURS"
                                                    },
                                                    9.,
                                                    0.9,
                                                    p.muted,
                                                    FontWeight::BLACK,
                                                )
                                                .flex_none(),
                                            ),
                                    )
                                    .child(
                                        self.note(format!(
                                            "{} · {}",
                                            s(&h["version"]),
                                            s(&h["description"])
                                        ))
                                        .line_height(px(16.))
                                        .mt(px(2.)),
                                    ),
                            )
                            .when(selected, |d| {
                                d.bg(rgba(if dark { 0x27272a99 } else { 0xf9fafbff }))
                            }),
                    )
                }
                for _ in chunk.len()..self.columns {
                    cards = cards.child(grow());
                }
                picker = picker.child(cards);
            }
            form = form.child(picker)
        }
        let hook = hooks
            .iter()
            .find(|h| h["id"] == self.item["hookId"])
            .cloned()
            .unwrap_or_default();
        if !hook.is_null() {
            let section = || {
                col()
                    .border_t_1()
                    .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
                    .pt(px(24.))
                    .gap(px(20.))
            };
            let mut inputs = section().when(!self.stacked_graph, |d| d.flex_1()).child(
                col()
                    .gap(px(2.))
                    .child(text("Settings", 14., 20., p.button).font_weight(FontWeight::BOLD))
                    .child(text(
                        format!(
                            "What the {} hook needs to check and sort the requests it gets.",
                            name(&hook)
                        ),
                        11.,
                        17.875,
                        p.quiet,
                    )),
            );
            for input in list(&hook["inputs"]) {
                let key = name(input);
                let field = format!("input-{key}");
                let label = input["label"].as_str().unwrap_or(&key);
                let set = list(&reg["secretsSet"]).contains(&input["name"]);
                let heading = line()
                    .gap(px(3.))
                    .child(
                        text(label.to_owned(), 12., 16., p.button)
                            .min_w_0()
                            .font_weight(FontWeight::BOLD),
                    )
                    .when(input["required"] == true && !set, |d| {
                        d.child(text("*", 12., 16., 0xfb2c36))
                    });
                let control = col().gap(px(6.)).child(heading);
                if input["secret"] == true {
                    inputs = inputs.child(control.child(self.secret(field, label, input["fromProvider"] != true,cx))
                        .child(text(if set {"Set. Leave blank to keep it."} else {"Give the provider the same value. It is stored encrypted, so you won't see it again after saving."},11.,17.875,p.quiet).font_weight(FontWeight::MEDIUM)));
                } else if input["type"] == "boolean" {
                    if self.item[&field].is_null() {
                        self.item[&field] = json!(reg["inputs"][&key] == true)
                    }
                    let set = self.item[&field] == true;
                    inputs = inputs.child(control.child(self.binary_choice(&field, label, set, cx)))
                } else {
                    inputs = inputs.child(control.child(self.field(
                        &field,
                        label,
                        &display(&reg["inputs"][&key]),
                        1,
                        cx,
                    )))
                }
            }
            let mut sections = div()
                .flex()
                .gap(px(40.))
                .when(self.stacked_graph, |d| d.flex_col().gap(px(24.)))
                .when(!list(&hook["inputs"]).is_empty(), |d| d.child(inputs));
            if !list(&hook["events"]).is_empty() {
                let mut routes=section().when(!self.stacked_graph,|d|d.flex_1())
                    .child(col().gap(px(2.)).child(text("Routes",14.,20.,p.button).font_weight(FontWeight::BOLD))
                    .child(text("Pick which of your events each request fires. One left unrouted is logged and fires nothing.",11.,16.5,p.quiet)));
                if list(&self.data["events"]).is_empty() {
                    routes = routes.child(self.link("Create an event", "/events", cx))
                }
                for ev in list(&hook["events"]) {
                    let key = name(ev);
                    let route = format!("route-{key}");
                    if self.item[&route].is_null() {
                        self.item[&route] = json!(s(&reg["routes"][&key]))
                    }
                    let info = col()
                        .gap(px(2.))
                        .when(!self.narrow, |d| d.flex_1())
                        .child(
                            text(key.clone(), 14., 20., p.button)
                                .font_family(ui::fonts::system_mono())
                                .font_weight(FontWeight::BOLD),
                        )
                        .child(text(s(&ev["description"]).to_owned(), 11., 16.5, p.quiet));
                    routes = routes.child(
                        line()
                            .gap(px(12.))
                            .when(self.narrow, |d| d.flex_col().items_stretch())
                            .child(info)
                            .when(!self.narrow, |d| d.child(text("→", 20., 24., p.rail)))
                            .child(
                                self.options(&route, &key, "events", true, cx)
                                    .when(!self.narrow, |d| d.w(px(256.))),
                            ),
                    );
                }
                sections = sections.child(routes);
            }
            form = form.child(sections);
            if !list(&hook["events"]).is_empty() {
                let routed: Vec<String> = list(&hook["events"])
                    .iter()
                    .map(|ev| s(&self.item[format!("route-{}", name(ev))]).to_owned())
                    .filter(|id| !id.is_empty())
                    .collect();
                for event in &routed {
                    self.look_up_yolo(event.clone(), cx)
                }
                let routed: Vec<&str> = routed.iter().map(String::as_str).collect();
                if let Some(warning) =
                    yolo_warning(list(&self.data["events"]), &routed, &self.data["yolo"])
                {
                    let ink = if self.p.stage == ui::theme::DARK.stage {
                        0xffb900
                    } else {
                        0xbb4d00
                    };
                    form = form.child(
                        text(warning.clone(), 12., 18., ink)
                            .id("yolo-warning")
                            .role(Role::Alert)
                            .aria_label(warning)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                }
            }
        }
        let actions = line()
            .when(self.narrow, |d| d.flex_col_reverse().items_stretch())
            .justify_end()
            .border_t_1()
            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
            .px(px(if self.narrow { 16. } else { 20. }))
            .py(px(12.))
            .bg(rgb(if dark { 0x121215 } else { 0xfbfcfd }))
            .when(!self.narrow, |d| {
                d.child(
                    text(
                        if editing {
                            shortcut_hint!("", enter, " to save · Esc to cancel")
                        } else {
                            shortcut_hint!("", enter, " to create · Esc to cancel")
                        },
                        10.,
                        15.,
                        p.muted,
                    )
                    .flex_1(),
                )
            })
            .child(ui::forms::Action::Cancel.render(
                "cancel",
                "Cancel",
                p,
                self.busy,
                cx.listener(move |o, _, _, cx| {
                    if editing {
                        o.close()
                    } else {
                        o.go("/events/hooks".into(), cx)
                    }
                    cx.notify()
                }),
            ))
            .child(ui::forms::Action::Primary.render(
                "create-registration",
                if editing {
                    "Save changes"
                } else {
                    "Create registration"
                },
                p,
                self.busy,
                cx.listener(move |o, _, _, cx| {
                    submit_registration(o, editing, cx);
                    cx.notify()
                }),
            ));
        self.card()
            .p_0()
            .gap_0()
            .bg(rgb(if dark { 0x18181b } else { p.stage }))
            .overflow_hidden()
            .shadow(ui::theme::shadow_sm())
            .child(form)
            .child(actions)
    }
    pub(super) fn breadcrumb(&self, cx: &Cx) -> Div {
        line()
            .h(px(32.))
            .flex_none()
            .debug_selector(|| "hook-back".into())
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
    pub(super) fn copy(&self, key: &str, value: String, _cx: &Cx) -> ui::copy::CopyButton {
        ui::copy::button(key.to_owned(), "Copy", value, self.p)
            .caption("Copy")
            .ink(self.p.quiet)
            .px(px(8.))
            .h(px(32.))
            .font_weight(FontWeight::SEMIBOLD)
    }
}
pub(super) fn registration_open(page: &str, panel: &str) -> bool {
    page == "V010" || page == "V011" && panel == "Edit"
}

#[std::prelude::v1::test]
fn registration_keys_only_apply_to_the_form() {
    assert!(registration_open("V010", ""));
    assert!(registration_open("V011", "Edit"));
    for (page, panel) in [
        ("V011", ""),
        ("V011", "Delete"),
        ("V011", "Rotate"),
        ("V017", "Edit"),
    ] {
        assert!(!registration_open(page, panel));
    }
}

pub(super) fn submit_registration(o: &mut Ops, editing: bool, cx: &mut Cx) {
    let hook = list(&o.data["hooks"])
        .iter()
        .find(|h| h["id"] == o.item["hookId"])
        .cloned()
        .unwrap_or_default();
    let title = o.val("name", cx);
    if title.is_empty() || title.chars().count() > 64 || hook.is_null() {
        o.error = "Pick a hook and enter a name of up to 64 characters.".into();
        return;
    }
    let mut inputs = json!({});
    let mut routes = json!({});
    for field in list(&hook["inputs"]) {
        let key = name(field);
        let label = field["label"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&key);
        let k = format!("input-{key}");
        if field["type"] == "boolean" {
            inputs[&key] = json!(o.item[&k] == true);
            continue;
        }
        let raw = if field["secret"] == true {
            o.secrets
                .get(&k)
                .map(|(field, _)| field.read(cx).value().trim().to_string())
                .unwrap_or_default()
        } else {
            o.val(&k, cx)
        };
        if raw.is_empty() {
            if field["required"] == true
                && !list(&o.data["registration"]["secretsSet"]).contains(&field["name"])
            {
                o.error = format!("{label} is required.");
                return;
            }
            continue;
        }
        let Some(parsed) = parse(field, &raw) else {
            o.error = format!("Check the number in {label}.");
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
}

pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let mut page = col().flex_none().gap(px(24.)).child(
        line().items_start().child(o.breadcrumb(cx)).child(
            o.title(
                "New registration",
                "Pick a hook, fill in its inputs, and map its events to yours.",
            )
            .min_w_0(),
        ),
    );
    page = page.child(o.registration(false, cx));
    page
}
#[cfg(test)]
mod tests {
    use serde_json::json;
    #[test]
    fn only_hooks_that_are_on_are_offered() {
        let hooks = [
            json!({"id":"a","enabled":true}),
            json!({"id":"b","enabled":false}),
            json!({"id":"demo"}),
        ];
        let ids: Vec<_> = super::offered(&hooks).iter().map(|h| &h["id"]).collect();
        assert_eq!(ids, ["a", "demo"]);
    }
    #[test]
    fn routes_to_yolo_events_are_named() {
        let events = [
            json!({"id":"e0","name":"push"}),
            json!({"id":"e1","name":"fail"}),
            json!({"id":"e2","name":"quiet"}),
        ];
        let yolo = json!({"e0":true,"e1":true,"e2":false});
        let warning = |routed: &[&str]| super::yolo_warning(&events, routed, &yolo);
        assert_eq!(warning(&["e2"]), None);
        assert_eq!(warning(&[]), None);
        assert!(warning(&["e1"]).unwrap().starts_with("fail has a trigger"));
        let both = warning(&["e1", "e0", "e2"]).unwrap();
        assert!(both.starts_with("push, fail have a trigger"));
    }
    #[test]
    fn input_types() {
        let a = json!({"type":"array","items":"number"});
        assert_eq!(super::parse(&a, "1, 2, ,3"), Some(json!([1, 2, 3])));
        assert!(super::parse(&a, "1,b").is_none());
        assert_eq!(super::display(&json!(["one", "two"])), "one, two");
    }
}
