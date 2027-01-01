// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Original bytes only, scoped to the open task and this online session.
use super::*;
use crate::attachment::{Display, open};
use std::collections::VecDeque;
use tokio::task::{Id, JoinSet};

const BUDGET: usize = 32 << 20;
const MAX_FILES: usize = 64;
type Prepared = std::result::Result<Display, &'static str>;

#[derive(Default)]
pub(super) struct Files {
    owner: Option<Key>,
    jobs: JoinSet<Prepared>,
    waiting: HashMap<Id, (String, u64)>,
    recent: VecDeque<(String, Arc<[u8]>)>,
}

impl Files {
    pub fn select(&mut self, key: Option<&Key>) {
        if self.owner.as_ref() != key {
            *self = Self {
                owner: key.cloned(),
                ..Self::default()
            };
        }
    }

    pub fn fetch(&mut self, api: &Api, team: &str, key: Key, request: u64, file: Attachment) {
        self.select(Some(&key));
        // Escape and reopen can happen before the first transfer finishes.
        if let Some((_, serial)) = self.waiting.values_mut().find(|(id, _)| id == &file.id) {
            *serial = request;
            return;
        }
        let cached = self
            .recent
            .iter()
            .find(|(id, _)| id == &file.id)
            .map(|(_, data)| data.clone());
        let id = file.id.clone();
        let (api, team) = (api.clone(), team.to_owned());
        let job = self.jobs.spawn(async move {
            let downloaded = match &cached {
                Some(_) => Vec::new(),
                None => match attachment_bytes(&api, &team, &key, &file.id).await {
                    Ok(bytes) => bytes,
                    Err(Error::Http(404, _)) => return Err("File no longer available"),
                    Err(_) => return Err("Could not load this file"),
                },
            };
            // Copy and prepare on the blocking pool, including cache hits.
            tokio::task::spawn_blocking(move || {
                let bytes = cached.map_or(downloaded, |data| data.to_vec());
                open(file.filename, &file.mime, bytes)
                    .with_link(file.url.filter(|_| team.is_empty()))
            })
            .await
            .map_err(|_| "Could not open this file")
        });
        self.waiting.insert(job.id(), (id, request));
    }

    pub async fn next(&mut self) -> Option<Update> {
        let (job, result) = match self.jobs.join_next_with_id().await? {
            Ok(pair) => pair,
            Err(e) => (e.id(), Err("Could not open this file")),
        };
        let (id, request) = self.waiting.remove(&job)?;
        match &result {
            Ok(Display::Panel(file)) => self.keep(id, file.download()),
            Ok(Display::Native(doc)) => self.keep(id, doc.data.clone()),
            _ => {}
        }
        Some(Update::Preview(self.owner.clone()?, request, result))
    }

    fn keep(&mut self, id: String, data: Arc<[u8]>) {
        if data.len() > BUDGET {
            return;
        }
        self.recent.retain(|(old, _)| old != &id);
        let mut bytes = self.recent.iter().map(|(_, v)| v.len()).sum::<usize>() + data.len();
        while bytes > BUDGET || self.recent.len() >= MAX_FILES {
            bytes -= self.recent.pop_front().unwrap().1.len();
        }
        self.recent.push_back((id, data));
    }
}

#[test]
fn cache_limits_bytes_and_entries_and_refreshes_recency() {
    let mut files = Files::default();
    let chunk: Arc<[u8]> = vec![0; BUDGET / 4].into();
    for id in ["a", "b", "c", "d", "a", "e"] {
        files.keep(id.to_owned(), chunk.clone());
    }
    assert_eq!(files.recent.len(), 4);
    assert_eq!(files.recent[0].0, "c");
    for i in 0..100 {
        files.keep(i.to_string(), Arc::from([]));
    }
    assert_eq!(files.recent.len(), MAX_FILES);
}
