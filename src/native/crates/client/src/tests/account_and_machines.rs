// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

// Exercise each action through the HTTP client twice. A refusal must surface
// intact and neither a denial nor a successful write may trigger a replay.
macro_rules! action {
    ($name:ident, $request:expr, $method:literal, $path:literal, $body:expr, $response:expr) => {
        #[tokio::test]
        async fn $name() {
            let response = $response;
            let server = TestServer::start(move |r| {
                if r.header("x-agentrq-page-account") == Some("denied") {
                    return reply("403 Forbidden", &[], r#"{"error":"Permission denied"}"#);
                }
                if response.is_null() {
                    reply("204 No Content", &[], "")
                } else {
                    reply("200 OK", &[], &response.to_string())
                }
            }).await;
            let api = Api::new(&server.url).unwrap();
            let result = $request.send(&api).await.unwrap();
            assert_eq!(json!(result), $response);
            let denied = $request.account("denied").send(&api).await;
            assert!(matches!(denied, Err(Error::Http(403, ref v)) if v["error"] == "Permission denied"), "{denied:?}");
            let requests = server.requests();
            assert_eq!(requests.len(), 2);
            for r in requests {
                assert_eq!(r.method, $method);
                assert_eq!(r.target, concat!("/api/v1/", $path));
                if $body.is_null() {
                    assert!(r.body.is_empty());
                } else {
                    assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.body).unwrap(), $body);
                }
            }
        }
    };
}

action!(
    machine_custom_list,
    get_machines_id_custom_agents("m"),
    "GET",
    "machines/m/custom-agents",
    json!(null),
    json!({"agents":[]})
);
action!(
    machine_custom_save,
    put_machines_id_custom_agents_agent(
        "m",
        "sky",
        &SaveMachineCustomAgentRequest {
            name: Some("Sky".into()),
            command: Some(vec!["/opt/my agent".into(), "--stdio".into()]),
            ..Default::default()
        }
    ),
    "PUT",
    "machines/m/custom-agents/sky",
    json!({"name":"Sky","command":["/opt/my agent","--stdio"]}),
    json!({"agents":[{"id":"sky","name":"Sky","command":["/opt/my agent","--stdio"]}]})
);
action!(
    machine_custom_remove,
    delete_machines_id_custom_agents_agent("m", "sky"),
    "DELETE",
    "machines/m/custom-agents/sky",
    json!(null),
    json!({"agents":[]})
);
action!(
    machine_gateway_read,
    get_machines_id_acp_gateway("m"),
    "GET",
    "machines/m/acp-gateway",
    json!(null),
    json!({"default":"/local/gateway"})
);
action!(
    machine_gateway_save,
    put_machines_id_acp_gateway(
        "m",
        &SetMachineAcpGatewayRequest {
            program: Some("/opt/gateway".into()),
            ..Default::default()
        }
    ),
    "PUT",
    "machines/m/acp-gateway",
    json!({"program":"/opt/gateway"}),
    json!({"program":"/opt/gateway"})
);
action!(
    machine_gateway_clear,
    put_machines_id_acp_gateway(
        "m",
        &SetMachineAcpGatewayRequest {
            program: Some(String::new()),
            ..Default::default()
        }
    ),
    "PUT",
    "machines/m/acp-gateway",
    json!({"program":""}),
    json!({"default":"/local/gateway"})
);

action!(
    machine_list,
    get_machines(),
    "GET",
    "machines",
    json!(null),
    json!({"machines":[{"id":"m","online":false}]})
);
action!(
    machine_detail,
    get_machines_id("m"),
    "GET",
    "machines/m",
    json!(null),
    json!({"machine":{"id":"m","sessionCeiling":4}})
);
action!(
    machine_limit,
    patch_machines_id(
        "m",
        &MachineChanges {
            max_sessions: Some(3),
            ..Default::default()
        }
    ),
    "PATCH",
    "machines/m",
    json!({"maxSessions":3}),
    json!({"machine":{"id":"m","maxSessions":3}})
);
action!(
    machine_restore_default,
    patch_machines_id("m", &Default::default()).json(&json!({"maxSessions":null})),
    "PATCH",
    "machines/m",
    json!({"maxSessions":null}),
    json!({"machine":{"id":"m"}})
);
action!(
    machine_disable,
    patch_machines_id(
        "m",
        &MachineChanges {
            enabled: Some(false),
            ..Default::default()
        }
    ),
    "PATCH",
    "machines/m",
    json!({"enabled":false}),
    json!({"machine":{"id":"m","enabled":false}})
);
action!(
    machine_enable,
    patch_machines_id(
        "m",
        &MachineChanges {
            enabled: Some(true),
            ..Default::default()
        }
    ),
    "PATCH",
    "machines/m",
    json!({"enabled":true}),
    json!({"machine":{"id":"m","enabled":true}})
);
action!(
    machine_delete,
    delete_machines_id("m"),
    "DELETE",
    "machines/m",
    json!(null),
    json!(null)
);
action!(
    machine_enrol,
    post_machines_codes(),
    "POST",
    "machines/codes",
    json!({}),
    json!({"code":"test-code"})
);
action!(
    machine_restart,
    post_machines_id_restart(
        "m",
        &RestartMachine {
            version: Some(String::new()),
            ..Default::default()
        }
    ),
    "POST",
    "machines/m/restart",
    json!({"version":""}),
    json!({"status":"ok"})
);
action!(
    machine_confirm,
    post_machines_id_confirm(
        "m",
        &MachineConfirmation {
            connected_from: Some("::1".into()),
            ..Default::default()
        }
    ),
    "POST",
    "machines/m/confirm",
    json!({"connectedFrom":"::1"}),
    json!({"status":"ok"})
);
action!(
    machine_sessions,
    get_machines_id_sessions("m"),
    "GET",
    "machines/m/sessions",
    json!(null),
    json!({"sessions":[{"id":"s","status":"running"}]})
);
action!(
    machine_agents,
    get_machines_id_acp_agents("m"),
    "GET",
    "machines/m/acp-agents",
    json!(null),
    json!({"agents":[{"id":"sky"}]})
);
action!(
    machine_registry,
    get_acp_registry_agents(),
    "GET",
    "acp-registry/agents",
    json!(null),
    json!({"agents":[{"id":"sky","name":"Sky"}]})
);
action!(
    machine_sign_in,
    get_machines_id_agent_sign_in("m").query("agent", "sky"),
    "GET",
    "machines/m/agent-sign-in?agent=sky",
    json!(null),
    json!({"agent":"sky","ways":[{"id":"token","saved":false}]})
);
action!(
    machine_save_key,
    put_machines_id_agent_sign_in_key(
        "m",
        &SaveAgentKeyRequest {
            agent: Some("sky".into()),
            way: Some("token".into()),
            key: Some("sample".into()),
            ..Default::default()
        }
    ),
    "PUT",
    "machines/m/agent-sign-in/key",
    json!({"agent":"sky","way":"token","key":"sample"}),
    json!({"status":"ok"})
);
action!(
    machine_clear_key,
    put_machines_id_agent_sign_in_key(
        "m",
        &SaveAgentKeyRequest {
            agent: Some("sky".into()),
            way: Some("token".into()),
            key: Some(String::new()),
            ..Default::default()
        }
    ),
    "PUT",
    "machines/m/agent-sign-in/key",
    json!({"agent":"sky","way":"token","key":""}),
    json!({"status":"ok"})
);
action!(
    machine_launch,
    post_workspaces_id_agent(
        "w",
        &LaunchAgent {
            machine_id: Some("m".into()),
            kind: Some("acp-gateway".into()),
            agent: Some("sky".into()),
            ..Default::default()
        }
    ),
    "POST",
    "workspaces/w/agent",
    json!({"machineId":"m","kind":"acp-gateway","agent":"sky"}),
    json!({"session":{"id":"s"}})
);
action!(
    session_open,
    get_sessions_id("s"),
    "GET",
    "sessions/s",
    json!(null),
    json!({"session":{"id":"s","machineId":"m"}})
);
action!(
    session_stop,
    delete_sessions_id("s"),
    "DELETE",
    "sessions/s",
    json!(null),
    json!(null)
);
action!(
    session_interrupt,
    post_sessions_id_interrupt("s"),
    "POST",
    "sessions/s/interrupt",
    json!(null),
    json!(null)
);
action!(
    session_restart,
    post_sessions_id_restart(
        "s",
        &TerminalSize {
            cols: Some(90),
            rows: Some(30),
            ..Default::default()
        }
    ),
    "POST",
    "sessions/s/restart",
    json!({"cols":90,"rows":30}),
    json!({"session":{"id":"next"}})
);
action!(
    session_terminal,
    post_sessions_id_terminal_ticket("s"),
    "POST",
    "sessions/s/terminal/ticket",
    json!(null),
    json!({"ticket":"single-use","expiresIn":10})
);

action!(
    account_root_login,
    post_auth_root_login(&PostAuthRootLoginBody {
        root_token: Some("sample".into()),
        ..Default::default()
    }),
    "POST",
    "auth/root/login",
    json!({"rootToken":"sample"}),
    json!({"status":"ok"})
);
action!(
    account_user,
    get_auth_user(),
    "GET",
    "auth/user",
    json!(null),
    json!({"id":"me","name":"Sam","addons":["authn"]})
);
action!(
    account_refresh,
    post_auth_refresh(),
    "POST",
    "auth/refresh",
    json!(null),
    json!({"status":"ok","accountId":"home"})
);
action!(
    account_switch,
    post_auth_refresh_account(&PostAuthRefreshAccountBody {
        account_id: Some("studio".into()),
        ..Default::default()
    }),
    "POST",
    "auth/refresh/account",
    json!({"accountId":"studio"}),
    json!({"accountId":"studio"})
);
action!(
    account_logout,
    post_auth_logout(),
    "POST",
    "auth/logout",
    json!(null),
    json!(null)
);
action!(
    account_settings,
    get_account_settings(),
    "GET",
    "account/settings",
    json!(null),
    json!({"settings":{"display":{"timeFormat":"12h"},"email":{"news":"off"}}})
);
action!(
    account_clock,
    put_account_settings(&Default::default()).json(&json!({"display":{"timeFormat":"24h"}})),
    "PUT",
    "account/settings",
    json!({"display":{"timeFormat":"24h"}}),
    json!({"settings":{"display":{"timeFormat":"24h"}}})
);
action!(
    account_news,
    put_account_settings(&Default::default()).json(&json!({"email":{"news":"off"}})),
    "PUT",
    "account/settings",
    json!({"email":{"news":"off"}}),
    json!({"settings":{"email":{"news":"off"}}})
);
action!(
    account_delete,
    delete_account(&DeleteAccountBody {
        confirmation: Some("DELETE ALL MY DATA".into()),
        ..Default::default()
    }),
    "DELETE",
    "account",
    json!({"confirmation":"DELETE ALL MY DATA"}),
    json!(null)
);

action!(
    billing_fetch,
    get_billing(),
    "GET",
    "billing",
    json!(null),
    json!({"organizationId":"home","status":"active"})
);
action!(
    billing_refresh,
    post_billing_refresh(),
    "POST",
    "billing/refresh",
    json!(null),
    json!({"status":"active","seats":2})
);
action!(
    billing_checkout,
    post_billing_checkout(&Order {
        plan_id: Some(1),
        period: Some("month".into()),
        seats: Some(2),
        agrees_to_renew: Some(true),
        ..Default::default()
    }),
    "POST",
    "billing/checkout",
    json!({"planId":1,"period":"month","seats":2,"agreesToRenew":true}),
    json!({"url":"https://example.invalid/test"})
);
action!(
    billing_portal,
    post_billing_portal(),
    "POST",
    "billing/portal",
    json!(null),
    json!({"url":"https://example.invalid/portal"})
);
action!(
    billing_payment,
    get_billing_payment(),
    "GET",
    "billing/payment",
    json!(null),
    json!({"amount":2400,"currency":"usd","taxed":true})
);
action!(
    billing_quote,
    post_billing_quote(&Change {
        plan_id: Some(1),
        seats: Some(3),
        ..Default::default()
    }),
    "POST",
    "billing/quote",
    json!({"planId":1,"seats":3}),
    json!({"dueTotal":750,"revision":2})
);
action!(
    billing_change,
    post_billing_change(&Change {
        plan_id: Some(1),
        seats: Some(3),
        quote: Some(Quote {
            due_total: Some(750),
            revision: Some(2),
            ..Default::default()
        }),
        ..Default::default()
    }),
    "POST",
    "billing/change",
    json!({"planId":1,"seats":3,"quote":{"dueTotal":750,"revision":2}}),
    json!({"payUrl":"https://example.invalid/pay"})
);
action!(
    billing_undo,
    post_billing_change_undo(&Waiting {
        pending_until: Some("2027-02-01T00:00:00Z".into()),
        seats: Some(3),
        ..Default::default()
    }),
    "POST",
    "billing/change/undo",
    json!({"pendingUntil":"2027-02-01T00:00:00Z","seats":3}),
    json!({})
);
action!(
    billing_founded,
    get_billing_founded(),
    "GET",
    "billing/founded",
    json!(null),
    json!({"subscriptions":[{"organizationId":"studio","standing":"runs","until":"2027-02-01T00:00:00Z"}]})
);
action!(
    billing_cancel,
    post_billing_founded_id_cancel(
        "studio",
        &CancelFounded {
            until: Some("2027-02-01T00:00:00Z".into()),
            ..Default::default()
        }
    ),
    "POST",
    "billing/founded/studio/cancel",
    json!({"until":"2027-02-01T00:00:00Z"}),
    json!({"until":"2027-02-01T00:00:00Z"})
);
