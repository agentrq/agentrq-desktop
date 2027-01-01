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
use serde::{Deserialize, Serialize};
use serde_json::Value;

record!(TeamOwner {
    user_id: String = "userId",
    name: String = "name",
    picture: String = "picture",
});
record!(TeammateMemory {
    user_id: String = "userId",
    name: String = "name",
    picture: String = "picture",
    workspace_id: String = "workspaceId",
    updated_at: String = "updatedAt",
    included: bool = "included",
});
record!(TeamWorkspace {
    id: String = "id",
    name: String = "name",
    shared_name: String = "sharedName",
    owner: TeamOwner = "owner",
    fork_of_id: String = "forkOfId",
    team_workspace_id: String = "teamWorkspaceId",
    tasks: bool = "tasks",
});
record!(TeamTask {
    id: String = "id",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    workspace_id: String = "workspaceId",
    created_by: String = "createdBy",
    assignee: String = "assignee",
    status: TaskStatus = "status",
    title: String = "title",
    body: String = "body",
    response: String = "response",
    reply_text: String = "replyText",
    attachments: Vec<Attachment> = "attachments",
    metadata: Value = "metadata",
    messages: Vec<Message> = "messages",
    tool_calls: Vec<ToolCall> = "toolCalls",
    tool_call_count: i64 = "toolCallCount",
    cron_schedule: String = "cronSchedule",
    missed_at: String = "missedAt",
    parent_id: String = "parentId",
    sort_order: f64 = "sortOrder",
    allow_all_commands: bool = "allowAllCommands",
    clear_context: bool = "clearContext",
    event_id: String = "eventId",
    workflow_id: String = "workflowId",
    completion_trigger_type: i64 = "completionTriggerType",
    created_by_workspace_id: String = "createdByWorkspaceId",
    created_by_user_id: String = "createdByUserId",
    agent: String = "agent",
    timing: TaskListTiming = "timing",
    agent_note: String = "agentNote",
    waiting_on: i64 = "waitingOn",
    chosen_agent: String = "chosenAgent",
    chosen_model: String = "chosenModel",
    chosen_effort: String = "chosenEffort",
    chosen_mode: String = "chosenMode",
    owner: TeamOwner = "owner",
    shared_name: String = "sharedName",
});
record!(TeamTaskDetailPlan {
    id: String = "id",
    content: String = "content",
    version: i64 = "version",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(TeamTaskDetail {
    task: Task = "task",
    state_transitions: Vec<TaskStateTransition> = "stateTransitions",
    timing: TaskTiming = "timing",
    workspace: TeamWorkspace = "workspace",
    owner: TeamOwner = "owner",
    plan: TeamTaskDetailPlan = "plan",
});
record!(TeamActivity {
    id: String = "id",
    action: String = "action",
    actor: TeamOwner = "actor",
    target_user: TeamOwner = "targetUser",
    target_email: String = "targetEmail",
    target_workspace_id: String = "targetWorkspaceId",
    details: Value = "details",
    created_at: String = "createdAt",
});
record!(TeamConflictResponseError {
    message: String = "message",
    code: i64 = "code",
});
record!(TeamConflictResponse {
    error: TeamConflictResponseError = "error",
    conflict: bool = "conflict",
    version: i64 = "version",
});
record!(TeamWorkspaceSkill {
    id: String = "id",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    name: String = "name",
    description: String = "description",
    source_type: String = "sourceType",
    source_repo: String = "sourceRepo",
    source_ref: String = "sourceRef",
    source_commit: String = "sourceCommit",
    source_path: String = "sourcePath",
    locally_modified: bool = "locallyModified",
    file_count: i64 = "fileCount",
    total_bytes: i64 = "totalBytes",
    enabled: bool = "enabled",
    workspace_ids: Vec<String> = "workspaceIds",
    workspace_enabled: bool = "workspaceEnabled",
    files: Vec<SkillFile> = "files",
    team_id: String = "teamId",
    team_workspace_id: String = "teamWorkspaceId",
    team_workspace_name: String = "teamWorkspaceName",
    on: bool = "on",
    clash: bool = "clash",
});
record!(TeamWorkspaceRef {
    id: String = "id",
    name: String = "name",
    team_id: String = "teamId",
    team_name: String = "teamName",
});
record!(TeamWorkspaceSkillResponse {
    skill: TeamWorkspaceSkill = "skill",
});
record!(TeamWorkspaceSkillFileResponse {
    skill: TeamWorkspaceSkill = "skill",
    file: SkillFile = "file",
});
record!(Team {
    id: String = "id",
    name: String = "name",
    version: i64 = "version",
    member_count: i64 = "memberCount",
    created_at: String = "createdAt",
});
record!(TeamNameRequest {
    name: String = "name",
    version: i64 = "version",
});
record!(TeamVersionRequest {
    version: i64 = "version",
});
record!(ShareWorkspaceRequest {
    version: i64 = "version",
    tasks: bool = "tasks",
    memory: bool = "memory",
    auto_opt_in_skills: bool = "autoOptInSkills",
    team_mission: bool = "teamMission",
    team_self_learning_note: bool = "teamSelfLearningNote",
});
record!(SetTeamWorkspaceRequest {
    version: i64 = "version",
    mission: String = "mission",
    self_learning_loop_note: String = "selfLearningLoopNote",
    from_workspace_id: String = "fromWorkspaceId",
});
record!(TeamWorkspaceDetail {
    id: String = "id",
    team_id: String = "teamId",
    name: String = "name",
    mission: String = "mission",
    self_learning_loop_note: String = "selfLearningLoopNote",
    updated_at: String = "updatedAt",
    version: i64 = "version",
});
record!(TeamMember {
    user_id: String = "userId",
    name: String = "name",
    email: String = "email",
    picture: String = "picture",
    joined_at: String = "joinedAt",
    you: bool = "you",
});
record!(TeamInvitationImported {
    id: String = "id",
    name: String = "name",
    email: String = "email",
    work: String = "work",
});
record!(TeamInvitation {
    id: String = "id",
    team_id: String = "teamId",
    team_name: String = "teamName",
    email: String = "email",
    invited_by: String = "invitedBy",
    invited_by_name: String = "invitedByName",
    created_at: String = "createdAt",
    expires_at: String = "expiresAt",
    imported: TeamInvitationImported = "imported",
});
record!(TeamImportedMember {
    id: String = "id",
    name: String = "name",
    email: String = "email",
    work: String = "work",
});
record!(CreateTeamInvitationRequest {
    email: String = "email",
    version: i64 = "version",
});
record!(CreateTeamInvitationResponse {
    invitation: TeamInvitation = "invitation",
    email_sent: bool = "emailSent",
    link: String = "link",
    version: i64 = "version",
});
record!(TeamInvitationTokenRequest {
    token: String = "token",
});
record!(TeamInvitationPreviewImported {
    id: String = "id",
    name: String = "name",
    email: String = "email",
    work: String = "work",
});
record!(TeamInvitationPreview {
    team_id: String = "teamId",
    team_name: String = "teamName",
    invited_by_name: String = "invitedByName",
    email: String = "email",
    email_matches: bool = "emailMatches",
    expires_at: String = "expiresAt",
    imported: TeamInvitationPreviewImported = "imported",
});
record!(PanoDocShare {
    team_id: String = "teamId",
    team_name: String = "teamName",
    doc_id: String = "docId",
    created_at: String = "createdAt",
    version: i64 = "version",
});
record!(TeamPanoDoc {
    id: String = "id",
    title: String = "title",
    excerpt: String = "excerpt",
    markdown: String = "markdown",
    created_by_workspace_id: String = "createdByWorkspaceId",
    updated_by_workspace_id: String = "updatedByWorkspaceId",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    ttl_days: i64 = "ttlDays",
    expires_at: String = "expiresAt",
    color: String = "color",
    checklist_done: i64 = "checklistDone",
    checklist_total: i64 = "checklistTotal",
    version: i64 = "version",
    files: Vec<PanoFile> = "files",
    attachments: Vec<PanoFile> = "attachments",
    comments: Vec<PanoComment> = "comments",
    tasks: Vec<PanoDocTask> = "tasks",
    owner_id: String = "ownerId",
    owner_name: String = "ownerName",
    owner_picture: String = "ownerPicture",
});
record!(WorkspaceShare {
    team_id: String = "teamId",
    team_name: String = "teamName",
    workspace_id: String = "workspaceId",
    tasks: bool = "tasks",
    memory: bool = "memory",
    auto_opt_in_skills: bool = "autoOptInSkills",
    team_mission: bool = "teamMission",
    team_self_learning_note: bool = "teamSelfLearningNote",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    version: i64 = "version",
});

record!(GetTeamsReply {
    teams: Vec<Team> = "teams",
});
record!(GetTeamsTeamIdMembersReply {
    members: Vec<TeamMember> = "members",
    version: i64 = "version",
});
record!(DeleteTeamsTeamIdMembersUserIdReply {
    version: i64 = "version",
});
record!(GetTeamsTeamIdInvitationsReply {
    invitations: Vec<TeamInvitation> = "invitations",
    imported: Vec<TeamImportedMember> = "imported",
    version: i64 = "version",
});
record!(DeleteTeamsTeamIdInvitationsInvitationIdReply {
    version: i64 = "version",
});
record!(GetTeamsTeamIdActivitiesReply {
    activities: Vec<TeamActivity> = "activities",
    version: i64 = "version",
});
record!(GetInvitationsReply {
    invitations: Vec<TeamInvitation> = "invitations",
});
record!(GetWorkspacesIdSharesReply {
    shares: Vec<WorkspaceShare> = "shares",
});
record!(DeleteWorkspacesIdSharesTeamIdReply {
    version: i64 = "version",
});
record!(GetPanoIdSharesReply {
    shares: Vec<PanoDocShare> = "shares",
});
record!(DeletePanoIdSharesTeamIdReply {
    version: i64 = "version",
});
record!(GetWorkspacesIdTeammateMemoriesReply {
    teammates: Vec<TeammateMemory> = "teammates",
});
record!(PutWorkspacesIdTeammateMemoriesUserIdBody {
    included: bool = "included",
});
record!(PutWorkspacesIdTeammateMemoriesUserIdReply {
    teammate: TeammateMemory = "teammate",
});
record!(GetWorkspacesIdTeammateMemoriesTeammateWorkspaceIdMemoriesReply {
    memories: Vec<Memory> = "memories",
});
record!(
    GetWorkspacesIdTeammateMemoriesTeammateWorkspaceIdMemoriesNameReply {
        memory: Memory = "memory",
    }
);
record!(GetTeamsTeamIdWorkspacesReply {
    workspaces: Vec<TeamWorkspace> = "workspaces",
});
record!(GetTeamsTeamIdTasksReply {
    tasks: Vec<TeamTask> = "tasks",
});
record!(PostTeamsTeamIdTasksTaskIdCloneBody {
    workspace_id: String = "workspaceId",
    assignee: String = "assignee",
});
record!(PostTeamsTeamIdTasksTaskIdCloneReply {
    task: Task = "task",
});
record!(GetTeamsTeamIdPanoReply {
    docs: Vec<TeamPanoDoc> = "docs",
});
record!(GetTeamsTeamIdPanoDocIdReply {
    doc: TeamPanoDoc = "doc",
});
record!(GetWorkspacesIdTeamSkillsReply {
    skills: Vec<TeamWorkspaceSkill> = "skills",
    team_workspaces: Vec<TeamWorkspaceRef> = "teamWorkspaces",
});
record!(PutWorkspacesIdTeamSkillsSkillIdBody { on: bool = "on" });
record!(PostWorkspacesIdSkillsNameGiveBody {
    team_workspace_id: String = "teamWorkspaceId",
});
record!(PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncBody {
    version: i64 = "version",
    provider: String = "provider",
    repo: String = "repo",
    branch: String = "branch",
});
record!(
    PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReplyRepositoriesItem {
        provider: String = "provider",
        repo: String = "repo",
    }
);
record!(PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReply {
    enabled: bool = "enabled",
    provider: String = "provider",
    repo: String = "repo",
    branch: String = "branch",
    last_synced_at: String = "lastSyncedAt",
    last_commit: String = "lastCommit",
    last_url: String = "lastUrl",
    last_error: String = "lastError",
    repositories: Vec<PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReplyRepositoriesItem> = "repositories",
    version: i64 = "version",
});
record!(DeleteTeamsTeamIdTeamWorkspacesTeamWorkspaceIdGitSyncReply {
    version: i64 = "version",
});
record!(GetTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsReply {
    skills: Vec<TeamWorkspaceSkill> = "skills",
});
record!(PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsBody {
    content: String = "content",
});
record!(PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportBody {
    url: String = "url",
    overwrite: bool = "overwrite",
    skills: Vec<String> = "skills",
});
record!(
    PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplySkippedItem {
        name: String = "name",
        path: String = "path",
        reason: String = "reason",
    }
);
record!(
    PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplyCandidatesItem {
        name: String = "name",
        path: String = "path",
        size_bytes: i64 = "sizeBytes",
        reason: String = "reason",
    }
);
record!(PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReply {
    imported: Vec<TeamWorkspaceSkill> = "imported",
    skipped: Vec<PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplySkippedItem> = "skipped",
    candidates: Vec<PostTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsImportReplyCandidatesItem> = "candidates",
    source_repo: String = "sourceRepo",
    source_ref: String = "sourceRef",
    source_commit: String = "sourceCommit",
});
record!(
    PutTeamsTeamIdTeamWorkspacesTeamWorkspaceIdSkillsSkillIdFilesPathBody {
        content: String = "content",
        version: i64 = "version",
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
