// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Who can take a new task: the workspace, one of its forks, or a new one.
use super::*;

/// Who can take a new task, as the web lists them: the workspace and its forks,
/// each with what its agent is on, then a fork made with the task.
pub(super) fn takers(board: &Board, root: &str) -> Vec<(String, String, String)> {
    let parent = board.space(root);
    let mut family: Vec<&Space> = board
        .spaces
        .iter()
        .filter(|w| (w.id == root || w.parent == root) && !board.archived.contains(&w.id))
        .collect();
    family.sort_by_key(|w| w.parent == root);
    let mut takers: Vec<_> = family
        .into_iter()
        .map(|w| {
            let name = parent.filter(|_| w.parent == root).map_or_else(
                || sidebar::sidebar_name(&w.name),
                |parent| sidebar::short_name(w, parent),
            );
            let current = w.overview.as_ref().and_then(|o| o.current.as_ref());
            let detail = match current {
                Some(task) => task.title.clone(),
                None if w.connected => "Free".into(),
                None => "No agent running".into(),
            };
            (w.id.clone(), name, detail)
        })
        .collect();
    let can_fork = parent.is_some_and(|w| w.parent.is_empty() && !board.archived.contains(&w.id));
    if can_fork {
        takers.push(("new".into(), "New fork".into(), "Made with the task".into()));
    }
    takers
}
pub(super) fn taker_row(
    id: String,
    name: String,
    detail: String,
    selected: bool,
    p: Palette,
    cx: &mut Cx,
) -> Stateful<Div> {
    let label = format!("{name}, {detail}");
    let picked = id.clone();
    let p = p.on(ui::theme::Interaction::Menu);
    button(format!("taker-{id}"), label, p, cx, move |t, _, _| {
        t.work.set("target", &picked);
        t.work.set("option", "");
    })
    .role(Role::ListBoxOption)
    .aria_selected(selected)
    .w_full()
    .gap(px(8.))
    .px(px(8.))
    .py(px(6.))
    .rounded(px(6.))
    .child(div().size(px(14.)).flex_none().when(selected, |d| {
        d.child(icon(
            r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
            14.,
            p.ink,
        ))
    }))
    .child(
        text(name, 12., 16., p.ink)
            .flex_none()
            .max_w(gpui::relative(0.55))
            .truncate()
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            }),
    )
    .child(
        text(detail, 11., 16., p.control_text())
            .flex_1()
            .min_w_0()
            .truncate()
            .text_right(),
    )
}
#[gpui::test]
fn the_fork_picker_says_what_each_agent_is_on(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
    app.update(cx, |d, _| {
        let root = d.board.space("w0").unwrap().name.clone();
        let fork = d.board.spaces.iter_mut().find(|w| w.id == "w1").unwrap();
        fork.parent = "w0".into();
        fork.name = format!("{root} North");
        fork.connected = false;
        fork.overview = None;
        let parent = d.board.spaces.iter_mut().find(|w| w.id == "w0").unwrap();
        parent.connected = true;
        parent.overview = None;
        let rows = takers(&d.board, "w0");
        assert_eq!((rows[0].0.as_str(), rows[0].2.as_str()), ("w0", "Free"));
        let north = rows.iter().find(|r| r.0 == "w1").unwrap();
        assert_eq!(
            (north.1.as_str(), north.2.as_str()),
            ("north", "No agent running")
        );
        assert_eq!(rows.last().unwrap().1, "New fork");
        d.board.archived.insert("w0".into());
        let left = takers(&d.board, "w0");
        assert!(left.iter().all(|r| r.0 != "w0" && r.0 != "new"));
    });
}
