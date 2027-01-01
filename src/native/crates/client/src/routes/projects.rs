// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Team projects, milestones and issues.

use super::{TeamOwner, TeamTask, TeamWorkspace};
use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(IssueKeyResponse { issue_key: String });
record!(SetIssueKeyRequest { issue_key: String });
record!(SearchProjectsResponse {
    projects: Vec<Project>,
    next_cursor: String,
    caps: ProjectTeamCaps,
});
record!(Project {
    id: String,
    team_id: String,
    name: String,
    summary: String,
    description: String,
    icon: String,
    color: String,
    status: String,
    priority: String,
    lead: TeamOwner,
    start_date: String,
    target_date: String,
    sort_order: f64,
    created_by: TeamOwner,
    created_by_workspace_id: String,
    version: i64,
    counts: Value,
    progress: ProjectProgress,
    working: ProjectPeople,
    created_at: String,
    updated_at: String,
});
record!(ProjectProgress {
    completed: i64,
    total: i64,
    rejected: i64,
});
record!(ProjectPeople {
    people: Vec<TeamOwner>,
    total: i64,
});
record!(ProjectTeamCaps {
    max_projects: i64,
    max_active_projects: i64,
    project_count: i64,
    active_project_count: i64,
});
record!(ProjectResponse {
    project: Project,
    milestones: Vec<ProjectMilestone>,
    links: Vec<ProjectLink>,
    workspaces: Vec<ProjectWorkspace>,
    caps: ProjectCaps,
});
record!(ProjectMilestone {
    id: String,
    project_id: String,
    name: String,
    description: String,
    target_date: String,
    sort_order: f64,
    version: i64,
    done: i64,
    total: i64,
    created_at: String,
    updated_at: String,
});
record!(ProjectLink {
    id: String,
    project_id: String,
    kind: String,
    provider: String,
    url: String,
    doc_id: String,
    title: String,
    added_by: TeamOwner,
    by_workspace_id: String,
    created_at: String,
});
record!(ProjectWorkspace {
    project_id: String,
    workspace_id: String,
    name: String,
    team_workspace_id: String,
    shared_name: String,
    owner: TeamOwner,
    created_at: String,
});
record!(ProjectCaps {
    max_milestones: i64,
    max_links: i64,
    max_workspaces: i64,
    max_issues: i64,
    max_links_per_issue: i64,
    max_blockers_per_issue: i64,
});
record!(ProjectRequest {
    version: i64,
    name: String,
    summary: String,
    description: String,
    icon: String,
    color: String,
    status: String,
    priority: String,
    lead_user_id: String,
    start_date: String,
    target_date: String,
    sort_order: f64,
    issue_key: String,
    team_version: i64,
});
record!(MilestoneRequest {
    version: i64,
    name: String,
    description: String,
    target_date: String,
    sort_order: f64,
});
record!(ProjectLinkRequest {
    url: String,
    doc_id: String,
    title: String,
});
record!(ProjectWorkspaceRequest {
    workspace_id: String,
});
record!(SearchIssuesResponse {
    issues: Vec<Issue>,
    next_cursor: String,
});
record!(Issue {
    id: String,
    team_id: String,
    number: i64,
    identifier: String,
    project_id: String,
    project_name: String,
    milestone_id: String,
    milestone_name: String,
    parent_id: String,
    title: String,
    description: String,
    status: String,
    status_by_hand: bool,
    priority: String,
    sort_order: f64,
    created_by: TeamOwner,
    created_by_workspace_id: String,
    trigger_id: String,
    task_id: String,
    task_status: String,
    workspace: IssueWorkspace,
    assignee: TeamOwner,
    worker: TeamOwner,
    agent: String,
    due_date: String,
    started_at: String,
    completed_at: String,
    sub_issues: i64,
    sub_issues_completed: i64,
    tasks: i64,
    tasks_completed: i64,
    tasks_rejected: i64,
    blocked_by_open: i64,
    open_blockers: Vec<String>,
    version: i64,
    created_at: String,
    updated_at: String,
});
record!(IssueWorkspace {
    workspace_id: String,
    team_workspace_id: String,
    name: String,
});
record!(IssueResponse {
    issue: Issue,
    parent: Issue,
    sub_issues: Vec<Issue>,
    tasks: Vec<IssueTask>,
    links: Vec<IssueLink>,
    blocked_by: Vec<IssueBlocker>,
    blocks: Vec<IssueBlocker>,
});
record!(IssueTask {
    task_id: String,
    title: String,
    status: String,
    owner: TeamOwner,
    workspace: IssueWorkspace,
    agent: String,
    created_at: String,
    updated_at: String,
});
record!(IssueLink {
    id: String,
    issue_id: String,
    kind: String,
    provider: String,
    url: String,
    doc_id: String,
    task_id: String,
    title: String,
    source: String,
    from_task_id: String,
    from_task_title: String,
    added_by: TeamOwner,
    by_workspace_id: String,
    agent: String,
    workspace: String,
    created_at: String,
});
record!(IssueBlocker {
    id: String,
    identifier: String,
    title: String,
    status: String,
    project_id: String,
});
record!(IssueRequest {
    version: i64,
    title: String,
    description: String,
    status: String,
    priority: String,
    project_id: String,
    milestone_id: String,
    parent_id: String,
    assignee_user_id: String,
    due_date: String,
    sort_order: f64,
});
record!(WorkOnIssueResponse {
    issue: IssueResponse,
    task: TeamTask,
    workspace: TeamWorkspace,
    mapped_workspace_id: String,
    open_blockers: Vec<IssueBlocker>,
});
record!(WorkOnIssueRequest {
    workspace_id: String,
    assignee: String,
    allow_all_commands: bool,
    clear_context: bool,
    chosen_agent: String,
    chosen_model: String,
    chosen_effort: String,
    title: String,
    body: String,
});
record!(IssueLinkRequest {
    url: String,
    title: String,
    doc_id: String,
});
record!(IssueBlockerRequest { blocker_id: String });
record!(IssueHistoryResponse {
    activities: Vec<IssueActivity>,
    next_cursor: String,
});
record!(IssueActivity {
    id: String,
    issue_id: String,
    action: String,
    actor: TeamOwner,
    by_workspace_id: String,
    agent: String,
    from_id: String,
    to_id: String,
    from: String,
    to: String,
    task_id: String,
    task_title: String,
    workspace: String,
    link_id: String,
    link_kind: String,
    link_title: String,
    link_url: String,
    created_at: String,
});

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
) -> Request<Project> {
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
) -> Request<ProjectMilestone> {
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
) -> Request<ProjectMilestone> {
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
) -> Request<()> {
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
) -> Request<ProjectLink> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/projects/{id}/links",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id}/links/{link} — removeProjectLink
pub fn delete_teams_team_projects_id_links_link(team: &str, id: &str, link: &str) -> Request<()> {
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
) -> Request<ProjectWorkspace> {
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
) -> Request<()> {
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
pub fn patch_teams_team_issues_id(team: &str, id: &str, body: &IssueRequest) -> Request<Issue> {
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
pub fn delete_teams_team_issues_id_tasks_task(team: &str, id: &str, task: &str) -> Request<()> {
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
) -> Request<IssueLink> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/issues/{id}/links",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id}/links/{link} — removeIssueLink
pub fn delete_teams_team_issues_id_links_link(team: &str, id: &str, link: &str) -> Request<()> {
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
