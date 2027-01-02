// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Teams, invitations, shared workspaces and documents.

use super::{
    Attachment, GitSync, Memory, Message, PanoComment, PanoDocTask, PanoFile, SkillFile, Task,
    TaskListTiming, TaskStateTransition, TaskStatus, TaskTiming, ToolCall, WorkspaceStats,
};
use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(TeamOwner {
    user_id: String,
    name: String,
    picture: String,
});
record!(TeammateMemory {
    user_id: String,
    name: String,
    picture: String,
    workspace_id: String,
    updated_at: String,
    included: bool,
});
record!(TeamWorkspace {
    id: String,
    name: String,
    shared_name: String,
    owner: TeamOwner,
    fork_of_id: String,
    team_workspace_id: String,
    tasks: bool,
});
record!(TeamTask {
    id: String,
    created_at: String,
    updated_at: String,
    workspace_id: String,
    created_by: String,
    assignee: String,
    status: TaskStatus,
    title: String,
    body: String,
    response: String,
    reply_text: String,
    attachments: Vec<Attachment>,
    metadata: Value,
    messages: Vec<Message>,
    tool_calls: Vec<ToolCall>,
    tool_call_count: i64,
    cron_schedule: String,
    missed_at: String,
    parent_id: String,
    sort_order: f64,
    allow_all_commands: bool,
    clear_context: bool,
    event_id: String,
    workflow_id: String,
    completion_trigger_type: i64,
    created_by_workspace_id: String,
    created_by_user_id: String,
    agent: String,
    agent_model: String,
    agent_effort: String,
    timing: TaskListTiming,
    agent_note: String,
    waiting_on: i64,
    chosen_agent: String,
    chosen_model: String,
    chosen_effort: String,
    chosen_mode: String,
    owner: TeamOwner,
    shared_name: String,
});
record!(TeamTaskDetailPlan {
    id: String,
    content: String,
    version: i64,
    created_at: String,
    updated_at: String,
});
record!(TeamTaskDetail {
    task: Task,
    state_transitions: Vec<TaskStateTransition>,
    timing: TaskTiming,
    workspace: TeamWorkspace,
    owner: TeamOwner,
    plan: TeamTaskDetailPlan,
});
record!(TeamActivity {
    id: String,
    action: String,
    actor: TeamOwner,
    target_user: TeamOwner,
    target_email: String,
    target_workspace_id: String,
    details: Value,
    created_at: String,
});
record!(TeamConflictResponseError {
    message: String,
    code: i64,
});
record!(TeamConflictResponse {
    error: TeamConflictResponseError,
    conflict: bool,
    version: i64,
});
record!(TeamWorkspaceSkill {
    id: String,
    created_at: String,
    updated_at: String,
    name: String,
    description: String,
    source_type: String,
    source_repo: String,
    source_ref: String,
    source_commit: String,
    source_path: String,
    locally_modified: bool,
    file_count: i64,
    total_bytes: i64,
    enabled: bool,
    workspace_ids: Vec<String>,
    workspace_enabled: bool,
    files: Vec<SkillFile>,
    team_id: String,
    team_workspace_id: String,
    team_workspace_name: String,
    on: bool,
    clash: bool,
});
record!(TeamWorkspaceRef {
    id: String,
    name: String,
    team_id: String,
    team_name: String,
});
record!(TeamWorkspaceSkillResponse {
    skill: TeamWorkspaceSkill,
});
record!(TeamWorkspaceSkillFileResponse {
    skill: TeamWorkspaceSkill,
    file: SkillFile,
});
record!(Team {
    id: String,
    name: String,
    version: i64,
    member_count: i64,
    created_at: String,
});
record!(TeamNameRequest {
    name: String,
    version: i64,
});
record!(TeamVersionRequest { version: i64 });
record!(ShareWorkspaceRequest {
    version: i64,
    tasks: bool,
    memory: bool,
    auto_opt_in_skills: bool,
    team_mission: bool,
    team_self_learning_note: bool,
});
record!(SetTeamWorkspaceRequest {
    version: i64,
    mission: String,
    self_learning_loop_note: String,
    from_workspace_id: String,
});
record!(TeamWorkspaceDetail {
    id: String,
    team_id: String,
    name: String,
    mission: String,
    self_learning_loop_note: String,
    updated_at: String,
    version: i64,
});
record!(TeamMember {
    user_id: String,
    name: String,
    email: String,
    picture: String,
    joined_at: String,
    you: bool,
});
record!(TeamInvitationImported {
    id: String,
    name: String,
    email: String,
    work: String,
});
record!(TeamInvitation {
    id: String,
    team_id: String,
    team_name: String,
    email: String,
    invited_by: String,
    invited_by_name: String,
    created_at: String,
    expires_at: String,
    imported: TeamInvitationImported,
});
record!(TeamImportedMember {
    id: String,
    name: String,
    email: String,
    work: String,
});
record!(CreateTeamInvitationRequest {
    email: String,
    version: i64,
});
record!(CreateTeamInvitationResponse {
    invitation: TeamInvitation,
    email_sent: bool,
    link: String,
    version: i64,
});
record!(TeamInvitationTokenRequest { token: String });
record!(TeamInvitationPreviewImported {
    id: String,
    name: String,
    email: String,
    work: String,
});
record!(TeamInvitationPreview {
    team_id: String,
    team_name: String,
    invited_by_name: String,
    email: String,
    email_matches: bool,
    expires_at: String,
    imported: TeamInvitationPreviewImported,
});
record!(PanoDocShare {
    team_id: String,
    team_name: String,
    doc_id: String,
    created_at: String,
    version: i64,
});
record!(TeamPanoDoc {
    id: String,
    title: String,
    excerpt: String,
    markdown: String,
    created_by_workspace_id: String,
    updated_by_workspace_id: String,
    created_at: String,
    updated_at: String,
    ttl_days: i64,
    expires_at: String,
    color: String,
    checklist_done: i64,
    checklist_total: i64,
    version: i64,
    files: Vec<PanoFile>,
    attachments: Vec<PanoFile>,
    comments: Vec<PanoComment>,
    tasks: Vec<PanoDocTask>,
    owner_id: String,
    owner_name: String,
    owner_picture: String,
});
record!(WorkspaceShare {
    team_id: String,
    team_name: String,
    workspace_id: String,
    tasks: bool,
    memory: bool,
    auto_opt_in_skills: bool,
    team_mission: bool,
    team_self_learning_note: bool,
    created_at: String,
    updated_at: String,
    version: i64,
});

record!(GetTeamsReply {
    teams: Vec<Team>,
});
record!(GetTeamsTeamIdMembersReply {
    members: Vec<TeamMember>,
    version: i64,
});
record!(DeleteTeamsTeamIdMembersUserIdReply { version: i64 });
record!(GetTeamsTeamIdInvitationsReply {
    invitations: Vec<TeamInvitation>,
    imported: Vec<TeamImportedMember>,
    version: i64,
});
record!(DeleteTeamsTeamIdInvitationsInvitationIdReply { version: i64 });
record!(GetTeamsTeamIdActivitiesReply {
    activities: Vec<TeamActivity>,
    version: i64,
});
record!(GetInvitationsReply {
    invitations: Vec<TeamInvitation>,
});
record!(GetWorkspacesIdSharesReply {
    shares: Vec<WorkspaceShare>,
});
record!(DeleteWorkspacesIdSharesTeamIdReply { version: i64 });
record!(GetPanoIdSharesReply {
    shares: Vec<PanoDocShare>,
});
record!(DeletePanoIdSharesTeamIdReply { version: i64 });
record!(GetWorkspacesIdTeammateMemoriesReply {
    teammates: Vec<TeammateMemory>,
});
record!(PutWorkspacesIdTeammateMemoriesUserIdBody { included: bool });
record!(PutWorkspacesIdTeammateMemoriesUserIdReply {
    teammate: TeammateMemory,
});
record!(GetWorkspacesIdTeammateMemoriesTeammateWorkspaceIdMemoriesReply {
    memories: Vec<Memory>,
});
record!(GetWorkspacesIdTeammateMemoriesTeammateWorkspaceIdMemoriesNameReply { memory: Memory });
record!(GetTeamsTeamIdWorkspacesReply {
    workspaces: Vec<TeamWorkspace>,
});
record!(GetTeamsTeamIdTasksReply {
    tasks: Vec<TeamTask>,
});
record!(PostTeamsTeamIdTasksTaskIdCloneBody {
    workspace_id: String,
    assignee: String,
});
record!(PostTeamsTeamIdTasksTaskIdCloneReply { task: Task });
record!(GetTeamsTeamIdPanoReply {
    docs: Vec<TeamPanoDoc>,
});
record!(GetTeamsTeamIdPanoDocIdReply { doc: TeamPanoDoc });
record!(GetWorkspacesIdTeamSkillsReply {
    skills: Vec<TeamWorkspaceSkill>,
    team_workspaces: Vec<TeamWorkspaceRef>,
});
record!(PutWorkspacesIdTeamSkillsSkillIdBody { on: bool });
record!(PostWorkspacesIdSkillsNameGiveBody {
    team_workspace_id: String,
});
record!(PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncBody {
    version: i64,
    provider: String,
    repo: String,
    branch: String,
});
record!(
    PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReplyRepositoriesItem {
        provider: String,
        repo: String,
    }
);
record!(PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReply {
    enabled: bool,
    provider: String,
    repo: String,
    branch: String,
    last_synced_at: String,
    last_commit: String,
    last_url: String,
    last_error: String,
    repositories: Vec<PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReplyRepositoriesItem>,
    version: i64,
});
record!(DeleteTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReply { version: i64 });
record!(GetTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsReply {
    skills: Vec<TeamWorkspaceSkill>,
});
record!(PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsBody { content: String });
record!(PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportBody {
    url: String,
    overwrite: bool,
    skills: Vec<String>,
});
record!(
    PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplySkippedItem {
        name: String,
        path: String,
        reason: String,
    }
);
record!(
    PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplyCandidatesItem {
        name: String,
        path: String,
        size_bytes: i64,
        reason: String,
    }
);
record!(PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReply {
    imported: Vec<TeamWorkspaceSkill>,
    skipped: Vec<PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplySkippedItem>,
    candidates: Vec<PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplyCandidatesItem>,
    source_repo: String,
    source_ref: String,
    source_commit: String,
});
record!(
    PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsSkillIdFilesPathBody {
        content: String,
        version: i64,
    }
);

/// GET /api/v1/teams — listTeams
pub fn get_teams() -> Request<GetTeamsReply> {
    Request::new(Method::GET, "/api/v1/teams", &[])
}
/// POST /api/v1/teams — createTeam
pub fn post_teams(body: &TeamNameRequest) -> Request<Team> {
    Request::new(Method::POST, "/api/v1/teams", &[]).json(body)
}
/// GET /api/v1/teams/{teamId} — getTeam
pub fn get_teams_team_id(team_id: &str) -> Request<Team> {
    Request::new(Method::GET, "/api/v1/teams/{teamId}", &[team_id])
}
/// PATCH /api/v1/teams/{teamId} — renameTeam
pub fn patch_teams_team_id(team_id: &str, body: &TeamNameRequest) -> Request<Team> {
    Request::new(Method::PATCH, "/api/v1/teams/{teamId}", &[team_id]).json(body)
}
/// DELETE /api/v1/teams/{teamId} — deleteTeam
pub fn delete_teams_team_id(team_id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/teams/{teamId}", &[team_id])
}
/// GET /api/v1/teams/{teamId}/members — listTeamMembers
pub fn get_teams_team_id_members(team_id: &str) -> Request<GetTeamsTeamIdMembersReply> {
    Request::new(Method::GET, "/api/v1/teams/{teamId}/members", &[team_id])
}
/// DELETE /api/v1/teams/{teamId}/members/{userId} — removeTeamMember
pub fn delete_teams_team_id_members_user_id(
    team_id: &str,
    user_id: &str,
) -> Request<DeleteTeamsTeamIdMembersUserIdReply> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{teamId}/members/{userId}",
        &[team_id, user_id],
    )
}
/// POST /api/v1/teams/{teamId}/leave — leaveTeam
pub fn post_teams_team_id_leave(team_id: &str, body: &TeamVersionRequest) -> Request<()> {
    Request::new(Method::POST, "/api/v1/teams/{teamId}/leave", &[team_id]).json(body)
}
/// GET /api/v1/teams/{teamId}/invitations — listTeamInvitations
pub fn get_teams_team_id_invitations(team_id: &str) -> Request<GetTeamsTeamIdInvitationsReply> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/invitations",
        &[team_id],
    )
}
/// POST /api/v1/teams/{teamId}/invitations — createTeamInvitation
pub fn post_teams_team_id_invitations(
    team_id: &str,
    body: &CreateTeamInvitationRequest,
) -> Request<CreateTeamInvitationResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{teamId}/invitations",
        &[team_id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{teamId}/invitations/{invitationId} — revokeTeamInvitation
pub fn delete_teams_team_id_invitations_invitation_id(
    team_id: &str,
    invitation_id: &str,
) -> Request<DeleteTeamsTeamIdInvitationsInvitationIdReply> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{teamId}/invitations/{invitationId}",
        &[team_id, invitation_id],
    )
}
/// GET /api/v1/teams/{teamId}/activities — fetchTeamActivities
pub fn get_teams_team_id_activities(team_id: &str) -> Request<GetTeamsTeamIdActivitiesReply> {
    Request::new(Method::GET, "/api/v1/teams/{teamId}/activities", &[team_id])
}
/// GET /api/v1/invitations — listMyInvitations
pub fn get_invitations() -> Request<GetInvitationsReply> {
    Request::new(Method::GET, "/api/v1/invitations", &[])
}
/// POST /api/v1/invitations/preview — previewInvitation
pub fn post_invitations_preview(
    body: &TeamInvitationTokenRequest,
) -> Request<TeamInvitationPreview> {
    Request::new(Method::POST, "/api/v1/invitations/preview", &[]).json(body)
}
/// POST /api/v1/invitations/accept — acceptInvitation
pub fn post_invitations_accept(body: &TeamInvitationTokenRequest) -> Request<Team> {
    Request::new(Method::POST, "/api/v1/invitations/accept", &[]).json(body)
}
/// POST /api/v1/invitations/{invitationId}/accept — acceptInvitationById
pub fn post_invitations_invitation_id_accept(invitation_id: &str) -> Request<Team> {
    Request::new(
        Method::POST,
        "/api/v1/invitations/{invitationId}/accept",
        &[invitation_id],
    )
}
/// POST /api/v1/invitations/{invitationId}/decline — declineInvitation
pub fn post_invitations_invitation_id_decline(invitation_id: &str) -> Request<()> {
    Request::new(
        Method::POST,
        "/api/v1/invitations/{invitationId}/decline",
        &[invitation_id],
    )
}
/// GET /api/v1/workspaces/{id}/shares — listWorkspaceShares
pub fn get_workspaces_id_shares(id: &str) -> Request<GetWorkspacesIdSharesReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/shares", &[id])
}
/// PUT /api/v1/workspaces/{id}/shares/{teamId} — shareWorkspace
pub fn put_workspaces_id_shares_team_id(
    id: &str,
    team_id: &str,
    body: &ShareWorkspaceRequest,
) -> Request<WorkspaceShare> {
    Request::new(
        Method::PUT,
        "/api/v1/workspaces/{id}/shares/{teamId}",
        &[id, team_id],
    )
    .json(body)
}
/// DELETE /api/v1/workspaces/{id}/shares/{teamId} — unshareWorkspace
pub fn delete_workspaces_id_shares_team_id(
    id: &str,
    team_id: &str,
) -> Request<DeleteWorkspacesIdSharesTeamIdReply> {
    Request::new(
        Method::DELETE,
        "/api/v1/workspaces/{id}/shares/{teamId}",
        &[id, team_id],
    )
}
/// GET /api/v1/pano/{id}/shares — listPanoShares
pub fn get_pano_id_shares(id: &str) -> Request<GetPanoIdSharesReply> {
    Request::new(Method::GET, "/api/v1/pano/{id}/shares", &[id])
}
/// PUT /api/v1/pano/{id}/shares/{teamId} — sharePanoDoc
pub fn put_pano_id_shares_team_id(
    id: &str,
    team_id: &str,
    body: &TeamVersionRequest,
) -> Request<PanoDocShare> {
    Request::new(
        Method::PUT,
        "/api/v1/pano/{id}/shares/{teamId}",
        &[id, team_id],
    )
    .json(body)
}
/// DELETE /api/v1/pano/{id}/shares/{teamId} — unsharePanoDoc
pub fn delete_pano_id_shares_team_id(
    id: &str,
    team_id: &str,
) -> Request<DeletePanoIdSharesTeamIdReply> {
    Request::new(
        Method::DELETE,
        "/api/v1/pano/{id}/shares/{teamId}",
        &[id, team_id],
    )
}
/// GET /api/v1/workspaces/{id}/teammate-memories — listTeammateMemories
pub fn get_workspaces_id_teammate_memories(
    id: &str,
) -> Request<GetWorkspacesIdTeammateMemoriesReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/teammate-memories",
        &[id],
    )
}
/// PUT /api/v1/workspaces/{id}/teammate-memories/{userId} — setTeammateMemory
pub fn put_workspaces_id_teammate_memories_user_id(
    id: &str,
    user_id: &str,
    body: &PutWorkspacesIdTeammateMemoriesUserIdBody,
) -> Request<PutWorkspacesIdTeammateMemoriesUserIdReply> {
    Request::new(
        Method::PUT,
        "/api/v1/workspaces/{id}/teammate-memories/{userId}",
        &[id, user_id],
    )
    .json(body)
}
/// GET /api/v1/workspaces/{id}/teammate-memories/{teammateWorkspaceId}/memories — listTeammateMemoryNames
pub fn get_workspaces_id_teammate_memories_teammate_workspace_id_memories(
    id: &str,
    teammate_workspace_id: &str,
) -> Request<GetWorkspacesIdTeammateMemoriesTeammateWorkspaceIdMemoriesReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/teammate-memories/{teammateWorkspaceId}/memories",
        &[id, teammate_workspace_id],
    )
}
/// GET /api/v1/workspaces/{id}/teammate-memories/{teammateWorkspaceId}/memories/{name} — getTeammateMemory
pub fn get_workspaces_id_teammate_memories_teammate_workspace_id_memories_name(
    id: &str,
    teammate_workspace_id: &str,
    name: &str,
) -> Request<GetWorkspacesIdTeammateMemoriesTeammateWorkspaceIdMemoriesNameReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/teammate-memories/{teammateWorkspaceId}/memories/{name}",
        &[id, teammate_workspace_id, name],
    )
}
/// GET /api/v1/teams/{teamId}/workspaces — fetchTeamWorkspaces
pub fn get_teams_team_id_workspaces(team_id: &str) -> Request<GetTeamsTeamIdWorkspacesReply> {
    Request::new(Method::GET, "/api/v1/teams/{teamId}/workspaces", &[team_id])
}
/// GET /api/v1/teams/{teamId}/tasks — fetchTeamTasks
pub fn get_teams_team_id_tasks(team_id: &str) -> Request<GetTeamsTeamIdTasksReply> {
    Request::new(Method::GET, "/api/v1/teams/{teamId}/tasks", &[team_id])
}
/// GET /api/v1/teams/{teamId}/analytics — fetchTeamStats
pub fn get_teams_team_id_analytics(team_id: &str) -> Request<WorkspaceStats> {
    Request::new(Method::GET, "/api/v1/teams/{teamId}/analytics", &[team_id])
}
/// GET /api/v1/teams/{teamId}/tasks/{taskId} — getTeamTask
pub fn get_teams_team_id_tasks_task_id(team_id: &str, task_id: &str) -> Request<TeamTaskDetail> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/tasks/{taskId}",
        &[team_id, task_id],
    )
}
/// GET /api/v1/teams/{teamId}/tasks/{taskId}/attachments/{attachmentId}
pub fn get_teams_team_id_tasks_task_id_attachments_attachment_id(
    team_id: &str,
    task_id: &str,
    attachment_id: &str,
) -> Request<Vec<u8>> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/tasks/{taskId}/attachments/{attachmentId}",
        &[team_id, task_id, attachment_id],
    )
    .binary()
}
/// POST /api/v1/teams/{teamId}/tasks/{taskId}/clone — cloneTeamTask
pub fn post_teams_team_id_tasks_task_id_clone(
    team_id: &str,
    task_id: &str,
    body: &PostTeamsTeamIdTasksTaskIdCloneBody,
) -> Request<PostTeamsTeamIdTasksTaskIdCloneReply> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{teamId}/tasks/{taskId}/clone",
        &[team_id, task_id],
    )
    .json(body)
}
/// GET /api/v1/teams/{teamId}/pano — listTeamPanoDocs
pub fn get_teams_team_id_pano(team_id: &str) -> Request<GetTeamsTeamIdPanoReply> {
    Request::new(Method::GET, "/api/v1/teams/{teamId}/pano", &[team_id])
}
/// GET /api/v1/teams/{teamId}/pano/{docId} — getTeamPanoDoc
pub fn get_teams_team_id_pano_doc_id(
    team_id: &str,
    doc_id: &str,
) -> Request<GetTeamsTeamIdPanoDocIdReply> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/pano/{docId}",
        &[team_id, doc_id],
    )
}
/// GET /api/v1/teams/{teamId}/pano/{docId}/files/{fileId}
pub fn get_teams_team_id_pano_doc_id_files_file_id(
    team_id: &str,
    doc_id: &str,
    file_id: &str,
) -> Request<Vec<u8>> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/pano/{docId}/files/{fileId}",
        &[team_id, doc_id, file_id],
    )
    .binary()
}
/// GET /api/v1/workspaces/{id}/team-skills — listWorkspaceTeamSkills
pub fn get_workspaces_id_team_skills(id: &str) -> Request<GetWorkspacesIdTeamSkillsReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/team-skills", &[id])
}
/// PUT /api/v1/workspaces/{id}/team-skills/{skillId} — setWorkspaceTeamSkill
pub fn put_workspaces_id_team_skills_skill_id(
    id: &str,
    skill_id: &str,
    body: &PutWorkspacesIdTeamSkillsSkillIdBody,
) -> Request<TeamWorkspaceSkillResponse> {
    Request::new(
        Method::PUT,
        "/api/v1/workspaces/{id}/team-skills/{skillId}",
        &[id, skill_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/skills/{name}/give — giveSkillToTeam
pub fn post_workspaces_id_skills_name_give(
    id: &str,
    name: &str,
    body: &PostWorkspacesIdSkillsNameGiveBody,
) -> Request<TeamWorkspaceSkillResponse> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/skills/{name}/give",
        &[id, name],
    )
    .json(body)
}
/// GET /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId} — getTeamWorkspace
pub fn get_teams_team_id_team_workspaces_team_workspace_id(
    team_id: &str,
    team_workspace_id: &str,
) -> Request<TeamWorkspaceDetail> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}",
        &[team_id, team_workspace_id],
    )
}
/// PUT /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId} — setTeamWorkspace
pub fn put_teams_team_id_team_workspaces_team_workspace_id(
    team_id: &str,
    team_workspace_id: &str,
    body: &SetTeamWorkspaceRequest,
) -> Request<TeamWorkspaceDetail> {
    Request::new(
        Method::PUT,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}",
        &[team_id, team_workspace_id],
    )
    .json(body)
}
/// GET /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/git-sync — getTeamGitSync
pub fn get_teams_team_id_team_workspaces_team_workspace_id_git_sync(
    team_id: &str,
    team_workspace_id: &str,
) -> Request<GitSync> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/git-sync",
        &[team_id, team_workspace_id],
    )
}
/// PUT /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/git-sync — saveTeamGitSync
pub fn put_teams_team_id_team_workspaces_team_workspace_id_git_sync(
    team_id: &str,
    team_workspace_id: &str,
    body: &PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncBody,
) -> Request<PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReply> {
    Request::new(
        Method::PUT,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/git-sync",
        &[team_id, team_workspace_id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/git-sync — deleteTeamGitSync
pub fn delete_teams_team_id_team_workspaces_team_workspace_id_git_sync(
    team_id: &str,
    team_workspace_id: &str,
) -> Request<DeleteTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReply> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/git-sync",
        &[team_id, team_workspace_id],
    )
}
/// GET /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills — listTeamWorkspaceSkills
pub fn get_teams_team_id_team_workspaces_team_workspace_id_skills(
    team_id: &str,
    team_workspace_id: &str,
) -> Request<GetTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsReply> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills",
        &[team_id, team_workspace_id],
    )
}
/// POST /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills — createTeamWorkspaceSkill
pub fn post_teams_team_id_team_workspaces_team_workspace_id_skills(
    team_id: &str,
    team_workspace_id: &str,
    body: &PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsBody,
) -> Request<TeamWorkspaceSkillFileResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills",
        &[team_id, team_workspace_id],
    )
    .json(body)
}
/// POST /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/import — importTeamWorkspaceSkills
pub fn post_teams_team_id_team_workspaces_team_workspace_id_skills_import(
    team_id: &str,
    team_workspace_id: &str,
    body: &PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportBody,
) -> Request<PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReply> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/import",
        &[team_id, team_workspace_id],
    )
    .json(body)
}
/// GET /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId} — getTeamWorkspaceSkill
pub fn get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id(
    team_id: &str,
    team_workspace_id: &str,
    skill_id: &str,
) -> Request<TeamWorkspaceSkillResponse> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}",
        &[team_id, team_workspace_id, skill_id],
    )
}
/// DELETE /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId} — deleteTeamWorkspaceSkill
pub fn delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id(
    team_id: &str,
    team_workspace_id: &str,
    skill_id: &str,
) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}",
        &[team_id, team_workspace_id, skill_id],
    )
}
/// GET /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}/files/{path} — getTeamWorkspaceSkillFile
pub fn get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
    team_id: &str,
    team_workspace_id: &str,
    skill_id: &str,
    path: &str,
) -> Request<TeamWorkspaceSkillFileResponse> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}/files/{path}",
        &[team_id, team_workspace_id, skill_id, path],
    )
}
/// PUT /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}/files/{path} — saveTeamWorkspaceSkillFile
pub fn put_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
    team_id: &str,
    team_workspace_id: &str,
    skill_id: &str,
    path: &str,
    body: &PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsSkillIdFilesPathBody,
) -> Request<TeamWorkspaceSkillFileResponse> {
    Request::new(
        Method::PUT,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}/files/{path}",
        &[team_id, team_workspace_id, skill_id, path],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}/files/{path} — deleteTeamWorkspaceSkillFile
pub fn delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
    team_id: &str,
    team_workspace_id: &str,
    skill_id: &str,
    path: &str,
) -> Request<TeamWorkspaceSkillResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{teamId}/team-workspaces/{teamWorkspaceId}/skills/{skillId}/files/{path}",
        &[team_id, team_workspace_id, skill_id, path],
    )
}
