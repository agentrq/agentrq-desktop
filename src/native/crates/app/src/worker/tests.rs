// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The worker's loop against a scripted server, without the window.
use super::*;
use crate::shell::actions::test_server::{Step, TestServer, reply};
use std::time::Duration;

struct Folder(std::path::PathBuf);
impl Folder {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("worker-{}", getrandom::u64().unwrap())))
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        let _ = std::fs::remove_file(&self.0);
    }
}
fn config() -> Vec<Step> {
    reply("200 OK", &[], r#"{"rootLoginEnabled":true}"#)
}
async fn on(server: &TestServer, folder: &Folder) -> Profiles {
    let mut profiles = Profiles::open(folder.0.clone()).unwrap();
    profiles.choose(&server.url).await.unwrap();
    profiles
}
fn key() -> Key {
    Key::from_path("/tasks/active/w/t").unwrap()
}
async fn soon<T>(what: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(10), what)
        .await
        .expect("the worker stopped answering")
}

#[tokio::test]
async fn a_start_without_the_server_asks_again() {
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/auth/user" => reply("502 Bad Gateway", &[], ""),
        _ => config(),
    })
    .await;
    let folder = Folder::new();
    let profiles = on(&server, &folder).await;
    let (tx, rx) = async_channel::unbounded();
    let (out, _updates) = async_channel::unbounded();
    let asked = async {
        while server.requests().len() < 4 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        drop(tx);
    };
    let (result, ()) = soon(async { tokio::join!(run(profiles, rx, out, None), asked) }).await;
    result.unwrap();
}

#[tokio::test]
async fn a_profile_that_cannot_be_saved_does_not_end_the_worker() {
    let folder = Folder::new();
    let profiles = Profiles::open(folder.0.clone()).unwrap();
    // Nothing can be written below a file.
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::write(&folder.0, "").unwrap();
    let (tx, rx) = async_channel::unbounded();
    let (out, updates) = async_channel::unbounded();
    for _ in 0..2 {
        tx.try_send(Command::Add).unwrap();
    }
    drop(tx);
    soon(run(profiles, rx, out, None)).await.unwrap();
    let mut told = 0;
    while let Ok(update) = updates.try_recv() {
        told += usize::from(matches!(update, Update::Failed(None, _)));
    }
    assert_eq!(told, 2);
}

/// Run a signed-in worker with these commands, until `done` has its updates.
async fn signed_in(
    server: &TestServer,
    commands: Vec<Command>,
    mut done: impl FnMut(Update) -> bool,
) -> Option<Command> {
    let folder = Folder::new();
    let mut profiles = on(server, &folder).await;
    let session = profiles.active().unwrap();
    let (tx, rx) = async_channel::unbounded();
    let (out, updates) = async_channel::unbounded();
    for command in commands {
        tx.try_send(command).unwrap();
    }
    let watch = async {
        while let Ok(update) = updates.recv().await {
            if done(update) {
                break;
            }
        }
        tx.close();
    };
    let work = online(
        &mut profiles,
        &session,
        &rx,
        &out,
        None,
        None,
        Index::default(),
        false,
        false,
    );
    let work = async {
        let end = work.await.unwrap();
        out.close();
        end
    };
    soon(async { tokio::join!(work, watch) }).await.0
}
fn slow(request: &crate::shell::actions::test_server::Seen) -> Vec<Step> {
    let mut answer = config();
    if request.target.contains("/attachments/") || request.target.ends_with("/respond") {
        answer.insert(0, Step::Wait(700));
    }
    answer
}

#[tokio::test]
async fn a_transfer_does_not_hold_up_the_rest() {
    let server = TestServer::start(slow).await;
    let file = Attachment {
        id: "a".into(),
        filename: "note.txt".into(),
        ..Default::default()
    };
    let commands = vec![
        Command::File(key(), 1, file),
        Command::Queued(key(), "Hello".into(), vec![], "k".into()),
        Command::Machines,
    ];
    let mut order = vec![];
    signed_in(&server, commands, |update| {
        match update {
            Update::Machines(_) => order.push("machines"),
            Update::Preview(_, 1, _) => order.push("file"),
            Update::QueueResult(_, None) => order.push("message"),
            _ => {}
        }
        order.len() == 3
    })
    .await;
    assert_eq!(order[0], "machines");
}

#[tokio::test]
async fn nothing_overtakes_a_message_on_its_way() {
    let server = TestServer::start(slow).await;
    let commands = vec![
        Command::Queued(key(), "Hello".into(), vec![], "k".into()),
        Command::Status(key(), "completed".into()),
        Command::Queued(key(), "Bye".into(), vec![], "l".into()),
        Command::Logout,
    ];
    let mut sent = 0;
    let end = signed_in(&server, commands, |update| {
        sent += usize::from(matches!(update, Update::QueueResult(_, None)));
        false
    })
    .await;
    assert!(matches!(end, Some(Command::Logout)));
    assert_eq!(sent, 2);
    let requests = server.requests();
    let at = |end: &str| {
        requests
            .iter()
            .position(|r| r.target.ends_with(end))
            .unwrap()
    };
    assert!(at("/respond") < at("/status"));
}
