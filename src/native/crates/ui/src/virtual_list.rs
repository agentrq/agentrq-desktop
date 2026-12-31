// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Measured GPUI list. Use unique, stable keys even when titles change.
use gpui::{prelude::*, *};

pub struct VirtualList<K> {
    pub state: ListState,
    keys: Vec<K>,
}

impl<K: Eq> VirtualList<K> {
    pub fn new(keys: Vec<K>) -> Self {
        Self {
            state: ListState::new(keys.len(), ListAlignment::Top, px(240.)),
            keys,
        }
    }

    /// Keep the first visible record and its clipped pixels on insertion,
    /// removal or reorder. If removed, show its successor at the same slot.
    pub fn reconcile(&mut self, keys: Vec<K>) {
        let prefix = self
            .keys
            .iter()
            .zip(&keys)
            .take_while(|(a, b)| a == b)
            .count();
        if prefix == self.keys.len() && prefix == keys.len() {
            return;
        }
        let suffix = self.keys[prefix..]
            .iter()
            .rev()
            .zip(keys[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let old = self.state.logical_scroll_top();
        let anchor = self
            .keys
            .get(old.item_ix)
            .and_then(|k| keys.iter().position(|v| v == k));
        self.state.splice(
            prefix..self.keys.len() - suffix,
            keys.len() - prefix - suffix,
        );
        if !self.state.is_following_tail() {
            self.state.scroll_to(ListOffset {
                item_ix: anchor.unwrap_or(old.item_ix.min(keys.len().saturating_sub(1))),
                offset_in_item: if anchor.is_some() {
                    old.offset_in_item
                } else {
                    px(0.)
                },
            });
        }
        self.keys = keys;
    }

    pub fn element(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        render: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Stateful<Div> {
        let state = self.state.clone();
        div()
            .id(id)
            .size_full()
            .role(Role::List)
            .aria_label(name)
            .focusable()
            .tab_stop(true)
            .on_key_down(move |ev, window, cx| {
                let page = state.viewport_bounds().size.height;
                match ev.keystroke.key.as_str() {
                    "pageup" => state.scroll_by(-page),
                    "pagedown" => state.scroll_by(page),
                    "home" => state.scroll_to(ListOffset::default()),
                    "end" => state.scroll_to_end(),
                    _ => return,
                }
                cx.stop_propagation();
                window.refresh();
            })
            .child(list(self.state.clone(), render).size_full())
    }
}

#[::core::prelude::v1::test]
fn anchors_survive_edits() {
    let mut list = VirtualList::new(vec![2, 3, 4]);
    list.state.scroll_to(ListOffset {
        item_ix: 1,
        offset_in_item: px(9.),
    });
    for (keys, i) in [
        (vec![1, 2, 3, 4], 2),
        (vec![1, 2, 3, 4], 2),
        (vec![3, 2, 4], 0),
        (vec![3, 2, 4, 5], 0),
    ] {
        list.reconcile(keys);
        let pos = list.state.logical_scroll_top();
        assert_eq!((pos.item_ix, pos.offset_in_item), (i, px(9.)));
    }
    list.reconcile(vec![2, 4]);
    assert_eq!(list.state.logical_scroll_top().offset_in_item, px(0.));
    list.reconcile(vec![]);
    assert_eq!(list.state.item_count(), 0);
}
