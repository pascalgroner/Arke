// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Quick Look for what Arke doesn't show itself: the system's preview (`QLPreviewView`), which
//! also plays videos and sound, in a panel of its own. The panel doesn't take the keyboard, so
//! the file list keeps it: Space closes the panel and the arrows go on moving the selection.
//! Main thread only; elsewhere nothing happens.

use std::cell::RefCell;
use std::path::Path;

use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL};

#[link(name = "Quartz", kind = "framework")]
unsafe extern "C" {}

/// Titled, closable, resizable, a utility panel that doesn't activate.
const STYLE: usize = 1 | 2 | 8 | (1 << 4) | (1 << 7);
/// `NSBackingStoreBuffered`.
const BUFFERED: usize = 2;
/// Width and height follow the window's.
const FILL: usize = 2 | 16;

/// One Objective-C message to a system object, with the argument types its method declares.
macro_rules! send {
    ($($message:tt)*) => {{
        // SAFETY: the receivers are `NSPanel`, its content view and `QLPreviewView`, sent their
        // documented methods with those methods' argument and return types.
        unsafe { msg_send![$($message)*] }
    }};
}

struct Panel {
    window: Retained<AnyObject>,
    view: Retained<AnyObject>,
    /// What it shows: asked for again, a video goes on playing.
    shows: Option<std::path::PathBuf>,
}

thread_local! {
    /// Made at the first use and kept.
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

fn make() -> Option<Panel> {
    let window_class = AnyClass::get(c"NSPanel")?;
    let view_class = AnyClass::get(c"QLPreviewView")?;
    let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(760., 520.));
    let window: Allocated<AnyObject> = send![window_class, alloc];
    let window: Option<Retained<AnyObject>> = send![
        window,
        initWithContentRect: frame,
        styleMask: STYLE,
        backing: BUFFERED,
        defer: Bool::NO
    ];
    let window = window?;
    let view: Allocated<AnyObject> = send![view_class, alloc];
    let view: Option<Retained<AnyObject>> = send![view, initWithFrame: frame, style: 0_usize];
    let view = view?;
    // The panel is kept by `PANEL`, so closing it must not release it.
    let _: () = send![&*window, setReleasedWhenClosed: Bool::NO];
    let _: () = send![&*window, setFloatingPanel: Bool::YES];
    let _: () = send![&*window, setBecomesKeyOnlyIfNeeded: Bool::YES];
    let _: () = send![&*view, setAutostarts: Bool::YES];
    let _: () = send![&*view, setAutoresizingMask: FILL];
    let content: Option<Retained<AnyObject>> = send![&*window, contentView];
    let _: () = send![&*content?, addSubview: &*view];
    let _: () = send![&*window, center];
    Some(Panel {
        window,
        view,
        shows: None,
    })
}

/// Shows `path` in the panel, opening it if it isn't. `false` when it can't be.
pub fn show(path: &Path) -> bool {
    if MainThreadMarker::new().is_none() {
        return false;
    }
    autoreleasepool(|_| {
        let Some(url) = NSURL::from_file_path(path) else {
            return false;
        };
        PANEL.with_borrow_mut(|panel| {
            if panel.is_none() {
                *panel = make();
            }
            let Some(panel) = panel else {
                return false;
            };
            if panel.shows.as_deref() == Some(path) && visible(panel) {
                return true;
            }
            panel.shows = Some(path.to_path_buf());
            let name = path.file_name().map_or_default(|n| n.to_string_lossy());
            let _: () = send![&*panel.view, setPreviewItem: &*url];
            let _: () = send![&*panel.window, setTitle: &*NSString::from_str(&name)];
            let _: () = send![&*panel.window, orderFront: None::<&AnyObject>];
            true
        })
    })
}

/// Closes the panel, which also stops what it plays.
pub fn close() {
    PANEL.with_borrow_mut(|panel| {
        if let Some(panel) = panel {
            panel.shows = None;
            // A nil item empties the view.
            let _: () = send![&*panel.view, setPreviewItem: None::<&AnyObject>];
            let _: () = send![&*panel.window, orderOut: None::<&AnyObject>];
        }
    });
}

fn visible(panel: &Panel) -> bool {
    let visible: Bool = send![&*panel.window, isVisible];
    visible.as_bool()
}

/// Whether the panel is on screen (not closed by its own button either).
pub fn is_shown() -> bool {
    PANEL.with_borrow(|panel| panel.as_ref().is_some_and(visible))
}
