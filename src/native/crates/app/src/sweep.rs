// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! GPUI's executor uses virtual time. Keep loopback HTTP on a separate runtime
//! so a native request can finish while the window is draining its queue.
use super::*;
use crate::shell::actions::test_server::{Seen, Step, TestServer, reply};
use client::{api::Api, routes as r};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Normal,
    Empty,
    Large,
    Changed,
    Forbidden,
    Missing,
    Failure,
    Offline,
}
use State::*;

const ADDONS: &[&str] = &["teams", "projects", "stripe", "authn", "webhook", "limits"];
struct Data {
    tasks: String,
    spaces: String,
    docs: String,
}
impl Data {
    fn new(large: bool) -> Self {
        let title = if large {
            "A long workspace title · 東京 ".repeat(8)
        } else {
            "North".into()
        };
        let tasks: Vec<_> = (1..=if large { 5000 } else { 2 })
            .map(|i| {
                json!({
                    "id":format!("t{i}"),"workspaceId":"w1","title":format!("{i} {title}"),
                    "status":"notstarted","assignee":"human"
                })
            })
            .collect();
        let spaces: Vec<_> = (1..=if large { 300 } else { 2 })
            .map(|i| json!({"id":format!("w{i}"),"name":format!("{title} {i}")}))
            .collect();
        let docs: Vec<_> = (1..=if large { 1000 } else { 2 })
            .map(|i| json!({"id":format!("w{i}"),"title":format!("{title} {i}"),"markdown":"Body"}))
            .collect();
        Self {
            tasks: json!({"tasks":tasks}).to_string(),
            spaces: json!({"workspaces":spaces}).to_string(),
            docs: json!({"docs":docs}).to_string(),
        }
    }
    fn respond(&self, req: &Seen, empty: bool) -> Vec<Step> {
        let path = req
            .target
            .split('?')
            .next()
            .unwrap()
            .trim_start_matches("/api/v1/");
        let body = match path {
            "pano" if req.method == "POST" => {
                json!({"doc":{"id":"result","title":"sweep","markdown":"work"}})
            }
            "workspaces" if req.method == "POST" => {
                json!({"workspace":{"id":"created","name":"sweep"}})
            }
            "events" if req.method == "POST" => json!({"event":{"id":"created","name":"sweep"}}),
            "workflows" if req.method == "POST" => {
                json!({"workflow":{"id":"created","name":"sweep"}})
            }
            "teams" if req.method == "POST" => json!({"id":"created","name":"sweep"}),
            "organization-invitations" => {
                json!({"invitations":[{"id":"invite","invitedByName":"Team","organizationName":"Design","role":"member","email":"u@example.test"}]})
            }
            "teams/sample/members" => {
                json!({"members":[{"you":true,"userId":"u","name":"Tester"}]})
            }
            "teams/sample/invitations" => json!({"invitations":[]}),
            "auth/config" => {
                json!({"rootLoginEnabled":true,"oauth2Providers":[{"id":"test","name":"Test"}]})
            }
            "auth/user" => {
                json!({"id":"u","accountId":"u","name":"Tester","organizationName":"North","organizationRole":"owner","email":"u@example.test","addons":ADDONS})
            }
            _ if empty => {
                json!({"workspaces":[],"tasks":[],"machines":[],"docs":[],"events":[],"hooks":[],"teams":[],"sessions":[],"workflows":[],"subscriptions":[]})
            }
            "workspaces" => return reply("200 OK", &[], &self.spaces),
            "tasks" if req.target.contains("status=") => json!({"tasks":[]}),
            "tasks" => return reply("200 OK", &[], &self.tasks),
            "pano" | "teams/sample/pano" => return reply("200 OK", &[], &self.docs),
            "workspaces/w1" => json!({"workspace":{"id":"w1","name":"North 1"}}),
            "workspaces/w1/tasks/t1" | "teams/sample/tasks/t1" => {
                json!({"task":{"id":"t1","title":"First task","workspaceId":"w1","status":"notstarted","messages":[{"id":"m","text":"Hello"}]}})
            }
            "pano/w1" | "teams/sample/pano/sample" => {
                json!({"doc":{"id":"w1","title":"One","markdown":"Body"}})
            }
            // Repeat t1 across status reads as if it changed lanes mid-fetch.
            "teams/sample/tasks" | "workspaces/w1/tasks" => {
                json!({"tasks":[{"id":"t1","workspaceId":"w1","title":"First task","status":"notstarted"}]})
            }
            "teams/sample" => json!({"id":"sample","name":"North","version":1,"role":"owner"}),
            "teams" => json!({"teams":[{"id":"sample","name":"North","version":1,"role":"owner"}]}),
            "machines" => json!({"machines":[{"id":"w1","name":"Station","online":true}]}),
            "machines/w1" => {
                json!({"machine":{"id":"w1","name":"Station","online":true,"maxSessions":3}})
            }
            "sessions/w1" => {
                json!({"session":{"id":"w1","machineId":"w1","workspaceId":"w1","endedAt":"2026-12-21T12:00:00Z"}})
            }
            "events" => json!({"events":[{"id":"w1","name":"Alert"}]}),
            "events/w1" => json!({"event":{"id":"w1","name":"Alert"}}),
            "workflows" => json!({"workflows":[{"id":"w1","name":"Build"}]}),
            "workflows/w1" => json!({"workflow":{"id":"w1","name":"Build","steps":[]}}),
            "account/settings" => json!({"settings":{"clock":"24h"}}),
            "billing/founded" => json!({"subscriptions":[]}),
            _ => json!({}),
        };
        reply("200 OK", &[], &body.to_string())
    }
}
struct Harness {
    server: TestServer,
    api: Api,
    state: Arc<Mutex<(State, bool)>>,
    _stop: tokio::sync::oneshot::Sender<()>,
    rt: tokio::runtime::Runtime,
}
impl Harness {
    fn new() -> Self {
        let state = Arc::new(Mutex::new((Normal, false)));
        let mode = state.clone();
        let data = Data::new(false);
        let large = Data::new(true);
        let runtime = || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
        };
        let rt = runtime();
        let (tx, rx) = std::sync::mpsc::channel();
        let (_stop, stop) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let rt = runtime();
            let server = rt.block_on(TestServer::start(move |req| {
                let (state, writes_only) = *mode.lock().unwrap();
                if writes_only && req.method == "GET" {
                    return data.respond(req, false);
                }
                let (code, message) = match state {
                    Normal | Empty => return data.respond(req, state == Empty),
                    Changed if req.target.ends_with("/workspaces")=>return reply("200 OK",&[],r#"{"workspaces":[{"id":"w1","name":"Changed remotely"},{"id":"w2","name":"North 2"}]}"#),
                    Changed=>return data.respond(req,false),
                    Large => return large.respond(req, false),
                    Forbidden => ("403 Forbidden", "Access denied"),
                    Missing => ("404 Not Found", "Not found"),
                    Failure => ("500 Internal Server Error", "Server error"),
                    Offline => return vec![],
                };
                reply(code, &[], &json!({"error":{"message":message}}).to_string())
            }));
            tx.send(server).unwrap();
            let _ = rt.block_on(stop);
        });
        let server = rx.recv().unwrap();
        let api = Api::new(&server.url).unwrap();
        Self {
            server,
            state,
            rt,
            api,
            _stop,
        }
    }
    fn mode(&self, state: State) {
        *self.state.lock().unwrap() = (state, false);
    }
    fn count(&self) -> usize {
        self.server.seen.lock().unwrap().len()
    }
    fn board(&self) -> client::api::Result<Board> {
        self.rt.block_on(async {
            let tasks = r::get_tasks()
                .send(&self.api)
                .await?
                .tasks
                .unwrap_or_default();
            let spaces = r::get_workspaces()
                .send(&self.api)
                .await?
                .workspaces
                .unwrap_or_default();
            Ok(Board {
                tasks: tasks
                    .into_iter()
                    .filter_map(crate::records::summary)
                    .collect(),
                spaces: spaces
                    .into_iter()
                    .filter_map(crate::records::workspace)
                    .collect(),
                ..Default::default()
            })
        })
    }
}

type Commands = async_channel::Receiver<Command>;
impl Harness {
    fn pump(&self, app: &Entity<Desktop>, cx: &mut VisualTestContext, rx: &Commands) {
        while let Ok(cmd) = rx.try_recv() {
            let api = &self.api;
            let mut detail_read = None;
            let update = self.rt.block_on(async {
                match cmd {
                    Command::Change(key, change) => {
                        match actions::submit(api, &key, change).await {
                            Ok(Some(path)) => Update::Changed(key, path),
                            Ok(None) => Update::Refresh,
                            Err(e) => Update::Notice(e.to_string()),
                        }
                    }
                    Command::Workspace(serial, id, req) => {
                        Update::Workspace(serial, req.send(api, &id).await)
                    }
                    Command::Open(Some(key)) => {
                        use client::live::DetailRead;
                        let detail = r::get_workspaces_id_tasks_task_id(&key.space, &key.id)
                            .send(api)
                            .await;
                        let state = match &detail {
                            Ok(d) if d.task.is_some() => DetailRead::Loaded,
                            Ok(_) => DetailRead::Gone,
                            Err(e) => DetailRead::failure(e),
                        };
                        detail_read = Some(Update::TaskRead(key.clone(), Some(state)));
                        match detail {
                            Ok(detail) => Update::Feed(
                                key,
                                0,
                                detail
                                    .task
                                    .and_then(|t| t.messages)
                                    .unwrap_or_default()
                                    .into_iter()
                                    .map(crate::records::message)
                                    .collect(),
                                Vec::new(),
                            ),
                            Err(e) => Update::Failed(Some(key), screens::account::explain(e)),
                        }
                    }
                    Command::Team(id) if !id.is_empty() => {
                        let (id, tasks) = worker::team_tasks(api.clone(), id).await;
                        match tasks {
                            Ok(tasks) => Update::Team(id, tasks),
                            Err(e) => worker::team_error(id, e),
                        }
                    }
                    Command::Machines => Update::Machines(
                        r::get_machines()
                            .send(api)
                            .await
                            .map(|v| v.machines.unwrap_or_default())
                            .map_err(screens::account::explain),
                    ),
                    Command::Open(None)
                    | Command::Team(_)
                    | Command::Picture(_)
                    | Command::People(_) => return None,
                    cmd => match worker::post(api, cmd).await {
                        Ok(()) => Update::Refresh,
                        Err(e) => Update::Failed(None, screens::account::explain(e)),
                    },
                }
                .into()
            });
            if let Some(read) = detail_read {
                deliver(app, cx, read)
            }
            if let Some(event) = update {
                deliver(app, cx, event)
            }
        }
    }
    fn settle(&self, app: &Entity<Desktop>, cx: &mut VisualTestContext, rx: &Commands) -> Value {
        for _ in 0..12 {
            self.pump(app, cx, rx);
            cx.run_until_parked();
            let count = self.count();
            let tree = cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                w.debug_a11y_tree_json().unwrap()
            });
            cx.run_until_parked();
            if self.count() != count
                || !rx.is_empty()
                || cx.update(|_, cx| {
                    let d = app.read(cx);
                    d.work.pending_read() || d.pages.pending_read() || d.connection.busy
                })
            {
                continue;
            }
            let tree: Value = serde_json::from_str(&tree).unwrap();
            if !nodes(&tree).any(|a| {
                a["role"] == "Status"
                    && matches!(a["label"].as_str(), Some("Loading…" | "Loading task…"))
            }) {
                return tree;
            }
        }
        panic!(
            "Did not settle on {}. Last request {:?}",
            cx.update(|_, cx| app.read(cx).path.clone()),
            self.server
                .seen
                .lock()
                .unwrap()
                .last()
                .map(|r| r.target.clone())
        )
    }
    fn open<'a>(
        &self,
        cx: &'a mut TestAppContext,
        path: &str,
        board: Board,
    ) -> (Entity<Desktop>, &'a mut VisualTestContext, Commands) {
        let route = router::resolve(path);
        let login = route.main == "V016";
        let signed = !login && route.main != "V002";
        let (app, cx) = cx.add_window_view(|_, cx| {
            let mut app = Desktop::new(path.into(), false, false);
            cx.set_global(terminal::SessionClient(self.api.clone()));
            app.connection.signed = signed;
            app.connection.addons = ADDONS.iter().map(|s| s.to_string()).collect();
            app.connection.linked_addons = Some(app.connection.addons.clone());
            app.connection.user = "u".into();
            app.connection.teams = vec![("sample".into(), "North".into())];
            app.account = "Tester".into();
            app.profile = "sweep".into();
            let addr = cx.new(|cx| Editor::new(Mode::Field, "Server", theme::LIGHT, cx));
            addr.update(cx, |e, cx| e.set_value(&self.server.url, cx));
            app.connection.address = Some(addr);
            app.board = board;
            if signed {
                if let Err(e) = self.rt.block_on(r::get_auth_user().send(&self.api)) {
                    app.receive(Update::Failed(None, screens::account::explain(e)), cx);
                }
            } else if login || !matches!(self.state.lock().unwrap().0, Normal | Empty | Large) {
                app.probe_server(cx);
            } else {
                // The connection form stays visible until Connect is pressed.
                self.rt
                    .block_on(r::get_auth_config().send(&self.api))
                    .unwrap();
            }
            app
        });
        let commands = cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                let rx = d.connection.record_commands();
                d.route_changed();
                cx.notify();
                rx
            })
        });
        cx.simulate_accessibility_activation();
        (app, cx, commands)
    }
}
fn deliver(app: &Entity<Desktop>, cx: &mut VisualTestContext, event: Update) {
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            d.receive(event, cx);
            cx.notify()
        })
    })
}
fn nodes(tree: &Value) -> impl Iterator<Item = &Value> {
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|n| &n["aria"])
}
fn controls(tree: &Value) -> impl Iterator<Item = &Value> {
    nodes(tree).filter(|a| {
        a["on_action"]
            .as_array()
            .is_some_and(|v| v.iter().any(|a| a == "Click" || a == "Focus"))
            || matches!(
                a["role"].as_str(),
                Some(
                    "Button"
                        | "Tab"
                        | "Link"
                        | "CheckBox"
                        | "TextInput"
                        | "MultilineTextInput"
                        | "PasswordInput"
                        | "Switch"
                        | "MenuItem"
                        | "Slider"
                        | "RadioButton"
                )
            )
    })
}
fn names(tree: &Value, path: &str) -> HashSet<String> {
    controls(tree)
        .map(|a| {
            let name = a["label"].as_str().unwrap_or_default().trim();
            assert!(!name.is_empty(), "{path} unnamed {a}");
            name.to_owned()
        })
        .collect()
}
fn has_message(tree: &Value) -> bool {
    nodes(tree).any(|a| {
        matches!(a["role"].as_str(), Some("Status" | "Alert"))
            && a["label"].as_str().is_some_and(|s| !s.trim().is_empty())
    })
}
fn routes() -> impl Iterator<Item = String> {
    router::sample_routes().chain(["/connection".into()])
}
#[gpui::test]
fn route_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    let mut seen = HashSet::new();
    for state in [Normal, Empty, Large, Forbidden, Missing, Failure, Offline] {
        let start = std::time::Instant::now();
        h.mode(state);
        let mut board = match state {
            Normal | Empty | Large => h.board().unwrap(),
            _ => {
                assert!(h.board().is_err());
                Board::default()
            }
        };
        if state == Large {
            assert_eq!((board.tasks.len(), board.spaces.len()), (5000, 300));
            assert_eq!(
                h.rt.block_on(r::get_pano().send(&h.api))
                    .unwrap()
                    .docs
                    .unwrap()
                    .len(),
                1000
            )
        }
        for path in routes() {
            let sent = h.count();
            let (app, win, rx) = h.open(cx, &path, board);
            let tree = h.settle(&app, win, &rx);
            assert!(h.count() > sent, "no client read on {path} {state:?}");
            let labels = names(&tree, &path);
            if !matches!(state, Normal | Large | Empty) {
                assert!(
                    has_message(&tree),
                    "{path} missing read error for {state:?}"
                );
            }
            assert!(!labels.is_empty(), "{path} {state:?}: no way forward");
            if state == Normal {
                let before = win.update(|_, cx| app.read(cx).board.tasks.len());
                h.mode(Offline);
                assert!(h.rt.block_on(r::get_auth_user().send(&h.api)).is_err());
                deliver(&app, win, Update::Disconnected);
                let down = h.settle(&app, win, &rx);
                let remaining = names(&down, &path);
                for field in controls(&tree)
                    .filter(|a| a["role"].as_str().unwrap_or_default().contains("Input"))
                {
                    assert!(
                        controls(&down)
                            .any(|a| a["label"] == field["label"] && a["value"] == field["value"]),
                        "{path} lost {field}"
                    );
                }
                assert!(!remaining.is_empty());
                assert!(win.update(|_, cx| app.read(cx).connection.offline));
                assert!(
                    nodes(&down).any(|a| a["label"]
                        .as_str()
                        .is_some_and(|v| v.contains("Reconnecting"))),
                    "{path} no disconnect message"
                );
                h.mode(Normal);
                h.rt.block_on(r::get_auth_user().send(&h.api)).unwrap();
                deliver(&app, win, Update::Reconnected);
                let back = h.settle(&app, win, &rx);
                assert!(!win.update(|_, cx| app.read(cx).connection.offline));
                assert_eq!(before, win.update(|_, cx| app.read(cx).board.tasks.len()));
                names(&back, &path);
            }
            seen.extend(labels.into_iter().map(|name| (path.clone(), name)));
            board = win.update(|w, cx| {
                w.remove_window();
                app.update(cx, |d, _| std::mem::take(&mut d.board))
            });
        }
        eprintln!("state {state:?} in {:?}", start.elapsed());
    }
    println!(
        "{} routes × 8 states, {} named route/control pairs",
        routes().count(),
        seen.len()
    );
}

// Debug snapshots expose focus, actions and names but no bounds. Walk the
// window's actual tab stops, checking the focused accessibility node.
fn focus(cx: &mut VisualTestContext, tree: &Value, label: &str) -> bool {
    let count = tree["frame"]["tab_stop_count"].as_u64().unwrap();
    // Most controls are in paint order. Jump to the likely tab stop first,
    // verify its name, then walk the remaining stops for nested focus scopes.
    let chain: Vec<_> = controls(tree)
        .filter(|a| a["description"] != "Disabled")
        .collect();
    let distance = chain.iter().rev().position(|a| a["label"] == label);
    cx.update(|w, cx| {
        let already = tree["gpui_focus"]
            .as_str()
            .is_some_and(|id| tree["nodes"][id]["aria"]["label"] == label);
        if !already && let Some(jump) = distance {
            for _ in 0..=jump {
                w.focus_prev(cx);
            }
            w.draw(cx).clear(cx);
        }
        for _ in 0..=count {
            if let Some(json) = w.debug_a11y_tree_json() {
                let tree: Value = serde_json::from_str(&json).unwrap();
                if let Some(id) = tree["gpui_focus"].as_str()
                    && tree["nodes"][id]["aria"]["label"] == label
                {
                    return true;
                }
            }
            w.focus_prev(cx);
            w.draw(cx).clear(cx);
        }
        false
    })
}
fn activate(win: &mut VisualTestContext, count: usize) {
    win.update(|w, cx| press(w, cx, count));
}
fn press(w: &mut Window, cx: &mut gpui::App, count: usize) {
    use gpui::InputEvent;

    let key = gpui::Keystroke::parse("enter").unwrap();
    for _ in 0..count {
        w.dispatch_event(
            gpui::KeyDownEvent {
                keystroke: key.clone(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            gpui::KeyUpEvent {
                keystroke: key.clone(),
            }
            .to_platform_input(),
            cx,
        );
    }
}
fn draft(tree: &Value) -> Option<String> {
    controls(tree)
        .find(|a| {
            a["role"] == "TextInput"
                && a["label"].as_str().is_some_and(|s| {
                    let s = s.to_lowercase();
                    !s.starts_with("filter")
                        && (s == "name"
                            || s.ends_with(" name")
                            || s == "title"
                            || s.ends_with(" title"))
                })
        })
        .and_then(|a| a["label"].as_str().map(str::to_owned))
}
fn buttons(tree: &Value) -> impl Iterator<Item = &str> {
    controls(tree)
        .filter(|a| a["role"] == "Button" && a["description"] != "Disabled")
        .filter_map(|a| a["label"].as_str())
}

fn submit(tree: &Value) -> Option<String> {
    buttons(tree)
        .find(|label| {
            let word = label
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            matches!(
                word.as_str(),
                "post" | "create" | "save" | "update" | "invite" | "send" | "publish" | "apply"
            )
        })
        .map(str::to_owned)
}
fn typed(tree: &Value) -> bool {
    controls(tree).any(|a| a["value"].as_str().is_some_and(|v| v.contains("sweep")))
}
fn writes(h: &Harness, from: usize) -> Vec<Seen> {
    h.server.seen.lock().unwrap()[from..]
        .iter()
        .filter(|req| !matches!(req.method.as_str(), "GET" | "HEAD"))
        .cloned()
        .collect()
}
#[gpui::test]
fn write_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    let mut covered = Vec::new();
    let mut missed = std::collections::BTreeSet::new();
    let mut departures = 0;
    let mut cases = routes().map(|p| (p, None)).collect::<Vec<_>>();
    while let Some((path, leaving)) = cases.pop() {
        h.mode(Normal);
        let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
        let mut tree = h.settle(&app, win, &rx);
        let entry = buttons(&tree)
            .find(|s| s.starts_with("New ") && !matches!(*s, "New task" | "New registration"))
            .map(str::to_owned);
        if draft(&tree).is_none()
            && let Some(name) = entry
            && focus(win, &tree, &name)
        {
            activate(win, 1);
            tree = h.settle(&app, win, &rx);
        }
        let Some(field) = draft(&tree) else {
            for a in controls(&tree) {
                if a["role"] == "Button"
                    || a["role"].as_str().unwrap_or_default().ends_with("Input")
                {
                    missed.insert(a["label"].as_str().unwrap_or_default().to_owned());
                }
            }
            win.update(|w, _| w.remove_window());
            continue;
        };
        if !focus(win, &tree, &field) {
            missed.insert(format!("{path}: {field}"));
            win.update(|w, _| w.remove_window());
            continue;
        }
        win.simulate_input("sweep");
        tree = h.settle(&app, win, &rx);
        for body in ["Instructions", "Write in markdown"] {
            if nodes(&tree).any(|a| a["label"] == body) && focus(win, &tree, body) {
                win.simulate_input("work");
                tree = h.settle(&app, win, &rx);
            }
        }
        assert!(typed(&tree), "{path} draft not visible {field}");
        h.mode(Changed);
        let board = h.board().unwrap();
        assert_eq!(board.spaces[0].name, "Changed remotely");
        h.mode(Normal);
        deliver(&app, win, Update::Board(board));
        deliver(&app, win, Update::Refresh);
        deliver(&app, win, Update::TeamChanged("sample".into()));
        tree = h.settle(&app, win, &rx);
        assert!(typed(&tree), "{path} draft overwritten");
        let Some(name) = submit(&tree) else {
            eprintln!("no submit {path} {:?}", buttons(&tree).collect::<Vec<_>>());
            missed.insert(format!("{path}: {field}"));
            win.update(|w, _| w.remove_window());
            continue;
        };
        if let Some(state) = leaving {
            assert!(focus(win, &tree, &name));
            *h.state.lock().unwrap() = (state, true);
            let start = h.count();
            win.update(|w, cx| {
                press(w, cx, 2);
                app.update(cx, |d, cx| {
                    d.visit("/tasks/active".into());
                    cx.notify()
                });
                w.draw(cx).clear(cx)
            });
            let _ = h.settle(&app, win, &rx);
            assert_eq!(writes(&h, start).len(), 1, "{path} after departure");
            win.update(|w, cx| {
                let d = app.read(cx);
                assert_eq!(d.path, "/tasks/active", "{path} navigated back");
                let notice = d.toast.as_deref().unwrap_or_default();
                assert!(
                    if state == Normal {
                        matches!(notice, "Saved." | "Created.")
                    } else {
                        notice.starts_with("Not saved")
                    },
                    "{path} {state:?} after leaving: {notice}"
                );
                w.remove_window();
            });
            departures += 1;
            continue;
        }
        for state in [Forbidden, Missing, Failure, Offline, Normal] {
            if !focus(win, &tree, &name) {
                missed.insert(format!("{path}: {name} {state:?}"));
                break;
            }
            *h.state.lock().unwrap() = (state, true);
            let start = h.count();
            activate(win, 2);
            tree = h.settle(&app, win, &rx);
            let calls = writes(&h, start);
            if calls.is_empty() && state == Forbidden {
                missed.insert(format!("{path}: {name} validation"));
                break;
            }
            assert_eq!(calls.len(), 1, "{path} {name} {state:?}");
            assert!(
                String::from_utf8_lossy(&calls[0].body).contains("sweep"),
                "{path}: wrong body"
            );
            if state == Normal {
                covered.push(format!("{path} {name}"));
                cases.extend([Normal, Forbidden].map(|s| (path.clone(), Some(s))));
                break;
            }
            assert!(typed(&tree), "{path} {name} lost edit after {state:?}");
            assert!(
                has_message(&tree),
                "{path} {name} missing write error for {state:?}"
            );
            assert!(buttons(&tree).any(|v| v == name), "{path} no retry");
        }
        win.update(|w, _| w.remove_window());
    }
    println!(
        "{} form paths {covered:?}\nControls outside the form pass {missed:?}",
        covered.len()
    );
    assert_eq!(departures, covered.len() * 2);
    assert!(covered.len() >= 12, "lost a previously reachable form");
}

// Accessibility roles do not say whether an action sends HTTP. Try mutation
// verbs, including actions that first mount a confirmation. Use the actual
// request as the classification, and report actions that never sent.
fn mutation(a: &Value) -> bool {
    let label = a["label"].as_str().unwrap_or_default().to_lowercase();
    let first = label.split_whitespace().next().unwrap_or_default();
    match a["role"].as_str() {
        Some("Switch" | "CheckBox") => true,
        Some("RadioButton") => {
            label.ends_with('h') && label.starts_with(|c: char| c.is_ascii_digit())
        }
        Some("Button") => {
            matches!(
                first,
                "delete"
                    | "rotate"
                    | "stop"
                    | "restart"
                    | "remove"
                    | "enable"
                    | "disable"
                    | "interrupt"
                    | "archive"
                    | "restore"
                    | "revoke"
                    | "join"
                    | "no,"
                    | "accept"
                    | "decline"
            ) || label.starts_with("add machine")
                || label.starts_with("share with ")
        }
        _ => false,
    }
}
fn find_confirmation(tree: &Value) -> Option<String> {
    if !nodes(tree).any(|a| a["role"] == "Dialog" || a["role"] == "AlertDialog") {
        return None;
    }
    buttons(tree)
        .filter(|v| {
            matches!(
                v.to_lowercase().as_str(),
                "delete"
                    | "stop"
                    | "remove"
                    | "rotate"
                    | "confirm"
                    | "restart"
                    | "revoke"
                    | "archive"
                    | "restore"
                    | "yes"
                    | "share"
            )
        })
        .last()
        .map(str::to_owned)
}
#[gpui::test]
fn button_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    let mut reached = Vec::new();
    let mut missed = Vec::new();
    let mut candidates = std::collections::BTreeSet::new();
    for path in routes() {
        let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
        let tree = h.settle(&app, win, &rx);
        for a in controls(&tree).filter(|a| mutation(a)) {
            candidates.insert((
                path.clone(),
                a["label"].as_str().unwrap_or_default().to_string(),
            ));
        }
        win.update(|w, _| w.remove_window());
    }
    for (path, label) in candidates {
        h.mode(Normal);
        let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
        let mut tree = h.settle(&app, win, &rx);
        let mut action = label.clone();
        let mut sent = false;
        for state in [Forbidden, Missing, Failure, Offline, Normal] {
            *h.state.lock().unwrap() = (state, true);
            if !focus(win, &tree, &action) {
                eprintln!("no focus {path} {action}");
                break;
            }
            let start = h.count();
            let opens = action == label
                && ["Delete", "Rotate", "Stop"]
                    .iter()
                    .any(|v| label.starts_with(v));
            activate(win, if opens { 1 } else { 2 });
            tree = h.settle(&app, win, &rx);
            if opens {
                win.update(|w, cx| w.simulate_next_frame(cx));
                tree = h.settle(&app, win, &rx);
            }
            if writes(&h, start).is_empty() {
                let prompt = nodes(&tree)
                    .filter(|a| a["role"] == "TextInput")
                    .filter_map(|a| a["label"].as_str())
                    .find(|s| s.starts_with("Type ") && s.ends_with(" to confirm."))
                    .map(str::to_owned);
                if let Some(prompt) = prompt {
                    let phrase = prompt
                        .trim_start_matches("Type ")
                        .trim_end_matches(" to confirm.");
                    if focus(win, &tree, &prompt) {
                        win.simulate_input(phrase);
                        tree = h.settle(&app, win, &rx);
                        assert!(
                            controls(&tree).any(|a| a["label"] == prompt && a["value"] == phrase)
                        );
                        if focus(win, &tree, &label) {
                            activate(win, 2);
                            tree = h.settle(&app, win, &rx);
                        }
                    }
                } else if let Some(confirm) = find_confirmation(&tree) {
                    if win.update(|_, cx| app.read(cx).commands.is_some()) {
                        win.simulate_keystrokes("right");
                        activate(win, 2);
                    } else if focus(win, &tree, &confirm) {
                        action = confirm;
                        activate(win, 2);
                    }
                    tree = h.settle(&app, win, &rx);
                }
            }
            let calls = writes(&h, start);
            if !sent && calls.is_empty() {
                break;
            }
            sent = true;
            assert_eq!(calls.len(), 1, "{path} {label} {state:?}");
            if state != Normal {
                assert!(
                    has_message(&tree),
                    "{path} {label} missing message after {state:?}"
                );
                if !buttons(&tree).any(|v| v == action) {
                    action = label.clone();
                }
            } else {
                reached.push(format!("{path} {label}"));
            }
        }
        if !reached.contains(&format!("{path} {label}")) {
            missed.push(format!("{path} {label}"));
        }
        win.update(|w, _| w.remove_window());
    }
    assert!(reached.len() >= 20, "lost button coverage {missed:?}");
    println!(
        "{} button paths {reached:?}, unreached candidates {missed:?}",
        reached.len()
    );
}
