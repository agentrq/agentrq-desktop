// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Account moves run on the server. Only a reviewed plan may be submitted.
//! Page lifetime bounds the polling, including when resuming an existing move.
use super::*;
use ui::confirmation::{Confirmation, Variant};
use ui::forms::{Action, Choice, Picked, Select, SelectKind};

pub(in crate::screens) fn arrival(p: &mut Page, cx: &mut Ctx<Page>) -> Option<View> {
    if p.query("moved") != "all" {
        return None;
    }
    if p.data.get("arrived").is_none() {
        let names = p.desktop.update(cx, |d, _| d.take_arrival()).ok().flatten();
        p.data["arrived"] = json!(names);
    }
    let names = p.data["arrived"].as_array()?;
    Some(
        col()
            .gap(px(8.))
            .child(p.heading("Everything has moved to this organization."))
            .child(
                p.help("Your agents are stopped. Start them again from Machines or a workspace."),
            )
            .when(!names.is_empty(), |d| {
                d.child(p.help(format!(
                    "Merged workspaces: {}",
                    names.iter().map(s).collect::<Vec<_>>().join(", ")
                )))
            })
            .child(p.link("Machines", "/machines", cx)),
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
        .child(p.heading("Move everything to another organization"));
    if p.data.get("moveStatus").is_none() && !p.busy && !p.demo && p.error.is_empty() {
        status(p, cx);
    }
    if p.data["moveStatus"]["state"] == "stopping" {
        let name = choices
            .iter()
            .find(|a| p.data["moveStatus"]["accountId"] == a.id)
            .map(|a| a.name.as_str())
            .unwrap_or("the other organization");
        let progress = format!(
            "Your agents are stopping. Everything will move to {name}. You can close this page while the move continues."
        );
        return Some(card.child(p.help(progress).id("move-status").role(gpui::Role::Status)));
    }
    let selected = s(&p.data["destination"]).to_owned();
    if !p.selects.contains_key("destination") {
        let select = cx.new(|cx| {
            Select::new(
                SelectKind::Select,
                "Destination organization",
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
    let help = "Your workspaces, supervisor and machines move. You remain a member here with an empty account.";
    card = card.child(p.help(help)).child(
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
            .child(p.action(
                Action::Secondary,
                selected.is_empty(),
                "Continue",
                cx,
                |p, _, cx| ask(p, None, cx),
            )),
    );
    if let Some(why) = p.data["moveError"].as_str() {
        card = card.child(
            line(why.to_owned(), 12., 16., 0xef4444)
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

fn warnings(plan: &Value) -> Vec<String> {
    let mut messages = vec![];
    if let Some(why) = plan["changed"].as_str() {
        messages.push(format!(
            "Nothing moved. {why} Review the new plan before confirming."
        ));
    }
    let workspaces = match plan["count"].as_u64() {
        Some(1) => "1 workspace".to_string(),
        Some(n) => format!("{n} workspaces"),
        None => "All workspaces".into(),
    };
    messages.push(format!(
        "Moving to {} with your supervisor and machines: {workspaces}, including archives and forks. Your supervisor replaces the one there.",
        s(&plan["name"])
    ));
    let merges = list(&plan["merges"]);
    if !merges.is_empty() {
        messages.push("Workspaces with matching names merge permanently. Your settings apply to both sets of tasks, memories and skills. Duplicate Slack and Git Sync connections at the destination end.".into());
        for m in merges {
            let mut text = s(&m["name"]).to_string();
            if let Some(parent) = m["forkOfId"].as_str() {
                let name = merges
                    .iter()
                    .find(|v| v["workspaceId"] == parent)
                    .map(|v| s(&v["name"]))
                    .unwrap_or("another workspace");
                text.push_str(&format!(" (fork of {name})"));
            }
            if m["allowsAll"] == true {
                text.push_str(" — Its agent will run commands without asking for permission on both sets of tasks.")
            }
            for note in list(&m["says"]) {
                text.push(' ');
                text.push_str(s(note))
            }
            messages.push(text);
        }
    }
    for separate in list(&plan["apart"]) {
        let mut text = format!(
            "{} stays separate. {}",
            s(&separate["name"]),
            s(&separate["why"])
        );
        if let Some(name) = separate["otherName"].as_str() {
            text.push_str(&format!(" The other becomes a workspace named {name}."))
        }
        messages.push(text);
    }
    messages.push("All agents stop. Restart them after the move. Agents and apps connected manually need new tokens.".into());
    for m in list(&plan["machines"]) {
        let name = m["name"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or(s(&m["hostname"]));
        let state = if m["online"] == true {
            format!("Active agents: {}", m["sessions"].as_u64().unwrap_or(0))
        } else {
            "offline".into()
        };
        messages.push(format!("{name} — {state}"));
    }
    if plan["losesGitLab"] == true {
        messages.push("Your GitLab connection here will be removed. Git Sync will use the destination connection, which needs access to the same projects.".into());
    }
    for group in list(&plan["staying"]) {
        messages.push(format!(
            "{} staying here: {}",
            s(&group["title"]),
            list(&group["names"])
                .iter()
                .map(s)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    messages
}

pub(super) fn cancel(p: &mut Page, _: &mut Ctx<Page>) {
    p.mode.clear();
    p.fields.remove("confirm-move");
    p.originals.remove("confirm-move");
}

pub(super) fn dialog(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let plan = &p.data["plan"];
    let name = s(&plan["name"]).to_string();
    let mut body = col().gap(px(8.)).children(
        warnings(plan)
            .into_iter()
            .map(|msg| line(msg, 13., 19., p.p.button)),
    );
    body = body.child(p.submit_field(
        "confirm-move",
        &format!("Type {name} to confirm"),
        "",
        cx,
        start,
    ));
    let disabled = p.value("confirm-move", cx) != name || name.is_empty();
    let dialog = Confirmation::new(Variant::Warning, "Move everything?", p.p, p.tight);
    let footer = dialog
        .footer()
        .child(
            p.action(Action::Secondary, false, "Cancel", cx, |p, _, cx| {
                cancel(p, cx)
            }),
        )
        .child(p.action(
            Action::Danger,
            disabled,
            "Move everything",
            cx,
            |p, _, cx| start(p, cx),
        ));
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
        let text = warnings(&plan).join("\n");
        for word in [
            "South",
            "fork of Lab",
            "without asking",
            "One channel ends.",
            "Desk 2",
            "Different parents",
            "GitLab",
            "tower",
            "offline",
            "Design",
            "tokens",
        ] {
            assert!(text.contains(word), "{word}");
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
            let mut p=Page::new(gpui::WeakEntity::new_invalid(),super::super::super::account_settings::render,
                "/settings?tab=addon-authn-organization","p",true,false);
            p.data=json!({"user":{"id":"me","accountId":"north","addons":["authn"]},
                "accounts":{"accounts":[{"accountId":"north","name":"North"},{"accountId":"south","name":"South"}]},
                "plan":{"accountId":"south","name":"South","merges":[]}});
            p.mode="move-all".into();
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
}
