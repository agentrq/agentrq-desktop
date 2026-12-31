// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Compile an assembled A2UI surface on a worker. Recompile with the host's
//! updated model after Edit. State changes are explicit, including retries.
use crate::{Action, Document, View};
use gpui::{prelude::*, *};
use serde_json::{Value as V, json};
use std::collections::HashMap;
use ui::editor::{Editor, EditorEvent, Mode};
pub(crate) type Editors = HashMap<(String, String), (Entity<Editor>, Subscription)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Interaction {
    Edit {
        component: String,
        path: String,
        value: V,
    },
    Submit {
        surface: String,
        component: String,
        name: String,
        context: V,
        message: String,
        model: V,
    },
}
#[derive(Default, Clone, Debug, PartialEq)]
pub enum Status {
    #[default]
    Ready,
    Pending(String),
    Answered(String),
    ReadOnly,
}
pub struct Surface {
    pub id: String,
    pub components: Vec<V>,
    pub model: V,
    pub status: Status,
}
pub struct Card {
    model: V,
    nodes: Vec<Node>,
    status: Status,
}
struct Node {
    id: String,
    props: V,
    children: Vec<usize>,
    document: Option<Document>,
    error: Option<String>,
    path: String,
}
fn string(v: &V) -> String {
    match v {
        V::String(s) => s.clone(),
        V::Null => String::new(),
        _ => v.to_string(),
    }
}
fn array(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn path(s: &str, scope: &str) -> String {
    if s.starts_with('/') || s.is_empty() {
        s.into()
    } else {
        format!("{scope}/{s}")
    }
}
fn truth(v: &V) -> bool {
    match v {
        V::Object(m) if m.contains_key("valid") => truth(&v["valid"]),
        V::Null | V::Bool(false) => false,
        V::String(s) => !s.is_empty(),
        V::Number(n) => n.as_f64() != Some(0.),
        _ => true,
    }
}
fn resolve(v: &V, model: &V, scope: &str) -> V {
    if let Some(s) = v["@path"].as_str() {
        return model.pointer(&path(s, scope)).cloned().unwrap_or_default();
    }
    if let Some(name) = v["@call"].as_str() {
        let a = resolve(&v["args"], model, scope);
        let val = &a["value"];
        let s = string(val);
        let within = |n: f64| {
            n.is_finite()
                && n >= a["min"].as_f64().unwrap_or(f64::NEG_INFINITY)
                && n <= a["max"].as_f64().unwrap_or(f64::INFINITY)
        };
        let values = array(&a["values"]);
        return V::Bool(match name {
            "required" => match val {
                V::Null => false,
                V::String(s) => !s.is_empty(),
                V::Array(a) => !a.is_empty(),
                V::Object(o) => !o.is_empty(),
                _ => true,
            },
            "length" => within(s.chars().count() as f64),
            "numeric" => s.parse().is_ok_and(within),
            "email" | "regex" => {
                let pattern = if name == "email" {
                    Some(r"^[^\s@]+@[^\s@]+\.[^\s@]+$")
                } else {
                    a["pattern"].as_str()
                };
                pattern.is_some_and(|p| {
                    p.chars().count() <= 256
                        && s.chars().count() <= 4096
                        && regex::RegexBuilder::new(p)
                            .size_limit(1 << 20)
                            .build()
                            .is_ok_and(|r| r.is_match(&s))
                })
            }
            "and" => !values.is_empty() && values.iter().all(truth),
            "or" => values.iter().any(truth),
            "not" => !truth(val),
            "@index" => {
                return json!(
                    scope
                        .rsplit('/')
                        .next()
                        .and_then(|s| s.parse::<usize>().ok())
                );
            }
            "formatString" => {
                let mut text = string(&a["value"]);
                for part in text.clone().split("${").skip(1) {
                    if let Some((key, _)) = part.split_once('}') {
                        if let Some(value) = model.pointer(&path(key, scope)) {
                            text = text.replace(&format!("${{{key}}}"), &string(value))
                        }
                    }
                }
                return V::String(text);
            }
            "formatNumber" | "formatCurrency" => {
                let digits = a["decimals"].as_u64().unwrap_or(2).min(12) as usize;
                return V::String(format!(
                    "{}{:.*}",
                    string(&a["currency"]),
                    digits,
                    val.as_f64().unwrap_or_default()
                ));
            }
            "pluralize" => {
                return a[if val.as_f64() == Some(1.) {
                    "one"
                } else {
                    "other"
                }]
                .clone();
            }
            _ => false,
        });
    }
    match v {
        V::Array(arr) => V::Array(arr.iter().map(|v| resolve(v, model, scope)).collect()),
        V::Object(m) => V::Object(
            m.iter()
                .map(|(k, v)| (k.clone(), resolve(v, model, scope)))
                .collect(),
        ),
        _ => v.clone(),
    }
}
impl Surface {
    pub fn compile(&self) -> Card {
        let map = self
            .components
            .iter()
            .take(200)
            .filter_map(|v| Some((v["id"].as_str()?, v)))
            .collect();
        let mut card = Card {
            model: self.model.clone(),
            nodes: vec![],
            status: self.status.clone(),
        };
        card.add("root", "", 0, &map, &self.model);
        for node in &mut card.nodes {
            if node.props["component"] == "Button" && node.props["action"]["event"].is_object() {
                node.props["action"]["event"]["surface"] = json!(self.id);
            }
        }
        card
    }
}
impl Card {
    fn add(
        &mut self,
        id: &str,
        scope: &str,
        depth: usize,
        map: &HashMap<&str, &V>,
        model: &V,
    ) -> Option<usize> {
        if depth >= 16 || self.nodes.len() >= 200 {
            return None;
        }
        let src = map.get(id).copied().unwrap_or(&V::Null);
        let mut c = resolve(src, model, scope);
        if src["action"]["functionCall"]["@call"] == "openUrl" {
            c["url"] = resolve(&src["action"]["functionCall"]["args"]["url"], model, scope)
        }
        let error = array(&c["@checks"])
            .iter()
            .find(|r| !truth(&r["condition"]))
            .map(|r| r["message"].as_str().unwrap_or("Invalid value").to_owned());
        let index = self.nodes.len();
        let document = (c["component"] == "Text").then(|| Document::parse(&string(&c["text"])));
        let binding = src["value"]["@path"]
            .as_str()
            .map(|s| path(s, scope))
            .unwrap_or_default();
        self.nodes.push(Node {
            id: id.into(),
            props: V::Null,
            children: vec![],
            document,
            error,
            path: binding,
        });
        let mut push = |key: &V, scope: &str| {
            if let Some(name) = key.as_str()
                && let Some(child) = self.add(name, scope, depth + 1, map, model)
            {
                self.nodes[index].children.push(child)
            }
        };
        let children = &c["children"];
        for key in array(children) {
            push(key, scope)
        }
        if let Some(s) = children["path"].as_str() {
            let base = path(s, scope);
            if let Some(V::Array(rows)) = model.pointer(&base) {
                for i in 0..rows.len().min(200) {
                    push(&children["componentId"], &format!("{base}/{i}"))
                }
            }
        }
        for key in ["child", "trigger", "content"] {
            push(&c[key], scope)
        }
        for tab in array(&c["tabs"]) {
            push(&tab["child"], scope)
        }
        self.nodes[index].props = c;
        Some(index)
    }
    fn action(&self, i: usize, model: &V) -> Option<Action> {
        let node = &self.nodes[i];
        let c = &node.props;
        if node.error.is_some() {
            return None;
        }
        if let Some(url) = c["url"].as_str() {
            return crate::markdown::target(url).map(Action::Link);
        }
        if self.status != Status::Ready {
            return None;
        }
        let e = &c["action"]["event"];
        let name = e["name"].as_str()?.to_owned();
        let mut message = string(&e["userMessage"]).trim().to_owned();
        let mut picks = vec![];
        for n in &self.nodes {
            let p = &n.props;
            if p["component"] == "ChoicePicker" {
                let labels = array(&p["options"])
                    .iter()
                    .filter(|o| array(&p["value"]).contains(&o["value"]))
                    .map(|o| string(&o["label"]))
                    .collect::<Vec<_>>();
                if !labels.is_empty() {
                    let label = string(&p["label"]);
                    let label = label.trim();
                    picks.push(format!(
                        "- {}{}",
                        if label.is_empty() {
                            String::new()
                        } else {
                            format!("{label}: ")
                        },
                        labels.join(", ")
                    ))
                }
            }
        }
        if !picks.is_empty() {
            if message.is_empty() {
                message = node
                    .children
                    .first()
                    .map(|&k| string(&self.nodes[k].props["text"]))
                    .unwrap_or(name.clone())
            }
            message.push_str("\n\n");
            message.push_str(&picks.join("\n"))
        }
        Some(Action::Card(Interaction::Submit {
            surface: string(&e["surface"]),
            component: node.id.clone(),
            name,
            context: e.get("context").cloned().unwrap_or(json!({})),
            message,
            model: model.clone(),
        }))
    }
}
fn edit(n: &Node, value: V) -> Action {
    Action::Card(Interaction::Edit {
        component: n.id.clone(),
        path: n.path.clone(),
        value,
    })
}
fn toggle(value: &V, item: &V, multi: bool) -> V {
    let mut items = if multi { array(value).to_vec() } else { vec![] };
    if items.contains(item) {
        items.retain(|x| x != item)
    } else {
        items.push(item.clone())
    }
    V::Array(items)
}
fn fraction(value: &V, max: &V) -> f32 {
    (value.as_f64().unwrap_or(0.) / max.as_f64().filter(|m| *m > 0.).unwrap_or(100.)).clamp(0., 1.)
        as f32
}

impl Card {
    pub fn view(&self, v: &View, w: &mut Window, cx: &mut App) -> Div {
        let mut editors = v.editors.borrow_mut();
        for n in &self.nodes {
            let c = &n.props;
            if !matches!(c["component"].as_str(), Some("TextField" | "DateTimeInput"))
                || matches!(
                    c["variant"].as_str(),
                    Some("obscured" | "number" | "longText")
                )
            {
                continue;
            }
            let key = (n.id.clone(), n.path.clone());
            let (editor, _) = editors.entry(key.clone()).or_insert_with(|| {
                let editor =
                    cx.new(|cx| Editor::new(Mode::Field, string(&c["label"]), v.palette, cx));
                let send = v.send.clone();
                let sub = w.subscribe(&editor, cx, move |e, event, w, cx| {
                    if matches!(event, EditorEvent::Changed) {
                        let value = json!(e.read(cx).value());
                        send(
                            Action::Card(Interaction::Edit {
                                component: key.0.clone(),
                                path: key.1.clone(),
                                value,
                            }),
                            w,
                            cx,
                        )
                    }
                });
                (editor, sub)
            });
            let value = string(&c["value"]);
            editor.update(cx, |e, cx| {
                e.disabled = self.status != Status::Ready;
                e.palette = v.palette;
                if e.value() != value {
                    e.set_value(&value, cx)
                }
            });
        }
        drop(editors);
        div()
            .text_size(px(14.))
            .text_color(rgb(v.palette.ink))
            .line_height(px(21.))
            .child(self.draw(0, v))
    }
    fn draw(&self, i: usize, v: &View) -> AnyElement {
        let n = &self.nodes[i];
        let c = &n.props;
        let p = v.palette;
        let send = v.send.clone();
        let name = c["component"].as_str().unwrap_or(&n.id);
        let label = string(&c["label"]);
        let val = &c["value"];
        let active = self.status == Status::Ready;
        let child = |idx: usize| n.children.get(idx).map(|&j| self.draw(j, v));
        let mut d = div()
            .min_w_0()
            .when(c["weight"].as_f64().unwrap_or(0.) > 0., |d| d.flex_1());
        let selected = v.tabs.borrow().get(&i).copied().unwrap_or_default();
        let button = |key: String, label: String, action: Action| {
            let dispatch = v.send.clone();
            v.button(SharedString::from(key), label, move |w, cx| {
                if active {
                    dispatch(action.clone(), w, cx)
                }
            })
            .when(!active, |b| b.opacity(0.6))
        };
        match name {
            "Text" => {
                if let Some(doc) = &n.document {
                    d = d.child(div().id(("text", i)).child(doc.view(v)))
                }
            }
            "Column" | "Row" | "List" => {
                let row = name == "Row" || c["direction"] == "horizontal";
                let mut ids = n.children.clone();
                let decision = name == "Row"
                    && c["justify"].is_null()
                    && ids
                        .iter()
                        .all(|&j| self.nodes[j].props["component"] == "Button");
                if decision {
                    ids.sort_by_key(|&j| self.nodes[j].props["variant"] == "primary");
                    d = d.justify_end()
                }
                d = d
                    .flex()
                    .gap(px(if decision { 8. } else { 12. }))
                    .when(!row, |d| d.flex_col())
                    .when(row, |d| d.flex_wrap());
                d = match c["align"].as_str() {
                    Some("center") => d.items_center(),
                    Some("start") => d.items_start(),
                    Some("end") => d.items_end(),
                    _ => d,
                };
                d = match c["justify"].as_str() {
                    Some("center") => d.justify_center(),
                    Some("end") => d.justify_end(),
                    Some("spaceBetween") => d.justify_between(),
                    Some("spaceAround") => d.justify_around(),
                    _ => d,
                };
                d = d.children(ids.into_iter().map(|j| self.draw(j, v)))
            }
            "Card" => {
                d = d
                    .rounded(px(12.))
                    .p(px(16.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .children(child(0))
            }
            "Divider" => {
                d = if c["axis"] == "vertical" {
                    d.w(px(1.)).bg(rgb(p.line))
                } else {
                    d.h(px(1.)).bg(rgb(p.line))
                }
            }
            "Tabs" | "Modal" => {
                let mut head = div().flex().gap(px(6.));
                if name == "Modal" {
                    let tabs = v.tabs.clone();
                    head = head.child(
                        ui::rows::button(("modal", i), "Toggle details", p, move |_, w, cx| {
                            tabs.borrow_mut().insert(i, usize::from(selected == 0));
                            w.refresh();
                            cx.stop_propagation()
                        })
                        .children(child(0)),
                    );
                    d = d.child(head).when(selected > 0, |d| {
                        d.child(
                            div()
                                .bg(rgb(p.stage))
                                .border_1()
                                .border_color(rgb(p.line))
                                .p(px(14.))
                                .children(child(1)),
                        )
                    })
                } else {
                    for (k, t) in array(&c["tabs"]).iter().enumerate() {
                        let tabs = v.tabs.clone();
                        head = head.child(
                            v.button(
                                SharedString::from(format!("tab-{i}-{k}")),
                                string(&t["title"]),
                                move |w, _| {
                                    tabs.borrow_mut().insert(i, k);
                                    w.refresh()
                                },
                            )
                            .when(k == selected, |b| b.bg(rgb(p.hover))),
                        )
                    }
                    d = d.child(head).children(child(selected))
                }
            }
            "Button" => {
                let chosen = matches!(&self.status,Status::Answered(s) if Some(s.as_str())==c["action"]["event"]["name"].as_str());
                let pending = matches!(&self.status,Status::Pending(id) if id==&n.id);
                let action = self.action(i, &self.model);
                let enabled = action.is_some();
                let body = d
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .when(chosen || c["variant"] == "primary", |b| {
                        b.bg(rgb(p.ink)).text_color(rgb(p.stage))
                    })
                    .when(chosen, |b| b.child("✓ "))
                    .when(pending, |b| b.child("… "))
                    .children(child(0));
                d = div().child(
                    ui::rows::button(("action", i), n.id.clone(), p, move |_, w, cx| {
                        if let Some(a) = &action {
                            send(a.clone(), w, cx)
                        }
                        cx.stop_propagation()
                    })
                    .when(!enabled && !chosen, |b| b.opacity(0.55))
                    .child(body),
                )
            }
            "CheckBox" => {
                d = d.child(button(
                    format!("check-{i}"),
                    format!("{} {label}", if truth(val) { "☑" } else { "☐" }),
                    edit(n, json!(!truth(val))),
                ))
            }
            "ChoicePicker" => {
                d = d.child(label);
                let mut group = div()
                    .flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .when(c["displayStyle"] != "chips", |d| d.flex_col());
                for (k, opt) in array(&c["options"]).iter().enumerate() {
                    let checked = array(val).contains(&opt["value"]);
                    group = group.child(
                        button(
                            format!("pick-{i}-{k}"),
                            format!(
                                "{}{}",
                                if checked { "✓ " } else { "" },
                                string(&opt["label"])
                            ),
                            edit(
                                n,
                                toggle(val, &opt["value"], c["variant"] == "multipleSelection"),
                            ),
                        )
                        .when(checked, |b| b.bg(rgb(p.hover))),
                    )
                }
                d = d.child(group)
            }
            "Slider" => {
                let min = c["min"].as_f64().unwrap_or(0.);
                let max = c["max"].as_f64().unwrap_or(100.).max(min);
                let x = val.as_f64().unwrap_or(min).clamp(min, max);
                let step = (max - min) / c["steps"].as_f64().unwrap_or(100.).max(1.);
                d = d.child(format!("{label}  {x}")).child(
                    div()
                        .flex()
                        .items_center()
                        .child(button(
                            format!("minus-{i}"),
                            "−".into(),
                            edit(n, json!((x - step).max(min))),
                        ))
                        .child(track(fraction(&json!(x - min), &json!(max - min)), p))
                        .child(button(
                            format!("plus-{i}"),
                            "+".into(),
                            edit(n, json!((x + step).min(max))),
                        )),
                )
            }
            "TextField" | "DateTimeInput" => {
                if !matches!(
                    c["variant"].as_str(),
                    Some("obscured" | "number" | "longText")
                ) && let Some((e, _)) = v.editors.borrow().get(&(n.id.clone(), n.path.clone()))
                {
                    d = d.child(label).child(e.clone());
                } else {
                    let value = string(val);
                    let display = if value.is_empty() {
                        string(&c["placeholder"])
                    } else if c["variant"] == "obscured" {
                        "•".repeat(value.chars().count())
                    } else {
                        value.clone()
                    };
                    let component = n.id.clone();
                    let path = n.path.clone();
                    let multiline = c["variant"] == "longText";
                    let number = c["variant"] == "number";
                    let field = div()
                        .id(("input", i))
                        .border_1()
                        .border_color(rgb(p.rail))
                        .rounded(px(6.))
                        .min_h(px(if multiline { 72. } else { 32. }))
                        .p(px(6.))
                        .child(display);
                    d = d.child(label).child(field.when(active, |f| {
                        f.focusable()
                            .tab_stop(true)
                            .cursor_text()
                            .focus(move |s| s.border_color(rgb(p.ink)))
                            .on_key_down(move |e, w, cx| {
                                let key = &e.keystroke;
                                let mut value = value.clone();
                                match key.key.as_str() {
                                    "backspace" => {
                                        value.pop();
                                    }
                                    "enter" if multiline => value.push('\n'),
                                    "v" if key.modifiers.control || key.modifiers.platform => {
                                        if let Some(t) =
                                            cx.read_from_clipboard().and_then(|x| x.text())
                                        {
                                            value.push_str(&t)
                                        }
                                    }
                                    _ if !key.modifiers.control && !key.modifiers.platform => {
                                        if let Some(s) = &key.key_char {
                                            value.push_str(s)
                                        } else {
                                            return;
                                        }
                                    }
                                    _ => return,
                                }
                                if number
                                    && !value
                                        .chars()
                                        .all(|c| c.is_ascii_digit() || ".-".contains(c))
                                {
                                    return;
                                }
                                send(
                                    Action::Card(Interaction::Edit {
                                        component: component.clone(),
                                        path: path.clone(),
                                        value: json!(value),
                                    }),
                                    w,
                                    cx,
                                );
                                cx.stop_propagation()
                            })
                    }))
                }
            }
            "Icon" => {
                let path = crate::icons::path(&string(&c["name"]));
                d = d.child(ui::icons::icon(
                    &format!("<path d=\"{path}\"/>"),
                    18.,
                    p.ink,
                ))
            }
            "Image" | "Video" | "AudioPlayer" => {
                let url = string(&c["url"]);
                let poster = if name == "Video" {
                    string(&c["posterUrl"])
                } else {
                    url.clone()
                };
                if name != "AudioPlayer"
                    && let Some(image) = (v.image)(&poster)
                {
                    d = d.child(img(image).max_w_full().rounded(px(6.)))
                }
                d = d.child(v.button(
                    ("media", i),
                    c["description"].as_str().unwrap_or(name).to_owned(),
                    move |w, cx| send(Action::Media(url.clone()), w, cx),
                ))
            }
            "Progress" => {
                let f = fraction(val, &c["max"]);
                d = d
                    .child(format!("{label}  {}%", (100. * f).round()))
                    .child(track(f, p))
            }
            "Chart" => d = d.child(label).child(chart(c, p)),
            _ => {
                d = d
                    .text_size(px(10.))
                    .text_color(rgb(p.muted))
                    .border_1()
                    .rounded(px(4.))
                    .border_color(rgb(p.rail))
                    .px(px(6.))
                    .py(px(2.))
                    .child(format!("{name} is not shown here"))
            }
        }
        if let Some(error) = &n.error {
            d = d.child(
                div()
                    .text_color(rgb(0xe34b42))
                    .text_size(px(12.))
                    .child(error.clone()),
            )
        }
        d.into_any_element()
    }
}
fn track(f: f32, p: ui::theme::Palette) -> Div {
    div()
        .flex_1()
        .rounded_full()
        .h(px(6.))
        .bg(rgb(p.line))
        .child(
            div()
                .h_full()
                .rounded_full()
                .w(relative(f))
                .bg(rgb(p.accent)),
        )
}
fn chart(c: &V, p: ui::theme::Palette) -> Div {
    let points = array(&c["data"])
        .iter()
        .filter_map(|x| Some((x["label"].as_str()?, x["value"].as_f64()?)))
        .filter(|(s, x)| !s.is_empty() && *x >= 0.)
        .take(744)
        .collect::<Vec<_>>();
    let max = points
        .iter()
        .map(|x| x.1)
        .fold(0f64, f64::max)
        .max(f64::EPSILON);
    let color = c["color"]
        .as_str()
        .and_then(|s| u32::from_str_radix(s.strip_prefix('#')?, 16).ok())
        .unwrap_or(if p.stage != ui::theme::DARK.stage {
            0x27272a
        } else if c["color"] == "messages" {
            0xa8a3d9
        } else {
            0xaec477
        });
    let values = points
        .iter()
        .map(|x| (x.1 / max) as f32)
        .collect::<Vec<_>>();
    let mut plot = div().flex().h(px(104.)).items_end().gap(px(3.));
    if c["variant"] == "line" {
        plot = plot.child(
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let mut path = PathBuilder::stroke(px(2.));
                    for (i, v) in values.iter().enumerate() {
                        let pt = point(
                            b.left() + b.size.width * (i as f32 / (values.len() - 1).max(1) as f32),
                            b.bottom() - b.size.height * *v,
                        );
                        if i == 0 {
                            path.move_to(pt)
                        } else {
                            path.line_to(pt)
                        }
                    }
                    if let Ok(path) = path.build() {
                        w.paint_path(path, rgb(color))
                    }
                },
            )
            .size_full(),
        )
    } else if c["variant"] == "heatmap" {
        plot = plot
            .flex_wrap()
            .h_auto()
            .children(values.into_iter().map(|v| {
                div()
                    .size(px(11.))
                    .rounded(px(2.))
                    .bg(rgb(color))
                    .opacity(0.1 + 0.9 * v)
            }))
    } else {
        plot = plot.children(
            values
                .into_iter()
                .map(|v| div().flex_1().h(relative(v)).bg(rgb(color))),
        )
    }
    div().child(plot).child(
        div().text_color(rgb(p.quiet)).text_size(px(11.)).child(
            points
                .iter()
                .take(24)
                .map(|(s, v)| format!("{s}: {v}"))
                .collect::<Vec<_>>()
                .join("  "),
        ),
    )
}
#[cfg(test)]
mod tests {
    use super::{Action, Interaction, Status, Surface, fraction, json, resolve, toggle};
    #[test]
    fn checks_and_answer() {
        let mut s = Surface {
            id: "a".into(),
            components: vec![
                json!({"id":"root","component":"Button","action":{"event":{"name":"ok","context":{"v":{"@path":"/v"}}}},"@checks":[{"condition":{"@call":"required","args":{"value":{"@path":"/v"}}}}]}),
            ],
            model: json!({"v":""}),
            status: Status::Ready,
        };
        assert!(s.compile().action(0, &s.model).is_none());
        s.model = json!({"v":"ok"});
        assert!(
            matches!(s.compile().action(0,&s.model),Some(Action::Card(Interaction::Submit{context,..})) if context["v"]=="ok")
        );
        for status in [
            Status::Pending("root".into()),
            Status::Answered("ok".into()),
            Status::ReadOnly,
        ] {
            s.status = status;
            assert!(s.compile().action(0, &s.model).is_none())
        }
    }
    #[test]
    fn validation() {
        for (name, value, expected) in [
            ("length", "😄", true),
            ("numeric", "3", false),
            ("numeric", "1", true),
            ("email", "a@b.com", true),
            ("email", "a@b", false),
            ("regex", "a", true),
            ("required", "", false),
        ] {
            assert_eq!(
                resolve(
                    &json!({"@call":name,"args":{"value":value,"min":1,"max":2,"pattern":"^a$"}}),
                    &json!({}),
                    ""
                ),
                expected
            )
        }
        assert_eq!(toggle(&json!(["a"]), &json!("a"), true), json!([]));
        assert_eq!(toggle(&json!(["a"]), &json!("b"), false), json!(["b"]));
        assert_eq!(fraction(&json!(150), &json!(0)), 1.);
    }
    #[test]
    fn bounded_templates() {
        let mut s = Surface {
            id: "s".into(),
            model: json!({"rows":[{"x":"one"},{"x":"two"}]}),
            status: Status::Ready,
            components: vec![
                json!({"id":"root","component":"List","children":{"componentId":"t","path":"/rows"}}),
                json!({"id":"t","component":"Text","text":{"@path":"x"}}),
            ],
        };
        assert_eq!(s.compile().nodes[2].props["text"], "two");
        s.components[0]["children"] = json!(["root"]);
        assert_eq!(s.compile().nodes.len(), 16);
    }
}
