// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The system's own icons for files, folders and types, as Finder draws them.

use std::path::Path;

use arke_core::thumbs::Thumbnail;
use objc2::AllocAnyThread as _;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

/// The size drawn when none is asked for, and the most there is.
const LARGEST: u32 = 256;

/// The icon of the item at `path`, `px` wide (0: the largest), as Finder shows it: an app's own,
/// a volume's, a folder's, else its type's. Background thread.
pub fn of_path(path: &Path, px: u32) -> Option<Thumbnail> {
    // The system answers a path it can't find with a blank page.
    path.symlink_metadata().ok()?;
    let path = NSString::from_str(path.to_str()?);
    autoreleasepool(|_| drawn(&NSWorkspace::sharedWorkspace().iconForFile(&path), px))
}

/// The icon of files of a type: an extension (`txt`) or a type identifier (`public.folder`).
/// Background thread.
pub fn of_type(kind: &str, px: u32) -> Option<Thumbnail> {
    let kind = NSString::from_str(kind);
    autoreleasepool(|_| {
        #[expect(
            deprecated,
            reason = "its successor takes a `UTType`, a framework more for the same picture"
        )]
        let image = NSWorkspace::sharedWorkspace().iconForFileType(&kind);
        drawn(&image, px)
    })
}

/// `image` drawn into a square `px` wide, as RGBA with straight alpha.
fn drawn(image: &NSImage, px: u32) -> Option<Thumbnail> {
    let px = if px == 0 { LARGEST } else { px.min(LARGEST) };
    let side = isize::try_from(px).ok()?;
    // SAFETY: with no planes given, the bitmap makes its own buffer for the size and layout
    // named here: 8 bits for each of 4 samples, `side * 4` bytes in a row.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            side,
            side,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            side * 4,
            32,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    let extent = NSSize::new(f64::from(px), f64::from(px));
    image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), extent));
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    let data = bitmap.bitmapData();
    if data.is_null() || bitmap.bytesPerRow() != side * 4 {
        return None;
    }
    let len = usize::try_from(side * side * 4).ok()?;
    // SAFETY: the bitmap's buffer has `side` rows of `side * 4` bytes (checked above), and the
    // bitmap lives past this copy.
    let mut rgba = unsafe { std::slice::from_raw_parts(data, len) }.to_vec();
    // Drawn with alpha multiplied in; the app wants it apart.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for colour in &mut pixel[..3] {
                let straight = (u32::from(*colour) * 255 + alpha / 2) / alpha;
                *colour = u8::try_from(straight).unwrap_or(u8::MAX);
            }
        }
    }
    Some(Thumbnail {
        width: px,
        height: px,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opaque(icon: &arke_core::thumbs::Thumbnail) -> usize {
        icon.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255)
            .count()
    }

    #[test]
    fn an_item_has_an_icon_of_the_size_asked_for() {
        let tmp = tempfile::tempdir().unwrap();
        let text = tmp.path().join("notes.txt");
        std::fs::write(&text, b"x").unwrap();
        let file = of_path(&text, 64).unwrap();
        let folder = of_path(tmp.path(), 64).unwrap();
        for icon in [&file, &folder] {
            assert_eq!((icon.width, icon.height), (64, 64));
            assert_eq!(icon.rgba.len(), 64 * 64 * 4);
            assert!(opaque(icon) > 500, "something is drawn");
        }
        assert_ne!(file.rgba, folder.rgba);
    }

    #[test]
    fn a_type_has_an_icon_without_a_file_of_it() {
        let folder = of_type("public.folder", 32).unwrap();
        let text = of_type("txt", 32).unwrap();
        assert_eq!((text.width, text.height), (32, 32));
        assert_ne!(folder.rgba, text.rgba);
    }

    /// 0 asks for the largest there is.
    #[test]
    fn no_size_is_a_large_one() {
        assert_eq!(of_type("txt", 0).unwrap().width, 256);
    }

    #[test]
    fn what_is_not_there_has_none() {
        assert_eq!(of_path(std::path::Path::new("/no/such/item"), 32), None);
    }
}
