// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! What Spotlight and Quick Look know about files: the ones used lately, a video's or sound's
//! details, and thumbnails. Asked through the system's tools; everything here blocks.

use std::ffi::OsStr;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use arke_core::media_info::MediaDetails;
use arke_core::thumbs::Thumbnail;

/// How long a tool may take before it is stopped.
const PATIENCE: Duration = Duration::from_secs(20);

/// What `program` prints, stopped after [`PATIENCE`].
fn output(program: &str, args: &[&OsStr]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    // Read on a thread of its own, so a full pipe can't stall the tool while it is waited for.
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.read_to_end(&mut text);
        text
    });
    let end = Instant::now() + PATIENCE;
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(String::from_utf8_lossy(&reader.join().ok()?).into_owned())
}

/// `2026-12-29 10:11:12 +0000`, as Spotlight writes a date (always in UTC).
fn date(text: &str) -> Option<SystemTime> {
    let mut parts = text.split(['-', ' ', ':']);
    let mut next = || parts.next()?.parse::<i64>().ok();
    let (year, month, day) = (next()?, next()?, next()?);
    let (hour, minute, second) = (next()?, next()?, next()?);
    // Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let in_era = year.rem_euclid(400);
    let in_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = in_era * 365 + in_era / 4 - in_era / 100 + in_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let seconds = u64::try_from(days * 86_400 + hour * 3600 + minute * 60 + second).ok()?;
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

/// `mdfind -attr`'s lines, newest first: files of the user's own, not what lies hidden or in
/// `Library`.
fn recent_from(said: &str, home: &Path, limit: usize) -> Vec<(PathBuf, SystemTime)> {
    let mut found: Vec<(PathBuf, SystemTime)> = said
        .lines()
        .filter_map(|line| {
            let (path, used) = line.rsplit_once("kMDItemLastUsedDate = ")?;
            let path = PathBuf::from(path.trim_end());
            let below = path.strip_prefix(home).ok()?;
            let own = !below.starts_with("Library")
                && !below
                    .components()
                    .any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
            own.then(|| Some((path, date(used)?)))?
        })
        .collect();
    found.sort_by_key(|(_, used)| std::cmp::Reverse(*used));
    found.truncate(limit);
    found
}

/// Up to `limit` files under `home` opened in the last 30 days, newest first.
pub fn recent_files(home: &Path, limit: usize) -> Vec<(PathBuf, SystemTime)> {
    let query = "kMDItemLastUsedDate >= $time.today(-30) && \
                 kMDItemContentTypeTree != 'public.folder'";
    let args = [
        "-onlyin".as_ref(),
        home.as_os_str(),
        "-attr".as_ref(),
        "kMDItemLastUsedDate".as_ref(),
        query.as_ref(),
    ];
    output("/usr/bin/mdfind", &args).map_or_default(|said| recent_from(&said, home, limit))
}

/// `mdls`' `name = value` lines as details.
fn media_from(said: &str) -> Option<MediaDetails> {
    let value = |name: &str| {
        said.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == name)
                .then(|| value.trim().parse::<f64>().ok())
                .flatten()
                .filter(|v| *v > 0.0)
        })
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "small, positive numbers"
    )]
    let whole = |v: f64| v.round() as u64;
    let small = |v: f64| u32::try_from(whole(v)).ok();
    let details = MediaDetails {
        width: value("kMDItemPixelWidth").and_then(small),
        height: value("kMDItemPixelHeight").and_then(small),
        duration_ms: value("kMDItemDurationSeconds").map(|s| whole(s * 1000.0)),
        bitrate: value("kMDItemTotalBitRate")
            .or_else(|| value("kMDItemAudioBitRate"))
            .and_then(small),
        frame_rate: None,
    };
    (details != MediaDetails::default()).then_some(details)
}

/// A video's or sound's frame size, length and bit rate, as far as Spotlight has them.
pub fn media_details(path: &Path) -> Option<MediaDetails> {
    let names = [
        "kMDItemPixelWidth",
        "kMDItemPixelHeight",
        "kMDItemDurationSeconds",
        "kMDItemTotalBitRate",
        "kMDItemAudioBitRate",
    ];
    let mut args: Vec<&OsStr> = Vec::new();
    for name in names {
        args.push("-name".as_ref());
        args.push(name.as_ref());
    }
    args.push(path.as_os_str());
    media_from(&output("/usr/bin/mdls", &args)?)
}

/// Quick Look's picture of the file at `path` (a video's frame, a PDF's first page), fitted
/// within `max_side`; `None` when it has none.
pub fn thumbnail(path: &Path, max_side: u32) -> Option<Thumbnail> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let folder = std::env::temp_dir().join(format!(
        "arke-thumb-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&folder).ok()?;
    let size = max_side.to_string();
    let args = [
        "-t".as_ref(),
        "-s".as_ref(),
        size.as_ref(),
        "-o".as_ref(),
        folder.as_os_str(),
        path.as_os_str(),
    ];
    let picture = output("/usr/bin/qlmanage", &args).and_then(|_| {
        let mut name = path.file_name()?.to_os_string();
        name.push(".png");
        image::open(folder.join(name)).ok()
    });
    let _ = std::fs::remove_dir_all(&folder);
    let picture = picture?;
    let picture = if picture.width() > max_side || picture.height() > max_side {
        picture.thumbnail(max_side, max_side)
    } else {
        picture
    };
    let rgba = picture.into_rgba8();
    Some(Thumbnail {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spotlight_date_is_utc_seconds() {
        let at = |s| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        assert_eq!(date("1970-01-01 00:00:00 +0000"), Some(at(0)));
        assert_eq!(date("2026-12-29 10:11:12 +0000"), Some(at(1_798_539_072)));
        assert_eq!(date("(null)"), None);
    }

    #[test]
    fn recent_files_are_the_users_own_newest_first() {
        let said = "/h/a.txt   kMDItemLastUsedDate = 2026-12-01 00:00:00 +0000\n\
                    /h/b c.txt   kMDItemLastUsedDate = 2026-12-02 00:00:00 +0000\n\
                    /h/Library/x   kMDItemLastUsedDate = 2026-12-03 00:00:00 +0000\n\
                    /h/.git/y   kMDItemLastUsedDate = 2026-12-03 00:00:00 +0000\n\
                    /other/z   kMDItemLastUsedDate = 2026-12-03 00:00:00 +0000\n";
        let found = recent_from(said, Path::new("/h"), 5);
        let names: Vec<_> = found.iter().map(|(p, _)| p.to_str().unwrap()).collect();
        assert_eq!(names, ["/h/b c.txt", "/h/a.txt"]);
        assert_eq!(recent_from(said, Path::new("/h"), 1).len(), 1);
    }

    #[test]
    fn mdls_values_become_details_and_nulls_are_left_out() {
        let said = "kMDItemDurationSeconds = 1.5\nkMDItemPixelWidth      = 1920\n\
                    kMDItemPixelHeight     = (null)\n";
        let details = media_from(said).unwrap();
        assert_eq!(details.duration_ms, Some(1500));
        assert_eq!(details.width, Some(1920));
        assert_eq!(details.height, None);
        assert_eq!(media_from("kMDItemPixelWidth = (null)"), None);
    }
}
