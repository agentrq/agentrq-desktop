// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V012 · Registrations and account-owned hook modules.
use super::*;
fn svg_bytes(uri: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let encoded = uri.strip_prefix("data:image/svg+xml;base64,")?;
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
}
/// The amber mark of a registration that reaches a trigger in YOLO mode.
pub(super) fn risky(id: impl Into<ElementId>, tip: &'static str, p: Palette) -> Stateful<Div> {
    let amber = if p.stage == ui::theme::DARK.stage {
        0xffb900
    } else {
        0xbb4d00
    };
    line()
        .id(id)
        .flex_none()
        .role(Role::Image)
        .aria_label("Runs all commands")
        .tooltip(ui::tooltip::title(tip))
        .child(icon(
            r#"<path stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"/>"#,
            14.,
            amber,
        ))
}
pub(super) fn tile(hook: &Value, label: &str, small: bool, p: Palette) -> Div {
    let size = if small { 16. } else { 32. };
    let tile = line()
        .size(px(size))
        .flex_none()
        .justify_center()
        .rounded(px(size / 4.))
        .border_1()
        .border_color(rgb(p.line))
        .overflow_hidden();
    if let Some(bytes) = svg_bytes(s(&hook["icon"])) {
        tile.bg(rgb(0xffffff)).child(
            svg()
                .data(&bytes)
                .size(px(if small { 12. } else { 18. }))
                .text_color(rgb(0x27272a)),
        )
    } else {
        tile.bg(rgb(p.hover)).child(
            text(
                label
                    .chars()
                    .take(if small { 1 } else { 2 })
                    .collect::<String>()
                    .to_uppercase(),
                if small { 8. } else { 10. },
                14.,
                p.quiet,
            )
            .font_weight(FontWeight::BLACK),
        )
    }
}
pub(super) fn demo(_: &str) -> Value {
    json!({"allowUserHooks":true,"hooks":[{"id":"h0","name":"Alerts","builtIn":true,"events":[{"name":"alert","description":"An observation is ready"}],"inputs":[{"name":"secret","label":"Signing secret","secret":true,"required":true}]}],"registrations":[{"id":"r0","name":"Night watch","hookId":"h0","hookName":"Alerts","enabled":true,"routes":{"alert":"e0"},"secretsSet":["secret"],"allowAllCommandsEvents":["alert"],"url":"https://example.org/hooks/night","lastDelivery":{"status":"published"}}]})
}
pub(super) async fn load(api: Api, _: &str) -> Result<Value> {
    let (regs, hooks) =
        tokio::try_join!(get_hooks_registrations().send(&api), get_hooks().send(&api))?;
    Ok(
        json!({"registrations":regs.registrations,"hooks":hooks.hooks,"allowUserHooks":hooks.allow_user_hooks}),
    )
}
fn module_path(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("wasm"))
}
fn uploaded(hook: &Value, upgrade: bool) -> String {
    let name = name(hook);
    let version = s(&hook["version"]);
    if upgrade {
        format!("Upgraded {name} to {version}.")
    } else {
        format!("Added {name} {version}.")
    }
}
#[std::prelude::v1::test]
fn module_files_and_success_messages() {
    for (file, ok) in [
        ("one.wasm", true),
        ("two.WASM", true),
        ("three.wasm.gz", false),
        ("four", false),
    ] {
        assert_eq!(module_path(file.as_ref()), ok);
    }
    let h = json!({"name":"basic","version":"2"});
    assert_eq!(uploaded(&h, false), "Added basic 2.");
    assert_eq!(uploaded(&h, true), "Upgraded basic to 2.");
}
fn upload(_o: &mut Ops, key: String, cx: &mut Cx) {
    let pick = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Choose a .wasm hook".into()),
    });
    cx.spawn(async move |weak, cx| {
        let paths = match crate::screens::account_files::picked(pick.await) {
            Ok(paths) => paths,
            Err(message) => {
                let _ = weak.update(cx, |o, cx| {
                    o.error = message;
                    cx.notify();
                });
                return;
            }
        };
        if let Some(path) = paths.and_then(|mut paths| paths.pop()) {
            let _ = weak.update(cx, |o, cx| {
                if !module_path(&path) {
                    o.error = "Choose a .wasm file.".into();
                    cx.notify();
                    return;
                }
                if o.busy {
                    return;
                }
                let upgrade = !key.is_empty();
                o.execute(
                    true,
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
                    move |o, d, cx| {
                        o.notice(uploaded(&d, upgrade), cx);
                        o.saved(d, cx)
                    },
                );
                o.uploading = o.busy && !o.demo;
                cx.notify()
            });
        }
    })
    .detach()
}
fn outcome(status: &str, muted: u32) -> (String, u32) {
    let color = match status {
        "published" => 0x00bc7d,
        "failed" => 0xfb2c36,
        "rejected" => 0xfe9a00,
        _ => muted,
    };
    let mut chars = status.chars();
    let mut label = chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().collect());
    label.push_str(chars.as_str());
    (label, color)
}

#[std::prelude::v1::test]
fn request_outcomes_distinguish_failure_from_rejection() {
    for (status, label, color) in [
        ("published", "Published", 0x00bc7d),
        ("failed", "Failed", 0xfb2c36),
        ("rejected", "Rejected", 0xfe9a00),
        ("waiting", "Waiting", 42),
        ("", "", 42),
    ] {
        assert_eq!(outcome(status, 42), (label.to_owned(), color));
    }
}

pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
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
                    "Outside services call a hook's URL; the hook turns the request into events.",
                ))
                .child(
                    o.primary(if o.narrow { "+" } else { "+  New registration" }, cx, new)
                        .aria_label("New registration")
                        .tooltip(ui::tooltip::title("New registration (C)")),
                ),
        )
        .child(
            line()
                .justify_between()
                .child(o.switches(&["Events", "Hooks"], true, cx))
                .child(o.search("hooks", cx)),
        );
    if o.data.is_null() {
        return page
            .flex_1()
            .gap_0()
            .child(ui::loading::pending(&o.route, p));
    }
    let query = o.val("search", cx).to_lowercase();
    let matches = |v: &Value| {
        format!("{} {}", name(v), s(&v["hookName"]))
            .to_lowercase()
            .contains(&query)
    };
    let data = &o.data;
    let regs = list(&data["registrations"]);
    if regs.is_empty() {
        page = page.child(
            col().id("empty-actions")
                .items_center()
                .py(px(48.))
                .gap(px(4.))
                .child(text("No hooks registered",14.,20.,p.button).font_weight(FontWeight::SEMIBOLD))
                .child(o.note("A registration gives a hook a URL of its own. Point GitHub, your CI or any service at it, and each request it sends fires the events you route it to.").max_w(px(448.)).text_center().line_height(px(20.)))
                .child(o.primary("+  New registration", cx, new).mt(px(16.))),
        )
    } else if !regs.iter().any(matches) {
        page = page.child(o.note(format!("No registration matches “{query}”.")))
    }
    let mut rows = col().mx(px(-8.));
    if !o.narrow && !regs.is_empty() {
        rows = rows.child(
            line()
                .mt(px(16.))
                .gap(px(12.))
                .px(px(8.))
                .h(px(24.))
                .text_size(px(11.))
                .text_color(rgb(p.muted))
                .child(grow().pl(px(26.)).child("Name"))
                .child(div().w(px(128.)).child("Hook"))
                .child(div().w(px(64.)).text_right().child("Routes"))
                .child(div().w(px(144.)).pl(px(12.)).child("Last request")),
        );
    }
    let mut links = std::mem::take(&mut o.links);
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
        group.sort_by_key(|r| s(&r["name"]));
        rows = rows.child(o.group(label, group.len(), hint, cx));
        if o.folded.contains(label) {
            continue;
        }
        for v in group {
            let path = format!("/events/hooks/{}", id(v));

            let last = &v["lastDelivery"];
            let hook = list(&data["hooks"])
                .iter()
                .find(|h| h["id"] == v["hookId"])
                .unwrap_or(&Value::Null);
            rows = rows.child(
                o.entry(&mut links, path, v, cx)
                    .child(tile(hook, s(&v["hookName"]), true, p))
                    .child(
                        grow()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if on {
                                p.ink
                            } else if p.stage == ui::theme::DARK.stage {
                                p.muted
                            } else {
                                p.quiet
                            }))
                            .child(name(v)),
                    )
                    // Kept when empty, so a mark arriving moves nothing.
                    .child(line().w(px(14.)).flex_none().justify_center().when(
                        !list(&v["allowAllCommandsEvents"]).is_empty(),
                        |d| {
                            d.child(risky(
                                format!("risky-{}", id(v)),
                                "Routes to an event with a trigger that runs every command",
                                p,
                            ))
                        },
                    ))
                    .when(!o.narrow, |r| {
                        r.child(
                            o.note(s(&v["hookName"]).to_owned())
                                .font_family(ui::fonts::system_mono())
                                .w(px(128.))
                                .truncate(),
                        )
                    })
                    .child(
                        line()
                            .justify_end()
                            .gap(px(3.))
                            .w(px(if o.narrow { 32. } else { 64. }))
                            .child(
                                o.note(v["routes"].as_object().map_or(0, |r| r.len()).to_string()),
                            )
                            .when(o.narrow, |d| {
                                d.child(icon(events::EVENT_MARK, 14., p.muted))
                            }),
                    )
                    .child(
                        line()
                            .w(px(if o.narrow { 96. } else { 144. }))
                            .gap(px(6.))
                            .when(!o.narrow, |r| r.pl(px(12.)))
                            .when(o.narrow, |r| r.justify_end())
                            .when(last.is_null(), |r| {
                                r.child(text("No request yet", 11., 16., p.muted))
                            })
                            .when(!last.is_null(), |r| {
                                let (label, color) = outcome(s(&last["status"]), p.muted);
                                r.child(div().size(px(6.)).rounded_full().bg(rgb(color)))
                                    .when(!o.narrow, |r| r.child(o.note(label).truncate()))
                                    .when(o.narrow, |r| r.justify_between())
                                    .child(text(age(&last["receivedAt"]), 11., 16., p.muted))
                            }),
                    ),
            )
        }
    }
    o.links = links;
    if data["allowUserHooks"] == true {
        let mut own: Vec<_> = list(&data["hooks"])
            .iter()
            .filter(|h| h["builtIn"] == false && matches(h))
            .collect();
        own.sort_by_key(|h| name(h).to_lowercase());
        rows = rows.child(
            line()
                .justify_between()
                .child(o.group("Your hooks", own.len(), "WebAssembly modules you added", cx))
                .when(o.uploading,|r|r.child(o.note("Uploading…").id("upload-state").role(Role::Status)))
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
                            r#"<g stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M3 16.5v2.25A2.25 2.25 0 005.25 21h13.5A2.25 2.25 0 0021 18.75V16.5m-13.5-9L12 3m0 0l4.5 4.5M12 3v13.5" /></g>"#,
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
        page = page.child(o.confirm(
            "Delete hook",
            format!(
                "Delete the hook {}? This is refused while a registration uses it.",
                name(&o.item)
            ),
            "Delete",
            cx,
            |o, cx| {
                save!(o, cx, delete_hooks_id(&id(&o.item)), |o, d, cx| {
                    o.notice(format!("Deleted {}.", name(&o.item)), cx);
                    o.saved(d, cx)
                })
            },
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
    fn manifest_icons() {
        assert_eq!(
            super::svg_bytes("data:image/svg+xml;base64,PHN2Zy8+").unwrap(),
            b"<svg/>"
        );
        assert!(super::svg_bytes("data:image/svg+xml;base64,?").is_none());
        assert!(super::svg_bytes("https://example.org").is_none());
    }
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
