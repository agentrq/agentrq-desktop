// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Render the server's form questions with the same native inputs as a card.
//! The wire format for a form answer is an object of typed properties.
use content::card::{Status, Surface};
use serde_json::{Value, json};

pub fn deadline(m: &crate::model::Message) -> Option<i64> {
    if m.metadata["type"] != "elicitation_request" || m.metadata["status"] != "pending" {
        return None;
    }
    m.metadata["expiresAt"]
        .as_str()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|at| at.timestamp_millis())
        .or_else(|| m.created.map(|at| at.timestamp_millis() + 3_600_000))
}

pub fn expired(m: &crate::model::Message) -> bool {
    deadline(m).is_some_and(|at| chrono::Utc::now().timestamp_millis() >= at)
}

pub fn outcome(meta: &Value) -> Option<String> {
    if meta["type"] != "elicitation_request" {
        return None;
    }
    Some(match meta["status"].as_str()? {
        "pending" => return None,
        "accept" => "Answered".into(),
        "decline" => "Declined".into(),
        _ if meta["taskClosed"].as_str().is_some_and(|s| !s.is_empty()) => format!(
            "Cancelled: the task was {}",
            meta["taskClosed"].as_str().unwrap()
        ),
        _ if meta["mode"] == "form" => "Not answered in time — the agent stopped waiting".into(),
        _ => "Cancelled".into(),
    })
}

#[test]
fn stale_questions_and_closed_tasks() {
    let mut m = crate::model::Message {
        metadata: json!({"type":"elicitation_request","status":"pending","mode":"form"}),
        created: chrono::DateTime::parse_from_rfc3339("1970-01-01T00:00:00Z").ok(),
        ..Default::default()
    };
    assert_eq!(deadline(&m), Some(3600000));
    assert!(expired(&m));
    assert!(outcome(&m.metadata).is_none());
    m.metadata["expiresAt"] = json!("1970-01-01T00:00:01Z");
    assert_eq!(deadline(&m), Some(1000));
    m.metadata["status"] = json!("cancel");
    assert!(!expired(&m));
    assert!(
        outcome(&m.metadata)
            .unwrap()
            .starts_with("Not answered in time")
    );
    m.metadata["taskClosed"] = json!("rejected");
    assert_eq!(
        outcome(&m.metadata).unwrap(),
        "Cancelled: the task was rejected"
    );
    m.metadata["status"] = json!("accept");
    assert_eq!(outcome(&m.metadata).unwrap(), "Answered");
    m.metadata["status"] = json!("decline");
    assert_eq!(outcome(&m.metadata).unwrap(), "Declined");
    m.metadata["type"] = json!("other");
    assert!(outcome(&m.metadata).is_none());
}

fn display_answer(value: &Value) -> String {
    match value {
        Value::Array(a) if a.is_empty() => "(none)".into(),
        Value::Array(a) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v.to_string())
            })
            .collect::<Vec<_>>()
            .join(", "),
        Value::Bool(true) => "Yes".into(),
        Value::Bool(false) => "No".into(),
        Value::String(s) if !s.is_empty() => s.clone(),
        Value::String(_) | Value::Null => "(empty)".into(),
        _ => value.to_string(),
    }
}

/// Closed forms show the values the server accepted, never the local input model.
pub fn answer_rows(meta: &Value) -> Vec<(String, Option<String>)> {
    if meta["mode"] == "a2ui" || meta["type"] != "elicitation_request" {
        return vec![];
    }
    let fields = &meta["requestedSchema"]["properties"];
    let accepted = meta["status"] == "accept";
    let rows = if accepted {
        &meta["content"]
    } else if meta["mode"] == "form"
        && meta["status"] == "cancel"
        && meta["taskClosed"].as_str().is_none_or(str::is_empty)
    {
        fields
    } else {
        return vec![];
    };
    rows.as_object()
        .into_iter()
        .flatten()
        .map(|(key, value)| {
            let label = fields[key]["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(key);
            (label.to_owned(), accepted.then(|| display_answer(value)))
        })
        .collect()
}

#[test]
fn submitted_and_missed_questions_use_their_own_fields() {
    let mut meta = json!({"mode":"form","type":"elicitation_request","status":"accept",
       "requestedSchema":{"properties":{"camera":{"title":"Camera"},"owner":{}}},
       "content":{"camera":"rear"}});
    assert_eq!(answer_rows(&meta), [("Camera".into(), Some("rear".into()))]);
    for (value, text) in [
        (json!([]), "(none)"),
        (json!(["a", 2]), "a, 2"),
        (json!(true), "Yes"),
        (json!(false), "No"),
        (json!(null), "(empty)"),
        (json!(""), "(empty)"),
        (json!(5), "5"),
    ] {
        assert_eq!(display_answer(&value), text);
    }
    meta["status"] = json!("cancel");
    assert_eq!(
        answer_rows(&meta),
        [("Camera".into(), None), ("owner".into(), None)]
    );
    meta["taskClosed"] = json!("rejected");
    assert!(answer_rows(&meta).is_empty());
    meta["status"] = json!("accept");
    meta["mode"] = json!("a2ui");
    assert!(answer_rows(&meta).is_empty());
}

fn options(field: &Value) -> Vec<Value> {
    let schema = if field["type"] == "array" {
        &field["items"]
    } else {
        field
    };
    ["enum", "oneOf", "anyOf"]
        .iter()
        .find_map(|k| schema[k].as_array())
        .into_iter()
        .flatten()
        .map(|entry| {
            let value = entry.get("const").unwrap_or(entry);
            let label = entry["title"]
                .as_str()
                .or_else(|| value.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| value.to_string());
            json!({"value":value,"label":label,"description":entry["description"]})
        })
        .collect()
}

pub fn form(meta: &Value) -> Option<Surface> {
    if meta["type"] != "elicitation_request"
        || meta["mode"] != "form"
        || meta["status"] != "pending"
    {
        return None;
    }
    let fields = meta["requestedSchema"]["properties"].as_object()?;
    if fields.len() > 95 {
        return None;
    }
    let mut model = json!({});
    let mut components = vec![];
    let mut children = vec![];
    for (i, (key, field)) in fields.iter().enumerate() {
        let title = field["title"].as_str().unwrap_or(key);
        let label = if meta["requestedSchema"]["required"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|v| v == key))
        {
            format!("{title}*")
        } else {
            title.to_owned()
        };
        let id = format!("field-{i}");
        let path = format!("/{}", key.replace('~', "~0").replace('/', "~1"));
        let choices = options(field);
        let mut input =
            json!({"component":"TextField","id":id,"label":label,"value":{"@path":path}});
        let mut initial = field["default"].clone();
        if !choices.is_empty() {
            input["component"] = json!("ChoicePicker");
            input["options"] = json!(choices);
            if field["type"] == "array" {
                input["variant"] = json!("multipleSelection");
            }
            if !initial.is_array() {
                initial = if initial.is_null() {
                    json!([])
                } else {
                    json!([initial])
                };
            }
        } else if field["type"] == "boolean" {
            input["component"] = json!("CheckBox");
            input["heading"] = json!(label);
            input["label"] = json!("Yes");
            initial = json!(initial.as_bool().unwrap_or_default())
        } else if let Some(format @ ("date" | "date-time")) = field["format"].as_str() {
            input["component"] = json!("DateTimeInput");
            input["enableDate"] = json!(true);
            input["enableTime"] = json!(format == "date-time");
        }
        if !initial.is_null() {
            model[key] = initial;
        }
        if let Some(help) = field["description"].as_str() {
            input["help"] = json!(help);
        }
        components.push(input);
        children.push(id);
    }
    components.push(json!({"id":"root","component":"Column","children":children}));
    Some(Surface {
        id: meta["requestId"].as_str()?.into(),
        components,
        model,
        status: Status::Ready,
    })
}

pub fn answer(meta: &Value, model: &Value) -> Result<Value, String> {
    let schema = &meta["requestedSchema"];
    let mut out = json!({});
    for (key, field) in schema["properties"].as_object().ok_or("Invalid question")? {
        let label = field["title"].as_str().unwrap_or(key);
        let mut value = &model[key];
        if field["type"] != "array" && value.is_array() {
            value = &value[0]
        }
        if value.is_null() || value == "" || value.as_array().is_some_and(Vec::is_empty) {
            if schema["required"]
                .as_array()
                .is_some_and(|keys| keys.iter().any(|k| k == key))
            {
                return Err(format!("Enter a value for {label}."));
            }
            continue;
        }
        out[key] = match (field["type"].as_str(), value.as_str()) {
            (Some("number" | "integer"), Some(v)) => {
                let n: Value = serde_json::from_str(v.trim())
                    .map_err(|_| format!("Enter a number for {label}."))?;
                if !n.is_number() || (field["type"] == "integer" && !n.is_i64() && !n.is_u64()) {
                    return Err(format!("Invalid number for {label}."));
                }
                n
            }
            _ => value.clone(),
        };
    }
    Ok(out)
}

#[test]
fn form_keeps_types_and_escaped_field_names() {
    let meta = json!({"type":"elicitation_request","requestId":"r","mode":"form","status":"pending",
        "requestedSchema":{"required":["count"],"properties":{"count":{"type":"integer"},"a/b":{"type":"boolean"},
        "pick":{"enum":["one","two"]},"many":{"type":"array","items":{"oneOf":[{"const":"red","title":"Red"}]}}}}});
    let mut surface = form(&meta).unwrap();
    assert!(
        surface
            .components
            .iter()
            .any(|field| field["label"] == "count*")
    );
    assert!(answer(&meta, &surface.model).is_err());
    super::records::assign(&mut surface.model, "/a~1b", json!(true));
    surface.model["count"] = json!("2.4");
    assert!(answer(&meta, &surface.model).is_err());
    surface.model["count"] = json!("2");
    surface.model["pick"] = json!(["one"]);
    surface.model["many"] = json!(["red"]);
    assert_eq!(
        answer(&meta, &surface.model).unwrap(),
        json!({"count":2,"a/b":true,"pick":"one","many":["red"]})
    );
    assert!(form(&json!({"mode":"url"})).is_none());
}

#[test]
fn a_question_draws_dates_and_help_as_its_fields_do() {
    let meta = json!({"type":"elicitation_request","requestId":"r","mode":"form","status":"pending",
        "requestedSchema":{"properties":{
            "at":{"type":"string","format":"date-time","description":"When to deploy"},
            "day":{"type":"string","format":"date"},
            "ok":{"type":"boolean","title":"Go"},
            "pick":{"oneOf":[{"const":"a","title":"A","description":"The first"}]}}}});
    let form = form(&meta).unwrap();
    let field = |key: &str| {
        let path = format!("/{key}");
        form.components
            .iter()
            .find(|c| c["value"]["@path"] == path.as_str())
            .unwrap()
    };
    assert_eq!(field("at")["component"], "DateTimeInput");
    assert_eq!(field("at")["enableTime"], true);
    assert_eq!(field("at")["help"], "When to deploy");
    assert_eq!(field("day")["component"], "DateTimeInput");
    assert_eq!(field("day")["enableTime"], false);
    assert_eq!(field("ok")["heading"], "Go");
    assert_eq!(field("ok")["label"], "Yes");
    assert_eq!(field("pick")["options"][0]["description"], "The first");
    assert_eq!(
        answer(&meta, &json!({"at":"2027-01-04T09:00","day":"2027-01-04"})).unwrap(),
        json!({"at":"2027-01-04T09:00","day":"2027-01-04"})
    );
}
