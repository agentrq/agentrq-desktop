// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Authentication, preferences and data transfers.

use super::Automation;
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// GET /api/v1/sentry — startSentry
pub fn get_sentry() -> Request<Value> {
    Request::new(Method::GET, "/api/v1/sentry", &[])
}
