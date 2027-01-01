// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Maintenance, machines and agent sessions.

use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
