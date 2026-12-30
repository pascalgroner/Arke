// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! System queries (`platform/sys.rs`) on macOS: what is ported, over the stand-ins.

use std::path::{Path, PathBuf};

pub(crate) use super::super::unported::sys::*;
pub(crate) use arke_platform::macos::secrets::Keychain as SystemSecrets;

/// WebDAV over the same HTTP stack as on Linux.
pub(crate) fn webdav_transport() -> Option<std::sync::Arc<dyn arke_remote::dav::Transport>> {
    arke_platform::macos::dav::webdav_transport()
}

/// Waits, at most `timeout`, until the process `pid` has ended: the new version started by an
/// update waits for the old one.
pub(crate) fn wait_for_process(pid: u32, timeout: std::time::Duration) {
    arke_platform::macos::system::wait_for_process(pid, timeout);
}

/// Where the file systems are mounted now: the volumes thumbnails and icons read from files go by
/// (`media::mount_root`). Background thread.
pub(crate) fn mount_points() -> Vec<PathBuf> {
    arke_platform::macos::system::mount_points()
}

/// The mount point `path` is on, the part a drive letter is on Windows: what a drag compares to
/// tell a move from a copy. The mount table is read again at most every two seconds, from memory,
/// so the UI thread may ask.
pub(crate) fn mount_point_of(path: &Path) -> Option<PathBuf> {
    /// The mount points and when they were read.
    static POINTS: parking_lot::Mutex<Option<(std::time::Instant, Vec<PathBuf>)>> =
        parking_lot::Mutex::new(None);
    let mut points = POINTS.lock();
    let fresh = points
        .as_ref()
        .is_some_and(|(read, _)| read.elapsed() < std::time::Duration::from_secs(2));
    if !fresh {
        *points = Some((std::time::Instant::now(), mount_points()));
    }
    crate::media::mount_root(&points.as_ref()?.1, path)
}
