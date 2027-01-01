// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use crate::model::Message;
use std::collections::HashMap;

const PREFIX: &str = "> Plan step: ";

pub enum Block {
    Markdown(content::Document),
    Step { text: String, done: bool },
}

#[derive(Default)]
pub struct Plan {
    pub blocks: Vec<Block>,
    pub summary: String,
    pub progress: Option<String>,
    pub comments: HashMap<String, Vec<String>>,
    pub earlier: Vec<(String, String)>,
    pub count: usize,
}

fn step(line: &str) -> Option<(&str, bool)> {
    let line = line
        .trim()
        .strip_prefix(['-', '*', '+'])?
        .strip_prefix(char::is_whitespace)?
        .trim_start();
    let done = match line.get(..3)? {
        "[ ]" => false,
        "[X]" | "[x]" => true,
        _ => return None,
    };
    let text = line[3..].strip_prefix(char::is_whitespace)?.trim_start();
    (!text.is_empty()).then_some((text, done))
}

pub fn quote(step: &str, text: &str) -> String {
    format!("{PREFIX}{step}\n\n{}", text.trim())
}

impl Plan {
    pub fn parse(source: &str) -> Self {
        let mut plan = Self::default();
        let mut fenced = false;
        let mut prose = String::new();
        let mut complete = 0;
        let mut total = 0;
        let flush = |blocks: &mut Vec<Block>, prose: &mut String| {
            if !prose.trim().is_empty() {
                blocks.push(Block::Markdown(content::Document::parse(prose.trim())));
            }
            prose.clear();
        };
        for line in source.lines() {
            if line.trim_start().starts_with("~~~") || line.trim_start().starts_with("```") {
                fenced = !fenced;
            }
            if !fenced && let Some((text, done)) = step(line) {
                flush(&mut plan.blocks, &mut prose);
                total += 1;
                complete += usize::from(done);
                if !done && plan.summary.is_empty() {
                    plan.summary = text.into();
                }
                plan.comments.entry(text.into()).or_default();
                plan.blocks.push(Block::Step {
                    text: text.into(),
                    done,
                });
            } else {
                prose.push_str(line);
                prose.push('\n');
            }
        }
        flush(&mut plan.blocks, &mut prose);
        if total > 0 {
            plan.progress = Some(format!("{complete} / {total}"));
            if total == complete {
                plan.summary = "All steps done".into();
            }
        } else if let Some(line) = source.lines().find(|s| !s.trim().is_empty()) {
            plan.summary = line
                .trim_start_matches(|c: char| c.is_whitespace() || "#>*-".contains(c))
                .trim_end()
                .into();
        }
        plan
    }

    pub fn collect(&mut self, messages: &[Message]) {
        self.earlier.clear();
        self.count = 0;
        for group in self.comments.values_mut() {
            group.clear();
        }
        for m in messages.iter().skip(1).filter(|m| m.mine) {
            let Some(body) = m.text.strip_prefix(PREFIX) else {
                continue;
            };
            let (step, text) = body.split_once('\n').unwrap_or((body, ""));
            let step = step.trim();
            if step.is_empty() {
                continue;
            }
            self.count += 1;
            if let Some(group) = self.comments.get_mut(step) {
                group.push(text.trim().into());
            } else {
                self.earlier.push((step.into(), text.trim().into()));
            }
        }
    }
}

#[test]
fn prose_and_fences_do_not_count_as_steps() {
    let plan = Plan::parse(
        "# Review\n* [X] Ready\n  ~~~\n- [ ] code\n~~~\n +  [ ]  Next  \n- [ ] Last\nAfter",
    );
    assert_eq!(plan.progress.as_deref(), Some("1 / 3"));
    assert_eq!(plan.summary, "Next");
    assert_eq!(plan.blocks.len(), 6);
    assert_eq!(Plan::parse("- [x] done").summary, "All steps done");
    let prose =
        Plan::parse("\n ## Heading \n-[ ] missing\n+ [X]missing\n- [é] bad\n```\n- [ ] code\n```");
    assert_eq!(prose.summary, "Heading");
    assert_eq!(prose.progress, None);
    assert_eq!(Plan::parse("").summary, "");
}

#[test]
fn comments_follow_exact_steps_across_revisions() {
    let human = |s: &str| Message {
        mine: true,
        text: s.into(),
        ..Default::default()
    };
    let text = quote("Review", "  Wait\nplease  ");
    assert_eq!(text, "> Plan step: Review\n\nWait\nplease");
    let messages = [
        human(&text),
        human("hello"),
        human("> Plan step:  \nno"),
        Message {
            text: text.clone(),
            ..Default::default()
        },
        human(&text),
        human("> Plan step: Old"),
    ];
    let mut plan = Plan::parse("- [ ] Review");
    plan.collect(&messages);
    plan.collect(&messages);
    assert_eq!(plan.comments["Review"], ["Wait\nplease"]);
    assert_eq!(plan.count, 2);
    assert_eq!(plan.earlier, [("Old".into(), String::new())]);
    let mut updated = Plan::parse("- [x] Old");
    updated.collect(&messages);
    assert_eq!(updated.earlier, [("Review".into(), "Wait\nplease".into())]);
}
