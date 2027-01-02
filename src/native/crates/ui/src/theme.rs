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
/// Return the platform baseline adjustment at the given scale.
pub fn baseline_shift(scale: f32) -> f32 {
    if cfg!(target_os = "linux") && scale == 1. {
        1.
    } else {
        0.
    }
}

/// Choose the shared proportional or monospaced face and its font features.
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
    pub interaction: Interaction,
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

/// Set the contrast preference for subsequent palette lookups.
pub fn set_high_contrast(enabled: bool) {
    CONTRAST.set(enabled);
}

/// Resolve the selected theme and current contrast preference.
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
    assert_eq!(palette(false).control_text(), 0x27272a);
    assert_eq!(palette(true).control_text(), 0xe4e4e7);
    set_high_contrast(false);
    assert_eq!(palette(false).muted, LIGHT.muted);
    assert_eq!(palette(true).line, DARK.line);
}

/// The same action can appear on different surfaces. Pick the interaction
/// at the call site, without changing the resting palette or status color.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Interaction {
    #[default]
    Button,
    Row,
    Menu,
    Navigation,
    Tab,
    Selected,
    Danger,
    Violet,
    Card,
    TaskRow,
    ProjectRow,
    PageAction,
    AgentRail,
    Toolbar,
    ToolbarDelete,
}

impl Palette {
    /// Use the given interaction style for subsequent feedback.
    pub fn on(self, interaction: Interaction) -> Self {
        Self {
            interaction,
            ..self
        }
    }

    /// Apply selected feedback or the supplied idle interaction.
    pub fn selectable(self, selected: bool, idle: Interaction) -> Self {
        self.on(if selected {
            Interaction::Selected
        } else {
            idle
        })
    }

    /// Return the hover overlay color and opacity.
    pub fn hover_layer(self) -> (u32, f32) {
        use Interaction::*;
        let dark = self.stage == DARK.stage;
        let pair = |light, night| if dark { night } else { light };
        match self.interaction {
            Button if self.hover != pair(LIGHT.hover, DARK.hover) => (self.hover, 1.),
            // A translucent neutral on unclassified buttons leaves a colored
            // fill visible. Explicit rows and menus have their own surfaces.
            Button => (self.ink, if dark { 0.067 } else { 0.05 }),
            Row => (pair(0xf9fafb, 0x27272a), if dark { 0.6 } else { 1. }),
            PageAction => (self.button, 1.),
            Menu => (pair(0xf3f4f6, 0x27272a), 1.),
            Navigation => (pair(0xe5e7eb, 0x3f3f46), 1.),
            Selected | Tab => (self.ink, 0.),
            Card => (self.ink, 0.035),
            Danger => {
                if dark {
                    (0xfb2c36, 0.1)
                } else {
                    (0xfef2f2, 1.)
                }
            }
            Violet => {
                if dark {
                    (0x8e51ff, 0.1)
                } else {
                    (0xf5f3ff, 1.)
                }
            }
            ProjectRow => (pair(0xf3f4f6, 0x27272a), if dark { 0.6 } else { 1. }),
            AgentRail => (pair(0xe5e7eb, 0x27272a), if dark { 0.7 } else { 0.6 }),
            Toolbar | ToolbarDelete => (pair(0xf9fafb, 0x3f3f46), 1.),
            TaskRow => (pair(0xf9fafb, 0x27272a), if dark { 0.5 } else { 1. }),
        }
    }
    /// Secondary text also has to clear the extra press tint on a hovered row.
    pub fn control_text(self) -> u32 {
        if self.quiet == LIGHT.quiet {
            0x4a5565
        } else if self.quiet == DARK.quiet {
            0xd4d4d8
        } else {
            self.quiet
        }
    }

    /// Choose foreground ink for the hovered control.
    pub fn hover_ink(self) -> u32 {
        use Interaction::*;
        let dark = self.stage == DARK.stage;
        match self.interaction {
            Toolbar => self.accent,
            Danger | ToolbarDelete => {
                if dark {
                    0xff6467
                } else {
                    0xe7000b
                }
            }
            Violet => {
                if dark {
                    0xc4b4ff
                } else {
                    0x7008e7
                }
            }
            Tab => {
                if dark {
                    0xd4d4d8
                } else {
                    0x364153
                }
            }
            Selected => self.accent,
            _ => self.ink,
        }
    }
    /// Choose foreground ink for the pressed control.
    pub fn press_ink(self) -> u32 {
        if matches!(
            self.interaction,
            Interaction::Danger | Interaction::ToolbarDelete
        ) {
            0xe7000b
        } else {
            self.ink
        }
    }
    /// Return the shadow used by settings cards.
    pub fn settings_shadow(self) -> Vec<gpui::BoxShadow> {
        let color = if self.interaction == Interaction::Danger {
            0xfb2c3633
        } else {
            0x0000000d
        };
        shadow(&[(10., 15., -3., color), (4., 6., -4., color)])
    }
    /// Return the background for a selected item.
    pub fn selected_fill(self) -> u32 {
        if self.stage == DARK.stage {
            0x27272a
        } else {
            0xe5e7eb
        }
    }
    /// Return the outline color for keyboard focus.
    pub fn focus_edge(self) -> u32 {
        if self.stage == DARK.stage {
            0x71717b
        } else {
            0x99a1af
        }
    }

    /// Composite the theme wash over a supplied background.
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

/// Build the shared focus ring.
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
/// Build the small elevation shadow.
pub fn shadow_sm() -> Vec<gpui::BoxShadow> {
    shadow(&[(1., 3., 0., 26), (1., 2., -1., 26)])
}
/// Build the medium elevation shadow.
pub fn shadow_md() -> Vec<gpui::BoxShadow> {
    shadow(&[(4., 6., -1., 26), (2., 4., -2., 26)])
}
/// Build the large elevation shadow.
pub fn shadow_lg() -> Vec<gpui::BoxShadow> {
    shadow(&[(10., 15., -3., 26), (4., 6., -4., 26)])
}
/// Build the extra-large elevation shadow.
pub fn shadow_xl() -> Vec<gpui::BoxShadow> {
    shadow(&[(20., 25., -5., 26), (8., 10., -6., 26)])
}
/// Build the highest elevation shadow.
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
    interaction: Interaction::Button,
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
    interaction: Interaction::Button,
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
    /// Return the human-readable status label.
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
    /// Resolve the status color for the current theme.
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
    // The desktop preference also stops the stalled pulse.
    /// Return rotation and opacity for this status at the given time.
    pub fn frame(self, ms: u32, reduced: bool) -> (f32, f32) {
        match self {
            Ongoing if !reduced => (360. * (ms % SPIN_MS) as f32 / SPIN_MS as f32, 1.),
            Stalled if !reduced => {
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
/// Resolve responsive dimensions and control visibility for the current input state.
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
                assert_eq!(
                    Stalled.frame(time, reduced),
                    (0., if reduced { 1. } else { opacity })
                );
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

#[test]
fn hover_surfaces_keep_status_and_selection() {
    use Interaction::*;
    assert_eq!(LIGHT.on(AgentRail).hover_layer(), (0xe5e7eb, 0.6));
    assert_eq!(DARK.on(AgentRail).hover_layer(), (0x27272a, 0.7));
    assert_eq!(LIGHT.on(ProjectRow).hover_layer(), (0xf3f4f6, 1.));
    assert_eq!(DARK.on(ProjectRow).hover_layer(), (0x27272a, 0.6));
    assert_eq!(DARK.on(Toolbar).hover_layer(), (0x3f3f46, 1.));
    assert_eq!(LIGHT.on(Toolbar).hover_layer(), (0xf9fafb, 1.));
    assert_eq!(DARK.on(TaskRow).hover_layer(), (0x27272a, 0.5));
    for p in [LIGHT, DARK] {
        assert_eq!(p.selectable(true, Navigation).hover_layer().1, 0.);
        assert_eq!(p.selectable(false, Row).interaction, Row);
        assert_eq!(p.on(Toolbar).hover_ink(), p.accent);
        assert_eq!(p.on(ToolbarDelete).hover_ink(), p.on(Danger).hover_ink());
        assert_eq!(
            p.on(ToolbarDelete).hover_layer(),
            p.on(Toolbar).hover_layer()
        );
        assert_ne!(
            p.on(Danger).settings_shadow()[0].color,
            p.settings_shadow()[0].color
        );
        assert_eq!(p.on(Selected).hover_layer().1, 0.);
        assert_eq!(p.on(Tab).hover_layer().1, 0.);
        assert_eq!(p.on(Selected).hover_ink(), p.accent);
        assert_eq!(p.on(Danger).press_ink(), 0xe7000b);
        assert_eq!(p.on(Navigation).press_ink(), p.ink);
        assert_ne!(p.on(Violet).hover_ink(), p.on(Danger).hover_ink());
        assert_ne!(p.on(Tab).hover_ink(), p.on(Navigation).hover_ink());
        assert_ne!(p.selected_fill(), p.focus_edge());
        assert_eq!(
            Palette {
                hover: 0xfead02,
                ..p
            }
            .hover_layer(),
            (0xfead02, 1.)
        );
        for kind in [Button, Row, Menu, Navigation, Danger, Violet, Card, TaskRow] {
            let (c, a) = p.on(kind).hover_layer();
            assert!(c <= 0xffffff && a > 0. && a <= 1.);
        }
    }
    assert_eq!(DARK.on(Row).hover_layer(), (0x27272a, 0.6));
    assert_eq!(LIGHT.on(Navigation).hover_layer(), (0xe5e7eb, 1.));
}
