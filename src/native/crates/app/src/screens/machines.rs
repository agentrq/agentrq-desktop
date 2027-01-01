// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V018 · Device enrolment and machine health.
use super::*;
pub(super) fn demo(_: &str) -> Value {
    json!({"machines":[{"id":"m0","name":"Station","hostname":"station","enabled":true,"online":true,"os":"linux","arch":"arm64","version":"0.39.2","sessions":1,"metrics":{"cpuPercent":12.0,"memTotal":17179869184u64,"memAvailable":10737418240u64}}]})
}
pub(super) async fn load(api: Api, _: &str) -> Result<Value> {
    let mut d = json!(get_machines().send(&api).await?);
    if list(&d["machines"]).is_empty() {
        d["enrol"] = json!(post_machines_codes().send(&api).await?)
    }
    Ok(d)
}
fn code(o: &mut Ops, cx: &mut Cx) {
    save!(o, cx, post_machines_codes(), |o, d, _| o.data["enrol"] =
        if o.demo { json!({"code":"demo"}) } else { d })
}
fn platform() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}
fn guide(o: &Ops, cx: &Cx) -> Div {
    let server = o.api.as_ref().map_or("https://example.org", Api::server);
    let code_value = s(&o.data["enrol"]["code"]);
    let selected = if o.tab.is_empty() { platform() } else { &o.tab };
    const SYSTEMS: [&str; 3] = ["Linux", "macOS", "Windows"];
    let weak = cx.weak_entity();
    let tabs = ui::forms::segmented(
        "platform",
        "Platform",
        SYSTEMS.into_iter().map(Into::into).collect(),
        SYSTEMS.iter().position(|os| *os == selected).unwrap_or(0),
        ui::forms::SegmentStyle::Default,
        o.p,
        move |index, _, cx| {
            let _ = weak.update(cx, |o, cx| {
                o.tab = SYSTEMS[index].into();
                cx.notify();
            });
        },
    );
    let dark = o.p.stage == ui::theme::DARK.stage;
    let amber = if dark { 0xffb900 } else { 0xbb4d00 };
    let warning = if o.narrow {
        col().items_start().gap(px(4.))
    } else {
        wrap()
    };
    let warning=warning.px(px(12.)).py(px(8.)).rounded(px(8.)).border_1()
        .border_color(rgb(if dark{0x5a411b}else{0xfee685})).bg(rgb(if dark{0x302618}else{0xfffbeb}))
        .child(text("Enrolling this machine lets this account start agents, open terminals and run commands as the user who starts the daemon.",11.,16.5,amber).min_w_0().max_w_full())
        .child(o.action("docs","What this means",cx,|_,cx|cx.open_url("https://agentrq.com/docs/daemon")).text_color(rgb(amber)).underline().text_size(px(11.)).h(px(18.)).px_0());
    let mut panel=o.card().p(px(20.)).gap(px(16.)).child(line().items_start().gap(px(16.)).child(col().flex_1().gap(px(4.))
        .child(text("Add a machine",14.,20.,o.p.button).font_weight(FontWeight::BOLD))
        .child(o.note("Run these on the machine itself. The code is single-use, expires shortly, and is not shown again.")))
        .child(ui::forms::Action::Secondary.render("done","Done",o.p,o.busy,cx.listener(|o,_,_,cx|{
            o.data["enrol"]=Value::Null;
            cx.notify();
        }))))
    .child(warning).child(tabs);
    let install = if selected == "Windows" {
        "irm https://agentrq.com/install-agentrqd.ps1 | iex"
    } else {
        "curl -fsSL https://agentrq.com/install-agentrqd.sh | sh"
    };
    for (index,(title, cmd)) in [
        ("Install it", install.to_string()),
        (
            "Enrol this machine",
            format!(
                "agentrqd enroll --server {server} --code {code_value} --npm-registry https://registry.npmjs.org --pypi-index https://pypi.org/simple"
            ),
        ),
        ("After a restart", "agentrqd serve".into()),
    ].into_iter().enumerate() {
        let hint = match title {
            "Install it" => "Copy the following code into your terminal to install.",
            "Enrol this machine" => {
                "Behind a private registry? Replace the npm and PyPI addresses with yours before you run it."
            }
            _ => {
                "agentrqd does not start by itself when this computer restarts. Run this to start it again."
            }
        };
        let copy = line().mt(px(4.)).gap(px(12.)).p(px(8.)).rounded(px(6.)).bg(rgb(o.p.hover))
            .child(grow().font_family(ui::fonts::system_mono()).text_size(px(12.)).child(cmd.clone()))
            .child(o.copy(title, cmd, cx));
        let number=line().size(px(20.)).rounded_full().flex_none().justify_center().bg(rgb(o.p.hover))
            .child(text((index+1).to_string(),11.,16.5,o.p.quiet).font_weight(FontWeight::BLACK));
        panel=panel.child(line().items_start().gap(px(12.)).child(number).child(
            col().flex_1().child(text(title,12.,20.,o.p.button).font_weight(FontWeight::BOLD))
            .child(o.note(hint)).child(copy)
        ));
    }
    panel
}
fn version_line(m: &Value, p: Palette, dark: bool) -> Div {
    let version = s(&m["version"]);
    let old = machine_detail::version_at_least(version, [0, 9, 3]) == Some(false);
    let red = if dark { 0xff6467 } else { 0xe7000b };
    let shown = if version.is_empty() { "—" } else { version };
    col()
        .gap(px(2.))
        .child(
            line()
                .overflow_hidden()
                .gap(px(3.))
                .child(text(
                    format!("{}/{} ·", s(&m["os"]), s(&m["arch"])),
                    11.,
                    16.5,
                    p.quiet,
                ))
                .child(
                    text(
                        format!("agentrqd {shown}"),
                        11.,
                        16.5,
                        if old { red } else { p.quiet },
                    )
                    .when(old, |d| d.font_weight(FontWeight::BOLD)),
                ),
        )
        .when(old, |d| {
            d.child(text("Update to 0.9.3+ for forks and more.", 11., 16.5, red))
        })
}
pub(super) fn needs_serve(m: &Value) -> bool {
    m["online"] != true && m["enabled"] != false
}
pub(super) fn uptime(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h {}m", seconds / 3600, seconds / 60 % 60),
        _ => format!("{}d {}h", seconds / 86400, seconds / 3600 % 24),
    }
}
pub(super) fn offline_label(m: &Value) -> String {
    let Ok(then) = chrono::DateTime::parse_from_rfc3339(s(&m["lastSeenAt"])) else {
        return "Offline".into();
    };
    let age = (chrono::Utc::now().timestamp_millis() - then.timestamp_millis() + 500) / 1000;
    if age < 60 {
        "Offline, last seen just now".into()
    } else {
        format!("Offline, last seen {} ago", uptime(age as u64))
    }
}
#[std::prelude::v1::test]
fn offline_guidance() {
    assert!(needs_serve(&json!({"online":false})));
    assert!(!needs_serve(&json!({"enabled":false})));
    assert!(!needs_serve(&json!({"online":true})));
    assert_eq!(offline_label(&Value::Null), "Offline");
    assert_eq!(
        [1, 90, 3660, 90000].map(uptime),
        ["1s", "1m", "1h 1m", "1d 1h"]
    );
}
fn meter(percent: f64) -> usize {
    (percent.clamp(0., 100.) / 10.).round() as usize
}
pub(super) fn bytes(value: &Value) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let Some(mut amount) = value.as_f64().filter(|v| *v >= 0.) else {
        return "—".into();
    };
    if amount == 0. {
        return "0 B".into();
    }
    let mut unit = 0;
    while amount >= 1000. && unit + 1 < UNITS.len() {
        amount /= 1000.;
        unit += 1;
    }
    if amount < 100. {
        format!("{amount:.1} {}", UNITS[unit])
    } else {
        format!("{} {}", amount.round(), UNITS[unit])
    }
}
pub(super) fn metrics(m: &Value, p: Palette) -> Div {
    let cpu = m["cpuPercent"].as_f64().unwrap_or_default();
    let free = m["memAvailable"].as_f64().unwrap_or_default() / 1e9;
    let total = m["memTotal"].as_f64().unwrap_or_default() / 1e9;
    let dark = p.stage == ui::theme::DARK.stage;
    let mut tiles = line().items_stretch();
    for (title, value, percent) in [
        (
            "CPU",
            m["cpuPercent"]
                .as_f64()
                .map_or_else(|| "—".into(), |v| format!("{v:.1}%")),
            cpu,
        ),
        (
            "MEMORY",
            bytes(&m["memAvailable"]),
            if total > 0. {
                100. - free / total * 100.
            } else {
                0.
            },
        ),
    ] {
        let cells = meter(percent);
        let bar = line().gap(px(4.)).mt(px(6.)).children((0..10).map(|i| {
            grow().rounded(px(4.)).h(px(6.)).bg(rgb(if i < cells {
                if dark {
                    0xaec477
                } else if percent > if title == "CPU" { 50. } else { 90. } {
                    0
                } else {
                    p.quiet
                }
            } else if dark {
                p.rail
            } else {
                p.line
            }))
        }));
        tiles = tiles.child(
            col()
                .flex_1()
                .p(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
                .bg(rgb(if dark { 0x1d1d20 } else { 0xfbfcfd }))
                .child(ui::rows::tracked(
                    title,
                    10.,
                    1.,
                    p.muted,
                    FontWeight::BLACK,
                ))
                .child(
                    text(
                        value,
                        16.,
                        24.,
                        if title == "CPU" && percent > 90. {
                            if dark { 0xc10007 } else { 0x9f0712 }
                        } else {
                            p.ink
                        },
                    )
                    .font(ui::theme::tabular(700)),
                )
                .child(bar)
                .when(title == "MEMORY", |d| {
                    d.child(
                        text(
                            format!("free of {}", bytes(&m["memTotal"])),
                            11.,
                            16.5,
                            p.muted,
                        )
                        .mt(px(4.)),
                    )
                }),
        )
    }
    tiles
}
pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let p = o.p;
    let title = col()
        .flex_1()
        .gap(px(2.))
        .child(
            text(
                "Machines",
                if o.narrow { 18. } else { 24. },
                if o.narrow { 22.5 } else { 30. },
                p.button,
            )
            .font_weight(FontWeight::BLACK),
        )
        .child(text(
            "Computers running agentrqd that can host agents for your workspaces.",
            12.,
            16.,
            p.quiet,
        ));
    let mut page = col().flex_none().gap(px(12.)).child(
        line()
            .gap(px(16.))
            .items_start()
            .mb(px(20.))
            .child(title)
            .child(o.primary("+   Add machine", cx, code)),
    );
    if o.data.is_null() {
        return page
            .flex_1()
            .gap_0()
            .child(ui::loading::pending(&o.route, p));
    }
    if o.data["enrol"]["code"].is_string() {
        page = page.child(guide(o, cx).mb(px(12.)))
    }
    let machines = list(&o.data["machines"]);
    if machines.is_empty() && !o.data["enrol"]["code"].is_string() {
        return page.child(
            o.card()
                .items_center()
                .child("No machines yet")
                .child(
                    o.note("A machine is a computer running agentrqd. Enrol one and you can run agents on it, and watch their terminals from here."),
                )
                .child(o.primary("Add your first machine",cx,code)).child(o.action("learn", "What enrolling a machine means", cx, |_, cx| {
                    cx.open_url("https://agentrq.com/docs/daemon")
                })),
        );
    }
    let dark = p.stage == ui::theme::DARK.stage;
    let edge = if dark { p.line } else { 0xf3f4f6 };
    let n = if o.narrow { 1 } else { 2 };
    for chunk in machines.chunks(n) {
        let mut row = line().gap(px(12.)).items_stretch();
        for m in chunk {
            let sessions = count(&m["sessions"]);
            let online = m["online"] == true;
            let title = if name(m).is_empty() {
                s(&m["hostname"]).to_owned()
            } else {
                name(m)
            };
            let status = if online { "Online" } else { "Offline" };
            let target = format!("/machines/{}", id(m));
            // The card changes its outline on hover, leaving the tiles untouched.
            let card = ui::scale::target(col(), format!("{target}-"))
                .role(Role::Button)
                .aria_label(format!("{title}, {status}"))
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .focus_visible(ui::rows::focus_ring)
                .on_click(ui::rows::once(cx.listener(move |o, _, _, cx| {
                    cx.stop_propagation();
                    if !o.busy {
                        o.go(target.clone(), cx)
                    }
                })))
                .items_stretch()
                .justify_start()
                .h_auto()
                .flex_1()
                .gap_0()
                .font_weight(FontWeight::NORMAL)
                .rounded(px(12.))
                .p(px(16.))
                .bg(rgb(p.stage))
                .border_1()
                .border_color(rgb(edge))
                .hover(move |d| d.border_color(rgb(if dark { p.rail } else { p.line })))
                .child(
                    line()
                        .gap(px(12.))
                        .justify_between()
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(4.))
                                .child(
                                    line()
                                        .child(
                                            div()
                                                .id("machine-status")
                                                .tooltip(ui::tooltip::title(status))
                                                .size(px(8.))
                                                .flex_none()
                                                .rounded_full()
                                                .bg(rgb(if online {
                                                    0x00bc7d
                                                } else if dark {
                                                    0x52525c
                                                } else {
                                                    p.rail
                                                })),
                                        )
                                        .child(
                                            text(title, 14., 20., p.ink)
                                                .min_w_0()
                                                .font_weight(FontWeight::BOLD)
                                                .truncate(),
                                        )
                                        .when(m["needsConfirmation"] == true, |d| {
                                            d.child(
                                                ui::rows::tracked(
                                                    "CONFIRM",
                                                    10.,
                                                    1.,
                                                    if dark { 0xff6467 } else { 0xe7000b },
                                                    FontWeight::BLACK,
                                                )
                                                .flex_none(),
                                            )
                                        })
                                        .when(m["enabled"] == false, |d| {
                                            d.child(
                                                ui::rows::tracked(
                                                    "DISABLED",
                                                    10.,
                                                    1.,
                                                    if dark { 0xffb900 } else { 0xe17100 },
                                                    FontWeight::BLACK,
                                                )
                                                .flex_none(),
                                            )
                                        }),
                                )
                                .child(version_line(m, p, dark)),
                        )
                        .child(
                            col()
                                .flex_none()
                                .items_end()
                                .child(
                                    text(sessions.to_string(), 18., 28., p.ink)
                                        .font(ui::theme::tabular(900)),
                                )
                                .child(ui::rows::tracked(
                                    if sessions == 1 { "AGENT" } else { "AGENTS" },
                                    10.,
                                    1.,
                                    p.muted,
                                    FontWeight::BLACK,
                                )),
                        ),
                )
                .child(
                    div()
                        .mt(px(12.))
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(rgb(edge))
                        .child(if needs_serve(m) {
                            wrap()
                                .gap(px(3.))
                                .child(text(
                                    format!("{}. Run", offline_label(m)),
                                    11.,
                                    16.5,
                                    p.quiet,
                                ))
                                .child(
                                    text(
                                        "agentrqd serve",
                                        11.,
                                        16.5,
                                        if dark { 0xd4d4d8 } else { 0x364153 },
                                    )
                                    .font_family(ui::fonts::system_mono()),
                                )
                                .child(text("on it to bring it back.", 11., 16.5, p.quiet))
                        } else if !m["metrics"].is_object() {
                            text("No readings yet", 11., 16.5, p.muted)
                        } else {
                            metrics(&m["metrics"], p)
                        }),
                );
            row = row.child(card)
        }
        if chunk.len() < n {
            row = row.child(grow().px(px(17.)))
        }
        page = page.child(row)
    }
    page
}
#[cfg(test)]
mod tests {
    #[test]
    fn memory_units() {
        use serde_json::json;
        for (value, label) in [
            (json!(null), "—"),
            (json!(-1), "—"),
            (json!(0), "0 B"),
            (json!(4200), "4.2 KB"),
            (json!(100500000000u64), "101 GB"),
            (json!(130700000000u64), "131 GB"),
            (json!(1e18), "1000 PB"),
        ] {
            assert_eq!(super::bytes(&value), label)
        }
    }
    #[test]
    fn usage() {
        assert_eq!(super::meter(-1.), 0);
        assert_eq!(super::meter(12.), 1);
        assert_eq!(super::meter(37.5), 4);
        assert_eq!(super::meter(150.), 10)
    }
}
