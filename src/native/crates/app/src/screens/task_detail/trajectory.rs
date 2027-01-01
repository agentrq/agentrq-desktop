// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use crate::shell::trace::*;
use gpui::{Toggled, uniform_list};
use serde_json::Value;
use std::{sync::Arc, time::Duration};

fn small(label: &str, size: f32, color: u32) -> Div {
    ui::rows::tracked(
        &label.to_uppercase(),
        size,
        size * 0.05,
        color,
        FontWeight::BLACK,
    )
    .flex_none()
}
fn tint(e: &Entry, dark: bool, status: bool) -> (u32, u32, u32) {
    let color = if status {
        match e.verdict() {
            "Denied" | "Failed" | "Declined" | "Cancelled" => 5,
            "Pending" | "Running" => 3,
            _ => 4,
        }
    } else if e.lane == 4 {
        match e.badge.as_str() {
            "WARNING" => 3,
            "ERROR" => 5,
            _ => 4,
        }
    } else {
        e.lane
    };
    let (dot, fg, bg, night, wash) = match color {
        0 => (0x00bcff, 0x0069a8, 0xf0f9ff, 0x00bcff, 0x132834),
        1 => (0x8e51ff, 0x7008e7, 0xf5f3ff, 0xa684ff, 0x241e31),
        2 => (0x00bba7, 0x00786f, 0xf0fdfa, 0x00d5be, 0x162929),
        3 => (0xffb900, 0xbb4d00, 0xfffbeb, 0xffb900, 0x302619),
        5 => (0xfb2c36, 0xc10007, 0xfef2f2, 0xff6467, 0x301a1d),
        _ => (0x99a1af, 0x4a5565, 0xf3f4f6, 0xd4d4d8, 0x27272a),
    };
    (
        if status && color == 4 { 0x00bc7d } else { dot },
        if dark { night } else { fg },
        if dark { wash } else { bg },
    )
}
fn tag(e: &Entry, dark: bool, status: bool, detail: bool) -> Div {
    let (_, fg, bg) = tint(e, dark, status);
    small(
        if status { e.verdict() } else { &e.badge },
        if status { 8. } else { 7. },
        fg,
    )
    .px(px(if detail { 6. } else { 4. }))
    .py(px(2.))
    .bg(rgb(bg))
    .rounded(px(4.))
}
fn stamp(ms: i64, full: bool, cx: &gpui::App) -> String {
    let Some(t) = chrono::DateTime::from_timestamp_millis(ms).filter(|_| ms != 0) else {
        return String::new();
    };
    let t = t.with_timezone(&chrono::Local).fixed_offset();
    let clock = cx
        .try_global::<AccountClock>()
        .copied()
        .unwrap_or_else(|| AccountClock::new("browser"));
    if !full {
        return message_age(t, chrono::Local::now().fixed_offset(), clock).to_uppercase();
    }
    t.format(if clock.0 {
        "%b %-d, %Y, %H:%M:%S"
    } else {
        "%b %-d, %Y, %I:%M:%S %p"
    })
    .to_string()
}
fn minimap(key: &Key, tr: &Trace, dark: bool, p: Palette, cx: &mut Context<Desktop>) -> Div {
    let count = tr.rows.len();
    let k = key.clone();
    let k2 = key.clone();
    let view = cx.weak_entity();
    let origin = tr.map_origin.clone();
    let capture = origin.clone();
    let map = tr.map.clone();
    let grid = gpui::canvas(
        move |bounds, _, _| capture.set(bounds.left()),
        move |bounds, _, w, cx| {
            let Some(entity) = view.upgrade() else { return };
            let Some(thread) = entity.read(cx).threads.get(&k) else {
                return;
            };
            let t = &thread.trace;
            let start = (ui::scale::units(-map.offset().x) / 9.) as usize;
            let end = (start + (ui::scale::units(map.bounds().size.width) / 9.) as usize + 3)
                .min(t.rows.len());
            let mut mark = |i: usize, j: usize, margin: f32, color: u32| {
                let rect = gpui::Bounds::new(
                    gpui::point(
                        bounds.left() + px(i as f32 * 9. - margin),
                        bounds.top() + px(j as f32 * 10. - margin),
                    ),
                    gpui::size(px(6. + 2. * margin), px(8. + 2. * margin)),
                );
                w.paint_quad(gpui::fill(rect, rgb(color)).corner_radii(px(1.)));
            };
            for i in start.saturating_sub(1)..end {
                let e = &t.rows[i];
                let dot = tint(e, dark, e.lane == 3).0;
                for j in 0..5 {
                    if t.selected == Some(i) {
                        mark(i, j, 2., if dark { 0xffffff } else { 0x101828 });
                        mark(i, j, 1., if dark { 0x18181b } else { 0xffffff })
                    }
                    mark(
                        i,
                        j,
                        0.,
                        if j == e.lane {
                            dot
                        } else if dark {
                            0x212124
                        } else {
                            0xf3f4f6
                        },
                    );
                }
            }
        },
    )
    .size_full();
    let labels = column()
        .gap(px(2.))
        .pr(px(8.))
        .border_r_1()
        .border_color(rgb(p.hover))
        .flex_none()
        .children(LANES.map(|label| row().h(px(8.)).child(small(label, 7., p.muted))));
    row()
        .flex_none()
        .h(px(69.))
        .gap(px(12.))
        .px(px(16.))
        .pb(px(4.))
        .border_b_1()
        .border_color(rgb(p.hover))
        .child(labels)
        .child(
            div()
                .id("trace-map")
                .track_scroll(&tr.map)
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .h(px(52.))
                .child(
                    div()
                        .id("trace-grid")
                        .w(px(count as f32 * 9.))
                        .h(px(48.))
                        .mt(px(2.))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(
                                move |d: &mut Desktop, ev: &gpui::MouseDownEvent, _, cx| {
                                    let ix = (ui::scale::units(ev.position.x - origin.get()) / 9.)
                                        as usize;
                                    if let Some(t) = d.threads.get_mut(&k2)
                                        && ix < t.trace.rows.len()
                                    {
                                        t.trace.select(ix, true);
                                        cx.notify()
                                    }
                                },
                            ),
                        )
                        .child(grid),
                ),
        )
}
fn chips(key: &Key, tr: &Trace, dark: bool, p: Palette, cx: &mut Context<Desktop>) -> Div {
    let mut bar = row()
        .id("trace-filters")
        .overflow_x_scroll()
        .flex_none()
        .h(px(41.))
        .gap(px(6.))
        .px(px(16.))
        .border_b_1()
        .border_color(rgb(p.hover));
    for i in [ALL, 0, 1, 2, 3, 4, FAILED] {
        let n = tr.counts[i];
        if i == FAILED && n == 0 {
            continue;
        }
        let name = if i == ALL {
            "All"
        } else if i == FAILED {
            "Failed"
        } else {
            LANES[i]
        };
        let on = tr.filter.unwrap_or(ALL) == i;
        let color = if on {
            if dark && i != FAILED { 0 } else { 0xffffff }
        } else if i == FAILED {
            if dark { 0xff6467 } else { 0xe7000b }
        } else {
            p.quiet
        };
        let k = key.clone();
        let chip = row()
            .id(("trace-filter", i))
            .role(Role::Button)
            .aria_label(format!("{name} {n}"))
            .aria_selected(on)
            .flex_none()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if on {
                if i == FAILED { 0xe7000b } else { p.accent }
            } else if i == FAILED {
                if dark { 0x5c2024 } else { 0xffc9c9 }
            } else {
                p.line
            }))
            .px(px(8.))
            .h(px(24.))
            .gap(px(3.))
            .when(on, |d| {
                d.bg(rgb(if i == FAILED {
                    0xe7000b
                } else if dark {
                    0xffffff
                } else {
                    0x101828
                }))
            })
            .when(n == 0, |d| d.opacity(0.4))
            .when(n > 0, |d| {
                d.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .focus_visible(ui::rows::focus_ring)
                    .on_click(cx.listener(move |d: &mut Desktop, _, _, cx| {
                        if let Some(t) = d.threads.get_mut(&k) {
                            let tr = &mut t.trace;
                            tr.filter = (!on && i != ALL).then_some(i);
                            tr.filter_rows();
                            tr.list
                                .0
                                .borrow()
                                .base_handle
                                .set_offset(Default::default());
                            cx.notify()
                        }
                    }))
            })
            .child(small(name, 9., color))
            .child(
                text(n.to_string(), 9., 14., color)
                    .font_weight(FontWeight::BOLD)
                    .opacity(0.6),
            );
        bar = bar.child(chip);
    }
    div().flex_none().child(bar)
}
impl Desktop {
    pub(in crate::shell) fn trace_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(k) = Key::from_path(&self.path) else {
            return false;
        };
        let Some(t) = self.threads.get_mut(&k) else {
            return false;
        };
        let tr = &mut t.trace;
        if matches!(key, "up" | "down" | "home" | "end") {
            tr.step(key);
            cx.notify();
            return true;
        }
        if let Some(e) = tr.selected.and_then(|i| tr.rows.get(i)) {
            let diff = tr
                .live
                .get(e.id.trim_start_matches("t-"))
                .is_some_and(|v| v["diff"].is_string());
            if let Some((name, _)) = e
                .tabs(diff)
                .into_iter()
                .find(|(_, h)| key.eq_ignore_ascii_case(h))
            {
                tr.tab = name;
                tr.expanded = false;
                tr.details.set_offset(Default::default());
                cx.notify();
                return true;
            }
        }
        false
    }
    fn earlier(&mut self, k: &Key, cx: &mut Context<Self>) {
        let Some(t) = self.threads.get_mut(k) else {
            return;
        };
        let tr = &mut t.trace;
        if tr.loading || tr.earlier == 0 {
            return;
        }
        let Some(api) = cx
            .try_global::<terminal::SessionClient>()
            .map(|v| v.0.clone())
        else {
            return;
        };
        let mut req = client::routes::get_workspaces_id_tasks_task_id_tool_calls(&k.space, &k.id)
            .query("limit", PAGE);
        if let Some(id) = tr
            .older
            .first()
            .or(tr.calls.first())
            .and_then(|c| c.id.as_deref())
        {
            req = req.query("before", id);
        }
        tr.loading = true;
        let k = k.clone();
        let profile = self.profile.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?
                        .block_on(req.send(&api))
                        .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |d, cx| {
                if d.profile != profile {
                    return;
                }
                let Some(t) = d.threads.get_mut(&k) else {
                    return;
                };
                let tr = &mut t.trace;
                tr.loading = false;
                match answer {
                    Ok(data) => {
                        let old = tr.first_visible().saturating_sub(1);
                        let anchor = tr.shown.get(old).map(|&ix| tr.rows[ix].id.clone());
                        let calls = data.tool_calls.unwrap_or_default();
                        tr.exhausted = calls.len() < PAGE;
                        tr.older.splice(0..0, calls.into_iter().map(Arc::new));
                        tr.dirty = true;
                        tr.refresh(&t.messages, &tr.query.clone());
                        if let Some(id) = anchor
                            && let Some(ix) = tr.shown.iter().position(|&ix| tr.rows[ix].id == id)
                        {
                            let handle = &tr.list.0.borrow().base_handle;
                            let mut offset = handle.offset();
                            let delta =
                                (ix + usize::from(tr.earlier > 0)) as f32 - (old + 1) as f32;
                            offset.y -= px(delta * 33.5);
                            handle.set_offset(offset);
                        }
                    }
                    Err(e) => d.toast = Some(format!("Failed to load earlier tool calls: {e}")),
                }
                cx.notify()
            });
        })
        .detach();
    }
    pub(super) fn trajectory_view(
        &mut self,
        key: &Key,
        p: Palette,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let dark = self.dark;
        let thread = self.threads.get_mut(key).unwrap();
        let search_bg = if dark { 0x27272a } else { 0xf9fafb };
        let mut field_p = p;
        field_p.stage = search_bg;
        let field = thread
            .activity_search
            .get_or_insert_with(|| {
                let input = cx.new(|cx| {
                    let mut e =
                        Editor::new(Mode::Field, "Search tool calls and messages", field_p, cx);
                    e.placeholder = Some("Search tool calls and messages...");
                    e.inline = Some(ui::editor::Inline {
                        size: 11.,
                        weight: FontWeight::MEDIUM,
                        line: 16.5,
                        height: 20.,
                    });
                    e
                });
                cx.subscribe(&input, |_, _, _: &EditorEvent, cx| cx.notify())
                    .detach();
                input
            })
            .clone();
        if field.read(cx).palette.stage != field_p.stage {
            field.update(cx, |e, cx| {
                e.palette = field_p;
                cx.notify()
            });
        }
        let tr = &mut thread.trace;
        let changed = tr.dirty || tr.message_len != thread.messages.len();
        tr.refresh(&thread.messages, field.read(cx).value());
        if changed {
            for e in &mut tr.rows {
                if e.lane == 1
                    && let Some(id) = &e.agent
                {
                    e.label = crate::conversation::agent_name(
                        self.board.space(&key.space),
                        &self.registry,
                        id,
                    );
                }
            }
            if !tr.query.is_empty() {
                tr.filter_rows()
            }
        }
        tr.scroll();
        if tr.reveal && !tr.measuring {
            tr.measuring = true;
            let entity = cx.entity_id();
            cx.defer(move |cx| cx.notify(entity));
        }
        if !tr.reveal {
            tr.measuring = false;
        }
        let mut root = column()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .bg(rgb(if dark { 0x18181b } else { 0xffffff }));
        if !tr.rows.is_empty() {
            root = root
                .child(minimap(key, tr, dark, p, cx))
                .child(chips(key, tr, dark, p, cx))
        }
        let k = key.clone();
        let on = tr.follow;
        if on
            && tr.timer.is_none()
            && tr.shown.last().copied() != tr.selected
            && !tr.shown.is_empty()
        {
            let target = key.clone();
            tr.timer = Some(cx.spawn(async move |d, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1500))
                    .await;
                let _ = d.update(cx, |d, cx| {
                    if let Some(t) = d.threads.get_mut(&target) {
                        let tr = &mut t.trace;
                        tr.timer = None;
                        if tr.follow
                            && let Some(ix) = tr
                                .selected
                                .and_then(|ix| tr.shown.binary_search(&ix).ok())
                                .and_then(|pos| tr.shown.get(pos + 1))
                        {
                            tr.select(*ix, false)
                        }
                        cx.notify()
                    }
                });
            }));
        }
        let bar = row()
            .gap(px(12.))
            .h(px(48.))
            .px(px(16.))
            .flex_none()
            .border_b_1()
            .border_color(rgb(p.hover))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h(px(31.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(search_bg))
                    .px(px(10.))
                    .gap(px(10.))
                    .child(icon(icons::SEARCH, 12., p.muted).flex_none())
                    .child(div().flex_1().min_w_0().overflow_hidden().child(field)),
            )
            .child(
                button("follow", "Follow", p, cx, move |d, _, _| {
                    if let Some(t) = d.threads.get_mut(&k) {
                        let tr = &mut t.trace;
                        tr.follow = !on;
                        tr.timer = None;
                        if tr.follow
                            && let Some(&ix) = tr.shown.last()
                        {
                            tr.select(ix, false)
                        }
                    }
                })
                .role(Role::Switch)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .gap(px(8.))
                .flex_none()
                .tooltip(move |_, cx| {
                    cx.new(|_| Tip("Show each new entry as it arrives".into(), p))
                        .into()
                })
                .child(small("Follow", 9., p.quiet))
                .child(
                    row()
                        .w(px(44.))
                        .h(px(24.))
                        .p(px(3.))
                        .border_1()
                        .border_color(rgb(if dark { 0x52525c } else { 0xd1d5dc }))
                        .rounded_full()
                        .bg(rgb(if on {
                            p.accent
                        } else if dark {
                            0x3f3f46
                        } else {
                            0xe5e7eb
                        }))
                        .when(on, |d| d.justify_end())
                        .child(div().size(px(16.)).rounded_full().bg(rgb(if dark {
                            if on { 0x18181b } else { 0x9f9fa9 }
                        } else {
                            0xffffff
                        }))),
                ),
            );
        let count = tr.shown.len() + usize::from(tr.earlier > 0);
        let k = key.clone();
        let scroller = tr.list.clone();
        let k2 = k.clone();
        let mut list = column()
            .w(gpui::relative(0.4))
            .flex_none()
            .h_full()
            .min_h_0()
            .border_r_1()
            .border_color(rgb(p.hover));
        if count == 0 {
            list = list.child(
                text(
                    if tr.rows.is_empty() {
                        "No activity recorded yet."
                    } else if !tr.query.is_empty() {
                        "No matches for this search."
                    } else {
                        "Nothing in this category."
                    },
                    11.,
                    16.5,
                    p.muted,
                )
                .text_center()
                .px(px(16.))
                .pt(px(40.)),
            );
        } else {
            list = list.child(
                div()
                    .id("trace-list")
                    .size_full()
                    .focusable()
                    .tab_stop(true)
                    .on_scroll(cx.listener(move |d, ev: &gpui::ScrollEvent, _, cx| {
                        if ev.delta.pixel_delta(px(16.)).y > px(0.)
                            && d.threads
                                .get(&k2)
                                .is_some_and(|t| t.trace.first_visible() == 0)
                        {
                            d.earlier(&k2, cx)
                        }
                    }))
                    .child(
                        uniform_list(
                            "trace-entries",
                            count,
                            cx.processor(move |d, range: std::ops::Range<usize>, _, cx| {
                                let Some(thread) = d.threads.get(&k) else {
                                    return vec![];
                                };
                                let tr = &thread.trace;
                                range
                                    .filter_map(|ix| {
                                        let k = k.clone();
                                        if tr.earlier > 0 && ix == 0 {
                                            let label = if tr.loading {
                                                "Loading…"
                                            } else {
                                                "Load earlier"
                                            };
                                            return Some(
                                                div().h(px(33.5)).child(
                                                    button(
                                                        "load-earlier",
                                                        label,
                                                        p,
                                                        cx,
                                                        move |d, _, cx| d.earlier(&k, cx),
                                                    )
                                                    .size_full()
                                                    .justify_center()
                                                    .when(tr.loading, |d| d.opacity(0.6))
                                                    .child(small(
                                                        &format!("{label} {}", tr.earlier),
                                                        9.,
                                                        p.quiet,
                                                    )),
                                                ),
                                            );
                                        }
                                        let &index =
                                            tr.shown.get(ix - usize::from(tr.earlier > 0))?;
                                        let e = &tr.rows[index];
                                        let active = tr.selected == Some(index);
                                        let color = if dark { 0xd4d4d8 } else { 0x364153 };
                                        let label =
                                            format!("{} {} {}", e.label, e.verdict(), e.preview);
                                        let tip = label.clone();
                                        let mut line = button(
                                            ("trace-entry", index),
                                            label,
                                            p,
                                            cx,
                                            move |d, _, _| {
                                                if let Some(t) = d.threads.get_mut(&k) {
                                                    t.trace.select(index, true)
                                                }
                                            },
                                        )
                                        .size_full()
                                        .rounded(px(0.))
                                        .px(px(12.))
                                        .gap(px(8.))
                                        .border_b_1()
                                        .border_color(rgb(if dark { 0x212124 } else { 0xf9fafb }))
                                        .when(active, |d| {
                                            d.bg(rgb(if dark { 0x27272a } else { 0xf3f4f6 }))
                                        })
                                        .aria_selected(active)
                                        .tooltip(move |_, cx| {
                                            cx.new(|_| Tip(tip.clone(), p)).into()
                                        })
                                        .when(!e.parent.is_empty(), |d| {
                                            d.pl(px(24.)).child(text("↳", 10., 14., p.quiet))
                                        })
                                        .child(tag(e, dark, false, false))
                                        .child(
                                            text(e.preview.clone(), 11., 16.5, color)
                                                .font_family(ui::fonts::system_mono())
                                                .flex_1()
                                                .min_w_0()
                                                .truncate(),
                                        );
                                        if let Some(ms) = e.elapsed {
                                            line = line.child(
                                                text(format!("{} ms", ms), 9., 14., p.muted)
                                                    .flex_none(),
                                            )
                                        }
                                        let stamp = stamp(e.time, false, cx);
                                        Some(div().h(px(33.5)).w_full().child(
                                            line.child(text(stamp, 9., 14., p.muted).flex_none()),
                                        ))
                                    })
                                    .collect::<Vec<Div>>()
                            }),
                        )
                        .track_scroll(&scroller)
                        .size_full(),
                    ),
            );
        }
        let details = detail(tr, key, p, dark, narrow, cx);
        root.child(bar)
            .child(row().flex_1().min_h_0().child(list).child(details))
    }
}

fn plain(raw: &str) -> String {
    let mut chars = raw.chars();
    let mut s = String::new();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.next() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.next() == Some('\\')) {
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if !ch.is_control() || matches!(ch, '\n' | '\t') {
            s.push(ch)
        }
    }
    s
}
fn clip(s: &str, expanded: bool) -> (&str, bool) {
    if expanded {
        return (s, false);
    }
    let end = s
        .match_indices('\n')
        .take(120)
        .nth(119)
        .map_or(s.len(), |(i, _)| i)
        .min(12000);
    let end = s.floor_char_boundary(end);
    (&s[..end], end < s.len())
}
fn code(value: &str, error: bool, dark: bool, p: Palette) -> Div {
    let (bg, ink, line) = match (error, dark) {
        (true, true) => (0x301a1d, 0xffa2a2, 0x301a1d),
        (true, false) => (0xfef2f2, 0x9f0712, 0xffc9c9),
        (false, true) => (0x09090b, 0xd4d4d8, 0x09090b),
        _ => (0xf9fafb, 0x1e2939, p.line),
    };
    text(value.to_owned(), 10., 15., ink)
        .font_family(ui::fonts::system_mono())
        .w_full()
        .flex_none()
        .bg(rgb(bg))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(line))
        .p(px(12.))
}
fn copy(
    key: &Key,
    raw: &str,
    copied: bool,
    p: Palette,
    cx: &mut Context<Desktop>,
) -> Stateful<Div> {
    let value = raw.to_owned();
    let k = key.clone();
    button("trace-copy", "Copy raw text", p, cx, move |d, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
        if let Some(t) = d.threads.get_mut(&k) {
            t.trace.copied = true
        }
        let k = k.clone();
        cx.spawn(async move |d, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            let _ = d.update(cx, |d, cx| {
                if let Some(t) = d.threads.get_mut(&k) {
                    t.trace.copied = false;
                    cx.notify()
                }
            });
        })
        .detach();
    })
    .tooltip(move |_, cx| cx.new(|_| Tip("Copy raw text".into(), p)).into())
    .p(px(2.))
    .child(icon(
        if copied {
            r#"<path d="M5 12l5 5L20 7" stroke-width="2"/>"#
        } else {
            icons::COPY
        },
        10.,
        p.muted,
    ))
}
fn detail(
    tr: &mut Trace,
    key: &Key,
    p: Palette,
    dark: bool,
    narrow: bool,
    cx: &mut Context<Desktop>,
) -> Div {
    let mut box_ = column()
        .id("entry")
        .track_scroll(&tr.details)
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .p(px(16.))
        .gap(px(12.));
    let Some(e) = tr.selected.and_then(|i| tr.rows.get(i)) else {
        return fill()
            .h_full()
            .child(box_.items_center().justify_center().child(text(
                "Select an entry to view details.",
                11.,
                16.5,
                p.muted,
            )));
    };
    let live = e.id.strip_prefix("t-").and_then(|id| tr.live.get(id));
    let diff = live
        .and_then(|a| a["diff"].as_str())
        .filter(|v| !v.is_empty());
    let output = live
        .and_then(|a| a["output"].as_str())
        .filter(|v| !v.is_empty())
        .unwrap_or(&e.output);
    let tabs = e.tabs(diff.is_some());
    if !tabs.iter().any(|(s, _)| *s == tr.tab) {
        tr.tab = "Summary"
    }
    let mut head = row()
        .flex_none()
        .gap(px(8.))
        .min_w_0()
        .child(tag(e, dark, false, true))
        .child(
            text(e.label.clone(), 13., 19.5, p.ink)
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::BOLD),
        );
    if e.lane == 3 {
        head = head.child(tag(e, dark, true, true))
    }
    let mut bar = row()
        .id("trace-tabs")
        .role(Role::TabList)
        .flex_none()
        .gap(px(4.))
        .overflow_x_scroll()
        .border_b_1()
        .border_color(rgb(p.hover));
    for (name, hint) in tabs {
        let k = key.clone();
        let active = tr.tab == name;
        let fg = if active { p.accent } else { p.muted };
        bar = bar.child(
            button(name, name, p, cx, move |d, _, _| {
                if let Some(t) = d.threads.get_mut(&k) {
                    let tr = &mut t.trace;
                    tr.tab = name;
                    tr.expanded = false;
                    tr.details.set_offset(Default::default())
                }
            })
            .role(Role::Tab)
            .aria_selected(active)
            .flex_none()
            .rounded(px(0.))
            .h(px(27.5))
            .px(px(10.))
            .gap(px(5.))
            .border_b_2()
            .border_color(if active { rgb(fg) } else { rgba(0) })
            .child(small(name, 9., fg))
            .when(!narrow, |d| {
                d.child(
                    small(hint, 9., fg)
                        .border_1()
                        .border_color(rgb(p.line))
                        .px(px(4.))
                        .rounded(px(4.)),
                )
            }),
        );
    }
    box_ = box_.child(head).child(bar);
    let mut body = column().gap(px(8.)).flex_none().min_w_0();
    let mut cut = false;
    if tr.tab == "Summary" {
        let mut fields = vec![];
        if e.lane == 3 {
            fields.push(("Tool", e.label.clone()));
            let mut status = e.verdict().to_string();
            if !e.person.is_empty() {
                status.push_str(&format!(" by {}", e.person))
            }
            fields.push(("Status", status));
            if let Some(ms) = e
                .elapsed
                .or_else(|| live.and_then(|v| v["durationMs"].as_u64()))
            {
                fields.push(("Duration", format!("{ms} ms")))
            }
            if !e.parent.is_empty() {
                fields.push(("Parent", e.parent.clone()))
            }
        } else {
            fields.push(match e.lane {
                2 => ("Kind", e.label.clone()),
                4 => ("Severity", e.badge.to_lowercase()),
                _ => ("Sender", e.label.clone()),
            });
            if !e.model.is_empty() {
                fields.push(("Model", e.model.clone()))
            }
            if !e.effort.is_empty() {
                fields.push(("Effort", e.effort.clone()))
            }
        }
        fields.push(("Created", stamp(e.time, true, cx)));
        let mut grid = column().gap(px(6.)).flex_none();
        for (name, value) in fields {
            grid = grid.child(
                row()
                    .items_start()
                    .child(
                        text(name, 11., 16.5, p.muted)
                            .font_weight(FontWeight::SEMIBOLD)
                            .w(px(80.))
                            .flex_none(),
                    )
                    .child(
                        text(value, 11., 16.5, p.ink)
                            .when(name == "Created" && narrow, |d| d.mr(px(-5.)))
                            .flex_1()
                            .min_w_0()
                            .when(name == "Tool", |d| d.font_family(ui::fonts::system_mono())),
                    ),
            );
        }
        body = body.child(grid);
        if !e.description.is_empty() {
            body = body.child(
                text(format!("\"{}\"", e.description), 11., 16.5, p.quiet)
                    .italic()
                    .border_l_2()
                    .border_color(rgb(p.line))
                    .pl(px(8.))
                    .mt(px(4.)),
            )
        }
        if e.lane == 3 && !e.output.is_empty() {
            let (s, more) = clip(&e.output, tr.expanded);
            cut = more;
            body = body.child(
                column()
                    .mt(px(13.))
                    .gap(px(4.))
                    .child(
                        row()
                            .justify_between()
                            .child(small("Error", 9., if dark { 0xff6467 } else { 0xc10007 }))
                            .child(copy(key, &e.output, tr.copied, p, cx)),
                    )
                    .child(code(&plain(s), true, dark, p)),
            );
        }
    } else {
        let raw = match tr.tab {
            "Output" => output,
            "Diff" => diff.unwrap_or_default(),
            _ => &e.input,
        };
        let message = tr.tab == "Content";
        let raw_mode = tr.raw.contains(&e.id);
        let parsed = (tr.tab == "Payload")
            .then(|| serde_json::from_str::<Value>(raw).ok())
            .flatten();
        let mut controls = row().justify_end().gap(px(4.)).flex_none();
        if message || parsed.is_some() {
            let id = e.id.clone();
            let k = key.clone();
            let label = if message { "MD" } else { "JSON" };
            controls = controls.child(
                button("trace-format", label, p, cx, move |d, _, _| {
                    if let Some(t) = d.threads.get_mut(&k)
                        && !t.trace.raw.remove(&id)
                    {
                        t.trace.raw.insert(id.clone());
                    }
                })
                .aria_selected(!raw_mode)
                .child(small(label, 8., if raw_mode { p.muted } else { p.ink })),
            );
        }
        if let Some(v) = &parsed {
            if let Some(url) = v["url"].as_str().filter(|s| web_link(s)) {
                let url = url.to_owned();
                controls = controls.child(
                    button("trace-url", "Open link", p, cx, move |_, _, cx| {
                        cx.open_url(&url)
                    })
                    .child(text("Open link", 10., 15., p.ink)),
                )
            }
            if let Some(path) = ["file_path", "filePath", "path"]
                .iter()
                .find_map(|n| v[n].as_str())
            {
                let file = path.to_owned();
                let target = key.clone();
                let saved = v["content"]
                    .as_str()
                    .or_else(|| {
                        (!output.is_empty()
                            && e.status == "completed"
                            && e.label.to_lowercase().starts_with("read"))
                        .then_some(output)
                    })
                    .map(str::to_owned);
                controls = controls.child(
                    button("trace-file", "Open file", p, cx, move |d, _, cx| {
                        if let Some(file) = d
                            .threads
                            .get(&target)
                            .and_then(|t| {
                                t.messages
                                    .iter()
                                    .flat_map(|m| &m.files)
                                    .find(|f| f.filename == file)
                            })
                            .cloned()
                        {
                            d.file(target.clone(), file, cx)
                        } else if let Some(s) = &saved {
                            d.present_file(crate::attachment::open(
                                crate::attachment::save_name(&file),
                                "text/plain",
                                s.as_bytes().to_vec(),
                            ))
                        } else {
                            d.toast = Some("File no longer available".into())
                        }
                    })
                    .child(text("Open file", 10., 15., p.ink)),
                );
            }
        }
        body = body.child(controls.child(copy(key, raw, tr.copied, p, cx)));
        let pretty = parsed
            .as_ref()
            .filter(|_| !raw_mode)
            .and_then(|v| serde_json::to_string_pretty(v).ok());
        let (shown, more) = clip(pretty.as_deref().unwrap_or(raw), tr.expanded);
        cut = more;
        if message {
            body = body
                .bg(rgb(if dark { 0x212124 } else { 0xf9fafb }))
                .rounded(px(8.))
                .p(px(12.));
            if raw_mode {
                body = body.child(text(
                    if shown.is_empty() {
                        "(empty message)".into()
                    } else {
                        shown.to_owned()
                    },
                    13.,
                    21.,
                    p.ink,
                ))
            } else {
                let doc = tr
                    .doc
                    .get_or_insert_with(|| content::Document::parse(shown));
                let view = tr.view.get_or_insert_with(|| {
                    let d = cx.weak_entity();
                    let k = key.clone();
                    let id = e.id.trim_start_matches("m-").to_owned();
                    View::new(
                        p,
                        std::rc::Rc::new(move |a, w, cx| {
                            let _ = d.update(cx, |d, cx| d.interact(&k, &id, a, w, cx));
                        }),
                        cx,
                    )
                });
                view.palette = p;
                body = body.child(doc.view(view));
            }
        } else if tr.tab == "Diff" {
            let mut lines = column().bg(rgb(p.hover)).rounded(px(8.)).overflow_hidden();
            for line in shown.lines() {
                let (bg, fg) = if line.starts_with('+') {
                    if dark {
                        (0x123429, 0x7bf1a8)
                    } else {
                        (0xdcfce7, 0x016630)
                    }
                } else if line.starts_with('-') {
                    if dark {
                        (0x301a1d, 0xffa2a2)
                    } else {
                        (0xffe2e2, 0x9f0712)
                    }
                } else {
                    (p.hover, p.ink)
                };
                lines = lines.child(
                    text(line.to_owned(), 10., 15., fg)
                        .bg(rgb(bg))
                        .font_family(ui::fonts::system_mono())
                        .px(px(8.)),
                );
            }
            body = body.child(lines);
        } else if tr.tab == "Output" && raw.is_empty() {
            body = body.child(text(
                if live.is_some() {
                    "No output."
                } else if matches!(e.status.as_str(), "running" | "completed" | "failed") {
                    "Output is shown only while the page is open, and is not kept."
                } else {
                    "No output reached this page."
                },
                11.,
                16.5,
                p.muted,
            ));
        } else {
            if let Some(v) = parsed.as_ref().filter(|_| !raw_mode)
                && let Some(cmd) = v["command"].as_str()
            {
                body = body.child(small("Command", 9., p.quiet)).child(code(
                    clip(cmd, tr.expanded).0,
                    false,
                    dark,
                    p,
                ))
            }
            body = body.child(code(
                if shown.is_empty() {
                    "(no payload recorded)"
                } else {
                    shown
                },
                false,
                dark,
                p,
            ));
        }
    }
    if cut || tr.expanded {
        let k = key.clone();
        let label = if cut { "Show all" } else { "Show less" };
        body = body.child(
            button("trace-expand", label, p, cx, move |d, _, _| {
                if let Some(t) = d.threads.get_mut(&k) {
                    t.trace.expanded = cut;
                    t.trace.doc = None
                }
            })
            .child(text(label, 11., 16.5, p.ink)),
        );
    }
    fill().h_full().child(box_.child(body).size_full())
}

#[test]
fn output_is_plain_and_truncation_keeps_character_boundaries() {
    assert_eq!(plain("\u{1b}[31merror\u{1b}[0m\nnext"), "error\nnext");
    assert_eq!(plain("\u{1b}]0;title\u{7}body"), "body");
    let long = "💬".repeat(5000);
    assert_eq!(clip(&long, false).0.len(), 12000);
    assert_eq!(clip(&long, true), (&*long, false));
    assert!(clip(&"line\n".repeat(121), false).1);
}
