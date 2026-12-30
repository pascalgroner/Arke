// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The apps that open a file: what Finder's "Open With" lists.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel, NSWorkspace};
use objc2_foundation::{NSArray, NSFileManager, NSObjectProtocol as _, NSString, NSURL};

/// An app, by where it is and what Finder calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// The app's bundle.
    pub path: PathBuf,
    /// Without `.app`, in the system's language.
    pub name: String,
}

fn url_of(path: &Path) -> Option<objc2::rc::Retained<NSURL>> {
    path.symlink_metadata().ok()?;
    Some(NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?)))
}

fn app_at(url: &NSURL) -> Option<App> {
    let path = url.path()?;
    let name = NSFileManager::defaultManager()
        .displayNameAtPath(&path)
        .to_string();
    let name = name.strip_suffix(".app").unwrap_or(&name).to_owned();
    Some(App {
        path: PathBuf::from(path.to_string()),
        name,
    })
}

/// The app a double click opens the file at `path` with.
pub fn default_for(path: &Path) -> Option<App> {
    autoreleasepool(|_| {
        let url = url_of(path)?;
        app_at(&*NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url)?)
    })
}

/// The apps that can open the file at `path`, its default one first, each name once. Before
/// macOS 12, which can't list them, the default one alone.
pub fn for_file(path: &Path) -> Vec<App> {
    let first = default_for(path);
    let others = autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        let Some(url) = url_of(path) else {
            return Vec::new();
        };
        if !workspace.respondsToSelector(sel!(URLsForApplicationsToOpenURL:)) {
            return Vec::new();
        }
        let mut apps: Vec<App> = workspace
            .URLsForApplicationsToOpenURL(&url)
            .iter()
            .filter_map(|url| app_at(&url))
            .collect();
        apps.sort_by_cached_key(|app| app.name.to_lowercase());
        apps
    });
    // One app is often installed twice (a copy in Downloads, the system's own).
    let mut seen = HashSet::new();
    first
        .into_iter()
        .chain(others)
        .filter(|app| seen.insert(app.name.clone()))
        .collect()
}

/// Asks the user for an app, in the system's own panel; `None` when they cancel. Waits for the
/// answer, so it is not for the main thread, where the panel is shown.
///
/// The panel is Arke's own: one asked of another program (`osascript`) comes up without the
/// keyboard, as macOS no longer lets that program take it.
pub fn choose() -> io::Result<Option<PathBuf>> {
    if MainThreadMarker::new().is_some() {
        return Err(io::Error::other(
            "the app panel was asked for on the main thread",
        ));
    }
    let (tx, rx) = mpsc::sync_channel(1);
    dispatch2::DispatchQueue::main().exec_async(move || ask_here(tx));
    rx.recv().map_err(io::Error::other)
}

/// Shows the panel and sends what is picked to `tx`.
fn ask_here(tx: mpsc::SyncSender<Option<PathBuf>>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&NSString::from_str(
        "/Applications",
    ))));
    panel.setAllowsMultipleSelection(false);
    // An app is a folder, which the panel takes as one file.
    panel.setCanChooseDirectories(false);
    let types = NSArray::from_retained_slice(&[NSString::from_str("app")]);
    // SAFETY: `-[NSSavePanel setAllowedFileTypes:]` takes an array of extensions.
    let () = unsafe { msg_send![&*panel, setAllowedFileTypes: &*types] };
    let asked = panel.clone();
    let done = RcBlock::new(move |answer: NSModalResponse| {
        let path = (answer == NSModalResponseOK)
            .then(|| asked.URL()?.path())
            .flatten()
            .map(|path| PathBuf::from(path.to_string()));
        // Nobody waits only when Arke is closing.
        let _ = tx.send(path);
    });
    panel.beginWithCompletionHandler(&done);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_file_has_apps_the_default_one_first() {
        let tmp = tempfile::tempdir().unwrap();
        let text = tmp.path().join("notes.txt");
        std::fs::write(&text, b"x").unwrap();
        let apps = for_file(&text);
        assert!(apps.iter().any(|a| a.name == "TextEdit"), "{apps:?}");
        assert_eq!(apps.first(), default_for(&text).as_ref());
        for app in &apps {
            assert!(app.path.is_dir(), "{}", app.path.display());
            assert!(!app.name.contains(".app"), "{}", app.name);
        }
        let mut names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), apps.len(), "each name once");
    }

    #[test]
    fn what_is_not_there_has_none() {
        let gone = std::path::Path::new("/no/such/file.txt");
        assert_eq!(for_file(gone), []);
        assert_eq!(default_for(gone), None);
    }
}
