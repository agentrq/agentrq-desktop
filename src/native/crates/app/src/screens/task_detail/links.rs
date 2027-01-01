// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use crate::conversation::links::Link;

impl Desktop {
    pub(super) fn links_panel(
        &self,
        key: &Key,
        p: Palette,
        pinned: bool,
        map: bool,
        w: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let chat = &self.threads[key].chat;
        let links = &chat.links;
        if links.is_empty() {
            return None;
        }
        let k = key.clone();
        let open = if pinned {
            !chat.links_folded
        } else {
            chat.links_open
        };
        let folded = pinned && !open;
        let toggle = button(
            "links-toggle",
            "Links",
            bar_palette(p),
            cx,
            move |d, _, _| {
                let chat = &mut d.threads.get_mut(&k).unwrap().chat;
                if pinned {
                    chat.links_folded = open
                } else {
                    chat.links_open = !open
                }
            },
        )
        .when(folded, |b| {
            b.tooltip(move |_, cx| cx.new(|_| Tip("Links".into(), p)).into())
        });
        let summary = if pinned {
            String::new()
        } else {
            links
                .iter()
                .map(|l| l.label.as_str())
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let mut root = panel(p)
            .when(pinned, |d| {
                d.absolute()
                    .top_0()
                    .right(px(if map { 40. } else { 16. }))
                    .max_h_full()
                    .shadow(theme::shadow_lg())
                    .occlude()
                    .when(open, |d| d.w(px(208.)))
            })
            .when(!pinned, |d| d.mx(px(14.)).mb(px(8.)))
            .child(bar_title(
                toggle,
                CHAIN,
                "Links",
                Some(links.len().to_string()),
                &summary,
                open,
                folded,
                0,
                p,
            ));
        if open {
            let mut body = column()
                .id("link-groups")
                .min_h_0()
                .overflow_y_scroll()
                .p(px(12.))
                .gap(px(8.))
                .when(!pinned, |d| d.max_h(w.viewport_size().height * 0.45));
            let mut i = 0;
            for group in links.chunk_by(|a, b| a.group == b.group) {
                let mut chips = div()
                    .flex()
                    .min_w_0()
                    .gap(px(6.))
                    .mt(px(4.))
                    .when(pinned, |d| d.flex_col())
                    .when(!pinned, |d| d.flex_wrap());
                for link in group {
                    chips = chips.child(chip(i, link, p, cx));
                    i += 1;
                }
                body = body.child(
                    column()
                        .min_w_0()
                        .flex_none()
                        .child(group_title(group[0].group.title(), p))
                        .child(chips),
                );
            }
            root = root.child(body)
        }
        Some(root)
    }
}

fn chip(i: usize, link: &Link, p: Palette, cx: &Context<Desktop>) -> Stateful<Div> {
    let target = link.target.clone();
    let tip = if link.mark == "agentrq" && !link.name.is_empty() {
        link.name.clone()
    } else {
        target.clone()
    };
    let mono = matches!(link.mark, "github" | "gitlab");
    let color = if p.stage == theme::DARK.stage {
        0xd4d4d8
    } else {
        0x364153
    };
    let mut d = ui::scale::target(row(), ("task-link", i))
        .role(Role::Link)
        .aria_label(link.label.clone())
        .focusable()
        .tab_stop(true)
        .focus_visible(ui::rows::focus_ring)
        .cursor_pointer()
        .px(px(6.))
        .gap(px(4.))
        // Preserve the half-pixel line box over pairs of stacked chips.
        .h(px(if i % 2 == 0 { 22. } else { 23. }))
        .flex_none()
        .max_w_full()
        .min_w_0()
        .text_size(px(11.))
        .line_height(px(16.5))
        .text_color(rgb(color))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(edge(p)))
        .hover(move |s| s.border_color(rgb(p.muted)).text_color(rgb(p.ink)))
        .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone(), p)).into())
        .on_click(cx.listener(move |d, _, _, cx| {
            if target.starts_with('/') {
                d.visit(target.clone());
                cx.notify()
            } else {
                cx.open_url(&target)
            }
        }))
        .when(mono, |d| d.font_family(ui::fonts::MONO));
    if !link.mark.is_empty() {
        d = d.child(icon(mark(link.mark), 12., color).flex_none());
    }
    if link.code.is_empty() {
        d = d.child(
            div()
                .truncate()
                .max_w_full()
                .min_w_0()
                .flex_none()
                .child(link.label.clone()),
        );
    } else {
        d = d.child(
            div()
                .font_family(ui::fonts::MONO)
                .flex_none()
                .child(link.code.clone()),
        );
    }
    if !link.name.is_empty() {
        d = d.child(
            div()
                .ml_auto()
                .pl(px(4.))
                .min_w_0()
                .truncate()
                .text_color(rgb(p.muted))
                .child(link.name.clone()),
        );
    }
    d
}

// Same 24-unit paths as useTaskLinks, including its CC0 service marks.
const CHAIN: &str = r#"<path stroke-width="2" d="M13.828 10.172a4 4 0 00-5.656 0l-4 4a4 4 0 105.656 5.656l1.102-1.101m-.758-4.899a4 4 0 005.656 0l4-4a4 4 0 00-5.656-5.656l-1.1 1.1"/>"#;
fn mark(key: &str) -> &'static str {
    match key {
        "github" => {
            r#"<path stroke="none" fill="black" d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.531 1.032 1.531 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0112 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0022 12.017C22 6.484 17.522 2 12 2z"/>"#
        }
        "gitlab" => {
            r#"<path stroke="none" fill="black" d="m23.6004 9.5927-.0337-.0862L20.3.9814a.851.851 0 0 0-.3362-.405.8748.8748 0 0 0-.9997.0539.8748.8748 0 0 0-.29.4399l-2.2055 6.748H7.5375l-2.2057-6.748a.8573.8573 0 0 0-.29-.4412.8748.8748 0 0 0-.9997-.0537.8585.8585 0 0 0-.3362.4049L.4332 9.5015l-.0325.0862a6.0657 6.0657 0 0 0 2.0119 7.0105l.0113.0087.03.0213 4.976 3.7264 2.462 1.8633 1.4995 1.1321a1.0085 1.0085 0 0 0 1.2197 0l1.4995-1.1321 2.4619-1.8633 5.006-3.7489.0125-.01a6.0682 6.0682 0 0 0 2.0094-7.003z"/>"#
        }
        "agentrq" => {
            r#"<path stroke="none" fill="black" d="M21.9 16.4V7.6a2.2 2.2 0 0 0-1.1-1.903l-7.7-4.4a2.2 2.2 0 0 0-2.2 0l-7.7 4.4A2.2 2.2 0 0 0 2.1 7.6v8.8a2.2 2.2 0 0 0 1.1 1.903l7.7 4.4a2.2 2.2 0 0 0 2.2 0l7.7-4.4A2.2 2.2 0 0 0 21.9 16.4zM10.6 6.5h2.8l3.8 11h-2.6l-.898-2.6h-3.404L9.4 17.5H6.8zM12 9.97l-.942 2.73h1.884z"/>"#
        }
        "sentry" => {
            r#"<path stroke="none" fill="black" d="M13.91 2.505c-.873-1.448-2.972-1.448-3.844 0L6.904 7.92a15.478 15.478 0 0 1 8.53 12.811h-2.221A13.301 13.301 0 0 0 5.784 9.814l-2.926 5.06a7.65 7.65 0 0 1 4.435 5.848H2.194a.365.365 0 0 1-.298-.534l1.413-2.402a5.16 5.16 0 0 0-1.614-.913L.296 19.275a2.182 2.182 0 0 0 .812 2.999 2.24 2.24 0 0 0 1.086.288h6.983a9.322 9.322 0 0 0-3.845-8.318l1.11-1.922a11.47 11.47 0 0 1 4.95 10.24h5.915a17.242 17.242 0 0 0-7.885-15.28l2.244-3.845a.37.37 0 0 1 .504-.13c.255.14 9.75 16.708 9.928 16.9a.365.365 0 0 1-.327.543h-2.287c.029.612.029 1.223 0 1.831h2.297a2.206 2.206 0 0 0 1.922-3.31z"/>"#
        }
        "jira" => {
            r#"<path stroke="none" fill="black" d="M11.571 11.513H0a5.218 5.218 0 0 0 5.232 5.215h2.13v2.057A5.215 5.215 0 0 0 12.575 24V12.518a1.005 1.005 0 0 0-1.005-1.005zm5.723-5.756H5.736a5.215 5.215 0 0 0 5.215 5.214h2.129v2.058a5.218 5.218 0 0 0 5.215 5.214V6.758a1.001 1.001 0 0 0-1.001-1.001zM23.013 0H11.455a5.215 5.215 0 0 0 5.215 5.215h2.129v2.057A5.215 5.215 0 0 0 24 12.483V1.005A1.001 1.001 0 0 0 23.013 0Z"/>"#
        }
        "linear" => {
            r#"<path stroke="none" fill="black" d="M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z"/>"#
        }
        "slack" => {
            r#"<path stroke="none" fill="black" d="M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zM6.313 15.165a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313zM8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zM8.834 6.313a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312zM18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zM17.688 8.834a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312zM15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zM15.165 17.688a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z"/>"#
        }
        _ => "",
    }
}
