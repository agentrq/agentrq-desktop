// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use crate::{
    api::{Api, Error},
    routes::*,
    test_server::{TestServer, reply},
};
use serde_json::json;

#[test]
fn wire_records_preserve_omissions_explicit_values_and_extra_keys() {
    let raw = json!({"self":false, "upstreamAddr":"node", "extra":{"ok":true}});
    let instance: AdminClusterInstance = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(instance.this, Some(false));
    assert_eq!(instance.upstream_addr.as_deref(), Some("node"));
    assert_eq!(instance.additional["extra"]["ok"], true);
    assert_eq!(serde_json::to_value(instance).unwrap(), raw);

    let hook = Hook {
        size_bytes: Some(0),
        inputs: Some(vec![HookInputsItem {
            r#type: Some("text".into()),
            ..Default::default()
        }]),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(hook).unwrap(),
        json!({"sizeBytes":0, "inputs":[{"type":"text"}]})
    );
}

#[test]
fn news_policy_is_optional_on_settings_and_mailing_replies() {
    for policy in [None, Some(false), Some(true)] {
        let mut raw = json!({"settings":{"email":{"news":"off"}}});
        if let Some(to_all) = policy {
            raw["newsToAll"] = json!(to_all);
        }
        let read: GetAccountSettingsReply = serde_json::from_value(raw.clone()).unwrap();
        let saved: PutAccountSettingsReply = serde_json::from_value(raw.clone()).unwrap();
        assert_eq!(read.news_to_all, policy);
        assert_eq!(saved.news_to_all, policy);
        assert_eq!(serde_json::to_value(saved).unwrap(), raw);
    }

    let old: AdminMailings = serde_json::from_value(json!({"newsRecipients":1})).unwrap();
    assert_eq!(old.news_to_all, None);
    assert_eq!(old.news_lacks, None);
    let new: AdminMailings = serde_json::from_value(json!({
        "newsToAll":true, "newsLacks":"Missing sender"
    }))
    .unwrap();
    assert_eq!(new.news_to_all, Some(true));
    assert_eq!(new.news_lacks.as_deref(), Some("Missing sender"));
}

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
async fn upload_replays_the_same_bytes_and_account_with_fresh_cookies() {
    let server = TestServer::start(|r| {
        if r.target.ends_with("/refresh") {
            reply("200 OK", &["Set-Cookie: at=fresh; Path=/"], "{}")
        } else if r.header("cookie") == Some("at=fresh") {
            reply("200 OK", &[], "{}")
        } else {
            reply("401 Unauthorized", &[], "")
        }
    })
    .await;
    let api = Api::new(&server.url).unwrap().for_account(Some("default"));
    let body = vec![0, 255, 1, 128];
    post_account_import(body.clone())
        .account("chosen")
        .send(&api)
        .await
        .unwrap();
    let seen = server.requests();
    assert_eq!(seen.len(), 3);
    for attempt in [&seen[0], &seen[2]] {
        assert_eq!(attempt.body, body);
        assert_eq!(attempt.header("x-agentrq-page-account"), Some("chosen"));
    }
    assert_eq!(seen[2].header("cookie"), Some("at=fresh"));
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
    reopened.sign_out(false).await.unwrap();
}

#[macro_use]
mod account_and_machines;
mod action;
mod automation;
mod tasks;
mod teams;
mod workspaces;

#[tokio::test]
async fn a_rate_limit_delays_the_next_call_across_clones_without_replaying() {
    let server =
        TestServer::start(|_| reply("429 Too Many Requests", &["Retry-After: 1"], "")).await;
    let api = Api::new(&server.url).unwrap();
    let notices = api.page_notices();
    let error = get_auth_user().send(&api).await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "Too many requests. Try again in 1 second."
    );
    assert_eq!(
        *notices.borrow(),
        Some(crate::api::PageNotice::RateLimited(error.to_string()))
    );
    let start = tokio::time::Instant::now();
    let other = api.clone();
    assert!(matches!(
        get_auth_config().send(&other).await,
        Err(Error::RateLimited(1))
    ));
    assert!(start.elapsed() >= std::time::Duration::from_millis(950));
    assert_eq!(server.requests().len(), 2);
    assert!(matches!(api.limited(None).await, Error::RateLimited(60)));
    assert_eq!(
        api.limited(Some("0")).await.to_string(),
        "Too many requests. Try again in 60 seconds."
    );
}

#[tokio::test]
async fn database_outages_are_distinct_from_maintenance() {
    for (headers, body) in [
        (vec!["X-AgentRQ-Reason: databaseAway"], "proxy"),
        (vec![], r#"{"error":{"reason":"databaseAway"}}"#),
    ] {
        let server =
            TestServer::start(move |_| reply("503 Service Unavailable", &headers, body)).await;
        let api = Api::new(&server.url).unwrap();
        let err = get_workspaces_id_tasks_task_id("w", "t")
            .send(&api)
            .await
            .unwrap_err();
        assert_eq!(
            crate::live::DetailRead::failure(&err),
            crate::live::DetailRead::DatabaseAway
        );
    }
}

#[tokio::test]
async fn public_team_email_policy_requires_an_explicit_boolean_without_refresh() {
    for (status, body, expected) in [
        ("200 OK", r#"{"offered":true}"#, Some(true)),
        ("200 OK", r#"{"offered":false}"#, Some(false)),
        ("200 OK", "{}", None),
        ("200 OK", r#"{"offered":"true"}"#, None),
        ("200 OK", "unreadable", None),
        ("404 Not Found", "{}", None),
        ("401 Unauthorized", r#"{"offered":true}"#, None),
    ] {
        let server = TestServer::start(move |_| reply(status, &[], body)).await;
        let api = Api::new(&format!("{}/base", server.url)).unwrap();
        let result = get_public_addons_stripe_emails().send(&api).await;
        assert_eq!(result.ok().and_then(|v| v.offered), expected);
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(
            requests[0].target,
            "/base/api/v1/public/addons/stripe/emails"
        );
        assert!(requests[0].header("cookie").is_none());
    }
}
