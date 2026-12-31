// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The disk writer is independent of the live connection. It drains on profile
//! changes, so an expired session or a slow upload cannot lose the last edit.
use crate::{model::Key, worker::Update};
use client::{api::Result, local::Local, routes::AuthenticatedUser, session::Session};
use std::{collections::BTreeMap, sync::mpsc, thread};

#[derive(Default)]
pub struct Drafts {
    initial: BTreeMap<String, String>,
    writer: Option<mpsc::Sender<(String, String)>>,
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
        session: &Session,
        user: &AuthenticatedUser,
        events: async_channel::Sender<Update>,
    ) -> Result<Self> {
        let owner = user
            .cache_key
            .as_deref()
            .filter(|id| !id.is_empty())
            .or(user.id.as_deref())
            .unwrap_or_default();
        let account = user
            .additional
            .get("accountId")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let local = Local::open(
            &system::directory()?,
            &session.id,
            session.api.server(),
            owner,
            account,
        )?;
        Ok(Self::start(local, events))
    }
    pub(crate) fn start(mut local: Local, events: async_channel::Sender<Update>) -> Self {
        let initial = local.settings.drafts.clone();
        let (writer, rx) = mpsc::channel::<(String, String)>();
        let join = thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                for (id, value) in std::iter::once(first).chain(rx.try_iter()) {
                    if value.is_empty() {
                        local.settings.drafts.remove(&id);
                    } else {
                        local.settings.drafts.insert(id, value);
                    }
                }
                if let Err(error) = local.save() {
                    let _ = events
                        .try_send(Update::Notice(format!("Draft could not be saved. {error}")));
                }
            }
        });
        Self {
            initial,
            writer: Some(writer),
            join: Some(join),
        }
    }
    pub fn take(&mut self, k: &Key) -> Option<String> {
        self.initial.remove(&format!("{}:{}", k.space, k.id))
    }
    pub fn write(&self, k: &Key, value: &str) {
        if let Some(writer) = &self.writer {
            let _ = writer.send((format!("{}:{}", k.space, k.id), value.into()));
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
