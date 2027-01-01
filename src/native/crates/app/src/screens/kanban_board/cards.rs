// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Card layout, drag targets and elapsed time labels.
use super::*;

impl Desktop {
    pub(super) fn card(
        &self,
        c: &Card,
        p: Palette,
        scope: &Scope,
        slot: (gpui::ListState, usize),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let t = &c.task;
        let k = &t.key;
        let space = self.board.space(&k.space);
        let known = space.is_some() && scope.team.is_empty();
        let spin = known
            && matches!(t.status.as_str(), "notstarted" | "blocked")
            && space.is_some_and(|s| s.parent.is_empty());
        let path = scope.chat(k, &self.path);
        let mut top = row()
            .gap(px(8.))
            .mb(px(8.))
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .id("assigned")
                    .tooltip(ui::tooltip::title(if c.human { "Human" } else { "Agent" }))
                    .child(icon(if c.human { PERSON } else { BOT }, 14., p.quiet).flex_none()),
            );
        let mut identity = row().min_w(px(6.)).flex_1().overflow_hidden().gap(px(6.));
        if scope.workspace.is_empty() || k.space != scope.workspace {
            let name = space.map_or(k.space.clone(), |s| {
                if !scope.workspace.is_empty() {
                    self.board
                        .space(&scope.workspace)
                        .and_then(|p| s.name.strip_prefix(&format!("{}-", p.name)))
                        .unwrap_or(&s.name)
                        .to_string()
                } else {
                    s.name.clone()
                }
            });
            identity = identity
                .child(if !scope.team.is_empty() {
                    div()
                        .id("owner")
                        .tooltip(ui::tooltip::title(t.owner.clone()))
                        .flex_none()
                        .child(ui::rows::avatar(
                            &t.owner,
                            p,
                            14.,
                            self.connection.picture(&self.profile, &t.owner_picture),
                        ))
                } else if !scope.workspace.is_empty() {
                    div()
                        .id("fork-name")
                        .tooltip(ui::tooltip::title(format!("In the fork {name}")))
                        .flex_none()
                        .child(icon(icons::FORK, 12., p.quiet))
                } else {
                    let color = match (space.is_some_and(|s| s.connected), self.dark) {
                        (true, true) => 0x05df72,
                        (true, false) => 0x00c950,
                        (false, true) => 0x52525c,
                        (false, false) => p.rail,
                    };
                    div()
                        .id("connection")
                        .tooltip(ui::tooltip::title(if space.is_some_and(|s| s.connected) {
                            "Agent Online"
                        } else {
                            "Agent Offline"
                        }))
                        .size(px(6.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(color))
                })
                .child(
                    text(name.clone(), 10., 15., p.quiet)
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .id("workspace")
                        .tooltip(ui::tooltip::title(name)),
                );
        }
        top = top.child(identity);
        let surface = if self.dark { p.hover } else { 0xf3f4f6 };
        let mut details = row().relative().gap(px(4.)).flex_none();
        if t.status == "cron" {
            details = details.child(icon(
                r#"<path stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
                12.,
                p.quiet,
            ));
        }
        let short_age = self.pages.narrow_board
            && self.path.contains("/chat/")
            && !matches!(t.status.as_str(), "cron" | "paused");
        let age = match t.status.as_str() {
            "cron" => t.run_label(),
            "paused" => "Paused".into(),
            _ if short_age => compact_age(
                t.created.map(|created| created.timestamp()),
                chrono::Utc::now().timestamp(),
                &t.age,
            ),
            _ => t.age.clone(),
        };
        let color = if t.status == "paused" {
            if self.dark { 0xff8904 } else { 0xf54900 }
        } else {
            p.quiet
        };
        let stamp = ui::rows::tracked(&age.to_uppercase(), 10., 0.5, color, FontWeight::MEDIUM)
            .id("card-age")
            .when(short_age, |d| d.tooltip(ui::tooltip::title(t.age.clone())));
        if spin {
            let key = k.clone();
            let title = t.title.clone();
            details = details.child(
                button(
                    format!("spin-{}", k.id),
                    "Spin up in a fork",
                    p,
                    cx,
                    move |t, _, cx| {
                        cx.stop_propagation();
                        t.spin(key.clone(), title.clone(), p, cx)
                    },
                )
                .tooltip(ui::tooltip::title("Spin up in a fork"))
                // Reserve the hover target so the timestamp stays in place.
                .w(px(14.))
                .justify_center()
                .flex_none()
                .opacity(0.)
                .group_hover("card", |s| s.opacity(1.))
                .focus_visible(|s| s.opacity(1.))
                .child(icon(
                    r#"<path d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
                    14.,
                    p.quiet,
                )),
            )
        }
        top = top.child(details.child(stamp));
        let accent = match t.status.as_str() {
            "paused" => 0xff8904,
            "rejected" => 0xfb2c36,
            _ if t.pending && t.status != "blocked" => 0xfdc700,
            "notstarted" => p.rail,
            _ => LANES[c.lane()].2,
        };
        let lane = c.lane();
        let index = slot.1;
        let item_key = k.path("card");
        let scope_key = format!("board/{}/{}", scope.team, scope.workspace);
        let mut item = button(
            format!("card-{}", k.id),
            t.title.clone(),
            p.on(theme::Interaction::Card),
            cx,
            move |t, _, _| t.visit(path.clone()),
        )
        .when_some(self.navigation.target(&item_key), |d, h| d.track_focus(h))
        .aria_description(format!(
            "{} card. Arrow keys navigate. Alt and arrows move the task. Shift F10 chooses a workspace.",
            LANES[lane].1
        ))
        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
            if e.keystroke.modifiers == gpui::Modifiers::default()
                && let Some((next, row)) = t.pages.board.adjacent_card(
                    lane,
                    index,
                    &e.keystroke.key,
                    t.path.contains("/chat/"),
                )
            {
                let Some(card) = t.pages.board.sorted(next).get(row).map(|c| &c.task.key) else {
                    return;
                };
                let item = card.path("card");
                t.reveal(format!("{scope_key}/{next}"), row, item, w, cx);
                cx.stop_propagation();
            }
        }))
        .group("card")
        .min_w_0()
        .overflow_hidden()
        .relative()
        .flex_col()
        .items_start()
        .flex_none()
        .w_full()
        .rounded(px(12.))
        .p(px(12.))
        .pl(px(16.))
        .bg(rgb(surface))
        .font_weight(FontWeight::MEDIUM)
        .child(
            div()
                .absolute()
                .top(px(12.))
                .bottom(px(12.))
                .left_0()
                .w(px(4.))
                .rounded_full()
                .bg(rgb(accent)),
        )
        .child(top)
        .child(
            text(
                t.title.clone(),
                13.,
                17.875,
                if c.lane() == 4 {
                    p.muted
                } else if self.dark {
                    0xe4e4e7
                } else {
                    0x364153
                },
            )
            .w_full()
            .when(c.lane()!=4, |d|d.group_hover("card",move |d|d.text_color(rgb(p.accent))))
            .truncate(),
        );
        if !c.agent.is_empty() {
            item = item.child(
                text(c.agent.clone(), 10., 15., p.quiet)
                    .mt(px(6.))
                    .truncate(),
            )
        }
        if let Some(tip) = task_list::blocker_hint(t) {
            item = item.child(
                row()
                    .id("waiting-on")
                    .mt(px(6.))
                    .gap(px(4.))
                    .tooltip(ui::tooltip::title(tip))
                    .child(icon(icons::WAITING_ICON, 12., p.quiet))
                    .child(text(
                        format!("Waiting on {}", t.waiting_on),
                        10.,
                        15.,
                        p.quiet,
                    )),
            );
        }
        if c.since > 0
            && matches!(
                t.status.as_str(),
                "ongoing" | "blocked" | "completed" | "rejected"
            )
        {
            let now = chrono::Utc::now().timestamp_millis();
            let worked = c.worked
                + if c.working > 0 {
                    (now - c.working) / 1000
                } else {
                    0
                };
            let active = t.status == "ongoing";
            let blocked = t.status == "blocked";
            let tone = match (active, blocked, self.dark) {
                (true, _, false) => 0x008236,
                (true, _, true) => 0x05df72,
                (_, true, false) => 0xe7000b,
                (_, true, true) => 0xff6467,
                _ => p.muted,
            };
            item = item.child(
                row()
                    .w_full()
                    .mt(px(8.))
                    .pt(px(6.))
                    .gap(px(4.))
                    .border_t_1()
                    .border_color(if self.dark {
                        rgba(0x3f3f4699)
                    } else {
                        rgba(0xe5e7ebb3)
                    })
                    .when(active || worked > 0, |d| {
                        d.child(icon(
                            r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#,
                            12.,
                            p.quiet,
                        ))
                        .child(
                            text(duration(worked), 10., 12., p.quiet)
                                .id("worked")
                                .tooltip(ui::tooltip::title("Time worked")),
                        )
                    })
                    .child(fill())
                    .when(active, |d| {
                        d.child(
                            div()
                                .size(px(6.))
                                .mx(px(3.))
                                .bg(rgb(0x00c950))
                                .rounded_full(),
                        )
                    })
                    .when(blocked, |d| {
                        d.child(icon(
                            r#"<circle cx="12" cy="12" r="9"/><path d="M10 9v6m4-6v6"/>"#,
                            12.,
                            tone,
                        ))
                    })
                    .child(
                        text(
                            state_label(&t.status, (now - c.since) / 1000),
                            10.,
                            if !active && !blocked && worked == 0 {
                                7.
                            } else {
                                12.
                            },
                            tone,
                        )
                        .min_w_0()
                        .whitespace_normal(),
                    ),
            )
        }
        if known && space.is_some_and(|s| s.connected) && (c.proposed || t.permission.is_some()) {
            let mut controls = row().gap(px(8.)).mt(px(12.)).flex_wrap();
            let mut can_allow = true;
            if let Some(prompt) = &t.permission {
                let (preview, whole) = task_list::permission_preview(prompt, p);
                item = item.child(preview);
                can_allow = whole;
                if !whole {
                    controls = controls.child(task_list::review_permission(
                        t,
                        scope.chat(k, &self.path),
                        p,
                        cx,
                    ));
                }
            }
            for allow in [true, false] {
                if allow && !can_allow {
                    continue;
                }
                let label = if !allow {
                    "Deny"
                } else if c.proposed {
                    "Assign to agent"
                } else {
                    "Allow"
                };
                let key = k.clone();
                let perm = t
                    .permission
                    .as_ref()
                    .map(|v| (v.message.clone(), v.request.clone()));
                controls = controls.child(
                    answer(
                        format!("{label}-{}", k.id),
                        label,
                        p,
                        cx,
                        move |t, _, cx| {
                            cx.stop_propagation();
                            if let Some((m, r)) = &perm {
                                t.dispatch(Command::Permission(
                                    key.clone(),
                                    m.clone(),
                                    r.clone(),
                                    allow,
                                ))
                            } else {
                                t.change_card(key.clone(), Change::Proposal(allow), cx)
                            }
                        },
                    )
                    .px(px(8.))
                    .py(px(4.))
                    .bg(rgb(if allow { p.ink } else { 0xc10007 }))
                    .child(text(label, 11., 16., p.stage)),
                )
            }
            item = item.child(controls)
        }
        if known {
            let key = k.clone();
            let moving = t.clone();
            let choose_workspace =
                move |t: &mut Desktop, w: &mut Window, cx: &mut Context<Desktop>| {
                    cx.stop_propagation();
                    t.selected = key.clone();
                    t.picked = Some(moving.clone());
                    t.move_dialog(false, p, w, cx);
                };
            let keyboard = choose_workspace;
            let picked = t.clone();
            item = item
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |t, e: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        t.selected = picked.key.clone();
                        t.picked = Some(picked.clone());
                        t.popup = Some(Popup::TaskContext(e.position));
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                    let k = &e.keystroke;
                    if k.key == "f10"
                        && k.modifiers.shift
                        && !k.modifiers.alt
                        && !k.modifiers.platform
                        && !k.modifiers.control
                    {
                        keyboard(t, w, cx);
                    }
                }));
            if c.movable() {
                let key = k.clone();
                item = item
                    .on_key_down(cx.listener(move |t, e: &gpui::KeyDownEvent, w, cx| {
                        if e.keystroke.modifiers.alt
                            && let Some(action) = t.pages.board.step(&key, &e.keystroke.key)
                        {
                            cx.stop_propagation();
                            // Focus goes with the card into its new lane.
                            if let Some(focus) = w.focused(cx) {
                                t.navigation.keep(key.path("card"), focus);
                            }
                            t.change_card(key.clone(), action, cx);
                        }
                    }))
                    .cursor_grab()
                    .on_drag(
                        Drag(k.clone(), t.title.clone(), p, c.lane()),
                        |d, _, _, cx| cx.new(|_| Drag(d.0.clone(), d.1.clone(), d.2, d.3)),
                    )
            }
            let lane = c.lane();
            if lane != 0 && lane != 4 {
                let key = k.clone();
                let below = move |w: &Window| {
                    slot.0.bounds_for_item(slot.1).is_some_and(|b| {
                        w.mouse_position().y > b.center().y + px(if slot.1 == 0 { 0. } else { 4. })
                    })
                };
                let indicator = below.clone();
                item = item
                    .drag_over::<Drag>(move |s, _, w, _| {
                        if indicator(w) {
                            s.border_b_2()
                        } else {
                            s.border_t_2()
                        }
                        .border_color(rgb(p.ink))
                    })
                    .on_drop(cx.listener(move |t, d: &Drag, w, cx| {
                        let next = if below(w) {
                            let cards = t.pages.board.sorted(lane);
                            let Some(index) = cards.iter().position(|c| c.task.key == key) else {
                                cx.stop_propagation();
                                return;
                            };
                            cards.get(index + 1).map(|c| c.task.key.clone())
                        } else {
                            Some(key.clone())
                        };
                        t.drop_card(d, lane, next.as_ref(), cx)
                    }))
            }
        }
        item
    }
}
fn duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let minutes = seconds / 60;
    let hours = minutes / 60;
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{minutes}m"),
        3600..86400 if minutes % 60 != 0 => format!("{hours}h {}m", minutes % 60),
        3600..86400 => format!("{hours}h"),
        _ if hours % 24 != 0 => format!("{}d {}h", hours / 24, hours % 24),
        _ => format!("{}d", hours / 24),
    }
}
fn state_label(status: &str, seconds: i64) -> String {
    let mark = match status {
        "completed" => "✓",
        "rejected" => "✗",
        _ => return duration(seconds),
    };
    match seconds {
        ..60 => format!("{mark} now"),
        60..3600 => format!("{mark} {}m ago", seconds / 60),
        3600..86400 => format!("{mark} {}h ago", seconds / 3600),
        _ => format!("{mark} {}d ago", seconds / 86400),
    }
}
#[test]
fn card_times() {
    assert_eq!(
        [-1, 59, 60, 3600, 3660, 86400, 90000].map(duration),
        ["0s", "59s", "1m", "1h", "1h 1m", "1d", "1d 1h"]
    );
    assert_eq!(state_label("ongoing", 45), "45s");
    assert_eq!(state_label("rejected", 0), "✗ now");
    assert_eq!(
        [60, 3600, 86400].map(|n| state_label("completed", n)),
        ["✓ 1m ago", "✓ 1h ago", "✓ 1d ago"]
    );
}
