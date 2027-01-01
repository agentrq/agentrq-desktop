// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! ItemPicker navigation and useAnchoredMenu in window-local logical pixels.
use crate::scale::px;
use gpui::{Bounds, Pixels, point, size};
use std::time::{Duration, Instant};

pub type Rect = Bounds<Pixels>;
/// Construct a rectangle in scaled layout units.
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
}

/// The two desktop pins use the layout viewport. Upstream tools prefer
/// above, inside the composer, within the keyboard-adjusted viewport.
pub fn place(
    anchor: Rect,
    area: Rect,
    natural: gpui::Size<Pixels>,
    composer: Option<Rect>,
    right: bool,
) -> Rect {
    let margin = px(8.);
    let left = area.left() + margin;
    let right_edge = (area.right() - margin).max(left);
    let (min, max) = composer.map_or((left, right_edge), |b| {
        (left.max(b.left()), right_edge.min(b.right()))
    });
    let width = natural
        .width
        .max(anchor.size.width)
        .min((max - min).max(px(0.)));
    let start = if composer.is_none() && (right || anchor.left() + width > max) {
        anchor.right() - width
    } else {
        anchor.left()
    };
    let x = start.max(min).min((max - width).max(min));
    let top = anchor.top().clamp(area.top(), area.bottom());
    let bottom = anchor.bottom().clamp(area.top(), area.bottom());
    let before = top - area.top() - margin * 2.;
    let after = area.bottom() - bottom - margin * 2.;
    let up = if composer.is_some() {
        natural.height.min(px(300.)) <= before || before >= after
    } else {
        natural.height > after && before > after
    };
    let available = if up { before } else { after };
    // Preserve the 180px minimum while it fits. On smaller viewports
    // constrain the scrollport as well so even the last row is reachable.
    let height = natural
        .height
        .min(available.clamp(px(180.), px(420.)))
        .min((area.size.height - margin * 2.).max(px(0.)));
    let edge = if up {
        top - margin - height
    } else {
        bottom + margin
    };
    let y = edge
        .max(area.top() + margin)
        .min((area.bottom() - height - margin).max(area.top() + margin));
    Bounds::new(point(x, y), size(width, height))
}

#[derive(Default)]
pub struct Picker {
    pub items: Vec<String>,
    pub extra: Vec<String>,
    pub selected: usize,
    pub secondary: Option<usize>,
    pub query: String,
    pub active: Option<usize>,
    /// Items listed that cannot be picked.
    pub disabled: Vec<usize>,
    pub open: bool,
    typed: String,
    last: Option<Instant>,
}
impl Picker {
    /// Return whether the picker has enough primary choices for a search field.
    pub fn searchable(&self) -> bool {
        self.items.len() > 8
    }
    /// Return matching labels with their original indices, followed by matching extras.
    pub fn rows(&self) -> Vec<(usize, &str)> {
        self.matches().collect()
    }
    fn matches(&self) -> impl Iterator<Item = (usize, &str)> {
        let query = self.query.trim().to_lowercase();
        self.items
            .iter()
            .chain(&self.extra)
            .enumerate()
            .filter(move |(_, s)| query.is_empty() || s.to_lowercase().contains(&query))
            .map(|(i, s)| (i, s.as_str()))
    }
    /// Clear previous searches and highlight the selection or the first available row.
    pub fn show(&mut self) {
        self.query.clear();
        self.typed.clear();
        self.open = true;
        let count = self.items.len() + self.extra.len();
        self.active = (count != 0).then_some(if self.selected < count {
            self.selected
        } else {
            0
        });
    }
    /// Test whether an index is the primary or secondary selection.
    pub fn checked(&self, index: usize) -> bool {
        index == self.selected || self.secondary == Some(index)
    }
    /// Combine the primary and optional secondary labels for the closed trigger.
    pub fn label(&self) -> String {
        let main = self
            .items
            .get(self.selected)
            .map(String::as_str)
            .unwrap_or_default();
        let extra = self
            .secondary
            .and_then(|i| i.checked_sub(self.items.len()))
            .and_then(|i| self.extra.get(i));
        match extra {
            Some(s) if !main.is_empty() => format!("{main} · {s}"),
            Some(s) => s.clone(),
            None if main.is_empty() => "Choose…".into(),
            None => main.into(),
        }
    }
    /// The row after or before `from` that can be picked, wrapping round.
    fn next(&self, rows: &[(usize, &str)], from: usize, forward: bool) -> Option<usize> {
        let n = rows.len();
        (1..=n)
            .map(|d| (from + if forward { d } else { n - d % n }) % n)
            .find(|row| !self.disabled.contains(&rows[*row].0))
    }
    /// Select a primary item or toggle an extra, ignoring disabled indices.
    pub fn pick(&mut self, index: usize) {
        if self.disabled.contains(&index) {
            return;
        }
        if index < self.items.len() {
            self.selected = index
        } else {
            self.secondary = (self.secondary != Some(index)).then_some(index)
        }
        self.open = false;
    }
    /// Handle list navigation, filtering and timed typeahead.
    pub fn key(&mut self, key: &str, now: Instant) {
        match key {
            "escape" | "tab" => self.open = false,
            "enter" => {
                let index = self
                    .active
                    .and_then(|i| self.matches().nth(i).map(|(index, _)| index));
                if let Some(index) = index {
                    self.pick(index)
                }
            }
            "up" | "down" | "home" | "end" => {
                let rows = self.rows();
                let Some(last) = rows.len().checked_sub(1) else {
                    return;
                };
                let (from, forward) = match key {
                    "up" => (self.active.unwrap_or(0), false),
                    "down" => (self.active.unwrap_or(last), true),
                    "home" if !self.searchable() => (last, true),
                    "end" if !self.searchable() => (0, false),
                    _ => return,
                };
                self.active = self.next(&rows, from, forward);
            }
            _ if self.searchable() => {
                match key {
                    "backspace" => {
                        self.query.pop();
                    }
                    "space" => self.query.push(' '),
                    s if s.chars().count() == 1 => self.query.push_str(s),
                    _ => return,
                }
                let active = self.matches().next().map(|_| 0);
                self.active = active;
            }
            s if s.chars().count() == 1 => {
                if self
                    .last
                    .is_none_or(|t| now.duration_since(t) > Duration::from_millis(600))
                {
                    self.typed.clear()
                }
                self.last = Some(now);
                self.typed.push_str(&s.to_lowercase());
                let start = self
                    .active
                    .map_or(0, |i| i + usize::from(self.typed.chars().count() == 1));
                let rows = self.rows();
                let n = rows.len();
                if let Some(i) = (0..n)
                    .map(|i| (i + start) % n)
                    .find(|i| rows[*i].1.to_lowercase().starts_with(&self.typed))
                {
                    self.active = Some(i)
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[test]
fn a_disabled_item_is_stepped_over_and_never_picked() {
    let mut picker = Picker {
        items: ["a", "b", "c"].map(String::from).into(),
        disabled: vec![1, 2],
        ..Default::default()
    };
    picker.show();
    for (key, row) in [("down", 0), ("up", 0), ("end", 0), ("home", 0)] {
        picker.key(key, Instant::now());
        assert_eq!(picker.active, Some(row), "{key}");
    }
    picker.pick(1);
    assert_eq!((picker.selected, picker.open), (0, true));
    picker.disabled = vec![1];
    picker.key("down", Instant::now());
    assert_eq!(picker.active, Some(2));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_resets_search_and_handles_a_missing_selection() {
        let mut picker = Picker {
            items: vec!["North".into()],
            extra: vec!["West".into()],
            selected: 7,
            query: "old".into(),
            ..Default::default()
        };
        picker.show();
        assert_eq!(picker.active, Some(0));
        assert_eq!(picker.rows(), [(0, "North"), (1, "West")]);
        picker.selected = 1;
        picker.show();
        assert_eq!(picker.active, Some(1));
        picker.query = " WEST ".into();
        picker.key("enter", Instant::now());
        assert!(picker.open);
        picker.active = Some(0);
        picker.key("enter", Instant::now());
        assert_eq!(picker.secondary, Some(1));
    }
    #[test]
    fn position_and_reflow() {
        let view = rect(0., 0., 320., 648.);
        let menu = size(px(256.), px(300.));
        let trigger = rect(16., 528., 108., 32.);
        assert_eq!(
            place(trigger, view, menu, None, false),
            rect(16., 220., 256., 300.)
        );
        assert_eq!(
            place(rect(280., 12., 28., 28.), view, menu, None, false),
            rect(52., 48., 256., 300.)
        );
        assert_eq!(
            place(rect(20., 12., 28., 28.), view, menu, None, true),
            rect(8., 48., 256., 300.)
        );
        let keyboard = rect(0., 60., 320., 350.);
        for count in 0..=20 {
            let h = 118. + (count as f32 * 24.).min(128.);
            let b = place(
                trigger,
                keyboard,
                size(px(420.), px(h)),
                Some(rect(16., 0., 288., 648.)),
                false,
            );
            assert_eq!(b, rect(16., 402. - h, 288., h));
        }
        let tall = size(px(300.), px(500.));
        assert_eq!(
            place(
                rect(0., 316., 28., 28.),
                rect(0., 0., 320., 800.),
                tall,
                Some(view),
                false
            )
            .size
            .height,
            px(300.)
        );
        assert_eq!(
            place(rect(0., 100., 28., 28.), view, tall, Some(view), false)
                .size
                .height,
            px(420.)
        );
        assert_eq!(
            place(trigger, rect(0., 0., 160., 124.), menu, None, false),
            rect(8., 8., 144., 108.)
        );
    }
    #[test]
    fn search_extra_selection_and_navigation() {
        let mut p = Picker::default();
        let t = Instant::now();
        p.show();
        assert_eq!(p.label(), "Choose…");
        p.key("left", t);
        assert_eq!(p.active, None);
        p.items = vec!["Alpha".into(), "Beta".into(), "Betty".into()];
        p.extra.push("Blocked".into());
        p.show();
        for (key, i) in [
            ("up", 3),
            ("down", 0),
            ("end", 3),
            ("home", 0),
            ("b", 1),
            ("e", 1),
            ("z", 1),
        ] {
            p.key(key, t);
            assert_eq!(p.active, Some(i))
        }
        p.key("b", t + Duration::from_millis(601));
        p.key("enter", t);
        assert_eq!(p.label(), "Betty");
        p.show();
        p.key("end", t);
        p.key("enter", t);
        assert_eq!(p.label(), "Betty · Blocked");
        assert!(p.checked(3) && p.checked(2));
        p.items[2].clear();
        assert_eq!(p.label(), "Blocked");
        p.pick(3);
        assert!(!p.checked(3));
        p.items.resize(8, "Other".into());
        assert!(!p.searchable());
        p.items.push("Final".into());
        p.show();
        for k in ["space", "F", "i", "end"] {
            p.key(k, t)
        }
        assert_eq!(p.rows(), vec![(8, "Final")]);
        for k in ["z", "up", "down", "enter"] {
            p.key(k, t)
        }
        assert!(p.open && p.active.is_none());
        p.key("backspace", t);
        p.key("enter", t);
        assert_eq!(p.selected, 8);
        p.show();
        p.key("escape", t);
        assert!(!p.open);
        p.show();
        p.key("tab", t);
        assert!(!p.open);
    }
}
