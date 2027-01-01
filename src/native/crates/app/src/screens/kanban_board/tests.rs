// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Board ordering, routing and write scenarios.
use super::*;

#[test]
fn routing_and_ownership() {
    let b = Board::demo();
    let k = &b.tasks[1].key;
    let scope = Scope::resolve("/workspaces/w1/board/chat/t1?q=x", &b);
    assert_eq!(scope.workspace, "w0");
    assert_eq!(
        scope.chat(k, "/workspaces/w0/board?q=x"),
        "/workspaces/w1/board/chat/t1?q=x"
    );
    assert_eq!(Scope::default().chat(k, "/kanban"), "/kanban/chat/w1/t1");
}
#[test]
fn order_and_constraints() {
    let mut state = State::default();
    for (i, s) in [
        "ongoing", "ongoing", "rejected", "cron", "paused", "blocked",
    ]
    .iter()
    .enumerate()
    {
        state.cards.push(
            Card::from_wire(
                serde_json::from_value(json!({"id":i.to_string(),"status":s,"sortOrder":i+1}))
                    .unwrap(),
                &Scope::default(),
            )
            .unwrap(),
        )
    }
    assert_eq!(state.adjacent_card(2, 0, "down", false), Some((2, 1)));
    assert_eq!(state.adjacent_card(2, 1, "right", false), Some((3, 0)));
    assert_eq!(state.adjacent_card(1, 0, "left", true), None);
    assert_eq!(state.adjacent_card(1, 0, "left", false), Some((0, 0)));
    assert_eq!(state.adjacent_card(2, 1, "up", false), Some((2, 0)));
    assert_eq!(state.adjacent_card(2, 1, "home", false), Some((2, 0)));
    assert_eq!(state.adjacent_card(2, 0, "end", false), Some((2, 1)));
    let key = |i: usize| &state.cards[i].task.key;
    assert_eq!(
        state.target(key(5), 2, Some(key(1))),
        Some(Change::Drop(Some("ongoing".into()), Some(1.5)))
    );
    assert_eq!(
        state.target(key(5), 2, Some(key(0))),
        Some(Change::Drop(Some("ongoing".into()), Some(0.)))
    );
    assert_eq!(
        state.target(key(0), 2, None),
        Some(Change::Drop(None, Some(3.)))
    );
    assert_eq!(state.target(key(2), 4, None), None);
    assert_eq!(state.target(key(3), 2, None), None);
    assert_eq!(state.target(key(4), 2, None), None);
    assert_eq!(state.target(key(0), 0, None), None);
    assert_eq!(
        state.target(key(0), 4, None),
        Some(Change::Drop(Some("completed".into()), None))
    );
    assert_eq!(state.step(key(1), "up"), Some(Change::Drop(None, Some(0.))));
    assert_eq!(
        state.step(key(0), "down"),
        Some(Change::Drop(None, Some(3.)))
    );
    assert_eq!(state.step(key(0), "up"), None);
    assert_eq!(state.step(key(1), "down"), None);
    assert_eq!(
        state.step(key(1), "right"),
        Some(Change::Drop(Some("blocked".into()), Some(7.)))
    );
    assert_eq!(state.step(key(5), "left"), state.target(key(5), 2, None));
    assert_eq!(state.step(key(2), "right"), None);
    assert_eq!(state.target(key(0), 2, Some(key(1))), None);
    assert_eq!(state.target(key(0), 2, Some(key(5))), None);
    assert_eq!(age(60), "1 minute ago");
    assert_eq!(age(7200), "2 hours ago");
    assert_eq!(age(0), "Just now")
}

// Uses a disposable root account on the pinned container only.
pub(in crate::shell::boards) async fn test_api() -> Api {
    let api = Api::new("http://localhost:3000").unwrap();
    r::post_auth_root_login(&r::PostAuthRootLoginBody {
        root_token: Some(std::env::var("BOARDS_TEST_TOKEN").unwrap()),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    api
}
#[tokio::test]
#[ignore = "requires the isolated pinned server"]
async fn live_board() {
    let api = test_api().await;
    let name = format!("boards-{}", chrono::Utc::now().timestamp_millis());
    let parent = r::post_workspaces(&Default::default())
        .json(&json!({"workspace":{"name":name}}))
        .send(&api)
        .await
        .unwrap()
        .workspace
        .unwrap()
        .id
        .unwrap();
    // Workspace creation and forking share a rate bucket.
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    let fork = r::post_workspaces_id_forks(
        &parent,
        &r::PostWorkspacesIdForksBody {
            name: Some("child".into()),
            ..Default::default()
        },
    )
    .send(&api)
    .await
    .unwrap()
    .workspace
    .unwrap()
    .id
    .unwrap();
    let task = r::post_workspaces_id_tasks(&fork, &Default::default())
        .json(&json!({"task":{"title":"Board check","body":"Check board ownership","assignee":"agent","createdBy":"human","status":"notstarted"}}))
        .send(&api)
        .await
        .unwrap()
        .task
        .unwrap();
    let key = Key {
        space: fork,
        id: task.id.unwrap(),
    };
    let scope = Scope {
        workspace: parent.clone(),
        ..Default::default()
    };
    let (cards, _) = load(&api, &scope, [10; 5]).await.unwrap();
    assert!(cards.iter().any(|c| c.task.key == key));
    change(&api, &key, Change::Drop(Some("ongoing".into()), Some(42.)))
        .await
        .unwrap();
    let (cards, _) = load(&api, &Scope::default(), [10; 5]).await.unwrap();
    assert!(
        cards
            .iter()
            .any(|c| c.task.key == key && c.lane() == 2 && c.order == 42.)
    );
    change(&api, &key, Change::Drop(Some("completed".into()), None))
        .await
        .unwrap();
    change(&api, &key, Change::Move(parent)).await.unwrap();
}
#[tokio::test]
async fn board_drop_keeps_fork_ownership_and_stops_after_a_refusal() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| {
        if req.method=="GET" {
            reply("200 OK",&[],r#"{"tasks":[{"workspaceId":"fork","id":"t","status":"notstarted","title":"Move"}]}"#)
        } else if req.body.windows(7).any(|v|v==b"blocked") {
            reply("403 Forbidden",&[],r#"{"error":{"message":"Denied"}}"#)
        } else {
            reply("200 OK",&[],"{}")
        }
    }).await;
    let api = Api::new(&server.url).unwrap();
    let scope = Scope {
        workspace: "parent".into(),
        ..Default::default()
    };
    let (cards, more) = load(&api, &scope, [0, 10, 0, 0, 0]).await.unwrap();
    assert_eq!(more, [false; 5]);
    let key = &cards[0].task.key;
    assert_eq!(key.space, "fork");
    change(&api, key, Change::Drop(Some("ongoing".into()), Some(42.5)))
        .await
        .unwrap();
    assert!(
        change(&api, key, Change::Drop(Some("blocked".into()), Some(123.)))
            .await
            .is_err()
    );
    let req = server.requests();
    assert_eq!(req.len(), 4);
    assert_eq!(
        req[0].target,
        "/api/v1/workspaces/parent/tasks?withForks=true&status=notstarted&limit=10&offset=0"
    );
    for (idx, route, body) in [
        (1, "status", json!({"status":{"value":"ongoing"}})),
        (2, "order", json!({"order":{"value":42.5}})),
        (3, "status", json!({"status":{"value":"blocked"}})),
    ] {
        assert_eq!(req[idx].method, "PATCH");
        assert_eq!(
            req[idx].target,
            format!("/api/v1/workspaces/fork/tasks/t/{route}")
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&req[idx].body).unwrap(),
            body
        );
    }
}

#[tokio::test]
async fn partial_fork_returns_the_recovery_link_and_stops_at_the_failed_step() {
    use crate::shell::actions::test_server::{TestServer, reply};
    for refuse_move in [true, false] {
        let server = TestServer::start(move |req| {
            if req.target.ends_with("/forks") {
                reply("200 OK", &[], r#"{"workspace":{"id":"new"}}"#)
            } else if !refuse_move && req.method == "PATCH" {
                reply("200 OK", &[], "{}")
            } else {
                reply("403 Forbidden", &[], r#"{"error":{"message":"Denied"}}"#)
            }
        })
        .await;
        let key = Key {
            space: "old".into(),
            id: "task".into(),
        };
        let (tx, rx) = async_channel::unbounded();
        let (fork, result) = start_in_fork(
            Api::new(&server.url).unwrap(),
            key,
            "Branch".into(),
            Default::default(),
            tx,
        )
        .await
        .unwrap();
        assert_eq!(fork, "new");
        assert_eq!(
            result.unwrap_err().0,
            if refuse_move {
                "move the task into the fork"
            } else {
                "start the agent in the fork"
            }
        );
        assert_eq!(rx.recv().await.unwrap(), "Moving…");
        let calls = server.requests();
        assert_eq!(calls.len(), if refuse_move { 2 } else { 3 });
        assert!(calls[0].target.ends_with("/old/forks"));
        assert!(calls[1].target.ends_with("/old/tasks/task/workspace"));
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&calls[1].body).unwrap()["workspace"]["value"],
            "new"
        );
        if !refuse_move {
            assert_eq!(rx.recv().await.unwrap(), "Starting…");
            assert!(calls[2].target.ends_with("/new/agent"));
        }
        assert!(rx.try_recv().is_err());
    }
}
