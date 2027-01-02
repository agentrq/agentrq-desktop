// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspaces, agents, documents, skills and connected repositories.

use super::{NotificationSettings, Preset};
use crate::api::Request;
use http::Method;

record!(GitLabConnection {
    host: String,
    enabled: bool,
    authorize_url: String,
    username: String,
    can_write: bool,
    write_authorize_url: String,
});
record!(GitSyncRepositoriesItem {
    provider: String,
    repo: String,
});
record!(GitSync {
    enabled: bool,
    provider: String,
    repo: String,
    branch: String,
    last_synced_at: String,
    last_commit: String,
    last_url: String,
    last_error: String,
    repositories: Vec<GitSyncRepositoriesItem>,
});
record!(GitHubConnectionInstallationsItem {
    installation_id: i64,
    account: String,
    account_type: String,
    created_at: String,
});
record!(GitHubConnection {
    enabled: bool,
    install_url: String,
    installations: Vec<GitHubConnectionInstallationsItem>,
});

record!(WorkspaceAgentModels {
    config_id: String,
    current_model: String,
    can_set: bool,
    models: Vec<AgentModel>,
});
record!(WorkspaceAgentEffortEffortsItem {
    id: String,
    name: String,
    description: String,
});
record!(WorkspaceAgentEffort {
    config_id: String,
    current_effort: String,
    can_set: bool,
    efforts: Vec<WorkspaceAgentEffortEffortsItem>,
});
record!(WorkspaceForkOf {
    id: String,
    name: String,
});
record!(WorkspaceTeamTextsItem {
    team_id: String,
    team_name: String,
    team_workspace_id: String,
    name: String,
    mission: String,
    self_learning_loop_note: String,
    mission_in_use: bool,
    self_learning_loop_note_in_use: bool,
});
record!(Workspace {
    id: String,
    created_at: String,
    updated_at: String,
    name: String,
    description: String,
    archived_at: String,
    icon: String,
    notification_settings: NotificationSettings,
    agent_connected: bool,
    agent_asking: bool,
    no_answer_since: String,
    no_answer_session_id: String,
    no_answer_task_ids: Vec<String>,
    agent_supports_stop: bool,
    agent_ends_turns: bool,
    agent_models: WorkspaceAgentModels,
    agent_effort: WorkspaceAgentEffort,
    mcp_url: String,
    mcp_token: String,
    auto_allowed_tools: Vec<String>,
    allow_all_commands: bool,
    clear_context_default: bool,
    self_learning_loop_note: String,
    input_send_delay_seconds: i64,
    working_directory: String,
    slack: SlackConfig,
    fork_of_id: String,
    fork_of: WorkspaceForkOf,
    fork_count: i64,
    unfinished_tasks: i64,
    team_texts: Vec<WorkspaceTeamTextsItem>,
});
record!(AgentModels {
    config_id: String,
    current_model: String,
    can_set: bool,
    models: Vec<AgentModel>,
});
record!(AgentModel {
    id: String,
    name: String,
    description: String,
    current: bool,
    group: String,
});
record!(AgentEffortEffortsItem {
    id: String,
    name: String,
    description: String,
});
record!(AgentEffort {
    config_id: String,
    current_effort: String,
    can_set: bool,
    efforts: Vec<AgentEffortEffortsItem>,
});
record!(SlackConfig {
    enabled: bool,
    installed: bool,
    channel_id: String,
    channel_name: String,
    auto_created: bool,
    client_id: String,
    auth_url: String,
});

record!(Memory {
    id: String,
    created_at: String,
    updated_at: String,
    workspace_id: String,
    name: String,
    size_bytes: i64,
    content: String,
});

record!(PanoDoc {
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
});
record!(PanoDocTask {
    task_id: String,
    workspace_id: String,
    status: String,
});
record!(PanoFile {
    id: String,
    filename: String,
    mime_type: String,
    size: i64,
    url: String,
    workspace_id: String,
    created_at: String,
});
record!(PanoComment {
    id: String,
    workspace_id: String,
    body: String,
    created_at: String,
});
record!(PanoUpload {
    filename: String,
    mime_type: String,
    data: String,
});
record!(SavePanoDocRequest {
    version: i64,
    title: String,
    markdown: String,
    ttl_days: i64,
    color: String,
    files: Vec<PanoUpload>,
});
record!(PanoDocResponse { doc: PanoDoc });
record!(Skill {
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
});
record!(SkillFile {
    path: String,
    size_bytes: i64,
    updated_at: String,
    content: String,
    url: String,
    version: i64,
});
record!(SkillImportReportImportedItem {
    name: String,
    file_count: i64,
    total_bytes: i64,
});
record!(SkillImportReportSkippedItem {
    name: String,
    path: String,
    reason: String,
});
record!(SkillImportReportCandidatesItem {
    name: String,
    path: String,
    size_bytes: i64,
    reason: String,
});
record!(SkillImportReport {
    imported: Vec<SkillImportReportImportedItem>,
    skipped: Vec<SkillImportReportSkippedItem>,
    candidates: Vec<SkillImportReportCandidatesItem>,
    source_repo: String,
    source_ref: String,
    source_commit: String,
});
record!(TerminalText {
    question_session_id: String,
    question: String,
    screen_session_id: String,
    screen: String,
    screen_at: String,
});
record!(WorkspaceStatsSummary {
    tasks_completed: i64,
    tasks_scheduled: i64,
    messages: i64,
    manual_approvals: i64,
    auto_approvals: i64,
    denies: i64,
});
record!(WorkspaceStatsTimeseries {
    tasks_completed: Vec<DailyStat>,
    messages: Vec<DailyStat>,
});
record!(WorkspaceStatsHeatmap {
    granularity: String,
    range_start: i64,
    range_end: i64,
    tasks_completed: Vec<HeatmapStat>,
    messages: Vec<HeatmapStat>,
});
record!(WorkspaceStats {
    summary: WorkspaceStatsSummary,
    timeseries: WorkspaceStatsTimeseries,
    heatmap: WorkspaceStatsHeatmap,
});
record!(UserStatsSummary {
    tasks_completed: i64,
    tasks_scheduled: i64,
    messages: i64,
    manual_approvals: i64,
    auto_approvals: i64,
    denies: i64,
});
record!(UserStatsTimeseries {
    tasks_completed: Vec<DailyStat>,
    messages: Vec<DailyStat>,
});
record!(UserStatsHeatmap {
    granularity: String,
    range_start: i64,
    range_end: i64,
    tasks_completed: Vec<HeatmapStat>,
    messages: Vec<HeatmapStat>,
});
record!(UserStats {
    summary: UserStatsSummary,
    timeseries: UserStatsTimeseries,
    heatmap: UserStatsHeatmap,
    workspaces: Vec<WorkspaceStatsBreakdown>,
});
record!(TaskLatencyValue {
    seconds: i64,
    count: i64,
});
record!(TaskLatencySummaryStartToClose {
    seconds: i64,
    count: i64,
});
record!(TaskLatencySummary {
    closed: i64,
    start_to_close: TaskLatencySummaryStartToClose,
    worked: TaskLatencyValue,
    blocked: TaskLatencyValue,
    needs_input: TaskLatencyValue,
});
record!(TaskLatencyPointStartToClose {
    seconds: i64,
    count: i64,
});
record!(TaskLatencyPoint {
    period_start: i64,
    closed: i64,
    start_to_close: TaskLatencyPointStartToClose,
    worked: TaskLatencyValue,
    blocked: TaskLatencyValue,
    needs_input: TaskLatencyValue,
});
record!(TaskLatencyStats {
    granularity: String,
    aggregate: String,
    range_start: i64,
    range_end: i64,
    points: Vec<TaskLatencyPoint>,
    summary: TaskLatencySummary,
});
record!(WorkspaceStatsBreakdown {
    workspace_id: String,
    name: String,
    tasks_completed: i64,
    messages: i64,
});
record!(DailyStat {
    date: String,
    count: i64,
});
record!(HeatmapStat {
    bucket: String,
    count: i64,
});
pub type TaskStatus = String;

record!(GetWorkspacesReply {
    workspaces: Vec<Workspace>,
});
record!(PostWorkspacesBody {
    workspace: Workspace,
});
record!(PostWorkspacesReply {
    workspace: Workspace,
});
record!(PostWorkspacesSupervisorReply {
    workspace: Workspace,
});
record!(GetWorkspacesIdReply {
    workspace: Workspace,
    updates_keep_omitted: bool,
});
record!(PatchWorkspacesIdBody {
    workspace: Workspace,
});
record!(PatchWorkspacesIdReply {
    workspace: Workspace,
});
record!(GetWorkspacesIdTokenReply { token: String });
record!(PostWorkspacesIdArchiveReply { status: String });
record!(PostWorkspacesIdForksBody { name: String });
record!(PostWorkspacesIdForksReply {
    workspace: Workspace,
});
record!(PostWorkspacesIdMergeBody {
    delete_folder: bool,
});
record!(PostWorkspacesIdMergeReply {
    parent_id: String,
    moved_tasks: i64,
});
record!(PostWorkspacesIdUnarchiveReply { status: String });
record!(PostWorkspacesIdResetIdBody {
    skip_uncopied_files: bool,
});
record!(PostWorkspacesIdResetIdReply { id: String });
record!(GetWorkspacesIdMemoriesReply {
    memories: Vec<Memory>,
});
record!(GetWorkspacesIdMemoriesNameReply { memory: Memory });

record!(PutWorkspacesIdGitSyncBody {
    provider: String,
    repo: String,
    branch: String,
});
record!(GetWorkspacesIdPresetsReply {
    presets: Vec<Preset>,
});
record!(PostWorkspacesIdPresetsBody {
    name: String,
    body: String,
});
record!(PostWorkspacesIdPresetsReply { preset: Preset });
record!(PutWorkspacesIdPresetsNameBody {
    name: String,
    body: String,
});
record!(PutWorkspacesIdPresetsNameReply { preset: Preset });
record!(GetWorkspacesIdSkillsReply {
    skills: Vec<Skill>,
    total: i64,
});
record!(GetWorkspacesIdSkillsNameReply { skill: Skill });
record!(PatchWorkspacesIdSkillsNameBody { enabled: bool });
record!(PatchWorkspacesIdSkillsNameReply { skill: Skill });
record!(GetWorkspacesIdSkillsNameFilesPathReply {
    skill: Skill,
    file: SkillFile,
});
record!(GetPanoReply {
    docs: Vec<PanoDoc>,
});
record!(PostPanoIdCommentsBody { body: String });
record!(PostPanoIdCommentsReply {
    comment: PanoComment,
});
record!(PostPanoIdAttachmentsBody {
    files: Vec<PanoUpload>,
});
record!(PostPanoIdAttachmentsReply {
    attachments: Vec<PanoFile>,
});
record!(GetSkillsReply {
    skills: Vec<Skill>,
    total: i64,
});
record!(PostSkillsImportBody {
    url: String,
    overwrite: bool,
    skills: Vec<String>,
    workspace_ids: Vec<String>,
});
record!(PostGitlabConnectionBody {
    code: String,
    state: String,
});
record!(PostGithubInstallationsBody {
    code: String,
    state: String,
});
record!(GetSkillsNameReply { skill: Skill });
record!(PatchSkillsNameBody { enabled: bool });
record!(PatchSkillsNameReply { skill: Skill });
record!(GetSkillsNameFilesPathReply {
    skill: Skill,
    file: SkillFile,
});
record!(PutWorkspacesIdSlackBody {
    channel_id: String,
    channel_name: String,
});
record!(PutWorkspacesIdSlackReply { status: String });
record!(PostWorkspacesIdSlackBody {
    code: String,
    state: String,
});
record!(PostWorkspacesIdSlackReply { status: String });
record!(PostWorkspacesIdAgentModelBody {
    model_id: String,
    agent: String,
});
record!(PostWorkspacesIdAgentModelReply { requested: String });
record!(PostWorkspacesIdAgentModeBody {
    mode: String,
    agent: String,
});
record!(PostWorkspacesIdAgentModeReply { requested: String });
record!(PostWorkspacesIdAgentEffortBody {
    effort: String,
    agent: String,
});
record!(PostWorkspacesIdAgentEffortReply { requested: String });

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
/// Stop before a page starts dependent requests or writes under a retired ID.
///
/// # Errors
/// Returns the request error or the workspace replacement for the shell.
pub async fn read_workspace(
    api: &crate::api::Api,
    id: &str,
) -> crate::api::Result<GetWorkspacesIdReply> {
    let reply = get_workspaces_id(id).send(api).await?;
    if let Some(into) = reply.workspace.as_ref().and_then(|ws| ws.id.as_deref())
        && !into.is_empty()
        && into != id
    {
        return Err(crate::api::Error::WorkspaceMerged(id.into(), into.into()));
    }
    Ok(reply)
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
