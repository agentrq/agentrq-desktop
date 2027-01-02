// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Each signed-in worker owns its inbox. A late create response can only
//! address the session that started it, even if another server reuses IDs.
use super::*;
use serde_json::json;

pub const CACHE: &str = if cfg!(feature = "preview") {
    "agentrq-preview"
} else {
    "agentrq-native"
};
pub type Inbox = Sender<(Key, String)>;

pub fn enabled(local: Option<&client::local::Local>, space: &str) -> bool {
    local
        .and_then(|v| v.settings.preferences.get(&format!("auto_title_{space}")))
        .is_none_or(|v| v != "off")
}

pub async fn count(api: &Api, space: String) -> Result<()> {
    r::post_telemetry(&r::PostTelemetryBody {
        action: Some("local_ai_title_generate".into()),
        workspace_id: Some(space),
        ..Default::default()
    })
    .send(api)
    .await
}

pub async fn name(api: Api, key: Key, events: Receiver<title::Event>, session: Inbox) {
    while let Ok(event) = events.recv().await {
        if let title::Event::Finished(result) = event {
            if let Ok(value) = result {
                let _ = rename(&api, &key, value, &session).await;
            }
            break;
        }
    }
}

async fn rename(api: &Api, key: &Key, value: String, session: &Inbox) -> Result<()> {
    if value.trim().is_empty() || session.is_closed() {
        return Ok(());
    }
    let current = r::get_workspaces_id_tasks_task_id(&key.space, &key.id)
        .send(api)
        .await?;
    if current.task.and_then(|task| task.title).as_deref() == Some("Untitled")
        && !session.is_closed()
    {
        r::patch_workspaces_id_tasks_task_id_title(&key.space, &key.id, &Default::default())
            .json(&json!({"title":{"value":value}}))
            .send(api)
            .await?;
    }
    Ok(())
}
