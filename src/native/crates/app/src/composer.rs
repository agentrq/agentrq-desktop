// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Composer selections are local until dismissal. Only Send transfers a task.
use super::*;

use crate::agent_picker::{self, Commit, Pending, Picker, Purpose};
impl Desktop {
    pub(super) fn picker_agent<'a>(
        &'a self,
        id: &str,
        chosen: &str,
        purpose: Purpose,
    ) -> Option<&'a Agent> {
        let space = self.board.space(id)?;
        let live = if purpose == Purpose::Reply && chosen.is_empty() {
            space
                .current(&space.agent_client)
                .or_else(|| space.current(""))
        } else {
            space.current(chosen)
        };
        if purpose == Purpose::Task && chosen.is_empty() && live.is_none() {
            return None;
        }
        let terminal = self.work.terminal_agent(id, purpose);
        agent_picker::resolve(live, chosen, terminal)
    }

    pub(super) fn pick_agent(&mut self, p: Palette, cx: &mut Context<Self>) {
        let Some(key) = Key::from_path(&self.path) else {
            return;
        };
        if self.board.space(&key.space).is_none() {
            return;
        };
        let current = self.board.task(&key).map_or("", |t| &t.chosen);
        let thread = self.threads.get(&key);
        let live = self
            .picker_agent(&key.space, current, Purpose::Reply)
            .map(|a| {
                thread
                    .and_then(|t| t.pending_pick.as_ref())
                    .and_then(|pending| pending.shown(a))
                    .unwrap_or_else(|| agent_picker::reported(a))
            })
            .unwrap_or_else(|| Pick {
                agent: current.into(),
                ..Default::default()
            });
        let draft = thread
            .and_then(|t| t.staged.clone())
            .unwrap_or_else(|| live.clone());
        self.open_agent_panel(key.space, Purpose::Reply, draft, live, p, cx)
    }
    pub(super) fn open_agent_panel(
        &mut self,
        space: String,
        purpose: Purpose,
        draft: Pick,
        live: Pick,
        p: Palette,
        cx: &mut Context<Self>,
    ) {
        let agents = self
            .board
            .space(&space)
            .map(|s| s.agents.clone())
            .unwrap_or_default();
        let terminal = self.work.terminal_agent(&space, purpose).cloned();
        let picker = cx.new(|cx| {
            let mut picker = Picker::new(
                space,
                String::new(),
                purpose,
                agents,
                self.registry.clone(),
                draft,
                live,
                p,
                cx,
            );
            picker.set_terminal(terminal);
            picker
        });
        cx.subscribe(&picker, |t, source, ev, cx| {
            if t.agent_panel.as_ref() != Some(&source) {
                return;
            }
            if matches!(ev, agent_picker::Event::Terminal)
                && let Some(k) = Key::from_path(&t.path)
            {
                t.dismiss();
                t.open_terminal(&k);
            }
            cx.notify()
        })
        .detach();
        self.agent_panel = Some(picker);
        self.popup = Some(Popup::Agent);
        cx.notify()
    }
    pub(super) fn apply_pick(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.agent_panel.take() else {
            return;
        };
        let picker = panel.read(cx);
        let result =
            agent_picker::commit(picker.purpose, &picker.opened, &picker.draft, &picker.live);
        let workspace = picker.workspace.clone();
        let via_terminal = picker.via_terminal();
        if let Commit::Form(pick) = result {
            self.work.set_task_pick(pick, cx);
            return;
        }
        if result == Commit::Nothing {
            return;
        }
        let Some(key) = Key::from_path(&self.path).filter(|k| k.space == workspace) else {
            return;
        };
        let Some(thread) = self.threads.get_mut(&key) else {
            return;
        };
        if thread.sending {
            return;
        }
        thread.staged = match &result {
            Commit::Stage(v) => Some(v.clone()),
            _ => None,
        };
        if let Some(editor) = &thread.editor {
            editor.update(cx, |e, cx| {
                e.allow_empty = thread.staged.is_some();
                cx.notify()
            })
        }
        if let Commit::Configure(pick) = result {
            if via_terminal {
                self.change_terminal(key, pick, cx);
                return;
            }
            let pending = Pending::new(pick.clone());
            let started = pending.started;
            thread.pending_pick = Some(pending);
            self.dispatch(Command::Configure(key.clone(), pick));
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(30))
                    .await;
                let _ = this.update(cx, |t, cx| {
                    if let Some(thread) = t.threads.get_mut(&key)
                        && thread
                            .pending_pick
                            .as_ref()
                            .is_some_and(|p| p.started == started)
                    {
                        thread.pending_pick = None;
                        if Key::from_path(&t.path).as_ref() == Some(&key) {
                            t.toast = Some("The agent did not confirm the change".into())
                        }
                        cx.notify()
                    }
                });
            })
            .detach();
        }
    }
    /// The chip can sit in the reply box, a task form or Pano. The menu
    /// must stay inside that box even when the sidebar changes its width.
    pub(super) fn measure_agent_box(&self) -> impl IntoElement + use<> {
        let area = self.agent_box.clone();
        gpui::canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }
    pub(super) fn agent_menu(&self, panel: Stateful<Div>, w: &Window, cx: &Context<Self>) -> Div {
        let Some(picker) = &self.agent_panel else {
            return div();
        };
        let mode = picker.read(cx).modes();
        let size = w.viewport_size();
        let (x, y) = self.agent_anchor.get();
        let area = self.agent_box.get();
        let min = area.left().max(px(8.));
        let max = area.right().min(size.width - px(8.));
        let width = px(420.).min((max - min).max(px(80.)));
        let left = (x - px(6.)).clamp(min, (max - width).max(min));
        let panel = panel
            .aria_label(if mode {
                "Model, effort and mode"
            } else {
                "Model and effort"
            })
            .p_0()
            .gap_0()
            .w(width)
            .rounded(px(12.))
            .overflow_hidden()
            .child(picker.clone());
        let below = y < px(380.) && size.height - y > y;
        let edge = if below {
            (y + px(32.)).max(px(8.))
        } else {
            (size.height - y + px(13.)).max(px(8.))
        };
        column()
            .absolute()
            .inset_0()
            .pl(left)
            .when_else(
                below,
                |d| d.pt(edge).pb(px(8.)),
                |d| d.pb(edge).pt(px(8.)).justify_end(),
            )
            .child(panel)
    }
}
#[std::prelude::v1::test]
fn catalogue_filters_and_accepts_only_safe_custom_ids() {
    let rows = vec![
        ("local-1".into(), "Agent Name".into()),
        ("local-1".into(), "Duplicate".into()),
    ];
    assert_eq!(crate::agent_picker::catalogue(&rows, "").len(), 1);
    assert_eq!(
        crate::agent_picker::catalogue(&rows, " Agent Name "),
        rows[..1]
    );
    assert_eq!(
        crate::agent_picker::catalogue(&rows, " local-1 "),
        rows[..1]
    );
    assert_eq!(
        crate::agent_picker::catalogue(&rows, "local")[1].1,
        "Use local"
    );
    for q in ["-flag", "no name", "a/b", "claude-code"] {
        assert!(crate::agent_picker::catalogue(&rows, q).is_empty())
    }
}
