// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V011 · Registration configuration and delivery history.
use super::*;
pub(super) fn demo(key: &str) -> Value {
    let mut d = hook_new::demo(key);
    d["registration"] = d["registrations"][0].clone();
    d["deliveries"] = json!([{"id":"d0","status":"published","attempts":1,"eventNames":["alert"],"durationMs":12,"replayable":true}]);
    d
}
pub(super) async fn load(api: Api, key: &str) -> Result<Value> {
    let (reg, mut data) = tokio::try_join!(
        get_hooks_registrations_id(key).send(&api),
        hook_new::load(api.clone(), key)
    )?;
    data["registration"] = json!(reg);
    match get_hooks_registrations_id_deliveries(key)
        .query("limit", 50)
        .send(&api)
        .await
    {
        Ok(page) => data["deliveries"] = json!(page.deliveries),
        Err(_) => data["failed"] = json!(true),
    }
    Ok(data)
}
fn setting(reg: &Value, input: &Value) -> String {
    let key = s(&input["name"]);
    if input["secret"] == true {
        return if list(&reg["secretsSet"]).contains(&input["name"]) {
            "•••••••• set"
        } else {
            "not set"
        }
        .into();
    }
    let value = &reg["inputs"][key];
    if value.is_null() || value == "" {
        "—".into()
    } else {
        hook_new::display(value)
    }
}

#[std::prelude::v1::test]
fn settings_never_display_secret_values() {
    let reg = json!({"inputs":{"token":"private","unset":"private","empty":"","on":false,"labels":["x","y"]},"secretsSet":["token"]});
    for (key, expected) in [("token", "•••••••• set"), ("unset", "not set")] {
        assert_eq!(setting(&reg, &json!({"name":key,"secret":true})), expected);
    }
    for (key, expected) in [
        ("empty", "—"),
        ("missing", "—"),
        ("on", "false"),
        ("labels", "x, y"),
    ] {
        assert_eq!(setting(&reg, &json!({"name":key})), expected);
    }
}

fn more(o: &mut Ops, cx: &mut Cx) {
    let Some(last) = list(&o.data["deliveries"]).last() else {
        return;
    };
    save!(
        o,
        cx,
        get_hooks_registrations_id_deliveries(&o.id)
            .query("limit", 50)
            .query("before", id(last)),
        |o, d, _| {
            let next = list(&d["deliveries"]);
            if let Some(rows) = o.data["deliveries"].as_array_mut() {
                rows.extend_from_slice(next)
            }
            o.data["end"] = json!(next.len() < 50);
        }
    )
}
fn request_label(d: &Value) -> String {
    let mut label = list(&d["eventNames"])
        .iter()
        .map(s)
        .collect::<Vec<_>>()
        .join(", ");
    let error = s(&d["error"]);
    if !error.is_empty() {
        if !label.is_empty() {
            label.push_str(" · ");
        }
        label.push_str(error);
    }
    if label.is_empty() {
        label.push_str(match s(&d["status"]) {
            "queued" => "Waiting for its turn",
            "processing" => "Running the hook",
            "routed" => "Firing its events",
            "ignored" => "Nothing to fire",
            "duplicate" => "Seen before, so not run again",
            _ => "Fired nothing",
        })
    }
    let attempts = count(&d["attempts"]);
    if attempts > 1 {
        label.push_str(&format!(" · {attempts} attempts"));
    }
    label
}

#[std::prelude::v1::test]
fn requests_show_outcomes_and_only_count_retries() {
    assert_eq!(
        request_label(&json!({"eventNames":["request.received"],"attempts":1})),
        "request.received"
    );
    assert_eq!(
        request_label(&json!({"eventNames":["a","b"],"error":"late","attempts":2})),
        "a, b · late · 2 attempts"
    );
    assert_eq!(request_label(&json!({"error":"denied"})), "denied");
    for (status, label) in [
        ("queued", "Waiting for its turn"),
        ("processing", "Running the hook"),
        ("routed", "Firing its events"),
        ("ignored", "Nothing to fire"),
        ("duplicate", "Seen before, so not run again"),
        ("other", "Fired nothing"),
    ] {
        assert_eq!(request_label(&json!({"status":status})), label);
    }
}

pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let reg = o.data["registration"].clone();
    if reg.is_null() {
        return col().child(o.link("Registration not found · Hooks", "/events/hooks", cx));
    }
    let on = reg["enabled"] == true;
    let module = list(&o.data["hooks"])
        .iter()
        .find(|h| h["id"] == reg["hookId"]);
    let mut subtitle = String::new();
    if let Some(h) = module {
        subtitle.push_str(&format!(
            " {} · {}",
            s(&h["version"]),
            if h["builtIn"] == true {
                "built-in"
            } else {
                "yours"
            }
        ));
    }
    subtitle.push_str(" · id ");
    let p = o.p;
    let mono = |value: &str| {
        text(value.to_owned(), 12., 16., p.quiet).font_family(ui::fonts::system_mono())
    };
    let subtitle = line()
        .mt(px(2.))
        .gap_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .child(mono(s(&reg["hookName"])))
        .child(text(subtitle, 12., 16., p.quiet))
        .child(mono(&o.id))
        .when(reg["hookAvailable"] == false, |d| {
            d.child(text(
                " · its hook is gone or turned off",
                12.,
                16.,
                if p.stage == ui::theme::DARK.stage {
                    0xff6467
                } else {
                    0xe7000b
                },
            ))
        });
    let heading = col()
        .flex_1()
        .child(o.breadcrumb(cx))
        .child(
            line()
                .child(hooks::tile(
                    module.unwrap_or(&Value::Null),
                    s(&reg["hookName"]),
                    false,
                    p,
                ))
                .child(
                    text(name(&reg), if o.narrow { 18. } else { 24. }, 30., p.button)
                        .font_weight(FontWeight::BLACK)
                        .truncate(),
                ),
        )
        .child(subtitle);
    let tabs = o
        .tabs(&["Configure", "Runs"], cx)
        .debug_selector(|| "hook-tabs".to_owned());
    let toolbar = line()
        .items_start()
        .gap(px(16.))
        .when(o.narrow, |row| row.justify_between())
        .child(tabs)
        .child(
            line()
                .pt(px(4.))
                .gap(px(8.))
                .child(
                    o.action("toggle", "", cx, move |o, cx| {
                        save!(
                            o,
                            cx,
                            patch_hooks_registrations_id(
                                &o.id,
                                &HookRegistrationRequest {
                                    enabled: Some(!on),
                                    ..Default::default()
                                }
                            ),
                            move |o, _, _| o.data["registration"]["enabled"] = json!(!on)
                        )
                    })
                    .role(Role::Switch)
                    .debug_selector(|| "hook-switch".to_owned())
                    .aria_label("Receive requests")
                    .aria_toggled(if on { Toggled::True } else { Toggled::False })
                    .when(o.busy, |d| d.opacity(0.5))
                    .when(!o.narrow, |d| {
                        d.child(
                            text(if on { "Receiving" } else { "Off" }, 11., 16., p.quiet)
                                .font_weight(FontWeight::BOLD),
                        )
                    })
                    .child(
                        line()
                            .w(px(44.))
                            .h(px(24.))
                            .px(px(3.))
                            .rounded_full()
                            .bg(rgb(if on { p.accent } else { p.line }))
                            .border_1()
                            .border_color(rgb(p.rail))
                            .when(on, |d| d.justify_end())
                            .child(div().size(px(16.)).rounded_full().bg(rgb(
                                if !on && p.stage == ui::theme::DARK.stage {
                                    0x9f9fa9
                                } else {
                                    p.stage
                                },
                            ))),
                    ),
                )
                .when(module.is_some(), |d| {
                    d.child(
                        o.action("edit", "", cx, |o, _| {
                            o.open("Edit", o.data["registration"].clone())
                        })
                        .aria_label("Edit registration")
                        .child(icon(PENCIL, 16., p.muted)),
                    )
                })
                .child(o.delete(&reg, cx)),
        );
    let header = if o.narrow {
        col().gap(px(12.)).child(heading.flex_none()).child(toolbar)
    } else {
        line()
            .items_start()
            .gap(px(16.))
            .child(heading)
            .child(toolbar)
    };
    let mut page = col()
        .flex_none()
        .gap(px(16.))
        .child(header.mb(px(if o.narrow { 10. } else { 8. })));
    match o.panel.as_str() {
        "Edit" => return page.child(o.registration(true, cx)),
        "Delete" => {
            return page.child(o.confirm(
                "Delete registration",
                format!(
                    "Delete {}? Its URL stops working and the requests it got are deleted.",
                    name(&reg)
                ),
                "Delete",
                cx,
                |o, cx| {
                    save!(o, cx, delete_hooks_registrations_id(&o.id), |o, _, cx| {
                        o.go("/events/hooks".into(), cx);
                        o.notice(format!("Deleted {}.", name(&o.data["registration"])), cx);
                    })
                },
            ));
        }
        "Rotate" => {
            return page.child(o.confirm(
                "Rotate the hook token?",
                "The current URL stops working at once. Until you give the provider the new URL, its requests get 404 and are not saved.",
                "Rotate",
                cx,
                |o, cx| {
                    save!(
                        o,
                        cx,
                        post_hooks_registrations_id_rotate_token(&o.id),
                        |o, d, cx| {
                            o.notice("New token made. The old URL no longer works.",cx);
                            o.close();
                            if !d.is_null() {
                                o.token_url = d["urlWithToken"].as_str().map(String::from);
                                o.data["registration"] = d
                            }
                        }
                    )
                },
            ));
        }
        _ => {}
    }
    if o.tab == "Runs" {
        if o.data["failed"] == true {
            return page
                .child(o.note("Deliveries didn’t load."))
                .child(o.action("retry-runs", "Try again", cx, Ops::reload));
        }
        let query = o.val("search", cx).to_lowercase();
        let has_requests = !list(&o.data["deliveries"]).is_empty();
        let help = "What the provider sent, newest first. Your server keeps them for a while; a failed one can be replayed.";
        page = page.gap_0().child(
            line()
                .items_start()
                .gap(px(12.))
                .mt(px(16.))
                .mb(px(12.))
                .child(
                    col()
                        .flex_1()
                        .gap(px(2.))
                        .child(text("Requests", 14., 20., p.ink).font_weight(FontWeight::BOLD))
                        .child(text(help, 12., 16., p.quiet)),
                )
                .when(has_requests, |d| d.child(o.search("requests", cx))),
        );
        let deliveries = list(&o.data["deliveries"]);
        if !has_requests {
            return page.child(col().items_center().py(px(48.))
                .child(text("No requests yet",14.,20.,p.button).font_weight(FontWeight::SEMIBOLD))
                .child(text("Each request the provider sends to this registration's URL is listed here, with the events it fired.",12.,20.,p.quiet).mt(px(4.)).text_center().max_w(px(448.)))
                .child(o.action("show-url","Show the URL",cx,|o,_|o.tab="Configure".into())
                    .mt(px(16.)).h(px(16.)).underline()));
        }
        let groups = run_groups(
            deliveries.iter().filter(|d| {
                format!("{} {}", request_label(d), s(&d["status"]))
                    .to_lowercase()
                    .contains(&query)
            }),
            false,
            true,
        );
        if groups.is_empty() {
            page = page.child(o.note("No matching deliveries."))
        }
        let wide = !o.narrow;
        if wide && !groups.is_empty() {
            page = page.child(
                line()
                    .pl(px(24.))
                    .gap(px(12.))
                    .child(o.note("Request").flex_1())
                    .child(o.note("Took").w(px(56.)).text_right())
                    .child(div().w(px(44.)))
                    .child(o.note("Received").w(px(64.)).text_right()),
            );
        }
        for (label, items) in groups {
            page = page.child(
                o.group_heading(
                    &label,
                    items.len(),
                    "",
                    Some(run_icon(s(&items[0]["status"]), p)),
                    cx,
                )
                .mt_0()
                .mb_0(),
            );
            if o.folded.contains(&label) {
                continue;
            }
            let section = o
                .sections
                .rows(format!("deliveries-{label}"), items.len(), 40., 0.);
            page = page.child(section.render(|index| {
                let d = items[index];
                let key = id(d);
                let label = request_label(d);
                let duration = count(&d["durationMs"]);
                line()
                    .pl(px(24.))
                    .gap(px(12.))
                    .min_h(px(40.))
                    .child(run_icon(s(&d["status"]), p))
                    .child(tipped(
                        text(label.clone(), 12., 18., p.ink)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(!list(&d["eventNames"]).is_empty(), |d| {
                                d.font_family(ui::fonts::system_mono())
                            }),
                        format!("label-{key}"),
                        label,
                    ))
                    .when(wide, |r| {
                        r.child(
                            o.note(if duration == 0 {
                                String::new()
                            } else {
                                format!("{duration} ms")
                            })
                            .w(px(56.))
                            .text_right(),
                        )
                    })
                    .when(wide && d["replayable"] != true, |r| {
                        r.child(div().w(px(44.)))
                    })
                    .child(tipped(
                        o.note(age(&d["receivedAt"])).w(px(64.)).text_right(),
                        format!("received-{key}"),
                        full_time(&d["receivedAt"]),
                    ))
                    .when(d["replayable"] == true, |r| {
                        r.child(
                            o.action(format!("replay-{key}"), "Replay", cx, move |o, cx| {
                                save!(
                                    o,
                                    cx,
                                    post_hooks_registrations_id_deliveries_delivery_id_replay(
                                        &o.id, &key
                                    ),
                                    |o, d, cx| {
                                        o.notice("Queued again.", cx);
                                        o.saved(d, cx)
                                    }
                                )
                            })
                            .tooltip(ui::tooltip::title(
                                "Replay: run the hook on this request again",
                            )),
                        )
                    })
                    .into_any_element()
            }));
        }
        if deliveries.len() % 50 == 0 && o.data["end"] != true {
            page = page.child(o.action("more", "Load more", cx, more))
        }
        return page;
    }
    let token = o
        .token_url
        .as_deref()
        .unwrap_or_else(|| s(&reg["urlWithToken"]));
    let url = if token.is_empty() {
        s(&reg["url"])
    } else {
        token
    };
    let border = if p.stage == ui::theme::DARK.stage {
        p.line
    } else {
        0xf3f4f6
    };
    let actions = line()
        .flex_none()
        .child(ui::copy::button("copy", "Copy URL", url.into(), p).form(p))
        .child(ui::forms::Action::Secondary.render(
            "rotate",
            "Rotate token",
            p,
            o.busy,
            cx.listener(|o, _, _, cx| {
                o.open("Rotate", Value::Null);
                cx.notify();
            }),
        ));
    let address = text(url.to_owned(), 12., 16., p.button)
        .font_family(ui::fonts::system_mono())
        .min_w_0()
        .bg(rgb(p.hover))
        .rounded(px(8.))
        .px(px(12.))
        .py(px(8.));
    let controls = if o.narrow {
        col().gap(px(8.)).child(address).child(actions)
    } else {
        line()
            .items_stretch()
            .child(address.flex_1())
            .child(actions)
    };
    page = page.child(
        o.card().border_color(rgb(border)).gap(px(8.))
            .child(ui::rows::tracked("PAYLOAD URL", 11., 1.1, p.quiet, FontWeight::BOLD))
            .child(controls)
            .child(text(if token.is_empty() {
                "The token was shown once, when it was made. Lost it? Rotate the token for a new URL."
            } else {
                "Copy it now: the token is shown only this once. Give the provider this URL and the secret you set."
            },11.,16.5,p.quiet)),
    );
    let mut inputs = col().flex_1().gap(px(6.)).child(ui::rows::tracked(
        "INPUTS",
        11.,
        1.1,
        p.quiet,
        FontWeight::BOLD,
    ));
    let fields = module.map(|h| list(&h["inputs"])).unwrap_or_default();
    if fields.is_empty() {
        inputs = inputs.child(o.note("None: this hook takes no settings."));
    }
    for input in fields {
        let label = input["label"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(s(&input["name"]));
        inputs = inputs.child(
            line()
                .gap(px(8.))
                .items_start()
                .child(text(label.to_owned(), 12., 16., p.quiet).min_w(px(112.)))
                .child(
                    text(setting(&reg, input), 12., 16., p.ink)
                        .font_family(ui::fonts::system_mono())
                        .min_w_0(),
                ),
        );
    }
    let mut routes = col().flex_1().gap(px(6.)).child(ui::rows::tracked(
        "ROUTES",
        11.,
        1.1,
        p.quiet,
        FontWeight::BOLD,
    ));
    if let Some(map) = reg["routes"].as_object().filter(|m| !m.is_empty()) {
        for (event, target) in map {
            let label = list(&o.data["events"])
                .iter()
                .find(|e| e["id"] == *target)
                .map(name);
            let mut route = wrap()
                .font_family(ui::fonts::system_mono())
                .text_size(px(12.))
                .child(event.clone())
                .child(text("→", 12., 16., p.muted));
            route = if let Some(label) = label {
                route.child(
                    o.link(label, format!("/events/{}", s(target)), cx)
                        .px_0()
                        .h(px(16.))
                        .font_weight(FontWeight::NORMAL)
                        .underline(),
                )
            } else {
                route.child(s(target).to_owned())
            };
            if list(&reg["allowAllCommandsEvents"])
                .iter()
                .any(|from| from == event.as_str())
            {
                route = route.child(hooks::risky(
                    format!("risky-{event}"),
                    "An event with a trigger in YOLO mode, which runs every command",
                    o.p,
                ))
            }
            routes = routes.child(route)
        }
    } else {
        routes = routes.child(o.note("Nothing routed: requests are logged but fire no event."));
    }
    page.child(
        o.card()
            .border_color(rgb(border))
            .gap(px(16.))
            .when(!o.narrow, |d| d.flex_row())
            .child(inputs)
            .child(routes),
    )
}

#[cfg(test)]
mod tests {
    use super::{Desktop, px};
    #[gpui::test]
    fn narrow_header_keeps_the_switch_beside_the_tabs(cx: &mut gpui::TestAppContext) {
        let (_, cx) =
            cx.add_window_view(|_, _| Desktop::new("/events/hooks/r0".into(), true, false));
        cx.simulate_resize(gpui::size(px(504.), px(810.)));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let tabs = cx.debug_bounds("hook-tabs").unwrap();
        let toggle = cx.debug_bounds("hook-switch").unwrap();
        assert!(toggle.left() >= tabs.right());
        assert!(toggle.top() >= tabs.top() && toggle.bottom() <= tabs.bottom());
    }
}
