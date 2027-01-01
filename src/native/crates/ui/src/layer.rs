// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! GPUI discovers nested draws in successive prepaint rounds, then sorts
//! *all* their paint calls by priority. Preserve the ancestry in the element
//! path so an opener and its child agree even across views and cached draws.
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub enum Layer {
    Page,
    Dialog,
    Popup,
    Confirmation,
    Toast,
    Tooltip,
}

const MARKER: &str = "agentrq-layer";

// Window-local, shared by all surfaces including dialogs inside page views.
// All prepaints finish before paint, so the caption follows this frame even
// when the last dialog closes or another one opens in its place.
#[derive(Default)]
struct Backdrop {
    present: bool,
    previous: bool,
}

impl Layer {
    /// Notify the native frame only when a window-wide backdrop appears or leaves.
    pub fn watch_backdrop(covered: bool, change: fn(&Window, bool)) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                w.with_element_state(&GlobalElementId::default(), |state: Option<Backdrop>, w| {
                    let mut state = state.unwrap_or_default();
                    let present = std::mem::take(&mut state.present) || covered;
                    if present != state.previous {
                        change(w, present);
                        state.previous = present;
                    }
                    ((), state)
                });
            },
        )
        .absolute()
    }

    /// Keep the child's layout in its parent, but paint it outside the parent's clip.
    pub fn wrap(self, child: impl IntoElement) -> impl IntoElement {
        Surface {
            layer: self,
            child: Some(child.into_any_element()),
        }
    }

    /// Position a surface in window coordinates.
    pub fn at(self, origin: Point<Pixels>, child: impl IntoElement) -> impl IntoElement {
        self.wrap(anchored().position(origin).snap_to_window().child(child))
    }

    /// Attach a menu to its layout position.
    pub fn popup(child: impl IntoElement) -> impl IntoElement {
        Self::Popup.wrap(
            anchored()
                .snap_to_window_with_margin(crate::scale::px(8.))
                .child(child),
        )
    }

    /// Attach a menu to a corner of its control with an extra offset.
    pub fn offset(
        corner: Anchor,
        offset: Point<Pixels>,
        child: impl IntoElement,
    ) -> impl IntoElement {
        Self::Popup.wrap(
            anchored()
                .anchor(corner)
                .offset(offset)
                .snap_to_window_with_margin(crate::scale::px(8.))
                .child(child),
        )
    }
}

struct Surface {
    layer: Layer,
    child: Option<AnyElement>,
}

// Leave room between peers for all ten levels GPUI can defer. A popup
// inside a confirmation, for example, starts just above the confirmation.
fn priority(path: &[ElementId]) -> usize {
    path.iter().fold(0, |parent, id| match id {
        ElementId::NamedInteger(name, rank) if name == MARKER => {
            (parent + 1).max(*rank as usize * 16)
        }
        _ => parent,
    })
}

impl Element for Surface {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        // A page card can rise between mouse down and up. Keep its
        // control IDs stable so the release still belongs to the button.
        (!matches!(self.layer, Layer::Page))
            .then(|| ElementId::named_usize(MARKER, self.layer as usize))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        w: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.as_mut().unwrap().request_layout(w, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        w: &mut Window,
        _: &mut App,
    ) {
        if matches!(self.layer, Layer::Dialog | Layer::Confirmation) {
            w.with_element_state(&GlobalElementId::default(), |state: Option<Backdrop>, _| {
                let mut state = state.unwrap_or_default();
                state.present = true;
                ((), state)
            });
        }
        w.defer_draw(
            self.child.take().unwrap(),
            w.element_offset(),
            id.map_or(1, |path| priority(path)),
            None,
        )
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Context, IntoElement, Layer, ParentElement, Render, Styled, TestAppContext, Window, canvas,
        div, point, px,
    };
    use std::{cell::RefCell, rc::Rc};

    struct Stack(Rc<RefCell<Vec<&'static str>>>);

    impl Render for Stack {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mark = |name| {
                let log = self.0.clone();
                canvas(|_, _, _| (), move |_, _, _, _| log.borrow_mut().push(name)).size(px(10.))
            };
            // Deliberately build siblings backwards. A lower-ranked child
            // must also paint over a higher-ranked parent.
            div()
                .child(Layer::Tooltip.wrap(mark("tip")))
                .child(Layer::Toast.wrap(mark("toast")))
                .child(
                    Layer::Confirmation.wrap(
                        div().child(mark("confirm")).child(
                            Layer::Popup.wrap(
                                div()
                                    .child(mark("list"))
                                    .child(Layer::Dialog.wrap(mark("nested"))),
                            ),
                        ),
                    ),
                )
                .child(
                    Layer::Dialog.wrap(
                        div()
                            .child(mark("dialog"))
                            .child(Layer::Popup.at(point(px(0.), px(0.)), mark("calendar"))),
                    ),
                )
                .child(Layer::Page.wrap(mark("page")))
        }
    }

    #[gpui::test]
    fn nested_surfaces_paint_in_front_of_their_opener(cx: &mut TestAppContext) {
        let log = Rc::new(RefCell::new(vec![]));
        let (_, win) = cx.add_window_view(|_, _| Stack(log.clone()));
        win.update(|w, cx| {
            log.borrow_mut().clear();
            w.draw(cx).clear(cx);
            assert_eq!(
                *log.borrow(),
                [
                    "page", "dialog", "calendar", "confirm", "list", "nested", "toast", "tip"
                ]
            );
        });
    }
}
