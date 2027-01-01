// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The latest context report is folded once per update, outside scrolling.
use super::Message;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Usage {
    pub label: String,
    pub percent: f32,
}

fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',')
        }
        out.push(ch);
    }
    out
}

pub(crate) fn latest(messages: &[Message]) -> Option<Usage> {
    let m = messages
        .iter()
        .rev()
        .find(|m| m.metadata["type"] == "agent_usage")?;
    let meta = &m.metadata;
    if meta["sessionEnded"] == true {
        return None;
    }
    let pair = meta["used"].as_u64().zip(meta["size"].as_u64());
    let pct = meta["percent"]
        .as_f64()
        .or_else(|| {
            pair.filter(|&(_, size)| size > 0)
                .map(|(used, size)| (used as f64 * 100. / size as f64).round())
        })
        .map(|v| v.clamp(0., 100.));
    let mut lines = Vec::new();
    if let Some((used, size)) = pair {
        let share = pct.map(|v| format!(" ({v}%)")).unwrap_or_default();
        lines.push(format!(
            "Context {} / {} tokens{share}",
            grouped(used),
            grouped(size)
        ));
    }
    if let Some(amount) = meta["cost"]["amount"].as_f64() {
        let digits = if amount != 0. && amount.abs() < 0.01 {
            4
        } else {
            2
        };
        let currency = meta["cost"]["currency"].as_str().unwrap_or_default();
        lines.push(
            format!("Session cost {amount:.digits$} {currency}")
                .trim_end()
                .to_owned(),
        );
    }
    let label = if lines.is_empty() {
        m.text.trim().to_owned()
    } else {
        lines.join("\n")
    };
    (!label.is_empty()).then_some(Usage {
        label,
        percent: pct.unwrap_or_default() as f32,
    })
}

#[test]
fn only_the_latest_live_session_has_a_gauge() {
    use serde_json::json;
    let m = |data| Message {
        metadata: data,
        ..Default::default()
    };
    assert_eq!(latest(&[]), None);
    let mut reports = vec![m(
        json!({"type":"agent_usage","used":3200,"size":1000000,"cost":{"amount":0.0013,"currency":"USD"}}),
    )];
    reports.push(Message::default());
    assert_eq!(
        latest(&reports).unwrap().label,
        "Context 3,200 / 1,000,000 tokens (0%)\nSession cost 0.0013 USD"
    );
    reports.push(m(
        json!({"type":"agent_usage","used":216,"size":200,"cost":{"amount":1.3}}),
    ));
    let u = latest(&reports).unwrap();
    assert_eq!(u.percent, 100.);
    assert_eq!(
        u.label,
        "Context 216 / 200 tokens (100%)\nSession cost 1.30"
    );
    reports.push(m(json!({"type":"agent_usage","used":1,"size":0})));
    assert_eq!(latest(&reports).unwrap().label, "Context 1 / 0 tokens");
    reports.push(m(json!({"type":"agent_usage","percent":-2})));
    assert!(latest(&reports).is_none());
    let last = reports.last_mut().unwrap();
    last.text = "Usage unavailable".into();
    assert_eq!(latest(&reports).unwrap().percent, 0.);
    reports.push(m(
        json!({"type":"agent_usage","sessionEnded":true,"used":3,"size":4}),
    ));
    assert_eq!(latest(&reports), None);
}
