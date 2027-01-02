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
    drive(server, commands, |u, _| done(u)).await
}

async fn drive(
    server: &TestServer,
    commands: Vec<Command>,
    done: impl FnMut(Update, &Sender<Command>) -> bool,
) -> Option<Command> {
    drive_with_settings(server, commands, None, done).await
}

async fn drive_with_settings(
    server: &TestServer,
    commands: Vec<Command>,
    local: Option<client::local::Local>,
    mut done: impl FnMut(Update, &Sender<Command>) -> bool,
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
            if done(update, &tx) {
                break;
            }
        }
        tx.close();
    };
    let mut reads = ProfileReads::default();
    let work = online(
        &mut profiles,
        &mut reads,
        &session,
        &rx,
        &out,
        None,
        local,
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
async fn archived_writes_show_the_reason_and_hold_the_reply() {
    const WHY: &str = "workspace is archived and read-only";
    let server = TestServer::start(|r| {
        if ["/respond", "/status", "/permission"]
            .iter()
            .any(|path| r.target.ends_with(path))
        {
            reply(
                "409 Conflict",
                &[],
                &serde_json::json!({"error":{"code":409,"message":WHY}}).to_string(),
            )
        } else {
            config()
        }
    })
    .await;
    let mut reasons = vec![];
    signed_in(
        &server,
        vec![
            Command::Queued(key(), "Hello".into(), vec![], "k".into()),
            Command::Status(key(), "completed".into()),
            Command::Permission(key(), "message".into(), "request".into(), true),
            Command::Logout,
        ],
        |update| {
            match update {
                Update::QueueRefused(_, why) => reasons.push(("reply", why)),
                Update::Failed(None, why) => reasons.push(("task", why)),
                _ => {}
            }
            false
        },
    )
    .await;
    assert_eq!(
        reasons,
        [
            ("reply", WHY.into()),
            ("task", WHY.into()),
            ("task", WHY.into())
        ]
    );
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

/// The window's side of the worker: it holds the drafts, and writes one more
/// as it is told that the session is over.
struct Screen {
    updates: Receiver<Update>,
    commands: Sender<Command>,
    drafts: Option<crate::drafts::Drafts>,
    notices: Vec<String>,
}
impl Screen {
    async fn until(&mut self, done: impl Fn(&Update) -> bool) {
        loop {
            let update = soon(self.updates.recv()).await.unwrap();
            let found = done(&update);
            match update {
                Update::Signed(_, _, _, _, drafts, ..) => self.drafts = Some(drafts),
                Update::SignedOut(_) => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    if let Some(drafts) = self.drafts.take() {
                        drafts.write(&key(), "secret, typed last");
                    }
                }
                Update::Notice(text) => self.notices.push(text),
                _ => {}
            }
            if found {
                break;
            }
        }
    }
    async fn sign_in(&mut self, url: &str, who: &str) {
        let login = Command::Login(url.into(), who.into());
        self.commands.try_send(login).unwrap();
        self.until(|u| matches!(u, Update::Signed(..))).await;
    }
    fn work(&self) {
        let drafts = self.drafts.as_ref().unwrap();
        drafts.write(&key(), "secret draft");
        drafts.write_queue(
            &key(),
            vec![crate::drafts::Saved {
                key: "k".into(),
                text: "secret message".into(),
                files: vec![],
                held: true,
            }],
        );
        self.commands.try_send(Command::ShowTools(false)).unwrap();
    }
    async fn ended(&mut self) {
        self.until(|u| matches!(u, Update::Released(_))).await;
        // The sign-in page is up again once the worker has done the rest.
        self.until(|u| matches!(u, Update::CanCancel(_))).await;
    }
}
fn kept(folder: &std::path::Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().unwrap().is_dir() {
            text += &kept(&entry.path());
        } else {
            text += &String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap());
        }
    }
    text
}

#[tokio::test]
async fn each_way_a_session_ends_keeps_or_deletes_what_is_on_disk() {
    use std::sync::Mutex;
    let person = Arc::new(Mutex::new(None::<String>));
    let down = Arc::new(Mutex::new(false));
    let (here, off) = (person.clone(), down.clone());
    let server = TestServer::start(move |r| {
        let mut here = here.lock().unwrap();
        match (r.target.as_str(), here.clone()) {
            ("/api/v1/auth/config", _) => config(),
            ("/api/v1/auth/root/login", _) => {
                let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
                *here = body["rootToken"].as_str().map(str::to_owned);
                config()
            }
            ("/api/v1/auth/logout", _) if *off.lock().unwrap() => reply("502 Bad Gateway", &[], ""),
            ("/api/v1/auth/logout", _) => {
                *here = None;
                reply("204 No Content", &[], "")
            }
            (_, None) => reply("401 Unauthorized", &[], ""),
            ("/api/v1/auth/user", Some(id)) => reply("200 OK", &[], &format!(r#"{{"id":"{id}"}}"#)),
            _ => reply("200 OK", &[], "{}"),
        }
    })
    .await;
    let folder = Folder::new();
    let mut profiles = on(&server, &folder).await;
    let mine = profiles.active().unwrap().id;
    let [drafts, pages] =
        ["", client::local::PAGES].map(|at| folder.0.join(at).join("local").join(&mine));
    // Another profile of the same person's, on the same server.
    let mut other = client::local::Local::open(&folder.0, "other", &server.url, "ada", "").unwrap();
    other.settings.drafts.insert("w:t".into(), "other".into());
    other.save().unwrap();
    let (commands, rx) = async_channel::unbounded();
    let (out, updates) = async_channel::bounded(16);
    let mut screen = Screen {
        updates,
        commands: commands.clone(),
        drafts: None,
        notices: vec![],
    };
    let url = server.url.clone();
    let story = async move {
        // The server ends the session: only cached pages go.
        screen.sign_in(&url, "ada").await;
        screen.work();
        screen.until(|u| matches!(u, Update::Board(_))).await;
        let (tx, saved) = async_channel::bounded(1);
        let page = serde_json::json!({"workspaceId":"w","time":chrono::Utc::now().timestamp(),"title":"cached title"});
        commands
            .try_send(Command::SaveDevice(
                serde_json::json!({"task:t":page.to_string()}),
                tx,
            ))
            .unwrap();
        saved.recv().await.unwrap().unwrap();
        assert!(kept(&pages).contains("cached title"));
        *person.lock().unwrap() = None;
        commands.try_send(Command::ReloadWorkspaces).unwrap();
        screen.ended().await;
        assert!(kept(&drafts).contains("secret message"));
        assert!(!kept(&pages).contains("cached title"));
        assert!(kept(&drafts).contains("secret, typed last"));
        screen.sign_in(&url, "ada").await;
        let mut found = screen.drafts.take().unwrap();
        assert_eq!(found.take(&key()).as_deref(), Some("secret, typed last"));
        assert_eq!(found.waiting(), 1);
        screen.drafts = Some(found);

        // A sign-out the server does not confirm changes nothing.
        *down.lock().unwrap() = true;
        commands.try_send(Command::Logout).unwrap();
        screen.until(|u| matches!(u, Update::StillSigned)).await;
        screen
            .until(|u| matches!(u, Update::TitleInbox(inbox) if !inbox.is_closed()))
            .await;
        assert!(screen.drafts.is_some() && kept(&drafts).contains("secret message"));

        // Signing out deletes it, with what was written at the last moment.
        *down.lock().unwrap() = false;
        commands.try_send(Command::Logout).unwrap();
        screen.ended().await;
        assert!(!kept(&drafts).contains("secret"), "{}", kept(&drafts));
        assert!(kept(&pages).contains(r#""toolsShown":"off""#));

        // So does somebody else, after one who never signed out.
        screen.sign_in(&url, "ada").await;
        screen.work();
        *person.lock().unwrap() = None;
        commands.try_send(Command::ReloadWorkspaces).unwrap();
        screen.ended().await;
        assert!(kept(&drafts).contains("secret message"));
        screen.sign_in(&url, "bob").await;
        assert!(!kept(&drafts).contains("secret"), "{}", kept(&drafts));
        assert_eq!(screen.drafts.as_ref().unwrap().waiting(), 0);
        screen.drafts = None;
        assert!(screen.notices.iter().all(|n| !n.contains("delete")));
        commands.close();
        while screen.updates.recv().await.is_ok() {}
    };
    let work = async {
        let end = run(profiles, rx, out.clone(), None).await;
        out.close();
        end
    };
    let (end, ()) = soon(async { tokio::join!(work, story) }).await;
    end.unwrap();
    assert!(kept(&folder.0.join("local/other")).contains("other"));
}

#[test]
fn local_titles_are_opt_out_per_workspace() {
    let folder = Folder::new();
    let mut local =
        client::local::Local::open(&folder.0, "default", "http://localhost", "owner", "").unwrap();
    assert!(titles::enabled(Some(&local), "w"));
    device::update(&mut local, serde_json::json!({"auto_title_w":"off"})).unwrap();
    assert!(!titles::enabled(Some(&local), "w"));
    assert!(titles::enabled(Some(&local), "other"));
}

#[tokio::test]
async fn local_titles_recheck_before_writing_and_ignore_old_sessions() {
    for (title, switch, patches) in [
        ("Untitled", false, 1),
        ("Their choice", false, 0),
        ("Untitled", true, 0),
    ] {
        let (session, _rx) = async_channel::unbounded();
        let before_patch = session.clone();
        let server = TestServer::start(move |req| {
            if req.method == "GET" && switch {
                before_patch.close();
            }
            reply(
                "200 OK",
                &[],
                &serde_json::json!({"task":{"id":"t","title":title}}).to_string(),
            )
        })
        .await;
        let api = Api::new(&server.url).unwrap();
        let (tx, events) = async_channel::unbounded();
        tx.try_send(title::Event::Finished(Ok("New title".into())))
            .unwrap();
        titles::name(api, key(), events, session).await;
        let requests = server.requests();
        assert_eq!(requests.len(), 1 + patches);
        assert_eq!(requests[0].method, "GET");
        if patches == 1 {
            assert_eq!(requests[1].method, "PATCH");
            assert_eq!(requests[1].target, "/api/v1/workspaces/w/tasks/t/title");
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&requests[1].body).unwrap(),
                serde_json::json!({"title":{"value":"New title"}})
            );
        }
    }
}

#[tokio::test]
async fn local_title_telemetry_contains_only_action_and_workspace() {
    let server = TestServer::start(|_| reply("204 No Content", &[], "")).await;
    titles::count(&Api::new(&server.url).unwrap(), "w".into())
        .await
        .unwrap();
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].target, "/api/v1/telemetry");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&requests[0].body).unwrap(),
        serde_json::json!({"action":"local_ai_title_generate","workspaceId":"w"})
    );
}

#[tokio::test]
async fn imported_profiles_refresh_together_without_switching_or_sharing_cookies() {
    let first = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/auth/root/login" => {
            let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
            reply(
                "200 OK",
                &[&format!(
                    "Set-Cookie: at={}; Path=/",
                    body["rootToken"].as_str().unwrap()
                )],
                "{}",
            )
        }
        _ => match r.header("cookie") {
            Some("at=one") => reply(
                "200 OK",
                &[],
                r#"{"name":"Mira Vale","email":"mira@example.org","picture":"/mira"}"#,
            ),
            Some("at=two") => reply("200 OK", &[], r#"{"email":"kit@example.org"}"#),
            _ => reply("401 Unauthorized", &[], ""),
        },
    })
    .await;
    let second = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/auth/root/login" => reply("200 OK", &["Set-Cookie: at=three; Path=/"], "{}"),
        _ => reply("200 OK", &[], r#"{"name":"Rin Moss"}"#),
    })
    .await;
    let slow = TestServer::start(|_| vec![Step::Wait(10_000)]).await;
    let folder = Folder::new();
    let source = folder.0.with_extension("json");
    let raw = serde_json::json!({"activeProfileId":"three","profiles":[
        {"id":"one","serverUrl":first.url},{"id":"two","serverUrl":first.url},
        {"id":"three","serverUrl":second.url},
        {"id":"expired","serverUrl":first.url,"account":{"name":"Fern Vale"}},
        {"id":"slow","serverUrl":slow.url,"account":{"email":"ash@example.org"}}
    ]});
    std::fs::write(&source, raw.to_string()).unwrap();
    client::local::import_profiles(&folder.0, &source).unwrap();
    std::fs::remove_file(source).unwrap();
    let mut profiles = Profiles::open(folder.0.clone()).unwrap();
    for id in ["one", "two", "three"] {
        profiles.activate(id).unwrap();
        profiles.active().unwrap().password(id).await.unwrap();
    }
    let (out, updates) = async_channel::unbounded();
    let mut reads = ProfileReads::default();
    reads.refresh(&mut profiles, true);
    reads.refresh(&mut profiles, true);
    assert_eq!(reads.jobs.len(), 5);
    for _ in 0..4 {
        let result = tokio::time::timeout(Duration::from_secs(3), reads.jobs.join_next())
            .await
            .unwrap()
            .unwrap();
        reads.publish(result, &profiles, &out).await;
    }
    assert!(
        std::iter::from_fn(|| updates.try_recv().ok())
            .any(|u| matches!(u,Update::ProfileExpired(id) if id=="expired"))
    );
    let list = profiles.list();
    assert_eq!(list.active_profile_id, "three");
    let known = |i: usize| list.profiles[i].account.as_ref().unwrap();
    assert_eq!(known(0).picture, "/mira");
    assert_eq!(known(1).email, "kit@example.org");
    assert_eq!(known(2).name, "Rin Moss");
    assert_eq!(known(3).name, "Fern Vale");
    assert!(
        second
            .requests()
            .iter()
            .skip(1)
            .all(|r| r.header("cookie") == Some("at=three"))
    );
    assert!(
        first
            .requests()
            .iter()
            .all(|r| r.header("cookie") != Some("at=three"))
    );
    assert!(
        tokio::time::timeout(Duration::from_secs(5), reads.jobs.join_next())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .is_none()
    );
    assert_eq!(
        profiles.list().profiles[4].account.as_ref().unwrap().email,
        "ash@example.org"
    );
}

#[tokio::test]
async fn removing_a_profile_during_a_lookup_discards_the_reply() {
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/auth/user" => {
            let mut steps = reply("200 OK", &[], r#"{"name":"Fern Vale"}"#);
            steps.insert(0, Step::Wait(100));
            steps
        }
        _ => config(),
    })
    .await;
    let folder = Folder::new();
    let mut profiles = on(&server, &folder).await;
    let removed = profiles.list().active_profile_id;
    let active = profiles.add("Next").unwrap().active_profile_id;
    let mut reads = ProfileReads::default();
    reads.refresh(&mut profiles, false);
    soon(async {
        while server.requests().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    profiles.remove(&removed, &active).unwrap();
    reads.sessions.remove(&removed);
    let (out, updates) = async_channel::unbounded();
    let result = reads.jobs.join_next().await.unwrap();
    assert!(matches!(result, Ok(Some(Update::Identity(..)))));
    reads.publish(result, &profiles, &out).await;
    assert!(updates.is_empty());
    assert_eq!(profiles.list().profiles.len(), 1);
    assert_eq!(profiles.list().active_profile_id, active);
}

fn png(request: u64) -> Command {
    Command::File(
        key(),
        request,
        Attachment {
            id: "a".into(),
            filename: "sample.png".into(),
            mime: "image/png".into(),
            ..Default::default()
        },
    )
}

#[tokio::test]
async fn preview_bypasses_independent_server_commands() {
    let pick = Pick {
        agent: "agent".into(),
        model: "model".into(),
        ..Default::default()
    };
    for (slow_path, command) in [
        ("/session", Command::Terminal(key(), "agent".into(), 0)),
        ("/status", Command::Status(key(), "ongoing".into())),
        ("/teams", Command::Teams),
        ("/teams/group/workspaces", Command::Team("group".into())),
        ("/teams/group/tasks/t", Command::Open(Some(key()))),
        ("/machines", Command::Machines),
        (
            "/permission",
            Command::Permission(key(), "m".into(), "r".into(), true),
        ),
        (
            "/permission",
            Command::AlwaysAllow(key(), "m".into(), "r".into()),
        ),
        (
            "/title",
            Command::Change(key(), crate::shell::actions::Change::Rename("name".into())),
        ),
        (
            "/tasks/counts",
            Command::Workspace(1, "w".into(), WorkspaceRequest::Count),
        ),
        ("/allow_all", Command::Yolo(key(), true)),
        ("/agent/model", Command::Configure(key(), pick.clone())),
        (
            "/handoff",
            Command::Handoff(key(), pick, String::new(), false),
        ),
        ("/a2ui/actions", Command::Card(key(), serde_json::json!({}))),
    ] {
        let server = TestServer::start(move |r| {
            let mut steps = config();
            if r.target.ends_with(slow_path) {
                steps.insert(0, Step::Wait(700));
            }
            steps
        })
        .await;
        let mut commands = vec![];
        if matches!(command, Command::Open(_)) {
            commands.push(Command::Team("group".into()));
        }
        commands.push(command);
        // Issue the click only once the server has seen the slow request.
        let clicked = Arc::new(std::sync::OnceLock::new());
        drive(&server, commands, |u, tx| {
            if let Update::ShowTools(_) = u {
                let tx = tx.clone();
                let log = server.seen.clone();
                let clicked = clicked.clone();
                tokio::spawn(async move {
                    while !log
                        .lock()
                        .unwrap()
                        .iter()
                        .any(|r| r.target.ends_with(slow_path))
                    {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                    clicked.set(std::time::Instant::now()).unwrap();
                    tx.try_send(png(1)).unwrap();
                });
            }
            matches!(u, Update::Preview(_, 1, _))
        })
        .await;
        let delay = clicked.get().unwrap().elapsed();
        eprintln!("{slow_path} then preview {delay:?}");
        assert!(delay < Duration::from_millis(600), "{slow_path}: {delay:?}");
    }
}

#[tokio::test]
async fn preview_from_new_message_and_reconnect() {
    use crate::shell::actions::test_server::send;
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/events/stream" => vec![
            send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"),
            Step::Wait(100),
            send(concat!(r#"data: {"type":"reply.received","payload":{"id":"t","workspaceId":"w","messages":[{"id":"m","sender":"agent","attachments":[{"id":"a","filename":"a.png"},{"id":"b","filename":"b.png"},{"id":"c","filename":"c.png"}]}]}}"#, "\r\n\r\n")),
            Step::Wait(300),
        ],
        "/api/v1/workspaces" => reply("200 OK", &[], r#"{"workspaces":[{"id":"w"}]}"#),
        "/api/v1/workspaces/w/tasks/t" => reply("200 OK", &[], r#"{"task":{"id":"t","workspaceId":"w"}}"#),
        "/api/v1/teams" => {
            let mut steps = config();
            steps.insert(0, Step::Wait(700));
            steps
        }
        _ => config(),
    }).await;
    let mut count = 0;
    let mut start = std::time::Instant::now();
    drive(&server, vec![Command::Open(Some(key()))], |u, tx| {
        let file = match u {
            Update::Feed(_, _, rows, _) if count == 0 => {
                let Some(m) = rows.iter().find(|m| m.files.len() == 3) else {
                    return false;
                };
                m.files[0].clone()
            }
            Update::Disconnected if count == 1 => Attachment {
                id: "b".into(),
                filename: "b.png".into(),
                ..Default::default()
            },
            Update::Reconnected if count == 2 => Attachment {
                id: "c".into(),
                filename: "c.png".into(),
                ..Default::default()
            },
            Update::Preview(_, n, _) => {
                eprintln!("preview {n} {:?}", start.elapsed());
                assert!(start.elapsed() < Duration::from_millis(600));
                return n == 3;
            }
            _ => return false,
        };
        start = std::time::Instant::now();
        count += 1;
        tx.try_send(Command::File(key(), count, file)).unwrap();
        false
    })
    .await;
    assert_eq!(count, 3);
}

#[tokio::test]
async fn other_tasks_can_write_while_messages_and_permission_answers_keep_order() {
    let server = TestServer::start(|r| {
        let mut steps = config();
        if r.target.ends_with("/t/respond") || r.target.ends_with("/permission") {
            steps.insert(0, Step::Wait(200));
        }
        steps
    })
    .await;
    let other = Key {
        space: "w".into(),
        id: "other".into(),
    };
    let commands = vec![
        Command::Queued(key(), "first".into(), vec![], "one".into()),
        Command::Queued(key(), "second".into(), vec![], "two".into()),
        Command::Permission(key(), "m".into(), "first".into(), false),
        Command::AlwaysAllow(key(), "m".into(), "second".into()),
        Command::Queued(other, "independent".into(), vec![], "three".into()),
        Command::Activate("next".into()),
    ];
    let mut sent = Vec::new();
    let end = signed_in(&server, commands, |update| {
        if let Update::QueueResult(k, None) = update {
            sent.push(k.id);
        }
        false
    })
    .await;
    assert!(matches!(end, Some(Command::Activate(_))));
    assert_eq!(sent, ["other", "t", "t"]);
    let writes: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|r| r.target.contains("/tasks/t/"))
        .map(|r| String::from_utf8(r.body).unwrap())
        .collect();
    assert_eq!(writes.len(), 4);
    for (body, word) in writes
        .iter()
        .zip(["first", "second", "deny", "allow_always"])
    {
        assert!(body.contains(word), "{body}");
    }
}

#[tokio::test]
async fn preview_reopen_shares_one_transfer_until_the_task_closes() {
    const PNG: &[u8] = include_bytes!("../../../../bundle/icons/32x32.png");
    let server = TestServer::start(|r| {
        if r.target.contains("/attachments/") {
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
                PNG.len()
            );
            return vec![
                Step::Wait(700),
                Step::Send(headers.into_bytes()),
                Step::Send(PNG.to_vec()),
            ];
        }
        config()
    })
    .await;
    let mut start = std::time::Instant::now();
    let mut seen = vec![];
    drive(&server, vec![png(1)], |update, tx| {
        match update {
            Update::ShowTools(_) => {
                start = std::time::Instant::now();
                let tx = tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    tx.try_send(png(2)).unwrap();
                });
            }
            Update::Preview(_, n, Ok(crate::attachment::Display::Panel(panel))) => {
                eprintln!("file {n} {:?}", start.elapsed());
                assert_eq!(&*panel.download(), PNG);
                seen.push(n);
                match n {
                    2 => tx.try_send(png(3)).unwrap(),
                    3 => {
                        tx.try_send(Command::Open(None)).unwrap();
                        tx.try_send(png(4)).unwrap();
                    }
                    4 => return true,
                    _ => panic!("stale preview"),
                }
            }
            _ => {}
        }
        false
    })
    .await;
    assert_eq!(seen, [2, 3, 4]);
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|r| r.target.contains("/attachments/"))
            .count(),
        2
    );
}

#[tokio::test]
async fn preview_retries_when_a_new_attachment_is_not_ready() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let count = AtomicUsize::new(0);
    let server = TestServer::start(move |r| {
        if r.target.contains("/attachments/") {
            let mut steps = match count.fetch_add(1, Ordering::SeqCst) {
                0 => reply("404 Not Found", &[], ""),
                1 => reply("403 Forbidden", &[], ""),
                _ => config(),
            };
            steps.insert(0, Step::Wait(100));
            return steps;
        }
        config()
    })
    .await;
    drive(&server, vec![png(1)], |u, tx| {
        if let Update::Preview(_, n, result) = u {
            match n {
                1 => assert_eq!(result.err(), Some("File no longer available")),
                2 => assert_eq!(result.err(), Some("Could not load this file")),
                3 => return result.is_ok(),
                _ => panic!(),
            }
            tx.try_send(png(n + 1)).unwrap();
        }
        false
    })
    .await;
}

#[tokio::test]
async fn merged_workspace_reopens_the_live_task_on_the_returned_id() {
    use crate::shell::actions::test_server::send;
    let server = TestServer::start(|r| match r.target.as_str() {
        "/api/v1/events/stream" => vec![
            send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"),
            Step::Wait(250),
            send(concat!(r#"data: {"type":"reply.received","payload":{"id":"t","workspaceId":"w","messages":[{"id":"m","sender":"agent","text":"live"}]}}"#, "\r\n\r\n")),
            Step::Wait(500),
        ],
        "/api/v1/workspaces" => reply("200 OK",&[],r#"{"workspaces":[{"id":"w"}]}"#),
        "/api/v1/workspaces/old" => reply("200 OK",&[],r#"{"workspace":{"id":"w"}}"#),
        "/api/v1/workspaces/w/tasks/t" => reply("200 OK",&[],r#"{"task":{"id":"t","workspaceId":"w"}}"#),
        _=>config(),
    }).await;
    let mut live = false;
    let folder = Folder::new();
    let open = || client::local::Local::open(&folder.0, "p", &server.url, "user", "").unwrap();
    let mut store = open();
    store
        .settings
        .preferences
        .insert("alerts:old".into(), "false".into());
    drive_with_settings(
        &server,
        vec![Command::ResolveWorkspace("old".into())],
        Some(store),
        |update, tx| {
            match update {
                Update::ResolvedWorkspace(old, Some(into)) => {
                    assert_eq!(old, "old");
                    assert_eq!(into, "w");
                    tx.try_send(Command::MergedWorkspace(old, into)).unwrap();
                    tx.try_send(Command::Open(Some(key()))).unwrap();
                }
                Update::Feed(k, _, rows, _) if rows.iter().any(|m| m.text == "live") => {
                    assert_eq!(k, key());
                    live = true;
                }
                _ => {}
            }
            live
        },
    )
    .await;
    assert!(live);
    let prefs = open().settings.preferences;
    assert_eq!(prefs["alerts:w"], "false");
    assert!(!prefs.contains_key("alerts:old"));
    assert!(
        server
            .seen
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.target == "/api/v1/workspaces/w/tasks/t")
    );
}

#[tokio::test]
async fn moved_task_sends_once_and_reads_the_destination_even_without_an_event() {
    use crate::shell::actions::Change;
    for command in [
        Command::Queued(key(), "Again".into(), vec![], "client".into()),
        Command::Card(key(), serde_json::json!({})),
        Command::Change(key(), Change::Deliver("held".into())),
    ] {
        let server = TestServer::start(|r| match r.target.split('?').next().unwrap() {
            "/api/v1/workspaces/w/tasks/t/respond" | "/api/v1/workspaces/w/tasks/t/a2ui/actions" | "/api/v1/workspaces/w/tasks/t/messages/held/send" =>
                reply("200 OK",&[],r#"{"task":{"id":"t","workspaceId":"fork"}}"#),
            "/api/v1/workspaces/fork/tasks/t" =>
                reply("200 OK",&[],r#"{"task":{"id":"t","workspaceId":"fork","messages":[{"id":"m","text":"Again"}]}}"#),
            "/api/v1/tasks" => reply("200 OK",&[],r#"{"tasks":[]}"#),
            _=>config(),
        }).await;
        drive(&server, vec![command], |u, tx| {
            match u {
                Update::TaskMoved(mut k, into, true) => {
                    assert_eq!(k, key());
                    assert_eq!(into, "fork");
                    k.space = into;
                    tx.try_send(Command::Open(Some(k))).unwrap();
                }
                Update::Feed(k, _, rows, _) => {
                    return k.space == "fork" && rows.iter().any(|r| r.text == "Again");
                }
                _ => {}
            }
            false
        })
        .await;
        assert_eq!(
            server
                .requests()
                .iter()
                .filter(|r| r.method == "POST")
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn moved_task_old_links_use_the_account_list_or_the_team_detail_by_id() {
    for team in [false, true] {
        let server = TestServer::start(|r| match r.target.split('?').next().unwrap() {
            "/api/v1/workspaces/w/tasks/t" => reply("404 Not Found", &[], "{}"),
            "/api/v1/tasks" if r.target.contains("notstarted") && r.target.contains("limit=50") => {
                reply(
                    "200 OK",
                    &[],
                    r#"{"tasks":[{"id":"t","workspaceId":"fork"}]}"#,
                )
            }
            "/api/v1/tasks" if r.target.contains("limit=50") => reply(
                "200 OK",
                &[],
                &serde_json::json!({"tasks":vec![serde_json::json!({"id":"other"});50]})
                    .to_string(),
            ),
            "/api/v1/tasks" => reply("200 OK", &[], r#"{"tasks":[]}"#),
            "/api/v1/teams/group/tasks/t" => reply(
                "200 OK",
                &[],
                r#"{"task":{"id":"t","workspaceId":"shared"}}"#,
            ),
            _ => config(),
        })
        .await;
        let mut commands = vec![];
        if team {
            commands.push(Command::Team("group".into()));
        }
        commands.push(Command::Open(Some(key())));
        signed_in(&server,commands,|u| matches!(u,Update::TaskMoved(k,into,false) if k==key() && into==if team {"shared"} else {"fork"})).await;
        assert_eq!(
            server
                .requests()
                .iter()
                .any(|r| r.target == "/api/v1/workspaces/w/tasks/t"),
            !team
        );
    }
}

#[tokio::test]
async fn moved_task_follows_another_sender_in_both_event_orders() {
    use crate::shell::actions::test_server::send;
    for (delete_first, background) in [(true, false), (false, false), (true, true), (false, true)] {
        let subscribe = |key| {
            if background {
                Command::WatchQueues([key].into())
            } else {
                Command::Open(Some(key))
            }
        };
        let server = TestServer::start(move |request| match request.target.split('?').next().unwrap() {
            "/api/v1/events/stream" => {
                let created = r#"data: {"type":"task.created","payload":{"id":"t","workspaceId":"fork"}}"#;
                let deleted = r#"data: {"type":"task.deleted","payload":{"id":"t","workspaceId":"w"}}"#;
                let (first, last) = if delete_first {(deleted,created)} else {(created,deleted)};
                vec![
                    send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"),
                    Step::Wait(200),
                    send(&format!("{first}\r\n\r\n")),
                    Step::Wait(150),
                    send(&format!("{last}\r\n\r\n")),
                    Step::Wait(150),
                    send(concat!(r#"data: {"type":"reply.received","payload":{"id":"t","workspaceId":"fork","messages":[{"id":"m","text":"Still open"}]}}"#,"\r\n\r\n")),
                    Step::Wait(500),
                ]
            }
            "/api/v1/workspaces" => reply("200 OK",&[],r#"{"workspaces":[{"id":"w"},{"id":"fork"}]}"#),
            "/api/v1/tasks"=>reply("200 OK",&[],r#"{"tasks":[]}"#),
            "/api/v1/workspaces/w/tasks/t"=>reply("200 OK",&[],r#"{"task":{"id":"t","workspaceId":"w"}}"#),
            "/api/v1/workspaces/fork/tasks/t"=>reply("200 OK",&[],r#"{"task":{"id":"t","workspaceId":"fork"}}"#),
            _=>config()
        }).await;
        let mut moves = 0;
        let mut loaded = false;
        drive(&server, vec![subscribe(key())], |u, tx| {
            match u {
                Update::TaskMoved(mut from, into, false) => {
                    assert_eq!(from, key());
                    assert_eq!(into, "fork");
                    moves += 1;
                    from.space = into;
                    tx.try_send(subscribe(from)).unwrap();
                }
                Update::TaskRead(k, Some(client::live::DetailRead::Loaded))
                    if k.space == "fork" =>
                {
                    loaded = true;
                }
                Update::Feed(k, _, rows, _) => {
                    return k.space == "fork" && rows.iter().any(|m| m.text == "Still open");
                }
                _ => {}
            }
            false
        })
        .await;
        assert_eq!(moves, 1);
        assert!(loaded);
        let requests = server.requests();
        let opened = requests
            .iter()
            .position(|r| r.target == "/api/v1/workspaces/fork/tasks/t")
            .unwrap();
        assert!(
            requests[opened..]
                .iter()
                .all(|r| r.target != "/api/v1/workspaces/w/tasks/t")
        );
    }
}

#[tokio::test]
async fn waiting_personal_lookup_cannot_report_a_team_conversation_gone() {
    let server = TestServer::start(|request| match request.target.split('?').next().unwrap() {
        "/api/v1/teams/group/tasks/t" => reply(
            "200 OK",
            &[],
            r#"{"task":{"id":"t","workspaceId":"w","body":"Shared thread"}}"#,
        ),
        "/api/v1/workspaces/w/tasks/t" => reply("404 Not Found", &[], "{}"),
        "/api/v1/tasks" if request.target.contains("limit=50") => {
            // Let the 404 reach the window in a separate live frame before the move.
            let mut answer = reply(
                "200 OK",
                &[],
                r#"{"tasks":[{"id":"t","workspaceId":"fork"}]}"#,
            );
            answer.insert(0, Step::Wait(200));
            answer
        }
        "/api/v1/tasks" => reply("200 OK", &[], r#"{"tasks":[]}"#),
        _ => config(),
    })
    .await;
    let mut shared = false;
    drive(
        &server,
        vec![Command::Team("group".into()), Command::Open(Some(key()))],
        |update, tx| {
            match update {
                Update::Feed(_, _, rows, _) => {
                    assert_eq!(rows[0].text, "Shared thread");
                    shared = true;
                }
                Update::TaskRead(_, Some(client::live::DetailRead::Loaded)) => {
                    assert!(shared);
                    tx.try_send(Command::WatchQueues([key()].into())).unwrap();
                    tx.try_send(Command::Open(None)).unwrap();
                }
                Update::TaskRead(_, Some(client::live::DetailRead::Gone)) => {
                    panic!("lost shared thread")
                }
                Update::TaskMoved(k, into, false) => return k == key() && into == "fork",
                _ => {}
            }
            false
        },
    )
    .await;
    assert!(
        server
            .requests()
            .iter()
            .any(|r| r.target == "/api/v1/workspaces/w/tasks/t")
    );
}

#[tokio::test]
async fn direct_open_requires_matching_personal_detail_before_recovery() {
    for (team, space, expected) in [
        (true, "w", false),
        (false, "old", false),
        (false, "w", true),
    ] {
        let server =
            TestServer::start(
                move |request| match request.target.split('?').next().unwrap() {
                    "/api/v1/workspaces/w/tasks/t" | "/api/v1/teams/group/tasks/t" => reply(
                        "200 OK",
                        &[],
                        &format!(r#"{{"task":{{"id":"t","workspaceId":"{space}"}}}}"#),
                    ),
                    "/api/v1/tasks" => {
                        reply("200 OK", &[], r#"{"tasks":[{"id":"t","workspaceId":"w"}]}"#)
                    }
                    _ => config(),
                },
            )
            .await;
        let mut commands = vec![];
        if team {
            commands.push(Command::Team("group".into()));
        }
        commands.push(Command::Open(Some(key())));
        let mut recovered = false;
        signed_in(&server, commands, |update| {
            match update {
                Update::RecoverDrafts(k) => recovered = k == key(),
                Update::TaskRead(_, Some(client::live::DetailRead::Loaded)) => return true,
                _ => {}
            }
            false
        })
        .await;
        assert_eq!(recovered, expected);
    }
}
