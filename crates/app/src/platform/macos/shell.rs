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

use arke_platform::macos::{
    aliases, apps, clipboard, icons, login, metadata, quick_look, services, share, smb, system,
    templates,
};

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

/// The menu entry that opens the system's share menu.
fn share_title() -> String {
    t!("props.share").into_owned()
}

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

/// What the drive mounted as `name` is called: a share by its share and server, as the Network
/// list names it, and an NTFS disk says that it can only be read.
fn drive_label(name: String, mount: Option<&system::Mount>) -> String {
    match mount {
        Some(mount) if mount.is_read_only_ntfs() => {
            t!("drive.ntfs_read_only", name = name).into_owned()
        }
        Some(mount) => match mount.smb_share() {
            Some((server, share)) => {
                t!("sidebar.share_label", share = share, server = server).into_owned()
            }
            None => name,
        },
        None => name,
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
    let mounts = system::mounts();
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
            let name = entry.file_name().to_string_lossy().into_owned();
            let label = drive_label(name, mounts.iter().find(|mount| mount.on == path));
            Place {
                label,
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

    fn system_properties(&self) -> bool {
        true
    }

    /// Finder's "Get Info" window for each of `paths`, asked for by the service Finder offers to
    /// every app: it needs no permission to control Finder.
    fn show_properties(
        &self,
        paths: &[PathBuf],
        _owner: Option<WindowRef>,
    ) -> Result<(), ShellError> {
        if services::perform("Finder/Show Info", paths) {
            Ok(())
        } else {
            Err(std::io::Error::other("Finder did not show the information").into())
        }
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
        let mut titles: Vec<String> = all
            .iter()
            .filter(|s| !background && services::suits(s, &items))
            .map(|s| s.title.clone())
            .collect();
        if !background && !paths.is_empty() {
            titles.insert(0, share_title());
        }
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

    fn has_shell_menu(&self, _items: &[(PathBuf, bool)], background: bool) -> bool {
        // Share takes any item.
        !background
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
        let done = if *title == share_title() {
            share::show(&paths)
        } else {
            services::perform(title, &paths)
        };
        if done {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("\u{201c}{title}\u{201d} did not start")).into())
        }
    }

    fn release_shell_menu(&self, session: u64) {
        MENUS.lock().remove(&session);
    }

    fn file_details(&self, path: &Path) -> crate::shell::FileDetails {
        use std::os::unix::fs::MetadataExt as _;
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return crate::shell::FileDetails::default();
        };
        crate::shell::FileDetails {
            accessed: meta.accessed().ok(),
            size_on_disk: Some(meta.blocks().saturating_mul(512)),
        }
    }

    fn recent_files(&self, limit: usize) -> Vec<crate::home::RecentFile> {
        metadata::recent_files(&arke_platform::paths::home(), limit)
            .into_iter()
            .map(|(path, used)| crate::home::RecentFile { path, used })
            .collect()
    }

    fn media_details(
        &self,
        path: &Path,
    ) -> Result<Option<arke_core::media_info::MediaDetails>, ShellError> {
        Ok(metadata::media_details(path))
    }

    fn video_thumbnail(
        &self,
        path: &Path,
        max_side: u32,
    ) -> Result<Option<arke_core::thumbs::Thumbnail>, ShellError> {
        Ok(metadata::thumbnail(path, max_side))
    }

    fn pdf_thumbnail(
        &self,
        path: &Path,
        max_side: u32,
    ) -> Result<Option<arke_core::thumbs::Thumbnail>, ShellError> {
        Ok(metadata::thumbnail(path, max_side))
    }

    /// Finder aliases, which have no extension of their own.
    fn shortcut_target(&self, path: &Path) -> Option<(PathBuf, bool)> {
        aliases::target(path)
    }

    fn create_shortcuts(
        &self,
        sources: &[PathBuf],
        dest: &Path,
    ) -> Result<Vec<PathBuf>, ShellError> {
        let mut made = Vec::with_capacity(sources.len());
        for source in sources {
            let name = source
                .file_name()
                .map_or_else(|| "disk".to_owned(), |n| n.to_string_lossy().into_owned());
            // A `/` in a translation's text would make a folder of it.
            let base = t!("dnd.link_name", name = name).replace('/', "-");
            let mut path = dest.join(&base);
            let mut n = 2;
            while std::fs::symlink_metadata(&path).is_ok() {
                path = dest.join(format!("{base} ({n})"));
                n += 1;
            }
            aliases::create(source, &path)?;
            made.push(path);
        }
        Ok(made)
    }

    fn new_file_types(&self) -> crate::shell::NewTypes {
        let dir = arke_platform::paths::home().join("Templates");
        templates::types(Some(&dir))
    }

    fn fill_new_file(&self, path: &Path, fill: &crate::shell::NewFill) -> Result<(), ShellError> {
        Ok(templates::fill(path, fill)?)
    }

    fn set_autostart(&self, on: bool) -> Result<(), ShellError> {
        let exe = std::env::current_exe()?;
        Ok(login::set(&arke_platform::paths::home(), &exe, on)?)
    }

    fn connects_smb(&self) -> bool {
        true
    }

    fn mounts_smb(&self) -> bool {
        true
    }

    fn smb_folder(&self, address: &str) -> Option<PathBuf> {
        let (server, share, below) = arke_core::net::smb_parts(address)?;
        let mut folder = smb::folder_of(&server, &share)?;
        folder.extend(below);
        Some(folder)
    }

    fn net_connect(&self, request: &crate::shell::NetConnect) -> Result<Option<u32>, ShellError> {
        let (server, share, _) = request
            .share
            .to_str()
            .and_then(arke_core::net::smb_parts)
            .ok_or(ShellError::Unsupported)?;
        if smb::folder_of(&server, &share).is_none() {
            let credentials = request
                .credentials
                .as_ref()
                .map(|(user, password)| (user.as_str(), password.as_str()));
            smb::mount(&server, &share, credentials)?;
        }
        Ok(None)
    }

    fn net_disconnect(&self, drive: &Path) -> Result<(), ShellError> {
        Ok(system::eject(drive)?)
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

    fn search_index_missing(&self) -> bool {
        system::spotlight_indexes(&arke_platform::paths::home()) == Some(false)
    }

    fn open_search_settings(&self) -> Result<(), ShellError> {
        Ok(system::open_spotlight_settings()?)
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
