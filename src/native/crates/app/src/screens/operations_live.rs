// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Exercise the same requests and page loaders as the signed-in app.
use super::{hooks, id, list, load, s};
use client::{
    api::{Api, Result},
    routes::*,
};
use serde_json::json;
#[tokio::test]
#[ignore = "requires a disposable pinned server and root login"]
async fn pinned_operations() -> Result<()> {
    let api = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap())?;
    post_auth_root_login(&PostAuthRootLoginBody {
        root_token: Some(std::env::var("CLIENT_TEST_TOKEN").unwrap()),
        ..Default::default()
    })
    .send(&api)
    .await?;
    let suffix = chrono::Utc::now().timestamp_millis();
    let space = post_workspaces(&Default::default())
        .json(&json!({"workspace":{"name":format!("sky{suffix}"),"description":"scratch"}}))
        .send(&api)
        .await?
        .workspace
        .unwrap()
        .id
        .unwrap();
    let ev = post_events(&PostEventsBody {
        name: Some(format!("event_{suffix}")),
        payload_guidelines: Some("test".into()),
        ..Default::default()
    })
    .send(&api)
    .await?
    .event
    .unwrap()
    .id
    .unwrap();
    let evs = load("V007", api.clone(), "").await?;
    assert!(list(&evs["events"]).iter().any(|e| id(e) == ev));
    let input = json!({"workspaceId":space,"title":"Observe","body":"{{EVENT_PAYLOAD}}","assignee":"human","allowAllCommands":false,"emitEventId":""});
    let trigger = post_events_id_triggers(&ev, &Default::default())
        .json(&input)
        .send(&api)
        .await?
        .event_trigger
        .unwrap()
        .id
        .unwrap();
    let detail = load("V006", api.clone(), &ev).await?;
    assert_eq!(id(&detail["triggers"][0]), trigger);
    let peer = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap())?;
    post_auth_root_login(&PostAuthRootLoginBody {
        root_token: Some(std::env::var("CLIENT_TEST_TOKEN").unwrap()),
        ..Default::default()
    })
    .send(&peer)
    .await?;
    let base = &detail["triggers"][0];
    let mut mine = super::event_detail::fields(base);
    mine["body"] = json!("local edit");
    patch_events_id_triggers_trigger_id(&ev, &trigger, &Default::default())
        .json(&json!({"keepOmitted":true,"title":"Peer title"}))
        .send(&peer)
        .await?;
    let current = get_events_id_triggers(&ev).send(&api).await?;
    assert_eq!(current.updates_keep_omitted, Some(true));
    let saved = &json!(current.event_triggers)[0];
    let patch = super::event_detail::reconcile(base, &mut mine, saved, false).unwrap();
    assert_eq!(patch, json!({"keepOmitted":true,"body":"local edit"}));
    let reply = patch_events_id_triggers_trigger_id(&ev, &trigger, &Default::default())
        .json(&patch)
        .send(&api)
        .await?;
    let updated = json!(reply.event_trigger);
    assert_eq!(updated["title"], "Peer title");
    assert_eq!(updated["body"], "local edit");
    let mut concurrent = super::event_detail::fields(base);
    concurrent["title"] = json!("different title");
    assert_eq!(
        super::event_detail::reconcile(base, &mut concurrent, &updated, false).unwrap_err(),
        json!({"title":"Peer title"})
    );
    assert_eq!(concurrent["title"], "different title");
    delete_events_id_triggers_trigger_id(&ev, &trigger)
        .send(&api)
        .await?;
    let wf = post_workflows(&Default::default())
        .json(&json!({"name":format!("review_{suffix}"),"description":"test","startEventId":ev}))
        .send(&api)
        .await?
        .workflow
        .unwrap()
        .id
        .unwrap();
    let mut payload = input;
    payload["eventId"] = json!(ev);
    let step = post_workflows_id_steps(&wf, &Default::default())
        .json(&payload)
        .send(&api)
        .await?
        .workflow_step
        .unwrap()
        .id
        .unwrap();
    assert!(
        list(&load("V030", api.clone(), "").await?["workflows"])
            .iter()
            .any(|w| id(w) == wf)
    );
    let layout = json!({format!("step:{step}"):{"x":321,"y":32}});
    patch_workflows_id(
        &wf,
        &PatchWorkflowsIdBody {
            layout: Some(json!(layout.to_string())),
            ..Default::default()
        },
    )
    .send(&api)
    .await?;
    let w = load("V029", api.clone(), &wf).await?;
    assert_eq!(w["positions"], layout);
    assert_eq!(id(&w["steps"][0]), step);
    assert!(!s(&w["text"]).is_empty());
    put_workflows_id_text(
        &wf,
        &PutWorkflowsIdTextBody {
            text: Some(s(&w["text"]).into()),
            version: Some(s(&w["version"]).into()),
            ..Default::default()
        },
    )
    .send(&api)
    .await?;
    delete_workflows_id(&wf).send(&api).await?;
    let initial = load("V012", api.clone(), "").await?;
    if let Ok(path) = std::env::var("OPS_GENERIC_WASM") {
        assert_eq!(initial["allowUserHooks"], true);
        let hook = post_hooks(hooks::compress(std::fs::File::open(path)?)?)
            .send(&api)
            .await?
            .id
            .unwrap();
        let available = load("V010", api.clone(), "").await?;
        assert!(list(&available["hooks"]).iter().any(|h| id(h) == hook));
        let r = post_hooks_registrations(&HookRegistrationRequest {
            name: Some("Test".into()),
            hook_id: Some(hook.clone()),
            inputs: Some(json!({"token":"test-fixture-token"})),
            routes: Some(json!({"request.received":ev})),
            ..Default::default()
        })
        .send(&api)
        .await?;
        let key = r.id.unwrap();
        assert!(r.url_with_token.is_some());
        let rotated = post_hooks_registrations_id_rotate_token(&key)
            .send(&api)
            .await?;
        assert!(rotated.url_with_token != r.url_with_token);
        let d = load("V011", api.clone(), &key).await?;
        assert_eq!(id(&d["registration"]), key);
        delete_hooks_registrations_id(&key).send(&api).await?;
        delete_hooks_id(&hook).send(&api).await?;
    }
    let devices = load("V018", api.clone(), "").await?;
    if let Some(device) = list(&devices["machines"])
        .iter()
        .find(|m| Some(id(m)) == std::env::var("OPS_TEST_MACHINE").ok() && m["online"] == true)
    {
        let key = id(device);
        let agent = format!("observer-{suffix}");
        let body = SaveMachineCustomAgentRequest {
            name: Some("Observer".into()),
            command: Some(vec!["/bin/cat".into()]),
            ..Default::default()
        };
        put_machines_id_custom_agents_agent(&key, &agent, &body)
            .send(&api)
            .await?;
        let detail = load("V017", api.clone(), &key).await?;
        assert!(
            list(&detail["custom"]["agents"])
                .iter()
                .any(|v| id(v) == agent)
        );
        delete_machines_id_custom_agents_agent(&key, &agent)
            .send(&api)
            .await?;
        let launch = LaunchAgent {
            kind: Some("claude-code".into()),
            machine_id: Some(key),
            cols: Some(100),
            rows: Some(32),
            ..Default::default()
        };
        let session = post_workspaces_id_agent(&space, &launch)
            .send(&api)
            .await?
            .session
            .unwrap()
            .id
            .unwrap();
        let current = load("V024", api.clone(), &session).await?;
        assert_eq!(id(&current["session"]), session);
        assert!(
            post_sessions_id_terminal_ticket(&session)
                .send(&api)
                .await?
                .ticket
                .is_some()
        );
        let next = post_sessions_id_restart(
            &session,
            &TerminalSize {
                cols: Some(80),
                rows: Some(24),
                ..Default::default()
            },
        )
        .send(&api)
        .await?
        .session
        .unwrap()
        .id
        .unwrap();
        assert_ne!(session, next);
        delete_sessions_id(&next).send(&api).await?;
    }
    assert!(load("V024", api.clone(), &ev).await?["session"].is_null());
    delete_events_id(&ev).send(&api).await?;
    delete_workspaces_id(&space).send(&api).await?;
    Ok(())
}
