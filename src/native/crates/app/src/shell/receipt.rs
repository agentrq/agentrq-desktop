// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! What an answer means to somebody who has left the page that asked for it.
//! Many writes turn a refusal into a reply of their own, to keep it in their
//! form. None of those may be announced as saved.
use serde_json::Value;

/// Why nothing was saved, or None if it was.
pub(crate) fn refused(data: &Value) -> Option<String> {
    // A billing request names what may have happened already, paid or not.
    if let Some(why) = data["failure"].as_str() {
        return Some(why.to_owned());
    }
    let why = ["error", "problem", "refusal"]
        .iter()
        .find_map(|key| data[key].as_str())
        .or_else(|| data.as_str())
        .filter(|why| !why.is_empty());
    if let Some(why) = why {
        return Some(format!("Not saved: {why}"));
    }
    let conflict = data["conflict"] == true
        || data["conflict"].is_string()
        || data["conflicts"].as_object().is_some_and(|c| !c.is_empty());
    if conflict {
        return Some("Not saved: it changed on the server".into());
    }
    (data["gone"] == true).then(|| "Not saved: it is no longer there".into())
}

/// What is still to be done after an answer that is no refusal.
pub(crate) fn unfinished(data: &Value) -> Option<&'static str> {
    if data["payUrl"].as_str().is_some_and(|url| !url.is_empty()) {
        return Some("Your plan changes once you have paid. Open Billing to pay.");
    }
    if data["urlWithToken"].is_string() {
        return Some("Saved. Copy the new address now: it is shown only once.");
    }
    data["skipped"]
        .as_array()
        .is_some_and(|skipped| !skipped.is_empty())
        .then_some("Some of them were skipped. Open the page to see which are there.")
}

#[test]
fn a_refusal_is_never_called_saved() {
    use serde_json::json;
    for (data, said) in [
        (
            json!({"failure":"It may have been paid."}),
            "It may have been paid.",
        ),
        (json!({"error":"No room."}), "Not saved: No room."),
        (json!({"problem":"Expired."}), "Not saved: Expired."),
        (json!({"refusal":"Too large."}), "Not saved: Too large."),
        (json!("Acme: No."), "Not saved: Acme: No."),
        (
            json!({"conflict":true}),
            "Not saved: it changed on the server",
        ),
        (
            json!({"conflict":"title"}),
            "Not saved: it changed on the server",
        ),
        (
            json!({"conflicts":{"Mission":"new"}}),
            "Not saved: it changed on the server",
        ),
        (json!({"gone":true}), "Not saved: it is no longer there"),
    ] {
        assert_eq!(refused(&data).as_deref(), Some(said));
    }
    for saved in [
        json!({}),
        json!(null),
        json!(""),
        json!([]),
        json!({"conflicts":{},"conflict":false,"error":null}),
    ] {
        assert_eq!((refused(&saved), unfinished(&saved)), (None, None));
    }
    for more in [
        json!({"payUrl":"https://pay.test"}),
        json!({"urlWithToken":"https://hook.test"}),
        json!({"skipped":["a"]}),
    ] {
        assert!(refused(&more).is_none() && unfinished(&more).is_some());
    }
}
