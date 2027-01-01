// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Team skill rows and editors are shared by the team page and workspace settings.
use gpui::{App, Div, Entity, FontWeight, Stateful, div, prelude::*, rgb, rgba};
use ui::{
    editor::{Editor, Inline},
    rows::{text, tracked},
    scale::px,
    theme::Palette,
};

pub fn field(
    input: Entity<Editor>,
    rows: u16,
    p: Palette,
    cx: &mut App,
) -> impl IntoElement + Styled + use<> {
    input.update(cx, |e, _| {
        e.unframed();
        e.code_face = Some(ui::fonts::system_mono());
        e.inline = Some(Inline {
            size: 12.,
            line: 16.,
            height: rows as f32 * 16.,
            weight: FontWeight::NORMAL,
        });
        if rows == 1 {
            e.placeholder = Some("https://github.com/obra/superpowers");
        }
    });
    div()
        .id(("team-skill-field", input.entity_id()))
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if p.stage == ui::theme::DARK.stage {
            p.rail
        } else {
            p.line
        }))
        .bg(rgb(if p.stage == ui::theme::DARK.stage {
            0x18181b
        } else {
            p.stage
        }))
        .px(px(12.))
        .py(px(if rows == 1 { 9. } else { 8. }))
        .child(input.clone())
        .map(|d| ui::editor::Frame(d, input, ui::editor::Feedback::Border(p.muted)))
}
pub fn primary(control: Stateful<Div>, label: &str, p: Palette) -> Stateful<Div> {
    control
        .h(px(25.))
        .px(px(11.))
        .rounded(px(4.))
        .bg(rgb(p.accent))
        .justify_center()
        .child(tracked(
            &label.to_uppercase(),
            10.,
            1.,
            p.stage,
            FontWeight::BOLD,
        ))
}
pub fn empty(workspace: bool, p: Palette) -> Div {
    let (title, hint) = if workspace {
        (
            "No team workspaces yet.",
            "Share a workspace with the team to start one. Its skills show here.",
        )
    } else {
        (
            "No team skills yet.",
            "Create one, import some, or give one of yours from a workspace's Skills tab.",
        )
    };
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(24.))
        .text_center()
        .bg(if p.stage == ui::theme::DARK.stage {
            rgba(0x27272a80)
        } else {
            rgb(0xf9fafb)
        })
        .border_1()
        .border_color(rgb(p.line))
        .rounded(px(4.))
        .child(text(title, 11., 16.5, p.button).font_weight(FontWeight::BOLD))
        .child(text(hint, 11., 16.5, p.quiet).whitespace_normal())
}
fn metadata(files: u64, bytes: u64) -> String {
    let unit = if files == 1 { "file" } else { "files" };
    let size = match bytes {
        1 => "1 byte".into(),
        n if n < 1024 => format!("{n} bytes"),
        n => format!("{:.1} KB", n as f64 / 1024.),
    };
    format!("{files} {unit} · {size}")
}
pub fn entry(control: Stateful<Div>, item: &serde_json::Value, p: Palette) -> Div {
    let meta = metadata(
        item["fileCount"].as_u64().unwrap_or_default(),
        item["totalBytes"].as_u64().unwrap_or_default(),
    );
    let name = item["name"].as_str().unwrap_or_default().to_owned();
    let description = item["description"].as_str().unwrap_or_default().to_owned();
    div()
        .py(px(12.))
        .border_b_1()
        .border_color(rgb(p.line))
        .child(
            control
                .flex_col()
                .gap(px(4.))
                .w_full()
                .items_start()
                .child(
                    text(name, 12., 16., p.ink)
                        .font_family(ui::fonts::system_mono())
                        .font_weight(FontWeight::BOLD)
                        .whitespace_normal(),
                )
                .when(!description.is_empty(), |d| {
                    d.child(text(description, 11., 15., p.quiet).whitespace_normal())
                })
                .child(text(meta, 10., 15., p.muted)),
        )
}
#[test]
fn file_counts_and_sizes() {
    assert_eq!(metadata(1, 1), "1 file · 1 byte");
    assert_eq!(metadata(0, 0), "0 files · 0 bytes");
    assert_eq!(metadata(3, 1536), "3 files · 1.5 KB");
}

pub const TEMPLATE: &str = "---\nname: \ndescription: Use when \n---\n\n";
pub const FRONTMATTER: &str =
    "The frontmatter's name and description name the skill and say when to use it.";
pub fn import_error(link: &str, host: &str) -> Option<String> {
    if link.is_empty() {
        return Some("Enter a link to a GitHub or GitLab repository.".into());
    }
    let host = if host.is_empty() { "gitlab.com" } else { host };
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    let link = link.to_ascii_lowercase();
    let github = link.strip_prefix("https://github.com/");
    let path =
        github.or_else(|| link.strip_prefix(&format!("https://{}/", host.to_ascii_lowercase())));
    let ok = path.is_some_and(|path| {
        let path = path.strip_suffix('/').unwrap_or(path);
        let (repo, tree) = path
            .split_once(if github.is_some() {
                "/tree/"
            } else {
                "/-/tree/"
            })
            .map_or((path, None), |(r, t)| (r, Some(t)));
        let parts = repo.split('/').collect::<Vec<_>>();
        let count_ok = if github.is_some() {
            parts.len() == 2
        } else {
            parts.len() >= 2 && !parts.contains(&"-")
        };
        count_ok && parts.iter().all(|s| valid(s)) && tree.is_none_or(|t| t.split('/').all(valid))
    });
    (!ok).then(||format!("Expected https://github.com/owner/repo or https://{host}/group/project, optionally …/tree/<ref>/<path>"))
}
