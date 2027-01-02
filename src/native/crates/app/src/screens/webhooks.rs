// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace-only Webhooks settings. Forks inherit the parent's endpoints.
use super::account::*;
const TAB: &str = "addon-webhook-webhooks";
pub(crate) fn selected(path: &str) -> bool {
    super::account::query(path, "tab") == TAB
}
fn address(workspace: &str) -> String {
    format!("/workspaces/{workspace}/settings?tab={TAB}")
}

use gpui::{FontWeight as Weight, div, rgb, rgba};
use ui::{
    fonts::system_mono,
    forms::{Action, SegmentStyle, Toggle, segmented},
    icons::icon,
    rows::{button, tracked},
};
pub(crate) const ICON: &str = r#"<path stroke-width="2" d="M18 16.98h-5.99c-1.1 0-1.95.94-2.48 1.9A4 4 0 012 17c.01-.7.2-1.4.57-2M6 17l3.13-5.78c.53-.97.1-2.18-.5-3.1a4 4 0 116.89-4.06M12 6l3.13 5.73C15.66 12.7 16.9 13 18 13a4 4 0 010 8"/>"#;
const BACK: &str = r#"<path stroke-width="2" d="M15 5l-7 7 7 7"/>"#;
const NEXT: &str = r#"<path stroke-width="2" d="M9 5l7 7-7 7"/>"#;
const DOWN: &str = r#"<path stroke-width="2" d="M5 9l7 7 7-7"/>"#;
pub(super) const THROTTLED: &str =
    "Too many endpoint checks just now. Wait a minute, then try again.";

fn when(v: &Value, cx: &Ctx<Page>) -> String {
    let clock = cx
        .try_global::<crate::shell::AccountClock>()
        .is_some_and(|v| v.0);
    chrono::DateTime::parse_from_rfc3339(s(v))
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format(if clock {
                    "%b %-d, %H:%M"
                } else {
                    "%b %-d, %I:%M %p"
                })
                .to_string()
        })
        .unwrap_or_default()
}
fn state(h: &Value) -> &'static str {
    match (h["enabled"] == true, s(&h["disabledReason"])) {
        (true, _) if !s(&h["failingSince"]).is_empty() => "Failing",
        (true, _) => "On",
        (_, "failing") => "Turned off: failing",
        (_, "imported") => "Off: new secret",
        (_, "replaced") => "Off: replaced",
        _ => "Off",
    }
}
fn tone(p: &Page, h: &Value) -> (u32, u32) {
    match state(h) {
        "On" => (0x00bc7d, if p.dark { 0x00d492 } else { 0x007a55 }),
        "Failing" => (0xfe9a00, if p.dark { 0xffb900 } else { 0xbb4d00 }),
        "Turned off: failing" => (0xfb2c36, if p.dark { 0xff6467 } else { 0xc10007 }),
        _ => (if p.dark { 0x52525c } else { 0xd1d5dc }, p.p.quiet),
    }
}
fn dot(p: &Page, h: &Value) -> View {
    div()
        .flex_none()
        .size(px(8.))
        .rounded_full()
        .bg(rgb(tone(p, h).0))
}
fn caption(p: &Page, text: &str) -> View {
    tracked(&text.to_uppercase(), 10., 1., p.p.muted, Weight::BOLD).line_height(px(15.))
}
fn frame(p: &Page) -> View {
    col()
        .min_w_0()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if p.dark { 0x27272a } else { 0xf3f4f6 }))
        .p(px(16.))
        .gap(px(12.))
}
fn chip(p: &Page, event: &str, light: bool) -> View {
    line(
        if event == "*" { "All events" } else { event }.to_owned(),
        10.,
        15.,
        p.p.ink,
    )
    .font_family(system_mono())
    .font_weight(Weight::SEMIBOLD)
    .px(px(6.))
    .py(px(2.))
    .rounded(px(4.))
    .bg(rgb(if light { p.p.stage } else { p.p.hover }))
    .border_1()
    .border_color(rgb(p.p.line))
}
fn pill(p: &Page, state: &str) -> View {
    let (fg, bg, dk) = match state {
        "succeeded" => (0x007a55, 0xecfdf5, 0x5ee9b5),
        "failed" => (0xc10007, 0xfef2f2, 0xffa2a2),
        "pending" => (0xbb4d00, 0xfffbeb, 0xffd230),
        _ => (0x4a5565, 0xf3f4f6, 0xd4d4d8),
    };
    tracked(
        &state.to_uppercase(),
        10.,
        1.,
        if p.dark { dk } else { fg },
        Weight::BLACK,
    )
    .line_height(px(15.))
    .rounded(px(4.))
    .px(px(6.))
    .py(px(2.))
    .bg(rgba(if p.dark { dk << 8 | 26 } else { bg << 8 | 255 }))
}
fn small_button(
    p: &Page,
    id: &'static str,
    label: &'static str,
    path: &'static str,
    cx: &Ctx<Page>,
    act: fn(&mut Page, &mut Ctx<Page>),
) -> View {
    div().child(
        button(
            id,
            label,
            p.p,
            cx.listener(move |p, _, _, cx| {
                if !p.busy {
                    act(p, cx);
                    cx.notify()
                }
            }),
        )
        .justify_center()
        .size(px(32.))
        .child(icon(path, 16., p.p.muted))
        .tooltip(ui::tooltip::title(label)),
    )
}
fn alert(p: &Page, msg: String, danger: bool) -> View {
    let (fg, border, bg) = match (p.dark, danger) {
        (true, true) => (0xffa2a2, 0x82181a, 0x380e12),
        (true, false) => (0xffd230, 0x7b3306, 0x312310),
        (false, true) => (0xc10007, 0xffc9c9, 0xfef2f2),
        (false, false) => (0xbb4d00, 0xffdf20, 0xfffbeb),
    };
    row()
        .flex_nowrap()
        .items_start()
        .px(px(12.))
        .py(px(10.))
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(bg))
        .rounded(px(4.))
        .child(icon(
            r#"<path stroke-width="2" d="M12 3L2 20h20L12 3zM12 9v4m0 3v.2"/>"#,
            16.,
            fg,
        ))
        .child(line(msg, 12., 19.5, fg).flex_1().min_w_0())
}
fn hook_list(p: &Page, ws: &str, hooks: &[Value], parent: &str, cx: &Ctx<Page>) -> View {
    let full = hooks.len() >= 10;
    let add = |id| {
        div()
            .id(id)
            .relative()
            .child(
                Action::Primary
                    .render(
                        "add-webhook",
                        "Add webhook",
                        p.p,
                        full,
                        cx.listener(|p, _, _, cx| {
                            if !p.busy {
                                p.set_mode("add");
                                cx.notify()
                            }
                        }),
                    )
                    .pl(px(42.)),
            )
            .child(div().absolute().top(px(12.)).left(px(21.)).child(icon(
                ui::icons::ADD,
                14.,
                Action::Primary.colors(p.p).ink,
            )))
            .when(full, |d| {
                d.tooltip(ui::tooltip::title("A workspace has up to 10 webhooks"))
            })
    };
    let mut intro=row().items_start().gap(px(16.)).when(!p.tight,|d|d.flex_nowrap()).child(col().min_w_0().when(!p.tight,|d|d.flex_1()).gap(px(4.)).child(row().child(caption(p,"Webhooks")).child(line(format!("{} of 10",hooks.len()),10.,15.,p.p.quiet).font_weight(Weight::BOLD).rounded_full().px(px(5.)).bg(rgb(p.p.hover)))).child(line("Send this workspace's events to your own endpoints as they happen, signed so they can tell the events came from AgentRQ.",11.,18.,p.p.quiet)));
    if hooks.is_empty() {
        intro = row().child(caption(p, "Webhooks"));
    } else if parent.is_empty() {
        intro = intro.child(add("webhook-add"))
    }
    let mut b = col().gap(px(24.)).child(intro);
    if !parent.is_empty() {
        let name = s(&p.data["workspace"]["workspace"]["forkOfName"]);
        let name = if name.is_empty() { parent } else { name };
        let to = address(parent);
        b = b.child(
            frame(p)
                .child(line(
                    format!(
                        "These are {name}'s webhooks, and this fork's events are sent to them too."
                    ),
                    12.,
                    18.,
                    p.p.quiet,
                ))
                .child(
                    button(
                        "parent",
                        "Manage on parent",
                        p.p,
                        cx.listener(move |p, _, _, cx| p.go(&to, cx)),
                    )
                    .self_start()
                    .child(
                        line(
                            format!("Change them in {name}'s settings."),
                            12.,
                            18.,
                            p.p.ink,
                        )
                        .underline(),
                    ),
                ),
        );
    }
    if hooks.is_empty() {
        let explanation = concat!(
            "A webhook sends an HTTP POST to your URL each time something happens here: ",
            "a task is created or completed, a message arrives, a Pano doc changes. ",
            "Use it to post to chat, start a build or keep another system in step."
        );
        return b.child(
            frame(p)
                .border_2()
                .border_dashed()
                .gap_0()
                .items_center()
                .text_center()
                .px(px(if p.tight { 24. } else { 40. }))
                .py(px(48.))
                .bg(rgba(if p.dark { 0x18181b4d } else { 0xf9fafb4d }))
                .child(
                    row()
                        .size(px(48.))
                        .rounded_full()
                        .justify_center()
                        .border_1()
                        .border_color(rgb(if p.dark { 0x3f3f46 } else { 0xf3f4f6 }))
                        .bg(rgb(if p.dark { 0x27272a } else { 0xffffff }))
                        .shadow_sm()
                        .mb(px(16.))
                        .child(icon(ICON, 24., p.p.muted)),
                )
                .child(tracked("NO WEBHOOKS YET", 10., 1., p.p.quiet, Weight::BOLD))
                .child(
                    line(explanation, 11., 17.875, p.p.quiet)
                        .mt(px(8.))
                        .font_weight(Weight::MEDIUM)
                        .max_w(px(448.)),
                )
                .when(parent.is_empty(), |d| d.child(add("empty-add").mt(px(20.)))),
        );
    }
    let mut rows = col().gap(px(12.));
    for (i, h) in hooks.iter().enumerate() {
        let events = list(&h["events"]);
        let all = events.iter().any(|e| e == "*");
        let summary = if all {
            "All events".into()
        } else if events.len() == 1 {
            "1 event".into()
        } else {
            format!("{} events", events.len())
        };
        let mut tags = row()
            .gap(px(6.))
            .child(line(state(h), 11., 16., tone(p, h).1).font_weight(Weight::SEMIBOLD))
            .child(line("·", 11., 16., p.p.muted))
            .child(line(summary, 11., 16., p.p.quiet).font_weight(Weight::SEMIBOLD));
        if !all {
            for event in events.iter().take(3) {
                tags = tags.child(chip(p, s(event), true))
            }
            if events.len() > 3 {
                tags = tags.child(line(format!("+{}", events.len() - 3), 10., 15., p.p.muted))
            }
        }
        let addr = format!("{}&webhook={}", address(ws), s(&h["id"]));
        let url = s(&h["url"]);
        let left = col()
            .gap(px(6.))
            .min_w_0()
            .when(!p.tight, |d| d.flex_1())
            .child(
                row().flex_nowrap().child(dot(p, h)).child(
                    line(url.to_owned(), 12., 16., p.p.ink)
                        .font_family(system_mono())
                        .font_weight(Weight::SEMIBOLD)
                        .min_w_0()
                        .truncate(),
                ),
            )
            .child(
                col()
                    .ml(px(16.))
                    .gap(px(8.))
                    .when(!s(&h["description"]).is_empty(), |d| {
                        d.child(line(s(&h["description"]).to_owned(), 12., 16., p.p.quiet))
                    })
                    .child(tags),
            );
        let last = if h["lastDeliveryAt"].is_string() {
            row().child(pill(p, s(&h["lastStatus"]))).child(line(
                when(&h["lastDeliveryAt"], cx),
                11.,
                16.,
                p.p.muted,
            ))
        } else {
            row().child(line("Nothing sent yet", 11., 16., p.p.muted))
        };
        rows = rows.child(
            button(
                ("webhook", i),
                format!("Open the webhook to {url}"),
                p.p,
                cx.listener(move |p, _, _, cx| p.go(&addr, cx)),
            )
            .p(px(16.))
            .border_1()
            .border_color(rgb(if p.dark { 0x27272a } else { 0xf3f4f6 }))
            .bg(rgba(if p.dark { 0x27272a80 } else { 0xf9fafbff }))
            .rounded(px(4.))
            .shadow_sm()
            .min_h(px(80.))
            .items_start()
            .gap(px(8.))
            .when(p.tight, |d| d.flex_col())
            .child(left)
            .child(last.child(icon(NEXT, 16., p.p.muted))),
        )
    }
    b.child(rows)
}

fn response(status: i64) -> (&'static str, String) {
    match status {
        0 => ("pending", "—".into()),
        -2 => ("skipped", "—".into()),
        -1 => ("failed", "no answer".into()),
        200..=299 => ("succeeded", status.to_string()),
        _ => ("failed", status.to_string()),
    }
}
fn pending(v: &Value) -> bool {
    list(&v["deliveries"]).iter().any(|d| d["status"] == 0)
}
fn refresh_log(p: &mut Page, cx: &mut Ctx<Page>) {
    let limit = list(&p.data["deliveries"]["deliveries"])
        .len()
        .clamp(25, 100);
    let req = r::get_workspaces_id_webhooks_hook_deliveries(&p.segment(2), &p.query("webhook"))
        .query("limit", limit);
    let fetch = request!(req);
    p.run(
        move |api, account| async move {
            let result: client::api::Result<Value> = fetch(api, account).await;
            Ok(result.unwrap_or(Value::Null))
        },
        move |p, mut v, _| {
            if !v.is_null() {
                v["end"] = json!(list(&v["deliveries"]).len() < limit);
                p.data["deliveries"] = v
            }
        },
        cx,
    );
}
fn follow(p: &mut Page, cx: &mut Ctx<Page>) {
    let n = p.data["polls"].as_u64().unwrap_or(0);
    if p.demo || n >= 15 || p.data["timer"] == true || !pending(&p.data["deliveries"]) {
        return;
    }
    p.data["timer"] = json!(true);
    let path = p.path.clone();
    cx.spawn(async move |view, cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(2))
            .await;
        let _ = view.update(cx, |p, cx| {
            if p.path != path {
                return;
            }
            p.data["timer"] = json!(false);
            if !p.busy && p.mode.is_empty() && p.error.is_empty() && pending(&p.data["deliveries"])
            {
                p.data["polls"] = json!(n + 1);
                refresh_log(p, cx)
            }
            cx.notify()
        });
    })
    .detach()
}
fn deliveries(p: &mut Page, ro: bool, cx: &mut Ctx<Page>) -> View {
    let ws = p.segment(2);
    let id = p.query("webhook");
    let mut b = col().gap(px(12.));
    let Some(log) = p.read(
        "deliveries",
        json!({"deliveries":[]}),
        request!(r::get_workspaces_id_webhooks_hook_deliveries(&ws, &id).query("limit", 25)),
        cx,
    ) else {
        return b
            .child(caption(p, "Deliveries"))
            .child(ui::loading::pending(&p.path, p.p));
    };
    follow(p, cx);
    let items = list(&log["deliveries"]);
    let failed = p.data["failed"] == true;
    let is_failed = |v: &Value| response(v["status"].as_i64().unwrap_or_default()).0 == "failed";
    let count = items.iter().filter(|v| is_failed(v)).count();
    let mut head = row().gap(px(2.)).child(caption(p, "Deliveries").flex_1());
    for (f, l) in [
        (false, "All".into()),
        (
            true,
            if count > 0 {
                format!("Failed {count}")
            } else {
                "Failed".into()
            },
        ),
    ] {
        head = head.child(
            button(
                l.clone(),
                l.clone(),
                p.p,
                cx.listener(move |p, _, _, cx| {
                    p.data["failed"] = json!(f);
                    cx.notify()
                }),
            )
            .px(px(10.))
            .h(px(25.))
            .rounded(px(4.))
            .when(f == failed, |d| d.bg(rgb(p.p.ink)))
            .child(
                line(l, 11., 16., if f == failed { p.p.stage } else { p.p.quiet })
                    .font_weight(Weight::BOLD),
            ),
        )
    }
    b = b.child(head);
    if items.is_empty() || failed && count == 0 {
        let msg = if !items.is_empty() {
            "No failed deliveries in what is loaded."
        } else if ro {
            "Nothing sent in the last 3 days."
        } else {
            "Nothing sent in the last 3 days. Send a test event to see one here."
        };
        b = b.child(
            frame(p)
                .border_dashed()
                .border_color(rgb(p.p.line))
                .text_center()
                .py(px(32.))
                .child(line(msg, 12., 16., p.p.quiet)),
        )
    } else {
        let mut table = frame(p).p_0().gap_0();
        for d in items.iter().filter(|d| !failed || is_failed(d)) {
            let (kind, code) = response(d["status"].as_i64().unwrap_or_default());
            let color = match kind {
                "failed" => 0xef4444,
                "succeeded" => 0x00a676,
                _ => p.p.muted,
            };
            table = table.child(
                row()
                    .px(px(12.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(rgb(p.p.line))
                    .child(pill(p, kind))
                    .child(
                        line(s(&d["eventType"]).to_owned(), 11., 16., p.p.ink)
                            .font_family(system_mono())
                            .flex_1(),
                    )
                    .child(line(code, 11., 16., color))
                    .child(line(when(&d["createdAt"], cx), 11., 16., p.p.quiet)),
            )
        }
        b = b.child(table)
    }
    if !items.is_empty() && log["end"].as_bool() == Some(false)
        || log["end"].is_null() && items.len() == 25
    {
        let before = s(&items.last().unwrap()["id"]).to_owned();
        b = b.child(p.action(
            Action::Secondary,
            false,
            "Load more",
            cx,
            move |p, _, cx| {
                p.fetch(
                    request!(
                        r::get_workspaces_id_webhooks_hook_deliveries(&ws, &id)
                            .query("limit", 25)
                            .query("before", &before)
                    ),
                    |p, v, _| {
                        p.data["deliveries"]["end"] = json!(list(&v["deliveries"]).len() < 25);
                        super::team_projects::append(&mut p.data["deliveries"], "deliveries", v)
                    },
                    cx,
                )
            },
        ))
    }
    b.child(line("A failed delivery is retried for about 18 hours. Deliveries are kept for 3 days, without their payloads.",11.,16.5,p.p.muted))
}

fn notice(h: &Value, time: String) -> String {
    match state(h){
 "Turned off: failing"=>format!("Turned off after failing for a day. Every delivery failed from {time}, so AgentRQ stopped sending and emailed you. Fix the endpoint, then turn it back on: that checks the endpoint again. The log below shows what it answered."),
 "Failing"=>format!("Failing since {time}. Deliveries are retried. If none succeeds within a day of then, the webhook is turned off and you are emailed."),
 "Off: replaced"=>"Turned off: another webhook sends to this address. A workspace merge or a change to its ID brought the two together. With both on, your endpoint would get events twice. To use this one instead, turn the other one off first.".into(),
 "Off: new secret"=>"Brought in from another server, and not sending yet. It has a new signing secret here. Give it to your endpoint, then turn the webhook on: that checks the endpoint.".into(),
 _=>String::new()
 }
}
fn hide(p: &mut Page) {
    p.data["secret"] = Value::Null;
    p.data["notice"] = Value::Null;
}
pub(super) fn cancel(p: &mut Page, _: &mut Ctx<Page>) {
    p.set_mode("");
    p.data["picked"] = Value::Null;
}
fn back(p: &mut Page, cx: &mut Ctx<Page>) {
    hide(p);
    p.go(&address(&p.segment(2)), cx)
}
fn receive(p: &mut Page, mut value: Value, msg: String) {
    p.data["secret"] = value["webhook"]["secret"].take();
    p.data["notice"] = json!(msg);
    p.data["hook"] = value;
}
pub(super) fn dialog(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let del = p.mode == "delete-hook";
    let (title, body, label) = if del {
        (
            "Delete webhook",
            format!(
                "Delete the webhook to {}? It stops being sent events at once, and its delivery log is deleted.",
                s(&p.data["hook"]["webhook"]["url"])
            ),
            "Delete",
        )
    } else {
        ("Rotate the signing secret?","Deliveries are signed with a new secret from now on. The old one keeps signing beside it for 24 hours, so your endpoint can switch to the new one without missing a message.".into(),"Rotate")
    };
    use ui::confirmation::{Confirmation, Variant};
    Confirmation::new(if del{Variant::Danger}else{Variant::Warning},title,p.p,p.tight).prompt(body,label,p.busy,cx,cancel,move|p,cx|{
 let ws=p.segment(2);let id=p.query("webhook");
 cancel(p,cx);
 if del{
 p.run(request!(r::delete_workspaces_id_webhooks_hook(&ws,&id)),|p,_,cx|{p.notify("Webhook deleted.".into(),cx);back(p,cx)},cx)
 }else{
 p.run(request!(r::post_workspaces_id_webhooks_hook_secret_rotate(&ws,&id)),|p,v,cx|{
 let until=when(&v["webhook"]["previousSecretExpiresAt"],cx);
 receive(p,v,format!("New secret made. Give it to your endpoint: the old one keeps signing until {until}."));
 },cx)
 }
 })
}
fn compact(
    p: &Page,
    id: &'static str,
    label: &'static str,
    disabled: bool,
    cx: &Ctx<Page>,
    act: fn(&mut Page, &mut Ctx<Page>),
) -> gpui::Stateful<View> {
    button(
        id,
        label,
        p.p,
        cx.listener(move |p, _, _, cx| {
            if !disabled && !p.busy {
                act(p, cx);
                cx.notify()
            }
        }),
    )
    .justify_center()
    .min_w(px(80.))
    .h(px(38.))
    .px(px(10.))
    .border_1()
    .border_color(rgb(p.p.line))
    .when(disabled, |d| {
        d.opacity(0.35).tab_stop(false).cursor_default()
    })
    .when(id == "webhook-test", |d| {
        d.gap(px(8.)).child(icon(
            r#"<path stroke-width="2" d="M12 19l9 2-9-18-9 18 9-2zm0 0v-8"/>"#,
            14.,
            p.p.ink,
        ))
    })
    .child(line(label, 11., 16., p.p.ink).font_weight(Weight::BOLD))
}
fn secret_card(p: &Page, h: &Value, ro: bool, cx: &Ctx<Page>) -> View {
    let mut card =
        frame(p)
            .pb(px(18.))
            .child(
                row()
                    .child(caption(p, "Signing secret").flex_1())
                    .when(!ro, |d| {
                        d.child(
                            button(
                                "rotate",
                                "Rotate",
                                p.p,
                                cx.listener(|p, _, _, cx| {
                                    if !p.busy {
                                        p.set_mode("rotate-hook");
                                        cx.notify()
                                    }
                                }),
                            )
                            .child(
                                line("Rotate", 11., 16., p.p.quiet)
                                    .font_weight(Weight::BOLD)
                                    .underline(),
                            ),
                        )
                    }),
            );
    let secret = if ro { "" } else { s(&p.data["secret"]) };
    let hidden = secret.is_empty();
    if !hidden && !s(&p.data["notice"]).is_empty() {
        card = card.child(alert(p, s(&p.data["notice"]).into(), false))
    }
    let mut field = row().flex_nowrap().child(
        line(
            if hidden {
                "whsec_••••••••••••••••••••••••".into()
            } else {
                secret.to_owned()
            },
            12.,
            16.,
            p.p.quiet,
        )
        .font_family(system_mono())
        .px(px(12.))
        .py(px(10.))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(4.))
        .bg(rgb(p.p.hover))
        .min_w_0()
        .flex_1()
        .truncate(),
    );
    if !ro {
        if hidden {
            field = field.child(compact(p, "reveal", "Reveal", false, cx, |p, cx| {
                p.run(
                    request!(r::post_workspaces_id_webhooks_hook_secret_reveal(
                        &p.segment(2),
                        &p.query("webhook")
                    )),
                    |p, mut v, _| p.data["secret"] = v["webhook"]["secret"].take(),
                    cx,
                )
            }))
        } else {
            let copy = secret.to_owned();
            field = field
                .child(
                    button(
                        "copy-secret",
                        "Copy the secret",
                        p.p,
                        cx.listener(move |p, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()));
                            p.notify("Copied".into(), cx)
                        }),
                    )
                    .child(icon(ui::icons::COPY, 16., p.p.quiet))
                    .tooltip(ui::tooltip::title("Copy the secret")),
                )
                .child(compact(p, "hide", "Hide", false, cx, |p, _| hide(p)))
        }
    }
    let before = "Check each delivery's ";
    let header = "webhook-signature";
    let mut help = " with it.".to_owned();
    if chrono::DateTime::parse_from_rfc3339(s(&h["previousSecretExpiresAt"]))
        .is_ok_and(|dt| dt > chrono::Utc::now())
    {
        help += &format!(
            " The previous secret also signs every delivery until {}.",
            when(&h["previousSecretExpiresAt"], cx)
        )
    }
    if ro {
        help += " Reveal it on the parent workspace's settings."
    }
    let run = |value: &str, family| gpui::TextRun {
        len: value.len(),
        font: gpui::font(family),
        color: rgb(p.p.quiet).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let words = gpui::StyledText::new(format!("{before}{header}{help}")).with_runs(vec![
        run(before, ui::fonts::SANS),
        run(header, system_mono()),
        run(&help, ui::fonts::SANS),
    ]);
    card.child(field)
        .child(div().text_size(px(11.)).line_height(px(17.)).child(words))
}
fn details(p: &mut Page, h: &Value, ro: bool, cx: &mut Ctx<Page>) -> View {
    let enabled = h["enabled"] == true;
    let mut head =
        col().gap(px(12.)).child(
            row()
                .flex_nowrap()
                .items_start()
                .ml(px(-8.))
                .child(small_button(
                    p,
                    "webhook-back",
                    "Back to webhooks",
                    BACK,
                    cx,
                    back,
                ))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .pt(px(4.))
                        .gap(px(6.))
                        .child(
                            line(s(&h["url"]).to_owned(), 14., 20., p.p.ink)
                                .font_family(system_mono())
                                .font_weight(Weight::BOLD),
                        )
                        .when(!s(&h["description"]).is_empty(), |d| {
                            d.child(line(s(&h["description"]).to_owned(), 12., 16., p.p.quiet))
                        })
                        .child(row().gap(px(6.)).child(dot(p, h)).child(
                            line(state(h), 11., 16., tone(p, h).1).font_weight(Weight::BOLD),
                        )),
                ),
        );
    if !ro {
        let page = cx.weak_entity();
        let toggle = Toggle::Switch
            .control(
                "webhook-toggle",
                "Send events",
                enabled,
                p.p,
                move |next, _, cx| {
                    let _ = page.update(cx, |p, cx| {
                        if p.busy {
                            return;
                        }
                        p.data["action"] = json!("toggle");
                        p.run(
                            request!(
                                r::patch_workspaces_id_webhooks_hook(
                                    &p.segment(2),
                                    &p.query("webhook"),
                                    &Default::default()
                                )
                                .json(&json!({"enabled":next}))
                            ),
                            move |p, v, cx| {
                                p.data["hook"] = v;
                                p.data["action"] = Value::Null;
                                p.notify(
                                    if next {
                                        "Turned on: the endpoint passed its check."
                                    } else {
                                        "Turned off: no events are sent to it."
                                    }
                                    .into(),
                                    cx,
                                )
                            },
                            cx,
                        );
                        cx.notify()
                    });
                },
            )
            .gap_0();
        let text = match (p.busy && p.data["action"] == "toggle", enabled) {
            (true, true) => "Turning off…",
            (true, false) => "Checking…",
            (_, true) => "Sending",
            _ => "Not sending",
        };
        let test = compact(
            p,
            "webhook-test",
            if p.busy && p.data["action"] == "test" {
                "Sending…"
            } else {
                "Send test event"
            },
            !enabled,
            cx,
            |p, cx| {
                p.data["action"] = json!("test");
                p.run(
                    request!(r::post_workspaces_id_webhooks_hook_test(
                        &p.segment(2),
                        &p.query("webhook")
                    )),
                    |p, _, cx| {
                        p.notify("Test event queued.".into(), cx);
                        p.data["action"] = Value::Null;
                        p.data["polls"] = json!(0);
                        refresh_log(p, cx)
                    },
                    cx,
                )
            },
        )
        .w(px(143.))
        .h(px(36.))
        .tooltip(ui::tooltip::title(if enabled {
            "Send a webhook.tested event"
        } else {
            "Turn the webhook on to send a test event"
        }));
        head=head.child(row().when(!p.tight,|d|d.pl(px(32.))).child(row().child(toggle).child(line(text,11.,16.,p.p.ink).font_weight(Weight::BOLD))).child(row().ml_auto().child(test)
 .child(small_button(p,"webhook-edit","Edit webhook",r#"<path stroke-width="2" d="M3 21l4-1L21 6l-3-3L4 17l-1 4m12-15l3 3"/>"#,cx,|p,_|{hide(p);p.set_mode("edit")}))
 .child(small_button(p,"webhook-delete","Delete webhook",r#"<path stroke-width="2" d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7"/>"#,cx,|p,_|p.set_mode("delete-hook")))));
    }
    let mut b = col().gap(px(24.)).child(head);
    if !p.error.is_empty() {
        let msg = if p.data["action"] == "toggle" {
            let action = if enabled { "off" } else { "on" };
            format!("Not turned {action}. {}", p.error)
        } else {
            p.error.clone()
        };
        b = b.child(
            alert(p, msg.clone(), true)
                .id("webhook-error")
                .role(gpui::Role::Alert)
                .aria_label(msg),
        )
    }
    let msg = notice(h, when(&h["failingSince"], cx));
    if !msg.is_empty() {
        b = b.child(alert(p, msg, state(h) == "Turned off: failing"))
    }
    b.child(secret_card(p, h, ro, cx))
        .child(
            frame(p).gap(px(8.)).child(caption(p, "Events")).child(
                row()
                    .gap(px(6.))
                    .children(list(&h["events"]).iter().map(|e| chip(p, s(e), false))),
            ),
        )
        .child(deliveries(p, ro, cx))
}
pub(crate) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if !has(&p.data["user"], "webhook") {
        return super::not_found::render(p, cx);
    }
    let ws = p.segment(2);
    let Some(space) = p.read(
        "workspace",
        json!({"workspace":{"name":"Studio"}}),
        request!(r::get_workspaces_id(&ws)),
        cx,
    ) else {
        return p.wait(cx);
    };
    if let Some(into) = space["workspace"]["id"].as_str()
        && into != ws
        && p.follow_workspace(&ws, into, cx)
    {
        return p.wait(cx);
    }
    let parent = s(&space["workspace"]["forkOfId"]);
    let hook = json!({"id":"example","url":"https://example.org/events","enabled":false,"disabledReason":"replaced","events":["task.created"]});
    let id = p.query("webhook");
    if p.demo && p.query("demo") == "add" && p.data["started"] != true {
        p.mode = "add".into();
        p.data["started"] = json!(true)
    }
    if !id.is_empty() {
        let Some(data) = p.read(
            "hook",
            json!({"webhook":hook}),
            request!(r::get_workspaces_id_webhooks_hook(&ws, &id)),
            cx,
        ) else {
            if !p.error.is_empty() {
                return col()
                    .py(px(48.))
                    .items_center()
                    .gap(px(12.))
                    .child(line(
                        "This webhook could not be loaded. It may have been deleted.",
                        12.,
                        16.,
                        p.p.quiet,
                    ))
                    .child(p.action(
                        Action::Secondary,
                        false,
                        "Back to webhooks",
                        cx,
                        |p, _, cx| back(p, cx),
                    ));
            }
            return p.wait(cx);
        };
        if parent.is_empty() && p.mode == "edit" {
            return form(p, &data["webhook"], cx);
        }
        return details(p, &data["webhook"], !parent.is_empty(), cx);
    }
    if parent.is_empty() && p.mode == "add" {
        return form(p, &Value::Null, cx);
    }
    let Some(data) = p.read(
        "hooks",
        json!({"webhooks":[hook]}),
        request!(r::get_workspaces_id_webhooks(&ws)),
        cx,
    ) else {
        return p.wait(cx);
    };
    hook_list(p, &ws, list(&data["webhooks"]), parent, cx)
}

fn url_error(raw: &str) -> Option<&'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Some("Enter the URL to send events to.");
    }
    if raw.encode_utf16().count() > 2048 {
        return Some("A URL is at most 2048 characters.");
    }
    let Some(url) = url::Url::parse(raw)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
    else {
        return Some("Enter a full URL, starting with https://.");
    };
    if !url.username().is_empty() || url.password().is_some() {
        return Some("Leave the user name and password out; check the signature instead.");
    }
    if url.fragment().is_some_and(|x| !x.is_empty()) {
        return Some("Leave the #fragment out: it is never sent.");
    }
    let local = match url.host()? {
        url::Host::Domain(host) => {
            let host = host.trim_end_matches('.');
            host == "localhost" || host.ends_with(".localhost")
        }
        url::Host::Ipv4(ip) => ip.is_loopback() || ip.is_unspecified(),
        url::Host::Ipv6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback())
        }
    };
    local.then_some("localhost is the server's own machine, not your endpoint. Use a public URL, or a tunnel to your machine.")
}
fn namespace(event: &str) -> &str {
    event.split('.').next().unwrap_or(event)
}
const GROUPS: [(&str, &str); 7] = [
    ("task", "Tasks"),
    ("message", "Messages"),
    ("workspace", "Workspace"),
    ("pano", "Pano"),
    ("skill", "Skills"),
    ("preset", "Presets"),
    ("session", "Sessions"),
];
fn groups(types: &[Value]) -> Vec<(&str, Vec<&Value>)> {
    let mut groups: Vec<_> = GROUPS.iter().map(|(k, _)| (*k, vec![])).collect();
    for t in types {
        let name = s(&t["type"]);
        if matches!(name, "webhook.tested" | "webhook.verification" | "") {
            continue;
        }
        let ns = namespace(name);
        if let Some((_, group)) = groups.iter_mut().find(|(key, _)| *key == ns) {
            group.push(t)
        } else {
            groups.push((ns, vec![t]))
        }
    }
    groups.retain(|(_, v)| !v.is_empty());
    groups
}
fn includes(values: &[Value], event: &str) -> bool {
    values.iter().any(|v| v == event)
}
fn covers(values: &[Value], event: &str) -> bool {
    includes(values, "*")
        || includes(values, event)
        || includes(values, &format!("{}.*", namespace(event)))
}
/// Unknown subscriptions survive edits. Selecting a namespace also opts
/// into future events, unlike checking its last remaining event by name.
fn picked(saved: &[Value], key: &str) -> Value {
    if key == "*" {
        return if includes(saved, key) {
            json!([])
        } else {
            json!(["*"])
        };
    }
    let mut next = saved.to_vec();
    if includes(saved, key) {
        next.retain(|v| v != key)
    } else {
        if key.ends_with(".*") {
            next.retain(|v| namespace(s(v)) != namespace(key))
        }
        next.push(json!(key))
    }
    Value::Array(next)
}
fn check(
    p: &Page,
    name: &str,
    label: &str,
    on: bool,
    locked: bool,
    mixed: bool,
    cx: &Ctx<Page>,
) -> View {
    let page = cx.weak_entity();
    let key = name.to_owned();
    let control = Toggle::CheckBox
        .control(format!("pick-{name}"), label, on, p.p, move |_, _, cx| {
            if !locked {
                let _ = page.update(cx, |p, cx| {
                    if !p.busy {
                        p.data["picked"] = picked(list(&p.data["picked"]), &key);
                        p.choices.insert("events".into(), "true".into());
                        cx.notify()
                    }
                });
            }
        })
        .gap_0()
        .min_h(px(16.))
        .size(px(16.))
        .when(locked, |d| d.tab_stop(false).cursor_default().opacity(0.6))
        .when(mixed, |d| {
            d.aria_toggled(gpui::Toggled::Mixed).child(
                div()
                    .absolute()
                    .left(px(3.))
                    .top(px(7.))
                    .w(px(10.))
                    .h(px(2.))
                    .bg(rgb(p.p.ink)),
            )
        });
    div().flex_none().child(control)
}
fn picker(p: &Page, types: &[Value], cx: &Ctx<Page>) -> View {
    let selected = list(&p.data["picked"]);
    let all = includes(selected, "*");
    let mut b = col()
        .gap(px(8.))
        .child(line("Events", 12., 16., p.p.ink).font_weight(Weight::BOLD))
        .child(
            row()
                .flex_nowrap()
                .items_start()
                .gap(px(12.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if all { p.p.ink } else { p.p.line }))
                .when(all, |d| d.bg(rgb(p.p.hover)))
                .child(check(p, "*", "All events", all, false, false, cx))
                .child(
                    col()
                        .flex_1()
                        .child(line("All events", 12., 16., p.p.ink).font_weight(Weight::BOLD))
                        .child(line(
                            "Every event this workspace sends, including ones added later.",
                            11.,
                            16.5,
                            p.p.quiet,
                        )),
                ),
        );
    let mut list_view = col()
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(4.))
        .when(all, |d| d.opacity(0.6));
    for (index, (ns, events)) in groups(types).into_iter().enumerate() {
        let title = GROUPS
            .iter()
            .find(|(k, _)| *k == ns)
            .map_or(ns, |(_, label)| *label);
        let key = format!("open:{ns}");
        let open = p.checked(
            &key,
            events
                .iter()
                .any(|t| includes(list(&p.data["hook"]["webhook"]["events"]), s(&t["type"]))),
        );
        let count = events
            .iter()
            .filter(|t| covers(selected, s(&t["type"])))
            .count();
        let total = events.len();
        let pattern = format!("{ns}.*");
        let toggle = button(
            ("namespace", index),
            title.to_owned(),
            p.p,
            cx.listener(move |p, _, _, cx| {
                p.choices.insert(key.clone(), (!open).to_string());
                cx.notify()
            }),
        )
        .aria_expanded(open)
        .flex_1()
        .gap(px(8.))
        .child(line(title.to_owned(), 12., 16., p.p.ink).font_weight(Weight::BOLD))
        .when(!p.tight, |d| {
            d.child(line(pattern.clone(), 11., 16., p.p.muted).font_family(system_mono()))
        })
        .child(
            line(
                format!("{count} of {total}"),
                11.,
                16.,
                if count > 0 { p.p.ink } else { p.p.muted },
            )
            .font_weight(Weight::SEMIBOLD)
            .ml_auto(),
        )
        .child(icon(
            if open {
                r#"<path stroke-width="2" d="M5 15l7-7 7 7"/>"#
            } else {
                DOWN
            },
            16.,
            p.p.muted,
        ));
        list_view = list_view.child(
            row()
                .gap(px(12.))
                .px(px(12.))
                .py(px(8.))
                .when(index > 0, |d| d.border_t_1().border_color(rgb(p.p.line)))
                .child(check(
                    p,
                    &pattern,
                    &format!("All {title} events"),
                    count == total,
                    all,
                    count > 0 && count < total,
                    cx,
                ))
                .child(toggle),
        );
        if open {
            for event in events {
                let key = s(&event["type"]);
                let on = covers(selected, key);
                list_view = list_view.child(
                    row()
                        .flex_nowrap()
                        .gap(px(12.))
                        .pl(px(40.))
                        .pr(px(12.))
                        .py(px(6.))
                        .items_start()
                        .child(check(
                            p,
                            key,
                            key,
                            on,
                            on && !includes(selected, key),
                            false,
                            cx,
                        ))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    line(key.to_owned(), 11., 16., p.p.ink)
                                        .font_family(system_mono())
                                        .font_weight(Weight::SEMIBOLD),
                                )
                                .child(line(
                                    s(&event["description"]).to_owned(),
                                    11.,
                                    16.,
                                    p.p.quiet,
                                )),
                        ),
                )
            }
        }
    }
    b = b.child(list_view);
    if p.checked("events", false) && selected.is_empty() {
        b = b.child(line("Pick at least one event.", 12., 16., 0xe7000b))
    }
    b
}

pub(super) fn watch_fields(p: &mut Page, w: &mut gpui::Window, cx: &mut Ctx<Page>) {
    use gpui::Focusable;
    for key in ["url", "description"] {
        let Some(e) = p.fields.get(key) else { continue };
        if p.choices
            .insert(format!("watch-{key}"), "true".into())
            .is_some()
        {
            continue;
        }
        let handle = e.focus_handle(cx);
        cx.on_blur(&handle, w, move |p, _, cx| {
            if p.fields.contains_key(key) {
                p.choices.insert(key.into(), "true".into());
                cx.notify()
            }
        })
        .detach();
        cx.subscribe(e, move |p, _, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Changed) {
                if key == "url" {
                    p.error.clear()
                }
                cx.notify()
            }
        })
        .detach()
    }
}
fn save(p: &mut Page, cx: &mut Ctx<Page>) {
    for key in ["url", "description", "events"] {
        p.choices.insert(key.into(), "true".into());
    }
    let url = p.value("url", cx);
    let description = p.value("description", cx);
    let events = &p.data["picked"];
    if p.busy
        || url_error(&url).is_some()
        || description.chars().count() > 255
        || list(events).is_empty()
    {
        return;
    }
    let ws = p.segment(2);
    let id = p.query("webhook");
    let mut body = json!({"url":url,"description":description,"events":events});
    let req = if id.is_empty() {
        body["enabled"] = json!(true);
        r::post_workspaces_id_webhooks(&ws, &Default::default())
    } else {
        r::patch_workspaces_id_webhooks_hook(&ws, &id, &Default::default())
    };
    p.run(
        request!(req.json(&body)),
        move |p, v, cx| {
            cancel(p, cx);
            if id.is_empty() {
                let new = s(&v["webhook"]["id"]);
                if new.is_empty() {
                    p.refresh();
                    return;
                }
                let path = format!("{}&webhook={new}", address(&ws));
                receive(
                    p,
                    v,
                    "Copy it now and give it to your endpoint. You can reveal it again here later."
                        .into(),
                );
                p.path = path.clone();
                p.go(&path, cx)
            } else {
                p.data["hook"] = v
            }
        },
        cx,
    )
}
fn examples(p: &Page, cx: &Ctx<Page>) -> View {
    let shown = p.checked("examples", false);
    let crypto = p.checked("crypto", false);
    let label = if shown {
        "Hide the example"
    } else {
        "Show an example in Node"
    };
    let mut b=frame(p).pb(px(19.)).gap(px(4.)).bg(rgba(if p.dark{0x27272a80}else{0xf9fafbb0}))
 .child(row().flex_nowrap().items_start().gap(px(12.)).child(icon(r#"<path stroke-width="2" d="M12 3l9 4v4c0 5-5 9-9 10-4-1-9-5-9-10V7l9-4M9 12l2 2 4-4"/>"#,16.,p.p.quiet)).child(col().min_w_0().flex_1().gap(px(4.)).child(line("Your endpoint is checked before it is saved",12.,16.,p.p.ink).font_weight(Weight::BOLD))
 .child(line("AgentRQ sends it a signed webhook.verification event. Answer 2xx with the event's data.challenge, as the body or as {\"challenge\": \"…\"}. Every delivery is signed as Standard Webhooks signs it, with the secret you get once the webhook is saved.",11.,18.,p.p.quiet).id("standard-webhooks").role(gpui::Role::Link).aria_label("Standard Webhooks").cursor_pointer().on_click(cx.listener(|p,_,_,cx|p.panel("https://www.standardwebhooks.com",cx))))
 .child(button("show-code",label,p.p,cx.listener(move|p,_,_,cx|{p.choices.insert("examples".into(),(!shown).to_string());cx.notify()})).self_start().mt(px(6.)).child(line(label,11.,17.,p.p.ink).underline().font_weight(Weight::BOLD)))));
    if shown {
        let page = cx.weak_entity();
        let code = if crypto { CRYPTO } else { STANDARD };
        b = b
            .child(segmented(
                "webhook-example",
                "Example endpoint",
                vec!["standardwebhooks".into(), "node:crypto".into()],
                usize::from(crypto),
                SegmentStyle::Default,
                p.p,
                move |i, _, cx| {
                    let _ = page.update(cx, |p, cx| {
                        p.choices.insert("crypto".into(), (i == 1).to_string());
                        cx.notify()
                    });
                },
            ))
            .child(p.copy("Copy the code", code.into(), cx))
            .child(
                line(code, 11., 16., p.p.ink)
                    .font_family(system_mono())
                    .id("source")
                    .max_h(px(320.))
                    .overflow_y_scroll(),
            )
    }
    b
}
fn field(
    p: &mut Page,
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    initial: &str,
    cx: &mut Ctx<Page>,
) -> View {
    p.submit_field(key, label, initial, cx, save);
    let url = key == "url";
    let value = p.value(key, cx);
    let count = value.chars().count();
    let mut error = if !p.checked(key, false) {
        None
    } else if url {
        url_error(&value)
    } else {
        (count > 255).then_some("At most 255 characters.")
    };
    if error.is_none() && url && !p.error.is_empty() && p.error != THROTTLED {
        error = Some(&p.error)
    }
    let editor = p.fields[key].clone();
    editor.update(cx, |e, _| {
        e.placeholder = Some(placeholder);
        e.error = error.map(str::to_owned);
        e.code_face = url.then_some(system_mono());
    });
    let help = if url {
        "Where to send events. https:// to a public address, unless your server allows private networks.".to_owned()
    } else {
        format!("What it is for, so you know it again in the list. {count}/255")
    };
    col()
        .gap(px(6.))
        .child(
            row()
                .gap(px(4.))
                .child(line(label, 12., 16., p.p.ink).font_weight(Weight::BOLD))
                .child(if url {
                    line("*", 12., 16., 0xe7000b)
                } else {
                    line("Optional", 11., 16., p.p.muted).ml_auto()
                }),
        )
        .child(
            div()
                .when(url, |d| d.font_family(system_mono()))
                .child(editor),
        )
        .child(line(help, 11., 16.5, p.p.quiet))
        .when_some(error, |d, e| {
            d.child(line(e.to_owned(), 12., 16., 0xe7000b))
        })
}
fn form(p: &mut Page, h: &Value, cx: &mut Ctx<Page>) -> View {
    let Some(events) = p.read(
        "types",
        json!({"eventTypes":[{"type":"task.created"},{"type":"task.status"}]}),
        request!(r::get_webhooks_event_types()),
        cx,
    ) else {
        return p.wait(cx);
    };
    if !p.data["picked"].is_array() {
        p.data["picked"] = json!(list(&h["events"]))
    }
    let adding = h.is_null();
    let checks = adding || h["enabled"] == true && p.value("url", cx) != s(&h["url"]);
    let label = match (p.busy, checks, adding) {
        (true, true, _) => "Checking endpoint…",
        (true, false, _) => "Saving…",
        (_, _, true) => "Add webhook",
        _ => "Save changes",
    };
    col()
        .gap(px(24.))
        .child(
            row()
                .ml(px(-8.))
                .child(small_button(
                    p,
                    "webhook-form-back",
                    "Back to webhooks",
                    BACK,
                    cx,
                    cancel,
                ))
                .child(
                    line(
                        if adding {
                            "Add a webhook"
                        } else {
                            "Edit webhook"
                        },
                        14.,
                        20.,
                        p.p.ink,
                    )
                    .font_weight(Weight::BLACK),
                ),
        )
        .child(examples(p, cx))
        .child(field(
            p,
            "url",
            "Endpoint URL",
            "https://example.com/agentrq",
            s(&h["url"]),
            cx,
        ))
        .child(field(
            p,
            "description",
            "Description",
            "e.g. Post finished tasks to #releases",
            s(&h["description"]),
            cx,
        ))
        .child(picker(p, list(&events["eventTypes"]), cx))
        .when(p.error == THROTTLED, |d| {
            d.child(alert(p, p.error.clone(), false))
        })
        .child(
            row()
                .justify_end()
                .gap(px(12.))
                .mt(px(8.))
                .child(
                    p.action(Action::Secondary, false, "Cancel", cx, |p, _, cx| {
                        cancel(p, cx)
                    }),
                )
                .child(p.action(Action::Primary, false, label, cx, |p, _, cx| save(p, cx))),
        )
}

// Display text from the pinned endpoint examples. No code runs in the client.
const STANDARD: &str = r#"// npm install standardwebhooks
import express from 'express'
import { Webhook } from 'standardwebhooks'

const wh = new Webhook(process.env.AGENTRQ_WEBHOOK_SECRET) // whsec_…
const app = express()

app.post('/agentrq', express.raw({ type: 'application/json' }), (req, res) => {
  let event
  try {
    event = wh.verify(req.body, req.headers) // throws on a bad signature
  } catch {
    return res.sendStatus(401)
  }
  if (event.type === 'webhook.verification') {
    return res.json({ challenge: event.data.challenge })
  }
  console.log(event.type, event.data)
  res.sendStatus(204)
})"#;
const CRYPTO: &str = r#"import crypto from 'node:crypto'

const key = Buffer.from(process.env.AGENTRQ_WEBHOOK_SECRET.split('_')[1], 'base64')

// body is the raw request body, as a string
function verify(body, headers) {
  const id = headers['webhook-id']
  const ts = headers['webhook-timestamp']
  if (Math.abs(Date.now() / 1000 - Number(ts)) > 300) return false
  const mac = crypto.createHmac('sha256', key).update(`${id}.${ts}.${body}`).digest('base64')
  const want = Buffer.from(`v1,${mac}`)
  // A rotation signs with both secrets for a day: any one may match.
  return headers['webhook-signature'].split(' ').some((sig) =>
    sig.length === want.length && crypto.timingSafeEqual(Buffer.from(sig), want))
}

// Then answer the endpoint check with its challenge:
// if (event.type === 'webhook.verification') reply { "challenge": event.data.challenge }"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_namespaces_survive_an_edit() {
        let saved = json!(["preset.*", "session.gone", "task.*", "pano.changed"]);
        let next = picked(list(&saved), "message.created");
        assert_eq!(
            next,
            json!([
                "preset.*",
                "session.gone",
                "task.*",
                "pano.changed",
                "message.created"
            ])
        );
        assert_eq!(picked(list(&next), "message.created"), saved);
        assert!(covers(list(&next), "task.future"));
        let full = picked(list(&next), "message.*");
        assert_eq!(
            full,
            json!([
                "preset.*",
                "session.gone",
                "task.*",
                "pano.changed",
                "message.*"
            ])
        );
        assert_eq!(picked(list(&full), "message.*"), saved);
        assert_eq!(picked(list(&full), "*"), json!(["*"]));
        assert!(covers(&[json!("*")], "future.event"));
        assert_eq!(picked(&[json!("*")], "*"), json!([]))
    }
    #[test]
    fn only_selectable_events_in_namespace_order() {
        let v = json!([{"type":"x.a"},{"type":"webhook.tested"},{"type":"session.start"},{"type":"task.start"},{"type":"webhook.verification"},{"type":"task.stop"},{"type":"y.a"}]);
        let result = groups(list(&v));
        assert_eq!(
            result
                .iter()
                .map(|(k, g)| (*k, g.len()))
                .collect::<Vec<_>>(),
            [("task", 2), ("session", 1), ("x", 1), ("y", 1)]
        );
    }
    #[test]
    fn endpoint_checks() {
        for host in [
            "Localhost.",
            "a.localhost",
            "127.22.0.1",
            "127.1",
            "0.0.0.0",
            "[::]",
            "[::1]",
            "[::ffff:127.0.0.2]",
        ] {
            assert!(
                url_error(&format!("http://{host}/"))
                    .unwrap()
                    .contains("localhost")
            )
        }
        for addr in [
            "",
            "example.org",
            "ftp://server",
            "https://u:p@server",
            "http://server/#x",
            &format!("http://example.org/{}", "😀".repeat(1024)),
        ] {
            assert!(url_error(addr).is_some())
        }
        for addr in [
            "https://example.org/",
            "http://10.0.0.1/a",
            " https://[2001:db8::1]/a ",
            "https://localhost.example.org",
        ] {
            assert_eq!(url_error(addr), None)
        }
    }
    #[test]
    fn response_states_and_pending_followup() {
        for (status, name, text) in [
            (-2, "skipped", "—"),
            (-1, "failed", "no answer"),
            (0, "pending", "—"),
            (199, "failed", "199"),
            (200, "succeeded", "200"),
            (299, "succeeded", "299"),
            (302, "failed", "302"),
            (503, "failed", "503"),
        ] {
            assert_eq!(response(status), (name, text.to_owned()));
            assert_eq!(
                pending(&json!({"deliveries":[{"status":200},{"status":status}]})),
                status == 0
            );
        }
    }
    #[test]
    fn replacement_warning() {
        let h = json!({"disabledReason":"replaced"});
        assert!(notice(&h, String::new()).contains("twice"));
        assert!(notice(&h, String::new()).contains("workspace merge"));
        assert_eq!(state(&json!({"enabled":true})), "On");
        assert!(selected(&address("demo")));
        assert!(!selected("/workspaces/demo/settings?tab=general"));
        for (h, label) in [
            (json!({}), "Off"),
            (json!({"enabled":true,"failingSince":"x"}), "Failing"),
            (json!({"disabledReason":"imported"}), "Off: new secret"),
            (json!({"disabledReason":"failing"}), "Turned off: failing"),
        ] {
            assert_eq!(state(&h), label);
            assert_eq!(notice(&h, "yesterday".into()).is_empty(), label == "Off")
        }
    }
    #[gpui::test]
    fn signing_secret_is_separate_from_the_saved_hook(cx: &mut gpui::TestAppContext) {
        let view = cx.new(|_| {
            Page::new(
                gpui::WeakEntity::new_invalid(),
                render,
                &address("w"),
                "p",
                true,
                false,
            )
        });
        view.update(cx, |p, cx| {
            receive(
                p,
                json!({"webhook":{"id":"a","secret":"sample"}}),
                "notice".into(),
            );
            assert_eq!(p.data["secret"], "sample");
            assert!(p.data["hook"]["webhook"]["secret"].is_null());
            hide(p);
            assert!(p.data["secret"].is_null() && p.data["notice"].is_null());
            p.set_mode("add");
            p.data["picked"] = json!([]);
            p.field("url", "Endpoint URL", "https://example.org", cx);
            p.field("description", "Description", "Fine", cx);
            save(p, cx);
            assert!(p.checked("events", false) && p.message.is_empty());
            p.data["picked"] = json!(["task.*"]);
            p.fields["description"].update(cx, |e, cx| e.set_value(&"😀".repeat(256), cx));
            save(p, cx);
            assert!(p.message.is_empty());
            p.fields["description"].update(cx, |e, cx| e.set_value(&"😀".repeat(255), cx));
            save(p, cx);
            assert!(p.message.contains("Demo"));
            cancel(p, cx);
            assert!(p.data["picked"].is_null());
        });
    }
}
