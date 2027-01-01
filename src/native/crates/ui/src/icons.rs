// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Shared artwork from the pinned frontend and its toolbar and navigation paths.
use crate::scale::px;
use crate::theme::{MARK, Palette, Tone};
use gpui::{Svg, prelude::*, rgb, svg};

pub const COPY: &str = r#"<g stroke-width="2"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 01-2-2V4a2 2 0 012-2h9a2 2 0 012 2v1"/></g>"#;
pub const TRIGGER: &str =
    r#"<path stroke-width="1.5" d="M3.75 13.5l10.5-11.25L12 10.5h8.25L9.75 21.75 12 13.5H3.75z"/>"#;
pub const WORKFLOW: &str = r#"<path stroke-width="1.5" d="M7.217 10.907a2.25 2.25 0 100 2.186m0-2.186c.18.324.283.696.283 1.093s-.103.769-.283 1.093m0-2.186l9.566-5.314m-9.566 7.5l9.566 5.314m0 0a2.25 2.25 0 103.935 2.186 2.25 2.25 0 00-3.935-2.186zm0-12.814a2.25 2.25 0 103.933-2.185 2.25 2.25 0 00-3.933 2.185z"/>"#;
pub const STEP: &str = r#"<path stroke-width="1.5" d="M3.75 12h16.5m-16.5 3.75h16.5M3.75 19.5h16.5M5.625 4.5h12.75a1.875 1.875 0 010 3.75H5.625a1.875 1.875 0 010-3.75z"/>"#;
pub const SLACK: &str = include_str!(concat!(env!("OUT_DIR"), "/slack"));
pub const SEARCH: &str = include_str!(concat!(env!("OUT_DIR"), "/search"));
pub const FILTERS: &str = include_str!(concat!(env!("OUT_DIR"), "/filters"));
pub const ANALYTICS: &str = include_str!(concat!(env!("OUT_DIR"), "/analytics"));
pub const SKILLS: &str = include_str!(concat!(env!("OUT_DIR"), "/skills"));
pub const TERMINAL: &str = include_str!(concat!(env!("OUT_DIR"), "/terminal"));
pub const SETTINGS: &str = include_str!(concat!(env!("OUT_DIR"), "/settings"));
pub const MACHINE_ICON: &str = include_str!(concat!(env!("OUT_DIR"), "/MACHINE_ICON"));
pub const WORKSPACE_ICON: &str = include_str!(concat!(env!("OUT_DIR"), "/WORKSPACE_ICON"));
pub const WAITING_ICON: &str = include_str!(concat!(env!("OUT_DIR"), "/WAITING_ICON"));
pub const ADD: &str = r#"<path stroke-width="3" d="M12 4v16m8-8H4"/>"#;
pub const FLAME: &str = r#"<g stroke-width="2.5"><path stroke-linecap="round" stroke-linejoin="round" d="M17.657 18.657A8 8 0 016.343 7.343S7 9 9 10c0-2 .5-5 2.986-7C14 5 16.09 5.777 17.656 7.343A7.99 7.99 0 0120 13a7.98 7.98 0 01-2.343 5.657z" /><path stroke-linecap="round" stroke-linejoin="round" d="M9.879 16.121A3 3 0 1012.015 11L11 14l2.015-2.879z" /></g>"#;
pub const FORK: &str = r#"<g stroke-width="2"><circle cx="6" cy="5" r="2.5"/><circle cx="18" cy="5" r="2.5"/><circle cx="12" cy="19" r="2.5"/><path d="M6 7.5v1.5a3 3 0 003 3h6a3 3 0 003-3V7.5M12 12v4.5"/></g>"#;
pub const TEAM: &str = r#"<path d="M18 18.72a9.094 9.094 0 003.741-.479 3 3 0 00-4.682-2.72m.94 3.198l.001.031c0 .225-.012.447-.037.666A11.944 11.944 0 0112 21c-2.17 0-4.207-.576-5.963-1.584A6.062 6.062 0 016 18.719m12 0a5.971 5.971 0 00-.941-3.197m0 0A5.995 5.995 0 0012 12.75a5.995 5.995 0 00-5.058 2.772m0 0a3 3 0 00-4.681 2.72 8.986 8.986 0 003.74.477m.94-3.197a5.971 5.971 0 00-.94 3.197M15 6.75a3 3 0 11-6 0 3 3 0 016 0zm6 3a2.25 2.25 0 11-4.5 0 2.25 2.25 0 014.5 0zm-13.5 0a2.25 2.25 0 11-4.5 0 2.25 2.25 0 014.5 0z"/>"#;
pub const PERSON: &str = r#"<g stroke-width="2"><path d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z"/></g>"#;
pub const AGENT: &str = r#"<g stroke-width="2"><path d="M12 8V4H8M2 14h2M20 14h2M15 13v2M9 13v2"/><rect width="16" height="12" x="4" y="8" rx="2"/></g>"#;
pub const EXPORT: &str =
    r#"<path d="M4 16v2a2 2 0 002 2h12a2 2 0 002-2v-2M7 10l5 5m0 0l5-5m-5 5V4"/>"#;
pub const MENU: &str = r#"<g stroke="none" fill="black"><circle cx="5" cy="12" r="1.75"/><circle cx="12" cy="12" r="1.75"/><circle cx="19" cy="12" r="1.75"/></g>"#;

/// Render SVG fragments in a 24-unit view box at the requested size and color.
pub fn icon(path: &str, size: f32, color: u32) -> Svg {
    let xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"#
    );
    svg()
        .data(xml.as_bytes())
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// Draw the task status at the given elapsed time, respecting reduced motion.
pub fn mark(tone: Tone, p: Palette, ms: u32, reduced: bool) -> Svg {
    use Tone::*;
    let (rotation, opacity) = tone.frame(ms, reduced);
    let shape = match tone {
        Ongoing => {
            r#"<circle cx="8" cy="8" r="6" opacity=".25"/><path d="M8 2a6 6 0 0 1 6 6" stroke-linecap="round"/>"#
        }
        Idle => r#"<circle cx="8" cy="8" r="6" stroke-width="1.5" stroke-dasharray="2.2 2.51"/>"#,
        NotStarted => r#"<circle cx="8" cy="8" r="6" stroke-width="1.5"/>"#,
        Completed => {
            r#"<circle cx="8" cy="8" r="6" opacity=".4"/><path d="M5.5 8.2l1.8 1.8 3.4-3.8" stroke-linecap="round" stroke-linejoin="round"/>"#
        }
        _ => {
            r#"<circle cx="8" cy="8" r="6" opacity=".4"/><circle cx="8" cy="8" r="2.5" fill="black" stroke="none"/>"#
        }
    };
    let xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.75"><g opacity="{opacity}" transform="rotate({rotation} 8 8)">{shape}</g></svg>"#
    );
    svg()
        .data(xml.as_bytes())
        .size(px(MARK))
        .text_color(rgb(tone.color(p)))
}
