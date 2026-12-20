// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! macOS only: the traffic lights placed in the app's own window bar.
//!
//! The window's content runs under a transparent title bar, so macOS keeps
//! its close, minimise and zoom buttons where a standard title bar has them,
//! 9pt from the top. The window bar is 40pt high: the 14pt buttons are moved
//! 4pt down to be centred in it. macOS puts them back on some events (a
//! resize, leaving full screen), so they are checked at every frame and moved
//! again when needed.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSButton, NSView, NSWindow, NSWindowButton};
use objc2_foundation::NSPoint;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// How much lower than macOS puts them, in points.
const DOWN: f64 = 4.0;

/// The traffic lights' top inset as macOS first placed them, in points
/// from the window's top.
#[derive(Default)]
pub struct TrafficLights {
    original_inset: Option<f64>,
}

impl TrafficLights {
    /// Keep the buttons `DOWN` below where macOS put them.
    pub fn place(&mut self, frame: &eframe::Frame) {
        if MainThreadMarker::new().is_none() {
            return;
        }
        let Some(window) = window(frame) else {
            return;
        };
        let buttons = [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ]
        .map(|kind| window.standardWindowButton(kind));
        let [Some(close), Some(minimise), Some(zoom)] = buttons else {
            return;
        };
        let inset = top_inset(&window, &close);
        let original = *self.original_inset.get_or_insert(inset);
        let wanted = original + DOWN;
        if (inset - wanted).abs() < 0.25 {
            return;
        }
        // The buttons sit in a small view across the top of the window:
        // make it tall enough for them, from the window's top down.
        // SAFETY: views of the window's own title bar, on the main thread;
        // superview is unsafe only because a view's superview may change.
        let container = unsafe { close.superview().and_then(|v| v.superview()) };
        let Some(container) = container else {
            return;
        };
        let button = close.frame();
        let height = button.size.height + wanted;
        let mut bar = container.frame();
        bar.size.height = height;
        bar.origin.y = window.frame().size.height - height;
        container.setFrame(bar);
        // Then each button that far from the top, where it was across.
        for b in [&close, &minimise, &zoom] {
            let x = b.frame().origin.x;
            b.setFrameOrigin(NSPoint::new(x, height - wanted - button.size.height));
        }
    }
}

/// The window eframe draws in.
fn window(frame: &eframe::Frame) -> Option<Retained<NSWindow>> {
    let handle = frame.window_handle().ok()?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return None;
    };
    // SAFETY: an AppKit window handle's view is a live NSView, used here on
    // the main thread while eframe's window exists.
    let view: &NSView = unsafe { appkit.ns_view.cast::<NSView>().as_ref() };
    view.window()
}

/// How far below the window's top the button's top is, in points.
fn top_inset(window: &NSWindow, button: &NSButton) -> f64 {
    let in_window = button.convertRect_toView(button.bounds(), None);
    window.frame().size.height - (in_window.origin.y + in_window.size.height)
}
