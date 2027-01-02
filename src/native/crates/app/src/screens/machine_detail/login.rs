// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Interactive machine sign-in and its short-lived terminal session.
use super::*;

fn machine_key(o: &Ops) -> String {
    if o.key == "V024" {
        s(&o.data["session"]["machineId"]).into()
    } else {
        o.id.clone()
    }
}
#[derive(Default, PartialEq)]
struct Prompt {
    link: String,
    code: String,
    paste: bool,
    enter: bool,
}
// The link can carry a token, and the code authorizes a device.
impl std::fmt::Debug for Prompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prompt").finish_non_exhaustive()
    }
}

#[std::prelude::v1::test]
fn login_debug_omits_link_and_code() {
    let prompt = read_prompt("https://example.org/?token=private\nABCD-1234");
    assert!(!prompt.link.is_empty() && !prompt.code.is_empty());
    assert_eq!(format!("{prompt:?}"), "Prompt { .. }");
}

// Match the sign-in dialog's safeHref before handing a supplied key link to the OS.
fn key_link(value: &str) -> Option<&str> {
    let link = value.trim();
    let (scheme, _) = link.split_once("://")?;
    (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")).then_some(link)
}

#[std::prelude::v1::test]
fn agent_key_links_are_web_links() {
    for link in [
        "https://example.org/x",
        " http://internal/x ",
        "\tHtTpS://example.org/keys\n",
    ] {
        assert_eq!(key_link(link), Some(link.trim()));
    }
    for link in [
        "",
        "//example.org",
        "https:example.org",
        "file:///tmp/key",
        "javascript:alert(1)",
        "data:text/html,x",
        "mailto:a@b",
        "other:https://example.org",
    ] {
        assert_eq!(key_link(link), None, "{link}");
    }
}

fn read_prompt(output: &str) -> Prompt {
    use std::sync::LazyLock;
    static LINK: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"https?://[^\s"'<>]+"#).expect("valid sign-in prompt pattern")
    });
    static CODE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\b[A-Z0-9]{4,5}-[A-Z0-9]{4,5}\b").expect("valid sign-in prompt pattern")
    });
    static PASTE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)\b(paste|enter)\b[^.]*\bcode\b")
            .expect("valid sign-in prompt pattern")
    });
    let mut prompt = Prompt::default();
    for line in output.lines() {
        let line = line
            .trim_start_matches(|c: char| c.is_whitespace() || ('⠁'..='⣿').contains(&c))
            .trim_start_matches("[auth]")
            .trim();
        if [
            "[acp-gateway]",
            "agentrqd: ",
            "npm ",
            "Running terminal login",
            "Complete the login in your terminal",
            "Logging in with",
        ]
        .iter()
        .any(|p| line.starts_with(p))
        {
            continue;
        }
        if let Some(m) = LINK.find(line) {
            let link = m
                .as_str()
                .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
            if prompt.link.is_empty()
                && let Ok(url) = url::Url::parse(link)
                && !matches!(
                    url.host_str(),
                    None | Some("localhost" | "127.0.0.1" | "[::1]")
                )
            {
                prompt.link = link.to_owned()
            }
        } else if let Some(m) = CODE.find(line) {
            prompt.code = m.as_str().to_owned()
        }
        prompt.enter |= line.to_ascii_lowercase().contains("press enter once");
        prompt.paste |= PASTE.is_match(line);
    }
    prompt.paste &= prompt.code.is_empty();
    prompt
}
#[std::prelude::v1::test]
fn login_prompts() {
    let p = read_prompt(
        "npm https://example.org\nhttp://localhost:8000/\n[auth] https://login.example.com/ABCD-1234).\nPaste your code",
    );
    assert_eq!(p.link, "https://login.example.com/ABCD-1234");
    assert!(p.paste);
    assert!(p.code.is_empty());
    let p = read_prompt("Enter this code: ABCD-12345\nPress Enter once done");
    assert!(!p.paste);
    assert!(p.enter);
    assert_eq!(p.code, "ABCD-12345");
    assert_eq!(
        read_prompt("file:///abc\nhttp://[::1]/test"),
        Prompt::default()
    );
}

// The subscription belongs to the dialog. Closing it, changing methods or leaving
// the page also cancels a session that was still being created.
pub(in super::super) struct AgentLogin {
    _updates: gpui::Subscription,
    _listener: gpui::Task<()>,
    term: Option<Entity<terminal::Terminal>>,
    checking: bool,
}
pub(super) enum LoginEvent {
    Started(String),
    Done,
    Failed(String),
}
// Login sessions are removed on exit. A GET after that point returns 404
// for both success and failure. Subscribe before starting so a fast login's
// final event waits in the channel until the POST tells us its session id.
pub(super) async fn run_login(
    api: Api,
    space: String,
    body: StartAgentSignInRequest,
    mut updates: tokio::sync::mpsc::UnboundedReceiver<Value>,
    tx: tokio::sync::mpsc::UnboundedSender<LoginEvent>,
) {
    let key = match post_workspaces_id_agent_sign_in(&space, &body)
        .send(&api)
        .await
    {
        Ok(reply) => reply.session.and_then(|v| v.id).unwrap_or_default(),
        Err(e) => {
            let _ = tx.send(LoginEvent::Failed(e.to_string()));
            return;
        }
    };
    if key.is_empty() {
        let _ = tx.send(LoginEvent::Failed(
            "The machine did not start a sign-in.".into(),
        ));
        return;
    }
    let _ = tx.send(LoginEvent::Started(key.clone()));
    while let Some(change) = updates.recv().await {
        if s(&change["id"]) != key {
            continue;
        }
        let result = match s(&change["status"]) {
            "exited" if change["exitCode"] == 0 => LoginEvent::Done,
            "failed" | "exited" | "killed" => LoginEvent::Failed(s(&change["error"]).into()),
            _ => continue,
        };
        let _ = tx.send(result);
        return;
    }
    // Closing the dialog races the machine removing the finished session.
    match delete_sessions_id(&key).send(&api).await {
        Ok(_) | Err(client::api::Error::Http(404, _)) => {}
        Err(_) => eprintln!("Could not cancel the machine sign-in session"),
    }
}
fn begin_login(o: &mut Ops, cx: &mut Cx) {
    let Some(api) = o.api.clone() else { return };
    let space = s(&o.item["workspaceId"]).to_owned();
    if space.is_empty() {
        o.error = "No workspace selected.".into();
        return;
    }
    let body = StartAgentSignInRequest {
        machine_id: Some(machine_key(o)),
        agent: Some(s(&o.item["agent"]).into()),
        way: Some(id(&o.item["way"])),
        allow_unverified: Some(consented(o)),
        cols: Some(1000),
        rows: Some(40),
        ..Default::default()
    };
    let (tx, mut events) = tokio::sync::mpsc::unbounded_channel();
    o.error.clear();
    let Some(owner) = o.owner.upgrade() else {
        return;
    };
    let (changes, updates) = tokio::sync::mpsc::unbounded_channel();
    let subscription = cx.subscribe(&owner, move |_, _, change: &SessionChanged, _| {
        let _ = changes.send(change.0.clone());
    });
    let client = api.clone();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        rt.block_on(run_login(api, space, body, updates, tx));
    });
    let listener = cx.spawn(async move |weak, cx| {
        loop {
            let event = events.recv().await;
            if !weak
                .update(cx, |o, cx| {
                    let Some(login) = o.agent_login.as_mut() else {
                        return false;
                    };
                    match event {
                        Some(LoginEvent::Started(key)) => {
                            let term =
                                cx.new(|cx| terminal::Terminal::login(client.clone(), key, cx));
                            cx.observe(&term, |_, _, cx| cx.notify()).detach();
                            login.term = Some(term);
                        }
                        Some(LoginEvent::Done) => {
                            o.item["done"] = json!(true);
                            o.agent_login = None;
                            if let Some(panel) = &o.agent_panel {
                                panel.update(cx, |p, cx| p.recheck(cx));
                            }
                        }
                        Some(LoginEvent::Failed(error)) => {
                            o.error = format!("The sign-in did not finish. {error}");
                            o.agent_login = None;
                        }
                        None => {
                            o.error = "The sign-in did not finish.".into();
                            o.agent_login = None;
                        }
                    }
                    cx.notify();
                    o.agent_login.is_some()
                })
                .unwrap_or(false)
            {
                break;
            }
        }
    });
    o.agent_login = Some(AgentLogin {
        _updates: subscription,
        _listener: listener,
        term: None,
        checking: false,
    });
}
fn choose_way(o: &mut Ops, v: Value, cx: &mut Cx) {
    o.agent_login = None;
    o.secrets.clear();
    o.fields.remove("login-code");
    o.error.clear();
    o.item["replace"] = json!(false);
    o.item["way"] = v;
    if o.item["way"]["kind"] == "link" {
        begin_login(o, cx)
    }
}
pub(super) async fn sign_in_methods(api: Api, machine: String, agent: String) -> Result<Value> {
    let methods = get_machines_id_agent_sign_in(&machine)
        .query("agent", &agent)
        .send(&api)
        .await?;
    Ok(json!(methods))
}

pub(in super::super) fn sign_in(o: &mut Ops, cx: &mut Cx) {
    let agent = s(&o.item["agent"]).to_owned();
    if agent.is_empty() {
        o.error = "Select an agent.".into();
        return;
    }
    o.dialog_scroll = Default::default();
    o.panel = "Sign in".into();
    o.data["signIn"] = Value::Null;
    o.item["done"] = json!(false);
    let machine = machine_key(o);
    o.request(
        cx,
        move |api| sign_in_methods(api, machine, agent),
        |o, d, cx| {
            let first = d["ways"][0].clone();
            o.data["signIn"] = d;
            choose_way(o, first, cx)
        },
    )
}
fn save_key(o: &mut Ops, remove: bool, cx: &mut Cx) {
    let way = id(&o.item["way"]);
    let key = if remove {
        String::new()
    } else {
        o.secrets[&way].0.read(cx).value().trim().to_owned()
    };
    if !remove && key.is_empty() {
        return;
    }
    let body = SaveAgentKeyRequest {
        agent: Some(s(&o.item["agent"]).into()),
        way: Some(way.clone()),
        key: Some(key),
        ..Default::default()
    };
    save!(
        o,
        cx,
        put_machines_id_agent_sign_in_key(&machine_key(o), &body),
        move |o, _, _| {
            o.secrets.clear();
            o.item["done"] = json!(!remove);
            o.item["way"]["saved"] = json!(!remove);
            if let Some(rows) = o.data["signIn"]["ways"].as_array_mut() {
                for v in rows {
                    if id(v) == way {
                        v["saved"] = json!(!remove)
                    }
                }
            }
        }
    )
}
fn submit_login(o: &mut Ops, paste: bool, cx: &mut Cx) {
    let line = if paste {
        o.val("login-code", cx)
    } else {
        String::new()
    };
    if paste && line.is_empty() {
        return;
    }
    if let Some(login) = o.agent_login.as_mut() {
        if login
            .term
            .as_ref()
            .is_some_and(|t| t.read(cx).submit_login(&line))
        {
            login.checking = true;
            o.error.clear();
            o.fields.remove("login-code");
        } else {
            o.error = "Reconnecting to the machine. Try again in a moment.".into()
        }
    }
}
pub(in super::super) fn ways(o: &mut Ops, cx: &mut Cx) -> Div {
    let machine = if o.key == "V024" {
        s(&o.item["machineName"]).to_owned()
    } else {
        name(&o.data["machine"])
    };
    let agent = s(&o.item["agent"]).to_owned();
    let way = o.item["way"].clone();
    let done = o.item["done"] == true;
    let workspace = o.item["workspaceLaunch"] == true;
    let machine_dialog = o.key == "V017" && !workspace && o.item["spin"] != true;
    let display = o
        .agent_panel
        .as_ref()
        .filter(|_| workspace || machine_dialog)
        .map(|p| p.read(cx).agent())
        .filter(|a| a.id == agent && !a.name.is_empty())
        .map(|a| a.name)
        .unwrap_or_else(|| agent.clone());
    let context = format!("On {machine}, for every workspace that runs {display} there.");
    let mut panel = if workspace || machine_dialog {
        let close = o
            .action("dismiss-login", "", cx, move |o, cx| {
                dismiss_login(o, workspace, cx);
            })
            .aria_label("Close")
            .size(px(20.))
            .px_0()
            .child(icon(
                r#"<path stroke-width="2" d="M6 6l12 12M6 18L18 6"/>"#,
                16.,
                o.p.muted,
            ));
        let context = gpui::StyledText::new(context).with_highlights([(
            3..3 + machine.len(),
            gpui::HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                color: Some(rgb(o.p.ink).into()),
                ..Default::default()
            },
        )]);
        col().relative().flex_none().gap(px(12.))
        .when_else(o.narrow,|d|d.px(px(24.)).pt(px(86.)).pb(px(24.)),|d|d.pl(px(88.)).pr(px(32.)).pt(px(32.)).pb(px(29.)))
        .child(line().absolute().left(px(if o.narrow {24.}else{32.})).top(px(if o.narrow{28.}else{32.})).size(px(40.)).justify_center().rounded(px(8.)).bg(rgb(o.p.hover)).border_1().border_color(rgb(if o.p.stage==ui::theme::DARK.stage {0x3f3f46} else {o.p.line}))
            .child(icon(r#"<path stroke-width="1.75" d="M15 7a2 2 0 012 2m4 0a6 6 0 01-7.743 5.743L11 17H9v2H7v2H4a1 1 0 01-1-1v-2.586a1 1 0 01.293-.707l5.964-5.964A6 6 0 1121 9z"/>"#,20.,o.p.quiet)))
        .child(close.absolute().top(px(if o.narrow{34.}else{37.})).right(px(if o.narrow{20.}else{24.})))
        .child(text(format!("Sign in to {display}"),20.,28.,o.p.ink).font_weight(FontWeight::BOLD).whitespace_normal())
        .child(div().mt(px(-3.)).text_size(px(14.)).line_height(px(23.)).text_color(rgb(o.p.quiet)).whitespace_normal().child(context))
    } else {
        o.card()
            .child(format!("Sign in to {display}"))
            .child(o.note(context))
    };
    let ways = list(&o.data["signIn"]["ways"]);
    if done {
        let message = if way["kind"] == "key" {
            format!("{display} uses this key from its next start.")
        } else {
            format!("{display} is signed in on {machine}.")
        };
        panel = panel.child(
            line()
                .when(workspace, |d| {
                    d.child(icon(
                        r#"<path stroke-width="2.5" d="M5 12l4 4L19 6"/>"#,
                        14.,
                        o.p.ink,
                    ))
                })
                .child(text(message, 13., 20., o.p.ink).whitespace_normal()),
        );
    } else if o.data["signIn"].is_null() && o.busy {
        panel = panel.child(o.note(format!("Asking {machine} how {agent} signs in…")))
    } else if ways.is_empty() {
        if !o.error.is_empty() {
            panel = panel.child(o.action("retry-login", "Try again", cx, sign_in))
        } else {
            panel=panel.child(text(format!("{display} has no sign-in that can be finished from another device. Sign it in on {machine} itself."),11.,18.,o.p.quiet).font_weight(FontWeight::MEDIUM).mt(px(4.)).whitespace_normal())
        }
    } else {
        if ways.len() > 1 {
            let selected = ways
                .iter()
                .position(|entry| id(entry) == id(&way))
                .unwrap_or_default();
            let options = ways
                .iter()
                .map(|entry| {
                    let mut label = name(entry);
                    if label.is_empty() {
                        label = if entry["kind"] == "key" {
                            "API key".into()
                        } else {
                            "Account".into()
                        };
                    }
                    ui::forms::Segment {
                        label,
                        disabled: o.busy,
                    }
                })
                .collect();
            let owner = cx.weak_entity();
            panel = panel.child(ui::forms::segmented(
                "agent-methods",
                "Sign-in method",
                options,
                selected,
                ui::forms::SegmentStyle::Stretch,
                o.p,
                move |index, _, cx| {
                    let _ = owner.update(cx, |o, cx| {
                        if !o.busy
                            && let Some(value) = list(&o.data["signIn"]["ways"]).get(index).cloned()
                        {
                            choose_way(o, value, cx);
                            cx.notify();
                        }
                    });
                },
            ));
        }
        if way["kind"] == "key" {
            if way["saved"] == true && o.item["replace"] != true {
                panel = panel.child(format!("A key is saved on {machine}.")).child(
                    wrap()
                        .child(o.action("remove-key", "Remove", cx, |o, cx| save_key(o, true, cx)))
                        .child(o.action("replace-key", "Replace", cx, |o, _| {
                            o.item["replace"] = json!(true)
                        })),
                )
            } else {
                if let Some(link) = key_link(s(&way["keyLink"])).map(str::to_owned) {
                    panel = panel.child(o.action("get-key", "Get a key", cx, move |_, cx| {
                        system::open::url(cx, &link)
                    }))
                }
                panel=panel.child(o.secret(id(&way),way["keyLabel"].as_str().unwrap_or("API key"),false,cx))
 .child(o.note(format!("Kept on {machine} in a file only you can read. AgentRQ passes it on and never stores it.")))
 .child(o.primary("Save key",cx,|o,cx|save_key(o,false,cx)).when(o.secrets[&id(&way)].0.read(cx).value().trim().is_empty(),|d|d.opacity(0.5)))
            }
        } else if let Some(login) = &o.agent_login {
            let prompt = login
                .term
                .as_ref()
                .map(|t| read_prompt(&t.read(cx).login_prompt()))
                .unwrap_or_default();
            if prompt.link.is_empty() {
                panel = panel.child(o.note(format!("Getting a sign-in link from {machine}…")))
            } else {
                panel = panel
                    .child("1. Open the sign-in page and sign in")
                    .child(
                        o.action("open-link", "Open sign-in page", cx, move |_, cx| {
                            system::open::url(cx, &prompt.link)
                        }),
                    );
                if !prompt.code.is_empty() {
                    panel = panel.child("2. Enter this code there").child(
                        wrap().child(prompt.code.clone()).child(o.copy(
                            "Device code",
                            prompt.code,
                            cx,
                        )),
                    );
                    if !prompt.enter {
                        panel = panel.child(
                            o.note(format!("{agent} finishes here on its own once you have.")),
                        )
                    }
                }
                if login.checking {
                    panel = panel.child("Signing in…")
                } else if prompt.paste {
                    panel = panel
                        .child(o.input("login-code", "2. Paste the code the page shows", "", 1, cx))
                        .child(o.primary("Sign in", cx, |o, cx| submit_login(o, true, cx)))
                } else if prompt.enter {
                    panel = panel
                        .child(o.primary("I've signed in", cx, |o, cx| submit_login(o, false, cx)))
                } else {
                    panel = panel.child(o.note("Waiting for you…"))
                }
            }
        } else {
            panel = panel.child(o.action("retry-login", "Try again", cx, begin_login))
        }
    }
    if o.item["spin"] == true {
        return panel
            .when(done, |d| {
                d.child(o.primary("Spin up", cx, |o, cx| {
                    close_login(o);
                    let _ = o.owner.update(cx, |t, cx| t.finish_spin_sign_in(true, cx));
                }))
            })
            .child(o.action(
                "close-login",
                if done { "Close" } else { "Cancel" },
                cx,
                |o, cx| {
                    close_login(o);
                    let _ = o.owner.update(cx, |t, cx| t.finish_spin_sign_in(false, cx));
                },
            ));
    }
    if workspace || machine_dialog {
        let label = if done { "Close" } else { "Cancel" };
        let dark = o.p.stage == ui::theme::DARK.stage;
        let mut footer = wrap()
            .when_else(o.narrow, |d| d.justify_center(), |d| d.justify_end())
            .gap(px(12.))
            .px(px(20.))
            .py(px(12.))
            .rounded_b(px(4.))
            .bg(rgb(if dark { 0x121214 } else { 0xfafbfc }))
            .border_t_1()
            .border_color(rgb(o.p.line))
            .child(
                o.action("close-login", "", cx, move |o, cx| {
                    dismiss_login(o, workspace, cx);
                })
                .aria_label(label)
                .h(px(38.))
                .px(px(16.))
                .child(ui::rows::tracked(
                    &label.to_uppercase(),
                    11.,
                    1.1,
                    if dark { 0xd4d4d8 } else { o.p.button },
                    FontWeight::BLACK,
                )),
            );
        if done {
            let title = format!("Start {display}");
            let checking = agent != "claude-code"
                && o.agent_panel
                    .as_ref()
                    .is_some_and(|panel| panel.read(cx).checking);
            footer = footer.child(
                o.action(format!("primary-{title}"), "", cx, move |o, cx| {
                    if machine_dialog {
                        close_login(o);
                    }
                    start_agent(o, cx)
                })
                .aria_label(title.clone())
                .rounded(px(4.))
                .bg(rgb(o.p.ink))
                .h(px(38.))
                .px(px(20.))
                .opacity(if checking { 0.5 } else { 1. })
                .child(ui::rows::tracked(
                    &title.to_uppercase(),
                    11.,
                    1.1,
                    o.p.stage,
                    FontWeight::BLACK,
                )),
            );
        }
        return col().flex_none().child(panel).child(footer);
    }
    panel.child(o.action(
        "close-login",
        if done { "Close" } else { "Cancel" },
        cx,
        |o, cx| {
            close_login(o);
            if let Some(panel) = &o.agent_panel {
                panel.update(cx, |p, cx| p.recheck(cx))
            }
        },
    ))
}
fn dismiss_login(o: &mut Ops, workspace: bool, cx: &mut Cx) {
    close_login(o);
    if workspace {
        let _ = o.owner.update(cx, |t, cx| t.close_workspace_login(cx));
    } else if let Some(panel) = &o.agent_panel {
        panel.update(cx, |p, cx| p.recheck(cx));
    }
}
pub(in super::super) fn close_login(o: &mut Ops) {
    o.agent_login = None;
    o.secrets.clear();
    o.fields.remove("login-code");
    o.panel.clear();
    o.error.clear();
    o.data["signIn"] = Value::Null;
}
