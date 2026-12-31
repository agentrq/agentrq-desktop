// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Dispatch the fixture IDs used by routes.tsv to independent screen modules.
use gpui::{Div, FontWeight, div, prelude::*, px};

pub(crate) mod account;
mod account_delete;
mod account_files;
mod account_icons;
pub(crate) mod account_notifications;
mod account_organization;
mod account_settings;
pub(crate) mod operations;
mod billing;
mod git_hub_callback;
mod git_lab_callback;
mod invitation;
mod invitation_accept;
mod invitations;
mod license_locked;
mod new_organization;
mod no_organization;
mod no_plan;
mod not_found;
mod slack_callback;
mod team_issue;
mod team_new;
mod team_pano_doc;
mod team_project;
mod team_projects;
mod team_settings;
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
        "AV014" => team_pano_doc::render,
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
