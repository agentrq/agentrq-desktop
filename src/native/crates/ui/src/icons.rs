// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Monochrome SVG geometry from ForkIcon, AssigneeIcon, SidebarTaskMark,
//! ExportData and SidebarWorkspaces at the revisions in prepare-theme.mjs.
use crate::theme::{MARK, Palette, Tone};
use gpui::{Svg, prelude::*, px, rgb, svg};

pub const ANALYTICS: &str = r#"<path stroke-width="2" d="M4 20V10m5.33 10V4m5.34 16v-7M20 20V8"/>"#;
pub const FLAME: &str = r#"<g stroke-width="2.5"><path stroke-linecap="round" stroke-linejoin="round" d="M17.657 18.657A8 8 0 016.343 7.343S7 9 9 10c0-2 .5-5 2.986-7C14 5 16.09 5.777 17.656 7.343A7.99 7.99 0 0120 13a7.98 7.98 0 01-2.343 5.657z" /><path stroke-linecap="round" stroke-linejoin="round" d="M9.879 16.121A3 3 0 1012.015 11L11 14l2.015-2.879z" /></g>"#;
pub const FORK: &str = r#"<circle cx="6" cy="5" r="2.5"/><circle cx="18" cy="5" r="2.5"/><circle cx="12" cy="19" r="2.5"/><path d="M6 7.5v1.5a3 3 0 003 3h6a3 3 0 003-3V7.5M12 12v4.5"/>"#;
pub const PERSON: &str =
    r#"<path d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z"/>"#;
pub const AGENT: &str = r#"<path d="M12 8V4H8M2 14h2M20 14h2M15 13v2M9 13v2"/><rect width="16" height="12" x="4" y="8" rx="2"/>"#;
pub const EXPORT: &str =
    r#"<path d="M4 16v2a2 2 0 002 2h12a2 2 0 002-2v-2M7 10l5 5m0 0l5-5m-5 5V4"/>"#;
pub const MENU: &str = r#"<g stroke="none" fill="black"><circle cx="5" cy="12" r="1.75"/><circle cx="12" cy="12" r="1.75"/><circle cx="19" cy="12" r="1.75"/></g>"#;

pub fn icon(path: &str, size: f32, color: u32) -> Svg {
    let xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"#
    );
    svg()
        .data(xml.as_bytes())
        .size(px(size))
        .text_color(rgb(color))
}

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
