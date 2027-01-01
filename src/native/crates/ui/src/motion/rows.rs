// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! List motion is driven by edits, never by a virtual row mounting.
//! Retain only visible labels for exits. Removed controls cannot receive input.
use super::{FADE, PANEL, slide};
use crate::{scale::px, theme::Palette};
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    ListState, Pixels, Window, div, point, prelude::*, rgb,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Instant,
};

#[derive(Default, Clone)]
pub struct Rows(Rc<RefCell<History>>);

#[derive(Default)]
struct History {
    labels: HashMap<usize, String>,
    buffers: Vec<String>,
    edit: Option<Edit>,
}

impl History {
    // Recycle the short exit labels between draws. A fast scroll should not
    // allocate a fresh string for each visible item on every frame.
    fn begin_frame(&mut self) {
        self.buffers.clear();
        self.buffers.extend(self.labels.drain().map(|(_, mut s)| {
            s.clear();
            s
        }));
    }

    fn record(&mut self, index: usize, label: &str) {
        if label.is_empty() {
            return;
        }
        self.labels.entry(index).or_insert_with(|| {
            let mut text = self.buffers.pop().unwrap_or_default();
            if label.len() <= 96 {
                text.push_str(label);
            } else {
                text.extend(label.chars().take(96));
            }
            text
        });
    }
}

struct Edit {
    when: Instant,
    offsets: HashMap<usize, Option<Pixels>>,
    distances: HashMap<usize, Rc<Cell<Option<Pixels>>>>,
    leaving: Vec<(Pixels, String)>,
}

impl Rows {
    /// The old and new slices begin at the same list index. Call before
    /// splicing measured heights. Initial loads have no painted rows.
    pub fn change<'a>(
        &self,
        list: &ListState,
        start: usize,
        old: impl Iterator<Item = &'a str>,
        new: impl Iterator<Item = &'a str>,
    ) {
        let mut history = self.0.borrow_mut();
        if history.labels.is_empty() {
            return;
        }
        let area = list.viewport_bounds();
        let before = |i| {
            list.bounds_for_item(i)
                .filter(|b| b.top() < area.bottom() && b.bottom() > area.top())
                .map(|b| b.top())
        };
        let mut edit = diff(start, old, new, &history.labels, before);
        for (top, _) in &mut edit.leaving {
            *top -= area.top();
        }
        if !edit.offsets.is_empty() || !edit.leaving.is_empty() {
            history.edit = Some(edit);
        }
    }

    /// Called once per list render. Never retain a view, message body, or handler.
    pub fn frame(&self, cx: &App, p: Palette, pad: f32) -> Option<Div> {
        let mut history = self.0.borrow_mut();
        history.begin_frame();
        let edit = history.edit.as_ref()?;
        let elapsed = edit.when.elapsed();
        if cx.reduce_motion() || PANEL.progress(elapsed) >= 1. {
            history.edit = None;
            return None;
        }
        let t = FADE.progress(elapsed);
        if edit.leaving.is_empty() || t >= 1. {
            return None;
        }
        let mut layer = div().absolute().inset_0().overflow_hidden();
        for (top, label) in &edit.leaving {
            layer = layer.child(
                crate::rows::text(label.clone(), 13., 20., p.ink)
                    .absolute()
                    .left(px(pad + 8. * t))
                    .right(px(pad))
                    .top(*top + px(4.))
                    .truncate()
                    .bg(rgb(p.stage))
                    .opacity(1. - t),
            );
        }
        Some(
            layer.child(
                gpui::canvas(
                    |_, _, _| (),
                    |_, _, w, _| {
                        if super::foreground(w) {
                            w.request_animation_frame()
                        }
                    },
                )
                .absolute()
                .inset_0(),
            ),
        )
    }

    /// Record a visible row and animate its displacement after a list edit.
    pub fn row(&self, index: usize, label: &str, row: Div, w: &Window, cx: &App) -> AnyElement {
        if cx.reduce_motion() || !super::foreground(w) {
            return row.into_any_element();
        }
        let mut history = self.0.borrow_mut();
        history.record(index, label);
        let Some(edit) = &mut history.edit else {
            return row.into_any_element();
        };
        let Some(offset) = edit.offsets.get(&index) else {
            return row.into_any_element();
        };
        let t = PANEL.progress(edit.when.elapsed());
        if t >= 1. {
            return row.into_any_element();
        }
        w.request_animation_frame();
        match offset {
            Some(y) => MovingRow {
                child: row.into_any_element(),
                from: *y,
                distance: edit.distances.entry(index).or_default().clone(),
                fraction: 1. - t,
            }
            .into_any_element(),
            None => row
                .relative()
                .top(slide(8., t))
                .opacity(t)
                .into_any_element(),
        }
    }
}

// Measure the actual destination once, after the list has laid out new
// variable-height rows. Subsequent wheel input moves both endpoints together.
struct MovingRow {
    child: AnyElement,
    from: Pixels,
    distance: Rc<Cell<Option<Pixels>>>,
    fraction: f32,
}

impl Element for MovingRow {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        w: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(w, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        w: &mut Window,
        cx: &mut App,
    ) {
        let distance = self.distance.get().unwrap_or(self.from - bounds.top());
        self.distance.set(Some(distance));
        w.with_element_offset(point(px(0.), distance * self.fraction), |w| {
            self.child.prepaint(w, cx)
        });
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        w: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(w, cx);
    }
}

fn diff<'a>(
    start: usize,
    old: impl Iterator<Item = &'a str>,
    new: impl Iterator<Item = &'a str>,
    labels: &HashMap<usize, String>,
    top: impl Fn(usize) -> Option<Pixels>,
) -> Edit {
    let mut previous: HashMap<_, _> = old
        .enumerate()
        .filter(|(_, key)| !key.is_empty())
        .map(|(i, key)| (key, start + i))
        .collect();
    let mut offsets = HashMap::new();
    for (i, key) in new.enumerate() {
        let i = i + start;
        if key.is_empty() {
            continue;
        }
        match previous.remove(key) {
            None => {
                offsets.insert(i, None);
            }
            Some(j) if j != i => {
                if let Some(y) = top(j) {
                    offsets.insert(i, Some(y));
                }
            }
            _ => {}
        }
    }
    let leaving = previous
        .values()
        .filter_map(|&i| Some((top(i)?, labels.get(&i)?.clone())))
        .collect();
    Edit {
        when: Instant::now(),
        distances: Default::default(),
        offsets,
        leaving,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reuse_only_visible_label_buffers_and_limit_unicode_by_character() {
        let mut history = History::default();
        history.record(1, &"α".repeat(140));
        history.record(1, "duplicate");
        history.record(2, "");
        assert_eq!(history.labels.len(), 1);
        assert_eq!(history.labels[&1], "α".repeat(96));
        let first = history.labels[&1].as_ptr();
        history.begin_frame();
        assert!(history.labels.is_empty());
        history.record(5, "new");
        assert_eq!(history.labels[&5], "new");
        assert_eq!(history.labels[&5].as_ptr(), first);
        history.begin_frame();
        history.begin_frame();
        assert!(history.buffers.is_empty());
    }

    #[test]
    fn edits_use_keys_and_only_departing_visible_labels() {
        let labels = HashMap::from([(4, "old".into()), (6, "below".into())]);
        let changed = diff(
            2,
            ["a", "b", "c", "d", "e", ""].into_iter(),
            ["b", "a", "added", "d", ""].into_iter(),
            &labels,
            |i| (i < 6).then_some(px(i as f32 * 36.)),
        );
        assert_eq!(
            changed.offsets,
            HashMap::from([(2, Some(px(108.))), (3, Some(px(72.))), (4, None)])
        );
        assert_eq!(changed.leaving, vec![(px(144.), "old".to_string())]);
        let change = diff(
            0,
            ["a", "b"].into_iter(),
            ["x", "a", "b"].into_iter(),
            &labels,
            |i| (i == 1).then_some(px(0.)),
        );
        assert_eq!(change.offsets[&2], Some(px(0.)));
        assert!(!change.offsets.contains_key(&1));
        assert!(change.leaving.is_empty());
    }
}
