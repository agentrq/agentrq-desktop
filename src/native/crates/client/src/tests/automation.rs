// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Exercise the typed requests used by the automation screens on the wire.
use super::*;
use crate::{api::Request, test_server::Seen};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

// First refuse the action. Only a second, explicit submission may send it again.
async fn action<T: serde::de::DeserializeOwned>(
    method: &str,
    path: &str,
    request: impl Fn() -> Request<T>,
    success: &'static str,
) -> (T, Seen) {
    let denied = AtomicBool::new(true);
    let server = TestServer::start(move |_| {
        if denied.swap(false, Ordering::SeqCst) {
            reply(
                "403 Forbidden",
                &[],
                r#"{"error":{"message":"Access denied"}}"#,
            )
        } else if success.is_empty() {
            reply("204 No Content", &[], "")
        } else {
            reply("200 OK", &[], success)
        }
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    assert!(
        matches!(request().send(&api).await, Err(Error::Http(403, v)) if v["error"]["message"]=="Access denied"),
        "{method} {path}"
    );
    assert_eq!(server.requests().len(), 1);
    let result = request().send(&api).await.unwrap();
    let mut calls = server.requests();
    assert_eq!(calls.len(), 2);
    for call in &calls {
        assert_eq!(call.method, method);
        assert_eq!(call.target, format!("/api/v1/{path}"));
        assert_eq!(call.body, calls[0].body);
    }
    (result, calls.pop().unwrap())
}

fn body(call: Seen) -> Value {
    serde_json::from_slice(&call.body).unwrap()
}

#[tokio::test]
async fn events_and_trigger_edits() {
    let (events, _) = action("GET", "events", get_events, r#"{"events":[{"id":"e"}]}"#).await;
    assert_eq!(events.events.unwrap()[0].id.as_deref(), Some("e"));
    let (_, create) = action(
        "POST",
        "events",
        || {
            post_events(&PostEventsBody {
                name: Some("ready".into()),
                ..Default::default()
            })
        },
        r#"{"event":{"id":"e"}}"#,
    )
    .await;
    assert_eq!(body(create), json!({"name":"ready"}));
    let (event, _) = action(
        "GET",
        "events/e",
        || get_events_id("e"),
        r#"{"event":{"name":"ready"}}"#,
    )
    .await;
    assert_eq!(event.event.unwrap().name.as_deref(), Some("ready"));
    let (_, edit) = action(
        "PATCH",
        "events/e",
        || {
            patch_events_id(
                "e",
                &PatchEventsIdBody {
                    payload_guidelines: Some("".into()),
                    ..Default::default()
                },
            )
        },
        "{}",
    )
    .await;
    assert_eq!(body(edit), json!({"payloadGuidelines":""}));
    let (runs, _) = action(
        "GET",
        "events/e/tasks",
        || get_events_id_tasks("e"),
        r#"{"tasks":[{"id":"t","workspaceId":"w"}],"made":{"issues":[{"id":"i","projectId":"p","teamId":"team","identifier":"QA-2"}]}}"#,
    )
    .await;
    let runs = json!(runs);
    assert_eq!(runs["tasks"][0]["workspaceId"], "w");
    assert_eq!(runs["made"]["issues"][0]["projectId"], "p");
    let project =
        json!({"targetKind":"project","targetId":"p","title":"Review","body":"{{EVENT_PAYLOAD}}"});
    let (_, request) = action(
        "POST",
        "events/e/triggers",
        || post_events_id_triggers("e", &Default::default()).json(&project),
        r#"{"eventTrigger":{"id":"p1","targetKind":"project","targetId":"p"}}"#,
    )
    .await;
    assert_eq!(body(request), project);
    let (_, create) = action(
        "POST",
        "events/e/triggers",
        || {
            post_events_id_triggers("e", &Default::default())
                .json(&json!({"workspaceId":"w","title":"Check","assignee":"human"}))
        },
        "{}",
    )
    .await;
    assert_eq!(body(create)["workspaceId"], "w");
    let (rows, _) = action(
        "GET",
        "events/e/triggers",
        || get_events_id_triggers("e"),
        r#"{"eventTriggers":[{"id":"t"}]}"#,
    )
    .await;
    assert_eq!(rows.event_triggers.unwrap()[0].id.as_deref(), Some("t"));
    let patch = json!({"keepOmitted":true,"allowAllCommands":false});
    let (_, edit) = action(
        "PATCH",
        "events/e/triggers/t",
        || patch_events_id_triggers_trigger_id("e", "t", &Default::default()).json(&patch),
        "{}",
    )
    .await;
    assert_eq!(body(edit), patch);
    action(
        "DELETE",
        "events/e/triggers/t",
        || delete_events_id_triggers_trigger_id("e", "t"),
        "",
    )
    .await;
    action("DELETE", "events/e", || delete_events_id("e"), "").await;
}

#[tokio::test]
async fn hook_upload_registration_and_delivery() {
    action("GET", "hooks", get_hooks, r#"{"hooks":[]}"#).await;
    let bytes = vec![31, 139, 8, 0];
    for (_, call) in [
        action(
            "POST",
            "hooks",
            || post_hooks(bytes.clone()),
            r#"{"id":"h"}"#,
        )
        .await,
        action(
            "PUT",
            "hooks/h",
            || put_hooks_id("h", bytes.clone()),
            r#"{"id":"h"}"#,
        )
        .await,
    ] {
        assert_eq!(call.header("content-encoding"), Some("gzip"));
        assert_eq!(call.header("content-type"), Some("application/wasm"));
        assert_eq!(call.body, bytes);
    }
    action(
        "GET",
        "hooks/registrations",
        get_hooks_registrations,
        r#"{"registrations":[]}"#,
    )
    .await;
    let (made, create) = action(
        "POST",
        "hooks/registrations",
        || {
            post_hooks_registrations(&HookRegistrationRequest {
                hook_id: Some("h".into()),
                name: Some("Inbox".into()),
                routes: Some(json!({"new":"e"})),
                ..Default::default()
            })
        },
        r#"{"id":"r","urlWithToken":"once"}"#,
    )
    .await;
    assert_eq!(made.url_with_token.as_deref(), Some("once"));
    assert_eq!(body(create)["routes"], json!({"new":"e"}));
    let (reg, _) = action(
        "GET",
        "hooks/registrations/r",
        || get_hooks_registrations_id("r"),
        r#"{"secretsSet":["token"]}"#,
    )
    .await;
    assert!(reg.url_with_token.is_none());
    let (_, toggle) = action(
        "PATCH",
        "hooks/registrations/r",
        || {
            patch_hooks_registrations_id(
                "r",
                &HookRegistrationRequest {
                    enabled: Some(false),
                    ..Default::default()
                },
            )
        },
        "{}",
    )
    .await;
    assert_eq!(body(toggle), json!({"enabled":false}));
    let (rotated, _) = action(
        "POST",
        "hooks/registrations/r/rotateToken",
        || post_hooks_registrations_id_rotate_token("r"),
        r#"{"urlWithToken":"new"}"#,
    )
    .await;
    assert_eq!(rotated.url_with_token.as_deref(), Some("new"));
    let (history, _) = action(
        "GET",
        "hooks/registrations/r/deliveries?limit=50&before=d",
        || {
            get_hooks_registrations_id_deliveries("r")
                .query("limit", 50)
                .query("before", "d")
        },
        r#"{"deliveries":[{"id":"a","eventNames":["request.received"],"replayable":false,"status":"published"}]}"#,
    )
    .await;
    let history = json!(history);
    assert_eq!(
        history["deliveries"][0]["eventNames"][0],
        "request.received"
    );
    assert_eq!(history["deliveries"][0]["replayable"], false);
    action(
        "POST",
        "hooks/registrations/r/deliveries/d/replay",
        || post_hooks_registrations_id_deliveries_delivery_id_replay("r", "d"),
        "",
    )
    .await;
    action(
        "DELETE",
        "hooks/registrations/r",
        || delete_hooks_registrations_id("r"),
        "",
    )
    .await;
    action("DELETE", "hooks/h", || delete_hooks_id("h"), "").await;
}

#[tokio::test]
async fn workflow_steps_layout_and_versioned_replacement() {
    action("GET", "workflows", get_workflows, r#"{"workflows":[]}"#).await;
    let (_, create) = action(
        "POST",
        "workflows",
        || {
            post_workflows(&PostWorkflowsBody {
                name: Some("review".into()),
                start_event_id: Some("e".into()),
                ..Default::default()
            })
        },
        "{}",
    )
    .await;
    assert_eq!(body(create), json!({"name":"review","startEventId":"e"}));
    action(
        "GET",
        "workflows/f",
        || get_workflows_id("f"),
        r#"{"workflow":{"id":"f"}}"#,
    )
    .await;
    let layout = json!({"step:s":{"x":32,"y":64}}).to_string();
    let (_, moved) = action(
        "PATCH",
        "workflows/f",
        || {
            patch_workflows_id(
                "f",
                &PatchWorkflowsIdBody {
                    layout: Some(json!(layout)),
                    ..Default::default()
                },
            )
        },
        "{}",
    )
    .await;
    assert_eq!(body(moved), json!({"layout":layout}));
    let (runs, _) = action(
        "GET",
        "workflows/f/tasks",
        || get_workflows_id_tasks("f"),
        r#"{"tasks":[{"id":"n","status":"notstarted"},{"id":"o","status":"ongoing"},{"id":"b","status":"blocked"},{"id":"r","status":"rejected"},{"id":"d","status":"completed"}]}"#,
    )
    .await;
    let runs = json!(runs);
    let states: Vec<_> = runs["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        states,
        ["notstarted", "ongoing", "blocked", "rejected", "completed"]
    );
    action(
        "GET",
        "workflows/f/steps",
        || get_workflows_id_steps("f"),
        r#"{"workflowSteps":[]}"#,
    )
    .await;
    let step = json!({"workspaceId":"w","eventId":"e","title":"Review"});
    let (_, created) = action(
        "POST",
        "workflows/f/steps",
        || post_workflows_id_steps("f", &Default::default()).json(&step),
        "{}",
    )
    .await;
    assert_eq!(body(created), step);
    let (_, cleared) = action(
        "PATCH",
        "workflows/f/steps/s",
        || {
            patch_workflows_id_steps_step_id(
                "f",
                "s",
                &PatchWorkflowsIdStepsStepIdBody {
                    emit_event_id: Some(String::new()),
                    ..Default::default()
                },
            )
        },
        "{}",
    )
    .await;
    assert_eq!(body(cleared), json!({"emitEventId":""}));
    action(
        "DELETE",
        "workflows/f/steps/s",
        || delete_workflows_id_steps_step_id("f", "s"),
        "",
    )
    .await;
    let (read, _) = action(
        "GET",
        "workflows/f/text",
        || get_workflows_id_text("f"),
        r#"{"text":"- event:ready","version":"v1"}"#,
    )
    .await;
    let (_, written) = action(
        "PUT",
        "workflows/f/text",
        || {
            put_workflows_id_text(
                "f",
                &PutWorkflowsIdTextBody {
                    version: read.version.clone(),
                    text: Some("- event:sent".into()),
                    ..Default::default()
                },
            )
        },
        "{}",
    )
    .await;
    assert_eq!(body(written), json!({"text":"- event:sent","version":"v1"}));
    action("DELETE", "workflows/f", || delete_workflows_id("f"), "").await;
}

#[tokio::test]
async fn review_text_confirm_and_stop_archive_transfers() {
    let (file, _) = action("GET", "account/export", get_account_export, "archive").await;
    let (team, _) = action(
        "GET",
        "data/team/export?of=t",
        || get_data_kind_export("team").query("of", "t"),
        "team",
    )
    .await;
    action(
        "GET",
        "account/import",
        get_account_import,
        r#"{"import":null}"#,
    )
    .await;
    action(
        "GET",
        "data/team/import",
        || get_data_kind_import("team"),
        r#"{"import":null}"#,
    )
    .await;
    let checked = r#"{"import":{"status":"checked","approval":"a"}}"#;
    let text = r#"{"text":"Check this"}"#;
    let (_, preview) = action(
        "POST",
        "account/import",
        || post_account_import(file.clone()),
        checked,
    )
    .await;
    assert_eq!(preview.body, b"archive");
    assert_eq!(preview.header("content-type"), Some("application/gzip"));
    let (read, _) = action(
        "POST",
        "account/import?text=0&approval=a",
        || {
            post_account_import(file.clone())
                .query("text", 0)
                .query("approval", "a")
        },
        text,
    )
    .await;
    assert_eq!(read.text.as_deref(), Some("Check this"));
    let (_, confirm) = action(
        "POST",
        "account/import?confirm=true&approval=a",
        || {
            post_account_import(file.clone())
                .query("confirm", true)
                .query("approval", "a")
        },
        "{}",
    )
    .await;
    assert_eq!(confirm.body, preview.body);
    action(
        "POST",
        "account/import/files/stop",
        post_account_import_files_stop,
        "{}",
    )
    .await;
    let (_, preview) = action(
        "POST",
        "data/team/import",
        || post_data_kind_import("team", team.clone()),
        checked,
    )
    .await;
    assert_eq!(preview.body, b"team");
    let (read, _) = action(
        "POST",
        "data/team/import?text=1&approval=a",
        || {
            post_data_kind_import("team", team.clone())
                .query("text", 1)
                .query("approval", "a")
        },
        text,
    )
    .await;
    assert_eq!(read.additional["text"], "Check this");
    let (_, confirm) = action(
        "POST",
        "data/team/import?confirm=true&approval=a",
        || {
            post_data_kind_import("team", team.clone())
                .query("confirm", true)
                .query("approval", "a")
        },
        "{}",
    )
    .await;
    assert_eq!(confirm.body, preview.body);
    let (_, import) = action(
        "POST",
        "skills/import",
        || {
            post_skills_import(&PostSkillsImportBody {
                skills: Some(vec!["review".into()]),
                workspace_ids: Some(vec!["w".into()]),
                overwrite: Some(false),
                url: Some("https://example.org/repo".into()),
                ..Default::default()
            })
        },
        r#"{"imported":[]}"#,
    )
    .await;
    assert_eq!(
        body(import),
        json!({"skills":["review"],"workspaceIds":["w"],"overwrite":false,"url":"https://example.org/repo"})
    );
}

#[tokio::test]
async fn scheduled_runs_and_paused_work() {
    let task = json!({"task":{"cronSchedule":"0 9 * * *","title":"Daily"}});
    let (_, new) = action(
        "POST",
        "workspaces/w/tasks",
        || post_workspaces_id_tasks("w", &Default::default()).json(&task),
        "{}",
    )
    .await;
    assert_eq!(body(new), task);
    let (runs, _) = action(
        "GET",
        "workspaces/w/tasks",
        || get_workspaces_id_tasks("w"),
        r#"{"tasks":[{"parentId":"p"}]}"#,
    )
    .await;
    assert_eq!(runs.tasks.unwrap()[0].parent_id.as_deref(), Some("p"));
    action(
        "GET",
        "teams/t/tasks",
        || get_teams_team_id_tasks("t"),
        r#"{"tasks":[]}"#,
    )
    .await;
    let (_, updated) = action(
        "PUT",
        "workspaces/w/tasks/p/scheduled",
        || put_workspaces_id_tasks_task_id_scheduled("w", "p", &Default::default()).json(&task),
        "{}",
    )
    .await;
    assert_eq!(body(updated), task);
    action(
        "GET",
        "account/paused-tasks",
        get_account_paused_tasks,
        r#"{"tasks":[]}"#,
    )
    .await;
    let (paused, _) = action(
        "GET",
        "account/paused-work",
        get_account_paused_work,
        r#"{"total":2,"paused":[{"id":"t","kind":"trigger","eventName":"release"},{"id":"s","kind":"step","workflowName":"ship"}]}"#,
    )
    .await;
    let paused = json!(paused);
    assert_eq!(paused["paused"][0]["eventName"], "release");
    assert_eq!(paused["paused"][1]["workflowName"], "ship");
    for selection in [json!({"taskIds":["p"]}), json!({"all":true})] {
        let (_, start) = action(
            "POST",
            "account/paused-tasks/start",
            || post_account_paused_tasks_start(&Default::default()).json(&selection),
            "{}",
        )
        .await;
        assert_eq!(body(start), selection);
    }
    for selection in [
        json!({"triggerIds":["a"]}),
        json!({"stepIds":["a"]}),
        json!({"all":true}),
    ] {
        let (result, start) = action(
            "POST",
            "account/paused-work/start",
            || post_account_paused_work_start(&Default::default()).json(&selection),
            r#"{"started":["a"]}"#,
        )
        .await;
        assert_eq!(result.started.unwrap(), ["a"]);
        assert_eq!(body(start), selection);
    }
}

#[tokio::test]
async fn webhook_subscriptions_secrets_and_deliveries() {
    action("GET", "webhooks/eventTypes", get_webhooks_event_types, "{}").await;
    action(
        "GET",
        "workspaces/w/webhooks",
        || get_workspaces_id_webhooks("w"),
        r#"{"webhooks":[]}"#,
    )
    .await;
    let (_, create) = action(
        "POST",
        "workspaces/w/webhooks",
        || {
            post_workspaces_id_webhooks(
                "w",
                &WebhookRequest {
                    url: Some("https://example.org/receive".into()),
                    events: Some(vec!["task.*".into()]),
                    ..Default::default()
                },
            )
        },
        "{}",
    )
    .await;
    assert_eq!(body(create)["events"], json!(["task.*"]));
    action(
        "GET",
        "workspaces/w/webhooks/h",
        || get_workspaces_id_webhooks_hook("w", "h"),
        r#"{"webhook":{"id":"h"}}"#,
    )
    .await;
    let (_, toggle) = action(
        "PATCH",
        "workspaces/w/webhooks/h",
        || {
            patch_workspaces_id_webhooks_hook(
                "w",
                "h",
                &WebhookRequest {
                    enabled: Some(false),
                    ..Default::default()
                },
            )
        },
        "{}",
    )
    .await;
    assert_eq!(body(toggle), json!({"enabled":false}));
    action(
        "POST",
        "workspaces/w/webhooks/h/secret/reveal",
        || post_workspaces_id_webhooks_hook_secret_reveal("w", "h"),
        "{}",
    )
    .await;
    action(
        "POST",
        "workspaces/w/webhooks/h/secret/rotate",
        || post_workspaces_id_webhooks_hook_secret_rotate("w", "h"),
        "{}",
    )
    .await;
    action(
        "POST",
        "workspaces/w/webhooks/h/test",
        || post_workspaces_id_webhooks_hook_test("w", "h"),
        "{}",
    )
    .await;
    let (history, _) = action(
        "GET",
        "workspaces/w/webhooks/h/deliveries",
        || get_workspaces_id_webhooks_hook_deliveries("w", "h"),
        r#"{"deliveries":[{"id":"d","messageId":"msg_d","eventType":"task.created","status":200}]}"#,
    )
    .await;
    let history = json!(history);
    assert_eq!(history["deliveries"][0]["messageId"], "msg_d");
    assert_eq!(history["deliveries"][0]["status"], 200);
    action(
        "DELETE",
        "workspaces/w/webhooks/h",
        || delete_workspaces_id_webhooks_hook("w", "h"),
        "",
    )
    .await;
}
