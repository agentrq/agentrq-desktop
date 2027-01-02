// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Rasterize locally. Only pixels leave the renderer, never a user-supplied SVG.
use resvg::{tiny_skia, usvg};
use std::{
    sync::{Arc, LazyLock, Mutex, mpsc},
    time::Duration,
};

/// The renderers recurse for every nested block, and running out of stack ends
/// the process. Enough for a source of nothing but openings in a debug build;
/// only the part used is ever backed by memory.
const STACK: usize = 512 << 20;
/// How long `raster` waits before the source is shown instead.
const PATIENCE: Duration = Duration::from_secs(10);

/// A drawing under way: pixels or a plain-text explanation for the reader.
type Preview = Result<Vec<u8>, String>;
pub(crate) type Drawn = mpsc::Receiver<Preview>;
type Job = (String, String, bool, mpsc::Sender<Preview>);
pub(crate) const FAILED: &str = "This could not be drawn.";

/// Hand a source to the drawing threads. Two, so one that takes a minute does
/// not hold up the rest, and a message full of them cannot take every core.
pub(crate) fn start(language: &str, source: &str, dark: bool) -> Option<Drawn> {
    static JOBS: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| {
        let (jobs, queue) = mpsc::channel::<Job>();
        let queue = Arc::new(Mutex::new(queue));
        for _ in 0..2 {
            let queue = queue.clone();
            let run = move || {
                loop {
                    let job = queue.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok((language, source, dark, reply)) = job else {
                        return;
                    };
                    let png = std::panic::catch_unwind(|| draw(&language, &source, dark));
                    let _ = reply.send(png.unwrap_or_else(|_| Err(FAILED.into())));
                }
            };
            if let Err(e) = std::thread::Builder::new()
                .name("diagrams".into())
                .stack_size(STACK)
                .spawn(run)
            {
                eprintln!("Could not start drawing diagrams: {e}");
            }
        }
        jobs
    });
    if !matches!(language, "mermaid" | "mmd" | "math")
        || source.len() > crate::preview::LIMIT
        || source.trim().is_empty()
    {
        return None;
    }
    let (reply, drawn) = mpsc::channel();
    JOBS.send((language.into(), source.into(), dark, reply))
        .ok()?;
    Some(drawn)
}

/// Render a supported diagram or formula to PNG, returning None for a source
/// fallback. Waits for it: never call this on the thread that draws the window.
pub fn raster(language: &str, source: &str, dark: bool) -> Option<Vec<u8>> {
    let drawing = start(language, source, dark)?;
    drawing.recv_timeout(PATIENCE).ok()?.ok()
}

fn draw(language: &str, source: &str, dark: bool) -> Preview {
    let reason = |error: &str| error.lines().next().unwrap_or(FAILED).to_owned();
    let svg = match language {
        "mermaid" | "mmd" => {
            // The classic renderer emits concrete SVG paints. CSS custom
            // properties and HTML labels need a browser and can silently
            // produce black blocks or unlabeled shapes in a rasterizer.
            let mut options = oxmaid::RenderOptions::mermaid12();
            // Named in the diagram's own configuration too: only flowcharts
            // read the options, and Mermaid's fonts are not on every system.
            const FAMILY: &str = "Inter, Arial, DejaVu Sans, sans-serif";
            options.font_family = FAMILY.into();
            options.font_size = 15.;
            // The web's two Mermaid themes. Flowcharts take their colours
            // from the options, the other types from the theme's name.
            let theme = if dark {
                options.theme = dark_theme();
                "dark"
            } else {
                "default"
            };
            let init = format!(
                r#"%%{{init: {{"theme":"{theme}","fontFamily":"{FAMILY}","look":"classic","htmlLabels":false,"flowchart":{{"htmlLabels":false}}}}}}%%"#
            );
            let svg = oxmaid::render_with(&format!("{init}\n{source}"), &options).map_err(|e| {
                // The first line configures the renderer and isn't in the message.
                let message = reason(e.message());
                if e.line() > 1 {
                    format!("Line {}, column {}: {message}", e.line() - 1, e.column())
                } else {
                    message
                }
            })?;
            if svg.contains("<foreignObject")
                || svg.contains("fill=\"var(")
                || svg.contains("stroke=\"var(")
            {
                return Err(FAILED.into());
            }
            svg
        }
        "math" => {
            let font = latex_rust::MathFont::stix_two_math().map_err(|_| FAILED)?;
            // Fenced math is already in display mode. Bare dollar signs
            // are literal, including a second pair wrapped around a formula.
            let source = escape_dollars(source);
            let options = latex_rust::SvgOptions {
                color: if dark {
                    latex_rust::Color::rgb(0xf4, 0xf4, 0xf5)
                } else {
                    latex_rust::Color::rgb(0, 0, 0)
                },
                display: true,
                ..latex_rust::SvgOptions::new()
            };
            latex_rust::latex_to_svg(source.trim(), &font, &options)
                .map_err(|e| reason(&e.to_string()))?
        }
        _ => return Err(FAILED.into()),
    };
    pixels(&svg).ok_or_else(|| FAILED.into())
}

fn pixels(svg: &str) -> Option<Vec<u8>> {
    static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);
    let resolvers = usvg::Resolvers {
        font: &*FONTS,
        image_href: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _, _| None),
            resolve_data: Box::new(|_, _, _, _| None),
        },
    };
    let tree = usvg::Tree::from_str(svg, &Default::default(), &resolvers).ok()?;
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

// Check the worker's result, independent of the attachment preview deadline.
// A cold system font scan can hold up both workers on Windows in debug builds.
#[cfg(test)]
fn render(language: &str, source: &str, dark: bool) -> Option<Vec<u8>> {
    start(language, source, dark)?
        .recv()
        .expect("diagram worker disconnected")
        .ok()
}

#[test]
fn diagrams_are_pixels_or_source() {
    for (lang, s) in [
        ("math", r"\frac{x^2}{2}"),
        ("mermaid", "flowchart LR\n A[Start] --> B{Done}"),
    ] {
        let png = render(lang, s, false).unwrap_or_else(|| panic!("{lang}"));
        assert!(png.starts_with(b"\x89PNG"));
    }
    assert!(raster("d2", "a -> b", false).is_none());
    assert!(raster("math", &"x".repeat(65537), false).is_none());
    assert!(raster("math", "", false).is_none());
}

#[test]
fn classic_nodes_have_paint_and_legible_labels() {
    let png = render("mermaid", "graph LR\nA[Observe] --> B[Compare]", false).unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let width = image.width() as usize;
    // Inside the left node: exclude the outline and the connecting arrow.
    let interior = image
        .pixels()
        .chunks(width)
        .skip(34)
        .take(64)
        .flat_map(|row| &row[32..width / 3]);
    assert!(
        interior
            .clone()
            .any(|p| p.alpha() > 240 && p.red() > 200 && p.blue() > 245)
    );
    assert!(
        interior
            .clone()
            .any(|p| p.alpha() > 240 && p.red() < 120 && p.blue() < 120)
    );
}

/// Mermaid's `dark` theme, which the web draws with in its dark theme.
fn dark_theme() -> oxmaid::Theme {
    oxmaid::Theme {
        node_fill: "#1f2020".into(),
        node_stroke: "#cccccc".into(),
        line: "#d3d3d3".into(),
        text: "#cccccc".into(),
        edge_label_background: "#585858".into(),
        cluster_fill: "#302f3d".into(),
        cluster_stroke: "#ffffff40".into(),
    }
}

fn escape_dollars(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for ch in source.chars() {
        if ch == '$' && !out.ends_with('\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}
#[test]
fn dollars_in_a_fence_are_visible_once() {
    assert_eq!(escape_dollars(r"$$a$$ + \$5"), r"\$\$a\$\$ + \$5");
    assert!(render("math", r"\frac{1}{2}", false).is_some());
    assert!(render("math", "$$a$$", false).is_some());
    assert!(raster("tex", "x", false).is_none());
}

#[test]
fn dark_drawings_use_light_ink() {
    for (language, source) in [
        ("math", "x + 1"),
        ("mermaid", "flowchart LR\n A[One] --> B[Two]"),
        ("mermaid", "sequenceDiagram\n A->>B: Hello"),
    ] {
        let light = render(language, source, false).unwrap();
        let dark = render(language, source, true).unwrap();
        assert_ne!(light, dark, "{source}");
    }
    let png = render("math", "x + 1", true).unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert!(
        image
            .pixels()
            .iter()
            .any(|p| p.alpha() > 240 && p.red() > 230)
    );
}

#[test]
fn sequence_labels_are_drawn() {
    let draw = |label| {
        let source = format!("sequenceDiagram\n A->>B: {label}");
        render("mermaid", &source, false).unwrap()
    };
    assert_ne!(draw("charge"), draw("refund"));
}

#[test]
fn nesting_falls_back_to_the_source() {
    // Without a stack of their own these end the whole process.
    for (open, head) in [
        ("loop\n", "sequenceDiagram"),
        ("opt\n", "sequenceDiagram"),
        ("block\n", "block-beta"),
    ] {
        let source = format!("{head}\n{}", open.repeat(49_000 / open.len()));
        assert!(render("mermaid", &source, false).is_none(), "{open}");
    }
    assert!(render("mermaid", "graph LR\nA --> B", false).is_some());
}
