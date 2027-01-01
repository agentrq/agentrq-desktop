// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V026 • Only visible messages are laid out. Each task retains its editor and
//! list anchor when the user moves to another route.
use super::*;
use ui::tooltip::{Hint, Side};
#[path = "task_detail/approval.rs"]
mod approval;
#[path = "task_detail/audio.rs"]
mod audio;
#[path = "task_detail/links.rs"]
mod links;
#[path = "task_detail/minimap.rs"]
mod minimap;
#[path = "task_detail/plan.rs"]
mod plan;
#[path = "task_detail/tools.rs"]
pub(super) mod tools;
#[path = "task_detail/trajectory.rs"]
mod trajectory;
#[path = "task_detail/usage.rs"]
mod usage;

// App.vue pads the outer page by window width. TaskDetailView's two
// container queries apply independently inside that padding.
#[derive(Clone, Copy, PartialEq)]
struct TaskLayout {
    inset: f32,
    narrow: bool,
    small: bool,
    split: bool,
    phone: bool,
    inner: f32,
}
impl TaskLayout {
    fn new(window: f32, pane: f32, split: bool) -> Self {
        let inset = if split || window < 768. { 8. } else { 0. };
        let inner = pane - 2. * inset;
        Self {
            inset,
            narrow: inner < 768.,
            small: inner < 640.,
            split,
            phone: window < 640.,
            inner,
        }
    }
    fn header(self) -> f32 {
        self.inset + if self.narrow { 6. } else { 16. }
    }
    fn composer_bottom(self) -> f32 {
        // The split chat wrapper already contributes 8 of the 16 desktop pixels.
        let page = if self.split { 8. } else { 16. + self.inset };
        page + if self.small {
            8.
        } else if self.narrow {
            16.
        } else {
            0.
        }
    }
    fn messages(self) -> f32 {
        self.inset + if self.small { 4. } else { 16. }
    }
}
#[cfg(test)]
thread_local! {static REPLY_DRAWS:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};}

// While the agent works, the clock, dots and tool events notify their own
// entities. Reuse the measured replies across those frames. A desktop change
// (including a message, fold or inspection) must measure them afresh.
struct ReplyRow {
    desktop: gpui::WeakEntity<Desktop>,
    key: Key,
    index: usize,
    layout: TaskLayout,
    map: bool,
    palette: Palette,
    height: std::rc::Rc<std::cell::Cell<Option<gpui::Pixels>>>,
    _changes: gpui::Subscription,
}

impl Render for ReplyRow {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = self.height.clone();
        self.desktop
            .update(cx, |d, cx| {
                d.message(
                    &self.key,
                    self.index,
                    self.palette,
                    self.layout,
                    self.map,
                    false,
                    w,
                    cx,
                )
                .relative()
                .child(
                    gpui::canvas(
                        move |bounds, _, _| height.set(Some(bounds.size.height)),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .unwrap_or_else(|_| div())
    }
}

#[test]
fn card_and_window_breakpoints_are_independent() {
    assert_eq!(
        TaskLayout::new(1680., 446., true).composer_bottom() + 8.,
        24.
    );
    assert!(TaskLayout::new(1280., 446., true).small);
    assert!(!TaskLayout::new(1280., 656., true).small);
    assert_eq!(TaskLayout::new(1280., 640., false).composer_bottom(), 32.);
    assert_eq!(TaskLayout::new(1280., 768., false).composer_bottom(), 16.);
    assert_eq!(TaskLayout::new(420., 420., false).composer_bottom(), 32.);
    for (window, pane, header, messages) in [
        (1280., 462., 6., 4.),
        (1280., 639., 6., 4.),
        (1280., 640., 6., 16.),
        (1280., 767., 6., 16.),
        (1280., 768., 16., 16.),
        (420., 420., 14., 12.),
    ] {
        let layout = TaskLayout::new(window, pane, false);
        assert_eq!((layout.header(), layout.messages()), (header, messages));
    }
}

#[gpui::test]
fn activity_stays_in_the_agent_column_across_replies(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let message = |second, mine| Message {
        id: format!("m{second}"),
        text: "Check the export".into(),
        mine,
        created: Some(
            chrono::DateTime::from_timestamp(second, 0)
                .unwrap()
                .fixed_offset(),
        ),
        ..Default::default()
    };
    for panel in [false, true] {
        let (app, view) = cx.add_window_view(|_, _| {
            let mut desktop = Desktop::new(path.into(), true, false);
            desktop.panel = panel;
            desktop.board.tasks[0].status = "completed".into();
            let mut thread = Thread::default();
            for (second, mine) in [(10, false), (20, true), (30, true)] {
                thread.append(message(second, mine));
                thread
                    .trace
                    .calls
                    .push(std::sync::Arc::new(client::routes::ToolCall {
                        id: Some(second.to_string()),
                        tool_name: Some("Shell".into()),
                        input_preview: Some(format!(r#"{{"command":"check {second}"}}"#)),
                        status: Some("completed".into()),
                        created_at: Some(
                            chrono::DateTime::from_timestamp(second + second / 10, 0)
                                .unwrap()
                                .to_rfc3339(),
                        ),
                        ..Default::default()
                    }));
            }
            desktop.threads.insert(key.clone(), thread);
            desktop
        });
        view.simulate_resize(gpui::size(px(if panel { 1056. } else { 1440. }), px(1080.)));
        view.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.draw(cx).clear(cx);
        });
        let agent = view.debug_bounds("message-1").unwrap();
        let human = view.debug_bounds("message-3").unwrap();
        assert!(human.left() > agent.left());
        assert_eq!(human.right(), agent.right());
        let last = "Worked for 3s · Ran 1 command";
        for title in [
            "Worked for 1s · Ran 1 command",
            "Worked for 2s · Ran 1 command",
            last,
        ] {
            let toggle = view.debug_bounds(title).unwrap();
            // The pinned group insets its toggle by 4px margin, 2px rule and 12px padding.
            assert_eq!(toggle.left() - px(18.), agent.left());
            assert_eq!(toggle.right(), agent.right());
        }
        let toggle = view.debug_bounds(last).unwrap();
        assert_eq!(toggle.top() - human.bottom(), px(36.));
        view.simulate_click(toggle.center(), Default::default());
        view.update(|w, cx| w.draw(cx).clear(cx));
        let row = view.debug_bounds("check 30").unwrap();
        assert_eq!(row.left(), toggle.left());
        assert_eq!(row.right(), agent.right());
        app.update(view, |desktop, cx| {
            desktop
                .threads
                .get_mut(&key)
                .unwrap()
                .append(message(35, false));
            cx.notify();
        });
        view.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(view.debug_bounds("message-3").unwrap(), human);
        assert_eq!(
            view.debug_bounds("Worked for 5s · Ran 1 command").unwrap(),
            toggle
        );
        assert_eq!(view.debug_bounds("check 30").unwrap(), row);
        assert_eq!(view.debug_bounds("message-4").unwrap().left(), agent.left());
    }
}

#[gpui::test]
fn reading_history_skips_per_message_reply_checks(cx: &mut gpui::TestAppContext) {
    use crate::conversation::REPLY_CHECKS;
    let path = "/tasks/active/w3/t3";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new(path.into(), true, false);
        let mut thread = Thread::default();
        for i in 0..300 {
            thread.append(crate::records::message(client::routes::Message {
                id: Some(i.to_string()),
                sender: Some("agent".into()),
                text: Some(format!("Report {i}")),
                ..Default::default()
            }));
        }
        desktop.threads.insert(key.clone(), thread);
        desktop
    });
    cx.simulate_resize(gpui::size(px(1280.), px(1080.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |desktop, cx| {
            desktop.threads[&key].list.scroll_to(gpui::ListOffset {
                item_ix: 100,
                offset_in_item: px(0.),
            });
            cx.notify();
        });
        REPLY_CHECKS.set(0);
        w.draw(cx).clear(cx);
        // Header, composer and queue can check once each, regardless of height.
        let checks = REPLY_CHECKS.get();
        assert!((1..=5).contains(&checks), "{checks} reply checks");
    });
}

#[gpui::test]
fn the_view_choice_follows_the_device(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/tasks/active/w3/t3".into(), true, false));
    app.update(cx, |desktop, cx| {
        assert!(!desktop.hide_tools);
        desktop.show_tools(false, cx);
        assert!(desktop.hide_tools);
        desktop.show_tools(true, cx);
        assert!(!desktop.hide_tools);
        desktop.show_trajectory(cx);
        desktop.show_trajectory(cx);
        assert!(desktop.trajectory);
    });
}

fn waiting_for_terminal(board: &Board, key: &Key, thread: &Thread) -> bool {
    board.space(&key.space).is_some_and(|s| s.asking) && agent_busy(board, key, thread)
}

// Even a non-stoppable agent can be busy. A progress reply is not a stop.
fn agent_busy(board: &Board, key: &Key, thread: &Thread) -> bool {
    board
        .space(&key.space)
        .is_some_and(|s| s.connected && (!s.supports_stop || thread.turn_active(true, true)))
        && board
            .task(key)
            .is_some_and(|t| t.status == "ongoing" && !t.human)
}
#[test]
fn terminal_question_is_for_the_active_agent_only() {
    let mut board = Board::demo();
    let key = board.tasks[3].key.clone();
    let thread = Thread::default();
    assert!(waiting_for_terminal(&board, &key, &thread));
    board.tasks[3].human = true;
    assert!(!waiting_for_terminal(&board, &key, &thread));
    board.tasks[3].human = false;
    board.spaces[3].connected = false;
    assert!(!waiting_for_terminal(&board, &key, &thread));
    board.spaces[3].connected = true;
    board.spaces[3].asking = false;
    assert!(!waiting_for_terminal(&board, &key, &thread));
}

// A reaction is often the only content in a badge. A minimal Linux install
// can have no emoji face at all. Share the same fallback with the picker.
pub(super) const QUICK: [&str; 8] = ["👍", "❤️", "😂", "😮", "🙏", "✅", "👀", "🎉"];

fn reaction_art(emoji: &str) -> Option<&'static str> {
    Some(match emoji {
        "👍" => {
            r##"<rect x="1" y="10" width="5" height="11" rx="1" fill="#eda018"/><path d="M6 11C10 9 11 5 11 2C11 0 15 1 15 5L14 9H20Q23 9 22 13L20 20Q19 22 17 22H11L6 20Z" fill="#ffc629"/><path d="M14 9H19Q16 11 18 13H22M17 16H21M17 19H20" stroke="#e68e18" fill="none" stroke-linecap="round"/>"##
        }
        "❤️" | "❤" => {
            r##"<path d="M12 22L3 13C-4 4 7 -2 12 6C17 -2 28 4 21 13Z" fill="#ef394e"/>"##
        }
        "😂" => {
            r##"<circle cx="12" cy="12" r="11" fill="#ffcc36"/><path d="M5 10L8 8L10 10M14 10L16 8L19 10" fill="none" stroke="#62380c" stroke-width="2"/><path d="M6 13H18Q12 27 6 13"/><path d="M5 10Q-4 14 3 17Q7 16 5 10M19 10Q28 14 21 17Q17 16 19 10" fill="#39aaff"/>"##
        }
        "😮" => {
            r##"<circle cx="12" cy="12" r="11" fill="#ffcc36"/><circle cx="8" cy="9" r="2"/><circle cx="16" cy="9" r="2"/><ellipse cx="12" cy="16" rx="3" ry="4"/>"##
        }
        "🙏" => {
            r##"<path d="M11 1L3 18L8 21L12 16L16 21L21 18L13 1Z" fill="#ffc629"/><path stroke="#d18719" d="M12 2V16"/><path fill="#4285d6" d="M3 16L10 21L8 24H0ZM21 16L14 21L16 24H24Z"/>"##
        }
        "✅" => {
            r##"<rect x="1" y="1" width="22" height="22" rx="4" fill="#48ae51"/><path stroke="white" stroke-width="3" fill="none" d="M5 12L10 17L20 6"/>"##
        }
        "👀" => {
            r##"<g fill="white" stroke="#999"><ellipse cx="6" cy="12" rx="5" ry="9"/><ellipse cx="18" cy="12" rx="5" ry="9"/></g><circle cx="4" cy="13" r="3"/><circle cx="16" cy="13" r="3"/>"##
        }
        "🎉" => {
            r##"<path d="M1 23L7 6L18 17Z" fill="#ffa415"/><path d="M5 13L11 19M10 5L12 1M19 12L23 11" stroke="#d73d79" stroke-width="2"/><path d="M14 9L21 3M14 5L15 2" stroke="#4c8cdf" stroke-width="2"/><circle cx="20" cy="7" r="1.5" fill="#42ae57"/>"##
        }
        _ => return None,
    })
}
pub(super) fn reaction_glyph(emoji: &str, size: f32, cx: &gpui::App) -> Div {
    use std::sync::{Arc, OnceLock};
    static FACE: OnceLock<Option<&'static str>> = OnceLock::new();
    let face = FACE.get_or_init(|| {
        let available = cx.text_system().all_font_names();
        ["Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji"]
            .into_iter()
            .find(|name| available.iter().any(|f| f == name))
    });
    let frame = row().flex_none().justify_center().size(px(size + 3.));
    if face.is_none()
        && let Some(art) = reaction_art(emoji)
    {
        let xml = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 24 24">{art}</svg>"#
        );
        let image = gpui::Image::from_bytes(gpui::ImageFormat::Svg, xml.into_bytes());
        return frame.child(gpui::img(gpui::ImageSource::Image(Arc::new(image))).size(px(size)));
    }
    frame
        .text_size(px(size))
        .line_height(px(size + 2.))
        .when_some(*face, |d, face| d.font_family(face))
        .child(emoji.to_owned())
}

#[test]
fn quick_reactions_have_fallbacks_without_replacing_other_graphemes() {
    for emoji in QUICK {
        assert!(reaction_art(emoji).is_some());
    }
    assert_eq!(reaction_art("❤"), reaction_art("❤️"));
    assert_eq!(reaction_art("👍🏽"), None);
    assert_eq!(reaction_art("🦀"), None);
}

// The panel must also work on installations without a color emoji font.
fn comment_icon(p: Palette) -> gpui::Svg {
    if p.stage == theme::DARK.stage {
        return icon(
            r#"<path stroke="none" fill="black" fill-rule="evenodd" d="M22 11c0 5-4.5 9-10 9l-5 2 1-3c-4-1.2-6-4.5-6-8 0-5 4.5-9 10-9s10 4 10 9ZM5.5 11a1.5 1.5 0 103 0 1.5 1.5 0 10-3 0m5 0a1.5 1.5 0 103 0 1.5 1.5 0 10-3 0m5 0a1.5 1.5 0 103 0 1.5 1.5 0 10-3 0"/>"#,
            11.,
            0xffffff,
        );
    }
    icon(
        r#"<path stroke-width="2" d="M22 11c0 5-4.5 9-10 9l-5 2 1-3c-4-1.2-6-4.5-6-8 0-5 4.5-9 10-9s10 4 10 9Z"/><path stroke-width="3" d="M7 11h.01M12 11h.01M17 11h.01"/>"#,
        11.,
        p.button,
    )
}
fn edge(p: Palette) -> u32 {
    if p.stage == theme::DARK.stage {
        p.rail
    } else {
        p.line
    }
}
fn secondary(p: Palette) -> u32 {
    if p.stage == theme::DARK.stage {
        p.quiet
    } else {
        0x4a5565
    }
}
fn group_title(label: &str, p: Palette) -> Div {
    ui::rows::tracked(
        &label.to_uppercase(),
        9.,
        0.45,
        p.muted,
        FontWeight::SEMIBOLD,
    )
    .pt(px(9.))
    .line_height(px(14.))
    .h(px(24.))
}
fn panel(p: Palette) -> Div {
    column()
        .min_w_0()
        .border_1()
        .border_color(rgb(edge(p)))
        .bg(rgb(p.stage))
        .rounded(px(4.))
        .overflow_hidden()
}
fn bar_palette(p: Palette) -> Palette {
    Palette {
        hover: if p.stage == theme::DARK.stage {
            p.hover
        } else {
            0xf3f4f6
        },
        ..p
    }
}
/// Agent-written text names any address it likes. The system is asked to open
/// only a web one: never a file, or a link that starts another app.
fn web_link(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

#[test]
fn only_web_addresses_are_handed_to_the_system() {
    assert!(web_link("https://example.org/a") && web_link("http://localhost:3000"));
    for other in [
        "file://host/share/tool.exe",
        "mailto:a@example.org",
        "tel:1",
        "javascript:alert(1)",
        "/pano/x",
        "www.example.org",
    ] {
        assert!(!web_link(other), "{other}");
    }
}

fn bar_title(
    toggle: Stateful<Div>,
    glyph: &str,
    label: &'static str,
    count: Option<String>,
    summary: &str,
    open: bool,
    folded: bool,
    comments: usize,
    p: Palette,
) -> Stateful<Div> {
    let dark = p.stage == theme::DARK.stage;
    let arrow = r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#;
    toggle
        .aria_expanded(open)
        .flex_none()
        .min_w_0()
        .rounded_none()
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .bg(rgb(if dark { 0x242427 } else { p.hover }))
        .child(icon(glyph, 14., p.quiet).flex_none())
        .when(!folded, |d| {
            d.child(
                text(label, 10., 15., if dark { 0xe4e4e7 } else { p.button })
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_none(),
            )
        })
        .when_some(count, |d, n| {
            d.child(
                text(n, 9., 13.5, p.quiet)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_none(),
            )
        })
        .when(!summary.is_empty(), |d| {
            d.child(
                text(format!("· {summary}"), 11., 17., secondary(p))
                    .min_w_0()
                    .truncate(),
            )
        })
        .when(!folded, |d| d.child(fill()))
        .when(comments > 0, |d| {
            d.child(
                row()
                    .id("comment-count")
                    .tooltip(ui::tooltip::title(format!(
                        "{comments} comment{}",
                        if comments == 1 { "" } else { "s" }
                    )))
                    .gap(px(3.))
                    .flex_none()
                    .child(comment_icon(p))
                    .child(
                        text(comments.to_string(), 9., 13.5, p.muted)
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
        })
        .when(!folded, |d| {
            d.child(ui::motion::Chevron(
                icon(arrow, 12., p.muted).flex_none(),
                if open { 0.5 } else { 0. },
            ))
        })
}

const SMILE: &str = r#"<g stroke-width="2"><circle cx="12" cy="12" r="10"/><path d="M8 14s1.5 2 4 2 4-2 4-2"/><path d="M9 9h.01M15 9h.01"/></g>"#;
use crate::{conversation::Chat, drafts::Saved};
use content::{Action, View, activity::Decision, card::Interaction};
use ui::editor::{Editor, EditorEvent, Mode};
const CHAT: &str = r#"<path stroke-width="2.2" d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8-1.06 0-2.077-.163-3.02-.463L3 21l1.51-4.532A7.965 7.965 0 013 12c0-4.418 4.03-8 9-8s9 3.582 9 8z"/>"#;
const WRENCH: &str = r#"<path stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="M11.42 15.17L17.25 21A2.652 2.652 0 1021 17.25l-5.877-5.877M11.42 15.17l2.496-3.03c.317-.384.74-.626 1.208-.766M11.42 15.17l-4.655 5.653a2.548 2.548 0 11-3.586-3.586l6.837-5.63m5.108-.929a2.548 2.548 0 00-3.586-3.586l-6.837 5.63m5.108-.929l-4.655 5.653" />"#;
const TOOLS: &str = r#"<mask id="task-view-tools-cut"><rect width="24" height="24" fill="white" /><path transform="translate(10.5 9) scale(.7)" d="M14.7 6.3a4 4 0 00-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 005.4-5.4l-2.5 2.5-2.4-.6-.6-2.4z" fill="black" stroke="black" stroke-width="8" /></mask><g mask="url(#task-view-tools-cut)"><path transform="scale(.8)" stroke-width="2.75" d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8-1.06 0-2.077-.163-3.02-.463L3 21l1.51-4.532A7.965 7.965 0 013 12c0-4.418 4.03-8 9-8s9 3.582 9 8z" /></g><path transform="translate(10.5 9) scale(.7)" stroke-width="3.1" d="M14.7 6.3a4 4 0 00-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 005.4-5.4l-2.5 2.5-2.4-.6-.6-2.4z" />"#;
const UPLOAD: &str = r#"<path stroke-width="2" d="M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M15 13l-3-3m0 0l-3 3m3-3v12"/>"#;
const EXPAND: &str = r#"<path stroke-width="2" d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>"#;
const PANEL: &str = r#"<path stroke-width="2" d="M4 5h16a1 1 0 011 1v12a1 1 0 01-1 1H4a1 1 0 01-1-1V6a1 1 0 011-1zm11 0v14"/>"#;
const FILE: &str = r#"<path stroke-width="2" d="M7 21h10a2 2 0 002-2V9.414a1 1 0 00-.293-.707l-5.414-5.414A1 1 0 0012.586 3H7a2 2 0 00-2 2v14a2 2 0 002 2z"/>"#;
const CLIP: &str = r#"<path stroke-width="2" d="M15.172 7l-6.586 6.586a2 2 0 102.828 2.828l6.414-6.586a4 4 0 00-5.656-5.656l-6.415 6.585a6 6 0 108.486 8.486L20.5 13"/>"#;
impl Desktop {
    pub(super) fn conversation(
        &mut self,
        p: Palette,
        pane_width: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let view = self.conversation_body(p, pane_width, w, cx);
        self.accept_files(view, p, cx)
    }
    /// Files dropped anywhere on a task join its next message, as in the web.
    /// With no agent to take them, only a person's task does.
    fn accept_files(&self, view: Div, p: Palette, cx: &Context<Self>) -> Div {
        let Some(key) = Key::from_path(&self.path) else {
            return view;
        };
        let staged = self.threads.get(&key).is_some_and(|t| t.staged.is_some());
        let taken = !self.board.replies(&key, staged).read_only
            && (self.board.space(&key.space).is_some_and(|s| s.connected)
                || self.board.task(&key).is_some_and(|t| t.human || t.pending));
        if !taken {
            return view;
        }
        let dark = self.dark;
        let overlay = column()
            .debug_selector(|| "task-drop".into())
            .absolute()
            .top(px(16.))
            .bottom(px(16.))
            .left(px(16.))
            .right(px(16.))
            .items_center()
            .justify_center()
            .border(px(4.))
            .border_dashed()
            .border_color(rgb(if dark { 0x3f3f46 } else { 0xd1d5dc }))
            .rounded(px(12.))
            .bg(rgba(if dark { 0x18181bf2 } else { 0xfffffff2 }))
            .child(
                row()
                    .size(px(64.))
                    .justify_center()
                    .rounded_full()
                    .shadow(ui::theme::shadow_sm())
                    .bg(rgb(if dark { 0x27272a } else { 0xf3f4f6 }))
                    .child(icon(UPLOAD, 32., p.button)),
            )
            .child(
                text("Drop files to attach", 14., 20., p.ink)
                    .mt(px(12.))
                    .font_weight(FontWeight::BOLD),
            )
            .child(
                text(
                    "Files will be uploaded with your next message",
                    10.,
                    15.,
                    p.quiet,
                )
                .mt(px(4.)),
            )
            .invisible()
            .group_drag_over::<gpui::ExternalPaths>("task-drop", |s| s.visible());
        view.relative()
            .group("task-drop")
            .on_drop(cx.listener(move |t, paths: &gpui::ExternalPaths, _, cx| {
                let files = paths.0.iter().cloned().map(Upload::File).collect();
                t.add_files(&key, files, cx);
            }))
            .child(overlay)
    }
    fn conversation_body(
        &mut self,
        p: Palette,
        pane_width: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(key) = Key::from_path(&self.path) else {
            return div().child("Task unavailable");
        };
        if self
            .title_edit
            .as_ref()
            .is_some_and(|edit| !edit.field.focus_handle(cx).is_focused(w))
        {
            self.finish_title(cx);
        }
        let thread = self.threads.entry(key.clone()).or_insert_with(|| {
            if self.demo {
                demo_thread(&key)
            } else {
                Thread::default()
            }
        });
        if !self.demo
            && self.connection.team_id.is_empty()
            && !self.connection.offline
            && !self.board.archived.contains(&key.space)
            && self.board.space(&key.space).is_some_and(|s| !s.connected)
        {
            if thread.chat.machine_read.is_none() {
                let token = std::rc::Rc::new(());
                thread.chat.machine_read = Some(token.clone());
                let space = key.space.clone();
                let target = key.clone();
                boards::run(
                    self.profile.clone(),
                    cx,
                    move |api| async move {
                        let machines = client::routes::get_machines()
                            .send(&api)
                            .await?
                            .machines
                            .unwrap_or_default();
                        let report = client::routes::get_workspaces_id_session(&space)
                            .send(&api)
                            .await?;
                        let sessions = report
                            .sessions
                            .unwrap_or_else(|| report.session.into_iter().collect());
                        Ok(held_machine(&machines, &sessions))
                    },
                    move |d, result, cx| {
                        if let Some(t) = d.threads.get_mut(&target)
                            && t.chat
                                .machine_read
                                .as_ref()
                                .is_some_and(|r| std::rc::Rc::ptr_eq(r, &token))
                        {
                            t.chat.held_machine = result.unwrap_or_default();
                            cx.notify()
                        }
                    },
                )
            }
        } else {
            thread.chat.machine_read = None;
            thread.chat.held_machine = None;
        }
        use client::live::DetailRead;
        if !self.demo && self.connection.signed && thread.load != Some(DetailRead::Loaded) {
            let state = thread.load.clone();
            self.watch_terminal(&key.space, true, false, false, cx);
            let panel = column()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .p(px(32.));
            let (title, detail, retry) = match state {
                Some(DetailRead::Gone) if !self.team().is_empty() => (
                    "No longer shared",
                    "The workspace or this task is no longer available to this team.".to_string(),
                    false,
                ),
                Some(DetailRead::Gone) => (
                    "Task not found",
                    "This task does not exist, or it was deleted or moved.".to_string(),
                    false,
                ),
                Some(DetailRead::Failed(error)) => ("The task didn't load", error, true),
                _ => {
                    let label = if self.connection.offline {
                        "The server is not available right now. Trying again…"
                    } else {
                        "Loading task…"
                    };
                    return panel.child(
                        text(label, 14., 21., p.quiet)
                            .id("task-loading")
                            .role(Role::Status)
                            .aria_label(label),
                    );
                }
            };
            return panel
                .child(text(title, 18., 28., p.ink).font_weight(FontWeight::BOLD))
                .child(
                    text(detail, 14., 22., p.quiet)
                        .max_w(px(420.))
                        .text_center(),
                )
                .when(retry, |d| {
                    d.child(
                        button("task-retry", "Try again", p, cx, move |t, _, _| {
                            t.threads.entry(key.clone()).or_default().load = None;
                            t.dispatch(Command::Open(Some(key.clone())));
                        })
                        .mt(px(8.))
                        .px(px(14.))
                        .py(px(7.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .child(text("Try again", 14., 20., p.ink)),
                    )
                });
        }
        let archived = self.board.archived.contains(&key.space);
        let busy = !self.connection.offline && agent_busy(&self.board, &key, thread);
        let resuming = self.connection.resuming.contains(&key.id);
        let asking = busy
            && !archived
            && self.connection.team_id.is_empty()
            && !resuming
            && waiting_for_terminal(&self.board, &key, thread);
        tools::prepare(thread, busy, resuming, asking);
        thread.trace.working.listen(cx);
        self.watch_terminal(&key.space, true, asking, false, cx);
        let connected = self.board.space(&key.space).is_some_and(|s| s.connected);
        self.offer_terminal(&key.space, connected, cx);
        let thread = self.threads.get_mut(&key).unwrap();
        let field = thread
            .editor
            .get_or_insert_with(|| {
                if let Some(saved) = self.connection.drafts.take(&Chat::storage(&key)) {
                    thread.chat.restore(&saved);
                }
                let draft = self.connection.drafts.take(&key).unwrap_or_default();
                thread.empty = draft.is_empty();
                let editor = cx.new(|cx| {
                    let mut e = Editor::new(
                        Mode::Composer,
                        shortcut_hint!("Type instructions… (", enter, " to send)"),
                        p,
                        cx,
                    );
                    thread.suggestions.apply(&self.board, &key, &mut e);
                    e.set_value(&draft, cx);
                    e
                });
                let key = key.clone();
                cx.subscribe(&editor, move |t, editor, event, cx| match event {
                    EditorEvent::Attach(entries) => {
                        let files = Upload::from_clipboard(entries);
                        t.add_files(&key, files, cx);
                    }
                    EditorEvent::Submit(_) => t.send(&key, cx),
                    EditorEvent::Suggest(item) if item.starts_with('#') => {
                        t.finder_event("ui_preset_insert", cx)
                    }
                    EditorEvent::RemoveAttachment(i) => {
                        if let Some(thread) = t.threads.get_mut(&key)
                            && *i < thread.uploads.len()
                        {
                            thread.uploads.remove(*i);
                            editor.update(cx, |e, cx| {
                                e.attachments.remove(*i);
                                cx.notify()
                            });
                            cx.notify()
                        }
                    }
                    EditorEvent::Changed => {
                        if let Some(thread) = t.threads.get_mut(&key) {
                            let value = editor.read(cx).value();
                            t.connection.drafts.write(&key, value);
                            let empty = value.is_empty();
                            if thread.empty != empty {
                                thread.empty = empty;
                                cx.notify()
                            }
                        }
                    }
                    _ => {}
                })
                .detach();
                editor
            })
            .clone();
        if thread.starting_agent.as_ref().is_some_and(|(agent, _)| {
            self.board
                .space(&key.space)
                .is_some_and(|s| s.current(agent).is_some())
        }) {
            thread.starting_agent = None;
        }
        let disabled = self.connection.offline
            || thread.sending
            || self.board.replies(&key, thread.staged.is_some()).read_only;
        let send_label = if thread.staged.is_some() {
            "Hand the task over"
        } else if thread.chat.queue.working {
            "Queue this message until the agent finishes"
        } else {
            "Send Message"
        };
        if field.read(cx).palette.stage != p.stage
            || field.read(cx).disabled != disabled
            || field.read(cx).send_label != send_label
        {
            field.update(cx, |e, cx| {
                e.disabled = disabled;
                e.send_label = send_label;
                e.palette = p;
                cx.notify()
            });
        }
        if !thread.ticking
            && ui::motion::presented(w)
            && (thread.silence.is_some()
                || thread.messages.iter().any(|m| {
                    crate::questions::deadline(m)
                        .is_some_and(|at| at > chrono::Utc::now().timestamp_millis())
                })
                || thread
                    .messages
                    .first()
                    .and_then(|m| m.metadata["transitions"].as_array())
                    .is_some_and(|a| !a.is_empty()))
        {
            thread.ticking = true;
            let window = w.window_handle();
            let k = key.clone();
            cx.spawn(async move |app, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(15))
                    .await;
                let visible = window
                    .update(cx, |_, w, _| ui::motion::presented(w))
                    .unwrap_or(false);
                let _ = app.update(cx, |d, cx| {
                    if let Some(t) = d.threads.get_mut(&k) {
                        t.ticking = false;
                        if t.restart.is_none()
                            && t.confirming.as_ref().and_then(|v| v.upgrade()).is_none()
                            && t.session_action.is_none()
                            && t.silence.as_ref().is_some_and(|s| !s.session.is_empty())
                        {
                            t.silence = None;
                        }
                        if visible && Key::from_path(&d.path).as_ref() == Some(&k) {
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        let list_state = thread.list.clone();
        // A disconnect can remove the recording control mid-session.
        if disabled {
            self.cancel_voice();
        }
        let task = self
            .connection
            .team_tasks
            .iter()
            .find(|t| t.key == key)
            .or_else(|| self.board.task(&key));
        let title = task.map_or_else(|| key.id.clone(), |t| t.title.clone());
        let status = task.map_or("", |t| t.status.as_str());
        let pending = task.is_some_and(|t| t.pending);

        let width = ui::scale::units(w.viewport_size().width);
        let chat_route = router::resolve(&self.path).chat == Some("V026");
        let split = chat_route && width >= 1024.;
        let layout = TaskLayout::new(width, pane_width, split);
        let narrow = layout.narrow;
        let pad = layout.header();
        let mut tabs = bar(p)
            .id("task-views")
            .role(Role::TabList)
            .aria_label("Task view")
            .h(px(29.))
            .rounded(px(8.));
        let thread = &self.threads[&key];
        let total = thread
            .messages
            .first()
            .and_then(|m| m.metadata["toolCallCount"].as_u64())
            .unwrap_or_default() as usize;
        let total = total.max(thread.trace.calls.len() + thread.trace.older.len());
        let mut choices = vec![
            ("Chat", CHAT, "Chat  C"),
            ("Trajectory", WRENCH, "Tool call trajectory  T"),
        ];
        if total > 0 {
            choices.insert(
                0,
                ("Chat with tool calls", TOOLS, "Chat with tool calls  C"),
            );
        }
        let current = if self.trajectory {
            "Trajectory"
        } else if total > 0 && !self.hide_tools {
            "Chat with tool calls"
        } else {
            "Chat"
        };
        for (idx, (id, svg, tip)) in choices.iter().copied().enumerate() {
            let active = id == current;
            let color = if active { p.accent } else { p.quiet };
            tabs = tabs.child(
                button(id, id, p, cx, move |d, _, cx| {
                    if id == "Trajectory" {
                        d.show_trajectory(cx)
                    } else {
                        d.trajectory = false;
                        // With no tool calls there is only Chat, and the
                        // choice made on another task is kept.
                        if total > 0 {
                            d.show_tools(id == "Chat with tool calls", cx)
                        }
                    }
                })
                .role(Role::Tab)
                .tooltip(ui::tooltip::title(tip))
                .aria_selected(active)
                .on_key_down(ui::rows::tab_arrows(idx, choices.len()))
                .min_w(px(35.))
                .h(px(23.))
                .px(px(10.))
                .gap(px(4.))
                .justify_center()
                .when(active, |d| {
                    d.bg(rgb(if self.dark { p.rail } else { p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(icon(svg, 14., color))
                .when(total > 0 && id == "Trajectory", |d| {
                    d.child(
                        text(total.to_string(), 9., 14., color)
                            .font_weight(FontWeight::BOLD)
                            .px(px(5.))
                            .rounded_full()
                            .bg(rgb(p.hover)),
                    )
                }),
            );
        }
        let rename_key = key.clone();
        let actions_key = key.clone();
        let status_key = key.clone();
        // The right edge follows the task pane when the side panel is resized.
        let anchor = std::rc::Rc::new(std::cell::Cell::new(gpui::Point::default()));
        let measured_status = anchor.clone();
        let header = row()
            .on_children_prepainted(move |children, _, _| {
                if let Some(bounds) = children.last() {
                    measured_status.set(bounds.bottom_right());
                }
            })
            .flex_none()
            .px(px(pad))
            .pt(px(12. + layout.inset))
            .pb(px(if narrow { 5. } else { 6. }))
            .gap(px(6.))
            .child(
                button("back", "Back", p, cx, |t, _, _| t.back(false))
                    .tooltip(ui::tooltip::title("Back to tasks"))
                    .w(px(20.))
                    .child(icon(BACK, 18., p.quiet)),
            )
            .child(
                if let Some(edit) = self.title_edit.as_ref().filter(|edit| edit.key == key) {
                    div()
                        .flex_1()
                        .min_w_0()
                        .border_b_1()
                        .border_color(rgb(p.accent))
                        .id("editing-title")
                        .on_mouse_down_out(cx.listener(|t, _, _, cx| t.finish_title(cx)))
                        .capture_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                            match e.keystroke.key.as_str() {
                                "escape" => t.title_edit = None,
                                "tab" => {
                                    t.finish_title(cx);
                                    return;
                                }
                                "enter" => t.finish_title(cx),
                                _ => return,
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .child(edit.field.clone())
                        .into_any_element()
                } else {
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::BLACK)
                        .text_size(px(if narrow { 18. } else { 20. }))
                        .line_height(px(if narrow { 22.5 } else { 25. }))
                        .debug_selector(|| "task-title".into())
                        .id("rename-task")
                        .role(Role::Heading)
                        .aria_level(1)
                        .aria_label(title.clone())
                        .when(
                            !archived
                                && self.team().is_empty()
                                && task.is_some_and(|task| {
                                    self.demo || title_open(task.created, chrono::Utc::now())
                                }),
                            |d| {
                                d.role(Role::Button)
                                    .aria_label(format!("Rename task, {title}"))
                                    .tooltip(ui::tooltip::title("Click to rename"))
                                    .focusable()
                                    .tab_stop(true)
                                    .focus_visible(ui::rows::focus_ring)
                                    .cursor_text()
                                    .on_click(cx.listener(move |t, _, w, cx| {
                                        t.edit_title(rename_key.clone(), narrow, p, w, cx)
                                    }))
                                    .on_mouse_down(
                                        gpui::MouseButton::Right,
                                        cx.listener(move |t, _, _, cx| {
                                            t.selected = actions_key.clone();
                                            t.popup = Some(Popup::Task);
                                            cx.notify()
                                        }),
                                    )
                            },
                        )
                        // Letters are only moved in text without joined
                        // glyphs; any other title keeps the plain layout.
                        .map(|d| {
                            if title.is_ascii() {
                                let spacing = if narrow { -0.45 } else { -0.5 };
                                d.child(ui::rows::letterspaced(&title, spacing))
                            } else {
                                d.child(title)
                            }
                        })
                        .into_any_element()
                },
            )
            .when(!narrow && !self.team().is_empty(), |d| {
                d.when_some(
                    self.team_shares()
                        .iter()
                        .find(|w| w.id.as_ref() == Some(&key.space)),
                    |d, ws| {
                        d.child(
                            text(sidebar::shared_name(ws).to_owned(), 12., 16., p.quiet)
                                .max_w(px(140.))
                                .truncate(),
                        )
                    },
                )
            })
            .when_some(
                task.filter(|t| !self.team().is_empty() && !t.owner.is_empty()),
                |d, t| {
                    d.child(ui::rows::avatar(
                        &t.owner,
                        p,
                        16.,
                        self.picture(&t.owner_picture),
                    ))
                    .when(!narrow, |d| {
                        d.child(
                            text(t.owner.clone(), 10., 15., p.quiet)
                                .max_w(px(96.))
                                .truncate(),
                        )
                    })
                },
            )
            .child(tabs)
            .when_some(
                self.work.offered_terminal().filter(|_| !narrow),
                |d, (session, name)| {
                    let waiting = self.board.space(&key.space).is_some_and(|s| s.asking);
                    let (label, color) = if waiting {
                        let color = if self.dark { 0xfdc700 } else { 0xf0b100 };
                        ("Claude Code is waiting for you in its terminal", color)
                    } else {
                        (name, if self.dark { 0x00d492 } else { 0x009966 })
                    };
                    d.child(
                        button("task-terminal", label, p, cx, move |t, _, _| {
                            t.visit(format!("/sessions/{session}"))
                        })
                        .w(px(29.))
                        .h(px(29.))
                        .flex_none()
                        .justify_center()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                        .hint(label, Side::Bottom, p)
                        .child(icon(ui::icons::TERMINAL, 14., color)),
                    )
                },
            )
            .when(split, |d| {
                d.child({
                    let page = format!("{}/workspaces/{}/tasks/{}", self.team(), key.space, key.id);
                    button("task-expand", "Open full task", p, cx, move |t, _, _| {
                        t.visit(page.clone())
                    })
                    .hint("Open full task", Side::Bottom, p)
                    .w(px(if narrow { 26. } else { 29. }))
                    .h(px(29.))
                    .flex_none()
                    .justify_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .child(icon(EXPAND, 14., p.quiet))
                })
            })
            .when(!self.panel, |d| {
                d.child({
                    button("panel", "Side panel", p, cx, |t, _, _| {
                        t.panel = true;
                    })
                    .hint(
                        shortcut_hint!("Open side panel  ", "\\", ""),
                        Side::Bottom,
                        p,
                    )
                    .w(px(if narrow { 26. } else { 29. }))
                    .h(px(29.))
                    .flex_none()
                    .border_1()
                    .rounded(px(8.))
                    .border_color(rgb(p.line))
                    .justify_center()
                    .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .child(icon(PANEL, 14., p.muted))
                })
            })
            .when(!self.team().is_empty(), |d| {
                let source = key.clone();
                d.child(
                    button(
                        "clone-task",
                        "Clone this task to your workspace",
                        p,
                        cx,
                        move |t, _, _| t.open_clone(source.clone()),
                    )
                    .hint("Clone this task to your workspace", Side::Left, p)
                    .size(px(29.))
                    .justify_center()
                    .child(icon(icons::FORK, 14., p.quiet)),
                )
            })
            .child(
                bar(p)
                    .id("status")
                    .debug_selector(|| "Change Task Status".to_string())
                    .when(!archived && self.team().is_empty(), |d| {
                        d.cursor_pointer()
                            .role(Role::Button)
                            .aria_label("Change Task Status")
                            .hint("Change Task Status", Side::Bottom, p)
                            .aria_value(status.to_owned())
                            .focus_visible(ui::rows::focus_ring)
                            .focusable()
                            .tab_stop(true)
                            .opener(
                                matches!(self.popup, Some(Popup::Status(..))),
                                cx.listener(Desktop::close_menu),
                            )
                            .on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
                                if e.keystroke.key == "f10" && e.keystroke.modifiers.shift {
                                    t.selected = status_key.clone();
                                    t.popup = Some(Popup::Task);
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.popup = Some(Popup::Status(anchor.get(), narrow));
                                cx.notify()
                            }))
                    })
                    .h(px(29.))
                    .gap(px(6.))
                    .px(px(10.))
                    .child(ui::rows::task_dot(
                        if status == "rejected" {
                            Tone::Blocked
                        } else {
                            task.map_or(Tone::Idle, Task::tone)
                        },
                        p,
                    ))
                    .when(!narrow, |d| {
                        d.child(ui::rows::tracked(
                            &status.to_uppercase(),
                            10.,
                            1.,
                            p.button,
                            FontWeight::BOLD,
                        ))
                    })
                    .when(self.team().is_empty(), |d| {
                        d.child(icon(
                            if matches!(self.popup, Some(Popup::Status(..))) {
                                r#"<path stroke-width="2" d="M19 15l-7-7-7 7"/>"#
                            } else {
                                r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#
                            },
                            10.,
                            p.muted,
                        ))
                    }),
            );
        // Index zero carries the task description. Keep it out of the scrolling
        // replies while preserving the feed indices used by reactions and pins.
        let notice = self.no_answer(&key, p, cx);
        let header = column()
            .flex_none()
            .child(header)
            .children(notice)
            .child(self.message(&key, 0, p, layout, false, pending, w, cx));
        let composer = if self.trajectory {
            div()
        } else if archived {
            text("Archived Workspace • Read Only", 11., 16.5, p.quiet)
                .text_center()
                .p(px(16.))
        } else if self.team().is_empty() {
            self.composer(field, p, layout, cx)
        } else {
            div()
        };
        let thread = self.threads.get_mut(&key).unwrap();
        if thread.chat.map.advance(&list_state, cx.reduce_motion()) {
            w.request_animation_frame();
        }
        let pos = thread.chat.map.position(&list_state);

        let wide = !narrow;
        let small = layout.small;
        let inset = layout.inset;
        let map = self
            .minimap(&key, pos, small, p, w, cx)
            .map(|d| d.mr(px(inset)));
        let blockers = if archived {
            None
        } else {
            self.task_blockers(&key, p, cx)
        };
        // Every bar above the conversation is as wide as the header's text.
        let blockers = blockers.map(|d| d.mx(px(pad)));
        let links = self.links_panel(&key, p, wide, pos.shown, w, cx);
        let (inline, overlay) = if wide { (None, links) } else { (links, None) };
        let inline = inline.map(|d| d.mx(px(pad)).mb(px(8.)));
        let plan = self
            .plan_panel(&key, p, w, cx)
            .map(|d| d.mx(px(pad)).mb(px(if inline.is_some() { 4. } else { 8. })));
        let thread = &mut self.threads.get_mut(&key).unwrap();
        let pin = thread.chat.pinned.as_ref().and_then(|id| {
            thread
                .messages
                .iter()
                .position(|m| &m.id == id && m.metadata["type"] == "a2ui")
        });
        let mut pinned = None;
        if let Some(i) = pin {
            let m = &thread.messages[i];
            if let Some(card) = &m.card {
                let k = key.clone();
                let id = m.id.clone();
                let view = thread.views.entry(usize::MAX).or_insert_with(|| {
                    View::new(
                        p,
                        std::rc::Rc::new(
                            cx.processor(move |t, a, w, cx| t.interact(&k, &id, a, w, cx)),
                        ),
                        cx,
                    )
                });
                view.palette = p;
                view.media = media_names(m);
                audio::attach(view, &key, m, cx);
                view.clock24 = cx
                    .try_global::<AccountClock>()
                    .copied()
                    .unwrap_or_else(|| AccountClock::new("browser"))
                    .0;
                let fold = format!("pinned:{}", m.id);
                let collapsed = thread.chat.collapsed.contains(&fold);
                // Folded it keeps the title and bar; open it takes up to 45%
                // of the window, and scrolls past that.
                let limit = if collapsed {
                    72.
                } else {
                    ui::scale::units(w.viewport_size().height) * 0.45
                };
                pinned = Some(
                    column()
                        .relative()
                        .mx(px(pad))
                        .child(
                            div()
                                .id("pinned-card")
                                .max_h(px(limit))
                                .when_else(
                                    collapsed,
                                    |d| d.overflow_hidden(),
                                    |d| d.overflow_y_scroll(),
                                )
                                .child(card.view(view, w, cx)),
                        )
                        .child(
                            row()
                                .absolute()
                                .top(px(6.))
                                .right(px(6.))
                                .gap(px(2.))
                                .rounded(px(6.))
                                .bg(rgb(p.stage).alpha(0.9))
                                .child(
                                    card_button(
                                        &key,
                                        i,
                                        &fold,
                                        false,
                                        if collapsed { "Expand" } else { "Collapse" },
                                        p,
                                        12.,
                                        cx,
                                    )
                                    .p(px(4.)),
                                )
                                .child(
                                    card_button(&key, i, &m.id, true, "Unpin", p, 12., cx)
                                        .p(px(4.)),
                                ),
                        ),
                );
            }
        }
        if self.trajectory {
            return column()
                .size_full()
                .child(header)
                .children(blockers)
                .children(pinned)
                .children(plan)
                .children(inline)
                .child(
                    self.trajectory_view(&key, p, narrow, cx)
                        .mx(px(inset))
                        .mb(px(if narrow { 25. } else { 16. })),
                );
        }
        let count = thread
            .messages
            .len()
            .saturating_sub(1 + thread.chat.hidden.len());
        let queued = self.queued(&key, p, cx);
        let visible = list_state.viewport_bounds();
        let before = list_state.logical_scroll_top();
        let scroll_key = key.clone();
        list_state.set_scroll_handler(cx.listener(move |d, _, _, _| {
            if let Some(t) = d.threads.get_mut(&scroll_key) {
                t.chat.map.cancel_jump()
            }
        }));

        let feed = list(
            list_state.clone(),
            cx.processor(move |this, index, w, cx| {
                if index == 0 {
                    let thread = &this.threads[&key];
                    return if !this.hide_tools
                        && let Some(start) = tools::view(thread, &key, 0, p, this.dark, cx)
                    {
                        div()
                            .px(px(layout.messages()))
                            .child(start)
                            .into_any_element()
                    } else {
                        div().h(px(0.)).into_any_element()
                    };
                }
                let thread = &this.threads[&key];
                if busy
                    && !w.is_a11y_active()
                    && index < thread.messages.len()
                    && !thread.chat.hidden.contains(&index)
                    && thread.messages[index].card.is_none()
                    && thread.messages[index].activity.is_none()
                {
                    let desktop = cx.entity();
                    let view = w.use_keyed_state(("reply-cache", index), cx, |_, cx| {
                        let height = std::rc::Rc::new(std::cell::Cell::new(None));
                        let measure = height.clone();
                        ReplyRow {
                            desktop: desktop.downgrade(),
                            key: key.clone(),
                            index,
                            layout,
                            map: pos.shown,
                            palette: p,
                            height,
                            _changes: cx.observe(&desktop, move |_, _, _| measure.set(None)),
                        }
                    });
                    let height = view.update(cx, |row, _| {
                        if row.layout != layout
                            || row.map != pos.shown
                            || row.key != key
                            || row.palette.stage != p.stage
                        {
                            row.height.set(None);
                            row.key = key.clone();
                            row.layout = layout;
                            row.map = pos.shown;
                        }
                        row.palette = p;
                        row.height.get()
                    });
                    return if let Some(h) = height {
                        view.cached(gpui::StyleRefinement::default().w_full().h(h))
                            .into_any_element()
                    } else {
                        view.into_any_element()
                    };
                }
                this.message(&key, index, p, layout, pos.shown, false, w, cx)
                    .into_any_element()
            }),
        )
        .flex_1()
        .min_h_0()
        .min_w_0();

        column()
            .size_full()
            .min_w_0()
            .child(header)
            .children(blockers)
            .children(pinned)
            .children(plan)
            .children(inline)
            .child(
                div()
                    .flex()
                    .on_children_prepainted(move |_, w, _| {
                        let after = list_state.logical_scroll_top();
                        if visible != list_state.viewport_bounds()
                            || before.item_ix != after.item_ix
                            || before.offset_in_item != after.offset_in_item
                            || pos.shown
                                != (list_state.viewport_bounds().size.height > px(0.)
                                    && list_state.max_offset_for_scrollbar().y > px(1.))
                        {
                            w.request_animation_frame();
                        }
                    })
                    .id("messages")
                    .role(Role::List)
                    .aria_label(format!("Messages, {count}"))
                    .min_h_0()
                    .flex_1()
                    .relative()
                    .child(feed)
                    .children(map)
                    .children(overlay),
            )
            .child(queued)
            .child(composer)
    }
    pub(crate) fn show_trajectory(&mut self, cx: &mut Context<Self>) {
        if self.trajectory {
            return;
        }
        self.trajectory = true;
        self.cancel_voice();
        self.finder_event("ui_trajectory_view", cx);
    }
    fn show_tools(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.hide_tools != shown {
            return;
        }
        self.hide_tools = !shown;
        for thread in self.threads.values() {
            thread.list.remeasure_items(0..thread.messages.len() + 1);
        }
        self.dispatch(Command::ShowTools(shown));
        self.finder_event("ui_tool_activity_visibility", cx);
    }
    fn message(
        &mut self,
        key: &Key,
        i: usize,
        p: Palette,
        layout: TaskLayout,
        has_map: bool,
        pending: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let clock = cx
            .try_global::<AccountClock>()
            .copied()
            .unwrap_or_else(|| AccountClock::new("browser"));
        let readonly =
            !self.connection.team_id.is_empty() || self.board.archived.contains(&key.space);
        // Reply eligibility scans the task list. Only the working indicator
        // and the latest message's reaction control need it.
        let thread = self.threads.get_mut(key).unwrap();
        if thread.chat.hidden.contains(&i) {
            return div().h(px(0.));
        }
        if thread.views.len() >= 96 {
            thread.views.retain(|index, _| {
                index.abs_diff(i) < 32
                    || *index == usize::MAX
                    || thread
                        .messages
                        .get(*index)
                        .is_some_and(|m| m.card.is_some())
            });
        }
        let narrow = layout.narrow;
        let mut body = column()
            .group("reply")
            .px(px(if i == 0 {
                layout.header()
            } else {
                layout.messages()
            }))
            .when(narrow && has_map, |d| d.pr(px(4.)))
            .w_full();
        let Some(m) = thread.messages.get(i) else {
            return body.child(self.working_block(key, layout, p, w, cx));
        };
        #[cfg(test)]
        if i > 0 {
            REPLY_DRAWS.set(REPLY_DRAWS.get() + 1);
        }
        let activity = if i > 0 && !self.hide_tools {
            tools::view(thread, key, i, p, self.dark, cx)
        } else {
            None
        };
        if i == 0
            && m.files.is_empty()
            && m.note.is_none()
            && m.text.is_empty()
            && m.metadata["transitions"]
                .as_array()
                .is_none_or(Vec::is_empty)
            && (thread.chat.plan.is_some() || !thread.chat.links.is_empty())
        {
            return div();
        }
        let space = self.board.space(&key.space);
        if m.metadata["type"] == "agent_handoff" {
            let line = crate::conversation::handoff(space, &self.registry, m);
            let rule = || fill().h(px(1.)).bg(rgb(p.line));
            return body.child(
                row()
                    .my(px(10.))
                    .gap(px(12.))
                    .child(rule())
                    .child(
                        text(line, 10., 15., p.quiet)
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(rule()),
            );
        }
        let other = !m.user_id.is_empty()
            && !self.connection.user.is_empty()
            && m.user_id != self.connection.user;
        let person = other.then(|| {
            if self.connection.team_id.is_empty() {
                self.connection
                    .people
                    .get(&m.user_id)
                    .map(|(name, url)| (name.as_str(), url.as_str()))
            } else {
                self.connection
                    .team_tasks
                    .iter()
                    .find(|t| &t.key == key && t.owner_id == m.user_id)
                    .map(|t| (t.owner.as_str(), t.owner_picture.as_str()))
            }
            .unwrap_or(("Member", ""))
        });
        let sender = if i == 0 {
            "Task".into()
        } else if let Some((name, _)) = person {
            name.to_owned()
        } else if m.mine {
            "You".into()
        } else if m.metadata["type"] == "draft" {
            format!(
                "{} · writing…",
                crate::conversation::working(&self.board, key, &self.registry, &thread.messages)
            )
        } else {
            crate::conversation::writer(space, &self.registry, m)
        };
        let label = if m.metadata["type"] == "permission_request" {
            format!(
                "Permission request, {}",
                m.metadata["status"].as_str().unwrap_or_default()
            )
        } else {
            format!("{sender}, {}", m.text)
        };
        body = body.child(
            div()
                .id(("message-content", i))
                .absolute()
                .role(if i == 0 {
                    Role::Article
                } else {
                    Role::ListItem
                })
                .aria_label(label),
        );
        let mut tools = None;
        let mut block = column().relative().text_size(px(13.)).line_height(px(20.));
        if i > 0 {
            if m.mine {
                block = block
                    .max_w(gpui::relative(if narrow { 0.90 } else { 0.80 }))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(16.))
                    .rounded_br(px(6.))
                    .bg(rgb(if self.dark { 0x1e1e21 } else { 0xf3f4f6 }));
            }
            let who = sender;
            let label = if let Some(created) = m.created {
                let age = message_age(
                    created.with_timezone(&chrono::Local).fixed_offset(),
                    chrono::Local::now().fixed_offset(),
                    clock,
                );
                format!("{who} · {age}")
            } else {
                who.to_owned()
            };
            block = block.child(
                row()
                    .gap(px(6.))
                    .mb(px(5.))
                    .when_some(person, |d, (name, url)| {
                        d.child(ui::rows::avatar(
                            name,
                            p,
                            14.,
                            self.connection.picture(&self.profile, url),
                        ))
                    })
                    .when(!m.mine, |d| {
                        d.child(
                            div()
                                .id(("agent-icon", i))
                                .tooltip(ui::tooltip::title("Agent"))
                                .child(icon(ui::icons::AGENT, 12., p.quiet)),
                        )
                    })
                    .child(
                        text(label, 9., 14., p.quiet)
                            .font_weight(FontWeight::SEMIBOLD)
                            .id(("sent", i))
                            .when_some(m.created, |d, at| {
                                d.tooltip(ui::tooltip::title(
                                    at.with_timezone(&chrono::Local).to_rfc2822(),
                                ))
                            }),
                    )
                    .when_some(
                        thread.chat.worked.get(&i).filter(|_| !narrow),
                        |d, seconds| {
                            d.child(
                                text(
                                    format!("· worked for {}", busy_time(*seconds)),
                                    9.,
                                    14.,
                                    p.muted,
                                )
                                .font_weight(FontWeight::SEMIBOLD)
                                .id(("worked", i))
                                .tooltip(ui::tooltip::title("Time since the message this answers")),
                            )
                        },
                    )
                    // A progress card folds to its top: the title and bar.
                    .when(
                        m.metadata["type"] == "a2ui" && !thread.raw.contains(&m.id),
                        |d| {
                            let folded = thread.chat.collapsed.contains(&m.id);
                            let label = if folded { "Expand" } else { "Collapse" };
                            d.child(card_button(key, i, &m.id, false, label, p, 12., cx))
                        },
                    ),
            );
        }
        if i == 0
            && let Some((name, url)) = person
        {
            block = block.child(
                row()
                    .gap(px(6.))
                    .child(ui::rows::avatar(
                        name,
                        p,
                        14.,
                        self.connection.picture(&self.profile, url),
                    ))
                    .child(text(format!("Created by {name}"), 10., 15., p.quiet)),
            );
        }
        let raw = thread.raw.contains(&m.id);
        let target = key.clone();
        let message_id = m.id.clone();
        let mode = button(
            format!("mode-{i}"),
            "Toggle Markdown",
            p,
            cx,
            move |t, _, _| {
                if let Some(thread) = t.threads.get_mut(&target) {
                    if !thread.raw.remove(&message_id) {
                        thread.raw.insert(message_id.clone());
                    }
                    thread.list.remeasure_items(i..i + 1);
                }
            },
        )
        .child(
            text(if raw { "TXT" } else { "MD" }, 9., 14., p.button).font_weight(FontWeight::BOLD),
        );
        if thread.chat.toolbar_focus.len() > 128 {
            thread.chat.toolbar_focus.retain(|_, f| f.is_rendered(w));
        }
        let toolbar = thread
            .chat
            .toolbar_focus
            .entry(m.id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let keep = layout.small
            || toolbar.contains_focused(w, cx)
            || (matches!(self.popup, Some(Popup::React(_)))
                && thread.chat.reaction_for.as_ref() == Some(&m.id));
        let actions = || {
            row()
                .id(("message-tools", i))
                .track_focus(&toolbar)
                .tab_stop(false)
                .when(!keep, |d| {
                    d.opacity(0.).group_hover("reply", |d| d.opacity(1.))
                })
        };
        let view = thread.views.entry(i).or_insert_with(|| {
            let target = key.clone();
            let id = m.id.clone();
            let desktop = cx.weak_entity();
            View::new(
                p,
                std::rc::Rc::new(move |action, w, cx| {
                    let _ = desktop.update(cx, |t, cx| t.interact(&target, &id, action, w, cx));
                }),
                cx,
            )
        });
        view.palette = p;
        view.conversation = true;
        view.palette.ink = if self.dark { 0xe4e4e7 } else { 0x1e2939 };
        // Text selected in an agent's message gets Quote and Copy.
        view.tools = !m.mine && m.metadata["type"] != "permission_request";
        // Asked only of the message with the toolbar: it scans the task list.
        view.quote = thread
            .editor
            .clone()
            .filter(|_| view.offering() && !readonly && self.board.replies(key, false).can_send)
            .map(|editor| {
                let desktop = cx.weak_entity();
                let quote: content::Quote = std::rc::Rc::new(move |text, w, cx| {
                    let eol = if cfg!(windows) { "\r\n" } else { "\n" };
                    editor.update(cx, |editor, cx| {
                        use gpui::EntityInputHandler;
                        let draft = editor.value();
                        let quoted = content::quote_text(&text, eol);
                        let added = content::appended_quote(draft, quoted, eol);
                        let end = draft.encode_utf16().count();
                        editor.replace_text_in_range(Some(end..end), &added, w, cx);
                        w.focus(&editor.focus_handle(cx), cx);
                    });
                    let _ = desktop.update(cx, |t, cx| t.finder_event("ui_selection_quote", cx));
                });
                quote
            });
        let desktop = cx.weak_entity();
        view.copied = Some(std::rc::Rc::new(move |cx| {
            let _ = desktop.update(cx, |t, cx| t.finder_event("ui_selection_copy", cx));
        }));
        let mut task_box = None;
        let folded = i == 0 && (thread.body_folded || (m.text.is_empty() && m.note.is_none()));
        if i == 0 && !folded {
            let copy = ui::copy::button("copy", "Copy raw text", m.text.clone(), p)
                .ink(p.muted)
                .size(px(18.));
            let target = key.clone();
            let toggle = button("fold-body", "Collapse details", p, cx, move |this, _, _| {
                if let Some(t) = this.threads.get_mut(&target) {
                    t.body_folded = true;
                }
            })
            .aria_expanded(true)
            .child(icon(
                r#"<path stroke-width="2" d="M5 15l7-7 7 7"/>"#,
                12.,
                p.muted,
            ));
            block = block.child(
                row()
                    .h(px(21.))
                    .gap(px(6.))
                    .justify_end()
                    .mb(px(6.))
                    .border_b_1()
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .child(mode)
                    .child(copy)
                    .child(toggle),
            );
            task_box = Some(
                block
                    .p(px(12.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .bg(rgb(if self.dark {
                        if w.viewport_size().width < px(1024.) {
                            0x121214
                        } else {
                            0x1d1d20
                        }
                    } else {
                        0xfcfcfd
                    })),
            );
            block = column().text_size(px(13.)).line_height(px(20.));
        } else if i != 0 {
            let copy = m.text.clone();
            let quote = copy
                .lines()
                .map(|l| format!("> {l}"))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n\n";
            let editor = thread.editor.clone();
            let k = key.clone();
            let mid = m.id.clone();
            let reaction_key = key.clone();
            let reaction_id = m.id.clone();
            tools=Some(actions().h(px(36.)).gap(px(8.))
                    .when(layout.split && layout.small, |d| d.h(px(24.)).mb(px(20.)).gap(px(4.)))
                    .when(
                        thread.chat.latest == Some(i)
                            && self.connection.team_id.is_empty()
                            && self.board.replies(key, false).can_send,
                        |d| {
                            d.child(
                                emoji_trigger(format!("react-{i}"), "React", p, cx, move|t, at| {
                                    if let Some(thread)=t.threads.get_mut(&reaction_key){thread.chat.reaction_for=Some(reaction_id.clone());}
                                    t.popup = Some(Popup::React(at))
                                })
                                .opener(matches!(self.popup, Some(Popup::React(_))), cx.listener(Desktop::close_menu)).tooltip(ui::tooltip::title("React")).child(icon(SMILE,10.,p.quiet)),
                            )
                        },
                    )
                    .child(mode)
                    .child(
                        ui::copy::button(format!("copy-{i}"), "Copy raw text", copy, p).size(px(18.)),
                    )
                    .when(m.metadata["type"] == "a2ui", |d| {
                        let pinned = thread.chat.pinned.as_ref() == Some(&m.id);
                        let label = if pinned { "Unpin" } else { "Pin" };
                        d.child(card_button(key, i, &m.id, true, label, p, 10., cx))
                    })
                    .when(!readonly, |d| {
                        d.child(
                            button(
                                format!("quote-{i}"),
                                "Quote in reply",
                                p,
                                cx,
                                move |_, w, cx| {
                                    use gpui::EntityInputHandler;
                                    if let Some(e) = &editor {
                                        e.update(cx, |v, cx| {
                                            v.replace_text_in_range(None, &quote, w, cx);
                                            w.focus(&v.focus_handle(cx), cx);
                                        })
                                    }
                                },
                            )
                            .tooltip(ui::tooltip::title("Quote in reply")).child(icon(r#"<g stroke="none" fill="black"><path d="M4.583 17.321C3.553 16.227 3 15 3 13.011c0-3.5 2.457-6.637 6.03-8.188l.893 1.378c-3.335 1.804-3.987 4.145-4.247 5.621.537-.278 1.24-.375 1.929-.311 1.804.167 3.226 1.648 3.226 3.489a3.5 3.5 0 01-3.5 3.5c-1.073 0-2.099-.49-2.748-1.179zm10 0C13.553 16.227 13 15 13 13.011c0-3.5 2.457-6.637 6.03-8.188l.893 1.378c-3.335 1.804-3.987 4.145-4.247 5.621.537-.278 1.24-.375 1.929-.311 1.804.167 3.226 1.648 3.226 3.489a3.5 3.5 0 01-3.5 3.5c-1.073 0-2.099-.49-2.748-1.179z"/></g>"#,12.,p.quiet)),
                        )
                        .child(
                            button(
                                format!("fork-{i}"),
                                "Fork into a new task from here",
                                p,
                                cx,
                                move |t, _, _| {
                                    t.dispatch(Command::Change(
                                        k.clone(),
                                        Change::Fork(mid.clone()),
                                    ))
                                },
                            )
                            .tooltip(ui::tooltip::title("Fork into a new task from here")).child(icon(ui::icons::FORK,12.,p.quiet)),
                        )
                    }),
            );
            if m.waiting {
                let working = thread.chat.queue.working;
                let allowed = self.connection.team_id.is_empty()
                    && self.board.space(&key.space).is_some()
                    && self.board.task(key).is_some_and(|t| !t.human);
                let k = key.clone();
                let mid = m.id.clone();
                let mut notice = row()
                    .gap(px(8.))
                    .mt(px(12.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(p.rail))
                    .justify_end()
                    .child(text(
                        if working {
                            "Not delivered · send it when the agent finishes"
                        } else {
                            "Not delivered"
                        },
                        10.,
                        15.,
                        p.quiet,
                    ));
                if allowed {
                    notice = notice.child(ui::forms::Action::Primary.render(
                        format!("deliver-{i}"),
                        "Send",
                        p,
                        working || thread.delivering,
                        cx.listener(move |t, _, _, cx| {
                            let Some(thread) = t.threads.get_mut(&k) else {
                                return;
                            };
                            if thread.delivering || thread.chat.queue.working || t.demo {
                                return;
                            }
                            thread.delivering = true;
                            let mid_copy = mid.clone();
                            let (request, done, id) = (k.clone(), k.clone(), mid.clone());
                            boards::run(
                                t.profile.clone(),
                                cx,
                                move |api| async move {
                                    actions::submit(&api, &request, Change::Deliver(id)).await
                                },
                                move |t, result, _| {
                                    if let Some(thread) = t.threads.get_mut(&done) {
                                        thread.delivering = false;
                                        if result.is_ok()
                                            && let Some(m) = thread
                                                .messages
                                                .iter_mut()
                                                .find(|m| m.id == mid_copy)
                                        {
                                            m.waiting = false;
                                        }
                                    }
                                    if let Err(e) = result {
                                        t.toast = Some(e.to_string())
                                    }
                                },
                            );
                            cx.notify()
                        }),
                    ));
                }
                block = block.child(notice)
            }
        }
        if folded {
            if !m.text.is_empty() || m.note.is_some() {
                let target = key.clone();
                let summary = if m.text.is_empty() {
                    "Self-learning loop".to_owned()
                } else {
                    m.text
                        .split_whitespace()
                        .take(256)
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                block = block.child(
                    button("fold-body", "Expand task", p, cx, move |this, _, _| {
                        if let Some(t) = this.threads.get_mut(&target) {
                            t.body_folded = false;
                        }
                    })
                    .aria_expanded(false)
                    .py(px(4.))
                    .child(
                        text(
                            summary,
                            11.,
                            16.5,
                            if self.dark { 0x71717b } else { 0x6a7282 },
                        )
                        .font_weight(FontWeight::MEDIUM)
                        .min_w_0()
                        .truncate(),
                    ),
                );
            }
        } else if matches!(
            m.activity,
            Some(content::activity::Activity::Permission { .. })
        ) {
            block = block.child(approval::card(
                m,
                key,
                i,
                thread.chat.reviewed.get(&m.id).copied(),
                readonly,
                narrow,
                p,
                cx,
            ));
        } else if raw {
            block = block.child(view.plain("body", &m.text, view.palette.ink))
        } else if crate::questions::expired(m) {
            block = block.child(text(
                "The agent stopped waiting for this answer. It has to ask again.",
                11.,
                16.5,
                p.quiet,
            ));
        } else if m.document.is_some() || m.activity.is_some() || m.card.is_some() {
            block = if let Some(activity) = &m.activity {
                block.child(activity.view_with_preview(view, None, readonly))
            } else if let Some(card) = &m.card {
                view.media = media_names(m);
                audio::attach(view, key, m, cx);
                view.clock24 = cx
                    .try_global::<AccountClock>()
                    .copied()
                    .unwrap_or_else(|| AccountClock::new("browser"))
                    .0;
                // A reply's words stay above its card unless the card says them.
                let said = m.metadata["type"] != "a2ui"
                    || thread.chat.collapsed.contains(&m.id)
                    || m.surface.as_ref().is_none_or(|s| s.shows(&m.text));
                if let Some(doc) = m.document.as_ref().filter(|_| !said) {
                    block = block.child(doc.view(view).mb(px(12.)));
                }
                block.child(
                    div()
                        .when(thread.chat.collapsed.contains(&m.id), |d| {
                            d.max_h(px(92.)).overflow_hidden()
                        })
                        .child(card.view(view, w, cx)),
                )
            } else if let Some(doc) = &m.document {
                let files = m
                    .files
                    .iter()
                    .map(|f| {
                        (
                            f.filename.clone(),
                            f.url.clone(),
                            inline_image::Source::Task(key.clone(), f.id.clone()),
                        )
                    })
                    .collect();
                inline_image::install(view, cx, files);
                block.child(doc.view(view))
            } else {
                block
            };
        } else {
            block = block.child(view.plain("body", &m.text, p.ink))
        }
        if !raw && let Some(outcome) = crate::questions::outcome(&m.metadata) {
            let rows = crate::questions::answer_rows(&m.metadata);
            let show_outcome = rows.is_empty() || m.metadata["status"] != "accept";
            for (label, value) in rows {
                let marker = row()
                    .size(px(15.))
                    .mt(px(1.5))
                    .rounded_full()
                    .justify_center()
                    .flex_none();
                let marker = if value.is_some() {
                    marker.bg(rgb(p.accent)).child(icon(
                        r#"<path stroke-width="2.75" d="M5 12.5l4.5 4.5L19 7.5"/>"#,
                        10.,
                        p.stage,
                    ))
                } else {
                    marker.border_2().border_dashed().border_color(rgb(p.muted))
                };
                block = block.child(
                    row()
                        .items_start()
                        .gap(px(10.))
                        .mt(px(12.))
                        .child(marker)
                        .child(
                            column()
                                .min_w_0()
                                .flex_1()
                                .child(text(label, 11., 18., p.quiet))
                                .child(match value {
                                    Some(value) => {
                                        text(value, 12., 18., p.ink).font_weight(FontWeight::MEDIUM)
                                    }
                                    None => text("No answer", 12., 18., p.muted).italic(),
                                }),
                        ),
                );
            }
            if show_outcome {
                block = block.child(text(outcome, 11., 18., p.quiet).mt(px(8.)));
            }
        }
        if !raw && m.metadata["status"] == "pending" && !readonly {
            if crate::questions::expired(m) {
                let k = key.clone();
                let req = m.request.clone();
                block = block.child(
                    answer(format!("dismiss-{i}"), "Dismiss", p, cx, move |t, _, _| {
                        t.dispatch(Command::Change(
                            k.clone(),
                            Change::Elicit(req.clone(), "cancel".into(), None),
                        ))
                    })
                    .p(px(6.))
                    .child("Dismiss"),
                );
            } else if m.metadata["type"] == "elicitation_request" && m.metadata["mode"] != "a2ui" {
                let mut buttons = row()
                    .flex_wrap()
                    .gap(px(8.))
                    .justify_end()
                    .mt(px(12.))
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(rgb(p.line));
                if let Some(link) = m.metadata["url"].as_str().filter(|u| web_link(u)) {
                    let url = link.to_owned();
                    block = block.child(
                        button(format!("url-{i}"), "Open link", p, cx, move |_, _, cx| {
                            cx.open_url(&url)
                        })
                        .child(link.to_owned()),
                    )
                }
                let actions = if m.metadata["mode"] == "form" {
                    [("Decline", "decline"), ("Submit", "accept")]
                } else {
                    [("Cancel", "cancel"), ("I'm Done", "accept")]
                };
                for (label, action) in actions {
                    let primary = action == "accept";
                    let k = key.clone();
                    let id = m.id.clone();
                    buttons = buttons.child(
                        answer(format!("{action}-{i}"), label, p, cx, move |t, _, cx| {
                            let Some(m) = t
                                .threads
                                .get(&k)
                                .and_then(|v| v.messages.iter().find(|m| m.id == id))
                            else {
                                return;
                            };
                            if m.metadata["status"] != "pending" || crate::questions::expired(m) {
                                cx.notify();
                                return;
                            }
                            let values = if action == "accept" && m.metadata["mode"] == "form" {
                                let Some(surface) = &m.surface else { return };
                                match crate::questions::answer(&m.metadata, &surface.model) {
                                    Ok(v) => Some(v),
                                    Err(e) => {
                                        t.toast = Some(e);
                                        return;
                                    }
                                }
                            } else {
                                None
                            };
                            let req = m.request.clone();
                            t.dispatch(Command::Change(
                                k.clone(),
                                Change::Elicit(req, action.into(), values),
                            ))
                        })
                        .px(px(10.))
                        .py(px(4.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(rgb(if primary { p.accent } else { p.line }))
                        .bg(rgb(if primary { p.accent } else { p.stage }))
                        .child(ui::rows::tracked(
                            &label.to_uppercase(),
                            10.,
                            1.,
                            if primary { p.stage } else { p.ink },
                            FontWeight::BOLD,
                        )),
                    )
                }
                block = block.child(buttons)
            }
        }
        if !raw
            && m.metadata["type"] == "elicitation_request"
            && m.metadata["status"] == "pending"
            && (m.metadata["mode"] != "a2ui" || crate::questions::expired(m))
        {
            let heading = row().gap(px(8.)).px(px(12.)).py(px(8.)).border_b_1().border_color(rgb(p.line))
                .bg(rgb(if self.dark {0x252528} else {0xf9fafb}))
                .child(icon(r#"<g stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M8 9c1-4 8-4 8 0 0 3-4 2-4 5m0 3h.01"/></g>"#,14.,0x2b7fff))
                .child(text("Input Requested",10.,15.,p.ink).font_weight(FontWeight::SEMIBOLD))
                .child(fill()).when(!narrow,|d|d.child(text(m.request.clone(),9.,14.,p.muted).truncate()));
            let panel = column()
                .mt(px(16.))
                .border_1()
                .border_color(rgb(p.line))
                .rounded(px(4.))
                .bg(rgb(p.stage))
                .child(heading)
                .child(block.p(px(12.)));
            block = column();
            if m.metadata["mode"] == "form" && !crate::questions::expired(m) {
                block = block.child(view.plain("body", &m.text, p.ink));
            }
            block = block.child(panel);
        }
        if let Some(details) = task_box {
            if let Some(note) = &m.note {
                let title = if m.metadata["sent"] == true {
                    "SELF-LEARNING LOOP"
                } else {
                    "SELF-LEARNING LOOP · NOT SENT YET"
                };
                let section = column()
                    .mt(px(12.))
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(
                        ui::rows::tracked(title, 9., 0.45, p.muted, FontWeight::SEMIBOLD)
                            .mb(px(4.)),
                    );
                block = block.child(if raw {
                    section.child(
                        thread.views[&i]
                            .plain(
                                "note",
                                m.metadata["agentNote"].as_str().unwrap_or_default(),
                                p.quiet,
                            )
                            .text_size(px(13.))
                            .line_height(px(21.)),
                    )
                } else {
                    let mut view = thread.views[&i].clone();
                    view.palette.ink = p.quiet;
                    section.child(note.view(&view))
                });
            }
            block = details.child(
                block
                    .id("task-description")
                    .max_h(w.viewport_size().height * 0.30)
                    .overflow_y_scroll(),
            );
        }
        #[cfg(test)]
        let block = block.debug_selector(move || format!("message-{i}"));
        // Only the human reply aligns right. Activity belongs to the conversation column.
        let mut reply = column()
            .when(i > 0 && m.mine, |d| d.items_end())
            .child(block.id(("message", i)));
        if let Some(badges) = thread.chat.badges.get(&i) {
            let group = row()
                .h(px(24.))
                .gap(px(6.))
                .px(px(10.))
                .rounded_full()
                .shadow_sm()
                .bg(rgb(if self.dark { 0x3f3f46 } else { 0xe5e7eb }))
                .children(badges.iter().map(|badge| {
                    let label = badge.label();
                    row()
                        .id(format!("reaction-{i}-{}", badge.emoji))
                        .role(Role::Image)
                        .aria_label(label.clone())
                        .hint(label, Side::Top, p)
                        .gap(px(2.))
                        .child(reaction_glyph(&badge.emoji, 12., cx))
                        .when(badge.count > 1, |d| {
                            d.child(
                                text(badge.count.to_string(), 9., 9., p.quiet)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                        })
                }));
            reply = reply.child(
                row()
                    .justify_end()
                    .mt(px(if m.mine { -8. } else { -4. }))
                    .when(m.mine, |d| d.mr(px(8.)))
                    .child(group),
            );
        }
        if !m.files.is_empty() {
            let mut chips =
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.))
                    .mt(px(if i == 0 { 32. } else { 8. }));
            for file in &m.files {
                let id = file.id.clone();
                let target = file.clone();
                let key = key.clone();
                chips = chips.child(
                    button(
                        format!("file-{i}-{id}"),
                        file.filename.clone(),
                        p,
                        cx,
                        move |t, _, cx| t.file(key.clone(), target.clone(), cx),
                    )
                    .tooltip(ui::tooltip::title(file.filename.clone()))
                    .h(px(42.))
                    .max_w_full()
                    .px(px(16.))
                    .gap(px(12.))
                    .shadow(ui::theme::shadow_sm())
                    .bg(rgb(match (self.dark, narrow) {
                        (true, true) => p.stage,
                        (true, false) => 0x202023,
                        (false, _) => p.hover,
                    }))
                    .border_1()
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .rounded(px(12.))
                    .child(row().flex_none().size(px(24.)).justify_center().child(icon(
                        FILE,
                        16.,
                        theme::LIGHT.quiet,
                    )))
                    .child({
                        let label = file.filename.to_uppercase();
                        if label.is_ascii() && label.len() <= 24 {
                            ui::rows::tracked(&label, 10., 0.5, p.quiet, FontWeight::BOLD)
                                .overflow_hidden()
                        } else {
                            text(label, 10., 15., p.quiet)
                                .font_weight(FontWeight::BOLD)
                                .min_w_0()
                                .truncate()
                        }
                    }),
                )
            }
            reply = reply.child(chips)
        }
        if m.metadata["type"] == "draft" {
            tools = None;
        }
        let wait = if self.connection.team_id.is_empty()
            && i > 0
            && self
                .board
                .task(key)
                .is_some_and(|t| !t.human && matches!(t.status.as_str(), "ongoing" | "blocked"))
        {
            delivery_delay(m, chrono::Utc::now().timestamp_millis())
        } else {
            None
        };
        if let Some(ms) = wait.filter(|ms| *ms > 0)
            && thread.chat.delayed_labels.insert(m.id.clone())
        {
            let k = key.clone();
            let mid = m.id.clone();
            cx.spawn(async move |d, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(ms))
                    .await;
                let _ = d.update(cx, |d, cx| {
                    if let Some(t) = d.threads.get_mut(&k) {
                        t.chat.delayed_labels.remove(&mid);
                        if t.messages
                            .get(i)
                            .is_some_and(|v| v.id == mid && v.metadata["waitsForAgent"] == true)
                        {
                            t.list.remeasure_items(i..i + 1);
                            cx.notify()
                        }
                    }
                });
            })
            .detach();
        }
        let reply = reply
            .when(i == 0, |d| d.child(timeline(m, p, narrow, pending, clock)))
            .children(tools.map(|items| {
                row()
                    .relative()
                    .child(items)
                    .when(wait == Some(0) && !keep, |d| {
                        d.child(
                            text("Not with the agent yet", 10., 15., p.quiet)
                                .absolute()
                                .right_0()
                                .group_hover("reply", |s| s.opacity(0.)),
                        )
                    })
            }));
        body.child(reply).children(activity)
    }
    fn waiting_agent(
        &self,
        key: &Key,
        agent: &str,
        name: &str,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let state = self.threads[key]
            .starting_agent
            .as_ref()
            .filter(|(a, _)| a == agent);
        let label = match state {
            Some((_, None)) => format!("Starting {name}…"),
            Some((_, Some(reason))) => reason.clone(),
            None => format!("Waiting for {name}, which isn't running here."),
        };
        let mut notice = row()
            .gap(px(8.))
            .min_h(px(48.))
            .px(px(12.))
            .bg(rgb(p.hover))
            .child(ui::agent_logo(
                &format!("{agent} {name}"),
                14.,
                p,
                false,
                false,
                p.hover,
            ))
            .child(text(label, 11., 17., p.button).min_w_0().flex_1());
        if !matches!(state, Some((_, None))) {
            let label = if state.is_some() {
                "Try again".to_string()
            } else {
                format!("Start {name}")
            };
            let k = key.clone();
            let agent = agent.to_owned();
            notice = notice.child(
                answer(
                    "start-chosen-agent",
                    label.clone(),
                    p,
                    cx,
                    move |t, _, cx| {
                        let Some(thread) = t.threads.get_mut(&k) else {
                            return;
                        };
                        let key = k.clone();
                        let agent = agent.clone();
                        let space = key.space.clone();
                        let target = agent.clone();
                        thread.starting_agent = Some((agent.clone(), None));
                        boards::run(
                            t.profile.clone(),
                            cx,
                            move |api| async move {
                                crate::worker::start_agent(&api, &space, &target).await
                            },
                            move |t, result, _| {
                                if let Err(err) = result
                                    && let Some(thread) = t.threads.get_mut(&key)
                                    && thread
                                        .starting_agent
                                        .as_ref()
                                        .is_some_and(|(a, _)| a == &agent)
                                {
                                    let reason = match err {
                                        client::api::Error::Invalid(reason) => reason.into(),
                                        other => other.to_string(),
                                    };
                                    thread.starting_agent = Some((agent, Some(reason)));
                                }
                            },
                        )
                    },
                )
                .child(text(label, 11., 17., p.ink)),
            );
        }
        notice
    }
    fn composer(
        &self,
        field: Entity<Editor>,
        p: Palette,
        layout: TaskLayout,
        cx: &Context<Self>,
    ) -> Div {
        let narrow = layout.small;

        let key = Key::from_path(&self.path).unwrap();
        let task = self.board.task(&key);
        let staged = self.threads.get(&key).and_then(|t| t.staged.as_ref());
        let agent = staged
            .map(|p| p.agent.as_str())
            .or_else(|| task.map(|t| t.chosen.as_str()))
            .unwrap_or_default();
        let name = self
            .board
            .space(&key.space)
            .and_then(|s| s.current(agent))
            .map(|a| a.name.as_str())
            .or_else(|| {
                self.registry
                    .iter()
                    .find(|a| a.0 == agent)
                    .map(|a| a.1.as_str())
            })
            .unwrap_or(if agent.is_empty() { "Agent" } else { agent });
        let live = self.board.space(&key.space).and_then(|s| s.current(agent));
        let pending = self.threads.get(&key).and_then(|t| t.pending_pick.as_ref());
        let waiting = live.and_then(|a| pending.and_then(|pending| pending.shown(a)));
        let sending = pending.is_some_and(|p| p.sending);
        let selection = staged
            .cloned()
            .or_else(|| waiting.clone())
            .or_else(|| live.map(crate::agent_picker::reported))
            .unwrap_or_default();
        let chip_label = if let Some(a) = live {
            crate::agent_picker::title(a, &selection, staged.is_some())
        } else if staged.is_some() {
            if selection.model.is_empty() {
                "Default".to_string()
            } else {
                selection.model.clone()
            }
        } else {
            name.to_string()
        };
        let yolo = task.is_some_and(|t| t.yolo);
        let paused = task.is_some_and(|t| t.status == "paused");
        let human = task.is_some_and(|t| t.human);
        let replies = self.board.replies(&key, staged.is_some());
        let field_files_empty = field.read(cx).attachments.is_empty();
        let missing = staged.is_none()
            && task.is_some_and(|t| {
                !t.human && matches!(t.status.as_str(), "notstarted" | "ongoing" | "blocked")
            })
            && !agent.is_empty()
            && self
                .board
                .space(&key.space)
                .is_some_and(|s| s.current(agent).is_none());
        let start_key = key.clone();
        let working = self.threads[&key].chat.queue.working;
        let empty = field.read(cx).value().is_empty();
        let chip = if self.dark { 0x323236 } else { 0xf3f4f6 };
        let ink = if yolo { 0xffffff } else { p.muted };
        let attach = button("attach", "Attach files", p, cx, |t, _, cx| t.attach(cx))
            .tooltip(ui::tooltip::title("Attach files"))
            .size(px(24.))
            .justify_center()
            .child(icon(CLIP, 14., p.quiet));
        #[cfg(feature = "voice")]
        let mic = self.microphone(&field, &key.space, false, narrow, replies.read_only, p, cx);
        #[cfg(feature = "voice")]
        let voice_status = self.voice_status(&field, &key.space, p, cx);
        let smile = SMILE;
        let emoji = emoji_trigger("emoji", "Emoji", p, cx, |t, at| {
            t.popup = Some(Popup::Emoji(at))
        })
        .opener(
            matches!(self.popup, Some(Popup::Emoji(_))),
            cx.listener(Desktop::close_menu),
        )
        .hint("Emoji", Side::Top, p)
        .size(px(24.))
        .justify_center()
        .child(icon(smile, 14., p.quiet));
        let hint = if yolo {
            "YOLO Active: Agent will execute all commands without approval"
        } else {
            "YOLO Mode: Skip approval for sensitive commands"
        };
        let usage = self.threads[&key].chat.usage.as_ref();
        let held = self.threads[&key].chat.held_machine.as_ref();
        let approval = button("yolo", hint, p, cx, move |t, _, _| {
            if t.demo {
                if let Some(row) = t.board.tasks.iter_mut().find(|v| v.key == key) {
                    row.yolo = !yolo
                }
            } else {
                t.dispatch(Command::Yolo(key.clone(), !yolo))
            }
        })
        .hint(hint, Side::Top, p)
        .border_1()
        .border_color(gpui::transparent_black())
        .h(px(24.))
        .rounded(px(4.))
        .px(px(8.))
        .gap(px(4.))
        .bg(rgb(if yolo { 0x4b5563 } else { chip }))
        .aria_toggled(if yolo {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .child(icon(icons::FLAME, 12., ink))
        .child(text("YOLO", 9., 14., ink).font_weight(FontWeight::BOLD));
        let avatar = ui::agent_logo(
            &format!("{} {name}", live.map_or(agent, |a| a.id.as_str())),
            14.,
            p,
            false,
            false,
            chip,
        );
        let tip = format!("{name} · {chip_label}");
        let picking = self.popup == Some(Popup::Agent);
        let anchor = self.agent_anchor.clone();
        let picker = button(
            "pick-agent",
            format!("Agent: {tip}"),
            p,
            cx,
            move |t, _, cx| {
                if !sending {
                    t.pick_agent(p, cx)
                }
            },
        )
        .debug_selector(|| "agent-chip".into())
        .opener(picking, cx.listener(Desktop::close_menu))
        .when(sending, |d| d.opacity(0.4))
        .when(!picking, |d| d.tooltip(ui::tooltip::title(tip.clone())))
        .rounded(px(4.))
        .h(px(24.))
        .pl(px(if layout.phone { 5. } else { 6. }))
        .pr(px(if layout.phone { 5. } else { 4. }))
        .gap(px(6.))
        .bg(rgb(if picking {
            if self.dark { 0x3f3f46 } else { 0xe5e7eb }
        } else {
            chip
        }))
        .child(
            div()
                .on_children_prepainted(move |children, _, _| {
                    if let Some(b) = children.first() {
                        anchor.set((b.left(), b.top()))
                    }
                })
                .child(avatar),
        )
        .when(waiting.is_some(), |d| {
            d.child(
                text("…", 10., 15., p.muted)
                    .id("agent-pending")
                    .aria_label("waiting for the agent"),
            )
        })
        .when(!layout.phone, |d| {
            let color = if picking {
                p.ink
            } else if self.dark {
                0xd4d4d8
            } else {
                0x4a5565
            };
            d.child(
                text(chip_label, 10., 15., color)
                    .font_weight(FontWeight::SEMIBOLD)
                    .max_w(px(130.))
                    .truncate(),
            )
            .child(icon(
                if picking {
                    r#"<path stroke-width="2.5" d="M5 15l7-7 7 7"/>"#
                } else {
                    r#"<path stroke-width="2.5" d="M19 9l-7 7-7-7"/>"#
                },
                12.,
                p.muted,
            ))
        });
        let controls = row()
            .absolute()
            .bottom(px(9.))
            .left(px(13.))
            .gap(px(8.))
            .when_else(
                replies.read_only,
                |d| {
                    d.child(
                        row()
                            .size(px(24.))
                            .justify_center()
                            .opacity(0.5)
                            .child(icon(CLIP, 14., p.quiet)),
                    )
                    .child(
                        row()
                            .size(px(24.))
                            .justify_center()
                            .opacity(0.5)
                            .child(icon(smile, 14., p.quiet)),
                    )
                },
                |d| {
                    let d = d.child(attach);
                    #[cfg(feature = "voice")]
                    let d = d.child(mic);
                    d.child(emoji)
                },
            )
            .child(approval)
            .when(!human, |d| d.child(picker))
            .when_some(usage, |d, report| d.child(usage::Gauge(report.clone(), p)));
        let stoppable =
            working && !self.connection.offline && self.board.replies(&start_key, false).can_send;
        let inner = div()
            .debug_selector(|| "task-composer".into())
            .child(self.measure_agent_box())
            .relative()
            .rounded(px(4.))
            .bg(rgb(if self.dark { p.line } else { p.stage }))
            .shadow(ui::theme::shadow_sm())
            .when(picking, |d| {
                d.shadow(ui::theme::ring((p.ink << 8) | 255, 1.))
            })
            .child(field)
            .when(empty, |d| {
                d.child(
                    text(
                        if self.connection.offline {
                            "Offline — reconnect to reply".to_owned()
                        } else if working && staged.is_none() {
                            "The agent is working — your message will be queued until it finishes"
                                .to_owned()
                        } else if replies.read_only {
                            "Waiting for agent...".to_owned()
                        } else if staged.is_some() {
                            format!("Hand this task to {name}…")
                        } else {
                            shortcut_hint!("Type instructions… (", enter, " to send)").to_owned()
                        },
                        13.,
                        20.,
                        if self.dark { 0x89898d } else { 0x8d96a4 },
                    )
                    .font_weight(FontWeight::MEDIUM)
                    .when(replies.read_only, |d| d.opacity(0.5))
                    .absolute()
                    .top(px(13.))
                    .left(px(15.))
                    .right(px(15.))
                    .truncate(),
                )
            })
            .child(controls)
            .when(stoppable, |d| {
                let k = start_key.clone();
                let label = "Stop the agent working on this task";
                d.child(
                    button("stop-turn", label, p, cx, move |t, _, _| t.stop_turn(&k))
                        .hint(label, Side::Top, p)
                        .absolute()
                        .bottom(px(8.))
                        .right(px(44.))
                        .size(px(24.))
                        .rounded_full()
                        .justify_center()
                        .bg(rgb(chip))
                        .child(div().size(px(8.)).rounded(px(1.)).bg(rgb(if self.dark {
                            0xff6467
                        } else {
                            0xfb2c36
                        }))),
                )
            })
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                let cmd = k.modifiers.control || k.modifiers.platform;
                if k.key == "enter"
                    && cmd
                    && let Some(key) = Key::from_path(&t.path)
                {
                    t.send(&key, cx)
                }
                if cmd && k.key == "enter" {
                    cx.stop_propagation()
                }
            }));
        let area = div()
            .flex_none()
            .mx(px(layout.inset))
            .pt(px(if narrow { 8. } else { 16. }))
            .px(px(if narrow { 4. } else { 16. }))
            .pb(px(layout.composer_bottom()))
            .border_t_1()
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }));
        #[cfg(feature = "voice")]
        let area = area.children(voice_status);
        area.when(!field_files_empty,|d|d.child(text("Files will be uploaded with your next message",11.,17.,p.quiet)))
            .when(missing && !self.connection.offline,|d|d.child(self.waiting_agent(&start_key,agent,name,p,cx)))
            .child(inner)
            .when(stoppable && staged.is_none() && !replies.offline && !paused, |d| {
                d.child(row().mt(px(8.)).py(px(8.)).px(px(12.)).gap(px(12.)).border_1()
                    .border_color(rgb(if self.dark {0x3f3f46} else {0xe5e7eb}))
                    .rounded(px(4.)).bg(rgb(if self.dark {0x1d1d20} else {0xf9fafb}))
                    .child(ui::motion::pulse_dot(10.,if self.dark {0x71717b} else {0x99a1af}))
                    .child(text("The agent is working. Messages are queued here and sent one at a time, each editable until its turn to go. Press stop to interrupt it.",10.,15.,p.quiet)
                        .flex_1().min_w_0().font_weight(FontWeight::BOLD)))
            })
            .when(paused, |d|d.child(text("Paused, since the person it was from left. An admin of the account can start it again.",11.,17.,p.pending)))
            .when(!paused && replies.offline, |d| {
                let ink=if self.dark { 0xff6467 } else { 0xc10007 };
                let message=held.map_or_else(||"Agent Offline. Messages cannot be delivered.".to_string(),|(_,name)|format!("Agent Offline. {name} waits to be confirmed."));
                d.child(row().mt(px(8.)).min_h(px(33.)).py(px(8.)).border_1()
                    .border_color(rgb(if self.dark { 0x5a1a21 } else { 0xffc9c9 }))
                    .rounded(px(4.)).px(px(12.)).gap(px(12.))
                    .bg(rgb(if self.dark { 0x271115 } else { 0xfef2f2 }))
                    .child(ui::motion::pulse_dot(10.,0xff8085))
                    .child(row().flex_1().min_w_0().flex_wrap().gap(px(4.)).font_weight(FontWeight::BOLD)
                        .child(text(message,10.,15.,ink))
                        .when_some(held,|d,(id,_)|{
                            let path=format!("/machines/{id}");
                            d.child(button("confirm-machine","Confirm the machine",p,cx,move|t,_,_|t.visit(path.clone())).child(text("Confirm the machine",10.,15.,ink).underline()))
                        })))
            })
            .when(
                !paused && !replies.offline && !replies.read_only && !replies.can_send,
                |d| {
                    d.child(
                        text(
                            "Task must be started before messaging.",
                            10.,
                            15.,
                            p.pending,
                        )
                        .mt(px(8.)),
                    )
                },
            )
            .when(staged.is_some(), |d| {
                d.child(text(
                    format!(
                        "Send hands this task to {name}. Files stay here for the next message."
                    ),
                    12.,
                    18.,
                    p.quiet,
                ))
            })
    }
    fn attach(&mut self, cx: &mut Context<Self>) {
        let Some(key) = Key::from_path(&self.path) else {
            return;
        };
        let select = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        let profile = self.profile.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = select.await {
                let _ = this.update(cx, |t, cx| {
                    if t.profile == profile {
                        t.add_files(&key, files.into_iter().map(Upload::File).collect(), cx)
                    }
                });
            }
        })
        .detach()
    }
    fn add_files(&mut self, key: &Key, files: Vec<Upload>, cx: &mut Context<Self>) {
        if self
            .board
            .replies(
                key,
                self.threads.get(key).is_some_and(|t| t.staged.is_some()),
            )
            .read_only
        {
            return;
        }
        if let Some(thread) = self.threads.get_mut(key)
            && !thread.sending
            && let Some(field) = &thread.editor
        {
            thread.uploads.extend(files);
            field.update(cx, |e, cx| {
                e.attachments = thread.uploads.iter().map(Upload::name).collect();
                cx.notify()
            });
            cx.notify();
        }
    }
    pub(super) fn queue_reply(
        &mut self,
        key: &Key,
        text: String,
        files: Vec<Upload>,
        cx: &mut Context<Self>,
    ) {
        if !self.connection.offline && self.board.replies(key, false).can_send {
            self.dispatch_reply(key, text, files, cx);
            cx.notify();
        }
    }

    fn enqueue(&mut self, key: &Key, text: String, files: Vec<Upload>) {
        let Some(t) = self.threads.get_mut(key) else {
            return;
        };
        if self.demo && !t.chat.queue.working {
            t.append(Message {
                text,
                mine: true,
                ..Default::default()
            });
            t.chat.fold(&t.messages);
        } else {
            let direct = !t.chat.queue.working;
            t.chat
                .queue
                .items
                .push(crate::conversation::Pending::new(text, files, direct));
            let ahead = &t.chat.queue.items[..t.chat.queue.items.len() - 1];
            if ahead.iter().all(|p| p.held) {
                self.drain_reply(key);
            }
            self.keep_queue(key);
        }
    }
    /// Write down what has still to reach the server, so that it outlives the
    /// app. A message counting down is kept behind the queue.
    pub(crate) fn keep_queue(&self, key: &Key) {
        let Some(t) = self.threads.get(key) else {
            return;
        };
        let queued = t.chat.queue.items.iter().map(|p| Saved {
            key: p.key.clone(),
            text: p.text.clone(),
            files: p.files.clone(),
            held: p.held,
        });
        let delayed = t.chat.delayed.iter().map(|d| Saved {
            key: String::new(),
            text: d.text.clone(),
            files: d.files.clone(),
            held: false,
        });
        self.connection
            .drafts
            .write_queue(key, queued.chain(delayed).collect());
    }
    /// Stop the agent's turn, keeping back what was queued for it.
    pub(super) fn stop_turn(&mut self, key: &Key) {
        if let Some(t) = self.threads.get_mut(key) {
            t.chat.queue.hold();
        }
        self.keep_queue(key);
        self.dispatch(Command::Change(key.clone(), Change::Stop))
    }
    pub(super) fn drain_reply(&mut self, key: &Key) {
        if self.board.replies(key, false).can_send {
            self.send_head(key);
        }
    }
    /// Send the next queued message, whether or not the agent can take it now.
    pub(super) fn send_head(&mut self, key: &Key) {
        if self.board.archived.contains(&key.space) {
            return;
        }
        if let Some((text, files, id)) = self.threads.get_mut(key).and_then(|t| t.chat.queue.next())
        {
            self.dispatch(Command::Queued(key.clone(), text, files, id));
        }
    }
    fn queued(&self, key: &Key, p: Palette, cx: &Context<Self>) -> Div {
        let q = &self.threads[key].chat.queue;
        let mut area = column().flex_none();
        if let Some(comment) = &self.threads[key].chat.delayed {
            area = area.child(self.countdown(key, comment, p, cx));
        }
        if q.items.is_empty() {
            return area;
        }
        let can_send = !self.connection.offline && self.board.replies(key, false).can_send;
        let mut items = column()
            .id("queued")
            .overflow_y_scroll()
            .max_h(px(180.))
            .gap(px(6.))
            .mx(px(16.));
        let next = q.items.iter().position(|p| !p.held);
        for (i, item) in q.items.iter().enumerate() {
            let sending = i == 0 && q.sending;
            let mut bubble = column()
                .relative()
                .flex_none()
                .p(px(10.))
                .gap(px(5.))
                .child(ui::rows::dashed_outline(p.line, 12.))
                .child(text(
                    if sending {
                        "Sending…"
                    } else if item.held {
                        "Not delivered · Send Now sends it"
                    } else if next == Some(i) {
                        "Queued · Next"
                    } else {
                        "Queued · Sends after the one before it"
                    },
                    10.,
                    15.,
                    p.quiet,
                ));
            if let Some(field) = &item.editor {
                bubble = bubble.child(field.clone());
            } else {
                bubble = bubble.child(text(item.text.clone(), 13., 20., p.button));
            }
            for file in &item.files {
                bubble = bubble.child(text(file.name(), 11., 16., p.quiet));
            }
            if !sending {
                let mut buttons = row().gap(px(8.)).justify_end();
                let actions: &[&'static str] = if item.editor.is_some() {
                    &["Cancel", "Save"]
                } else if !can_send {
                    &["Delete", "Edit"]
                } else {
                    &["Delete", "Edit", "Send Now"]
                };
                for &label in actions {
                    let k = key.clone();
                    let drawing = match label {
                        "Delete" => Some(
                            r#"<path stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"/>"#,
                        ),
                        "Edit" => Some(
                            r#"<path stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z"/>"#,
                        ),
                        _ => None,
                    };
                    let primary = matches!(label, "Send Now" | "Save");
                    let act = move |t: &mut Desktop, w: &mut Window, cx: &mut Context<Desktop>| {
                        let Some(thread) = t.threads.get_mut(&k) else {
                            return;
                        };
                        let q = &mut thread.chat.queue;
                        if (i == 0 && q.sending) || i >= q.items.len() {
                            return;
                        }
                        match label {
                            "Delete" => {
                                q.items.remove(i);
                            }
                            "Edit" => {
                                let editor = cx.new(|cx| {
                                    let mut e =
                                        Editor::new(Mode::TextArea(60), "Queued message", p, cx);
                                    e.set_value(&q.items[i].text, cx);
                                    e
                                });
                                w.focus(&editor.focus_handle(cx), cx);
                                q.items[i].editor = Some(editor);
                                return;
                            }
                            "Cancel" => q.items[i].editor = None,
                            "Save" => {
                                if let Some(e) = &q.items[i].editor {
                                    let value = e.read(cx).value().to_owned();
                                    if value.trim().is_empty() && q.items[i].files.is_empty() {
                                        return;
                                    }
                                    q.items[i].rewrite(value);
                                }
                            }
                            _ => {
                                q.promote(i);
                                if q.working {
                                    t.keep_queue(&k);
                                    // Not a Stop: that would hold it back.
                                    t.dispatch(Command::Change(k.clone(), Change::EndTurn));
                                    return;
                                }
                            }
                        }
                        t.keep_queue(&k);
                        t.drain_reply(&k);
                    };
                    buttons = buttons.child(
                        ui::forms::chat_button(
                            format!("queue-{label}-{i}"),
                            label,
                            drawing,
                            primary,
                            p,
                            cx.listener(move |t, _, w, cx| {
                                act(t, w, cx);
                                cx.notify()
                            }),
                        )
                        .debug_selector(move || label.to_owned())
                        .when(drawing.is_some(), |d| d.hint(label, Side::Top, p))
                        .when(label == "Send Now", |d| {
                            d.tooltip(ui::tooltip::title("Stop the agent and send this next"))
                        }),
                    );
                }
                bubble = bubble.child(buttons);
            }
            items = items.child(bubble);
        }
        area.child(items)
    }

    fn send(&mut self, key: &Key, cx: &mut Context<Self>) {
        self.cancel_voice();
        if Key::from_path(&self.path).as_ref() != Some(key) {
            return;
        }
        let Some(thread) = self.threads.get_mut(key) else {
            return;
        };
        let Some(field) = thread.editor.clone() else {
            return;
        };
        if self.connection.offline
            || thread.sending
            || !self.board.replies(key, thread.staged.is_some()).can_send
        {
            return;
        }
        let text = field.read(cx).value().to_owned();
        if thread.staged.is_none() && text.trim().is_empty() && thread.uploads.is_empty() {
            return;
        }
        let delayed = self
            .board
            .space(&key.space)
            .is_some_and(|s| s.send_delay > 0);
        // Even an immediate reply needs a durable key before it leaves the editor.
        if thread.staged.is_none()
            && (!self.demo
                || delayed
                || thread.chat.queue.working
                || thread.chat.delayed.is_some()
                || !thread.chat.queue.items.is_empty())
        {
            let files = std::mem::take(&mut thread.uploads);
            thread.empty = true;
            field.update(cx, |e, cx| {
                e.attachments.clear();
                e.set_value("", cx);
            });
            self.connection.drafts.write(key, "");
            self.queue_reply(key, text, files, cx);
            return;
        }
        if !self.demo
            && let Some(pick) = thread.staged.clone()
        {
            thread.sending = true;
            field.update(cx, |e, cx| {
                e.disabled = true;
                cx.notify()
            });
            let stopped = self
                .board
                .space(&key.space)
                .is_some_and(|s| s.current(&pick.agent).is_none());
            let cmd = Command::Handoff(key.clone(), pick, text, stopped);
            self.dispatch(cmd);
            return;
        }
        let files = std::mem::take(&mut thread.uploads)
            .into_iter()
            .map(|file| Attachment {
                url: None,
                filename: file.name(),
                id: file.name(),
                mime: String::new(),
                selected: match file {
                    Upload::File(p) => Some(p),
                    _ => None,
                },
            })
            .collect();
        thread.empty = true;
        thread.append(Message {
            mine: true,
            text,
            files,
            ..Default::default()
        });
        thread.chat.fold(&thread.messages);
        field.update(cx, |f, cx| {
            f.attachments.clear();
            f.set_value("", cx)
        });
        cx.notify()
    }

    pub(super) fn file(&mut self, key: Key, file: Attachment, cx: &mut Context<Self>) {
        self.request += 1;
        let request = self.request;
        if !self.demo {
            self.dispatch(Command::File(key, request, file));
            return;
        }
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if let Some(path) = file.selected {
                        return crate::attachment::local(&path);
                    }
                    let data = match file.id.as_str() {
                        "markdown" => "# Field notes\n\nCompare **north** and south",
                        "csv" => "Region,Drift,Notes\nNorth,2,clear\nEast,1,late",
                        _ => "Field notes\n01:00 North\n02:00 East",
                    };
                    Ok(crate::attachment::open(
                        file.filename,
                        &file.mime,
                        data.as_bytes().to_vec(),
                    ))
                })
                .await;
            let _ = view.update(cx, |t, cx| {
                match result {
                    Ok(display) => t.show_file(&key, request, display),
                    Err(e) if request == t.request => t.toast = Some(e.to_string()),
                    Err(_) => return,
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn interact(
        &mut self,
        key: &Key,
        id: &str,
        action: Action,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        if Key::from_path(&self.path).as_ref() != Some(key) {
            return;
        }
        let Some(thread) = self.threads.get_mut(key) else {
            return;
        };
        let Some(m) = thread.messages.iter_mut().find(|m| m.id == id) else {
            return;
        };
        if (!self.connection.team_id.is_empty() || self.board.archived.contains(&key.space))
            && matches!(action, Action::Decide { .. } | Action::Card(_))
        {
            return;
        }
        match action {
            Action::Link(url) => self.message_link(url,w,cx),
            Action::Media(url) => {
                if let Some(name) = url.strip_prefix("attachment:")
                    && let Some(file) = m.files.iter().find(|f| f.filename == name).cloned()
                {
                    self.file(key.clone(), file, cx)
                }
            }
            Action::Decide{answer:Decision::Open,..}=>{
                self.toast=Some("The request preview is incomplete. Ask the agent for the full command before approving.".into())
            }
            Action::Decide {
                answer: answer @ (Decision::Allow | Decision::Deny),
                ..
            } => {
                let req = m.request.clone();
                if !req.is_empty() && m.metadata["status"]=="pending" {
                    self.dispatch(Command::Permission(
                        key.clone(),
                        id.into(),
                        req,
                        answer==Decision::Allow,
                    ))
                }
            }
            Action::Card(Interaction::Submit {
                surface,
                component,
                name,
                context,
                message,
                model,
            }) => {
                // The click can come from the frame before the last keystroke.
                if m.surface.as_ref().is_some_and(|s| s.model != model) {
                    return;
                }
                if m.metadata["type"]=="elicitation_request"{
                    if m.metadata["status"]!="pending" || crate::questions::expired(m) {return;}
                    let request=m.request.clone();
                    let content=serde_json::json!({"name":name,"context":context,"dataModel":model});
                    self.dispatch(Command::Change(key.clone(),Change::Elicit(request,"accept".into(),Some(content))));
                    return;
                }
                let payload = serde_json::json!({
                    "messageId":id, "surfaceId":surface, "name":name,
                    "sourceComponentId":component, "context":context,
                    "userMessage":message, "dataModel":model
                });
                self.dispatch(Command::Card(key.clone(), payload))
            }
            Action::Card(Interaction::Edit { path, value, .. }) => {
                let Some(surface) = &mut m.surface else {
                    return;
                };
                if let Some(card) = &mut m.card {
                    card.begin_edit();
                }
                crate::records::assign(&mut surface.model, &path, value);
                let snapshot = content::card::Surface {
                    id: surface.id.clone(),
                    model: surface.model.clone(),
                    components: surface.components.clone(),
                    status: surface.status.clone(),
                };
                let key = key.clone();
                let id = id.to_owned();
                cx.spawn(async move |view, cx| {
                    let (model, card) = cx
                        .background_executor()
                        .spawn(async move {
                            let card = snapshot.compile();
                            (snapshot.model, card)
                        })
                        .await;
                    let _ = view.update(cx, |t, cx| {
                        if let Some(thread) = t.threads.get_mut(&key)
                            && let Some((index, m)) = thread
                                .messages
                                .iter_mut()
                                .enumerate()
                                .find(|(_, m)| m.id == id)
                            && m.surface.as_ref().is_some_and(|s| s.model == model)
                        {
                            m.card = Some(card);
                            thread.list.remeasure_items(index..index + 1);
                            cx.notify()
                        }
                    });
                })
                .detach();
            }
            Action::AttachmentPreview { language, source } => {
                self.request += 1;
                let request = self.request;
                let key = key.clone();
                cx.spawn(async move |view, cx| {
                    let display = cx
                        .background_executor()
                        .spawn(async move { crate::attachment::diagram(&language, &source) })
                        .await;
                    let _ = view.update(cx, |t, cx| {
                        t.show_file(&key, request, display);
                        cx.notify()
                    });
                })
                .detach();
            }
            _ => {}
        }
        cx.notify()
    }
}

// Measure the trigger itself so keyboard and pointer activation agree.
fn emoji_trigger(
    id: impl Into<ElementId>,
    label: &'static str,
    p: Palette,
    cx: &Context<Desktop>,
    open: impl Fn(&mut Desktop, gpui::Point<gpui::Pixels>) + 'static,
) -> Stateful<Div> {
    let anchor = std::rc::Rc::new(std::cell::Cell::new(gpui::Point::default()));
    let measured = anchor.clone();
    button(id, label, p, cx, move |t, _, _| open(t, anchor.get()))
        .relative()
        .child(
            gpui::canvas(
                move |bounds, _, _| measured.set(bounds.origin),
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
}

fn card_button(
    key: &Key,
    i: usize,
    id: &str,
    pin: bool,
    label: &'static str,
    p: Palette,
    size: f32,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    let (k, id) = (key.clone(), id.to_owned());
    let hint = match label {
        "Pin" => "Pin card under the timeline",
        "Unpin" => "Unpin card",
        "Expand" => "Expand card",
        "Collapse" => "Collapse card",
        _ => label,
    };
    let drawing = match label {
        "Expand" => r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#,
        "Collapse" => r#"<path stroke-width="2" d="M5 15l7-7 7 7"/>"#,
        _ => {
            r#"<path stroke="none" fill="black" d="M16 3H8v2h1v6l-2 3v2h4.2v5h1.6v-5H17v-2l-2-3V5h1z"/>"#
        }
    };
    let ink = if label == "Unpin" { p.button } else { p.muted };
    let control = button(format!("{label}-{id}"), hint, p, cx, move |t, _, _| {
        if let Some(thread) = t.threads.get_mut(&k) {
            let saved = thread.chat.toggle(&id, pin);
            t.connection.drafts.write(&Chat::storage(&k), &saved);
            if pin {
                thread.views.remove(&usize::MAX);
            }
            thread.list.remeasure_items(i..i + 1);
        }
    })
    .flex_none()
    .p(px(2.))
    .rounded(px(4.))
    .tooltip(ui::tooltip::title(hint))
    .child(icon(drawing, size, ink));
    if pin {
        control.aria_toggled(if label == "Unpin" {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
    } else {
        control.aria_expanded(label == "Collapse")
    }
}

type Stamp = chrono::DateTime<chrono::FixedOffset>;

#[cfg(test)]
thread_local! {
    static WORKING_DRAWS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0,0)) };
}

#[gpui::test]
fn timeline_sleeps_only_when_hidden(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (view, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    let armed = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            view.read(cx).threads[&key].ticking
        })
    };
    cx.update(|w, _| w.activate_window());
    assert!(armed(cx));
    cx.deactivate_window();
    assert!(armed(cx));
    cx.simulate_visibility_change(gpui::WindowVisibility::Hidden);
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(16));
    assert!(!armed(cx));
    cx.simulate_visibility_change(gpui::WindowVisibility::Visible);
    cx.update(|w, _| w.activate_window());
    assert!(armed(cx));
}

#[gpui::test]
fn working_line_only_ticks_in_view(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(path.into(), true, false);
        let mut thread = Thread::default();
        for i in 0..80 {
            thread.append(crate::records::message(client::routes::Message {
                id: Some(i.to_string()),
                sender: Some("agent".into()),
                text: Some(format!("Row {i}")),
                ..Default::default()
            }));
        }
        thread.chat.queue.working = true;
        d.threads.insert(key.clone(), thread);
        d
    });
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|w, _| w.activate_window());
    let count = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, cx| {
            for _ in 0..3 {
                w.simulate_next_frame(cx);
                w.draw(cx).clear(cx);
            }
        });
        cx.run_until_parked();
        WORKING_DRAWS.set((0, 0));
        for _ in 0..50 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(100));
            cx.run_until_parked();
        }
        WORKING_DRAWS.get()
    };
    assert_eq!(count(cx), (50, 5));
    cx.deactivate_window();
    assert_eq!(
        count(cx),
        (if cfg!(target_os = "linux") { 5 } else { 50 }, 5)
    );
    cx.simulate_visibility_change(gpui::WindowVisibility::Hidden);
    assert_eq!(count(cx), (0, 0));
    cx.simulate_visibility_change(gpui::WindowVisibility::Visible);
    cx.update(|w, _| w.activate_window());
    app.update(cx, |d, cx| {
        d.threads[&key].list.scroll_to(gpui::ListOffset {
            item_ix: 10,
            offset_in_item: px(0.),
        });
        cx.notify();
    });
    assert_eq!(count(cx), (0, 0));
}

// Keep the fast canvas separate from the one-second text and transcript.
struct Typing(u32);

impl Render for Typing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        WORKING_DRAWS.set((WORKING_DRAWS.get().0 + 1, WORKING_DRAWS.get().1));
        ui::motion::typing(self.0)
    }
}

// The virtual list owns the clock only while this line is mounted. Schedule
// its next paint from the visible line, never from the desktop or transcript.
struct BusyClock {
    header: Option<tools::WorkingHeader>,
    start: i64,
    ink: u32,
}
impl Render for BusyClock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        WORKING_DRAWS.set((WORKING_DRAWS.get().0, WORKING_DRAWS.get().1 + 1));
        let elapsed = busy_time((chrono::Utc::now().timestamp_millis() - self.start) / 1000);
        let line = if let Some(header) = &self.header {
            header.line(elapsed)
        } else {
            text(format!("· {elapsed}"), 11., 16.5, self.ink).font_weight(FontWeight::MEDIUM)
        };
        line.relative().child(
            gpui::canvas(
                |_, _, _| (),
                |bounds, _, w, cx| {
                    ui::motion::Cadence::Seconds.phase(bounds, w, cx);
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}
fn busy_time(seconds: i64) -> String {
    match seconds {
        3600.. => format!("{}h {:02}m", seconds / 3600, seconds / 60 % 60),
        60.. => format!("{}m {:02}s", seconds / 60, seconds % 60),
        _ => format!("{}s", seconds.max(0)),
    }
}
#[test]
fn terminal_elapsed_keeps_two_units() {
    for (seconds, want) in [
        (-1, "0s"),
        (59, "59s"),
        (60, "1m 00s"),
        (3599, "59m 59s"),
        (3660, "1h 01m"),
    ] {
        assert_eq!(busy_time(seconds), want);
    }
}
fn duration(seconds: i64) -> String {
    let main = crate::records::relative(seconds);
    let (rest, unit) = match seconds {
        3600..=86399 => (seconds / 60 % 60, "m"),
        86400.. => (seconds / 3600 % 24, "h"),
        _ => (0, ""),
    };
    if rest == 0 {
        main
    } else {
        format!("{main} {rest}{unit}")
    }
}

// Compact TOTAL includes waits after the first start. Closing a task stops
// that clock even though the last transition is still the current state.
fn elapsed(times: &[(&str, Stamp)], now: Stamp) -> i64 {
    let Some((_, start)) = times.iter().find(|(state, _)| *state == "ongoing") else {
        return 0;
    };
    let end = match times.last() {
        Some(("completed" | "rejected", at)) => *at,
        _ => now,
    };
    (end - *start).num_seconds().max(0)
}

#[test]
fn elapsed_excludes_before_start_and_after_close() {
    let start = Stamp::parse_from_rfc3339("2026-01-01T12:00:00Z").unwrap();
    let now = start + chrono::Duration::minutes(65);
    let mut times = vec![("notstarted", start - chrono::Duration::days(1))];
    assert_eq!(elapsed(&times, now), 0);
    times.push(("ongoing", start));
    times.push(("blocked", start + chrono::Duration::minutes(10)));
    assert_eq!(duration(elapsed(&times, now)), "1h 5m");
    times.push(("completed", start + chrono::Duration::minutes(20)));
    assert_eq!(duration(elapsed(&times, now)), "20m");
    assert_eq!(duration(187200), "2d 4h");
}

fn message_age(at: Stamp, now: Stamp, clock: AccountClock) -> String {
    match (now - at).num_milliseconds() {
        -59999..=59999 => "JUST NOW".into(),
        ms @ 60000..=3599999 => format!("{}M AGO", ms / 60000),
        ms @ 3600000..=86399999 => format!("{}H AGO", ms / 3600000),
        _ => at.format(clock.stamp_format()).to_string(),
    }
}

#[test]
fn message_dates_keep_the_rolling_day() {
    let now = Stamp::parse_from_rfc3339("2027-01-01T00:00:00Z").unwrap();
    for (seconds, label) in [
        (-60, "Jan 1, 00:01"),
        (-59, "JUST NOW"),
        (59, "JUST NOW"),
        (60, "1M AGO"),
        (3600, "1H AGO"),
        (86399, "23H AGO"),
        (86400, "Dec 31, 00:00"),
    ] {
        assert_eq!(
            message_age(
                now - chrono::Duration::seconds(seconds),
                now,
                AccountClock(true)
            ),
            label
        );
    }
    assert_eq!(
        message_age(now - chrono::Duration::days(1), now, AccountClock(false)),
        "Dec 31, 12:00 AM"
    );
}

fn transition_time(at: Stamp, now: Stamp, clock: AccountClock) -> String {
    let today = at.date_naive() == now.date_naive();
    at.format(if today {
        clock.time_format()
    } else {
        clock.stamp_format()
    })
    .to_string()
}

#[test]
fn transition_dates_use_local_calendar_days() {
    let now = Stamp::parse_from_rfc3339("2027-01-01T00:00:20+02:00").unwrap();
    let prior = now - chrono::Duration::seconds(21);
    assert_eq!(
        transition_time(prior, now, AccountClock(true)),
        "Dec 31, 23:59"
    );
    assert_eq!(
        transition_time(prior, now, AccountClock(false)),
        "Dec 31, 11:59 PM"
    );
    assert_eq!(transition_time(now, now, AccountClock(true)), "00:00");
    assert_eq!(transition_time(now, now, AccountClock(false)), "12:00 AM");
}

// A task can be waiting on its assignee before the server records a
// needsinput transition. Keep the recorded states for duration totals.
fn timeline_state(state: &str, current: bool, pending: bool) -> &str {
    if current && pending && !matches!(state, "completed" | "rejected") {
        "pending"
    } else {
        state
    }
}

#[test]
fn pending_only_recolors_the_current_open_segment() {
    assert_eq!(timeline_state("notstarted", true, true), "pending");
    assert_eq!(timeline_state("ongoing", false, true), "ongoing");
    assert_eq!(timeline_state("needsinput", false, false), "needsinput");
    for state in ["completed", "rejected", "notstarted"] {
        assert_eq!(timeline_state(state, true, false), state);
    }
    for state in ["completed", "rejected"] {
        assert_eq!(timeline_state(state, true, true), state);
    }
}

fn timeline(m: &Message, p: Palette, narrow: bool, pending: bool, clock: AccountClock) -> Div {
    let Some(states) = m.metadata["transitions"]
        .as_array()
        .filter(|a| !a.is_empty())
    else {
        return div().h(px(14.));
    };
    let now = chrono::Local::now().fixed_offset();
    let times = states
        .iter()
        .filter_map(|item| {
            let time = Stamp::parse_from_rfc3339(item["createdAt"].as_str()?).ok()?;
            Some((
                item["toState"].as_str()?,
                time.with_timezone(&chrono::Local).fixed_offset(),
            ))
        })
        .collect::<Vec<_>>();
    let mut worked = 0;
    let mut blocked = 0;
    let mut waiting = 0;
    let mut line = row()
        .id("task-timeline")
        .min_w_0()
        .overflow_x_scroll()
        .items_start()
        .flex_1();
    let mut total = row().flex_none().gap(px(4.));
    for (i, (state, start)) in times.iter().enumerate() {
        let end = times.get(i + 1).map_or(now, |(_, time)| *time);
        let secs = (end - *start).num_seconds().max(0);
        match *state {
            "ongoing" => worked += secs,
            "blocked" => blocked += secs,
            "needsinput" => waiting += secs,
            _ => {}
        }
        if narrow && times.len() - i > 6 {
            continue;
        }
        let current = i + 1 == times.len();
        let closed = matches!(*state, "completed" | "rejected");
        let state = timeline_state(state, current, pending);
        let dark = p.stage == theme::DARK.stage;
        let color = match state {
            "ongoing" | "completed" => 0x00c950,
            "blocked" | "rejected" => 0xfb2c36,
            "pending" | "needsinput" => 0xfdc700,
            "cron" => 0x53eafd,
            "paused" if dark => 0xff8904,
            "paused" => 0xffb86a,
            _ => p.rail,
        };
        let ink = match state {
            "blocked" if dark => 0xff6467,
            "blocked" => 0xe7000b,
            "needsinput" | "pending" => p.pending,
            _ => p.quiet,
        };
        let label_color = if current && ink == p.quiet {
            p.button
        } else {
            ink
        };
        let dot = row()
            .justify_center()
            .flex_none()
            .size(px(16.))
            .when(current, |d| {
                d.rounded_full().border_2().border_color(rgb(p.rail))
            })
            .child(
                div()
                    .rounded_full()
                    .size(px(if current { 10. } else { 8. }))
                    .bg(rgb(color)),
            );
        let bar = || {
            let rule = div().flex_1().min_w(px(4.));
            match state {
                "blocked" => rule
                    .h(px(2.))
                    .bg(rgba(if dark { 0xfb2c3699 } else { 0xff6467b3 })),
                "needsinput" | "pending" => {
                    rule.h(px(2.))
                        .bg(rgba(if dark { 0xfdc70099 } else { 0xfdc700cc }))
                }
                _ => rule.h(px(1.)).bg(rgb(if dark { p.rail } else { p.line })),
            }
        };
        let mut segment = row().h(px(16.)).child(dot);
        if !current {
            segment = segment.child(bar());
        }
        if (!current && !narrow) || (current && !closed) {
            segment = segment.child(
                text(duration(secs), 9., 14., ink)
                    .px(px(4.))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        }
        if !current && !narrow {
            segment = segment.child(bar());
        }
        let name = match state {
            "needsinput" | "pending" => "Needs input",
            "paused" => "Paused",
            state => label(state),
        };
        let time = transition_time(*start, now, clock);
        let mut title = format!("{name} · {time}");
        if !closed {
            title.push_str(&format!(" · {}", duration(secs)));
        }
        if let Some(by) = states
            .get(i)
            .and_then(|item| item["by"].as_str())
            .filter(|by| !by.is_empty())
        {
            title.push_str(&format!(" · by {by}"));
        }
        line = line.child(
            column()
                .id(("transition", i))
                .aria_label(title.clone())
                .tooltip(ui::tooltip::title(title.clone()))
                .min_w(px(if narrow { 20. } else { 72. }))
                .when(!current, |d| d.flex_1())
                .when(current, |d| d.flex_none())
                .child(segment)
                .when(!narrow, |d| {
                    d.child(ui::rows::tracked(
                        &name.to_uppercase(),
                        9.,
                        0.45,
                        label_color,
                        FontWeight::BOLD,
                    ))
                    .child(text(time, 9., 11.25, p.muted).whitespace_nowrap())
                }),
        );
    }
    let stat = |name: &str, secs: i64, color| {
        row()
            .gap(px(3.))
            .child(ui::rows::tracked(
                name,
                9.,
                0.45,
                p.muted,
                FontWeight::SEMIBOLD,
            ))
            .child(ui::rows::tracked(
                &duration(secs).to_uppercase(),
                9.,
                0.45,
                color,
                FontWeight::SEMIBOLD,
            ))
    };
    if narrow {
        row()
            .mt(px(4.))
            .mb(px(4.))
            .gap(px(12.))
            .child(line)
            .child(stat("TOTAL", elapsed(&times, now), p.button).flex_none())
    } else {
        let last = times.last().map(|t| t.0);
        total = total.child(stat(
            if last == Some("ongoing") {
                "WORKING"
            } else {
                "WORKED"
            },
            worked,
            p.button,
        ));
        if blocked > 0 {
            total = total.child(stat("· BLOCKED", blocked, 0xe7000b));
        }
        if waiting > 0 {
            total = total.child(stat("· NEEDS INPUT", waiting, p.pending));
        }
        if matches!(last, Some("completed" | "rejected")) && times.iter().any(|t| t.0 == "ongoing")
        {
            total = total.child(stat("· START→CLOSE", elapsed(&times, now), p.button));
        }
        column()
            .mt(px(4.))
            .mb(px(6.))
            .gap(px(4.))
            .child(total)
            .child(line.flex_none())
    }
}

fn unanswered(board: &Board, key: &Key) -> Option<Silence> {
    let space = board.space(&key.space)?;
    let task = board.task(key)?;
    let silence = space.silence.as_ref()?;
    (space.connected && task.status == "ongoing" && !task.human && silence.tasks.contains(&key.id))
        .then(|| silence.clone())
}
#[test]
fn silence_only_applies_to_the_named_active_agent_task() {
    let mut b = Board::demo();
    let key = b.tasks[0].key.clone();
    b.spaces[0].silence = Some(Silence {
        session: "session".into(),
        ..Default::default()
    });
    assert!(unanswered(&b, &key).is_none());
    b.spaces[0]
        .silence
        .as_mut()
        .unwrap()
        .tasks
        .push(key.id.clone());
    assert!(unanswered(&b, &key).is_some());
    b.tasks[0].human = true;
    assert!(unanswered(&b, &key).is_none());
    b.tasks[0].human = false;
    b.spaces[0].connected = false;
    assert!(unanswered(&b, &key).is_none());
}
fn unanswered_prompt(name: &str, restart: bool) -> (&'static str, String) {
    let cut = "Whatever it is doing is cut off, and its terminal is not kept.";
    if restart {
        (
            "Start the agent again",
            format!(
                "{name} stops now and starts again as a new session. {cut} The task and its messages are kept; what the agent had in its head is not."
            ),
        )
    } else {
        ("Stop this session", format!("{name} stops now. {cut}"))
    }
}

#[test]
fn unanswered_stop_and_restart_explain_what_is_kept() {
    let (title, body) = unanswered_prompt("The agent", false);
    assert_eq!(title, "Stop this session");
    assert!(body.starts_with("The agent stops now.") && body.ends_with("terminal is not kept."));
    let (title, body) = unanswered_prompt("Claude Code", true);
    assert_eq!(title, "Start the agent again");
    assert!(
        body.starts_with("Claude Code stops now and starts again")
            && body.contains("messages are kept")
    );
}
impl Desktop {
    fn no_answer(&mut self, key: &Key, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        use client::routes as r;
        let current = if self.team().is_empty() {
            unanswered(&self.board, key)
        } else {
            None
        };
        let state = self.threads.get_mut(key)?;
        if state.silence != current {
            state.silence = current.clone();
            state.restart = None;
            state.session_kind.clear();
            if let Some(dialog) = state.confirming.take().and_then(|v| v.upgrade())
                && self.commands.as_ref() == Some(&dialog)
            {
                self.commands = None;
            }
            state.session_action = None;
            if let Some(check) = current.clone() {
                if !check.session.is_empty() && !self.demo {
                    let session = check.session;
                    let k = key.clone();
                    let expected = current.clone();
                    boards::run(
                        self.profile.clone(),
                        cx,
                        move |api| async move { r::get_sessions_id(&session).send(&api).await },
                        move |t, result, _| {
                            if let Some(state) = t.threads.get_mut(&k)
                                && state.silence == expected
                                && let Ok(reply) = result
                                && let Some(session) = reply.session
                                && session.id.as_ref() == expected.as_ref().map(|v| &v.session)
                                && session.workspace_id.as_ref() == Some(&k.space)
                                && session.machine_id.is_some_and(|s| !s.is_empty())
                                && let Some(kind) = session.kind.filter(|s| !s.is_empty())
                            {
                                state.session_kind = kind;
                                state.restart = Some(r::TerminalSize {
                                    rows: session.rows,
                                    cols: session.cols,
                                    ..Default::default()
                                });
                            }
                        },
                    );
                }
            }
        }
        let silence = current?;
        let mins = (chrono::Utc::now().timestamp() - silence.since).max(0) / 60;
        let busy = state.session_action.is_some();
        let mut notice = row()
            .gap(px(12.))
            .flex_wrap()
            .px(px(16.))
            .py(px(8.))
            .bg(rgb(if self.dark { 0x352808 } else { 0xfefce8 }))
            .child(text(
                if state.session_action == Some("Start again") {
                    "Starting again…".into()
                } else {
                    format!("No answer for {mins} minutes")
                },
                11.,
                16.5,
                if self.dark { 0xfdc700 } else { 0xa65f00 },
            ));
        let name = if state.session_kind == "claude-code" {
            "Claude Code"
        } else {
            "The agent"
        };
        for action in ["Interrupt (Esc)", "Stop", "Start again"] {
            let k = key.clone();
            let expected = silence.clone();
            let disabled = busy
                || silence.session.is_empty()
                || action == "Start again" && state.restart.is_none();
            let run = move |t: &mut Desktop, cx: &mut Context<Desktop>| {
                if unanswered(&t.board, &k).as_ref() != Some(&expected) || !t.team().is_empty() {
                    return;
                }
                let Some(thread) = t.threads.get_mut(&k) else {
                    return;
                };
                if thread.session_action.is_some() || thread.silence.as_ref() != Some(&expected) {
                    return;
                }
                thread.session_action = Some(action);
                let size = thread.restart.clone();
                let session = expected.session.clone();
                let done = k.clone();
                let check = expected.clone();
                boards::run(
                    t.profile.clone(),
                    cx,
                    move |api| async move {
                        match action {
                            "Stop" => {
                                r::delete_sessions_id(&session).send(&api).await?;
                                Ok("Asked the machine to stop this agent")
                            }
                            "Start again" => {
                                r::post_sessions_id_restart(
                                    &session,
                                    &size.ok_or(client::api::Error::Invalid("Missing session"))?,
                                )
                                .send(&api)
                                .await?;
                                Ok("Agent started again")
                            }
                            _ => {
                                r::post_sessions_id_interrupt(&session).send(&api).await?;
                                Ok("Asked the machine to send Esc")
                            }
                        }
                    },
                    move |t, result, _| {
                        if let Some(thread) = t.threads.get_mut(&done)
                            && thread.silence.as_ref() == Some(&check)
                        {
                            thread.session_action = None
                        }
                        t.toast = Some(result.map(String::from).unwrap_or_else(|e| e.to_string()));
                    },
                );
                cx.notify()
            };
            let target = key.clone();
            notice = notice.child(ui::forms::Action::Secondary.render(
                format!("no-answer-{action}"),
                action,
                p,
                disabled,
                cx.listener(move |t, _, w, cx| {
                    if action == "Interrupt (Esc)" {
                        run(t, cx);
                        return;
                    }
                    let (title, body) = unanswered_prompt(name, action == "Start again");
                    t.ask(title, body, action, p, w, cx, run.clone());
                    if let Some(thread) = t.threads.get_mut(&target) {
                        thread.confirming = t.commands.as_ref().map(|dialog| dialog.downgrade());
                    }
                }),
            ));
        }
        Some(notice)
    }
}

fn media_names(message: &Message) -> Vec<(String, String)> {
    message
        .files
        .iter()
        .map(|a| (a.filename.clone(), a.url.clone().unwrap_or_default()))
        .collect()
}

#[gpui::test]
fn typing_in_composer_keeps_message_actions_local(cx: &mut gpui::TestAppContext) {
    let route = "/workspaces/w3/tasks/t3";
    let key = Key::from_path(route).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let t = &app.read(cx).threads[&key];
        let field = t.editor.as_ref().unwrap().focus_handle(cx);
        w.focus(&field, cx);
    });
    cx.simulate_keystrokes("a b c");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let focused = |w: &Window, cx: &gpui::App| {
            app.read(cx).threads[&key]
                .chat
                .toolbar_focus
                .values()
                .filter(|f| f.contains_focused(w, cx))
                .count()
        };
        assert_eq!(focused(w, cx), 0);
        assert!(app.read(cx).threads[&key].chat.toolbar_focus.len() > 1);
        for _ in 0..160 {
            w.focus_next(cx);
            if focused(w, cx) > 0 {
                break;
            }
        }
        assert_eq!(focused(w, cx), 1);
    });
}

fn delivery_delay(message: &Message, now: i64) -> Option<u64> {
    if message.metadata["waitsForAgent"] != true {
        return None;
    }
    Some((message.created?.timestamp_millis() + 10_000 - now).max(0) as u64)
}

fn approval_excerpt(input: &str) -> Option<String> {
    fn fitting(chars: impl Iterator<Item = char>, rows: usize) -> usize {
        let (mut row, mut col) = (1, 0);
        chars
            .take_while(|&c| {
                if c == '\n' {
                    row += 1;
                    col = 0;
                } else {
                    col += 1;
                    if col > 80 {
                        row += 1;
                        col = 1;
                    }
                }
                row <= rows
            })
            .count()
    }
    if input.chars().nth(fitting(input.chars(), 14)).is_none() {
        return None;
    }
    let first = fitting(input.chars(), 7);
    let last = fitting(input.chars().rev(), 7);
    let total = input.chars().count();
    let head = input.chars().take(first).collect::<String>();
    let tail = input.chars().skip(total - last).collect::<String>();
    Some(format!(
        "{head}\n… {} more characters …\n{tail}",
        total - first - last
    ))
}
#[test]
fn delivery_notice_waits_ten_seconds_and_hidden_permission_input_is_counted() {
    let mut m = Message {
        created: chrono::DateTime::from_timestamp(10, 0).map(|t| t.fixed_offset()),
        metadata: serde_json::json!({"waitsForAgent":true}),
        ..Default::default()
    };
    assert_eq!(delivery_delay(&m, 19_999), Some(1));
    assert_eq!(delivery_delay(&m, 20_000), Some(0));
    assert_eq!(delivery_delay(&m, 20_001), Some(0));
    m.metadata["waitsForAgent"] = false.into();
    assert_eq!(delivery_delay(&m, 30_000), None);
    assert!(approval_excerpt(&"x".repeat(14 * 80)).is_none());
    let s = approval_excerpt(&"💬".repeat(14 * 80 + 4)).unwrap();
    assert!(s.contains("4 more characters") && s.starts_with('💬') && s.ends_with('💬'));
    let s = approval_excerpt(&format!("first{}last", "\n".repeat(14))).unwrap();
    assert!(s.starts_with("first") && s.ends_with("last"));
}

#[derive(Default)]
pub(super) struct CloneTask {
    destination: String,
    agent: bool,
    busy: bool,
    error: String,
    source: Key,
    team: String,
}
fn preferred_space<'a>(spaces: &'a [Space], name: &str, shared: &str) -> Option<&'a Space> {
    [name, shared]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .find_map(|s| {
            spaces
                .iter()
                .find(|w| w.name.trim().to_lowercase() == s.trim().to_lowercase())
        })
        .or_else(|| spaces.first())
}
#[test]
fn clone_prefers_the_source_then_the_shared_name() {
    let spaces = vec![
        Space {
            name: "Observatory".into(),
            ..Default::default()
        },
        Space {
            name: "Field".into(),
            ..Default::default()
        },
    ];
    assert_eq!(
        preferred_space(&spaces, " field ", "Observatory")
            .unwrap()
            .name,
        "Field"
    );
    assert_eq!(
        preferred_space(&spaces, "Missing", "FIELD").unwrap().name,
        "Field"
    );
    assert_eq!(
        preferred_space(&spaces, "", "").unwrap().name,
        "Observatory"
    );
    assert!(preferred_space(&[], "", "").is_none());
}
impl Desktop {
    pub(super) fn open_clone(&mut self, key: Key) {
        let source = self
            .team_shares()
            .iter()
            .find(|w| w.id.as_ref() == Some(&key.space));
        let name = source.and_then(|s| s.name.as_deref()).unwrap_or_default();
        let shared = source.map(sidebar::shared_name).unwrap_or_default();
        if self.cloning.busy {
            self.toast = Some("Cloning…".into());
            return;
        }
        let destination = preferred_space(&self.board.spaces, name, shared)
            .map(|w| w.id.clone())
            .unwrap_or_default();
        self.cloning = CloneTask {
            destination,
            source: key,
            team: self.team().trim_start_matches("/teams/").into(),
            ..Default::default()
        };
        self.popup = Some(Popup::CloneTask);
    }
    pub(super) fn clone_form(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut body = column()
            .gap(px(8.))
            .child(text("Clone to my workspace", 16., 22., p.ink).font_weight(FontWeight::BOLD));
        if self.board.spaces.is_empty() {
            body = body
                .child(text(
                    "You have no workspace to clone into.",
                    12.,
                    16.,
                    p.quiet,
                ))
                .child(
                    button("create-workspace", "Create one", p, cx, |t, _, _| {
                        t.visit("/workspaces/new".into())
                    })
                    .child("Create one"),
                );
        } else {
            body = body.child(text("Workspace", 12., 16., p.quiet));
            let mut options = column()
                .id("clone-destination")
                .max_h(px(224.))
                .overflow_y_scroll();
            for w in &self.board.spaces {
                let id = w.id.clone();
                let selected = id == self.cloning.destination;
                options = options.child(
                    button(
                        format!("clone-{id}"),
                        w.name.clone(),
                        p,
                        cx,
                        move |t, _, _| {
                            if !t.cloning.busy {
                                t.cloning.destination = id.clone()
                            }
                        },
                    )
                    .h(px(32.))
                    .px(px(8.))
                    .aria_selected(selected)
                    .when(selected, |d| d.bg(rgb(p.line)))
                    .child(text(w.name.clone(), 12., 16., p.ink).truncate()),
                );
            }
            body = body
                .child(options)
                .child(text("Assign to", 12., 16., p.quiet));
            let mut choices = row().gap(px(6.));
            for (agent, label) in [(false, "Human"), (true, "Agent")] {
                let selected = self.cloning.agent == agent;
                choices = choices.child(
                    button(label, label, p, cx, move |t, _, _| {
                        if !t.cloning.busy {
                            t.cloning.agent = agent
                        }
                    })
                    .h(px(32.))
                    .flex_1()
                    .justify_center()
                    .aria_selected(selected)
                    .when(selected, |d| d.bg(rgb(p.line)))
                    .child(label),
                );
            }
            body = body.child(choices);
        }
        if !self.cloning.error.is_empty() {
            body = body.child(text(self.cloning.error.clone(), 12., 16., 0xef4444))
        }
        body.child(
            row()
                .justify_end()
                .gap(px(8.))
                .child(
                    button("cancel-clone", "Cancel", p, cx, |t, _, _| t.dismiss())
                        .p(px(8.))
                        .child("Cancel"),
                )
                .when(!self.cloning.destination.is_empty(), |d| {
                    d.child(
                        button("submit-clone", "Clone", p, cx, |t, _, cx| {
                            t.clone_to_workspace(cx)
                        })
                        .p(px(8.))
                        .bg(rgb(p.accent))
                        .text_color(rgb(p.stage))
                        .child(if self.cloning.busy {
                            "Cloning…"
                        } else {
                            "Clone"
                        }),
                    )
                }),
        )
    }
    fn clone_to_workspace(&mut self, cx: &mut Context<Self>) {
        if self.cloning.busy
            || self.cloning.destination.is_empty()
            || self.team() != format!("/teams/{}", self.cloning.team)
        {
            return;
        }
        if self.demo {
            self.cloning.error = "Demo mode · Changes are not sent to a server.".into();
            return;
        }
        let destination = self.cloning.destination.clone();
        let req = client::routes::post_teams_team_id_tasks_task_id_clone(
            &self.cloning.team,
            &self.cloning.source.id,
            &client::routes::PostTeamsTeamIdTasksTaskIdCloneBody {
                workspace_id: Some(destination.clone()),
                assignee: Some(if self.cloning.agent { "agent" } else { "human" }.into()),
                ..Default::default()
            },
        );
        let key = self.cloning.source.clone();
        self.cloning.busy = true;
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move { req.send(&api).await },
            move |t, result, _| {
                if t.cloning.source != key || !t.cloning.busy {
                    return;
                }
                t.cloning.busy = false;
                let active = t.popup == Some(Popup::CloneTask);
                match result {
                    Ok(reply) => {
                        if active {
                            t.dismiss();
                            if let Some(copy) = reply.task
                                && let Some(id) = copy.id
                            {
                                let workspace = copy.workspace_id.unwrap_or(destination);
                                t.visit(format!("/workspaces/{workspace}/tasks/{id}"))
                            }
                        }
                        t.toast = Some("Task cloned".into())
                    }
                    Err(e) if active => t.cloning.error = e.to_string(),
                    Err(e) => t.toast = Some(e.to_string()),
                }
            },
        )
    }
}

fn held_machine(
    machines: &[client::routes::MachineView],
    sessions: &[client::routes::SessionView],
) -> Option<(String, String)> {
    let ready =
        |m: &&client::routes::MachineView| m.enabled == Some(true) && m.online == Some(true);
    let mut held = machines
        .iter()
        .filter(ready)
        .filter(|m| m.needs_confirmation == Some(true) && m.id.is_some());
    let current = held.clone().find(|m| {
        sessions.iter().any(|s| {
            s.machine_id == m.id && matches!(s.status.as_deref(), Some("starting" | "running"))
        })
    });
    let m = current.or_else(|| {
        if machines
            .iter()
            .filter(ready)
            .any(|m| m.needs_confirmation != Some(true))
        {
            None
        } else {
            held.next()
        }
    })?;
    Some((
        m.id.clone()?,
        m.name
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| m.hostname.clone())
            .unwrap_or_default(),
    ))
}
#[test]
fn prefer_held_session_to_other_available_machines() {
    use client::routes::{MachineView, SessionView};
    let a = MachineView {
        id: Some("a".into()),
        hostname: Some("desk".into()),
        online: Some(true),
        enabled: Some(true),
        needs_confirmation: Some(true),
        ..Default::default()
    };
    let machines = [
        a.clone(),
        MachineView {
            id: Some("b".into()),
            needs_confirmation: Some(false),
            ..a
        },
    ];
    let s = SessionView {
        status: Some("running".into()),
        machine_id: Some("a".into()),
        ..Default::default()
    };
    assert!(held_machine(&machines, &[]).is_none());
    assert_eq!(held_machine(&machines[..1], &[]).unwrap().1, "desk");
    assert_eq!(held_machine(&machines, &[s]).unwrap().0, "a");
}

#[gpui::test]
fn a_card_dispatches_its_model_and_rejects_stale_or_read_only_input(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.update(|w,cx|{
        w.draw(cx).clear(cx);
        app.update(cx,|d,cx|{
            let rx=d.connection.record_commands();
            let submit=||Action::Card(Interaction::Submit{surface:"form".into(),component:"ok".into(),name:"save".into(),context:serde_json::json!({"item":12}),message:"Save".into(),model:serde_json::json!({"choice":"blue"})});
            d.interact(&key,"1",submit(),w,cx);
            let Ok(Command::Card(k,body))=rx.try_recv() else {panic!("missing action")};
            assert_eq!(k,key);
            assert_eq!(body,serde_json::json!({"messageId":"1","surfaceId":"form","sourceComponentId":"ok","name":"save","context":{"item":12},"userMessage":"Save","dataModel":{"choice":"blue"}}));
            let m=&mut d.threads.get_mut(&key).unwrap().messages[1];
            m.metadata=serde_json::json!({"type":"elicitation_request","status":"pending"});
            m.request="ask".into();
            d.interact(&key,"1",submit(),w,cx);
            let Ok(Command::Change(k,Change::Elicit(id,action,Some(data))))=rx.try_recv() else {panic!("missing answer")};
            assert!(k==key && id=="ask" && action=="accept" && data["dataModel"]["choice"]=="blue");
            d.interact(&key,"missing",submit(),w,cx);
            d.board.archived.insert(key.space.clone());
            d.interact(&key,"1",submit(),w,cx);
            d.board.archived.clear();
            d.connection.team_id="team".into();
            d.interact(&key,"1",submit(),w,cx);
            assert!(rx.try_recv().is_err());
        });
    });
}

pub(super) struct TitleEdit {
    key: Key,
    field: Entity<ui::editor::Editor>,
}

fn title_open(
    created: Option<chrono::DateTime<chrono::FixedOffset>>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    created.is_some_and(|created| now.signed_duration_since(created) <= chrono::Duration::days(7))
}

fn limited_title(s: &str) -> &str {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        n += c.len_utf16();
        if n > 200 {
            return &s[..i];
        }
    }
    s
}

impl Desktop {
    fn edit_title(
        &mut self,
        key: Key,
        narrow: bool,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.board.task(&key) else {
            return;
        };
        let field = cx.new(|cx| {
            let mut editor = ui::editor::Editor::new(ui::editor::Mode::Field, "Task title", p, cx);
            editor.inline = Some(ui::editor::Inline {
                size: if narrow { 17. } else { 19. },
                line: 25.,
                height: 25.,
                weight: FontWeight::BLACK,
            });
            editor.unframed();
            editor.set_value(&task.title, cx);
            editor.select_all(cx);
            editor
        });
        cx.subscribe(&field, |_, field, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Changed) {
                let s = field.read(cx).value();
                let short = limited_title(s);
                if short != s {
                    let short = short.to_string();
                    field.update(cx, |e, cx| e.set_value(&short, cx));
                }
            }
        })
        .detach();
        let handle = field.focus_handle(cx);
        self.title_edit = Some(TitleEdit { key, field });
        w.focus(&handle, cx);
        cx.notify();
    }
    fn finish_title(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.title_edit.take() else {
            return;
        };
        let title = limited_title(edit.field.read(cx).value()).trim();
        if !title.is_empty()
            && let Some(task) = self.board.task(&edit.key)
            && task.title != title
        {
            if self.demo {
                if let Some(t) = self.board.tasks.iter_mut().find(|t| t.key == edit.key) {
                    t.title = title.into();
                }
            } else {
                self.dispatch(Command::Change(edit.key, Change::Rename(title.into())));
            }
        }
        cx.notify();
    }
}
#[test]
fn rename_window_and_input_limit_match_the_title_field() {
    let now = chrono::Utc::now();
    assert!(!title_open(None, now));
    let created = (now - chrono::Duration::days(7)).fixed_offset();
    assert!(title_open(Some(created), now));
    assert!(!title_open(
        Some(created),
        now + chrono::Duration::milliseconds(1)
    ));
    let s = "é".repeat(199);
    assert_eq!(limited_title(&format!("{s}😀")), s);
    assert_eq!(limited_title(&"😀".repeat(101)), "😀".repeat(100));
    assert_eq!(limited_title("abc"), "abc");
}

#[gpui::test]
fn title_edits_cancel_commit_and_save_on_blur(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w3/t3";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let title = |d: &Desktop| d.board.task(&key).unwrap().title.clone();
    let initial = cx.update(|_, cx| title(app.read(cx)));
    for (keys, want) in [
        ("x escape", initial.as_str()),
        ("a b enter", "ab"),
        ("c d tab", "cd"),
        ("m n", "mn"),
    ] {
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            app.update(cx, |t, cx| {
                t.edit_title(key.clone(), false, theme::LIGHT, w, cx)
            });
            w.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(keys);
        if keys == "m n" {
            cx.update(|w, cx| w.blur(cx));
        }
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(title(app.read(cx)), want);
            assert!(app.read(cx).title_edit.is_none());
        });
    }
}

#[gpui::test]
fn a_file_dropped_on_the_conversation_joins_the_reply(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(720.)));
    cx.update(|w, cx| {
        app.update(cx, |d, cx| {
            let space = d.board.spaces.iter_mut().find(|s| s.id == key.space);
            space.unwrap().connected = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    let zone = cx.debug_bounds("task-drop").unwrap();
    // High in the pane, well away from the message box.
    let position = zone.origin + gpui::point(px(40.), px(40.));
    let paths = gpui::ExternalPaths(
        [std::path::PathBuf::from("/tmp/a.txt")]
            .into_iter()
            .collect(),
    );
    cx.simulate_event(gpui::FileDropEvent::Entered { position, paths });
    cx.simulate_event(gpui::FileDropEvent::Submit { position });
    cx.run_until_parked();
    app.read_with(cx, |d, _| {
        let names: Vec<_> = d.threads[&key].uploads.iter().map(Upload::name).collect();
        assert_eq!(names, ["a.txt"]);
    });
}
