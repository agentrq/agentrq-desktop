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
    let mut reads = ProfileReads::default();
    let work = online(
        &mut profiles,
        &mut reads,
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
