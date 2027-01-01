// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V007 · Events
use super::*;
pub(super) const EVENT_MARK: &str = r#"<path d="M9.348 14.651a3.75 3.75 0 010-5.303m5.304-.002a3.75 3.75 0 010 5.304m-7.425 2.122a6.75 6.75 0 010-9.546m9.546.001a6.75 6.75 0 010 9.545m-11.667 2.121a9.75 9.75 0 010-13.788m13.788.001a9.75 9.75 0 010 13.787M12 12h.008v.008H12V12z"/>"#;
pub(super) fn demo(_: &str) -> Value {
    json!({"events":[{"name":"observation_ready","id":"e0","payloadGuidelines":"Include the field and exposure time","triggerCount":1,"workflowCount":1},{"id":"e1","name":"sky_clear","payloadGuidelines":""}],"registrations":[{"hookName":"Alerts","routes":{"alert":"e0"}}]})
}
pub(super) async fn load(api: Api, _: &str) -> Result<Value> {
    let (events, regs, hooks) = tokio::try_join!(
        get_events().send(&api),
        get_hooks_registrations().send(&api),
        get_hooks().send(&api)
    )?;
    Ok(json!({"events":events.events,"registrations":regs.registrations,"hooks":hooks.hooks}))
}
fn fires(reg: &Value, event: &Value) -> bool {
    reg["routes"]
        .as_object()
        .is_some_and(|r| r.values().any(|v| v == &event["id"]))
}
fn delete_message(event: &Value) -> String {
    let mut message = format!(
        "Delete the event {}?{}",
        name(event),
        dependent_deletion(count(&event["triggerCount"]), "trigger")
    );
    let n = count(&event["workflowCount"]);
    if n > 0 {
        message.push_str(&format!(
            " It is taken out of {}.",
            count_tip(n, "", "", "workflow")
        ));
    }
    message
}
#[std::prelude::v1::test]
fn event_delete_impact() {
    assert_eq!(
        delete_message(&json!({"name":"done"})),
        "Delete the event done?"
    );
    assert_eq!(
        delete_message(&json!({"name":"done","triggerCount":1,"workflowCount":2})),
        "Delete the event done? Its trigger goes with it. It is taken out of 2 workflows."
    );
}
pub(super) fn create(o: &mut Ops, cx: &mut Cx) {
    let name = match identifier(&o.val("name", cx), "event") {
        Ok(name) => name,
        Err(error) => {
            o.error = error;
            return;
        }
    };
    let req = post_events(&PostEventsBody {
        name: Some(name),
        payload_guidelines: Some(o.val("guidelines", cx)),
        ..Default::default()
    });
    save!(o, cx, req, |o, d, cx| o.created(
        format!("/events/{}", d["event"]["id"].as_str().unwrap_or("e0")),
        s(&d["event"]["name"]),
        cx
    ));
}

pub(super) fn required(label: &'static str, p: Palette) -> Div {
    line()
        .gap(px(3.))
        .child(text(label, 12., 16., p.button).font_weight(FontWeight::BOLD))
        .child(text("*", 12., 16., 0xfb2c36))
}

pub(super) fn optional(label: &'static str, p: Palette) -> Div {
    line()
        .justify_between()
        .child(text(label, 12., 16., p.button).font_weight(FontWeight::BOLD))
        .child(text("Optional", 11., 16., p.muted))
}

fn new_event_form(o: &mut Ops, cx: &mut Cx) -> Div {
    let p = o.p;
    let hint = |label| text(label, 11., 17.875, p.quiet).font_weight(FontWeight::MEDIUM);
    let error = o.name_error();
    let mut field = |key, label, placeholder: &'static str, lines| {
        let input = o.field(key, label, "", lines, cx);
        let empty = input.read(cx).value().is_empty();
        div().relative().child(input).when(empty, |d| {
            d.child(
                text(
                    placeholder,
                    14.,
                    if lines == 1 { 20. } else { 22.75 },
                    if p.stage == ui::theme::DARK.stage {
                        p.idle
                    } else {
                        p.muted
                    },
                )
                .absolute()
                .top(px(11.))
                .left(px(13.))
                .right(px(13.))
                .when(lines == 1, |d| d.font_family(ui::fonts::system_mono())),
            )
        })
    };
    let body = col()
            .gap(px(6.))
            .child(text("Agents and hooks fire it by name. Its triggers turn it into tasks.", 12.,16.,p.quiet).mb(px(14.)))
            .child(required("Name", p))
            .child(field("name", "Name", "deploy_done", 1)).children(error)
            .child(hint("Lowercase letters, digits and underscores. Spaces turn into underscores as you type.").mb(px(15.)))
            .child(optional("Payload guidelines", p))
            .child(field("guidelines", "Payload guidelines", "The commit SHA, the failing job's name and a link to its log.", 4))
            .child(hint("Agents read this before they fire the event, so the payload carries what its tasks need.").mt(px(6.)));
    o.form("New event", body, "Create event", cx, create)
}
pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let p = o.p;
    let new = |o: &mut Ops, _: &mut Cx| o.open("New event", Value::Null);
    let mut page = col()
        .flex_none()
        .child(
            line()
                .items_start()
                .mb(px(24.))
                .child(o.title(
                    "Events",
                    "Named signals that agents and hooks fire, and triggers turn into tasks.",
                ))
                .child(
                    o.primary(if o.narrow { "+" } else { "+  New event" }, cx, new)
                        .aria_label("New event")
                        .when(o.panel.is_empty(), |d| {
                            d.tooltip(ui::tooltip::title("New event (C)"))
                        }),
                ),
        )
        .child(
            line()
                .justify_between()
                .child(o.switches(&["Events", "Hooks"], true, cx))
                .child(o.search("events", cx)),
        );
    if o.data.is_null() {
        return page
            .flex_1()
            .gap_0()
            .child(ui::loading::pending(&o.route, p));
    }
    if o.panel == "New event" {
        page = page.child(new_event_form(o, cx))
    } else if o.panel == "Delete" {
        page = page.child(o.confirm(
            "Delete event",
            delete_message(&o.item),
            "Delete",
            cx,
            |o, cx| {
                let key = id(&o.item);
                save!(o, cx, delete_events_id(&key), move |o, d, cx| {
                    if let Some(rows) = o.data["events"].as_array_mut() {
                        rows.retain(|v| id(v) != key)
                    }
                    o.notice(format!("Deleted {}", name(&o.item)), cx);
                    o.saved(d, cx)
                });
            },
        ))
    }
    let q = o.val("search", cx).to_lowercase();
    let data = &o.data;
    let regs = list(&data["registrations"]);
    let mut events: Vec<_> = list(&data["events"])
        .iter()
        .filter(|v| name(v).contains(&q) || s(&v["payloadGuidelines"]).to_lowercase().contains(&q))
        .collect();
    events.sort_by_key(|v| s(&v["name"]));
    if list(&data["events"]).is_empty() {
        return page.child(
            o.nothing_yet(
                "No events yet",
                &[
                    ("An event is a named signal. A hook fires it when an outside service calls, an agent with ", false),
                    ("workspace publishEvent", true),
                    (", and each of its triggers turns it into a task.", false),
                ],
                o.primary("+  New event", cx, new),
            )
            .mt(px(16.)),
        );
    }
    if events.is_empty() {
        return page.child(o.note(format!("No event matches “{q}”.")).mt(px(24.)));
    }
    let slot = |value: String, w: f32| {
        text(value, 12., 16., p.quiet)
            .w(px(w))
            .text_right()
            .flex_none()
    };
    let mut rows = col().mx(px(-8.));
    if !o.narrow {
        rows = rows.child(
            line()
                .mt(px(16.))
                .h(px(24.))
                .px(px(8.))
                .gap(px(12.))
                .child(grow().pl(px(26.)).child("Name"))
                .children(
                    [
                        ("Triggers", 64.),
                        ("Workflows", 80.),
                        ("Hooks", 64.),
                        ("Updated", 64.),
                        ("", 32.),
                    ]
                    .map(|(t, w)| {
                        slot(t.into(), w)
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .when(t == "Hooks", |d| d.text_left().pl(px(12.)))
                    }),
                )
                .text_size(px(11.))
                .text_color(rgb(p.muted)),
        )
    }
    let mut links = std::mem::take(&mut o.links);
    for (used, label, hint) in [
        (true, "In use", ""),
        (
            false,
            "Not used yet",
            "No trigger, workflow or hook uses it",
        ),
    ] {
        let group: Vec<_> = events
            .iter()
            .copied()
            .filter(|v| {
                (count(&v["triggerCount"]) + count(&v["workflowCount"]) > 0
                    || regs.iter().any(|r| fires(r, v)))
                    == used
            })
            .collect();
        if group.is_empty() {
            continue;
        }
        rows = rows.child(o.group(label, group.len(), hint, cx));
        if o.folded.contains(label) {
            continue;
        }
        let section = o.sections.rows(label, group.len(), 40., 0.);
        rows = rows.child(section.render(|index| {
            let v = group[index];
            let path = format!("/events/{}", id(v));

            let mut row = o.entry(&mut links, path, v, cx).child(
                line()
                    .flex_1()
                    .gap(px(10.))
                    .child(icon(EVENT_MARK, 16., p.muted))
                    .child(
                        text(name(v), 13., 20., p.ink)
                            .font_family(ui::fonts::system_mono())
                            .font_weight(FontWeight::MEDIUM)
                            .truncate(),
                    )
                    .when(!o.narrow, |d| {
                        d.child(
                            o.note(
                                s(&v["payloadGuidelines"])
                                    .lines()
                                    .next()
                                    .unwrap_or_default()
                                    .to_owned(),
                            )
                            .flex_1()
                            .truncate(),
                        )
                    }),
            );
            for (k, w) in [("triggerCount", 64.), ("workflowCount", 80.)] {
                let n = count(&v[k]);
                if !o.narrow {
                    let tip = if k == "triggerCount" {
                        count_tip(n, "No triggers", "", "trigger")
                    } else {
                        count_tip(n, "In no workflow", "In ", "workflow")
                    };
                    row = row.child(tipped(
                        slot(if n > 0 { n.to_string() } else { String::new() }, w),
                        format!("{k}-{}", id(v)),
                        tip,
                    ))
                } else if n > 0 {
                    row = row.child(o.compact_count(
                        n,
                        if k == "triggerCount" {
                            ui::icons::TRIGGER
                        } else {
                            ui::icons::WORKFLOW
                        },
                    ))
                }
            }
            if !o.narrow {
                let fired = regs.iter().filter(|r| fires(r, v)).collect::<Vec<_>>();
                let mut stack = line().w(px(64.)).pl(px(12.)).flex_none().gap_0();
                for (i, reg) in fired.iter().take(3).enumerate() {
                    let hook = list(&data["hooks"])
                        .iter()
                        .find(|h| h["id"] == reg["hookId"])
                        .unwrap_or(&Value::Null);
                    stack = stack.child(
                        hooks::tile(hook, s(&reg["hookName"]), true, p)
                            .when(i > 0, |d| d.ml(px(-4.))),
                    );
                }
                if fired.len() > 3 {
                    stack = stack
                        .child(text(format!("+{}", fired.len() - 3), 11., 16., p.muted).ml(px(4.)));
                }
                let names = fired
                    .iter()
                    .map(|r| format!("{} ({})", name(r), s(&r["hookName"])))
                    .collect::<Vec<_>>();
                row = row
                    .child(tipped(
                        stack,
                        format!("hooks-{}", id(v)),
                        if names.is_empty() {
                            "No hook fires it".into()
                        } else {
                            format!("Fired by {}", names.join(", "))
                        },
                    ))
                    .child(tipped(
                        slot(age(&v["updatedAt"]), 64.)
                            .text_size(px(11.))
                            .text_color(rgb(p.muted)),
                        format!("updated-{}", id(v)),
                        updated(&v["updatedAt"]),
                    ))
            }
            row.child(o.list_delete(links.len(), v, cx))
                .into_any_element()
        }));
    }
    o.links = links;
    page.child(rows)
}
#[cfg(test)]
mod tests {
    #[test]
    fn multiple_routes_count_once() {
        let r = serde_json::json!({"routes":{"a":"e","b":"e"}});
        assert!(super::fires(&r, &serde_json::json!({"id":"e"})));
        assert!(!super::fires(&r, &serde_json::json!({"id":"b"})))
    }
}
