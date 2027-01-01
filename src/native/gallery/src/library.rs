// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use gpui::{prelude::*, *};
use ui::charts::{Chart, ChartSvg, Granularity, HeatmapChart, Plot, Sample, Scale};
use ui::editor::{Editor, EditorEvent, Mode};
use ui::forms::{Choice, Schedule, ScheduleInput, Select, SelectKind, Toggle};
use ui::overlay::{Kind, Options, Overlay, toast};
use ui::{Next, Previous, icons::*, rows::*, theme::*, virtual_list::VirtualList};

/// --library [light|dark] [rows|sidebar|composer|overlays|forms|charts] [output.png width height]
pub fn run(args: &[String]) -> bool {
    if args.first().map(String::as_str) != Some("--library") {
        return false;
    }
    let dark = args.get(1).is_some_and(|s| s == "dark");
    let panel = args.get(2).cloned().unwrap_or_else(|| "rows".into());
    if let [_, _, _, path, width, height] = args {
        let mut cx = ui::headless::context();
        let viewport = size(px(width.parse().unwrap()), px(height.parse().unwrap()));
        let window = cx
            .open_window(viewport, |w, cx| {
                cx.new(|cx| Library::new(panel, dark, w, cx))
            })
            .unwrap();
        cx.simulate_window_scale_factor_change(window.into(), 1.);
        ui::headless::save(&mut cx, window.into(), path).unwrap();
    } else {
        gpui_platform::application().run(move |cx| {
            ui::fonts::install(cx.text_system());
            ui::bind_navigation(cx);
            cx.open_window(Default::default(), move |w, cx| {
                cx.new(|cx| Library::new(panel, dark, w, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true)
        });
    }
    true
}

struct Library {
    root: FocusHandle,
    panel: String,
    p: Palette,
    selected: usize,
    tab: usize,
    list: VirtualList<usize>,
    editor: Entity<Editor>,
    output: String,
    charts: Vec<Entity<Chart>>,
    overlay: Option<Entity<Overlay>>,
    field: Entity<Editor>,
    selects: Vec<Entity<Select>>,
    schedule: Entity<ScheduleInput>,
    flags: [bool; 2],
}
impl Library {
    fn new(panel: String, dark: bool, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let root = cx.focus_handle();
        w.focus(&root, cx);
        let editor = cx.new(|cx| {
            let mut editor = Editor::new(
                Mode::Composer,
                "Message",
                if dark { DARK } else { LIGHT },
                cx,
            );
            editor.candidates = ["/review", "/plan", "@Sam", "@Jo"].map(String::from).into();
            editor.attachments = vec!["notes.txt".into()];
            editor.set_value("Hello 👋 مرحبا\n/re", cx);
            editor
        });
        cx.subscribe(&editor, |this, editor, event, cx| {
            match event {
                EditorEvent::Submit(value) => {
                    this.output = value.clone();
                    editor.update(cx, |v, cx| {
                        v.attachments.clear();
                        v.set_value("", cx)
                    })
                }
                EditorEvent::RemoveAttachment(i) => editor.update(cx, |v, cx| {
                    v.attachments.remove(*i);
                    cx.notify()
                }),
                _ => return,
            }
            cx.notify()
        })
        .detach();
        let p = if dark { DARK } else { LIGHT };
        let field = cx.new(|cx| {
            let mut field = Editor::new(Mode::Field, "Workspace", p, cx);
            field.set_value("Design", cx);
            field
        });
        let selects = [
            (SelectKind::Select, "Visibility", ["Private", "Team"]),
            (
                SelectKind::Agent,
                "Agent",
                ["Workspace agent", "Build agent"],
            ),
            (SelectKind::Model, "Model", ["Default", "Fast"]),
        ]
        .into_iter()
        .map(|(kind, label, items)| {
            cx.new(|cx| {
                Select::new(
                    kind,
                    label,
                    items
                        .into_iter()
                        .map(|name| Choice {
                            id: name.into(),
                            name: name.into(),
                            detail: String::new(),
                        })
                        .collect(),
                    items[0],
                    p,
                    cx,
                )
            })
        })
        .collect();
        let schedule = cx.new(|cx| {
            ScheduleInput::new(
                Schedule::Once("2026-12-31T09:00:00".parse().unwrap()),
                "2026-12-31".parse().unwrap(),
                p,
                cx,
            )
        });
        let samples: Vec<_> = [
            2, 5, 4, 12, 10, 7, 4, 6, 14, 8, 9, 5, 3, 6, 7, 8, 11, 9, 6, 7, 9,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, count)| Sample {
            label: format!("2026-12-{:02}", i + 1),
            count,
        })
        .collect();
        let heat = HeatmapChart {
            data: samples.iter().map(|s| (s.label.clone(), s.count)).collect(),
            start: "2026-11-01T00:00:00".parse().unwrap(),
            end: "2026-12-31T23:59:00".parse().unwrap(),
            granularity: Granularity::Day,
            scale: Scale::Violet,
        };
        let line = ChartSvg {
            data: samples,
            color: p.ink,
            fixed: None,
        };
        let charts = vec![
            cx.new(|cx| Chart::new("Tasks", Plot::Line(line), p, cx)),
            cx.new(|cx| Chart::new("Activity", Plot::Heat(heat), p, cx)),
        ];
        Self {
            charts,
            field,
            selects,
            schedule,
            flags: [true, false],
            editor,
            output: String::new(),
            overlay: None,
            root,
            panel,
            p: if dark { DARK } else { LIGHT },
            selected: 1,
            tab: 0,
            list: VirtualList::new((0..500).collect()),
        }
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let names = [
            "Review workspace invitations",
            "Update the release notes",
            "Schedule weekly reports",
            "Check the new layout",
            "Triage the inbox",
            "Archive finished tasks",
            "Sam",
        ];
        div()
            .p(px(16.))
            .child(
                WorkspaceRow {
                    name: "Design",
                    working: 2,
                    total: 7,
                    queued: 0,
                    open: self.selected == 0,
                }
                .render(
                    "design",
                    p,
                    icon(FORK, 14., p.quiet),
                    cx.listener(|this, _, _, cx| {
                        this.selected = 0;
                        cx.notify()
                    }),
                ),
            )
            .children(TONES.into_iter().enumerate().map(|(i, tone)| {
                MemberRow {
                    name: "Sam",
                    task: if i == 6 { "" } else { names[i] },
                    tone,
                    queued: if i == 1 { 3 } else { 0 },
                    first: i == 0,
                    last: i == 6,
                    open: self.selected == i + 1,
                }
                .render(
                    i,
                    p,
                    icon(if i % 2 == 0 { AGENT } else { PERSON }, 14., p.quiet),
                    status(tone, p, 0, true),
                    cx.listener(move |this, _, _, cx| {
                        this.selected = i + 1;
                        cx.notify()
                    }),
                )
            }))
    }
    fn forms(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        div()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(text("Workspace", 12., 16., p.ink).font_weight(FontWeight::BOLD))
            .child(self.field.clone())
            .children(
                ["Visibility", "Agent", "Model"]
                    .into_iter()
                    .zip(&self.selects)
                    .map(|(label, select)| {
                        div()
                            .child(text(label, 12., 18., p.ink).font_weight(FontWeight::BOLD))
                            .child(select.clone())
                    }),
            )
            .children(
                [
                    (Toggle::Switch, "Notifications"),
                    (Toggle::CheckBox, "Clear context"),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (toggle, name))| {
                    let view = cx.entity();
                    toggle.render(i, name, self.flags[i], p, move |on, _, cx| {
                        view.update(cx, |v, cx| {
                            v.flags[i] = on;
                            cx.notify()
                        })
                    })
                }),
            )
            .child(self.schedule.clone())
    }
    fn overlays(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let mut page = div().relative().size_full().p(px(16.));
        let mut buttons = div().flex().flex_wrap().gap(px(8.));
        for (label, kind) in [
            ("Menu", Kind::Menu(ui::picker::rect(16., 16., 90., 32.))),
            ("Find task", Kind::Palette),
            ("Dialog", Kind::Dialog),
            ("Drawer", Kind::Drawer),
            ("Archive", Kind::Confirm),
            ("Permission", Kind::Permission),
        ] {
            buttons = buttons.child(
                button(
                    label,
                    label,
                    p,
                    cx.listener(move |this, _, w, cx| {
                        let actions = match kind {
                            Kind::Palette | Kind::Menu(_) => {
                                vec!["Review invitations", "Update notes", "Schedule reports"]
                            }
                            Kind::Permission => vec!["Deny", "Allow once"],
                            Kind::Confirm => vec!["Cancel", "Archive"],
                            _ => vec!["Close"],
                        };
                        let overlay = cx.new(|cx| {
                            Overlay::open(
                                Options {
                                    title: label.into(),
                                    kind,
                                    actions: actions.into_iter().map(str::to_owned).collect(),
                                    description: match kind {
                                        Kind::Permission => "Allow the agent to read notes.txt?",
                                        Kind::Confirm => "Archive this workspace?",
                                        _ => "Workspace details",
                                    }
                                    .into(),
                                    content: None,
                                },
                                p,
                                w,
                                cx,
                            )
                        });
                        cx.subscribe(&overlay, |v, _, outcome, cx| {
                            v.output = format!("{outcome:?}");
                            v.overlay = None;
                            cx.notify()
                        })
                        .detach();
                        this.overlay = Some(overlay);
                        cx.notify()
                    }),
                )
                .tooltip(ui::tooltip::title(format!("Open {label}")))
                .px(px(12.))
                .h(px(32.))
                .border_1()
                .border_color(rgb(p.line))
                .child(text(label, 13., 18., p.ink)),
            )
        }
        page = page.child(buttons);
        if !self.output.is_empty() {
            page = page.child(toast(
                &self.output,
                w,
                p,
                cx.listener(|v, _, _, cx| {
                    v.output.clear();
                    cx.notify()
                }),
            ))
        }
        page.children(self.overlay.clone())
    }
    fn rows(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let wide = w.viewport_size().width >= px(768.);
        let view = cx.entity().downgrade();
        let selected = self.selected;
        div()
            .flex()
            .flex_col()
            .size_full()
            .p(px(16.))
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(avatar("Sam", p, 24., None))
                    .child(text("Workspace", 14., 20., p.ink).flex_1())
                    .child(title_control(
                        "theme",
                        "Change theme",
                        MENU,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.p = if this.p.stage == LIGHT.stage {
                                DARK
                            } else {
                                LIGHT
                            };
                            cx.notify()
                        }),
                    )),
            )
            .child(sidebar_group("Navigation", p).child(navigation(
                "tasks",
                "Tasks",
                FORK,
                true,
                p,
                cx.listener(|this, _, _, cx| {
                    this.tab = 0;
                    cx.notify()
                }),
            )))
            .child(self.sidebar(cx))
            .child(tabs(
                "views",
                "Tasks",
                &["Active", "Empty", "Loading", "Error"],
                self.tab,
                p,
                move |i, _, cx| {
                    view.update(cx, |v, cx| {
                        v.tab = i;
                        cx.notify()
                    })
                    .ok();
                },
            ))
            .child(match self.tab {
                1 => Feedback::Empty.render("No tasks", p),
                2 => Feedback::Loading.render("Loading tasks", p),
                3 => Feedback::Error.render("Could not load tasks", p),
                _ => {
                    let view = cx.entity().downgrade();
                    self.list
                        .element("list", "Tasks", move |i, _, _| {
                            let view = view.clone();
                            TaskRow {
                                title: &format!("Review task {}", i + 1),
                                workspace: if i % 2 == 0 { "Design" } else { "" },
                                time: "2m",
                                tone: TONES[i % 7],
                                assignee: if i % 2 == 0 {
                                    Assignee::Person
                                } else {
                                    Assignee::Agent
                                },
                                selected: i == selected,
                                wide,
                            }
                            .render(i, p, move |_, _, cx| {
                                view.update(cx, |v, cx| {
                                    v.selected = i;
                                    cx.notify()
                                })
                                .ok();
                            })
                            .into_any_element()
                        })
                        .flex_1()
                        .min_h_0()
                }
            })
    }
}
impl Render for Library {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.root)
            .size_full()
            .bg(rgb(self.p.stage))
            .font_family(ui::fonts::SANS)
            .on_action(cx.listener(|_, _: &Next, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &Previous, w, cx| w.focus_prev(cx)))
            .child(match self.panel.as_str() {
                "charts" => div()
                    .size_full()
                    .p(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .children(["Tasks", "Activity"].into_iter().zip(&self.charts).map(
                        |(name, chart)| {
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(
                                    text(name, 14., 20., self.p.ink)
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(div().flex_1().min_h_0().child(chart.clone()))
                        },
                    )),
                "forms" => self.forms(cx),
                "overlays" => self.overlays(w, cx),
                "composer" => div()
                    .p(px(16.))
                    .child(text(self.output.clone(), 13., 20., self.p.ink))
                    .child(self.editor.clone()),
                "sidebar" => self.sidebar(cx),
                _ => self.rows(w, cx),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Library;
    use gpui::{Focusable, TestAppContext, point, px, size};

    #[gpui::test]
    fn command_and_prompt_actions(cx: &mut TestAppContext) {
        cx.update(ui::bind_navigation);
        let (view, cx) = cx.add_window_view(|w, cx| Library::new("overlays".into(), false, w, cx));
        cx.simulate_resize(size(px(720.), px(520.)));
        cx.update(|w, app| w.draw(app).clear(app));
        cx.simulate_click(point(px(25.), px(28.)), Default::default());
        cx.update(|w, app| {
            w.draw(app).clear(app);
            assert!(view.read(app).overlay.is_some());
        });
        cx.simulate_keystrokes("down enter");
        cx.update(|w, app| {
            w.draw(app).clear(app);
            assert!(view.read(app).overlay.is_none());
            assert_eq!(view.read(app).output, "Chosen(1)");
        });
        cx.simulate_click(point(px(94.), px(28.)), Default::default());
        cx.update(|w, app| w.draw(app).clear(app));
        cx.simulate_input("reports");
        cx.simulate_keystrokes("enter");
        cx.update(|_, app| assert_eq!(view.read(app).output, "Chosen(2)"));
    }

    #[gpui::test]
    fn compose_and_send(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|w, cx| Library::new("composer".into(), true, w, cx));
        let editor = cx.update(|w, app| {
            let editor = view.read(app).editor.clone();
            w.focus(&editor.focus_handle(app), app);
            w.draw(app).clear(app);
            editor
        });
        cx.simulate_keystrokes("enter");
        cx.update(|_, app| assert!(editor.read(app).value().ends_with("/review ")));
        // Control+A on macOS moves to the beginning of the visual line.
        let primary = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        cx.simulate_keystrokes(&format!("{primary}-a {primary}-x {primary}-v {primary}-z"));
        cx.update(|_, app| assert_eq!(editor.read(app).value(), ""));
        cx.simulate_keystrokes(&format!("{primary}-shift-z shift-enter"));
        cx.simulate_input("@S");
        cx.simulate_keystrokes(&format!("enter {primary}-enter"));
        cx.update(|_, app| {
            assert_eq!(view.read(app).output, "Hello 👋 مرحبا\n/review \n@Sam ");
            assert!(editor.read(app).value().is_empty());
            assert!(editor.read(app).attachments.is_empty());
        });
    }
}
