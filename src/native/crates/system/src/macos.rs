// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! macOS: what AppKit does better than the app: the focused view's editing
//! commands, and the print panel.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSImage, NSImageScaling, NSImageView, NSPaperOrientation, NSPrintInfo, NSPrintOperation,
    NSPrintingPaginationMode, NSView, NSWindow,
};
use objc2_foundation::{
    NSCopying, NSData, NSDictionary, NSNumber, NSSize, NSString, NSUserDefaults,
};

/// Also remove notifications delivered by an earlier run of this bundle.
pub fn clear_notifications() {
    if let Some(class) = objc2::runtime::AnyClass::get(c"UNUserNotificationCenter") {
        // SAFETY: these are the parameterless class and instance methods of
        // UNUserNotificationCenter. Unbundled binaries have no app identity.
        unsafe {
            let bundle: Retained<AnyObject> = msg_send![objc2::class!(NSBundle), mainBundle];
            let id: Option<Retained<NSString>> = msg_send![&bundle, bundleIdentifier];
            if id.is_some() {
                let center: Retained<AnyObject> = msg_send![class, currentNotificationCenter];
                let _: () = msg_send![&center, removeAllDeliveredNotifications];
            }
        }
    }
}

/// Draw letters as thin as they are designed. macOS otherwise thickens them,
/// which the web turns off with `-webkit-font-smoothing: antialiased`. The
/// renderer reads this setting once, for its first letter. It stays in this
/// process: registered defaults are never written to disk.
pub fn plain_letters() {
    let key = NSString::from_str("AppleFontSmoothing");
    let off = NSNumber::new_i32(0);
    let values = NSDictionary::from_slices(&[&*key], &[&*off as &AnyObject]);
    // SAFETY: a property list number is a valid default.
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&values) };
}

#[test]
fn letters_are_not_thickened() {
    plain_letters();
    let key = NSString::from_str("AppleFontSmoothing");
    assert!(
        NSUserDefaults::standardUserDefaults()
            .objectForKey(&key)
            .is_some()
    );
}

/// Carry out an Edit or Window item AppKit knows better than the app: the side
/// panel's page or a file dialog's text field has the focus, or all windows
/// are to come forward. `false` leaves the item to the app's own view.
pub fn perform(role: crate::Role) -> bool {
    use crate::Role::*;
    let Some(main) = MainThreadMarker::new() else {
        return false;
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(main);
    let action = match role {
        BringAllToFront => {
            // SAFETY: on the main thread, arrangeInFront: accepts a nil sender and returns void.
            let _: () = unsafe { msg_send![&app, arrangeInFront: None::<&AnyObject>] };
            return true;
        }
        Undo => sel!(undo:),
        Redo => sel!(redo:),
        PasteAndMatchStyle => sel!(pasteAsPlainText:),
        Delete => sel!(delete:),
        _ => return false,
    };
    // SAFETY: documented AppKit selectors, on the main thread, whose results
    // are objects or nil.
    unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![&app, keyWindow];
        let focus: Option<Retained<AnyObject>> =
            window.and_then(|window| msg_send![&window, firstResponder]);
        if focus.is_none_or(|view| view.class().name().to_bytes() == b"GPUIView") {
            return false;
        }
        msg_send![&app, sendAction: action, to: None::<&AnyObject>, from: None::<&AnyObject>]
    }
}

/// The window a GPUI window draws in, for a sheet of the system's own.
pub fn host(window: &gpui::Window) -> Option<Retained<NSWindow>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: GPUI's live window gives its live NSView, on the main thread.
    let view = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }?;
    view.window()
}

/// GPUI places the three buttons in the same title bar coordinate space.
/// AppKit chooses their width and spacing independently of content zoom.
pub fn traffic_light_edge(window: &gpui::Window) -> Option<gpui::Pixels> {
    let zoom = host(window)?.standardWindowButton(objc2_app_kit::NSWindowButton::ZoomButton)?;
    let frame = zoom.frame();
    Some(gpui::px((frame.origin.x + frame.size.width) as f32))
}

/// What prints one picture, fitted to the paper the person picks.
fn print_job(main: MainThreadMarker, png: &[u8], wide: bool) -> Option<Retained<NSPrintOperation>> {
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png))?;
    // A copy: the choices of this print are not those of the next.
    let info = NSPrintInfo::sharedPrintInfo().copy();
    if wide {
        info.setOrientation(NSPaperOrientation::Landscape);
    }
    info.setHorizontalPagination(NSPrintingPaginationMode::Fit);
    info.setVerticalPagination(NSPrintingPaginationMode::Fit);
    let paper = info.paperSize();
    let view = NSImageView::imageViewWithImage(&image, main);
    view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    view.setFrameSize(NSSize::new(
        paper.width - info.leftMargin() - info.rightMargin(),
        paper.height - info.topMargin() - info.bottomMargin(),
    ));
    let job = NSPrintOperation::printOperationWithView_printInfo(&view, &info);
    job.setJobTitle(Some(&NSString::from_str(crate::PRODUCT)));
    Some(job)
}

/// Open the system's print panel over `window`, with its preview, printers
/// and PDF menu. Outside an update: the sheet takes the window's focus.
pub fn print(window: &NSWindow, png: &[u8], wide: bool) -> bool {
    // A second request would wait behind the first one's panel.
    if window.attachedSheet().is_some() {
        return true;
    }
    let Some(job) = MainThreadMarker::new().and_then(|main| print_job(main, png, wide)) else {
        return false;
    };
    // SAFETY: no delegate, so no selector and no context.
    unsafe {
        job.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
            window,
            None,
            None,
            std::ptr::null_mut(),
        );
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The paper keeps the picture's direction, and it fits on one page.
    #[test]
    fn a_picture_prints_on_one_page_in_its_own_direction() {
        let mut png = vec![];
        let mut encoder = png::Encoder::new(&mut png, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[255; 8]).unwrap();
        writer.finish().unwrap();
        // SAFETY: nothing here is drawn or put in a window.
        let main = unsafe { MainThreadMarker::new_unchecked() };
        for wide in [true, false] {
            let info = print_job(main, &png, wide).unwrap().printInfo();
            let paper = info.paperSize();
            assert_eq!(paper.width > paper.height, wide);
            assert_eq!(info.verticalPagination(), NSPrintingPaginationMode::Fit);
        }
        assert!(print_job(main, b"not a picture", true).is_none());
    }
}
