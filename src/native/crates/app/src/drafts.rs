// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The disk writer is independent of the live connection. It drains on profile
//! changes, so an expired session or a slow upload cannot lose the last edit.
//! Messages not yet on the server are kept the same way, in the shape the web
//! app stores them, which is also the one brought over from earlier releases.
use crate::{
    model::{Key, Upload},
    worker::{self, Update},
};
use client::{api::Result, local::Local, routes::AuthenticatedUser, session::Session};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc,
    thread,
};

/// A message still to reach the server, as it is kept across restarts.
pub struct Saved {
    /// Names the message to the server; empty for one never queued.
    pub key: String,
    pub text: String,
    pub files: Vec<Upload>,
    /// Kept back until its own Send Now.
    pub held: bool,
}

impl Saved {
    fn value(self) -> Value {
        let atts: Vec<Value> = self
            .files
            .into_iter()
            .map(|file| {
                let name = file.name();
                let path = match &file {
                    Upload::File(path) => Some(path.clone()),
                    _ => None,
                };
                match worker::encode_files(vec![file]) {
                    Ok(mut read) => {
                        let read = read.remove(0);
                        json!({"filename": name, "mimeType": read.mime_type, "data": read.data})
                    }
                    // One that cannot be read now is looked for again at send.
                    Err(_) => json!({"filename": name, "path": path}),
                }
            })
            .collect();
        // Earlier releases know only `refused`, so a held one is both.
        json!({"key": self.key, "text": self.text, "atts": atts,
            "held": self.held, "refused": self.held})
    }

    fn held(value: &Value) -> bool {
        // The web names the Stop that held one, so any text counts.
        value["held"] == true
            || value["held"].as_str().is_some_and(|s| !s.is_empty())
            || value["refused"] == true
    }

    pub(crate) fn read(value: &Value) -> Option<Self> {
        let text = value["text"].as_str()?.to_owned();
        let files = value["atts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|att| {
                let name = att["filename"].as_str().unwrap_or("file").to_owned();
                match att["data"].as_str() {
                    Some(data) => Some(Upload::Stored {
                        name,
                        mime: att["mimeType"]
                            .as_str()
                            .unwrap_or("application/octet-stream")
                            .to_owned(),
                        data: data.into(),
                    }),
                    None => att["path"].as_str().map(|path| Upload::File(path.into())),
                }
            })
            .collect();
        Some(Self {
            key: value["key"].as_str().unwrap_or_default().to_owned(),
            text,
            files,
            held: Self::held(value),
        })
    }
}

const TASK_FOLDS: &str = "agentrq:tasksFoldedSections";
const BROWSER: &str = "side-panel";

#[derive(Default, Debug, PartialEq, Clone)]
pub struct Browser {
    pub open: bool,
    pub full: bool,
    pub width: Option<f32>,
    pub page: String,
}
impl Browser {
    fn read(value: &str) -> Self {
        let data = serde_json::from_str::<Value>(value).unwrap_or_default();
        Self {
            open: data["open"] == true,
            full: data["full"] == true,
            width: data["width"]
                .as_f64()
                .map(|v| v as f32)
                .filter(|v| v.is_finite()),
            page: data["page"]
                .as_str()
                .filter(|url| guest::restorable_page(url))
                .unwrap_or_default()
                .to_owned(),
        }
    }
}
pub(crate) enum Write {
    Browser(Browser),
    TaskFolds(BTreeSet<String>),
    Merge(String, String, Option<String>),
    Draft(String, String),
    Queue(String, Vec<Saved>),
}

#[derive(Default)]
pub struct Drafts {
    pub browser: Browser,
    task_folds: BTreeSet<String>,
    initial: BTreeMap<String, String>,
    /// Index before editors and background sends take their saved state.
    addresses: BTreeMap<String, BTreeSet<String>>,
    queues: BTreeMap<String, Vec<Value>>,
    /// Messages waiting in this person's other accounts.
    elsewhere: usize,
    writer: Option<std::sync::Arc<mpsc::Sender<Write>>>,
    join: Option<thread::JoinHandle<()>>,
}
impl Drop for Drafts {
    fn drop(&mut self) {
        self.writer.take();
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}
impl Drafts {
    pub fn open(
        root: &std::path::Path,
        session: &Session,
        user: &AuthenticatedUser,
        events: async_channel::Sender<Update>,
    ) -> Result<Self> {
        let (owner, account) = client::local::person(user);
        let server = session.api.server();
        let local = Local::open(root, &session.id, server, owner, account)?;
        Ok(Self::start(local, events))
    }
    pub(crate) fn start(mut local: Local, events: async_channel::Sender<Update>) -> Self {
        let browser = local
            .settings
            .preferences
            .get(BROWSER)
            .map(|data| Browser::read(data))
            .unwrap_or_default();
        let task_folds = local
            .settings
            .preferences
            .get(TASK_FOLDS)
            .and_then(|data| serde_json::from_str(data).ok())
            .unwrap_or_default();
        let initial = local.settings.drafts.clone();
        let queues = local.settings.queues.clone();
        let mut addresses = BTreeMap::<String, BTreeSet<String>>::new();
        for key in initial.keys().chain(queues.keys()) {
            if let Some((space, id)) = key.strip_prefix("cards:").unwrap_or(key).split_once(':') {
                addresses.entry(id.into()).or_default().insert(space.into());
            }
        }
        let elsewhere = local.queued_elsewhere();
        let (writer, rx) = mpsc::channel::<Write>();
        let join = thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                for write in std::iter::once(first).chain(rx.try_iter()) {
                    match write {
                        Write::Merge(old, into, task) => {
                            let settings = &mut local.settings;
                            merge_saved(
                                &mut settings.drafts,
                                &mut settings.queues,
                                &old,
                                &into,
                                task.as_deref(),
                            );
                        }
                        Write::TaskFolds(ids) => {
                            local
                                .settings
                                .preferences
                                .insert(TASK_FOLDS.into(), json!(ids).to_string());
                        }
                        Write::Browser(state) => {
                            let value = serde_json::json!({"open":state.open,"full":state.full,"width":state.width,"page":state.page});
                            local
                                .settings
                                .preferences
                                .insert(BROWSER.into(), value.to_string());
                        }
                        Write::Draft(id, value) if value.is_empty() => {
                            local.settings.drafts.remove(&id);
                        }
                        Write::Draft(id, value) => {
                            local.settings.drafts.insert(id, value);
                        }
                        Write::Queue(id, items) if items.is_empty() => {
                            local.settings.queues.remove(&id);
                        }
                        Write::Queue(id, items) => {
                            let items = items.into_iter().map(Saved::value).collect();
                            local.settings.queues.insert(id, items);
                        }
                    }
                }
                if let Err(error) = local.save() {
                    let _ = events
                        .try_send(Update::Notice(format!("Draft could not be saved. {error}")));
                }
            }
        });
        Self {
            browser,
            task_folds,
            initial,
            addresses,
            queues,
            elsewhere,
            writer: Some(writer.into()),
            join: Some(join),
        }
    }
    pub fn section_folded(&self, id: &str) -> bool {
        self.task_folds.contains(id)
    }
    pub fn toggle_section(&mut self, id: &str) {
        if !self.task_folds.remove(id) {
            self.task_folds.insert(id.into());
        }
        if let Some(writer) = &self.writer {
            let _ = writer.send(Write::TaskFolds(self.task_folds.clone()));
        }
    }
    pub fn browser_open(&mut self, open: bool) {
        if self.browser.open != open {
            self.browser.open = open;
            self.save_browser();
        }
    }
    pub fn browser_changed(&mut self, change: &guest::BrowserChange) {
        match change {
            guest::BrowserChange::Loaded(page) if *page != self.browser.page => {
                self.browser.page.clone_from(page)
            }
            guest::BrowserChange::Layout(width, full)
                if (*width, *full) != (self.browser.width, self.browser.full) =>
            {
                (self.browser.width, self.browser.full) = (*width, *full)
            }
            _ => return,
        }
        self.save_browser();
    }
    fn save_browser(&self) {
        if let Some(writer) = &self.writer {
            let _ = writer.send(Write::Browser(self.browser.clone()));
        }
    }
    pub fn launches(&self) -> crate::agent_picker::Launches {
        crate::agent_picker::Launches {
            data: self
                .initial
                .get("agent-launches")
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_default(),
            writer: self
                .writer
                .as_ref()
                .map(std::sync::Arc::downgrade)
                .unwrap_or_default(),
        }
    }
    pub fn merge_workspace(&mut self, old: &str, into: &str) {
        self.relocate(old, into, None);
    }
    pub fn relocate(&mut self, old: &str, into: &str, task: Option<&str>) {
        merge_saved(&mut self.initial, &mut self.queues, old, into, task);
        // One writer operation after all earlier keystrokes, before edits
        // from the new address. The file is replaced atomically.
        if let Some(writer) = &self.writer {
            let _ = writer.send(Write::Merge(
                old.into(),
                into.into(),
                task.map(str::to_owned),
            ));
        }
    }
    pub fn take_addresses(&mut self, id: &str) -> BTreeSet<String> {
        self.addresses.remove(id).unwrap_or_default()
    }
    pub fn take(&mut self, k: &Key) -> Option<String> {
        self.initial.remove(&format!("{}:{}", k.space, k.id))
    }
    pub fn write(&self, k: &Key, value: &str) {
        if let Some(writer) = &self.writer {
            let _ = writer.send(Write::Draft(format!("{}:{}", k.space, k.id), value.into()));
        }
    }
    /// How many queued messages no task on screen has taken yet.
    pub fn waiting(&self) -> usize {
        self.elsewhere + self.queues.values().map(Vec::len).sum::<usize>()
    }
    /// Only queues with an automatic send need history before a page visit.
    pub fn pending(&self) -> Vec<Key> {
        self.queues
            .iter()
            .filter_map(|(key, items)| {
                let (space, id) = key.split_once(':')?;
                items
                    .iter()
                    .any(|item| item["text"].is_string() && !Saved::held(item))
                    .then(|| Key {
                        space: space.into(),
                        id: id.into(),
                    })
            })
            .collect()
    }

    /// What was still queued for a task when the app last ran, once.
    pub fn take_queue(&mut self, k: &Key) -> Vec<Saved> {
        self.queues
            .remove(&format!("{}:{}", k.space, k.id))
            .unwrap_or_default()
            .iter()
            .filter_map(Saved::read)
            .collect()
    }
    pub fn write_queue(&self, k: &Key, items: Vec<Saved>) {
        if let Some(writer) = &self.writer {
            let _ = writer.send(Write::Queue(format!("{}:{}", k.space, k.id), items));
        }
    }
}
pub(crate) fn append_text(text: &mut String, other: &str) {
    if !other.is_empty() && text != other {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(other);
    }
}

fn merge_saved(
    drafts: &mut BTreeMap<String, String>,
    queues: &mut BTreeMap<String, Vec<Value>>,
    old: &str,
    into: &str,
    task: Option<&str>,
) {
    let matches = |key: &str, prefix: &str| {
        key.strip_prefix(prefix)
            .is_some_and(|id| task.is_none_or(|t| t == id))
    };
    let prefix = format!("{old}:");
    let cards = format!("cards:{old}:");
    let moved = drafts
        .extract_if(.., |k, _| matches(k, &prefix) || matches(k, &cards))
        .collect::<Vec<_>>();
    for (key, text) in moved {
        if let Some(task) = key.strip_prefix(&prefix) {
            append_text(drafts.entry(format!("{into}:{task}")).or_default(), &text);
        } else {
            let task = &key[cards.len()..];
            drafts.entry(format!("cards:{into}:{task}")).or_insert(text);
        }
    }
    let moved = queues
        .extract_if(.., |k, _| matches(k, &prefix))
        .collect::<Vec<_>>();
    for (key, items) in moved {
        let task = &key[prefix.len()..];
        let target = queues.entry(format!("{into}:{task}")).or_default();
        for item in items {
            if item["key"].as_str().is_none_or(str::is_empty)
                || !target.iter().any(|q| q["key"] == item["key"])
            {
                target.push(item);
            }
        }
    }
}

#[test]
fn restart_isolates_drafts_and_clears_only_acknowledged_task() {
    let root = std::env::temp_dir().join(format!("drafts-{}", getrandom::u64().unwrap()));
    let (tx, _rx) = async_channel::unbounded();
    let open = |p| {
        Drafts::start(
            Local::open(&root, p, "https://test.invalid", "user", "").unwrap(),
            tx.clone(),
        )
    };
    let a = Key {
        space: "w".into(),
        id: "task".into(),
    };
    let b = Key {
        space: "other".into(),
        ..a.clone()
    };
    let drafts = open("first");
    drafts.write(&a, "original");
    drafts.write(&a, "typed last");
    drafts.write(&b, "keep");
    drop(drafts);
    assert!(open("second").take(&a).is_none());
    let mut drafts = open("first");
    assert_eq!(drafts.take(&a).as_deref(), Some("typed last"));
    drafts.write(&a, "");
    drop(drafts);
    let mut drafts = open("first");
    assert!(drafts.take(&a).is_none());
    assert_eq!(drafts.take(&b).as_deref(), Some("keep"));
    drop(drafts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn queued_messages_outlive_the_app_with_their_files() {
    let root = std::env::temp_dir().join(format!("queues-{}", getrandom::u64().unwrap()));
    let (tx, _rx) = async_channel::unbounded();
    let local = || Local::open(&root, "p", "https://test.invalid", "user", "").unwrap();
    let open = || Drafts::start(local(), tx.clone());
    let key = Key {
        space: "w".into(),
        id: "task".into(),
    };
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("notes.txt");
    std::fs::write(&file, "abc").unwrap();
    let saved = |text: &str, files, held| Saved {
        key: format!("key-{text}"),
        text: text.into(),
        files,
        held,
    };
    open().write_queue(
        &key,
        vec![
            saved("one", vec![Upload::File(file.clone())], false),
            saved("two", vec![Upload::File(root.join("gone"))], true),
        ],
    );
    std::fs::remove_file(&file).unwrap();
    let mut drafts = open();
    let items = drafts.take_queue(&key);
    assert!(drafts.take_queue(&key).is_empty());
    assert_eq!(
        items.iter().map(|i| (&*i.text, i.held)).collect::<Vec<_>>(),
        [("one", false), ("two", true)]
    );
    assert_eq!(items[0].key, "key-one");
    // The bytes were kept, so the file may move meanwhile.
    let sent = worker::encode_files(items[0].files.clone()).unwrap();
    assert_eq!(sent[0].filename.as_deref(), Some("notes.txt"));
    assert_eq!(sent[0].mime_type.as_deref(), Some("text/plain"));
    assert_eq!(sent[0].data.as_deref(), Some("YWJj"));
    assert!(matches!(&items[1].files[..], [Upload::File(_)]));
    drafts.write_queue(&key, vec![]);
    drop(drafts);
    assert!(local().settings.queues.is_empty());
    // One held by a Stop of the web's, and one it was refused.
    for value in [
        json!({"text": "a", "held": "token"}),
        json!({"text": "a", "refused": true}),
    ] {
        assert!(Saved::read(&value).unwrap().held);
    }
    assert!(Saved::read(&json!({"id": 1})).is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn browser_state_is_private_to_the_account_and_survives_close() {
    let root = std::env::temp_dir().join(format!("browser-{}", getrandom::u64().unwrap()));
    let open = |user| {
        Drafts::start(
            Local::open(&root, "p", "https://test.invalid", user, "").unwrap(),
            async_channel::unbounded().0,
        )
    };
    let mut a = open("one");
    a.browser_open(true);
    let page = "https://docs.test/start";
    for _ in 0..2 {
        a.browser_changed(&guest::BrowserChange::Loaded(page.into()));
        a.browser_changed(&guest::BrowserChange::Layout(Some(472.), true));
    }
    drop(a);
    let mut a = open("one");
    assert_eq!(
        a.browser,
        Browser {
            open: true,
            full: true,
            width: Some(472.),
            page: page.into()
        }
    );
    a.browser_open(false);
    drop(a);
    let a = open("one");
    assert!(!a.browser.open);
    assert_eq!(a.browser.page, page);
    drop(a);
    assert_eq!(open("two").browser, Browser::default());
    assert_eq!(Browser::read("invalid"), Browser::default());
    assert_eq!(
        Browser::read(r#"{"page":"file:///tmp/x"}"#),
        Browser::default()
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn folded_sections_follow_the_account_and_clear_on_sign_out() {
    let root = std::env::temp_dir().join(format!("folds-{}", getrandom::u64().unwrap()));
    let (tx, _rx) = async_channel::unbounded();
    let server = "https://test.invalid";
    let open = |account| {
        Drafts::start(
            Local::open(&root, "first", server, "user", account).unwrap(),
            tx.clone(),
        )
    };
    let mut prefs = open("");
    prefs.toggle_section("needs");
    prefs.toggle_section("stuck");
    prefs.toggle_section("needs");
    drop(prefs);
    assert!(!open("team").section_folded("stuck"));
    let prefs = open("");
    assert!(prefs.section_folded("stuck"));
    assert!(!prefs.section_folded("needs"));
    drop(prefs);
    client::local::forget_person(&root, "first", server).unwrap();
    assert!(!open("").section_folded("stuck"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn merged_workspace_moves_unopened_drafts_and_queues_once_after_restart() {
    let root = std::env::temp_dir().join(format!("move-{}", getrandom::u64().unwrap()));
    let local = || Local::open(&root, "p", "https://test.invalid", "user", "").unwrap();
    let mut first = local();
    first.settings.drafts.extend([
        ("old:t".into(), "first".into()),
        ("w:t".into(), "second".into()),
        ("old2:t".into(), "unrelated".into()),
        ("cards:old:t".into(), "pins".into()),
    ]);
    let held = json!({"key":"client-id","text":"held","held":true,"atts":[{"filename":"note","data":"YQ=="}]});
    first.settings.queues.insert(
        "old:t".into(),
        vec![held.clone(), json!({"text":"delayed"})],
    );
    first.settings.queues.insert("w:t".into(), vec![held]);
    let (out, _) = async_channel::unbounded();
    let mut drafts = Drafts::start(first, out.clone());
    drafts.merge_workspace("old", "w");
    let key = Key {
        space: "w".into(),
        id: "t".into(),
    };
    for _ in 0..2 {
        assert_eq!(drafts.take(&key).as_deref(), Some("second\n\nfirst"));
        assert_eq!(
            drafts
                .take(&crate::conversation::Chat::storage(&key))
                .as_deref(),
            Some("pins")
        );
        assert_eq!(drafts.waiting(), 2);
        let queue = drafts.take_queue(&key);
        assert!(queue[0].held);
        assert_eq!(queue[0].key, "client-id");
        assert_eq!(queue[0].files[0].name(), "note");
        assert_eq!(queue[1].text, "delayed");
        drop(drafts);
        drafts = Drafts::start(local(), out.clone());
    }
    drop(drafts);
    let saved = local().settings;
    assert_eq!(saved.drafts["old2:t"], "unrelated");
    assert!(!saved.drafts.contains_key("old:t"));
    assert!(!saved.queues.contains_key("old:t"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn moved_task_carries_only_its_saved_files_draft_and_cards_once() {
    let root = std::env::temp_dir().join(format!("carry-{}", getrandom::u64().unwrap()));
    let local = || Local::open(&root, "p", "https://test.invalid", "user", "").unwrap();
    let mut first = local();
    for id in ["t", "two"] {
        first.settings.drafts.insert(format!("old:{id}"), id.into());
        first
            .settings
            .drafts
            .insert(format!("cards:old:{id}"), "pins".into());
        first.settings.queues.insert(format!("old:{id}"), vec![json!({
            "key":"once", "text":"waiting", "held":true, "atts":[{"filename":"note","data":"YQ=="}]
        })]);
    }
    let (out, _) = async_channel::unbounded();
    let mut drafts = Drafts::start(first, out);
    for _ in 0..2 {
        drafts.relocate("old", "fork", Some("t"));
    }
    drop(drafts);
    let stored = local().settings;
    assert_eq!(stored.drafts["fork:t"], "t");
    assert_eq!(stored.drafts["cards:fork:t"], "pins");
    assert_eq!(stored.drafts["old:two"], "two");
    assert_eq!(stored.drafts["cards:old:two"], "pins");
    assert!(!stored.queues.contains_key("old:t"));
    assert_eq!(stored.queues["fork:t"].len(), 1);
    assert_eq!(stored.queues["fork:t"], stored.queues["old:two"]);
    std::fs::remove_dir_all(root).unwrap();
}
