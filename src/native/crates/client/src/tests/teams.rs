// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Team actions use the real request encoder, transport and response decoder.
use super::action::{action, body};
use super::*;
use crate::api::Request;
use serde_json::Value;

// Check both the wire payload and the record the screen receives. The shared
// action helper refuses each first attempt and checks for unintended retries.
async fn check<T: serde::de::DeserializeOwned + serde::Serialize>(
    method: &str,
    path: &str,
    request: impl Fn() -> Request<T>,
    payload: Value,
    response: &'static str,
) {
    let (result, call) = action(method, path, request, response).await;
    if payload.is_null() {
        assert!(call.body.is_empty(), "{path}");
    } else {
        assert_eq!(body(call), payload, "{path}");
    }
    let expected = if response.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(response).unwrap()
    };
    assert_eq!(json!(result), expected, "{path}");
}

#[tokio::test]
async fn team_members_and_activity() {
    check(
        "GET",
        "teams",
        get_teams,
        Value::Null,
        r#"{"teams":[{"id":"t","name":"North"}]}"#,
    )
    .await;
    check(
        "GET",
        "teams/t",
        || get_teams_team_id("t"),
        Value::Null,
        r#"{"name":"North","version":2}"#,
    )
    .await;
    check(
        "PATCH",
        "teams/t",
        || {
            patch_teams_team_id(
                "t",
                &TeamNameRequest {
                    name: Some("East".into()),
                    version: Some(2),
                    ..Default::default()
                },
            )
        },
        json!({"name":"East","version":2}),
        r#"{"name":"East","version":3}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/members",
        || get_teams_team_id_members("t"),
        Value::Null,
        r#"{"members":[{"userId":"u","you":false}],"version":3}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/members/u?version=3",
        || delete_teams_team_id_members_user_id("t", "u").query("version", 3),
        Value::Null,
        r#"{"version":4}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/activities?before=a&limit=20",
        || {
            get_teams_team_id_activities("t")
                .query("before", "a")
                .query("limit", 20)
        },
        Value::Null,
        r#"{"activities":[{"action":"member.removed","targetUser":{"userId":"u"}}]}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/leave",
        || {
            post_teams_team_id_leave(
                "t",
                &TeamVersionRequest {
                    version: Some(4),
                    ..Default::default()
                },
            )
        },
        json!({"version":4}),
        "",
    )
    .await;
    check(
        "DELETE",
        "teams/t?version=4",
        || delete_teams_team_id("t").query("version", 4),
        Value::Null,
        "",
    )
    .await;
}

#[tokio::test]
async fn team_invitations() {
    check(
        "GET",
        "teams/t/invitations",
        || get_teams_team_id_invitations("t"),
        Value::Null,
        r#"{"invitations":[{"id":"i"}],"version":2}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/invitations",
        || {
            post_teams_team_id_invitations(
                "t",
                &CreateTeamInvitationRequest {
                    email: Some("a@test.org".into()),
                    version: Some(2),
                    ..Default::default()
                },
            )
        },
        json!({"email":"a@test.org","version":2}),
        r#"{"emailSent":false,"link":"/invite#private","version":3}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/invitations/i?version=3",
        || delete_teams_team_id_invitations_invitation_id("t", "i").query("version", 3),
        Value::Null,
        r#"{"version":4}"#,
    )
    .await;
    check(
        "GET",
        "invitations",
        get_invitations,
        Value::Null,
        r#"{"invitations":[{"id":"i","teamName":"East"}]}"#,
    )
    .await;
    let token = TeamInvitationTokenRequest {
        token: Some("private".into()),
        ..Default::default()
    };
    check(
        "POST",
        "invitations/preview",
        || post_invitations_preview(&token),
        json!({"token":"private"}),
        r#"{"teamName":"East","emailMatches":true}"#,
    )
    .await;
    check(
        "POST",
        "invitations/accept",
        || post_invitations_accept(&token),
        json!({"token":"private"}),
        r#"{"id":"t"}"#,
    )
    .await;
    check(
        "POST",
        "invitations/i/accept",
        || post_invitations_invitation_id_accept("i"),
        Value::Null,
        r#"{"id":"t"}"#,
    )
    .await;
    check(
        "POST",
        "invitations/i/decline",
        || post_invitations_invitation_id_decline("i"),
        Value::Null,
        "",
    )
    .await;
}

#[tokio::test]
async fn organization_invitations() {
    let token = TokenRequest {
        token: Some("private".into()),
        ..Default::default()
    };
    let invitation = r#"{"invitation":{"id":"i","email":"a@test.org"}}"#;
    let list = r#"{"invitations":[{"id":"i"}]}"#;
    check(
        "GET",
        "organization/invitations",
        get_organization_invitations,
        Value::Null,
        list,
    )
    .await;
    check(
        "POST",
        "organization/invitations",
        || {
            post_organization_invitations(&InviteRequest {
                email: Some("a@test.org".into()),
                role: Some("member".into()),
                ..Default::default()
            })
        },
        json!({"role":"member","email":"a@test.org"}),
        invitation,
    )
    .await;
    check(
        "POST",
        "organization/invitations/i/send",
        || post_organization_invitations_id_send("i"),
        Value::Null,
        invitation,
    )
    .await;
    check(
        "DELETE",
        "organization/invitations/i",
        || delete_organization_invitations_id("i"),
        Value::Null,
        r#"{"status":"ok"}"#,
    )
    .await;
    check(
        "GET",
        "organization-invitations",
        get_incoming_organization_invitations,
        Value::Null,
        list,
    )
    .await;
    check(
        "POST",
        "organization-invitations/open",
        || post_organization_invitations_open(&token),
        json!({"token":"private"}),
        invitation,
    )
    .await;
    check(
        "POST",
        "organization-invitations/later",
        post_organization_invitations_later,
        Value::Null,
        r#"{"status":"ok"}"#,
    )
    .await;
    check(
        "POST",
        "organization-invitations/i/accept",
        || post_organization_invitations_id_accept("i"),
        Value::Null,
        r#"{"accountId":"joined"}"#,
    )
    .await;
    check(
        "POST",
        "organization-invitations/i/decline",
        || post_organization_invitations_id_decline("i"),
        Value::Null,
        r#"{"status":"ok"}"#,
    )
    .await;
    check(
        "POST",
        "auth/invitation",
        || post_auth_invitation(&token),
        json!({"token":"private"}),
        invitation,
    )
    .await;
    check(
        "POST",
        "auth/invitation/yes",
        || post_auth_invitation_yes(&token),
        json!({"token":"private"}),
        "{}",
    )
    .await;
}

#[tokio::test]
async fn sharing_tasks_and_pano() {
    check(
        "PUT",
        "workspaces/w/shares/t",
        || {
            put_workspaces_id_shares_team_id(
                "w",
                "t",
                &ShareWorkspaceRequest {
                    version: Some(1),
                    tasks: Some(true),
                    memory: Some(false),
                    ..Default::default()
                },
            )
        },
        json!({"version":1,"tasks":true,"memory":false}),
        r#"{"teamId":"t","version":2}"#,
    )
    .await;
    check(
        "DELETE",
        "workspaces/w/shares/t?version=2",
        || delete_workspaces_id_shares_team_id("w", "t").query("version", 2),
        Value::Null,
        r#"{"version":3}"#,
    )
    .await;
    check(
        "PUT",
        "pano/d/shares/t",
        || {
            put_pano_id_shares_team_id(
                "d",
                "t",
                &TeamVersionRequest {
                    version: Some(3),
                    ..Default::default()
                },
            )
        },
        json!({"version":3}),
        r#"{"docId":"d","version":4}"#,
    )
    .await;
    check(
        "DELETE",
        "pano/d/shares/t?version=4",
        || delete_pano_id_shares_team_id("d", "t").query("version", 4),
        Value::Null,
        r#"{"version":5}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/workspaces",
        || get_teams_team_id_workspaces("t"),
        Value::Null,
        r#"{"workspaces":[{"id":"w","teamWorkspaceId":"s"}]}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/tasks?workspace=Main+team&offset=10",
        || {
            get_teams_team_id_tasks("t")
                .query("workspace", "Main team")
                .query("offset", 10)
        },
        Value::Null,
        r#"{"tasks":[{"id":"a","workspaceId":"w"}]}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/tasks/a",
        || get_teams_team_id_tasks_task_id("t", "a"),
        Value::Null,
        r#"{"task":{"id":"a"},"workspace":{"name":"Main"}}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/analytics?range=7d",
        || get_teams_team_id_analytics("t").query("range", "7d"),
        Value::Null,
        r#"{"summary":{"tasksCompleted":12}}"#,
    )
    .await;
    for who in ["human", "agent"] {
        check(
            "POST",
            "teams/t/tasks/a/clone",
            || {
                post_teams_team_id_tasks_task_id_clone(
                    "t",
                    "a",
                    &PostTeamsTeamIdTasksTaskIdCloneBody {
                        workspace_id: Some("dest".into()),
                        assignee: Some(who.into()),
                        ..Default::default()
                    },
                )
            },
            json!({"workspaceId":"dest","assignee":who}),
            r#"{"task":{"id":"copy","workspaceId":"dest"}}"#,
        )
        .await;
    }
    check(
        "GET",
        "teams/t/pano",
        || get_teams_team_id_pano("t"),
        Value::Null,
        r#"{"docs":[{"id":"d"}]}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/pano/d",
        || get_teams_team_id_pano_doc_id("t", "d"),
        Value::Null,
        r#"{"doc":{"id":"d","markdown":"hello"}}"#,
    )
    .await;
    let (task, _) = action(
        "GET",
        "teams/t/tasks/a/attachments/f",
        || get_teams_team_id_tasks_task_id_attachments_attachment_id("t", "a", "f"),
        "task\0file",
    )
    .await;
    assert_eq!(task, b"task\0file");
    let (pano, _) = action(
        "GET",
        "teams/t/pano/d/files/f",
        || get_teams_team_id_pano_doc_id_files_file_id("t", "d", "f"),
        "doc\0file",
    )
    .await;
    assert_eq!(pano, b"doc\0file");
}

#[tokio::test]
async fn shared_workspace_text_and_sync() {
    let path = "teams/t/team-workspaces/s";
    let git = "teams/t/team-workspaces/s/git-sync";
    check(
        "GET",
        path,
        || get_teams_team_id_team_workspaces_team_workspace_id("t", "s"),
        Value::Null,
        r#"{"id":"s","mission":"before"}"#,
    )
    .await;
    check(
        "PUT",
        path,
        || {
            put_teams_team_id_team_workspaces_team_workspace_id(
                "t",
                "s",
                &SetTeamWorkspaceRequest {
                    version: Some(2),
                    mission: Some("after".into()),
                    self_learning_loop_note: Some(String::new()),
                    ..Default::default()
                },
            )
        },
        json!({"version":2,"mission":"after","selfLearningLoopNote":""}),
        r#"{"id":"s","version":3,"mission":"after"}"#,
    )
    .await;
    check(
        "GET",
        &format!("{git}?repositories=true"),
        || {
            get_teams_team_id_team_workspaces_team_workspace_id_git_sync("t", "s")
                .query("repositories", true)
        },
        Value::Null,
        r#"{"enabled":false,"repositories":[{"repo":"team/source"}]}"#,
    )
    .await;
    check(
        "PUT",
        git,
        || {
            put_teams_team_id_team_workspaces_team_workspace_id_git_sync(
                "t",
                "s",
                &PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncBody {
                    version: Some(3),
                    provider: Some("github".into()),
                    repo: Some("team/source".into()),
                    branch: Some("skills".into()),
                    ..Default::default()
                },
            )
        },
        json!({"version":3,"provider":"github","repo":"team/source","branch":"skills"}),
        r#"{"enabled":true,"version":4}"#,
    )
    .await;
    check(
        "DELETE",
        &format!("{git}?version=4"),
        || {
            delete_teams_team_id_team_workspaces_team_workspace_id_git_sync("t", "s")
                .query("version", 4)
        },
        Value::Null,
        r#"{"version":5}"#,
    )
    .await;
}

#[tokio::test]
async fn team_skills_and_nested_files() {
    let skills = "teams/t/team-workspaces/s/skills";
    let skill = "teams/t/team-workspaces/s/skills/k";
    let file = "teams/t/team-workspaces/s/skills/k/files/docs/a%20b.md";
    let detail = r#"{"skill":{"id":"k","name":"review"}}"#;
    let list = r#"{"skills":[{"id":"k","name":"review"}]}"#;
    check(
        "GET",
        "workspaces/w/team-skills",
        || get_workspaces_id_team_skills("w"),
        Value::Null,
        list,
    )
    .await;
    check(
        "PUT",
        "workspaces/w/team-skills/k",
        || {
            put_workspaces_id_team_skills_skill_id(
                "w",
                "k",
                &PutWorkspacesIdTeamSkillsSkillIdBody {
                    on: Some(false),
                    ..Default::default()
                },
            )
        },
        json!({"on":false}),
        detail,
    )
    .await;
    check(
        "GET",
        skills,
        || get_teams_team_id_team_workspaces_team_workspace_id_skills("t", "s"),
        Value::Null,
        list,
    )
    .await;
    check(
        "POST",
        skills,
        || {
            post_teams_team_id_team_workspaces_team_workspace_id_skills(
                "t",
                "s",
                &PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsBody {
                    content: Some("review\n".into()),
                    ..Default::default()
                },
            )
        },
        json!({"content":"review\n"}),
        detail,
    )
    .await;
    check(
        "POST",
        &format!("{skills}/import"),
        || {
            post_teams_team_id_team_workspaces_team_workspace_id_skills_import(
                "t",
                "s",
                &PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportBody {
                    url: Some("https://example.org/repo".into()),
                    overwrite: Some(false),
                    skills: Some(vec!["review".into()]),
                    ..Default::default()
                },
            )
        },
        json!({"url":"https://example.org/repo","overwrite":false,"skills":["review"]}),
        r#"{"imported":[{"name":"review"}]}"#,
    )
    .await;
    check(
        "GET",
        skill,
        || get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id("t", "s", "k"),
        Value::Null,
        detail,
    )
    .await;
    check(
        "GET",
        file,
        || {
            get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
                "t",
                "s",
                "k",
                "docs/a b.md",
            )
        },
        Value::Null,
        r#"{"file":{"path":"docs/a b.md","content":"old","version":2}}"#,
    )
    .await;
    for version in [None, Some(2)] {
        let mut payload = json!({"content":"new\n"});
        if let Some(v) = version {
            payload["version"] = json!(v);
        }
        check(
            "PUT",
            file,
            || {
                put_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
                    "t",
                    "s",
                    "k",
                    "docs/a b.md",
                    &PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsSkillIdFilesPathBody {
                        content: Some("new\n".into()),
                        version,
                        ..Default::default()
                    },
                )
            },
            payload,
            r#"{"file":{"version":3,"content":"new\n"}}"#,
        )
        .await;
    }
    check(
        "DELETE",
        file,
        || {
            delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
                "t",
                "s",
                "k",
                "docs/a b.md",
            )
        },
        Value::Null,
        detail,
    )
    .await;
    check(
        "DELETE",
        skill,
        || delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id("t", "s", "k"),
        Value::Null,
        "",
    )
    .await;
}

#[tokio::test]
async fn projects_milestones_links_and_workspaces() {
    let detail = r#"{"project":{"id":"p","version":2}}"#;
    check(
        "GET",
        "teams/t/issue-key",
        || get_teams_team_issue_key("t"),
        Value::Null,
        r#"{"issueKey":""}"#,
    )
    .await;
    check(
        "PUT",
        "teams/t/issue-key",
        || {
            put_teams_team_issue_key(
                "t",
                &SetIssueKeyRequest {
                    issue_key: Some("ABC".into()),
                    ..Default::default()
                },
            )
        },
        json!({"issueKey":"ABC"}),
        r#"{"issueKey":"ABC"}"#,
    )
    .await;
    check(
        "GET",
        "teams/t/projects?q=a%26b",
        || get_teams_team_projects("t").query("q", "a&b"),
        Value::Null,
        r#"{"projects":[{"id":"p"}],"nextCursor":"c"}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/projects",
        || {
            post_teams_team_projects(
                "t",
                &ProjectRequest {
                    name: Some("Design".into()),
                    ..Default::default()
                },
            )
        },
        json!({"name":"Design"}),
        detail,
    )
    .await;
    check(
        "GET",
        "teams/t/projects/p",
        || get_teams_team_projects_id("t", "p"),
        Value::Null,
        detail,
    )
    .await;
    check(
        "PATCH",
        "teams/t/projects/p",
        || {
            patch_teams_team_projects_id(
                "t",
                "p",
                &ProjectRequest {
                    version: Some(1),
                    summary: Some(String::new()),
                    ..Default::default()
                },
            )
        },
        json!({"version":1,"summary":""}),
        detail,
    )
    .await;
    check(
        "POST",
        "teams/t/projects/p/milestones",
        || {
            post_teams_team_projects_id_milestones(
                "t",
                "p",
                &MilestoneRequest {
                    name: Some("First".into()),
                    ..Default::default()
                },
            )
        },
        json!({"name":"First"}),
        r#"{"milestones":[{"id":"m","version":1}]}"#,
    )
    .await;
    check(
        "PATCH",
        "teams/t/projects/p/milestones/m",
        || {
            patch_teams_team_projects_id_milestones_milestone(
                "t",
                "p",
                "m",
                &MilestoneRequest {
                    name: Some("Next".into()),
                    version: Some(1),
                    ..Default::default()
                },
            )
        },
        json!({"name":"Next","version":1}),
        r#"{"milestones":[{"id":"m","version":2}]}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/projects/p/milestones/m?version=2",
        || delete_teams_team_projects_id_milestones_milestone("t", "p", "m").query("version", 2),
        Value::Null,
        r#"{"milestones":[]}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/projects/p/links",
        || {
            post_teams_team_projects_id_links(
                "t",
                "p",
                &ProjectLinkRequest {
                    doc_id: Some("d".into()),
                    ..Default::default()
                },
            )
        },
        json!({"docId":"d"}),
        r#"{"links":[{"id":"l"}]}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/projects/p/links/l",
        || delete_teams_team_projects_id_links_link("t", "p", "l"),
        Value::Null,
        r#"{"links":[]}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/projects/p/workspaces",
        || {
            post_teams_team_projects_id_workspaces(
                "t",
                "p",
                &ProjectWorkspaceRequest {
                    workspace_id: Some("w".into()),
                    ..Default::default()
                },
            )
        },
        json!({"workspaceId":"w"}),
        r#"{"workspaces":[{"workspaceId":"w"}]}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/projects/p/workspaces/w",
        || delete_teams_team_projects_id_workspaces_workspace("t", "p", "w"),
        Value::Null,
        r#"{"workspaces":[]}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/projects/p?version=2",
        || delete_teams_team_projects_id("t", "p").query("version", 2),
        Value::Null,
        "",
    )
    .await;
}

#[tokio::test]
async fn issues_tasks_links_blockers_and_history() {
    let detail = r#"{"issue":{"id":"i","identifier":"ABC-1"}}"#;
    check(
        "GET",
        "teams/t/issues?project=p",
        || get_teams_team_issues("t").query("project", "p"),
        Value::Null,
        r#"{"issues":[{"id":"i"}]}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/issues",
        || {
            post_teams_team_issues(
                "t",
                &IssueRequest {
                    project_id: Some("p".into()),
                    title: Some("Fix".into()),
                    ..Default::default()
                },
            )
        },
        json!({"projectId":"p","title":"Fix"}),
        detail,
    )
    .await;
    check(
        "GET",
        "teams/t/issues/ABC-1",
        || get_teams_team_issues_id("t", "ABC-1"),
        Value::Null,
        detail,
    )
    .await;
    check(
        "PATCH",
        "teams/t/issues/i",
        || {
            patch_teams_team_issues_id(
                "t",
                "i",
                &IssueRequest {
                    version: Some(1),
                    priority: Some("high".into()),
                    ..Default::default()
                },
            )
        },
        json!({"version":1,"priority":"high"}),
        // PATCH returns the issue itself. Unlike the detail response,
        // tasks and subIssues here are counts, not collections.
        r#"{"id":"i","version":2,"priority":"high","tasks":0,"subIssues":2,"openBlockers":["ABC-2"]}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/issues/i/work",
        || {
            post_teams_team_issues_id_work(
                "t",
                "i",
                &WorkOnIssueRequest {
                    workspace_id: Some("w".into()),
                    assignee: Some("human".into()),
                    ..Default::default()
                },
            )
        },
        json!({"workspaceId":"w","assignee":"human"}),
        r#"{"task":{"id":"a"},"mappedWorkspaceId":"w"}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/issues/i/tasks/a",
        || delete_teams_team_issues_id_tasks_task("t", "i", "a"),
        Value::Null,
        detail,
    )
    .await;
    check(
        "POST",
        "teams/t/issues/i/links",
        || {
            post_teams_team_issues_id_links(
                "t",
                "i",
                &IssueLinkRequest {
                    url: Some("https://example.org".into()),
                    ..Default::default()
                },
            )
        },
        json!({"url":"https://example.org"}),
        r#"{"links":[{"id":"l"}]}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/issues/i/links/l",
        || delete_teams_team_issues_id_links_link("t", "i", "l"),
        Value::Null,
        r#"{"links":[]}"#,
    )
    .await;
    check(
        "POST",
        "teams/t/issues/i/blockers",
        || {
            post_teams_team_issues_id_blockers(
                "t",
                "i",
                &IssueBlockerRequest {
                    blocker_id: Some("b".into()),
                    ..Default::default()
                },
            )
        },
        json!({"blockerId":"b"}),
        detail,
    )
    .await;
    check(
        "DELETE",
        "teams/t/issues/i/blockers/b",
        || delete_teams_team_issues_id_blockers_blocker("t", "i", "b"),
        Value::Null,
        detail,
    )
    .await;
    check(
        "GET",
        "teams/t/issues/i/history?cursor=last",
        || get_teams_team_issues_id_history("t", "i").query("cursor", "last"),
        Value::Null,
        r#"{"activities":[{"id":"a","action":"created"}],"nextCursor":"next"}"#,
    )
    .await;
    check(
        "DELETE",
        "teams/t/issues/i?version=2",
        || delete_teams_team_issues_id("t", "i").query("version", 2),
        Value::Null,
        "",
    )
    .await;
}
