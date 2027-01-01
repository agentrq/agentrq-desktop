// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Task pages share a client. Exercise the exact scope, payload and refusal for each request.
use super::*;

action!(
    overview,
    get_tasks_overview(),
    "GET",
    "tasks/overview",
    json!(null),
    json!({"workspaces":[{"workspaceId":"w","counts":{"pending":1},"tasks":[{"id":"t","status":"ongoing"}]}]})
);
action!(
    counts,
    get_workspaces_id_tasks_counts("w").query("withForks", true),
    "GET",
    "workspaces/w/tasks/counts?withForks=true",
    json!(null),
    json!({"notstarted":2,"scheduled":1,"pending":0})
);
action!(
    detail,
    get_workspaces_id_tasks_task_id("w", "t"),
    "GET",
    "workspaces/w/tasks/t",
    json!(null),
    json!({"task":{"id":"t","status":"paused","cronSchedule":"0 9 * * 1","waitingOn":2}})
);
action!(
    tools,
    get_workspaces_id_tasks_task_id_tool_calls("w", "t"),
    "GET",
    "workspaces/w/tasks/t/tool-calls",
    json!(null),
    json!({"toolCalls":[{"id":"c","taskId":"t","toolName":"read"}]})
);
action!(
    plan,
    get_workspaces_id_tasks_task_id_plan("w", "t"),
    "GET",
    "workspaces/w/tasks/t/plan",
    json!(null),
    json!({"plan":{"version":2,"content":"Review"}})
);
action!(
    people,
    get_workspaces_id_tasks_task_id_people("w", "t"),
    "GET",
    "workspaces/w/tasks/t/people",
    json!(null),
    json!({"people":[{"id":"member","former":true}]})
);
action!(
    block,
    patch_workspaces_id_tasks_task_id_blockers(
        "w",
        "t",
        &PatchWorkspacesIdTasksTaskIdBlockersBody {
            add_task_ids: Some(vec!["a".into()]),
            ..Default::default()
        }
    ),
    "PATCH",
    "workspaces/w/tasks/t/blockers",
    json!({"addTaskIds":["a"]}),
    json!({"task":{"waitingOn":1}})
);
action!(
    unblock,
    patch_workspaces_id_tasks_task_id_blockers(
        "w",
        "t",
        &PatchWorkspacesIdTasksTaskIdBlockersBody {
            remove_task_ids: Some(vec!["a".into()]),
            ..Default::default()
        }
    ),
    "PATCH",
    "workspaces/w/tasks/t/blockers",
    json!({"removeTaskIds":["a"]}),
    json!({"task":{"waitingOn":0}})
);
action!(
    pano_files,
    post_pano_id_attachments(
        "doc",
        &PostPanoIdAttachmentsBody {
            files: Some(vec![PanoUpload {
                filename: Some("a.txt".into()),
                mime_type: Some("text/plain".into()),
                data: Some("YQ==".into()),
                ..Default::default()
            }]),
            ..Default::default()
        }
    ),
    "POST",
    "pano/doc/attachments",
    json!({"files":[{"filename":"a.txt","mimeType":"text/plain","data":"YQ=="}]}),
    json!({"attachments":[{"id":"a"}]})
);

action!(
    personal_presets,
    get_account_presets(),
    "GET",
    "account/presets",
    json!(null),
    json!({"presets":[{"name":"review","body":"Personal"}]})
);
action!(
    personal_create,
    post_account_presets(&PostAccountPresetsBody {
        name: Some("review".into()),
        body: Some("Personal".into()),
        ..Default::default()
    }),
    "POST",
    "account/presets",
    json!({"name":"review","body":"Personal"}),
    json!({"preset":{"name":"review"}})
);
action!(
    personal_edit,
    put_account_presets_name(
        "review",
        &PutAccountPresetsNameBody {
            name: Some("check".into()),
            body: Some("Changed".into()),
            ..Default::default()
        }
    ),
    "PUT",
    "account/presets/review",
    json!({"name":"check","body":"Changed"}),
    json!({"preset":{"name":"check"}})
);
action!(
    personal_delete,
    delete_account_presets_name("check"),
    "DELETE",
    "account/presets/check",
    json!(null),
    json!(null)
);

action!(
    workspace_presets,
    get_workspaces_id_presets("w"),
    "GET",
    "workspaces/w/presets",
    json!(null),
    json!({"presets":[{"name":"review","body":"Workspace"}]})
);
action!(
    workspace_create,
    post_workspaces_id_presets(
        "w",
        &PostWorkspacesIdPresetsBody {
            name: Some("review".into()),
            body: Some("Workspace".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/presets",
    json!({"name":"review","body":"Workspace"}),
    json!({"preset":{"name":"review"}})
);
action!(
    workspace_edit,
    put_workspaces_id_presets_name(
        "w",
        "review",
        &PutWorkspacesIdPresetsNameBody {
            name: Some("check".into()),
            body: Some("Changed".into()),
            ..Default::default()
        }
    ),
    "PUT",
    "workspaces/w/presets/review",
    json!({"name":"check","body":"Changed"}),
    json!({"preset":{"name":"check"}})
);
action!(
    workspace_delete,
    delete_workspaces_id_presets_name("w", "check"),
    "DELETE",
    "workspaces/w/presets/check",
    json!(null),
    json!(null)
);

#[tokio::test]
async fn attachments_preserve_bytes_and_report_permissions() {
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/workspaces/w/tasks/t/attachments/a" => reply(
            "200 OK",
            &["content-type: application/octet-stream"],
            "a\0b",
        ),
        _ => reply("403 Forbidden", &[], r#"{"error":"Denied"}"#),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let download =
        |id: &str| get_workspaces_id_tasks_task_id_attachments_attachment_id("w", "t", id);
    assert_eq!(download("a").send(&api).await.unwrap(), b"a\0b");
    assert!(matches!(
        download("hidden").send(&api).await,
        Err(Error::Http(403, _))
    ));
    assert_eq!(server.requests().len(), 2);
    assert!(
        server
            .requests()
            .iter()
            .all(|req| req.method == "GET" && req.body.is_empty())
    );
}
