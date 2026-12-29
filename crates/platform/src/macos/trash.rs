// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The system's Trash, through `NSFileManager`, so Finder can show and empty it. Each volume has
//! its own. Undo moves an item back out of it (`file_ops.rs` renames it to where it was).

use std::io;
use std::path::{Path, PathBuf};

use objc2::rc::autoreleasepool;
use objc2_foundation::{NSError, NSFileManager, NSURL};

/// Foundation's error codes (`FoundationErrors.h`).
const NO_SUCH_FILE: isize = 4;
const NO_PERMISSION: isize = 513;
const FEATURE_UNSUPPORTED: isize = 3328;

/// An item now in the Trash.
pub struct Trashed {
    /// Where it is there.
    pub in_trash: PathBuf,
}

fn io_error(error: &NSError) -> io::Error {
    let text = error.localizedDescription().to_string();
    let kind = match error.code() {
        NO_SUCH_FILE => io::ErrorKind::NotFound,
        NO_PERMISSION => io::ErrorKind::PermissionDenied,
        // A volume without a Trash (many network shares): the app asks about deleting for good.
        FEATURE_UNSUPPORTED => io::ErrorKind::Unsupported,
        _ => io::ErrorKind::Other,
    };
    io::Error::new(kind, text)
}

/// Puts `path` in the Trash (a link as the link); a name taken there gets another.
pub fn trash(path: &Path) -> io::Result<Trashed> {
    autoreleasepool(|_| {
        let url = NSURL::from_file_path(path).ok_or(io::ErrorKind::InvalidInput)?;
        let mut moved = None;
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, Some(&mut moved))
            .map_err(|error| io_error(&error))?;
        let in_trash = moved
            .and_then(|url| url.to_file_path())
            .ok_or_else(|| io::Error::other("the system did not say where the item went"))?;
        Ok(Trashed { in_trash })
    })
}

/// The system records where an item came from for Finder alone: it can't be asked, so only the
/// undo, which knows, puts items back.
pub fn restore(_in_trash: &Path) -> io::Result<PathBuf> {
    Err(io::ErrorKind::Unsupported.into())
}
