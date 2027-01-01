// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Desktop account switcher, profile removal and appearance controls.
use super::*;
use crate::shell::preferences::ThemeMode;
use client::profiles::Profile;

const THEME: &str = r#"<path stroke-width="1.75" d="M4.098 19.902a3.75 3.75 0 005.304 0l6.401-6.402M6.75 21A3.75 3.75 0 013 17.25V4.125C3 3.504 3.504 3 4.125 3h5.25c.621 0 1.125.504 1.125 1.125v4.072M6.75 21a3.75 3.75 0 003.75-3.75V8.197M6.75 21h13.125c.621 0 1.125-.504 1.125-1.125v-5.25c0-.621-.504-1.125-1.125-1.125h-4.072M10.5 8.197l2.88-2.88c.438-.439 1.15-.439 1.59 0l3.712 3.713c.44.44.44 1.152 0 1.59l-2.879 2.88M6.75 17.25h.008v.008H6.75v-.008z"/>"#;
const SUN: &str = r#"<path stroke-width="2" d="M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z"/>"#;
const MOON: &str = r#"<path stroke-width="2" d="M20.354 15.354A9 9 0 018.646 3.646 9.003 9.003 0 0012 21a9.003 9.003 0 008.354-5.646z"/>"#;
const MONITOR: &str = r#"<path stroke-width="2" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"/>"#;
const SETTINGS: &str = r#"<path stroke-width="1.75" d="M10.343 3.94c.09-.542.56-.94 1.11-.94h1.093c.55 0 1.02.398 1.11.94l.149.894c.07.424.384.764.78.93.398.164.855.142 1.205-.108l.737-.527a1.125 1.125 0 011.45.12l.773.774c.39.389.44 1.002.12 1.45l-.527.737c-.25.35-.272.806-.107 1.204.165.397.505.71.93.78l.893.15c.543.09.94.559.94 1.109v1.094c0 .55-.397 1.02-.94 1.11l-.894.149c-.424.07-.764.383-.929.78-.165.398-.143.854.107 1.204l.527.738c.32.447.269 1.06-.12 1.45l-.774.773a1.125 1.125 0 01-1.449.12l-.738-.527c-.35-.25-.806-.272-1.203-.107-.398.165-.71.505-.781.929l-.149.894c-.09.542-.56.94-1.11.94h-1.094c-.55 0-1.019-.398-1.11-.94l-.148-.894c-.071-.424-.384-.764-.781-.93-.398-.164-.854-.142-1.204.108l-.738.527c-.447.32-1.06.269-1.45-.12l-.773-.774a1.125 1.125 0 01-.12-1.45l.527-.737c.25-.35.272-.806.108-1.204-.165-.397-.506-.71-.93-.78l-.894-.15c-.542-.09-.94-.56-.94-1.109v-1.094c0-.55.398-1.02.94-1.11l.894-.149c.424-.07.765-.383.93-.78.165-.398.143-.854-.108-1.204l-.526-.738a1.125 1.125 0 01.12-1.45l.773-.773a1.125 1.125 0 011.45-.12l.737.527c.35.25.807.272 1.204.107.397-.165.71-.505.78-.929l.15-.894z"/><path stroke-width="1.75" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"/>"#;
const LOGOUT: &str = r#"<path stroke-width="1.75" d="M15.75 9V5.25A2.25 2.25 0 0013.5 3h-6a2.25 2.25 0 00-2.25 2.25v13.5A2.25 2.25 0 007.5 21h6a2.25 2.25 0 002.25-2.25V15m3 0l3-3m0 0l-3-3m3 3H9"/>"#;
const BIN: &str = r#"<path stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"/>"#;
const CROSS: &str = r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#;
const ADD: &str = r#"<path stroke-width="2" d="M12 4v16m8-8H4"/>"#;

fn title(profile: &Profile) -> &str {
    let known = profile.account.as_ref();
    [
        known.map(|a| a.name.as_str()),
        known.map(|a| a.email.as_str()),
        Some(&profile.label),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .find(|s| !s.is_empty())
    .unwrap_or("Profile")
}

fn subtitle(profile: &Profile, live: bool) -> &str {
    if let Some(account) = &profile.account {
        if !live {
            return "Signed out";
        }
        if !account.name.is_empty() && !account.email.is_empty() {
            return &account.email;
        }
    }
    if !profile.server_url.is_empty() {
        &profile.server_url
    } else {
        "Not signed in"
    }
}

fn duplicate(profile: &Profile, all: &[Profile]) -> Option<String> {
    let key = profile.account.as_ref()?.key();
    if key.is_empty() || profile.server_url.is_empty() {
        return None;
    }
    all.iter()
        .take_while(|p| p.id != profile.id)
        .find(|p| {
            p.server_url == profile.server_url && p.account.as_ref().is_some_and(|a| a.key() == key)
        })
        .map(|other| format!("Same account as {}", title(other)))
}

impl Desktop {
    fn avatar(&self, person: &Profile, size: f32, p: Palette) -> Stateful<Div> {
        let photo = person
            .account
            .as_ref()
            .map(|a| a.picture.as_str())
            .and_then(|url| self.connection.picture(&person.id, url));
        ui::rows::avatar(title(person), p, size, photo).bg(rgb(if p.stage == theme::DARK.stage {
            0x27272a
        } else {
            0xf3f4f6
        }))
    }
}
impl Connection {
    pub(in crate::shell) fn demo() -> Self {
        let list = client::server_config::migrate_config(&serde_json::json!({
            "activeProfileId":"demo","profiles":[
            {"id":"demo","label":"Default","serverUrl":"https://app.agentrq.com","account":{"name":"Kai Patel","email":"user0@example.invalid"}},
            {"id":"other","label":"Work","serverUrl":"https://app.agentrq.com","account":{"name":"Ola Chen","email":"user1@example.invalid"}}
        ]}));
        Self {
            live: list.profiles.iter().map(|p| p.id.clone()).collect(),
            profiles: list.profiles,
            teams: vec![
                ("red".into(), "Sky survey".into()),
                ("blue".into(), "Observatory".into()),
            ],
            addons: vec!["teams".into(), "projects".into()],
            shares: HashMap::from([(
                "red".into(),
                ["Kai Patel", "Ola Chen"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, name)| client::routes::TeamWorkspace {
                        id: Some(format!("w{i}")),
                        name: Some("Observatory".into()),
                        team_workspace_id: Some("sky".into()),
                        owner: Some(client::routes::TeamOwner {
                            user_id: Some(format!("u{i}")),
                            name: Some(name.into()),
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .collect(),
            )]),
            ..Default::default()
        }
    }
}

impl Desktop {
    pub(in crate::shell) fn login_title(&self) -> &'static str {
        if self.connection.config.is_none() {
            "AgentRQ"
        } else if self.connection.signup {
            "Sign up"
        } else {
            "Login"
        }
    }

    fn active_profile(&self) -> Option<&Profile> {
        self.connection
            .profiles
            .iter()
            .find(|r| r.id == self.profile)
    }

    pub(in crate::shell) fn profile_server(&self) -> &str {
        self.active_profile().map_or("", |r| &r.server_url)
    }

    pub(in crate::shell) fn account_picture(&self) -> Option<gpui::ImageSource> {
        self.active_profile()?
            .account
            .as_ref()
            .and_then(|a| self.picture(&a.picture))
    }

    pub(in crate::shell) fn account_avatar(&self, size: f32, p: Palette) -> Stateful<Div> {
        ui::rows::avatar(&self.account, p, size, self.account_picture())
    }

    pub(in crate::shell) fn title_avatar(&self, size: f32, p: Palette) -> Stateful<Div> {
        self.account_avatar(size, p)
            .bg(rgb(p.stage))
            .font_weight(FontWeight::BOLD)
            .text_size(px(if size == 28. { 11. } else { 18. }))
            .text_color(rgb(if self.dark { 0xe4e4e7 } else { 0x364153 }))
    }

    pub(in crate::shell) fn profile_card(&self, p: Palette, cx: &Context<Self>) -> Div {
        let active = self.active_profile();
        let mut name = self.account.clone();
        if let Some(profile) = active
            && !profile.label.is_empty()
        {
            name.push_str(&format!(" · {}", profile.label));
        }
        let mut card = column()
            .items_center()
            .text_center()
            .gap(px(4.))
            .px(px(12.))
            .py(px(16.))
            .rounded(px(4.))
            .bg(rgb(if self.dark { 0x212124 } else { 0xf9fafb }))
            .child(
                self.title_avatar(56., p)
                    .mb(px(4.))
                    .border_1()
                    .border_color(rgb(if self.dark { p.rail } else { p.line })),
            )
            .child(
                text(name, 14., 20., p.button)
                    .font_weight(FontWeight::BOLD)
                    .w_full()
                    .truncate(),
            );
        if let Some(profile) = active {
            if let Some(user) = &profile.account
                && !user.name.is_empty()
                && !user.email.is_empty()
            {
                card = card.child(
                    text(user.email.clone(), 12., 16., p.quiet)
                        .id("profile-email")
                        .tooltip(ui::tooltip::title(user.email.clone()))
                        .w_full()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM),
                );
            }
            if !profile.server_url.is_empty() {
                card = card.child(
                    text(profile.server_url.clone(), 10., 15., p.muted)
                        .id("profile-server")
                        .tooltip(ui::tooltip::title(profile.server_url.clone()))
                        .w_full()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM),
                );
            }
            if let Some(note) = duplicate(profile, &self.connection.profiles) {
                card = card.child(
                    text(
                        note.clone(),
                        10.,
                        15.,
                        if self.dark { 0xfe9a00 } else { 0xe17100 },
                    )
                    .id(format!("duplicate-{}", profile.id))
                    .tooltip(ui::tooltip::title(note))
                    .font_weight(FontWeight::BOLD)
                    .w_full()
                    .truncate(),
                );
            }
        }
        column()
            .flex_none()
            .child(card)
            .when(!self.connection.profiles.is_empty(), |d| {
                d.child(self.profile_list(p, cx).px(px(4.)).pt(px(12.)).pb(px(4.)))
            })
    }

    pub(in crate::shell) fn account_menu(
        &self,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let separator = || {
            div().h(px(1.)).mx(px(4.)).my(px(4.)).bg(rgb(if self.dark {
                0x27272a
            } else {
                0xf3f4f6
            }))
        };
        let mut menu = column().flex_none();
        if let Some(active) = self
            .connection
            .profiles
            .iter()
            .find(|r| r.id == self.profile)
        {
            let mut labels = column().flex_1().min_w_0().child(
                text(title(active).to_owned(), 13., 19.5, p.ink)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
            );
            if let Some(user) = &active.account
                && !user.email.is_empty()
                && !user.name.is_empty()
            {
                labels = labels.child(
                    text(user.email.clone(), 12., 16., p.quiet)
                        .id("active-profile-email")
                        .tooltip(ui::tooltip::title(user.email.clone()))
                        .truncate(),
                );
            }
            let server = if active.server_url.is_empty()
                || active.label.starts_with(&format!("{} · ", title(active)))
            {
                active.label.clone()
            } else {
                format!("{} · {}", active.label, active.server_url)
            };
            labels = labels.child(
                text(server, 11., 16.5, p.muted)
                    .id("active-profile-server")
                    .tooltip(ui::tooltip::title(active.server_url.clone()))
                    .truncate(),
            );
            if let Some(note) = duplicate(active, &self.connection.profiles) {
                labels = labels.child(
                    text(
                        note.clone(),
                        11.,
                        16.5,
                        if self.dark { 0xfe9a00 } else { 0xe17100 },
                    )
                    .id(format!("duplicate-{}", active.id))
                    .tooltip(ui::tooltip::title(note))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
                );
            }
            menu = menu.child(
                row()
                    .px(px(3.))
                    .pt(px(6.))
                    .pb(px(11.))
                    .gap(px(10.))
                    .child(self.avatar(active, 32., p).text_size(px(12.)))
                    .child(labels),
            );
        } else {
            menu = menu.child(text(self.account.clone(), 13., 20., p.ink))
        }
        if self.demo || self.connection.addons.iter().any(|a| a == "authn") {
            let desktop = cx.weak_entity();
            let state = w.use_keyed_state(format!("org-list-{}", self.profile), cx, |_, _| {
                crate::screens::account::Page::new(
                    desktop,
                    organization_rows,
                    "account-menu",
                    &self.profile,
                    self.demo,
                    self.dark,
                )
            });
            state.update(cx, |m, _| {
                m.p = p;
                m.dark = self.dark;
            });
            menu = menu.child(separator()).child(state);
        }
        menu = menu
            .child(separator())
            .when(!self.titlebar.mac, |d| {
                d.child(self.profile_list(p, cx)).child(separator())
            })
            .child(self.theme_picker(p, cx))
            .child(separator());
        for (name, svg) in [("Settings", SETTINGS), ("Log out", LOGOUT)] {
            menu = menu.child(
                button(name, name, p, cx, move |t, _, _| {
                    if name == "Settings" {
                        t.visit("/settings".into())
                    } else {
                        t.dismiss();
                        t.leave(Command::Logout)
                    }
                })
                .h(px(32.))
                .px(px(3.))
                .gap(px(10.))
                .rounded(px(8.))
                .child(icon(svg, 16., p.muted))
                .child(text(name, 13., 19.5, p.button)),
            );
        }
        menu
    }

    pub(in crate::shell) fn profile_list(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut list = column().py(px(6.)).child(
            text(
                "Other Profiles",
                10.,
                15.,
                if self.dark { p.muted } else { p.quiet },
            )
            .font_weight(FontWeight::BLACK)
            .mb(px(8.)),
        );
        for person in &self.connection.profiles {
            if person.id == self.profile && (self.demo || self.connection.signed) {
                continue;
            }
            let id = person.id.clone();
            let name = title(person).to_owned();
            // Only a session asks who the others are: signed out, not knowing
            // is not the same as their being signed out.
            let live = !self.connection.signed || self.connection.live.contains(&id);
            let sub = subtitle(person, live).to_owned();
            let mut labels = column()
                .min_w_0()
                .flex_1()
                .child(
                    text(name.clone(), 12., 16., p.button)
                        .font_weight(FontWeight::BOLD)
                        .truncate(),
                )
                .child(
                    text(sub.clone(), 10., 15., p.muted)
                        .font_weight(FontWeight::MEDIUM)
                        .truncate(),
                );
            if let Some(note) = duplicate(person, &self.connection.profiles) {
                labels = labels.child(
                    text(
                        note.clone(),
                        10.,
                        15.,
                        if self.dark { 0xfe9a00 } else { 0xe17100 },
                    )
                    .id(format!("duplicate-{}", person.id))
                    .tooltip(ui::tooltip::title(note))
                    .font_weight(FontWeight::BOLD)
                    .truncate(),
                )
            }
            let switch = button(
                format!("profile-{id}"),
                name.clone(),
                p,
                cx,
                move |t, _, _| {
                    if t.connection.busy {
                        return;
                    }
                    t.connection.secret = None;
                    if t.demo {
                        t.profile = id.clone();
                        t.account = name.clone();
                        t.dismiss()
                    } else {
                        t.leave(Command::Activate(id.clone()))
                    }
                },
            )
            .gap(px(10.))
            .px(px(8.))
            .py(px(6.))
            .flex_1()
            .min_w_0()
            .rounded(px(4.))
            .tooltip(ui::tooltip::title(sub.clone()))
            .child(
                self.avatar(person, 24., p)
                    .border_1()
                    .border_color(rgb(if self.dark { 0x3f3f46 } else { p.line }))
                    .text_size(px(10.))
                    .font_weight(FontWeight::BLACK),
            )
            .child(labels);
            let id = person.id.clone();
            let mut line = row().group("profile").mb(px(4.)).child(switch);
            if self.demo || self.connection.signed {
                line = line.child(
                    button(
                        format!("remove-{id}"),
                        "Remove this profile",
                        p,
                        cx,
                        move |t, _, _| {
                            t.connection.removing = Some(id.clone());
                            t.popup = Some(Popup::RemoveProfile);
                        },
                    )
                    .ml(px(4.))
                    .p(px(6.))
                    .flex_none()
                    .rounded(px(4.))
                    .opacity(0.)
                    .group_hover("profile", |s| s.opacity(1.))
                    .focus(|s| s.opacity(1.))
                    .tooltip(ui::tooltip::title("Remove this profile"))
                    .child(icon(CROSS, 14., p.muted)),
                );
            }
            list = list.child(line);
        }
        list.child(
            button("add-profile", "Add profile", p, cx, |t, _, _| {
                if !t.connection.busy {
                    t.connection.secret = None;
                    if t.demo {
                        t.connection.can_cancel = true;
                        t.visit("/connection".into());
                    } else {
                        t.connection.busy = true;
                        t.leave(Command::Add)
                    }
                }
            })
            .h(px(28.))
            .px(px(8.))
            .gap(px(10.))
            .rounded(px(4.))
            .child(icon(ADD, 16., p.quiet))
            .child(
                text(
                    "Add profile",
                    12.,
                    16.,
                    if self.dark { 0xd4d4d8 } else { 0x4a5565 },
                )
                .font_weight(FontWeight::BOLD),
            ),
        )
    }

    pub(in crate::shell) fn theme_picker(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut choices = row()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(8.))
            .bg(rgb(if self.dark { 0x27272a } else { 0xf3f4f6 }));
        for (mode, name, svg) in [
            (ThemeMode::Light, "Light Mode", SUN),
            (ThemeMode::Dark, "Dark Mode", MOON),
            (ThemeMode::System, "System Default", MONITOR),
        ] {
            let selected = self.theme_mode == mode;
            choices = choices.child(
                button(name, name, p, cx, move |t, w, _| t.choose_theme(mode, w))
                    .size(px(22.))
                    .justify_center()
                    .rounded(px(6.))
                    .aria_selected(selected)
                    .tooltip(ui::tooltip::title(name))
                    .when(selected, |d| {
                        d.bg(rgb(if self.dark { 0x52525b } else { 0xffffff }))
                            .shadow(ui::theme::shadow_sm())
                    })
                    .child(icon(svg, 14., if selected { p.ink } else { 0x9ca3af })),
            );
        }
        row()
            .py(px(6.))
            .pl(px(3.))
            .pr(px(4.))
            .gap(px(10.))
            .child(icon(THEME, 16., p.muted))
            .child(text("Theme", 13., 19.5, p.button).flex_1())
            .child(choices)
    }

    pub(in crate::shell) fn remove_confirmation(
        &self,
        p: Palette,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Div {
        let danger = if self.dark { 0xff6467 } else { 0xe7000b };
        let close = button("close", "Close", p, cx, |t, _, _| t.popup = None)
            .p(px(6.))
            .child(icon(CROSS, 16., p.muted));
        let actions = row()
            .when(narrow, |d| d.flex_col_reverse().items_stretch())
            .justify_end()
            .gap(px(if narrow { 8. } else { 12. }))
            .border_t_1()
            .border_color(rgb(if self.dark { 0x27272a } else { 0xf3f4f6 }))
            .bg(rgb(if self.dark { 0x121214 } else { 0xfbfcfd }))
            .px(px(if narrow { 16. } else { 20. }))
            .py(px(12.))
            .child(
                button("cancel", "Cancel", p, cx, |t, _, _| t.popup = None)
                    .h(px(38.))
                    .px(px(17.))
                    .justify_center()
                    .child(ui::rows::tracked(
                        "CANCEL",
                        11.,
                        1.1,
                        if self.dark { 0xd4d4d8 } else { 0x4a5565 },
                        FontWeight::BLACK,
                    )),
            )
            .child(
                button("delete", "Delete", p, cx, |t, _, _| {
                    if let Some(id) = t.connection.removing.take().filter(|id| *id != t.profile) {
                        if t.demo {
                            t.connection.profiles.retain(|p| p.id != id);
                        } else {
                            t.dispatch(Command::Remove(id));
                        }
                    }
                    t.dismiss();
                })
                .h(px(38.))
                .px(px(21.))
                .justify_center()
                .rounded(px(4.))
                .bg(rgb(0xe7000b))
                .child(ui::rows::tracked(
                    "DELETE",
                    11.,
                    1.1,
                    0xffffff,
                    FontWeight::BLACK,
                )),
            );
        let message = "This signs that account out on this computer and forgets its session. Nothing on the server is deleted.";
        let body = if narrow {
            column().px(px(24.)).pt(px(28.)).pb(px(24.))
        } else {
            row().items_start().px(px(32.)).pt(px(32.)).pb(px(28.))
        };
        let mark = row()
            .size(px(40.))
            .flex_none()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if self.dark { 0x4a2325 } else { 0xffe2e2 }))
            .bg(rgb(if self.dark { 0x301b1e } else { 0xfef2f2 }))
            .justify_center()
            .child(icon(BIN, 20., danger));
        let words = column()
            .when(!narrow, |d| d.flex_1())
            .min_w_0()
            .gap(px(8.))
            .child(text("Remove profile", 20., 32., p.ink).font_weight(FontWeight::BOLD))
            .child(
                text(message, 14., 22.75, p.quiet)
                    .whitespace_normal()
                    .font_weight(FontWeight::MEDIUM),
            );
        column()
            .relative()
            .flex_none()
            .child(body.gap(px(16.)).child(mark).child(words))
            .child(actions)
            .child(
                close
                    .absolute()
                    .right(px(if narrow { 16. } else { 20. }))
                    .top(px(if narrow { 30. } else { 34. })),
            )
    }
}

#[test]
fn remembered_profiles_and_duplicate_scope() {
    let mut c = Connection::demo();
    let first = &c.profiles[0];
    assert_eq!(title(first), "Kai Patel");
    assert_eq!(subtitle(first, false), "Signed out");
    assert_eq!(subtitle(first, true), "user0@example.invalid");
    assert!(duplicate(first, &c.profiles).is_none());
    let mut other = first.clone();
    other.id = "copy".into();
    other.account.as_mut().unwrap().email = "User0@example.INVALID".into();
    c.profiles.push(other.clone());
    assert_eq!(
        duplicate(&other, &c.profiles).as_deref(),
        Some("Same account as Kai Patel")
    );
    other.server_url = "https://other.test".into();
    assert!(duplicate(&other, &c.profiles).is_none());
    other.account.as_mut().unwrap().name.clear();
    assert_eq!(title(&other), "User0@example.INVALID");
    assert_eq!(subtitle(&other, true), "https://other.test");
    other.account = None;
    assert_eq!(title(&other), "Default");
    other.label.clear();
    other.server_url.clear();
    assert_eq!(title(&other), "Profile");
    assert_eq!(subtitle(&other, false), "Not signed in");
}

fn organization_rows(
    page: &mut crate::screens::account::Page,
    cx: &mut Context<crate::screens::account::Page>,
) -> Div {
    use crate::screens::account::{Api, Page, list, r, request, s};
    use serde_json::json;
    let p = page.p;
    let demo = json!({"user":{"id":"kai"},"accounts":[{"accountId":"kai","name":"Studio","role":"admin"}],"invites":[{"id":"1","organizationName":"Design"}],"canCreate":true});
    let data=page.read("organizations",demo,|api,_|async move{
 let(user,mine,waiting)=tokio::join!(r::get_auth_user().send(&api),r::get_organizations().send(&api),r::get_incoming_organization_invitations().send(&api));
 let mine=mine?;
 Ok(json!({"user":user?,"accounts":mine.accounts,"canCreate":mine.can_create,"invites":waiting.ok().and_then(|v|v.invitations)}))
 },cx);
    if !page.error.is_empty() {
        return row()
            .pl(px(29.))
            .gap(px(8.))
            .child(text("Could not load your accounts.", 12., 16., p.quiet).flex_1())
            .child(page.action(
                ui::forms::Action::Cancel,
                false,
                "Try again",
                cx,
                |p, _, _| {
                    p.error.clear();
                    p.data = json!({})
                },
            ));
    }
    let Some(data) = data else { return div() };
    let current = data["user"]["accountId"]
        .as_str()
        .unwrap_or(s(&data["user"]["id"]));
    let mut entries = Vec::new();
    for a in list(&data["accounts"]) {
        entries.push((
            s(&a["accountId"]),
            s(&a["name"]),
            if a["role"] == "admin" {
                "Admin"
            } else {
                "Member"
            },
            "",
        ))
    }
    for i in list(&data["invites"]) {
        entries.push((
            s(&i["id"]),
            s(&i["organizationName"]),
            "Invited",
            "/organization-invitation?list=1",
        ))
    }
    if data["canCreate"] == true {
        entries.push((
            "new-organization",
            "Create organization",
            "",
            "/new-organization",
        ))
    }
    let mut body = column()
        .id("organizations")
        .aria_label("Accounts")
        .max_h(px(176.))
        .overflow_y_scroll();
    for (key, name, note, to) in entries {
        let active = to.is_empty() && key == current;
        let id = key.to_owned();
        let mut item = ui::rows::button(
            format!("org-{to}-{id}"),
            name.to_owned(),
            p,
            cx.listener(move |page: &mut Page, _, _, cx| {
                if page.busy {
                    return;
                }
                if !to.is_empty() {
                    page.go(to, cx)
                } else if !active {
                    page.run(
                        request!(r::post_auth_refresh_account(
                            &r::PostAuthRefreshAccountBody {
                                account_id: Some(id.clone()),
                                ..Default::default()
                            }
                        )),
                        |p, _, cx| p.reload(cx),
                        cx,
                    )
                }
                cx.notify()
            }),
        )
        .gap(px(10.))
        .px(px(3.))
        .py(px(6.))
        .rounded(px(8.))
        .flex_none()
        .when(page.busy, |d| d.opacity(0.5))
        .child(div().size(px(16.)).flex_none().when(active, |d| {
            d.child(icon(
                r#"<path stroke-width="1.75" d="M4.5 12.75l6 6 9-13.5"/>"#,
                16.,
                p.ink,
            ))
        }))
        .child(
            text(name.to_owned(), 13., 19.5, p.button)
                .flex_1()
                .min_w_0()
                .truncate(),
        )
        .child(text(note, 12., 16., p.muted).truncate());
        if to.is_empty() {
            item = item.role(gpui::Role::RadioButton).aria_toggled(if active {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
        }
        body = body.child(item)
    }
    div().child(body)
}
