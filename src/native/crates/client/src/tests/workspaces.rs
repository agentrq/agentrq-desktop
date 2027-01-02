// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace actions must preserve their scope and surface refusals without replay.
use super::*;

action!(
    list,
    get_workspaces(),
    "GET",
    "workspaces",
    json!(null),
    json!({"workspaces":[{"id":"w","name":"Lab"}],"hasArchived":true})
);
action!(
    create,
    post_workspaces(&PostWorkspacesBody {
        workspace: Some(Workspace {
            name: Some("lab".into()),
            working_directory: Some("/srv/lab".into()),
            description: Some("QA".into()),
            ..Default::default()
        }),
        ..Default::default()
    }),
    "POST",
    "workspaces",
    json!({"workspace":{"name":"lab","workingDirectory":"/srv/lab","description":"QA"}}),
    json!({"workspace":{"id":"w"}})
);
action!(
    supervisor,
    post_workspaces_supervisor(),
    "POST",
    "workspaces/supervisor",
    json!(null),
    json!({"workspace":{"id":"s"}})
);
action!(
    read,
    get_workspaces_id("w"),
    "GET",
    "workspaces/w",
    json!(null),
    json!({"workspace":{"id":"w","name":"Lab"},"updatesKeepOmitted":true})
);
action!(
    update,
    patch_workspaces_id(
        "w",
        &PatchWorkspacesIdBody {
            workspace: Some(Workspace {
                name: Some("qa".into()),
                clear_context_default: Some(false),
                ..Default::default()
            }),
            ..Default::default()
        }
    ),
    "PATCH",
    "workspaces/w",
    json!({"workspace":{"name":"qa","clearContextDefault":false}}),
    json!({"workspace":{"id":"w","name":"qa"}})
);
action!(
    purge,
    delete_workspaces_id("w"),
    "DELETE",
    "workspaces/w",
    json!(null),
    json!(null)
);
action!(
    archive,
    post_workspaces_id_archive("w"),
    "POST",
    "workspaces/w/archive",
    json!(null),
    json!({"status":"archived"})
);
action!(
    fork,
    post_workspaces_id_forks(
        "w",
        &PostWorkspacesIdForksBody {
            name: Some("qa-fork001".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/forks",
    json!({"name":"qa-fork001"}),
    json!({"workspace":{"id":"f","forkOfId":"w"}})
);
action!(
    merge,
    post_workspaces_id_merge(
        "f",
        &PostWorkspacesIdMergeBody {
            delete_folder: Some(false),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/f/merge",
    json!({"deleteFolder":false}),
    json!({"parentId":"w","movedTasks":1})
);
action!(
    restore,
    post_workspaces_id_unarchive("w"),
    "POST",
    "workspaces/w/unarchive",
    json!(null),
    json!({"status":"ok"})
);
action!(
    reset_id,
    post_workspaces_id_reset_id(
        "w",
        &PostWorkspacesIdResetIdBody {
            skip_uncopied_files: Some(false),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/reset-id",
    json!({"skipUncopiedFiles":false}),
    json!({"id":"new"})
);
action!(
    reset_anyway,
    post_workspaces_id_reset_id(
        "w",
        &PostWorkspacesIdResetIdBody {
            skip_uncopied_files: Some(true),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/reset-id",
    json!({"skipUncopiedFiles":true}),
    json!({"id":"new"})
);
action!(
    terminal,
    get_workspaces_id_terminal_text("w"),
    "GET",
    "workspaces/w/terminal-text",
    json!(null),
    json!({"screen":"hello"})
);
action!(
    stats,
    get_workspaces_id_stats("w"),
    "GET",
    "workspaces/w/stats",
    json!(null),
    json!({"summary":{"tasksCompleted":3}})
);
action!(
    latency,
    get_workspaces_id_stats_latency("w").query("aggregate", "day"),
    "GET",
    "workspaces/w/stats/latency?aggregate=day",
    json!(null),
    json!({})
);
action!(
    memory_list,
    get_workspaces_id_memories("w"),
    "GET",
    "workspaces/w/memories",
    json!(null),
    json!({"memories":[{"name":"memory.md"}]})
);
action!(
    memory,
    get_workspaces_id_memories_name("w", "memory.md"),
    "GET",
    "workspaces/w/memories/memory.md",
    json!(null),
    json!({"memory":{"content":"index"}})
);
action!(
    git_state,
    get_workspaces_id_git_sync("w"),
    "GET",
    "workspaces/w/git-sync",
    json!(null),
    json!({"enabled":false})
);
action!(
    git_save,
    put_workspaces_id_git_sync(
        "w",
        &PutWorkspacesIdGitSyncBody {
            provider: Some("gitlab".into()),
            repo: Some("a/b/c".into()),
            branch: Some("qa".into()),
            ..Default::default()
        }
    ),
    "PUT",
    "workspaces/w/git-sync",
    json!({"provider":"gitlab","repo":"a/b/c","branch":"qa"}),
    json!({"enabled":true,"provider":"gitlab","repo":"a/b/c","branch":"qa"})
);
action!(
    git_stop,
    delete_workspaces_id_git_sync("w"),
    "DELETE",
    "workspaces/w/git-sync",
    json!(null),
    json!(null)
);
action!(
    skills,
    get_workspaces_id_skills("w"),
    "GET",
    "workspaces/w/skills",
    json!(null),
    json!({"skills":[{"name":"check","workspaceEnabled":false}]})
);
action!(
    skill,
    get_workspaces_id_skills_name("w", "check"),
    "GET",
    "workspaces/w/skills/check",
    json!(null),
    json!({"skill":{"name":"check","enabled":true}})
);
action!(
    enable_skill,
    patch_workspaces_id_skills_name(
        "w",
        "check",
        &PatchWorkspacesIdSkillsNameBody {
            enabled: Some(true),
            ..Default::default()
        }
    ),
    "PATCH",
    "workspaces/w/skills/check",
    json!({"enabled":true}),
    json!({"skill":{"name":"check","workspaceEnabled":true}})
);
action!(
    skill_file,
    get_workspaces_id_skills_name_files_path("w", "check", "docs/a b.md"),
    "GET",
    "workspaces/w/skills/check/files/docs/a%20b.md",
    json!(null),
    json!({"file":{"content":"guide"}})
);
action!(
    gitlab,
    get_gitlab(),
    "GET",
    "gitlab",
    json!(null),
    json!({"host":"git.example","enabled":true})
);
action!(
    connect_gitlab,
    post_gitlab_connection(&PostGitlabConnectionBody {
        code: Some("abc".into()),
        state: Some("sid".into()),
        ..Default::default()
    }),
    "POST",
    "gitlab/connection",
    json!({"code":"abc","state":"sid"}),
    json!({"username":"tester"})
);
action!(
    disconnect_gitlab,
    delete_gitlab_connection(),
    "DELETE",
    "gitlab/connection",
    json!(null),
    json!(null)
);
action!(
    github,
    get_github(),
    "GET",
    "github",
    json!(null),
    json!({"enabled":true,"installations":[{"installationId":5,"account":"tools"}]})
);
action!(
    connect_github,
    post_github_installations(&PostGithubInstallationsBody {
        code: Some("abc".into()),
        state: Some("sid".into()),
        ..Default::default()
    }),
    "POST",
    "github/installations",
    json!({"code":"abc","state":"sid"}),
    json!({"enabled":true})
);
action!(
    disconnect_github,
    delete_github_installations_id("5"),
    "DELETE",
    "github/installations/5",
    json!(null),
    json!(null)
);
action!(
    disable_for_all,
    patch_skills_name(
        "check",
        &PatchSkillsNameBody {
            enabled: Some(false),
            ..Default::default()
        }
    ),
    "PATCH",
    "skills/check",
    json!({"enabled":false}),
    json!({"skill":{"enabled":false}})
);
action!(
    delete_skill,
    delete_skills_name("check"),
    "DELETE",
    "skills/check",
    json!(null),
    json!(null)
);
action!(
    slack_channel,
    put_workspaces_id_slack(
        "w",
        &PutWorkspacesIdSlackBody {
            channel_name: Some("qa".into()),
            channel_id: Some("C123".into()),
            ..Default::default()
        }
    ),
    "PUT",
    "workspaces/w/slack",
    json!({"channelName":"qa","channelId":"C123"}),
    json!({"status":"ok"})
);
action!(
    slack_callback,
    post_workspaces_id_slack(
        "w",
        &PostWorkspacesIdSlackBody {
            code: Some("abc".into()),
            state: Some("sid".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/slack",
    json!({"code":"abc","state":"sid"}),
    json!({"status":"ok"})
);
action!(
    slack_disconnect,
    delete_workspaces_id_slack("w"),
    "DELETE",
    "workspaces/w/slack",
    json!(null),
    json!(null)
);
action!(
    agent_mode,
    post_workspaces_id_agent_mode(
        "w",
        &PostWorkspacesIdAgentModeBody {
            agent: Some("test".into()),
            mode: Some("plan".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/agent/mode",
    json!({"agent":"test","mode":"plan"}),
    json!({"requested":"ok"})
);
action!(
    agent_model,
    post_workspaces_id_agent_model(
        "w",
        &PostWorkspacesIdAgentModelBody {
            agent: Some("test".into()),
            model_id: Some("m".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/agent/model",
    json!({"agent":"test","modelId":"m"}),
    json!({"requested":"ok"})
);
action!(
    agent_effort,
    post_workspaces_id_agent_effort(
        "w",
        &PostWorkspacesIdAgentEffortBody {
            agent: Some("test".into()),
            effort: Some("high".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/agent/effort",
    json!({"agent":"test","effort":"high"}),
    json!({"requested":"ok"})
);
action!(
    shares,
    get_workspaces_id_shares("w"),
    "GET",
    "workspaces/w/shares",
    json!(null),
    json!({"shares":[]})
);
action!(
    peers,
    get_workspaces_id_teammate_memories("w"),
    "GET",
    "workspaces/w/teammate-memories",
    json!(null),
    json!({"teammates":[{"userId":"u","workspaceId":"p"}]})
);
action!(
    include_peer,
    put_workspaces_id_teammate_memories_user_id(
        "w",
        "u",
        &PutWorkspacesIdTeammateMemoriesUserIdBody {
            included: Some(true),
            ..Default::default()
        }
    ),
    "PUT",
    "workspaces/w/teammate-memories/u",
    json!({"included":true}),
    json!({"teammate":{"included":true}})
);
action!(
    peer_list,
    get_workspaces_id_teammate_memories_teammate_workspace_id_memories("w", "p"),
    "GET",
    "workspaces/w/teammate-memories/p/memories",
    json!(null),
    json!({"memories":[{"name":"memory.md"}]})
);
action!(
    peer_memory,
    get_workspaces_id_teammate_memories_teammate_workspace_id_memories_name("w", "p", "note.md"),
    "GET",
    "workspaces/w/teammate-memories/p/memories/note.md",
    json!(null),
    json!({"memory":{"name":"note.md","content":"shared"}})
);
action!(
    give_skill,
    post_workspaces_id_skills_name_give(
        "w",
        "check",
        &PostWorkspacesIdSkillsNameGiveBody {
            team_workspace_id: Some("tw".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/skills/check/give",
    json!({"teamWorkspaceId":"tw"}),
    json!({"skill":{"name":"check"}})
);
action!(
    sessions,
    get_workspaces_id_session("w"),
    "GET",
    "workspaces/w/session",
    json!(null),
    json!({"session":{"id":"s"},"sessions":[{"id":"s"}]})
);
action!(
    acp_models,
    get_workspaces_id_acp_models("w"),
    "GET",
    "workspaces/w/acp-models",
    json!(null),
    json!({"models":[{"id":"test"}]})
);
action!(
    sign_in,
    post_workspaces_id_agent_sign_in(
        "w",
        &StartAgentSignInRequest {
            machine_id: Some("m".into()),
            agent: Some("test".into()),
            way: Some("auth".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/agent/sign-in",
    json!({"machineId":"m","agent":"test","way":"auth"}),
    json!({"session":{"id":"s"}})
);

action!(
    share,
    put_workspaces_id_shares_team_id(
        "w",
        "t",
        &ShareWorkspaceRequest {
            version: Some(3),
            ..Default::default()
        }
    ),
    "PUT",
    "workspaces/w/shares/t",
    json!({"version":3}),
    json!({"workspaceId":"w","teamId":"t","version":4})
);
action!(
    change_shared_parts,
    put_workspaces_id_shares_team_id(
        "w",
        "t",
        &ShareWorkspaceRequest {
            version: Some(4),
            tasks: Some(false),
            memory: Some(true),
            auto_opt_in_skills: Some(false),
            team_mission: Some(true),
            team_self_learning_note: Some(false),
            ..Default::default()
        }
    ),
    "PUT",
    "workspaces/w/shares/t",
    json!({"version":4,"tasks":false,"memory":true,"autoOptInSkills":false,"teamMission":true,"teamSelfLearningNote":false}),
    json!({"teamId":"t","version":5,"tasks":false,"memory":true})
);
action!(
    unshare,
    delete_workspaces_id_shares_team_id("w", "t").query("version", 5),
    "DELETE",
    "workspaces/w/shares/t?version=5",
    json!(null),
    json!({"version":6})
);

#[tokio::test]
async fn merged_workspace_only_follows_a_different_nonempty_id() {
    let server = TestServer::start(|r| match r.target.rsplit('/').next().unwrap() {
        "old" | "w" => reply("200 OK", &[], r#"{"workspace":{"id":"w"}}"#),
        "empty" => reply("200 OK", &[], r#"{"workspace":{"id":""}}"#),
        "missing" => reply("200 OK", &[], "{}"),
        _ => reply("403 Forbidden", &[], "{}"),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    for id in ["w", "empty", "missing"] {
        read_workspace(&api, id).await.unwrap();
    }
    assert!(
        matches!(read_workspace(&api,"old").await, Err(Error::WorkspaceMerged(old,into)) if old=="old" && into=="w")
    );
    assert!(matches!(
        read_workspace(&api, "denied").await,
        Err(Error::Http(403, _))
    ));
    assert_eq!(server.requests().len(), 5);
}
