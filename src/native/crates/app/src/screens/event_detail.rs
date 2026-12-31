// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V006 · Event configuration, triggers and runs.
use super::*;
pub(super) fn demo(key: &str) -> Value {
    let base = events::demo("");
    let event = base["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| id(e) == key)
        .unwrap_or(&base["events"][0]);
    json!({"event":event,"events":base["events"],"workspaces":[{"id":"w0","name":"Observatory"}],"triggers":[{"id":"t0","workspaceId":"w0","assignee":"agent","title":"Check the northern field","body":"Review {{EVENT_PAYLOAD}}"}],"tasks":[{"id":"t0","workspaceId":"w0","title":"Check the northern field","status":"ongoing"}]})
}
pub(super) async fn load(api: Api, key: &str) -> Result<Value> {
    let (ev, all, ws, tr, runs) = tokio::try_join!(
        get_events_id(key).send(&api),
        get_events().send(&api),
        get_workspaces().send(&api),
        get_events_id_triggers(key).send(&api),
        get_events_id_tasks(key).send(&api)
    )?;
    Ok(
        json!({"event":ev.event,"events":all.events,"workspaces":ws.workspaces,"triggers":tr.event_triggers,"tasks":runs.tasks,"made":runs.made}),
    )
}
fn task_body(item: &Value, title: String, body: String) -> Option<Value> {
    let workspace = s(&item["workspaceId"]);
    let who = item["assignee"].as_str().unwrap_or("agent");
    if workspace.is_empty() || title.is_empty() || title.chars().count() > 255 {
        return None;
    }
    Some(
        json!({"workspaceId":workspace,"title":title,"body":body,"assignee":who,"allowAllCommands":who=="agent"&&item["allowAllCommands"]==true,"emitEventId":s(&item["emitEventId"])}),
    )
}
impl Ops {
    pub(super) fn choice(
        &self,
        key: &str,
        label: &str,
        choices: Vec<(String, String)>,
        cx: &Cx,
    ) -> Div {
        let mut row = wrap().child(self.note(label.to_owned()));
        for (v, title) in choices {
            let k = key.to_owned();
            let active = s(&self.item[key]) == v;
            row = row.child(
                self.action(format!("{key}/{v}"), title, cx, move |o, _| {
                    o.item[&k] = json!(v)
                })
                .when(active, |d| {
                    d.bg(rgb(self.p.hover))
                        .border_1()
                        .border_color(rgb(self.p.line))
                }),
            )
        }
        row
    }
    pub(super) fn options(
        &self,
        key: &str,
        label: &str,
        source: &str,
        empty: bool,
        cx: &Cx,
    ) -> Div {
        let mut choices: Vec<_> = list(&self.data[source])
            .iter()
            .map(|v| (id(v), name(v)))
            .collect();
        if empty {
            choices.insert(0, (String::new(), "None".into()))
        }
        self.choice(key, label, choices, cx)
    }
    pub(super) fn toggle(&self, k: &'static str, label: &str, cx: &Cx) -> Row {
        let set = self.item[k] == true;
        self.action(
            k,
            format!("{} {label}", if set { "✓" } else { "○" }),
            cx,
            move |o, _| o.item[k] = json!(!set),
        )
    }
    pub(super) fn markdown(&self, body: &str, cx: &mut Cx) -> Div {
        let view = content::View::new(
            self.p,
            std::rc::Rc::new(|a, _, cx| {
                if let content::Action::Link(url) = a
                    && (url.starts_with("https://") || url.starts_with("http://"))
                {
                    cx.open_url(&url)
                }
            }),
            cx,
        );
        content::Document::parse(body).view(&view)
    }
    pub(super) fn task_form(&mut self, cx: &mut Cx) -> Div {
        let item = self.item.clone();
        let mut form = col()
            .gap(px(10.))
            .child(self.options("workspaceId", "Workspace", "workspaces", false, cx))
            .child(self.input("title", "Title", s(&item["title"]), 1, cx))
            .child(self.input("body", "Details", s(&item["body"]), 6, cx));
        let mut insert = wrap();
        for (key, what, token) in [
            ("title", "Event subject", "{{EVENT_SUBJECT}}"),
            ("body", "Event payload", "{{EVENT_PAYLOAD}}"),
            ("body", "Event FAQ", "{{EVENT_FAQ}}"),
        ] {
            insert = insert.child(self.action(token, what, cx, move |o, cx| {
                o.fields[key].update(cx, |e, cx| {
                    e.set_value(&format!("{}{token}", e.value()), cx)
                })
            }))
        }
        form = form.child(insert).child(self.choice(
            "assignee",
            "Who works on it",
            vec![
                ("agent".into(), "Agent".into()),
                ("human".into(), "Human".into()),
            ],
            cx,
        ));
        if item["assignee"] != "human" {
            form = form.child(self.toggle(
                "allowAllCommands",
                "Allow all commands without approval",
                cx,
            ))
        }
        form.child(self.options("emitEventId", "Event on completion", "events", true, cx))
    }
    pub(super) fn task_input(&mut self, cx: &Cx) -> Option<Value> {
        let result = task_body(&self.item, self.val("title", cx), self.val("body", cx));
        if result.is_none() {
            self.error =
                "Pick a workspace and give the task a title of up to 255 characters.".into()
        }
        result
    }
    pub(super) fn runs(&mut self, cx: &mut Cx) -> Div {
        let tasks = list(&self.data["tasks"]).to_vec();
        let q = self.val("search", cx).to_lowercase();
        let mut rows = col().gap(px(8.)).child(self.search("runs", cx));
        if tasks.is_empty() {
            return rows.child(self.note("No runs yet.").py(px(32.)).text_center());
        }
        for task in tasks {
            let title = s(&task["title"]);
            let status = s(&task["status"]);
            if !format!("{title} {status}").to_lowercase().contains(&q) {
                continue;
            }
            rows = rows.child(
                self.entry(
                    format!("/tasks/active/{}/{}", s(&task["workspaceId"]), id(&task)),
                    cx,
                )
                .child(grow().truncate().child(title.to_owned()))
                .child(self.note(status.to_owned())),
            )
        }
        rows
    }
}
pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let event = o.data["event"].clone();
    if event.is_null() {
        return col().child(o.link("Event not found · All events", "/events", cx));
    }
    let tabs = || o.tabs(&["Configure", "Triggers", "Runs"], cx);
    let header = line()
        .child(o.detail_heading("Events", "/events", name(&event), "", cx))
        .when(!o.narrow, |d| d.child(tabs()))
        .child(
            o.action("edit", "", cx, |o, _| {
                o.tab = "Configure".into();
                o.open("Guidelines", Value::Null)
            })
            .aria_label("Edit payload guidelines")
            .child(icon(PENCIL, 16., o.p.muted)),
        )
        .child(o.delete(&event, cx));
    let mut page = col().flex_none().gap(px(32.)).child(
        col()
            .gap(px(12.))
            .child(header)
            .when(o.narrow, |d| d.child(tabs())),
    );
    if o.panel == "Delete" {
        let trigger = o.item["workspaceId"].is_string() || o.item["targetKind"].is_string();
        return page.child(o.form(
            if trigger {
                "Delete trigger"
            } else {
                "Delete event"
            },
            o.note(if trigger {
                "Future events will no longer create this task."
            } else {
                "This also deletes its triggers and removes it from workflows."
            }),
            "Delete",
            cx,
            move |o, cx| {
                if trigger {
                    save!(
                        o,
                        cx,
                        delete_events_id_triggers_trigger_id(&o.id, &id(&o.item)),
                        Ops::saved
                    )
                } else {
                    save!(o, cx, delete_events_id(&o.id), |o, _, cx| o
                        .go("/events".into(), cx))
                }
            },
        ));
    }
    let add = |o: &mut Ops, _: &mut Cx| {
        o.tab = "Triggers".into();
        o.open("Trigger", json!({"assignee":"agent"}))
    };
    match o.tab.as_str() {
        "Runs" => page
            .child(o.runs(cx))
            .when(list(&o.data["triggers"]).is_empty(), |d| {
                d.child(o.primary("+  Add trigger", cx, add))
            }),
        "Triggers" => {
            if o.panel == "Trigger" {
                let body = o.task_form(cx);
                return page.child(o.form(
                    if id(&o.item).is_empty() {
                        "Add trigger"
                    } else {
                        "Edit trigger"
                    },
                    body,
                    "Save trigger",
                    cx,
                    |o, cx| {
                        let Some(payload) = o.task_input(cx) else {
                            return;
                        };
                        let key = id(&o.item);
                        if key.is_empty() {
                            save!(
                                o,
                                cx,
                                post_events_id_triggers(&o.id, &Default::default()).json(&payload),
                                Ops::saved
                            )
                        } else {
                            save!(
                                o,
                                cx,
                                patch_events_id_triggers_trigger_id(
                                    &o.id,
                                    &key,
                                    &Default::default()
                                )
                                .json(&payload),
                                Ops::saved
                            )
                        }
                    },
                ));
            }
            let rows = list(&o.data["triggers"]);
            page = page.child(
                line()
                    .justify_end()
                    .child(o.primary("+  Add trigger", cx, add)),
            );
            if rows.is_empty() {
                page = page.child(
                    o.note("Firing this event does nothing until a trigger turns it into work.")
                        .text_center(),
                )
            }
            for v in rows {
                let item = v.clone();
                let ws = list(&o.data["workspaces"])
                    .iter()
                    .find(|w| w["id"] == v["workspaceId"])
                    .map(name)
                    .unwrap_or_else(|| s(&v["targetId"]).into());
                page = page.child(
                    line()
                        .child(grow().child(s(&v["title"]).to_owned()).child(o.note(ws)))
                        .when(!v["workspaceId"].is_null(), |d| {
                            d.child(
                                o.action(format!("edit-{}", id(v)), "Edit", cx, move |o, _| {
                                    o.open("Trigger", item.clone())
                                }),
                            )
                        })
                        .child(o.delete(v, cx)),
                )
            }
            page
        }
        _ => {
            let value = s(&event["payloadGuidelines"]);
            if o.panel == "Guidelines" {
                let body = o.input("guide", "Payload guidelines", value, 4, cx);
                page.child(o.form("Edit guidelines", body, "Save", cx, |o, cx| {
                    let v = o.val("guide", cx);
                    save!(
                        o,
                        cx,
                        patch_events_id(
                            &o.id,
                            &PatchEventsIdBody {
                                payload_guidelines: Some(v.clone()),
                                ..Default::default()
                            }
                        ),
                        move |o, d, cx| {
                            o.data["event"]["payloadGuidelines"] = json!(v);
                            o.saved(d, cx)
                        }
                    )
                }))
            } else {
                page.child(
                    o.card()
                        .child("Payload guidelines")
                        .when(value.is_empty(), |d| {
                            d.child(o.action("add-guide", "Add guidelines", cx, |o, _| {
                                o.open("Guidelines", Value::Null)
                            }))
                        })
                        .when(!value.is_empty(), |d| d.child(o.markdown(value, cx))),
                )
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn permissions_follow_assignee() {
        let mut v =
            serde_json::json!({"workspaceId":"w","assignee":"human","allowAllCommands":true});
        assert_eq!(
            super::task_body(&v, "title".into(), String::new()).unwrap()["allowAllCommands"],
            false
        );
        v["assignee"] = "agent".into();
        assert_eq!(
            super::task_body(&v, "title".into(), String::new()).unwrap()["allowAllCommands"],
            true
        );
        assert!(super::task_body(&v, String::new(), String::new()).is_none());
    }
}
