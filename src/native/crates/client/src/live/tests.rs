// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use serde_json::json;

#[test]
fn previous_stamp_keeps_ties_and_sorts_fractional_seconds_before_the_next_second() {
    let messages = ["03Z", "01Z", "03.1Z", "02Z", "03.1Z"].map(|time| Message {
        created_at: Some(time.into()),
        ..Default::default()
    });
    assert_eq!(previous_stamp(&[]), None);
    assert_eq!(previous_stamp(&messages[..1]), None);
    assert_eq!(previous_stamp(&messages[..2]), Some("01"));
    assert_eq!(previous_stamp(&messages[..4]), Some("03"));
    assert_eq!(previous_stamp(&messages), Some("03.1"));
}

#[test]
fn draft_offsets_count_utf8_bytes_and_turns_are_isolated() {
    let mut t = Thread::default();
    t.draft_frame(&json!({"turn":4,"full":true,"text":"🟢"}), 1);
    for (turn, offset) in [(4, 1), (3, 4), (4, 4), (4, 4)] {
        t.draft_frame(&json!({"turn":turn,"offset":offset,"text":"!"}), 2);
    }
    t.draft_frame(&json!({"turn":3,"offset":5,"text":"late"}), 3);
    assert_eq!(t.draft.as_ref().unwrap().text.as_deref(), Some("🟢!"));
    t.draft_frame(&json!({"turn":5,"full":true,"text":"ok"}), 4);
    t.draft_frame(&json!({"done":true}), 5);
    assert!(t.draft.is_none());
}
#[test]
fn ignore_stream_ping_only() {
    assert!(super::decode_event(" {} ").unwrap().is_none());
    assert!(super::decode_event(r#"{"other":1}"#).is_err());
    assert_eq!(
        super::decode_event(r#"{"type":"message.created"}"#)
            .unwrap()
            .unwrap()
            .kind,
        "message.created"
    );
}

fn event(kind: &str, payload: Value) -> Event {
    Event {
        kind: kind.into(),
        payload,
        team: None,
        sequence: None,
    }
}
#[test]
fn presence_and_agent_choices_survive_inflight_snapshot_only() {
    let mut s = Store::default();
    let w = Workspace {
        id: Some("w".into()),
        ..Default::default()
    };
    s.reconcile(0, vec![w.clone()], vec![]);
    for (kind, p) in [
        (
            "agent.connected",
            json!({"workspaceId":"w","connected":true,"agentClient":{"name":"codex"}}),
        ),
        ("agent.asking", json!({"workspaceId":"w","asking":true})),
        (
            "agent.models",
            json!({"workspaceId":"w","currentModel":"m","agents":[{"agent":"new"}]}),
        ),
        (
            "agent.mode",
            json!({"workspaceId":"w","currentMode":"ask","modes":[{"id":"ask"},{"id":"plan"}]}),
        ),
        (
            "agent.effort",
            json!({"workspaceId":"w","currentEffort":"high"}),
        ),
        (
            "agent.commands",
            json!({"workspaceId":"w","commands":["help"]}),
        ),
    ] {
        assert!(!s.event(&event(kind, p)).unwrap());
    }
    s.reconcile(0, vec![w.clone()], vec![]);
    let row = &s.state.workspaces["w"];
    assert_eq!(row.agent_connected, Some(true));
    assert_eq!(row.agent_asking, Some(true));
    assert_eq!(
        row.agent_models.as_ref().unwrap().current_model.as_deref(),
        Some("m")
    );
    assert_eq!(
        row.agent_effort.as_ref().unwrap().current_effort.as_deref(),
        Some("high")
    );
    assert_eq!(row.additional["agents"][0]["agent"], "new");
    assert_eq!(row.additional["agentMode"]["currentMode"], "ask");
    assert_eq!(row.additional["agentMode"]["modes"][1]["id"], "plan");
    s.event(&event(
        "agent.connected",
        json!({"workspaceId":"w","connected":false}),
    ))
    .unwrap();
    assert_eq!(s.state.workspaces["w"].agent_asking, Some(false));
    assert!(!s.state.workspaces["w"].additional.contains_key("agentMode"));
    assert_eq!(
        s.state.workspaces["w"].additional["agentClient"]["name"],
        "codex"
    );
    assert!(
        !s.state.workspaces["w"]
            .additional
            .contains_key("agentCommands")
    );
    s.reconcile(s.revision, vec![w], vec![]);
    assert_eq!(s.state.workspaces["w"].agent_connected, None);
}
#[test]
fn burst_preserves_history_and_old_snapshots() {
    let mut store = Store::default();
    let messages: Vec<_> = (0..5000)
        .map(|n| json!({"id":n.to_string(),"sender":"agent","text":"history"}))
        .collect();
    store
        .event(&event(
            "task.created",
            json!({"id":"t","messages":messages}),
        ))
        .unwrap();
    let before = store.state.clone();
    store
        .event(&event(
            "task.updated",
            json!({"id":"t","messages":messages}),
        ))
        .unwrap();
    for n in 0..1000 {
        store
            .event(&event(
                "toolCall.updated",
                json!({"toolCall":{"taskId":"t","id":n.to_string()}}),
            ))
            .unwrap();
    }
    let t = &store.state.tasks["t"];
    assert_eq!(t.calls.len(), 1000);
    assert_eq!(t.message_order.len(), 5000);
    assert_eq!(before.tasks["t"].calls.len(), 0);
    assert!(Arc::ptr_eq(
        &before.tasks["t"].messages["2"],
        &t.messages["2"]
    ));
}
#[test]
fn duplicates_gaps_delivery_and_late_answers() {
    let mut s = Store::default();
    let mut e = event(
        "task.created",
        json!({"id":"t","updatedAt":"2","title":"new"}),
    );
    e.sequence = Some(1);
    assert!(!s.event(&e).unwrap());
    s.event(&event(
        "messages.given",
        json!({"taskId":"t","messageIds":["m"]}),
    ))
    .unwrap();
    let mut reply = event(
        "reply.received",
        json!({"id":"t","updatedAt":"3","messages":[{"id":"m","waitsForAgent":true,"sender":"agent"},{"id":"b","waitsForAgent":true}]}),
    );
    reply.sequence = Some(3);
    assert!(s.event(&reply).unwrap());
    assert!(!s.event(&reply).unwrap());
    reply.sequence = None;
    s.event(&reply).unwrap();
    let t = &s.state.tasks["t"];
    assert_eq!((t.unread, t.queued), (1, 1));
    assert_eq!(t.messages["m"].waits_for_agent, Some(false));
    let before = s.state.clone();
    s.event(&event(
        "messages.given",
        json!({"taskId":"t","messageIds":["b","b"]}),
    ))
    .unwrap();
    let current = &s.state.tasks["t"];
    assert_eq!(current.queued, 0);
    assert_eq!(current.messages["b"].not_delivered, Some(false));
    assert_eq!(before.tasks["t"].messages["b"].waits_for_agent, Some(true));
    assert_eq!(before.tasks["t"].message_order, current.message_order);
    let rev = s.revision;
    s.event(&event("task.deleted", json!({"id":"t"}))).unwrap();
    s.reconcile(rev, vec![], vec![Task::deserialize(&e.payload).unwrap()]);
    assert!(s.state.tasks.is_empty());
}
#[test]
fn history_read_after_the_list_is_not_unread() {
    let message = |id: &str, at: &str| json!({"id":id,"sender":"agent","createdAt":at});
    let old = message("a", "2026-01-01T00:00:00.5Z");
    let last = message("b", "2026-01-01T00:00:00.50001Z");
    let next = message("c", "2026-01-01T00:00:01Z");
    let mut s = Store::default();
    let listed = Task::deserialize(json!({"id":"t","messages":[last]})).unwrap();
    s.reconcile(0, vec![], vec![listed]);
    s.event(&event(
        "task.updated",
        json!({"id":"t","messages":[old,last]}),
    ))
    .unwrap();
    assert_eq!(s.state.tasks["t"].unread, 0);
    s.event(&event(
        "reply.received",
        json!({"id":"t","messages":[old,last,next]}),
    ))
    .unwrap();
    assert_eq!(s.state.tasks["t"].unread, 1);
    // Oldest first, though the server trims trailing zeros off a time.
    let order: Vec<_> = s.state.tasks["t"]
        .message_order
        .keys()
        .map(|k| &*k.1)
        .collect();
    assert_eq!(order, ["a", "b", "c"]);
    // A message or a tool call sent again replaces itself in the order.
    let call = json!({"id":"k","createdAt":"2026-01-01T00:00:00Z"});
    for _ in 0..2 {
        s.event(&event(
            "task.updated",
            json!({"id":"t","messages":[next],"toolCalls":[call]}),
        ))
        .unwrap();
    }
    assert_eq!(s.state.tasks["t"].message_order.len(), 3);
    assert_eq!(s.state.tasks["t"].call_order.len(), 1);
    // One reply to a task not held is one unread, not its whole history.
    s.event(&event(
        "reply.received",
        json!({"id":"u","messages":[old,last]}),
    ))
    .unwrap();
    assert_eq!(s.state.tasks["u"].unread, 1);
}
#[tokio::test]
async fn five_thousand_tasks_then_an_empty_list_and_a_refusal() {
    use crate::test_server::{TestServer, reply};
    let server=TestServer::start(|r|{
        if r.target.contains("status=cron") {return reply("403 Forbidden",&[],r#"{"error":{"message":"Read only"}}"#)}
        let offset:usize=r.target.split("offset=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap();
        let mut rows=Vec::new();
        if r.target.contains("status=notstarted") {
            for i in offset..(offset+50).min(5000) {
                rows.push(json!({"id":format!("r{i}"),"workspaceId":"w","status":"notstarted","title":format!("Row {i}")}));
            }
        }
        reply("200 OK",&[],&json!({"tasks":rows}).to_string())
    }).await;
    let api = Api::new(&server.url).unwrap();
    let all = window(&api, "notstarted".into(), 5050).await.unwrap();
    assert_eq!(all.tasks.len(), 5000);
    assert!(
        all.tasks
            .iter()
            .enumerate()
            .all(|(i, t)| t.id.as_ref() == Some(&format!("r{i}")))
    );
    assert_eq!(server.requests().len(), 101);
    let mut store = Store::default();
    store.refresh(0, vec![all]);
    assert_eq!(store.state.tasks.len(), 5000);
    assert_eq!(store.state.pages["notstarted"], None);
    assert_eq!(store.state.page_order["notstarted"]["r4999"], 4999);
    assert_eq!(store.state.page_order["notstarted"]["r0"], 0);
    assert!(matches!(
        window(&api, "scheduled".into(), 50).await,
        Err(Error::Http(403, _))
    ));
    let empty = window(&api, "completed".into(), 50).await.unwrap();
    assert!(empty.tasks.is_empty());
    store.refresh(0, vec![empty]);
    assert!(store.state.tasks.is_empty());
}

#[tokio::test]
async fn a_failed_sync_is_retried_soon() {
    use crate::test_server::{TestServer, reply};
    let failed = std::sync::atomic::AtomicBool::new(false);
    let server = TestServer::start(move |r| match r.target.as_str() {
        "/api/v1/events/stream" => vec![
            crate::test_server::send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"),
            crate::test_server::Step::Wait(30_000),
        ],
        "/api/v1/workspaces" if !failed.swap(true, std::sync::atomic::Ordering::SeqCst) => {
            reply("500 Internal Server Error", &[], "")
        }
        "/api/v1/workspaces" => reply(
            "200 OK",
            &[],
            r#"{"hasArchived":true,"workspaces":[{"id":"w"}]}"#,
        ),
        _ => reply("200 OK", &[], r#"{"tasks":[]}"#),
    })
    .await;
    let live = Live::start(Api::new(&server.url).unwrap()).unwrap();
    let mut frames = live.subscribe();
    timeout(Duration::from_secs(8), async {
        loop {
            let frame = frames.recv().await.unwrap();
            if frame.state.workspaces.contains_key("w") {
                assert!(frame.state.has_archived);
                break;
            }
        }
    })
    .await
    .unwrap();
}
#[tokio::test]
async fn a_reconnect_drops_what_left_the_loaded_pages() {
    use crate::test_server::{Step, TestServer, reply, send};
    use std::sync::atomic::{AtomicBool, Ordering};
    let changed = std::sync::Arc::new(AtomicBool::new(false));
    let (server_changed, dropped) = (changed.clone(), AtomicBool::new(false));
    let server = TestServer::start(move |r| {
        let (path, query) = r.target.split_once('?').unwrap_or((&r.target, ""));
        let number = |name: &str| {
            query
                .split('&')
                .find_map(|v| {
                    v.strip_prefix(name)?
                        .strip_prefix('=')?
                        .parse::<usize>()
                        .ok()
                })
                .unwrap_or_default()
        };
        match path {
            // The first stream ends once the server's list has changed.
            "/api/v1/events/stream" => {
                let mut steps = vec![send(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n",
                )];
                if dropped.swap(true, Ordering::SeqCst) {
                    steps.push(Step::Wait(30_000));
                } else {
                    steps.push(Step::Wait(1_500));
                }
                steps
            }
            "/api/v1/workspaces" => reply("200 OK", &[], r#"{"workspaces":[{"id":"w"}]}"#),
            "/api/v1/tasks" => {
                // Three of the first twenty were finished elsewhere.
                let gone = if server_changed.load(Ordering::SeqCst) {
                    &[0, 1, 12][..]
                } else {
                    &[]
                };
                let tasks: Vec<Value> = (0..30)
                    .filter(|i| !gone.contains(i))
                    .skip(number("offset"))
                    .take(number("limit"))
                    .map(|i| json!({"id":format!("t{i}"),"workspaceId":"w"}))
                    .collect();
                reply("200 OK", &[], &json!({"tasks":tasks}).to_string())
            }
            _ => reply("404 Not Found", &[], ""),
        }
    })
    .await;
    let live = Live::paged(Api::new(&server.url).unwrap()).unwrap();
    let mut frames = live.subscribe();
    let ids = |range: &mut dyn Iterator<Item = usize>| -> HashSet<String> {
        range.map(|i| format!("t{i}")).collect()
    };
    timeout(Duration::from_secs(12), async {
        let (mut asked, mut opened) = (false, false);
        loop {
            let frame = frames.recv().await.unwrap();
            let have: HashSet<String> = frame.state.tasks.keys().cloned().collect();
            if !asked && have == ids(&mut (0..10)) {
                asked = true;
                // The server loses three tasks before the next page is read.
                changed.store(true, Ordering::SeqCst);
                live.page("active".into(), 10);
            } else if !opened && have == ids(&mut (0..23).filter(|i| ![0, 1, 12].contains(i))) {
                assert_eq!(frame.state.pages["active"], Some(20));
                // Its own read answers 404: it was deleted.
                opened = true;
                live.open_task("w", "t5");
            } else if opened && !have.contains("t5") {
                assert!(frame.state.changed.contains("t5"));
                break;
            }
        }
    })
    .await
    .unwrap();
}
#[test]
fn plan_stream_wins_over_history_and_out_of_order_reads() {
    let mut s = Store::default();
    s.opened.insert("t".into(), "w".into());
    s.plan_reads.insert("t".into(), 1);
    let change = |id: &str, day: u8| {
        event(
            "taskPlan.updated",
            json!({"taskId":id,"plan":{"content":"one","updatedAt":format!("2026-01-{day:02}T00:00:00Z")}}),
        )
    };
    s.event(&change("other", 3)).unwrap();
    assert!(s.state.tasks.is_empty());
    s.event(&change("t", 2)).unwrap();
    let current = s.state.tasks["t"].plan.clone();
    assert_eq!(current.as_ref().unwrap().content.as_deref(), Some("one"));
    s.plan("t", Some(1), None);
    s.event(&change("t", 1)).unwrap();
    assert_eq!(s.state.tasks["t"].plan, current);
    s.plan_reads.insert("t".into(), 3);
    s.event(&event(
        "taskPlan.updated",
        json!({"taskId":"t","plan":null}),
    ))
    .unwrap();
    s.plan("t", Some(3), current.clone());
    assert!(s.state.tasks["t"].plan.is_none());
    s.plan_reads.insert("t".into(), 4);
    s.plan("t", Some(4), current.clone());
    assert_eq!(s.state.tasks["t"].plan, current);
    assert!(!s.touched.contains_key("t"));
    s.plan_reads.insert("t".into(), 5);
    s.remove("t");
    s.plan("t", Some(5), current);
    s.plan("t", None, None);
    assert!(s.state.tasks.is_empty());
}
#[test]
fn late_history_keeps_live_tool_output_and_cannot_resurrect_a_deleted_task() {
    let mut s = Store {
        revision: 1,
        ..Default::default()
    };
    s.reads.insert("t".into(), 1);
    s.event(&event(
        "toolCall.updated",
        json!({"toolCall":{"id":"c","taskId":"t","output":"done"}}),
    ))
    .unwrap();
    let response=Task::deserialize(json!({"id":"t","title":"original","messages":[{"id":"a"}],"toolCalls":[{"id":"c","output":"pending"}]})).unwrap();
    s.answer("t", 1, response.clone());
    assert_eq!(
        s.state.tasks["t"].calls["c"].output.as_deref(),
        Some("done")
    );
    assert_eq!(s.state.tasks["t"].messages.len(), 1);
    s.reads.insert("t".into(), 3);
    s.event(&event("task.deleted", json!({"id":"t"}))).unwrap();
    s.answer("t", 3, response);
    assert!(s.state.tasks.is_empty());
}
#[tokio::test]
async fn stream_reconnects_without_losing_a_burst() {
    use crate::test_server::{TestServer, reply};
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/events/stream" => reply(
            "200 OK",
            &["Content-Type: text/event-stream"],
            &"data: {\"type\":\"tick\",\"payload\":\"é\"}\r\n\r\n".repeat(200),
        ),
        "/api/v1/workspaces" => reply("200 OK", &[], r#"{"workspaces":[]}"#),
        _ => reply("200 OK", &[], r#"{"tasks":[]}"#),
    })
    .await;
    let live = Live::start(Api::new(&server.url).unwrap()).unwrap();
    let mut frames = live.subscribe();
    timeout(Duration::from_secs(6), async {
        let mut seen = 0;
        while seen < 400 {
            let f = frames.recv().await.unwrap();
            assert!(f.errors.iter().all(|e| matches!(e, Error::Network(_))));
            seen += f.events.len();
        }
        assert_eq!(seen, 400);
    })
    .await
    .unwrap();
}

#[test]
fn filtered_pages_are_partial_and_keep_concurrent_changes() {
    for (filter, value) in [
        ("completed", "completed,rejected"),
        ("ongoing", "ongoing,blocked"),
        ("pending", "pending_approval"),
        ("scheduled", "cron"),
        ("notstarted", "notstarted"),
        ("active", "ongoing,blocked,notstarted,cron"),
    ] {
        assert_eq!(page_filter(filter).1, value);
    }
    let mut store = Store {
        revision: 2,
        ..Default::default()
    };
    store.thread("a").task.title = Some("live".into());
    store.thread("b");
    store.merge_page(
        1,
        vec![
            Task {
                id: Some("a".into()),
                ..Default::default()
            },
            Task {
                id: Some("c".into()),
                ..Default::default()
            },
        ],
    );
    assert_eq!(store.state.tasks.len(), 3);
    assert_eq!(store.state.tasks["a"].task.title.as_deref(), Some("live"));
}

#[test]
fn only_current_detail_reads_reach_the_next_frame() {
    let mut store = Store::default();
    store.reads.insert("t".into(), 2);
    store.apply_detail("t", 1, Err(Error::Timeout)).unwrap();
    assert!(store.state.detail_reads.is_empty());
    assert!(matches!(
        store.apply_detail("t", 2, Ok(Box::default())),
        Err(Error::Invalid("missing task"))
    ));
    let frame = store.frame(vec![], vec![]);
    assert_eq!(frame.state.detail_reads["t"], DetailRead::Gone);
    assert!(store.state.detail_reads.is_empty());

    store.thread("t");
    store.opened.insert("t".into(), "w".into());
    store.reads.insert("t".into(), 3);
    assert_eq!(
        store
            .apply_detail("t", 3, Err(Error::Http(404, Value::Null)))
            .unwrap()
            .as_deref(),
        Some("w")
    );
    assert!(!store.opened.contains_key("t"));
    assert!(!store.state.tasks.contains_key("t"));
    assert_eq!(store.state.detail_reads["t"], DetailRead::Gone);
}

#[tokio::test]
async fn database_outage_retries_the_open_task_until_recovery() {
    use crate::test_server::{Step, TestServer, reply, send};
    let failed = std::sync::atomic::AtomicBool::new(false);
    let server = TestServer::start(move |r| match r.target.as_str() {
        "/api/v1/events/stream" => vec![
            send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"),
            Step::Wait(30_000),
        ],
        "/api/v1/workspaces" => reply("200 OK", &[], r#"{"workspaces":[{"id":"w"}]}"#),
        "/api/v1/workspaces/w/tasks/t"
            if !failed.swap(true, std::sync::atomic::Ordering::SeqCst) =>
        {
            reply(
                "503 Service Unavailable",
                &["X-AgentRQ-Reason: databaseAway"],
                "",
            )
        }
        "/api/v1/workspaces/w/tasks/t" => {
            reply("200 OK", &[], r#"{"task":{"id":"t","workspaceId":"w"}}"#)
        }
        _ => reply("200 OK", &[], r#"{"tasks":[]}"#),
    })
    .await;
    let live = Live::start(Api::new(&server.url).unwrap()).unwrap();
    let mut frames = live.subscribe();
    timeout(Duration::from_secs(8), async {
        while !frames
            .recv()
            .await
            .unwrap()
            .state
            .workspaces
            .contains_key("w")
        {}
        live.open_task("w", "t");
        for expected in [DetailRead::DatabaseAway, DetailRead::Loaded] {
            loop {
                let frame = frames.recv().await.unwrap();
                if let Some(read) = frame.state.detail_reads.get("t") {
                    assert_eq!(*read, expected);
                    break;
                }
            }
        }
    })
    .await
    .unwrap();
}

#[test]
fn task_run_fields_follow_live_replacements() {
    let mut s = Store::default();
    let listed = Task::deserialize(json!({"id":"t","agent":"runner"})).unwrap();
    s.reconcile(0, vec![], vec![listed]);
    assert_eq!(s.state.tasks["t"].task.agent_model, None);
    for kind in ["task.updated", "status.updated", "reply.received"] {
        s.event(&event(
            kind,
            json!({"id":"t","agent":"runner","agentModel":kind,"agentEffort":"High"}),
        ))
        .unwrap();
        let task = &s.state.tasks["t"].task;
        assert_eq!(task.agent_model.as_deref(), Some(kind));
        assert_eq!(task.agent_effort.as_deref(), Some("High"));
    }
    s.event(&event("task.updated", json!({"id":"t"}))).unwrap();
    let task = &s.state.tasks["t"].task;
    assert!(task.agent.is_none() && task.agent_model.is_none() && task.agent_effort.is_none());
}

#[test]
fn a_late_delete_does_not_cancel_the_new_detail_read_even_before_creation() {
    for created in [false, true] {
        let mut s = Store::default();
        s.event(&event(
            "task.created",
            json!({"id":"t","workspaceId":"old"}),
        ))
        .unwrap();
        s.opened.insert("t".into(), "fork".into());
        s.reads.insert("t".into(), 7);
        if created {
            s.event(&event(
                "task.created",
                json!({"id":"t","workspaceId":"fork"}),
            ))
            .unwrap();
        }
        s.event(&event(
            "task.deleted",
            json!({"id":"t","workspaceId":"old"}),
        ))
        .unwrap();
        assert_eq!(s.opened["t"], "fork");
        assert_eq!(s.reads["t"], 7);
        s.event(&event(
            "task.created",
            json!({"id":"t","workspaceId":"next"}),
        ))
        .unwrap();
        assert!(!s.reads.contains_key("t"));
        s.apply_detail("t", 7, Err(Error::Http(404, Value::Null)))
            .unwrap();
        assert_eq!(
            s.state.tasks["t"].task.workspace_id.as_deref(),
            Some("next")
        );
    }
}

#[tokio::test]
async fn a_deleted_task_in_a_large_account_is_gone_before_the_bounded_search_finishes() {
    use crate::test_server::{Step, TestServer, reply, send};
    let server = TestServer::start(|r| match r.target.split('?').next().unwrap() {
        "/api/v1/events/stream" => vec![
            send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"),
            Step::Wait(30_000),
        ],
        "/api/v1/workspaces" => reply("200 OK", &[], r#"{"workspaces":[{"id":"w"}]}"#),
        "/api/v1/tasks" if r.target.contains("limit=50") => {
            let offset = r
                .target
                .split("offset=")
                .nth(1)
                .and_then(|s| s.split('&').next()?.parse().ok())
                .unwrap_or(0);
            let tasks: Vec<_> = (0..5000)
                .skip(offset)
                .take(50)
                .map(|i| json!({"id":format!("other{i}")}))
                .collect();
            let mut answer = reply("200 OK", &[], &json!({"tasks":tasks}).to_string());
            if r.target.contains("ongoing") {
                answer.insert(0, Step::Wait(300));
            }
            answer
        }
        "/api/v1/tasks" => reply(
            "200 OK",
            &[],
            r#"{"tasks":[{"id":"known","workspaceId":"fork"}]}"#,
        ),
        _ => reply("404 Not Found", &[], "{}"),
    })
    .await;
    let searches = || {
        server
            .requests()
            .iter()
            .filter(|r| r.target.contains("limit=50"))
            .count()
    };
    let live = Live::paged(Api::new(&server.url).unwrap()).unwrap();
    let mut frames = live.subscribe();
    timeout(Duration::from_secs(8), async {
        while !frames
            .recv()
            .await
            .unwrap()
            .state
            .tasks
            .contains_key("known")
        {}
        live.open_task("w", "known");
        loop {
            let frame = frames.recv().await.unwrap();
            if let Some(read) = frame.state.detail_reads.get("known") {
                assert_eq!(*read, DetailRead::Moved("fork".into()));
                assert!(frame.state.tasks.contains_key("known"));
                assert_eq!(searches(), 0);
                break;
            }
        }
        for visit in 0..3 {
            live.open_task("w", "deleted");
            loop {
                let frame = frames.recv().await.unwrap();
                if let Some(read) = frame.state.detail_reads.get("deleted") {
                    assert_eq!(read, &DetailRead::Gone);
                    break;
                }
            }
            if visit == 0 {
                assert!(searches() < 2);
                while searches() < 2 {
                    sleep(Duration::from_millis(10)).await;
                }
            }
            sleep(Duration::from_millis(100)).await;
            live.reload();
            while !frames.recv().await.unwrap().state.changed.contains("known") {}
            assert_eq!(searches(), 2);
            // Only explicit visits read the deleted task or its plan.
            let requests = server.requests();
            for suffix in ["deleted", "deleted/plan"] {
                assert_eq!(
                    requests
                        .iter()
                        .filter(|r| r.target.ends_with(suffix))
                        .count(),
                    visit + 1
                );
            }
        }
    })
    .await
    .unwrap();
}
