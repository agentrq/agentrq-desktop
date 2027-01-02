// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Adapt the wire records on the worker, including Markdown and interactive cards.
use crate::model::*;
use client::routes as api;
use content::{
    activity::{Activity, Decision, State},
    card::{Status, Surface},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use ui::theme::Tone;

pub(crate) fn relative(seconds: i64) -> String {
    match seconds {
        ..=59 => format!("{}s", seconds.max(0)),
        60..=3599 => format!("{}m", seconds / 60),
        3600..=86399 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}
#[test]
fn elapsed_units() {
    for (s, want) in [(-1, "0s"), (90, "1m"), (3600, "1h"), (86400, "1d")] {
        assert_eq!(relative(s), want);
    }
}
pub(crate) fn list_messages<'a>(
    task: &mut Task,
    newest_first: impl Iterator<Item = &'a api::Message>,
) {
    let finished = matches!(task.status.as_str(), "completed" | "rejected");
    task.pending = !finished && task.status == "notstarted" && task.human;
    let mut found = false;
    for m in newest_first {
        let meta = m.metadata.as_ref().unwrap_or(&Value::Null);
        let kind = meta["type"].as_str().unwrap_or_default();
        let at = || {
            m.created_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        };
        if !found && matches!(kind, "" | "elicitation_request") {
            task.last_word = at();
            task.asks = !finished
                && kind.is_empty()
                && m.sender.as_deref() == Some("agent")
                && m.text
                    .as_deref()
                    .is_some_and(|text| text.trim_end().ends_with('?'));
            found = true;
        }
        if !finished && meta["status"] == "pending" {
            match kind {
                "permission_request" if task.permission.is_none() => {
                    task.pending = true;
                    task.permission = pending_permission(m);
                }
                "elicitation_request" => {
                    let question = Message {
                        metadata: meta.clone(),
                        created: at(),
                        ..Default::default()
                    };
                    task.pending |= !crate::questions::expired(&question);
                }
                _ => {}
            }
        }
        if found && task.permission.is_some() {
            break;
        }
    }
}

pub fn summary(t: api::Task) -> Option<Task> {
    let status = t.status.unwrap_or_default();
    let created = t
        .created_at
        .as_deref()
        .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok());
    let mut task = Task {
        agent: t.agent.unwrap_or_default(),
        agent_model: t.agent_model.unwrap_or_default(),
        agent_effort: t.agent_effort.unwrap_or_default(),
        last_word: None,
        asks: false,
        permission: None,
        key: Key {
            space: t.workspace_id?,
            id: t.id?,
        },
        order: t
            .sort_order
            .filter(|v| *v != 0.)
            .unwrap_or_else(|| created.map_or(0., |v| v.timestamp_millis() as f64 / 1000.)),
        proposal: status == "notstarted"
            && t.assignee.as_deref() == Some("human")
            && t.created_by.as_deref() == Some("agent"),
        status,
        pending: false,
        human: t.assignee.as_deref() == Some("human"),
        yolo: t.allow_all_commands.unwrap_or_default(),
        chosen: t.chosen_agent.unwrap_or_default(),
        title: t
            .title
            .filter(|s| !s.is_empty())
            .or(t.body)
            .unwrap_or_else(|| "Untitled task".into()),
        created,
        updated: t
            .updated_at
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()),
        schedule: t.cron_schedule.unwrap_or_default(),
        missed_at: t.missed_at.unwrap_or_default(),
        age: created
            .map(|stamp| relative(chrono::Utc::now().timestamp() - stamp.timestamp()))
            .unwrap_or_default(),
        waiting_on: t.waiting_on.unwrap_or_default(),
        owner_picture: t
            .additional
            .get("owner")
            .and_then(|v| v["picture"].as_str())
            .unwrap_or_default()
            .into(),
        owner_id: t
            .additional
            .get("owner")
            .and_then(|v| v["userId"].as_str())
            .unwrap_or_default()
            .into(),
        owner: t
            .additional
            .get("owner")
            .and_then(|v| {
                v["name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| v["email"].as_str())
            })
            .unwrap_or_default()
            .to_owned(),
    };
    list_messages(&mut task, t.messages.iter().flatten().rev());
    Some(task)
}
/// Preserve the server's queue and recency order within each status.
pub fn overview(item: api::GetTasksOverviewReplyWorkspacesItem) -> Option<(String, Overview)> {
    let space = item.workspace_id?;
    let counts = item.counts.unwrap_or_default();
    let count = |key: &str| counts[key].as_u64().unwrap_or_default() as usize;
    let tasks = item.tasks.unwrap_or_default();
    let first = |statuses: [&str; 2]| {
        statuses.into_iter().find_map(|status| {
            let task = tasks.iter().find(|t| t.status.as_deref() == Some(status))?;
            Some(Task {
                key: Key {
                    space: space.clone(),
                    id: task.id.clone()?,
                },
                title: task.title.clone().unwrap_or_default(),
                status: status.into(),
                ..Default::default()
            })
        })
    };
    let overview = Overview {
        current: first(["ongoing", "blocked"]),
        next: first(["notstarted", "completed"]),
        queued: count("queued"),
        activity: [
            ("pending", Tone::Pending),
            ("blocked", Tone::Blocked),
            ("ongoing", Tone::Ongoing),
        ]
        .into_iter()
        .find_map(|(key, tone)| (count(key) > 0).then_some(tone)),
    };
    Some((space, overview))
}

pub fn workspace(w: api::Workspace) -> Option<Space> {
    if w.archived_at.is_some() {
        return None;
    }
    let commands = w
        .additional
        .get("agentCommands")
        .map(|v| commands(&v["commands"]))
        .unwrap_or_default();
    let mut agents: Vec<_> = w
        .additional
        .get("agents")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(agent)
        .collect();
    if agents.is_empty()
        && w.agent_connected == Some(true)
        && let Some(mut entry) = w
            .additional
            .get("agentClient")
            .cloned()
            .filter(Value::is_object)
    {
        entry["models"] = json!(w.agent_models);
        entry["effort"] = json!(w.agent_effort);
        entry["mode"] = w.additional.get("agentMode").cloned().unwrap_or_default();
        agents.extend(agent(&entry));
    }
    Some(Space {
        updated_at: w.updated_at.unwrap_or_default(),
        silence: w
            .no_answer_since
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|since| Silence {
                since: since.timestamp(),
                session: w.no_answer_session_id.unwrap_or_default(),
                tasks: w.no_answer_task_ids.unwrap_or_default(),
            }),
        send_delay: w.input_send_delay_seconds.unwrap_or_default().max(0) as u64,
        overview: None,
        supports_stop: w.agent_supports_stop.unwrap_or(false),
        ends_turns: w.agent_ends_turns.unwrap_or(false),
        allow_all: w.allow_all_commands.unwrap_or(false),
        agent_client: w
            .additional
            .get("agentClient")
            .and_then(|entry| entry["name"].as_str())
            .unwrap_or_default()
            .trim()
            .to_owned(),
        agents,
        id: w.id?,
        name: w.name?,
        parent: w.fork_of_id.unwrap_or_default(),
        parent_name: w.fork_of.and_then(|f| f.name).unwrap_or_default(),
        unfinished: w.unfinished_tasks.unwrap_or_default(),
        directory: w.working_directory.unwrap_or_default(),
        queued: 0,
        connected: w.agent_connected.unwrap_or(false),
        asking: w.agent_asking.unwrap_or(false),
        commands,
        command_details: w
            .additional
            .get("agentCommands")
            .and_then(|v| v["commands"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|c| {
                let name = c["name"].as_str().or_else(|| c.as_str())?;
                let hint = c["input"]["hint"]
                    .as_str()
                    .or_else(|| c["hint"].as_str())
                    .unwrap_or_default();
                Some((
                    slash(name),
                    (
                        c["description"].as_str().unwrap_or_default().into(),
                        hint.into(),
                    ),
                ))
            })
            .collect(),
    })
}
pub(crate) fn agent(v: &Value) -> Option<Agent> {
    let alias = v["name"].as_str().unwrap_or_default();
    let id = v["agent"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(alias);
    if id.is_empty() {
        return None;
    }
    let options = |report: &Value, key: &str| {
        if report["canSet"] != true {
            return Vec::new();
        }
        report[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| {
                let id = o["id"].as_str().filter(|s| !s.is_empty())?;
                Some((id.to_owned(), o["name"].as_str().unwrap_or(id).to_owned()))
            })
            .collect()
    };
    Some(Agent {
        id: id.into(),
        alias: alias.into(),
        name: v["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(id)
            .into(),
        groups: crate::agent_picker::properties(&v["models"]["models"], "group"),
        modes: crate::agent_picker::options(&v["mode"]["modes"]),
        mode_notes: crate::agent_picker::properties(&v["mode"]["modes"], "description"),
        mode: v["mode"]["currentMode"].as_str().unwrap_or_default().into(),
        models: options(&v["models"], "models"),
        efforts: options(&v["effort"], "efforts"),
        effort_help: v["effort"]["efforts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| Some((o["id"].as_str()?.into(), o["description"].as_str()?.into())))
            .collect(),
        model: v["models"]["currentModel"]
            .as_str()
            .unwrap_or_default()
            .into(),
        effort: v["effort"]["currentEffort"]
            .as_str()
            .unwrap_or_default()
            .into(),
    })
}
#[test]
fn picks_follow_the_tasks_agent() {
    let s=workspace(serde_json::from_value(json!({"id":"w","name":"Workspace","agents":[{"agent":"a"},{"agent":"b","name":"alias","models":{"canSet":true,"currentModel":"m","models":[{"id":"m"}]},"effort":{"canSet":false,"efforts":[{"id":"e"}]}}]})).unwrap()).unwrap();
    assert_eq!(s.current("").unwrap().id, "a");
    let b = s.current("alias").unwrap();
    assert_eq!(b.models[0].0, b.model);
    assert!(b.efforts.is_empty());
    assert!(s.current("stopped").is_none());
}
pub fn commands(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().or(v.as_str()))
        .filter(|name| !name.is_empty())
        .map(slash)
        .collect()
}
pub fn slash(name: &str) -> String {
    format!("/{}", name.trim_start_matches('/'))
}

/// Set `value` at a JSON Pointer as the web does: a path may leave out the
/// first slash, parents that are missing become objects, a list grows at its
/// end and null removes what is there.
pub fn assign(root: &mut Value, path: &str, value: Value) {
    let tokens: Vec<String> = match path {
        "" | "/" => vec![],
        _ => path
            .strip_prefix('/')
            .unwrap_or(path)
            .split('/')
            .map(|t| t.replace("~1", "/").replace("~0", "~"))
            .collect(),
    };
    let Some((last, parents)) = tokens.split_last() else {
        *root = if value.is_null() { json!({}) } else { value };
        return;
    };
    // As deep as a card's model is ever read.
    if parents.len() >= 64 {
        return;
    }
    if !root.is_object() && !root.is_array() {
        *root = json!({});
    }
    let mut dest = root;
    for name in parents {
        let Some(next) = entry(dest, name) else {
            return;
        };
        if !next.is_object() && !next.is_array() {
            *next = json!({});
        }
        dest = next;
    }
    if !value.is_null() {
        if let Some(slot) = entry(dest, last) {
            *slot = value;
        }
    } else if let Value::Object(map) = dest {
        map.remove(last);
    } else if let Value::Array(items) = dest
        && let Some(i) = index(last).filter(|i| *i < items.len())
    {
        items.remove(i);
    }
}
fn index(token: &str) -> Option<usize> {
    token
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| token.parse().ok())?
}
/// The place named `token` in a container, made if missing. A list takes one
/// more at its end; the web's gaps would be empty rows, and a huge number all
/// of the memory.
fn entry<'a>(dest: &'a mut Value, token: &str) -> Option<&'a mut Value> {
    match dest {
        Value::Object(map) => Some(map.entry(token).or_insert(Value::Null)),
        Value::Array(items) => {
            let i = index(token)?;
            if i == items.len() {
                items.push(Value::Null);
            }
            items.get_mut(i)
        }
        _ => None,
    }
}
#[test]
fn a_model_changes_as_the_web_changes_it() {
    let mut model = json!({"items":["a","b"],"name":"x","a/b":1});
    for (path, value) in [
        ("/items/2", json!("c")),
        ("items/0", json!("A")),
        ("/items/1", Value::Null),
        ("/items/9", json!("far")),
        ("/items/9", Value::Null),
        ("/items/4294967295", json!("huge")),
        ("/items/no", json!("name")),
        ("/name", Value::Null),
        ("/gone", Value::Null),
        ("/a~1b", json!(2)),
        ("/new/deep", json!(true)),
    ] {
        assign(&mut model, path, value);
    }
    assert_eq!(
        model,
        json!({"items":["A","c"],"a/b":2,"new":{"deep":true}})
    );
    assign(&mut model, "/a~1b/inside", json!(3));
    assert_eq!(model["a/b"], json!({"inside":3}));
    assign(&mut model, "/", Value::Null);
    assert_eq!(model, json!({}));
}

pub fn surface(meta: &Value) -> Option<Surface> {
    if meta["type"] != "a2ui" && meta["mode"] != "a2ui" {
        return None;
    }
    let mut id = None;
    let mut components = BTreeMap::new();
    let mut model = json!({});
    for m in meta["messages"].as_array()? {
        if let Some(v) = m.get("createSurface") {
            id = Some(v["surfaceId"].as_str()?.to_owned());
            model = v.get("dataModel").cloned().unwrap_or_else(|| json!({}));
            components.clear()
        }
        if let Some(v) = m.get("updateComponents").or_else(|| m.get("createSurface")) {
            for item in v["components"].as_array().into_iter().flatten() {
                components.insert(item["id"].as_str()?, item.clone());
                if components.len() > 200 {
                    return None;
                }
            }
        }
        if let Some(v) = m.get("updateDataModel") {
            assign(
                &mut model,
                v["path"].as_str().unwrap_or("/"),
                v["value"].clone(),
            )
        }
        if m.get("deleteSurface").is_some() {
            id = None
        }
    }
    let answer = meta
        .get("answered")
        .or_else(|| meta.get("content"))
        .filter(|v| !v.is_null());
    if let Some(sent) = answer.and_then(|v| v.get("dataModel")) {
        model = sent.clone()
    }
    if !components.contains_key("root") {
        return None;
    }
    Some(Surface {
        id: id?,
        components: components.into_values().collect(),
        model,
        status: if answer.is_some() {
            Status::Answered(
                answer
                    .and_then(|a| a["name"].as_str())
                    .unwrap_or("Answered")
                    .into(),
            )
        } else if meta["type"] == "elicitation_request" && meta["status"] != "pending" {
            Status::ReadOnly
        } else {
            Status::Ready
        },
    })
}
fn metadata(v: Option<Value>) -> Value {
    match v {
        Some(Value::String(s)) => serde_json::from_str(&s).unwrap_or_default(),
        v => v.unwrap_or_default(),
    }
}
// Keep the exact preview, including JSON numbers and duplicate keys. Show
// otherwise invisible characters before offering a decision.
pub(crate) fn visible(raw: &str) -> String {
    let mut result = String::new();
    for c in raw.chars() {
        if !matches!(c, '\n' | '\t' | '\'' | '"' | '\\')
            && (c.escape_debug().count() > 1
                || matches!(
                    c,
                    '\u{034f}'
                        | '\u{115f}'
                        | '\u{1160}'
                        | '\u{2800}'
                        | '\u{3164}'
                        | '\u{ffa0}'
                        | '\u{fe00}'..='\u{fe0f}'
                ))
        {
            result.push_str(&format!("⟨U+{:04X}⟩", c as u32))
        } else {
            result.push(c)
        }
    }
    result
}
fn permission(id: &str, meta: &Value) -> Permission {
    let field = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| meta[*k].as_str().filter(|s| !s.is_empty()))
            .unwrap_or_default()
    };
    let raw = field(&["inputPreview", "input_preview", "args"]);
    let preview = raw.trim();
    let tool = visible(field(&["toolName", "tool_name", "tool"]));
    let whole = meta["truncated"] != true
        && tool.chars().count() <= 128
        && !matches!(preview, "" | "null")
        && !preview.contains("(value unserializable)")
        && !(preview.contains('⋯') && preview.contains("elided"))
        && !preview.ends_with('…')
        && match serde_json::from_str::<Value>(preview) {
            Ok(Value::Object(map)) => !map.is_empty(),
            Ok(_) => true,
            Err(_) => {
                !preview.starts_with(['{', '"'])
                    && (!preview.starts_with('[') || preview.starts_with("[ "))
            }
        };
    let words = visible(field(&["description", "reason"]));
    let description = if words == tool || words == raw {
        String::new()
    } else {
        words
    };
    Permission {
        description,
        message: id.into(),
        request: field(&["requestId", "request_id"]).into(),
        tool,
        input: if matches!(preview, "" | "null" | "{}") {
            String::new()
        } else {
            visible(raw)
        },
        whole,
    }
}
pub fn pending_permission(message: &api::Message) -> Option<Permission> {
    let meta = message.metadata.as_ref()?;
    if meta["type"] != "permission_request" || meta["status"] != "pending" {
        return None;
    }
    let p = permission(message.id.as_deref()?, meta);
    (!p.request.is_empty()).then_some(p)
}
pub fn message(m: api::Message) -> Message {
    let text = m.text.unwrap_or_default();
    let id = m.id.unwrap_or_default();
    let mut meta = metadata(m.metadata);
    if m.waits_for_agent == Some(true) && (meta.is_null() || meta.is_object()) {
        meta["waitsForAgent"] = Value::Bool(true);
    }
    for (key, value) in [
        ("agentModel", m.agent_model),
        ("agentEffort", m.agent_effort),
        (
            "personName",
            m.additional
                .get("personName")
                .and_then(Value::as_str)
                .map(str::to_owned),
        ),
        ("sender", m.sender.clone().filter(|s| s == "slack")),
    ] {
        if let Some(value) = value
            && (meta.is_object() || meta.is_null())
        {
            meta[key] = Value::String(value);
        }
    }
    let field = |key: &str, old: &str| {
        meta[key]
            .as_str()
            .or(meta[old].as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let activity = if meta["type"] == "permission_request" {
        let p = permission(&id, &meta);
        Some(Activity::Permission {
            id: id.clone(),
            tool: p.tool,
            complete: p.whole && !p.request.is_empty(),
            input: p.input,
            reason: p.description,
            state: match meta["status"].as_str() {
                Some("pending") => State::Waiting,
                Some("allow" | "allow_always") => State::Answered(Decision::Allow),
                _ => State::Answered(Decision::Deny),
            },
        })
    } else {
        None
    };
    let surface = surface(&meta).or_else(|| crate::questions::form(&meta));
    let card = surface.as_ref().map(Surface::compile);
    Message {
        client_key: m.client_key.unwrap_or_default(),
        user_id: m.by_user_id.unwrap_or_default(),
        agent: m.agent,
        id,
        created: m
            .created_at
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok()),
        mine: m.sender.as_deref() != Some("agent"),
        document: Some(content::Document::parse(&text)),
        note: meta["agentNote"].as_str().map(content::Document::parse),
        text,
        files: m
            .attachments
            .into_iter()
            .flatten()
            .filter_map(|f| {
                Some(Attachment {
                    url: f.url,
                    selected: None,
                    id: f.id?,
                    filename: f.filename?,
                    mime: f.mime_type.unwrap_or_default(),
                })
            })
            .collect(),
        request: field("requestId", "request_id"),
        metadata: meta,
        waiting: m.not_delivered == Some(true),
        activity,
        card,
        surface,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offer_redelivery_only_for_a_message_withheld_by_stop() {
        let mut m = api::Message {
            waits_for_agent: Some(true),
            ..Default::default()
        };
        assert!(!message(m.clone()).waiting);
        m.not_delivered = Some(true);
        assert!(message(m).waiting);
    }
    #[test]
    fn review_uses_exact_input_and_rejects_partial_previews() {
        for input in [
            "",
            "null",
            "{ }",
            "{\"command\":",
            "ls…",
            "⋯ 200 characters elided ⋯",
            "(value unserializable)",
        ] {
            assert!(!permission("m", &json!({"args":input})).whole);
        }
        let mut m = api::Message {
            id: Some("m".into()),
            metadata: Some(
                json!({"type":"permission_request","request_id":"abc","status":"pending","tool":"Read","args":"x\u{200b}y"}),
            ),
            ..Default::default()
        };
        let p = pending_permission(&m).unwrap();
        assert!(p.whole);
        assert_eq!(p.input, "x⟨U+200B⟩y");
        assert_eq!(p.request, "abc");
        assert_eq!(visible("a'\\b\tc\n"), "a'\\b\tc\n");
        m.metadata.as_mut().unwrap()["status"] = json!("allow");
        assert!(pending_permission(&m).is_none());
    }
    #[test]
    fn message_types() {
        let msg=message(serde_json::from_value(json!({"id":"m","sender":"agent","metadata":{"type":"permission_request","request_id":"abc","toolName":"Read","inputPreview":"a","status":"pending"}})).unwrap());
        assert_eq!(msg.request, "abc");
        assert!(matches!(
            msg.activity,
            Some(Activity::Permission {
                state: State::Waiting,
                ..
            })
        ));
        let mut meta = json!({"type":"a2ui","messages":[{"createSurface":{"surfaceId":"s"}},{"updateComponents":{"components":[{"id":"root","component":"Text","text":"a"}]}},{"updateDataModel":{"path":"/a~1b/title","value":"new"}}]});
        let s = surface(&meta).unwrap();
        assert_eq!(s.model["a/b"]["title"], "new");
        assert_eq!(s.components.len(), 1);
        meta["messages"]
            .as_array_mut()
            .unwrap()
            .push(json!({"deleteSurface":{}}));
        assert!(surface(&meta).is_none());
        assert_eq!(metadata(Some(json!("{}"))), json!({}));
    }
    #[test]
    fn wire_records() {
        let t=summary(serde_json::from_value(json!({"id":"a","workspaceId":"w","owner":{"name":"Me","userId":"a1","picture":"/photo"},"status":"notstarted","assignee":"human"})).unwrap()).unwrap();
        assert!(t.pending);
        assert_eq!(t.owner, "Me");
        assert_eq!(t.owner_id, "a1");
        assert_eq!(t.owner_picture, "/photo");
        let w=workspace(serde_json::from_value(json!({"id":"w","name":"Work","agentCommands":{"commands":[{"name":"start"},"/end"]}})).unwrap()).unwrap();
        assert_eq!(w.commands, ["/start", "/end"]);
    }
}

#[test]
fn the_last_logo_is_not_an_attached_session() {
    for connected in [false, true] {
        let s=workspace(serde_json::from_value(json!({"id":"w","name":"W","agentClient":{"name":" codex-cli "},"agentConnected":connected})).unwrap()).unwrap();
        assert_eq!(s.agent_client, "codex-cli");
        assert_eq!(s.current("").is_some(), connected)
    }
}
#[test]
fn a_workspace_brings_its_allow_all_default() {
    let read = |v| {
        workspace(serde_json::from_value(v).unwrap())
            .unwrap()
            .allow_all
    };
    assert!(read(json!({"id":"w","name":"n","allowAllCommands":true})));
    assert!(!read(json!({"id":"w","name":"n"})));
}
