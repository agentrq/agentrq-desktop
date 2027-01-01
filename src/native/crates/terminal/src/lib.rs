// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native session view. Supply a fresh authenticated socket URL per attempt.
mod session;
use core::prelude::v1::test;
use gpui::{prelude::*, *};
pub use session::Status;
use session::{Command, Snapshot};
use std::{cell::Cell, rc::Rc, sync::mpsc};

const LIGHT: [u32; 16] = [
    0x3f3f46, 0xb91c1c, 0x15803d, 0xb45309, 0x1d4ed8, 0x7e22ce, 0x0e7490, 0x52525b, 0x71717a,
    0xdc2626, 0x166534, 0x92400e, 0x2563eb, 0x9333ea, 0x155e75, 0x18181b,
];
const DARK: [u32; 16] = [
    0x27272a, 0xf87171, 0x4ade80, 0xfbbf24, 0x60a5fa, 0xc084fc, 0x22d3ee, 0xd4d4d8, 0x52525b,
    0xfca5a5, 0x86efac, 0xfcd34d, 0x93c5fd, 0xd8b4fe, 0x67e8f9, 0xfafafa,
];
fn color(c: vt100::Color, default: u32, dark: bool) -> u32 {
    use vt100::Color::*;
    match c {
        Default => default,
        Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
        Idx(n @ 0..16) => (if dark { DARK } else { LIGHT })[n as usize],
        Idx(n @ 232..) => 0x010101 * (8 + 10 * (n as u32 - 232)),
        Idx(n) => {
            let i = n - 16;
            let v = |x: u8| [0, 95, 135, 175, 215, 255][x as usize];
            u32::from_be_bytes([0, v(i / 36), v(i / 6 % 6), v(i % 6)])
        }
    }
}
fn luminance(rgb: u32) -> f32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    let linear = |channel: u8| {
        let c = channel as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}
fn contrast(mut ink: u32, paper: u32, minimum: f32) -> u32 {
    let bg = luminance(paper) + 0.05;
    let target = if bg > 0.225 { 0 } else { 255 };
    for _ in 0..64 {
        let fg = luminance(ink) + 0.05;
        if fg.max(bg) / fg.min(bg) >= minimum {
            break;
        }
        let blend = |v: u8| ((v as u16 * 9 + target + if target == 0 { 0 } else { 9 }) / 10) as u8;
        ink = u32::from_be_bytes(ink.to_be_bytes().map(blend)) & 0xffffff;
    }
    ink
}
fn key(k: &Keystroke, application: bool) -> Option<String> {
    keys(k, application, cfg!(target_os = "macos"))
}
fn keys(k: &Keystroke, application: bool, mac: bool) -> Option<String> {
    let m = k.modifiers;
    // The keys with an xterm sequence of their own, which carries the
    // modifiers inside it.
    let code = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    let letter = match k.key.as_str() {
        "up" => Some('A'),
        "down" => Some('B'),
        "right" => Some('C'),
        "left" => Some('D'),
        "home" => Some('H'),
        "end" => Some('F'),
        "f1" => Some('P'),
        "f2" => Some('Q'),
        "f3" => Some('R'),
        "f4" => Some('S'),
        _ => None,
    };
    if let Some(end) = letter {
        return Some(match code {
            1 if application || k.key.starts_with('f') => format!("\x1bO{end}"),
            1 => format!("\x1b[{end}"),
            _ => format!("\x1b[1;{code}{end}"),
        });
    }
    let number = match k.key.as_str() {
        // With Shift or Control it is the system's paste and copy.
        "insert" if m.shift || m.control => return None,
        "insert" => Some(2),
        "delete" => Some(3),
        "pageup" => Some(5),
        "pagedown" => Some(6),
        "f5" => Some(15),
        "f6" => Some(17),
        "f7" => Some(18),
        "f8" => Some(19),
        "f9" => Some(20),
        "f10" => Some(21),
        "f11" => Some(23),
        "f12" => Some(24),
        _ => None,
    };
    if let Some(number) = number {
        return Some(match code {
            1 => format!("\x1b[{number}~"),
            _ => format!("\x1b[{number};{code}~"),
        });
    }
    let value = match k.key.as_str() {
        "escape" => "\x1b",
        "enter" | "return" => "\r",
        "tab" if m.shift => "\x1b[Z",
        "tab" => "\t",
        "backspace" => "\x7f",
        "space" => " ",
        s if m.control && s.len() == 1 && s.is_ascii() => {
            return Some(((s.as_bytes()[0] & 31) as char).to_string());
        }
        _ if m.platform => return None,
        // Option composes on a Mac: many layouts have @, [ or | nowhere else.
        // The web's terminal sends the composed character as it is, too.
        _ if mac && m.alt => return k.key_char.clone().filter(|s| !s.is_empty()),
        s => k
            .key_char
            .as_deref()
            .or_else(|| (s.chars().count() == 1).then_some(s))?,
    };
    Some(if m.alt {
        format!("\x1b{value}")
    } else {
        value.into()
    })
}
fn paste(text: &str, bracket: bool) -> String {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracket {
        format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', ""))
    } else {
        text
    }
}
type Pos = (usize, usize);
fn selected(s: &Snapshot, (a, b): (Pos, Pos)) -> String {
    let ((r, c), (y, x)) = (a.min(b), a.max(b));
    let mut text = String::new();
    for (i, line) in s.cells.iter().enumerate().take(y.saturating_add(1)).skip(r) {
        let start = text.len();
        for (j, cell) in line.iter().enumerate() {
            if (i, j) < (r, c) || (i, j) > (y, x) {
                continue;
            }
            if !cell.has_contents() && !cell.is_wide_continuation() {
                text.push(' ');
            } else {
                text.push_str(cell.contents())
            }
        }
        if i == y || !s.wrapped[i] {
            text.truncate(start + text[start..].trim_end().len());
            if i < y {
                text.push('\n')
            }
        }
    }
    text
}

#[gpui::test]
fn login_prompt_includes_the_whole_screen(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Terminal::offline(false, true, cx));
    view.read_with(cx, |term, _| {
        assert_eq!(term.login_prompt().trim_end(), "✓ Observatory\n$")
    });
}

fn thumb(height: f32, rows: usize, history: usize, offset: usize) -> (f32, f32) {
    let len = (height * rows as f32 / (history + rows) as f32)
        .max(18.)
        .min(height);
    let travel = height - len;
    (
        travel * history.saturating_sub(offset) as f32 / history.max(1) as f32,
        len,
    )
}
fn offset(y: f32, travel: f32, history: usize) -> usize {
    ((1. - y / travel.max(1.)).clamp(0., 1.) * history as f32).round() as usize
}
#[core::prelude::v1::test]
fn scroll_positions() {
    assert_eq!(thumb(100., 24, 0, 0), (0., 100.));
    assert_eq!(thumb(100., 24, 24, 12), (25., 50.));
    assert_eq!(thumb(100., 24, 5000, 5000), (0., 18.));
    assert_eq!(offset(-2., 50., 24), 24);
    assert_eq!(offset(25., 50., 24), 12);
    assert_eq!(offset(60., 50., 24), 0);
}
/// A focusable terminal backed by a worker that owns its parser and socket.
pub struct Terminal {
    drag: Option<f32>,
    blink: usize,
    tx: mpsc::Sender<Command>,
    frame: Rc<Snapshot>,
    focus: FocusHandle,
    _keys: Subscription,
    _frames: Task<()>,
    selection: Option<(Pos, Pos)>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    dark: bool,
}
// A queued UI callback may outlive the view. Once its worker has exited
// there is no session to receive input, resize or scroll commands.
fn dispatch(tx: &mpsc::Sender<Command>, command: Command) {
    let _ = tx.send(command);
}

impl Terminal {
    /// Request a fresh authenticated socket URL on each connection attempt.
    pub fn connect(
        dark: bool,
        url: impl FnMut() -> Option<String> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new(dark, Some(Box::new(url)), false, cx)
    }
    /// Create a disconnected terminal or an interactive local demo.
    pub fn offline(dark: bool, demo: bool, cx: &mut Context<Self>) -> Self {
        Self::new(dark, None, demo, cx)
    }
    fn new(dark: bool, url: Option<session::Ticket>, demo: bool, cx: &mut Context<Self>) -> Self {
        let mut p = session::parser();
        let status = if demo {
            p.process("\x1b[32m✓\x1b[0m Observatory\r\n$ ".as_bytes());
            Status::Live
        } else if url.is_some() {
            Status::Connecting
        } else {
            Status::Offline
        };
        let frame = Snapshot::capture(&p, status);
        let (tx, mut frames) = session::start(p, status, url);
        let focus = cx.focus_handle().tab_stop(true);
        let weak = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if let Some(view) = weak
                .upgrade()
                .filter(|v| v.read(cx).focus.is_focused(window))
            {
                cx.stop_propagation();
                window.prevent_default();
                let key = &event.keystroke;
                if key.key == "f6"
                    && !key.modifiers.control
                    && !key.modifiers.platform
                    && !key.modifiers.alt
                {
                    if key.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    if view.read(cx).focus.is_focused(window) {
                        window.blur(cx);
                    }
                    return;
                }
                view.update(cx, |this, cx| this.input(key, cx));
            }
        });
        // The parser already limits snapshots to one per 16 ms. Sleep until
        // it publishes one instead of polling even an idle or hidden session.
        let deterministic = cx.is_test();
        let updates = cx.spawn(async move |weak, cx| {
            loop {
                let frame = if deterministic {
                    // GPUI's virtual clock forbids a worker thread waking its
                    // scheduler. Drain on that clock without registering a waker.
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(16))
                        .await;
                    match frames.try_recv() {
                        Ok(frame) => frame,
                        Err(tokio::sync::mpsc::error::TryRecvError::Empty) => continue,
                        Err(_) => break,
                    }
                } else if let Some(frame) = frames.recv().await {
                    frame
                } else {
                    break;
                };
                if weak
                    .update(cx, |this, cx| {
                        this.frame = Rc::new(frame);
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            _frames: updates,
            drag: None,
            blink: 0,
            tx,
            frame: Rc::new(frame),
            focus,
            _keys: keys,
            selection: None,
            bounds: Default::default(),
            dark,
        }
    }
    /// Queue raw terminal output for the parser.
    pub fn feed(&self, bytes: &[u8]) {
        dispatch(&self.tx, Command::Feed(bytes.to_vec()));
    }
    /// Whether the worker has seen an authentication failure.
    pub fn needs_auth(&self) -> bool {
        self.frame.auth
    }
    /// Return the connection state of the displayed frame.
    pub fn status(&self) -> Status {
        self.frame.status
    }
    /// Refresh the grid when the window theme changes.
    pub fn set_dark(&mut self, dark: bool, cx: &mut Context<Self>) {
        if dark != self.dark {
            self.dark = dark;
            cx.notify()
        }
    }
    fn input(&mut self, k: &Keystroke, cx: &mut Context<Self>) {
        let clip = k.modifiers.platform || k.modifiers.control && k.modifiers.shift;
        if k.key == "c"
            && (clip || k.modifiers.control && self.selection.is_some_and(|(a, b)| a != b))
        {
            if let Some(pair) = self.selection.take() {
                ui::copy::write(selected(&self.frame, pair), cx);
                cx.notify()
            }
            return;
        }
        if self.status() != Status::Live {
            return;
        }
        let bytes = if k.key == "v" && (clip || k.modifiers.control) {
            cx.read_from_clipboard()
                .and_then(|v| v.text())
                .map(|v| paste(&v, self.frame.paste))
        } else {
            key(k, self.frame.application)
        };
        if let Some(bytes) = bytes {
            self.blink = self.blink.wrapping_add(1);
            self.selection = None;
            dispatch(&self.tx, Command::Input(bytes));
        }
    }
}
impl Focusable for Terminal {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Terminal {
    fn grid(&self, bg: u32, fg: u32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let dark = self.dark;
        let ts = cx.text_system();
        let w = f32::from(ts.layout_width(
            ts.resolve_font(&font(ui::fonts::MONO)),
            ui::scale::px(13.),
            'M',
        ))
        .round()
        .max(1.);
        let h = f32::from(ui::scale::px(16.));
        let bounds = self.bounds.clone();
        let tx = self.tx.clone();
        let pos = {
            let bounds = bounds.clone();
            move |p: Point<Pixels>| {
                let d = p - bounds.get().origin;
                ((f32::from(d.y) / h) as usize, (f32::from(d.x) / w) as usize)
            }
        };
        let grid = div()
            .relative()
            .flex_1()
            .overflow_hidden()
            .font_family(ui::fonts::MONO)
            .text_size(ui::scale::px(13.))
            .line_height(px(h))
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, _, _| {
                        if bounds.replace(b).size != b.size {
                            let rows = (f32::from(b.size.height) / h) as u16;
                            let cols = ((f32::from(b.size.width) - 10.) / w) as u16;
                            dispatch(&tx, Command::Size(rows.clamp(1, 512), cols.clamp(2, 1024)));
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let pos = pos.clone();
                    move |this, e: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        let bounds = this.bounds.get();
                        this.drag = None;
                        if e.position.x >= bounds.right() - px(10.) && this.frame.history > 0 {
                            let y = f32::from(e.position.y - bounds.origin.y);
                            let height = f32::from(bounds.size.height);
                            let (top, len) = thumb(
                                height,
                                this.frame.cells.len(),
                                this.frame.history,
                                this.frame.offset,
                            );
                            let grab = if (top..top + len).contains(&y) {
                                y - top
                            } else {
                                len / 2.
                            };
                            this.drag = Some(grab);
                            this.selection = None;
                            dispatch(
                                &this.tx,
                                Command::Offset(offset(y - grab, height - len, this.frame.history)),
                            );
                            return;
                        }
                        let p = pos(e.position);
                        this.selection = Some((p, p));
                        cx.notify()
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && let Some(grab) = this.drag
                {
                    let bounds = this.bounds.get();
                    let height = f32::from(bounds.size.height);
                    let (_, len) = thumb(height, this.frame.cells.len(), this.frame.history, 0);
                    let y = f32::from(e.position.y - bounds.origin.y);
                    dispatch(
                        &this.tx,
                        Command::Offset(offset(y - grab, height - len, this.frame.history)),
                    );
                } else if e.dragging()
                    && let Some((a, _)) = this.selection
                {
                    this.selection = Some((a, pos(e.position)));
                    cx.notify()
                }
            }))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let n = f32::from(e.delta.pixel_delta(px(16.)).y) / 16.;
                dispatch(&this.tx, Command::Scroll(n.round() as i32));
                this.selection = None;
                cx.stop_propagation()
            }));
        // Paint the visible grid in one pass. Cache each styled glyph once
        // per frame and keep double-width and combining cells on the VT grid.
        let snapshot = self.frame.clone();
        let selection = self.selection;
        let focused = self.focus.is_focused(window);
        let blink = self.blink;
        grid.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let mut glyphs = std::collections::HashMap::new();
                    for (r, line) in snapshot.cells.iter().enumerate() {
                        for (c, cell) in line.iter().enumerate() {
                            if cell.is_wide_continuation() {
                                continue;
                            }

                            let selected = selection.is_some_and(|(a, b)| {
                                a != b && (a.min(b)..=a.max(b)).contains(&(r, c))
                            });
                            let mut ink = color(cell.fgcolor(), fg, dark);
                            let mut paper = color(cell.bgcolor(), bg, dark);
                            if cell.inverse() {
                                std::mem::swap(&mut ink, &mut paper)
                            }
                            let origin = bounds.origin + point(px(c as f32 * w), px(r as f32 * h));
                            let area = Bounds::new(
                                origin,
                                size(px(if cell.is_wide() { 2. * w } else { w }), px(h)),
                            );
                            if paper != bg {
                                window.paint_quad(fill(area, rgb(paper)))
                            }
                            if selected {
                                window.paint_quad(fill(
                                    area,
                                    rgba(if dark { 0xe4e4e740 } else { 0x27272a2e }),
                                ))
                            }
                            if !cell.has_contents() && !cell.underline() {
                                continue;
                            }
                            let text = if cell.has_contents() {
                                cell.contents()
                            } else {
                                " "
                            };
                            let key = (
                                text,
                                ink,
                                cell.bold(),
                                cell.italic(),
                                cell.underline(),
                                cell.dim(),
                                paper,
                            );
                            let glyph = glyphs.entry(key).or_insert_with(|| {
                                let mut face = font(ui::fonts::MONO);
                                if cell.bold() {
                                    face = face.bold()
                                }
                                if cell.italic() {
                                    face = face.italic()
                                }
                                let ink = if dark {
                                    ink
                                } else {
                                    contrast(ink, paper, if cell.dim() { 2.25 } else { 4.5 })
                                };
                                let run = TextRun {
                                    len: text.len(),
                                    font: face,
                                    color: rgb(ink)
                                        .opacity(if cell.dim() { 0.65 } else { 1. })
                                        .into(),
                                    underline: cell.underline().then_some(UnderlineStyle {
                                        thickness: px(1.),
                                        color: None,
                                        wavy: false,
                                    }),
                                    ..Default::default()
                                };
                                window.text_system().shape_line(
                                    text.to_owned().into(),
                                    ui::scale::px(13.),
                                    &[run],
                                    None,
                                )
                            });
                            // Keep drawing the rest of the grid if a single glyph fails.
                            let _ = glyph.paint(origin, px(h), TextAlign::Left, None, window, cx);
                        }
                    }
                    if let Some((r, c)) =
                        snapshot.cursor.filter(|_| snapshot.status == Status::Live)
                    {
                        let origin = bounds.origin + point(px(c as f32 * w), px(r as f32 * h));
                        if focused {
                            let cursor = Bounds::new(origin, size(px(1.), px(h)));
                            if ui::motion::Cadence::Cursor(blink)
                                .phase(cursor, window, cx)
                                .is_multiple_of(2)
                            {
                                window.paint_quad(fill(cursor, rgb(fg)));
                            }
                        } else {
                            window.paint_quad(outline(
                                Bounds::new(origin, size(px(w), px(h))),
                                rgb(fg),
                                gpui::BorderStyle::Solid,
                            ));
                        }
                    }
                    if snapshot.history > 0 {
                        let (top, len) = thumb(
                            f32::from(bounds.size.height),
                            snapshot.cells.len(),
                            snapshot.history,
                            snapshot.offset,
                        );
                        let origin = point(bounds.right() - px(10.), bounds.origin.y + px(top));
                        window.paint_quad(
                            fill(Bounds::new(origin, size(px(10.), px(len))), rgb(0x3f3f46))
                                .corner_radii(px(5.)),
                        );
                    }
                },
            )
            .absolute()
            .size_full(),
        )
    }
}
impl Render for Terminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.dark;
        let (bg, fg, edge, bar, dot, label) = if dark {
            (0x09090b, 0xe4e4e7, 0x27272a, 0x111113, 0x3f3f46, 0xa1a1aa)
        } else {
            (0xfafafa, 0x27272a, 0xe4e4e7, 0xf4f4f5, 0xd4d4d8, 0x71717a)
        };
        let compact = window.viewport_size().width < ui::scale::px(768.);
        let grid = self.grid(bg, fg, window, cx);
        let status = match self.status() {
            Status::Live => "LIVE",
            Status::Offline => "OFFLINE",
            Status::Connecting => "CONNECTING",
            Status::Reconnecting => "RECONNECTING",
            Status::Ended => "SESSION ENDED",
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .id("terminal")
            .role(Role::Group)
            .aria_label(format!("Terminal, {status}"))
            .aria_description("F6 moves to the next control. Shift+F6 moves back.")
            .when(window.is_a11y_active(), |d| {
                d.aria_value(
                    selected(&self.frame, ((0, 0), (self.frame.cells.len(), 0)))
                        .trim_end()
                        .to_owned(),
                )
            })
            .track_focus(&self.focus)
            .focus_visible(|d| d.border_color(rgb(0x3584e4)))
            .bg(rgb(bg))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(edge))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .h(px(33.))
                    .flex_none()
                    .border_b_1()
                    .border_color(rgb(edge))
                    .bg(rgb(bar))
                    .children(
                        (0..3).map(|_| div().size(px(10.)).mr(px(6.)).rounded_full().bg(rgb(dot))),
                    )
                    .child(
                        div()
                            .size(px(8.))
                            .ml(px(2.))
                            .mr(px(8.))
                            .rounded_full()
                            .bg(rgb(if self.status() == Status::Live {
                                0x00bc7d
                            } else {
                                dot
                            })),
                    )
                    .child(
                        div()
                            .text_color(rgb(label))
                            .text_size(px(11.))
                            .font_weight(FontWeight::BLACK)
                            .child(status),
                    )
                    .when_some(self.selection.filter(|(a, b)| a != b), |d, pair| {
                        let p = if dark {
                            ui::theme::DARK
                        } else {
                            ui::theme::LIGHT
                        };
                        d.child(
                            ui::copy::button(
                                "copy-selection",
                                "Copy selection",
                                selected(&self.frame, pair),
                                p,
                            )
                            .size(px(22.))
                            .ml(px(8.))
                            .ink(label),
                        )
                    })
                    .when(!self.frame.viewers.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_right()
                                .text_size(px(11.))
                                .font_weight(FontWeight::BLACK)
                                .text_color(rgb(if dark { 0xffb900 } else { 0xbb4d00 }))
                                .flex()
                                .justify_end()
                                .child(
                                    ui::rows::letterspaced("SHARED WITH", 1.1)
                                        .flex_none()
                                        .mr(px(5.)),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .child(self.frame.viewers.to_uppercase()),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .py(px(6.))
                    .px(px(if compact { 8. } else { 12. }))
                    .child(grid),
            )
    }
}
#[core::prelude::v1::test]
fn input_modes() {
    for (name, bytes) in [
        ("escape", "\x1b"),
        ("ctrl-c", "\x03"),
        ("tab", "\t"),
        ("enter", "\r"),
        ("up", "\x1b[A"),
        ("down", "\x1b[B"),
        ("right", "\x1b[C"),
        ("left", "\x1b[D"),
        ("x", "x"),
    ] {
        assert_eq!(
            key(&Keystroke::parse(name).unwrap(), false).as_deref(),
            Some(bytes)
        );
    }
    assert_eq!(
        key(&Keystroke::parse("left").unwrap(), true).unwrap(),
        "\x1bOD"
    );
    for (name, bytes) in [
        ("pageup", "\x1b[5~"),
        ("pagedown", "\x1b[6~"),
        ("insert", "\x1b[2~"),
        ("delete", "\x1b[3~"),
        ("f1", "\x1bOP"),
        ("f2", "\x1bOQ"),
        ("f3", "\x1bOR"),
        ("f6", "\x1b[17~"),
        ("f7", "\x1b[18~"),
        ("f8", "\x1b[19~"),
        ("f9", "\x1b[20~"),
        ("f11", "\x1b[23~"),
        ("f4", "\x1bOS"),
        ("f5", "\x1b[15~"),
        ("f10", "\x1b[21~"),
        ("f12", "\x1b[24~"),
        ("ctrl-left", "\x1b[1;5D"),
        ("shift-home", "\x1b[1;2H"),
        ("alt-right", "\x1b[1;3C"),
        ("shift-f1", "\x1b[1;2P"),
        ("ctrl-pageup", "\x1b[5;5~"),
        ("alt-x", "\x1bx"),
        ("alt-enter", "\x1b\r"),
    ] {
        assert_eq!(
            keys(&Keystroke::parse(name).unwrap(), false, false).as_deref(),
            Some(bytes),
            "{name}"
        );
    }
    let mut at = Keystroke::parse("alt-l").unwrap();
    at.key_char = Some("@".into());
    assert_eq!(keys(&at, false, true).as_deref(), Some("@"));
    assert_eq!(keys(&at, false, false).as_deref(), Some("\x1b@"));
    at.key_char = Some(String::new());
    assert_eq!(keys(&at, false, true), None);
    let enter = Keystroke::parse("alt-enter").unwrap();
    assert_eq!(keys(&enter, false, true).as_deref(), Some("\x1b\r"));
    for name in ["shift-insert", "ctrl-insert"] {
        assert_eq!(key(&Keystroke::parse(name).unwrap(), false), None, "{name}");
    }
    assert_eq!(paste("a\r\nb\nc", false), "a\rb\rc");
    assert_eq!(paste("hi\x1b", true), "\x1b[200~hi\x1b[201~");
}
#[core::prelude::v1::test]
fn cell_modes_and_selection() {
    let mut p = session::parser();
    p.process(b"abc\r\ndef\x1b[?2004h\x1b[?1h");
    let s = Snapshot::capture(&p, Status::Live);
    assert!(s.application && s.paste);
    assert_eq!(selected(&s, ((1, 1), (0, 1))), "bc\nde");
    p.process(&[b'x'; 90]);
    let wrapped = Snapshot::capture(&p, Status::Live);
    assert_eq!(selected(&wrapped, ((1, 78), (2, 2))), "xxxxx");
    assert_eq!(selected(&wrapped, ((2, 2), (1, 78))), "xxxxx");
    assert_eq!(color(vt100::Color::Idx(1), 0, false), 0xb91c1c);
    assert_eq!(color(vt100::Color::Idx(1), 0, true), 0xf87171);
    assert_eq!(color(vt100::Color::Idx(231), 0, true), 0xffffff);
    assert_eq!(color(vt100::Color::Idx(232), 0, true), 0x080808);
}

/// Install the signed-in profile on the app, and remove it on logout.
#[derive(Clone)]
pub struct SessionClient(pub client::api::Api);
impl Global for SessionClient {}
fn socket_url(server: &str, id: &str, ticket: &str) -> Option<String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) || ticket.is_empty() {
        return None;
    }
    let mut url = url::Url::parse(server).ok()?;
    let scheme = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        _ => return None,
    };
    url.set_scheme(scheme).ok()?;
    // A self-hosted server can live under a path of its own.
    let base = url.path().trim_end_matches('/').to_owned();
    url.set_path(&format!("{base}/api/v1/sessions/{id}/terminal"));
    url.query_pairs_mut().clear().append_pair("ticket", ticket);
    Some(url.into())
}
impl Terminal {
    /// A login uses a private terminal with no visible grid. Keep long links intact.
    pub fn login(api: client::api::Api, id: String, cx: &mut Context<Self>) -> Self {
        let term = Self::with_ticket(api, id, false, cx);
        dispatch(&term.tx, Command::Size(40, 1000));
        term
    }
    /// Read all visible login output, preserving wrapped links.
    pub fn login_prompt(&self) -> String {
        selected(&self.frame, ((0, 0), (usize::MAX, usize::MAX)))
    }
    /// Queue one control-free line if the session is live.
    pub fn submit_login(&self, line: &str) -> bool {
        self.status() == Status::Live
            && !line.contains(char::is_control)
            && self.tx.send(Command::Input(format!("{line}\r"))).is_ok()
    }
    fn with_ticket(api: client::api::Api, id: String, dark: bool, cx: &mut Context<Self>) -> Self {
        Self::connect(
            dark,
            move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .ok()?;
                let result = rt
                    .block_on(client::routes::post_sessions_id_terminal_ticket(&id).send(&api))
                    .ok()?;
                socket_url(api.server(), &id, result.ticket.as_deref()?)
            },
            cx,
        )
    }
    /// Use the signed-in profile for a remote terminal or fall back to an offline view.
    pub fn session(id: String, dark: bool, demo: bool, cx: &mut Context<Self>) -> Self {
        if !demo && let Some(SessionClient(api)) = cx.try_global::<SessionClient>().cloned() {
            return Self::with_ticket(api, id, dark, cx);
        }
        Self::offline(dark, demo, cx)
    }
    /// End the demo locally or request remote deletion before disconnecting.
    pub fn stop(&self, id: String, demo: bool, cx: &App) {
        if demo {
            dispatch(&self.tx, Command::End);
        } else if let Some(SessionClient(api)) = cx.try_global::<SessionClient>().cloned() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    && rt
                        .block_on(client::routes::delete_sessions_id(&id).send(&api))
                        .is_ok()
                {
                    dispatch(&tx, Command::End);
                }
            });
        }
    }
}
#[core::prelude::v1::test]
fn endpoint() {
    assert_eq!(
        socket_url("https://example.org", "s1", "a&b").unwrap(),
        "wss://example.org/api/v1/sessions/s1/terminal?ticket=a%26b"
    );
    for server in ["http://example.org/base", "http://example.org/base/"] {
        assert_eq!(
            socket_url(server, "s1", "a").unwrap(),
            "ws://example.org/base/api/v1/sessions/s1/terminal?ticket=a"
        );
    }
    assert!(socket_url("https://example.org", "../", "x").is_none());
    assert!(socket_url("https://example.org", "s", "").is_none());
}
#[core::prelude::v1::test]
fn contrast_preserves_readable_ink() {
    assert_eq!(contrast(0x15803d, 0xfafafa, 4.5), 0x15803d);
    assert!(luminance(contrast(0xffffff, 0xffffff, 4.5)) < 0.184);
    assert!(luminance(contrast(0, 0, 4.5)) >= 0.175);
}
#[gpui::test]
fn focus_preempts_shortcuts(cx: &mut TestAppContext) {
    gpui::actions!(test_terminal, [Close]);
    let fired = Rc::new(Cell::new(false));
    let flag = fired.clone();
    cx.update(|app| {
        app.bind_keys([KeyBinding::new("ctrl-w", Close, None)]);
        app.on_action(move |_: &Close, _| flag.set(true));
    });
    let (view, cx) = cx.add_window_view(|_, cx| Terminal::offline(false, true, cx));
    cx.update(|w, app| {
        w.focus(&view.read(app).focus.clone(), app);
        w.draw(app).clear(app)
    });
    cx.simulate_keystrokes("ctrl-w escape tab ctrl-w");
    assert!(!fired.get());
    cx.simulate_keystrokes("f6");
    cx.update(|w, app| assert!(!view.read(app).focus.is_focused(w)));
    cx.simulate_keystrokes("ctrl-w");
    assert!(fired.get());
}
