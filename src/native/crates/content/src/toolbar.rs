// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Quote and Copy under text selected in an agent's message.
use gpui::{prelude::*, *};
use std::rc::Rc;
use ui::scale::px;
use ui::theme::Palette;

/// What a host does with selected text it was asked to quote.
pub type Quote = Rc<dyn Fn(String, &mut Window, &mut App)>;

const QUOTE: &str = r#"<g stroke="none" fill="black"><path d="M4.583 17.321C3.553 16.227 3 15 3 13.011c0-3.5 2.457-6.637 6.03-8.188l.893 1.378c-3.335 1.804-3.987 4.145-4.247 5.621.537-.278 1.24-.375 1.929-.311 1.804.167 3.226 1.648 3.226 3.489a3.5 3.5 0 01-3.5 3.5c-1.073 0-2.099-.49-2.748-1.179zm10 0C13.553 16.227 13 15 13 13.011c0-3.5 2.457-6.637 6.03-8.188l.893 1.378c-3.335 1.804-3.987 4.145-4.247 5.621.537-.278 1.24-.375 1.929-.311 1.804.167 3.226 1.648 3.226 3.489a3.5 3.5 0 01-3.5 3.5c-1.073 0-2.099-.49-2.748-1.179z"/></g>"#;
const BUTTON: f32 = 26.;

/// Where the toolbar goes under a selection that ends at `end`, both in the
/// document's own space: its right edge lines up with the selection's end, and
/// never so far left that it leaves the document.
pub(crate) fn place(end: Point<f32>, line: f32, quoting: bool) -> Point<f32> {
    point((end.x - width(quoting)).max(0.), end.y + line + 6.)
}
/// Its buttons, the gap between two, the padding and the border.
fn width(quoting: bool) -> f32 {
    let buttons = if quoting { 2. * BUTTON + 2. } else { BUTTON };
    buttons + 6.
}
pub(crate) fn size(quoting: bool) -> Size<Pixels> {
    gpui::size(px(width(quoting)), px(BUTTON + 6.))
}

/// The selection as a markdown quote: every line behind `> `, then a blank
/// line, so the reply starts under it.
pub fn quote_text(text: &str, eol: &str) -> String {
    let normalized;
    let text = if text.contains('\r') {
        normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        &normalized
    } else {
        text
    };
    let mut quote = String::with_capacity(text.len() + 2 + eol.len() * 2);
    for line in text.trim_matches('\n').split('\n') {
        quote.push('>');
        if !line.is_empty() {
            quote.push(' ');
            quote.push_str(line);
        }
        quote.push_str(eol);
    }
    quote.push_str(eol);
    quote
}

/// What goes after a draft so that `quote` starts on a line of its own.
pub fn appended_quote(draft: &str, quote: String, eol: &str) -> String {
    if draft.is_empty() || draft.ends_with('\n') {
        quote
    } else {
        format!("{eol}{quote}")
    }
}

pub(crate) fn toolbar(
    at: Point<f32>,
    text: String,
    quote: Option<Quote>,
    copied: Option<Rc<dyn Fn(&mut App)>>,
    p: Palette,
    done: Rc<dyn Fn()>,
) -> impl IntoElement {
    let dark = p.stage == ui::theme::DARK.stage;
    let mut row = div()
        .id("selection-toolbar")
        .debug_selector(|| "selection-toolbar".into())
        .absolute()
        .left(px(at.x))
        .top(px(at.y))
        .flex()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(if dark { p.rail } else { p.line }))
        .bg(rgb(if dark { p.line } else { p.stage }))
        .shadow(ui::theme::shadow_sm())
        .cursor_default()
        .occlude()
        // A press here must not start a new selection under the toolbar.
        .on_mouse_down(MouseButton::Left, |_, w, cx| {
            w.prevent_default();
            cx.stop_propagation()
        });
    if let Some(quote) = quote {
        let text = text.clone();
        row = row.child(
            ui::rows::button("selection-quote", "Quote in reply", p, move |_, w, cx| {
                done();
                quote(text.clone(), w, cx);
                cx.stop_propagation();
                w.refresh()
            })
            .debug_selector(|| "selection-quote".into())
            .tooltip(ui::tooltip::title("Quote in reply"))
            .size(px(BUTTON))
            .justify_center()
            .child(ui::icons::icon(QUOTE, 14., p.quiet)),
        );
    }
    let mut copy = ui::copy::button("selection-copy", "Copy", text, p)
        .icon_size(14.)
        .size(px(BUTTON));
    if let Some(copied) = copied {
        copy = copy.then(move |cx| copied(cx));
    }
    ui::Layer::Popup.wrap(row.child(copy))
}

#[cfg(test)]
mod tests {
    use super::{appended_quote, place, quote_text};
    use ::core::prelude::v1::test;
    use gpui::point;

    #[test]
    fn a_selection_is_quoted_line_by_line() {
        assert_eq!(
            quote_text("\nfirst\r\n\r\nlast\n", "\n"),
            "> first\n>\n> last\n\n"
        );
        assert_eq!(quote_text("a\rb", "\r\n"), "> a\r\n> b\r\n\r\n");
    }

    #[test]
    fn a_quote_starts_on_its_own_line() {
        let add = |draft| appended_quote(draft, "> q\n\n".into(), "\n");
        assert_eq!(add(""), "> q\n\n");
        assert_eq!(add("before\n"), "> q\n\n");
        assert_eq!(add("before"), "\n> q\n\n");
    }

    #[test]
    fn the_toolbar_sits_under_the_end_and_inside_the_document() {
        assert_eq!(place(point(200., 40.), 20., true), point(140., 66.));
        assert_eq!(place(point(200., 40.), 20., false), point(168., 66.));
        assert_eq!(place(point(10., 0.), 20., true), point(0., 26.));
    }
}
