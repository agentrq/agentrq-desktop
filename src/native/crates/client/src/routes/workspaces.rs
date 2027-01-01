// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspaces, agents, documents, skills and connected repositories.

use super::{NotificationSettings, Preset};
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

record!(GitLabConnection {
    host: String = "host",
    enabled: bool = "enabled",
    authorize_url: String = "authorizeUrl",
    username: String = "username",
    can_write: bool = "canWrite",
    write_authorize_url: String = "writeAuthorizeUrl",
});
record!(GitSyncRepositoriesItem {
    provider: String = "provider",
    repo: String = "repo",
});
record!(GitSync {
    enabled: bool = "enabled",
    provider: String = "provider",
    repo: String = "repo",
    branch: String = "branch",
    last_synced_at: String = "lastSyncedAt",
    last_commit: String = "lastCommit",
    last_url: String = "lastUrl",
    last_error: String = "lastError",
    repositories: Vec<GitSyncRepositoriesItem> = "repositories",
});
record!(GitHubConnectionInstallationsItem {
    installation_id: i64 = "installationId",
    account: String = "account",
    account_type: String = "accountType",
    created_at: String = "createdAt",
});
record!(GitHubConnection {
    enabled: bool = "enabled",
    install_url: String = "installUrl",
    installations: Vec<GitHubConnectionInstallationsItem> = "installations",
});

record!(WorkspaceAgentModels {
    config_id: String = "configId",
    current_model: String = "currentModel",
    can_set: bool = "canSet",
    models: Vec<AgentModel> = "models",
});
record!(WorkspaceAgentEffortEffortsItem {
    id: String = "id",
    name: String = "name",
    description: String = "description",
});
record!(WorkspaceAgentEffort {
    config_id: String = "configId",
    current_effort: String = "currentEffort",
    can_set: bool = "canSet",
    efforts: Vec<WorkspaceAgentEffortEffortsItem> = "efforts",
});
record!(WorkspaceForkOf {
    id: String = "id",
    name: String = "name",
});
record!(WorkspaceTeamTextsItem {
    team_id: String = "teamId",
    team_name: String = "teamName",
    team_workspace_id: String = "teamWorkspaceId",
    name: String = "name",
    mission: String = "mission",
    self_learning_loop_note: String = "selfLearningLoopNote",
    mission_in_use: bool = "missionInUse",
    self_learning_loop_note_in_use: bool = "selfLearningLoopNoteInUse",
});
record!(Workspace {
    id: String = "id",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    name: String = "name",
    description: String = "description",
    archived_at: String = "archivedAt",
    icon: String = "icon",
    notification_settings: NotificationSettings = "notificationSettings",
    agent_connected: bool = "agentConnected",
    agent_asking: bool = "agentAsking",
    no_answer_since: String = "noAnswerSince",
    no_answer_session_id: String = "noAnswerSessionId",
    no_answer_task_ids: Vec<String> = "noAnswerTaskIds",
    agent_supports_stop: bool = "agentSupportsStop",
    agent_ends_turns: bool = "agentEndsTurns",
    agent_models: WorkspaceAgentModels = "agentModels",
    agent_effort: WorkspaceAgentEffort = "agentEffort",
    mcp_url: String = "mcpUrl",
    mcp_token: String = "mcpToken",
    auto_allowed_tools: Vec<String> = "autoAllowedTools",
    allow_all_commands: bool = "allowAllCommands",
    clear_context_default: bool = "clearContextDefault",
    self_learning_loop_note: String = "selfLearningLoopNote",
    input_send_delay_seconds: i64 = "inputSendDelaySeconds",
    working_directory: String = "workingDirectory",
    slack: SlackConfig = "slack",
    fork_of_id: String = "forkOfId",
    fork_of: WorkspaceForkOf = "forkOf",
    fork_count: i64 = "forkCount",
    unfinished_tasks: i64 = "unfinishedTasks",
    team_texts: Vec<WorkspaceTeamTextsItem> = "teamTexts",
});
record!(AgentModels {
    config_id: String = "configId",
    current_model: String = "currentModel",
    can_set: bool = "canSet",
    models: Vec<AgentModel> = "models",
});
record!(AgentModel {
    id: String = "id",
    name: String = "name",
    description: String = "description",
    current: bool = "current",
    group: String = "group",
});
record!(AgentEffortEffortsItem {
    id: String = "id",
    name: String = "name",
    description: String = "description",
});
record!(AgentEffort {
    config_id: String = "configId",
    current_effort: String = "currentEffort",
    can_set: bool = "canSet",
    efforts: Vec<AgentEffortEffortsItem> = "efforts",
});
record!(SlackConfig {
    enabled: bool = "enabled",
    installed: bool = "installed",
    channel_id: String = "channelId",
    channel_name: String = "channelName",
    auto_created: bool = "autoCreated",
    client_id: String = "clientId",
    auth_url: String = "authUrl",
});

record!(Memory {
    id: String = "id",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    workspace_id: String = "workspaceId",
    name: String = "name",
    size_bytes: i64 = "sizeBytes",
    content: String = "content",
});

record!(PanoDoc {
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
});
record!(PanoDocTask {
    task_id: String = "taskId",
    workspace_id: String = "workspaceId",
    status: String = "status",
});
record!(PanoFile {
    id: String = "id",
    filename: String = "filename",
    mime_type: String = "mimeType",
    size: i64 = "size",
    url: String = "url",
    workspace_id: String = "workspaceId",
    created_at: String = "createdAt",
});
record!(PanoComment {
    id: String = "id",
    workspace_id: String = "workspaceId",
    body: String = "body",
    created_at: String = "createdAt",
});
record!(PanoUpload {
    filename: String = "filename",
    mime_type: String = "mimeType",
    data: String = "data",
});
record!(SavePanoDocRequest {
    version: i64 = "version",
    title: String = "title",
    markdown: String = "markdown",
    ttl_days: i64 = "ttlDays",
    color: String = "color",
    files: Vec<PanoUpload> = "files",
});
record!(PanoDocResponse {
    doc: PanoDoc = "doc",
});
record!(Skill {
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
});
record!(SkillFile {
    path: String = "path",
    size_bytes: i64 = "sizeBytes",
    updated_at: String = "updatedAt",
    content: String = "content",
    url: String = "url",
    version: i64 = "version",
});
record!(SkillImportReportImportedItem {
    name: String = "name",
    file_count: i64 = "fileCount",
    total_bytes: i64 = "totalBytes",
});
record!(SkillImportReportSkippedItem {
    name: String = "name",
    path: String = "path",
    reason: String = "reason",
});
record!(SkillImportReportCandidatesItem {
    name: String = "name",
    path: String = "path",
    size_bytes: i64 = "sizeBytes",
    reason: String = "reason",
});
record!(SkillImportReport {
    imported: Vec<SkillImportReportImportedItem> = "imported",
    skipped: Vec<SkillImportReportSkippedItem> = "skipped",
    candidates: Vec<SkillImportReportCandidatesItem> = "candidates",
    source_repo: String = "sourceRepo",
    source_ref: String = "sourceRef",
    source_commit: String = "sourceCommit",
});
record!(TerminalText {
    question_session_id: String = "questionSessionId",
    question: String = "question",
    screen_session_id: String = "screenSessionId",
    screen: String = "screen",
    screen_at: String = "screenAt",
});
record!(WorkspaceStatsSummary {
    tasks_completed: i64 = "tasksCompleted",
    tasks_scheduled: i64 = "tasksScheduled",
    messages: i64 = "messages",
    manual_approvals: i64 = "manualApprovals",
    auto_approvals: i64 = "autoApprovals",
    denies: i64 = "denies",
});
record!(WorkspaceStatsTimeseries {
    tasks_completed: Vec<DailyStat> = "tasksCompleted",
    messages: Vec<DailyStat> = "messages",
});
record!(WorkspaceStatsHeatmap {
    granularity: String = "granularity",
    range_start: i64 = "rangeStart",
    range_end: i64 = "rangeEnd",
    tasks_completed: Vec<HeatmapStat> = "tasksCompleted",
    messages: Vec<HeatmapStat> = "messages",
});
record!(WorkspaceStats {
    summary: WorkspaceStatsSummary = "summary",
    timeseries: WorkspaceStatsTimeseries = "timeseries",
    heatmap: WorkspaceStatsHeatmap = "heatmap",
});
record!(UserStatsSummary {
    tasks_completed: i64 = "tasksCompleted",
    tasks_scheduled: i64 = "tasksScheduled",
    messages: i64 = "messages",
    manual_approvals: i64 = "manualApprovals",
    auto_approvals: i64 = "autoApprovals",
    denies: i64 = "denies",
});
record!(UserStatsTimeseries {
    tasks_completed: Vec<DailyStat> = "tasksCompleted",
    messages: Vec<DailyStat> = "messages",
});
record!(UserStatsHeatmap {
    granularity: String = "granularity",
    range_start: i64 = "rangeStart",
    range_end: i64 = "rangeEnd",
    tasks_completed: Vec<HeatmapStat> = "tasksCompleted",
    messages: Vec<HeatmapStat> = "messages",
});
record!(UserStats {
    summary: UserStatsSummary = "summary",
    timeseries: UserStatsTimeseries = "timeseries",
    heatmap: UserStatsHeatmap = "heatmap",
    workspaces: Vec<WorkspaceStatsBreakdown> = "workspaces",
});
record!(TaskLatencyValue {
    seconds: i64 = "seconds",
    count: i64 = "count",
});
record!(TaskLatencySummaryStartToClose {
    seconds: i64 = "seconds",
    count: i64 = "count",
});
record!(TaskLatencySummary {
    closed: i64 = "closed",
    start_to_close: TaskLatencySummaryStartToClose = "startToClose",
    worked: TaskLatencyValue = "worked",
    blocked: TaskLatencyValue = "blocked",
    needs_input: TaskLatencyValue = "needsInput",
});
record!(TaskLatencyPointStartToClose {
    seconds: i64 = "seconds",
    count: i64 = "count",
});
record!(TaskLatencyPoint {
    period_start: i64 = "periodStart",
    closed: i64 = "closed",
    start_to_close: TaskLatencyPointStartToClose = "startToClose",
    worked: TaskLatencyValue = "worked",
    blocked: TaskLatencyValue = "blocked",
    needs_input: TaskLatencyValue = "needsInput",
});
record!(TaskLatencyStats {
    granularity: String = "granularity",
    aggregate: String = "aggregate",
    range_start: i64 = "rangeStart",
    range_end: i64 = "rangeEnd",
    points: Vec<TaskLatencyPoint> = "points",
    summary: TaskLatencySummary = "summary",
});
record!(WorkspaceStatsBreakdown {
    workspace_id: String = "workspaceId",
    name: String = "name",
    tasks_completed: i64 = "tasksCompleted",
    messages: i64 = "messages",
});
record!(DailyStat {
    date: String = "date",
    count: i64 = "count",
});
record!(HeatmapStat {
    bucket: String = "bucket",
    count: i64 = "count",
});
pub type TaskStatus = String;

record!(GetWorkspacesReply {
    workspaces: Vec<Workspace> = "workspaces",
});
record!(PostWorkspacesBody {
    workspace: Workspace = "workspace",
});
record!(PostWorkspacesReply {
    workspace: Workspace = "workspace",
});
record!(PostWorkspacesSupervisorReply {
    workspace: Workspace = "workspace",
});
record!(GetWorkspacesIdReply {
    workspace: Workspace = "workspace",
    updates_keep_omitted: bool = "updatesKeepOmitted",
});
record!(PatchWorkspacesIdBody {
    workspace: Workspace = "workspace",
});
record!(PatchWorkspacesIdReply {
    workspace: Workspace = "workspace",
});
record!(GetWorkspacesIdTokenReply {
    token: String = "token",
});
record!(PostWorkspacesIdArchiveReply {
    status: String = "status",
});
record!(PostWorkspacesIdForksBody {
    name: String = "name",
});
record!(PostWorkspacesIdForksReply {
    workspace: Workspace = "workspace",
});
record!(PostWorkspacesIdMergeBody {
    delete_folder: bool = "deleteFolder",
});
record!(PostWorkspacesIdMergeReply {
    parent_id: String = "parentId",
    moved_tasks: i64 = "movedTasks",
});
record!(PostWorkspacesIdUnarchiveReply {
    status: String = "status",
});
record!(PostWorkspacesIdResetIdBody {
    skip_uncopied_files: bool = "skipUncopiedFiles",
});
record!(PostWorkspacesIdResetIdReply { id: String = "id" });
record!(GetWorkspacesIdMemoriesReply {
    memories: Vec<Memory> = "memories",
});
record!(GetWorkspacesIdMemoriesNameReply {
    memory: Memory = "memory",
});

record!(PutWorkspacesIdGitSyncBody {
    provider: String = "provider",
    repo: String = "repo",
    branch: String = "branch",
});
record!(GetWorkspacesIdPresetsReply {
    presets: Vec<Preset> = "presets",
});
record!(PostWorkspacesIdPresetsBody {
    name: String = "name",
    body: String = "body",
});
record!(PostWorkspacesIdPresetsReply {
    preset: Preset = "preset",
});
record!(PutWorkspacesIdPresetsNameBody {
    name: String = "name",
    body: String = "body",
});
record!(PutWorkspacesIdPresetsNameReply {
    preset: Preset = "preset",
});
record!(GetWorkspacesIdSkillsReply {
    skills: Vec<Skill> = "skills",
    total: i64 = "total",
});
record!(GetWorkspacesIdSkillsNameReply {
    skill: Skill = "skill",
});
record!(PatchWorkspacesIdSkillsNameBody {
    enabled: bool = "enabled",
});
record!(PatchWorkspacesIdSkillsNameReply {
    skill: Skill = "skill",
});
record!(GetWorkspacesIdSkillsNameFilesPathReply {
    skill: Skill = "skill",
    file: SkillFile = "file",
});
record!(GetPanoReply {
    docs: Vec<PanoDoc> = "docs",
});
record!(PostPanoIdCommentsBody {
    body: String = "body",
});
record!(PostPanoIdCommentsReply {
    comment: PanoComment = "comment",
});
record!(PostPanoIdAttachmentsBody {
    files: Vec<PanoUpload> = "files",
});
record!(PostPanoIdAttachmentsReply {
    attachments: Vec<PanoFile> = "attachments",
});
record!(GetSkillsReply {
    skills: Vec<Skill> = "skills",
    total: i64 = "total",
});
record!(PostSkillsImportBody {
    url: String = "url",
    overwrite: bool = "overwrite",
    skills: Vec<String> = "skills",
    workspace_ids: Vec<String> = "workspaceIds",
});
record!(PostGitlabConnectionBody {
    code: String = "code",
    state: String = "state",
});
record!(PostGithubInstallationsBody {
    code: String = "code",
    state: String = "state",
});
record!(GetSkillsNameReply {
    skill: Skill = "skill",
});
record!(PatchSkillsNameBody {
    enabled: bool = "enabled",
});
record!(PatchSkillsNameReply {
    skill: Skill = "skill",
});
record!(GetSkillsNameFilesPathReply {
    skill: Skill = "skill",
    file: SkillFile = "file",
});
record!(PutWorkspacesIdSlackBody {
    channel_id: String = "channelId",
    channel_name: String = "channelName",
});
record!(PutWorkspacesIdSlackReply {
    status: String = "status",
});
record!(PostWorkspacesIdSlackBody {
    code: String = "code",
    state: String = "state",
});
record!(PostWorkspacesIdSlackReply {
    status: String = "status",
});
record!(PostWorkspacesIdAgentModelBody {
    model_id: String = "modelId",
    agent: String = "agent",
});
record!(PostWorkspacesIdAgentModelReply {
    requested: String = "requested",
});
record!(PostWorkspacesIdAgentModeBody {
    mode: String = "mode",
    agent: String = "agent",
});
record!(PostWorkspacesIdAgentModeReply {
    requested: String = "requested",
});
record!(PostWorkspacesIdAgentEffortBody {
    effort: String = "effort",
    agent: String = "agent",
});
record!(PostWorkspacesIdAgentEffortReply {
    requested: String = "requested",
});

/// GET /api/v1/workspaces — fetchWorkspaces
pub fn get_workspaces() -> Request<GetWorkspacesReply> {
    Request::new(Method::GET, "/api/v1/workspaces", &[])
}
/// POST /api/v1/workspaces — createWorkspace
pub fn post_workspaces(body: &PostWorkspacesBody) -> Request<PostWorkspacesReply> {
    Request::new(Method::POST, "/api/v1/workspaces", &[]).json(body)
}
/// POST /api/v1/workspaces/supervisor — ensureSupervisorWorkspace
pub fn post_workspaces_supervisor() -> Request<PostWorkspacesSupervisorReply> {
    Request::new(Method::POST, "/api/v1/workspaces/supervisor", &[])
}
/// GET /api/v1/workspaces/{id} — getWorkspace
pub fn get_workspaces_id(id: &str) -> Request<GetWorkspacesIdReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}", &[id])
}
/// PATCH /api/v1/workspaces/{id} — updateWorkspace
pub fn patch_workspaces_id(
    id: &str,
    body: &PatchWorkspacesIdBody,
) -> Request<PatchWorkspacesIdReply> {
    Request::new(Method::PATCH, "/api/v1/workspaces/{id}", &[id]).json(body)
}
/// DELETE /api/v1/workspaces/{id} — deleteWorkspace
pub fn delete_workspaces_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/workspaces/{id}", &[id])
}
/// GET /api/v1/workspaces/{id}/token — getWorkspaceToken
pub fn get_workspaces_id_token(id: &str) -> Request<GetWorkspacesIdTokenReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/token", &[id])
}
/// POST /api/v1/workspaces/{id}/archive — archiveWorkspace
pub fn post_workspaces_id_archive(id: &str) -> Request<PostWorkspacesIdArchiveReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/archive", &[id])
}
/// POST /api/v1/workspaces/{id}/forks — forkWorkspace
pub fn post_workspaces_id_forks(
    id: &str,
    body: &PostWorkspacesIdForksBody,
) -> Request<PostWorkspacesIdForksReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/forks", &[id]).json(body)
}
/// POST /api/v1/workspaces/{id}/merge — mergeFork
pub fn post_workspaces_id_merge(
    id: &str,
    body: &PostWorkspacesIdMergeBody,
) -> Request<PostWorkspacesIdMergeReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/merge", &[id]).json(body)
}
/// POST /api/v1/workspaces/{id}/unarchive — unarchiveWorkspace
pub fn post_workspaces_id_unarchive(id: &str) -> Request<PostWorkspacesIdUnarchiveReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/unarchive", &[id])
}
/// POST /api/v1/workspaces/{id}/reset-id — resetWorkspaceId
pub fn post_workspaces_id_reset_id(
    id: &str,
    body: &PostWorkspacesIdResetIdBody,
) -> Request<PostWorkspacesIdResetIdReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/reset-id", &[id]).json(body)
}
/// GET /api/v1/stats — fetchUserStats
pub fn get_stats() -> Request<UserStats> {
    Request::new(Method::GET, "/api/v1/stats", &[])
}
/// GET /api/v1/stats/latency — fetchUserTaskLatency
pub fn get_stats_latency() -> Request<TaskLatencyStats> {
    Request::new(Method::GET, "/api/v1/stats/latency", &[])
}
/// GET /api/v1/workspaces/{id}/terminal-text — getTerminalText
pub fn get_workspaces_id_terminal_text(id: &str) -> Request<TerminalText> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/terminal-text", &[id])
}
/// GET /api/v1/workspaces/{id}/stats — fetchWorkspaceStats
pub fn get_workspaces_id_stats(id: &str) -> Request<WorkspaceStats> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/stats", &[id])
}
/// GET /api/v1/workspaces/{id}/stats/latency — fetchWorkspaceTaskLatency
pub fn get_workspaces_id_stats_latency(id: &str) -> Request<TaskLatencyStats> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/stats/latency", &[id])
}
/// GET /api/v1/workspaces/{id}/memories — fetchWorkspaceMemories
pub fn get_workspaces_id_memories(id: &str) -> Request<GetWorkspacesIdMemoriesReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/memories", &[id])
}
/// GET /api/v1/workspaces/{id}/memories/{name} — getWorkspaceMemory
pub fn get_workspaces_id_memories_name(
    id: &str,
    name: &str,
) -> Request<GetWorkspacesIdMemoriesNameReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/memories/{name}",
        &[id, name],
    )
}

/// GET /api/v1/workspaces/{id}/git-sync — getGitSync
pub fn get_workspaces_id_git_sync(id: &str) -> Request<GitSync> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/git-sync", &[id])
}
/// PUT /api/v1/workspaces/{id}/git-sync — saveGitSync
pub fn put_workspaces_id_git_sync(id: &str, body: &PutWorkspacesIdGitSyncBody) -> Request<GitSync> {
    Request::new(Method::PUT, "/api/v1/workspaces/{id}/git-sync", &[id]).json(body)
}
/// DELETE /api/v1/workspaces/{id}/git-sync — deleteGitSync
pub fn delete_workspaces_id_git_sync(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/workspaces/{id}/git-sync", &[id])
}
/// GET /api/v1/workspaces/{id}/presets — listWorkspacePresets
pub fn get_workspaces_id_presets(id: &str) -> Request<GetWorkspacesIdPresetsReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/presets", &[id])
}
/// POST /api/v1/workspaces/{id}/presets — createWorkspacePreset
pub fn post_workspaces_id_presets(
    id: &str,
    body: &PostWorkspacesIdPresetsBody,
) -> Request<PostWorkspacesIdPresetsReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/presets", &[id]).json(body)
}
/// PUT /api/v1/workspaces/{id}/presets/{name} — updateWorkspacePreset
pub fn put_workspaces_id_presets_name(
    id: &str,
    name: &str,
    body: &PutWorkspacesIdPresetsNameBody,
) -> Request<PutWorkspacesIdPresetsNameReply> {
    Request::new(
        Method::PUT,
        "/api/v1/workspaces/{id}/presets/{name}",
        &[id, name],
    )
    .json(body)
}
/// DELETE /api/v1/workspaces/{id}/presets/{name} — deleteWorkspacePreset
pub fn delete_workspaces_id_presets_name(id: &str, name: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/workspaces/{id}/presets/{name}",
        &[id, name],
    )
}
/// GET /api/v1/workspaces/{id}/skills — searchWorkspaceSkills
pub fn get_workspaces_id_skills(id: &str) -> Request<GetWorkspacesIdSkillsReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/skills", &[id])
}
/// GET /api/v1/workspaces/{id}/skills/{name} — getWorkspaceSkill
pub fn get_workspaces_id_skills_name(
    id: &str,
    name: &str,
) -> Request<GetWorkspacesIdSkillsNameReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/skills/{name}",
        &[id, name],
    )
}
/// PATCH /api/v1/workspaces/{id}/skills/{name} — setWorkspaceSkillEnabled
pub fn patch_workspaces_id_skills_name(
    id: &str,
    name: &str,
    body: &PatchWorkspacesIdSkillsNameBody,
) -> Request<PatchWorkspacesIdSkillsNameReply> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/skills/{name}",
        &[id, name],
    )
    .json(body)
}
/// GET /api/v1/workspaces/{id}/skills/{name}/files/{path} — getWorkspaceSkillFile
pub fn get_workspaces_id_skills_name_files_path(
    id: &str,
    name: &str,
    path: &str,
) -> Request<GetWorkspacesIdSkillsNameFilesPathReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/skills/{name}/files/{path}",
        &[id, name, path],
    )
}
/// GET /api/v1/pano — listPanoDocs
pub fn get_pano() -> Request<GetPanoReply> {
    Request::new(Method::GET, "/api/v1/pano", &[])
}
/// POST /api/v1/pano — createPanoDoc
pub fn post_pano(body: &SavePanoDocRequest) -> Request<PanoDocResponse> {
    Request::new(Method::POST, "/api/v1/pano", &[]).json(body)
}
/// GET /api/v1/pano/{id} — getPanoDoc
pub fn get_pano_id(id: &str) -> Request<PanoDocResponse> {
    Request::new(Method::GET, "/api/v1/pano/{id}", &[id])
}
/// PUT /api/v1/pano/{id} — updatePanoDoc
pub fn put_pano_id(id: &str, body: &SavePanoDocRequest) -> Request<PanoDocResponse> {
    Request::new(Method::PUT, "/api/v1/pano/{id}", &[id]).json(body)
}
/// DELETE /api/v1/pano/{id} — deletePanoDoc
pub fn delete_pano_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/pano/{id}", &[id])
}
/// POST /api/v1/pano/{id}/comments — addPanoComment
pub fn post_pano_id_comments(
    id: &str,
    body: &PostPanoIdCommentsBody,
) -> Request<PostPanoIdCommentsReply> {
    Request::new(Method::POST, "/api/v1/pano/{id}/comments", &[id]).json(body)
}
/// POST /api/v1/pano/{id}/attachments — attachPanoFiles
pub fn post_pano_id_attachments(
    id: &str,
    body: &PostPanoIdAttachmentsBody,
) -> Request<PostPanoIdAttachmentsReply> {
    Request::new(Method::POST, "/api/v1/pano/{id}/attachments", &[id]).json(body)
}
/// GET /api/v1/skills — searchSkills
pub fn get_skills() -> Request<GetSkillsReply> {
    Request::new(Method::GET, "/api/v1/skills", &[])
}
/// POST /api/v1/skills/import — importSkills
pub fn post_skills_import(body: &PostSkillsImportBody) -> Request<SkillImportReport> {
    Request::new(Method::POST, "/api/v1/skills/import", &[]).json(body)
}
/// GET /api/v1/gitlab — getGitLabConnection
pub fn get_gitlab() -> Request<GitLabConnection> {
    Request::new(Method::GET, "/api/v1/gitlab", &[])
}
/// POST /api/v1/gitlab/connection — connectGitLab
pub fn post_gitlab_connection(body: &PostGitlabConnectionBody) -> Request<GitLabConnection> {
    Request::new(Method::POST, "/api/v1/gitlab/connection", &[]).json(body)
}
/// DELETE /api/v1/gitlab/connection — disconnectGitLab
pub fn delete_gitlab_connection() -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/gitlab/connection", &[])
}
/// GET /api/v1/github — getGitHubConnection
pub fn get_github() -> Request<GitHubConnection> {
    Request::new(Method::GET, "/api/v1/github", &[])
}
/// POST /api/v1/github/installations — connectGitHub
pub fn post_github_installations(body: &PostGithubInstallationsBody) -> Request<GitHubConnection> {
    Request::new(Method::POST, "/api/v1/github/installations", &[]).json(body)
}
/// DELETE /api/v1/github/installations/{id} — disconnectGitHub
pub fn delete_github_installations_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/github/installations/{id}", &[id])
}
/// GET /api/v1/skills/{name} — getSkill
pub fn get_skills_name(name: &str) -> Request<GetSkillsNameReply> {
    Request::new(Method::GET, "/api/v1/skills/{name}", &[name])
}
/// PATCH /api/v1/skills/{name} — setSkillEnabled
pub fn patch_skills_name(name: &str, body: &PatchSkillsNameBody) -> Request<PatchSkillsNameReply> {
    Request::new(Method::PATCH, "/api/v1/skills/{name}", &[name]).json(body)
}
/// DELETE /api/v1/skills/{name} — deleteSkill
pub fn delete_skills_name(name: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/skills/{name}", &[name])
}
/// GET /api/v1/skills/{name}/files/{path} — getSkillFile
pub fn get_skills_name_files_path(name: &str, path: &str) -> Request<GetSkillsNameFilesPathReply> {
    Request::new(
        Method::GET,
        "/api/v1/skills/{name}/files/{path}",
        &[name, path],
    )
}
/// PUT /api/v1/workspaces/{id}/slack — setWorkspaceSlackChannel
pub fn put_workspaces_id_slack(
    id: &str,
    body: &PutWorkspacesIdSlackBody,
) -> Request<PutWorkspacesIdSlackReply> {
    Request::new(Method::PUT, "/api/v1/workspaces/{id}/slack", &[id]).json(body)
}
/// POST /api/v1/workspaces/{id}/slack — connectSlack
pub fn post_workspaces_id_slack(
    id: &str,
    body: &PostWorkspacesIdSlackBody,
) -> Request<PostWorkspacesIdSlackReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/slack", &[id]).json(body)
}
/// DELETE /api/v1/workspaces/{id}/slack — removeWorkspaceSlackChannel
pub fn delete_workspaces_id_slack(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/workspaces/{id}/slack", &[id])
}
/// POST /api/v1/workspaces/{id}/agent/model — setAgentModel
pub fn post_workspaces_id_agent_model(
    id: &str,
    body: &PostWorkspacesIdAgentModelBody,
) -> Request<PostWorkspacesIdAgentModelReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/agent/model", &[id]).json(body)
}
/// POST /api/v1/workspaces/{id}/agent/mode — setAgentMode
pub fn post_workspaces_id_agent_mode(
    id: &str,
    body: &PostWorkspacesIdAgentModeBody,
) -> Request<PostWorkspacesIdAgentModeReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/agent/mode", &[id]).json(body)
}
/// POST /api/v1/workspaces/{id}/agent/effort — setAgentEffort
pub fn post_workspaces_id_agent_effort(
    id: &str,
    body: &PostWorkspacesIdAgentEffortBody,
) -> Request<PostWorkspacesIdAgentEffortReply> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/agent/effort", &[id]).json(body)
}

/// GET /api/v1/pano/{id}/files/{fileId}
pub fn get_pano_id_files_file_id(id: &str, file_id: &str) -> Request<Vec<u8>> {
    Request::new(
        Method::GET,
        "/api/v1/pano/{id}/files/{fileId}",
        &[id, file_id],
    )
    .binary()
}
