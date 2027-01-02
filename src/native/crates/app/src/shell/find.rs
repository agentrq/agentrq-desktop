// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Find within one task. The editor owns no draft state. Only a completed
//! detail read is searchable: the list feed initially holds just the last reply.
use super::*;
use content::find::{Highlights, Hit, Text};
use gpui::{ListOffset, Subscription};
use std::{cell::Cell, rc::Rc, sync::Arc};
use ui::{
    editor::{Editor, EditorEvent, Mode},
    find::{CLOSE, FIND_NEXT, FIND_PREVIOUS, button},
};

pub(super) const TITLE: usize = usize::MAX;
const BAR_HEIGHT: f32 = 41.;

#[derive(PartialEq)]
struct Revision {
    feed: usize,
    title: String,
    outgoing: Vec<(String, bool)>,
}

impl Revision {
    fn new(t: &Thread, title: String) -> Self {
        let q = &t.chat.queue;
        let outgoing = q
            .posted
            .iter()
            .map(|p| (p.key.clone(), false))
            .chain(
                t.chat
                    .delayed
                    .iter()
                    .map(|p| (format!("delay-{}", p.seconds.entity_id().as_u64()), false)),
            )
            .chain(
                q.visible()
                    .iter()
                    .map(|p| (p.key.clone(), p.editor.is_some())),
            )
            .collect();
        Self {
            feed: t.revision,
            title,
            outgoing,
        }
    }
}

struct Row {
    index: usize,
    id: String,
    text: Vec<Text>,
    pending: Option<String>,
}

fn snapshot(t: &Thread, revision: &Revision) -> Vec<Row> {
    let mut rows = Vec::with_capacity(t.messages.len() + 1 + revision.outgoing.len());
    rows.push(Row {
        index: TITLE,
        id: "title".into(),
        text: vec![Text::Plain("title", revision.title.clone())],
        pending: None,
    });
    for (index, m) in t.messages.iter().enumerate() {
        if t.chat.hidden.contains(&index) {
            continue;
        }
        let mut text = Vec::new();
        let raw = t.raw.contains(&m.id);
        if matches!(
            m.activity,
            Some(content::activity::Activity::Permission { .. })
        ) {
            task_detail::approval::search_text(m, &mut text);
        } else if raw || (m.document.is_none() && m.card.is_none() && m.activity.is_none()) {
            text.push(Text::Plain("body", m.text.clone()));
        } else if !crate::questions::expired(m) && m.activity.is_none() {
            if m.card.is_none()
                || (m.metadata["type"] == "a2ui"
                    && m.surface.as_ref().is_some_and(|s| !s.shows(&m.text)))
            {
                if let Some(doc) = &m.document {
                    text.push(Text::Markdown(doc.clone()));
                }
            } else if m.metadata["mode"] == "form" {
                text.push(Text::Plain("body", m.text.clone()));
            }
            if let Some(card) = &m.card {
                card.search_text(&mut text);
            }
        }
        if let Some(note) = &m.note {
            text.push(if raw {
                Text::Plain(
                    "note",
                    m.metadata["agentNote"].as_str().unwrap_or_default().into(),
                )
            } else {
                Text::Markdown(note.clone())
            });
        }
        if let Some(badges) = t.chat.badges.get(&index) {
            text.extend(
                badges
                    .iter()
                    .enumerate()
                    .map(|(n, b)| Text::Label(n, "reaction", b.emoji.clone())),
            );
        }
        rows.push(Row {
            index,
            id: if m.id.is_empty() {
                format!("row-{index}")
            } else {
                m.id.clone()
            },
            text,
            pending: None,
        });
    }
    let q = &t.chat.queue;
    for (i, body) in q
        .posted
        .iter()
        .map(|p| &p.text)
        .chain(t.chat.delayed.iter().map(|p| &p.text))
        .chain(q.visible().iter().map(|p| &p.text))
        .enumerate()
    {
        let (id, editing) = &revision.outgoing[i];
        if *editing {
            continue;
        }
        rows.push(Row {
            index: t.messages.len() + i,
            id: id.clone(),
            text: vec![],
            pending: Some(body.clone()),
        });
    }
    rows
}

#[derive(Default)]
struct Results {
    rows: HashMap<usize, (String, Arc<[Hit]>)>,
    order: Vec<(usize, usize)>,
    outgoing: HashMap<usize, content::Document>,
    current: usize,
}

impl Results {
    fn scan(rows: &[Row], query: &str) -> Self {
        let mut result = Self::default();
        let Ok(pattern) = regex::RegexBuilder::new(&regex::escape(query))
            .case_insensitive(true)
            .build()
        else {
            return result;
        };
        for row in rows {
            let mut hits = vec![];
            for text in &row.text {
                text.matches(&pattern, &mut hits);
            }
            if let Some(body) = &row.pending {
                let doc = content::Document::parse(body);
                Text::Markdown(doc.clone()).matches(&pattern, &mut hits);
                result.outgoing.insert(row.index, doc);
            }
            if !hits.is_empty() {
                result.order.extend((0..hits.len()).map(|n| (row.index, n)));
                result.rows.insert(row.index, (row.id.clone(), hits.into()));
            }
        }
        result
    }
    fn anchor(&self) -> Option<(&str, usize)> {
        let &(row, n) = self.order.get(self.current)?;
        Some((&self.rows[&row].0, n))
    }
    fn retain(&mut self, old: &Self) {
        if let Some((id, n)) = old.anchor() {
            self.current = self
                .order
                .iter()
                .position(|(row, k)| *k == n && self.rows[row].0 == id)
                .unwrap_or_else(|| old.current.min(self.order.len().saturating_sub(1)));
        }
    }
    fn step(&mut self, back: bool) {
        let len = self.order.len();
        if len != 0 {
            self.current = (self.current + if back { len - 1 } else { 1 }) % len;
        }
    }
}

pub(super) struct Find {
    key: Key,
    field: Entity<Editor>,
    previous: Option<FocusHandle>,
    _subscriptions: [Subscription; 2],
    revision: Option<Revision>,
    rows: Arc<Vec<Row>>,
    query: String,
    results: Results,
    job: Option<gpui::Task<()>>,
    waiting: bool,
    failed: bool,
    reveal: Rc<Cell<bool>>,
    horizontal: ScrollHandle,
    queued_steps: isize,
    first_jump: bool,
    pub(super) description: ScrollHandle,
    pub(super) headroom: Rc<Cell<gpui::Pixels>>,
}

impl Find {
    fn status(&self) -> String {
        if self.failed {
            "History unavailable".into()
        } else if self.waiting || self.job.is_some() {
            "Searching…".into()
        } else if self.query.is_empty() {
            String::new()
        } else if self.results.order.is_empty() {
            "No results".into()
        } else {
            format!(
                "{} of {}",
                self.results.current + 1,
                self.results.order.len()
            )
        }
    }

    fn jump(&mut self, t: &mut Thread) {
        let Some(&(index, _)) = self.results.order.get(self.results.current) else {
            return;
        };
        t.chat.map.cancel_jump();
        t.list.pause_following_tail();
        self.horizontal = ScrollHandle::new();
        if index == TITLE {
            return;
        }
        self.reveal = Rc::new(Cell::new(true));
        if index == 0 {
            t.body_folded = false;
            return;
        }
        if let Some(m) = t.messages.get(index)
            && t.chat.collapsed.remove(&m.id)
        {
            t.list.remeasure_items(index..index + 1);
        }
        let list = &t.list;
        let visible = list.viewport_bounds();
        if list
            .bounds_for_item(index)
            .is_none_or(|b| b.top() < visible.top() || b.bottom() > visible.bottom())
        {
            list.scroll_to(ListOffset {
                item_ix: index,
                offset_in_item: px(0.),
            });
        }
    }

    pub(super) fn outgoing(&self, index: usize, id: &str) -> Option<&content::Document> {
        let (key, _) = self.results.rows.get(&index)?;
        if key != id {
            return None;
        }
        self.results.outgoing.get(&index)
    }

    pub(super) fn highlights(&self, index: usize, thread: &Thread) -> Highlights {
        let Some((_, hits)) = self.results.rows.get(&index) else {
            return Highlights::default();
        };
        let active = self
            .results
            .order
            .get(self.results.current)
            .filter(|x| x.0 == index)
            .map(|x| x.1);
        let mut h = Highlights {
            hits: hits.clone(),
            horizontal: active.map(|_| self.horizontal.clone()),
            active,
            reveal: None,
        };
        if active.is_some() && self.reveal.get() {
            let list = thread.list.clone();
            let description = self.description.clone();
            let pending = self.reveal.clone();
            let headroom = self.headroom.clone();
            let clearance = if index == 0 {
                px(0.)
            } else {
                px(BAR_HEIGHT + 6.)
            };
            h.reveal = Some(Rc::new(move |at, height, w, cx| {
                if !pending.replace(false) {
                    return;
                }
                let list = list.clone();
                let description = description.clone();
                let headroom = headroom.clone();
                // ListState is borrowed during layout. Adjust to the actual text
                // line afterwards, including lines far down inside a tall row.
                w.defer(cx, move |w, _| {
                    let bounds = if index == 0 {
                        description.bounds()
                    } else {
                        list.viewport_bounds()
                    };
                    let top = bounds.top() + clearance;
                    if at.y < top || at.y + height > bounds.bottom() {
                        let spare = (bounds.bottom() - top - height).max(px(0.));
                        let dy = at.y - top - spare * 0.4;
                        if index == 0 {
                            let mut offset = description.offset();
                            offset.y -= dy;
                            description.set_offset(offset);
                        } else {
                            // The first reply may have no earlier rows to scroll into.
                            // Add only the missing space, and only on navigation.
                            let before = -list.scroll_px_offset_for_scrollbar().y;
                            let missing = top - at.y - before;
                            if missing > px(0.) {
                                headroom.set((headroom.get() + missing).min(clearance));
                            }
                            list.scroll_by(dy);
                        }
                        w.refresh();
                    }
                });
            }));
        }
        h
    }
}

#[derive(Debug, PartialEq)]
enum Shortcut {
    Open,
    Step(bool),
    Close,
}
fn shortcut(k: &gpui::Keystroke, mac: bool, field: bool) -> Option<Shortcut> {
    let m = k.modifiers;
    let primary = if mac {
        m.platform && !m.control
    } else {
        m.control && !m.platform
    };
    if m.alt || m.function {
        return None;
    }
    match k.key.as_str() {
        "f" if primary && !m.shift => Some(Shortcut::Open),
        "g" if primary => Some(Shortcut::Step(m.shift)),
        "enter" if field && !m.control && !m.platform => Some(Shortcut::Step(m.shift)),
        "escape" if m == Default::default() => Some(Shortcut::Close),
        _ => None,
    }
}

impl Desktop {
    pub(super) fn find_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let field = self
            .find
            .as_ref()
            .is_some_and(|f| f.field.focus_handle(cx).is_focused(w));
        let Some(action) = shortcut(&e.keystroke, cfg!(target_os = "macos"), field) else {
            return;
        };
        if (!self.demo && !self.connection.signed)
            || self.popup.is_some()
            || self.commands.is_some()
            || self.preview.is_some()
            || self.maintenance.is_some()
            || self.navigation.has_dialog()
            || self
                .guest
                .as_ref()
                .is_some_and(|g| g.read(cx).contains_focus(w, cx))
        {
            return;
        }
        match action {
            Shortcut::Open => {
                let Some(key) = self.task_shown() else { return };
                if !self.threads.contains_key(&key) {
                    return;
                }
                self.open_find(key, w, cx);
            }
            _ if self.find.is_none() => return,
            Shortcut::Step(back) => self.find_step(back, cx),
            Shortcut::Close => self.close_find(w, cx),
        }
        w.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    fn open_find(&mut self, key: Key, w: &mut Window, cx: &mut Context<Self>) {
        self.trajectory = false;
        if self.find.is_none() {
            let t = &self.threads[&key];
            let selection = t
                .editor
                .iter()
                .chain(
                    t.chat
                        .queue
                        .visible()
                        .iter()
                        .filter_map(|p| p.editor.as_ref()),
                )
                .chain(self.title_edit.iter().map(|title| &title.field))
                .find(|e| e.focus_handle(cx).is_focused(w))
                .and_then(|e| {
                    let e = e.read(cx);
                    e.value()
                        .get(e.selection())
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                })
                .or_else(|| content::View::selected_text(w));
            let field = cx.new(|cx| {
                let mut e = Editor::new(Mode::Field, "Find in task", theme::palette(self.dark), cx);
                e.inline = Some(ui::editor::Inline {
                    size: 13.,
                    line: 20.,
                    height: 26.,
                    weight: FontWeight::NORMAL,
                });
                e.placeholder = Some("Find in task");
                if let Some(selection) = selection {
                    e.set_value(&selection, cx);
                }
                e
            });
            let changes = cx.subscribe(&field, |this, _, event, cx| {
                if matches!(event, EditorEvent::Changed) {
                    this.update_find(cx);
                    cx.notify();
                }
            });
            let feed = cx.observe_self(Self::update_find);
            self.find = Some(Find {
                key,
                field,
                previous: w.focused(cx),
                _subscriptions: [changes, feed],
                revision: None,
                rows: Default::default(),
                query: String::new(),
                results: Default::default(),
                job: None,
                waiting: false,
                failed: false,
                reveal: Default::default(),
                horizontal: ScrollHandle::new(),
                queued_steps: 0,
                first_jump: false,
                description: ScrollHandle::new(),
                headroom: Default::default(),
            });
            self.update_find(cx);
        }
        let field = &self.find.as_ref().unwrap().field;
        w.focus(&field.focus_handle(cx), cx);
        field.update(cx, |e, cx| e.select_all(cx));
    }

    fn update_find(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &mut self.find else { return };
        let Some(t) = self.threads.get(&f.key) else {
            self.find = None;
            return;
        };
        f.waiting = !self.demo && self.connection.signed && t.load.is_none();
        f.failed = !self.demo
            && self.connection.signed
            && t.load
                .as_ref()
                .is_some_and(|v| *v != client::live::DetailRead::Loaded);
        let query = f.field.read(cx).value();
        if query.is_empty() || f.waiting || f.failed {
            f.job = None;
            f.results = Results::default();
            f.queued_steps = 0;
            f.query.clear();
            return;
        }
        let title = self
            .connection
            .team_tasks
            .iter()
            .find(|t| t.key == f.key)
            .or_else(|| self.board.task(&f.key))
            .map_or_else(|| f.key.id.clone(), |t| t.title.clone());
        let revision = Revision::new(t, title);
        let changed = f.query != query;
        if f.revision.as_ref() != Some(&revision) {
            f.rows = Arc::new(snapshot(t, &revision));
            f.revision = Some(revision);
        } else if !changed {
            return;
        }
        if changed {
            f.first_jump = true;
            f.queued_steps = 0;
            f.results = Results::default();
        }
        f.query = query.into();
        let query = f.query.clone();
        let rows = f.rows.clone();
        // Dropping the previous task cancels its reply. The immutable input
        // survives rapid edits, and the renderer never scans the conversation.
        f.job = Some(cx.spawn(async move |weak, cx| {
            let mut next = cx
                .background_spawn(async move { Results::scan(&rows, &query) })
                .await;
            let _ = weak.update(cx, |d, cx| {
                let Some(f) = &mut d.find else { return };
                f.job = None;
                let steps = std::mem::take(&mut f.queued_steps);
                let jump = std::mem::take(&mut f.first_jump) || steps != 0;
                if !changed {
                    next.retain(&f.results);
                }
                if !next.order.is_empty() {
                    next.current = (next.current as isize + steps)
                        .rem_euclid(next.order.len() as isize)
                        as usize;
                }
                f.results = next;
                if jump && let Some(t) = d.threads.get_mut(&f.key) {
                    f.jump(t);
                }
                cx.notify();
            });
        }));
    }

    fn close_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.find.take()
            && let Some(previous) = f
                .previous
                .filter(|h| h.is_rendered(w))
                .or_else(|| self.focus.clone())
        {
            w.focus(&previous, cx);
        }
        cx.notify();
    }
    fn find_step(&mut self, back: bool, cx: &mut Context<Self>) {
        if let Some(f) = &mut self.find
            && let Some(t) = self.threads.get_mut(&f.key)
        {
            if f.job.is_some() {
                f.queued_steps += if back { -1 } else { 1 };
                return;
            }
            f.results.step(back);
            f.jump(t);
            cx.notify();
        }
    }

    pub(super) fn find_bar(
        &self,
        p: Palette,
        narrow: bool,
        pad: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let f = self.find.as_ref()?;
        let enabled = f.job.is_none() && !f.results.order.is_empty();
        let bar = row()
            .debug_selector(|| "task-find-bar".into())
            .absolute()
            .top_0()
            .right(px(pad))
            .when_else(narrow, |d| d.left(px(pad)), |d| d.w(px(370.)))
            .h(px(BAR_HEIGHT))
            .shadow(theme::shadow_md())
            .occlude()
            .gap(px(4.))
            .px(px(8.))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(8.))
            .bg(rgb(p.stage))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(5.))
                    .border_b_1()
                    .border_color(rgb(p.focus_edge()))
                    .child(f.field.clone()),
            )
            .child(text(f.status(), 12., 18., p.quiet).flex_none())
            .child(button(
                "Previous match",
                FIND_PREVIOUS,
                enabled,
                p,
                cx,
                |d, _, cx| d.find_step(true, cx),
            ))
            .child(button(
                "Next match",
                FIND_NEXT,
                enabled,
                p,
                cx,
                |d, _, cx| d.find_step(false, cx),
            ))
            .child(button(
                "Close find bar",
                CLOSE,
                true,
                p,
                cx,
                Self::close_find,
            ));
        Some(bar)
    }
}

#[cfg(test)]
mod tests;
