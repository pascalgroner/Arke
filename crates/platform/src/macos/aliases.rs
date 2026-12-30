// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Finder aliases: resolving one, and making one. Symbolic links are not aliases here: the file
//! system follows those itself.

use std::path::{Path, PathBuf};

use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool};
use objc2_foundation::{NSError, NSString, NSURL};

/// `NSURLBookmarkResolutionWithoutUI | NSURLBookmarkResolutionWithoutMounting`: a double click
/// on an alias to an unmounted share asks nothing and waits for nothing.
const QUIETLY: usize = (1 << 8) | (1 << 9);
/// `NSURLBookmarkCreationSuitableForBookmarkFile`.
const FOR_A_FILE: usize = 1 << 10;

/// Where the alias file at `path` leads and whether that is a folder; `None` for anything else,
/// and for an alias whose target can't be reached. Background thread.
pub fn target(path: &Path) -> Option<(PathBuf, bool)> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    autoreleasepool(|_| {
        let url = NSURL::from_file_path(path)?;
        let mut alias: Option<Retained<AnyObject>> = None;
        // SAFETY: `NSURLIsAliasFileKey` is this string; the call fills the two out pointers.
        let read: Bool = unsafe {
            msg_send![
                &*url,
                getResourceValue: &mut alias,
                forKey: &*NSString::from_str("NSURLIsAliasFileKey"),
                error: None::<&mut Option<Retained<NSError>>>
            ]
        };
        let alias = alias.filter(|_| read.as_bool())?;
        // SAFETY: the value of that key is an `NSNumber`, which answers `boolValue`.
        let is_alias: Bool = unsafe { msg_send![&*alias, boolValue] };
        if !is_alias.as_bool() {
            return None;
        }
        // SAFETY: the class method takes a URL, options and an error out pointer.
        let resolved: Option<Retained<NSURL>> = unsafe {
            msg_send![
                objc2::class!(NSURL),
                URLByResolvingAliasFileAtURL: &*url,
                options: QUIETLY,
                error: None::<&mut Option<Retained<NSError>>>
            ]
        };
        let target = resolved?.to_file_path()?;
        let folder = std::fs::metadata(&target).ok()?.is_dir();
        Some((target, folder))
    })
}

/// Makes a Finder alias at `alias` leading to `target`. Background thread.
pub fn create(target: &Path, alias: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(alias).is_ok() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    autoreleasepool(|_| {
        let failed = || std::io::Error::other("the alias could not be made");
        let from = NSURL::from_file_path(target).ok_or_else(failed)?;
        let to = NSURL::from_file_path(alias).ok_or_else(failed)?;
        // SAFETY: options, no resource keys, no relative URL and an error out pointer.
        let data: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                &*from,
                bookmarkDataWithOptions: FOR_A_FILE,
                includingResourceValuesForKeys: None::<&AnyObject>,
                relativeToURL: None::<&NSURL>,
                error: None::<&mut Option<Retained<NSError>>>
            ]
        };
        let data = data.ok_or_else(failed)?;
        // SAFETY: the bookmark data just made, a URL, options and an error out pointer.
        let written: Bool = unsafe {
            msg_send![
                objc2::class!(NSURL),
                writeBookmarkData: &*data,
                toURL: &*to,
                options: FOR_A_FILE,
                error: None::<&mut Option<Retained<NSError>>>
            ]
        };
        if written.as_bool() {
            Ok(())
        } else {
            Err(failed())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_leads_to_its_folder_and_other_files_nowhere() {
        let root = std::env::temp_dir().join(format!("arke-alias-{}", std::process::id()));
        let folder = root.join("folder");
        std::fs::create_dir_all(&folder).unwrap();
        let alias = root.join("to folder");
        create(&folder, &alias).unwrap();
        let (found, is_folder) = target(&alias).unwrap();
        assert_eq!(
            found.canonicalize().unwrap(),
            folder.canonicalize().unwrap()
        );
        assert!(is_folder);
        assert!(create(&folder, &alias).is_err(), "nothing is replaced");
        let plain = root.join("plain.txt");
        std::fs::write(&plain, "x").unwrap();
        assert!(target(&plain).is_none());
        assert!(target(&folder).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
