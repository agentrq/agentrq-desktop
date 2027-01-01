// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Static faces from every subset imported by frontend/src/style.css.
//! Private family names prevent an installed version winning a weight match.
use gpui::TextSystem;
use std::{borrow::Cow, sync::OnceLock};

pub const SANS: &str = "AgentRQ Inter";
pub const MONO: &str = "AgentRQ Mono";
/// The system's own monospaced font. No list of fonts names it, and "SF Mono"
/// is only there once somebody installs that separately.
const MAC_MONO: &str = ".AppleSystemUIFontMonospaced";
static SYSTEM_MONO: OnceLock<&'static str> = OnceLock::new();

fn select_mono(names: &[String]) -> &'static str {
    let choices = if cfg!(target_os = "macos") {
        [MAC_MONO, "Menlo"]
    } else if cfg!(windows) {
        ["Consolas", "Courier New"]
    } else {
        ["Liberation Mono", "DejaVu Sans Mono"]
    };
    choices
        .into_iter()
        .find(|name| names.iter().any(|s| s == name))
        .unwrap_or(MONO)
}

/// CSS ui-monospace. Custom runs use the same face for measurement and paint.
pub fn system_mono() -> &'static str {
    SYSTEM_MONO.get().copied().unwrap_or(MONO)
}

/// Register bundled fonts with the application text system.
pub fn install(text: &TextSystem) {
    let faces: &[&'static [u8]] = &[
        include_bytes!("../fonts/Inter-400.ttf"),
        include_bytes!("../fonts/Inter-400-italic.ttf"),
        include_bytes!("../fonts/Inter-500.ttf"),
        include_bytes!("../fonts/Inter-600.ttf"),
        include_bytes!("../fonts/Inter-700.ttf"),
        include_bytes!("../fonts/Inter-900.ttf"),
        include_bytes!("../fonts/Mono-400.ttf"),
        include_bytes!("../fonts/Mono-700.ttf"),
    ];
    text.add_fonts(faces.iter().copied().map(Cow::Borrowed).collect())
        .expect("register bundled desktop fonts");
    SYSTEM_MONO.get_or_init(|| {
        let mut names = text.all_font_names();
        // A name nobody knows resolves to the fallback face.
        let face = |name| text.resolve_font(&gpui::font(name));
        if cfg!(target_os = "macos") && face(MAC_MONO) != face("AgentRQ Unknown") {
            names.push(MAC_MONO.into());
        }
        select_mono(&names)
    });
}

#[test]
fn system_mono_has_a_bundled_fallback() {
    assert_eq!(select_mono(&[]), MONO);
    let names = ["Menlo", "Consolas", "DejaVu Sans Mono"].map(String::from);
    assert_ne!(select_mono(&names), MONO);
    #[cfg(target_os = "macos")]
    assert_eq!(select_mono(&["Menlo".into(), MAC_MONO.into()]), MAC_MONO);
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn embedded_weights_and_scripts_resolve() {
    use gpui::{FontWeight, font, px};
    let cx = crate::headless::context();
    let text = cx.text_system();
    let mut italic = font(SANS);
    italic.style = gpui::FontStyle::Italic;
    assert_ne!(text.resolve_font(&italic), text.resolve_font(&font(SANS)));
    for (family, weights) in [
        (SANS, &crate::theme::INTER[..]),
        (MONO, &crate::theme::MONO[..]),
    ] {
        assert!(text.all_font_names().iter().any(|s| s == family));
        let mut ids = Vec::new();
        for weight in weights {
            let mut face = font(family);
            face.weight = FontWeight(*weight as f32);
            let id = text.resolve_font(&face);
            assert!(!ids.contains(&id), "{family} {weight}");
            ids.push(id);
            for ch in "mŁλЖệ".chars() {
                assert!(text.advance(id, px(16.), ch).is_ok(), "{family} {ch}");
            }
        }
    }
}
