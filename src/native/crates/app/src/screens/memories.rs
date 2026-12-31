// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace memory is read-only. Follow only links inside the selected source.
use super::*;
fn target(path: &str) -> Option<String> {
    let name = decode(path.strip_prefix("memory://")?).to_ascii_lowercase();
    (!name.is_empty()
        && !name.contains(['/', '\\', '?', '#'])
        && !matches!(name.as_str(), "." | ".."))
    .then_some(name)
}
fn url(ws: &str, source: &str, name: &str) -> String {
    format!(
        "/workspaces/{ws}/settings?tab=memories&source={}&memory={}",
        encode(source),
        encode(name)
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
        None
    } else if source.is_empty() {
        r::get_workspaces_id_memories_name(&id, &name)
            .send(&api)
            .await?
            .memory
    } else {
        r::get_workspaces_id_teammate_memories_teammate_workspace_id_memories_name(
            &id, &source, &name,
        )
        .send(&api)
        .await?
        .memory
    };
    Ok(json!({"names":names,"memory":doc,"peers":peers}))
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
        return t.pending(p);
    };
    let mut body=column().gap(px(8.)).child(caps("Workspace Memory",p.muted).font_weight(FontWeight::BOLD))
        .child(hint("What agents working here have written down for the next one. They read MEMORY.md first, which indexes the rest. Every agent in this workspace shares them.",p));
    if !list(&data, "peers").is_empty() {
        let mut sources = actions().child(link("This workspace", url(ws, "", "memory.md"), p, cx));
        for peer in list(&data, "peers") {
            let peer_id = string(peer, "workspaceId");
            if !peer_id.is_empty() {
                sources = sources.child(link(
                    string(peer, "name"),
                    url(ws, peer_id, "memory.md"),
                    p,
                    cx,
                ))
            }
        }
        body = body.child(sources)
    }
    if list(&data, "names").is_empty() {
        return body.child(hint("Nothing remembered yet.", p));
    }
    let mut tools = actions();
    if name != "memory.md" {
        let home = url(ws, &src, "memory.md");
        tools = tools.child(chip("‹ Back", false, p, cx, move |t, _, _| {
            if t.history
                .previous()
                .is_some_and(|path| query(path, "tab") == "memories")
            {
                t.back(false)
            } else {
                t.visit(home.clone())
            }
        }));
    }
    let raw = t.work.enabled("Raw", false);
    tools = tools
        .child(caption(
            if name == "memory.md" {
                "MEMORY.md".into()
            } else {
                name.clone()
            },
            p,
        ))
        .child(toggle(t, "Raw", false, p, cx));
    let content = string(&data["memory"], "content");
    let display = if data["memory"].is_null() {
        hint("This memory was not found.", p)
    } else if raw {
        text(content.to_string(), 13., 21., p.ink)
    } else {
        let desktop = cx.weak_entity();
        let ws = ws.to_string();
        let source = src.clone();
        let view = content::View::new(
            p,
            Rc::new(move |action, _, cx| {
                if let content::Action::Link(path) = action {
                    if let Some(next) = target(&path) {
                        let _ = desktop.update(cx, |t, cx| {
                            t.visit(url(&ws, &source, &next));
                            cx.notify()
                        });
                    } else if path.starts_with("https://") || path.starts_with("http://") {
                        cx.open_url(&path)
                    }
                }
            }),
            cx,
        );
        content::Document::parse(content).view(&view)
    };
    let mut links = actions();
    for item in list(&data, "names") {
        let next = string(item, "name");
        if next != name {
            links = links.child(link(next, url(ws, &src, next), p, cx))
        }
    }
    body.child(tools).child(display).child(links)
}
#[test]
fn memory_links() {
    assert_eq!(target("memory://Case.md").unwrap(), "case.md");
    assert!(target("memory://..%2Ffile").is_none());
    assert!(target("file:///tmp").is_none());
    assert_eq!(query(&url("w", "shared", "notes.md"), "source"), "shared");
}
