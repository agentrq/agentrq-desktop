// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace-only Webhooks settings. Forks inherit the parent's endpoints.
use super::account::*;
const TAB: &str = "addon-webhook-webhooks";
pub(crate) fn selected(path: &str) -> bool {
    super::account::query(path, "tab") == TAB
}
fn address(workspace: &str) -> String {
    format!("/workspaces/{workspace}/settings?tab={TAB}")
}
fn notice(hook: &Value) -> &'static str {
    if hook["enabled"] == true {
        return if hook["failingSince"].is_string() {
            "Failing"
        } else {
            "On"
        };
    }
    match s(&hook["disabledReason"]) {
        "replaced" => {
            "Off: replaced. Another webhook was added while this one was out of the list. With both on, your endpoint would get each event twice."
        }
        "imported" => {
            "Off: new secret. Update the endpoint with its new secret before enabling it."
        }
        "failing" => "Turned off after failing for a day.",
        _ => "Off",
    }
}
fn reveal(p: &mut Page, v: Value, _: &mut Ctx<Page>) {
    p.refresh();
    p.message.clear();
    p.data["secret"] = v["webhook"]["secret"].clone();
    p.data["expires"] = v["webhook"]["previousSecretExpiresAt"].clone()
}
fn form(p: &mut Page, hook: &Value, cx: &mut Ctx<Page>) -> View {
    let Some(events) = p.read(
        "types",
        json!({"eventTypes":[{"type":"task.created"},{"type":"task.status"}]}),
        request!(r::get_webhooks_event_types()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut b=col().gap(px(12.)).child(p.heading("Your endpoint is checked before it is saved"))
 .child(p.help("AgentRQ sends a signed webhook.verification event. Answer with a successful response and the verification challenge."))
 .child(p.field("url","Endpoint URL",s(&hook["url"]),cx)).child(p.field("description","Description",s(&hook["description"]),cx));
    let all = p.checked(
        "*",
        hook.is_null() || list(&hook["events"]).iter().any(|v| v == "*"),
    );
    b = b.child(p.toggle("*", "All events", all, cx));
    let mut picked = Vec::new();
    if all {
        picked.push("*".to_owned())
    } else {
        for t in list(&events["eventTypes"]) {
            let name = s(&t["type"]);
            if matches!(name, "webhook.tested" | "webhook.verification") {
                continue;
            }
            let on = p.checked(name, list(&hook["events"]).iter().any(|v| v == name));
            b = b.child(p.toggle(name, name, on, cx));
            if on {
                picked.push(name.to_owned())
            }
        }
    }
    let id = s(&hook["id"]).to_owned();
    b.child(
        row()
            .child(p.choose("Cancel", "", cx))
            .child(p.button("Save", cx, move |p, _, cx| {
                let Some(url) = p.required("url", cx) else {
                    return;
                };
                let description = p.value("description", cx);
                if picked.is_empty() || description.chars().count() > 255 || url.len() > 2048 {
                    p.error = "Check the URL, description and selected events.".into();
                    return;
                }
                let ws = p.segment(2);
                let body = json!({"url":url,"description":description,"events":picked});
                let req = if id.is_empty() {
                    r::post_workspaces_id_webhooks(&ws, &Default::default())
                } else {
                    r::patch_workspaces_id_webhooks_hook(&ws, &id, &Default::default())
                };
                p.run(request!(req.json(&body)), reveal, cx)
            })),
    )
}
fn details(p: &mut Page, ws: &str, h: &Value, cx: &mut Ctx<Page>) -> View {
    let id = s(&h["id"]);
    let url = s(&h["url"]).to_owned();
    let enabled = h["enabled"] == true;
    let mut b = col()
        .gap(px(12.))
        .child(p.link("Back to webhooks", address(ws), cx))
        .child(p.heading(url.clone()))
        .child(p.copy("Copy URL", url, cx))
        .child(p.help(notice(h)))
        .child(
            p.help(
                list(&h["events"])
                    .iter()
                    .map(s)
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
        );
    let key = id.to_owned();
    let del = key.clone();
    let reveal_id = key.clone();
    let rotate = key.clone();
    let test = key.clone();
    b = b
        .child(
            row()
                .child(p.choose("Edit", "edit", cx))
                .child(p.confirm(
                    if enabled { "Disable" } else { "Enable" },
                    "toggle",
                    cx,
                    move |p, cx| {
                        p.run(
                            request!(
                                r::patch_workspaces_id_webhooks_hook(
                                    &p.segment(2),
                                    &key,
                                    &Default::default()
                                )
                                .json(&json!({"enabled":!enabled}))
                            ),
                            Page::saved,
                            cx,
                        )
                    },
                ))
                .child(p.button("Test", cx, move |p, _, cx| {
                    p.run(
                        request!(r::post_workspaces_id_webhooks_hook_test(
                            &p.segment(2),
                            &test
                        )),
                        |p, v, _| {
                            p.refresh();
                            p.message = format!("Test delivery · {}", v["delivery"]["status"])
                        },
                        cx,
                    )
                }))
                .child(p.confirm("Delete", "delete", cx, move |p, cx| {
                    p.run(
                        request!(r::delete_workspaces_id_webhooks_hook(&p.segment(2), &del)),
                        |p, _, cx| p.go(&address(&p.segment(2)), cx),
                        cx,
                    )
                })),
        )
        .child(
            row()
                .child(p.button("Reveal secret", cx, move |p, _, cx| {
                    p.run(
                        request!(r::post_workspaces_id_webhooks_hook_secret_reveal(
                            &p.segment(2),
                            &reveal_id
                        )),
                        reveal,
                        cx,
                    )
                }))
                .child(p.confirm("Rotate secret", "rotate", cx, move |p, cx| {
                    p.run(
                        request!(r::post_workspaces_id_webhooks_hook_secret_rotate(
                            &p.segment(2),
                            &rotate
                        )),
                        reveal,
                        cx,
                    )
                })),
        );
    let Some(data) = p.read(
        "deliveries",
        json!({"deliveries":[]}),
        request!(r::get_workspaces_id_webhooks_hook_deliveries(ws, id).query("limit", 25)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let items = list(&data["deliveries"]);
    b = b
        .child(p.heading("Deliveries"))
        .child(p.button("Refresh", cx, |p, _, _| p.refresh()));
    if items.is_empty() {
        b = b.child(p.help("No deliveries yet."))
    }
    for delivery in items {
        b = b.child(p.help(format!(
            "{} · {} · {} · {}",
            s(&delivery["createdAt"]),
            s(&delivery["eventType"]),
            delivery["status"],
            s(&delivery["messageId"])
        )))
    }
    if !items.is_empty() && items.len().is_multiple_of(25) && data["end"] != true {
        let before = s(&items.last().unwrap()["id"]).to_owned();
        let key = id.to_owned();
        b = b.child(p.button("Load more", cx, move |p, _, cx| {
            p.run(
                request!(
                    r::get_workspaces_id_webhooks_hook_deliveries(&p.segment(2), &key)
                        .query("limit", 25)
                        .query("before", &before)
                ),
                |p, v, _| {
                    p.data["deliveries"]["end"] = json!(list(&v["deliveries"]).len() < 25);
                    super::team_projects::append(&mut p.data["deliveries"], "deliveries", v)
                },
                cx,
            )
        }))
    }
    b
}
pub(crate) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if !has(&p.data["user"], "webhook") {
        return super::not_found::render(p, cx);
    }
    let ws = p.segment(2);
    let Some(space) = p.read(
        "workspace",
        json!({"workspace":{"name":"Studio"}}),
        request!(r::get_workspaces_id(&ws)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let parent = s(&space["workspace"]["forkOfId"]);
    let hook = json!({"id":"example","url":"https://example.org/events","enabled":false,"disabledReason":"replaced","events":["task.created"]});
    let id = p.query("webhook");
    let mut b = col().gap(px(12.)).child(p.link(
        "Workspace settings",
        format!("/workspaces/{ws}/settings"),
        cx,
    ));
    if let Some(secret) = p.data["secret"].as_str() {
        b = b
            .child(p.heading(secret.to_owned()))
            .child(p.copy("Copy secret", secret.into(), cx))
            .child(p.button("Hide", cx, |p, _, _| p.data["secret"] = Value::Null));
        if let Some(until) = p.data["expires"].as_str() {
            b = b.child(p.help(format!("The old secret keeps signing until {until}")))
        }
    }
    if !parent.is_empty() {
        b = b
            .child(p.help("This fork uses its parent’s webhooks."))
            .child(p.link("Manage on parent", address(parent), cx))
    } else if !id.is_empty() {
        let Some(data) = p.read(
            "hook",
            json!({"webhook":hook}),
            request!(r::get_workspaces_id_webhooks_hook(&ws, &id)),
            cx,
        ) else {
            return p.wait(cx);
        };
        b = b.child(if p.mode == "edit" {
            form(p, &data["webhook"], cx)
        } else {
            details(p, &ws, &data["webhook"], cx)
        })
    } else if p.mode == "add" {
        b = b.child(form(p, &Value::Null, cx))
    } else {
        let Some(data) = p.read(
            "hooks",
            json!({"webhooks":[hook]}),
            request!(r::get_workspaces_id_webhooks(&ws)),
            cx,
        ) else {
            return p.wait(cx);
        };
        let hooks = list(&data["webhooks"]);
        if hooks.len() < 10 {
            b = b.child(p.choose("Add a webhook", "add", cx))
        }
        if hooks.is_empty() {
            b = b.child(p.help("No webhooks yet."))
        }
        for h in hooks {
            b = b
                .child(p.link(
                    s(&h["url"]),
                    format!("{}&webhook={}", address(&ws), s(&h["id"])),
                    cx,
                ))
                .child(p.help(notice(h)))
        }
    }
    p.layout(
        "Webhooks",
        s(&space["workspace"]["name"]),
        p.card().child(b),
    )
}
#[test]
fn replacement_warning() {
    assert!(notice(&json!({"disabledReason":"replaced"})).contains("twice"));
    assert_eq!(notice(&json!({"enabled":true})), "On");
    assert!(selected(&address("demo")));
    assert!(!selected("/workspaces/demo/settings?tab=general"))
}
