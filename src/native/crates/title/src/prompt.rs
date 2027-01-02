// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use regex::Regex;
use std::sync::LazyLock;

pub fn clean(answer: &str) -> String {
    static LABEL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(task\s+)?title:\s*").unwrap());
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}\p{Thai}]").unwrap()
    });
    let line = LABEL.replace(answer.trim().split('\n').next().unwrap_or_default(), "");
    let mut t = line.trim_end_matches('�').trim();
    let quotes = ['"', '\'', '`'];
    if t.len() >= 2 && t.starts_with(quotes) && t.ends_with(&t[..1]) {
        t = &t[1..t.len() - 1]
    }
    if t.starts_with(quotes) && t.matches(&t[..1]).count() % 2 == 1 {
        t = &t[1..]
    }
    if t.ends_with(quotes) && t.matches(&t[t.len() - 1..]).count() % 2 == 1 {
        t = &t[..t.len() - 1]
    }
    let t = t.trim();
    let t = t.strip_suffix('.').unwrap_or(t).trim();
    cut(t.split_whitespace().collect(), 4, " ", |_| true)
        .or_else(|| {
            cut(
                t.split("").filter(|c| !c.is_empty()).collect(),
                6,
                "",
                |s| SCRIPT.is_match(s),
            )
        })
        .unwrap_or_else(|| t.into())
}

fn cut(
    tokens: Vec<&str>,
    max: usize,
    sep: &str,
    eligible: impl Fn(&str) -> bool,
) -> Option<String> {
    let lower: Vec<_> = tokens.iter().map(|s| s.to_lowercase()).collect();
    for i in 0..tokens.len() {
        for k in 1..=max.min(tokens.len() - i) {
            if !tokens[i..i + k].iter().all(|t| eligible(t)) {
                continue;
            }
            let unit = &lower[i..i + k];
            let mut end = i + k;
            while lower[end..].starts_with(unit) {
                end += k;
            }
            let repeats = if k == 1 || sep.is_empty() { 3 } else { 2 };
            if end - i < repeats * k {
                continue;
            }
            let rest = &lower[end..];
            let partial = rest.len() <= k
                && rest.iter().enumerate().all(|(j, t)| {
                    if j + 1 == rest.len() {
                        unit[j].starts_with(t)
                    } else {
                        unit[j] == *t
                    }
                });
            let mut kept = tokens[..i + k].to_vec();
            if !partial {
                kept.extend_from_slice(&tokens[end..]);
            }
            return Some(kept.join(sep));
        }
    }
    None
}

#[test]
fn web_cleanup() {
    for (input, expected) in [
        (" Task Title: 'Reconnect agent.'\nMore", "Reconnect agent"),
        ("Refactor module 'Auth'", "Refactor module 'Auth'"),
        ("“Auth”�", "“Auth”"),
        ("'Rename 'beta' flag'", "Rename 'beta' flag"),
        ("Bump Go'", "Bump Go"),
        ("Plan Bora Bora trip", "Plan Bora Bora trip"),
        ("Fix login login login bug", "Fix login bug"),
        (
            "Teste regra SSO com regra SSO com regra SS",
            "Teste regra SSO com",
        ),
        ("確認確認確認確認確", "確認"),
        ("回帰テストテストテストテスト", "回帰テスト"),
        ("审计日志中的破解猫猫猫猫猫�", "审计日志中的破解猫"),
        ("", ""),
    ] {
        assert_eq!(clean(input), expected)
    }
}
