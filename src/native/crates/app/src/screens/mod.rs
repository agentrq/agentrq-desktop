// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Dispatch the fixture IDs used by routes.tsv to independent screen modules.
use gpui::{Div, FontWeight, div, prelude::*};
use ui::scale::px;

/// Centre the first row inside the bordered card on the sidebar logo.
/// Card borders are one GPUI pixel, even when the content is zoomed.
pub(crate) const TITLE_CENTER: f32 = 27.5;
pub(crate) fn page_top(row_height: f32) -> gpui::Pixels {
    px(TITLE_CENTER - row_height / 2.) - gpui::px(1.)
}

pub(crate) mod account;
mod account_delete;
mod account_files;
mod account_icons;
pub(crate) mod account_notifications;
mod account_organization;
mod account_settings;
mod billing;
mod git_hub_callback;
mod git_lab_callback;
mod invitation;
mod invitation_accept;
mod invitations;
mod license_locked;
pub(crate) mod missions;
mod new_organization;
mod no_organization;
mod no_plan;
mod not_found;
pub(crate) mod operations;
pub(crate) mod signup_note;
mod slack_callback;
mod team_issue;
mod team_new;
mod team_project;
mod team_projects;
mod team_settings;
pub(crate) mod team_skill_controls;
mod team_workspace_settings;
pub(crate) mod webhooks;
pub(crate) mod workspace_device;

pub struct Screen<'a> {
    pub client: &'a client::Client,
    pub path: &'a str,
    pub compact: bool,
}

impl Screen<'_> {
    fn heading(&self, name: impl IntoElement) -> Div {
        let (pad, size, line) = if self.compact {
            (24., 18., 24.)
        } else {
            (16., 24., 32.)
        };
        div()
            .flex_1()
            .min_w_0()
            .p(px(pad))
            .text_size(px(size))
            .line_height(px(line))
            .font_weight(FontWeight::BLACK)
            .child(name)
    }
}

pub enum Outlet {
    Connect,
    Login,
    Operations(&'static str),
    Account(account::Draw),
    Workspace,
    Boards,
    Tasks,
    Conversation,
    Page(fn(&Screen) -> Div),
}
pub fn renderer(id: &str) -> Outlet {
    Outlet::Page(match id {
        "AV001" => return Outlet::Account(invitation::render),
        "AV002" => return Outlet::Account(new_organization::render),
        "AV003" => return Outlet::Account(no_organization::render),
        "AV004" => return Outlet::Account(team_issue::render),
        "AV005" => return Outlet::Account(team_project::render),
        "AV006" => return Outlet::Account(team_projects::render),
        "AV007" => return Outlet::Account(billing::render),
        "AV008" => return Outlet::Account(no_plan::render),
        "AV009" => return Outlet::Account(invitation_accept::render),
        "AV010" => return Outlet::Account(invitations::render),
        "AV011" => return Outlet::Workspace,
        "AV012" => return Outlet::Workspace,
        "AV013" => return Outlet::Account(team_new::render),
        "AV014" => return Outlet::Boards,
        "AV015" => return Outlet::Boards,
        "AV016" => return Outlet::Account(team_settings::render),
        "AV017" => return Outlet::Account(team_workspace_settings::render),
        "V002" => return Outlet::Connect,
        "V005" => return Outlet::Account(account_settings::render),
        "V006" => return Outlet::Operations("V006"),
        "V007" => return Outlet::Operations("V007"),
        "V008" => return Outlet::Account(git_hub_callback::render),
        "V009" => return Outlet::Account(git_lab_callback::render),
        "V010" => return Outlet::Operations("V010"),
        "V011" => return Outlet::Operations("V011"),
        "V012" => return Outlet::Operations("V012"),
        "V013" => return Outlet::Boards,
        "V014" => return Outlet::Boards,
        "V015" => return Outlet::Account(license_locked::render),
        "V016" => return Outlet::Login,
        "V017" => return Outlet::Operations("V017"),
        "V018" => return Outlet::Operations("V018"),
        "V019" => return Outlet::Account(not_found::render),
        "V020" => return Outlet::Boards,
        "V021" => return Outlet::Boards,
        "V022" => return Outlet::Workspace,
        "V023" => return Outlet::Workspace,
        "V024" => return Outlet::Operations("V024"),
        "V025" => return Outlet::Account(slack_callback::render),
        "V026" => return Outlet::Conversation,
        "V027" => return Outlet::Workspace,
        "V028" => return Outlet::Tasks,
        "V029" => return Outlet::Operations("V029"),
        "V030" => return Outlet::Operations("V030"),
        "V031" => return Outlet::Workspace,
        "V032" => return Outlet::Workspace,
        "V033" => return Outlet::Workspace,
        "V034" => return Outlet::Workspace,
        "V036" => return Outlet::Workspace,
        _ => panic!("unregistered screen {id}"),
    })
}

fn clash_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "Empty".into(),
        serde_json::Value::String(s) if s.is_empty() => "Empty".into(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(on) => if *on { "On" } else { "Off" }.into(),
        v => v.to_string(),
    }
}
#[test]
fn conflict_values_preserve_multiline_text() {
    use serde_json::json;
    for (value, expected) in [
        (json!(null), "Empty"),
        (json!(""), "Empty"),
        (json!(" a\nb"), " a\nb"),
        (json!(true), "On"),
        (json!(false), "Off"),
        (json!(0), "0"),
    ] {
        assert_eq!(clash_value(&value), expected);
    }
}
pub(crate) fn field_clash(
    key: &str,
    saved: &serde_json::Value,
    mine: &serde_json::Value,
    p: ui::theme::Palette,
    compact: bool,
) -> Div {
    use ui::rows::text;
    let title = match key {
        "title" => "Title",
        "body" => "Instructions",
        "name" => "Workspace Name",
        "workspaceId" => "Workspace",
        "workingDirectory" => "Working directory",
        "description" => "Mission",
        "inputSendDelaySeconds" => "Send delay",
        "selfLearningLoopNote" => "Self-learning loop",
        "allowAllCommands" => "YOLO mode",
        "assignee" => "Assignee",
        "emitEventId" => "Event on completion",
        "text" => "Workflow text",
        other => other,
    };
    let pair = div()
        .flex()
        .gap(px(8.))
        .when(compact, |d| d.flex_col())
        .children(
            [("Saved now", saved), ("Yours, not saved", mine)].map(|(label, v)| {
                div()
                    .min_w_0()
                    .when(!compact, |d| d.flex_1())
                    .child(text(label, 11., 16.5, p.muted))
                    .child(
                        div()
                            .id(format!("clash-{key}-{label}"))
                            .max_h(px(if key == "text" { 256. } else { 96. }))
                            .overflow_y_scroll()
                            .child(
                                text(clash_value(v), 12., 16., p.ink)
                                    .font_weight(FontWeight::MEDIUM)
                                    .when(key == "text", |d| {
                                        d.font_family(ui::fonts::system_mono())
                                    }),
                            ),
                    )
            }),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .min_w_0()
        .pl(px(12.))
        .py(px(4.))
        .border_l_2()
        .border_color(gpui::rgb(0xfe9a00))
        .child(
            text(
                format!("{title} also changed somewhere else. Choose which to keep."),
                12.,
                16.,
                p.ink,
            )
            .font_weight(FontWeight::BOLD),
        )
        .child(pair)
}

/// The same command starts an offline daemon from either launch surface.
pub(crate) fn serve_command(p: ui::theme::Palette) -> Div {
    use gpui::{rgb, rgba};
    let command = "agentrqd serve";
    div()
        .flex()
        .items_center()
        .h(px(42.))
        .w_full()
        .pl(px(12.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if p.stage == ui::theme::DARK.stage {
            p.rail
        } else {
            p.line
        }))
        .bg(if p.stage == ui::theme::DARK.stage {
            rgba(0x27272a80)
        } else {
            rgb(p.hover)
        })
        .child(
            ui::rows::text(command, 12., 20., p.button)
                .font_family(ui::fonts::system_mono())
                .flex_1(),
        )
        .child(
            ui::copy::button("serve-command", "Copy command", command.to_owned(), p)
                .icon_size(16.)
                .ink(p.muted)
                .size(px(40.)),
        )
}

#[gpui::test]
fn serve_command_copies_at_the_right_edge(cx: &mut gpui::TestAppContext) {
    struct Field;
    impl gpui::Render for Field {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            serve_command(ui::theme::LIGHT).debug_selector(|| "serve".into())
        }
    }
    let (_, view) = cx.add_window_view(|_, _| Field);
    for width in [320., 928.] {
        view.simulate_resize(gpui::size(px(width), px(90.)));
        view.update(|w, cx| {
            w.draw(cx).clear(cx);
            ui::copy::write(String::new(), cx);
        });
        let field = view.debug_bounds("serve").unwrap();
        assert_eq!(field.size, gpui::size(px(width), px(42.)));
        view.simulate_click(
            gpui::point(field.right() - px(21.), field.center().y),
            Default::default(),
        );
        view.update(|_, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some("agentrqd serve")
            )
        });
    }
}

pub(crate) fn install_warning(agent: &str) -> String {
    format!(
        "Install {} without a checksum. The ACP registry publishes none for it on this machine, so its download cannot be verified.",
        agent.trim()
    )
}

pub(crate) fn launch_value(key: &str, value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    if !value.as_bytes()[0].is_ascii_alphanumeric() {
        return false;
    }
    if key == "model" {
        value.chars().count() <= 256
            && !value
                .chars()
                .any(|c| c < ' ' || c == '\x7f' || r#""'`$%^&|<>!;\"#.contains(c))
    } else {
        value.len() <= 128
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    }
}
