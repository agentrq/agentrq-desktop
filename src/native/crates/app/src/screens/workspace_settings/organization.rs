// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Move a workspace and its forks to another organization of this person.
use super::*;
use ui::forms::{Choice, Picked, Select, SelectKind};

pub(super) const TAB: &str = "addon-authn-organization";
const LABEL: &str = "Move workspace";

pub(super) fn check(t: &mut Desktop, cx: &mut Cx) {
    if !t.has_addon("authn")
        || !t.connection.signed
        || t.work.places_revision == Some(t.work.revision)
    {
        return;
    }
    let session = t.work.session.clone();
    let revision = t.work.revision;
    t.work.places_revision = Some(revision);
    boards::run(
        t.profile.clone(),
        cx,
        |api| async move {
            Ok(r::get_organizations()
                .send(&api)
                .await?
                .accounts
                .unwrap_or_default())
        },
        move |t, result, _| {
            if Rc::ptr_eq(&session, &t.work.session) && t.work.revision == revision {
                t.work.places = Some(result.unwrap_or_default());
            }
        },
    );
}

impl Desktop {
    fn current_place<'a>(&'a self, cx: &'a gpui::App) -> &'a str {
        cx.try_global::<terminal::SessionClient>()
            .and_then(|a| a.0.page_account())
            .unwrap_or(&self.connection.user)
    }

    pub(in crate::shell) fn menu_organization(&self, cx: &gpui::App) -> Option<&str> {
        let places = self.work.places.as_deref().filter(|v| v.len() > 1)?;
        let here = self.current_place(cx);
        places
            .iter()
            .find(|a| a.account_id.as_deref() == Some(here))?
            .name
            .as_deref()
            .filter(|name| !name.is_empty())
    }
}

fn choices(places: &[r::Workplace], here: &str) -> Vec<Choice> {
    if here.is_empty() || !places.iter().any(|a| a.account_id.as_deref() == Some(here)) {
        return Vec::new();
    }
    places
        .iter()
        .filter_map(|a| {
            let id = a.account_id.as_deref()?;
            if id == here || id.is_empty() {
                return None;
            }
            Some(Choice {
                id: id.into(),
                name: a
                    .name
                    .clone()
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| id.into()),
                detail: String::new(),
            })
        })
        .collect()
}

// The first POST is final. A subsequent sign-in failure must never offer
// to replay the move or open the workspace under the original account.
async fn transfer(api: Api, workspace: &str, account: &str, own: &str) -> ApiResult<ApiResult<()>> {
    r::post_organization_workspaces_id_move(
        workspace,
        &r::MoveWorkspaceRequest {
            account_id: Some(account.into()),
            ..Default::default()
        },
    )
    .send(&api)
    .await?;
    let switched = r::post_auth_refresh_account(&r::PostAuthRefreshAccountBody {
        account_id: Some(account.into()),
        ..Default::default()
    })
    .send(&api)
    .await;
    if let Err(e) = switched {
        return Ok(Err(e));
    }
    if account != own {
        // The new workspace and its forks do not count as a preexisting
        // workspace when the destination needs its initial supervisor.
        let _ =
            crate::worker::ensure_joined_account(api.for_account(Some(account)), Some(workspace))
                .await;
    }
    Ok(Ok(()))
}

fn sentence(message: &str) -> String {
    let mut chars = message.chars();
    let Some(first) = chars.next() else {
        return "Failed to move the workspace.".into();
    };
    let stop = if message.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    format!("{}{}{stop}", first.to_uppercase(), chars.as_str())
}

fn submit(t: &mut Desktop, workspace: String, account: String, cx: &mut Cx) {
    if t.work.saving || t.demo || t.connection.leaving {
        return;
    }
    t.work.saving = true;
    t.work.error.clear();
    let session = t.work.session.clone();
    let own = t.connection.user.clone();
    let route = t.path.clone();
    let from = workspace.clone();
    let to = account.clone();
    boards::run(
        t.profile.clone(),
        cx,
        move |api| async move { transfer(api, &from, &to, &own).await },
        move |t, result, _| {
            if !Rc::ptr_eq(&session, &t.work.session) {
                return;
            }
            t.work.saving = false;
            match result {
                Ok(switched) => {
                    if switched.is_ok() {
                        t.connection.moved_workspace =
                            Some((t.profile.clone(), account, workspace));
                    }
                    t.reload_account();
                }
                Err(e) => {
                    let message = sentence(&failure(e));
                    if route == t.path {
                        t.work.error = message;
                    } else {
                        t.toast = Some(message);
                    }
                }
            }
        },
    );
}

pub(super) fn render(t: &mut Desktop, id: &str, workspace: &Value, p: Palette, cx: &mut Cx) -> Div {
    if !string(workspace, "forkOfId").is_empty()
        || t.board.space(id).is_some_and(|w| !w.parent.is_empty())
    {
        return hint(
            "A fork moves with the workspace it was made from. Move that one.",
            p,
        );
    }
    let here = t.current_place(cx);
    let items = choices(t.work.places.as_deref().unwrap_or_default(), here);
    let account = t.work.get("destination").to_owned();
    let target = items
        .iter()
        .find(|item| item.id == account)
        .map(|item| item.name.clone());
    let label = "Move to another organization";
    let mut form = column().gap(px(8.)).child(caption(label, p));
    if t.work.saving {
        form = form.child(hint(target.clone().unwrap_or_default(), p));
    } else {
        let picker = t.work.organization_picker.get_or_insert_with(|| {
            let picker = cx.new(|cx| {
                let mut field = Select::new(SelectKind::Select, label, items, &account, p, cx)
                    .paired_arrows()
                    .placeholder("Choose an organization");
                field.field_weight = FontWeight::NORMAL;
                field
            });
            cx.subscribe(&picker, |t, _, pick: &Picked, cx| {
                t.work.set("destination", &pick.0);
                t.work.error.clear();
                cx.notify();
            })
            .detach();
            picker
        });
        let invalid = !t.work.error.is_empty();
        picker.update(cx, |picker, cx| picker.set_invalid(invalid, cx));
        form = form.child(picker.clone());
    }
    if !t.work.error.is_empty() {
        form = form.child(
            text(
                t.work.error.clone(),
                11.,
                17.,
                if t.dark { 0xff6467 } else { 0xe7000b },
            )
            .font_weight(FontWeight::BOLD)
            .id("move-error")
            .role(gpui::Role::Alert)
            .aria_label(t.work.error.clone()),
        );
    }
    let disabled = target.is_none() || t.work.saving || t.connection.leaving;
    let button = Action::Primary.render(
        "move-workspace",
        if t.work.saving { "Moving…" } else { LABEL },
        p,
        disabled,
        cx.listener(|t, _, _, cx| {
            t.work.set("confirm", "move-workspace");
            cx.notify()
        }),
    );
    let help = "The workspace goes with its tasks, messages, files, memory and forks, and is no longer in this organization. As here, only you see it there until you share it with a team.";
    let body = column()
        .gap(px(24.))
        .child(form.child(hint(help, p).pb(px(1.))))
        .child(row().justify_end().child(button));
    if let Some(name) = target
        && t.work.get("confirm") == "move-workspace"
    {
        let workspace = id.to_owned();
        use ui::confirmation::{Confirmation, Variant};
        let title = "Move this workspace?";
        let intro = "It moves to ";
        let target = gpui::StyledText::new(format!("{intro}{name} with its forks."))
            .with_highlights([(
                intro.len()..intro.len() + name.len(),
                gpui::HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    color: Some(rgb(if t.dark { 0xffffff } else { 0 }).into()),
                    ..Default::default()
                },
            )]);
        let message = column().gap(px(15.))
            .child(div().child(target))
            .child(div().child("What belongs to this organization stays here: its machine, skills, Pano docs, event triggers, workflow steps, Slack channel, Git Sync, shared websites, teams and projects. Moving it back does not bring these back."))
            .child(div().child("Afterwards, connect its agent again and turn its browser notifications on again. Tasks its agent is working on start over."));
        let content = Confirmation::new(Variant::Danger, title, p, t.work.compact)
            .heading(ui::typography::Style::Dialog.text(title, p))
            .icon(icon(
                r#"<path stroke-width="2" d="M3 12h18m-4-4 4 4-4 4"/>"#,
                20.,
                if t.dark { 0xff6467 } else { 0xe7000b },
            ))
            .prompt(
                message,
                LABEL,
                t.work.saving,
                cx,
                |t, _| t.work.set("confirm", ""),
                move |t, cx| {
                    if t.work.get("confirm") == "move-workspace" {
                        t.work.set("confirm", "");
                        submit(t, workspace.clone(), account.clone(), cx);
                    }
                },
            );
        show_confirmation(t, title, content, p);
    }
    body
}

#[test]
fn organization_destinations_require_membership_and_a_known_account() {
    assert_eq!(
        sentence("an agent is still running"),
        "An agent is still running."
    );
    assert_eq!(sentence("Already moved!"), "Already moved!");
    assert_eq!(sentence(""), "Failed to move the workspace.");
    let mut t = Desktop::new("/workspaces/w/settings".into(), false, false);
    t.connection.addons = vec!["authn".into()];
    let north = r::Workplace {
        account_id: Some("north".into()),
        name: Some("North".into()),
        ..Default::default()
    };
    let south = r::Workplace {
        account_id: Some("south".into()),
        ..Default::default()
    };
    t.work.places = Some(vec![north.clone()]);
    assert!(!tab_available(&t, TAB));
    t.work.places = Some(vec![north, south]);
    assert!(tab_available(&t, TAB));
    let places = t.work.places.as_ref().unwrap();
    assert!(choices(places, "").is_empty());
    assert!(choices(places, "elsewhere").is_empty());
    assert_eq!(choices(places, "north")[0].name, "south");
    assert_eq!(choices(places, "south")[0].name, "North");
    t.connection.addons.clear();
    assert!(!tab_available(&t, TAB));
}

#[tokio::test]
async fn organization_move_keeps_existing_workspaces_and_switches_after_success() {
    use super::super::test_server::{TestServer, reply};
    for (spaces, supervisor) in [
        (json!([{"id":"w"},{"id":"f","forkOfId":"w"}]), true),
        (json!([{"id":"w"},{"id":"other","archived":true}]), false),
        (Value::Null, false),
    ] {
        let server = TestServer::start(move |req| {
            if req.method == "GET" {
                return reply("200 OK", &[], &json!({"workspaces":spaces}).to_string());
            }
            reply("204 No Content", &[], "")
        })
        .await;
        let api = Api::new(&server.url).unwrap().for_account(Some("a"));
        transfer(api, "w", "b", "a").await.unwrap().unwrap();
        let calls = server.requests();
        assert_eq!(calls.len(), if supervisor { 4 } else { 3 });
        assert_eq!(calls[0].header("x-agentrq-page-account"), Some("a"));
        assert_eq!(calls[0].header("x-requested-with"), Some("fetch"));
        assert!(calls[1].target.ends_with("/auth/refresh/account"));
        assert_eq!(calls[2].header("x-agentrq-page-account"), Some("b"));
        if supervisor {
            assert!(calls[3].target.ends_with("/workspaces/supervisor"));
        }
    }
    let server = TestServer::start(|req| {
        if req.target.ends_with("/move") {
            reply("204 No Content", &[], "")
        } else {
            reply("403 Forbidden", &[], "{}")
        }
    })
    .await;
    assert!(
        transfer(Api::new(&server.url).unwrap(), "w", "a", "a")
            .await
            .unwrap()
            .is_err()
    );
    assert_eq!(server.requests().len(), 2);
}
