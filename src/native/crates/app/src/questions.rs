// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Render the server's form questions with the same native inputs as a card.
//! The wire format for a form answer is an object of typed properties.
use content::card::{Status, Surface};
use serde_json::{Value, json};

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
            json!({"value":value,"label":label})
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
        let label = field["title"].as_str().unwrap_or(key);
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
            initial = json!(initial.as_bool().unwrap_or_default())
        }
        if !initial.is_null() {
            model[key] = initial;
        }
        components.push(input);
        children.push(id);
        if let Some(help) = field["description"].as_str() {
            let id = format!("help-{i}");
            components.push(json!({"id":id,"component":"Text","text":help}));
            children.push(id);
        }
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
