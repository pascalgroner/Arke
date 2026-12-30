// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! txtkit, a text editor, as the program to edit files and follow logs with (macOS). It is added
//! as two commands of the user's own (`custom_commands.rs`), so they are in the context menus and
//! the command palette, can have shortcuts, and are changed or removed like any other.

use std::path::{Path, PathBuf};

use crate::custom_commands::CustomCommand;
use crate::external::command_line;

/// Where to get it and how to install it.
pub(crate) const INSTALL_HELP: &str =
    "https://github.com/pascalgroner/txtkit-rs/blob/main/docs/DOWNLOADS.md#install";

/// The program inside the app.
const IN_APP: &str = "txtkit.app/Contents/MacOS/txtkit";

/// The commands' ids, by which adding them again finds them.
const EDIT: &str = "txtkit-edit";
const FOLLOW: &str = "txtkit-follow";

/// The first txtkit on this Mac: the installed app, else one linked where a terminal finds it.
/// An app started from Finder has a short `PATH`, so the usual places are asked too.
pub(crate) fn find(home: &Path, system: &Path) -> Option<PathBuf> {
    [
        system.join("Applications").join(IN_APP),
        home.join("Applications").join(IN_APP),
        home.join(".local/bin/txtkit"),
        system.join("opt/homebrew/bin/txtkit"),
        system.join("usr/local/bin/txtkit"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// Whether both commands are among `commands`.
pub(crate) fn added(commands: &[CustomCommand]) -> bool {
    [EDIT, FOLLOW]
        .iter()
        .all(|id| commands.iter().any(|c| c.id == *id))
}

/// Adds "Edit with txtkit" and "Follow log with txtkit" for the program at `exe`. Ones added
/// before are pointed at it and keep the rest as the user left it.
pub(crate) fn add(commands: &mut Vec<CustomCommand>, exe: &Path) {
    let logs = ["log", "out", "err", "txt"].map(str::to_owned).to_vec();
    for (id, name, args, types) in [
        (EDIT, t!("owncmd.txtkit_edit"), "{sources}", Vec::new()),
        (
            FOLLOW,
            t!("owncmd.txtkit_follow"),
            "--follow {sources}",
            logs,
        ),
    ] {
        let run = command_line(exe, args);
        match commands.iter_mut().find(|c| c.id == id) {
            Some(kept) => kept.run = run,
            None => commands.push(CustomCommand {
                id: id.to_owned(),
                name: name.into_owned(),
                run,
                files: true,
                folders: false,
                types,
                ..CustomCommand::default()
            }),
        }
    }
}

/// Turns the integration off: its two commands leave the menus. Others stay.
pub(crate) fn remove(commands: &mut Vec<CustomCommand>) {
    commands.retain(|c| c.id != EDIT && c.id != FOLLOW);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installed_app_comes_before_a_link() {
        let root = std::env::temp_dir().join(format!("arke-txtkit-{}", std::process::id()));
        let (home, system) = (root.join("home"), root.join("system"));
        assert_eq!(find(&home, &system), None);
        let link = home.join(".local/bin/txtkit");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::fs::write(&link, "").unwrap();
        assert_eq!(find(&home, &system), Some(link));
        let app = system.join("Applications").join(IN_APP);
        std::fs::create_dir_all(app.parent().unwrap()).unwrap();
        std::fs::write(&app, "").unwrap();
        assert_eq!(find(&home, &system), Some(app));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn adding_again_moves_the_commands_and_keeps_the_users_changes() {
        let mut commands = Vec::new();
        assert!(!added(&commands));
        add(&mut commands, Path::new("/old/txtkit"));
        assert!(added(&commands));
        commands[0].name = "My editor".to_owned();
        add(&mut commands, Path::new("/new dir/txtkit"));
        assert_eq!(commands.len(), 2);
        assert_eq!(commands[0].name, "My editor");
        assert_eq!(commands[0].run, "\"/new dir/txtkit\" {sources}");
        assert_eq!(commands[1].run, "\"/new dir/txtkit\" --follow {sources}");
        for command in &commands {
            assert!(command.parsed().is_ok(), "{}", command.run);
            assert!(command.files && !command.folders);
        }
    }

    #[test]
    fn turning_it_off_takes_edit_and_follow_log_away() {
        let mut commands = vec![CustomCommand {
            id: "mine".to_owned(),
            ..CustomCommand::default()
        }];
        add(&mut commands, Path::new("/x/txtkit"));
        remove(&mut commands);
        assert!(!added(&commands));
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].id, "mine");
    }

    #[test]
    fn a_log_with_spaces_in_its_path_is_one_argument() {
        let mut commands = Vec::new();
        add(&mut commands, Path::new("/x/txtkit"));
        let args = commands[1]
            .parsed()
            .unwrap()
            .item_args(&[PathBuf::from("/a b/app;1.log")], Path::new("/a b"), None)
            .unwrap();
        assert_eq!(args.to_string_lossy(), "--follow \"/a b/app;1.log\"");
    }
}
