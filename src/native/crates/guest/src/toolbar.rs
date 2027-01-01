// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use ui::scale::px;
use ui::{
    icons::icon,
    theme::{Palette, palette},
};
use wry::dpi::{PhysicalPosition, PhysicalSize};

fn site_label(origin: &str) -> &str {
    origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .unwrap_or(origin)
}

fn permission(key: &str) -> (&str, &str) {
    match key {
        "camera" => ("Camera", "use your camera"),
        "microphone" => ("Microphone", "use your microphone"),
        "geolocation" => ("Location", "know your location"),
        "notifications" => ("Notifications", "show notifications"),
        "midi" => ("MIDI devices", "use your MIDI devices"),
        "display-capture" => ("Screen sharing", "see your screen"),
        "clipboard-read" => ("Clipboard", "read your clipboard"),
        "idle-detection" => ("Idle detection", "know when you are away"),
        "window-management" => ("Window management", "manage windows on your displays"),
        "local-fonts" => ("Fonts", "use the fonts on this computer"),
        "storage-access" => ("Cookies on other sites", "use its cookies on other sites"),
        "pointer-lock" => ("Pointer lock", "hide and lock your pointer"),
        "keyboard-lock" => ("Keyboard lock", "capture your keyboard shortcuts"),
        "speaker-selection" => ("Speakers", "choose your speakers"),
        other => (other, other),
    }
}
fn permission_question(origin: &str, keys: &[String]) -> String {
    let ask = if keys.len() == 2
        && keys.iter().any(|k| k == "camera")
        && keys.iter().any(|k| k == "microphone")
    {
        "use your camera and microphone".to_string()
    } else {
        keys.iter()
            .map(|k| permission(k).1)
            .collect::<Vec<_>>()
            .join(" and ")
    };
    format!("{} wants to {ask}", site_label(origin))
}

fn row() -> Div {
    div().flex().items_center().gap(px(4.))
}
fn divider_color(p: Palette) -> u32 {
    // The desktop divider uses zinc-700 on every platform. Keep contrast overrides.
    if p.rail == ui::theme::DARK.rail {
        0x3f3f47
    } else {
        p.rail
    }
}

/// Shared by the Pano and browser dividers inside their panel-divider hover group.
pub fn resize_grip(p: Palette, dragging: bool) -> Div {
    div()
        .w(px(4.))
        .h(px(40.))
        .rounded_full()
        .bg(rgb(if dragging { p.quiet } else { divider_color(p) }))
        .when(!dragging, |d| {
            d.group_hover("panel-divider", move |s| s.bg(rgb(p.muted)))
        })
}

fn button(
    label: &'static str,
    svg: &'static str,
    enabled: bool,
    p: Palette,
    cx: &mut Context<Panel>,
    action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
) -> Stateful<Div> {
    row()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .tooltip(ui::tooltip::title(if label == "Close" {
            "Close (Esc)"
        } else {
            label
        }))
        .flex_shrink_0()
        .size(px(28.))
        .justify_center()
        .rounded(px(6.))
        .group("panel-icon")
        .when(!enabled, |el| {
            el.opacity(0.4)
                .aria_description("Disabled")
                .a11y_synthetic_children(ui::rows::disabled)
        })
        .when(enabled, |el| {
            el.focusable()
                .tab_stop(true)
                .focus_visible(move |s| s.bg(rgb(p.line)).border_2().border_color(rgb(p.ink)))
                .cursor_pointer()
                .hover(|el| el)
                .child(ui::motion::control(p.on(ui::theme::Interaction::Menu), 6.))
                .on_click(cx.listener(move |this, _, w, cx| {
                    action(this, w, cx);
                    cx.notify()
                }))
        })
        .child(icon(svg, 16., p.quiet).when(enabled, |i| {
            i.group_hover("panel-icon", move |s| {
                s.text_color(rgb(if p.stage == ui::theme::DARK.stage {
                    0xffffff
                } else {
                    p.ink
                }))
            })
        }))
}
fn text_action(label: &'static str, p: Palette) -> Stateful<Div> {
    row()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .focus_visible(move |s| s.border_color(rgb(p.ink)))
        .cursor_pointer()
        .px(px(12.))
        .py(px(6.))
        .rounded(px(6.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .border_1()
        .border_color(rgb(p.line))
        .hover(move |el| el.bg(rgb(p.line)))
        .child(label)
}
impl Panel {
    // History and focus requests can race navigation or closure. The next
    // engine event determines the actual state. Avoid logging private URLs.
    fn retry(&mut self) {
        let failed = self.error.take().is_some();
        if let Some(c) = &self.child {
            // A page that never arrived leaves nothing to reload.
            let _ = if failed {
                c.web.load_url(&self.url)
            } else {
                c.web.reload()
            };
        }
    }
    fn bar(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let bar = row()
            .h(px(41.))
            .flex_shrink_0()
            .px(px(8.))
            .border_b_1()
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }));
        if self.login.is_some() {
            // Keep the origin visible and omit authorization codes and state.
            let address = self
                .url
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
                .to_owned();
            return bar
                .gap(px(10.))
                .child(icon(PERMISSIONS_TOGGLE, 16., p.quiet))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Sign in"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(p.ink))
                        .child(address),
                )
                .child(
                    text_action("Cancel", p)
                        .track_focus(&self.close_focus)
                        .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
                );
        }
        let origin = origin_of(&self.url);
        let close = button("Close side panel", CLOSE, true, p, cx, |this, _, cx| {
            this.close(cx)
        })
        .track_focus(&self.close_focus);
        bar.child(button("Back", BACK, self.back, p, cx, |this, _, _| {
            if let Some(c) = &this.child {
                let _ = c.web.go_back();
            }
        }))
        .child(button(
            "Forward",
            FORWARD,
            self.forward,
            p,
            cx,
            |this, _, _| {
                if let Some(c) = &this.child {
                    let _ = c.web.go_forward();
                }
            },
        ))
        .child(button(
            if self.loading { "Stop" } else { "Reload" },
            if self.loading { CLOSE } else { RELOAD },
            !self.url.is_empty(),
            p,
            cx,
            |this, _, _| {
                if this.loading {
                    if let Some(c) = &this.child {
                        c.stop()
                    }
                    this.loading = false
                } else {
                    this.retry()
                }
            },
        ))
        .child(
            div()
                .id("address")
                .debug_selector(|| "panel-address".into())
                .flex()
                .min_w_0()
                .flex_1()
                .when(self.invalid, |el| el.border_1().border_color(rgb(0xff6467)))
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "enter" {
                        // Otherwise the field takes it as a typed character.
                        w.prevent_default();
                        cx.stop_propagation();
                        if let Some(url) = policy::address(this.address.read(cx).text()) {
                            this.navigate(url, cx);
                            w.blur(cx)
                        } else {
                            this.invalid = true;
                            cx.notify()
                        }
                    }
                }))
                .child(self.address.clone()),
        )
        .child(button(
            if self
                .store
                .list()
                .iter()
                .any(|site| site.origin == origin && !site.permissions.is_empty())
            {
                "Site permissions · this site has some"
            } else {
                "Site permissions"
            },
            PERMISSIONS_TOGGLE,
            true,
            p,
            cx,
            |this, _, _| this.permissions = !this.permissions,
        ))
        .child(button(
            "Open in browser",
            EXTERNAL,
            policy::web(&self.url),
            p,
            cx,
            |this, _, cx| cx.open_url(&this.url),
        ))
        .child(button(
            if self.full {
                "Collapse to the side"
            } else {
                "Expand to the whole window"
            },
            if self.full { COLLAPSE } else { FULL },
            true,
            p,
            cx,
            |this, _, cx| {
                this.full = !this.full;
                this.layout_changed(cx);
            },
        ))
        .child(close)
    }
    fn find_bar(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        row()
            .h(px(41.))
            .flex_shrink_0()
            .px(px(8.))
            .border_b_1()
            .border_color(rgb(p.line))
            .on_key_down(cx.listener(
                |this, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                    "enter" => {
                        w.prevent_default();
                        cx.stop_propagation();
                        this.find(!e.keystroke.modifiers.shift, false, cx)
                    }
                    "escape" => {
                        cx.stop_propagation();
                        this.finding = false;
                        this.find(true, true, cx)
                    }
                    _ => {}
                },
            ))
            .child(self.query.clone())
            .child(format!("{}/{}", self.found.active, self.found.total))
            .child(button(
                "Previous match",
                FIND_PREVIOUS,
                self.found.total > 0,
                p,
                cx,
                |this, _, cx| this.find(false, false, cx),
            ))
            .child(button(
                "Next match",
                FIND_NEXT,
                self.found.total > 0,
                p,
                cx,
                |this, _, cx| this.find(true, false, cx),
            ))
            .child(button(
                "Close find bar",
                CLOSE,
                true,
                p,
                cx,
                |this, _, cx| {
                    this.finding = false;
                    this.find(true, true, cx)
                },
            ))
    }
    fn question(&self, q: &child::Question, p: Palette, cx: &mut Context<Self>) -> Div {
        let message: SharedString = permission_question(&q.origin, &q.keys).into();
        let mut bar = row()
            .child(ui::rows::status_message(
                "permission",
                message.clone(),
                true,
            ))
            .px(px(12.))
            .py(px(8.))
            .bg(rgb(if self.dark { 0x452307 } else { 0xfffbeb }))
            .child(icon(PERMISSIONS_TOGGLE, 16., 0xd97706))
            .child(div().flex_1().min_w_0().text_size(px(11.)).child(message));
        for (label, allow) in [("Block", false), ("Allow", true)] {
            bar = bar.child(
                text_action(label, p).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(q) = this.prompt.take() {
                        if origin_of(&this.url) == q.origin && q.expires > Instant::now() {
                            let decision = if allow {
                                PermissionDecision::Allow
                            } else {
                                PermissionDecision::Block
                            };
                            for key in &q.keys {
                                this.store.set_decision(&q.origin, key, decision);
                            }
                            q.answer(allow)
                        } else {
                            q.answer(false)
                        }
                        cx.notify()
                    }
                })),
            )
        }
        bar
    }
    fn sites(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let sites = self.store.list();
        let mut list = div()
            .id("sites")
            .flex_1()
            .overflow_y_scroll()
            .px(px(16.))
            .text_size(px(11.))
            .text_color(rgb(p.quiet))
            .child(
                row()
                    .py(px(12.))
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .child(
                        div()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .text_color(rgb(p.ink))
                                    .font_weight(FontWeight::BLACK)
                                    .child("Site permissions"),
                            )
                            .child("What sites in the panel may use. Kept on this computer only."),
                    )
                    .child(
                        text_action("Done", p).on_click(cx.listener(|this, _, _, cx| {
                            this.permissions = false;
                            cx.notify()
                        })),
                    ),
            )
            .when(sites.is_empty(), |el| {
                el.child(
                    div()
                        .mt(px(52.))
                        .text_center()
                        .child("No site has asked for anything yet."),
                )
            });
        for site in sites {
            let origin = site.origin.clone();
            list = list.child(
                row()
                    .mt(px(12.))
                    .id(origin.clone())
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .id(format!("site-{origin}"))
                            .tooltip(ui::tooltip::title(origin.clone()))
                            .child(site_label(&origin).to_owned()),
                    )
                    .child(text_action("Remove all", p).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.store.remove(&origin, None);
                            cx.notify()
                        },
                    ))),
            );
            for entry in site.permissions {
                let origin = site.origin.clone();
                list = list.child(
                    row()
                        .id(format!("{}:{}", origin, entry.permission))
                        .child(
                            div()
                                .flex_1()
                                .child(permission(&entry.permission).0.to_owned()),
                        )
                        .child(if entry.decision == PermissionDecision::Allow {
                            "Allowed"
                        } else {
                            "Blocked"
                        })
                        .child(text_action("Remove", p).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.store.remove(&origin, Some(&entry.permission));
                                cx.notify()
                            },
                        ))),
                );
            }
        }
        list
    }
}
impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.dark);
        if self.last.is_none() && self.url.is_empty() && !self.closed {
            self.address.update(cx, |field, cx| field.select_all(w, cx));
            self.last = Some(Rect::default());
        }
        let mut panel = div()
            .id("guest-panel")
            .debug_selector(|| "guest-card".into())
            .role(Role::Group)
            .aria_label(if matches!(self.guest, Guest::Attachment(_)) {
                "Attachment preview"
            } else {
                "Side panel"
            })
            .aria_description("Press F6 to switch between toolbar and page.")
            .track_focus(&self.focus)
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .when(!self.attachment(), |d| {
                d.rounded(px(4.)).border_1().border_color(rgb(p.line))
            })
            .bg(rgb(
                if matches!(&self.guest, Guest::Attachment(file) if file.black_canvas())
                    && self.error.is_none()
                {
                    0
                } else {
                    p.stage
                },
            ))
            .overflow_hidden()
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let k = &e.keystroke;
                if k.modifiers == Modifiers::default() && k.key == "f6" && this.visible {
                    if let Some(child) = &this.child {
                        child.focus_page();
                    }
                    cx.stop_propagation();
                } else if k.key == "escape" && k.modifiers == Modifiers::default() {
                    if this.permissions {
                        this.permissions = false;
                    } else if let Some(q) = this.prompt.take() {
                        q.answer(false);
                    } else if this.finding {
                        this.finding = false;
                        this.find(true, true, cx);
                    } else {
                        this.close(cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                } else if this.login.is_none()
                    && (k.modifiers.control || k.modifiers.platform)
                    && k.key == "f"
                {
                    this.open_find(w, cx)
                }
            }))
            .when(!self.attachment(), |d| d.child(self.bar(p, cx)));
        if let Some(q) = &self.prompt {
            panel = panel.child(self.question(q, p, cx))
        }
        if self.finding {
            panel = panel.child(self.find_bar(p, cx))
        }
        if self.permissions {
            panel = panel.child(self.sites(p, cx))
        } else if self.url.is_empty() || self.error.is_some() {
            let failed = self.error.is_some();
            panel = panel.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .px(px(32.))
                    .gap(px(8.))
                    .text_center()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(if failed {
                        "This page could not be loaded"
                    } else {
                        "Nothing open"
                    }))
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(16.5))
                            .text_color(rgb(p.quiet))
                            .child(self.error.clone().unwrap_or_else(|| {
                                "Type an address above, or click a link in a task.".into()
                            })),
                    )
                    .when(failed, |el| {
                        el.child(
                            text_action("Retry", p).on_click(cx.listener(|this, _, _, cx| {
                                this.retry();
                                cx.notify()
                            })),
                        )
                    }),
            );
        } else {
            let bounds = self.bounds.clone();
            let page = cx.weak_entity();
            panel = panel.child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .when(
                        (self.loading && !self.presented) || self.child.is_none(),
                        |d| d.child(ui::loading::pending("guest", p).absolute().inset_0()),
                    )
                    .child(
                        canvas(
                            move |b, w, _| {
                                let s = w.scale_factor();
                                let unit = |v: Pixels| (f32::from(v) * s).round();
                                bounds.set(Some(Rect {
                                    position: PhysicalPosition::new(
                                        unit(b.origin.x),
                                        unit(b.origin.y),
                                    )
                                    .into(),
                                    size: PhysicalSize::new(
                                        unit(b.size.width).max(1.),
                                        unit(b.size.height).max(1.),
                                    )
                                    .into(),
                                }))
                            },
                            move |_, _, w, _| {
                                // A click that arrives here missed the page, which still
                                // holds the keyboard. Take it back before any control
                                // consumes the click.
                                w.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                                    if phase.capture() {
                                        let _ = page.update(cx, |this, _| {
                                            if let Some(c) = &this.child {
                                                c.return_focus()
                                            }
                                        });
                                    }
                                });
                            },
                        )
                        .size_full(),
                    ),
            )
        }
        let right = ui::scale::units(w.viewport_size().width);
        if let Guest::Attachment(file) = &self.guest {
            let bar = FileBar {
                name: &file.name,
                mime: &file.display_type,
                link: file.public_link.as_deref(),
                available: true,
                downloading: self.downloading,
            };
            panel = panel.child(bar.render(
                right,
                Some(&self.close_focus),
                cx.listener(|this, _, _, cx| {
                    if !this.downloading
                        && let Guest::Attachment(file) = &this.guest
                    {
                        this.downloading = true;
                        cx.emit(Download(file.name.clone(), file.download()));
                        cx.notify();
                    }
                }),
                cx.listener(|this, _, _, cx| this.close(cx)),
            ));
        }
        let room = (right - self.inset).max(0.);
        let width = self.layout_width(room);
        let view = cx.weak_entity();
        div()
            .relative()
            .flex()
            .flex_shrink_1()
            .min_w_0()
            .debug_selector(|| "guest-panel".into())
            .w(px(width))
            .h_full()
            .when(!self.attachment(), |d| {
                d.pt(px(self.card.top))
                    .pb(px(self.card.bottom))
                    .pr(px(CARD_GAP))
            })
            .font_family(ui::fonts::SANS)
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(rgb(if self.dark { 0xe4e4e7 } else { 0x364153 }))
            .child(panel)
            .when(!self.full, |el| {
                el.child(
                    row()
                        .id("resize")
                        .debug_selector(|| "panel-divider".into())
                        .group("panel-divider")
                        .tooltip(ui::tooltip::title("Drag to resize · double-click to reset"))
                        .role(Role::Slider)
                        .aria_label("Resize side panel")
                        .aria_description("Drag to resize · double-click to reset")
                        .aria_numeric_value(width as f64)
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.bg(rgb(p.line)))
                        .on_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.modifiers != Modifiers::default() {
                                return;
                            }
                            this.width = match e.keystroke.key.as_str() {
                                "left" => Some(width + 32.),
                                "right" => Some(width - 32.),
                                "home" => Some(320.),
                                "end" | "enter" => None,
                                _ => return,
                            };
                            this.layout_changed(cx);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .absolute()
                        .left(px(-CARD_GAP))
                        .top(px(CARD_GAP))
                        .bottom(px(CARD_GAP))
                        .w(px(CARD_GAP))
                        .justify_center()
                        .cursor_col_resize()
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .w(px(1.))
                                .when(self.drag_origin.is_some(), |d| d.bg(rgb(p.muted)))
                                .when(self.drag_origin.is_none(), |d| {
                                    d.group_hover("panel-divider", move |s| {
                                        s.bg(rgb(divider_color(p)))
                                    })
                                }),
                        )
                        .child(
                            resize_grip(p, self.drag_origin.is_some())
                                .debug_selector(|| "panel-grip".into()),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                this.drag_origin = (e.click_count == 1)
                                    .then(|| width + ui::scale::units(e.position.x));
                                if this.drag_origin.is_none() {
                                    this.width = None;
                                    this.layout_changed(cx);
                                }
                                cx.notify();
                            }),
                        ),
                )
            })
            .when_some(self.drag_origin, |el, origin| {
                el.child(
                    canvas(
                        |_, _, _| (),
                        move |_, _, w, _| {
                            let drag = view.clone();
                            w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                                if phase.capture() {
                                    let _ = drag.update(cx, |this, cx| {
                                        this.width = Some(origin - ui::scale::units(e.position.x));
                                        cx.notify()
                                    });
                                }
                            });
                            w.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                                if phase.capture() {
                                    let _ = view.update(cx, |this, cx| {
                                        this.drag_origin = None;
                                        this.layout_changed(cx);
                                        cx.notify()
                                    });
                                }
                            });
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
    }
}
const BACK: &str = r#"<path stroke-width="2" d="M15 19l-7-7 7-7"/>"#;
const FORWARD: &str = r#"<path stroke-width="2" d="M9 5l7 7-7 7"/>"#;
const RELOAD: &str = r#"<path stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"/>"#;
const PERMISSIONS_TOGGLE: &str =
    r#"<path stroke-width="2" d="M12 3l7 3v5c0 4.5-3 8.5-7 10-4-1.5-7-5.5-7-10V6l7-3z"/>"#;
const EXTERNAL: &str = r#"<path stroke-width="2" d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14"/>"#;
const FULL: &str = r#"<path stroke-width="2" d="M4 9V4h5m6 0h5v5M4 15v5h5m6 0h5v-5"/>"#;
const COLLAPSE: &str = r#"<path stroke-width="2" d="M9 4v5H4m11-5v5h5M9 20v-5H4m11 5v-5h5"/>"#;
const CLOSE: &str = r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#;
const FIND_NEXT: &str = r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#;
const FIND_PREVIOUS: &str = r#"<path stroke-width="2" d="M5 15l7-7 7 7"/>"#;

#[cfg(test)]
mod browser_tests {
    use super::{permission, permission_question, site_label};
    #[test]
    fn site_and_permission_display() {
        assert_eq!(site_label("http://host:443"), "host:443");
        assert_eq!(site_label("unknown"), "unknown");
        assert_eq!(permission("geolocation").0, "Location");
        assert_eq!(permission("new").0, "new");
        assert_eq!(
            permission_question("https://host", &["microphone".into(), "camera".into()]),
            "host wants to use your camera and microphone"
        );
        assert_eq!(
            permission_question("https://host", &["clipboard-read".into()]),
            "host wants to read your clipboard"
        );
    }
}
