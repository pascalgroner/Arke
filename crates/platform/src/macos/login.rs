// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Starting at login: a launch agent in the user's `Library/LaunchAgents`.

use std::io;
use std::path::Path;

/// The agent's name and file.
const LABEL: &str = "talaria.macos.login";

/// `text` as the content of an XML element.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The agent that starts `exe` at login: its app bundle through `open`, so macOS knows it as the
/// app it is, else the program itself.
fn plist(exe: &Path) -> String {
    let words = match super::bundle::of(exe) {
        Some(app) => vec![
            "/usr/bin/open".to_owned(),
            "-a".to_owned(),
            app.to_string_lossy().into_owned(),
        ],
        None => vec![exe.to_string_lossy().into_owned()],
    };
    let mut listed = String::new();
    for word in words {
        listed.push_str("    <string>");
        listed.push_str(&escaped(&word));
        listed.push_str("</string>\n");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>{LABEL}</string>\n  \
         <key>ProgramArguments</key>\n  <array>\n{listed}  </array>\n  \
         <key>RunAtLoad</key><true/>\n</dict>\n</plist>\n"
    )
}

/// Writes the agent for `exe` into `home`, or removes it.
pub fn set(home: &Path, exe: &Path, on: bool) -> io::Result<()> {
    let folder = home.join("Library/LaunchAgents");
    let file = folder.join(format!("{LABEL}.plist"));
    if on {
        std::fs::create_dir_all(&folder)?;
        return std::fs::write(file, plist(exe));
    }
    match std::fs::remove_file(file) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_opens_the_app_and_goes_away_when_turned_off() {
        let home = std::env::temp_dir().join(format!("arke-login-{}", std::process::id()));
        let file = home.join("Library/LaunchAgents/talaria.macos.login.plist");
        let exe = Path::new("/Applications/A&B/Talaria.app/Contents/MacOS/talaria");
        set(&home, exe, true).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("<string>/usr/bin/open</string>"), "{text}");
        assert!(text.contains("<string>/Applications/A&amp;B/Talaria.app</string>"));
        set(&home, exe, false).unwrap();
        assert!(!file.exists());
        set(&home, exe, false).unwrap();
        std::fs::remove_dir_all(&home).unwrap();
    }
}
