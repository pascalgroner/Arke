// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The macOS layer: file operations (the engine Linux uses, `unix/file_ops.rs`), the system's
//! Trash, the clipboard, and what else the file view asks of the system.

pub use crate::unix::{dav, http, templates};

pub mod aliases;
pub mod apps;
pub mod bundle;
pub mod clipboard;
pub mod icons;
pub mod login;
pub mod metadata;
pub mod quick_look;
pub mod secrets;
pub mod services;
pub use crate::unix::file_ops;
pub mod share;
pub mod smb;
pub mod system;
pub mod trash;

/// The engine on macOS, on the real file system and the system's Trash, in temp folders.
#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use super::file_ops::{self, Trash, Words};
    use crate::types::{FileOp, OpProgress};

    fn words() -> Words {
        Words {
            into_itself: "into itself".into(),
        }
    }

    fn run(op: &FileOp) -> (bool, Option<crate::types::Undo>) {
        let progress = Arc::<OpProgress>::default();
        let (result, undo) = file_ops::run(op, &progress, &Trash, &words());
        (result.is_ok(), undo)
    }

    fn undo(undo: &crate::types::Undo) -> bool {
        file_ops::undo(undo, &Arc::default(), &Trash, &words()).is_ok()
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn set_attribute(path: &Path, name: &str) {
        let done = std::process::Command::new("/usr/bin/xattr")
            .args([OsStr::new("-w"), OsStr::new(name), OsStr::new("kept")])
            .arg(path)
            .status()
            .unwrap();
        assert!(done.success());
    }

    fn attribute(path: &Path, name: &str) -> String {
        let out = std::process::Command::new("/usr/bin/xattr")
            .args(["-p", name])
            .arg(path)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// Finder tags and the quarantine mark live in extended attributes: a copy keeps them.
    #[test]
    fn a_copy_keeps_extended_attributes() {
        let tmp = tempfile::tempdir().unwrap();
        let from = tmp.path().join("from");
        let to = tmp.path().join("to");
        fs::create_dir_all(from.join("d")).unwrap();
        fs::create_dir(&to).unwrap();
        fs::write(from.join("d/f"), b"data").unwrap();
        for path in [from.join("d"), from.join("d/f")] {
            set_attribute(&path, "com.apple.quarantine");
        }
        let (ok, _) = run(&FileOp::Copy {
            sources: vec![from.join("d")],
            dest: to.clone(),
        });
        assert!(ok);
        assert_eq!(fs::read(to.join("d/f")).unwrap(), b"data");
        for path in [to.join("d"), to.join("d/f")] {
            assert_eq!(attribute(&path, "com.apple.quarantine"), "kept", "{path:?}");
        }
    }

    #[test]
    fn a_rename_may_change_only_the_case() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("report.txt"), b"x").unwrap();
        let (ok, back) = run(&FileOp::Rename {
            path: tmp.path().join("report.txt"),
            new_name: "Report.txt".into(),
        });
        assert!(ok);
        assert_eq!(names(tmp.path()), ["Report.txt"]);
        assert!(undo(&back.unwrap()));
        assert_eq!(names(tmp.path()), ["report.txt"]);
    }

    /// Spelled in another case the folder is still itself: nothing is copied into it.
    #[test]
    fn a_folder_is_not_copied_into_itself_under_another_case() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("Outer/inner")).unwrap();
        let spelled = tmp.path().join("outer/INNER");
        if !spelled.is_dir() {
            return;
        }
        let (ok, _) = run(&FileOp::Copy {
            sources: vec![tmp.path().join("Outer")],
            dest: spelled,
        });
        assert!(!ok);
        assert_eq!(names(&tmp.path().join("Outer/inner")), Vec::<String>::new());
    }

    /// A file that can't be read is still deleted with its folder.
    #[test]
    fn a_delete_takes_unreadable_files_and_links_but_not_their_targets() {
        use std::os::unix::fs::PermissionsExt as _;
        let tmp = tempfile::tempdir().unwrap();
        let outside = tmp.path().join("outside");
        let folder = tmp.path().join("d");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("stays"), b"x").unwrap();
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("locked"), b"x").unwrap();
        fs::set_permissions(folder.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("link")).unwrap();
        let (ok, _) = run(&FileOp::Delete {
            paths: vec![folder.clone()],
            recycle: false,
        });
        assert!(ok);
        assert!(!folder.exists());
        assert!(outside.join("stays").is_file());
    }

    /// Through the system's Trash and back: the file leaves the Trash again.
    #[test]
    fn a_file_goes_to_the_trash_and_comes_back() {
        let tmp = tempfile::tempdir().unwrap();
        // The resolved path, as the Trash is told it.
        let folder: PathBuf = tmp.path().canonicalize().unwrap();
        let file = folder.join("arke-test-trash é.txt");
        fs::write(&file, b"x").unwrap();
        let (ok, back) = run(&FileOp::Delete {
            paths: vec![file.clone()],
            recycle: true,
        });
        assert!(ok);
        assert!(!file.exists());
        assert!(undo(&back.unwrap()), "back out of the Trash");
        assert_eq!(names(&folder), ["arke-test-trash é.txt"]);
    }
}
