// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The services and Quick Actions other programs offer for files, as Finder's menu lists them:
//! what each bundle's `Info.plist` declares under `NSServices`, run with `NSPerformService`.

use std::path::{Path, PathBuf};
use std::process::Command;

use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSString, NSURL};

/// One command another program offers for files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    /// Its menu title, which also names it to the system.
    pub title: String,
    /// The uniform type identifiers it takes.
    pub types: Vec<String>,
}

/// The services of files declared in `info`, an `Info.plist` as JSON.
fn declared(info: &serde_json::Value) -> Vec<Service> {
    let strings = |value: &serde_json::Value| -> Vec<String> {
        value.as_array().map_or_else(Vec::new, |list| {
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
    };
    let Some(entries) = info["NSServices"].as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let title = entry["NSMenuItem"]["default"].as_str()?.to_owned();
            let mut types = strings(&entry["NSSendFileTypes"]);
            // The older way to say "files": by what is put on the pasteboard.
            let takes_files = strings(&entry["NSSendTypes"])
                .iter()
                .any(|t| t == "NSFilenamesPboardType" || t == "public.file-url");
            if types.is_empty() && takes_files {
                types.push("public.item".to_owned());
            }
            (!types.is_empty()).then_some(Service { title, types })
        })
        .collect()
}

/// The bundles that may declare services: the user's and the system's Services folders and
/// applications.
fn bundles(home: &Path) -> Vec<PathBuf> {
    [
        home.join("Library/Services"),
        PathBuf::from("/Library/Services"),
        home.join("Applications"),
        PathBuf::from("/Applications"),
        PathBuf::from("/Applications/Utilities"),
    ]
    .iter()
    .filter_map(|folder| std::fs::read_dir(folder).ok())
    .flatten()
    .filter_map(Result::ok)
    .map(|entry| entry.path())
    .filter(|path| {
        path.extension()
            .is_some_and(|e| e == "app" || e == "workflow" || e == "service")
    })
    .collect()
}

fn read(plist: &Path) -> Vec<Service> {
    // Most have none: only those that name the key are converted.
    let named =
        std::fs::read(plist).is_ok_and(|bytes| bytes.windows(10).any(|w| w == b"NSServices"));
    if !named {
        return Vec::new();
    }
    Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(plist)
        .output()
        .ok()
        .and_then(|out| serde_json::from_slice(&out.stdout).ok())
        .map_or_else(Vec::new, |info| declared(&info))
}

/// Every service for files, by title. Reads the disk: background thread.
pub fn list(home: &Path) -> Vec<Service> {
    let mut services: Vec<Service> = bundles(home)
        .iter()
        .flat_map(|bundle| read(&bundle.join("Contents/Info.plist")))
        .collect();
    services.sort_by(|a, b| a.title.cmp(&b.title));
    services.dedup_by(|a, b| a.title == b.title);
    services
}

#[link(name = "UniformTypeIdentifiers", kind = "framework")]
unsafe extern "C" {}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    fn NSPerformService(item: &NSString, pasteboard: &AnyObject) -> Bool;
}

/// The system's type of `uti`, `None` when it knows no such type.
fn uti_type(uti: &str) -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"UTType")?;
    // SAFETY: `+[UTType typeWithIdentifier:]` takes a string and returns a type or nil.
    unsafe { msg_send![class, typeWithIdentifier: &*NSString::from_str(uti)] }
}

/// Whether `service` takes all of `items` (path, whether it is a folder).
pub fn suits(service: &Service, items: &[(PathBuf, bool)]) -> bool {
    autoreleasepool(|_| {
        let wanted: Vec<_> = service.types.iter().filter_map(|t| uti_type(t)).collect();
        !items.is_empty()
            && items.iter().all(|(path, is_dir)| {
                let extension = path.extension().map(|e| e.to_string_lossy().into_owned());
                let own = if *is_dir && extension.is_none() {
                    uti_type("public.folder")
                } else {
                    extension.and_then(|e| {
                        let class = AnyClass::get(c"UTType")?;
                        // SAFETY: as above, by file name extension.
                        unsafe {
                            msg_send![class, typeWithFilenameExtension: &*NSString::from_str(&e)]
                        }
                    })
                };
                // A file of an unknown kind is still data.
                let Some(own) = own.or_else(|| uti_type("public.data")) else {
                    return false;
                };
                wanted.iter().any(|want| {
                    // SAFETY: `-[UTType conformsToType:]` takes a type and returns a flag.
                    let conforms: Bool = unsafe { msg_send![&*own, conformsToType: &**want] };
                    conforms.as_bool()
                })
            })
    })
}

/// Hands `paths` to the service titled `title`, on the main thread, which it waits for.
pub fn perform(title: &str, paths: &[PathBuf]) -> bool {
    if objc2::MainThreadMarker::new().is_some() {
        return perform_here(title, paths);
    }
    let mut done = false;
    dispatch2::DispatchQueue::main().exec_sync(|| done = perform_here(title, paths));
    done
}

fn perform_here(title: &str, paths: &[PathBuf]) -> bool {
    autoreleasepool(|_| {
        let Some(class) = AnyClass::get(c"NSPasteboard") else {
            return false;
        };
        let urls: Vec<Retained<NSURL>> = paths
            .iter()
            .filter_map(|path| NSURL::from_file_path(path))
            .collect();
        let urls = objc2_foundation::NSArray::from_retained_slice(&urls);
        // SAFETY: a pasteboard of its own, cleared by the system; `writeObjects:` takes an
        // array of objects that can be written to it, which file URLs can.
        let pasteboard: Option<Retained<AnyObject>> =
            unsafe { msg_send![class, pasteboardWithUniqueName] };
        let Some(pasteboard) = pasteboard else {
            return false;
        };
        // SAFETY: as above.
        let written: Bool = unsafe { msg_send![&*pasteboard, writeObjects: &*urls] };
        // SAFETY: the function takes the title and a pasteboard, both alive for the call.
        written.as_bool()
            && unsafe { NSPerformService(&NSString::from_str(title), &pasteboard) }.as_bool()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_action_and_an_apps_file_service_are_read() {
        let info = serde_json::json!({"NSServices": [
            {"NSMenuItem": {"default": "Send"}, "NSSendFileTypes": ["public.image"]},
            {"NSMenuItem": {"default": "New Tab Here"}, "NSSendTypes": ["NSFilenamesPboardType"]},
            {"NSMenuItem": {"default": "Translate text"}, "NSSendTypes": ["NSStringPboardType"]},
        ]});
        let found = declared(&info);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].types, ["public.image"]);
        assert_eq!(found[1].types, ["public.item"]);
    }

    #[test]
    fn a_service_takes_only_its_types() {
        let images = Service {
            title: String::new(),
            types: vec!["public.image".to_owned()],
        };
        let file = |name: &str| (PathBuf::from(name), false);
        assert!(suits(&images, &[file("/a.png")]));
        assert!(!suits(&images, &[file("/a.png"), file("/b.txt")]));
        assert!(!suits(&images, &[]));
        let any = Service {
            title: String::new(),
            types: vec!["public.item".to_owned()],
        };
        assert!(suits(&any, &[file("/b.zzz"), (PathBuf::from("/d"), true)]));
    }
}
