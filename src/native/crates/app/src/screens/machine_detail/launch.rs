// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace selection, launch checks and agent startup.
use super::*;
use crate::screens::launch_value;
use ui::popover::Opener;

pub(super) fn consented(o: &Ops) -> bool {
    o.item["consent"] == true && o.item["consentFor"] == o.item["agent"]
}
pub(super) fn agent_choices(data: &Value) -> Vec<(String, String)> {
    let mut choices = vec![("claude-code".into(), "Claude Code".into())];
    let mut seen = HashSet::from(["claude-code"]);
    for v in list(&data["agents"])
        .iter()
        .chain(list(&data["custom"]["agents"]))
    {
        let k = s(&v["id"]);
        if !k.is_empty() && seen.insert(k) {
            choices.push((k.to_owned(), v["name"].as_str().unwrap_or(k).to_owned()))
        }
    }
    choices
}
fn workspace_blocker(data: &Value, key: &str) -> Option<(String, String)> {
    let spaces = list(&data["workspaces"]);
    let Some(space) = spaces.iter().find(|v| v["id"] == key) else {
        return Some(("No workspace selected.".into(), String::new()));
    };
    if space["agentConnected"] == true {
        return Some((
            "This workspace already has an agent connected.".into(),
            String::new(),
        ));
    }
    if s(&space["workingDirectory"]).is_empty() {
        let parent = s(&space["forkOfId"]);
        if parent.is_empty() {
            return Some(("This workspace has no working directory, so there is nowhere on the machine to run.".into(),key.into()));
        }
        if let Some(v) = spaces.iter().find(|v| v["id"] == parent)
            && s(&v["workingDirectory"]).is_empty()
        {
            let title = name(v);
            return Some((
                format!(
                    "This fork's folder is made from {title}'s, and {title} has no working directory."
                ),
                parent.into(),
            ));
        }
    }
    None
}
fn session_blocker(data: &Value, key: &str) -> Option<(String, String)> {
    if let Some(v) = list(&data["sessions"])
        .iter()
        .find(|v| v["workspaceId"] == key && live(v))
    {
        return Some((
            format!(
                "This machine is already running a {} for that workspace.",
                v["kind"].as_str().unwrap_or("agent")
            ),
            String::new(),
        ));
    }
    None
}
#[std::prelude::v1::test]
fn launch_reasons() {
    let mut data = json!({"workspaces":[{"id":"w","name":"Parent"},{"id":"f","forkOfId":"w"},{"id":"c","agentConnected":true},{"id":"other","forkOfId":"hidden"}]});
    assert!(workspace_blocker(&data, "").is_some());
    assert_eq!(workspace_blocker(&data, "w").unwrap().1, "w");
    assert_eq!(workspace_blocker(&data, "f").unwrap().1, "w");
    assert!(
        workspace_blocker(&data, "c")
            .unwrap()
            .0
            .contains("connected")
    );
    assert!(workspace_blocker(&data, "other").is_none());
    data["workspaces"][0]["workingDirectory"] = json!("/tmp");
    assert!(workspace_blocker(&data, "f").is_none());
    data["sessions"] = json!([{"workspaceId":"f","status":"starting"}]);
    assert!(
        session_blocker(&data, "f")
            .unwrap()
            .0
            .contains("already running")
    );
}
fn launch_blockers(
    data: &Value,
    key: &str,
    pick: &crate::model::Pick,
    consent_needed: bool,
) -> Vec<(String, String)> {
    let m = &data["machine"];
    let machine = if m.is_null() {
        Some("Loading…")
    } else if m["enabled"] == false {
        Some("This machine is disabled. Enable it below to run agents on it.")
    } else if m["online"] != true {
        Some("This machine is offline. Start agentrqd on it, and it will reconnect on its own.")
    } else if m["needsConfirmation"] == true {
        Some("New work and terminals are paused until you say this machine is yours.")
    } else {
        None
    };
    let mut reasons: Vec<_> = [
        machine.map(|s| (s.to_owned(), String::new())),
        workspace_blocker(data, key),
        session_blocker(data, key),
    ]
    .into_iter()
    .flatten()
    .collect();
    let params = [
        ("agent", &pick.agent),
        ("model", &pick.model),
        ("effort", &pick.effort),
        if pick.agent == "claude-code" {
            ("autocompact", &pick.compact)
        } else {
            ("mode", &pick.mode)
        },
    ];
    if let Some((field, _)) = params.iter().find(|(k, v)| !launch_value(k, v)) {
        reasons.push((
            format!("Check the {field} value. The daemon cannot accept it."),
            String::new(),
        ))
    } else if consent_needed {
        reasons.push((
            "Confirm installing this agent without a checksum.".into(),
            String::new(),
        ))
    }
    reasons
}
#[std::prelude::v1::test]
fn simultaneous_blockers() {
    let mut data = json!({"machine":{"online":false},"workspaces":[{"id":"w"}],"sessions":[{"status":"starting","workspaceId":"w"}]});
    let pick = crate::model::Pick {
        agent: "x".into(),
        ..Default::default()
    };
    let reasons = launch_blockers(&data, "w", &pick, true);
    assert_eq!(reasons.len(), 4);
    assert_eq!(reasons[1].1, "w");
    data["machine"]["online"] = json!(true);
    data["workspaces"][0]["workingDirectory"] = json!("/tmp");
    data["sessions"][0]["status"] = json!("stopped");
    assert!(launch_blockers(&data, "w", &pick, false).is_empty());
    data["machine"]["needsConfirmation"] = json!(true);
    assert_eq!(launch_blockers(&data, "w", &pick, false).len(), 1);
}
// Zero means there is no highlighted row yet.
fn next_target(current: usize, count: usize, down: bool) -> usize {
    match (count, down) {
        (0, _) => 0,
        (_, true) => current % count + 1,
        (_, false) if current <= 1 || current > count => count,
        _ => current - 1,
    }
}
fn workspace_options<'a>(spaces: &'a [Value], query: &str) -> Vec<(&'a Value, Option<&'a Value>)> {
    let by_id: HashMap<_, _> = spaces.iter().map(|v| (s(&v["id"]), v)).collect();
    let mut choices = spaces
        .iter()
        .filter(|v| s(&v["name"]).to_lowercase().contains(query))
        .map(|v| {
            let parent = by_id.get(s(&v["forkOfId"])).copied();
            (v, parent)
        })
        .collect::<Vec<_>>();
    choices.sort_by_cached_key(|(v, parent)| {
        (
            crate::model::natural_name(s(&parent.unwrap_or(v)["name"])),
            id(parent.unwrap_or(v)),
            parent.is_some(),
            crate::model::natural_name(s(&v["name"])),
        )
    });
    choices
}
#[std::prelude::v1::test]
fn workspace_search_order_and_keys() {
    let spaces = json!([{"id":"f","name":"Sky-west","forkOfId":"p"},{"id":"z","name":"Zoom","forkOfId":"missing"},{"id":"p","name":"Sky"}]);
    let rows = workspace_options(list(&spaces), "");
    assert_eq!(
        rows.iter().map(|(w, _)| id(w)).collect::<Vec<_>>(),
        ["p", "f", "z"]
    );
    assert!(rows[2].1.is_none());
    assert_eq!(
        id(workspace_options(list(&spaces), "west")[0].1.unwrap()),
        "p"
    );
    assert_eq!(next_target(0, 0, true), 0);
    assert_eq!(next_target(0, 3, false), 3);
    assert_eq!(next_target(3, 3, true), 1);
    assert_eq!(next_target(1, 3, false), 3);
    assert_eq!(next_target(2, 3, false), 1);
}
fn finish_workspace_search(o: &mut Ops, picked: Option<&str>) {
    if let Some(key) = picked
        && o.item["workspaceId"] != key
    {
        o.item["workspaceId"] = json!(key);
        o.agent_panel = None;
        o.item["consent"] = json!(false);
        o.item["done"] = json!(false);
    }
    o.fields.remove("workspace-search");
    o.workspace_scroll = ScrollHandle::new();
    o.selected = 0;
    o.picker.clear()
}
fn workspace_picker(o: &mut Ops, cx: &mut Cx) -> Div {
    let spaces = list(&o.data["workspaces"]).to_vec();
    let mut form = col()
        .gap(px(2.))
        .child(text("Run an agent here", 14., 20., o.p.button).font_weight(FontWeight::BOLD));
    let help = "Starts it in the workspace's folder on this machine";
    if let [v] = spaces.as_slice() {
        return form.child(o.note(format!("{help}: {}, your only workspace.", name(v))));
    }
    form = form
        .child(text(format!("{help}."), 11., 16.5, o.p.quiet))
        .child(div().h(px(20.)))
        .when(!o.narrow, |d| {
            d.child(
                ui::rows::tracked("WORKSPACE", 10., 1., o.p.muted, FontWeight::BLACK).mb(px(4.)),
            )
        });
    if spaces.is_empty() {
        return form.child(o.note("No workspaces yet."));
    }
    let selected = spaces
        .iter()
        .find(|v| v["id"] == o.item["workspaceId"])
        .map(name)
        .unwrap_or_default();
    let p = o.p;
    let dark = p.stage == ui::theme::DARK.stage;
    let owner = cx.weak_entity();
    let frame = line()
        .relative()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, w, cx| {
                    let _ = owner.update(cx, |o, cx| {
                        let anchor = (bounds, w.viewport_size());
                        if o.workspace_anchor != anchor {
                            o.workspace_anchor = anchor;
                            if o.picker == "workspaceId" {
                                cx.notify()
                            }
                        }
                    });
                },
            )
            .absolute()
            .inset_0(),
        )
        .h(px(42.))
        .px(px(12.))
        .border_1()
        .border_color(rgb(if dark { 0x3f3f46 } else { 0xd1d5dc }))
        .bg(rgb(if dark { 0x09090b } else { p.stage }))
        .rounded(px(8.))
        .child(icon(ui::icons::WORKSPACE_ICON, 16., p.muted));
    if o.picker != "workspaceId" {
        return form.child(
            frame
                .id("pick-workspace")
                .debug_selector(|| "Search workspaces".to_owned())
                .role(Role::ComboBox)
                .track_focus(&o.workspace_trigger)
                .opener(
                    false,
                    cx.listener(|o, _, _, cx| {
                        finish_workspace_search(o, None);
                        cx.notify()
                    }),
                )
                .focus_visible(ui::rows::focus_ring)
                .on_key_down(cx.listener(|o, e: &KeyDownEvent, _, cx| {
                    if matches!(e.keystroke.key.as_str(), "down" | "up" | "enter" | "space") {
                        o.picker = "workspaceId".into();
                        o.fields.remove("workspace-search");
                        o.selected = 0;
                        cx.stop_propagation();
                        cx.notify()
                    }
                }))
                .aria_label("Search workspaces")
                .aria_value(selected.clone())
                .cursor_text()
                .on_click(cx.listener(|o, _, _, cx| {
                    o.picker = "workspaceId".into();
                    o.fields.remove("workspace-search");
                    o.selected = 0;
                    cx.notify()
                }))
                .child(
                    text(
                        if selected.is_empty() {
                            "Search workspaces".to_string()
                        } else {
                            selected.clone()
                        },
                        14.,
                        20.,
                        if selected.is_empty() { p.muted } else { p.ink },
                    )
                    .truncate(),
                ),
        );
    }
    let fresh = !o.fields.contains_key("workspace-search");
    let field = o.field("workspace-search", "Search workspaces", &selected, 1, cx);
    if fresh {
        field.update(cx, |editor, _| {
            editor.placeholder = Some("Search workspaces");
            editor.inline = Some(ui::editor::Inline {
                size: 14.,
                weight: FontWeight::NORMAL,
                line: 20.,
                height: 24.,
            });
        });
        o.item["workspaceTyped"] = json!(false);
        cx.subscribe(&field, |o, _, ev, cx| {
            if matches!(ev, EditorEvent::Changed) {
                o.item["workspaceTyped"] = json!(true);
                o.selected = 0;
                o.workspace_scroll.set_offset(Default::default());
                cx.notify()
            }
        })
        .detach();
    }
    let q = if o.item["workspaceTyped"] == true {
        o.val("workspace-search", cx).to_lowercase()
    } else {
        String::new()
    };
    let matches = workspace_options(&spaces, &q);
    let scroll = o.workspace_scroll.clone();
    let mut rows = col()
        .id("workspace-choices")
        .role(Role::ListBox)
        .aria_label("Workspaces")
        .max_h(px(256.))
        .track_scroll(&scroll)
        .overflow_y_scroll();
    let count = matches.len();
    let active = o
        .selected
        .checked_sub(1)
        .and_then(|i| matches.get(i))
        .map(|(v, _)| id(v));
    for (i, &(v, parent)) in matches.iter().enumerate() {
        let key = id(v);
        let dir = s(&v["workingDirectory"]);
        let (note, tone) = if v["agentConnected"] == true {
            ("AGENT RUNNING".to_string(), 0x009966)
        } else if dir.is_empty()
            && (s(&v["forkOfId"]).is_empty()
                || parent.is_some_and(|v| s(&v["workingDirectory"]).is_empty()))
        {
            ("NO FOLDER SET".to_string(), 0xe17100)
        } else if !dir.is_empty() {
            (dir.to_owned(), p.muted)
        } else if let Some(parent) = parent {
            (
                format!(
                    "a folder will be made from {}",
                    s(&parent["workingDirectory"])
                ),
                p.muted,
            )
        } else {
            ("a folder will be made for this fork".into(), p.muted)
        };
        let label = if let Some(parent) = parent {
            let slug = |v: &Value| {
                name(v)
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("-")
                    .to_lowercase()
            };
            let full = slug(v);
            full.strip_prefix(&format!("{}-", slug(parent)))
                .filter(|x| !x.is_empty())
                .unwrap_or(&full)
                .to_owned()
        } else {
            name(v)
        };
        let chosen = v["id"] == o.item["workspaceId"];
        rows = rows.child(
            o.labelled_action(
                format!("workspace-{key}"),
                label.clone(),
                cx,
                move |o, _| finish_workspace_search(o, Some(&key)),
            )
            .role(Role::ListBoxOption)
            .aria_selected(chosen)
            .h(px(28.))
            .justify_start()
            .gap(px(8.))
            .when(o.selected == i + 1, |row| row.bg(rgb(p.hover)))
            .when(parent.is_some(), |row| row.pl(px(24.)))
            .on_mouse_move(cx.listener(move |o, _, _, cx| {
                if o.selected != i + 1 {
                    o.selected = i + 1;
                    cx.notify()
                }
            }))
            .child(icon(
                if parent.is_some() {
                    ui::icons::FORK
                } else {
                    ui::icons::WORKSPACE_ICON
                },
                14.,
                p.quiet,
            ))
            .child(
                text(label, 12., 16., p.ink)
                    .font_weight(if chosen {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .truncate(),
            )
            .child(div().flex_1())
            .child(
                text(note, 10., 14., tone)
                    .when(tone == p.muted, |d| d.font_family(ui::fonts::system_mono()))
                    .truncate(),
            ),
        );
    }
    if matches.is_empty() {
        rows = rows.child(o.note("Nothing matches."))
    }
    let (anchor, viewport) = o.workspace_anchor;
    let area = ui::picker::place(
        anchor,
        Bounds::new(point(px(0.), px(0.)), viewport),
        size(
            anchor.size.width,
            px(10. + (count.max(1) as f32 * 28.).min(256.)),
        ),
        None,
        false,
    );
    let menu = col()
        .id("workspace-options")
        .w(area.size.width)
        .max_h(area.size.height)
        .occlude()
        .p(px(4.))
        .border_1()
        .border_color(rgb(p.line))
        .rounded(px(12.))
        .bg(rgb(p.stage))
        .shadow(ui::theme::shadow_2xl())
        .child(rows.min_h_0())
        .on_mouse_down_out(cx.listener(|o, e: &MouseDownEvent, _, cx| {
            if o.workspace_anchor.0.contains(&e.position) {
                return;
            }
            finish_workspace_search(o, None);
            cx.notify()
        }));
    form.child(
        frame
            .relative()
            .child(
                grow()
                    .id("workspace-query")
                    .role(Role::ComboBox)
                    .aria_label("Search workspaces")
                    .editable_opener(
                        true,
                        cx.listener(|o, _, w, cx| {
                            finish_workspace_search(o, None);
                            w.focus(&o.workspace_trigger, cx);
                            cx.notify()
                        }),
                    )
                    .child(field.clone()),
            )
            .capture_key_down(cx.listener(move |o, event: &KeyDownEvent, w, cx| {
                match event.keystroke.key.as_str() {
                    "up" | "down" => {
                        o.selected = next_target(o.selected, count, event.keystroke.key == "down");
                        if o.selected > 0 {
                            scroll.scroll_to_item(o.selected - 1)
                        }
                    }
                    "enter" if active.is_some() => finish_workspace_search(o, active.as_deref()),
                    "escape" => {
                        finish_workspace_search(o, None);
                        w.focus(&o.workspace_trigger, cx)
                    }
                    "tab" => {
                        finish_workspace_search(o, None);
                        cx.notify();
                        return;
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify()
            }))
            .child(ui::Layer::Popup.at(area.origin, menu))
            .map(|d| ui::editor::Frame(d, field, ui::editor::Feedback::Field(dark))),
    )
}
pub(in super::super) fn attach_picker(
    o: &mut Ops,
    launch: Entity<crate::agent_picker::Picker>,
    cx: &mut Cx,
) {
    use crate::agent_picker;
    cx.observe(&launch, |_, _, cx| cx.notify()).detach();
    cx.subscribe(&launch, |o, source, event, cx| {
        if o.agent_panel.as_ref() == Some(&source)
            && let agent_picker::Event::Change(d) = event
            && o.item["agent"] != d.agent
        {
            o.item["consent"] = json!(false);
            o.item["done"] = json!(false);
            o.item["agent"] = json!(d.agent);
            cx.notify()
        }
    })
    .detach();
    o.agent_panel = Some(launch)
}
pub(super) fn launch(o: &mut Ops, cx: &mut Cx) -> Div {
    if o.item["workspaceId"].is_null() && list(&o.data["workspaces"]).len() == 1 {
        o.item["workspaceId"] = o.data["workspaces"][0]["id"].clone()
    }
    let mut form = workspace_picker(o, cx);
    use crate::agent_picker::{self, Picker, Purpose};
    let ws = s(&o.item["workspaceId"]);
    if o.agent_panel
        .as_ref()
        .is_none_or(|e| e.read(cx).workspace != ws || e.read(cx).machine != o.id)
    {
        let initial = Default::default();
        let launch = cx.new(|cx| {
            let mut picker = Picker::new(
                ws.to_owned(),
                o.id.clone(),
                Purpose::Launch,
                vec![],
                agent_choices(&o.data),
                initial,
                Default::default(),
                o.p,
                cx,
            );
            picker.machine_form = true;
            picker
        });
        o.item["agent"] = json!(launch.read(cx).draft.agent);
        attach_picker(o, launch, cx);
    }
    let launch = o
        .agent_panel
        .as_ref()
        .expect("attach_picker installs the launch panel");
    form = form
        .child(div().h(px(20.)))
        .when(!o.narrow, |d| {
            d.child(ui::rows::tracked("AGENT", 10., 1., o.p.muted, FontWeight::BLACK).mb(px(4.)))
        })
        .child(
            agent_picker::embedded(launch, o.p, cx)
                .max_w_full()
                .rounded(px(8.)),
        );
    let picker = launch.read(cx);
    let needs_sign_in = picker.needs_sign_in();
    let agent = s(&o.item["agent"]).to_owned();
    let gateway = agent != "claude-code";

    let unverified = gateway
        && (picker.unverified.contains(&agent)
            || list(&o.data["agents"])
                .iter()
                .any(|v| v["id"] == agent && v["unverified"] == true));
    if unverified {
        let selected = agent.clone();
        form = form.child(ui::forms::Toggle::CheckBox.render(
            "allow",
            &crate::screens::install_warning(&agent),
            consented(o),
            o.p,
            {
                let weak = cx.weak_entity();
                move |on, _, cx| {
                    let _ = weak.update(cx, |o, cx| {
                        o.item["consent"] = json!(on);
                        o.item["consentFor"] = json!(selected);
                        cx.notify()
                    });
                }
            },
        ));
    }
    let blockers = launch_blockers(
        &o.data,
        s(&o.item["workspaceId"]),
        &picker.draft,
        unverified && !consented(o),
    );
    let disabled = !blockers.is_empty() || picker.checking_launch() || o.busy;
    let mut reasons = col().gap(px(4.)).flex_1();
    for (why, fix) in blockers {
        reasons = reasons.child(text(why, 11., 16.5, o.p.quiet));
        if !fix.is_empty() {
            let label = if fix == s(&o.item["workspaceId"]) {
                "Set one in workspace settings".to_owned()
            } else {
                let parent = list(&o.data["workspaces"])
                    .iter()
                    .find(|v| v["id"] == fix)
                    .map(name)
                    .unwrap_or_default();
                format!("Set one in {parent}'s settings")
            };
            reasons = reasons.child(
                o.link(&label, format!("/workspaces/{fix}/settings"), cx)
                    .underline(),
            );
        }
    }
    let start = if o.busy {
        "Starting…".to_owned()
    } else {
        format!("Start {}", picker.agent().name)
    };
    if o.item["openSignIn"] == true && !o.busy {
        o.item["openSignIn"] = json!(false);
        sign_in(o, cx);
    }
    if o.panel == "Sign in" {
        let body = ways(o, cx);
        let card = col()
            .id("agent-sign-in")
            .role(Role::Dialog)
            .aria_label(format!("Sign in to {}", s(&o.item["agent"])))
            .map(|d| ui::scale::scroll(d, &o.dialog_scroll))
            .occlude()
            .w_full()
            .max_w(px(448.))
            .max_h_full()
            .overflow_y_scroll()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(o.p.line))
            .bg(rgb(o.p.stage))
            .shadow(ui::theme::shadow_2xl())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(body);
        o.modal.replace(Some(
            div()
                .flex()
                .justify_center()
                .w_full()
                .max_h_full()
                .child(ui::overlay::dialog(card)),
        ));
    }
    let sign = needs_sign_in && o.item["done"] != true;
    let weak = cx.weak_entity();
    let action = ui::forms::Action::Primary.render(
        "launch-start",
        if sign { "Sign in" } else { &start },
        o.p,
        if sign { o.busy } else { disabled },
        move |_, _, cx| {
            let _ = weak.update(cx, |o, cx| {
                if sign {
                    sign_in(o, cx)
                } else {
                    start_agent(o, cx)
                };
                cx.notify()
            });
        },
    );
    form.child(
        line()
            .mt(px(23.))
            .gap(px(12.))
            .when(o.narrow, |d| d.flex_col().items_stretch())
            .child(reasons)
            .child(action.when(o.narrow, |d| d.w_full())),
    )
}
pub(super) fn start_agent(o: &mut Ops, cx: &mut Cx) {
    let agent = s(&o.item["agent"]).to_owned();
    let gateway = agent != "claude-code";
    let Some(panel) = &o.agent_panel else { return };
    let picker = panel.read(cx);
    if picker.draft.agent != agent
        || gateway && picker.checking
        || picker.needs_sign_in() && o.item["done"] != true
    {
        return;
    }
    let draft = picker.draft.clone();
    let unverified = gateway
        && (picker.unverified.contains(&agent)
            || list(&o.data["agents"])
                .iter()
                .any(|v| v["id"] == agent && v["unverified"] == true));
    let space = s(&o.item["workspaceId"]);
    if let Some((why, _)) =
        launch_blockers(&o.data, space, &draft, unverified && !consented(o)).first()
    {
        o.error = why.clone();
        return;
    }
    let saved = draft.clone();
    let ws = space.to_owned();
    let optional = |v: String| (!v.is_empty()).then_some(v);
    let body = LaunchAgent {
        machine_id: Some(o.id.clone()),
        kind: Some(
            if gateway {
                "acp-gateway"
            } else {
                "claude-code"
            }
            .into(),
        ),
        agent: gateway.then(|| agent.clone()),
        model: optional(draft.model),
        effort: optional(draft.effort),
        mode: if gateway { optional(draft.mode) } else { None },
        autocompact: if gateway {
            None
        } else {
            optional(draft.compact)
        },
        allow_unverified: Some(unverified && consented(o)),

        cols: Some(100),
        rows: Some(32),
        ..Default::default()
    };
    save!(
        o,
        cx,
        post_workspaces_id_agent(space, &body),
        move |o, d, cx| {
            let ok = o.demo || !id(&d["session"]).is_empty();
            opened(o, d, cx);
            if ok {
                crate::agent_picker::remember(&ws, &o.id, &saved, cx);
                let _ = o.owner.update(cx, |t, cx| {
                    t.toast = Some("Asked the machine to start the agent".into());
                    cx.notify()
                });
            }
        }
    )
}
