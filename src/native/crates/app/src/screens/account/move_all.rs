// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Account moves run on the server. Only a reviewed plan may be submitted.
//! Page lifetime bounds the polling, including when resuming an existing move.
use super::*;
use ui::confirmation::{Confirmation, Variant};
use ui::forms::{Action, Choice, Picked, Select, SelectKind};

// Styled runs are byte ranges, including when the organization name is Unicode.
pub(super) fn rich(p: &Page, parts: &[(&str, bool)]) -> View {
    let mut text = String::new();
    let mut strong = Vec::new();
    for &(part, bold) in parts {
        let start = text.len();
        text.push_str(part);
        if bold && !part.is_empty() {
            strong.push((
                start..text.len(),
                gpui::HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    color: Some(rgb(if p.dark { 0xffffff } else { 0 }).into()),
                    ..Default::default()
                },
            ));
        }
    }
    div()
        .min_w_0()
        .whitespace_normal()
        .child(gpui::StyledText::new(text).with_highlights(strong))
}

fn sentence(reason: &str) -> String {
    let mut chars = reason.trim().chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut message = format!("{}{}", first.to_uppercase(), chars.as_str());
    if !message.ends_with(['.', '!', '?']) {
        message.push('.')
    }
    message
}

pub(in crate::screens) fn arrival(p: &mut Page, cx: &mut Ctx<Page>) -> Option<View> {
    if p.query("moved") != "all" {
        return None;
    }
    if p.data.get("arrived").is_none() {
        let names = p.desktop.update(cx, |d, _| d.take_arrival()).ok().flatten();
        p.data["arrived"] = json!(names);
    }
    let names = p.data["arrived"].as_array()?;
    let lead = "Everything you had is in this organization now. Your agents are stopped: start them again from ";
    let link = lead.len()..lead.len() + "Machines".len();
    let message = gpui::StyledText::new(format!("{lead}Machines or from a workspace."))
        .with_highlights([(
            link.clone(),
            gpui::HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                color: Some(rgb(p.p.ink).into()),
                underline: Some(gpui::UnderlineStyle {
                    thickness: px(1.),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )]);
    let owner = cx.weak_entity();
    let machines = div()
        .id("move-machines")
        .role(Role::Link)
        .aria_label("Machines")
        .focusable()
        .tab_stop(true)
        .on_key_down(cx.listener(|p, e: &gpui::KeyDownEvent, _, cx| {
            if e.keystroke.key == "enter" {
                p.go("/machines", cx);
                cx.stop_propagation()
            }
        }))
        .child(
            gpui::InteractiveText::new("move-machines-link", message).on_click(
                vec![link],
                move |_, _, cx| {
                    let _ = owner.update(cx, |p, cx| p.go("/machines", cx));
                },
            ),
        );
    Some(
        col()
            .gap(px(8.))
            .p(px(16.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(p.p.line))
            .bg(rgb(if p.dark { 0x18181b } else { 0xf9fafb }))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(rgb(p.p.button))
            .child(machines)
            .when(!names.is_empty(), |d| {
                let names = names.iter().map(s).collect::<Vec<_>>().join(", ");
                d.child(
                    rich(
                        p,
                        &[
                            (
                                "Merged with the one of the same name that was here: ",
                                false,
                            ),
                            (&names, true),
                            (".", false),
                        ],
                    )
                    .id("move-arrived")
                    .max_h(px(160.))
                    .overflow_y_scroll(),
                )
            }),
    )
}

fn destinations(data: &Value) -> Vec<Choice> {
    let user = &data["user"];
    let own = user["accountId"].as_str().unwrap_or(s(&user["id"]));
    list(&data["accounts"]["accounts"])
        .iter()
        .filter(|a| !s(&a["accountId"]).is_empty() && a["accountId"] != own)
        .map(|a| Choice {
            id: s(&a["accountId"]).into(),
            name: s(&a["name"]).into(),
            detail: String::new(),
        })
        .collect()
}

pub(in crate::screens) fn section(p: &mut Page, cx: &mut Ctx<Page>) -> Option<View> {
    let choices = destinations(&p.data);
    if choices.is_empty() {
        return None;
    }
    let mut card = col()
        .pt(px(24.))
        .border_t_1()
        .border_color(gpui::rgb(p.p.line))
        .gap(px(12.))
        .child(
            ui::rows::letterspaced("MOVE EVERYTHING TO ANOTHER ORGANIZATION", 1.)
                .text_size(px(10.))
                .line_height(px(15.))
                .text_color(rgb(p.p.muted))
                .font_weight(FontWeight::BOLD),
        );
    if p.data.get("moveStatus").is_none() && !p.busy && !p.demo && p.error.is_empty() {
        status(p, cx);
    }
    if p.data["moveStatus"]["state"] == "stopping" {
        let name = choices
            .iter()
            .find(|a| p.data["moveStatus"]["accountId"] == a.id)
            .map(|a| a.name.as_str())
            .unwrap_or("the other organization");
        let progress = rich(
            p,
            &[
                (
                    "Your agents are being stopped, and everything then moves to ",
                    false,
                ),
                (name, true),
                (". You can close this page: it goes on by itself.", false),
            ],
        );
        return Some(
            card.child(
                progress
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(rgb(p.p.button))
                    .id("move-status")
                    .role(Role::Status),
            ),
        );
    }
    let selected = s(&p.data["destination"]).to_owned();
    if !p.selects.contains_key("destination") {
        let select = cx.new(|cx| {
            Select::new(
                SelectKind::Select,
                "Organization to move everything to",
                choices,
                &selected,
                p.p,
                cx,
            )
            .placeholder("Choose an organization")
        });
        cx.subscribe(&select, |p, _, Picked(id), cx| {
            if p.busy || p.mode == "move-all" {
                p.selects.remove("destination");
            } else {
                p.data["destination"] = json!(id);
                p.data["moveError"] = Value::Null;
            }
            cx.notify();
        })
        .detach();
        p.selects.insert("destination".into(), select);
    }
    let declined = p.data["moveError"].is_string();
    p.selects["destination"].update(cx, |select, cx| select.set_invalid(declined, cx));
    let help = "All your workspaces, your supervisor and your machines go to another organization you are in. You stay a member here, with an empty account.";
    card = card
        .child(line(help, 11., 16.5, p.p.quiet).font_weight(FontWeight::MEDIUM))
        .child(
            gpui::div()
                .flex()
                .gap(px(8.))
                .when(p.tight, |d| d.flex_col())
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w_0()
                        .child(p.selects["destination"].clone()),
                )
                .child(
                    Action::Secondary
                        .render(
                            "preview-move",
                            if p.busy { "One moment…" } else { "Continue" },
                            p.p,
                            selected.is_empty() || p.busy,
                            cx.listener(|p, _, _, cx| {
                                if !p.busy {
                                    ask(p, None, cx);
                                    cx.notify()
                                }
                            }),
                        )
                        .h(px(42.)),
                ),
        );
    if let Some(why) = p.data["moveError"].as_str() {
        card = card.child(
            col()
                .gap(px(4.))
                .children(why.lines().map(|reason| {
                    line(
                        sentence(reason),
                        11.,
                        16.5,
                        if p.dark { 0xff6467 } else { 0xe7000b },
                    )
                    .font_weight(FontWeight::BOLD)
                }))
                .id("move-error")
                .role(gpui::Role::Alert),
        );
    }
    Some(card)
}

async fn preview(api: &Api, to: &str, closed: bool) -> client::api::Result<Value> {
    let mut plan = json!(r::get_organization_move_id(to).send(api).await?);
    plan["accountId"] = json!(to);
    if !closed && list(&plan["refusals"]).is_empty() {
        let workspaces = r::get_workspaces()
            .query("archived", true)
            .send(api)
            .await?;
        let machines = r::get_machines().send(api).await?;
        plan["count"] = json!(workspaces.workspaces.unwrap_or_default().len());
        plan["machines"] = json!(machines.machines);
    }
    Ok(plan)
}

fn ask(p: &mut Page, failure: Option<String>, cx: &mut Ctx<Page>) {
    let to = s(&p.data["destination"]).to_owned();
    if to.is_empty() || !destinations(&p.data).iter().any(|a| a.id == to) {
        return;
    }
    let closed = p.data["user"]["closed"].is_object();
    p.data["moveError"] = Value::Null;
    p.fetch(
        move |api, _| async move { preview(&api, &to, closed).await },
        move |p, mut plan, _| {
            let reasons = list(&plan["refusals"])
                .iter()
                .map(s)
                .collect::<Vec<_>>()
                .join("\n");
            if !reasons.is_empty() {
                p.data["moveError"] = json!(reasons);
                return;
            }
            if s(&plan["name"]).is_empty() || !plan["merges"].is_array() {
                p.data["moveError"] = json!("Could not verify the destination and merges.");
                return;
            }
            if let Some(why) = failure {
                if plan["merges"] == p.data["plan"]["merges"]
                    && plan["name"] == p.data["plan"]["name"]
                {
                    p.data["moveError"] = json!(why);
                    return;
                }
                plan["changed"] = json!(why);
            }
            p.data["plan"] = plan;
            p.mode = "move-all".into();
        },
        cx,
    )
}

const IRREVERSIBLE: &str = "This can’t be undone.";
const PERMISSIONS: &str = "Its agent runs commands without asking that the one there asks for. From then on it does so for the tasks of both.";
const STOP: &str = "All your agents stop.";
const RESTART: &str = " After the move you have to start them again yourself.";

fn amount(n: u64, noun: &str) -> String {
    let mut digits = n.to_string();
    for index in (1..digits.len()).rev().skip(2).step_by(3) {
        digits.insert(index, ',');
    }
    format!("{digits} {noun}{}", if n == 1 { "" } else { "s" })
}

fn bullet(body: View) -> View {
    div()
        .flex()
        .flex_none()
        .items_start()
        .child(div().w(px(20.)).flex_none().text_center().child("•"))
        .child(body.min_w_0().flex_1())
}

fn group(label: &'static str, max: f32, list: View) -> impl IntoElement {
    list.mt(px(4.))
        .max_h(px(max))
        .id(label)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .overflow_y_scroll()
}

fn merge(p: &Page, entry: &Value, fork: bool) -> View {
    let mut body = col().child(rich(
        p,
        &[
            (if fork { "Fork " } else { "" }, false),
            (s(&entry["name"]), true),
        ],
    ));
    if entry["allowsAll"] == true {
        body = body.child(div().child(PERMISSIONS))
    }
    for note in list(&entry["says"]) {
        body = body.child(div().child(s(note).to_owned()))
    }
    body
}

fn review(p: &Page, plan: &Value) -> View {
    let mut body = col().gap(px(16.));
    if let Some(why) = plan["changed"].as_str() {
        let message = format!(
            "Nothing was moved. {} This is what would be merged now.",
            sentence(why)
        );
        body = body.child(
            rich(p, &[(&message, true)])
                .id("plan-changed")
                .role(Role::Alert),
        );
    }
    let count = plan["count"].as_u64();
    let workspaces = count
        .map(|n| amount(n, "workspace"))
        .unwrap_or_else(|| "All your workspaces".into());
    let lead = format!(
        "{workspaces}, archived ones and forks too, and all else that is yours here move to "
    );
    body = body.child(rich(
        p,
        &[
            (&lead, false),
            (s(&plan["name"]), true),
            (". Your supervisor becomes the one there.", false),
        ],
    ));
    let merges = list(&plan["merges"]);
    if !merges.is_empty() {
        let mut entries = col().gap(px(4.));
        let mut total = 0;
        for item in merges.iter().filter(|m| s(&m["forkOfId"]).is_empty()) {
            total += 1;
            let mut entry = merge(p, item, false);
            for fork in merges
                .iter()
                .filter(|m| m["forkOfId"].is_string() && m["forkOfId"] == item["workspaceId"])
            {
                entry = entry.child(bullet(merge(p, fork, true)));
            }
            entries = entries.child(bullet(entry));
        }
        let summary = format!(
            "{} {} merged",
            amount(total, "workspace"),
            if total == 1 { "is" } else { "are" }
        );
        let details = concat!(
            " with the one of the same name there. What both have, such as tasks, memories and ",
            "skills, is then in one workspace, with the settings of yours from here. ",
            "If both have a Slack channel or Git Sync, that of the one there ends. "
        );
        let explanation = rich(
            p,
            &[(&summary, true), (details, false), (IRREVERSIBLE, true)],
        );
        body = body.child(col().child(explanation).child(group(
            "Workspaces that are merged",
            192.,
            entries,
        )));
    }
    let apart = list(&plan["apart"]);
    if !apart.is_empty() {
        let entries = col().children(apart.iter().map(|k| {
            let mut parts = vec![(s(&k["name"]), true), (": ", false), (s(&k["why"]), false)];
            if let Some(name) = k["otherName"].as_str() {
                parts.extend([
                    (
                        " The one there becomes an ordinary workspace called ",
                        false,
                    ),
                    (name, true),
                    (".", false),
                ]);
            }
            bullet(rich(p, &parts))
        }));
        body = body.child(
            col()
                .child("Not merged, so you have both there:")
                .child(group("Workspaces that are not merged", 160., entries)),
        );
    }
    let machines = list(&plan["machines"]);
    let trailer = if count.is_none() {
        " Your machines come along."
    } else if !machines.is_empty() {
        " Your machines come along:"
    } else {
        ""
    };
    let mut agents = col().child(rich(p, &[(STOP, true), (RESTART, false), (trailer, false)]));
    if !machines.is_empty() {
        let entries = col().children(machines.iter().map(|m| {
            let name = m["name"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or(s(&m["hostname"]));
            let state = if m["online"] == true {
                amount(m["sessions"].as_u64().unwrap_or(0), "agent")
            } else {
                "offline".into()
            };
            bullet(div().child(format!("{name}, {state}")))
        }));
        agents = agents.child(group("Your machines", 128., entries));
    }
    let token = "An agent or app you connected by hand, with a token, stops too. It needs a new token afterwards.";
    body = body.child(agents).child(div().child(token));
    if plan["losesGitLab"] == true {
        body = body.child(div().child(concat!(
            "Your GitLab connection here is removed, as you have one there already. ",
            "Git Sync uses that one from then on, so it has to reach the same projects."
        )));
    }
    let stays = list(&plan["staying"]);
    if !stays.is_empty() {
        let entries = col().gap(px(4.)).children(stays.iter().map(|g| {
            let names = list(&g["names"])
                .iter()
                .map(s)
                .collect::<Vec<_>>()
                .join(", ");
            rich(
                p,
                &[
                    (&format!("{}:", s(&g["title"])), true),
                    (" ", false),
                    (&names, false),
                ],
            )
            .flex_none()
        }));
        body = body.child(
            col()
                .child("What belongs to others too stays in this organization:")
                .child(group("What stays", 160., entries)),
        );
    }
    body
}

pub(super) fn cancel(p: &mut Page, _: &mut Ctx<Page>) {
    p.mode.clear();
    p.fields.remove("confirm-move");
    p.originals.remove("confirm-move");
}

pub(super) fn dialog(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let plan = &p.data["plan"];
    let name = s(&plan["name"]).to_string();
    let body = review(p, plan);
    let field = p.submit_field(
        "confirm-move",
        &format!("Type {name} to confirm"),
        "",
        cx,
        start,
    );
    let body = body.child(field.debug_selector(|| "confirm-move-field".into()));
    let disabled = p.value("confirm-move", cx) != name || name.is_empty();
    let arrow = ui::icons::icon(
        r#"<path stroke-width="2" d="M17 8l4 4m0 0l-4 4m4-4H3"/>"#,
        20.,
        if p.dark { 0xff6467 } else { 0xe7000b },
    );
    let dialog = Confirmation::new(Variant::Danger, "Move everything?", p.p, p.tight).icon(arrow);
    let dismiss = Action::Cancel.render(
        "cancel-move",
        "Cancel",
        p.p,
        p.busy,
        cx.listener(|p, _, _, cx| {
            cancel(p, cx);
            cx.notify();
        }),
    );
    let submit = Action::Danger
        .render(
            "start-move",
            "Move everything",
            p.p,
            disabled || p.busy,
            cx.listener(|p, _, _, cx| {
                cx.stop_propagation();
                start(p, cx);
                cx.notify();
            }),
        )
        .debug_selector(|| "confirm-move-button".into())
        .when(disabled || p.busy, |d| {
            // Fading both primitives would fade the white label into its own fill.
            d.opacity(1.)
                .bg(rgb(ui::motion::tint(p.p.stage, 0xe7000b, 0.3)))
        });
    let footer = dialog.footer().child(dismiss).child(submit);
    dialog.render(
        body,
        footer,
        cx.listener(|p, _, _, cx| {
            cancel(p, cx);
            cx.notify()
        }),
    )
}

fn confirmed(plan: &Value, typed: &str) -> Option<r::MoveAccountRequest> {
    if typed.is_empty() || plan["name"] != typed || !list(&plan["refusals"]).is_empty() {
        return None;
    }
    Some(r::MoveAccountRequest {
        name: Some(typed.into()),
        account_id: Some(plan["accountId"].as_str()?.to_owned()),
        merges: Some(plan["merges"].as_array()?.clone()),
        ..Default::default()
    })
}

fn start(p: &mut Page, cx: &mut Ctx<Page>) {
    if p.mode != "move-all" || p.busy {
        return;
    }
    let Some(body) = confirmed(&p.data["plan"], &p.value("confirm-move", cx)) else {
        return;
    };
    cancel(p, cx);
    p.run(
        move |api, _| async move { Ok(submit(&api, &body).await) },
        |p, reply, cx| receive(p, reply, true, cx),
        cx,
    )
}

async fn submit(api: &Api, body: &r::MoveAccountRequest) -> Value {
    match r::post_organization_move(body).send(api).await {
        Ok(status) => json!(status),
        Err(e @ Error::Http(400..=499, _)) => {
            let why = explain(e);
            json!({"state":"failed", "why":why, "refusal":why})
        }
        Err(e) => {
            // A lost response is not permission to issue another POST. A
            // finished status could belong to an earlier move to the same place.
            if let Ok(status) = r::get_organization_move().send(api).await
                && status.account_id == body.account_id
                && status.state.as_deref() == Some("stopping")
            {
                return json!(status);
            }
            let why = format!(
                "{} Check both organizations before trying again. The move may have started.",
                explain(e)
            );
            json!({"state":"uncertain", "why":why, "failure":why})
        }
    }
}

fn status(p: &mut Page, cx: &mut Ctx<Page>) {
    let following = p.data["moveStatus"]["state"] == "stopping";
    p.fetch(
        move |api, _| async move {
            let response = match r::get_organization_move().send(&api).await {
                Ok(reply) => json!(reply),
                Err(_) if !following => json!({}),
                Err(Error::Expired | Error::Http(400..=407 | 409..=428 | 430..=499, _)) => {
                    json!({"state":"uncertain", "why":"Could no longer follow the move. Reopen Organization settings to check its status."})
                }
                // A temporary outage should not interrupt a move.
                Err(_) => Value::Null,
            };
            Ok(response)
        },
        move |p, reply, cx| receive(p, reply, following, cx),
        cx,
    )
}

fn poll(p: &Page, cx: &mut Ctx<Page>) {
    let path = p.path.clone();
    cx.spawn(async move |view, cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(1))
            .await;
        let _ = view.update(cx, |p, cx| {
            if p.path == path && p.data["moveStatus"]["state"] == "stopping" {
                if p.busy { poll(p, cx) } else { status(p, cx) }
            }
        });
    })
    .detach()
}

fn receive(p: &mut Page, reply: Value, following: bool, cx: &mut Ctx<Page>) {
    if reply.is_null() && following {
        poll(p, cx);
        return;
    }
    let target = reply["accountId"]
        .as_str()
        .unwrap_or(s(&p.data["destination"]))
        .to_owned();
    if following && !target.is_empty() && p.data["destination"] != target {
        p.data["moveStatus"] = Value::Null;
        p.data["moveError"] =
            json!("The destination changed. Reopen Organization settings to check the move.");
        return;
    }
    p.data["moveStatus"] = reply.clone();
    match s(&reply["state"]) {
        "stopping" => {
            p.data["destination"] = json!(target);
            poll(p, cx)
        }
        "failed" if following && p.data["plan"].is_object() => {
            ask(p, Some(s(&reply["why"]).to_owned()), cx)
        }
        "failed" | "uncertain" => p.data["moveError"] = reply["why"].clone(),
        "moved" if following && !target.is_empty() && p.data["destination"] == target => {
            let names = list(&p.data["plan"]["merges"])
                .iter()
                .map(|m| s(&m["name"]).to_string())
                .collect::<Vec<_>>();
            let body = r::PostAuthRefreshAccountBody {
                account_id: Some(target.clone()),
                ..Default::default()
            };
            p.run_then(
                request!(r::post_auth_refresh_account(&body)),
                |d, _, _| d.reload_account(),
                move |p, _, cx| {
                    let _ = p.desktop.update(cx, |d, _| d.moved_account(target, names));
                },
                cx,
            );
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::core::prelude::v1::test;

    #[test]
    fn review_covers_forks_permissions_and_what_stays() {
        let plan = json!({"name":"South","accountId":"south","merges":[
            {"name":"Lab","workspaceId":"a","allowsAll":true,"says":["One channel ends."]},
            {"name":"Branch","workspaceId":"b","forkOfId":"a"}],
            "apart":[{"name":"Desk","why":"Different parents","otherName":"Desk 2"}],
            "losesGitLab":true,"machines":[{"hostname":"tower","online":false}],
            "staying":[{"title":"Teams","names":["Design"]}]});
        assert_eq!(amount(1, "agent"), "1 agent");
        assert_eq!(amount(12345, "workspace"), "12,345 workspaces");
        assert_eq!(sentence("cannot move"), "Cannot move.");
        assert_eq!(sentence("Already moved!"), "Already moved!");
        let web =
            include_str!("../../../../../../agentrq-pro/authn/frontend/components/MergesList.vue");
        let section = include_str!(
            "../../../../../../agentrq-pro/authn/frontend/components/MoveEverythingSection.vue"
        );
        for warning in [PERMISSIONS, IRREVERSIBLE] {
            assert!(web.contains(warning));
        }
        for warning in [STOP, RESTART] {
            assert!(section.contains(warning));
        }
        for typed in ["", "south", "North"] {
            assert!(confirmed(&plan, typed).is_none());
        }
        assert_eq!(
            json!(confirmed(&plan, "South").unwrap())["merges"],
            plan["merges"]
        );
        let mut blocked = plan;
        blocked["refusals"] = json!(["Try again later"]);
        assert!(confirmed(&blocked, "South").is_none());
    }

    #[gpui::test]
    fn move_dialog_requires_the_destination_again_after_cancel(cx: &mut gpui::TestAppContext) {
        let (page,cx)=cx.add_window_view(|_,_|{
            let mut p = Page::new(
                    gpui::WeakEntity::new_invalid(),
                    super::super::super::account_settings::render,
                "/settings?tab=addon-authn-organization", "p", true, false,
                );
            p.data = json!({"user":{"id":"me","accountId":"north","addons":["authn"]},
                "accounts":{"accounts":[{"accountId":"north","name":"North"},{"accountId":"south","name":"South"}]},
                "plan":{"accountId":"south","name":"South","merges":[]}});
            p.mode = "move-all".into();
            p
        });
        cx.simulate_resize(gpui::size(px(920.), px(680.)));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            page.update(cx, |p, cx| {
                assert_eq!(destinations(&p.data).len(), 1);
                assert_eq!(destinations(&p.data)[0].id, "south");
                p.fields["confirm-move"].update(cx, |e, cx| e.set_value("North", cx));
                start(p, cx);
                assert_eq!(p.mode, "move-all");
                p.fields["confirm-move"].update(cx, |e, cx| e.set_value("South", cx));
            });
        });
        cx.simulate_keystrokes("escape");
        cx.update(|w, cx| {
            page.update(cx, |p, _| {
                assert!(p.mode.is_empty());
                p.mode = "move-all".into();
            });
            w.draw(cx).clear(cx);
            page.update(cx, |p, cx| assert!(p.value("confirm-move", cx).is_empty()));
        });
    }

    #[tokio::test]
    async fn lost_response_checks_progress_without_repeating_the_move() {
        use crate::shell::actions::test_server::{TestServer, reply};
        let server = TestServer::start(|req| match req.method.as_str() {
            "POST" => reply("502 Bad Gateway", &[], "{}"),
            "GET" => reply("200 OK", &[], r#"{"state":"stopping","accountId":"south"}"#),
            _ => unreachable!(),
        })
        .await;
        let api = Api::new(&server.url).unwrap().for_account(Some("north"));
        let plan = json!({"name":"South","accountId":"south","merges":[]});
        let request = confirmed(&plan, "South").unwrap();
        assert_eq!(submit(&api, &request).await["state"], "stopping");
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn move_preview_and_submission_are_account_scoped() {
        use crate::shell::actions::test_server::{TestServer, reply};
        let server = TestServer::start(|req| {
            assert_eq!(req.header("x-agentrq-page-account"), Some("north"));
            let body = match (req.method.as_str(), req.target.as_str()) {
                ("GET", "/api/v1/organization/move/south") => r#"{"name":"South","merges":[{"workspaceId":"a","otherId":"b","name":"Lab","says":["Check"]}],"refusals":[]}"#,
                ("GET", "/api/v1/workspaces?archived=true") => r#"{"workspaces":[{"id":"a"}]}"#,
                ("GET", "/api/v1/machines") => r#"{"machines":[{"name":"tower","online":true,"sessions":3}]}"#,
                ("POST", "/api/v1/organization/move") => r#"{"state":"stopping","accountId":"south"}"#,
                ("GET", "/api/v1/organization/move") => r#"{"state":"moved","accountId":"south"}"#,
                _ => panic!("unexpected request {}", req.target),
            };
            reply("200 OK", &[], body)
        }).await;
        let api = Api::new(&server.url).unwrap().for_account(Some("north"));
        let closed = preview(&api, "south", true).await.unwrap();
        assert_eq!(server.requests().len(), 1);
        assert!(closed.get("count").is_none());
        let plan = preview(&api, "south", false).await.unwrap();
        assert_eq!(plan["count"], 1);
        assert_eq!(plan["machines"][0]["sessions"], 3);
        let request = confirmed(&plan, "South").unwrap();
        assert_eq!(submit(&api, &request).await["state"], "stopping");
        assert_eq!(
            r::get_organization_move()
                .send(&api)
                .await
                .unwrap()
                .state
                .as_deref(),
            Some("moved")
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&server.requests()[4].body).unwrap(),
            json!({"accountId":"south","name":"South","merges":plan["merges"]})
        );
    }

    #[gpui::test]
    fn long_plan_opens_at_the_warnings_and_scrolls_to_typed_consent(cx: &mut gpui::TestAppContext) {
        use gpui::Focusable;
        for (width, height) in [(840., 760.), (420., 540.)] {
            let (page, win) = cx.add_window_view(|_, _| {
                let mut p = Page::new(
                    gpui::WeakEntity::new_invalid(),
                    super::super::super::account_settings::render,
                    "/settings?tab=addon-authn-organization", "p", true, false,
                );
                p.tight = width < 640.;
                let mut merges = vec![];
                for i in 0..20 {
                    merges.push(json!({"name":format!("Research {i}"),"workspaceId":format!("w{i}"),"allowsAll":true}));
                    merges.push(json!({"name":format!("Notes {i}"),"forkOfId":format!("w{i}"),"workspaceId":format!("f{i}")}));
                }
                p.data = json!({"user":{"id":"me","accountId":"north","addons":["authn"]},
                    "accounts":{"accounts":[{"accountId":"north","name":"North"},{"accountId":"south","name":"South"}]},
                    "plan":{"name":"South","accountId":"south","count":45,"merges":merges,
                        "machines":vec![json!({"name":"Station","online":true,"sessions":2});6],
                        "apart":vec![json!({"name":"Notes","why":"Different parents."});5],
                        "staying":[{"title":"Teams","names":["Design","Support"]}],"losesGitLab":true}});
                p.mode = "move-all".into();
                p
            });
            win.simulate_resize(gpui::size(px(width), px(height)));
            for _ in 0..2 {
                win.update(|w, cx| {
                    w.draw(cx).clear(cx);
                    w.draw(cx).clear(cx);
                    let p = page.read(cx);
                    assert!(p.fields["confirm-move"].focus_handle(cx).is_focused(w));
                    assert_eq!(p.move_scroll.offset().y, px(0.));
                    assert!(p.move_scroll.max_offset().y > px(100.));
                });
                win.simulate_event(gpui::ScrollEvent {
                    position: gpui::point(px(width / 2. - 180.), px(100.)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-5000.))),
                    ..Default::default()
                });
                win.update(|w, cx| {
                    w.draw(cx).clear(cx);
                });
                win.simulate_input("South");
                for part in ["confirm-move-field", "confirm-move-button"] {
                    let bounds = win.debug_bounds(part).unwrap();
                    assert!(
                        bounds.top() >= px(0.) && bounds.bottom() <= px(height),
                        "{part}: {bounds:?}"
                    );
                }
                win.update(|w, cx| {
                    w.draw(cx).clear(cx);
                    let p = page.read(cx);
                    assert_eq!(p.fields["confirm-move"].read(cx).value(), "South");
                    assert!(
                        (p.move_scroll.offset().y + p.move_scroll.max_offset().y).abs() < px(2.)
                    );
                });
                win.simulate_keystrokes("escape");
                win.update(|w, cx| {
                    w.draw(cx).clear(cx);
                    page.update(cx, |p, cx| {
                        assert!(p.mode.is_empty());
                        p.mode = "move-all".into();
                        cx.notify();
                    });
                });
            }
        }
    }
}
