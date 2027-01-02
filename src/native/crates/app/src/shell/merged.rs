// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A successful workspace read can name the workspace that absorbed it.
use super::*;
use crate::conversation::Pending;

fn panel_page(server: &str, page: &str, old: &str, into: &str) -> Option<String> {
    if server.is_empty() {
        return None;
    }
    let base = server.trim_end_matches('/');
    let mut path = page.strip_prefix(base)?.to_owned();
    router::replace_workspace(&mut path, old, into).then(|| format!("{base}{path}"))
}

impl Desktop {
    pub(super) fn move_task(
        &mut self,
        from: Key,
        into: String,
        sent: bool,
        cx: &mut Context<Self>,
    ) {
        if self.connection.leaving
            || from.space == into
            || into.is_empty()
            || !into
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || self.connection.merged.contains_key(&into)
        {
            return;
        }
        let shown = self.task_shown();
        let here = shown.as_ref() == Some(&from);
        let to = Key {
            id: from.id.clone(),
            space: into.clone(),
        };
        // Only a response to our own send identifies an automatic fork.
        // The account event can arrive first, including in another window.
        if sent && (here || shown.as_ref() == Some(&to)) {
            self.toast = Some(
                "The agent is on another task, so this one goes on in a fork of its own.".into(),
            );
        }
        if self.connection.moved.contains_key(&from) {
            return;
        }
        self.connection.moved.remove(&to);
        for (key, target) in &mut self.connection.moved {
            if key.id == from.id && *target == from.space {
                target.clone_from(&into);
            }
        }
        self.connection.moved.insert(from.clone(), into.clone());
        self.connection
            .drafts
            .relocate(&from.space, &into, Some(&from.id));
        self.merge_threads(&from.space, &into, Some(&from.id), cx);
        self.pages.refresh();
        if here {
            if self.connection.by_hand.contains(&from)
                && let Some((board, _)) = self.path.split_once("/chat/")
            {
                self.path = board.to_owned();
            } else {
                router::replace_workspace(&mut self.path, &from.space, &into);
            }
            self.route_changed();
        }
    }

    pub(super) fn resolve_workspace(&mut self, id: String) {
        self.connection.resolving = Some(id.clone());
        self.dispatch(Command::Open(None));
        self.dispatch(Command::ResolveWorkspace(id));
    }

    pub(crate) fn merge_workspace(
        &mut self,
        old: &str,
        into: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        // Keep aliases flat and local to this login. A repeated, circular or
        // late response cannot put a retired address back into navigation.
        if old == into
            || old.is_empty()
            || into.is_empty()
            || ![old, into].iter().all(|id| {
                id.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            })
            || self.connection.leaving
            || self.connection.merged.contains_key(old)
            || self.connection.merged.contains_key(into)
            || !router::replace_workspace(&mut self.path, old, into)
        {
            return false;
        }
        for target in self.connection.merged.values_mut() {
            if target == old {
                *target = into.into();
            }
        }
        self.connection.merged.insert(old.into(), into.into());
        self.history.merge_workspace(old, into);
        for path in self.connection.last_pages.values_mut() {
            router::replace_workspace(path, old, into);
        }
        self.work.merge_workspace(old, into, cx);
        self.connection.drafts.merge_workspace(old, into);
        for space in self.connection.moved.values_mut() {
            if space == old {
                *space = into.into();
            }
        }
        self.merge_threads(old, into, None, cx);
        let server = cx
            .try_global::<terminal::SessionClient>()
            .map_or_else(|| self.profile_server(), |s| s.0.server())
            .to_owned();
        if let Some(page) = panel_page(&server, &self.connection.drafts.browser.page, old, into) {
            self.connection
                .drafts
                .browser_changed(&guest::BrowserChange::Loaded(page));
        }
        if let Some(panel) = &self.guest
            && self.panel_url.is_none()
            && self.connection.login.is_none()
            && !panel.read(cx).attachment()
            && let Some(page) = panel_page(&server, panel.read(cx).page(), old, into)
        {
            panel.update(cx, |p, cx| p.replace_page(page, cx));
        }
        self.dispatch(Command::MergedWorkspace(old.into(), into.into()));
        self.pages.refresh();
        self.route_changed();
        true
    }

    fn merge_threads(&mut self, old: &str, into: &str, task: Option<&str>, cx: &mut Context<Self>) {
        let keys: HashSet<_> = self
            .threads
            .keys()
            .filter(|k| (k.space == old || k.space == into) && task.is_none_or(|id| id == k.id))
            .map(|k| k.id.clone())
            .collect();
        for id in keys {
            let from = Key {
                space: old.into(),
                id: id.clone(),
            };
            let key = Key {
                space: into.into(),
                id,
            };
            let mut source = self.threads.remove(&from).unwrap_or_default();
            let target = self.threads.entry(key.clone()).or_default();
            target.delivering |= source.delivering;
            target.uploads.append(&mut source.uploads);
            if let Some((step, editor)) = source.chat.comment.take() {
                if let Some((_, other)) = &target.chat.comment {
                    let mut text = other.read(cx).value().to_owned();
                    crate::drafts::append_text(&mut text, editor.read(cx).value());
                    other.update(cx, |e, cx| e.set_value(&text, cx));
                } else {
                    target.chat.comment = Some((step, editor));
                }
            }
            if target.chat.pinned.is_none() {
                target.chat.pinned = source.chat.pinned.take();
            }
            target.chat.collapsed.extend(source.chat.collapsed);
            if target.editor.is_none() {
                target.editor = source.editor.take();
            }
            if let Some(editor) = &target.editor {
                if target.chat.pinned.is_none()
                    && target.chat.collapsed.is_empty()
                    && let Some(saved) = self
                        .connection
                        .drafts
                        .take(&crate::conversation::Chat::storage(&key))
                {
                    target.chat.restore(&saved);
                }
                let mut text = editor.read(cx).value().to_owned();
                if let Some(other) = &source.editor {
                    crate::drafts::append_text(&mut text, other.read(cx).value());
                }
                if let Some(saved) = self.connection.drafts.take(&key) {
                    crate::drafts::append_text(&mut text, &saved);
                }
                target.empty = text.is_empty();
                editor.update(cx, |e, cx| {
                    if e.value() != text {
                        e.set_value(&text, cx);
                    }
                    e.attachments = target.uploads.iter().map(Upload::name).collect();
                    cx.notify();
                });
                self.connection.drafts.write(&key, &text);
            }
            // Keep the sending head locked until its original POST finishes.
            // An echo can hide it in the meantime, but cannot advance the queue.
            let queue = &mut target.chat.queue;
            if source.chat.queue.sending {
                std::mem::swap(queue, &mut source.chat.queue);
            }
            queue.posted.append(&mut source.chat.queue.posted);
            let saved = self.connection.drafts.take_queue(&key);
            if queue.items.is_empty()
                && source.chat.queue.items.is_empty()
                && source.chat.delayed.is_none()
                && saved.is_empty()
            {
                continue;
            }
            // A restored and a live copy can overlap after a restart. Keep the
            // live editor and never enqueue the same client key twice.
            let mut seen: HashSet<_> = queue.items.iter().map(|p| p.key.clone()).collect();
            queue.items.extend(
                source
                    .chat
                    .queue
                    .items
                    .into_iter()
                    .filter(|p| seen.insert(p.key.clone())),
            );
            if let Some(delay) = source.chat.delayed {
                queue
                    .items
                    .push(Pending::new(delay.text, delay.files, false));
            }
            queue.restore(
                saved
                    .into_iter()
                    .filter(|s| s.key.is_empty() || seen.insert(s.key.clone()))
                    .collect(),
            );
            queue.relocating = task.is_some();
            queue.working = true;
            self.keep_queue(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::Update;

    #[gpui::test]
    fn moved_task_drains_once_when_both_the_history_and_post_have_arrived(
        cx: &mut gpui::TestAppContext,
    ) {
        for answer_first in [false, true] {
            let app = cx.new(|_| Desktop::new("/tasks/active/w3/t3".into(), true, false));
            app.update(cx,|d,cx|{
                let rx=d.connection.record_commands();
                let old=d.task_shown().unwrap();
                let q=&mut d.threads.entry(old.clone()).or_default().chat.queue;
                q.items.push(Pending::new("sending".into(),vec![],true));
                q.items.push(Pending::new("waiting".into(),vec![Upload::File("notes.txt".into())],false));
                let (_,_,client_key)=q.next().unwrap();
                d.stream_update(Update::TaskMoved(old.clone(),"w1".into(),false),cx);
                let key=d.task_shown().unwrap();
                d.board.tasks.iter_mut().find(|t| t.key==old).unwrap().key=key.clone();
                if answer_first {
                    d.stream_update(Update::QueueResult(old.clone(),None),cx);
                }
                let echo=Message {client_key,..Default::default()};
                d.stream_update(Update::Feed(key.clone(),0,vec![echo],Default::default()),cx);
                let ready=|| Update::TaskRead(key.clone(),Some(client::live::DetailRead::Loaded));
                if !answer_first { d.stream_update(ready(),cx); }
                assert!(!std::iter::from_fn(||rx.try_recv().ok()).any(|c|matches!(c,Command::Queued(..))));
                if answer_first { d.stream_update(ready(),cx); }
                else { d.stream_update(Update::QueueResult(old,None),cx); }
                d.stream_update(ready(),cx);
                let mut sent=std::iter::from_fn(||rx.try_recv().ok()).filter(|c|matches!(c,Command::Queued(..)));
                assert!(matches!(sent.next(),Some(Command::Queued(k,text,files,_)) if k==key && text=="waiting" && files.len()==1));
                assert!(sent.next().is_none());
            });
        }
    }

    #[gpui::test]
    fn moved_task_keeps_the_inflight_head_until_its_own_answer(cx: &mut gpui::TestAppContext) {
        for echo_first in [false, true] {
            for success in [false, true] {
                let app =
                    cx.new(|_| Desktop::new("/tasks/active/w3/t3?ref=w3#row".into(), true, false));
                app.update(cx, |d, cx| {
                    let old = d.task_shown().unwrap();
                    let key = Key {
                        space: "fork".into(),
                        id: old.id.clone(),
                    };
                    let rx = d.connection.record_commands();
                    let thread = d.threads.entry(old.clone()).or_default();
                    thread.uploads.push(Upload::File("draft.txt".into()));
                    let q = &mut thread.chat.queue;
                    let mut first = Pending::new(
                        "in flight".into(),
                        vec![Upload::File("file.txt".into())],
                        true,
                    );
                    first.key = "client".into();
                    q.items.push(first);
                    q.working = false;
                    q.next().unwrap();
                    let mut held = Pending::new("next".into(), vec![], false);
                    held.held = true;
                    q.items.push(held);
                    d.stream_update(Update::TaskMoved(old.clone(), "fork".into(), false), cx);
                    assert_eq!(d.path, "/tasks/active/fork/t3?ref=w3#row");
                    assert_eq!(d.threads[&key].uploads.len(), 1);
                    assert!(d.threads[&key].chat.queue.sending);
                    d.stream_update(
                        Update::TaskRead(old.clone(), Some(client::live::DetailRead::Gone)),
                        cx,
                    );
                    assert!(!d.threads.contains_key(&old));
                    if echo_first {
                        let echo = Message {
                            client_key: "client".into(),
                            ..Default::default()
                        };
                        d.stream_update(
                            Update::Feed(key.clone(), 0, vec![echo], Default::default()),
                            cx,
                        );
                        assert!(d.threads[&key].chat.queue.echoed);
                    }
                    if success {
                        d.stream_update(Update::TaskMoved(old.clone(), "fork".into(), true), cx);
                        assert!(d.toast.as_ref().unwrap().contains("fork of its own"));
                        d.stream_update(Update::QueueResult(old, None), cx);
                    } else {
                        d.stream_update(Update::QueueRefused(old, "refused".into()), cx);
                    }
                    let q = &d.threads[&key].chat.queue;
                    assert!(!q.sending);
                    assert_eq!(q.items.len(), if success || echo_first { 1 } else { 2 });
                    assert_eq!(q.items.last().unwrap().text, "next");
                    assert!(q.items.iter().all(|i| i.held));
                    if !success && !echo_first {
                        assert_eq!(q.items[0].files.len(), 1);
                    }
                    assert!(
                        !std::iter::from_fn(|| rx.try_recv().ok())
                            .any(|c| matches!(c, Command::Queued(..)))
                    );
                });
            }
        }
    }

    #[gpui::test]
    fn moved_task_routes_are_local_to_the_window_and_follow_only_that_task(
        cx: &mut gpui::TestAppContext,
    ) {
        let path = "/workspaces/w3/board/chat/t3";
        let first = cx.new(|_| Desktop::new(path.into(), true, false));
        let second = cx.new(|_| Desktop::new(path.into(), true, false));
        let key = Key::from_path(path).unwrap();
        first.update(cx, |d, cx| {
            d.connection.by_hand.insert(key.clone());
            d.stream_update(Update::TaskMoved(key.clone(), "fork".into(), false), cx);
            assert_eq!(d.path, "/workspaces/w3/board");
            d.stream_update(
                Update::Answered(key.clone(), actions::Change::Move("fork".into()), Ok(())),
                cx,
            );
            assert!(d.connection.by_hand.is_empty());
            d.visit("/tasks/active/w3/other".into());
            assert_eq!(d.path, "/tasks/active/w3/other");
            d.visit(system::route("agentrq-tauri://workspaces/w3/tasks/t3?source=w3#row").unwrap());
            assert_eq!(d.path, "/workspaces/fork/tasks/t3?source=w3#row");
            d.back(false);
            d.back(true);
            assert_eq!(d.task_shown().unwrap().space, "fork");
        });
        second.update(cx, |d, cx| {
            assert_eq!(d.path, path);
            d.stream_update(Update::TaskMoved(key.clone(), "bad/path".into(), false), cx);
            assert_eq!(d.path, path);
            d.stream_update(Update::TaskMoved(key, "fork".into(), false), cx);
            assert_eq!(d.path, "/workspaces/fork/board/chat/t3");
            let fork = d.task_shown().unwrap();
            d.visit("/settings".into());
            d.stream_update(Update::TaskMoved(fork, "next".into(), false), cx);
            assert_eq!(d.path, "/settings");
            d.back(false);
            assert_eq!(d.path, "/workspaces/next/board/chat/t3");
            d.visit("/teams/group/tasks/active/w3/t3".into());
            assert_eq!(d.path, "/teams/group/tasks/active/next/t3");
        });
    }

    #[gpui::test]
    fn merged_workspace_replaces_history_and_rejects_stale_or_circular_answers(
        cx: &mut gpui::TestAppContext,
    ) {
        let app = cx.new(|_| Desktop::new("/workspaces/old?ref=old#row".into(), false, false));
        app.update(cx, |d, cx| {
            let commands = d.connection.record_commands();
            d.connection.signed = true;
            d.visit("/tasks/all/old/t".into());
            assert_eq!(d.connection.resolving.as_deref(), Some("old"));
            d.visit("/settings".into());
            d.stream_update(
                Update::ResolvedWorkspace("old".into(), Some("w".into())),
                cx,
            );
            assert_eq!(d.path, "/settings");
            assert!(!d.merge_workspace("old", "w", cx));
            d.back(false);
            d.stream_update(
                Update::ResolvedWorkspace("old".into(), Some("old".into())),
                cx,
            );
            assert!(d.connection.resolving.is_none());
            d.connection
                .last_pages
                .insert("team".into(), "/teams/team/kanban/chat/old/t".into());
            for bad in ["", "../escape", "old", "w?x", "/tasks"] {
                assert!(!d.merge_workspace("old", bad, cx));
            }
            assert!(d.merge_workspace("old", "w", cx));
            assert_eq!(
                d.connection.last_pages["team"],
                "/teams/team/kanban/chat/w/t"
            );
            assert_eq!(d.path, "/tasks/all/w/t");
            assert!(!d.merge_workspace("w", "old", cx));
            assert!(d.merge_workspace("w", "final", cx));
            assert_eq!(d.history.previous(), Some("/workspaces/final?ref=old#row"));
            d.back(false);
            d.back(true);
            assert_eq!(d.path, "/tasks/all/final/t");
            d.visit(system::route("agentrq-tauri://workspaces/old/tasks/t?x=old#m").unwrap());
            assert_eq!(d.path, "/workspaces/final/tasks/t?x=old#m");
            assert!(
                std::iter::from_fn(|| commands.try_recv().ok())
                    .any(|c| matches!(c,Command::Open(Some(k)) if k.space=="final" && k.id=="t"))
            );
            d.stream_update(Update::SignedOut(false), cx);
            assert!(d.connection.merged.is_empty());
        });
    }

    #[gpui::test]
    fn merged_workspace_disappears_while_the_task_is_open(cx: &mut gpui::TestAppContext) {
        let app = cx.new(|_| Desktop::new("/tasks/all/w3/t3".into(), false, false));
        app.update(cx, |d, cx| {
            let rx = d.connection.record_commands();
            d.connection.signed = true;
            d.board = Board::demo();
            let mut next = Board::demo();
            next.spaces.retain(|s| s.id != "w3");
            d.stream_update(Update::Board(next), cx);
            assert_eq!(d.connection.resolving.as_deref(), Some("w3"));
            assert!(
                std::iter::from_fn(|| rx.try_recv().ok())
                    .any(|c| matches!(c,Command::ResolveWorkspace(id) if id=="w3"))
            );
            d.stream_update(
                Update::ResolvedWorkspace("w3".into(), Some("w1".into())),
                cx,
            );
            assert_eq!(d.path, "/tasks/all/w1/t3");
            assert!(d.connection.resolving.is_none());
        });
    }

    #[gpui::test]
    fn merged_workspace_routes_the_next_edit_and_the_queue_to_the_survivor(
        cx: &mut gpui::TestAppContext,
    ) {
        let root = std::env::temp_dir().join(format!("merge-edit-{}", getrandom::u64().unwrap()));
        let local =
            || client::local::Local::open(&root, "p", "https://test.invalid", "user", "").unwrap();
        let (out, _) = async_channel::unbounded();
        let (app, win) = cx.add_window_view(|_, _| {
            let mut d = Desktop::new("/tasks/active/w3/t3".into(), true, false);
            let mut store = local();
            store.settings.drafts.insert("w1:t3".into(), "saved".into());
            store.settings.queues.insert(
                "w1:t3".into(),
                vec![serde_json::json!({"key":"same","text":"queued","held":true})],
            );
            d.connection.drafts = crate::drafts::Drafts::start(store, out);
            d
        });
        let old = Key::from_path("/tasks/active/w3/t3").unwrap();
        let key = Key::from_path("/tasks/active/w1/t3").unwrap();
        win.update(|w, cx| {
            w.draw(cx).clear(cx);
            let field = app.read(cx).threads[&old].editor.clone().unwrap();
            w.focus(&field.focus_handle(cx), cx);
        });
        win.simulate_input("keep this");
        win.update(|_, cx| {
            app.update(cx, |d, cx| {
                d.board
                    .spaces
                    .iter_mut()
                    .find(|s| s.id == "w3")
                    .unwrap()
                    .send_delay = 30;
                d.dispatch_reply(&old, "countdown".into(), vec![], cx);
                let t = d.threads.get_mut(&old).unwrap();
                assert!(t.chat.delayed.is_some());
                t.uploads.push(Upload::File("draft.txt".into()));
                let mut pending = Pending::new("queued".into(), vec![], false);
                pending.held = true;
                pending.key = "same".into();
                let id = pending.key.clone();
                t.chat.queue.items.push(pending);
                d.keep_queue(&old);
                assert!(d.merge_workspace("w3", "w1", cx));
                d.stream_update(Update::Feed(old.clone(), 0, vec![], Default::default()), cx);
                d.stream_update(Update::TaskRead(old.clone(), None), cx);
                assert!(!d.threads.contains_key(&old));
                let thread = &d.threads[&key];
                assert_eq!(thread.uploads.len(), 1);
                assert!(thread.chat.queue.items[0].held);
                assert_eq!(thread.chat.queue.items[0].key, id);
                assert_eq!(thread.chat.queue.items.len(), 2);
                assert_eq!(thread.chat.queue.items[1].text, "countdown");
                let editor = thread.editor.as_ref().unwrap();
                assert_eq!(editor.read(cx).value(), "keep this\n\nsaved");
                editor.update(cx, |e, cx| {
                    cx.emit(ui::editor::EditorEvent::RemoveAttachment(0));
                    e.set_value("still typing", cx);
                    cx.emit(ui::editor::EditorEvent::Changed);
                });
            })
        });
        win.update(|_, cx| {
            app.update(cx, |d, _| {
                assert!(d.threads[&key].uploads.is_empty());
                d.connection.drafts = Default::default();
            })
        });
        let saved = local().settings;
        assert_eq!(saved.drafts["w1:t3"], "still typing");
        assert!(!saved.drafts.contains_key("w3:t3"));
        assert_eq!(saved.queues["w1:t3"][0]["text"], "queued");
        assert_eq!(saved.queues["w1:t3"][1]["text"], "countdown");
        assert!(!saved.queues.contains_key("w3:t3"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui::test]
    fn merged_workspace_joins_both_open_composers_and_comments(cx: &mut gpui::TestAppContext) {
        let app = cx.new(|_| Desktop::new("/tasks/active/old/t".into(), true, false));
        app.update(cx, |d, cx| {
            for (space, text) in [("old", "second"), ("w", "first")] {
                let thread = d
                    .threads
                    .entry(Key {
                        space: space.into(),
                        id: "t".into(),
                    })
                    .or_default();
                let mut field = || {
                    cx.new(|cx| {
                        let mut e = ui::editor::Editor::new(
                            ui::editor::Mode::Composer,
                            "",
                            theme::LIGHT,
                            cx,
                        );
                        e.set_value(text, cx);
                        e
                    })
                };
                thread.editor = Some(field());
                thread.chat.comment = Some(("Step".into(), field()));
            }
            assert!(d.merge_workspace("old", "w", cx));
            let t = &d.threads[&Key::from_path(&d.path).unwrap()];
            assert_eq!(
                t.editor.as_ref().unwrap().read(cx).value(),
                "first\n\nsecond"
            );
            assert_eq!(
                t.chat.comment.as_ref().unwrap().1.read(cx).value(),
                "first\n\nsecond"
            );
        });
    }

    #[gpui::test]
    fn merged_workspace_updates_only_the_signed_in_browser_page(cx: &mut gpui::TestAppContext) {
        let base = "https://test.invalid/app";
        for page in [
            "https://test.invalid/app2/workspaces/a",
            "https://other.invalid/app/workspaces/a",
            "https://test.invalid/app/settings?workspace=a",
        ] {
            assert!(panel_page(base, page, "a", "b").is_none());
        }
        let (app, win) = cx.add_window_view(|_, cx| {
            cx.set_global(terminal::SessionClient(
                client::api::Api::new(base).unwrap(),
            ));
            let mut d = Desktop::new("/workspaces/a".into(), true, false);
            d.panel = true;
            d.connection.drafts.browser.page = format!("{base}/workspaces/a/tasks/t?q=a");
            d
        });
        win.simulate_resize(gpui::size(px(1280.), px(720.)));
        win.update(|w, cx| w.draw(cx).clear(cx));
        win.update(|_, cx| {
            app.update(cx, |d, cx| {
                assert!(d.merge_workspace("a", "b", cx));
                let wanted = format!("{base}/workspaces/b/tasks/t?q=a");
                assert_eq!(d.connection.drafts.browser.page, wanted);
                assert_eq!(d.guest.as_ref().unwrap().read(cx).page(), wanted);
                assert!(d.panel);
            })
        });
    }
}
