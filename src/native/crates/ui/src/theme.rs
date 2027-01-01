// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Foundation tokens v1. Keep upstream-only values out of the desktop tracks.
use gpui::{Font, FontFeatures, FontWeight, font};

pub const VERSION: &str = "v1";
pub const INTER: [u16; 5] = [400, 500, 600, 700, 900];
pub const MONO: [u16; 2] = [400, 700];

// Inter at 12/16 has a 12.5px baseline in WebKit. GPUI snaps the
// half pixel down at 1x on Linux. Keep this out of Markdown's 1.65 leading.
pub fn baseline_shift(scale: f32) -> f32 {
    if cfg!(target_os = "linux") && scale == 1. {
        1.
    } else {
        0.
    }
}

pub fn face(mono: bool, weight: u16) -> Font {
    let mut face = font(if mono {
        crate::fonts::MONO
    } else {
        crate::fonts::SANS
    });
    face.weight = FontWeight(weight as f32);
    face.features = FontFeatures(std::sync::Arc::new(
        ["liga", "calt", "ss01", "cv03", "cv04"]
            .map(|s| (s.to_string(), 1))
            .into(),
    ));
    face
}

/// Digits of one width, as times in a column have them.
pub fn tabular(weight: u16) -> Font {
    let mut face = face(false, weight);
    let mut features = face.features.0.to_vec();
    features.push(("tnum".to_string(), 1));
    face.features = FontFeatures(std::sync::Arc::new(features));
    face
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub stage: u32,
    pub accent: u32,
    pub wash_opacity: f32,
    pub ink: u32,
    pub quiet: u32,
    pub line: u32,
    pub muted: u32,
    pub rail: u32,
    pub idle: u32,
    pub pending: u32,
    pub button: u32,
    pub hover: u32,
    pub ring: u32,
    pub menu_hover: u32,
}
thread_local! { static CONTRAST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

pub fn set_high_contrast(enabled: bool) {
    CONTRAST.set(enabled);
}

pub fn palette(dark: bool) -> Palette {
    let base = if dark { DARK } else { LIGHT };
    if !CONTRAST.get() {
        return base;
    }
    let ink = if dark { 0xffffff } else { 0 };
    let secondary = if dark { 0xe4e4e7 } else { 0x27272a };
    Palette {
        ink,
        button: ink,
        quiet: secondary,
        muted: secondary,
        idle: secondary,
        rail: secondary,
        line: secondary,
        ring: (ink << 8) | 255,
        ..base
    }
}

#[test]
fn stronger_text_and_outlines_in_both_themes() {
    set_high_contrast(true);
    assert_eq!(palette(false).muted, 0x27272a);
    assert_eq!(palette(true).line, 0xe4e4e7);
    set_high_contrast(false);
    assert_eq!(palette(false).muted, LIGHT.muted);
    assert_eq!(palette(true).line, DARK.line);
}

impl Palette {
    pub fn wash_on(self, background: gpui::Rgba) -> gpui::Rgba {
        self.composite_wash(background, cfg!(target_os = "macos"))
    }

    // On macOS the WebKit sample matches 8-bit alpha before blending.
    // At 10% this yields #303032 instead of Linux and Windows #2f2f32.
    fn composite_wash(self, background: gpui::Rgba, byte_alpha: bool) -> gpui::Rgba {
        let a = if byte_alpha {
            (self.wash_opacity * 255.).round() / 255.
        } else {
            self.wash_opacity
        };
        background.blend(gpui::Rgba {
            a,
            ..gpui::rgb(self.accent)
        })
    }
}

pub fn ring(color: u32, width: f32) -> Vec<gpui::BoxShadow> {
    use gpui::{BoxShadow, px, rgba};
    vec![BoxShadow::new(px(0.), px(0.), rgba(color).into()).spread_radius(px(width))]
}

// CSS defines the blur diameter. The renderer takes the gaussian sigma.
fn shadow(layers: &[(f32, f32, f32, u32)]) -> Vec<gpui::BoxShadow> {
    use gpui::{BoxShadow, px, rgba};
    layers
        .iter()
        .map(|&(y, blur, spread, alpha)| {
            BoxShadow::new(px(0.), px(y), rgba(alpha).into())
                .blur_radius(px(blur * 0.5))
                .spread_radius(px(spread))
        })
        .collect()
}
pub fn shadow_sm() -> Vec<gpui::BoxShadow> {
    shadow(&[(1., 3., 0., 26), (1., 2., -1., 26)])
}
pub fn shadow_md() -> Vec<gpui::BoxShadow> {
    shadow(&[(4., 6., -1., 26), (2., 4., -2., 26)])
}
pub fn shadow_lg() -> Vec<gpui::BoxShadow> {
    shadow(&[(10., 15., -3., 26), (4., 6., -4., 26)])
}
pub fn shadow_xl() -> Vec<gpui::BoxShadow> {
    shadow(&[(20., 25., -5., 26), (8., 10., -6., 26)])
}
pub fn shadow_2xl() -> Vec<gpui::BoxShadow> {
    shadow(&[(25., 50., -12., 64)])
}
#[test]
fn card_shadow_uses_half_css_blur() {
    let layers = shadow_sm();
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].blur_radius, gpui::px(1.5));
    assert_eq!(layers[1].spread_radius, gpui::px(-1.));
    assert_eq!(shadow_2xl()[0].blur_radius, gpui::px(25.));
}

pub const LIGHT: Palette = Palette {
    stage: 0xffffff,
    accent: 0,
    wash_opacity: 0.05,
    ink: 0x101828,
    quiet: 0x6a7282,
    line: 0xe5e7eb,
    muted: 0x99a1af,
    rail: 0xd1d5dc,
    idle: 0x99a1af,
    pending: 0xf0b100,
    button: 0x1e2939,
    hover: 0xf9fafb,
    ring: 0x10182833,
    menu_hover: 0xd1d5dc99,
};
pub const DARK: Palette = Palette {
    stage: 0x18181b,
    accent: 0xffffff,
    wash_opacity: 0.10,
    ink: 0xfafafa,
    quiet: 0x9f9fa9,
    line: 0x27272a,
    muted: 0x71717b,
    rail: if cfg!(windows) { 0x3f3f47 } else { 0x3f3f46 },
    idle: 0x52525c,
    pending: 0xfdc700,
    button: 0xf4f4f5,
    hover: 0x27272a,
    ring: 0xffffff40,
    menu_hover: 0x52525cff,
};

pub const TRACKING: f32 = 1.1;
pub const TRANSITION_MS: u32 = 150;
pub const SPIN_MS: u32 = 1000;
pub const PULSE_MS: u32 = 2000;
pub const ROW_HEIGHT: f32 = 28.;
pub const ROW_GAP: f32 = 1.;
pub const RADIUS: f32 = 6.;
pub const MARK: f32 = 14.;
pub const FOCUS_RING: f32 = 2.;
pub const LINE_HEIGHT: f32 = 16.;
pub const MARKDOWN_LEADING: f32 = 1.65;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    Ongoing,
    Stalled,
    Blocked,
    Pending,
    NotStarted,
    Completed,
    Idle,
}
use Tone::*;
pub const TONES: [Tone; 7] = [
    Ongoing, Stalled, Blocked, Pending, NotStarted, Completed, Idle,
];

impl Tone {
    pub fn label(self) -> &'static str {
        match self {
            Ongoing => "Task ongoing",
            Stalled => "Task ongoing, agent offline",
            Blocked => "Blocked",
            Pending => "Waiting on you",
            NotStarted => "Not started",
            Completed => "Completed",
            Idle => "No current task",
        }
    }
    pub fn color(self, p: Palette) -> u32 {
        match self {
            Ongoing | Completed => 0x00c950,
            Stalled | Blocked => 0xfb2c36,
            Pending => p.pending,
            NotStarted => p.muted,
            Idle => p.idle,
        }
    }
    // Tailwind pulse uses ease-in-out, with a half-opacity keyframe at 50%.
    // Only the turning arc opts out under prefers-reduced-motion.
    pub fn frame(self, ms: u32, reduced: bool) -> (f32, f32) {
        match self {
            Ongoing if !reduced => (360. * (ms % SPIN_MS) as f32 / SPIN_MS as f32, 1.),
            Stalled => {
                let phase = (ms % PULSE_MS) as f32 / (PULSE_MS / 2) as f32;
                let x = 1. - (1. - phase).abs();
                // Invert cubic-bezier(0.4, 0, 0.6, 1).
                let mut t = x;
                for _ in 0..4 {
                    t -= (t * (1.2 + t * (-0.6 + 0.4 * t)) - x) / (1.2 + t * (-1.2 + 1.2 * t));
                }
                (0., 1. - 0.5 * t * t * (3. - 2. * t))
            }
            _ => (0., 1.),
        }
    }
}

pub struct Metrics {
    pub stacked: bool,
    pub gap: f32,
    pub action_height: f32,
    pub compact: bool,
    pub menu_visible: bool,
    pub mark_visible: bool,
}
pub fn metrics(width: f32, coarse: bool, hovered: bool, focused: bool) -> Metrics {
    let stacked = width < 640.;
    let compact = width < 768.;
    Metrics {
        stacked,
        gap: if stacked { 12. } else { 24. },
        action_height: if coarse { 44. } else { 38. },
        compact,
        menu_visible: compact || hovered || focused,
        mark_visible: compact || !hovered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn breakpoints_and_input_are_independent() {
        for w in [320., 639., 640., 767., 768., 1024.] {
            for coarse in [true, false] {
                for (hover, focus) in [(true, false), (false, true), (false, false)] {
                    let m = metrics(w, coarse, hover, focus);
                    assert_eq!(m.stacked, w <= 639.);
                    assert_eq!(m.gap, if w <= 639. { 12. } else { 24. });
                    assert_eq!(m.action_height, if coarse { 44. } else { 38. });
                    assert_eq!(m.compact, w <= 767.);
                    assert_eq!(m.menu_visible, w <= 767. || hover || focus);
                    assert_eq!(m.mark_visible, w <= 767. || !hover);
                }
            }
        }
    }
    #[test]
    fn swatches_match_each_platform() {
        for (palette, byte_alpha, expected) in [
            (LIGHT, false, [242, 242, 242]),
            (LIGHT, true, [242, 242, 242]),
            (DARK, false, [47, 47, 50]),
            (DARK, true, [48, 48, 50]),
        ] {
            let color = palette.composite_wash(gpui::rgb(palette.stage), byte_alpha);
            assert_eq!(
                [color.r, color.g, color.b].map(|c| (c * 255.).round() as u8),
                expected
            );
        }
    }

    #[test]
    fn motion_and_status() {
        assert_eq!(Ongoing.frame(250, false), (90., 1.));
        assert_eq!(Ongoing.frame(250, true), (0., 1.));
        for reduced in [true, false] {
            for (time, opacity) in [(0, 1.), (500, 0.75), (1000, 0.5), (1500, 0.75), (2000, 1.)] {
                assert_eq!(Stalled.frame(time, reduced), (0., opacity));
            }
            for tone in TONES {
                assert!(!tone.label().is_empty());
                assert_ne!(tone.color(DARK), 0);
                if !matches!(tone, Ongoing | Stalled) {
                    assert_eq!(tone.frame(300, reduced), (0., 1.))
                }
            }
        }
        assert_eq!(Pending.color(LIGHT), 0xf0b100);
        assert_eq!(Idle.color(DARK), 0x52525c);
    }
}
