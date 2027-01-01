// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use crate::{
    api::{Api, Error},
    routes::*,
    test_server::{TestServer, reply},
};
use serde_json::json;

#[tokio::test]
async fn server_failures_and_encoded_routes() {
    let server = TestServer::start(|r| match r.target.as_str() {
        "/base/api/v1/sentry" => reply("200 OK", &[], "null"),
        "/base/api/v1/workspaces" => {
            reply("503 Unavailable", &[], r#"{"error":{"message":"upgrade"}}"#)
        }
        "/base/api/v1/workspaces/a%20b?filter=a%26b" => {
            reply("200 OK", &[], r#"{"workspace":{"id":"a b","newField":1}}"#)
        }
        _ => reply("401 Unauthorized", &[], ""),
    })
    .await;
    let api = Api::new(&format!("{}/base", server.url)).unwrap();
    assert!(
        matches!(get_workspaces().send(&api).await,Err(Error::Maintenance(v)) if v["error"]["message"]=="upgrade")
    );
    assert_eq!(server.requests().len(), 1);
    assert!(get_sentry().send(&api).await.unwrap().is_null());
    let ws = get_workspaces_id("a b")
        .query("filter", "a&b")
        .send(&api)
        .await
        .unwrap()
        .workspace
        .unwrap();
    assert_eq!(ws.additional["newField"], 1);
    assert!(matches!(
        get_workspaces_id("..").send(&api).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        get_auth_user().send(&api).await,
        Err(Error::Expired)
    ));
    assert_eq!(
        server.requests().last().unwrap().target,
        "/base/api/v1/auth/refresh"
    );
}

#[tokio::test]
async fn renew_once_and_bound_transfers() {
    let server = TestServer::start(|r| {
        if r.target.ends_with("refresh") {
            reply("200 OK", &["Set-Cookie: at=valid; Path=/"], "{}")
        } else if r.header("cookie") == Some("at=valid") {
            reply("200 OK", &[], "{}")
        } else {
            reply("401 Unauthorized", &[], "")
        }
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let (a, b) = tokio::join!(get_workspaces().send(&api), get_workspaces().send(&api));
    a.unwrap();
    b.unwrap();
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|r| r.target.ends_with("refresh"))
            .count(),
        1
    );
    assert!(matches!(
        get_workspaces().limits(1, 1).send(&api).await,
        Err(Error::TooLarge)
    ));
    assert!(matches!(
        post_account_import(vec![1, 2])
            .limits(1, 5)
            .send(&api)
            .await,
        Err(Error::TooLarge)
    ));
    assert_eq!(
        get_workspaces_id_tasks_task_id_attachments_attachment_id("a", "b", "c")
            .send(&api)
            .await
            .unwrap(),
        b"{}"
    );
}

#[tokio::test]
#[ignore = "requires an isolated pinned server with root login enabled"]
async fn pinned_server() {
    let api = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap()).unwrap();
    assert_eq!(
        get_auth_config()
            .send(&api)
            .await
            .unwrap()
            .root_login_enabled,
        Some(true)
    );
    post_auth_root_login(&PostAuthRootLoginBody {
        root_token: Some(std::env::var("CLIENT_TEST_TOKEN").unwrap()),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    let user = get_auth_user().send(&api).await.unwrap();
    assert!(user.id.is_some());
    let body = serde_json::from_value(json!({"workspace":{"name":"test","description":"scratch"}}))
        .unwrap();
    let id = post_workspaces(&body)
        .send(&api)
        .await
        .unwrap()
        .workspace
        .unwrap()
        .id
        .unwrap();
    assert!(
        get_workspaces()
            .send(&api)
            .await
            .unwrap()
            .workspaces
            .unwrap()
            .iter()
            .any(|w| w.id.as_ref() == Some(&id))
    );
    let live = crate::live::Live::start(api.clone()).unwrap();
    let mut frames = live.subscribe();
    tokio::time::timeout(std::time::Duration::from_secs(8), async {
        loop {
            let frame = frames.recv().await.unwrap();
            assert!(frame.errors.is_empty(), "{:?}", frame.errors);
            if frame.state.workspaces.contains_key(&id) {
                break;
            }
        }
    })
    .await
    .unwrap();
    let task=serde_json::from_value(json!({"task":{"title":"trial","body":"scratch","createdBy":"human","assignee":"agent","status":"notstarted"}})).unwrap();
    let task_id = post_workspaces_id_tasks(&id, &task)
        .send(&api)
        .await
        .unwrap()
        .task
        .unwrap()
        .id
        .unwrap();
    get_workspaces_id_tasks_task_id(&id, &task_id)
        .send(&api)
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(8), async {
        loop {
            let frame = frames.recv().await.unwrap();
            assert!(frame.errors.is_empty(), "{:?}", frame.errors);
            if frame.state.tasks.contains_key(&task_id) {
                break;
            }
        }
    })
    .await
    .unwrap();
    drop(live);
    post_auth_refresh().send(&api).await.unwrap();
    delete_workspaces_id(&id).send(&api).await.unwrap();
    post_auth_logout().send(&api).await.unwrap();
    assert!(matches!(
        get_auth_user().send(&api).await,
        Err(Error::Expired)
    ));
}

#[tokio::test]
async fn addon_and_file_contracts() {
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/workspaces/w/webhooks/h" => {
            reply("200 OK", &[], r#"{"webhook":{"id":"h","enabled":false}}"#)
        }
        "/api/v1/teams/t/projects" => {
            reply("200 OK", &[], r#"{"projects":[{"id":"p","name":"Test"}]}"#)
        }
        "/api/v1/sessions/s/terminal/ticket" => {
            reply("200 OK", &[], r#"{"ticket":"t","expiresIn":60}"#)
        }
        "/api/v1/account/export" => reply(
            "200 OK",
            &[
                "Content-Disposition: attachment; filename=file.gz",
                r#"X-AgentRQ-Export-Notes: [{"text":"note"}]"#,
            ],
            "contents",
        ),
        _ => reply("204 No Content", &[], ""),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let hook = get_workspaces_id_webhooks_hook("w", "h")
        .send(&api)
        .await
        .unwrap();
    assert_eq!(hook.webhook.unwrap().enabled, Some(false));
    let projects = get_teams_team_projects("t").send(&api).await.unwrap();
    assert_eq!(projects.projects.unwrap()[0].id.as_deref(), Some("p"));
    let ticket = post_sessions_id_terminal_ticket("s")
        .send(&api)
        .await
        .unwrap();
    assert_eq!(ticket.ticket.as_deref(), Some("t"));
    let export = get_account_export().response(&api).await.unwrap();
    assert_eq!(export.notes[0].text, "note");
    assert_eq!(export.body, b"contents");
    post_machines_id_confirm(
        "m",
        &MachineConfirmation {
            connected_from: Some("local".into()),
            ..Default::default()
        },
    )
    .send(&api)
    .await
    .unwrap();
    let user = AuthenticatedUser::default();
    assert!(matches!(
        user.attachments(get_workspaces(), &[4 << 20]),
        Err(Error::TooLarge)
    ));
}

#[tokio::test]
async fn cancellation_and_maintenance_while_renewing() {
    use std::time::Duration;
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/auth/refresh" => reply("503 Unavailable", &[], "{}"),
        "/api/v1/workspaces" => reply("401 Unauthorized", &[], ""),
        _ => vec![crate::test_server::Step::Wait(5000)],
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    assert!(matches!(
        get_workspaces().send(&api).await,
        Err(Error::Maintenance(_))
    ));
    let session = api.clone();
    let pending = tokio::spawn(async move { get_machines().send(&session).await });
    tokio::time::timeout(Duration::from_secs(2), async {
        while server.requests().len() < 3 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    assert!(matches!(
        get_machines()
            .timeout(Duration::from_millis(20))
            .send(&api)
            .await,
        Err(Error::Timeout)
    ));
}

/// Stand in for the guest with the same Set-Cookie values a real login
/// supplies. Only host-only domains need filling in for the cookie reader.
#[tokio::test]
#[ignore = "requires an isolated pinned server with root login enabled"]
async fn pinned_guest_transfer() {
    let base = std::env::var("CLIENT_TEST_SERVER").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let profile = || {
        crate::session::Profiles::with_lock(dir.path().to_owned(), Some(&base))
            .unwrap()
            .active()
            .unwrap()
    };
    let session = profile();
    let sign_in = session.start_sign_in().unwrap();
    let response = reqwest::Client::new()
        .post(format!("{base}/api/v1/auth/root/login"))
        .header("x-requested-with", "fetch")
        .header("content-type", "application/json")
        .body(json!({"rootToken":std::env::var("CLIENT_TEST_TOKEN").unwrap()}).to_string())
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success());
    let cookies = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|header| {
            let mut cookie =
                crate::sign_in::Cookie::parse(header.to_str().unwrap().to_owned()).unwrap();
            if cookie.domain().is_none() {
                cookie.set_domain(sign_in.request.allowed_host.clone())
            }
            cookie
        })
        .collect();
    let user = sign_in.finish(cookies).await.unwrap();
    let reopened = profile();
    reopened.refresh().await.unwrap();
    assert_eq!(
        get_auth_user().send(&reopened.api).await.unwrap().id,
        user.id
    );
    reopened.sign_out().await.unwrap();
}

// Exercise each action through the HTTP client twice. A refusal must surface
// intact and neither a denial nor a successful write may trigger a replay.
macro_rules! action {
    ($name:ident, $request:expr, $method:literal, $path:literal, $body:tt, $response:tt) => {
        #[tokio::test]
        async fn $name() {
            let response = json!($response);
            let server = TestServer::start(move |r| {
                if r.header("x-agentrq-page-account") == Some("denied") {
                    return reply("403 Forbidden", &[], r#"{"error":"Permission denied"}"#);
                }
                if response.is_null() {
                    reply("204 No Content", &[], "")
                } else {
                    reply("200 OK", &[], &response.to_string())
                }
            }).await;
            let api = Api::new(&server.url).unwrap();
            let result = $request.send(&api).await.unwrap();
            assert_eq!(json!(result), json!($response));
            let denied = $request.account("denied").send(&api).await;
            assert!(matches!(denied, Err(Error::Http(403, ref v)) if v["error"] == "Permission denied"), "{denied:?}");
            let requests = server.requests();
            assert_eq!(requests.len(), 2);
            for r in requests {
                assert_eq!(r.method, $method);
                assert_eq!(r.target, concat!("/api/v1/", $path));
                if json!($body).is_null() {
                    assert!(r.body.is_empty());
                } else {
                    assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.body).unwrap(), json!($body));
                }
            }
        }
    };
}

action!(machine_custom_list, get_machines_id_custom_agents("m"), "GET", "machines/m/custom-agents", null, {"agents":[]});
action!(machine_custom_save, put_machines_id_custom_agents_agent("m","sky",&SaveMachineCustomAgentRequest {
    name: Some("Sky".into()), command: Some(vec!["/opt/my agent".into(),"--stdio".into()]), ..Default::default()
}), "PUT", "machines/m/custom-agents/sky", {"name":"Sky","command":["/opt/my agent","--stdio"]}, {"agents":[{"id":"sky","name":"Sky","command":["/opt/my agent","--stdio"]}]});
action!(machine_custom_remove, delete_machines_id_custom_agents_agent("m","sky"), "DELETE", "machines/m/custom-agents/sky", null, {"agents":[]});
action!(machine_gateway_read, get_machines_id_acp_gateway("m"), "GET", "machines/m/acp-gateway", null, {"default":"/local/gateway"});
action!(machine_gateway_save, put_machines_id_acp_gateway("m",&SetMachineAcpGatewayRequest {program:Some("/opt/gateway".into()),..Default::default()}), "PUT", "machines/m/acp-gateway", {"program":"/opt/gateway"}, {"program":"/opt/gateway"});
action!(machine_gateway_clear, put_machines_id_acp_gateway("m",&SetMachineAcpGatewayRequest {program:Some(String::new()),..Default::default()}), "PUT", "machines/m/acp-gateway", {"program":""}, {"default":"/local/gateway"});

action!(machine_list, get_machines(), "GET", "machines", null, {"machines":[{"id":"m","online":false}]});
action!(machine_detail, get_machines_id("m"), "GET", "machines/m", null, {"machine":{"id":"m","sessionCeiling":4}});
action!(machine_limit, patch_machines_id("m",&MachineChanges{max_sessions:Some(3),..Default::default()}), "PATCH", "machines/m", {"maxSessions":3}, {"machine":{"id":"m","maxSessions":3}});
action!(machine_restore_default, patch_machines_id("m",&Default::default()).json(&json!({"maxSessions":null})), "PATCH", "machines/m", {"maxSessions":null}, {"machine":{"id":"m"}});
action!(machine_disable, patch_machines_id("m",&MachineChanges{enabled:Some(false),..Default::default()}), "PATCH", "machines/m", {"enabled":false}, {"machine":{"id":"m","enabled":false}});
action!(machine_enable, patch_machines_id("m",&MachineChanges{enabled:Some(true),..Default::default()}), "PATCH", "machines/m", {"enabled":true}, {"machine":{"id":"m","enabled":true}});
action!(
    machine_delete,
    delete_machines_id("m"),
    "DELETE",
    "machines/m",
    null,
    null
);
action!(machine_enrol, post_machines_codes(), "POST", "machines/codes", {}, {"code":"test-code"});
action!(machine_restart, post_machines_id_restart("m",&RestartMachine{version:Some(String::new()),..Default::default()}), "POST", "machines/m/restart", {"version":""}, {"status":"ok"});
action!(machine_confirm, post_machines_id_confirm("m",&MachineConfirmation{connected_from:Some("::1".into()),..Default::default()}), "POST", "machines/m/confirm", {"connectedFrom":"::1"}, {"status":"ok"});
action!(machine_sessions, get_machines_id_sessions("m"), "GET", "machines/m/sessions", null, {"sessions":[{"id":"s","status":"running"}]});
action!(machine_agents, get_machines_id_acp_agents("m"), "GET", "machines/m/acp-agents", null, {"agents":[{"id":"sky"}]});
action!(machine_registry, get_acp_registry_agents(), "GET", "acp-registry/agents", null, {"agents":[{"id":"sky","name":"Sky"}]});
action!(machine_sign_in, get_machines_id_agent_sign_in("m").query("agent","sky"), "GET", "machines/m/agent-sign-in?agent=sky", null, {"agent":"sky","ways":[{"id":"token","saved":false}]});
action!(machine_save_key, put_machines_id_agent_sign_in_key("m",&SaveAgentKeyRequest{agent:Some("sky".into()),way:Some("token".into()),key:Some("sample".into()),..Default::default()}), "PUT", "machines/m/agent-sign-in/key", {"agent":"sky","way":"token","key":"sample"}, {"status":"ok"});
action!(machine_clear_key, put_machines_id_agent_sign_in_key("m",&SaveAgentKeyRequest{agent:Some("sky".into()),way:Some("token".into()),key:Some(String::new()),..Default::default()}), "PUT", "machines/m/agent-sign-in/key", {"agent":"sky","way":"token","key":""}, {"status":"ok"});
action!(machine_launch, post_workspaces_id_agent("w",&LaunchAgent{machine_id:Some("m".into()),kind:Some("acp-gateway".into()),agent:Some("sky".into()),..Default::default()}), "POST", "workspaces/w/agent", {"machineId":"m","kind":"acp-gateway","agent":"sky"}, {"session":{"id":"s"}});
action!(session_open, get_sessions_id("s"), "GET", "sessions/s", null, {"session":{"id":"s","machineId":"m"}});
action!(
    session_stop,
    delete_sessions_id("s"),
    "DELETE",
    "sessions/s",
    null,
    null
);
action!(
    session_interrupt,
    post_sessions_id_interrupt("s"),
    "POST",
    "sessions/s/interrupt",
    null,
    null
);
action!(session_restart, post_sessions_id_restart("s",&TerminalSize{cols:Some(90),rows:Some(30),..Default::default()}), "POST", "sessions/s/restart", {"cols":90,"rows":30}, {"session":{"id":"next"}});
action!(session_terminal, post_sessions_id_terminal_ticket("s"), "POST", "sessions/s/terminal/ticket", null, {"ticket":"single-use","expiresIn":10});

mod automation;
