// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! GPUI's executor uses virtual time. Keep loopback HTTP on a separate runtime
//! so a native request can finish while the window is draining its queue.
use super::*;
use crate::shell::actions::test_server::{Seen, Step, TestServer, reply};
use client::{api::Api, routes as r};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Normal,
    Choices,
    Closed { news_to_all: bool },
    TerminalAgent,
    Empty,
    Large,
    Changed,
    Forbidden,
    Missing,
    Failure,
    Offline,
}
use State::*;

const ADDONS: &[&str] = &["teams", "projects", "stripe", "authn", "webhook", "limits"];
struct Data {
    tasks: String,
    spaces: String,
    docs: String,
    webhook: Mutex<Value>,
    trigger: Mutex<Option<Value>>,
    invitation: Mutex<Option<Value>>,
    removed: Mutex<bool>,
    south: Mutex<bool>,
    share: Mutex<Option<Value>>,
    skill: Mutex<Value>,
    preferences: Mutex<Value>,
    project: Mutex<Value>,
    issue: Mutex<Value>,
    role: Mutex<String>,
    presets: Mutex<Vec<Value>>,
    workspace: Mutex<Value>,
    dependency: Mutex<Option<&'static str>>,
    detail: Mutex<Value>,
    custom_agent: Mutex<Value>,
    card_answer: Mutex<Value>,
    note: Mutex<Value>,
    shared: Mutex<bool>,
}
impl Data {
    fn new(large: bool) -> Self {
        let title = if large {
            "A long workspace title · 東京 ".repeat(8)
        } else {
            "North".into()
        };
        let tasks: Vec<_> = (1..=if large { 5000 } else { 2 })
            .map(|i| {
                json!({
                    "id":format!("t{i}"),"workspaceId":"w1","title":format!("{i} {title}"),
                    "status":"notstarted","assignee":"human"
                })
            })
            .collect();
        let spaces: Vec<_> = (1..=if large { 300 } else { 2 })
            .map(|i| json!({"id":format!("w{i}"),"name":format!("{title} {i}")}))
            .collect();
        let docs: Vec<_> = (1..=if large { 1000 } else { 2 })
            .map(|i| json!({"id":format!("w{i}"),"title":format!("{title} {i}"),"markdown":"Body"}))
            .collect();
        Self {
            webhook: Mutex::new(
                json!({"id":"wh","enabled":false,"url":"https://example.invalid/events","events":["task.created"]}),
            ),
            trigger: Mutex::new(None),
            invitation: Mutex::new(None),
            removed: Mutex::new(false),
            south: Mutex::new(false),
            share: Mutex::new(None),
            skill: Mutex::new(
                json!({"id":"review","name":"review","workspaceIds":["w1"],"enabled":true}),
            ),
            preferences: Mutex::new(json!({"display":{"timeFormat":"24h"},"email":{"news":"off"}})),
            dependency: Mutex::new(None),
            workspace: Mutex::new(json!({"id":"w1","name":"North 1"})),
            presets: Mutex::new(vec![
                json!({"name":"alpha","body":"First template"}),
                json!({"name":"beta","body":"Second template"}),
                json!({"name":"gamma","body":"Third template"}),
            ]),
            role: Mutex::new("member".into()),
            issue: Mutex::new(
                json!({"id":"i1","title":"Sample issue","identifier":"ST-1","projectId":"sample","projectName":"Studio","priority":"low","status":"backlog","version":3}),
            ),
            project: Mutex::new(
                json!({"id":"sample","name":"Studio","slug":"ST","version":1,"status":"ongoing"}),
            ),
            tasks: json!({"tasks":tasks}).to_string(),
            spaces: json!({"workspaces":spaces}).to_string(),
            note: Mutex::new(
                json!({"id":"w1","version":1,"title":"One","color":"yellow","markdown":"Body"}),
            ),
            shared: Mutex::new(false),
            card_answer: Mutex::new(Value::Null),
            custom_agent: Mutex::new(
                json!({"id":"review-bot","name":"Reviewer","command":["review","--stdio"]}),
            ),
            detail: Mutex::new(
                json!({"task":{"id":"t1","workspaceId":"w1","title":"First task","assignee":"human","status":"notstarted","messages":[{"id":"m","sender":"agent","text":"Hello"}]}}),
            ),
            docs: json!({"docs":docs}).to_string(),
        }
    }
    fn respond(&self, req: &Seen, state: State) -> Vec<Step> {
        let path = req
            .target
            .split('?')
            .next()
            .unwrap()
            .trim_start_matches("/api/v1/");
        let body = match path {
            "machines" if state == Choices => {
                json!({"machines":(["A","B","C"]).map(|id|json!({"id":id,"name":format!("Station {id}"),"online":true,"enabled":true,"version":"1.0.0"}))})
            }
            "machines/w1/acp-agents" | "machines/C/acp-agents" if state == Choices => {
                json!({"agents":[{"id":"review-bot","name":"Reviewer"}]})
            }
            "workspaces/w2/acp-models" | "workspaces/w1/acp-models" if state == Choices => {
                json!({"models":[{"id":"fast","name":"Swift"},{"id":"deep","name":"Thorough"}],
                       "modes":[{"id":"read","name":"Inspect"},{"id":"write","name":"Implement"}]})
            }
            "workspaces/f2/merge" if state == Choices => {
                return reply(
                    "422 Unprocessable Entity",
                    &[],
                    r#"{"error":{"message":"Still working"}}"#,
                );
            }
            "workspaces/f1/merge" | "workspaces/f10/merge" if state == Choices => {
                if path == "workspaces/f1/merge"
                    && serde_json::from_slice::<Value>(&req.body).unwrap()["deleteFolder"] == true
                {
                    return reply(
                        "409 Conflict",
                        &[],
                        r#"{"error":{"message":"Folder busy"}}"#,
                    );
                }
                json!({"parentId":"w1","movedTasks":1})
            }
            "workspaces/w1/forks" if state == Choices && req.method == "POST" => {
                json!({"workspace":{"id":"branch","name":"Review","forkOfId":"w1"}})
            }
            "workspaces/branch/agent" | "workspaces/w2/agent" if state == Choices => {
                json!({"session":{"id":"replacement","status":"running"}})
            }
            "workspaces/w1/tasks/form" | "workspaces/w1/tasks/url" if state == Choices => {
                let mode = path.rsplit('/').next().unwrap();
                let response = self.card_answer.lock().unwrap();
                let meta = json!({"type":"elicitation_request","mode":mode,"requestId":"choice",
                "status":response["action"].as_str().unwrap_or("pending"),"content":response["content"],
                "requestedSchema":{"properties":{
                  "paper":{"enum":["Matt","Gloss"]},
                  "size":{"oneOf":[{"const":"m","title":"Medium"},{"const":"l","title":"Large"}]},
                  "extras":{"type":"array","items":{"anyOf":[{"const":"b","title":"Binding"},{"const":"c","title":"Cover"}]}},
                  "delivery":{"type":"boolean","title":"Deliver"}
                }}});
                json!({"task":{"id":mode,"workspaceId":"w1","status":"ongoing","messages":[{"id":"question","sender":"agent","text":"Print options","metadata":meta}]}})
            }
            "workspaces/w1/tasks/form/elicitation"
            | "workspaces/w1/tasks/url/elicitation"
            | "workspaces/w1/tasks/card/a2ui/actions"
                if state == Choices =>
            {
                *self.card_answer.lock().unwrap() = serde_json::from_slice(&req.body).unwrap();
                json!({})
            }
            "workspaces/w1/tasks/card" if state == Choices => {
                let mut meta = choices::tasks::review_card();
                meta["answered"] = self.card_answer.lock().unwrap().clone();
                json!({"task":{"id":"card","workspaceId":"w1","status":"ongoing","messages":[{"id":"question","sender":"agent","metadata":meta}]}})
            }
            "workspaces/w1/tasks" | "workspaces/w1/tasks/t1/scheduled"
                if state == Choices && matches!(req.method.as_str(), "POST" | "PUT") =>
            {
                let body: Value = serde_json::from_slice(&req.body).unwrap();
                let mut row = self.detail.lock().unwrap();
                row["task"]
                    .as_object_mut()
                    .unwrap()
                    .extend(body["task"].as_object().unwrap().clone());
                row.clone()
            }
            "workspaces/w1/tasks/t1" if state == TerminalAgent => {
                json!({"task":{"id":"t1","workspaceId":"w1","title":"First task","assignee":"agent","status":"ongoing","chosenAgent":"claude-code","chosenModel":"sonnet","chosenEffort":"medium","messages":[{"id":"m","sender":"agent","text":"Hello"}]}})
            }
            "workspaces/w1/tasks/t1" if state == Choices && req.method == "DELETE" => {
                self.detail.lock().unwrap()["deleted"] = json!(true);
                json!({})
            }
            "workspaces/w1/tasks/t1" if state == Choices => self.detail.lock().unwrap().clone(),
            "workspaces/w1/tasks/t1/workspace" | "workspaces/w1/tasks/t1/order"
                if state == Choices =>
            {
                let body: Value = serde_json::from_slice(&req.body).unwrap();
                let mut detail = self.detail.lock().unwrap();
                let (field, key) = if path.ends_with("/order") {
                    ("sortOrder", "order")
                } else {
                    ("workspaceId", "workspace")
                };
                detail["task"][field] = body[key]["value"].clone();
                detail.clone()
            }
            "workspaces/w1/tasks/t1/status" if state == Choices => {
                let body: Value = serde_json::from_slice(&req.body).unwrap();
                let mut detail = self.detail.lock().unwrap();
                detail["task"]["status"] = body["status"]["value"].clone();
                detail.clone()
            }
            "workspaces/w1/tasks/t1/blockers" | "workspaces/w2/tasks/t2/blockers"
                if state == Choices =>
            {
                let reverse = path.ends_with("t2/blockers");
                let body: Value = serde_json::from_slice(&req.body).unwrap();
                let add = body["addTaskIds"].is_array();
                let mut detail = self.detail.lock().unwrap();
                let linked = if add {
                    json!([{"id":"t2","title":"2 North","status":"notstarted","workspaceId":if reverse {"w2"} else {"w1"}}])
                } else {
                    json!([])
                };
                if reverse {
                    detail["blocks"] = linked;
                    json!({"task":{"id":"t2","workspaceId":"w2"},"blockedBy":[],"blocks":[]})
                } else {
                    detail["blockedBy"] = linked;
                    detail["task"]["waitingOn"] = json!(usize::from(add));
                    detail.clone()
                }
            }
            "workspaces/w1/tasks/t1/respond" if state == Choices => {
                let body: Value = serde_json::from_slice(&req.body).unwrap();
                let mut detail = self.detail.lock().unwrap();
                let message =
                    json!({"id":"answer","sender":"human","text":body["response"]["text"]});
                detail["task"]["messages"]
                    .as_array_mut()
                    .unwrap()
                    .push(message.clone());
                json!({"message":message})
            }
            "tasks" if *self.south.lock().unwrap() => {
                json!({"tasks":[{"id":"t3","workspaceId":"w1","title":"South only","status":"notstarted"}]})
            }
            "tasks" if state == Choices && !req.target.contains("status=") => {
                let mut data: Value = serde_json::from_str(&self.tasks).unwrap();
                let detail = self.detail.lock().unwrap();
                for key in ["status", "workspaceId", "sortOrder"] {
                    if let Some(value) = detail["task"].get(key) {
                        data["tasks"][0][key] = value.clone();
                    }
                }
                if detail["deleted"] == true {
                    data["tasks"].as_array_mut().unwrap().remove(0);
                }
                data
            }
            "pano" if state == Choices && req.method == "GET" => {
                json!({"docs":[self.note.lock().unwrap().clone()]})
            }
            "pano/w1" if state == Choices => {
                let mut note = self.note.lock().unwrap();
                if req.method == "PUT" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    note["color"] = body["color"].clone();
                    note["markdown"] = body["markdown"].clone();
                }
                json!({"doc":*note})
            }
            "pano/w1/shares/sample" if state == Choices => {
                *self.shared.lock().unwrap() = req.method == "PUT";
                json!({})
            }
            "pano/w1/shares" if state == Choices && *self.shared.lock().unwrap() => {
                json!({"shares":[{"teamId":"sample"}]})
            }
            "workspaces/w1/tasks/t1/fork" if state == Choices => {
                json!({"task":{"id":"forked","workspaceId":"w1"}})
            }
            "machines/w1/custom-agents" | "machines/w1/custom-agents/review-bot"
                if state == Choices =>
            {
                let mut agent = self.custom_agent.lock().unwrap();
                if req.method != "GET" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    agent["command"] = body["command"].clone();
                    agent["name"] = body["name"].clone();
                }
                json!({"agents":[*agent]})
            }
            "stats" | "workspaces/w1/stats" if matches!(state, Choices | Changed) => {
                json!({"summary":{"messages":5}})
            }
            "stats/latency" | "workspaces/w1/stats/latency" if state == Choices => {
                json!({"summary":{"closed":0}})
            }
            "stats/latency" | "workspaces/w1/stats/latency" if state == Changed => {
                return reply(
                    "403 Forbidden",
                    &[],
                    r#"{"error":{"message":"Latency access denied"}}"#,
                );
            }
            "github" if state == Choices => json!({"enabled":true}),
            "workspaces/w1/git-sync" | "teams/sample/team-workspaces/sample/git-sync"
                if state == Choices =>
            {
                json!({"repositories":[
                {"provider":"github","repo":"qa/alpha"},{"provider":"github","repo":"qa/beta"},{"provider":"github","repo":"qa/gamma"}]})
            }
            "teams/sample/projects/sample" if state == Choices => {
                let mut project = self.project.lock().unwrap();
                if req.method == "PATCH" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    if body["leadUserId"] == "b" {
                        project["lead"] = json!({"userId":"b","name":"Robin"});
                    }
                    project
                        .as_object_mut()
                        .unwrap()
                        .extend(body.as_object().unwrap().clone());
                }
                json!({"project":*project,"milestones":[{"id":"ms","name":"Ready","version":1}]})
            }
            "teams/sample/workspaces" if matches!(state, Choices | Changed) => {
                let mut rows = json!([
                {"teamWorkspaceId":"sample","id":"ws1","name":"Alpha","owner":{"userId":"u","name":"Tester"},"tasks":true},
                {"teamWorkspaceId":"sample","id":"ws2","name":"Delta","owner":{"userId":"u","name":"Tester"},"tasks":true},
                {"teamWorkspaceId":"b","name":"Beta"},{"teamWorkspaceId":"c","name":"Gamma"}]);
                if state == Changed {
                    rows[1]["teamWorkspaceId"] = json!("delta");
                    rows[2]["id"] = json!("ws3");
                    rows[2]["owner"] = json!({"userId":"b","name":"Robin"});
                }
                if self.share.lock().unwrap().is_some() {
                    rows.as_array_mut()
                        .unwrap()
                        .push(json!({"id":"w1","name":"First space"}));
                }
                json!({"workspaces":rows})
            }
            "workspaces/w1/shares/sample" if state == Choices => {
                let mut share = self.share.lock().unwrap();
                if req.method == "DELETE" {
                    *share = None;
                    return reply("204 No Content", &[], "");
                }
                let mut body: Value = serde_json::from_slice(&req.body).unwrap();
                body["teamId"] = json!("sample");
                *share = Some(body.clone());
                body
            }
            "workspaces/w1/shares" if state == Choices => {
                json!({"shares":self.share.lock().unwrap().iter().cloned().collect::<Vec<_>>()})
            }
            "workspaces/w1/webhooks/wh" if state == Choices => {
                let mut hook = self.webhook.lock().unwrap();
                if req.method == "PATCH" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    hook.as_object_mut()
                        .unwrap()
                        .extend(body.as_object().unwrap().clone());
                }
                json!({"webhook":*hook})
            }
            "webhooks/eventTypes" => {
                json!({"eventTypes":[{"type":"task.created"},{"type":"task.status"}]})
            }
            "workspaces/w1/webhooks/wh/deliveries" => json!({"deliveries":[]}),
            "account/settings" if matches!(state, Choices | Changed | Closed { .. }) => {
                let mut settings = self.preferences.lock().unwrap();
                if req.method == "PUT" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    settings
                        .as_object_mut()
                        .unwrap()
                        .extend(body.as_object().unwrap().clone());
                }
                if matches!(state, Changed | Closed { news_to_all: true }) {
                    json!({"settings":*settings,"newsToAll":true})
                } else {
                    json!({"settings":*settings})
                }
            }
            "skills/review" | "workspaces/w1/skills/review" | "workspaces/w2/skills/review"
                if state == Choices =>
            {
                let mut skill = self.skill.lock().unwrap();
                if req.method == "PATCH" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    if path == "skills/review" {
                        skill["enabled"] = body["enabled"].clone();
                    } else if path == "workspaces/w1/skills/review" {
                        skill["workspaceEnabled"] = body["enabled"].clone();
                    } else if body["enabled"] == true {
                        skill["workspaceIds"] = json!(["w1", "w2"]);
                    }
                }
                json!({"skill":*skill})
            }
            "skills/import" | "teams/sample/team-workspaces/sample/skills/import"
                if state == Choices =>
            {
                let body: Value = serde_json::from_slice(&req.body).unwrap();
                if body["list"] == true {
                    json!({"tooLarge":true,"candidates":[{"path":"docs/check","name":"review"},{"path":"docs/test","name":"test"}]})
                } else {
                    json!({"imported":[{"name":"review"}]})
                }
            }
            "billing" | "billing/refresh" if matches!(state, Choices | Changed) => {
                let offer = json!({"id":1,"name":"Studio","seatMonth":1200,"seatYear":12000,"agentMonth":400,"agentYear":4000,"agentsIncluded":2,"agentsMost":10});
                if state == Changed {
                    json!({"plan":offer,"seats":4,"people":3,"seatsMost":100,"status":"active","period":"month","billed":true,"seatAmount":1200,"agentAmount":400,"extraAgents":0,"paidUntil":"2027-02-01T12:00:00Z","offers":[offer]})
                } else {
                    json!({"status":"none","canSubscribe":true,"people":2,"seatsMost":100,"offers":[offer],"terms":{"url":"https://example.invalid/terms","version":"1.0"},"refunds":"No refunds.","renewals":{"month":"I agree to automatic monthly renewal.","year":"I agree to automatic yearly renewal."}})
                }
            }
            "billing/checkout" => json!({"url":"https://example.invalid/checkout"}),
            "billing/quote" => {
                json!({"atOnce":true,"due":875,"from":"2027-02-01T12:00:00Z","recurring":48000,"revision":12})
            }
            "billing/change" => json!({"payUrl":"https://example.invalid/change"}),
            "workspaces/w1" | "workspaces/created" if state == Choices => {
                let mut workspace = self.workspace.lock().unwrap();
                if req.method == "PATCH" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    workspace
                        .as_object_mut()
                        .unwrap()
                        .extend(body["workspace"].as_object().unwrap().clone());
                }
                json!({"workspace":*workspace,"updatesKeepOmitted":true})
            }
            "workspaces" if state == Choices && req.method == "POST" => {
                let mut workspace = self.workspace.lock().unwrap();
                *workspace =
                    serde_json::from_slice::<Value>(&req.body).unwrap()["workspace"].clone();
                workspace["id"] = json!("created");
                json!({"workspace":*workspace})
            }
            "workspaces/w1/presets"
            | "account/presets"
            | "account/presets/alpha"
            | "workspaces/w1/presets/alpha"
            | "workspaces/w1/presets/review"
            | "account/presets/review"
                if state == Choices =>
            {
                let mut presets = self.presets.lock().unwrap();
                if let Some((_, name)) = path.split_once("/presets/") {
                    presets.retain(|v| v["name"] != name);
                }
                if matches!(req.method.as_str(), "POST" | "PUT") {
                    presets.push(serde_json::from_slice(&req.body).unwrap());
                }
                if req.method == "DELETE" {
                    return reply("204 No Content", &[], "");
                }
                json!({"presets":*presets})
            }
            "hooks/registrations/reg" if state == Choices => {
                json!({"id":"reg","name":"Review","hookId":"c","routes":{"update":"w1"}})
            }
            "hooks" if state == Choices => json!({"hooks":[
                {"id":"a","name":"Alpha","enabled":true},{"id":"b","name":"Beta","enabled":true},{"id":"c","name":"Gamma","enabled":true,"events":[{"name":"update"}]}]}),
            "teams/sample/issues/i1/blockers/i2" | "teams/sample/issues/i2/blockers/i1"
                if state == Choices && req.method == "DELETE" =>
            {
                *self.dependency.lock().unwrap() = None;
                return reply("204 No Content", &[], "");
            }
            "teams/sample/issues/i1/blockers" | "teams/sample/issues/i2/blockers"
                if state == Choices =>
            {
                *self.dependency.lock().unwrap() = Some(if path.ends_with("i1/blockers") {
                    "blockedBy"
                } else {
                    "blocks"
                });
                json!({})
            }
            "teams/sample/issues" | "teams/sample/issues/i1" | "teams/sample/issues/ST-1"
                if state == Choices =>
            {
                let mut issue = self.issue.lock().unwrap();
                if req.method == "PATCH" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    issue
                        .as_object_mut()
                        .unwrap()
                        .extend(body.as_object().unwrap().clone());
                }
                let parent = json!({"id":"i2","identifier":"ST-2","title":"Planning","projectId":issue["projectId"],"status":"backlog","version":1});
                if path.ends_with("/issues") {
                    json!({"issues":[*issue,parent]})
                } else {
                    if issue["assigneeUserId"] == "b" {
                        issue["assignee"] = json!({"userId":"b","name":"Robin"});
                    }
                    if issue["projectId"] == "other" {
                        issue["projectName"] = json!("Launch");
                    }
                    issue["milestoneName"] = match issue["milestoneId"].as_str() {
                        Some("m") => json!("Pilot"),
                        Some("ms") => json!("Ready"),
                        _ => Value::Null,
                    };
                    let mut detail = json!({"issue":*issue,"parent":(issue["parentId"]=="i2").then_some(&parent)});
                    if let Some(key) = *self.dependency.lock().unwrap() {
                        detail[key] = json!([parent]);
                    }
                    detail
                }
            }
            "organization/members/b" if state == Choices => {
                let body: Value = serde_json::from_slice(&req.body).unwrap();
                *self.role.lock().unwrap() = body["role"].as_str().unwrap().into();
                json!({})
            }
            "organization" if state == Choices => {
                json!({"organization":{"name":"QA","id":"qa","invitePeople":true,"people":2,"seats":4,"members":[{"userId":"u","name":"Tester","role":"admin","founder":true},{"userId":"b","name":"Robin","role":*self.role.lock().unwrap()}]}})
            }
            "workspaces/w1/skills" if state == Choices => {
                json!({"skills":[*self.skill.lock().unwrap()]})
            }
            "workspaces/w1/team-skills/ts" if state == Choices => {
                self.skill.lock().unwrap()["teamOn"] =
                    serde_json::from_slice::<Value>(&req.body).unwrap()["on"].clone();
                json!({})
            }
            "workspaces/w1/team-skills" if state == Choices => {
                json!({"skills":[{"name":"triage","id":"ts","on":self.skill.lock().unwrap()["teamOn"]==true}],"teamWorkspaces":[
                {"id":"a","name":"Alpha","teamName":"QA"},{"id":"b","name":"Beta","teamName":"QA"},{"id":"c","name":"Gamma","teamName":"QA"}]})
            }
            "teams/sample/projects" if state == Choices => json!({"projects":[
                {"id":"sample","name":"Studio","status":"ongoing"},{"id":"other","name":"Launch","status":"ongoing"}]}),
            "teams/sample/projects/other" if state == Choices => {
                json!({"project":{"id":"other","name":"Launch"},"milestones":[{"id":"m","name":"Pilot"}]})
            }
            "teams/sample/members/b" if req.method == "DELETE" && state == Choices => {
                *self.removed.lock().unwrap() = true;
                return reply("204 No Content", &[], "");
            }
            "teams/sample/members" if state == Choices && !*self.removed.lock().unwrap() => {
                json!({"members":[{"you":true,"userId":"u","name":"Tester"},{"userId":"b","name":"Robin"}]})
            }
            "teams/sample/issue-key" if state == Choices => json!({"issueKey":"STU"}),
            "workspaces" if state == Choices => json!({"workspaces":[
                {"id":"w1","name":"First space","workingDirectory":"/first"},{"id":"w2","name":"Middle space","workingDirectory":"/middle"},{"id":"w3","name":"Last space","workingDirectory":"/last"}]}),
            "events" if state == Choices => json!({"events":[
                {"id":"w1","name":"alert"},{"id":"e2","name":"middle_event"},{"id":"e3","name":"last_event"}]}),
            "events/w1" if state == Choices => json!({"event":{"id":"w1","name":"alert"}}),
            "workflows" if state == Choices => json!({"workflows":[
                {"id":"wf1","name":"First flow","startEventId":"w1"},
                {"id":"wf2","name":"Last flow","startEventId":"e3"}]}),
            "workflows/w1" if state == Choices => {
                json!({"workflow":{"id":"w1","name":"build","startEventId":"w1"}})
            }
            "workflows/w1/steps" if state == Choices => {
                json!({"updatesKeepOmitted":true,"workflowSteps":[
                {"id":"step","eventId":"w1","title":"Existing","workspaceId":"w1","assignee":"agent"}]})
            }
            "events/w1/triggers" if state == Choices => {
                let mut saved = self.trigger.lock().unwrap();
                if req.method == "POST" {
                    let mut body: Value = serde_json::from_slice(&req.body).unwrap();
                    body["id"] = json!("created");
                    body["eventId"] = json!("w1");
                    *saved = Some(body);
                }
                let mut rows = vec![
                    json!({"id":"trigger","eventId":"w1","title":"Existing","workspaceId":"w1","assignee":"agent"}),
                ];
                rows.extend(saved.iter().cloned());
                json!({"updatesKeepOmitted":true,"eventTriggers":rows})
            }
            "pano" if req.method == "POST" => {
                json!({"doc":{"id":"result","title":"sweep","markdown":"work"}})
            }
            "workspaces" if req.method == "POST" => {
                json!({"workspace":{"id":"created","name":"sweep"}})
            }
            "events" if req.method == "POST" => json!({"event":{"id":"created","name":"sweep"}}),
            "workflows" if req.method == "POST" => {
                json!({"workflow":{"id":"created","name":"sweep"}})
            }
            "teams" if req.method == "POST" => json!({"id":"created","name":"sweep"}),
            "organization-invitations" => {
                json!({"invitations":[{"id":"invite","invitedByName":"Team","organizationName":"Design","role":"member","email":"u@example.test"}]})
            }
            "teams/sample/members" => {
                json!({"members":[{"you":true,"userId":"u","name":"Tester"}]})
            }
            "teams/sample/invitations" if state == Choices => {
                let mut pending = self.invitation.lock().unwrap();
                if req.method == "POST" {
                    let body: Value = serde_json::from_slice(&req.body).unwrap();
                    *pending = Some(json!({"id":"new","email":body["email"]}));
                    json!({"emailSent":true})
                } else {
                    json!({"invitations":pending.iter().cloned().collect::<Vec<_>>()})
                }
            }
            "teams/sample/invitations/new" if state == Choices && req.method == "DELETE" => {
                *self.invitation.lock().unwrap() = None;
                json!({"version":2})
            }
            "teams/sample/invitations" => json!({"invitations":[]}),
            "public/addons/stripe/emails" => json!({"offered": state == Choices}),
            "auth/invitation" => {
                json!({"invitation":{"id":"sample","organizationName":"Design","email":"kai@example.org","role":"member"}})
            }
            "auth/config" => {
                json!({"rootLoginEnabled":true,"oauth2Providers":[{"id":"test","name":"Test"}]})
            }
            "organization/workspaces/w1/move" if state == Choices && req.method == "POST" => {
                return reply("204 No Content", &[], "");
            }
            "organizations" if state == Choices => {
                json!({"accounts":[{"accountId":"u","name":"North","role":"admin"},{"accountId":"south","name":"South","role":"member"}]})
            }
            "auth/refresh/account" if state == Choices => {
                *self.south.lock().unwrap() =
                    serde_json::from_slice::<Value>(&req.body).unwrap()["accountId"] == "south";
                json!({})
            }
            "auth/user" if matches!(state, Closed { .. }) => {
                json!({"id":"u","accountId":"u","addons":ADDONS,"closed":{"pages":["/billing"]}})
            }
            "auth/user" if *self.south.lock().unwrap() => {
                json!({"id":"u","accountId":"south","name":"Tester","organizationName":"South","organizationRole":"member","addons":ADDONS})
            }
            "auth/user" => {
                json!({"id":"u","accountId":"u","name":"Tester","organizationName":"North","organizationRole":"owner","email":"u@example.test","addons":ADDONS})
            }
            "workspaces" if state == Changed => {
                json!({"workspaces":[{"id":"w1","name":"Changed remotely"},{"id":"w2","name":"North 2"}]})
            }
            "tasks" if state == Changed => {
                json!({"tasks":[{"id":"t1","workspaceId":"w1","title":"Remote task","status":"notstarted"}]})
            }
            "teams/sample/team-workspaces/sample" if state == Changed => {
                json!({"name":"Studio","mission":"Remote edit","version":2})
            }
            "teams/sample/team-workspaces/sample" if state != Empty => {
                json!({"name":"Studio","mission":"Old","version":1})
            }
            "events/w1" if state == Changed => {
                json!({"event":{"id":"w1","name":"Alert","payloadGuidelines":"Remote edit"}})
            }
            "workflows/w1" if state == Changed => {
                json!({"workflow":{"id":"w1","name":"Remote edit","steps":[]}})
            }
            "pano/w1" if state == Changed => {
                json!({"doc":{"id":"w1","title":"One","markdown":"Remote edit"}})
            }
            _ if state == Empty => {
                json!({"workspaces":[],"tasks":[],"machines":[],"docs":[],"events":[],"hooks":[],"teams":[],"sessions":[],"workflows":[],"subscriptions":[]})
            }
            "workspaces" => return reply("200 OK", &[], &self.spaces),
            "teams/sample/projects/sample" => {
                json!({"project":{"id":"sample","name":"Studio","slug":"ST","version":1,"status":"ongoing"},"milestones":[]})
            }
            "teams/sample/issues" => {
                json!({"issues":[{"id":"i1","title":"Sample issue","identifier":"ST-1","projectId":"sample","status":"backlog","version":3}]})
            }
            "tasks" if req.target.contains("status=notstarted") => {
                json!({"tasks":[{"id":"t1","title":"Drag task","workspaceId":"w1","status":"notstarted","assignee":"human"}]})
            }
            "tasks" if req.target.contains("status=") => json!({"tasks":[]}),
            "tasks" => return reply("200 OK", &[], &self.tasks),
            "pano" | "teams/sample/pano" => return reply("200 OK", &[], &self.docs),
            "workspaces/old" | "workspaces/w1" => json!({"workspace":{"id":"w1","name":"North 1"}}),
            "workspaces/w1/tasks/t1" | "teams/sample/tasks/t1" => {
                json!({"task":{"id":"t1","title":"First task","workspaceId":"w1","status":"notstarted","messages":[{"id":"m","text":"Hello"}]}})
            }
            "workspaces/w1/memories" => json!({"memories":[{"name":"memory.md"}]}),
            "workspaces/w1/memories/memory.md" => {
                json!({"memory":{"content":"![Blue sky](/api/v1/pano/images/files/pic)"}})
            }
            "workspaces/w1/skills/pictures" => {
                json!({"skill":{"id":"pictures","name":"pictures","files":[{"path":"SKILL.md"}]}})
            }
            "workspaces/w1/skills/pictures/files/SKILL.md" => {
                json!({"file":{"content":"![Blue sky](/api/v1/pano/images/files/pic)"}})
            }
            "pano/gallery" => {
                let messages = json!([{"version":"1.0","createSurface":{"surfaceId":"note","components":[
                {"id":"root","component":"Column","children":["first","second"]},
                {"id":"first","component":"Image","description":"Hill","url":"attachment:lake.jpg"},
                {"id":"second","component":"Image","description":"Cloud","url":"/storage/note.jpg"}
                ]}}]);
                json!({"doc":{"id":"gallery","title":"Photo","markdown":format!("```a2ui\n{messages}\n```"),"files":[{"id":"one","filename":"lake.jpg"},{"id":"two","filename":"cloud.jpg","url":"/storage/note.jpg"}]}})
            }
            "workspaces/w1/tasks/gallery" | "workspaces/w1/tasks/ask" => {
                let task = path.rsplit('/').next().unwrap();
                let components = json!([
                  {"id":"root","component":"Tabs","tabs":[{"title":"Views","child":"list"},{"title":"Poster","child":"movie"}]},
                  {"id":"list","component":"List","children":["column"]},
                  {"id":"column","component":"Column","children":["lake","ridge","snow"]},
                  {"id":"lake","component":"Image","description":"Lake","url":"attachment:lake.jpg","variant":"smallFeature"},
                  {"id":"ridge","component":"Image","description":"Ridge","url":"/storage/ridge.jpg","variant":"smallFeature"},
                  {"id":"snow","component":"Image","description":"Snow","url":format!("/api/v1/workspaces/w1/tasks/{task}/attachments/three"),"variant":"smallFeature"},
                  {"id":"movie","component":"Video","description":"Mountain film","url":"attachment:film.mp4","posterUrl":"attachment:lake.jpg"}
                ]);
                let ask = task == "ask";
                let mut metadata = json!({"type":"a2ui","messages":[{"createSurface":{"surfaceId":"views","components":components}}]});
                if ask {
                    metadata["type"] = json!("elicitation_request");
                    metadata["mode"] = json!("a2ui");
                }
                json!({"task":{"id":task,"workspaceId":"w1","title":"Gallery","status":"ongoing","messages":[{"id":"views","sender":"agent","metadata":metadata,"attachments":[
                    {"id":"one","filename":"lake.jpg","mimeType":"image/jpeg"},
                    {"id":"two","filename":"ridge.jpg","url":"/storage/ridge.jpg","mimeType":"image/jpeg"},
                    {"id":"three","filename":"snow.jpg","mimeType":"image/jpeg"},
                    {"id":"four","filename":"film.mp4","mimeType":"video/mp4"}
                ]}]}})
            }
            "pano/gallery/files/one" | "workspaces/w1/tasks/ask/attachments/one"
                if state == Changed =>
            {
                return reply("403 Forbidden", &[], "");
            }
            "pano/gallery/files/one"
            | "pano/gallery/files/two"
            | "workspaces/w1/tasks/ask/attachments/one"
            | "workspaces/w1/tasks/ask/attachments/two"
            | "workspaces/w1/tasks/ask/attachments/three"
            | "workspaces/w1/tasks/gallery/attachments/one"
            | "workspaces/w1/tasks/gallery/attachments/two"
            | "workspaces/w1/tasks/gallery/attachments/three" => {
                use base64::{Engine, engine::general_purpose::STANDARD};
                // Generated 8 x 5 JPEG.
                let bytes=STANDARD.decode("/9j/2wBDAAYEBQYFBAYGBQYHBwYIChAKCgkJChQODwwQFxQYGBcUFhYaHSUfGhsjHBYWICwgIyYnKSopGR8tMC0oMCUoKSj/2wBDAQcHBwoIChMKChMoGhYaKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCj/wAARCAAFAAgDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAX/xAAeEAABBAEFAAAAAAAAAAAAAAACAAEEEQMFBzFRof/EABQBAQAAAAAAAAAAAAAAAAAAAAX/xAAXEQADAQAAAAAAAAAAAAAAAAAAAREh/9oADAMBAAIRAxEAPwCHG3S1uNDtwj5jOwd8o31xVP6iIkVgFEf/2Q==").unwrap();
                return vec![Step::Send(format!("HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",bytes.len()).into_bytes()),Step::Send(bytes)];
            }
            "workspaces/w1/tasks/photos" => {
                json!({"task":{"id":"photos","workspaceId":"w1","title":"Photos","status":"notstarted","body":"![Blue sky](sky.png)","attachments":[{"filename":"sky.png","id":"original","mimeType":"image/png"}],"messages":[{"id":"comment","sender":"agent","text":"![More sky](attachment:cloud.png)","attachments":[{"filename":"cloud.png","id":"reply","mimeType":"image/png"}]}]}})
            }
            "pano/images" | "teams/sample/pano/images" => {
                json!({"doc":{"id":"images","title":"Photo","markdown":"![Blue sky](sky.png)\n\n![Missing](bad.png)","files":[{"id":"pic","filename":"sky.png","mimeType":"image/png"},{"id":"bad","filename":"bad.png","mimeType":"image/png"}]}})
            }
            "workspaces/w1/tasks/photos/attachments/original"
            | "workspaces/w1/tasks/photos/attachments/reply"
            | "pano/images/files/pic"
            | "teams/sample/pano/images/files/pic" => {
                use base64::{Engine, engine::general_purpose::STANDARD};
                let bytes = STANDARD.decode(inline_image::PNG).unwrap();
                return vec![Step::Send(format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",bytes.len()).into_bytes()),Step::Send(bytes)];
            }
            "pano/images/files/bad" | "teams/sample/pano/images/files/bad" => {
                return reply("403 Forbidden", &[], "");
            }
            "pano/w1" | "teams/sample/pano/sample" => {
                json!({"doc":{"id":"w1","title":"One","markdown":"Body"}})
            }
            "workspaces/w1/tasks"
                if state == Changed && req.target.contains("status=notstarted") =>
            {
                let mut rows: Value = serde_json::from_str(&self.tasks).unwrap();
                // These two rows exercise queue steps, not human assignments.
                for row in rows["tasks"].as_array_mut().unwrap() {
                    row["assignee"] = json!("agent");
                }
                rows["tasks"][1]["sortOrder"] = json!(10);
                rows["tasks"][0]["sortOrder"] =
                    self.detail.lock().unwrap()["task"]["sortOrder"].clone();
                rows
            }
            "workspaces/w1/tasks"
                if state == Choices && self.detail.lock().unwrap()["deleted"] == true =>
            {
                json!({"tasks":[]})
            }
            // Repeat t1 across status reads as if it changed lanes mid-fetch.
            "teams/sample/tasks" if state == Choices => json!({"tasks":[
                {"id":"a","workspaceId":"ws1","title":"Alpha task","status":"notstarted"},
                {"id":"d","workspaceId":"ws2","title":"Delta task","status":"notstarted"},
                {"id":"b","workspaceId":"ws3","title":"Beta task","status":"notstarted"}]}),
            "teams/sample/tasks" | "workspaces/w1/tasks" => {
                json!({"tasks":[{"id":"t1","workspaceId":"w1","title":"First task","status":"notstarted"}]})
            }
            "teams/sample" => json!({"id":"sample","name":"North","version":1,"role":"owner"}),
            "teams" => json!({"teams":[{"id":"sample","name":"North","version":1,"role":"owner"}]}),
            "machines" => json!({"machines":[{"id":"w1","name":"Station","online":true}]}),
            "machines/w1" => {
                json!({"machine":{"id":"w1","name":"Station","online":true,"maxSessions":3}})
            }
            "sessions/w1/restart" | "sessions/replacement" => {
                json!({"session":{"id":"replacement","machineId":"w1","workspaceId":"w1","status":"running","kind":"agent"}})
            }
            "workspaces/w1/session" if state == TerminalAgent => {
                json!({"session":{"id":"s","machineId":"station","status":"running","kind":"claude-code","model":"opus","effort":"high"}})
            }
            "workspaces/w1/acp-models" if state == TerminalAgent => {
                json!({"models":[{"id":"opus","name":"Opus"},{"id":"sonnet","name":"Sonnet"}]})
            }
            "workspaces/w1/session" if state == Choices => {
                json!({"session":{"id":"w1","status":"running"}})
            }
            "sessions/w1" => {
                json!({"session":{"id":"w1","machineId":"w1","workspaceId":"w1","status":"running","kind":"agent"}})
            }
            "events" => json!({"events":[{"id":"w1","name":"Alert"}]}),
            "events/w1" => json!({"event":{"id":"w1","name":"Alert"}}),
            "workflows" => json!({"workflows":[{"id":"w1","name":"Build"}]}),
            "workflows/w1" => json!({"workflow":{"id":"w1","name":"Build","steps":[]}}),
            "account/settings" => json!({"settings":{"clock":"24h"}}),
            "billing/founded" => json!({"subscriptions":[]}),
            _ => json!({}),
        };
        reply("200 OK", &[], &body.to_string())
    }
}
struct Harness {
    server: TestServer,
    api: Api,
    state: Arc<Mutex<(State, bool)>>,
    _stop: tokio::sync::oneshot::Sender<()>,
    rt: tokio::runtime::Runtime,
}
impl Harness {
    fn new() -> Self {
        let state = Arc::new(Mutex::new((Normal, false)));
        let mode = state.clone();
        let data = Data::new(false);
        let large = Data::new(true);
        let runtime = || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
        };
        let rt = runtime();
        let (tx, rx) = std::sync::mpsc::channel();
        let (_stop, stop) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let rt = runtime();
            let server = rt.block_on(TestServer::start(move |req| {
                let (state, writes_only) = *mode.lock().unwrap();
                if writes_only && req.method == "GET" {
                    return data.respond(req, Normal);
                }
                let (code, message) = match state {
                    Normal | Empty | Changed | Choices | Closed { .. } | TerminalAgent => {
                        return data.respond(req, state);
                    }
                    Large => return large.respond(req, Large),
                    Forbidden => ("403 Forbidden", "Access denied"),
                    Missing => ("404 Not Found", "Not found"),
                    Failure => ("500 Internal Server Error", "Server error"),
                    Offline => return vec![],
                };
                reply(code, &[], &json!({"error":{"message":message}}).to_string())
            }));
            tx.send(server).unwrap();
            let _ = rt.block_on(stop);
        });
        let server = rx.recv().unwrap();
        let api = Api::new(&server.url).unwrap();
        Self {
            server,
            state,
            rt,
            api,
            _stop,
        }
    }
    fn mode(&self, state: State) {
        *self.state.lock().unwrap() = (state, false);
    }
    fn count(&self) -> usize {
        self.server.seen.lock().unwrap().len()
    }
    fn board(&self) -> client::api::Result<Board> {
        self.rt.block_on(async {
            let tasks = r::get_tasks()
                .send(&self.api)
                .await?
                .tasks
                .unwrap_or_default();
            let spaces = r::get_workspaces()
                .send(&self.api)
                .await?
                .workspaces
                .unwrap_or_default();
            Ok(Board {
                tasks: tasks
                    .into_iter()
                    .filter_map(crate::records::summary)
                    .collect(),
                spaces: spaces
                    .into_iter()
                    .filter_map(crate::records::workspace)
                    .collect(),
                ..Default::default()
            })
        })
    }
}

type Commands = async_channel::Receiver<Command>;
impl Harness {
    fn pump(&self, app: &Entity<Desktop>, cx: &mut VisualTestContext, rx: &Commands) {
        while let Ok(cmd) = rx.try_recv() {
            if matches!(
                cmd,
                Command::ReloadWorkspaces | Command::MergedWorkspace(..)
            ) {
                deliver(app, cx, Update::Board(self.board().unwrap()));
                continue;
            }
            let api = &self.api;
            let mut detail_read = None;
            let update = self.rt.block_on(async {
                match cmd {
                    Command::Login(url, token) => {
                        assert_eq!(url, self.server.url);
                        let result = async {
                            r::post_auth_root_login(&r::PostAuthRootLoginBody {
                                root_token: Some(token),
                                ..Default::default()
                            })
                            .send(api)
                            .await?;
                            r::get_auth_user().send(api).await
                        }
                        .await;
                        match result {
                            Ok(user) => Update::Signed(
                                user.id.unwrap(),
                                user.name.unwrap(),
                                api.clone(),
                                "sweep".into(),
                                Default::default(),
                                None,
                                user.addons.unwrap_or_default(),
                                None,
                            ),
                            Err(e) => Update::LoginEnded(worker::login_error(e)),
                        }
                    }
                    Command::Change(key, change) => {
                        match actions::submit(api, &key, change).await {
                            Ok(Some(path)) => Update::Changed(key, path),
                            Ok(None) => Update::Refresh,
                            Err(e) => Update::Notice(e.to_string()),
                        }
                    }
                    Command::Workspace(serial, id, req) => {
                        Update::Workspace(serial, req.send(api, &id).await)
                    }
                    Command::ResolveWorkspace(id) => worker::resolve_workspace(api, id).await,
                    Command::Open(Some(key)) => {
                        use client::live::DetailRead;
                        let detail = r::get_workspaces_id_tasks_task_id(&key.space, &key.id)
                            .send(api)
                            .await;
                        let state = match &detail {
                            Ok(d) if d.task.is_some() => DetailRead::Loaded,
                            Ok(_) => DetailRead::Gone,
                            Err(e) => DetailRead::failure(e),
                        };
                        detail_read = Some(Update::TaskRead(key.clone(), Some(state)));
                        match detail {
                            Ok(detail) => Update::Feed(
                                key,
                                0,
                                detail
                                    .task
                                    .into_iter()
                                    .flat_map(|t| {
                                        let description = r::Message {
                                            metadata: Some(json!({"blockedBy":detail.blocked_by,"blocks":detail.blocks,"waitingOn":t.waiting_on})),
                                            text: t.body,
                                            attachments: t.attachments,
                                            ..Default::default()
                                        };
                                        std::iter::once(description)
                                            .chain(t.messages.unwrap_or_default())
                                    })
                                    .map(crate::records::message)
                                    .collect(),
                                Vec::new(),
                            ),
                            Err(e) => Update::Failed(Some(key), screens::account::explain(e)),
                        }
                    }
                    Command::Teams => match r::get_teams().send(api).await {
                        Ok(reply) => Update::Teams(reply.teams.unwrap_or_default()),
                        Err(_) => return None,
                    },
                    Command::Team(id) if !id.is_empty() => {
                        let (id, tasks) = worker::team_tasks(api.clone(), id).await;
                        match tasks {
                            Ok(tasks) => Update::Team(id, tasks),
                            Err(e) => worker::team_error(id, e),
                        }
                    }
                    Command::Machines => Update::Machines(
                        r::get_machines()
                            .send(api)
                            .await
                            .map(|v| v.machines.unwrap_or_default())
                            .map_err(screens::account::explain),
                    ),
                    Command::WatchQueues(_) | Command::Open(None)
                    | Command::Team(_)
                    | Command::Picture(_)
                    | Command::People(_)
                    // The account is read again. It is the same one here.
                    | Command::Activate(_) => return None,
                    Command::Queued(ref key,..) | Command::Configure(ref key,_) | Command::Handoff(ref key,..) => {
                        let key=key.clone();
                        let queued=matches!(cmd,Command::Queued(..));
                        let configure=matches!(cmd,Command::Configure(..));
                        let error=worker::post(api,cmd).await.err().map(|e|e.to_string());
                        if queued {Update::QueueResult(key,error)}
                        else if configure {Update::Configured(key,error)}
                        else if let Some(error)=error {Update::Failed(Some(key),error)}
                        else {Update::HandedOff(key)}
                    }
                    cmd => match worker::post(api, cmd).await {
                        Ok(_) => Update::Refresh,
                        Err(e) => Update::Failed(None, screens::account::explain(e)),
                    },
                }
                .into()
            });
            if let Some(read) = detail_read {
                deliver(app, cx, read)
            }
            if let Some(event) = update {
                deliver(app, cx, event)
            }
        }
    }
    fn settle(&self, app: &Entity<Desktop>, cx: &mut VisualTestContext, rx: &Commands) -> Value {
        for _ in 0..12 {
            self.pump(app, cx, rx);
            cx.run_until_parked();
            let count = self.count();
            let tree = cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                w.debug_a11y_tree_json().unwrap()
            });
            cx.run_until_parked();
            if self.count() != count
                || !rx.is_empty()
                || cx.update(|_, cx| {
                    let d = app.read(cx);
                    d.work.pending_read() || d.pages.pending_read() || d.connection.busy
                })
            {
                continue;
            }
            let tree: Value = serde_json::from_str(&tree).unwrap();
            if !nodes(&tree).any(|a| {
                a["role"] == "Status"
                    && matches!(a["label"].as_str(), Some("Loading…" | "Loading task…"))
            }) {
                return tree;
            }
        }
        panic!(
            "Did not settle on {}. Last request {:?}",
            cx.update(|_, cx| app.read(cx).path.clone()),
            self.server
                .seen
                .lock()
                .unwrap()
                .last()
                .map(|r| r.target.clone())
        )
    }
    fn open<'a>(
        &self,
        cx: &'a mut TestAppContext,
        path: &str,
        board: Board,
    ) -> (Entity<Desktop>, &'a mut VisualTestContext, Commands) {
        let route = router::resolve(path);
        let login = route.main == "V016";
        let signed = !login && route.main != "V002";
        let app = cx.new(|cx| {
            let mut app = Desktop::new(path.into(), false, false);
            cx.set_global(terminal::SessionClient(self.api.clone()));
            app.connection.signed = signed;
            app.connection.addons = ADDONS.iter().map(|s| s.to_string()).collect();
            app.connection.linked_addons = Some(app.connection.addons.clone());
            app.connection.user = "u".into();
            app.connection.teams = vec![("sample".into(), "North".into())];
            app.account = "Tester".into();
            app.profile = "sweep".into();
            let addr = cx.new(|cx| Editor::new(Mode::Field, "Server", theme::LIGHT, cx));
            addr.update(cx, |e, cx| e.set_value(&self.server.url, cx));
            app.connection.address = Some(addr);
            app.board = board;
            if signed {
                if let Err(e) = self.rt.block_on(r::get_auth_user().send(&self.api)) {
                    app.receive(Update::Failed(None, screens::account::explain(e)), cx);
                }
            } else if login || !matches!(self.state.lock().unwrap().0, Normal | Empty | Large) {
                app.probe_server(cx);
            } else {
                // The connection form stays visible until Connect is pressed.
                self.rt
                    .block_on(r::get_auth_config().send(&self.api))
                    .unwrap();
            }
            app
        });
        let (_, cx) = cx.add_window_view(|_, _| crate::shell::DesktopWindow(app.clone()));
        let commands = cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                let rx = d.connection.record_commands();
                d.route_changed();
                cx.notify();
                rx
            })
        });
        cx.simulate_accessibility_activation();
        (app, cx, commands)
    }
}
fn deliver(app: &Entity<Desktop>, cx: &mut VisualTestContext, event: Update) {
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            d.receive(event, cx);
            cx.notify()
        })
    })
}
fn nodes(tree: &Value) -> impl Iterator<Item = &Value> {
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|n| &n["aria"])
}
fn controls(tree: &Value) -> impl Iterator<Item = &Value> {
    nodes(tree).filter(|a| {
        a["on_action"]
            .as_array()
            .is_some_and(|v| v.iter().any(|a| a == "Click" || a == "Focus"))
            || matches!(
                a["role"].as_str(),
                Some(
                    "Button"
                        | "Tab"
                        | "Link"
                        | "CheckBox"
                        | "TextInput"
                        | "MultilineTextInput"
                        | "PasswordInput"
                        | "Switch"
                        | "MenuItem"
                        | "Slider"
                        | "RadioButton"
                )
            )
    })
}
fn names(tree: &Value, path: &str) -> HashSet<String> {
    controls(tree)
        .map(|a| {
            let name = a["label"].as_str().unwrap_or_default().trim();
            assert!(!name.is_empty(), "{path} unnamed {a}");
            name.to_owned()
        })
        .collect()
}
fn has_message(tree: &Value) -> bool {
    nodes(tree).any(|a| {
        matches!(a["role"].as_str(), Some("Status" | "Alert"))
            && a["label"].as_str().is_some_and(|s| !s.trim().is_empty())
    })
}
fn routes() -> impl Iterator<Item = String> {
    router::sample_routes().chain(["/connection".into()])
}
#[gpui::test]
fn menu_reload_reads_the_current_page_again(cx: &mut TestAppContext) {
    let h = Harness::new();
    for (path, endpoint) in [
        ("/tasks/active/w1/t1", "/workspaces/w1/tasks/t1"),
        ("/machines", "/machines"),
        ("/pano", "/pano"),
        ("/settings", "/account/settings"),
    ] {
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        h.settle(&app, win, &rx);
        for action in [system::ActionId::Reload, system::ActionId::ForceReload] {
            let from = h.count();
            win.update(|_, cx| {
                app.update(cx, |d, cx| {
                    d.system_action(action);
                    assert_eq!(d.path, path);
                    cx.notify();
                })
            });
            h.settle(&app, win, &rx);
            let requests = h.server.seen.lock().unwrap();
            let reads = requests[from..]
                .iter()
                .filter(|r| r.method == "GET")
                .map(|r| r.target.split('?').next().unwrap())
                .collect::<Vec<_>>();
            assert!(
                reads.iter().any(|r| r.ends_with(endpoint)),
                "{path} {reads:?}"
            );
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn route_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    let mut seen = HashSet::new();
    for state in [Normal, Empty, Large, Forbidden, Missing, Failure, Offline] {
        let start = std::time::Instant::now();
        h.mode(state);
        let mut board = match state {
            Normal | Empty | Large => h.board().unwrap(),
            _ => {
                assert!(h.board().is_err());
                Board::default()
            }
        };
        if state == Large {
            assert_eq!((board.tasks.len(), board.spaces.len()), (5000, 300));
            assert_eq!(
                h.rt.block_on(r::get_pano().send(&h.api))
                    .unwrap()
                    .docs
                    .unwrap()
                    .len(),
                1000
            )
        }
        for path in routes() {
            let sent = h.count();
            let (app, win, rx) = h.open(cx, &path, board);
            let tree = h.settle(&app, win, &rx);
            assert!(h.count() > sent, "no client read on {path} {state:?}");
            let labels = names(&tree, &path);
            if !matches!(state, Normal | Large | Empty) {
                assert!(
                    has_message(&tree),
                    "{path} missing read error for {state:?}"
                );
            }
            assert!(!labels.is_empty(), "{path} {state:?}: no way forward");
            if state == Normal {
                let before = win.update(|_, cx| app.read(cx).board.tasks.len());
                h.mode(Offline);
                assert!(h.rt.block_on(r::get_auth_user().send(&h.api)).is_err());
                deliver(&app, win, Update::Disconnected);
                let down = h.settle(&app, win, &rx);
                let remaining = names(&down, &path);
                for field in controls(&tree)
                    .filter(|a| a["role"].as_str().unwrap_or_default().contains("Input"))
                {
                    assert!(
                        controls(&down)
                            .any(|a| a["label"] == field["label"] && a["value"] == field["value"]),
                        "{path} lost {field}"
                    );
                }
                assert!(!remaining.is_empty());
                assert!(win.update(|_, cx| app.read(cx).connection.offline));
                assert!(
                    nodes(&down).any(|a| a["label"]
                        .as_str()
                        .is_some_and(|v| v.contains("Reconnecting"))),
                    "{path} no disconnect message"
                );
                h.mode(Normal);
                h.rt.block_on(r::get_auth_user().send(&h.api)).unwrap();
                deliver(&app, win, Update::Reconnected);
                let back = h.settle(&app, win, &rx);
                assert!(!win.update(|_, cx| app.read(cx).connection.offline));
                assert_eq!(before, win.update(|_, cx| app.read(cx).board.tasks.len()));
                names(&back, &path);
            }
            seen.extend(labels.into_iter().map(|name| (path.clone(), name)));
            board = win.update(|w, cx| {
                w.remove_window();
                app.update(cx, |d, _| std::mem::take(&mut d.board))
            });
        }
        eprintln!("state {state:?} in {:?}", start.elapsed());
    }
    println!(
        "{} routes × 8 states, {} named route/control pairs",
        routes().count(),
        seen.len()
    );
}

// Debug snapshots expose focus, actions and names but no bounds. Walk the
// window's actual tab stops, checking the focused accessibility node.
fn focus(cx: &mut VisualTestContext, tree: &Value, label: &str) -> bool {
    focus_matching(cx, tree, label, false)
}
fn focus_matching(cx: &mut VisualTestContext, tree: &Value, label: &str, input: bool) -> bool {
    // A background filter may share its label with the form's select.
    let form_select = !input
        && nodes(tree)
            .any(|a| a["label"] == label && a["role"] == "ComboBox" && a["value"].is_string());
    let matches = |a: &Value| {
        a["label"] == label
            && (!form_select || a["value"].is_string())
            && a["role"].as_str().is_some_and(|r| {
                if input {
                    r.ends_with("Input")
                } else {
                    matches!(
                        r,
                        "Button"
                            | "RadioButton"
                            | "CheckBox"
                            | "Switch"
                            | "MenuItem"
                            | "ComboBox"
                            | "Slider"
                            | "Tab"
                            | "ListBoxOption"
                    )
                }
            })
    };
    let count = tree["frame"]["tab_stop_count"].as_u64().unwrap();
    // Most controls are in paint order. Jump to the likely tab stop first,
    // verify its name, then walk the remaining stops for nested focus scopes.
    let chain: Vec<_> = controls(tree)
        .filter(|a| a["description"] != "Disabled")
        .collect();
    let distance = chain.iter().rev().position(|a| matches(a));
    cx.update(|w, cx| {
        let already = tree["gpui_focus"]
            .as_str()
            .is_some_and(|id| matches(&tree["nodes"][id]["aria"]));
        if !already && let Some(jump) = distance {
            for _ in 0..=jump {
                w.focus_prev(cx);
            }
            w.draw(cx).clear(cx);
        }
        for _ in 0..=count {
            if let Some(json) = w.debug_a11y_tree_json() {
                let tree: Value = serde_json::from_str(&json).unwrap();
                if let Some(id) = tree["gpui_focus"].as_str()
                    && matches(&tree["nodes"][id]["aria"])
                {
                    return true;
                }
            }
            w.focus_prev(cx);
            w.draw(cx).clear(cx);
        }
        false
    })
}
fn activate(win: &mut VisualTestContext, count: usize) {
    win.update(|w, cx| press(w, cx, count));
}
fn press(w: &mut Window, cx: &mut gpui::App, count: usize) {
    use gpui::InputEvent;

    let key = gpui::Keystroke::parse("enter").unwrap();
    for _ in 0..count {
        w.dispatch_event(
            gpui::KeyDownEvent {
                keystroke: key.clone(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            gpui::KeyUpEvent {
                keystroke: key.clone(),
            }
            .to_platform_input(),
            cx,
        );
    }
}
fn draft(tree: &Value) -> Option<String> {
    controls(tree)
        .find(|a| {
            (a["role"] == "MultilineTextInput"
                && matches!(
                    a["label"].as_str(),
                    Some("Mission" | "Mission Description" | "Comment" | "Guidelines")
                ))
                || a["role"] == "TextInput"
                    && a["label"].as_str().is_some_and(|s| {
                        let s = s.to_lowercase();
                        !s.starts_with("filter")
                            && (s == "name"
                                || s.ends_with(" name")
                                || s == "title"
                                || s.ends_with(" title"))
                    })
        })
        .and_then(|a| a["label"].as_str().map(str::to_owned))
}
fn buttons(tree: &Value) -> impl Iterator<Item = &str> {
    controls(tree)
        .filter(|a| a["role"] == "Button" && a["description"] != "Disabled")
        .filter_map(|a| a["label"].as_str())
}

fn submit(tree: &Value) -> Option<String> {
    buttons(tree)
        .find(|label| {
            let word = label
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            matches!(
                word.as_str(),
                "comment"
                    | "post"
                    | "create"
                    | "save"
                    | "update"
                    | "invite"
                    | "send"
                    | "publish"
                    | "apply"
            )
        })
        .map(str::to_owned)
}
fn field_value(tree: &Value, label: &str) -> String {
    controls(tree)
        .find(|a| a["label"] == label && a["role"].as_str().is_some_and(|r| r.ends_with("Input")))
        .and_then(|a| a["value"].as_str())
        .unwrap_or_default()
        .to_owned()
}
fn writes(h: &Harness, from: usize) -> Vec<Seen> {
    h.server.seen.lock().unwrap()[from..]
        .iter()
        .filter(|req| !matches!(req.method.as_str(), "GET" | "HEAD"))
        // The terminal reconnect thread obtains tickets independently of the
        // controls. Count only user mutations, including Stop and Restart.
        .filter(|req| !(req.method == "POST" && req.target.ends_with("/terminal/ticket")))
        .cloned()
        .collect()
}
#[gpui::test]
fn an_empty_list_explains_itself_in_a_centred_column(cx: &mut TestAppContext) {
    let h = Harness::new();
    let searches = |tree: &Value| {
        controls(tree).any(|a| {
            a["role"] == "TextInput"
                && a["label"]
                    .as_str()
                    .is_some_and(|label| label.starts_with("Search "))
        })
    };
    for (path, search) in [("/events", true), ("/workflows", false)] {
        h.mode(Empty);
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(860.)));
        let tree = h.settle(&app, win, &rx);
        assert_eq!(searches(&tree), search, "{path}");
        let about = win.debug_bounds("empty-about").expect(path);
        let list = win.debug_bounds("empty-actions").expect(path);
        assert!(about.size.width <= px(448.), "{path}: {about:?}");
        assert!(about.size.height > px(20.), "{path}: {about:?}");
        let off = about.center().x - list.center().x;
        assert!(off.abs() <= px(1.), "{path}: {off:?}");
    }
    h.mode(Normal);
    let (app, win, rx) = h.open(cx, "/workflows", h.board().unwrap());
    assert!(searches(&h.settle(&app, win, &rx)));
}

#[gpui::test]
fn a_machine_page_goes_on_after_a_lost_poll(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Normal);
    let (app, win, rx) = h.open(cx, "/machines", h.board().unwrap());
    h.settle(&app, win, &rx);
    // Lost ones are passed over and asked again, a refusal is shown and ends it.
    for (state, shown) in [(Failure, false), (Offline, false), (Forbidden, true)] {
        h.mode(state);
        for poll in 1..3 {
            let start = h.count();
            win.executor()
                .advance_clock(std::time::Duration::from_secs(7));
            let tree = h.settle(&app, win, &rx);
            let alert = nodes(&tree).any(|a| a["role"] == "Alert");
            assert_eq!(alert, shown, "{state:?} {poll}");
            assert_eq!(h.count() > start, !shown || poll == 1, "{state:?} {poll}");
        }
    }
}
#[gpui::test]
fn write_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    let mut covered = Vec::new();
    let mut missed = std::collections::BTreeSet::new();
    let mut departures = 0;
    let mut cases = routes().map(|p| (p, None)).collect::<Vec<_>>();
    while let Some((path, leaving)) = cases.pop() {
        h.mode(Normal);
        let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
        let mut tree = h.settle(&app, win, &rx);
        let entry = buttons(&tree)
            .find(|s| {
                (s.starts_with("New ") || s.starts_with("Edit "))
                    && !matches!(*s, "New task" | "New registration" | "Edit Task")
            })
            .map(str::to_owned);
        if draft(&tree).is_none()
            && let Some(name) = entry
            && focus(win, &tree, &name)
        {
            activate(win, 1);
            tree = h.settle(&app, win, &rx);
        }
        let Some(field) = draft(&tree) else {
            for a in controls(&tree) {
                if a["role"] == "Button"
                    || a["role"].as_str().unwrap_or_default().ends_with("Input")
                {
                    missed.insert(a["label"].as_str().unwrap_or_default().to_owned());
                }
            }
            win.update(|w, _| w.remove_window());
            continue;
        };
        if !focus_matching(win, &tree, &field, true) {
            missed.insert(format!("{path}: {field}"));
            win.update(|w, _| w.remove_window());
            continue;
        }
        win.simulate_input("sweep");
        tree = h.settle(&app, win, &rx);
        let mut edited = vec![(field.as_str(), field_value(&tree, &field))];
        assert!(
            edited[0].1.contains("sweep"),
            "{path} draft not visible {field}"
        );
        for body in ["Instructions", "Write in markdown"] {
            if nodes(&tree).any(|a| a["label"] == body) && focus_matching(win, &tree, body, true) {
                win.simulate_input("second draft");
                tree = h.settle(&app, win, &rx);
                let value = field_value(&tree, body);
                assert!(value.contains("second draft"), "{path} no {body}");
                edited.push((body, value));
            }
        }
        let kept = |tree: &Value| {
            for (label, value) in &edited {
                assert_eq!(
                    field_value(tree, label),
                    *value,
                    "{path} lost edit to {label}"
                );
            }
        };
        h.mode(Changed);
        let board = h.board().unwrap();
        assert_eq!(board.spaces[0].name, "Changed remotely");
        deliver(&app, win, Update::Board(board));
        deliver(&app, win, Update::Refresh);
        deliver(&app, win, Update::TeamChanged("sample".into()));
        tree = h.settle(&app, win, &rx);
        h.mode(Normal);
        kept(&tree);
        let Some(name) = submit(&tree) else {
            eprintln!("no submit {path} {:?}", buttons(&tree).collect::<Vec<_>>());
            missed.insert(format!("{path}: {field}"));
            win.update(|w, _| w.remove_window());
            continue;
        };
        if let Some(state) = leaving {
            assert!(focus(win, &tree, &name));
            *h.state.lock().unwrap() = (state, true);
            let start = h.count();
            win.update(|w, cx| {
                press(w, cx, 2);
                app.update(cx, |d, cx| {
                    d.visit("/tasks/active".into());
                    cx.notify()
                });
                w.draw(cx).clear(cx)
            });
            let _ = h.settle(&app, win, &rx);
            assert_eq!(writes(&h, start).len(), 1, "{path} after departure");
            win.update(|w, cx| {
                let d = app.read(cx);
                assert_eq!(d.path, "/tasks/active", "{path} navigated back");
                let notice = d.toast.as_deref().unwrap_or_default();
                assert!(
                    match state {
                        Normal => matches!(notice, "Saved." | "Created."),
                        Offline =>
                            notice == "Connection lost. Check whether your change was saved.",
                        _ => notice.starts_with("Not saved"),
                    },
                    "{path} {state:?} after leaving: {notice}"
                );
                w.remove_window();
            });
            departures += 1;
            continue;
        }
        for state in [Forbidden, Missing, Failure, Offline, Normal] {
            if !focus(win, &tree, &name) {
                missed.insert(format!("{path}: {name} {state:?}"));
                break;
            }
            *h.state.lock().unwrap() = (state, true);
            let start = h.count();
            activate(win, 2);
            tree = h.settle(&app, win, &rx);
            let calls = writes(&h, start);
            if calls.is_empty() && state == Forbidden {
                missed.insert(format!("{path}: {name} validation"));
                break;
            }
            assert_eq!(calls.len(), 1, "{path} {name} {state:?}");
            assert!(
                String::from_utf8_lossy(&calls[0].body).contains("sweep"),
                "{path}: wrong body"
            );
            if state == Normal {
                covered.push(format!("{path} {name}"));
                cases.extend([Normal, Forbidden, Offline].map(|s| (path.clone(), Some(s))));
                break;
            }
            kept(&tree);
            assert!(
                has_message(&tree),
                "{path} {name} missing write error for {state:?}"
            );
            assert!(buttons(&tree).any(|v| v == name), "{path} no retry");
        }
        win.update(|w, _| w.remove_window());
    }
    println!(
        "{} form paths {covered:?}\nControls outside the form pass {missed:?}",
        covered.len()
    );
    assert_eq!(departures, covered.len() * 3);
    assert!(covered.len() >= 17, "lost a previously reachable form");
}

// Accessibility roles do not say whether an action sends HTTP. Try mutation
// verbs, including actions that first mount a confirmation. Use the actual
// request as the classification, and report actions that never sent.
fn mutation(a: &Value) -> bool {
    let label = a["label"].as_str().unwrap_or_default().to_lowercase();
    let first = label.split_whitespace().next().unwrap_or_default();
    match a["role"].as_str() {
        Some("Switch" | "CheckBox") => true,
        Some("RadioButton") => {
            label.ends_with('h') && label.starts_with(|c: char| c.is_ascii_digit())
        }
        Some("Button") => {
            matches!(
                first,
                "delete"
                    | "rotate"
                    | "stop"
                    | "restart"
                    | "remove"
                    | "enable"
                    | "disable"
                    | "interrupt"
                    | "archive"
                    | "restore"
                    | "revoke"
                    | "join"
                    | "no,"
                    | "accept"
                    | "decline"
            ) || label.starts_with("add machine")
                || label.starts_with("share with ")
        }
        _ => false,
    }
}
fn find_confirmation(tree: &Value) -> Option<String> {
    if !nodes(tree).any(|a| a["role"] == "Dialog" || a["role"] == "AlertDialog") {
        return None;
    }
    buttons(tree)
        .filter(|v| {
            matches!(
                v.to_lowercase().as_str(),
                "delete"
                    | "delete project"
                    | "stop"
                    | "remove"
                    | "rotate"
                    | "confirm"
                    | "restart"
                    | "revoke"
                    | "archive"
                    | "restore"
                    | "yes"
                    | "share"
            )
        })
        .last()
        .map(str::to_owned)
}
#[gpui::test]
fn button_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    let mut reached = Vec::new();
    let mut missed = Vec::new();
    let mut candidates = std::collections::BTreeSet::new();
    for path in routes() {
        let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
        let tree = h.settle(&app, win, &rx);
        for a in controls(&tree).filter(|a| mutation(a)) {
            candidates.insert((
                path.clone(),
                a["label"].as_str().unwrap_or_default().to_string(),
            ));
        }
        win.update(|w, _| w.remove_window());
    }
    for (path, label) in candidates {
        // Separate terminal workers from windows opened by previous cases.
        let isolated = (label == "Stop this session").then(Harness::new);
        let h = isolated.as_ref().unwrap_or(&h);
        h.mode(Normal);
        let opened_at = h.count();
        let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
        let mut tree = h.settle(&app, win, &rx);
        let mut action = label.clone();
        let mut sent = false;
        for state in [Forbidden, Missing, Failure, Offline, Normal] {
            *h.state.lock().unwrap() = (state, true);
            if !focus(win, &tree, &action) {
                eprintln!("no focus {path} {action}");
                break;
            }
            let start = h.count();
            let opens = action == label
                && find_confirmation(&tree).as_ref() != Some(&action)
                && ["Delete", "Rotate", "Stop", "Restart"]
                    .iter()
                    .any(|v| label.starts_with(v));
            if find_confirmation(&tree).as_ref() == Some(&action)
                && let Some(bounds) = win.debug_bounds("confirmation-submit")
                && (label == action || state == Missing)
            {
                double_click(win, bounds.center());
            } else {
                activate(win, if opens { 1 } else { 2 });
            }
            tree = h.settle(&app, win, &rx);
            if opens {
                win.update(|w, cx| w.simulate_next_frame(cx));
                tree = h.settle(&app, win, &rx);
            }
            if writes(h, start).is_empty() {
                let prompt = nodes(&tree)
                    .filter(|a| a["role"] == "TextInput")
                    .filter_map(|a| a["label"].as_str())
                    .find(|s| s.starts_with("Type ") && s.ends_with(" to confirm."))
                    .map(str::to_owned);
                if let Some(prompt) = prompt {
                    let phrase = prompt
                        .trim_start_matches("Type ")
                        .trim_end_matches(" to confirm.");
                    if focus_matching(win, &tree, &prompt, true) {
                        win.simulate_input(phrase);
                        tree = h.settle(&app, win, &rx);
                        assert!(
                            controls(&tree).any(|a| a["label"] == prompt && a["value"] == phrase)
                        );
                        if focus(win, &tree, &label) {
                            activate(win, 2);
                            tree = h.settle(&app, win, &rx);
                        }
                    }
                } else if let Some(confirm) = find_confirmation(&tree) {
                    if win.update(|_, cx| app.read(cx).commands.is_some()) {
                        // Overlay confirmations start on Cancel. Let the
                        // selected action paint before sending both key downs.
                        win.simulate_keystrokes("right");
                        h.settle(&app, win, &rx);
                        win.simulate_keystrokes("enter enter");
                    } else if let Some(bounds) = win.debug_bounds("confirmation-submit") {
                        action = confirm;
                        double_click(win, bounds.center());
                    } else if focus(win, &tree, &confirm) {
                        action = confirm;
                        activate(win, 2);
                    }
                    tree = h.settle(&app, win, &rx);
                }
            }
            let calls = writes(h, start);
            if !sent && calls.is_empty() {
                break;
            }
            sent = true;
            assert_eq!(
                calls.len(),
                1,
                "{path} {label} {state:?} {:?}",
                calls
                    .iter()
                    .map(|v| (&v.method, &v.target))
                    .collect::<Vec<_>>()
            );
            if label == "Stop this session" {
                assert_eq!(calls[0].method, "DELETE");
                assert_eq!(calls[0].target, "/api/v1/sessions/w1");
            } else if label == "Restart this session" {
                assert_eq!(calls[0].method, "POST");
                assert_eq!(calls[0].target, "/api/v1/sessions/w1/restart");
                if state == Normal {
                    assert_eq!(
                        win.update(|_, cx| app.read(cx).path.clone()),
                        "/sessions/replacement"
                    );
                }
            }
            if state != Normal {
                assert!(
                    has_message(&tree),
                    "{path} {label} missing message after {state:?}"
                );
                if !buttons(&tree).any(|v| v == action) {
                    action = label.clone();
                }
            } else {
                reached.push(format!("{path} {label}"));
            }
        }
        if label == "Stop this session" {
            // The real terminal thread asks for a ticket after its first receive
            // timeout, independently of GPUI's clock. Keep the session mounted
            // until both kinds of request are recorded, even on fast runners.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let requests = h.server.seen.lock().unwrap()[opened_at..].to_vec();
                let mut stops = 0;
                let mut tickets = 0;
                for req in requests {
                    match (req.method.as_str(), req.target.as_str()) {
                        ("GET" | "HEAD", _) => (),
                        ("DELETE", "/api/v1/sessions/w1") => stops += 1,
                        ("POST", "/api/v1/sessions/w1/terminal/ticket") => tickets += 1,
                        pair => panic!("unexpected session request {pair:?}"),
                    }
                }
                assert_eq!(stops, 5, "one Stop for each outcome");
                if tickets > 0 {
                    println!(
                        "Stop request trace: {stops} DELETEs, {tickets} background ticket POSTs"
                    );
                    break;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "terminal never asked for a ticket"
                );
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        if !reached.contains(&format!("{path} {label}")) {
            missed.push(format!("{path} {label}"));
        }
        win.update(|w, _| w.remove_window());
    }
    assert!(reached.len() >= 26, "lost button coverage {missed:?}");
    println!(
        "{} button paths {reached:?}, unreached candidates {missed:?}",
        reached.len()
    );
}

#[gpui::test]
fn team_email_notice_on_provider_forms(cx: &mut TestAppContext) {
    let h = Harness::new();
    for path in ["/login", "/signup", "/organization-invitation#sample"] {
        for offered in [true, false] {
            // Start before any provider form has been mounted.
            h.mode(Normal);
            let (app, win, rx) = h.open(cx, "/connection", Board::default());
            h.mode(if offered { Choices } else { Normal });
            let start = h.count();
            win.update(|_, cx| {
                cx.remove_global::<terminal::SessionClient>();
                app.update(cx, |d, cx| {
                    d.path = path.into();
                    d.connection.signup = path == "/signup";
                    if router::resolve(path).main == "V016" {
                        d.probe_server(cx);
                    }
                    cx.notify();
                });
            });
            let tree = h.settle(&app, win, &rx);
            let notice = "We may email you about AgentRQ: news, tips and questions. You can unsubscribe at any time.";
            assert_eq!(
                nodes(&tree).any(|n| n["label"] == notice),
                offered,
                "{path}"
            );
            assert_eq!(
                h.server.requests()[start..]
                    .iter()
                    .filter(|r| r.target == "/api/v1/public/addons/stripe/emails")
                    .count(),
                1,
                "{path}"
            );
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn password_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    let mut reached = 0;
    for path in routes().filter(|path| router::resolve(path).main == "V016") {
        h.mode(Normal);
        let (app, win, rx) = h.open(cx, &path, Board::default());
        let mut tree = h.settle(&app, win, &rx);
        let field = controls(&tree)
            .find(|a| a["role"] == "PasswordInput")
            .unwrap()["label"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(focus_matching(win, &tree, &field, true));
        win.simulate_input("sweep");
        tree = h.settle(&app, win, &rx);
        for state in [Forbidden, Missing, Failure, Offline, Normal] {
            assert!(focus(win, &tree, "Access Pipeline"));
            *h.state.lock().unwrap() = (state, true);
            let start = h.count();
            activate(win, 2);
            tree = h.settle(&app, win, &rx);
            let calls = writes(&h, start);
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].target, "/api/v1/auth/root/login");
            assert_eq!(
                serde_json::from_slice::<Value>(&calls[0].body).unwrap()["rootToken"],
                "sweep"
            );
            win.update(|_, cx| {
                let d = app.read(cx);
                if state == Normal {
                    assert!(d.connection.signed && d.connection.secret.is_none());
                    assert_eq!(d.path, "/tasks/active");
                } else {
                    assert!(!d.connection.signed && has_message(&tree));
                    assert_eq!(
                        d.connection.secret.as_ref().unwrap().read(cx).value(),
                        "sweep"
                    );
                }
            });
        }
        reached += 1;
        win.update(|w, _| w.remove_window());
    }
    assert!(reached >= 2);
    println!("{reached} password form paths");
}

#[gpui::test]
fn inline_picture_sweep(cx: &mut TestAppContext) {
    let h = Harness::new();
    for (path, edit) in [
        ("/pano/images", false),
        ("/pano/images", true),
        ("/teams/sample/pano/images", false),
        ("/workspaces/w1/settings?tab=memories", false),
        ("/workspaces/w1/settings/skills/pictures", false),
        ("/workspaces/w1/tasks/photos", false),
    ] {
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        let mut tree = h.settle(&app, win, &rx);
        if edit {
            for label in ["Edit", "Preview"] {
                assert!(focus(win, &tree, label), "{label}");
                activate(win, 1);
                tree = h.settle(&app, win, &rx);
            }
        }
        if path.ends_with("photos") && buttons(&tree).any(|s| s == "Expand task") {
            assert!(focus(win, &tree, "Expand task"));
            activate(win, 1);
            tree = h.settle(&app, win, &rx);
        }
        let label = "Open image — Blue sky";
        assert!(
            buttons(&tree).any(|v| v == label),
            "{path} {edit}: {:?}",
            names(&tree, path)
        );
        if path.contains("/pano/") {
            assert!(nodes(&tree).any(|a| a["label"] == "Could not load image — Missing"));
        }
        if path.ends_with("photos") {
            assert!(
                buttons(&tree).any(|v| v == "Open image — More sky"),
                "{:?}",
                names(&tree, path)
            );
        }
        assert!(focus(win, &tree, label));
        let start = h.count();
        if path == "/pano/images" && !edit {
            let target = win.debug_bounds("image:Blue sky").unwrap().center();
            win.simulate_click(target, Default::default());
        } else {
            activate(win, 1);
        }
        win.update(|w, cx| {
            let d = app.read(cx);
            assert!(d.pending_file.is_some() || d.panel, "{path}");
            w.remove_window()
        });
        assert_eq!(start, h.count(), "preview must reuse the displayed bytes");
    }
}

fn double_click(win: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    use gpui::{InputEvent, MouseButton::Left};
    win.simulate_mouse_move(position, None, Default::default());
    win.update(|w, cx| {
        for click_count in [1, 2] {
            w.dispatch_event(
                gpui::MouseDownEvent {
                    button: Left,
                    position,
                    modifiers: Default::default(),
                    click_count,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            w.dispatch_event(
                gpui::MouseUpEvent {
                    button: Left,
                    position,
                    modifiers: Default::default(),
                    click_count,
                }
                .to_platform_input(),
                cx,
            );
        }
    });
}
#[gpui::test]
fn pointer_sweep(cx: &mut TestAppContext) {
    use gpui::MouseButton::{Left, Right};
    let h = Harness::new();
    for (path, card, lane, target) in [
        (
            "/kanban",
            "Drag task",
            "task-lane-4",
            "/api/v1/workspaces/w1/tasks/t1/status",
        ),
        (
            "/teams/sample/projects/sample?tab=issues&view=board",
            "issue-i1",
            "issue-lane-ongoing",
            "/api/v1/teams/sample/issues/i1",
        ),
    ] {
        for state in [Forbidden, Offline, Normal] {
            let loaded = if card == "issue-i1" { Choices } else { Normal };
            h.mode(loaded);
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(950.)));
            let tree = h.settle(&app, win, &rx);
            let start = win
                .debug_bounds(card)
                .unwrap_or_else(|| panic!("{card}: {:?}", names(&tree, path)))
                .center();
            let end = win.debug_bounds(lane).expect(lane).center();
            if state != Normal {
                *h.state.lock().unwrap() = (state, true);
            }
            let from = h.count();
            win.simulate_mouse_move(start, None, Default::default());
            win.simulate_mouse_down(start, Left, Default::default());
            win.simulate_mouse_move(
                start + gpui::point(px(12.), px(2.)),
                Left,
                Default::default(),
            );
            win.simulate_mouse_move(end, Left, Default::default());
            win.simulate_mouse_up(end, Left, Default::default());
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{path} {start:?}->{end:?}");
            assert_eq!(calls[0].method, "PATCH");
            assert_eq!(calls[0].target, target);
            let body = serde_json::from_slice::<Value>(&calls[0].body).unwrap();
            if path == "/kanban" {
                assert_eq!(body["status"]["value"], "completed")
            } else {
                assert_eq!(body["status"], "ongoing");
                assert_eq!(body["version"], 3);
                assert!(body["sortOrder"].is_number());
                let expected = if state == Normal {
                    lane
                } else {
                    "issue-lane-backlog"
                };
                assert!(
                    win.debug_bounds(expected)
                        .unwrap()
                        .contains(&win.debug_bounds(card).unwrap().center())
                );
                if state == Forbidden {
                    assert!(tree.to_string().contains("Access denied"));
                }
            }
            if state != Normal {
                assert!(has_message(&tree), "{card} {state:?}");
            }
            win.update(|w, _| w.remove_window());
        }
    }
    for (menu, label, row_id, method, endpoint) in [
        (true, "Move down", 1, "PATCH", "order"),
        (true, "Move up", 2, "PATCH", "order"),
        (true, "Allow", 1, "PATCH", "assignee"),
        (true, "Deny", 1, "POST", "respond"),
        (false, "Move Up", 2, "PATCH", "order"),
    ] {
        for state in [Forbidden, Offline, Normal] {
            h.mode(Normal);
            let path = "/tasks/notstarted";
            let mut board = h.board().unwrap();
            board.tasks[0].proposal = matches!(label, "Allow" | "Deny");
            // Inline reordering belongs to the workspace's agent queue.
            if !menu {
                for task in &mut board.tasks {
                    task.human = false;
                    task.pending = false;
                }
            }
            let (app, win, rx) = h.open(cx, path, board);
            win.simulate_resize(gpui::size(px(1280.), px(860.)));
            let tree = h.settle(&app, win, &rx);
            let row = win
                .debug_bounds(if row_id == 1 { "1 North" } else { "2 North" })
                .unwrap_or_else(|| panic!("{label}: {:?}", names(&tree, path)))
                .center();
            win.simulate_mouse_move(row, None, Default::default());
            if menu {
                win.simulate_mouse_down(row, Right, Default::default());
                win.simulate_mouse_up(row, Right, Default::default());
                h.settle(&app, win, &rx);
                assert!(win.debug_bounds("Move Task").is_some());
                win.simulate_keystrokes("escape");
                // Reorder and approval live on the full keyboard menu.
                win.update(|w, cx| {
                    let focus = cx.focus_handle();
                    app.update(cx, |d, _| {
                        d.navigation
                            .keep(format!("{path}/w1/t{row_id}"), focus.clone())
                    });
                    w.draw(cx).clear(cx);
                    w.focus(&focus, cx);
                });
                win.simulate_keystrokes("shift-f10");
            }
            let tree = h.settle(&app, win, &rx);
            let pos = win
                .debug_bounds(label)
                .unwrap_or_else(|| panic!("{label}: {:?}", names(&tree, path)))
                .center();
            let from = h.count();
            *h.state.lock().unwrap() = (state, true);
            double_click(win, pos);
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{label}, {state:?}");
            assert_eq!(calls[0].method, method);
            assert_eq!(
                calls[0].target,
                format!("/api/v1/workspaces/w1/tasks/t{row_id}/{endpoint}")
            );
            let body = serde_json::from_slice::<Value>(&calls[0].body).unwrap();
            match endpoint {
                "assignee" => assert_eq!(body["assignee"]["value"], "agent"),
                "respond" => assert_eq!(body["response"]["action"], "reject"),
                _ => assert!(body["order"]["value"].is_number()),
            }
            if state != Normal {
                assert!(has_message(&tree), "{label} {state:?}");
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn live_socket_sweep(cx: &mut TestAppContext) {
    use crate::shell::actions::test_server::send;
    use client::live::{Live, Status};
    use std::sync::atomic::{AtomicBool, Ordering};
    let h = Harness::new();
    let (app, win, rx) = h.open(cx, "/workspaces/w1/settings", h.board().unwrap());
    let tree = h.settle(&app, win, &rx);
    let field = "Workspace Name";
    assert!(focus_matching(win, &tree, field, true));
    win.simulate_input("sweep");
    let draft = field_value(&h.settle(&app, win, &rx), field);
    assert!(draft.contains("sweep"));

    // Serve the real SSE endpoint. Closing the first socket must drive
    // reconnection without a synthetic event from the test.
    let reconnected = AtomicBool::new(false);
    let server = h.rt.block_on(TestServer::start(move |r| {
        match r.target.split('?').next().unwrap() {
            "/api/v1/events/stream" => {
                let again = reconnected.swap(true, Ordering::SeqCst);
                let name = if again { "Second edit" } else { "First edit" };
                let event = json!({"type":"workspace.updated","payload":{"id":"w1","name":name}});
                vec![
                    send("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"),
                    Step::Wait(180),
                    send(&format!("data: {event}\n\n")),
                    Step::Wait(if again { 15000 } else { 450 }),
                ]
            }
            "/api/v1/workspaces" => reply(
                "200 OK",
                &[],
                r#"{"workspaces":[{"id":"w1","name":"North 1"}]}"#,
            ),
            _ => reply("200 OK", &[], r#"{"tasks":[]}"#),
        }
    }));
    let live = Live::paged(Api::new(&server.url).unwrap()).unwrap();
    let mut frames = live.subscribe();
    let mut stream = worker::Stream::default();
    let mut last = Status::Connecting;
    let mut edits = Vec::new();
    let mut changes = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while edits.len() < 2 {
        let frame = h.rt.block_on(async {
            tokio::time::timeout_at(deadline.into(), frames.recv())
                .await
                .expect("SSE timeout")
                .unwrap()
        });
        if let Some(change) = stream.connection_update(&mut last, &frame.state.status) {
            deliver(&app, win, change);
            changes.push(win.update(|_, cx| app.read(cx).connection.offline));
        }
        let board = stream.board(&frame);
        let updated = frame.events.iter().any(|e| e.kind == "workspace.updated");
        if !board.spaces.is_empty() {
            deliver(&app, win, Update::Board(board));
        }
        let tree = h.settle(&app, win, &rx);
        assert_eq!(field_value(&tree, field), draft);
        if updated {
            edits.push(win.update(|_, cx| app.read(cx).board.space("w1").unwrap().name.clone()));
        }
    }
    assert_eq!(changes, [true, false]);
    assert_eq!(edits, ["First edit", "Second edit"]);
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|r| r.target == "/api/v1/events/stream")
            .count(),
        2
    );
    win.update(|w, _| w.remove_window());
}

fn opener_tree(win: &mut VisualTestContext) -> Value {
    win.update(|w, cx| {
        w.draw(cx).clear(cx);
        serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap()
    })
}

fn opener_label(selector: &str, name: &str) -> bool {
    name == selector
        || matches!(selector, "Start date" | "Target date") && name.starts_with(selector)
        || matches!(selector, "Default" | "agent-chip") && name.starts_with("Agent:")
}

fn sweep_toggle(win: &mut VisualTestContext, label: &'static str, other: &'static str) {
    let selector = match label {
        "Color" => "Color-d0",
        "Make it a task" => "Make it a task-d0",
        _ => label,
    };
    let pos = win.debug_bounds(selector).expect(label).center();

    let check = |win: &mut VisualTestContext, selector: &str, state: bool| {
        let tree = opener_tree(win);
        let mut found = false;
        let open = nodes(&tree).any(|a| {
            let name = a["label"].as_str().unwrap_or("");
            if opener_label(selector, name) && a["expanded"].is_boolean() {
                found = true;
                a["expanded"] == true
            } else {
                false
            }
        });
        assert!(found, "missing {selector} after {label}");
        assert_eq!(open, state, "{selector} after {label}");
    };
    for state in [true, false, true] {
        win.simulate_click(pos, Default::default());
        check(win, label, state);
    }
    win.simulate_keystrokes("escape");
    check(win, label, false);
    // Activate without refocusing. This also checks Escape returned focus.
    // The repository trigger is itself an editor. Down opens its suggestions.
    let keys: &[&str] = if label == "Repository" {
        &["down"]
    } else {
        &["enter", "space"]
    };
    for &key in keys {
        win.simulate_keystrokes(key);
        win.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
        });
        check(win, label, true);
        win.simulate_keystrokes("escape");
        check(win, label, false);
    }
    double_click(win, pos);
    check(win, label, false);
    win.simulate_click(pos, Default::default());
    check(win, label, true);
    let switch = win.debug_bounds(other).expect(other).center();
    win.simulate_click(switch, Default::default());
    check(win, label, false);
    check(win, other, true);
    win.simulate_keystrokes("escape");
    check(win, other, false);
    // There may have been no draw between dismissing the old menu and
    // opening the next one. Escape must still return to the new button.
    activate(win, 1);
    check(win, other, true);
    win.simulate_keystrokes("escape");
    check(win, other, false);
    eprintln!("PASS {label} -> {other}");
}

#[gpui::test]
fn opener_sweep(cx: &mut TestAppContext) {
    const CASES: &[(&str, bool, f32, &[&str])] = &[
        (
            "/machines/m0#new-session",
            false,
            1280.,
            &["Search workspaces", "Auto-compact"],
        ),
        ("/workflows/wf1", false, 1280., &["Start event"]),
        (
            "/workspaces/w0/settings?tab=git",
            false,
            1280.,
            &["Repository"],
        ),
        (
            "/events/e0?demo=target",
            false,
            1280.,
            &["Create in", "When the task is completed, fire"],
        ),
        (
            "/analytics",
            false,
            1280.,
            &["From mm/dd/yyyy", "To mm/dd/yyyy"],
        ),
        (
            "/workspaces/w3/tasks/t3",
            false,
            1280.,
            &["agent-chip", "Emoji", "Change Task Status", "React"],
        ),
        (
            "/workspaces/w0/tasks/t0",
            false,
            1280.,
            &["Wait for a task", "Add a task that needs this task"],
        ),
        (
            "/workspaces/w0/tasks/new",
            false,
            1280.,
            &["Default", "Schedule", "Wait for", "On completion", "Fork"],
        ),
        (
            "/tasks/active",
            false,
            1280.,
            &[
                "Account menu",
                "Teams menu",
                "File",
                "Edit",
                "View",
                "Window",
                "Help",
                "Observatory actions",
            ],
        ),
        ("/tasks/active", true, 1280., &["More", "Kai Patel"]),
        ("/tasks/active", false, 420., &["Filters", "Task actions"]),
        (
            "/workspaces/w0",
            false,
            420.,
            &["Filters", "Task actions", "Workspace actions"],
        ),
        ("/workspaces/w0", false, 1280., &["Agent mode"]),
        (
            "/teams/sample/projects/sample",
            false,
            1280.,
            &[
                "Project status",
                "Project priority",
                "Project lead",
                "Start date",
                "Target date",
            ],
        ),
        (
            "/teams/sample/projects/sample?tab=issues&view=board",
            false,
            1280.,
            &["Anyone", "Any priority", "Any milestone", "Move DES-12"],
        ),
        (
            "/pano",
            false,
            1280.,
            &[
                "Color",
                "Make it a task",
                "Schedule",
                "Wait for",
                "On completion",
                "Default",
            ],
        ),
        (
            "/teams/sky/tasks/active",
            false,
            1280.,
            &["All members", "All workspaces"],
        ),
    ];
    for &(path, mac, width, labels) in CASES {
        let (_, win) = cx.add_window_view(|_, cx| {
            cx.set_global(system::channel().0);
            let mut d = Desktop::new(path.into(), true, false);
            if path == "/workspaces/w0/tasks/t0" {
                d.board.tasks[0].status = "notstarted".into();
            }
            d.titlebar.mac = mac;
            d
        });
        win.simulate_accessibility_activation();
        win.simulate_resize(gpui::size(px(width), px(860.)));
        if path == "/events/e0?demo=target" {
            opener_tree(win);
            win.simulate_keystrokes("escape");
        }
        if path == "/analytics" {
            let tree = opener_tree(win);
            assert!(focus(win, &tree, "CUST"));
            activate(win, 1);
        }
        if path == "/workspaces/w0/tasks/t0" {
            opener_tree(win);
            let center = win.debug_bounds("Links").unwrap().center();
            win.simulate_click(center, Default::default());
        }
        let initial = opener_tree(win);
        eprintln!("Opener sweep {path} at {width}px");
        // A new expandable control on any fixture needs a click case. Repeated
        // rows share one case. Inline disclosures do not own a popover.
        for a in nodes(&initial).filter(|a| a["expanded"].is_boolean()) {
            let name = a["label"].as_str().unwrap_or_default();
            if matches!(
                name,
                "Archived"
                    | "Add an agent"
                    | "Menu"
                    | "Expand task"
                    | "Plan"
                    | "Links"
                    | "Read observations.csv"
                    | "Searched for src"
                    | "cargo test --test clock"
                    | "Backlog"
                    | "Not started"
                    | "Needs you"
                    | "Stuck"
                    | "Working"
                    | "Ongoing"
                    | "Blocked"
                    | "Completed"
                    | "Rejected"
            ) || name.starts_with("Worked for ")
                || name.starts_with("Observatory-") && name.ends_with(" actions")
                || name.starts_with("Move DES-")
                || cfg!(target_os = "macos") && name == system::PRODUCT
            {
                continue;
            }
            assert!(
                CASES
                    .iter()
                    .any(|case| case.3.iter().any(|s| opener_label(s, name))),
                "add {name} on {path} to the opener sweep"
            );
        }
        for &label in labels {
            let other = match (mac, label) {
                (_, "Create in") => "When the task is completed, fire",
                (_, "When the task is completed, fire") => "Create in",
                (true, "More") => "Kai Patel",
                (true, _) => "More",
                (false, "File") => "Edit",
                _ => "File",
            };
            sweep_toggle(win, label, other);
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn form_opener_sweep(cx: &mut TestAppContext) {
    use ui::forms::{Choice, DateInput, Select, SelectKind};
    struct Fields(Vec<(&'static str, gpui::AnyView)>);
    impl gpui::Render for Fields {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            row()
                .items_start()
                .children(self.0.iter().map(|(name, view)| {
                    div()
                        .w(px(160.))
                        .debug_selector(|| name.to_string())
                        .child(view.clone())
                }))
        }
    }
    let labels = ["Agent", "Model", "Effort", "Choose date"];
    let (_, win) = cx.add_window_view(|_, cx| {
        let mut fields = vec![];
        for (kind, name) in [SelectKind::Agent, SelectKind::Model, SelectKind::Select]
            .into_iter()
            .zip(labels)
        {
            let items = ["One", "Two"]
                .into_iter()
                .map(|name| Choice {
                    id: name.into(),
                    name: name.into(),
                    detail: String::new(),
                })
                .collect();
            fields.push((
                name,
                cx.new(|cx| Select::new(kind, name, items, "One", theme::LIGHT, cx))
                    .into(),
            ));
        }
        fields.push((
            "Choose date",
            cx.new(|cx| DateInput::new(None, 14., theme::LIGHT, cx))
                .into(),
        ));
        Fields(fields)
    });
    win.simulate_accessibility_activation();
    win.simulate_resize(gpui::size(px(850.), px(640.)));
    opener_tree(win);
    for (i, label) in labels.iter().enumerate() {
        sweep_toggle(win, label, labels[(i + 1) % labels.len()]);
    }
}

#[path = "sweep/choices.rs"]
mod choices;

#[gpui::test]
fn navigation_paints_the_destination_before_the_server_answers(cx: &mut TestAppContext) {
    let h = Harness::new();
    let (app, win, rx) = h.open(cx, "/tasks/active", h.board().unwrap());
    win.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(800.)));
    h.settle(&app, win, &rx);
    let mut visited = std::collections::HashSet::new();
    for path in [
        "/settings",
        "/settings?tab=profile",
        "/settings?tab=notifications",
        "/settings?tab=presets",
        "/settings?tab=addon-authn-organization",
        "/settings?tab=addon-stripe-billing",
        "/settings?tab=danger",
        "/settings",
        "/workspaces/w1/settings",
        "/workspaces/w1/settings?tab=presets",
        "/workspaces/w1/settings?tab=memories",
        "/workspaces/w1/settings?tab=skills",
        "/workspaces/w1/settings",
        "/workspaces/w1",
        "/workspaces/w2",
        "back",
        "forward",
        "/tasks/active",
        "/tasks/active/w1/t1",
        "back",
        "forward",
        "/analytics",
        "/workspaces/w1/analytics",
        "/pano",
        "/pano/w1",
        "back",
        "/teams/sample/tasks/active",
        "/teams/sample/settings",
        "/teams/sample/settings?tab=activity",
        "/teams/sample/projects",
        "/teams/sample/projects/sample",
        "/teams/sample/projects/sample?tab=issues",
        "/teams/sample/team-workspaces/sample/settings",
        "/teams/sample/pano",
        "/teams/sample/analytics",
        "/kanban",
        "/workspaces/w1/board",
        "/kanban",
        "/teams/sample/tasks/active",
        "/machines",
        "/machines/w1",
        "/events",
        "/events/hooks",
        "/events/w1",
        "/workflows",
        "/workflows/w1",
        "/machines",
        "/analytics",
        "/settings",
        "/workspaces/w1/settings?tab=automations",
        "/workspaces/w1/settings?tab=git",
        "/workspaces/w1/settings?tab=sharing",
        "/workspaces/w1/settings?tab=notifications",
        "/workspaces/w1/settings?tab=storage",
        "/workspaces/w1/settings?tab=input",
        "/workspaces/w1/settings?tab=slack",
        "/workspaces/w1/settings?tab=addon-webhook-webhooks",
        "/workspaces/w1/settings?tab=danger",
        "/workspaces/w1/settings?tab=addon-webhook-webhooks",
    ] {
        win.update(|w, cx| {
            app.update(cx, |d, cx| {
                match path {
                    "back" => d.back(false),
                    "forward" => d.back(true),
                    _ => d.visit(path.into()),
                }
                cx.notify();
            });
            for _ in 0..2 {
                w.draw(cx).clear(cx);
                let scale = w.scale_factor();
                // Exclude the rail, title bar, card background and its border.
                let quads = w.painted_quads();
                let inside = quads
                    .iter()
                    .filter(|q| {
                        q.bounds.origin.x.0 > 260. * scale
                            && q.bounds.origin.y.0 > 16. * scale
                            && q.bounds.size.width.0 >= 8. * scale
                            && q.bounds.size.height.0 >= 5. * scale
                            && q.background.as_solid().is_some_and(|c| c.a > 0.)
                    })
                    .collect::<Vec<_>>();
                assert!(!inside.is_empty(), "empty card on {path}");
                let tree = w.debug_a11y_tree_json().unwrap();
                assert!(!tree.contains("Loading…"), "early spinner on {path}");
                if path.starts_with("/settings") {
                    assert!(
                        tree.contains("General") && tree.contains("Profile"),
                        "missing tabs on {path}"
                    );
                }
            }
        });
        let route = win.update(|_, cx| app.read(cx).path.clone());
        let pending = win.debug_bounds("loading-area");
        if !visited.insert(route.clone()) {
            assert!(pending.is_none(), "repeat visit showed loading on {route}");
        }
        if let Some(area) = pending {
            let mark = win.debug_bounds("loading-sign").unwrap();
            if path != "/settings?tab=profile" {
                assert!(
                    area.size.height > gpui::px(100.),
                    "collapsed region on {path} {area:?}"
                );
                if let Some(panel) = win.debug_bounds("settings-panel") {
                    let offset = mark.center() - panel.center();
                    assert!(
                        offset.x.abs() <= gpui::px(1.) && offset.y.abs() <= gpui::px(1.),
                        "{path} {mark:?} {panel:?}"
                    );
                }
            }
            let delta = mark.center() - area.center();
            assert!(
                f32::from(delta.x).abs() <= 1. && f32::from(delta.y).abs() <= 1.,
                "{path} {mark:?} {area:?}"
            );
        }
        h.settle(&app, win, &rx);
    }
}

#[gpui::test]
fn navigation_centers_in_the_card_at_each_width(cx: &mut TestAppContext) {
    let h = Harness::new();
    for (width, collapsed) in [(1200., false), (1200., true), (420., true)] {
        let (app, win, rx) = h.open(cx, "/tasks/active", h.board().unwrap());
        win.simulate_resize(gpui::size(gpui::px(width), gpui::px(960.)));
        h.settle(&app, win, &rx);
        for (path, selector) in [
            ("/settings", "settings-panel"),
            ("/workspaces/w1/settings", "settings-panel"),
            ("/workspaces/w1", "content-card"),
        ] {
            win.update(|w, cx| {
                app.update(cx, |d, cx| {
                    d.collapsed = collapsed;
                    d.visit(path.into());
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
            let target = win.debug_bounds(selector).unwrap();
            let mark = win.debug_bounds("loading-sign").unwrap();
            let delta = target.center() - mark.center();
            assert!(
                delta.x.abs() <= gpui::px(1.) && delta.y.abs() <= gpui::px(1.),
                "{path} at {width} {target:?} {mark:?}"
            );
            h.settle(&app, win, &rx);
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn navigation_machine_dialog_keeps_the_indicator_centered_on_resize(cx: &mut TestAppContext) {
    let h = Harness::new();
    let (app, win, rx) = h.open(cx, "/tasks/active", h.board().unwrap());
    h.settle(&app, win, &rx);
    for width in [1100., 420.] {
        win.simulate_resize(gpui::size(gpui::px(width), gpui::px(720.)));
        win.update(|w, cx| {
            app.update(cx, |d, cx| {
                d.popup = Some(Popup::Machines);
                d.machines = None;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        win.executor()
            .advance_clock(std::time::Duration::from_millis(300));
        win.run_until_parked();
        win.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(w.debug_a11y_tree_json().unwrap().contains("Loading…"));
        });
        let area = win.debug_bounds("loading-area").unwrap();
        let mark = win.debug_bounds("loading-sign").unwrap();
        let delta = area.center() - mark.center();
        assert!(delta.x.abs() <= gpui::px(1.) && delta.y.abs() <= gpui::px(1.));
    }
}

#[gpui::test]
fn merged_workspace_keeps_the_page_and_opens_its_tasks(cx: &mut TestAppContext) {
    let h = Harness::new();
    for path in [
        "/workspaces/old?filter=ongoing#row",
        "/workspaces/old/tasks/t1?view=chat#message",
        "/tasks/active/old/t1?from=mail#row",
        "/kanban/chat/old/t1",
        "/workspaces/old/board/chat/t1",
        "/workspaces/old/tasks/new",
        "/workspaces/old/settings?tab=general",
        "/workspaces/old/settings?tab=addon-webhook-webhooks",
    ] {
        let mut board = h.board().unwrap();
        // The workspace can still be listed when the settings read comes back.
        if path.contains("/settings") {
            board.spaces[0].id = "old".into();
        }
        let from = h.count();
        // Enter through normal navigation. Mounting the test window directly
        // on a board would draw it before the harness connects the worker.
        let (app, win, rx) = h.open(cx, "/tasks/active", board);
        win.update(|_, cx| {
            app.update(cx, |d, cx| {
                d.visit(path.into());
                cx.notify();
            })
        });
        h.settle(&app, win, &rx);
        let requests = h.server.seen.lock().unwrap();
        let paths: Vec<_> = requests[from..].iter().map(|r| &r.target).collect();
        assert!(
            !paths.iter().any(|p| p.contains("/workspaces/old/")),
            "{paths:?}"
        );
        assert_eq!(
            paths
                .iter()
                .filter(|p| p.ends_with("/workspaces/old"))
                .count(),
            1,
            "{path} {paths:?}"
        );
        if !path.contains("/settings") && !path.ends_with("/new") {
            assert!(
                paths.iter().any(|p| p.contains("/workspaces/w1/tasks")),
                "{path} {paths:?}"
            );
        }
        assert_eq!(
            win.update(|_, cx| app.read(cx).path.clone()),
            path.replace("/old", "/w1"),
            "{paths:?}"
        );
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn merged_workspace_loads_card_images_from_the_destination(cx: &mut TestAppContext) {
    let h = Harness::new();
    let (app, win, rx) = h.open(cx, "/tasks/active", h.board().unwrap());
    win.simulate_resize(gpui::size(px(1200.), px(1000.)));
    app.update(win, |d, cx| {
        d.visit("/workspaces/old/tasks/gallery".into());
        cx.notify();
    });
    h.settle(&app, win, &rx);
    // The taller gallery can scroll above the viewport when switching back from the poster.
    let scroll_to_card = |win: &mut VisualTestContext| {
        app.update(win, |d, cx| {
            assert_eq!(d.path, "/workspaces/w1/tasks/gallery");
            let key = Key::from_path(&d.path).unwrap();
            d.threads[&key].list.scroll_to(gpui::ListOffset {
                item_ix: 0,
                offset_in_item: px(0.),
            });
            cx.notify();
        });
        h.settle(&app, win, &rx)
    };
    let tree = scroll_to_card(win);
    {
        let requests = h.server.seen.lock().unwrap();
        assert!(
            !requests
                .iter()
                .any(|r| r.target.contains("/workspaces/old/"))
        );
        for file in ["one", "two", "three"] {
            let path = format!("/workspaces/w1/tasks/gallery/attachments/{file}");
            assert!(requests.iter().any(|r| r.target.ends_with(&path)), "{path}");
        }
    }
    let lake = win.debug_bounds("image:Lake").unwrap().center();
    win.simulate_mouse_move(lake, None, Default::default());
    assert!(focus(win, &tree, "Lake"));
    ui::rows::click_option(win, "Poster");
    let tree = h.settle(&app, win, &rx);
    assert!(win.debug_bounds("poster:Mountain film").is_some());
    assert!(focus(win, &tree, "Mountain film"));
    assert!(focus(win, &tree, "Views"));
    activate(win, 1);
    h.settle(&app, win, &rx);
    scroll_to_card(win);
    let image = win.debug_bounds("image:Lake").unwrap();
    win.update(|w, _| {
        assert!(
            gpui::Bounds::new(Default::default(), w.viewport_size()).contains(&image.center()),
            "{image:?}"
        )
    });
    let before = h.count();
    win.simulate_mouse_move(image.center(), None, Default::default());
    win.simulate_click(image.center(), Default::default());
    win.update(|_, cx| {
        let d = app.read(cx);
        assert!(d.panel, "{image:?} {:?}", d.toast);
        assert_eq!(d.attachment_route, "/workspaces/w1/tasks/gallery");
        assert!(d.toast.is_none());
    });
    assert_eq!(h.count(), before, "preview should reuse the card image");
}

#[gpui::test]
fn gallery_images(cx: &mut TestAppContext) {
    let h = Harness::new();
    let (app, win, rx) = h.open(cx, "/workspaces/w1/tasks/gallery", h.board().unwrap());
    win.simulate_resize(gpui::size(px(1200.), px(1000.)));
    let tree = h.settle(&app, win, &rx);
    for label in ["Lake", "Ridge", "Snow"] {
        assert!(buttons(&tree).any(|b| b == label));
    }
    for selector in ["image:Lake", "image:Ridge", "image:Snow"] {
        let b = win.debug_bounds(selector).unwrap();
        assert_eq!(b.size, gpui::size(px(128.), px(72.)));
    }
    assert!(focus(win, &tree, "Poster"));
    activate(win, 1);
    let tree = h.settle(&app, win, &rx);
    assert!(buttons(&tree).any(|b| b == "Mountain film"));
    assert!(win.debug_bounds("poster:Mountain film").is_some());
    assert!(focus(win, &tree, "Views"));
    activate(win, 1);
    let tree = h.settle(&app, win, &rx);
    assert!(focus(win, &tree, "Pin card under the timeline"));
    activate(win, 1);
    let tree = h.settle(&app, win, &rx);
    assert!(buttons(&tree).filter(|b| *b == "Lake").count() >= 2);
}

#[gpui::test]
fn gallery_question_and_note(cx: &mut TestAppContext) {
    for path in ["/workspaces/w1/tasks/ask", "/pano/gallery"] {
        let h = Harness::new();
        let note = path.starts_with("/pano");
        h.mode(Changed);
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1200.), px(1400.)));
        let tree = h.settle(&app, win, &rx);
        if note {
            assert!(focus(win, &tree, "Try again"), "{:?}", names(&tree, path));
            let before = win.debug_bounds("image:Cloud").unwrap();
            h.mode(Normal);
            activate(win, 1);
            let tree = h.settle(&app, win, &rx);
            assert!(buttons(&tree).any(|b| b == "Hill"));
            assert_eq!(before, win.debug_bounds("image:Cloud").unwrap());
        } else {
            assert!(
                win.debug_bounds("image:Ridge").is_some(),
                "{:?}",
                names(&tree, path)
            );
            let key = Key::from_path(path).unwrap();
            app.update(win, |d, cx| {
                d.threads[&key].list.scroll_to(gpui::ListOffset {
                    item_ix: 0,
                    offset_in_item: px(0.),
                });
                cx.notify();
            });
            let tree = h.settle(&app, win, &rx);
            let before = win.debug_bounds("image:Ridge").unwrap();
            assert!(focus(win, &tree, "Try again"));
            h.mode(Normal);
            activate(win, 1);
            h.settle(&app, win, &rx);
            assert_eq!(before, win.debug_bounds("image:Ridge").unwrap());
            let start = h.count();
            let target = win.debug_bounds("image:Lake").unwrap().center();
            win.simulate_mouse_move(target, None, Default::default());
            win.simulate_click(target, Default::default());
            win.update(|_, cx| {
                let d = app.read(cx);
                assert!(
                    d.pending_file.is_some() || d.panel,
                    "{target:?} {:?} {:?}",
                    d.toast,
                    d.preview.is_some()
                );
            });
            assert_eq!(start, h.count());
        }
    }
}
