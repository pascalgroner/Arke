// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! What macOS asks the running Arke to open: folders from Finder ("Open With", `open -a Arke`,
//! a drop on the Dock icon) and from the Dock menu's pinned and recent folders. macOS starts an
//! app once only and sends these to it.

use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui::{App, MenuItem};

use crate::explorer::Services;
use crate::instance::OpenRequest;
use crate::open_request::{handle_open, unix_ms_now};

/// A folder picked in the Dock menu.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = arke, no_json)]
struct OpenFromDock(PathBuf);

/// The path a `file://` URL names.
fn path_of(url: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt as _;
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let mut out = Vec::with_capacity(rest.len());
    let mut bytes = rest.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    // A folder's URL ends in a slash.
    while out.len() > 1 && out.ends_with(b"/") {
        out.pop();
    }
    Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
}

fn open(cx: &mut App, services: &Services, path: PathBuf) {
    let request = OpenRequest {
        path: Some(path),
        bench: None,
        bench_out: None,
        launched_unix_ms: unix_ms_now(),
        page: None,
        new_window: false,
        from_handler: false,
    };
    handle_open(cx, services, request, Instant::now());
}

/// Opens what the Dock menu and the URLs from `urls` name.
pub(crate) fn follow(cx: &mut App, services: &Services, urls: flume::Receiver<Vec<String>>) {
    let dock = services.clone();
    cx.on_action(move |folder: &OpenFromDock, cx| open(cx, &dock, folder.0.clone()));
    let services = services.clone();
    cx.spawn(async move |cx| {
        while let Ok(urls) = urls.recv_async().await {
            for path in urls.iter().filter_map(|url| path_of(url)) {
                cx.update(|cx| open(cx, &services, path));
            }
        }
    })
    .detach();
}

/// The Dock menu: the pinned folders, then the recent ones that aren't pinned.
pub(crate) fn set_dock_menu(pinned: &[PathBuf], recent: &[PathBuf], cx: &App) {
    let item = |path: &Path| {
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        MenuItem::action(name, OpenFromDock(path.to_path_buf()))
    };
    let mut items: Vec<MenuItem> = pinned.iter().map(|p| item(p)).collect();
    let recent: Vec<MenuItem> = recent
        .iter()
        .filter(|p| !pinned.contains(p))
        .map(|p| item(p))
        .collect();
    if !items.is_empty() && !recent.is_empty() {
        items.push(MenuItem::separator());
    }
    items.extend(recent);
    cx.set_dock_menu(items);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_url_names_its_path() {
        let path = |u| path_of(u).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(
            path("file:///Users/me/My%20Files/").as_deref(),
            Some("/Users/me/My Files")
        );
        assert_eq!(path("file://localhost/tmp").as_deref(), Some("/tmp"));
        assert_eq!(path("file:///").as_deref(), Some("/"));
        assert_eq!(path("https://example.com/x"), None);
        assert_eq!(path("file://server/share"), None);
    }
}
