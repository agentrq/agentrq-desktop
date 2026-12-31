// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V012 · Registrations and account-owned hook modules.
use super::*;
pub(super) fn demo(_: &str) -> Value {
    json!({"allowUserHooks":true,"hooks":[{"id":"h0","name":"Alerts","builtIn":true,"events":[{"name":"alert","description":"An observation is ready"}],"inputs":[{"name":"secret","label":"Signing secret","secret":true,"required":true}]}],"registrations":[{"id":"r0","name":"Night watch","hookId":"h0","hookName":"Alerts","enabled":true,"routes":{"alert":"e0"},"secretsSet":["secret"],"url":"https://example.org/hooks/night","lastDelivery":{"status":"published"}}]})
}
pub(super) async fn load(api: Api, _: &str) -> Result<Value> {
    let (regs, hooks) =
        tokio::try_join!(get_hooks_registrations().send(&api), get_hooks().send(&api))?;
    Ok(
        json!({"registrations":regs.registrations,"hooks":hooks.hooks,"allowUserHooks":hooks.allow_user_hooks}),
    )
}
fn upload(_o: &mut Ops, key: String, cx: &mut Cx) {
    let pick = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Choose a hook".into()),
    });
    cx.spawn(async move |weak, cx| {
        if let Ok(Ok(Some(paths))) = pick.await
            && let Some(path) = paths.into_iter().next()
        {
            let _ = weak.update(cx, |o, cx| {
                o.request(
                    cx,
                    move |api| async move {
                        let bytes = compress(std::fs::File::open(path)?)?;
                        let hook = if key.is_empty() {
                            post_hooks(bytes)
                        } else {
                            put_hooks_id(&key, bytes)
                        };
                        Ok(json!(hook.send(&api).await?))
                    },
                    Ops::saved,
                );
                cx.notify()
            });
        }
    })
    .detach()
}
pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let data = o.data.clone();
    let p = o.p;
    let new = |o: &mut Ops, cx: &mut Cx| o.go("/events/hooks/new".into(), cx);
    let mut page = col()
        .flex_none()
        .child(
            line()
                .items_start()
                .mb(px(24.))
                .child(o.title(
                    "Events",
                    "Outside services call a hook’s URL to turn requests into events.",
                ))
                .child(
                    o.primary(if o.narrow { "+" } else { "+  New registration" }, cx, new)
                        .aria_label("New registration"),
                ),
        )
        .child(
            line()
                .justify_between()
                .child(o.switches(&["Events", "Hooks"], true, cx))
                .child(o.search("hooks", cx)),
        );
    let query = o.val("search", cx).to_lowercase();
    let matches = |v: &Value| {
        format!("{} {}", name(v), s(&v["hookName"]))
            .to_lowercase()
            .contains(&query)
    };
    let regs = list(&data["registrations"]);
    if regs.is_empty() {
        page = page.child(
            col()
                .items_center()
                .py(px(64.))
                .gap(px(12.))
                .child("No registrations yet")
                .child(o.note("Register a hook to get a URL and route requests to events."))
                .child(o.primary("+  New registration", cx, new)),
        )
    } else if !regs.iter().any(matches) {
        page = page.child(o.note(format!("No registration matches “{query}”.")))
    }
    let mut rows = col().mx(px(-8.));
    for (on, label, hint) in [
        (true, "On", ""),
        (false, "Off", "Requests to their URL are refused"),
    ] {
        let mut group: Vec<_> = regs
            .iter()
            .filter(|r| matches(r) && r["enabled"] == on)
            .collect();
        if group.is_empty() {
            continue;
        }
        group.sort_by_key(|r| name(r));
        rows = rows.child(o.group(label, group.len(), hint, cx));
        if o.folded.contains(label) {
            continue;
        }
        for v in group {
            let last = &v["lastDelivery"];
            rows = rows.child(
                o.entry(format!("/events/hooks/{}", id(v)), cx)
                    .child(ui::rows::avatar(s(&v["hookName"]), p, 20., None))
                    .child(
                        grow()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name(v)),
                    )
                    .child(o.note(s(&v["hookName"]).to_owned()))
                    .when(!o.narrow, |r| {
                        r.child(
                            o.note(format!(
                                "{} routes",
                                v["routes"].as_object().map_or(0, |r| r.len())
                            ))
                            .w(px(96.)),
                        )
                        .child(o.note(s(&last["status"]).to_owned()).w(px(100.)))
                        .child(o.note(age(&last["receivedAt"])).w(px(56.)))
                    }),
            )
        }
    }
    if data["allowUserHooks"] == true {
        let own: Vec<_> = list(&data["hooks"])
            .iter()
            .filter(|h| h["builtIn"] == false && matches(h))
            .collect();
        rows = rows.child(
            line()
                .justify_between()
                .child(o.group("Your hooks", own.len(), "WebAssembly modules you added", cx))
                .child(
                    o.action("upload", "", cx, |o, cx| upload(o, String::new(), cx))
                        .aria_label("Upload hook")
                        .mt(px(14.))
                        .mr(px(8.))
                        .size(px(24.))
                        .px_0()
                        .border_1()
                        .border_color(rgb(p.line))
                        .child(icon(
                            r#"<path d="M12 16V3m-5 5 5-5 5 5M3 15v5h18v-5"/>"#,
                            14.,
                            p.ink,
                        )),
                ),
        );
        if !o.folded.contains("Your hooks") {
            if own.is_empty() && query.is_empty() {
                rows = rows.child(
                    o.note("None yet. Upload a .wasm module to register it like a built-in hook.")
                        .mx(px(8.))
                        .mt(px(12.)),
                )
            }
            for h in own {
                let key = id(h);
                rows = rows.child(
                    line()
                        .px(px(8.))
                        .child(grow().child(name(h)))
                        .child(o.note(s(&h["version"]).to_owned()))
                        .child(
                            o.action(format!("upgrade-{key}"), "Upgrade", cx, move |o, cx| {
                                upload(o, key.clone(), cx)
                            }),
                        )
                        .child(o.delete(h, cx)),
                )
            }
        }
    }
    if o.panel == "Delete" {
        page = page.child(o.form(
            "Delete hook",
            o.note(format!("Remove {} from this account?", name(&o.item))),
            "Delete",
            cx,
            |o, cx| save!(o, cx, delete_hooks_id(&id(&o.item)), Ops::saved),
        ))
    }
    page.child(rows)
}

// The client sets Content-Encoding on wasm uploads. Stream from disk so the
// uncompressed module does not need to be held alongside the upload body.
pub(super) fn compress(mut source: impl std::io::Read) -> std::io::Result<Vec<u8>> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::copy(&mut source, &mut out)?;
    out.finish()
}
#[cfg(test)]
mod tests {
    #[test]
    fn compressed_hook() {
        use std::io::Read;
        let wasm = b"\0asm\x01\0\0\0";
        let zipped = super::compress(&wasm[..]).unwrap();
        let mut bytes = vec![];
        flate2::read::GzDecoder::new(&zipped[..])
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(bytes, wasm)
    }
}
