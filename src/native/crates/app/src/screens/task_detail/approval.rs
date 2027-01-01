// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Keep the original clipboard payload separate from the visible, folded input.
use super::*;
use crate::records::visible;
use serde_json::Value;

struct Input {
    label: &'static str,
    main: String,
    args: String,
    copy: String,
}
fn input(raw: &str) -> Input {
    let fallback = || Input {
        label: "Input",
        main: visible(raw.trim_matches([' ', '\n', '\t'])),
        args: String::new(),
        copy: raw.into(),
    };
    let Ok(Value::Object(object)) = serde_json::from_str(raw) else {
        return fallback();
    };
    // Preserve order, duplicate members and number spellings. Only split at
    // commas outside strings and nested objects after validating the JSON.
    let mut fields = vec![];
    let mut quoted = false;
    let mut escaped = false;
    let mut depth = 0;
    let mut start = 0;
    let mut colon = 0;
    for (i, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if quoted && ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            continue;
        }
        match ch {
            '{' | '[' => {
                depth += 1;
                if depth == 1 {
                    start = i + 1
                }
            }
            ':' if depth == 1 => colon = i,
            '}' | ',' if depth == 1 => {
                if colon <= start {
                    return fallback();
                }
                let Ok(key) = serde_json::from_str::<String>(raw[start..colon].trim()) else {
                    return fallback();
                };
                fields.push((key, raw[colon + 1..i].trim()));
                start = i + 1;
            }
            '}' | ']' => depth -= 1,
            _ => {}
        }
    }
    if fields.len() != object.len() {
        return fallback();
    }
    let (key, label, main) = [
        ("command", "Command"),
        ("file_path", "File"),
        ("filePath", "File"),
        ("notebook_path", "File"),
        ("path", "File"),
        ("url", "Address"),
    ]
    .into_iter()
    .find_map(|(k, label)| Some((k, label, object.get(k)?.as_str().filter(|v| !v.is_empty())?)))
    .unwrap_or(("", "", ""));
    let args = fields
        .into_iter()
        .filter(|(k, _)| main.is_empty() || k != key)
        .map(|(k, v)| {
            let name = if !k.is_empty()
                && k.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
            {
                k.clone()
            } else {
                Value::String(k.clone()).to_string()
            };
            // A string stays quoted, so a line break in it cannot pass for
            // the next argument.
            let value = match &object[&k] {
                Value::String(s) => Value::String(s.clone()).to_string(),
                _ => v.to_owned(),
            };
            visible(&format!("{name}: {value}"))
        })
        .collect::<Vec<_>>()
        .join("\n");
    Input {
        label,
        main: visible(main),
        args,
        copy: if main.is_empty() {
            raw.into()
        } else {
            main.into()
        },
    }
}
/// Whether a verdict can be given. Allow Once answers this call, so a partial
/// or folded input is the person's to judge, as on the web. Always Allow also
/// covers later calls and waits until all of the input was shown.
fn offered(label: &str, no_request: bool, complete: bool, unread: bool) -> bool {
    !no_request && (label != "Always Allow" || complete && !unread)
}
pub(in crate::shell) fn search_text(m: &Message, out: &mut Vec<content::find::Text>) {
    use content::find::Text::Label;
    let Some(content::activity::Activity::Permission {
        tool,
        input: shown,
        reason,
        ..
    }) = &m.activity
    else {
        return;
    };
    out.push(Label(0, "Action", tool.clone()));
    if m.metadata["status"] != "pending" {
        out.push(Label(0, "Arguments", shown.clone()));
        return;
    }
    let data = input(&original(m, &["inputPreview", "input_preview", "args"]));
    if !reason.is_empty() && reason != &data.main {
        out.push(Label(
            0,
            "reason",
            format!("The agent's own words: {reason}"),
        ));
    }
    if !shown.is_empty() {
        let args = if data.main.is_empty() {
            "Arguments"
        } else {
            "Other arguments"
        };
        out.push(Label(0, data.label, data.main));
        out.push(Label(0, args, data.args));
    }
}

fn original(m: &Message, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|k| m.metadata[*k].as_str().filter(|s| !s.is_empty()))
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn card(
    m: &Message,
    key: &Key,
    i: usize,
    opened: Option<bool>,
    find: &content::find::Highlights,
    readonly: bool,
    narrow: bool,
    p: Palette,
    cx: &Context<Desktop>,
) -> Div {
    let Some(content::activity::Activity::Permission {
        tool,
        input: shown,
        complete,
        reason,
        ..
    }) = &m.activity
    else {
        return div();
    };
    let raw = original(m, &["inputPreview", "input_preview", "args"]);
    let status = m.metadata["status"].as_str().unwrap_or_default();
    let pending = status == "pending";
    // Revealing a search hit does not count as reviewing a request.
    let expanded = opened.unwrap_or_default() || find.active.is_some();
    let k = key.clone();
    let mid = m.id.clone();
    let toggle = move |t: &mut Desktop, _: &mut Window, _: &mut Context<Desktop>| {
        if let Some(t) = t.threads.get_mut(&k) {
            t.chat.reviewed.insert(mid.clone(), !expanded);
            t.list.remeasure_items(i..i + 1);
        }
    };
    let small = |s: String| text(s, 9., 13.5, p.quiet).font_weight(FontWeight::SEMIBOLD);
    let header=row().bg(rgb(p.hover)).border_b_1().border_color(rgb(p.line)).px(px(12.)).py(px(8.)).gap(px(8.)).child(icon(r#"<path stroke-width="2" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z"/>"#,14.,0xeab308)).child(text("Authorization Required",10.,15.,p.ink).font_weight(FontWeight::SEMIBOLD).flex_1()).when(!narrow,|d|d.child(small(m.request.clone())));
    let card = column()
        .mt(px(16.))
        .border_1()
        .border_color(rgb(p.line))
        .rounded(px(4.))
        .overflow_hidden()
        .bg(rgb(p.stage))
        .shadow(ui::theme::shadow_sm())
        .child(header);
    let mut body = column().p(px(12.)).gap(px(12.)).min_w_0();
    let field = |name: &'static str, shown: String, copy: Option<String>| {
        column()
            .gap(px(2.))
            .child(small(name.into()).line_height(px(24.)))
            .child(
                find.field(0, name, shown, 10., 15., p.ink)
                    .font_family(ui::fonts::system_mono())
                    .relative()
                    .p(px(12.))
                    .pr(px(32.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(if p.stage == theme::DARK.stage {
                        0x09090b
                    } else {
                        0xf9fafb
                    }))
                    .when_some(copy, |d, s| {
                        d.child(
                            ui::copy::button(format!("copy-{i}-{name}"), "Copy", s, p)
                                .absolute()
                                .right(px(6.))
                                .top(px(6.))
                                .size(px(18.)),
                        )
                    }),
            )
    };
    if !pending {
        let verdict = match status {
            "allow" => "Allowed",
            "allow_always" => "Always",
            "cancel" | "cancelled" => "Stopped",
            _ => "Denied",
        };
        let ink = if matches!(status, "allow" | "allow_always") {
            p.button
        } else {
            0xef4444
        };
        body = body.child(
            button(
                format!("resolved-{i}"),
                format!("{tool} {verdict}"),
                p,
                cx,
                toggle.clone(),
            )
            .px(px(12.))
            .py(px(8.))
            .border_1()
            .border_color(rgb(p.line))
            .gap(px(8.))
            .child(text(tool.clone(), 10., 15., ink).flex_1().truncate())
            .child(text(verdict, 9., 13.5, ink))
            .child(if expanded { "⌃" } else { "⌄" }),
        );
        if !expanded {
            return card.child(body);
        }
    }
    body = body.child(field(
        "Action",
        tool.clone(),
        Some(original(m, &["toolName", "tool_name", "tool"])),
    ));
    if !pending {
        if !shown.is_empty() {
            body = body.child(field("Arguments", shown.clone(), Some(raw)))
        }
        return card.child(body);
    }
    let data = input(&raw);
    let mut folded = false;
    if !shown.is_empty() {
        let mut copy = Some(data.copy);
        for (name, s) in [
            (data.label, &data.main),
            (
                if data.main.is_empty() {
                    "Arguments"
                } else {
                    "Other arguments"
                },
                &data.args,
            ),
        ] {
            if s.is_empty() {
                continue;
            }
            let excerpt = approval_excerpt(s);
            folded |= excerpt.is_some();
            body = body.child(field(
                name,
                if expanded {
                    s.clone()
                } else {
                    excerpt.unwrap_or_else(|| s.clone())
                },
                copy.take(),
            ));
        }
    }
    if folded {
        let title = if expanded { "Fold" } else { "Show all of it" };
        body = body.child(
            button(format!("approval-fold-{i}"), title, p, cx, toggle)
                .child(text(title, 10., 15., p.quiet).underline()),
        );
    }
    if !complete {
        body=body.child(text(if shown.is_empty(){"The agent did not send what it will do."}else{"The agent sent only a part of this. What it will do may be more than what is shown."},10.,15.,p.pending))
    }
    if !reason.is_empty() && reason != &data.main {
        body = body.child(find.field(
            0,
            "reason",
            format!("The agent's own words: {reason}"),
            11.,
            16.5,
            p.quiet,
        ))
    }
    if !readonly {
        let mut actions = row()
            .flex_wrap()
            .pt(px(8.))
            .border_t_1()
            .border_color(rgb(p.line))
            .gap(px(8.));
        for label in ["Allow Once", "Always Allow", "Deny"] {
            let k = key.clone();
            let id = m.id.clone();
            let req = m.request.clone();
            let disabled = !offered(label, req.is_empty(), *complete, folded && opened.is_none());
            use ui::forms::Action;
            let colors = match label {
                "Deny" => Action::QuietDanger,
                "Allow Once" => Action::Primary,
                _ => Action::Secondary,
            }
            .colors(p);
            let caption = if label == "Always Allow" {
                text(label, 10., 15., colors.ink).font_weight(FontWeight::SEMIBOLD)
            } else {
                ui::rows::tracked(&label.to_uppercase(), 10., 1., colors.ink, FontWeight::BOLD)
            };
            let item = row()
                .h(px(29.))
                .justify_center()
                .px(px(if label == "Always Allow" { 12. } else { 10. }))
                .bg(rgb(colors.fill))
                .border_1()
                .border_color(rgb(colors.edge))
                .rounded(px(4.))
                .child(caption);
            if disabled {
                actions = actions.child(item.opacity(0.5));
                continue;
            }
            actions = actions.child(
                answer(format!("{label}-{i}"), label, p, cx, move |t, _, _| {
                    if !t.connection.team_id.is_empty()
                        || t.board.archived.contains(&k.space)
                        || !t.threads.get(&k).is_some_and(|t| {
                            t.messages.iter().any(|m| {
                                m.id == id && m.request == req && m.metadata["status"] == "pending"
                            })
                        })
                    {
                        return;
                    }
                    t.dispatch(if label == "Always Allow" {
                        Command::AlwaysAllow(k.clone(), id.clone(), req.clone())
                    } else {
                        Command::Permission(
                            k.clone(),
                            id.clone(),
                            req.clone(),
                            label == "Allow Once",
                        )
                    })
                })
                .child(item),
            );
        }
        if folded && opened.is_none() {
            actions = actions.child(text("Show all of it to always allow.", 10., 15., p.quiet))
        }
        body = body.child(actions);
    }
    card.child(body)
}
#[std::prelude::v1::test]
fn original_and_visible_are_distinct() {
    let v = input(
        r#"{"command":"a\nb\u200b","options":{"foo":1,"bar":2},"timeout":1234567890123456789}"#,
    );
    assert_eq!(v.copy, "a\nb\u{200b}");
    assert_eq!(v.main, "a\nb⟨U+200B⟩");
    assert_eq!(
        v.args,
        "options: {\"foo\":1,\"bar\":2}\ntimeout: 1234567890123456789"
    );
    assert_eq!(input(r#"{"url":"https://example.org"}"#).label, "Address");
    assert_eq!(input(r#"{"file_path":"src/a"}"#).label, "File");
    for s in [r#"{"command":"a","command":"b"}"#, "bad", "{}"] {
        assert_eq!(input(s).main, s)
    }
    assert_eq!(input(r#"{"a":"b,c"}"#).args, r#"a: "b,c""#);
    assert_eq!(input(r#"{"a":"x\nb: 1"}"#).args, r#"a: "x\nb: 1""#);
}
#[std::prelude::v1::test]
fn a_partial_input_can_be_allowed_once_but_not_always() {
    for label in ["Allow Once", "Deny"] {
        assert!(offered(label, false, false, true), "{label}");
        assert!(!offered(label, true, true, false), "{label}");
    }
    assert!(offered("Always Allow", false, true, false));
    assert!(!offered("Always Allow", false, false, false));
    assert!(!offered("Always Allow", false, true, true));
}
