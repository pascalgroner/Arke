// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! [`Shell`] on macOS. The Trash's own view isn't ported:
//! what the trait answers by default (nothing found, or unsupported) stays.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use arke_platform::macos::{apps, clipboard, icons, quick_look, services, system};

use crate::shell::{
    ClipboardFiles, FileOp, KnownFolder, OpOutcome, OpProgress, Place, PlaceKind, SettledOp, Shell,
    ShellError, ShellMenu, ShellMenuEntry, SystemIcon, TypeApp, Undo, WindowRef,
};

/// The services last read, so a menu can tell at once whether any takes its items.
static SERVICES: parking_lot::Mutex<Option<Vec<services::Service>>> = parking_lot::Mutex::new(None);
/// The menus read and not yet run or released: their items and their services' titles.
static MENUS: parking_lot::Mutex<BTreeMap<u64, (Vec<PathBuf>, Vec<String>)>> =
    parking_lot::Mutex::new(BTreeMap::new());
static NEXT_MENU: AtomicU64 = AtomicU64::new(1);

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

/// Where the user's folder `known` is.
fn known_path(home: &Path, known: KnownFolder) -> PathBuf {
    match known {
        KnownFolder::Profile => home.to_path_buf(),
        KnownFolder::Desktop => home.join("Desktop"),
        KnownFolder::Downloads => home.join("Downloads"),
        KnownFolder::Documents => home.join("Documents"),
        KnownFolder::Pictures => home.join("Pictures"),
        KnownFolder::Music => home.join("Music"),
        KnownFolder::Videos => home.join("Movies"),
    }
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
        // Hidden mounts, such as Time Machine's, aren't drives, as in the Finder.
        .filter(|entry| !entry.file_name().as_encoded_bytes().starts_with(b"."))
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

    fn default_app(&self, path: &Path) -> Option<String> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        apps::default_for(path).map(|app| app.name)
    }

    fn type_apps(&self, path: &Path, icon_px: u32) -> Vec<TypeApp> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        apps::for_file(path)
            .into_iter()
            .map(|app| TypeApp {
                icon: icons::of_path(&app.path, icon_px),
                id: app.path.to_string_lossy().into_owned(),
                name: app.name,
            })
            .collect()
    }

    fn open_with_type_app(
        &self,
        path: &Path,
        id: &str,
        _sort: Option<arke_core::SortSpec>,
    ) -> Result<bool, ShellError> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        // Only an app the system lists for the file, as the menu offered it.
        let Some(app) = apps::for_file(path)
            .into_iter()
            .find(|app| app.path == Path::new(id))
        else {
            return Ok(false);
        };
        system::open_with(&app.path, &[path.to_path_buf()])?;
        Ok(true)
    }

    fn choose_app(&self, path: &Path, _owner: Option<WindowRef>) -> Result<(), ShellError> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        if let Some(app) = apps::choose()? {
            system::open_with(&app, &[path.to_path_buf()])?;
        }
        Ok(())
    }

    fn run_command(
        &self,
        program: &Path,
        args: &std::ffi::OsStr,
        dir: &Path,
    ) -> Result<(), ShellError> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        Ok(system::run(program, args, dir)?)
    }

    fn run_with_files(&self, program: &Path, files: &[PathBuf]) -> Result<(), ShellError> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        if program
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            system::open_with(program, files)?;
        } else {
            // Waited for on a thread of its own, so it leaves no dead process behind.
            let mut child = std::process::Command::new(program).args(files).spawn()?;
            std::thread::spawn(move || child.wait());
        }
        Ok(())
    }

    fn file_icon(&self, path: &Path, size: u32) -> Option<arke_core::thumbs::Thumbnail> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        icons::of_path(path, size)
    }

    fn type_icon(&self, ext: &str, px: u32) -> Option<arke_core::thumbs::Thumbnail> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        icons::of_type(ext, px)
    }

    fn system_icon(&self, of: &SystemIcon, px: u32) -> Option<arke_core::thumbs::Thumbnail> {
        debug_assert!(!arke_core::fs::is_ui_thread());
        match of {
            SystemIcon::Folder => icons::of_type("public.folder", px),
            SystemIcon::Known(known) => {
                let home = arke_platform::paths::home();
                icons::of_path(&known_path(&home, *known), px)
            }
            SystemIcon::Type(ext) if ext.is_empty() => icons::of_type("public.data", px),
            SystemIcon::Type(ext) => icons::of_type(ext, px),
            SystemIcon::Drive(root) => icons::of_path(root, px),
        }
    }

    fn shell_menu(
        &self,
        paths: &[PathBuf],
        background: bool,
        _extended: bool,
    ) -> Result<ShellMenu, ShellError> {
        let all = services::list(&arke_platform::paths::home());
        let items: Vec<(PathBuf, bool)> = paths.iter().map(|p| (p.clone(), p.is_dir())).collect();
        let titles: Vec<String> = all
            .iter()
            .filter(|s| !background && services::suits(s, &items))
            .map(|s| s.title.clone())
            .collect();
        *SERVICES.lock() = Some(all);
        let entries = (0_u32..)
            .zip(&titles)
            .map(|(id, title)| ShellMenuEntry::Item {
                id,
                verb: None,
                label: title.clone(),
                access: None,
                enabled: true,
                checked: false,
                default: false,
                icon: None,
            })
            .collect();
        let session = NEXT_MENU.fetch_add(1, Ordering::Relaxed);
        MENUS.lock().insert(session, (paths.to_vec(), titles));
        Ok(ShellMenu {
            session,
            entries,
            partial: false,
            filling: Vec::new(),
        })
    }

    fn has_shell_menu(&self, items: &[(PathBuf, bool)], background: bool) -> bool {
        // Before the first reading it isn't known: the menu asks and finds out.
        !background
            && SERVICES
                .lock()
                .as_ref()
                .is_none_or(|all| all.iter().any(|s| services::suits(s, items)))
    }

    fn shell_menu_expands(&self) -> bool {
        true
    }

    fn invoke_shell_menu(
        &self,
        session: u64,
        id: u32,
        _client_point: (i32, i32),
        _owner: Option<WindowRef>,
    ) -> Result<(), ShellError> {
        let (paths, titles) = MENUS
            .lock()
            .remove(&session)
            .ok_or(ShellError::Unsupported)?;
        let title = usize::try_from(id)
            .ok()
            .and_then(|ix| titles.get(ix))
            .ok_or(ShellError::Unsupported)?;
        if services::perform(title, &paths) {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("\u{201c}{title}\u{201d} did not start")).into())
        }
    }

    fn release_shell_menu(&self, session: u64) {
        MENUS.lock().remove(&session);
    }

    fn system_preview(&self, path: &Path) -> bool {
        quick_look::show(path)
    }

    fn close_system_preview(&self) {
        quick_look::close();
    }

    fn system_preview_open(&self) -> bool {
        quick_look::is_shown()
    }

    fn has_system_search(&self) -> bool {
        true
    }

    fn system_search(&self, text: &str, limit: usize) -> Vec<PathBuf> {
        system::spotlight(text, limit).unwrap_or_else(|err| {
            log::info!("Spotlight can't be asked: {err}");
            Vec::new()
        })
    }

    fn is_ejectable(&self, root: &Path) -> bool {
        root.parent() == Some(Path::new("/Volumes"))
    }

    fn eject_drive(&self, root: &Path) -> Result<(), ShellError> {
        system::eject(root).map_err(|err| crate::shell::EjectError::Shell(err.to_string()).into())
    }

    /// No ANSI code page here: the bytes are read as UTF-8.
    fn decode_ansi(&self, bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
}
