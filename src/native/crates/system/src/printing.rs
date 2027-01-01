// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Print the visible window, on a Mac through the system's print panel.
//! Elsewhere, keep the spool image private and short lived.
use gpui::{PromptLevel, Window};
use std::io::{self, Write};

/// Windows 11 has no `mspaint.exe` to hand a picture to, so the framework
/// every Windows ships with draws it on the default printer's page.
#[cfg(windows)]
const WINDOWS_PRINT: &str = "$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$image = [System.Drawing.Image]::FromFile($env:AGENTRQ_PRINT)
$document = New-Object System.Drawing.Printing.PrintDocument
$document.DefaultPageSettings.Landscape = $image.Width -gt $image.Height
$document.add_PrintPage({
    param($sender, $page)
    $room = $page.MarginBounds
    $scale = [Math]::Min($room.Width / $image.Width, $room.Height / $image.Height)
    $page.Graphics.DrawImage($image, $room.X, $room.Y, [int]($image.Width * $scale), [int]($image.Height * $scale))
})
try { $document.Print() } finally { $image.Dispose() }";

struct Page {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[cfg(target_os = "linux")]
fn page(window: &Window) -> io::Result<Page> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};
    let handle =
        HasWindowHandle::window_handle(window).map_err(|e| io::Error::other(e.to_string()))?;
    let RawWindowHandle::Xcb(id) = handle.as_raw() else {
        return Err(io::Error::other("Printing requires X11 or XWayland"));
    };
    let (conn, _) = x11rb::connect(None).map_err(io::Error::other)?;
    let id = id.window.get();
    let bounds = conn
        .get_geometry(id)
        .map_err(io::Error::other)?
        .reply()
        .map_err(io::Error::other)?;
    let image = conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            id,
            0,
            0,
            bounds.width,
            bounds.height,
            u32::MAX,
        )
        .map_err(io::Error::other)?
        .reply()
        .map_err(io::Error::other)?;
    from_bgr(bounds.width, bounds.height, image.depth, image.data)
}

#[cfg(any(test, target_os = "linux"))]
fn from_bgr(width: u16, height: u16, depth: u8, mut rgba: Vec<u8>) -> io::Result<Page> {
    if !matches!(depth, 24 | 32) || rgba.len() != usize::from(width) * usize::from(height) * 4 {
        return Err(io::Error::other("Unsupported window pixel format"));
    }
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Ok(Page {
        width: width.into(),
        height: height.into(),
        rgba,
    })
}

#[cfg(not(target_os = "linux"))]
fn page(window: &Window) -> io::Result<Page> {
    let image = window
        .render_to_image()
        .map_err(|e| io::Error::other(e.to_string()))?;
    Ok(Page {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    })
}

impl Page {
    fn write(&self, out: impl Write) -> io::Result<()> {
        let mut encoder = png::Encoder::new(out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header()?.write_image_data(&self.rgba)?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    fn print(self) -> io::Result<()> {
        let mut file = tempfile::Builder::new().suffix(".png").tempfile()?;
        self.write(&mut file)?;
        let path = file.into_temp_path();
        #[cfg(windows)]
        let status = {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::process::Command::new(
                std::path::PathBuf::from(
                    std::env::var_os("SystemRoot")
                        .ok_or_else(|| io::Error::other("Missing SystemRoot"))?,
                )
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
            )
            .args(["-NoProfile", "-NonInteractive", "-Command", WINDOWS_PRINT])
            // Passed beside the script, never as part of it.
            .env("AGENTRQ_PRINT", &path)
            .creation_flags(CREATE_NO_WINDOW)
            .status()?
        };
        #[cfg(not(windows))]
        let status = std::process::Command::new("/usr/bin/lp")
            .args(["-o", "fit-to-page"])
            .arg(&path)
            .status()?;
        if !status.success() {
            return Err(io::Error::other("Check the default printer and try again."));
        }
        Ok(())
    }
}

pub fn prompt(window: &mut Window) {
    // Let the command palette disappear before reading the window. If it
    // closes during printing there is nowhere to display an error prompt.
    window.on_next_frame(|w, cx| {
        let image = page(w);
        // The panel asks, previews and saves as PDF, so no question before it.
        #[cfg(target_os = "macos")]
        {
            let host = crate::macos::host(w);
            w.spawn(cx, async move |cx| {
                let opened = image.and_then(|page| {
                    let mut png = vec![];
                    page.write(&mut png)?;
                    let wide = page.width > page.height;
                    Ok(host.is_some_and(|host| crate::macos::print(&host, &png, wide)))
                });
                if !matches!(opened, Ok(true)) {
                    let _ = cx.update(|w, cx| {
                        w.prompt(PromptLevel::Info, "Could not print", None, &["OK"], cx)
                    });
                }
            })
            .detach();
        }
        #[cfg(not(target_os = "macos"))]
        let confirm = w.prompt(
            PromptLevel::Info,
            "Print the visible window to the default printer?",
            None,
            &["Print", "Cancel"],
            cx,
        );
        #[cfg(not(target_os = "macos"))]
        w.spawn(cx, async move |cx| {
            if !matches!(confirm.await, Ok(0)) {
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move { image?.print() })
                .await;
            if let Err(e) = result {
                let _ = cx.update(|w, cx| {
                    w.prompt(
                        PromptLevel::Info,
                        "Could not print",
                        Some(&e.to_string()),
                        &["OK"],
                        cx,
                    )
                });
            }
        })
        .detach();
    });
    window.refresh();
}

#[test]
fn window_pixels_become_an_opaque_printable_png() {
    assert!(from_bgr(1, 1, 16, vec![0; 4]).is_err());
    assert!(from_bgr(1, 1, 24, vec![0; 3]).is_err());
    for depth in [24, 32] {
        let page = from_bgr(1, 1, depth, vec![1, 2, 3, 0]).unwrap();
        let mut bytes = vec![];
        page.write(&mut bytes).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut pixel = [0; 4];
        reader.next_frame(&mut pixel).unwrap();
        assert_eq!(pixel, [3, 2, 1, 255]);
    }
}
