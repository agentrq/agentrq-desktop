// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Composer selections are local until dismissal. Only Send transfers a task.
use super::*;
impl Desktop {
    pub(super) fn pick_agent(&mut self) {
        let Some(key) = Key::from_path(&self.path) else {
            return;
        };
        let chosen = self.board.task(&key).map_or("", |t| &t.chosen);
        self.pick = self
            .threads
            .get(&key)
            .and_then(|t| t.staged.clone())
            .unwrap_or_else(|| Pick {
                agent: self
                    .board
                    .space(&key.space)
                    .and_then(|s| s.current(chosen))
                    .map_or_else(|| chosen.to_string(), |a| a.id.clone()),
                ..Default::default()
            });
        self.popup = Some(Popup::Agent);
        if self.registry.is_empty() {
            self.dispatch(Command::Registry)
        }
    }
    pub(super) fn apply_pick(&mut self, cx: &mut Context<Self>) {
        let Some(k) = Key::from_path(&self.path) else {
            return;
        };
        let Some(s) = self.board.space(&k.space) else {
            return;
        };
        let chosen = self.board.task(&k).map_or("", |t| &t.chosen);
        let current = s.current(chosen).map_or(chosen, |a| &a.id);
        let handoff = self.pick.agent != current;
        if let Some(thread) = self.threads.get_mut(&k) {
            if thread.sending {
                return;
            }
            thread.staged = handoff.then(|| self.pick.clone());
            if let Some(e) = &thread.editor {
                e.update(cx, |v, cx| {
                    v.allow_empty = handoff;
                    cx.notify()
                });
            }
        }
        if !handoff && (!self.pick.model.is_empty() || !self.pick.effort.is_empty()) {
            self.dispatch(Command::Configure(k, self.pick.clone()))
        }
    }
    pub(super) fn agent_menu(&self, p: Palette, cx: &Context<Self>) -> Div {
        let Some(k) = Key::from_path(&self.path) else {
            return div();
        };
        let Some(s) = self.board.space(&k.space) else {
            return div();
        };
        let chosen = self.board.task(&k).map_or("", |t| &t.chosen);
        let current = s.current(chosen).map_or(chosen, |a| &a.id);
        let mut choices: Vec<_> = s
            .agents
            .iter()
            .map(|a| (a.id.clone(), a.name.clone()))
            .collect();
        if !choices.iter().any(|(id, _)| id == current) {
            choices.push((
                current.to_owned(),
                if current.is_empty() {
                    "Agent".into()
                } else {
                    current.into()
                },
            ));
        }
        let mut rail = row().flex_wrap().gap(px(4.));
        let mut seen = HashSet::new();
        choices.push(("claude-code".into(), "Claude Code".into()));
        for (id, title) in choices.iter().chain(&self.registry) {
            if !seen.insert(id) {
                continue;
            }
            let active = *id == self.pick.agent;
            let target = id.clone();
            rail = rail.child(
                button(
                    format!("agent-{id}"),
                    title.clone(),
                    p,
                    cx,
                    move |t, _, _| {
                        if !active {
                            t.pick = Pick {
                                agent: target.clone(),
                                ..Default::default()
                            }
                        }
                    },
                )
                .p(px(7.))
                .when(active, |d| d.bg(rgb(p.line)))
                .child(text(title.clone(), 13., 18., p.button)),
            )
        }
        let mut menu = column().gap(px(8.)).child(rail);
        if let Some(a) = s
            .current(&self.pick.agent)
            .filter(|a| a.id == self.pick.agent)
        {
            for (label, options, selected, live) in [
                ("Model", &a.models, &self.pick.model, &a.model),
                ("Effort", &a.efforts, &self.pick.effort, &a.effort),
            ] {
                if options.is_empty() {
                    continue;
                }
                menu = menu.child(caps(label, p.quiet));
                for (id, name) in options {
                    let tip = if label == "Effort" {
                        a.effort_help.get(id).cloned()
                    } else {
                        Some(name.clone())
                    };
                    let active = if selected.is_empty() {
                        live == id
                    } else {
                        selected == id
                    };
                    let target = id.clone();
                    menu = menu.child(
                        button(
                            format!("{label}-{id}"),
                            name.clone(),
                            p,
                            cx,
                            move |t, _, _| {
                                if label == "Model" {
                                    t.pick.model = target.clone()
                                } else {
                                    t.pick.effort = target.clone()
                                }
                            },
                        )
                        .when_some(tip, |d, tip| {
                            d.tooltip(move |_, cx| cx.new(|_| Tooltip(tip.clone(), p)).into())
                        })
                        .p(px(6.))
                        .when(active, |d| d.bg(rgb(p.line)))
                        .child(text(name.clone(), 13., 18., p.ink)),
                    );
                }
            }
        }
        if current == "claude-code" && self.pick.agent == current {
            menu=menu.child(text("Typed into Claude Code's terminal as /model or /effort, which it also saves as its default. Mid-turn it may ask you to confirm there:",11.,16.5,p.quiet))
                .child(button("agent-terminal","open its terminal",p,cx,move|t,_,cx|{t.apply_pick(cx);t.open_terminal(&k)}).child(text("open its terminal",11.,16.5,p.button).underline()));
        }
        if current != self.pick.agent {
            menu = menu.child(text(
                "Send hands this task to the selected agent. It starts over and reads the thread.",
                12.,
                18.,
                p.quiet,
            ))
        }
        menu.child(
            button("apply-agent", "Done", p, cx, |t, _, cx| {
                t.apply_pick(cx);
                t.dismiss()
            })
            .p(px(8.))
            .justify_center()
            .bg(rgb(p.hover))
            .child("Done"),
        )
    }
}
