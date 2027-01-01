// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Compile an assembled A2UI surface on a worker. Recompile with the host's
//! updated model after Edit. State changes are explicit, including retries.
use crate::{Action, Document, View};
use chrono::{NaiveDate, NaiveTime};
use gpui::{prelude::*, *};
use serde_json::{Value as V, json};
use std::collections::HashMap;
use ui::editor::{Editor, EditorEvent, Inline, Mode};
use ui::forms::{ClockInput, Clocked};
use ui::scale::px;
pub(crate) type Editors = HashMap<(String, String), (Entity<Editor>, Subscription)>;
/// The time of a card's date and time field, picked on the account's clock.
pub(crate) type Clocks = HashMap<(String, String), (Entity<ClockInput>, Subscription)>;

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
mod dialog;
pub(crate) use dialog::DialogSlot;
#[derive(Clone)]
pub struct Card {
    editing: bool,
    model: V,
    nodes: Vec<Node>,
    status: Status,
}
#[derive(Clone)]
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
/// Whether a label holds markup that has to be drawn as Markdown.
fn marked_up(text: &str) -> bool {
    text.contains(['*', '_', '`', '[', '<', '#', '\n'])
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
fn validation_message(c: &V) -> Option<String> {
    let messages = array(&c["@checks"])
        .iter()
        .filter(|rule| !truth(&rule["condition"]))
        .map(|rule| {
            [&rule["condition"]["message"], &rule["message"]]
                .into_iter()
                .filter_map(V::as_str)
                .find(|s| !s.is_empty())
                .unwrap_or("This value is not valid")
        })
        .collect::<Vec<_>>()
        .join(" ");
    if !messages.is_empty() {
        return Some(messages);
    }
    (c["component"] == "DateTimeInput" && !valid_date(c)).then(|| "Invalid date or time".into())
}
#[std::prelude::v1::test]
fn validation_joins_messages_with_result_precedence() {
    assert_eq!(
        validation_message(&json!({"@checks":[{"condition":true}]})),
        None
    );
    let c = json!({"@checks":[{"condition":{"valid":false,"message":"Required."},"message":"unused"},{"condition":false,"message":"Try again."},{"condition":false}]});
    assert_eq!(
        validation_message(&c).as_deref(),
        Some("Required. Try again. This value is not valid")
    );
    assert!(validation_message(&json!({"component":"DateTimeInput","value":"bad"})).is_some());
}
fn date_field(c: &V, value: &str) -> String {
    let (s, len) = match (c["enableTime"] == true, c["enableDate"] == true) {
        (true, false) => (value.rsplit('T').next().unwrap_or(value), 5),
        (true, true) => (value, 16),
        _ => (value, 10),
    };
    s.get(..len).unwrap_or(s).to_owned()
}
fn valid_date(c: &V) -> bool {
    let s = string(&c["value"]);
    if s.is_empty() {
        return true;
    }
    let value = date_field(c, &s);
    let valid = match (c["enableTime"] == true, c["enableDate"] == true) {
        (true, false) => chrono::NaiveTime::parse_from_str(&value, "%H:%M").is_ok(),
        (true, true) => chrono::NaiveDateTime::parse_from_str(&value, "%Y-%m-%dT%H:%M").is_ok(),
        _ => chrono::NaiveDate::parse_from_str(&value, "%Y-%m-%d").is_ok(),
    };
    valid
        && c["min"].as_str().is_none_or(|s| value >= date_field(c, s))
        && c["max"].as_str().is_none_or(|s| value <= date_field(c, s))
}
fn format_date(s: &str, pattern: &str) -> String {
    let Some(dt) = chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.naive_local())
        .or_else(|| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok())
        .or_else(|| s.parse::<chrono::NaiveDate>().ok()?.and_hms_opt(0, 0, 0))
    else {
        return String::new();
    };
    static TOKENS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new("'(?:[^']|'')*'|y+|M+|d+|E+|H+|h+|m+|s+|a+").unwrap()
    });
    TOKENS
        .replace_all(pattern, |caps: &regex::Captures| {
            let token = &caps[0];
            let spec = match token {
                "yy" => "%y",
                "yyyy" | "y" => "%Y",
                "MMMM" => "%B",
                "MMM" => "%b",
                "MM" => "%m",
                "M" => "%-m",
                "d" => "%-d",
                "dd" => "%d",
                "EEEE" => "%A",
                "E" | "EE" | "EEE" => "%a",
                "h" => "%-I",
                "hh" => "%I",
                "H" => "%-H",
                "HH" => "%H",
                "m" => "%-M",
                "mm" => "%M",
                "ss" => "%S",
                "s" => "%-S",
                "a" => "%p",
                _ => return token.trim_matches(char::from(39)).to_owned(),
            };
            dt.format(spec).to_string()
        })
        .into_owned()
}
/// The longest text `formatString` builds: a card's values are an agent's.
const MAX_FORMATTED: usize = 64 * 1024;
/// Fill each `${path}` of the template once. A value's own placeholders stay
/// text, or a few nested ones would multiply until the memory ran out.
fn substitute(template: &str, model: &V, scope: &str) -> String {
    let mut parts = template.split("${");
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let found = part
            .split_once('}')
            .and_then(|(key, rest)| Some((model.pointer(&path(key, scope))?, rest)));
        if let Some((value, rest)) = found {
            text.push_str(&string(value));
            text.push_str(rest);
        } else {
            text.push_str("${");
            text.push_str(part);
        }
        if text.len() > MAX_FORMATTED {
            text.truncate(text.floor_char_boundary(MAX_FORMATTED));
            break;
        }
    }
    text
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
            "formatString" => return V::String(substitute(&string(&a["value"]), model, scope)),
            "formatNumber" | "formatCurrency" => {
                let digits = a["decimals"].as_u64().unwrap_or(2).min(12) as usize;
                return V::String(format!(
                    "{}{:.*}",
                    string(&a["currency"]),
                    digits,
                    val.as_f64().unwrap_or_default()
                ));
            }
            "formatDate" => return json!(format_date(&s, &string(&a["format"]))),
            "pluralize" => {
                if val.as_f64() == Some(0.) && a.get("zero").is_some() {
                    return a["zero"].clone();
                }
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
/// Lower-cased words, one space apart.
fn words(text: &str) -> String {
    let lower = text.to_lowercase();
    let words = lower.split(|c: char| !c.is_alphanumeric());
    words
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn strings(value: &V, out: &mut Vec<String>) {
    match value {
        V::String(s) => out.push(words(s)),
        V::Array(items) => items.iter().for_each(|v| strings(v, out)),
        V::Object(map) => map.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}
impl Surface {
    /// Whether the card already says a message's words, in order, among its
    /// components and data, so the text need not be drawn above it.
    pub fn shows(&self, text: &str) -> bool {
        let wanted = words(text);
        if wanted.is_empty() {
            return true;
        }
        let mut shown = vec![];
        self.components.iter().for_each(|v| strings(v, &mut shown));
        strings(&self.model, &mut shown);
        format!(" {} ", shown.join(" ")).contains(&format!(" {wanted} "))
    }
    pub fn compile(&self) -> Card {
        let map = self
            .components
            .iter()
            .take(200)
            .filter_map(|v| Some((v["id"].as_str()?, v)))
            .collect();
        let mut card = Card {
            editing: false,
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
    /// Keep typing while the worker resolves bindings and validates the new model.
    /// A repaint in the meantime must not restore the previous field values.
    pub fn begin_edit(&mut self) {
        self.editing = true;
    }

    fn editor_value(&self, c: &V) -> Option<String> {
        if self.editing || c["component"] == "ChoicePicker" {
            return None;
        }
        let value = string(&c["value"]);
        Some(if c["component"] == "DateTimeInput" {
            date_field(c, &value)
        } else {
            value
        })
    }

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
        let error = validation_message(&c);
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
        if self.editing || node.error.is_some() {
            return None;
        }
        if let Some(url) = c["url"].as_str() {
            let lower = url.to_ascii_lowercase();
            return (lower.starts_with("https://") || lower.starts_with("http://"))
                .then(|| Action::Link(url.to_owned()));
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
/// The date and the time of an ISO 8601 value, either of which may be absent.
fn date_and_time(value: &str) -> (Option<NaiveDate>, Option<NaiveTime>) {
    let time = value.rsplit('T').next().and_then(|s| s.get(..5));
    (
        value.get(..10).and_then(|s| s.parse().ok()),
        time.and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok()),
    )
}
/// A picked time in the field's own form: alone, or after the day it is on,
/// today when none is picked yet.
fn timed(c: &V, value: &str, time: NaiveTime, today: NaiveDate) -> String {
    let time = time.format("%H:%M");
    if c["enableDate"] != true {
        return time.to_string();
    }
    format!("{}T{time}", date_and_time(value).0.unwrap_or(today))
}
#[::core::prelude::v1::test]
fn a_time_keeps_its_day() {
    let today = NaiveDate::from_ymd_opt(2027, 1, 2).unwrap();
    let nine = NaiveTime::from_hms_opt(9, 5, 0).unwrap();
    let both = json!({"enableDate":true,"enableTime":true});
    assert_eq!(
        timed(&both, "2027-01-04T10:00", nine, today),
        "2027-01-04T09:05"
    );
    assert_eq!(timed(&both, "", nine, today), "2027-01-02T09:05");
    assert_eq!(timed(&json!({"enableTime":true}), "", nine, today), "09:05");
    let (day, time) = date_and_time("2027-01-04T09:05:00Z");
    assert_eq!(
        (day.unwrap().to_string(), time),
        ("2027-01-04".into(), Some(nine))
    );
    assert_eq!(date_and_time("09:05"), (None, Some(nine)));
    assert_eq!(date_and_time("no"), (None, None));
}
/// A slider's number without the noise of its division into steps.
fn settled(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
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

impl View {
    fn focuses(&self, n: &Node) -> bool {
        let focused = self.focused.borrow();
        focused
            .as_ref()
            .is_some_and(|(id, path)| *id == n.id && *path == n.path)
    }
}
impl Card {
    pub fn view(&self, v: &View, w: &mut Window, cx: &mut App) -> Div {
        let mut editors = v.editors.borrow_mut();
        for n in &self.nodes {
            let c = &n.props;
            let filter = c["component"] == "ChoicePicker" && c["filterable"] == true;
            if !filter && c["component"] != "TextField" {
                continue;
            }
            let key = (n.id.clone(), n.path.clone());
            let (editor, _) = editors.entry(key.clone()).or_insert_with(|| {
                let editor = cx.new(|cx| {
                    Editor::new(
                        if c["variant"] == "longText" {
                            Mode::TextArea(3)
                        } else {
                            Mode::Field
                        },
                        if filter {
                            "Filter".to_owned()
                        } else {
                            string(&c["label"])
                        },
                        v.palette,
                        cx,
                    )
                });
                if !filter {
                    let touched = v.touched.clone();
                    let field = key.clone();
                    editor.update(cx, |e, cx| {
                        cx.on_blur(&e.focus_handle(cx), w, move |_, w, _| {
                            if touched.borrow_mut().insert(field.clone()) {
                                w.refresh();
                            }
                        })
                        .detach();
                    });
                }
                let send = v.send.clone();
                let sub = w.subscribe(&editor, cx, move |e, event, w, cx| {
                    if matches!(event, EditorEvent::Changed) {
                        if filter {
                            w.refresh();
                            return;
                        }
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
            editor.update(cx, |e, cx| {
                e.disabled = self.status != Status::Ready;
                e.masked = c["variant"] == "obscured";
                e.numeric = c["variant"] == "number";
                e.grow_to = (c["variant"] == "longText").then_some(266.);
                e.on_field();
                e.inline = Some(Inline {
                    size: 13.,
                    line: 18.,
                    height: 18.,
                    weight: FontWeight::NORMAL,
                });
                if filter {
                    e.placeholder = Some("Filter");
                    e.unframed();
                }
                e.error = if !e.disabled
                    && v.touched.borrow().contains(&(n.id.clone(), n.path.clone()))
                {
                    n.error.clone()
                } else {
                    None
                };
                e.palette = v.palette;
                if let Some(value) = self.editor_value(c)
                    && e.value() != value
                {
                    e.set_value(&value, cx)
                }
            });
        }
        let focused = editors
            .iter()
            .find(|(_, (e, _))| e.focus_handle(cx).is_focused(w))
            .map(|(key, _)| key.clone());
        *v.focused.borrow_mut() = focused;
        drop(editors);
        let mut clocks = v.clocks.borrow_mut();
        for n in &self.nodes {
            let c = &n.props;
            if c["component"] != "DateTimeInput" || c["enableTime"] != true {
                continue;
            }
            let key = (n.id.clone(), n.path.clone());
            let value = string(&c["value"]);
            let time = date_and_time(&date_field(c, &value)).1;
            if clocks
                .get(&key)
                .is_some_and(|(clock, _)| clock.read(cx).clock24 != v.clock24)
            {
                clocks.remove(&key);
            }
            let (clock, _) = clocks.entry(key.clone()).or_insert_with(|| {
                let (full, p) = (v.clock24, v.palette);
                let clock = cx.new(|cx| ClockInput::new(time, full, 13., p, cx));
                let touched = v.touched.clone();
                let send = v.send.clone();
                let props = c.clone();
                let mut value = value.clone();
                let sub = w.subscribe(&clock, cx, move |_, picked: &Clocked, w, cx| {
                    let today = chrono::Local::now().date_naive();
                    value = timed(&props, &value, picked.0, today);
                    touched.borrow_mut().insert(key.clone());
                    send(
                        Action::Card(Interaction::Edit {
                            component: key.0.clone(),
                            path: key.1.clone(),
                            value: json!(value),
                        }),
                        w,
                        cx,
                    )
                });
                (clock, sub)
            });
            if !self.editing {
                clock.update(cx, |clock, cx| clock.follow(time, v.palette, cx));
            }
        }
        drop(clocks);
        let overlay = dialog::layer(self, v, w, cx);
        div()
            .children(overlay)
            .text_size(px(14.))
            .text_color(rgb(v.palette.ink))
            .line_height(px(21.))
            .child(self.draw(0, v, cx))
    }
    fn draw(&self, i: usize, v: &View, cx: &App) -> AnyElement {
        let n = &self.nodes[i];
        let c = &n.props;
        let p = v.palette;
        let send = v.send.clone();
        let name = c["component"].as_str().unwrap_or(&n.id);
        let label = string(&c["label"]);
        let val = &c["value"];
        let active = self.status == Status::Ready;
        let child = |idx: usize| n.children.get(idx).map(|&j| self.draw(j, v, cx));
        let mut d = div()
            .min_w_0()
            .when(c["weight"].as_f64().unwrap_or(0.) > 0., |d| d.flex_1());
        let selected = v.tabs.borrow().get(&i).copied().unwrap_or_default();
        match name {
            "Text" => {
                if let Some(doc) = &n.document {
                    let mut text = v.clone();
                    text.markdown_size = Some(if v.markdown_size == Some(10.) {
                        10.
                    } else if c["variant"] == "caption" {
                        11.
                    } else if v.pano {
                        14.
                    } else {
                        13.
                    });
                    d = d.child(div().id(("text", i)).child(doc.view(&text)))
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
                d = d.children(ids.into_iter().map(|j| self.draw(j, v, cx)))
            }
            "Card" => {
                let dark = p.stage == ui::theme::DARK.stage;
                d = d.rounded(px(12.)).p(px(16.)).border_1().children(child(0));
                d = if v.pano {
                    d.border_color(rgb(p.line))
                } else if dark {
                    d.border_color(rgba(0xffffff12)).bg(rgba(0xffffff09))
                } else {
                    d.border_color(rgba(0xe4e4e7cc)).bg(rgb(0xfafafa))
                }
            }
            "Divider" => {
                d = if c["axis"] == "vertical" {
                    d.w(px(1.)).bg(rgb(p.line))
                } else {
                    d.h(px(1.)).bg(rgb(p.line))
                }
            }
            "Tabs" | "Modal" => {
                if name == "Modal" {
                    if let [trigger, content, ..] = n.children.as_slice() {
                        let key = *content;
                        let trigger = &self.nodes[*trigger];
                        let inner = if trigger.props["component"] == "Button" {
                            trigger.children.first().copied()
                        } else {
                            n.children.first().copied()
                        };
                        let name = trigger_name(inner.map(|j| &self.nodes[j].props));
                        let slot = v.dialog.clone();
                        d = d.child(
                            ui::rows::button(("modal", i), name, p, move |_, w, cx| {
                                dialog::request(&slot, key, w, cx)
                            })
                            .border_1()
                            .border_color(rgb(p.line))
                            .px(px(12.))
                            .py(px(6.))
                            .children(inner.map(|j| self.draw(j, v, cx))),
                        );
                    }
                } else {
                    let choices = array(&c["tabs"])
                        .iter()
                        .map(|t| ui::forms::Segment::from(string(&t["title"]).as_str()))
                        .collect();
                    let tabs = v.tabs.clone();
                    d = d
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(ui::forms::segmented(
                            ("tabs", i),
                            "Tabs",
                            choices,
                            selected,
                            ui::forms::SegmentStyle::Chat,
                            p,
                            move |k, w, _| {
                                tabs.borrow_mut().insert(i, k);
                                w.refresh()
                            },
                        ))
                        .children(child(selected))
                }
            }
            "Button" => {
                let chosen = matches!(&self.status,Status::Answered(s) if Some(s.as_str())==c["action"]["event"]["name"].as_str());
                let pending = matches!(&self.status,Status::Pending(id) if id==&n.id);
                let action = self.action(i, &self.model);
                let enabled = action.is_some();
                // The same buttons as the app's forms, sized for the chat.
                let colors = match c["variant"].as_str() {
                    Some("primary") => ui::forms::Action::Primary,
                    Some("borderless") => ui::forms::Action::Cancel,
                    _ if chosen => ui::forms::Action::Primary,
                    _ => ui::forms::Action::Secondary,
                }
                .colors(p);
                // A plain label is set as the buttons' small capitals; one with
                // markup keeps it, in the button's ink.
                let words = n
                    .children
                    .first()
                    .map(|&j| &self.nodes[j])
                    .filter(|t| t.props["component"] == "Text")
                    .map(|t| string(&t.props["text"]))
                    .filter(|t| !t.is_empty() && !marked_up(t));
                let face = match words {
                    Some(words) => Some(
                        ui::rows::text(words.to_uppercase(), 10., 15., colors.ink)
                            .font_weight(FontWeight::BOLD)
                            .into_any_element(),
                    ),
                    None => {
                        let mut inner = v.clone();
                        inner.markdown_size = Some(10.);
                        inner.palette.ink = colors.ink;
                        inner.palette.button = colors.ink;
                        n.children.first().map(|&j| {
                            div()
                                .text_color(rgb(colors.ink))
                                .child(self.draw(j, &inner, cx))
                                .into_any_element()
                        })
                    }
                };
                let body = d
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(colors.edge))
                    .bg(rgb(colors.fill))
                    .text_color(rgb(colors.ink))
                    .when(pending, |b| {
                        b.child(ui::motion::spinner(colors.ink).size(px(12.)).flex_none())
                    })
                    .when(chosen && !pending, |b| {
                        b.child(ui::icons::icon(
                            r#"<path stroke-width="2.75" d="M5 12.5l4.5 4.5L19 7.5"/>"#,
                            12.,
                            colors.ink,
                        ))
                    })
                    .children(face);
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
                let change = edit(n, json!(!truth(val)));
                // A question names the field above its box, which says "Yes".
                let title = string(&c["heading"]);
                if !title.is_empty() {
                    d = d.flex().flex_col().gap(px(6.)).child(heading(title, c, p));
                }
                d = d.child(ui::forms::check_row(
                    ("check", i),
                    &label,
                    truth(val),
                    !active,
                    p,
                    move |w, cx| send(change.clone(), w, cx),
                ))
            }
            "ChoicePicker" => {
                d = d.flex().flex_col().gap(px(6.));
                if !label.is_empty() {
                    d = d.child(heading(label.clone(), c, p));
                }
                let mut query = String::new();
                if c["filterable"] == true
                    && let Some((editor, _)) =
                        v.editors.borrow().get(&(n.id.clone(), n.path.clone()))
                {
                    query = editor.read(cx).value().trim().to_lowercase();
                    d = d.child(
                        field_box(active, false, v.focuses(n), p)
                            .child(ui::icons::icon(
                                r#"<path stroke-width="2" d="M4 11a7 7 0 1 0 14 0a7 7 0 1 0 -14 0M20 20l-3.5-3.5"/>"#,
                                14.,
                                p.muted,
                            ))
                            .child(div().min_w_0().flex_1().child(editor.clone())),
                    );
                }
                let multi = c["variant"] == "multipleSelection";
                let options = array(&c["options"])
                    .iter()
                    .filter(|o| string(&o["label"]).to_lowercase().contains(&query))
                    .collect::<Vec<_>>();
                if options.is_empty() {
                    d = d.child(ui::rows::text("No option matches", 11., 16.5, p.quiet).py(px(8.)));
                }
                let changes = options
                    .iter()
                    .map(|o| edit(n, toggle(val, &o["value"], multi)))
                    .collect::<Vec<_>>();
                let names = options
                    .iter()
                    .map(|o| string(&o["label"]))
                    .collect::<Vec<_>>();
                let checked = options
                    .iter()
                    .map(|o| array(val).contains(&o["value"]))
                    .collect::<Vec<_>>();
                let press = move |k: usize, w: &mut Window, cx: &mut App| {
                    if active && let Some(change) = changes.get(k) {
                        send(change.clone(), w, cx)
                    }
                };
                if c["displayStyle"] != "chips" {
                    let notes = options
                        .iter()
                        .map(|o| string(&o["description"]))
                        .collect::<Vec<_>>();
                    d = d.child(ui::forms::choice_rows(
                        ("choices", i),
                        &label,
                        &names,
                        &notes,
                        &checked,
                        multi,
                        !active,
                        p,
                        press,
                    ))
                } else if multi {
                    d = d.child(ui::forms::toggles(
                        ("choices", i),
                        &label,
                        &names,
                        &checked,
                        !active,
                        p,
                        press,
                    ))
                } else {
                    let selected = checked.iter().position(|on| *on).unwrap_or(names.len());
                    let segments = names
                        .iter()
                        .enumerate()
                        .map(|(k, name)| ui::forms::Segment {
                            label: name.clone(),
                            disabled: !active && k != selected,
                        })
                        .collect();
                    d = d.child(ui::forms::segmented(
                        ("choices", i),
                        &label,
                        segments,
                        selected,
                        ui::forms::SegmentStyle::Chat,
                        p,
                        press,
                    ))
                }
            }
            "Slider" => {
                let min = c["min"].as_f64().unwrap_or(0.);
                let max = c["max"].as_f64().unwrap_or(100.).max(min);
                let x = val.as_f64().unwrap_or(min).clamp(min, max);
                let steps = c["steps"].as_f64().filter(|s| *s >= 1.);
                let span = (max - min).max(f64::EPSILON);
                let (path, component) = (n.path.clone(), n.id.clone());
                let rail = ui::forms::range(
                    ("slider", i),
                    &label,
                    settled(x).to_string(),
                    ((x - min) / span) as f32,
                    (1. / steps.unwrap_or(100.)) as f32,
                    !active,
                    p,
                    move |f, w, cx| {
                        let mut y = min + span * f as f64;
                        if let Some(steps) = steps {
                            y = min + ((y - min) / (span / steps)).round() * (span / steps);
                        }
                        send(
                            Action::Card(Interaction::Edit {
                                component: component.clone(),
                                path: path.clone(),
                                value: json!(settled(y.clamp(min, max))),
                            }),
                            w,
                            cx,
                        )
                    },
                );
                d = d
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_between()
                            .gap(px(12.))
                            .mb(px(6.))
                            .child(field_label(label.clone(), p))
                            .child(
                                ui::rows::text(settled(x).to_string(), 13., 18., p.ink)
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                    )
                    .child(rail)
            }
            "TextField" => {
                if let Some((e, _)) = v.editors.borrow().get(&(n.id.clone(), n.path.clone())) {
                    let invalid = e.read(cx).error.is_some();
                    let mut control = field_box(active, invalid, v.focuses(n), p)
                        .child(div().min_w_0().flex_1().child(e.clone()));
                    let hint = string(&c["placeholder"]);
                    if e.read(cx).value().is_empty() && !hint.is_empty() {
                        control = control.child(
                            ui::rows::text(hint, 13., 18., p.muted)
                                .absolute()
                                .top(px(6.))
                                .left(px(8.))
                                .right(px(8.))
                                .truncate(),
                        );
                    }
                    d = d
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .when(!label.is_empty(), |d| d.child(heading(label, c, p)))
                        .child(control);
                }
            }
            "DateTimeInput" => {
                let key = (n.id.clone(), n.path.clone());
                let label = if label.is_empty() {
                    "Date".to_owned()
                } else {
                    label
                };
                let value = date_field(c, &string(val));
                let (day, time) = date_and_time(&value);
                let invalid = active && v.touched.borrow().contains(&key) && n.error.is_some();
                let mut control = field_box(active, invalid, false, p);
                let dated = c["enableDate"] == true || c["enableTime"] != true;
                if dated {
                    let (shown, ink) = match day {
                        Some(day) => (day.format("%m/%d/%Y").to_string(), p.ink),
                        None => ("mm/dd/yyyy".to_owned(), p.muted),
                    };
                    let shown = ui::rows::text(shown, 13., 18., ink);
                    let slot = v.dialog.clone();
                    control = control.child(if active {
                        ui::rows::button(
                            ("pick-date", i),
                            format!("{label}: choose date"),
                            p,
                            move |_, w, cx| dialog::request(&slot, i, w, cx),
                        )
                        .flex_1()
                        .justify_start()
                        .h(px(18.))
                        .child(shown)
                        .into_any_element()
                    } else {
                        shown.flex_1().into_any_element()
                    });
                }
                if c["enableTime"] == true
                    && let Some((clock, _)) = v.clocks.borrow().get(&key)
                {
                    control = control.child(if active {
                        div()
                            .flex_none()
                            .pr(px(2.))
                            .h(px(18.))
                            .flex()
                            .items_center()
                            .child(clock.clone())
                            .into_any_element()
                    } else {
                        let format = if v.clock24 { "%H : %M" } else { "%I : %M %p" };
                        let shown = time.map_or_else(
                            || "-- : --".to_owned(),
                            |time| time.format(format).to_string(),
                        );
                        ui::rows::text(shown, 13., 18., p.ink).into_any_element()
                    });
                }
                d = d
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(heading(label, c, p))
                    .child(control);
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
                let alt = string(&c["description"]);
                if name == "Image" {
                    if let Some(image) = (v.image)(&url) {
                        d = d.child(img(image).max_w_full().rounded(px(6.)))
                    }
                } else {
                    d = d.w_full().max_w(px(576.)).flex().flex_col().gap(px(4.));
                    if name == "AudioPlayer" && !alt.is_empty() {
                        d = d.child(ui::rows::text(alt.clone(), 11., 16.5, p.quiet).truncate());
                    }
                }
                if let Some(source) = media_source(&url, &v.media) {
                    if name == "AudioPlayer"
                        && let Some(player) = v
                            .audio
                            .as_ref()
                            .and_then(|resolve| resolve(source.strip_prefix("attachment:")?, p))
                    {
                        d = d.child(player);
                    } else if name == "Video" {
                        let poster = string(&c["posterUrl"]);
                        let image = media_source(&poster, &v.media).and_then(|s| {
                            (v.image)(&poster)
                                .map(|img_src| img(img_src).max_w_full().into_any_element())
                                .or_else(|| v.poster.as_ref()?(s.strip_prefix("attachment:")?))
                        });
                        d=d.child(ui::rows::button(("video",i),"Play video",p,move|_,w,cx|send(Action::Media(source.clone()),w,cx))
                            .relative().justify_center().w_full().min_h(px(150.)).rounded(px(8.)).overflow_hidden().bg(rgb(0))
                            .children(image)
                            .child(div().absolute().inset_0().flex().items_center().justify_center().child(
                            div().rounded_full().bg(rgba(0x252525dd)).size(px(48.)).flex().items_center().justify_center()
                              .child(ui::icons::icon(r#"<path d="M7 4l13 8-13 8z" fill="currentColor"/>"#,24.,0xffffff)))));
                    } else {
                        let label = match name {
                            "AudioPlayer" => "Open audio".to_owned(),
                            _ if !alt.is_empty() => alt,
                            _ => name.to_owned(),
                        };
                        d = d.child(v.button(("media", i), label, move |w, cx| {
                            send(Action::Media(source.clone()), w, cx)
                        }));
                    }
                } else if name != "Image" || (v.image)(&url).is_none() {
                    let fallback = match name {
                        "AudioPlayer" => "Audio not shown",
                        "Video" => "Video not shown",
                        _ => "Image not shown",
                    };
                    d = d.child(
                        div()
                            .id(("unavailable", i))
                            .role(Role::Image)
                            .aria_label(if name == "Image" && !alt.is_empty() {
                                alt
                            } else {
                                fallback.into()
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .min_h(px(40.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(rgb(p.rail))
                            .child(ui::rows::text(fallback, 10., 15., p.muted)),
                    );
                }
            }
            "Progress" => {
                let f = fraction(val, &c["max"]);
                let dark = p.stage == ui::theme::DARK.stage;
                let (name_ink, value_ink, groove) = if dark {
                    (0xe4e4e7, 0xf4f4f5, 0x27272a)
                } else {
                    (0x1e2939, 0x101828, 0xf3f4f6)
                };
                d = d
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                ui::rows::text(label, 12., 16., name_ink)
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::BOLD),
                            )
                            .child(
                                ui::rows::text(
                                    format!("{}%", (100. * f).round()),
                                    13.,
                                    18.,
                                    value_ink,
                                )
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD),
                            ),
                    )
                    .child(track(f, groove, value_ink))
            }
            "Chart" => d = d.child(chart(c, p, i)),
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
        if let Some(error) = &n.error
            && (!matches!(name, "TextField" | "DateTimeInput")
                || (active && v.touched.borrow().contains(&(n.id.clone(), n.path.clone()))))
        {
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
/// A modal's trigger is named by the words on it, as a button is in the web.
fn trigger_name(face: Option<&V>) -> String {
    face.filter(|c| c["component"] == "Text")
        .map(|c| string(&c["text"]))
        .filter(|text| !text.is_empty() && !marked_up(text))
        .unwrap_or_else(|| "Open details".into())
}
#[::core::prelude::v1::test]
fn a_modal_trigger_is_named_by_its_words() {
    let text = json!({"component":"Text","text":"Read the log"});
    assert_eq!(trigger_name(Some(&text)), "Read the log");
    let icon = json!({"component":"Icon","name":"info"});
    assert_eq!(trigger_name(Some(&icon)), "Open details");
    assert_eq!(trigger_name(None), "Open details");
}
fn field_label(label: String, p: ui::theme::Palette) -> Div {
    ui::rows::text(label, 12., 16., p.button).font_weight(FontWeight::BOLD)
}
/// A field's label, and under it the help a question carries.
fn heading(label: String, c: &V, p: ui::theme::Palette) -> Div {
    let help = string(&c["help"]);
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(field_label(label, p))
        .when(!help.is_empty(), |d| {
            d.child(ui::rows::text(help, 11., 15., p.quiet))
        })
}
/// The chat's 32 pixel field: white to type in, grey once it is read only.
fn field_box(active: bool, invalid: bool, focused: bool, p: ui::theme::Palette) -> Div {
    let dark = p.stage == ui::theme::DARK.stage;
    let edge = match (invalid, focused, dark) {
        (true, ..) => 0xfb2c36,
        (false, true, false) => p.ink,
        (false, true, true) => 0xd4d4d8,
        _ => p.rail,
    };
    let ring = match (invalid, dark) {
        (true, false) => 0xfb2c3626,
        (true, true) => 0xfb2c3633,
        (false, false) => 0x1018281a,
        (false, true) => 0xffffff1a,
    };
    div()
        .relative()
        .flex()
        .items_center()
        .gap(px(6.))
        .min_w_0()
        .w_full()
        .px(px(8.))
        .py(px(6.))
        .border_1()
        .rounded(px(4.))
        .border_color(rgb(edge))
        .when(focused, |d| d.shadow(ui::theme::ring(ring, 2.)))
        .bg(rgb(match (active, dark) {
            (true, true) => 0x09090b,
            (true, false) => p.stage,
            _ => p.hover,
        }))
}
fn track(f: f32, groove: u32, fill: u32) -> Div {
    div()
        .flex_none()
        .w_full()
        .rounded_full()
        .h(px(6.))
        .bg(rgb(groove))
        .child(div().h_full().rounded_full().w(relative(f)).bg(rgb(fill)))
}
// Never pass an arbitrary URL to an opener. The host fetches by attachment ID.
fn media_source(url: &str, files: &[(String, String)]) -> Option<String> {
    if url.is_empty() {
        return None;
    }
    files
        .iter()
        .find(|(name, path)| {
            !name.is_empty()
                && (url.strip_prefix("attachment:") == Some(name.as_str()) || url == path)
        })
        .map(|(name, _)| format!("attachment:{name}"))
}
fn chart_summary(label: &str, points: &[(&str, f64)]) -> String {
    let mut shown = points
        .iter()
        .take(24)
        .map(|(s, n)| format!("{s}: {n}"))
        .collect::<Vec<_>>();
    if points.len() > 24 {
        shown.push(format!("and {} more", points.len() - 24));
    }
    match (label.is_empty(), shown.is_empty()) {
        (true, true) => "No data points".into(),
        (false, true) => label.into(),
        (true, false) => shown.join(", "),
        _ => format!("{label}. {}", shown.join(", ")),
    }
}
#[std::prelude::v1::test]
fn cards_only_open_listed_media_and_have_bounded_summaries() {
    let media = vec![("a".to_string(), "/storage/a".to_string())];
    for url in ["/storage/a", "attachment:a"] {
        assert_eq!(media_source(url, &media).as_deref(), Some("attachment:a"))
    }
    for url in ["", "attachment:b", "https://example.com/a", "/storage/b"] {
        assert!(media_source(url, &media).is_none())
    }
    assert_eq!(chart_summary("", &[]), "No data points");
    assert_eq!(chart_summary("Tasks", &[]), "Tasks");
    assert_eq!(chart_summary("", &[("A", 0.)]), "A: 0");
    assert_eq!(chart_summary("Tasks", &[("A", 1.)]), "Tasks. A: 1");
    assert!(chart_summary("", &[("A", 1.); 26]).ends_with("and 2 more"));
}
#[derive(IntoElement)]
struct InteractivePlot {
    index: usize,
    label: String,
    plot: ui::charts::Plot,
    palette: ui::theme::Palette,
}
impl RenderOnce for InteractivePlot {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            index,
            label,
            plot,
            palette,
        } = self;
        let mut plot = Some(plot);
        let chart = w.use_keyed_state(("card-plot", index), cx, |_, cx| {
            ui::charts::Chart::new(label, plot.take().unwrap(), palette, cx)
        });
        if let Some(next) = plot {
            chart.update(cx, |v, _| {
                v.plot = next;
                v.palette = palette;
            });
        }
        chart
    }
}
fn heatmap(points: &[(&str, f64)], scale: ui::charts::Scale) -> Option<(ui::charts::Plot, bool)> {
    use chrono::{Duration, NaiveDate, NaiveDateTime};
    use ui::charts::*;
    let hour = points.first()?.0.len() == 16;
    let parsed = points
        .iter()
        .filter_map(|(s, count)| {
            let dt = if hour {
                if !s.ends_with(":00") {
                    return None;
                }
                NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").ok()?
            } else {
                s.parse::<NaiveDate>().ok()?.and_hms_opt(0, 0, 0)?
            };
            Some((dt, *s, *count))
        })
        .collect::<Vec<_>>();
    let end = parsed.iter().map(|t| t.0).max()?;
    let limit = if hour {
        Duration::hours(31 * 24 - 1)
    } else {
        Duration::days(365)
    };
    let start = parsed
        .iter()
        .map(|t| t.0)
        .min()?
        .max(end.checked_sub_signed(limit)?);
    let data = parsed
        .into_iter()
        .filter(|(at, _, _)| *at >= start)
        .map(|(_, s, n)| (s.into(), n.ceil() as u64))
        .collect();
    Some((
        Plot::Heat(HeatmapChart {
            data,
            start,
            end,
            scale,
            granularity: if hour {
                Granularity::Hour {
                    weekday_labels: false,
                    clock24: true,
                }
            } else {
                Granularity::Day
            },
        }),
        hour,
    ))
}
fn axis(v: f64) -> String {
    if v >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v >= 1000. {
        format!("{:.1}k", v / 1000.)
    } else {
        v.to_string()
    }
}
fn chart(c: &V, p: ui::theme::Palette, i: usize) -> Div {
    use ui::charts::*;
    use ui::rows::text;
    let points = array(&c["data"])
        .iter()
        .filter_map(|x| Some((x["label"].as_str()?, x["value"].as_f64()?)))
        .filter(|(s, x)| !s.is_empty() && *x >= 0.)
        .take(744)
        .collect::<Vec<_>>();
    let custom = c["color"]
        .as_str()
        .filter(|s| s.len() == 7)
        .and_then(|s| u32::from_str_radix(s.strip_prefix('#')?, 16).ok());
    let dark = p.stage == ui::theme::DARK.stage;
    let messages = c["color"] == "messages";
    let color = custom.unwrap_or(if !dark {
        0x27272a
    } else if messages {
        0xa8a3d9
    } else {
        0xaec477
    });
    let title = string(&c["label"]);
    let label = chart_summary(&title, &points);
    let mut figure = div()
        .flex()
        .flex_col()
        .line_height(px(15.))
        .w_full()
        .min_w_0();
    if !title.is_empty() {
        figure = figure.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mb(px(12.))
                .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                .child(
                    ui::rows::tracked(&title.to_uppercase(), 10., 1., p.ink, FontWeight::BLACK)
                        .truncate(),
                ),
        );
    }
    let heat = c["variant"] == "heatmap";
    let bars = c["variant"] == "bar";
    let active = if heat {
        let scale = custom.map(Scale::Custom).unwrap_or(if !dark {
            Scale::Gray
        } else if messages {
            Scale::Violet
        } else {
            Scale::Yellow
        });
        heatmap(&points, scale)
    } else if !bars && points.iter().all(|(_, v)| v.fract() == 0.) {
        Some((
            Plot::Line(ChartSvg {
                data: points
                    .iter()
                    .map(|(s, n)| Sample {
                        label: (*s).into(),
                        count: *n as u64,
                    })
                    .collect(),
                color,
                fixed: None,
            }),
            false,
        ))
    } else {
        None
    };
    if let Some((plot, hours)) = active {
        return figure.child(div().h(px(if hours { 224. } else { 160. })).w_full().child(
            InteractivePlot {
                index: i,
                label,
                plot,
                palette: p,
            },
        ));
    }
    if heat || points.is_empty() {
        return figure.child(
            text("No data points", 10., 15., p.muted)
                .italic()
                .h(px(160.))
                .text_center(),
        );
    }
    let max = points.iter().map(|x| x.1).fold(0f64, f64::max);
    let values = points
        .iter()
        .map(|x| (x.1 / max.max(f64::EPSILON)) as f32)
        .collect::<Vec<_>>();
    let mut plot = div()
        .relative()
        .flex()
        .h(px(138.))
        .pl(px(24.))
        .gap(px(3.))
        .id(("chart", i))
        .role(Role::Image)
        .aria_label(label);
    if !bars {
        plot = plot.child(ui::charts::card_line(values.clone(), color, p))
    } else {
        plot = plot.child(ui::charts::card_guides(p))
    }
    if max > 0. {
        for (y, name) in [(0.18, axis(max)), (0.82, "0".into())] {
            plot = plot.child(
                text(name, 9., 9., p.muted)
                    .absolute()
                    .left_0()
                    .top(relative(y))
                    .mt(px(-4.5))
                    .font_weight(FontWeight::BLACK),
            );
        }
    }
    for (index, (&value, (name, n))) in values.iter().zip(&points).enumerate() {
        plot = plot.child(
            div()
                .id(("value", index))
                .relative()
                .flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .justify_center()
                .cursor_pointer()
                .tooltip(ui::tooltip::title(format!("{name}: {n}")))
                .when(bars, |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom(relative(0.18))
                            .w(relative(0.6))
                            .max_w(px(32.))
                            .h(relative(value * 0.64))
                            .when(value > 0., |d| d.min_h(px(1.)))
                            .rounded_t(px(2.))
                            .bg(rgb(color)),
                    )
                }),
        );
    }
    let step = if points.len() <= 7 {
        1
    } else {
        points.len().div_ceil(6)
    };
    figure
        .child(plot)
        .child(div().flex().pl(px(24.)).h(px(22.)).items_end().children(
            points.chunks(step).enumerate().map(|(j, group)| {
                let name = group[0].0;
                div()
                    .flex()
                    .min_w_0()
                    .w(relative(group.len() as f32 / points.len() as f32))
                    .when(group.len() == 1, |d| d.justify_center())
                    .child(
                        text(name.to_uppercase(), 9., 9., p.muted)
                            .font_weight(FontWeight::BLACK)
                            .truncate(),
                    )
                    .id(("tick", j))
                    .tooltip(ui::tooltip::title(name.to_owned()))
            }),
        ))
}
#[std::prelude::v1::test]
fn calendar_buckets_and_axis() {
    use ui::charts::*;
    assert!(heatmap(&[("bad", 1.)], Scale::Gray).is_none());
    let Some((Plot::Heat(grid), true)) = heatmap(
        &[("2025-01-01 02:00", 2.), ("2026-01-01 02:00", 4.)],
        Scale::Yellow,
    ) else {
        panic!()
    };
    assert_eq!(grid.data.len(), 1);
    assert!(matches!(
        heatmap(&[("2026-03-18", 3.)], Scale::Violet),
        Some((_, false))
    ));
    assert_eq!(
        [axis(1.), axis(1500.), axis(2000000.)],
        ["1", "1.5k", "2.0M"]
    );
}
#[cfg(test)]
mod tests {
    use super::{Action, Interaction, Status, Surface, fraction, json, marked_up, resolve, toggle};
    #[test]
    fn only_labels_with_markup_are_drawn_as_markdown() {
        for plain in ["Apply", "Not now", "Deploy to staging?"] {
            assert!(!marked_up(plain), "{plain}");
        }
        for marked in [
            "**Apply**",
            "Run `npm`",
            "[docs](https://example.com)",
            "a\nb",
        ] {
            assert!(marked_up(marked), "{marked}");
        }
    }
    #[test]
    fn repaint_during_an_edit_cannot_restore_or_submit_an_old_answer() {
        let mut surface = Surface {
            id: "guide".into(),
            components: vec![
                json!({"id":"root","component":"Column","children":["field","go"]}),
                json!({"id":"field","component":"TextField","value":{"@path":"/name"}}),
                json!({"id":"go","component":"Button","action":{"event":{"name":"send"}}}),
            ],
            model: json!({"name":"O"}),
            status: Status::Ready,
        };
        let mut card = surface.compile();
        assert_eq!(
            card.editor_value(&card.nodes[1].props).as_deref(),
            Some("O")
        );
        for text in ["Or", "Ori", "Orio", "Orion"] {
            surface.model["name"] = json!(text);
            card.begin_edit();
            assert_eq!(card.editor_value(&card.nodes[1].props), None);
            assert!(card.action(2, &card.model).is_none());
        }
        let next = surface.compile();
        assert_eq!(
            next.editor_value(&next.nodes[1].props).as_deref(),
            Some("Orion")
        );
        assert!(matches!(next.action(2, &next.model),
            Some(Action::Card(Interaction::Submit { model, .. })) if model == surface.model));
        assert_eq!(
            next.editor_value(&json!({"component":"ChoicePicker"})),
            None
        );
        assert_eq!(
            next.editor_value(&json!({"component":"DateTimeInput","value":"2027-01-01T12:00"}))
                .as_deref(),
            Some("2027-01-01")
        );
    }

    #[test]
    fn field_dates_and_actions() {
        let mut c = json!({"enableTime":true,"value":"2026-02-28T12:30:00Z","min":"11:00"});
        assert!(super::valid_date(&c));
        c["max"] = json!("12:00");
        assert!(!super::valid_date(&c));
        assert_eq!(
            super::format_date("2026-02-28", "MMM d, yyyy"),
            "Feb 28, 2026"
        );
        assert!(!super::valid_date(&json!({"value":"2026-02-29"})));
        let mut s = Surface {
            id: "a".into(),
            components: vec![
                json!({"id":"root","component":"Button","action":{"functionCall":{"@call":"openUrl","args":{"url":"file:///x"}}}}),
            ],
            model: json!({}),
            status: Status::Ready,
        };
        assert!(s.compile().action(0, &s.model).is_none());
        s.components[0]["action"]["functionCall"]["args"]["url"] = json!("https://agentrq.com");
        assert!(matches!(
            s.compile().action(0, &s.model),
            Some(Action::Link(_))
        ));
    }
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
    fn format_string_substitutes_once_and_is_bounded() {
        let model = json!({"a":"${/b}${/b}","b":"${/c}","c":"x","big":"y".repeat(10_000)});
        let format = |value: &str| {
            resolve(
                &json!({"@call":"formatString","args":{"value":value}}),
                &model,
                "",
            )
        };
        assert_eq!(
            format("${/a}|${/b}|${/missing}|${/c"),
            "${/b}${/b}|${/c}|${/missing}|${/c"
        );
        let long = format(&"${/big}".repeat(1_000));
        assert!(long.as_str().unwrap().len() <= super::MAX_FORMATTED);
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

#[::core::prelude::v1::test]
fn a_card_that_says_the_message_stands_alone() {
    let surface = Surface {
        id: "s".into(),
        components: vec![json!({"component": "Text", "text": "## Which way, then?"})],
        model: json!({"note": ["Half", "up"]}),
        status: Status::default(),
    };
    for said in ["", "which way then", "Then? Half up."] {
        assert!(surface.shows(said), "{said}");
    }
    assert!(!surface.shows("Which way should I round?"));
    assert!(!surface.shows("hich way"));
}
