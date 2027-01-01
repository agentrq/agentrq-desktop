// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A day of use: random but repeatable steps through the whole window, which
//! must not panic. The short run is part of `cargo test`. The long one:
//!
//! `DAY_SEEDS=0..200 DAY_STEPS=2000 cargo test -p app long_day -- --ignored`
//!
//! A failure names its seed and step. `DAY_SEEDS=<seed>..<seed + 1>` repeats it.

use super::*;
use crate::{shell::DesktopWindow, worker::Update};
use client::routes::{Message as Sent, ToolCall};
use gpui::{
    Entity, ScrollDelta, ScrollWheelEvent, TestAppContext, VisualTestContext, point, px, size,
};
use std::{collections::VecDeque, sync::Arc, time::Duration};

/// SplitMix64: the same seed gives the same day on every platform.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

/// Says where a panicking run was.
struct Trail {
    seed: u64,
    step: usize,
    steps: VecDeque<String>,
}
impl Drop for Trail {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!(
                "day of use: seed {} step {}; last steps:\n  {}",
                self.seed,
                self.step,
                Vec::from(std::mem::take(&mut self.steps)).join("\n  ")
            );
        }
    }
}

/// How often the states that a run is meant to reach were on screen.
#[derive(Default)]
struct Seen {
    toasts: usize,
    working: usize,
    signed_out: usize,
    panel: usize,
    tasks: usize,
}

struct Day<'a> {
    app: Entity<Desktop>,
    cx: &'a mut VisualTestContext,
    dice: Dice,
    trail: Trail,
    serial: usize,
    accounts: usize,
}

impl Day<'_> {
    fn note(&mut self, what: impl Into<String>) {
        if self.trail.steps.len() == 12 {
            self.trail.steps.pop_front();
        }
        self.trail.steps.push_back(what.into());
    }

    /// Change the desktop the way an event handler does.
    fn change(&mut self, act: impl FnOnce(&mut Desktop, &mut Context<Desktop>)) {
        let app = self.app.clone();
        self.cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                act(d, cx);
                cx.notify();
            })
        });
    }

    /// Deliver what the worker sends.
    fn deliver(&mut self, event: Update) {
        let app = self.app.clone();
        self.cx
            .update(|_, cx| app.update(cx, |d, cx| d.stream_update(event, cx)));
    }

    fn read<R>(&mut self, get: impl FnOnce(&Desktop) -> R) -> R {
        self.app.read_with(self.cx, |d, _| get(d))
    }

    fn board(&mut self, act: impl FnOnce(&mut Board, &mut Dice)) {
        let mut board = self.read(|d| d.board.clone());
        act(&mut board, &mut self.dice);
        self.deliver(Update::Board(board));
    }

    /// A route from the table, with ids that mostly exist.
    fn route(&mut self) -> String {
        let (tasks, spaces) = self.read(|d| {
            let tasks: Vec<_> = d
                .board
                .tasks
                .iter()
                .map(|t| (t.key.space.clone(), t.key.id.clone()))
                .collect();
            let spaces: Vec<_> = d.board.spaces.iter().map(|s| s.id.clone()).collect();
            (tasks, spaces)
        });
        let routes: Vec<_> = include_str!("../../../routes.tsv")
            .lines()
            .skip(1)
            .map(|row| row.split('\t').next().unwrap())
            .collect();
        let pattern = if self.dice.chance(40) {
            // The pages a day is mostly spent on.
            *self.dice.pick(&[
                "/tasks/:filter",
                "/tasks/:filter/:workspaceId/:taskId",
                "/workspaces/:id",
                "/workspaces/:id/tasks/:taskId",
                "/workspaces/:id/board",
                "/workspaces/:id/board/chat/:taskId",
                "/kanban",
                "/kanban/chat/:workspaceId/:taskId",
                "/pano",
            ])
        } else {
            *self.dice.pick(&routes)
        };
        let task =
            (!tasks.is_empty() && self.dice.chance(95)).then(|| self.dice.pick(&tasks).clone());
        let space = task.as_ref().map(|t| t.0.clone()).unwrap_or_else(|| {
            if spaces.is_empty() || self.dice.chance(20) {
                "gone".into()
            } else {
                self.dice.pick(&spaces).clone()
            }
        });
        let task = task.map_or_else(|| "gone".into(), |t| t.1);
        let filter =
            *self
                .dice
                .pick(&["active", "notstarted", "ongoing", "completed", "scheduled"]);
        let team = *self.dice.pick(&["red", "blue"]);
        pattern
            .split('/')
            .map(|part| match part {
                ":filter" => filter,
                ":workspaceId" | ":id" => &space,
                ":taskId" => &task,
                ":teamId" => team,
                s if s.starts_with(':') => "sample",
                s => s,
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    /// The task on screen, else one whose conversation was read.
    fn thread_key(&mut self) -> Option<Key> {
        let path = self.read(|d| d.path.clone());
        if let Some(key) = Key::from_path(&path)
            && self.read(|d| d.threads.contains_key(&key))
        {
            return Some(key);
        }
        let mut keys = self.read(|d| d.threads.keys().cloned().collect::<Vec<_>>());
        keys.sort_by(|a, b| (&a.space, &a.id).cmp(&(&b.space, &b.id)));
        (!keys.is_empty()).then(|| self.dice.pick(&keys).clone())
    }

    fn message(&mut self) -> crate::model::Message {
        self.serial += 1;
        let words = "Compare the receiver clock with UTC and keep the raw values. ";
        let metadata = match self.dice.below(8) {
            0 => serde_json::json!({"type":"permission_request","tool_name":"Shell",
                "request_id":self.serial.to_string()}),
            1 => serde_json::json!({"type":"agent_notice","title":"Note","severity":"warning"}),
            2 => serde_json::json!({"type":"draft","thought":words}),
            _ => serde_json::Value::Null,
        };
        crate::records::message(Sent {
            id: Some(format!("day-{}", self.serial)),
            sender: Some(
                if self.dice.chance(35) {
                    "human"
                } else {
                    "agent"
                }
                .into(),
            ),
            text: Some(words.repeat(1 + self.dice.below(6))),
            metadata: (!metadata.is_null()).then_some(metadata),
            created_at: Some(chrono::Utc::now().to_rfc3339()),
            ..Default::default()
        })
    }

    fn call(&mut self) -> Arc<ToolCall> {
        self.serial += 1;
        let tool = *self.dice.pick(&["Read", "Shell", "Search", "Edit"]);
        Arc::new(ToolCall {
            id: Some(format!("day-call-{}", self.serial)),
            tool_name: Some(tool.into()),
            input_preview: Some(format!(r#"{{"command":"check {}"}}"#, self.serial)),
            status: Some((*self.dice.pick(&["completed", "failed", "in_progress"])).into()),
            created_at: Some(chrono::Utc::now().to_rfc3339()),
            ..Default::default()
        })
    }

    /// An agent is on a task that is open: the working line and its clock.
    fn work(&mut self) {
        let keys = self.read(|d| {
            d.board
                .tasks
                .iter()
                .map(|t| t.key.clone())
                .collect::<Vec<_>>()
        });
        if keys.is_empty() {
            return;
        }
        let key = self.dice.pick(&keys).clone();
        self.note(format!("work on {}/{}", key.space, key.id));
        let (id, space) = (key.id.clone(), key.space.clone());
        let asking = self.dice.chance(20);
        self.board(|board, _| {
            if let Some(task) = board.tasks.iter_mut().find(|t| t.key.id == id) {
                task.status = "ongoing".into();
            }
            if let Some(found) = board.spaces.iter_mut().find(|s| s.id == space) {
                found.connected = true;
                found.asking = asking;
            }
        });
        let path = format!("/tasks/active/{}/{}", key.space, key.id);
        self.change(|d, _| d.visit(path));
    }

    fn feed(&mut self) {
        let Some(key) = self.thread_key() else {
            return;
        };
        let (end, mut calls) = self.read(|d| {
            let t = &d.threads[&key];
            (t.messages.len(), t.trace.calls.clone())
        });
        if self.dice.chance(40) {
            // The worker sends the changed tail. The first message, the task
            // itself, is always there.
            let start = if end > 1 && self.dice.chance(15) {
                1 + self.dice.below(end - 1)
            } else {
                end
            };
            let new = self.dice.below(3).max(usize::from(end == 0));
            let changes = (0..new).map(|_| self.message()).collect();
            self.note(format!("messages from {start}"));
            self.deliver(Update::Feed(key, start, changes, calls));
        } else if self.dice.chance(60) {
            calls.push(self.call());
            self.note("tool call");
            self.deliver(Update::Feed(key, end, vec![], calls));
        } else if let Some(call) = calls.last().and_then(|c| c.id.clone()) {
            self.note("tool activity");
            let activity = serde_json::json!({"toolCallId":call,"status":"in_progress",
                "title":"Reading the export"});
            self.deliver(Update::ToolActivity(key, activity));
        }
    }

    fn toast(&mut self) {
        let path = self.dice.chance(60).then(|| {
            let key = self.read(|d| d.board.tasks.first().map(|t| t.key.clone()));
            key.map(|k| format!("/workspaces/{}/tasks/{}", k.space, k.id))
        });
        match self.dice.below(3) {
            0 => {
                self.note("plain toast");
                self.change(|d, _| d.toast = Some("Download failed".into()));
            }
            _ => {
                self.note("stream toast");
                let tone = *self.dice.pick(&["info", "success", "warning", "error"]);
                let lines = 1 + self.dice.below(8);
                self.deliver(Update::StreamToast(ui::overlay::Toast {
                    tone,
                    title: "Export".into(),
                    message: "Ready to take tasks. ".repeat(lines),
                    path: path.flatten(),
                    ..Default::default()
                }));
            }
        }
    }

    fn close_toast(&mut self) {
        let toasts = self.read(|d| {
            d.toasts
                .iter()
                .map(|(id, toast, _)| (*id, toast.path.clone()))
                .collect::<Vec<_>>()
        });
        if toasts.is_empty() {
            return;
        }
        let (id, path) = self.dice.pick(&toasts).clone();
        // A click on a card closes it and may open its page.
        let path = path.filter(|_| self.dice.chance(40));
        let all = self.dice.chance(25);
        self.note(if all {
            "close all toasts"
        } else {
            "close toast"
        });
        self.change(|d, _| {
            if all {
                for (id, ..) in &toasts {
                    d.remove_toast(*id);
                }
            } else {
                d.remove_toast(id);
            }
            if let Some(path) = path {
                d.visit(path);
            }
        });
    }

    fn agent(&mut self) {
        let spaces = self.read(|d| {
            d.board
                .spaces
                .iter()
                .map(|s| (s.id.clone(), s.connected))
                .collect::<Vec<_>>()
        });
        if spaces.is_empty() {
            return;
        }
        let (id, connected) = self.dice.pick(&spaces).clone();
        self.note(format!("agent {id} connected: {}", !connected));
        self.board(|board, _| {
            if let Some(space) = board.spaces.iter_mut().find(|s| s.id == id) {
                space.connected = !connected;
            }
        });
        self.deliver(Update::Presence(id, Some(connected), !connected, false));
    }

    fn records(&mut self) {
        self.note("board changes");
        self.serial += 1;
        let serial = self.serial;
        self.board(|board, dice| match dice.below(5) {
            0 if !board.tasks.is_empty() => {
                let at = dice.below(board.tasks.len());
                board.tasks[at].status =
                    (*dice.pick(&["notstarted", "ongoing", "blocked", "completed", "rejected"]))
                        .into();
            }
            1 if board.tasks.len() > 2 => {
                board.tasks.remove(dice.below(board.tasks.len()));
            }
            2 if board.tasks.len() < 60 => {
                let mut task = board.tasks.first().cloned().unwrap_or_default();
                task.key.id = format!("d{serial}");
                if !board.spaces.is_empty() {
                    task.key.space = dice.pick(&board.spaces).id.clone();
                }
                task.title = "A new task with a long title ".repeat(1 + dice.below(4));
                let at = board
                    .tasks
                    .binary_search_by(|v| task.key.id.cmp(&v.key.id))
                    .unwrap_or_else(|at| at);
                board.tasks.insert(at, task);
            }
            3 if board.spaces.len() < 14 => {
                let mut space = board.spaces.first().cloned().unwrap_or_default();
                space.id = format!("s{serial}");
                space.name = "Harbour".into();
                space.parent = String::new();
                board.spaces.push(space);
            }
            _ if board.spaces.len() > 2 => {
                board.spaces.remove(dice.below(board.spaces.len()));
            }
            _ => {}
        });
    }

    fn switch_account(&mut self) {
        let signed = self.read(|d| d.connection.signed);
        if signed && self.dice.chance(60) {
            let expired = self.dice.chance(30);
            self.note(format!("signed out, expired: {expired}"));
            self.deliver(Update::SignedOut(expired));
            return;
        }
        self.accounts += 1;
        let n = self.accounts;
        self.note(format!("signed in as account {n}"));
        let api = client::api::Api::new("http://127.0.0.1:9").unwrap();
        self.deliver(Update::Signed(
            format!("user-{n}"),
            format!("Person {n}"),
            api,
            if n % 2 == 0 { "demo" } else { "other" }.into(),
            Default::default(),
            None,
            vec!["teams".into(), "projects".into()],
            None,
        ));
        self.deliver(Update::Board(Board::demo()));
    }

    fn view(&mut self) {
        match self.dice.below(10) {
            0 => {
                let (w, h) = (
                    *self.dice.pick(&[420., 700., 820., 1050., 1280., 1680.]),
                    *self.dice.pick(&[520., 720., 860., 1080.]),
                );
                self.note(format!("window {w} x {h}"));
                self.cx.simulate_resize(size(px(w), px(h)));
            }
            1 => {
                self.note("theme");
                self.change(|d, _| d.dark = !d.dark);
            }
            2 => {
                let action = *self.dice.pick(&[
                    system::ActionId::ZoomIn,
                    system::ActionId::ZoomOut,
                    system::ActionId::ResetZoom,
                ]);
                self.note("zoom");
                self.change(|d, _| d.system_action(action));
            }
            3 => {
                self.note("side panel");
                self.change(|d, _| d.system_action(system::ActionId::ToggleSidePanel));
            }
            4 => {
                self.note("sidebar");
                let menu = self.dice.chance(50);
                self.change(|d, _| {
                    if menu {
                        d.menu = !d.menu;
                    } else {
                        d.collapsed = !d.collapsed;
                    }
                });
            }
            5 => {
                let tab = *self.dice.pick(&["Summary", "Content", "Diff"]);
                let (trajectory, hide) = (self.dice.chance(30), self.dice.chance(30));
                self.note(format!(
                    "tab {tab} trajectory {trajectory} tools hidden {hide}"
                ));
                let key = self.thread_key();
                self.change(|d, _| {
                    d.trajectory = trajectory;
                    d.hide_tools = hide;
                    if let Some(t) = key.and_then(|k| d.threads.get_mut(&k)) {
                        t.trace.tab = tab;
                    }
                });
            }
            6 => {
                let popup = [
                    None,
                    Some(Popup::Help),
                    Some(Popup::Workspaces),
                    Some(Popup::Machines),
                    Some(Popup::New),
                    Some(Popup::Profile),
                    Some(Popup::Projects),
                ];
                let popup = *self.dice.pick(&popup);
                self.note("menu");
                self.change(|d, _| d.popup = popup);
            }
            7 => {
                self.note("reload, contrast or text size");
                let what = self.dice.below(3);
                let text = *self.dice.pick(&[1., 1.25, 1.5]);
                self.change(|d, _| match what {
                    0 => d.system_action(system::ActionId::Reload),
                    1 => d.contrast = !d.contrast,
                    _ => d.text_scale = text,
                });
            }
            8 => {
                let scale = *self.dice.pick(&[1., 1.25, 2.]);
                self.note(format!("screen scale {scale}"));
                self.cx.simulate_scale_factor_change(scale);
            }
            _ => {
                let reduce = self.dice.chance(25);
                self.note(format!("reduced motion {reduce}"));
                self.cx.update(|_, cx| cx.set_reduce_motion(reduce));
            }
        }
    }

    fn input(&mut self) {
        let size = self.cx.update(|w, _| w.viewport_size());
        let position = point(
            px(self.dice.below(size.width.as_f32() as usize) as f32),
            px(self.dice.below(size.height.as_f32() as usize) as f32),
        );
        match self.dice.below(3) {
            0 => {
                self.note("pointer");
                self.cx
                    .simulate_mouse_move(position, None, Default::default());
            }
            1 => {
                self.note("scroll");
                let by = self.dice.below(800) as f32 - 400.;
                self.cx.simulate_event(ScrollWheelEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(0.), px(by))),
                    ..Default::default()
                });
            }
            _ => {
                let key =
                    *self
                        .dice
                        .pick(&["tab", "shift-tab", "escape", "up", "down", "pagedown"]);
                self.note(format!("key {key}"));
                self.cx.simulate_keystrokes(key);
            }
        }
    }

    fn server(&mut self) {
        let event = match self.dice.below(4) {
            0 => Update::Disconnected,
            1 => Update::Reconnected,
            2 => Update::Refresh,
            _ => Update::Notice("The file was saved.".into()),
        };
        self.note("server");
        self.deliver(event);
    }

    fn act(&mut self) {
        match self.dice.below(100) {
            0..18 => {
                let path = self.route();
                self.note(format!("open {path}"));
                self.change(|d, _| d.visit(path));
            }
            18..21 => {
                let forward = self.dice.chance(40);
                self.note("back or forward");
                self.change(|d, _| d.back(forward));
            }
            21..30 => self.toast(),
            30..37 => self.close_toast(),
            37..43 => self.agent(),
            43..49 => self.work(),
            49..62 => self.feed(),
            62..67 => self.records(),
            67..68 => self.switch_account(),
            68..80 => self.view(),
            80..90 => self.input(),
            90..93 => self.server(),
            _ => {
                let ms = *self.dice.pick(&[16, 100, 400, 1_000, 6_000, 20_000]);
                self.note(format!("{ms} ms pass"));
                self.cx.executor().advance_clock(Duration::from_millis(ms));
            }
        }
    }

    fn step(&mut self, step: usize) {
        self.trail.step = step;
        if self.dice.chance(3) {
            // A key press draws before what the last frame deferred has run.
            self.note("two frames at once");
            let app = self.app.clone();
            self.cx.update(|w, cx| {
                for _ in 0..2 {
                    app.update(cx, |_, cx| cx.notify());
                    w.draw(cx).clear(cx);
                    app.update(cx, |d, _| {
                        let ids: Vec<_> = d.toasts.iter().map(|t| t.0).collect();
                        ids.into_iter().for_each(|id| d.remove_toast(id));
                    });
                }
            });
        }
        // A deliberate key press can draw between two steps, as can a frame.
        if self.dice.chance(25) {
            self.act();
        }
        self.act();
        self.cx.run_until_parked();
        self.frames();
    }

    /// Time passes between two steps: countdowns tick and animations run, and
    /// most of those frames replay the cached page.
    fn frames(&mut self) {
        for _ in 0..self.dice.below(6) {
            let ms = *self.dice.pick(&[16, 50, 100, 120]);
            self.cx.executor().advance_clock(Duration::from_millis(ms));
            self.cx.update(|w, cx| w.simulate_next_frame(cx));
            self.cx.run_until_parked();
        }
    }

    fn look(&mut self, seen: &mut Seen) {
        let (toasts, signed, panel, task) = self.read(|d| {
            (
                !d.toasts.is_empty(),
                d.connection.signed,
                d.guest.is_some(),
                router::resolve(&d.path).main == "V026",
            )
        });
        seen.toasts += usize::from(toasts);
        seen.signed_out += usize::from(!signed);
        seen.panel += usize::from(panel);
        seen.tasks += usize::from(task);
        seen.working += usize::from(self.cx.debug_bounds("working").is_some());
    }
}

fn day(cx: &mut TestAppContext, seed: u64, steps: usize, seen: &mut Seen) {
    let mut dice = Dice(seed);
    let dark = dice.chance(50);
    // Accessibility cannot be turned off again, so only some days turn it on.
    let assistive = dice.chance(30).then(|| dice.below(steps.max(1)));
    let (root, cx) = cx.add_window_view(|_, cx| {
        let mut desktop = Desktop::new("/tasks/active".into(), true, dark);
        desktop.connection.signed = true;
        desktop.connection.user = "user-0".into();
        DesktopWindow(cx.new(|_| desktop))
    });
    cx.simulate_resize(size(px(1280.), px(860.)));
    let mut day = Day {
        app: root.read_with(cx, |r, _| r.0.clone()),
        cx,
        dice,
        trail: Trail {
            seed,
            step: 0,
            steps: VecDeque::new(),
        },
        serial: 0,
        accounts: 0,
    };
    day.cx.update(|w, _| w.activate_window());
    day.cx.run_until_parked();
    for step in 0..steps {
        if assistive == Some(step) {
            day.note("assistive technology starts");
            day.cx.simulate_accessibility_activation();
        }
        day.step(step);
        day.look(seen);
    }
    day.cx.update(|w, _| w.remove_window());
    day.cx.run_until_parked();
}

/// Each seed has an application of its own, so one seed repeats a failure.
fn days(seeds: std::ops::Range<u64>, steps: usize) -> Seen {
    let mut seen = Seen::default();
    for seed in seeds {
        let mut cx = TestAppContext::single();
        day(&mut cx, seed, steps, &mut seen);
        cx.quit();
    }
    seen
}

#[test]
fn a_day_of_use_does_not_panic() {
    let seen = days(0..4, 300);
    // The run is worth nothing if it no longer gets to these.
    for (state, frames) in [
        ("toasts", seen.toasts),
        ("a working agent", seen.working),
        ("signed out", seen.signed_out),
        ("the side panel", seen.panel),
        ("a task page", seen.tasks),
    ] {
        assert!(frames > 20, "only {frames} of 1200 steps showed {state}");
    }
}

#[test]
#[ignore = "the long run, by command"]
fn long_day() {
    let number = |s: &str| s.trim().parse::<u64>().expect("a number");
    let seeds = std::env::var("DAY_SEEDS").unwrap_or_else(|_| "0..50".into());
    let (from, to) = seeds.split_once("..").expect("DAY_SEEDS is from..to");
    let steps = std::env::var("DAY_STEPS").map_or(2000, |s| number(&s));
    for seed in number(from)..number(to) {
        days(seed..seed + 1, steps as usize);
        println!("seed {seed}: {steps} steps");
    }
}
