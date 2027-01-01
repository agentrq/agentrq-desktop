// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Events, triggers, hooks and workflows.

use super::{Task, TaskList};
use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(HookInputsItem {
    name: String,
    label: String,
    placeholder: String,
    r#type: String,
    items: String,
    secret: bool,
    from_provider: bool,
    required: bool,
});
record!(HookEventsItem {
    name: String,
    description: String,
});
record!(Hook {
    id: String,
    built_in: bool,
    name: String,
    version: String,
    description: String,
    icon: String,
    sha256: String,
    size_bytes: i64,
    abi_version: i64,
    inputs: Vec<HookInputsItem>,
    events: Vec<HookEventsItem>,
    enabled: bool,
    created_at: String,
    updated_at: String,
});
record!(HookRegistration {
    id: String,
    hook_id: String,
    hook_name: String,
    hook_available: bool,
    name: String,
    enabled: bool,
    inputs: Value,
    secrets_set: Vec<String>,
    routes: Value,
    url: String,
    url_with_token: String,
    allow_all_commands_events: Vec<String>,
    created_at: String,
    updated_at: String,
});
record!(HookDelivery {
    id: String,
    registration_id: String,
    received_at: String,
    status: String,
    attempts: i64,
    event_names: Vec<String>,
    error: String,
    duration_ms: i64,
    replayable: bool,
});
record!(HookRegistrationRequest {
    hook_id: String,
    name: String,
    enabled: bool,
    inputs: Value,
    routes: Value,
});
record!(Event {
    id: String,
    created_at: String,
    updated_at: String,
    name: String,
    payload_guidelines: String,
});
record!(EventTrigger {
    status: String,
    id: String,
    created_at: String,
    event_id: String,
    workspace_id: String,
    target_kind: String,
    target_id: String,
    title: String,
    body: String,
    assignee: String,
    cron_schedule: String,
    allow_all_commands: bool,
    emit_event_id: String,
});
record!(EventTriggerInput {
    workspace_id: String,
    target_kind: String,
    target_id: String,
    title: String,
    body: String,
    assignee: String,
    cron_schedule: String,
    allow_all_commands: bool,
    emit_event_id: String,
});
record!(Workflow {
    id: String,
    created_at: String,
    updated_at: String,
    name: String,
    description: String,
    start_event_id: String,
    layout: Value,
});
record!(WorkflowStep {
    id: String,
    created_at: String,
    workflow_id: String,
    event_id: String,
    workspace_id: String,
    emit_event_id: String,
    title: String,
    body: String,
    assignee: String,
    allow_all_commands: bool,
    status: String,
});

record!(GetEventsReply {
    events: Vec<Event>,
});
record!(PostEventsBody {
    name: String,
    payload_guidelines: String,
});
record!(PostEventsReply { event: Event });
record!(GetEventsIdReply { event: Event });
record!(PatchEventsIdBody {
    payload_guidelines: String,
});
record!(PatchEventsIdReply { event: Event });
record!(GetEventsIdTriggersReply {
    event_triggers: Vec<EventTrigger>,
    updates_keep_omitted: bool,
});
record!(PostEventsIdTriggersReply {
    event_trigger: EventTrigger,
});
record!(PatchEventsIdTriggersTriggerIdBody {
    workspace_id: String,
    target_kind: String,
    target_id: String,
    title: String,
    body: String,
    assignee: String,
    cron_schedule: String,
    allow_all_commands: bool,
    emit_event_id: String,
    keep_omitted: bool,
});
record!(PatchEventsIdTriggersTriggerIdReply {
    event_trigger: EventTrigger,
});
record!(GetEventsIdTasksReply {
    tasks: Vec<Task>,
    made: Value,
});
record!(GetHooksReply {
    hooks: Vec<Hook>,
    allow_user_hooks: bool,
});
record!(GetHooksRegistrationsReply {
    registrations: Vec<HookRegistration>,
});
record!(GetHooksRegistrationsIdDeliveriesReply {
    deliveries: Vec<HookDelivery>,
});
record!(GetWorkflowsReply {
    workflows: Vec<Workflow>,
});
record!(PostWorkflowsBody {
    name: String,
    description: String,
    start_event_id: String,
});
record!(PostWorkflowsReply { workflow: Workflow });
record!(GetWorkflowsIdReply { workflow: Workflow });
record!(PatchWorkflowsIdBody {
    name: String,
    description: String,
    start_event_id: String,
    layout: Value,
});
record!(PatchWorkflowsIdReply { workflow: Workflow });
record!(GetWorkflowsIdStepsReply {
    workflow_steps: Vec<WorkflowStep>,
    updates_keep_omitted: bool,
});
record!(PostWorkflowsIdStepsBody {
    event_id: String,
    workspace_id: String,
    emit_event_id: String,
    title: String,
    body: String,
    assignee: String,
    allow_all_commands: bool,
});
record!(PostWorkflowsIdStepsReply {
    workflow_step: WorkflowStep,
});
record!(PatchWorkflowsIdStepsStepIdBody {
    workspace_id: String,
    emit_event_id: String,
    title: String,
    body: String,
    assignee: String,
    allow_all_commands: bool,
});
record!(PatchWorkflowsIdStepsStepIdReply {
    workflow_step: WorkflowStep,
});
record!(GetWorkflowsIdTextReply {
    text: String,
    version: String,
});
record!(PutWorkflowsIdTextBody {
    text: String,
    version: String,
});
record!(PutWorkflowsIdTextReply {
    workflow: Workflow,
    step_count: i64,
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
    event_types: Vec<WebhookEventType>,
});
record!(WebhookEventType {
    r#type: String,
    description: String,
});
record!(ListWebhooksResponse {
    webhooks: Vec<Webhook>,
});
record!(Webhook {
    id: String,
    workspace_id: String,
    url: String,
    description: String,
    events: Vec<String>,
    enabled: bool,
    disabled_reason: String,
    failing_since: String,
    last_delivery_at: String,
    last_status: String,
    created_at: String,
    updated_at: String,
    secret: String,
    previous_secret_expires_at: String,
});
record!(WebhookResponse { webhook: Webhook });
record!(WebhookRequest {
    url: String,
    description: String,
    events: Vec<String>,
    enabled: bool,
});
record!(WebhookTest {
    delivery: WebhookDelivery,
});
record!(WebhookDelivery {
    id: String,
    message_id: String,
    event_type: String,
    status: i64,
    created_at: String,
});
record!(ListWebhookDeliveriesResponse {
    deliveries: Vec<WebhookDelivery>,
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
