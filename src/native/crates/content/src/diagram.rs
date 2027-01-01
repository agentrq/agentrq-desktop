// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Rasterize locally. Only pixels leave the renderer, never a user-supplied SVG.
use resvg::{tiny_skia, usvg};
use std::sync::LazyLock;

pub fn raster(language: &str, source: &str) -> Option<Vec<u8>> {
    if source.len() > crate::preview::LIMIT || source.trim().is_empty() {
        return None;
    }
    let svg=match language{
        "mermaid"|"mmd"=>oxmaid::render(&format!("%%{{init: {{\"htmlLabels\":false,\"flowchart\":{{\"htmlLabels\":false}}}}}}%%\n{source}")).ok()?,
        "math"|"latex"|"tex"|"katex"=>{
            let font=latex_rust::MathFont::stix_two_math().ok()?;
            latex_rust::latex_to_svg(source.trim(),&font,&latex_rust::SvgOptions::new()).ok()?
        }
        _=>return None
    };
    static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);
    let resolvers = usvg::Resolvers {
        font: &*FONTS,
        image_href: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _, _| None),
            resolve_data: Box::new(|_, _, _, _| None),
        },
    };
    let tree = usvg::Tree::from_str(&svg, &Default::default(), &resolvers).ok()?;
    let size = tree.size();
    let zoom = 2f32.min(3072. / size.width().max(size.height()));
    let mut image = tiny_skia::Pixmap::new(
        (size.width() * zoom).ceil() as u32,
        (size.height() * zoom).ceil() as u32,
    )?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(zoom, zoom),
        &mut image.as_mut(),
    );
    if !image.pixels().iter().any(|p| p.alpha() > 0) {
        return None;
    }
    image.encode_png().ok()
}
#[test]
fn diagrams_are_pixels_or_source() {
    for (lang, s) in [
        ("tex", r"\frac{x^2}{2}"),
        ("mermaid", "flowchart LR\n A[Start] --> B{Done}"),
    ] {
        let png = raster(lang, s).unwrap_or_else(|| panic!("{lang}"));
        assert!(png.starts_with(b"\x89PNG"));
    }
    assert!(raster("d2", "a -> b").is_none());
    assert!(raster("tex", &"x".repeat(65537)).is_none());
    assert!(raster("tex", "").is_none());
}
