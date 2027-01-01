// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V005 · Account-wide preferences and server-provided settings tabs.
use super::{account::*, account_delete, account_notifications, account_organization, billing};
use crate::shell::AccountClock;
use gpui::{FontWeight, HighlightStyle, StyledText, div, rgb};
use ui::typography::Style;
const ORG: &str = "addon-authn-organization";
const BILLING: &str = "addon-stripe-billing";
fn tabs(user: &Value, connections: bool, member: bool) -> Vec<(&'static str, &'static str)> {
    let mut tabs = vec![("general", "General"), ("notifications", "Notifications")];
    if user["closed"].is_null() {
        tabs.push(("presets", "Presets"))
    }
    if connections {
        tabs.push(("connections", "Connections"))
    }
    tabs.push(("profile", "Profile"));
    if has(user, "authn") {
        tabs.push((ORG, "Organization"))
    }
    if has(user, "stripe") && !member {
        tabs.push((BILLING, "Billing"))
    }
    tabs.push(("danger", "Danger Zone"));
    tabs
}
fn clock_format(reply: &Value) -> &str {
    s(&reply["settings"]["display"]["timeFormat"])
}

fn apply_settings(p: &mut Page, reply: Value, cx: &mut Ctx<Page>) {
    cx.set_global(AccountClock::new(clock_format(&reply)));
    p.remember("settings", &reply);
    p.data["settings"] = reply;
}

fn news_read(result: client::api::Result<Value>) -> client::api::Result<Value> {
    match result {
        Err(Error::Network(_) | Error::Timeout | Error::Http(503, _)) => {
            Ok(json!({"waiting":true}))
        }
        other => other,
    }
}
#[test]
fn only_retry_transient_news_errors() {
    for err in [
        Error::Network("offline".into()),
        Error::Timeout,
        Error::Http(503, Value::Null),
    ] {
        assert_eq!(news_read(Err(err)).unwrap()["waiting"], true);
    }
    assert!(news_read(Err(Error::Expired)).is_err());
    assert_eq!(news_read(Ok(json!({}))).unwrap(), json!({}));
}
fn current_read(before: &Value, current: &Value, busy: bool) -> bool {
    !busy && current == before
}

#[test]
fn a_clock_save_overtakes_a_background_read() {
    let old = json!({"settings":{"display":{"timeFormat":"12h"}}});
    let saved = json!({"settings":{"display":{"timeFormat":"24h"}}});
    assert!(current_read(&old, &old, false));
    assert!(!current_read(&old, &old, true));
    assert!(!current_read(&old, &saved, false));
    assert_eq!(clock_format(&saved), "24h");
    assert_eq!(clock_format(&Value::Null), "");
}

// The account settings API does not emit a stream event. Fetch only while
// this page is open. A save that overtook the read always wins.
pub(super) fn watch_settings(cx: &mut Ctx<Page>) {
    cx.spawn(async move |weak, cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(6))
                .await;
            let Ok(snapshot) = weak.update(cx, |p, cx| {
                if p.busy || !p.data["settings"].is_object() {
                    return None;
                }
                let api = cx.try_global::<terminal::SessionClient>()?.0.clone();
                Some((
                    api,
                    s(&p.data["user"]["accountId"]).to_owned(),
                    p.data["settings"].clone(),
                ))
            }) else {
                break;
            };
            let Some((api, account, before)) = snapshot else {
                continue;
            };
            let result: client::api::Result<Value> = cx
                .background_executor()
                .spawn(async move {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?
                        .block_on(request!(r::get_account_settings())(api, account))
                })
                .await;
            if let Ok(settings) = result
                && settings != before
            {
                let _ = weak.update(cx, |p, cx| {
                    if current_read(&before, &p.data["settings"], p.busy) {
                        apply_settings(p, settings, cx);
                        cx.notify();
                    }
                });
            }
        }
    })
    .detach();
}

fn general(p: &Page, cx: &Ctx<Page>) -> View {
    const FORMATS: [&str; 3] = ["browser", "12h", "24h"];
    let format = clock_format(&p.data["settings"]);
    let selected = FORMATS.iter().position(|v| *v == format).unwrap_or(0);
    let track = ui::forms::segmented(
        "time-format",
        "Time Format",
        vec!["Browser".into(), "12h".into(), "24h".into()],
        selected,
        ui::forms::SegmentStyle::Default,
        p.p,
        {
            let weak = cx.weak_entity();
            move |index, _, cx| {
                let _ = weak.update(cx, |p, cx| {
                    let key = FORMATS[index];
                    let patch = json!({"display":{"timeFormat":key}});
                    if p.demo {
                        apply_settings(p, json!({"settings":patch}), cx);
                    } else {
                        p.run(
                            request!(r::put_account_settings(&Default::default()).json(&patch)),
                            apply_settings,
                            cx,
                        );
                    }
                    cx.notify()
                });
            }
        },
    );
    let clock = chrono::Local::now()
        .format(AccountClock::new(format).time_format())
        .to_string();
    col()
        .gap(px(8.))
        .child(line("Time Format", 12., 16., p.p.button).font_weight(FontWeight::BOLD))
        .child(row().child(track))
        .child(
            row()
                .gap(px(3.))
                .font_weight(FontWeight::MEDIUM)
                .child(line(
                    "Every time in the app is shown this way. It is now",
                    11.,
                    16.,
                    p.p.quiet,
                ))
                .child(line(format!("{clock}."), 11., 16., p.p.ink)),
        )
}
// Removing a different preset must leave the name and message being edited intact.
fn removed_preset(data: &mut Value, name: &str) {
    if let Some(rows) = data["presets"]["presets"].as_array_mut() {
        rows.retain(|p| p["name"] != name);
    }
}

#[test]
fn remove_only_the_acknowledged_account_preset() {
    let mut data = json!({"presets":{"presets":[{"name":"one"},{"name":"one-more"}]},"settings":{"enabled":true}});
    removed_preset(&mut data, "one");
    removed_preset(&mut data, "one");
    assert_eq!(
        data,
        json!({"presets":{"presets":[{"name":"one-more"}]},"settings":{"enabled":true}})
    );
}

fn preset_name(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
#[test]
fn normalize_preset_names() {
    assert_eq!(preset_name(" #Ship/IT.._NOW 42---"), "ship-it-now-42");
    assert_eq!(preset_name(" ### "), "");
    assert_eq!(preset_name("a-1"), "a-1");
}
pub(super) fn bind_preset_name(p: &Page, w: &mut gpui::Window, cx: &mut Ctx<Page>) {
    use gpui::Focusable;
    let editor = p.fields["name"].downgrade();
    cx.on_blur(&p.fields["name"].focus_handle(cx), w, move |p, _, cx| {
        if let Some(field) = editor.upgrade()
            && p.fields.get("name") == Some(&field)
        {
            let raw = field.read(cx).value();
            let name = preset_name(raw);
            if name != raw {
                field.update(cx, |e, cx| e.set_value(&name, cx));
                cx.notify();
            }
        }
    })
    .detach();
}
fn save_preset(p: &mut Page, cx: &mut Ctx<Page>) {
    let name = preset_name(&p.value("name", cx));
    p.fields["name"].update(cx, |e, cx| e.set_value(&name, cx));
    if name.is_empty() || p.value("body", cx).is_empty() {
        return;
    }
    let patch = json!({"name": name,"body":p.value("body",cx)});
    if let Some(old) = p.mode.strip_prefix("edit-") {
        p.run(
            request!(r::put_account_presets_name(old, &Default::default()).json(&patch)),
            Page::saved,
            cx,
        );
    } else {
        p.run(
            request!(r::post_account_presets(&Default::default()).json(&patch)),
            Page::saved,
            cx,
        );
    }
}
fn presets(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(data) = p.read(
        "presets",
        json!({"presets":[{"name":"review","body":"Review the changes and run tests."}]}),
        request!(r::get_account_presets()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let count = list(&data["presets"]).len();
    let rail = if p.dark { 0x71717b } else { 0x99a1af };
    let heading = |text: &str| {
        ui::rows::tracked(&text.to_uppercase(), 10., 1., rail, FontWeight::BOLD).ml(px(4.))
    };
    let mut b = col()
        .gap(px(16.))
        .child(row().justify_between().child(heading("Presets"))
            .child(line(format!("{count} SAVED"),9.,13.5,0x99a1af).font_weight(FontWeight::BOLD)
                .px(px(8.)).py(px(2.)).rounded(px(4.)).bg(rgb(p.p.hover)).border_1().border_color(rgb(p.p.line))))
        .child(line("Type # and a preset's name in a task or reply, and its message takes the name's place. These are offered in every workspace; where a workspace has its own preset of the same name, that one is used.",11.,17.875,p.p.quiet).font_weight(FontWeight::MEDIUM).px(px(4.)).whitespace_normal());
    let mut edit = Value::Null;
    if count == 0 {
        b = b.child(
            col()
                .items_center()
                .py(px(40.))
                .px(px(32.))
                .gap(px(8.))
                .border_2()
                .border_color(rgb(p.p.line))
                .rounded(px(4.))
                .text_center()
                .child(heading("No presets yet"))
                .child(
                    line(
                        r#"Add one below, like #pull-n-push for "pull latest main, tag and push"."#,
                        11.,
                        16.5,
                        p.p.quiet,
                    )
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_normal(),
                ),
        )
    }
    for preset in list(&data["presets"]) {
        let name = s(&preset["name"]).to_owned();
        let mode = format!("edit-{name}");
        if p.mode == mode {
            edit = preset.clone()
        }
        let row_mode = mode.clone();
        let edit = ui::rows::pressable(format!("edit-{name}"), format!("Edit #{name}"), p.p)
            .p(px(4.))
            .mt(px(-4.))
            .child(ui::icons::icon(
                r#"<path stroke-width="2" d="M15 5l4 4M4 20l5-1L21 7a3 3 0 00-4-4L5 15z"/>"#,
                16.,
                p.p.rail,
            ))
            .on_click(cx.listener(move |p, _, _, cx| {
                if !p.busy {
                    cx.stop_propagation();
                    p.set_mode(&mode);
                    cx.notify();
                }
            }));
        let target = name.clone();
        let remove = ui::rows::pressable(format!("remove-{name}"), format!("Remove #{name}"), p.p)
            .p(px(4.))
            .mt(px(-4.))
            .child(ui::icons::icon(
                r#"<path stroke-width="2" d="M3 6h18M6 6l1 15h10l1-15M9 6V3h6v3m-5 4v7m4-7v7"/>"#,
                16.,
                p.p.rail,
            ))
            .on_click(cx.listener(move |p, _, _, cx| {
                cx.stop_propagation();
                let name = target.clone();
                p.run(
                    request!(r::delete_account_presets_name(&name)),
                    move |p, _, _| removed_preset(&mut p.data, &name),
                    cx,
                )
            }));
        b = b.child(
            row()
                .id(format!("preset-row-{name}"))
                .cursor_pointer()
                .hover({
                    let ink = p.p.ink;
                    move |d| d.border_color(rgb(ink))
                })
                .on_click(cx.listener(move |p, _, _, cx| {
                    if !p.busy {
                        p.set_mode(&row_mode);
                        cx.notify()
                    }
                }))
                .flex_nowrap()
                .items_start()
                .p(px(16.))
                .border_1()
                .border_color(rgb(p.p.line))
                .bg(rgb(if p.dark { 0x202023 } else { 0xf9fafb }))
                .rounded(px(4.))
                .child(
                    col()
                        .min_w_0()
                        .flex_1()
                        .gap(px(4.))
                        .child(
                            line(format!("#{name}"), 12., 16., p.p.ink)
                                .font_family(ui::fonts::system_mono())
                                .font_weight(FontWeight::BOLD),
                        )
                        .child(
                            line(s(&preset["body"]).to_owned(), 11., 16.5, p.p.quiet)
                                .font_weight(FontWeight::MEDIUM)
                                .whitespace_normal()
                                .max_h(px(51.))
                                .overflow_hidden(),
                        ),
                )
                .child(edit)
                .child(remove),
        )
    }
    let editing = edit.is_object();
    if !p.fields.contains_key("name") {
        p.choices.insert("bind-preset-name".into(), String::new());
    }
    let name = p.submit_field("name", "Name", s(&edit["name"]), cx, save_preset);
    let message = p.input(
        "body",
        "Message",
        s(&edit["body"]),
        ui::editor::Mode::TextArea(4),
        cx,
    );
    for (key, hint) in [
        ("name", "pull-n-push"),
        ("body", "pull latest main, tag and push"),
    ] {
        if p.fields[key].read(cx).placeholder.is_none() {
            p.fields[key].update(cx, |e, _| {
                e.placeholder = Some(hint);
                if key == "name" {
                    e.code_face = Some(ui::fonts::system_mono());
                }
            });
        }
    }
    let blank = ["body", "name"]
        .iter()
        .any(|key| p.fields[*key].read(cx).value().trim().is_empty());
    b.child(
        div()
            .mt(px(16.))
            .mb(px(16.))
            .border_t_1()
            .border_color(rgb(p.p.line)),
    )
    .child(heading(&if editing {
        format!("Edit #{}", s(&edit["name"]))
    } else {
        "Add a Preset".into()
    }))
    .child(
        col().gap(px(8.)).child(name).child(
            line(
                "Lowercase letters and digits joined by hyphens, like skills.",
                11.,
                16.5,
                p.p.quiet,
            )
            .font_weight(FontWeight::MEDIUM),
        ),
    )
    .child(message)
    .child(
        row()
            .justify_end()
            .when(editing, |d| d.child(p.choose("Cancel", "", cx)))
            .child(p.action(
                ui::forms::Action::Primary,
                blank || p.busy,
                if editing { "Save Preset" } else { "Add Preset" },
                cx,
                |p, _, cx| save_preset(p, cx),
            )),
    )
}
fn danger(p: &Page, user: &Value, cx: &Ctx<Page>) -> View {
    let mut message = String::from(
        "Permanently delete your account and all of its data. This action is irreversible.",
    );
    let description = div()
        .text_size(px(11.))
        .line_height(px(16.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(p.p.quiet))
        .whitespace_normal();
    let description = if list(&user["exportsOff"]).iter().any(|v| v == "account") {
        description.child(message)
    } else {
        message.push_str(" If you want a copy, export your data from ");
        let start = message.len();
        message.push_str("Profile");
        let range = start..message.len();
        message.push_str(" first.");
        if !s(&user["accountId"]).is_empty() {
            message.push_str(" That export is of the account you are working on, not your own: switch to your own account to export that one too.");
        }
        let style = HighlightStyle {
            color: Some(rgb(p.p.ink).into()),
            font_weight: Some(FontWeight::BOLD),
            underline: Some(gpui::UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            ..Default::default()
        };
        let text = StyledText::new(message).with_highlights([(range.clone(), style)]);
        let owner = cx.weak_entity();
        let link = div()
            .id("delete-profile")
            .role(gpui::Role::Link)
            .aria_label("Profile")
            .focusable()
            .tab_stop(true)
            .on_key_down(cx.listener(|p, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "enter" {
                    p.go("/settings?tab=profile", cx);
                    cx.stop_propagation()
                }
            }))
            .child(gpui::InteractiveText::new("export-profile", text).on_click(
                vec![range],
                move |_, _, cx| {
                    let _ = owner.update(cx, |p, cx| p.go("/settings?tab=profile", cx));
                },
            ));
        description.child(link)
    };
    div()
        .flex()
        .gap(px(24.))
        .when_else(p.small, |d| d.flex_col(), |d| d.items_center())
        .p(px(24.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if p.dark { 0x82181a } else { 0xffc9c9 }))
        .bg(rgb(if p.dark { 0x27191b } else { 0xfef2f2 }))
        .child(
            col()
                .min_w_0()
                .when(!p.small, |d| d.flex_1())
                .gap(px(4.))
                .child(
                    line(
                        "Delete Account",
                        14.,
                        20.,
                        if p.dark { 0xff6467 } else { 0xe7000b },
                    )
                    .font_weight(FontWeight::BOLD),
                )
                .child(description),
        )
        .child(p.action(
            ui::forms::Action::Danger,
            false,
            "Delete my account",
            cx,
            |p, _, _| p.set_mode("delete"),
        ))
}

const GH_MARK: &str = r#"<path fill="black" stroke="none" d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.531 1.032 1.531 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0112 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0022 12.017C22 6.484 17.522 2 12 2z"/>"#;
const GL_MARK: &str = r#"<path fill="black" stroke="none" d="m23.6 9.593-.034-.086L20.3.981a.851.851 0 0 0-.336-.405.875.875 0 0 0-1 .054.875.875 0 0 0-.29.44l-2.206 6.748H7.538L5.332.97a.857.857 0 0 0-.29-.441.875.875 0 0 0-1-.054.859.859 0 0 0-.336.405L.433 9.502l-.032.086a6.066 6.066 0 0 0 2.012 7.01l.011.009.03.021 4.976 3.727 2.462 1.863 1.5 1.132a1.009 1.009 0 0 0 1.219 0l1.5-1.132 2.461-1.863 5.006-3.749.013-.01a6.068 6.068 0 0 0 2.009-7.003z"/>"#;
fn connections(p: &Page, cx: &Ctx<Page>) -> View {
    let mut body = col().gap(px(24.)).child(
        line(
            "Private repositories skills are imported from, in every workspace.",
            11.,
            16.5,
            p.p.quiet,
        )
        .font_weight(FontWeight::MEDIUM)
        .whitespace_normal(),
    );
    for (key, caption, svg) in [
        ("github", "PRIVATE REPOSITORIES", GH_MARK),
        ("gitlab", "PRIVATE PROJECTS", GL_MARK),
    ] {
        let data = &p.data[key];
        if data["enabled"] != true {
            continue;
        }
        let mark = || ui::icons::icon(svg, 14., p.p.ink);
        let installations = list(&data["installations"]);
        let connected = !s(&data["username"]).is_empty();
        let mut info = row()
            .when(p.small, |d| d.w_full())
            .min_w_0()
            .when(!p.small, |d| d.flex_1())
            .child(mark())
            .child(ui::rows::tracked(
                caption,
                9.,
                0.9,
                p.p.muted,
                FontWeight::BLACK,
            ));
        if key == "github" && installations.is_empty() {
            info = info.child(
                line(
                    "Connect GitHub to import from repositories you choose.",
                    11.,
                    16.5,
                    p.p.quiet,
                )
                .whitespace_normal()
                .when(p.small, |d| d.w_full()),
            );
        } else if key == "gitlab" && !connected {
            info = info.child(
                line(
                    format!(
                        "Connect GitLab to import from your projects on {}.",
                        s(&data["host"])
                    ),
                    11.,
                    16.5,
                    p.p.quiet,
                )
                .whitespace_normal()
                .when(p.small, |d| d.w_full()),
            );
        }
        let badge = |user: &str| {
            row()
                .gap(px(6.))
                .pl(px(8.))
                .pr(px(2.))
                .py(px(2.))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(p.p.line))
                .child(div().size(px(6.)).rounded_full().bg(rgb(0x22c55e)))
                .child(
                    line(user.to_owned(), 11., 16.5, p.p.ink)
                        .font_family(ui::fonts::system_mono())
                        .font_weight(FontWeight::SEMIBOLD),
                )
        };
        for install in installations {
            let id = install["installationId"].to_string();
            let message = format!("Disconnected {}.", s(&install["account"]));
            info=info.child(badge(s(&install["account"])).when(install["accountType"]=="Organization",|d|d.child(line("ORG",10.,15.,p.p.muted).font_weight(FontWeight::BOLD)))
                    .child(p.confirm_with(
                        "Disconnect",
                        &format!("disconnect-{id}"),"Disconnect GitHub",
                        format!("Private repositories of {} can no longer be imported. Skills already imported stay. The app stays installed on GitHub until you uninstall it there.",s(&install["account"])),
                        cx,
                        move |p, cx| {
                            let message=message.clone(); p.run(
                                request!(r::delete_github_installations_id(&id)),
                                move |p,_,_| {p.refresh();p.message=message;},
                                cx,
                            )
                        },
                    )),
            )
        }
        if let Some(user) = data["username"].as_str().filter(|s| !s.is_empty()) {
            let message = format!("Disconnected {user}.");
            info=info.child(badge(user).child(line(s(&data["host"]).to_owned(),9.,14.,p.p.muted).font_weight(FontWeight::BOLD)).child(p.confirm_with("Disconnect", "disconnect-gitlab","Disconnect GitLab",format!("Private projects of {user} can no longer be imported. Skills already imported stay. AgentRQ asks GitLab to revoke its access."), cx, move |p, cx| {
                        let message=message.clone();p.run(request!(r::delete_gitlab_connection()), move |p,_,_| {p.refresh();p.message=message;}, cx)
                    })),
            )
        }
        let mut section = div()
            .flex()
            .gap(px(if p.small { 8. } else { 12. }))
            .pt(px(12.))
            .border_t_1()
            .border_color(rgb(p.p.line))
            .when_else(
                p.small,
                |d| d.flex_col().items_start(),
                |d| d.items_center(),
            )
            .child(info);
        let action = match (key, connected, data["canWrite"] == true) {
            ("github", _, _) => Some((
                "installUrl",
                if installations.is_empty() {
                    "Connect GitHub"
                } else {
                    "Manage on GitHub"
                },
            )),
            (_, false, _) => Some(("authorizeUrl", "Connect GitLab")),
            (_, true, false) if data["writeAuthorizeUrl"].is_string() => {
                Some(("writeAuthorizeUrl", "Allow write access"))
            }
            _ => None,
        };
        if let Some((field, label)) = action {
            let url = s(&data[field]).to_owned();
            let enabled = url.starts_with("https://");
            section =
                section.child(
                    (if enabled {
                        ui::rows::pressable(field, label, p.p)
                    } else {
                        div().id(field).flex().items_center().opacity(0.5).tooltip(
                            ui::tooltip::title("The server did not provide a connection link."),
                        )
                    })
                    .flex_none()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(p.p.line))
                    .child(mark())
                    .child(ui::rows::tracked(
                        &label.to_uppercase(),
                        11.,
                        1.1,
                        p.p.ink,
                        FontWeight::BLACK,
                    ))
                    .when(enabled, |d| {
                        d.on_click(cx.listener(move |p, _, _, cx| p.panel(&url, cx)))
                    }),
                );
        }
        body = body.child(section);
    }
    body.child(p.button("Refresh", cx, |p, _, _| p.refresh()))
}
fn profile(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let user = &p.data["user"];
    let field = |label: &'static str, value: &Value| {
        let value = s(value).to_owned();
        col()
            .gap(px(8.))
            .min_w_0()
            .when(!p.small, |d| d.flex_1())
            .child(Style::Label.text(label, p.p))
            .child(
                line(
                    value.clone(),
                    14.,
                    20.,
                    if p.dark { 0xf4f4f5 } else { p.p.ink },
                )
                .id(label)
                .tooltip(ui::tooltip::title(value))
                .border_1()
                .border_color(rgb(p.p.rail))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(8.))
                .truncate()
                .bg(rgb(if p.dark { p.p.stage } else { p.p.hover })),
            )
    };
    let grid = || div().flex().gap(px(24.)).when(p.small, |d| d.flex_col());
    let mut identity = col()
        .gap(px(16.))
        .child(
            grid()
                .child(field("Name", &user["name"]))
                .child(field("Email", &user["email"])),
        )
        .child(Style::Help.text("As your sign-in provider gives them.", p.p));
    if user["region"].is_object() {
        identity=identity.child(grid().mt(px(16.)).child(field("Region",&user["region"]["name"])
            .child(Style::Help.text("Your account and its data stay in this region. They can't be moved to another.",p.p)))
            .when(!p.small,|d|d.child(div().flex_1())));
    }
    let mut description=col().gap(px(12.)).min_w_0().when(!p.tight,|d|d.flex_1())
        .child(p.help("A gzipped JSON file of your account's settings, presets, workspaces (archived ones too), memories, Pano docs, skills, events with their triggers and workflows, and every task with its conversation."));
    if let Some(name) = user["organizationName"].as_str().filter(|s| !s.is_empty()) {
        let words = StyledText::new(format!(
            "It is of {name}, the organization you are working in."
        ))
        .with_highlights([(
            9..9 + name.len(),
            HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
        )]);
        description = description.child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(p.p.ink))
                .child(words),
        );
    }
    let export_off = list(&user["exportsOff"]).iter().any(|v| v == "account");
    let export = div()
        .flex()
        .when_else(
            p.tight || export_off,
            |d| d.flex_col().gap(px(12.)),
            |d| d.items_center().gap(px(24.)),
        )
        .child(description)
        .child(
            p.export(None, cx)
                .when(p.tight && !export_off, |d| d.justify_end()),
        );
    let open = p.checked("left-behind", false);
    let label = "What does not come along, and what to do about it";
    let disclosure = ui::rows::pressable("left-behind", label, p.p)
        .aria_expanded(open)
        .child(
            line(
                format!("{}  {label}", if open { "▼" } else { "▶" }),
                12.,
                16.,
                if p.dark { 0xd4d4d8 } else { 0x4a5565 },
            )
            .font_weight(FontWeight::BOLD),
        )
        .on_click(cx.listener(move |p, _, _, cx| {
            p.choices.insert("left-behind".into(), (!open).to_string());
            cx.notify()
        }));
    let mut b = col()
        .gap(px(12.))
        .border_t_1()
        .border_color(rgb(if p.dark { 0x202023 } else { 0xf3f4f6 }))
        .pt(px(24.))
        .child(ui::rows::tracked(
            "YOUR DATA",
            10.,
            1.,
            p.p.muted,
            FontWeight::BOLD,
        ))
        .child(export)
        .child(disclosure);
    if open {
        for (title, body) in [
            (
                "Before you leave the old server",
                "Custom agents of your machines: open each machine’s page and write down the id, name and command of every custom agent, the ACP gateway if you set one, and your agents’ keys. They are kept on the machine only, and enrolling it on another server removes them.\nAttachments and files of Pano docs: are not in the file, which has a link to each. The new server fetches them from here after the import, if the people who run it allow that, and tells you which did not come. So keep this server running until then. Keep the file private: whoever has it can open those links.\nTeams and their projects: are not in this file. Export each team on its own page, and import it there on the new server. One person does it for all.",
            ),
            (
                "Set up again on the new server",
                "Machines: connect each machine to the new server by hand and add its custom agents, then choose machine and agent for each workspace again. Nothing in the file points to a machine.\nHooks: add them again and enter their inputs. Each gets a new URL and token, so change the address in the service that calls it.\nConnections: connect GitHub, GitLab, Slack, shared websites and browser notifications again, then Git Sync.\nAllowed tools and Allow all commands: turn them on again where you want them. A file never turns them on, but the import names the workspaces that had them.",
            ),
            (
                "Stays behind",
                "History: tool calls, plans, cards in messages, comments on Pano docs, which person wrote a message, the order you gave tasks by hand, and statistics.",
            ),
        ] {
            b = b.child(p.heading(title));
            for point in body.lines() {
                let end = point.find(':').unwrap_or_default();
                let text = StyledText::new(point).with_highlights([(
                    0..end,
                    HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    },
                )]);
                b = b.child(
                    row().flex_nowrap().items_start().child(p.help("•")).child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(rgb(p.p.quiet))
                            .whitespace_normal()
                            .child(text),
                    ),
                );
            }
        }
    }
    if user["closed"].is_null() {
        b = b.child(p.import(false, cx))
    }
    col().gap(px(32.)).child(identity).child(b)
}
pub(super) fn pending(p: &Page, cx: &Ctx<Page>) -> View {
    let nav = tabs(
        &p.data["user"],
        p.data["github"]["enabled"] == true || p.data["gitlab"]["enabled"] == true,
        p.member(),
    );
    let asked = p.query("tab");
    let tab = if asked.is_empty() { "general" } else { &asked };
    layout(p, &nav, tab, p.wait(cx), cx)
}
fn layout(p: &Page, nav: &[(&str, &str)], tab: &str, body: View, cx: &Ctx<Page>) -> View {
    p.layout(
        "Settings",
        "Account settings · these hold in every workspace",
        p.tabs(nav, tab, body, cx),
    )
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let user = p.data["user"].clone();
    if p.data["removed"].is_string() || super::account::membership_closed(&user) {
        return account_delete::recovery(p, cx);
    }
    if (has(&user, "authn") || has(&user, "stripe")) && p.accounts(cx).is_none() {
        return pending(p, cx);
    }
    let connected = p.query("demo") != "core";
    let Some(gh) = p.read(
        "github",
        json!({"enabled":connected,"installations":[{"account":"Studio","installationId":33}]}),
        |api, _| async move {
            Ok(serde_json::to_value(
                r::get_github().send(&api).await.unwrap_or_default(),
            )?)
        },
        cx,
    ) else {
        return pending(p, cx);
    };
    let Some(gl) = p.read(
        "gitlab",
        json!({"enabled":connected,"username":"kai"}),
        |api, _| async move {
            Ok(serde_json::to_value(
                r::get_gitlab().send(&api).await.unwrap_or_default(),
            )?)
        },
        cx,
    ) else {
        return pending(p, cx);
    };
    let member = p.member();
    let nav = tabs(
        &user,
        gh["enabled"] == true || gl["enabled"] == true,
        member,
    );
    let asked = p.query("tab");
    if asked == BILLING && member && has(&user, "stripe") {
        return billing::render(p, cx);
    }
    let tab = nav.iter().find(|t| t.0 == asked).map_or("general", |t| t.0);
    if matches!(tab, "general" | "notifications")
        && p.read(
            "settings",
            json!({"settings":{"display":{"timeFormat":"browser"}}}),
            move |api, account| async move {
                let result = request!(r::get_account_settings())(api, account).await;
                if tab == "notifications" {
                    news_read(result)
                } else {
                    result
                }
            },
            cx,
        )
        .is_none()
        && tab == "general"
    {
        return pending(p, cx);
    }
    let body = match tab {
        "notifications" => account_notifications::render(p, cx),
        "presets" => presets(p, cx),
        "profile" => profile(p, cx),
        "connections" => connections(p, cx),
        ORG => account_organization::render(p, cx),
        BILLING => billing::panel(p, cx),
        "danger" => danger(p, &user, cx),
        _ => general(p, cx),
    };
    layout(p, &nav, tab, body, cx)
}
#[test]
fn closed_member_and_core_tabs() {
    let keys = |u: &Value, c, m| tabs(u, c, m).into_iter().map(|t| t.0).collect::<Vec<_>>();
    assert_eq!(
        keys(&Value::Null, false, false),
        ["general", "notifications", "presets", "profile", "danger"]
    );
    let mut u = json!({"addons":["authn","stripe"],"closed":{}});
    assert_eq!(
        keys(&u, true, true),
        [
            "general",
            "notifications",
            "connections",
            "profile",
            ORG,
            "danger"
        ]
    );
    u["closed"] = Value::Null;
    assert!(keys(&u, true, false).contains(&BILLING))
}

/// A disposable local server only. Exercises the authenticated client, including
/// the optional fields not present in the core schema.
#[tokio::test]
#[ignore = "requires a fresh loopback test server and AGENTRQ_ACCOUNT_TEST_TOKEN"]
async fn pinned_account() -> client::api::Result<()> {
    let token = std::env::var("AGENTRQ_ACCOUNT_TEST_TOKEN").unwrap();
    let dir = std::env::temp_dir().join(format!("account-test-{}", std::process::id()));
    let mut profiles = client::session::Profiles::open(dir.clone())?;
    let config = profiles.choose("http://localhost:3000").await?;
    assert_eq!(config.root_login_enabled, Some(true));
    let session = profiles.active()?;
    let user = serde_json::to_value(session.password(&token).await?)?;
    let api = &session.api;
    let before = serde_json::to_value(r::get_account_settings().send(api).await?)?;
    let patch = json!({"display":{"timeFormat":"24h"},"email":{"news":"on"}});
    let saved = serde_json::to_value(
        r::put_account_settings(&Default::default())
            .json(&patch)
            .send(api)
            .await?,
    )?;
    assert_eq!(saved["settings"]["display"]["timeFormat"], "24h");
    assert_eq!(saved["settings"]["email"]["news"], "on");
    r::put_account_settings(&Default::default())
        .json(&before["settings"])
        .send(api)
        .await?;
    let name = format!("test{}", std::process::id());
    r::post_account_presets(&Default::default())
        .json(&json!({"name":name,"body":"Test account"}))
        .send(api)
        .await?;
    let presets = r::get_account_presets().send(api).await?;
    assert!(
        presets
            .presets
            .unwrap_or_default()
            .iter()
            .any(|p| p.name.as_ref() == Some(&name))
    );
    r::put_account_presets_name(&name, &Default::default())
        .json(&json!({"name":name,"body":"Updated"}))
        .send(api)
        .await?;
    r::delete_account_presets_name(&name).send(api).await?;
    let github = r::get_github().send(api).await?;
    let gitlab = r::get_gitlab().send(api).await?;
    assert_eq!(github.enabled, Some(false));
    assert_eq!(gitlab.enabled, Some(false));
    for addon in ["authn", "teams", "stripe", "projects", "webhook"] {
        assert!(!has(&user, addon));
    }
    assert_eq!(tabs(&user, false, false).len(), 5);
    assert!(matches!(
        r::get_teams().send(api).await,
        Err(Error::Http(404, _))
    ));
    assert!(r::get_account_import().send(api).await?.max_bytes.is_some());
    let file = r::get_account_export().send(api).await?;
    assert!(file.starts_with(&[31, 139]));
    let preview = r::post_account_import(file.clone())
        .send(api)
        .await?
        .import
        .unwrap();
    assert_eq!(preview.status.as_deref(), Some("checked"));
    let confirmed = r::post_account_import(file)
        .query("confirm", true)
        .query("approval", preview.approval.unwrap_or_default())
        .send(api)
        .await?;
    assert_eq!(confirmed.import.unwrap().status.as_deref(), Some("queued"));
    for attempt in 0..50 {
        let status = r::get_account_import()
            .send(api)
            .await?
            .import
            .unwrap()
            .status
            .unwrap();
        if !matches!(status.as_str(), "queued" | "running") {
            assert_eq!(status, "done");
            break;
        }
        assert!(attempt < 49, "import still pending");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    session.sign_out(false).await?;
    drop(profiles);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
