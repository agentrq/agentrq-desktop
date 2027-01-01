// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV013 · Start an empty team or import an exported team.
use super::account::*;
fn valid(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 100
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(teams) = p.read("teams", json!({"teams":[]}), request!(r::get_teams()), cx) else {
        return p.wait(cx);
    };
    let Some(invites) = p.read(
        "invitations",
        json!({"invitations":[]}),
        request!(r::get_invitations()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let first = list(&teams["teams"]).is_empty();
    if !p.fields.contains_key("name") {
        p.choices.insert("team-autofocus".into(), "name".into());
    }
    let name = p.field("name", "Team name", "", cx);
    p.fields["name"].update(cx, |editor, _| editor.placeholder = Some("e.g. Core"));
    let import = p.import(true, cx);
    let form = p
        .card()
        .when(first, |d| d.child(p.heading("Create your first team")))
        .child(name)
        .child(row().justify_end().child(p.action(
            ui::forms::Action::Primary,
            !valid(&p.value("name", cx)),
            "Create",
            cx,
            |p, _, cx| {
                let name = p.value("name", cx);
                if !valid(&name) {
                    p.error = "Enter a team name of up to 100 characters.".into();
                    return;
                }
                p.run(
                    request!(r::post_teams(&r::TeamNameRequest {
                        name: Some(name),
                        ..Default::default()
                    })),
                    |p, v, cx| {
                        p.refresh_teams(cx);
                        p.go(
                            &format!("/teams/{}/settings?tab=invitations", s(&v["id"])),
                            cx,
                        )
                    },
                    cx,
                )
            },
        )));
    let count = list(&invites["invitations"]).len();
    let body=col().max_w(px(544.)).gap(px(16.)).child(form).child(p.card().gap(px(12.)).child(p.heading("Import a team").mb(px(-4.)))
 .child(ui::typography::Style::Help.text("Bring in a file that Export the team downloaded on another server. The best order to import is: the team, then your account, then the same team file once more. Your account is imported in Your Data, and that last import adds only what is missing. Nobody else comes in with a file, so invite your teammates afterwards. Imports take up to 16 MB.", p.p)).child(import))
 .child(if count==0{line("You have no invitations.",11.,16.5,p.p.quiet).ml(px(4.))}else{p.link(&format!("Invitations ({count})"),"/invitations",cx)});
    p.layout(if first{"Teams"}else{"Create a team"},"Teams let you see each other's workspaces and tasks, read-only. You choose which of yours to share.",body)
}
#[test]
fn team_name() {
    assert!(!valid(" "));
    assert!(valid(&"é".repeat(100)));
    assert!(!valid(&"a".repeat(101)))
}
