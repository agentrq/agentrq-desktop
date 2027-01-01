// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Photos are scoped to the session that requested them. Keep only decoded,
//! display-sized pixels, and leave initials visible during fetch and on error.
use super::*;
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};

type Key = (String, String);
type Photo = Arc<gpui::RenderImage>;
const CAPACITY: usize = 96;
const PARALLEL: usize = 6;

#[derive(Default)]
pub(super) struct Pictures {
    pending: RefCell<HashSet<Key>>,
    cache: RefCell<VecDeque<(Key, Option<Photo>, Instant)>>,
}

impl Pictures {
    pub(super) fn clear(&mut self, cx: &mut gpui::App) {
        self.pending.get_mut().clear();
        for (_, image, _) in self.cache.get_mut().drain(..) {
            if let Some(image) = image {
                cx.drop_image(image, None);
            }
        }
    }
    pub(super) fn ready(&mut self, key: Key, image: Option<Photo>, cx: &mut gpui::App) {
        if !self.pending.get_mut().remove(&key) {
            return;
        }
        let cache = self.cache.get_mut();
        let replace = cache
            .iter()
            .position(|(k, _, _)| k == &key)
            .or_else(|| (cache.len() == CAPACITY).then_some(0));
        if let Some((_, Some(old), _)) = replace.and_then(|i| cache.remove(i)) {
            cx.drop_image(old, None);
        }
        let ttl = if image.is_some() { 300 } else { 30 };
        cache.push_back((key, image, Instant::now() + Duration::from_secs(ttl)));
    }
}

impl Desktop {
    pub(crate) fn picture(&self, url: &str) -> Option<gpui::ImageSource> {
        self.connection.picture(&self.profile, url)
    }
}

impl Connection {
    pub(in crate::shell) fn picture(&self, profile: &str, url: &str) -> Option<gpui::ImageSource> {
        if (!self.signed && !self.live.contains(profile)) || url.is_empty() || url.len() > 8192 {
            return None;
        }
        let tx = self.tx.as_ref()?;
        let key = (profile.to_owned(), url.to_owned());
        let mut cache = self.pictures.cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(k, _, _)| k == &key) {
            let hit = cache.remove(i)?;
            let fresh = hit.2 > Instant::now();
            let source = hit.1.clone().map(gpui::ImageSource::Render);
            cache.push_back(hit);
            if fresh {
                return source;
            }
        }
        let mut pending = self.pictures.pending.borrow_mut();
        if pending.len() < PARALLEL
            && !pending.contains(&key)
            && tx.try_send(Command::Picture(key.clone())).is_ok()
        {
            pending.insert(key);
        }
        None
    }
}

#[gpui::test]
fn switch_and_picture_change_do_not_reuse_a_photo(cx: &mut gpui::TestAppContext) {
    let (tx, rx) = async_channel::unbounded();
    let mut c = Connection {
        tx: Some(tx),
        signed: true,
        ..Default::default()
    };
    for (id, url) in [("a", "/me"), ("a", "/me"), ("b", "/me"), ("b", "/next")] {
        assert!(c.picture(id, url).is_none());
    }
    assert_eq!(rx.len(), 3);
    cx.update(|cx| {
        for i in 0..120 {
            let url = format!("/photo/{i}");
            c.picture("a", &url);
            c.pictures.ready(("a".into(), url), None, cx);
        }
        assert_eq!(c.pictures.cache.borrow().len(), CAPACITY);
        c.pictures.clear(cx);
        c.pictures.ready(("a".into(), "/me".into()), None, cx);
        assert!(c.pictures.cache.borrow().is_empty());
    });
}
