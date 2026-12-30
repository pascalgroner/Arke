// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! macOS side of menus in their own windows (`popup.rs`). A popup's window is known by its
//! content view (`popup::hwnd_of`). "Screen pixels" are points here, from the top left of the
//! primary screen: screens of different scales then share one plane.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSPanel, NSScreen, NSView, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use crate::popup::{InFront, Monitor, ScreenRect};

/// The window of content view `view`; `None` off the main thread or for a view without one.
fn window_of(view: isize) -> Option<objc2::rc::Retained<NSWindow>> {
    MainThreadMarker::new()?;
    // SAFETY: `view` is the `NSView` a live GPUI window reported as its handle, asked for on the
    // main thread while that window is open.
    let view = unsafe { (view as *const NSView).as_ref() }?;
    view.window()
}

/// The primary screen's height, which Cocoa's y coordinates count up from the bottom of.
fn primary_height(mtm: MainThreadMarker) -> Option<f64> {
    let screens = NSScreen::screens(mtm);
    screens
        .iter()
        .next()
        .map(|screen| screen.frame().size.height)
}

/// A Cocoa rectangle (origin bottom left) from the top left of the primary screen.
fn from_cocoa(rect: NSRect, primary: f64) -> ScreenRect {
    ScreenRect::new(
        rect.origin.x.round() as i32,
        (primary - rect.origin.y - rect.size.height).round() as i32,
        rect.size.width.round() as i32,
        rect.size.height.round() as i32,
    )
}

/// [`from_cocoa`] back.
fn to_cocoa(rect: ScreenRect, primary: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(f64::from(rect.left), primary - f64::from(rect.bottom)),
        NSSize::new(f64::from(rect.width()), f64::from(rect.height())),
    )
}

/// Every screen with its work area (less the menu bar and the Dock).
#[cfg_attr(
    any(test, feature = "test-support"),
    expect(dead_code, reason = "tests place menus on monitors of their own")
)]
pub(crate) fn monitors() -> Vec<Monitor> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let Some(primary) = primary_height(mtm) else {
        return Vec::new();
    };
    NSScreen::screens(mtm)
        .iter()
        .map(|screen| Monitor {
            bounds: from_cocoa(screen.frame(), primary),
            work: from_cocoa(screen.visibleFrame(), primary),
            scale: 1.,
        })
        .collect()
}

/// Where the content of the window of `view` starts on the screen.
#[cfg_attr(
    any(test, feature = "test-support"),
    expect(dead_code, reason = "tests place windows where GPUI says")
)]
pub(crate) fn client_origin(view: isize) -> Option<(i32, i32)> {
    let window = window_of(view)?;
    let primary = primary_height(MainThreadMarker::new()?)?;
    let content = window.contentRectForFrameRect(window.frame());
    let rect = from_cocoa(content, primary);
    Some((rect.left, rect.top))
}

#[cfg_attr(
    any(test, feature = "test-support"),
    expect(dead_code, reason = "tests say whose window is in front")
)]
pub(crate) fn whose_in_front(view: isize) -> InFront {
    let (Some(mtm), Some(window)) = (MainThreadMarker::new(), window_of(view)) else {
        return InFront::Other;
    };
    let app = NSApplication::sharedApplication(mtm);
    if !app.isActive() {
        return InFront::Other;
    }
    match app.keyWindow() {
        Some(key) if std::ptr::eq(&raw const *key, &raw const *window) => InFront::This,
        _ => InFront::Other,
    }
}

pub(crate) fn in_front() -> &'static str {
    match MainThreadMarker::new() {
        Some(mtm) if NSApplication::sharedApplication(mtm).isActive() => "another window",
        _ => "another program",
    }
}

/// Puts the popup window of `view` at `frame` and shows it, without activating it. Run from a
/// task: the window answers the move right away.
pub(crate) fn move_popup(view: isize, frame: ScreenRect) {
    let Some(window) = window_of(view) else {
        return;
    };
    let Some(primary) = MainThreadMarker::new().and_then(primary_height) else {
        return;
    };
    // GPUI makes the window with a title bar; a popup has neither one nor the system's shadow,
    // which would outline the clear room around the panel.
    if window.styleMask().contains(NSWindowStyleMask::Titled) {
        window.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        window.setHasShadow(false);
        // A press on a menu would make its window the key one, and the menu closes when the
        // window it belongs to stops being key: on the press, before the release picks the row.
        // GPUI's popup is a panel that may become key; only when a view asks for it, then.
        if let Some(panel) = window.downcast_ref::<NSPanel>() {
            panel.setBecomesKeyOnlyIfNeeded(true);
        }
    }
    window.setFrame_display(to_cocoa(frame, primary), true);
    window.orderFront(None);
}

pub(crate) fn pass_mouse_through(view: isize) {
    if let Some(window) = window_of(view) {
        window.setIgnoresMouseEvents(true);
    }
}

/// The room for the shadow takes presses here; `PopupView` hands them on.
pub(crate) const fn set_hit_area(_: isize, _: ScreenRect) {}
