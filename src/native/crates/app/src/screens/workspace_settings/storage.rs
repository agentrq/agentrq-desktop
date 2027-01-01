// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Device cache, retention, usage and search.
use super::*;

fn format_bytes(bytes: u64) -> String {
    let mut n = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if n < 1024. || unit == "GB" {
            return if n < 10. && unit != "B" {
                format!("{:.1} {unit}", (n * 10.).round() / 10.)
            } else {
                format!("{} {unit}", n.round())
            };
        }
        n /= 1024.;
    }
    unreachable!()
}
pub(super) fn cleared(bytes: usize) -> String {
    if bytes == 0 {
        "There was nothing stored on this device".into()
    } else {
        format!("Local copy cleared, freeing {}", format_bytes(bytes as u64))
    }
}
#[test]
fn storage_units_and_clear_results() {
    for (n, label) in [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1.0 KB"),
        (1280, "1.3 KB"),
        (10752, "11 KB"),
        (1 << 20, "1.0 MB"),
        (1 << 40, "1024 GB"),
    ] {
        assert_eq!(format_bytes(n), label);
    }
    assert_eq!(cleared(0), "There was nothing stored on this device");
    assert_eq!(cleared(1536), "Local copy cleared, freeing 1.5 KB");
}

pub(super) fn storage(t: &mut Desktop, id: &str, dev: &Value, p: Palette, cx: &mut Cx) -> Div {
    let cache = format!("cache:{id}");
    let retention = format!("retention:{id}");
    let choice = dev.get(&cache).unwrap_or(&dev["cache"]).as_str();
    let on = t.work.enabled(
        "cache",
        crate::screens::workspace_device::cache_on(id, choice),
    );
    let days = dev
        .get(&retention)
        .and_then(Value::as_str)
        .or_else(|| dev["retention"].as_str())
        .unwrap_or("0");
    let label = "Keep a copy on this device";
    let mut body=column().p(px(24.)).gap(px(16.)).border_1().border_dashed().border_color(rgb(p.rail)).rounded(px(4.))
        .bg(rgb(if t.dark{0x1d1d20}else{0xfdfdfe}))
        .child(row().items_start().gap(px(16.))
            .child(column().flex_1().min_w_0().gap(px(6.))
                .child(actions().gap(px(8.)).child(text(label,14.,20.,p.ink).font_weight(FontWeight::BOLD).whitespace_normal())
                .child(ui::rows::tracked("THIS DEVICE ONLY",9.,0.45,p.muted,FontWeight::BLACK).py(px(2.)).px(px(6.)).border_1().border_color(rgb(p.rail)).rounded(px(3.))))
                .child(text("Tasks you open are kept locally so lists appear instantly and you can search their titles and descriptions without a connection.",11.,18.,p.button).font_weight(FontWeight::MEDIUM).whitespace_normal())
                .child(hint("This choice is not shared with your other devices, and the server is always what an open task shows.",p)))
            .child(button("cache",label,p,cx,move|t,_,_|{
                t.work.set("cache",(!on).to_string());
                t.dispatch(Command::Device(json!({(cache.clone()):(!on).to_string()})));
                t.work.refresh()
            }).mt(px(4.)).role(gpui::Role::Switch).aria_toggled(if on{gpui::Toggled::True}else{gpui::Toggled::False}).child(ui::forms::switch_track(on,p).flex_none())));
    if on {
        let choices = ["Until I clear it", "7 days", "30 days", "90 days"];
        let current = t.work.or("retention", days);
        let selected = ["0", "7", "30", "90"]
            .iter()
            .position(|v| *v == current)
            .unwrap_or(0);
        let change = cx.processor(move |t: &mut Desktop, i: usize, _, cx| {
            let days = ["0", "7", "30", "90"][i];
            t.work.set("retention", days);
            t.dispatch(Command::Device(json!({(retention.clone()):days})));
            t.work.refresh();
            cx.notify()
        });
        body=body.child(column().gap(px(8.)).border_t_1().border_color(rgb(p.line)).pt(px(12.))
            .child(caption("Keep tasks for",p))
            .child(ui::forms::segmented("retention","Keep tasks for",choices.into_iter().map(ui::forms::Segment::from).collect(),selected,ui::forms::SegmentStyle::Default,p,change))
            .child(hint("Counted from the last time you opened a task, not from when it was written — so anything you keep coming back to stays.",p)));
    }
    let ws = id.to_owned();
    let clearing = t.work.enabled("clearing", false);
    body = body.child(
        actions()
            .pt(px(12.))
            .border_t_1()
            .border_color(rgb(p.line))
            .justify_between()
            .child(
                row()
                    .flex_wrap()
                    .gap(px(3.))
                    .child(hint("This device is storing", p))
                    .child(
                        hint(format_bytes(dev["bytes"].as_u64().unwrap_or(0)), p)
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.ink)),
                    )
                    .child(hint("across all workspaces.", p)),
            )
            .child(Action::Secondary.render(
                "clear",
                if clearing {
                    "Clearing"
                } else {
                    "Clear this workspace"
                },
                p,
                clearing,
                cx.listener(move |t, _, _, cx| {
                    device_save(
                        t,
                        "clearing",
                        json!({"clearWorkspace":ws}),
                        cx,
                        |t, bytes| {
                            t.work.refresh();
                            t.toast = Some(cleared(bytes));
                        },
                    );
                    cx.notify()
                }),
            )),
    );
    if !on
        || !list(dev, "tasks")
            .iter()
            .any(|task| task["workspaceId"] == id)
    {
        return body;
    }
    body = body.child(field_row(t, "Search cached tasks", "", 1, p, cx));
    let filter = t.work.value("Search cached tasks", cx).to_lowercase();
    let mut found = false;
    for task in list(dev, "tasks")
        .iter()
        .filter(|task| task["workspaceId"] == id)
    {
        let title = string(task, "title");
        let text = string(task, "body");
        if !format!("{title} {text}").to_lowercase().contains(&filter) {
            continue;
        }
        found = true;
        body = body.child(
            column()
                .child(link(
                    title,
                    format!("/workspaces/{id}/tasks/{}", string(task, "id")),
                    p,
                    cx,
                ))
                .child(hint(text.to_owned(), p)),
        )
    }
    if found {
        body
    } else {
        body.child(hint("No cached tasks found.", p))
    }
}
