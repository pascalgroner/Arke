// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! What else the file view asks of macOS: opening files, the local time and disk space.

use std::ffi::{CString, OsStr, OsString};
use std::io;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};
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

/// Opens `files` with the app at `app`.
pub fn open_with(app: &Path, files: &[PathBuf]) -> io::Result<()> {
    let mut args = vec![OsStr::new("-a"), absolute(app)?];
    for file in files {
        args.push(absolute(file)?);
    }
    open_command(&args)
}

/// Shows `path` in Finder, selected in its folder.
pub fn reveal(path: &Path) -> io::Result<()> {
    open_command(&[OsStr::new("-R"), absolute(path)?])
}

/// Opens Terminal in `folder`.
pub fn open_terminal(folder: &Path) -> io::Result<()> {
    open_command(&[OsStr::new("-a"), OsStr::new("Terminal"), absolute(folder)?])
}

/// The arguments of `line`, a command line as Arke writes it: split at spaces outside double
/// quotes, which are removed. No path it puts there holds a quote.
fn command_words(line: &OsStr) -> Vec<OsString> {
    let mut words = Vec::new();
    let mut word: Option<Vec<u8>> = None;
    let mut quoted = false;
    for &byte in line.as_bytes() {
        match byte {
            b'"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            b' ' | b'\t' if !quoted => {
                words.extend(word.take().map(OsString::from_vec));
            }
            _ => word.get_or_insert_default().push(byte),
        }
    }
    words.extend(word.map(OsString::from_vec));
    words
}

/// Starts `program` with the arguments of `line` in `dir`, and doesn't wait for it.
pub fn run(program: &Path, line: &OsStr, dir: &Path) -> io::Result<()> {
    let mut child = Command::new(program)
        .args(command_words(line))
        .current_dir(dir)
        .spawn()?;
    // Waited for on a thread of its own, so it leaves no dead process behind.
    std::thread::spawn(move || child.wait());
    Ok(())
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

/// Where file systems are mounted, from the mount table. Asks no disk or server, but reads it
/// afresh each time: background thread.
pub fn mount_points() -> Vec<PathBuf> {
    // SAFETY: with no buffer, it only says how many there are.
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    // Room for a few that are mounted meanwhile.
    let room = count + 4;
    let mut table: Vec<libc::statfs> = Vec::with_capacity(room);
    let Ok(bytes) = libc::c_int::try_from(room * size_of::<libc::statfs>()) else {
        return Vec::new();
    };
    // SAFETY: `table` has room for `bytes` bytes of entries.
    let written = unsafe { libc::getfsstat(table.as_mut_ptr(), bytes, libc::MNT_NOWAIT) };
    let Ok(written) = usize::try_from(written) else {
        return Vec::new();
    };
    // SAFETY: the system wrote that many whole entries, no more than there is room for.
    unsafe { table.set_len(written.min(room)) };
    table
        .iter()
        .map(|mount| {
            // SAFETY: the name is NUL-terminated within its array.
            let name = unsafe { std::ffi::CStr::from_ptr(mount.f_mntonname.as_ptr()) };
            PathBuf::from(OsStr::from_bytes(name.to_bytes()))
        })
        .collect()
}

/// Waits, at most `timeout`, until the process `pid` has ended. Blocks.
pub fn wait_for_process(pid: u32, timeout: std::time::Duration) {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return;
    };
    let end = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < end {
        // SAFETY: signal 0 sends nothing, it only says whether the process is there.
        if unsafe { libc::kill(pid, 0) } != 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Unmounts and ejects the disk or share mounted at `root`, as Finder's Eject does. Refused
/// while a program holds it. Background thread.
pub fn eject(root: &Path) -> io::Result<()> {
    objc2::rc::autoreleasepool(|_| {
        let url = objc2_foundation::NSURL::from_directory_path(root)
            .ok_or(io::ErrorKind::InvalidInput)?;
        objc2_app_kit::NSWorkspace::sharedWorkspace()
            .unmountAndEjectDeviceAtURL_error(&url)
            .map_err(|error| io::Error::other(error.localizedDescription().to_string()))
    })
}

/// Up to `limit` files and folders whose name holds `text`, from Spotlight's index. It leaves
/// out what Spotlight does: system folders, hidden files and disks it was told not to index.
/// Blocks: background thread.
pub fn spotlight(text: &str, limit: usize) -> io::Result<Vec<PathBuf>> {
    use std::io::BufRead as _;
    let mut child = Command::new("/usr/bin/mdfind")
        .args(["-0", "-name"])
        .arg(text)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let found = child.stdout.take().map(|out| {
        io::BufReader::new(out)
            .split(0)
            .map_while(Result::ok)
            .map(|path| PathBuf::from(OsString::from_vec(path)))
            .take(limit)
            .collect()
    });
    // Enough was read: it needn't go on.
    let _ = child.kill();
    let _ = child.wait();
    Ok(found.unwrap_or_default())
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

    #[test]
    fn the_mount_points_hold_the_startup_disk() {
        let points = mount_points();
        assert!(points.contains(&PathBuf::from("/")), "{points:?}");
        assert!(points.iter().all(|p| p.is_absolute()));
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;

    fn split(line: &str) -> Vec<String> {
        command_words(OsStr::new(line))
            .iter()
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_command_line_splits_at_spaces_outside_quotes() {
        assert_eq!(
            split(r#"--follow "/a b/x.log" /c"#),
            ["--follow", "/a b/x.log", "/c"]
        );
        assert_eq!(split(r#"--name="a b".bak  """#), ["--name=a b.bak", ""]);
        assert!(split("  ").is_empty());
    }

    #[test]
    fn a_command_runs_in_the_folder_given() {
        let dir = std::env::temp_dir().join(format!("arke-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        run(
            Path::new("/usr/bin/touch"),
            OsStr::new(r#""made here""#),
            &dir,
        )
        .unwrap();
        let made = dir.join("made here");
        for _ in 0..200 {
            if made.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(made.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
