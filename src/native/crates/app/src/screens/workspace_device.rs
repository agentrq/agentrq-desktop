// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace preferences and the optional cache of opened tasks. The live
//! worker is the only writer. Keep a separate store from the draft writer.
use client::{
    api::{Api, Result},
    local::Local,
    routes as r,
};
use serde_json::{Value, json};

pub(crate) fn open(profile: &str, api: &Api, user: &r::AuthenticatedUser) -> Result<Local> {
    let owner = user
        .cache_key
        .as_deref()
        .filter(|v| !v.is_empty())
        .or(user.id.as_deref())
        .unwrap_or_default();
    let account = user
        .additional
        .get("accountId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Local::open(
        &system::directory()?.join(client::local::PAGES),
        profile,
        api.server(),
        owner,
        account,
    )
}
fn keep(stamp: i64, days: i64, now: i64) -> bool {
    days == 0 || stamp >= now.saturating_sub(days.saturating_mul(86400))
}
pub(crate) fn update(local: &mut Local, values: Value) -> Result<Vec<String>> {
    let prefs = &mut local.settings.preferences;
    for (key, value) in values.as_object().into_iter().flatten() {
        if let Some(v) = value.as_str() {
            prefs.insert(key.clone(), v.to_string());
        }
    }
    let days = prefs
        .get("retention")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let now = chrono::Utc::now().timestamp();
    let clear = values["clear"] == true || !prefs.get("cache").is_some_and(|v| v == "true");
    prefs.retain(|k, v| {
        !k.starts_with("task:")
            || !clear
                && serde_json::from_str::<Value>(v)
                    .ok()
                    .and_then(|v| v["time"].as_i64())
                    .is_some_and(|s| keep(s, days, now))
    });
    let muted = prefs
        .iter()
        .filter_map(|(k, v)| {
            k.strip_prefix("alerts:")
                .filter(|_| v == "false")
                .map(str::to_string)
        })
        .collect();
    local.save()?;
    Ok(muted)
}
pub(crate) fn remember(local: &mut Local, task: &r::Task) -> Result<()> {
    let prefs = &mut local.settings.preferences;
    if !prefs.get("cache").is_some_and(|v| v == "true") {
        return Ok(());
    }
    let Some(id) = &task.id else { return Ok(()) };
    let key = format!("task:{id}");
    let stamp = chrono::Utc::now().timestamp();
    let entry = json!({"time":stamp,"id":id,"workspaceId":task.workspace_id,"title":task.title,"body":task.body,"status":task.status,"createdAt":task.created_at,"assignee":task.assignee});
    if let Some(previous) = prefs
        .get(&key)
        .and_then(|v| serde_json::from_str::<Value>(v).ok())
        && previous["time"].as_i64().unwrap_or(0) > stamp - 60
        && previous["body"] == entry["body"]
        && previous["title"] == entry["title"]
        && previous["status"] == entry["status"]
    {
        return Ok(());
    }
    prefs.insert(key, entry.to_string());
    local.save()
}
pub(crate) fn snapshot(local: &Local) -> Value {
    let mut out = json!({});
    let mut tasks = Vec::new();
    for (key, value) in &local.settings.preferences {
        if key.starts_with("task:") {
            if let Ok(v) = serde_json::from_str::<Value>(value) {
                tasks.push(v)
            }
        } else {
            out[key] = json!(value)
        }
    }
    out["tasks"] = json!(tasks);
    out
}
#[test]
fn retention_boundary() {
    assert!(keep(1, 0, 9999999));
    assert!(keep(10, 7, 604810));
    assert!(!keep(9, 7, 604810));
}

#[test]
fn task_cache_is_opt_in_and_scoped() {
    let dir = std::env::temp_dir().join(format!(
        "workspace-device-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    let store = |owner| Local::open(&dir, "default", "http://localhost", owner, "").unwrap();
    let mut local = store("alice");
    let task = r::Task {
        id: Some("test".into()),
        title: Some("Draft".into()),
        ..Default::default()
    };
    remember(&mut local, &task).unwrap();
    assert_eq!(snapshot(&local)["tasks"], json!([]));
    let muted = update(
        &mut local,
        json!({"alerts:w":"false","cache":"true","retention":"7"}),
    )
    .unwrap();
    assert_eq!(muted, vec!["w"]);
    remember(&mut local, &task).unwrap();
    remember(&mut local, &task).unwrap();
    assert_eq!(snapshot(&store("alice"))["tasks"][0]["title"], "Draft");
    assert_eq!(snapshot(&store("bob"))["tasks"], json!([]));
    assert!(
        update(&mut local, json!({"alerts:w":"true","clear":true}))
            .unwrap()
            .is_empty()
    );
    assert_eq!(snapshot(&store("alice"))["tasks"], json!([]));
    std::fs::remove_dir_all(dir).unwrap();
}
