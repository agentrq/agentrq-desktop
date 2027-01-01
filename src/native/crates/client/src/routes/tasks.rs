// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Task lists, conversations and approvals.

use super::{PausedTaskPerson, TaskStatus};
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
