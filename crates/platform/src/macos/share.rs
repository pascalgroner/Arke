// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The system's share menu (AirDrop, Mail, Messages and what apps add) for files, shown at the
//! pointer over Arke's window.

use std::path::PathBuf;

use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSURL};

/// Shows the share menu for `paths`, on the main thread, which it waits for. `false` when there
/// is no window to show it over.
pub fn show(paths: &[PathBuf]) -> bool {
    if MainThreadMarker::new().is_some() {
        return show_here(paths);
    }
    let mut shown = false;
    dispatch2::DispatchQueue::main().exec_sync(|| shown = show_here(paths));
    shown
}

fn show_here(paths: &[PathBuf]) -> bool {
    autoreleasepool(|_| {
        let urls: Vec<Retained<NSURL>> = paths.iter().filter_map(NSURL::from_file_path).collect();
        if urls.is_empty() {
            return false;
        }
        let urls = NSArray::from_retained_slice(&urls);
        let Some(picker_class) = AnyClass::get(c"NSSharingServicePicker") else {
            return false;
        };
        // SAFETY: the shared application, and its window in front.
        let app: Option<Retained<AnyObject>> =
            unsafe { msg_send![objc2::class!(NSApplication), sharedApplication] };
        let Some(app) = app else {
            return false;
        };
        // SAFETY: `-[NSApplication keyWindow]` returns a window or nil.
        let window: Option<Retained<AnyObject>> = unsafe { msg_send![&*app, keyWindow] };
        let Some(window) = window else {
            return false;
        };
        // SAFETY: a window has a content view or nil.
        let view: Option<Retained<AnyObject>> = unsafe { msg_send![&*window, contentView] };
        let Some(view) = view else {
            return false;
        };
        // SAFETY: the pointer in the window's coordinates, as the view takes a rectangle.
        let at: NSPoint = unsafe { msg_send![&*window, mouseLocationOutsideOfEventStream] };
        // SAFETY: from the window's coordinates (nil view) to this view's.
        let at: NSPoint =
            unsafe { msg_send![&*view, convertPoint: at, fromView: None::<&AnyObject>] };
        // SAFETY: a new object of the picker's class.
        let picker: Allocated<AnyObject> = unsafe { msg_send![picker_class, alloc] };
        // SAFETY: initialized with an array of file URLs, which it shares.
        let picker: Retained<AnyObject> = unsafe { msg_send![picker, initWithItems: &*urls] };
        let rect = NSRect::new(at, NSSize::new(1.0, 1.0));
        // SAFETY: a rectangle of the view, the view and an edge; the picker keeps itself while
        // its menu is open. 1 is `NSRectEdgeMinY`.
        unsafe {
            let _: () = msg_send![
                &*picker,
                showRelativeToRect: rect,
                ofView: &*view,
                preferredEdge: 1usize
            ];
        }
        true
    })
}
