// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Which modifier does what: Control as on Windows, or Command on macOS.

use std::collections::BTreeMap;

use gpui::Modifiers;
use parking_lot::Mutex;

/// Whether the keys are macOS': Command does what Control does elsewhere. Tests press the keys of
/// Windows on every system, so theirs stay those.
pub const MAC: bool = cfg!(all(
    target_os = "macos",
    not(any(test, feature = "test-support"))
));

/// Whether the modifier that selects more, or opens in a new tab, is held in `held`: Control,
/// or Command on macOS (where Control+click is a right click).
pub const fn primary(held: &Modifiers) -> bool {
    if MAC { held.platform } else { held.control }
}

/// Each distinct key is made once, so what leaks is the few keys there are.
static MADE: Mutex<BTreeMap<&str, &str>> = Mutex::new(BTreeMap::new());

/// `key`, a default shortcut as written for Windows, as this system has it.
pub fn native(key: &'static str) -> &'static str {
    if !MAC {
        return key;
    }
    MADE.lock()
        .entry(key)
        .or_insert_with(|| Box::leak(mac_key(key).into_boxed_str()))
}

/// `key` with Command for Control, except where macOS takes the Command key for itself or uses
/// Control as well.
pub fn mac_key(key: &str) -> String {
    /// Switching tabs, the input source (Command+Space is Spotlight's) and moving the cursor.
    const STAY: [&str; 11] = [
        "tab",
        "shift-tab",
        "space",
        "up",
        "down",
        "left",
        "right",
        "home",
        "end",
        "pageup",
        "pagedown",
    ];
    let Some(rest) = key.strip_prefix("ctrl-") else {
        return key.to_owned();
    };
    let screenshot = rest
        .strip_prefix("shift-")
        .is_some_and(|k| matches!(k.as_bytes(), [b'0'..=b'9']));
    if STAY.contains(&rest) || rest.starts_with("alt-") || screenshot {
        key.to_owned()
    } else {
        format!("cmd-{rest}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_shortcuts_become_command_shortcuts() {
        for (windows, mac) in [
            ("ctrl-c", "cmd-c"),
            ("ctrl-shift-n", "cmd-shift-n"),
            ("ctrl-,", "cmd-,"),
            ("ctrl--", "cmd--"),
            ("ctrl-enter", "cmd-enter"),
            ("f2", "f2"),
            ("alt-up", "alt-up"),
        ] {
            assert_eq!(mac_key(windows), mac, "{windows}");
        }
    }

    /// macOS takes these with Command for itself (the app switcher, Spotlight, screenshots), or
    /// Control is what it uses there too.
    #[test]
    fn keys_macos_keeps_stay_on_control() {
        for key in [
            "ctrl-tab",
            "ctrl-shift-tab",
            "ctrl-space",
            "ctrl-alt-space",
            "ctrl-shift-3",
            "ctrl-up",
            "ctrl-left",
            "ctrl-pagedown",
            "ctrl-alt-f",
        ] {
            assert_eq!(mac_key(key), key);
        }
    }
}
