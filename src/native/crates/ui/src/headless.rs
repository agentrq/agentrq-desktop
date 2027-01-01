// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Same GPUI drawing path for gallery specimens and desktop screenshots.
use gpui::{AnyWindowHandle, HeadlessAppContext};
use std::{fs::File, io::BufWriter, sync::Arc};

/// Create an offscreen renderer with the platform text system.
pub fn context() -> HeadlessAppContext {
    let cx = HeadlessAppContext::with_platform(
        // GPUI 0.3 uses NoopTextSystem on headless Windows. Initialize
        // DirectWrite while keeping the rendering surface offscreen.
        gpui_platform::current_platform(!cfg!(windows)).text_system(),
        Arc::new(()),
        || {
            #[cfg(target_os = "windows")]
            return Ok(Some(Box::new(
                gpui_renderer_wgpu::WgpuHeadlessRenderer::new()?,
            )));
            #[cfg(not(target_os = "windows"))]
            gpui_platform::current_headless_renderer()
        },
    );
    crate::fonts::install(cx.text_system());
    cx
}

/// Draw the settled window at its current scale and save an RGBA PNG.
///
/// # Errors
/// Returns an error if the window closed, capture failed, or the PNG could not be written.
pub fn save(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    path: &str,
) -> std::io::Result<()> {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
        .map_err(std::io::Error::other)?;
    let image = cx
        .capture_screenshot(window)
        .map_err(std::io::Error::other)?;
    let mut png = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        image.width(),
        image.height(),
    );
    png.set_color(png::ColorType::Rgba);
    png.write_header()?.write_image_data(&image)?;
    Ok(())
}

// AppKit refuses to start on a test thread.
#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;
    use gpui::{AppContext, Empty, px, size};

    #[test]
    fn save_reports_an_unavailable_renderer_and_a_closed_window() {
        let mut cx = HeadlessAppContext::new(gpui_platform::current_platform(true).text_system());
        let window = cx
            .open_window(size(px(32.), px(32.)), |_, cx| cx.new(|_| Empty))
            .unwrap()
            .into();
        assert_eq!(
            save(&mut cx, window, "").unwrap_err().kind(),
            std::io::ErrorKind::Other
        );
        cx.update_window(window, |_, w, _| w.remove_window())
            .unwrap();
        assert_eq!(
            save(&mut cx, window, "").unwrap_err().kind(),
            std::io::ErrorKind::Other
        );
    }
}
