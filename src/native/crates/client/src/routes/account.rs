// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Authentication, preferences and data transfers.

use super::Automation;
use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(ErrorResponseError {
    message: String,
    code: i64,
    reason: String,
    reasons: Vec<String>,
    retry_at: String,
});
record!(ErrorResponse {
    error: ErrorResponseError,
});
record!(SimpleError { error: String });
record!(AuthenticatedUserNoAccount {
    pages: Vec<String>,
});
record!(AuthenticatedUserAttachmentLimits {
    file_bytes: i64,
    request_bytes: i64,
});
record!(AuthenticatedUserRegion {
    id: String,
    name: String,
    app_url: String,
});
record!(AuthenticatedUser {
    id: String,
    email: String,
    name: String,
    picture: String,
    no_account: AuthenticatedUserNoAccount,
    cache_key: String,
    addons: Vec<String>,
    linked_addons: Vec<String>,
    attachment_limits: AuthenticatedUserAttachmentLimits,
    app_origins: Vec<String>,
    exports_off: Vec<String>,
    region: AuthenticatedUserRegion,
});

record!(NotificationSettings {
    task_created: bool,
    task_status_updated: bool,
    task_received_message: bool,
    workspace_archived: bool,
    workspace_unarchived: bool,
    agent_needs_input: bool,
    channels: Vec<String>,
    channel_switches: Value,
});

record!(AccountExportFile {
    id: String,
    name: String,
    r#type: String,
    size: i64,
    url: String,
    linked: bool,
});
record!(AccountExportProfile {
    id: String,
    email: String,
    name: String,
});
record!(AccountExportPresetsItem {
    workspace_id: String,
    name: String,
    body: String,
    created_at: String,
});
record!(AccountExportWorkspacesItemNotifications {
    task_created: bool,
    task_status_updated: bool,
    task_received_message: bool,
    workspace_archived: bool,
    workspace_unarchived: bool,
    agent_needs_input: bool,
    email: bool,
});
record!(AccountExportWorkspacesItem {
    id: String,
    name: String,
    description: String,
    icon: String,
    working_directory: String,
    self_learning_loop_note: String,
    fork_of_id: String,
    created_at: String,
    archived_at: String,
    notifications: AccountExportWorkspacesItemNotifications,
    clear_context_default: bool,
    input_send_delay_seconds: i64,
    allow_all_commands: bool,
    allowed_tools: bool,
});
record!(AccountExportMemoriesItem {
    workspace_id: String,
    name: String,
    content: String,
    updated_at: String,
});
record!(AccountExportPanoDocsItem {
    id: String,
    title: String,
    markdown: String,
    created_at: String,
    updated_at: String,
    files: Vec<AccountExportFile>,
});
record!(AccountExportEventsItem {
    id: String,
    name: String,
    payload_guidelines: String,
});
record!(AccountExportTriggersItem {
    id: String,
    event_id: String,
    emit_event_id: String,
    workspace_id: String,
    title: String,
    body: String,
    assignee: String,
    created_by: String,
    allow_all_commands: bool,
    paused: bool,
    target_kind: String,
    target_id: String,
});
record!(AccountExportWorkflowsItem {
    id: String,
    name: String,
    description: String,
    start_event_id: String,
    layout: Value,
});
record!(AccountExportWorkflowStepsItem {
    id: String,
    workflow_id: String,
    event_id: String,
    emit_event_id: String,
    workspace_id: String,
    title: String,
    body: String,
    assignee: String,
    created_by: String,
    allow_all_commands: bool,
    paused: bool,
});
record!(AccountExportSkillsItem {
    id: String,
    name: String,
    disabled: bool,
    created_at: String,
    updated_at: String,
});
record!(AccountExportSkillFilesItem {
    skill_id: String,
    path: String,
    content: String,
});
record!(AccountExportSkillWorkspacesItem {
    skill_id: String,
    workspace_id: String,
});
record!(AccountExportTaskBlockersItem {
    task_id: String,
    blocker_id: String,
});
record!(AccountExportPanoDocTasksItem {
    doc_id: String,
    task_id: String,
    unticked: bool,
});
record!(AccountExportTasksItemMessagesItem {
    sender: String,
    person_name: String,
    text: String,
    created_at: String,
    attachments: Vec<AccountExportFile>,
});
record!(AccountExportTasksItem {
    id: String,
    workspace_id: String,
    parent_id: String,
    title: String,
    body: String,
    status: String,
    created_by: String,
    created_by_name: String,
    assignee: String,
    cron_schedule: String,
    missed_at: String,
    created_at: String,
    updated_at: String,
    completion_trigger_type: i64,
    event_id: String,
    workflow_id: String,
    workflow_depth: i64,
    from_event_id: String,
    attachments: Vec<AccountExportFile>,
    messages: Vec<AccountExportTasksItemMessagesItem>,
});
record!(AccountExport {
    version: i64,
    exported_at: String,
    profile: AccountExportProfile,
    settings: AccountSettings,
    presets: Vec<AccountExportPresetsItem>,
    workspaces: Vec<AccountExportWorkspacesItem>,
    memories: Vec<AccountExportMemoriesItem>,
    pano_docs: Vec<AccountExportPanoDocsItem>,
    events: Vec<AccountExportEventsItem>,
    triggers: Vec<AccountExportTriggersItem>,
    workflows: Vec<AccountExportWorkflowsItem>,
    workflow_steps: Vec<AccountExportWorkflowStepsItem>,
    skills: Vec<AccountExportSkillsItem>,
    skill_files: Vec<AccountExportSkillFilesItem>,
    skill_workspaces: Vec<AccountExportSkillWorkspacesItem>,
    task_blockers: Vec<AccountExportTaskBlockersItem>,
    pano_doc_tasks: Vec<AccountExportPanoDocTasksItem>,
    tasks: Vec<AccountExportTasksItem>,
    sections: Value,
});
record!(AccountImportTextResponse { text: String });
record!(AccountImportResponseImportCountsAddOnsItem {
    label: String,
    count: i64,
});
record!(AccountImportResponseImportCountsShownItem {
    label: String,
    items: Vec<String>,
});
record!(AccountImportResponseImportCountsAgentTextsItem {
    kind: String,
    title: String,
    text: String,
});
record!(AccountImportResponseImportCountsFiles {
    fetch: i64,
    r#from: Vec<String>,
    left: Vec<String>,
});
record!(AccountImportResponseImportCounts {
    workspaces: i64,
    tasks: i64,
    messages: i64,
    memories: i64,
    presets: i64,
    pano_docs: i64,
    settings: i64,
    events: i64,
    triggers: i64,
    workflows: i64,
    skills: i64,
    active_triggers: Vec<String>,
    active_steps: Vec<String>,
    add_ons: Vec<AccountImportResponseImportCountsAddOnsItem>,
    schedules: Vec<String>,
    active_trigger_texts: Vec<String>,
    active_step_texts: Vec<String>,
    schedule_texts: Vec<String>,
    schedule_times: Vec<String>,
    completed_tasks: Vec<String>,
    completed_task_texts: Vec<String>,
    completed_workspaces: Vec<String>,
    shown: Vec<AccountImportResponseImportCountsShownItem>,
    agent_texts: Vec<AccountImportResponseImportCountsAgentTextsItem>,
    held_back: String,
    files: AccountImportResponseImportCountsFiles,
    unchanged: i64,
    skipped: Vec<String>,
});
record!(AccountImportResponseImportFilesMissingItem {
    host: String,
    why: String,
    files: i64,
    names: Vec<String>,
});
record!(AccountImportResponseImportFiles {
    waiting: i64,
    r#in: i64,
    missing: Vec<AccountImportResponseImportFilesMissingItem>,
});
record!(AccountImportResponseImportAddOnNotesItem {
    text: String,
    link: String,
    link_text: String,
});
record!(AccountImportResponseImport {
    id: String,
    status: String,
    created_at: String,
    finished_at: String,
    counts: AccountImportResponseImportCounts,
    files: AccountImportResponseImportFiles,
    reasons: Vec<String>,
    notes: Vec<String>,
    add_on_notes: Vec<AccountImportResponseImportAddOnNotesItem>,
    approval: String,
});
record!(AccountImportResponse {
    max_bytes: i64,
    import: AccountImportResponseImport,
});
record!(AccountSettingsDisplay {
    time_format: String,
});
record!(AccountSettings {
    display: AccountSettingsDisplay,
});
record!(Preset {
    id: String,
    created_at: String,
    workspace_id: String,
    name: String,
    body: String,
});

record!(PausedTaskPerson {
    id: String,
    name: String,
    email: String,
});
record!(PausedTask {
    id: String,
    workspace_id: String,
    title: String,
    cron_schedule: String,
    created_at: String,
    paused_at: String,
    made_by: PausedTaskPerson,
    changed_by: PausedTaskPerson,
});

record!(GetAuthConfigReplyOauth2ProvidersItem {
    id: String,
    name: String,
    icon_url: String,
});
record!(GetAuthConfigReplyRegionsItem {
    id: String,
    name: String,
    app_url: String,
});
record!(GetAuthConfigReply {
    root_login_enabled: bool,
    root_login_closed: bool,
    github_login_enabled: bool,
    google_login_enabled: bool,
    oauth2_providers: Vec<GetAuthConfigReplyOauth2ProvidersItem>,
    add_on_sign_in: bool,
    add_on_sign_in_off: bool,
    provider_sign_in_unavailable: bool,
    base_path: String,
    regions: Vec<GetAuthConfigReplyRegionsItem>,
    region: String,
    terms_url: String,
    privacy_url: String,
    sign_ups_off: bool,
    sign_up_url: String,
});
record!(PostAuthRootLoginBody { root_token: String });
record!(PostAuthRootLoginReply { status: String });
record!(PostAuthRefreshReply {
    status: String,
    account_id: String,
});
record!(PostAuthRefreshAccountBody { account_id: String });
record!(PostAuthRefreshAccountReply {
    status: String,
    account_id: String,
});

record!(GetAccountSettingsReply {
    settings: AccountSettings,
    news_to_all: bool,
});
record!(PutAccountSettingsBodyDisplay {
    time_format: String,
});
record!(PutAccountSettingsBody {
    display: PutAccountSettingsBodyDisplay,
});
record!(PutAccountSettingsReply {
    settings: AccountSettings,
    news_to_all: bool,
});
record!(DeleteAccountBody {
    confirmation: String,
});
record!(GetAccountPausedTasksReply {
    tasks: Vec<PausedTask>,
    total: i64,
});
record!(PostAccountPausedTasksStartBody {
    task_ids: Vec<String>,
    all: bool,
});
record!(PostAccountPausedTasksStartReply {
    started: Vec<String>,
});
record!(GetAccountPausedWorkReplyHooksItem {
    id: String,
    name: String,
    enabled: bool,
});
record!(GetAccountPausedWorkReplySlackChannelsItem {
    workspace_id: String,
    name: String,
});
record!(GetAccountPausedWorkReply {
    paused: Vec<Automation>,
    total: i64,
    agent_made: Vec<Automation>,
    hooks: Vec<GetAccountPausedWorkReplyHooksItem>,
    slack_channels: Vec<GetAccountPausedWorkReplySlackChannelsItem>,
    left_user_ids: Vec<String>,
});
record!(PostAccountPausedWorkStartBody {
    trigger_ids: Vec<String>,
    step_ids: Vec<String>,
    all: bool,
});
record!(PostAccountPausedWorkStartReply {
    started: Vec<String>,
});
record!(GetAccountPresetsReply {
    presets: Vec<Preset>,
});
record!(PostAccountPresetsBody {
    name: String,
    body: String,
});
record!(PostAccountPresetsReply { preset: Preset });
record!(PutAccountPresetsNameBody {
    name: String,
    body: String,
});
record!(PutAccountPresetsNameReply { preset: Preset });

record!(GetPushVapidPublicKeyReply { public_key: String });
record!(GetPushSubscriptionReply { subscribed: bool });
record!(DeletePushSubscriptionBody {
    workspace_id: String,
});
record!(PostPushSubscribeBodyKeys {
    p256dh: String,
    auth: String,
});
record!(PostPushSubscribeBody {
    endpoint: String,
    keys: PostPushSubscribeBodyKeys,
    workspace_id: String,
    types: Vec<String>,
});
record!(PostPushSubscribeReply { status: String });
record!(DeletePushSubscribeBody { endpoint: String });
record!(PostTelemetryBody {
    action: String,
    workspace_id: String,
});
record!(PostBrowserTicketReply {
    ticket: String,
    expires_in: i64,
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
    import: AccountImport,
    text: String,
});
record!(AccountImport {
    id: String,
    status: String,
    created_at: String,
    finished_at: String,
    counts: AccountImportCounts,
    files: AccountImportFiles,
    reasons: Vec<String>,
    notes: Vec<String>,
    add_on_notes: Vec<DataNote>,
    approval: String,
});
record!(AccountImportCounts {
    workspaces: i64,
    tasks: i64,
    messages: i64,
    memories: i64,
    presets: i64,
    pano_docs: i64,
    settings: i64,
    events: i64,
    triggers: i64,
    workflows: i64,
    skills: i64,
    active_triggers: Vec<String>,
    active_steps: Vec<String>,
    add_ons: Vec<AccountImportAddOnCount>,
    schedules: Vec<String>,
    active_trigger_texts: Vec<String>,
    active_step_texts: Vec<String>,
    schedule_texts: Vec<String>,
    schedule_times: Vec<String>,
    completed_tasks: Vec<String>,
    completed_task_texts: Vec<String>,
    completed_workspaces: Vec<String>,
    shown: Vec<AccountImportList>,
    agent_texts: Vec<AccountImportText>,
    held_back: String,
    files: AccountImportFileCounts,
    unchanged: i64,
    skipped: Vec<String>,
});
record!(AccountImportAddOnCount {
    label: String,
    count: i64,
});
record!(AccountImportList {
    label: String,
    items: Vec<String>,
});
record!(AccountImportText {
    kind: String,
    title: String,
    text: String,
});
record!(AccountImportFileCounts {
    fetch: i64,
    from: Vec<String>,
    left: Vec<String>,
});
record!(AccountImportFiles {
    waiting: i64,
    r#in: i64,
    missing: Vec<AccountImportFilesMissing>,
});
record!(AccountImportFilesMissing {
    host: String,
    why: String,
    files: i64,
    names: Vec<String>,
});
record!(DataNote {
    text: String,
    link: String,
    link_text: String,
});

/// GET /api/v1/sentry — startSentry
pub fn get_sentry() -> Request<Value> {
    Request::new(Method::GET, "/api/v1/sentry", &[])
}
