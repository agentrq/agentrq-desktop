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

pub(crate) fn open(
    root: &std::path::Path,
    profile: &str,
    api: &Api,
    user: &r::AuthenticatedUser,
) -> Result<Local> {
    let (owner, account) = client::local::person(user);
    Local::open(
        &root.join(client::local::PAGES),
        profile,
        api.server(),
        owner,
        account,
    )
}
// The desktop default applies only to a known workspace in an open store.
// An explicit workspace choice wins over an older account-wide preference.
pub(crate) fn cache_on(workspace: &str, value: Option<&str>) -> bool {
    !workspace.is_empty() && value.is_none_or(|v| v == "true")
}

fn keep(stamp: i64, days: i64, now: i64) -> bool {
    days == 0 || stamp >= now.saturating_sub(days.saturating_mul(86400))
}
pub(crate) fn update(local: &mut Local, values: Value) -> Result<Vec<String>> {
    write(local, values).map(|(muted, _)| muted)
}

// Report only the payload bytes removed from the requested workspace.
// Retention cleanup can also remove unrelated entries during the same write.
pub(crate) fn write(local: &mut Local, values: Value) -> Result<(Vec<String>, usize)> {
    let mut freed = 0;
    let prefs = &mut local.settings.preferences;
    for (key, value) in values.as_object().into_iter().flatten() {
        if key != "clearWorkspace"
            && let Some(v) = value.as_str()
        {
            prefs.insert(key.clone(), v.to_string());
        }
    }
    // Older profiles used one setting for the whole account. Preserve it as
    // a fallback until a workspace has made its own choice.
    let now = chrono::Utc::now().timestamp();
    let mut expired = Vec::new();
    for (key, raw) in prefs.iter().filter(|(k, _)| k.starts_with("task:")) {
        let entry = serde_json::from_str::<Value>(raw).unwrap_or_default();
        let id = entry["workspaceId"].as_str().unwrap_or_default();
        let setting = |name: &str| {
            prefs
                .get(&format!("{name}:{id}"))
                .or_else(|| prefs.get(name))
                .map(String::as_str)
        };
        let days = setting("retention")
            .and_then(|s| s.parse().ok())
            .filter(|n| matches!(n, 7 | 30 | 90))
            .unwrap_or(0);
        let clear = values["clearWorkspace"].as_str() == Some(id);
        if clear {
            freed += raw.len();
        }
        if clear
            || !cache_on(id, setting("cache"))
            || !entry["time"].as_i64().is_some_and(|s| keep(s, days, now))
        {
            expired.push(key.clone());
        }
    }
    for key in expired {
        prefs.remove(&key);
    }
    let muted = prefs
        .iter()
        .filter_map(|(k, v)| {
            k.strip_prefix("alerts:")
                .filter(|_| v == "false")
                .map(str::to_string)
        })
        .collect();
    local.save()?;
    Ok((muted, freed))
}
pub(crate) fn merge_workspace(local: &mut Local, old: &str, into: &str) -> Result<Vec<String>> {
    let prefs = &mut local.settings.preferences;
    for name in ["alerts", "silence", "cache", "retention"] {
        if let Some(value) = prefs.remove(&format!("{name}:{old}")) {
            let key = format!("{name}:{into}");
            if (name == "alerts" && value == "false")
                || (name == "silence"
                    && !prefs
                        .get(&key)
                        .is_some_and(|s| super::account_notifications::active_silence(s)))
            {
                prefs.insert(key, value);
            } else {
                prefs.entry(key).or_insert(value);
            }
        }
    }
    for (key, raw) in prefs.iter_mut() {
        if key.starts_with("task:")
            && let Ok(mut entry) = serde_json::from_str::<Value>(raw)
            && entry["workspaceId"] == old
        {
            entry["workspaceId"] = json!(into);
            *raw = entry.to_string();
        }
    }
    update(local, Value::Null)
}
pub(crate) fn cache_enabled(local: &Local) -> bool {
    let prefs = &local.settings.preferences;
    prefs.get("cache").is_none_or(|v| v == "true")
        || prefs
            .iter()
            .any(|(k, v)| k.starts_with("cache:") && v == "true")
}
pub(crate) fn remember(local: &mut Local, task: &r::Task) -> Result<()> {
    let prefs = &mut local.settings.preferences;
    let workspace = task.workspace_id.as_deref().unwrap_or_default();
    let choice = prefs
        .get(&format!("cache:{workspace}"))
        .or_else(|| prefs.get("cache"))
        .map(String::as_str);
    if !cache_on(workspace, choice) {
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
        && previous["workspaceId"] == entry["workspaceId"]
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
    let mut bytes = 0;
    for (key, value) in &local.settings.preferences {
        if key.starts_with("task:") {
            if let Ok(v) = serde_json::from_str::<Value>(value) {
                bytes += value.len();
                tasks.push(v)
            }
        } else {
            out[key] = json!(value)
        }
    }
    out["bytes"] = json!(bytes);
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
fn task_cache_defaults_on_and_respects_account_and_workspace_choices() {
    let dir = std::env::temp_dir().join(format!(
        "workspace-device-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    let store = |owner| Local::open(&dir, "default", "http://localhost", owner, "").unwrap();
    let mut local = store("alice");
    let task = r::Task {
        id: Some("test".into()),
        workspace_id: Some("w".into()),
        title: Some("Draft".into()),
        ..Default::default()
    };
    assert!(cache_enabled(&local));
    remember(
        &mut local,
        &r::Task {
            id: Some("unknown".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(snapshot(&local)["tasks"], json!([]));
    remember(&mut local, &task).unwrap();
    assert_eq!(snapshot(&store("alice"))["tasks"][0]["title"], "Draft");
    local.settings.preferences.insert(
        "task:test".into(),
        json!({"time":1,"workspaceId":"w","title":"Old"}).to_string(),
    );
    update(&mut local, Value::Null).unwrap();
    assert_eq!(snapshot(&store("alice"))["tasks"][0]["title"], "Old");
    update(&mut local, json!({"cache":"false"})).unwrap();
    remember(&mut local, &task).unwrap();
    assert_eq!(snapshot(&local)["tasks"], json!([]));
    assert!(!cache_enabled(&local));
    update(&mut local, json!({"cache:x":"true"})).unwrap();
    assert!(cache_enabled(&local));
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
    let mut other = task.clone();
    other.id = Some("other".into());
    other.workspace_id = Some("x".into());
    remember(&mut local, &other).unwrap();
    let before = snapshot(&local)["bytes"].as_u64().unwrap();
    let (_, freed) = write(&mut local, json!({"clearWorkspace":"w"})).unwrap();
    assert_eq!(
        snapshot(&local)["bytes"].as_u64().unwrap() + freed as u64,
        before
    );
    assert!(freed > 0);
    assert_eq!(
        write(&mut local, json!({"clearWorkspace":"w"})).unwrap().1,
        0
    );
    let snap = snapshot(&local);
    assert_eq!(snap["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(snap["tasks"][0]["workspaceId"], "x");
    assert!(snap["clearWorkspace"].is_null());
    assert!(snap["bytes"].as_u64().unwrap() > 0);
    remember(&mut local, &task).unwrap();
    update(&mut local, json!({"cache:x":"false"})).unwrap();
    remember(&mut local, &other).unwrap();
    assert_eq!(snapshot(&local)["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(snapshot(&local)["tasks"][0]["workspaceId"], "w");
    assert!(
        update(&mut local, json!({"alerts:w":"true","clearWorkspace":"w"}))
            .unwrap()
            .is_empty()
    );
    assert_eq!(snapshot(&store("alice"))["tasks"], json!([]));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn merged_workspace_keeps_mutes_and_updates_cached_search_results() {
    let root = std::env::temp_dir().join(format!("device-{}", getrandom::u64().unwrap()));
    let open = || Local::open(&root, "default", "https://test.invalid", "user", "").unwrap();
    let mut local = open();
    let silence = json!({"until":chrono::Utc::now().timestamp()+60,"kinds":["task.created"]});
    let task = json!({"workspaceId":"old","time":chrono::Utc::now().timestamp(),"title":"old"});
    update(
        &mut local,
        json!({"alerts:old":"false","alerts:w":"true","silence:w":"","silence:old":silence.to_string(),
        "task:t":task.to_string(),"retention:old":"30","retention:w":"7"}),
    )
    .unwrap();
    assert_eq!(merge_workspace(&mut local, "old", "w").unwrap(), ["w"]);
    let data = snapshot(&open());
    assert_eq!(data["alerts:w"], "false");
    assert_eq!(data["retention:w"], "7");
    assert_eq!(data["silence:w"], silence.to_string());
    assert!(data["alerts:old"].is_null());
    assert_eq!(data["tasks"][0]["workspaceId"], "w");
    assert_eq!(data["tasks"][0]["title"], "old");
    std::fs::remove_dir_all(root).unwrap();
}
