// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace memory is read-only. Follow only links inside the selected source.
use super::*;
fn target(path: &str) -> Option<String> {
    let (scheme, rest) = path.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("memory") {
        return None;
    }
    let rest = rest
        .strip_prefix("//")
        .or_else(|| rest.strip_prefix('/'))
        .unwrap_or(rest);
    let name = decode(rest).trim().to_lowercase();
    (!name.is_empty()
        && !name.contains(['/', '\\', '?', '#'])
        && !matches!(name.as_str(), "." | ".."))
    .then_some(name)
}
fn unlinked(data: &Value, doc: &content::Document) -> Vec<String> {
    let mut linked = HashSet::new();
    let mut visit = |line: &content::Line| {
        linked.extend(
            line.runs
                .iter()
                .filter_map(|(_, style)| target(style.link.as_deref()?)),
        );
    };
    for (_, block) in &doc.blocks {
        visit(&block.line);
        if let content::Kind::Table(rows) = &block.kind {
            for cell in rows.iter().flatten() {
                visit(cell);
            }
        }
    }
    let mut names = list(data, "names")
        .iter()
        .map(|v| string(v, "name"))
        .filter(|s| !s.is_empty() && *s != "memory.md" && !linked.contains(*s))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    names.sort();
    names
}
fn url(ws: &str, source: &str, name: &str) -> String {
    format!(
        "/workspaces/{ws}/settings?tab=memories&source={}&memory={}",
        encode(source),
        encode(name)
    )
}
fn previous_in_source(previous: &str, ws: &str, source: &str) -> bool {
    base(previous) == format!("/workspaces/{ws}/settings")
        && query(previous, "tab") == "memories"
        && decode(query(previous, "source")) == source
}

fn retry(message: &'static str, p: Palette, cx: &Cx) -> Div {
    column()
        .gap(px(8.))
        .child(
            text(message, 11., 16.5, 0xdc2626)
                .font_weight(FontWeight::BOLD)
                .id("memory-error")
                .role(Role::Alert),
        )
        .child(
            button("memory-retry", "Try again", p, cx, |t, _, _| {
                t.work.refresh()
            })
            .child(caps("Try again", 0xdc2626)),
        )
}

async fn load(api: Api, id: String, source: String, name: String) -> ApiResult<Value> {
    let peers = r::get_workspaces_id_teammate_memories(&id)
        .send(&api)
        .await
        .ok()
        .and_then(|d| d.teammates);
    let names = if source.is_empty() {
        r::get_workspaces_id_memories(&id)
            .send(&api)
            .await?
            .memories
    } else {
        r::get_workspaces_id_teammate_memories_teammate_workspace_id_memories(&id, &source)
            .send(&api)
            .await?
            .memories
    }
    .unwrap_or_default();
    let doc = if !names.iter().any(|m| m.name.as_deref() == Some(&name)) {
        Ok(None)
    } else if source.is_empty() {
        r::get_workspaces_id_memories_name(&id, &name)
            .send(&api)
            .await
            .map(|r| r.memory)
    } else {
        r::get_workspaces_id_teammate_memories_teammate_workspace_id_memories_name(
            &id, &source, &name,
        )
        .send(&api)
        .await
        .map(|r| r.memory)
    };
    // Keep the source tabs and Back available when only the document failed.
    let failed = doc.is_err();
    let doc = doc.ok().flatten();
    Ok(json!({"names":names,"memory":doc,"peers":peers,"failed":failed}))
}
// The workspace itself need not change when a teammate leaves. Discard
// the file and the index together as soon as the source is no longer shared.
async fn sources(api: Api, ws: String) -> ApiResult<Value> {
    match r::get_workspaces_id_teammate_memories(&ws).send(&api).await {
        Ok(reply) => Ok(json!(reply.teammates.unwrap_or_default())),
        Err(client::api::Error::Http(403 | 404, _)) => Ok(json!([])),
        Err(e) => Err(e),
    }
}
fn refresh_sources(work: &mut Pages, source: &str, peers: Value) {
    let Some(data) = &mut work.data else { return };
    data["peers"] = peers;
    if !source.is_empty()
        && !list(data, "peers")
            .iter()
            .any(|p| string(p, "workspaceId") == source)
    {
        *data = json!({"peers":data["peers"],"revoked":true});
    } else if data["revoked"] == true {
        work.refresh()
    }
}

#[tokio::test]
async fn revoked_memory_drops_both_the_document_and_file_names() {
    use test_server::{TestServer, reply};
    for status in ["200 OK", "403 Forbidden", "404 Not Found"] {
        let server = TestServer::start(move |req| {
            assert_eq!(req.target, "/api/v1/workspaces/w/teammate-memories");
            reply(status, &[], r#"{"teammates":[]}"#)
        })
        .await;
        let mut work = Pages {
            data: Some(json!({"memory":{"content":"text"},"names":[{"name":"private.md"}]})),
            ..Default::default()
        };
        refresh_sources(&mut work, "peer", json!([{"workspaceId":"peer"}]));
        assert_eq!(work.data.as_ref().unwrap()["memory"]["content"], "text");
        let peers = sources(Api::new(&server.url).unwrap(), "w".into())
            .await
            .unwrap();
        refresh_sources(&mut work, "peer", peers);
        assert_eq!(work.data, Some(json!({"peers":[],"revoked":true})));
    }
}
pub(super) fn render(t: &mut Desktop, ws: &str, p: Palette, cx: &mut Cx) -> Div {
    let src = decode(query(&t.path, "source"));
    let name = match query(&t.path, "memory") {
        "" => "memory.md".into(),
        v => decode(v),
    };
    let demo = json!({"names":[{"name":"memory.md"},{"name":"calibration.md"}],"memory":{"content":if name=="memory.md"{"- [Calibration notes](memory://calibration.md)"}else{"Use the northern field for calibration."}}});
    let (id, source, file) = (ws.to_owned(), src.clone(), name.clone());
    let Some(data) = t.load(demo, move |api| load(api, id, source, file), cx) else {
        return if t.work.loading {
            t.pending(p)
        } else {
            retry("Could not load this workspace's memories.", p, cx)
        };
    };
    if !src.is_empty() || !list(&data, "peers").is_empty() {
        let ws = ws.to_owned();
        let active = src.clone();
        watch_list(
            t,
            cx,
            move |api| sources(api, ws),
            move |work, peers| refresh_sources(work, &active, peers),
        );
    }
    if data["revoked"] == true {
        return column()
            .gap(px(12.))
            .child(hint(
                "This teammate’s memory is no longer shared with you.",
                p,
            ))
            .child(link("Your memory", url(ws, "", "memory.md"), p, cx));
    }
    let mut body=column().ml(px(4.)).gap(px(12.)).child(column().gap(px(4.))
        .child(ui::rows::tracked("WORKSPACE MEMORY",10.,1.,p.muted,FontWeight::BOLD))
        .child(code_help(&[("What agents working here have written down for the next one. They read ",false), ("\u{2009}MEMORY.md\u{2009}",true), (" first, which indexes the rest. Every agent in this workspace shares them.",false)],11.,16.5,p)).mb(px(12.)));
    if !list(&data, "peers").is_empty() {
        let peers = list(&data, "peers");
        let mut sources = actions()
            .id("memory-sources")
            .role(Role::TabList)
            .aria_label("Whose memory");
        for (index, peer) in std::iter::once(&Value::Null).chain(peers).enumerate() {
            let peer_id = string(peer, "workspaceId");
            let mine = index == 0;
            if !mine && peer_id.is_empty() {
                continue;
            }
            let name = if mine {
                "Yours"
            } else {
                peer["name"]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .unwrap_or("A member")
            };
            let path = url(ws, peer_id, "memory.md");
            let active = peer_id == src;
            sources = sources.child(
                button(
                    format!("source-{peer_id}"),
                    name.to_owned(),
                    p,
                    cx,
                    move |t, _, _| t.visit(path.clone()),
                )
                .role(Role::Tab)
                .aria_selected(active)
                .on_key_down(ui::rows::tab_arrows(index, peers.len() + 1))
                .px(px(8.))
                .py(px(4.))
                .gap(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if active { p.ink } else { p.line }))
                .when(active, |d| d.bg(rgb(p.ink)))
                .when(!mine, |d| {
                    d.child(ui::rows::avatar(
                        name,
                        p,
                        18.,
                        t.picture(string(peer, "picture")),
                    ))
                })
                .child(
                    text(
                        name.to_owned(),
                        11.,
                        16.,
                        if active { p.stage } else { p.button },
                    )
                    .font_weight(FontWeight::BOLD),
                ),
            );
        }
        body = body.child(sources);
        if !src.is_empty()
            && let Some(peer) = peers.iter().find(|v| v["workspaceId"] == src)
            && let Some(user) = peer["userId"].as_str()
        {
            let (ws, user) = (ws.to_owned(), user.to_owned());
            let name = peer["name"].as_str().unwrap_or("this member");
            let on = peer["included"] == true;
            let label = if on {
                format!("Your agent reads {name}’s memory.")
            } else {
                format!("Your agent leaves {name}’s memory out.")
            };
            body = body.child(ui::forms::Toggle::Switch.render(
                "include-memory",
                &label,
                on,
                p,
                cx.processor(move |t, next: bool, _, cx| {
                    t.save(
                        call!(
                            r::put_workspaces_id_teammate_memories_user_id(
                                &ws,
                                &user,
                                &Default::default()
                            )
                            .json(&json!({"included":next}))
                        ),
                        saved,
                        cx,
                    );
                }),
            ))
        }
    }
    if list(&data, "names").is_empty() {
        return body.child(column().gap(px(4.)).when(!t.work.compact,|d|d.p(px(24.)).rounded(px(4.)).border_1().border_color(rgb(p.line)).bg(if t.dark{rgba(0x27272a80)}else{rgb(0xf9fafb)}).text_center())
            .child(caption("Nothing remembered yet.",p))
            .child(hint("This is how every workspace starts. Agents write here themselves when they learn something worth keeping — there is nothing to set up.",p)));
    }
    let compact = t.work.compact;
    let mut tools = row().min_w_0().gap(px(8.));
    if name != "memory.md" {
        let home = url(ws, &src, "memory.md");
        let back = t
            .history
            .previous()
            .is_some_and(|path| previous_in_source(path, ws, &src));
        tools = tools.child(
            button("memory-back", "Back", p, cx, move |t, _, _| {
                if back {
                    t.back(false)
                } else {
                    t.visit(home.clone())
                }
            })
            .tooltip(ui::tooltip::title("Back"))
            .when(compact, |d| {
                d.p(px(4.)).child(ui::icons::icon(
                    r#"<path stroke-width="2" d="M15 19l-7-7 7-7"/>"#,
                    16.,
                    p.muted,
                ))
            })
            .when(!compact, |d| d.child(caps("← Back", p.muted))),
        );
    }
    let raw = t.work.enabled("Raw", false);
    let color = if raw { p.ink } else { p.muted };
    let title = if name == "memory.md" {
        "MEMORY.md"
    } else {
        &name
    };
    tools = tools
        .child(
            text(title.to_owned(), 12., 16., p.ink)
                .font_family(ui::fonts::system_mono())
                .font_weight(FontWeight::BOLD)
                .min_w_0()
                .flex_1()
                .truncate(),
        )
        .child(
            button("memory-raw", "Raw", p, cx, move |t, _, _| {
                t.work.set("Raw", (!raw).to_string())
            })
            .tooltip(ui::tooltip::title("Raw"))
            .aria_selected(raw)
            .px(px(4.))
            .py(px(2.))
            .when(compact, |d| {
                d.child(ui::icons::icon(
                    r#"<path stroke-width="2" d="M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4"/>"#,
                    16.,
                    color,
                ))
            })
            .when(!compact, |d| {
                d.child(ui::rows::tracked("RAW", 8., 0.4, color, FontWeight::BLACK))
            }),
        );
    if data["failed"] == true {
        return body
            .child(tools)
            .child(retry("Could not load this memory.", p, cx));
    }
    let content = string(&data["memory"], "content");
    let doc = content::Document::parse(content);
    let no_index = name == "memory.md" && data["memory"].is_null();
    let display = if no_index {
        hint("MEMORY.md is not written yet, so nothing indexes these.", p)
    } else if data["memory"].is_null() {
        hint(format!("Nothing saved under {name} yet."), p).text_color(rgb(0xd97706))
    } else if raw {
        text(content.to_string(), 12., 18., p.ink).font_family(ui::fonts::system_mono())
    } else {
        let desktop = cx.weak_entity();
        let ws = ws.to_string();
        let source = src.clone();
        let mut view = content::View::new(
            p,
            Rc::new(move |action, _, cx| {
                if let content::Action::Link(path) = action {
                    if let Some(next) = target(&path) {
                        let _ = desktop.update(cx, |t, cx| {
                            t.visit(url(&ws, &source, &next));
                            cx.notify()
                        });
                    } else if path.starts_with("https://") || path.starts_with("http://") {
                        system::open::url(cx, &path)
                    }
                }
            }),
            cx,
        );
        view.conversation = true;
        view.workspace_document = true;
        inline_image::install(&mut view, cx, vec![]);
        doc.view(&view)
    };
    body = body.when(!no_index, |d| d.child(tools)).child(display);
    if name == "memory.md" {
        let other = unlinked(&data, &doc);
        if !other.is_empty() && !no_index {
            body = body.child(caps("Not linked from MEMORY.md", p.muted));
        }
        body = body.child(actions().children(other.into_iter().map(|next| {
            let path = url(ws, &src, &next);
            link(next, path, p, cx)
        })));
    }
    body
}
#[test]
fn memory_links() {
    assert_eq!(target("MEMORY:/Case.md").as_deref(), Some("case.md"));
    let data =
        json!({"names":[{"name":"z.md"},{"name":"case.md"},{"name":"memory.md"},{"name":"a.md"}]});
    let doc = content::Document::parse("[Case](memory://Case.md) and `[a](memory://a.md)`");
    assert_eq!(unlinked(&data, &doc), ["a.md", "z.md"]);
    assert_eq!(target("memory://Case.md").unwrap(), "case.md");
    assert!(target("memory://..%2Ffile").is_none());
    assert!(target("file:///tmp").is_none());
    assert_eq!(query(&url("w", "shared", "notes.md"), "source"), "shared");
}

#[test]
fn back_stays_in_the_current_workspace_and_source() {
    assert!(previous_in_source(&url("w", "a", "one.md"), "w", "a"));
    assert!(!previous_in_source(&url("w", "b", "one.md"), "w", "a"));
    assert!(!previous_in_source(&url("x", "a", "one.md"), "w", "a"));
    assert!(!previous_in_source(
        "/workspaces/w/settings?tab=skills",
        "w",
        ""
    ));
}

#[tokio::test]
async fn memory_reads_keep_missing_denied_and_empty_distinct() {
    use test_server::{TestServer, reply};
    let server = TestServer::start(|req| {
        assert_eq!(req.method, "GET");
        let (status, body) = match req.target.strip_prefix("/api/v1/workspaces/w/").unwrap() {
            "teammate-memories" => (
                "200 OK",
                r#"{"teammates":[{"workspaceId":"peer","userId":"u"}]}"#,
            ),
            "memories" | "teammate-memories/peer/memories" => {
                ("200 OK", r#"{"memories":[{"name":"memory.md"}]}"#)
            }
            "memories/memory.md" => ("200 OK", r#"{"memory":{"content":"mine"}}"#),
            "teammate-memories/peer/memories/memory.md" => ("403 Forbidden", "{}"),
            "teammate-memories/empty/memories" => ("200 OK", r#"{"memories":[]}"#),
            "teammate-memories/denied/memories" => ("403 Forbidden", "{}"),
            other => panic!("{other}"),
        };
        reply(status, &["content-type: application/json"], body)
    })
    .await;
    let read = |src: &str, name: &str| {
        load(
            Api::new(&server.url).unwrap(),
            "w".into(),
            src.into(),
            name.into(),
        )
    };
    assert_eq!(
        read("", "memory.md").await.unwrap()["memory"]["content"],
        "mine"
    );
    let denied = read("peer", "memory.md").await.unwrap();
    assert_eq!(denied["failed"], true);
    assert_eq!(denied["peers"][0]["userId"], "u");
    let missing = read("", "later.md").await.unwrap();
    assert_eq!(missing["failed"], false);
    assert!(missing["memory"].is_null());
    assert_eq!(
        read("empty", "memory.md").await.unwrap()["names"],
        json!([])
    );
    assert!(read("denied", "memory.md").await.is_err());
    assert_eq!(server.requests().len(), 12);
}
