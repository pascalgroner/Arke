// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The apps that open a file: what Finder's "Open With" lists.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use objc2::rc::autoreleasepool;
use objc2::sel;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSFileManager, NSObjectProtocol as _, NSString, NSURL};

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

/// Asks the user for an app, in the system's own dialog; `None` when they cancel. Waits for the
/// answer.
pub fn choose() -> io::Result<Option<PathBuf>> {
    /// A fixed script: nothing of a file or its name goes into it.
    const ASK: &str = "POSIX path of (choose file of type {\"com.apple.application-bundle\"} \
                       default location (path to applications folder))";
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", ASK])
        .output()?;
    if out.status.success() {
        let path = String::from_utf8_lossy(&out.stdout);
        let path = path.trim_end_matches(['\n', '/']);
        return Ok((!path.is_empty()).then(|| PathBuf::from(path)));
    }
    let error = String::from_utf8_lossy(&out.stderr);
    // AppleScript's "user canceled".
    if error.contains("-128") {
        Ok(None)
    } else {
        Err(io::Error::other(error.trim().to_owned()))
    }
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
