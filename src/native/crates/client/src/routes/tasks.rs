// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Task lists, conversations and approvals.

use super::{PausedTaskPerson, TaskStatus};
use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(Automation {
    id: String,
    kind: String,
    title: String,
    workspace_id: String,
    event_id: String,
    event_name: String,
    workflow_id: String,
    workflow_name: String,
    cron_schedule: String,
    paused_at: String,
    made_by: PausedTaskPerson,
    changed_by: PausedTaskPerson,
});
record!(Task {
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
});
record!(TaskBlocker {
    id: String,
    workspace_id: String,
    title: String,
    status: TaskStatus,
});
record!(TaskEnvelope { task: Task });
record!(TaskDetailEnvelopePanoDocsItem {
    id: String,
    title: String,
});
record!(TaskDetailEnvelopeAgentDraft {
    turn: i64,
    text: String,
    thought: String,
});
record!(TaskDetailEnvelope {
    task: Task,
    state_transitions: Vec<TaskStateTransition>,
    timing: TaskTiming,
    pano_docs: Vec<TaskDetailEnvelopePanoDocsItem>,
    blocked_by: Vec<TaskBlocker>,
    blocks: Vec<TaskBlocker>,
    agent_draft: TaskDetailEnvelopeAgentDraft,
    updates_keep_omitted: bool,
});
record!(TaskStateTransition {
    from_state: String,
    to_state: String,
    by_user_id: String,
    agent: String,
    agent_model: String,
    created_at: String,
});
record!(TaskListTiming {
    worked_seconds: i64,
    working_since: String,
    status_since: String,
});
record!(TaskTiming {
    started_at: String,
    closed_at: String,
    start_to_close_seconds: i64,
    blocked_seconds: i64,
    needs_input_seconds: i64,
    worked_seconds: i64,
});
record!(TaskList {
    tasks: Vec<Task>,
});
record!(Message {
    client_key: String,
    id: String,
    created_at: String,
    task_id: String,
    user_id: String,
    sender: String,
    by_user_id: String,
    text: String,
    attachments: Vec<Attachment>,
    metadata: Value,
    agent: String,
    agent_model: String,
    agent_effort: String,
    waits_for_agent: bool,
    not_delivered: bool,
});
record!(ToolCall {
    id: String,
    created_at: String,
    task_id: String,
    tool_name: String,
    description: String,
    input_preview: String,
    status: String,
    output: String,
});
record!(TaskPlan {
    id: String,
    content: String,
    version: i64,
    created_at: String,
    updated_at: String,
});
record!(Attachment {
    id: String,
    filename: String,
    mime_type: String,
    data: String,
    url: String,
});

record!(GetTasksStatsReply {
    pending_tasks: i64,
    scheduled_tasks: i64,
});
record!(GetTasksOverviewReplyWorkspacesItemTasksItem {
    id: String,
    workspace_id: String,
    title: String,
    status: String,
    assignee: String,
    cron_schedule: String,
    missed_at: String,
    created_at: String,
    updated_at: String,
});
record!(GetTasksOverviewReplyWorkspacesItem {
    workspace_id: String,
    counts: Value,
    tasks: Vec<GetTasksOverviewReplyWorkspacesItemTasksItem>,
});
record!(GetTasksOverviewReply {
    workspaces: Vec<GetTasksOverviewReplyWorkspacesItem>,
});
record!(PostWorkspacesIdTasksBody {
    task: Task,
    pano_doc_id: String,
    blocker_task_ids: Vec<String>,
});
record!(GetWorkspacesIdTasksCountsReply {
    notstarted: i64,
    ongoing: i64,
    scheduled: i64,
    completed: i64,
    pending: i64,
    blocked: i64,
    queued: i64,
});
record!(GetWorkspacesIdTasksTaskIdToolCallsReply {
    tool_calls: Vec<ToolCall>,
});
record!(GetWorkspacesIdTasksTaskIdPlanReplyPlan {
    id: String,
    content: String,
    version: i64,
    created_at: String,
    updated_at: String,
});
record!(GetWorkspacesIdTasksTaskIdPlanReply {
    plan: GetWorkspacesIdTasksTaskIdPlanReplyPlan,
});
record!(GetWorkspacesIdTasksTaskIdPeopleReplyPeopleItem {
    id: String,
    name: String,
    picture: String,
    former: bool,
});
record!(GetWorkspacesIdTasksTaskIdPeopleReply {
    people: Vec<GetWorkspacesIdTasksTaskIdPeopleReplyPeopleItem>,
});
record!(PostWorkspacesIdTasksTaskIdRespondBodyResponse {
    action: String,
    text: String,
    attachments: Vec<Attachment>,
    metadata: Value,
    client_key: String,
});
record!(PostWorkspacesIdTasksTaskIdRespondBody {
    response: PostWorkspacesIdTasksTaskIdRespondBodyResponse,
});
record!(PostWorkspacesIdTasksTaskIdForkBody { message_id: String });
record!(PostWorkspacesIdTasksTaskIdReplyBodyReply {
    text: String,
    attachments: Vec<Attachment>,
    metadata: Value,
});
record!(PostWorkspacesIdTasksTaskIdReplyBody {
    reply: PostWorkspacesIdTasksTaskIdReplyBodyReply,
});
record!(PatchWorkspacesIdTasksTaskIdStatusBodyStatus { value: TaskStatus });
record!(PatchWorkspacesIdTasksTaskIdStatusBody {
    status: PatchWorkspacesIdTasksTaskIdStatusBodyStatus,
});
record!(PatchWorkspacesIdTasksTaskIdOrderBodyOrder { value: f64 });
record!(PatchWorkspacesIdTasksTaskIdOrderBody {
    order: PatchWorkspacesIdTasksTaskIdOrderBodyOrder,
});
record!(PatchWorkspacesIdTasksTaskIdAssigneeBodyAssignee { value: String });
record!(PatchWorkspacesIdTasksTaskIdAssigneeBody {
    assignee: PatchWorkspacesIdTasksTaskIdAssigneeBodyAssignee,
});
record!(PatchWorkspacesIdTasksTaskIdTitleBodyTitle { value: String });
record!(PatchWorkspacesIdTasksTaskIdTitleBody {
    title: PatchWorkspacesIdTasksTaskIdTitleBodyTitle,
});
record!(PatchWorkspacesIdTasksTaskIdBlockersBody {
    add_task_ids: Vec<String>,
    remove_task_ids: Vec<String>,
});
record!(PatchWorkspacesIdTasksTaskIdBlockersReply {
    task: Task,
    blocked_by: Vec<TaskBlocker>,
    blocks: Vec<TaskBlocker>,
});
record!(PatchWorkspacesIdTasksTaskIdWorkspaceBodyWorkspace { value: String });
record!(PatchWorkspacesIdTasksTaskIdWorkspaceBody {
    workspace: PatchWorkspacesIdTasksTaskIdWorkspaceBodyWorkspace,
});
record!(PatchWorkspacesIdTasksTaskIdWorkspaceReply {
    task: Task,
    turn_goes_on: bool,
});
record!(PostWorkspacesIdTasksTaskIdHandoffBody {
    agent: String,
    model: String,
    effort: String,
    text: String,
});
record!(PatchWorkspacesIdTasksTaskIdAllowAllBodyAllowAll { value: bool });
record!(PatchWorkspacesIdTasksTaskIdAllowAllBody {
    allow_all: PatchWorkspacesIdTasksTaskIdAllowAllBodyAllowAll,
});
record!(PutWorkspacesIdTasksTaskIdScheduledBody {
    task: Task,
    keep_omitted: bool,
});
record!(PostWorkspacesIdTasksTaskIdPermissionBody {
    message_id: String,
    request_id: String,
    behavior: String,
});
record!(PostWorkspacesIdTasksTaskIdElicitationBody {
    request_id: String,
    action: String,
    content: Value,
});
record!(PostWorkspacesIdTasksTaskIdA2uiActionsBody {
    message_id: String,
    surface_id: String,
    name: String,
    source_component_id: String,
    context: Value,
    user_message: String,
    data_model: Value,
});
record!(PostWorkspacesIdTasksTaskIdStopReply {
    stopped: bool,
    approvals_denied: i64,
});
record!(PostWorkspacesIdTasksTaskIdEndTurnReply {
    stopped: bool,
    approvals_denied: i64,
});
record!(PostWorkspacesIdTasksTaskIdMessagesMessageIdSendReply { task: Task });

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
