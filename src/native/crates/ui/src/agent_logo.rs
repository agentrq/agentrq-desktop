// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial
//! Native AgentLogo. Pin the artwork and word priority to the same frontend.
use crate::{
    icons::icon,
    rows::text,
    scale::px,
    theme::{DARK, Palette},
};
use gpui::{Div, FontWeight, Image, ImageFormat, ImageSource, div, img, prelude::*, rgb, svg};
use std::{
    io::Cursor,
    sync::{Arc, OnceLock},
};

struct Asset {
    file: &'static str,
    words: &'static [&'static str],
    bytes: &'static [u8],
    images: [OnceLock<Arc<Image>>; 4],
}
macro_rules! asset {
    ($file:literal, $($key:literal),+) => {
        Asset{file:$file,words:&[$($key),+],bytes:include_bytes!(concat!("../../../../agentrq/frontend/src/assets/agent-icons/",$file)),images:[const{OnceLock::new()};4]}
    };
}
static ICONS: [Asset; 48] = [
    asset!("claude-agent.png", "claude"),
    asset!("codex-cli.png", "codex"),
    asset!("gemini-cli.png", "gemini"),
    asset!("github-copilot.svg", "copilot"),
    asset!("opencode.png", "opencode"),
    asset!("openhands.png", "openhands"),
    asset!("openclaw.png", "openclaw"),
    asset!("cursor.png", "cursor"),
    asset!("qwen-code.svg", "qwen"),
    asset!("kimi-cli.svg", "kimi"),
    asset!("kiro-cli.png", "kiro"),
    asset!("kilo.svg", "kilo"),
    asset!("goose.png", "goose"),
    asset!("cline.png", "cline"),
    asset!("junie.png", "junie"),
    asset!("amp.svg", "amp"),
    asset!("augment-code.png", "augment", "auggie"),
    asset!("antigravity.png", "antigravity"),
    asset!("autohand-code.svg", "autohand"),
    asset!("blackbox-ai.png", "blackbox"),
    asset!("bub.png", "bub"),
    asset!("codebuddy-code.svg", "codebuddy"),
    asset!("command-code.png", "command code"),
    asset!("cortex-code.svg", "cortex"),
    asset!("corust-agent.svg", "corust"),
    asset!("crow-cli.svg", "crow"),
    asset!("deepagents.svg", "deepagents"),
    asset!("devin.svg", "devin"),
    asset!("dimcode.svg", "dimcode"),
    asset!("dirac.svg", "dirac"),
    asset!("docker-cagent.png", "cagent"),
    asset!("factory-droid.png", "droid"),
    asset!("fast-agent.png", "fast agent"),
    asset!("fount.svg", "fount"),
    asset!("glm-agent.svg", "glm"),
    asset!("grok-build.svg", "grok"),
    asset!("harn.svg", "harn"),
    asset!("hermes-agent.png", "hermes"),
    asset!("minion-code.svg", "minion", "mcode"),
    asset!("mistral-vibe.png", "vibe", "mistral"),
    asset!("nova.svg", "nova"),
    asset!("pi.svg", "pi"),
    asset!("poolside.svg", "poolside"),
    asset!("qoder-cli.png", "qoder"),
    asset!("sigit-code.svg", "sigit"),
    asset!("stakpak.svg", "stakpak"),
    asset!("stdio-bus.png", "stdio bus"),
    asset!("vt-code.svg", "vt code", "vtcode"),
];
fn find(name: &str) -> Option<&'static Asset> {
    let lower = name.to_ascii_lowercase();
    let words = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    ICONS.iter().find(|icon| {
        icon.words.iter().any(|key| {
            let mut parts = key.split_whitespace();
            let Some(first) = parts.next() else {
                return false;
            };
            let second = parts.next();
            words
                .iter()
                .enumerate()
                .any(|(i, w)| *w == first && second.is_none_or(|s| words.get(i + 1) == Some(&s)))
        })
    })
}
fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .collect()
}
fn tinted(data: &[u8], invert: bool, gray: bool) -> Option<Vec<u8>> {
    // One of the registry's .png files is actually JPEG. Detect the format
    // from the pinned bytes before applying the theme at source resolution.
    let mut pixels = image::load_from_memory(data).ok()?.to_rgba8();
    for pixel in pixels.pixels_mut() {
        if invert {
            // Screen blending a monochrome glyph: black contributes nothing.
            // Fold brightness into coverage so its white backing disappears
            // after inversion, including on the sidebar and hover surfaces.
            let coverage = 255 - pixel[0];
            pixel[3] = (u16::from(pixel[3]) * u16::from(coverage) / 255) as u8;
            pixel.0[..3].fill(255);
        }
        if gray {
            let l = (0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
                .round() as u8;
            pixel.0[..3].fill(l)
        }
    }
    let mut out = Cursor::new(vec![]);
    pixels.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}
impl Asset {
    fn mono(&self) -> bool {
        matches!(self.file, "codex-cli.png" | "cursor.png" | "opencode.png")
    }
    fn image(&self, dark: bool, offline: bool) -> Arc<Image> {
        let invert = dark && self.mono();
        self.images[2 * usize::from(offline) + usize::from(invert)]
            .get_or_init(|| {
                let data = if invert || offline || !self.bytes.starts_with(b"\x89PNG") {
                    tinted(self.bytes, invert, offline)
                } else {
                    None
                };
                Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    data.unwrap_or_else(|| self.bytes.to_vec()),
                ))
            })
            .clone()
    }
}
/// Draw the agent’s bundled icon or an initial when its name is unknown.
pub fn agent_logo(
    name: &str,
    size: f32,
    p: Palette,
    terminal: bool,
    offline: bool,
    ring: u32,
) -> Div {
    let dark = p.stage == DARK.stage;
    let mut frame = div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .when(offline, |d| d.opacity(0.6));
    if let Some(asset) = find(name) {
        let side = if matches!(asset.file, "kilo.svg" | "opencode.png") {
            size * 0.78
        } else {
            size
        };
        frame = if asset.file.ends_with(".svg") {
            let ink = if dark { 0xd4d4d8 } else { 0x364153 };
            frame.child(
                svg()
                    .data(asset.bytes)
                    .text_color(rgb(if offline {
                        if dark { 0xd4d4d4 } else { 0x404040 }
                    } else {
                        ink
                    }))
                    .size(px(side)),
            )
        } else {
            frame.child(
                img(ImageSource::Image(asset.image(dark, offline)))
                    .size(px(side))
                    .object_fit(gpui::ObjectFit::Contain)
                    .when(asset.mono(), |d| d.opacity(0.8)),
            )
        }
    } else {
        frame = frame
            .rounded(px(4.))
            .bg(rgb(if dark { 0x3f3f46 } else { 0xe5e7eb }))
            .child(
                text(
                    initial(name),
                    (size * 0.55).round(),
                    size,
                    if dark { 0xd4d4d8 } else { 0x4a5565 },
                )
                .font_weight(FontWeight::BOLD),
            )
    }
    if terminal {
        let badge = (size * 0.6).round().max(9.);
        frame = frame.child(
            div()
                .absolute()
                .bottom(px(-6.))
                .right(px(-6.))
                .size(px(badge + 4.))
                .rounded(px(5.))
                .border_2()
                .border_color(rgb(ring))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(if dark { 0xf4f4f5 } else { 0x101828 }))
                .child(icon(
                    r#"<path stroke-width="3.5" d="M5 17l6-5-6-5M13 19h7"/>"#,
                    badge * 0.7,
                    if dark { 0x18181b } else { 0xffffff },
                )),
        )
    }
    frame
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dark_monochrome_is_a_mask_without_a_solid_backing() {
        let data = tinted(find("codex").unwrap().bytes, true, false).unwrap();
        let pixels = image::load_from_memory(&data).unwrap().to_rgba8();
        assert!(pixels.pixels().any(|p| p[3] > 200));
        assert!(pixels.pixels().all(|p| p[3] == 0 || p[0] == 255));
        assert!(pixels.pixels().filter(|p| p[3] == 0).count() > 1000);
    }
    #[test]
    fn known_agents_aliases_and_initials() {
        for (key, file) in [
            ("Claude Code", "claude-agent.png"),
            ("codex-mcp-client", "codex-cli.png"),
            ("auggie", "augment-code.png"),
            ("Kilo Code", "kilo.svg"),
            ("acp-fast-agent", "fast-agent.png"),
            ("Codex Claude", "claude-agent.png"),
        ] {
            assert_eq!(find(key).unwrap().file, file)
        }
        assert!(find("Pinto Samples").is_none());
        assert_eq!(initial("  nova"), "N");
        assert_eq!(initial(" "), "?");
    }
    #[test]
    fn connected_and_offline_at_both_theme_settings() {
        for asset in &ICONS {
            assert_eq!(find(asset.words[0]).unwrap().file, asset.file);
            if asset.file.ends_with(".png") {
                assert!(
                    tinted(asset.bytes, asset.mono(), true).is_some(),
                    "{}",
                    asset.file
                );
            }
        }
        for dark in [false, true] {
            for offline in [false, true] {
                let p = crate::theme::palette(dark);
                for name in ["Claude Code", "Codex", "auggie", "An unknown name", "Kilo"] {
                    for size in [10., 12., 14., 16., 18., 20.] {
                        let _ = agent_logo(name, size, p, name == "Claude Code", offline, p.stage);
                    }
                }
            }
        }
    }
}
