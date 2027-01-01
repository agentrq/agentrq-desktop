// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Measured GPUI list. Use unique, stable keys even when titles change.
use crate::scale::px;
use gpui::{prelude::*, *};

pub struct VirtualList<K> {
    pub state: ListState,
    keys: Vec<K>,
}

impl<K: Eq> VirtualList<K> {
    /// Initialize a measured list in stable key order.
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

    /// Build a keyboard-scrollable list that requests visible rows from the caller.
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

/// Lists embedded in a longer page share its scroll wheel and clip. Keep the
/// measured row heights, never their elements, between frames.
#[derive(Default)]
pub struct Sections(
    std::cell::RefCell<
        std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<Geometry>>>,
    >,
);

#[derive(Default)]
struct Geometry {
    heights: Vec<f32>,
    visible: std::ops::Range<usize>,
}
impl Geometry {
    fn range(&self, top: f32, bottom: f32) -> std::ops::Range<usize> {
        let mut y = 0.;
        let mut first = 0;
        let mut end = 0;
        for &height in &self.heights {
            if y >= bottom + 96. {
                break;
            }
            y += height;
            end += 1;
            if y < top - 96. {
                first = end;
            }
        }
        first..end
    }
}

impl Sections {
    /// Restore the visible range and measured heights of a keyed section.
    pub fn rows(&self, key: impl Into<String>, len: usize, estimate: f32, gap: f32) -> Section {
        let state = self.0.borrow_mut().entry(key.into()).or_default().clone();
        let mut data = state.borrow_mut();
        if data.heights.is_empty() {
            data.visible = 0..len.min((1200. / estimate).ceil() as usize);
        }
        data.heights.resize(len, estimate + gap);
        let range = data.visible.start.min(len)..data.visible.end.min(len);
        let before = data.heights[..range.start].iter().sum::<f32>();
        let after = data.heights[range.end..].iter().sum::<f32>();
        drop(data);
        Section {
            state,
            range,
            gap,
            before,
            after,
        }
    }
}

pub struct Section {
    state: std::rc::Rc<std::cell::RefCell<Geometry>>,
    pub range: std::ops::Range<usize>,
    gap: f32,
    before: f32,
    after: f32,
}
impl Section {
    /// Render the visible rows with spacers for the unmounted portions.
    pub fn render(self, mut row: impl FnMut(usize) -> AnyElement) -> Div {
        let Self {
            state,
            range,
            gap,
            before,
            after,
        } = self;
        let mut body = div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(gap))
            .pt(px(if range.is_empty() && after == 0. {
                (before - gap).max(0.)
            } else {
                before
            }))
            .pb(px(if range.is_empty() {
                (after - gap).max(0.)
            } else {
                after
            }));
        for i in range.clone() {
            let heights = state.clone();
            body = body.child(
                div().flex_none().relative().child(row(i)).child(
                    canvas(
                        move |bounds, _, _| {
                            heights.borrow_mut().heights[i] =
                                crate::scale::units(bounds.size.height).max(1.) + gap;
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                ),
            );
        }
        body.child(
            canvas(
                move |bounds, window, _| {
                    let clip = window.content_mask().bounds;
                    let mut data = state.borrow_mut();
                    let next = data.range(
                        crate::scale::units(clip.top() - bounds.top()),
                        crate::scale::units(clip.bottom() - bounds.top()),
                    );
                    if next != range {
                        data.visible = next;
                        window.on_next_frame(|w, _| w.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
}

#[::core::prelude::v1::test]
fn embedded_rows_keep_their_extent_and_skip_offscreen_content() {
    let sections = Sections::default();
    let rows = sections.rows("events", 5000, 40., 8.);
    assert_eq!(rows.range, 0..30);
    let mut data = rows.state.borrow_mut();
    assert_eq!(data.range(480., 960.), 7..22);
    assert_eq!(data.range(-500., -120.), 0..0);
    assert_eq!(data.range(241000., 242000.), 5000..5000);
    data.heights[0] += 48.;
    data.visible = data.range(480., 960.);
    drop(data);
    let rows = sections.rows("events", 5000, 40., 8.);
    assert_eq!(rows.range, 6..21);
    assert_eq!(rows.before, 336.);
    assert_eq!(rows.after, 4979. * 48.);
    assert_eq!(sections.rows("events", 3, 40., 8.).range, 3..3);
}

// Keep pixel offsets for menus with custom thumbs and a possible separator.
pub(crate) fn menu_rows(
    handle: &ScrollHandle,
    len: usize,
    height: f32,
    viewport: f32,
    separator: Option<usize>,
) -> (std::ops::Range<usize>, Pixels, Pixels) {
    let top = (-crate::scale::units(handle.offset().y)).max(0.);
    let hidden = ((top / height) as usize).saturating_sub(2);
    let count = (viewport / height).ceil() as usize + 5;
    let start = hidden.min(len.saturating_sub(count));
    let end = (start + count).min(len);
    let offset = |i| {
        px(height * i as f32
            + if separator.is_some_and(|s| s < i) {
                9.
            } else {
                0.
            })
    };
    (start..end, offset(start), offset(len) - offset(end))
}

pub(crate) fn reveal(handle: &ScrollHandle, top: f32, height: f32) {
    let mut offset = handle.offset();
    let room = crate::scale::units(handle.bounds().size.height).max(height);
    offset.y = px(crate::scale::units(offset.y)
        .clamp(-top, room - top - height)
        .min(0.));
    handle.set_offset(offset);
}

#[::core::prelude::v1::test]
fn menu_selection_reveals_a_distant_match_and_clamps_after_filtering() {
    let handle = ScrollHandle::new();
    reveal(&handle, 2809., 28.);
    let (range, a, b) = menu_rows(&handle, 5000, 28., 224., Some(12));
    assert!(range.contains(&100));
    assert_eq!(a + b + px(28. * range.len() as f32), px(140009.));
    assert_eq!(menu_rows(&handle, 2, 28., 224., None).0, 0..2);
    reveal(&handle, 0., 28.);
    assert_eq!(handle.offset().y, px(0.));
}
