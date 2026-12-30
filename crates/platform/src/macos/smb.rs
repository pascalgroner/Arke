// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Connecting to SMB shares as Finder does: the system mounts them under `/Volumes`, asks for a
//! name and password itself when it needs them, and can keep them in the Keychain.

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// `text` inside an AppleScript string; `None` for what can't go in one.
fn quoted(text: &str) -> Option<String> {
    (!text.chars().any(char::is_control))
        .then(|| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// `text` as a part of an `smb://` address.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The script that mounts `share` of `server`, as `credentials` when given.
fn script(server: &str, share: &str, credentials: Option<(&str, &str)>) -> Option<String> {
    let address = quoted(&format!("smb://{}/{}", encoded(server), encoded(share)))?;
    let mut script = format!("mount volume {address}");
    if let Some((user, password)) = credentials {
        script.push_str(" as user name ");
        script.push_str(&quoted(user)?);
        script.push_str(" with password ");
        script.push_str(&quoted(password)?);
    }
    Some(script)
}

/// Mounts `\\server\share`. Blocks until it is mounted, refused or the system's dialog is
/// closed: background thread. A password goes to the script through its input, never on a
/// command line, where other programs could read it.
pub fn mount(server: &str, share: &str, credentials: Option<(&str, &str)>) -> io::Result<()> {
    let script = script(server, share, credentials).ok_or(io::ErrorKind::InvalidInput)?;
    let mut child = Command::new("/usr/bin/osascript")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(script.as_bytes())?;
    }
    let ended = child.wait_with_output()?;
    if ended.status.success() {
        Ok(())
    } else {
        // The system's words; a line that repeats the script could hold the password.
        let said = String::from_utf8_lossy(&ended.stderr);
        let why = said
            .rsplit_once("execution error: ")
            .map_or("the share could not be mounted", |(_, why)| why.trim());
        Err(io::Error::other(why.to_owned()))
    }
}

/// The share `//[user@]server/share` a mount's source names, as server and share.
pub(super) fn source_parts(source: &str) -> Option<(String, String)> {
    let rest = source.strip_prefix("//")?;
    let rest = rest.split_once('@').map_or(rest, |(_, after)| after);
    let (server, share) = rest.split_once('/')?;
    let decoded = |text: &str| {
        let mut out = Vec::new();
        let mut bytes = text.bytes();
        while let Some(b) = bytes.next() {
            if b == b'%' {
                let hex = [bytes.next()?, bytes.next()?];
                out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
            } else {
                out.push(b);
            }
        }
        String::from_utf8(out).ok()
    };
    Some((decoded(server)?, decoded(share.trim_end_matches('/'))?))
}

/// Where `share` of `server` is mounted, from the mount table (no server is asked).
pub fn folder_of(server: &str, share: &str) -> Option<PathBuf> {
    super::system::mounts().into_iter().find_map(|mount| {
        let (at, name) = source_parts(&mount.source)?;
        (at.eq_ignore_ascii_case(server) && name.eq_ignore_ascii_case(share)).then_some(mount.on)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_quotes_what_was_typed() {
        assert_eq!(
            script("nas", "My Files", None).unwrap(),
            r#"mount volume "smb://nas/My%20Files""#
        );
        assert_eq!(
            script("nas", "a", Some(("me", r#"p"w\"#))).unwrap(),
            r#"mount volume "smb://nas/a" as user name "me" with password "p\"w\\""#
        );
        assert!(script("nas", "a", Some(("me", "a\nb"))).is_none());
    }

    #[test]
    fn a_mounts_source_names_server_and_share() {
        let parts = |s| source_parts(s).map(|(a, b)| format!("{a}|{b}"));
        assert_eq!(
            parts("//me@nas/My%20Files").as_deref(),
            Some("nas|My Files")
        );
        assert_eq!(parts("//nas/pub").as_deref(), Some("nas|pub"));
        assert_eq!(parts("/dev/disk3s1"), None);
    }
}
