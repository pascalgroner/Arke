// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! What else the file view asks of macOS: opening files, the local time and disk space.

use std::ffi::{CString, OsStr};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// The system's program that opens a file with its default application, as a double click in
/// Finder does.
const OPEN: &str = "/usr/bin/open";

/// Runs `/usr/bin/open` with `args`; it returns once the application was asked. Paths given to
/// it must be absolute, so none is taken for an option.
fn open_command(args: &[&OsStr]) -> io::Result<()> {
    let out = Command::new(OPEN).args(args).output()?;
    if out.status.success() {
        return Ok(());
    }
    Err(io::Error::other(
        String::from_utf8_lossy(&out.stderr).trim().to_owned(),
    ))
}

fn absolute(path: &Path) -> io::Result<&OsStr> {
    if path.is_absolute() {
        Ok(path.as_os_str())
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}

/// Opens `path` with its default application.
pub fn open(path: &Path) -> io::Result<()> {
    open_command(&[absolute(path)?])
}

/// Shows `path` in Finder, selected in its folder.
pub fn reveal(path: &Path) -> io::Result<()> {
    open_command(&[OsStr::new("-R"), absolute(path)?])
}

/// Opens Terminal in `folder`.
pub fn open_terminal(folder: &Path) -> io::Result<()> {
    open_command(&[OsStr::new("-a"), OsStr::new("Terminal"), absolute(folder)?])
}

/// `time` in the local time zone: year, month, day, hour, minute, second.
pub fn local_parts(time: SystemTime) -> Option<[u16; 6]> {
    let secs = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => libc::time_t::try_from(after.as_secs()).ok()?,
        Err(before) => -libc::time_t::try_from(before.duration().as_secs()).ok()?,
    };
    let mut parts = std::mem::MaybeUninit::<libc::tm>::zeroed();
    // SAFETY: both point to values alive for the call; `parts` has room for a `tm`.
    if unsafe { libc::localtime_r(&raw const secs, parts.as_mut_ptr()) }.is_null() {
        return None;
    }
    // SAFETY: `localtime_r` succeeded, so it wrote the whole struct.
    let parts = unsafe { parts.assume_init() };
    Some([
        u16::try_from(parts.tm_year + 1900).ok()?,
        u16::try_from(parts.tm_mon + 1).ok()?,
        u16::try_from(parts.tm_mday).ok()?,
        u16::try_from(parts.tm_hour).ok()?,
        u16::try_from(parts.tm_min).ok()?,
        u16::try_from(parts.tm_sec).ok()?,
    ])
}

fn statfs(path: &Path) -> Option<libc::statfs> {
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: `c_path` is a NUL-terminated string alive for the call, and `stat` has room for
    // what the system writes.
    if unsafe { libc::statfs(c_path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: `statfs` returned 0, so it wrote the whole struct.
    Some(unsafe { stat.assume_init() })
}

/// Free and total bytes of the disk `path` is on, as the user sees them.
pub fn space(path: &Path) -> Option<(u64, u64)> {
    let stat = statfs(path)?;
    let block = u64::from(stat.f_bsize);
    Some((
        stat.f_bavail.saturating_mul(block),
        stat.f_blocks.saturating_mul(block),
    ))
}

/// Whether the disk `path` is on is part of this computer (not a network share).
pub fn is_local(path: &Path) -> bool {
    statfs(path).is_some_and(|stat| stat.f_flags & libc::MNT_LOCAL.cast_unsigned() != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_startup_disk_is_local_and_has_space() {
        assert!(is_local(Path::new("/")));
        let (free, total) = space(Path::new("/")).unwrap();
        assert!(free > 0 && free <= total);
        assert!(local_parts(SystemTime::now()).unwrap()[0] >= 2026);
        assert_eq!(
            open(Path::new("relative")).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
