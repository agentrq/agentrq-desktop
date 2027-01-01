// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Composer-only editing. Plain text areas leave indentation to the user.
use super::Buffer;

fn in_fence(before: &str) -> bool {
    let mut fence: Option<(char, usize)> = None;
    for line in before.lines() {
        let line = line.trim_start();
        let Some(c @ ('`' | '~')) = line.chars().next() else {
            continue;
        };
        let n = line.chars().take_while(|v| *v == c).count();
        if let Some((marker, len)) = fence {
            if marker == c && n >= len && line[n..].trim().is_empty() {
                fence = None
            }
        } else if n >= 3 {
            fence = Some((c, n))
        }
    }
    fence.is_some()
}

fn list_marker(line: &str) -> Option<(String, &str)> {
    let (marker, body) = line.split_once(' ')?;
    let next = match marker {
        "-" | "*" | "+" => marker.to_owned(),
        _ => {
            let number = marker.strip_suffix(['.', ')'])?;
            if number.is_empty() || !number.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let n = number.parse::<u64>().ok()?.checked_add(1)?;
            format!("{n}{}", &marker[number.len()..])
        }
    };
    for task in ["[ ] ", "[x] ", "[X] "] {
        if let Some(body) = body.strip_prefix(task) {
            return Some((format!("{next} [ ] "), body));
        }
    }
    Some((format!("{next} "), body))
}

impl Buffer {
    pub(super) fn newline(&mut self) {
        let range = self.current.selection();
        let before = &self.current.text[..range.start];
        let line = before.rsplit('\n').next().unwrap();
        let body = line.trim_start_matches([' ', '\t']);
        let indent = &line[..line.len() - body.len()];
        let mut next = String::from("\n");
        if in_fence(before) {
            next.push_str(indent)
        } else if let Some((marker, rest)) = list_marker(body) {
            if rest.trim().is_empty()
                && self.current.text[range.end..]
                    .split('\n')
                    .next()
                    .unwrap()
                    .trim()
                    .is_empty()
            {
                self.edit(Some(range.start - body.len()..range.end), "");
                return;
            }
            next.push_str(indent);
            next.push_str(&marker);
        }
        self.edit(None, &next);
    }
    pub(super) fn code_tab(&mut self, back: bool) -> bool {
        let range = self.current.selection();
        let text = &self.current.text;
        let start = text[..range.start].rfind('\n').map_or(0, |n| n + 1);
        if !in_fence(&text[..start]) {
            return false;
        }
        if range.is_empty() && !back {
            self.edit(None, "\t");
            return true;
        }
        let end = if !range.is_empty() && text[..range.end].ends_with('\n') {
            range.end - 1
        } else {
            range.end
        };
        let lines = &text[start..end];
        let indent = |s: &str| {
            if back {
                s.strip_prefix('\t')
                    .or_else(|| s.strip_prefix("    "))
                    .or_else(|| s.strip_prefix("  "))
                    .or_else(|| s.strip_prefix(' '))
                    .unwrap_or(s)
                    .to_owned()
            } else {
                format!("\t{s}")
            }
        };
        let replacement = lines.split('\n').map(indent).collect::<Vec<_>>().join("\n");
        if lines != replacement {
            let a = if back {
                range
                    .start
                    .saturating_sub(
                        lines.lines().next().unwrap_or("").len()
                            - replacement.split('\n').next().unwrap().len(),
                    )
                    .max(start)
            } else {
                range.start + 1
            };
            let b = start + replacement.len() + (range.end - end);
            let reversed = self.current.anchor > self.current.cursor;
            self.edit(Some(start..end), &replacement);
            (self.current.anchor, self.current.cursor) = if reversed { (b, a) } else { (a, b) };
        }
        true
    }
}

#[test]
fn list_and_code_continuation() {
    for (before, after) in [
        ("plain", "plain\n"),
        ("  - one", "  - one\n  - "),
        ("* [x] done", "* [x] done\n* [ ] "),
        ("9. nine", "9. nine\n10. "),
        ("1) start", "1) start\n2) "),
        ("x. text", "x. text\n"),
        ("- item\n- ", "- item\n"),
        ("```sh\n  - flag", "```sh\n  - flag\n  "),
        ("~~~\n  abc\n~~~", "~~~\n  abc\n~~~\n"),
    ] {
        let mut b = Buffer::default();
        b.edit(None, before);
        b.newline();
        assert_eq!(b.current.text, after);
        b.history(false);
        assert_eq!(b.current.text, before);
    }
}
#[test]
fn code_indents_and_restores_backward_selection() {
    let mut b = Buffer::default();
    assert!(!b.code_tab(false));
    b.edit(None, "```\na\nb\n");
    b.current.cursor = 4;
    assert!(b.code_tab(false));
    assert_eq!(b.current.text, "```\n\ta\n\tb\n");
    assert_eq!(b.current.selection(), 5..10);
    assert!(b.code_tab(true));
    assert_eq!(b.current.text, "```\na\nb\n");
    assert_eq!((b.current.anchor, b.current.cursor), (8, 4));
    b.current.cursor = 8;
    assert!(b.code_tab(false));
    assert!(b.current.text.ends_with('\t'));
}
