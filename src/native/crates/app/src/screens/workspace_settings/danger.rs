// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Reset, merge, archive and delete workspace actions.
use super::*;

fn reset_result(
    result: ApiResult<r::PostWorkspacesIdResetIdReply>,
    id: &str,
    skip: bool,
) -> ApiResult<Value> {
    match result {
        Ok(reply) => Ok(json!({"id":reply.id,"clearWorkspace":id})),
        Err(e @ client::api::Error::Http(409, _)) if !skip => {
            Ok(json!({"copyFailed":true,"error":failure(e)}))
        }
        Err(e) => Err(e),
    }
}

#[test]
fn only_first_copy_conflict_can_offer_to_skip() {
    let conflict = |status| Err(client::api::Error::Http(status, json!({})));
    assert_eq!(
        reset_result(conflict(409), "w", false).unwrap()["copyFailed"],
        true
    );
    assert!(reset_result(conflict(409), "w", true).is_err());
    assert!(reset_result(conflict(403), "w", false).is_err());
    let reply = r::PostWorkspacesIdResetIdReply {
        id: Some("new".into()),
        ..Default::default()
    };
    assert_eq!(
        reset_result(Ok(reply), "old", true).unwrap(),
        json!({"id":"new","clearWorkspace":"old"})
    );
}

fn reset(t: &mut Desktop, id: String, skip: bool, cx: &mut Cx) {
    t.save(
        move |api| async move {
            let body = r::PostWorkspacesIdResetIdBody {
                skip_uncopied_files: Some(skip),
                ..Default::default()
            };
            reset_result(
                r::post_workspaces_id_reset_id(&id, &body).send(&api).await,
                &id,
                skip || api.account_refusal().is_some(),
            )
        },
        |t, data, _| {
            if data["copyFailed"] == true {
                t.work.set("confirm", "skip");
                t.toast = Some(string(&data, "error").to_owned());
            } else if let Some(id) = data["id"].as_str() {
                t.visit(format!("/workspaces/{id}"));
                t.toast = Some("Workspace ID reset. Start its agent again.".into());
            }
        },
        cx,
    )
}

pub(super) fn archive_done(t: &mut Desktop, archived: bool) {
    t.work.set("confirm", "");
    // Live saves invalidate the settings query. Offline previews have no server
    // to read back from, so keep the new state with the workspace.
    if t.demo {
        t.work.set("demo-archived", archived.to_string());
    }
    t.toast = Some(
        if archived {
            "Workspace archived"
        } else {
            "Workspace restored"
        }
        .into(),
    );
}

pub(super) fn danger(t: &Desktop, id: &str, ws: &Value, p: Palette, cx: &Cx) -> Div {
    let name = string(ws, "name");
    let archived = t
        .work
        .enabled("demo-archived", !string(ws, "archivedAt").is_empty());
    let parent = string(ws, "forkOfId");
    let dark = t.dark;
    let mut body = column().gap(px(16.));
    let card = |title: String, help: String, notice: &str, control: Stateful<Div>| {
        let purge = title == "Purge Workspace";
        let merge = title.starts_with("Merge into ");
        let (edge, fill) = match (dark, purge, merge) {
            (true, _, true) => (0x3f3f46, 0x1d1d20),
            (false, _, true) => (0xe5e7eb, 0xfcfcfd),
            (true, true, _) => (0x4d181b, 0x24181b),
            (false, true, _) => (0xffc9c9, 0xfef2f2),
            (true, false, _) => (0x38181b, 0x231a1d),
            (false, false, _) => (0xffe2e2, 0xfffbfb),
        };
        let detail = column()
            .min_w_0()
            .when(!t.work.narrow, |d| d.flex_1())
            .gap(px(4.))
            .child(
                text(
                    title,
                    14.,
                    20.,
                    if purge {
                        if dark { 0xfb2c36 } else { 0xe7000b }
                    } else {
                        p.ink
                    },
                )
                .font_weight(FontWeight::BOLD),
            )
            .child(
                text(help, 11., 16.5, if dark { 0x9f9fa9 } else { 0x4a5565 })
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_normal(),
            )
            .when(!notice.is_empty(), |d| {
                d.child(
                    text(
                        notice.to_owned(),
                        11.,
                        16.5,
                        if dark { 0xffb900 } else { 0xbb4d00 },
                    )
                    .mt(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_normal(),
                )
            });
        div()
            .flex()
            .when(t.work.narrow, |d| d.flex_col())
            .when(!t.work.narrow, |d| d.items_center())
            .gap(px(24.))
            .border_1()
            .border_color(rgb(edge))
            .bg(rgb(fill))
            .p(px(24.))
            .pb(px(if !notice.is_empty() {
                26.
            } else if t.work.narrow || purge {
                25.
            } else {
                24.
            }))
            .rounded(px(4.))
            .shadow(ui::theme::shadow_sm())
            .child(detail)
            .child(control)
    };
    let key = id.to_owned();
    if !parent.is_empty() {
        let parent_name = t.board.space(parent).map_or(parent, |s| s.name.as_str());
        let n = t.board.space(id).map(|s| s.unfinished);
        let notice = match n {
            Some(1) => "Not yet: 1 task is not finished.".into(),
            Some(n) if n > 1 => format!("Not yet: {n} tasks are not finished."),
            _ => String::new(),
        };
        body=body.child(card(format!("Merge into {parent_name}"),format!("Stops this fork's agent, moves every task back to {parent_name} with its whole thread, and removes the fork. Its folder is left as it is, unless you choose to delete it."),&notice,
            Action::Primary.render("merge","Merge Fork",p,n!=Some(0)||t.work.saving,cx.listener(move|t,_,_,cx|{t.merge_from_settings(&key,cx);cx.notify()}))));
    } else {
        let count = t.board.spaces.iter().filter(|s| s.parent == id).count();
        if count > 0 {
            body=body.child(text(format!("This workspace has {count} fork{}. Merge {} back before archiving or purging it.",if count==1{""}else{"s"},if count==1{"it"}else{"them"}),11.,16.5,if dark{0x9f9fa9}else{0x4a5565}).font_weight(FontWeight::MEDIUM).whitespace_normal().px(px(4.)).pb(px(1.)))
        }
        body = body.child(card(
            if archived {
                "Restore Workspace"
            } else {
                "Archive Workspace"
            }
            .into(),
            if archived {
                "Bring this workspace back to active status."
            } else {
                "Make this workspace read-only. Connections will be paused."
            }
            .into(),
            "",
            Action::Secondary.render(
                "archive",
                if archived {
                    "Unarchive"
                } else {
                    "Archive Workspace"
                },
                p,
                t.work.saving,
                cx.listener(move |t, _, _, cx| {
                    if archived {
                        t.save(
                            call!(r::post_workspaces_id_unarchive(&key)),
                            |t, _, _| archive_done(t, false),
                            cx,
                        )
                    } else {
                        t.work.set("confirm", "archive");
                        cx.notify()
                    }
                }),
            ),
        ));
        if t.work.get("confirm") == "archive" && !archived {
            let key = id.to_owned();
            body=body.child(warning(t,"archive","Archive",format!("Are you sure you want to archive {}? It will be hidden from the active workspaces list, but you can still access it via direct link. Event triggers and workflow steps that create tasks in it are deleted, and unarchiving does not restore them.",workspace_form::slug(name)),p,cx,move|t,cx|{
                t.save(call!(r::post_workspaces_id_archive(&key)),|t,_,_|archive_done(t,true),cx)
            }));
        }
        body = body.child(card(
            "Purge Workspace".into(),
            "Permanently delete this workspace and all its history. This action is irreversible."
                .into(),
            "",
            Action::Danger.render(
                "purge",
                "Purge Permanent",
                p,
                t.work.saving,
                cx.listener(|t, _, _, cx| {
                    t.work.set("confirm", "purge");
                    cx.notify()
                }),
            ),
        ));
        if t.work.get("confirm") == "purge" {
            let key = id.to_owned();
            body=body.child(warning(t,"purge","Delete",format!("Are you sure you want to permanently delete '{name}'? This will erase all tasks, messages, and configurations. This cannot be undone."),p,cx,move|t,cx|{
                let old=key.clone();
                t.save(move|api|async move{ r::delete_workspaces_id(&old).send(&api).await?;Ok(json!({"clearWorkspace":old}))},|t,_,_|{t.visit("/tasks".into()); t.toast=Some("Workspace purged".into());},cx)
            }));
        }
    }
    body=body.child(card("Reset Workspace ID".into(),"Only needed if this workspace's MCP token has been compromised. The workspace gets a new ID, which revokes every token issued for the old one.".into(),"A running agent stops working until you start it again. Links to this workspace and its tasks change too.",
        Action::Secondary.render("reset","Reset ID",p,t.work.saving,cx.listener(|t,_,_,cx|{t.work.set("confirm","reset");cx.notify()}))).mt(px(16.)));
    let key = id.to_owned();
    match t.work.get("confirm") {
        "reset"=>body.child(warning(t,"reset","Reset ID",format!("Give '{name}' a new ID? Do this only if its MCP token has been compromised. Every token issued for it is revoked: a running agent stops working until you start it again, and links to this workspace and its tasks change too."),p,cx,move|t,cx|reset(t,key.clone(),false,cx))),
        "skip"=>body.child(caption("Some Files Could Not Be Copied",p)).child(warning(t,"skip","Reset anyway","Nothing was changed, so you can try again later. Resetting anyway revokes every MCP token and leaves those files out, along with any not yet tried if the storage stops answering: this workspace can no longer open them, though links copied earlier may still work.".into(),p,cx,move|t,cx|reset(t,key.clone(),true,cx))),
        _=>body
    }
}
