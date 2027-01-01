// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use gpui::{FocusHandle, FollowMode, ListOffset, ListState, Pixels, px};
use std::{collections::HashMap, ops::Range, time::Instant};

#[derive(Default)]
pub struct Minimap {
    pub width: std::rc::Rc<std::cell::Cell<Pixels>>,
    // Indices into the virtual list. Drafts and queued messages have no dots.
    pub rows: Vec<usize>,
    pub paused: bool,
    pub hovered: Option<usize>,
    pub focus: HashMap<usize, FocusHandle>,
    jump: Option<Jump>,
}
struct Jump {
    start: Instant,
    from: ListOffset,
    target: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Position {
    pub shown: bool,
    pub active: usize,
}

fn window(active: usize, len: usize) -> Range<usize> {
    let start = active.saturating_sub(6).min(len.saturating_sub(13));
    start..(start + 13).min(len)
}

pub fn preview(text: &str) -> String {
    text.split_whitespace()
        .enumerate()
        .flat_map(|(i, s)| (i > 0).then_some(' ').into_iter().chain(s.chars()))
        .take(280)
        .collect()
}

impl Minimap {
    pub fn range(&self, active: usize) -> Range<usize> {
        window(active, self.rows.len())
    }
    /// The list only measures a viewport plus overdraw. Search by row first,
    /// then visit the measured dots between the top and the upper third.
    pub fn position(&self, list: &ListState) -> Position {
        let bounds = list.viewport_bounds();
        if bounds.size.height <= px(0.) || list.max_offset_for_scrollbar().y <= px(1.) {
            return Position::default();
        }
        let top = list.logical_scroll_top().item_ix;
        let end = list.item_count().saturating_sub(1);
        let bottom = list.is_following_tail()
            || list
                .bounds_for_item(end)
                .is_some_and(|b| b.bottom() <= bounds.bottom() + px(2.));
        let mut n = self.rows.partition_point(|&i| i < top);
        if bottom {
            n = self.rows.len()
        } else {
            let line = bounds.top() + bounds.size.height / 3.;
            while let Some(&i) = self.rows.get(n) {
                if !list.bounds_for_item(i).is_some_and(|b| b.top() <= line) {
                    break;
                }
                n += 1;
            }
        }
        Position {
            shown: true,
            active: n.saturating_sub(1),
        }
    }
    pub fn pause(&mut self, list: &ListState, paused: bool) {
        self.paused = paused;
        self.jump = None;
        list.set_follow_mode(if paused {
            FollowMode::Normal
        } else {
            FollowMode::Tail
        });
    }
    pub fn jump(&mut self, list: &ListState, target: usize, instant: bool) {
        self.pause(list, true);
        self.hovered = None;
        if instant {
            list.scroll_to(ListOffset {
                item_ix: target,
                offset_in_item: px(0.),
            });
        } else {
            self.jump = Some(Jump {
                start: Instant::now(),
                from: list.logical_scroll_top(),
                target,
            });
        }
    }
    pub fn cancel_jump(&mut self) {
        self.jump = None;
    }
    pub fn advance(&mut self, list: &ListState, reduced: bool) -> bool {
        let Some(jump) = &self.jump else { return false };
        let progress = if reduced {
            1.
        } else {
            (jump.start.elapsed().as_secs_f32() / 0.24).min(1.)
        };
        let offset = jump.offset(list, progress);
        list.scroll_to(offset);
        if progress >= 1. {
            self.jump = None;
        }
        self.jump.is_some()
    }
}
impl Jump {
    fn offset(&self, list: &ListState, progress: f32) -> ListOffset {
        if progress >= 1. {
            return ListOffset {
                item_ix: self.target,
                offset_in_item: Pixels::ZERO,
            };
        }
        let t = progress * progress * (3. - 2. * progress);
        let at = self.from.item_ix as f32 * (1. - t) + self.target as f32 * t;
        let i = at.floor() as usize;
        let height = list.bounds_for_item(i).map_or(px(0.), |b| b.size.height);
        ListOffset {
            item_ix: i,
            offset_in_item: height * at.fract() + self.from.offset_in_item * (1. - t),
        }
    }
}
#[test]
fn slides_without_running_past_either_end() {
    assert_eq!(window(0, 0), 0..0);
    assert_eq!(window(0, 4), 0..4);
    assert_eq!(window(1, 1500), 0..13);
    assert_eq!(window(750, 1500), 744..757);
    assert_eq!(window(1499, 1500), 1487..1500);
    assert_eq!(preview("  one \n   two "), "one two");
    assert_eq!(preview(&"界".repeat(500)), "界".repeat(280));
    assert_eq!(preview("\n"), "");
}
#[test]
fn jumping_pauses_until_explicit_resume() {
    let list = ListState::new(3000, gpui::ListAlignment::Top, px(100.));
    let mut m = Minimap::default();
    assert!(!m.position(&list).shown);
    m.pause(&list, false);
    assert!(list.is_following_tail());
    m.jump(&list, 500, true);
    assert!(m.paused && !list.is_following_tail());
    assert_eq!(list.logical_scroll_top().item_ix, 500);
    m.jump(&list, 600, false);
    let jump = m.jump.as_ref().unwrap();
    assert_eq!(jump.offset(&list, 0.5).item_ix, 550);
    assert_eq!(jump.offset(&list, 1.).item_ix, 600);
    m.jump.as_mut().unwrap().start -= std::time::Duration::from_secs(1);
    assert!(!m.advance(&list, false));
    m.jump(&list, 800, false);
    assert!(!m.advance(&list, true));
    assert_eq!(list.logical_scroll_top().item_ix, 800);
    m.jump(&list, 600, true);
    list.splice(3000..3000, 1);
    assert_eq!(list.logical_scroll_top().item_ix, 600);
    m.pause(&list, false);
    assert!(list.is_following_tail());
}
