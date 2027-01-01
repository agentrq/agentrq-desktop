// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Events, triggers, hooks and workflows.

use super::{Task, TaskList};
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// GET /api/v1/workspaces/{id}/webhooks/{hook} — getWebhook
pub fn get_workspaces_id_webhooks_hook(id: &str, hook: &str) -> Request<WebhookResponse> {
    Request::new(
        Method::GET,
        "/api/v1/workspaces/{id}/webhooks/{hook}",
        &[id, hook],
    )
}
