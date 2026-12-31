// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Files and text on the system's clipboard (`NSPasteboard`), as Finder reads and writes them:
//! one item per file, holding its file URL. Finder has no "cut": it is marked with a type of
//! Arke's own, so other programs take a copy.

use std::path::PathBuf;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL, NSPasteboardTypeString,
    NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSString, NSURL};

use crate::error::PlatformError;
use crate::types::ClipboardFiles;

/// Marks files as cut.
const CUT: &str = "io.github.pascalgroner.Talaria.cut";

/// The clipboard every program shares.
pub fn general() -> Retained<NSPasteboard> {
    NSPasteboard::generalPasteboard()
}

/// Which content `board` holds: another number after every change.
pub fn seq(board: &NSPasteboard) -> u32 {
    // Only compared for equality: the low bits will do.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a count compared for equality"
    )]
    let count = board.changeCount() as u32;
    count
}

/// Puts `files` on `board`; returns [`seq`] of them.
pub fn set_files(board: &NSPasteboard, files: &ClipboardFiles) -> Result<u32, PlatformError> {
    if files.paths.is_empty() {
        return Err(PlatformError::ClipboardEmpty);
    }
    autoreleasepool(|_| {
        let mut items = Vec::with_capacity(files.paths.len());
        for path in &files.paths {
            let url = NSURL::from_file_path(path)
                .and_then(|url| url.absoluteString())
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
            let item = NSPasteboardItem::new();
            // SAFETY: a constant string of AppKit's.
            item.setString_forType(&url, unsafe { NSPasteboardTypeFileURL });
            if files.cut {
                item.setString_forType(&NSString::from_str("1"), &NSString::from_str(CUT));
            }
            items.push(ProtocolObject::<dyn NSPasteboardWriting>::from_retained(
                item,
            ));
        }
        board.clearContents();
        if board.writeObjects(&NSArray::from_retained_slice(&items)) {
            Ok(seq(board))
        } else {
            Err(PlatformError::ClipboardBusy)
        }
    })
}

/// The files `board` holds, with [`seq`] of them; `None` where it holds none.
pub fn files(board: &NSPasteboard) -> Option<(ClipboardFiles, u32)> {
    autoreleasepool(|_| {
        let seq = seq(board);
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut cut = false;
        for item in board.pasteboardItems()?.to_vec() {
            // SAFETY: a constant string of AppKit's.
            let Some(text) = item.stringForType(unsafe { NSPasteboardTypeFileURL }) else {
                continue;
            };
            // Finder writes file reference URLs (`/.file/id=…`): the URL's path resolves them.
            // `path`, not the file system representation, which would decompose letters (`é`)
            // and name the file otherwise than its folder lists it.
            if let Some(path) = NSURL::URLWithString(&text).and_then(|url| url.path()) {
                paths.push(PathBuf::from(path.to_string()));
                cut |= item.stringForType(&NSString::from_str(CUT)).is_some();
            }
        }
        (!paths.is_empty()).then_some((ClipboardFiles { paths, cut }, seq))
    })
}

/// Empties `board` if it still holds what [`seq`] gave `of` (a cut that was pasted).
pub fn clear_if(board: &NSPasteboard, of: u32) {
    if seq(board) == of {
        board.clearContents();
    }
}

/// Puts `text` on `board`.
pub fn set_text(board: &NSPasteboard, text: &str) -> Result<(), PlatformError> {
    board.clearContents();
    // SAFETY: a constant string of AppKit's.
    if board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }) {
        Ok(())
    } else {
        Err(PlatformError::ClipboardBusy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a clipboard of the test's own: the user's is left alone.
    #[test]
    fn files_go_on_and_come_back() {
        let board = NSPasteboard::pasteboardWithUniqueName();
        assert_eq!(files(&board), None);
        for cut in [false, true] {
            let put = ClipboardFiles {
                paths: vec!["/tmp/a b é.txt".into(), "/tmp/#2 100%".into()],
                cut,
            };
            let number = set_files(&board, &put).unwrap();
            assert_eq!(files(&board), Some((put, number)));
        }
        let number = seq(&board);
        clear_if(&board, number.wrapping_add(1));
        assert!(files(&board).is_some(), "another content is left");
        clear_if(&board, number);
        assert_eq!(files(&board), None);
    }
}
