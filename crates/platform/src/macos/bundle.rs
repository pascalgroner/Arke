// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Updating Talaria's own app bundle from a zip of a newer one. What goes in must be signed by the
//! same team as the running app, accepted by Gatekeeper (notarised) and of the version that was
//! asked for; the checksum beside the download only shows it arrived whole.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The bundle's name inside the zip.
const APP: &str = "Talaria.app";

/// The `.app` that `exe` is the program of, `None` when it runs on its own.
pub fn of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.ends_with("MacOS")
        && contents.ends_with("Contents")
        && app.extension().is_some_and(|e| e == "app"))
    .then(|| app.to_path_buf())
}

/// Runs a system tool: what it printed and said, or its error output when it fails.
fn run(program: &str, args: &[&OsStr]) -> io::Result<(String, String)> {
    let out = Command::new(program).args(args).output()?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if out.status.success() {
        Ok((text(&out.stdout), text(&out.stderr)))
    } else {
        Err(io::Error::other(format!(
            "{program}: {}",
            text(&out.stderr)
        )))
    }
}

/// The team that signed `app`.
fn team(app: &Path) -> io::Result<String> {
    let args = ["-d".as_ref(), "--verbose=2".as_ref(), app.as_os_str()];
    let (_, said) = run("/usr/bin/codesign", &args)?;
    said.lines()
        .find_map(|line| line.strip_prefix("TeamIdentifier="))
        .filter(|team| *team != "not set")
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("the app isn't signed by a developer"))
}

/// The version `app` says it is: `<short version>.<build>`.
fn version_of(app: &Path) -> io::Result<String> {
    let info = app.join("Contents/Info.plist");
    let read = |key: &str| {
        let args = [
            "-extract".as_ref(),
            key.as_ref(),
            "raw".as_ref(),
            info.as_os_str(),
        ];
        run("/usr/bin/plutil", &args).map(|(value, _)| value)
    };
    Ok(format!(
        "{}.{}",
        read("CFBundleShortVersionString")?,
        read("CFBundleVersion")?
    ))
}

/// Unpacks `zip` into a fresh folder `into` and checks the app in it against `running`.
fn unpack_checked(zip: &Path, into: &Path, version: &str, running: &Path) -> io::Result<PathBuf> {
    let _ = std::fs::remove_dir_all(into);
    std::fs::create_dir_all(into)?;
    let args = [
        "-x".as_ref(),
        "-k".as_ref(),
        zip.as_os_str(),
        into.as_os_str(),
    ];
    run("/usr/bin/ditto", &args)?;
    let app = into.join(APP);
    let verify = [
        "--verify".as_ref(),
        "--deep".as_ref(),
        "--strict".as_ref(),
        app.as_os_str(),
    ];
    run("/usr/bin/codesign", &verify)?;
    let (wanted, got) = (team(running)?, team(&app)?);
    if wanted != got {
        return Err(io::Error::other(format!("signed by another team ({got})")));
    }
    let assess = [
        "-a".as_ref(),
        "-t".as_ref(),
        "exec".as_ref(),
        app.as_os_str(),
    ];
    run("/usr/sbin/spctl", &assess)?;
    let found = version_of(&app)?;
    if found != version {
        return Err(io::Error::other(format!(
            "is version {found}, not {version}"
        )));
    }
    Ok(app)
}

/// Whether `zip` holds an app that may replace `running` as `version`. Background thread.
pub fn check(zip: &Path, version: &str, running: &Path) -> io::Result<()> {
    let mut into = zip.as_os_str().to_owned();
    into.push(".check");
    let into = PathBuf::from(into);
    let checked = unpack_checked(zip, &into, version, running).map(|_| ());
    let _ = std::fs::remove_dir_all(&into);
    checked
}

/// Where the app from before the last update is kept.
fn old(app: &Path) -> PathBuf {
    let mut name = app.as_os_str().to_owned();
    name.push(".old");
    PathBuf::from(name)
}

/// Puts the app in `zip` where `app` is, after checking it, and keeps the one before beside it.
/// On any failure `app` stays as it is. Background thread.
pub fn replace(zip: &Path, version: &str, app: &Path) -> io::Result<()> {
    let staging = app.with_file_name(".talaria-update");
    let put = unpack_checked(zip, &staging, version, app).and_then(|new| {
        let old = old(app);
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(app, &old)?;
        std::fs::rename(&new, app).inspect_err(|_| {
            let _ = std::fs::rename(&old, app);
        })
    });
    let _ = std::fs::remove_dir_all(&staging);
    put
}

/// Puts the app from before the last update back.
pub fn roll_back(app: &Path) -> io::Result<()> {
    let old = old(app);
    if !old.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the previous version is gone",
        ));
    }
    std::fs::remove_dir_all(app)?;
    std::fs::rename(&old, app)
}

/// Deletes the app kept by the last update.
pub fn delete_old(app: &Path) {
    let _ = std::fs::remove_dir_all(old(app));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_program_inside_a_bundle_has_one() {
        let exe = Path::new("/Applications/Talaria.app/Contents/MacOS/talaria");
        assert_eq!(of(exe), Some(PathBuf::from("/Applications/Talaria.app")));
        assert_eq!(of(Path::new("/x/target/debug/talaria")), None);
    }

    #[test]
    fn rolling_back_needs_the_old_one() {
        let root = std::env::temp_dir().join(format!("arke-bundle-{}", std::process::id()));
        let app = root.join("Talaria.app");
        std::fs::create_dir_all(&app).unwrap();
        assert!(roll_back(&app).is_err());
        assert!(app.is_dir(), "the app stays");
        std::fs::create_dir(old(&app)).unwrap();
        std::fs::write(old(&app).join("was"), "").unwrap();
        roll_back(&app).unwrap();
        assert!(app.join("was").is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
