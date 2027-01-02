// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V029 · Editable native graph, versioned workflow text and run history.
use super::*;
use ui::popover::Opener;
use ui::tooltip::{Hint, Side};
#[path = "workflow_graph.rs"]
pub(super) mod graph;
use graph::Graph;

const ISSUE_BADGE_WIDTH: f32 = 40.;
const GLOBAL_LINK_WIDTH: f32 = 42.;

pub(super) fn demo(key: &str) -> Value {
    let mut d = workflows::demo("");
    d["workflow"] = d["workflows"][usize::from(key == "wf1")].clone();
    d["workspaces"] = json!([{"id":"w0","name":"Observatory"}]);
    d["steps"] = json!([{"id":"s0","workspaceId":"w0","eventId":"e0","emitEventId":"e1","title":"Review the observation","assignee":"agent"},{"id":"s1","workspaceId":"w0","eventId":"e1","title":"Publish notes","assignee":"human"}]);
    if key == "wf1" {
        d["steps"] = json!([]);
        d["tasks"] = json!([]);
        d["text"] = json!("");
        return d;
    }
    d["tasks"] = event_detail::demo("e0")["tasks"].take();
    d["text"] = json!(
        "nightly_review\n  observation_ready → Observatory → sky_clear\n  sky_clear → Observatory"
    );
    d
}
pub(super) async fn load(api: Api, key: &str) -> Result<Value> {
    let (w, steps, events, spaces, runs) = tokio::try_join!(
        get_workflows_id(key).send(&api),
        get_workflows_id_steps(key).send(&api),
        get_events().send(&api),
        get_workspaces().send(&api),
        get_workflows_id_tasks(key).send(&api)
    )?;
    let mut d = json!({"workflow":w.workflow,"steps":steps.workflow_steps,"events":events.events,"workspaces":spaces.workspaces,"tasks":runs.tasks});
    d["positions"] = match &d["workflow"]["layout"] {
        Value::String(raw) => serde_json::from_str(raw).unwrap_or_default(),
        v => v.clone(),
    };
    if !d["positions"].is_object() {
        d["positions"] = json!({})
    }
    if let Ok(t) = get_workflows_id_text(key).send(&api).await {
        d["text"] = json!(t.text);
        d["version"] = json!(t.version)
    }
    let mut frontier = vec![s(&d["workflow"]["startEventId"]).to_owned()];
    for step in list(&d["steps"]) {
        frontier.push(s(&step["emitEventId"]).into())
    }
    let mut triggers = vec![];
    let mut seen = HashSet::new();
    while let Some(event) = frontier.pop() {
        if event.is_empty() || !seen.insert(event.clone()) {
            continue;
        }
        match get_events_id_triggers(&event).send(&api).await {
            Ok(resp) => {
                for trigger in resp.event_triggers.unwrap_or_default() {
                    if let Some(next) = &trigger.emit_event_id {
                        frontier.push(next.clone())
                    }
                    triggers.push(trigger)
                }
            }
            Err(_) => d["partial"] = json!(true),
        }
    }
    d["triggers"] = json!(triggers);
    if list(&d["triggers"])
        .iter()
        .any(|t| t["targetKind"] == "project")
    {
        d["projects"] = json!(event_detail::projects(&api).await.unwrap_or_default());
    }
    Ok(d)
}
fn move_node(x: f32, y: f32, key: &str) -> Option<(f32, f32)> {
    match key {
        "left" => Some(((x - 16.).max(0.), y)),
        "right" => Some((x + 16., y)),
        "up" => Some((x, (y - 16.).max(0.))),
        "down" => Some((x, y + 16.)),
        _ => None,
    }
}
#[std::prelude::v1::test]
fn keyboard_layout_keeps_nodes_on_the_canvas() {
    for (key, pos) in [
        ("left", (0., 8.)),
        ("right", (24., 8.)),
        ("up", (8., 0.)),
        ("down", (8., 24.)),
    ] {
        assert_eq!(move_node(8., 8., key), Some(pos));
    }
    assert_eq!(move_node(8., 8., "tab"), None);
}
type NodeDrag = (String, Point<Pixels>, Point<Pixels>, bool);

fn drag_position(drag: &mut NodeDrag, pointer: Point<Pixels>) -> Option<Value> {
    let (_, start, origin, moved) = drag;
    let delta = pointer - *start;
    if !*moved && ui::scale::units(delta.x).hypot(ui::scale::units(delta.y)) < 4. {
        return None;
    }
    *moved = true;
    let pos = *origin + delta;
    let coordinate = |v| ui::scale::units(v).round().max(0.) as u32;
    Some(json!({"x":coordinate(pos.x),"y":coordinate(pos.y)}))
}

// A fast drag may leave the chart before another mouse move arrives. Consume
// the release once and use its position even when it lands outside the chart.
fn drop_position(drag: &mut Option<NodeDrag>, pointer: Point<Pixels>) -> Option<(String, Value)> {
    let mut drag = drag.take()?;
    let position = drag_position(&mut drag, pointer)?;
    Some((drag.0, position))
}

fn end_drag(o: &mut Ops, e: &MouseUpEvent, _: &mut Window, cx: &mut Cx) {
    if let Some((key, position)) = drop_position(&mut o.drag, e.position) {
        o.data["positions"][&key] = position;
        persist(o, cx, false);
        cx.notify()
    }
}

#[std::prelude::v1::test]
fn drag_uses_release_outside_chart_once_and_ignores_small_click_motion() {
    let at = |x, y| point(px(x), px(y));
    let start = || Some(("step:1".to_owned(), at(30., 50.), at(12., 20.), false));
    let mut drag = start();
    assert_eq!(drop_position(&mut drag, at(32., 52.)), None);
    assert!(drag.is_none());

    let mut drag = start();
    let outside = at(1., 502.6);
    assert_eq!(
        drop_position(&mut drag, outside),
        Some(("step:1".into(), json!({"x":0,"y":473})))
    );
    assert_eq!(drop_position(&mut drag, outside), None);

    let mut drag = start();
    assert_eq!(
        drag_position(drag.as_mut().unwrap(), at(30., 54.)),
        Some(json!({"x":12,"y":24}))
    );
    assert_eq!(
        drop_position(&mut drag, at(31., 51.)),
        Some(("step:1".into(), json!({"x":13,"y":21})))
    );
}

fn persist(o: &mut Ops, cx: &mut Cx, reset: bool) {
    let patch = PatchWorkflowsIdBody {
        layout: Some(json!(o.data["positions"].to_string())),
        ..Default::default()
    };
    save!(o, cx, patch_workflows_id(&o.id, &patch), move |o, _, cx| {
        if reset {
            o.notice("Layout reset", cx)
        }
    })
}
fn step_form(o: &mut Ops, cx: &mut Cx) -> Div {
    let editing = !id(&o.item).is_empty();
    let body = o.task_form(cx);
    o.form(
        if editing { "Edit step" } else { "Add step" },
        body,
        if editing { "Save" } else { "Add step" },
        cx,
        |o, cx| {
            let Some(mut payload) = o.task_input(cx) else {
                return;
            };
            let step = id(&o.item);
            let event = s(&o.item["eventId"]);
            if graph::cycle(
                list(&o.data["steps"]),
                &step,
                event,
                s(&payload["emitEventId"]),
            ) {
                o.error = "Choose a different event. This would create a cycle.".into();
                return;
            }
            if o.demo {
                payload["eventId"] = json!(event);
                let steps = o.data["steps"]
                    .as_array_mut()
                    .expect("demo workflows contain a step list");
                if let Some(v) = steps.iter_mut().find(|v| id(v) == step) {
                    payload["id"] = json!(step);
                    *v = payload
                } else {
                    payload["id"] = json!(format!("new-{}", steps.len()));
                    steps.push(payload)
                }
                o.close();
                return;
            }
            if step.is_empty() {
                payload["eventId"] = json!(event);
                save!(
                    o,
                    cx,
                    post_workflows_id_steps(&o.id, &Default::default()).json(&payload),
                    Ops::saved
                )
            } else {
                o.update_task(cx)
            }
        },
    )
}
fn step_buttons(o: &Ops, step: &Value, cx: &Cx) -> Div {
    // A press on a button is not one on the card, which would edit the step.
    let mut row = line()
        .gap_0()
        .mr(px(-4.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    for (title, glyph, panel) in [
        (
            "Stop firing",
            r#"<path stroke-width="2" d="M13.181 8.68a4.503 4.503 0 0 1 1.903 6.405m-9.768-2.782L3.56 14.06a4.5 4.5 0 0 0 6.364 6.365l3.129-3.129m5.614-5.615 1.757-1.757a4.5 4.5 0 0 0-6.364-6.365l-4.5 4.5c-.258.26-.479.541-.661.84m1.903 6.405a4.495 4.495 0 0 1-1.242-.88 4.483 4.483 0 0 1-1.062-1.683m6.587 2.345 5.907 5.907m-5.907-5.907L8.898 8.898M2.991 2.99 8.898 8.9" />"#,
            "Clear",
        ),
        ("Edit step", PENCIL, "Step"),
        ("Remove step", BIN, "Remove"),
    ] {
        if panel == "Clear" && s(&step["emitEventId"]).is_empty() {
            continue;
        }
        let v = step.clone();
        let found = format!("{panel}-{}", id(step));
        row = row.child(
            o.action(format!("{panel}-{}", id(step)), "", cx, move |o, cx| {
                if panel == "Clear" {
                    let key = id(&v);
                    if o.demo {
                        if let Some(step) = o.data["steps"]
                            .as_array_mut()
                            .and_then(|rows| rows.iter_mut().find(|row| id(row) == key))
                        {
                            step["emitEventId"] = json!("")
                        }
                    } else {
                        save!(
                            o,
                            cx,
                            patch_workflows_id_steps_step_id(
                                &o.id,
                                &key,
                                &PatchWorkflowsIdStepsStepIdBody {
                                    emit_event_id: Some(String::new()),
                                    ..Default::default()
                                }
                            ),
                            Ops::saved
                        )
                    }
                } else {
                    o.open(panel, v.clone())
                }
            })
            .aria_label(title)
            .hint(
                if panel == "Clear" {
                    format!(
                        "Clear: stop firing {}",
                        workflows::lookup(&o.data, "events", s(&step["emitEventId"]))
                    )
                } else {
                    title.to_owned()
                },
                Side::Top,
                o.p,
            )
            .child(icon(glyph, 14., o.p.muted))
            .debug_selector(move || found.clone())
            .size(px(24.))
            .px_0(),
        )
    }
    row
}
fn graph_view(o: &mut Ops, g: &Graph, cx: &mut Cx) -> Div {
    let p = o.p;
    let narrow = o.stacked_graph;
    let width = g.width;
    let dark = p.stage == ui::theme::DARK.stage;
    let mut chart = col().relative().flex_none();
    if !narrow {
        let w = g.nodes.iter().map(|n| n.x + width + 32.).fold(0., f32::max);
        let h = g.nodes.iter().map(|n| n.y + 100.).fold(0., f32::max);
        let curves: Vec<_> = g
            .edges
            .iter()
            .map(|&(a, b)| {
                let (u, v) = (&g.nodes[a], &g.nodes[b]);
                (
                    u.x + width,
                    u.y + 34.,
                    v.x,
                    v.y + 34.,
                    u.external || v.external,
                )
            })
            .collect();
        chart = chart.w(px(w)).h(px(h)).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    for &(x, y, u, v, dashed) in &curves {
                        let at = |x, y| bounds.origin + point(px(x), px(y));
                        let bend = ((u - x) / 2.).max(30.);
                        let stroke = PathBuilder::stroke(px(1.5));
                        let mut path = if dashed {
                            stroke.dash_array(&[px(4.), px(3.)])
                        } else {
                            stroke
                        };
                        path.move_to(at(x, y));
                        path.cubic_bezier_to(at(u, v), at(x + bend, y), at(u - bend, v));
                        let color = rgba(match (dark, dashed) {
                            (true, true) => 0x52525c99,
                            (false, true) => 0xd1d5dc99,
                            (true, false) => 0x52525cff,
                            (false, false) => 0xd1d5dcff,
                        });
                        if let Ok(curve) = path.build() {
                            window.paint_path(curve, color)
                        }
                        // Arrowheads stay solid even on the dashed global paths.
                        let mut tip = PathBuilder::stroke(px(1.575));
                        tip.move_to(at(u - 5.25, v - 4.2));
                        tip.line_to(at(u, v));
                        tip.line_to(at(u - 5.25, v + 4.2));
                        if let Ok(tip) = tip.build() {
                            window.paint_path(tip, color)
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        );
    }
    let stack = g.stack();
    for (index, node) in g.nodes.iter().enumerate() {
        let is_event = node.task.is_none();
        let mut top = line().h(px(20.));
        let title = if let Some(task) = &node.task {
            if task["targetKind"] == "project" {
                top = top.child(
                    ui::rows::tracked("ISSUE", 9., 0.45, p.quiet, FontWeight::BLACK)
                        .bg(rgb(p.line))
                        .rounded(px(4.))
                        .w(px(ISSUE_BADGE_WIDTH))
                        .justify_center()
                        .py(px(2.))
                        .flex_none(),
                );
            } else if s(&task["targetKind"]).is_empty()
                && let Some(agent) = list(&o.data["workspaces"])
                    .iter()
                    .find(|v| v["id"] == task["workspaceId"])
                    .and_then(|ws| ws["agentClient"]["name"].as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                top = top
                    .child(ui::agent_logo(agent, 18., p, false, false, p.stage))
                    .gap(px(6.))
            }
            top = top.child(o.note(node.label.clone()).truncate().flex_1());
            if task["status"] == "paused" {
                top = top.child(tipped(
                    o.note("Paused"),
                    format!("paused-{}", node.key),
                    event_detail::PAUSED_SINCE_LEFT.into(),
                ));
            }
            if node.external {
                top = top.child(
                    o.link("GLOBAL", format!("/events/{}", node.event), cx)
                        .px_0()
                        .w(px(GLOBAL_LINK_WIDTH))
                        .h(px(20.))
                        .text_size(px(9.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(if dark { 0x71717a } else { 0x99a1af })),
                )
            } else {
                top = top.child(step_buttons(o, task, cx))
            }
            s(&task["title"]).to_owned()
        } else {
            let label = if index == 0 { "START EVENT" } else { "EVENT" };
            top = top.child(
                grow().child(
                    ui::rows::tracked(
                        label,
                        9.,
                        0.1,
                        if dark { 0xc4b4ff } else { 0x7008e7 },
                        FontWeight::BLACK,
                    )
                    .whitespace_nowrap()
                    .justify_center()
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(rgb(if dark { 0x30165e } else { 0xede9fe }))
                    .w(px(if index == 0 { 81. } else { 46. }))
                    .font_weight(FontWeight::BLACK),
                ),
            );
            if !node.external {
                let event = node.event.clone();
                top = top.child(
                    o.action(format!("add-{event}"), "", cx, move |o, _| {
                        o.open(
                            "Step",
                            json!({"eventId":event,"assignee":"agent","body":"{{EVENT_PAYLOAD}}"}),
                        )
                    })
                    .aria_label(format!("Add a step to {}", node.label))
                    .px_0()
                    .size(px(16.))
                    .child(icon(
                        PLUS,
                        14.,
                        if dark { 0xa684ff } else { 0x8e51ff },
                    )),
                )
            }
            node.label.clone()
        };
        let key = node.key.clone();
        let step = node.task.clone().filter(|_| !node.external);
        let tip = node.tooltip(s(&o.data["workflow"]["startEventId"]));
        let mut card = col()
            .flex_none()
            .h(px(68.))
            .px(px(14.))
            .justify_center()
            .gap(px(4.))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(if is_event {
                if dark { 0x381c6b } else { 0xddd6ff }
            } else if node.external {
                p.rail
            } else {
                p.line
            }))
            .bg(rgb(if is_event {
                if node.external {
                    if dark { 0x170f20 } else { 0xf9f8fd }
                } else if dark {
                    0x150d26
                } else {
                    0xf5f3ff
                }
            } else if node.external {
                if dark { 0x141416 } else { 0xfafafb }
            } else {
                p.stage
            }))
            .when(node.external, |d| d.border_dashed())
            .child(top)
            .child(
                text(
                    title.clone(),
                    13.,
                    18.,
                    if !is_event {
                        p.ink
                    } else if dark {
                        0xc4b4ff
                    } else {
                        0x7008e7
                    },
                )
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .when(is_event, |d| {
                    d.font_family(ui::fonts::system_mono())
                        .font_weight(FontWeight::BOLD)
                }),
            );
        if narrow {
            let row = &stack[index];
            let rail = |level: usize| {
                div()
                    .absolute()
                    .top(px(-17.))
                    .left(px(9. + 24. * (level as f32 - row.indent as f32)))
                    .border_l_2()
                    .border_color(rgb(if dark { 0x3f3f46 } else { 0xd1d5dc }))
            };
            card = card
                .relative()
                .ml(px(24. * row.indent as f32))
                .children(row.rails.iter().map(|&level| rail(level).bottom(px(-1.))))
                .when(index > 0, |d| {
                    d.mt(px(16.)).child(if row.elbow {
                        rail(row.indent - 1)
                            .h(px(50.))
                            .w(px(14.))
                            .rounded_bl(px(4.))
                            .border_b_2()
                    } else {
                        rail(row.indent).h(px(16.))
                    })
                });
        } else {
            let origin = point(px(node.x), px(node.y));
            let id = key.clone();
            let (x, y) = (node.x, node.y);
            let pressed = key.clone();
            let found = key.clone();
            let movable = card
                .id(format!("position-{key}"))
                .debug_selector(move || found.clone())
                .hint(tip, Side::Top, p)
                .role(Role::Group)
                .aria_label(format!("Move {title}"))
                .aria_description(format!("Use arrows to move. Position {x:.0}, {y:.0}."))
                .focusable()
                .tab_stop(true)
                .focus_visible(ui::rows::focus_ring)
                .on_key_down(cx.listener(move |o, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.modifiers == Modifiers::default()
                        && !o.busy
                        && let Some((x, y)) = move_node(x, y, &e.keystroke.key)
                    {
                        o.data["positions"][&id] = json!({"x":x,"y":y});
                        persist(o, cx, false);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .absolute()
                .left(origin.x)
                .top(origin.y)
                .w(px(width))
                .cursor_move()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |o, e: &MouseDownEvent, _, _| {
                        // A layout is not sent while another answer is due, and
                        // that answer closes the form a click would open.
                        if !o.busy {
                            o.drag = Some((key.clone(), e.position, origin, false));
                        }
                    }),
                )
                // Released where it was pressed, without moving: a click.
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |o, _, _, cx| {
                        if let Some(step) = &step
                            && matches!(&o.drag, Some((k, _, _, false)) if *k == pressed)
                        {
                            o.drag = None;
                            o.open("Step", step.clone());
                            cx.notify()
                        }
                    }),
                );
            chart = chart.child(movable);
            continue;
        }
        let mut card = card
            .id(format!("node-{key}"))
            .debug_selector(move || key.clone());
        if let Some(step) = step {
            card = card
                .cursor_pointer()
                .on_click(cx.listener(move |o, _, _, cx| {
                    if !o.busy {
                        o.open("Step", step.clone());
                        cx.notify()
                    }
                }));
        }
        chart = chart.child(card.hint(tip, Side::Top, p))
    }
    div().child(
        div()
            .id("graph")
            .when(!narrow, |d| {
                d.border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(if dark { 0x111113 } else { 0xfbfbfc }))
                    .rounded(px(12.))
            })
            .overflow_x_scroll()
            .child(chart)
            .on_mouse_move(cx.listener(|o, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && let Some(drag) = &mut o.drag
                    && let Some(position) = drag_position(drag, e.position)
                {
                    o.data["positions"][&drag.0] = position;
                    cx.notify()
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(end_drag))
            .on_mouse_up_out(MouseButton::Left, cx.listener(end_drag)),
    )
}
impl Ops {
    pub(super) fn workflow_dirty(&self, cx: &App) -> bool {
        self.key == "V029"
            && self
                .fields
                .get("workflow-text")
                .is_some_and(|f| f.read(cx).value() != s(&self.data["text"]))
    }
}
// Save and Discard both drop the editor and start an asynchronous reload.
// Recreating it from the pre-reload text makes the previous version a new
// unsaved edit as soon as the response arrives.
fn wait_for_text(busy: bool, has_editor: bool) -> bool {
    busy && !has_editor
}

#[std::prelude::v1::test]
fn text_reload_does_not_reopen_a_stale_draft() {
    assert!(wait_for_text(true, false));
    assert!(!wait_for_text(true, true)); // keep edits made during a save
    assert!(!wait_for_text(false, false));
    assert!(!wait_for_text(false, true));
}

fn workflow_text(o: &mut Ops, cx: &mut Cx) -> Div {
    if wait_for_text(o.busy, o.fields.contains_key("workflow-text")) {
        return ui::loading::pending(&o.route, o.p);
    }
    let Some(initial) = o.data["text"].as_str().map(str::to_owned) else {
        return o.card().child("Workflow text didn’t load.").child(o.action(
            "retry-text",
            "Try again",
            cx,
            Ops::reload,
        ));
    };
    let field = o.field("workflow-text", "Workflow text", &initial, 18, cx);
    let mut panel = col().gap(px(12.));
    if o.panel == "Conflict" {
        panel = panel
            .when(o.item["text"]==o.data["text"],|d|d.child(o.note("The text reads the same: a step's title or instructions changed, and saving text writes over them.")))
            .child(crate::screens::field_clash(
                "text",
                &o.item["text"],
                &json!(field.read(cx).value().to_string()),
                o.p,
                o.narrow,
            ))
            .child(
                wrap()
                    .child(o.action("saved", "Use the saved one", cx, |o, _| {
                        o.data["text"] = o.item["text"].clone();
                        o.data["version"] = o.item["version"].clone();
                        o.close()
                    }))
                    .child(o.action("mine", "Keep mine", cx, |o, _| {
                        o.data["version"] = o.item["version"].clone();
                        o.data["text"] = o.item["text"].clone();
                        o.panel.clear()
                    })),
            );
    }
    let discard = ui::forms::Action::Secondary.render(
        "discard",
        "Discard",
        o.p,
        !o.workflow_dirty(cx) || o.busy,
        cx.listener(|o, _, _, cx| {
            o.close();
            o.reload(cx);
            cx.notify();
        }),
    );
    let save = ui::forms::Action::Primary.render(
        "save-workflow-text",
        "Save",
        o.p,
        o.busy || o.panel == "Conflict",
        cx.listener(move |o, _, _, cx| {
            if o.panel == "Conflict" {
                return;
            }
            if !o.workflow_dirty(cx) {
                o.notice("No changes to save", cx);
                return;
            }
            let written = o.fields["workflow-text"].read(cx).value().to_owned();
            let key = o.id.clone();
            let version = o.data["version"].clone();
            let submitted = written.clone();
            if o.demo {
                o.data["text"] = json!(written);
                return;
            }
            o.execute(
                true,
                cx,
                move |api| async move {
                    let now = get_workflows_id_text(&key).send(&api).await?;
                    if json!(now.version) != version {
                        return Ok(json!({"conflict":true,"latest":now}));
                    }
                    put_workflows_id_text(
                        &key,
                        &PutWorkflowsIdTextBody {
                            text: Some(written),
                            version: now.version,
                            ..Default::default()
                        },
                    )
                    .send(&api)
                    .await?;
                    Ok(Value::Null)
                },
                move |o, d, cx| {
                    if d.is_null() {
                        o.notice("Workflow saved", cx);
                        if o.fields
                            .get("workflow-text")
                            .is_some_and(|e| e.read(cx).value() != submitted)
                        {
                            o.data["text"] = json!(submitted);
                            let id = o.id.clone();
                            save!(o, cx, get_workflows_id_text(&id), |o, current, _| {
                                if current["text"] == o.data["text"] {
                                    o.data["version"] = current["version"].clone()
                                } else {
                                    o.panel = "Conflict".into();
                                    o.item = current
                                }
                            });
                        } else {
                            // Keep the acknowledged text even if the follow-up read fails.
                            o.data["text"] = json!(submitted);
                            o.saved(d, cx)
                        }
                    } else {
                        o.panel = "Conflict".into();
                        o.item = d["latest"].clone()
                    }
                },
            )
        }),
    );
    let focus = o.p.accent;
    panel.child(line().items_start().gap(px(16.))
        .child(example(&[("Two spaces per level. Every item is ",false),("- agent:name",true),(" or ",false),("- event:name",true),(", alternating: an event is consumed by agents, and each agent may emit one event.",false)],11.,15.125,o.p.muted).flex_1().min_w_0())
        .child(line().flex_none().child(discard).child(save)))
        .when(!o.error.is_empty() && o.panel.is_empty(), |d|d.child(text(o.error.clone(),12.,18.,0xfb2c36).id("workflow-error").role(Role::Alert).aria_label(o.error.clone())))
        .child(div().id("workflow-source").bg(rgb(o.p.stage)).border_1().border_color(rgb(if o.p.stage == ui::theme::DARK.stage {o.p.rail} else {o.p.line}))
            .rounded(px(8.)).py(px(8.)).px(px(12.)).child(field.clone()).map(|d| ui::editor::Frame(d, field, ui::editor::Feedback::Ring(focus))))
}
fn dead_ends(data: &Value) -> Vec<String> {
    let steps = list(&data["steps"]);
    let mut seen: HashSet<_> = steps.iter().map(|v| s(&v["eventId"])).collect();
    steps
        .iter()
        .map(|v| s(&v["emitEventId"]))
        .filter(|id| !id.is_empty() && seen.insert(*id))
        .map(|id| workflows::lookup(data, "events", id))
        .collect()
}

#[std::prelude::v1::test]
fn dead_ends_are_unique_in_step_order_and_ignore_global_triggers() {
    let d = json!({"events":[{"id":"a","name":"images_ready"}],"steps":[
        {"eventId":"q","emitEventId":"a"},{"eventId":"q","emitEventId":"b"},
        {"eventId":"b","emitEventId":"a"},{"eventId":"b","emitEventId":"c"},{"eventId":"q"}],
        "triggers":[{"eventId":"a"}]});
    assert_eq!(dead_ends(&d), ["images_ready", "c"]);
}

pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let w = o.data["workflow"].clone();
    if w.is_null() {
        return col().child(o.link("Workflow not found · Workflows", "/workflows", cx));
    }
    let mut header = line().gap(px(2.)).items_start().child(o.detail_heading(
        "Workflows",
        "/workflows",
        name(&w),
        s(&w["description"]),
        cx,
    ));
    if !o.stacked_graph
        && !o.workflow_dirty(cx)
        && o.data["positions"]
            .as_object()
            .is_some_and(|p| !p.is_empty())
    {
        header = header.child(o.action("reset", "Reset layout", cx, |o, cx| {
            o.data["positions"] = json!({});
            persist(o, cx, true)
        }))
    }
    let tabs = o.tabs(&["Graph", "Text", "Runs"], cx);
    if !o.stacked_graph {
        header = header.child(tabs.h(px(32.)).mr(px(14.)))
    }
    if !o.workflow_dirty(cx) {
        header = header
            .child(
                o.action("edit", "", cx, |o, _| {
                    o.open("Edit workflow", o.data["workflow"].clone())
                })
                .aria_label("Edit workflow")
                .child(icon(PENCIL, 16., o.p.muted)),
            )
            .child(o.delete(&w, cx));
    }
    let mut page = col().flex_none().gap(px(32.)).child(
        col().gap(px(12.)).child(header).when(o.stacked_graph, |d| {
            d.child(o.tabs(&["Graph", "Text", "Runs"], cx))
        }),
    );
    match o.panel.as_str() {
        "Edit workflow" => return page.child(workflows::editor(o, cx)),
        "Delete" => return page.child(workflows::remove(o, cx)),
        "Step" => return page.child(step_form(o, cx)),
        "Remove" => {
            let workspace = list(&o.data["workspaces"])
                .iter()
                .find(|w| w["id"] == o.item["workspaceId"]);
            return page.child(
                o.confirm(
                    "Remove Step",
                    delete_detail(
                        workspace
                            .map(|w| s(&w["name"]))
                            .unwrap_or("(deleted workspace)"),
                    ),
                    "Delete",
                    cx,
                    |o, cx| {
                        let key = id(&o.item);
                        if o.demo {
                            if let Some(rows) = o.data["steps"].as_array_mut() {
                                rows.retain(|v| id(v) != key)
                            }
                            o.close();
                            return;
                        }
                        save!(
                            o,
                            cx,
                            delete_workflows_id_steps_step_id(&o.id, &key),
                            Ops::saved
                        )
                    },
                ),
            );
        }
        _ => {}
    }
    if o.tab == "Runs" {
        return page.child(o.runs(cx));
    }

    if s(&w["startEventId"]).is_empty() {
        let open = o.picker == "start";
        let p = o.p;
        let dark = p.stage == ui::theme::DARK.stage;
        let mut picker = o
            .card()
            .p(px(20.))
            .bg(rgb(if dark { 0x18181b } else { 0xffffff }))
            .child(
                col()
                    .gap(px(2.))
                    .child(
                        text("Pick a start event", 14., 20., p.button)
                            .font_weight(FontWeight::BOLD),
                    )
                    .child(
                        text(
                            "A run begins when this event fires. Everything else hangs off it.",
                            11.,
                            16.5,
                            p.muted,
                        )
                        .when(o.narrow, |d| d.pr(px(4.))),
                    ),
            )
            .child(
                o.action("choose-start", "Choose an event…", cx, move |o, _| {
                    o.picker = if open { String::new() } else { "start".into() }
                })
                .aria_label("Start event")
                .debug_selector(|| "Start event".to_owned())
                .opener(
                    open,
                    cx.listener(|o, _, _, cx| {
                        o.picker.clear();
                        cx.notify()
                    }),
                )
                .w_full()
                .justify_between()
                .h(px(42.))
                .px(px(12.))
                .border_1()
                .bg(rgb(if dark { 0x09090b } else { 0xffffff }))
                .border_color(rgb(if dark { 0x3f3f46 } else { 0xd1d5dc }))
                .rounded(px(8.))
                .font_family(ui::fonts::system_mono())
                .font_weight(FontWeight::NORMAL)
                .text_size(px(14.))
                .child(icon(
                    r#"<path stroke-width="2" d="M6 9l6-6 6 6m0 6-6 6-6-6"/>"#,
                    14.,
                    p.quiet,
                )),
            );
        if !open {
            return page.child(picker);
        }
        picker = picker.on_mouse_down_out(cx.listener(|o, _, _, cx| {
            o.picker.clear();
            cx.notify()
        }));
        if list(&o.data["events"]).is_empty() {
            return page.child(picker.child(o.link("Manage events", "/events", cx)));
        }
        for v in list(&o.data["events"]) {
            let key = id(v);
            picker = picker.child(o.action(key.clone(), name(v), cx, move |o, cx| {
                let patch = PatchWorkflowsIdBody {
                    start_event_id: Some(key.clone()),
                    ..Default::default()
                };
                let value = key.clone();
                save!(o, cx, patch_workflows_id(&o.id, &patch), move |o, d, cx| {
                    o.data["workflow"]["startEventId"] = json!(value);
                    o.saved(d, cx)
                })
            }))
        }
        return page.child(picker);
    }
    if o.tab == "Text" {
        return page.child(workflow_text(o, cx));
    }

    if o.data["partial"] == true {
        page = page
            .child(o.note("Some global triggers couldn’t be loaded."))
            .child(o.action("retry-global", "Try again", cx, Ops::reload))
    }
    let graph = Graph::layout(&o.data);
    page = page.child(graph_view(o, &graph, cx));
    if graph.nodes.len() == 1 {
        page = page.child(o.note("Press + on the event to add the first step of this workflow."));
    }
    let unreachable = list(&o.data["steps"])
        .iter()
        .filter(|v| !graph.contains(&format!("step:{}", id(v))))
        .count();
    if unreachable > 0 {
        let color = if o.p.stage == ui::theme::DARK.stage {
            0xffb900
        } else {
            0xbb4d00
        };
        page=page.child(o.card().gap(px(4.)).child(text("Unreachable steps",11.,16.,color).font_weight(FontWeight::BOLD))
            .child(text(format!("{unreachable} step(s) subscribe to an event no run can reach from the start event, so they will never fire."),12.,16.,color)));
    }
    for v in list(&o.data["steps"]) {
        if !graph.contains(&format!("step:{}", id(v))) {
            page = page.child(
                wrap()
                    .child(format!("Unreachable step · {}", s(&v["title"])))
                    .child(step_buttons(o, v, cx)),
            )
        }
    }
    let ends = dead_ends(&o.data);
    if !ends.is_empty() {
        let p = o.p;
        page = page.child(
            o.card()
                .py(px(12.))
                .gap(px(4.))
                .bg(rgb(if p.stage == ui::theme::DARK.stage {
                    0x18181b
                } else {
                    0xf9fafb
                }))
                .child(ui::rows::tracked(
                    "DEAD ENDS",
                    11.,
                    1.1,
                    p.quiet,
                    FontWeight::BOLD,
                ))
                .child(example(
                    &[
                        ("Nothing in this workflow consumes ", false),
                        (&ends.join(", "), true),
                        (". That is fine if the run should stop there.", false),
                    ],
                    12.,
                    16.,
                    p.quiet,
                )),
        );
    }
    page
}
