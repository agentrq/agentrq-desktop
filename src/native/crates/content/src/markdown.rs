// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Markdown parsing with incremental updates for streaming messages.
use pulldown_cmark::{CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

/// Formatting and optional destination of an inline span.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Style {
    pub colors: Option<[u32; 2]>,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub mono: bool,
    pub inline: bool,
    pub link: Option<String>,
}
/// Display text with byte ranges for each styled span.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub text: String,
    pub runs: Vec<(Range<usize>, Style)>,
}
impl Line {
    pub(crate) fn push(&mut self, s: &str, style: &Style) {
        if s.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(s);
        self.runs.push((start..self.text.len(), style.clone()))
    }
    pub(super) fn list_item(&self) -> Option<(Line, Line)> {
        let (first, rest) = self.runs.split_first()?;
        let marker = &self.text[first.0.clone()];
        if !matches!(marker, "- " | "☑ " | "☐ ")
            && !marker
                .strip_suffix(". ")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
        {
            return None;
        }
        let mut body = Line::default();
        for (r, s) in rest {
            body.push(&self.text[r.clone()], s)
        }
        Some((Line::plain(marker), body))
    }
    fn prose(&mut self, text: &str, style: &Style) {
        // Match the pinned GFM reader's bare addresses. Explicit links and
        // code already have their own targets and must never be linked again.
        static ADDRESS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(concat!(
                r#"\b(?:(?i:https?://)|www\.)[a-zA-Z0-9-][^\s<>"'`]*"#,
                r"|[a-zA-Z0-9._+-]+@[a-zA-Z0-9_-]+(?:\.[a-zA-Z0-9_-]*[a-zA-Z0-9])+\b",
            ))
            .expect("static address pattern")
        });
        if style.link.is_some()
            || style.mono
            || !(text.contains("://") || text.contains("www.") || text.contains('@'))
        {
            return self.push(text, style);
        }
        let mut start = 0;
        for found in ADDRESS.find_iter(text) {
            let mut label = found
                .as_str()
                .trim_end_matches(['.', ',', ':', ';', '!', '?', '*', '_', '~']);
            let extra = label
                .matches(')')
                .count()
                .saturating_sub(label.matches('(').count());
            let remove = extra.min(label.len() - label.trim_end_matches(')').len());
            label = &label[..label.len() - remove];
            let href = if label.contains("://") {
                label.to_owned()
            } else if label.starts_with("www.") {
                format!("http://{label}")
            } else {
                format!("mailto:{label}")
            };
            self.push(&text[start..found.start()], style);
            self.push(
                label,
                &Style {
                    link: Some(href),
                    ..style.clone()
                },
            );
            start = found.start() + label.len();
        }
        self.push(&text[start..], style);
    }
    /// Build an unformatted line without parsing Markdown.
    pub fn plain(s: &str) -> Self {
        let mut line = Self::default();
        line.push(s, &Style::default());
        line
    }
}
/// Block layout and data specific to that layout.
#[derive(Debug, PartialEq, Default)]
pub enum Kind {
    #[default]
    Body,
    Heading(u8),
    Rule,
    Image(String),
    Code(String),
    Table(Vec<Vec<Line>>),
}
/// A parsed block with its indentation and quote depth.
#[derive(Debug, Default, PartialEq)]
pub struct Block {
    /// A complete, supported diagram fence that can be previewed inline.
    pub diagram: bool,
    pub formatted: Option<Line>,
    pub kind: Kind,
    pub line: Line,
    pub indent: usize,
    pub quote: usize,
}
/// A Markdown snapshot whose unchanged blocks can be reused on update.
#[derive(Clone, Default, Debug)]
pub struct Document {
    /// Kept by `update`, so a selection stays on the document it was made in.
    pub(crate) id: u64,
    source: Arc<str>,
    // Source starts are shared by all children of a top-level list, quote or table.
    pub blocks: Vec<(usize, Arc<Block>)>,
}
impl Document {
    fn next_id() -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }
    pub(crate) fn single(block: Block) -> Self {
        Self {
            id: Self::next_id(),
            source: Arc::default(),
            blocks: vec![(0, Arc::new(block))],
        }
    }
    /// Parse a new Markdown document.
    pub fn parse(source: &str) -> Self {
        Self::default().update(source)
    }
    /// Stream snapshots append to the last open construct. Reference definitions
    /// can affect earlier links, so invalidate those snapshots conservatively.
    pub fn update(&self, source: &str) -> Self {
        self.parse_with_breaks(source, true)
    }
    pub(crate) fn parse_with_breaks(&self, source: &str, breaks: bool) -> Self {
        self.parse_links(source, breaks, &|_, _| None)
    }
    /// Allow a skill reader to resolve local links and known inline filenames.
    /// The normal URI allowlist still applies to every resolved destination.
    pub fn with_local_links(source: &str, resolve: impl Fn(&str, bool) -> Option<String>) -> Self {
        Self::default().parse_links(source, true, &resolve)
    }
    /// Pano mounts its equation renderer over fenced math only. Dollar
    /// signs in prose (including prices) remain part of the paragraph.
    pub fn update_pano(&self, source: &str) -> Self {
        self.update(source)
    }
    fn parse_links(
        &self,
        source: &str,
        breaks: bool,
        resolve: &dyn Fn(&str, bool) -> Option<String>,
    ) -> Self {
        if source == &*self.source {
            return self.clone();
        }
        let mut start = 0;
        if source.starts_with(&*self.source) && !source.contains("]:") {
            start = self.blocks.last().map_or(0, |b| b.0);
            if start > 0 && !source[..start].ends_with('\n') {
                start = source[..start].rfind('\n').map_or(0, |i| i + 1);
            }
        }
        let keep = self.blocks.partition_point(|b| b.0 < start);
        let mut blocks = Vec::with_capacity(keep + 1);
        blocks.extend_from_slice(&self.blocks[..keep]);
        let mut block = Block::default();
        let mut lists: Vec<Option<u64>> = vec![];
        let mut style = Style::default();
        let (mut depth, mut origin, mut quote) = (0usize, start, 0usize);
        let mut cells = vec![];
        let mut image = false;
        let flush = |b: &mut Block, at, blocks: &mut Vec<_>| {
            if !b.line.text.is_empty() || b.kind != Kind::Body {
                blocks.push((at, Arc::new(std::mem::take(b))));
            }
        };
        // An underscore, escape or entity can split one bare address into
        // several text events. Keep offsets for incremental reparsing.
        let events = Parser::new_ext(
            &source[start..],
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
        )
        .into_offset_iter();
        for (e, r) in pulldown_cmark::TextMergeWithOffset::new(events) {
            if depth == 0 {
                origin = start + r.start
            }
            if matches!(e, Event::Start(_)) {
                depth += 1
            }
            if matches!(e, Event::End(_)) {
                depth -= 1
            }
            block.quote = quote;
            block.indent = lists.len();
            match e {
                Event::Start(Tag::Paragraph) if depth == 1 => {
                    // Preserve the leading spaces in the message's selectable text.
                    let before = &source[start..origin];
                    let indent = before.rsplit('\n').next().unwrap_or_default();
                    if !indent.is_empty() && indent.bytes().all(|b| b == b' ') {
                        block.line.push(indent, &style);
                    }
                }
                Event::Start(Tag::Heading { level, .. }) => block.kind = Kind::Heading(level as u8),
                Event::Start(Tag::BlockQuote(_)) => {
                    flush(&mut block, origin, &mut blocks);
                    quote += 1
                }
                Event::End(TagEnd::BlockQuote(_)) => {
                    flush(&mut block, origin, &mut blocks);
                    quote -= 1
                }
                Event::Start(Tag::List(n)) => {
                    flush(&mut block, origin, &mut blocks);
                    lists.push(n)
                }
                Event::End(TagEnd::List(_)) => {
                    lists.pop();
                }
                Event::Start(Tag::Item) => {
                    if let Some(Some(n)) = lists.last_mut() {
                        block.line.push(&format!("{n}. "), &style);
                        *n = n.saturating_add(1)
                    } else {
                        block.line.push("- ", &style)
                    }
                }
                Event::TaskListMarker(done) => {
                    // The checkbox replaces the bullet. Keep ordered list numbers.
                    if block.line.text == "- " {
                        block.line = Line::default();
                    }
                    block.line.push(if done { "☑ " } else { "☐ " }, &style)
                }
                Event::Start(Tag::Strong) => style.bold = true,
                Event::End(TagEnd::Strong) => style.bold = false,
                Event::Start(Tag::Emphasis) => style.italic = true,
                Event::End(TagEnd::Emphasis) => style.italic = false,
                Event::Start(Tag::Strikethrough) => style.strike = true,
                Event::End(TagEnd::Strikethrough) => style.strike = false,
                Event::Start(Tag::Link {
                    link_type: LinkType::Email,
                    dest_url,
                    ..
                }) => style.link = Some(format!("mailto:{dest_url}")),
                Event::Start(Tag::Link { dest_url, .. }) => {
                    style.link = task_path(&dest_url)
                        .then(|| dest_url.to_string())
                        .or_else(|| target(&dest_url))
                        .or_else(|| resolve(&dest_url, false).and_then(|v| target(&v)))
                }
                Event::End(TagEnd::Link) => style.link = None,
                Event::Start(Tag::Image { dest_url, .. }) => {
                    if !matches!(block.kind, Kind::Table(_)) {
                        flush(&mut block, origin, &mut blocks);
                        block.kind = Kind::Image(dest_url.into_string());
                        image = true
                    }
                }
                Event::End(TagEnd::Image) if image => {
                    image = false;
                    flush(&mut block, origin, &mut blocks)
                }
                Event::Start(Tag::Table(_)) => block.kind = Kind::Table(vec![]),
                Event::End(TagEnd::TableCell) => cells.push(std::mem::take(&mut block.line)),
                Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                    if let Kind::Table(rows) = &mut block.kind {
                        rows.push(std::mem::take(&mut cells))
                    }
                }
                Event::Start(Tag::CodeBlock(lang)) => {
                    flush(&mut block, origin, &mut blocks);
                    block.kind = Kind::Code(match lang {
                        CodeBlockKind::Fenced(s) => {
                            s.split_whitespace().next().unwrap_or("").to_lowercase()
                        }
                        _ => String::new(),
                    });
                    style.mono = true
                }
                Event::End(TagEnd::CodeBlock) => {
                    style.mono = false;
                    if let Kind::Code(lang) = &mut block.kind {
                        let mut text = block
                            .line
                            .text
                            .strip_suffix('\n')
                            .unwrap_or(&block.line.text);
                        if lang.is_empty()
                            && source[..start + r.start].ends_with('\t')
                            && let Some((format, body)) = tab_diagram(text)
                        {
                            *lang = format;
                            text = body;
                            block.diagram = true;
                        } else {
                            block.diagram =
                                diagram_fence(lang, &source[start + r.start..start + r.end], text);
                        }
                        block.formatted = crate::code::pretty(lang, text);
                        block.line = crate::code::highlight(lang, text);
                    }
                    flush(&mut block, origin, &mut blocks)
                }
                Event::Text(s) => block.line.prose(&s, &style),
                Event::InlineHtml(s) => block.line.push(&s, &style),
                Event::Html(s) => {
                    // Block events include the source line ending. It separates
                    // lines within a literal block, not the following paragraph.
                    if !block.line.text.is_empty() {
                        block.line.push("\n", &style);
                    }
                    block.line.push(s.trim_end_matches(['\n', '\r']), &style)
                }
                Event::Code(s) => block.line.push(
                    &s,
                    &Style {
                        mono: true,
                        inline: true,
                        link: style
                            .link
                            .clone()
                            .or_else(|| resolve(&s, true).and_then(|v| target(&v))),
                        ..style.clone()
                    },
                ),
                Event::SoftBreak if !breaks => block.line.push(" ", &style),
                Event::SoftBreak | Event::HardBreak => block.line.push("\n", &style),
                Event::Rule => block.kind = Kind::Rule,
                Event::End(TagEnd::Item | TagEnd::Paragraph | TagEnd::Heading(_)) => {
                    flush(&mut block, origin, &mut blocks)
                }
                _ => {}
            }
            if depth == 0 {
                flush(&mut block, origin, &mut blocks)
            }
        }
        Self {
            id: match self.id {
                0 => Self::next_id(),
                id => id,
            },
            source: source.into(),
            blocks,
        }
    }
    /// Update a streaming snapshot on the background executor.
    pub fn background(&self, source: String, cx: &gpui::App) -> gpui::Task<Self> {
        let old = self.clone();
        cx.background_executor()
            .spawn(async move { old.update(&source) })
    }
}

// CommonMark strips a leading tab as code indentation. Recognize a diagram
// when the resulting code is itself one complete backtick fence.
fn tab_diagram(text: &str) -> Option<(String, &str)> {
    let (open, rest) = text.split_once('\n')?;
    let (body, _) = rest.rsplit_once('\n')?;
    let format = open.trim_start_matches('`').trim().to_ascii_lowercase();
    if !diagram_fence(&format, text, body)
        || body.lines().any(|line| line.trim().starts_with("```"))
    {
        return None;
    }
    Some((format, body))
}

// The Markdown parser also ends code blocks at EOF. Wait for the closing
// backticks before drawing a streamed message, and keep refused blocks copyable.
fn diagram_fence(lang: &str, fence: &str, text: &str) -> bool {
    if !matches!(lang, "mermaid" | "math") || text.trim().is_empty() {
        return false;
    }
    let Some((open, rest)) = fence.split_once('\n') else {
        return false;
    };
    let info = open.trim_start_matches('`');
    let width = open.len() - info.len();
    let close = rest.rsplit('\n').next().unwrap().trim_matches([' ', '\t']);
    if width < 3
        || !info.trim().eq_ignore_ascii_case(lang)
        || close.len() < width
        || !close.bytes().all(|b| b == b'`')
        || text.encode_utf16().count() > 20_000
    {
        return false;
    }
    static INIT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)%%\s*\{\s*init\s*:").unwrap());
    lang == "math" || (text.split('\n').count() <= 400 && !INIT.is_match(text))
}

#[test]
fn diagram_limits_match_the_web_reader() {
    for lang in ["math", "mermaid"] {
        let fence = format!("```{lang}\nx\n```");
        assert!(diagram_fence(lang, &fence, &"😀".repeat(10_000)));
        assert!(!diagram_fence(lang, &fence, &"😀".repeat(10_001)));
        assert!(diagram_fence(lang, &fence, &"x\n".repeat(399)));
        assert_eq!(
            diagram_fence(lang, &fence, &"x\n".repeat(400)),
            lang == "math"
        );
    }
}

/// Explicit task routes in Markdown are local to the active profile.
/// Do not treat relative files, API paths or network paths as task links.
pub fn task_path(path: &str) -> bool {
    static ROUTE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^/(?:teams/[A-Za-z0-9_-]+/)?(?:workspaces/[A-Za-z0-9_-]+/tasks|tasks/[A-Za-z0-9_-]+/[A-Za-z0-9_-]+)/[A-Za-z0-9_-]+$").unwrap()
    });
    let route = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/');
    !route.ends_with("/new") && ROUTE.is_match(route)
}

#[test]
fn only_explicit_local_task_paths_are_linked() {
    for path in [
        "/workspaces/w/tasks/t",
        "/tasks/active/w/t?tab=chat",
        "/teams/red/workspaces/w/tasks/t#message",
    ] {
        assert!(task_path(path));
        let d = Document::parse(&format!("[label]({path})"));
        assert_eq!(d.blocks[0].1.line.runs[0].1.link.as_deref(), Some(path));
    }
    for path in [
        "//example.org/tasks/w/t",
        "/workspaces/w/tasks/new",
        "/tasks/active/../t",
        "/api/tasks/w/t",
        "guide.md",
    ] {
        assert!(!task_path(path));
    }
}

pub(crate) fn target(s: &str) -> Option<String> {
    matches!(
        s.split_once(':')?.0.to_ascii_lowercase().as_str(),
        "http" | "https" | "mailto" | "tel" | "sms" | "memory" | "skill" | "file" | "attachment"
    )
    .then(|| s.to_owned())
}
#[test]
fn streaming() {
    let a = Document::parse("# Head\n\n- [x] one\n- tw");
    let next = "# Head\n\n- [x] one\n- two\n\n> ok";
    let b = a.update(next);
    assert!(Arc::ptr_eq(&a.blocks[0].1, &b.blocks[0].1));
    assert_eq!(b.blocks, Document::parse(next).blocks);
    assert_eq!(b.blocks[1].1.line.text, "☑ one");
    assert_eq!(b.blocks[3].1.quote, 1);
    assert_eq!(b.update("short").blocks, Document::parse("short").blocks)
}
#[test]
fn rich() {
    let d = Document::parse(
        "**a**\nb [c](https://a) `d`\n\n|x|y|\n|-|-|\n|1|2|\n\n![alt](attachment:f)",
    );
    assert_eq!(d.blocks[0].1.line.text, "a\nb c d");
    assert!(d.blocks[0].1.line.runs[0].1.bold);
    assert!(matches!(&d.blocks[1].1.kind,Kind::Table(r) if r[1][1].text=="2"));
    assert!(matches!(&d.blocks[2].1.kind,Kind::Image(s) if s=="attachment:f"));
    assert!(target("javascript:x").is_none());
}

#[test]
fn formula_source() {
    let d = Document::parse("before $x^2$ after\n\n```mermaid\nA --> B\n```");
    assert_eq!(d.blocks.len(), 2);
    assert_eq!(d.blocks[0].1.line.text, "before $x^2$ after");
    assert!(matches!(&d.blocks[1].1.kind,Kind::Code(lang) if lang=="mermaid"));
    assert_eq!(d.blocks[1].1.line.text, "A --> B");
}

#[test]
fn stream_matches_full_parse() {
    let text = "   # Title\n\n  1. start\n  2. test\n\n> result\n\n(https://agentrq.com).";
    let mut doc = Document::default();
    for n in 1..=text.len() {
        doc = doc.update(&text[..n]);
        assert_eq!(doc.blocks, Document::parse(&text[..n]).blocks)
    }
    let last = &doc.blocks.last().unwrap().1.line;
    assert_eq!(last.runs[1].1.link.as_deref(), Some("https://agentrq.com"));
}

#[test]
fn checkboxes_hang_in_place_of_bullets() {
    let source = "- [x] **done**\n  - [ ] next\n- ordinary\n\n1. [x] numbered";
    let doc = Document::default().update_pano(source);
    let (marker, body) = doc.blocks[0].1.line.list_item().unwrap();
    assert_eq!(marker.text, "☑ ");
    assert_eq!(body.text, "done");
    assert!(body.runs[0].1.bold);
    assert_eq!(body.runs[0].0, 0..4);
    let nested = &doc.blocks[1].1;
    assert_eq!(nested.indent, 2);
    assert_eq!(nested.line.list_item().unwrap().0.text, "☐ ");
    assert_eq!(doc.blocks[2].1.line.text, "- ordinary");
    assert_eq!(doc.blocks[3].1.line.text, "1. ☑ numbered");
}

#[test]
fn hanging_markers_preserve_styles_and_offsets() {
    let doc = Document::parse("123. **first** café\n124. next");
    let (m, b) = doc.blocks[0].1.line.list_item().unwrap();
    assert_eq!(m.text, "123. ");
    assert_eq!(b.text, "first café");
    assert!(b.runs[0].1.bold);
    assert_eq!(b.runs[0].0, 0..5);
    assert!(Line::plain("3 blind mice").list_item().is_none());
    assert!(Line::default().list_item().is_none());
}

#[test]
fn local_links_are_opt_in_and_checked() {
    let src = "[note](guide.md) and `guide.md`";
    let count = |d: Document| {
        d.blocks[0]
            .1
            .line
            .runs
            .iter()
            .filter(|(_, s)| s.link.is_some())
            .count()
    };
    assert_eq!(count(Document::parse(src)), 0);
    assert_eq!(
        count(Document::with_local_links(src, |_, _| Some(
            "javascript:x".into()
        ))),
        0
    );
    assert_eq!(
        count(Document::with_local_links(src, |_, _| Some(
            "skill://demo/guide.md".into()
        ))),
        2
    );
}

#[test]
fn math_requires_a_fence() {
    let source = "Cost $5 and $7, $x$ and $$y$$.\n\n```math\nx^2\n```";
    for doc in [
        Document::parse(source),
        Document::default().update_pano(source),
        Document::default().parse_with_breaks(source, false),
    ] {
        assert_eq!(doc.blocks.len(), 2);
        assert_eq!(doc.blocks[0].1.line.text, "Cost $5 and $7, $x$ and $$y$$.");
        assert_eq!(doc.blocks[1].1.kind, Kind::Code("math".into()));
        assert_eq!(doc.blocks[1].1.line.text, "x^2");
    }
}

#[test]
fn prices_stay_in_the_paragraph_while_streaming() {
    let source = "You still pay **$0** on January 14 ($700 minus $700).";
    let partial = Document::parse("You still pay **$0** on January 14 ($7");
    assert_eq!(partial.blocks.len(), 1);
    assert_eq!(
        partial.blocks[0].1.line.text,
        "You still pay $0 on January 14 ($7"
    );
    let doc = partial.update(source);
    assert_eq!(doc.blocks, Document::parse(source).blocks);
    assert_eq!(doc.blocks.len(), 1);
    let block = &doc.blocks[0].1;
    assert_eq!(block.kind, Kind::Body);
    let line = &block.line;
    assert_eq!(
        line.text,
        "You still pay $0 on January 14 ($700 minus $700)."
    );
    assert_eq!(
        line.runs
            .iter()
            .filter(|(_, style)| style.bold)
            .map(|(range, _)| &line.text[range.clone()])
            .collect::<String>(),
        "$0"
    );
}

#[test]
fn dollar_signs_are_literal() {
    for text in [
        "Pay $1",
        "Pay $1 or $2",
        "Pay $1, $2 or $3",
        "Use $$ here and $$ there",
    ] {
        for doc in [
            Document::parse(text),
            Document::with_local_links(text, |_, _| None),
        ] {
            assert_eq!(doc.blocks.len(), 1);
            assert_eq!(doc.blocks[0].1.kind, Kind::Body);
            assert_eq!(doc.blocks[0].1.line.text, text);
        }
    }
}

#[test]
fn prices_in_lists_links_and_tables() {
    let doc =
        Document::parse("- $1 or [$2](https://example.org)\n\n| Price |\n|---|\n| $3 to $4 |");
    assert_eq!(doc.blocks.len(), 2);
    let line = &doc.blocks[0].1.line;
    assert_eq!(line.text, "- $1 or $2");
    assert!(line.runs.iter().any(|(range, style)| style.link.as_deref()
        == Some("https://example.org")
        && &line.text[range.clone()] == "$2"));
    assert!(matches!(&doc.blocks[1].1.kind, Kind::Table(rows) if rows[1][0].text == "$3 to $4"));
}
