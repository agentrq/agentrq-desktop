// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Request constructors and wire types from the pinned backend and teams
//! OpenAPI documents, supplemented by the desktop and add-on calls.
//! Optional fields distinguish omitted patches from explicit false or zero.
//! Extra keys round-trip newer server fields. For open payloads use Request::json.
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;
macro_rules! record {
    ($name:ident { $($key:ident: $ty:ty = $wire:literal),* $(,)? }) => {
        #[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
        pub struct $name {
            $(
                #[serde(rename = $wire, default, skip_serializing_if = "Option::is_none")]
                pub $key: Option<$ty>,
            )*
            #[serde(flatten)]
            pub additional: serde_json::Map<String, Value>,
        }
    };
}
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
record!(ErrorResponseError {
    message: String = "message",
    code: i64 = "code",
    reason: String = "reason",
    reasons: Vec<String> = "reasons",
    retry_at: String = "retryAt",
});
record!(ErrorResponse {
    error: ErrorResponseError = "error",
});
record!(SimpleError {
    error: String = "error",
});
record!(AuthenticatedUserNoAccount {
    pages: Vec<String> = "pages",
});
record!(AuthenticatedUserAttachmentLimits {
    file_bytes: i64 = "fileBytes",
    request_bytes: i64 = "requestBytes",
});
record!(AuthenticatedUserRegion {
    id: String = "id",
    name: String = "name",
    app_url: String = "appUrl",
});
record!(AuthenticatedUser {
    id: String = "id",
    email: String = "email",
    name: String = "name",
    picture: String = "picture",
    no_account: AuthenticatedUserNoAccount = "noAccount",
    cache_key: String = "cacheKey",
    addons: Vec<String> = "addons",
    linked_addons: Vec<String> = "linkedAddons",
    attachment_limits: AuthenticatedUserAttachmentLimits = "attachmentLimits",
    app_origins: Vec<String> = "appOrigins",
    exports_off: Vec<String> = "exportsOff",
    region: AuthenticatedUserRegion = "region",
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
record!(NotificationSettings {
    task_created: bool = "taskCreated",
    task_status_updated: bool = "taskStatusUpdated",
    task_received_message: bool = "taskReceivedMessage",
    workspace_archived: bool = "workspaceArchived",
    workspace_unarchived: bool = "workspaceUnarchived",
    agent_needs_input: bool = "agentNeedsInput",
    channels: Vec<String> = "channels",
    channel_switches: Value = "channelSwitches",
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
record!(AccountExportFile {
    id: String = "id",
    name: String = "name",
    r#type: String = "type",
    size: i64 = "size",
    url: String = "url",
    linked: bool = "linked",
});
record!(AccountExportProfile {
    id: String = "id",
    email: String = "email",
    name: String = "name",
});
record!(AccountExportPresetsItem {
    workspace_id: String = "workspaceId",
    name: String = "name",
    body: String = "body",
    created_at: String = "createdAt",
});
record!(AccountExportWorkspacesItemNotifications {
    task_created: bool = "taskCreated",
    task_status_updated: bool = "taskStatusUpdated",
    task_received_message: bool = "taskReceivedMessage",
    workspace_archived: bool = "workspaceArchived",
    workspace_unarchived: bool = "workspaceUnarchived",
    agent_needs_input: bool = "agentNeedsInput",
    email: bool = "email",
});
record!(AccountExportWorkspacesItem {
    id: String = "id",
    name: String = "name",
    description: String = "description",
    icon: String = "icon",
    working_directory: String = "workingDirectory",
    self_learning_loop_note: String = "selfLearningLoopNote",
    fork_of_id: String = "forkOfId",
    created_at: String = "createdAt",
    archived_at: String = "archivedAt",
    notifications: AccountExportWorkspacesItemNotifications = "notifications",
    clear_context_default: bool = "clearContextDefault",
    input_send_delay_seconds: i64 = "inputSendDelaySeconds",
    allow_all_commands: bool = "allowAllCommands",
    allowed_tools: bool = "allowedTools",
});
record!(AccountExportMemoriesItem {
    workspace_id: String = "workspaceId",
    name: String = "name",
    content: String = "content",
    updated_at: String = "updatedAt",
});
record!(AccountExportPanoDocsItem {
    id: String = "id",
    title: String = "title",
    markdown: String = "markdown",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    files: Vec<AccountExportFile> = "files",
});
record!(AccountExportEventsItem {
    id: String = "id",
    name: String = "name",
    payload_guidelines: String = "payloadGuidelines",
});
record!(AccountExportTriggersItem {
    id: String = "id",
    event_id: String = "eventId",
    emit_event_id: String = "emitEventId",
    workspace_id: String = "workspaceId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    created_by: String = "createdBy",
    allow_all_commands: bool = "allowAllCommands",
    paused: bool = "paused",
    target_kind: String = "targetKind",
    target_id: String = "targetId",
});
record!(AccountExportWorkflowsItem {
    id: String = "id",
    name: String = "name",
    description: String = "description",
    start_event_id: String = "startEventId",
    layout: Value = "layout",
});
record!(AccountExportWorkflowStepsItem {
    id: String = "id",
    workflow_id: String = "workflowId",
    event_id: String = "eventId",
    emit_event_id: String = "emitEventId",
    workspace_id: String = "workspaceId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    created_by: String = "createdBy",
    allow_all_commands: bool = "allowAllCommands",
    paused: bool = "paused",
});
record!(AccountExportSkillsItem {
    id: String = "id",
    name: String = "name",
    disabled: bool = "disabled",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(AccountExportSkillFilesItem {
    skill_id: String = "skillId",
    path: String = "path",
    content: String = "content",
});
record!(AccountExportSkillWorkspacesItem {
    skill_id: String = "skillId",
    workspace_id: String = "workspaceId",
});
record!(AccountExportTaskBlockersItem {
    task_id: String = "taskId",
    blocker_id: String = "blockerId",
});
record!(AccountExportPanoDocTasksItem {
    doc_id: String = "docId",
    task_id: String = "taskId",
    unticked: bool = "unticked",
});
record!(AccountExportTasksItemMessagesItem {
    sender: String = "sender",
    person_name: String = "personName",
    text: String = "text",
    created_at: String = "createdAt",
    attachments: Vec<AccountExportFile> = "attachments",
});
record!(AccountExportTasksItem {
    id: String = "id",
    workspace_id: String = "workspaceId",
    parent_id: String = "parentId",
    title: String = "title",
    body: String = "body",
    status: String = "status",
    created_by: String = "createdBy",
    created_by_name: String = "createdByName",
    assignee: String = "assignee",
    cron_schedule: String = "cronSchedule",
    missed_at: String = "missedAt",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    completion_trigger_type: i64 = "completionTriggerType",
    event_id: String = "eventId",
    workflow_id: String = "workflowId",
    workflow_depth: i64 = "workflowDepth",
    from_event_id: String = "fromEventId",
    attachments: Vec<AccountExportFile> = "attachments",
    messages: Vec<AccountExportTasksItemMessagesItem> = "messages",
});
record!(AccountExport {
    version: i64 = "version",
    exported_at: String = "exportedAt",
    profile: AccountExportProfile = "profile",
    settings: AccountSettings = "settings",
    presets: Vec<AccountExportPresetsItem> = "presets",
    workspaces: Vec<AccountExportWorkspacesItem> = "workspaces",
    memories: Vec<AccountExportMemoriesItem> = "memories",
    pano_docs: Vec<AccountExportPanoDocsItem> = "panoDocs",
    events: Vec<AccountExportEventsItem> = "events",
    triggers: Vec<AccountExportTriggersItem> = "triggers",
    workflows: Vec<AccountExportWorkflowsItem> = "workflows",
    workflow_steps: Vec<AccountExportWorkflowStepsItem> = "workflowSteps",
    skills: Vec<AccountExportSkillsItem> = "skills",
    skill_files: Vec<AccountExportSkillFilesItem> = "skillFiles",
    skill_workspaces: Vec<AccountExportSkillWorkspacesItem> = "skillWorkspaces",
    task_blockers: Vec<AccountExportTaskBlockersItem> = "taskBlockers",
    pano_doc_tasks: Vec<AccountExportPanoDocTasksItem> = "panoDocTasks",
    tasks: Vec<AccountExportTasksItem> = "tasks",
    sections: Value = "sections",
});
record!(AccountImportTextResponse {
    text: String = "text",
});
record!(AccountImportResponseImportCountsAddOnsItem {
    label: String = "label",
    count: i64 = "count",
});
record!(AccountImportResponseImportCountsShownItem {
    label: String = "label",
    items: Vec<String> = "items",
});
record!(AccountImportResponseImportCountsAgentTextsItem {
    kind: String = "kind",
    title: String = "title",
    text: String = "text",
});
record!(AccountImportResponseImportCountsFiles {
    fetch: i64 = "fetch",
    r#from: Vec<String> = "from",
    left: Vec<String> = "left",
});
record!(AccountImportResponseImportCounts {
    workspaces: i64 = "workspaces",
    tasks: i64 = "tasks",
    messages: i64 = "messages",
    memories: i64 = "memories",
    presets: i64 = "presets",
    pano_docs: i64 = "panoDocs",
    settings: i64 = "settings",
    events: i64 = "events",
    triggers: i64 = "triggers",
    workflows: i64 = "workflows",
    skills: i64 = "skills",
    active_triggers: Vec<String> = "activeTriggers",
    active_steps: Vec<String> = "activeSteps",
    add_ons: Vec<AccountImportResponseImportCountsAddOnsItem> = "addOns",
    schedules: Vec<String> = "schedules",
    active_trigger_texts: Vec<String> = "activeTriggerTexts",
    active_step_texts: Vec<String> = "activeStepTexts",
    schedule_texts: Vec<String> = "scheduleTexts",
    schedule_times: Vec<String> = "scheduleTimes",
    completed_tasks: Vec<String> = "completedTasks",
    completed_task_texts: Vec<String> = "completedTaskTexts",
    completed_workspaces: Vec<String> = "completedWorkspaces",
    shown: Vec<AccountImportResponseImportCountsShownItem> = "shown",
    agent_texts: Vec<AccountImportResponseImportCountsAgentTextsItem> = "agentTexts",
    held_back: String = "heldBack",
    files: AccountImportResponseImportCountsFiles = "files",
    unchanged: i64 = "unchanged",
    skipped: Vec<String> = "skipped",
});
record!(AccountImportResponseImportFilesMissingItem {
    host: String = "host",
    why: String = "why",
    files: i64 = "files",
    names: Vec<String> = "names",
});
record!(AccountImportResponseImportFiles {
    waiting: i64 = "waiting",
    r#in: i64 = "in",
    missing: Vec<AccountImportResponseImportFilesMissingItem> = "missing",
});
record!(AccountImportResponseImportAddOnNotesItem {
    text: String = "text",
    link: String = "link",
    link_text: String = "linkText",
});
record!(AccountImportResponseImport {
    id: String = "id",
    status: String = "status",
    created_at: String = "createdAt",
    finished_at: String = "finishedAt",
    counts: AccountImportResponseImportCounts = "counts",
    files: AccountImportResponseImportFiles = "files",
    reasons: Vec<String> = "reasons",
    notes: Vec<String> = "notes",
    add_on_notes: Vec<AccountImportResponseImportAddOnNotesItem> = "addOnNotes",
    approval: String = "approval",
});
record!(AccountImportResponse {
    max_bytes: i64 = "maxBytes",
    import: AccountImportResponseImport = "import",
});
record!(AccountSettingsDisplay {
    time_format: String = "timeFormat",
});
record!(AccountSettings {
    display: AccountSettingsDisplay = "display",
});
record!(Preset {
    id: String = "id",
    created_at: String = "createdAt",
    workspace_id: String = "workspaceId",
    name: String = "name",
    body: String = "body",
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
record!(PausedTaskPerson {
    id: String = "id",
    name: String = "name",
    email: String = "email",
});
record!(PausedTask {
    id: String = "id",
    workspace_id: String = "workspaceId",
    title: String = "title",
    cron_schedule: String = "cronSchedule",
    created_at: String = "createdAt",
    paused_at: String = "pausedAt",
    made_by: PausedTaskPerson = "madeBy",
    changed_by: PausedTaskPerson = "changedBy",
});
record!(Automation {
    id: String = "id",
    kind: String = "kind",
    title: String = "title",
    workspace_id: String = "workspaceId",
    event_id: String = "eventId",
    event_name: String = "eventName",
    workflow_id: String = "workflowId",
    workflow_name: String = "workflowName",
    cron_schedule: String = "cronSchedule",
    paused_at: String = "pausedAt",
    made_by: PausedTaskPerson = "madeBy",
    changed_by: PausedTaskPerson = "changedBy",
});
record!(Task {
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
});
record!(TaskBlocker {
    id: String = "id",
    workspace_id: String = "workspaceId",
    title: String = "title",
    status: TaskStatus = "status",
});
record!(TaskEnvelope {
    task: Task = "task",
});
record!(TaskDetailEnvelopePanoDocsItem {
    id: String = "id",
    title: String = "title",
});
record!(TaskDetailEnvelopeAgentDraft {
    turn: i64 = "turn",
    text: String = "text",
    thought: String = "thought",
});
record!(TaskDetailEnvelope {
    task: Task = "task",
    state_transitions: Vec<TaskStateTransition> = "stateTransitions",
    timing: TaskTiming = "timing",
    pano_docs: Vec<TaskDetailEnvelopePanoDocsItem> = "panoDocs",
    blocked_by: Vec<TaskBlocker> = "blockedBy",
    blocks: Vec<TaskBlocker> = "blocks",
    agent_draft: TaskDetailEnvelopeAgentDraft = "agentDraft",
    updates_keep_omitted: bool = "updatesKeepOmitted",
});
record!(TaskStateTransition {
    from_state: String = "fromState",
    to_state: String = "toState",
    by_user_id: String = "byUserId",
    agent: String = "agent",
    agent_model: String = "agentModel",
    created_at: String = "createdAt",
});
record!(TaskListTiming {
    worked_seconds: i64 = "workedSeconds",
    working_since: String = "workingSince",
    status_since: String = "statusSince",
});
record!(TaskTiming {
    started_at: String = "startedAt",
    closed_at: String = "closedAt",
    start_to_close_seconds: i64 = "startToCloseSeconds",
    blocked_seconds: i64 = "blockedSeconds",
    needs_input_seconds: i64 = "needsInputSeconds",
    worked_seconds: i64 = "workedSeconds",
});
record!(TaskList {
    tasks: Vec<Task> = "tasks",
});
record!(Message {
    id: String = "id",
    created_at: String = "createdAt",
    task_id: String = "taskId",
    user_id: String = "userId",
    sender: String = "sender",
    by_user_id: String = "byUserId",
    text: String = "text",
    attachments: Vec<Attachment> = "attachments",
    metadata: Value = "metadata",
    agent: String = "agent",
    agent_model: String = "agentModel",
    agent_effort: String = "agentEffort",
    waits_for_agent: bool = "waitsForAgent",
    not_delivered: bool = "notDelivered",
});
record!(ToolCall {
    id: String = "id",
    created_at: String = "createdAt",
    task_id: String = "taskId",
    tool_name: String = "toolName",
    description: String = "description",
    input_preview: String = "inputPreview",
    status: String = "status",
    output: String = "output",
});
record!(TaskPlan {
    id: String = "id",
    content: String = "content",
    version: i64 = "version",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(Attachment {
    id: String = "id",
    filename: String = "filename",
    mime_type: String = "mimeType",
    data: String = "data",
    url: String = "url",
});
record!(HookInputsItem {
    name: String = "name",
    label: String = "label",
    placeholder: String = "placeholder",
    r#type: String = "type",
    items: String = "items",
    secret: bool = "secret",
    from_provider: bool = "fromProvider",
    required: bool = "required",
});
record!(HookEventsItem {
    name: String = "name",
    description: String = "description",
});
record!(Hook {
    id: String = "id",
    built_in: bool = "builtIn",
    name: String = "name",
    version: String = "version",
    description: String = "description",
    icon: String = "icon",
    sha256: String = "sha256",
    size_bytes: i64 = "sizeBytes",
    abi_version: i64 = "abiVersion",
    inputs: Vec<HookInputsItem> = "inputs",
    events: Vec<HookEventsItem> = "events",
    enabled: bool = "enabled",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(HookRegistration {
    id: String = "id",
    hook_id: String = "hookId",
    hook_name: String = "hookName",
    hook_available: bool = "hookAvailable",
    name: String = "name",
    enabled: bool = "enabled",
    inputs: Value = "inputs",
    secrets_set: Vec<String> = "secretsSet",
    routes: Value = "routes",
    url: String = "url",
    url_with_token: String = "urlWithToken",
    allow_all_commands_events: Vec<String> = "allowAllCommandsEvents",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(HookDelivery {
    id: String = "id",
    registration_id: String = "registrationId",
    received_at: String = "receivedAt",
    status: String = "status",
    attempts: i64 = "attempts",
    event_names: Vec<String> = "eventNames",
    error: String = "error",
    duration_ms: i64 = "durationMs",
    replayable: bool = "replayable",
});
record!(HookRegistrationRequest {
    hook_id: String = "hookId",
    name: String = "name",
    enabled: bool = "enabled",
    inputs: Value = "inputs",
    routes: Value = "routes",
});
record!(Event {
    id: String = "id",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    name: String = "name",
    payload_guidelines: String = "payloadGuidelines",
});
record!(EventTrigger {
    status: String = "status",
    id: String = "id",
    created_at: String = "createdAt",
    event_id: String = "eventId",
    workspace_id: String = "workspaceId",
    target_kind: String = "targetKind",
    target_id: String = "targetId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    cron_schedule: String = "cronSchedule",
    allow_all_commands: bool = "allowAllCommands",
    emit_event_id: String = "emitEventId",
});
record!(EventTriggerInput {
    workspace_id: String = "workspaceId",
    target_kind: String = "targetKind",
    target_id: String = "targetId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    cron_schedule: String = "cronSchedule",
    allow_all_commands: bool = "allowAllCommands",
    emit_event_id: String = "emitEventId",
});
record!(Workflow {
    id: String = "id",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    name: String = "name",
    description: String = "description",
    start_event_id: String = "startEventId",
    layout: Value = "layout",
});
record!(WorkflowStep {
    id: String = "id",
    created_at: String = "createdAt",
    workflow_id: String = "workflowId",
    event_id: String = "eventId",
    workspace_id: String = "workspaceId",
    emit_event_id: String = "emitEventId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    allow_all_commands: bool = "allowAllCommands",
    status: String = "status",
});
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
record!(GetAuthConfigReplyOauth2ProvidersItem {
    id: String = "id",
    name: String = "name",
    icon_url: String = "iconUrl",
});
record!(GetAuthConfigReplyRegionsItem {
    id: String = "id",
    name: String = "name",
    app_url: String = "appUrl",
});
record!(GetAuthConfigReply {
    root_login_enabled: bool = "rootLoginEnabled",
    root_login_closed: bool = "rootLoginClosed",
    github_login_enabled: bool = "githubLoginEnabled",
    google_login_enabled: bool = "googleLoginEnabled",
    oauth2_providers: Vec<GetAuthConfigReplyOauth2ProvidersItem> = "oauth2Providers",
    add_on_sign_in: bool = "addOnSignIn",
    add_on_sign_in_off: bool = "addOnSignInOff",
    provider_sign_in_unavailable: bool = "providerSignInUnavailable",
    base_path: String = "basePath",
    regions: Vec<GetAuthConfigReplyRegionsItem> = "regions",
    region: String = "region",
    terms_url: String = "termsUrl",
    privacy_url: String = "privacyUrl",
    sign_ups_off: bool = "signUpsOff",
    sign_up_url: String = "signUpUrl",
});
record!(PostAuthRootLoginBody {
    root_token: String = "rootToken",
});
record!(PostAuthRootLoginReply {
    status: String = "status",
});
record!(PostAuthRefreshReply {
    status: String = "status",
    account_id: String = "accountId",
});
record!(PostAuthRefreshAccountBody {
    account_id: String = "accountId",
});
record!(PostAuthRefreshAccountReply {
    status: String = "status",
    account_id: String = "accountId",
});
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
record!(GetAccountSettingsReply {
    settings: AccountSettings = "settings",
});
record!(PutAccountSettingsBodyDisplay {
    time_format: String = "timeFormat",
});
record!(PutAccountSettingsBody {
    display: PutAccountSettingsBodyDisplay = "display",
});
record!(PutAccountSettingsReply {
    settings: AccountSettings = "settings",
});
record!(DeleteAccountBody {
    confirmation: String = "confirmation",
});
record!(GetAccountPausedTasksReply {
    tasks: Vec<PausedTask> = "tasks",
    total: i64 = "total",
});
record!(PostAccountPausedTasksStartBody {
    task_ids: Vec<String> = "taskIds",
    all: bool = "all",
});
record!(PostAccountPausedTasksStartReply {
    started: Vec<String> = "started",
});
record!(GetAccountPausedWorkReplyHooksItem {
    id: String = "id",
    name: String = "name",
    enabled: bool = "enabled",
});
record!(GetAccountPausedWorkReplySlackChannelsItem {
    workspace_id: String = "workspaceId",
    name: String = "name",
});
record!(GetAccountPausedWorkReply {
    paused: Vec<Automation> = "paused",
    total: i64 = "total",
    agent_made: Vec<Automation> = "agentMade",
    hooks: Vec<GetAccountPausedWorkReplyHooksItem> = "hooks",
    slack_channels: Vec<GetAccountPausedWorkReplySlackChannelsItem> = "slackChannels",
    left_user_ids: Vec<String> = "leftUserIds",
});
record!(PostAccountPausedWorkStartBody {
    trigger_ids: Vec<String> = "triggerIds",
    step_ids: Vec<String> = "stepIds",
    all: bool = "all",
});
record!(PostAccountPausedWorkStartReply {
    started: Vec<String> = "started",
});
record!(GetAccountPresetsReply {
    presets: Vec<Preset> = "presets",
});
record!(PostAccountPresetsBody {
    name: String = "name",
    body: String = "body",
});
record!(PostAccountPresetsReply {
    preset: Preset = "preset",
});
record!(PutAccountPresetsNameBody {
    name: String = "name",
    body: String = "body",
});
record!(PutAccountPresetsNameReply {
    preset: Preset = "preset",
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
record!(GetTasksStatsReply {
    pending_tasks: i64 = "pendingTasks",
    scheduled_tasks: i64 = "scheduledTasks",
});
record!(GetTasksOverviewReplyWorkspacesItemTasksItem {
    id: String = "id",
    workspace_id: String = "workspaceId",
    title: String = "title",
    status: String = "status",
    assignee: String = "assignee",
    cron_schedule: String = "cronSchedule",
    missed_at: String = "missedAt",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(GetTasksOverviewReplyWorkspacesItem {
    workspace_id: String = "workspaceId",
    counts: Value = "counts",
    tasks: Vec<GetTasksOverviewReplyWorkspacesItemTasksItem> = "tasks",
});
record!(GetTasksOverviewReply {
    workspaces: Vec<GetTasksOverviewReplyWorkspacesItem> = "workspaces",
});
record!(PostWorkspacesIdTasksBody {
    task: Task = "task",
    pano_doc_id: String = "panoDocId",
    blocker_task_ids: Vec<String> = "blockerTaskIds",
});
record!(GetWorkspacesIdTasksCountsReply {
    notstarted: i64 = "notstarted",
    ongoing: i64 = "ongoing",
    scheduled: i64 = "scheduled",
    completed: i64 = "completed",
    pending: i64 = "pending",
    blocked: i64 = "blocked",
    queued: i64 = "queued",
});
record!(GetWorkspacesIdTasksTaskIdToolCallsReply {
    tool_calls: Vec<ToolCall> = "toolCalls",
});
record!(GetWorkspacesIdTasksTaskIdPlanReplyPlan {
    id: String = "id",
    content: String = "content",
    version: i64 = "version",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(GetWorkspacesIdTasksTaskIdPlanReply {
    plan: GetWorkspacesIdTasksTaskIdPlanReplyPlan = "plan",
});
record!(GetWorkspacesIdTasksTaskIdPeopleReplyPeopleItem {
    id: String = "id",
    name: String = "name",
    picture: String = "picture",
    former: bool = "former",
});
record!(GetWorkspacesIdTasksTaskIdPeopleReply {
    people: Vec<GetWorkspacesIdTasksTaskIdPeopleReplyPeopleItem> = "people",
});
record!(PostWorkspacesIdTasksTaskIdRespondBodyResponse {
    action: String = "action",
    text: String = "text",
    attachments: Vec<Attachment> = "attachments",
    metadata: Value = "metadata",
    client_key: String = "clientKey",
});
record!(PostWorkspacesIdTasksTaskIdRespondBody {
    response: PostWorkspacesIdTasksTaskIdRespondBodyResponse = "response",
});
record!(PostWorkspacesIdTasksTaskIdForkBody {
    message_id: String = "messageId",
});
record!(PostWorkspacesIdTasksTaskIdReplyBodyReply {
    text: String = "text",
    attachments: Vec<Attachment> = "attachments",
    metadata: Value = "metadata",
});
record!(PostWorkspacesIdTasksTaskIdReplyBody {
    reply: PostWorkspacesIdTasksTaskIdReplyBodyReply = "reply",
});
record!(PatchWorkspacesIdTasksTaskIdStatusBodyStatus {
    value: TaskStatus = "value",
});
record!(PatchWorkspacesIdTasksTaskIdStatusBody {
    status: PatchWorkspacesIdTasksTaskIdStatusBodyStatus = "status",
});
record!(PatchWorkspacesIdTasksTaskIdOrderBodyOrder {
    value: f64 = "value",
});
record!(PatchWorkspacesIdTasksTaskIdOrderBody {
    order: PatchWorkspacesIdTasksTaskIdOrderBodyOrder = "order",
});
record!(PatchWorkspacesIdTasksTaskIdAssigneeBodyAssignee {
    value: String = "value",
});
record!(PatchWorkspacesIdTasksTaskIdAssigneeBody {
    assignee: PatchWorkspacesIdTasksTaskIdAssigneeBodyAssignee = "assignee",
});
record!(PatchWorkspacesIdTasksTaskIdTitleBodyTitle {
    value: String = "value",
});
record!(PatchWorkspacesIdTasksTaskIdTitleBody {
    title: PatchWorkspacesIdTasksTaskIdTitleBodyTitle = "title",
});
record!(PatchWorkspacesIdTasksTaskIdBlockersBody {
    add_task_ids: Vec<String> = "addTaskIds",
    remove_task_ids: Vec<String> = "removeTaskIds",
});
record!(PatchWorkspacesIdTasksTaskIdBlockersReply {
    task: Task = "task",
    blocked_by: Vec<TaskBlocker> = "blockedBy",
    blocks: Vec<TaskBlocker> = "blocks",
});
record!(PatchWorkspacesIdTasksTaskIdWorkspaceBodyWorkspace {
    value: String = "value",
});
record!(PatchWorkspacesIdTasksTaskIdWorkspaceBody {
    workspace: PatchWorkspacesIdTasksTaskIdWorkspaceBodyWorkspace = "workspace",
});
record!(PatchWorkspacesIdTasksTaskIdWorkspaceReply {
    task: Task = "task",
    turn_goes_on: bool = "turnGoesOn",
});
record!(PostWorkspacesIdTasksTaskIdHandoffBody {
    agent: String = "agent",
    model: String = "model",
    effort: String = "effort",
    text: String = "text",
});
record!(PatchWorkspacesIdTasksTaskIdAllowAllBodyAllowAll {
    value: bool = "value",
});
record!(PatchWorkspacesIdTasksTaskIdAllowAllBody {
    allow_all: PatchWorkspacesIdTasksTaskIdAllowAllBodyAllowAll = "allowAll",
});
record!(PutWorkspacesIdTasksTaskIdScheduledBody {
    task: Task = "task",
    keep_omitted: bool = "keepOmitted",
});
record!(PostWorkspacesIdTasksTaskIdPermissionBody {
    message_id: String = "messageId",
    request_id: String = "requestId",
    behavior: String = "behavior",
});
record!(PostWorkspacesIdTasksTaskIdElicitationBody {
    request_id: String = "requestId",
    action: String = "action",
    content: Value = "content",
});
record!(PostWorkspacesIdTasksTaskIdA2uiActionsBody {
    message_id: String = "messageId",
    surface_id: String = "surfaceId",
    name: String = "name",
    source_component_id: String = "sourceComponentId",
    context: Value = "context",
    user_message: String = "userMessage",
    data_model: Value = "dataModel",
});
record!(PostWorkspacesIdTasksTaskIdStopReply {
    stopped: bool = "stopped",
    approvals_denied: i64 = "approvalsDenied",
});
record!(PostWorkspacesIdTasksTaskIdEndTurnReply {
    stopped: bool = "stopped",
    approvals_denied: i64 = "approvalsDenied",
});
record!(PostWorkspacesIdTasksTaskIdMessagesMessageIdSendReply {
    task: Task = "task",
});
record!(GetEventsReply {
    events: Vec<Event> = "events",
});
record!(PostEventsBody {
    name: String = "name",
    payload_guidelines: String = "payloadGuidelines",
});
record!(PostEventsReply {
    event: Event = "event",
});
record!(GetEventsIdReply {
    event: Event = "event",
});
record!(PatchEventsIdBody {
    payload_guidelines: String = "payloadGuidelines",
});
record!(PatchEventsIdReply {
    event: Event = "event",
});
record!(GetEventsIdTriggersReply {
    event_triggers: Vec<EventTrigger> = "eventTriggers",
    updates_keep_omitted: bool = "updatesKeepOmitted",
});
record!(PostEventsIdTriggersReply {
    event_trigger: EventTrigger = "eventTrigger",
});
record!(PatchEventsIdTriggersTriggerIdBody {
    workspace_id: String = "workspaceId",
    target_kind: String = "targetKind",
    target_id: String = "targetId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    cron_schedule: String = "cronSchedule",
    allow_all_commands: bool = "allowAllCommands",
    emit_event_id: String = "emitEventId",
    keep_omitted: bool = "keepOmitted",
});
record!(PatchEventsIdTriggersTriggerIdReply {
    event_trigger: EventTrigger = "eventTrigger",
});
record!(GetEventsIdTasksReply {
    tasks: Vec<Task> = "tasks",
    made: Value = "made",
});
record!(GetHooksReply {
    hooks: Vec<Hook> = "hooks",
    allow_user_hooks: bool = "allowUserHooks",
});
record!(GetHooksRegistrationsReply {
    registrations: Vec<HookRegistration> = "registrations",
});
record!(GetHooksRegistrationsIdDeliveriesReply {
    deliveries: Vec<HookDelivery> = "deliveries",
});
record!(GetWorkflowsReply {
    workflows: Vec<Workflow> = "workflows",
});
record!(PostWorkflowsBody {
    name: String = "name",
    description: String = "description",
    start_event_id: String = "startEventId",
});
record!(PostWorkflowsReply {
    workflow: Workflow = "workflow",
});
record!(GetWorkflowsIdReply {
    workflow: Workflow = "workflow",
});
record!(PatchWorkflowsIdBody {
    name: String = "name",
    description: String = "description",
    start_event_id: String = "startEventId",
    layout: Value = "layout",
});
record!(PatchWorkflowsIdReply {
    workflow: Workflow = "workflow",
});
record!(GetWorkflowsIdStepsReply {
    workflow_steps: Vec<WorkflowStep> = "workflowSteps",
    updates_keep_omitted: bool = "updatesKeepOmitted",
});
record!(PostWorkflowsIdStepsBody {
    event_id: String = "eventId",
    workspace_id: String = "workspaceId",
    emit_event_id: String = "emitEventId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    allow_all_commands: bool = "allowAllCommands",
});
record!(PostWorkflowsIdStepsReply {
    workflow_step: WorkflowStep = "workflowStep",
});
record!(PatchWorkflowsIdStepsStepIdBody {
    workspace_id: String = "workspaceId",
    emit_event_id: String = "emitEventId",
    title: String = "title",
    body: String = "body",
    assignee: String = "assignee",
    allow_all_commands: bool = "allowAllCommands",
});
record!(PatchWorkflowsIdStepsStepIdReply {
    workflow_step: WorkflowStep = "workflowStep",
});
record!(GetWorkflowsIdTextReply {
    text: String = "text",
    version: String = "version",
});
record!(PutWorkflowsIdTextBody {
    text: String = "text",
    version: String = "version",
});
record!(PutWorkflowsIdTextReply {
    workflow: Workflow = "workflow",
    step_count: i64 = "stepCount",
});
record!(GetPushVapidPublicKeyReply {
    public_key: String = "publicKey",
});
record!(GetPushSubscriptionReply {
    subscribed: bool = "subscribed",
});
record!(DeletePushSubscriptionBody {
    workspace_id: String = "workspaceId",
});
record!(PostPushSubscribeBodyKeys {
    p256dh: String = "p256dh",
    auth: String = "auth",
});
record!(PostPushSubscribeBody {
    endpoint: String = "endpoint",
    keys: PostPushSubscribeBodyKeys = "keys",
    workspace_id: String = "workspaceId",
    types: Vec<String> = "types",
});
record!(PostPushSubscribeReply {
    status: String = "status",
});
record!(DeletePushSubscribeBody {
    endpoint: String = "endpoint",
});
record!(PostTelemetryBody {
    action: String = "action",
    workspace_id: String = "workspaceId",
});
record!(PostBrowserTicketReply {
    ticket: String = "ticket",
    expires_in: i64 = "expiresIn",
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
/// GET /api/v1/auth/config — fetchAuthConfig, fetchSignInConfig
pub fn get_auth_config() -> Request<GetAuthConfigReply> {
    Request::new(Method::GET, "/api/v1/auth/config", &[])
}
/// POST /api/v1/auth/root/login — submitRootLogin
pub fn post_auth_root_login(body: &PostAuthRootLoginBody) -> Request<PostAuthRootLoginReply> {
    Request::new(Method::POST, "/api/v1/auth/root/login", &[]).json(body)
}
/// POST /api/v1/auth/refresh — renew
pub fn post_auth_refresh() -> Request<PostAuthRefreshReply> {
    Request::new(Method::POST, "/api/v1/auth/refresh", &[])
}
/// POST /api/v1/auth/refresh/account — changeAccount
pub fn post_auth_refresh_account(
    body: &PostAuthRefreshAccountBody,
) -> Request<PostAuthRefreshAccountReply> {
    Request::new(Method::POST, "/api/v1/auth/refresh/account", &[]).json(body)
}
/// GET /api/v1/auth/user — checkAuth, fetchLicenseNotice, fetchUser
pub fn get_auth_user() -> Request<AuthenticatedUser> {
    Request::new(Method::GET, "/api/v1/auth/user", &[])
}
/// POST /api/v1/auth/logout — endSession, logout
pub fn post_auth_logout() -> Request<()> {
    Request::new(Method::POST, "/api/v1/auth/logout", &[])
}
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
/// GET /api/v1/account/settings — fetchAccountSettings
pub fn get_account_settings() -> Request<GetAccountSettingsReply> {
    Request::new(Method::GET, "/api/v1/account/settings", &[])
}
/// PUT /api/v1/account/settings — updateAccountSettings
pub fn put_account_settings(body: &PutAccountSettingsBody) -> Request<PutAccountSettingsReply> {
    Request::new(Method::PUT, "/api/v1/account/settings", &[]).json(body)
}
/// DELETE /api/v1/account — deleteAccount
pub fn delete_account(body: &DeleteAccountBody) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/account", &[]).json(body)
}
/// GET /api/v1/account/export — exportAccountData
pub fn get_account_export() -> Request<Vec<u8>> {
    Request::new(Method::GET, "/api/v1/account/export", &[]).binary()
}
/// GET /api/v1/account/import — getAccountImport
pub fn get_account_import() -> Request<AccountImportResponse> {
    Request::new(Method::GET, "/api/v1/account/import", &[])
}
/// POST /api/v1/account/import — importAccountData, importAccountText
pub fn post_account_import(bytes: Vec<u8>) -> Request<ImportResult> {
    Request::new(Method::POST, "/api/v1/account/import", &[]).upload(bytes, "application/gzip")
}
/// POST /api/v1/account/import/files/stop — stopAccountImportFiles
pub fn post_account_import_files_stop() -> Request<AccountImportResponse> {
    Request::new(Method::POST, "/api/v1/account/import/files/stop", &[])
}
/// GET /api/v1/data/{kind}/export — exportDataFile
pub fn get_data_kind_export(kind: &str) -> Request<Vec<u8>> {
    Request::new(Method::GET, "/api/v1/data/{kind}/export", &[kind]).binary()
}
/// GET /api/v1/data/{kind}/import — getDataFileImport
pub fn get_data_kind_import(kind: &str) -> Request<AccountImportResponse> {
    Request::new(Method::GET, "/api/v1/data/{kind}/import", &[kind])
}
/// POST /api/v1/data/{kind}/import — importDataFile, importDataFileText
pub fn post_data_kind_import(kind: &str, bytes: Vec<u8>) -> Request<AccountImportResponse> {
    Request::new(Method::POST, "/api/v1/data/{kind}/import", &[kind])
        .upload(bytes, "application/gzip")
}
/// GET /api/v1/account/paused-tasks — fetchPausedTasks
pub fn get_account_paused_tasks() -> Request<GetAccountPausedTasksReply> {
    Request::new(Method::GET, "/api/v1/account/paused-tasks", &[])
}
/// POST /api/v1/account/paused-tasks/start — startPausedTasks
pub fn post_account_paused_tasks_start(
    body: &PostAccountPausedTasksStartBody,
) -> Request<PostAccountPausedTasksStartReply> {
    Request::new(Method::POST, "/api/v1/account/paused-tasks/start", &[]).json(body)
}
/// GET /api/v1/account/paused-work — fetchPausedWork
pub fn get_account_paused_work() -> Request<GetAccountPausedWorkReply> {
    Request::new(Method::GET, "/api/v1/account/paused-work", &[])
}
/// POST /api/v1/account/paused-work/start — startPausedWork
pub fn post_account_paused_work_start(
    body: &PostAccountPausedWorkStartBody,
) -> Request<PostAccountPausedWorkStartReply> {
    Request::new(Method::POST, "/api/v1/account/paused-work/start", &[]).json(body)
}
/// GET /api/v1/account/presets — listAccountPresets
pub fn get_account_presets() -> Request<GetAccountPresetsReply> {
    Request::new(Method::GET, "/api/v1/account/presets", &[])
}
/// POST /api/v1/account/presets — createAccountPreset
pub fn post_account_presets(body: &PostAccountPresetsBody) -> Request<PostAccountPresetsReply> {
    Request::new(Method::POST, "/api/v1/account/presets", &[]).json(body)
}
/// PUT /api/v1/account/presets/{name} — updateAccountPreset
pub fn put_account_presets_name(
    name: &str,
    body: &PutAccountPresetsNameBody,
) -> Request<PutAccountPresetsNameReply> {
    Request::new(Method::PUT, "/api/v1/account/presets/{name}", &[name]).json(body)
}
/// DELETE /api/v1/account/presets/{name} — deleteAccountPreset
pub fn delete_account_presets_name(name: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/account/presets/{name}", &[name])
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
/// GET /api/v1/tasks — fetchGlobalTasks
pub fn get_tasks() -> Request<TaskList> {
    Request::new(Method::GET, "/api/v1/tasks", &[])
}
/// GET /api/v1/tasks/stats — fetchGlobalTaskStats
pub fn get_tasks_stats() -> Request<GetTasksStatsReply> {
    Request::new(Method::GET, "/api/v1/tasks/stats", &[])
}
/// GET /api/v1/tasks/overview — fetchTaskOverview
pub fn get_tasks_overview() -> Request<GetTasksOverviewReply> {
    Request::new(Method::GET, "/api/v1/tasks/overview", &[])
}
/// GET /api/v1/workspaces/{id}/tasks — fetchTasks
pub fn get_workspaces_id_tasks(id: &str) -> Request<TaskList> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/tasks", &[id])
}
/// POST /api/v1/workspaces/{id}/tasks — createTask
pub fn post_workspaces_id_tasks(
    id: &str,
    body: &PostWorkspacesIdTasksBody,
) -> Request<TaskEnvelope> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/tasks", &[id]).json(body)
}
/// GET /api/v1/workspaces/{id}/tasks/counts — fetchTaskCounts
pub fn get_workspaces_id_tasks_counts(id: &str) -> Request<GetWorkspacesIdTasksCountsReply> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/tasks/counts", &[id])
}
/// GET /api/v1/workspaces/{id}/tasks/{taskID} — getTask
pub fn get_workspaces_id_tasks_task_id(id: &str, task_id: &str) -> Request<TaskDetailEnvelope> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/tasks/{taskID}",
        &[id, task_id],
    )
}
/// DELETE /api/v1/workspaces/{id}/tasks/{taskID} — deleteTask
pub fn delete_workspaces_id_tasks_task_id(id: &str, task_id: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/workspaces/{id}/tasks/{taskID}",
        &[id, task_id],
    )
}
/// GET /api/v1/workspaces/{id}/tasks/{taskID}/tool-calls — listTaskToolCalls
pub fn get_workspaces_id_tasks_task_id_tool_calls(
    id: &str,
    task_id: &str,
) -> Request<GetWorkspacesIdTasksTaskIdToolCallsReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/tasks/{taskID}/tool-calls",
        &[id, task_id],
    )
}
/// GET /api/v1/workspaces/{id}/tasks/{taskID}/plan — getTaskPlan
pub fn get_workspaces_id_tasks_task_id_plan(
    id: &str,
    task_id: &str,
) -> Request<GetWorkspacesIdTasksTaskIdPlanReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/tasks/{taskID}/plan",
        &[id, task_id],
    )
}
/// GET /api/v1/workspaces/{id}/tasks/{taskID}/people — getTaskPeople
pub fn get_workspaces_id_tasks_task_id_people(
    id: &str,
    task_id: &str,
) -> Request<GetWorkspacesIdTasksTaskIdPeopleReply> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/tasks/{taskID}/people",
        &[id, task_id],
    )
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/respond — respondToTask
pub fn post_workspaces_id_tasks_task_id_respond(
    id: &str,
    task_id: &str,
    body: &PostWorkspacesIdTasksTaskIdRespondBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/respond",
        &[id, task_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/fork — forkTask
pub fn post_workspaces_id_tasks_task_id_fork(
    id: &str,
    task_id: &str,
    body: &PostWorkspacesIdTasksTaskIdForkBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/fork",
        &[id, task_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/reply — replyToTask
pub fn post_workspaces_id_tasks_task_id_reply(
    id: &str,
    task_id: &str,
    body: &PostWorkspacesIdTasksTaskIdReplyBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/reply",
        &[id, task_id],
    )
    .json(body)
}
/// PATCH /api/v1/workspaces/{id}/tasks/{taskID}/status — updateTaskStatus
pub fn patch_workspaces_id_tasks_task_id_status(
    id: &str,
    task_id: &str,
    body: &PatchWorkspacesIdTasksTaskIdStatusBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/tasks/{taskID}/status",
        &[id, task_id],
    )
    .json(body)
}
/// PATCH /api/v1/workspaces/{id}/tasks/{taskID}/order — updateTaskOrder
pub fn patch_workspaces_id_tasks_task_id_order(
    id: &str,
    task_id: &str,
    body: &PatchWorkspacesIdTasksTaskIdOrderBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/tasks/{taskID}/order",
        &[id, task_id],
    )
    .json(body)
}
/// PATCH /api/v1/workspaces/{id}/tasks/{taskID}/assignee — updateTaskAssignee
pub fn patch_workspaces_id_tasks_task_id_assignee(
    id: &str,
    task_id: &str,
    body: &PatchWorkspacesIdTasksTaskIdAssigneeBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/tasks/{taskID}/assignee",
        &[id, task_id],
    )
    .json(body)
}
/// PATCH /api/v1/workspaces/{id}/tasks/{taskID}/title — updateTaskTitle
pub fn patch_workspaces_id_tasks_task_id_title(
    id: &str,
    task_id: &str,
    body: &PatchWorkspacesIdTasksTaskIdTitleBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/tasks/{taskID}/title",
        &[id, task_id],
    )
    .json(body)
}
/// PATCH /api/v1/workspaces/{id}/tasks/{taskID}/blockers — updateTaskBlockers
pub fn patch_workspaces_id_tasks_task_id_blockers(
    id: &str,
    task_id: &str,
    body: &PatchWorkspacesIdTasksTaskIdBlockersBody,
) -> Request<PatchWorkspacesIdTasksTaskIdBlockersReply> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/tasks/{taskID}/blockers",
        &[id, task_id],
    )
    .json(body)
}
/// PATCH /api/v1/workspaces/{id}/tasks/{taskID}/workspace — moveTask
pub fn patch_workspaces_id_tasks_task_id_workspace(
    id: &str,
    task_id: &str,
    body: &PatchWorkspacesIdTasksTaskIdWorkspaceBody,
) -> Request<PatchWorkspacesIdTasksTaskIdWorkspaceReply> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/tasks/{taskID}/workspace",
        &[id, task_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/handoff — handOffTask
pub fn post_workspaces_id_tasks_task_id_handoff(
    id: &str,
    task_id: &str,
    body: &PostWorkspacesIdTasksTaskIdHandoffBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/handoff",
        &[id, task_id],
    )
    .json(body)
}
/// PATCH /api/v1/workspaces/{id}/tasks/{taskID}/allow_all — updateTaskAllowAllCommands
pub fn patch_workspaces_id_tasks_task_id_allow_all(
    id: &str,
    task_id: &str,
    body: &PatchWorkspacesIdTasksTaskIdAllowAllBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/tasks/{taskID}/allow_all",
        &[id, task_id],
    )
    .json(body)
}
/// PUT /api/v1/workspaces/{id}/tasks/{taskID}/scheduled — updateScheduledTask
pub fn put_workspaces_id_tasks_task_id_scheduled(
    id: &str,
    task_id: &str,
    body: &PutWorkspacesIdTasksTaskIdScheduledBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::PUT,
        "/api/v1/workspaces/{id}/tasks/{taskID}/scheduled",
        &[id, task_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/permission — sendPermissionVerdict
pub fn post_workspaces_id_tasks_task_id_permission(
    id: &str,
    task_id: &str,
    body: &PostWorkspacesIdTasksTaskIdPermissionBody,
) -> Request<()> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/permission",
        &[id, task_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/elicitation — respondToElicitation
pub fn post_workspaces_id_tasks_task_id_elicitation(
    id: &str,
    task_id: &str,
    body: &PostWorkspacesIdTasksTaskIdElicitationBody,
) -> Request<()> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/elicitation",
        &[id, task_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/a2ui/actions — sendA2uiAction
pub fn post_workspaces_id_tasks_task_id_a2ui_actions(
    id: &str,
    task_id: &str,
    body: &PostWorkspacesIdTasksTaskIdA2uiActionsBody,
) -> Request<TaskEnvelope> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/a2ui/actions",
        &[id, task_id],
    )
    .json(body)
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/stop — stopTask
pub fn post_workspaces_id_tasks_task_id_stop(
    id: &str,
    task_id: &str,
) -> Request<PostWorkspacesIdTasksTaskIdStopReply> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/stop",
        &[id, task_id],
    )
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/end-turn — stopTask
pub fn post_workspaces_id_tasks_task_id_end_turn(
    id: &str,
    task_id: &str,
) -> Request<PostWorkspacesIdTasksTaskIdEndTurnReply> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/end-turn",
        &[id, task_id],
    )
}
/// POST /api/v1/workspaces/{id}/tasks/{taskID}/messages/{messageID}/send — sendHeldMessage
pub fn post_workspaces_id_tasks_task_id_messages_message_id_send(
    id: &str,
    task_id: &str,
    message_id: &str,
) -> Request<PostWorkspacesIdTasksTaskIdMessagesMessageIdSendReply> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/tasks/{taskID}/messages/{messageID}/send",
        &[id, task_id, message_id],
    )
}
/// GET /api/v1/workspaces/{id}/tasks/{taskID}/attachments/{attachmentID}
pub fn get_workspaces_id_tasks_task_id_attachments_attachment_id(
    id: &str,
    task_id: &str,
    attachment_id: &str,
) -> Request<Vec<u8>> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/tasks/{taskID}/attachments/{attachmentID}",
        &[id, task_id, attachment_id],
    )
    .binary()
}
/// GET /api/v1/events — fetchEvents
pub fn get_events() -> Request<GetEventsReply> {
    Request::new(Method::GET, "/api/v1/events", &[])
}
/// POST /api/v1/events — createEvent
pub fn post_events(body: &PostEventsBody) -> Request<PostEventsReply> {
    Request::new(Method::POST, "/api/v1/events", &[]).json(body)
}
/// GET /api/v1/events/{id} — getEvent
pub fn get_events_id(id: &str) -> Request<GetEventsIdReply> {
    Request::new(Method::GET, "/api/v1/events/{id}", &[id])
}
/// PATCH /api/v1/events/{id} — updateEvent
pub fn patch_events_id(id: &str, body: &PatchEventsIdBody) -> Request<PatchEventsIdReply> {
    Request::new(Method::PATCH, "/api/v1/events/{id}", &[id]).json(body)
}
/// DELETE /api/v1/events/{id} — deleteEvent
pub fn delete_events_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/events/{id}", &[id])
}
/// GET /api/v1/events/{id}/triggers — fetchEventTriggers
pub fn get_events_id_triggers(id: &str) -> Request<GetEventsIdTriggersReply> {
    Request::new(Method::GET, "/api/v1/events/{id}/triggers", &[id])
}
/// POST /api/v1/events/{id}/triggers — createEventTrigger
pub fn post_events_id_triggers(
    id: &str,
    body: &EventTriggerInput,
) -> Request<PostEventsIdTriggersReply> {
    Request::new(Method::POST, "/api/v1/events/{id}/triggers", &[id]).json(body)
}
/// PATCH /api/v1/events/{id}/triggers/{triggerID} — updateEventTrigger
pub fn patch_events_id_triggers_trigger_id(
    id: &str,
    trigger_id: &str,
    body: &PatchEventsIdTriggersTriggerIdBody,
) -> Request<PatchEventsIdTriggersTriggerIdReply> {
    Request::new(
        Method::PATCH,
        "/api/v1/events/{id}/triggers/{triggerID}",
        &[id, trigger_id],
    )
    .json(body)
}
/// DELETE /api/v1/events/{id}/triggers/{triggerID} — deleteEventTrigger
pub fn delete_events_id_triggers_trigger_id(id: &str, trigger_id: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/events/{id}/triggers/{triggerID}",
        &[id, trigger_id],
    )
}
/// GET /api/v1/events/{id}/tasks — fetchEventTasks
pub fn get_events_id_tasks(id: &str) -> Request<GetEventsIdTasksReply> {
    Request::new(Method::GET, "/api/v1/events/{id}/tasks", &[id])
}
/// GET /api/v1/hooks — fetchAvailableHooks
pub fn get_hooks() -> Request<GetHooksReply> {
    Request::new(Method::GET, "/api/v1/hooks", &[])
}
/// POST /api/v1/hooks — uploadHook
pub fn post_hooks(bytes: Vec<u8>) -> Request<Hook> {
    Request::new(Method::POST, "/api/v1/hooks", &[]).upload(bytes, "application/wasm")
}
/// PUT /api/v1/hooks/{id} — uploadHook
pub fn put_hooks_id(id: &str, bytes: Vec<u8>) -> Request<Hook> {
    Request::new(Method::PUT, "/api/v1/hooks/{id}", &[id]).upload(bytes, "application/wasm")
}
/// DELETE /api/v1/hooks/{id} — deleteHook
pub fn delete_hooks_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/hooks/{id}", &[id])
}
/// GET /api/v1/hooks/registrations — fetchHookRegistrations
pub fn get_hooks_registrations() -> Request<GetHooksRegistrationsReply> {
    Request::new(Method::GET, "/api/v1/hooks/registrations", &[])
}
/// POST /api/v1/hooks/registrations — createHookRegistration
pub fn post_hooks_registrations(body: &HookRegistrationRequest) -> Request<HookRegistration> {
    Request::new(Method::POST, "/api/v1/hooks/registrations", &[]).json(body)
}
/// GET /api/v1/hooks/registrations/{id} — getHookRegistration
pub fn get_hooks_registrations_id(id: &str) -> Request<HookRegistration> {
    Request::new(Method::GET, "/api/v1/hooks/registrations/{id}", &[id])
}
/// PATCH /api/v1/hooks/registrations/{id} — updateHookRegistration
pub fn patch_hooks_registrations_id(
    id: &str,
    body: &HookRegistrationRequest,
) -> Request<HookRegistration> {
    Request::new(Method::PATCH, "/api/v1/hooks/registrations/{id}", &[id]).json(body)
}
/// DELETE /api/v1/hooks/registrations/{id} — deleteHookRegistration
pub fn delete_hooks_registrations_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/hooks/registrations/{id}", &[id])
}
/// POST /api/v1/hooks/registrations/{id}/rotateToken — rotateHookToken
pub fn post_hooks_registrations_id_rotate_token(id: &str) -> Request<HookRegistration> {
    Request::new(
        Method::POST,
        "/api/v1/hooks/registrations/{id}/rotateToken",
        &[id],
    )
}
/// GET /api/v1/hooks/registrations/{id}/deliveries — fetchHookDeliveries
pub fn get_hooks_registrations_id_deliveries(
    id: &str,
) -> Request<GetHooksRegistrationsIdDeliveriesReply> {
    Request::new(
        Method::GET,
        "/api/v1/hooks/registrations/{id}/deliveries",
        &[id],
    )
}
/// POST /api/v1/hooks/registrations/{id}/deliveries/{deliveryId}/replay — replayHookDelivery
pub fn post_hooks_registrations_id_deliveries_delivery_id_replay(
    id: &str,
    delivery_id: &str,
) -> Request<()> {
    Request::new(
        Method::POST,
        "/api/v1/hooks/registrations/{id}/deliveries/{deliveryId}/replay",
        &[id, delivery_id],
    )
}
/// GET /api/v1/workflows — fetchWorkflows
pub fn get_workflows() -> Request<GetWorkflowsReply> {
    Request::new(Method::GET, "/api/v1/workflows", &[])
}
/// POST /api/v1/workflows — createWorkflow
pub fn post_workflows(body: &PostWorkflowsBody) -> Request<PostWorkflowsReply> {
    Request::new(Method::POST, "/api/v1/workflows", &[]).json(body)
}
/// GET /api/v1/workflows/{id} — getWorkflow
pub fn get_workflows_id(id: &str) -> Request<GetWorkflowsIdReply> {
    Request::new(Method::GET, "/api/v1/workflows/{id}", &[id])
}
/// PATCH /api/v1/workflows/{id} — updateWorkflow
pub fn patch_workflows_id(id: &str, body: &PatchWorkflowsIdBody) -> Request<PatchWorkflowsIdReply> {
    Request::new(Method::PATCH, "/api/v1/workflows/{id}", &[id]).json(body)
}
/// DELETE /api/v1/workflows/{id} — deleteWorkflow
pub fn delete_workflows_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/workflows/{id}", &[id])
}
/// GET /api/v1/workflows/{id}/steps — fetchWorkflowSteps
pub fn get_workflows_id_steps(id: &str) -> Request<GetWorkflowsIdStepsReply> {
    Request::new(Method::GET, "/api/v1/workflows/{id}/steps", &[id])
}
/// POST /api/v1/workflows/{id}/steps — createWorkflowStep
pub fn post_workflows_id_steps(
    id: &str,
    body: &PostWorkflowsIdStepsBody,
) -> Request<PostWorkflowsIdStepsReply> {
    Request::new(Method::POST, "/api/v1/workflows/{id}/steps", &[id]).json(body)
}
/// PATCH /api/v1/workflows/{id}/steps/{stepID} — updateWorkflowStep
pub fn patch_workflows_id_steps_step_id(
    id: &str,
    step_id: &str,
    body: &PatchWorkflowsIdStepsStepIdBody,
) -> Request<PatchWorkflowsIdStepsStepIdReply> {
    Request::new(
        Method::PATCH,
        "/api/v1/workflows/{id}/steps/{stepID}",
        &[id, step_id],
    )
    .json(body)
}
/// DELETE /api/v1/workflows/{id}/steps/{stepID} — deleteWorkflowStep
pub fn delete_workflows_id_steps_step_id(id: &str, step_id: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/workflows/{id}/steps/{stepID}",
        &[id, step_id],
    )
}
/// GET /api/v1/workflows/{id}/tasks — fetchWorkflowTasks
pub fn get_workflows_id_tasks(id: &str) -> Request<TaskList> {
    Request::new(Method::GET, "/api/v1/workflows/{id}/tasks", &[id])
}
/// GET /api/v1/workflows/{id}/text — fetchWorkflowText
pub fn get_workflows_id_text(id: &str) -> Request<GetWorkflowsIdTextReply> {
    Request::new(Method::GET, "/api/v1/workflows/{id}/text", &[id])
}
/// PUT /api/v1/workflows/{id}/text — replaceWorkflowFromText
pub fn put_workflows_id_text(
    id: &str,
    body: &PutWorkflowsIdTextBody,
) -> Request<PutWorkflowsIdTextReply> {
    Request::new(Method::PUT, "/api/v1/workflows/{id}/text", &[id]).json(body)
}
/// GET /api/v1/push/vapid-public-key — fetchVAPIDPublicKey, initPushAvailability
pub fn get_push_vapid_public_key() -> Request<GetPushVapidPublicKeyReply> {
    Request::new(Method::GET, "/api/v1/push/vapid-public-key", &[])
}
/// GET /api/v1/push/subscription — usePushNotifications
pub fn get_push_subscription() -> Request<GetPushSubscriptionReply> {
    Request::new(Method::GET, "/api/v1/push/subscription", &[])
}
/// DELETE /api/v1/push/subscription — deleteSubscriptionByWorkspace
pub fn delete_push_subscription(body: &DeletePushSubscriptionBody) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/push/subscription", &[]).json(body)
}
/// POST /api/v1/push/subscribe — saveSubscription
pub fn post_push_subscribe(body: &PostPushSubscribeBody) -> Request<PostPushSubscribeReply> {
    Request::new(Method::POST, "/api/v1/push/subscribe", &[]).json(body)
}
/// DELETE /api/v1/push/subscribe — deleteSubscription
pub fn delete_push_subscribe(body: &DeletePushSubscribeBody) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/push/subscribe", &[]).json(body)
}
/// POST /api/v1/telemetry — recordTelemetry
pub fn post_telemetry(body: &PostTelemetryBody) -> Request<()> {
    Request::new(Method::POST, "/api/v1/telemetry", &[]).json(body)
}
/// POST /api/v1/browser/ticket
pub fn post_browser_ticket() -> Request<PostBrowserTicketReply> {
    Request::new(Method::POST, "/api/v1/browser/ticket", &[])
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
record!(ImportResult {
    import: AccountImport = "import",
    text: String = "text",
});
record!(AccountImport {
    id: String = "id",
    status: String = "status",
    created_at: String = "createdAt",
    finished_at: String = "finishedAt",
    counts: AccountImportCounts = "counts",
    files: AccountImportFiles = "files",
    reasons: Vec<String> = "reasons",
    notes: Vec<String> = "notes",
    add_on_notes: Vec<DataNote> = "addOnNotes",
    approval: String = "approval",
});
record!(AccountImportCounts {
    workspaces: i64 = "workspaces",
    tasks: i64 = "tasks",
    messages: i64 = "messages",
    memories: i64 = "memories",
    presets: i64 = "presets",
    pano_docs: i64 = "panoDocs",
    settings: i64 = "settings",
    events: i64 = "events",
    triggers: i64 = "triggers",
    workflows: i64 = "workflows",
    skills: i64 = "skills",
    active_triggers: Vec<String> = "activeTriggers",
    active_steps: Vec<String> = "activeSteps",
    add_ons: Vec<AccountImportAddOnCount> = "addOns",
    schedules: Vec<String> = "schedules",
    active_trigger_texts: Vec<String> = "activeTriggerTexts",
    active_step_texts: Vec<String> = "activeStepTexts",
    schedule_texts: Vec<String> = "scheduleTexts",
    schedule_times: Vec<String> = "scheduleTimes",
    completed_tasks: Vec<String> = "completedTasks",
    completed_task_texts: Vec<String> = "completedTaskTexts",
    completed_workspaces: Vec<String> = "completedWorkspaces",
    shown: Vec<AccountImportList> = "shown",
    agent_texts: Vec<AccountImportText> = "agentTexts",
    held_back: String = "heldBack",
    files: AccountImportFileCounts = "files",
    unchanged: i64 = "unchanged",
    skipped: Vec<String> = "skipped",
});
record!(AccountImportAddOnCount {
    label: String = "label",
    count: i64 = "count",
});
record!(AccountImportList {
    label: String = "label",
    items: Vec<String> = "items",
});
record!(AccountImportText {
    kind: String = "kind",
    title: String = "title",
    text: String = "text",
});
record!(AccountImportFileCounts {
    fetch: i64 = "fetch",
    from: Vec<String> = "from",
    left: Vec<String> = "left",
});
record!(AccountImportFiles {
    waiting: i64 = "waiting",
    r#in: i64 = "in",
    missing: Vec<AccountImportFilesMissing> = "missing",
});
record!(AccountImportFilesMissing {
    host: String = "host",
    why: String = "why",
    files: i64 = "files",
    names: Vec<String> = "names",
});
record!(DataNote {
    text: String = "text",
    link: String = "link",
    link_text: String = "linkText",
});
record!(MaintenanceNotice {
    active: bool = "active",
    message: String = "message",
    ends_at: String = "endsAt",
});
record!(ListMachinesResponse {
    machines: Vec<MachineView> = "machines",
});
record!(MachineView {
    id: String = "id",
    name: String = "name",
    hostname: String = "hostname",
    os: String = "os",
    arch: String = "arch",
    version: String = "version",
    enabled: bool = "enabled",
    online: bool = "online",
    last_seen_at: String = "lastSeenAt",
    created_at: String = "createdAt",
    available_version: String = "availableVersion",
    credential_stale: bool = "credentialStale",
    needs_confirmation: bool = "needsConfirmation",
    token_not_kept: bool = "tokenNotKept",
    connected_from: String = "connectedFrom",
    connected_since: String = "connectedSince",
    will_need_confirmation: bool = "willNeedConfirmation",
    needs_update: bool = "needsUpdate",
    sessions: i64 = "sessions",
    max_sessions: i64 = "maxSessions",
    session_limit: i64 = "sessionLimit",
    session_ceiling: i64 = "sessionCeiling",
    session_limit_from: String = "sessionLimitFrom",
    metrics: MachineMetricsView = "metrics",
    agents: Vec<AgentState> = "agents",
});
record!(MachineMetricsView {
    mem_total: i64 = "memTotal",
    mem_available: i64 = "memAvailable",
    cpu_percent: f64 = "cpuPercent",
    load_avg: Vec<f64> = "loadAvg",
    uptime_sec: i64 = "uptimeSec",
    disks: Vec<MachineDiskView> = "disks",
    reported_at: String = "reportedAt",
});
record!(MachineDiskView {
    mount: String = "mount",
    total: i64 = "total",
    free: i64 = "free",
});
record!(AgentState {
    state: String = "state",
    paused_until: String = "pausedUntil",
    machine_id: String = "machineId",
    model: String = "model",
    task_id: String = "taskId",
    last_activity_at: String = "lastActivityAt",
    no_answer_since: String = "noAnswerSince",
    terminal: AgentTerminal = "terminal",
});
record!(AgentTerminal {
    note: String = "note",
    question: String = "question",
    last_screen: String = "lastScreen",
    last_screen_at: String = "lastScreenAt",
});
record!(GetMachineResponse {
    machine: MachineView = "machine",
});
record!(UpdateMachineResponse {
    machine: MachineView = "machine",
});
record!(MachineChanges {
    name: String = "name",
    enabled: bool = "enabled",
    max_sessions: i64 = "maxSessions",
});
record!(CreateEnrolmentCodeResponse {
    code: String = "code",
    expires_at: String = "expiresAt",
});
record!(Operation {
    status: String = "status",
});
record!(RestartMachine {
    version: String = "version",
});
record!(MachineConfirmation {
    connected_from: String = "connectedFrom",
});
record!(ListSessionsResponse {
    sessions: Vec<SessionView> = "sessions",
});
record!(SessionView {
    id: String = "id",
    machine_id: String = "machineId",
    machine_name: String = "machineName",
    workspace_id: String = "workspaceId",
    workspace_name: String = "workspaceName",
    kind: String = "kind",
    agent: String = "agent",
    model: String = "model",
    effort: String = "effort",
    asking: bool = "asking",
    status: String = "status",
    exit_code: i64 = "exitCode",
    restored: bool = "restored",
    cols: i64 = "cols",
    rows: i64 = "rows",
    started_at: String = "startedAt",
    ended_at: String = "endedAt",
    created_at: String = "createdAt",
});
record!(AcpAgents {
    agents: Vec<Value> = "agents",
});
record!(MachineCustomAgents {
    agents: Vec<MachineCustomAgent> = "agents",
    unavailable: String = "unavailable",
    error: String = "error",
});
record!(MachineCustomAgent {
    id: String = "id",
    name: String = "name",
    command: Vec<String> = "command",
});
record!(SaveMachineCustomAgentRequest {
    name: String = "name",
    command: Vec<String> = "command",
});
record!(MachineAcpGateway {
    program: String = "program",
    default: String = "default",
    unavailable: String = "unavailable",
    error: String = "error",
});
record!(SetMachineAcpGatewayRequest {
    program: String = "program",
});
record!(AgentSignIn {
    agent: String = "agent",
    ways: Vec<AgentSignInWay> = "ways",
});
record!(AgentSignInWay {
    id: String = "id",
    kind: String = "kind",
    name: String = "name",
    key_label: String = "keyLabel",
    key_link: String = "keyLink",
    saved: bool = "saved",
});
record!(SaveAgentKeyRequest {
    agent: String = "agent",
    way: String = "way",
    key: String = "key",
});
record!(AcpRegistryAgents {
    agents: Vec<AcpRegistryAgent> = "agents",
});
record!(AcpRegistryAgent {
    id: String = "id",
    name: String = "name",
    version: String = "version",
    description: String = "description",
    runtimes: Vec<String> = "runtimes",
});
record!(WorkspaceSessionResponse {
    session: SessionView = "session",
    sessions: Vec<SessionView> = "sessions",
});
record!(CreateSessionResponse {
    session: SessionView = "session",
});
record!(LaunchAgent {
    machine_id: String = "machineId",
    kind: String = "kind",
    model: String = "model",
    effort: String = "effort",
    autocompact: String = "autocompact",
    agent: String = "agent",
    mode: String = "mode",
    allow_unverified: bool = "allowUnverified",
    acp_version: String = "acpVersion",
    cols: i64 = "cols",
    rows: i64 = "rows",
});
record!(AcpModels {
    models: Vec<Value> = "models",
});
record!(StartAgentSignInRequest {
    machine_id: String = "machineId",
    agent: String = "agent",
    way: String = "way",
    allow_unverified: bool = "allowUnverified",
    cols: i64 = "cols",
    rows: i64 = "rows",
});
record!(GetSessionResponse {
    session: SessionView = "session",
});
record!(TerminalSize {
    rows: i64 = "rows",
    cols: i64 = "cols",
});
record!(TerminalTicketResponse {
    ticket: String = "ticket",
    expires_in: i64 = "expiresIn",
});
record!(AdminAuthConfig {
    oidc: AdminOIDCButton = "oidc",
    closed: bool = "closed",
});
record!(AdminOIDCButton {
    name: String = "name",
    icon: String = "icon",
});
record!(LoginResult {
    token: String = "token",
    status: String = "status",
});
record!(AdminSignIn {
    root_token: String = "rootToken",
});
record!(AdminSession {
    id: String = "id",
    role: String = "role",
    addons: Vec<String> = "addons",
});
record!(ListAppAdminsResponse {
    admins: Vec<AppAdmin> = "admins",
});
record!(AppAdmin {
    id: String = "id",
    email: String = "email",
    last_signed_in_at: String = "lastSignedInAt",
    created_at: String = "createdAt",
    deleted_at: String = "deletedAt",
});
record!(CreateAppAdminRequest {
    email: String = "email",
});
record!(AdminOIDC {
    enabled: bool = "enabled",
    name: String = "name",
    issuer: String = "issuer",
    client_id: String = "clientId",
    has_client_secret: bool = "hasClientSecret",
    scopes: String = "scopes",
    icon: String = "icon",
    callback_urls: Vec<String> = "callbackUrls",
});
record!(UpdateAdminOIDCRequest {
    enabled: bool = "enabled",
    name: String = "name",
    issuer: String = "issuer",
    client_id: String = "clientId",
    client_secret: String = "clientSecret",
    scopes: String = "scopes",
    icon: String = "icon",
});
record!(MaintenanceStatus {
    phase: String = "phase",
    message: String = "message",
    ends_at: String = "endsAt",
    started_at: String = "startedAt",
    on_at: String = "onAt",
    quiet: bool = "quiet",
    unguarded: Vec<String> = "unguarded",
    waiting_for: String = "waitingFor",
    problem: String = "problem",
    servers: Vec<MaintenanceServer> = "servers",
    open_tables: Vec<String> = "openTables",
});
record!(MaintenanceServer {
    name: String = "name",
    drained: bool = "drained",
});
record!(MaintenanceChange {
    message: String = "message",
    ends_at: String = "endsAt",
});
record!(ListHooksResponse {
    hooks: Vec<Hook> = "hooks",
});
record!(SetHookEnabledRequest {
    enabled: bool = "enabled",
});
record!(ListAppConfigurationsResponse {
    configurations: Vec<AppConfiguration> = "configurations",
});
record!(AppConfiguration {
    key: String = "key",
    value: Value = "value",
    revision: String = "revision",
    secrets_renewed: Vec<String> = "secretsRenewed",
    unused_accounts: i64 = "unusedAccounts",
    published_encryption_key: bool = "publishedEncryptionKey",
    env: Value = "env",
    app_url: String = "appUrl",
    sign_in_urls: Vec<String> = "signInUrls",
    default_base_url: String = "defaultBaseUrl",
    waits_for_restart: Vec<String> = "waitsForRestart",
    addon: AppConfigurationAddOn = "addon",
});
record!(AppConfigurationAddOn {
    name: String = "name",
    license: String = "license",
    license_url: String = "licenseUrl",
    license_email: String = "licenseEmail",
    license_subject: String = "licenseSubject",
    license_field: String = "licenseField",
    server_licensed: bool = "serverLicensed",
    enabled_env: String = "enabledEnv",
    off_reason: String = "offReason",
});
record!(EditConfiguration {
    configuration: AppConfiguration = "configuration",
    revision: i64 = "revision",
});
record!(UpdateAppConfigurationRequest {
    value: Value = "value",
    revision: String = "revision",
    reason: String = "reason",
});
record!(ListAppConfigurationHistoriesResponse {
    current_version: i64 = "currentVersion",
    histories: Vec<AppConfigurationHistory> = "histories",
});
record!(AppConfigurationHistory {
    version: i64 = "version",
    overridden_at: String = "overriddenAt",
    overridden_by: String = "overriddenBy",
    override_reason: String = "overrideReason",
});
record!(RollbackAppConfigurationRequest {
    reason: String = "reason",
});
record!(AdminMailStatus {
    set_up: bool = "setUp",
    failing_since: String = "failingSince",
    last_failed_at: String = "lastFailedAt",
    reason: String = "reason",
    test_address: String = "testAddress",
});
record!(SendTestEmailResponse {
    sent_to: String = "sentTo",
});
record!(SendTestEmailRequest { to: String = "to" });
record!(AdminMailings {
    set_up: bool = "setUp",
    test_address: String = "testAddress",
    recipients: i64 = "recipients",
    news_recipients: i64 = "newsRecipients",
    per_minute: i64 = "perMinute",
    mailings: Vec<AdminMailing> = "mailings",
});
record!(AdminMailing {
    id: String = "id",
    kind: String = "kind",
    subject: String = "subject",
    started_at: String = "startedAt",
    stopped_at: String = "stoppedAt",
    recipients: i64 = "recipients",
    sent: i64 = "sent",
    open: i64 = "open",
    sending: i64 = "sending",
    failed: i64 = "failed",
    unsure: i64 = "unsure",
});
record!(AdminMailingPreview {
    subject: String = "subject",
    text: String = "text",
    html: String = "html",
});
record!(AdminMailingText {
    kind: String = "kind",
    subject: String = "subject",
    body: String = "body",
});
record!(AdminMailingTested {
    id: String = "id",
    sent_to: String = "sentTo",
    recipients: i64 = "recipients",
});
record!(AdminMailingTestRequest { to: String = "to" });
record!(AdminMailingRate {
    per_minute: i64 = "perMinute",
});
record!(AdminCluster {
    this: AdminClusterSelf = "self",
    now: String = "now",
    instances: Vec<AdminClusterInstance> = "instances",
    settings: AdminClusterSettings = "settings",
});
record!(AdminClusterSelf {
    instance_id: String = "instanceId",
    upstream_addr: String = "upstreamAddr",
    internal_addr: String = "internalAddr",
    started_at: String = "startedAt",
    node: AdminClusterNode = "node",
});
record!(AdminClusterNode {
    number: i64 = "number",
    holder: String = "holder",
    pinned: bool = "pinned",
});
record!(AdminClusterInstance {
    id: String = "id",
    upstream_addr: String = "upstreamAddr",
    started_at: String = "startedAt",
    last_seen: String = "lastSeen",
    draining: bool = "draining",
    this: bool = "self",
});
record!(AdminClusterSettings {
    secret_set: bool = "secretSet",
    secret_previous_set: bool = "secretPreviousSet",
    trusted_proxies: Vec<String> = "trustedProxies",
    stores: Vec<AdminClusterStore> = "stores",
});
record!(AdminClusterStore {
    name: String = "name",
    storage: String = "storage",
});
record!(LicenseStatus {
    edition: String = "edition",
    setup_required: bool = "setupRequired",
    status: String = "status",
    reason: String = "reason",
    locked: bool = "locked",
    locks_at: String = "locksAt",
    key: LicenseKey = "key",
    accounts: i64 = "accounts",
});
record!(LicenseKey {
    r#type: String = "type",
    server_name: String = "serverName",
    subject: String = "subject",
    addons: Vec<String> = "addons",
    max_users: i64 = "maxUsers",
    max_running_agents_per_user: i64 = "maxRunningAgentsPerUser",
    expires_at: String = "expiresAt",
});
record!(UploadLoginIconResponse {
    url: String = "url",
});
record!(OrganizationResponse {
    organization: Organization = "organization",
    account_id: String = "accountId",
});
record!(Organization {
    id: String = "id",
    name: String = "name",
    unnamed: bool = "unnamed",
    plan: String = "plan",
    license_type: String = "licenseType",
    invite_people: bool = "invitePeople",
    people: i64 = "people",
    invited: i64 = "invited",
    seats: i64 = "seats",
    seats_unknown: bool = "seatsUnknown",
    ordered: i64 = "ordered",
    plans_url: String = "plansUrl",
    members: Vec<Member> = "members",
    deletable: bool = "deletable",
});
record!(Member {
    user_id: String = "userId",
    name: String = "name",
    email: String = "email",
    picture: String = "picture",
    role: String = "role",
    founder: bool = "founder",
    joined_at: String = "joinedAt",
});
record!(CreateRequest {
    name: String = "name",
});
record!(RenameRequest {
    name: String = "name",
});
record!(DeleteRequest {
    name: String = "name",
});
record!(WorkplacesResponse {
    accounts: Vec<Workplace> = "accounts",
    can_create: bool = "canCreate",
    unsubscribed: Unsubscribed = "unsubscribed",
});
record!(Workplace {
    account_id: String = "accountId",
    name: String = "name",
    role: String = "role",
    founder: bool = "founder",
});
record!(Unsubscribed {
    account_id: String = "accountId",
    name: String = "name",
    url: String = "url",
});
record!(RoleRequest {
    role: String = "role",
});
record!(InvitationsResponse {
    invite_people: bool = "invitePeople",
    people: i64 = "people",
    seats: i64 = "seats",
    invitations: Vec<Invitation> = "invitations",
});
record!(Invitation {
    id: String = "id",
    email: String = "email",
    role: String = "role",
    invited_by: String = "invitedBy",
    created_at: String = "createdAt",
    expires_at: String = "expiresAt",
});
record!(InvitationResponse {
    invitation: Invitation = "invitation",
    link: String = "link",
});
record!(InviteRequest {
    email: String = "email",
    role: String = "role",
});
record!(InvitedListResponse {
    invitations: Vec<Invited> = "invitations",
});
record!(Invited {
    id: String = "id",
    organization_name: String = "organizationName",
    invited_by_name: String = "invitedByName",
    role: String = "role",
    email: String = "email",
    expires_at: String = "expiresAt",
});
record!(InvitedResponse {
    invitation: Invited = "invitation",
    email_matches: bool = "emailMatches",
});
record!(TokenRequest {
    token: String = "token",
});
record!(AcceptedResponse {
    account_id: String = "accountId",
});
record!(IssueKeyResponse {
    issue_key: String = "issueKey",
});
record!(SetIssueKeyRequest {
    issue_key: String = "issueKey",
});
record!(SearchProjectsResponse {
    projects: Vec<Project> = "projects",
    next_cursor: String = "nextCursor",
    caps: ProjectTeamCaps = "caps",
});
record!(Project {
    id: String = "id",
    team_id: String = "teamId",
    name: String = "name",
    summary: String = "summary",
    description: String = "description",
    icon: String = "icon",
    color: String = "color",
    status: String = "status",
    priority: String = "priority",
    lead: TeamOwner = "lead",
    start_date: String = "startDate",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
    created_by: TeamOwner = "createdBy",
    created_by_workspace_id: String = "createdByWorkspaceId",
    version: i64 = "version",
    counts: Value = "counts",
    progress: ProjectProgress = "progress",
    working: ProjectPeople = "working",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(ProjectProgress {
    completed: i64 = "completed",
    total: i64 = "total",
    rejected: i64 = "rejected",
});
record!(ProjectPeople {
    people: Vec<TeamOwner> = "people",
    total: i64 = "total",
});
record!(ProjectTeamCaps {
    max_projects: i64 = "maxProjects",
    max_active_projects: i64 = "maxActiveProjects",
    project_count: i64 = "projectCount",
    active_project_count: i64 = "activeProjectCount",
});
record!(ProjectResponse {
    project: Project = "project",
    milestones: Vec<ProjectMilestone> = "milestones",
    links: Vec<ProjectLink> = "links",
    workspaces: Vec<ProjectWorkspace> = "workspaces",
    caps: ProjectCaps = "caps",
});
record!(ProjectMilestone {
    id: String = "id",
    project_id: String = "projectId",
    name: String = "name",
    description: String = "description",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
    version: i64 = "version",
    done: i64 = "done",
    total: i64 = "total",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(ProjectLink {
    id: String = "id",
    project_id: String = "projectId",
    kind: String = "kind",
    provider: String = "provider",
    url: String = "url",
    doc_id: String = "docId",
    title: String = "title",
    added_by: TeamOwner = "addedBy",
    by_workspace_id: String = "byWorkspaceId",
    created_at: String = "createdAt",
});
record!(ProjectWorkspace {
    project_id: String = "projectId",
    workspace_id: String = "workspaceId",
    name: String = "name",
    team_workspace_id: String = "teamWorkspaceId",
    shared_name: String = "sharedName",
    owner: TeamOwner = "owner",
    created_at: String = "createdAt",
});
record!(ProjectCaps {
    max_milestones: i64 = "maxMilestones",
    max_links: i64 = "maxLinks",
    max_workspaces: i64 = "maxWorkspaces",
    max_issues: i64 = "maxIssues",
    max_links_per_issue: i64 = "maxLinksPerIssue",
    max_blockers_per_issue: i64 = "maxBlockersPerIssue",
});
record!(ProjectRequest {
    version: i64 = "version",
    name: String = "name",
    summary: String = "summary",
    description: String = "description",
    icon: String = "icon",
    color: String = "color",
    status: String = "status",
    priority: String = "priority",
    lead_user_id: String = "leadUserId",
    start_date: String = "startDate",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
    issue_key: String = "issueKey",
    team_version: i64 = "teamVersion",
});
record!(MilestoneRequest {
    version: i64 = "version",
    name: String = "name",
    description: String = "description",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
});
record!(ProjectLinkRequest {
    url: String = "url",
    doc_id: String = "docId",
    title: String = "title",
});
record!(ProjectWorkspaceRequest {
    workspace_id: String = "workspaceId",
});
record!(SearchIssuesResponse {
    issues: Vec<Issue> = "issues",
    next_cursor: String = "nextCursor",
});
record!(Issue {
    id: String = "id",
    team_id: String = "teamId",
    number: i64 = "number",
    identifier: String = "identifier",
    project_id: String = "projectId",
    project_name: String = "projectName",
    milestone_id: String = "milestoneId",
    milestone_name: String = "milestoneName",
    parent_id: String = "parentId",
    title: String = "title",
    description: String = "description",
    status: String = "status",
    status_by_hand: bool = "statusByHand",
    priority: String = "priority",
    sort_order: f64 = "sortOrder",
    created_by: TeamOwner = "createdBy",
    created_by_workspace_id: String = "createdByWorkspaceId",
    trigger_id: String = "triggerId",
    task_id: String = "taskId",
    task_status: String = "taskStatus",
    workspace: IssueWorkspace = "workspace",
    assignee: TeamOwner = "assignee",
    worker: TeamOwner = "worker",
    agent: String = "agent",
    due_date: String = "dueDate",
    started_at: String = "startedAt",
    completed_at: String = "completedAt",
    sub_issues: i64 = "subIssues",
    sub_issues_completed: i64 = "subIssuesCompleted",
    tasks: i64 = "tasks",
    tasks_completed: i64 = "tasksCompleted",
    tasks_rejected: i64 = "tasksRejected",
    blocked_by_open: i64 = "blockedByOpen",
    open_blockers: Vec<String> = "openBlockers",
    version: i64 = "version",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(IssueWorkspace {
    workspace_id: String = "workspaceId",
    team_workspace_id: String = "teamWorkspaceId",
    name: String = "name",
});
record!(IssueResponse {
    issue: Issue = "issue",
    parent: Issue = "parent",
    sub_issues: Vec<Issue> = "subIssues",
    tasks: Vec<IssueTask> = "tasks",
    links: Vec<IssueLink> = "links",
    blocked_by: Vec<IssueBlocker> = "blockedBy",
    blocks: Vec<IssueBlocker> = "blocks",
});
record!(IssueTask {
    task_id: String = "taskId",
    title: String = "title",
    status: String = "status",
    owner: TeamOwner = "owner",
    workspace: IssueWorkspace = "workspace",
    agent: String = "agent",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(IssueLink {
    id: String = "id",
    issue_id: String = "issueId",
    kind: String = "kind",
    provider: String = "provider",
    url: String = "url",
    doc_id: String = "docId",
    task_id: String = "taskId",
    title: String = "title",
    source: String = "source",
    from_task_id: String = "fromTaskId",
    from_task_title: String = "fromTaskTitle",
    added_by: TeamOwner = "addedBy",
    by_workspace_id: String = "byWorkspaceId",
    agent: String = "agent",
    workspace: String = "workspace",
    created_at: String = "createdAt",
});
record!(IssueBlocker {
    id: String = "id",
    identifier: String = "identifier",
    title: String = "title",
    status: String = "status",
    project_id: String = "projectId",
});
record!(IssueRequest {
    version: i64 = "version",
    title: String = "title",
    description: String = "description",
    status: String = "status",
    priority: String = "priority",
    project_id: String = "projectId",
    milestone_id: String = "milestoneId",
    parent_id: String = "parentId",
    assignee_user_id: String = "assigneeUserId",
    due_date: String = "dueDate",
    sort_order: f64 = "sortOrder",
});
record!(WorkOnIssueResponse {
    issue: IssueResponse = "issue",
    task: TeamTask = "task",
    workspace: TeamWorkspace = "workspace",
    mapped_workspace_id: String = "mappedWorkspaceId",
    open_blockers: Vec<IssueBlocker> = "openBlockers",
});
record!(WorkOnIssueRequest {
    workspace_id: String = "workspaceId",
    assignee: String = "assignee",
    allow_all_commands: bool = "allowAllCommands",
    clear_context: bool = "clearContext",
    chosen_agent: String = "chosenAgent",
    chosen_model: String = "chosenModel",
    chosen_effort: String = "chosenEffort",
    title: String = "title",
    body: String = "body",
});
record!(IssueLinkRequest {
    url: String = "url",
    title: String = "title",
    doc_id: String = "docId",
});
record!(IssueBlockerRequest {
    blocker_id: String = "blockerId",
});
record!(IssueHistoryResponse {
    activities: Vec<IssueActivity> = "activities",
    next_cursor: String = "nextCursor",
});
record!(IssueActivity {
    id: String = "id",
    issue_id: String = "issueId",
    action: String = "action",
    actor: TeamOwner = "actor",
    by_workspace_id: String = "byWorkspaceId",
    agent: String = "agent",
    from_id: String = "fromId",
    to_id: String = "toId",
    from: String = "from",
    to: String = "to",
    task_id: String = "taskId",
    task_title: String = "taskTitle",
    workspace: String = "workspace",
    link_id: String = "linkId",
    link_kind: String = "linkKind",
    link_title: String = "linkTitle",
    link_url: String = "linkUrl",
    created_at: String = "createdAt",
});
record!(WebhookEventTypesResponse {
    event_types: Vec<WebhookEventType> = "eventTypes",
});
record!(WebhookEventType {
    r#type: String = "type",
    description: String = "description",
});
record!(ListWebhooksResponse {
    webhooks: Vec<Webhook> = "webhooks",
});
record!(Webhook {
    id: String = "id",
    workspace_id: String = "workspaceId",
    url: String = "url",
    description: String = "description",
    events: Vec<String> = "events",
    enabled: bool = "enabled",
    disabled_reason: String = "disabledReason",
    failing_since: String = "failingSince",
    last_delivery_at: String = "lastDeliveryAt",
    last_status: String = "lastStatus",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
    secret: String = "secret",
    previous_secret_expires_at: String = "previousSecretExpiresAt",
});
record!(WebhookResponse {
    webhook: Webhook = "webhook",
});
record!(WebhookRequest {
    url: String = "url",
    description: String = "description",
    events: Vec<String> = "events",
    enabled: bool = "enabled",
});
record!(WebhookTest {
    delivery: WebhookDelivery = "delivery",
});
record!(WebhookDelivery {
    id: String = "id",
    message_id: String = "messageId",
    event_type: String = "eventType",
    status: i64 = "status",
    created_at: String = "createdAt",
});
record!(ListWebhookDeliveriesResponse {
    deliveries: Vec<WebhookDelivery> = "deliveries",
});
record!(LimitEntry {
    deletes_from: String = "deletesFrom",
    kind: String = "kind",
    value: String = "value",
});
record!(LimitCategory {
    title: String = "title",
    help: String = "help",
});
record!(LimitKind {
    key: String = "key",
    label: String = "label",
    help: String = "help",
    unit: String = "unit",
    category: LimitCategory = "category",
    least: i64 = "least",
    deletes: bool = "deletes",
});
record!(LimitPlan {
    id:i64 = "id",
    name:String = "name",
    agents_included:i64 = "agentsIncluded",
    limits:Vec<LimitEntry> = "limits",
});
record!(LimitDefaultsResponse {
    defaults: Vec<LimitEntry> = "defaults",
    kinds: Vec<LimitKind> = "kinds",
    plans: Vec<LimitPlan> = "plans",
    plans_away: bool = "plansAway",
});
record!(Plan {
    id: i64 = "id",
    name: String = "name",
    description: String = "description",
    state: String = "state",
    position: i64 = "position",
    trial_days: i64 = "trialDays",
    agents_included: i64 = "agentsIncluded",
    agents_most: i64 = "agentsMost",
    seat_month: i64 = "seatMonth",
    seat_year: i64 = "seatYear",
    agent_month: i64 = "agentMonth",
    agent_year: i64 = "agentYear",
    revision: i64 = "revision",
    warned: i64 = "warned",
    organizations: i64 = "organizations",
    missing: bool = "missing",
});
record!(LimitSaveDefaultsRequest {
    changes: Vec<LimitChange> = "changes",
});
record!(LimitChange {
    kind: String = "kind",
    value: String = "value",
    was: String = "was",
});
record!(LimitPreviewResponse {
    shorter: bool = "shorter",
    days: i64 = "days",
    tasks: i64 = "tasks",
    all: bool = "all",
    plans_away: bool = "plansAway",
});
record!(LimitPlanLimitsResponse {
    limits: Vec<LimitEntry> = "limits",
    kinds: Vec<LimitKind> = "kinds",
});
record!(LimitImpactResponse {
    organizations: i64 = "organizations",
    over: Value = "over",
    all: bool = "all",
});
record!(PlansResponse {
    plans: Vec<Plan> = "plans",
    lacks: String = "lacks",
    undecided: i64 = "undecided",
    reopened: i64 = "reopened",
    waiting: i64 = "waiting",
    unknown_price: i64 = "unknownPrice",
    canceled: i64 = "canceled",
    deletes: bool = "deletes",
    free_ends_at: String = "freeEndsAt",
    free_ending: i64 = "freeEnding",
    free_ends_for_all: bool = "freeEndsForAll",
});
record!(DecideResponse {
    decided: i64 = "decided",
});
record!(DecideRequest {
    free: bool = "free",
    selling: bool = "selling",
});
record!(CanceledResponse {
    organizations: Vec<CanceledOrganization> = "organizations",
    count: i64 = "count",
    deletes: bool = "deletes",
});
record!(CanceledOrganization {
    id: String = "id",
    name: String = "name",
    admins: Vec<String> = "admins",
    ended_at: String = "endedAt",
    deletes_at: String = "deletesAt",
    would_delete_at: String = "wouldDeleteAt",
    confirmed: bool = "confirmed",
    deleted_at: String = "deletedAt",
});
record!(ContentsResponse {
    workspaces: i64 = "workspaces",
    tasks: i64 = "tasks",
    files: i64 = "files",
    others: i64 = "others",
});
record!(FreePlanResponse {
    organizations: i64 = "organizations",
    kept: i64 = "kept",
    endings: Vec<FreeEnding> = "endings",
    ended: Vec<FreeEnding> = "ended",
    deleted: i64 = "deleted",
    mail: bool = "mail",
    selling: bool = "selling",
});
record!(FreeEnding {
    ends_at: String = "endsAt",
    deletes_at: String = "deletesAt",
    organizations: i64 = "organizations",
    untold: i64 = "untold",
});
record!(EndFreeResponse {
    changed: i64 = "changed",
});
record!(EndFreeRequest {
    ends_at: String = "endsAt",
    deletes_at: String = "deletesAt",
    organization_id: String = "organizationId",
    was: String = "was",
    was_deletes: String = "wasDeletes",
});
record!(DeleteFreeRequest {
    deletes_at: String = "deletesAt",
    was: String = "was",
});
record!(KeepFreeRequest {
    organization_id: String = "organizationId",
    keep: bool = "keep",
});
record!(FreeListResponse {
    organizations: Vec<FreeOrganization> = "organizations",
    count: i64 = "count",
});
record!(FreeOrganization {
    id: String = "id",
    name: String = "name",
    admins: Vec<String> = "admins",
    status: String = "status",
    kept: bool = "kept",
    ends_at: String = "endsAt",
    deletes_at: String = "deletesAt",
    deleted_at: String = "deletedAt",
});
record!(FindResponse {
    organizations: Vec<FreeOrganization> = "organizations",
});
record!(FindRequest {
    email: String = "email",
});
record!(Billing {
    status: String = "status",
    organization_id: String = "organizationId",
    plan: Offer = "plan",
    period: String = "period",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
    people: i64 = "people",
    invited: i64 = "invited",
    seats_most: i64 = "seatsMost",
    trial_used: bool = "trialUsed",
    trial_elsewhere: bool = "trialElsewhere",
    can_subscribe: bool = "canSubscribe",
    has_customer: bool = "hasCustomer",
    billed: bool = "billed",
    paid_until: String = "paidUntil",
    ends_at: String = "endsAt",
    ended_at: String = "endedAt",
    deletes_at: String = "deletesAt",
    deleted_at: String = "deletedAt",
    free_ends_at: String = "freeEndsAt",
    pending_until: String = "pendingUntil",
    changing: bool = "changing",
    seats_unknown: bool = "seatsUnknown",
    ordered: i64 = "ordered",
    closed: bool = "closed",
    unknown_price: bool = "unknownPrice",
    seat_amount: i64 = "seatAmount",
    agent_amount: i64 = "agentAmount",
    adds_tax: bool = "addsTax",
    promotion_codes: bool = "promotionCodes",
    terms: Terms = "terms",
    refunds: String = "refunds",
    renewals: Value = "renewals",
    next: Next = "next",
    offers: Vec<Offer> = "offers",
    british: bool = "british",
    active_agents: i64 = "activeAgents",
});
record!(Offer {
    id: i64 = "id",
    name: String = "name",
    description: String = "description",
    trial_days: i64 = "trialDays",
    agents_included: i64 = "agentsIncluded",
    agents_most: i64 = "agentsMost",
    seat_month: i64 = "seatMonth",
    seat_year: i64 = "seatYear",
    agent_month: i64 = "agentMonth",
    agent_year: i64 = "agentYear",
    limits: Value = "limits",
    promises: Value = "promises",
});
record!(Terms {
    url: String = "url",
    version: String = "version",
});
record!(Next {
    from: String = "from",
    price_id: String = "priceId",
    plan: Offer = "plan",
    period: String = "period",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
});
record!(Page {
    url: String = "url",
});
record!(Order {
    plan_id: i64 = "planId",
    period: String = "period",
    seats: i64 = "seats",
    seat_amount: i64 = "seatAmount",
    agent_amount: i64 = "agentAmount",
    trial_days: i64 = "trialDays",
    plan_name: String = "planName",
    adds_tax: bool = "addsTax",
    terms: Terms = "terms",
    refunds: String = "refunds",
    agrees_to_renew: bool = "agreesToRenew",
    renewal: String = "renewal",
    knows_deleted: bool = "knowsDeleted",
    reminders_shown: String = "remindersShown",
});
record!(Payment {
    amount: i64 = "amount",
    taxed: bool = "taxed",
    currency: String = "currency",
    on_its_way: bool = "onItsWay",
    discounted: bool = "discounted",
});
record!(Quote {
    at_once: bool = "atOnce",
    due: i64 = "due",
    due_taxed: bool = "dueTaxed",
    due_total: i64 = "dueTotal",
    at: String = "at",
    recurring: i64 = "recurring",
    recurring_taxed: bool = "recurringTaxed",
    recurring_total: i64 = "recurringTotal",
    from: String = "from",
    seats: i64 = "seats",
    people: i64 = "people",
    invited: i64 = "invited",
    agent_amount: i64 = "agentAmount",
    revision: i64 = "revision",
    discounted: bool = "discounted",
});
record!(Change {
    plan_id: i64 = "planId",
    period: String = "period",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
    quote: Quote = "quote",
});
record!(Changed {
    pay_url: String = "payUrl",
});
record!(Waiting {
    pending_until: String = "pendingUntil",
    from: String = "from",
    price_id: String = "priceId",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
});
record!(Founded {
    subscriptions: Vec<FoundedSubscription> = "subscriptions",
});
record!(FoundedSubscription {
    organization_id: String = "organizationId",
    name: String = "name",
    standing: String = "standing",
    trial: bool = "trial",
    until: String = "until",
    waits: bool = "waits",
    data_days: i64 = "dataDays",
});
record!(CanceledFounded {
    until: String = "until",
});
record!(CancelFounded {
    until: String = "until",
});

/// GET /api/v1/maintenance — fetchMaintenance
pub fn get_maintenance() -> Request<MaintenanceNotice> {
    Request::new(Method::GET, "/api/v1/maintenance", &[])
}
/// GET /api/v1/machines — fetchMachines
pub fn get_machines() -> Request<ListMachinesResponse> {
    Request::new(Method::GET, "/api/v1/machines", &[])
}
/// GET /api/v1/machines/{id} — getMachine
pub fn get_machines_id(id: &str) -> Request<GetMachineResponse> {
    Request::new(Method::GET, "/api/v1/machines/{id}", &[id])
}
/// PATCH /api/v1/machines/{id} — updateMachine
pub fn patch_machines_id(id: &str, body: &MachineChanges) -> Request<UpdateMachineResponse> {
    Request::new(Method::PATCH, "/api/v1/machines/{id}", &[id]).json(body)
}
/// DELETE /api/v1/machines/{id} — deleteMachine
pub fn delete_machines_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/machines/{id}", &[id])
}
/// POST /api/v1/machines/codes — createEnrolmentCode
pub fn post_machines_codes() -> Request<CreateEnrolmentCodeResponse> {
    Request::new(Method::POST, "/api/v1/machines/codes", &[]).json(&serde_json::json!({}))
}
/// POST /api/v1/machines/{id}/restart — restartDaemon
pub fn post_machines_id_restart(id: &str, body: &RestartMachine) -> Request<Operation> {
    Request::new(Method::POST, "/api/v1/machines/{id}/restart", &[id]).json(body)
}
/// POST /api/v1/machines/{id}/confirm — confirmMachine
pub fn post_machines_id_confirm(id: &str, body: &MachineConfirmation) -> Request<Operation> {
    Request::new(Method::POST, "/api/v1/machines/{id}/confirm", &[id]).json(body)
}
/// GET /api/v1/machines/{id}/sessions — fetchMachineSessions
pub fn get_machines_id_sessions(id: &str) -> Request<ListSessionsResponse> {
    Request::new(Method::GET, "/api/v1/machines/{id}/sessions", &[id])
}
/// GET /api/v1/machines/{id}/acp-agents — fetchAcpAgents
pub fn get_machines_id_acp_agents(id: &str) -> Request<AcpAgents> {
    Request::new(Method::GET, "/api/v1/machines/{id}/acp-agents", &[id])
}
/// GET /api/v1/machines/{id}/custom-agents — fetchMachineCustomAgents
pub fn get_machines_id_custom_agents(id: &str) -> Request<MachineCustomAgents> {
    Request::new(Method::GET, "/api/v1/machines/{id}/custom-agents", &[id])
}
/// PUT /api/v1/machines/{id}/custom-agents/{agent} — saveMachineCustomAgent
pub fn put_machines_id_custom_agents_agent(
    id: &str,
    agent: &str,
    body: &SaveMachineCustomAgentRequest,
) -> Request<MachineCustomAgents> {
    Request::new(
        Method::PUT,
        "/api/v1/machines/{id}/custom-agents/{agent}",
        &[id, agent],
    )
    .json(body)
}
/// DELETE /api/v1/machines/{id}/custom-agents/{agent} — removeMachineCustomAgent
pub fn delete_machines_id_custom_agents_agent(
    id: &str,
    agent: &str,
) -> Request<MachineCustomAgents> {
    Request::new(
        Method::DELETE,
        "/api/v1/machines/{id}/custom-agents/{agent}",
        &[id, agent],
    )
}
/// GET /api/v1/machines/{id}/acp-gateway — fetchMachineAcpGateway
pub fn get_machines_id_acp_gateway(id: &str) -> Request<MachineAcpGateway> {
    Request::new(Method::GET, "/api/v1/machines/{id}/acp-gateway", &[id])
}
/// PUT /api/v1/machines/{id}/acp-gateway — setMachineAcpGateway
pub fn put_machines_id_acp_gateway(
    id: &str,
    body: &SetMachineAcpGatewayRequest,
) -> Request<MachineAcpGateway> {
    Request::new(Method::PUT, "/api/v1/machines/{id}/acp-gateway", &[id]).json(body)
}
/// GET /api/v1/machines/{id}/agent-sign-in — fetchAgentSignIn
pub fn get_machines_id_agent_sign_in(id: &str) -> Request<AgentSignIn> {
    Request::new(Method::GET, "/api/v1/machines/{id}/agent-sign-in", &[id])
}
/// PUT /api/v1/machines/{id}/agent-sign-in/key — saveAgentKey
pub fn put_machines_id_agent_sign_in_key(
    id: &str,
    body: &SaveAgentKeyRequest,
) -> Request<Operation> {
    Request::new(
        Method::PUT,
        "/api/v1/machines/{id}/agent-sign-in/key",
        &[id],
    )
    .json(body)
}
/// GET /api/v1/acp-registry/agents — fetchAcpRegistryAgents
pub fn get_acp_registry_agents() -> Request<AcpRegistryAgents> {
    Request::new(Method::GET, "/api/v1/acp-registry/agents", &[])
}
/// GET /api/v1/workspaces/{id}/session — fetchWorkspaceSession, fetchWorkspaceSessions
pub fn get_workspaces_id_session(id: &str) -> Request<WorkspaceSessionResponse> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/session", &[id])
}
/// POST /api/v1/workspaces/{id}/agent — launchAgent
pub fn post_workspaces_id_agent(id: &str, body: &LaunchAgent) -> Request<CreateSessionResponse> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/agent", &[id]).json(body)
}
/// GET /api/v1/workspaces/{id}/acp-models — fetchAcpModels
pub fn get_workspaces_id_acp_models(id: &str) -> Request<AcpModels> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/acp-models", &[id])
}
/// POST /api/v1/workspaces/{id}/agent/sign-in — startAgentSignIn
pub fn post_workspaces_id_agent_sign_in(
    id: &str,
    body: &StartAgentSignInRequest,
) -> Request<CreateSessionResponse> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/agent/sign-in", &[id]).json(body)
}
/// GET /api/v1/sessions/{id} — getSession
pub fn get_sessions_id(id: &str) -> Request<GetSessionResponse> {
    Request::new(Method::GET, "/api/v1/sessions/{id}", &[id])
}
/// DELETE /api/v1/sessions/{id} — killSession
pub fn delete_sessions_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/sessions/{id}", &[id])
}
/// POST /api/v1/sessions/{id}/interrupt — interruptSession
pub fn post_sessions_id_interrupt(id: &str) -> Request<()> {
    Request::new(Method::POST, "/api/v1/sessions/{id}/interrupt", &[id])
}
/// POST /api/v1/sessions/{id}/restart — restartSession
pub fn post_sessions_id_restart(id: &str, body: &TerminalSize) -> Request<CreateSessionResponse> {
    Request::new(Method::POST, "/api/v1/sessions/{id}/restart", &[id]).json(body)
}
/// POST /api/v1/sessions/{id}/terminal/ticket — terminalTicket
pub fn post_sessions_id_terminal_ticket(id: &str) -> Request<TerminalTicketResponse> {
    Request::new(Method::POST, "/api/v1/sessions/{id}/terminal/ticket", &[id])
}
/// GET /auth/admin/config
pub fn get_auth_admin_config() -> Request<AdminAuthConfig> {
    Request::new(Method::GET, "/auth/admin/config", &[])
}
/// POST /auth/admin/login
pub fn post_auth_admin_login(body: &AdminSignIn) -> Request<LoginResult> {
    Request::new(Method::POST, "/auth/admin/login", &[]).json(body)
}
/// POST /auth/admin/logout
pub fn post_auth_admin_logout() -> Request<LoginResult> {
    Request::new(Method::POST, "/auth/admin/logout", &[])
}
/// GET /admin/v1/session
pub fn get_admin_v1_session() -> Request<AdminSession> {
    Request::new(Method::GET, "/admin/v1/session", &[])
}
/// GET /admin/v1/admins
pub fn get_admin_v1_admins() -> Request<ListAppAdminsResponse> {
    Request::new(Method::GET, "/admin/v1/admins", &[])
}
/// POST /admin/v1/admins
pub fn post_admin_v1_admins(body: &CreateAppAdminRequest) -> Request<AppAdmin> {
    Request::new(Method::POST, "/admin/v1/admins", &[]).json(body)
}
/// DELETE /admin/v1/admins/{id}
pub fn delete_admin_v1_admins_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/admin/v1/admins/{id}", &[id])
}
/// GET /admin/v1/oidc
pub fn get_admin_v1_oidc() -> Request<AdminOIDC> {
    Request::new(Method::GET, "/admin/v1/oidc", &[])
}
/// PUT /admin/v1/oidc
pub fn put_admin_v1_oidc(body: &UpdateAdminOIDCRequest) -> Request<AdminOIDC> {
    Request::new(Method::PUT, "/admin/v1/oidc", &[]).json(body)
}
/// GET /admin/v1/maintenance
pub fn get_admin_v1_maintenance() -> Request<MaintenanceStatus> {
    Request::new(Method::GET, "/admin/v1/maintenance", &[])
}
/// PUT /admin/v1/maintenance
pub fn put_admin_v1_maintenance(body: &MaintenanceChange) -> Request<MaintenanceStatus> {
    Request::new(Method::PUT, "/admin/v1/maintenance", &[]).json(body)
}
/// POST /admin/v1/maintenance/start
pub fn post_admin_v1_maintenance_start(body: &MaintenanceChange) -> Request<MaintenanceStatus> {
    Request::new(Method::POST, "/admin/v1/maintenance/start", &[]).json(body)
}
/// POST /admin/v1/maintenance/end
pub fn post_admin_v1_maintenance_end() -> Request<MaintenanceStatus> {
    Request::new(Method::POST, "/admin/v1/maintenance/end", &[])
}
/// GET /admin/v1/hooks
pub fn get_admin_v1_hooks() -> Request<ListHooksResponse> {
    Request::new(Method::GET, "/admin/v1/hooks", &[])
}
/// POST /admin/v1/hooks
pub fn post_admin_v1_hooks(bytes: Vec<u8>) -> Request<Hook> {
    Request::new(Method::POST, "/admin/v1/hooks", &[]).upload(bytes, "application/wasm")
}
/// PUT /admin/v1/hooks/{id}
pub fn put_admin_v1_hooks_id(id: &str, bytes: Vec<u8>) -> Request<Hook> {
    Request::new(Method::PUT, "/admin/v1/hooks/{id}", &[id]).upload(bytes, "application/wasm")
}
/// PATCH /admin/v1/hooks/{id}
pub fn patch_admin_v1_hooks_id(id: &str, body: &SetHookEnabledRequest) -> Request<Hook> {
    Request::new(Method::PATCH, "/admin/v1/hooks/{id}", &[id]).json(body)
}
/// DELETE /admin/v1/hooks/{id}
pub fn delete_admin_v1_hooks_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/admin/v1/hooks/{id}", &[id])
}
/// GET /admin/v1/configurations
pub fn get_admin_v1_configurations() -> Request<ListAppConfigurationsResponse> {
    Request::new(Method::GET, "/admin/v1/configurations", &[])
}
/// PUT /admin/v1/configurations/{key}
pub fn put_admin_v1_configurations_key(
    key: &str,
    body: &UpdateAppConfigurationRequest,
) -> Request<EditConfiguration> {
    Request::new(Method::PUT, "/admin/v1/configurations/{key}", &[key]).json(body)
}
/// GET /admin/v1/configuration-histories
pub fn get_admin_v1_configuration_histories() -> Request<ListAppConfigurationHistoriesResponse> {
    Request::new(Method::GET, "/admin/v1/configuration-histories", &[])
}
/// POST /admin/v1/configuration-histories/{version}/rollback
pub fn post_admin_v1_configuration_histories_version_rollback(
    version: &str,
    body: &RollbackAppConfigurationRequest,
) -> Request<EditConfiguration> {
    Request::new(
        Method::POST,
        "/admin/v1/configuration-histories/{version}/rollback",
        &[version],
    )
    .json(body)
}
/// GET /admin/v1/email
pub fn get_admin_v1_email() -> Request<AdminMailStatus> {
    Request::new(Method::GET, "/admin/v1/email", &[])
}
/// POST /admin/v1/email/test
pub fn post_admin_v1_email_test(body: &SendTestEmailRequest) -> Request<SendTestEmailResponse> {
    Request::new(Method::POST, "/admin/v1/email/test", &[]).json(body)
}
/// GET /admin/v1/email/mailings
pub fn get_admin_v1_email_mailings() -> Request<AdminMailings> {
    Request::new(Method::GET, "/admin/v1/email/mailings", &[])
}
/// POST /admin/v1/email/mailings/preview
pub fn post_admin_v1_email_mailings_preview(
    body: &AdminMailingText,
) -> Request<AdminMailingPreview> {
    Request::new(Method::POST, "/admin/v1/email/mailings/preview", &[]).json(body)
}
/// POST /admin/v1/email/mailings/test
pub fn post_admin_v1_email_mailings_test(
    body: &AdminMailingTestRequest,
) -> Request<AdminMailingTested> {
    Request::new(Method::POST, "/admin/v1/email/mailings/test", &[]).json(body)
}
/// POST /admin/v1/email/mailings/{id}/send
pub fn post_admin_v1_email_mailings_id_send(id: &str) -> Request<AdminMailing> {
    Request::new(Method::POST, "/admin/v1/email/mailings/{id}/send", &[id])
}
/// POST /admin/v1/email/mailings/{id}/stop
pub fn post_admin_v1_email_mailings_id_stop(id: &str) -> Request<AdminMailing> {
    Request::new(Method::POST, "/admin/v1/email/mailings/{id}/stop", &[id])
}
/// PUT /admin/v1/email/mailings/rate
pub fn put_admin_v1_email_mailings_rate(body: &AdminMailingRate) -> Request<AdminMailings> {
    Request::new(Method::PUT, "/admin/v1/email/mailings/rate", &[]).json(body)
}
/// GET /admin/v1/cluster
pub fn get_admin_v1_cluster() -> Request<AdminCluster> {
    Request::new(Method::GET, "/admin/v1/cluster", &[])
}
/// GET /admin/v1/license
pub fn get_admin_v1_license() -> Request<LicenseStatus> {
    Request::new(Method::GET, "/admin/v1/license", &[])
}
/// POST /admin/v1/login-icons
pub fn post_admin_v1_login_icons(bytes: Vec<u8>) -> Request<UploadLoginIconResponse> {
    Request::new(Method::POST, "/admin/v1/login-icons", &[])
        .upload(bytes, "application/octet-stream")
}
/// GET /api/v1/organization — fetchOrganization
pub fn get_organization() -> Request<OrganizationResponse> {
    Request::new(Method::GET, "/api/v1/organization", &[])
}
/// POST /api/v1/organization — createOrganization
pub fn post_organization(body: &CreateRequest) -> Request<OrganizationResponse> {
    Request::new(Method::POST, "/api/v1/organization", &[]).json(body)
}
/// PUT /api/v1/organization — renameOrganization
pub fn put_organization(body: &RenameRequest) -> Request<OrganizationResponse> {
    Request::new(Method::PUT, "/api/v1/organization", &[]).json(body)
}
/// DELETE /api/v1/organization — deleteOrganization
pub fn delete_organization(body: &DeleteRequest) -> Request<Operation> {
    Request::new(Method::DELETE, "/api/v1/organization", &[]).json(body)
}
/// GET /api/v1/organizations — fetchWorkplaces
pub fn get_organizations() -> Request<WorkplacesResponse> {
    Request::new(Method::GET, "/api/v1/organizations", &[])
}
/// PUT /api/v1/organization/members/{id} — setMemberRole
pub fn put_organization_members_id(id: &str, body: &RoleRequest) -> Request<OrganizationResponse> {
    Request::new(Method::PUT, "/api/v1/organization/members/{id}", &[id]).json(body)
}
/// DELETE /api/v1/organization/members/{id} — removeMember
pub fn delete_organization_members_id(id: &str) -> Request<Operation> {
    Request::new(Method::DELETE, "/api/v1/organization/members/{id}", &[id])
}
/// DELETE /api/v1/organization/membership — leaveOrganization
pub fn delete_organization_membership() -> Request<Operation> {
    Request::new(Method::DELETE, "/api/v1/organization/membership", &[])
}
/// GET /api/v1/organization/invitations — fetchInvitations
pub fn get_organization_invitations() -> Request<InvitationsResponse> {
    Request::new(Method::GET, "/api/v1/organization/invitations", &[])
}
/// POST /api/v1/organization/invitations — inviteMember
pub fn post_organization_invitations(body: &InviteRequest) -> Request<InvitationResponse> {
    Request::new(Method::POST, "/api/v1/organization/invitations", &[]).json(body)
}
/// DELETE /api/v1/organization/invitations/{id} — takeBackInvitation
pub fn delete_organization_invitations_id(id: &str) -> Request<Operation> {
    Request::new(
        Method::DELETE,
        "/api/v1/organization/invitations/{id}",
        &[id],
    )
}
/// POST /api/v1/organization/invitations/{id}/send — sendInvitationAgain
pub fn post_organization_invitations_id_send(id: &str) -> Request<InvitationResponse> {
    Request::new(
        Method::POST,
        "/api/v1/organization/invitations/{id}/send",
        &[id],
    )
}
/// GET /api/v1/organization-invitations — fetchMyInvitations
pub fn get_incoming_organization_invitations() -> Request<InvitedListResponse> {
    Request::new(Method::GET, "/api/v1/organization-invitations", &[])
}
/// POST /api/v1/organization-invitations/open — openInvitation
pub fn post_organization_invitations_open(body: &TokenRequest) -> Request<InvitedResponse> {
    Request::new(Method::POST, "/api/v1/organization-invitations/open", &[]).json(body)
}
/// POST /api/v1/organization-invitations/later — askLater
pub fn post_organization_invitations_later() -> Request<Operation> {
    Request::new(Method::POST, "/api/v1/organization-invitations/later", &[])
}
/// POST /api/v1/organization-invitations/{id}/accept — acceptInvitation
pub fn post_organization_invitations_id_accept(id: &str) -> Request<AcceptedResponse> {
    Request::new(
        Method::POST,
        "/api/v1/organization-invitations/{id}/accept",
        &[id],
    )
}
/// POST /api/v1/organization-invitations/{id}/decline — declineInvitation
pub fn post_organization_invitations_id_decline(id: &str) -> Request<Operation> {
    Request::new(
        Method::POST,
        "/api/v1/organization-invitations/{id}/decline",
        &[id],
    )
}
/// POST /api/v1/auth/invitation — previewInvitation
pub fn post_auth_invitation(body: &TokenRequest) -> Request<InvitedResponse> {
    Request::new(Method::POST, "/api/v1/auth/invitation", &[]).json(body)
}
/// POST /api/v1/auth/invitation/yes — agreeToInvitation
pub fn post_auth_invitation_yes(body: &TokenRequest) -> Request<AcceptedResponse> {
    Request::new(Method::POST, "/api/v1/auth/invitation/yes", &[]).json(body)
}
/// GET /api/v1/teams/{team}/issue-key — getTeamIssueKey
pub fn get_teams_team_issue_key(team: &str) -> Request<IssueKeyResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/issue-key", &[team])
}
/// PUT /api/v1/teams/{team}/issue-key — setTeamIssueKey
pub fn put_teams_team_issue_key(
    team: &str,
    body: &SetIssueKeyRequest,
) -> Request<IssueKeyResponse> {
    Request::new(Method::PUT, "/api/v1/teams/{team}/issue-key", &[team]).json(body)
}
/// GET /api/v1/teams/{team}/projects — searchProjects
pub fn get_teams_team_projects(team: &str) -> Request<SearchProjectsResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/projects", &[team])
}
/// POST /api/v1/teams/{team}/projects — createProject
pub fn post_teams_team_projects(team: &str, body: &ProjectRequest) -> Request<ProjectResponse> {
    Request::new(Method::POST, "/api/v1/teams/{team}/projects", &[team]).json(body)
}
/// GET /api/v1/teams/{team}/projects/{id} — getProject
pub fn get_teams_team_projects_id(team: &str, id: &str) -> Request<ProjectResponse> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{team}/projects/{id}",
        &[team, id],
    )
}
/// PATCH /api/v1/teams/{team}/projects/{id} — updateProject
pub fn patch_teams_team_projects_id(
    team: &str,
    id: &str,
    body: &ProjectRequest,
) -> Request<ProjectResponse> {
    Request::new(
        Method::PATCH,
        "/api/v1/teams/{team}/projects/{id}",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id} — deleteProject
pub fn delete_teams_team_projects_id(team: &str, id: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}",
        &[team, id],
    )
}
/// POST /api/v1/teams/{team}/projects/{id}/milestones — createMilestone
pub fn post_teams_team_projects_id_milestones(
    team: &str,
    id: &str,
    body: &MilestoneRequest,
) -> Request<ProjectResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/projects/{id}/milestones",
        &[team, id],
    )
    .json(body)
}
/// PATCH /api/v1/teams/{team}/projects/{id}/milestones/{milestone} — updateMilestone
pub fn patch_teams_team_projects_id_milestones_milestone(
    team: &str,
    id: &str,
    milestone: &str,
    body: &MilestoneRequest,
) -> Request<ProjectResponse> {
    Request::new(
        Method::PATCH,
        "/api/v1/teams/{team}/projects/{id}/milestones/{milestone}",
        &[team, id, milestone],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id}/milestones/{milestone} — deleteMilestone
pub fn delete_teams_team_projects_id_milestones_milestone(
    team: &str,
    id: &str,
    milestone: &str,
) -> Request<ProjectResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}/milestones/{milestone}",
        &[team, id, milestone],
    )
}
/// POST /api/v1/teams/{team}/projects/{id}/links — addProjectLink
pub fn post_teams_team_projects_id_links(
    team: &str,
    id: &str,
    body: &ProjectLinkRequest,
) -> Request<ProjectResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/projects/{id}/links",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id}/links/{link} — removeProjectLink
pub fn delete_teams_team_projects_id_links_link(
    team: &str,
    id: &str,
    link: &str,
) -> Request<ProjectResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}/links/{link}",
        &[team, id, link],
    )
}
/// POST /api/v1/teams/{team}/projects/{id}/workspaces — addProjectWorkspace
pub fn post_teams_team_projects_id_workspaces(
    team: &str,
    id: &str,
    body: &ProjectWorkspaceRequest,
) -> Request<ProjectResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/projects/{id}/workspaces",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id}/workspaces/{workspace} — removeProjectWorkspace
pub fn delete_teams_team_projects_id_workspaces_workspace(
    team: &str,
    id: &str,
    workspace: &str,
) -> Request<ProjectResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}/workspaces/{workspace}",
        &[team, id, workspace],
    )
}
/// GET /api/v1/teams/{team}/issues — searchIssues
pub fn get_teams_team_issues(team: &str) -> Request<SearchIssuesResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/issues", &[team])
}
/// POST /api/v1/teams/{team}/issues — createIssue
pub fn post_teams_team_issues(team: &str, body: &IssueRequest) -> Request<IssueResponse> {
    Request::new(Method::POST, "/api/v1/teams/{team}/issues", &[team]).json(body)
}
/// GET /api/v1/teams/{team}/issues/{id} — getIssue
pub fn get_teams_team_issues_id(team: &str, id: &str) -> Request<IssueResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/issues/{id}", &[team, id])
}
/// PATCH /api/v1/teams/{team}/issues/{id} — updateIssue
pub fn patch_teams_team_issues_id(
    team: &str,
    id: &str,
    body: &IssueRequest,
) -> Request<IssueResponse> {
    Request::new(
        Method::PATCH,
        "/api/v1/teams/{team}/issues/{id}",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id} — deleteIssue
pub fn delete_teams_team_issues_id(team: &str, id: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}",
        &[team, id],
    )
}
/// POST /api/v1/teams/{team}/issues/{id}/work — workOnIssue
pub fn post_teams_team_issues_id_work(
    team: &str,
    id: &str,
    body: &WorkOnIssueRequest,
) -> Request<WorkOnIssueResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/issues/{id}/work",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id}/tasks/{task} — unlinkIssueTask
pub fn delete_teams_team_issues_id_tasks_task(
    team: &str,
    id: &str,
    task: &str,
) -> Request<IssueResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}/tasks/{task}",
        &[team, id, task],
    )
}
/// POST /api/v1/teams/{team}/issues/{id}/links — addIssueLink
pub fn post_teams_team_issues_id_links(
    team: &str,
    id: &str,
    body: &IssueLinkRequest,
) -> Request<IssueResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/issues/{id}/links",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id}/links/{link} — removeIssueLink
pub fn delete_teams_team_issues_id_links_link(
    team: &str,
    id: &str,
    link: &str,
) -> Request<IssueResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}/links/{link}",
        &[team, id, link],
    )
}
/// POST /api/v1/teams/{team}/issues/{id}/blockers — addIssueBlocker
pub fn post_teams_team_issues_id_blockers(
    team: &str,
    id: &str,
    body: &IssueBlockerRequest,
) -> Request<IssueResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/issues/{id}/blockers",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id}/blockers/{blocker} — removeIssueBlocker
pub fn delete_teams_team_issues_id_blockers_blocker(
    team: &str,
    id: &str,
    blocker: &str,
) -> Request<IssueResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}/blockers/{blocker}",
        &[team, id, blocker],
    )
}
/// GET /api/v1/teams/{team}/issues/{id}/history — getIssueHistory
pub fn get_teams_team_issues_id_history(team: &str, id: &str) -> Request<IssueHistoryResponse> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{team}/issues/{id}/history",
        &[team, id],
    )
}
/// GET /api/v1/webhooks/eventTypes — fetchWebhookEventTypes
pub fn get_webhooks_event_types() -> Request<WebhookEventTypesResponse> {
    Request::new(Method::GET, "/api/v1/webhooks/eventTypes", &[])
}
/// GET /api/v1/workspaces/{id}/webhooks — listWebhooks
pub fn get_workspaces_id_webhooks(id: &str) -> Request<ListWebhooksResponse> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/webhooks", &[id])
}
/// POST /api/v1/workspaces/{id}/webhooks — createWebhook
pub fn post_workspaces_id_webhooks(id: &str, body: &WebhookRequest) -> Request<WebhookResponse> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/webhooks", &[id]).json(body)
}
/// PATCH /api/v1/workspaces/{id}/webhooks/{hook} — updateWebhook
pub fn patch_workspaces_id_webhooks_hook(
    id: &str,
    hook: &str,
    body: &WebhookRequest,
) -> Request<WebhookResponse> {
    Request::new(
        Method::PATCH,
        "/api/v1/workspaces/{id}/webhooks/{hook}",
        &[id, hook],
    )
    .json(body)
}
/// DELETE /api/v1/workspaces/{id}/webhooks/{hook} — deleteWebhook
pub fn delete_workspaces_id_webhooks_hook(id: &str, hook: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/workspaces/{id}/webhooks/{hook}",
        &[id, hook],
    )
}
/// POST /api/v1/workspaces/{id}/webhooks/{hook}/secret/reveal — revealWebhookSecret
pub fn post_workspaces_id_webhooks_hook_secret_reveal(
    id: &str,
    hook: &str,
) -> Request<WebhookResponse> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/webhooks/{hook}/secret/reveal",
        &[id, hook],
    )
}
/// POST /api/v1/workspaces/{id}/webhooks/{hook}/secret/rotate — rotateWebhookSecret
pub fn post_workspaces_id_webhooks_hook_secret_rotate(
    id: &str,
    hook: &str,
) -> Request<WebhookResponse> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/webhooks/{hook}/secret/rotate",
        &[id, hook],
    )
}
/// POST /api/v1/workspaces/{id}/webhooks/{hook}/test — testWebhook
pub fn post_workspaces_id_webhooks_hook_test(id: &str, hook: &str) -> Request<WebhookTest> {
    Request::new(
        Method::POST,
        "/api/v1/workspaces/{id}/webhooks/{hook}/test",
        &[id, hook],
    )
}
/// GET /api/v1/workspaces/{id}/webhooks/{hook}/deliveries — fetchWebhookDeliveries
pub fn get_workspaces_id_webhooks_hook_deliveries(
    id: &str,
    hook: &str,
) -> Request<ListWebhookDeliveriesResponse> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/webhooks/{hook}/deliveries",
        &[id, hook],
    )
}
/// GET /admin/v1/addons/limits/defaults
pub fn get_admin_v1_addons_limits_defaults() -> Request<LimitDefaultsResponse> {
    Request::new(Method::GET, "/admin/v1/addons/limits/defaults", &[])
}
/// PUT /admin/v1/addons/limits/defaults
pub fn put_admin_v1_addons_limits_defaults(
    body: &LimitSaveDefaultsRequest,
) -> Request<LimitDefaultsResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/limits/defaults", &[]).json(body)
}
/// GET /admin/v1/addons/limits/defaults/{kind}/preview
pub fn get_admin_v1_addons_limits_defaults_kind_preview(
    kind: &str,
) -> Request<LimitPreviewResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/limits/defaults/{kind}/preview",
        &[kind],
    )
}
/// PUT /admin/v1/addons/limits/plans/{plan}
pub fn put_admin_v1_addons_limits_plans_plan(
    plan: &str,
    body: &LimitSaveDefaultsRequest,
) -> Request<LimitPlanLimitsResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/limits/plans/{plan}", &[plan]).json(body)
}
/// GET /admin/v1/addons/limits/plans/{plan}/{kind}/preview
pub fn get_admin_v1_addons_limits_plans_plan_kind_preview(
    plan: &str,
    kind: &str,
) -> Request<LimitPreviewResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/limits/plans/{plan}/{kind}/preview",
        &[plan, kind],
    )
}
/// GET /admin/v1/addons/limits/plans/{plan}/impact
pub fn get_admin_v1_addons_limits_plans_plan_impact(plan: &str) -> Request<LimitImpactResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/limits/plans/{plan}/impact",
        &[plan],
    )
}
/// GET /admin/v1/addons/stripe/plans
pub fn get_admin_v1_addons_stripe_plans() -> Request<PlansResponse> {
    Request::new(Method::GET, "/admin/v1/addons/stripe/plans", &[])
}
/// POST /admin/v1/addons/stripe/plans
pub fn post_admin_v1_addons_stripe_plans(body: &Plan) -> Request<Plan> {
    Request::new(Method::POST, "/admin/v1/addons/stripe/plans", &[]).json(body)
}
/// PUT /admin/v1/addons/stripe/plans/{id}
pub fn put_admin_v1_addons_stripe_plans_id(id: &str, body: &Plan) -> Request<Plan> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/plans/{id}", &[id]).json(body)
}
/// DELETE /admin/v1/addons/stripe/plans/{id}
pub fn delete_admin_v1_addons_stripe_plans_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/admin/v1/addons/stripe/plans/{id}", &[id])
}
/// POST /admin/v1/addons/stripe/undecided
pub fn post_admin_v1_addons_stripe_undecided(body: &DecideRequest) -> Request<DecideResponse> {
    Request::new(Method::POST, "/admin/v1/addons/stripe/undecided", &[]).json(body)
}
/// GET /admin/v1/addons/stripe/canceled
pub fn get_admin_v1_addons_stripe_canceled() -> Request<CanceledResponse> {
    Request::new(Method::GET, "/admin/v1/addons/stripe/canceled", &[])
}
/// GET /admin/v1/addons/stripe/canceled/{id}/contents
pub fn get_admin_v1_addons_stripe_canceled_id_contents(id: &str) -> Request<ContentsResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/stripe/canceled/{id}/contents",
        &[id],
    )
}
/// GET /admin/v1/addons/stripe/free
pub fn get_admin_v1_addons_stripe_free() -> Request<FreePlanResponse> {
    Request::new(Method::GET, "/admin/v1/addons/stripe/free", &[])
}
/// PUT /admin/v1/addons/stripe/free
pub fn put_admin_v1_addons_stripe_free(body: &EndFreeRequest) -> Request<EndFreeResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/free", &[]).json(body)
}
/// PUT /admin/v1/addons/stripe/free/deletion
pub fn put_admin_v1_addons_stripe_free_deletion(
    body: &DeleteFreeRequest,
) -> Request<EndFreeResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/free/deletion", &[]).json(body)
}
/// PUT /admin/v1/addons/stripe/free/keep
pub fn put_admin_v1_addons_stripe_free_keep(body: &KeepFreeRequest) -> Request<EndFreeResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/free/keep", &[]).json(body)
}
/// GET /admin/v1/addons/stripe/free/organizations
pub fn get_admin_v1_addons_stripe_free_organizations() -> Request<FreeListResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/stripe/free/organizations",
        &[],
    )
}
/// POST /admin/v1/addons/stripe/free/find
pub fn post_admin_v1_addons_stripe_free_find(body: &FindRequest) -> Request<FindResponse> {
    Request::new(Method::POST, "/admin/v1/addons/stripe/free/find", &[]).json(body)
}
/// Read the current plan without initiating a refresh.
/// GET /api/v1/billing — fetchBilling
pub fn get_billing() -> Request<Billing> {
    Request::new(Method::GET, "/api/v1/billing", &[])
}
/// POST /api/v1/billing/refresh — refreshBilling
pub fn post_billing_refresh() -> Request<Billing> {
    Request::new(Method::POST, "/api/v1/billing/refresh", &[])
}
/// POST /api/v1/billing/checkout — openCheckout
pub fn post_billing_checkout(body: &Order) -> Request<Page> {
    Request::new(Method::POST, "/api/v1/billing/checkout", &[]).json(body)
}
/// POST /api/v1/billing/portal — openPortal
pub fn post_billing_portal() -> Request<Page> {
    Request::new(Method::POST, "/api/v1/billing/portal", &[])
}
/// GET /api/v1/billing/payment — fetchNextPayment
pub fn get_billing_payment() -> Request<Payment> {
    Request::new(Method::GET, "/api/v1/billing/payment", &[])
}
/// POST /api/v1/billing/quote — quoteChange
pub fn post_billing_quote(body: &Change) -> Request<Quote> {
    Request::new(Method::POST, "/api/v1/billing/quote", &[]).json(body)
}
/// POST /api/v1/billing/change — makeChange
pub fn post_billing_change(body: &Change) -> Request<Changed> {
    Request::new(Method::POST, "/api/v1/billing/change", &[]).json(body)
}
/// POST /api/v1/billing/change/undo — takeBack
pub fn post_billing_change_undo(body: &Waiting) -> Request<Changed> {
    Request::new(Method::POST, "/api/v1/billing/change/undo", &[]).json(body)
}
/// GET /api/v1/billing/founded — fetchFounded
pub fn get_billing_founded() -> Request<Founded> {
    Request::new(Method::GET, "/api/v1/billing/founded", &[])
}
/// POST /api/v1/billing/founded/{id}/cancel — cancelFounded
pub fn post_billing_founded_id_cancel(id: &str, body: &CancelFounded) -> Request<CanceledFounded> {
    Request::new(Method::POST, "/api/v1/billing/founded/{id}/cancel", &[id]).json(body)
}

/// GET /api/v1/workspaces/{id}/webhooks/{hook} — getWebhook
pub fn get_workspaces_id_webhooks_hook(id: &str, hook: &str) -> Request<WebhookResponse> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/webhooks/{hook}",
        &[id, hook],
    )
}
/// GET /api/v1/sentry — startSentry
pub fn get_sentry() -> Request<Value> {
    Request::new(Method::GET, "/api/v1/sentry", &[])
}
