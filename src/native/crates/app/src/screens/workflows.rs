// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V030 · Workflows grouped by configuration status.
use super::*;
pub(super) fn demo(_: &str) -> Value {
    json!({"events":events::demo("")["events"],"workflows":[{"id":"wf0","name":"nightly_review","description":"Review observations and publish notes","startEventId":"e0","stepCount":2,"workspaceCount":1},{"id":"wf1","name":"weather_watch","description":"Notify the next shift"}]})
}
pub(super) async fn load(api: Api, _: &str) -> Result<Value> {
    let (w, e) = tokio::try_join!(get_workflows().send(&api), get_events().send(&api))?;
    Ok(json!({"workflows":w.workflows,"events":e.events}))
}
pub(super) fn lookup(data: &Value, source: &str, key: &str) -> String {
    list(&data[source])
        .iter()
        .find(|v| v["id"] == key)
        .map(name)
        .unwrap_or_else(|| key.to_owned())
}
pub(super) fn editor(o: &mut Ops, cx: &mut Cx) -> Div {
    let edit = !s(&o.item["id"]).is_empty();
    let name = s(&o.item["name"]).to_owned();
    let description = s(&o.item["description"]).to_owned();
    let p = o.p;
    let help = |msg| text(msg, 11., 17.875, p.quiet).font_weight(FontWeight::MEDIUM);
    let label = |msg| text(msg, 12., 16., p.button).font_weight(FontWeight::BOLD);
    let body=col().gap(px(20.))
        .when(!edit, |d| d.child(text("A task set to run it fires its start event on completion. From there, each step turns an event into a task in a workspace.",12.,16.,p.quiet)))
        .child(col().gap(px(6.))
            .child(line().gap(px(3.)).child(label("Name")).child(text("*",12.,16.,0xfb2c36)))
            .child(o.field("name","Name",&name,1,cx)).children(o.name_error())
            .child(help("Lowercase letters, digits and underscores.")))
        .child(col().gap(px(6.))
            .child(line().justify_between().child(label("Description")).child(text("Optional",11.,16.,p.muted)))
            .child(o.field("description","Description",&description,3,cx)).mb(px(12.)))
        .child(o.options("startEventId","Start event","events",true,cx)
            .child(help(if edit {"The event that starts a run. Each step stays with the event it reacts to."}else{"The event that starts a run. It can wait, but no task can run the workflow until it has one."})));
    o.form(
        if edit {
            "Edit workflow"
        } else {
            "New workflow"
        },
        body,
        if o.busy {
            if edit { "Saving…" } else { "Creating…" }
        } else if edit {
            "Save changes"
        } else {
            "Create workflow"
        },
        cx,
        submit,
    )
}

// Omit unchanged fields so a concurrent edit to another field survives.
fn changes(opened: &Value, mut fields: Value) -> Value {
    if let Some(map) = fields.as_object_mut() {
        map.retain(|key, v| s(v) != s(&opened[key]).trim());
    }
    fields
}
pub(super) fn submit(o: &mut Ops, cx: &mut Cx) {
    let name = match identifier(&o.val("name", cx), "workflow") {
        Ok(name) => name,
        Err(error) => {
            o.error = error;
            return;
        }
    };
    let fields = json!({"name":name,"description":o.val("description",cx),"startEventId":s(&o.item["startEventId"])});
    if !id(&o.item).is_empty() {
        let payload = changes(&o.data["workflow"], fields);
        if payload == json!({}) {
            o.close();
            return;
        }
        save!(
            o,
            cx,
            patch_workflows_id(&o.id, &Default::default()).json(&payload),
            move |o, d, cx| {
                if o.demo {
                    for (k, v) in payload.as_object().unwrap() {
                        o.data["workflow"][k] = v.clone()
                    }
                }
                o.saved(d, cx)
            }
        )
    } else {
        save!(
            o,
            cx,
            post_workflows(&Default::default()).json(&fields),
            |o, d, cx| o.created(
                format!(
                    "/workflows/{}",
                    d["workflow"]["id"].as_str().unwrap_or("wf0")
                ),
                s(&d["workflow"]["name"]),
                cx
            )
        )
    }
}
#[std::prelude::v1::test]
fn preserve_other_edits_and_allow_clearing_start() {
    let opened = json!({"description":" d ","name":"w"});
    let fields = json!({"name":"w","description":"d","startEventId":""});
    assert_eq!(changes(&opened, fields.clone()), json!({}));
    assert_eq!(
        changes(
            &json!({"name":"w","description":"other","startEventId":"e"}),
            fields
        ),
        json!({"description":"d","startEventId":""})
    );
}
pub(super) fn remove(o: &Ops, cx: &Cx) -> Div {
    o.confirm(
        if o.key == "V029" {
            "Delete Workflow"
        } else {
            "Delete workflow"
        },
        if o.key == "V029" {
            delete_detail(s(&o.item["name"]))
        } else {
            format!(
                "Delete the workflow {}?{} The tasks its runs made stay.",
                name(&o.item),
                dependent_deletion(count(&o.item["stepCount"]), "step")
            )
        },
        "Delete",
        cx,
        |o, cx| {
            let key = id(&o.item);
            save!(o, cx, delete_workflows_id(&key), move |o, d, cx| {
                if o.key == "V029" {
                    o.go("/workflows".into(), cx);
                    o.notice("Workflow deleted", cx);
                } else {
                    o.notice(format!("Deleted {}", name(&o.item)), cx);
                    if let Some(rows) = o.data["workflows"].as_array_mut() {
                        rows.retain(|w| id(w) != key)
                    }
                    o.saved(d, cx)
                }
            })
        },
    )
}
fn configured(w: &Value) -> bool {
    !s(&w["startEventId"]).is_empty() && count(&w["stepCount"]) > 0
}
pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let p = o.p;
    let new = |o: &mut Ops, _: &mut Cx| o.open("New workflow", json!({}));
    let mut page = col()
        .flex_none()
        .child(
            line()
                .items_start()
                .mb(px(24.))
                .child(o.title(
                    "Workflows",
                    "Events and workspaces chained into one named pipeline.",
                ))
                .child(
                    o.primary(if o.narrow { "+" } else { "+  New workflow" }, cx, new)
                        .aria_label("New workflow")
                        .when(o.panel.is_empty(), |d| {
                            d.tooltip(ui::tooltip::title("New workflow (C)"))
                        }),
                ),
        )
        .child(line().justify_end().child(o.search("workflows", cx)));
    if o.panel == "New workflow" {
        page = page.child(editor(o, cx))
    }
    if o.panel == "Delete" {
        page = page.child(remove(o, cx))
    }
    let q = o.val("search", cx).to_lowercase();
    let data = &o.data;
    let all = list(&data["workflows"]);
    if all.is_empty() {
        return page.child(
            col().id("empty-actions")
                .items_center()
                .gap(px(12.))
                .py(px(64.))
                .child("No workflows yet")
                .child(o.note("A workflow chains events and workspaces: each step turns an event into a task in a workspace, and the event that task fires leads to the next. Your supervisor agent builds them with its workflows tool."))
                .child(o.primary("+  New workflow", cx, new)),
        );
    }
    let slot = |t: String, w: f32| text(t, 12., 16., p.quiet).truncate().w(px(w)).text_right();
    let mut rows = col().mx(px(-8.));
    if !o.narrow {
        rows = rows.child(
            line()
                .mt(px(16.))
                .px(px(8.))
                .h(px(24.))
                .gap(px(12.))
                .child(grow().pl(px(26.)).child("Name"))
                .children(
                    [
                        ("Starts on", 160.),
                        ("Steps", 56.),
                        ("Workspaces", 96.),
                        ("Updated", 64.),
                        ("", 32.),
                    ]
                    .map(|(t, w)| {
                        slot(t.into(), w)
                            .text_color(rgb(p.muted))
                            .text_size(px(11.))
                            .when(w == 160., |d| d.text_left())
                    }),
                )
                .text_size(px(11.))
                .text_color(rgb(p.muted)),
        )
    }
    let mut links = std::mem::take(&mut o.links);
    for (ready, label, hint) in [
        (true, "Set up", ""),
        (false, "Not set up yet", "Needs a start event and a step"),
    ] {
        let mut group: Vec<_> = all
            .iter()
            .filter(|v| {
                configured(v) == ready
                    && format!("{} {}", name(v), s(&v["description"]))
                        .to_lowercase()
                        .contains(&q)
            })
            .collect();
        if group.is_empty() {
            continue;
        }
        group.sort_by_key(|v| s(&v["name"]));
        rows = rows.child(o.group(label, group.len(), hint, cx));
        if o.folded.contains(label) {
            continue;
        }
        for v in group {
            let start = lookup(data, "events", s(&v["startEventId"]));
            let path = format!("/workflows/{}", id(v));

            let mut row = o.entry(&mut links, path, v, cx).child(
                line()
                    .flex_1()
                    .child(icon(ui::icons::WORKFLOW, 16., p.muted))
                    .child(
                        text(name(v), 13., 20., p.ink)
                            .font_family(ui::fonts::system_mono())
                            .font_weight(FontWeight::MEDIUM)
                            .truncate(),
                    )
                    .when(!o.narrow, |r| {
                        r.child(o.note(s(&v["description"]).to_owned()).flex_1().truncate())
                    }),
            );
            if !o.narrow {
                let (label, tip) = if start.is_empty() {
                    ("No start event".to_owned(), "No start event yet".to_owned())
                } else if !list(&data["events"])
                    .iter()
                    .any(|e| e["id"] == v["startEventId"])
                {
                    ("—".into(), "Starts on an event you cannot see".into())
                } else {
                    (start.clone(), format!("Starts on {start}"))
                };
                row = row.child(tipped(
                    slot(label, 160.).text_left().when(!start.is_empty(), |d| {
                        d.font_family(ui::fonts::system_mono())
                    }),
                    format!("start-{}", id(v)),
                    tip,
                ));
                for (k, width, empty, prefix, noun) in [
                    ("stepCount", 56., "No steps yet", "", "step"),
                    (
                        "workspaceCount",
                        96.,
                        "Makes no task yet",
                        "Makes tasks in ",
                        "workspace",
                    ),
                ] {
                    let n = count(&v[k]);
                    row = row.child(tipped(
                        slot(if n == 0 { String::new() } else { n.to_string() }, width),
                        format!("{k}-{}", id(v)),
                        count_tip(n, empty, prefix, noun),
                    ));
                }
                row = row.child(tipped(
                    slot(age(&v["updatedAt"]), 64.)
                        .text_size(px(11.))
                        .text_color(rgb(p.muted)),
                    format!("updated-{}", id(v)),
                    updated(&v["updatedAt"]),
                ))
            } else {
                row = row
                    .child(o.compact_count(count(&v["stepCount"]), ui::icons::STEP))
                    .child(o.compact_count(count(&v["workspaceCount"]), ui::icons::WORKSPACE_ICON))
            }
            rows = rows.child(row.child(o.list_delete(links.len(), v, cx)))
        }
    }
    o.links = links;
    if o.links.is_empty() && o.folded.is_empty() {
        rows = rows.child(o.note(format!("No workflow matches “{q}”.")))
    }
    page.child(rows)
}
#[cfg(test)]
mod tests {
    #[test]
    fn needs_start_and_steps() {
        let mut v = serde_json::json!({"stepCount":1});
        assert!(!super::configured(&v));
        v["startEventId"] = "evt".into();
        assert!(super::configured(&v));
        v["stepCount"] = 0.into();
        assert!(!super::configured(&v))
    }
}
