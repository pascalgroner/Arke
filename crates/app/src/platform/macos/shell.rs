// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! [`Shell`] on macOS. System menus, icons, "Open with" and the Trash's own view aren't ported:
//! what the trait answers by default (nothing found, or unsupported) stays.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use arke_platform::macos::{clipboard, system};

use crate::shell::{
    ClipboardFiles, FileOp, KnownFolder, OpOutcome, OpProgress, Place, PlaceKind, SettledOp, Shell,
    ShellError, ShellMenu, Undo, WindowRef,
};

/// macOS, as the file view asks of it.
#[derive(Default)]
pub(crate) struct SystemShell;

/// The home folder and the user's own folders that exist, as places.
fn folder_places(home: &Path) -> Vec<Place> {
    let label = home.file_name().map_or_else(
        || t!("place.profile").into_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let mut places = vec![Place {
        label,
        path: home.to_path_buf(),
        kind: PlaceKind::Folder(KnownFolder::Profile),
    }];
    let folders = [
        ("Desktop", "place.desktop", KnownFolder::Desktop),
        ("Downloads", "place.downloads", KnownFolder::Downloads),
        ("Documents", "place.documents", KnownFolder::Documents),
        ("Pictures", "place.pictures", KnownFolder::Pictures),
        ("Music", "place.music", KnownFolder::Music),
        ("Movies", "place.videos", KnownFolder::Videos),
    ];
    for (name, label, known) in folders {
        let path = home.join(name);
        if path.is_dir() {
            places.push(Place {
                label: t!(label).into_owned(),
                path,
                kind: PlaceKind::Folder(known),
            });
        }
    }
    places
}

/// The startup disk, then what is mounted in `/Volumes`, as drives.
fn drive_places() -> Vec<Place> {
    let root = Place {
        label: t!("drive.root").into_owned(),
        path: PathBuf::from("/"),
        kind: PlaceKind::Drive {
            remote: false,
            space: system::space(Path::new("/")),
        },
    };
    let mut others: Vec<Place> = std::fs::read_dir("/Volumes")
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        // The startup disk is there too, as a link to `/`.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| {
            let path = entry.path();
            let remote = !system::is_local(&path);
            // A share that doesn't answer would hold up the list.
            let space = (!remote).then(|| system::space(&path)).flatten();
            Place {
                label: entry.file_name().to_string_lossy().into_owned(),
                path,
                kind: PlaceKind::Drive { remote, space },
            }
        })
        .collect();
    others.sort_by(|a, b| a.label.cmp(&b.label));
    std::iter::once(root).chain(others).collect()
}

impl Shell for SystemShell {
    fn load_places(&self) -> Vec<Place> {
        debug_assert!(
            !arke_core::fs::is_ui_thread(),
            "load_places must not run on the UI thread"
        );
        let mut places = folder_places(&arke_platform::paths::home());
        places.extend(drive_places());
        places
    }

    fn disk_spaces(&self, roots: &[PathBuf]) -> Vec<(PathBuf, (u64, u64))> {
        roots
            .iter()
            // Never a share's: it can block.
            .filter(|root| system::is_local(root))
            .filter_map(|root| Some((root.clone(), system::space(root)?)))
            .collect()
    }

    fn is_local_disk(&self, path: &Path) -> bool {
        system::is_local(path)
    }

    fn is_fixed_disk(&self, path: &Path) -> bool {
        system::is_local(path) && !path.starts_with("/Volumes")
    }

    fn open(&self, path: &Path, _sort: Option<arke_core::SortSpec>) -> Result<(), ShellError> {
        debug_assert!(
            !arke_core::fs::is_ui_thread(),
            "open must not run on the UI thread"
        );
        Ok(system::open(path)?)
    }

    fn reveal_in_explorer(&self, path: &Path, select: bool) -> Result<(), ShellError> {
        let shown = if select {
            system::reveal(path)
        } else {
            system::open(path)
        };
        Ok(shown?)
    }

    fn open_terminal(&self, dir: &Path) -> Result<(), ShellError> {
        Ok(system::open_terminal(dir)?)
    }

    /// A leading `~` is the home folder; the rest stays as written.
    fn expand_env(&self, input: &str) -> String {
        match input.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => {
                format!("{}{rest}", arke_platform::paths::home().display())
            }
            _ => input.to_owned(),
        }
    }

    fn format_time(&self, time: SystemTime) -> String {
        system::local_parts(time).map_or_else(String::new, |[year, month, day, hour, minute, _]| {
            format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
        })
    }

    fn local_parts(&self, time: SystemTime) -> Option<[u16; 6]> {
        system::local_parts(time)
    }

    fn file_op(&self, op: &FileOp, _owner: Option<WindowRef>) -> Result<OpOutcome, ShellError> {
        super::file_ops::run(op, &Arc::default()).0
    }

    fn file_op_undoable(
        &self,
        op: &FileOp,
        _owner: Option<WindowRef>,
    ) -> (Result<OpOutcome, ShellError>, Option<Undo>) {
        super::file_ops::run(op, &Arc::default())
    }

    fn file_op_tracked(
        &self,
        op: &FileOp,
        _owner: Option<WindowRef>,
        progress: &Arc<OpProgress>,
    ) -> (Result<OpOutcome, ShellError>, Option<Undo>) {
        super::file_ops::run(op, progress)
    }

    fn file_op_settled(
        &self,
        op: &SettledOp,
        _owner: Option<WindowRef>,
        progress: &Arc<OpProgress>,
    ) -> (Result<OpOutcome, ShellError>, Option<Undo>) {
        super::file_ops::run_settled(op, progress)
    }

    fn undo(&self, undo: &Undo, _owner: Option<WindowRef>) -> Result<OpOutcome, ShellError> {
        super::file_ops::undo(undo, &Arc::default())
    }

    fn undo_tracked(
        &self,
        undo: &Undo,
        _owner: Option<WindowRef>,
        progress: &Arc<OpProgress>,
    ) -> Result<OpOutcome, ShellError> {
        super::file_ops::undo(undo, progress)
    }

    fn set_clipboard_files(&self, files: &ClipboardFiles) -> Result<u32, ShellError> {
        Ok(clipboard::set_files(&clipboard::general(), files)?)
    }

    fn clipboard_files(&self) -> Result<Option<(ClipboardFiles, u32)>, ShellError> {
        Ok(clipboard::files(&clipboard::general()))
    }

    fn clear_clipboard_if(&self, seq: u32) {
        clipboard::clear_if(&clipboard::general(), seq);
    }

    fn clipboard_seq(&self) -> u32 {
        clipboard::seq(&clipboard::general())
    }

    fn clipboard_has_files(&self) -> bool {
        clipboard::files(&clipboard::general()).is_some()
    }

    fn set_clipboard_text(&self, text: &str) -> Result<(), ShellError> {
        Ok(clipboard::set_text(&clipboard::general(), text)?)
    }

    fn file_icon(&self, _path: &Path, _size: u32) -> Option<arke_core::thumbs::Thumbnail> {
        None
    }

    fn shell_menu(
        &self,
        _paths: &[PathBuf],
        _background: bool,
        _extended: bool,
    ) -> Result<ShellMenu, ShellError> {
        Err(ShellError::Unsupported)
    }

    fn invoke_shell_menu(
        &self,
        _session: u64,
        _id: u32,
        _client_point: (i32, i32),
        _owner: Option<WindowRef>,
    ) -> Result<(), ShellError> {
        Err(ShellError::Unsupported)
    }

    fn release_shell_menu(&self, _session: u64) {}

    /// No ANSI code page here: the bytes are read as UTF-8.
    fn decode_ansi(&self, bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
}
