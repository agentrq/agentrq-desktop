// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace settings > Sharing. Each switch saves at once, against the
//! version of the team it changes.
use super::*;
use client::api::Error;
use ui::forms::Toggle;

const CHANGED: &str = "Someone changed this team, refreshed";
/// What teammates read of a shared workspace.
const READS: [(&str, &str); 2] = [("tasks", "Tasks"), ("memory", "Memory")];
const OPT_IN: &str = "autoOptInSkills";
/// What the workspace takes from a team, from one team at most.
const TEXTS: [(&str, &str, &str); 2] = [
    ("teamMission", "Use team mission", "mission"),
    (
        "teamSelfLearningNote",
        "Use team self-learning strategy",
        "self-learning strategy",
    ),
];

/// A part a share does not name is shared.
fn on(share: &Value, key: &str) -> bool {
    share[key] != false
}

/// The PUT: a new share names no part, so the server turns every one on; a
/// switch on a share sends all of them, the one flipped.
fn body(version: i64, share: Option<&Value>, flip: &str) -> r::ShareWorkspaceRequest {
    let part = |key: &str| share.map(|s| on(s, key) != (key == flip));
    r::ShareWorkspaceRequest {
        version: Some(version),
        tasks: part("tasks"),
        memory: part("memory"),
        auto_opt_in_skills: part(OPT_IN),
        team_mission: part("teamMission"),
        team_self_learning_note: part("teamSelfLearningNote"),
        ..Default::default()
    }
}

/// The other team whose share already gives the workspace this text.
fn taken_by<'a>(shares: &'a [Value], share: &Value, key: &str) -> Option<&'a str> {
    if on(share, key) {
        return None;
    }
    shares
        .iter()
        .find(|s| s["teamId"] != share["teamId"] && on(s, key))
        .map(|s| string(s, "teamName"))
}

fn part_message(ws: &str, team: &str, key: &str, now: bool) -> String {
    match key {
        "teamMission" | "teamSelfLearningNote" => {
            let text = if key == "teamMission" {
                "mission"
            } else {
                "self-learning strategy"
            };
            if now {
                format!("{ws} uses the {text} of {team}")
            } else {
                format!("{ws} keeps its own {text}")
            }
        }
        OPT_IN if now => format!("New team skills are turned on in {ws}"),
        OPT_IN => format!("New team skills stay off in {ws}"),
        _ if now => format!("{team} now reads the {key} of {ws}"),
        _ => format!("{team} no longer reads the {key} of {ws}"),
    }
}

/// Send a change of a team; one made over someone else's reads everything again.
fn change<F: Future<Output = ApiResult<Value>> + Send + 'static>(
    t: &mut Desktop,
    request: impl FnOnce(Api) -> F + Send + 'static,
    done: String,
    cx: &mut Cx,
) {
    t.save(
        move |api: Api| async move {
            match request(api).await {
                Err(Error::Http(409, _)) => Ok(json!({"error": CHANGED})),
                reply => reply,
            }
        },
        move |t, v, _| t.toast = Some(v["error"].as_str().map_or(done, str::to_owned)),
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn switch(
    id: String,
    label: &str,
    aria: String,
    checked: bool,
    disabled: bool,
    p: Palette,
    cx: &Cx,
    act: impl Fn(&mut Desktop, &mut Window, &mut Cx) + 'static,
) -> Stateful<Div> {
    let click = cx.listener(move |t, _: &(), w, cx| {
        if !disabled && !t.work.saving {
            act(t, w, cx);
            cx.notify()
        }
    });
    Toggle::Switch
        .render(id, "", checked, p, move |_, w, cx| click(&(), w, cx))
        .gap_0()
        .min_h(px(24.))
        .when(!label.is_empty(), |d| {
            d.child(
                text(
                    label.to_owned(),
                    13.,
                    20.,
                    if p.stage == ui::theme::DARK.stage {
                        0xd4d4d8
                    } else {
                        0x364153
                    },
                )
                .ml(px(12.))
                .font_weight(FontWeight::SEMIBOLD),
            )
        })
        .aria_label(aria)
        .justify_start()
        .when(disabled, |d| {
            d.opacity(0.4).a11y_synthetic_children(ui::rows::disabled)
        })
}

pub(super) fn render(
    t: &Desktop,
    id: &str,
    workspace: &Value,
    data: &Value,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let ws_name = string(workspace, "name").to_owned();
    let fork = !string(workspace, "forkOfId").is_empty();
    let shares = list(data, "shares");
    let mut d = column().gap(px(16.)).child(
        column()
            .ml(px(4.))
            .gap(px(4.))
            .child(section_title("Sharing", p).ml(px(0.)))
            .child(hint(
                "Teammates see a shared workspace and its tasks, read-only.",
                p,
            )),
    );
    if list(data, "teams").is_empty() {
        d = d.child(
            actions()
                .child(hint("You are not in a team yet.", p))
                .child(link("Create one", "/team/new", p, cx))
                .child(hint("or accept an invitation to share this workspace.", p)),
        )
    }
    for team in list(data, "teams") {
        let tid = string(team, "id").to_owned();
        let team_name = string(team, "name").to_owned();
        let Some(version) = team_version(team) else {
            d = d.child(
                card(p).child(
                    row()
                        .gap(px(12.))
                        .p(px(16.))
                        .child(caption(team_name, p))
                        .child(hint("Unable to load team settings.", p))
                        .child(chip("Retry", false, p, cx, |t, _, _| t.work.refresh())),
                ),
            );
            continue;
        };
        let share = shares.iter().find(|s| s["teamId"] == tid.as_str());
        let mut header = row().gap(px(12.)).px(px(16.)).py(px(12.)).child(
            column()
                .min_w_0()
                .flex_1()
                .child(
                    text(team_name.clone(), 14., 20., p.ink)
                        .font_weight(FontWeight::BOLD)
                        .truncate(),
                )
                .when(fork, |d| d.child(hint("Shared with parent", p))),
        );
        if !fork {
            let (ws, team) = (id.to_owned(), tid.clone());
            let (wsn, tn) = (ws_name.clone(), team_name.clone());
            let shared = share.is_some();
            header = header.child(switch(
                format!("share-{tid}"),
                "",
                format!("Share {ws_name} with {team_name}"),
                shared,
                false,
                p,
                cx,
                move |t, w, cx| {
                    if shared {
                        let (ws, team) = (ws.clone(), team.clone());
                        let done = format!("Stopped sharing {wsn} with {tn}");
                        t.ask(
                            "Stop sharing",
                            format!(
                                "Teammates in {tn} will stop seeing {wsn} and its tasks immediately."
                            ),
                            "Stop sharing",
                            p,
                            w,
                            cx,
                            move |t, cx| {
                                let request = r::delete_workspaces_id_shares_team_id(&ws, &team)
                                    .query("version", version);
                                change(t, call!(request), done.clone(), cx)
                            },
                        )
                    } else {
                        let request = r::put_workspaces_id_shares_team_id(
                            &ws,
                            &team,
                            &body(version, None, ""),
                        );
                        change(t, call!(request), format!("Shared {wsn} with {tn}"), cx)
                    }
                },
            ))
        }
        let mut item = column()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(p.line))
            .child(header);
        if let Some(share) = share.filter(|_| !fork) {
            let part = |key: &'static str, label: &str, aria: String, disabled: bool, cx: &Cx| {
                let (ws, team) = (id.to_owned(), tid.clone());
                let next = body(version, Some(share), key);
                let now = !on(share, key);
                let done = part_message(&ws_name, &team_name, key, now);
                switch(
                    format!("share-{tid}-{key}"),
                    label,
                    aria,
                    on(share, key),
                    disabled,
                    p,
                    cx,
                    move |t, _, cx| {
                        let request = r::put_workspaces_id_shares_team_id(&ws, &team, &next);
                        change(t, call!(request), done.clone(), cx)
                    },
                )
            };
            let mut reads = column()
                .gap(px(12.))
                .child(section_title("Teammates can read", p).ml(px(0.)));
            for (key, label) in READS {
                reads = reads.child(part(
                    key,
                    label,
                    format!("Share the {key} of {ws_name} with {team_name}"),
                    false,
                    cx,
                ))
            }
            let mut uses = column()
                .gap(px(12.))
                .child(section_title("This workspace uses",p).ml(px(0.)))
                .child(part(
                    OPT_IN,
                    "Auto opt-in to team skills",
                    format!("Turn new team skills on in {ws_name}"),
                    false,
                    cx,
                ))
                .child(hint(
                    "New team skills are turned on in this workspace. Skills you turn off stay off.",
                    p,
                ).ml(px(56.)).mt(px(-8.)).whitespace_normal());
            for (key, label, text) in TEXTS {
                let taken = taken_by(shares, share, key);
                uses = uses.child(part(
                    key,
                    label,
                    format!("{label} of {team_name} in {ws_name}"),
                    taken.is_some(),
                    cx,
                ));
                if let Some(other) = taken {
                    uses = uses.child(hint(
                        format!("{ws_name} uses the {text} of {other}: turn it off there first."),
                        p,
                    ))
                }
            }
            item = item.child(
                div()
                    .flex()
                    .items_start()
                    .when(t.work.narrow, |d| d.flex_col())
                    .gap(px(24.))
                    .px(px(16.))
                    .py(px(16.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(reads.min_w_0().when(!t.work.narrow, |d| d.flex_1()))
                    .child(uses.min_w_0().when(!t.work.narrow, |d| d.flex_1())),
            )
        }
        d = d.child(item)
    }
    // A fork reads its parent's memory, so it has none of its own to choose.
    if !fork && !list(data, "peers").is_empty() {
        d = d.child(
            column()
                .gap(px(4.))
                .child(caption("Teammates' memory your agent reads", p))
                .child(hint(
                    "Your agent's memory index lists each teammate's memory in this team workspace. Turn one off to leave it out; they are not told.",
                    p,
                )),
        );
        for peer in list(data, "peers") {
            let user = string(peer, "userId").to_owned();
            let name = match string(peer, "name") {
                "" => "A member",
                name => name,
            };
            let included = peer["included"] == true;
            let (ws, who) = (id.to_owned(), user.clone());
            let done = format!(
                "{} {name}’s memory",
                if included { "Left out" } else { "Included" }
            );
            d = d.child(
                row()
                    .id(format!("teammate-{}", string(peer, "workspaceId")))
                    .gap(px(12.))
                    .py(px(12.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(ui::rows::avatar(
                        name,
                        p,
                        32.,
                        t.picture(string(peer, "picture")),
                    ))
                    .child(
                        column()
                            .min_w_0()
                            .flex_1()
                            .child(
                                text(name.to_owned(), 14., 20., p.ink)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .truncate(),
                            )
                            .child(hint(updated(peer, chrono::Utc::now()), p)),
                    )
                    .child(switch(
                        format!("memory-{user}-{}", string(peer, "workspaceId")),
                        "",
                        format!("Your agent reads {name}'s memory"),
                        included,
                        false,
                        p,
                        cx,
                        move |t, _, cx| {
                            let request = r::put_workspaces_id_teammate_memories_user_id(
                                &ws,
                                &who,
                                &Default::default(),
                            )
                            .json(&json!({"included": !included}));
                            change(t, call!(request), done.clone(), cx)
                        },
                    )),
            )
        }
    }
    d
}

fn team_version(team: &Value) -> Option<i64> {
    team["version"].as_i64().filter(|v| *v > 0)
}

fn updated(peer: &Value, now: chrono::DateTime<chrono::Utc>) -> String {
    match chrono::DateTime::parse_from_rfc3339(string(peer, "updatedAt")) {
        Ok(at) => format!(
            "Updated {} ago",
            crate::records::relative((now - at.to_utc()).num_seconds())
        ),
        Err(_) => "No memory yet".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::core::prelude::v1::test;

    #[test]
    fn incomplete_team_records_cannot_send_a_zero_version() {
        for team in [json!({}), json!({"version":0}), json!({"version":-1})] {
            assert_eq!(team_version(&team), None);
        }
        assert_eq!(team_version(&json!({"version":18})), Some(18));
    }
    #[test]
    fn a_new_share_names_no_part_and_a_switch_sends_them_all() {
        assert_eq!(
            serde_json::to_value(body(3, None, "")).unwrap(),
            json!({"version": 3})
        );
        let share = json!({"teamId":"a","memory":false});
        assert_eq!(
            serde_json::to_value(body(4, Some(&share), "tasks")).unwrap(),
            json!({"version":4,"tasks":false,"memory":false,"autoOptInSkills":true,
                "teamMission":true,"teamSelfLearningNote":true})
        );
        assert_eq!(
            body(4, Some(&share), "memory").memory,
            Some(true),
            "flipped back on"
        );
    }

    #[test]
    fn a_text_is_taken_from_one_team() {
        let shares = [
            json!({"teamId":"a","teamName":"Red","teamMission":false}),
            json!({"teamId":"b","teamName":"Blue","teamSelfLearningNote":false}),
        ];
        assert_eq!(taken_by(&shares, &shares[0], "teamMission"), Some("Blue"));
        assert_eq!(taken_by(&shares, &shares[0], "teamSelfLearningNote"), None);
        assert_eq!(
            taken_by(&shares, &shares[1], "teamSelfLearningNote"),
            Some("Red")
        );
        assert_eq!(taken_by(&shares[..1], &shares[0], "teamMission"), None);
    }

    #[test]
    fn messages() {
        for (key, now, want) in [
            ("tasks", true, "T now reads the tasks of W"),
            ("memory", false, "T no longer reads the memory of W"),
            (OPT_IN, true, "New team skills are turned on in W"),
            (OPT_IN, false, "New team skills stay off in W"),
            ("teamMission", true, "W uses the mission of T"),
            (
                "teamSelfLearningNote",
                false,
                "W keeps its own self-learning strategy",
            ),
        ] {
            assert_eq!(part_message("W", "T", key, now), want);
        }
        let now = "2027-01-01T01:00:00Z".parse().unwrap();
        assert_eq!(
            updated(&json!({"updatedAt":"2027-01-01T00:00:00Z"}), now),
            "Updated 1h ago"
        );
        assert_eq!(updated(&json!({}), now), "No memory yet");
    }
}
